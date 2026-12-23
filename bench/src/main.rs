//! The benchmark harness: json-schema-check against the Rust `jsonschema`
//! crate, on draft 2020-12 (PLAN.md, stage 3; bench/README.md).
//!
//!   jsc-bench check <data-dir> <set>...        compile every case on every side and
//!                                              compare every verdict
//!   jsc-bench run <side> <data-dir> <set>...   time every agreeing case on one side
//!   jsc-bench ab <side> <data-dir> <set>...    the same, the scored rows alone
//!                                              (validate and total: an A/B
//!                                              outside a goal table)
//!   jsc-bench gen <data-dir> <out-dir> <set>...  write the `jsm` side's schemas (src/jsm.rs)
//!
//! Sides: `jsc` (json-schema-check), `js` (jsonschema as its defaults
//! configure it), `jsfast` (jsonschema in its fastest runtime
//! configuration) and `jsm` (jsonschema's compile-time validators, in a
//! harness built with `--features macros`; src/jsm.rs). On all of them,
//! draft 2020-12 is set explicitly, `format` is not asserted, and no
//! reference is retrieved: the documents a schema refers to are loaded from
//! disk, under the URIs it names, before it is compiled.
//!
//! `run` checks every case the way `check` does first, and times only the
//! cases where `jsc`, `js` and `jsfast` compile the schema and give every
//! instance the same verdict (`jsfast` may fail to compile a pattern the
//! others accept; it then has no rows for that case, and `jsm` likewise
//! where it has no validator or disagrees). One side per process, so that
//! the sides' timings never share a heap: bench/run.sh interleaves the
//! processes.

mod cases;
mod jsm;
mod timing;

use cases::{Case, CaseDraft, Expect};
use json_schema_check::registry::{self, DocId};
use json_schema_check::{Registry, Schema};
use jsonschema::{Draft, PatternOptions, Validator};
use serde_json::Value;
use smalti_json::Document;
use std::hint::black_box;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    Jsc,
    Js,
    JsFast,
    Jsm,
}

impl Side {
    fn name(self) -> &'static str {
        match self {
            Side::Jsc => "jsc",
            Side::Js => "js",
            Side::JsFast => "jsfast",
            Side::Jsm => "jsm",
        }
    }
}

/// json-schema-check: a registry holding the metaschemas, the documents the
/// schema refers to and the schema itself.
fn jsc_registry(case: &Case) -> Result<(Registry, DocId), String> {
    let mut reg = Registry::new();
    for (uri, bytes) in &case.resources {
        reg.add(uri, bytes).map_err(|e| format!("{uri}: {e}"))?;
    }
    let root = reg
        .add(&case.uri, &case.schema)
        .map_err(|e| e.to_string())?;
    Ok((reg, root))
}

/// The dialect json-schema-check reads a case's schema without `$schema`
/// as: the case's draft.
fn jsc_dialect(case: &Case) -> &'static str {
    match case.draft {
        CaseDraft::D7 => registry::DRAFT_7,
        CaseDraft::D2019 => registry::DRAFT_2019_09,
        CaseDraft::D2020 => registry::DRAFT_2020_12,
    }
}

/// jsonschema: the options each configuration uses. Its defaults: the
/// `fancy-regex` engine for `pattern`, the schema checked against its
/// metaschema when built (it has no public switch for that). Its fastest:
/// the same with the `regex` engine, which it documents as the faster one
/// (and linear-time; it refuses lookaround and backreferences, which this
/// validator refuses too). Everything else is a default in both, but what
/// the comparison fixes: the case's draft, `format` not asserted, and in
/// draft 7 `contentMediaType` and `contentEncoding` not asserted either.
fn js_build(
    case: &Case,
    schema: &Value,
    resources: &[(String, Value)],
    fast: bool,
) -> Result<Validator, String> {
    let draft = match case.draft {
        CaseDraft::D7 => Draft::Draft7,
        CaseDraft::D2019 => Draft::Draft201909,
        CaseDraft::D2020 => Draft::Draft202012,
    };
    let registry = if resources.is_empty() {
        None
    } else {
        Some(
            jsonschema::Registry::new()
                .draft(draft)
                .extend(resources.iter().map(|(u, v)| (u.as_str(), v)))
                .map_err(|e| e.to_string())?
                .prepare()
                .map_err(|e| e.to_string())?,
        )
    };
    let mut opts = jsonschema::options()
        .with_draft(draft)
        .should_validate_formats(false)
        .offline()
        .with_base_uri(case.uri.clone());
    if fast {
        opts = opts.with_pattern_options(PatternOptions::regex());
    }
    if case.draft == CaseDraft::D7 {
        // Draft 7 lets a validator assert `contentMediaType` and
        // `contentEncoding`; jsonschema does by default (its known media
        // type and encodings), json-schema-check never (its scope): turned
        // off here, as `format` is. In 2019-09 and 2020-12 both sides keep
        // them as annotations.
        opts = opts.without_content_media_type_support("application/json");
        for e in ["base64", "base64url", "base32", "base32hex", "base16"] {
            opts = opts.without_content_encoding_support(e);
        }
    }
    if let Some(r) = &registry {
        opts = opts.with_registry(r);
    }
    opts.build(schema).map_err(|e| e.to_string())
}

