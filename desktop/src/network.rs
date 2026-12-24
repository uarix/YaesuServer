use super::*;
pub(super) fn addresses(p: &Panel) {
    let inventory = interfaces::inventory();
    let mut rows = vec![(
        "127.0.0.1".to_string(),
        tr(53).to_string(),
        "127.0.0.1".to_string(),
    )];
    let mut adapters: Vec<_> = inventory.iter().collect();
    adapters.sort_by_key(|(_, a)| a.name.to_lowercase());
    for (id, a) in adapters {
        rows.push((
            id.clone(),
            a.name.clone(),
            a.ips.iter().cloned().collect::<Vec<_>>().join(", "),
        ));
    }
    for id in p
        .get_keys()
        .split(',')
        .filter(|id| id.starts_with("nic:") && !inventory.contains_key(*id))
    {
        rows.push((id.into(), tr(67).into(), String::new()));
    }
    rows.push(("0.0.0.0".into(), tr(42).into(), String::new()));
    p.set_nic_names(model(rows.iter().map(|r| r.1.as_str().into()).collect()));
    p.set_nic_ips(model(rows.iter().map(|r| r.2.as_str().into()).collect()));
    p.set_ips(model(rows.iter().map(|r| r.0.as_str().into()).collect()));
    if !p.get_manual() {
        let keys = p.get_keys();
        if keys.starts_with("nic:") {
            p.set_ip(
                interfaces::resolve(&keys, &inventory)
                    .unwrap_or_default()
                    .into(),
            );
        } else {
            p.set_ip(keys)
        }
    }
}
pub(super) fn check_binding(p: &Panel) -> bool {
    if p.get_manual() {
        return true;
    }
    addresses(p);
    if p.get_ip().is_empty() {
        p.set_page(30);
        p.set_error(tr(if p.get_keys().is_empty() { 68 } else { 67 }).into());
        return false;
    }
    true
}
pub(super) fn bind(p: &Panel, cfg: &HashMap<&str, &str>) {
    let fixed = p.get_ip();
    let keys = cfg.get("interfaces").copied().unwrap_or(fixed.as_str());
    p.set_manual(!matches!(keys, "127.0.0.1" | "0.0.0.0") && !keys.starts_with("nic:"));
    p.set_keys(if p.get_manual() {
        "".into()
    } else {
        keys.into()
    });
    addresses(&p);
    p.on_selected_ip(|list, addr| list.split(',').any(|v| v == addr.as_str()));
    let weak = p.as_weak();
    p.on_address(move |addr| {
        if let Some(p) = weak.upgrade() {
            let keys = p.get_keys();
            let mut list = keys
                .split(',')
                .filter(|v| v.starts_with("nic:"))
                .collect::<Vec<_>>();
            if !addr.starts_with("nic:") {
                list = vec![&addr]
            } else if list.contains(&addr.as_str()) {
                list.retain(|v| *v != addr.as_str())
            } else {
                list.push(&addr)
            }
            p.set_keys(list.join(",").into());
            p.set_error("".into());
            addresses(&p);
        }
    });
    let weak = p.as_weak();
    p.on_switch_mode(move || {
        if let Some(p) = weak.upgrade() {
            p.set_manual(!p.get_manual());
            p.set_error("".into());
            addresses(&p);
        }
    });
}
