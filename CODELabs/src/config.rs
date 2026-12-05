use std::{
    path::PathBuf,
    process::Command,
};

pub fn config_dir() -> PathBuf {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    let d = base.unwrap_or_else(std::env::temp_dir).join("CODELabs");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn sub(name: &str) -> PathBuf {
    let d = config_dir().join(name);
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf()))
}

/// Hide the console window of child processes on Windows.
pub fn no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}
