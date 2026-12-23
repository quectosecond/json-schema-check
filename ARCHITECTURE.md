# Architecture

The architecture study (`PLAN.md`, stage 4; Decision 2026-11-04,
"Architecture before tuning"): why the current design is slow, how the
yardstick and other fast validators are built, the candidate designs
with their evidence and costs, and a recommendation. **The maintainer
chose the recommended design, C1, on 2026-11-04** (`PLAN.md`, Decisions;
stage 4b builds it step by step; its first six steps are merged,
`METRICS.md` round 4). The measurements are in `METRICS.md`
(round 2), and the profiles and figures below are the tree's, as
measured then. The prototypes are on study branches, not on master:
`study-harness` (the profiling and session scripts), `study-lean`,
`study-flat` and `study-flat2`.

## In short

- **Most of today's gap is work done and thrown away, not the shape of
  the design.** The current evaluator builds error messages, paths and
  annotation records on the verdict path, allocates on every call, and
  evaluates every `anyOf` branch; removing that, with the design
  unchanged (C0), takes validation on the verdict path from 12.7x
  `jsonschema`'s time to 4.0x on the keyword cases and from 9.1x to 3.7x
  on the other cases (geometric means, Zen 3).
- **An instruction array (C1) gains a further 13 to 25% on the verdict
  path and up to 21% with every error**, and is the better host for
  what closes the rest: one pass over an object's members against a
  name table, instructions specialised for common shapes, cheap checks
  first. Its first specialisations (C1+) gave another 7 to 12%, and a
  generated benchmark became faster than `jsonschema`.
- **With the parse included, json-schema-check is already faster than
  `jsonschema` on most whole schemas.** smalti-json parses documents of
  a few hundred bytes and more two to three times faster than
  serde_json, and parse is most of a validator's total: in verdict
  mode the flat variants' `total` is 0.79 to 0.86x `jsonschema`'s on
  the 14 cases other than the keyword micro-benchmarks (with every
  error, 1.21 to 1.34x). On the 77 keyword cases a
  document's fixed parse cost (about 87 ns, against serde_json's 14 ns)
  keeps `total` at about 2.5x.
- **What remains, by profile:** the regex engine (regex-lite has no
  literal prefilter and no DFA: about half of what is left on the
  `k2f-nodes` schema), a fixed cost per validation call of about 15 ns,
  the error objects in error mode, key comparison, `oneOf` without a
  discriminator, and compilation, which re-parses and re-indexes the
  bundled metaschemas on every compile (73 us against 2 to 5 us).
- **Recommendation**, chosen by the maintainer (2026-11-04): the
  instruction array (C1) as the validator's core, with the specialisations measured
  (C1+), then literal patterns and a faster safe engine (C7), a
  discriminator (C9), cheaper key comparison (C5) and shared metaschemas
  (C12); not validation without a document (C10); code generation (C11)
  as a possible second product later. Every candidate is safe Rust with
  no new dependency, and every one takes draft-07 and 2019-09 through
  one compile-time front end at about 5 to 6% of the design's size.

## Method

- **Scope.** Draft 2020-12, the tuning set only (`bench/sets/tuning.txt`,
  91 cases: 77 keyword micro-benchmarks and 14 others, the error cases,
  two generated schemas, OpenAPI 3.1 and five SchemaStore schemas). The
  held-out set is never profiled for leads nor used to choose between
  variants (`AGENTS.md`), and it was not run.
- **Machine.** Zen 3 (Ryzen 9 5950X), core 4, in the maintainer's
  container, the machine's timing lock taken around every timed or
  profiled process and every heavy build. The N2 was not used.
- **Profiles** by callgrind, because `perf` cannot run on this machine
  (`kernel.perf_event_paranoid` is 3); instruction counts attribute
  work, they do not time it ("Where the time goes").
- **Timings** by round 1's protocol (`bench/README.md`): the variants'
  binaries and `jsonschema` interleaved in one session, the order
  reversed on even runs, under two code layouts (d16, five runs; f64,
  three runs), pooled as the median of each row's run medians.
- **Builds.** smalti-json's default build (no `--cfg`), as in round 1.
  The counted build is the opt-in one (Decision 2026-11-04, `PLAN.md`);
  the validate rows do not depend on the parse, and the parse and total
  rows were not measured on it here.
- **Sources read**: `jsonschema` 0.60.2 and the crates it is built with,
  as the harness builds them; the prior art at the versions named in its
  section. Downloads were made on the host and read as data; no
  downloaded code was built or run.
- **The other drafts** (draft-07 and 2019-09, Decision 2026-11-04) are a
  requirement every candidate is checked against; none was implemented.

## Where the time goes today

**How it was measured.** `perf` is not usable on the measuring machine
(`kernel.perf_event_paranoid` is 3, which denies unprivileged counters;
it was left as it is), so the attribution is by valgrind's callgrind,
which counts instructions function by function. `bench/prof.sh` runs
one phase of one tuning-set case in a loop (`jsc-bench prof`) and counts
that loop alone; `bench/prof-classify.sh` files each function's own
instructions under the kind of work: allocation (`malloc`, `free`, `Vec`
growth), formatting, hashing, the regex engine, numbers, equality,
smalti-json's code, the validator's evaluator and compiler. Instructions
are not time, and smalti-json's record shows that reasoning from them
misleads; here they say what work is done, and the timed sessions say
what it costs (METRICS round 2). The profiling build is the timing
builds' profile for generic x86-64: valgrind cannot decode every
instruction that `-C target-cpu=native` emits in `jsonschema`'s tree.

