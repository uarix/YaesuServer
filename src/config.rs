use crate::*;
use cpal::traits::{DeviceTrait, HostTrait};
use std::net::Ipv4Addr;
pub enum Scope {
    Off,
    Ft710,
    Hub(String),
}
pub struct Config {
    pub ips: Vec<Ipv4Addr>,
    pub ports: [u16; 4],
    pub users: accounts::Users,
    pub cat: String,
    pub baud: u32,
    pub input: String,
    pub output: String,
    pub scope: Scope,
    pub sim: bool,
    pub logging: u8,
}
impl Config {
    pub fn parse(s: &str, sim: bool) -> Result<Self, Box<dyn std::error::Error>> {
        let get = |key: &str| {
            s.lines()
                .find_map(|l| {
                    l.split_once('=')
                        .filter(|(k, _)| *k == key)
                        .map(|(_, v)| v.to_string())
                })
                .ok_or(format!("缺少 {key}"))
        };
        let address = match get("interfaces") {
            Ok(keys) => interfaces::resolve(&keys, &interfaces::inventory())?,
            Err(_) => get("ip")?,
        };
        let (ips, ports) = accounts::network(
            &address,
            [
                &get("control_port")?,
                &get("cat_port")?,
                &get("audio_port")?,
                &get("scope_port")?,
            ],
        )?;
        let users = accounts::read(s)?;
        if users.is_empty() {
            return Err(tr(39).into());
        }
        let c = Self {
            ips,
            ports,
            users,
            cat: get("cat")?,
            baud: get("baud")?.parse()?,
            input: get("input")?,
            output: get("output")?,
            scope: match get("scope")?.as_str() {
                "ft710" => Scope::Ft710,
                "off" => Scope::Off,
                "hub" => {
                    let port = get("hub_port")?;
                    if port.trim().is_empty()
                        || port == "-"
                        || port.eq_ignore_ascii_case(&get("cat")?)
                    {
                        return Err(tr(71).into());
                    }
                    Scope::Hub(port)
                }
                _ => return Err("Unknown scope".into()),
            },
            logging: match get("logging").as_deref() {
                Ok("events") => 1,
                Ok("debug") => 2,
                _ => 0,
            },
            sim,
        };
        if c.baud == 0 {
            return Err(tr(23).into());
        }
        Ok(c)
    }
    pub fn load(sim: bool) -> Result<Self, Box<dyn std::error::Error>> {
        if sim {
            Self::parse(&format!("ip=127.0.0.1\ncontrol_port=50000\ncat_port=50001\naudio_port=50002\nscope_port=50003\naccount=demo,{}\naccount=test,{}\ncat=-\nbaud=38400\ninput=-\noutput=-\nscope=ft710",accounts::hash("demo","demo-radio")?,accounts::hash("test","test-radio")?),true)
        } else {
            Self::parse(&fs::read_to_string("server.conf")?, false)
        }
    }
}
#[cfg(windows)]
fn port_labels() -> std::collections::HashMap<String, String> {
    use std::{
        mem::{size_of, size_of_val, zeroed},
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
    let mut labels = std::collections::HashMap::new();
    // SetupAPI writes into caller-owned buffers. The list is valid until destroyed below.
    unsafe {
        let list = SetupDiGetClassDevsW(&GUID_DEVCLASS_PORTS, null(), null_mut(), DIGCF_PRESENT);
        if list == -1 {
            return labels;
        }
        let mut dev: SP_DEVINFO_DATA = zeroed();
        dev.cbSize = size_of::<SP_DEVINFO_DATA>() as u32;
        for index in 0.. {
            if SetupDiEnumDeviceInfo(list, index, &mut dev) == 0 {
                break;
            }
            let mut buf = [0u16; 1024];
            if SetupDiGetDeviceRegistryPropertyW(
                list,
                &dev,
                SPDRP_FRIENDLYNAME,
                null_mut(),
                buf.as_mut_ptr().cast(),
                size_of_val(&buf) as u32,
                null_mut(),
            ) == 0
            {
                continue;
            }
            let end = buf.iter().position(|&x| x == 0).unwrap_or(buf.len());
            let name = String::from_utf16_lossy(&buf[..end]);
            if let Some((label, port)) = name
                .trim()
                .strip_suffix(')')
                .and_then(|s| s.rsplit_once('('))
            {
                if !label.trim().is_empty() {
                    labels.insert(port.to_uppercase(), label.trim().to_owned());
                }
            }
        }
        SetupDiDestroyDeviceInfoList(list);
    }
    labels
}

fn serial_choices() -> Vec<(String, String)> {
    #[cfg(windows)]
    let labels = port_labels();
    serialport::available_ports()
        .unwrap_or_default()
        .into_iter()
        .map(|p| {
            let port = p.port_name;
            let desc = match p.port_type {
                serialport::SerialPortType::UsbPort(info) => info
                    .product
                    .or(info.manufacturer)
                    .unwrap_or_else(|| format!("USB {:04X}:{:04X}", info.vid, info.pid)),
                serialport::SerialPortType::BluetoothPort => "Bluetooth".into(),
                serialport::SerialPortType::PciPort => "PCI".into(),
                _ => String::new(),
            };
            #[cfg(windows)]
            let desc = labels.get(&port.to_uppercase()).cloned().unwrap_or(desc);
            let desc = desc
                .trim_end_matches(&format!(" ({port})"))
                .replace(['\t', '\r', '\n'], " ");
            (port, desc)
        })
        .collect()
}
pub fn devices() -> Res {
    for (port, desc) in serial_choices() {
        println!("cat\t{port}\t{desc}");
    }
    let h = cpal::default_host();
    if let Ok(list) = h.input_devices() {
        for name in list.filter_map(|d| d.name().ok()) {
            println!("input\t{name}");
        }
    }
    if let Ok(list) = h.output_devices() {
        for name in list.filter_map(|d| d.name().ok()) {
            println!("output\t{name}");
        }
    }
    Ok(())
}

#[test]
fn fresh_config() {
    let first = accounts::hash("demo", "1234567890").unwrap();
    let second = accounts::hash("test", "1234567890").unwrap();
    assert_ne!(first, second);
    let users = accounts::Users::from([("demo".into(), first), ("test".into(), second)]);
    let data=format!("ip=127.0.0.1,127.0.0.2\ncontrol_port=49990\ncat_port=49997\naudio_port=50003\nscope_port=50009\n{}cat=-\nbaud=38400\ninput=-\noutput=-\nscope=off\n",accounts::lines(&users));
    assert!(!data.contains("1234567890"));
    let cfg = Config::parse(&data, false).unwrap();
    assert_eq!(cfg.logging, 0);
    assert_eq!(cfg.users, users);
    assert_eq!(cfg.ips.len(), 2);
    assert_eq!(cfg.ports, [49990, 49997, 50003, 50009]);
}
