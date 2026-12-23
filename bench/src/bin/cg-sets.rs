//! `cg-sets`: the benchmark sets through generated code (`CODEGEN.md`, step
//! 10.3: the instance mutation check, and the size and build gate). Not
//! timed.
//!
//! ```text
//! cg-sets OUT DATA LIB PER DESIGNS SET...
//! cg-sets harness OUT DATA SET...
//! ```
//!
//! For every distinct schema of the sets' cases (`DATA` as `jsc-bench`
//! reads it), writes under `OUT`:
//! - `<design>/m<k>.rs`: its module under each design of `DESIGNS` (a
//!   comma-separated list of `bt`, `ba`, `b2`, `pt`, `pa`, `p2`: the
//!   budget at 4 KB or the probe's policy, by the table, arms or two-stage
//!   form; `b2` is the default design), and `<design>/pkg/`, a package
//!   that compiles them all against json-schema-check at `LIB` (Cargo's
//!   own release profile, a user's build) and runs `check`;
//! - `inst/m<k>.dat`: every instance of its cases and `PER` mutants of
//!   each, with the runtime's verdict (`Schema::is_valid`): a value
//!   replaced by a literal of each type or by another value of the same
//!   text, a number or a string changed, or a member's name changed (the
//!   probe's mutation check, step 10.1); a mutant that does not parse is
//!   left out;
//! - `index.tsv`: each schema's cases, instances, mutants, and per design
//!   the generator's time and the module's header line.
//!
//! The package's `check` runs each module's `is_valid` on every instance
//! and mutant against the recorded verdict, prints a line a schema and
//! every disagreement, counts the instances handed to the runtime near the
//! depth bound, and exits 1 on any disagreement.
//!
//! `harness` writes what the `jscg` side is built from (`src/jscg.rs`,
//! `src/generated.rs`; `build.sh`'s `codegen` and `user`): `OUT/m<k>.rs`,
//! each distinct schema's module as `Generator::emit` writes it, so under
//! the default design; `OUT/cases.rs`, which includes them and names each
//! case's; and `OUT/modules.tsv`: each module's cases, the generator's time
//! and the module's header line. A file whose contents would not change is
//! left alone.

#[allow(dead_code)]
#[path = "../cases.rs"]
mod cases;

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Instant;

use cases::{Case, CaseDraft};
use json_schema_check::codegen::{rt, Generator};
use json_schema_check::registry::{self, DocId};
use json_schema_check::{Registry, Schema};

fn registry_of(case: &Case) -> Result<(Registry, DocId), String> {
    let mut reg = Registry::new();
    for (uri, bytes) in &case.resources {
        reg.add(uri, bytes).map_err(|e| format!("{uri}: {e}"))?;
    }
    let root = reg
        .add(&case.uri, &case.schema)
        .map_err(|e| e.to_string())?;
    Ok((reg, root))
}

fn dialect(case: &Case) -> &'static str {
    match case.draft {
        CaseDraft::D7 => registry::DRAFT_7,
        CaseDraft::D2019 => registry::DRAFT_2019_09,
        CaseDraft::D2020 => registry::DRAFT_2020_12,
    }
}

fn design(name: &str) -> rt::Design {
    let mut d = rt::Design::DEFAULT;
    d.near = rt::Near::Count;
    d.inlining = match &name[..1] {
        "b" => rt::Inlining::Budget(4096),
        "p" => rt::Inlining::Probe,
        _ => panic!("{name}: a design is b or p, then t, a or 2"),
    };
    d.form = match &name[1..] {
        "t" => rt::Form::Table,
        "a" => rt::Form::Arms,
        "2" => rt::Form::TwoStage,
        _ => panic!("{name}: a design is b or p, then t, a or 2"),
    };
    d
}

/// The distinct schemas: the same documents under the same URIs, read as the
/// same draft. Each one's first case, and all its cases.
fn distinct(all: &[Case]) -> Vec<(usize, Vec<usize>)> {
    let mut by_key: HashMap<Vec<u8>, usize> = HashMap::new();
    let mut schemas: Vec<(usize, Vec<usize>)> = Vec::new();
    for (i, c) in all.iter().enumerate() {
        let mut key = Vec::new();
        key.extend_from_slice(c.uri.as_bytes());
        key.push(0);
        key.extend_from_slice(&c.schema);
        for (u, b) in &c.resources {
            key.push(0);
            key.extend_from_slice(u.as_bytes());
            key.push(0);
            key.extend_from_slice(b);
        }
        key.push(dialect(c).len() as u8);
        let k = *by_key.entry(key).or_insert_with(|| {
            schemas.push((i, Vec::new()));
            schemas.len() - 1
        });
        schemas[k].1.push(i);
    }
    schemas
}

