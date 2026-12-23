//! Round 61's hand-written cases: what the plain
//! passes over an object's members change. A member's value is checked
//! against one word beside its name (a type; a subschema, behind a `$ref`
//! alone or not, of assertions alone or not; or that the object has
//! patterns), a name of another length than every name's is missed before
//! its head is taken, `required` is one mask, a deferred container waits
//! with its word alone, and a failing check is kept in one word. These
//! cases give a member every kind of subschema, itself and behind one,
//! two and three `$ref`s alone (into another document too), in objects
//! that take the plain passes and in objects one keyword away from them,
//! in every position and draft, against members of every type (numbers in
//! every form), more than four containers, missing and present `required`
//! names with members that fail around them; objects of 64, 65 and 66
//! names; names whose lengths agree modulo 64; and members followed to the
//! depth bound.

use super::r32::{Deep, deep_on};
use super::r53::group;
use super::{Tally, check};

/// Subschemas of a member.
const SUBS: &[&str] = &[
    "true",
    "false",
    "{}",
    r#"{"title":"t"}"#,
    r#"{"format":"email"}"#,
    r#"{"type":"null"}"#,
    r#"{"type":"boolean"}"#,
    r#"{"type":"integer"}"#,
    r#"{"type":"number"}"#,
    r#"{"type":"string"}"#,
    r#"{"type":"array"}"#,
    r#"{"type":"object"}"#,
    r#"{"type":["integer","null"]}"#,
    r#"{"type":["integer","number"]}"#,
    r#"{"type":["string","array","object"]}"#,
    r#"{"type":["null","boolean","number","string","array","object"]}"#,
    r#"{"type":"string","minLength":2}"#,
    r#"{"type":"string","pattern":"^a"}"#,
    r#"{"type":"string","format":"date","maxLength":1}"#,
    r#"{"type":"string","minLength":2,"pattern":"^a","enum":["ab","b"]}"#,
    r#"{"minimum":2}"#,
    r#"{"type":"integer","minimum":2,"maximum":4,"multipleOf":2}"#,
    r#"{"uniqueItems":true}"#,
    r#"{"type":"array","uniqueItems":true,"maxItems":2}"#,
    r#"{"maxItems":1,"uniqueItems":true,"minItems":1}"#,
    r#"{"const":{"x":1}}"#,
    r#"{"enum":[1,"ab",[1,1],null]}"#,
    r#"{"type":"object","maxProperties":1,"minProperties":1}"#,
    r#"{"type":"object","required":["x"]}"#,
    r#"{"properties":{"x":{"type":"integer"}}}"#,
    r#"{"type":["object","string"],"properties":{"x":{"minimum":2}},"minLength":2}"#,
    r#"{"items":{"type":"integer"}}"#,
    r#"{"anyOf":[{"type":"string"},{"minimum":2}]}"#,
    r#"{"not":{"type":["string","object"]}}"#,
    r#"{"allOf":[{"type":["integer","object"]},{"minimum":1}],"maximum":3}"#,
];

/// Values of a member.
const VALUES: &[&str] = &[
    "null",
    "true",
    "0",
    "2",
    "2.0",
    "2.5",
    "-0.0",
    "1e400",
    "1e-400",
    "12345678901234567890123",
    "1234567890123456789012.5",
    "4e0",
    r#""""#,
    r#""ab""#,
    r#""ab""#,
    r#""b""#,
    "[]",
    "[1,1]",
    "[1,2,1.0]",
    r#"["s"]"#,
    "{}",
    r#"{"x":1}"#,
    r#"{"x":"s"}"#,
    r#"{"x":3,"y":1}"#,
];

/// The ways a member comes to its subschema: `0` itself; `1` to `3` that
/// many `$ref`s alone; `4` a `$ref` beside an assertion; `5` a `$ref` alone
/// with a title; `6` a `$ref` into the other document; `7` through there to
/// another `$ref` alone.
const WAYS: usize = 8;

