use crate::*;
use std::{
    io::Read,
    process::Stdio,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::*,
        Arc,
    },
    thread,
};
pub static STOP: AtomicBool = AtomicBool::new(false);
pub fn stopped() -> bool {
    STOP.load(Ordering::Relaxed)
}
pub type Frame = Arc<crossbeam_queue::ArrayQueue<[u8; 4096]>>;
pub fn scope_worker(path: String, frames: Frame, mut log: Log) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        while !stopped() {
            let r = (|| -> Res {
                let mut cmd = Command::new(env::current_exe()?);
                cmd.args(["_worker", &path, "live"])
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped());
                if log.1 {
                    cmd.arg("--debug");
                }
                let mut child = cmd.spawn()?;
                let mut out = child.stdout.take().unwrap();
                let q = frames.clone();
                let (tx, rx) = sync_channel(1);
                thread::spawn(move || {
                    let mut buf = [0; 4096];
                    while out.read_exact(&mut buf).is_ok() {
                        q.force_push(buf);
                        if let Err(TrySendError::Disconnected(_)) = tx.try_send(()) {
                            break;
                        }
                    }
                });
                let mut last = Instant::now();
                let mut timeout = 20;
                let _ = log.info(&format!("scope pid={} waiting for frames", child.id()));
                while !stopped() {
                    match rx.recv_timeout(Duration::from_millis(100)) {
                        Ok(()) => {
                            if timeout == 20 {
                                let _ = log.info("scope synchronized");
                            }
                            timeout = 5;
                            last = Instant::now()
                        }
                        Err(RecvTimeoutError::Timeout) if last.elapsed().as_secs() < timeout => {
                            continue
                        }
                        Err(e) => {
                            let _ = log.info(&format!(
                                "scope worker {e:?} no frame for {:?}, restart",
                                last.elapsed()
                            ));
                            break;
                        }
                    }
                }
                drop(child.stdin.take());
                for _ in 0..40 {
                    if child.try_wait()?.is_some() {
                        return Ok(());
                    }
                    thread::sleep(Duration::from_millis(50));
                }
                let _ = log.info("scope unresponsive, terminating worker");
                let _ = child.kill();
                child.wait()?;
                Ok(())
            })();
            if let Err(e) = r {
                let _ = log.info(&format!("scope {e}"));
            }
            for _ in 0..50 {
                if stopped() {
                    return;
                }
                thread::sleep(Duration::from_millis(100))
            }
        }
    })
}
pub enum Cat {
    Write(Vec<u8>),
    Key(ptt::Lease),
}
// Match YaesuView's QSerialPort::HardwareControl, including on reconnect.
pub fn open_cat(name: &str, baud: u32) -> serialport::Result<Box<dyn serialport::SerialPort>> {
    let builder = serialport::new(name, baud)
        .data_bits(serialport::DataBits::Eight)
        .stop_bits(serialport::StopBits::One)
        .parity(serialport::Parity::None)
        .flow_control(serialport::FlowControl::Hardware)
        .timeout(Duration::from_millis(5))
        .dtr_on_open(false);
    #[cfg(not(windows))]
    {
        builder.open()
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Devices::Communication::*;
        let port = builder.open_native()?;
        let handle = port.as_raw_handle();
        // serialport 4.8 enables CTS but leaves RTS permanently asserted.
        // Win32 DCB.fRtsControl occupies bits 12..13. Select RTS_CONTROL_HANDSHAKE.
        const RTS_MASK: u32 = 3 << 12;
        const RTS_HANDSHAKE: u32 = 2 << 12;
        // The handle is borrowed from port and both structs remain live across the calls.
        unsafe {
            let mut dcb: DCB = std::mem::zeroed();
            dcb.DCBlength = std::mem::size_of::<DCB>() as u32;
            let mut timeouts: COMMTIMEOUTS = std::mem::zeroed();
            if GetCommState(handle, &mut dcb) == 0 || GetCommTimeouts(handle, &mut timeouts) == 0 {
                return Err(io::Error::last_os_error().into());
            }
            dcb._bitfield = (dcb._bitfield & !RTS_MASK) | RTS_HANDSHAKE;
            // Keep reads responsive while allowing slow UARTs time to drain writes.
            timeouts.WriteTotalTimeoutConstant = 100;
            if SetCommState(handle, &dcb) == 0 || SetCommTimeouts(handle, &timeouts) == 0 {
                return Err(io::Error::last_os_error().into());
            }
        }
        Ok(Box::new(port))
    }
}
pub fn serial(
    name: String,
    baud: u32,
    link: Sender<Option<SyncSender<Cat>>>,
    tx: SyncSender<Vec<u8>>,
    memory_size: Arc<std::sync::atomic::AtomicUsize>,
    mut log: Log,wake:Arc<mio::Waker>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut ptt = crate::ptt::Ptt::default();
        while !stopped() {
            let r = (|| -> Res {
                let mut port = open_cat(&name, baud)?;
                let mut replies = cat_frames::Replies::new();
                log.info(&format!("CAT {name} {baud} connected 8N1 RTS/CTS"))?;
                let mut report = Instant::now();
                let (mut sent, mut received) = (0u64, 0u64);
                let mut buf = [0; 4096];
                if ptt.active {
                    ptt.release(&mut port)?;
                    log.info("CAT reconnect TX0 written")?;
                }
                // Each connection owns its queue. Never replay writes across reconnects.
                let (commands, rx) = sync_channel(128);
                let mut active: Option<ptt::Lease> = None;
                link.send(Some(commands))?; let _=wake.wake();
                loop {
                    loop {
                        if active
                            .as_ref()
                            .is_some_and(|k| !k.valid(Instant::now(), false))
                        {
                            ptt.release(&mut port)?;
                            active = None;
                            log.info("CAT release TX0 written")?;
                        }
                        let msg = match rx.try_recv() {
                            Ok(msg) => msg,
                            Err(TryRecvError::Empty) => break,
                            Err(TryRecvError::Disconnected) => {
                                ptt.release(&mut port)?;
                                return Err("CAT queue closed".into());
                            }
                        };
                        match msg {
                            Cat::Write(v) => {
                                if v.starts_with(b"E9") {
                                    // The payload is opaque, including any apparent TX strings.
                                    // Keep each OS write within the serial timeout.
                                    use std::io::Write;
                                    for block in v.chunks((baud as usize / 250).clamp(8,256)) {
                                        port.write_all(block)?;
                                    }
                                    sent+=v.len() as u64;
                                    continue;
                                }
                                if let Err(e) = ptt.write(&mut port, &v) {
                                    return Err(format!(
                                        "write failed: {e}, CTS={:?}",
                                        port.read_clear_to_send()
                                    )
                                    .into());
                                }
                                sent += v.len() as u64;
                                if log.1 && diagnostic(&v) {
                                    log.debug(&format!(
                                        "CAT {name} {baud} wrote {}",
                                        String::from_utf8_lossy(&v)
                                    ))?;
                                }
                            }
                            Cat::Key(key) => {
                                if !stopped() && key.valid(Instant::now(), false) {
                                    if active.is_some() {
                                        ptt.release(&mut port)?;
                                    }
                                    ptt.write(&mut port, b"TX1;")?;
                                    active = Some(key);
                                }
                            }
                        }
                    }
                    if stopped() {
                        if ptt.active {
                            ptt.release(&mut port)?;
                        }
                        return Ok(());
                    }
                    if log.1 && report.elapsed() >= Duration::from_secs(2) {
                        log.debug(&format!("CAT {name} {baud} CTS={:?} sent_bytes={sent} received_bytes={received}", port.read_clear_to_send()))?;
                        report = Instant::now();
                    }
                    match port.read(&mut buf) {
                        Ok(0) => return Err("serial EOF".into()),
                        Ok(n) => {
                            received += n as u64;
                            let mut dropped = 0;
                            let bad = replies.push(
                                &buf[..n],
                                memory_size.load(Ordering::Relaxed),
                                Instant::now(),
                                |frame| {
                                    if log.1 && diagnostic(frame) {
                                        let _ = log.debug(&format!(
                                            "CAT {name} {baud} read {}",
                                            String::from_utf8_lossy(frame)
                                        ));
                                    } else if log.1 && frame.starts_with(b"SPM") {
                                        let sum = frame[..14]
                                            .iter()
                                            .fold(0u8, |sum, v| sum.wrapping_add(*v));
                                        let _ = log.debug(&format!(
                                            "CAT SPM PO={} bcc_ok={}",
                                            frame[5],
                                            sum == frame[14]
                                        ));
                                    }
                                    if tx.try_send(frame.to_vec()).is_err() {
                                        dropped += 1;
                                    }
                                },
                            );
                            let _=wake.wake();
                            if bad + dropped > 0 {
                                log.info(&format!("CAT RX malformed={bad} dropped={dropped}"))?;
                            }
                        }
                        Err(e) if e.kind() == io::ErrorKind::TimedOut => {}
                        Err(e) => return Err(e.into()),
                    }
                }
            })();
            if let Err(e) = r {
                if link.send(None).is_err() {
                    return;
                }
                let _=wake.wake();
                let _ = log.info(&format!(
                    "CAT {name} {e} retry 3s, pending TX0={}",
                    ptt.active
                ));
                for _ in 0..30 {
                    if stopped() {
                        return;
                    }
                    thread::sleep(Duration::from_millis(100))
                }
            }
        }
    })
}

fn diagnostic(cmd: &[u8]) -> bool {
    matches!(
        cmd.get(..2),
        Some(b"AI" | b"PS" | b"SS" | b"SH" | b"PC" | b"RM" | b"TX")
    ) && cmd.iter().all(|c| c.is_ascii_graphic())
}
