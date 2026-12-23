// The standard output's test, of the runtime (`tests/output.rs`, which says
// what is checked) and of generated code (`codegen-tests/tests/reports.rs`).
// Included, so with no `//!`.

use std::fs;
use std::path::{Path, PathBuf};

use super::side::{json_files, suite_files, suite_registry, Side, Sides, Which, SCHEMA_URI};
use json_schema_check::codegen::rt::Value;
use json_schema_check::{Format, Options, Registry, Schema};

const OUTPUT_SCHEMA: &str = "https://json-schema.org/draft/2020-12/output/schema";

/// Output content tests not run, with the reason.
const SKIP: &[(&str, &str)] = &[(
    "readOnly.json",
    "meta-data annotations (readOnly) are not reported (AGENTS.md, Scope)",
)];
const OUT_OF_SCOPE: &[&str] = &["format-assertion.json", "cross-draft.json"];

/// The suite's output content tests: each file's name and path.
fn content_files(dir: &Path) -> Vec<(String, PathBuf)> {
    json_files(&dir.join("output-tests/draft2020-12/content"))
}

/// The content tests' schemas that are run: each one's file, its place in the
/// file, its URI and its text. Nothing without the suite.
#[allow(dead_code)]
pub fn content_schemas(dir: &Path) -> Vec<(String, usize, String, Vec<u8>)> {
    let mut out = Vec::new();
    if !dir.join("output-tests/draft2020-12").is_dir() {
        return out;
    }
    for (name, path) in content_files(dir) {
        if SKIP.iter().any(|(f, _)| *f == name) {
            continue;
        }
        let doc = json_schema_check::registry::parse(&fs::read(&path).unwrap()).unwrap();
        for (i, group) in doc.root().array_iter().enumerate() {
            let sv = group.get("schema");
            let id = sv.get("$id").as_str().unwrap_or(SCHEMA_URI);
            out.push((name.clone(), i, id.to_string(), sv.to_json_bytes()));
        }
    }
    out
}

fn written(s: &dyn Side, v: Value<'_>, format: Format, opts: Options) -> Vec<u8> {
    let mut out = Vec::new();
    s.validate_with(v, opts).write_standard(format, &mut out);
    out
}

/// `doc` validates against `schema`; the errors if not.
fn check(schema: &Schema<'_>, doc: &[u8]) -> Result<(), String> {
    let d = json_schema_check::registry::parse(doc).map_err(|e| format!("not JSON: {e}"))?;
    let out = schema.validate(d.root());
    if out.valid {
        return Ok(());
    }
    let errs: Vec<String> = out
        .errors
        .iter()
        .map(|e| format!("{} at {:?}", e.message(), e.instance_location()))
        .collect();
    Err(format!(
        "{} does not validate: {}",
        String::from_utf8_lossy(doc),
        errs.join("; ")
    ))
}

/// Writes and checks every output, the validators `sides`'. `dir` is the
/// suite's.
pub fn run(dir: &Path, sides: &dyn Sides) {
    let out_dir = dir.join("output-tests/draft2020-12");
    if !out_dir.is_dir() {
        eprintln!("output: data/suite is missing; run tools/fetch_suite.sh first. Skipped.");
        return;
    }
    let mut base = Registry::new();
    base.add(
        OUTPUT_SCHEMA,
        &fs::read(out_dir.join("output-schema.json")).unwrap(),
    )
    .unwrap();
    // Each form against its own definition: the schema's top level is an
    // `anyOf` that "flag" alone satisfies.
    let basic = Schema::compile_uri(&base, &format!("{OUTPUT_SCHEMA}#/$defs/basic")).unwrap();
    let flag = Schema::compile_uri(&base, &format!("{OUTPUT_SCHEMA}#/$defs/flag")).unwrap();
    // The check can fail: an invalid result without its errors is no
    // "basic" output.
    assert!(check(
        &basic,
        br#"{"valid":false,"keywordLocation":"","instanceLocation":""}"#
    )
    .is_err());
    assert!(check(&basic, br#"{"valid":false}"#).is_err());
    let mut failures = Vec::new();
    let (mut passed, mut skipped) = (0, 0);

    // The suite's output content tests.
    for (name, path) in content_files(dir) {
        let doc = json_schema_check::registry::parse(&fs::read(&path).unwrap()).unwrap();
        for (i, group) in doc.root().array_iter().enumerate() {
            let tests = group.get("tests");
            if SKIP.iter().any(|(f, _)| *f == name) {
                skipped += tests.len();
                continue;
            }
            let sv = group.get("schema");
            let mut reg = base.clone();
            let id = sv.get("$id").as_str().unwrap_or(SCHEMA_URI);
            let root = reg.add(id, &sv.to_json_bytes()).unwrap();
            let s = sides
                .side(Which::Content(&name, i), &reg, root, None)
                .unwrap();
            for test in tests.array_iter() {
                let what = format!(
                    "{name}: {}: {}",
                    group.get("description").as_str().unwrap(),
                    test.get("description").as_str().unwrap()
                );
                let basic = written(&*s, test.get("data"), Format::Basic, Options::default());
                let ov = test.get("output").get("basic");
                let mut oreg = base.clone();
                let oid = ov.get("$id").as_str().unwrap();
                let oroot = oreg.add(oid, &ov.to_json_bytes()).unwrap();
                let os = Schema::compile(&oreg, oroot).unwrap();
                match check(&os, &basic) {
                    Ok(()) => passed += 1,
                    Err(e) => failures.push(format!("{what}: {e}")),
                }
            }
        }
    }

    // Every validation case's output against the specification's schema.
    let remotes = suite_registry(dir);
    let draft = "draft2020-12";
    let mut structural = 0;
    for (name, path) in suite_files(dir, draft, OUT_OF_SCOPE) {
        let doc = json_schema_check::registry::parse(&fs::read(&path).unwrap()).unwrap();
        for (i, group) in doc.root().array_iter().enumerate() {
            let mut reg = remotes.clone();
            let root = reg
                .add(SCHEMA_URI, &group.get("schema").to_json_bytes())
                .unwrap();
            let Ok(s) = sides.side(Which::Group(draft, &name, i), &reg, root, None) else {
                continue;
            };
            for test in group.get("tests").array_iter() {
                for (format, all_errors, formats) in [
                    (Format::Basic, true, false),
                    (Format::Basic, true, true),
                    (Format::Basic, false, false),
                    (Format::Flag, true, false),
                ] {
                    let opts = Options {
                        all_errors,
                        formats,
                    };
                    let w = written(&*s, test.get("data"), format, opts);
                    let spec = match format {
                        Format::Basic => &basic,
                        Format::Flag => &flag,
                        other => unreachable!("{other:?} is not in the list above"),
                    };
                    if let Err(e) = check(spec, &w) {
                        failures.push(format!("{}: {e}", path.display()));
                    }
                    structural += 1;
                }
            }
        }
    }

    println!(
        "output: {passed} content tests pass, {skipped} skipped, {structural} outputs checked against the output schema"
    );
    for (f, why) in SKIP {
        println!("  skipped {f}: {why}");
    }
    if !failures.is_empty() {
        for f in &failures {
            println!("  {f}");
        }
        panic!("{} output failures", failures.len());
    }
}
