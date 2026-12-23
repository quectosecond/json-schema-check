# Working on json-schema-check

A JSON Schema validator for drafts 2020-12, 2019-09 and 7 (the last two
since `PLAN.md`'s stage 4c), built on
[smalti-json](https://github.com/quectosecond/smalti-json), with **no `unsafe` code in the default
build**. It began as an application written to find gaps in smalti-json's
API by real use, against an oracle other people built: the official
[JSON-Schema-Test-Suite](https://github.com/json-schema-org/JSON-Schema-Test-Suite).
Since 2026-11-04 it is a full project with smalti-json's goals, and since
2026-12-23 it is public (`PLAN.md`, Decisions). Its performance yardstick is the Rust
[`jsonschema`](https://github.com/Stranger6667/jsonschema) crate.

A validator leans on what a plain JSON reader does not: numbers as
mathematical values (`1` equals `1.0`, `1e400` is an integer), deep
equality, JSON Pointer, code-point lengths, object lookups, and documents
referring to each other. `PLAN.md` says where things stand and what comes
next; `FINDINGS.md` says what the work found out about smalti-json.

## Building and testing

Cargo fetches its two dependencies, smalti-json from crates.io and
es-regex from its repository, as the lockfiles pin them; the harness
(`bench/`) builds on checkouts of both beside this repository. The
metaschemas it
compiles in are in the repository (`metaschemas/`). The test suite is not:
`tools/fetch_suite.sh` fetches it, and without it the tests that need it
print a note and pass, so a merge's checks are run with it.

```bash
cargo build --release
cargo test --release                                  # unit, edges, CLI, suite
cargo test --release --test suite -- --nocapture      # the per-file table
cargo clippy --release --all-targets                  # zero warnings
cargo fmt --check
# the tests again on smalti-json's opt-in build, the one that counts
RUSTC_BOOTSTRAP=1 RUSTFLAGS="--cfg smalti_statefn --cfg smalti_unchecked --cfg smalti_unzeroed" \
  cargo test --release --target-dir target/optin
# the modules the generator writes (stage 10), compiled and run: the same
# four checks in codegen-tests/, a package of its own
(cd codegen-tests && cargo test --release --locked \
  && RUSTC_BOOTSTRAP=1 RUSTFLAGS="--cfg smalti_statefn --cfg smalti_unchecked --cfg smalti_unzeroed" \
     cargo test --release --locked --target-dir target/optin \
  && cargo clippy --release --all-targets --locked -- -D warnings && cargo fmt --check)
```

These are a merge's checks. `tests/suite.rs` fails if a case outside
`tests/suite/skips.txt` fails, if a listed case passes (unless listed by
`*`), or if an entry matches nothing, so the skip list stays exact.
`codegen-tests/` (since step 10.2, `CODEGEN.md`) has its build script
run `json_schema_check::codegen` over its cases, as a user's would,
compiles the modules with every warning an error, and checks that they
give the runtime's results. Since step 10.4 that is every report as well as
the verdict: the golden output and the standard output's test
(`tests/shared/`, which the root's `golden.rs` and `output.rs` run on the
runtime) run there on generated modules too, and three modules' source is
pinned (`codegen-tests/pinned/`; after a change made on purpose,
`JSC_PIN=write cargo test --release --test generated`).
Since step 10.5 they include the differential of generated code against
the interpreter (`codegen-tests/diff/`), with the tree the code is printed
from as its third side, so that a disagreement says which half of the
generator is at fault (`CODEGEN.md`, "Deciding and printing").
`codegen-tests/tests/trees.rs` compares the trees alone with the
interpreter, without building a module, on the whole corpus and tens of
thousands of random schemas. The differential's long run (before
publication) is `tools/cg_diff.sh`, and `tools/cg_controls.sh` checks that
broken generators are caught.

**The toolchain** is pinned in `rust-toolchain.toml` to **1.98.1**, the
compiler smalti-json and es-regex pin, so that each library builds here
exactly as it is tested there. The three move together, as a scheduled
round of their own (re-measure, re-tune), never by `rustup update`.

**The dependencies are published versions** (since 2026-12-23):
smalti-json from crates.io, and es-regex from its repository at a tag,
until it is on crates.io too. **es-regex is pinned** (Decision 2026-11-16,
`PLAN.md`): `es-regex.pin` names the commit json-schema-check links, and
the test `tests/pin.rs` (so every merge's checks) fails unless the
lockfiles name it. Moving es-regex is a commit made with
`tools/pin_es_regex.sh`, judged as any change is, in a round of its own.
**The harness is built on checkouts** of both beside this repository
(`bench/Cargo.toml`, `[patch]`), their uncommitted work included, so every
measurement names the smalti-json and es-regex commits it was built from
(`bench/build.sh` writes both into the build's record) and is taken on
committed trees; `bench/build.sh` refuses an es-regex checkout at any
commit but the pinned one, or with changed tracked files. To try the
validator itself on a checkout, give Cargo a `[patch]` in an untracked
`.cargo/config.toml`, and commit no lockfile written under it.

**The maintainer's setup (optional).** The maintainer runs every build,
test and script in a rootless container rather than on the host, because
build scripts, proc-macros and vendored sources execute code at build
time. The fetch scripts run on the host and drop their files where the
container reads them. That machine's rules live in the untracked
`CLAUDE.local.md`. Without such a container the commands above work as
they are.

## Goals: fast, safe, proven, portable, correct, honest

**In plain words** (Decision 2026-11-04, `PLAN.md`). json-schema-check is
a JSON Schema validator that is as fast as possible within these goals,
safe, and proven so. They are smalti-json's goals, in smalti-json's order,
applied to a validator.

1. **Fast:** as fast as possible without giving up safety: speed is never
   bought with `unsafe` that goal 2 does not allow. The goal is to be
   faster than `jsonschema` wherever possible, on the drafts the
   validator supports (2020-12, 2019-09 and 7); `jsonschema` is the
   yardstick. There is no target ratio; every gain
   counts, past `jsonschema` too. Architecture is chosen first, by a
   measured study, before any tuning (`PLAN.md`, stage 4). What is
   compared:
   - **Three phases, timed separately.** *Parse*: an instance's bytes to a
     document (`registry::parse` here, with the validator's parse
     options; a `serde_json::Value`, the input `jsonschema` takes, there).
     *Validate*: a parsed instance against a compiled schema. *Total*:
     both, per instance. Validate and total are scored; parse is measured
     and reported but not scored, because it is smalti-json's own
     business and is scored there.
   - **Compiled-schema reuse.** Each side compiles the schema once,
     outside the timed region (`Schema::compile`; `jsonschema`'s validator
     object), and validates every instance of the set with it.
     Compilation is timed on its own and reported beside the table,
     unscored.
   - **Two modes.** The verdict only (`Schema::is_valid`; `jsonschema`'s
     `is_valid`) and every error (`Schema::validate`; `jsonschema`'s
     `iter_errors`). Both count ("How a change is judged").
   - **The same draft and the same features.** The same draft on both
     sides, set explicitly rather than left to a default: the case's
     draft, which is its schema's `$schema` (2020-12, 2019-09 or 7), or
     the draft its set list names, or else 2020-12 (`bench/README.md`,
     "The sets"). `format` is not asserted on either side, nor, in draft
     7, `contentMediaType` and `contentEncoding` (which draft 7 lets a
     validator assert and `jsonschema` does by default), also set
     explicitly. No remote reference is retrieved on either side. A
     schema written for a draft the validator does not support, or one
     that one side cannot compile (a pattern this validator refuses, say),
     is left out and listed with the reason.
   - **The same verdicts.** A timing is compared only where both sides
     give every instance the same verdict. A disagreement is a correctness
     finding (goal 5), not a benchmark row.
   - **No network code in `jsonschema`.** It is built with its default
     features off where they bring in remote retrieval, so that no network
     code is compiled in or runs. Otherwise it is measured as its
     defaults configure it: that is the yardstick (Decision 2026-11-04,
     `PLAN.md`). Its compile-time validators (its `macros` feature) are
     a column beside it, not the yardstick; held untimed by Decision
     2026-11-07 and released with stage 10 (Decision 2026-12-17,
     `PLAN.md`), they are timed again from the next goal table on.
   - **The same build.** Both sides are compiled by the pinned rustc, with
     the same profile and flags, in the benchmark harness crate, one
     binary per smalti-json build, every binary with the machine flags
     of smalti-json's counted build (none on Zen 3 or the N2).
     **The validator on smalti-json's opt-in build counts** (its
     state-function reader with its three proven `unsafe` sections: U1,
     unchecked input reads, on aarch64; U3, the accessors' unchecked
     reads, on x86-64 and aarch64, since 2026-12-14; Z1, the unzeroed
     arena; the build smalti-json's own goal table counts); the one on
     smalti-json's default build is measured and reported beside it
     (Decision 2026-11-04, `PLAN.md`).
     The validator's own code is `forbid(unsafe_code)` in every build.
2. **Safe:** `#![forbid(unsafe_code)]` in the default build. `unsafe` only
   for a large measured gain, with a machine-checked proof; it is proposed
   first, never slipped in. Every dependency is stated and approved before
   it is pulled ("Dependencies" below).
3. **Proven:** required by 2. There is no `unsafe` here today, so nothing
   needs a proof yet; smalti-json's reader and accessors carry their own
   (Verus). Any `unsafe` that comes in comes with a proof, and that proof
   gates every later change to its code, as smalti-json's G3 proof gates
   its reader.
   Long term: proofs of properties where feasible, for example that
   validation terminates and cannot panic.
4. **Portable:** stable Rust on any target by default. Faster paths that
   need nightly or a particular target are opt-ins, switched by `--cfg`
   (set only by whoever builds the final binary), never by a Cargo
   feature, which any dependency could turn on for everyone. Never lean on
   today's hardware limits.
5. **Correct:**
   - JSON-Schema-Test-Suite at a pinned commit, every skip listed in
     `tests/suite/skips.txt` with its reason;
   - differential testing against `jsonschema`, on the suite and on
     generated instances, every disagreement explained: its input, which
     side is right, and the specification text that decides it
     (`CONFORMANCE.md`; `bench/examples/differential/`);
   - coverage-guided fuzzing (`fuzz/`, `tools/fuzz.sh`), its targets shown to
     find planted faults (`tools/fuzz_controls.sh`);
   - Bowtie, a harness that runs many JSON Schema implementations against
     the suite, as a possible later step.

   A wrong verdict is a bug.
6. **Honest:** measured claims only, pinned compilers and versions,
   negative results recorded, prior art respected. A public performance
   statement is relative to the benchmark set, machines, compilers and
   versions named in the same paragraph. Nothing goes public unless the
   maintainer decides.

**Decide by these goals** (as in smalti-json). Sessions and agents decide
questions the goals settle (rule edge cases, housekeeping) and record the
decision and its reason in `PLAN.md` or `METRICS.md`. They bring the
maintainer only what this file reserves to the maintainer: new `unsafe`,
dependencies, pin moves, floor breaks, API changes (here or in
smalti-json), and anything outward-facing. They bring as well real
trade-offs between goals, and questions about the goals themselves.

## Dependencies

**smalti-json and es-regex only**, both the maintainer's own. Any
other crate, dev-dependencies included, needs the maintainer's approval,
stated first: the crates, the transitive tree, and anything that runs at
build time (build scripts, proc-macros). A zero-`unsafe` guarantee means
something only if it holds transitively, and the concern is supply chain,
not disk.

| crate | version | approved |
|---|---|---|
| smalti-json | 0.1.1, crates.io | the maintainer's own library |
| es-regex | 0.1.0, its repository's tag `v0.1.0`, at the commit `es-regex.pin` names | the maintainer's own engine; the maintainer, 2026-11-08 (`PLAN.md`, stage 8); pinned 2026-11-16; its 0.1.0 release (`32fcbee`) since 2026-12-06 (`METRICS.md`, round 50); its public repository's `836ee66` since 2026-12-23 (the same code but for two test modules) |

- **smalti-json**: its default build has no dependencies and is
  `forbid(unsafe_code)`; its opt-in build's `unsafe`, three sections
  (U1, U3 and Z1, each behind its `--cfg` and compiled only where
  pointers have 64 bits), is proven by Verus (its AGENTS.md). U3 is in
  its master since `17ad21c` (2026-12-14) and in its 0.1.1 release
  (`7238a5c`, the same code).
- **es-regex**, the ECMA-262 engine behind `ecma::Pattern` ("Scope"
  below), checked in its checkout at `a41f8e0` (2026-11-11), again at
  `a8017de` (2026-11-14, `METRICS.md` round 22) and at `32fcbee`, its
  0.1.0 release (2026-12-06, round 50; its public repository's commit
  `836ee66` differs from it in documents and tests alone): **no dependencies**, no
  build script, no proc-macro, no feature; **no `unsafe` in any build
  plain rustc makes:** `src/lib.rs` has `#![forbid(unsafe_code)]` unless
  `cfg(verus_keep_ghost)` is set, which only the Verus verifier sets for
  es-regex's proofs (its `docs/VERIFICATION.md`); under it the lint is
  `deny` and `src/trusted.rs`, compiled only then, holds the proof's
  trusted specifications, two of them `unsafe trait`s; the word occurs
  nowhere else in its code; `no_std` with `alloc`. Two configuration
  flags of its own, `es_regex_reference` and `es_regex_fuzzing`, compile
  its fuzz crate's oracles into the library; no build here sets them, and
  neither module holds `unsafe`. Its toolchain is pinned to 1.98.1, this
  crate's. Its licence is
  `(MIT OR Apache-2.0) AND Unicode-3.0`: its Unicode tables (17.0.0) are
  compiled into the validator, so a distributed binary carries the
  Unicode notice (`PLAN.md`, stage 9). It replaced regex-lite 0.1.9 (the
  dependency of 2026-11-04) in round 16 (`METRICS.md`).
- **Crates that only measure or test against others** (`jsonschema` for
  the benchmarks and the differential tests, `libfuzzer-sys` for fuzzing)
  live in crates of their own, as smalti-json's `fuzz/` does, never in
  the validator's `[dependencies]` or `[dev-dependencies]`. Each tree is
  approved before it is fetched (`PLAN.md`, stages 3 and 7).
  - `bench/`: `jsonschema` 0.60.2, default features off, pinned with its
    whole tree in `bench/Cargo.lock` (65 crates built on Linux; each
    build script, proc-macro, licence and `unsafe` count in
    `bench/README.md`), fetched by `tools/fetch_bench_deps.sh` into a
    local registry and built offline (`PLAN.md`, Decisions). Its
    `macros` feature, for the compile-time validators' column only, adds
    8 crates in a binary of its own (approved 2026-11-04, listed the same
    way).
  - `fuzz/`: `libfuzzer-sys` 0.4.13 and the six crates under it, the tree
    smalti-json's and es-regex's fuzz crates lock, listed in
    `fuzz/README.md`, fetched by `tools/fetch_fuzz_deps.sh` and built offline
    (since 2026-12-22, `PLAN.md`, stage 7).

## Downloaded data and the network

- **Downloaded data is never committed** (`data/`, `vendor/`), the
  metaschemas excepted (below).
  - `data/suite/`: JSON-Schema-Test-Suite at commit
    `245a45abc90190c0bff04d97e6d2b541b4bb9f12` (2026-11-03), GitHub's
    tarball, sha256
    `b60bdf58fd414e9b86c8be70b03e3b2d596b8bc3bc822a2083d86041cea4b20e`.
    Licence **MIT** (Copyright (c) 2012 Julian Berman).
  - **The metaschemas are the one exception** (`metaschemas/`, since
    2026-12-22): 17 files of json-schema-spec, committed unchanged,
    because the crate compiles them in (`include_bytes!`), so that a clone
    or a package without them does not build. The exception is for these
    files alone. They are the draft 2020-12 metaschemas (`schema.json`,
    `meta/*.json`) at the tag `draft-bhutton-json-schema-01` (commit
    `add836e705c9a07434c467b6b90946ba45258a73`), and the draft 7
    metaschema and the draft 2019-09 one with its six vocabulary
    metaschemas at the heads of the `draft-07` and `2019-09` branches,
    which hold each draft's errata (commits
    `20a3fee852db88519dcb3bb329b7a872ebad8953` and
    `c8eb3d320f60eca7cfb18da25337a426ceb40eaa`, 2024-01-08). Each file's
    sha256 is pinned in `tools/fetch_metaschemas.sh`, which can fetch them
    again, and `tests/metaschemas.rs` checks the committed files against
    those sums. None of the three commits carries a licence file; the
    repository's `LICENSE` (added later in 2022) is **BSD-3-Clause**
    ("JSON Schema Specification Authors"), with the Academic Free License
    3.0 only for works marked with it. `metaschemas/LICENSE` holds the
    notice and `metaschemas/README.md` says where it is from; a
    distributed binary needs it (`THIRD-PARTY-NOTICES.md`).
  - `data/bench/` (`tools/fetch_bench_data.sh`; `bench/README.md`, "The
    data"): `jsonschema`'s benchmark data at commit
    `0b657fa991c9333908e8c51e8a582d602aac5391` (its tag `rust-v0.60.2`;
    MIT, with two Apache-2.0 OpenAPI files), and SchemaStore at commit
    `5decc3eb24dc77847a428816a9dcefb44bc9cc73` (Apache-2.0), each
    tarball pinned by sha256, licences checked at fetch time. The tuning
    and held-out sets are listed by file in `bench/sets/`; their contents
    are not committed.
  - `vendor/bench/`: the harness's local registry
    (`tools/fetch_bench_deps.sh`), every `.crate` checked against
    `bench/Cargo.lock` and the crates.io index.
- **The fetch scripts** (`tools/fetch_suite.sh`,
  `tools/fetch_metaschemas.sh`, `tools/fetch_bench_deps.sh`,
  `tools/fetch_bench_data.sh`, `tools/fetch_fuzz_deps.sh`) pin every file by sha256, delete a file
  whose checksum differs and stop, and refuse to run inside the
  container.
- **No network, ever.** A `$ref` to a URI no loaded document carries is a
  compile error ("remote references are never fetched"). The tool
  resolves references within the document, to the bundled metaschemas,
  and to files the caller loads from disk with `--ref`.
- **The suite's `remotes/`, in the tests only** (Decision 2026-11-04,
  `PLAN.md`): the suite harness loads the suite's own `remotes/` from
  disk under `http://localhost:1234/`, as the suite's README says to run
  it, so that `refRemote.json` runs. It is test code with no network
  access; the tool gains nothing from it.

## Scope (approved by the maintainer, 2026-11-04)

- **Dialects: drafts 2020-12, 2019-09 and 7** (Decision 2026-11-04,
  `PLAN.md`; stage 4c). A subschema's `$schema`, or its document's, picks
  its draft; a document without one is read as its root schema's
  dialect, 2020-12 for a root without one (`Schema::compile`, the command
  line), or as the dialect a caller names (`Schema::compile_as`). A
  compile-time front end per draft (`src/schema.rs`) reads each into the
  same internal form, so that validation speed does not depend on the
  draft; it adds 240 lines, 4.7%, to the validator's source (non-test
  lines of `src/` without comments and blank lines, `tools/sloc.sh`:
  5,398 against 5,158 for the same design with 2020-12 alone; the limit
  is about 10%, and a design over it goes back to the maintainer).
  Drafts 4 and 6 are not supported (Decision 2026-11-04, `PLAN.md`).
  - **2020-12:** `$schema` may name the 2020-12 metaschema or a loaded
    metaschema whose `$vocabulary` uses 2020-12's vocabularies (a
    required unknown vocabulary is a compile error, an optional one is
    ignored, as the specification says). Draft 7's `dependencies` is an
    unknown keyword here.
  - **2019-09:** its metaschema or a loaded one with 2019-09's
    vocabularies (its applicator vocabulary holds `unevaluated*`).
    `$recursiveRef` and `$recursiveAnchor` are the dynamic reference: a
    `$recursiveRef` whose target has `"$recursiveAnchor": true` goes to
    the outermost schema resource in the dynamic scope whose root has it
    too. `items` as an array is the prefix and `additionalItems` the
    rest; `contains` evaluates no item for `unevaluatedItems`.
    `dependencies`, `prefixItems`, `$dynamicRef` and `$dynamicAnchor` are
    unknown keywords.
  - **Draft 7:** its metaschema (`http://json-schema.org/draft-07/schema#`,
    under either scheme, the fragment optional). Every keyword beside
    `$ref` is ignored, `$id` included; an `$id` with a fragment names an
    anchor; `items` as an array and `additionalItems` as in 2019-09;
    `dependencies` with an array is `dependentRequired`, with a schema
    `dependentSchemas`; `definitions` holds subschemas. `$anchor`,
    `$defs`, `prefixItems`, `unevaluated*`, `dependentRequired`,
    `dependentSchemas`, `minContains`, `maxContains`, `$dynamicRef` and
    `$recursiveRef` are unknown keywords.
- **`$ref`, `$dynamicRef`, `$recursiveRef`, `$anchor`, `$dynamicAnchor`,
  `$recursiveAnchor`, `$id`**: within the document and to loaded
  documents (the bundled metaschemas, `--ref` files), across drafts
  (a document of one draft may refer to another's). Embedded resources,
  URNs, pointer fragments with percent escapes, and the dynamic scope all
  follow the specification.
- **`format` is an annotation**, never asserted (the specification allows
  this). `--annotations` reports where each `format` applied on the
  successful evaluation path. The format-assertion vocabulary is not
  supported: a metaschema requiring it is refused.
- **`pattern`, `patternProperties`** (ECMA-262 regexes): matched by
  es-regex, which implements ECMA-262's grammar and semantics with the
  `u` flag directly (code points, as the suite expects; Unicode 17.0.0),
  unanchored, with no translation into another dialect. Everything `u`
  mode has is accepted: lookahead and lookbehind, Unicode property
  escapes (`\p{...}`), named groups, modifiers, and backreferences in the
  class es-regex matches within its bound. Refused at compile time, with
  es-regex's reason: a pattern that is not valid with the `u` flag, the
  forms ECMA-262 keeps for patterns without it among them (Annex B: a
  lone `{`, `}` or `]`, an identity escape of a character that is no
  syntax character); a backreference outside that class; and a pattern
  over one of es-regex's limits. A lone surrogate escape is valid and
  matches nothing. es-regex decides what is accepted; a pattern of one
  of a few simple shapes is then matched by string operations in
  `src/ecma.rs` (its module docs list them). The engine sits behind
  `ecma::Pattern` (`compile`, `is_match`), the only regex type the rest
  of the crate sees, and `src/ecma.rs` is the only file that names
  `es_regex`.
- **Content and meta-data vocabularies** (`contentMediaType`, `title`,
  ...): annotations, not reported, in every draft (draft 7 lets a
  validator assert `contentMediaType` and `contentEncoding`; this one does
  not, and the suite's `draft7/optional/content.json` is not run).

## Design decisions

Each is documented in the code where it is made.

- **Duplicate keys are a parse error** in schemas and instances
  (`registry::parse_options`, smalti-json's `reject_duplicate_keys`).
  JSON Schema's data model has none, and a schema validated under "first
  wins" (smalti-json's `get`) while the consumer reads "last wins" would
  check the wrong value (smalti-json's USAGE.md says the same).
- **A UTF-8 byte order mark is skipped** (smalti-json rejects it).
- **Numbers** (`src/num.rs`): compared exactly across smalti-json's three
  forms (64-bit integer, `f64`, raw literal). A float's value is its
  `f64`; `multipleOf` takes a non-integer float as its shortest decimal
  (the decimal the author wrote, whenever it has at most 17 digits) and is
  decided exactly with a small big-integer routine whose cost is bounded
  by the digit strings, whatever the exponents. What smalti-json's reading
  loses (digits past an `f64`, `1e-400` read as 0) is listed in
  `FINDINGS.md` and pinned by `tests/edges.rs`. Stage 1 (`PLAN.md`)
  decides on the literal instead, once smalti-json round 177 lands.
- **The schema is checked against its metaschema** on the CLI before it
  is compiled (`--no-meta` skips it); a malformed keyword value is a
  compile error anyway.
- **Base URI**: the CLI loads every file under its `file:` URI, so
  relative `$ref`s between `--ref` files resolve as on disk. The suite
  harness loads test schemas as
  `https://json-schema-check.invalid/schema.json`.
- **Evaluation depth is bounded** (`validate::MAX_DEPTH`, 4096 nested
  subschema evaluations): `{"$ref": "#"}` fails with a message instead of
  overflowing the stack. An instance whose evaluation cut a subschema off at
  the bound is invalid under every keyword, `not` and `if` included, and the
  report names the bound (Decision 2026-12-22, `PLAN.md`): the validator does
  not know the answer, and a wrong "valid" is the worse mistake. The CLI and
  the suite run validation on a thread with a large stack.
- **Error messages**: one per failed assertion, with instance location,
  keyword location (through `$ref`) and absolute keyword location, as
  JSON Schema's "basic" output names them. A failed `anyOf`/`oneOf` names
  the first error of each subschema, and that error its own if it is
  another such, four levels deep and through at most 1,000 subschemas an
  error (Decision 2026-12-22, `PLAN.md`), so that an error's cost is bounded
  by the schema and not by the instance's depth; errors inside `not`, `if` and
  `contains` are not reported. An error is a lightweight record (where,
  which rule, the values its message needs) whose texts are built when
  read (`src/output.rs`; Decision 2026-11-04, `PLAN.md`), so an error
  nobody reads costs no formatting; what is read is unchanged
  (`tests/golden.rs`). `--output` writes JSON Schema 2020-12's standard
  output, "basic" or "flag" (`Format`), checked against the suite's
  output schema and output tests (`tests/output.rs`).
- **Compile once, validate many**: `Schema::compile` builds the compiled
  form once: the tree of keywords (`src/schema.rs`) lowered into one
  instruction array (`src/program.rs`; `ARCHITECTURE.md`, C1), which
  `src/validate.rs` runs, compiled twice, for the verdict and for
  reports. The bundled metaschemas are parsed and indexed once per
  process. The CLI's JSON-lines path reuses one `Document` for every
  line.
- **A keyword's code is a function of its own, laid in the order of
  the kinds** (`src/validate.rs`, `op`; `src/program.rs`, `Op`): the
  evaluator's `op` only chooses and leaves by a jump for the keyword's
  function, naming all the kinds one by one (one indirect jump on
  aarch64 too, where LLVM builds a jump table only from 13 runs of
  cases) and the rarely run ones through a function that only passes
  on. In a build linked as one module a function lies where it is
  first referred to, so the order of `Op`'s kinds, the pass-ons, and
  the order in which `validate_with` names the two entries lay the
  functions a validation runs together, each entry beside its
  evaluator (`METRICS.md`, round 17). A build linked otherwise orders
  them by its own rules and loses nothing by it.

## The tool

```text
json-schema-check [--lines] [--ref FILE]... [--json | --output[=basic|flag]]
                  [--annotations] [--first] [--no-meta] [-q] SCHEMA [INSTANCE...]
json-schema-check --emit-rust[=NAME] [--base-uri URI] [--ref FILE]... [--no-meta] SCHEMA
```

Exit status 0 if every instance is valid, 1 if one is invalid or not
JSON, 2 for a usage error, an unreadable file, or a schema that cannot be
used. `--emit-rust` (stage 10, `CODEGEN.md`) validates nothing: it writes
a Rust module that validates against SCHEMA to stdout
(`json_schema_check::codegen`), the schema loaded under `--base-uri` or
its own absolute `$id` and each `--ref` file under its path relative to
the schema's, never under a `file:` URI, so that no path of the machine
goes into the code; status 0, or 2.

## smalti-json changes

- **What the validator needs from smalti-json and is not schema-specific
  is made in smalti-json, under smalti-json's rules:** its tests and
  golden output, its Verus proof gate for any reader or arena change, its
  measurement and score for any change to its timed code, and the
  maintainer's approval for any API change. The split is a decision
  (`PLAN.md`, Decisions): general JSON helpers there, schema logic here.
- **Never patched around silently:** no fork, no vendored copy, no
  `[patch]` section. Until a change lands, the validator works around the
  gap in its own code, says so where it does, and pins the behaviour with
  a test.
- **Every gap is recorded in `FINDINGS.md`:** what was needed, what the
  tool did instead, and what API would help, ranked by importance. When
  smalti-json has the API, the validator moves onto it and deletes its
  workaround, and `FINDINGS.md` says so.
- A smalti-json change made for this project is recorded in smalti-json's
  own record (its METRICS round); this record cites the round.

## Before believing a benchmark

The harness is `bench/` (`PLAN.md`, stage 3; `bench/README.md` says how
it times and how to run it). The README states round 84's figures and
no others (goal 6). The
method is smalti-json's (its AGENTS.md, "Before believing a benchmark",
and its DESIGN.md, "Benchmark variance"), applied to a validator:

- **Medians, not bests:** three interleaved runs at least, each run's
  median per-iteration time, read with its distribution.
- **Sessions** (Decision 2026-11-07, `PLAN.md`; `bench/README.md`,
  "Sessions"): goal tables and the sessions before a merge time every
  case of both sets. Outside goal tables an A/B times the scored rows
  alone (`ROWS=scored`), unless the change moves work into the parse or
  compilation; a routine A/B also times the routine subsample
  (`SETS=routine`: every case but SchemaStore's draft 7 ones, and 50
  draft 7 schemas a set by the split's key). Sessions are compared only
  with sessions of the same knobs.
- **Code layouts:** a change is A/B'd under at least two layouts (three
  for a claimed win) and kept only if it wins under most. The layouts are
  smalti-json's: d16, f64, l64, and n23 and n23f under the nightly.
- **Counters before explanations;** hypotheses are labelled as such.
  smalti-json's record found that removing instructions did nothing four
  separate times while changing memory and layout behaviour gained most:
  reasoning about instruction counts is not measurement.
- **One machine, one run at a time:** timed runs on a shared machine take
  that machine's lock, so that no two projects' runs overlap (the local
  file names it).

**Pinned: compilers and versions.** Compiler versions alone move such
numbers by tens of percent (smalti-json, round eighty-two), so nothing is
chased change by change:
- rustc 1.98.1 for both sides, the pin smalti-json uses; the nightly
  smalti-json uses (LLVM 23) for the next-compiler column.
- `jsonschema` at one pinned version, its whole tree pinned by checksum,
  chosen with its crate list (`PLAN.md`, stage 3).
- smalti-json at a named commit; the suite and the benchmark data at
  pinned commits or checksums.
- Moving any of them is a scheduled round of its own (re-measure the goal
  table, re-tune), never a side effect of an update.
- es-regex at the commit `es-regex.pin` names, checked by `tests/pin.rs`
  and `bench/build.sh`; moving it is a commit to the pin, judged as any
  change is (Decision 2026-11-16, `PLAN.md`).
- A change to the validator's hot paths or to the parse is also A/B'd
  under the next compiler, unscored. A change that loses there beyond
  noise (its weighted score, "Weighted cores" below) is winning on
  register-allocation luck and is rejected or reworked, unless the
  maintainer decides otherwise.

**The machines** are smalti-json's: Zen 3, and the Odroid N2's Cortex-A73
and Cortex-A53 cores. A round times Zen 3 and the A73; the A53 is timed
for goal tables alone, an unscored column beside them (Decision
2026-11-19, `PLAN.md`). The rules are the same on every machine unless a
well-grounded reason says otherwise (the CPU architecture, its
instruction decoding, the compilers); a rule that treats one machine
differently says why. Differences of number, not of rule, stand: each
machine's noise is its own. The weights and bounds of "Weighted cores"
("How a change is judged") treat the cores differently, and say why:
the servers a validator is deployed on, and for the A53 what its
sessions cost a round against what they decided. Access, setup and recipes are machine details
and live in the untracked `CLAUDE.local.md` (and smalti-json's
`bench/machines/`).

## How a change is judged

smalti-json's model (its AGENTS.md, "How a change is judged"), as the
maintainer decided it for this project (Decision 2026-11-04, `PLAN.md`),
with the cores weighted since 2026-11-18 and the A53 out of the rounds
since 2026-11-19 ("Weighted cores", below).
Not "no regression anywhere" but a score toward the goal:

- **A cell** is one benchmark case x one core (Zen 3, the A73; the A53
  in goal tables alone, "Weighted cores") x one
  scored phase (validate, total). A **benchmark case** is one schema with
  one instance set, in one mode (verdict only, every error). The parse
  phase and compilation are measured and reported beside the cells, not
  scored.
- **The micro cell** (Decision 2026-11-04, `PLAN.md`): `jsonschema`'s
  keyword micro cases (one keyword, a tiny instance; ids `kw/...`) count
  together as **one cell per core and phase**, whose value is the mean
  of their `log(r)` over both modes. Every other case (the error cases,
  OpenAPI, `unevaluated*`, the whole schemas, SchemaStore) stays its own
  cell. A core's tuning set was thus 58 cells, 2 micro cells and 56
  others; regrown with drafts 7 and 2019-09 (stage 4c) it is 2 micro
  cells and 1,292 others, kept unweighted by draft (`PLAN.md`,
  Decisions, 2026-11-07).
- **The ratio `r`** of a cell is json-schema-check's median time over
  `jsonschema`'s (its defaults, the yardstick), both from the same
  session and the same binary, on smalti-json's opt-in build (the
  counted build); below 1 is faster. The default build's `r` is reported
  beside it, unscored.
- **Score:** over a core's cells in a layout, the micro cells included,
  the sum of `log(r)` before minus after: the core's score. Within a
  core every cell weighs the same and counts, with no cut-off. A change
  within noise counts as zero. The cores are weighted, and a change is
  kept only if the weighted score is positive in every scored layout
  ("Weighted cores"). `bench/src/bin/tables.rs` computes it (`tables
  score`, `tables judge`) and the distance to parity, the sum of
  `log(r)` itself.
- **Noise:** a change smaller than that machine's A/A spread for the row
  (the same binary against a copy, the same protocol) counts as zero. The
  spreads are measured with the first goal table; smalti-json's figures
  are for its rows, not these. The first measurement (`METRICS.md`,
  round 1, Zen 3) gives a spread per cell, from about 0 to 8.5%, and
  shows cells drifting together between sessions, so a change is scored
  only from an interleaved A/B in one session. A micro cell's noise is
  its own A/A spread, the change of the mean (`tables aa`). On the N2,
  small keyword and error cases' `total` rows and the micro cell's
  `total` take the largest spread of six A/A sessions on the merged code
  (Decisions 2026-11-05 and 2026-11-06, `METRICS.md` rounds 7 and 8):
  one session understated them, as their parse time varies between
  processes. In an A/B between two builds a cell's noise is the larger
  of its spread and its **placement noise**, its largest loss in six
  placement A/As (two builds of the same behaviour, placed differently)
  over both layouts of its core, **capped at 10%**, in every layout of
  that core; a cell they have not measured keeps its spread alone
  (Decision 2026-11-09, `PLAN.md`; `bench/noise/placement-<core>.txt`,
  which `tables score` and `tables guard` read). Two builds place every
  function differently, which moves single cells beyond their spread,
  while a loss past 10% is not dismissed as layout.
- **Floor:** no cell may get worse by more than **its core's bound
  beyond noise** (5% on Zen 3, 10% on the A73;
  "Weighted cores") without the maintainer's approval, so that a large
  win on one schema
  cannot quietly sink another. It applies to every case's cells one by
  one, each micro case included, so a regression in one keyword is
  caught although the micro cases are scored together.
- **Work moved between phases is timed where it lands.** A change whose
  gain comes from moving work out of one phase (from validation into the
  parse, say, or into compilation) is judged by total too, with the same
  score and floor, and compilation's time is read beside it.
- **The tuning set** is what the score's cells are made of:
  `jsonschema`'s own benchmark cases, if their licence allows, and a
  subset of SchemaStore's schemas that ship test instances. Work may aim
  at it: profile it, tune on it.
- **Held-out guard:** a second SchemaStore subset, disjoint from the
  first, chosen once by a recorded seed and listed by file in the
  repository. It is measured, but never tuned on, never profiled for
  leads, and never used to pick between variants. A change must not lose
  beyond the larger of its core's bound (5%, 10%; "Weighted
  cores") and noise on any of its files. A loss means reject or rework;
  which flagged cells are losses is read as "Placement" says (below).
  The held-out files are not scored.
- **The held-out guard for the generator** (Decision 2026-12-22, `PLAN.md`,
  the maintainer's). A change to the code generator (stage 10, judged by
  `tables judge --jscg`) is read by the set's gain and a cap, in place of
  the guard above. It passes if both hold:
  - **the held-out set gains as a whole:** its weighted score, taken as the
    tuning set's is (a change within noise zero, the cores' weights), is
    positive in every scored layout;
  - **no held-out cell loses past the cap:** more than 15% of its own time
    (or its noise, if that is larger), on either core, in two or more of
    that core's scored layouts, following the change by the pads. The pads
    are read at the core's bound (5%, 10%), so the cap is no way around
    them.

  A held-out cell that loses past its core's bound and not past the cap is
  recorded with its own times and blocks nothing. The rest of the guard
  stands: the set is never opened, profiled, counted, tuned on or used to
  pick between variants. The floor stands too: a tuning cell's loss is the
  maintainer's to approve. A change to the runtime keeps the guard above.
- **Placement** (Decision 2026-11-11, `PLAN.md`; it replaces the
  placement exception of 2026-11-05): two builds place code differently,
  and that alone moves single cells past their noise, so a flag is read
  against json-schema-check's own time before it counts. A cell the
  floor or the held-out guard flags is a loss of the change if, and only
  if, json-schema-check's own time on that cell's row is more than its
  core's bound (5% on Zen 3; "Weighted cores") slower than the
  baseline's in two or more of that core's scored layouts (d16, f64
  and, where it is measured, l64). Own time is the row's time on
  json-schema-check's side alone, the median over the session's runs of
  each run's median, after over before. Every other flagged cell is
  placement: it is recorded in `METRICS.md` with its own times and needs
  no approval. The rule is the same on every core but for the bound, for
  the floor (each case's cells one by one, the micro cases' included)
  and for the held-out guard alike. Which cells are flagged is the noise
  rule and the 10% bound above with the floor's and the guard's bounds.
  A change is kept if its weighted score (the micro cell pooled) is
  positive in every scored layout and no flagged cell is a loss; a
  tuning cell that is a loss breaks the floor and needs the
  maintainer's approval, a held-out cell that is one means reject or
  rework. Because a cell is a ratio to `jsonschema` in the same binary,
  a flag says that the ratio moved and not which side moved it; own time
  in two layouts says whether json-schema-check lost, in a way one
  layout's draw cannot.
- **Weighted cores** (Decision 2026-11-18, `PLAN.md`, the maintainer's,
  amended by the maintainer's Decision 2026-11-19, which drops the A53
  from rounds; they supersede the older rules where they conflict). The
  cores count by how close each is to the servers a validator is
  deployed on:

  | core | weight in the score | bound |
  |---|---:|---:|
  | Zen 3 | 1 | 5% |
  | Cortex-A73 | 0.25 | 10% |
  | Cortex-A53 | 0: not timed in rounds since round 29 (0.1 in rounds 26 to 28) | none (20% in rounds 26 to 28) |

  - **The A53 dropped from rounds** (Decision 2026-11-19, `PLAN.md`, the
    maintainer's; from round 29 on): nothing of a round is timed on the
    A53 (no refill sweep, routine session, screening, freeze or judged
    session), and no rule reads it in a round. Goal tables keep it, an
    unscored column reported beside the table (stage 5's kind). Because
    in rounds 26 to 28 it changed no decision while taking about half
    the N2's timed hours, and the instruction-cache canary it was kept
    for is left to the A73's bound and to each round's code-size note
    (each form's `.text` and the sizes of the functions it changes);
    what is given up is per-round evidence on an in-order core, which
    the goal tables keep (`METRICS.md`, "The A53 dropped from rounds
    (2026-11-19)").
  - **The weighted score** of a layout is the sum, over the cores timed
    in it, of each core's score times its weight (d16 and f64: Zen 3 and
    the A73; l64: Zen 3 alone). **The merge test:** the weighted score is
    positive in every scored layout (d16, f64, l64). A core's own score
    may be negative.
  - **The bound** is how far a loss must go before it blocks a merge,
    and it takes the place of the 5% or 3% each rule named: the floor
    flags a tuning cell worse by more than its core's bound beyond its
    noise; the guard a held-out cell worse by more than the larger of
    its core's bound and its noise; and a flagged cell is a loss only if
    json-schema-check's own time on its row is more than the bound
    slower in two or more of the core's scored layouts. The pads'
    reading of a loss cell (the form's pad slower than the baseline by
    more than the bound in every layout where the cell lost, and the
    baseline's pad within it, follows the change; else it follows the
    build) takes the bound too. **Noise and placement apply as
    before**: a cell's noise is the larger of its spread and its
    placement noise capped at 10%, and only the bound past it differs
    by core.
  - **The next compiler** is read by the same weights: a change loses
    there if a next-compiler layout's weighted score is negative (n23:
    Zen 3's full sets with the A73's routine sets; n23f: Zen 3's alone).
  - **Early stopping** (Decision 2026-11-18, `PLAN.md`): T1 (a validate
    row more than 30% slower in two scored layouts of a core, Zen 3 or
    the A73) and T2 (Zen 3's held-out rows, more than 7% in d16, f64 and
    l64, the guard flag at Zen 3's 5%) stand, both above every judged
    core's bound; futility reads the weighted score, once Zen 3 and the
    A73 have their d16 and f64 sessions.
  - **Scope:** json-schema-check's changes and es-regex's as judged here
    (a move of `es-regex.pin`). smalti-json keeps equal weights under
    its own rules, its A53 included, a smalti-json change made for this
    project included.
    `bench/src/bin/tables.rs` holds the weights and bounds (`CORES`, the
    A53 with weight 0 and no bound); `tables score`, `tables guard` and
    `tables judge` apply them and ignore an A53 session with an
    `# ignored:` line; `--with-a53` reads by the weights and bounds of
    2026-11-18, which judged rounds 26 to 28, and `--equal` by the rules
    before 2026-11-18.
  - **Superseded text**, where it conflicts: "every cell weighs the
    same" across cores (Decision 2026-11-04) and the reading of the
    score as positive in every scored layout of every core; the floor's
    "5% beyond noise" (Decision 2026-11-04), the guard's "about 3%,
    smalti-json's guard" (Decision 2026-11-04) and "the larger of 3%
    and it" (Decision 2026-11-09), on the A73 and the A53 the 5% of own
    time (Decision 2026-11-11) and of the pads' reading, and futility
    read per core (Decision 2026-11-18, early stopping). On Zen 3 only
    the guard moves, from 3% to 5%. Since 2026-11-19, where they name
    the A53 in a round: its weight of 0.1 and bound of 20% (Decision
    2026-11-18), "the three cores" of d16 and f64, the N2's routine sets
    in n23 read as both its cores, futility's "every core", the A53's
    sweeps and routine sessions in a round's freeze conditions (Decision
    2026-11-18, the freeze conditions), and stage 6's rounds "on both
    machines" read as three cores.
- **Correctness first:** a change that breaks a test, the suite's skip
  list or (once it exists) the differential agreement is not timed.

**Decided on 2026-11-04** (`PLAN.md`, Decisions): `jsonschema`'s
defaults are the yardstick, its compile-time validators a column; the
validator on smalti-json's opt-in build counts, the default build is
reported beside it; the micro cases are one cell per core and phase; the
harness is built natively on the N2 (since 2026-12-17 also on
Zen 3, in the form that is the N2's own build byte for byte). **Decided on 2026-11-07:** the
sets regrown with drafts 7 and 2019-09 (stage 4c) stay as they are,
their cells unweighted by draft. **Decided on 2026-11-11:** a flagged
cell is a loss only by json-schema-check's own time in two scored
layouts of its core ("Placement", above). **Decided on 2026-11-18:**
the cores weighted in the score, 1, 0.25 and 0.1, and a loss blocking
a merge only beyond 5%, 10% and 20% ("Weighted cores", above).
**Decided on 2026-11-19:** the A53 dropped from rounds, its weight 0
and no bound from round 29 on, kept in goal tables as an unscored
column ("Weighted cores", above). **Still
open** (`PLAN.md`,
open question 7): SchemaStore's YAML and TOML instances.

## Effort levels

The "Effort" column of `PLAN.md`'s Sequence table is an instruction, not
a suggestion, as in smalti-json. **High** is the floor for all plan work.
- **Session below an item's level:** a session running at a lower
  reasoning effort than an item names does not work that item itself. It
  delegates the item to a fresh subagent started at that level; where the
  tool cannot set a subagent's effort, it asks the maintainer to raise its
  own instead.
- **Item needs the session's own context:** if the item cannot be handed
  off, for example because it depends on context only this conversation
  holds, the session stops and asks the maintainer to raise its effort
  first.
- **Session at or above an item's level:** works it directly.
- **Subagents:** they inherit these rules; tell them so in the brief.

How a given tool does this (which subagents take an effort setting, how a
session's own effort is raised) lives in that tool's local configuration,
not in the repository.

## Where the reasoning lives

- `README.md`, `docs/GENERATED-CODE.md`, `SECURITY.md`,
  `THIRD-PARTY-NOTICES.md`, `CHANGELOG.md`: for users. `docs/README.md` is
  the index of them and of the record.
- `AGENTS.md`: the rules: goals, dependencies, scope, smalti-json
  changes, how a change is judged, how the record is written.
- `PLAN.md`: the current state: the goal, where things stand, the stages
  and their sequence, the decisions in force and the open questions.
- `FINDINGS.md`: what the validator found out about smalti-json: each gap
  ranked, with what was done instead and what API would help.
- `METRICS.md`: one round per change, with its numbers, negative results
  included (round 1: the harness and the first comparison, stage 3).
- `CONFORMANCE.md`: the comparison with `jsonschema`: what was run, the
  differences and the text that decides each, what it does not show.
- `fuzz/README.md`: the fuzz targets, what each checks, and how to run them.
- `bench/README.md`: the benchmark harness: the yardstick and its crate
  tree, the data and its licences, the sets, the protocol.
- `ARCHITECTURE.md`: to be created by the architecture study (`PLAN.md`,
  stage 4): the prior art, the designs prototyped, their measurements,
  and the design chosen.
- `CODEGEN.md`: stage 10's plan, code generation as a separate product:
  its design, goals, measurement, steps and estimates.
- `LESSONS.md`: what stages 3 to 6 showed about making the validator fast
  and measuring it, each lesson short, with a pointer to its evidence.
- `CODEGEN-LESSONS.md`: stage 10's own lessons, added to at the end of
  every stage 10 step.
- `CODEGEN-RESEARCH.md`: the literature review behind stage 10's design
  (compiled validators, generated Rust at scale, testing), with sources.
- `CODEGEN-PROOF.md`: the proof trial of stage 10's generator: what was
  proved on a subset, what Verus refuses, the tree for step 10.5b, and
  what a full proof would need. Its sources are in `proof-trial/`, not a
  merge check.
- `git log`: the *why* of each change; commit messages carry the
  reasoning, including what did not work.

**How the record is written.** The record (`PLAN.md`, `METRICS.md`,
`FINDINGS.md` and whatever joins them) is written as an engineering
record, because it is meant to be publishable. The rule is smalti-json's:
- A decision is stated as "Decision (date): the rule, with its exact
  scope, because the reason".
- No verbatim quotes of the maintainer: a decision is restated, with
  every reason it carried.
- No sections or sentences addressed to the maintainer.
- No personal details.
- No agent process chatter beyond the method: where, how and on which
  build something was measured, and how a review was run, stay.
- Other private projects are not named; an application built on
  smalti-json is described by what it does.
