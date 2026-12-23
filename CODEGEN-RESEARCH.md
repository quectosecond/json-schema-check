# Code generation: a review of the literature (stage 10)

A review made for stage 10 (`CODEGEN.md`) on 2026-12-18: what is
known about turning a schema, or any interpreted program, into compiled
code, and about generating Rust at scale, read against `CODEGEN.md`'s
plan and its probe (`METRICS.md`, round 67). It builds on
`ARCHITECTURE.md`'s survey ("How `jsonschema` 0.60.2 works", "Prior
art", C11), which covers Blaze, corvus-json-schema, boon, ajv,
schemasafe and the streaming validators, and does not repeat it. It is a
reference for the design steps (10.3, 10.8), not a rule.

**Method.** Sources were found and summarised by helper agents; every
claim kept here was then checked against the source itself, at the
version or date given, and a claim that could not be checked was left
out. `jsonschema`'s code generator was read from the crate that
`bench/Cargo.lock` pins (`jsonschema-macros-core` 0.60.2, from the
harness's local registry), cited by file and line under its `src/`.
Sources are numbered and listed at the end ("Sources"). Each finding
carries the strength of its evidence:
- **measured**: by the source, with the source's conditions;
- **claimed**: stated by the source without a reproducible
  measurement, or read from a tool's code or documentation;
- **inferred**: this review's reading for this project, a hypothesis to
  be measured here before it is relied on.

## Summary: findings that bear on the design

1. **Verdict first is what other compiling validators do.** Corvus's
   .NET evaluator uses its generated code only for evaluations "that
   collect no results" and the interpreter for the rest [3]; Zod's
   `z.compile` runs "the uncompiled schema" on invalid input to make its
   error [7]. Both accept, as `CODEGEN.md` does, that an invalid
   instance pays both passes. *Claimed by the sources.*
2. **The probe's gain is the size other measurements of compiled JSON
   Schema show.** Corvus measures its run-time-generated IL at 0.36 of
   its interpreter's time (geometric mean, 37 corpora) [3]; the probe
   measured 0.34 to 0.48. `jsonschema`'s claimed gain of its macro over
   its runtime validator fell from "2.3-10x" (0.60.2) to "1.4-4.5x"
   (master, 2026-12) as the runtime was tuned [1, 2]: compilation
   removes the interpreter's own work and little else, which round 67
   counted at about half of the verdict's time. *Measured (Corvus,
   round 67), claimed (`jsonschema`); the reading inferred.*
3. **Generated code wins by the plan it is generated from, not by being
   code.** Corvus retired its emitted C# validators for an interpreter
   "several times faster" on the same corpora, and "emitting per-node
   C# was measured and rejected: the fused plans ... reach the same
   throughput" [4]; ajv's generated code trails Blaze's interpreter
   (`ARCHITECTURE.md`). Generating from the lowered and analysed program
   (`program.rs`), as planned, rather than from the schema's tree, is
   the choice this supports. *Measured by the sources, numbers not
   published in [4].*
4. **`jsonschema`'s generator makes fewer, larger functions than the
   probe, and is 1.3 to 2.0 times faster on validation.** It emits a
   function per `$ref` target and per `anyOf`/`oneOf` branch and writes
   every other subschema into its parent, with no size limit [1]; the
   probe emits an `#[inline(never)]` function for every subschema with a
   frame. Calls between acyclic subschemas are one candidate for part of
   the gap; only functions on a cycle need `#[inline(never)]` for the
   stack bound. *Claimed (its source); the cause inferred, a lead for
   10.8.*
5. **A function's compile cost grows faster than its size, and mature
   generators cap it.** Corvus stops writing children in place past
   "8,000 bytes of IL" because JIT time "grows faster than a method's
   size" [3]; rustc's MIR validation was measured at O(blocks x locals)
   memory (33 GiB on one generated crate) [18]; a 932 KLOC generated
   crate needed more than 16 GB [23]. No threshold for rustc is
   published. *Measured by the sources; this code's threshold to be
   measured (10.3, 10.6).*
