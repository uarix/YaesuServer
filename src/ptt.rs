use std::io::{self, Write};

/// Tracks CAT commands across serial writes without retaining the whole stream.
#[derive(Default, Clone, Copy)]
pub struct Ptt {
    prefix: [u8; 3],
    used: usize,
    pub active: bool,
}
impl Ptt {
    pub fn observe(&mut self, data: &[u8]) {
        for &b in data {
            if b == b';' {
                if self.used == 3 {
                    match &self.prefix {
                        b"TX1" => self.active = true,
                        b"TX0" => self.active = false,
                        _ => {}
                    }
                }
                self.used = 0;
            } else if self.used < 4 {
                if self.used < 3 {
                    self.prefix[self.used] = b
                }
                self.used += 1;
            }
        }
    }
    pub fn write(&mut self, port: &mut impl Write, data: &[u8]) -> io::Result<()> {
        let mut next = *self;
        next.observe(data);
        if let Err(e) = port.write_all(data) {
            self.active |= next.active || data.contains(&b';');
            return Err(e);
        }
        *self = next;
        Ok(())
    }
    pub fn release(&mut self, port: &mut impl Write) -> io::Result<()> {
        if self.active {
            port.write_all(b"TX0;")?;
            port.flush()?;
        }
        *self = Self::default();
        Ok(())
    }
}
#[test]
fn reconnect_release() {
    let mut p = Ptt::default();
    p.observe(b"FA;T");
    p.observe(b"X0;TX1;");
    assert!(p.active);
    assert!(p.release(&mut &mut [0u8; 1][..]).is_err());
    assert!(p.active);
    let mut recovered = vec![];
    p.release(&mut recovered).unwrap();
    p.release(&mut recovered).unwrap();
    assert_eq!(recovered, b"TX0;");
    assert!(!p.active);
}

// Even generations are offline. A disconnect permanently invalidates old leases.
#[derive(Default, Clone)]
pub struct Output(std::sync::Arc<std::sync::atomic::AtomicU64>);
impl Output {
    pub fn online(&self, on: bool) {
        use std::sync::atomic::Ordering::*;
        let _ = self.0.fetch_update(AcqRel, Acquire, |v| {
            ((v & 1 == 1) != on).then_some(v.wrapping_add(1))
        });
    }
    fn generation(&self) -> u64 {
        self.0.load(std::sync::atomic::Ordering::Acquire)
    }
}
#[test]
fn reconnect_never_rekeys() {
    let t = std::time::Instant::now();
    let o = Output::default();
    assert!(Lease::guarded(t, Some(o.clone())).is_none());
    o.online(true);
    let key = Lease::guarded(t, Some(o.clone())).unwrap();
    assert!(key.valid(t, false));
    o.online(false);
    o.online(true);
    assert!(!key.valid(t, true));
}
/// One revocable lease per transmission. A late packet cannot revive an expired lease.
#[derive(Clone)]
pub struct Lease(
    std::sync::Arc<std::sync::Mutex<Option<std::time::Instant>>>,
    Option<(Output, u64)>,
);
impl Lease {
    #[cfg(test)]
    pub fn new(now: std::time::Instant) -> Self {
        Self::guarded(now, None).unwrap()
    }
    pub fn guarded(now: std::time::Instant, output: Option<Output>) -> Option<Self> {
        let guard = output.map(|o| {
            let n = o.generation();
            (o, n)
        });
        if guard.as_ref().is_some_and(|(_, n)| n & 1 == 0) {
            return None;
        }
        Some(Self(
            std::sync::Arc::new(std::sync::Mutex::new(Some(now))),
            guard,
        ))
    }
    pub fn valid(&self, now: std::time::Instant, renew: bool) -> bool {
        if self.1.as_ref().is_some_and(|(o, n)| o.generation() != *n) {
            return false;
        }
        let Ok(mut last) = self.0.lock() else {
            return false;
        };
        if last.is_some_and(|t| {
            now.saturating_duration_since(t) < std::time::Duration::from_millis(500)
        }) {
            if renew {
                *last = Some(now);
            }
            true
        } else {
            *last = None;
            false
        }
    }
    pub fn cancel(&self) {
        if let Ok(mut last) = self.0.lock() {
            *last = None;
        }
    }
}
#[test]
fn revoked_and_expired_keys_stay_off() {
    use std::time::{Duration, Instant};
    let t = Instant::now();
    let key = Lease::new(t);
    let queued = key.clone();
    key.cancel();
    assert!(!queued.valid(t, true));
    let key = Lease::new(t);
    assert!(key.valid(t + Duration::from_millis(450), true));
    assert!(!key.valid(t + Duration::from_millis(950), true));
}
