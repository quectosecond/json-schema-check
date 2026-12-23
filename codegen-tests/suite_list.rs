// The JSON-Schema-Test-Suite's groups, as the validator's own suite
// harness runs them (`tests/suite.rs` at the root): drafts 2020-12,
// 2019-09 and 7, their `optional/` files in scope, each group's schema
// under `SCHEMA_URI` with the draft as its default dialect, and the suite's
// `remotes/` under `http://localhost:1234/` for a schema that names them.
// Included by `build.rs`, which writes a module per group, and by
// `tests/suite.rs`, which runs them, so that both walk the groups in one
// order. The suite is `../data/suite` (`tools/fetch_suite.sh`); without it
// there is no group.

use std::path::{Path, PathBuf};

use json_schema_check::Registry;
use json_schema_check::codegen::rt::{DocId, Document, Value};
use json_schema_check::registry::{DRAFT_2019_09, DRAFT_2020_12, DRAFT_7};

/// Each draft: its directory, its dialect, and the optional files it does
/// not run.
#[allow(dead_code)]
const SUITE_DRAFTS: &[(&str, &str, &[&str])] = &[
    ("draft2020-12", DRAFT_2020_12, &["format-assertion.json"]),
    ("draft2019-09", DRAFT_2019_09, &[]),
    ("draft7", DRAFT_7, &["content.json"]),
];

/// The retrieval URI the group schemas are loaded under.
const SCHEMA_URI: &str = "https://json-schema-check.invalid/schema.json";

#[allow(dead_code)]
fn suite_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/suite")
}

/// The files of one draft that are run, in order.
#[allow(dead_code)]
fn suite_files(dir: &Path, out_of_scope: &[&str]) -> Vec<(String, PathBuf)> {
    let mut files = Vec::new();
    for (prefix, d) in [("", dir.to_path_buf()), ("optional/", dir.join("optional"))] {
        let mut v: Vec<_> = std::fs::read_dir(&d)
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

/// Each run file, parsed as the suite harness parses it (every number's
/// literal kept): the draft's index, the file's name, its document.
#[allow(dead_code)]
fn suite_documents() -> Vec<(usize, String, Document)> {
    let dir = suite_dir();
    if !dir.join("tests").is_dir() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (k, (draft, _, out_of_scope)) in SUITE_DRAFTS.iter().enumerate() {
        for (name, path) in suite_files(&dir.join("tests").join(draft), out_of_scope) {
            let doc = json_schema_check::registry::parse_with(
                &std::fs::read(path).unwrap(),
                &json_schema_check::registry::parse_options().keep_number_text(true),
            )
            .unwrap();
            out.push((k, name, doc));
        }
    }
    out
}

fn add_remotes(reg: &mut Registry, dir: &Path, rel: &str) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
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
            add_remotes(reg, &p, &rel);
        } else if rel.ends_with(".json") {
            reg.add(
                &format!("http://localhost:1234/{rel}"),
                &std::fs::read(&p).unwrap(),
            )
            .unwrap_or_else(|e| panic!("remote {rel}: {e}"));
        }
    }
}

/// A group's registry and root: the bundled metaschemas, the remotes if
/// its schema names them, and the schema as written.
#[allow(dead_code)]
fn suite_registry(group: Value<'_>) -> (Registry, DocId) {
    let text = group.get("schema").to_json_bytes();
    let mut reg = Registry::new();
    if text.windows(14).any(|w| w == b"localhost:1234") {
        add_remotes(&mut reg, &suite_dir().join("remotes"), "");
    }
    let root = reg.add(SCHEMA_URI, &text).unwrap();
    (reg, root)
}
