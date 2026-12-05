use eframe::egui::Color32;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub dark: bool,
    pub builtin: bool,
    pub bg: Color32,
    pub side: Color32,
    pub fg: Color32,
    pub gutter: Color32,
    pub selection: Color32,
    pub accent: Color32,
    pub error: Color32,
    /// fg, keyword, control, string, comment, number, func, type, builtin, deco
    pub syn: [Color32; 10],
}

const SYN_KEYS: [&str; 10] = [
    "fg", "keyword", "control", "string", "comment", "number", "func", "type", "builtin", "deco",
];

fn hex(s: &str) -> Option<Color32> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}

fn c(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn defaults(dark: bool) -> Theme {
    if dark {
        Theme {
            id: String::new(),
            name: String::new(),
            dark,
            builtin: false,
            bg: c(30, 30, 30),
            side: c(37, 37, 38),
            fg: c(212, 212, 212),
            gutter: c(133, 133, 133),
            selection: c(38, 79, 120),
            accent: c(0, 122, 204),
            error: c(244, 71, 71),
            syn: [
                c(212, 212, 212), c(86, 156, 214), c(197, 134, 192), c(206, 145, 120),
                c(106, 153, 85), c(181, 206, 168), c(220, 220, 170), c(78, 201, 176),
                c(156, 220, 254), c(220, 220, 170),
            ],
        }
    } else {
        Theme {
            id: String::new(),
            name: String::new(),
            dark,
            builtin: false,
            bg: c(255, 255, 255),
            side: c(243, 243, 243),
            fg: c(0, 0, 0),
            gutter: c(35, 120, 147),
            selection: c(173, 214, 255),
            accent: c(0, 122, 204),
            error: c(229, 20, 0),
            syn: [
                c(0, 0, 0), c(0, 0, 255), c(175, 0, 219), c(163, 21, 21),
                c(0, 128, 0), c(9, 134, 88), c(121, 94, 38), c(38, 127, 153),
                c(0, 112, 193), c(121, 94, 38),
            ],
        }
    }
}

/// Parse a `.theme` file (simple `key=value` lines).
pub fn parse(id: &str, text: &str) -> Option<Theme> {
    let mut map: HashMap<String, String> = HashMap::new();
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with("//") || l.starts_with(';') {
            continue;
        }
        if let Some((k, v)) = l.split_once('=') {
            map.insert(k.trim().to_lowercase(), v.trim().to_string());
        }
    }
    let name = map.get("name")?.clone();
    if name.is_empty() || name.len() > 60 {
        return None;
    }
    let dark = map.get("dark").map(|v| v != "false").unwrap_or(true);
    let mut t = defaults(dark);
    t.bg = hex(map.get("bg")?)?;
    t.id = id.to_string();
    t.name = name;
    let get = |k: &str, d: Color32| map.get(k).and_then(|v| hex(v)).unwrap_or(d);
    t.side = get("side", t.side);
    t.fg = get("fg", t.fg);
    t.gutter = get("gutter", t.gutter);
    t.selection = get("selection", t.selection);
    t.accent = get("accent", t.accent);
    t.error = get("error", t.error);
    for (i, k) in SYN_KEYS.iter().enumerate() {
        t.syn[i] = get(k, t.syn[i]);
    }
    t.syn[0] = get("fg", t.syn[0]);
    Some(t)
}

pub const BUILTIN: &[(&str, &str)] = &[
    ("dark-plus", "name=Dark+\ndark=true\nbg=#1e1e1e\nside=#252526\nfg=#d4d4d4\ngutter=#858585\nselection=#264f78\naccent=#007acc\nerror=#f44747\nkeyword=#569cd6\ncontrol=#c586c0\nstring=#ce9178\ncomment=#6a9955\nnumber=#b5cea8\nfunc=#dcdcaa\ntype=#4ec9b0\nbuiltin=#9cdcfe\ndeco=#dcdcaa\n"),
    ("light-plus", "name=Light+\ndark=false\nbg=#ffffff\nside=#f3f3f3\nfg=#000000\ngutter=#237893\nselection=#add6ff\naccent=#007acc\nerror=#e51400\nkeyword=#0000ff\ncontrol=#af00db\nstring=#a31515\ncomment=#008000\nnumber=#098658\nfunc=#795e26\ntype=#267f99\nbuiltin=#0070c1\ndeco=#795e26\n"),
    ("monokai", "name=Monokai\ndark=true\nbg=#272822\nside=#1e1f1c\nfg=#f8f8f2\ngutter=#90908a\nselection=#49483e\naccent=#a6e22e\nerror=#f92672\nkeyword=#f92672\ncontrol=#f92672\nstring=#e6db74\ncomment=#75715e\nnumber=#ae81ff\nfunc=#a6e22e\ntype=#66d9ef\nbuiltin=#66d9ef\ndeco=#a6e22e\n"),
    ("solarized-dark", "name=Solarized Dark\ndark=true\nbg=#002b36\nside=#073642\nfg=#839496\ngutter=#586e75\nselection=#0a4a5c\naccent=#268bd2\nerror=#dc322f\nkeyword=#859900\ncontrol=#cb4b16\nstring=#2aa198\ncomment=#586e75\nnumber=#d33682\nfunc=#268bd2\ntype=#b58900\nbuiltin=#6c71c4\ndeco=#cb4b16\n"),
];
