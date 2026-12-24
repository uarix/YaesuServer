use super::*;
pub(super) fn show_settings(p: &Panel) {
    if let Err(e) = p.show() {
        eprintln!("Cannot show settings: {e}");
        return;
    }
    p.window().set_minimized(false);
    let size = p.window().size().to_logical(p.window().scale_factor());
    if size.width < 499. || size.height < 509. {
        p.window().set_size(slint::LogicalSize::new(500., 510.));
    }
    repaint_window(p);
}

fn repaint_window(p: &Panel) {
    // A redraw request alone still permits partial presentation of a reused buffer.
    p.set_repaint(true);
    p.window().request_redraw();
    let weak = p.as_weak();
    slint::Timer::single_shot(Duration::from_millis(80), move || {
        if let Some(p) = weak.upgrade() {
            p.set_repaint(false);
            p.window().request_redraw();
        }
    });
}

pub(super) fn init(p: &Panel) {
    use slint::winit_030::{
        winit::event::WindowEvent, WinitWindowAccessor, WinitWindowEventResult,
    };
    let weak = p.as_weak();
    p.window().on_winit_window_event(move |_, event| {
        if matches!(
            event,
            WindowEvent::Focused(true)
                | WindowEvent::Occluded(false)
                | WindowEvent::ScaleFactorChanged { .. }
                | WindowEvent::Resized(_)
        ) {
            if let Some(p) = weak.upgrade() {
                repaint_window(&p);
            }
        }
        WinitWindowEventResult::Propagate
    });
    p.on_port_role(|desc| {
        let s = desc.to_ascii_lowercase();
        if s.contains("enhanced") {
            "   Enhanced".into()
        } else if s.contains("standard") {
            "   Standard".into()
        } else {
            SharedString::default()
        }
    });
    let ja = lang::preferred().starts_with("ja");
    p.set_symbols(accounts::SYMBOLS.into());
    let family = if cfg!(windows) {
        if ja {
            "Yu Gothic UI"
        } else {
            "Microsoft YaHei UI"
        }
    } else if cfg!(target_os = "macos") {
        if ja {
            "Hiragino Sans"
        } else {
            "PingFang SC"
        }
    } else if ja {
        "Noto Sans CJK JP"
    } else {
        "Noto Sans CJK SC"
    };
    p.set_family(family.into());
    if env::args().any(|a| a == "--smoke") {
        p.invoke_preview(env::args().any(|a| a == "--light"));
    }
    let labels = |ids: Vec<usize>| model(ids.into_iter().map(|i| tr(i).into()).collect());
    p.set_labels(labels((0..lang::LABELS.len()).collect()));
    p.set_scope_items(labels(vec![10, 11, 69]));
    p.set_logs_items(labels(vec![10, 12, 13]));
}
