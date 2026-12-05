//! Plugin registry: themes are plain data files, fetched with the system `curl`
//! (no HTTP library linked in, so the editor stays small).
use crate::{config, theme};
use eframe::egui;
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::Sender,
    thread,
};

#[derive(Clone, Debug)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub src: String,
}

pub enum PMsg {
    Index(Result<Vec<Entry>, String>),
    Installed(Result<(String, String), String>),
}

/// `registry/index.txt` next to the exe (or one folder up), if present.
pub fn default_registry() -> String {
    if let Some(d) = config::exe_dir() {
        for c in [d.join("registry").join("index.txt"), d.join("..").join("registry").join("index.txt")] {
            if c.exists() {
                return c.to_string_lossy().to_string();
            }
        }
    }
    String::new()
}

pub fn fetch_text(src: &str) -> Result<String, String> {
    let src = src.trim();
    if src.starts_with("http://") || src.starts_with("https://") || src.starts_with("file://") {
        let mut cmd = Command::new("curl");
        cmd.args(["-fsSL", "--max-time", "20", "--max-filesize", "300000", src]);
        config::no_window(&mut cmd);
        let out = cmd
            .output()
            .map_err(|e| format!("curl is not available on this system: {e}"))?;
        if !out.status.success() {
            return Err(format!("download failed (curl exit {})", out.status.code().unwrap_or(-1)));
        }
        String::from_utf8(out.stdout).map_err(|_| "response is not text".to_string())
    } else {
        let p = Path::new(src);
        let meta = std::fs::metadata(p).map_err(|e| format!("{src}: {e}"))?;
        if meta.len() > 300_000 {
            return Err("file too large".into());
        }
        std::fs::read_to_string(p).map_err(|e| format!("{src}: {e}"))
    }
}

fn base_of(src: &str) -> String {
    match src.rfind(|c| c == '/' || c == '\\') {
        Some(i) => src[..=i].to_string(),
        None => String::new(),
    }
}

fn resolve(base: &str, file: &str) -> String {
    if file.contains("://") || Path::new(file).is_absolute() {
        file.to_string()
    } else {
        format!("{base}{file}")
    }
}

/// index format, one per line:  id|Name|Description|file-or-url
pub fn parse_index(src: &str, text: &str) -> Vec<Entry> {
    let base = base_of(src);
    let mut v = vec![];
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let p: Vec<&str> = l.split('|').collect();
        if p.len() >= 4 {
            v.push(Entry {
                id: sanitize_id(p[0]),
                name: p[1].trim().to_string(),
                desc: p[2].trim().to_string(),
                src: resolve(&base, p[3].trim()),
            });
        }
    }
    v
}

pub fn sanitize_id(s: &str) -> String {
    let id: String = s
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect();
    id.trim_matches('-').to_string()
}

pub fn id_from_src(src: &str) -> String {
    let last = src.trim_end_matches(|c| c == '/' || c == '\\');
    let name = last.rsplit(|c| c == '/' || c == '\\').next().unwrap_or("theme");
    let stem = name.strip_suffix(".theme").unwrap_or(name);
    let id = sanitize_id(stem);
    if id.is_empty() { "custom".into() } else { id }
}

pub fn spawn_index(src: String, tx: Sender<PMsg>, ctx: egui::Context) {
    thread::spawn(move || {
        let r = if src.trim().is_empty() {
            Err("No registry set. Enter a registry URL or path above.".to_string())
        } else {
            fetch_text(&src).and_then(|t| {
                let v = parse_index(&src, &t);
                if v.is_empty() { Err("Registry is empty or not in the expected format.".into()) } else { Ok(v) }
            })
        };
        let _ = tx.send(PMsg::Index(r));
        ctx.request_repaint();
    });
}

pub fn spawn_install(id: String, src: String, tx: Sender<PMsg>, ctx: egui::Context) {
    thread::spawn(move || {
        let r = fetch_text(&src).and_then(|t| {
            if theme::parse(&id, &t).is_some() {
                Ok((id, t))
            } else {
                Err("Not a valid theme file (needs name= and bg=).".to_string())
            }
        });
        let _ = tx.send(PMsg::Installed(r));
        ctx.request_repaint();
    });
}

pub fn themes_dir() -> PathBuf {
    config::sub("themes")
}
