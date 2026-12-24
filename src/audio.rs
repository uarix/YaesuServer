use crate::*;
use cpal::{traits::*, SampleFormat};
use crossbeam_queue::ArrayQueue;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
#[path = "audio_device.rs"]
mod device;
pub type Q = Arc<ArrayQueue<[f32; 2]>>;
pub fn queue() -> Q {
    Arc::new(ArrayQueue::new(12000))
}
pub fn start(
    name: String,
    input: bool,
    q: Q,
    mut log: Log,
    output: Option<ptt::Output>,
) -> Option<std::thread::JoinHandle<()>> {
    if name == "-" {
        return None;
    }
    Some(std::thread::spawn(move || {
        let mut selection = device::Selection::default();
        let mut last_error = None::<Instant>;
        while !hardware::stopped() {
            let result = stream(
                &name,
                input,
                &q,
                &mut log,
                None,
                &mut selection,
                output.clone(),
            );
            if let Some(o) = &output {
                o.online(false);
            }
            if hardware::stopped() {
                break;
            }
            while q.pop().is_some() {}
            if last_error.is_none_or(|t| t.elapsed() >= Duration::from_secs(30)) {
                last_error = Some(Instant::now());
                let _ = log.info(&format!(
                    "audio input={input} {name} {result:?}, reconnecting"
                ));
            }
            for _ in 0..10 {
                if hardware::stopped() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }))
}
pub fn check(name: &str, input: bool) -> Res {
    let ready = Arc::new(std::sync::atomic::AtomicBool::new(false));
    stream(
        name,
        input,
        &queue(),
        &mut Log(None, false),
        Some(ready),
        &mut device::Selection::default(),
        None,
    )
}
fn stream(
    name: &str,
    input: bool,
    q: &Q,
    log: &mut Log,
    ready: Option<Arc<std::sync::atomic::AtomicBool>>,
    selection: &mut device::Selection,
    output: Option<ptt::Output>,
) -> Res {
    let heartbeat = Arc::new(AtomicBool::new(false));
    let pulse = heartbeat.clone();
    let notify = ready.clone();
    let offline = output.clone();
    let signal = move || {
        pulse.store(true, Ordering::Release);
        if let Some(flag) = &notify {
            flag.store(true, Ordering::Release);
        }
    };
    let d = selection.resolve(name, input, ready.is_none())?;
    let actual = d.name()?;
    let cfg = if input {
        d.default_input_config()?
    } else {
        d.default_output_config()?
    };
    let c = cfg.config();
    let ch = c.channels as usize;
    let rate = c.sample_rate.0;
    log.info(&format!("audio input={input} {actual} {cfg:?}"))?;
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let err = move |e| {
        if let Some(o) = &offline {
            o.online(false);
        }
        let _ = tx.try_send(e);
    };
    let mut phase = 0u32;
    let mut previous = [0f32; 2];
    let q_before_play = q;
    let q = q.clone();
    macro_rules! build {
        ($t:ty) => {{
            use cpal::Sample;
            if input {
                d.build_input_stream(
                    &c,
                    move |data: &[$t], _| {
                        if !data.is_empty() {
                            signal();
                        }
                        for f in data.chunks_exact(ch) {
                            let sample: [f32; 2] = [f[0].to_sample(), f[1 % ch].to_sample()];
                            phase += 48000;
                            while phase >= rate {
                                phase -= rate;
                                let t = phase as f32 / 48000.;
                                q.force_push([
                                    sample[0] + (previous[0] - sample[0]) * t,
                                    sample[1] + (previous[1] - sample[1]) * t,
                                ]);
                            }
                            previous = sample;
                        }
                    },
                    err,
                    None,
                )?
            } else {
                let mut last = [0f32; 2];
                d.build_output_stream(
                    &c,
                    move |data: &mut [$t], _| {
                        if !data.is_empty() {
                            signal();
                        }
                        for f in data.chunks_exact_mut(ch) {
                            phase += 48000;
                            while phase >= rate {
                                phase -= rate;
                                previous = last;
                                last = q.pop().unwrap_or_default()
                            }
                            for (i, s) in f.iter_mut().enumerate() {
                                let k = i % 2;
                                let t = phase as f32 / rate as f32;
                                *s = (previous[k] + (last[k] - previous[k]) * t).to_sample();
                            }
                        }
                    },
                    err,
                    None,
                )?
            }
        }};
    }
    let stream = match cfg.sample_format() {
        SampleFormat::F32 => build!(f32),
        SampleFormat::I16 => build!(i16),
        SampleFormat::I32 => build!(i32),
        _ => return Err("unsupported sample type".into()),
    };
    if !input {
        while q_before_play.pop().is_some() {}
    }
    stream.play()?;
    if let Some(flag) = ready {
        for _ in 0..40 {
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(e) => return Err(e.into()),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                Err(_) => {
                    if flag.load(std::sync::atomic::Ordering::Acquire) {
                        return Ok(());
                    }
                }
            }
        }
        return Err(tr(78).into());
    }
    let mut last = Instant::now();
    while !hardware::stopped() {
        if heartbeat.swap(false, Ordering::Acquire) {
            if let Some(o) = &output {
                o.online(true);
            }
            last = Instant::now();
        } else if last.elapsed()
            >= if input {
                Duration::from_secs(2)
            } else {
                Duration::from_millis(350)
            }
        {
            if let Some(o) = &output {
                o.online(false);
            }
            return Err("audio callback stalled".into());
        }
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(e) => return Err(e.into()),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            _ => (),
        }
    }
    Ok(())
}
fn ulaw(v: i16) -> u8 {
    let x = (v as i32).abs().min(32635) + 132;
    let e = 24 - x.leading_zeros();
    let m = (x >> (e + 3)) & 15;
    !((if v < 0 { 128 } else { 0 }) | ((e as u8) << 4) | m as u8)
}
fn linear(b: u8) -> i16 {
    let a = !b;
    let v = (((a as i32 & 15) * 8 + 132) << ((a >> 4) & 7)) - 132;
    if a & 128 != 0 {
        -v as i16
    } else {
        v as i16
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Profile(pub u8, pub usize, pub usize, pub u16, pub u16);
impl Profile {
    pub fn parse(b: &[u8]) -> Option<Self> {
        if b.len() < 24 {
            return None;
        }
        let p = Self(
            b[2],
            b[3] as usize,
            crate::wire::long(&b[4..]) as usize,
            crate::wire::word(&b[16..]),
            crate::wire::word(&b[18..]),
        );
        let len = b.len() - 24;
        (matches!(p.0, 1 | 3)
            && matches!(p.1, 1 | 2)
            && matches!(p.2, 8000 | 16000 | 24000 | 48000)
            && len <= 1280
            && len == crate::wire::word(&b[22..]) as usize
            && len % (p.1 * if p.0 == 1 { 2 } else { 1 }) == 0)
            .then_some(p)
    }
    pub fn ms(self) -> usize {
        if self.2 == 48000 && self.1 == 2 && self.0 == 1 {
            5
        } else {
            10
        }
    }
    #[cfg(test)]
    pub fn capture(self, seq: u16, q: &Q) -> Vec<u8> {
        let mut b = Vec::new();
        self.encode(seq, &mut b, || q.pop().unwrap_or_default());
        b
    }
    pub fn encode(self, seq: u16, b: &mut Vec<u8>, mut sample: impl FnMut() -> [f32; 2]) {
        b.clear();
        b.extend(seq.to_le_bytes());
        b.extend([self.0, self.1 as u8]);
        b.extend((self.2 as u32).to_le_bytes());
        b.push(1);
        b.resize(16, 0);
        b.extend(self.3.to_le_bytes());
        b.extend(self.4.to_le_bytes());
        b.extend([100, 100, 0, 0]);
        let ratio = 48000 / self.2;
        for _ in 0..self.2 * self.ms() / 1000 {
            let mut sum = [0f32; 2];
            for _ in 0..ratio {
                let s = sample();
                sum[0] += s[0];
                sum[1] += s[1];
            }
            for v in &sum[..self.1] {
                let x = (*v * 32767. / ratio as f32) as i16;
                if self.0 == 1 {
                    b.extend(x.to_le_bytes())
                } else {
                    b.push(ulaw(x))
                }
            }
        }
        let n = (b.len() - 24) as u16;
        b[22..24].copy_from_slice(&n.to_le_bytes());
    }
    #[cfg(test)]
    pub fn play(self, data: &[u8], q: &Q, last: &mut [f32; 2]) {
        self.render(data, q, last, &mut 0., 0.);
    }
    pub fn render(self, data: &[u8], q: &Q, last: &mut [f32; 2], phase: &mut f64, correction: f64) {
        let size = if self.0 == 1 { 2 } else { 1 };
        for frame in data.chunks_exact(self.1 * size) {
            let mut f = [0f32; 2];
            for (i, v) in frame.chunks_exact(size).enumerate() {
                f[i] = (if size == 1 {
                    linear(v[0])
                } else {
                    i16::from_le_bytes([v[0], v[1]])
                }) as f32
                    / 32768.;
            }
            if self.1 == 1 {
                f[1] = f[0]
            }
            // A continuously advancing fractional clock avoids packet-sized drops.
            let steps = (48000 / self.2) as f64 * (1. + correction);
            *phase += steps;
            while *phase >= 1. {
                *phase -= 1.;
                let t = (1. - *phase / steps) as f32;
                q.force_push([
                    last[0] + (f[0] - last[0]) * t,
                    last[1] + (f[1] - last[1]) * t,
                ]);
            }
            *last = f;
        }
    }
}
#[test]
fn profiles() {
    for rate in [8000, 16000, 24000, 48000] {
        for channels in 1..=2 {
            for format in [1, 3] {
                let p = Profile(format, channels, rate, 2000, 1000);
                let q = queue();
                let b = p.capture(1, &q);
                assert_eq!(Profile::parse(&b), Some(p));
                p.play(&b[24..], &q, &mut [0.; 2]);
                assert_eq!(q.len(), p.ms() * 48)
            }
        }
    }
}

// Single writer on the network thread. Each receiver keeps only a cursor.
pub struct History {
    samples: Vec<[f32; 2]>,
    pub end: u64,
}
impl History {
    pub fn new() -> Self {
        Self {
            samples: vec![[0.; 2]; 48000],
            end: 0,
        }
    }
    pub fn push(&mut self, value: [f32; 2]) {
        self.samples[(self.end % 48000) as usize] = value;
        self.end += 1;
    }
    pub fn read(&self, cursor: &mut u64) -> [f32; 2] {
        let s = self.samples[(*cursor % 48000) as usize];
        *cursor += 1;
        s
    }
    pub fn available(&self, cursor: &mut u64, p: Profile) -> usize {
        let limit = u64::from(p.4.clamp(300, 10000)) * 48 / 10;
        *cursor = (*cursor).max(self.end.saturating_sub(limit));
        (self.end - *cursor) as usize
    }
}
#[test]
fn receivers_advance_independently() {
    let mut h = History::new();
    for i in 0..50000 {
        h.push([i as f32; 2]);
    }
    let (mut a, mut b) = (0, 49998);
    assert_eq!(h.available(&mut a, Profile(1, 2, 16000, 2000, 2000)), 9600);
    assert_eq!(h.read(&mut a), [40400.; 2]);
    assert_eq!(h.read(&mut b), [49998.; 2]);
}
