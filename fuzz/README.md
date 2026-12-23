# Fuzzing json-schema-check

Coverage-guided fuzzing with LLVM's libFuzzer, through `libfuzzer-sys`
(`PLAN.md`, stage 7). This is a separate package with its own empty
`[workspace]` and lock file: the validator's own build depends on smalti-json
and es-regex alone, and nothing here is built by `cargo test` at the
repository root.

There is no `cargo-fuzz`, as in smalti-json and es-regex: it is a wrapper that
would add a large crate tree to set a handful of rustc flags, and
`tools/fuzz.sh` sets those flags itself (its header says where each comes
from).

## Dependencies

`tools/fetch_fuzz_deps.sh` downloads seven crates, pinned by version and
sha256, the tree smalti-json and es-regex fuzz with, and unpacks them into
`../vendor/fuzz/`, which `.cargo/config.toml` makes the only source;
`Cargo.lock` pins the same versions. Nothing is fetched at build time, and
none of it is committed.

| crate | why | runs code at build time | licence |
|---|---|---|---|
| libfuzzer-sys 0.4.13 | libFuzzer itself | build script: compiles libFuzzer's C++ with cc | (MIT OR Apache-2.0) AND NCSA |
| arbitrary 1.5.0 | libfuzzer-sys's API; its `Unstructured` reads the generator's choices (`derive` off) | no | MIT OR Apache-2.0 |
| cc 1.8.0 | libfuzzer-sys's build | no (a build-time library) | MIT OR Apache-2.0 |
| find-msvc-tools 0.1.14 | cc; MSVC only | no | MIT OR Apache-2.0 |
| jobserver 0.1.32 | cc's `parallel` feature | no | MIT OR Apache-2.0 |
| libc 0.2.190 | jobserver, cc | build script: cfg probing | MIT OR Apache-2.0 |
| shlex 2.0.1 | cc | no | MIT OR Apache-2.0 |

The licences are those the crates' `Cargo.toml` files state; NCSA is LLVM's
licence for the libFuzzer sources libfuzzer-sys bundles. The harness has no
`unsafe` code of its own.

## Running

```bash
tools/fetch_fuzz_deps.sh       # once, on the host, not in a container
tools/fetch_suite.sh           # and fetch_metaschemas.sh, fetch_bench_data.sh:
                               # what the starting corpus is made from
tools/fuzz.sh build            # every target
tools/fuzz.sh seed             # the starting corpus
tools/fuzz.sh run validate     # 60 seconds (FUZZ_SECONDS), one process
tools/fuzz.sh campaign 4 600   # 4 processes, the targets in turn, 600 s each
touch fuzz/STOP                # ends every run; the corpus stays
tools/fuzz.sh replay bound fuzz/corpus/bound
tools/fuzz.sh tmin number fuzz/artifacts/number/crash-...
tools/fuzz.sh cmin validate
tools/fuzz.sh hours            # what has been run, from runs.log
```

A campaign goes on until `STOP` is there, and a later one starts from the
corpus the earlier one left. `tools/fuzz.sh`'s header lists the variables,
among them where the corpus lies, a machine lock and smalti-json's opt-in
build (`FUZZ_OPTIN=1`).

The build is a release build with debug assertions and overflow checks, for
smalti-json and es-regex too, with cargo-fuzz 0.13.2's instrumentation flags
and no sanitizer. A run has `-timeout=20`, a limit of 3 GB, and `-max_len`
4096 (`number` 512, `pattern` 1024); options given after the target come
later and win. `schema.dict` holds the keywords.

## Targets

