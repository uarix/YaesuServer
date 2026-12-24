//! SCU-LAN10 sends two copies of each CAT datagram. The baud probe and
//! the normal writer use independent counters, and older clients use zero.
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Input {
    recent: VecDeque<(u16, Vec<u8>)>,
    partial: Vec<u8>,
    last: Option<Instant>,
    newest: Option<u16>,
}

impl Input {
    pub fn reset(&mut self) {
        self.newest = None;
        self.partial.clear();
        self.recent.clear();
    }
    pub fn accept(&mut self, seq: u16, data: &[u8], now: Instant) -> bool {
        if self
            .last
            .is_some_and(|t| now.duration_since(t) > Duration::from_secs(2))
        {
            self.partial.clear();
        }
        // Unnumbered peers may legitimately repeat an operation after a different one.
        if seq == 0 && self.newest == Some(0) && self.recent.back().is_some_and(|(_, b)| b != data)
        {
            self.recent.clear();
        }
        if self
            .recent
            .iter()
            .rev()
            .any(|(n, b)| *n == seq && b == data)
        {
            return false;
        }
        if let Some(last) = self.newest {
            let delta = seq.wrapping_sub(last);
            if delta >= 32768 && seq != 0 {
                // Never let a delayed key-down or tuning operation undo a newer update.
                // A missed key-up, however, must still reach the owner.
                if data.eq_ignore_ascii_case(b"TX0;") {
                    self.partial.clear();
                    return true;
                }
                return false;
            }
            if delta > 1 && seq != 0 {
                self.partial.clear();
            }
        }
        self.last = Some(now);
        self.newest = Some(seq);
        let mut bytes = if self.recent.len() >= 128 {
            self.recent.pop_front().unwrap().1
        } else {
            Vec::new()
        };
        bytes.clear();
        bytes.extend_from_slice(data);
        self.recent.push_back((seq, bytes));
        true
    }
    // E9 is delivered by SendCatWrite in one datagram, including binary ';'
    // bytes. Reject truncated writes instead of interpreting the tail as CAT.
    pub fn split(&mut self, data: &[u8], memory: usize, mut emit: impl FnMut(Vec<u8>)) -> bool {
        if data.starts_with(b"E9") {
            self.partial.clear();
            if data.len() != memory || data.last() != Some(&b';') {
                return false;
            }
            emit(data.to_vec());
            return true;
        }
        for &b in data {
            self.partial.push(b);
            if self.partial.len() > 16384 || self.partial == b"E9" {
                self.partial.clear();
                return false;
            }
            if b == b';' {
                emit(std::mem::take(&mut self.partial));
            }
        }
        true
    }
}
#[test]
fn duplicates_wrap_and_reset() {
    let mut i = Input::default();
    let t = Instant::now();
    assert!(i.accept(65535, b"FA1;", t));
    assert!(i.accept(0, b"FA2;", t));
    assert!(!i.accept(65535, b"FA1;", t));
    assert!(i.accept(1, b"PS1;", t));
    assert!(i.accept(2, b"PS1;", t));
    assert!(!i.accept(1, b"PS1;", t));
    assert!(!i.accept(1, b"TX1;", t));
    i.reset();
    assert!(i.accept(1, b"PS1;", t));
}
#[test]
fn binary_is_atomic() {
    for n in [10573, 10674] {
        let mut bytes = vec![b';'; n];
        bytes[..8].copy_from_slice(b"E9;TX1;;");
        let mut i = Input::default();
        let mut out = vec![];
        assert!(!i.split(&bytes[..n - 1], n, |_| panic!()));
        assert!(i.split(&bytes, n, |v| out.push(v)));
        assert_eq!(out, [bytes]);
    }
}
