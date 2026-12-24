use std::{fs, io, sync::atomic::AtomicBool};
pub static RESTART: AtomicBool = AtomicBool::new(false);
const REQUEST: &str = "service.restart";
#[allow(dead_code)]
pub fn acquire() -> io::Result<fs::File> {
    let f = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open("service.lock")?;
    fs2::FileExt::try_lock_exclusive(&f)?;
    let _ = fs::remove_file(REQUEST);
    let _ = fs::remove_file("service.status");
    Ok(f)
}
pub fn running() -> bool {
    fs::OpenOptions::new()
        .write(true)
        .open("service.lock")
        .is_ok_and(|f| fs2::FileExt::try_lock_exclusive(&f).is_err())
}
pub fn request() -> io::Result<()> {
    let _ = fs::remove_file("service.busy");
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(REQUEST)?;
    Ok(())
}
pub fn pending() -> bool {
    std::path::Path::new(REQUEST).exists()
}
pub fn ack() -> io::Result<()> {
    fs::remove_file(REQUEST)
}
pub fn refuse() -> io::Result<()> {
    fs::rename(REQUEST, "service.busy")
}

/// Per-process, session-local signal used by Windows Setup and Uninstall.
#[cfg(windows)]
pub fn installer_exit() -> bool {
    use std::{
        os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
        sync::OnceLock,
    };
    use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
    static EVENT: OnceLock<Option<OwnedHandle>> = OnceLock::new();
    let event = EVENT.get_or_init(|| {
        let name: Vec<u16> = format!("Local\\YaesuServer.Exit.{}\0", std::process::id())
            .encode_utf16()
            .collect();
        // The returned handle belongs to this process for its lifetime.
        unsafe {
            let handle = CreateEventW(std::ptr::null(), 1, 0, name.as_ptr());
            (!handle.is_null()).then(|| OwnedHandle::from_raw_handle(handle))
        }
    });
    event
        .as_ref()
        .is_some_and(|h| unsafe { WaitForSingleObject(h.as_raw_handle(), 0) == 0 })
}

// Local, per-configuration IPC. Atomic replacement lets readers see either
// complete snapshot. Only the owner of service.lock publishes state changes.
#[allow(dead_code)]
pub fn publish(line: &str) -> io::Result<()> {
    use std::io::Write;
    let path = format!("service.{}.tmp", std::process::id());
    let mut opts = fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.write(true).create_new(true).open(&path)?;
    let result = f.write_all(line.as_bytes());
    drop(f);
    let result = result.and_then(|_| fs::rename(&path, "service.status"));
    if result.is_err() {
        let _ = fs::remove_file(path);
    }
    result
}
#[allow(dead_code)]
pub fn snapshot() -> (usize, String) {
    if !running() {
        return (18, String::new());
    }
    let raw = fs::read_to_string("service.status").unwrap_or_default();
    let (kind, value) = raw.split_once(' ').unwrap_or((&raw, ""));
    let status = match kind {
        "@idle" => 19,
        "@online" => 20,
        "@tx" => 21,
        _ => 95,
    };
    (status, value.to_owned())
}
