# json-schema-check

A JSON Schema validator for Rust, for drafts 2020-12, 2019-09 and 7, as a
library and a command. It can also write a schema out as Rust code, for a
schema that is known when a program is built.

**How it was built.** The code and the measurement record were largely
produced by AI agents (Anthropic's Claude), directed by the maintainer, who
set the goals and the rules and decided what was kept. This repository
starts from a snapshot of that work; the record of how it was built is
listed in [`docs/`](docs/README.md).

- **No `unsafe` code.** The crate, the code it generates and both its
  dependencies forbid it in the default build, so the only `unsafe` in a
  build is in Rust's own standard library. smalti-json has an opt-in build
  with `unsafe` sections, off unless you switch it on
  ([Speed](#speed)).
- **Two dependencies,** both by the same author:
  [smalti-json](https://github.com/quectosecond/smalti-json) reads the
  JSON, and [es-regex](https://github.com/quectosecond/es-regex) matches
  the patterns, by the rules JSON Schema names (ECMA-262).
- **Nothing is fetched.** A reference to a document that was not loaded is
  an error.
- **Checked against the official test suite** on every draft it supports,
  with every skipped case listed ([How it is checked](#how-it-is-checked)).

Version 0.1.0 ([changes](CHANGELOG.md)). The API may change before 1.0.

## The library

```toml
[dependencies]
json-schema-check = { git = "https://github.com/quectosecond/json-schema-check", tag = "v0.1.0" }
```

```rust
use json_schema_check::{registry, Registry, Schema};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut reg = Registry::new(); // holds the drafts' metaschemas
    let root = reg.add(
        "https://example.com/order.json",
        br#"{"type": "object", "required": ["id"],
             "properties": {"id": {"type": "integer", "minimum": 1}}}"#,
    )?;
    let schema = Schema::compile(&reg, root)?; // once

    let good = registry::parse(br#"{"id": 7}"#)?; // many times
    assert!(schema.is_valid(good.root()));

    let bad = registry::parse(br#"{"id": 0}"#)?;
    let out = schema.validate(bad.root());
    assert!(!out.valid);
    assert_eq!(out.errors[0].instance_location(), "/id");
    assert_eq!(out.errors[0].keyword_location(), "/properties/id/minimum");
    println!("{}", out.errors[0].message());
    Ok(())
}
```

- `is_valid` gives the verdict alone and stops at the first failure;
  `validate` gives every error, each with its place in the instance and in
  the schema. For instances you do not trust, use `is_valid`, or limit their
  size and nesting first: a small one can hold errors that take a gigabyte
  ([what validating can cost](SECURITY.md#what-validating-can-cost)).
- A schema that refers to other documents finds them in the registry: add
  each one under its URI.
- `Registry` and `Schema` can be shared between threads.
- Parse instances with `registry::parse`. It refuses an object that has the
  same key twice, for which JSON Schema defines no answer.
- A thread that validates needs enough stack for the most deeply nested
  instance you accept
  ([how much](docs/GENERATED-CODE.md#the-stack-a-thread-needs)).

## The command

```bash
cargo install --git https://github.com/quectosecond/json-schema-check --tag v0.1.0 --locked

json-schema-check schema.json instance.json             # each error, with its locations
json-schema-check --lines --json schema.json events.jsonl
json-schema-check --output schema.json instance.json    # JSON Schema's standard output
```

The exit status is 0 if every instance is valid, 1 if one is not (or is not
JSON), and 2 if the command could not do its work: a wrong option, a file
it cannot read, a schema it cannot use. `--ref FILE` loads a document that
the schema refers to. `--help` lists the rest.

## Generated code

```bash
json-schema-check --emit-rust=order --base-uri https://example.com/order.json \
    order.json > src/order_schema.rs
```

This writes a Rust module that gives the library's answers for that one
schema, with the verdict compiled into the program instead of interpreted.
A build script can write it at every build instead.
[`docs/GENERATED-CODE.md`](docs/GENERATED-CODE.md) shows both, and says what
to know first: which compiler it needs, how much stack, and that a module
works only with the version of json-schema-check that wrote it.

You may use the code it writes for your schemas under any terms you like.

## What is supported

- **Drafts 2020-12, 2019-09 and 7,** every validation keyword of each,
  `$dynamicRef`, `$recursiveRef`, `unevaluatedProperties` and
  `unevaluatedItems` included. A schema's `$schema` picks its draft; without
  one it is read as 2020-12, or as the draft you name. Drafts 4 and 6 are
  not supported.
- **`$ref`** within a document, to the drafts' own metaschemas and to
  documents you load, across drafts too.
- **`pattern` and `patternProperties`** in ECMA-262's syntax with the `u`
  flag, lookaround and `\p{...}` included. Some patterns are refused when
  the schema is compiled, with the reason: those that are only valid without
  the `u` flag (a lone `{`, say), and backreferences that es-regex cannot
  match within its time bound.
- **Numbers by their exact value:** `1.0` is an integer, and
  `0.1000000000000000000001` is above a maximum of `0.1`. One known limit:
  a number whose exponent reaches 10^36 in size, as written or once its digits
  are normalised, may be compared wrongly, so `uniqueItems`, `const` and the
  bounds can give a wrong verdict on it.
- **A malformed keyword is an error when the schema is compiled,** not a
  keyword ignored: `{"uniqueItems": "yes"}` is refused. Only a definition that
  nothing refers to is not looked at. The command also checks the whole schema
  against its draft's metaschema first. A keyword the draft does not have is
  ignored, as the specification asks.
- **The error of a failed `anyOf` or `oneOf` says why each alternative
  failed,** with the first error of each, and the reasons of those in turn, up
  to four levels and 1,000 nested alternatives. Past that it says only that
  nothing matched.
- **Linux on x86-64 and aarch64** is what it is developed and tested on. It
  is ordinary stable Rust and should build elsewhere, but that is not tested.
- **`format` is reported, never checked** (`--annotations`), as the
  specification allows. The content keywords (`contentMediaType` and the
  like) are not checked either.
- **Evaluation is 4,096 subschemas deep at most.** An instance that takes it
  deeper is reported invalid, with an error that says so, even in the few
  cases where the rest of the schema would have made it valid. Generated code
  can answer some of these few rightly, valid, where the library refuses.

## Speed

json-schema-check was measured against the Rust crate
[`jsonschema`](https://github.com/Stranger6667/jsonschema) 0.60.2: its runtime
validator, as its defaults configure it but built without network code, and the
validators its `macros` feature compiles into a program. The figures are from
the night of 2026-12-23, on one core of an AMD Ryzen 9 5950X (Zen 3) and on the
Cortex-A73 of an Odroid N2, all compiled by rustc 1.98.1, on this project's
benchmark set: 704 cases, each a schema with its instances, from
`jsonschema`'s own benchmarks and from SchemaStore. 298 of the cases are held
out: json-schema-check was never tuned on them.

A figure is json-schema-check's time divided by `jsonschema`'s, so below 1
json-schema-check took less time. It is a geometric mean over many schemas, in
which `jsonschema`'s 83 one-keyword cases count together as one, given as a
range: the lowest and the highest mean over the tuned and the held-out cases and
over the code layouts that were timed. "Validation" is of a
document that is already parsed; "parse and validation" adds reading its JSON.
"Generated" is the code json-schema-check writes, "library" its `Schema`. The
library and the runtime validator ran in one program, generated code and the
`macros` validators each in one of its own, all in the same session. A range
wholly above 1 is in bold.

**As Cargo builds it by default,** both sides:

| | Zen 3: generated / `macros` | Zen 3: generated / runtime | Zen 3: library / runtime | A73: generated / `macros` | A73: generated / runtime | A73: library / runtime |
|---|---:|---:|---:|---:|---:|---:|
| validation, yes or no | **1.26 to 1.33** | 0.35 to 0.37 | 0.85 to 0.90 | **1.21 to 1.30** | 0.37 to 0.38 | 0.92 to 0.97 |
| validation, every error | 0.83 to 0.86 | 0.35 to 0.37 | 0.89 to 0.90 | 0.81 to 0.83 | 0.36 to 0.39 | 0.88 to 0.90 |
| parse and validation, yes or no | 0.39 to 0.40 | 0.34 to 0.35 | 0.43 to 0.44 | 0.49 to 0.50 | 0.41 to 0.42 | 0.53 to 0.54 |
| parse and validation, every error | 0.39 to 0.41 | 0.34 to 0.36 | 0.47 to 0.48 | 0.47 to 0.49 | 0.40 to 0.42 | 0.54 to 0.55 |

**With smalti-json's opt-in build,** and full link-time optimisation on both
sides. The opt-in build needs nightly compiler features and has `unsafe` sections
with a machine-checked proof
([its README](https://github.com/quectosecond/smalti-json#choosing-a-build)
says how to switch it on):

| | Zen 3: generated / `macros` | Zen 3: generated / runtime | Zen 3: library / runtime | A73: generated / `macros` | A73: generated / runtime | A73: library / runtime |
|---|---:|---:|---:|---:|---:|---:|
| validation, yes or no | 0.98 to 1.05 | 0.33 to 0.34 | 0.95 to 1.00 | 0.99 to 1.04 | 0.33 to 0.36 | 0.96 to 1.05 |
| validation, every error | 0.72 to 0.75 | 0.31 to 0.34 | 0.94 to 0.97 | 0.74 to 0.76 | 0.32 to 0.35 | 0.90 to 0.94 |
| parse and validation, yes or no | 0.39 to 0.42 | 0.36 to 0.38 | 0.45 to 0.48 | 0.45 to 0.47 | 0.38 to 0.40 | 0.50 to 0.51 |
| parse and validation, every error | 0.40 to 0.43 | 0.36 to 0.38 | 0.49 to 0.51 | 0.45 to 0.47 | 0.38 to 0.40 | 0.52 to 0.54 |

What the means hide, for the same set, machines, compiler and versions:

- **At a plain yes or no on a parsed document, generated code is slower than the
  validators `macros` compiles,** as Cargo builds both: in 556 of the 704 cases
  on Zen 3 and in 552 on the A73, at most 5.2 times (SchemaStore's
  `foundryvtt-system-manifest`) and 7.7 times (a one-keyword schema with
  `anyOf`). With the opt-in build the two are about level in the mean;
  generated code is then slower in 409 and 437 cases, at most 4.6 and 5.8 times.
- **In the other rows it is faster in the mean, not in every case.** As Cargo
  builds both, it is slower than they are in 304 cases on Zen 3 and 287 on the
  A73 with every error, and in 77 and 95 at yes or no with the parse.
- **Documents of a few bytes take longer with the parse,** because smalti-json has
  a fixed cost for each document. On `jsonschema`'s 83 one-keyword cases, yes
  or no, as Cargo builds both, generated code took 1.76 times as long as the
  `macros` validators on Zen 3 and 2.23 times on the A73, and 1.64 and 1.74
  times as long as the runtime validator. If these cases counted one by one in
  the means, the table's 0.40 against `macros` for the tuned cases, yes or no with
  the parse, would be 0.54 on Zen 3, and its 0.49 would be 0.67 on the A73.
- **For every error of an invalid document, generated code is no faster than the
  library,** which it asks for them once its own verdict is no: 1.11 times the
  library's time on SchemaStore's invalid documents, on both machines.
- **Single cases differ far more than these means.** At yes or no, validation, as
  Cargo builds it, the library's figure against the runtime validator ran from
  0.05 to 7.6 on Zen 3 and from 0.06 to 6.5 on the A73. Measure with your own
  schemas.

The method is in [`bench/README.md`](bench/README.md). The whole table, with the
schemas where json-schema-check is slowest, is round 84 of
[`METRICS.md`](METRICS.md), which has every other measurement too, with what did
not work.

## How it is checked

- **The [JSON-Schema-Test-Suite](https://github.com/json-schema-org/JSON-Schema-Test-Suite)**
  at commit `245a45a`: all 3,844 cases that are run pass, 1,424 for draft
  2020-12, 1,383 for 2019-09 and 1,037 for draft 7. 72 are skipped, 36 in
  each of the first two, all of them about `dependencies`, a keyword those
  drafts no longer have. The suite's `format` and content tests are not
  run, since neither is checked here. The skip lists are in `tests/suite/`.
- **Generated code against the library:** both must give the same verdicts
  and the same errors, on the test suite, on the benchmark's schemas and on
  random schemas, but for the instances at the depth limit named above.
- **Against another validator:** json-schema-check and `jsonschema` 0.60.2
  were given the same 242,570 schemas, most of them generated, with instances
  for each, and agreed on 10.3 million verdicts. They differed 8,772 times, and
  no difference was a wrong verdict of json-schema-check; 773 more come from the
  depth limit named above. [`CONFORMANCE.md`](CONFORMANCE.md) lists every kind
  of difference, the specification's text that decides it, and what such a
  comparison cannot show.
- **Fuzzing:** 24 process-hours of coverage-guided fuzzing with libFuzzer, 19
  million inputs, on compiling schemas, validating, numbers, patterns, the depth
  limit and the generator. It found two faults, both fixed: a malformed percent
  escape that was accepted, and error reports whose cost grew exponentially with
  the instance's depth. What was left when it ended is the depth limit's
  exception named above. [`fuzz/README.md`](fuzz/README.md) says what each target
  checks.
- **What that found was fixed before this version:** wrong verdicts at the
  depth limit, malformed keywords that were ignored, and instances made to
  take far too long. [`METRICS.md`](METRICS.md) lists each.
- **What is not proven:** nothing here has a machine-checked proof.
  smalti-json's opt-in reader and parts of es-regex do; see their
  documentation.

```bash
tools/fetch_suite.sh     # downloads the test suite; without it its tests are skipped
cargo test --release
```

## Licence

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE)
or the [MIT licence](LICENSE-MIT), at your option. Contributions are
accepted under the same terms.

The crate carries the JSON Schema metaschemas (BSD-3-Clause), so its licence
expression is `(MIT OR Apache-2.0) AND BSD-3-Clause`, and, through es-regex,
Unicode data (Unicode-3.0). A program built with it carries them
too, and needs their notices, which are in
[`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md).

## Credits

The validator takes ideas from other work, not code. Compiling a schema into
instructions, and checking an object's members in one pass, are how
[Blaze](https://github.com/sourcemeta/blaze) and corvus-json-schema work
too, and deciding simple patterns by string comparison is done by Blaze and
by [`jsonschema`](https://github.com/Stranger6667/jsonschema). `jsonschema`
is also the yardstick for speed here, and part of the benchmark is its own.
The tests rest on Julian Berman's JSON-Schema-Test-Suite, and the
benchmark's larger schemas come from SchemaStore.
[`ARCHITECTURE.md`](ARCHITECTURE.md) and
[`CODEGEN-RESEARCH.md`](CODEGEN-RESEARCH.md) review this work and more, with
sources. If you know of earlier work they miss, please [open an
issue](https://github.com/quectosecond/json-schema-check/issues).

## Further reading

[`docs/README.md`](docs/README.md) says which documents are for users and
which are the project's working record.
