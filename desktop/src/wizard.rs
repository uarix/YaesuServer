use super::*;
use std::collections::BTreeMap;
type Fields = BTreeMap<String, String>;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn ask(q: &str, d: &str) -> io::Result<String> {
    print!("{q} [{d}] > ");
    io::stdout().flush()?;
    let mut line = String::new();
    if io::stdin().read_line(&mut line)? == 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(if line.trim().is_empty() {
        d.into()
    } else {
        line.trim().into()
    })
}
fn menu(label: usize, ids: &[usize], default: usize) -> io::Result<usize> {
    println!("\n{}", tr(label));
    for (i, id) in ids.iter().enumerate() {
        println!("  {i}  {}", tr(*id))
    }
    loop {
        if let Ok(n) = ask(tr(24), &default.to_string())?.parse::<usize>() {
            if n < ids.len() {
                return Ok(n);
            }
        }
        println!("{}", tr(94))
    }
}
fn radio(f: &mut Fields) -> Result<()> {
    let out = command().arg("devices").output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).to_string().into());
    }
    let inventory = String::from_utf8_lossy(&out.stdout);
    for (k, id) in [("cat", 4), ("input", 6), ("output", 7), ("hub_port", 70)] {
        if k == "hub_port" {
            let scope = menu(
                8,
                &[10, 11, 69],
                match f["scope"].as_str() {
                    "ft710" => 1,
                    "hub" => 2,
                    _ => 0,
                },
            )?;
            f.insert("scope".into(), ["off", "ft710", "hub"][scope].into());
            if scope != 2 {
                f.remove(k);
                break;
            }
        }
        let tag = if k == "hub_port" { "cat" } else { k };
        let mut devices = vec!["-"];
        println!("\n{}   0 {}", tr(id), tr(10));
        for line in inventory.lines() {
            if let Some((kind, name)) = line.split_once('\t') {
                if kind == tag {
                    println!("  {}  {name}", devices.len());
                    devices.push(name.split('\t').next().unwrap());
                }
            }
        }
        loop {
            let value = ask(tr(id), f.get(k).map(String::as_str).unwrap_or("-"))?;
            let name = match value.parse::<usize>() {
                Ok(i) => match devices.get(i) {
                    Some(v) => *v,
                    None => {
                        println!("{}", tr(94));
                        continue;
                    }
                },
                Err(_) => &value,
            };
            if k == "hub_port" && (name == "-" || name.eq_ignore_ascii_case(&f["cat"])) {
                println!("{}", tr(71));
                continue;
            }
            f.insert(k.into(), name.into());
            break;
        }
        if k == "cat" && f[k] != "-" {
            loop {
                let v = ask(tr(5), &f["baud"])?;
                if v.parse::<u32>().unwrap_or(0) > 0 {
                    f.insert("baud".into(), v);
                    break;
                }
                println!("{}", tr(23))
            }
        }
    }
    Ok(())
}
fn network(f: &mut Fields) -> Result<()> {
    let inv = interfaces::inventory();
    let rows: Vec<_> = inv.iter().collect();
    println!(
        "\n{} · {}\n  0  {}\n  *  {}\n  m  {}",
        tr(47),
        tr(92),
        tr(53),
        tr(42),
        tr(65)
    );
    for (i, (_, a)) in rows.iter().enumerate() {
        println!(
            "  {}  {}  {}",
            i + 1,
            a.name,
            a.ips.iter().cloned().collect::<Vec<_>>().join(", ")
        )
    }
    loop {
        let v = ask(tr(24), "Enter")?;
        if v == "Enter" {
            return Ok(());
        }
        let mut keys = vec![];
        let ip = match v.as_str() {
            "0" => "127.0.0.1".into(),
            "*" => "0.0.0.0".into(),
            "m" => ask(tr(0), &f["ip"])?,
            _ => {
                for s in v.split(',') {
                    let Some((key, _)) = s
                        .trim()
                        .parse::<usize>()
                        .ok()
                        .and_then(|n| n.checked_sub(1))
                        .and_then(|i| rows.get(i))
                    else {
                        keys.clear();
                        break;
                    };
                    keys.push(key.as_str());
                }
                match interfaces::resolve(&keys.join(","), &inv) {
                    Ok(ip) => ip,
                    Err(e) => {
                        println!("{e}");
                        continue;
                    }
                }
            }
        };
        if let Err(e) = accounts::network(&ip, ["50000", "50001", "50002", "50003"]) {
            println!("{e}");
            continue;
        }
        f.remove("interfaces");
        if !keys.is_empty() {
            f.insert("interfaces".into(), keys.join(","));
        }
        f.insert("ip".into(), ip);
        return Ok(());
    }
}
fn edit_users(users: &mut accounts::Users) -> Result<()> {
    println!(
        "\n{} · {}   {} · {}\nA–Z  a–z  0–9  {}",
        tr(2),
        tr(54),
        tr(3),
        tr(55),
        accounts::SYMBOLS
    );
    loop {
        let op = if users.is_empty() {
            1
        } else {
            println!("{}", users.keys().cloned().collect::<Vec<_>>().join(", "));
            menu(22, &[81, 57, 36, 34], 0)?
        };
        if op == 0 {
            return Ok(());
        }
        let name = ask(tr(2), if users.is_empty() { "radio" } else { "" })?;
        if !accounts::valid(&name, 4) {
            println!("{}", tr(37));
            continue;
        }
        if (op == 1) == users.contains_key(&name) {
            println!("{}", tr(if op == 1 { 43 } else { 44 }));
            continue;
        }
        if op == 3 {
            if users.len() == 1 {
                println!("{}", tr(63));
                continue;
            }
            if menu(60, &[58, 64], 0)? == 1 {
                users.remove(&name);
            }
            continue;
        }
        loop {
            let pass = rpassword::prompt_password(format!("{} > ", tr(3)))?;
            if !accounts::valid(&pass, 10) {
                println!("{}", tr(38));
                continue;
            }
            if pass != rpassword::prompt_password(format!("{} > ", tr(86)))? {
                println!("{}", tr(87));
                continue;
            }
            users.insert(name.clone(), accounts::hash(&name, &pass)?);
            break;
        }
        return Ok(());
    }
}
const PORTS: [&str; 4] = ["control_port", "cat_port", "audio_port", "scope_port"];
pub fn run() -> Result<()> {
    let saved = match fs::read_to_string("server.conf") {
        Ok(s) => s,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.into()),
    };
    let mut users = accounts::read(&saved)?;
    let mut f = Fields::new();
    let defaults="ip=127.0.0.1\ncontrol_port=50000\ncat_port=50001\naudio_port=50002\nscope_port=50003\ncat=-\nbaud=38400\ninput=-\noutput=-\nscope=off\nlogging=off";
    for line in defaults.lines().chain(saved.lines()) {
        if let Some((k, v)) = line.split_once('=') {
            if k != "account" {
                f.insert(k.into(), v.into());
            }
        }
    }
    let mut auto = autostart::enabled()?;
    println!(
        "Yaesu Server · {}\n{}",
        tr(state::snapshot().0),
        tr(88)
    );
    if users.is_empty() {
        println!("1/3  {}", tr(31));
        radio(&mut f)?;
        println!("2/3  {}", tr(30));
        network(&mut f)?;
        println!("3/3  {}", tr(22));
        edit_users(&mut users)?;
    }
    loop {
        let active = state::running();
        println!("\n{} · {}\nCAT  {}  {}    RX  {}    TX  {}\n{}  {}  {}\nIP  {}   UDP  {}\n{}  {}\n{}  {}   {}  {}",tr(93),tr(state::snapshot().0),f["cat"],f["baud"],f["input"],f["output"],tr(8),tr(match f["scope"].as_str(){"ft710"=>11,"hub"=>69,_=>10}),f.get("hub_port").map(String::as_str).unwrap_or(""),f["ip"],PORTS.map(|k|f[k].clone()).join(" "),tr(22),users.keys().cloned().collect::<Vec<_>>().join(", "),tr(9),f["logging"],tr(83),tr(if auto{89}else{10}));
        let mut items = vec![58, 31, 30, 52, 22, 9, 83, if active { 62 } else { 15 }];
        if !active {
            items.push(84)
        }
        match menu(17, &items, if active { 0 } else { 8 })? {
            0 => return Ok(()),
            1 => radio(&mut f)?,
            2 => network(&mut f)?,
            3 => loop {
                for (k, q) in PORTS.into_iter().zip([tr(1), "CAT", tr(35), tr(45)]) {
                    let v = ask(q, &f[k])?;
                    f.insert(k.into(), v);
                }
                if accounts::network(&f["ip"], PORTS.map(|k| f[k].as_str())).is_ok() {
                    break;
                }
                println!("{}", tr(40))
            },
            4 => edit_users(&mut users)?,
            5 => {
                let i = menu(
                    9,
                    &[10, 12, 13],
                    match f["logging"].as_str() {
                        "events" => 1,
                        "debug" => 2,
                        _ => 0,
                    },
                )?;
                f.insert("logging".into(), ["off", "events", "debug"][i].into());
            }
            6 => auto = menu(83, &[10, 89], auto as usize)? == 1,
            n => {
                if active != state::running() {
                    continue;
                }
                if let Some(keys) = f.get("interfaces") {
                    match interfaces::resolve(keys, &interfaces::inventory()) {
                        Ok(ip) => {
                            f.insert("ip".into(), ip);
                        }
                        Err(e) => {
                            println!("{e}");
                            continue;
                        }
                    }
                }
                accounts::network(&f["ip"], PORTS.map(|k| f[k].as_str()))?;
                let mut data = accounts::lines(&users);
                for (k, v) in &f {
                    data.push_str(&format!("{k}={v}\n"))
                }
                autostart::save(&data, auto)?;
                println!("{}", tr(85));
                if active {
                    state::request()?;
                    for _ in 0..100 {
                        thread::sleep(Duration::from_millis(100));
                        if !state::pending() {
                            if std::path::Path::new("service.busy").exists() {
                                return Err(tr(29).into());
                            }
                            return Ok(());
                        }
                    }
                    return Err(tr(75).into());
                }
                if n == 7 {
                    let status = Command::new(
                        env::current_exe()?
                            .with_file_name(format!("RadioService{}", env::consts::EXE_SUFFIX)),
                    )
                    .arg("run")
                    .status()?;
                    if !status.success() {
                        return Err(tr(28).into());
                    }
                }
                return Ok(());
            }
        }
    }
}
