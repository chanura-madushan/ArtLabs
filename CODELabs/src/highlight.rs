//! Generic, table-driven tokenizer for syntax colours (see lang.rs).
use crate::lang::{Lang, Spec};
use eframe::egui::{text::LayoutJob, Color32, FontId, Stroke, TextFormat};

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

type Tok = (usize, usize, Kind);

fn push(out: &mut Vec<Tok>, s: usize, e: usize, k: Kind) {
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

pub fn tokens(text: &str, lang: Lang) -> Vec<Tok> {
    match lang {
        Lang::Plain => vec![(0, text.len(), Kind::Normal)],
        Lang::Html => tokenize_html(text),
        _ => tokenize(text, lang.spec(), 0),
    }
}

fn starts_with_at(ch: &[(usize, char)], i: usize, s: &str) -> bool {
    let mut k = i;
    for c in s.chars() {
        if k >= ch.len() || ch[k].1 != c {
            return false;
        }
        k += 1;
    }
    true
}

fn is_ident_start(c: char, sp: &Spec) -> bool {
    c.is_alphabetic() || c == '_' || sp.ident_start_extra.contains(c)
}

fn is_ident_char(c: char, sp: &Spec) -> bool {
    c.is_alphanumeric() || c == '_' || sp.ident_extra.contains(c)
}

/// index (in chars) just after the string literal that opens at `start`
fn scan_string(ch: &[(usize, char)], start: usize, sp: &Spec) -> usize {
    let n = ch.len();
    let q = ch[start].1;
    let triple = sp.triple.contains(q) && start + 2 < n && ch[start + 1].1 == q && ch[start + 2].1 == q;
    if triple {
        let mut j = start + 3;
        while j < n {
            if sp.backslash_escape && ch[j].1 == '\\' {
                j += 2;
                continue;
            }
            if ch[j].1 == q && j + 2 < n && ch[j + 1].1 == q && ch[j + 2].1 == q {
                return j + 3;
            }
            j += 1;
        }
        return n;
    }
    let multiline = sp.multiline.contains(q);
    let mut j = start + 1;
    while j < n {
        let c = ch[j].1;
        if sp.backslash_escape && c == '\\' {
            j += 2;
            continue;
        }
        if c == q {
            return j + 1;
        }
        if c == '\n' && !multiline {
            return j;
        }
        j += 1;
    }
    n
}

fn contains_word(list: &[&str], w: &str, ci: bool) -> bool {
    if ci {
        list.iter().any(|x| x.eq_ignore_ascii_case(w))
    } else {
        list.contains(&w)
    }
}

fn tokenize(text: &str, sp: &Spec, base: usize) -> Vec<Tok> {
    let ch: Vec<(usize, char)> = text.char_indices().collect();
    let n = ch.len();
    let end_of = |i: usize| -> usize { base + if i < n { ch[i].0 } else { text.len() } };
    let mut out: Vec<Tok> = Vec::new();
    let mut i = 0;
    let mut prev_word = String::new();
    let mut bol = true;

    while i < n {
        let c = ch[i].1;
        let next = if i + 1 < n { ch[i + 1].1 } else { '\0' };
        let was_bol = bol;
        if c == '\n' {
            bol = true;
        } else if !c.is_whitespace() {
            bol = false;
        }

        // line comments
        if let Some(_) = sp.line_comments.iter().find(|lc| starts_with_at(&ch, i, lc)) {
            let mut j = i;
            while j < n && ch[j].1 != '\n' {
                j += 1;
            }
            push(&mut out, end_of(i), end_of(j), Kind::Comment);
            i = j;
            continue;
        }
        // block comments
        if let Some((open, close)) = sp.block_comment {
            if starts_with_at(&ch, i, open) {
                let ol = open.chars().count();
                let cl = close.chars().count();
                let mut depth = 1;
                let mut j = i + ol;
                while j < n {
                    if sp.nested_block && starts_with_at(&ch, j, open) {
                        depth += 1;
                        j += ol;
                    } else if starts_with_at(&ch, j, close) {
                        depth -= 1;
                        j += cl;
                        if depth == 0 {
                            break;
                        }
                    } else {
                        j += 1;
                    }
                }
                let j = j.min(n);
                push(&mut out, end_of(i), end_of(j), Kind::Comment);
                i = j;
                continue;
            }
        }
        // preprocessor lines (#include, #define, #region ...)
        if sp.preproc && c == '#' && was_bol {
            let mut j = i;
            while j < n && ch[j].1 != '\n' {
                j += 1;
            }
            push(&mut out, end_of(i), end_of(j), Kind::Deco);
            i = j;
            continue;
        }
        // Rust attributes  #[...]  #![...]
        if sp.rust_attr && c == '#' && (next == '[' || (next == '!' && i + 2 < n && ch[i + 2].1 == '[')) {
            let mut j = i;
            while j < n && ch[j].1 != ']' && ch[j].1 != '\n' {
                j += 1;
            }
            let j = (j + 1).min(n);
            push(&mut out, end_of(i), end_of(j), Kind::Deco);
            i = j;
            continue;
        }
        // lifetimes ('a) vs char literals ('a')
        if sp.lifetimes && c == '\'' && (next.is_alphabetic() || next == '_') {
            let mut j = i + 1;
            while j < n && (ch[j].1.is_alphanumeric() || ch[j].1 == '_') {
                j += 1;
            }
            if !(j < n && ch[j].1 == '\'') {
                push(&mut out, end_of(i), end_of(j), Kind::Type);
                i = j;
                prev_word.clear();
                continue;
            }
        }
        // string sigils ($"..." @"...")
        if sp.sigils.contains(c) {
            let mut j = i;
            while j < n && sp.sigils.contains(ch[j].1) {
                j += 1;
            }
            if j < n && sp.quotes.contains(ch[j].1) {
                let k = scan_string(&ch, j, sp);
                push(&mut out, end_of(i), end_of(k), Kind::Str);
                i = k;
                prev_word.clear();
                continue;
            }
        }
        // strings
        if sp.quotes.contains(c) {
            let j = scan_string(&ch, i, sp);
            push(&mut out, end_of(i), end_of(j), Kind::Str);
            i = j;
            prev_word.clear();
            continue;
        }
        // numbers
        if c.is_ascii_digit() {
            let mut j = i;
            while j < n && (ch[j].1.is_ascii_alphanumeric() || ch[j].1 == '_' || (ch[j].1 == '.' && j + 1 < n && ch[j + 1].1.is_ascii_digit())) {
                j += 1;
            }
            push(&mut out, end_of(i), end_of(j), Kind::Number);
            i = j;
            prev_word.clear();
            continue;
        }
        // annotations / decorators
        if sp.annot && c == '@' && (next.is_alphabetic() || next == '_') {
            let mut j = i + 1;
            while j < n && (ch[j].1.is_alphanumeric() || ch[j].1 == '_' || ch[j].1 == '.') {
                j += 1;
            }
            push(&mut out, end_of(i), end_of(j), Kind::Deco);
            i = j;
            continue;
        }
        // identifiers / keywords
        if is_ident_start(c, sp) && !(c == '.' && !(next.is_alphabetic() || next == '_')) {
            let mut j = i + 1;
            while j < n && is_ident_char(ch[j].1, sp) {
                j += 1;
            }
            if sp.ident_suffix && j < n && (ch[j].1 == '?' || ch[j].1 == '!') && !(j + 1 < n && ch[j + 1].1 == '=') {
                j += 1;
            }
            let word = &text[(end_of(i) - base)..(end_of(j) - base)];
            // string prefixes: f"..", r'..', b".."
            if j < n && sp.quotes.contains(ch[j].1) && !sp.str_prefixes.is_empty()
                && sp.str_prefixes.iter().any(|p| p.eq_ignore_ascii_case(word))
            {
                let k = scan_string(&ch, j, sp);
                push(&mut out, end_of(i), end_of(k), Kind::Str);
                i = k;
                prev_word.clear();
                continue;
            }
            let mut p = j;
            while p < n && (ch[p].1 == ' ' || ch[p].1 == '\t') {
                p += 1;
            }
            let call = p < n && ch[p].1 == '(';
            let first = word.chars().next().unwrap_or('a');
            let first_upper = first.is_uppercase();
            let ci = sp.case_insensitive;
            let kind = if contains_word(sp.kw, word, ci) {
                Kind::Keyword
            } else if contains_word(sp.ctrl, word, ci) {
                Kind::Control
            } else if sp.var_sigil.contains(first) {
                Kind::Builtin
            } else if contains_word(sp.def_kw, &prev_word, false) {
                Kind::Func
            } else if contains_word(sp.type_kw, &prev_word, false) {
                Kind::Type
            } else if contains_word(sp.builtin, word, ci) {
                Kind::Builtin
            } else if call {
                if first_upper && sp.caps_types { Kind::Type } else { Kind::Func }
            } else if sp.caps_types && first_upper && word.len() > 1 && word.chars().any(|c| c.is_lowercase()) {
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

// ---------------------------------------------------------------- HTML

fn tokenize_html(text: &str) -> Vec<Tok> {
    let b = text.as_bytes();
    let n = b.len();
    let mut out: Vec<Tok> = vec![];
    let mut i = 0;
    while i < n {
        if text[i..].starts_with("<!--") {
            let e = text[i..].find("-->").map(|p| i + p + 3).unwrap_or(n);
            push(&mut out, i, e, Kind::Comment);
            i = e;
        } else if text[i..].starts_with("<!") || text[i..].starts_with("<?") {
            let e = text[i..].find('>').map(|p| i + p + 1).unwrap_or(n);
            push(&mut out, i, e, Kind::Control);
            i = e;
        } else if b[i] == b'<' && i + 1 < n && (b[i + 1] == b'/' || b[i + 1].is_ascii_alphabetic()) {
            let mut j = i + 1;
            if b[j] == b'/' {
                j += 1;
            }
            push(&mut out, i, j, Kind::Normal);
            let ns = j;
            while j < n && (b[j].is_ascii_alphanumeric() || b[j] == b'-' || b[j] == b':') {
                j += 1;
            }
            let name = text[ns..j].to_ascii_lowercase();
            let closing = b[i + 1] == b'/';
            push(&mut out, ns, j, Kind::Keyword);
            // attributes
            while j < n && b[j] != b'>' {
                let c = b[j];
                if c == b'"' || c == b'\'' {
                    let mut k = j + 1;
                    while k < n && b[k] != c {
                        k += 1;
                    }
                    let k = (k + 1).min(n);
                    push(&mut out, j, k, Kind::Str);
                    j = k;
                } else if c.is_ascii_whitespace() || c == b'=' || c == b'/' {
                    push(&mut out, j, j + 1, Kind::Normal);
                    j += 1;
                } else {
                    let mut k = j;
                    while k < n && !b[k].is_ascii_whitespace() && !matches!(b[k], b'=' | b'>' | b'/' | b'"' | b'\'') {
                        k += 1;
                    }
                    if k == j {
                        k = j + text[j..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
                    }
                    push(&mut out, j, k, Kind::Builtin);
                    j = k;
                }
            }
            let j_end = (j + 1).min(n);
            push(&mut out, j, j_end, Kind::Normal);
            i = j_end;
            if !closing && (name == "script" || name == "style") {
                let close = format!("</{name}");
                let lower = text[i..].to_ascii_lowercase();
                let e = lower.find(&close).map(|p| i + p).unwrap_or(n);
                if name == "script" {
                    for (s, en, k) in tokenize(&text[i..e], Lang::JavaScript.spec(), i) {
                        push(&mut out, s, en, k);
                    }
                } else {
                    push(&mut out, i, e, Kind::Normal);
                }
                i = e;
            }
        } else if b[i] == b'&' {
            let mut j = i + 1;
            while j < n && (b[j].is_ascii_alphanumeric() || b[j] == b'#') && j - i < 12 {
                j += 1;
            }
            if j < n && b[j] == b';' && j > i + 1 {
                push(&mut out, i, j + 1, Kind::Number);
                i = j + 1;
            } else {
                push(&mut out, i, i + 1, Kind::Normal);
                i += 1;
            }
        } else {
            let step = text[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
            push(&mut out, i, i + step, Kind::Normal);
            i += step;
        }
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
    let mut covered = 0usize;
    let mut toks = tokens(text, lang);
    // safety net: make sure every byte is covered, in order
    let mut fixed: Vec<Tok> = Vec::with_capacity(toks.len() + 2);
    for (s, e, k) in toks.drain(..) {
        if s > covered {
            fixed.push((covered, s, Kind::Normal));
        }
        if e > s && s >= covered {
            fixed.push((s, e, k));
            covered = e;
        }
    }
    if covered < text.len() {
        fixed.push((covered, text.len(), Kind::Normal));
    }
    for (s, e, k) in fixed {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str, lang: Lang) -> Vec<(String, Kind)> {
        tokens(src, lang)
            .into_iter()
            .filter(|t| t.2 != Kind::Normal)
            .map(|(s, e, k)| (src[s..e].to_string(), k))
            .collect()
    }

    fn has(v: &[(String, Kind)], w: &str, k: Kind) -> bool {
        v.iter().any(|(s, kk)| s == w && *kk == k)
    }

    #[test]
    fn covers_everything_and_is_contiguous() {
        let samples = [
            (Lang::Python, "def f(a):\n    return f\"x{a}\"  # c\n"),
            (Lang::Rust, "fn main<'a>(x: &'a str) { let c = 'x'; /* /* n */ */ println!(\"{}\", x); }\n#[derive(Debug)]\nstruct S;"),
            (Lang::Html, "<!DOCTYPE html><a href=\"x\" id=y>t &amp; u</a><script>let a = 1;</script><!-- c -->"),
            (Lang::Sql, "SELECT name FROM users WHERE id = 'it''s'; -- c\n"),
            (Lang::Php, "<?php $x = 5; echo \"a$x\"; // c\n"),
            (Lang::Ruby, "def hi?(x)\n  @a = x # c\n  puts \"#{x}\"\nend\n"),
            (Lang::C, "#include <stdio.h>\nint main(void){ char c='a'; return 0; }\n"),
        ];
        for (lang, src) in samples {
            let toks = tokens(src, lang);
            let mut pos = 0;
            for (s, e, _) in &toks {
                assert!(*s >= pos, "{lang:?}: overlap/disorder at {s}");
                pos = *e;
                assert!(src.is_char_boundary(*s) && src.is_char_boundary(*e));
            }
        }
    }

    #[test]
    fn python_basics() {
        let k = kinds("def greet(name):\n    print(f\"hi {name}\")  # c\nclass A: pass\n", Lang::Python);
        assert!(has(&k, "def", Kind::Keyword));
        assert!(has(&k, "greet", Kind::Func));
        assert!(has(&k, "print", Kind::Builtin));
        assert!(has(&k, "f\"hi {name}\"", Kind::Str));
        assert!(has(&k, "# c", Kind::Comment));
        assert!(has(&k, "A", Kind::Type));
    }

    #[test]
    fn java_basics() {
        let k = kinds("public class Main {\n  @Override void f() { int x = 5; }\n}", Lang::Java);
        assert!(has(&k, "public", Kind::Keyword));
        assert!(has(&k, "Main", Kind::Type));
        assert!(has(&k, "@Override", Kind::Deco));
        assert!(has(&k, "5", Kind::Number));
    }

    #[test]
    fn rust_lifetimes_and_chars() {
        let k = kinds("fn f<'a>(x: &'a str) -> char { 'z' }", Lang::Rust);
        assert!(has(&k, "'a", Kind::Type));
        assert!(has(&k, "'z'", Kind::Str));
        assert!(has(&k, "fn", Kind::Keyword));
    }

    #[test]
    fn sql_case_insensitive() {
        let k = kinds("select Name from users where id = 1 -- hi", Lang::Sql);
        assert!(has(&k, "select", Kind::Control));
        assert!(has(&k, "from", Kind::Control));
        assert!(has(&k, "-- hi", Kind::Comment));
    }

    #[test]
    fn c_preprocessor_and_php_vars() {
        let k = kinds("#include <stdio.h>\nint main(){return 0;}", Lang::C);
        assert!(has(&k, "#include <stdio.h>", Kind::Deco));
        let k = kinds("<?php $name = 'x'; echo $name;", Lang::Php);
        assert!(has(&k, "$name", Kind::Builtin));
        assert!(has(&k, "echo", Kind::Keyword));
    }

    #[test]
    fn html_tags_attrs_and_script() {
        let k = kinds("<a href=\"x\">hi</a><script>const a = 1;</script>", Lang::Html);
        assert!(has(&k, "a", Kind::Keyword));
        assert!(has(&k, "href", Kind::Builtin));
        assert!(has(&k, "\"x\"", Kind::Str));
        assert!(has(&k, "const", Kind::Keyword));
        assert!(has(&k, "1", Kind::Number));
    }

    #[test]
    fn ruby_predicates_and_ivars() {
        let k = kinds("def empty?\n  @items.nil?\nend", Lang::Ruby);
        assert!(has(&k, "empty?", Kind::Func));
        assert!(has(&k, "@items", Kind::Builtin));
    }

    #[test]
    fn unicode_safe() {
        for lang in crate::lang::ALL {
            let src = "x = \"héllo wörld ✓\" // ünï\n日本語 = 1\n";
            let toks = tokens(src, lang);
            for (s, e, _) in toks {
                assert!(src.is_char_boundary(s) && src.is_char_boundary(e));
            }
        }
    }
}
