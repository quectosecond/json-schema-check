//! The command line: exit statuses, text and JSON output, JSON lines,
//! `--ref`, and the metaschema check.

use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn dir() -> PathBuf {
    let d = std::env::temp_dir().join(format!("json-schema-check-cli-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn file(name: &str, text: &str) -> String {
    let p = dir().join(name);
    std::fs::write(&p, text).unwrap();
    p.to_str().unwrap().to_string()
}

fn run(args: &[&str], stdin: &str) -> (i32, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_json-schema-check"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A run that refuses its arguments or its schema can end before its input
    // is written: the pipe is then broken, which is no fault of the run's.
    let sent = c.stdin.take().unwrap().write_all(stdin.as_bytes());
    assert!(
        sent.as_ref()
            .err()
            .is_none_or(|e| e.kind() == ErrorKind::BrokenPipe),
        "{sent:?}"
    );
    let o = c.wait_with_output().unwrap();
    (
        o.status.code().unwrap(),
        String::from_utf8(o.stdout).unwrap(),
        String::from_utf8(o.stderr).unwrap(),
    )
}

const SCHEMA: &str = r#"{"type":"object","properties":{"n":{"type":"integer"},"s":{"format":"email"}},"required":["n"]}"#;

#[test]
fn text_output_and_status() {
    let s = file("s1.json", SCHEMA);
    let (code, out, _) = run(&[&s, "-"], r#"{"n":1}"#);
    assert_eq!((code, out.as_str()), (0, "-: valid\n"));
    let (code, out, _) = run(&[&s], r#"{"n":"x"}"#);
    assert_eq!(code, 1);
    assert!(
        out.contains("/n: expected integer, got string [/properties/n/type]"),
        "{out}"
    );
    let (code, out, _) = run(&[&s], "{");
    assert_eq!(code, 1);
    assert!(out.contains("not JSON"), "{out}");
    let (code, _, _) = run(&["-q", &s], "{}");
    assert_eq!(code, 1);
}

#[test]
fn json_lines_in_and_out() {
    let s = file("s2.json", SCHEMA);
    let i = file("i2.jsonl", "{\"n\":1,\"s\":\"a@b\"}\r\n\n{\"m\":2}\n");
    let (code, out, _) = run(&["--lines", "--json", "--annotations", &s, &i], "");
    assert_eq!(code, 1);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2, "{out}");
    let a = smalti_json::parse_str(lines[0]).unwrap();
    assert_eq!(a.root().get("line").as_u64(), Some(1));
    assert_eq!(a.root().get("valid").as_bool(), Some(true));
    assert_eq!(
        a.root().get("annotations").at(0).get("format").as_str(),
        Some("email")
    );
    let b = smalti_json::parse_str(lines[1]).unwrap();
    assert_eq!(b.root().get("line").as_u64(), Some(3));
    assert_eq!(
        b.root().get("errors").at(0).get("keywordLocation").as_str(),
        Some("/required")
    );
}

#[test]
fn refs_between_files() {
    let d = dir().join("refs");
    std::fs::create_dir_all(&d).unwrap();
    let common = d.join("common.json");
    std::fs::write(
        &common,
        r#"{"$defs":{"id":{"type":"string","pattern":"^[0-9a-f]+$"}}}"#,
    )
    .unwrap();
    let main = d.join("main.json");
    std::fs::write(
        &main,
        r#"{"properties":{"id":{"$ref":"common.json#/$defs/id"}}}"#,
    )
    .unwrap();
    let (m, c) = (main.to_str().unwrap(), common.to_str().unwrap());
    let (code, out, _) = run(&["--ref", c, m], r#"{"id":"xyz"}"#);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("does not match the pattern"), "{out}");
    let (code, _, err) = run(&[m], "{}");
    assert_eq!(code, 2);
    assert!(err.contains("never fetched"), "{err}");
}

#[test]
fn schemas_are_checked() {
    let bad = file("bad.json", r#"{"type":"strng"}"#);
    let (code, _, err) = run(&[&bad], "1");
    assert_eq!(code, 2);
    assert!(err.contains("not a valid schema"), "{err}");
    let dup = file("dup.json", r#"{"type":"string","type":"integer"}"#);
    let (code, _, err) = run(&[&dup], "1");
    assert_eq!(code, 2);
    assert!(err.contains("duplicate object key"), "{err}");
}

#[test]
fn standard_output_formats() {
    let s = file("s3.json", SCHEMA);
    let (code, out, _) = run(&["--output", &s], r#"{"n":"x"}"#);
    assert_eq!(code, 1);
    let d = smalti_json::parse_str(out.trim_end()).unwrap();
    let r = d.root();
    assert_eq!(r.get("valid").as_bool(), Some(false));
    assert_eq!(r.get("keywordLocation").as_str(), Some(""));
    let e = r.get("errors").at(0);
    assert_eq!(e.get("valid").as_bool(), Some(false));
    assert_eq!(
        e.get("keywordLocation").as_str(),
        Some("/properties/n/type")
    );
    assert_eq!(e.get("instanceLocation").as_str(), Some("/n"));
    assert_eq!(
        e.get("error").as_str(),
        Some("expected integer, got string")
    );
    let (code, out, _) = run(&["--output=flag", &s], r#"{"n":1}"#);
    assert_eq!((code, out.as_str()), (0, "{\"valid\":true}\n"));
    let (code, out, _) = run(&["--output=basic", &s], "{");
    assert_eq!(code, 1);
    assert!(out.contains(r#""error":"not JSON"#), "{out}");
    let (code, _, err) = run(&["--output", "--json", &s], "1");
    assert_eq!(code, 2);
    assert!(err.contains("give one"), "{err}");
}

#[test]
fn emit_rust() {
    use json_schema_check::codegen::Generator;
    use json_schema_check::Registry;
    const ORDER: &str = r#"{"$id":"https://example.invalid/s/order.json","properties":{"id":{"$ref":"sub/common.json#/$defs/id"}},"required":["id"]}"#;
    const COMMON: &str = r#"{"$defs":{"id":{"type":"integer","minimum":1}}}"#;
    let d = dir().join("emit");
    std::fs::create_dir_all(d.join("sub")).unwrap();
    let (order, common) = (d.join("order.json"), d.join("sub/common.json"));
    std::fs::write(&order, ORDER).unwrap();
    std::fs::write(&common, COMMON).unwrap();
    let (o, c) = (order.to_str().unwrap(), common.to_str().unwrap());
    let generated = |docs: &[(&str, &str)], module: &str| {
        let mut reg = Registry::new();
        let mut root = 0;
        for (uri, text) in docs {
            root = reg.add(uri, text.as_bytes()).unwrap();
        }
        Generator::new(&reg, root).module(module).emit().unwrap()
    };

    // under the schema's own `$id`, each --ref file under its path relative
    // to the schema's, resolved against it
    let (code, out, err) = run(&["--emit-rust=order", "--ref", c, o], "");
    assert_eq!(code, 0, "{err}");
    let want = generated(
        &[
            ("https://example.invalid/s/sub/common.json", COMMON),
            ("https://example.invalid/s/order.json", ORDER),
        ],
        "order",
    );
    assert_eq!(out, want);
    assert!(!out.contains("file:") && !out.contains(d.to_str().unwrap()));
    // under --base-uri (a schema without `$id`), the default module name
    const PLAIN: &str = r#"{"properties":{"id":{"$ref":"sub/common.json#/$defs/id"}}}"#;
    let plain = d.join("plain.json");
    std::fs::write(&plain, PLAIN).unwrap();
    let p = plain.to_str().unwrap();
    let (code, out, err) = run(
        &[
            "--emit-rust",
            "--base-uri",
            "https://example.invalid/b/x.json",
            "--ref",
            c,
            p,
        ],
        "",
    );
    assert_eq!(code, 0, "{err}");
    let want = generated(
        &[
            ("https://example.invalid/b/sub/common.json", COMMON),
            ("https://example.invalid/b/x.json", PLAIN),
        ],
        "schema",
    );
    assert_eq!(out, want);
    // a --ref file above the schema's directory
    let up = d.join("sub/up.json");
    std::fs::write(&up, r#"{"$ref":"../plain.json"}"#).unwrap();
    let (code, out, err) = run(
        &[
            "--emit-rust",
            "--base-uri",
            "https://example.invalid/b/sub/up.json",
            "--ref",
            p,
            "--ref",
            c,
            up.to_str().unwrap(),
        ],
        "",
    );
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains(" https://example.invalid/b/plain.json\n"),
        "{out}"
    );
    assert!(
        out.contains(" https://example.invalid/b/sub/common.json\n"),
        "{out}"
    );
    // the schema from stdin
    let (code, out, err) = run(
        &[
            "--emit-rust",
            "--base-uri",
            "https://example.invalid/c/in.json",
            "-",
        ],
        COMMON,
    );
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains("// schema: https://example.invalid/c/in.json\n"),
        "{out}"
    );

    // refused, each with a usage error's status
    let bad = file(
        "emit-bad.json",
        r#"{"$id":"https://example.invalid/bad.json","type":"strng"}"#,
    );
    let far = file(
        "emit-far.json",
        r#"{"$id":"https://example.invalid/far.json","$ref":"https://example.invalid/elsewhere.json"}"#,
    );
    for (args, says) in [
        (vec!["--emit-rust", c], "--base-uri URI, or an absolute $id"),
        (
            vec!["--emit-rust", "--base-uri", "file:///tmp/x.json", c],
            "file: URI",
        ),
        (
            vec!["--emit-rust", "--base-uri", "x.json", c],
            "absolute URI",
        ),
        (
            vec!["--emit-rust", "--base-uri", "https://e.invalid/x#f", c],
            "without a fragment",
        ),
        (vec!["--emit-rust", o, o], "give no INSTANCE"),
        (
            vec!["--base-uri", "https://e.invalid/x", o],
            "goes with --emit-rust",
        ),
        (vec!["--emit-rust", "--json", o], "not --emit-rust"),
        (vec!["--emit-rust", "-q", o], "not --emit-rust"),
        (vec!["--emit-rust=1x", o], "cannot name a module"),
        (vec!["--emit-rust=", o], "cannot name a module"),
        (vec!["--emit-rust", &bad], "not a valid schema"),
        (vec!["--emit-rust", &far], "never fetched"),
        (vec!["--emit-rust", "--no-meta", &far], "never fetched"),
    ] {
        let (code, out, err) = run(&args, "");
        assert_eq!(code, 2, "{args:?}: {out}");
        assert!(out.is_empty(), "{args:?}: {out}");
        assert!(err.contains(says), "{args:?}: {err}");
    }
}