fn js_parse(bytes: &[u8]) -> Result<Value, String> {
    serde_json::from_slice(bytes).map_err(|e| e.to_string())
}

fn js_resources(case: &Case) -> Result<Vec<(String, Value)>, String> {
    case.resources
        .iter()
        .map(|(u, b)| js_parse(b).map(|v| (u.clone(), v)))
        .collect()
}

/// What `check` finds for a case.
struct Verdicts {
    /// Why the case is not timed, if it is not.
    skip: Option<String>,
    /// Why `jsfast` has no rows for it, if it has none.
    fast_skip: Option<String>,
    /// Why `jsm` has no rows for it, if it has none (in a harness built
    /// with `--features macros`).
    jsm_skip: Option<String>,
    valid: usize,
    expect_mismatch: Vec<usize>,
    errors: [usize; 4],
}

fn check_case(case: &Case) -> Verdicts {
    let mut v = Verdicts {
        skip: None,
        fast_skip: None,
        jsm_skip: None,
        valid: 0,
        expect_mismatch: Vec::new(),
        errors: [0; 4],
    };
    let docs: Result<Vec<Document>, String> = case
        .instances
        .iter()
        .enumerate()
        .map(|(i, (_, b))| {
            registry::parse(b).map_err(|e| format!("instance {i} does not parse for jsc: {e}"))
        })
        .collect();
    let vals: Result<Vec<Value>, String> = case
        .instances
        .iter()
        .enumerate()
        .map(|(i, (_, b))| {
            js_parse(b).map_err(|e| format!("instance {i} does not parse for js: {e}"))
        })
        .collect();
    let (docs, vals) = match (docs, vals) {
        (Ok(d), Ok(v)) => (d, v),
        (Err(e), _) | (_, Err(e)) => {
            v.skip = Some(e);
            return v;
        }
    };
    let (reg, root) = match jsc_registry(case) {
        Ok(r) => r,
        Err(e) => {
            v.skip = Some(format!("jsc cannot load the schema: {e}"));
            return v;
        }
    };
    let schema = match Schema::compile_as(&reg, root, jsc_dialect(case)) {
        Ok(s) => s,
        Err(e) => {
            v.skip = Some(format!("jsc cannot compile: {e}"));
            return v;
        }
    };
    let (sval, res) = match (js_parse(&case.schema), js_resources(case)) {
        (Ok(s), Ok(r)) => (s, r),
        (Err(e), _) | (_, Err(e)) => {
            v.skip = Some(format!("js cannot parse the schema: {e}"));
            return v;
        }
    };
    let js = match js_build(case, &sval, &res, false) {
        Ok(x) => x,
        Err(e) => {
            v.skip = Some(format!("js cannot compile: {}", one_line(&e)));
            return v;
        }
    };
    let fast = match js_build(case, &sval, &res, true) {
        Ok(x) => Some(x),
        Err(e) => {
            v.fast_skip = Some(format!("jsfast cannot compile: {}", one_line(&e)));
            None
        }
    };
    let mut disagree = Vec::new();
    let (mut jsm_disagree, mut jsm_missing) = (Vec::new(), false);
    for (i, ((exp, _), (d, val))) in case
        .instances
        .iter()
        .zip(docs.iter().zip(&vals))
        .enumerate()
    {
        let a = schema.is_valid(d.root());
        let out = schema.validate(d.root());
        let b = js.is_valid(val);
        let c = js.validate(val).is_ok();
        let n_js = js.iter_errors(val).count();
        v.errors[0] += out.errors.len();
        v.errors[1] += n_js;
        let mut all = vec![a, out.valid, b, c, n_js == 0];
        if let Some(f) = &fast {
            let n_f = f.iter_errors(val).count();
            v.errors[2] += n_f;
            all.extend([f.is_valid(val), f.validate(val).is_ok(), n_f == 0]);
        }
        // `jsm` is a column, not the yardstick: it is compared with `jsc`,
        // and a difference costs it its own rows only.
        match jsm::verdicts(&case.id, val) {
            Some((ok, n)) => {
                v.errors[3] += n;
                if ok != a || (n == 0) != a {
                    jsm_disagree.push(format!(
                        "instance {i}: jsc {a}, jsm is_valid={ok} iter_errors={n}"
                    ));
                }
            }
            None => jsm_missing = true,
        }
        if all.iter().any(|&x| x != a) {
            disagree.push(format!(
                "instance {i}: jsc is_valid={a} validate={}; js is_valid={b} validate={c} iter_errors={n_js}{}",
                out.valid,
                fast.as_ref()
                    .map_or(String::new(), |f| format!("; jsfast is_valid={}", f.is_valid(val)))
            ));
            continue;
        }
        if a {
            v.valid += 1;
        }
        let want = match exp {
            Expect::Valid => Some(true),
            Expect::Invalid => Some(false),
            Expect::Unknown => None,
        };
        if want.is_some_and(|w| w != a) {
            v.expect_mismatch.push(i);
        }
    }
    if !disagree.is_empty() {
        v.skip = Some(format!("VERDICTS DIFFER: {}", disagree.join(" | ")));
    }
    if cfg!(feature = "macros") {
        if jsm_missing {
            v.jsm_skip = Some("jsm: no compile-time validator for this case".to_string());
        } else if !jsm_disagree.is_empty() {
            v.jsm_skip = Some(format!(
                "jsm: VERDICTS DIFFER: {}",
                jsm_disagree.join(" | ")
            ));
        }
    }
    v
}

