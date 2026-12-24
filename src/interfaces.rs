use crate::lang::tr;
use std::collections::{BTreeMap, BTreeSet};
#[derive(Default)]
pub struct Adapter {
    pub name: String,
    pub ips: BTreeSet<String>,
}
pub type Inventory = BTreeMap<String, Adapter>;
pub fn inventory() -> Inventory {
    let mut result = Inventory::new();
    for nic in if_addrs::get_if_addrs().unwrap_or_default() {
        let ip = nic.ip();
        if !ip.is_ipv4() || ip.is_unspecified() || ip.is_loopback() {
            continue;
        }
        #[cfg(windows)]
        let id = nic.adapter_name;
        #[cfg(not(windows))]
        let id = nic.name.clone();
        let key = format!(
            "nic:{}",
            id.replace('%', "%25")
                .replace(',', "%2C")
                .replace('\n', "%0A")
                .replace('\r', "%0D")
        );
        let a = result.entry(key).or_default();
        a.name = nic.name;
        a.ips.insert(ip.to_string());
    }
    result
}
pub fn resolve(keys: &str, inventory: &Inventory) -> Result<String, &'static str> {
    if keys.is_empty() {
        return Err(tr(68));
    }
    let mut ips = BTreeSet::new();
    for key in keys.split(',') {
        let a = inventory.get(key).ok_or(tr(67))?;
        if a.ips.is_empty() {
            return Err(tr(67));
        }
        ips.extend(a.ips.iter().cloned());
    }
    Ok(ips.into_iter().collect::<Vec<_>>().join(","))
}
#[test]
fn refresh_and_disconnect() {
    let mut map = Inventory::new();
    for (k, v) in [("nic:a", "10.0.0.2"), ("nic:b", "10.0.0.3")] {
        map.entry(k.into()).or_default().ips.insert(v.into());
    }
    assert_eq!(resolve("nic:a,nic:b", &map).unwrap(), "10.0.0.2,10.0.0.3");
    map.get_mut("nic:a").unwrap().ips = ["10.0.0.4".into()].into();
    assert_eq!(resolve("nic:a", &map).unwrap(), "10.0.0.4");
    assert!(resolve("nic:a,nic:missing", &map).is_err());
    assert!(resolve("", &map).is_err());
}