| target | input | property |
|---|---|---|
| `validate` | a schema and up to a few instances | no panic, overflow or hang; `is_valid`, `validate` and `validate_with` under every `Options` give one verdict; errors exactly where it is "invalid", their texts readable, their places in the instance; both standard output forms say the same. The same question asked another way has the same answer: number literals kept, members the other way round, through a `$ref`, beside `unevaluated*` that hold for everything, through `not`. And the verdict is the slow validator's (`src/reference.rs`) where that reads the schema |
| `compile` | any bytes, or a generated schema, as each of the three drafts | an error or a compiled schema, never a panic, on the 8 MiB stack of libFuzzer's own thread; the schema's `$schema` decides over the dialect named; a schema that its metaschema takes and that has no reference is refused only for what no metaschema sees; `uri::percent_decode` is RFC 3986's |
| `codegen` | as `validate`, with a design | a module is written exactly where the runtime compiles the schema, twice the same; its text read back is the tree it was printed from; the tree gives the runtime's verdict or leaves it to the runtime |
| `bound` | recursive schemas, instances up to 3,000 levels deep | at the depth bound all ways still agree; the reference, which has no bound, gives the same verdict within it; past it, nothing is valid that the reference finds invalid |
| `number` | two literals, two values, or an array | order, integer, count, `multipleOf`, equality, canonical form and `uniqueItems` against `src/number.rs`, which reads the literals digit by digit; by the library, by the generated code's support module and through compiled schemas. Some arrays hold up to 300 numbers of one `f64`, whose hashes are one |
| `pattern` | a pattern and strings | the string operations of `src/ecma.rs` against es-regex |

**Inputs.** The first byte of `validate`, `compile`, `codegen` and `bound` is a
mode (`src/case.rs`): bit 0 says whether the rest drives the generator
(`src/generate.rs`) or is text, the schema and its instances with NUL bytes
between them. The generator reads every choice from the bytes, so that
libFuzzer's mutations change a schema's structure.

**What is left out.** A schema can ask for exponential work by its
construction, which would be a timeout and no finding. So a case is run only
if an upper bound on its evaluations, made from the schema's text
(`src/cost.rs`), is small; a timeout is then a finding. One slow kind is
known: a schema whose `$ref` leads back to itself without entering the
instance reports an error at each of the 4,096 levels, each with its whole
path, which takes about a second. The slow validator
does not read `$id`, dynamic references or references to another document;
there only the other ways of asking stand against the validator. No generated
module is compiled here: `codegen-tests/` does that.

## Is it any good?

A target that has never found anything proves little.

- `tools/fuzz_controls.sh OUT` plants one fault at a time in a copy of the
  library and runs the target that must find it, for 300 s at most; with
  `none-TARGET` it runs without a fault, where nothing may be found.
- `cargo run --release --bin tally -- validate 60000` runs a target's check
  over random generator inputs and says what became of them: how many
  compiled, were too costly, were valid, were answered by the reference.

## Cost

Two tools ask whether validation costs more than in proportion to the
instance. Their clocks are rough: they look for squares and worse. Run them
with a limit on memory (`ulimit -v`).

- `cargo run --release --bin hurt`: instances made to cost much against small
  schemas (long numbers, numbers of one `f64`, strings of one hash, long
  common prefixes, deep nesting), each doubled in size; `hurt patterns ..`:
  the tuning set's patterns against strings of their own characters.
- `cargo run --release --bin growth -- ..`: the tuning set's schemas on
  instances grown from their own.

Neither reads the held-out set.

## Corpus and findings

- `tools/fuzz.sh seed` builds `seedgen` without instrumentation, which writes
  the JSON-Schema-Test-Suite's groups, the tuning set's smaller schemas with
  their smallest instances, and inputs for the generator; each target keeps
  those that add coverage (`-merge=1`).
- `corpus/<target>/` is not committed, since it grows from other people's
  schemas.
- A crash lands in `artifacts/<target>/`, and a campaign passes that target
  over until the file is moved away. Minimise it (`tmin`), judge it by the
  specification's text where it is a verdict, and turn it into a regression
  test in `tests/`.
- `logs/` holds libFuzzer's whole output, `runs.log` a line a run.