Instructions per instance set (all of a case's instances once), the
current design (`jsc`) against `jsonschema`'s defaults (`js`); the
groups are the current design's, those of 3% and more:

| case | phase | `jsc` | `js` | ratio | where `jsc`'s instructions go |
|---|---|---:|---:|---:|---|
| `minimum` valid | verdict | 712 | 147 | 4.8 | evaluator 67%, allocation 19%, numbers 8% |
| `minimum` invalid | verdict | 3,333 | 147 | 22.7 | allocation 53%, evaluator 19%, formatting 17% |
| `enum` invalid (2) | verdict | 8,240 | 288 | 28.6 | allocation 29%, smalti-json's writer 23%, evaluator 18%, formatting 9% |
| `anyOf` valid | verdict | 4,805 | 185 | 26.0 | allocation 38%, evaluator 31%, formatting 12% |
| `properties` valid | verdict | 2,007 | 267 | 7.5 | evaluator 44%, allocation 35%, hashing 10% |
| `required` valid | verdict | 734 | 203 | 3.6 | evaluator 61%, allocation 19%, smalti-json 18% |
| `pattern` valid | verdict | 2,992 | 601 | 5.0 | regex 61%, pattern wrapper 17%, evaluator 12% |
| `multipleOf` 2.5 (2) | verdict | 11,097 | 2,070 | 5.4 | numbers 33%, allocation 27%, formatting 21% |
| `uniqueItems` valid | verdict | 12,757 | 4,716 | 2.7 | equality 41%, smalti-json 35%, numbers 8% |
| `propertyNames` valid | verdict | 2,312 | 421 | 5.5 | evaluator 39%, smalti-json 31% (a document per key), allocation 24% |
| `gen/unevaluated_items` | verdict | 48,567 | 4,582 | 10.6 | evaluator 37%, allocation 23%, formatting 15% |
| `ss/k2f-nodes` valid | verdict | 156,324 | 9,229 | 16.9 | evaluator 25%, regex 20%, allocation 17%, smalti-json 12%, hashing 5% |
| `oas31/petstore` | verdict | 646,161 | 143,333 | 4.5 | evaluator 36%, regex 17%, allocation 13%, smalti-json 9%, hashing 6% |
| `ss/evidence-bundle` valid | verdict | 1,307,952 | 177,916 | 7.4 | evaluator 39%, hashing 22%, allocation 11%, smalti-json 7%, formatting 6% |
| `anyOf` invalid | errors | 21,974 | 2,914 | 7.5 | allocation 42%, formatting 18%, evaluator 13% |
| `oas31/petstore` | errors | 646,043 | 187,307 | 3.4 | as its verdict row |
| `minimum` | compile | 1,110,668 | 28,353 | 39.2 | the registry index walk 74%, parsing the metaschemas 20% (inclusive) |
| one number | parse | 967 | 197 | 4.9 | smalti-json 64%, allocation 22% |
| one number, reused document | parse | 593 | -- | -- | smalti-json 87% |
| `ss/evidence-bundle` (26 KB) | parse | 350,003 | 973,353 | 0.36 | smalti-json 81%, `memcpy` 15% |
| the same, reused document | parse | 307,724 | -- | -- | smalti-json 87% |

**What the profiles say about the current design.**
1. **The verdict path does the error path's work and throws it away.**
   `is_valid` runs the full evaluator muted: a failing keyword formats
   its message before `fail` discards it, `Output` and a generic error
   are built, and every `allOf`/`anyOf`/`prefixItems` index is turned
   into a `String` for a path nobody reads. So an invalid instance
   costs several times a valid one (`minimum`: 3,333 against 712
   instructions); allocation and formatting are 70% of `minimum`
   invalid.
2. **Allocation on every call.** The dynamic-scope stack grows on the
   first subschema of every validation (a `malloc` and a `free` per
   call), annotation records allocate on the first evaluated member,
   and objects with more than one lookup build a `HashSet` of their
   keys. Allocation is 19% of even `minimum` valid.
3. **`anyOf` evaluates every branch** (and `contains` every item) even
   when nothing reads the other branches' annotations; on `anyOf` valid
   the second, failing branch formats a message.
4. **Hashing with SipHash.** `properties` is a `HashMap<String, _>` with
   std's DoS-resistant hasher, and `required` builds a hash set for
   larger objects: 22% of `evidence-bundle`'s instructions.
5. **The regex engine.** regex-lite has no literal prefilter: 61% of
   `pattern` valid, 20% of `k2f-nodes` (two patterns), 17% of the
   OpenAPI document.
6. **Numbers** go through `Num::of` (several accessor calls) per
   keyword, and a non-integer `multipleOf` through a decimal with
   heap-allocated digits.
7. **Compiling** walks every registry document, the nine bundled
   metaschemas included, on every compile, after parsing them again.
8. **The parse's fixed cost.** A one-number document costs about five
   times serde_json's instructions; parsing into a reused document
   removes the allocation (about two fifths of the instructions) but not the
   rest, which is spread over the parse's setup, the copy of the input
   with its UTF-8 check, the number reader and the duplicate-key check.
   On a 26 KB document smalti-json does a third of serde_json's work.

## How `jsonschema` 0.60.2 works

Read from the pinned crate's source (`jsonschema` 0.60.2 with
`jsonschema-value`, `jsonschema-regex` and `referencing` 0.60.2, as
`bench/Cargo.lock` builds them); file and line references are to those
crates. What follows is what the code says; where it is an inference
it says so.

**The build measured.** Default features off, so serde_json's `Map` is
a `BTreeMap` (no `preserve_order`; `indexmap` is not in the lockfile)
and numbers are `u64`/`i64`/`f64` (no `arbitrary_precision`). The
validator is generic over the document type (`jsonschema-value`'s `Json`
trait) and is monomorphised for `serde_json::Value`.

**A tree of boxed keyword validators.** A compiled schema is a tree of
`SchemaNode`s (an `Arc` to the node's validators, its location, its
URI; `node.rs:30-34`). A node's keywords are one `Box<dyn Validate>`
each, kept in a dense array with their error-only data (locations,
URIs) in a separate array, "so `is_valid` walks densely packed
validators" (`node.rs:145-185`); a lone keyword is stored inline. The
keywords of a node are **sorted by a fixed cost order** at compile time
(`type` first, then `const`/`enum`, numeric bounds, sizes, `required`,
patterns, `uniqueItems`, the applicators, `unevaluated*`, `$ref` last;
`keywords/mod.rs:201-280`), so that `is_valid` fails on cheap keywords
first. Dispatch is one virtual call per keyword; inside a keyword,
generics fix the limit type, the map type and the regex type.

**Many specialised validators, chosen at compile time.** About forty
shapes, each with its own validator (`keywords/*.rs`): per-type `type`
validators and a bitset for several types; `enum` as a single value,
up to ten strings compared by a "KeyHead" (length and the first and
last eight bytes as words), a hash set past ten strings, a sorted
integer list searched by binary search, or a type-filtered list;
`const` per type; `required` with one, two, three or more names;
`additionalProperties` in ten variants (with or without `properties`,
`patternProperties`, `required`); `properties` as a list under 15
names and a hash map from 15; fused `properties` + two `required`;
`type: array` + `items` + `minItems`/`maxItems` as one array pass with
the item type checked inline; `minLength` + `maxLength` counting once;
an `anyOf`/`oneOf` discriminator when every branch pins one property to
a constant. `$ref` targets are compiled eagerly and shared (`Arc`),
with weak back-edges for cycles (`compiler.rs`, `node.rs:74-85`).

**`is_valid` is its own path.** `Validator::is_valid` allocates
nothing, keeps no location and stops at the first failure
(`validator.rs:670-682`). The error paths (`validate`, `iter_errors`)
run a leaf keyword's `is_valid` first and build an error only when it
fails (`node.rs:858, 900`); instance locations are a linked list on the
stack, turned into a string only for an error (`paths.rs:33-150`);
keyword locations are precomputed at compile time as shared strings.
`iter_errors` collects into a `Vec` and boxes an iterator over it.

**No annotations outside `evaluate`.** `unevaluatedProperties` and
`unevaluatedItems` do not collect annotations: at compile time each
builds a tree of what its sibling and in-place keywords can evaluate;
when that set is static (only `properties`, `patternProperties`,
`additionalProperties`, `allOf` and `$ref`), one pass over the members
decides it (`unevaluated_properties.rs:203-242, 976-992`). Otherwise it
allocates a hash set (or a `Vec<bool>` for items) per call and marks
members by re-running the `allOf`/`anyOf`/`oneOf`/`if` branches'
`is_valid` (`:270-390`), work those keywords have already done.

**`$dynamicRef` is resolved at compile time.** A subschema reached
under different dynamic scopes is compiled once per scope (nodes are
cached by URI and dynamic scope, `compiler.rs:136-182`), so at run time
a `$dynamicRef` costs what a `$ref` costs and there is no scope stack.

