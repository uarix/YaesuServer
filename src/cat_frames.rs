//! Radio -> SCU-LAN10. A serial read is not a CAT message boundary.
use std::time::{Duration, Instant};

const MAX: usize = 16384;

// CatFormat.GetBinaryCommandList lengths include the final semicolon.
fn fixed(prefix: &[u8], memory: usize) -> Option<usize> {
    Some(match prefix {
        b"SPM" => 16,
        b"SPW" | b"SPR" | b"SPw" | b"SPr" => 9,
        b"SPA" => 427,
        b"SPN" => 7,
        b"E0" => 229,
        b"E8" => memory,
        b"EX040101" => 21,
        _ => return None,
    })
}

pub fn memory_size(page: &[u8]) -> Option<usize> {
    std::str::from_utf8(page)
        .ok()?
        .lines()
        .find_map(|line| match line {
            "10674,2,E8" => Some(10674),
            "10573,2,E8" => Some(10573),
            _ => None,
        })
}

pub struct Replies {
    buf: Vec<u8>,
    expected: Option<usize>,
    last: Instant,
    discarding: bool,
}
impl Replies {
    pub fn new() -> Self {
        Self {
            buf: Vec::with_capacity(64),
            expected: None,
            last: Instant::now(),
            discarding: false,
        }
    }
    pub fn push(
        &mut self,
        input: &[u8],
        memory: usize,
        now: Instant,
        mut send: impl FnMut(&[u8]),
    ) -> usize {
        let mut bad = 0;
        // Use inactivity only to discard stale fragments, never to emit a frame.
        if now.saturating_duration_since(self.last) > Duration::from_millis(500) {
            bad += usize::from(!self.buf.is_empty());
            self.clear();
        }
        self.last = now;
        for &byte in input {
            if self.discarding {
                if byte == b';' {
                    self.clear();
                }
                continue;
            }
            if self.buf.is_empty() && matches!(byte, b'\r' | b'\n' | 0 | b';') {
                continue;
            }
            self.buf.push(byte);
            if self.expected.is_none() && matches!(self.buf.len(), 2 | 3 | 8) {
                self.expected = fixed(&self.buf, memory);
            }
            if let Some(len) = self.expected {
                if self.buf.len() < len {
                    continue;
                }
            } else if byte != b';' {
                if self.buf.len() >= MAX {
                    self.clear();
                    self.discarding = true;
                    bad += 1;
                }
                continue;
            }
            if byte == b';' {
                send(&self.buf);
            } else {
                bad += 1;
                // A short binary reply may have consumed the next command's first byte.
                if byte.is_ascii_uppercase() {
                    self.clear();
                    self.buf.push(byte);
                    continue;
                }
            }
            self.clear();
        }
        bad
    }
    fn clear(&mut self) {
        self.buf.clear();
        self.expected = None;
        self.discarding = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_split_and_coalesced() {
        let frames: &[&[u8]] = &[b"AI0;", b"SS0590000;", b"SS0610000;", b"PC100;", b"SH0020;"];
        let bytes = frames.concat();
        for split in 0..=bytes.len() {
            let mut parser = Replies::new();
            let mut got = vec![];
            for part in [&bytes[..split], &bytes[split..]] {
                assert_eq!(
                    parser.push(part, 10674, Instant::now(), |f| got.push(f.to_vec())),
                    0
                );
            }
            assert_eq!(got, frames);
        }
    }
    #[test]
    fn binary_with_semicolons_and_long_memory() {
        for (prefix, len) in [
            ("SPM", 16),
            ("SPW", 9),
            ("SPR", 9),
            ("SPw", 9),
            ("SPr", 9),
            ("SPN", 7),
            ("SPA", 427),
            ("EX040101", 21),
            ("E0", 229),
            ("E8", 10573),
            ("E8", 10674),
        ] {
            let mut frame = prefix.as_bytes().to_vec();
            frame.resize(len, b';');
            let mut parser = Replies::new();
            let mut got = vec![];
            for part in [frame.as_slice(), b"AI0;"].concat().chunks(3) {
                parser.push(part, len, Instant::now(), |f| got.push(f.to_vec()));
            }
            assert_eq!(got, vec![frame, b"AI0;".to_vec()]);
        }
        assert_eq!(memory_size(b"16,3,SPM\r\n10573,2,E8\r\n"), Some(10573));
    }
    #[test]
    fn stale_and_oversize() {
        let mut parser = Replies::new();
        let t = Instant::now();
        parser.push(b"E8", 10674, t, |_| panic!());
        assert_eq!(
            parser.push(b"AI0;", 10674, t + Duration::from_secs(1), |f| assert_eq!(
                f,
                b"AI0;"
            )),
            1
        );
        assert_eq!(parser.push(&vec![b'A'; MAX + 1], 10674, t, |_| panic!()), 1);
        let mut got = vec![];
        parser.push(b"tail;PC050;", 10674, t, |f| got.push(f.to_vec()));
        assert_eq!(got, vec![b"PC050;".to_vec()]);
    }
}
