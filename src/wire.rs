//! SCU-LAN10 RemoteShare envelope. All integers on the wire are little endian.
use std::io;
pub const DEV: [u16; 4] = [0, 1, 2, 6];
pub const LOGIN: u16 = 0x101;
pub const LOGOUT: u16 = 0x102;
pub const OPEN: u16 = 0x103;
pub const CONNECT: u16 = 0x104;
pub const DATA: u16 = 0x105;
pub const CLOSE: u16 = 0x106;
pub const HEALTH: u16 = 0x107;
pub const RATE: u16 = 0x108;
pub fn word(b: &[u8]) -> u16 {
    u16::from_le_bytes([b[0], b[1]])
}
pub fn long(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}
fn transform(b: &mut [u8]) {
    let mask = b[6] ^ b[7];
    for (i, v) in b[8..].iter_mut().enumerate() {
        *v ^= mask ^ (i as u8).wrapping_neg();
    }
}
#[cfg(test)]
pub fn encode(dev: u16, mid: u16, data: &[u8]) -> io::Result<Vec<u8>> {
    let mut v = vec![];
    encode_into(&mut v, dev, mid, data)?;
    Ok(v)
}
pub fn encode_into(v: &mut Vec<u8>, dev: u16, mid: u16, data: &[u8]) -> io::Result<()> {
    v.clear();
    v.reserve(data.len() + 14);
    for n in [
        0x5a5a,
        (data.len() + 10) as u16,
        0x100,
        0,
        dev,
        mid,
        data.len() as u16,
    ] {
        v.extend(n.to_le_bytes());
    }
    getrandom::getrandom(&mut v[6..8]).map_err(|e| io::Error::other(e.to_string()))?;
    v.extend_from_slice(data);
    transform(v);
    Ok(())
}
pub fn decode(v: &mut [u8]) -> Option<(u16, u16, &[u8])> {
    if v.len() < 14 || word(v) != 0x5a5a || word(&v[4..]) != 0x100 || word(&v[2..]) < 4 {
        return None;
    }
    transform(v);
    if word(&v[12..]) as usize != v.len() - 14 {
        return None;
    }
    Some((word(&v[8..]), word(&v[10..]), &v[14..]))
}
#[test]
fn truncated() {
    let v = encode(0, LOGIN, &[0; 68]).unwrap();
    for n in 0..v.len() {
        assert!(decode(&mut v[..n].to_vec()).is_none())
    }
}
