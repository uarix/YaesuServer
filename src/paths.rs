use std::{env, fs, io};

/// A marker beside the executable selects a per-user writable state directory.
pub fn enter() -> io::Result<()> {
    let exe = env::current_exe()?;
    let dir = exe
        .parent()
        .ok_or_else(|| io::Error::other("Missing application directory"))?;
    if !dir.join("installed.flag").try_exists()? {
        return env::set_current_dir(dir);
    }
    #[cfg(windows)]
    let root = env::var_os("APPDATA").map(std::path::PathBuf::from);
    #[cfg(not(windows))]
    let root = env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")));
    let data = root
        .filter(|p| p.is_absolute())
        .ok_or_else(|| io::Error::other("Missing user configuration directory"))?
        .join("yaesu-server");
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.recursive(true).create(&data)?;
    env::set_current_dir(data)
}