/// `harness`: the `jscg` side's modules and their glue.
fn harness(out: &Path, data: &Path, sets: &[String]) {
    let all: Vec<Case> = sets
        .iter()
        .flat_map(|s| cases::load(Path::new(s), data))
        .collect();
    std::fs::create_dir_all(out).unwrap();
    let write = |name: &str, text: &str| {
        let path = out.join(name);
        if std::fs::read(&path).map_or(true, |old| old != text.as_bytes()) {
            std::fs::write(&path, text).unwrap();
        }
    };
    let schemas = distinct(&all);
    let mut glue = String::from(
        "// Written by `cg-sets harness` (bench/src/bin/cg-sets.rs); do not edit.\n\n",
    );
    let mut arms = String::new();
    let mut index = String::from("module\tcases\tms\tverdict\n");
    for (k, (first, members)) in schemas.iter().enumerate() {
        let case = &all[*first];
        let ids: Vec<&str> = members.iter().map(|&i| all[i].id.as_str()).collect();
        let (reg, root) = registry_of(case).unwrap_or_else(|e| panic!("{}: {e}", case.id));
        let name = format!("m{k}");
        let g = Generator::new(&reg, root)
            .dialect(dialect(case))
            .module(&name);
        let t = Instant::now();
        let rust = g.emit().unwrap_or_else(|e| panic!("{}: {e}", case.id));
        let ms = t.elapsed().as_secs_f64() * 1e3;
        let head = rust
            .lines()
            .find_map(|l| l.strip_prefix("// verdict: "))
            .unwrap_or("?");
        let _ = writeln!(index, "{name}\t{}\t{ms:.3}\t{head}", ids.join(" "));
        write(&format!("{name}.rs"), &rust);
        let _ = writeln!(glue, "include!(\"{name}.rs\");\nmodule!({name}, {k});");
        let pats: Vec<String> = ids.iter().map(|id| format!("{id:?}")).collect();
        let _ = writeln!(
            arms,
            "        {} => v.visit::<{name}::Validator>(),",
            pats.join(" | ")
        );
    }
    let _ = write!(
        glue,
        "\n/// What `v` makes of the module of the case `id`, if it has one.\n\
         pub fn dispatch<V: Visit>(id: &str, v: V) -> Option<V::Out> {{\n    \
         Some(match id {{\n{arms}        _ => return None,\n    }})\n}}\n"
    );
    write("cases.rs", &glue);
    write("modules.tsv", &index);
    println!(
        "{} modules for {} cases written to {}/",
        schemas.len(),
        all.len(),
        out.display()
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() >= 4 && args[0] == "harness" {
        return harness(Path::new(&args[1]), Path::new(&args[2]), &args[3..]);
    }
    if args.len() < 6 {
        eprintln!(
            "usage: cg-sets OUT DATA LIB PER DESIGNS SET...\n       cg-sets harness OUT DATA SET..."
        );
        std::process::exit(2);
    }
    let out = PathBuf::from(&args[0]);
    let data = Path::new(&args[1]);
    let lib = &args[2];
    let per: usize = args[3].parse().expect("PER: a count");
    let designs: Vec<&str> = args[4].split(',').collect();
    let mut all: Vec<Case> = Vec::new();
    for s in &args[5..] {
        all.extend(cases::load(Path::new(s), data));
    }
    std::fs::create_dir_all(out.join("inst")).unwrap();
    for d in &designs {
        std::fs::create_dir_all(out.join(d).join("pkg/src")).unwrap();
    }
    let schemas = distinct(&all);
    let mut index = String::from("schema\tcases\tinstances\tmutants");
    for d in &designs {
        let _ = write!(index, "\t{d} ms\t{d}");
    }
    index.push('\n');
    let (mut flips, mut mutants) = (0usize, 0usize);
    let mut written: Vec<Vec<(usize, bool)>> = vec![Vec::new(); designs.len()];
    for (k, (first, members)) in schemas.iter().enumerate() {
        let case = &all[*first];
        let ids: Vec<&str> = members.iter().map(|&i| all[i].id.as_str()).collect();
        let (reg, root) = match registry_of(case) {
            Ok(r) => r,
            Err(e) => {
                let _ = writeln!(index, "m{k}\t{}\t-\t-\tregistry: {e}", ids.join(" "));
                continue;
            }
        };
        let schema = match Schema::compile_as(&reg, root, dialect(case)) {
            Ok(s) => s,
            Err(e) => {
                let _ = writeln!(index, "m{k}\t{}\t-\t-\tcompile: {e}", ids.join(" "));
                continue;
            }
        };
        // Instances and mutants, with the runtime's verdict.
        let (mut n_inst, mut n_mut) = (0usize, 0usize);
        let mut dat = Vec::new();
        let mut push = |b: &[u8], valid: bool| {
            dat.push(u8::from(valid));
            dat.extend_from_slice(&(b.len() as u32).to_le_bytes());
            dat.extend_from_slice(b);
        };
        for &i in members {
            let mut seed =
                0x9e37_79b9_7f4a_7c15u64 ^ (i as u64).wrapping_mul(0x2545_f491_4f6c_dd1d);
            let mut rnd = move |m: usize| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                (seed % m.max(1) as u64) as usize
            };
            for (_, b) in &all[i].instances {
                let Ok(doc) = registry::parse(b) else {
                    continue;
                };
                let orig = schema.is_valid(doc.root());
                push(b, orig);
                n_inst += 1;
                let toks = tokens(b);
                if toks.is_empty() {
                    continue;
                }
                for _ in 0..per {
                    let m = mutant(b, &toks, &mut rnd);
                    let Ok(doc) = registry::parse(&m) else {
                        continue;
                    };
                    let v = schema.is_valid(doc.root());
                    push(&m, v);
                    n_mut += 1;
                    flips += usize::from(v != orig);
                }
            }
        }
        mutants += n_mut;
        std::fs::write(out.join("inst").join(format!("m{k}.dat")), dat).unwrap();
        let _ = write!(index, "m{k}\t{}\t{n_inst}\t{n_mut}", ids.join(" "));
        for (j, d) in designs.iter().enumerate() {
            let g = Generator::new(&reg, root).dialect(dialect(case));
            let t = Instant::now();
            let r = rt::emit_with(&g, design(d));
            let ms = t.elapsed().as_secs_f64() * 1e3;
            match r {
                Ok(rust) => {
                    let head = rust
                        .lines()
                        .find_map(|l| l.strip_prefix("// verdict: "))
                        .unwrap_or("?")
                        .to_string();
                    std::fs::write(out.join(d).join(format!("m{k}.rs")), rust).unwrap();
                    written[j].push((k, !head.starts_with("the runtime's")));
                    let _ = write!(index, "\t{ms:.1}\t{head}");
                }
                Err(e) => {
                    let _ = write!(index, "\t{ms:.1}\tgenerator: {e}");
                }
            }
        }
        index.push('\n');
    }
    std::fs::write(out.join("index.tsv"), index).unwrap();
    for (j, d) in designs.iter().enumerate() {
        package(&out, d, lib, &written[j]);
    }
    println!(
        "{} cases, {} distinct schemas, {mutants} mutants ({flips} change the runtime's verdict), written: {}",
        all.len(),
        schemas.len(),
        designs
            .iter()
            .zip(&written)
            .map(|(d, w)| format!("{d} {}", w.len()))
            .collect::<Vec<_>>()
            .join(", ")
    );
}