6. **One source module compiles as one code-generation unit.** rustc
   puts all of a module's non-generic functions into its one "stable"
   unit before merging units [19], so a schema written as one module is
   optimised by one LLVM thread in a user's build, whatever
   `codegen-units` says. *Claimed (rustc's partitioner documentation);
   the effect on build time inferred.*
7. **Without LTO, a runtime helper reaches generated code inlined only
   if it is `#[inline]`, or (rustc 1.75 on, optimised, not incremental)
   a leaf with no call and at most 100 MIR statements** [20, 21]. That
   bounds what a user's default build keeps of the harness's gain (the
   probe's user build: 1.38 and 1.26 times the harness build's time).
   *Claimed (rustc's source); the share it explains inferred.*
8. **Tables trade speed for size and compile time, code the reverse.**
   Ragel's manual says so of its two output styles [27]; ajv switches
   `required` and `enum` to loops past 200 names "with a smaller
   validation function size and worse performance" [5]; lalrpop's
   maintainers proposed removing its recursive-ascent mode: "Generates
   too much code. Probably more performant" [26]. An object's pass is
   62.5% of the probe's generated lines: the place where a table-driven
   form could bound size if it must be bounded. *Claimed by the
   sources; the application inferred.*
9. **Constant data must be `static` or `const` slices, never a large
   array value in a function.** An array literal of 130,000 strings took
   10,039 s to compile in release, and about 20 s as a static slice
   [22]. *Measured.*
10. **Random differential testing against an interpreter, and pinned
    generated source, are the mature practice.** Csmith found more than
    325 compiler bugs and concludes that "fixed test suites ... are an
    inadequate mechanism for quality control" [31]; Wasmtime compares
    its compiled code with interpreters [32]; `jsonschema`'s generator
    snapshots its output and tests that it is byte-identical across runs
    and less than doubles when nesting doubles; a later release still
    fixed exponential time with shared `$ref` targets [1, 2]. *Measured
    (Csmith) and claimed.*
11. **The depth bound, not bounds checks, is the safety property at
    stake.** Bounds checks cost little on branchy, pointer-chasing code
    and much only where they block vectorisation [35, 36]. A stack
    overflow aborts a Rust process, and `jsonschema`'s generated code
    has no depth bound [1]; its unreleased changes fix generated code
    "overflowing the stack on a `$ref` cycle" in one shape of schema
    [2]. *Measured and claimed by the sources.*

**Where the evidence argues against the plan as written** (each
developed in "Implications for stage 10"):
- **One module per schema** (`CODEGEN.md`, "What is generated"): by
  finding 6, a large schema's code compiles on one thread in a user's
  build. Past a size, its functions belong in several submodules.
- **No bound on a schema's generated size.** "Code size" lists four
  levers that shrink code and none that bounds it, while the largest
  SchemaStore schemas give 37,000 to 50,000 lines and 1 to 2 MB of
  machine code. HyPer's authors note that queries of "1 MB of SQL text
  ... de facto cannot be compiled with standard compilers" [15]; a budget
  with a fallback (tables, or the runtime's interpreter for the rest) is
  the usual answer, and a size test as `jsonschema`'s is the usual guard.
- **The probe's `#[inline(never)]` on every subschema with a frame**
  goes beyond the plan, which asks it only of functions on a cycle
  ("The stack at the bound"); finding 4 says the difference may matter.
- **Generated code in the user's own crate** (both ways in "What a user
  writes") compiles at the user's profile, `opt-level = 0` in debug and
  test builds, and Cargo's per-package profile overrides cannot reach a
  module of the user's own crate [24]. The users' documentation (10.9)
  should say that a package of its own is the way to optimise it in
  debug builds.

## 1. Compiling JSON Schema: the state of the art

### `jsonschema`'s compile-time validators (0.60.2, read from source)

The `#[jsonschema::validator]` attribute (the `macros` feature, `jsm` in
the harness) takes a schema by path or inline, with the draft, base URI,
extra resources, format and pattern options, and the methods to emit,
and writes a hidden module plus `is_valid`, `validate` and `iter_errors`
on the user's struct (`lib.rs:955-959`, `codegen/emit_root.rs:664-718`).
The code calls the runtime through `jsonschema::__private` (numeric
comparison, equality, `uniqueItems`, formats, regex engines, errors)
(`emit_root.rs:670-686`), as `CODEGEN.md`'s support module would.

- **Granularity.** A subschema is a token stream in three shapes
  (verdict, first error, every error; `codegen/expr.rs:4-11`). A
  function is made for each distinct `$ref` target location
  (`validate_ref_N`, named before its body is compiled so that a cycle
  finds it; `codegen/keywords/ref_.rs:184`, `codegen/helpers.rs:300-304`)
  and for each `anyOf`/`oneOf` branch; every other subschema is written
  into its parent, with no size or use-count threshold. Functions are
  keyed by location, so identical subschemas at different places are not
  shared, except the guards of `unevaluated*`, keyed by content "instead
  of re-inlining subtrees (which grows code quadratically with nesting
  depth)" (`codegen/keywords/unevaluated.rs:38-57`).
- **Attributes.** The verdict and branch functions are `#[inline]`; the
  every-error collectors `#[cold] #[inline(never)]`
  (`emit_root.rs:183-227`); the module allows the usual lints.
- **Recursion.** A cycle that comes back to the same location on the same
  instance node is cut by a guard: a thread-local vector of (function,
  node address) searched linearly, a re-entry counting as valid
  (`ref_.rs:20-47, 259-270`). There is no depth bound or stack check in
  the generated code; a recursive schema on a deep instance recurses as
  deep as the instance. `$dynamicRef` and `$recursiveRef` use
  thread-local stacks of (anchor, function), searched linearly
  (`ref_.rs:306-337, 421-437`).
- **Objects.** `properties` is one pass over the members with a `match`
  on the key's string, every name an arm, with no threshold or hashing
  (`codegen/keywords/properties.rs:60-96`); `additionalProperties:
  false` is the wildcard arm; `required` is a `contains_key` per name, or
  flags set in the same pass "when `required` can piggyback on a pass
  that already scans every key" (`codegen/keywords/object_pass.rs:341-
  346`).
- **`oneOf`** by a discriminator (a required property with `const` or
  `enum` values), following `$ref`s for at most 8 hops
  (`codegen/refs.rs:22-25`); branches run in sequence, each guarded by
  the discriminator's value.
- **Patterns and constants.** Simple patterns become string operations;
  the rest are compiled once into a `LazyLock` static in one `#[inline]`
  function per distinct pattern (`emit_root.rs:70-96`). Number bounds
  are literals passed to the runtime's comparison; strings of `const`
  and `enum` are inline `matches!`, other values `LazyLock` statics.
- **Tests** (`tests.rs`): about 220 `insta` snapshots of formatted
  generated code; "emitted source must be byte-identical across runs"
  (`:602-633`); a size test that doubling the nesting depth less than
  doubles the code (`:653-673`).

Its history since 0.60.2 [2]: "Exponential time in `#[validator]` with
shared `$ref` targets under `unevaluatedProperties`" fixed in 0.65.0
(2026-12-07); validators "faster, and faster to compile, for objects
with hundreds of properties" in 0.66.0 (2026-12-12); and, unreleased,
generated code "overflowing the stack on a `$ref` cycle". The README's
claimed gain over its runtime validator is "2.3-10x" in 0.60.2
(`README.md:115` of the crate) and "1.4-4.5x" on master [1, 2], neither
with conditions.

### Corvus: an interpreter that compiles itself, emitted code retired

Corvus.JsonSchema (C#, main branch, read 2026-12-18) is the best
documented case of both directions:
- **Run-time code generation** [3]: "An evaluator can compile its schema
  to IL at run time, in place of interpreting it"; "Generated code takes
  about a third of the interpreter's time (0.36, geometric mean)" on the
  37 Sourcemeta corpora. Only evaluations that collect no results use
  it. A method "stops testing its children in place beyond 8,000 bytes
  of IL and calls them instead", because JIT time "grows faster than a
  method's size". A schema with a live dynamic scope is not compiled.
  By default code is generated after 1,000 evaluations, in the
  background; eagerly, it costs "tens of milliseconds for most schemas,
  up to 1.4 s for the largest".
- **Build-time emitted validators, retired** [4]: "The V5 generator no
  longer emits validation code"; generated types get the runtime
  evaluator's throughput, "several times faster than the retired
  emitted validators"; "Emitting per-node C# was measured and rejected:
  the fused plans in the compiler reach the same throughput without
  generated evaluation code"; about fourteen thousand lines of emitter
  were removed.

Read together: specialised code beats a good interpreter by about three
times when it is generated from the interpreter's own fused plans (the
IL path), while code emitted per schema node, without those plans, lost
to the interpreter. .NET can generate code at run time; safe Rust
without a JIT cannot, so a source generator is this project's only route
to the first result. *Inferred.*

### Others

- **ajv** (v8, `docs/options.md` and `docs/codegen.md`, master) [5, 6]:
  `inlineRefs` (default) inlines "referenced schemas that don't have refs
  in them ... regardless of their size - it improves performance"; a
  number limits inlining by keyword count "to balance the total size of
  compiled functions and performance"; `required` and `enum` become
  loops past 200 entries. Its optimiser removes empty and unreachable
  branches and single-use variables: "it reduces the code size by
  10.5%", the run-time effect not measured.
- **Zod 4 `z.compile`** [7]: "a flat, loop-free validator"; on invalid
  input "the fallback runs the uncompiled schema"; recursive schemas are
  not compiled. Measured against its own parser in a tight loop: 1.8x at
  5 keys, 10.2x at 50.
- **XML Screamer** (IBM, WWW 2006) [8], a compiled XML Schema
  validator and parser: "a subroutine is invoked for each complex type",
  and "the overhead of an out of line call is negligible relative to
  other work to be done"; its drawback, that "compiled artifacts must be
  deployed with each application". Measured 1.5x to 3.3x faster than
  Expat, a parser that does not validate.
- **Blaze** (arXiv v2, 2025-03-11) [9] plans "precompiling the code
  necessary to validate each schema ahead of time", attributes ajv's
  speed "primarily [to] the significant optimizations present in modern
  JavaScript runtimes", and measures its loop unrolling at "only ~3%
  overall" and up to 43% on one schema, noting that "in the worst case,
  as with unrolling in compiler optimization, this optimization can
  reduce performance".

### Techniques, by who uses them

| technique | used by | in `CODEGEN.md` |
|---|---|---|
| a function per `$ref` target; recursion by calls | `jsonschema` [1], ajv [5], schemasafe | yes (per subschema with a frame) |
| a function per type or object | XML Screamer [8] | the same, per subschema |
| children written in place up to a size | Corvus, 8,000 bytes of IL [3]; ajv, a keyword count [5] | small kinds only; no size bound |
| identical subschemas shared | `jsonschema`, `unevaluated*` guards only [1] | yes, by content |
| one pass over members, a `match` on names | `jsonschema`, no limit [1] | yes, up to 8 names, hashed past them |
| loops instead of unrolled code past a count | ajv, 200 [5] | the hashed table past 8 |
| patterns analysed into string operations, the rest compiled once | `jsonschema` [1], Blaze | yes (es-regex, `ecma.rs`'s shapes) |
| `oneOf` by a discriminator | `jsonschema` [1], Blaze | yes, from the lowering (C9) |
| verdict compiled, errors by the interpreter | Corvus [3], Zod [7] | yes (decided) |
| error paths `#[cold]` | `jsonschema` [1] | no error paths (verdict first) |
| depth bound in generated code | none found | yes, exact |
| determinism and size-growth tests | `jsonschema` [1] | determinism planned; size test not |

## 2. Generating Rust at scale

### Compile time grows faster than a function

- **rust-lang/rust#117295** (2023-10-27) [18]: generated code with long
  chains of checked `+ 1` in a few functions; "compilation slows down
  from 40s to 3m40s and spikes to 33 GiB" with overflow checks, because
  "MIR validation has memory usage which is O(blocks * locals)". Still
  open in rustc. Overflow checks are on in debug builds.
- **rust-lang/rust#49330** (2018-03-24) [22]: an array of 130,000
  strings, 11 s in debug and 10,039 s in release, 85% of it in one LLVM
  pass; about 20 s as a static slice, which is const-promoted where the
  array was not.
- **svd2rust** (2019-09) [23]: a generated crate of 932 KLOC took 7 to 8
  minutes and more than 16 GB; gating its largest parts behind features
  brought it under 6 GB and a little over 2 minutes.
- **pest** (2023-07-30) [29]: a generated parser too slow to compile was
  advised to be expanded once and checked in; its author found compile
  times "still pretty damming" after: checking code in saves the
  generator's run, not rustc's work on the output.

No source gives a size beyond which a Rust function becomes
superlinear; the probe's own figures are the starting point: 534
modules, 604,256 lines, 2 min 04 s and 6.35 GB with 16 units and no LTO,
7 min 54 s and 8.1 GB with fat LTO and one unit (round 67).

### Code-generation units, modules, inlining

- **Units are formed by module** [19]: "There are two codegen units for
  every source-level module": one for non-generic code, one for
  monomorphised instances; units are then merged down to the count
  asked for, by the overlap of their inlined items, "because it
  minimizes duplication of inlined items". Generated validators are
  non-generic, so one module's functions share one unit and one LLVM
  thread. Cargo's release profile asks for 16 units [24].
- **`#[inline]` copies** [19]: "Only functions marked with `#[inline]`
  are considered for inlining by the partitioner", which places them
  "into all codegen units where they should be available".
- **Across crates without LTO** [20, 21]: since rustc 1.75 a function
  is inlinable across crates without `#[inline]` only if its optimised
  MIR has no call, no unwinding and at most
  `cross_crate_inline_threshold` statements (default 100), in an
  optimised build that is not incremental ("Don't do any inference when
  incremental compilation is enabled"). A helper that calls another, or
  that can panic, does not qualify.

### Strings, hashes and constant data

- **`match` on strings** is a test per arm: rustc classifies a string
  pattern as "Constant string values, tested via string equality" [25],
  not as a switch. A `match` of hundreds of names is a chain of hundreds
  of comparisons, as `CODEGEN.md` assumes; `jsonschema` 0.66.0 made
  "objects with hundreds of properties" faster to validate and to
  compile [2].
- **Constant tables** belong in statics or `const` slices (#49330,
  above). Large constant arrays built in a function are the case that
  defeats LLVM.

### What other generators do

| generator | form | size and compile time |
|---|---|---|
| lalrpop | tables, or recursive-ascent code, proposed for removal for 1.0: "Generates too much code. Probably more performant" [26] | tables kept for size |
| Ragel | tables (default) or `goto` code [27] | tables: "smaller binary ... less expensive host language compile but ... slower"; code: faster, "larger binary and a more expensive host language compile" |
| logos | a state machine from a procedural macro | a lookup table rebuilt at every build, up to 10 s; "nothing more we can really do", expand once with its CLI [28] |
| upb (protobuf, C) | a table-driven parser, a function per field kind | 2.3 GB/s against 0.22 to 0.40 for the C++ library's parser in the same benchmark; "a significant perf win, but also a significant code size growth", +36 to 47% [30] |
| bindgen, prost | build script or checked-in output | output pinned as expected files (section 4) |

### Checked in or built, determinism, hot and cold

- **Checked in, regenerated by a test.** A test regenerates the file and
  fails with "source was not up-to-date" if it changed; "Unlike macros,
  this doesn't try to enforce at compile time that the generated code
  is fresh", but the tests catch it [33]. logos [28] and pest [29] point
  users of their procedural macros to expanded, checked-in output.
- **Determinism.** `jsonschema`'s generator orders its functions by
  insertion (`IndexMap`), sorts anchor names, and keys its
  discriminator choice by a `BTreeMap` because "iteration order below
  decides ties, so it must not depend on hashing"
  (`codegen/keywords/one_of.rs:384`), with a test of byte-identical
  output [1]. The name tables `CODEGEN.md` plans are hashed at
  generation by a fixed function of the name (`program.rs`'s), not a
  seeded hasher, so they are deterministic as well.
- **Hot and cold.** `#[cold]` and `#[inline]` are hints [34].
  `jsonschema` marks its error collectors cold [1]; verdict first,
  generated code has one cold path, the hand-over to the runtime's
  `validate_with`. Profile-guided optimisation and BOLT are a user's own
  build options; no source found argues for other layout hints.

## 3. From an interpreter to compiled code

### Partial evaluation

Specialising an interpreter to a fixed program yields compiled code (the
first Futamura projection; Futamura's paper of 1971, reprinted 1999
[10]; Jones, Gomard and Sestoft's book [11], cited here as the standard
references, not read for this review). Truffle derives compiled code
this way in production and states the trade-off a generator meets [12]:
"if the complete semantics for a language operation are included during
partial evaluation, the size of the compiled code explodes; if language
operations are not included during partial evaluation and remain
runtime calls, performance is mediocre". `CODEGEN.md`'s emitter is that
projection, written by hand, of the verdict's evaluator (`Cx<false>`)
over a compiled `Program`: operands and control flow specialised,
numbers, equality and patterns left as runtime calls.

### What compilation removes

- **Dispatch.** Efficient interpreters of 2003 executed indirect
  branches as 3.2 to 13% of their instructions, and "these branches
  consume more than half of the run-time in a number of configurations"
  simulated [13].
- **A tuned bytecode interpreter leaves little.** CPython's
  copy-and-patch JIT "is about as fast as the existing specializing
  interpreter on most platforms" (PEP 744, 2025-02-01) [14].
- **A tree-walking interpreter leaves much.** Copy-and-patch code "runs
  an order of magnitude faster than interpretation and 14% faster than
  LLVM -O0" on TPC-H [16].
- **Coarse instructions leave almost nothing.** In vectorised query
  execution "the interpreted part is less than 1.5% of the query
  runtime", and the two models, built in one system, "are efficient,
  but have different strengths and weaknesses" [17].

json-schema-check sits between: its instructions are a keyword each,
and round 67 counted its own work (entry, frames, dispatch, the passes'
bookkeeping, name lookups) at about half of the verdict's time. The
probe's 0.34 to 0.48 removes about that, and Corvus's 0.36 [3] is the
same order. *Inferred from the measured figures.* The interpreter-side
alternative, coarser instructions (superinstructions; Blaze's fused
instructions, C1+ here), is what stage 6's rounds pursued; generation
removes the dispatch that remains between them.

### Compile latency

Compilation pays only when its cost is spread over many runs: HyPer
compiled a catalog query in 54 ms that ran in under 1 ms, "compilation
takes 50 times longer than execution" [15]; Corvus generates code only
after 1,000 evaluations by default [3]. A build-time generator moves the
cost into the user's build, where it is paid at every clean build and
every change of the schema: the per-schema compile time `CODEGEN.md`
reports (10.6, 10.7) is that cost.

### Tables or code

Code is faster, tables are smaller and cheaper to compile (Ragel [27],
ajv's loops [5], lalrpop [26]). Tables can be fast when each entry
leads to specialised code: upb's table-driven parser with a function per
field kind reached 2.3 GB/s where the C++ library's parser, which works
through generated per-message code (not stated in the source), reached
0.22 to 0.40 in the same benchmark, at 36 to 47% more code than upb
without its tables [30]. Corvus's fused plans matched per-node emitted
code [4]. For a validator
the split that follows is: control flow and operands as code where the
code is small, data-driven routines with specialised leaves where a
subschema's code would be large (an object of hundreds of names).
*Inferred.*

### The instruction cache

For compact generated code the instruction cache did not matter: in
Kersten et al.'s measurements "the L1 instruction cache (32 KB) was
large enough to contain all hot code" [17]. No source found measures
generated code losing to an interpreter by instruction-cache misses on
the same task. The probe's largest module (`ss/eslintrc`, 257 KB) still
ran at 0.54 to 0.57 of the interpreter's time; whether the largest
schemas' code (1 to 2 MB) keeps its gain is 10.7's to measure, on the A73
first.

## 4. Testing generated code

- **Differential testing** needs no oracle beyond a second
  implementation. Csmith (PLDI 2011) [31] generated random programs
  "that cover a large subset of C while avoiding the undefined and
  unspecified behaviors that would destroy its ability to automatically
  find wrong-code bugs", found "more than 325 previously unknown bugs",
  and found that every compiler tested could "silently generate wrong
  code". Its lesson for `CODEGEN.md`'s 10.5: random schemas must stay
  inside what the runtime accepts, so that every disagreement is a bug.
- **Compiled code against interpreters** is Wasmtime's practice [32]:
  its `differential` target checks "that Wasmtime returns the same
  results as" the `wasmi` interpreter, V8 or itself in another
  configuration, and `cranelift-fuzzgen` that a function "returns the
  same results when compiled to the host and when using the Cranelift
  interpreter". `CODEGEN.md`'s differential is the same pattern; the
  probe's mutation of instances (444,321 mutants) adds inputs near the
  real ones.
- **Pinned generated output.** bindgen keeps expected bindings as files,
  overwritten by `BINDGEN_OVERWRITE_EXPECTED=1 cargo test`, and requires
  that they still compile and pass layout tests [37]; `jsonschema`'s
  generator keeps `insta` snapshots and a size test [1]; the
  regenerate-and-fail test [33]. `CODEGEN.md` pins "a few schemas'
  generated source as text"; the size-growth test is not yet planned.
- **Mutating the generator.** `CODEGEN.md`'s controls (one-line breaks
  of the generator, each to be caught) are mutation analysis by hand;
  `cargo-mutants` automates it for Rust [38] and would need approval as
  any tool run on the code.

## 5. Safe Rust that optimises

- **Bounds checks.** Removing 651 of 1,227 executed checks from a
  database's hot path by hand, or all of them with a patched compiler,
  made none of its benchmarks faster beyond noise: "the cost of
  pervasive runtime bounds checking is negligible" [35]. A check that
  blocks vectorisation doubled a sum's time (34.5 ms against 17.7),
  while on indirect access there was "no significant difference" [36].
  The verdict's code is branches, calls and accesses through
  smalti-json's accessors, the indirect case.
- **Where checks fold.** An index that is a constant into an array of
  constant length needs no check, which covers what generation fixes:
  seen-slot words, the bit sets past 64 names as `[u64; N]`, a
  pattern's index into an array of the module's patterns, a name table's
  slots.
- **The stack.** Spawned threads have 2 MiB by default, and "the stack
  size of the main thread is _not_ determined by Rust" [39]; an overflow
  aborts. The interpreter's CLI and suite run validation on a thread
  with a large stack; generated code runs on the user's thread, so the
  stack it needs at the depth bound is part of what users must be told.
  `#[inline(never)]`, which the plan uses to keep frames from repeating
  at each level of a cycle, is a hint like every inline attribute ("In
  every form the attribute is a hint. The compiler may ignore it.")
  [34]: the stack gate measures what the compiler did, not what was
  asked.

## Implications for stage 10

Options the evidence supports or argues against, with their trade-offs;
each is a hypothesis for 10.3 to 10.8 to measure, not a decision.

### Function granularity

- **A function per subschema with a frame, as planned**, bounds each
  function by its subschema's size and is what `jsonschema` (per `$ref`
  target) and XML Screamer (per complex type) do. Keep it.
- **`#[inline(never)]` only where the plan asks it** (functions on a
  cycle, so that the stack at the bound is the gate's), and no
  attribute, or `#[inline]` for a single caller, elsewhere. *For:*
  `jsonschema`'s generator writes acyclic subschemas into their parents
  and is 1.3 to 2.0 times faster than the probe. *Against:* larger
  functions compile superlinearly, and a subschema with several callers
  is duplicated. *Measure:* 10.8, both attributes, with `.text`, compile
  time and the stack gate.
- **A size bound per function**, past which children are called rather
  than written in place, as Corvus does at 8,000 bytes of IL [3]. The
  probe's largest functions are object passes and dispatches; the bound
  is set from 10.3's compile times of the largest schemas (generated
  lines against rustc's time and memory for one function), since no
  published threshold exists.

### Bounding code size and build time

The levers in "Code size" shrink code; none bounds it. Options, from
least to most work:
1. **Submodules.** Write a schema's functions into several modules past a
   size (in a deterministic order: by the program's subschema order, cut
   by lines), so that a user's 16 units can compile it in parallel
   [19]. *Cost:* paths in generated code, no run-time change in a fat-LTO
   build; under the user's profile the unit boundaries can block
   inlining between modules, which the user-build column measures.
2. **A size test**, as `jsonschema`'s (`tests.rs:653-673`): generated
   size at doubled nesting under twice the size, for `$ref` chains,
   `unevaluated*` under shared targets, and dispatches, the shapes where
   `jsonschema` met quadratic code growth and exponential time [1, 2].
3. **Tables for large objects.** Past a number of names, an object's
   pass as a shared runtime routine reading a static table (name, slot,
   the member's function), with the members' subschemas still
   generated. *For:* object passes are 62.5% of the probe's lines;
   tables are smaller and cheaper to compile [26, 27, 30]. *Against:* an
   indirect call per member, which is part of the interpreter's own
   work the generator removes. *Measure* on `ss/eslintrc` and the
   largest schemas.
4. **A budget with the interpreter as fallback.** Past a budget,
   subschemas are evaluated by the runtime's program, which verdict
   first already compiles from the carried documents. *For:* bounds
   code size for any schema; the precedent is Truffle's runtime calls
   [12] and HyPer's interpreter for what is not worth compiling [15].
   *Against:* needs an entry into the runtime's evaluator at a subschema
   and a depth (an API change, the maintainer's), a first-call compile,
   and a rule for which subschemas are cold, which without a profile is
   a guess.
5. **Refusing, or warning, past a size** with the measured cost, leaving
   the choice to the user. Simplest and honest, and needed in any case
   for a schema no option makes small enough.

The evidence favours 1 and 2 at once, 5 as the floor, and 3 or 4 only if
10.6's build costs show a schema of the sets impractical to build.

### Shared runtime code and generated code

- **Generated:** control flow, operands, type tests, integer bounds,
  byte-length tests, name lookups up to the `match` bound, scalar
  `const` and `enum`, as planned. These are the parts a user's build
  could not inline from the runtime (finding 7).
- **Called:** exact number comparison across forms, `multipleOf`,
  deep equality, `uniqueItems`, patterns, code-point counting, the
  hashed name lookup. In a user's build without LTO these stay calls
  unless `#[inline]` or small leaves [20, 21]. Making a runtime helper
  `#[inline]` changes the interpreter's binaries and is judged so
  (`CODEGEN.md`, 10.8); a support-module wrapper marked `#[inline]`
  inlines only itself. The user-build column (10.7) is where this is
  read; the users' documentation can name fat LTO and one unit as the
  build the harness measures.
- **Constants:** every table and literal value a `static` or `const`
  slice or string literal, never a local array [22]; the carried
  documents as `&'static str`.

### Build integration

- **Checked-in output** (`--emit-rust`) suits large schemas: the
  generator's run is saved, rustc's is not [29]; the header's document
  hashes let a user's test regenerate and compare, as [33] describes.
  A build script suits schemas that change with the program; it adds
  json-schema-check as a build dependency compiled in the user's build.
- **Debug builds** compile generated code without optimisation and
  with overflow checks, the setting of #117295 [18]; generated code
  should avoid long arithmetic chains, and the suite's package (10.3)
  should record a debug build's compile time as well as a release one.

### Testing

`CODEGEN.md`'s plan already has what mature generators use: the suite
through generated code, a differential against the interpreter with
random schemas and controls, pinned output and determinism. The
evidence adds: a size-growth test (above); random schemas kept within
what the runtime accepts (Csmith's rule [31]); the instance mutation of
the probe kept in 10.5; and generated code compiled under
`#[forbid(unsafe_code)]` with every schema of the suite, as planned.

### Safety and the stack

No `unsafe` is called for: the checks generated code pays fold where
generation fixes the index, and cost little elsewhere [35, 36]. The
stack gate (10.3) measures the generated code's frames at the depth
bound; its figure, the stack a thread needs to validate at the bound,
belongs in the users' documentation, since generated code runs on the
caller's thread [39], and `jsonschema`'s unbounded recursion [1, 2] is
the failure it avoids.

## Sources that bear on the design

The sources a design review should read first, with why:
1. [1] `jsonschema-macros-core` 0.60.2 (harness registry): the
   yardstick's generator; its granularity, cycle guard, object `match`,
   determinism and size tests.
2. [2] `jsonschema` CHANGELOG, master: what went wrong since
   (exponential time with shared targets, objects of hundreds of names,
   a stack overflow) and its shrinking claimed gain.
3. [3] Corvus, `RuntimeEvaluator.md`: compiled code at 0.36 of a tuned
   interpreter, only for result-free evaluation, a method-size cap.
4. [4] Corvus, `StandaloneEvaluatorInternals.md`: emitted per-node
   validators retired for the interpreter's fused plans.
5. [12] Würthinger et al., PLDI 2017: partial evaluation in practice;
   code explosion against runtime calls.
6. [15] Kohn, Leis and Neumann, ICDE 2018: compile latency against run
   time, interpretation for what is not worth compiling.
7. [17] Kersten et al., PVLDB 2018: when compiled code wins, and the
   instruction cache for compact code.
8. [19] rustc's partitioner (`partitioning.rs`): units per module and
   `#[inline]` copies; the basis of the submodule option.
9. [20, 21] rustc's cross-crate inlining (`cross_crate_inline.rs`,
   PR #116505): what a user's build without LTO inlines.
10. [18, 22] rust-lang/rust#117295 and #49330: compile time and memory
    superlinear in generated functions and constant arrays.
11. [30] upb PR #310: table-driven code with specialised leaves, speed
    against size.
12. [31] Yang et al., PLDI 2011 (Csmith): random differential testing,
    and the rule that generated inputs stay well-defined.

## Sources

Read on 2026-12-18 unless a date is given; "main" and "master" are the
branch as read that day.

1. `jsonschema-macros-core` 0.60.2 and `jsonschema` 0.60.2
   (`README.md`), crates.io, as `bench/Cargo.lock` pins them; read from
   the harness's local registry (`vendor/bench/`).
2. `jsonschema`, `CHANGELOG.md` and `README.md`, master:
   https://github.com/Stranger6667/jsonschema/blob/master/CHANGELOG.md
3. Corvus.JsonSchema, `docs/RuntimeEvaluator.md`, main:
   https://github.com/corvus-dotnet/Corvus.JsonSchema/blob/main/docs/RuntimeEvaluator.md
4. Corvus.JsonSchema, `docs/StandaloneEvaluatorInternals.md`, main:
   https://github.com/corvus-dotnet/Corvus.JsonSchema/blob/main/docs/StandaloneEvaluatorInternals.md
5. ajv v8, `docs/options.md`, master:
   https://github.com/ajv-validator/ajv/blob/master/docs/options.md
6. ajv v8, `docs/codegen.md`, master:
   https://github.com/ajv-validator/ajv/blob/master/docs/codegen.md
7. Zod 4.6, "z.compile": https://zod.dev/compile
8. M. G. Kostoulas et al., "XML Screamer: An Integrated Approach to
   High Performance XML Parsing, Validation and Deserialization", WWW
   2006:
   https://archives.iw3c2.org/www2006/programme/files/xhtml/5011/p5011-mendelsohn.html
9. J. C. Viotti and M. J. Mior, "Blaze: Compiling JSON Schema for 10x
   Faster Validation", arXiv:2503.02770v2 (2025-03-11):
   https://arxiv.org/abs/2503.02770
10. Y. Futamura, "Partial Evaluation of Computation Process: An Approach
    to a Compiler-Compiler", Higher-Order and Symbolic Computation
    12(4):381-391, 1999 (reprint of 1971), doi:10.1023/A:1010095604496
    (cited, not read).
11. N. D. Jones, C. K. Gomard and P. Sestoft, "Partial Evaluation and
    Automatic Program Generation", Prentice Hall, 1993:
    https://raspi.itu.dk/people/sestoft/pebook/pebook.html (cited, not
    read).
12. T. Würthinger et al., "Practical Partial Evaluation for
    High-Performance Dynamic Language Runtimes", PLDI 2017,
    doi:10.1145/3062341.3062381:
    https://chrisseaton.com/rubytruffle/pldi17-truffle/pldi17-truffle.pdf
13. M. A. Ertl and D. Gregg, "The Structure and Performance of Efficient
    Interpreters", JILP 5, 2003: https://jilp.org/vol5/v5paper12.pdf
14. PEP 744, "JIT Compilation" (draft, last modified 2025-02-01):
    https://peps.python.org/pep-0744/
15. A. Kohn, V. Leis and T. Neumann, "Adaptive Execution of Compiled
    Queries", ICDE 2018:
    https://db.in.tum.de/~leis/papers/adaptiveexecution.pdf
16. H. Xu and F. Kjolstad, "Copy-and-Patch Compilation", OOPSLA 2021,
    arXiv:2011.13127v3: https://arxiv.org/abs/2011.13127
17. T. Kersten et al., "Everything You Always Wanted to Know About
    Compiled and Vectorized Queries But Were Afraid to Ask", PVLDB
    11(13):2209-2222, 2018: https://ir.cwi.nl/pub/28470/28470.pdf
18. rust-lang/rust#117295 (2023-10-27, open):
    https://github.com/rust-lang/rust/issues/117295
19. rustc, `compiler/rustc_monomorphize/src/partitioning.rs`, nightly
    documentation:
    https://doc.rust-lang.org/nightly/nightly-rustc/src/rustc_monomorphize/partitioning.rs.html
20. rustc, `compiler/rustc_mir_transform/src/cross_crate_inline.rs` and
    `compiler/rustc_session/src/options.rs` (default threshold 100),
    master: https://github.com/rust-lang/rust/blob/master/compiler/rustc_mir_transform/src/cross_crate_inline.rs
21. rust-lang/rust PR #116505, automatic cross-crate inlining (merged
    2023-10-18, rustc 1.75): https://github.com/rust-lang/rust/pull/116505
22. rust-lang/rust#49330 (2018-03-24):
    https://github.com/rust-lang/rust/issues/49330
23. "svd2rust generates an enormous crate", users.rust-lang.org
    (2019-09-10): https://users.rust-lang.org/t/svd2rust-generates-an-enormous-crate/32372
24. The Cargo Book, "Profiles":
    https://doc.rust-lang.org/cargo/reference/profiles.html
25. rustc, `compiler/rustc_mir_build/src/builder/matches/mod.rs` and
    `test.rs`, master:
    https://github.com/rust-lang/rust/tree/master/compiler/rustc_mir_build/src/builder/matches
26. lalrpop issue #759 (2023-04-22):
    https://github.com/lalrpop/lalrpop/issues/759
27. Ragel 7.0.4, `ragel(1)`: https://man.archlinux.org/man/ragel.1.en
28. logos issue #457 (2024-12-26):
    https://github.com/maciejhirsz/logos/issues/457
29. pest discussion #902 (2023-07-30):
    https://github.com/pest-parser/pest/discussions/902
30. upb PR #310, "Fast table-driven parsing for upb (2+GB/s)" (merged
    2020-11-05): https://github.com/protocolbuffers/upb/pull/310
31. X. Yang, Y. Chen, E. Eide and J. Regehr, "Finding and Understanding
    Bugs in C Compilers", PLDI 2011:
    https://www-old.cs.utah.edu/~regehr/papers/pldi11-preprint.pdf
32. Wasmtime, `fuzz/README.md`, main:
    https://github.com/bytecodealliance/wasmtime/blob/main/fuzz/README.md
33. A. Kladov, "Self Modifying Code" (2022-03-26):
    https://matklad.github.io/2022/03/26/self-modifying-code.html
34. The Rust Reference, "Code generation attributes":
    https://doc.rust-lang.org/reference/attributes/codegen.html
35. Readyset, "How much does Rust's bounds checking actually cost?"
    (undated): https://readyset.io/blog/bounds-checks
36. A. Kladov, `bounds-check-cost`:
    https://github.com/matklad/bounds-check-cost
37. rust-bindgen, `CONTRIBUTING.md`, main:
    https://github.com/rust-lang/rust-bindgen/blob/main/CONTRIBUTING.md
38. cargo-mutants: https://mutants.rs/
39. Rust standard library 1.100.1, `std::thread`, "Stack size":
    https://doc.rust-lang.org/std/thread/index.html
