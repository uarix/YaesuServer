mod paths;
mod accounts;
mod interfaces;
mod lang;
use lang::tr;
mod audio;
pub static CHECK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn check(args: &[String]) -> Res {
    let name = args.get(2).ok_or("device")?;
    match args[1].as_str() {
        "cat" => {
            let baud = args.get(3).ok_or(tr(23))?.parse::<u32>()?;
            if baud == 0 {
                return Err(tr(23).into());
            }
            hardware::open_cat(name, baud)?;
            Ok(())
        }
        "input" | "output" => audio::check(name, args[1] == "input"),
        "hub" => hub::check(name),
        "ft710" => driver::capture(&mut Log(None, false), false, true).map_err(|e| {
            if e.to_string() == "FT_OpenEx FT4222 A status=2" {
                format!("{} · {e}", tr(79)).into()
            } else {
                e
            }
        }),
        _ => Err("unknown device".into()),
    }
}

mod config;
mod driver;
mod hardware;
mod cat_frames;
mod cat_input;
mod hub;
mod jitter;
mod options;
mod state;
use config::Scope;
mod scope;
mod server;
mod wire;
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    process::Command,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
type Res = Result<(), Box<dyn std::error::Error>>;
struct Log(Option<File>, bool);
fn now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}
impl Log {
    fn copy(&self) -> io::Result<Self> {
        Ok(Self(
            self.0.as_ref().map(File::try_clone).transpose()?,
            self.1,
        ))
    }
    fn line(&mut self, level: &str, s: &str) -> Res {
        if let Some(f) = &mut self.0 {
            let line = format!("{} {} {level} {s}\n", now(), std::process::id());
            if let Err(e)=f.write_all(line.as_bytes()){
                self.0=None;
                eprintln!("file logging disabled: {e}");
            }
        }
        Ok(())
    }
    fn info(&mut self, s: &str) -> Res {
        eprintln!("{s}");
        self.line("INFO", s)
    }
    fn debug(&mut self, s: &str) -> Res {
        if self.1 {
            self.line("DEBUG", s)
        } else {
            Ok(())
        }
    }
}
fn supervise(mut cmd: Command, limit: Duration) -> Res {
    let mut child = cmd.spawn()?;
    let t = Instant::now();
    loop {
        if let Some(s) = child.try_wait()? {
            return if s.success() {
                Ok(())
            } else {
                Err(format!("worker {s}").into())
            };
        }
        if t.elapsed() > limit {
            child.kill()?;
            for _ in 0..20 {
                if child.try_wait()?.is_some() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50))
            }
            return Err("worker timeout, termination requested".into());
        }
        std::thread::sleep(Duration::from_millis(50))
    }
}
fn offline(log: &mut Log, source: Option<&String>) -> Res {
    let bytes = match source {
        Some(path) => fs::read(path)?,
        None => scope::synthetic().to_vec(),
    };
    if bytes.len() != 4096 {
        return Err("需要一个 4096 字节的 FT-710 采样帧".into());
    }
    let mut frames = scope::Frames::new();
    frames.push(&bytes[673..], |_| {});
    for i in 0..5 {
        let mut data = bytes.clone();
        if i == 2 {
            data[4095] ^= 1;
        }
        for part in data.chunks(317) {
            frames.push(part, |f| {
                let p = scope::packet(f);
                assert_eq!(&p[6..], bytes.as_slice());
            });
        }
        log.debug(&format!(
            "block={i} frames={} sync_losses={}",
            frames.count, frames.losses
        ))?;
    }
    if (frames.count, frames.losses) != (4, 1) {
        return Err("frame recovery failed".into());
    }
    log.info("离线通过 · 4 帧完整，1 帧模拟损坏后恢复，解码后报文 4102 字节")
}
fn run() -> Res {
    let mut args: Vec<_> = env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("_check") {
        return check(&args);
    }
    if args.is_empty()
        || matches!(args[0].as_str(), "help" | "--help" | "-h")
        || args.get(1).is_some_and(|a| a == "--help")
    {
        options::help();
        return Ok(());
    }
    let debug = args.iter().any(|a| a == "--debug");
    args.retain(|a| a != "--debug");
    if args.is_empty() {
        return Err("RadioService --help".into());
    }
    if args[0] == "devices" {
        return config::devices();
    }
    let cwd = env::current_dir()?;
    if !matches!(args[0].as_str(), "offline" | "probe" | "_worker") {
        paths::enter()?;
    }
    if args[0] == "validate" {
        options::parse(&args[1..], &cwd)?;
        println!("OK");
        return Ok(());
    }
    let worker = args[0] == "_worker";
    let config = match args[0].as_str() {
        "run" => Some(options::parse(&args[1..], &cwd)?),
        "demo" => {
            let mut cfg = config::Config::load(true)?;
            if args.iter().any(|v| v == "--no-scope") {
                cfg.scope = Scope::Off;
            }
            if let Some(i) = args.iter().position(|v| v == "--bind") {
                let fields = args
                    .get(i + 1..i + 6)
                    .ok_or("demo --bind IP[,IP] CONTROL CAT AUDIO SCOPE")?;
                (cfg.ips, cfg.ports) = accounts::network(
                    &fields[0],
                    [&fields[1], &fields[2], &fields[3], &fields[4]],
                )?;
                if !cfg.ips.iter().all(|ip| ip.is_loopback()) {
                    return Err("demo requires loopback".into());
                }
            }
            Some(cfg)
        }
        _ => None,
    };
    let level = config.as_ref().map_or(0, |c| c.logging);
    let debug = debug || level == 2;
    let path = if worker {
        args.get(1).ok_or("missing log path")?.clone()
    } else if debug || level > 0 {
        fs::create_dir_all("logs")?;
        format!("logs/yaesu-{}-{}.log", now(), std::process::id())
    } else {
        "-".to_owned()
    };
    let file = if path == "-" {
        None
    } else {
        Some(OpenOptions::new().create(true).append(true).open(&path)?)
    };
    let mut log = Log(file, debug);
    log.info(&format!(
        "Yaesu Server {} {} {} mode={} debug={debug} log={path}",
        env!("CARGO_PKG_VERSION"),
        env::consts::OS,
        env::consts::ARCH,
        args[0]
    ))?;
    if args.iter().any(|a| a == "--managed") && !worker {
        std::thread::spawn(|| {
            let mut line = String::new();
            while let Ok(n) = io::stdin().read_line(&mut line) {
                if n == 0 || line.trim() != "check" {
                    break;
                }
                CHECK.store(true, std::sync::atomic::Ordering::Release);
                line.clear();
            }
            hardware::STOP.store(true, std::sync::atomic::Ordering::Relaxed);
        });
    }
    let r = match args[0].as_str() {
        "offline" => offline(&mut log, args.get(1)),
        "_worker" => driver::probe(&mut log, args.len() > 2),
        "run" | "demo" => {
            let default =
                args[0] == "run" && !args.iter().any(|a| a == "--no-config" || a == "--config");
            let _guard = if default {
                Some(state::acquire()?)
            } else {
                None
            };
            ctrlc::set_handler(|| {
                hardware::STOP.store(true, std::sync::atomic::Ordering::Relaxed)
            })?;
            let mut cfg = config.ok_or("missing config")?;
            loop {
                server::serve(cfg, &mut log, &path, default)?;
                if !state::RESTART.swap(false, std::sync::atomic::Ordering::Relaxed) {
                    break Ok(());
                }
                hardware::STOP.store(false, std::sync::atomic::Ordering::Relaxed);
                cfg = options::parse(&args[1..], &cwd)?;
                state::ack()?;
            }
        }
        "probe" => {
            let mut cmd = Command::new(env::current_exe()?);
            cmd.args(["_worker", &path]);
            if debug {
                cmd.arg("--debug");
            }
            supervise(cmd, Duration::from_secs(40))
        }
        _ => Err("RadioService --help".into()),
    };
    if let Err(e) = &r {
        log.line("ERROR", &e.to_string())?
    } else {
        log.info("完成")?
    }
    r
}
fn main() {
    let r = run();
    if let Err(e) = &r {
        eprintln!("{e}")
    }
    if r.is_err() {
        std::process::exit(1)
    }
}
#[test]
#[ignore]
fn stall() {
    std::thread::sleep(Duration::from_secs(8))
}
#[test]
fn watchdog() {
    let mut c = Command::new(env::current_exe().unwrap());
    c.args(["--ignored", "--exact", "stall"]);
    assert!(supervise(c, Duration::from_millis(300))
        .unwrap_err()
        .to_string()
        .contains("timeout"))
}
mod ptt;

