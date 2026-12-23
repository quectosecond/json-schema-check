// The validator's output, dumped and hashed: every error with its four
// fields, the first-failure mode, and the `format` annotations, in the
// order they are reported. `tests/golden.rs` dumps the runtime's, and says
// what is dumped; `codegen-tests/tests/reports.rs` generated code's, which
// must give the same hashes. Included, so with no `//!`.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use super::side::{metaschema, suite_files, suite_registry, Side, Sides, Which, SCHEMA_URI};
use json_schema_check::codegen::rt::Value;
use json_schema_check::{Options, Output, Registry};

/// FNV-1a, 64 bits, over the dumps below: draft 2020-12's, the others'.
pub const EXPECTED: u64 = 0x5c88_1485_9330_a932;
pub const EXPECTED_DRAFTS: u64 = 0x9e56_d5ba_c87e_c347;

const OUT_OF_SCOPE: &[&str] = &["format-assertion.json", "cross-draft.json"];
/// The URI the cases are loaded under. A module is never generated from a
/// document under a `file:` URI, so generated code's are under
/// `GENERATED_CASE_URI`, which its test replaces by this one in the dump.
pub const CASE_URI: &str = "file:///case.json";
#[allow(dead_code)]
pub const GENERATED_CASE_URI: &str = "https://example.invalid/golden/case.json";

