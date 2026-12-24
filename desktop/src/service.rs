use super::*;
pub(super) fn pixels(rgb: [u8; 3]) -> Vec<u8> {
    let mut pixels = include_bytes!("../assets/tray.rgba").to_vec();
    for (n, p) in pixels.chunks_exact_mut(4).enumerate() {
        let x = n as i32 % 32 - 25;
        let y = n as i32 / 32 - 25;
        let r = x * x + y * y;
        if r <= 42 {
            p[3] = 255;
            p[..3].copy_from_slice(if r <= 26 { &rgb } else { &[255; 3] });
        }
    }
    pixels
}
#[cfg(not(target_os = "linux"))]
fn icon(rgb: [u8; 3]) -> Icon {
    Icon::from_rgba(pixels(rgb), 32, 32).unwrap()
}
fn start() -> io::Result<(Child, mpsc::Receiver<String>)> {
    let mut child = command()
        .args(["run", "--managed"])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let err = child.stderr.take().unwrap();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for line in io::BufReader::new(err).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    Ok((child, rx))
}
fn open(window: &mut Option<SettingsWindow>, runtime: &Runtime) {
    runtime.closed.set(false);
    if window.is_none() {
        match create_settings(runtime) {
            Ok(w) => *window = Some(w),
            Err(e) => {
                eprintln!("settings: {e}");
                if !runtime.hide.get() {
                    runtime.quitting.set(true);
                }
                return;
            }
        }
    }
    if let Some(w) = window {
        show_settings(&w.p);
    }
}

