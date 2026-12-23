//! A keyword whose value has a type the keyword's draft does not allow is an
//! error when the schema is compiled, without the metaschema's help: read
//! as absent, it would leave a schema that asserts less than its author
//! wrote. What the draft allows, or gives no meaning to, compiles. The
//! generator compiles the schema first, so it refuses the same.

use json_schema_check::codegen::{Error, Generator};
use json_schema_check::registry::{DRAFT_2019_09, DRAFT_2020_12, DRAFT_7};
use json_schema_check::{Registry, Schema};

const D7: u8 = 1;
const D19: u8 = 2;
const D20: u8 = 4;
const LATER: u8 = D19 | D20;
const ALL: u8 = 7;
const DRAFTS: [(u8, &str); 3] = [(D7, DRAFT_7), (D19, DRAFT_2019_09), (D20, DRAFT_2020_12)];

/// What a value of the wrong type does.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Wrong {
    /// It is refused, and was before 2026-12-22.
    Refused,
    /// It is refused; until 2026-12-22 the keyword was dropped.
    Dropped,
    /// It is ignored: the keyword asserts nothing and is not reported.
    Ignored,
}
use Wrong::{Dropped, Ignored, Refused};

/// Every keyword of the three drafts: the drafts that have it, values it may
/// have (one for each type allowed, and some a stricter reader might
/// refuse), and what a value of any other type does.
const KEYWORDS: &[(&str, u8, &[&str], Wrong)] = &[
    // Core.
    ("$id", ALL, &[r#""x.json""#], Dropped),
    ("$ref", ALL, &[r##""#""##], Dropped),
    ("$anchor", LATER, &[r#""x""#], Dropped),
    ("$dynamicRef", D20, &[r##""#""##], Dropped),
    ("$dynamicAnchor", D20, &[r#""x""#], Dropped),
    ("$recursiveRef", D19, &[r##""#""##], Dropped),
    ("$recursiveAnchor", D19, &["true", "false"], Dropped),
    ("$defs", LATER, &["{}", r#"{"a":true}"#], Dropped),
    ("definitions", D7, &["{}", r#"{"a":true}"#], Dropped),
    ("$comment", ALL, &[r#""x""#], Ignored),
    // Read in a metaschema alone (below).
    ("$vocabulary", LATER, &["{}"], Ignored),
    // Applicators.
    ("allOf", ALL, &["[{}]", "[true]"], Refused),
    ("anyOf", ALL, &["[{}]", "[true]"], Refused),
    ("oneOf", ALL, &["[{}]", "[true]"], Refused),
    ("not", ALL, &["{}", "false"], Refused),
    ("if", ALL, &["{}", "false"], Refused),
    ("then", ALL, &["{}", "false"], Refused),
    ("else", ALL, &["{}", "false"], Refused),
    ("properties", ALL, &["{}", r#"{"a":true}"#], Dropped),
    ("patternProperties", ALL, &["{}", r#"{"a":true}"#], Dropped),
    ("additionalProperties", ALL, &["{}", "false"], Refused),
    ("propertyNames", ALL, &["{}", "false"], Refused),
    ("contains", ALL, &["{}", "false"], Refused),
    ("items", D7 | D19, &["{}", "false", "[{}]", "[]"], Refused),
    ("items", D20, &["{}", "false"], Refused),
    ("prefixItems", D20, &["[{}]", "[true]"], Refused),
    // Beside an array of `items` alone (below).
    ("additionalItems", D7 | D19, &["{}", "false"], Ignored),
    ("dependentSchemas", LATER, &["{}", r#"{"a":true}"#], Dropped),
    (
        "dependencies",
        D7,
        &["{}", r#"{"a":true,"b":["c"],"c":[]}"#],
        Dropped,
    ),
    ("unevaluatedItems", LATER, &["{}", "false"], Refused),
    ("unevaluatedProperties", LATER, &["{}", "false"], Refused),
    // Assertions.
    (
        "type",
        ALL,
        &[r#""string""#, r#"["string","null"]"#],
        Refused,
    ),
    ("enum", ALL, &["[1]", "[]", "[1,1]"], Refused),
    (
        "const",
        ALL,
        &["null", "true", "1", r#""x""#, "[]", "{}"],
        Refused,
    ),
    ("multipleOf", ALL, &["2", "0.5"], Refused),
    ("maximum", ALL, &["1", "-1.5"], Refused),
    ("exclusiveMaximum", ALL, &["1", "-1.5"], Refused),
    ("minimum", ALL, &["1", "-1.5"], Refused),
    ("exclusiveMinimum", ALL, &["1", "-1.5"], Refused),
    ("maxLength", ALL, &["1", "1.0", "1e1"], Refused),
    ("minLength", ALL, &["1", "1.0", "1e1"], Refused),
    ("pattern", ALL, &[r#""x""#, r#""""#], Dropped),
    ("maxItems", ALL, &["1", "1.0"], Refused),
    ("minItems", ALL, &["1", "1.0"], Refused),
    ("uniqueItems", ALL, &["true", "false"], Dropped),
    ("maxContains", LATER, &["1", "1.0"], Refused),
    ("minContains", LATER, &["1", "0"], Refused),
    ("maxProperties", ALL, &["1", "1.0"], Refused),
    ("minProperties", ALL, &["1", "1.0"], Refused),
    ("required", ALL, &["[]", r#"["a"]"#], Refused),
    (
        "dependentRequired",
        LATER,
        &["{}", r#"{"a":[],"b":["c"]}"#],
        Dropped,
    ),
    // `format` is reported (`--annotations`); the others are not read.
    ("format", ALL, &[r#""email""#, r#""no such""#], Dropped),
    ("title", ALL, &[r#""x""#], Ignored),
    ("description", ALL, &[r#""x""#], Ignored),
    ("default", ALL, &["1"], Ignored),
    ("examples", ALL, &["[1]"], Ignored),
    ("deprecated", LATER, &["true"], Ignored),
    ("readOnly", ALL, &["true"], Ignored),
    ("writeOnly", ALL, &["true"], Ignored),
    ("contentMediaType", ALL, &[r#""x""#], Ignored),
    ("contentEncoding", ALL, &[r#""x""#], Ignored),
    ("contentSchema", LATER, &["{}"], Ignored),
];

/// One value of each type.
const VALUES: [&str; 6] = ["null", "true", "5", r#""x""#, "[1]", r#"{"a":1}"#];

/// The error of compiling `schema` as `dialect`, as (location, message),
/// the generator's being the same.
fn error(schema: &str, dialect: &str) -> Option<(String, String)> {
    let mut reg = Registry::new();
    let root = reg
        .add("https://example.com/s", schema.as_bytes())
        .unwrap_or_else(|e| panic!("{schema}: {e}"));
    let run = Schema::compile_as(&reg, root, dialect).err();
    let generated = match Generator::new(&reg, root).dialect(dialect).emit() {
        Ok(_) => None,
        Err(Error::Compile(e)) => Some(e),
        Err(e) => panic!("{schema}: {e}"),
    };
    assert_eq!(run, generated, "{schema}: the generator");
    run.map(|e| (e.location, e.message))
}

fn same_type(a: &str, b: &str) -> bool {
    let kind = |s: &str| match s.as_bytes()[0] {
        b'-' | b'0'..=b'9' => b'0',
        b'f' => b't',
        c => c,
    };
    kind(a) == kind(b)
}

#[test]
fn every_keyword_with_every_type() {
    let mut bad = Vec::new();
    for &(kw, drafts, good, wrong) in KEYWORDS {
        for (bit, dialect) in DRAFTS {
            // Every other draft either ignores the name or has a row of
            // its own for it.
            let known = KEYWORDS.iter().any(|k| k.0 == kw && k.1 & bit != 0);
            if known && drafts & bit == 0 {
                continue;
            }
            for v in good.iter().filter(|_| known) {
                // Below the root, so that an `$id` or a `$ref` is no loop.
                let s = format!(r#"{{"properties":{{"p":{{"{kw}":{v}}}}}}}"#);
                if let Some(e) = error(&s, dialect) {
                    bad.push(format!("{dialect}: {s}: refused: {e:?}"));
                }
            }
            for v in VALUES {
                if known && good.iter().any(|g| same_type(g, v)) {
                    continue;
                }
                let s = format!(r#"{{"properties":{{"p":{{"{kw}":{v}}}}}}}"#);
                let e = error(&s, dialect);
                if !known || wrong == Ignored {
                    if e.is_some() {
                        bad.push(format!("{dialect}: {s}: refused: {e:?}"));
                    }
                    continue;
                }
                // The place, and the keyword in it or in the message.
                let place = "https://example.com/s#/properties/p";
                let named = e.as_ref().is_some_and(|(at, m)| {
                    *at == format!("{place}/{kw}") || (at == place && m.starts_with(kw))
                });
                if !named {
                    bad.push(format!("{dialect}: {s}: {wrong:?}: {e:?}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} wrong:\n{}", bad.len(), bad.join("\n"));
}

/// `$schema` may name only a draft, so it has no row above.
#[test]
fn a_schema_keyword_that_is_no_string() {
    for (_, dialect) in DRAFTS {
        for v in VALUES.iter().filter(|v| !v.starts_with('"')) {
            for s in [
                format!(r#"{{"$schema":{v}}}"#),
                format!(r#"{{"not":{{"$schema":{v}}}}}"#),
            ] {
                let (_, m) = error(&s, dialect).unwrap_or_else(|| panic!("{s}: compiled"));
                assert_eq!(m, "$schema must be a string", "{s}");
            }
        }
    }
}

#[test]
fn what_a_draft_gives_no_meaning_is_ignored() {
    // Beside draft 7's `$ref`, everything; not beside another's.
    let beside = r##"{"properties":{"p":{"$ref":"#/definitions/a","pattern":1,"properties":[],
        "$id":2,"uniqueItems":"x"}},"definitions":{"a":true}}"##;
    assert_eq!(error(beside, DRAFT_7), None);
    assert!(error(beside, DRAFT_2020_12).is_some());
    // `additionalItems` without an array of `items`; with one it is read.
    let without = r#"{"items":{},"additionalItems":5}"#;
    let with = r#"{"items":[{}],"additionalItems":5}"#;
    for dialect in [DRAFT_7, DRAFT_2019_09] {
        assert_eq!(error(without, dialect), None);
        assert!(error(with, dialect).is_some());
    }
    for (_, dialect) in DRAFTS {
        for s in [
            // Inside an unknown keyword, and in values that are no schemas.
            r#"{"unknown":{"pattern":1,"properties":[]}}"#,
            r#"{"const":{"pattern":1},"enum":[{"$ref":1}],"default":{"properties":[]}}"#,
            // Members named as keywords are.
            r#"{"properties":{"pattern":{},"$ref":true,"uniqueItems":{"type":"string"}}}"#,
        ] {
            assert_eq!(error(s, dialect), None, "{s}");
        }
    }
}

/// A definition no reference reaches is not compiled, so what it holds is
/// not looked at, whichever keyword is malformed; the metaschema sees it.
#[test]
fn an_unreached_definition_is_not_looked_at() {
    for (_, dialect) in DRAFTS {
        let defs = if dialect == DRAFT_7 {
            "definitions"
        } else {
            "$defs"
        };
        for bad in [r#"{"type":5}"#, r#"{"pattern":5}"#] {
            let alone = format!(r#"{{"{defs}":{{"a":{bad}}}}}"#);
            assert_eq!(error(&alone, dialect), None, "{alone}");
            let used = format!(r##"{{"not":{{"$ref":"#/{defs}/a"}},"{defs}":{{"a":{bad}}}}}"##);
            let (at, _) = error(&used, dialect).unwrap_or_else(|| panic!("{used}: compiled"));
            assert_eq!(at, format!("https://example.com/s#/{defs}/a"));
        }
    }
}

/// A loaded metaschema's `$vocabulary` is an object of booleans; draft 7
/// has no such keyword.
#[test]
fn a_metaschemas_vocabulary() {
    let error = |draft: &str, vocabulary: &str| {
        let mut reg = Registry::new();
        let meta = format!(r#"{{"$schema":"{draft}","$vocabulary":{vocabulary}}}"#);
        reg.add("https://example.com/meta", meta.as_bytes())
            .unwrap();
        let s = br#"{"$schema":"https://example.com/meta","type":"string"}"#;
        let root = reg.add("https://example.com/s", s).unwrap();
        Schema::compile(&reg, root).err().map(|e| e.message)
    };
    let no = "$schema \"https://example.com/meta\": its $vocabulary must be an object of booleans";
    for v in [
        "null",
        "true",
        "5",
        r#""x""#,
        "[1]",
        r#"{"https://example.com/v":1}"#,
    ] {
        assert_eq!(error(DRAFT_2020_12, v).as_deref(), Some(no), "{v}");
        assert_eq!(error(DRAFT_2019_09, v).as_deref(), Some(no), "{v}");
        assert_eq!(error(DRAFT_7, v), None, "{v}");
    }
    for v in ["{}", r#"{"https://example.com/v":false}"#] {
        for (_, draft) in DRAFTS {
            assert_eq!(error(draft, v), None, "{v}");
        }
    }
}

/// A keyword of a vocabulary the metaschema leaves out is unknown.
#[test]
fn a_vocabulary_left_out_is_not_checked() {
    let mut reg = Registry::new();
    reg.add(
        "https://example.com/meta",
        br#"{"$schema":"https://json-schema.org/draft/2020-12/schema",
            "$vocabulary":{"https://json-schema.org/draft/2020-12/vocab/core":true,
                           "https://json-schema.org/draft/2020-12/vocab/applicator":true}}"#,
    )
    .unwrap();
    let mut compiled = |s: &str| {
        let root = reg.add("https://example.com/s", s.as_bytes()).unwrap();
        Schema::compile_as(&reg, root, "https://example.com/meta").map(|_| ())
    };
    assert_eq!(compiled(r#"{"pattern":1,"uniqueItems":"x"}"#), Ok(()));
    let mut reg = Registry::new();
    let root = reg
        .add("https://example.com/s", br#"{"pattern":1}"#)
        .unwrap();
    assert!(Schema::compile(&reg, root).is_err());
}
