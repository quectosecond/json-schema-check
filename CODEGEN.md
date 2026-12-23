# Code generation (stage 10)

The plan of stage 10 (`PLAN.md`): a schema known when a program is
built, turned into Rust that validates it, a product of its own beside
the runtime validator (Decisions, 2026-11-04, "code generation is a
separate product"; 2026-12-17, the hold of 2026-11-07 lifted). This file
holds the product's design, its goals, how it is measured, its steps
with their effort levels, and the estimates its first step tests.
`PLAN.md` carries its status, its rows of the Sequence table (10.0 to
10.9, with 10.1b), the decisions taken for it and its open questions
(38 to 44); `METRICS.md` carries its rounds; `ARCHITECTURE.md`'s C11 is
the estimate it starts from; `CODEGEN-RESEARCH.md` reviews the
literature its design draws on, and a number in brackets here is one of
its sources; the design review of 2026-12-18 ("Where it stands") read
this design against those sources and the code. The rules are
`AGENTS.md`'s.

**Every step begins with the lessons and ends by adding to them.** A
stage 10 step first reads `LESSONS.md` (what stages 3 to 6 showed about
speed and its measurement) and `CODEGEN-LESSONS.md` (stage 10's own), and
closes by adding what it learned to `CODEGEN-LESSONS.md`, as that file's
"How to add a lesson" says, in the step's own record.

## Where it stands (2026-12-23, the table before publication timed)

- The plan is written (step 10.0). It was read against the code by one
  independent reviewer before anything was built, and revised for what
  that review found (the depth bound below a cycle, the run-time form
  of the errors, the binaries a ratio may be taken across, the probe's
  cases, the build's feasibility, the product's scope). Nothing of the
  product is built.
- Five questions were the maintainer's (`PLAN.md`, open questions 38 to
  42): the product's scope (the verdict generated and the errors left to
  the interpreter, or both generated), its form and place, the API it
  needs, how it is measured, and how the N2 builds it; all five were
  answered on 2026-12-17 (`PLAN.md`, Decisions). The go after step 10.1
  is the maintainer's, whatever the probe reads.
- **Step 10.1, the probe, is done and confirms the gain** (`METRICS.md`,
  round 67; a throwaway emitter on branch `s10-probe`, never merged):
  the generated verdict on the probe's 19 cases takes 0.466 to 0.478 of
  the interpreter's own validate time over its other cases and 0.340 to
  0.366 over its keyword cases, on Zen 3 and the A73 in d16 and f64,
  against bars of 0.8 and 0.6 fixed before timing. The estimates below
  are kept as they were made, each with what the probe measured beside
  it.
- **The design was reviewed again and revised** (2026-12-18; Decisions,
  2026-12-18, `PLAN.md`). One independent review, made after the probe
  and the literature review, read the design against the twelve sources
  `CODEGEN-RESEARCH.md` names as bearing on it, the code, and the probe's
  emitter and counts (`METRICS.md`, round 67). Each of its points was
  checked against the code, the sources and the counts before it was
  taken; one of its figures was corrected and one brought up to date,
  and one mechanism corrected (`PLAN.md`, stage 10). The plan
  now has an inlining plan under a size budget, with an explicit
  attribute on every generated function ("The analyses"); three forms
  of an object's pass, chosen per object ("From the instruction set");
  a large schema's functions in several modules ("What is generated");
  bounds on code size and build time ("Code size"); the depth bound
  checked at the functions on a cycle alone, an instance whose
  evaluation comes near it handed to the runtime ("The analyses"); and
  step 10.1b, a design probe that counts and builds what these choices
  cost before 10.2 ("Steps"). Two of its points are the maintainer's
  (`PLAN.md`, open questions 43 and 44): programs that read their
  dynamic scope left to the runtime, and 10.1b's timed part.
- **Step 10.1b is done** (`METRICS.md`, round 68; the probe's emitter
  extended on the throwaway branch `s10-probe-b`, never merged). Its
  counts and builds set the flag's channel (a thread-local), T1 (8
  names) and the table form past it, and the cut into parts (3,000
  lines); they show that a finite budget bounds what inlining adds but
  not the largest function, which is an object's pass of 288 names the
  table form does not take; and they drop the policy that writes in
  every function off a cycle, which cannot meet a budget. Its timed part
  compared six variants on the probe's cases, and its rule, fixed before
  it ran, takes the cheapest to compile, `pt` (the probe's attribute
  policy with the table form), since no other was 10% faster in all four
  sessions. **The default design is `b2` all the same,** the budget at 4
  KB with two stages for every object: a decision of the maintainer's
  taken after the results were seen, which sets the rule's outcome aside
  (Decision 2026-12-18, `PLAN.md`). `b2` reads 5.1% to 6.7% under `pt`
  on the mean of the probe's seven larger cases in all four sessions;
  against it, those are seven cases and the gain uneven among them, and
  it takes 13% more compile time and writes 21% more lines. It stands
  until an untimed proof trial has compared the designs, since how well
  one suits a proof weighs before these differences (a second decision of
  that day, `PLAN.md`); 10.7 compared `b2` with `pt` on the whole tuning
  set, by counts, and `b2` stays (Decision 2026-12-20). Each figure below keeps its estimate, with what 10.1b
  measured beside it.
- The compile-time validators' column (`jsm`), released with the hold
  (Decisions, 2026-12-17): `jsonschema`'s macro builds every schema of
  both sets (10.1), and `jsm` is timed on the probe's cases; 10.7 times
  it on every case.
- **Step 10.2, the runtime's part, is done** (`METRICS.md`, round 69):
  the generator's module and its API (`json_schema_check::codegen`), the
  hidden support module with its fingerprint, `Send` and `Sync` asserted,
  `--emit-rust` and `--base-uri`, and a package of generated modules
  checked against the runtime. The module it writes carries the
  documents and runs the runtime; the verdict is 10.3's. Every harness
  binary is master's byte for byte in all 16 builds, with every function
  of `src/codegen/` `#[inline]` ("Steps", 10.2).
- **Step 10.3, the generator for the verdict, is built** (`METRICS.md`,
  round 70): the generated `is_valid` with its analyses (the depth
  checked at the functions on a cycle, the runtime near the bound;
  records; sharing; the inlining plan; the three object forms; the
  parts; constants built once), the options of open question 44 as
  generator options (the default then: the budget at 4 KB, the table form
  past 8 names), programs that read their dynamic scope left to the
  runtime (open question 43). Its gates pass: the suite through
  generated code, the near-bound and size-growth tests, the instance
  mutation check on both sets under six designs, the stack gate, and
  the size and build gate but for the largest function, past the budget
  in 19 of 535 modules (an object's arms, which the budget does not
  bound, as 10.1b found); every harness binary is master's byte for
  byte in all 16 builds. **Closed by 10.5's long run** (round 71).
- **Step 10.5, the differential, is done** (`METRICS.md`, round 71):
  generated code's `is_valid` against the interpreter's, committed in
  `codegen-tests/` with stage 6's cases as its inputs (random schemas of
  the three drafts, the rounds' hand-written cases, chains of 16 kinds
  of link to the depth bound), documents with duplicate keys and
  `tests/edges.rs`' numbers, under all six designs: 3,844 schemas
  in the merge's checks and 193,894 in the long run, no disagreement.
  Its first build found three generator faults (modules that did not
  build), fixed in the emitter and pinned; a design review found a fourth
  by reading, a wrong verdict for a schema whose strings hold U+27EA or
  U+27EB, the characters that mark names in the generator's text, fixed
  (a literal escapes them) and added to the inputs. Every control is caught,
  the `h` one short once the near-bound test pinned each schema's first
  hand-over. Every harness binary is master's byte for byte in all 16
  builds.
- **10.3's gates for the default `b2`.** 10.3 measured the default of
  its day, `bt`; its gates that read the default alone are taken again
  for `b2` (`METRICS.md`, round 71): the stack gate is met in both builds (at
  most 936 KiB against 2,504), every module builds alone (5.19 s and 489 MB at
  most in release), and the largest function is past the budget in 93 of 535
  modules against `bt`'s 19, nearly all an object's arms (72 since step 10.5d).
  On the probe's cases the
  generator marks the same functions `#[inline]` as the emitter 10.1b
  timed, but for a few.
- **Step 10.5b, the split into deciding and printing, is done**
  (`METRICS.md`, round 72; "Deciding and printing"): the output is the same
  byte for byte, no decision reads printed text, what is printed is read
  again at every generation, and the differential says which half is at
  fault.
- **Step 10.5c, the printed forms Verus refuses, is done** (`METRICS.md`,
  round 73): eight forms replaced and two leftovers taken out, the trees as they were but for one of those; the proof trial's
  module is proved as printed. One form had walked the members of every
  object with `required` twice; without it generated code runs 5.3% fewer
  instructions in the mean over both sets.
- **Step 10.4, `validate` and `validate_with`, is done** (`METRICS.md`,
  round 74): a valid instance is decided by the generated verdict, every
  other report is the runtime's. `tests/golden.rs`'s two hashes and the
  standard output's test come out the same through generated modules, and
  the suite, the near-bound schemas and the differential compare every
  report under every option.
- **Step 10.5d, member arms that become equal merged, is done** (`METRICS.md`,
  round 75): what sharing makes equal is one arm, 15% of the arms (round 73 had
  counted 73%, wrongly). The modules are 4% shorter, the largest function is
  past the budget in 72 modules and at most 20.2 KB, and generated code runs
  0.4% fewer instructions in the mean over both sets.
- **Step 10.6, the harness's side, is done** (`METRICS.md`, round 76): the
  side `jscg` and its control in `jscg-a`, with every schema of both sets, on
  Zen 3 and in the N2's form; the same modules as a user builds them in
  `jscu-a`; a goal table's session and table. On every case of both sets, on
  both machines and in both layouts, every verdict and every report of
  generated code is the runtime's. The other binaries are master's byte for
  byte in all 16 builds. Nothing is timed.
- **Step 10.7, the first goal table, is done** (`METRICS.md`, round 77), on
  both sets, both machines and both layouts. Generated code takes 0.41 to 0.47
  of our interpreter's time on validation and 0.39 to 0.47 of `js`'s; against
  `jsm`, the yardstick, 0.42 to 0.50 of its time in total, 0.90 to 0.95 on
  validation with every error, and **1.27 to 1.34 times its time on validation
  for the verdict**, the one kind of row where it is behind. The leads for 10.8
  are sized ("Steps", 10.8).
- **Step 10.8's first lead is dropped** (`METRICS.md`, round 78): names past eight found
  by a switch on their length, +110 and +99 weighted, broke the held-out guard in
  both its forms, so the generator is unchanged and `rt::Table` stays. The product has
  noise files of its own (`bench/noise/jscg/`) and is judged by its own time ("The
  protocol").
- **Step 10.8's second round is merged** (`METRICS.md`, round 79; branch
  `s10-8b`): `uniqueItems` by hash, `propertyNames` on the name and `multipleOf` with its
  divisor prepared score +79.1, +75.8 and +59.1 weighted (d16, f64, l64), with no held-out
  loss, but break the floor on Zen 3 in `ss/sarif`'s total: the parse after a validation
  faults in memory glibc gave back; with glibc's memory kept those totals take 0.54 of
  the old ones. The maintainer approved the floor break (`PLAN.md`, Decisions,
  2026-12-21).
- **Step 10.8's third round is merged** (`METRICS.md`, round 80; branch `s10-8c`): an
  object's member function with one site is `#[inline]` whatever its size, the plan's
  sizes as before, counted at +8.2 weighted and judged at +13.6, +3.9 and +4.8 (d16, f64,
  l64), with no loss of its own on the floor or the held-out guard. The first form, every
  member function `#[inline]`, was judged at +27.9, +20.1 and +16.4 but lost two
  held-out cells, from copies at a deferring pass's two sites; the one rework keeps those
  as the plan has them. The other half of the lead, the containers put off found again
  by a second walk, and the budget at 16 KB were counted and left out by rules fixed
  before the count. The profile taken after it shows no lead of +20 weighted that asks
  nothing new of a proof.
- **Step 10.8's fourth round is dropped, and tuning has ended** (`METRICS.md`, round 82;
  branches `s10-8e` and `s10-8e1`, unmerged): no deferral where nothing asked of a member
  can enter a container (idea 1) and the name table's lookup written into an object's
  pass (idea 2), counted at +51.0 weighted, were judged at +48.5, +47.4 and +34.1, and
  idea 1 alone at +21.8, +28.9 and +25.0; the first lost seven held-out cells and the
  second two, by 6% to 12%, so the held-out guard drops both, and the generator stayed
  round 80's until the fifth round.
- **The fifth round, the last, is merged in its last form**
  (`METRICS.md`, round 83; branches `s10-8f` and `s10-8f1`): the first lead's form b (form A)
  and idea 1 on top of it (form B), under a held-out guard changed for the generator
  (`AGENTS.md`, "The held-out guard for the generator"). Form B scores +141.8, +146.4 and
  +112.5 weighted and takes 0.88 of master's time on validation for the verdict on Zen 3's
  tuning set, 0.85 on the held-out set; it passes. Form A, which had to pass before it, broke
  the floor in three cells of `ss/devinit` outside what was approved with the round; the
  maintainer approved them after the judging (`PLAN.md`, Decisions, 2026-12-22). Idea 2 is
  replaced: with the switch the default design has no table to look up in.
- **The table before publication is timed** (step 10.9; `METRICS.md`, round 84), on both
  machines with the A53, l64, the default build and, new, `jsm` and `js` as a user builds
  them. Over `jsm`, on Zen 3 and the A73: validation for the verdict 0.98 to 1.05 in the
  counted build, 1.21 to 1.33 as a user builds both; with every error 0.72 to 0.76 and 0.81
  to 0.86; in total 0.39 to 0.47 and 0.39 to 0.50. Over `js`, 0.31 to 0.42 throughout. The
  difference between the two builds is nearly all smalti-json's opt-in build, without which
  generated code takes 1.29 to 1.32 times as long for the verdict. What is left is
  publication, with stage 9, the maintainer's.

## In short

- **What.** A generator that reads a schema exactly as json-schema-check
  reads it and writes a Rust module that validates instances against it:
  `Validator::new()`, `is_valid`, `validate` and `validate_with`, the
  runtime's `Schema` in small, returning the runtime's own `Output` and
  errors. Run once with its output kept in the program's source, or by
  a build script at every build (open question 39).
- **Verdict first** (the maintainer's decision of 2026-12-17, open
  question 38). Generated code
  decides the verdict. `validate` returns at once for a valid instance,
  and hands an invalid one, or a request for annotations, to the
  runtime's own interpreter, compiled once per process from the schema's
  documents, which the generated module carries. Errors and annotations
  are then the runtime's by construction, and the generator is about
  half the size. The alternative, reports generated as well, is planned
  as a difference ("The scope").
- **How.** From the interpreter's compiled program (`program.rs`, stage
  4b's C1): one emitter per instruction kind and per subschema kind,
  each writing what the verdict's evaluator does for it, with its
  operands as constants; the front end, the lowering and its analyses,
  and the run-time helpers (numbers, patterns, equality) are the
  runtime's own, called, not copied. What is written into what is
  decided at generation, under a size budget, and stated by an
  attribute on every function.
- **Goals.** `AGENTS.md`'s, applied to a second product: no `unsafe` in
  the generator or in generated code, no network, the runtime's drafts
  and scope, the runtime's verdict for every instance, shown by the
  suite run through generated code, the golden hashes reproduced
  through its `validate`, and a differential of generated code against
  the interpreter.
