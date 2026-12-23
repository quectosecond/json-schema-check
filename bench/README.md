# The benchmark harness

json-schema-check against the Rust
[`jsonschema`](https://github.com/Stranger6667/jsonschema) crate, on
drafts 2020-12, 2019-09 and 7 (`PLAN.md`, stages 3 and 4c; `AGENTS.md`,
goal 1 and "How a change is judged"). A package of its own: the empty `[workspace]` in
`Cargo.toml` keeps it out of the validator's dependency graph, so
`jsonschema` and its tree are never a dependency of the validator, its
tests or its tools.

## Running it

```bash
tools/fetch_bench_deps.sh     # the crates, into vendor/bench/ (a local registry)
tools/fetch_bench_data.sh     # the data, into data/bench/
cd bench
python3 -I select_sets.py ../data/bench    # rewrites sets/*.txt (committed; deterministic)
./routine_sets.sh             # then sets/routine/*.txt, the routine subsample ("Sessions")
./build.sh zen3 default       # out/zen3/jscb-a and its copy jscb-b; also target/release/tables
./build.sh zen3 optin         # out/zen3/jsco-a, jsco-b: smalti-json's opt-in build, the one that counts
./build.sh zen3 macros        # out/zen3/jscm-a, jscm-b: with jsonschema's compile-time validators
./build.sh zen3 codegen       # out/zen3/jscg-a, jscg-b: the opt-in build with the generated validators
./build.sh zen3 user          # out/zen3/jscu-a, jscu-b: the same modules as a user builds them
out/zen3/jscm-a check ../data/bench sets/tuning.txt sets/heldout.txt
out/zen3/jscg-a check ../data/bench sets/tuning.txt sets/heldout.txt   # and jscu-a: exit 1 on a difference
./goal.sh zen3 d16 goal       # a session of the generated code's goal table ("The generated validators")
target/release/tables goal out/zen3/goal
for run in 1 2 3 4 5; do
  for p in "jsc jsco-a" "js jsco-a" "jsc jscb-a" "js jscb-a" "jsm jscm-a"; do
    ./run.sh zen3 main $run $p; done; done
target/release/tables table out/zen3/main
target/release/tables cells out/zen3/main jsco-a > out/zen3/main/cells.txt
for run in 1 2 3 4 5; do for b in jsco-a jsco-b; do for side in jsc js; do   # the copy first
  ./run.sh zen3 aa $run $side $b; done; done; done                          # in every other run
target/release/tables aa out/zen3/aa jsco-a jsco-b      # writes out/zen3/aa/aa-cells.jsco-a.txt
target/release/tables score <before-cells> <after-cells> noise/zen3-d16.txt   # the committed noise
target/release/tables guard <before-cells> <after-cells> noise/zen3-d16.txt   # ("The noise and the baseline")
target/release/tables judge --pads jsco-mp jsco-ap jsco-m jsco-a \
  out/zen3-d16/ab noise/zen3-d16.txt out/a73-d16/ab noise/a73-d16.txt ...  # an A/B's sessions together
```

The harness builds json-schema-check on checkouts of
[smalti-json](https://github.com/quectosecond/smalti-json) and
[es-regex](https://github.com/quectosecond/es-regex) beside this repository
(`../smalti-json`, `../es-regex`), not on their published versions
(`Cargo.toml`, `[patch]`), so that a measurement names their commits. The
fetch scripts download with `curl`; everything after them is offline
(`.cargo/config.toml`). `build.sh` refuses to build unless the
es-regex beside the repository is the commit `es-regex.pin` names
(Decision 2026-11-16, `PLAN.md`), and adds the machine flags of
smalti-json's counted build to every binary (its `bench/machine.sh`, which
finds the machine file by the CPU; Decision 2026-11-04, `PLAN.md`): none
on Zen 3 and none on the N2, so no binary has `-C target-cpu=native`.
They apply to both sides alike: they are one binary. On the N2 the
same commands run with machine `n2`, a session per core, and
`BENCH_CPU=2` (a Cortex-A73) or `BENCH_CPU=1` (a Cortex-A53; core 0
takes most interrupts), as smalti-json's `bench/machines/odroid-n2.sh`
pins them. A round times the A73 alone on the N2; the A53 is timed for
goal tables, an unscored column (Decision 2026-11-19, `PLAN.md`). A shared machine's timing lock, if it has one, is taken
around each `run.sh` process, so that another project's timings
interleave with these rather than overlap them. `tables`
(`src/bin/tables.rs`) reads the sessions, with the score as decided on
2026-11-04; `table.py` is round 1's, kept for its record.

**The N2's binaries built on another machine** (`METRICS.md`, "Building
the N2's binaries on Zen 3"). The N2 builds its own (Decision 2026-11-04,
`PLAN.md`); this is the form in which a build elsewhere is the N2's own,
byte for byte, checked for the counted build in d16, f64 and n23:
`N2BUILD=cross ./build.sh n2 optin` on Zen 3 (in the container) writes
the bytes `N2BUILD=native ./build.sh n2 optin` writes on the N2, wherever
either tree lies. Both build with `--target aarch64-unknown-linux-gnu`
through `cross/rustc-wrapper`, which replaces cargo's `-C metadata` (cargo
hashes the building machine's `rustc -vV` into every crate that uses a
build script or a proc-macro, and so into the symbols' names and the
order of the functions) and maps the trees', the registry's and the
toolchain's rust-src paths to fixed names. `cross` links with
`cross/n2-gcc`: the ld command the N2's `cc` runs, with an aarch64 GNU ld
on a copy of the N2's crt files and libraries and with its ld's default
linker script, which `cross/setup.sh <ssh host>` writes into `out/xc/`
(another directory with `N2SYSROOT`). It needs each toolchain's aarch64
standard library (rustup's `rust-std` for `aarch64-unknown-linux-gnu`,
1.98.1's and nightly-2026-09-20's: the files the N2's toolchains hold)
and binutils for aarch64-linux-gnu. A binary in this form is not the one
a plain `./build.sh n2 optin` makes on the N2: its functions' names
differ, and with them their order and a little of the code (in the check,
a plain cross build had one function fewer than the N2's, 104 bytes), as
between any two builds placed differently.
The wrapper's names are a hash of rustc's arguments, the list of the
features a crate declares among them, which compiles nothing: the
harness's `codegen` is left out of it, so that declaring it (step 10.6)
did not move the binaries built without it. A feature declared later
needs the same (`METRICS.md`, round 76).

## The yardstick: `jsonschema` 0.60.2

The latest release on 2026-11-04 (crates.io; tag `rust-v0.60.2`, commit
`0b657fa991c9333908e8c51e8a582d602aac5391`), `.crate` sha256
`a42a11b47492e6a2cc76e9c7bcc8077776cb31dac444e0795d7f61bcc6441c08`.

**Features: none** (`default-features = false`). Its default features
are `resolve-http` (reqwest and rustls: network code), `tls-aws-lc-rs`
(aws-lc-rs, a native C library), `resolve-file` (reads `file://`
references from disk) and `idna` (used only to assert the `idn-hostname`
and `idn-email` formats). None is needed to validate an in-memory draft
2020-12 schema without asserting `format`, so none is built. Not built
either: `arbitrary-precision` (slower numbers), `resolve-async`, and the
Python, Ruby and JSONB bindings. `macros` is built in a binary of its
own, for a column (below).

**The yardstick is `js`, its defaults** (Decision 2026-11-04, `PLAN.md`).
Two runtime configurations are in the harness:
- `js`, its defaults: `jsonschema::options()` with only what the
  comparison fixes set: `with_draft` (the case's draft, "The sets";
  `Draft202012` until 2026-11-06), `should_validate_formats(false)`,
  `offline()` (refuse any reference not loaded), the documents the schema
  refers to loaded through `with_registry` (a registry with the same
  draft), and, for draft 7 cases, `without_content_media_type_support`
  and `without_content_encoding_support` for every media type and
  encoding it checks (draft 7 lets a validator assert `contentMediaType`
  and `contentEncoding`, which json-schema-check never does). Patterns
  use its default engine, `fancy-regex`.
- `jsfast`, its fastest: the same, with
  `with_pattern_options(PatternOptions::regex())`, the engine its
  documentation calls faster (and linear-time; it refuses lookaround and
  backreferences, which json-schema-check refuses too). Its verdict path
  is `Validator::is_valid`, which collects no errors and no annotations;
  its error path is `iter_errors`. No other option bears on speed: the
  schema is checked against its metaschema on every build and the switch
  for that is not public (`without_schema_validation` is `pub(crate)`).
  On a case without `pattern` or `patternProperties` the two
  configurations run the same code, so their difference there is a
  second A/A measurement of the `jsonschema` rows.

Round 1 measured both: they tie on this set, because `fancy-regex` hands
every pattern that needs no backtracking to the `regex` engine, and the
patterns that need backtracking are ones json-schema-check refuses, so
none qualifies. `check` still compares `jsfast`'s verdicts; routine
sessions leave it out.

## The compile-time validators: `jsm`, a column

jsonschema 0.60's `macros` feature generates a validator for a schema
known at build time (an attribute macro, `#[jsonschema::validator(...)]`),
which its documentation calls significantly faster than its runtime
validators. Measured since 2026-11-04 as a column beside the yardstick,
not as the yardstick (`PLAN.md`, Decisions). Held from 2026-11-07
(`PLAN.md`, Decisions, 2026-11-07), not built for the regrown sets and
not timed since; the hold was lifted with stage 10's on 2026-12-17
(`PLAN.md`, Decisions), and stage 10's probe (`CODEGEN.md`, step 10.1)
builds it again, after finding which schemas of the regrown sets the
macro refuses: none of the 535 (`METRICS.md`, round 67), so `gen` needs no list of
exclusions.

- **How:** `jsc-bench gen` (`src/jsm.rs`) writes every distinct schema
  of the sets, byte for byte as the other sides load it, with the
  documents it refers to, into `out/jsm/`, and `out/jsm/cases.rs`: one
  `#[jsonschema::validator(path = ..., draft = ...,
  validate_formats = false, base_uri = ..., resources = { ... })]` per
  schema, the case's draft and the options `js` uses. The harness built
  with `--features macros` (`build.sh <machine> macros`, binary
  `jscm-a`) includes it.
- **Rows:** `parse` (serde_json, as `js`), `validate` and `total` in both
  modes, through the generated `is_valid` and `iter_errors` (consumed),
  as `js` uses its runtime validator's. No `compile` row: compilation
  happened when the harness was built.
- **Verdicts:** `check` compares `jsm`'s with `jsc`'s; a case it cannot
  build or disagrees on loses its `jsm` rows only, never the other
  sides'.
- **Draft 7's `contentMediaType`** is not asserted, as on every side. The macro
  asserts it unless given a check of its own, so since step 10.6 `build.sh`
  gives it one that accepts everything, by the Decision of
  2026-11-06 (`PLAN.md`) (until then three cases had no `jsm`
  rows, and five more parsed strings no other side parses). It refuses a set
  with `contentEncoding`, which would need the same and which no schema has.
- **A binary of its own,** because the feature changes `jsonschema`
  itself: its runtime validators then check each schema against its
  metaschema with compile-time generated validators (its
  `src/meta_codegen.rs`, used by `meta::validator_for_draft`), which
  would move the `js` compile rows, and runtime helpers are made public
  for the generated code. The `jsc` and `js` binaries build it exactly as
  approved before.

**Its crates:** 8 more, locked in `Cargo.lock` with the rest, fetched by
`tools/fetch_bench_deps.sh` and checked against the lockfile and the
crates.io index (2026-11-04), built only with `--features macros`.
Counted as below (`audit_crates.py`):

| crate | version | licence | build script | proc-macro | `unsafe` lines | `unsafe_code` lint |
|---|---|---|---|---|---:|---|
| indexmap | 2.14.2 | Apache-2.0 OR MIT | -- | -- | 12 | deny (Cargo.toml) |
| jsonschema-macros | 0.60.2 | MIT | -- | yes | 0 | warn (Cargo.toml) |
| jsonschema-macros-core | 0.60.2 | MIT | -- | -- | 0 | warn (Cargo.toml) |
| proc-macro-crate | 3.5.0 | MIT OR Apache-2.0 | -- | -- | 0 | -- |
| toml_datetime | 1.1.2+spec-1.1.0 | MIT OR Apache-2.0 | -- | -- | 0 | forbid |
| toml_edit | 0.25.18+spec-1.1.0 | MIT OR Apache-2.0 | -- | -- | 0 | -- |
| toml_parser | 1.1.5+spec-1.1.0 | MIT OR Apache-2.0 | -- | -- | 130 (0 as built) | forbid unless its `unsafe` feature, which is off |
| winnow | 1.0.4 | MIT | -- | -- | 44 | -- |

It also turns on, in crates already in the tree, `syn` 2's `full`
feature (jsonschema-macros-core asks for it) and `jsonschema-value`'s
`macros` feature (a flag with no dependency).

**What runs at build time:**
- **No build script** among them; none downloads anything, links a
  native library or has a `links` key, and none has network code: no
  HTTP client is among their dependencies, `std::net` occurs in none,
  and `referencing`'s only retrieval feature (`retrieve-async`) is off.
- **One proc-macro, `jsonschema-macros`** (on `jsonschema-macros-core`,
  `proc-macro2`, `quote` and `syn` 2). When the harness is compiled it
  reads the schema files its attributes name, from under `bench/`,
  resolves their references among them, and emits Rust code. It finds
  the name the harness gives `jsonschema` through `proc-macro-crate`,
  which reads `bench/Cargo.toml` and runs `cargo locate-project
  --workspace --message-format=plain` (cargo's own binary, `$CARGO`,
  which reads manifests and touches no network).

## The generated validators: `jscg`, and the crate a user builds

json-schema-check's own generated code (stage 10, `CODEGEN.md`) as a side,
since step 10.6 (`METRICS.md`, round 76). `CODEGEN.md`, "How it is measured",
says what is timed and why; this says how the harness does it.

- **The modules:** `cg-sets harness` (`src/bin/cg-sets.rs`) writes one module
  for every distinct schema of the sets, under the default design, into
  `out/jscg/`: `m<k>.rs`, `cases.rs` (which module a case has) and
  `modules.tsv` (each module's cases, the generator's time and its summary).
  They are build output, never committed; a build's record names their number
  and md5.
- **`jscg-a`** (`build.sh <machine> codegen`): the counted build with
  `--features codegen`. Its side `jscg` (`src/jscg.rs`, `src/generated.rs`)
  has the loops of `jsc`, and `jsc` in the same binary is the control. The
  other builds compile none of it, and are byte for byte what they were.
- **`jscu-a`** (`build.sh <machine> user`): the crate `user/`, a package of
  its own that depends on json-schema-check, with no `[profile]` (Cargo's
  default release profile) on smalti-json's default build. The same modules
  and the interpreter beside them, the scored rows alone. Its one other
  dependency is serde_json, which reads the set lists, at the harness's
  version. It holds no `jsonschema`, so it has rows for the one case
  (`ss/vector/valid`) that `jsonschema` cannot compile; `tables` reads a ratio
  over the cases both sides have.
- **`check`**, in both binaries, compares each case's module with the runtime
  on every instance: `is_valid`, and the whole of what `validate` and
  `validate_with` under the four `Options` return (every error's four texts,
  the annotations). A difference exits 1. A timing run makes the same
  comparison first and gives a case that differs no row.
- **Rows:** `parse`, `validate` and `total` as `jsc`; `compile`, the first
  `Validator::new()` of the process; and `runtime`, the first report that asks
  the runtime, whose schema is compiled then. Both fill statics, so a process
  has one cold sample of each, where the other sides' `compile` is a median of
  many: compare their size, not their third digit. The first case of a process
  also pays for what the process builds once.
- **A session** (`goal.sh <machine> <d16|f64> <session> [runs]`): d16 times
  every row of `jscg`, the control, `jsc`, `js` and `jsm`, and the scored rows
  of the user's build where its binary is there; f64 the scored rows of four
  sides. Three runs, the order reversed on even runs. `LOCK=<file>` is held by
  each process in turn. It checks every binary against its build's record
  before the first process and after the last.
- **The table:** `tables goal <session>` prints `CODEGEN.md`'s "A goal table"
  and what follows it there, but for the build cost and code size.
- **`SETS=smoke`** (`sets/smoke/`, 13 cases) tries the chain, with
  `GEN_SETS="sets/smoke/tuning.txt sets/smoke/heldout.txt"` at the build for
  small binaries. Its numbers are never reported.
- **Memory:** with every schema, `codegen` and `macros` need about 9 and
  21 GB to build, the second half an hour; neither builds on the N2 itself,
  whose binaries are built on Zen 3 ("The N2's binaries built on another
  machine").

## The crate tree

`bench/Cargo.lock` pins every crate by version and sha256;
`tools/fetch_bench_deps.sh` fetches exactly those `.crate` files and checks
each against the lockfile and the crates.io index. **65 crates are built
on Linux** (x86-64 and aarch64 alike): `jsonschema` and 64 crates under
it. The validator's own two dependencies, smalti-json and es-regex, are
path dependencies on the checkouts beside this one and come from no
registry (until round 16 the validator's regex-lite 0.1.9 was a 66th;
its `.crate` may still lie in the local registry, unused). The `jscm`
binary builds 8 more (`--features macros`; "The compile-time
validators" above). serde_json is
also a direct dependency of the harness, at the version `jsonschema`
uses. 14 more crates are in the lockfile but compiled by no Linux build,
and are not fetched: `bumpalo`, `js-sys`, `rustversion`, `wasm-bindgen`
and its three macro crates, `wasip2` and `wit-bindgen` (wasm32 and WASI),
`r-efi` (UEFI), `redox_syscall` and `bitflags` (Redox), `windows-link`
(Windows), and `zerocopy-derive`, which zerocopy names under `cfg(any())`,
never true, to keep the two versions in step.

**What runs at build time.**
- **No crate downloads anything, links a native library, or has a
  `links` key.** `libc` is bindings to the C library the standard library
  already links; `getrandom` calls the kernel through it.
- **15 build scripts**, read in full or scanned for processes, file
  writes and network use (2026-11-04). They run `rustc --version` or
  probe the compiler (`ahash` through `version_check`, `libc`,
  `proc-macro2`, `quote`, `ref-cast`, `serde`, `serde_core`, `zerocopy`,
  `zmij`; `num-traits` through `autocfg`, which compiles probe programs
  into `OUT_DIR`; `getrandom` only on Windows targets), read target cfgs
  and environment variables to emit cfgs (`serde_json`,
  `parking_lot_core`, `libc`), or write generated Rust into `OUT_DIR`
  (`serde`, `serde_core`, `ref-cast`: a one-line module;
  `unicode-general-category`: a lookup table built from data inside the
  crate). `jsonschema-value`'s does nothing without its `pyo3` feature.
  `libc`'s runs `freebsd-version` on FreeBSD targets only.
- **3 proc-macros**: `serde_derive` and `ref-cast-impl` (on `syn` 3) and
  `strum_macros` (on `syn` 2, with `heck`), with `proc-macro2`, `quote`
  and `unicode-ident`.
- `version_check` 0.9.5 decides nightly features by the compiler's
  release channel and does not read `RUSTC_BOOTSTRAP`, so building with
  it (smalti-json's opt-in build needs it) leaves `ahash`'s nightly-only
  path off.

**`unsafe`.** `jsonschema`, `jsonschema-regex`, `referencing` and, as
built here, `jsonschema-value` have none (their lint is `unsafe_code =
"warn"`; `jsonschema-value`'s 146 lines are all in its Python and Ruby
bindings, which are off). Most of the rest have some: hashbrown,
memchr, aho-corasick, regex-automata, libc, parking_lot, smallvec, once_cell,
vsimd and uuid-simd (SIMD), zerocopy, bytecount, serde_json, itoa, zmij.
This is the measurement's tree, never the validator's.

| crate | version | licence | build script | proc-macro | `unsafe` lines | `unsafe_code` lint |
|---|---|---|---|---|---:|---|
| ahash | 0.8.12 | MIT OR Apache-2.0 | build.rs | -- | 7 | -- |
| aho-corasick | 1.1.5 | Unlicense OR MIT | -- | -- | 227 | -- |
| allocator-api2 | 0.2.21 | MIT OR Apache-2.0 | -- | -- | 214 | -- |
| autocfg | 1.5.1 | Apache-2.0 OR MIT | -- | -- | 0 | -- |
| bit-set | 0.8.0 | Apache-2.0 OR MIT | -- | -- | 2 | -- |
| bit-vec | 0.8.0 | Apache-2.0 OR MIT | -- | -- | 4 | -- |
| borrow-or-share | 0.2.4 | MIT-0 | -- | -- | 0 | forbid |
| bytecount | 0.6.9 | Apache-2.0/MIT | -- | -- | 43 | -- |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 | -- | -- | 0 | -- |
| data-encoding | 2.11.1 | MIT | -- | -- | 6 | -- |
| email_address | 0.2.9 | MIT | -- | -- | 0 | -- |
| equivalent | 1.0.3 | Apache-2.0 OR MIT | -- | -- | 0 | -- |
| fancy-regex | 0.19.2 | MIT | -- | -- | 0 | -- |
| fluent-uri | 0.4.1 | MIT | -- | -- | 0 | forbid |
| foldhash | 0.2.0 | Zlib | -- | -- | 10 | -- |
| fraction | 0.17.0 | MIT OR Apache-2.0 | -- | -- | 5 | -- |
| getrandom | 0.3.4 | MIT OR Apache-2.0 | build.rs | -- | 92 | -- |
| hashbrown | 0.17.1 | MIT OR Apache-2.0 | -- | -- | 450 | -- |
| heck | 0.5.0 | MIT OR Apache-2.0 | -- | -- | 0 | forbid |
| itoa | 1.0.18 | MIT OR Apache-2.0 | -- | -- | 13 | -- |
| jsonschema | 0.60.2 | MIT | -- | -- | 0 | warn (Cargo.toml) |
| jsonschema-regex | 0.60.2 | MIT | -- | -- | 0 | warn (Cargo.toml) |
| jsonschema-value | 0.60.2 | MIT | build.rs | -- | 146 (0 as built) | warn (Cargo.toml) |
| libc | 0.2.191 | MIT OR Apache-2.0 | build.rs | -- | 800 | -- |
| lock_api | 0.4.14 | MIT OR Apache-2.0 | -- | -- | 297 | -- |
| memchr | 2.8.3 | Unlicense OR MIT | -- | -- | 333 | -- |
| micromap | 0.3.0 | MIT | -- | -- | 59 | -- |
| num | 0.4.3 | MIT OR Apache-2.0 | -- | -- | 0 | -- |
| num-bigint | 0.4.8 | MIT OR Apache-2.0 | -- | -- | 8 | -- |
| num-cmp | 0.1.0 | MIT/Apache-2.0 | -- | -- | 0 | -- |
| num-complex | 0.4.6 | MIT OR Apache-2.0 | -- | -- | 2 | -- |
| num-integer | 0.1.47 | MIT OR Apache-2.0 | -- | -- | 0 | -- |
| num-iter | 0.1.46 | MIT OR Apache-2.0 | -- | -- | 0 | -- |
| num-rational | 0.4.2 | MIT OR Apache-2.0 | -- | -- | 0 | -- |
| num-traits | 0.2.19 | MIT OR Apache-2.0 | build.rs | -- | 1 | -- |
| once_cell | 1.21.4 | MIT OR Apache-2.0 | -- | -- | 47 | -- |
| outref | 0.5.2 | MIT | -- | -- | 18 | -- |
| parking_lot | 0.12.5 | MIT OR Apache-2.0 | -- | -- | 86 | -- |
| parking_lot_core | 0.9.12 | MIT OR Apache-2.0 | build.rs | -- | 139 | -- |
| percent-encoding | 2.3.2 | MIT OR Apache-2.0 | -- | -- | 4 | -- |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 | build.rs | -- | 6 | -- |
| quote | 1.0.47 | MIT OR Apache-2.0 | build.rs | -- | 0 | -- |
| ref-cast | 1.0.27 | MIT OR Apache-2.0 | build.rs | -- | 4 | -- |
| ref-cast-impl | 1.0.27 | MIT OR Apache-2.0 | -- | yes | 6 | -- |
| referencing | 0.60.2 | MIT | -- | -- | 0 | warn (Cargo.toml) |
| regex | 1.13.1 | MIT OR Apache-2.0 | -- | -- | 1 | -- |
| regex-automata | 0.4.18 | MIT OR Apache-2.0 | -- | -- | 55 | -- |
| regex-syntax | 0.8.11 | MIT OR Apache-2.0 | -- | -- | 0 | forbid |
| scopeguard | 1.2.0 | MIT OR Apache-2.0 | -- | -- | 3 | -- |
| serde | 1.0.229 | MIT OR Apache-2.0 | build.rs | -- | 2 | -- |
| serde_core | 1.0.229 | MIT OR Apache-2.0 | build.rs | -- | 2 | -- |
| serde_derive | 1.0.229 | MIT OR Apache-2.0 | -- | yes | 0 | -- |
| serde_json | 1.0.154 | MIT OR Apache-2.0 | build.rs | -- | 13 | -- |
| smallvec | 1.16.4 | MIT OR Apache-2.0 | -- | -- | 80 | -- |
| strum | 0.28.0 | MIT | -- | -- | 0 | -- |
| strum_macros | 0.28.0 | MIT | -- | yes | 0 | -- |
| syn | 2.0.119 | MIT OR Apache-2.0 | -- | -- | 71 | -- |
| syn | 3.0.9 | MIT OR Apache-2.0 | -- | -- | 81 | -- |
| unicode-general-category | 1.1.0 | Apache-2.0 | build.rs | -- | 0 | -- |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | -- | -- | 2 | -- |
| uuid-simd | 0.8.0 | MIT | -- | -- | 43 | -- |
| version_check | 0.9.5 | MIT/Apache-2.0 | -- | -- | 0 | -- |
| vsimd | 0.8.0 | MIT | -- | -- | 488 | -- |
| zerocopy | 0.8.63 | BSD-2-Clause OR Apache-2.0 OR MIT | build.rs | -- | 490 | -- |
| zmij | 1.0.23 | MIT | build.rs | -- | 70 | -- |

Counted with `bench/audit_crates.py` over the unpacked sources: lines
with the word `unsafe` outside comments, in `src/` and the build script;
tests, benches and examples not counted. A count includes declarations
and lints that name the word, so it is a size, not an audit.

## The data

Fetched by `tools/fetch_bench_data.sh`, each tarball pinned by sha256;
never committed (`data/` is ignored). Licences checked 2026-11-04.

| source | commit | licence | used |
|---|---|---|---|
| `jsonschema`'s `crates/benchmark/data/` | `0b657fa991c9333908e8c51e8a582d602aac5391` (tag `rust-v0.60.2`) | MIT (the repository); `openapi31.json`: the OpenAPI Initiative's OAS 3.1 schema, Apache-2.0; `petstore31.json`: swagger-api/swagger-petstore, Apache-2.0 | `keywords.json`, `errors.json`, `openapi31.json`, `petstore31.json` |
| `jsonschema`'s `benches/unevaluated_{properties,items}.rs` | the same | MIT | rebuilt in `src/cases.rs` (schema and instance built in code there) |
| SchemaStore | `5decc3eb24dc77847a428816a9dcefb44bc9cc73` (master, 2026-11-04) | Apache-2.0, with its NOTICE; no pool file carries terms of its own | `src/schemas/json/`, `src/test/`, `src/negative_test/` |

## The sets

`bench/select_sets.py` writes `sets/tuning.txt`, `sets/heldout.txt` and
`sets/pool.txt` from the fetched data, deterministically; the lists are
committed, the files they name are not. Its docstring states the rules;
`pool.txt` lists every SchemaStore schema that declares draft 2020-12,
2019-09 or 7 with its set or the rule that left it out.

**Drafts 2020-12, 2019-09 and 7.** The sets held 2020-12 cases alone
until the validator read the other two drafts (`PLAN.md`, stage 4c);
they were regrown on 2026-11-06 by the procedure of 2026-11-04, the
held-out set's selection rule unchanged and the extension recorded
below. Each case runs under one draft on both sides, set explicitly: its
schema's `$schema`, or the draft a `draft` line names, or 2020-12 for a
schema without either. How each source was filtered:
- **jsonschema's whole-schema cases:** 5 of 8. OpenAPI 3.1 with the
  Petstore document (2020-12), and since 2026-11-06 the four that declare
  draft 7: GeoJSON's `FeatureCollection` schema with `canada.json`, the
  CITM catalogue's with `citm_catalog.json`, `fast_schema.json` with its
  valid and its invalid instance (two cases), and `recursive_schema.json`
  with `recursive_instance.json` (ids `whole/...`). The other three
  declare drafts 4 and 6 and are left out.
- **jsonschema's keyword cases** (`keywords.json`, 56 schemas, no
  `$schema`; its own benches run them as draft 7): 42 schemas, their
  valid and their invalid instances separate cases, 83 in all
  (`boolean_false` has invalid instances only). Those whose keywords mean
  the same in 2020-12 run as 2020-12 on both sides (Decision below); the
  3 that use `items` as an array or `additionalItems`
  (`additional_items_boolean`, `additional_items_object`, `ref`) run as
  draft 7, since 2026-11-06. Left out: 14 `format` cases, which measure
  format assertion, which neither side does here.
- **jsonschema's error cases** (`errors.json`, 4, no `$schema`, which its
  error benches run as its default draft, 2020-12): all kept.
- **jsonschema's 2020-12 benches built in code:** `unevaluated_properties`
  and `unevaluated_items`, kept.
- **SchemaStore:** of 1,015 schemas, 82 declare 2020-12, 5 2019-09 and
  906 draft 7 (3 draft 4, 19 none). The pool is those with at least one
  JSON test instance, no `pattern` feature this validator refuses
  (lookaround, backreferences, `\p{...}`), and no reference outside the
  fetched tree: a reference to another SchemaStore schema is loaded from
  the tree on both sides (`<name>` as `<name>.json`, as SchemaStore
  serves it), and one to a draft's metaschema stays inside. **482 schemas
  qualify:** 9 of 2020-12, 5 of 2019-09 and 468 of draft 7. Left out: 482
  without a JSON instance (69 of 2020-12, 413 of draft 7: YAML or TOML
  ones, or none), 28 for a pattern (4 and 24), and `circleciconfig`
  (draft 7) for a reference outside the tree. A schema's valid
  (`src/test/`) and invalid (`src/negative_test/`) instances are separate
  cases.

**Decision (2026-11-04, by the goals): a benchmark schema without
`$schema` qualifies when every keyword it uses means the same in draft
2020-12 as in the draft its source runs it under, and it is then run as
2020-12 on both sides,** because the comparison's purpose is 2020-12
semantics on both sides, which such a schema has, and leaving out
`jsonschema`'s draft-neutral keyword cases would drop most of the cases it
tunes itself on. Since 2026-11-06 a schema whose `$schema` names draft
7 or 2019-09 runs under that draft, and the three keyword cases whose
keywords have draft 7's meaning run as draft 7 (`PLAN.md`, Decisions).

**The split** (Decision 2026-11-04, `PLAN.md`): the SchemaStore pool was
split once, when it held 2020-12 schemas alone, by the seed
`json-schema-check benchmark sets, 2026-11-04`: each schema's key is the
sha256 of the seed, a newline and its name; the schemas sorted by key go
alternately to tuning and held-out. Tuning: 5 schemas (7 cases);
held-out: 4 schemas (5 cases). **Extended on 2026-11-06** (Decision,
`PLAN.md`): that split is kept, and the 473 schemas that joined (5 of
2019-09, 468 of draft 7) are split among themselves by the same rule and
seed, the first to tuning: 237 to tuning (3 and 234), 236 held out (2
and 234).

| set | cases | from |
|---|---:|---|
| tuning | 406 | `jsonschema`'s 95 (83 keyword, 4 error, OpenAPI 3.1, 2 built in code, 5 whole schemas of draft 7) and 311 of SchemaStore's 242 tuning schemas |
| held-out | 299 | SchemaStore's 240 held-out schemas |

**Agreement** (`check`, Zen 3, the counted build): 704 of the 705 cases give
every instance the same verdict on every side and every entry point,
and are timed. `ss/vector/valid` (held out, 2019-09) is left out:
`jsonschema` refuses to compile its schema (a `$ref` to
`#/definitions/vector_common::id::Inputs<alloc::string::String>`, whose
`<` and `>` are not allowed unescaped in a URI reference), which
json-schema-check compiles. Three cases disagreed until draft 7's content
keywords were set alike on both sides (`PLAN.md`, Decisions,
2026-11-06): `azure-iot-edge-deployment-template` 1.0, 2.0 and 4.0, an
empty string under `"contentMediaType": "application/json"`, which
`jsonschema` asserts in draft 7 by default. In 17 SchemaStore cases (13 of them
`abc-supply-plan` versions) both sides find valid an instance
SchemaStore lists as invalid, for a `format` (`uri`, `regex`, ...) that
neither side asserts here; they agree, so they are timed, as is
`gen/unevaluated_items`, labelled invalid by the harness and valid on
both sides, as before.

**The held-out set is never tuned on, never profiled for leads, and never
used to choose between variants.** It is measured with every table and
guards against overfitting the tuning set (`AGENTS.md`, "How a change is
judged"); it is not scored.

## The protocol

- **Sides** (`src/main.rs`): `jsc`, json-schema-check; `js` and
  `jsfast`, above; `jsm`, the compile-time validators, above. All are
  compiled by the pinned rustc 1.98.1, with one profile (`opt-level = 3`,
  `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, smalti-json's
  release profile).
- **Builds** (`build.sh`; Decisions 2026-11-04, `PLAN.md`), one binary
  each, both sides in it with one set of flags: `jsco-a` on smalti-json's
  opt-in build (`--cfg smalti_statefn --cfg smalti_unchecked --cfg
  smalti_unzeroed`, `RUSTC_BOOTSTRAP=1`), **the one that counts**;
  `jscb-a` on smalti-json's default build, reported beside it; `jscm-a`,
  the default build with `--features macros`, for `jsm`. A cell's ratio
  takes `jsc` and `js` from the same binary; `tables table` also
  compares the two binaries' `js` rows, the same `jsonschema` code
  under each build's flags, as a check on the yardstick.
- **Agreement first.** Before timing, every case is compiled on every
  side and every instance is validated by every entry point
  (json-schema-check's `is_valid` and `validate`; jsonschema's
  `is_valid`, `validate` and `iter_errors`, in both runtime
  configurations, and the compile-time validator's `is_valid` and
  `iter_errors` where it is built). A case is timed only if the verdicts
  of `jsc`, `js` and `jsfast` agree; a disagreement is a correctness
  finding, never a row (`jsm`'s cost it its own rows only). `jsc-bench check` prints the
  agreement, the error counts (which differ by design: one error per
  failed assertion here, fewer and broader ones there) and any instance
  whose verdict differs from its source's label.
- **Rows**, each in ns per instance set (all of a case's instances, one
  after the other):
  - `compile`: schema bytes to a ready validator (parse, load the
    documents it refers to, compile; json-schema-check's
    `Registry::new()`, which parses the bundled metaschemas, included,
    and reported alone as a `note`; jsonschema's metaschema check
    included). Unscored.
  - `parse`: every instance's bytes to a document (`registry::parse`;
    `serde_json::from_slice::<Value>`). Unscored.
  - `validate`, in two modes: `verdict` (`is_valid` on both) and `errors`
    (`validate`, every error, on json-schema-check; `iter_errors`
    consumed, on jsonschema). Scored.
  - `total`: parse then validate, per instance, in both modes. Scored.
- **Timing** (`src/timing.rs`): smalti-json's per-iteration timing, with
  a unit repeated to fill samples of about 1 ms (31 samples after 3
  warm-up ones); documents a row keeps are dropped outside the clock.
  Each row prints its median, p10, p90, best and mean and smalti-json's
  `dist` histogram.
- **Processes** (`run.sh`): one side per process, the sides interleaved
  run by run, 5 runs; each process waits for a quiet machine, runs under
  `env -i` through a fixed-length name, pinned to one core.
- **Pooling** (`tables`, `src/bin/tables.rs`): a row's time is the
  median of its runs' medians, printed to 0.01 ns since round 3. A
  cell's ratio `r` is json-schema-check's time over jsonschema's.
  `tables score` scores a change as `AGENTS.md` says: the micro cases
  (`kw/...`) one cell per phase, the mean of their `log(r)`; each cell's
  A/A spread, the micro cells' included, as its noise; the floor checked
  on every cell one by one, at the core's bound; each core's score times
  its weight, and with several layouts each layout's weighted score
  ("Weighted cores", `AGENTS.md`; Decisions 2026-11-18 and 2026-11-19,
  `PLAN.md`: the weights and bounds are `CORES` in `src/bin/tables.rs`,
  where the A53 has weight 0 and no bound, so that `score`, `guard` and
  `judge` ignore a session of it with an `# ignored:` line; `--with-a53`
  reads by the weights and bounds of 2026-11-18, which judged rounds 26
  to 28, and `--equal` by the rules before them). `tables parity` gives the distance to
  parity under the score before and since 2026-11-04. **The before and
  after cells come from one session**, the baseline binary and the
  changed one interleaved as the A/A pair is: between sessions every
  cell drifts together (round 1: +0.8% on average for an unchanged
  binary, which scores -1.74 against itself), more than the per-cell
  noise absorbs. `run.sh` takes any binary name in `out/<machine>/`, so
  an A/B session is the A/A loop with the changed binary in place of the
  copy.
- **A/A**: the counted binary against a byte-identical copy (`jsco-b`),
  interleaved, for `jsc` and `js`, the copy first in every other run;
  `tables aa` gives each row's and each cell's change, the micro cells'
  too, and writes each cell's spread for `tables score`.
- **An A/B of a change** (`METRICS.md`, round 4): each binary built by
  `build.sh` with the layout's flags in `RUSTFLAGS` (d16 none, f64
  `-C llvm-args=-align-all-functions=6`, l64
  `-C llvm-args=-align-loops=64`; n23 the pinned nightly, named
  `RUSTUP_TOOLCHAIN=nightly-2026-09-20` on both machines and never as
  plain `nightly`, which is whatever rustup last installed),
  then one session per layout in which the binaries before and after
  the change run interleaved, each `jsc` then `js`, the order reversed
  on even runs. `tables cells` per binary, `tables score` for the score
  and the floor, `tables guard` for the held-out guard (a loss beyond the
  core's bound or the cell's noise, whichever is wider), and `tables
  compare` for geometric means of any side on any binary over another
  (`jsc:jsco-a` over `js:jsco-a`, `jsm:jscm-a` over `js:jscb-a`). A
  cell's ratio takes both sides from one binary, so a layout that moves
  `jsonschema`'s code moves the ratio too: read a flagged cell with both
  sides' times.
  The cells on `tables score`'s `FLOOR BROKEN` line and on `tables
  guard`'s `GUARD LOSS` line are flags. A flagged cell is a loss of the
  change only if json-schema-check's own time on its row (the `jsc`
  side alone, the median over the session's runs of each run's median,
  after over before) is more than the core's bound slower (5% on Zen 3,
  10% on the A73; the A53, not judged since 2026-11-19, 20% under
  `--with-a53`) in two or more of the core's scored
  layouts (d16, f64 and, where it is measured, l64); every other
  flagged cell is placement and is recorded with its own times
  (`AGENTS.md`, "Placement" and "Weighted cores"; Decisions 2026-11-11
  and 2026-11-18, `PLAN.md`). `tables judge` reads an A/B's sessions
  together, one per core and layout, each with its noise file: each
  core's score, each layout's weighted score and the merge test, every
  flagged cell with its own time in each of its core's layouts (`LOSS`,
  `PLACEMENT`, or `NEXT` when flagged under the next compiler alone),
  and, given the pads of both builds (`--pads <before's pad> <after's
  pad>`), each loss read by them (it follows the change if the after's
  pad is slower than the before by more than the bound in every scored
  layout where the cell lost and the before's pad within it, else the
  build); its last line names the cells that block a merge. It scores
  each cell as a cells file holds it (five decimals), so that its scores
  and flags are `tables score`'s and `tables guard`'s, and reads own
  time unrounded.
- **A change to the generator** (stage 10; since round 78) is judged on
  `jscg` against `jsm`, the product's yardstick, whose binary the generator
  does not reach. So a judged session times `jscg` alone, in the builds
  before and after and their pads, and `tables judge`, `aa` and `cells` take
  `--jscg`: a cell is then `jscg`'s own time in ns. Dividing it by the same
  `jsm` time before and after changes neither the score nor a cell's change,
  so the rules read as they are written; what is given up is that nothing in
  the session takes a drift of the machine out of a cell, which is left to
  the interleaving and to the noise, the product's own (`noise/jscg/`).
  The held-out set is read by its gain and a cap (Decision 2026-12-22,
  `PLAN.md`; `AGENTS.md`, "The held-out guard for the generator"), in place
  of the guard on every cell. `HELD-OUT` lines give its weighted score in
  each layout, taken as the tuning set's is, and `HELD-OUT GAIN` says
  whether it is positive in every scored one. A held-out cell is a `LOSS`
  if its own time is past the cap, 15% or the cell's noise in that layout
  if that is larger, in two or more of its core's scored layouts;
  `HELD-OUT CAP` names those that follow the change. The pads are read at
  the core's bound, in the layouts where the cell is past the cap. A cell
  past its core's bound in two layouts and not past the cap in two is
  `UNDER-CAP`: listed with its own times and its pads' reading, blocking
  nothing. Both halves that fail are on the `BLOCKING` line, with the
  floor's cells, which are read as before. `--cell-guard` keeps the guard
  on every cell, by which rounds 78 to 82 were judged.

## Sessions

Decision 2026-11-07 (`PLAN.md`): the regrown sets made a session about
nine times as long, so outside goal tables a session times less, by two
knobs of `run.sh`, the same for every process of a session:

| knob | value | what it times | when |
|---|---|---|---|
| `ROWS` | `all` (default) | every row | goal tables; a change that moves work into the parse or compilation |
| `ROWS` | `scored` | `validate` and `total` alone (`jsc-bench ab`) | every other A/B |
| `SETS` | `full` (default) | `sets/tuning.txt` and `sets/heldout.txt` | goal tables; the sessions before a merge |
| `SETS` | `routine` | `sets/routine/tuning.txt` and `sets/routine/heldout.txt` | routine A/Bs |
| `SETS` | `smoke` | `sets/smoke/`, 13 cases | trying a session's chain, never a figure |

```bash
./routine_sets.sh                                  # rewrites sets/routine/ (committed; deterministic)
for run in 1 2 3; do for b in jsco-m jsco-a; do for side in jsc js; do
  ROWS=scored SETS=routine ./run.sh zen3 ab1 $run $side $b; done; done; done
```

**The routine subsample** (`routine_sets.sh`): of each set, every case
but SchemaStore's draft 7 ones (`jsonschema`'s 95, and the 2020-12 and
2019-09 schemas whole, 14 of the pool's 482), and of the set's draft 7
schemas the first 50 by the split's own key (sha256 of the seed, a
newline and the name): 169 of the tuning set's 406 cases and 68 of the
held-out set's 299, 237 of 705. It is fixed: the seed and the sets fix
it, and it is written again only when `select_sets.py` rewrites the
sets. A cell's noise is its A/A spread as before, every row being timed
as before; the arguments' length differs with each knob, so a session is
compared only with sessions of the same knobs, an A/B's two binaries
always under the same ones.

## The noise and the baseline

Committed since the first goal table (`METRICS.md`, round 12; Decision
2026-11-07 there), so that an A/B is judged with the same noise on any
checkout and a goal table is compared with the last one:
- **`noise/<core>-<layout>.txt`**: each cell's A/A spread, in percent,
  the file `tables score` and `tables guard` take as their noise: the
  counted build against its byte-identical copy, five interleaved runs,
  the full sets, in d16 every row (the goal table's session) and in the
  other layouts the scored rows alone. Zen 3 (`zen3-`) in d16, f64, l64,
  n23 and n23f; the A73 (`a73-`) and the A53 (`a53-`) in d16, f64 and
  n23 (the A53's for goal tables and `--with-a53` since 2026-11-19). On the N2 the cells of its six-session rule (small keyword and
  error cases' `total` rows and the micro cell's `total`; `PLAN.md`,
  Decisions 2026-11-05 and 2026-11-06) take the largest spread of six
  d16 sessions, and in f64's and n23's files of the layout's own session
  as well.
- **`noise/placement-<core>.txt`**: each cell's placement noise, its
  largest loss (%, 0 if it never lost) in the six placement A/As of
  `METRICS.md` round 13 (master against master with dead code of
  another size in another place, `tables placement`), over d16 and f64,
  each A/A timed on the routine sets and on the full sets.
  `tables score`, `tables guard` and `tables judge` read it beside `<core>-<layout>.txt`
  and take a cell's noise as the larger of its spread and its placement
  noise capped at 10% (Decision 2026-11-09, `PLAN.md`); each prints a
  `# noise:` line saying what it combined. A cell absent from it keeps
  its spread alone.
- **`noise/jscg/`**: the same files for the generated validators
  (`METRICS.md`, round 78), each cell `jscg`'s own time: the A/A spreads of
  `jscg-a` against its copy (five interleaved runs, the scored rows, the full
  sets) and the placement noise of six pads of it, written by
  `jscg_pad.sh`: dead functions, kept and never called, between the
  generated ones, in six mixes of number and size. `tables judge --jscg` is
  given these in place of the runtime's.
- **`baseline/<core>.txt`**: the latest goal table's cells, `r` of the
  counted build in d16, every scored cell of both sets: round 66's since
  2026-12-17, each goal table replacing them (`PLAN.md`, Decisions,
  2026-11-13; round 12's, round 19's and round 31's are in the history).

```bash
target/release/tables score <before-cells> <after-cells> noise/zen3-d16.txt
target/release/tables guard <before-cells> <after-cells> noise/zen3-d16.txt
target/release/tables judge <before> <after> <session> noise/zen3-d16.txt [<session> <noise>]...
target/release/tables judge --jscg <before> <after> <session> noise/jscg/zen3-d16.txt [<session> <noise>]...
target/release/tables parity baseline/zen3.txt
```

## Results

`METRICS.md`: round 1 (Zen 3, the default build, 2026-11-04), round 3
(Zen 3, the A73 and the A53: the counted build, the default build and
`jsm`, with the A/A noise of each core), round 4 (stage 4b's steps,
each an A/B in every layout, and the last against master), round 11
(the regrown sets' first measurement), round 12 (the first goal
table, the noise of every layout, and a profile of the validate rows),
round 19 (the goal table on master after stage 6's merges, against
round 12's, and a profile of the validate rows), round 31 (the goal
table on master after stage 6's rounds 20 to 30, against round 19's,
and a profile of the validate rows with smalti-json's document access
read by instruction) and round 66 (the goal table on master after stage
6's rounds 32 to 65, against round 31's, read by mode for the condition
of 2026-11-07).
