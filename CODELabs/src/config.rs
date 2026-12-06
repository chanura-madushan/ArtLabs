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

/// Split a command template into arguments, honouring "double quotes".
pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_q = false;
    let mut any = false;
    for c in s.chars() {
        match c {
            '"' => {
                in_q = !in_q;
                any = true;
            }
            c if c.is_whitespace() && !in_q => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            c => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Build a Command. On Windows, tools that are `.cmd`/`.bat` shims (npx, kotlinc, scala ...)
/// cannot be started directly, so they are run through `cmd /C`.
pub fn command(prog: &str, args: &[String]) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let p = std::path::Path::new(prog);
        if p.extension().is_none() {
            let find = |exts: &[&str]| -> Option<PathBuf> {
                let has_sep = prog.contains('\\') || prog.contains('/');
                let dirs: Vec<PathBuf> = if has_sep {
                    vec![PathBuf::new()]
                } else {
                    std::env::var_os("PATH").map(|v| std::env::split_paths(&v).collect()).unwrap_or_default()
                };
                for d in dirs {
                    for e in exts {
                        let cand = if has_sep { PathBuf::from(format!("{prog}.{e}")) } else { d.join(format!("{prog}.{e}")) };
                        if cand.is_file() {
                            return Some(cand);
                        }
                    }
                }
                None
            };
            if find(&["exe", "com"]).is_none() {
                if let Some(script) = find(&["cmd", "bat"]) {
                    let q = |a: &str| -> String {
                        if a.is_empty() || a.chars().any(|c| " &()^|<>,;".contains(c)) { format!("\"{a}\"") } else { a.to_string() }
                    };
                    let mut line = q(&script.to_string_lossy());
                    for a in args {
                        line.push(' ');
                        line.push_str(&q(a));
                    }
                    let mut cmd = Command::new("cmd");
                    cmd.arg("/S").arg("/C").raw_arg(format!("\"{line}\""));
                    return cmd;
                }
            }
        }
    }
    let mut cmd = Command::new(prog);
    cmd.args(args);
    cmd
}