/// The package that compiles design `d`'s modules and checks them.
fn package(out: &Path, d: &str, lib: &str, ks: &[(usize, bool)]) {
    let dir = out.join(d);
    let pkg = dir.join("pkg");
    std::fs::write(
        pkg.join("Cargo.toml"),
        format!(
            "[workspace]\n\n[package]\nname = \"cg-check-{d}\"\nversion = \"0.0.0\"\nedition = \"2024\"\npublish = false\n\n[dependencies]\njson-schema-check = {{ path = \"{lib}\" }}\n\n[profile.release]\npanic = \"abort\"\n"
        ),
    )
    .unwrap();
    let mut s = String::from("//! Written by cg-sets.\n\n");
    for (k, _) in ks {
        let _ = writeln!(
            s,
            "#[path = \"{}\"]\nmod m{k};",
            dir.join(format!("m{k}.rs")).display()
        );
    }
    s.push_str("\ntype Check = (usize, for<'a> fn(json_schema_check::codegen::rt::Value<'a>) -> bool, fn() -> usize);\n\nstatic MODULES: &[Check] = &[\n");
    for &(k, generated) in ks {
        let hits = if generated {
            format!("|| m{k}::schema::NEAR_HITS.load(std::sync::atomic::Ordering::Relaxed)")
        } else {
            "|| 0".to_string()
        };
        let _ = writeln!(
            s,
            "    ({k}, |v| m{k}::schema::Validator::new().is_valid(v), {hits}),"
        );
    }
    let _ = write!(
        s,
        "];\n\nconst INST: &str = {:?};\n\n{}",
        out.join("inst").display().to_string(),
        RUNNER
    );
    std::fs::write(pkg.join("src/main.rs"), s).unwrap();
}

const RUNNER: &str = r##"fn main() {
    std::thread::Builder::new()
        .stack_size(512 << 20)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}

