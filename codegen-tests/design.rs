// The designs by their short names, for `build.rs`, which writes modules
// under them, and `tests/diff.rs`, which evaluates their trees (both
// include this file).

/// A design by its short name (`bench/src/bin/cg-sets.rs`'s): the budget
/// at 4 KB (`b`) or the probe's attribute policy (`p`), by the table form
/// (`t`), the arms form (`a`) or two stages (`2`); `b2` is the default.
fn design(name: &str) -> json_schema_check::codegen::rt::Design {
    use json_schema_check::codegen::rt;
    let mut d = rt::Design::DEFAULT;
    d.inlining = match &name[..1] {
        "b" => rt::Inlining::Budget(4096),
        "p" => rt::Inlining::Probe,
        _ => panic!("{name}: a design is b or p, then t, a or 2"),
    };
    d.form = match &name[1..] {
        "t" => rt::Form::Table,
        "a" => rt::Form::Arms,
        "2" => rt::Form::TwoStage,
        _ => panic!("{name}: a design is b or p, then t, a or 2"),
    };
    d
}
