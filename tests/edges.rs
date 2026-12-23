//! Edge cases outside the suite, mostly numbers, each pinned to what the
//! tool does now.

use json_schema_check::registry::{parse, parse_options, parse_with};
use json_schema_check::{Registry, Schema};

/// The exact verdict, the same by both parses: the instance as
/// smalti-json's defaults parse it, and with every number's literal kept
/// (`keep_number_text`), by the full path and the quick one.
fn valid(schema: &str, instance: &str) -> bool {
    let mut reg = Registry::new();
    let root = reg.add("file:///s.json", schema.as_bytes()).unwrap();
    let s = Schema::compile(&reg, root).unwrap();
    let bytes = instance.as_bytes();
    let plain = parse(bytes).unwrap();
    let out = s.validate(plain.root());
    assert_eq!(s.is_valid(plain.root()), out.valid, "{schema} {instance}");
    let exact = parse_with(bytes, &parse_options().keep_number_text(true)).unwrap();
    assert_eq!(
        s.validate(exact.root()).valid,
        out.valid,
        "{schema} {instance}: with literals"
    );
    assert_eq!(s.is_valid(exact.root()), out.valid, "{schema} {instance}");
    out.valid
}

#[test]
fn integers_of_every_width() {
    let int = r#"{"type":"integer"}"#;
    assert!(valid(int, "1.0"));
    assert!(valid(int, "1e3"));
    assert!(valid(int, "123456789012345678901234567890123456789012345"));
    assert!(valid(int, "1e400"));
    assert!(valid(int, "1.5e400"));
    assert!(!valid(int, "1.5"));
    assert!(!valid(int, "1.0000000000000002"));
}