fn one_line(s: &str) -> String {
    let s = s.replace('\n', " ");
    match s.char_indices().nth(200) {
        Some((i, _)) => format!("{}...", &s[..i]),
        None => s,
    }
}

fn load_sets(data: &Path, sets: &[String]) -> Vec<(String, Case)> {
    let mut out = Vec::new();
    for s in sets {
        let name = Path::new(s)
            .file_stem()
            .and_then(|x| x.to_str())
            .unwrap_or("set")
            .to_string();
        for c in cases::load(Path::new(s), data) {
            out.push((name.clone(), c));
        }
    }
    out
}

fn cmd_check(data: &Path, sets: &[String]) {
    let all = load_sets(data, sets);
    let (mut timed, mut skipped, mut jsm_skipped) = (0, 0, 0);
    for (set, case) in &all {
        let v = check_case(case);
        let n = case.instances.len();
        let status = match &v.skip {
            Some(why) => {
                skipped += 1;
                format!("SKIP {why}")
            }
            None => {
                timed += 1;
                "ok".to_string()
            }
        };
        println!(
            "case {set} {} n={n} bytes={} valid={}/{n} errors jsc={} js={} jsfast={}{} expect={} {}{}{}",
            case.id,
            case.bytes(),
            v.valid,
            v.errors[0],
            v.errors[1],
            v.errors[2],
            if cfg!(feature = "macros") {
                format!(" jsm={}", v.errors[3])
            } else {
                String::new()
            },
            if v.expect_mismatch.is_empty() {
                "ok".to_string()
            } else {
                format!("MISMATCH{:?}", v.expect_mismatch)
            },
            status,
            v.fast_skip.map_or(String::new(), |f| format!(" ({f})")),
            v.jsm_skip.as_ref().map_or(String::new(), |f| format!(" ({f})")),
        );
        if v.skip.is_none() && v.jsm_skip.is_some() {
            jsm_skipped += 1;
        }
    }
    println!("# {timed} cases agree and are timed, {skipped} are not");
    if cfg!(feature = "macros") {
        println!("# jsm: {jsm_skipped} of the timed cases have no jsm rows");
    }
}