fn run() {
    let (mut total, mut differ, mut near) = (0usize, 0usize, 0usize);
    for &(k, f, hits) in MODULES {
        let dat = std::fs::read(format!("{INST}/m{k}.dat")).unwrap();
        let (mut i, mut n, mut bad) = (0usize, 0usize, 0usize);
        while i < dat.len() {
            let want = dat[i] == 1;
            let len = u32::from_le_bytes(dat[i + 1..i + 5].try_into().unwrap()) as usize;
            let b = &dat[i + 5..i + 5 + len];
            i += 5 + len;
            let doc = json_schema_check::registry::parse(b).unwrap();
            n += 1;
            let got = f(doc.root());
            if got != want {
                bad += 1;
                if bad <= 3 {
                    let s: String = String::from_utf8_lossy(b).chars().take(400).collect();
                    println!("DIFFER m{k}: runtime {want}, generated {got}: {s}");
                }
            }
        }
        let h = hits();
        println!("m{k} instances {n} differ {bad} near {h}");
        total += n;
        differ += bad;
        near += h;
    }
    println!("# {} modules, {total} instances and mutants, {differ} differ, {near} handed to the runtime near the bound", MODULES.len());
    if differ > 0 {
        std::process::exit(1);
    }
}
"##;

/// A value's span in a JSON text and whether it is a member's name.
struct Tok {
    start: usize,
    end: usize,
    /// `"` a string, `n` a number, `l` a literal, `{` or `[` a container.
    kind: u8,
    name: bool,
}

/// Every value of a JSON text, with its span (containers matched).
fn tokens(b: &[u8]) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        match c {
            b'"' => {
                let s = i;
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
                i += 1;
                let mut j = i;
                while j < b.len() && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                let name = j < b.len() && b[j] == b':';
                out.push(Tok {
                    start: s,
                    end: i.min(b.len()),
                    kind: b'"',
                    name,
                });
            }
            b'-' | b'0'..=b'9' => {
                let s = i;
                while i < b.len() && matches!(b[i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')
                {
                    i += 1;
                }
                out.push(Tok {
                    start: s,
                    end: i,
                    kind: b'n',
                    name: false,
                });
            }
            b't' | b'f' | b'n' => {
                let s = i;
                while i < b.len() && b[i].is_ascii_alphabetic() {
                    i += 1;
                }
                out.push(Tok {
                    start: s,
                    end: i,
                    kind: b'l',
                    name: false,
                });
            }
            b'{' | b'[' => {
                open.push(out.len());
                out.push(Tok {
                    start: i,
                    end: i,
                    kind: c,
                    name: false,
                });
                i += 1;
            }
            b'}' | b']' => {
                if let Some(t) = open.pop() {
                    out[t].end = i + 1;
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    out
}

/// One mutant of a JSON text.
fn mutant(b: &[u8], toks: &[Tok], rnd: &mut impl FnMut(usize) -> usize) -> Vec<u8> {
    const LIT: [&str; 16] = [
        "null",
        "true",
        "false",
        "0",
        "-1",
        "1.5",
        "2",
        "1e400",
        "\"\"",
        "\"x\"",
        "\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"",
        "[]",
        "{}",
        "[1,\"a\",null]",
        "{\"a\":1}",
        "-0.0001",
    ];
    let t = &toks[rnd(toks.len())];
    let text = |t: &Tok| String::from_utf8_lossy(&b[t.start..t.end]).into_owned();
    let new: String = if t.name {
        match rnd(3) {
            0 => "\"x\"".into(),
            1 => text(&toks[rnd(toks.len())]),
            _ => format!("\"{}_\"", text(t).trim_matches('"')),
        }
    } else {
        match (t.kind, rnd(4)) {
            (b'n', 0) => format!("{}1", text(t)),
            (b'n', 1) => format!("-{}", text(t).trim_start_matches('-')),
            (b'n', 2) => format!("{}.5", text(t).split(['.', 'e', 'E']).next().unwrap_or("0")),
            (b'"', 0) => format!("\"{}z\"", text(t).trim_matches('"')),
            (b'"', 1) => format!(
                "\"{}\"",
                text(t)
                    .trim_matches('"')
                    .chars()
                    .skip(1)
                    .collect::<String>()
            ),
            (_, 3) => {
                let o = &toks[rnd(toks.len())];
                if o.name {
                    LIT[rnd(LIT.len())].into()
                } else {
                    text(o)
                }
            }
            _ => LIT[rnd(LIT.len())].into(),
        }
    };
    let mut m = Vec::with_capacity(b.len() + new.len());
    m.extend_from_slice(&b[..t.start]);
    m.extend_from_slice(new.as_bytes());
    m.extend_from_slice(&b[t.end..]);
    m
}
