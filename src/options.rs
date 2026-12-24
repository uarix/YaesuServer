use crate::{accounts, config::Config, lang::tr};
use std::{fs, io, path::Path};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub fn help() {
    println!("Yaesu Server · RadioService\n{}\n", tr(90));
    println!(
        "  RadioService run [--config PATH] [options]
  RadioService run --no-config --user NAME --password-stdin [options]
  RadioService validate [--config PATH] [options]
  RadioService devices | demo [--debug] | offline [FILE] | probe

  --ip IPv4[,IPv4]     --interfaces nic:ID[,nic:ID]
  --control-port N     --cat-port N     --audio-port N     --scope-port N
  --cat PORT|-         --baud N         --input NAME|-     --output NAME|-
  --scope off|ft710|hub     --hub-port PORT
  --logging off|events|debug     --debug
  --user NAME --password-stdin

  YaesuServer --cli"
    );
}
pub fn parse(args: &[String], cwd: &Path) -> Result<Config> {
    let mut path = None;
    let mut bare = false;
    let mut user = None;
    let mut password = false;
    let mut changes = std::collections::BTreeMap::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--managed" => continue,
            "--no-config" => {
                bare = true;
                continue;
            }
            "--password-stdin" => {
                password = true;
                continue;
            }
            _ => {}
        }
        let value = args.next().ok_or_else(|| format!("Missing value: {arg}"))?;
        if value.contains(['\n', '\r']) || value.starts_with("--") {
            return Err(format!("Invalid value: {arg}").into());
        }
        match arg.as_str() {
            "--config" => path = Some(cwd.join(value)),
            "--user" => user = Some(value),
            "--ip" | "--interfaces" | "--control-port" | "--cat-port" | "--audio-port"
            | "--scope-port" | "--cat" | "--baud" | "--input" | "--output" | "--scope"
            | "--hub-port" | "--logging" => {
                let key = arg[2..].replace('-', "_");
                if changes.insert(key, value).is_some() {
                    return Err(format!("Duplicate: {arg}").into());
                }
            }
            _ => return Err(format!("Unknown option: {arg}").into()),
        }
    }
    if (bare && path.is_some())
        || user.is_some() != password
        || (changes.contains_key("ip") && changes.contains_key("interfaces"))
    {
        return Err("Conflicting options · RadioService --help".into());
    }
    if changes
        .get("logging")
        .is_some_and(|v| !matches!(v.as_str(), "off" | "events" | "debug"))
    {
        return Err("--logging off|events|debug".into());
    }
    let data = if bare {
        "ip=127.0.0.1\ncontrol_port=50000\ncat_port=50001\naudio_port=50002\nscope_port=50003\ncat=-\nbaud=38400\ninput=-\noutput=-\nscope=off\nlogging=off".to_string()
    } else {
        let path = path.unwrap_or_else(|| "server.conf".into());
        fs::read_to_string(&path)
            .map_err(|e| format!("{} · {e} · YaesuServer --cli", path.display()))?
    };
    let mut out = String::new();
    for line in data.lines() {
        if let Some((k, _)) = line.split_once('=') {
            if changes.contains_key(k)
                || (k == "interfaces" && changes.contains_key("ip"))
                || (k == "account" && password)
            {
                continue;
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    for (k, v) in changes {
        out.push_str(&format!("{k}={v}\n"))
    }
    if let Some(name) = user {
        use io::IsTerminal;
        if io::stdin().is_terminal() {
            return Err(tr(91).into());
        }
        let mut pass = String::new();
        io::stdin().read_line(&mut pass)?;
        let hash = accounts::hash(name, pass.trim_end_matches(['\n', '\r']))?;
        out.push_str(&format!("account={name},{hash}\n"));
    }
    Config::parse(&out, false)
}
