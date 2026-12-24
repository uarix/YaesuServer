//! Bounded, wrapping audio sequence window. Late copies never reach the DAC.
use crate::{
    audio::{Profile, Q},
    wire::word,
};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
#[derive(Default)]
pub struct Jitter {
    next: Option<u16>,
    pending: HashMap<u16, Vec<u8>>,
    due: Option<Instant>,
    last: [f32; 2],
    phase: f64,
    correction: f64,
    pool: Vec<Vec<u8>>,
    pub duplicates: u64,
    pub lost: u64,
}
impl Jitter {
    pub fn insert(&mut self, b: &[u8], now: Instant) -> bool {
        let id = word(b);
        let distance = id.wrapping_sub(*self.next.get_or_insert(id));
        if distance >= 32768 || self.pending.contains_key(&id) {
            self.duplicates += 1;
            return false;
        }
        if distance >= 256 {
            self.pending.clear();
            self.next = Some(id);
            self.due = None;
        }
        let mut payload = self.pool.pop().unwrap_or_default();
        payload.clear();
        payload.extend_from_slice(&b[24..]);
        self.pending.insert(id, payload);
        let latency = match word(&b[16..]) {
            0 => 200,
            v => v.clamp(300, 10000) / 10,
        };
        self.due
            .get_or_insert(now + Duration::from_millis(latency as u64));
        true
    }
    pub fn tick(&mut self, now: Instant, p: Profile, out: &Q) {
        let Some(due) = self.due else { return };
        if now < due {
            return;
        }
        // After initial buffering the output device clocks playback. Keep
        // about 20 ms ready for the next callback, with bounded catch-up.
        for _ in 0..8 {
            if out.len() >= 960 || self.pending.is_empty() {
                break;
            }
            let id = self.next.unwrap();
            if let Some(samples) = self.pending.remove(&id) {
                let target = (p.3.clamp(300, 10000) as f64 / 10.).max(30.);
                let depth =
                    (self.pending.len() + 1) as f64 * p.ms() as f64 + out.len() as f64 / 48.;
                // Low-pass queue error. At most two samples per thousand.
                if target > 30. {
                    self.correction = drift(self.correction, target, depth);
                }
                p.render(
                    &samples,
                    out,
                    &mut self.last,
                    &mut self.phase,
                    self.correction,
                );
                if self.pool.len() < 128 {
                    self.pool.push(samples);
                }
            } else {
                if out.len() >= 480 {
                    break;
                }
                self.lost += 1;
                for i in 0..p.ms() * 48 {
                    let gain = 1. - (i + 1).min(96) as f32 / 96.;
                    out.force_push([self.last[0] * gain, self.last[1] * gain]);
                }
                self.last = [0.; 2];
            }
            self.next = Some(id.wrapping_add(1));
        }
    }
}
fn drift(previous: f64, target: f64, depth: f64) -> f64 {
    let error = target - depth;
    let desired = if error.abs() <= 10. {
        0.
    } else {
        (error * 0.00002).clamp(-0.002, 0.002)
    };
    previous * 0.99 + desired * 0.01
}
#[test]
fn latency_and_clock() {
    let t = Instant::now();
    for value in [1000, 2000, 10000] {
        let p = Profile(1, 2, 16000, value, 1000);
        let mut j = Jitter::default();
        let q = crate::audio::queue();
        j.insert(&p.capture(1, &q), t);
        let due = t + Duration::from_millis((value / 10) as u64);
        j.tick(due - Duration::from_millis(1), p, &q);
        assert!(q.is_empty());
        j.tick(due, p, &q);
        assert!(!q.is_empty());
    }
    assert!(drift(0., 200., 240.) < 0.);
    assert!(drift(0., 200., 160.) > 0.);
}
#[test]
fn wrap_and_reorder() {
    let mut j = Jitter::default();
    let t = Instant::now();
    let q = crate::audio::queue();
    let p = Profile(1, 1, 8000, 300, 0);
    for id in [65535u16, 1, 1, 0, 3] {
        j.insert(&p.capture(id, &q), t);
    }
    for i in 0..5 {
        j.tick(t + Duration::from_millis(30 + i * 10), p, &q);
        for _ in 0..480 {
            assert!(q.pop().is_some());
        }
    }
    assert_eq!((j.duplicates, j.lost, q.len()), (1, 1, 0));
    let t = t + Duration::from_millis(80);
    assert!(j.insert(&p.capture(4, &q), t));
    j.tick(t, p, &q);
    assert_eq!(q.len(), 480);
}

#[test]
fn long_running_clock_error_is_bounded() {
    for skew in [-0.0005, 0.0005] {
        let mut depth = 200.;
        let mut adjustment = 0.;
        for _ in 0..180000 {
            adjustment = drift(adjustment, 200., depth);
            depth += 10. * (adjustment - skew);
            assert!((160.0..240.0).contains(&depth));
        }
        assert!((adjustment - skew).abs() < 0.00001);
    }
}
