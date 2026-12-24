use super::*;

#[derive(Default)]
pub(super) struct Selection {
    #[cfg(windows)]
    previous: Option<cpal::Device>,
    #[cfg(windows)]
    saved: Option<(String, Vec<String>)>,
    #[cfg(windows)]
    peers: Vec<cpal::Device>,
}

impl Selection {
    pub(super) fn resolve(
        &mut self,
        name: &str,
        input: bool,
        _persist: bool,
    ) -> Result<cpal::Device, Box<dyn std::error::Error>> {
        let host = cpal::default_host();
        let mut devices = if input {
            host.input_devices()?.collect::<Vec<_>>()
        } else {
            host.output_devices()?.collect()
        };
        let names: Vec<_> = devices
            .iter()
            .map(|d| d.name().unwrap_or_default())
            .collect();
        #[cfg(not(windows))]
        let i = select(name, &names, false)?;
        #[cfg(windows)]
        let i = {
            let path = if input {
                "audio-input.json"
            } else {
                "audio-output.json"
            };
            let ids = endpoint_ids(input).unwrap_or_default();
            if self.saved.is_none() {
                if let Some((original, id, peers)) = fs::read(path)
                    .ok()
                    .and_then(|b| serde_json::from_slice::<(String, String, Vec<String>)>(&b).ok())
                {
                    if original == name {
                        self.saved = Some((id, peers));
                    }
                }
            }
            let previous = self
                .previous
                .as_ref()
                .and_then(|old| devices.iter().position(|d| same_endpoint(old, d)))
                .or_else(|| {
                    let (id, _) = self.saved.as_ref()?;
                    let current = ids.iter().find(|(_, key)| key == id)?;
                    select(&current.0, &names, false).ok()
                });
            let i = match previous {
                Some(i) => i,
                None => {
                    let i = select(name, &names, true)?;
                    if let Some((_, peers)) = &self.saved {
                        if ids
                            .iter()
                            .any(|(label, id)| *label == names[i] && peers.contains(id))
                        {
                            return Err("waiting for configured endpoint".into());
                        }
                    }
                    if self
                        .peers
                        .iter()
                        .any(|peer| same_endpoint(peer, &devices[i]))
                    {
                        return Err("waiting for original audio endpoint".into());
                    }
                    i
                }
            };
            // An already present sibling must never become the fallback on unplug.
            let key = normalized(name);
            if let Some((_, id)) = ids.iter().find(|(label, _)| label == &names[i]) {
                if names.iter().filter(|n| **n == names[i]).count() == 1 {
                    let mut peers = self.saved.take().map(|(_, v)| v).unwrap_or_default();
                    for (label, other) in &ids {
                        if normalized(label) == key && other != id && !peers.contains(other) {
                            peers.push(other.clone());
                        }
                    }
                    self.saved = Some((id.clone(), peers.clone()));
                    if let Ok(bytes) = serde_json::to_vec(&(name, id, &peers)) {
                        if _persist && fs::read(path).ok().as_ref() != Some(&bytes) {
                            let temp = format!("{path}.{}.tmp", std::process::id());
                            if fs::write(&temp, bytes).is_ok() {
                                let _ = fs::rename(temp, path);
                            }
                        }
                    }
                }
            }
            self.peers = devices
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != i && normalized(&names[*j]) == key)
                .map(|(_, d)| d.clone())
                .collect();
            i
        };
        let device = devices.swap_remove(i);
        #[cfg(windows)]
        {
            self.previous = Some(device.clone());
        }
        Ok(device)
    }
}

#[cfg(windows)]
fn same_endpoint(a: &cpal::Device, b: &cpal::Device) -> bool {
    use cpal::platform::DeviceInner::Wasapi;
    // CPAL compares WASAPI endpoints via IMMDevice::GetId.
    matches!((a.as_inner(), b.as_inner()), (Wasapi(x), Wasapi(y)) if x == y)
}

fn normalized(name: &str) -> String {
    let Some((role, endpoint)) = name.split_once(" (") else {
        return name.to_owned();
    };
    if let Some((number, base)) = endpoint.split_once("- ") {
        if !number.is_empty() && number.bytes().all(|v| v.is_ascii_digit()) && base.ends_with(')') {
            return format!("{role} ({base}");
        }
    }
    name.to_owned()
}

fn select(name: &str, names: &[String], windows: bool) -> Result<usize, &'static str> {
    let mut exact = names.iter().enumerate().filter(|(_, v)| v.as_str() == name);
    if let Some((i, _)) = exact.next() {
        return if exact.next().is_none() {
            Ok(i)
        } else {
            Err("ambiguous audio endpoint")
        };
    }
    if windows {
        let key = normalized(name);
        let mut matches = names
            .iter()
            .enumerate()
            .filter(|(_, v)| normalized(v) == key);
        if let Some((i, _)) = matches.next() {
            return if matches.next().is_none() {
                Ok(i)
            } else {
                Err("ambiguous USB audio device number")
            };
        }
    }
    Err(tr(79))
}

#[test]
fn renumbered_endpoint() {
    let old = "麦克风 (2- USB Audio Device)";
    let mut names = vec![
        "麦克风 (3- USB Audio Device)".into(),
        "扬声器 (USB Audio Device)".into(),
    ];
    assert_eq!(select(old, &names, true), Ok(0));
    assert!(select(old, &names, false).is_err());
    names.push("麦克风 (USB Audio Device)".into());
    assert!(select(old, &names, true).is_err());
    names.push(old.into());
    assert_eq!(select(old, &names, true), Ok(3));
}

// CPAL initialises COM when enumerating the WASAPI devices above. Match
// only unique friendly names across the two APIs, never enumeration order.
#[cfg(windows)]
fn endpoint_ids(input: bool) -> windows::core::Result<Vec<(String, String)>> {
    use windows::Win32::{
        Devices::Properties::DEVPKEY_Device_FriendlyName, Media::Audio::*, System::Com::*,
    };
    let mut result = Vec::new();
    // The store owns its property value. GetId separately allocates a COM string.
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let list =
            e.EnumAudioEndpoints(if input { eCapture } else { eRender }, DEVICE_STATE_ACTIVE)?;
        for index in 0..list.GetCount()? {
            let d = list.Item(index)?;
            let store = d.OpenPropertyStore(STGM_READ)?;
            let name = store
                .GetValue(&DEVPKEY_Device_FriendlyName as *const _ as *const _)?
                .to_string();
            let raw = d.GetId()?;
            let id = raw.to_string();
            CoTaskMemFree(Some(raw.0.cast()));
            if let Ok(id) = id {
                result.push((name, id));
            }
        }
    }
    Ok(result)
}
