#![cfg_attr(windows, windows_subsystem = "windows")]
#[path = "../../src/accounts.rs"]
mod accounts;
#[path = "../../src/interfaces.rs"]
mod interfaces;
#[path = "../../src/lang.rs"]
mod lang;
#[path = "../../src/paths.rs"]
mod paths;
use lang::tr;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::{
    cell::Cell,
    collections::HashMap,
    env, fs,
    io::{self, BufRead, Write},
    process::{Child, Command, Stdio},
    rc::Rc,
    sync::mpsc,
    thread,
    time::Duration,
};
#[cfg(target_os = "linux")]
mod linux_tray;
#[cfg(not(target_os = "linux"))]
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem},
    Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent,
};
slint::slint! {export {Panel} from "ui/view.slint";}
mod autostart;
mod devices;
mod diagnostics;
mod network;
mod service;
mod settings;
mod smoke;
#[path = "../../src/state.rs"]
mod state;
mod users;
mod window;
mod wizard;
use devices::choices;
use network::{addresses, check_binding};
use settings::save;
use users::names;
use window::show_settings;
fn command() -> Command {
    let mut c = Command::new(
        env::current_exe()
            .unwrap()
            .with_file_name(format!("RadioService{}", env::consts::EXE_SUFFIX)),
    );
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    c
}
type List = ModelRc<SharedString>;
fn model(v: Vec<SharedString>) -> List {
    Rc::new(VecModel::from(v)).into()
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    paths::enter()?;
    let cli = (!env::args().any(|a| a == "--tray")
        && std::io::IsTerminal::is_terminal(&io::stdin()))
        || env::args().any(|a| a == "--cli")
        || cfg!(target_os = "linux")
            && env::var_os("DISPLAY").is_none()
            && env::var_os("WAYLAND_DISPLAY").is_none();
    if cli {
        #[cfg(windows)]
        unsafe {
            extern "system" {
                fn AttachConsole(id: u32) -> i32;
            }
            AttachConsole(u32::MAX);
        }
        return wizard::run();
    }
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open("desktop.lock")?;
    if fs2::FileExt::try_lock_exclusive(&lock).is_err() {
        if !env::args().any(|a| a == "--tray") {
            let _ = fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open("desktop.show");
        }
        return Ok(());
    }
    env::set_var("SLINT_BACKEND", "winit-software");
    let configured = fs::read_to_string("server.conf")
        .ok()
        .and_then(|v| accounts::read(&v).ok())
        .is_some_and(|u| !u.is_empty());
    let external = state::running();
    let runtime = Runtime {
        restart: Rc::new(Cell::new(configured && !external)),
        ..Runtime::default()
    };
    let show = !configured
        || (external && !env::args().any(|a| a == "--tray"))
        || env::args().any(|a| a == "--smoke");
    let _timer = service::listen(runtime, show)?;
    slint::run_event_loop_until_quit()?;
    Ok(())
}

