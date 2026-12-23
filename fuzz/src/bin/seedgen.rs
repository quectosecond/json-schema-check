//! Not a fuzz target: writes the starting corpus (`tools/fuzz.sh seed`), built
//! without instrumentation.
//!
//! `seedgen <repository> <out>` writes `<out>/case/`, the `validate`,
//! `compile` and `codegen` targets' input (`src/case.rs`): every group of the
//! JSON-Schema-Test-Suite's three drafts as text, with the remotes it names
//! beside it and its tests' instances; the tuning set's schemas of at most
//! [`LARGEST`] bytes with their smallest instances (`bench/sets/tuning.txt`
//! names them; the held-out set is not read); and inputs for the generator.
//! `<out>/bound/`: inputs for the generator of deep cases.
//! `<out>/number/`: the suite's numbers in pairs and inputs for the generator.
//! `<out>/pattern/`: every `pattern` and `patternProperties` of those schemas
//! with the strings of their instances.
//!
//! Files are named by a hash of their bytes; `tools/fuzz.sh seed` then keeps
//! those that add coverage (`-merge=1`).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::{env, fs};

use json_schema_check::registry::parse;
use smalti_json::Value;

/// The largest schema of the tuning set taken, and its largest instance.
const LARGEST: usize = 6_000;
/// Inputs for the generator, and their length.
const GENERATED: usize = 4_000;
const LENGTH: usize = 600;

struct Out {
    dir: PathBuf,
    written: BTreeSet<String>,
}

impl Out {
    fn new(dir: PathBuf) -> Out {
        fs::create_dir_all(&dir).unwrap();
        Out {
            dir,
            written: BTreeSet::new(),
        }
    }

    /// FNV-1a names the file.
    fn add(&mut self, bytes: &[u8]) {
        let mut h: u64 = 0xCBF2_9CE4_8422_2325;
        for &b in bytes {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3);
        }
        let name = format!("{h:016x}");
        fs::write(self.dir.join(&name), bytes).unwrap();
        self.written.insert(name);
    }
}

#[derive(Default)]
struct Seen {
    patterns: BTreeSet<String>,
    strings: Vec<String>,
    numbers: BTreeSet<String>,
}

impl Seen {
    fn value(&mut self, v: Value<'_>) {
        if let Some(s) = v.as_str() {
            if s.len() < 60 && self.strings.last().is_none_or(|l| l != s) {
                self.strings.push(s.to_string());
            }
        } else if v.is_number() {
            let mut t = String::new();
            v.write_json_into(&mut t);
            self.numbers.insert(t);
        }
        for x in v.array_iter() {
            self.value(x);
        }
        for (k, x) in v.object_iter() {
            match (k, x.as_str()) {
                ("pattern", Some(p)) => drop(self.patterns.insert(p.to_string())),
                ("patternProperties", _) => {
                    self.patterns
                        .extend(x.object_iter().map(|(p, _)| p.to_string()));
                }
                _ => {}
            }
            self.value(x);
        }
    }
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.map(|e| e.unwrap().path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            files(&p, out);
        } else if p.extension().is_some_and(|e| e == "json") {
            out.push(p);
        }
    }
}

/// xorshift64*.
struct Rng(u64);

