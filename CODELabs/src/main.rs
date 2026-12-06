#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod config;
mod diag;
mod highlight;
mod lang;
mod plugins;
mod theme;

use diag::Diag;
use eframe::egui::{
    self,
    text::{CCursor, CCursorRange, LayoutJob},
    Align, Color32, FontId, Key, KeyboardShortcut, Modifiers, RichText, TextFormat,
};
use highlight::highlight;
use lang::{Lang, Run, ALL};
use plugins::{Entry, PMsg};
use std::{
    collections::{HashMap, VecDeque},
    hash::{Hash, Hasher},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        mpsc::{channel, Receiver, Sender},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use theme::Theme;

/// Above this many bytes: syntax colours + error checks are off (keeps typing fast).
const SOFT_LIMIT: usize = 150_000;
/// Above this many bytes: opened in a light read-only viewer.
const HARD_LIMIT: usize = 300_000;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1150.0, 760.0])
            .with_min_inner_size([500.0, 300.0])
            .with_title("CODELabs"),
        ..Default::default()
    };
    eframe::run_native("CODELabs", options, Box::new(|cc| Box::new(App::new(cc))))
}

// ---------------------------------------------------------------- data types

enum Msg {
    Out(String),
    Err(String),
    Exit(Option<i32>),
}

struct DiagMsg {
    uid: u64,
    rev: u64,
    diags: Vec<Diag>,
    note: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum PromptKind {
    OpenFile,
    OpenFolder,
    SaveAs,
}

struct Prompt {
    kind: PromptKind,
    text: String,
}

struct Snap {
    text: String,
    cursor: usize,
}

struct Doc {
    uid: u64,
    path: Option<PathBuf>,
    name: String,
    text: String,
    dirty: bool,
    lang: Lang,
    // undo / redo
    rev: u64,
    shadow: String,
    shadow_cursor: usize,
    undo: Vec<Snap>,
    redo: Vec<Snap>,
    last_edit: Instant,
    // diagnostics
    diags: Vec<Diag>,
    rt_diags: Vec<Diag>,
    checked_rev: u64,
    checking: bool,
    rec_rev: u64,
    readonly: bool,
    line_starts: Vec<usize>,
}

impl Doc {
    fn new(uid: u64, path: Option<PathBuf>, name: String, text: String, lang: Lang) -> Doc {
        Doc {
            uid,
            path,
            name,
            shadow: text.clone(),
            text,
            dirty: false,
            lang,
            rev: 1,
            shadow_cursor: 0,
            undo: vec![],
            redo: vec![],
            last_edit: Instant::now()
                .checked_sub(Duration::from_secs(5))
                .unwrap_or_else(Instant::now),
            diags: vec![],
            rt_diags: vec![],
            checked_rev: 0,
            checking: false,
            rec_rev: 0,
            readonly: false,
            line_starts: vec![],
        }
    }

    /// Call after every edit. `boundary` forces a new undo step.
    fn changed(&mut self, boundary: bool, cursor: usize) {
        let now = Instant::now();
        if boundary
            || self.undo.is_empty()
            || now.duration_since(self.last_edit) > Duration::from_millis(700)
        {
            let old = std::mem::replace(&mut self.shadow, self.text.clone());
            self.undo.push(Snap { text: old, cursor: self.shadow_cursor });
            let cap = (30_000_000 / self.text.len().max(1)).clamp(10, 300);
            while self.undo.len() > cap {
                self.undo.remove(0);
            }
        } else {
            self.shadow = self.text.clone();
        }
        self.shadow_cursor = cursor;
        self.redo.clear();
        self.dirty = true;
        self.rev += 1;
        self.last_edit = now;
        self.rt_diags.clear();
    }

    fn do_undo(&mut self) -> Option<usize> {
        let s = self.undo.pop()?;
        let cur = std::mem::replace(&mut self.text, s.text.clone());
        self.redo.push(Snap { text: cur, cursor: self.shadow_cursor });
        self.shadow = s.text;
        self.shadow_cursor = s.cursor;
        self.dirty = true;
        self.rev += 1;
        self.last_edit = Instant::now();
        self.rt_diags.clear();
        Some(s.cursor)
    }

    fn do_redo(&mut self) -> Option<usize> {
        let s = self.redo.pop()?;
        let cur = std::mem::replace(&mut self.text, s.text.clone());
        self.undo.push(Snap { text: cur, cursor: self.shadow_cursor });
        self.shadow = s.text;
        self.shadow_cursor = s.cursor;
        self.dirty = true;
        self.rev += 1;
        self.last_edit = Instant::now();
        self.rt_diags.clear();
        Some(s.cursor)
    }

    fn all_diags(&self) -> Vec<Diag> {
        self.diags.iter().chain(self.rt_diags.iter()).cloned().collect()
    }
}

struct Node {
    name: String,
    path: PathBuf,
    is_dir: bool,
    children: Vec<Node>,
}

struct Step {
    prog: String,
    args: Vec<String>,
    cwd: PathBuf,
    hint: String,
}

enum Act {
    New(Lang),
    OpenFile,
    OpenFolder,
    Save,
    SaveAs,
    Close(usize),
    Run,
    Stop,
    Find,
    Refresh,
    Pip(Vec<String>),
    Theme(String),
    ToggleOutput,
    Plugins,
    ClosePlugins,
}

struct App {
    ctx: egui::Context,
    docs: Vec<Doc>,
    active: usize,
    next_uid: u64,
    root: Option<PathBuf>,
    tree: Vec<Node>,

    python_path: String,
    java_path: String,
    font_size: f32,

    out: Vec<(u8, String)>, // 0 = stdout, 1 = stderr, 2 = info
    input: String,
    rx: Option<Receiver<Msg>>,
    child: Option<Arc<Mutex<Child>>>,
    stdin: Option<ChildStdin>,
    running: bool,
    run_ctx: Option<(u64, Lang, PathBuf)>,
    chain: VecDeque<Step>,
    cmds: HashMap<String, (String, String)>,

    find_open: bool,
    find_focus: bool,
    find_query: String,
    find_status: String,
    find_action: Option<bool>,
    pending_select: Option<(usize, usize)>,

    show_settings: bool,
    show_pip: bool,
    pip_pkg: String,
    prompt: Option<Prompt>,
    confirm_close: Option<usize>,
    run_after_save: bool,
    cursor_pos: (usize, usize),
    toast: Option<(String, Instant)>,

    // themes + plugins
    theme: Theme,
    themes: Vec<Theme>,
    plugins_open: bool,
    plugins_active: bool,
    registry_src: String,
    registry: Vec<Entry>,
    registry_loaded: bool,
    plugin_status: String,
    plugin_url: String,
    ptx: Sender<PMsg>,
    prx: Receiver<PMsg>,

    // diagnostics
    dtx: Sender<DiagMsg>,
    drx: Receiver<DiagMsg>,
    check_note: Option<String>,

    // ui state
    bottom_tab: u8,
    output_detached: bool,
    hl_cache: HashMap<u64, (u64, Arc<egui::Galley>)>,

    // session
    last_autosave: Instant,
    last_session: String,
}

// ---------------------------------------------------------------- helpers

fn byte_of(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(text.len())
}

fn line_col(text: &str, char_idx: usize) -> (usize, usize) {
    let mut line = 1;
    let mut col = 1;
    for (i, c) in text.chars().enumerate() {
        if i >= char_idx {
            break;
        }
        if c == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

fn lang_str(l: Lang) -> &'static str {
    l.spec().id
}

fn lang_from_str(s: &str) -> Lang {
    Lang::from_id(s)
}

fn hl_key(s: &str, lang: Lang, size: f32, ppp: f32, theme_id: &str, diags: &[Diag]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    (lang as u8).hash(&mut h);
    size.to_bits().hash(&mut h);
    ppp.to_bits().hash(&mut h);
    theme_id.hash(&mut h);
    for d in diags {
        d.line.hash(&mut h);
        d.col.hash(&mut h);
        d.end_col.hash(&mut h);
    }
    h.finish()
}

fn java_class_name(text: &str) -> Option<String> {
    for kw in ["class ", "interface ", "enum ", "record "] {
        if let Some(i) = text.find(&format!("public {kw}")).or_else(|| text.find(&format!("public final {kw}"))) {
            let rest = &text[i..];
            let k = rest.find(kw)? + kw.len();
            let name: String = rest[k..]
                .chars()
                .skip_while(|c| c.is_whitespace())
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                return Some(name);
            }
        }
    }
    None
}

/// Handles Tab / Shift+Tab / Enter (auto indent). Returns the new cursor (char index).
fn edit_key(
    text: &mut String,
    r: CCursorRange,
    tab: bool,
    stab: bool,
    enter: bool,
    lang: Lang,
) -> usize {
    let a = r.primary.index.min(r.secondary.index);
    let b = r.primary.index.max(r.secondary.index);
    let ba = byte_of(text, a);
    let bb = byte_of(text, b);
    let ls = text[..ba].rfind('\n').map(|p| p + 1).unwrap_or(0);
    if stab {
        let mut removed = 0;
        while removed < 4 && text.as_bytes().get(ls) == Some(&b' ') {
            text.remove(ls);
            removed += 1;
        }
        return a.saturating_sub(removed);
    }
    if tab {
        text.replace_range(ba..bb, "    ");
        return a + 4;
    }
    if enter {
        let ins = {
            let line = &text[ls..ba];
            let indent: String = line
                .chars()
                .take_while(|c| *c == ' ' || *c == '\t')
                .collect();
            let mut s = format!("\n{}", indent);
            if lang::wants_indent(lang, line) {
                s.push_str("    ");
            }
            s
        };
        text.replace_range(ba..bb, &ins);
        return a + ins.chars().count();
    }
    a
}

fn read_tree(dir: &Path, depth: usize) -> Vec<Node> {
    const SKIP: &[&str] = &[
        "node_modules", "__pycache__", "target", ".git", ".venv", "venv", "env", ".idea", ".vscode",
    ];
    let mut nodes = Vec::new();
    if depth > 5 {
        return nodes;
    }
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let path = e.path();
            let is_dir = path.is_dir();
            if is_dir && (SKIP.contains(&name.as_str()) || name.starts_with('.')) {
                continue;
            }
            let children = if is_dir { read_tree(&path, depth + 1) } else { vec![] };
            nodes.push(Node { name, path, is_dir, children });
        }
    }
    nodes.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    nodes
}

