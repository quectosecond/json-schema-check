//! The official JSON-Schema-Test-Suite, drafts 2020-12, 2019-09 and 7, as
//! the oracle.
//!
//! Reads `data/suite/` (fetched by `tools/fetch_suite.sh`; the test is
//! skipped with a message when it is absent). Runs every file of
//! `tests/draft2020-12/`, `tests/draft2019-09/` and `tests/draft7/` and
//! those of their `optional/` that are in scope, each test schema compiled
//! with its draft as the default dialect (`Schema::compile_as`), with the
//! suite's `remotes/` loaded under `http://localhost:1234/` as its README
//! asks (loaded from disk; nothing is fetched).
//!
//! Prints pass, fail and skip counts per draft and file (`cargo test
//! --test suite -- --nocapture`), and fails if any case outside the
//! draft's skip list fails (`tests/suite/skips.txt` for 2020-12,
//! `skips-draft2019-09.txt`, `skips-draft7.txt`), or if a skip entry no
//! longer matches a failing case.
//!
//! Out of scope, not run: `optional/format/` (format is an annotation
//! here, not an assertion), 2020-12's `optional/format-assertion.json`
//! (the format-assertion vocabulary), draft 7's `optional/content.json`
//! (`contentMediaType` and `contentEncoding` asserted; content keywords
//! are annotations here).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use json_schema_check::registry::{DRAFT_2019_09, DRAFT_2020_12, DRAFT_7};
use json_schema_check::{Registry, Schema};

/// Each draft: its directory, its dialect, its skip list and the optional
/// files it does not run.
const DRAFTS: &[(&str, &str, &str, &[&str])] = &[
    (
        "draft2020-12",
        DRAFT_2020_12,
        "skips.txt",
        &["format-assertion.json"],
    ),
    ("draft2019-09", DRAFT_2019_09, "skips-draft2019-09.txt", &[]),
    ("draft7", DRAFT_7, "skips-draft7.txt", &["content.json"]),
];

/// The retrieval URI the test schemas are loaded under.
const SCHEMA_URI: &str = "https://json-schema-check.invalid/schema.json";

fn suite_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data/suite")
}

struct Skip {
    file: String,
    group: String,
    test: String,
    reason: String,
    used: bool,
}

fn load_skips(name: &str) -> Vec<Skip> {
    let text = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/suite")
            .join(name),
    )
    .unwrap_or_else(|e| panic!("tests/suite/{name}: {e}"));
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            assert_eq!(f.len(), 4, "{name}: four tab-separated fields: {l:?}");
            Skip {
                file: f[0].into(),
                group: f[1].into(),
                test: f[2].into(),
                reason: f[3].into(),
                used: false,
            }
        })
        .collect()
}

fn load_remotes(reg: &mut Registry, dir: &Path, rel: &str) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for p in entries {
        let name = p.file_name().unwrap().to_str().unwrap().to_string();
        let rel = if rel.is_empty() {
            name
        } else {
            format!("{rel}/{name}")
        };
        if p.is_dir() {
            load_remotes(reg, &p, &rel);
        } else if rel.ends_with(".json") {
            reg.add(
                &format!("http://localhost:1234/{rel}"),
                &fs::read(&p).unwrap(),
            )
            .unwrap_or_else(|e| panic!("remote {rel}: {e}"));
        }
    }
}

#[derive(Default, Clone, Copy)]
struct Counts {
    pass: usize,
    fail: usize,
    skip: usize,
}

/// The files of one draft that are run.
fn files_of(dir: &Path, out_of_scope: &[&str]) -> Vec<(String, PathBuf)> {
    let mut files = Vec::new();
    for (prefix, d) in [("", dir.to_path_buf()), ("optional/", dir.join("optional"))] {
        let mut v: Vec<_> = fs::read_dir(&d)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        v.sort();
        for p in v {
            let name = p.file_name().unwrap().to_str().unwrap().to_string();
            if p.is_file()
                && name.ends_with(".json")
                && !(prefix == "optional/" && out_of_scope.contains(&name.as_str()))
            {
                files.push((format!("{prefix}{name}"), p));
            }
        }
    }
    files
}

