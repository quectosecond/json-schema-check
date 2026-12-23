//! `growth <repository> [SIZE]`: does validation cost more than in proportion
//! to the instance, for a trusted schema? For each schema of the tuning set
//! (`bench/sets/tuning.txt`; the held-out set is not read), instances grown
//! from its own four ways, each to about SIZE (100,000) and four times SIZE
//! bytes:
//!
//! - `items`: an array's items over and over, each integer and string changed
//!   so that they differ;
//! - `members`: an object with members under new names, each with a value of
//!   one it has;
//! - `string`: a string repeated, and with a last character that matches less;
//! - `name`: a member's name repeated likewise;
//! - `deep`: a value replaced by one of the values around it, over and over,
//!   a quarter more levels each time, from 4 to 960 (the reader's depth limit
//!   is 1,024) or until a validation takes 50 ms.
//!
//! Prints, for each way and mode, the cases whose cost a byte grew by more
//! than 1.6 times over the fourfold growth, and the worst cost a byte. The
//! clock is rough: the best of three, nothing for the record.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};
use std::{env, fs};

use json_schema_check::registry::{DRAFT_7, DRAFT_2020_12, parse};
use json_schema_check::{Registry, Schema};
use json_schema_check_fuzz::on_big_stack;
use smalti_json::Value;

/// The largest instance grown.
const LARGEST: usize = 20_000;
/// Places tried per instance and way.
const PLACES: usize = 6;
const WAYS: [&str; 5] = ["items", "members", "string", "name", "deep"];

#[derive(Clone, PartialEq)]
enum Node {
    Atom(String),
    Text(String),
    Array(Vec<Node>),
    Object(Vec<(String, Node)>),
}

fn quoted(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

impl Node {
    fn read(v: Value<'_>) -> Node {
        if let Some(s) = v.as_str() {
            Node::Text(s.to_string())
        } else if v.is_array() {
            Node::Array(v.array_iter().map(Node::read).collect())
        } else if v.is_object() {
            Node::Object(
                v.object_iter()
                    .map(|(k, v)| (k.to_string(), Node::read(v)))
                    .collect(),
            )
        } else {
            Node::Atom(String::from_utf8(v.to_json_bytes()).unwrap())
        }
    }

    fn write(&self, out: &mut String) {
        match self {
            Node::Atom(a) => out.push_str(a),
            Node::Text(s) => quoted(s, out),
            Node::Array(a) => {
                out.push('[');
                for (i, x) in a.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    x.write(out);
                }
                out.push(']');
            }
            Node::Object(m) => {
                out.push('{');
                for (i, (k, x)) in m.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    quoted(k, out);
                    out.push(':');
                    x.write(out);
                }
                out.push('}');
            }
        }
    }

    fn len(&self) -> usize {
        let mut s = String::new();
        self.write(&mut s);
        s.len()
    }

    fn at(&self, path: &[usize]) -> &Node {
        path.iter().fold(self, |n, &i| match n {
            Node::Array(a) => &a[i],
            Node::Object(m) => &m[i].1,
            _ => unreachable!("a path into an atom"),
        })
    }

    fn at_mut(&mut self, path: &[usize]) -> &mut Node {
        path.iter().fold(self, |n, &i| match n {
            Node::Array(a) => &mut a[i],
            Node::Object(m) => &mut m[i].1,
            _ => unreachable!("a path into an atom"),
        })
    }

    fn paths(&self, here: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        out.push(here.clone());
        let below: Vec<&Node> = match self {
            Node::Array(a) => a.iter().collect(),
            Node::Object(m) => m.iter().map(|m| &m.1).collect(),
            _ => Vec::new(),
        };
        for (i, x) in below.into_iter().enumerate() {
            here.push(i);
            x.paths(here, out);
            here.pop();
        }
    }

    /// The `n`th copy: its first integer or string is another.
    fn vary(&mut self, n: usize) -> bool {
        match self {
            Node::Atom(a) if a.bytes().all(|b| b.is_ascii_digit()) => {
                *a = format!("{}", n + 1);
                true
            }
            Node::Text(s) => {
                s.push_str(&n.to_string());
                true
            }
            Node::Atom(_) => false,
            Node::Array(a) => a.iter_mut().any(|x| x.vary(n)),
            Node::Object(m) => m.iter_mut().any(|x| x.1.vary(n)),
        }
    }
}

fn long(s: &str, size: usize) -> String {
    let unit = if s.is_empty() { "a" } else { s };
    let mut t = unit.repeat(size / unit.len() + 1);
    t.push('!');
    t
}