fn member(way: usize) -> &'static str {
    match way {
        0 => "",
        1 => r##"{"$ref":"#/$defs/s"}"##,
        2 => r##"{"$ref":"#/$defs/r1"}"##,
        3 => r##"{"$ref":"#/$defs/r2"}"##,
        4 => r##"{"$ref":"#/$defs/s","maximum":3}"##,
        5 => r##"{"$ref":"#/$defs/s","title":"t"}"##,
        6 => r##"{"$ref":"other.json#/$defs/s"}"##,
        _ => r##"{"$ref":"other.json#/$defs/r"}"##,
    }
}

fn instances() -> Vec<String> {
    let mut v: Vec<String> = vec!["{}".into(), "1".into(), "[]".into()];
    for x in VALUES {
        v.push(format!(r#"{{"a":{x}}}"#));
        v.push(format!(r#"{{"n":1,"a":{x}}}"#));
        v.push(format!(r#"{{"a":{x},"z":{x},"n":"s"}}"#));
    }
    for (i, x) in VALUES.iter().enumerate().step_by(3) {
        let y = VALUES[(i * 7 + 5) % VALUES.len()];
        v.push(format!(r#"{{"z":{x},"a":{y},"b":{x},"n":1,"q":{y}}}"#));
        // Past the buffer of four containers.
        v.push(format!(
            r#"{{"c1":[],"c2":{{"x":1}},"c3":[1],"a":{x},"c4":{{}},"c5":[1,1],"z":{y},"n":0,"c6":{{"x":"s"}}}}"#
        ));
        v.push(format!(
            r#"{{"c1":[1],"c2":{{"x":2}},"c3":[1],"c4":{{"x":2}},"a":{{"x":2}},"b":[1],"c5":{x},"n":{y}}}"#
        ));
    }
    v
}

/// The objects around a member `m`: the plain passes', then one keyword
/// away from them.
fn objects(m: &str) -> Vec<String> {
    [
        r#"{"properties":{"a":M}}"#,
        r#"{"properties":{"a":M,"b":M},"additionalProperties":false}"#,
        r#"{"type":"object","properties":{"b":true},"additionalProperties":M}"#,
        r#"{"additionalProperties":M}"#,
        r#"{"properties":{"a":M},"required":["n"]}"#,
        r#"{"properties":{"a":M,"n":{"type":"integer"}},"required":["a","n"],"additionalProperties":M}"#,
        r#"{"type":"object","properties":{"a":M,"n":{"type":"integer"}},"required":["n","q"],"minProperties":1}"#,
        r#"{"properties":{"a":M},"patternProperties":{"^[ac]":M,"z":false}}"#,
        r#"{"properties":{"a":M},"patternProperties":{"^z":{"type":"integer"}},"required":["n"],"additionalProperties":M}"#,
        // Not plain.
        r#"{"properties":{"a":M},"propertyNames":{"maxLength":1}}"#,
        r#"{"properties":{"a":M},"dependentRequired":{"a":["n"]},"additionalProperties":M}"#,
        r#"{"properties":{"a":M},"dependentSchemas":{"a":{"required":["n"]}}}"#,
        r#"{"properties":{"a":M},"unevaluatedProperties":false}"#,
        r#"{"allOf":[{"properties":{"a":M},"required":["n"]}],"unevaluatedProperties":M}"#,
    ]
    .iter()
    .map(|s| s.replace('M', m))
    .collect()
}

/// The positions an object takes.
fn parents(x: &str) -> Vec<String> {
    vec![
        x.to_string(),
        format!(r#"{{"not":{x}}}"#),
        format!(r#"{{"anyOf":[{x},{{"maxProperties":1}}]}}"#),
        format!(r##"{{"$ref":"#/$defs/o","$defs":{{"o":{x}}}}}"##),
    ]
}

/// `x` (a schema object) with the definitions `s` is reached through.
fn with_defs(x: &str, s: &str) -> String {
    let defs = format!(r##""s":{s},"r1":{{"$ref":"#/$defs/s"}},"r2":{{"$ref":"#/$defs/r1"}}"##);
    match x.find(r#""$defs":{"#) {
        Some(i) => format!("{}{defs},{}", &x[..i + 9], &x[i + 9..]),
        None => format!(r#"{},"$defs":{{{defs}}}}}"#, &x[..x.len() - 1]),
    }
}

fn run(t: &mut Tally, x: &str, s: &str, ii: &[String]) {
    let other = format!(r##"{{"$defs":{{"s":{s},"r":{{"$ref":"#/$defs/s"}}}}}}"##);
    check(
        t,
        &[
            ("https://jsc.invalid/s.json", &with_defs(x, s)),
            ("https://jsc.invalid/other.json", &other),
        ],
        ii,
    );
}

/// Every subschema by every way, in every object at the root, and in the
/// other positions for some.
fn members(t: &mut Tally) {
    let ii = instances();
    for (i, s) in SUBS.iter().enumerate() {
        for way in 0..WAYS {
            let m = if way == 0 { s } else { member(way) };
            for (j, x) in objects(m).iter().enumerate() {
                if (i + way + j) % 3 == 0 {
                    for p in parents(x) {
                        run(t, &p, s, &ii);
                    }
                } else {
                    run(t, x, s, &ii);
                }
            }
        }
    }
}

/// A program with a dynamic scope, and drafts 2019-09 and 7.
fn drafts(t: &mut Tally) {
    let ii = instances();
    for s in SUBS {
        for way in 0..4 {
            let m = if way == 0 { s } else { member(way) };
            for x in [
                format!(
                    r##"{{"$dynamicAnchor":"n","properties":{{"a":{m},"z":{{"$dynamicRef":"#n"}}}},"required":["n"]}}"##
                ),
                format!(
                    r##"{{"$schema":"https://json-schema.org/draft/2019-09/schema","$recursiveAnchor":true,"properties":{{"a":{m},"z":{{"$recursiveRef":"#"}}}}}}"##
                ),
                format!(
                    r##"{{"$schema":"https://json-schema.org/draft/2019-09/schema","properties":{{"a":{m}}},"required":["n"],"additionalProperties":{m}}}"##
                ),
                format!(
                    r##"{{"$schema":"http://json-schema.org/draft-07/schema#","properties":{{"a":{m}}},"required":["n"]}}"##
                ),
                format!(
                    r##"{{"$schema":"http://json-schema.org/draft-07/schema#","properties":{{"a":{m}}},"dependencies":{{"a":["n"]}}}}"##
                ),
            ] {
                run(t, &x, s, &ii);
            }
        }
    }
}

/// Two members' subschemas that fail together with `required`: the errors'
/// order and number.
fn pairs(t: &mut Tally) {
    let ii = instances();
    for (i, s) in SUBS.iter().enumerate() {
        for (j, u) in SUBS.iter().enumerate() {
            if (i * 5 + j) % 4 != 0 {
                continue;
            }
            let x = format!(
                r##"{{"properties":{{"a":{{"$ref":"#/$defs/s"}},"z":{u},"b":{u}}},"additionalProperties":{{"$ref":"#/$defs/r1"}},"required":["q","n"]}}"##
            );
            run(t, &x, s, &ii);
        }
    }
}

/// Names by the number of them and their lengths: 63 to 66 names, read by
/// `required` or not; names of lengths equal modulo 64; the empty name.
fn names(t: &mut Tally) {
    for count in [1, 7, 8, 9, 63, 64, 65, 66, 130] {
        let name = |i: usize| format!("k{i}");
        let props: Vec<String> = (0..count)
            .map(|i| format!("\"{}\":{}", name(i), SUBS[(i * 3 + 5) % SUBS.len()]))
            .collect();
        let props = props.join(",");
        let all = |v: &dyn Fn(usize) -> &'static str, skip: usize| {
            let m: Vec<String> = (0..count + 2)
                .filter(|&i| i != skip)
                .map(|i| format!("\"{}\":{}", name(i), v(i)))
                .collect();
            format!("{{{}}}", m.join(","))
        };
        let mut ii = vec!["{}".to_string()];
        for skip in [0, 1, count / 2, count - 1, count, 999] {
            for k in 0..VALUES.len() {
                ii.push(all(&|_| VALUES[k], skip));
            }
            ii.push(all(&|i| VALUES[(i * 5) % VALUES.len()], skip));
        }
        let req: Vec<String> = (0..count).map(|i| format!("\"{}\"", name(i))).collect();
        let last = name(count - 1);
        for x in [
            format!(r#"{{"properties":{{{props}}}}}"#),
            format!(r#"{{"properties":{{{props}}},"additionalProperties":false}}"#),
            format!(r#"{{"properties":{{{props}}},"required":["{last}"]}}"#),
            format!(
                r#"{{"properties":{{{props}}},"required":[{}]}}"#,
                req.join(",")
            ),
            format!(r#"{{"required":[{}]}}"#, req.join(",")),
            format!(
                r#"{{"properties":{{{props}}},"required":["{last}"],"patternProperties":{{"1$":{{"type":"integer"}}}}}}"#
            ),
            format!(r#"{{"properties":{{{props}}},"unevaluatedProperties":false}}"#),
        ] {
            run(t, &x, "true", &ii);
        }
    }
    // Lengths: every name of `lens` a property in turn, every other given.
    let lens = [
        0usize, 1, 2, 8, 9, 16, 17, 63, 64, 65, 66, 72, 73, 80, 81, 127, 128, 129, 192, 193,
    ];
    let of = |n: usize, c: char| std::iter::repeat_n(c, n).collect::<String>();
    let mut ii = vec!["{}".to_string()];
    for &n in &lens {
        for c in ['a', 'b'] {
            for v in ["1", "\"s\"", "[]"] {
                ii.push(format!("{{\"{}\":{v}}}", of(n, c)));
            }
        }
    }
    let every: Vec<String> = lens
        .iter()
        .map(|&n| format!("\"{}\":1", of(n, 'a')))
        .collect();
    ii.push(format!("{{{}}}", every.join(",")));
    for (i, &n) in lens.iter().enumerate() {
        let (one, two) = (of(n, 'a'), of(lens[(i + 5) % lens.len()], 'b'));
        for x in [
            format!(
                r#"{{"properties":{{"{one}":{{"type":"integer"}}}},"additionalProperties":false}}"#
            ),
            format!(
                r#"{{"properties":{{"{one}":{{"type":"integer"}},"{two}":{{"type":"string"}}}},"required":["{one}"]}}"#
            ),
            format!(r#"{{"required":["{one}"],"additionalProperties":{{"type":"integer"}}}}"#),
        ] {
            run(t, &x, "true", &ii);
        }
    }
}

/// Members followed through `$ref`s alone to the depth bound, by the plain
/// passes of both evaluators, and in objects that defer them.
const DEEP: &[Deep] = &[
    Deep {
        label: "M1 member, $ref alone",
        schema: r##"{"$ref":"#/$defs/n","$defs":{"n":{"type":"object","properties":{"c":{"$ref":"#/$defs/n"},"s":{"$ref":"#/$defs/s"},"l":{"$ref":"#/$defs/l"}}},"s":{"type":"string"},"l":{"maxLength":1}}}"##,
        pre: r#"{"c":"#,
        post: "}",
        outer: ("", ""),
        valid: r#"{"s":"x","l":"x"}"#,
        others: &[
            "1",
            r#"{"s":1}"#,
            r#"{"l":"xx","s":2}"#,
            r#"{"c":{"s":"x"}}"#,
        ],
    },
    Deep {
        label: "M2 deferred member, $ref alone",
        schema: r##"{"$ref":"#/$defs/n","$defs":{"n":{"type":"object","required":["k"],"properties":{"c":{"$ref":"#/$defs/n"},"k":{"$ref":"#/$defs/s"}}},"s":{"type":"integer"}}}"##,
        pre: r#"{"k":1,"c":"#,
        post: "}",
        outer: ("", ""),
        valid: r#"{"k":2}"#,
        others: &["1", r#"{"k":"s"}"#, "{}"],
    },
    Deep {
        label: "M3 past the buffer",
        schema: r##"{"$ref":"#/$defs/n","$defs":{"n":{"type":["object","array"],"required":["k"],"additionalProperties":{"$ref":"#/$defs/n"},"properties":{"k":{"type":"integer"}}}}}"##,
        pre: r#"{"a":[],"b":[],"d":[],"e":[],"c":"#,
        post: r#","k":1}"#,
        outer: ("", ""),
        valid: r#"{"k":2}"#,
        others: &["[]", "1", r#"{"k":"s"}"#, "{}"],
    },
    Deep {
        label: "M4 two $refs alone",
        schema: r##"{"$ref":"#/$defs/n","$defs":{"n":{"type":"object","properties":{"c":{"$ref":"#/$defs/r"},"s":{"$ref":"#/$defs/q"}}},"r":{"$ref":"#/$defs/n"},"q":{"$ref":"#/$defs/s"},"s":{"type":"string"}}}"##,
        pre: r#"{"c":"#,
        post: "}",
        outer: ("", ""),
        valid: r#"{"s":"x"}"#,
        others: &["1", r#"{"s":1}"#],
    },
    Deep {
        label: "M5 no $ref",
        schema: r##"{"type":"object","properties":{"c":{"$ref":"#","minProperties":0},"s":{"type":"string","minLength":1},"t":{"type":"string"}}}"##,
        pre: r#"{"c":"#,
        post: "}",
        outer: ("", ""),
        valid: r#"{"s":"x","t":"y"}"#,
        others: &["1", r#"{"s":""}"#, r#"{"t":1}"#],
    },
    Deep {
        label: "M6 patterns",
        schema: r##"{"$ref":"#/$defs/n","$defs":{"n":{"type":"object","properties":{"s":{"$ref":"#/$defs/s"}},"patternProperties":{"^c":{"$ref":"#/$defs/n"}},"additionalProperties":{"$ref":"#/$defs/s"}},"s":{"type":"string"}}}"##,
        pre: r#"{"c":"#,
        post: "}",
        outer: ("", ""),
        valid: r#"{"s":"x"}"#,
        others: &["1", r#"{"s":1}"#, r#"{"z":1}"#],
    },
    Deep {
        label: "M7 under anyOf",
        schema: r##"{"$ref":"#/$defs/n","$defs":{"n":{"anyOf":[{"properties":{"c":{"$ref":"#/$defs/n"},"s":{"$ref":"#/$defs/s"}},"type":"object"},{"type":"null"}]},"s":{"type":"string"}}}"##,
        pre: r#"{"c":"#,
        post: "}",
        outer: ("", ""),
        valid: r#"{"s":"x"}"#,
        others: &["1", r#"{"s":1}"#, "null"],
    },
];

pub fn cases61(t: &mut Tally) {
    group(t, "r61 members: every subschema, way and object", members);
    group(t, "r61 drafts and a dynamic scope", drafts);
    group(t, "r61 pairs of failing members", pairs);
    group(t, "r61 names: number and lengths", names);
    group(t, "r61 members at the depth bound", |t| deep_on(t, DEEP));
}

/// The depths the first part leaves out (found by controls 8 and 9, which it
/// did not catch): the same objects one level deeper (the root a `$ref` alone
/// to a `$ref` alone), so that one of them lies at each depth up to the
/// bound, the last level before it too.
const SHIFTED: &[Deep] = &[
    Deep {
        label: "M1s member, $ref alone, one deeper",
        schema: r##"{"$ref":"#/$defs/z","$defs":{"z":{"$ref":"#/$defs/n"},"n":{"type":"object","properties":{"c":{"$ref":"#/$defs/n"},"s":{"$ref":"#/$defs/s"},"l":{"$ref":"#/$defs/l"},"m":{"maxLength":1},"o":{"$ref":"#/$defs/o"}}},"s":{"type":"string"},"l":{"maxLength":1},"o":{"minProperties":1,"type":"object"}}}"##,
        pre: r#"{"c":"#,
        post: "}",
        outer: ("", ""),
        valid: r#"{"s":"x","l":"x","m":"x","o":{"a":1}}"#,
        others: &[
            "1",
            "{}",
            r#"{"l":"x"}"#,
            r#"{"s":"x"}"#,
            r#"{"m":"x"}"#,
            r#"{"o":{"a":1}}"#,
            r#"{"s":1}"#,
            r#"{"l":"xx","s":2}"#,
        ],
    },
    Deep {
        label: "M2s deferred member, one deeper",
        schema: r##"{"$ref":"#/$defs/z","$defs":{"z":{"$ref":"#/$defs/n"},"n":{"type":"object","required":["k"],"properties":{"c":{"$ref":"#/$defs/n"},"k":{"$ref":"#/$defs/s"},"a":{"$ref":"#/$defs/a"}}},"s":{"minimum":1},"a":{"type":"array","maxItems":1}}}"##,
        pre: r#"{"k":1,"c":"#,
        post: "}",
        outer: ("", ""),
        valid: r#"{"k":2,"a":[1]}"#,
        others: &[
            "1",
            r#"{"k":2}"#,
            r#"{"k":0}"#,
            "{}",
            r#"{"k":1,"a":[1,2]}"#,
        ],
    },
    Deep {
        label: "M3s past the buffer, one deeper",
        schema: r##"{"$ref":"#/$defs/z","$defs":{"z":{"$ref":"#/$defs/n"},"n":{"type":["object","array"],"required":["k"],"additionalProperties":{"$ref":"#/$defs/n"},"properties":{"k":{"$ref":"#/$defs/i"}}},"i":{"maximum":9}}}"##,
        pre: r#"{"a":[],"b":[],"d":[],"e":[],"c":"#,
        post: r#","k":1}"#,
        outer: ("", ""),
        valid: r#"{"k":2}"#,
        others: &["[]", "1", r#"{"k":10}"#, "{}"],
    },
    Deep {
        label: "M6s patterns, one deeper",
        schema: r##"{"$ref":"#/$defs/z","$defs":{"z":{"$ref":"#/$defs/n"},"n":{"type":"object","patternProperties":{"^c":{"$ref":"#/$defs/n"}},"additionalProperties":{"$ref":"#/$defs/s"}},"s":{"maxLength":1}}}"##,
        pre: r#"{"c":"#,
        post: "}",
        outer: ("", ""),
        valid: r#"{"s":"x"}"#,
        others: &["1", "{}", r#"{"s":"xx"}"#],
    },
];

/// Members that fail one of several patterns, so that the pattern's place in
/// the program is past the first, and one of several equal pairs.
fn places(t: &mut Tally) {
    let ii: Vec<String> = [
        r#"{"a":"q","b":"q","c":"q","d":"q","e":"q","r":"q"}"#,
        r#"{"a":"x","b":"q","c":"yy","d":"z","e":"wv","r":"q"}"#,
        r#"{"a":"x","b":"y","c":"z","d":"w","e":"v","r":"u"}"#,
        r#"{"r":"q","e":"w","d":"qqqqqq","c":1}"#,
        r#"{"u":[1,2,3,2,1],"v":[{"a":1},2,{"a":1.0}]}"#,
        r#"{"u":[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,17],"v":[1,1,1,1]}"#,
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    for extra in [
        "",
        r#","required":["a","zz"]"#,
        r#","dependentRequired":{"a":["zz"]}"#,
    ] {
        for add in [
            "true",
            r#"{"type":"string","pattern":"t$"}"#,
            r##"{"$ref":"#/$defs/s"}"##,
        ] {
            let x = format!(
                r##"{{"properties":{{"a":{{"type":"string","pattern":"^x"}},"b":{{"pattern":"^y"}},"c":{{"type":"string","pattern":"z","maxLength":1}},
                    "d":{{"pattern":"w$","enum":["w","z"],"maxLength":3}},"r":{{"$ref":"#/$defs/s"}},
                    "u":{{"uniqueItems":true,"maxItems":4}},"v":{{"type":"array","uniqueItems":true}}}},"additionalProperties":{add}{extra}}}"##
            );
            run(
                t,
                &x,
                r#"{"type":"string","pattern":"u|v","minLength":1}"#,
                &ii,
            );
        }
    }
}

pub fn cases61b(t: &mut Tally) {
    group(t, "r61b patterns and pairs by place", places);
    group(t, "r61b members at the depth bound, one deeper", |t| {
        deep_on(t, SHIFTED)
    });
}
