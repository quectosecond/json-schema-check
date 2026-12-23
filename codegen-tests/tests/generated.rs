//! The generated modules against the runtime, on `cases.rs`'s schemas:
//! every result the same (the verdict, every error with its four fields,
//! the first-failure mode, the `format` annotations), the module's text the
//! generator's for the same documents, three modules' text pinned, the
//! validator shared between threads and its errors outliving it.

use jsc_codegen_tests::report::{Generated, differs};
use json_schema_check::codegen::Generator;
use json_schema_check::registry::parse;
use json_schema_check::{Registry, Schema};

include!("../cases.rs");

/// Case `i`'s registry and root, as `build.rs` makes them.
fn registry(i: usize) -> (Registry, usize) {
    let (_, docs, root, _, bundled) = CASES[i];
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/schemas");
    let mut reg = if bundled {
        Registry::new()
    } else {
        Registry::empty()
    };
    let ids: Vec<usize> = docs
        .iter()
        .map(|(uri, file)| {
            reg.add(uri, &std::fs::read(format!("{dir}/{file}")).unwrap())
                .unwrap()
        })
        .collect();
    (reg, root.map_or(0, |r| ids[r]))
}

/// Runs module `$m` (case `$i`) and the runtime on each instance; both
/// verdicts must occur among them.
macro_rules! same {
    ($w:ident, $m:ident, $i:expr, $instances:expr) => {{
        let (reg, root) = registry($i);
        let dialect = CASES[$i].3;
        let s = match dialect {
            None => Schema::compile(&reg, root),
            Some(d) => Schema::compile_as(&reg, root, d),
        }
        .unwrap();
        use jsc_codegen_tests::$w::$m::Validator;
        let g = Generated {
            is_valid: |v| Validator::new().is_valid(v),
            validate: |v| Validator::new().validate(v),
            validate_with: |v, o| Validator::new().validate_with(v, o),
        };
        let mut seen = [false; 2];
        for text in $instances {
            let doc = parse(text.as_bytes()).unwrap();
            seen[usize::from(s.is_valid(doc.root()))] = true;
            assert_eq!(
                differs(&g, &s, doc.root(), false),
                None,
                "{}: {text}",
                stringify!($m)
            );
        }
        assert_eq!(seen, [true, true], "{}: both verdicts", stringify!($m));
    }};
}

#[test]
fn order() {
    same!(
        order_schema,
        order,
        0,
        [
            r#"{"id":1}"#,
            r#"{"id":0}"#,
            r#"{"id":"x"}"#,
            r#"{}"#,
            r#"[1]"#,
            r#"{"id":1,"tags":["a","b"]}"#,
            r#"{"id":1,"tags":["a","a"]}"#,
            r#"{"id":1,"tags":["aaaaaaaaaaaaaaaaa"]}"#,
            r##"{"id":1,"note":"a\"b\\c\n\"# \u0007 é"}"##,
            r#"{"id":1,"note":"x"}"#,
            r#"{"id":1,"price":0.07}"#,
            r#"{"id":1,"price":0.071}"#,
            r#"{"id":1,"price":1e401}"#,
            r#"{"id":1,"x-mail":"a@b"}"#,
            r#"{"id":1,"zzz":1}"#,
            r#"{"id":2.0,"x-a":1,"x-b":2}"#,
        ]
    );
}

#[test]
fn draft7() {
    same!(
        draft7_schema,
        draft7,
        1,
        [
            r#"{"a":1,"b":"x","c":0}"#,
            r#"{"a":1}"#,
            r#"{"b":"x"}"#,
            r#"{"a":-1,"b":"","c":1}"#,
            r#"{"unit":"km"}"#,
            r#"{"unit":"dm"}"#,
            r#"{"unit":"k"}"#,
            r#"{"unit":"µm"}"#,
            r#"[1]"#,
            r#"[1,2]"#,
            r#"["x"]"#,
            r#"3"#,
        ]
    );
}

#[test]
fn draft2019() {
    same!(
        draft2019_schema,
        draft2019,
        2,
        [
            r#"{"value":1,"children":[{"value":2,"children":[]}]}"#,
            r#"{"children":[{"x":1}]}"#,
            r#"{"value":"a"}"#,
            r#"{"children":[{"children":[{"children":[{"value":true}]}]}]}"#,
        ]
    );
}

