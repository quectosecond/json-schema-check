//! Round 53's hand-written cases: what form f
//! changes over master 4977d96. An `if` whose condition its one-branch
//! dispatch rules out fails without evaluation, and one that is exactly
//! the dispatch's test (`Program::exact`) holds without evaluation, where
//! no annotation is collected and the depth bound is far enough; an
//! `allOf` with two or more entries that are an `if` alone without `else`
//! on one tag passes over those it rules out (`all_of_by`). These cases
//! give conditions on the edge of exactness on both sides, each in an
//! `if` with every combination of `then` and `else`, in `allOf`s of
//! `if`s that qualify and that do not, under `unevaluatedProperties`
//! (annotations collected), in every applicator and in each draft, against
//! instances of every type and objects with the tag absent, matching and
//! failing, numbers equal across forms, and the other members failing.

use super::{Tally, check};

fn insts() -> Vec<String> {
    [
        "null",
        "true",
        "1",
        "1.0",
        "\"a\"",
        "\"b\"",
        "[]",
        "[{\"t\":\"a\"}]",
        "{}",
        "{\"t\":\"a\"}",
        "{\"t\":\"b\"}",
        "{\"t\":\"c\"}",
        "{\"t\":1}",
        "{\"t\":1.0}",
        "{\"t\":1e0}",
        "{\"t\":2}",
        "{\"t\":null}",
        "{\"t\":false}",
        "{\"t\":{\"k\":[1,2]}}",
        "{\"t\":{\"k\":[1,2.0]}}",
        "{\"t\":[\"a\"]}",
        "{\"t\":\"a\",\"x\":1}",
        "{\"t\":\"a\",\"x\":\"s\"}",
        "{\"t\":\"b\",\"x\":1}",
        "{\"t\":\"b\",\"x\":\"a@b.c\"}",
        "{\"t\":\"a\",\"u\":1}",
        "{\"t\":\"a\",\"u\":\"z\"}",
        "{\"x\":1}",
        "{\"u\":\"b\"}",
        "{\"t\":\"c\",\"x\":2,\"u\":3,\"z\":4}",
        "{\"tt\":\"a\"}",
        "{\"t\":\"\\u0061\"}",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

/// Conditions: exact ones (`properties` with the tag alone, a `const` or
/// an `enum`, through `$ref`s alone, a `type`, `required` of the tag), and
/// ones one keyword away from exact.
const CONDS: &[&str] = &[
    // exact
    r#"{"properties":{"t":{"const":"a"}}}"#,
    r#"{"properties":{"t":{"enum":["a","b",1]}}}"#,
    r#"{"properties":{"t":{"const":"a"}},"required":["t"]}"#,
    r#"{"type":"object","properties":{"t":{"const":"a"}}}"#,
    r#"{"type":["object","string"],"properties":{"t":{"const":1}}}"#,
    r#"{"type":"object","properties":{"t":{"const":1}},"required":["t"]}"#,
    r#"{"properties":{"t":{"const":{"k":[1,2]}}}}"#,
    r#"{"properties":{"t":{"enum":[null,false,[]]}}}"#,
    r##"{"$ref":"#/$defs/c"}"##,
    r##"{"properties":{"t":{"$ref":"#/$defs/k"}}}"##,
    r##"{"$ref":"#/$defs/r1"}"##,
    r#"{"properties":{"t":{"const":"a"}},"title":"x","$comment":"y"}"#,
    // not exact
    r#"{"properties":{"t":{"const":"a"},"u":{"type":"integer"}}}"#,
    r#"{"properties":{"t":{"const":"a","maxLength":0}}}"#,
    r#"{"properties":{"t":{"const":"a"}},"minProperties":2}"#,
    r#"{"properties":{"t":{"const":"a"}},"required":["t","u"]}"#,
    r#"{"properties":{"t":{"const":"a"}},"required":["u"]}"#,
    r#"{"properties":{"t":{"const":"a"}},"format":"email"}"#,
    r#"{"properties":{"t":{"const":"a"}},"unevaluatedProperties":false}"#,
    r#"{"properties":{"t":{"const":"a"}},"additionalProperties":{"type":"integer"}}"#,
    r#"{"properties":{"t":{"const":"a"}},"patternProperties":{"^x":{"type":"string"}}}"#,
    r#"{"properties":{"t":{"const":"a"}},"dependentRequired":{"t":["u"]}}"#,
    r#"{"properties":{"t":{"const":"a"}},"propertyNames":{"maxLength":1}}"#,
    r#"{"properties":{"t":{"const":"a"}},"not":{"required":["x"]}}"#,
    r#"{"properties":{"t":{"const":"a","format":"email"}}}"#,
    r#"{"properties":{"t":false}}"#,
    r#"{"properties":{"t":true}}"#,
    r#"{"type":"string"}"#,
    r#"{"type":"object"}"#,
    r##"{"$ref":"#/$defs/r9"}"##,
    r#"{"properties":{"t":{"const":"a"}},"$id":"https://e/cond"}"#,
];

/// `$defs` every schema carries: an exact condition (c), a tag subschema
/// (k), and chains of `$ref`s alone to the exact condition, 8 long (r1,
/// within `through_refs`' hops) and 9 long (r9, past them).
fn defs() -> String {
    let mut d = vec![
        r##""c":{"properties":{"t":{"$ref":"#/$defs/k"}}}"##.to_string(),
        r#""k":{"const":"a"}"#.to_string(),
    ];
    for (name, len) in [("r", 8), ("s", 9)] {
        for i in 1..len {
            d.push(format!(
                r##""{name}{i}":{{"$ref":"#/$defs/{name}{}"}}"##,
                i + 1
            ));
        }
        d.push(format!(r##""{name}{len}":{{"$ref":"#/$defs/c"}}"##));
    }
    // r9 names the 9-long chain's head.
    d.push(r##""r9":{"$ref":"#/$defs/s1"}"##.to_string());
    format!(r#""$defs":{{{}}}"#, d.join(","))
}

const THENS: &[&str] = &[
    r#"{"required":["x"]}"#,
    r#"{"properties":{"x":{"type":"integer"}}}"#,
    "false",
    r#"{"properties":{"x":{"format":"email"}}}"#,
];

const ELSES: &[&str] = &[
    r#"{"required":["u"]}"#,
    r#"{"properties":{"x":{"type":"string"}}}"#,
    "false",
];

pub(crate) fn group(t: &mut Tally, label: &str, f: impl FnOnce(&mut Tally)) {
    let save = std::mem::replace(&mut t.label, label.to_string());
    f(t);
    t.label = save;
}

/// One `if` of every shape on condition `c`.
fn ifs(c: &str) -> Vec<String> {
    let mut v = vec![format!(r#""if":{c}"#)];
    for th in THENS {
        v.push(format!(r#""if":{c},"then":{th}"#));
        for el in ELSES {
            v.push(format!(r#""if":{c},"then":{th},"else":{el}"#));
        }
    }
    for el in ELSES {
        v.push(format!(r#""if":{c},"else":{el}"#));
    }
    v
}

fn conditions(t: &mut Tally) {
    let d = defs();
    let i = insts();
    for c in CONDS {
        for body in ifs(c) {
            for s in [
                format!("{{{body},{d}}}"),
                format!(r#"{{{body},"unevaluatedProperties":false,{d}}}"#),
                format!(r#"{{"properties":{{"x":{{"type":"integer"}}}},{body},{d}}}"#),
            ] {
                check(t, &[("https://jsc.invalid/s.json", &s)], &i);
            }
        }
    }
}

/// An `allOf` of `if`s on one tag (`all_of_by`), and its neighbours that do
/// not qualify: an entry with `else`, a `$ref` to the `if`, another keyword
/// beside the `if`, one `if` alone, tags that differ, types alone.
fn all_ofs(t: &mut Tally) {
    let d = defs();
    let i = insts();
    let e = |k: &str, then: &str| {
        format!(r#"{{"if":{{"properties":{{"t":{{"const":{k}}}}}}},"then":{then}}}"#)
    };
    let er = |k: &str, then: &str| {
        format!(
            r#"{{"if":{{"properties":{{"t":{{"const":{k}}}}},"required":["t"]}},"then":{then}}}"#
        )
    };
    let lists: Vec<Vec<String>> = vec![
        vec![e("\"a\"", r#"{"required":["x"]}"#), e("\"b\"", r#"{"properties":{"x":{"type":"string"}}}"#)],
        vec![e("\"a\"", "false"), e("\"b\"", "false"), e("\"c\"", "false"), e("1", "false")],
        vec![er("\"a\"", r#"{"required":["x"]}"#), er("\"b\"", r#"{"required":["u"]}"#), e("1", r#"{"minProperties":3}"#)],
        vec![e("\"a\"", r#"{"required":["x"]}"#), r#"{"required":["t"]}"#.into(), e("\"b\"", r#"{"properties":{"x":{"format":"email"}}}"#)],
        vec![e("\"a\"", r#"{"required":["x"]}"#), format!(r#"{{"if":{{"properties":{{"t":{{"const":"b"}}}}}},"then":false,"else":{{"required":["u"]}}}}"#), e("\"c\"", "false")],
        vec![e("\"a\"", r#"{"required":["x"]}"#), format!(r##"{{"$ref":"#/$defs/ib"}}"##), e("\"c\"", "false")],
        vec![e("\"a\"", r#"{"required":["x"]}"#), format!(r#"{{"type":"object","if":{{"properties":{{"t":{{"const":"b"}}}}}},"then":false}}"#), e("\"c\"", "false")],
        vec![e("\"a\"", r#"{"required":["x"]}"#), r#"{"minProperties":1}"#.into()],
        vec![e("\"a\"", r#"{"required":["x"]}"#), r#"{"if":{"properties":{"u":{"const":"b"}}},"then":false}"#.into(), r#"{"if":{"properties":{"u":{"const":"z"}}},"then":{"required":["x"]}}"#.into()],
        vec![r#"{"if":{"type":"string"},"then":{"minLength":2}}"#.into(), r#"{"if":{"type":"object"},"then":{"required":["t"]}}"#.into(), e("\"a\"", r#"{"required":["x"]}"#), e("\"b\"", "false")],
        vec![e("\"a\"", r#"{"required":["x"]}"#), r#"{"if":{"properties":{"t":{"const":"b"}}},"then":false,"title":"t","$comment":"c"}"#.into(), e("\"c\"", "false")],
        vec![e("\"a\"", r#"{"required":["x"]}"#), r#"{"if":{"properties":{"t":{"const":"b"}}},"then":false,"$id":"https://e/inner"}"#.into(), e("\"c\"", "false")],
        vec![r#"{"if":{"properties":{"t":{"const":"a"},"x":{"type":"integer"}}},"then":{"required":["u"]}}"#.into(), e("\"b\"", "false"), e("\"c\"", "false")],
        vec![e("\"a\"", r#"{"required":["x"]}"#), r#"{"if":{"properties":{"t":{"const":"b"}}},"then":false,"format":"email"}"#.into(), e("\"c\"", "false")],
        vec![e("\"a\"", r#"{"required":["x"]}"#), r#"{"if":{"properties":{"t":{"const":"b"}}},"then":false,"unevaluatedProperties":true}"#.into(), e("\"c\"", "false")],
        vec![e("\"a\"", "true"), e("\"b\"", "true")],
        vec![r#"{"if":{"properties":{"t":{"enum":["a","b"]}}},"then":{"required":["x"]}}"#.into(), r#"{"if":{"properties":{"t":{"enum":["b","c"]}}},"then":{"required":["u"]}}"#.into()],
    ];
    let ib = r#""ib":{"if":{"properties":{"t":{"const":"b"}}},"then":false}"#;
    let dd = d.replacen(r#""$defs":{"#, &format!(r#""$defs":{{{ib},"#), 1);
    for l in &lists {
        let all = format!(r#""allOf":[{}]"#, l.join(","));
        for s in [
            format!("{{{all},{dd}}}"),
            format!(r#"{{{all},"unevaluatedProperties":false,{dd}}}"#),
            format!(r#"{{{all},"properties":{{"x":true}},"unevaluatedProperties":false,{dd}}}"#),
            format!(r#"{{"type":"object",{all},"required":["t"],{dd}}}"#),
        ] {
            check(t, &[("https://jsc.invalid/s.json", &s)], &i);
        }
    }
    // Many entries, as a schema generated for a tagged union writes them.
    let many: Vec<String> = (0..40)
        .map(|k| format!(r#"{{"if":{{"properties":{{"t":{{"const":"T{k}"}}}}}},"then":{{"properties":{{"x":{{"minimum":{k}}}}}}}}}"#))
        .collect();
    let s = format!(r#"{{"allOf":[{}]}}"#, many.join(","));
    let mut mi = i.clone();
    for k in [0, 7, 39, 40] {
        for x in [0, 7, 50] {
            mi.push(format!(r#"{{"t":"T{k}","x":{x}}}"#));
        }
    }
    check(t, &[("https://jsc.invalid/s.json", &s)], &mi);
}

/// Placements: inside members and items, a `$ref`, `anyOf`, `oneOf`, `not`,
/// `contains`, `dependentSchemas`, a dynamic program, draft 2019-09 and
/// draft 7 (`definitions`; `$ref` alone).
fn placements(t: &mut Tally) {
    let bare = insts();
    let wrap = |w: &str| -> Vec<String> { bare.iter().map(|i| w.replace("{}", i)).collect() };
    let xi: Vec<String> = [wrap(r#"{"o":{}}"#), wrap("[{}]"), wrap("[{},{}]")].concat();
    let ifc = r#"{"if":{"properties":{"t":{"const":"a"}}},"then":{"required":["x"]},"else":{"required":["u"]}}"#;
    let all = r#"{"allOf":[{"if":{"properties":{"t":{"const":"a"}}},"then":{"required":["x"]}},{"if":{"properties":{"t":{"const":"b"}}},"then":{"properties":{"x":{"type":"string"}}}}]}"#;
    for sc in [ifc, all] {
        let list: Vec<(String, Vec<String>)> = vec![
            (
                format!(r#"{{"properties":{{"o":{sc}}},"items":{sc}}}"#),
                xi.clone(),
            ),
            (
                format!(
                    r##"{{"properties":{{"o":{{"$ref":"#/$defs/t"}}}},"items":{{"$ref":"#/$defs/t"}},"$defs":{{"t":{sc}}}}}"##
                ),
                xi.clone(),
            ),
            (
                format!(r#"{{"anyOf":[{sc},{{"type":"string"}}]}}"#),
                bare.clone(),
            ),
            (
                format!(r#"{{"oneOf":[{sc},{{"required":["t"]}}]}}"#),
                bare.clone(),
            ),
            (format!(r#"{{"not":{sc}}}"#), bare.clone()),
            (
                format!(
                    r#"{{"if":{sc},"then":{{"required":["z"]}},"else":{{"maxProperties":1}}}}"#
                ),
                bare.clone(),
            ),
            (
                format!(r#"{{"contains":{sc},"minContains":2}}"#),
                wrap("[{},{}]"),
            ),
            (
                format!(r#"{{"dependentSchemas":{{"t":{sc}}}}}"#),
                bare.clone(),
            ),
            (
                format!(r#"{{"properties":{{"o":{sc}}},"unevaluatedProperties":false}}"#),
                xi.clone(),
            ),
            (
                format!(r#"{{"items":{sc},"unevaluatedItems":false}}"#),
                xi.clone(),
            ),
            (
                format!(
                    r##"{{"$id":"https://e/d","$dynamicAnchor":"n","properties":{{"o":{{"$dynamicRef":"#n"}}}},"allOf":[{sc}]}}"##
                ),
                [bare.clone(), wrap(r#"{"o":{}}"#), wrap(r#"{"o":{"o":{}}}"#)].concat(),
            ),
            (
                format!(
                    r##"{{"$schema":"https://json-schema.org/draft/2019-09/schema","$id":"https://e/r","$recursiveAnchor":true,"properties":{{"o":{{"$recursiveRef":"#"}}}},"allOf":[{sc}]}}"##
                ),
                [bare.clone(), wrap(r#"{"o":{}}"#)].concat(),
            ),
            (
                format!(
                    r##"{{"$schema":"http://json-schema.org/draft-07/schema#","properties":{{"o":{{"$ref":"#/definitions/t"}}}},"items":{sc},"definitions":{{"t":{sc}}}}}"##
                ),
                xi.clone(),
            ),
        ];
        for (s, i) in list {
            check(t, &[("https://jsc.invalid/s.json", &s)], &i);
        }
    }
}

pub fn cases53(t: &mut Tally) {
    group(
        t,
        "r53 conditions (exact and near, x if shapes x parents)",
        conditions,
    );
    group(t, "r53 allOf of ifs (qualifying and not)", all_ofs);
    group(
        t,
        "r53 placements (applicators, dynamic, drafts)",
        placements,
    );
}
