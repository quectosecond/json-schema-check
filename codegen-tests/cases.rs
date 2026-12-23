// The schemas the build script generates modules for, and the tests run:
// (module, [(URI, file under schemas/)], root document's index, dialect,
// whether the registry holds the bundled metaschemas). The root's index
// counts from the first document after the bundled metaschemas; `None` as
// the index is the 2020-12 metaschema itself.
#[allow(dead_code)]
pub type Case = (&'static str, &'static [(&'static str, &'static str)], Option<usize>, Option<&'static str>,
    bool,
);
#[allow(dead_code)]
pub const CASES: &[Case] = &[
    (
        "order",
        &[
            ("https://example.invalid/s/sub/common.json", "sub/common.json"),
            ("https://example.invalid/s/order.json", "order.json"),
        ],
        Some(1),
        None,
        true,
    ),
    ("draft7", &[("http://example.invalid/d7.json", "draft7.json")], Some(0), None, true),
    ("draft2019", &[("https://example.invalid/tree.json", "draft2019.json")], Some(0), None, true),
    (
        "as7",
        &[("https://example.invalid/as7.json", "as7.json")],
        Some(0),
        Some("http://json-schema.org/draft-07/schema"),
        true,
    ),
    ("meta", &[], None, None, true),
    (
        "bare",
        &[
            ("https://example.invalid/bare/meta.json", "bare-meta.json"),
            ("https://example.invalid/bare/s.json", "bare.json"),
        ],
        Some(1),
        None,
        false,
    ),
    // Step 10.5: bounds and constants at `i64`'s limits, values an `enum`
    // writes twice (each a module that did not build, or warned).
    ("limits", &[("https://example.invalid/limits.json", "limits.json")], Some(0), None, true),
    // Step 10.5: the characters the generator marked names with (up to step
    // 10.5b), shaped like its own tokens, and the bidirectional controls rustc refuses in a
    // literal or a comment, in every place a schema's text is written.
    (
        "marks",
        &[("https://example.invalid/\u{27ea}f0\u{27eb}/\u{202e}marks\u{2069}.json", "marks.json")],
        Some(0),
        Some("https://json-schema.org/draft/2020-12/schema"),
        true,
    ),
];
