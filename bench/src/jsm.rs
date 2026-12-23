//! `jsonschema`'s compile-time validators: the `jsm` side (bench/README.md,
//! "The compile-time validators").
//!
//! jsonschema's `macros` feature turns a schema known at build time into
//! Rust code (`#[jsonschema::validator]`), so the harness that times them is
//! compiled after the schemas are written out. `gen` writes them from the
//! cases the other sides load (`cases::load`), byte for byte: each distinct
//! schema and the documents it refers to as files in the output directory,
//! and `cases.rs` there, one validator per schema with the options `js`
//! uses: the case's draft set explicitly, `format` not asserted, the case's base
//! URI, and the documents it refers to under their URIs. Nothing is
//! retrieved: the macro resolves references at build time among the
//! documents it is given. The harness built with `--features macros`
//! includes `cases.rs` (bench/build.sh, `macros`).
//!
//! The side is a column, not the yardstick (PLAN.md, Decisions): a case it
//! cannot build or disagrees on loses its `jsm` rows only, never the other
//! sides' rows.

use std::fs;
use std::path::Path;

/// Writes the schemas and `cases.rs` into `out`, a path relative to
/// `bench/` (the macro reads `path = "..."` relative to the harness's
/// manifest directory, so `gen` runs from there). Files whose contents are
/// unchanged are left alone, so that cargo does not rebuild for nothing.
pub fn gen(data: &Path, out: &str, sets: &[String]) {
    let all = crate::load_sets(data, sets);
    fs::create_dir_all(out).unwrap_or_else(|e| panic!("{out}: {e}"));
    // One validator per distinct schema (its URI, bytes and resources): a
    // keyword's valid and invalid cases share one.
    let mut schemas: Vec<(&crate::cases::Case, Vec<&str>)> = Vec::new();
    for (_, case) in &all {
        let same = |c: &crate::cases::Case| {
            c.uri == case.uri && c.schema == case.schema && c.resources == case.resources
        };
        match schemas.iter_mut().find(|(c, _)| same(c)) {
            Some((_, ids)) => ids.push(&case.id),
            None => schemas.push((case, vec![&case.id])),
        }
    }
    let mut src = String::from(
        "// Written by `jsc-bench gen` (bench/src/jsm.rs) from the set lists; do not edit.\n\n",
    );
    let mut arms = String::new();
    for (i, (case, ids)) in schemas.iter().enumerate() {
        let path = format!("{out}/s{i}.json");
        write_if_changed(&path, &case.schema);
        let mut resources = String::new();
        for (j, (uri, bytes)) in case.resources.iter().enumerate() {
            let r = format!("{out}/s{i}.r{j}.json");
            write_if_changed(&r, bytes);
            resources.push_str(&format!("{uri:?} => {{ path = {r:?} }}, "));
        }
        let resources = if resources.is_empty() {
            String::new()
        } else {
            format!(",\n    resources = {{ {resources}}}")
        };
        src.push_str(&format!(
            "// {}\n#[jsonschema::validator(\n    path = {path:?},\n    draft = {},\n    \
             validate_formats = false,\n    base_uri = {:?}{resources}\n)]\npub struct S{i};\n\
             impl Compiled for S{i} {{\n    \
             fn verdict(v: &Value) -> bool {{ S{i}::is_valid(v) }}\n    \
             fn errors(v: &Value) -> usize {{ S{i}::iter_errors(v).count() }}\n}}\n\n",
            ids.join(" "),
            match case.draft {
                crate::cases::CaseDraft::D7 => "Draft7",
                crate::cases::CaseDraft::D2019 => "Draft201909",
                crate::cases::CaseDraft::D2020 => "Draft202012",
            },
            case.uri
        ));
        let pats: Vec<String> = ids.iter().map(|id| format!("{id:?}")).collect();
        arms.push_str(&format!(
            "        {} => Some(v.visit::<S{i}>()),\n",
            pats.join(" | ")
        ));
    }
    src.push_str(&format!(
        "/// The validator of the case `id`, if it has one.\n\
         pub fn dispatch<V: Visit>(id: &str, v: V) -> Option<V::Out> {{\n    \
         match id {{\n{arms}        _ => None,\n    }}\n}}\n"
    ));
    write_if_changed(&format!("{out}/cases.rs"), src.as_bytes());
    println!(
        "{} schemas for {} cases written to {out}/",
        schemas.len(),
        all.len()
    );
}