#[test]
fn exact_comparisons() {
    // 2^53 + 1 is not 2^53: an integer is never rounded to f64.
    assert!(!valid(
        r#"{"maximum":9007199254740992}"#,
        "9007199254740993"
    ));
    assert!(!valid(
        r#"{"maximum":9007199254740992.0}"#,
        "9007199254740993"
    ));
    assert!(valid(r#"{"maximum":1e400}"#, "1e399"));
    assert!(!valid(r#"{"exclusiveMaximum":1e400}"#, "1e400"));
    assert!(valid(r#"{"minimum":-1e400}"#, "-1e399"));
    assert!(valid(r#"{"const":1e400}"#, "10e399"));
    assert!(valid(
        r#"{"const":18446744073709551616}"#,
        "18446744073709551616.0"
    ));
    assert!(valid(r#"{"enum":[[1,{"a":2}]]}"#, r#"[1.0,{"a":2e0}]"#));
    assert!(!valid(r#"{"uniqueItems":true}"#, "[1e400, 10e399]"));
    // A float of at most 15 significant digits is its f64's shortest
    // spelling: 1e23 is 10^23, though its f64 is 99999999999999991611392.
    assert!(valid(r#"{"const":100000000000000000000000}"#, "1e23"));
    assert!(!valid(r#"{"maximum":99999999999999991611392}"#, "1e23"));
    assert!(valid(r#"{"multipleOf":7}"#, "7e22"));
}

#[test]
fn multiple_of_is_decimal() {
    assert!(valid(r#"{"multipleOf":0.01}"#, "19.99"));
    assert!(valid(r#"{"multipleOf":0.1}"#, "0.3"));
    assert!(!valid(r#"{"multipleOf":0.1}"#, "0.30000000000000004"));
    assert!(valid(r#"{"multipleOf":3}"#, "3e400"));
    assert!(!valid(r#"{"multipleOf":7}"#, "1e400"));
    assert!(valid(r#"{"multipleOf":1e-300}"#, "1e300"));
    assert!(valid(
        r#"{"multipleOf":123456789012345678901234567890}"#,
        "246913578024691357802469135780"
    ));
}

#[test]
fn numbers_as_written() {
    // A float too small for f64 rounds to 0, but 1e-400 is neither an
    // integer nor a multiple of 7 (FINDINGS.md, 1).
    assert!(!valid(r#"{"type":"integer"}"#, "1e-400"));
    assert!(!valid(r#"{"multipleOf":7}"#, "1e-400"));
    // Digits past f64's precision: 0.1000000000000000000001 rounds to the
    // f64 of 0.1, but is above 0.1, and no multiple of it.
    assert!(!valid(r#"{"maximum":0.1}"#, "0.1000000000000000000001"));
    assert!(!valid(r#"{"multipleOf":0.1}"#, "0.1000000000000000000001"));
    assert!(!valid(r#"{"const":0.1}"#, "0.1000000000000000000001"));
    // `1e41` is 10^41, below 10^41 + 1, though its f64 is above it.
    assert!(!valid(
        r#"{"minimum":100000000000000000000000000000000000000001}"#,
        "1e41"
    ));
    assert!(valid(
        r#"{"minimum":100000000000000000000000000000000000000000}"#,
        "1e41"
    ));
    // Floats whose f64s tie, or are integral, each decided on the parse
    // with smalti-json's defaults (`valid` checks it against the literals):
    // short ones by their f64's shortest spelling, long ones by the
    // literal that parse keeps (smalti-json's round 182).
    for (schema, instance, want) in [
        (r#"{"type":"integer"}"#, "1.0", true),
        (r#"{"maximum":0.1}"#, "0.1", true),
        (r#"{"const":0.1}"#, "0.1", true),
        (r#"{"multipleOf":0.1}"#, "0.3", true),
        (r#"{"enum":[1.5, 2]}"#, "1.5", true),
        (r#"{"type":"integer"}"#, "1.5", false),
        (r#"{"type":"integer"}"#, "3", true),
        (r#"{"maximum":0.1}"#, "0.2", false),
        (r#"{"minimum":0}"#, "0.5", true),
        (r#"{"multipleOf":0.1}"#, "0.35", false),
        (r#"{"multipleOf":2}"#, "3.5", false),
        (r#"{"enum":[0.5, 1.5]}"#, "2.5", false),
        (r#"{"uniqueItems":true}"#, "[0.5, 1.5]", true),
    ] {
        assert_eq!(valid(schema, instance), want, "{schema} {instance}");
    }
    assert!(!valid(r#"{"uniqueItems":true}"#, "[1, 1.0]"));
    assert!(valid(
        r#"{"uniqueItems":true}"#,
        "[1, 1.0000000000000000001]"
    ));
    assert!(!valid(
        r#"{"minimum":100000000000000000000000000000000000000001}"#,
        "100000000000000000000000000000000000000000"
    ));
}

#[test]
fn strings_count_code_points() {
    assert!(valid(r#"{"maxLength":1}"#, "\"\u{1F600}\""));
    assert!(valid(r#"{"maxLength":1}"#, r#""😀""#));
    assert!(!valid(r#"{"minLength":2}"#, "\"\u{1F600}\""));
}

#[test]
fn patterns_are_ecma_262_in_unicode_mode() {
    assert!(valid(r#"{"pattern":"^\\s$"}"#, "\"\u{3000}\""));
    assert!(!valid(r#"{"pattern":"^.$"}"#, "\"\u{2029}\""));
    assert!(valid(r#"{"pattern":"^\\cA$"}"#, r#""\u0001""#));
    // Lookaround, property escapes and bounded backreferences are matched.
    assert!(valid(r#"{"pattern":"(?=a)a"}"#, r#""ba""#));
    assert!(!valid(r#"{"pattern":"^(?!x-)"}"#, r#""x-a""#));
    assert!(valid(r#"{"pattern":"^\\p{Lu}\\p{Ll}+$"}"#, "\"\u{c9}lan\""));
    assert!(!valid(r#"{"pattern":"^(a|b)\\1$"}"#, r#""ab""#));
    assert!(valid(
        r#"{"patternProperties":{"^\\p{digit}+$":{"type":"string"}}}"#,
        "{\"\u{0664}\u{0662}\":\"x\",\"a\":1}"
    ));
    // A pattern that is not valid with the `u` flag is a compile error
    // that names the pattern and the rule.
    for (schema, rule) in [
        (r#"{"pattern":"a{"}"#, "only without the u flag"),
        (r#"{"patternProperties":{"\\_":true}}"#, "u flag"),
        (r#"{"pattern":"(a*)\\1"}"#, "backreference"),
        (r#"{"pattern":"("}"#, "pattern bytes"),
    ] {
        let mut reg = Registry::new();
        let root = reg.add("file:///s.json", schema.as_bytes()).unwrap();
        let e = Schema::compile(&reg, root).err().unwrap();
        assert!(
            e.message.contains("pattern \"") && e.message.contains(rule),
            "{schema}: {e}"
        );
    }
}

#[test]
fn locations_are_pointers() {
    let mut reg = Registry::new();
    let root = reg
        .add("file:///s.json", br##"{"$defs":{"n":{"type":"integer"}},"properties":{"a/b":{"items":{"$ref":"#/$defs/n"}}}}"##)
        .unwrap();
    let s = Schema::compile(&reg, root).unwrap();
    let doc = json_schema_check::registry::parse(br#"{"a/b":[1,"x"]}"#).unwrap();
    let out = s.validate(doc.root());
    assert_eq!(out.errors.len(), 1);
    let e = &out.errors[0];
    assert_eq!(e.instance_location(), "/a~1b/1");
    assert_eq!(e.keyword_location(), "/properties/a~1b/items/$ref/type");
    assert_eq!(
        e.absolute_keyword_location(),
        "file:///s.json#/$defs/n/type"
    );
}

#[test]
fn unresolvable_refs_are_compile_errors() {
    let mut reg = Registry::new();
    let root = reg
        .add(
            "file:///s.json",
            br#"{"$ref":"https://example.com/other.json"}"#,
        )
        .unwrap();
    let e = Schema::compile(&reg, root).err().unwrap();
    assert!(e.message.contains("never fetched"), "{e}");
}

#[test]
fn self_reference_without_progress_fails_cleanly() {
    std::thread::Builder::new()
        .stack_size(512 << 20)
        .spawn(|| assert!(!valid(r##"{"$ref":"#"}"##, "1")))
        .unwrap()
        .join()
        .unwrap();
}

/// The verdict holds back container-valued members until `required`
/// holds, four in a buffer and the rest found by a second pass; every
/// member is still evaluated, whichever part holds it.
#[test]
fn required_before_containers() {
    let schema = r#"{"properties":{"a":{"type":"array","items":{"type":"integer"}},"o":{"required":["x"]}},
        "additionalProperties":{"type":["array","object","string"],"items":false,"maxProperties":1},
        "required":["n"]}"#;
    // Six containers ahead of what each case adds.
    let members =
        |extra: &str| format!(r#"{{"c1":[],"c2":{{}},"s":"x","c3":[],"c4":{{}},"c5":[]{extra}}}"#);
    assert!(valid(
        schema,
        &members(r#","a":[1,2],"o":{"x":1},"n":"here""#)
    ));
    assert!(valid(schema, &members(r#","n":"y","c6":{"p":1},"c7":[]"#)));
    // `required` fails before any container is evaluated.
    assert!(!valid(schema, &members(r#","a":[1,2],"o":{"x":1}"#)));
    // A container past the buffer that fails.
    assert!(!valid(schema, &members(r#","n":"y","a2":[1]"#)));
    assert!(!valid(schema, &members(r#","n":"y","o":{"y":1}"#)));
    assert!(!valid(
        schema,
        &members(r#","n":"y","c6":{"p":1,"q":2},"c7":[]"#)
    ));
    assert!(!valid(schema, &members(r#","n":"y","a":[1,"x"]"#)));
    // A container in the buffer that fails.
    assert!(!valid(schema, r#"{"a":["x"],"n":"y"}"#));
    // A scalar that fails before `required` is looked at.
    assert!(!valid(schema, &members(r#","n":"y","s2":3"#)));
}

/// A member whose subschema is a `$ref` alone, followed when the schema is
/// compiled, meets the depth bound where a frame of its own would: of two
/// schemas whose members are evaluated alike, the one that takes the plain
/// passes over the members and the one that cannot (`dependentRequired`)
/// fail the same instances, with the same errors. From the root and from one
/// level deeper, so that an object lies at each depth up to the bound.
#[test]
fn member_references_at_the_depth_bound() {
    let schema = |root: &str, extra: &str| {
        format!(
            r##"{{"$ref":"#/$defs/{root}","$defs":{{"z":{{"$ref":"#/$defs/n"}},"s":{{"type":"string"}},"l":{{"maxLength":1}},"r":{{"$ref":"#/$defs/l"}},
                "n":{{"type":"object","properties":{{"c":{{"$ref":"#/$defs/n"}},"s":{{"$ref":"#/$defs/s"}},
                "l":{{"$ref":"#/$defs/l"}},"r":{{"$ref":"#/$defs/r"}}}}{extra}}}}}}}"##
        )
    };
    let run = move |root: &str| {
        let mut reg = Registry::new();
        let plain = schema(root, "");
        let plain = reg.add("file:///p.json", plain.as_bytes()).unwrap();
        let full = schema(root, r#","dependentRequired":{"z":["z"]}"#);
        let full = reg.add("file:///f.json", full.as_bytes()).unwrap();
        let plain = Schema::compile(&reg, plain).unwrap();
        let full = Schema::compile(&reg, full).unwrap();
        let (mut held, mut failed) = (0, 0);
        for n in (1..20).chain(1980..2080) {
            for leaf in [
                r#"{"s":"x","l":"x","r":"x"}"#,
                r#"{"s":"x","l":"x"}"#,
                r#"{"s":1,"l":"xx","r":"xx"}"#,
            ] {
                let text = format!(r#"{}{leaf}{}"#, r#"{"c":"#.repeat(n), "}".repeat(n));
                let doc =
                    parse_with(text.as_bytes(), &parse_options().depth_limit(20_000)).unwrap();
                let errors = |s: &Schema| -> Vec<String> {
                    let out = s.validate(doc.root());
                    assert_eq!(s.is_valid(doc.root()), out.valid, "{n} levels");
                    out.errors
                        .iter()
                        .map(|e| {
                            format!(
                                "{} {} {}",
                                e.instance_location(),
                                e.keyword_location(),
                                e.message()
                            )
                        })
                        .collect()
                };
                let (a, b) = (errors(&plain), errors(&full));
                assert_eq!(a, b, "{n} levels of {leaf}");
                if a.is_empty() {
                    held += 1;
                } else {
                    failed += 1;
                }
            }
        }
        // The bound lies among the depths tried.
        assert!(held > 19 && failed > 119, "{held} held, {failed} failed");
    };
    std::thread::Builder::new()
        .stack_size(512 << 20)
        .spawn(move || ["n", "z"].iter().for_each(|root| run(root)))
        .unwrap()
        .join()
        .unwrap();
}

/// A name is told from the names of an object by its length first, read
/// modulo 64: names 64 bytes apart are still told apart, in both modes.
#[test]
fn member_names_of_lengths_64_apart() {
    let long = "a".repeat(65);
    let schema = format!(
        r#"{{"properties":{{"a":{{"type":"integer"}},"{long}":{{"type":"null"}}}},"additionalProperties":false}}"#
    );
    assert!(valid(&schema, r#"{"a":1}"#));
    assert!(valid(&schema, &format!(r#"{{"a":1.0,"{long}":null}}"#)));
    assert!(!valid(&schema, r#"{"a":null}"#));
    assert!(!valid(&schema, &format!(r#"{{"{long}":1}}"#)));
    assert!(!valid(&schema, &format!(r#"{{"{}":1}}"#, "a".repeat(129))));
    assert!(!valid(
        &schema,
        &format!(r#"{{"{}b":null}}"#, "a".repeat(64))
    ));
    assert!(!valid(&schema, r#"{"":1}"#));
}

/// The verdict fails an object with fewer members than `required` has
/// distinct names before it looks a member up; a name written twice
/// counts once, and `dependentRequired` adds nothing to the count.
#[test]
fn required_counted_first() {
    let twice = r#"{"required":["a","b","a"],"properties":{"a":{"type":"string"}}}"#;
    assert!(valid(twice, r#"{"a":"x","b":1}"#));
    assert!(!valid(twice, r#"{"a":"x"}"#));
    assert!(!valid(twice, r#"{"a":1}"#));
    assert!(!valid(twice, "{}"));
    assert!(valid(twice, "[]"));
    let dependent = r#"{"required":["a"],"dependentRequired":{"a":["b","c"]}}"#;
    assert!(valid(dependent, r#"{"a":1,"b":2,"c":3}"#));
    assert!(!valid(dependent, r#"{"a":1,"b":2}"#));
    assert!(!valid(dependent, "{}"));
    // Enough members, a name still missing: the pass finds it.
    assert!(!valid(twice, r#"{"a":"x","c":1}"#));
    // Inside `anyOf` (the verdict's evaluator, muted with every error too).
    let any = r#"{"anyOf":[{"required":["a","b"]},{"required":["c"]}]}"#;
    assert!(valid(any, r#"{"c":1}"#));
    assert!(!valid(any, r#"{"a":1}"#));
}

/// `anyOf` and `oneOf` rule a branch out without evaluating it when an
/// assertion of its own fails (its `type`, the tag's `const` or `enum`, the
/// tag required but absent); the verdicts are those of evaluating every
/// branch.
#[test]
fn branches_ruled_out_by_a_tag() {
    let branches = r##"[
        {"type":"null"},
        {"type":"object","properties":{"kind":{"const":"a"},"x":{"type":"integer"}},"required":["kind","x"]},
        {"$ref":"#/$defs/b"},
        {"properties":{"kind":{"enum":["c","d"]},"y":{"type":"string"}},"required":["y"]},
        {"type":"string"}
    ]"##;
    let defs = r##""$defs":{"b":{"type":"object","properties":{"kind":{"$ref":"#/$defs/kb"}},"required":["kind"],"additionalProperties":false},"kb":{"const":"b"}}"##;
    let one = format!(r#"{{"oneOf":{branches},{defs}}}"#);
    let any = format!(r#"{{"anyOf":{branches},{defs}}}"#);
    for (instance, one_valid, any_valid) in [
        // The untyped branch accepts what is not an object.
        ("null", false, true),
        // A string matches the untyped branch too.
        (r#""s""#, false, true),
        ("1", true, true),
        (r#"{"kind":"a","x":1}"#, true, true),
        (r#"{"kind":"b"}"#, true, true),
        (r#"{"kind":"c","y":"z"}"#, true, true),
        (r#"{"y":"z"}"#, true, true),
        (r#"{"kind":"b","extra":1}"#, false, false),
        (r#"{"kind":"a","x":"no"}"#, false, false),
        (r#"{"kind":"d","y":"z","x":1}"#, true, true),
        (r#"{"kind":1}"#, false, false),
        (r#"{"kind":"a","x":1,"y":"z"}"#, true, true),
        (r#"{"kind":"c","x":1}"#, false, false),
    ] {
        assert_eq!(valid(&one, instance), one_valid, "oneOf {instance}");
        assert_eq!(valid(&any, instance), any_valid, "anyOf {instance}");
    }
}

/// Cases a review of the exact numbers found wrong (stage 1): duplicates
/// that a large array's hashing missed, and exponents past `i64`.
#[test]
fn numbers_at_the_limits() {
    let big = |a: &str, b: &str| format!("[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,{a},{b}]");
    let unique = r#"{"uniqueItems":true}"#;
    assert!(!valid(
        unique,
        &big("9007199254740993", "9007199254740993.0")
    ));
    assert!(!valid(
        unique,
        &big("200000000000000000000000000000000000000000", "2e41")
    ));
    assert!(valid(
        unique,
        &big("9007199254740993", "9007199254740992.0")
    ));
    assert!(valid(
        unique,
        &big("[9007199254740993]", "[9007199254740992.0]")
    ));
    assert!(!valid(
        unique,
        &big(
            "{\"a\":2e41}",
            "{\"a\":200000000000000000000000000000000000000000}"
        )
    ));
    assert!(!valid(r#"{"maximum":1e400}"#, "1e10000000000000000000"));
    assert!(valid(
        r#"{"exclusiveMinimum":1e400}"#,
        "1e10000000000000000000"
    ));
    assert!(valid(r#"{"multipleOf":2}"#, "1e10000000000000000000"));
    assert!(valid(r#"{"multipleOf":0.5}"#, "1e10000000000000000000"));
    assert!(!valid(r#"{"maximum":1e-10000000000000000000}"#, "1e-400"));
    assert!(!valid(
        r#"{"const":1e1152921504606846976}"#,
        "1e1152921504606846977"
    ));
    assert!(!valid(
        r#"{"const":0.5e1152921504606846977}"#,
        "5e1152921504606846975"
    ));
    assert!(valid(
        r#"{"const":0.5e1152921504606846977}"#,
        "5e1152921504606846976"
    ));
    assert!(!valid(
        r#"{"const":1e-1152921504606846976}"#,
        "1e-1152921504606846977"
    ));
    assert!(valid(r#"{"multipleOf":1e-2147483648}"#, "1e39"));
    assert!(!valid(r#"{"multipleOf":1e-2147483648}"#, "1e-2147483649"));
}

/// A schema document parsed with smalti-json's defaults decides exactly as
/// well: a short float by its `f64`'s shortest spelling, a long one by the
/// literal that parse keeps (smalti-json's round 182).
#[test]
fn schema_numbers_without_literals() {
    for (schema, verdicts) in [
        (&br#"{"multipleOf":0.1}"#[..], [true, false]),
        (
            &br#"{"multipleOf":0.1000000000000000000001}"#[..],
            [false, false],
        ),
        (&br#"{"multipleOf":0.05}"#[..], [true, true]),
    ] {
        let mut reg = Registry::new();
        let root = reg.add_document("file:///s.json", parse(schema).unwrap());
        let s = Schema::compile(&reg, root).unwrap();
        for (instance, verdict) in [&b"1"[..], b"0.35"].into_iter().zip(verdicts) {
            assert_eq!(s.is_valid(parse(instance).unwrap().root()), verdict);
        }
    }
}

/// An explicit exponent of 65,536 or more, which smalti-json's reader (as
/// core's) stops reading, with leading zeros that bring the value back:
/// its `f64` is not its value, and the literal decides.
#[test]
fn exponents_past_the_readers_cut() {
    let zeros = |n: usize| "0".repeat(n);
    // 1.5 x 10^630000, an integer; its f64 reads as 1.5.
    let big = format!("0.{}15e700000", zeros(69_999));
    // 1, read as 0.0.
    let one = format!("0.{}1e700000", zeros(699_999));
    // 10^6930299, read as 1e299.
    let huge = format!("0.{}1e7000000", zeros(69_700));
    assert!(valid(r#"{"type":"integer"}"#, &big));
    assert!(!valid(r#"{"const":1.5}"#, &big));
    assert!(!valid(r#"{"maximum":2}"#, &big));
    assert!(valid(r#"{"multipleOf":3}"#, &big));
    assert!(!valid(r#"{"maximum":1e300}"#, &huge));
    assert!(!valid(r#"{"const":1e299}"#, &huge));
    assert!(valid(r#"{"const":1}"#, &one));
    assert!(valid(r#"{"enum":[1]}"#, &one));
    assert!(valid(r#"{"minimum":1}"#, &one));
    assert!(!valid(r#"{"maximum":0.5}"#, &one));
    assert!(!valid(r#"{"uniqueItems":true}"#, &format!("[1, {one}]")));
}

/// Each draft's errors name its own keywords: draft 7's and 2019-09's
/// array `items` and `additionalItems`, draft 7's `dependencies` in both
/// forms, 2019-09's `$recursiveRef`, though each compiles to the form of a
/// 2020-12 keyword.
#[test]
fn drafts_name_their_own_keywords() {
    /// A schema, an instance, and each error's instance and keyword
    /// locations.
    type Case = (
        &'static str,
        &'static str,
        &'static [(&'static str, &'static str)],
    );
    let cases: &[Case] = &[
        (
            r#"{"$schema":"http://json-schema.org/draft-07/schema#","items":[{"type":"string"}],"additionalItems":{"type":"string"}}"#,
            "[1,2]",
            &[("/0", "/items/0/type"), ("/1", "/additionalItems/type")],
        ),
        (
            r#"{"$schema":"https://json-schema.org/draft/2019-09/schema","items":[{"type":"string"}],"additionalItems":false}"#,
            "[1,2]",
            &[("/0", "/items/0/type"), ("/1", "/additionalItems")],
        ),
        (
            r#"{"$schema":"http://json-schema.org/draft-07/schema#","dependencies":{"a":["b"],"c":{"required":["d"]}}}"#,
            r#"{"a":1,"c":2}"#,
            &[("", "/dependencies"), ("", "/dependencies/c/required")],
        ),
        (
            r##"{"$schema":"https://json-schema.org/draft/2019-09/schema","$recursiveAnchor":true,"properties":{"a":{"$recursiveRef":"#"}},"type":"object"}"##,
            r#"{"a":1}"#,
            &[("/a", "/properties/a/$recursiveRef/type")],
        ),
        (
            r#"{"prefixItems":[{"type":"number"}],"additionalItems":false}"#,
            r#"["x",2]"#,
            &[("/0", "/prefixItems/0/type")],
        ),
    ];
    for (schema, instance, want) in cases {
        let mut reg = Registry::new();
        let root = reg.add("file:///s.json", schema.as_bytes()).unwrap();
        let s = Schema::compile(&reg, root).unwrap();
        let doc = parse(instance.as_bytes()).unwrap();
        let out = s.validate(doc.root());
        let got: Vec<(String, String)> = out
            .errors
            .iter()
            .map(|e| (e.instance_location(), e.keyword_location()))
            .collect();
        let want: Vec<(String, String)> = want
            .iter()
            .map(|(i, k)| (i.to_string(), k.to_string()))
            .collect();
        assert_eq!(got, want, "{schema} {instance}");
    }
}

/// What a draft lacks is not read, and what differs between drafts
/// differs: `$ref` beside other keywords, `contains` and
/// `unevaluatedItems`, `$id` fragments, a schema without `$schema` read
/// as the dialect it is compiled as.
#[test]
fn drafts_read_their_own_rules() {
    let d7 = r#""$schema":"http://json-schema.org/draft-07/schema#""#;
    let d19 = r#""$schema":"https://json-schema.org/draft/2019-09/schema""#;
    let yes = |schema: String, instance: &str| valid(&schema, instance);
    // Draft 7: siblings of `$ref` are ignored; 2019-09 applies them.
    let refd = r##""definitions":{"s":{"type":"string"}},"$defs":{"s":{"type":"string"}}"##;
    assert!(yes(
        format!(r##"{{{d7},{refd},"$ref":"#/definitions/s","maxLength":1}}"##),
        r#""abc""#
    ));
    assert!(!yes(
        format!(r##"{{{d19},{refd},"$ref":"#/$defs/s","maxLength":1}}"##),
        r#""abc""#
    ));
    // Keywords a draft lacks.
    assert!(yes(
        format!(
            r#"{{{d7},"prefixItems":[false],"unevaluatedItems":false,"dependentRequired":{{"a":["b"]}}}}"#
        ),
        r#"[1]"#
    ));
    assert!(yes(
        format!(r#"{{{d7},"dependentRequired":{{"a":["b"]}},"minContains":5,"contains":{{}}}}"#),
        r#"{"a":1}"#
    ));
    assert!(yes(
        format!(r#"{{{d19},"prefixItems":[false],"dependencies":{{"a":["b"]}}}}"#),
        r#"[1]"#
    ));
    assert!(yes(
        format!(r#"{{{d19},"dependencies":{{"a":["b"]}}}}"#),
        r#"{"a":1}"#
    ));
    // `contains` evaluates items for `unevaluatedItems` in 2020-12 only.
    let c = r#""contains":{"type":"string"},"unevaluatedItems":false"#;
    assert!(yes(format!("{{{c}}}"), r#"["x"]"#));
    assert!(!yes(format!("{{{d19},{c}}}"), r#"["x"]"#));
    // Draft 7: an `$id` fragment is an anchor.
    assert!(!yes(
        format!(r##"{{{d7},"definitions":{{"a":{{"$id":"#n","type":"integer"}}}},"$ref":"#n"}}"##),
        "1.5"
    ));
    // A schema without `$schema`, compiled as draft 7.
    let mut reg = Registry::new();
    let root = reg
        .add(
            "file:///s.json",
            br#"{"items":[{"type":"string"}],"additionalItems":false}"#,
        )
        .unwrap();
    let s = Schema::compile_as(&reg, root, json_schema_check::registry::DRAFT_7).unwrap();
    assert!(!s.is_valid(parse(b"[\"x\",1]").unwrap().root()));
    assert!(s.is_valid(parse(b"[\"x\"]").unwrap().root()));
    // As 2020-12, `items` as an array is no schema.
    assert!(Schema::compile(&reg, root).is_err());
    // A document a draft 7 root refers to, without `$schema`: read as the
    // root's draft (an `$id` fragment is an anchor there, not in 2020-12).
    let mut reg = Registry::new();
    reg.add(
        "file:///other.json",
        br##"{"definitions":{"a":{"$id":"#n","type":"integer"}}}"##,
    )
    .unwrap();
    let root = reg
        .add(
            "file:///s.json",
            format!(r#"{{{d7},"$ref":"other.json#n"}}"#).as_bytes(),
        )
        .unwrap();
    let s = Schema::compile(&reg, root).unwrap();
    assert!(!s.is_valid(parse(b"1.5").unwrap().root()));
    assert!(s.is_valid(parse(b"1").unwrap().root()));
}

/// A custom metaschema loaded under one URI and named by its `$id`: the
/// index and the compiler read its dialect's draft alike (found by a fresh
/// review of the first form, where the index looked it up by retrieval URI
/// alone and read such schemas as 2020-12).
#[test]
fn custom_metaschemas_named_by_their_id() {
    // 2019-09: `$recursiveRef` reaches the outermost resource whose root
    // has `$recursiveAnchor`, which the index must have recorded.
    let mut reg = Registry::new();
    reg.add(
        "file:///meta.json",
        br#"{"$schema":"https://json-schema.org/draft/2019-09/schema","$id":"https://example.com/meta"}"#,
    )
    .unwrap();
    let root = reg
        .add(
            "file:///s.json",
            br##"{"$schema":"https://example.com/meta","$id":"http://ex/t.json","$recursiveAnchor":true,
                "anyOf":[{"type":"integer"},{"$ref":"inner.json"}],
                "$defs":{"inner":{"$id":"inner.json","$recursiveAnchor":true,"type":"object",
                                  "additionalProperties":{"$recursiveRef":"#"}}}}"##,
        )
        .unwrap();
    let s = Schema::compile(&reg, root).unwrap();
    assert!(s.is_valid(parse(br#"{"a":1}"#).unwrap().root()));
    assert!(!s.is_valid(parse(br#"{"a":"x"}"#).unwrap().root()));
    // Draft 7: an `$id` fragment is an anchor.
    let mut reg = Registry::new();
    reg.add(
        "file:///meta7.json",
        br##"{"$schema":"http://json-schema.org/draft-07/schema#","$id":"https://example.com/meta7"}"##,
    )
    .unwrap();
    let root = reg
        .add(
            "file:///s.json",
            br##"{"$schema":"https://example.com/meta7","definitions":{"a":{"$id":"#foo","type":"integer"}},"allOf":[{"$ref":"#foo"}]}"##,
        )
        .unwrap();
    let s = Schema::compile(&reg, root).unwrap();
    assert!(s.is_valid(parse(b"1").unwrap().root()));
    assert!(!s.is_valid(parse(b"\"s\"").unwrap().root()));
}

/// A subschema that takes no frame (`true`, `false`, `{}`, assertions
/// alone, a `$ref` alone) reports what it would report in one. With
/// `format` annotations collected every schema object takes its frame, so
/// the two runs must give the same errors in the same order; the count
/// pins each case to the failures it was written for.
#[test]
fn small_subschemas_report_as_in_a_frame() {
    use json_schema_check::{Options, Output};
    let cases: &[(&str, &str, usize)] = &[
        // Several ops of one subschema of assertions alone fail.
        (
            r#"{"properties":{"a":{"type":"string","const":"x","enum":["y"],"minLength":3,"maxLength":1}}}"#,
            r#"{"a":"zz"}"#,
            4,
        ),
        (
            r#"{"properties":{"a":{"type":"string","const":"x","enum":["y"],"minLength":3}}}"#,
            r#"{"a":5}"#,
            3,
        ),
        (
            r#"{"items":{"type":"integer","maximum":1,"minimum":9,"multipleOf":2}}"#,
            r#"[5,3.5,"x",10]"#,
            9,
        ),
        (
            r#"{"properties":{"a":{"type":"array","maxItems":1,"minItems":5,"uniqueItems":true}}}"#,
            r#"{"a":[1,1,2]}"#,
            3,
        ),
        (
            r#"{"items":{"maxProperties":0,"minProperties":3,"enum":[1]}}"#,
            r#"[{"a":1},1,{}]"#,
            5,
        ),
        // An op that runs once (a pattern, uniqueItems) among others.
        (
            r#"{"additionalProperties":{"pattern":"^x","minLength":9,"type":"string"}}"#,
            r#"{"k":"abc","l":"xxxxxxxxx","m":1}"#,
            3,
        ),
        (
            r#"{"items":{"uniqueItems":true,"minItems":3,"const":[1,1]}}"#,
            "[[1,1],[1,2,3],[2,2]]",
            6,
        ),
        // `$ref` alone, twice over, to assertions and to a schema object.
        (
            r##"{"properties":{"a":{"$ref":"#/$defs/r"}},"$defs":{"r":{"$ref":"#/$defs/s"},"s":{"minimum":5,"type":"string"}}}"##,
            r#"{"a":3}"#,
            2,
        ),
        (
            r##"{"items":{"$ref":"#/$defs/r"},"$defs":{"r":{"$ref":"#/$defs/o"},"o":{"required":["x"],"properties":{"y":{"$ref":"#/$defs/r"}}}}}"##,
            r#"[{"x":1,"y":{"x":1,"y":{}}},{"y":3}]"#,
            2,
        ),
        // `true`, `false`, `{}` and annotations alone.
        (
            r#"{"properties":{"a":true,"b":false,"c":{},"d":{"title":"t"}},"additionalProperties":false}"#,
            r#"{"a":1,"b":2,"c":3,"d":4,"e":5}"#,
            2,
        ),
        // Inside `anyOf` and `oneOf` (each branch's first error is named).
        (
            r##"{"anyOf":[{"type":"string","minLength":2},{"const":7},{"$ref":"#/$defs/s"}],"$defs":{"s":{"enum":[1,2]}}}"##,
            r#""a""#,
            1,
        ),
        (
            r#"{"items":{"oneOf":[{"type":"integer","minimum":3},{"multipleOf":2},{}]}}"#,
            "[4,1,5]",
            2,
        ),
        // A property name's subschema; `not`, `if` and `contains`.
        (
            r#"{"propertyNames":{"maxLength":1,"pattern":"^[ab]"}}"#,
            r#"{"ccc":1,"a":2,"bb":3}"#,
            3,
        ),
        (
            r#"{"contains":{"minimum":5},"not":{"items":{"type":"integer"}},"if":{"maxItems":1},"then":{"items":{"const":0}},"else":{"minItems":4}}"#,
            "[1]",
            3,
        ),
        // Annotations through a `$ref` alone, read by `unevaluatedProperties`.
        (
            r##"{"properties":{"a":{"$ref":"#/$defs/o"}},"$defs":{"o":{"allOf":[{"$ref":"#/$defs/p"}],"unevaluatedProperties":false},"p":{"$ref":"#/$defs/q"},"q":{"properties":{"x":{"type":"string"}}}}}"##,
            r#"{"a":{"x":1,"y":2}}"#,
            3,
        ),
        (
            r##"{"properties":{"a":{"$ref":"#/$defs/o"}},"$defs":{"o":{"allOf":[{"$ref":"#/$defs/p"}],"unevaluatedProperties":false},"p":{"$ref":"#/$defs/q"},"q":{"properties":{"x":{"type":"string"}}}}}"##,
            r#"{"a":{"x":"s","y":2}}"#,
            1,
        ),
    ];
    let text = |o: &Output| -> Vec<String> {
        o.errors
            .iter()
            .map(|e| {
                format!(
                    "{} | {} | {} | {}",
                    e.instance_location(),
                    e.keyword_location(),
                    e.absolute_keyword_location(),
                    e.message()
                )
            })
            .collect()
    };
    for &(schema, instance, count) in cases {
        let mut reg = Registry::new();
        let root = reg.add("file:///s.json", schema.as_bytes()).unwrap();
        let s = Schema::compile(&reg, root).unwrap();
        let doc = parse(instance.as_bytes()).unwrap();
        let options = |formats| Options {
            all_errors: true,
            formats,
        };
        let plain = s.validate_with(doc.root(), options(false));
        let framed = s.validate_with(doc.root(), options(true));
        assert_eq!(text(&plain), text(&framed), "{schema} {instance}");
        assert_eq!(
            plain.errors.len(),
            count,
            "{schema} {instance}: {:#?}",
            text(&plain)
        );
        assert_eq!(plain.valid, count == 0, "{schema} {instance}");
        assert_eq!(framed.valid, plain.valid, "{schema} {instance}");
        assert_eq!(s.is_valid(doc.root()), plain.valid, "{schema} {instance}");
    }
}

/// A reference's escape is "%" and two hexadecimal digits (RFC 3986, 2.1).
#[test]
fn malformed_escapes_in_a_reference() {
    let compiles = |r: &str| {
        let schema = format!(r##"{{"$ref":"#/$defs/{r}","$defs":{{"\u000f":true}}}}"##);
        let mut reg = Registry::new();
        let root = reg.add("file:///s.json", schema.as_bytes()).unwrap();
        Schema::compile(&reg, root).is_ok()
    };
    assert!(compiles("%0f"));
    assert!(compiles("%0F"));
    for bad in ["%+f", "%-f", "%f", "%"] {
        assert!(!compiles(bad), "{bad}");
    }
}

/// A failed `anyOf` or `oneOf` names each subschema's first error, that one
/// its own if it is another such, and so on for four levels; the one there
/// says only that nothing matched. The same through `propertyNames`, whose
/// names are evaluated apart.
#[test]
fn reasons_four_levels_deep() {
    let message = |schema: &str, instance: &str| {
        let mut reg = Registry::new();
        let root = reg.add("file:///s.json", schema.as_bytes()).unwrap();
        let s = Schema::compile(&reg, root).unwrap();
        let doc = parse(instance.as_bytes()).unwrap();
        let out = s.validate(doc.root());
        assert_eq!((out.valid, out.errors.len()), (false, 1));
        out.errors[0].message()
    };
    let nested = |n: usize| {
        let open = r#"{"anyOf":[{"type":"null"},"#.repeat(n);
        format!("{open}{{\"minimum\":5}}{}", "]}".repeat(n))
    };
    let null = "[0] expected null, got integer";
    let two = |last: &str| format!("matches none of the 2 subschemas ({null}; [1] {last})");
    let bound = "1 is less than the minimum 5";
    assert_eq!(message(&nested(1), "1"), two(bound));
    assert_eq!(message(&nested(4), "1"), two(&two(&two(&two(bound)))));
    let end = "matches none of the 2 subschemas";
    assert_eq!(message(&nested(5), "1"), two(&two(&two(&two(end)))));
    assert_eq!(message(&nested(9), "1"), two(&two(&two(&two(end)))));

    let names = |n: usize| {
        let open = r#"{"oneOf":[{"type":"string"},"#.repeat(n);
        format!(
            r#"{{"anyOf":[{{"propertyNames":{open}{{"maxLength":1}}{}}}]}}"#,
            "]}".repeat(n)
        )
        .replace(r#"{"type":"string"}"#, r#"{"maxLength":0}"#)
    };
    let one = |last: &str| {
        format!(
            "matches none of the 2 subschemas ([0] is 2 characters long, more than 0; [1] {last})"
        )
    };
    let all = |m: &str| format!("matches none of the 1 subschemas ([0] property name \"ab\": {m})");
    let length = "is 2 characters long, more than 1";
    assert_eq!(
        message(&names(3), r#"{"ab":1}"#),
        all(&one(&one(&one(length))))
    );
    assert_eq!(
        message(&names(4), r#"{"ab":1}"#),
        all(&one(&one(&one(end))))
    );
}
