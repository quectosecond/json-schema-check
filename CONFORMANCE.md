# Conformance: compared with another validator

The [test suite](README.md#how-it-is-checked) holds what its authors thought
of. This check looks for what they did not: the validator and the Rust crate
[`jsonschema`](https://github.com/Stranger6667/jsonschema), version 0.60.2,
are given the same schemas and instances, most of them generated, and every
difference is decided by the specification's text, not by which side says
it. Everything below is about that version of `jsonschema` and about this
validator at commit `4ffb350`, run on 2026-12-22.

## The outcome

| | schemas | verdicts that agree | valid | invalid |
|---|---:|---:|---:|---:|
| draft 2020-12 | 96,403 | 5,248,818 | 1,994,340 | 3,254,478 |
| draft 2019-09 | 73,118 | 2,529,028 | 838,707 | 1,690,321 |
| draft 7 | 73,049 | 2,489,386 | 993,953 | 1,495,433 |

- **No wrong verdict of this validator was found in this run.** 8,772
  differences came up, in whether a schema is accepted or an instance valid.
  All are of the kinds listed below; they are sorted by a program, which
  leaves the smallest case of each kind to be read.
- **Nor in a longer run with other random seeds,** on 2026-12-23: 1,312,325
  schemas and 44 million verdicts that agree. Its 40,952 differences are of the
  kinds below, but for three schemas that are themselves malformed, which
  `jsonschema` alone refused. The counts below are those of the first run.
- **An earlier run of the same check found one defect here, now fixed:** a
  keyword with a value of the wrong type (`"uniqueItems": "x"`,
  `"properties": []`, `"$ref": 1`) was dropped by `Schema::compile`, so the
  schema asserted less than its author wrote. The command line refused such a
  schema, since it checks the metaschema first. Compiling is now an error
  (`tests/malformed.rs`).
- **The test suite, on both sides:** `jsonschema` gives the expected verdict
  on all 3,916 cases. This validator does on all but 28 of the 72 it skips,
  which are about `dependencies` in the two later drafts (below).

## Where `jsonschema` 0.60.2 is wrong

Each with the smallest case found. "Here" is this validator.

| schema (draft) | instance | here | `jsonschema` | why |
|---|---|---|---|---|
| `{"multipleOf": 9007199254740993}` (all) | `9007199254740993` | valid | invalid | 1 |
| `{"multipleOf": 0.3}` (all) | `1e300` | invalid | valid | 1 |
| `{"contains": {"type": "string"}, "unevaluatedItems": false}` (2019-09) | `["a"]` | invalid | valid | 2 |
| `{"type": "object", "properties": {"a": {"$ref": ""}}}` (all) | `{"a": 1}` | invalid | valid | 3 |
| the schema under 4 (2020-12, 2019-09) | `{"a": {}, "b": 1}` | invalid | valid | 4 |
| `{"pattern": "^.$"}` (all) | `"\r"` | invalid | valid | 5 |
| `{"pattern": "\\bcole\\b"}` (all) | `"école"` | valid | invalid | 5 |
| `{"pattern": "^(?!a)\\d$"}` (all) | `"٣"` | invalid | valid | 5 |
| `{"pattern": "[^a]+b?[^a]+"}` (all) | `"1"` | invalid | valid | 5 |
| `{"pattern": "(?<=\\B(c[^a])+)"}` (all) | `"_c1"` | valid | invalid | 5 |

1. **`multipleOf`** holds "only if division by this keyword's value results
   in an integer" (Validation, 6.2.1). `jsonschema` divides `f64` values, so
   a number of more than about 16 digits, or a very large quotient, is
   rounded before it is decided. The second case also depends on how
   `serde_json`, whose values `jsonschema` takes, reads a number.
2. **`contains` in 2019-09** gives `unevaluatedItems` nothing: which items it
   evaluates is new in 2020-12, whose change log says that the "interactions
   [are] now specified". `jsonschema` applies the later rule to both drafts.
3. **`"$ref": ""`** is a reference to the document itself: the value is a URI
   reference resolved against the base (Core, 8.2.3.1), and an empty one
   resolves to the base (RFC 3986, 5.4.1). `jsonschema` ignores it.
4. **The dynamic scope.** `$dynamicRef` goes to "the outermost schema resource
   in the dynamic scope [...] that defines an identically named fragment with
   `$dynamicAnchor`" (Core, 8.2.3.2). Here that is the root, which requires
   `b`:

   ```json
   {"$dynamicAnchor": "n", "required": ["b"],
    "allOf": [{"$id": "m", "$ref": "f"}],
    "$defs": {"f": {"$id": "f", "$dynamicAnchor": "n",
                    "properties": {"a": {"$dynamicRef": "#n"}}}}}
   ```

   `jsonschema` stays in `f`. It finds the root if the subschema in between
   has no `$id`. The same schema with `$recursiveAnchor` and `$recursiveRef`
   gives the same difference in 2019-09. There `jsonschema` also looks no
   further out than the first resource without `"$recursiveAnchor": true`,
   although one further out has it; in 2020-12 it passes over a resource
   without the anchor, as this validator does in both drafts.
5. **Patterns** follow ECMA-262 (Core, 6.4, which says SHOULD). There `.` does
   not match a line terminator (`\r`, U+2028 and U+2029 among them), and `\b`,
   `\d`, `\w` and `\s` know ASCII letters and digits only, with the `u` flag
   too. In `jsonschema` the last three do as well, except in a pattern with a
   lookahead or lookbehind. `[^a]+b?[^a]+` needs two characters. The last
   pattern matches after `c1`, since there is no word boundary between `_`
   and `c`.

`jsonschema` also refuses schemas that are valid:

- the patterns `[]`, `[^]`, `[\b]`, `\0`, `(?:)?`, `\ude00` and the named
  backreference `(?<n>a)\k<n>`, all valid with the `u` flag;
- `{"multipleOf": 1e-2147483648}`, which it reads as 0;
- a `$dynamicRef` to a draft's metaschema by its full URI.

And in draft 7 it reads an `$id` beside a `$ref`, which the draft says to
ignore: `{"$ref": "#x", "definitions": {"a": {"$id": "#x", "$ref":
"#/definitions/b"}, "b": true}}` has no `#x`. This validator refuses it. (The
test suite has the rule as "$ref prevents a sibling $id from changing the
base uri".)

**A third engine on the patterns.** V8's regular expressions, with the `u`
flag, were asked about every difference on a pattern by itself, 1,926 of them,
and gave this validator's answer each time.

## Where both are allowed, or this validator is stricter

| what | here | `jsonschema` |
|---|---|---|
| `dependencies` in 2019-09 and 2020-12 | an unknown keyword: those drafts split it in two | asserted, which the suite tests as optional |
| a pattern that is valid only without the `u` flag (`a\-b`, `a}`), or in no ECMA-262 mode (`(?i)a`) | the schema is refused, with the reason | accepted |
| `"enum": []`, or with a value twice, in draft 7 | refused, as the draft's current metaschema says | accepted |
| a `$schema` that names nothing loaded | refused | accepted |
| a keyword's value of the wrong type (`"uniqueItems": "x"`) in a loaded document other than the schema's own | refused | accepted |
| two schemas with one URI | accepted, and the first is used | accepted, and the last is used |
| a reference to nothing, or an invalid pattern, in a subschema no evaluation reaches | refused in some places | refused in other places |
| a URI reference with characters a URI cannot hold, such as a space | accepted | refused |
| evaluation more than 4,096 subschemas deep | invalid, with an error that says so ([README](README.md#what-is-supported)) | followed further |

The last row is a limit of this validator. 773 verdicts of this run differ by
it. On two schemas with one URI this validator departs from a recommendation:
"When multiple schemas try to identify as the same URI, validators SHOULD raise
an error condition" (Core, 9.1.2). It raises none.

## What was compared

- **The test suite's cases,** as the suite's own tests here run them.
- **Generated schemas and instances** for the three drafts, over every
  keyword that asserts something: references within and between documents,
  dynamic and recursive references, `unevaluated*`, numbers at the edges of 64
  bits and of `f64`, lengths in characters past the first 65,536, patterns,
  equality in `enum`, `const` and `uniqueItems`. Instances are made to fit
  their schema and then changed in a place or two, so that many lie close to
  the line between valid and invalid.
- **Patterns by themselves** against strings made for them.
- **Recursive schemas** with instances nested up to 1,000 levels.
- **Chains of resources** that refer to each other, with dynamic anchors
  present, absent or `false`.
- **Real schemas:** the benchmark's tuning set, its schemas and instances
  each changed in a place or two.
- **The cases of the generated code's own checks** (`codegen-tests/diff/`).

For each schema: whether each side accepts it, which here means that it
compiles and is valid against its metaschema, as on the command line. For
each instance: the verdict of both, and here also that `validate` agrees with
`is_valid`, with every number's text kept or not. Neither side asserts
`format` or the content keywords.

**Left out,** each counted: a schema that applies itself again without going
further into the instance, two schemas with one URI, or with one anchor in one
resource (none of these has a defined answer), a `$recursiveRef` other than
`"#"`, an object with the same key twice, and numbers past `f64`'s range where
`serde_json` cannot read them. 21,776 more verdicts differ only by how
`serde_json` rounds a number to `f64`: this validator, given the rounded
number, says the same as `jsonschema`.

**That the check can fail.** Seventeen faults were put into a copy of this
validator, one at a time: `oneOf` as `anyOf`, a length in bytes, `uniqueItems`
missing a neighbour, a dynamic reference to the innermost resource, and the
like. The comparison showed sixteen. Three of those needed more or other cases
than the first try, and the chains of resources above were added for one. The
seventeenth, numbers compared as `f64`, cannot be seen this way, because
`jsonschema` compares them so too; seven of this crate's own tests fail on it.

## What this does not show

- **An error both make.** Where the two agree nobody looks further. For the
  number of errors reported, their text and their places, `jsonschema` was not
  asked; the tests here pin those.
- **A second difference behind a known one.** A case is reduced to the
  smallest schema that still differs and counted under what that shows. If a
  known difference is in it, an unknown one beside it can go unseen. For
  `"$ref": ""` and for a `multipleOf` whose quotient passes 2^53 the class is
  told by what the case holds, not by a test of the cause, so an error of
  this validator in just such a case would be counted there.
- **Keywords' values the generator never writes,** and schemas larger than it
  makes, but for the tuning set's.
- **Drafts 7 and 2019-09** were judged by the test suite and by 2020-12's text
  and change log; their own texts were not at hand.
- **Generated code** was not in this comparison. It is compared with the
  library ([README](README.md#how-it-is-checked)).

## Running it

It needs the benchmark's downloads (`bench/README.md`) and is no part of the
crate's tests.

```bash
cd bench
cargo build --release --locked --example differential
target/release/examples/differential run out/diff 4 suite gen:1:0..20 patterns:1:0..4 deep:1:0..4
target/release/examples/differential report out/diff
node differential_v8.mjs out/diff      # the patterns, by V8
```

A batch is named by a kind, a seed and a number and always gives the same
cases. The program's header lists the kinds.
