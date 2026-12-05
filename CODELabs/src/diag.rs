//! Error detection. Python: real compiler (`compile()`), Java: `javac`, with a
//! built-in bracket/string checker as a fallback when javac is not installed.
use crate::config;
use crate::highlight::{self, Kind, Lang};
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

const PY_CHECK: &str = r#"import sys
src = sys.stdin.buffer.read().decode('utf-8', 'replace')
try:
    compile(src, '<buffer>', 'exec')
except SyntaxError as e:
    l = e.lineno or 1
    c = e.offset or 0
    el = getattr(e, 'end_lineno', None)
    ec = getattr(e, 'end_offset', None) or 0
    if el is not None and el != l:
        ec = 0
    print('%d\t%d\t%d\t%s' % (l, c, ec, str(e.msg or 'syntax error').replace('\n', ' ')))
except Exception:
    pass
"#;

pub fn check_python(python: &str, text: &str) -> Result<Vec<Diag>, String> {
    let mut cmd = Command::new(python);
    cmd.args(["-I", "-X", "utf8", "-c", PY_CHECK]);
    let (out, _err, timed) = run_timeout(cmd, Some(text), 10).map_err(|e| format!("{python}: {e}"))?;
    if timed {
        return Err("Python check timed out".into());
    }
    let mut v = vec![];
    for l in out.lines() {
        let p: Vec<&str> = l.splitn(4, '\t').collect();
        if p.len() == 4 {
            if let (Ok(line), Ok(col), Ok(end)) = (p[0].parse(), p[1].parse(), p[2].parse()) {
                v.push(Diag { line, col, end_col: end, msg: p[3].to_string(), runtime: false });
            }
        }
    }
    Ok(v)
}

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
                        out.push(Diag { line: n, col, end_col: 0, msg: m.trim().to_string(), runtime: false });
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
    let mut cmd = Command::new(javac);
    cmd.current_dir(&tmp)
        .args(["-proc:none", "-Xmaxerrs", "30", "-Xlint:none", "-encoding", "UTF-8", "-sourcepath"])
        .arg(&sp)
        .arg("-d")
        .arg(&outdir)
        .arg(fname);
    let res = run_timeout(cmd, None, 15);
    let _ = std::fs::remove_dir_all(&tmp);
    let (_o, err, timed) = res.map_err(|e| format!("{javac}: {e}"))?;
    if timed {
        return Err("javac timed out".into());
    }
    Ok(parse_javac(&err, fname))
}

/// Cheap, dependency-free check: unbalanced brackets, unterminated strings/comments.
pub fn bracket_check(text: &str, lang: Lang) -> Vec<Diag> {
    let toks = highlight::tokens(text, lang);
    let pos = |b: usize| -> (usize, usize) {
        let pre = &text[..b];
        let line = pre.matches('\n').count() + 1;
        let col = pre.rsplit('\n').next().map(|s| s.chars().count()).unwrap_or(0) + 1;
        (line, col)
    };
    let mut stack: Vec<(char, usize)> = vec![];
    let mut out: Vec<Diag> = vec![];
    let mk = |l: usize, c: usize, m: String| Diag { line: l, col: c, end_col: 0, msg: m, runtime: false };
    for (s, e, k) in toks {
        let t = &text[s..e];
        match k {
            Kind::Str => {
                if let Some(qp) = t.find(|c| c == '"' || c == '\'') {
                    let body = &t[qp..];
                    let q = body.chars().next().unwrap();
                    let triple = lang == Lang::Python && body.starts_with(&format!("{q}{q}{q}"));
                    let ok = if triple {
                        body.len() >= 6 && body.ends_with(&format!("{q}{q}{q}"))
                    } else {
                        body.len() >= 2 && body.ends_with(q)
                    };
                    if !ok {
                        let (l, c) = pos(s);
                        out.push(mk(l, c, "unterminated string literal".into()));
                    }
                }
            }
            Kind::Comment => {
                if t.starts_with("/*") && !(t.len() >= 4 && t.ends_with("*/")) {
                    let (l, c) = pos(s);
                    out.push(mk(l, c, "unterminated comment".into()));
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
                                    out.push(mk(l, c, format!("unmatched '{ch}'")));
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
        out.push(mk(l, c, format!("'{o}' was never closed")));
    }
    out
}

/// Turn a crashed run's stderr into a diagnostic on the right line.
pub fn parse_runtime(lang: Lang, stderr: &str, path: &Path) -> Vec<Diag> {
    let fname = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    match lang {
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
                    vec![Diag { line: n, col: 0, end_col: 0, msg, runtime: true }]
                }
                None => vec![],
            }
        }
        Lang::Java => {
            let mut v = parse_javac(stderr, &fname);
            for d in v.iter_mut() {
                d.runtime = true;
            }
            if v.is_empty() {
                let pat = format!("({fname}:");
                for l in stderr.lines() {
                    if let Some(i) = l.find(&pat) {
                        let num: String = l[i + pat.len()..].chars().take_while(|c| c.is_ascii_digit()).collect();
                        if let Ok(n) = num.parse() {
                            let msg = stderr
                                .lines()
                                .find(|l| l.contains("Exception") || l.contains("Error"))
                                .unwrap_or("runtime error")
                                .trim()
                                .to_string();
                            v.push(Diag { line: n, col: 0, end_col: 0, msg, runtime: true });
                            break;
                        }
                    }
                }
            }
            v
        }
        Lang::Plain => vec![],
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
                b = if n == 0 {
                    a + rest.chars().next().map(|c| c.len_utf8()).unwrap_or(0)
                } else {
                    a + n
                };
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