fn row(set: &str, case: &Case, phase: &str, mode: &str, side: Side, st: &timing::Stats) {
    let (line, dist) = st.summary();
    println!(
        "row {set} {} {phase} {mode} {} inst={} bytes={} {line} dist={dist}",
        case.id,
        side.name(),
        case.instances.len(),
        case.bytes()
    );
}

/// Which rows a process times: every one, or the scored ones alone
/// (validate and total), which an A/B outside a goal table times
/// (bench/README.md, "Sessions"; PLAN.md, Decisions, 2026-11-07).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Rows {
    All,
    Scored,
}

fn run_jsc(set: &str, case: &Case, rows: Rows) {
    let side = Side::Jsc;
    let n = case.instances.len();
    if rows == Rows::All {
        let st = timing::time(|| {
            let (reg, root) = jsc_registry(case).expect("loads");
            let s = Schema::compile_as(&reg, root, jsc_dialect(case)).expect("compiles");
            s.node_count() as u64
        });
        row(set, case, "compile", "-", side, &st);
    }
    // Instances are parsed with smalti-json's defaults, which give every
    // number's exact value (PLAN.md, stage 1).
    let (reg, root) = jsc_registry(case).expect("loads");
    let schema = Schema::compile_as(&reg, root, jsc_dialect(case)).expect("compiles");
    if rows == Rows::All {
        let st = timing::time_keep(n, |keep: &mut Vec<Document>| {
            for (_, b) in &case.instances {
                keep.push(registry::parse(black_box(b)).expect("parses"));
            }
            n as u64
        });
        row(set, case, "parse", "-", side, &st);
    }
    let docs: Vec<Document> = case
        .instances
        .iter()
        .map(|(_, b)| registry::parse(b).expect("parses"))
        .collect();
    let st = timing::time(|| {
        docs.iter()
            .filter(|d| schema.is_valid(black_box(d).root()))
            .count() as u64
    });
    row(set, case, "validate", "verdict", side, &st);
    let st = timing::time(|| {
        docs.iter()
            .map(|d| schema.validate(black_box(d).root()).errors.len() as u64)
            .sum()
    });
    row(set, case, "validate", "errors", side, &st);
    let st = timing::time_keep(n, |keep: &mut Vec<Document>| {
        let mut ok = 0;
        for (_, b) in &case.instances {
            let d = registry::parse(black_box(b)).expect("parses");
            ok += schema.is_valid(d.root()) as u64;
            keep.push(d);
        }
        ok
    });
    row(set, case, "total", "verdict", side, &st);
    let st = timing::time_keep(n, |keep: &mut Vec<Document>| {
        let mut errs = 0;
        for (_, b) in &case.instances {
            let d = registry::parse(black_box(b)).expect("parses");
            errs += schema.validate(d.root()).errors.len() as u64;
            keep.push(d);
        }
        errs
    });
    row(set, case, "total", "errors", side, &st);
}

fn run_js(set: &str, case: &Case, side: Side, rows: Rows) {
    let fast = side == Side::JsFast;
    let n = case.instances.len();
    if rows == Rows::All {
        let st = timing::time(|| {
            let s = js_parse(black_box(&case.schema)).expect("parses");
            let res = js_resources(case).expect("parse");
            let v = js_build(case, &s, &res, fast).expect("compiles");
            black_box(&v);
            1
        });
        row(set, case, "compile", "-", side, &st);
        let st = timing::time_keep(n, |keep: &mut Vec<Value>| {
            for (_, b) in &case.instances {
                keep.push(js_parse(black_box(b)).expect("parses"));
            }
            n as u64
        });
        row(set, case, "parse", "-", side, &st);
    }
    let s = js_parse(&case.schema).expect("parses");
    let res = js_resources(case).expect("parse");
    let v = js_build(case, &s, &res, fast).expect("compiles");
    let vals: Vec<Value> = case
        .instances
        .iter()
        .map(|(_, b)| js_parse(b).expect("parses"))
        .collect();
    let st = timing::time(|| vals.iter().filter(|x| v.is_valid(black_box(x))).count() as u64);
    row(set, case, "validate", "verdict", side, &st);
    let st = timing::time(|| {
        vals.iter()
            .map(|x| v.iter_errors(black_box(x)).count() as u64)
            .sum()
    });
    row(set, case, "validate", "errors", side, &st);
    let st = timing::time_keep(n, |keep: &mut Vec<Value>| {
        let mut ok = 0;
        for (_, b) in &case.instances {
            let x = js_parse(black_box(b)).expect("parses");
            ok += v.is_valid(&x) as u64;
            keep.push(x);
        }
        ok
    });
    row(set, case, "total", "verdict", side, &st);
    let st = timing::time_keep(n, |keep: &mut Vec<Value>| {
        let mut errs = 0;
        for (_, b) in &case.instances {
            let x = js_parse(black_box(b)).expect("parses");
            errs += v.iter_errors(&x).count() as u64;
            keep.push(x);
        }
        errs
    });
    row(set, case, "total", "errors", side, &st);
}