/// `base` grown `way` at `path` to about `size` bytes (`deep`: `size` levels);
/// `None` where the way does not apply there.
fn grow(base: &Node, path: &[usize], way: &str, size: usize) -> Option<Node> {
    let mut whole = base.clone();
    let node = whole.at_mut(path);
    match (way, &mut *node) {
        ("items", Node::Array(a)) if !a.is_empty() => {
            let old = a.clone();
            let each = node_len(&old) / old.len() + 2;
            *a = (0..(size / each).max(8))
                .map(|i| {
                    let mut x = old[i % old.len()].clone();
                    x.vary(i);
                    x
                })
                .collect();
        }
        ("members", Node::Object(m)) if !m.is_empty() => {
            let old = m.clone();
            let each = node_len(&old.iter().map(|m| m.1.clone()).collect::<Vec<_>>()) / old.len();
            for i in 0..(size / (each + 12)).max(8) {
                let (k, x) = &old[i % old.len()];
                m.push((format!("{k}{i}"), x.clone()));
            }
        }
        ("string", Node::Text(s)) => *s = long(s, size),
        ("name", Node::Object(m)) if !m.is_empty() => {
            let i = m.len() / 2;
            m[i].0 = long(&m[i].0, size);
        }
        ("deep", _) if !path.is_empty() => {
            // The value around it, itself with its like inside, and so on.
            let up = path.len().min(2);
            let (outer, inner) = path.split_at(path.len() - up);
            let shell = base.at(outer).clone();
            let levels = size / up;
            let mut x = shell.clone();
            for _ in 0..levels {
                let mut s = shell.clone();
                *s.at_mut(inner) = x;
                x = s;
            }
            *whole.at_mut(outer) = x;
        }
        _ => return None,
    }
    Some(whole)
}

/// [`grow`] applies there.
fn fits(node: &Node, path: &[usize], way: &str) -> bool {
    match (way, node) {
        ("items", Node::Array(a)) => !a.is_empty(),
        ("members" | "name", Node::Object(m)) => !m.is_empty(),
        ("string", Node::Text(_)) => true,
        ("deep", _) => !path.is_empty(),
        _ => false,
    }
}

fn node_len(a: &[Node]) -> usize {
    a.iter().map(Node::len).sum()
}

fn best(mut f: impl FnMut()) -> Duration {
    let mut least = Duration::MAX;
    for i in 0..3 {
        let t = Instant::now();
        f();
        least = least.min(t.elapsed());
        if i == 0 && least > Duration::from_secs(2) {
            break;
        }
    }
    least
}

struct Row {
    ratio: f64,
    per_byte: f64,
    text: String,
}

