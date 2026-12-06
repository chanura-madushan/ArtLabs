//! Error detection for every supported language.
//! Python: real compiler, Java: javac, JS/PHP/Go/Rust/C/C++/Ruby/R/Swift/TS: each language's own
//! syntax checker, SQL: SQLite, HTML: tag matcher. Without the tool: built-in bracket/string check.
use crate::config;
use crate::highlight::{self, Kind};
use crate::lang::{Check, Lang, Parse};
use std::{
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Diag {
    pub line: usize,    // 1-based
    pub col: usize,     // 1-based, 0 = unknown (whole line)
    pub end_col: usize, // 0 = unknown
    pub msg: String,
    pub runtime: bool,
}

fn mk(line: usize, col: usize, msg: impl Into<String>, runtime: bool) -> Diag {
    Diag { line, col, end_col: 0, msg: msg.into(), runtime }
}

/// Run a command with optional stdin, return (stdout, stderr, timed_out).
fn run_timeout(mut cmd: Command, input: Option<&str>, secs: u64) -> std::io::Result<(String, String, bool)> {
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    config::no_window(&mut cmd);
    let mut child = cmd.spawn()?;
    if let Some(mut si) = child.stdin.take() {
        if let Some(i) = input {
            let data = i.as_bytes().to_vec();
            thread::spawn(move || {
                let _ = si.write_all(&data);
            });
        }
    }
    let mut so = child.stdout.take().unwrap();
    let mut se = child.stderr.take().unwrap();
    let t1 = thread::spawn(move || {
        let mut b = Vec::new();
        let _ = so.read_to_end(&mut b);
        String::from_utf8_lossy(&b).to_string()
    });
    let t2 = thread::spawn(move || {
        let mut b = Vec::new();
        let _ = se.read_to_end(&mut b);
        String::from_utf8_lossy(&b).to_string()
    });
    let start = Instant::now();
    let mut timed = false;
    loop {
        match child.try_wait()? {
            Some(_) => break,
            None => {
                if start.elapsed() > Duration::from_secs(secs) {
                    let _ = child.kill();
                    let _ = child.wait();
                    timed = true;
                    break;
                }
                thread::sleep(Duration::from_millis(12));
            }
        }
    }
    Ok((t1.join().unwrap_or_default(), t2.join().unwrap_or_default(), timed))
}

// ---------------------------------------------------------------- scripts

const PY_CHECK: &str = r#"import sys
src = sys.stdin.buffer.read().decode('utf-8', 'replace')
try:
    compile(src, '<buffer>', 'exec')
except SyntaxError as e:
    l = max(e.lineno or 1, 1)
    c = max(e.offset or 0, 0)
    el = getattr(e, 'end_lineno', None)
    ec = max(getattr(e, 'end_offset', None) or 0, 0)
    if el is not None and el != l:
        ec = 0
    print('%d\t%d\t%d\t%s' % (l, c, ec, str(e.msg or 'syntax error').replace('\n', ' ')))
except Exception:
    pass
"#;

const TS_CHECK: &str = r#"const m = require('module');
const src = require('fs').readFileSync(0, 'utf8');
if (typeof m.stripTypeScriptTypes !== 'function') { console.log('NOCHECK'); process.exit(0); }
try { m.stripTypeScriptTypes(src); }
catch (e) {
  const mm = String(e.stack || '').match(/^[^\n]*:(\d+)\n/);
  console.log((mm ? mm[1] : 1) + '\t0\t0\t' + String(e.message).replace(/\n/g, ' '));
}
"#;

/// Runs/ checks SQL on a temporary in-memory SQLite database (Python's built-in sqlite3).
pub const SQL_PY: &str = r#"import sqlite3, sys, re
mode = sys.argv[1]
if mode == 'run':
    name = sys.argv[2]
    src = open(name, encoding='utf-8', errors='replace').read()
else:
    name = 'query.sql'
    src = sys.stdin.buffer.read().decode('utf-8', 'replace')
con = sqlite3.connect(':memory:')

def table(cols, rows):
    rows = [[('NULL' if v is None else str(v)) for v in r] for r in rows]
    w = [len(c) for c in cols]
    for r in rows:
        for i, v in enumerate(r):
            w[i] = max(w[i], len(v))
    line = '+' + '+'.join('-' * (x + 2) for x in w) + '+'
    out = [line, '| ' + ' | '.join(c.ljust(w[i]) for i, c in enumerate(cols)) + ' |', line]
    for r in rows:
        out.append('| ' + ' | '.join(v.ljust(w[i]) for i, v in enumerate(r)) + ' |')
    out.append(line)
    print('\n'.join(out))
    print('(%d row%s)' % (len(rows), '' if len(rows) == 1 else 's'))

def locate(stmt, start, err):
    m = re.search(r'near "([^"]+)"', str(err))
    if m:
        p = stmt.lower().find(m.group(1).lower())
        if p >= 0:
            before = stmt[:p]
            return start + before.count('\n'), len(before.split('\n')[-1]) + 1
    for k, l in enumerate(stmt.split('\n')):
        if l.strip() and not l.strip().startswith('--'):
            return start + k, 0
    return start, 0

def run_stmt(stmt, start):
    try:
        cur = con.execute(stmt)
        if mode == 'run':
            if cur.description:
                table([d[0] for d in cur.description], cur.fetchall())
            elif cur.rowcount >= 0:
                print('OK (%d row%s affected)' % (cur.rowcount, '' if cur.rowcount == 1 else 's'))
            else:
                print('OK')
    except Exception as e:
        ln, col = locate(stmt, start, e)
        if mode == 'run':
            print('%s:%d: error: %s' % (name, ln, e), file=sys.stderr)
            sys.exit(1)
        print('%d\t%d\t0\t%s' % (ln, col, str(e).replace('\n', ' ')))
        sys.exit(0)

buf = ''
start = 1
lineno = 0
for line in src.splitlines(True):
    lineno += 1
    if not buf.strip():
        buf = ''
        start = lineno
    buf += line
    if sqlite3.complete_statement(buf):
        run_stmt(buf, start)
        buf = ''
if buf.strip():
    run_stmt(buf, start)
"#;

fn parse_tab(out: &str) -> Vec<Diag> {
    let mut v = vec![];
    for l in out.lines() {
        let p: Vec<&str> = l.splitn(4, '\t').collect();
        if p.len() == 4 {
            if let (Ok(line), Ok(col), Ok(end)) = (p[0].parse::<i64>(), p[1].parse::<i64>(), p[2].parse::<i64>()) {
                v.push(Diag { line: line.max(1) as usize, col: col.max(0) as usize, end_col: end.max(0) as usize, msg: p[3].to_string(), runtime: false });
            }
        }
    }
    v
}

// ---------------------------------------------------------------- Python / TS / SQL

pub fn check_python(python: &str, text: &str) -> Result<Vec<Diag>, String> {
    let args: Vec<String> = ["-I", "-X", "utf8", "-c", PY_CHECK].iter().map(|s| s.to_string()).collect();
    let (out, _err, timed) =
        run_timeout(config::command(python, &args), Some(text), 10).map_err(|e| format!("{python}: {e}"))?;
    if timed {
        return Err("Python check timed out".into());
    }
    Ok(parse_tab(&out))
}

pub fn check_ts(text: &str) -> Result<Vec<Diag>, String> {
    let args: Vec<String> = ["-e", TS_CHECK].iter().map(|s| s.to_string()).collect();
    let (out, _e, timed) = run_timeout(config::command("node", &args), Some(text), 10)
        .map_err(|_| "Node.js not found - basic checks only".to_string())?;
    if timed {
        return Err("TypeScript check timed out".into());
    }
    if out.contains("NOCHECK") {
        return Err("Node is too old for the TypeScript check (need 22.13+) - basic checks only".into());
    }
    Ok(parse_tab(&out))
}

pub fn check_sql(python: &str, text: &str) -> Result<Vec<Diag>, String> {
    let args: Vec<String> = ["-I", "-X", "utf8", "-c", SQL_PY, "check"].iter().map(|s| s.to_string()).collect();
    let (out, _e, timed) =
        run_timeout(config::command(python, &args), Some(text), 10).map_err(|e| format!("{python}: {e}"))?;
    if timed {
        return Err("SQL check timed out".into());
    }
    Ok(parse_tab(&out))
}

// ---------------------------------------------------------------- javac (kept: richer than the generic path)

pub fn parse_javac(stderr: &str, name: &str) -> Vec<Diag> {
    let lines: Vec<&str> = stderr.lines().collect();
    let prefix = format!("{name}:");
    let mut out = vec![];
    for (i, l) in lines.iter().enumerate() {
        if let Some(rest) = l.strip_prefix(&prefix) {
            if let Some((num, msg)) = rest.split_once(':') {
                if let Ok(n) = num.trim().parse::<usize>() {
                    if let Some(m) = msg.trim().strip_prefix("error:") {
                        let mut col = 0;
                        if i + 2 < lines.len() && lines[i + 2].trim_start().starts_with('^') {
                            col = lines[i + 2].find('^').unwrap_or(0) + 1;
                        }
                        out.push(mk(n, col, m.trim(), false));
                    }
                }
            }
        }
    }
    out
}

pub fn check_java(javac: &str, fname: &str, real_dir: &Path, text: &str, uid: u64) -> Result<Vec<Diag>, String> {
    let tmp = std::env::temp_dir().join(format!("codelabs_chk_{}_{}", std::process::id(), uid));
    let outdir = tmp.join("out");
    std::fs::create_dir_all(&outdir).map_err(|e| e.to_string())?;
    std::fs::write(tmp.join(fname), text).map_err(|e| e.to_string())?;
    let sp = if real_dir.as_os_str().is_empty() { tmp.clone() } else { real_dir.to_path_buf() };
    let args: Vec<String> = vec![
        "-proc:none".into(), "-Xmaxerrs".into(), "30".into(), "-Xlint:none".into(),
        "-encoding".into(), "UTF-8".into(), "-sourcepath".into(), sp.to_string_lossy().to_string(),
        "-d".into(), outdir.to_string_lossy().to_string(), fname.to_string(),
    ];
    let mut cmd = config::command(javac, &args);
    cmd.current_dir(&tmp);
    let res = run_timeout(cmd, None, 15);
    let _ = std::fs::remove_dir_all(&tmp);
    let (_o, err, timed) = res.map_err(|e| format!("{javac}: {e}"))?;
    if timed {
        return Err("javac timed out".into());
    }
    Ok(parse_javac(&err, fname))
}

// ---------------------------------------------------------------- generic tool output parsers

/// Find `fname:LINE[:COL]` in a line. Returns (line, col, text after the numbers).
fn find_loc<'a>(line: &'a str, fname: &str) -> Option<(usize, usize, &'a str)> {
    for (idx, _) in line.match_indices(fname) {
        if idx > 0 {
            let pc = line[..idx].chars().next_back().unwrap();
            if pc.is_alphanumeric() || pc == '_' {
                continue;
            }
        }
        let after = &line[idx + fname.len()..];
        let Some(after) = after.strip_prefix(':') else { continue };
        let after = after.strip_prefix("line ").unwrap_or(after);
        let d1: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        if d1.is_empty() {
            continue;
        }
        let Ok(l) = d1.parse::<usize>() else { continue };
        let mut rest = &after[d1.len()..];
        let mut col = 0;
        if let Some(r) = rest.strip_prefix(':') {
            let d2: String = r.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !d2.is_empty() {
                col = d2.parse().unwrap_or(0);
                rest = &r[d2.len()..];
            }
        }
        return Some((l, col, rest));
    }
    None
}