/// Schema, instance: several errors in one subschema, and the cases above.
const CASES: &[(&str, &str)] = &[
    // `$ref` and the assertions beside it, all failing.
    (
        r##"{"$ref":"#/$defs/s","type":"object","const":4,"enum":[1,2],"$defs":{"s":{"minimum":5,"type":"string"}}}"##,
        "3",
    ),
    (
        r##"{"$dynamicRef":"#/$defs/s","type":"string","$defs":{"s":{"maximum":1}}}"##,
        "3",
    ),
    // A failed in-place subschema's annotations are dropped.
    (
        r#"{"allOf":[{"properties":{"a":{"type":"string"}}}],"unevaluatedProperties":false}"#,
        r#"{"a":1,"b":2}"#,
    ),
    (
        r#"{"allOf":[{"prefixItems":[{"type":"string"}]}],"unevaluatedItems":false}"#,
        "[1,2]",
    ),
    (
        r##"{"$ref":"#/$defs/p","unevaluatedProperties":false,"$defs":{"p":{"properties":{"a":true},"required":["z"]}}}"##,
        r#"{"a":1}"#,
    ),
    (
        r#"{"dependentSchemas":{"a":{"properties":{"b":true},"minProperties":9}},"unevaluatedProperties":false}"#,
        r#"{"a":1,"b":2}"#,
    ),
    (
        r#"{"if":{"properties":{"a":true}},"then":{"properties":{"b":true},"required":["q"]},"else":false,"unevaluatedProperties":false}"#,
        r#"{"a":1,"b":2,"c":3}"#,
    ),
    // Every object keyword failing at once.
    (
        r#"{"maxProperties":1,"minProperties":5,"required":["x","x","a"],"dependentRequired":{"a":["y","x"]},"dependentSchemas":{"a":{"required":["z"]},"c":false},"propertyNames":{"maxLength":1,"pattern":"^[ab]"},"properties":{"a":{"type":"string"},"bb":false},"patternProperties":{"^b":{"type":"string"},"b$":{"minimum":9}},"additionalProperties":{"type":"string"},"unevaluatedProperties":false}"#,
        r#"{"a":1,"bb":2,"c":3,"d":"x"}"#,
    ),
    // Every array keyword failing at once.
    (
        r#"{"maxItems":1,"minItems":5,"uniqueItems":true,"prefixItems":[{"type":"string"},false],"items":{"type":"string"},"contains":{"type":"boolean"},"minContains":2,"maxContains":0,"unevaluatedItems":false}"#,
        "[1,1,true,3]",
    ),
    (
        r#"{"contains":{"type":"boolean"},"maxContains":1}"#,
        "[true,1,false,true]",
    ),
    (r#"{"contains":{"type":"boolean"}}"#, "[1,2]"),
    (
        r#"{"items":false,"prefixItems":[true],"contains":{"const":1},"unevaluatedItems":{"type":"string"}}"#,
        "[1,2,3]",
    ),
    // Strings and numbers.
    (
        r#"{"maxLength":1,"minLength":5,"pattern":"^x"}"#,
        r#""abc""#,
    ),
    (
        r#"{"maxLength":2,"minLength":2}"#,
        "\"\u{1F600}\u{1F600}\u{1F600}\"",
    ),
    (
        r#"{"maximum":1,"exclusiveMaximum":1,"minimum":9,"exclusiveMinimum":3,"multipleOf":0.7}"#,
        "3",
    ),
    (r#"{"multipleOf":2.5,"maximum":1e400}"#, "1e401"),
    (r#"{"multipleOf":0.01}"#, "[19.99,19.991,1e-3,7]"),
    (
        r#"{"items":{"multipleOf":0.01}}"#,
        "[19.99,19.991,1e-3,7,-0.07,1e30]",
    ),
    (
        r#"{"items":{"multipleOf":3}}"#,
        "[9,9.0,1e3,3e400,-6,7.5,18446744073709551615]",
    ),
    // Integral floats past 2^127, whose exact values decide.
    (
        r#"{"items":{"anyOf":[{"multipleOf":2},{"multipleOf":3},{"multipleOf":0.3},{"multipleOf":7.5},{"multipleOf":1e-5}]}}"#,
        "[1e300,1.5e300,-1e300,2e38,1.7014118346046923e38,3.4e38,1e39,7e45]",
    ),
    (
        r#"{"items":{"multipleOf":3}}"#,
        "[1e300,1.5e300,-1e300,2e38,1.7014118346046923e38,3.4e38,1e39,7e45]",
    ),
    (
        r#"{"items":{"multipleOf":0.3}}"#,
        "[1e300,1.5e300,-1e300,2e38,1.7014118346046923e38,3.4e38,1e39,7e45,0.9,0.6000000000000001]",
    ),
    (
        r#"{"items":{"type":"integer","minimum":-1e400,"exclusiveMaximum":18446744073709551616}}"#,
        "[1,1.0,1.5,18446744073709551616,18446744073709551615,-9223372036854775809,1e400]",
    ),
    // Applicators with errors inside.
    (
        r#"{"anyOf":[{"type":"string"},{"properties":{"a":{"minimum":3}}},false]}"#,
        r#"{"a":1}"#,
    ),
    (
        r#"{"oneOf":[{"type":"object"},{"properties":{"a":{"minimum":0}}},{"required":["b"]}]}"#,
        r#"{"a":1}"#,
    ),
    (
        r#"{"oneOf":[{"type":"string"},{"required":["b"]}]}"#,
        r#"{"a":1}"#,
    ),
    (
        r#"{"not":{"type":"object"},"if":{"required":["a"]},"then":{"properties":{"a":{"type":"string"}}},"else":{"maxProperties":0}}"#,
        r#"{"a":1}"#,
    ),
    (
        r#"{"if":{"required":["a"]},"else":{"minProperties":3}}"#,
        r#"{"b":1}"#,
    ),
    (r#"{"properties":{"a":false,"b":true}}"#, r#"{"a":1,"b":2}"#),
    (r#"false"#, "1"),
    (r#"true"#, "1"),
    (
        r#"{"enum":[1,"two",[3],{"four":4},null,true,"seven"],"const":"a very long constant string, longer than the sixty characters a message shows"}"#,
        r#"{"x":[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23]}"#,
    ),
    (
        r#"{"enum":["a","b","c","d","e","f","g","h","i","j","k"]}"#,
        r#"["k","l",1]"#,
    ),
    (
        r#"{"items":{"enum":[1,2.5,"x",null,[1],{"a":1}]}}"#,
        r#"[1.0,2.50,"x",null,[1.0],{"a":1e0},2,"y",[2],{"a":2},false]"#,
    ),
    (
        r#"{"items":{"const":{"a":[1,2]}}}"#,
        r#"[{"a":[1,2.0]},{"a":[2,1]},null]"#,
    ),
    (
        r#"{"uniqueItems":true}"#,
        r#"[1,"1",[1],{"a":1},{"a":1.0}]"#,
    ),
    (
        r#"{"uniqueItems":true}"#,
        "[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,9.0]",
    ),
    // Names: a long `properties` list (a hash table past eight names),
    // `required` over it, escapes in keys and locations.
    (
        r#"{"properties":{"p0":{"type":"string"},"p1":true,"p2":true,"p3":true,"p4":true,"p5":true,"p6":true,"p7":true,"p8":true,"p9":{"type":"string"},"a/b~c":{"type":"string"}},"required":["p0","p9","p10","a/b~c"],"additionalProperties":false}"#,
        r#"{"p9":1,"a/b~c":2,"p0":3,"q":4,"é":5}"#,
    ),
    // `format` annotations under every applicator.
    (
        r##"{"format":"top","$ref":"#/$defs/r","allOf":[{"format":"all"}],"anyOf":[{"format":"any0"},{"type":"array","format":"any1"},{"type":"string","format":"no"}],"oneOf":[{"format":"one0","type":"array"},{"type":"object"}],"not":{"format":"not","type":"string"},"if":{"format":"if"},"then":{"format":"then"},"contains":{"format":"contains","type":"integer"},"items":{"format":"items"},"prefixItems":[{"format":"prefix"}],"unevaluatedItems":{"format":"uneval"},"$defs":{"r":{"format":"ref"}}}"##,
        "[1,\"x\",2]",
    ),
    (
        r##"{"properties":{"a":{"type":"string","format":"email"},"b":{"format":"b","minimum":3}},"propertyNames":{"format":"name"},"patternProperties":{"^a":{"format":"pat"}},"additionalProperties":{"format":"add"},"dependentSchemas":{"a":{"format":"dep"}},"unevaluatedProperties":{"format":"uneval"}}"##,
        r#"{"a":"x","b":1,"c":2}"#,
    ),
    (
        r##"{"properties":{"a":{"type":"string","format":"email"},"b":{"format":"b","minimum":3}}}"##,
        r#"{"a":"x","b":4}"#,
    ),
    (
        r##"{"anyOf":[{"format":"x","minimum":5},{"format":"y"}],"if":{"format":"if","maximum":0},"else":{"format":"else"}}"##,
        "3",
    ),
    // Dynamic scope.
    (
        r##"{"$id":"https://example.com/root","$dynamicAnchor":"node","properties":{"n":{"$dynamicRef":"#node"},"t":{"$ref":"tree"}},"$defs":{"tree":{"$id":"tree","$dynamicAnchor":"node","type":"object","properties":{"c":{"$dynamicRef":"#node"}},"required":["c"]}}}"##,
        r#"{"n":1,"t":{"c":{"c":2}}}"#,
    ),
    // A reference loop that consumes nothing.
    (r##"{"$ref":"#"}"##, "1"),
    (
        r##"{"$defs":{"a":{"allOf":[{"$ref":"#/$defs/a"}],"type":"string"}},"$ref":"#/$defs/a"}"##,
        "1",
    ),
];

/// The cases' schemas and instances: those above, and chains of references
/// to the depth bound.
pub fn cases() -> Vec<(String, String)> {
    let mut cases: Vec<(String, String)> = CASES
        .iter()
        .map(|(s, i)| (s.to_string(), i.to_string()))
        .collect();
    for n in 4090..4100 {
        cases.push((chain(n), "1".into()));
        cases.push((chain(n), "\"x\"".into()));
    }
    cases
}

fn write_output(out: &mut String, mode: &str, o: &Output) {
    let _ = writeln!(out, "{mode} valid={}", o.valid);
    for e in &o.errors {
        let _ = writeln!(
            out,
            "  e {:?} {:?} {:?} {:?}",
            e.instance_location(),
            e.keyword_location(),
            e.absolute_keyword_location(),
            e.message()
        );
    }
    for f in &o.formats {
        let _ = writeln!(
            out,
            "  f {:?} {:?} {:?}",
            f.instance_location, f.keyword_location, f.format
        );
    }
}

/// One instance through every entry point.
fn every_mode(out: &mut String, s: &dyn Side, v: Value<'_>) {
    let _ = writeln!(out, "verdict {}", s.is_valid(v));
    for (mode, all_errors, formats) in [
        ("all", true, false),
        ("first", false, false),
        ("all+formats", true, true),
        ("first+formats", false, true),
    ] {
        write_output(
            out,
            mode,
            &s.validate_with(
                v,
                Options {
                    all_errors,
                    formats,
                },
            ),
        );
    }
    let all = s.validate(v);
    let again = s.validate_with(v, Options::default());
    assert_eq!(all.valid, again.valid);
    assert_eq!(all.errors, again.errors);
}

pub fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// A chain of `n` references ending in an `allOf` of a `type`-only
/// subschema: how the depth bound meets a subschema at its end.
fn chain(n: usize) -> String {
    let mut defs = String::new();
    for i in 0..n {
        let _ = write!(defs, r##""d{i}":{{"$ref":"#/$defs/d{}"}},"##, i + 1);
    }
    format!(
        r##"{{"$ref":"#/$defs/d0","$defs":{{{defs}"d{n}":{{"allOf":[{{"type":"integer"}}]}}}}}}"##
    )
}

/// Every case of `files`, each test schema compiled as `dialect`, with
/// each schema and instance also checked against that dialect's
/// metaschema.
fn dump_suite(
    out: &mut String,
    sides: &dyn Sides,
    base: &Registry,
    draft: &str,
    files: &[(String, PathBuf)],
    dialect: &str,
) {
    let meta = sides
        .side(Which::Meta(dialect), base, metaschema(base, dialect), None)
        .unwrap();
    for (name, path) in files {
        let doc = json_schema_check::registry::parse(&fs::read(path).unwrap()).unwrap();
        for (i, group) in doc.root().array_iter().enumerate() {
            let gdesc = group.get("description").as_str().unwrap();
            let _ = writeln!(out, "group {name} {gdesc:?}");
            let sv = group.get("schema");
            let _ = writeln!(out, "meta-schema");
            every_mode(out, &*meta, sv);
            let mut reg = base.clone();
            let root = reg.add(SCHEMA_URI, &sv.to_json_bytes()).unwrap();
            let compiled = sides.side(Which::Group(draft, name, i), &reg, root, Some(dialect));
            if let Err(e) = &compiled {
                let _ = writeln!(out, "compile error {e}");
            }
            for test in group.get("tests").array_iter() {
                let tdesc = test.get("description").as_str().unwrap();
                let _ = writeln!(out, "test {tdesc:?}");
                if let Ok(s) = &compiled {
                    every_mode(out, &**s, test.get("data"));
                }
                let _ = writeln!(out, "meta-data");
                every_mode(out, &*meta, test.get("data"));
            }
        }
    }
}

/// The first dump: draft 2020-12's suite, then the cases. `dir` is the
/// suite's.
pub fn dump(dir: &Path, sides: &dyn Sides) -> String {
    let mut out = String::new();
    let base = suite_registry(dir);
    let files = suite_files(dir, "draft2020-12", OUT_OF_SCOPE);
    dump_suite(
        &mut out,
        sides,
        &base,
        "draft2020-12",
        &files,
        json_schema_check::registry::DRAFT_2020_12,
    );
    for (schema, instance) in &cases() {
        let _ = writeln!(out, "case {} {instance}", fnv(schema.as_bytes()));
        let mut reg = Registry::new();
        let root = reg.add(CASE_URI, schema.as_bytes()).unwrap();
        let s = match sides.side(Which::Case(schema), &reg, root, None) {
            Ok(s) => s,
            Err(e) => {
                let _ = writeln!(out, "compile error {e}");
                continue;
            }
        };
        let doc = json_schema_check::registry::parse(instance.as_bytes()).unwrap();
        every_mode(&mut out, &*s, doc.root());
    }
    out
}

/// The second, the other drafts' (`tests/suite.rs` runs the same files):
/// every case of draft 2019-09 and draft 7, then 2020-12's
/// `cross-draft.json`.
pub fn dump_drafts(dir: &Path, sides: &dyn Sides) -> String {
    use json_schema_check::registry::{DRAFT_2019_09, DRAFT_2020_12, DRAFT_7};
    let mut out = String::new();
    let base = suite_registry(dir);
    for (draft, dialect, out_of_scope) in [
        ("draft2019-09", DRAFT_2019_09, &[][..]),
        ("draft7", DRAFT_7, &["content.json"][..]),
    ] {
        let _ = writeln!(out, "draft {draft}");
        let files = suite_files(dir, draft, out_of_scope);
        dump_suite(&mut out, sides, &base, draft, &files, dialect);
    }
    let cross = dir.join("tests/draft2020-12/optional/cross-draft.json");
    let files = [("optional/cross-draft.json".to_string(), cross)];
    let _ = writeln!(out, "draft draft2020-12");
    dump_suite(
        &mut out,
        sides,
        &base,
        "draft2020-12",
        &files,
        DRAFT_2020_12,
    );
    out
}

/// `dump`'s text against `want`: written to `$JSC_GOLDEN_DUMP` plus
/// `suffix` if asked for, hashed and compared.
pub fn check(out: &str, suffix: &str, want: u64) {
    if let Ok(path) = std::env::var("JSC_GOLDEN_DUMP") {
        fs::write(format!("{path}{suffix}"), out).unwrap();
    }
    let h = fnv(out.as_bytes());
    println!(
        "golden{suffix}: {} lines, fnv1a64 {h:016x}",
        out.lines().count()
    );
    assert_eq!(
        h, want,
        "the output{suffix} changed: fnv1a64 {h:016x}, expected {want:016x} (JSC_GOLDEN_DUMP=<file> writes it)"
    );
}
