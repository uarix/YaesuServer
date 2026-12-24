// USB CDC envelope documented at https://github.com/SLTPLAN/FTDX10_WF_HUB
use crate::{
    hardware::{stopped, Frame},
    scope::SIZE,
    Log, Res,
};
use std::{
    io::{ErrorKind, Read},
    thread,
    time::{Duration, Instant},
};
const MAGIC: [u8; 3] = [0x66, 0xcc, 0xff];
const MAX: usize = 4600;
#[derive(Default)]
struct Decoder {
    buf: Vec<u8>,
    good: u64,
    bad: u64,
    unusual: u64,
}
impl Decoder {
    fn push(&mut self, data: &[u8], mut send: impl FnMut([u8; SIZE])) {
        self.buf.extend_from_slice(data);
        let mut i = 0;
        while self.buf.len() - i >= 6 {
            let b = &self.buf[i..];
            if !b.starts_with(&MAGIC) {
                i += 1;
                continue;
            }
            let len = u16::from_be_bytes([b[3], b[4]]) as usize;
            if len == 0 || len > MAX {
                self.bad += 1;
                i += 1;
                continue;
            }
            if b.len() < 6 + len {
                break;
            }
            let payload = &b[6..6 + len];
            if payload.iter().fold(0, |s, v| s ^ v) != b[5] {
                // A truncated transfer can contain the start of the next frame.
                self.bad += 1;
                i += 1;
                continue;
            }
            // Each envelope is one SPI transaction. Do not splice adjacent captures.
            if let Ok(frame) = payload.try_into() {
                self.good += 1;
                send(frame)
            } else {
                self.unusual += 1
            }
            i += len + 6;
        }
        self.buf.drain(..i);
    }
}

pub fn check(name: &str) -> Res {
    receive(
        name,
        &std::sync::Arc::new(crossbeam_queue::ArrayQueue::new(1)),
        &mut Log(None, false),
        true,
    )
}
fn receive(name: &str, q: &Frame, log: &mut Log, once: bool) -> Res {
    let mut port = serialport::new(name, 115200)
        .timeout(Duration::from_millis(50))
        .open()?;
    let _ = log.info(&format!("ACC USB CDC open {name} 115200"));
    let mut decoder = Decoder::default();
    let mut buf = [0; 8192];
    let mut last = Instant::now();
    let mut report = last;
    let mut bytes = 0u64;
    while !stopped() {
        let n = match port.read(&mut buf) {
            Ok(0) => return Err("CDC disconnected".into()),
            Ok(n) => n,
            Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::Interrupted) => 0,
            Err(e) => return Err(e.into()),
        };
        bytes += n as u64;
        let before = decoder.good;
        decoder.push(&buf[..n], |frame| {
            q.force_push(frame);
        });
        if once && decoder.good > 0 {
            return Ok(());
        }
        if once && last.elapsed().as_secs() >= 4 {
            return Err(crate::tr(77).into());
        }
        if decoder.good != before {
            if before == 0 {
                let _ = log.info("ACC spectrum synchronized");
            }
            last = Instant::now();
        }
        if report.elapsed().as_secs() >= 5 {
            let _ = log.debug(&format!(
                "ACC bytes={bytes} frames={} invalid={} non4096={}",
                decoder.good, decoder.bad, decoder.unusual
            ));
            report = Instant::now();
        }
        if last.elapsed().as_secs() >= 15 {
            return Err("no valid 4096-byte spectrum in 15s".into());
        }
    }
    Ok(())
}

pub fn start(name: String, q: Frame, mut log: Log) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        while !stopped() {
            if let Err(e) = receive(&name, &q, &mut log, false) {
                let _ = log.info(&format!("ACC {name}: {e}, retry in 2s"));
                for _ in 0..20 {
                    if stopped() {
                        return;
                    }
                    thread::sleep(Duration::from_millis(100));
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Vec<u8> {
        let mut v = vec![0x66, 0xcc, 0xff, 16, 0, 0];
        v.resize(4102, 0x55);
        v[6..9].copy_from_slice(&MAGIC);
        v[5] = v[6..].iter().fold(0, |s, v| s ^ v);
        v
    }
    #[test]
    fn chunked() {
        let f = sample();
        for chunk in [1, 2, 5, 64, 4096, 8192] {
            let mut d = Decoder::default();
            let input = [&b"[SPI] ready"[..], &f, &f].concat();
            for part in input.chunks(chunk) {
                d.push(part, |x| assert_eq!(x[..], f[6..]))
            }
            assert_eq!(d.good, 2);
        }
    }
    #[test]
    fn recovers() {
        let f = sample();
        let mut bad = f.clone();
        bad[5] ^= 1;
        let mut d = Decoder::default();
        d.push(
            &[
                0x66, 0xcc, 0xff, 0xff, 0xff, 0, 0x66, 0xcc, 0xff, 0, 4, 4, 1, 2, 3, 4,
            ],
            |_| panic!(),
        );
        d.push(&bad, |_| panic!());
        d.push(&f[..200], |_| panic!());
        d.push(&f, |x| assert_eq!(x[..], f[6..]));
        assert_eq!((d.good, d.unusual), (1, 1));
        assert!(d.bad >= 3);
    }
}
