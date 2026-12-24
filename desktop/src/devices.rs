use super::*;
fn selected(m: List, i: i32) -> String {
    if i <= 0 {
        "-".into()
    } else {
        m.row_data(i as usize).unwrap_or_default().to_string()
    }
}
fn scan(p: &Panel, values: [String; 4]) {
    let output = command().arg("devices").output();
    let out = output
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    for (i, key) in ["cat", "input", "output"].iter().enumerate() {
        let mut details = vec![SharedString::default()];
        let mut items = vec![SharedString::from(tr(10))];
        for line in out.lines() {
            if let Some((k, name)) = line.split_once('\t') {
                if k == *key {
                    let name = if i == 0 {
                        let (port, desc) = name.split_once('\t').unwrap_or((name, ""));
                        details.push(desc.into());
                        port
                    } else {
                        name
                    };
                    items.push(name.into())
                }
            }
        }
        let old = &values[i];
        let idx = if old == "-" || old.is_empty() {
            0
        } else {
            items
                .iter()
                .position(|v| v.as_str() == old)
                .unwrap_or_else(|| {
                    items.push(old.as_str().into());
                    items.len() - 1
                }) as i32
        };
        match i {
            0 => {
                let hub = &values[3];
                let hi = if hub == "-" || hub.is_empty() {
                    0
                } else {
                    items
                        .iter()
                        .position(|v| v.as_str() == hub)
                        .unwrap_or_else(|| {
                            items.push(hub.as_str().into());
                            items.len() - 1
                        })
                };
                p.set_hub_idx(hi as i32);
                details.resize(items.len(), SharedString::default());
                p.set_cat_details(model(details));
                p.set_cat_items(model(items));
                p.set_cat_idx(idx)
            }
            1 => {
                p.set_rx_items(model(items));
                p.set_rx_idx(idx)
            }
            _ => {
                p.set_tx_items(model(items));
                p.set_tx_idx(idx)
            }
        }
    }
}
pub(super) fn choices(p: &Panel) -> [String; 4] {
    [
        selected(p.get_cat_items(), p.get_cat_idx()),
        selected(p.get_rx_items(), p.get_rx_idx()),
        selected(p.get_tx_items(), p.get_tx_idx()),
        selected(p.get_cat_items(), p.get_hub_idx()),
    ]
}
pub(super) fn bind(p: &Panel, cfg: &HashMap<&str, &str>) {
    let scope_index = match cfg.get("scope").copied() {
        Some("hub") => 2,
        None | Some("ft710") => 1,
        _ => 0,
    };
    let log_index = match cfg.get("logging").copied() {
        Some("events") => 1,
        Some("debug") => 2,
        _ => 0,
    };
    {
        p.set_scope_idx(scope_index);
        p.set_logs_idx(log_index);
    }
    scan(
        &p,
        ["cat", "input", "output", "hub_port"]
            .map(|k| cfg.get(k).copied().unwrap_or("-").to_owned()),
    );
    let weak = p.as_weak();
    p.on_refresh(move || {
        if let Some(p) = weak.upgrade() {
            addresses(&p);
            scan(&p, choices(&p))
        }
    });
}
