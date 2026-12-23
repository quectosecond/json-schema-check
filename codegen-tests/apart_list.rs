// The one case in which generated code and the runtime may differ
// (`validate::MAX_DEPTH`): an instance that is valid, which the runtime
// refuses because its evaluation met the depth bound and generated code's
// did not. Beside `unevaluatedItems` or `unevaluatedProperties` the runtime
// evaluates every branch of an `anyOf`, and an `if` with neither `then` nor
// `else`, for the annotations they may give; the generator knows which can
// give none and leaves them out. Included by `build.rs`, which writes each
// one's module, and by `tests/apart.rs`.
//
// (name, schema, the first number of objects nested in one another at which
// the two part, if they do). Every instance satisfies each of them: `d` and
// `l` never end, `b` is an ordinary recursion under `not`, six evaluations a
// level, which gives no annotation.
#[allow(dead_code)]
const APART: &[(&str, &str, Option<usize>)] = &[
    (
        "any_endless",
        r##"{"unevaluatedItems":true,"anyOf":[true,{"$ref":"#/$defs/d"}],"$defs":{"d":{"$ref":"#/$defs/d","multipleOf":1}}}"##,
        Some(0),
    ),
    (
        "if_endless",
        r##"{"unevaluatedItems":true,"if":{"$ref":"#/$defs/d"},"$defs":{"d":{"$ref":"#/$defs/d","multipleOf":1}}}"##,
        Some(0),
    ),
    (
        "if_loop",
        r##"{"unevaluatedItems":true,"if":{"$ref":"#/$defs/l"},"$defs":{"l":{"$ref":"#/$defs/l"}}}"##,
        Some(0),
    ),
    (
        "any_deep",
        r##"{"unevaluatedProperties":true,"anyOf":[true,{"$ref":"#/$defs/b"}],"$defs":{"b":{"not":{"allOf":[{"allOf":[{"properties":{"a":{"not":{"$ref":"#/$defs/b"}}}}]}]}}}}"##,
        Some(682),
    ),
    (
        "if_deep",
        r##"{"unevaluatedProperties":true,"if":{"$ref":"#/$defs/b"},"$defs":{"b":{"not":{"allOf":[{"allOf":[{"properties":{"a":{"not":{"$ref":"#/$defs/b"}}}}]}]}}}}"##,
        Some(682),
    ),
    // Without `unevaluated*` the runtime leaves them out too.
    (
        "any_alone",
        r##"{"anyOf":[true,{"$ref":"#/$defs/d"}],"$defs":{"d":{"$ref":"#/$defs/d","multipleOf":1}}}"##,
        None,
    ),
    (
        "if_alone",
        r##"{"if":{"$ref":"#/$defs/d"},"$defs":{"d":{"$ref":"#/$defs/d","multipleOf":1}}}"##,
        None,
    ),
];