**Key lookup.** On a `BTreeMap` a lookup is a search with a `memcmp` per
probe; the code prices it at "about two keys of a members pass"
(`jsonschema-value` `serde_json.rs:18-19`) and, for `properties` and
`required`, walks whichever side is smaller: the instance's members
(each matched against the schema's list by KeyHead) or the schema's
names (each looked up). Hash maps use `ahash`.

**Numbers.** Limits are typed at compile time (`u64`, `i64` or `f64`,
`minmax.rs:397-439`) and compared exactly across types with the
`num-cmp` crate. `multipleOf` with an integer divisor uses integer `%`;
with a fractional one, both numbers' shortest decimal spellings as an
`i128` mantissa and an exponent, then an exact `%`, with a big-fraction
fallback only on overflow (`jsonschema-value` `numeric.rs:114-262`).
`type: integer` accepts any float with no fractional part.

**Strings and patterns.** Before any regex, a pattern is analysed into
an exact match (`^lit$`), a prefix (`^lit`), an alternation of
literals (`^(a|b)$`) or "no whitespace" (`^\S*$`), checked without a
regex engine (`jsonschema-regex` `lib.rs:386-458`); the rest go to
`fancy-regex` (defaults) or `regex`. String length is
`bytecount::num_chars` (SIMD, with `unsafe`).

**Compilation.** The metaschemas are parsed once into statics, and the
2020-12 meta-validator is built once (`LazyLock`, `lib.rs:2135-2218`;
`referencing` `meta.rs:9-18`). Each build still checks the schema
against it, builds a registry by crawling the schema, parses the base
URI about four times (inferred from the call chain), and allocates a
shared string per keyword location. That is its 2 to 5 microseconds
for a one-keyword schema; the split is not measured.

**Code generation.** The `macros` feature (not built here) generates
straight-line Rust for a schema known at build time, which its README
calls "roughly 2.3-10x faster than the runtime validator across our
benchmark schemas" (`README.md:115`); the generated code calls the
same helpers (numeric comparison, equality, `uniqueItems`, regexes).

**What carries over to a flat arena.** Independent of the document:
the cost order, the separate verdict path, lazy locations, typed
limits, decimal `multipleOf`, pattern analysis, `enum`/`const` by
type, compile-time `$dynamicRef`, static metaschemas. Tied to
serde_json: the "walk the smaller side" policy, which exists because a
`BTreeMap` lookup is cheaper than a pass; on smalti-json's arena `get`
is itself a pass over the members, so every per-name lookup is a pass
and one pass per object that decides every object keyword is the
arena's policy.

## Prior art

A survey made for this study (2026-11-04), from the sources named; each
source was read at the version or commit given. Claims are the sources'
own, with their conditions; "inference" marks this study's reading.

**Blaze** (Sourcemeta, C++). J. C. Viotti and M. J. Mior, "Blaze:
Compiling JSON Schema for 10x Faster Validation", PVLDB 19(2):279-291,
2025 (arXiv 2503.02770); source at sourcemeta/blaze commit `89fe30e`
(2026-11-03).
- A schema compiles into instructions of a small constraint language:
  type-preconditioned assertions (an instruction whose type does not
  match the instance is skipped, not failed), loops over properties or
  items, short-circuiting logical instructions, and labels and jumps
  for `$ref`. In the current source the instructions form a tree (each
  owns its children), dispatched through a table of function pointers
  indexed by a one-byte opcode; cold data (keyword locations, messages)
  sits in a side table "not needed during fast evaluation".
- **Fused instructions**: "executing a smaller number of slightly more
  complex instructions leads to more efficient validation", with a limit
  ("we attempted to have fewer, more complex instructions, but we
  observed a negative impact"). The source has 105 instruction types;
  one fuses `properties` and `required` for up to 32 names into one
  pass over the members with a 32-bit "seen" mask.
- **Modes**: a fast mode for the verdict and an exhaustive one with
  annotations; the evaluator is a template instantiated per (tracking,
  dynamic scope, callback), so the fast mode compiles the bookkeeping
  out.
- **`unevaluated*`**: "maintaining annotations can add significant
  overhead and ... in many cases, they are not necessary": a static
  pass finds what adjacent keywords evaluate; where that is static the
  keyword compiles like `additionalProperties`; otherwise run-time marks
  keyed by instance node, rolled back when a branch fails.
- **Keys**: a "semi-perfect" hash (strings of up to 31 bytes stored
  verbatim, so equal hashes prove equal strings), computed for instance
  keys **by the parser**; object tables as vectors bucketed by name
  length. Hashing and reordering together: "almost 25%" on average;
  hashing alone up to 49% on one schema.
- **Patterns**: `.*` dropped, `.+` and `^.{m,n}$` become length checks,
  `^x-` a prefix check; up to 41% on one schema, small overall.
- **Claims**: "faster than every other implementation by a minimum of
  24% on every dataset", about 10x on average, on 38 SchemaStore
  schemas with valid instances only, two Xeon Silver 4110, one thread.
  Its scope: "we focus only on determining whether a document is valid
  and we ignore annotations and dynamic references". Code generation is
  listed as future work; "No Code Generation" is a feature of its
  README.
- Its benchmark (sourcemeta-research/jsonschema-benchmark, data of
  2026-11-03, AMD EPYC 9V45) times validation apart from parsing; there
  **parsing costs 3x to 27x what a warm validation costs** for every
  implementation (geometric means; this survey's arithmetic). Its
  `jsonschema-rs` entry is the Python binding, not the Rust crate.

**corvus-json-schema** 0.2.1 (Rust, 2026-10-01; "ported from the
Corvus.Text.Json V5 runtime evaluator", C#). Found in that benchmark,
where it is the fastest Rust entry (0.81x Blaze's warm time, geometric
mean). It is close to what this study's flat prototype is:
- "each node compiled to only the keywords it has, as a flat list of
  operations, with the object keywords fused into one pass over the
  instance's properties (declared names resolved through a lookup
  table, `required` checked as a bit mask of the declared properties
  seen)" (`src/eval/plan.rs:1-9`);
- a flat document of its own ("about a quarter of the time of parsing
  into a `serde_json::Value`");
- pattern analysis into cheaper matchers; exact numbers, `multipleOf`
  on decimal forms;
- evaluated-property bitsets only at nodes with `unevaluated*`.
- It uses `unsafe` (`get_unchecked`, `from_raw_parts`) and depends on
  serde_json and regex. Its C# ancestor reports runtime code generation
  at "about half the interpreter's time (0.51, geometric mean)".

**boon** 0.6.1 (Rust; and santhosh-tekuri/jsonschema v6 in Go, which it
follows): a `Vec` of "fat" schema structs, one `Option` per keyword,
indexed by id, evaluated by one fixed sequence of `if let`s: the same
shape as json-schema-check's current tree. Annotations for
`unevaluated*` as a subtractive set, built only when needed; `anyOf`
stops early only when that set is already empty. Numbers as `f64`
(`multipleOf` by `fract()`), so not exact. No published speed claim; 11x
Blaze's warm time in the 2026 benchmark.

**ajv** v8.20.0 (JavaScript): generates JavaScript source per schema and
compiles it with `new Function`: keywords grouped under emitted type
guards, constants inlined, `$ref` targets inlined when they contain no
references, a boolean return because "returning boolean is faster". Its
2019/2020 classes track evaluated properties statically where they can
and at run time otherwise, and then `anyOf` loses its short-circuit
(its code comment, `lib/vocabularies/code.ts:156-159`). Numbers are
doubles. In the 2026 data it is 7x Blaze's warm time: generating code
does not by itself decide the speed.

**Others**, briefly: @exodus/schemasafe (JavaScript code generation)
compiles without evaluation tracking first and retries with it only
when needed, because "enabling it without need can give up to about 40%
performance drop"; fastjsonschema (Python, generated code, drafts 4 to
7); JsonSchema.Net (C#), whose static analysis Blaze credits as the idea
it extends; networknt (Java), which always collects annotations and says
this "will adversely affect performance".

**Validation without a document.** simdjson's On-Demand front end
("Validate What You Use") is 70% faster than its own DOM over the
benchmarks of its paper, but about 1.35x when the whole document is
read; Mison, Sparser, Pison and JSONSki gain by not examining skipped
bytes. A validator reads (and must check) every byte. Streaming JSON
Schema validators exist (leadpony/justify, RapidJSON's SAX validator,
learned visibly pushdown automata, Bruyère, Pérez and Staquet, TACAS
2023), but `anyOf`/`oneOf`/`if`, `dependentSchemas`, `uniqueItems`,
container `enum`/`const` and `unevaluated*` need speculative parallel
evaluation or buffering; the automata paper reports that its algorithm
"usually requires more time than the classical algorithm", and no
streaming implementation of `unevaluated*` was found. Attouche et al.
("Validation of Modern JSON Schema", POPL 2024) give the keyword tiers
(independent, dependent on adjacent keywords, dependent on annotations)
that Blaze builds on, show that annotation-dependent validation stays
polynomial while `$dynamicRef` makes it PSPACE-complete in the schema's
size, and give a polynomial algorithm memoising on (instance node,
subschema, context).

## The candidates

Each candidate below says what it is and where it comes from, the
evidence, the expected gain, its costs (code, compile time, proof
burden, safety), what it needs from smalti-json, and how it takes the
other drafts (the size estimates are in "Other drafts"). "Measured"
means a prototype on a study branch, timed in METRICS round 2;
"estimated" means it was not prototyped.

**The measured variants** (Zen 3, the tuning set; each cell the
geometric mean, over the group's cases, of the variant's time over
`jsonschema`'s defaults, below 1 faster; d16 layout, five interleaved
runs; C1+ from its own three-run session against C1 and `jsonschema`;
the f64 layout agrees within 3%, METRICS round 2):

| variant | cases | validate, verdict | validate, errors | total, verdict | total, errors |
|---|---|---:|---:|---:|---:|
| current design (baseline) | 77 keyword | 12.66 | 3.98 | 5.01 | 3.17 |
| | 14 others | 9.07 | 5.74 | 1.82 | 2.06 |
| C0, the tree without its fixed costs | 77 keyword | 3.96 | 2.78 | 2.85 | 2.61 |
| | 14 others | 3.72 | 4.11 | 1.09 | 1.62 |
| C1, the instruction array | 77 keyword | 2.96 | 2.60 | 2.55 | 2.50 |
| | 14 others | 3.24 | 3.25 | 0.86 | 1.34 |
| C1+, its first three steps | 77 keyword | 2.82 | 2.32 | 2.48 | 2.34 |
| | 14 others | 2.91 | 2.84 | 0.79 | 1.21 |

The parse and compile rows do not change between the variants (the
parse is smalti-json's; compile within 5%).

### C0. The current tree without its fixed costs (`study-lean`, measured)

**What.** The current design kept as it is, one `Keywords` struct per
subschema and one evaluator walking its fields, with what the profile
attributes to it removed: messages built only when an error is
reported, keyword and instance paths kept only while errors are
reported, no `Output` on the verdict path, the dynamic scope kept only
if a `$dynamicRef` can read it, annotations only if the schema has
`unevaluated*`, and `anyOf`, `oneOf` and `contains` stopping as soon as
the outcome is decided when nothing reads the rest. This is boon's
shape, a "fat" struct per subschema, with the bookkeeping made lazy.
**Evidence.** Against the baseline, the verdict path takes 0.31x the
time on the keyword cases and 0.41x on the others, the error path 0.70x
and 0.72x. `minimum` invalid goes from 238 to 39 ns, `enum` invalid
from 674 to 83 ns, `anyOf` valid from 341 to 30 ns; instructions per
call fall in proportion (`minimum` invalid 3,333 to 484). **Costs.** 45
code lines more than the baseline (3,074 to 3,119); compilation
unchanged. **Needs from smalti-json:** nothing. **Drafts:** the front
end only.

### C1. One instruction array per schema (`study-flat`, measured)

**What.** The tree `schema.rs` compiles is lowered into one array of
instructions with side tables (`src/flat.rs`, 1,463 code lines; the
tree's evaluator it would replace is about 930). A subschema is a range
of instructions in five sections: those for any instance (`type`,
`const`, `enum`, then the in-place applicators), then one section each
for numbers, strings, arrays and objects; an instance runs the first
section and its own type's, so a keyword that cannot apply costs
nothing (ajv's type guards, Blaze's type-preconditioned instructions).
Instructions are an enum matched in one loop, with no virtual call per
keyword, and a subschema's numeric, string, array and object keywords
are each one instruction (Blaze's "fused" instructions), so a number's
value or a string's length is read once. It carries C2, C3, C4 and C6,
measured together. It belongs to the family of Blaze and
corvus-json-schema; it differs from Blaze in being one flat array
(Blaze's instructions own their children) and from `jsonschema` in
having no boxed validator per keyword. **Evidence.** Against C0, the
verdict path takes 0.75x the time on the keyword cases and 0.87x on the
others, the error path 0.94x and 0.79x. On whole documents:
`evidence-bundle` valid validates in 24.7 us (C0 54.9, baseline 96.5,
`jsonschema` 13.7), the OpenAPI document in 23.3 us (36.7, 48.5, 12.0).
Its `total` rows in verdict mode are below `jsonschema`'s on 12 of the
14 other cases (all but `gen/unevaluated_items` and `k2f-nodes`).
**Costs.** About 1,460 code lines for about 930 replaced, so the design
grows by about 600 lines to about 3,690; lowering adds up to about 4%
to compilation (on the larger schemas; nothing measurable on the
keyword ones); no `unsafe`, no dependency. **Proof burden:** none
required, as it is safe code. A later proof that validation cannot
panic becomes a property of the program's well-formedness (every index
the lowering writes is in range), which one check after lowering
states. **Needs from smalti-json:** nothing to work; the number view
and value ids help (below). **Drafts:** lowered from the same tree, so
the front end is shared; one flag (2019-09's `contains`) reaches the
lowering.

### C1+. Specialised instructions (`study-flat2`, measured)

**What.** Four steps of the kind an instruction array hosts, on
`study-flat2`:
- a subschema that is only `{"type": ...}` is checked inline by its
  caller, without an evaluation frame (`jsonschema`'s single-validator
  bypass, Blaze's direct handlers, corvus-json-schema's inline type
  children);
- numeric bounds as straight-line comparisons;
- C7's first part: `^lit` and `^lit$` decided by a string comparison;
- names before values in the member pass: every member's name is
  matched to its slot first and `required` decided before any member's
  subschema runs, the cheap check first, as `jsonschema` and Blaze order
  keywords by cost.

About 100 code lines. **Evidence.** The first three, against C1: 0.93x
on the keyword cases' verdict and 0.89x on the others', 0.89x and
0.88x with every error. `items` valid goes from 58 to 33 ns, `anyOf`
valid from 28 to 20 ns, the OpenAPI document from 23.3 to 18.9 us, and
`gen/unevaluated_properties` from 5.06 to 3.21 us, below `jsonschema`'s
4.71 us. The fourth fixes the one case where C1 lost to the baseline:
`evidence-bundle`'s negative test lacks a top-level required property,
and C1's single pass validated the whole 26 KB document before it
looked at `required` (23.8 us against the baseline's 0.40 us and
`jsonschema`'s 0.07 us). With names first it takes 0.15 us, but the
second pass over the names costs the valid whole documents 4 to 15%
(`k2f-nodes` 3.90 to 4.47 us, `evidence-bundle` valid 23.3 to 26.1 us,
`required` valid 25 to 29 ns; three runs against C1+'s first three
steps), which the project's floor would not accept as written. The
cheaper form is `jsonschema`'s: evaluate scalar members as the pass
meets them and defer container-valued ones until all names are known
(`additional_properties.rs`, `DEFERRED_MEMBERS`), so that a missing
required name is found before the expensive values and a valid object
pays nothing extra. C1+ shows the direction rather than the end:
Blaze has 105 instruction types and `jsonschema` about forty
specialised validators.

### C2. A verdict path apart from error collection (in C1; in C0 at run time)

**What.** The verdict path keeps no locations, builds no message and
stops at the first failure; the error path builds an error only when it
reports one. Every fast validator does this (`jsonschema`'s `is_valid`,
Blaze's modes, ajv's boolean return, corvus-json-schema's fail-fast
plans). C1 compiles its evaluator twice (`Cx<false>`, `Cx<true>`), so
the verdict path has no reporting code at all; C0 tests a flag.
**Evidence.** It is most of the difference between the baseline and C0:
the baseline's `minimum` invalid spends 70% of its instructions on
allocation and formatting it throws away. **Costs:** none.
**Drafts:** independent. **Error mode, still open:** with every error,
C1 is 2.6x `jsonschema` on the keyword cases and 3.2x on the others.
There, building the errors dominates (on `anyOf` invalid, 41%
allocation and 18% formatting): each error is four `String`s built at
once, and a failed `anyOf` re-evaluates its branches for its message.
`jsonschema` boxes one structure per error and formats its message only
when it is displayed. A lazy error (its kind, its values, its path
segments, formatted on demand) is the counterpart; it changes the
public error type, which is open question 4 (`PLAN.md`).

### C3. Annotations only where `unevaluated*` reads them (in C1; coarser in C0)

**What.** C1 starts a record of evaluated members and items at a
subschema that has `unevaluated*`; its in-place subschemas add to it;
everywhere else nothing is recorded, and `anyOf` and `contains` stop at
the first match. The record is a bitset of member or item positions,
one inline word up to 64. C0 decides once per schema: any
`unevaluated*` anywhere turns tracking on everywhere. Prior art: Blaze,
corvus-json-schema, schemasafe ("up to about 40%" without it). Blaze and
ajv go further and resolve a statically known evaluated set at compile
time, so that such an `unevaluatedProperties` costs what
`additionalProperties` costs; `jsonschema` does that for static sets
and otherwise re-runs the applicators. **Evidence.** The four cases
with `unevaluated*`, validate verdict (baseline, C0, C1, C1+,
`jsonschema`): `gen/unevaluated_items` 3,943, 1,235, 634, 413 and 276
ns; `gen/unevaluated_properties` 7,851, 7,239, 5,028, 3,207 and 4,707
ns; `err/unevaluated_items` 221, 72, 42, 34 and 51 ns;
`err/unevaluated_properties` 228, 111, 62, 50 and 36 ns. C0's
schema-wide switch gains little where the schema has `unevaluated*`;
C1's scoped record does. **Next step (estimated):** the static
resolution, for schemas such as OpenAPI 3.1's, where most of its 28
`unevaluatedProperties` sit beside `properties` and `$ref`. **Drafts:**
2019-09's `unevaluated*` differs only in `contains` (the flag).

### C4. One pass over an object's members against a schema-side name table (in C1)

**What.** Every name a subschema's object keywords mention
(`properties`, `required`, `dependentRequired`, `dependentSchemas`) is a
slot in one table, searched linearly up to eight names and through an
open-addressing hash table beyond. One pass over the instance's members
dispatches each member to its `properties` subschema, its
`patternProperties` and `additionalProperties`, and records which slots
it saw, from which `required` and the dependencies are decided at the
end (before the values in C1+'s fourth step, whose cost is discussed
there). On smalti-json's arena, where `get` is itself a
scan of the members, this is the natural policy; `jsonschema`, on a
`BTreeMap`, chooses per keyword between a pass and lookups. Prior art:
Blaze's `AssertionObjectPropertiesSimple` (a 32-bit seen mask),
corvus-json-schema's fused object plans, fastjsonschema's consumed-key
set. **Evidence.** `properties` valid 147 ns (baseline), 54 (C0), 35
(C1), 26 (C1+), against 13 for `jsonschema`; `required` invalid 126,
25, 16 ns, against 8; on `evidence-bundle` the baseline's SipHash
lookups (22% of its instructions) are gone. **Costs:** part of C1.
**Drafts:** draft-07's `dependencies` becomes these slots in the front
end.

### C5. Key comparison (estimated)

**What.** How an instance's member name is matched against the
schema's names. "Raw-byte comparison" is what smalti-json already
gives: an escape-free key is a slice of the document's copy of the
input and an escaped one is decoded once, at parse, so comparing a
`&str` compares raw bytes, length first. **Evidence.** In the current
design the name work is the lookup structure (SipHash in a
`HashMap`, 10% of `properties` valid, 22% of `evidence-bundle`), which
C4 replaces. In the flat prototype the name table's lookup is still 18%
of `evidence-bundle`'s instructions (inclusive): a linear scan with a
`memcmp` per candidate up to eight names, a hash beyond. What remains
is to compare cheaper: `jsonschema`'s KeyHead (the length and the
first and last eight bytes as integers, so names of up to 16 bytes
compare without `memcmp`), Blaze's buckets by name length, or a perfect
hash built at compile time. **Expected gain:** up to that 18% on
member-heavy documents; not prototyped. **Costs:** 40 to 80 lines, in
the validator; nothing from smalti-json (a hash computed by its parser,
Blaze's design, would cost every smalti-json user for one application).
**Drafts:** independent.

### C6. Numbers prepared at compile time (in C1, for `multipleOf`)

**What.** A `multipleOf` divisor becomes, at compile time, an integer or
a decimal (digits and a power of ten) from its shortest spelling. The
instance's shortest spelling is tested with 128-bit integer arithmetic,
falling back to the exact big-integer path only on overflow; integral
floats are integers. Bounds were already compiled as numbers. Prior
art: `jsonschema` (`jsonschema-value` `numeric.rs:114-262`, the same
idea), schemasafe. **Evidence.** `multipleOf: 2.5` valid takes 0.98x
`jsonschema`'s time in C1, against 6.3x in C0 and 6.4x in the baseline;
invalid 1.6x, against 6.9x and 9.4x. **Next step (estimated):** typed
bounds (`u64`, `i64` or `f64` chosen at compile time, as `jsonschema`
does) and a number read in one call (smalti-json's number view).
**Drafts:** independent.

### C7. Patterns: literal checks first, a faster engine for the rest (estimated)

**What.** Two parts. At compile time, recognise the patterns a string
operation decides exactly (`^lit$`, `^lit`, `^(a|b|c)$`, `.*`, `.+`,
`^.{m,n}$`, `^\S*$`) and check them without an engine (`jsonschema`,
Blaze, corvus-json-schema). For the rest, an engine faster than
regex-lite's: regex-lite simulates the pattern's automaton character by
character (a PikeVM) with no literal prefilter and no DFA.
**Evidence.** In the current design the regex is 61% of `pattern`
valid, 20% of `k2f-nodes` and 17% of the OpenAPI document; in the flat
prototype, with the rest of the work gone, it is about 56% of
`k2f-nodes` (its two patterns, such as
`^content/[A-Za-z0-9][A-Za-z0-9_.-]*(\/[A-Za-z0-9][A-Za-z0-9_.-]*)*\.json$`,
have no literal shape) and about 39% of the OpenAPI document (mostly
`^x-`, which has). `jsonschema` runs these through the `regex` crate's
lazy DFA. **Expected gain:** for literal shapes, a few nanoseconds
against roughly 100 to 150 for a regex-lite match on a short string;
for the rest, what a DFA gains over a PikeVM, often several times.
Every pattern this validator accepts is regular (lookaround and
backreferences are refused at compile time) and validation asks only
"does it match", so a DFA is enough. **Costs:** the literal analysis is
about 80 lines in `ecma.rs`, behind `ecma::Pattern`. A DFA (built at
compile time with a state limit, or lazily) is the in-house engine of
stage 8, a separate project; in safe Rust it is ordinary code, and the
`regex` crate would bring `unsafe` (in `regex-automata`) and a
dependency, so it is not proposed. **Drafts:** independent (ECMA-262
patterns in all three).


### C8. `$dynamicRef` resolved at compile time (estimated)

**What.** Compile a subschema once per dynamic scope it can be reached
in, so that a `$dynamicRef` is a static jump and no scope is kept at run
time (`jsonschema`; Blaze for single-context cases). **Evidence.** One
tuning case uses `$dynamicRef` (OpenAPI 3.1's `meta` anchor). C1 keeps
the scope only when a `$dynamicRef` can read it and looks the anchor up
in a table by resource, a few instructions per lookup; no profile shows
the scope among the costs. **Costs:** compiling per scope can grow the
program (exponentially in the worst case, Attouche et al.); a cap with
the run-time path as fallback bounds it. **Expected gain:** small on
this set; not recommended before a profile shows the scope to matter.
**Drafts:** 2019-09's `$recursiveRef` maps onto the same mechanism.

### C9. A discriminator for `oneOf`/`anyOf` (estimated)

**What.** When every branch requires one property whose subschema is a
constant (a tagged union), read that property once and evaluate only
the branch it names (`jsonschema` `discriminator.rs`, from three
branches; Blaze hoists the tag test; corvus-json-schema). **Evidence.**
`k2f-nodes`, the largest gap on validation that remains (C1: 4.0 us
against `jsonschema`'s 0.59 us), has an eight-branch `oneOf` of closed
objects on `content` and a five-branch one on `layout`; every branch is
evaluated for every node, in the tree and in C1 alike, where `oneOf`
needs only to know that exactly one matches. With the regex engine (C7)
it is most of that case's remaining work (profiles). **Expected
gain:** on such schemas, the branches' cost divided by about their
number; Blaze reports 95% on its `oneOf`-keyed dataset from reordering
alone. **Costs:** a compile-time analysis (follow `$ref` and `allOf` to
the branches' `required` and `properties`), about 100 lines, and one
instruction. **Drafts:** independent.

### C10. Validation without a document (estimated; not recommended)

**What.** Validate while reading the bytes, without building
smalti-json's arena. **Evidence.**
- **What the parse is of `total`.** For `jsonschema`, serde_json's parse
  is 45% to 97% of its `total` on the tuning set (77% on the keyword
  cases, geometric mean; round 1). For C1 it is 66% on the keyword cases
  and 42% on the others (11% on `k2f-nodes`, 29% on the OpenAPI
  document, 55% on `evidence-bundle`). So the parse decides much of
  `total` on both sides, and smalti-json's parse is already 2 to 3
  times faster than serde_json's from a few hundred bytes.
- **What building the document costs.** Parsing into a reused document
  takes 0.52x the time of a fresh parse on the keyword cases and 0.63x
  on the others (a one-number document 41 ns against 87;
  `evidence-bundle` 14.6 us against 29.3). Part of that difference is
  how the harness times the parse: as on the `jsonschema` side, every
  document of a sample is kept until the sample ends, so a fresh
  parse never gets freed memory back. What the reused parse still costs
  is mostly reading and checking the bytes, which a validator without a
  document must also do: JSON's grammar, UTF-8, escapes, numbers. The
  literature agrees: simdjson's On-Demand front end gains about 1.35x
  over its own DOM when the whole document is read, and the large gains
  of lazy parsers come from bytes they never examine, which a validator
  must.
- **What a document buys.** `anyOf`, `oneOf`, `if`, `dependentSchemas`,
  `uniqueItems`, container `enum`/`const` and `unevaluated*` need a
  second look at the same value or a parallel speculative evaluation.
  The streaming validators found (justify, RapidJSON's SAX validator,
  learned automata) do the latter or buffer, and the automata paper
  reports being slower than the classical algorithm. Every whole schema
  in the tuning set uses `anyOf` or `oneOf` with `$ref`.

**Expected gain:** at most the part of the parse that builds the arena,
on the schemas whose keywords stream, less the cost of running branches
in parallel. **Costs:** a second evaluator over events, a pull reader in
smalti-json (new reader code under its proof gate), and a fallback to
the document for the keywords that need one. **Drafts:** independent.
**Not recommended.** The cheaper lever on `total` is to parse into a
reused document wherever the API allows (the command line's JSON-lines
path already does), and the parse's fixed cost per document is
smalti-json's business.

### C11. Code generation as a second product (estimated)

**What.** For a schema known when the program is built, generate Rust
that validates it, as ajv generates JavaScript and `jsonschema`'s
`macros` feature generates Rust. **Evidence.** `jsonschema`'s README
claims its generated validators are "roughly 2.3-10x faster than the
runtime validator across our benchmark schemas"; Corvus's runtime code
generation takes "about half the interpreter's time" (0.51, geometric
mean). But ajv's generated JavaScript is 7x Blaze's interpreter in the
2026 benchmark, so generation does not decide speed by itself. What it
removes is the interpreter's own work: dispatch, operands read from the
instruction array, indirection to side tables. In C1 that work (the
`op`, `run` and `eval` frames) is about 43% of `evidence-bundle`'s
instructions. **Expected gain:** up to that share, plus constants
inlined and small objects unrolled. **Costs:** a generator (in the order
of the evaluator's size again); generated code tested against the
interpreter (the suite through both); compile time in the user's build;
a proc-macro would need `syn`/`quote` (a dependency tree run at build
time), a generator program writing a `.rs` file needs none. **Drafts:**
it consumes the same internal form, so the front end is shared. A
second product and the maintainer's call; best built after the
interpreter, from the same instruction set, so that each instruction's
code is what the generator emits. **Since 2026-12-17:** started as
stage 10 (`PLAN.md`), planned in `CODEGEN.md`, whose estimate revises
this one by round 31's profile and stage 6's rounds.

### C12. Compilation: shared metaschemas, an index built on demand (estimated)

**What.** Parse the bundled metaschemas once per process (a value
initialised once, as `jsonschema` does with `LazyLock`) and index only
the documents a compile reaches. **Evidence.** Every compile costs
about 73 us however small the schema, against `jsonschema`'s 2 to 5 us
(round 1). Profiled on `minimum` (1.11 million instructions against
`jsonschema`'s 28 thousand), the walk that indexes every registry
document, the metaschemas' 127 objects included, is 74% of a compile,
and parsing the nine metaschemas again (`Registry::new()`) 20%;
compiling the schema itself is a few percent. **Expected gain:** a
one-keyword schema's compile from about 73 us towards a few
microseconds; unscored, but a per-invocation cost of the command line.
**Costs:** small (about 60 lines); a shared registry changes
`Registry`'s ownership, which is API. **Needs from smalti-json:** value
ids (C1's compiler re-walks a JSON Pointer from the root per
subschema). **Drafts:** the draft-07 and 2019-09 metaschemas are more
data parsed once.

## What smalti-json could provide

Every candidate works on smalti-json as it is; nothing below is
required to start. Ranked by what the profiles and prototypes say it
would buy. Each is an API change and the maintainer's to approve
(`AGENTS.md`, "smalti-json changes"); the helpers round on smalti-json's
branch `helpers-178` (work in progress when read, 2026-11-04) already
has several.

1. **A number view in one call.** The validator reads a number through
   up to five accessors (`as_i64`, `as_u64`, `is_number`, `as_i128`,
   `as_f64`), each a fresh read of the node, to learn which of
   smalti-json's forms it is in (`num::Num::of`). An enum such as
   `Value::as_number() -> Option<Number<'a>>` with `U64`, `I64`, `F64`
   and `Raw(&str)` is one match. `helpers-178` has the parts
   (`Value::num`, `pub(crate)`; `as_number_text`, `is_integer`,
   `number_cmp`, public); making the view public is what the evaluator
   would call. With round 177's kept literals, the same view carries the
   exact value stage 1 needs.
2. **Value ids** (`helpers-178`: `Value::id`, `Document::value`). For
   the compiler: subschemas found again without re-walking a JSON
   Pointer from the root (`schema.rs`, `Compiler::value_at`); and for
   the evaluator: annotation marks or memoisation keyed by instance node,
   as Blaze keys its marks by node identity and Attouche et al.'s
   polynomial algorithm memoises on (node, subschema).
3. **A lower fixed cost per document** (smalti-json's own business,
   scored there). A one-number document costs about 87 ns to parse
   against serde_json's 14 ns; into a reused document 41 ns, which is
   still about 590 instructions, spread over the parse's setup, the
   copy of the input with its UTF-8 check, the number reader and the
   duplicate-key check (METRICS round 2). Where a validator handles many
   small documents this cost, not validation, decides `total`: on the
   keyword cases the parse is two thirds of C1's `total`. What would
   help is smalti-json's to find; the validator's part is to parse into
   a reused `Document` where its API allows (the JSON-lines path already
   does), which halves the parse in the harness's terms.
4. **JSON Pointer and deep equality** (`helpers-178`): the compiler's
   pointer walk and `const`/`enum`/`uniqueItems` on containers.
5. **A string as a `Value`** (FINDINGS 8): `propertyNames` builds a
   document per key today, in every design here. The alternative that
   needs nothing from smalti-json is an evaluation path for a key as a
   string (only the string keywords and the in-place applicators apply
   to it).
6. **Not needed:** raw key bytes. Keys without escapes already come as
   slices of the document's copy of the input, so comparing a `&str` is
   comparing raw bytes; escaped keys are decoded once, at parse. A hash
   of each key computed by the parser (Blaze's design) would cost every
   smalti-json user for one application's lookups; the validator can
   compare lengths and word-sized heads itself (`jsonschema`'s KeyHead),
   which C5 proposes since the name lookup is 18% of C1's work on
   `evidence-bundle`.
7. **Only for validation without a document (C10):** a pull reader
   (tokens with depth, decoded strings, numbers with their literal) and
   a validating skip. That is new reader code under smalti-json's Verus
   gate, and C10 is not recommended.

## Safety and dependencies

Every candidate above is written, or would be written, in safe Rust:
the default build stays `#![forbid(unsafe_code)]`, and none needs a
crate beyond smalti-json and regex-lite. The prototypes are safe Rust
with no new dependency (the flat design's hash table is an
open-addressing table over a multiplicative hash written in the module,
`flat.rs`, `hash`).

Where `unsafe` or a dependency would buy speed, and how much:

- **Bounds checks in the evaluator.** The flat evaluator indexes its
  instruction array and side tables by `u32`; each index is checked.
  `get_unchecked` would remove the checks; the gain is not measured
  and, by smalti-json's record (removing instructions did nothing four
  times), not to be assumed. It would need a proof that every index the
  lowering writes is in range, a property of the compiler, not of the
  input, which is easier to prove than smalti-json's reader proof but
  is new proof work. Not recommended without a measured gain.
- **String length.** `jsonschema` counts code points with `bytecount`
  (SIMD, with `unsafe`). The flat prototype avoids most counts (the byte
  length decides when it is within the bounds either way); a safe
  word-at-a-time count of non-continuation bytes is the next step.
  No `unsafe` needed.
- **Hashing.** `ahash`/`hashbrown` (with `unsafe`) are what `jsonschema`
  uses. The prototype's own table is safe and small. No dependency
  needed.
- **Regex.** `regex` (with `unsafe` in `regex-automata`) has literal
  prefilters that regex-lite lacks. Pattern analysis (candidate C7)
  removes the regex from the common literal shapes in safe code; the
  rest waits for the in-house engine (`PLAN.md`, stage 8).
- **Code generation** (candidate C11): generated Rust can be safe. A
  proc-macro generator needs `syn`/`quote`/`proc-macro2` (a dependency
  tree that runs at build time; `jsonschema`'s `macros` feature uses
  them); a generator that is a program writing a `.rs` file needs none.
- **Streaming** (candidate C10) needs no `unsafe`, but a pull reader in
  smalti-json would be new reader code under smalti-json's proof gate.

## Other drafts: draft-07 and 2019-09 through one front end

**The requirement** (Decision 2026-11-04, `PLAN.md`): the validator
supports draft-07 and 2019-09 besides 2020-12, through a compile-time
front end that translates each into one internal form, and only if that
grows the design by at most about 10%, counted in source lines of
`src/` without comments, blank lines and tests (`tools/sloc.sh` on the
study branches). Drafts 4 and 6 are not supported (`PLAN.md`,
Decisions, 2026-11-04). Nothing here implements it.

**What the front end has to do.** Every difference between the three
drafts that the study found is a difference of spelling or of where a
keyword applies, which a compile-time rewrite into 2020-12's keywords
expresses, except three that need a flag or a mechanism in the internal
form:

| difference | draft-07 | 2019-09 | into the internal form |
|---|---|---|---|
| dialect, vocabularies, bundled metaschemas | one metaschema, no vocabularies | six vocabulary metaschemas | tables: dialect URIs, 2019-09's vocabulary URIs onto the same vocabulary bits, the metaschemas as data |
| `items` as an array, `additionalItems` | yes | yes | `prefixItems` and `items` |
| `dependencies` | yes | no (split as in 2020-12) | `dependentRequired` (array values) and `dependentSchemas` (schema values) |
| `definitions` | yes | (`$defs`) | only the index walk needs it: references are pointers |
| `$ref` beside other keywords | the others are ignored | applies with them | draft-07: compile the `$ref` alone, and keep a sibling `$id` from changing the base |
| `$id: "#name"` as an anchor | yes | no (`$anchor`) | an anchor in the index |
| keywords a draft lacks (`prefixItems`, `unevaluated*`, `dependentRequired`, `$anchor`, `$dynamicRef`, ...) | unknown | some unknown | a keyword table per dialect: unknown keywords are not compiled |
| `$recursiveRef`, `$recursiveAnchor` | no | yes | the dynamic reference, with `$recursiveAnchor: true` as a dynamic anchor under a reserved name (no valid `$dynamicAnchor` name can collide) |
| `contains` annotates items for `unevaluatedItems` | no `unevaluated*` | no | 2020-12 only: a flag per subschema in the internal form |

**Its size, estimated** from the current `schema.rs` (where every one of
these rows would sit: the index walk, `compile_node`, the vocabulary
tables), in code lines: dialect and vocabulary tables and metaschema
selection about 40, the index walk about 30, the keyword rewrites and
the per-dialect keyword table about 70, `$recursiveRef` about 30, the
`contains` flag about 5, the command line's metaschema choice about 10:
**about 185, with an uncertainty of about 50 either way**. The suite's
draft-07 and 2019-09 directories are tests and do not count; the
metaschemas are data.

**Against the 10% limit, candidate by candidate.** Sizes are code lines
of `src/` (`tools/sloc.sh`; the command line's `main.rs` included). The
front end sits before every candidate's own part, in the compiler, so
the candidates differ mostly in the size they are measured against:

| design | its size, 2020-12 only | the front end | share | |
|---|---:|---:|---:|---|
| C0, the current tree (lean) | 3,119 | about 185 | about 6% (4 to 8%) | within |
| C1, the flat program replacing the tree's evaluator | about 3,690 | about 190 (the `contains` flag in the lowering) | about 5% (4 to 7%) | within |
| C2 to C9, C12, as parts of C1 | -- | nothing further: they act on the internal form | -- | within |
| C10, a second evaluator over events | C1 plus that evaluator | as C1 | lower | within |
| C11, a generator beside C1 | C1 plus the generator | as C1 | lower | within |

Normalising at compile time is what keeps every candidate inside the
limit: none of the three drafts' differences reaches the evaluator,
except the one flag. **What would exceed it** is the other way of
supporting drafts, keeping their keywords as run-time validators of
their own (array `items` with `additionalItems`, `dependencies`,
`$recursiveRef`, draft-07's `$ref` override), which `jsonschema` does
in part (`keywords/additional_items.rs` and `keywords/dependencies.rs`
are 576 code lines, `keywords/legacy/` 229 more for draft 4): on a
design of about 3,100 to 3,700 lines, an estimated 300 to 450 lines, 8
to 14%. Drafts 4 and 6, if ever added, would add their own rows to the
front end (boolean `exclusiveMaximum`/`exclusiveMinimum`, `id`, no
boolean schemas in draft 4), an estimated 40 to 60 lines more.

## Recommendation (chosen by the maintainer, 2026-11-04)

**Recommended direction: the instruction array (C1) as the validator's
core, specialised step by step, each step measured.**
- **Why C1.** It is the fastest of the measured designs on every group
  of cells and in both modes. Its margin over C0 is not the main
  argument (13 to 25% on the verdict path); that is where the remaining
  work goes. The specialisations that closed part of the rest (C1+:
  leaves checked inline, straight-line bounds, literal patterns, and
  names before values with its trade-off) and those that come next (C5's cheaper name
  comparison, C9's discriminator, C3's static `unevaluated*`, typed
  bounds) are instruction kinds and compile-time analyses: in an
  instruction array each is one instruction and one lowering rule, while
  in the tree each is another field and another branch on every
  subschema. It is the representation of the prior art that leads
  (Blaze, corvus-json-schema), and the one a code generator (C11) would
  start from.
- **In order, each judged by the score as stage 6 judges any change:**
  1. C1 with C1+'s first three steps replacing the tree's evaluator
     (the tree stays as the compiler's output, where the multi-draft
     front end also sits), and `required` decided before
     container-valued members in the deferred form C1+'s fourth step
     points to, since its plain form costs valid documents;
  2. C12, shared metaschemas and an index built on demand
     (compilation);
  3. C7's literal patterns (part of C1+) and a faster pattern engine,
     the in-house DFA that stage 8 already plans; it is the largest
     single item left on the schemas that use patterns;
  4. C9, a discriminator for tagged `oneOf`/`anyOf`;
  5. C5, cheaper name comparison, and typed numeric bounds;
  6. C3's static resolution of `unevaluated*`;
  7. in error mode, a lazy error representation, with open question 4
     (the output format).
- **Not now:** C8, until a profile shows the dynamic scope to matter;
  C10, validation without a document, not recommended on the evidence
  (the parse is checking bytes a validator must check too, and every
  whole schema here needs a second look at values).
- **A second product, later and only if wanted:** C11, code generation
  from the same instruction set, once the interpreter's gap is closed
  as far as interpretation goes.
- **Expected outcome, labelled as an estimate:** on the scored `total`
  rows of whole schemas in verdict mode, json-schema-check is already
  below `jsonschema` with C1 (0.79 to 0.86x; with every error 1.21 to
  1.34x); validation alone, error mode and the keyword
  micro-benchmarks need the steps above, of which the pattern engine,
  the per-call fixed cost and the discriminator are the largest by the
  profiles. Whether validation alone can pass `jsonschema` everywhere is
  not shown by this study.

**Alternatives.**
- **C0, keep the tree and make it lean.** 45 lines; most of the gain
  measured here (3.2x on the verdict path for the keyword cases). Its
  limit is the shape: each further specialisation is another check on
  every subschema, and it is slower than C1 on every group. A
  reasonable choice if the maintainer prefers the smallest change now
  and leaves the redesign for later; the C1 lowering can be added
  beside it at any time, since it takes the tree as its input.
- **`jsonschema`'s shape, a boxed validator per keyword with many
  specialised kinds.** Not prototyped. It is what the yardstick is, and
  it is fast, but the instruction array reaches the same
  specialisations without a virtual call or a heap allocation per
  keyword, and with the error-only data kept apart as Blaze and
  `jsonschema` both do.
- **C1 and C11 together**, the generator as a second product from the
  start: more code before the interpreter's own gap is known.

## What was the maintainer's to decide

Answered on 2026-11-04 (`PLAN.md`, Decisions) where marked.

1. **The design:** C1 (recommended), C0, or another. Answered: C1.
2. **Code generation as a second product** (C11): whether, and when.
   Answered: a separate product, later (`PLAN.md`, stage 10).
3. **smalti-json's API**, through stage 2's route: the number view
   (with round 177's kept literals) and the value ids. Separately,
   whether the parse's fixed cost per small document is worth a
   smalti-json round of its own: it decides the `total` rows of the
   keyword micro-benchmarks.
4. **The error representation** in error mode, with open question 4
   (the output format). Answered: lightweight records, the message
   built when read, and an option for the standard output format.
5. Nothing recommended here needs new `unsafe` or a new dependency.