fn write_if_changed(path: &str, bytes: &[u8]) {
    if fs::read(path).is_ok_and(|old| old == bytes) {
        return;
    }
    fs::write(path, bytes).unwrap_or_else(|e| panic!("{path}: {e}"));
}

/// The validators `gen` wrote, compiled by jsonschema's macro.
#[cfg(feature = "macros")]
mod compiled {
    use serde_json::Value;

    /// One compile-time validator's two entry points, as the `js` side
    /// uses its runtime validator's: `is_valid`, and `iter_errors` consumed.
    pub trait Compiled {
        fn verdict(v: &Value) -> bool;
        fn errors(v: &Value) -> usize;
    }

    /// What to do with a case's validator: generic, so that each use is
    /// monomorphised and the timed loops call the generated code directly.
    pub trait Visit {
        type Out;
        fn visit<C: Compiled>(self) -> Self::Out;
    }

    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/out/jsm/cases.rs"));
}

/// The compile-time validator's verdict and error count for one instance of
/// the case `id`; `None` if the harness was built without it or it has no
/// validator for that case.
#[cfg(feature = "macros")]
pub fn verdicts(id: &str, instance: &serde_json::Value) -> Option<(bool, usize)> {
    use compiled::{Compiled, Visit};
    struct V<'a>(&'a serde_json::Value);
    impl Visit for V<'_> {
        type Out = (bool, usize);
        fn visit<C: Compiled>(self) -> (bool, usize) {
            (C::verdict(self.0), C::errors(self.0))
        }
    }
    compiled::dispatch(id, V(instance))
}

#[cfg(not(feature = "macros"))]
pub fn verdicts(_id: &str, _instance: &serde_json::Value) -> Option<(bool, usize)> {
    None
}

/// Times the case on the `jsm` side: the rows `js` has but `compile`, which
/// happened when the harness was built, and with `parse` false the scored
/// rows alone. `false` if it has no validator.
#[cfg(feature = "macros")]
pub fn run(set: &str, case: &crate::cases::Case, parse: bool) -> bool {
    use compiled::{Compiled, Visit};
    struct T<'a>(&'a str, &'a crate::cases::Case, bool);
    impl Visit for T<'_> {
        type Out = ();
        fn visit<C: Compiled>(self) {
            time::<C>(self.0, self.1, self.2)
        }
    }
    compiled::dispatch(&case.id, T(set, case, parse)).is_some()
}

#[cfg(not(feature = "macros"))]
pub fn run(_set: &str, _case: &crate::cases::Case, _parse: bool) -> bool {
    eprintln!("the jsm side needs the harness built with --features macros (bench/build.sh)");
    std::process::exit(2);
}

#[cfg(feature = "macros")]
fn time<C: compiled::Compiled>(set: &str, case: &crate::cases::Case, parse: bool) {
    use crate::{js_parse, row, timing, Side};
    use serde_json::Value;
    use std::hint::black_box;
    let side = Side::Jsm;
    let n = case.instances.len();
    if parse {
        let st = timing::time_keep(n, |keep: &mut Vec<Value>| {
            for (_, b) in &case.instances {
                keep.push(js_parse(black_box(b)).expect("parses"));
            }
            n as u64
        });
        row(set, case, "parse", "-", side, &st);
    }
    let vals: Vec<Value> = case
        .instances
        .iter()
        .map(|(_, b)| js_parse(b).expect("parses"))
        .collect();
    let st = timing::time(|| vals.iter().filter(|x| C::verdict(black_box(x))).count() as u64);
    row(set, case, "validate", "verdict", side, &st);
    let st = timing::time(|| vals.iter().map(|x| C::errors(black_box(x)) as u64).sum());
    row(set, case, "validate", "errors", side, &st);
    let st = timing::time_keep(n, |keep: &mut Vec<Value>| {
        let mut ok = 0;
        for (_, b) in &case.instances {
            let x = js_parse(black_box(b)).expect("parses");
            ok += C::verdict(&x) as u64;
            keep.push(x);
        }
        ok
    });
    row(set, case, "total", "verdict", side, &st);
    let st = timing::time_keep(n, |keep: &mut Vec<Value>| {
        let mut errs = 0;
        for (_, b) in &case.instances {
            let x = js_parse(black_box(b)).expect("parses");
            errs += C::errors(&x) as u64;
            keep.push(x);
        }
        errs
    });
    row(set, case, "total", "errors", side, &st);
}