pub(super) fn listen(
    runtime: Runtime,
    initial: bool,
) -> Result<slint::Timer, Box<dyn std::error::Error>> {
    let quitting = runtime.quitting.clone();
    let restart = runtime.restart.clone();
    let hide = runtime.hide.clone();
    #[cfg(target_os = "linux")]
    let tray = linux_tray::Tray::new();
    #[cfg(target_os = "linux")]
    hide.set(tray.available());
    #[cfg(not(target_os = "linux"))]
    let (tray, state_item, settings, exit) = {
        let menu = Menu::new();
        let state = MenuItem::new(tr(18), false, None);
        let settings = MenuItem::new(tr(17), true, None);
        let exit = MenuItem::new(tr(16), true, None);
        menu.append_items(&[&state, &settings, &exit])?;
        let tray = TrayIconBuilder::new()
            .with_icon(icon([100; 3]))
            .with_tooltip("Yaesu Server")
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .ok();
        (tray, state, settings, exit)
    };
    #[cfg(not(target_os = "linux"))]
    hide.set(tray.is_some());
    let mut window = None;
    if initial || !hide.get() {
        open(&mut window, &runtime);
    }
    let timer = slint::Timer::default();

    let mut service: Option<(Child, mpsc::Receiver<String>)> = None;
    let mut last = String::new();
    let mut status = 18usize;
    let mut addr = String::new();
    let mut previous = String::new();
    let mut test = diagnostics::Session::default();
    let mut restoring = false;
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(100),
        move || {
            let mut show = fs::remove_file("desktop.show").is_ok();
            if runtime.closed.get() && !test.busy() && !env::args().any(|a| a == "--smoke") {
                window = None;
                runtime.closed.set(false);
            }
            #[cfg(windows)]
            if state::installer_exit() {
                quitting.set(true);
            }
            #[cfg(target_os = "linux")]
            {
                use linux_tray::Event;
                for event in tray.events() {
                    match event {
                        Event::Open => show = true,
                        Event::Quit => quitting.set(true),
                        Event::Online(up) => {
                            hide.set(up);
                            if !up && !quitting.get() {
                                show = true;
                            }
                        }
                    }
                }
                if !tray.available() && hide.replace(false) && !quitting.get() {
                    show = true;
                }
            }
            #[cfg(not(target_os = "linux"))]
            {
                while let Ok(evt) = TrayIconEvent::receiver().try_recv() {
                    if matches!(
                        evt,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        show = true;
                    }
                }
                while let Ok(evt) = MenuEvent::receiver().try_recv() {
                    if evt.id == *settings.id() {
                        show = true;
                    } else if evt.id == *exit.id() {
                        quitting.set(true)
                    }
                }
            }
            if show {
                open(&mut window, &runtime);
                previous.clear();
            }
            if let Some(w) = &window {
                if let Ok(plan) = w.checks.try_recv() {
                    test.begin(
                        &w.p,
                        plan,
                        service.as_mut().and_then(|(c, _)| c.stdin.as_mut()),
                        restart.get() || status == 32,
                    );
                }
            }
            if let Some((child, rx)) = &mut service {
                if quitting.get() || restart.get() {
                    drop(child.stdin.take());
                }
                let exited = matches!(child.try_wait(), Ok(Some(_)));
                let mut drained = false;
                loop {
                    let msg = match rx.try_recv() {
                        Ok(line) => line,
                        Err(mpsc::TryRecvError::Disconnected) => {
                            drained = true;
                            break;
                        }
                        Err(_) => break,
                    };
                    let (code, peer) = msg.split_once(' ').unwrap_or((&msg, ""));
                    status = match code {
                        "@busy" => {
                            if let Some(w) = &window {
                                test.refuse(&w.p);
                            }
                            continue;
                        }
                        "@paused" => {
                            test.released = true;
                            continue;
                        }
                        "@idle" => {
                            if hide.get() && status == 32 && !restoring {
                                if let Some(w) = &window {
                                    let _ = w.p.hide();
                                }
                                runtime.closed.set(true);
                            }
                            restoring = false;
                            19
                        }
                        "@online" => 20,
                        "@tx" => 21,
                        _ => {
                            last = msg;
                            continue;
                        }
                    };
                    addr = peer.to_owned();
                }
                if exited && drained {
                    service = None;
                    status = 18;
                    addr.clear();
                    if !quitting.get() && !restart.get() && !test.released {
                        open(&mut window, &runtime);
                        if let Some(w) = &window {
                            w.p.set_error(format!("{} · {}", tr(28), last).into());
                        }
                    }
                }
            }
            if service.is_none() {
                if quitting.get() {
                    let _ = slint::quit_event_loop();
                    return;
                }
                if window.as_ref().is_some_and(|w| test.poll(&w.p)) {
                    restoring = true;
                    restart.set(true);
                }
                if restart.replace(false) {
                    match start() {
                        Ok(s) => {
                            service = Some(s);
                            status = 32;
                            last.clear()
                        }
                        Err(e) => {
                            open(&mut window, &runtime);
                            if let Some(w) = &window {
                                w.p.set_error(e.to_string().into());
                            }
                        }
                    }
                }
            }
            runtime.owned.set(service.is_some());
            if service.is_none() {
                (status, addr) = state::snapshot();
            }
            if let Some(w) = &window {
                w.p.set_running(status != 18);
            }
            runtime.tx.set(status == 21);
            let label = format!("{} {}", tr(status), addr);
            if previous != label {
                let rgb = match status {
                    19 => [35, 120, 225],
                    20 => [12, 169, 99],
                    21 => [230, 45, 40],
                    _ => [110, 120, 130],
                };
                if let Some(w) = &window {
                    w.p.set_status(label.as_str().into());
                    w.p.set_dot(slint::Color::from_rgb_u8(rgb[0], rgb[1], rgb[2]));
                }
                #[cfg(target_os = "linux")]
                tray.update(&label, rgb);
                #[cfg(not(target_os = "linux"))]
                {
                    state_item.set_text(&label);
                    if let Some(t) = &tray {
                        let _ = t.set_icon(Some(icon(rgb)));
                        let _ = t.set_tooltip(Some(format!("Yaesu Server · {label}")));
                    }
                }
                previous = label;
            }
        },
    );
    Ok(timer)
}