#[test]
fn as7() {
    same!(
        as7_schema,
        as7,
        3,
        [r#"[1,"a"]"#, r#"[1,"a",3]"#, r#"["a"]"#, r#"{}"#]
    );
}

#[test]
fn meta() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/schemas");
    let mut texts: Vec<String> = ["order.json", "sub/common.json", "draft2019.json"]
        .iter()
        .map(|f| std::fs::read_to_string(format!("{dir}/{f}")).unwrap())
        .collect();
    texts.push(r#"{"type":"strng"}"#.into());
    texts.push(r#"{"$defs":{"a":{"minimum":"x","items":[true]}}}"#.into());
    same!(meta_schema, meta, 4, texts.iter().map(String::as_str));
}

/// The module in `OUT_DIR` is the generator's text for the same
/// documents, generated here again.
#[test]
fn the_modules_are_the_generators_text() {
    let written = [
        include_str!(concat!(env!("OUT_DIR"), "/order.rs")),
        include_str!(concat!(env!("OUT_DIR"), "/draft7.rs")),
        include_str!(concat!(env!("OUT_DIR"), "/draft2019.rs")),
        include_str!(concat!(env!("OUT_DIR"), "/as7.rs")),
        include_str!(concat!(env!("OUT_DIR"), "/meta.rs")),
        include_str!(concat!(env!("OUT_DIR"), "/bare.rs")),
        include_str!(concat!(env!("OUT_DIR"), "/limits.rs")),
        include_str!(concat!(env!("OUT_DIR"), "/marks.rs")),
    ];
    assert_eq!(written.len(), CASES.len());
    for (i, text) in written.iter().enumerate() {
        let (module, _, _, dialect, _) = CASES[i];
        let (reg, root) = registry(i);
        let mut g = Generator::new(&reg, root).module(module);
        if let Some(d) = dialect {
            g = g.dialect(d);
        }
        assert_eq!(&g.emit().unwrap(), text, "{module}");
        assert!(!text.contains("file:"), "{module}");
        assert!(!text.contains(env!("CARGO_MANIFEST_DIR")), "{module}");
    }
}

/// Modules kept as text in `pinned/`, so that a change to what is written
/// shows in a diff (`CODEGEN.md`, "Its goals", 5): an object with every
/// way to name a member and a document beside it, draft 7 with more names than
/// are compared one after another, and a 2019-09 schema whose verdict is the
/// runtime's (it reads its dynamic scope). The version and the fingerprint,
/// which change with every source file, stand as `VERSION` and `FINGERPRINT`.
/// After a change made on purpose, `JSC_PIN=write cargo test --release --test
/// generated` writes them again.
#[test]
fn pinned_sources() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/pinned");
    let fingerprint = format!("{:#018x}", json_schema_check::codegen::rt::FINGERPRINT);
    for module in ["order", "draft7", "draft2019"] {
        let i = CASES.iter().position(|c| c.0 == module).unwrap();
        let (reg, root) = registry(i);
        let text = Generator::new(&reg, root).module(module).emit().unwrap();
        let (_, rest) = text.split_once(" (codegen fingerprint ").unwrap();
        let text = format!("// Generated by json-schema-check VERSION (codegen fingerprint {rest}")
            .replace(&fingerprint, "FINGERPRINT");
        let file = format!("{dir}/{module}.rs");
        if std::env::var("JSC_PIN").is_ok_and(|w| w == "write") {
            std::fs::write(&file, &text).unwrap();
        }
        let pinned = std::fs::read_to_string(&file).unwrap();
        for (n, (new, old)) in text.lines().zip(pinned.lines()).enumerate() {
            assert_eq!(new, old, "{file}:{}: written now (left), pinned", n + 1);
        }
        assert_eq!(text, pinned, "{file}");
    }
}

#[test]
fn shared_between_threads_and_errors_outlive_it() {
    use jsc_codegen_tests::order_schema::order::Validator;
    const fn send_sync_copy<T: Send + Sync + Copy>() {}
    send_sync_copy::<Validator>();
    let v = Validator::default();
    let threads: Vec<_> = (0..8)
        .map(|i| {
            std::thread::spawn(move || {
                let doc = parse(format!(r#"{{"id":{i}}}"#).as_bytes()).unwrap();
                v.is_valid(doc.root())
            })
        })
        .collect();
    let got: Vec<bool> = threads.into_iter().map(|t| t.join().unwrap()).collect();
    assert_eq!(got, [false, true, true, true, true, true, true, true]);
    let doc = parse(br#"{"id":"x"}"#).unwrap();
    let out = {
        let v = Validator::new();
        v.validate(doc.root())
    };
    assert!(!out.valid);
    assert_eq!(out.errors[0].instance_location(), "/id");
}

#[test]
fn bare() {
    // a registry without the bundled metaschemas, its own metaschema
    same!(bare_schema, bare, 5, ["3", "2", "\"x\"", "3.0"]);
}

#[test]
fn limits() {
    // Step 10.5's differential: `i64::MIN` written as an `i128` constant
    // (which did not build), bounds at `i64`'s limits (useless comparisons,
    // a warning) and values an `enum` writes twice (unreachable patterns, a
    // warning), each of which this package's `deny(warnings)` refuses.
    same!(
        limits_schema,
        limits,
        6,
        [
            r#"{"min":-9223372036854775808,"max":9223372036854775807}"#,
            r#"{"min":-9223372036854775809}"#,
            r#"{"min":-9.3e18,"max":9.3e18}"#,
            r#"{"max":9223372036854775808}"#,
            r#"{"xmin":9223372036854775807}"#,
            r#"{"xmin":9223372036854775808}"#,
            r#"{"xmax":-9223372036854775808}"#,
            r#"{"xmax":-9223372036854775809}"#,
            r#"{"both":-9223372036854775808}"#,
            r#"{"both":9223372036854775807}"#,
            r#"{"c":-9223372036854775808}"#,
            r#"{"c":-9223372036854775807}"#,
            r#"{"c":-9223372036854775808.0}"#,
            r#"{"e":1}"#,
            r#"{"e":1.0}"#,
            r#"{"e":-9223372036854775808}"#,
            r#"{"e":"a"}"#,
            r#"{"e":2.5}"#,
            r#"{"e":2}"#,
            r#"{"e":"b"}"#,
            r#"{"e9":"a"}"#,
            r#"{"e9":"i"}"#,
            r#"{"e9":"j"}"#,
            r#"{"tag":{"k":"x"}}"#,
            r#"{"tag":{"k":-9223372036854775808}}"#,
            r#"{"tag":{"k":"y"}}"#,
            r#"{"tag":{}}"#,
        ]
    );
}

#[test]
fn marks() {
    // A generator fault: the characters U+27EA and U+27EB, which marked
    // names in the generator's text up to step 10.5b, taken out of the schema's own strings (so
    // `"a\u27ea"` was read as `"a"`); and the bidirectional controls, which
    // rustc refuses in a literal or a comment. The instances spell them as
    // JSON escapes; those without them are what the fault accepted.
    same!(
        marks_schema,
        marks,
        7,
        [
            r#"{"b\u27eb":1}"#,
            r#"{"b":1}"#,
            r#"{}"#,
            r#"{"b\u27eb":1,"a\u27ea":1}"#,
            r#"{"b\u27eb":1,"a\u27ea":"x"}"#,
            r#"{"b\u27eb":1,"a":1}"#,
            r#"{"b\u27eb":1,"\u27eaf1\u27eb":"\u27eaf2\u27eb"}"#,
            r#"{"b\u27eb":1,"\u27eaf1\u27eb":"\u27eaf1\u27eb"}"#,
            r#"{"b\u27eb":1,"\u27eaf1\u27eb":"f2"}"#,
            r#"{"b\u27eb":1,"f1":1}"#,
            r#"{"b\u27eb":1,"\u27eav\u27eb":"\u27ea@\u27eb"}"#,
            r#"{"b\u27eb":1,"\u27eav\u27eb":"\u27eb\u27ea"}"#,
            r#"{"b\u27eb":1,"\u27eav\u27eb":"x\u27eb"}"#,
            r#"{"b\u27eb":1,"\u27eav\u27eb":"x"}"#,
            r#"{"b\u27eb":1,"\u27eav\u27eb":""}"#,
            r#"{"b\u27eb":1,"\u202a\u202b":"\u202c"}"#,
            r#"{"b\u27eb":1,"\u202a\u202b":"\u202d\u202e"}"#,
            r#"{"b\u27eb":1,"\u202a\u202b":"\u202d"}"#,
            r#"{"b\u27eb":1,"\u2066\u2067":"\u2068\u2069"}"#,
            r#"{"b\u27eb":1,"\u2066\u2067":""}"#,
            r#"{"b\u27eb":1,"p":"\u27ea\u27ea\u202e\u27eb"}"#,
            r#"{"b\u27eb":1,"p":"\u202e"}"#,
            r#"{"b\u27eb":1,"k":{"\u27eaNAME\u27eb":["\u27eaSELF\u27eb","\u2066"]}}"#,
            r#"{"b\u27eb":1,"k":{"NAME":["SELF","\u2066"]}}"#,
            r#"{"b\u27eb":1,"s":"\u27eaf4\u27eb","t":"\u27eaf5\u27eb"}"#,
            r#"{"b\u27eb":1,"s":"\u27eaf5\u27eb"}"#,
            r#"{"b\u27eb":1,"t":"\u27eaf4\u27eb"}"#,
            r#"{"b\u27eb":1,"\u27ebz":1}"#,
            r#"{"b\u27eb":1,"\u27ebz":"x"}"#,
            r#"{"b\u27eb":1,"z":"x"}"#,
        ]
    );
}