/// `file:line:col: error: msg` (gcc, clang, swiftc, kotlinc, dart, javac ...) and rustc's
/// `error[E..]: msg` + ` --> file:line:col`. With `plain`, `file:line:col: msg` lines count too.
pub fn parse_compiler(out: &str, fname: &str, plain: bool) -> Vec<Diag> {
    let mut v: Vec<Diag> = vec![];
    let mut pending: Option<String> = None;
    for line in out.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("error") {
            let r = if rest.starts_with('[') { rest.find(']').map(|p| &rest[p + 1..]).unwrap_or("") } else { rest };
            if let Some(m) = r.strip_prefix(':') {
                pending = Some(m.trim().to_string());
                continue;
            }
        }
        if let Some(rest) = t.strip_prefix("--> ") {
            if let Some((l, c, _)) = find_loc(rest, fname) {
                v.push(mk(l, c, pending.take().unwrap_or_else(|| "error".into()), false));
            }
            continue;
        }
        if let Some((l, c, rest)) = find_loc(t, fname) {
            let r = rest.trim_start_matches(':').trim();
            let msg = if let Some(m) = r.strip_prefix("fatal error:").or_else(|| r.strip_prefix("error:")) {
                Some(m.trim())
            } else if plain && rest.starts_with(':') && !r.is_empty() && !r.starts_with("warning") && !r.starts_with("note") {
                Some(r)
            } else {
                None
            };
            if let Some(m) = msg {
                v.push(mk(l, c, m, false));
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    v.retain(|d| seen.insert((d.line, d.msg.clone())));
    v.truncate(30);
    v
}

fn parse_node(out: &str, fname: &str) -> Vec<Diag> {
    let lines: Vec<&str> = out.lines().collect();
    let key = format!("{fname}:");
    for (i, l) in lines.iter().enumerate() {
        if let Some(pos) = l.rfind(&key) {
            let tail = &l[pos + key.len()..];
            if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) {
                let n: usize = tail.parse().unwrap_or(1);
                let col = lines.get(i + 2).and_then(|c| c.find('^')).map(|p| p + 1).unwrap_or(0);
                let msg = lines
                    .iter()
                    .find(|l| l.trim_start().starts_with("SyntaxError"))
                    .and_then(|l| l.split_once(": ").map(|x| x.1.to_string()))
                    .unwrap_or_else(|| "syntax error".into());
                return vec![mk(n, col, msg, false)];
            }
        }
    }
    vec![]
}

fn parse_php(out: &str) -> Vec<Diag> {
    let mut v: Vec<Diag> = vec![];
    for l in out.lines() {
        if let Some(p) = l.rfind(" on line ") {
            let num: String = l[p + 9..].chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(n) = num.parse::<usize>() {
                let mut msg = l.to_string();
                if let Some(e) = l.find("error:") {
                    msg = l[e + 6..p].trim().to_string();
                    if let Some(ip) = msg.rfind(" in ") {
                        msg.truncate(ip);
                    }
                }
                if !v.iter().any(|d| d.line == n && d.msg == msg) {
                    v.push(mk(n, 0, msg, false));
                }
            }
        }
    }
    v
}

fn check_tool(cmd_t: &str, parse: Parse, fname: &str, text: &str, uid: u64) -> Result<Vec<Diag>, String> {
    let tmp = std::env::temp_dir().join(format!("codelabs_chk_{}_{}", std::process::id(), uid));
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    std::fs::write(tmp.join(fname), text).map_err(|e| e.to_string())?;
    let args: Vec<String> = config::split_args(cmd_t).into_iter().map(|a| a.replace("{file}", fname)).collect();
    let prog = args[0].clone();
    let mut cmd = config::command(&prog, &args[1..]);
    cmd.current_dir(&tmp);
    let res = run_timeout(cmd, None, 20);
    let _ = std::fs::remove_dir_all(&tmp);
    let (o, e, timed) = res.map_err(|_| format!("`{prog}` not found"))?;
    if timed {
        return Err(format!("`{prog}` timed out"));
    }
    let both = format!("{e}\n{o}");
    Ok(match parse {
        Parse::Compiler => parse_compiler(&both, fname, false),
        Parse::Plain => parse_compiler(&both, fname, true),
        Parse::Node => parse_node(&both, fname),
        Parse::Php => parse_php(&both),
    })
}

// ---------------------------------------------------------------- HTML

pub fn html_check(text: &str) -> Vec<Diag> {
    const VOID: &[&str] = &["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"];
    const OPT: &[&str] = &["p", "li", "dt", "dd", "tr", "td", "th", "thead", "tbody", "tfoot", "option", "optgroup", "colgroup", "html", "head", "body"];
    let b = text.as_bytes();
    let len = b.len();
    let pos = |byte: usize| -> (usize, usize) {
        let pre = &text[..byte];
        (pre.matches('\n').count() + 1, pre.rsplit('\n').next().map(|s| s.chars().count()).unwrap_or(0) + 1)
    };
    let mut stack: Vec<(String, usize)> = vec![];
    let mut out: Vec<Diag> = vec![];
    let mut i = 0;
    while i < len && out.len() < 20 {
        if b[i] != b'<' {
            i += 1;
            continue;
        }
        if text[i..].starts_with("<!--") {
            i = text[i..].find("-->").map(|p| i + p + 3).unwrap_or(len);
            continue;
        }
        if text[i..].starts_with("<!") || text[i..].starts_with("<?") {
            i = text[i..].find('>').map(|p| i + p + 1).unwrap_or(len);
            continue;
        }
        let closing = i + 1 < len && b[i + 1] == b'/';
        let ns = if closing { i + 2 } else { i + 1 };
        if ns >= len || !b[ns].is_ascii_alphabetic() {
            i += 1;
            continue;
        }
        let mut j = ns;
        while j < len && (b[j].is_ascii_alphanumeric() || b[j] == b'-' || b[j] == b':') {
            j += 1;
        }
        let name = text[ns..j].to_ascii_lowercase();
        let tag_start = ns; // report on the tag name, not the '<'
        let mut k = j;
        let mut q = 0u8;
        while k < len {
            let c = b[k];
            if q != 0 {
                if c == q {
                    q = 0;
                }
            } else if c == b'"' || c == b'\'' {
                q = c;
            } else if c == b'>' {
                break;
            }
            k += 1;
        }
        if k >= len {
            let (l, c) = pos(tag_start);
            out.push(mk(l, c, format!("tag <{name} is not closed with '>'"), false));
            break;
        }
        let self_closing = k > 0 && b[k - 1] == b'/';
        i = k + 1;
        if closing {
            if let Some(idx) = stack.iter().rposition(|(n, _)| *n == name) {
                let popped: Vec<(String, usize)> = stack.drain(idx + 1..).collect();
                for (n, p) in popped {
                    if !OPT.contains(&n.as_str()) {
                        let (l, c) = pos(p);
                        out.push(mk(l, c, format!("<{n}> is never closed"), false));
                    }
                }
                stack.pop();
            } else if !VOID.contains(&name.as_str()) {
                let (l, c) = pos(tag_start);
                out.push(mk(l, c, format!("unexpected closing tag </{name}>"), false));
            }
        } else if !self_closing && !VOID.contains(&name.as_str()) {
            stack.push((name.clone(), tag_start));
            if matches!(name.as_str(), "script" | "style" | "textarea") {
                let close = format!("</{name}");
                i = text[i..].to_ascii_lowercase().find(&close).map(|p| i + p).unwrap_or(len);
            }
        }
    }
    for (n, p) in stack {
        if !OPT.contains(&n.as_str()) && out.len() < 20 {
            let (l, c) = pos(p);
            out.push(mk(l, c, format!("<{n}> is never closed"), false));
        }
    }
    out
}

// ---------------------------------------------------------------- built-in fallback

/// Cheap, dependency-free check: unbalanced brackets, unterminated strings/comments.
pub fn bracket_check(text: &str, lang: Lang) -> Vec<Diag> {
    if matches!(lang, Lang::Plain | Lang::Html) {
        return vec![];
    }
    let sp = lang.spec();
    let toks = highlight::tokens(text, lang);
    let pos = |b: usize| -> (usize, usize) {
        let pre = &text[..b];
        (pre.matches('\n').count() + 1, pre.rsplit('\n').next().map(|s| s.chars().count()).unwrap_or(0) + 1)
    };
    let mut stack: Vec<(char, usize)> = vec![];
    let mut out: Vec<Diag> = vec![];
    for (s, e, k) in toks {
        let t = &text[s..e];
        match k {
            Kind::Str => {
                if let Some(qp) = t.find(|c| sp.quotes.contains(c)) {
                    let body = &t[qp..];
                    let q = body.chars().next().unwrap();
                    let triple = sp.triple.contains(q) && body.starts_with(&format!("{q}{q}{q}"));
                    let ok = if triple {
                        body.len() >= 6 && body.ends_with(&format!("{q}{q}{q}"))
                    } else {
                        body.len() >= 2 && body.ends_with(q)
                    };
                    if !ok {
                        let (l, c) = pos(s);
                        out.push(mk(l, c, "unterminated string literal", false));
                    }
                }
            }
            Kind::Comment => {
                if let Some((open, close)) = sp.block_comment {
                    if t.starts_with(open) && !(t.len() >= open.len() + close.len() && t.ends_with(close)) {
                        let (l, c) = pos(s);
                        out.push(mk(l, c, "unterminated comment", false));
                    }
                }
            }
            Kind::Normal => {
                for (i, ch) in t.char_indices() {
                    match ch {
                        '(' | '[' | '{' => stack.push((ch, s + i)),
                        ')' | ']' | '}' => {
                            let want = match ch {
                                ')' => '(',
                                ']' => '[',
                                _ => '{',
                            };
                            match stack.last() {
                                Some(&(o, _)) if o == want => {
                                    stack.pop();
                                }
                                _ => {
                                    let (l, c) = pos(s + i);
                                    out.push(mk(l, c, format!("unmatched '{ch}'"), false));
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        if out.len() >= 20 {
            break;
        }
    }
    for (o, b) in stack.into_iter().take(20usize.saturating_sub(out.len())) {
        let (l, c) = pos(b);
        out.push(mk(l, c, format!("'{o}' was never closed"), false));
    }
    out
}

// ---------------------------------------------------------------- dispatcher

pub struct CheckIn<'a> {
    pub lang: Lang,
    pub text: &'a str,
    pub python: &'a str,
    pub javac: &'a str,
    pub fname: &'a str,
    pub real_dir: &'a Path,
    pub uid: u64,
}

/// Returns diagnostics and an optional note (e.g. "javac not found").
pub fn check(c: &CheckIn) -> (Vec<Diag>, Option<String>) {
    let sp = c.lang.spec();
    let basic = |why: String| (bracket_check(c.text, c.lang), Some(format!("{why} - basic bracket/string checks only. {}", sp.install)));
    match sp.check {
        Check::None => (bracket_check(c.text, c.lang), None),
        Check::Python => match check_python(c.python, c.text) {
            Ok(v) => (v, None),
            Err(e) => (vec![], Some(format!("Error checking off: {e}"))),
        },
        Check::Java => match check_java(c.javac, c.fname, c.real_dir, c.text, c.uid) {
            Ok(v) => (v, None),
            Err(_) => basic("javac not found".into()),
        },
        Check::Ts => match check_ts(c.text) {
            Ok(v) => (v, None),
            Err(e) => (bracket_check(c.text, c.lang), Some(e)),
        },
        Check::Sql => match check_sql(c.python, c.text) {
            Ok(v) => (v, None),
            Err(e) => (vec![], Some(format!("Error checking off: {e}"))),
        },
        Check::Html => (html_check(c.text), None),
        Check::Tool { cmd, parse } => match check_tool(cmd, parse, c.fname, c.text, c.uid) {
            Ok(v) => (v, None),
            Err(e) => basic(e),
        },
    }
}

// ---------------------------------------------------------------- runtime errors

fn pick_message(stderr: &str) -> String {
    let lines: Vec<&str> = stderr.lines().collect();
    for (i, l) in lines.iter().enumerate() {
        if l.contains("panicked at") {
            if let Some(nx) = lines.get(i + 1) {
                return format!("panicked: {}", nx.trim());
            }
        }
    }
    for l in &lines {
        let t = l.trim();
        if t.contains("Exception") || t.contains("Error") || t.starts_with("panic:") || t.contains("Fatal") || t.contains("error") {
            return t.chars().take(200).collect();
        }
    }
    lines
        .iter()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.trim().chars().take(200).collect())
        .unwrap_or_else(|| "runtime error".into())
}

/// Turn a failed build/run's stderr into diagnostics on the right line.
pub fn parse_runtime(lang: Lang, stderr: &str, path: &Path) -> Vec<Diag> {
    let fname = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let mark = |mut v: Vec<Diag>| {
        for d in v.iter_mut() {
            d.runtime = true;
        }
        v
    };
    match lang {
        Lang::Plain => vec![],
        Lang::Python => {
            let mut last: Option<usize> = None;
            for l in stderr.lines() {
                let t = l.trim_start();
                if let Some(rest) = t.strip_prefix("File \"") {
                    if let Some((p, tail)) = rest.split_once("\", line ") {
                        if p.ends_with(&fname) {
                            let num: String = tail.chars().take_while(|c| c.is_ascii_digit()).collect();
                            if let Ok(n) = num.parse() {
                                last = Some(n);
                            }
                        }
                    }
                }
            }
            match last {
                Some(n) => {
                    let msg = stderr
                        .lines()
                        .rev()
                        .find(|l| !l.trim().is_empty() && !l.starts_with(' '))
                        .unwrap_or("error")
                        .trim()
                        .to_string();
                    vec![mk(n, 0, msg, true)]
                }
                None => vec![],
            }
        }
        _ => {
            // compile errors printed in `file:line:col: error:` form (gcc, rustc, go, kotlinc, SQL...)
            let v = if lang == Lang::Java {
                parse_javac(stderr, &fname)
            } else {
                parse_compiler(stderr, &fname, lang == Lang::Go)
            };
            if !v.is_empty() {
                return mark(v);
            }
            // otherwise: first stack-trace frame inside this file
            for l in stderr.lines() {
                if let Some((n, c, _)) = find_loc(l, &fname) {
                    return vec![mk(n, c, pick_message(stderr), true)];
                }
            }
            if lang == Lang::Php {
                let v = parse_php(stderr);
                if !v.is_empty() {
                    return mark(v);
                }
            }
            vec![]
        }
    }
}

/// Convert diagnostics to sorted, merged, non-overlapping byte ranges in `text`.
pub fn diag_ranges(text: &str, diags: &[Diag]) -> Vec<(usize, usize)> {
    if diags.is_empty() {
        return vec![];
    }
    let mut starts = vec![0usize];
    for (i, b) in text.bytes().enumerate() {
        if b == b'\n' {
            starts.push(i + 1);
        }
    }
    let mut out: Vec<(usize, usize)> = vec![];
    for d in diags {
        if d.line == 0 || d.line > starts.len() {
            continue;
        }
        let ls = starts[d.line - 1];
        let le = if d.line < starts.len() { starts[d.line] - 1 } else { text.len() };
        let line = text[ls..le].trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let (mut a, mut b);
        if d.col == 0 {
            let t = line.trim_start();
            a = line.len() - t.len();
            b = line.len();
        } else {
            a = line.char_indices().nth(d.col - 1).map(|(i, _)| i).unwrap_or(line.len());
            if d.end_col > d.col {
                b = line.char_indices().nth(d.end_col - 1).map(|(i, _)| i).unwrap_or(line.len());
            } else {
                let rest = &line[a.min(line.len())..];
                let mut n = 0;
                for (i, c) in rest.char_indices() {
                    if c.is_alphanumeric() || c == '_' {
                        n = i + c.len_utf8();
                    } else {
                        break;
                    }
                }
                b = if n == 0 { a + rest.chars().next().map(|c| c.len_utf8()).unwrap_or(0) } else { a + n };
            }
        }
        if a >= line.len() {
            a = line.char_indices().last().map(|(i, _)| i).unwrap_or(0);
            b = line.len();
        }
        if b <= a {
            continue;
        }
        out.push((ls + a, ls + b));
    }
    out.sort();
    let mut merged: Vec<(usize, usize)> = vec![];
    for r in out {
        if let Some(l) = merged.last_mut() {
            if r.0 <= l.1 {
                l.1 = l.1.max(r.1);
                continue;
            }
        }
        merged.push(r);
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gcc_output() {
        let out = "bad.c: In function 'main':\nbad.c:4:5: error: expected ',' or ';' before 'printf'\n    4 |     printf(\"%d\", y);\n      |     ^~~~~~~\n";
        let v = parse_compiler(out, "bad.c", false);
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].line, v[0].col), (4, 5));
        assert!(v[0].msg.starts_with("expected ','"));
    }

    #[test]
    fn rustc_output() {
        let out = "error[E0425]: cannot find value `y` in this scope\n --> bad.rs:3:20\n  |\n3 |     println!(\"{}\", y);\n\nerror[E0308]: mismatched types\n --> bad.rs:2:18\n\nerror: aborting due to 2 previous errors\n";
        let v = parse_compiler(out, "bad.rs", false);
        assert_eq!(v.len(), 2);
        assert_eq!((v[0].line, v[0].col), (3, 20));
        assert!(v[0].msg.contains("cannot find value"));
        assert_eq!(v[1].line, 2);
    }

    #[test]
    fn go_ruby_r_plain() {
        let go = "bad.go:5:1: expected operand, found '}'\nbad.go:5:3: expected ';', found 'EOF'\nbad.go:5:3: expected ';', found 'EOF'\n";
        let v = parse_compiler(go, "bad.go", true);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].line, 5);
        let rb = "bad.rb: bad.rb:5: syntax error, unexpected end-of-input (SyntaxError)\nif true\n       ^\n";
        let v = parse_compiler(rb, "bad.rb", true);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].line, 5);
        let r = "Error in parse(commandArgs(TRUE)[1]) : bad.R:2:1: unexpected symbol\n1: x <- c(1, 2\n2: print\n   ^\n";
        let v = parse_compiler(r, "bad.R", true);
        assert_eq!((v[0].line, v[0].col), (2, 1));
        assert_eq!(v[0].msg, "unexpected symbol");
    }

    #[test]
    fn node_php() {
        let n = "/tmp/lt/bad.js:1\nconsole.log(\"hi\"\n            ^^^^\n\nSyntaxError: missing ) after argument list\n    at wrapSafe\n";
        let v = parse_node(n, "bad.js");
        assert_eq!((v[0].line, v[0].col), (1, 13));
        assert_eq!(v[0].msg, "missing ) after argument list");
        let p = "PHP Parse error:  syntax error, unexpected token \"echo\" in bad.php on line 3\nErrors parsing bad.php\n";
        let v = parse_php(p);
        assert_eq!(v[0].line, 3);
        assert_eq!(v[0].msg, "syntax error, unexpected token \"echo\"");
    }

    #[test]
    fn runtime_traces() {
        let node = "/tmp/lt/r.js:2\nnull.x;\n     ^\n\nTypeError: Cannot read properties of null (reading 'x')\n    at Object.<anonymous> (/tmp/lt/r.js:2:6)\n";
        let v = parse_runtime(Lang::JavaScript, node, Path::new("/tmp/lt/r.js"));
        assert_eq!(v[0].line, 2);
        assert!(v[0].msg.contains("TypeError"));
        let rb = "r.rb:2:in `/': divided by 0 (ZeroDivisionError)\n\tfrom r.rb:2:in `<main>'\n";
        let v = parse_runtime(Lang::Ruby, rb, Path::new("r.rb"));
        assert_eq!(v[0].line, 2);
        assert!(v[0].msg.contains("ZeroDivisionError"));
        let go = "panic: runtime error: integer divide by zero\n\ngoroutine 1 [running]:\nmain.main()\n\t/tmp/lt/r.go:6 +0x1d\nexit status 2\n";
        let v = parse_runtime(Lang::Go, go, Path::new("r.go"));
        assert_eq!(v[0].line, 6);
        assert!(v[0].msg.starts_with("panic:"));
        let rs = "thread 'main' panicked at r.rs:3:5:\nattempt to divide by zero\n";
        let v = parse_runtime(Lang::Rust, rs, Path::new("r.rs"));
        assert_eq!(v[0].line, 3);
        assert!(v[0].msg.contains("divide by zero"));
        let cs = "Unhandled exception. System.DivideByZeroException: x\n   at Program.<Main>$(String[] args) in /src/Program.cs:line 5\n";
        let v = parse_runtime(Lang::CSharp, cs, Path::new("Program.cs"));
        assert_eq!(v[0].line, 5);
    }

    #[test]
    fn html_checker() {
        assert!(html_check("<!DOCTYPE html><html><body><p>hi<div><b>x</b></div></body></html>").is_empty());
        let v = html_check("<div><span>hi</div>");
        assert!(v.iter().any(|d| d.msg.contains("<span> is never closed")));
        let v = html_check("<div>hi</span></div>");
        assert!(v.iter().any(|d| d.msg.contains("unexpected closing tag </span>")));
        let v = html_check("<div>\n<h1>x</h1>\n");
        assert!(v.iter().any(|d| d.msg.contains("<div> is never closed") && d.line == 1));
        assert!(html_check("<img src=a><br><script>if (a < b) {}</script>").is_empty());
    }

    #[test]
    fn bracket_fallback() {
        let v = bracket_check("fn main() {\n    let x = (1 + 2;\n}\n", Lang::Rust);
        assert!(!v.is_empty());
        let v = bracket_check("int main() { return 0; }\n", Lang::C);
        assert!(v.is_empty());
        let v = bracket_check("x = \"abc\nprint(x)\n", Lang::Python);
        assert!(v.iter().any(|d| d.msg.contains("unterminated string")));
        // lifetimes / char literals must not confuse it
        let v = bracket_check("fn f<'a>(x: &'a str) -> char { '(' }\n", Lang::Rust);
        assert!(v.is_empty(), "{v:?}");
    }

    /// Runs the real checker over every file in samples/: working + runtime-only files must be clean,
    /// broken_syntax / broken_compile files must be flagged (skipped when that tool is not installed).
    #[test]
    fn samples_behave() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("samples");
        let mut problems: Vec<String> = vec![];
        let mut n = 0u64;
        let mut flagged = 0;
        let mut clean = 0;
        let mut skipped: Vec<String> = vec![];
        for dir in std::fs::read_dir(&root).unwrap().flatten() {
            if !dir.path().is_dir() {
                continue;
            }
            for f in std::fs::read_dir(dir.path()).unwrap().flatten() {
                let path = f.path();
                let lang = Lang::from_path(&path);
                if lang == Lang::Plain {
                    continue;
                }
                n += 1;
                let name = path.file_name().unwrap().to_string_lossy().to_string();
                let text = std::fs::read_to_string(&path).unwrap();
                let ci = CheckIn {
                    lang,
                    text: &text,
                    python: "python3",
                    javac: "javac",
                    fname: &name,
                    real_dir: path.parent().unwrap(),
                    uid: 9000 + n,
                };
                let (d, note) = check(&ci);
                let expect_flag = name.starts_with("broken_syntax") || name.starts_with("broken_compile");
                if expect_flag {
                    if note.is_some() && d.is_empty() {
                        skipped.push(name.clone());
                    } else if d.is_empty() {
                        problems.push(format!("{}/{name}: expected an error mark, got none", lang.name()));
                    } else {
                        flagged += 1;
                        eprintln!("FLAG {}/{name}: lines {:?} first msg: {}", lang.name(), d.iter().map(|x| x.line).collect::<Vec<_>>(), d[0].msg);
                    }
                } else if !d.is_empty() {
                    problems.push(format!("{}/{name}: FALSE POSITIVE {:?}", lang.name(), d));
                } else {
                    clean += 1;
                }
            }
        }
        eprintln!("samples: {clean} clean ok, {flagged} flagged ok, skipped (tool missing): {skipped:?}");
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    /// Runs each broken_runtime sample with the real interpreter and checks that the marked line
    /// matches the "line N marked" claim in the file's first comment.
    #[test]
    fn samples_runtime_lines() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("samples");
        let mut problems = vec![];
        let mut ok = 0;
        for dir in std::fs::read_dir(&root).unwrap().flatten() {
            if !dir.path().is_dir() {
                continue;
            }
            for f in std::fs::read_dir(dir.path()).unwrap().flatten() {
                let path = f.path();
                let name = path.file_name().unwrap().to_string_lossy().to_string();
                if !name.starts_with("broken_runtime") {
                    continue;
                }
                let lang = Lang::from_path(&path);
                let text = std::fs::read_to_string(&path).unwrap();
                let Some(claim) = text.split("line ").skip(1).find_map(|r| {
                    let n: String = r.chars().take_while(|c| c.is_ascii_digit()).collect();
                    n.parse::<usize>().ok()
                }) else {
                    problems.push(format!("{name}: no 'line N' claim in the first comment"));
                    continue;
                };
                let dirp = path.parent().unwrap();
                let tmp = std::env::temp_dir().join(format!("cl_rt_{}", name));
                let (prog, args): (&str, Vec<String>) = match lang {
                    Lang::Python => ("python3", vec!["-u".into(), name.clone()]),
                    Lang::JavaScript | Lang::TypeScript => ("node", vec![name.clone()]),
                    Lang::Php => ("php", vec![name.clone()]),
                    Lang::Ruby => ("ruby", vec![name.clone()]),
                    Lang::Go => ("go", vec!["run".into(), name.clone()]),
                    Lang::Java => ("java", vec![name.clone()]),
                    Lang::Rust => {
                        let st = Command::new("rustc").args(["--edition", "2021", &name, "-o"]).arg(&tmp).current_dir(dirp).output();
                        if st.map(|o| !o.status.success()).unwrap_or(true) {
                            continue;
                        }
                        (tmp.to_str().unwrap(), vec![])
                    }
                    _ => continue,
                };
                let out = match Command::new(prog).args(&args).current_dir(dirp).output() {
                    Ok(o) => o,
                    Err(_) => continue, // interpreter not installed
                };
                let stderr = String::from_utf8_lossy(&out.stderr).to_string();
                let v = parse_runtime(lang, &stderr, &path);
                if v.iter().any(|d| d.line == claim) {
                    ok += 1;
                } else {
                    problems.push(format!("{name}: claims line {claim}, editor marks {:?}\n{stderr}", v.iter().map(|d| d.line).collect::<Vec<_>>()));
                }
            }
        }
        eprintln!("runtime samples verified: {ok}");
        assert!(problems.is_empty(), "{}", problems.join("\n---\n"));
    }

    #[test]
    fn tab_output_tolerates_negative_offsets() {
        let v = parse_tab("4\t6\t-1\tunexpected indent\n");
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].line, v[0].col, v[0].end_col), (4, 6, 0));
    }

    #[test]
    fn split_args_quotes() {
        let a = config::split_args("Rscript -e \"invisible(parse(commandArgs(TRUE)[1]))\" {file}");
        assert_eq!(a, vec!["Rscript", "-e", "invisible(parse(commandArgs(TRUE)[1]))", "{file}"]);
    }
}