fn case(
    id: &str,
    draft: &str,
    docs: &[(String, Vec<u8>)],
    instances: &[Vec<u8>],
    size: usize,
) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut reg = Registry::new();
    let mut root = None;
    for (uri, d) in docs {
        let Ok(id) = reg.add(uri, d) else { return rows };
        root.get_or_insert(id);
    }
    let Some(Ok(schema)) = root.map(|r| Schema::compile_as(&reg, r, draft)) else {
        println!("left out, does not compile alone: {id}");
        return rows;
    };
    let mut bases: Vec<Node> = instances
        .iter()
        .filter(|i| i.len() <= LARGEST)
        .filter_map(|i| Some(Node::read(parse(i).ok()?.root())))
        .collect();
    bases.sort_by_key(|b| std::cmp::Reverse(b.len()));
    for base in bases.iter().take(2) {
        let mut paths = Vec::new();
        base.paths(&mut Vec::new(), &mut paths);
        for way in WAYS {
            let fit: Vec<&Vec<usize>> = paths.iter().filter(|p| fits(base.at(p), p, way)).collect();
            for i in 0..fit.len().min(PLACES) {
                let path = fit[i * fit.len() / fit.len().min(PLACES)];
                let mut got = Vec::new();
                let mut next = if way == "deep" { 4 } else { size };
                while way != "deep" || next < 960 {
                    let n = next;
                    let mut t = String::new();
                    grow(base, path, way, n).unwrap().write(&mut t);
                    let Ok(d) = parse(t.as_bytes()) else { break };
                    let valid = schema.is_valid(d.root());
                    let quick = best(|| assert_eq!(schema.is_valid(d.root()), valid));
                    let mut errors = 0;
                    let all = best(|| errors = schema.validate(d.root()).errors.len());
                    if quick + all > Duration::from_millis(500) {
                        println!(
                            "{way} at {path:?} of {id}: {} bytes, {quick:?}, {all:?}, {errors} errors",
                            t.len()
                        );
                    }
                    let slow = way == "deep" && (quick + all).as_millis() > 50;
                    got.push((t.len(), [quick, all], valid, errors));
                    if slow {
                        println!(
                            "{way} at {path:?} of {id}: stopped at {n} levels, {} bytes: {quick:?}, {all:?}, {errors} errors",
                            t.len()
                        );
                        break;
                    }
                    if way != "deep" && got.len() == 2 {
                        break;
                    }
                    // Two levels at a time where a step already shows: a cost
                    // that multiplies is met before it is past waiting for.
                    next = match way {
                        "deep" if (quick + all).as_micros() > 500 => n + 2,
                        "deep" => n * 5 / 4 + 1,
                        _ => size * 4,
                    };
                }
                let [.., a, b] = &got[..] else { continue };
                for (m, mode) in ["verdict", "every error"].iter().enumerate() {
                    let per = |g: &(usize, [Duration; 2], bool, usize)| {
                        g.1[m].as_nanos() as f64 / g.0 as f64
                    };
                    // Below 20 us the clock says nothing.
                    let ratio = if b.1[m].as_micros() < 20 {
                        0.0
                    } else {
                        per(b) / per(a)
                    };
                    rows.push(Row {
                        ratio,
                        per_byte: per(b),
                        text: format!(
                            "{way}, {mode}: {id} at {path:?}: {} to {} bytes, {:?} to {:?}, valid {}, errors {} to {}",
                            a.0, b.0, a.1[m], b.1[m], b.2, a.3, b.3
                        ),
                    });
                }
            }
        }
    }
    rows
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let root = PathBuf::from(&args[1]);
    let size = args.get(2).map_or(100_000, |s| s.parse().unwrap());
    let data = root.join("data/bench");
    let answers = env::temp_dir().join("jsc-growth");
    let sets = fs::read_to_string(Path::new(&root).join("bench/sets/tuning.txt")).unwrap();
    let (mut rows, mut cases) = (Vec::new(), 0);
    for text in sets.split("\ncase ").skip(1) {
        // `schema URI PATH`, `resource URI PATH`, `instance WORD PATH`.
        let read = |k: &str| -> Vec<(String, Vec<u8>)> {
            text.lines()
                .filter_map(|l| l.strip_prefix(k)?.split_once(' '))
                .filter_map(|(w, p)| Some((w.to_string(), fs::read(data.join(p)).ok()?)))
                .collect()
        };
        let (mut schema, instances) = (read("schema "), read("instance "));
        schema.extend(read("resource "));
        let instances: Vec<Vec<u8>> = instances.into_iter().map(|i| i.1).collect();
        if schema.is_empty() || instances.is_empty() {
            continue;
        }
        let draft = match text.lines().find_map(|l| l.strip_prefix("draft ")) {
            Some("7") => DRAFT_7,
            _ => DRAFT_2020_12,
        };
        let id = text.lines().next().unwrap_or("").to_string();
        cases += 1;
        if env::var("FUZZ_STOP").is_ok_and(|f| Path::new(&f).exists()) {
            println!("stopped before {id}");
            break;
        }
        // One schema in a process of its own, ended after a minute.
        if args.get(3).is_none() {
            // The machine's lock (`FUZZ_LOCK`, as in tools/fuzz.sh), shared and
            // for one schema at a time; waiting for it is not in the minute.
            let mut command = Command::new(&args[0]);
            if let Ok(lock) = env::var("FUZZ_LOCK") {
                let free = Command::new("flock").args(["-s", &lock, "true"]).status();
                assert!(free.is_ok_and(|s| s.success()), "no lock at {lock}");
                command = Command::new("flock");
                command.args(["-F", "-s", &lock, &args[0]]);
            }
            let mut child = command
                .args([&args[1], &size.to_string(), &id])
                .stdout(File::create(&answers).unwrap())
                .spawn()
                .unwrap();
            let t = Instant::now();
            let stop = || env::var("FUZZ_STOP").is_ok_and(|f| Path::new(&f).exists());
            while child.try_wait().unwrap().is_none() {
                if t.elapsed().as_secs() > 60 || stop() {
                    println!("ended after {:.0?}: {id}", t.elapsed());
                    child.kill().unwrap();
                    child.wait().unwrap();
                    break;
                }
                sleep(Duration::from_millis(5));
            }
            for l in fs::read_to_string(&answers).unwrap().lines() {
                let Some(l) = l.strip_prefix("row ") else {
                    println!("{l}");
                    continue;
                };
                let w: Vec<&str> = l.splitn(3, ' ').collect();
                if let [ratio, per_byte, text] = w[..] {
                    rows.push(Row {
                        ratio: ratio.parse().unwrap(),
                        per_byte: per_byte.parse().unwrap(),
                        text: text.to_string(),
                    });
                }
            }
            continue;
        }
        if args[3] != id {
            continue;
        }
        rows.extend(on_big_stack(move || {
            case(&id, draft, &schema, &instances, size)
        }));
        for r in &rows {
            println!("row {} {} {}", r.ratio, r.per_byte, r.text);
        }
        return;
    }
    println!("{cases} schemas, {} measurements", rows.len());
    rows.sort_by(|a, b| b.ratio.total_cmp(&a.ratio));
    let over = rows.iter().filter(|r| r.ratio > 1.6).count();
    println!("cost a byte grew more than 1.6 times: {over}");
    for way in WAYS {
        for mode in ["verdict", "every error"] {
            let of = |r: &&Row| r.ratio > 1.6 && r.text.starts_with(&format!("{way}, {mode}: "));
            for r in rows.iter().filter(of).take(6) {
                println!(
                    "  {:.2} times, {:.1} ns a byte: {}",
                    r.ratio, r.per_byte, r.text
                );
            }
        }
    }
    rows.sort_by(|a, b| b.per_byte.total_cmp(&a.per_byte));
    println!("the most a byte:");
    for r in rows.iter().take(12) {
        println!(
            "  {:.1} ns a byte, {:.2} times: {}",
            r.per_byte, r.ratio, r.text
        );
    }
}
