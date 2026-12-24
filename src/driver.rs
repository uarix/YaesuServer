use crate::{scope::Frames, Log, Res};
use libloading::Library;
use std::{ffi::c_void, time::Instant};
type H = *mut c_void;
type Close = unsafe extern "system" fn(H) -> u32;
type Open = unsafe extern "system" fn(*const u8, u32, *mut H) -> u32;
type Timeout = unsafe extern "system" fn(H, u32, u32) -> u32;
type Init = unsafe extern "system" fn(H, i32, i32, i32, i32, u8) -> u32;
type Clock = unsafe extern "system" fn(H, i32) -> u32;
type Read = unsafe extern "system" fn(H, *mut u8, u16, *mut u16, i32) -> u32;
pub fn probe(log: &mut Log, live: bool) -> Res {
    capture(log, live, false)
}
pub fn capture(log: &mut Log, live: bool, once: bool) -> Res {
    if live {
        ctrlc::set_handler(|| {
            crate::hardware::STOP.store(true, std::sync::atomic::Ordering::Relaxed)
        })?;
        std::thread::spawn(|| {
            use std::io::Read;
            let _ = std::io::stdin().read(&mut [0u8; 1]);
            crate::hardware::STOP.store(true, std::sync::atomic::Ordering::Relaxed);
        });
    }
    let names = if cfg!(windows) {
        ("ftd2XX.dll", "LibFT4222-64.dll")
    } else if cfg!(target_os = "macos") {
        ("libftd2xx.dylib", "libft4222.dylib")
    } else {
        ("libft4222.so", "libft4222.so")
    };
    let dir = std::env::current_exe()?.parent().unwrap().to_owned();
    let mut frames = Frames::new();
    // Only load trusted, matching vendor libraries beside this executable.
    // Both modules stay alive until all calls, including cleanup, finish.
    unsafe {
        log.info("load D2XX + LibFT4222")?;
        let separate = if names.0 == names.1 {
            None
        } else {
            Some(Library::new(dir.join(names.0))?)
        };
        let spi = Library::new(dir.join(names.1))?;
        let d = separate.as_ref().unwrap_or(&spi);
        let open = d.get::<Open>(b"FT_OpenEx")?;
        let close = d.get::<Close>(b"FT_Close")?;
        let timeouts = d.get::<Timeout>(b"FT_SetTimeouts")?;
        let init = spi.get::<Init>(b"FT4222_SPIMaster_Init")?;
        let clock = spi.get::<Clock>(b"FT4222_SetClock")?;
        let read = spi.get::<Read>(b"FT4222_SPIMaster_SingleRead")?;
        let stop = spi.get::<Close>(b"FT4222_UnInitialize")?;
        macro_rules! call {
            ($name:expr,$op:expr) => {{
                let trace = !live || !$name.starts_with("SingleRead");
                if trace {
                    log.debug(&format!("begin {}", $name))?;
                }
                let t = Instant::now();
                let status = $op;
                if trace || status != 0 || t.elapsed().as_millis() > 250 {
                    log.debug(&format!(
                        "end {} status={} us={}",
                        $name,
                        status,
                        t.elapsed().as_micros()
                    ))?;
                }
                if status != 0 {
                    return Err(format!("{} status={}", $name, status).into());
                }
            }};
        }
        let mut h = std::ptr::null_mut();
        call!(
            "FT_OpenEx FT4222 A",
            open(b"FT4222 A\0".as_ptr(), 2, &mut h)
        );
        if h.is_null() {
            return Err("null FTDI handle".into());
        }
        let mut active = false;
        let result = (|| -> Res {
            call!("FT_SetTimeouts", timeouts(h, 500, 500));
            call!("SPI mode3 div16", init(h, 1, 4, 1, 1, 1));
            active = true;
            call!("clock 48MHz", clock(h, 2));
            let mut buf = [0u8; 8192];
            let start = Instant::now();
            let mut last = start;
            let mut report = start;
            while !crate::hardware::stopped() && (live || start.elapsed().as_secs() < 15) {
                let mut n = 0;
                call!(
                    "SingleRead endTransaction=1",
                    read(h, buf.as_mut_ptr(), 8192, &mut n, 1)
                );
                let old = frames.count;
                let mut failure = None;
                frames.push(
                    buf.get(..n as usize).ok_or("invalid read length")?,
                    |frame| {
                        if live {
                            use std::io::Write;
                            failure = std::io::stdout().write_all(frame).err();
                        }
                    },
                );
                if let Some(e) = failure {
                    return Err(e.into());
                }
                if !live || report.elapsed().as_secs() >= 5 {
                    report = Instant::now();
                    log.debug(&format!(
                        "bytes={n} frames={} sync_losses={}",
                        frames.count, frames.losses
                    ))?;
                }
                if frames.count != old {
                    if once {
                        return Ok(());
                    }
                    last = Instant::now()
                } else if last.elapsed().as_secs() >= 3 {
                    return Err(crate::tr(77).into());
                }
                if n == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(10))
                }
            }
            log.info(&format!(
                "frames={} sync_losses={}",
                frames.count, frames.losses
            ))
        })();
        let _ = log.debug("begin UnInitialize");
        let u = if active { stop(h) } else { 0 };
        let _ = log.debug(&format!("UnInitialize={u} begin Close"));
        let c = close(h);
        log.debug(&format!("Close={c}"))?;
        result?;
        if u != 0 || c != 0 {
            return Err("driver cleanup failed".into());
        }
    }
    Ok(())
}
