use std::{env, io};
#[cfg(windows)]
fn entry(change: Option<bool>) -> io::Result<bool> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{Foundation::*, System::Registry::*};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
    let name = wide("YaesuServer");
    let cmd = wide(&format!("\"{}\" --tray", env::current_exe()?.display()));
    let mut data = [0u16; 2048];
    let mut len = 4096;
    let mut h = null_mut();
    // Open only the current user's Run key, and request write access only on save.
    unsafe {
        let err = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            0,
            if change.is_some() {
                KEY_SET_VALUE
            } else {
                KEY_QUERY_VALUE
            },
            &mut h,
        );
        if err != 0 {
            return Err(io::Error::from_raw_os_error(err as i32));
        }
        let code = match change {
            None => RegGetValueW(
                h,
                null(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                data.as_mut_ptr().cast(),
                &mut len,
            ),
            Some(true) => RegSetValueExW(
                h,
                name.as_ptr(),
                0,
                REG_SZ,
                cmd.as_ptr().cast(),
                (cmd.len() * 2) as u32,
            ),
            Some(false) => RegDeleteValueW(h, name.as_ptr()),
        };
        RegCloseKey(h);
        if code == ERROR_FILE_NOT_FOUND && change != Some(true) {
            return Ok(false);
        }
        if code != 0 {
            return Err(io::Error::from_raw_os_error(code as i32));
        }
    }
    Ok(change.unwrap_or_else(|| data.get(..len as usize / 2) == Some(cmd.as_slice())))
}
#[cfg(not(windows))]
fn entry(change: Option<bool>) -> io::Result<bool> {
    use std::{fs, path::PathBuf};
    let home = PathBuf::from(env::var_os("HOME").ok_or_else(|| io::Error::other("HOME"))?);
    let exe = env::current_exe()?;
    let path = exe
        .to_str()
        .ok_or_else(|| io::Error::other("UTF-8 path required"))?;
    #[cfg(target_os = "macos")]
    let (file, body) = {
        let path = path
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        (
            home.join("Library/LaunchAgents/cc.yaesuserver.tray.plist"),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>Label</key><string>cc.yaesuserver.tray</string><key>ProgramArguments</key><array><string>{path}</string><string>--tray</string></array><key>RunAtLoad</key><true/><key>LimitLoadToSessionType</key><string>Aqua</string></dict></plist>"#
            ),
        )
    };
    #[cfg(not(target_os = "macos"))]
    let (file, body) = {
        let dir = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".config"));
        if path.contains(['\n', '\r']) {
            return Err(io::Error::other("invalid path"));
        }
        let path = path
            .replace('\\', r"\\\\")
            .replace('"', "\\\\\"")
            .replace('$', r"\\$")
            .replace('`', r"\\`")
            .replace('%', "%%");
        (dir.join("autostart/yaesu-server.desktop"),format!("[Desktop Entry]\nType=Application\nName=Yaesu Server\nExec=\"{path}\" --tray\nTerminal=false\n"))
    };
    match change {
        None => match fs::read_to_string(file) {
            Ok(s) => Ok(s == body),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        },
        Some(true) => {
            fs::create_dir_all(file.parent().unwrap())?;
            fs::write(file, body)?;
            Ok(true)
        }
        Some(false) => {
            fs::remove_file(file)?;
            Ok(false)
        }
    }
}
pub fn enabled() -> io::Result<bool> {
    entry(None)
}
pub fn save(data: &str, on: bool) -> io::Result<()> {
    use std::{fs, io::Write};
    let old = enabled()?;
    let mut opts = fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let path = format!("server.conf.{}.new", std::process::id());
    let mut f = opts.create_new(true).write(true).open(&path)?;
    let result = (|| {
        f.write_all(data.as_bytes())?;
        f.sync_all()?;
        drop(f);
        if old != on {
            entry(Some(on))?;
        }
        if let Err(e) = fs::rename(&path, "server.conf") {
            if old != on {
                entry(Some(old))?;
            }
            return Err(e);
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(path);
    }
    result
}
