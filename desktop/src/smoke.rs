use super::*;
pub(super) fn setup(p: &Panel, configured: bool) {
    if env::args().any(|a| a == "--smoke") && env::args().any(|a| a == "--tray-test") && !configured
    {
        p.set_first_run(false);
        p.set_page(22);
        p.set_names(model(vec!["test".into()]));
        for i in 0..3 {
            let weak = p.as_weak();
            slint::Timer::single_shot(Duration::from_millis(500 + 1000 * i), move || {
                let p = weak.upgrade().unwrap();
                p.hide().unwrap();
                let weak = p.as_weak();
                slint::Timer::single_shot(Duration::from_millis(300), move || {
                    let p = weak.upgrade().unwrap();
                    show_settings(&p);
                });
            });
        }
        slint::Timer::single_shot(Duration::from_millis(3800), || {
            let _ = slint::quit_event_loop();
        });
    } else if env::args().any(|a| a == "--smoke") {
        if env::args().any(|a| a == "--wizard-test")
            && !configured
            && !std::path::Path::new("server.conf").exists()
        {
            p.set_scope_idx(0);
            p.invoke_advance();
            assert_eq!(p.get_page(), 30);
            p.invoke_advance();
            assert_eq!(p.get_page(), 22);
            p.set_user("test".into());
            p.set_pass("short".into());
            p.invoke_apply();
            assert!(!p.get_error().is_empty() && !std::path::Path::new("server.conf").exists());
            p.set_pass("test-radio".into());
            p.invoke_apply();
            assert!(!p.get_first_run());
            let weak = p.as_weak();
            slint::Timer::single_shot(Duration::from_millis(850), move || {
                let p = weak.upgrade().unwrap();
                if p.get_status().starts_with(tr(19)) {
                    let _ = fs::write("wizard.ok", "ready");
                }
                p.invoke_quit();
            });
        } else if env::args().any(|a| a == "--radio") {
            if env::args().any(|a| a == "--hub") {
                p.set_scope_idx(2);
            }
            p.set_page(31);
            if env::args().any(|a| a == "--test-devices") {
                let w = p.as_weak();
                slint::Timer::single_shot(Duration::from_millis(450), move || {
                    let p = w.upgrade().unwrap();
                    p.set_scope_idx(1);
                    p.invoke_test_devices();
                });
            }
        } else if env::args().any(|a| a == "--users") {
            p.set_page(22);
            p.set_first_run(false);
            p.set_names(model(vec![
                "12345".into(),
                "operator".into(),
                "radio".into(),
            ]));
            if env::args().any(|a| a == "--change") {
                p.set_action(2);
                p.set_user("operator".into());
            }
            if env::args().any(|a| a == "--delete") {
                p.set_action(3);
                p.set_user("operator".into());
            }
        } else if env::args().any(|a| a == "--network") {
            p.set_page(30);
            p.set_ports_open(env::args().any(|a| a == "--ports"));
        } else if env::args().any(|a| a == "--create") {
            p.set_page(22);
        } else if env::args().any(|a| a == "--picker") {
            p.set_page(31);
            let weak = p.as_weak();
            slint::Timer::single_shot(Duration::from_millis(150), move || {
                if let Some(p) = weak.upgrade() {
                    p.set_picker(4);
                }
            });
        }
        let weak = p.as_weak();
        slint::Timer::single_shot(
            Duration::from_millis(if env::args().any(|a| a == "--test-devices") {
                3500
            } else {
                1200
            }),
            move || {
                if let Some(p) = weak.upgrade() {
                    let _ = p.window().take_snapshot().map(|img| {
                        let _ = fs::write("size.txt", format!("{} {}", img.width(), img.height()));
                        fs::write("snapshot.rgba", img.as_bytes())
                    });
                }
                let _ = slint::quit_event_loop();
            },
        );
    }
}