- **Measured** beside `jsonschema`'s compile-time validators (`jsm`),
  its runtime validator (`js`) and the interpreter (`jsc`), on the same
  sets and protocol, `jsc` and `js` from the counted binary the rounds
  time; the build's cost (generation, compilation, code size) reported,
  with a column built as a user builds it. Development is untimed; three
  timed points: the probe (10.1), the first goal table (10.7), a table
  before publication (10.9); 10.1b's timed part was a continuation of
  the first. A goal table takes about 1 h 15 min on Zen 3 and 1 h 30 min
  on the A73.
- **Steps** 10.1 to 10.9 ("Steps"): the probe, the design probe (10.1b),
  the runtime's part, the verdict, `validate`, the differential, the
  harness's side, the goal table, tuning, publication.
- **Size, estimated:** 1,350 to 2,250 code lines in `src/` verdict first
  (2,150 to 3,550 with reports generated), and 1,200 to 1,900 in its
  tests and the harness.
- **Gain, estimated** (`ARCHITECTURE.md`, C11, revised by round 31's
  profile): the verdict at about 0.65 to 0.85 of the interpreter's own
  validate time on SchemaStore's and the whole schemas, 0.3 to 0.6 on
  the keyword micro cases; every error, verdict first, about 0.5 to 0.75
  on valid instances and 1.1 to 1.3 on invalid ones. That would put the
  verdict ahead of `jsonschema`'s runtime validator in most groups and
  behind its compile-time validators on validation alone, while ahead of
  them in total on all but the smallest documents. Step 10.1 confirms or
  refutes it before the generator is built.
- **Gain, measured on both sets** (10.7; `METRICS.md`, round 77; Zen 3 and the
  A73, means over the tuning set, d16): the verdict at 0.44 and 0.45 of the
  interpreter's validate time, every error at 0.44 and 0.47 (1.12 and 1.10 on
  SchemaStore's invalid instances); 0.44 and 0.47 of `jsonschema`'s runtime
  validator's; 1.28 and 1.31 times its compile-time validators' for the verdict,
  0.93 and 0.95 with every error, 0.43 to 0.50 in total, but about twice theirs
  in total on documents of a few bytes.
- **Gain, measured by the probe** (10.1, its 19 cases; `METRICS.md`,
  round 67): the verdict at 0.31 to 0.69 a case on SchemaStore's, 0.195
  to 0.236 on `whole/geojson`, 0.20 to 0.72 on the keyword cases (their
  geometric mean 0.340 to 0.366); every error, verdict first, 0.20 to
  0.55 on valid instances and 0.99 to 1.55 on invalid ones; against
  `jsonschema`'s runtime validator 0.34 to 0.54 of its time on the
  keyword cases and 0.41 to 0.52 on the others; against its
  compile-time validators 1.28 to 2.04 times their time by group.

## The product

### What a user writes

Two ways, one generator, as open question 39 decided (a generator
writing a source file); the names are the ones step 10.2 built
(`json_schema_check::codegen`; open question 40 answered as listed).

1. **Generated once, kept with the program's source.** On the command
   line, with the options it validates with (`--ref`, the draft) and the
   base URI its locations are to name:

   ```text
   json-schema-check --emit-rust=order --base-uri https://example.invalid/order.json \
       schema/order.json > src/order_schema.rs
   ```

2. **Generated at every build, by a build script**, with
   json-schema-check as a build dependency, from a registry as
   `Schema::compile` takes one (reading files is the caller's, as for the
   runtime):

   ```rust
   // build.rs
   use json_schema_check::{codegen::Generator, registry::Registry};

   fn main() {
       let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
       let mut reg = Registry::new();
       let bytes = std::fs::read("schema/order.json").unwrap();
       let root = reg.add("https://example.invalid/order.json", &bytes).unwrap();
       let rust = Generator::new(&reg, root).module("order").emit().unwrap();
       std::fs::write(out.join("order_schema.rs"), rust).unwrap();
       println!("cargo::rerun-if-changed=schema/order.json");
   }
   ```

   and in the program, `mod order_schema { include!(concat!(env!("OUT_DIR"), "/order_schema.rs")); }`.

Either way the program then uses it as it would use a compiled `Schema`,
with json-schema-check as an ordinary dependency, which generated code
calls at run time:

```rust
let v = order_schema::order::Validator::new(); // once: the verdict's patterns compiled
let doc = json_schema_check::registry::parse(bytes)?; // the runtime's parse options
if !v.is_valid(doc.root()) {
    for e in v.validate(doc.root()).errors {   // the interpreter, built on first need
        eprintln!("{}: {}", e.instance_location(), e.message());
    }
}
```

### What is generated

One file per schema, written deterministically (the same documents and
options give the same bytes, on any machine and in any process):
- a header: the generator's version, the schema's documents with a hash
  of each (FNV-1a, as `tests/golden.rs` hashes: it tells stale code, and
  needs no new code), the draft and the base URI, and the code's size as
  the generator estimates it (lines, functions, the largest function;
  past a size the generator also warns on standard error, "Code size");
- a compile-time check that the json-schema-check it is compiled against
  is the one it was generated for: a constant assertion against the
  support module's fingerprint (open question 40), so that a mismatch
  fails the build with a message instead of misbehaving (built in 10.2:
  `codegen::rt::check` against `FINGERPRINT`, a hash of the crate's version
  and of every source file of the library, so that code generated by any
  other json-schema-check, a commit of the same version included, fails
  to build);
- one module (`--emit-rust=NAME` names it) holding the rest; past a size
  (about 3,000 lines to start, set by 10.1b's builds; 37 of the sets'
  534 written schemas, 6.9%, holding 48% of all their lines), its
  functions in nested modules (`p0` to `pN`), cut in the order in which
  a depth-first walk from the root first refers to them, which is the
  order the generator writes them in and the order a fat-LTO build lays
  them in (`LESSONS.md` S4). rustc compiles a module's functions into
  one code-generation unit and then merges units down to the profile's
  count, sixteen in Cargo's release profile ([19], [24]), so that a
  user's build compiles a large schema's parts in parallel; a fat-LTO
  build with one unit, the harness's, is unaffected (a hypothesis for
  build time, read in 10.1b). Built in 10.1b (`METRICS.md`, round 68;
  the three largest modules of the tuning set, each alone in a user's
  crate): cut at 3,000 lines, Cargo's release build takes 2.1 to 3.2
  times less wall time than the whole module (`utcm-monitor`, 26,848
  lines: 9.6 s whole, 3.0 s in 10 parts) for 7% to 12% more CPU and 9%
  to 12% more memory; a cut at 1,000 lines saves 6% to 32% more wall
  time for 2.2 to 2.8 times the extra CPU, one at 6,000 14% to 49% less;
  debug builds (under 2.1 s) gain a little. The cut stays at 3,000
  lines. In a crate that already holds many modules (the harness, 534)
  parts change nothing;
- `Validator`, with `new`, `is_valid`, `validate` and `validate_with`
  (the runtime's `Options`: every error or the first, `format`
  annotations or not), whose results are the runtime's `Output` and
  `ValidationError`;