#[derive(Default, Clone)]
struct Runtime {
    restart: Rc<Cell<bool>>,
    quitting: Rc<Cell<bool>>,
    tx: Rc<Cell<bool>>,
    owned: Rc<Cell<bool>>,
    hide: Rc<Cell<bool>>,
    closed: Rc<Cell<bool>>,
}
struct SettingsWindow {
    p: Panel,
    checks: mpsc::Receiver<diagnostics::Plan>,
}
fn create_settings(runtime: &Runtime) -> Result<SettingsWindow, Box<dyn std::error::Error>> {
    let p = Panel::new()?;
    window::init(&p);
    p.set_autostart(autostart::enabled()?);
    let saved = fs::read_to_string("server.conf").unwrap_or_default();
    let cfg: HashMap<_, _> = saved.lines().filter_map(|l| l.split_once('=')).collect();
    p.set_ip(cfg.get("ip").copied().unwrap_or("127.0.0.1").into());
    p.set_port(cfg.get("control_port").copied().unwrap_or("50000").into());
    p.set_cp(cfg.get("cat_port").copied().unwrap_or("50001").into());
    p.set_ap(cfg.get("audio_port").copied().unwrap_or("50002").into());
    p.set_sp(cfg.get("scope_port").copied().unwrap_or("50003").into());
    p.set_baud(cfg.get("baud").copied().unwrap_or("38400").into());
    p.set_page(30);
    let users = Rc::new(std::cell::RefCell::new(
        accounts::read(&saved).unwrap_or_default(),
    ));
    users::bind(&p, &users);
    network::bind(&p, &cfg);
    devices::bind(&p, &cfg);
    let configured = !users.borrow().is_empty();
    p.set_first_run(!configured);
    p.set_page(31);
    let weak = p.as_weak();
    p.on_advance(move || {
        if let Some(p) = weak.upgrade() {
            p.set_error("".into());
            if p.get_page() == 31 {
                if p.get_scope_idx() == 2
                    && (p.get_hub_idx() == 0 || p.get_hub_idx() == p.get_cat_idx())
                {
                    p.set_error(tr(71).into());
                    return;
                }
                if p.get_baud().parse::<u32>().unwrap_or(0) == 0 {
                    p.set_error(tr(23).into());
                    return;
                }
                p.set_page(30);
            } else {
                if !check_binding(&p) {
                    return;
                }
                if let Err(e) = accounts::network(
                    &p.get_ip(),
                    [&p.get_port(), &p.get_cp(), &p.get_ap(), &p.get_sp()],
                ) {
                    if e == tr(40) {
                        p.set_ports_open(true);
                    }
                    p.set_error(e.into());
                    return;
                }
                p.set_page(22);
            }
        }
    });
    let weak = p.as_weak();
    let managed = runtime.owned.clone();
    let apply = runtime.restart.clone();
    let tx = runtime.tx.clone();
    p.on_apply(move || {
        if let Some(p) = weak.upgrade() {
            if tx.get() {
                p.set_error(tr(29).into());
                return;
            }
            if !check_binding(&p) {
                return;
            }
            if p.get_first_run() {
                if p.get_baud().parse::<u32>().unwrap_or(0) == 0 {
                    p.set_page(31);
                    p.set_error(tr(23).into());
                    return;
                }
                if let Err(e) = accounts::network(
                    &p.get_ip(),
                    [&p.get_port(), &p.get_cp(), &p.get_ap(), &p.get_sp()],
                ) {
                    p.set_page(30);
                    if e == tr(40) {
                        p.set_ports_open(true);
                    }
                    p.set_error(e.into());
                    return;
                }
                let name = p.get_user().to_string();
                match accounts::hash(&name, &p.get_pass()) {
                    Ok(hash) => {
                        users.borrow_mut().insert(name, hash);
                        names(&p, &users.borrow());
                        p.set_first_run(false);
                    }
                    Err(e) => {
                        p.set_error(e.into());
                        return;
                    }
                }
            }
            match save(&p, &users.borrow()) {
                Ok(()) => {
                    p.set_error("".into());
                    p.set_pending(false);
                    if p.get_only_save() {
                        p.set_status(tr(85).into());
                        p.set_page(31);
                    } else if state::running() && !managed.get() {
                        if let Err(e) = state::request() {
                            p.set_error(e.to_string().into())
                        }
                    } else {
                        apply.set(true)
                    }
                }
                Err(e) => p.set_error(e.to_string().into()),
            }
        }
    });
    let checks = diagnostics::bind(&p);
    let quit = runtime.quitting.clone();
    p.on_quit(move || quit.set(true));
    let r = runtime.clone();
    p.window().on_close_requested(move || {
        if !r.hide.get() {
            r.quitting.set(true)
        }
        r.closed.set(true);
        slint::CloseRequestResponse::HideWindow
    });
    smoke::setup(&p, configured);
    Ok(SettingsWindow { p, checks })
}