/// Runs one draft's files; returns its unexpected results.
fn run_draft(
    base: &Registry,
    dir: &Path,
    draft: &str,
    dialect: &str,
    skips: &str,
    out_of_scope: &[&str],
) -> Vec<String> {
    let mut skips = load_skips(skips);
    let files = files_of(&dir.join("tests").join(draft), out_of_scope);

    // Every test schema written for the draft must itself be valid against
    // its metaschema: a second oracle, and the heaviest user of
    // `$dynamicRef` (and of 2019-09's `$recursiveRef`).
    let meta = Schema::compile_uri(base, dialect).unwrap();
    let mut meta_checked = 0;
    let mut table: BTreeMap<String, Counts> = BTreeMap::new();
    let mut unexpected = Vec::new();
    for (name, path) in &files {
        // Every number with its literal (`keep_number_text`), so that each
        // schema is written out as written; each instance is validated as
        // smalti-json's defaults parse it, and checked against its literals.
        let bytes = fs::read(path).unwrap();
        let doc = json_schema_check::registry::parse_with(
            &bytes,
            &json_schema_check::registry::parse_options().keep_number_text(true),
        )
        .unwrap();
        let counts = table.entry(name.clone()).or_default();
        for group in doc.root().array_iter() {
            let gdesc = group.get("description").as_str().unwrap();
            let sv = group.get("schema");
            let own = sv.get("$schema").as_str();
            if own.is_none_or(|d| d.trim_end_matches('#') == dialect) {
                meta_checked += 1;
                let out = meta.validate(sv);
                if !out.valid {
                    let e = &out.errors[0];
                    unexpected.push(format!(
                        "{draft}/{name}: {gdesc}: schema invalid against the metaschema: {} at {:?}",
                        e.message(),
                        e.instance_location()
                    ));
                }
            }
            let mut reg = base.clone();
            let root = reg
                .add(SCHEMA_URI, &group.get("schema").to_json_bytes())
                .unwrap();
            let compiled = Schema::compile_as(&reg, root, dialect);
            for test in group.get("tests").array_iter() {
                let tdesc = test.get("description").as_str().unwrap();
                let expected = test.get("valid").as_bool().unwrap();
                let outcome = match &compiled {
                    Ok(s) => {
                        let data = test.get("data");
                        let plain =
                            json_schema_check::registry::parse(&data.to_json_bytes()).unwrap();
                        let out = s.validate(plain.root());
                        // The quick path must agree with the full one, and
                        // the literals with smalti-json's defaults.
                        assert_eq!(
                            out.valid,
                            s.is_valid(plain.root()),
                            "{draft}/{name}: {gdesc}: {tdesc}"
                        );
                        assert_eq!(
                            out.valid,
                            s.is_valid(data),
                            "{draft}/{name}: {gdesc}: {tdesc}: with literals"
                        );
                        if out.valid == expected {
                            Ok(())
                        } else if out.valid {
                            Err("valid, expected invalid".to_string())
                        } else {
                            let e = &out.errors[0];
                            Err(format!(
                                "invalid, expected valid: {} at {:?}",
                                e.message(),
                                e.keyword_location()
                            ))
                        }
                    }
                    Err(e) => Err(format!("compile error: {e}")),
                };
                let skip = skips.iter_mut().find(|s| {
                    s.file == *name
                        && (s.group == "*" || s.group == gdesc)
                        && (s.test == "*" || s.test == tdesc)
                });
                match (outcome, skip) {
                    (Ok(()), Some(s)) if s.test == "*" => {
                        // A whole group or file skipped: its passing cases are skipped too.
                        s.used = true;
                        counts.skip += 1;
                    }
                    (Ok(()), Some(s)) => {
                        // A skip that passes anyway: listed, so the list stays honest.
                        unexpected.push(format!(
                            "{draft}/{name}: {gdesc}: {tdesc}: passes, but is listed as a skip ({})",
                            s.reason
                        ));
                        counts.pass += 1;
                    }
                    (Ok(()), None) => counts.pass += 1,
                    (Err(_), Some(s)) => {
                        s.used = true;
                        counts.skip += 1;
                    }
                    (Err(why), None) => {
                        counts.fail += 1;
                        unexpected.push(format!("{draft}/{name}: {gdesc}: {tdesc}: {why}"));
                    }
                }
            }
        }
    }

    let mut total = Counts::default();
    println!("\n{:<44} {:>5} {:>5} {:>5}", draft, "pass", "fail", "skip");
    for (name, c) in &table {
        println!("{name:<44} {:>5} {:>5} {:>5}", c.pass, c.fail, c.skip);
        total.pass += c.pass;
        total.fail += c.fail;
        total.skip += c.skip;
    }
    println!(
        "{:<44} {:>5} {:>5} {:>5}",
        format!("TOTAL {draft}"),
        total.pass,
        total.fail,
        total.skip
    );
    println!("{meta_checked} test schemas checked against the {draft} metaschema");
    println!("skipped, with reasons:");
    for s in &skips {
        println!("  {} / {} / {}: {}", s.file, s.group, s.test, s.reason);
    }
    for s in skips.iter().filter(|s| !s.used) {
        unexpected.push(format!(
            "{draft}: skip entry matches no failing case: {} / {} / {}",
            s.file, s.group, s.test
        ));
    }
    unexpected
}

fn run() {
    let dir = suite_dir();
    if !dir.join("tests/draft2020-12").is_dir() {
        eprintln!("suite: data/suite is missing; run tools/fetch_suite.sh first. Skipped.");
        return;
    }
    let mut base = Registry::new();
    load_remotes(&mut base, &dir.join("remotes"), "");
    let mut unexpected = Vec::new();
    for &(draft, dialect, skips, out_of_scope) in DRAFTS {
        unexpected.extend(run_draft(&base, &dir, draft, dialect, skips, out_of_scope));
    }
    if !unexpected.is_empty() {
        println!("\nunexpected:");
        for u in &unexpected {
            println!("  {u}");
        }
        panic!("{} unexpected results", unexpected.len());
    }
}

#[test]
fn json_schema_test_suite() {
    // Deep evaluation recursion; the default test thread stack is small.
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}