- for each subschema that needs one, a verdict function, each with an
  explicit inlining attribute, set by the inlining plan ("The
  analyses");
- constants, each a `static` or a `const`, never an array built in a
  function (an array literal of 130,000 strings took 10,039 s to compile
  in release, about 20 s as a static slice [22]): numeric bounds, names
  and their lookup tables, literal values, pattern sources, and
  `multipleOf`'s divisor prepared when the code is generated (an integer,
  or a decimal's digits and exponent, as constant operands of the support
  module's functions); what must be built at run time is one `LazyLock`
  static a kind, each forced by `Validator::new()` and indexed at each
  use: `P`, the schema's patterns compiled (`pattern(k)`), and `K`, its
  array and object constants parsed (`constant(k)`). The plan had a
  `LazyLock` a pattern and a constant; the code keeps the probe's one
  static a kind (`probe.rs` kept a `OnceLock<Vec<_>>` a kind), which no
  step changed, as no profile has put the index in question;
- verdict first: the caller's documents (not the bundled metaschemas),
  as smalti-json writes them (`Value::to_json`), under their URIs, from
  which the runtime's `Schema` is compiled on first need, once per
  process (built in 10.2; the generator compiles the schema from these
  texts read back, the registry the module's runtime builds, so that
  both read the same documents);
- `#[forbid(unsafe_code)]` on the module, and no `unsafe` in it.

### When, and from what

- At generation the schema is compiled exactly as the runtime compiles
  it (`Schema::compile`, or `compile_as` with a named draft; the command
  line checks it against its metaschema first, as it does to validate):
  a schema the runtime refuses is refused with the runtime's
  `CompileError`, and the generator emits code only for a program the
  runtime would run.
- Nothing is fetched: the generator reads the registry it is given, as
  the runtime does.
- **No machine's paths in generated code.** Absolute keyword locations
  name the documents' URIs, and verdict first carries the documents
  under them, so a `file:` URI would put a path of the machine that
  generated the code into its source, and make its bytes differ from
  machine to machine. The generator refuses a document under a `file:`
  URI. The command line's `--emit-rust` loads the root under
  `--base-uri`, or, given none, under the root's own absolute `$id`,
  and each `--ref` file under its path relative to the root's file
  resolved against that URI, so that relative references between them
  resolve as on disk.

### What it is not

- Not a validator of `serde_json` values: generated code validates
  smalti-json documents, as the runtime does (`jsm` takes
  `serde_json::Value`; the harness's parse rows show what each input
  costs).
- No compilation of patterns into Rust: each pattern is compiled once,
  when the `Validator` is made (`ecma::Pattern`, in the static `P`), and
  every pattern is matched through it (`pattern(k).is_match(..)`, for a
  string's `pattern` and for `patternProperties` alike). The simple
  shapes `src/ecma.rs` decides by string operations are chosen when the
  pattern is compiled and dispatched on at each match (its `Matcher`),
  not written into the module as those operations: the plan had them
  written so, and Decision (2026-12-18, by the goals; `METRICS.md`,
  round 70) left them to the runtime's matcher, because that changes
  none of the runtime's files and the matcher already takes those
  shapes. Writing them in, with constant operands, is a lead not
  counted (`METRICS.md`, round 81: a proof would take each shape's
  operation as trusted or prove it). Emitting a pattern's automaton as
  Rust would need an es-regex API, a question for later if a profile
  shows patterns to matter.
- Not C8 (`$dynamicRef` compiled once per dynamic scope) nor C10
  (validation without a document): `ARCHITECTURE.md`'s reasons hold for
  generated code as for the interpreter.
- **Perhaps not code for programs that read their dynamic scope** at
  run time (`Program::dynamic`; one of the sets' 535 schemas,
  `oas31/petstore`): open question 43, pending. Recommended: such a
  program's module carries no verdict code, and its `is_valid` returns
  the runtime's verdict through the `runtime()` that `validate` uses
  ("A sketch"), as Corvus's compiled evaluator leaves a schema with a
  live dynamic scope to its interpreter [3]. Until it is answered the
  plan generates them, the scope kept as the interpreter keeps it
  (`DynRef`, "From the instruction set").

### The scope: verdict first, or reports generated too

Decided (2026-12-17, the maintainer's; `PLAN.md`, Decisions): verdict
first. Both scopes generate the verdict the same way; they differ in
what reports errors and annotations.

- **Verdict first (decided).** `is_valid` is generated.
  `validate_with` runs the generated verdict and returns at once for a
  valid instance when no `format` annotation is asked; otherwise it
  returns what the runtime's `Schema::validate_with` returns for the
  instance, that `Schema` compiled from the documents the module
  carries, on first need, once per process. A module whose verdict is the
  runtime's asks it once, for the report (its constant `OWN` says which it
  is). Errors, the first-failure result and annotations are the
  runtime's by construction. What it costs: an invalid instance asked for its errors pays the generated
  verdict, which stops at its first failure, before the interpreter's
  report. Round 27 measured the interpreter's own verdict run first: 32
  to 50% more on small invalid instances whose checked children all
  fail, and SchemaStore's valid instances with every error at 0.81 to
  0.83 of master's validate time then; a generated verdict makes the
  first pass cheaper on both.
- **Reports generated too.** Emitters for the reporting evaluator as
  well: paths, errors in the tree's order (`Op::rank`), a failed
  `anyOf`'s and `oneOf`'s first error per branch, muted evaluation
  (which goes to the verdict's functions only while no `format`
  annotation is collected), the first-failure mode, `format`
  annotations, each error made against the runtime's `Schema` compiled
  from the carried documents (the same compile, so the same subschema
  ids; a report function cannot be shared between identical subschemas,
  since its errors name the subschema). About 800 to 1,300 more lines,
  an error's constructor in the support module, and an exactness that
  rests on the golden hashes and the differential rather than on
  construction; expected to gain least of all (about 0.75 to 0.9 of the
  interpreter's own time with every error).

The runtime is behind `jsonschema` on the verdict (round 66, the tuning
set's validate rows: 1.01, 1.15 and 1.20 on Zen 3, the A73 and the A53)
and ahead with every error (0.91, 0.90 and 0.95), the one large group
behind with every error being SchemaStore's valid instances (1.089 and
1.069), which verdict first serves by the generated verdict alone. Its
cost falls on SchemaStore's invalid instances with every error, where
the runtime is furthest ahead (0.618 and 0.608). Reports can follow, as
a decision of their own, if a table shows the every-error mode to need
them.

## How it is built

### From the instruction set

The generator's input is the compiled program, after `program::lower`
and its analyses (`add_dispatch`, `classify`, `members`): the
subschemas (`Sub`, with their `Kind`, `leaf`, `uneval`, `front`,
`resource`, `format`), their ops in five sections, and the side tables.
It writes, for each subschema, what the verdict's evaluator (`Cx<false>`)
does for it, with everything the interpreter reads from the program at
run time read at generation instead.

- **One emitter per instruction kind** (`Op`'s 26 kinds) and per
  subschema kind (`Kind`'s 6), matched with no wildcard arm: an
  instruction kind added to the interpreter fails to compile the
  generator until its emitter exists. Each emitter names the
  interpreter's functions it follows.
- **The ops run in the program's order** (sections by type, cheap
  assertions first), as the verdict's evaluator runs them. The verdict
  is a conjunction, so where the verdict's object passes check
  `required` before container-valued members, generated code may defer
  those members too, as the interpreter does: in member order, every
  member kept, a duplicate key's included (a caller may parse with
  duplicates allowed, and the interpreter evaluates each). The depth
  bound's exactness rests on this order ("The analyses").
- **Specialisations the interpreter's lowering makes carry over**: the
  dispatches of `anyOf`, `oneOf`, `allOf` and `if` (C9), the integer
  ranges of numeric keywords (`Ints`), the plain passes' member codes
  (`Plain`), `required` as a mask, a lone `type` checked by its caller.
  A specialisation found here that would serve the interpreter too goes
  into the lowering, where both use it, judged by stage 6's rules.

| op | the interpreter | generated |
|---|---|---|
| `Type` | type bits against the node | a match on the value's type; an integer by the node (`as_i64`), else the shared test |
| `Const`, `Enum` | `Constant::matches`, `EnumSet::contains` | null, booleans, strings and integers compared inline (a string with each of a few, past eight by a switch on the length: "An object's pass"); other numbers by `num::cmp`, containers by `equal` against values parsed once |
| `Number` | the integer range, else `num::cmp` per bound; `Mult` | integer bounds compared inline on the node's integer; other bounds and `multipleOf` through the runtime's functions with constant operands |
| `String` | byte length, then code points; the pattern | byte-length bounds inline, `chars().count()` past them; every pattern through the module's compiled `ecma::Pattern` (`pattern(k)`), which decides the simple shapes by string operations itself, chosen when it is compiled (`src/ecma.rs`, `Matcher`; "What it is not") |
| counts, `Unique` | length tests; `first_duplicate` | inline; the runtime's function |
| `Ref`, `DynRef` | the target's frame; the dynamic scope | a call of the target's function (its depth, where one is passed, plus the subschemas a `$ref` alone passes through); the scope stack only in programs that read it (`Program::dynamic`), as the interpreter keeps it, unless open question 43 leaves those programs to the runtime |
| `AllOf`, `AnyOf`, `OneOf`, `Not`, `If` (and their `By` kinds) | lists, dispatch | calls in sequence; a dispatch as a `match` on the tag's value |
| `Items` | prefix, items, `contains` with its counts | loops with calls; the counts inline |
| `Object`, `Required` | one pass over the members against a name table (searched linearly up to 8 names, hashed past them, `program.rs`); codes; seen slots; containers deferred (`object_required_plain`: four in member order, then the rest walked again) | one loop over the members, in one of three forms chosen per object at generation (below the table): arms of a `match` on the name, a table walked by the support module, or a hashed lookup then a `match` on the slot; the seen slots as a word (the runtime's bit set past 64 names); `patternProperties`, `additionalProperties`, the dependencies and `propertyNames` as the interpreter takes them; containers deferred as the interpreter defers them, each member's code written once |
| `UnevalItems`, `UnevalProps` | records of evaluated items and members (`Bits`, `Ann`), each call given one by its caller or not | the same records; a subschema reached both with a record and without gets two functions, chosen per call site ("The analyses") |

**An object's pass, in three forms** (2026-12-18; the forms and T1
hypotheses, sized in 10.1b). Objects' passes are 62.5% of the probe's
lines (`CODEGEN-LESSONS.md`, G27). The probe wrote every pass in two
stages: the name's slot found (a `match` on the name up to 8 names, a
table hashed at generation past them), then the member's code chosen by
a `match` on the slot. The generator chooses per object:
- **Arms**, up to T1 names (8 to start, the interpreter's linear bound,
  `program.rs`, `LINEAR_MAX`): one `match` on the name, each arm the
  member's code, with `seen |= BIT` where `required` reads the slot, as
  `jsonschema`'s generator writes every object ([1], `properties.rs`).
  A `match` on strings tests its arms one by one ([25]), a linear
  search, hence the bound.
- **Table**, past T1 names, for an object its members and `required`
  alone decide (`ObjSpec::plain`'s verdict bit): a static table of the
  names' heads, each with its member's code, a test of the value's type
  as bits or a pointer to the member's function, walked by one routine
  of the support module that returns the seen word, as the interpreter's
  plain pass walks its `Plain` (`validate.rs`, `object_quick_plain`) and
  as upb's table-driven parser calls specialised leaves [30]. A lone
  `type` is 30,421 of the sets' 95,371 subschemas (32%), and as a member
  it is data in the table, not code. It bounds an object's code whatever
  its names, at the cost of an indirect call per member with a
  subschema, which is interpreter work that generation otherwise
  removes.
- **Two stages**, every other object past T1 names: the slot by a table
  hashed at generation, then a `match` on the slot, as in the probe.

**The default since 2026-12-18 is two stages for every object** (`b2`;
Decision 2026-12-18, `PLAN.md`), T1 and the table being the other
designs'; up to 8 names the slot is found by comparing the name with one
after another. The table form then bounds no object's pass ("Code size").

**Past 8 names the slot is found by a switch** (step 10.8, `METRICS.md`, round
78; until then by a table hashed at generation, `rt::Table`, which the table
form alone walks with now): a function of the module's, `s<k>`, that matches on
the name's length in bytes, where three or more names share the length on the
byte at the position that tells them apart best, and compares with the names
left one after another. An `enum` of more than eight strings asks such a
function whether a string is one of its values, and that one stays out of line:
written into a pass, it has the loop load the names' bytes first, whether or not
the instance has the member (round 78, "The rework"). So does one that
`propertyNames` asks of a member's name. The tree holds the switch as
data (`Switch`: the names, and as a *Choice* the lengths and bytes with the
names under each), so that the trees' test evaluates it, and the printer
writes what it says.

**Counted in 10.1b** (`METRICS.md`, round 68; both sets' 13,797
objects): 90.1% have at most 8 names (13.7% none, 28.2% one, 33.5% two
to four, 14.7% five to eight); past 8, 1,365 objects, of which the table
takes 1,323 (96.9%), holding 42.6% of their 24,895 members as data (a
lone `type`, `true`, `{}`) and calling the rest. T1 = 8 stands. The
table form cut the budget's code from 566,681 lines to 477,167 (16%) and
its compile cost on the tuning set by 9% (203.6 CPU seconds against
223.0); the arms form changed the lines by under 1% and made the build
1% to 4% dearer. Not taken by the table: 9 objects past 64 names with
`required`, all in `utcm-monitor`, whose seen slots do not fit the
table's word (`ObjSpec::plain`); the largest, 288 names, is the largest
function at every finite budget (39 KB under fat LTO). For the table to
bound an object's pass whatever its names, as "Code size" says it does,
the walk needs a bit set past 64 names; until then that claim holds to
64 names.

In every form a member's code is written once. Where the pass defers
containers (`Op::Required`), the probe's member function,
`#[inline(always)]`, was copied into each of up to three places that call
it (`probe.rs`, `m`); `ss/vector`'s module takes 60 bytes of machine code
a line against 16 to 20 for the next largest modules, which this may
cause (not confirmed; 10.1b counts it). Where a member's code has more
than one caller, it is a function of its own.

**Counted in 10.1b** (`METRICS.md`, round 68; `ss/vector` is held out,
counted for its size alone): the copies were 36% of its code (2.12 MB in
the probe's code under the harness's profile, 1.36 MB with the member
function written once); 81% of the rest sits in functions carrying an
`unevaluatedProperties` record, whose drop code (two bit sets with a
heap part) is made and dropped at each branch of its `oneOf`s. A record
of one word where the names fit is a lead for 10.3 (a hypothesis).
Writing the member function once has a cost of its own: a deferring pass
calls it from two sites, so the budget keeps it out of line (40% of
member functions have two sites, the first pass and the deferred loop).
Since step 10.8's round 3 one with a single site is `#[inline]` whatever
its size; one with two stays as the plan has it, as copying it at both
sites made those passes slower (`METRICS.md`, round 80).
The budget's code took 50% more instructions than the probe's on the
small cyclic `ss/unist` and 17% more on `ss/jsone`, where the probe's
copies of these functions are the visible difference (read from their
functions, not separated by a build of its own). Splitting a deferred
member's code by the value's type (scalars in the first pass, containers
in the deferred one, each written once, no call) was named a lead for
10.3 (a hypothesis); no step from 10.3 to 10.8 counted or closed it. It
stands as a lead not counted (`METRICS.md`, round 81), one that asks a
proof a lemma: a value whose type is outside a function's leading types
fails it, the lemma the dispatch by type already needs. Where nothing
asked of a member can enter a container, there is nothing to defer, and such a
pass asks every member as it comes (`Em::enters`, `src/codegen/decide.rs`): each use an
arm can hold is a constant, a type test or a call of a subschema whose first test is a
`type` that admits neither arrays nor objects. An `enum` without a `type` beside it reads as
one that may. A wrong "cannot" would cost time and never a verdict. Counted in round
81, judged in rounds 82 and 83 (`METRICS.md`).

### The analyses the generator adds

- **The depth bound, the runtime's near it** (revised 2026-12-18). The
  interpreter fails an evaluation nested deeper than `MAX_DEPTH` (4096),
  counting each entry into a subschema as a frame does, and its
  frameless paths keep the count by rules of their own: a lone `type`
  (`child`), the small kinds (`small`) and a `$ref` alone (`through`)
  check it, the plain passes and an exact `if` fall back to frames near
  the bound (`object_quick`; `EXACT_DEPTH`, 20), and a `true` or `false`
  subschema is decided before the check (`validate.rs`). A failure at
  the bound is a failed subschema, which `not`, `anyOf` and the rest
  compose as any other. Generated code does not copy these rules (the
  plan of 2026-12-17 did, checking at every subschema a cycle reaches).
  - **Who carries the depth.** The cycles of the program's graph are
    found by Tarjan's algorithm. Every function from which a cycle can
    be reached takes the depth `d` as a `u32` by value and passes it
    on, since two paths into one cycle arrive at different depths; a
    call adds the subschema entries between caller and callee, those
    written in included, so that `d` is the interpreter's count at the
    same subschema. A subschema reachable from no cycle is entered no
    deeper than its longest path from the root.
  - **Who checks.** Only a function on a cycle, conservatively: with `h`
    its longest path down to a leaf or to another function on a cycle,
    it checks whether `d + h` comes within a margin of `MAX_DEPTH`; the
    root checks its own `h` once, which covers a schema whose longest
    path without a cycle comes near the bound (the probe refused those).
    Over both sets, 730 subschemas lie on a cycle and 16,710 are reachable
    from one (`ss/eslintrc`: 3 and 4,453).
  - **What a check does.** On a hit it sets a flag and returns, and
    `is_valid` returns the runtime's `Schema::is_valid` for the instance
    in place of its own verdict, through `runtime()` ("A sketch"). This
    is exact by construction, given that generated code evaluates in the
    interpreter's order, which "From the instruction set" requires
    anyway: an instance whose interpreted evaluation reaches the bound
    meets, in generated code, a function on a cycle (or the root) whose
    `d + h` reaches it first, and every other instance's verdict is the
    one the interpreter gives without meeting the bound. Instances near
    the bound pay the interpreter's time; 10.3 counts how often the
    sets' instances take that way (none is expected to).
  - **What it costs, and its tests.** The flag's channel (a
    thread-local `Cell`, or a `&Cell` passed beside `d`) is counted in
    10.1b on the smallest cyclic cases, where a fixed cost sets the time
    (`LESSONS.md` S11). Pinned by tests (10.3, 10.5): generated and
    interpreted verdicts equal on cyclic schemas and on long chains of
    every kind of link, at every depth around the point where each
    check fires (`MAX_DEPTH - h`, less the margin) and up to
    `MAX_DEPTH + 1`; with controls (the margin removed, an `h` one short,
    a cycle member's check dropped), each caught in 10.5 (`METRICS.md`,
    round 71; the `h` one short by the first hand-over's level, pinned).
  - **Counted in 10.1b** (`METRICS.md`, round 68): over both sets 73
    schemas have a cycle, 111 cyclic components of 2 to 78 subschemas,
    730 subschemas on one; the functions that carry `d` fall from 22,950
    in the probe's scheme to 1,704; `h` is 1 at the median and at most
    19 (`sarif`). **The channel is the thread-local:** on the four
    smallest cyclic cases of the tuning set it took 0.8% to 5.9% fewer
    instructions a validation than a `&Cell` beside `d` (239, 1,288, 733
    and 1,321 against 241, 1,301, 779 and 1,351), and within 10% of the
    probe's scheme either way.
- **The stack at the bound.** The functions on a cycle are
  `#[inline(never)]`, with nothing large written into them, so that a
  large frame is not repeated at each level (`LESSONS.md` S10).
  Generated code must need no more stack at the bound than the
  interpreter's deepest mode on the same schema, measured as stage 6's
  stack bar measures it (round 30: six schemas, four modes each, in the
  harness's profile); a gate of 10.3, not a figure recorded. Near the
  bound the runtime runs after the generated frames have returned, so
  the two do not add up. The interpreter's deepest mode needs up to
  about 2.9 MiB at the bound on the stack probe's schemas (round 34:
  1,280 to 2,952 KiB by schema; since round 59 the deepest 2,792 KiB),
  more than the 2 MiB a thread spawned by Rust's standard library gets
  by default [39]: the figure goes in the users' documentation (10.9).
  **Measured in 10.1b** (`METRICS.md`, round 68; round 34's 13 stack
  schemas, the harness's profile, the runtime's fallback switched off):
  in every build (B = 0, 2, 4 and 8 KB and unbounded, the policy with
  cycles alone, the `&Cell` flag) the generated verdict needs at most
  992 KiB at the bound (864 at every budget), against the interpreter's
  deepest mode's 952 to 2,504 KiB on the same schemas, and no more than
  the interpreter's verdict mode on any of them. Over the 73 schemas
  with a cycle, the frames of the functions on a cycle are 64 bytes at
  the median and at most 448 to 480 bytes in every policy, the budget
  writing little into them: 4,096 levels of them need at most about 1.9
  MiB.
  **Gated in 10.3** (`METRICS.md`, round 70; the same 13 schemas and
  method, the generated module as it ships, the runtime near the bound):
  the generated verdict needs less than the deepest mode schema by
  schema, at most 1,448 KiB on smalti-json's opt-in
  build and 1,512 on its default build, against the interpreter's
  deepest mode's 952 to 2,504 and 968 to 2,536; generated code alone at
  most 864 and 960. Where it hands over, it needs the interpreter's
  verdict mode's figure, the runtime running after generated frames
  have returned; nowhere more than that mode, but on one schema of the
  default build (416 KiB against 384), within the gate.
- **Records for `unevaluated*`.** Whether a call passes a record is
  fixed by the path that leads to it: a subschema evaluated in place
  under one that has `unevaluated*` is given its parent's record, and
  passes it to its own in-place subschemas, while the same subschema
  reached otherwise is given none. Per function: reached with a record,
  without one, or both (two functions).
- **Sharing.** Identical subschemas (the same ops, operands and effect
  on the dynamic scope, which is the resource a dynamic program pushes)
  are emitted once; the verdict carries no subschema id, so they can be.
- **Inlining, by a size budget** (revised 2026-12-18; the budget, its
  unit and its start hypotheses, sized in 10.1b). Every generated
  function carries an explicit attribute, so that the plan decides what
  is written into what rather than the build's profile: fat LTO
  inlines functions without one by LLVM's rules; a user's release
  build (Cargo's `lto = false`) does thin LTO across its own crate's
  units alone [24], choosing otherwise, and takes another crate's
  function into generated code only if it is `#[inline]` or a small
  leaf ([20, 21]; "What is shared, and how").
  - The small kinds (`true`, `false`, `{}`, assertions alone, a lone
    `type`, a `$ref` alone) are `#[inline]`, as in the probe.
  - For the rest (`Kind::Schema`) the generator walks the call graph,
    its cycles left out, from the leaves up: a callee is written in
    (`#[inline]`) while its caller's size, each callee written in
    counted at each of its call sites, stays under a budget B, and is
    `#[inline(never)]` past it; a callee with several callers is
    `#[inline(never)]` above a small size, so that sharing is not undone
    by copies; the functions on a cycle are `#[inline(never)]` ("The
    stack at the bound"). Whether `#[inline]` keeps LLVM to the plan, or
    `#[inline(always)]` is needed where it must hold, is counted in
    10.1b (the functions in the binary against the plan's).
  - An object's member function (`Kind::Member`) with one site is
    `#[inline]` whatever its size (step 10.8, round 3), and the compiler
    decides; the plan's sizes count it as out of line, so that no frame is
    put out of line to make room for it. One with several sites is
    `#[inline]` only where the plan writes it in. Every member function
    `#[inline]` counted +23.4 weighted, but copied at a deferring pass's two
    sites it lost held-out cells; written in by the plan at each site, it
    put 722 frames out of line (+8.8) (`METRICS.md`, round 80).
  - B = 0 is the probe, which made every subschema with a frame
    `#[inline(never)]` (`probe.rs`): the probe's own choice, where the
    plan asked it only of the functions on a cycle. B unbounded is close
    to `jsonschema`'s generator, which writes every subschema into its
    parent but `$ref` targets and `anyOf` and `oneOf` branches, these as
    `#[inline]` functions ([1], `emit_root.rs`). Corvus stops writing
    children in place past 8,000 bytes of IL [3]. B starts near 4 KB of
    machine code, about 170 generated lines at round 67's 24 bytes a
    line.
  - For a budget: `jsonschema`'s generator is 1.3 to 2.0 times faster
    than the probe's verdict (`CODEGEN-LESSONS.md`, G16), and the calls
    between acyclic subschemas are one candidate for the gap. For a
    bound on it: `jsonschema` 0.62.0 stopped forcing subschema checks
    inline, for faster builds and smaller binaries [2], and Corvus's
    largest schema calls 90 of its 885 generated methods on its
    instances [3], so that most of a large schema's code is cold. In an
    optimised build rustc copies an `#[inline]` function into every
    code-generation unit that uses it and keeps one without the
    attribute in its own module's unit [19]. The caveat:
    `jsonschema`'s lead is not shown to come from its code's shape,
    since it reads `serde_json` values, and it was not profiled (G16).
  - **Counted and built in 10.1b** (`METRICS.md`, round 68). The
    attribute holds: under fat LTO 98.2% of the `#[inline]` frames and
    99.7% of the `#[inline]` member functions are written in, in a
    user's release build 94.5% and all 24 (the deferring passes'
    members, called from two sites, are `#[inline(never)]` by the plan
    and kept); `#[inline(always)]` is not needed. The budget bounds what
    inlining adds, not a function: on the tuning set the largest
    function is 43.9 KB at B = 0, 2, 4 and 8 KB alike (`utcm-monitor`'s
    object of 288 names, "From the instruction set"), while B sets the
    90th percentile of each schema's largest (2.4, 3.1, 4.1 and 8.1 KB);
    B unbounded plans 516 KB, of which LLVM wrote a function of 59 KB on
    the tuning set. The plan of 2026-12-17 (the functions on a cycle
    `#[inline(never)]`, every other one `#[inline]`) writes a shared
    callee in at each of its sites: its plan reaches 99 MB for one
    function (`sarif`) and 507 KB at its 90th percentile, and LLVM
    declined 17% of its frames and 35% of its member functions in a
    user's build (16% and 23% under fat LTO, where its largest function
    is 64 KB), so that its code is LLVM's choice and not a plan's; it is
    dropped from 10.1b's timed part. What B costs in instructions: one
    build each, counted with perf, took from 20% fewer instructions than
    the probe's policy (`whole/geojson`) to 50% more (`ss/unist`, "From
    the instruction set"). In time, on the probe's seven larger cases,
    the budget was 1% to 6% faster than the probe's policy in each
    object form in every session. B = 4 KB is the default's (`b2`;
    Steps, 10.1b).

### Deciding and printing

Built in step 10.5b (Decision 2026-12-18, "the generator is kept
provable"). The generator has two halves with a small typed tree between
them:

- **Decide** (`decide.rs`, `plan.rs`): the lowered program to the tree.
  Every decision is made here.
- **Print** (`print.rs`): the tree to Rust. It decides nothing: each kind
  of node has one form, and what varies in the form is a field of the node.

**The tree** (`tree.rs`). A module is its functions and its constants. A
*value function* says: the value has one of the lead types, and all of the
function's nodes hold. A *member function* says what is asked of an
object's member, by the place of its name. A subschema used on a value
(`Use`) is one of three: always or never (`Const`), the value has one of
these types (`Test`), function `f` holds, entered so much deeper and with or
without the record (`Call`). The 14 kinds of node:

| node | it holds if |
|---|---|
| `Holds(u)` | the subschema holds |
| `Not(u)` | the subschema does not hold |
| `Equal` | the value equals a constant, or one of several |
| `Number` | the number is within the bounds and a multiple of the divisor |
| `Text` | the string's length is within the bounds and the pattern matches it |
| `Count` | the array or object has at most, or at least, so many entries |
| `Unique` | no two items are equal |
| `Of` | all, some or exactly one of the entries hold, an entry that is ruled out by type or tag counting as failed (in `allOf`: as held) |
| `If` | the branch the condition picks holds |
| `Elements` | the items hold by position, and enough of them, not too many, hold of `contains` |
| `Members` | the members hold by name, and the names the object must have are there |
| `Walk` | as `Members`, for an object its members and `required` alone decide, read from a static by the support module |
| `Unevaluated` | the subschema holds of every item, or member, the record has not marked; then all are marked |
| `ByType` | the nodes for the value's type hold |

**Meaning and choices are apart.** A field whose doc begins *Choice*
changes how the code runs and never what it answers: a switch or a chain of
comparisons, the tests that decide an `i64` without the exact function, how
an object's pass goes (`Pass`: the early test of the member count, one
`match` on the name, deferred containers, how the slots are kept), where a
member's code is written (`Place`), counting `contains` no further than
needed, inlining, parts. Its doc says why the answer is the same. A proof
reads the other fields alone.

**No decision reads printed text.** Six did before:

| what was read from text | now |
|---|---|
| slots of an object share an arm if their texts are equal | if what is asked of them is equal, once functions are shared (`BySlot::rename`) |
| functions are shared by text, the marked names renamed | by equality of their nodes, to a fixed point (`share`); a name is an id, so nothing a schema holds is taken for one |
| the calls, and the functions whose address is taken, read back from the marked names | read from the nodes (`lay_out`) |
| a rule-out or test compared with `"true"` and `"false"` | the node's own value (`Use::Const`, `Out::never`) |
| the inlining plan's sizes and the parts, by counting lines of text | a function's lines worked out from its nodes (`trace.rs`) |
| constants interned by their text | by their value |

For sharing by nodes to equal sharing by text, two nodes that differ must
not print alike: what prints nothing (a `true`, a length of at least 0) is
not in the tree. A unit test checks this and the line counts over the
suite's schemas under all six designs (`trace.rs`).

**Arms are merged where functions are shared** (step 10.5d, `METRICS.md`, round
75). The sharing compares functions with the calls in them renamed to the
groups found so far, round after round until no group grows, and the renaming
gives slots that are then asked the same one arm. What a function says under
the groups depends on what each slot is asked and on nothing else, so functions
once equal stay equal and the rounds end. The plan reads the sizes of what is
left and changes nothing that is compared, so it comes after, once.

**Check 1: what was printed is read again** (`read.rs`, at every
generation, shipped). Every name, number and string in the module's text,
found by looking for them and not only where the printer says it put them,
is read and compared, in order, with what the tree holds (`trace.rs` lists
it from the nodes); a difference is `Error::Reread` and no module. It knows
what a name, a number and a string literal look like and nothing else of
Rust, so it does not see a wrong form (`<` for `<=`).

**Check 2: the tree as the differential's third side**
(`codegen-tests/tree.rs`, test code). An evaluator of the tree answers
beside the generated code and the runtime. Where they disagree, the report
says which half is at fault: deciding, if the tree differs from the
runtime; printing, or the support module, if it does not. This is what sees
a wrong form. The trees alone are also compared with the runtime, no module
built (`codegen-tests/tests/trees.rs`): 54,454 schemas in the merge's
checks, against the differential's some 4,000.

**The printed forms are ones Verus takes** (step 10.5c, `METRICS.md`, round
73), so that a later proof of the printer, or of one module, needs no other
text. A loop is `while let` over the iterator's `next`, with a counter where
the position is asked for; a name is found by a chain of `==` (past eight,
by a `match` on its length and on one byte first, and then the chain: Verus
proves such a function as it is printed up to 41 names, and takes more than its
resource limit for 107 in one query, `METRICS.md`, round 78); the depth flag, a
text's least number of code points and the
members past the buffer are functions of the support module; a pattern and a
container constant are read through one function each. A printed form that
changes keeps its number of lines, as the plan's sizes rest on them, or the
trees change with it. What is left that Verus refuses: the statics of
numbers, which need `exec`, an annotation; and the table design's statics and
function pointers.

**What stays trusted, with a proof of the deciding half or without:** the
printer's forms, which check 2 tests and nothing proves.

### What is shared, and how

Nothing of the validator is copied; what generated code needs at run
time it calls. If open question 39 is answered as recommended, the
generator is a module of json-schema-check (`src/codegen/`) and reads
the program, which stays private, directly.

- **At generation, the runtime's own code:** the registry and its
  bundled metaschemas, the index, URI resolution, the three drafts'
  front ends, the metaschema check (`schema.rs`, `registry.rs`,
  `uri.rs`); the lowering and its analyses (`program.rs`). The
  generator calls `Schema::compile` and reads its program.
- **At run time, the runtime's own functions,** reached through one
  hidden support module for generated code (open question 40), in two
  groups, because in a user's build another crate's function is written
  into generated code only if it is `#[inline]`, or a leaf with no call
  and at most 100 statements (rustc's `cross_crate_inline.rs` [20, 21]),
  so that only the first group can be:
  - **small new code, `#[inline]`:** the type tests, the length tests, the
    table form's lookup and walk;
  - **calls:** `num` (exact comparison across number forms, `Num`
    constants, `multipleOf`'s `Mult`), `equal`, `first_duplicate`,
    `ecma::Pattern` and its simple shapes, and the bit sets for
    `unevaluated*`, as the interpreter has them. Making one of these
    `#[inline]` changes the interpreter's binaries and is judged so
    (10.8).
- **Errors and annotations, verdict first, are the runtime's:**
  `validate_with` hands the instance to the runtime's `Schema`, compiled
  from the module's documents into two statics of the module, a
  `Registry` and the `Schema<'static>` that borrows it, each a
  `OnceLock`. A runtime error borrows its compiled schema (`&'s
  Program<'s>`, whose `const` and `enum` values are `Value`s of the
  registry's documents, which messages read), and a `Validator` cannot
  own both a registry and a schema that borrows it in safe Rust; the
  statics are what let errors outlive any one call, and a caller of
  `is_valid` alone never pays for them. Statics need `Registry` and
  `Schema` to be `Send` and `Sync`, as they are today: a document is
  smalti-json's vectors and strings, and neither smalti-json, es-regex
  (outside its reference module, which no build here compiles) nor
  json-schema-check outside its tests holds a `Cell`, `RefCell`, `Rc`,
  lock or atomic. A compile-time assertion in 10.2 keeps it so, and it
  becomes a property the crate promises (open question 40). The same
  `runtime()`, `#[cold]`, gives `is_valid` its verdict for an instance
  whose evaluation comes near the depth bound ("The analyses") and, if
  open question 43 is answered as recommended, for a program that reads
  its dynamic scope.
- **New code only:** the emitters, the generated module's scaffolding,
  the support module's entry points, its small helpers and table walk
  and its fingerprint, and the command-line options. The interpreter's
  existing code is not edited, and the gate of 10.2 checks that its
  binaries are unchanged. A private function the interpreter calls from
  one place, given a public wrapper, would have a second caller, which
  can change how it is inlined at the first; the support module
  therefore exposes functions already public, or new ones, and the gate
  catches the rest.

### What a known schema allows

What the generator can do and the interpreter cannot, each measured
before it is kept (10.8):
- operands as constants (bounds, names, masks, codes): no side-table
  reads, and comparisons the compiler can fold;
- no dispatch: each op is code where its subschema runs, and a section
  for a type the subschema has no op for is no code at all;
- subschemas written into their callers under a budget, and a `$ref`
  alone a call of its target;
- the depth checked only at the functions on a cycle ("The analyses");
- `propertyNames` on the key as a string, with no throw-away document
  (`FINDINGS.md`, 8), where its subschema has only string keywords and
  in-place applicators.

### Code size

Generated code grows with the compiled program, and SchemaStore's
schemas are large: the sets' 256 tuning and 260 held-out schema files
hold 9.5 MB and 8.0 MB, 16 and 10 files over 100 KB, the largest
2.7 MB (`utcm-monitor.json`). Part of that is text (descriptions,
examples), and only the subschemas a compile reaches are lowered; how
many that is, and so how much code, is counted in 10.1. Verdict first
carries the documents as text as well, which costs the compiler little.
What keeps code small:
- only reached subschemas (the compile's own rule);
- small kinds (`true`, `false`, `{}`, assertions alone, a `$ref` alone,
  a lone `type`) written into callers, not as functions;
- identical subschemas emitted once;
- no report functions (verdict first).

What bounds it (2026-12-18; the four levers above shrink code, none
bounds it, while the largest SchemaStore schemas give 37,000 to 50,000
lines and 1 to 2 MB of machine code; each limit set by 10.1b's counts
and builds, and held by 10.3's size and build gate):
- the inlining budget bounds a function ("The analyses");
- the parts bound a code-generation unit ("What is generated");
- the table form bounds an object's pass, whatever its names, in the
  designs that take it, not in the default since 2026-12-18 ("From
  the instruction set");
- size-growth tests, as `jsonschema`'s generator has ([1], `tests.rs`:
  a schema nested twice as deep must give less than twice the code;
  here its lines with one level more, since round 81), for
  `$ref` chains, `unevaluated*` under shared targets and the
  dispatches, the shapes where `jsonschema` met quadratic code and
  exponential time [2];
- the estimate in the header (lines, functions, the largest function),
  and past a size a warning on standard error, for the user to decide.

No subschema alone is handed to the interpreter (`CODEGEN-RESEARCH.md`,
"Bounding code size and build time", option 4): that needs an entry
into the interpreter's evaluator at a subschema and a depth, an API
change, and gives the evaluator a second caller, which changes the
interpreter's binaries and is judged as such. The runtime takes a whole
instance only near the depth bound and, if open question 43 so decides,
in programs that read their dynamic scope.

What it costs is measured (10.1, 10.1b, 10.3, 10.6, 10.7) and reported:
the generator's time, the compiler's time and memory on the generated
module, its lines and its machine code (`.text`) per schema and per op
kind, because compile time in the user's build is part of what the
product costs and the A73's instruction cache is what a large program
presses first.

**Counted in 10.1** (`METRICS.md`, round 67), by a throwaway emitter
with the four levers above: the 535 distinct schemas of both sets
lower 95,371 subschemas and 119,723 ops; 534 are written (one reads its
dynamic scope at run time), in 597,840 lines, 5.0 a compiled op (an
object's pass 26 to 43 lines, every assertion one), 39,532 functions
shared down to 27,935. A SchemaStore schema of the tuning set: median
484 lines, 90th percentile 2,653, the largest 49,634 (`utcm-monitor`).
A module's machine code in the harness's build, over both sets: median
7.7 KB, 90th percentile 60 KB, the largest 2.1 MB (`vector`, held
out). The harness's binary with every schema's code: 26.4 MB of
`.text` on Zen 3 (4.9 MB without it), built in 8 minutes at 8.1 GB on
Zen 3, and in 8.4 minutes at 9.9 GB in the N2's form.

**Counted and built in 10.1b** (`METRICS.md`, round 68), against the
bounds above: the inlining budget bounds what inlining adds and not the
largest function (43.9 KB on the tuning set at every finite B, one
object's pass of 288 names); the table form bounds an object's pass to
64 names and cut the lines by 16% (566,681 to 477,167 for every schema
at B = 4 KB); a cut at 3,000 lines adds about 0.2% to a module's lines
(a module header and its `use` lines a part). With B = 0 under fat LTO
the generated functions take 20.3 bytes a line (round 67's code 24.2);
the passes that check `required` and defer containers are 33% of the
lines and 46% of the code. Every schema of both sets in a user's release
build of the harness crate: 1 min 44 s to 2 min 5 s on Zen 3, 5.6 to 6.1
GB, 394 to 504 CPU seconds by variant. In the harness's profile with the
design's code (B = 4 KB, the table form, the thread-local flag): 23.9 MB
of `.text`, built in 6 min 46 s at 7.7 GB on Zen 3 (round 67's code:
26.4 MB, 8 minutes, 8.1 GB).

**Built in 10.3** (`METRICS.md`, round 70; the generator's default then, B = 4
KB, the table form): 405,484 lines of verdict code for the 535 schemas, 15
modules cut into parts of at most 3,002 lines; the largest function's estimate
past 4 KB in 19 modules, at most 39.7 KB, an object's member function by slot
whose object has `propertyNames`, which the table form does not take. Each
module alone in a user's release build: 0.84 s at the median, at most 5.46 s
and 531 MB (`vector`); in debug at most 2.46 s. Every schema in one crate:
about a minute at 4.4 to 4.8 GB, under each of the six designs. **The default
since 2026-12-18**, `b2` (round 71): 511,973 lines of verdict code (26% more
than `bt`), 31 modules cut into parts, the largest function past 4 KB in 93
modules, at most the same 39.7 KB; each module alone in release 0.90 s at the
median, at most 5.19 s and 489 MB, in debug at most 2.29 s. **Since step 10.5d**
(round 75): 491,824 lines, the largest function past 4 KB in 72 modules, at most
20.2 KB; what the modules cost to build is unchanged.

**Measured in 10.6** (`METRICS.md`, round 76), each schema's module in a binary
with all 535: 7.2 KB of `.text` at the median in the harness's build (90th
percentile 46 KB, the largest 1.4 MB, `vector`), 8.8 KB in a user's (57 KB, 1.6
MB). `jsonschema`'s compile-time validators, whose code for every error is
generated too where this one asks the runtime, take 48 KB (281 KB, 5.8 MB), and
alone in a user's release build 1.07 s at the median, 4.9 s at the 90th
percentile and 110 s at most, against 0.90, 1.63 and 5.19 s here; with the
verdict alone called, 0.77, 2.05 and 39.8 s.

### A sketch

Illustrative, for the schema below. The support module is
`json_schema_check::codegen::rt` (step 10.2); the helper names in the
verdict below are placeholders for those 10.3 adds to it.

```json
{"type": "object",
 "properties": {"id":   {"type": "integer", "minimum": 1},
                "tags": {"type": "array", "items": {"type": "string", "maxLength": 16}}},
 "required": ["id"]}
```

Its program: the root has `Type(object)` and `Required` (names `id`,
slot 0, required, and `tags`); `#/properties/id` and
`#/properties/tags/items` are assertions alone (`Kind::Scalar`);
`#/properties/tags` has `Type(array)` and `Items`. No subschema is
reachable from a cycle, and the longest path is three evaluations, so no
depth is counted. The root's object has two names, so its pass is
written here in the arms form (the default writes two stages), and every
subschema fits the inlining budget, so each function but the root's is
`#[inline]`. The verdict, with every member evaluated where it is met
(the interpreter's deferral of containers is an option the generator
takes as the interpreter does):

```rust
// `#`: `type`, then `properties` and `required` in one pass over the members.
fn s0(v: Value<'_>) -> bool {
    if !v.is_object() || v.len() < 1 {   // `type`; `required` needs a member
        return false;
    }
    let mut seen = 0u64;
    for (key, val) in v.object_iter() {  // every member, a duplicate key's too
        match key {
            "id" => {
                seen |= 1;
                if !s1(val) { return false; }
            }
            "tags" => {
                if !s2(val) { return false; }
            }
            _ => {}                          // no `additionalProperties`
        }
    }
    seen & 1 == 1                            // `required: ["id"]`
}

// `#/properties/id`, assertions alone: written into its callers.
#[inline]
fn s1(v: Value<'_>) -> bool {
    match v.as_i64() {
        Some(x) => x >= 1,                   // an integer, decided by its node
        None => rt::is_whole(v) && rt::at_least(v, &rt::Num::Int(1)),
    }
}

// `#/properties/tags`: within the budget, written into its caller.
#[inline]
fn s2(v: Value<'_>) -> bool {
    v.is_array() && v.array_iter().all(s3)
}

// `#/properties/tags/items`: `maxLength` counts code points; the byte
// length decides when it is within the bound.
#[inline]
fn s3(v: Value<'_>) -> bool {
    match v.as_str() {
        Some(s) => s.len() <= 16 || s.chars().count() <= 16,
        None => false,
    }
}
```

Verdict first, the rest of the module is the same for every schema but
for its documents:

```rust
pub fn validate_with<'i>(&self, v: Value<'i>, opts: Options) -> Output<'static, 'i> {
    if OWN && !opts.formats && verdict(v) {  // `OWN`: the verdict is this module's code
        return Output { valid: true, errors: Vec::new(), formats: Vec::new() };
    }
    runtime().validate_with(v, opts)         // the runtime's own report
}

#[cold]
fn runtime() -> &'static Schema<'static> {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    static SCHEMA: OnceLock<Schema<'static>> = OnceLock::new();
    SCHEMA.get_or_init(|| {
        let reg = REGISTRY.get_or_init(|| {
            let mut reg = Registry::new();
            reg.add(URI_0, DOC_0.as_bytes()).expect("generated from this document");
            reg
        });
        Schema::compile(reg, ROOT).expect("generated from this schema")
    })
}
```

## Its goals

`AGENTS.md`'s goals, in their order, for a second product. The
decisions of 2026-12-17 (`PLAN.md`) record those the goals settle.

1. **Fast**, as fast as possible within the goals below; no target
   ratio. Its yardstick is the maintainer's to choose (open question 41;
   recommended: `jsm`, with `js` and the interpreter as columns).
   Compared as the runtime is: three phases (parse, validate, total;
   validate and total scored), each side's compiled form made once
   outside the timed region (`Validator::new()` here, timed on its own
   as the compile row), both modes, the same draft and features on every
   side, verdicts compared before any timing, the pinned rustc, the
   harness's profile, no CPU flag, smalti-json's opt-in build counted.
2. **Safe:** no `unsafe` in the generator (it lies in a
   `#![forbid(unsafe_code)]` crate) or in generated code
   (`#[forbid(unsafe_code)]` on every generated module, which a test
   compiles for every schema of the suite). Generated code reaches
   smalti-json's opt-in `unsafe` only through its accessors, as the
   runtime does. No new dependency at any step of this plan (a
   procedural macro written with `syn` and `quote` would need one: open
   question 39).
3. **Proven:** nothing new to prove, as there is no `unsafe`. The depth
   bound is checked on every cycle recursion can take ("The analyses"),
   so that validation terminates, and near it the runtime decides, so
   that it fails where the runtime's does.
4. **Portable:** generated code is stable Rust and names no target and
   no nightly feature; the generator's output does not depend on the
   machine it runs on or the paths it reads from (a test generates
   twice, in two processes and from two directories, and compares the
   bytes).
5. **Correct:** the runtime's verdict for every instance; verdict first,
   the runtime's errors, first-failure result and `format` annotations
   by construction. The generator refuses what the runtime refuses,
   with the same error. Shown by:
   - the suite, all three drafts, through generated code, its verdicts
     the suite's with the runtime's skip lists exact;
   - `tests/golden.rs`'s two hashes reproduced through the generated
     validator's `validate_with` (every error, the first-failure mode
     and the annotations, the suite's schemas and instances against the
     metaschemas, its own cases and the depth bound), and
     `tests/output.rs`'s standard output (built in 10.4: the dump and the
     test are in `tests/shared/`, run by the root's tests on the runtime and
     by `codegen-tests/tests/reports.rs` on generated modules);
   - the differential of generated code against the interpreter (10.5):
     the suite, `tests/edges.rs`' numbers, every instance of both
     benchmark sets, random schemas of the three drafts, chains of every
     kind of link to the depth bound, the near-bound tests on cyclic
     schemas, documents with duplicate keys (parsed with them allowed);
     with controls (one-line breaks of the generator, each to be
     caught);
   - the instance mutation check (10.3; `CODEGEN-LESSONS.md`, G19):
     every instance of both sets mutated, the generated verdict against
     the runtime's;
   - the stack gate ("The analyses");
   - a few schemas' generated source pinned as text, so that a change to
     what is emitted shows in its diff (`codegen-tests/pinned/`, three
     modules).
6. **Honest:** measured claims only; `jsm`'s figures stated beside any
   statement of the product's speed, with the sets, machines, compilers
   and versions; build cost, code size and the user-build column
   reported with them; negative results recorded, the probe's included.

## How it is measured

### Sides, binaries, phases, modes

- **Sides and binaries.** Three harness binaries per core and layout,
  each smalti-json's opt-in build, interleaved run by run in one
  session, and a ratio taken between two sides' medians of the same
  session:
  - `jsco-a`, the counted binary the rounds time: `jsc` and `js`. The
    product is read against these.
  - `jscg-a` (`build.sh <machine> codegen`, without `macros`): `jscg`,
    the generated code, and `jsc` again as a control. Generated code
    calls helpers the interpreter calls too, and fat LTO may then inline
    them differently into the interpreter (a hypothesis; `validate.rs`
    records small object keyword cases 5 to 30% slower, on the same
    instructions, when one inlining choice changed `op`'s layout), so
    `jsc` in `jscg-a` is compared with `jsc` in `jsco-a`, the difference
    recorded, and every reading taken against `jsco-a`'s.
  - `jscm-a` (`build.sh <machine> macros`): `jsm`. The feature changes
    `jsonschema` itself (its runtime helpers made public, its runtime
    compile path moved; `bench/README.md`), which is why the decision of
    2026-11-04 keeps `jsm` in a binary of its own and round 3 took its
    ratio across binaries; its `js` is not the yardstick's and is not
    read.
- **As a user builds it** (an unscored column from 10.1 on, Zen 3's d16
  session): the generated modules in a crate of their own, built with
  Cargo's default release profile (sixteen code-generation units, and
  `lto = false`, which is thin LTO across the crate's own units and none
  across crates [24]) against json-schema-check as a dependency, the
  interpreter beside them built the same way, both timed. The harness's
  profile is fat LTO with one code-generation unit (`bench/Cargo.toml`),
  which inlines the runtime's helpers into generated code (`num::cmp`
  and `equal` are not `#[inline]`); a user's build does not, and part of
  the gain may live there.
- **The harness's side** (10.6; `bench/README.md`, "The generated
  validators"): `cg-sets harness` writes the generated module of every
  distinct schema of the sets with json-schema-check's generator;
  `check` compares `jscg`'s verdicts and whole reports, under every
  option, with `jsc`'s on every case of both sets, and fails on a
  difference; a case where they differ is a correctness finding (goal
  5), never a row.
- **Phases:** parse (smalti-json's for `jscg` and `jsc`, serde_json's for
  `jsm` and `js`; reported), validate and total (scored), and compile
  (`Validator::new()` against `Schema::compile` and `jsonschema`'s
  validator; `jsm` has none; verdict first, the runtime schema's first
  build reported apart; reported). Both of `jscg`'s fill statics,
  so a process has one cold sample of each, beside medians of many.
- **Modes:** the verdict (`is_valid` on every side) and every error
  (`validate`; `iter_errors` consumed), verdict first timed as it runs
  (the generated verdict, then the interpreter for an invalid instance).
- **Build cost and code size** (reported beside every table, unscored):
  per schema, the generator's time, the generated lines and functions
  and the largest function, the compiler's time and peak memory on the
  generated module alone (the user's release and debug profiles, the
  pinned rustc) and its `.text`, with the `.text` of each op kind's code
  (from each function's size and its lines by op kind); for `jsm`, the
  compiler's time on its module.

### Sets and machines

- **The sets as they stand:** the tuning and held-out sets, every case
  of both, by the same rules (the case's draft on every side, `format`
  not asserted, no retrieval). The held-out set is measured and checked,
  never tuned on or profiled for leads.
- **`jsm`'s coverage:** `jsc-bench gen` writes one macro per distinct
  schema and has no list of exclusions, so one schema the macro refuses
  fails the whole build. 10.1 finds which schemas it refuses (a check
  build, `cargo check --features macros`, which expands every macro) and
  gives `gen` the list; a case `jsm` cannot build or disagrees on loses
  its `jsm` rows only. Found in 10.1: the macro refuses none of the 535
  schemas (the check build took 3 minutes and 11.7 GB on Zen 3), so the
  list is empty.
- **Machines:** Zen 3 and the A73, d16 and f64 on each; the A53 (and
  Zen 3's l64 and the default build) in the table before publication
  alone (open question 41).
- **Builds:** native on each machine, as the decision of 2026-11-04 has
  the harness built. If one binary with every case cannot be built on
  the N2 (its memory is the likely limit, with about 17 MB of schemas
  generated twice, for `jscg` and for `jsm`, under fat LTO and one
  code-generation unit), the cases are split among several native
  binaries, each with the sides it needs. A schema whose generated code
  the N2 cannot compile even alone is open question 42. Measured in
  10.1: the `jscg` binary with every case needs 9.9 GB to build in the
  N2's form (8.1 GB on Zen 3), against the N2's 3.6 GB, and `jsm`'s
  check build alone 11.7 GB; the probe's binary, 12 schemas, needed
  1.9 GB natively. Open question 42's answer (Decisions, 2026-12-17)
  builds the N2's binaries on Zen 3 in the form that is the N2's own
  build, which the probe confirmed for the default, the `jsm` and the
  `jscg` builds.
  Built in 10.6 with every schema: `jscg-a` at 7.4 GB on
  Zen 3 and 8.7 GB in the N2's form, `jscm-a` at 20.5 GB. The N2
  cannot build these itself; what stands in for it is in round 76: a
  `codegen` build of 46 cases (45 schemas) made on the N2 is Zen 3's in
  every loaded section in d16 and the same file in f64, and the generator
  run on the N2 writes the same 535 modules.
- **Locks:** each machine's lock around every timed process and every
  build or check a timed session could overlap, as for the runtime.

### The protocol

The least that meets "Before believing a benchmark" (`AGENTS.md`):
- **medians:** three interleaved runs, the order of the binaries and
  sides reversed on even runs, each run's median per-iteration time, a
  row the median of its runs;
- **two layouts on both cores** (d16 and f64): two builds' code is
  compared, and on the A73 the runtime's verdict moved from 1.050 of
  `jsonschema`'s in d16 to 0.980 in f64 in round 66, so one layout
  cannot decide;
- **sessions compared only with sessions of the same knobs**;
- **counters before explanations:** the probe counts the interpreter's
  own work before any code is written;
- **noise:** a goal table reports and does not judge; the A/A spreads and
  placement A/As a judged change needs are measured when tuning starts
  (10.8), on the product's binaries, as the runtime's were with its
  first goal table. **Measured in round 78** (`bench/noise/jscg/`,
  `bench/README.md`): A/A spreads for each core and layout a change is
  judged in, placement noise from six pads (`bench/jscg_pad.sh`);
- **a change to the generator** is judged by `jscg`'s own time, since `jsm`'s
  binary is the same before and after it and divides out (Decision
  2026-12-20, `PLAN.md`; `tables judge --jscg`).

Development (10.2 to 10.6) is untimed: each step is gated by
correctness, and by the byte-identical gate wherever it touches the
runtime's source (Decisions, 2026-12-17). The timed points are three:
the probe (10.1), the first goal table (10.7) and a table before
publication (10.9), each a round of `METRICS.md`. 10.1b's counts and
builds are untimed; its timed part, a continuation of 10.1 on its cases
and protocol, ran by the answer to open question 44.

**Machine time, estimated** from round 66's sessions (per side and run,
about 2.8 minutes for every row of both sets and 1.8 for the scored rows
on Zen 3 in d16, 4.0 and 2.6 on the A73): a goal table's d16 sessions
time every row of the five sides (`jscg`, the control, `jsc`, `js`,
`jsm`), its f64 sessions the scored rows of four (the control left out
once d16 has read it), and Zen 3's d16 session the user-build column's
scored rows as well. About 42 + 22 + 11 minutes on Zen 3 and 60 + 31 on
the A73: about 1 h 15 min and 1 h 30 min, against round 66's 3 h 48 min
on Zen 3 and 7 h 39 min on the N2. The probe's sessions time its cases
alone: minutes. Revised in 10.6, from the rows
a side has (`jscg` and `jsm` five timed ones a case, the others six) at round
66's 40 ms a row on Zen 3 and 57 ms on the A73, which the sessions that tried
the chain bear out (41, and 54 of processor time): about 50 + 23 minutes on Zen 3 and 56 + 32 on the
A73. Measured in 10.7: 50 + 22 and 50 + 24.

### A goal table

On each core and layout, for the tuning set and the held-out set:

| core | set | validate, verdict | validate, errors | total, verdict | total, errors | distance to parity |
|---|---|---:|---:|---:|---:|---:|
| Zen 3 | tuning: `jscg` over the yardstick | -- | -- | -- | -- | -- |
| | tuning: `jscg` over `js` | -- | -- | -- | -- | -- |
| | tuning: `jsm` over `js` | -- | -- | -- | -- | -- |
| | tuning: `jscg`'s own time over `jsc`'s | -- | -- | -- | -- | |
| | tuning: the control, `jsc` in `jscg-a` over `jsc` in `jsco-a` | -- | -- | -- | -- | |
| | held out: the same | -- | -- | -- | -- | -- |
| A73 | as Zen 3 | | | | | |

The first one is in `METRICS.md`, round 77.

Each cell the geometric mean over the set's cases, the keyword micro
cases one cell (their mean `log r`), the distance to parity the score's
sum of `log r`; then, as round 66 reads the runtime: by group (keyword
cases, error cases, built in code, OpenAPI, whole schemas,
SchemaStore's valid and invalid instances), by mode against the
yardstick, f64 beside d16, the cases faster than each other side, the
largest `r`; the user-build column; the parse and compile rows; build
cost and code size (the generator's and the compiler's time, lines and
`.text` per schema: the median, the 90th percentile and the largest; the
same for `jsm`'s modules); the cases each side could not build.

## Steps

Each step is a commit (or a branch of commits) with its checks; a step
that measures is also a round of `METRICS.md`. Effort is the reasoning
level the step needs (`AGENTS.md`, "Effort levels"; high is the floor;
xhigh for performance judgement and for public claims). The Sequence
table in `PLAN.md` carries them as rows 10.0 to 10.9, with 10.1b.

| # | Work | Machine | Needs the maintainer | After | Effort |
|---|---|---|---|---|---|
| 10.0 | This plan | PC, untimed | open questions 38 to 42 | -- | xhigh |
| 10.1 | The probe: the interpreter's own work counted; the programs counted; `jsm`'s coverage found and `jsm` built for the probe's cases; a throwaway verdict emitter's code for the probe's cases timed beside `jsc`, `js` and `jsm`, d16 and f64 on both cores, with the user-build column | both | the go after it, whatever it reads | 10.0 merged | xhigh |
| 10.1b | The design probe, on the throwaway branch: the choices of the design review counted (names per object, callers and the largest function by budget, `.text` per op kind, cycles and `h`, the depth flag's cost) and built (the five largest modules whole and in parts, release and debug; the stack at the bound by budget); `jscg` against `jsm` counted; timed: two attribute policies by the object forms on the probe's cases. **Done** (round 68): the rule takes `pt`, the maintainer's decision `b2` | Zen 3; both for the timed part | open question 44, for its timed part | the go after 10.1 | xhigh |
| 10.2 | The runtime's part: `src/codegen/`'s skeleton, the support module and its fingerprint, the `Send` and `Sync` assertion, `--emit-rust` and `--base-uri`; the runtime's binaries unchanged (Zen 3's d16 build a canary while developing, the full gate on the branch's head at the merge) | PC (the N2 for the gate's builds) | open questions 38 to 40 | 10.1b | high |
| 10.3 | The generator for the verdict, with its analyses (the depth checked at the functions on a cycle and the runtime near the bound, records, sharing, the inlining plan, the object forms, the parts); the suite through generated code; the near-bound and size-growth tests; the stack gate; the instance mutation check; the size and build gate on both sets; **done** (round 70, closed by round 71's long run) | PC | -- | 10.2 | high |
| 10.4 | Verdict first: `validate` and `validate_with` (the carried documents, the statics); the golden hashes and the standard output through generated code; **done** (round 74) | PC | -- | 10.3, closed by 10.5's long run | high |
| 10.5 | The differential of generated code against the interpreter, committed, with controls; beside 10.3, its long run closing 10.3; **done** (round 71) | PC | -- | 10.2, beside 10.3 | high |
| 10.5b | The generator split into deciding (program to tree) and printing (tree to Rust), the output unchanged byte for byte; names, numbers and strings printed read again and compared with the tree; the tree evaluated as the differential's third side; **done** (round 72) | PC | a rule of the decision of 2026-12-18 broken | 10.5 | xhigh |
| 10.5c | The printed forms Verus refuses, or takes and knows nothing of, written as it takes them, one a commit, the machine code compared first; **done** (round 73) | PC | a form that costs speed | 10.5b | high |
| 10.5d | Member arms that become equal once functions are shared merged again (round 73, "A lead"); counted over both sets as round 73 counted a form, kept if no worse; the trees' test, the differential, the 16-build gate; **done** (`METRICS.md`, round 75): 15% of the arms, not 73%; 4% fewer lines, the largest function 20.2 KB where it was 39.7; 0.4% fewer instructions in the mean, single schemas from -19% to +16% by the inlining plan | PC | a form that costs speed | 10.4 | high |
| 10.6 | The harness's side (`jscg-a`), `check` on both sets on both machines; each schema's build cost and code size recorded; **done** (`METRICS.md`, round 76) | both, untimed but the build times | -- | 10.4, 10.5d | high |
| 10.7 | The product's first goal table; **done** (`METRICS.md`, round 77) | both | -- | 10.6; open question 41 | xhigh |
| 10.8 | Tuning, one lead at a time, where the table and a profile point: 10.7's leads in their order, and no more than those; **done** (`METRICS.md`, rounds 78 to 83): two of its first four rounds merged, and the fifth's last form | both | new `unsafe`, floor breaks, API changes | 10.7 | xhigh |
| 10.9 | Publication, with stage 9: users' documentation (the stack at the bound, a package of its own for optimised debug builds, the oldest rustc), the table before publication, the terms of generated code | both | all of it | 10.7; stage 9 | xhigh |

**10.1, the probe** (confirms or refutes the gain before the generator
is built). In order, each read before the next:
1. **Counted, untimed:** the share of json-schema-check's validate time
   spent in the interpreter's own work (the call's entry, the frames and
   small subschemas, `op`'s dispatch, the passes' bookkeeping and the
   name lookups) against the keywords' work and smalti-json's access, on
   the tuning set, verdict and every error, Zen 3 and the A73, by round
   31's profile method (perf) with the heads of the functions added
   since. Round 31 put the entry, frames, small subschemas and dispatch
   at 38% of the verdict's time over all cases (37% on SchemaStore, 44%
   on the keyword cases) and the name lookups at 8%; rounds 32 to 65
   removed much of it. **Stop rule:** if the interpreter's own work is
   under a tenth of SchemaStore's valid instances' verdict on Zen 3, the
   probe stops there, the result is recorded as a negative one, and the
   maintainer decides what follows.
2. **Counted, untimed:** every schema of both sets compiled, and its
   program's subschemas, ops, cycles, longest path and the objects' name
   counts (past 8, past 64) written down, from which the generated
   code's size and the N2's build are projected.
3. **`jsm`'s coverage:** a check build of every schema of both sets
   (`cargo check --features macros`) finds the schemas `jsonschema`'s
   macro refuses, and `jsc-bench gen` is given that list; then `jsm` is
   built for the probe's cases alone, its build time and memory
   recorded.
4. **The throwaway emitter:** the probe's code is written by a verdict
   emitter by this plan's scheme, never merged and not kept (whole
   schemas cannot be written by hand), which records its lines per op
   for the size estimate.
5. **The probe, timed:** one session per core and layout (d16 and f64 on
   Zen 3 and the A73), three runs, every row of the probe's cases:
   `jscg` and the control (`jscg-a`), `jsc` and `js` (`jsco-a`), `jsm`
   (`jscm-a`, the probe's build); the user-build column in Zen 3's d16
   session; both modes, every error verdict first as it would run. **The
   probe set**, fixed after step 2 and before any timing: the keyword
   cases `minimum`, `properties`, `required`, `any_of`, `ref` and
   `pattern` (valid and invalid), `gen/unevaluated_properties`,
   `whole/geojson`, the SchemaStore schemas of the tuning set at the
   median, the 75th and the 90th percentile of compiled program size by
   step 2's count, and one with an object of more than 64 names (the
   hashed lookup).

   **The readings**, fixed before timing, on `jscg`'s own validate time
   over `jsco-a`'s `jsc` for the verdict, the geometric mean:
   *confirmed* if at most 0.8 over the probe's other cases and at most
   0.6 over its keyword cases, in both layouts of both cores; *refuted*
   if above 0.9 over its other cases in both layouts of either core;
   *between* otherwise. The go after the probe is the maintainer's in
   every case, read with the `jsm` rows, the every-error rows, the
   user-build column, the control and the projected size; a refuted
   reading is recorded as a negative result.

   **Done (2026-12-17 and 18; `METRICS.md`, round 67): confirmed.**
   G_other 0.466 to 0.478 and G_kw 0.340 to 0.366 in the four sessions;
   the probe set as fixed (the median, 75th and 90th percentile schemas
   `ss/revola`, `ss/specif-1.0` and `ss/traefik-v3-file-provider`, and
   `ss/eslintrc`, 605 names). Added after the sessions: a mutation
   check of the generated verdict against the runtime's on 444,321
   mutants of both sets' instances, with no disagreement.

**10.1b, the design probe** (added 2026-12-18 after the design review;
after the go, before 10.2; the probe's emitter extended on its throwaway
branch `s10-probe`, never merged; a round of `METRICS.md`). It sizes the
choices the review added before an emitter is written to be kept. In
order, each read before the next:
1. **Counted, untimed,** over both sets: the names per object (a
   histogram) and the members a table would hold as data; the functions
   by their number of callers, and the largest function's size with
   its callees written in, for B of 0, 2, 4 and 8 KB and unbounded; the
   `.text` of each op kind's code, and what gives `ss/vector` 60 bytes
   a line; the cycles' sizes and each member's `h`; the depth flag's two
   channels (a thread-local `Cell`, a `&Cell` beside `d`) in
   instructions on the smallest cyclic cases.
2. **Built, untimed,** on Zen 3 under its lock: the five largest modules
   (26% of all generated lines), each as one module and in parts, in the
   user's release and debug profiles, their compile time and peak
   memory; the stack at the bound for each budget, by the stack bar's
   method.
3. **Counted with perf**, if it is available: `jscg` against `jsm` on
   three cases, to locate the gap of `CODEGEN-LESSONS.md`'s G16.
4. **Timed, if open question 44 allows it:** the probe's 19 cases, one
   session of three interleaved runs per core and layout (Zen 3 and the
   A73, d16 and f64), at most an hour of timing on each machine, its
   readings as the probe's (G_kw and G_other), fixed before timing: the
   attribute policy (the probe's, the budget, the functions on a cycle
   alone) by the object's form (two stages, arms, table). The rule,
   fixed here: of these nine variants the one cheapest to compile is
   taken, unless another is at least 10% better on G_kw or G_other in
   all four sessions.

It sets B, T1, the forms, the size at which a module is cut and the
flag's channel. Without its timed part these are chosen by the counts
and builds (the variant cheapest to compile within the budget), and
their speed is first read in 10.7. What it leaves open goes to 10.8.

**10.1b, done** (`METRICS.md`, round 68; branch `s10-probe-b`,
throwaway). Parts 1 to 3 as above, then part 4, allowed by the answer to
open question 44. Set: the thread-local flag, the cut into parts at
3,000 lines, and T1 = 8 for the forms that use it. Dropped from the
timed part, which compared six variants: the policy with the functions
on a cycle alone `#[inline(never)]`, which cannot meet a budget (Decision
2026-12-18, `METRICS.md`, round 68).
- **The rule's outcome:** C, the cheapest to compile, is `pt`, the
  probe's policy (every frame `#[inline(never)]`, the member function
  copied at its sites) with the table form, at 197.8 CPU seconds on the
  tuning set. No variant was 10% better on G_kw or G_other in all four
  sessions (none in any), so the rule takes `pt`.
- **The default:** `b2`, the budget at 4 KB with two stages, by the
  maintainer's decision of 2026-12-18 (`PLAN.md`), taken after the
  results were seen; it sets the rule's outcome aside and is not its
  result. `b2`'s G_other is 5.1% to 6.7% under `pt`'s in the four
  sessions. Against it: G_other is seven cases; the gain is uneven
  (`whole/geojson` 17% to 26% faster, `ss/traefik-v3-file-provider` 10%
  slower on Zen 3; 2% to 3% on the mean without `whole/geojson`); the
  small cyclic cases where the budget takes more instructions were not
  timed; and it takes 13% more compile time (223.0 CPU seconds) and
  writes 21% more lines, though not more machine code.
- **What could still change it:** `b2` compared with `pt` on the whole
  tuning set, with the product's code, the default going back to `pt` if the
  gain did not hold. It held in 10.7, by counts (2.1% fewer cycles; Decision
  2026-12-20). Before the speeds it weighs how well
  each design suits a proof, from an untimed proof trial of the designs
  on the same object (the maintainer's second decision of 2026-12-18,
  `PLAN.md`).

Found for 10.2 and 10.3: the table's walk needs a bit set past 64 names
to bound every object's pass; writing a deferring pass's member once
costs a call a member (the type split, a lead); the
`unevaluatedProperties` record's drop code (a record of one word, a
lead); `jsm`'s lead is fixed costs a call, interpreter work kept at run
time (the table's lookups, a document built for each key in
`propertyNames`) and the document's traversal on large arrays.

**10.2, the runtime's part.** The generator's module and the support
module (open question 40), the fingerprint, the `Send` and `Sync`
assertion, the command-line options, as new code. **The gate**
(Decisions, 2026-12-17): every harness binary a judged round would time,
built from the commit, has master's `.text`, `.rodata`, `.data` and
`.data.rel.ro` byte for byte; Zen 3's d16 build is compared first, as the
cheapest, then every layout, both compilers and the N2's builds. If one
differs, the commit is judged as any change to the validator. While the
step is developed, Zen 3's d16 build is the canary, compared at each
commit; the full gate runs on the branch's head at the merge. Plus the
merge's checks.

**10.2, done** (`METRICS.md`, round 69). `json_schema_check::codegen`:
`Generator` (`new`, `module`, `dialect`, `emit`) writes, from a registry
and a root, a module whose `Validator` gives the runtime's results, every
one of them (no verdict code yet: 10.3's), from the caller's documents
carried as text and compiled on first need; `codegen::rt`, hidden and
unstable, holds what generated code calls and `FINGERPRINT`, a hash of
the crate's version and of every library source file, which generated
code asserts at compile time (`rt::check`). `Registry` and `Schema` are
asserted `Send` and `Sync`. The command line writes a module with
`--emit-rust[=NAME]`, under `--base-uri` or the schema's own `$id`.
`codegen-tests/` (a package of its own, as `bench/` is) builds six
generated modules with every warning an error and checks each against
the runtime; it joins the merge's checks. The gate holds on all 16
builds, byte for byte, once every function of `src/codegen/` is
`#[inline]`: the first form, plain functions no harness binary calls,
moved the runtime's compile-side functions in Zen 3's d16 build (same
section sizes, 138,695 bytes of `.text` different). A new function in
`src/codegen/` is `#[inline]` (its module documentation), and 10.3's
gate is checked the same way. The fingerprint costs every build of the
library 0.43 s of constant evaluation (3.14 s to 3.57 s in a release
build of the library alone on Zen 3).

**10.3 and 10.4, the generator and `validate`.** The verdict first: every
`Op` and `Kind`, the analyses, the dynamic scope (as open question 43
decides), patterns, constants. The suite test lives in a package of its
own in this repository whose build script runs the generator over every
suite schema (1,148 test schemas, plus the three drafts' metaschemas for
the golden hashes); its build time in release and in debug is recorded,
since it joins the merge's checks. Gates of 10.3: the suite's verdicts
with the skip lists exact; the near-bound tests ("The analyses"); the
size-growth tests ("Code size"); the stack gate; the instance mutation
check (`CODEGEN-LESSONS.md`, G19: every instance of both sets mutated,
the generated verdict against the runtime's), before any timing; and
the size and build gate, moved here from 10.6: every schema of both
sets generated, its largest function within the budget and each unit
within the part size, its module compiled in the user's release and
debug profiles with its time and peak memory recorded, against the
bounds 10.1b sets. 10.3 closes when 10.5's long run has passed. Gates of
10.4: the golden hashes and the standard output through the generated
`validate_with`. Of both: generated code clean under
`#[forbid(unsafe_code)]` and the compiler's default warnings;
deterministic output.

**Built in 10.4** (`METRICS.md`, round 74): `validate` had been the
runtime's for every instance since 10.2; now a valid one is the verdict's.
`codegen-tests/src/report.rs` compares a module's results with the
runtime's, `is_valid`, `validate` and `validate_with` under the four
`Options`, and every test of that package uses it; the differential says
*reports* where the verdicts agree and a report does not.
`tests/reports.rs` is the golden output and the standard output,
`tests/first_use.rs` eight threads at each module's first use,
`pinned/` three modules' source (`JSC_PIN=write` after a change made on
purpose). 65 modules beside those there were, and seven controls more (38
in all).

**10.5, the differential**, beside 10.3, since it needs only the
generator and `is_valid`; its long run closes 10.3, before 10.4. The
scratch differential of stage 6's rounds (random schemas of the three
drafts weighted towards small subschemas, chains of every kind to the
depth bound, the rounds' hand-written cases) ported and committed, with
generated code as the second side, and the near-bound tests on cyclic
schemas and documents with duplicate keys added. Generated code must be
compiled, so its schemas run in batches of a few hundred per build.
**Its budget:** in the merge's checks, a run of fixed seeds of about
2,000 schemas, held under ten minutes in the container (the batch size
set by 10.3's build times); a long run of about 100,000 schemas at this
step and before publication, recorded. Controls: one-line breaks of
the generator (an op's operand off by one, the depth bound's count
changed, a cycle's check dropped, the check's margin removed, an `h`
one short, a dispatch's test dropped, a deferred duplicate dropped),
each to be caught.

**Built in 10.5** (`METRICS.md`, round 71): `codegen-tests/diff/` holds
the inputs, as parts named so that the build script and the test
regenerate the same cases (random schemas, the rounds' 24,730
hand-written cases, the 32 chain patterns far, at the runtime's bound
and at generated code's hand-over, 21 member schemas against duplicate
keys, `tests/edges.rs`' numbers); `codegen-tests/tests/diff.rs` compares
every instance by both parses, and with duplicate keys allowed where it
has them. The merge's checks run 3,844 schemas (the default
design's 2,534, each other design's 262) in two and a half minutes of a
release build and its run; the long run (`tools/cg_diff.sh`, parts in
`JSC_CG_DIFF`) ran 193,894 schemas under the six designs in 3 h 40 min,
without a disagreement. Its first build found three generator faults,
modules that did not build (`i64::MIN` where an `i128` is wanted, an
`enum` value written twice as a pattern, a bound at `i64`'s limit
written as a comparison that always holds), fixed. A fourth, found by a
design review and not by a test, gave wrong verdicts: the generator's
marks around names, taken out of the text at the end, were taken out of
the schema's own strings too; `literal` now escapes them, and the
bidirectional controls rustc refuses, and two parts of the inputs hold
both (`marks`, `marked`). The controls (`tools/cg_controls.sh`): the
seven above and fifteen more, each caught;
an `h` one short only once `tests/near.rs` pinned the level of each
schema's first hand-over, which the margin hides from every verdict.
No fuzzing: json-schema-check has no fuzz crate yet (stage 7).

**Built in 10.5b** (`METRICS.md`, round 72): `emit.rs` became `tree.rs`,
`decide.rs`, `plan.rs`, `trace.rs`, `print.rs` and `read.rs` ("Deciding and
printing"). The output is step 10.5's byte for byte over both sets, the
test package's schemas and some 63,000 generated and hand-written ones, under
the six designs and 18 variants of them. The controls of 10.5 now also
say which check must catch each (29; `tools/cg_controls.sh`).

**Built in 10.5c** (`METRICS.md`, round 73): `print.rs` prints the forms
above; `rt` gained `near`, `take`, `from` and `fewest`; two controls for them
(31 in all; `tools/cg_controls.sh`).

**Built in 10.5d** (`METRICS.md`, round 75): the merge of arms moved from
`decide.rs` into the renaming of calls (`tree.rs`); a near-bound schema whose
two names enter one function at different depths; three controls more (41 in
all).

**10.6, the harness's side.** `jscg-a` in `bench/`, `check` on both sets
on both machines, and every schema's build cost and code size recorded
(the gate is 10.3's); the N2's builds as "Sets and machines" says.
`jsm`'s exclusions: none (10.1).

**Built in 10.6** (`METRICS.md`, round 76): the feature `codegen` of the
harness, `bench/user/` (the user's build), `bench/goal.sh` and `tables goal`
(a goal table's session and its table), `cg-sets harness`. The module's
`.text` by op kind is not taken (round 68 has it for the probe's emitter).

**10.7, the first goal table** by the protocol above, with `jsm` timed on
the regrown sets for the first time (it was last timed in round 4, on
the sets before stage 4c), which the decision of 2026-12-17 asks of the
next goal table.

**Done in 10.7** (`METRICS.md`, round 77): no session had to be repeated; every
figure computed twice; "Gain", below, has the estimates beside what was measured.

**10.8, tuning**, only where the table and a profile point (what 10.1b
left undecided, `b2` against `pt` on the whole tuning set, is settled:
Decision 2026-12-20): each lead a change judged by the runtime's rules (score,
floor, held-out guard, placement, the next compiler), against the
product's yardstick and with its own baseline, noise and placement
files, measured with the first such round. A change to the runtime made
for generated code (a helper made `#[inline]` for a user's build, say)
changes the interpreter's binaries and is judged as a change to them
too.

**The leads, in their order** (10.7, `METRICS.md`, round 77, "Leads for step 10.8,
sized": each counted on the rewritten text of every tuning module; the gain on the
score is worked out from the counts, weighted as the rules weigh the cores, and not
timed):

| round | change | gain, weighted | code and proof | risk |
|---|---|---:|---|---|
| 1, **dropped** (round 78) | Names past eight found by a switch on the name's length, a byte where three or more share it, then `==`, printed into the pass; `rt::Table`'s lookup goes | about +97 | 14% more machine code; a new printed form of a few dozen lines, decided in the tree as data; proved on a sample with nothing assumed, where the table assumes three things | objects of hundreds of names (code size, the instruction cache on the A73, counted there by instructions alone) |
| 2, **merged, a floor break approved** (round 79) | `uniqueItems` by hash and `equal`, without text; a name checked by `propertyNames` as a string, a check for a string alone dropped; `multipleOf`'s divisor prepared, as the interpreter has it | about +45, +34 and +0.1 | no more machine code; three small changes to the support module, one form of check on a string in the tree; the proof loses the document a name and gains that equal values hash alike | numbers equal across smalti-json's three forms must hash alike; small arrays need a path of their own (the sketch lost there) |
| 3, **merged**, reworked once (round 80) | Member functions `#[inline]` where two sites call them, and the buffer of containers put off replaced by a second walk | about +19 | 11% less machine code; one attribute's rule, and the buffer leaves the generator and its proof | single schemas move both ways; the second walk alone loses 1% in instructions |

Together about +205 weighted: by the counts `jscg` would stand at 1.03 and 1.05 of
`jsm` on validation for the verdict (Zen 3, the A73) and 0.77 and 0.79 with every
error, where it stands at 1.28 and 1.31, 0.93 and 0.95.

**Round 1 is done and its lead dropped** (`METRICS.md`, round 78; branch `s10-8a`). Form a, every
switch written into its pass, lost a held-out schema on the A73; form b, an `enum`'s switch out of
line, another on Zen 3 and `ss/devinit`'s two in tuning, where an `enum` is asked many times with other
strings and the jump on the length is mispredicted. One attempt more, `enum`s left to the table, was
allowed as an exception (Decision 2026-12-20, `PLAN.md`) and stopped by its counts: in
`gen/unevaluated_properties` a pass's own switch is mispredicted the same way. The lead stays
dropped. Without it the list is worth about +108.

**For rounds 2 and 3:** the baseline is round 77's generator, for which the product's noise
files were measured, and a judged session times the two `jscg-a` and their pads alone. Round 2 is
three changes to separate keywords: three commits, each counted alone first, timed in one session,
and timed apart only if that session loses. The count is read row by row against the floor before
the freeze, Zen 3's branch misses beside its cycles (G80, G90).

**Round 2 is merged** (`METRICS.md`, round 79; branch `s10-8b`). The three
changes, counted at +93.2 weighted, are judged at +79.1, +75.8 and +59.1 (d16, f64, l64), the
next compiler positive, the A73 and the held-out set without a loss. On Zen 3 the total of
`ss/sarif`'s five valid cases loses 11% to 36% of its own time while their validation takes
0.27: the parse faults in again memory glibc's allocator returned after the validation before,
which with the old code (whose validation allocated) it did not; with glibc kept from
returning memory those totals take 0.54 of the old ones. One rework, aimed at the heap table
past 16 items before that was shown, changed nothing and was reverted untimed. The maintainer
approved the floor break (`PLAN.md`, Decisions, 2026-12-21). Round 3 stands as written: its buffer of containers put off is
an array on the stack, so it takes no allocation out of validation.

**Round 3 is merged** (`METRICS.md`, round 80; branch `s10-8c`), reworked once. Each half
of the lead was a commit of its own, counted alone in both orders and then together, each
read by a rule fixed before the count (the weighted count, and no tuning row more than 5%
slower on Zen 3 with its instructions or branch misses up in both orders, nor 10% on the
A73):
- **Member functions:** every one `#[inline]`, the plan's sizes and what it writes in as before
  (form A, `2959b6c`), counts +23.4 weighted with no row of its own past 5% by that reading.
  Written in by the plan instead, at each site whatever its size, they grew the passes and the
  plan put 722 frames out of line: +8.8, with twelve rows of its own past 5%.
- **The second walk** loses alone (-3.3) and gains nothing on either form (+1.2 and +0.4), with
  30 rows of its own past 5%: each container's slot is looked up again, past eight names in the
  table. The buffer stays, and with it the trial's proof (`CODEGEN-PROOF.md`).
- **The budget at 16 KB,** read again as planned: +7.5 weighted on the text kept, where it was
  +14.9 on the walk's, with two rows of its own past 5% and the plan's largest functions twice
  the bytes. It stays at 4 KB.

**Judged,** form A scores +27.9, +20.1 and +16.4 weighted (d16, f64, l64), but two held-out
cells lose past the guard with its own pad: reject or rework. The rework, once and from the
tuning set alone: form A's count had six rows slower in both orders, at the same instructions,
whose member functions have two sites, so a member function is `#[inline]` at one site whatever
its size and at several only where the plan writes it in (`1393fde`). Counted at +8.2, it is
judged at +13.6, +3.9 and +4.8, the next compiler positive, every loss of own time (three
held-out schemas among them) following the build by the pads. It is merged; what round 3
leaves is that copies of a member function at two sites win on most rows and lose on some.

**Where it stops.** After these three rounds, whatever the distance to `jsm` is then.
A lead whose judged gain is under a third of its count's, or that still breaks the
floor or the held-out guard after one rework, is dropped. One more round is
added only if a profile taken after the third shows something that, counted the
same way, gives +20 weighted or more (about 1% of every row) and asks nothing
new of a proof. **None does** (`METRICS.md`, round 80, "After the round"): the
profile's heads beyond the generator's attributes are smalti-json's member step, the name
table and the patterns, each asking something of another project or of a proof; the two
attribute sketches it points to count +8.1 and +0.1 on Zen 3.
An independent review after it named three leads of the kind the rule admits that no
profile had pointed to; counted (`METRICS.md`, round 81), ideas 1 and 2 weigh +51.0
together, past the bar by their counters, though no form passes the row rule fixed
before that count, which flags rows the change leaves alone as often as the others. A
fourth round of them was run as the maintainer's exception, with idea 1 alone as its one rework
(`PLAN.md`, Decisions, 2026-12-21).

**Round 4 is dropped, and tuning ends** (`METRICS.md`, round 82; Decision 2026-12-22,
`PLAN.md`). The bar was a third of each count, in every scored layout:

| form | counted | judged d16, f64, l64 | held-out cells lost, following the change | tuning cells past the floor, following it |
|---|---:|---:|---:|---:|
| ideas 1 and 2 (`335581d`) | +51.0 | +48.5, +47.4, +34.1 | 7 | 2 |
| idea 1 alone (`a2a94bb`), the rework | +28.5 | +21.8, +28.9, +25.0 | 2 | 0 |

The held-out guard decided: both forms met their bars, took code out (the harness's `.text`
2.2% and 4.7% smaller) and passed every check, and both made a few schemas nobody tuned on 6%
to 12% slower. The held-out set was not opened, so why is not known. No lead is open for
tuning; what the reviews named and nobody counted (the simple pattern shapes written in, a
deferred member's code split by type) stays named where it stands above, and is not planned.

**Round 5, the last, is merged in its last form** (`METRICS.md`, round 83; Decisions 2026-12-22, `PLAN.md`):
round 78's form b on the present generator (form A), and idea 1 on top of it (form B), under
the changed held-out guard. Idea 2 changes none of the 535 modules once form A is in.

| form, against | weighted, d16, f64, l64 | the held-out set, the same | held-out cells under the cap, following the change | tuning cells past the floor, following it |
|---|---:|---:|---:|---:|
| A (`556725d`), master | +108.9, +113.7, +86.4 | +107.5, +109.7, +82.2 | 3 | 5, three outside the approval |
| B (`1159727`), master | +141.8, +146.4, +112.5 | +141.6, +142.9, +106.2 | 3 | 4, all approved |
| B, A | +31.0, +31.1, +23.6 | +31.3, +30.6, +23.0 | 1 | 0 |

The frame merges form B if form A passes too, and form A did not as the approval stood; the
maintainer approved its three cells after the judging, and form B is merged. Under the guard
on every cell both would have been dropped again.

**Not worth a round** (the same section): `b2` against `pt` (counted: `b2` 2.1% ahead,
it stays); asking containers at once (the second largest gain, but five invalid
instances take 3 to 65 times as long); choosing among the designs for each schema (5.6%
at the very most, with no rule for the choice); the budget at 16 KB (+12; a constant,
read again with round 3, which changes what it bounds: +7.5 there, and it stays); the `unevaluated*`
records (+1); generating reports, or programs that read their dynamic scope
(Decisions, 2026-12-20 and 2026-12-18). The document's traversal, 21% of the verdict
on SchemaStore's valid instances, is smalti-json's.

**The `==` chain on the A73** (`4092667`): counted in round 78, both orders, d16 and
f64: 0.9993 and 0.9998 of the `match`'s cycles, so it stays (Decision 2026-12-19).


**10.9, publication** with stage 9, all of it the maintainer's: the
users' documentation, the table before publication (adding the A53, l64
on Zen 3, and the default build), every statement of speed beside
`jsm`'s, and the terms under which generated code may be used (with the
licence, open question 3), the metaschemas' BSD-3-Clause notice kept
where a metaschema is carried in generated code. The documentation
states the stack a thread needs to validate at the depth bound ("The
stack at the bound"; generated code runs on the caller's thread [39]);
that generated code kept in a package of its own can be compiled
optimised in debug builds, which a module of the user's own crate
cannot, Cargo's per-package profiles not reaching it [24]; and the
oldest rustc generated code compiles with (1.80 at least, for
`LazyLock`).

## Size and gain, estimated

### Size

Code lines as `tools/sloc.sh` counts them (no comments, no blank lines,
no tests). Today's `src/` is 7,793 (`validate.rs` 3,099, `program.rs`
1,461).

| part | where | code lines |
|---|---|---:|
| the verdict's emitters | `src/codegen/` | 900 to 1,400 |
| the analyses: depth and cycles, records, sharing, inlining, name tables | `src/codegen/` | 300 to 550 |
| the support module and its fingerprint | `src/codegen/` | 100 to 200 |
| the command-line options and the URI rule | `src/main.rs` | 50 to 100 |
| **in `src/`, verdict first** | | **1,350 to 2,250** (17 to 29% of today's) |
| reports generated as well | `src/codegen/` | 800 to 1,300 more: 2,150 to 3,550 (28 to 46%) |
| the suite, golden and output through generated code | a test package | 300 to 450 |
| the differential, committed | the same package | 700 to 1,100 |
| the harness's side (`jscg-a`, the user-build crate, `jsm`'s exclusions) | `bench/` | 200 to 350 |

The emitters state each op's semantics once, without the interpreter's
placement and dispatch machinery (its windows, pass-ons, narrow and wide
passes, the reporting evaluator's reordering, the kept and checked
copies of its scalar paths), which is much of `validate.rs`; the
analyses are what the review of the code added to the first estimate.
10.1's throwaway emitter records its lines per op, and the estimate is
redone from it. The differential is estimated from the scratch one
(1,582 lines in its main file, its driver and random schemas, with the
rounds' cases in files beside it).

**Redone from 10.1** (`METRICS.md`, round 67): the throwaway emitter is
1,101 code lines (the sharing and the name tables included), its
graph analysis (cycles, the depth bound's reach) 134 and the runtime
module it calls 215: within the rows above (900 to 1,400, 300 to 550,
100 to 200), for an emitter without the dynamic scope read at run time,
the fingerprint, the command line or tests. The estimate stands.
The design review's revision (2026-12-18) adds the inlining plan, the
object forms, the parts and the depth flag to the analyses and the
table walk and small helpers to the support module, and removes the
copy of the interpreter's frameless depth rules; it is expected to stay
within the same rows (a hypothesis, read when 10.3 is done).

### Gain

**The starting estimate** (`ARCHITECTURE.md`, C11): what generation
removes is the interpreter's own work (dispatch, operands read from the
instruction array, indirection to side tables), about 43% of
`evidence-bundle`'s instructions in the prototype of 2026-11-04. Two
things have happened since:
- round 31's profile (Zen 3, the verdict, the mean of the cases'
  fractions) put the call's entry, the frames, the small subschemas and
  `op`'s dispatch at 38% over all cases (37% on SchemaStore, 44% on the
  keyword cases), with the name lookups another 8%;
- rounds 32 to 65 cut json-schema-check's own validate time to 0.69 to
  0.71 of round 31's (round 66), much of it in that work (the verdict's
  frame, sections through a window, the frames of one op, the object
  passes, the call's entry), so that its share now is smaller, and
  smalti-json's document access (24% then) a larger share of what is
  left, which generated code still pays.

**The estimate, labelled as such** (the harness's build; the user-build
column says what a user's build keeps of it):

| | the interpreter, round 66 (`r` against `js`, Zen 3; A73) | generated over the interpreter (own validate time) | generated, `r` against `js` |
|---|---|---:|---:|
| keyword cases, verdict | 1.09; 1.63 | 0.3 to 0.6 | about 0.35 to 0.65; 0.5 to 1.0 |
| SchemaStore, verdict | 0.99; 1.06 | 0.65 to 0.85 | about 0.65 to 0.85; 0.7 to 0.9 |
| whole schemas, verdict | 1.26; 0.94 | 0.65 to 0.85 | about 0.8 to 1.1; 0.6 to 0.8 |
| every error, SchemaStore's valid instances, verdict first | 1.09; 1.07 | 0.5 to 0.75 | about 0.55 to 0.8; 0.55 to 0.8 |
| every error, SchemaStore's invalid instances, verdict first | 0.62; 0.61 | 1.1 to 1.3 | about 0.7 to 0.8; 0.65 to 0.8 |
| every error, the tuning set, reports generated | 0.91; 0.90 | 0.75 to 0.9 | about 0.7 to 0.8 |

The keyword cases gain most because one call's fixed cost sets their
time: round 31 timed `{"minimum":0}` on `1` at 12.9 ns against
`jsonschema`'s 7.2 and `{}` at 5.7, a keyword adding 6 to 7 ns where
`jsonschema`'s adds 0.2 to 0.4; generated code decides such a schema in
a few instructions. Every error, verdict first, gains on valid
instances by the verdict replacing the reporting pass, and loses on
invalid ones by the verdict's partial pass added to it.

**Against `jsm`.** Round 3 (the 91 tuning cases of draft 2020-12 before
stage 4c, 77 of them keyword cases) measured `jsm` at 0.23 of `js`'s
validate time for the verdict and 0.40 with every error on Zen 3 (0.27
and 0.40 on the A73), and at 0.70 to 0.91 of its total on the three
cores. Round 66 has the interpreter at 0.62 to 0.70 of `js`'s total on
the tuning set, smalti-json's parse taking 0.34 of serde_json's time on
SchemaStore; on the keyword cases, whose total the parse's fixed cost
per document sets (2.13 of serde_json's time there), the interpreter's
total is 1.32 to 1.92 of `js`'s (Zen 3). By these figures,
from different sets and rounds, the product would stay behind `jsm` on
validation alone, by a factor of about two to three for the verdict,
lead it in total on SchemaStore's and the whole schemas' documents, and
trail it in total on the keyword cases. 10.1 measures it on the probe's
cases, 10.7 on every case.

**What confirms or refutes it, early and cheaply:** 10.1's count (no new
code, untimed): under a tenth of SchemaStore's valid verdict, the
estimate is refuted for whole schemas and the probe stops (10.1's stop
rule); a quarter or more, and C11's order of magnitude stands. Then the
probe, timed on its cases alone, read against its pre-registered
readings.

**Measured by the probe** (10.1, `METRICS.md`, round 67; its 19 cases,
not the sets). The count: the interpreter's own work at 50.3% of
SchemaStore's valid instances' verdict on Zen 3 (49.6% on the A73), the
narrow heads of round 31 (the entry, frames, small subschemas and
dispatch) 26% over every case (38% in round 31), the passes'
bookkeeping and the name lookups as large again. The timing, generated
over the interpreter's own validate time, against the table above:

| | estimated | measured on the probe's cases (Zen 3 and the A73, d16 and f64) |
|---|---:|---|
| keyword cases, verdict | 0.3 to 0.6 | 0.20 to 0.72 a case, 0.340 to 0.366 their geometric mean |
| SchemaStore, verdict | 0.65 to 0.85 | 0.31 to 0.69 a case (5 cases) |
| whole schemas, verdict | 0.65 to 0.85 | 0.195 to 0.236 (`whole/geojson`) |
| every error, SchemaStore's valid instances, verdict first | 0.5 to 0.75 | 0.26 to 0.52 (4 cases) |
| every error, SchemaStore's invalid instances, verdict first | 1.1 to 1.3 | 1.03 to 1.06 (`ss/revola`); 1.49 to 1.55 on `gen/unevaluated_properties` |

The verdict gains more than estimated; against `js`, the generated
verdict takes 0.34 to 0.54 of its time on the keyword cases and 0.41 to
0.52 on the others, and `jsm` stays ahead on validation alone by 1.28
to 2.04 times by group (estimated: two to three). Built as a user
builds it, the generated verdict keeps most of the gain (0.468 and
0.600 of the counted interpreter's time, against 0.340 and 0.478 in the
harness's build).

**Measured by the first goal table** (10.7, `METRICS.md`, round 77; every case of
the tuning set, d16):

| generated over the interpreter, own validate time | estimated | Zen 3 | A73 |
|---|---:|---:|---:|
| keyword cases, verdict | 0.3 to 0.6 | 0.28 | 0.29 |
| SchemaStore, verdict: valid; invalid | 0.65 to 0.85 | 0.46; 0.39 | 0.48; 0.41 |
| whole schemas, verdict | 0.65 to 0.85 | 0.23 | 0.24 |
| every error, SchemaStore's valid instances | 0.5 to 0.75 | 0.34 | 0.36 |
| every error, SchemaStore's invalid instances | 1.1 to 1.3 | 1.12 | 1.10 |

The gain is larger than estimated but on invalid instances with every error. The
distance to `jsm` for the verdict is 1.3 times, not two to three. The rest of what
was said of `jsm` holds: behind on validation for the verdict, ahead in total on
SchemaStore's and the whole schemas, behind in total on the keyword cases.

**Goal 1, read on that table.** Against `js` and the interpreter it is met in every
mean of both sets. Against the yardstick, `jsm`, it is met in total and, by 5% to
10%, on validation with every error; for the verdict on validation alone it is not.

## Risks

- **The gain is smaller than estimated:** stage 6 removed much of what
  generation removes. 10.1 measures it first, and stops at its count if
  the interpreter's own work is small. Measured: not so on the probe's
  cases (above), nor on the sets (10.7): the gain is larger than estimated.
- **The gain lives in the harness's build:** fat LTO inlines the
  runtime's helpers into generated code, which a user's build does not.
  The user-build column measures it from 10.1 on; making helpers
  `#[inline]` changes the interpreter's binaries and is judged so. Measured in 10.7
  (Zen 3): a user's generated code takes 1.30 times the harness's on validation and
  0.52 of the user's own interpreter's, so most of the gain is kept.
- **Code size and build time:** large schemas give large modules, slow
  to compile and hard on instruction caches; the harness's binaries,
  every schema of both sets generated for `jscg` and for `jsm`, may not
  build natively on the N2. 10.1 projects it, 10.6 measures it, the
  levers above reduce it, the cases split among native binaries, and a
  schema that still cannot be built there is open question 42. Projected
  in 10.1: a harness binary with every schema needs 8 to 10 GB to build,
  beyond the N2's memory, and is built on Zen 3 in the N2's form (open
  question 42's answer). Measured in 10.6: 7.4 to
  8.7 GB and 7 minutes for `jscg`, 20.5 GB and 28 minutes for `jsm`. In a user's build, since 2026-12-18, the
  inlining budget, the parts and the table form bound it, sized in
  10.1b and gated in 10.3 ("Code size").
- **The inlining plan misses its aim:** an `#[inline]` hint LLVM does
  not take, or a budget that loses the speed `jsonschema`'s larger
  functions may owe to their size (`CODEGEN-LESSONS.md`, G16, not
  profiled). 10.1b counted the functions in the binary against the plan
  and timed the policies; 10.8 takes the rest. Counted in 10.1b: the
  hint holds (98.2% of the `#[inline]` frames written in under fat LTO,
  94.5% in a user's build); a budget does not bound the largest
  function, a wide object's own pass ("From the instruction set");
  `jsonschema`'s lead, profiled, lies in fixed costs a call, work kept
  at run time and the document's traversal (G16), more than in its
  functions' size.
- **`jsm`'s coverage:** an unknown share of the regrown sets may be
  refused by `jsonschema`'s macro; 10.1 finds it before anything is
  timed. Found: none.
- **The verdict's exactness** where the interpreter's rules are subtle:
  the depth bound below a cycle (the runtime's near it, exact given the
  interpreter's order of evaluation), records for `unevaluated*` given
  per call, deferred members with duplicate keys, the dispatches; each
  has its tests and controls in 10.3 and 10.5.
- **The stack at the bound:** gated in 10.3 against the interpreter's
  deepest mode, which itself needs more than a spawned thread's default
  stack; stated for users in 10.9. Measured in 10.1b: within the bar at
  every budget on the stack set ("The analyses").
- **An instance that writes a key twice has two verdicts in the runtime**
  where an `if` is decided by a tag: `is_valid` reads the tag's first member,
  `validate_with` with annotations every one (round 74). Generated code gives
  each as the runtime does. No instance `registry::parse` accepts is one; the
  API's documentation says so from 10.9 on (`PLAN.md`, Decisions,
  2026-12-19).
- **Verdict first's cost** on invalid instances with every error: read
  in 10.1's every-error rows, before the go: 0.99 to 1.08 of the
  interpreter's time on the keyword cases and `ss/revola`, 1.32 to 1.35
  on `kw/pattern/invalid` and 1.49 to 1.55 on
  `gen/unevaluated_properties`.
- **Drift:** every change to the instruction set must change the
  generator; the match over every kind fails to compile otherwise, and
  the merge's checks run the suite through generated code.
- **The merge's checks grow** by the generated suite's build and the
  differential's budget: recorded in 10.3 and 10.5, and if long, run
  where a change touches the compile, the program, the evaluator, the
  output or the generator.
