use crate::lang::tr;
use argon2::{password_hash::SaltString, Argon2, PasswordHash, PasswordHasher};
use std::{collections::BTreeMap, net::Ipv4Addr};
pub type Users = BTreeMap<String, String>;
pub const SYMBOLS: &str = "`~!@#$%^&*()_+-={}[]|:;\"'.?/";
pub fn valid(s: &str, min: usize) -> bool {
    (min..=32).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || SYMBOLS.as_bytes().contains(&c))
}
pub fn hash(user: &str, pass: &str) -> Result<String, &'static str> {
    if !valid(user, 4) {
        return Err(tr(37));
    }
    if !valid(pass, 10) {
        return Err(tr(38));
    }
    let mut salt = [0; 16];
    getrandom::getrandom(&mut salt).map_err(|_| "RNG")?;
    let salt = SaltString::encode_b64(&salt).map_err(|_| "salt")?;
    Argon2::default()
        .hash_password(pass.as_bytes(), &salt)
        .map(|v| v.to_string())
        .map_err(|_| "Argon2id")
}
pub fn read(s: &str) -> Result<Users, &'static str> {
    let mut list = Users::new();
    for line in s.lines() {
        if line.starts_with("password=") {
            return Err(tr(39));
        }
        if let Some(v) = line.strip_prefix("account=") {
            let (name, encoded) = v.split_once(',').ok_or(tr(39))?;
            if !valid(name, 4)
                || !encoded.starts_with("$argon2id$")
                || PasswordHash::new(encoded).is_err()
                || list.insert(name.into(), encoded.into()).is_some()
            {
                return Err(tr(39));
            }
        }
    }
    Ok(list)
}
pub fn lines(list: &Users) -> String {
    list.iter()
        .map(|(u, h)| format!("account={u},{h}\n"))
        .collect()
}
pub fn network(ip: &str, ports: [&str; 4]) -> Result<(Vec<Ipv4Addr>, [u16; 4]), &'static str> {
    let mut ips = vec![];
    for part in ip.split(',') {
        let addr = part.trim().parse::<Ipv4Addr>().map_err(|_| tr(23))?;
        if ips.contains(&addr) || addr.is_multicast() || addr.is_broadcast() {
            return Err(tr(23));
        }
        ips.push(addr)
    }
    if ips.len() > 1 && ips.contains(&Ipv4Addr::UNSPECIFIED) {
        return Err(tr(23));
    }
    let mut result = [0; 4];
    for (i, s) in ports.iter().enumerate() {
        if s.len() != 5 {
            return Err(tr(40));
        }
        let v = s.parse::<u16>().map_err(|_| tr(40))?;
        if !(49990..=50009).contains(&v) || result.contains(&v) {
            return Err(tr(40));
        }
        result[i] = v
    }
    Ok((ips, result))
}
#[test]
fn rules() {
    assert!(!valid("abc", 4));
    assert!(valid("a=b!", 4));
    assert!(!valid("123456789", 10));
    assert!(valid("1234567890", 10));
    assert!(!valid("123456789,", 10));
    assert!(!valid(&"1".repeat(33), 10));
    assert!(network("127.0.0.1,0.0.0.0", ["50000", "50001", "50002", "50003"]).is_err());
    assert!(network("127.0.0.1", ["50000", "50000", "50002", "50003"]).is_err());
}