fn cmd_run(side: Side, data: &Path, sets: &[String], only: Option<&str>, rows: Rows) {
    let all = load_sets(data, sets);
    println!(
        "# jsc-bench {} side={} samples={} warmup={} target={:?}",
        if rows == Rows::All { "run" } else { "ab" },
        side.name(),
        timing::SAMPLES,
        timing::WARMUP,
        timing::TARGET
    );
    if side == Side::Jsc && rows == Rows::All {
        let st = timing::time(|| Registry::new().len() as u64);
        let (line, dist) = st.summary();
        println!("note jsc Registry::new() alone (in every jsc compile row): {line} dist={dist}");
    }
    for (set, case) in &all {
        if only.is_some_and(|o| !case.id.contains(o)) {
            continue;
        }
        let v = check_case(case);
        if let Some(why) = &v.skip {
            println!("skip {set} {} {why}", case.id);
            continue;
        }
        match side {
            Side::Jsc => run_jsc(set, case, rows),
            Side::JsFast if v.fast_skip.is_some() => {
                println!(
                    "skip {set} {} {}",
                    case.id,
                    v.fast_skip.as_deref().unwrap_or("")
                );
            }
            Side::Jsm => match &v.jsm_skip {
                Some(why) => println!("skip {set} {} {why}", case.id),
                None => {
                    jsm::run(set, case, rows == Rows::All);
                }
            },
            _ => run_js(set, case, side, rows),
        }
    }
}

fn usage() -> ! {
    eprintln!(
        "usage: jsc-bench check <data-dir> <set>...\n       \
         jsc-bench run <jsc|js|jsfast|jsm> <data-dir> <set>...  \
         (JSC_BENCH_ONLY=<substring> limits the cases)\n       \
         jsc-bench ab <jsc|js|jsfast|jsm> <data-dir> <set>...   (the scored rows alone)"
    );
    std::process::exit(2);
}

fn main() {
    #[cfg(feature = "codegen")]
    jscg::main(); // its own commands, else the rest here
    let args: Vec<String> = std::env::args().skip(1).collect();
    let child = std::thread::Builder::new()
        .stack_size(256 << 20) // validation recurses: as the CLI and the tests do
        .spawn(move || match args.first().map(String::as_str) {
            Some("gen") if args.len() >= 4 => jsm::gen(Path::new(&args[1]), &args[2], &args[3..]),
            Some("check") if args.len() >= 3 => cmd_check(Path::new(&args[1]), &args[2..]),
            Some(cmd @ ("run" | "ab")) if args.len() >= 4 => {
                let rows = if cmd == "run" {
                    Rows::All
                } else {
                    Rows::Scored
                };
                let side = match args[1].as_str() {
                    "jsc" => Side::Jsc,
                    "js" => Side::Js,
                    "jsfast" => Side::JsFast,
                    "jsm" => Side::Jsm,
                    _ => usage(),
                };
                let only = std::env::var("JSC_BENCH_ONLY").ok();
                cmd_run(side, Path::new(&args[2]), &args[3..], only.as_deref(), rows);
            }
            _ => usage(),
        })
        .expect("spawns");
    if child.join().is_err() {
        std::process::exit(1);
    }
}

#[cfg(feature = "codegen")]
mod generated;
#[cfg(feature = "codegen")]
mod jscg;