fn show_node(ui: &mut egui::Ui, node: &Node, open: &mut Option<PathBuf>) {
    if node.is_dir {
        egui::CollapsingHeader::new(&node.name)
            .id_source(&node.path)
            .show(ui, |ui| {
                for c in &node.children {
                    show_node(ui, c, open);
                }
            });
    } else {
        if ui.selectable_label(false, &node.name).clicked()
        {
            *open = Some(node.path.clone());
        }
    }
}

// ---------------------------------------------------------------- app

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let get = |k: &str| {
            cc.storage
                .and_then(|s| s.get_string(k))
                .unwrap_or_default()
        };
        let font_size = get("font_size").parse::<f32>().unwrap_or(15.0).clamp(8.0, 40.0);
        let (ptx, prx) = channel();
        let (dtx, drx) = channel();
        let mut registry_src = get("registry");
        if registry_src.trim().is_empty() {
            registry_src = plugins::default_registry();
        }
        let mut app = App {
            ctx: cc.egui_ctx.clone(),
            docs: vec![],
            active: 0,
            next_uid: 1,
            root: None,
            tree: vec![],
            python_path: get("python_path"),
            java_path: get("java_path"),
            font_size,
            out: vec![],
            input: String::new(),
            rx: None,
            child: None,
            stdin: None,
            running: false,
            run_ctx: None,
            chain: VecDeque::new(),
            cmds: HashMap::new(),
            find_open: false,
            find_focus: false,
            find_query: String::new(),
            find_status: String::new(),
            find_action: None,
            pending_select: None,
            show_settings: false,
            show_pip: false,
            pip_pkg: String::new(),
            prompt: None,
            confirm_close: None,
            run_after_save: false,
            cursor_pos: (1, 1),
            toast: None,
            theme: theme::parse("dark-plus", theme::BUILTIN[0].1).unwrap(),
            themes: vec![],
            plugins_open: false,
            plugins_active: false,
            registry_src,
            registry: vec![],
            registry_loaded: false,
            plugin_status: String::new(),
            plugin_url: String::new(),
            ptx,
            prx,
            dtx,
            drx,
            check_note: None,
            bottom_tab: 0,
            output_detached: false,
            hl_cache: HashMap::new(),
            last_autosave: Instant::now(),
            last_session: String::new(),
        };
        for l in ALL {
            let id = l.spec().id;
            let (c, r) = (get(&format!("cmdc.{id}")), get(&format!("cmdr.{id}")));
            if !c.is_empty() || !r.is_empty() {
                app.cmds.insert(id.to_string(), (c, r));
            }
        }
        app.load_themes();
        let tid = get("theme");
        if let Some(t) = app.themes.iter().find(|t| t.id == tid) {
            app.theme = t.clone();
        }
        app.apply_theme(&cc.egui_ctx);
        app.restore_session();
        if app.docs.is_empty() {
            app.new_doc(Lang::Python);
        }
        app
    }

    fn say(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()));
    }

    // -------- themes

    fn load_themes(&mut self) {
        self.themes.clear();
        for (id, txt) in theme::BUILTIN {
            if let Some(mut t) = theme::parse(id, txt) {
                t.builtin = true;
                self.themes.push(t);
            }
        }
        if let Ok(rd) = std::fs::read_dir(plugins::themes_dir()) {
            let mut user: Vec<Theme> = vec![];
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) == Some("theme") {
                    let id = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    if self.themes.iter().any(|t| t.id == id) {
                        continue;
                    }
                    if let Ok(txt) = std::fs::read_to_string(&p) {
                        if let Some(t) = theme::parse(&id, &txt) {
                            user.push(t);
                        }
                    }
                }
            }
            user.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            self.themes.extend(user);
        }
    }

    fn apply_theme(&self, ctx: &egui::Context) {
        let t = &self.theme;
        let mut v = if t.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = t.side;
        v.window_fill = t.side;
        v.extreme_bg_color = t.bg;
        v.selection.bg_fill = t.selection;
        v.selection.stroke = egui::Stroke::new(1.0, t.fg);
        v.hyperlink_color = t.accent;
        v.widgets.noninteractive.fg_stroke.color = t.fg;
        v.widgets.inactive.fg_stroke.color = t.fg;
        ctx.set_visuals(v);
    }

    fn set_theme(&mut self, id: &str, ctx: &egui::Context) {
        if let Some(t) = self.themes.iter().find(|t| t.id == id) {
            self.theme = t.clone();
            self.apply_theme(ctx);
        }
    }

    // -------- documents

    fn new_doc(&mut self, lang: Lang) {
        let sp = lang.spec();
        let uid = self.next_uid;
        self.next_uid += 1;
        self.docs.push(Doc::new(uid, None, sp.file.to_string(), sp.template.to_string(), lang));
        self.active = self.docs.len() - 1;
        self.plugins_active = false;
    }

    fn open_path(&mut self, p: PathBuf) {
        self.plugins_active = false;
        if let Some(i) = self.docs.iter().position(|d| d.path.as_ref() == Some(&p)) {
            self.active = i;
            return;
        }
        match std::fs::read(&p) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
                let uid = self.next_uid;
                self.next_uid += 1;
                if self.docs.len() == 1 && self.docs[0].path.is_none() && !self.docs[0].dirty {
                    self.remove_recovery(self.docs[0].uid);
                    self.docs.clear();
                }
                let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let lang = Lang::from_path(&p);
                let mut d = Doc::new(uid, Some(p), name, text, lang);
                if d.text.len() > HARD_LIMIT {
                    d.readonly = true;
                    d.line_starts = std::iter::once(0)
                        .chain(d.text.bytes().enumerate().filter(|(_, b)| *b == b'\n').map(|(i, _)| i + 1))
                        .collect();
                    self.say("Large file: opened read-only");
                } else if d.text.len() > SOFT_LIMIT {
                    self.say("Large file: syntax colours and error checks are off");
                }
                self.docs.push(d);
                self.active = self.docs.len() - 1;
            }
            Err(e) => self.say(format!("Cannot open file: {e}")),
        }
    }

    fn remove_recovery(&self, uid: u64) {
        let _ = std::fs::remove_file(config::sub("recovery").join(format!("{uid}.txt")));
    }

    fn save_doc(&mut self, idx: usize) -> bool {
        let Some(doc) = self.docs.get_mut(idx) else { return false };
        let Some(path) = doc.path.clone() else { return false };
        match std::fs::write(&path, doc.text.as_bytes()) {
            Ok(_) => {
                doc.dirty = false;
                let uid = doc.uid;
                self.remove_recovery(uid);
                true
            }
            Err(e) => {
                self.say(format!("Save failed: {e}"));
                false
            }
        }
    }

    fn ask_path(&mut self, kind: PromptKind) {
        #[cfg(windows)]
        {
            let name = self.docs.get(self.active).map(|d| d.name.clone()).unwrap_or_default();
            let mut dlg = rfd::FileDialog::new();
            if let Some(r) = &self.root {
                dlg = dlg.set_directory(r);
            }
            let p = match kind {
                PromptKind::OpenFile => dlg.pick_file(),
                PromptKind::OpenFolder => dlg.pick_folder(),
                PromptKind::SaveAs => dlg.set_file_name(name).save_file(),
            };
            if let Some(p) = p {
                self.handle_path(kind, p);
            } else {
                self.run_after_save = false;
            }
        }
        #[cfg(not(windows))]
        {
            let base = self
                .root
                .clone()
                .or_else(|| std::env::current_dir().ok())
                .unwrap_or_default();
            let text = match kind {
                PromptKind::SaveAs => {
                    let n = self.docs.get(self.active).map(|d| d.name.clone()).unwrap_or_default();
                    base.join(n).to_string_lossy().to_string()
                }
                _ => base.to_string_lossy().to_string(),
            };
            self.prompt = Some(Prompt { kind, text });
        }
    }

    fn handle_path(&mut self, kind: PromptKind, p: PathBuf) {
        match kind {
            PromptKind::OpenFile => self.open_path(p),
            PromptKind::OpenFolder => {
                if p.is_dir() {
                    self.root = Some(p);
                    self.refresh_tree();
                } else {
                    self.say("Not a folder");
                }
            }
            PromptKind::SaveAs => {
                if let Some(d) = self.docs.get_mut(self.active) {
                    d.name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    let l = Lang::from_path(&p);
                    if l != Lang::Plain {
                        d.lang = l;
                    }
                    d.path = Some(p);
                    d.rev += 1;
                }
                let a = self.active;
                self.save_doc(a);
                self.refresh_tree();
                if self.run_after_save {
                    self.run_after_save = false;
                    self.run();
                }
            }
        }
    }

    fn refresh_tree(&mut self) {
        self.tree = match &self.root {
            Some(r) => read_tree(r, 0),
            None => vec![],
        };
    }

    fn remove_doc(&mut self, i: usize) {
        if i < self.docs.len() {
            let uid = self.docs[i].uid;
            self.remove_recovery(uid);
            self.hl_cache.remove(&uid);
            self.docs.remove(i);
            if self.active >= self.docs.len() {
                self.active = self.docs.len().saturating_sub(1);
            }
            if i < self.active {
                self.active -= 1;
            }
        }
    }

    // -------- session / autosave (hot exit: nothing is lost if the app closes)

    fn session_string(&self) -> String {
        let mut s = String::new();
        if let Some(r) = &self.root {
            s += &format!("root\t{}\n", r.display());
        }
        s += &format!("active\t{}\n", self.active);
        for d in &self.docs {
            let p = d.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "-".into());
            s += &format!("doc\t{}\t{}\t{}\t{}\n", d.uid, lang_str(d.lang), p, d.name);
        }
        s
    }

    fn autosave(&mut self) {
        let rec = config::sub("recovery");
        for d in self.docs.iter_mut() {
            let f = rec.join(format!("{}.txt", d.uid));
            if d.dirty || d.path.is_none() {
                if d.rec_rev != d.rev && std::fs::write(&f, &d.text).is_ok() {
                    d.rec_rev = d.rev;
                }
            } else if f.exists() {
                let _ = std::fs::remove_file(&f);
            }
        }
        let s = self.session_string();
        if s != self.last_session
            && std::fs::write(config::config_dir().join("session.txt"), &s).is_ok()
        {
            self.last_session = s;
        }
        self.last_autosave = Instant::now();
    }

    fn restore_session(&mut self) {
        let Ok(s) = std::fs::read_to_string(config::config_dir().join("session.txt")) else { return };
        let mut active = 0usize;
        let mut max_uid = 0u64;
        for line in s.lines() {
            let p: Vec<&str> = line.split('\t').collect();
            match p.first().copied() {
                Some("root") if p.len() > 1 => {
                    let r = PathBuf::from(p[1]);
                    if r.is_dir() {
                        self.root = Some(r);
                    }
                }
                Some("active") => active = p.get(1).and_then(|v| v.parse().ok()).unwrap_or(0),
                Some("doc") if p.len() >= 5 => {
                    let uid: u64 = p[1].parse().unwrap_or(0);
                    if uid == 0 {
                        continue;
                    }
                    let lang = lang_from_str(p[2]);
                    let path = if p[3] == "-" { None } else { Some(PathBuf::from(p[3])) };
                    let rec = config::sub("recovery").join(format!("{uid}.txt"));
                    let (text, dirty) = if let Ok(t) = std::fs::read_to_string(&rec) {
                        (t, true)
                    } else if let Some(pa) = &path {
                        match std::fs::read(pa) {
                            Ok(b) => (String::from_utf8_lossy(&b).replace("\r\n", "\n"), false),
                            Err(_) => continue,
                        }
                    } else {
                        continue;
                    };
                    let mut d = Doc::new(uid, path, p[4].to_string(), text, lang);
                    d.dirty = dirty;
                    d.rec_rev = if dirty { d.rev } else { 0 };
                    max_uid = max_uid.max(uid);
                    self.docs.push(d);
                }
                _ => {}
            }
        }
        self.next_uid = max_uid + 1;
        self.active = active.min(self.docs.len().saturating_sub(1));
        self.refresh_tree();
        self.last_session = s;
    }

    // -------- error checking (background threads, debounced)

    fn resolve_javac(&self) -> String {
        let jp = self.java_path.trim();
        if !jp.is_empty() {
            let p = Path::new(jp);
            if p.file_name().map(|n| n.to_string_lossy().starts_with("java")).unwrap_or(false) {
                let n = if cfg!(windows) { "javac.exe" } else { "javac" };
                return p.with_file_name(n).to_string_lossy().to_string();
            }
        }
        "javac".into()
    }

    fn schedule_check(&mut self) {
        let python = self.resolve_python();
        let javac = self.resolve_javac();
        let Some(d) = self.docs.get_mut(self.active) else { return };
        if d.lang == Lang::Plain || d.rev == d.checked_rev || d.text.len() > SOFT_LIMIT {
            return;
        }
        if d.checking || d.last_edit.elapsed() < Duration::from_millis(600) {
            self.ctx.request_repaint_after(Duration::from_millis(250));
            return;
        }
        d.checking = true;
        let (uid, rev, text, lang) = (d.uid, d.rev, d.text.clone(), d.lang);
        let real_dir = d.path.as_ref().and_then(|p| p.parent()).map(|p| p.to_path_buf()).unwrap_or_default();
        let fname = if d.path.is_some() || lang != Lang::Java {
            d.name.clone()
        } else {
            java_class_name(&text).map(|n| format!("{n}.java")).unwrap_or_else(|| d.name.clone())
        };
        let tx = self.dtx.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let ci = diag::CheckIn {
                lang,
                text: &text,
                python: &python,
                javac: &javac,
                fname: &fname,
                real_dir: &real_dir,
                uid,
            };
            let (diags, note) = diag::check(&ci);
            let _ = tx.send(DiagMsg { uid, rev, diags, note });
            ctx.request_repaint();
        });
    }

    // -------- running code

    fn resolve_python(&self) -> String {
        if !self.python_path.trim().is_empty() {
            return self.python_path.trim().to_string();
        }
        let mut dirs: Vec<PathBuf> = vec![];
        if let Some(r) = &self.root {
            dirs.push(r.clone());
        }
        if let Some(p) = self.docs.get(self.active).and_then(|d| d.path.clone()) {
            for a in p.ancestors().skip(1).take(3) {
                dirs.push(a.to_path_buf());
            }
        }
        for d in dirs {
            for v in [".venv", "venv", "env"] {
                #[cfg(windows)]
                let c = d.join(v).join("Scripts").join("python.exe");
                #[cfg(not(windows))]
                let c = d.join(v).join("bin").join("python");
                if c.exists() {
                    return c.to_string_lossy().to_string();
                }
            }
        }
        if cfg!(windows) { "python".into() } else { "python3".into() }
    }

    fn resolve_java(&self) -> String {
        if self.java_path.trim().is_empty() { "java".into() } else { self.java_path.trim().to_string() }
    }

    fn cmd_for(&self, lang: Lang) -> (String, String) {
        let sp = lang.spec();
        let (dc, dr) = match sp.run {
            Run::Cmd { compile, run } => (compile.to_string(), run.to_string()),
            _ => (String::new(), String::new()),
        };
        match self.cmds.get(sp.id) {
            Some((c, r)) => (
                if c.trim().is_empty() { dc } else { c.clone() },
                if r.trim().is_empty() { dr } else { r.clone() },
            ),
            None => (dc, dr),
        }
    }

    fn build_steps(&self, lang: Lang, path: &Path, uid: u64) -> Vec<Step> {
        let sp = lang.spec();
        let dir = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let file = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let stem = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let hint = sp.install.to_string();
        match sp.run {
            Run::Browser => vec![],
            Run::Sql => vec![Step {
                prog: self.resolve_python(),
                args: ["-u", "-X", "utf8", "-c", diag::SQL_PY, "run", &file].iter().map(|s| s.to_string()).collect(),
                cwd: dir,
                hint,
            }],
            Run::Cmd { .. } => {
                if lang == Lang::Rust {
                    // only files that are part of a Cargo project (src/, examples/, benches/) use `cargo run`
                    if let Some(root) = path.ancestors().skip(1).take(6).find(|d| {
                        d.join("Cargo.toml").exists()
                            && ["src", "examples", "benches"].iter().any(|sub| path.starts_with(d.join(sub)))
                    }) {
                        return vec![Step { prog: "cargo".into(), args: vec!["run".into()], cwd: root.to_path_buf(), hint }];
                    }
                }
                let build_dir = std::env::temp_dir().join("codelabs_build");
                let _ = std::fs::create_dir_all(&build_dir);
                let safe: String = stem.chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' }).collect();
                let out = build_dir.join(format!("{uid}_{safe}")).to_string_lossy().to_string();
                let exe = if cfg!(windows) { format!("{out}.exe") } else { out.clone() };
                let python = self.resolve_python();
                let java = self.resolve_java();
                let subst = |a: &str| -> String {
                    a.replace("{file}", &file)
                        .replace("{path}", &path.to_string_lossy())
                        .replace("{name}", &stem)
                        .replace("{dir}", &dir.to_string_lossy())
                        .replace("{out}", &out)
                        .replace("{exe}", &exe)
                        .replace("{python}", &python)
                        .replace("{java}", &java)
                };
                let (c, r) = self.cmd_for(lang);
                let mut steps = vec![];
                for t in [c, r] {
                    if t.trim().is_empty() {
                        continue;
                    }
                    let args: Vec<String> = config::split_args(&t).iter().map(|a| subst(a)).collect();
                    if args.is_empty() {
                        continue;
                    }
                    steps.push(Step { prog: args[0].clone(), args: args[1..].to_vec(), cwd: dir.clone(), hint: hint.clone() });
                }
                steps
            }
        }
    }

    fn open_in_browser(&mut self, path: &Path) {
        #[cfg(windows)]
        let res = {
            use std::os::windows::process::CommandExt;
            let mut c = Command::new("cmd");
            c.arg("/C").raw_arg(format!("start \"\" \"{}\"", path.display()));
            config::no_window(&mut c);
            c.spawn()
        };
        #[cfg(target_os = "macos")]
        let res = Command::new("open").arg(path).spawn();
        #[cfg(all(not(windows), not(target_os = "macos")))]
        let res = Command::new("xdg-open").arg(path).spawn();
        match res {
            Ok(_) => self.out.push((2, format!("Opened {} in your default browser.\n", path.display()))),
            Err(e) => self.out.push((1, format!("Could not open the browser: {e}\n"))),
        }
    }

    fn run(&mut self) {
        let Some(doc) = self.docs.get(self.active) else { return };
        if doc.lang == Lang::Plain {
            self.say("Choose a language (bottom-right) or save with a known extension such as .py .js .c .rs");
            return;
        }
        if doc.path.is_none() {
            self.run_after_save = true;
            self.ask_path(PromptKind::SaveAs);
            return;
        }
        let a = self.active;
        if self.docs[a].dirty {
            self.save_doc(a);
        }
        self.docs[a].rt_diags.clear();
        self.bottom_tab = 0;
        let doc = &self.docs[a];
        let path = doc.path.clone().unwrap();
        let lang = doc.lang;
        let uid = doc.uid;
        self.out.clear();
        if lang == Lang::Html {
            self.stop();
            self.open_in_browser(&path);
            return;
        }
        let steps = self.build_steps(lang, &path, uid);
        if steps.is_empty() {
            self.out.push((1, format!("No run command is set for {}. Add one in Settings.\n", lang.name())));
            return;
        }
        self.start_steps(steps);
        if self.running {
            self.run_ctx = Some((uid, lang, path));
        }
    }

    fn start(&mut self, prog: String, args: Vec<String>, cwd: PathBuf) {
        self.start_steps(vec![Step { prog, args, cwd, hint: String::new() }]);
    }

    fn start_steps(&mut self, steps: Vec<Step>) {
        self.stop();
        self.run_ctx = None;
        self.chain = steps.into();
        if let Some(first) = self.chain.pop_front() {
            self.spawn_step(first);
        }
    }

    fn spawn_step(&mut self, step: Step) {
        let Step { prog, args, cwd, hint } = step;
        self.out.push((2, format!("> {} {}\n", prog, args.join(" "))));
        let spawn = |p: &str| {
            let mut cmd = config::command(p, &args);
            cmd.current_dir(&cwd)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .env("PYTHONUNBUFFERED", "1")
                .env("PYTHONIOENCODING", "utf-8");
            config::no_window(&mut cmd);
            cmd.spawn()
        };
        #[allow(unused_mut)]
        let mut res = spawn(&prog);
        #[cfg(windows)]
        if res.is_err() && prog == "python" {
            res = spawn("py");
        }
        let mut child = match res {
            Ok(c) => c,
            Err(e) => {
                let hint = if hint.is_empty() { "Check that the tool is installed and on your PATH.".to_string() } else { hint };
                self.out.push((1, format!("Could not start `{prog}`: {e}\n{hint}\n")));
                self.chain.clear();
                self.running = false;
                return;
            }
        };
        let (tx, rx) = channel::<Msg>();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        self.stdin = child.stdin.take();
        let child = Arc::new(Mutex::new(child));

        let mut readers = vec![];
        if let Some(mut s) = stdout {
            let tx = tx.clone();
            let ctx = self.ctx.clone();
            readers.push(thread::spawn(move || {
                let mut buf = [0u8; 4096];
                while let Ok(n) = s.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    let _ = tx.send(Msg::Out(String::from_utf8_lossy(&buf[..n]).to_string()));
                    ctx.request_repaint();
                }
            }));
        }
        if let Some(mut s) = stderr {
            let tx = tx.clone();
            let ctx = self.ctx.clone();
            readers.push(thread::spawn(move || {
                let mut buf = [0u8; 4096];
                while let Ok(n) = s.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    let _ = tx.send(Msg::Err(String::from_utf8_lossy(&buf[..n]).to_string()));
                    ctx.request_repaint();
                }
            }));
        }
        {
            let child = child.clone();
            let ctx = self.ctx.clone();
            thread::spawn(move || {
                let code = loop {
                    thread::sleep(Duration::from_millis(40));
                    let st = child.lock().unwrap().try_wait();
                    match st {
                        Ok(Some(s)) => break s.code(),
                        Ok(None) => {}
                        Err(_) => break None,
                    }
                };
                for r in readers {
                    let _ = r.join();
                }
                let _ = tx.send(Msg::Exit(code));
                ctx.request_repaint();
            });
        }
        self.child = Some(child);
        self.rx = Some(rx);
        self.running = true;
    }

    fn stop(&mut self) {
        self.chain.clear();
        if let Some(c) = &self.child {
            let _ = c.lock().unwrap().kill();
        }
        self.child = None;
        self.stdin = None;
        self.running = false;
        self.rx = None;
    }

    fn push_out(&mut self, kind: u8, s: String) {
        if let Some(last) = self.out.last_mut() {
            if last.0 == kind {
                last.1.push_str(&s);
                return;
            }
        }
        self.out.push((kind, s));
    }

    fn poll(&mut self) {
        // process output
        let mut msgs = vec![];
        if let Some(rx) = &self.rx {
            while let Ok(m) = rx.try_recv() {
                msgs.push(m);
            }
        }
        for m in msgs {
            match m {
                Msg::Out(s) => self.push_out(0, s),
                Msg::Err(s) => self.push_out(1, s),
                Msg::Exit(code) => {
                    if code == Some(0) && !self.chain.is_empty() {
                        self.child = None;
                        self.stdin = None;
                        self.rx = None;
                        self.running = false;
                        self.push_out(2, "[build ok]\n\n".into());
                        if let Some(next) = self.chain.pop_front() {
                            self.spawn_step(next);
                        }
                        break;
                    }
                    self.chain.clear();
                    let txt = match code {
                        Some(c) => format!("\n[Process finished with exit code {c}]\n"),
                        None => "\n[Process terminated]\n".to_string(),
                    };
                    self.push_out(2, txt);
                    self.running = false;
                    self.child = None;
                    self.stdin = None;
                    self.rx = None;
                    if let Some((uid, lang, path)) = self.run_ctx.take() {
                        let stderr: String = self
                            .out
                            .iter()
                            .filter(|(k, _)| *k == 1)
                            .map(|(_, s)| s.as_str())
                            .collect::<Vec<_>>()
                            .join("");
                        let v = diag::parse_runtime(lang, &stderr, &path);
                        let n = v.first().map(|d| d.line);
                        if let Some(d) = self.docs.iter_mut().find(|d| d.uid == uid) {
                            d.rt_diags = v;
                        }
                        if let Some(n) = n {
                            self.say(format!("Error on line {n} (see Problems)"));
                        }
                    }
                }
            }
        }
        // diagnostics results
        while let Ok(m) = self.drx.try_recv() {
            if let Some(d) = self.docs.iter_mut().find(|d| d.uid == m.uid) {
                d.checking = false;
                d.checked_rev = m.rev;
                d.diags = m.diags;
            }
            self.check_note = m.note;
        }
        // plugin results
        while let Ok(m) = self.prx.try_recv() {
            match m {
                PMsg::Index(Ok(v)) => {
                    self.registry = v;
                    self.registry_loaded = true;
                    self.plugin_status = format!("{} themes available", self.registry.len());
                }
                PMsg::Index(Err(e)) => {
                    self.registry_loaded = true;
                    self.registry.clear();
                    self.plugin_status = e;
                }
                PMsg::Installed(Ok((id, text))) => {
                    let path = plugins::themes_dir().join(format!("{id}.theme"));
                    match std::fs::write(&path, text) {
                        Ok(_) => {
                            self.load_themes();
                            let ctx = self.ctx.clone();
                            self.set_theme(&id, &ctx);
                            self.plugin_status = format!("Installed and applied '{}'", self.theme.name);
                        }
                        Err(e) => self.plugin_status = format!("Could not save theme: {e}"),
                    }
                }
                PMsg::Installed(Err(e)) => self.plugin_status = format!("Install failed: {e}"),
            }
        }
    }

    fn send_input(&mut self) {
        let line = std::mem::take(&mut self.input);
        if let Some(si) = &mut self.stdin {
            let _ = si.write_all(format!("{line}\n").as_bytes());
            let _ = si.flush();
            self.push_out(2, format!("{line}\n"));
        }
    }

    fn pip(&mut self, extra: Vec<String>) {
        let py = self.resolve_python();
        let mut args = vec!["-m".to_string(), "pip".to_string()];
        args.extend(extra);
        let cwd = self.root.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_default();
        self.out.clear();
        self.start(py, args, cwd);
    }

    // -------- find

    fn compute_find(&mut self, id: egui::Id, idx: usize, fwd: bool) -> Option<(usize, usize)> {
        let q = self.find_query.to_ascii_lowercase();
        if q.is_empty() {
            self.find_status.clear();
            return None;
        }
        let low = self.docs[idx].text.to_ascii_lowercase();
        let hits: Vec<usize> = low.match_indices(&q).map(|(i, _)| i).collect();
        if hits.is_empty() {
            self.find_status = "No results".into();
            return None;
        }
        let (cmin, cmax) = egui::TextEdit::load_state(&self.ctx, id)
            .and_then(|s| s.cursor.char_range())
            .map(|r| {
                let t = &self.docs[idx].text;
                (
                    byte_of(t, r.primary.index.min(r.secondary.index)),
                    byte_of(t, r.primary.index.max(r.secondary.index)),
                )
            })
            .unwrap_or((0, 0));
        let pos = if fwd {
            hits.iter().position(|&h| h >= cmax).unwrap_or(0)
        } else {
            hits.iter().rposition(|&h| h < cmin).unwrap_or(hits.len() - 1)
        };
        self.find_status = format!("{} of {}", pos + 1, hits.len());
        let start = self.docs[idx].text[..hits[pos]].chars().count();
        Some((start, start + q.chars().count()))
    }

    fn goto_line(&mut self, line: usize) {
        if let Some(d) = self.docs.get(self.active) {
            let a: usize = d
                .text
                .split('\n')
                .take(line.saturating_sub(1))
                .map(|l| l.chars().count() + 1)
                .sum();
            self.pending_select = Some((a, a));
            self.plugins_active = false;
        }
    }

    // -------- UI: editor

    fn editor_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let idx = self.active;
        if idx >= self.docs.len() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new("Ctrl+N new file   •   Ctrl+O open file   •   Ctrl+Shift+O open folder")
                        .color(Color32::GRAY),
                );
            });
            return;
        }
        let font = FontId::monospace(self.font_size);
        let uid = self.docs[idx].uid;
        let id = egui::Id::new(("editor", uid));
        let lang = self.docs[idx].lang;

        if self.docs[idx].readonly {
            self.cursor_pos = (1, 1);
            let d = &self.docs[idx];
            let row_h = ui.fonts(|f| f.row_height(&font));
            let n = d.line_starts.len();
            let fg = self.theme.fg;
            ui.label(
                RichText::new("Read-only: file is larger than 300 KB (shown with a light viewer to keep the editor fast).")
                    .color(Color32::GRAY),
            );
            egui::ScrollArea::both().auto_shrink([false, false]).show_rows(ui, row_h, n, |ui, range| {
                for i in range {
                    let a = d.line_starts[i];
                    let b = if i + 1 < n { d.line_starts[i + 1] - 1 } else { d.text.len() };
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("{:>7}  {}", i + 1, &d.text[a..b])).font(font.clone()).color(fg),
                        )
                        .wrap(false),
                    );
                }
            });
            return;
        }

        // ---- keyboard: undo/redo, Tab, Shift+Tab, Enter
        if ctx.memory(|m| m.has_focus(id)) {
            let redo = ctx.input_mut(|i| {
                i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z))
                    || i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::Y))
            });
            let undo = !redo
                && ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::Z)));
            if undo || redo {
                let r = if undo { self.docs[idx].do_undo() } else { self.docs[idx].do_redo() };
                if let Some(c) = r {
                    if let Some(mut st) = egui::TextEdit::load_state(&ctx, id) {
                        st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(c))));
                        st.store(&ctx, id);
                    }
                }
            }
            let stab = ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Tab));
            let tab = !stab && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
            let enter = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
            if tab || stab || enter {
                if let Some(mut st) = egui::TextEdit::load_state(&ctx, id) {
                    if let Some(r) = st.cursor.char_range() {
                        let doc = &mut self.docs[idx];
                        let new = edit_key(&mut doc.text, r, tab, stab, enter, lang);
                        doc.changed(true, new);
                        st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(new))));
                        st.store(&ctx, id);
                    }
                }
            }
        }

        let mut select = self.pending_select.take();
        if let Some(fwd) = self.find_action.take() {
            if let Some(s) = self.compute_find(id, idx, fwd) {
                select = Some(s);
            }
        }

        let row_h = ctx.fonts(|f| f.row_height(&font));
        let avail = ui.available_size();
        let rows = ((avail.y / row_h) as usize).max(1);
        let width = avail.x;

        // ---- values captured for the layouter / gutter
        let ppp = ctx.pixels_per_point();
        let pal = self.theme.syn;
        let err_col = self.theme.error;
        let gutter_col = self.theme.gutter;
        let theme_id = self.theme.id.clone();
        let size = self.font_size;
        let big = self.docs[idx].text.len() > SOFT_LIMIT;
        let diags = if big { vec![] } else { self.docs[idx].all_diags() };
        let eff_lang = if big { Lang::Plain } else { lang };
        let cache = &mut self.hl_cache;
        let text = &mut self.docs[idx].text;

        let (changed, cursor) = egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    // gutter with red error line numbers
                    let lines = text.matches('\n').count() + 1;
                    let w = lines.to_string().len().max(3);
                    let mut errl: Vec<usize> = diags.iter().map(|d| d.line).collect();
                    errl.sort();
                    errl.dedup();
                    let mut job = LayoutJob::default();
                    job.wrap.max_width = f32::INFINITY;
                    let nf = TextFormat::simple(font.clone(), gutter_col);
                    let ef = TextFormat::simple(font.clone(), err_col);
                    let mut buf = String::new();
                    let mut cur_err = false;
                    for n in 1..=lines {
                        let is_err = errl.binary_search(&n).is_ok();
                        if is_err != cur_err && !buf.is_empty() {
                            job.append(&buf, 0.0, if cur_err { ef.clone() } else { nf.clone() });
                            buf.clear();
                        }
                        cur_err = is_err;
                        if n > 1 {
                            buf.push('\n');
                        }
                        buf.push_str(&format!("{:>w$}", n, w = w));
                    }
                    job.append(&buf, 0.0, if cur_err { ef } else { nf });
                    ui.add(egui::Label::new(job).selectable(false));

                    let f2 = font.clone();
                    let diags2 = diags.clone();
                    let mut layouter = |ui: &egui::Ui, s: &str, _w: f32| {
                        let key = hl_key(s, eff_lang, size, ppp, &theme_id, &diags2);
                        if let Some((k, g)) = cache.get(&uid) {
                            if *k == key {
                                return g.clone();
                            }
                        }
                        let errs = diag::diag_ranges(s, &diags2);
                        let job = highlight(s, eff_lang, f2.clone(), &pal, &errs, err_col);
                        let g = ui.fonts(|f| f.layout_job(job));
                        cache.insert(uid, (key, g.clone()));
                        g
                    };
                    let out = egui::TextEdit::multiline(text)
                        .id(id)
                        .font(font.clone())
                        .frame(false)
                        .desired_width(width - 60.0)
                        .desired_rows(rows)
                        .lock_focus(true)
                        .layouter(&mut layouter)
                        .show(ui);

                    if let Some((a, b)) = select {
                        let mut st = out.state.clone();
                        st.cursor
                            .set_char_range(Some(CCursorRange::two(CCursor::new(a), CCursor::new(b))));
                        st.store(&ctx, id);
                        out.response.request_focus();
                        let cur = out.galley.from_ccursor(CCursor::new(a));
                        let r = out.galley.pos_from_cursor(&cur).translate(out.galley_pos.to_vec2());
                        ui.scroll_to_rect(r.expand(40.0), Some(Align::Center));
                        ctx.request_repaint();
                    }
                    let cur = out.state.cursor.char_range().map(|r| r.primary.index);
                    (out.response.changed(), cur)
                })
                .inner
            })
            .inner;

        if changed {
            self.docs[idx].changed(false, cursor.unwrap_or(0));
        }
        if let Some(c) = cursor {
            self.cursor_pos = line_col(&self.docs[idx].text, c);
        } else {
            self.cursor_pos = (1, 1);
        }
    }

    // -------- UI: output / problems

    fn output_ui(&mut self, ui: &mut egui::Ui, in_window: bool) {
        ui.horizontal(|ui| {
            if in_window {
                ui.label(RichText::new("OUTPUT").strong());
            }
            if ui.small_button("Clear").clicked() {
                self.out.clear();
            }
            let label = if in_window { "Dock into main window" } else { "Pop out to window" };
            if ui.small_button(label).clicked() {
                self.output_detached = !self.output_detached;
            }
            if self.running {
                ui.spinner();
                ui.label("running…");
            }
        });
        let h = (ui.available_height() - 30.0).max(20.0);
        egui::ScrollArea::vertical()
            .id_source(("out_scroll", in_window))
            .max_height(h)
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                let mut job = LayoutJob::default();
                job.wrap.max_width = ui.available_width();
                let f = FontId::monospace(self.font_size - 1.0);
                for (k, s) in &self.out {
                    let color = match k {
                        0 => self.theme.fg,
                        1 => self.theme.error,
                        _ => self.theme.accent,
                    };
                    job.append(s, 0.0, TextFormat::simple(f.clone(), color));
                }
                ui.add(egui::Label::new(job).selectable(true));
            });
        ui.horizontal(|ui| {
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.input)
                    .hint_text("type input for the running program (stdin) and press Enter")
                    .desired_width(f32::INFINITY)
                    .font(egui::TextStyle::Monospace),
            );
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                if self.running {
                    self.send_input();
                }
                r.request_focus();
            }
        });
    }

    fn problems_ui(&mut self, ui: &mut egui::Ui) {
        let diags = self.docs.get(self.active).map(|d| d.all_diags()).unwrap_or_default();
        if diags.is_empty() {
            ui.label(RichText::new("No problems detected.").color(Color32::GRAY));
        }
        let mut jump = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for d in &diags {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if d.runtime { "runtime" } else { "error" })
                            .color(self.theme.error)
                            .monospace(),
                    );
                    let col = if d.col > 0 { format!(", Col {}", d.col) } else { String::new() };
                    if ui
                        .selectable_label(false, format!("Ln {}{}: {}", d.line, col, d.msg))
                        .clicked()
                    {
                        jump = Some(d.line);
                    }
                });
            }
            if let Some(n) = &self.check_note {
                ui.add_space(6.0);
                ui.label(RichText::new(n).small().color(Color32::GRAY));
            }
        });
        if let Some(l) = jump {
            self.goto_line(l);
        }
    }

    fn bottom_ui(&mut self, ui: &mut egui::Ui) {
        let n = self.docs.get(self.active).map(|d| d.all_diags().len()).unwrap_or(0);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.bottom_tab, 0u8, "OUTPUT");
            let lbl = if n > 0 { format!("PROBLEMS ({n})") } else { "PROBLEMS".to_string() };
            let r = ui.selectable_value(&mut self.bottom_tab, 1u8, RichText::new(lbl).color(if n > 0 {
                self.theme.error
            } else {
                self.theme.fg
            }));
            let _ = r;
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                let cur = self.docs.get(self.active).map(|d| d.lang);
                if let Some(cur) = cur {
                    let mut pick: Option<Lang> = None;
                    ui.menu_button(RichText::new(cur.name()).strong(), |ui| {
                        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                            for l in ALL.iter().copied().chain(std::iter::once(Lang::Plain)) {
                                if ui.selectable_label(l == cur, l.name()).clicked() {
                                    pick = Some(l);
                                    ui.close_menu();
                                }
                            }
                        });
                    });
                    if let Some(l) = pick {
                        if let Some(d) = self.docs.get_mut(self.active) {
                            d.lang = l;
                            d.rev += 1;
                            d.diags.clear();
                            d.rt_diags.clear();
                        }
                    }
                }
                ui.label(
                    RichText::new(format!("Ln {}, Col {}", self.cursor_pos.0, self.cursor_pos.1))
                        .color(Color32::GRAY),
                );
                if let Some(d) = self
                    .docs
                    .get(self.active)
                    .and_then(|d| d.all_diags().into_iter().find(|x| x.line == self.cursor_pos.0))
                {
                    ui.label(RichText::new(&d.msg).color(self.theme.error));
                } else if let Some((t, at)) = &self.toast {
                    if at.elapsed() < Duration::from_secs(5) {
                        ui.label(RichText::new(t).color(Color32::from_rgb(230, 180, 80)));
                    }
                }
            });
        });
        ui.separator();
        if self.bottom_tab == 1 {
            self.problems_ui(ui);
        } else if self.output_detached {
            ui.label(RichText::new("Output is open in a separate window.").color(Color32::GRAY));
            if ui.button("Dock output back here").clicked() {
                self.output_detached = false;
            }
        } else {
            self.output_ui(ui, false);
        }
    }

    // -------- UI: plugins tab

    fn swatch(ui: &mut egui::Ui, t: &Theme) {
        let (r, _) = ui.allocate_exact_size(egui::vec2(96.0, 18.0), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(r, 3.0, t.bg);
        p.rect_stroke(r, 3.0, egui::Stroke::new(1.0, Color32::from_gray(110)));
        for (i, k) in [1usize, 3, 6, 7, 5].iter().enumerate() {
            p.rect_filled(
                egui::Rect::from_min_size(r.min + egui::vec2(5.0 + i as f32 * 17.0, 6.0), egui::vec2(12.0, 6.0)),
                1.0,
                t.syn[*k],
            );
        }
    }

    fn plugins_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut apply: Option<String> = None;
        let mut remove: Option<String> = None;
        let mut install: Option<(String, String)> = None;
        let mut reload = false;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.heading("Plugins");
            ui.label(
                RichText::new("Themes are plain colour files - nothing here runs code, so the editor stays fast and safe.")
                    .color(Color32::GRAY),
            );
            ui.add_space(8.0);
            ui.strong("Installed themes");
            ui.add_space(2.0);
            for t in &self.themes {
                ui.horizontal(|ui| {
                    Self::swatch(ui, t);
                    if ui.selectable_label(t.id == self.theme.id, &t.name).clicked() {
                        apply = Some(t.id.clone());
                    }
                    if t.id == self.theme.id {
                        ui.label(RichText::new("active").small().color(Color32::GRAY));
                    }
                    if !t.builtin && ui.small_button("Remove").clicked() {
                        remove = Some(t.id.clone());
                    }
                });
            }
            ui.add_space(10.0);
            ui.separator();
            ui.strong("Download themes");
            ui.horizontal(|ui| {
                ui.label("Registry (URL or path to index.txt):");
                ui.add(egui::TextEdit::singleline(&mut self.registry_src).desired_width(360.0));
                if ui.button("Load").clicked() {
                    reload = true;
                }
            });
            for e in &self.registry {
                let have = self.themes.iter().any(|t| t.id == e.id);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&e.name).strong());
                    ui.label(RichText::new(&e.desc).small().color(Color32::GRAY));
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if have {
                            ui.label(RichText::new("installed").small().color(Color32::GRAY));
                        } else if ui.button("Install").clicked() {
                            install = Some((e.id.clone(), e.src.clone()));
                        }
                    });
                });
            }
            ui.add_space(10.0);
            ui.separator();
            ui.strong("Install from a URL or file");
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.plugin_url)
                        .hint_text("https://…/mytheme.theme   or   C:\\path\\mytheme.theme")
                        .desired_width(420.0),
                );
                if ui.button("Install").clicked() && !self.plugin_url.trim().is_empty() {
                    let u = self.plugin_url.trim().to_string();
                    install = Some((plugins::id_from_src(&u), u));
                }
            });
            ui.add_space(8.0);
            if !self.plugin_status.is_empty() {
                ui.label(RichText::new(&self.plugin_status).color(self.theme.accent));
            }
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("Your themes folder: {}", plugins::themes_dir().display()))
                    .small()
                    .color(Color32::GRAY),
            );
        });
        if let Some(id) = apply {
            self.set_theme(&id, &ctx);
        }
        if let Some(id) = remove {
            let _ = std::fs::remove_file(plugins::themes_dir().join(format!("{id}.theme")));
            self.load_themes();
            if self.theme.id == id {
                self.set_theme("dark-plus", &ctx);
            }
        }
        if reload {
            self.plugin_status = "Loading…".into();
            plugins::spawn_index(self.registry_src.clone(), self.ptx.clone(), ctx.clone());
        }
        if let Some((id, src)) = install {
            self.plugin_status = format!("Installing {id}…");
            plugins::spawn_install(id, src, self.ptx.clone(), ctx.clone());
        }
    }
}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("python_path", self.python_path.clone());
        storage.set_string("java_path", self.java_path.clone());
        storage.set_string("font_size", self.font_size.to_string());
        storage.set_string("theme", self.theme.id.clone());
        storage.set_string("registry", self.registry_src.clone());
        for l in ALL {
            let id = l.spec().id;
            let (c, r) = self.cmds.get(id).cloned().unwrap_or_default();
            storage.set_string(&format!("cmdc.{id}"), c);
            storage.set_string(&format!("cmdr.{id}"), r);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.stop();
        self.autosave();
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        if self.running {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if self.last_autosave.elapsed() > Duration::from_secs(2) {
            self.autosave();
        }
        ctx.request_repaint_after(Duration::from_secs(2));
        self.schedule_check();
        let mut acts: Vec<Act> = vec![];

        // ---- shortcuts
        let sc = |m: Modifiers, k: Key| KeyboardShortcut::new(m, k);
        let cs = Modifiers::COMMAND | Modifiers::SHIFT;
        ctx.input_mut(|i| {
            if i.consume_shortcut(&sc(cs, Key::S)) {
                acts.push(Act::SaveAs);
            } else if i.consume_shortcut(&sc(cs, Key::O)) {
                acts.push(Act::OpenFolder);
            } else if i.consume_shortcut(&sc(Modifiers::COMMAND, Key::S)) {
                acts.push(Act::Save);
            } else if i.consume_shortcut(&sc(Modifiers::COMMAND, Key::O)) {
                acts.push(Act::OpenFile);
            } else if i.consume_shortcut(&sc(Modifiers::COMMAND, Key::N)) {
                acts.push(Act::New(Lang::Python));
            } else if i.consume_shortcut(&sc(Modifiers::COMMAND, Key::W)) {
                acts.push(Act::Close(usize::MAX));
            } else if i.consume_shortcut(&sc(Modifiers::COMMAND, Key::F)) {
                acts.push(Act::Find);
            } else if i.consume_shortcut(&sc(Modifiers::SHIFT, Key::F5)) {
                acts.push(Act::Stop);
            } else if i.consume_key(Modifiers::NONE, Key::F5) {
                acts.push(Act::Run);
            } else if i.consume_key(Modifiers::SHIFT, Key::F3) {
                self.find_action = Some(false);
            } else if i.consume_key(Modifiers::NONE, Key::F3) {
                self.find_action = Some(true);
            }
        });

        let theme = self.theme.clone();

        // ---- menu bar
        egui::TopBottomPanel::top("menu").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button("File", |ui| {
                    ui.menu_button("New file", |ui| {
                        for l in ALL {
                            if ui.button(l.name()).clicked() {
                                acts.push(Act::New(l));
                                ui.close_menu();
                            }
                        }
                    });
                    if ui.button("New Python file     Ctrl+N").clicked() {
                        acts.push(Act::New(Lang::Python));
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Open File…      Ctrl+O").clicked() {
                        acts.push(Act::OpenFile);
                        ui.close_menu();
                    }
                    if ui.button("Open Folder…    Ctrl+Shift+O").clicked() {
                        acts.push(Act::OpenFolder);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Save            Ctrl+S").clicked() {
                        acts.push(Act::Save);
                        ui.close_menu();
                    }
                    if ui.button("Save As…        Ctrl+Shift+S").clicked() {
                        acts.push(Act::SaveAs);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Settings…").clicked() {
                        self.show_settings = true;
                        ui.close_menu();
                    }
                });
                ui.menu_button("Edit", |ui| {
                    if ui.button("Find…   Ctrl+F").clicked() {
                        acts.push(Act::Find);
                        ui.close_menu();
                    }
                });
                ui.menu_button("View", |ui| {
                    ui.menu_button("Theme", |ui| {
                        for t in &self.themes {
                            if ui.selectable_label(t.id == self.theme.id, &t.name).clicked() {
                                acts.push(Act::Theme(t.id.clone()));
                                ui.close_menu();
                            }
                        }
                    });
                    let l = if self.output_detached { "Dock output into main window" } else { "Pop out output window" };
                    if ui.button(l).clicked() {
                        acts.push(Act::ToggleOutput);
                        ui.close_menu();
                    }
                    if ui.button("Plugins & themes…").clicked() {
                        acts.push(Act::Plugins);
                        ui.close_menu();
                    }
                });
                ui.menu_button("Run", |ui| {
                    if ui.button("Run current file   F5").clicked() {
                        acts.push(Act::Run);
                        ui.close_menu();
                    }
                    if ui.button("Stop               Shift+F5").clicked() {
                        acts.push(Act::Stop);
                        ui.close_menu();
                    }
                });
                ui.menu_button("Python", |ui| {
                    if ui.button("Install package (pip)…").clicked() {
                        self.show_pip = true;
                        ui.close_menu();
                    }
                    if ui.button("List installed packages").clicked() {
                        acts.push(Act::Pip(vec!["list".into()]));
                        ui.close_menu();
                    }
                    if ui.button("Show interpreter version").clicked() {
                        acts.push(Act::Pip(vec!["--version".into()]));
                        ui.close_menu();
                    }
                });
                if ui.button("Plugins").clicked() {
                    acts.push(Act::Plugins);
                }
                ui.separator();
                let run_btn = ui.add_enabled(!self.running, egui::Button::new("▶ Run"));
                if run_btn.clicked() {
                    acts.push(Act::Run);
                }
                if ui.add_enabled(self.running, egui::Button::new("■ Stop")).clicked() {
                    acts.push(Act::Stop);
                }
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("python: {}", self.resolve_python()))
                            .small()
                            .color(Color32::GRAY),
                    );
                });
            });
        });

        // ---- bottom: output / problems
        egui::TopBottomPanel::bottom("output")
            .resizable(true)
            .default_height(230.0)
            .min_height(80.0)
            .frame(egui::Frame::none().fill(theme.side).inner_margin(6.0))
            .show(ctx, |ui| self.bottom_ui(ui));

        // ---- sidebar
        egui::SidePanel::left("files")
            .resizable(true)
            .default_width(210.0)
            .frame(egui::Frame::none().fill(theme.side).inner_margin(6.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("EXPLORER").strong());
                    if self.root.is_some() && ui.small_button("Refresh").clicked() {
                        acts.push(Act::Refresh);
                    }
                });
                ui.separator();
                if let Some(r) = &self.root {
                    ui.label(
                        RichText::new(r.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())
                            .strong(),
                    );
                    let mut open = None;
                    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                        for n in &self.tree {
                            show_node(ui, n, &mut open);
                        }
                    });
                    if let Some(p) = open {
                        self.open_path(p);
                    }
                } else if ui.button("Open Folder…").clicked() {
                    acts.push(Act::OpenFolder);
                }
            });

        // ---- central: tabs + find + editor / plugins
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(theme.bg).inner_margin(4.0))
            .show(ctx, |ui| {
                let mut new_active = None;
                let mut plugin_tab = false;
                egui::ScrollArea::horizontal().id_source("tabs").max_height(28.0).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (i, d) in self.docs.iter().enumerate() {
                            let label = format!("{}{}", d.name, if d.dirty { " *" } else { "" });
                            let sel = i == self.active && !self.plugins_active;
                            if ui.selectable_label(sel, label).clicked() {
                                new_active = Some(i);
                            }
                            if ui.small_button("×").clicked() {
                                acts.push(Act::Close(i));
                            }
                            ui.add_space(6.0);
                        }
                        if self.plugins_open {
                            if ui.selectable_label(self.plugins_active, "Plugins").clicked() {
                                plugin_tab = true;
                            }
                            if ui.small_button("×").clicked() {
                                acts.push(Act::ClosePlugins);
                            }
                        }
                    });
                });
                if let Some(i) = new_active {
                    self.active = i;
                    self.plugins_active = false;
                }
                if plugin_tab {
                    self.plugins_active = true;
                }
                ui.separator();

                if self.plugins_active && self.plugins_open {
                    self.plugins_ui(ui);
                    return;
                }
                if self.find_open {
                    ui.horizontal(|ui| {
                        ui.label("Find:");
                        let r = ui.add(egui::TextEdit::singleline(&mut self.find_query).desired_width(220.0));
                        if self.find_focus {
                            r.request_focus();
                            self.find_focus = false;
                        }
                        if r.changed() {
                            self.find_status.clear();
                        }
                        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            self.find_action = Some(!ui.input(|i| i.modifiers.shift));
                        }
                        if ui.button("Prev").clicked() {
                            self.find_action = Some(false);
                        }
                        if ui.button("Next").clicked() {
                            self.find_action = Some(true);
                        }
                        ui.label(RichText::new(&self.find_status).color(Color32::GRAY));
                        if ui.button("Close").clicked() {
                            self.find_open = false;
                        }
                    });
                    ui.separator();
                }
                self.editor_ui(ui);
            });

        // ---- detached output window (real OS window, can sit beside the editor)
        if self.output_detached {
            let vid = egui::ViewportId::from_hash_of("codelabs_output_window");
            let builder = egui::ViewportBuilder::default()
                .with_title("CODELabs - Output")
                .with_inner_size([640.0, 520.0]);
            let side = theme.side;
            ctx.show_viewport_immediate(vid, builder, |ctx, class| {
                if class == egui::ViewportClass::Embedded {
                    let mut open = true;
                    egui::Window::new("Output")
                        .open(&mut open)
                        .default_size([560.0, 320.0])
                        .show(ctx, |ui| self.output_ui(ui, true));
                    if !open {
                        self.output_detached = false;
                    }
                } else {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::none().fill(side).inner_margin(6.0))
                        .show(ctx, |ui| self.output_ui(ui, true));
                    if ctx.input(|i| i.viewport().close_requested()) {
                        self.output_detached = false;
                    }
                }
            });
        }

        // ---- windows
        if self.show_settings {
            let mut open = true;
            egui::Window::new("Settings").open(&mut open).resizable(false).show(ctx, |ui| {
                ui.label("Python interpreter (leave empty = auto: .venv / venv in project, else system python):");
                ui.add(egui::TextEdit::singleline(&mut self.python_path).desired_width(420.0));
                ui.label(RichText::new(format!("currently using: {}", self.resolve_python())).small());
                ui.add_space(6.0);
                ui.label("Java launcher (leave empty = `java` from PATH, needs JDK 11+):");
                ui.add(egui::TextEdit::singleline(&mut self.java_path).desired_width(420.0));
                ui.add_space(6.0);
                ui.add(egui::Slider::new(&mut self.font_size, 10.0..=32.0).text("Editor font size"));
                ui.add_space(8.0);
                ui.strong("Run commands per language (empty = default)");
                ui.label(
                    RichText::new("Placeholders: {file} {path} {name} {dir} {out} {exe} {python} {java}")
                        .small()
                        .color(Color32::GRAY),
                );
                egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                    for l in ALL {
                        if let Run::Cmd { compile, run } = l.spec().run {
                            ui.collapsing(l.name(), |ui| {
                                let e = self.cmds.entry(l.spec().id.to_string()).or_default();
                                if !compile.is_empty() {
                                    ui.label("build:");
                                    ui.add(egui::TextEdit::singleline(&mut e.0).hint_text(compile).desired_width(420.0));
                                }
                                ui.label("run:");
                                ui.add(egui::TextEdit::singleline(&mut e.1).hint_text(run).desired_width(420.0));
                                ui.label(RichText::new(l.spec().install).small().color(Color32::GRAY));
                            });
                        }
                    }
                });
            });
            self.show_settings = open;
        }
        if self.show_pip {
            let mut open = true;
            egui::Window::new("Install Python packages").open(&mut open).resizable(false).show(ctx, |ui| {
                ui.label("Package name(s), e.g.  numpy pandas requests");
                let r = ui.add(egui::TextEdit::singleline(&mut self.pip_pkg).desired_width(380.0));
                let go = ui.button("pip install").clicked()
                    || (r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)));
                if go && !self.pip_pkg.trim().is_empty() {
                    let mut a = vec!["install".to_string()];
                    a.extend(self.pip_pkg.split_whitespace().map(|s| s.to_string()));
                    acts.push(Act::Pip(a));
                }
            });
            self.show_pip = open;
        }
        if let Some(p) = &mut self.prompt {
            let mut done: Option<bool> = None;
            let title = match p.kind {
                PromptKind::OpenFile => "Open file – enter path",
                PromptKind::OpenFolder => "Open folder – enter path",
                PromptKind::SaveAs => "Save as – enter path",
            };
            egui::Window::new(title).collapsible(false).show(ctx, |ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut p.text).desired_width(460.0));
                r.request_focus();
                ui.horizontal(|ui| {
                    if ui.button("OK").clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                        done = Some(true);
                    }
                    if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        done = Some(false);
                    }
                });
            });
            if let Some(ok) = done {
                let p = self.prompt.take().unwrap();
                if ok {
                    self.handle_path(p.kind, PathBuf::from(p.text.trim()));
                } else {
                    self.run_after_save = false;
                }
            }
        }
        if let Some(i) = self.confirm_close {
            let name = self.docs.get(i).map(|d| d.name.clone()).unwrap_or_default();
            egui::Window::new("Unsaved changes")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(format!("Save changes to {name}?"));
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            self.confirm_close = None;
                            if self.docs[i].path.is_some() {
                                if self.save_doc(i) {
                                    self.remove_doc(i);
                                }
                            } else {
                                self.active = i;
                                self.ask_path(PromptKind::SaveAs);
                            }
                        }
                        if ui.button("Don't save").clicked() {
                            self.confirm_close = None;
                            self.remove_doc(i);
                        }
                        if ui.button("Cancel").clicked() {
                            self.confirm_close = None;
                        }
                    });
                });
        }

        // ---- run deferred actions
        for a in acts {
            match a {
                Act::New(l) => self.new_doc(l),
                Act::OpenFile => self.ask_path(PromptKind::OpenFile),
                Act::OpenFolder => self.ask_path(PromptKind::OpenFolder),
                Act::Save => {
                    let i = self.active;
                    if i < self.docs.len() && !self.plugins_active {
                        if self.docs[i].path.is_some() {
                            self.save_doc(i);
                        } else {
                            self.ask_path(PromptKind::SaveAs);
                        }
                    }
                }
                Act::SaveAs => {
                    if self.active < self.docs.len() {
                        self.ask_path(PromptKind::SaveAs)
                    }
                }
                Act::Close(i) => {
                    if i == usize::MAX && self.plugins_active {
                        self.plugins_open = false;
                        self.plugins_active = false;
                    } else {
                        let i = if i == usize::MAX { self.active } else { i };
                        if i < self.docs.len() {
                            if self.docs[i].dirty {
                                self.confirm_close = Some(i);
                            } else {
                                self.remove_doc(i);
                            }
                        }
                    }
                }
                Act::Run => self.run(),
                Act::Stop => {
                    if self.running {
                        self.stop();
                        self.push_out(2, "\n[Stopped]\n".into());
                    }
                }
                Act::Find => {
                    self.plugins_active = false;
                    self.find_open = true;
                    self.find_focus = true;
                }
                Act::Refresh => self.refresh_tree(),
                Act::Pip(a) => self.pip(a),
                Act::Theme(id) => self.set_theme(&id, ctx),
                Act::ToggleOutput => self.output_detached = !self.output_detached,
                Act::Plugins => {
                    self.plugins_open = true;
                    self.plugins_active = true;
                    if !self.registry_loaded {
                        self.registry_loaded = true;
                        plugins::spawn_index(self.registry_src.clone(), self.ptx.clone(), ctx.clone());
                    }
                }
                Act::ClosePlugins => {
                    self.plugins_open = false;
                    self.plugins_active = false;
                }
            }
        }
    }
}
