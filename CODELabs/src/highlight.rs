use eframe::egui::{text::LayoutJob, Color32, FontId, Stroke, TextFormat};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang {
    Python,
    Java,
    Plain,
}

impl Lang {
    pub fn from_path(p: &Path) -> Lang {
        match p
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref()
        {
            Some("py") | Some("pyw") => Lang::Python,
            Some("java") => Lang::Java,
            _ => Lang::Plain,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Normal,
    Keyword,
    Control,
    Str,
    Comment,
    Number,
    Func,
    Type,
    Builtin,
    Deco,
}

const PY_KW: &[&str] = &[
    "False", "None", "True", "and", "as", "class", "def", "del", "global", "in", "is", "lambda",
    "nonlocal", "not", "or", "with", "async", "await",
];
const PY_CTRL: &[&str] = &[
    "assert", "break", "continue", "elif", "else", "except", "finally", "for", "from", "if",
    "import", "pass", "raise", "return", "try", "while", "yield",
];
const PY_BUILTIN: &[&str] = &[
    "print", "len", "range", "int", "str", "float", "list", "dict", "set", "tuple", "bool", "open",
    "input", "type", "isinstance", "enumerate", "zip", "map", "filter", "sum", "min", "max", "abs",
    "sorted", "reversed", "any", "all", "super", "object", "self", "cls", "Exception", "ValueError",
    "TypeError", "KeyError", "IndexError", "round", "repr", "format", "iter", "next", "getattr",
    "setattr", "hasattr", "bytes", "id", "hash", "vars", "dir", "callable",
];
const JAVA_KW: &[&str] = &[
    "abstract", "boolean", "byte", "char", "class", "double", "enum", "extends", "final", "float",
    "implements", "import", "instanceof", "int", "interface", "long", "native", "new", "package",
    "private", "protected", "public", "short", "static", "strictfp", "super", "synchronized",
    "this", "throws", "transient", "var", "void", "volatile", "true", "false", "null", "record",
    "sealed", "permits", "non-sealed",
];
const JAVA_CTRL: &[&str] = &[
    "assert", "break", "case", "catch", "continue", "default", "do", "else", "finally", "for",
    "if", "return", "switch", "throw", "try", "while", "yield",
];

fn push(out: &mut Vec<(usize, usize, Kind)>, s: usize, e: usize, k: Kind) {
    if s >= e {
        return;
    }
    if let Some(l) = out.last_mut() {
        if l.2 == k && l.1 == s && k == Kind::Normal {
            l.1 = e;
            return;
        }
    }
    out.push((s, e, k));
}

/// returns index (in chars) just after the string literal that opens at `start`
fn scan_string(ch: &[(usize, char)], start: usize, py: bool) -> usize {
    let n = ch.len();
    let q = ch[start].1;
    let triple = py && start + 2 < n && ch[start + 1].1 == q && ch[start + 2].1 == q;
    if triple {
        let mut j = start + 3;
        while j < n {
            if ch[j].1 == '\\' {
                j += 2;
                continue;
            }
            if ch[j].1 == q && j + 2 < n && ch[j + 1].1 == q && ch[j + 2].1 == q {
                return j + 3;
            }
            // closing triple quote exactly at end of text
            if ch[j].1 == q && j + 2 == n - 1 + 0 && false {
                return n;
            }
            j += 1;
        }
        return n;
    }
    let mut j = start + 1;
    while j < n {
        let c = ch[j].1;
        if c == '\\' {
            j += 2;
            continue;
        }
        if c == q {
            return j + 1;
        }
        if c == '\n' {
            return j;
        }
        j += 1;
    }
    n
}

fn is_str_prefix(w: &str) -> bool {
    matches!(
        w.to_ascii_lowercase().as_str(),
        "r" | "b" | "f" | "u" | "rb" | "br" | "fr" | "rf"
    )
}

pub fn tokens(text: &str, lang: Lang) -> Vec<(usize, usize, Kind)> {
    tokenize(text, lang)
}

fn tokenize(text: &str, lang: Lang) -> Vec<(usize, usize, Kind)> {
    let ch: Vec<(usize, char)> = text.char_indices().collect();
    let n = ch.len();
    let end_of = |i: usize| -> usize {
        if i < n {
            ch[i].0
        } else {
            text.len()
        }
    };
    let py = lang == Lang::Python;
    let mut out = Vec::new();
    let mut i = 0;
    let mut prev_word = String::new();

    while i < n {
        let c = ch[i].1;
        let next = if i + 1 < n { ch[i + 1].1 } else { '\0' };

        // comments
        if (py && c == '#') || (!py && c == '/' && next == '/') {
            let mut j = i;
            while j < n && ch[j].1 != '\n' {
                j += 1;
            }
            push(&mut out, end_of(i), end_of(j), Kind::Comment);
            i = j;
            continue;
        }
        if !py && c == '/' && next == '*' {
            let mut j = i + 2;
            while j < n && !(ch[j].1 == '*' && j + 1 < n && ch[j + 1].1 == '/') {
                j += 1;
            }
            j = (j + 2).min(n);
            push(&mut out, end_of(i), end_of(j), Kind::Comment);
            i = j;
            continue;
        }
        // strings
        if c == '"' || c == '\'' {
            let j = scan_string(&ch, i, py);
            push(&mut out, end_of(i), end_of(j), Kind::Str);
            i = j;
            prev_word.clear();
            continue;
        }
        // numbers
        if c.is_ascii_digit() {
            let mut j = i;
            while j < n && (ch[j].1.is_ascii_alphanumeric() || ch[j].1 == '.' || ch[j].1 == '_') {
                j += 1;
            }
            push(&mut out, end_of(i), end_of(j), Kind::Number);
            i = j;
            prev_word.clear();
            continue;
        }
        // decorators / annotations
        if c == '@' && (next.is_alphabetic() || next == '_') {
            let mut j = i + 1;
            while j < n && (ch[j].1.is_alphanumeric() || ch[j].1 == '_' || ch[j].1 == '.') {
                j += 1;
            }
            push(&mut out, end_of(i), end_of(j), Kind::Deco);
            i = j;
            continue;
        }
        // identifiers / keywords
        if c.is_alphabetic() || c == '_' {
            let mut j = i;
            while j < n && (ch[j].1.is_alphanumeric() || ch[j].1 == '_') {
                j += 1;
            }
            let word = &text[end_of(i)..end_of(j)];
            // string prefixes: f"..." r'...'
            if py && j < n && (ch[j].1 == '"' || ch[j].1 == '\'') && is_str_prefix(word) {
                let k = scan_string(&ch, j, true);
                push(&mut out, end_of(i), end_of(k), Kind::Str);
                i = k;
                prev_word.clear();
                continue;
            }
            // next non-space char
            let mut p = j;
            while p < n && (ch[p].1 == ' ' || ch[p].1 == '\t') {
                p += 1;
            }
            let call = p < n && ch[p].1 == '(';
            let first_upper = word.chars().next().map(|c| c.is_uppercase()).unwrap_or(false);

            let kind = if py {
                if PY_KW.contains(&word) {
                    Kind::Keyword
                } else if PY_CTRL.contains(&word) {
                    Kind::Control
                } else if prev_word == "def" {
                    Kind::Func
                } else if prev_word == "class" {
                    Kind::Type
                } else if PY_BUILTIN.contains(&word) {
                    Kind::Builtin
                } else if call {
                    if first_upper { Kind::Type } else { Kind::Func }
                } else if first_upper && word.len() > 1 && word.chars().any(|c| c.is_lowercase()) {
                    Kind::Type
                } else {
                    Kind::Normal
                }
            } else if JAVA_KW.contains(&word) {
                Kind::Keyword
            } else if JAVA_CTRL.contains(&word) {
                Kind::Control
            } else if matches!(prev_word.as_str(), "class" | "interface" | "enum" | "record") {
                Kind::Type
            } else if call && !first_upper {
                Kind::Func
            } else if first_upper && word.chars().any(|c| c.is_lowercase()) {
                Kind::Type
            } else {
                Kind::Normal
            };
            push(&mut out, end_of(i), end_of(j), kind);
            prev_word = word.to_string();
            i = j;
            continue;
        }
        // anything else
        if !c.is_whitespace() {
            prev_word.clear();
        }
        push(&mut out, end_of(i), end_of(i + 1), Kind::Normal);
        i += 1;
    }
    out
}

pub fn highlight(
    text: &str,
    lang: Lang,
    font: FontId,
    pal: &[Color32; 10],
    errs: &[(usize, usize)],
    err_col: Color32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    if lang == Lang::Plain || text.is_empty() {
        job.append(text, 0.0, TextFormat::simple(font, pal[0]));
        return job;
    }
    let mut ei = 0;
    for (s, e, k) in tokenize(text, lang) {
        let col = pal[k as usize];
        let mut pos = s;
        while pos < e {
            while ei < errs.len() && errs[ei].1 <= pos {
                ei += 1;
            }
            let (seg_end, in_err) = if ei < errs.len() && errs[ei].0 <= pos {
                (e.min(errs[ei].1), true)
            } else if ei < errs.len() && errs[ei].0 < e {
                (errs[ei].0, false)
            } else {
                (e, false)
            };
            let mut f = TextFormat::simple(font.clone(), col);
            if in_err {
                f.underline = Stroke::new(1.5, err_col);
            }
            job.append(&text[pos..seg_end], 0.0, f);
            pos = seg_end;
        }
    }
    job
}