impl Rng {
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n)
            .map(|_| {
                self.0 ^= self.0 >> 12;
                self.0 ^= self.0 << 25;
                self.0 ^= self.0 >> 27;
                (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 56) as u8
            })
            .collect()
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let [_, root, out] = &args[..] else {
        panic!("seedgen <repository> <out>");
    };
    let (root, out) = (Path::new(root), Path::new(out));
    let mut cases = Out::new(out.join("case"));
    let mut seen = Seen::default();
    let suite = root.join("data/suite");
    for (draft, mode) in [("draft2020-12", 0u8), ("draft2019-09", 2), ("draft7", 4)] {
        let mut paths = Vec::new();
        files(&suite.join("tests").join(draft), &mut paths);
        for p in paths {
            let Ok(doc) = parse(&fs::read(&p).unwrap()) else {
                continue;
            };
            for group in doc.root().array_iter() {
                let schema = group.get("schema").to_json_bytes();
                let mut input = vec![mode];
                input.extend(&schema);
                seen.value(group.get("schema"));
                for t in group.get("tests").array_iter() {
                    seen.value(t.get("data"));
                    input.push(0);
                    input.extend(t.get("data").to_json_bytes());
                }
                // The remotes it names, and those they name are left out.
                let text = String::from_utf8_lossy(&schema).into_owned();
                for part in text.split("http://localhost:1234/").skip(1) {
                    let rel = part.split(['"', '#']).next().unwrap_or_default();
                    if let Ok(remote) = fs::read(suite.join("remotes").join(rel)) {
                        input.extend(format!("\0@http://localhost:1234/{rel}\n").bytes());
                        input.extend(remote.iter().filter(|&&b| b != 0));
                    }
                }
                cases.add(&input);
            }
        }
    }
    let suites = cases.written.len();
    // The tuning set: a `schema` line, then its instances' lines, each with
    // its path last.
    let sets = fs::read_to_string(root.join("bench/sets/tuning.txt")).unwrap_or_default();
    let data = root.join("data/bench");
    for case in sets.split("\ncase ").skip(1) {
        // A schema's own `$schema` decides; without one the case's line does.
        let mode = match case.lines().find_map(|l| l.strip_prefix("draft ")) {
            Some("7") => 4,
            _ => 0,
        };
        let words = |k: &str| -> Vec<PathBuf> {
            case.lines()
                .filter_map(|l| l.strip_prefix(k)?.split_whitespace().last())
                .map(|p| data.join(p))
                .collect()
        };
        let Some(schema) = words("schema ").first().and_then(|p| fs::read(p).ok()) else {
            continue;
        };
        if schema.len() > LARGEST {
            continue;
        }
        let Ok(doc) = parse(&schema) else { continue };
        seen.value(doc.root());
        let mut input = vec![mode];
        input.extend(doc.root().to_json_bytes());
        for p in words("instance ").iter().take(4) {
            if let Ok(d) = parse(&fs::read(p).unwrap_or_default()) {
                let t = d.root().to_json_bytes();
                if t.len() <= LARGEST {
                    seen.value(d.root());
                    input.push(0);
                    input.extend(t);
                }
            }
        }
        cases.add(&input);
    }
    let tuning = cases.written.len() - suites;
    let mut rng = Rng(0x7EED);
    for i in 0..GENERATED {
        let mut input = vec![(i as u8) | 1];
        input.extend(rng.bytes(40 + i % LENGTH));
        cases.add(&input);
    }
    let mut deep = Out::new(out.join("bound"));
    for i in 0..GENERATED / 2 {
        let mut input = vec![(i as u8) | 1];
        input.extend(rng.bytes(8 + i % 60));
        deep.add(&input);
    }
    let mut numbers = Out::new(out.join("number"));
    let all: Vec<&String> = seen.numbers.iter().collect();
    for (i, a) in all.iter().enumerate() {
        for k in [0, 1, 7] {
            let b = all[(i + k) % all.len()];
            numbers.add(format!("\0 {a} {b}").as_bytes());
            numbers.add(format!("\0 {b} {a}").as_bytes());
        }
    }
    for i in 0..GENERATED {
        let mut input = vec![(i % 3) as u8];
        input.extend(rng.bytes(8 + i % 200));
        numbers.add(&input);
    }
    let mut patterns = Out::new(out.join("pattern"));
    let strings = &seen.strings;
    for (i, p) in seen.patterns.iter().enumerate() {
        if p.len() > 1_000 || p.contains('\0') {
            continue;
        }
        let mut input = p.clone();
        for k in 0..4 {
            let s = &strings[(i * 31 + k * 977) % strings.len()];
            input.push('\0');
            input.push_str(&s.replace('\0', ""));
        }
        patterns.add(input.as_bytes());
    }
    println!(
        "case: {suites} of the suite, {tuning} of the tuning set, {} in all; number: {}; pattern: {}",
        cases.written.len(),
        numbers.written.len(),
        patterns.written.len()
    );
}
