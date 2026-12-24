use super::*;
pub(super) fn save(p: &Panel, users: &accounts::Users) -> io::Result<()> {
    let ip = p.get_ip();
    let binding = if !p.get_manual() && p.get_keys().starts_with("nic:") {
        format!("interfaces={}\n", p.get_keys())
    } else {
        String::new()
    };
    let port = p.get_port();
    let baud = p.get_baud();
    let cp = p.get_cp();
    let ap = p.get_ap();
    let sp = p.get_sp();
    accounts::network(&ip, [&port, &cp, &ap, &sp]).map_err(|err| {
        p.set_page(30);
        io::Error::other(err)
    })?;
    if baud.parse::<u32>().unwrap_or(0) == 0 {
        p.set_page(31);
        return Err(io::Error::other(tr(23)));
    }
    if users.is_empty() || !p.get_pass().is_empty() {
        p.set_page(22);
        return Err(io::Error::other(tr(39)));
    }
    let records = accounts::lines(users);
    let [cat, input, output, hub] = choices(p);
    let scope = match p.get_scope_idx() {
        1 => "ft710".to_owned(),
        2 => {
            if hub == "-" || hub.is_empty() || hub.eq_ignore_ascii_case(&cat) {
                p.set_page(31);
                return Err(io::Error::other(tr(71)));
            }
            format!("hub\nhub_port={hub}")
        }
        _ => "off".into(),
    };
    let logging = match p.get_logs_idx() {
        1 => "events",
        2 => "debug",
        _ => "off",
    };
    let data=format!("{binding}ip={ip}\ncontrol_port={port}\ncat_port={cp}\naudio_port={ap}\nscope_port={sp}\n{records}cat={cat}\nbaud={baud}\ninput={input}\noutput={output}\nscope={scope}\nlogging={logging}\n");
    autostart::save(&data, p.get_autostart())
}
