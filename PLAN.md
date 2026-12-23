# Plan

What is current: the goal, where things stand, how a step is judged, the
stages and their sequence, the decisions in force and the open questions.
Each step is a commit; once measurement starts (stage 3), each step is
also a round in `METRICS.md`. This file is updated as steps finish or
change. The rules themselves are in `AGENTS.md`.

## The goal

**Faster than the Rust `jsonschema` crate wherever possible, without
giving up safety** (Decisions, 2026-11-04; `AGENTS.md`, goal 1). Speed is
never bought with `unsafe` that has no machine-checked proof.
- **The yardstick** is `jsonschema` at a pinned version, as its defaults
  configure it, built without network code. Its compile-time validators
  are a column beside it, not timed until the runtime mode is faster
  than its runtime validator on validation alone (Decisions,
  2026-11-07).
- **The drafts:** 2020-12, 2019-09 and 7, each translated into the same
  internal form by a front end of its own (stage 4c). Every comparison
  sets the same draft on both sides.
- **The validator's build that counts** is the one on smalti-json's
  opt-in build (its counted build); the one on smalti-json's default
  build is measured beside it.
- **What is timed:** parse, validate and total, separately, with each
  schema compiled once and reused, in two modes (verdict only, every
  error), on Zen 3 and on the Odroid N2's Cortex-A73 and Cortex-A53, by
  median; a round times Zen 3 and the A73 alone, the A53 being a goal
  table's unscored column since 2026-11-19 (Decisions).
- **What is scored:** validate and total. Parse is reported, unscored: it
  is smalti-json's, and scored there. `jsonschema`'s keyword micro cases
  count as one cell per core and phase.
- There is no target ratio; every gain counts, past `jsonschema` too.

`AGENTS.md` defines what is compared ("Goals") and how a change is
scored ("How a change is judged"). **The goal table is measured on every
core** (stage 5; `METRICS.md`, rounds 12, 19, 31, 66 and 84). In the table
before publication (round 84, 2026-12-23; the counted build, Zen 3 and the
A73) json-schema-check takes 0.95 to
1.05 times `jsonschema`'s time to validate for the verdict, 0.90 to 0.97
times with every error and 0.45 to 0.54 of it in total with the parse; its
generated code takes 0.31 to 0.36 on validation and 0.36 to 0.40 in total.
On master of 2026-12-17 (round 66) it took 1.01 to 1.20 times
`jsonschema`'s time to validate for the verdict and 0.90 to 0.95 times
with every error (round 31: 1.56 to 1.65 and 1.29 to 1.31; round 12,
before stage 6: about three times and 2.3 to 2.5 times), and 0.62 to
0.70 of its time in total with the parse, which is faster on all but
tiny instances. Read by mode (Decisions, 2026-12-17), it is faster than
`jsonschema` on validation alone with every error on Zen 3 and the A73,
and not for the verdict, at parity on Zen 3 and behind on the A73, so
the condition of 2026-11-07 that held stage 10 is not met; the hold is
lifted all the same and stage 10 starts (Decisions, 2026-12-17, the
maintainer's). The README states round 84's figures, by rules fixed before
it was timed.

## Where things stand (2026-12-18)

- **The validator** (commits 95e7627 and 96bec6e; stage 4b, merged
  2026-11-05): every draft 2020-12 keyword, `$dynamicRef` and
  `unevaluated*` included, and since stage 4c (merged 2026-11-07,
  `METRICS.md` round 11) every keyword of drafts 2019-09 and 7, read by a
  front end per draft into the same internal form, 240 code lines (4.7%
  of the source); `$ref` within the document, to the bundled
  metaschemas and to loaded files, never fetched; `format` as an
  annotation; `pattern` through es-regex behind `ecma::Pattern` since
  stage 8 (round 16), ECMA-262 with the `u` flag in full, simple shapes
  matched by string operations; the CLI, with `--output` for the
  specification's standard output. The schema is compiled into one
  instruction array
  (C1, with stage 4b's six steps), errors are lightweight records whose
  texts are built when read, and the bundled metaschemas are parsed once
  per process. Numbers decide on their exact value (stage 1): on the
  `f64` where it decides, and where it does not on the literal, or for a
  float that keeps none on its `f64`'s shortest spelling, which since
  smalti-json's round 182 is its exact value; no instance is parsed
  twice (round 10). `#![forbid(unsafe_code)]`.
- **The suite** (JSON-Schema-Test-Suite at 245a45a, each draft's
  directory and its in-scope `optional/` files, every case's schema
  compiled as its draft), each skip with its reason in its draft's list
  (`tests/suite/skips.txt`, `skips-draft2019-09.txt`, `skips-draft7.txt`):

  | draft | pass | fail | skipped | skipped for |
  |---|---:|---:|---:|---|
  | 2020-12 | 1424 | 0 | 36 | 36 `optional/dependencies-compatibility.json`, draft 7's `dependencies` |
  | 2019-09 | 1383 | 0 | 36 | 36 `optional/dependencies-compatibility.json` |
  | 7 | 1037 | 0 | 0 | -- |

  2020-12's 1424 are stage 4b's 1403, `optional/cross-draft.json`, run
  since stage 4c (Decisions), and the 20 cases with Unicode property
  escapes (`\p{Letter}`, `\p{digit}`; 14 in each other draft), skipped
  while regex-lite was the engine and passing since stage 8 (round 16).
  All 432, 421 and 295 test schemas written
  for each draft also validate against its metaschema. `tests/golden.rs`
  pins the output (every error, every annotation, in order) by two
  hashes, 2020-12's and the other drafts' (both changed by stage 8, for
  those cases' groups alone).
  `tests/output.rs` runs the suite's 2020-12 `output-tests/` (3 pass;
  `readOnly.json` skipped, meta-data annotations are not reported) and
  checks every 2020-12 suite case's standard output against the
  specification's output schema. Not run: `optional/format/` and
  2020-12's `optional/format-assertion.json` (format is not asserted),
  draft 7's `optional/content.json` (content keywords are not
  asserted), the other drafts' `output-tests/`, and the suite's
  `annotations/`.
- **Six wrong verdicts, fixed by stage 1** (`FINDINGS.md`, 1; pinned in
  `tests/edges.rs`, `numbers_as_written`). Until its round 182
  smalti-json kept an ordinary float as its correctly rounded `f64`
  alone, so the digits these keywords decide on were gone before the
  validator saw them:

  | schema | instance | right | before stage 1 | why |
  |---|---|---|---|---|
  | `{"maximum":0.1}` | `0.1000000000000000000001` | invalid | valid | rounds to the `f64` of 0.1 |
  | `{"multipleOf":0.1}` | `0.1000000000000000000001` | invalid | valid | same |
  | `{"const":0.1}` | `0.1000000000000000000001` | invalid | valid | same |
  | `{"minimum":100000000000000000000000000000000000000001}` | `1e41` | invalid | valid | `1e41` reads as the nearest `f64`, above 10^41 + 1 |
  | `{"type":"integer"}` | `1e-400` | invalid | valid | reads as `0.0` |
  | `{"multipleOf":7}` | `1e-400` | invalid | valid | same |

  The suite has no such case. smalti-json's round 177 (`547696c`) added
  the opt-in parse option that keeps every number's literal text, which
  stage 1 used where a float could not decide; since its round 182
  (`dc9414b`) the default parse keeps the literal wherever the `f64`
  cannot stand for it, and neither the option nor a second parse is
  needed (round 10).
- **Workaround code** for what smalti-json lacks (`FINDINGS.md`, 2-8):
  number forms and exact comparison (`src/num.rs`, about 550 lines with
  tests), deep equality (`src/equal.rs`), JSON Pointer
  (`src/pointer.rs`), subschemas named by pointer for want of a value
  handle (`src/schema.rs`), and throw-away documents for
  `propertyNames`. No bug was found in smalti-json. smalti-json's round
  178 (merged 2026-11-04) has the helpers for most of it (JSON Pointer,
  `number_cmp`, `is_integer`, `json_eq`, value ids); the validator has
  not moved onto them yet (stage 2's second half; `METRICS.md`, round
  12).
- **Performance: the first goal table** (stage 5; `METRICS.md`, round
  12; `bench/README.md`): json-schema-check `b102077` on smalti-json's
  opt-in build (counted) and its default build against `jsonschema`
  0.60.2's defaults, every cell of the regrown sets (406 tuning and 299
  held-out cases, 704 agreeing on every verdict), on Zen 3, the A73 and
  the A53. On the tuning set the geometric mean `r` is 2.92, 2.88 and
  2.90 on the verdict path (Zen 3, A73, A53), 2.54, 2.30 and 2.27 with
  every error, 0.99, 1.07 and 1.14 in total with the verdict and 1.10,
  1.14 and 1.21 with every error; the distance to parity under the
  score is +640.61, +642.83 and +696.33 over 1,294 cells, and 444, 426
  and 385 cells are faster than `jsonschema`, nearly all of them total
  rows. On the held-out set: 2.88, 2.86 and 2.89 on the verdict path,
  0.77, 0.86 and 0.92 in total. The parse takes 0.48 to 0.58 of
  serde_json's time (twice it on the keyword cases' tiny documents),
  compilation 0.62 to 0.82 of `jsonschema`'s. The noise of every layout
  is committed (`bench/noise/`), and the table's cells were the score
  baseline (`bench/baseline/`) until round 19's replaced them. The
  profile of the validate rows puts most of the
  gap in the frame each subschema evaluation takes, the regex engine and
  the object keywords (round 12's leads; stage 6). Before: stage 4b
  took the verdict path's `r` on the old sets from 12 to 14 to about
  2.35 on every core (rounds 3 and 4). The compile-time validators'
  column is not timed (Decisions, 2026-11-07).
- **The sets regrown** (stage 4c; `METRICS.md`, round 11): with drafts 7
  and 2019-09 the tuning set holds 406 cases and the held-out set 299
  (from 91 and 5), 704 of the 705 agreeing on every side. First measured
  on Zen 3 (the counted build, `c396494`): the geometric mean `r` on the
  tuning set is 2.99 on the verdict path, 2.52 with every error, 1.02
  and 1.12 in total; the distance to parity is +667.45 over 1,294 cells.
  On the N2 (A73, A53): 2.96 and 2.94, 2.29 and 2.25, 1.09 and 1.15,
  1.14 and 1.19; +654.93 and +698.93. The sets stay unweighted by draft;
  routine A/Bs time a subsample of 237 cases and the scored rows alone
  (Decisions, 2026-11-07).
- **Stage 6's first round** (`METRICS.md`, round 13): three changes,
  one merged. Lead 2a (more pattern shapes decided without the engine,
  `7e7543a`) scores +151 to +192 in every layout of every core on the
  full sets, json-schema-check's own validate time on the tuning set
  0.87 to 0.91 of master's; merged by the maintainer's decision over a
  floor break that is not its own work. Change 1 (small subschemas
  decided by their caller) scores +31 to +53 but has losses of its own
  on every core and is to be reworked; change 2 goes with it. The noise
  of an A/B between two builds now includes each cell's placement noise
  from six placement A/As, capped at 10% (open question 17, Decisions).
- **Stage 6's second round** (`METRICS.md`, round 14): change 1
  reworked and merged (`51e0019`, 2026-11-11, by the maintainer's
  decision over the cells below; open question 18). Small
  subschemas (`true`, `{}`, assertions alone, a `$ref` alone) take no
  frame, `eval` reads the kind before it saves a register, and every
  caller is compiled as on master (`r14-q5`, `a56e208`). On the full
  sets it scores +67 to +68 on Zen 3, +53 to +60 on the A73 and +36 to
  +41 on the A53 (+58 to +59 under the next compiler), with
  json-schema-check's own validate time on the tuning set 0.94 to 0.97
  of master's for the verdict and 0.90 to 0.95 with every error; none of
  form 8's 103 losses of its own is left. 64 cells fail the placement
  exception as written: 60 show no loss by own time in two layouts of a
  core, and four, the A53's total rows with every error of the four
  bound cases, are 12 to 18% slower in both, as the same rows are in two
  sessions of builds that behave as master does. Change 2 on it
  (`r14-callb`, `8d10b9b`) scores +3 to +19 under the pinned compiler
  but loses on the A53 under the next (-3.6 on the routine sets), on
  the verdict rows of whole schemas (`whole/citm`, the `traefik` file
  providers); it stays parked, to be reworked for the A53. A reading of
  flagged cells by own time, proposed in place of the exception's
  tests, was adopted on 2026-11-11 (open question 19, Decisions).
- **Stage 6's third round** (`METRICS.md`, round 15): change 2
  reworked for the A53 in four forms and judged; not merged. What the
  A53 lost in round 14 was measured in the binaries that lost: not the
  chooser's jump but instruction-cache refills (on `whole/citm` 6 and
  14 times master's, for 1.8% fewer instructions), the frame's function
  lying 38 KB from `op`, on the cache sets of `op` and `member`, in a
  build linked as one module. The fourth form (`r15-calld`, `fff5111`)
  is change 2 as parked with one reference more: the root of a schema
  with a dynamic scope takes the frame's function, which so lies beside
  `op`. On the full sets it scores +11.8 to +19.0 on Zen 3 (+25.1 and
  +17.9 under the next compiler), +18.4 and +27.7 on the A73 (+4.1),
  and -2.2 (d16) and +34.3 (f64) on the A53 (+0.02 under the next
  compiler, where change 2 as parked scored -3.2 and -3.6); its own
  validate time on the tuning set is 0.95 to 0.98 of master's on the
  verdict and 0.96 to 1.00 with every error. It is not merged, because
  the A53's score in d16 is negative and four tuning cells are losses
  by the rule of 2026-11-11: one its own (a `false` root on the A73,
  2.4 ns at the entry point), three on rows that builds of the same
  behaviour move as far. No held-out cell is a loss. Next for it: a
  form that decides a boolean root before the evaluator is built, then
  the judgement again; the A53's d16 score follows where a build's
  functions fall, which no form of change 2 controls.
- **Stage 8's round** (`METRICS.md`, round 16): es-regex, the
  maintainer's ECMA-262 engine, behind `ecma::Pattern` in place of
  regex-lite; merged on 2026-11-11 by the maintainer's decision over
  seventeen tuning cells, seven on Zen 3 and ten on the A53 (Decisions).
  A pattern is compiled and matched by es-regex, by ECMA-262's grammar
  and semantics with the `u`
  flag: lookaround, `\p{...}`, bounded backreferences and modifiers are
  accepted, a pattern that is not valid with the flag is refused, and
  the translation (`ecma::translate`) is gone. The simple shapes of
  `src/ecma.rs` stay, matched there once es-regex has accepted the
  pattern, because es-regex alone loses on the `pattern` keyword case;
  a pattern longer than es-regex's default DFA budget is for gets a
  budget of its own length. The suite's 20, 14 and 14 cases skipped for
  `\p{...}` pass; no verdict on either benchmark set changes, and no
  pattern of the suite, the sets or SchemaStore is newly refused (a
  differential of the old matcher against the new, V8 the arbiter). On
  the full sets it scores +164.9 to +177.8 on Zen 3 (+182.1 and +174.7
  under the next compiler), +160.9 and +169.9 on the A73 and +181.0 and
  +178.8 on the A53 (+40.6 and +41.7 on the routine sets under the next
  compiler); json-schema-check's own validate time on the tuning set is
  0.87 to 0.88 of master's on the
  verdict and 0.89 to 0.90 with every error, on the held-out set 0.84
  to 0.86 and 0.88 to 0.89. Seven tuning cells on Zen 3 are losses by
  the rule of 2026-11-11: six root-level keyword rows that follow where
  the work's stack lies (shown by moving the stack in one binary), and
  one small total row that other builds of the same source do not show;
  none on the A73; and ten on the A53, total rows of small keyword cases
  that builds of master's own behaviour move as far in the same
  sessions. No held-out cell is a loss, and no cell's loss is the
  change's work. Compiling a pattern costs more (the tuning
  set's 742 patterns 54 ms in all against 6.8; a schema's compilation
  1.10 of master's at the geometric mean), which the maintainer accepts
  (Decisions).
- **Stage 6's fourth round** (`METRICS.md`, round 17): the evaluator's
  functions laid together; merged on 2026-11-12 under the rule of
  2026-11-11, no flagged cell being a loss (Decisions). `op` is only a
  chooser, a jump to a function per keyword, where it held every
  keyword's code and took a frame of six registers and 520 bytes for
  every op; it names all the kinds, the rarely run ones through
  functions that only pass on; `Op`'s kinds are declared in the order
  the functions are to lie, and each entry point lies beside the
  evaluator it enters. In the harness's builds the verdict's functions
  lie in one piece of 19.2 KB on aarch64 (master 43.6) and 22.8 KB on
  x86-64 (49.5). On the full sets it scores +78.8 to +99.2 on Zen 3
  (+96.3 under the next compiler), +65.2 and +67.2 on the A73 and +56.9
  and +90.3 on the A53 (+21.7 and +22.7 on the routine sets under the
  next compiler); json-schema-check's own validate time on the tuning
  set is 0.88 to 0.90 of master's on the verdict and 0.905 with every
  error on Zen 3, 0.93 to 0.94 on the A73, 0.92 to 0.93 and 0.94 to
  0.95 on the A53, and the same or better on the held-out set. Of 88
  cells flagged in a scored layout none is a loss by the rule. A first
  frozen form (10b) was positive on every core and lost three verdict
  cells on the A73, one tuning and two held-out: with the rarely run
  kinds behind a second chooser `op`'s match fell under the 13 runs of
  cases from which LLVM builds a jump table on aarch64, and the A73
  mispredicts the tree of compares; it was withdrawn and the form
  merged names every kind. On the A53 a build of it refills the
  instruction cache less and less variably than a build of master
  (344 to 404 M over a sweep of the tuning cases against 381 to 483)
  and its validate rows move less between builds (118 rows by over 5%
  against 191); the scores between two builds of one behaviour are not
  steadier, and in about one build in two the root-level numeric
  cases' verdict rows sit 9 to 15% above master's on the A53 in d16,
  which is not explained.
- **Stage 6's fifth round** (`METRICS.md`, round 18): change 2 on
  round 17's chooser (`r18-call`, `8d724b5`), judged, and merged as
  `931d7d5` by the maintainer's decision over two A53 tuning cells
  (open question 22; Decisions, 2026-11-12). A schema object
  takes two calls, its frame (`framed`, with the loop over its ops in
  it) and `op` for each op, where it took three; `eval` only chooses,
  saving no register; the root's frame stays inlined in the entry
  points, and a `true` or `false` root is decided before an evaluator
  is built. On the full sets it scores +15.06, +6.27 and +9.74 on Zen 3
  (+7.92 and +10.91 under the next compiler), +14.26 and +17.44 on the
  A73 and +11.31 and +26.68 on the A53 (+3.74 and +8.43 on the routine
  sets under the next compiler); json-schema-check's own validate time
  on the tuning set is 0.97 to 0.98 of master's on Zen 3 and the A73
  and 0.96 to 0.97 on the A53. Of 13 cells that are losses by the rule
  of 2026-11-11, eleven follow the build by the pads timed beside them;
  two small total rows on the A53 follow the change by the reading
  written beforehand, although their validation is faster in the same
  binaries; run alone, every build of the form's source is faster than
  master on the first, and two of five are at master's level on the
  second.
- **The goal table on master after stage 6's merges** (`METRICS.md`,
  round 19; json-schema-check `bf3ebe0`, with `jsonschema` 0.60.2, the
  compilers, the sets, the data and smalti-json as in round 12, so that
  the two tables compare directly): on the tuning set the geometric mean
  `r` is 1.83, 1.93 and 1.92 on the verdict path (Zen 3, A73, A53;
  round 12: 2.92, 2.88, 2.90), 1.62, 1.56 and 1.54 with every error,
  0.79, 0.84 and 0.89 in total with the verdict and 0.83, 0.87 and 0.95
  with every error; the distance to parity is +119.65, +161.39 and
  +209.51 over 1,294 cells (+640.61, +642.83, +696.33), and 619, 623 and
  589 cells are faster than `jsonschema` (444, 426, 385). On the
  held-out set 1.79, 1.87 and 1.87 on the verdict path, 0.60, 0.65 and
  0.70 in total. json-schema-check's own validate time is 0.62 to 0.68
  of round 12's on every core; `jsonschema`'s, the same code, is within
  0.4% of it but for Zen 3's parse and total rows (2.6% faster).
  Compilation is 9 to 10% dearer (es-regex, accepted). By the profile
  of the validate rows what is left lies in the object keywords (26 to
  31% of the validate gap), the frame (22 to 23% with every error, 17
  to 20% for the verdict) and smalti-json's document access (16 to
  21%); es-regex's matching is under 0.1% of it and no longer a lead
  (stage 6, "Next"). The score baseline held this table's cells
  (Decisions, 2026-11-13) until round 31's replaced them; the noise
  files stay round 12's.
- **Stage 6's sixth round** (`METRICS.md`, round 20): lead 3, the
  object keywords; merged on 2026-11-14 under the standing rule of
  2026-11-11 (form G, `4f4ee6b`, on master as `d67ac68` with a commit
  of comments; Decisions). A member of an object without
  `patternProperties` is decided in the pass over the members, in both
  evaluators, its one subschema entered from there; an object with
  `required` or `dependentRequired` is an op of its own kind
  (`Op::Required`), chosen when the schema is compiled, whose verdict
  pass is master's; the deferred-member buffer holds `Option`s. On the
  full sets it scores +63.51, +88.27 and +73.24 on Zen 3 (+70.36 and
  +70.71 under the next compiler), +60.32 and +61.77 on the A73 and
  +38.25 and +38.96 on the A53 (+18.05 and +12.33 on the N2's routine
  sets under the next compiler); json-schema-check's own validate time
  on the tuning set is 0.918 to 0.946 of master's on the verdict and
  0.927 to 0.930 with every error on Zen 3, 0.940 to 0.941 and 0.950 to
  0.953 on the A73, 0.945 to 0.952 and 0.948 to 0.968 on the A53. Nine
  cells are losses by the rule of 2026-11-11, all tuning total rows on
  the N2, and each follows the build by the form's pad timed beside it;
  no held-out cell is a loss. Two forms frozen before it were withdrawn
  for losses of their own on Zen 3: form B (the member decided in the
  one pass that also defers containers: an object whose members all
  wait, `abc-inventory-module-data`'s invalid instances, held-out cells
  among them, 76 to 81 ns) and form F (a chooser at every object, a
  nanosecond more for each object with `required`). The side task
  located round 19's one slower row: `whole/geojson`'s verdict on the
  A73 runs at 7.58 ms in two of five builds of change 2's source, round
  19's binary among them, and at 6.58 to 6.70 ms in the other three, on
  the same instructions (a predictor draw on `items_op`'s loop): no
  merge's code made it slower.
- **Stage 6's seventh round** (`METRICS.md`, round 21): lead 2, the
  reporting evaluator's frame (`r21-frame-f`: form F `83ab873` and a
  commit of comments, `ec421ac`), judged, and merged by the maintainer's
  decision over one A53 tuning cell (open question 23, Decisions). In the reporting evaluator a
  subschema keeps marks for its errors only where its ops' ranks fall
  (`REORDER` in `Sub::front`, set when the schema is compiled), the
  reporting loop is inlined in the frame, and `child` is inlined in
  every caller, which decides a `type` that holds, a muted child,
  `true`, `{}` and assertions alone itself and calls out of line
  (`kept`) only for a schema object or a `$ref` alone whose path is
  kept; the verdict's evaluator is instruction for instruction master's
  on both architectures. On the full sets it scores +66.43, +57.17 and
  +60.47 on Zen 3 (+51.97 and +67.04 under the next compiler), +51.15
  and +52.14 on the A73 and +46.61 and +40.68 on the A53 (+15.64 and
  +14.37 on the routine sets under the next compiler);
  json-schema-check's own validate time with every error on the tuning
  set is 0.863 to 0.865 of master's on Zen 3, 0.878 and 0.887 on the A73
  and 0.899 and 0.904 on the A53, the verdict's at master's. Of 14 cells
  that are losses by the rule of 2026-11-11, 13 have evidence of
  placement (Zen 3's one, a held-out verdict row, runs master's code and
  is at master's level in a control session; twelve on the N2 follow
  the build by the pads); one A53 tuning cell, `kw/any_of_multiple_types`
  valid's total with every error, follows the change by the reading
  written beforehand, although its validation is 32% faster in the same
  binaries and the same binary runs the row at 0.774 of master's in
  another session. A form frozen before it, form C, was withdrawn for a
  held-out loss of its own on Zen 3 (`ss/csslintrc` with every error, 5
  to 8%: LLVM left `child` out of line in two callers, a call more at a
  `$ref`'s target); form F runs that case at 0.95 to 0.97 of master's in
  every scored layout of every core.
- **The es-regex json-schema-check links** (`METRICS.md`, round 22):
  es-regex's master moved from `394a744` to `a8017de` (its Verus proofs
  P1 and P2, in place behind `cfg(verus_keep_ghost)`, with the code
  changes the verifier needed), and every build after it linked the new
  commit, untimed. Judged on the full sets as rounds 16 to 21 were and
  merged under the standing rule of 2026-11-11 (Decisions, 2026-11-16).
  In json-schema-check's binary five es-regex functions differ on both
  architectures: two that run at compile time, two on the lookaround
  path, which no cell of either set runs, and `Regex::is_match`, which
  runs in the 214 cases with a pattern es-regex matches (its frame's
  slots moved on x86-64; L0's anchored runs compile otherwise on aarch64
  and under the nightly); and in most layouts the move shifts
  json-schema-check's evaluator by 8 to 128 bytes. No cell is a loss by
  the rule of 2026-11-11 on any core (181, 37 and 20 flagged); the
  score is positive in four of the seven scored layouts (Zen 3's f64 and
  l64, +0.28 and +0.46; the A73's and the A53's d16, +7.03 and +29.58)
  and within what builds of one behaviour score in the other three
  (Zen 3's d16, -3.36; the N2's f64, -0.35 and -0.07); the next compiler is
  clean on every core; json-schema-check's own validate time on the
  tuning set is 0.995 to 1.013 of the base's, 0.999 to 1.001 in the
  layouts where nothing of it moved. Every Zen 3 session of 2026-11-14
  was set aside (the machine under other load) and Zen 3 was timed
  again on 2026-11-16. Since this round es-regex is pinned:
  `es-regex.pin` names `a8017de`, and `tests/pin.rs` and
  `bench/build.sh` refuse any other commit (Decisions, 2026-11-16).
- **Stage 6's eighth round** (`METRICS.md`, round 23): lead 3's
  remainder, the object keywords (`r23-objects-i`: form I `b723e43` and
  a commit of comments, `444d2e5`), merged by the maintainer's decision
  over the A53's d16 score and one A53 tuning cell (open question 24).
  In the verdict's evaluator an object
  with `required` or `dependentRequired` decides each member without
  patterns in its pass (no call of `member`), and the verdict's passes
  compare a name over 16 bytes by words inline, so that the lookup's
  loop holds no call of `bcmp`; the reporting evaluator's object passes
  are master's, instruction for instruction. On the full sets it scores
  +14.51, +16.94 and +15.43 on Zen 3 (+6.56 and +6.62 under the next
  compiler), +15.18 and +22.87 on the A73 and -4.39 and +36.19 on the
  A53 (+4.51 and +5.52 on the N2's routine sets under the next
  compiler); json-schema-check's own validate time for the verdict on
  the tuning set is 0.955 to 0.971 of master's on Zen 3, 0.953 and 0.955
  on the A73 and 0.957 and 0.954 on the A53, with every error at
  master's. The A53's d16 score is negative through its total rows
  alone (its validate cells +18.78), where master's own pad scores
  -29.16 against master in the same session; of 20 cells that are
  losses by the rule of 2026-11-11, 19 follow the build by the pads,
  and one A53 tuning cell, `kw/any_of_multiple_types` invalid's total
  for the verdict, follows the change by the reading written
  beforehand, although its validation runs master's instructions at
  master's time in the same binaries. A form frozen and judged before
  it, form G, was withdrawn for a held-out loss of its own on the A53
  (the `devinit.schema` cases with every error, 5 to 10%: G changed the
  reporting evaluator's muted object passes too).
- **Stage 6's ninth round** (`METRICS.md`, round 25): lead 2's
  remainder, judged, not merged under the rules of its day, then merged
  on 2026-11-18 under the weighted cores (below). Part 1, muted
  subschemas evaluated by the verdict's evaluator (form e,
  `r25-muted-e`: inside `anyOf`,
  `oneOf`, `not`, `if` and `contains` the reporting evaluator hands a
  schema object or a `$ref` alone to a verdict's evaluator that shares
  its depth and dynamic scope, and keeps no copy of the object passes),
  scores +5.26, +10.48 and +13.08 on Zen 3 (+17.15 and +9.29 under the
  next compiler), +12.52 and +8.85 on the A73 and +9.23 and -10.20 on
  the A53 (+0.97 and +1.27 on the N2's routine sets under the next
  compiler), its own validate time with every error 0.982 to 0.984 of
  master's on Zen 3 and the A73 and 1.001 and 0.993 on the A53, the
  verdict's at master's; it is not merged because the A53's f64 score
  is negative and seven A53 cells follow the change, three of them held
  out (`ss/omletrc` with every error, 5 to 9%): on the A53 the muted
  subtrees on the verdict's code widen a validation's instruction
  working set. Part 2, the verdict first at `kept` (2a, and a recursive
  2r) and at the object (4a), took 21 to 25% off SchemaStore's valid
  instances with every error on Zen 3 and lost 12 to 24% on its invalid
  ones (rows to 76%), in both layouts and both builds: withdrawn by the
  gate written before they were timed, as the early-stopping rule of
  2026-11-18 would have stopped them (T1).
- **Weighted cores** (`METRICS.md`, "Weighted cores (2026-11-18)";
  Decisions, 2026-11-18): the cores weigh 1 (Zen 3), 0.25 (the A73) and
  0.1 (the A53) in the score, a change passing if the weighted score is
  positive in every scored layout, and a loss blocks a merge only
  beyond 5%, 10% and 20%; `tables judge` applies it. Read again under
  it, round 25's form e scores +9.32, +11.67 and +13.08 (d16, f64, l64;
  +17.52 and +9.29 under the next compiler) with no cell that blocks,
  and was merged (`84c27fb`, its `.text` byte for byte the judged
  build's); round 23's form G would have passed (+31.96, +29.58,
  +20.31), and what it held beyond the merged form I is in form e, so
  no round is queued for it. Since 2026-11-19 (Decisions; `METRICS.md`,
  "The A53 dropped from rounds (2026-11-19)") the A53 weighs 0 with no
  bound and no round times it, Zen 3 and the A73 keeping their weights
  and bounds; goal tables keep it as an unscored column. Round 29 was
  the first round judged so.
- **Stage 6's tenth round** (`METRICS.md`, round 26): lead 4, the
  verdict's frame, judged, not merged by the rules, then merged by the
  maintainer's decision (open question 25; Decisions, 2026-11-19).
  Form kf (`r26-e-kf`, `f99c731`; on master as `r26-e-kf-rebased`):
  `is_valid` ends the verdict's evaluator without dropping its empty
  report vectors (A3), and the verdict's frame below the root checks a
  leading `type` itself (D1, in `framed`). It scores +8.50, +1.95 and
  +9.40 on Zen 3, +10.59 and +9.15 on the A73 and +3.35 and +12.75 on
  the A53, weighted +11.48, +5.51 and +9.40 (d16, f64, l64), with no
  cell that blocks; under the next compiler n23 +4.68 and n23f -0.02
  (Zen 3 alone), the one negative layout and the reason the merge was
  not clean by the rules. Its own validate time for the verdict on the
  tuning set is 0.97 to 0.99 of master's on SchemaStore's valid
  instances, 0.96 to 0.98 on its invalid ones and 0.92 to 0.95 on the
  keyword cases, on every core; with every
  error at master's. The plan's layout form (the verdict's piece within
  one way of the A53's cache) was refuted by its own fall-back; `eval`
  choosing the small kinds (B) and the typed section read late (C-a)
  were level, the branch-free index (C-b) a loss; D1 in the root's frame
  cost the A73 22% on a `false` root, and A3 alone failed the freeze on
  the N2.
- **Stage 6's eleventh round** (`METRICS.md`, round 27): lead 2's
  remainder, a verdict first that records where the verdict failed, so
  that the reporting pass skips what held; five forms screened, none
  frozen, nothing merged. Form a (the record kept by a third copy of the
  verdict's evaluator) took SchemaStore's valid instances with every
  error to 0.81 to 0.83 of master's validate time on Zen 3 (routine
  scores +15.98 and +14.81) and cost small invalid instances whose
  checked children all fail 32 to 50% (a failing check costs about 1,300
  instructions): stopped by T1, with form b. Three reworks made the check
  wait for a large instance (by its members or items, by its values
  counted at each child, counted once on the way down): each spared the
  small invalid instances and gave back most of the gain, because a
  small valid instance loses its gain under any gate that spares a small
  invalid one, a large invalid instance loses its small siblings' gains
  (5 to 10% slower under the gate on the length), and without an O(1)
  read of a subtree's size the count costs small instances 10 to 29%.
  c and e were stopped by the round's gate on invalid instances, d
  withdrawn by its located cost. smalti-json keeps that size and does
  not expose it (`FINDINGS.md`, 10); no accessor is added for this
  lead (open question 26, answered 2026-11-19).
- **Stage 6's twelfth round** (`METRICS.md`, round 28): lead 4, the
  cost order on invalid instances; form a merged. The verdict now fails
  an object with fewer members than `required` has distinct names
  before its pass over the members (`jsonschema` checks `required`
  before the members too): SchemaStore's invalid instances' verdict at
  0.79 to 0.84 of master's validate time on every core, tuning and
  held-out alike, its valid ones 0.98 to 1.01 on Zen 3 and 1.01 on the
  N2 cores; weighted +26.44, +17.54 and +14.17 in d16, f64 and l64 with
  no cell that blocks, +12.46 and +3.29 under the next compiler. Form b
  (the in-place applicators after the type's keywords below the root)
  led the screening and was withdrawn by the freeze: its out-of-line
  call cost valid instances that take it about 10 ns on Zen 3.
- **Each distinct pattern compiled once** (`METRICS.md`, round 29;
  stage 8's "Next"): merged. A schema's compile compiles each distinct
  `pattern` source and `patternProperties` key once and shares it
  between the ops that write it. `utcm-monitor` compiles in 80.5 ms
  against 133.2 ms (0.605; `jsonschema` 94.8 ms), the schemas that
  repeat a source in 0.94 to 0.95 of master's time (the tuning set's
  compile rows 318.8 to 261.4 ms in all), the rest level. The timed
  paths run master's instructions; judged by the null spread of the
  same sessions (Decisions, 2026-11-19), weighted +1.46, +4.64 and
  -0.95 in d16, f64 and l64 against nulls as low as -3.74, -4.04 and
  -6.63, Zen 3 and the A73 alone (the first round without the A53),
  no cell that blocks.
- **Stage 6's thirteenth round** (`METRICS.md`, round 30): round 28's
  lead for its form b, the late order made by the lowering; not merged.
  Form d moves a subschema's in-place applicators after its object
  keywords in the program's layout (below the root, `type` `object`
  alone, with `required`), so that the verdict runs `jsonschema`'s order
  with master's code, and the reporting evaluator evaluates twins laid
  out as before. SchemaStore's invalid instances' verdict at 0.92 of
  master's (tuning) and 0.88 to 0.90 (held-out) on both cores, the rest
  level, weighted +4.81, +8.88 and +10.26; but the held-out
  `aspire-8.0`'s valid instances lose 7 to 8% in every layout and build,
  which blocks. Three forms before it were withdrawn before timing (the
  reporting frame's code, its stack). The lead is closed.
- **The goal table on master after stage 6's rounds 20 to 30**
  (`METRICS.md`, round 31; json-schema-check `006af98`, with
  `jsonschema` 0.60.2, the compilers, the sets, the data and
  smalti-json's library as in round 19, es-regex at its pin): on the
  tuning set the geometric mean `r` is 1.56, 1.64 and 1.65 on the
  verdict path (Zen 3, A73, A53; round 19: 1.83, 1.93, 1.92), 1.29,
  1.29 and 1.31 with every error, 0.75, 0.80 and 0.85 in total with
  the verdict and 0.74, 0.79 and 0.86 with every error; the distance to
  parity is -69.10, -18.88 and +54.02 over 1,294 cells (+119.65,
  +161.39, +209.51), below zero on Zen 3 and the A73, and 682, 684 and
  652 cells are faster than `jsonschema` (619, 623, 589). On the
  held-out set 1.50, 1.56 and 1.58 on the verdict path, 0.56, 0.61 and
  0.66 in total. json-schema-check's own validate time is 0.84 and 0.80
  of round 19's on Zen 3 (verdict, every error), 0.84 and 0.82 on the
  A73 and 0.86 and 0.85 on the A53; `jsonschema`'s, the same code,
  within 1.5% of it. By the profile, rounds 20 to 29 took the reporting
  loop, more than a quarter of the object keywords' time and a third of
  the call's entry, and left the verdict's frame and smalti-json's
  document access where they were. What is left lies in smalti-json's
  document access (an API in smalti-json, open question 27, closed on
  2026-11-25 with no API), the verdict's frame, the reporting evaluator's
  frame and the object keywords' remainder (stage 6, "Next"). The score
  baseline holds this table's cells (Decisions, 2026-11-13); the noise
  files stay round 12's.
- **Stage 6's fourteenth round** (`METRICS.md`, round 32): lead 2, the
  verdict's frame; form as merged (`r32-as-merge`, `9f64937` and
  `c29eb3f`; Decisions, 2026-11-20). The verdict's frame below the root
  and `scalar` (a subschema of assertions alone) decide a leading `type`
  and choose the section for the instance's type by one match on its
  type, where master read the instance's node and matched its type
  twice; the verdict's frame keeps no dynamic scope (a program with one
  takes `framed_scoped`, the frame with it). SchemaStore's verdict at
  0.95 to 0.98 of master's validate time on Zen 3 and the A73, tuning
  and held-out alike, under both compilers; every error 0.99 to 1.00;
  the keyword cases level. Weighted +16.13, +8.93 and +16.28 in d16, f64
  and l64 (+19.85 and +12.51 under the next compiler), with no cell that
  blocks. Form a (the frame alone) was screened beside it.
- **Stage 6's fifteenth round** (`METRICS.md`, round 33): lead 2's
  remainder, the call's entry the keyword cases pay; sized from round
  31's profile, not built (Decisions, 2026-11-20). The four empty
  report vectors that `is_valid` builds for the verdict's evaluator
  take 3.5% of the keyword cases' verdict time on Zen 3 (2.1% on the
  A73) and 0.3 to 0.5% of SchemaStore's; taken off whole, weighted
  +1.99 on the validate cells, less than the spread of what builds of
  one behaviour score against each other in a judged session. The
  comment on the verdict's end, which said that round
  26's A3 had removed their stores with their drops, is corrected (the
  harness's `.text` unchanged).
- **Stage 6's sixteenth round** (`METRICS.md`, round 34): lead 3, the
  reporting evaluator's frame; form b judged and not merged (Decisions,
  2026-11-21). The reporting frame decides a leading `type` with its
  section by one match (form a), and `scalar_kept` checks its ops before
  it reports, reporting from the first that fails (form b, on a).
  SchemaStore's every error at 0.96 to 0.97 of master's validate time
  for valid instances and 0.97 to 0.99 for invalid ones on Zen 3 and the
  A73, tuning and held-out alike; weighted +15.05, +5.48 and +17.02 in
  d16, f64 and l64. The early-stopping rule's T2 fired at the look after
  l64 (a held-out schema's invalid instances with every error 9 to 13%
  slower in every layout, in both builds), and four cells follow the
  change. The form's pad drew a process state on Zen 3 that its
  environment, not its code, decides (about 20% on SchemaStore's
  every-error rows, not located by counters).
- **Stage 6's seventeenth round** (`METRICS.md`, round 35): round 34's
  forms' failure paths reworked; form c judged and not merged
  (Decisions, 2026-11-21). The reporting frame takes `lead_typed`'s
  match only where a subschema has a leading `type` (round 34's form sent
  every frame through it, a jump of six ends, and Zen 3 mispredicted a
  validation's indirect jumps about three times as often), and
  `scalar_report` reports a failing `pattern` or pair of equal items from
  what the check found. SchemaStore's every error at 0.96 to 0.97 of
  master's validate time for valid instances and 0.96 to 0.99 for
  invalid ones on Zen 3 and the A73, tuning and held-out alike, the
  verdict level; weighted +21.12, +17.33 and +13.53 in d16, f64 and l64
  (+14.15 and +12.98 under the next compiler), no tripwire, round 34's
  held-out loss gone. One tuning cell follows the change
  (`kw/pattern_properties` invalid with every error, 6 and 8% slower in
  f64 and l64: a failing subschema of assertions alone enters
  `scalar_report`), which the floor reserves to the maintainer; form d,
  which reports such a failure without `scalar_report`'s loop, was built
  and checked, its count under master's on that case (open question 28).
- **Stage 6's eighteenth round** (`METRICS.md`, round 36): round 35's
  form d judged and merged (Decisions, 2026-11-21). On form c, a
  subschema of assertions alone that fails at its last op for the
  instance's type is reported by `scalar_report_last`, with no loop and a
  small frame. SchemaStore's every error at 0.96 to 0.97 of master's
  validate time for valid instances and 0.96 to 0.99 for invalid ones on
  Zen 3 and the A73, tuning and held-out alike, under both compilers; the
  keyword cases level; the verdict level but for a draw of about 2% on
  master's code in Zen 3's d16. Weighted +15.71, +13.89 and +12.01 in
  d16, f64 and l64 (+11.11 and +19.11 under the next compiler), no
  tripwire, no cell that blocks; round 35's blocking cell
  (`kw/pattern_properties` invalid with every error) at master's own time
  (1.001, 0.992 and 1.008), so that open question 28 is moot.
- **Stage 6's nineteenth round** (`METRICS.md`, round 37): lead 2, the
  verdict's frame: `op`'s choice made in the frame's loop (round 26's
  D2) and `scalar`'s strings out of line; form c judged and not merged
  (Decisions, 2026-11-24). Sized on round 36's judged null pairs, read
  as `tables score` reads a change (the two together clear the null
  spread, neither alone; Decisions, 2026-11-24), and built in three
  forms: a (`scalar` sends strings to `string_op`), b (on a, `op`'s match
  inlined in the verdict frame's loops; refused by the stack bar, its
  frame two slots larger), c (on b, the loop's counts left to `op`).
  SchemaStore's verdict at 0.937 to 0.991 of master's validate time on
  Zen 3 in every layout and under both compilers, tuning and held-out
  alike, 0.989 to 1.005 on the A73; every error and the keyword cases
  level. Weighted +17.60 and +12.18 in d16 and f64 but -0.50 in l64
  (Zen 3's alone, SchemaStore's every-error cells about 1% slower in the
  form's build), +11.26 and +9.66 under the next compiler; the held-out
  `ss/vsconfig` valid's verdict 4 to 7% slower in every layout, a loss
  that follows the change.
- **Open question 27 measured** (`METRICS.md`, round 38): smalti-json's
  document access prototyped on its branch `q27-access` and measured
  through the validator; nothing merged, the API being the
  maintainer's. The type index made every keyword case 2 to 7% slower
  and was not judged; the member iterator with the integer test of
  `type` out of line (v3) judged at weighted +24.29, +14.81 and +0.07
  (+10.12 and +9.01 under the next compiler), one held-out cell a loss
  of the change; a quarter to a half of its gain on Zen 3, and more
  than half on the A73, is the integer test, which needs no API (open
  question 27).
- **Stage 6's twentieth round** (`METRICS.md`, round 39): round 37's
  form c reworked against its held-out loss; form d screened and not
  frozen (Decisions, 2026-11-24). The held-out `vsconfig` was read once
  (Decision 2026-11-09): arrays of strings whose items are `{"type":
  "string", "minLength": 1}`, each a call of `string_op` from `scalar`
  in form c (form a's part), 19 instructions more a call than master's
  inlined check; rebuilt as synthetic tuning-side cases, 3 to 8% slower
  in form c. Form d, on form c, decides a subschema that is `{"type":
  "string"}` and one string op in the verdict's `small`: the synthetic
  cases at 0.70 to 0.90 of master's time, SchemaStore's verdict at 0.95
  to 0.97 of master's validate time on Zen 3 and 0.97 to 0.98 on the
  A73 in the screening, the checks, the differential and the stack bar
  passed; its step over form c (1 to 2% on the A73 and in Zen 3's f64),
  a condition written before timing, not shown in Zen 3's d16. The
  minimal fix (form c without form a's part) was sized under l64's null
  and not built.
- **Stage 6's twenty-first round** (`METRICS.md`, round 40): open
  question 27's step 1, the integer test of `type` called out of line
  (round 38's control; `r40-int`, `3e445ee`), judged and not merged
  (Decisions, 2026-11-24). Sized on round 38's judged null pairs with
  the shares its screenings measured (its instruction count would not
  have cleared them: it moves the verdict's frames, not its
  instructions). SchemaStore's verdict at 0.969 and 0.977 of master's
  validate time on Zen 3 in d16, level in f64 and l64, 0.987 to 0.996
  under the next compiler and 0.978 to 0.998 on the A73; every error
  level on Zen 3 and 1% faster on the A73; the verdict's stack need at
  the depth bound a quarter under master's. Weighted +13.13, +2.76 and
  +0.15 in d16, f64 and l64 (+3.97 and +2.47 under the next compiler),
  no tripwire, no held-out loss; one tuning cell follows the change
  (`kw/contains` valid with every error, 6 to 8% slower in every Zen 3
  layout, at master's time timed alone), which the floor reserves to the
  maintainer (open question 29). Form b (the test out of line in the
  verdict's evaluator alone) built and read, not judged. The maintainer
  approved the cell as a recorded loss on 2026-11-25 (open question 29,
  answered; Decisions, 2026-11-25); master having moved in round 42, the
  change was made again on the new master in round 43, where its gain
  was gone: not judged, not merged (open question 30, answered: step 1
  closed without the change, the approval left unused; Decisions,
  2026-11-25).
- **Stage 6's twenty-second round** (`METRICS.md`, round 41): round 39's
  form d made again on master (`r41-d-lone`, `73b52b7`, the same source
  tree as `a51bf31`) and read against master alone. Sized on round 40's
  judged null pairs with the shares round 39's screening measured,
  +17.67, +13.24 and +12.74 over the nulls (3.10, 5.50 and 1.88); the
  merge's checks, the dump of every error, the code read, the
  differential and the stack bar passed; screened: SchemaStore's verdict at 0.949
  to 0.967 of master's validate time on Zen 3 and 0.972 to 0.973 on the
  A73, every error and the keyword cases level, weighted +5.62 in d16.
  Not frozen: one A73 tuning row timed alone past the A73's bound for
  both builds (`err/unevaluated_items`' verdict, 1.104 and 1.109), a
  freeze condition written before timing; timed after the verdict, a
  loss of the d16 build alone (f64 at master's pad, 1.040 against
  1.038; under the next compiler level; faster on Zen 3). Not judged;
  the A73's rows alone are read in two layouts from the next round on
  (Decisions, 2026-11-24).
- **Stage 6's twenty-third round** (`METRICS.md`, round 42): round 41's
  form d (`r41-d-lone`, `73b52b7`: the verdict's frame making each op's
  choice in its loops, `scalar` sending strings to `string_op`, and
  `small` deciding a subschema that is `{"type": "string"}` and one
  string op) judged against master and merged (Decisions, 2026-11-25).
  Frozen from round 41's measurements by the decision of 2026-11-24
  (`err/unevaluated_items`' verdict past the A73's bound alone in d16,
  within it in f64). SchemaStore's verdict at 0.943 to 0.975 of master's
  validate time on Zen 3 in every layout and under both compilers and
  0.970 to 0.991 on the A73, tuning and held-out alike; every error and
  the keyword cases level; round 37's held-out loss, `ss/vsconfig`
  valid's verdict, at 0.70 to 0.76. Weighted +32.01, +17.87 and +12.44
  in d16, f64 and l64 (+14.30 and +19.65 under the next compiler), the
  scored three far outside the same sessions' nulls; no tripwire, no
  flagged cell a loss, no held-out loss; the tip's builds byte for byte
  the judged ones, the merge's checks passed.
- **Stage 6's twenty-fourth round** (`METRICS.md`, round 43): open
  question 29's answer, round 40's change made again on master
  `f3121c3` (`r43-int`, `88d7021`, the same change). The merge's checks,
  the dump of every error, the code read on both architectures, the
  differential and the stack bar passed: on the new master it takes the
  frames round 40 read (the
  verdict's `framed` 0x18 bytes below its pushes against 0x58; none
  larger) and removes the same instructions (SchemaStore's verdict
  0.998 and 1.000 of master's). Sized on round 42's judged null pairs
  with round 40's measured shares, it cleared the nulls in f64 alone,
  by 0.02, and was screened: its step over master is negative in both
  of Zen 3's layouts (scores -2.95 and -1.75 in d16, below the same
  session's nulls; -0.23 and -1.33 in f64), +0.15 and +0.50 on the A73;
  SchemaStore's verdict at 1.010 to 1.023 of master's validate time in
  Zen 3's d16, level in f64 and on the A73. Not frozen, not judged, not
  merged; open question 30, answered on 2026-11-25: step 1 closed without
  the change (Decisions).
- **Stage 6's twenty-fifth round** (`METRICS.md`, round 44): open
  question 27's step 2, smalti-json's member iterator alone (round 38's
  v3 without the integer test; `r44-mem`, `ed96fda`, on smalti-json's
  branch `q27-access`) made again on master `59daf7d`, as open question
  30 recommends. Sized on round 42's judged null pairs with round 38's
  measured shares of the iterator's own step, it cleared in f64 and l64
  (+8.92 and +3.03 against 2.57 and 2.15; d16 -2.34) and was screened:
  scores -0.91 and -2.02 in Zen 3's d16, +0.43 and -0.24 in f64, inside
  the same sessions' nulls (1.83 and 0.82 at most), +0.38 and +0.68 on
  the A73; SchemaStore's verdict at 0.977 to 0.983 of master's validate
  time on Zen 3 and 0.980 to 0.990 on the A73, every error 1.010 to 1.026
  on Zen 3. The merge's checks, the dump of every error and the
  differential with two controls passed; the stack bar failed: on x86-64
  the verdict's member pass takes a frame 16 bytes larger, 32 KiB more at
  the depth bound. Not frozen, not judged. Form b (the iterator in the
  verdict's passes alone; `r44-mem-b`, `6f67bdf`) sized clear in f64 and
  l64 (+6.49, +6.20 and +4.40), built and checked, and refused by the
  same frame: not screened. Form c (form b with the verdict's member pass
  choosing its loop once an object by whether it has
  `patternProperties`; `r44-mem-c`, `afce5ed`), found in a box of trial
  builds, keeps every frame at master's or under and passes the stack
  bar; screened (+2.12 and +2.70 in Zen 3's f64, above the nulls), frozen
  and judged on the full sets: weighted +7.88, +13.08 and +5.48 in d16,
  f64 and l64 (+14.72 and +16.19 under the next compiler), the nulls
  reaching 8.05, 1.97 and 5.05; SchemaStore's valid instances' verdict
  2.1 to 3.4% faster on both cores, every error level to 0.9% faster;
  but SchemaStore's smallest invalid validations (two families of
  schemas, 11 ns) 5 to 10% slower with the change, eight tuning cells
  and five held-out ones, which the held-out guard refuses. Nothing
  merged; open question 27, answered on 2026-11-25: closed with no
  document-access API in smalti-json, the prototype kept on its branch
  (Decisions).
- **Stage 6's twenty-sixth round** (`METRICS.md`, round 45): lead 4, the
  object keywords' remainder, profiled on master (the object passes 36%
  of the verdict's samples, 43% of SchemaStore's, smalti-json's iteration
  14 points of it; the rest spread thin, the loop instruction bound) and
  sized on round 44's judged null pairs, every ceiling and the first
  form's shares far over the nulls. Six forms built; form f (`r45-seen-f`,
  `948cbce`: an object's seen slots in one word, every member decided
  without the spec's flags, each pass chosen by a function that saves no
  register) passed the checks, the code read, the differential and the
  stack bar and was screened above the same sessions' nulls on both cores
  (Zen 3 +2.01 and +1.04 in d16, +3.15 and +3.10 in f64; the A73 +0.88 and
  +0.88), SchemaStore's verdict 1.5 to 2.8% and every error 1.9 to 2.2%
  faster; not frozen: one keyword total row timed alone 6 to 7% slower for
  both builds in both layouts, master's own pad 5.3 to 5.6% slower too.
  Not judged, not merged; read with master's pad from round 46 on
  (Decisions, 2026-11-25), form f recommended for judgment there.
- **Stage 6's twenty-seventh round** (`METRICS.md`, round 46): round 45's
  form f frozen from round 45's measurements under the decision of
  2026-11-25 (the one row timed alone runs as slowly in master's pad) and
  judged against master on the full sets: weighted +6.04, +19.74 and
  +11.76 in d16, f64 and l64 (+16.10 and +17.25 under the next compiler),
  f64, l64 and the next compiler far outside the same sessions' nulls, d16
  inside master's pad's; SchemaStore's verdict at 0.953 to 0.986 of
  master's validate time on Zen 3 and 0.956 to 0.996 on the A73, every
  error 0.980 to 0.998 and 0.976 to 0.989, tuning and held-out alike;
  round 44's held-out loss, the smallest objects' invalid verdict, at 0.88
  to 0.92 on both cores. No tripwire, no held-out loss of the change. One
  tuning cell follows the change by the pads: `kw/multiple_of_integer`'s
  valid verdict, 6.6, 4.8 and 5.1% slower by own time on Zen 3 (1.2 ns of
  20; master's instructions, counted; as slow timed alone; level on the
  A73), a floor break: not merged by the rules (open question 31). The cell
  was approved as a recorded loss up to that size and form f merged on
  2026-11-25 (open question 31, answered; Decisions): its four commits made
  again on master `7567241` (`r46-f-merge`, `343cc7e`), its d16 and f64
  builds byte for byte the judged ones, the merge's checks passed.
- **Stage 6's twenty-eighth round** (`METRICS.md`, round 47): the leads
  left on stage 6's "Next" sized on round 46's judged null pairs; the
  largest realistic one, allocation with every error, built: the reporting
  evaluator's two path vectors made one, reserved for 32 segments at its
  first growth (items 3 and 5). Its first two forms were refused before
  timing by a frame 16 bytes larger (`kept`'s on x86-64, then `through`'s
  on aarch64); the third, form s (`r47-pathvec`, `03078d6`), passed every
  check, was screened, frozen and judged: weighted +36.40, +35.30 and
  +27.29 in d16, f64 and l64 (+32.42 and +27.29 under the next compiler),
  SchemaStore's validation with every error 5.7 to 6.5% faster on Zen 3
  and 4.9 to 5.7% on the A73, held-out alike, the keyword cases with every
  error 2.3 to 3.2%, the verdict level to 3% faster; no tripwire, the guard
  clean. One A73 tuning cell follows the change: `ss/linutil-tab-data`
  invalid with every error, 12.1 and 12.8% slower by own time (its many
  errors each pay `error_path`'s partition of the one path). Not merged;
  open question 32 recommends a rework first. D2 at the root (form r)
  screened and not frozen, its Zen 3 f64 scores negative.
- **Stage 6's twenty-ninth round** (`METRICS.md`, round 48): lead 1's
  remainder, the checks of smalti-json's document access that the parse
  already guaranteed, sized and not built. The type is matched once already
  (the compiler fuses `value_type`'s match with the evaluator's), and no
  safe change gains; unchecked reads inside smalti-json's accessors (the
  iterators' arena reads and every string span) are weighted +35.15, +33.43
  and +25.05 by the profile and +84.15, +84.08 and +65.62 by a measurement
  build's counted instructions, over nulls of 7.17, 2.66 and 1.80. New
  `unsafe` resting on smalti-json's rung R3. The measurement build,
  screened before the decision, scores +7.95 and +8.13 in d16 and +9.77
  and +11.12 in f64 on Zen 3 over nulls of 0.42 and 1.04, and +4.38 and
  +4.49 on the A73 over 0.17 (SchemaStore's verdict 4 to 9% faster, no row
  past a bound for both builds). Open question 33 recommended R3; the
  maintainer approved it on 2026-12-06, the proof first (open question 33,
  answered; Decisions): in smalti-json since 2026-12-14 (`17ad21c`).
- **Stage 6's thirtieth round** (`METRICS.md`, round 49): open question
  32's rework of form s (form t, `r49-pathvec`, `e1be9a7` on master
  `e3c4339`): an error keeps its path in the order it was entered, copied
  whole, and its keyword and instance locations are told apart when they
  are read. Counted first on the case that held form s back
  (`ss/linutil-tab-data` invalid with every error): 0.852 of master's
  instructions (form s 1.093). Sized on round 47's judged null pairs at
  +45.23, +47.97 and +34.44 over nulls of 2.80, 4.22 and 4.68; screened
  (Zen 3 +7.82 and +9.55 in d16, +11.11 and +8.60 in f64; the A73 +2.19 and
  +2.23), frozen and judged: weighted +51.87, +49.98 and +35.86 in d16, f64
  and l64 (+31.73 and +27.60 under the next compiler), every score far
  outside the same sessions' nulls; SchemaStore's validation with every
  error 5.5 to 7% faster on valid instances and 7 to 11% on invalid ones on
  both cores, held-out alike, the verdict level; that case at 0.81 to 0.89
  of master's own time on both cores. No tripwire; the one loss by own
  time (a held-out verdict row on Zen 3) follows the build. Merged
  (Decisions, 2026-12-06): master fast-forwarded to `r49-pathvec`, its d16
  and f64 builds byte for byte the judged ones.
- **Stage 6's thirty-first round** (`METRICS.md`, round 50): es-regex's
  pin moved from `a8017de` to its 0.1.0 release, its master `32fcbee`
  (no tag names it), as approved (Decisions, 2026-12-06), judged as any
  change is (`r50-pin`, `82cc640` on master `9e7cea9`). The dependency
  checked again: no dependency, build script, proc-macro or feature, no
  `unsafe` in any build plain rustc makes, the same licence, Unicode
  17.0.0, the toolchain 1.98.1, no API change; `src/ecma.rs` unchanged.
  No pattern of the data accepted or refused otherwise and no verdict
  changed (1,406 patterns, 42.4 million matches; the agreement check,
  the differential and the dump of every error master's). es-regex's
  matching code and json-schema-check's evaluators compile to master's
  instructions on both architectures; construction and placement
  differ. Judged: weighted -6.74, -2.82 and -5.42 in d16, f64 and l64
  (+0.29 and +0.61 under the next compiler), each inside the same
  sessions' nulls (master against its own pad -8.54 in d16); own
  validate time within 1.5% of master's in every group on both cores;
  eleven Zen 3 cells lose by own time, all following the build; no
  tripwire; compile time unchanged within the session's drift. Not
  merged by the rules: the merge test fails in all three scored layouts
  (Decisions, 2026-12-06). Then approved by the maintainer and merged
  (open question 34, answered; Decisions, 2026-12-06): the pin commit
  made again on master `270caf4` as `64817df`, its d16 and f64 builds
  byte for byte the judged ones, the merge's checks passed on the tip.
- **Stage 6's thirty-second round** (`METRICS.md`, round 51): item 4's
  remainder, the property-name lookup. Profiled on master on Zen 3 (7.6%
  of the verdict's samples, SchemaStore 9.4%; not branch bound) and
  counted: on lists of up to eight names more than half of the
  verdict's lookups miss, 98% of them with no name of the key's length.
  Six forms, each counted and sized on round 50's judged null pairs
  before any timing: an entry per length read first, with a chain to the
  next name of that length (forms b, c, e), cleared in f64 alone (+6.54,
  +6.47 and +5.76 over 4.94); the others did not. Every form that reads
  the entry in the reporting evaluator's object passes grew one of their
  recursion-path frames by 16 bytes, on aarch64 in all four built there
  and on x86-64 in three of the four built there, which freeze
  condition (5) refuses.
  Form c, whose x86-64 frames were master's, was screened in Zen 3's d16
  before its aarch64 read: +0.74 and +1.05, inside the session's nulls
  (2.22) and as its counts give on that session's scale (+0.78: the
  routine sets hold a quarter of SchemaStore's tuning cells). Nothing
  judged or merged; the lookup is parked as a lead.
- **Stage 6's thirty-third round** (`METRICS.md`, round 52): item 5's
  arrays and counts. Profiled on master on Zen 3 (the array functions
  5.8% of the verdict's samples, the verdict's `items_op` 4.9%, about
  3.1 points of it the validator's own code; the counts 0.3%, no lead)
  and counted: 97% of SchemaStore's arrays in the verdict have `items`
  alone, and 30% of their items are a `$ref` alone, three calls each to
  reach its target. Form b: the verdict's `items_op` a chooser; an array
  with `items` alone checked by `items_all`, which follows a `$ref` alone
  to its target once an array and loops on it (a `type` test, `framed`
  or `eval`); every other array master's loop, out of line with
  master's frame. Form a (the same with the general loop changed) grew a
  recursion-path frame on both architectures and was not screened; form
  u (`uniqueItems` without its vector) sized under the nulls. Form b
  sized +11.06, +10.39 and +8.56 on round 50's nulls and +2.42 and +2.37
  on the screenings' scale, screened at +5.70 / +6.43 (d16) and +1.43 /
  +2.35 (f64) on Zen 3 and +2.51 / +2.61 on the A73, frozen, and judged:
  weighted +22.84, +9.14 and +6.97 in d16, f64 and l64, each outside the
  same sessions' nulls; +11.84 in n23 and -2.11 in n23f, inside n23f's
  nulls (the form's pad +9.13 and -9.84). SchemaStore's verdict 0.966 to
  0.993 of master's own time on valid instances on Zen 3 and 0.966 to
  0.971 on the A73, every error level, the whole schemas with every error
  4 to 10% faster. Not merged by the rules: one tuning cell follows the
  change by the pads (`ss/minecraft-pack-mcmeta` valid's verdict, 5.2
  and 12.5% slower by own time in Zen 3's f64 and l64, 2.6% faster in
  d16; it holds no array and runs master's 5,651 instructions exactly),
  and n23f's weighted score is negative. Then approved by the
  maintainer and merged (open question 35, answered; Decisions,
  2026-12-07): form a's and form b's commits made again on master
  `be5026e` as `c4c923d` and `d91f7a0`, its d16 and f64 builds byte for
  byte the judged ones, the merge's checks passed on the tip.
- **Stage 6's thirty-fourth round** (`METRICS.md`, round 53): item 5's
  applicators. Round 52's profile of the same code read again (the
  applicators' own functions 4.5% of the verdict's samples, `const` and
  `enum` 2.5%) and counted: 33,750 of the tuning set's 35,952 `if`
  calls are one schema's (`ss/cloudify`, an `allOf` of 125 `if`s at each
  node, each condition a tag's `const`, one of which holds). Nine forms;
  form k decides an `if` condition that is exactly a tag's test by a
  dispatch of one branch, and an `allOf` of such `if`s passes over the
  entries the dispatch rules out, each an op kind of its own, so that
  `if_op` and `all_of` stay master's; where annotations are collected,
  and within 20 levels of the depth bound, the condition is evaluated
  as before. Forms f and g failed the stack bar, form h the aarch64
  frame read. Form k sized +26.73, +26.64 and +21.19 on round 50's
  nulls and +8.17 and +8.23 on the screening's scale, screened at
  weighted +10.89 and +12.91 (d16) and +9.58 and +9.07 (Zen 3's f64),
  frozen, and judged: weighted +26.18, +30.90 and +21.28 in d16, f64
  and l64, +16.26 and +23.38 under the next compiler, each outside the
  same sessions' nulls; SchemaStore's valid verdict 0.970 to 0.987 of
  master's own time on Zen 3 and 0.969 to 0.974 on the A73, every error
  0.974 to 0.984, `ss/cloudify` at a fifth of master's time. Not merged
  by the rules: one held-out cell follows the change
  (`ss/abc-supply-plan-14.3.0` invalid's verdict, 6.7% and 7.6% slower
  by own time in Zen 3's d16 and f64), which the guard answers with
  reject or rework; the same family's tuning versions from 11.0.0 on
  lose 2 to 9% on their invalid instances, objects that hold none of the
  conditions' tags. Next: the rework, counted and sized on those tuning
  cases.
- **Stage 6's thirty-fifth round** (`METRICS.md`, round 54): round 53's
  form k reworked against its held-out loss. Counted function by
  function on the tuning set's `ss/abc-supply-plan` invalid sets, form k
  walks an object that holds neither tag four times an `allOf` (master
  twice), its instructions nearly master's (+1.8%) while its own time is
  4 to 6% above master's there. Form n (`r54-app-n`, `4d250fb`, on form
  k) reads the tag and the type once an `allOf` and, where only the
  verdict is wanted, evaluates an exact entry as its `then`, with no
  frame of its own; the reporting evaluator keeps form k's loop. Counted
  10.8% below master on those sets, sized +29.90, +29.72 and +23.67 on
  round 50's nulls and +8.61 and +8.43 on the screening's scale; its
  checks, the stack bar, the frames on both architectures, the
  differential and eight controls pass. Screened at weighted +11.81 and
  +11.78 (d16) and +9.02 and +11.35 (Zen 3's f64), frozen, and judged:
  weighted +28.55, +36.56 and +24.46 in d16, f64 and l64, +20.09 and
  +35.24 under the next compiler, each outside the same sessions' nulls;
  SchemaStore's valid verdict 0.965 to 0.984 of master's own time on Zen
  3 and 0.963 to 0.972 on the A73, invalid 0.964 to 0.993 and 0.970 to
  0.979, every error 0.975 to 0.982 and 0.968 to 0.981; round 53's
  held-out cell at 0.905 to 1.002 on Zen 3. No tripwire; Zen 3's six
  losses by own time follow the build by the pads. Merged by the rules
  (Decisions, 2026-12-08): forms f, g, h, k and n made again on master
  `12274ac` as `d02ea3f` to `b0d71d0`, the d16 and f64 builds byte for
  byte the judged ones, the merge's checks passed on the tip.
- **Stage 6's thirty-sixth round** (`METRICS.md`, round 55): item 5's
  `const` and `enum`. Sized again on master: 2.65% of the verdict's
  samples (3.02% on SchemaStore's cases), as before round 54's form n,
  which took none of them; 42% of the verdict's `scalar` calls on
  SchemaStore's tuning instances are a subschema of one `const` or
  `enum` with a `type` before it at most. Numbers, item 5's last part,
  are not worth a round (a form would have to take about 62% of all
  their work to clear d16's largest null). Four forms; form d
  (`r55-ce-d`, `b433c4b`) decides such a subschema by one function,
  `ce_lone`, called in tail position from the verdict's `small` and
  from the reporting evaluator's while nothing is reported, and in
  `scalar_kept` itself where errors are reported; form c, the same with
  the reporting side in a function of its own, failed the stack bar
  (two reporting frames on the recursion path 16 bytes larger on
  x86-64). Form d sized +14.74, +13.68 and +10.67 on round 50's nulls
  and +3.10 and +2.79 on the screening's scale; its checks, the stack
  bar, the frames on both architectures, the differential and its
  controls pass. Screened at weighted +6.82 and +4.46 (d16) and +2.03
  and +4.52 (Zen 3's f64), frozen, and judged: weighted +18.96, +5.86
  and +8.44 in d16, f64 and l64, +15.44 and +9.28 under the next
  compiler, each outside the same sessions' nulls; SchemaStore's valid
  verdict 0.970 to 0.992 of master's own time on Zen 3 and 0.983 and
  0.984 on the A73. Not merged by the rules: one held-out cell follows
  the change (`ss/settings.job` valid's verdict, 9.4% and 5.6% slower
  by own time in Zen 3's d16 and l64, 3 to 5 ns), which the guard
  answers with reject or rework; the tuning set holds no version of
  that schema and no row that loses as it does, so there is nothing to
  aim a rework at.
- **Stage 6's thirty-seventh round** (`METRICS.md`, round 56): the
  leads ranked again on master, both cores. The validate gap is +162.57
  on Zen 3 and +179.67 on the A73 (round 45: +218.26 on Zen 3); the
  frames of both evaluators hold 75% and 80% of it, spread over many
  functions, smalti-json's document access 57% and 53%, the object
  keywords 26% and 22% (overlapping). Item 1 waits for R3, the frames
  have no design on hand, the lookup none that keeps the reporting
  frames. A new lead: the literal pattern shapes (4.6% of SchemaStore's
  valid verdict time on Zen 3, 4.4% of its instructions, work
  `jsonschema` pays too). Form c (`r56-lit-c`, `80ef79a`) compares their
  bytes against a byte set a class, in variants of its own; counted at
  +3.69 and +3.39 and sized over every null on both scales; its checks,
  the stack bar, the frames on both architectures, a pattern
  differential and five controls pass. Screened under the nulls (Zen 3
  +0.81 and +1.91 in d16 against 1.52, +0.97 and +1.04 in f64 against
  1.04; SchemaStore's valid verdict 0.998 and 0.982 of master's own
  time, the A73 0.987): its gain was the quarter of the shapes'
  instructions it removed, no more; not frozen, nothing judged. The
  validator's own bounds checks (2.6% of SchemaStore's valid verdict)
  clear their ceiling; removing them is new `unsafe`: open question 36.
- **Stage 6's thirty-eighth round** (`METRICS.md`, round 57): the
  validator's own bounds checks by safe means, open question 36's first
  step. Counted on master by instruction, the checks are 4.91% of the
  verdict's instructions and 3.77% of every error's, most of them where
  a subschema's sections are read (two checks a section). Form a
  (`r57-bounds-a`, `779e9ba`) reads the sections through a window of 64
  ops taken with one check, each section's offset and length a `Span`
  below 32, so that the compiler proves the section in range, and
  passes the subschema down to the functions that read it; of three
  earlier versions the first sized under the nulls and the others each
  grew a recursion-path frame. Counted at 0.968 of master's verdict
  instructions and 0.977 of every error's (37.4% and 32.4% of the checks
  removed), sized +23.72, +21.91 and +16.71 on round 50's nulls and
  +4.35 and +3.92 on the screening's scale; its checks, the stack bar,
  the frames on both architectures, the differential and eight controls
  pass. Screened at weighted +1.29 and +1.45 (d16) and +3.40 and +3.05
  (Zen 3's f64), frozen, and judged: weighted +4.72, +11.59 and +8.31 in
  d16, f64 and l64, +12.71 and +14.45 under the next compiler, each
  outside the same sessions' nulls, 20 to 53% of what the count sized;
  SchemaStore's valid verdict 0.978 to 0.984 of master's own time on Zen
  3 and 0.970 to 0.973 on the A73, every error 0.967 to 0.989 and 0.980
  to 0.995. No tripwire; Zen 3's one loss by own time
  (`ss/pre-commit-hooks` invalid's verdict, 21 ns) follows the build by
  the pads. Merged by the rules (Decisions, 2026-12-09): the tip's d16
  and f64 builds byte for byte the judged ones, the merge's checks
  passed on the tip. What is
  left of the checks (3.16% of form a's verdict instructions and 2.63%
  of every error's, mostly the narrow object passes' and `get`'s) is
  open question 36's.
- **Stage 6's thirty-ninth round** (`METRICS.md`, round 58): the frames
  lead (items 2 and 3), counted on master by the function around each
  instruction and by shape. The verdict's frame is 8.86% of the
  verdict's instructions (108 of its own a frame), and half of its
  frames (81% on SchemaStore's valid instances) run one op after their
  leading `type`; 73% of the reporting frames do. Form b (`r58-one-b`,
  `394e79c`) gives a schema object whose frame runs at most one op for
  an instance of any type a table of that op by value type, in `Sub`'s
  padding, and both evaluators' `framed` only choose: such an object's
  op runs from `one`, without the frame's loop or its saved registers,
  the reporting `one` leaving to the frame what the frame reports or
  records. Counted at 0.964 of master's verdict instructions and 0.959
  of every error's, sized +49.73, +48.90 and +38.28 on round 50's nulls
  and +9.60 and +9.33 on the screening's scale (form a, the verdict's
  part alone, half of it); its checks, the stack bar, every function's
  frame on both architectures (once `detached`'s two contexts were split
  into functions of their own), the differential and eight controls
  pass. Screened (Zen 3 +8.61 and +8.37 in d16, +6.85 and +6.56 in f64;
  the A73 +2.16 and +2.40), frozen, and judged, the A73's sessions run
  before Zen 3's screening for want of a Zen 3 window and read for T1
  alone until the freeze: weighted +47.79, +39.43 and +47.21 in d16,
  f64 and l64, +43.91 and +43.48 under the next compiler, 81 to 123% of
  the count's sizing; SchemaStore's valid verdict 0.941 to 0.956 of
  master's own time on Zen 3 and 0.958 to 0.962 on the A73, every error
  0.944 to 0.960 and 0.956 to 0.961. No loss, no tripwire. Merged by
  the rules (Decisions, 2026-12-10): the tip's d16 and f64 builds byte
  for byte the judged ones, the merge's checks passed on the tip. What
  is left of the frames: the two-op frames (`minItems` with `items`,
  almost all in the whole schemas' cases), the objects the table leaves
  out (`unevaluated*`, a dynamic scope, a leading `integer` without
  `number`), the root's frame and the call's entry.
- **Stage 6's fortieth round** (`METRICS.md`, round 59): smalti-json's
  U3, the unchecked arena read at a container's slot and string read in
  its accessors under `--cfg smalti_unchecked` (its rung R3, proven on
  its branch `r3-wf`, `9b3a977`), judged through the validator, as open
  question 33's answer asks. Three questions settled first by the rules:
  this crate's counted build already passes the flag on x86-64 (Decision
  2026-11-04), so nothing in it changes; the comparison is master's code
  with smalti-json `c505c1f` (round 58's judged binaries) against the
  same code with `9b3a977`; the move is judged by this crate's rules as
  a change here would be, which does not judge U3 for smalti-json. The
  dependency checked again (no dependency, toolchain, licence or API
  change; two new `unsafe` blocks, both U3's, proven, opt-in build
  only). Counted at 0.923 of master's verdict instructions and 0.938 of
  every error's (SchemaStore 0.902 and 0.931), the branch's restatements
  master's count; sized +92.19, +92.46 and +73.00 on round 50's nulls
  and +19.25 and +18.66 on the screening's scale. Its checks (the opt-in
  tests with debug assertions too), the dump, the agreement check, the
  stack bar (none deeper, 29 rows shallower), the frames on both
  architectures, the differential (2.63 million instance runs) and three
  controls pass. Screened (Zen 3 +13.82 and +13.84 in d16, +11.74 and
  +10.85 in f64; the A73 +4.71 and +4.52), frozen, and judged: weighted
  +69.41, +60.96 and +46.79 in d16, f64 and l64, +49.51 and +38.55
  under the next compiler, 64 to 75% of the count's sizing; SchemaStore's
  valid verdict 0.921 to 0.929 of master's own time on Zen 3 and 0.904
  to 0.916 on the A73, every error 0.958 to 0.967 and 0.935 to 0.939. No
  tripwire; but four cells of one family, `ss/abc-inventory-module-data`'s
  invalid instances with every error (three held-out, one tuning), 4 to
  7% slower by own time on Zen 3 in every layout (11 to 18 ns) and
  faster on the A73, follow the change: not taken by the merge test as
  if a change here (Decisions, 2026-12-10). Nothing in the validator
  changes; `r3-wf`'s merge is smalti-json's and the maintainer's (open
  question 37), and the lead it leaves is a rework aimed at the family's
  tuning case.
- **Stage 6's forty-first round** (`METRICS.md`, round 60; branch
  `r60-quick-j`): the rework that the decision of 2026-12-11 puts before
  any exception (open question 37), the validator's reporting object
  pass changed so that smalti-json's U3 (`r3-wf`, `9b3a977`) passes the
  merge test. Diagnosed first, untimed: on the family that lost, U3 runs
  fewer instructions and no more mispredicts, but its string read puts
  one load more on the chain from a member to its subschema, and the
  pass stored and reloaded the name's pointer. Ten forms, each read
  before the next: four that look members up ahead (more work than they
  hide), one that splits the pass (a second frame on the recursion
  path) and four whose frames grew were refused; form j, kept, looks a
  member up without a call, as the verdict's passes have since round 23,
  and carries no member index through its loop. Safe code; its frames
  are smaller than master's on both of smalti-json's builds. Counted at
  0.917 of master's verdict instructions and 0.939 of every error's;
  the checks, the dump, the agreement check, the stack bar, the frames,
  the differential (with cases added for names over 16 bytes) and four
  controls pass. Judged with `9b3a977` against master with `c505c1f`:
  weighted +75.14, +63.28 and +52.29 in d16, f64 and l64, +40.75 and
  +53.84 under the next compiler; SchemaStore's valid verdict 0.912 to
  0.933 of master's own time on Zen 3 and 0.903 to 0.912 on the A73,
  every error 0.947 to 0.964 and 0.921 to 0.923; the family that lost
  level with master on Zen 3 (0.981 to 1.021) and 5 to 7% faster on the
  A73. No cell blocks, no tripwire: passed, the exception not used.
  **Landed on 2026-12-14** beside smalti-json's merge of `r3-wf`
  (`17ad21c`; Decisions, 2026-12-14): the counted build compiles U3 on
  both architectures since.
- **Stage 6's forty-second round, passed and merged** (`METRICS.md`,
  round 61; form k `c2ce286` with the record, merged as master
  `3f76179` on 2026-12-15, the merge's checks passing on it): the leads counted again on the master with U3 (`17ad21c`).
  The validate gap, from round 60's judged d16 session, is +81.90 on
  Zen 3 and +88.96 on the A73, half of round 56's; the largest
  functions of both evaluators are now the three passes over an
  object's members (a third of the verdict's instructions, a quarter of
  every error's), and a fifth of their work is worth over three times
  the same share of the next lead (+88.3, +88.3 and +69.9 against
  +26.6, +25.0 and +18.7). Taken, item 4 with the lookup round 51
  parked: each member is checked against one word that says what its
  value is checked against (a set of types, or a subschema, behind a
  `$ref` alone or not, of assertions alone or not), read with its name;
  objects that their members and `required` alone decide take passes
  that read nothing else, and the names' lengths are looked up in one
  word first. Form i, with that word beside each name in the object's
  spec, passed every untimed gate and was screened at +22.46 and +23.37
  on Zen 3, but was not frozen: `gen/unevaluated_properties`, an object
  that the plain passes leave to the general pass, ran 6 to 8% slower
  by own time in both layouts, because the general passes were compiled
  anew. Form k keeps the spec and the general passes master's byte for
  byte and holds the words in a record of its own, the plain passes'
  bits in the top of the spec's `min_len` word: 0.932 of master's
  verdict instructions and 0.918 of every error's, every untimed gate
  passed (the checks, the dump, the agreement check, the stack bar, no
  frame larger, the differential with cases of its own and its
  controls). Judged: weighted +106.41, +108.81 and +82.67 in d16, f64
  and l64, +95.98 and +88.16 under the next compiler, 102 to 106% of
  the sizing; SchemaStore's valid verdict 0.885 to 0.907 of master's own
  time on Zen 3 and 0.880 to 0.884 on the A73, every error 0.905 to
  0.911 and 0.891 to 0.898, held-out alike. Three tuning cells lose by
  own time on Zen 3, each following the build by the pads; no held-out
  loss, no tripwire: passes the merge test.
- **Stage 6's forty-third round, judged, not merged** (`METRICS.md`,
  round 62; form d `697463b`, branch `r62-scalar-d`): the leads counted
  again on round 61's master. The validate gap, from round 61's judged
  d16 sessions, is +18.36 on Zen 3 and +21.30 on the A73; a fifth of
  the scalar family's instructions (`scalar`, `small`, `eval`, `through`
  and the scalar checks) sized largest (+27.0, +25.7 and +19.6). Taken:
  each numeric op carries the integers of `i32`'s range that its bounds
  hold, found when the schema is compiled, so that an integer among them
  holds by its node alone; `type`'s integer test reads the node first;
  and a subschema of assertions alone that runs one op at most for an
  instance after its leading `type` is decided by a table by the
  instance's type, as round 58's schema objects are, in the verdict (out
  of line, every way out in tail position) and in the reporting
  evaluator's checks. Twelve forms; form d at 0.964 of master's verdict
  instructions and 0.956 of every error's, sized +40.70, +40.41 and
  +31.15, every untimed gate passed (the checks, the dump, the agreement
  check, the stack bar, no recursion-path frame larger on x86-64 or
  aarch64 in either build, the differential with cases of its own and
  its controls). Screened at +11.58 and +12.96 on Zen 3 and +3.01 on the
  A73, frozen, and judged: weighted +49.95, +49.68 and +36.17 in d16,
  f64 and l64, +43.60 and +25.16 under the next compiler, 116 to 123% of
  the sizing; SchemaStore's valid verdict 0.947 to 0.965 of master's own
  time on Zen 3 and 0.948 to 0.959 on the A73, every error 0.946 to
  0.960 and 0.950 to 0.962, held-out alike. Not merged by the rules: the
  schema.org schemas with every error run 1.027 to 1.124 of master's
  own time on Zen 3 in d16 and l64 with fewer instructions (0.935 to
  0.994 in f64 and n23f, level on the A73), and two of their cells
  follow the change by the pads, `ss/schema-org-action` valid (held-out;
  1.109 and 1.063, the form's pad 1.097 and 1.082, master's 1.009 and
  1.033) and `ss/schema-org-contact-point` valid (tuning, a floor break;
  1.113 and 1.054, the pads 1.112 and 1.067, 1.003 and 1.017). Eight
  other losses by own time follow the build; no tripwire.
- **Stage 6's forty-fourth round, passed and merged** (`METRICS.md`,
  round 63; form e `9c3657f` with the record, merged as master
  `96127c8` on 2026-12-16, the merge's checks passing on it): round
  62's form d reworked where it lost. The schema.org schemas with every error ran slower on Zen 3 in
  d16 and l64 because form d's new verdict functions put the verdict's
  object pass (`object_quick_plain`) in the op-cache sets of its `one`
  and `eval` (the row's op-cache misses 31 and 97 a validation in d16,
  master's and form d's, with the same instructions), and because the
  reporting dispatch's type test read the node first (24 to 48% more
  instructions retired in `any_of_dispatched`). Form e writes
  `object_quick` into `op`, so that the pass lies beside `eval`, and
  gives the dispatch master's test by value; the rest is form d. Counted
  at 0.959 of master's SchemaStore valid verdict instructions and 0.952
  of every error's, sized +43.05, +42.45 and +32.75, every untimed gate
  passed (the differential with round 63's own cases, 30 controls), the
  family level alone in d16 and l64 with the pads. Screened at +11.16
  and +11.28 on Zen 3 and +3.52 on the A73, frozen, and judged:
  weighted +49.18, +56.52 and +38.62 in d16, f64 and l64, +41.90 and
  +28.89 under the next compiler, 114 to 133% of the sizing;
  SchemaStore's valid verdict 0.943 to 0.964 of master's own time on
  Zen 3 and 0.946 to 0.955 on the A73, every error 0.947 to 0.957 and
  0.949 to 0.959, held-out alike; the schema.org family 0.914 to 1.031
  with every error. Four tuning cells lose by own time on Zen 3, each
  following the build by the pads; no held-out loss, no tripwire.
- **Stage 6's forty-fifth round, not frozen, not judged** (`METRICS.md`,
  round 64; form c `9d6cee2`, branch `r64-obj-c`, the record on
  `r64-merge-c`): the leads counted again on round 63's master. The
  validate distance to parity, from round 63's judged d16 sessions, is
  -14.36 on Zen 3 and -5.71 on the A73, past parity on both cores; of
  the leads with a gap behind them that the last rounds did not rework,
  the frames sized largest (+18.2, +16.4 and +12.9 at a fifth of their
  instructions). Taken where they run most: a subschema that its table
  decides for every type but an object, and whose op for an object is a
  plain pass, is marked when the schema is compiled (`Sub::obj`,
  `Sub::oi`, in `Sub`'s padding), and `framed` takes such an object
  straight into the pass (`object_frame`), in both evaluators, without
  `one`'s table, window and choice of the op. Three forms; form c at
  0.981 of master's SchemaStore valid verdict instructions and 0.979 of
  every error's, sized +16.09, +15.13 and +12.13, every untimed gate
  passed (the checks, the dump, the agreement check, the stack bar, no
  recursion-path frame larger on x86-64 or aarch64 in either build, the
  differential with cases of its own and 13 controls, one of which
  changes no outcome). Screened at +3.76 and +1.76 (its two builds) in
  Zen 3's d16, +2.86 and +3.54 in f64, and +1.48 and +1.61 on the A73,
  its sized gain (+2.99 and +2.95 on that scale); not frozen, because
  the second build's d16 score lies inside the session's largest null,
  3.23, which master and its pad gave each other (Decisions,
  2026-12-16). Every lead with a gap behind it left now sizes +2.3 or
  less on the screening's scale, below what that d16 session resolved.
  Screened again and judged in the forty-sixth round (below).
- **Stage 6's forty-sixth round, judged, not merged** (`METRICS.md`,
  round 65; form c `9d6cee2`, branch `r64-obj-c`, the record on
  `r65-merge-c`): round 64's form c screened once more, with round 64's
  own binaries, under freeze condition (0) as the maintainer changed it
  (Decisions, 2026-12-17: both builds above the session's largest null
  in Zen 3's d16 or in its f64). Screened at +5.12 and +1.54 in d16
  (largest null 2.99, the form's two builds against each other), +4.03
  and +4.42 in f64 (0.44), and +1.52 and +1.55 on the A73 (0.07); frozen
  through f64, every other condition holding, and judged: weighted
  +19.94, +17.21 and +6.54 in d16, f64 and l64, +17.22 and +17.80 under
  the next compiler, each outside its sessions' nulls; Zen 3's scores
  92%, 87% and 54% of the sizing; SchemaStore's valid verdict 0.965 to
  0.984 of master's own time on Zen 3 and 0.966 to 0.972 on the A73,
  every error 0.974 to 0.978 and 0.971 to 0.976, held-out alike. Not
  merged by the rules: the held-out
  `ss/abc-clinical-demand-forecast` 1.0.0 to 4.0.0, the invalid
  instance with the verdict, run 1.153 and 1.144 of master's own time
  on the A73 in d16 and f64 (140.5 ns against 162), the form's pad as
  slow and master's pad level, so the four cells follow the change, and
  a held-out loss means reject or rework (Zen 3: within 5% in its
  scored layouts, 1.24 to 1.26 in n23); the schema's tuning versions
  (5.0.0 to 6.0.0) stay level. One other loss by own time
  (`ss/rc3-auth-0.0.3` valid, total with every error, held-out, Zen 3)
  follows the build; no tripwire. Form c is not reworked, and stage 6's
  tuning of one lead a round ends (Decisions, 2026-12-17; "Next" below).
- **The goal table again, read by mode** (`METRICS.md`, round 66; master
  `d24ae17`, smalti-json `7238a5c`, es-regex `32fcbee`): every cell of
  both sets on every core, the A53 an unscored column. On the tuning set
  the validator takes 1.01 (Zen 3), 1.15 (the A73) and 1.20 (the A53)
  times `jsonschema`'s time to validate for the verdict, 0.91, 0.90 and
  0.95 with every error, and 0.62 to 0.70 of it in total; the distance
  to parity is -479.07, -428.29 and -347.01 (round 31: -69.10, -18.88
  and +54.02), and json-schema-check's own validate time 0.69 to 0.71 of
  round 31's on Zen 3 and the A73. Read by mode (Decisions, 2026-12-17,
  the reading of the condition): with every error it is faster than
  `jsonschema` on validation alone on both cores in every layout (the
  validate distance -13.60 to -17.42 on Zen 3, -21.52 to -30.27 on the
  A73; the A53, unscored, +5.05 in d16 and -6.07 and -6.38 in f64 and
  n23); for the verdict it is not: at parity on Zen 3 (-4.73, -2.44 and
  -2.88 in d16, f64 and l64, f64's inside its session's A/A, +0.27 and
  +6.46 under the next compiler, and within what `jsonschema`'s own
  placement moves), behind on the A73 (+15.94 in d16, -6.42 in f64,
  +14.70 under the next compiler; the A53, unscored, +27.47 to +34.71).
  The condition of 2026-11-07 is not met: stage 10 stays held and the
  compile-time validators' column untimed. The verdict's gap lies in
  SchemaStore's cells and the keyword cases on the A73, and in the
  keyword cases, the whole schemas and SchemaStore's invalid instances
  on Zen 3; with every error SchemaStore's valid instances (1.089 and
  1.069) are the one large group behind. The score baseline holds this
  table's cells (Decisions, 2026-11-13).
- **Stage 10 started; its plan written** (Decisions, 2026-12-17, the
  maintainer's: the hold lifted; `CODEGEN.md`, step 10.0): a generator
  from the compiled program to Rust for the verdict, the runtime's
  verdict for every instance, measured beside `jsonschema`'s
  compile-time and runtime validators and the interpreter, its steps
  rows 10.0 to 10.9 of the Sequence table. Open questions 38 to 42 (the
  scope, the form and place, the API, how it is measured, the N2's
  build) were answered on 2026-12-17, as recommended but for 42, where
  the N2's binaries may be built on Zen 3. **Step 10.1, the probe, is
  done and confirms the gain** (`METRICS.md`, round 67; nothing merged,
  its throwaway code on branch `s10-probe`): the interpreter's own work
  is half of SchemaStore's valid instances' verdict (50.3% on Zen 3),
  and a throwaway emitter's verdict, timed on the probe's 19 cases,
  takes 0.466 to 0.478 of the interpreter's own validate time over its
  other cases and 0.340 to 0.366 over its keyword cases in d16 and f64
  on Zen 3 and the A73, against the bars fixed before timing (at most
  0.8 and 0.6); the verdict in every error mode at 0.99 to 1.55 of the
  interpreter's on invalid instances; `jsm` still faster on validation
  alone (the generated verdict 1.28 to 2.04 times its time); 597,840
  generated lines for the sets' 534 schemas, a harness binary with all
  of them 8 to 10 GB to build, beyond the N2's memory. The go after the
  probe is the maintainer's; nothing of 10.2 is started. **The design
  was reviewed again and revised** (2026-12-18; Decisions, 2026-12-18):
  after the literature review (`CODEGEN-RESEARCH.md`), one independent
  review read the design against its sources, the code and the probe's
  emitter and counts; the plan now writes subschemas into their callers
  under a size budget, with an attribute on every generated function,
  passes an object in one of three forms, cuts a large schema's code
  into several modules, keeps every constant in a static, checks the
  depth bound at the functions on a cycle alone and leaves an instance
  whose evaluation comes near it to the runtime, and adds step 10.1b,
  a design probe that counts and builds these choices before 10.2. Open
  questions 43 (programs that read their dynamic scope left to the
  runtime) and 44 (10.1b's timed part) are answered as recommended
  (Decisions, 2026-12-18, the maintainer's). 10.1b's
  untimed part is done (`METRICS.md`, round 68): the depth flag through a
  thread-local, the table form past 8 names, parts at 3,000 lines; its
  timed part has run: its rule takes `pt`, and by the maintainer's
  decision of 2026-12-18 the default is `b2` instead, compared with `pt`
  again in 10.8. Step 10.2 is
  done (`METRICS.md`, round 69): `json_schema_check::codegen`
  (`Generator`), the hidden `codegen::rt` with its source fingerprint,
  `Send` and `Sync` asserted, `--emit-rust` and `--base-uri`, and
  `codegen-tests/` among the merge's checks; the module it writes carries
  the documents and runs the runtime, the verdict being 10.3's. The gate
  held on all 16 builds once the generator's code was kept out of the
  library's compiled module (`#[inline]`); 10.3's gate is checked the
  same way. Step 10.3's generator is built (`METRICS.md`, round 70): the
  generated `is_valid` with its analyses (the depth checked at the
  functions on a cycle, the runtime near the bound; records for
  `unevaluated*`; sharing; the inlining plan; the three object forms;
  parts of 3,000 lines; constants built once), open question 44's
  options as generator options (the default the budget at 4 KB with the
  table form past 8 names), and programs that read their dynamic scope
  left to the runtime (open question 43). Its gates passed: the suite
  through generated code; both sets' instances and 44,393 mutants under
  six designs without a disagreement; the near-bound and size-growth
  tests; the stack gate; and the size and build gate, but for the
  largest function, past the budget in 19 of 535 modules (objects'
  arms, as 10.1b found). Every harness binary is master's byte for byte
  in all 16 builds. Step 10.5 is done (round 71), and its long run
  closes 10.3: 193,894 schemas under the six designs, no disagreement.
  The differential found three generator faults (modules that did not
  build), and a design review a fourth, a wrong verdict for schemas
  whose strings hold U+27EA or U+27EB; all four are fixed. The proof
  trial (`CODEGEN-PROOF.md`) proved the deciding half
  once on a subset, for every program of it and every value, and one
  generated module after five of its printed forms were replaced: `b2`
  stays the default, 10.5b has its tree, and a proof of the generator
  is read again after 10.8.
  Step 10.5b split the generator into a deciding half, which makes a small
  typed tree, and a printing half, which decides nothing (`CODEGEN.md`,
  "Deciding and printing"). The output is unchanged byte for byte. Every
  name, number and string printed is read again and compared with the tree
  at each generation, and the differential evaluates the tree as a third
  side, so that a disagreement says which half is at fault. The trees
  alone are compared with the runtime in the merge's checks too, on 54,454
  schemas, with no module built.
  Step 10.5c wrote the printed forms that Verus refuses as it takes them, one a
  commit. The module of the proof trial is proved as the generator prints it,
  with only a proof's lines added, and all 534 modules of both sets are
  translated. One old form walked every object with `required` twice; without it
  generated code runs 5.3% fewer instructions in the mean over both sets
  (counted, on Zen 3).
  Step 10.4 made `validate` verdict first: the modules had asked the runtime
  for valid instances too. `tests/golden.rs`'s two hashes and the standard
  output's test come out the same through generated modules, and the suite,
  the near-bound schemas and the differential compare every report under
  every option, without a difference. It found that the runtime gives an
  instance that writes a key twice two verdicts in one case, which is to be
  documented (Decisions, 2026-12-19).
  Step 10.5d merged the member arms that sharing makes equal: 15% of them, as
  round 73's 73% was a fault of the script that counted. Generated code is 4%
  shorter, its largest function half what it was, and it runs 0.4% fewer
  instructions in the mean over both sets (counted, on Zen 3).
  Step 10.6 built the harness's side: `jscg` and its control in one binary
  with every schema of both sets, the same modules in a user's build, the
  goal table's session and its table. Every verdict and every report of
  generated code is the runtime's on every case of both sets, on both
  machines (`METRICS.md`, round 76).
  Step 10.7 is the first goal table (`METRICS.md`, round 77), Zen 3 and the
  A73, both sets, d16 and f64. On validation generated code takes 0.41 to 0.47
  of our interpreter's time and 0.39 to 0.47 of `jsonschema`'s runtime
  validator's, in total 0.77 to 0.84 and 0.38 to 0.42. Against `jsonschema`'s
  compile-time validators, the product's yardstick, it takes 0.42 to 0.50 of
  their time in total, 0.90 to 0.95 on validation with every error, and 1.27 to
  1.34 times it on validation for the verdict; on documents of a few bytes it
  trails them in total too (2.1 and 1.8 times on the keyword cases on Zen 3), by
  the parse. A user's build keeps most of the gain over the interpreter (0.50 to
  0.52 of its own). The leads for 10.8 were sized by rewriting the generated text
  and counting it (`CODEGEN.md`, "Steps", 10.8).
  Step 10.8's round 1 (`METRICS.md`, round 78) is a rejection: names past eight
  found by a switch on their length, +110 and +99 weighted, lost a held-out schema
  in both its forms. The generator is unchanged; the product's noise files and
  its judging by its own time are in.
  Step 10.8's round 2 (`METRICS.md`, round 79; branch `s10-8b`), `uniqueItems` by
  hash, `propertyNames` on the name and `multipleOf` with its divisor prepared, is
  judged at +79.1, +75.8 and +59.1 weighted (d16, f64, l64; counted +93.2), the next
  compiler positive and the held-out set without a loss, and breaks the floor on Zen
  3: `ss/sarif`'s total, whose parse faults in again memory glibc's allocator returned
  (with glibc's memory kept, 0.54 of the old total). The maintainer approved the floor
  break, and it is merged (Decisions, 2026-12-21).
  Step 10.8's round 3 (`METRICS.md`, round 80; branch `s10-8c`): every member
  function `#[inline]`, the plan's sizes as before, counted at +23.4 weighted, judged at
  +27.9, +20.1 and +16.4 (d16, f64, l64) but lost two held-out cells; reworked once, a
  member function `#[inline]` at one site whatever its size and at several where the plan
  writes it in, it counts +8.2 and is judged at +13.6, +3.9 and +4.8, the floor and the
  guard holding, and is merged. The lead's other half, a second walk for the containers
  put off, and the budget at 16 KB were counted and left out (Decisions, 2026-12-21). The
  profile after it shows no lead of +20 weighted that asks nothing new of a proof. An
  independent review then named three leads; counted (`METRICS.md`, round 81), ideas 1
  and 2 weigh +51.0 together, past the bar by their counters but not by the row rule fixed
  before the count, and a fourth round of the two was run as the maintainer's exception
  (Decisions, 2026-12-21).
  Step 10.8's round 4 (`METRICS.md`, round 82) is a rejection by the held-out guard:
  the pair, judged at +48.5, +47.4 and +34.1 weighted, lost seven held-out cells, and idea
  1 alone, the one rework, at +21.8, +28.9 and +25.0, two; both are dropped, the generator
  is round 80's. The maintainer then changed the held-out guard for the generator (the
  set's gain and a cap of 15%) and brought back round 78's form b and round 82's ideas for a
  fifth round, the last (Decisions, 2026-12-22).
  Step 10.8's round 5 (`METRICS.md`, round 83; branches `s10-8f` and `s10-8f1`): form A,
  round 78's form b on the present generator, is judged at +108.9, +113.7 and +86.4 weighted
  (d16, f64, l64), form B, idea 1 on top of it, at +141.8, +146.4 and +112.5, and at +31.0,
  +31.1 and +23.6 against form A; the held-out set gains as much, with no cell past the cap.
  Idea 2 changes no module once form A is in, and is replaced by it. Form B passes; form A
  had three floor cells of `ss/devinit` outside what was approved with the round, and the
  frame asks that it pass too; the maintainer approved them after the judging, and form B is
  merged (Decisions, 2026-12-22). Tuning has ended.
  Before the table before publication, stage 7's two open checks and the writing of the
  users' documents found seven defects, four of them wrong answers; all are fixed and merged
  (`METRICS.md`, "Defects found before publication (2026-12-22)"; master `9e5c1cd`).
  Step 10.9's table before publication is timed on that commit (`METRICS.md`, round 84), on
  both machines with every part sound. Generated code over `jsm`: for the verdict on
  validation about level in the counted build (0.98 to 1.05) and slower as a user builds
  both (1.21 to 1.33); 0.72 to 0.86 with every error; 0.39 to 0.50 in total. The fixes
  before it move no mean by more than 2.1%, and compiling a schema costs 2% to 3% more.
  What is left of step 10.9 is publication itself, with stage 9, the maintainer's.
- **Since round 48:** smalti-json's master moved to `c505c1f` (its 0.1.0
  release; `src/` differs from `1145f85` by one doc comment, and master's
  binaries built on it are byte for byte round 47's), and on 2026-12-14
  to `17ad21c`, which holds U3 (its rounds 184 to 200; past `9b3a977`,
  the commit judged here, its code differs in one function no build here
  calls: `METRICS.md`, round 60, "The landing"; U3 is in its 0.1.1
  release, `7238a5c`, whose `src/` is `17ad21c`'s, and not in 0.1.0);
  es-regex's checkout moved past the pin (`32fcbee`, its 0.1.0
  release), which round 49 did not build; round 50 judged the move, the
  merge test did not merge it, and the maintainer approved it (open
  question 34, answered): the pin names `32fcbee`, the commit the
  checkout beside the main one stands at. perf is usable again on Zen
  3 (`perf_event_paranoid` 2 after the restart).
- **Dependencies:** smalti-json and es-regex, both the maintainer's own,
  both path dependencies, both approved, es-regex pinned at its 0.1.0
  release `32fcbee` (`es-regex.pin`; Decisions, 2026-11-16; moved from
  `a8017de` in round 50, judged there, not merged by the merge test and
  then approved by the maintainer, Decisions, 2026-12-06, open question
  34); no crate from crates.io
  since regex-lite went (stage 8). The harness's own tree (`jsonschema` and 64
  crates under it, for measurement only) is listed in `bench/README.md`.

## How every step is judged

1. Tests (`cargo test --release`), the suite with its skip list exact,
   clippy with zero warnings, `cargo fmt --check`.
2. Once it exists (stage 7): the differential agreement with
   `jsonschema`, every disagreement explained.
3. From stage 5: the benchmark protocol and the score, noise, floor and
   held-out guard of `AGENTS.md` ("How a change is judged"), on both
   machines, with the next-compiler column for a change to the hot paths.
4. A change to smalti-json: smalti-json's own rules, in smalti-json
   (`AGENTS.md`, "smalti-json changes").
5. A commit per step; once measurement starts, a round in `METRICS.md`
   per step, negative results included.

## Stages

### Stage 1 -- exact numbers (after smalti-json round 177)

- Turn round 177's option on for schemas, and for an instance only when
  its compiled schema decides on a number's exact value (Decisions,
  2026-11-05), or a cheaper way found and measured.
- Decide on the literal's exact value wherever a number's value decides:
  `minimum`, `maximum`, `exclusiveMinimum`, `exclusiveMaximum`,
  `multipleOf`, `type: integer`, and the equality behind `const`, `enum`
  and `uniqueItems`.
- Fix the six wrong verdicts: `what_smalti_json_loses` then asserts the
  right ones, and `FINDINGS.md` 1 is closed.
- Then remove the workaround code the `f64` forced: the inference of
  which numbers are raw (`num::Num::of`) and the shortest-decimal stand-in
  for a float's literal in `multipleOf`.
- The option's parse cost is measured with the rest (stage 5);
  correctness does not wait for it.

**Status (2026-11-05): done and merged** (`METRICS.md`, round 5;
Decisions, "stage 1 is approved and merged"; merge `25c892c`).
- The six verdicts are right. A number decides on its `f64` where the
  `f64` decides (correct rounding is monotone) and on its literal where
  it does not: a tie, an integral float, `multipleOf`. A literal of at
  most 15 significant digits is its `f64`'s shortest spelling, so the
  shortest-spelling path stays, exact now for such literals. `Num::of`
  asks smalti-json for the literal instead of inferring raw numbers.
- Of three strategies measured, lazy costs least: every instance is
  parsed without its literals, and parsed again with them where a float
  cannot decide (one instance in each of two benchmark cases). It
  departs from option (b) of the decision, which kept the literals of
  every instance of a schema with number keywords from the start and
  cost more (`METRICS.md`, round 5).
- Its cost against master: Zen 3 -0.34, -0.12, -0.20 (d16, f64, l64);
  json-schema-check's own validate verdict time unchanged, every error
  about +2%, total rows +3 to +7% on tiny instances; the floor broken on
  60 small keyword cells; on the N2 -0.26 and +0.66 (A73), -0.09 and
  +1.50 (A53), total rows +3 to +15%.
- New public API: `Schema::verdict`, `Output::needs_number_text`,
  `registry::exact_parse_options`, `registry::parse_with`; the first
  three were removed again on 2026-11-06 (below).
- One known limit: a number whose exponent, as written or once its digits
  are normalised, reaches 10^36 in magnitude. Two such numbers may compare
  as equal though they differ, or as different though they are one number
  spelled twice, so the verdict may be wrong in either direction
  (`FINDINGS.md` 1; found on 2026-12-22, to be fixed after publication).
- A proposal for smalti-json (`FINDINGS.md` 1), approved by the
  maintainer for a smalti-json round (2026-11-05): reading as raw only
  the floats whose `f64` cannot stand for their literal (more than 15
  significant digits, or outside the normal range) would make every
  decision exact with no option and no second parse. Done in
  smalti-json's round 182 (`dc9414b`, 2026-11-06), which keeps such a
  float's literal beside its `f64`.

**Done and merged (2026-11-06; `METRICS.md`, round 10; Decisions, "no
second parse"): no second parse.** A float that keeps no
literal on smalti-json's default parse is a decimal of at most 15
significant digits whose `f64` is normal, or zero, so it is exactly its
`f64`'s shortest spelling (`src/num.rs`, module documentation), and
every decision is exact on that parse. The unsure record and the second
parse go, and with them three of stage 1's public functions:
`Schema::verdict`, `Output::needs_number_text` and
`registry::exact_parse_options` (`registry::parse_with` stays), an API
change the maintainer approved (open question 14). A kept literal whose
exponent is past the reader's cut takes its `f64` from its digits.
- Leads, not built: smalti-json's `number_cmp`, `is_integer` and
  `json_eq`, exact by default since its round 182, in place of parts of
  `src/num.rs` and `src/equal.rs` (`multipleOf` keeps its own decimal
  arithmetic); schemas parsed without `keep_number_text`, which changes
  how a message spells a schema's number (`1.50` as `1.5`), so the
  golden output.

### Stage 2 -- the library API round, in smalti-json

General JSON helpers move into smalti-json (Decisions, "The library/app
split"), from `FINDINGS.md` 2-7, as one smalti-json round under its rules,
after stage 1 so that number comparison builds on round 177's literals:
- JSON Pointer: following a pointer from a `Value`, and a token escaper
  (`FINDINGS.md`, 6);
- exact number comparison across smalti-json's number forms (4);
- is-integral, true for any number whose value is an integer (3);
- deep equality, numbers by value (5);
- a value handle: a `Copy` node identity and a way back from it to a
  `Value` (7);
- a public raw-literal check (2).

Each helper's name and form is an API change, the maintainer's to
approve; `FINDINGS.md` gives candidates only. Each is tested in
smalti-json, proven where it touches the reader or the arena, and
measured where it touches timed code. Then the validator moves onto them
and deletes `src/pointer.rs`, most of `src/num.rs` and `src/equal.rs`, and
the re-walks by pointer in `src/schema.rs`; `FINDINGS.md` records each
move. The move may wait for the architecture study (stage 4), whose
design decides which helpers the validator calls. `multipleOf` and every
schema keyword stay here. `FINDINGS.md` 8 and 9 are not in this round.

### Stage 3 -- the benchmark harness against `jsonschema`

**Status (2026-11-04): done** (`bench/README.md`; `METRICS.md`, rounds 1
and 3). `jsonschema` 0.60.2, default features off, its tree pinned in
`bench/Cargo.lock` and listed with every build script, proc-macro and
`unsafe` count, and the 8 crates of its compile-time validators; the
tuning and held-out sets (`bench/sets/`); the agreement check (all 96
cases agree, on every side); three binaries per machine (the counted
opt-in build, the default build, the compile-time validators); the
table and the A/A noise on Zen 3, the A73 and the A53; the score with
the micro cell (`tables`). The maintainer's answers to open questions 5,
6, 8, 9 and 10 are applied (Decisions); question 7, the pool's size,
waits for draft 7 support (stage 4c).

- **A harness crate of its own**, outside the validator's dependency
  graph, as smalti-json's `fuzz/` is: `jsonschema` is never a dependency
  of the validator, dev-dependencies included.
- **It needs the maintainer's approval of `jsonschema`'s crate list:** the
  pinned version, the features (default features off where they bring in
  network code), the whole transitive tree with checksums, and every
  build script and proc-macro in it. Fetched by a fetch script on the
  host, vendored and built offline, as `tools/fetch_deps.sh` did for
  regex-lite.
- **The protocol:** the comparison in `AGENTS.md` (phases, modes,
  compiled-schema reuse, draft 2020-12 and `format` set explicitly, the
  same verdicts), smalti-json's timing method (interleaved runs, medians,
  layouts, quiet checks), and the A/A runs that give each machine's noise
  per row.
- **The tuning set** (Decisions, "The tuning and held-out sets"):
  `jsonschema`'s own benchmark cases, if their licence allows (each file
  checked: benchmark data often comes from elsewhere), and a subset of
  SchemaStore's schemas that ship test instances.
- **The held-out set:** a second SchemaStore subset, disjoint from the
  first, chosen once by a seed. The seed, the SchemaStore commit, the
  selection script and both file lists are committed; the files are not.
- **What qualifies:** only schemas written for draft 2020-12, with no
  `$ref` outside the files fetched (nothing is fetched at run time), and
  that both sides compile. The others are listed with the reason. Many
  SchemaStore schemas use earlier drafts, so the pool's size is counted
  first; a pool too small for two useful subsets goes back to the
  maintainer.
- **Licences** are checked at fetch time: SchemaStore's repository
  licence (Apache-2.0, to be confirmed) and any file that carries its
  own terms.
- The same crate can host the differential tests (stage 7) under the same
  approval.

### Stage 4 -- the architecture study, then the chosen design

**Status (2026-11-04): the study is written, and the maintainer chose
the instruction array, C1** (`ARCHITECTURE.md`; `METRICS.md`, round 2;
Decisions). It is built step by step (stage 4b, below).
Profiles of the current design (callgrind: `perf` is unavailable on
the measuring machine), `jsonschema` 0.60.2 read from its source, a
prior-art survey, twelve candidates with their costs for the draft-07
and 2019-09 front end, and prototypes on study branches (`study-lean`,
`study-flat`, `study-flat2`) timed on the tuning set on Zen 3. The
recommendation is the schema lowered into one instruction array,
specialised step by step. Not done: the N2's cores, the next-compiler
column, the held-out set (never used to choose between designs).

Architecture is chosen first, by measurement, and only then tuned
(Decisions, "Architecture before tuning"). smalti-json's design follows
yyjson's; here the aim is a design that may beat the prior art, or one
that suits smalti-json's flat-arena document.

**Prior art**, each with its version and sources:
- `jsonschema`: a schema compiled into a tree of validator objects,
  validating `serde_json` values (to be checked against the pinned
  version's source, which stage 3 vendors);
- boon;
- ajv (JavaScript), which generates code for each schema;
- other fast validators, found by a survey and listed with sources.

**Candidate designs:**
- the schema compiled into a flat instruction array or bytecode, rather
  than boxed trait objects;
- schema-side key tables matched against a single pass over an object's
  members, which suits the arena's linear member layout;
- a boolean `is_valid` fast path, separate from full error reporting;
- annotation tracking only where `unevaluated*` needs it;
- raw-byte key comparison when keys have no escapes;
- number constants precomputed at compile time;
- schema-directed validation during parsing, without building a full
  document, where the schema allows it;
- build-time code generation for a schema known at compile time, as a
  possible second product.

**Method:**
- Two or three designs are prototyped, on throwaway branches, after the
  harness exists, on a small benchmark drawn from the tuning set (never
  the held-out set). The current design is the baseline.
- They are compared by `AGENTS.md`'s method (medians, layouts, both
  machines), with every prototype passing the suite.
- A design that needs something from smalti-json (raw key bytes, an
  escape flag, a reader driven by the schema) names it; it goes through
  stage 2's route and smalti-json's rules, its proof gate included for
  anything in the reader.
- Each design is costed for the draft 7 and 2019-09 front end (stage 4c;
  Decisions, "Drafts 7 and 2019-09 too"): how its internal form takes
  those drafts' keywords, and whether the front end stays within the
  limit of about 10% of the validator's source.
- The study is written up in `ARCHITECTURE.md`: the prior art, the
  designs, their numbers, and a recommendation. The choice is the
  maintainer's, as is any second product.

### Stage 4b -- the instruction array, step by step

The chosen design (C1; Decisions, "The design is the instruction
array"), built in the study's order, each step a change of its own:
the suite, the edge tests and the golden output (`tests/golden.rs`)
first, then an interleaved A/B in one session against the step before,
judged by the score, the floor and the held-out guard (`AGENTS.md`), on
Zen 3 and the N2. The exact-number cases of stage 1 come before the
first goal table (stage 5).

1. **C1 with its first specialisations:** the tree's evaluator replaced
   by the instruction array, with `type`-only subschemas checked inline,
   straight-line numeric bounds, `^lit` and `^lit$` patterns decided by
   a string comparison, and `required` decided before container-valued
   members are evaluated (the deferred form `ARCHITECTURE.md` recommends
   over a second pass over the names).
2. **The metaschemas loaded once** instead of on every compile (C12).
   Compilation is reported, not scored; validate and total are checked
   for regressions.
3. **Lightweight errors and the standard output format** (Decisions,
   "Errors in every-error mode"), before the next specialisations, so
   that their errors are written once, in the new form.
4. **Simple patterns without the regex engine** (C7, the rest of its
   literal shapes).
5. **Direct `oneOf` dispatch** (C9, a discriminator).
6. **Cheaper property-name lookup** (C5).

Then, in the study's order: typed numeric bounds, the static
resolution of `unevaluated*` (C3), a faster pattern engine (stage 8).
Left by round 4, done in round 6 (`METRICS.md`): run step by step on
the N2, the A53's `gen/unevaluated_properties` loss is step 6's head
hash, which let numbered names collide (`prop0` to `prop99`: 41 probes
on average); the A73's `one_of` loss is mostly step 5. The hash, now
taking the product's top bits, and `oneOf` building its first match's
annotations only when wanted are merged (Decisions, "the follow-ups of
stage 4b are approved and merged"; merge `6e48b37`). Against master they
score +1.03, +0.35 and +0.67 on Zen 3, with `unevaluated_properties` 13
to 19% faster, and on the N2 +0.20 and +0.26 (A73), +0.98 and +1.38
(A53), with `unevaluated_properties` 19 to 20% faster. The maintainer
approved them over cells flagged in two or more layouts, which the
placement rule (Decisions, 2026-11-05) does not cover: on Zen 3 one
floor cell (`kw/pattern_properties/valid`, total errors, +6.6% and
+5.9%) and one held-out guard cell where `jsonschema`'s rows moved; on
the N2 `total` rows of small keyword cases (20 on the A73, 3 on the
A53; under those rows' own noise, measured in round 7, 0 and 1).
Skipping an empty name list is not kept: its 22 instructions
bought nothing measurable. Left: the A73's `err/additional_properties`
validate verdict, +5.4% over steps 5 and 6.

**Status (2026-11-05): steps 1 to 6 are built, checked, measured and
merged** (`METRICS.md`, round 4; Decisions, "Stage 4b merged"). Against
master the six together score +62.70, +63.14 and
+63.09 on Zen 3 (d16, f64, l64), with no floor cell and the held-out
guard clean; the geometric mean `r` against `jsonschema` on the tuning
set goes from 12.15 to 2.34 (validate verdict), 4.11 to 1.39 (every
error), 4.33 to 2.00 (total verdict) and 14.98 to 0.62 (compilation),
and the distance to parity from +77.93 to +15.23. Step by step, every
step but step 4 breaks the floor in two or more layouts on some cells,
which the maintainer approved with the merge. Apart from step 1's
schema `false` with every error (33 more instructions per validation,
which step 3 more than recovers), the driver counts at most 22 more
instructions per validation on the flagged cells it was run on, most of
them none; open question 13 asks how such cells should be read. On the
N2, steps 1 and 3 one by one and steps 4 to 6 together score positive
on both cores in every layout (step 2, which changes no code that
validates, scores -0.02 to -1.20 there); steps 4 to 6 lose there on
`gen/unevaluated_properties` (the A53) and on seven small cells (the
A73), as listed above. Every output is identical to master's.

### Stage 4c -- the draft 7 and 2019-09 front end

After the chosen design is built (4b), and before the first goal table
(Decisions, "Drafts 7 and 2019-09 too"):
- **A compile-time front end per draft** that translates draft 7 and
  draft 2019-09 schemas into the same internal form 2020-12 compiles to,
  so that validation does not depend on the draft: `$schema` picks the
  front end; draft 7's `items` as an array, `additionalItems`,
  `dependencies` and `definitions`, and 2019-09's
  `$recursiveRef`/`$recursiveAnchor`, become the internal form's
  equivalents, or are refused with the reason where they have none.
- **Its size limit:** at most about 10% added to the validator's source,
  counted as non-test lines of `src/` without comments and blank lines,
  against the same design supporting 2020-12 only. A design that cannot
  stay within it, or whose validation speed would depend on the draft,
  goes back to the maintainer instead of ahead.
- **Correctness:** the suite's `tests/draft7/` and `tests/draft2019-09/`
  (and their in-scope `optional/` files), with skips listed as for
  2020-12; the scope in `AGENTS.md` grows to name each draft.
- **The benchmark sets regrow** once draft 7 is supported: the SchemaStore
  pool is counted again with draft 7 and 2019-09 schemas in it, and the
  tuning and held-out sets are extended by the same seeded procedure
  (`bench/select_sets.py`): the held-out set's selection rule stays the
  same, and the new seed, or how the existing split is extended, is
  recorded. `jsonschema`'s whole-schema cases for draft 7 (left out until
  now) qualify then too.
- Drafts 4 and 6 are not supported (Decisions, 2026-11-04).

**Status (2026-11-07): done; merged over its floor and guard flags by
the maintainer's decision** (`METRICS.md`, round 11; Decisions,
2026-11-07). The front end adds 240 code lines
(4.7%, against the limit of about 10%) and keeps validation independent
of the draft: no table the evaluator reads changes its size, the verdict
path's code is master's but for the item loop, and the same schemas run
as draft 7 and as 2020-12 take the same time on both sides. The suite
passes 1404, 1369 and 1023 cases of 2020-12, 2019-09 and 7 with no
failure (skips as listed), and 2020-12's golden output is unchanged. A
fresh review found one wrong verdict (a custom metaschema named by its
`$id` read as two drafts), fixed with its cases. Speed against master, on
Zen 3: the final form (`9202034`) scores +0.15, -0.32, +0.58 and -0.16,
-0.11, +0.07 in two rounds (d16, f64, l64), -0.55 under the next
compiler and +0.21 with its functions aligned; its own validation time
on the tuning set is within 0.6% of master's, and one floor cell
(`err/unevaluated_properties`, validate verdict, +7 to 10% in f64 and
l64) is flagged in two layouts in both rounds although it retires
master's instructions in master's cycles in a driver. On the N2, with
the specification's metaschemas in
its build (s27), it scores +1.16 and -0.46 on the A73, +0.11 and +0.28
on the A53 (d16, f64; s26, whose build bundled the crate's copies:
-0.08, -0.38, +0.39, +0.02); in both layouts the A53 breaks the guard
on one held-out cell and the floor on six `patternProperties` cases and
one other, and the A73 the floor on one total row whose parts are flat;
the A53's `patternProperties` losses moved with the bundled data alone,
and no case measured in a driver differs from master there. The sets are
regrown: 482 SchemaStore schemas, the tuning set 406 cases and the
held-out set 299, 704 of 705 agreeing, kept unweighted by draft, with a
routine subsample of 237 cases for routine A/Bs (Decisions,
2026-11-07; open question 7 stays open).

### Stage 5 -- the first goal table

- Every cell on both machines, with the noise per machine and row from
  A/A runs; the held-out table, the parse phase and compilation beside
  it, unscored.
- It names the build flags (the same on both sides), the smalti-json
  commit and build, the `jsonschema` version and configuration, and the
  compilers.
- The score baseline is written from it.
- The validator on smalti-json's opt-in build counts, against
  `jsonschema`'s defaults; the default build is a column beside it
  (Decisions, 2026-11-04). The compile-time validators' column (`jsm`)
  is left out, not built for the regrown sets, until the runtime mode
  is faster than `jsonschema`'s runtime validator on validation alone
  (Decisions, 2026-11-07), which amends the decision of 2026-11-04
  that listed it here.
- It is taken on the sets as regrown with draft 7 (stage 4c).
- No public figure comes from it unless the maintainer decides (stage 9).

**Status (2026-11-08): done** (`METRICS.md`, round 12): the goal table
on Zen 3, the A73 and the A53 (every cell of both sets, every row), the
default build beside it, the held-out table, the parse and compilation;
each machine's A/A noise per row in every layout the rules use (Zen 3:
d16, f64, l64, n23, n23f; the N2: d16, f64, n23, with the six-session
rule on its small `total` rows), committed as `bench/noise/`; the score
baseline, `bench/baseline/`; a profile of the validate rows on the
tuning set (Zen 3 and the N2) and ranked leads for stage 6. Taken before
stage 2's second half (the validator moving onto smalti-json's helpers
of its round 178), which the Sequence lists before it; stage 2 changes
code the validate rows run, so it is judged against this table. The
`jsm` column is left out (Decisions, 2026-11-07).

### Stage 6 -- performance work

- Rounds on the cells the table shows, each judged by the score, the
  floor and the held-out guard, on both machines, with the next-compiler
  column: on Zen 3 and the A73 since 2026-11-19, the A53 left to the
  goal tables (Decisions).
- Leads come from profiles of the tuning set, never of the held-out set.
- A lead that needs a smalti-json change goes there, under its rules.
- New `unsafe` and floor breaks are the maintainer's.
- **The first leads** (`METRICS.md`, round 12), by their estimated share
  of the validate gap on the three cores: the frame each subschema
  evaluation takes (28% at most; 13% for the specialised instructions
  that remove frames: a `$ref` alone resolved when compiled, scalar
  leaves, `true` and `{}` checked by their caller), the regex engine (21
  to 23%; 5% for more literal shapes, C7, the rest stage 8's), the
  object keywords (14 to 15%), the cost order on invalid instances (up to
  11 to 12%) and smalti-json's document access (7 to 10%, an API change
  there). Proposed for the first round: the specialised instructions,
  then one call per subschema instead of three.

**Status (2026-12-07): thirty-three rounds done; lead 2a, change 1's rework,
the evaluator laid together, change 2 on round 17's chooser and lead
3's form G merged (`7e7543a`, `51e0019`, `0836b58`, `931d7d5`,
`d67ac68`; change 2 by the maintainer's decision, open question 22);
lead 2's form F merged by the maintainer's decision (`ec421ac`; open
question 23); lead 3's remainder (form I) merged by the maintainer's
decision (open question 24); lead 2's remainder judged and not merged
(round 25), then its form e merged under the weighted cores
(`84c27fb`; Decisions, 2026-11-18); lead 4, the verdict's frame (form
kf), merged by the maintainer's decision over the next compiler's n23f
(round 26, open question 25); lead 2's remainder, a verdict first that
records where it failed, screened and withdrawn by its gates (round
27); lead 4, the cost order on invalid instances: `required` counted
first merged (round 28); its form b's late order made by the lowering
judged and not merged, the lead closed (round 30); the goal table
measured again (round 31); lead 2, the verdict's frame: the instance's
type matched once in the frame and in `scalar`, the dynamic scope out
of the verdict's frame, merged (round 32); its remainder, the call's
entry, sized from the profile and not built (round 33); lead 3, the
reporting evaluator's frame: a leading `type` matched once in the
reporting frame and `scalar_kept` checking first, judged and not merged
(round 34); its failure paths reworked (form c), judged and not merged
over one tuning cell that follows the change, the failure's last op
reported without the loop (form d) built and checked (round 35), and
form d judged and merged (round 36); lead 2, the verdict's frame: `op`'s
choice made in the frame's loop and `scalar`'s strings out of line,
sized on the judged null pairs, judged and not merged (round 37); its
rework against its held-out loss, a lone string subschema decided in
the verdict's `small`, screened and not frozen (round 39); open question
27's step 1, the integer test of `type` out of line, judged and not
merged over one tuning cell that follows it (round 40, open question
29, answered: the cell approved, the change judged again on the new
master); round 39's form d on master, sized on round 40's null pairs and
screened against master, not frozen over one A73 row timed alone in
d16 (round 41), then judged against master and merged (round 42); round
40's change made again on that master, sized on round 42's null pairs
and screened, its gain gone: not judged (round 43, open question 30,
answered: step 1 closed without it);
open question 27's step 2, the member iterator alone, made again on
master: as round 38 used it inside the nulls and refused by the stack
bar; in the verdict's passes alone with the frame kept, judged and held
back by five held-out cells that follow it (round 44, open question 27,
answered: no API); lead 4, the object
keywords' remainder: profiled, sized, six forms built, form f screened
above the nulls on both cores and not frozen over one keyword total row
that master's pad runs as slowly (round 45); form f frozen from those
measurements, judged and not merged over one tuning cell that follows it
(round 46, open question 31), then merged on the maintainer's approval
of the cell (open question 31, answered); the leads left sized on round
46's judged null pairs, the reporting evaluator's path vectors made one
and reserved at its first growth (form s), judged and not merged over one
A73 tuning cell that follows it, D2 at the root screened and not frozen
(round 47, open question 32); lead 1's remainder, unchecked reads inside
smalti-json's accessors, sized on the profile and on measurement builds'
counts and not built, new `unsafe`, its measurement build screened on
both cores (round 48, open question 33, answered: approved as
smalti-json's rung R3, the proof first); form s reworked so that each
error copies the path as it was entered and its locations are told apart
when read (form t), judged and merged (round 49; open question 32,
answered); es-regex's pin moved to its 0.1.0 release, judged, not
merged by the merge test, then merged on the maintainer's approval
(round 50; open question 34, answered); item 4's
remainder, the lookup: profiled, counted, six forms sized, one screened
inside the nulls, every form with a gain refused by the frame bar on
aarch64 or x86-64, nothing judged (round 51); item 5's arrays: `items`
alone checked once an array (form b), judged, not merged by the rules
over one tuning cell that runs master's instructions and n23f's
weighted score, then merged on the maintainer's approval (round 52;
open question 35, answered); item 5's applicators: an `if` condition
that is exactly a tag's test decided by a dispatch, an `allOf` of such
`if`s passing over the entries ruled out (form k), judged, not merged
over one held-out cell that follows it (round 53); form k reworked so
that the verdict reads the tag once an `allOf` and evaluates an exact
entry as its `then` (form n), judged and merged (round 54); item 5's
`const` and `enum`: a subschema of one `const` or `enum` decided by one
function in both evaluators (form d), judged, not merged over one
held-out cell that follows it, with nothing on the tuning set to rework
it on; numbers not worth a round (round 55)**
(the
second to twelfth rounds below;
the first: `METRICS.md`, round 13; approved by the maintainer on
2026-11-08: lead 1, then the ranked leads; the regex engine is left as
it is this round). Three changes, each on a branch: small subschemas
decided by their caller (leads 1a to 1c, `r13-leaves`, form 8
`fe81fba`), two calls per subschema instead of three (`r13-call`,
`c3ee9ec`, on it), and more pattern shapes decided without the engine
(lead 2a, `r13-patterns`). A placement A/A showed that two builds of the
same behaviour flag floor and guard cells too (open question 17); from
six of them the maintainer set the placement bound at 10% (Decisions,
2026-11-09), and `bench/noise/placement-<core>.txt` holds every cell's
placement noise, from the six timed on the routine and on the full
sets. Lead 2a's merge was stopped (2026-11-09) by a real held-out loss
on the N2's full sets (`vsix-publish`), whose shape was found by reading
the file once and fixed against a synthetic case (`2718fb4`); lead 2a is
merged (`7e7543a`, 2026-11-09) by the maintainer's decision over a floor
break on Zen 3 that the placement exception does not cover as written,
none of whose cells is its own work (Decisions). Changes 1 and 2 are not
merged (final, every cell measured, 2026-11-10): change 1 scores +31.1
to +52.7 in every layout of every core but has real floor breaks of its
own on all three (103 cells, json-schema-check's own time 5 to 36%
slower, small keyword cases' validate rows most, the A53 most); change
2, on it, has one small loss of its own (`kw/type_integer`'s verdict on
Zen 3, 2 ns) and goes with it. Leads 3 (objects) and 4 (the cost order)
are not started.

**The second round (2026-11-10 and 11): change 1 reworked**
(`METRICS.md`, round 14; branch `r14-q5`, `a56e208`; change 2 on it,
`r14-callb`, `8d10b9b`). Its aim was change 1's gain without its losses
of its own.
- Where form 8 lost, counted on the tuning cases round 13 listed: its
  choice of kind, inlined in `child`, cost every caller 13 to 36
  instructions a validation, the cases with no small subschema too;
  with every error a failing small subschema ran twice (hypothesis A:
  held; 207 and 300 instructions on `all_of` and `any_of` invalid); and
  for the smallest subschemas the call out of line cost more than the
  frame it saved (hypothesis B: held in part).
- The rework: `child` as on master, `eval` out of line reading the kind
  before it saves a register, small subschemas leaving it by a jump;
  with every error the path kept only once an op fails and that op
  alone run again. Every root-level keyword case takes 17 and 26
  instructions fewer than master (verdict, every error), `all_of`
  invalid with every error 48 fewer. What is reported is unchanged (the
  tests, the golden hashes, a dump of every error over both sets, and a
  second reader's differential run of 672,000 random schemas).
- Judged as change 1 was. Score +67.1, +68.0, +68.1 on Zen 3 (d16, f64,
  l64; +59.1 and +58.2 under the next compiler), +60.1 and +53.4 on the
  A73, +41.0 and +36.3 on the A53; own validate time on the tuning set
  0.94 to 0.97 of master's for the verdict, 0.90 to 0.95 with every
  error; of form 8's 103 cells none is slower by own time in two
  layouts. Not merged: 64 cells fail the placement exception as written
  (37, 5 and 22), four of them slower by own time in both layouts of
  the A53 (open question 18).
- Change 2 on it scores +5.6 to +19.1 on Zen 3, +12.7 and +16.5 on the
  A73, +2.9 and +12.3 on the A53, its own validate time 0.6 to 4% under
  the rework's; 306 cells fail the exception, two of them slower by own
  time in both layouts of the A53. Under the next compiler it wins on
  Zen 3 and the A73 and loses on the A53 (-3.62 on the routine sets,
  where builds of the same behaviour score -0.6 to +2.6): the verdict
  rows of whole schemas (`whole/citm`, the `traefik` file providers)
  are 3 to 7% slower there in d16 and 4 to 10% under the nightly, level
  in f64, and faster on the other cores. Not merged, and not proposed
  for a merge as it is: a change that loses under the next compiler is
  rejected or reworked (`AGENTS.md`). It stays parked for a rework of
  its shape on the A53.

**The third round (2026-11-11): change 2 reworked for the A53**
(`METRICS.md`, round 15; branch `r15-calld`, `fff5111`, four commits on
master; form 3 on `r15-callc`, `8436038`). Judged under the rule of
2026-11-11 (Decisions).
- What the A53 lost, measured in the harness's own binaries: the jump
  from `eval` into the frame is not it. Change 2 retired 1.8% fewer
  instructions and mispredicted a tenth fewer branches on
  `whole/citm`, and refilled the instruction cache 6 times as often in
  d16 and 14 times under the nightly. The harness is linked as one
  module, a function lies after the one that first refers to it, and
  the frame's function, referred to by `eval` alone, lay 38 KB after
  `op`: on the sets of a 2-way cache that `op` and `member` already
  fill.
- Four forms, chosen between on tuning cells. The frame back in `eval`
  saves its registers before it reads the kind, on both architectures.
  One frame function that the root calls too costs Zen 3's root-level
  keyword cases 12 to 13% with every error. A root with `unevaluated*`
  sent to the frame's function places it beside `op` and clears the
  next compiler on the A53 (-0.22), but costs the root-level
  `unevaluated*` cases 7% on Zen 3: frozen, taken to the full sets, and
  stopped there for one floor cell lost by own time in two layouts.
  The fourth sends the root of a schema with a dynamic scope there
  instead, and the frame inlined in the entry points keeps no scope.
- Form 4 on the full sets: positive in ten of eleven sessions (+11.8
  to +19.0 on Zen 3, +25.1 and +17.9 under the next compiler; +18.4
  and +27.7 on the A73, +4.1; +34.3 in f64 on the A53, +0.02 under the
  next compiler), own validate time 0.95 to 0.98 of master's on the
  verdict and 0.96 to 1.00 with every error; -2.23 on the A53 in d16.
  Of 390 cells flagged in a scored layout four are losses by the rule,
  all tuning cells: `kw/boolean_false` invalid on the verdict on the
  A73 (form 4's own: 2.4 ns, the entry point's cleanup of an evaluator
  it did not need), `ss/popxf-corr-1.0` valid on the verdict on Zen 3
  (the same instructions; a row with two levels), and two small total
  rows on the A53 whose validation is faster.
- Not merged: a negative score in a scored layout and a floor that is
  not clean. The A53's d16 and f64 sessions time one source, -2.23 and
  +34.30: in the d16 binary the property lookup falls on `member`'s
  and `op`'s cache sets again and `whole/citm` refills the cache 17.2
  million times a process (master's code 3.8, under the nightly 1.0).
  Placing the frame's function removed the conflict round 14 measured,
  not the A53's sensitivity to where a build's other functions fall.

**The fourth round (2026-11-11 and 12): the evaluator's functions laid
together** (`METRICS.md`, round 17; branch `r17-laid`, five commits on
master, form 11 `0836b58`). The aim was less sensitivity to where a
build places its functions, with the speed at least kept.
- Where master's functions lie, and why, read from the symbol tables:
  rustc emits public functions in symbol-name order, and the linker
  of a build linked as one module places every other function where it
  is first mentioned, laying what the last-mentioned needs first. `op`
  held every keyword's code and mentioned its callees hot and rare
  mixed; the verdict's functions spanned 43.6 KB on aarch64.
- What was built: `op` only chooses and leaves by a jump for a function
  per keyword (it took a frame of six registers and 520 bytes for every
  op); its match names all the kinds, the rarely run ones through a
  function that only passes on, so that their functions lie apart;
  `Op`'s kinds are declared in the order the functions are to lie; the
  reporting entry is one function that `validate` jumps to, named by
  `validate_with` so that each entry lies beside its evaluator; the
  property lookup is inlined in the members' pass. On aarch64 the
  verdict's functions lie in one piece of 19.2 KB, the reporting
  evaluator's in one of 29.0 KB with its entry at its start.
- What the N2 taught on the way. The first order (form 8: everything a
  validation runs in one piece under 32 KB) ran faster on the A53 with
  a quarter more refills than master: the entry points were apart from
  their evaluator, on sets its functions fill, and a piece over one way
  of the cache (16 KB) leaves no way free for what is hot elsewhere.
  Form 10b, frozen and judged, was positive on every core and lost
  three verdict cells on the A73 by 6 to 19% in both layouts, one
  tuning and two held-out: with the rarely run kinds sent to a second
  chooser `op`'s match fell under the 13 runs of cases from which LLVM
  builds a jump table on aarch64, and the A73 mispredicts the tree of
  compares. Form 11 names every kind again and is what was judged.
- Form 11 on the full sets: +78.8, +99.2 and +96.5 on Zen 3 (+96.3
  under the next compiler in both layouts), +65.2 and +67.2 on the A73
  (+21.7 on the routine sets under the next compiler), +56.9 and +90.3
  on the A53 (+22.7); its own validate time 0.88 to 0.90 of master's on
  the verdict and 0.905 with every error on Zen 3, 0.93 to 0.94 on the
  A73, 0.92 to 0.93 and 0.94 to 0.95 on the A53, the held-out set the
  same or better. Of 88 cells flagged in a scored layout (32, 5 and
  51) none is a loss by the rule of 2026-11-11, and the A73's guard
  flags nothing. Merged on 2026-11-12 (Decisions).
- Sensitivity, by the three measures written down beforehand, sixteen
  builds on the A53 (master and the form, each with three pads in d16
  and one in f64 and under the nightly): the refills over a sweep of
  the tuning cases are 344 to 404 M in the form's builds against 381 to
  483 in master's, a case's largest over smallest 1.48 against 1.58 at
  the median; 118 validate rows move by over 5% between the form's
  builds against 191; the score of a pad against its base is lower in
  f64 and under the nightly and higher in d16 (5.8 against 2.8), which
  shows nothing. Not caught by the measures: in two of the form's four
  d16 builds on the A53 the root-level numeric cases' verdict rows are
  9 to 15% slower than in the other two and than in any build of
  master, unexplained.

**The fifth round (2026-11-12): change 2 on round 17's chooser**
(`METRICS.md`, round 18; branch `r18-call`, one commit on master,
`8d724b5`). Round 15's form 4 was not cherry-picked: its idea was
carried onto round 17's structure, and where the frame's function lies
was read from the symbol tables.
- What was built: `run` inlined in the frame, so that a schema object
  takes two calls (`framed`, then `op` for each op), not three; `eval`
  only chooses, a jump to `framed` or `small`, saving no register on
  either architecture; `run_own` (`unevaluated*`) out of line; the
  root's frame inlined in the two entry points, keeping no scope, the
  root of a schema with a dynamic scope taking `framed`, which so lies
  right after `op` in both evaluators on both architectures; a `true`
  or `false` root decided by the entry points before an evaluator is
  built (`kw/boolean_false` invalid on the verdict 22.5 to 13.3 ns on
  the A73, 38.7 to 25.1 on the A53). `op` keeps one indirect jump on
  aarch64. What is reported is unchanged (the merge's checks, the dump
  of every error, a differential of 100,000 random schemas).
- Before the freeze, on tuning cells alone (Zen 3 was not free
  for timed runs then): the A53's and the A73's refill sweeps, a second
  build of the same source, routine sessions on both N2 cores; master's
  pad beside it throughout.
- On the full sets: +15.06, +6.27 and +9.74 on Zen 3 (+7.92 and +10.91
  under the next compiler), +14.26 and +17.44 on the A73, +11.31 and
  +26.68 on the A53 (+3.74 and +8.43 on the N2's routine sets under the
  next compiler); json-schema-check's own validate time on the tuning
  set 0.972 to 0.982 of master's on the verdict and 0.976 to 0.978 with
  every error on Zen 3, 0.970 and 0.968 on the A73, 0.970 to 0.974 and
  0.960 to 0.964 on the A53. The gain is a third of round 15's form 4's
  over its master: round 17 already took `op`'s frame away.
- Not merged under the standing rule; the merge is the maintainer's
  (open question 22). Of 13 cells that are losses by the rule of
  2026-11-11, ten on the A53 follow the build by the pads timed in the
  same sessions, and one held-out cell on Zen 3 by the form's pad timed
  beside it in the two layouts where it lost; two A53 tuning cells
  follow the change by the reading written before the sessions (the
  form's pad slow on them too, master's pad not): `kw/boolean_false`
  invalid's total with every error and `kw/one_of` valid's total for
  the verdict. Both are small total rows whose validation is faster in
  the same binaries; run alone, every build of the form's source is 7
  to 12% faster than master on the first, and two of five builds are
  at master's level on the second.

**The goal table again (2026-11-13)** (`METRICS.md`, round 19): round
12's measurement repeated on master `bf3ebe0`, every cell of both sets
on every core, and the profile of the validate rows on the tuning set.
The rounds since round 12 took json-schema-check's own validate time to
0.62 to 0.68 of what it was on every core; by the profile they took most
of the pattern engine's time and a third of the frame's, and left the
object keywords and smalti-json's document access nearly where they
were. The leads below are ranked by that profile.

**The sixth round (2026-11-13 and 14): lead 3, the object keywords**
(`METRICS.md`, round 20; branch `r20-objects-g`, seven commits on
master, form G `4f4ee6b` and a commit of comments, `d67ac68`).
- Where the time went, by round 19's samples and a count of what the
  verdict's pass meets: at every object `object_quick` took a frame of
  632 bytes and filled its deferred buffer with placeholders (24
  stores); `member` was a call a member (ten arguments, six registers
  saved), and of its calls 74% evaluated one `properties` subschema,
  10% `additionalProperties` and 10% nothing.
- What was built: a member of an object without patterns decided in
  the pass (`member_here`), in both evaluators; the buffer of
  `Option`s; an object with `required` or `dependentRequired` an
  `Op::Required`, whose verdict pass (`object_required`) is master's,
  each scalar member by `member`.
- On the way: form B, the member decided in the one pass that also
  defers, was frozen and lost on Zen 3 by its own code: a pass that
  only defers (eight containers and a missing name) took 81 ns for
  master's 76, on fewer instructions and more cycles, in every layout
  and build, held-out cells among the seven losses; variants placed it
  in the function that holds both. Form F, two passes behind a chooser,
  lost a nanosecond at each object with `required` (`kw/required` and
  three held-out cells); form G makes the choice when the schema is
  compiled. A form meant to move the reporting evaluator's
  `object_required` out of its piece through a pass-on did not move
  it, and was withdrawn.
- Form G on the full sets: as in "Where things stand"; nine loss
  cells, all tuning total rows on the N2 (one on the A73, eight on the
  A53), each with the form's pad within 5% of master in a layout; none
  on Zen 3, none held out. Merged by fast-forward (Decisions,
  2026-11-14).
- Not done: the scalar members of an object with `required` still take
  `member` (5.1% of the verdict's samples on Zen 3 with form G); the
  member decided in that pass is the next form, if the deferral can be
  kept from slowing it (form B's loss).

**The seventh round (2026-11-14): lead 2, the reporting evaluator's
frame** (`METRICS.md`, round 21; branch `r21-frame-f`, seven commits on
master, form F `83ab873` and a commit of comments, `ec421ac`).
- Where the time went, by round 20's samples of master's code, a profile
  of master on the N2 and a count of what the reporting evaluator
  meets: `run_reporting` zeroed its fifteen marks at every call (thirty
  stores, about 6.3% of every error's samples on Zen 3), and no tuning
  case needs them (0.10 runs a validation whose ops' ranks fall, no
  reorder); `child` was a call of its own (10.0%), and half of its 243
  calls in a SchemaStore validation were a `type` that held or a muted
  child, which only went on to `eval`.
- What was built: the marks kept only where the ranks fall (`REORDER`,
  master's run for those); the reporting loop inlined in the frame;
  `child` inlined in every caller of the reporting evaluator, which
  decides the small kinds itself and calls `kept` only for a schema
  object or a `$ref` alone whose path is kept. What is reported is
  unchanged (the merge's checks, the dump of every error, a
  differential of 100,000 random schemas).
- On the way: form C, `child`'s checks inlined where LLVM chose, was
  frozen and lost a held-out cell on Zen 3 by its own code
  (`ss/csslintrc` with every error, 5 to 8% in all five layouts; the
  form's pad as slow, master's pad not): LLVM left `child` out of line
  in `through` and `items_op`, a call more at a `$ref`'s target than
  with `child` a function of its own. Form D left it out of line
  everywhere and was dropped; forms E and F force it inline, F with
  assertions alone sent to `scalar_kept` from the caller.
- Form F on the full sets: as in "Where things stand"; 14 loss cells, 13
  with evidence of placement, and one A53 tuning cell, a small total
  row whose validation is faster in the same binaries, that follows the
  change by the reading written beforehand. Not merged under the
  standing rule; merged by the maintainer's decision over that cell
  (2026-11-14; open question 23, Decisions).
- Not done: the path kept for a child whose errors are reported
  (`kept`, 3.8% of every error's samples on Zen 3 with form F) and the
  reporting evaluator when muted.

**The eighth round (2026-11-16 and 17): lead 3's remainder** (`METRICS.md`,
round 23; branch `r23-objects-i`, five commits on master, form I
`b723e43` and a commit of comments, `444d2e5`; the record on
`r23-record`).
- Where the time went, by round 20's profile of master's verdict code
  and a count of what the verdict's passes meet: `object_required`'s 46
  scalar members a SchemaStore validation each took a call of `member`,
  two thirds of them a type-only or other small subschema; the lookup
  (7.8% of the verdict's samples over both passes) held a call of `bcmp`
  for names over 16 bytes, and the passes stored five or six of their
  loop's registers at every lookup around it.
- What was built: the verdict's `object_required` decides a member
  without patterns in its pass and its buffer (`member_here`), and the
  verdict's passes look names up with `find_quick`, which compares a
  long name by words inline; the reporting evaluator keeps master's
  passes (`look_up`, `member_required`, chosen by `E`).
- On the way: the member decided in, or chosen in, the pass that defers
  (forms A and D) lost 6 to 10% on objects whose members all wait, with
  short names too, while the lookup's loop held the call; with the call
  gone (forms C, E, G) that pass is 7 to 12% faster than master's. The
  comparison in every pass (form B) cost the reporting pass 2 to 4 ns on
  small objects with every error, in every build. Form G (the member and
  the verdict-only lookup, in both evaluators' object passes) was frozen
  and judged on every core and lost the `devinit.schema` family with
  every error on the A53 (5 to 10%, held-out cells among them) through
  its changes to the reporting evaluator's muted passes; form I keeps
  those as they were. `ss/mycode`'s verdict on Zen 3 sits at a slow
  level in every build of G's and I's source on the same instructions:
  where the functions after the grown `object_required` lie.
- Form I on the full sets: as in "Where things stand". Merged by the
  maintainer's decision over the A53's d16 score and one A53 tuning
  cell, which the standing rule does not clear (open question 24).
- Form G re-read under the weighted cores (2026-11-18; `METRICS.md`,
  "Weighted cores"): it would have passed (+31.96, +29.58 and +20.31, no
  cell that blocks; the `devinit.schema` cells inside the A53's 20%).
  No round is queued for it: what it held beyond form I, the reporting
  evaluator's muted object passes changed as the verdict's, has nothing
  left to change since round 25's form e runs muted schema objects on
  the verdict's passes.
- Not done: smalti-json's member iteration inside the passes (item 3's
  API); the lookup's key heads beyond the long names.

**The harness (2026-11-17)** (`METRICS.md`, round 24; no code merged):
the two drafts of the harness questions below, each taken through its
diagnostic first. Chunked clearing of kept documents was refuted by it
(the A53's levels are the builds', instruction-side, at every chunk
size). Each sample at its own stack depth was confirmed by it on round
16's pair and refused by its controls: its loop's new context makes
small rows slower at every depth and compresses real differences on
them, so that round 20's form B is a loss in one of its three tuning
cells, against three under the current harness. Neither is adopted
(Decisions, 2026-11-17); the noise files, the placement files and the
baseline are unchanged.

**The ninth round (2026-11-17 and 18): lead 2's remainder** (`METRICS.md`,
round 25; branches `r25-muted-a` to `r25-muted-e`, `r25-first-a`,
`-r`, `-o`; not merged then; form e merged on 2026-11-18 under the
weighted cores as `r25-muted-e-rebased`, `84c27fb`).
- Where the work lay, counted on master: on a valid SchemaStore instance
  with every error 31% of the ops, 42% of the frames and 42% of the
  members are muted (inside `anyOf`, `oneOf`, `not`, `if`), run on the
  reporting evaluator's copies of the verdict's object passes and
  `scalar` (5.2% of every error's samples, 14.4 of the reporting piece's
  52.4 KB on x86-64); 98% of the reporting ops lie under the root
  object's members, all of which hold.
- Part 1 (muted subschemas on the verdict's evaluator), five forms: the
  verdict's code is kept master's instruction for instruction (a site
  calling `child_verdict` changed its inlining; `ObjSpec::find` and
  `property_names`, each left with one caller, are kept out of line); a
  verdict's evaluator built at every muted site cost the smallest cases
  1 to 2 ns, built lazily in the site 9 to 14% on the `oneOf` and `anyOf`
  keyword cases; form e makes the choice in `child`'s muted branch after
  the type-only check (`eval_muted`, `hand_over`).
- Part 2 (the verdict first): at `kept` (2a, at most once; 2r, a level at
  a time) and at the object (4a); valid instances' every-error rows took
  the bound (0.75 to 0.79 of master's), invalid ones lost by the
  verdict's pass up to the failure, paid again by the reporting pass;
  withdrawn by their gate.
- Form e on the full sets: as in "Where things stand"; not merged. On
  Zen 3 and the A73 the change gains 1.6 to 1.8% of the every-error
  validate rows and passes the standing rule; on the A53 it gains nothing
  there, its f64 score is negative through its total rows, and seven
  cells follow the change, three held out. Re-read under the weighted
  cores (2026-11-18): +9.32, +11.67 and +13.08, the A53's cells inside
  its 20%, no cell that blocks; merged (Decisions, 2026-11-18).
- Not done: a verdict first that knows where the verdict failed (the
  failing op and member or item a level), which the reporting pass would
  need in order to skip what holds; and part 1 without the A53's cost.

**The tenth round (2026-11-18 and 19): lead 4, the verdict's frame**
(`METRICS.md`, round 26; branches `r26-frame-*` on `dd0de26`, `r26-e-*`
on `f4ec320`; not merged by the rules, then merged by the maintainer's
decision, open question 25).
- Where the time lay, on master: the frame's own functions take 15% of
  SchemaStore's verdict samples on Zen 3 (`framed`'s entry and exit 5
  of its 8%), the small subschemas 13%, `is_valid` 34% of the keyword
  cases'; a valid SchemaStore instance takes 113 frames, and `type` is
  the first op of 53% of them. Reading the instance's type holds 7% of
  SchemaStore's samples, not as mispredictions.
- The layout form (the verdict's piece within one way of the A53's
  cache) did not lay the code as planned, and its fall-back, which did
  (16.1 KB on aarch64), gained nothing on the A53 and refilled it 17%
  more: refuted for this piece. `eval` choosing the small kinds itself
  (B) and the typed section's bounds read late (C-a) were level, the
  branch-free index (C-b) a loss; D2 was not built.
- What gained: A3, `is_valid` leaving the verdict's empty report vectors
  undropped (the keyword cases' verdict 5 to 7% faster on each core),
  and D1, the verdict's frame checking a leading `type` itself
  (SchemaStore's verdict rows, the N2 cores most). Master moved to
  `f4ec320` during the round, and the forms were screened again there.
  D1 in the root's frame cost the A73 22% on a `false` root (two more
  pairs of saved registers in `is_valid`): kf keeps it in `framed`
  alone. A3 alone failed the freeze on both N2 cores
  (`kw/multiple_of_number`, its aarch64 build's draw); kf was frozen
  and judged on the full sets: weighted +11.48, +5.51 and +9.40 with no
  cell that blocks, the next compiler +4.68 in n23 and -0.02 in n23f.
- Not done: the root's frame with D1 but without the registers saved
  before `is_valid` decides a boolean root; `framed`'s entry and exit;
  the instance's type read.

**The eleventh round (2026-11-19): lead 2's remainder, a verdict first
that records where it failed** (`METRICS.md`, round 27; branches
`r27-kf-a` to `r27-kf-e` on `6e64ddd`; nothing merged).
- Where the work lay, counted on master: on a valid SchemaStore instance
  with every error 98.4% of the reporting ops lie in kept children that
  hold, on an invalid one 65.1%, beside 5.02 failing kept children a
  validation; the verdict's failure unwinds 2.18 frames at the mean.
- The design: the verdict checks a kept child first with a record of
  where it failed at each level (slots of the check's own, numbered
  writes, read only along the chain); a child that holds costs the
  verdict's pass, one that fails is walked, skipping what held before
  the failure; `is_valid`'s code stays master's (a third copy of the
  evaluator records), or (form b) `is_valid` runs the recording copy.
- Forms a and b took SchemaStore's valid instances with every error to
  0.80 to 0.83 of master's on Zen 3 and lost 25 to 50% on small invalid
  ones (a failing check about 1,300 instructions on x86-64): stopped by
  T1. Gates on the instance's size (7 members or items; 16 values
  counted at each child; 16 values counted once on the way down) spared
  the small invalid instances and lost most of the gain (0.95 to 1.00 on
  the valid rows): two were stopped by the round's gate on invalid
  instances, one withdrawn by the count's cost.
- Not done: a gate read in O(1), which needs a smalti-json accessor
  (declined for this lead, open question 26 and Decisions, 2026-11-19);
  a gate at the outermost check only, with checks
  inside a failing child's walk made as form a made them.

**The twelfth round (2026-11-19): lead 4, the cost order on invalid
instances** (`METRICS.md`, round 28; form a merged as `r28-a-count`,
`4ebe32c`).
- Where the work lay, counted on master: an invalid SchemaStore
  instance's verdict fails at `required`'s names, after the pass over
  the members, in a quarter of the cases, and about four in five of the
  instances that lack a name have fewer members than `required` names;
  `object_required` takes 29.6% of the verdict's samples on invalid
  instances (17.3% on valid ones), where `jsonschema` spends a name
  lookup.
- Form a: `object_required` fails an object with fewer members than
  `required` has distinct names (`ObjSpec::min_len`, read from the
  node's length) before its pass. Merged: the invalid verdict rows 0.79
  to 0.84 of master's on every core; `kw/required` valid pays about 1
  ns of 18.
- Form b, on a: below the root, a subschema whose object section holds
  `required` runs its in-place applicators after the instance type's
  ops (`run_late`, out of line, behind a test of `Sub::front`). The
  invalid verdict rows 0.735 and 0.740 on Zen 3 (a 0.795, 0.807), but
  a valid instance that takes the call pays about 10 ns
  (`powerpages.config` valid 5 to 9% in every build of both layouts):
  withdrawn by the freeze's condition (4). Inlined, the split had cost
  every frame about 25 instructions.
- The screening ran a list of its own (Decisions, 2026-11-19): the
  routine subsample holds 16 of the 69 invalid cases and none of the
  large gains.
- Not done: b's order without a call, made by the lowering (the
  applicators moved after each type section's ops, the reporting order
  restored by `Op::rank`), a hypothesis; `jsonschema`'s probe of every
  name before the pass (the models: it pays on every valid object).

**The thirteenth round (2026-11-20): round 28's lead for its form b,
the late order made by the lowering** (`METRICS.md`, round 30; not
merged; branches `r30-a-lower` to `r30-d-lower`).
- Form d: below the root, for a subschema with `type` `object` alone
  and `required` or `dependentRequired` and without `unevaluated*`, the
  lowering moves the in-place applicators to the end of the object
  section (any other instance fails the leading `type` first), so that
  the verdict runs an object's own keywords first with master's code;
  the reporting evaluator evaluates a twin laid out as before
  (`add_twins`), its `eval` one compare more. Invalid verdict rows 0.92
  (tuning) and 0.88 to 0.90 (held-out) on both cores; weighted +4.81,
  +8.88, +10.26; blocked by `ss/aspire-8.0` valid (held-out), 7 to 8%
  slower in every layout, build and compiler.
- Forms a, b and c (the reporting run of moved ops in the frame, out of
  line, inlined, or in a frame of its own) were withdrawn before timing
  by the review and the stack bar (Decisions, 2026-11-20).
- Closed: the order is a bet on which keyword fails; the tuning set
  holds no case where the applicator fails first and the object's
  keywords are dear, and aiming a rework at the held-out schema is what
  the guard forbids.

**The goal table again (2026-11-20)** (`METRICS.md`, round 31): round
19's measurement repeated on master `006af98`, every cell of both sets
on every core, and the profile of the validate rows on the tuning set.
The rounds since round 19 took json-schema-check's own validate time
to 0.80 to 0.86 of what it was on every core; by the profile they took
the reporting loop, more than a quarter of the object keywords' time
and a third of the call's entry, and left the verdict's frame, the
small subschemas and smalti-json's document access where they were.
The leads below are ranked by that profile; round 19's ranking stays
after them, with what each round since took from its items.

**The fourteenth round (2026-11-20): lead 2, the verdict's frame**
(`METRICS.md`, round 32; branches `r32-a-frame`, `r32-as-scalar`;
merged as `r32-as-merge`).
- Where the time lay, by round 31's samples of master read by
  instruction: `framed`'s loops over its ops are a fifth of its samples,
  the rest its entry and exit (the instance's node read and its type
  matched twice, a fifth; the sections' bounds, a fifth; six saved
  registers; the dynamic scope's tests and a flag kept on the stack);
  two thirds of `scalar` is its own overhead. Counted: 111.8 frames and
  41.2 calls of `scalar` a valid SchemaStore validation, half and seven
  tenths of them with a leading `type`; no SchemaStore frame in a program
  with a dynamic scope.
- What was built: `Cx::lead_typed`, one match on the instance's type
  for a leading `type` and the section of ops for that type, in the
  verdict's frame below the root (form a, with the frame's dynamic scope
  moved to `framed_scoped`) and in `scalar` (form as, on a). What is
  reported is unchanged (the merge's checks, the dump of every error, a
  differential of 100,000 random and 4,843 hand-written schemas with
  three controls), and no mode needs more stack than master's at the
  depth bound.
- On the way: the scope chosen in `eval` (a wrapper with a saved frame
  at every level in a program whose resources change, past the stack
  bar; or a copy that moved `framed` after `small`), dropped before any
  timing. Form a's two builds differed by 2% on SchemaStore's verdict in
  d16; as's agreed, and as's step over a was kept.
- Form as on the full sets: as in "Where things stand"; two Zen 3 cells
  are losses by own time (a held-out total row, a 30 ns tuning row), both
  following the build by the pads; no cell blocks. Merged by
  fast-forward (Decisions, 2026-11-20).
- Not done: the keyword cases' call entry (the verdict's evaluator built
  with fifteen words of empty vectors, about 15% of `is_valid`'s
  samples); `scalar`'s loads hoisted before its loop and spilled; `op`'s
  choice in the frame's loop (round 26's D2). A type read the caller can
  index with (open question 27) would turn the one match into an index.

**The fifteenth round (2026-11-20): lead 2's remainder, the call's
entry the keyword cases pay** (`METRICS.md`, round 33; sized from round
31's profile, nothing built or timed; branch `r33-comment`, a comment).
- What master does: `is_valid` builds the verdict's evaluator in memory
  (it goes by reference to `framed`, `run_own` and `op`), 16
  instructions on x86-64 and 14 on aarch64, of which the four report
  vectors' are 8 and 7; round 26's A3 removed their drops, not these
  stores (the comment on `Cx::end` said both; corrected, the harness's
  `.text` unchanged).
- Sized (round 31's samples, tuning set only, each case weighing the
  same): the report vectors' stores are 3.5% of the keyword cases'
  verdict time on Zen 3 and 2.1% on the A73, 0.5% and 0.3% of
  SchemaStore's, nothing with every error (the muted hand-over's 0.1%);
  their ceiling weighted +1.99 on the validate cells, the micro cell
  +0.02 of it, less than the spread of what builds of one behaviour
  score against each other in a judged session: not built (Decisions,
  2026-11-20). The whole evaluator's construction, the scope's three
  words included, would be +3.21 and +2.49; the verdict's writes of
  `mute`, which it never reads, +0.22.
- Ceilings read on the way (Zen 3, round 31's code, the whole time
  taken off): the verdict's `op` +10.3, `scalar`'s entry +10.1,
  `is_valid`'s saved registers +4.0; with every error the reporting
  evaluator's `framed` +26.1 and `kept` +16.1.

**The sixteenth round (2026-11-20 to 2026-11-21): lead 3, the reporting
evaluator's frame** (`METRICS.md`, round 34; branches `r34-a-frame`,
`r34-b-kept`; not merged).
- Where the time lay, by round 31's samples of every error read by
  instruction and a counting build: `type_op` saves six registers at
  every call to say that a type holds (3.1% of SchemaStore's every-error
  samples), and 98% of its calls on a valid SchemaStore instance are a
  reporting frame's leading `type` (48.0 of 64.0 frames); `scalar_kept`
  (6.6%) spends about ninety instructions before its first op.
- What was built: form a, the reporting frame below the root deciding a
  leading `type` with its section by one match (`lead_typed`), master's
  path where the `type` does not hold or is `integer` alone on a number;
  form b, on a, `scalar_kept` checking its ops first with nothing
  reported, and from the first that fails `scalar_report` (out of line)
  keeping the path and reporting as before. What is reported is
  unchanged (the merge's checks, the dump of every error, a differential
  of 100,000 random and 5,525 hand-written schemas with four controls),
  and every reporting mode needs 16 to 64 KiB less stack at the depth
  bound, the verdict master's.
- Form b on the full sets: as in "Where things stand"; T2 stopped the
  judgment after l64, before the next compiler's sessions on Zen 3. The
  four cells that follow the change: the held-out `ss/urai-ecma` invalid
  with every error, the tuning `ss/jscsrc` valid with every error
  (validate and total; 66 reporting frames, none with a leading `type`,
  1.1% more instructions under form a and 8 to 10% more time) and the
  tuning `ss/odgs-ontology-graph` invalid's verdict total (master's code,
  placed otherwise by both builds). A failing `pattern` in a subschema of
  assertions alone is matched twice under b (`ss/ava` invalid 5% slower,
  not flagged).
- The form's pad on Zen 3: about 10% slower than the form on
  SchemaStore's every error in d16 alone; timed again, a state of the
  process (two levels about 20% apart on those rows) that the same binary
  takes or not by where and how it runs, unseen under `perf record`.
- Not done: the failure paths reworked (below, item 3).

**The seventeenth round (2026-11-21): lead 3, round 34's forms' failure
paths reworked** (`METRICS.md`, round 35; branches `r35-c-fail`,
`r35-d-last`; not merged).
- Where round 34's form lost, counted on the tuning set: `ss/jscsrc`'s
  reporting frames (none with a leading `type`) all took `lead_typed`'s
  jump of six ends, and Zen 3 mispredicted the process's indirect jumps
  2.9 times as often (the A73 level); a failing `pattern` was matched
  twice (`ss/ava`); and the three cases round 34 read as `ss/ava`'s
  (`linutil-tab-data`, `linutil-tabs`, `winutil-presets`) pay instead
  the failure's second entry, `scalar_report`'s, about 130 instructions
  a failing subschema of assertions alone.
- What was built: form c, round 34's form b with the reporting frame
  taking `lead_typed`'s match only for a subschema whose first op is
  `type` (master's match for any other), and `scalar_kept`'s check
  saying what it found (`Found`), so that `scalar_report` reports a
  failing `pattern` whose string's lengths hold and a pair of equal
  items without running the op again, and enters its loop only if an op
  follows the failing one. What is reported is unchanged (the merge's
  checks, the dump of every error, a differential of 5,677 hand-written
  and 100,000 random schemas with four controls), and every reporting
  mode needs 16 to 64 KiB less stack at the depth bound, the verdict
  master's. Not built as a form: `kept` with its room tested first (four
  saved registers for six; inside the null spread, Decision 2026-11-20).
- Form c on the full sets: as in "Where things stand"; no tripwire;
  round 34's four cells recovered; one tuning cell follows the change,
  `kw/pattern_properties` invalid with every error (a `type` alone that
  fails enters `scalar_report`), so not merged (Decisions, 2026-11-21).
- Form d (`r35-d-last`, on c): a failure whose op is the subschema's
  last for the instance's type goes to `scalar_report_last`, with no
  loop and a small frame. Counted: that case 2,324 instructions against
  master's 2,343 and c's 2,385, the keyword cases' invalid instances
  0.999 of master's, SchemaStore's invalid ones 0.974 and valid ones
  0.970 (c 0.969); the merge's checks, the dump, a differential with
  a control and the stack bar pass; not timed.

**The eighteenth round (2026-11-21): lead 3, round 35's form d judged**
(`METRICS.md`, round 36; branch `r35-d-last`, on master as
`r36-d-merge`; merged).
- What was judged: form d (`89f7efc`) as round 35 built it, on form c
  and round 34's two commits, its merge's checks run again on that
  commit; screened beside form c for the step from c to d, with the
  blocking case and `kw/all_of` invalid timed alone beside round 35's
  targets.
- The screening: d holds c's SchemaStore every-error gain (d over c
  1.000 to 1.005 on valid instances, 0.979 to 0.993 on invalid ones) and
  runs the blocking case at master's time alone (1.000 and 0.995; c
  1.020 and 1.057), `kw/all_of` invalid with it (0.97 to 1.00; c 1.04 to
  1.06). One verdict row of the step, which c's build runs 6 to 9% under
  master's time and d at it, was read as c's placement (Decisions,
  2026-11-21).
- Form d on the full sets: as in "Where things stand"; Zen 3's one loss
  by own time (the tuning `ss/codecov` invalid's verdict, master's code)
  follows the build by the pads; merged by fast-forward, the tip's
  builds byte for byte the judged ones.

**The nineteenth round (2026-11-21 to 2026-11-24): lead 2, `op`'s choice
in the verdict frame's loop and `scalar`'s strings out of line**
(`METRICS.md`, round 37; branches `r37-a-string`, `r37-b-choose`,
`r37-c-counts`; not merged).
- Sized first from master's profile of the tuning set: D2 (`op`'s
  moves and its arms' jumps on to the keywords; ceiling +3.62 weighted
  in d16) and S (`scalar`'s loads of the document's string fields and
  two vector constants before its loop; +3.59) are each under the null
  spread of round 36's judged sessions in d16 (4.14), the two together
  over it in every scored layout. Read as `tables score` reads a change,
  given to round 36's null pairs, the two together score +6.13, +5.15
  and +3.87 over the nulls, neither alone clears; read cell by cell
  against each cell's noise, which takes every draw as zero, they were
  worth +1.37 (Decisions, 2026-11-24).
- What was built: form a, the verdict's `scalar` sending `Op::String` to
  `string_op`; form b, on a, `op`'s match inlined in the loops of the
  verdict's frame without a dynamic scope, which so call each keyword's
  function (refused by the stack bar: the counts' reads of the node
  hoisted into two more slots of the frame, the verdict 32 to 64 KiB
  deeper at the bound; decided out of line, LLVM's argument promotion
  hoisted them again); form c, on b, the frame's counts left to `op`
  (the frame master's size). What is reported is unchanged (the merge's
  checks, the dump of every error, a differential of 5,677 hand-written
  and 100,000 random schemas with two controls caught); every mode needs
  master's stack. Counted, form c runs 1.3 to 1.6% fewer instructions on
  SchemaStore's verdict and none fewer on the keyword cases, whose root
  frames call `op`.
- Form c on the full sets: as in "Where things stand"; the step from a
  to c and the freeze held. Zen 3's judged sessions ran before the A73's
  screening, the N2 unreachable until then, with the A73's part of the
  freeze deciding whether they were read (it held). Not merged:
  l64's weighted score -0.50 and the held-out `ss/vsconfig` valid's
  verdict a loss that follows the change (1.039 to 1.070 by own time in
  the five layouts, the form's pad with it).
- Not done: form c's rework against that loss (the held-out file
  inspected once by reading, Decision 2026-11-09, its shape rebuilt as a
  tuning case and counted); D2 for the root's frame, which the keyword
  cases pay.

**The twentieth round (2026-11-24): round 37's form c reworked against
its held-out loss** (`METRICS.md`, round 39; branches `r39-d-lone`,
`r39-d-pad`; not frozen).
- The held-out `vsconfig` read once (Decision 2026-11-09): two arrays
  of strings whose items are `{"type": "string", "minLength": 1}`. Each
  item is a call of `scalar`, which in form c (form a's part) calls
  `string_op` for its string op where master's checks it inline: 19
  instructions more a call, 6% more on a synthetic array of 63 such
  strings; neither of round 37's hypotheses (a count sent back to `op`,
  x86-64's `if_op` without its tail call) is in the shape. Rebuilt as
  synthetic tuning-side cases (strings with `minLength`, `maxLength`,
  both, a `pattern`, in two drafts, invalid, as object members; two
  controls), never in the sets.
- Sized on round 37's judged null pairs (Decision 2026-11-24), whose
  l64 null reaches 5.09: the minimal fix, form c without form a's part,
  +3.52 in l64 by its count, and form c itself +4.30, do not clear it;
  the minimal fix was not built. Form d, on form c, decides a subschema
  that is `{"type": "string"}` and one string op in the verdict's
  `small` (a bit of `Sub::front` set by the lowering; the instance's
  type, then `string_op` in tail position): counted, SchemaStore's
  verdict 0.966 and 0.972 of master's instructions (form c 0.984 and
  0.987), +15.64, +15.65 and +11.42 over the nulls.
- Screened: the synthetic cases of the shape at 0.70 to 0.90 of
  master's time (form c 1.03 to 1.08 on the string arrays); SchemaStore's
  verdict 0.946 to 0.970 of master's validate time on Zen 3 and 0.972 to
  0.977 on the A73; the checks, the dump of every error, the
  differential with two controls caught, the stack bar and the code
  read passed. Its step over form c, a condition of its freeze written
  before timing, failed in Zen 3's d16 (0.989 to 1.001 against master's
  pad's 0.989 and 0.991) and held in f64 and on the A73 (0.979 to
  0.992): not frozen, not judged.
- Not done: form d judged against master (its builds made on both
  machines for master's present code); D2 for the root's frame.

**The twenty-first round (2026-11-24): open question 27's step 1, the
integer test of `type` called out of line** (`METRICS.md`, round 40;
branches `r40-int`, `r40-int-pad`, `r40-b-verdict`; not merged).
- Sized on round 38's judged null pairs (Decision 2026-11-24) with the
  shares round 38's screenings measured: +13.84, +6.04 and +6.26 over
  the nulls (4.01, 2.79 and 3.44); by its instruction count +1.93,
  +1.94 and +1.10, under them (Decisions, 2026-11-24).
- Made again on master and formatted (round 38's control had not been
  through rustfmt); the merge's checks, the dump of every error, the
  code read on both architectures (every frame of the recursion path no
  larger than master's, the verdict's `framed` 0x18 bytes against
  0x58), the differential with two controls caught and the stack bar
  passed. Screened (Zen 3 +3.51 and +0.67, the A73 +0.25) and frozen,
  two integer-heavy Zen 3 rows and four small A73 total rows timed alone
  within their bounds.
- Judged: as in "Where things stand". The blocking cell's 2 ns appear
  only inside the whole set's process: timed alone, the change and form
  b run it at master's time.
- Not done: form b judged (open question 29, answered on 2026-11-25 by
  approving the change itself); step 2.

**The twenty-second round (2026-11-24): round 39's form d on master,
read against master alone** (`METRICS.md`, round 41; branches
`r41-d-lone`, `r41-d-pad`; not frozen).
- Form d's four commits made again on master `895f5c5` (whose code is
  `1d52618`'s; round 40's change not merged), the same source trees;
  its pad likewise. Sized on round 40's judged null pairs with the
  shares round 39's screening measured (both builds over master's two):
  +17.67, +13.24 and +12.74 over the nulls (3.10, 5.50 and 1.88), the
  group means, each build alone and the instruction count clearing too.
- The merge's checks, the dump of every error, the code read on both
  architectures (every json-schema-check function round 39's build's;
  the verdict's `scalar` frame smaller, every other frame of the
  recursion path master's) and the differential's cases passed; its
  chains, seeds and two controls and the stack bar, run after the
  verdict, passed too.
- Screened: SchemaStore's verdict at 0.949 to 0.967 of master's
  validate time on Zen 3 and 0.972 to 0.973 on the A73; scores +5.51
  and +4.14 (d16), +4.06 and +3.99 (f64) on Zen 3, +0.44 and +0.41 on
  the A73. No Zen 3 row past 5% for both builds in both layouts; of nine
  A73 rows past 10% for both builds, eight within it alone and
  `err/unevaluated_items`' verdict over it (1.104 and 1.109, master's pad
  0.997): not frozen, by a condition written before timing; Zen 3's
  first judged session, started meanwhile, stopped and set aside unread.
- After the verdict: the row alone in the A73's three layouts, form d
  8.4% over master's two builds in d16 with its pad, at master's pad in
  f64 (1.040 against 1.038), level under the next compiler; faster on
  Zen 3 (0.970, 0.745). The schema has no lone string subschema; each
  `small` call tests the new bit (2 instructions a validation).
- Not done: form d judged (Next, item 2; done in round 42).

**The twenty-third round (2026-11-24 to 2026-11-25): round 39's form d
judged against master** (`METRICS.md`, round 42; branch `r42-d-merge`,
merged).
- Frozen before anything was timed, from round 41's builds, checks,
  code read, differential, stack bar and screening, by the decision of
  2026-11-24: `err/unevaluated_items`' verdict, past the A73's bound
  alone in d16, within it in f64 (1.040, master's pad 1.038).
- Judged: as in "Where things stand". The held-out `ss/vsconfig` (round
  37's loss) at 0.70 to 0.76 of master's verdict time, `ss/treefmt`
  (round 38's) level, neither flagged; `err/unevaluated_items`' verdict
  1.112, 1.045 and 1.000 on the A73 (d16, f64, n23), flagged nowhere.
  All 101 flagged cells placement by own time.
- Zen 3's n23 session, stopped in its first run by a hold on the
  machine, was set aside void and unread; n23 and n23f were timed from
  the start after the hold.
- Merged: form d's four commits made again on master `9c1a527` as
  `r42-d-merge`, its source trees `73b52b7`'s; the tip's d16 and f64
  builds byte for byte the judged ones, recompiled; the merge's checks
  passed; master fast-forwarded.
- Not done: D2 for the root's frame; round 40's change made again on the
  new master and judged (round 43; open question 29, answered).

**The twenty-fourth round (2026-11-25): round 40's change made again on
master, sized and screened** (`METRICS.md`, round 43; branches
`r43-int`, `r43-int-pad`; not frozen).
- Open question 29's answer (Decisions, 2026-11-25): `3e445ee`
  cherry-picked onto master `f3121c3` without a conflict as `r43-int`
  (`88d7021`), its pad likewise (`c9c8edc`, 216 steps).
- Sized on round 42's judged null pairs (Decisions, 2026-11-24) with
  round 40's measured shares (its screening, both builds): +6.47, +2.59
  and +1.99 over the nulls (6.80, 2.57 and 2.15), clearing in f64 alone;
  screened by the round's criterion (gone only if it cleared nowhere),
  with a gate added before timing: judged only if both builds' screening
  scores lie above the same session's nulls in Zen 3's d16 or f64.
- The merge's checks, the dump of every error and the code read on
  both architectures passed: the same functions changed, the same
  frames (the verdict's `framed` 0x58 to 0x18 on x86-64, 144 to 96 bytes
  on aarch64), the same instructions removed as on the old master
  (counted, SchemaStore's verdict 0.998 and 1.000 of master's); the
  differential with two controls caught and the stack bar passed (the
  verdict's stack need at the depth bound 6,424 KiB against 9,384).
- Screened: scores -2.95 and -1.75 in Zen 3's d16 (nulls -1.52 to
  +0.91), -0.23 and -1.33 in f64 (-0.43 to +0.38), +0.15 and +0.50 on
  the A73 (-0.37 to +0.34); SchemaStore's verdict at 1.010 to 1.023 of
  master's validate time in d16 (round 40's screening 0.970 to 0.995),
  level in f64 and on the A73. Not frozen, not judged, not merged (open
  question 30).
- Not done: the change judged; step 2 of open question 27.

**The twenty-fifth round (2026-11-25): open question 27's step 2,
smalti-json's member iterator alone, made again on master, sized,
screened and, in its third form, judged** (`METRICS.md`, round 44;
branches `r44-mem`, `r44-mem-pad`, `r44-mem-b`, `r44-mem-b-pad`,
`r44-mem-c`, `r44-mem-c-pad`; form c held back by the held-out guard).
- Taken against master as it is, as open question 30 recommends, which
  is right however that question is answered: the integer test is not
  on master. Round 38's step from w to v3 applied to master `59daf7d`
  (`r44-mem`, `ed96fda`; every hunk but the integer test's formatting,
  which master lacks), built against smalti-json's branch `q27-access`
  (`3dd4d5e`) reached as a `git archive`.
- Sized on round 42's judged null pairs (Decisions, 2026-11-24) with
  round 38's measured shares of the iterator's own step (both of v3's
  builds over w): +8.92 and +3.03 over the nulls in f64 and l64 (2.57,
  2.15), -2.34 in d16 (6.80); screened by round 43's criterion (gone only
  if it cleared nowhere), with round 43's gate (judged only if both
  builds' scores lie above the same session's nulls in Zen 3's d16 or
  f64) and a rule for the recommendation, both written before timing.
- The merge's checks, the dump of every error and the differential with
  two controls caught passed. The code: round 38's five functions of the
  step differ; on x86-64 the verdict's `object_quick` frame 0xd8 to 0xe8
  and the reporting `object_in_order` 0x288 to 0x298, so that the stack
  bar fails (the verdict 32 KiB over master's at the depth bound on five
  of the probe's schemas); on aarch64 neither grows.
- Screened: scores -0.91 and -2.02 in Zen 3's d16 (nulls -1.83 to
  +1.74), +0.43 and -0.24 in f64 (-0.82 to +0.46), +0.38 and +0.68 on the
  A73 (-0.33 to +0.31); SchemaStore's verdict at 0.977 to 0.983 of
  master's validate time on Zen 3 and 0.980 to 0.990 on the A73, every
  error at 1.010 to 1.026 on Zen 3 and 0.984 to 0.992 on the A73. Not
  frozen, not judged.
- Form b, the iterator in the verdict's passes alone (`r44-mem-b`,
  `6f67bdf`; the reporting pass back on `object_iter`), sized from the
  screening before it was built: +6.49, +6.20 and +4.40 over the nulls,
  clearing in f64 and l64. Built and checked; its verdict functions are
  form a's instruction for instruction, `object_quick`'s larger frame
  with them, so that it fails the stack bar as built: not screened.
- Form c (`r44-mem-c`, `afce5ed`, its pad `r44-mem-c-pad`, `d9f2124`),
  the second of two trial builds in a box written beforehand: the
  verdict's `object_quick` chooses its loop once an object, `members()`
  without `patternProperties` and `object_iter` with them, so that its
  frame is master's 0xd8; every frame of the recursion path no larger
  than master's on both architectures, the stack bar passed on round
  38's fifteen schemas, the merge's checks, the dump and the
  differential with two controls passed; counted, SchemaStore's verdict
  0.955 and 0.958 of master's instructions.
- Form c screened: +0.58 and +1.76 in Zen 3's d16 (nulls 1.27 at most),
  **+2.12 and +2.70 in f64** (0.61), +0.82 and +0.76 on the A73 (0.11);
  one Zen 3 row past the bound in both layouts for both builds
  (`kw/additional_properties_false` valid's verdict), timed alone at the
  bound (1.047 and 1.050 for the second build), the A73's two rows timed
  alone at master's time: frozen.
- Form c judged on the full sets: weighted **+7.88, +13.08 and +5.48**
  in d16, f64 and l64 (+14.72 and +16.19 under the next compiler), the
  same sessions' nulls reaching 8.05, 1.97 and 5.05; SchemaStore's valid
  instances' verdict at 0.973 to 0.979 of master's validate time on
  Zen 3 in every scored layout and 0.966 to 0.977 on the A73, every error
  level to 0.9% faster. Fourteen flagged cells follow the change: the
  invalid instances' verdict of two families of SchemaStore schemas (11
  ns, 215 instructions against 216), eight tuning and five held-out
  cells, 5.3 to 9.6% slower in every layout, and
  `kw/additional_properties_false` valid's: a fixed cost of the split
  pass on a small object. The held-out guard refuses the form.
- Not done: a form without the split pass's fixed cost. Open question 27
  recommends closing it with no API.

**The twenty-sixth round (2026-11-25): lead 4, the object keywords'
remainder, profiled on master, sized, six forms built, form f screened
and not frozen** (`METRICS.md`, round 45; branches `r45-seen-a`, `-b`,
`-c`, `-e`, `-f` and their pads).
- The profile (Zen 3, IBS, the tuning set): the validate gap +218.26
  (round 31: +257.98); the object keywords +52.26 of it (24%), the
  object passes 36% of the verdict's samples (43% of SchemaStore's), of
  which smalti-json's iteration and reads 14 points (item 1), the lookup
  7.5 (its scan 1.75 heads a lookup), the passes' own work 13, spread
  thin; the loop instruction bound (IPC 4.2, branch misses 0.1%).
- Sized on round 44's judged null pairs (round 42's beside them): every
  ceiling far over the nulls (the lookup +88.29, +87.71 and +68.93
  against 8.05, 1.97 and 5.05), and the first form's profile shares too
  (+12.49, +10.97 and +8.31; with the reporting pass +19.51, +17.70 and
  +13.21).
- Form a (the seen slots in one word for a spec of at most 64 names,
  every slot recorded and every member decided without the spec's flags,
  `required` by a mask) refused by the stack bar: the reporting
  `object_in_order` 16 bytes deeper through a generic `names_hold`. Form
  c (master's `names_hold` kept) and form b (the reporting pass split
  too) screened; form b above form c in every layout; both held back at
  the freeze by rows timed alone: `ss/jest` invalid's verdict (a spec of
  over 64 names paying the narrow pass's entry first), and for form b
  `kw/not` valid's (placement). Form e (each pass chosen by a function
  that saves no register) refused by the stack bar: its narrow passes,
  handed the spec, took larger frames. Form f (form e, the narrow passes
  taking the spec's index) passed every check and the stack bar.
- Form f screened: Zen 3 +2.01 and +1.04 in d16 (nulls 0.98), +3.15 and
  +3.10 in f64 (0.25), the A73 +0.88 and +0.88; SchemaStore's verdict
  0.972 to 0.985 of master's validate time on Zen 3 and 0.982 to 0.996 on
  the A73, every error 0.974 to 0.996. Not frozen by condition (3) as
  written: `kw/additional_properties_and_pattern_properties` invalid's
  total verdict timed alone 1.062 and 1.063 in d16, 1.072 and 1.060 in
  f64, master's pad 1.056 and 1.053, its validate row level.
- Next: round 46 freezes form f from these measurements under the
  decision of 2026-11-25 (a row master's pad runs past the bound holds no
  freeze back) and judges it against master on the full sets.

**The twenty-seventh round (2026-11-25): lead 4, round 45's form f frozen
and judged against master, not merged over one tuning cell by the rules,
then merged on the maintainer's approval of it** (`METRICS.md`, round 46;
open question 31, answered; on master as `343cc7e`).
- Frozen without new timing: round 45's freeze conditions hold, the one
  Zen 3 row timed alone read with master's pad (Decisions, 2026-11-25).
  Round 45's judged builds on both machines, checked by md5 and `.text`.
- Judged (Zen 3 d16, f64, l64, n23 and n23f; the A73 d16 and f64 full, n23
  routine): weighted +6.04, +19.74 and +11.76 (+16.10 and +17.25 under the
  next compiler); d16 inside master's pad's nulls (-7.17 to +6.11), the
  rest far outside. SchemaStore's verdict 1.4 to 4.7% faster on Zen 3
  and 0.4 to 4.4% on the A73, every error up to 2% and 1.1 to 2.4%, the
  keyword cases level; the smallest objects' invalid verdict (round 44's
  held-out loss) at 0.88 to 0.92 of master's time; `ss/jest` invalid's
  verdict 1.017 to 1.043 on Zen 3 and 1.052 to 1.068 on the A73, within
  the bounds. No tripwire; no held-out loss of the change.
- One tuning cell follows the change by the pads: `kw/multiple_of_integer`
  valid's verdict, 1.066, 1.048 and 1.051 by own time in Zen 3's d16, f64
  and l64 (1.2 ns of 20), the form's pad as slow, master's at master's
  time; 1.018 and 1.002 under the next compiler, level on the A73; form f
  runs master's 350 instructions on it, and timed alone it keeps the loss
  (1.058, 1.053, 1.044). A floor break: not merged (Decisions,
  2026-11-25); open question 31.
- The tip for an approval: form f's four commits made again on master
  `1c7cc12` (`r46-f-merge`), its d16 and f64 builds byte for byte the
  judged ones, the merge's checks and the dump of every error passed on it.
- Merged (2026-11-25): the cell approved as a recorded loss up to its
  measured size (open question 31; Decisions, 2026-11-25). Master having
  moved by round 46's record alone, the four commits were made again on
  master `7567241` with the same trees (`5dacaaa`, `68e7c5c`, `2b1a747` and
  `343cc7e`); the d16 and f64 builds byte for byte the judged ones, again
  after the sources were touched; the merge's checks passed on the tip;
  master fast-forwarded.

**The twenty-eighth round (2026-11-25 to 2026-11-26): the leads left sized,
the path vectors made one (form s) judged and not merged over one A73
tuning cell; D2 at the root screened and not frozen** (`METRICS.md`, round
47; open question 32; branches `r47-pathvec`, `r47-d2-root` and their pads).
- Sized on round 46's judged null pairs (form f's own pair, the new
  master's code, beside master's): one path vector reserved at its first
  growth +20.2, +19.6 and +14.9 over nulls of 7.17, 2.66 and 1.80; D2 at the
  root, by a trial build's counted instructions, +3.8, +3.4 and +2.6;
  `kept`'s registers, the reporting frame's parts, the call's entry and
  `type`'s own part under the nulls; the lookup +88 as a ceiling, no form
  designed.
- Form p (`7ac3e69`, one vector of `PathSeg` in entry order, `error_path`
  taking the keyword segments first, `kept` with one length and a room test,
  `detached` with a path of its own) refused by the stack bar (`kept`'s
  frame 16 bytes larger on x86-64); form q (`7b675c8`: the room tested as
  the pushes test it, a cold re-entry growing it) refused by the aarch64
  frame condition (`through` 16 bytes larger); form s (`03078d6`: the
  chain's `` segments pushed out of line) passed the checks, the code
  read on both architectures, the stack bar (64 KiB lower on 41 of 75
  rows), the differential with two controls caught, and the screening
  (+7.04 and +6.97 in Zen 3's d16, +6.31 and +6.25 in f64, +2.12 and +1.96
  on the A73).
- Form r (`4e93cfa`, the verdict's root frame making each op's choice in
  its loops) screened: the keyword verdict 2.5 to 5% faster on Zen 3, but
  f64 scores -0.17 and -0.82: not frozen.
- Form s judged (Zen 3 d16, f64, l64, n23 and n23f; the A73 d16 and f64
  full, n23 routine): weighted +36.40, +35.30 and +27.29 (+32.42 and +27.29
  under the next compiler); no tripwire; of three losses by own time two
  follow the build (the held-out `ss/intlayer` invalid with every error on
  Zen 3, 5.3 to 7.3%, its pad within 5% in f64; `err/unevaluated_items`'
  verdict) and one follows the change: `ss/linutil-tab-data` invalid with
  every error on the A73, 1.121 and 1.128 by own time, the form's pad 1.136
  and 1.129, master's 1.004 and 1.015 (callgrind: 16.6% more instructions,
  `error_path`'s two filtered passes at each of its errors). A floor break:
  not merged; open question 32.

**The twenty-ninth round (2026-11-26): lead 1's remainder sized, the checks
of smalti-json's document access that the parse already guaranteed; not
built** (`METRICS.md`, round 48; open question 33; measurement builds in
`bench/out/e48/`, scratch).
- Zen 3's profile of master `1d28e1a` on the tuning set, read instruction
  by instruction, and callgrind counts of measurement builds (`git archive`
  copies of smalti-json with one edit each, never committed); no session
  timed for the sizing.
- The type matched twice is gone: at every hot site the compiler dispatches
  once on the tag's type bits, which `ValueType`'s discriminants equal; a
  safe restructure of `value_type` adds 1% of instructions (-5.20, -4.30 and
  -3.05 counted). Nothing measurable is free without `unsafe` (the key's
  string test +0.95 at most).
- Unchecked reads inside the accessors (U2: the arena read at a slot of a
  container read in bounds, and every string span by `str::get_unchecked`;
  `Value`'s own read checked): weighted +35.15, +33.43 and +25.05 by the
  samples of the check instructions, +84.15, +84.08 and +65.62 by the
  measurement build's counted instructions (SchemaStore's verdict at 0.906
  and 0.918 of master's instructions), over round 46's nulls of 7.17, 2.66
  and 1.80; the arena reads alone +5.08 to +13.25 in d16, the string spans
  +24.82 to +55.11. Their proof is smalti-json's rung R3 (the arena well
  formed, a type invariant of `Document`). Open question 33.
- The measurement build `v` screened on Zen 3 before the decision (routine
  sets, d16 and f64, `n0 v1 xv np`): +7.95 and +8.13 in d16, +9.77 and
  +11.12 in f64, over the same sessions' nulls of 0.42 and 1.04;
  SchemaStore's verdict at 0.929 to 0.956 of master's validate time, every
  error at 0.966 to 0.989; no row past 5% for both builds in both layouts.
  On the A73 (d16, five runs, one unattended queue on the N2): +4.38 and
  +4.49 over nulls of 0.17; SchemaStore's verdict at 0.910 to 0.917, every
  error at 0.938 to 0.963; no row past 10%. Open question 33 recommends
  R3; approved on 2026-12-06, the proof first (open question 33, answered;
  Decisions).

**The thirtieth round (2026-12-06): round 47's form s reworked (form t),
judged and merged** (`METRICS.md`, round 49; open question 32, answered;
branches `r49-pathvec`, merged, and its pad).
- Form t (`e1be9a7`, on form s made again on master `e3c4339` as
  `6fcfcb5`, `ff83eaf` and `859e7f3`): `report` copies the path into the
  error whole; the error's `instance_location` and `keyword_location`
  each take their own segments when read; `detached` builds a name's
  path in entry order; `error_path` and the error's split gone. The dump
  of every error master's byte for byte.
- Counted on `ss/linutil-tab-data` invalid with every error: master
  35,241 instructions, form s 38,534, form t 30,025. Sized on round 47's
  judged null pairs: +45.23, +47.97 and +34.44 (form s's own shares
  +33.82, +36.43, +25.42).
- Checks, the code read on both architectures (no recursion-path frame
  larger than master's), the stack bar (never above master's, 41 rows
  64 KiB lower), the differential and three controls: pass. Screened:
  Zen 3 +7.82 / +9.55 (d16) and +11.11 / +8.60 (f64) over nulls of 1.48
  and 1.94, the A73 +2.19 / +2.23 over 0.21; the A73's fourteen keyword
  total rows past 10% timed alone within it.
- Judged (Zen 3 d16, f64, l64, n23 and n23f; the A73 d16 and f64 full, n23
  routine): weighted +51.87, +49.98 and +35.86 (+31.73 and +27.60 under
  the next compiler); no tripwire; flagged cells placement but one loss by
  own time, the held-out `ss/rehyperc` valid's verdict total on Zen 3,
  which follows the build (master's pad as slow); the blocking case of
  round 47 at 0.810 to 0.857 of master's own time on Zen 3 and 0.872 and
  0.889 on the A73. Every rule passes: merged, the tip's d16 and f64
  builds byte for byte the judged ones and the merge's checks passed.

**The thirty-first round (2026-12-06): es-regex's pin moved to its 0.1.0
release, judged, not merged by the rules, then merged on the
maintainer's approval** (`METRICS.md`, round 50; open question 34,
answered; branches `r50-pin`, `82cc640` on master `9e7cea9`, and its pad
`r50-pin-pad`, `075dd52`; on master as `64817df`).
- The move (stage 8's "Next"; Decisions, 2026-12-06): `es-regex.pin`
  from `a8017de` to `32fcbee`, and the version the two lock files name
  (0.0.0 to 0.1.0); `src/ecma.rs` unchanged. The dependency checked
  again at `32fcbee` before any timing build, as round 22 checked
  `a8017de`: nothing that `AGENTS.md`'s "Dependencies" states changed.
- Checks, the dump of every error, the pattern differential (1,406
  patterns, 42.4 million matches, no acceptance or verdict changed, three
  controls caught), the agreement check, the internal differential with
  three controls and the stack bar: pass. The code read on both
  architectures: the matching code and the evaluators master's
  instructions; construction and placement differ.
- Judged (Zen 3 d16, f64, l64, n23 and n23f; the A73 d16 and f64 full,
  n23 routine): weighted -6.74, -2.82 and -5.42 (+0.29 and +0.61 under
  the next compiler), inside the same sessions' nulls; own validate time
  within 1.5% of master's, the pattern cases alike; no tripwire; Zen 3's
  eleven losses by own time all follow the build. The merge test fails
  in d16, f64 and l64: not merged.
- Merged (2026-12-06): the move approved by the maintainer as judged
  (open question 34; Decisions, 2026-12-06). Master having moved by the
  record of rounds 50 and 51 alone, the pin commit was made again on
  `270caf4` with the judged tree (`r50-pin-merge`, `64817df`), its d16
  and f64 builds byte for byte the judged ones, the merge's checks passed
  on the tip, and master was fast-forwarded.

**The thirty-second round (2026-12-06): item 4's remainder, the
property-name lookup; six forms sized, one screened, none frozen**
(`METRICS.md`, round 51; branches `r51-look-a` to `r51-look-e` and
`r51-look-g`, none merged).
- The profile (Zen 3, master, the tuning set): the lookup 7.62% of the
  verdict's samples and 6.21% of every error's (SchemaStore 9.36% and
  7.62%), spread over the heads' compare, the key's head and the scan;
  not branch bound. Counted per SchemaStore validation: 146.7 lookups
  for the verdict, 86.6% of them on lists of up to eight names, of
  which 55.5% miss, and 98.4% of the misses have no name of the key's
  length.
- The forms, each counted and sized on round 50's judged null pairs
  (nulls 8.54, 4.94 and 7.61) before any timing build, and each frame
  read on both architectures before timing:
  - a: the lengths compared as the bytes of one word. It adds
    instructions; sized -2.91, -2.72 and -2.17.
  - b, c, e: an entry per length read first, with a chain to the next
    name of that length; c reads the entry for every list and takes the
    key's head once; e follows the chain in the verdict's passes alone.
    Sized +7.38 / +6.54 / +4.96, +6.77 / +6.47 / +4.91 and +6.08 /
    +5.76 / +4.38: each clears in f64 alone.
  - d (no chain) and g (the reporting search's entry deciding misses
    alone): sized +3.34 / +3.52 / +2.44 and +2.59 / +2.93 / +2.32,
    under.
- Every form that reads the entry in the reporting passes grew one of
  `Cx<true>::object_in_order_narrow`'s or `_wide`'s frames by 16 bytes
  (with b also two of the verdict's): on aarch64 in b, c, d and e, on
  x86-64 in b, e and g. These frames are on the recursion path (form b's
  stack probe: 16 KiB deeper on 1,001 nested objects), so freeze
  condition (5) refuses each. The object passes' own frames are now part
  of the code read on both architectures; earlier lists named only
  their wrappers.
- Form c (x86-64 frames master's, the stack bar equal to master's on
  all 75 rows) was screened in Zen 3's d16 before its aarch64 read:
  +0.74 and +1.05, nulls -2.22 to +1.88. Its counted shares applied to
  that session's null pairs give +0.78: the counts held, and a gain of
  about 1% of SchemaStore's validations, most of it on draft 7 schemas
  outside the routine sets, cannot pass a routine screening's gate even
  where it clears the full-set sizing.
- Nothing judged or merged. Machine time: Zen 3 timed 18 minutes (the
  profile and its counters, the screening and a stopped f64 session),
  the A73 6 minutes (form b's stopped screening).

**The thirty-third round (2026-12-06 and 07): item 5's arrays and
counts; form b judged, not merged by the rules over one tuning cell and
the next compiler's n23f, then merged on the maintainer's approval**
(`METRICS.md`, round 52; open question 35, answered; branches
`r52-items-a` (`a5add9e`, form a) and `r52-items-b` (`2ba6d53` on it,
form b), its pad `r52-items-b-pad` (`26d2ce5`); `r52-unique-u`
(`7df2ea8`, form u); on master as `c4c923d` and `d91f7a0`).
- The profile (Zen 3, master, the tuning set): the array functions
  5.79% of the verdict's samples (SchemaStore 5.38%), the verdict's
  `items_op` 4.93%, of which smalti-json's iteration 1.65 and the
  validator's own code about 3.1; `uniqueItems` 0.38; the count keywords
  0.32, and 0.23 with every error: no lead. Counted per SchemaStore
  validation: 5.57 arrays and 16.24 items for the verdict; 97% of the
  arrays with `items` alone; 4.88 items a `$ref` alone, 8.71 a `type`
  alone.
- The forms, each counted and sized before any timing build, each frame
  read on both architectures before timing:
  - a: the verdict's `items_op` a chooser, `items` alone to `items_all`
    (the item subschema read once an array, a `$ref` alone followed
    once, the hops added to the depth around the loop), every other
    array to `items_general`. Sized +11.27, +10.62 and +8.79, and +2.67
    and +2.60 on the screening's scale; refused by freeze condition (5):
    the reporting `Cx<true>::items_op` grew 16 bytes on aarch64, and
    `items_general`'s frame exceeded master's `items_op`'s on both
    architectures.
  - b: a with `items_general` taking `items_op`'s arguments and
    looking the spec up as master did: every recursion-path frame
    master's on both architectures, the new `items_all` smaller. Sized
    +11.06, +10.39 and +8.56, and +2.42 and +2.37.
  - u: `uniqueItems` without its vector up to 16 items: +1.09, +0.77 and
    +0.45 (+2.92, +2.48 and +1.77 with the allocator counted); not
    screened.
- Form b: checks, the stack bar (never above master's; arrays under a
  `$ref` alone 2,100 deep need 616 KiB against 904 in the verdict), the
  differential with seven new chain families and four controls: pass.
  Screened: Zen 3 +5.70 / +6.43 (d16) and +1.43 / +2.35 (f64) over nulls
  of 0.52 and 1.34, the A73 +2.51 / +2.61 over 0.50; no row held back.
- Judged (Zen 3 d16, f64, l64, n23 and n23f; the A73 d16 and f64 full,
  n23 routine): weighted +22.84, +9.14 and +6.97 (+11.84 and -2.11 under
  the next compiler); no tripwire; of Zen 3's nine losses by own time
  eight follow the build and one follows the change,
  `ss/minecraft-pack-mcmeta` valid's verdict, which runs master's
  instructions exactly; n23f negative inside its nulls, from the total
  rows' parse. Not merged by the rules; open question 35.
- Merged (2026-12-07): the cell approved as a recorded loss up to its
  measured size and n23f's -2.11 as an approved next-compiler result
  (open question 35; Decisions, 2026-12-07). Master having moved by
  round 52's record alone, form a's and form b's commits were made again
  on master `be5026e` with the same trees (`r52-items-merge`: `c4c923d`,
  `d91f7a0`); the d16 and f64 builds byte for byte the judged ones, again
  after the sources were touched; the merge's checks passed on the tip;
  master fast-forwarded.
- Machine time: Zen 3 timed about 4 h 54 min (the profile 3 minutes,
  the screening 30, the judged sessions 4 h 21 min); the A73 3 h 40 min
  (the screening, the rows alone, the judged sessions).

**The thirty-fourth round (2026-12-07): item 5's applicators; form k
judged, not merged over one held-out cell that follows it**
(`METRICS.md`, round 53; branches `r53-app-r` to `r53-app-k`, form k
`a8b1f57` on forms h, g and f, its pad `r53-app-k-pad` (`8ee8420`)).
- Counted: 33,750 of the tuning set's 35,952 `if` calls are
  `ss/cloudify`'s, an `allOf` of 125 `if`s at each node, each condition
  a tag's `const`. Form k decides such a condition by a dispatch of one
  branch and lets the `allOf` pass over the entries ruled out; forms f
  and g failed the stack bar, h the aarch64 frame read.
- Judged: weighted +26.18, +30.90 and +21.28 (+16.26 and +23.38 under
  the next compiler); `ss/cloudify` at a fifth of master's time. Not
  merged by the rules: `ss/abc-supply-plan-14.3.0` invalid's verdict, a
  held-out cell, follows the change (6.7% and 7.6% slower by own time
  in Zen 3's d16 and f64), as the same schema's tuning versions do on
  objects that hold none of the conditions' tags.
- Machine time: Zen 3 timed about 4 h 3 min (the screening 30 minutes,
  the judged sessions 3 h 33 min); the A73 3 h 39 min.

**The thirty-fifth round (2026-12-08): form k reworked against its
held-out loss; form n judged and merged** (`METRICS.md`, round 54;
branch `r54-app-n` (`4d250fb`, on `r53-app-k`), its pad
`r54-app-n-pad` (`2d7007e`); on master as `d02ea3f` to `b0d71d0`).
- Located on the tuning set's versions of the same schema alone
  (callgrind by function): form k looks the tag up four times an
  `allOf` in an object that holds neither tag, where master walks the
  object twice; its instructions nearly master's (+1.8%), its own time
  4 to 6% above master's when those sets are timed alone.
- Form n: the verdict's `allOf` reads the tag and the type once, and
  where only the verdict is wanted (no annotation, no dynamic scope, the
  depth bound far enough) evaluates an exact entry as its `then`, one
  level deeper, with no frame, condition or lookup of the entry's own.
  Counted 10.8% below master on those sets; sized +29.90, +29.72 and
  +23.67, and +8.61 and +8.43 on the screening's scale. Checks, the
  stack bar (nine rows lower, none higher), the frames on both
  architectures, the differential and eight controls (two caught once
  round 54's cases grew by a `then` that is a resource of its own and by
  integer-typed entries): pass.
- Screened at weighted +11.81 and +11.78 (d16) and +9.02 and +11.35
  (Zen 3's f64); the A73's rows alone within 2%; frozen. Judged:
  weighted +28.55, +36.56 and +24.46, +20.09 and +35.24 under the next
  compiler; the held-out cell at 0.905 to 1.002 of master's own time on
  Zen 3 and 0.913 and 0.935 on the A73; six Zen 3 losses by own time,
  all following the build (five keyword cases with `patternProperties`
  that run master's instructions, and `ss/tsconfig` invalid's verdict).
  Merged by the rules (Decisions, 2026-12-08): the tip's d16 and f64
  builds byte for byte the judged ones, again after the sources were
  touched; the merge's checks passed; master fast-forwarded.
- Machine time: Zen 3 timed about 4 h 19 min (the tuning versions alone
  16 minutes, the screening 29, the judged sessions 3 h 34 min); the A73
  3 h 40 min (the screening, the rows alone, the judged sessions).

**The thirty-sixth round (2026-12-08): item 5's `const` and `enum`;
form d judged, not merged over one held-out cell that follows it; numbers
not worth a round** (`METRICS.md`, round 55; branches `r55-ce-a` to
`r55-ce-d`, form d `b433c4b` on forms c, b and a, its pad
`r55-ce-d-pad` (`d56a117`)).
- Sized again on master: `const` and `enum` 2.65% of the verdict's
  samples, none of it taken by form n; 42% of the verdict's `scalar`
  calls on SchemaStore's tuning instances are a subschema of one
  `const` or `enum` with a `type` before it at most. Numbers would need
  a form taking about 62% of all their work to clear d16's largest
  null: not taken up.
- Form d decides such a subschema by `ce_lone` (an enum on a string by
  the set's strings alone once the `type` admits a string), from both
  evaluators' `small` and in `scalar_kept`; form a sized too close to
  the nulls, form b's reporting path checked a failing subschema three
  times, form c failed the stack bar (a function of its own for the
  reporting side grew two recursion-path frames by 16 bytes on x86-64).
  Checks, the stack bar (every row master's), the frames on both
  architectures, the differential and eight controls (one an equivalent
  mutant): pass.
- Screened at weighted +6.82 and +4.46 (d16) and +2.03 and +4.52 (Zen
  3's f64); the A73's rows alone within 1%; frozen. Judged: weighted
  +18.96, +5.86 and +8.44, +15.44 and +9.28 under the next compiler;
  SchemaStore's valid verdict 0.970 to 0.992 of master's own time on Zen
  3 and 0.983 and 0.984 on the A73. Not merged by the rules:
  `ss/settings.job` valid's verdict, a held-out cell, follows the change
  (1.094 and 1.056 by own time in d16 and l64, the form's pad 1.061 and
  1.111, master's pad 0.987 and 0.978). The tuning set holds no version
  of that schema and no row that loses likewise.
- Machine time: Zen 3 timed about 4 h 5 min (the profile 75 seconds,
  the screening 29 minutes, the judged sessions 3 h 35 min); the A73 3 h
  38 min (the screening, the rows alone, the judged sessions).

**The thirty-seventh round (2026-12-08): the leads ranked again on both
cores; the literal pattern shapes taken (form c), screened under the
nulls and not frozen; the validator's own bounds checks sized**
(`METRICS.md`, round 56; branches `r56-lit-a`, `r56-lit-b`,
`r56-lit-c` (`80ef79a`) and its pad `r56-lit-c-pad` (`3ccaf94`)).
- Ranked again (round 31's method, both cores): the validate gap
  +162.57 on Zen 3 and +179.67 on the A73; the frames 75% and 80%, their
  heads 40% and 43%; smalti-json's access 57% and 53%; the object
  keywords 26% and 22%; arrays, the applicators, `const` and `enum`,
  allocation, `type` and numbers 3 to 8% each; the patterns 0% and 1%.
  Sized as a form is, U3's checks clear (+37.59, +36.35 and +28.37 on
  round 50's nulls), and smalti-json's access beside them is +106
  against serde_json's by the estimate; the lookup's ceiling is +106.07,
  +106.34 and +82.01.
- The literal shapes: 4.57% of SchemaStore's valid verdict samples on
  Zen 3, 4.41% of its instructions (counted after the screening); a
  ceiling of +43.48, +43.54 and +34.01 on round 50's nulls. Forms a and
  b (bytes behind a flag) sized under the nulls in d16 and l64; form c
  (byte-wise shapes as variants of their own, a class as the 256-bit set
  of the bytes it admits) counted at +3.69 and +3.39 and sized +11.65,
  +11.30 and +8.52, and +2.05 and +2.10 on the screening's scale. Checks,
  the stack bar (every row master's), every function's frame on both
  architectures, the pattern differential (1,307 patterns, about six
  million strings, no mismatch), five controls (each caught) and the
  validator differential pass.
- Screened: Zen 3 +0.81 and +1.91 (d16, nulls 1.52), +0.97 and +1.04
  (f64, nulls 1.04); the A73 +0.60 and +0.21 weighted (nulls 0.37). The
  judge gate fails in both Zen 3 layouts: not frozen. Form c takes the
  shapes from 4.41% of the valid verdict's instructions to 3.24% and
  gains about that on its time; the forms' hypothesis, that the
  microcoded shift made the shapes' time exceed their instructions'
  share, is refuted.
- The validator's own bounds checks: 2.26% and 0.30% of SchemaStore's
  valid verdict samples (index tests and `get`'s), +16.28, +14.46 and
  +11.35 as a ceiling; new `unsafe`, open question 36.
- Machine time: Zen 3 timed about 36 minutes (the profile 2.5 minutes,
  the screening 33); the A73 about 32 minutes (the profile, the
  screening).

**The thirty-eighth round (2026-12-08 and 09): the validator's own
bounds checks by safe means; form a judged and merged** (`METRICS.md`,
round 57; branches `r57-bounds-a` (`779e9ba`), its pad
`r57-bounds-a-pad` (`0fcbe9f`), and the merge's `r57-bounds-merge`).
- Counted on master (callgrind, by instruction, each instruction filed
  by its inline chain): the checks 4.91% of the verdict's instructions
  and 3.77% of every error's (round 56's profile: 2.40% and 1.77% of the
  samples); all of them, sized, +39.76, +38.56 and +29.74 on round 50's
  nulls. The frames' heads hold one saving the counts show (the
  dynamic-scope and `unevaluated*` tests as one flag, about two
  instructions a frame): too small to build alone.
- Form a: the sections through one window, `Span` offsets and lengths,
  the subschema passed to `small` and `through`, looked up once in
  `through` and `items_all`, `all_of` over a slice, `member_here`
  building no name in the verdict, `names_report` given the keyword set.
  Four versions: with `Sub` at 28 bytes its index took three
  instructions and two registers, and the narrow object passes given
  their keyword set grew their frames by 96 bytes (sized under d16's and
  l64's nulls); at 32 bytes six recursion-path frames grew on x86-64
  (bisected: the index's register allocation, and two changes taken
  back); at 36 bytes every x86-64 frame master's or smaller, with
  `scalar_kept` 16 bytes larger on aarch64, which form a mends. Counted
  at 0.968 and 0.977 of master's instructions, sized over every null on
  both scales. Checks, the stack bar (37 rows below master's, none
  above), every function's frame on both architectures, the differential
  (no mismatch, no panic) and eight controls (each caught in slot a
  alone): pass.
- Screened at weighted +1.29 and +1.45 (d16) and +3.40 and +3.05 (Zen
  3's f64), over the nulls; no Zen 3 row to time alone, the A73's one row
  level alone; frozen. Judged: weighted +4.72, +11.59 and +8.31, +12.71
  and +14.45 under the next compiler, 20 to 53% of the count's sizing;
  own validate time over the tuning set 0.978 to 0.989 of master's on
  Zen 3 and 0.983 and 0.984 on the A73, about half of the counted fall.
  One Zen 3 loss by own time, `ss/pre-commit-hooks` invalid's verdict
  (1.212 and 1.235 in d16 and l64; the form's pad 0.996 and 1.278,
  master's pad 0.997 and 1.042), follows the build. Merged by the rules
  (Decisions, 2026-12-09): the tip's d16 and f64 builds byte for byte
  the judged ones, again after the sources were touched; the merge's
  checks passed; master fast-forwarded.
- What is left of the checks: 3.16% of form a's verdict instructions and
  2.63% of every error's, mostly the narrow object passes' slot and name
  indexing and `get` in `eval`; sized by count over every null, by the
  profile's share under l64's (open question 36).
- Machine time: Zen 3 timed about 4 h 3 min (the screening 30 minutes,
  the judged sessions 3 h 33 min); the A73 about 3 h 38 min (the
  screening, the row alone, the judged sessions).

**The thirty-ninth round (2026-12-09 and 10): the frames lead; a
schema object that runs one op at most decided without its frame's
loop, in both evaluators (form b), judged and merged** (`METRICS.md`,
round 58; branches `r58-one-a` (`ea6ff82`), `r58-one-b` (`394e79c`),
its pad `r58-one-b-pad` (`325db37`), and the merge's `r58-one-merge`).
- Counted on master by instruction, each counted instruction filed by
  the function around it: the verdict's frame is 8.86% of the
  verdict's instructions (SchemaStore's valid instances 11.70%), 108
  instructions of its own a frame over 139,039 frames; the reporting
  frame takes 136. By shape (a counting build with a statistics
  module): 71,142 of the verdict's 138,946 frames below the root run one
  op after their leading `type` (81% on SchemaStore's valid instances),
  65,420 two (58,901 of them `minItems` and `items`); with every error,
  51,226 of 61,687 reporting frames run one. The target, a frame of one
  op, is new: no earlier round took the frame away (items 2 and 3 took
  its parts).
- Form a: a schema object whose frame runs at most one op for an
  instance of every type keeps, in `Sub`'s padding, the op's window
  offset for each value type (or that it holds, or that its leading
  `type` fails); the verdict's `framed` only chooses, each way out a
  tail call, and `one` runs the op at the frame's depth without the
  frame. Counted at 0.964 of master's verdict instructions and 0.993 of
  every error's, sized +26.02, +24.56 and +19.54 (round 50's nulls) and
  +5.27 and +5.23 (the screening's scale). Form b, on form a: the
  reporting evaluator's `framed` chooses too, its `one` leaving to the
  frame a failure at the depth bound, a failing leading `type`, a record
  of evaluated members or items and `format` annotations. Counted at
  0.964 and 0.959, sized +49.73, +48.90 and +38.28, and +9.60 and +9.33:
  the round's form. Its first build grew the reporting `detached`'s
  frame by 112 bytes on both architectures (stack colouring gave its
  two contexts a slot each where master's shared one); `detached` now
  only chooses between two functions, each master's frame or smaller.
- Checks, the stack bar (none deeper, 30 rows shallower), every
  function's frame on both architectures (none larger), the
  differential (2.64 million instance runs, no mismatch, no panic) and
  eight controls (each caught in slot a alone): pass.
- Screened: the A73 +2.16 and +2.40 (nulls at most 0.09), its two rows
  past 10% level alone; Zen 3 d16 +8.61 and +8.37 (nulls at most 0.79),
  f64 +6.85 and +6.56 (0.64), no row past 5%; weighted d16 +9.15 and
  +8.97: frozen. Zen 3 had no window for timed runs until after the
  A73's judged sessions, which ran before its screening on builds made
  before them, read for T1 alone until the freeze.
- Judged: weighted +47.79, +39.43 and +47.21, +43.91 and +43.48 under
  the next compiler, each outside the same sessions' nulls; 96%, 81%
  and 123% of the count's sizing. Own validate time, SchemaStore's valid
  verdict 0.941 to 0.956 of master's on Zen 3 and 0.958 to 0.962 on the
  A73 (held-out 0.941 to 0.958 and 0.961 to 0.962), every error 0.944 to
  0.960 and 0.956 to 0.961, the keyword cases 0.980 to 1.005. No loss
  (57 Zen 3 and 3 A73 flags, each past the bound in one layout at most),
  no tripwire. The form's pad in f64 runs 5 to 7% slower than the form
  on a fifth of the rows by its own placement, which timed that session
  twice. Merged by the rules (Decisions, 2026-12-10): the tip's d16 and
  f64 builds byte for byte the judged ones, again after the sources were
  touched; the merge's checks passed; master fast-forwarded.
- What is left of the frames: the two-op frames (`minItems` with
  `items`, almost all in the whole schemas' cases), the objects the
  table leaves out (`unevaluated*`, a dynamic scope, a leading
  `integer` without `number`), the root's frame and the call's entry
  (item 2), the reporting frame's parts where it still runs (item 3);
  each to be counted on the new master before it is sized.
- Machine time: Zen 3 timed about 6 h 42 min (the screening 47 minutes,
  the judged sessions 5 h 55 min, f64 twice; under a desktop indexer's
  load, 1 h 56 min of it waiting for a quiet machine); the A73 about 3 h
  39 min (the screening, the rows alone, the judged sessions).

**The fortieth round (2026-12-10): smalti-json's U3 judged through the
validator** (`METRICS.md`, round 59; smalti-json's branch `r3-wf` at
`9b3a977`; no branch here, nothing merged into the validator's code).
- Open question 33's answer (2026-12-06) has U3 judged here by a judged
  round on the full sets once it lands in smalti-json; it lies on
  `r3-wf` since smalti-json's round 199, proven, not timed there, its
  merge held until this round reports.
- Three questions, settled before anything was timed: the counted
  build passes `--cfg smalti_unchecked` on x86-64 already (Decision
  2026-11-04: the same flags on every target), where with `c505c1f` it
  compiled nothing and with `9b3a977` it compiles U3, so there is no
  counted-build change to make; the comparison is round 58's judged
  binaries (master's code, smalti-json `c505c1f`) against the same
  commits built with `9b3a977`; the judgment is this crate's, of the
  move as it reaches the validator, applied as to a change here, and
  smalti-json's own rules still apply to U3 there.
- The dependency checked again: no dependency, toolchain, licence or
  API change; two `unsafe` blocks more, both U3's, compiled only in the
  opt-in build.
- Counted at 0.923 of master's verdict instructions and 0.938 of every
  error's (SchemaStore 0.902 and 0.931; the keyword cases 0.974 and
  0.984); the branch without the flag counts as master. Sized +92.19,
  +92.46 and +73.00 (round 50's nulls) and +19.25 and +18.66 (the
  screening's scale).
- Checks (the opt-in tests with debug assertions too), the dump, the
  agreement check, the stack bar (none deeper, 29 rows shallower), the
  frames on both architectures (three recursion-path functions larger by
  16 to 48 bytes, most smaller), the differential (2.63 million instance
  runs, no mismatch, no panic) and three controls: pass.
- Screened: the A73 +4.71 and +4.52 (nulls at most 0.07), its nine rows
  past 10% (keyword cases' totals) within it alone; Zen 3 d16 +13.82
  and +13.84 (nulls at most 1.11), f64 +11.74 and +10.85 (1.14), its
  four rows past 5% in one layout within it alone; weighted d16 +15.00
  and +14.97: frozen.
- Judged (Zen 3 d16, f64, l64, n23 and n23f on the full sets; the A73
  d16 and f64 on the full sets, n23 on the routine sets): weighted
  +69.41, +60.96 and +46.79, and +49.51 and +38.55 under the next
  compiler, each outside the same sessions' nulls (7.21 at most), 64 to
  75% of the count's sizing; SchemaStore's valid verdict 0.921 to 0.929
  of master's own time on Zen 3 and 0.904 to 0.916 on the A73 (held-out
  0.920 to 0.928 and 0.913 to 0.918), every error 0.958 to 0.967 and
  0.935 to 0.939. No tripwire. Four cells of one family lose and follow
  the change: `ss/abc-inventory-module-data`'s invalid instances with
  every error, held-out 2.0.0, 5.1.0 and 5.2.0 and tuning 5.3.0, 4 to 7%
  slower by own time on Zen 3 in every layout (11 to 18 ns on rows of
  251 to 271 ns), 1.6 to 3.3% faster on the A73; counted, the move runs them
  in 0.963 of master's instructions, all but two of the fewer in the
  reporting evaluator's `object_in_order_narrow`, whose registers are
  assigned anew as smalti-json's shorter accessors inline into it (the
  instances on which round 20's form B lost the verdict). Six more losses
  follow the build, and every other flag is placement.
- Not taken by the merge test as if a change here (Decisions,
  2026-12-10): the held-out guard answers three of the four cells with
  reject or rework, and the fourth is a floor break. Nothing in the
  validator changes; `r3-wf`'s merge is smalti-json's and the
  maintainer's (open question 37). The lead it leaves: a rework in the
  validator's reporting object pass, built against `9b3a977` and aimed at
  the tuning case `ss/abc-inventory-module-data-5.3.0` invalid with every
  error on Zen 3, judged as this round judged the move.
- Machine time: Zen 3 timed about 5 h 50 min (the screening 55 minutes
  under a desktop indexer's load, the rows alone 2, the judged sessions
  4 h 53 min); the A73 about 3 h 40 min (the screening, the rows alone,
  the judged sessions).

**The forty-first round (2026-12-11 to 2026-12-14): the validator's
reporting object pass reworked for smalti-json's U3** (`METRICS.md`,
round 60; branch `r60-quick-j`, `1a3ab8c` on `c36b6c5`; built with
smalti-json's `r3-wf`, `9b3a977`).
- The decision of 2026-12-11 (open question 37): U3 is kept, the
  validator's own code is reworked first, more than one form if needed,
  and an exception for the one family that lost in round 59 applies only
  if no form passes. The held-out set was not profiled, counted or read
  for leads.
- Diagnosed untimed on the tuning case that lost
  (`ss/abc-inventory-module-data-5.3.0` invalid, every error): fewer
  instructions and ops with U3, no more mispredicts, more store-to-load
  forwards; its string read selects an address and loads through it, one
  load more between a member and its subschema, and the pass kept the
  name's pointer in the frame. That this latency is what the row showed
  is a hypothesis.
- Ten forms, each read before the next was made: the look-ahead forms a,
  c, d and e ran more instructions than they hid; g, round 20's split,
  puts a second frame on the recursion path; b, h, i and k grew a frame
  in one of smalti-json's builds, which the stack bar refuses (b and h by
  the probe in the default build, 16 to 32 KiB at the bound). Form j is
  form b, the lookup without a call (`find_quick`), with no member index
  carried through the loop: the index, which only the record of
  evaluated members reads, is found from what is left of the iterator.
- Counted at 0.917 of master's verdict instructions by geometric mean and
  0.939 of every error's (U3 alone 0.917 and 0.942); sized +95.04, +95.29
  and +75.21 (round 50's nulls) and +19.89 and +19.20 (the screening's
  scale).
- Checks, the dump, the agreement check, the stack bar (none deeper, 37
  and 66 rows shallower), the frames on both architectures, the
  differential (with a part added for property names over 16 bytes, which
  no older part held; 663,264 instance runs of it) and four controls:
  pass. On `c505c1f` alone the tests pass and the counts are master's.
- Screened: the A73 +4.73 and +5.43 (nulls 0.02); the family's tuning
  rows alone on Zen 3 at 1.003 to 1.042 of master's against U3's 1.048
  to 1.063; Zen 3 d16 +14.26 and +10.78 (nulls at most 1.98), f64 +12.94
  and +12.41 (0.59); weighted d16 +15.44 and +12.14: frozen.
- Judged (Zen 3 d16, f64, l64, n23 and n23f on the full sets; the A73
  d16 and f64 on the full sets, n23 on the routine sets): weighted
  +75.14, +63.28 and +52.29, and +40.75 and +53.84 under the next
  compiler, each outside the same sessions' nulls (4.29 at most, 7.94 in
  n23), 66 to 79% of the count's sizing. The family that lost runs at
  0.981 to 1.021 of master's own time on Zen 3 in every layout, held-out
  versions included, and 0.930 to 0.954 on the A73. Two losses by own
  time, `ss/popxf-corr-1.0` valid's validate rows, follow the build; no
  cell blocks; no tripwire.
- **Passed by the merge test** (Decisions, 2026-12-14), and landed the
  same day beside `r3-wf`'s merge into smalti-json (`17ad21c`), its
  counted builds the judged ones but for panic locations.
- Machine time: Zen 3 timed about 6 h 40 min (the family's rows alone 2
  minutes, the screening 1 h 6 min and 15 minutes of a void start, the
  judged sessions 5 h 17 min, under a desktop indexer's load); the A73
  about 3 h 40 min (the screening, the rows alone, the judged sessions).

**The forty-second round (2026-12-14 to 2026-12-15): the passes over an
object's members, each member checked against one word** (`METRICS.md`,
round 61; branch `r61-member-k5`, `c2ce286`, its record on
`r61-merge-k5`, merged as `3f76179` on 2026-12-15; built with
smalti-json `17ad21c`).
- The leads counted again with U3 in (counts by function on the tuning
  set, the gap from round 60's judged d16 session): +81.90 on Zen 3 and
  +88.96 on the A73; the three object passes are the largest functions
  of both evaluators. The held-out set was not profiled, counted or
  read for leads.
- Ten forms (a to j), each counted and its frames read before the next;
  form i passed every untimed gate, was screened at +22.46 and +23.37 on
  Zen 3 and +7.90 on the A73, and was not frozen:
  `gen/unevaluated_properties`, which the general pass takes, ran 6 to
  8% slower by own time in both layouts, for both builds and its pad.
- Form k: form i with the spec and the general passes master's byte for
  byte, the plain passes' data in a record of its own per spec. Its
  first build (`8ba837e`) failed the count gate (the entries set up a
  frame to read a second vector; three cases 5.1 to 5.9% more); with
  the plain passes' two bits in the top of `min_len`'s word it passed
  every gate: 0.932 of master's verdict instructions and 0.918 of every
  error's, sized +102.56, +102.69 and +81.22.
- Screened: Zen 3 d16 +21.36 and +18.93 (nulls at most 1.51), f64
  +23.22 and +22.97, the A73 +7.01 and +6.62; the rows past the bound
  for both builds, timed alone, past it in one layout only: frozen.
- Judged (Zen 3 d16, f64, l64, n23 and n23f on the full sets; the A73
  d16 and f64 on the full sets, n23 on the routine sets): weighted
  +106.41, +108.81 and +82.67, and +95.98 and +88.16 under the next
  compiler, each outside the same sessions' nulls (2.95 at most, 8.71
  in n23), 102 to 106% of the sizing. Three tuning cells lose by own
  time on Zen 3 and follow the build by the pads; no held-out loss; no
  tripwire.
- **Passed by the merge test.**
- Machine time: Zen 3 timed the screenings of forms i and k (43 and 42
  minutes), rows alone for some minutes, and the judged sessions (4 h
  32 min), under a desktop indexer's load; the A73 the screenings (28
  minutes each), rows alone and the judged sessions (3 h 13 min).

**The forty-third round (2026-12-15): the scalar family, a subschema of
assertions alone decided by a table and a number op's integers; form d
judged, not merged over one family that follows it** (`METRICS.md`,
round 62; branch `r62-scalar-d`, `697463b`, the forms as made on
`r62-sc-a` to `r62-sc-f`, its pad `r62-pad-d` (`78b639d`); built with
smalti-json `7238a5c`, 0.1.1, whose `src/` is `17ad21c`'s).
- The leads counted again on round 61's master (counts by function on
  the tuning set, the gap from round 61's judged d16 sessions): +18.36
  on Zen 3 and +21.30 on the A73; the scalar family sized largest. The
  held-out set was not profiled, counted or read for leads. Master's
  two lock files name smalti-json 0.1.1 (`e972c16`), so that the
  harness's locked builds resolve.
- Twelve forms (a, c to c3, d2 to d9), each counted and its frames read
  before the next; form d (d9) passed every untimed gate: 0.964 of
  master's verdict instructions and 0.956 of every error's, sized
  +40.70, +40.41 and +31.15.
- Screened: Zen 3 d16 +11.58 and +10.03 (nulls at most 1.01), f64
  +12.96 and +12.65, the A73 +3.01 and +2.87; the rows past the bound
  for both builds, timed alone, past it in one layout at most: frozen.
- Judged (Zen 3 d16, f64, l64, n23 and n23f on the full sets; the A73
  d16 and f64 on the full sets, n23 on the routine sets): weighted
  +49.95, +49.68 and +36.17, and +43.60 and +25.16 under the next
  compiler, each outside the same sessions' nulls (5.06 at most in the
  scored layouts, 7.39 in n23), 116 to 123% of the sizing. Ten cells
  lose by own time on Zen 3; eight follow the build by the pads, and two
  follow the change, both of the schema.org schemas with every error (a
  held-out one and a tuning one), which run 1.027 to 1.124 of master's
  own time in d16 and l64 with fewer instructions, while f64 and n23f
  run them faster than master and the A73 level. No tripwire.
- **Not merged by the merge test** (a held-out loss, reject or rework;
  a floor break).
- Machine time: Zen 3 timed the screening (56 minutes), rows alone for
  some minutes, and the judged sessions (4 h 39 min), under a desktop
  indexer's load; the A73 the screening (28 minutes), the rows alone
  and the judged sessions (3 h 10 min).

**The forty-fourth round (2026-12-16): round 62's form d reworked, the
verdict's object pass beside its `eval` and the dispatch's type test by
value; form e judged, passes the merge test, merged** (`METRICS.md`,
round 63; branch `r63-scalar-e`, `9c3657f`, the candidates as made on
`r63-sc-a` to `r63-sc-c`, its pad `r63-pad-e` (`d11bcb7`), master's pad
`r62-pad-m` (`89c6952`); built with smalti-json `7238a5c`, 0.1.1, and
es-regex `32fcbee`).
- The family's loss found by counters on its tuning cases alone (the
  held-out ones were not profiled): op-cache misses, read by Zen 3's
  op-cache sets, follow the slow build in each layout; instructions,
  branch misses, instruction-cache misses and store forwarding do not.
  Form d's new out-of-line verdict functions lie between `eval` and
  `object_quick_plain` and move the pass into the sets of `one` and
  `eval`; the reporting dispatch's type test, form d's node-first
  `type_matches`, retires more instructions there.
- A pad of 216 steps moves the code after it by about one 4 KB page, so
  it keeps Zen 3's op-cache sets, and cannot tell a set-indexed
  placement effect of the change's own code from the change; recorded,
  the cells read by the rule as it stands.
- Three candidates: C4 (`object_quick` written into `op`), C5 (C4 and
  the dispatch's type test as master's), C1 (`scalar_one` through a
  pass-on; not timed). C5 level on the family alone in d16, l64 and f64:
  form e, one commit on master.
- Every untimed gate passed; round 63's own differential cases
  (dispatched applicators typed by every kind of `type`, in every
  position) were extended until the control in the reporting `allOf`
  dispatch was caught. Screened: Zen 3 d16 +11.16 and +10.14 (nulls at
  most 1.77), f64 +11.28 and +11.18 (0.52), the A73 +3.52 and +3.13; no
  Zen 3 row past the bound for both builds, three A73 keyword totals past
  it and within alone: frozen.
- Judged (Zen 3 d16, f64, l64, n23 and n23f on the full sets; the A73
  d16 and f64 on the full sets, n23 on the routine sets): weighted
  +49.18, +56.52 and +38.62, and +41.90 and +28.89 under the next
  compiler, each outside the same sessions' nulls (5.83 at most in the
  scored layouts, 4.65 under the next compiler). The schema.org family
  0.914 to 1.010 of master's own time on Zen 3 and 0.984 to 1.031 on the
  A73 with every error. Four tuning cells lose by own time on Zen 3
  (`kw/type_string/invalid` verdict, `ss/popxf-corr-1.0` valid both
  modes, `ss/typingsrc` valid every error), each following the build by
  the pads, none with more instructions than master's; no held-out
  loss; no tripwire. **Passes the merge test**; merged as master
  `96127c8` on 2026-12-16, the merge's checks passing on it.
- Machine time: Zen 3 timed the family alone for some minutes a build,
  the screening (32 minutes) and the judged sessions (3 h 34 min); the
  A73 the screening (28 minutes), the rows alone and the judged
  sessions (3 h 10 min).

**The forty-fifth round (2026-12-16): the leads counted again, the
frames taken where an object goes to its plain pass; form c screened,
not frozen** (`METRICS.md`, round 64; branch `r64-obj-c`, `9d6cee2`,
the forms as made on `r64-obj-a` and `r64-obj-b`, its pad `r64-pad-c`
(`ceeba07`), master's pad `r64-pad-m` (`a3f3202`); built with
smalti-json `7238a5c`, 0.1.1, and es-regex `32fcbee`).
- The validate distance to parity is below zero on both cores (Zen 3
  -14.36, the A73 -5.71). The leads with a gap behind them: the frames
  (+23.4 and +42.1), the applicators (+20.9, +25.6), the arrays (+12.0,
  +12.4), allocation with every error (+10.9, +9.2), `const` and `enum`
  (+8.9, +10.5); sized at a fifth of their instructions, the frames
  +18.2, +16.4 and +12.9, the applicators +11.0, +10.1 and +8.0, the
  arrays +8.6, +7.3 and +5.9. The object passes (+91.1, +91.4 and +71.9;
  round 61's) and the scalar family (+21.2, +19.9 and +15.3; rounds 62
  and 63's) size larger, with little or no gap behind them.
- The verdict's `one` ran 70,940 times over the tuning set at 52.8
  instructions, about 40 of them on an object's way to its pass; 44,570
  of those calls were objects of a subschema that decides every other
  type by its table and runs a plain pass for an object.
- Three forms: a (the verdict alone, `object_frame` reading the table,
  the op and the spec itself: more instructions than `one`, and a larger
  frame in `items_all`), b (the spec's index in `Sub`, `required`'s
  count tested inside the pass: the invalid cases paid the pass's
  prologue), c (b with the count in `Sub`, both evaluators): chosen.
- Every untimed gate passed. The differential's own cases first missed
  one control (the reporting frame's `format` test) and were extended
  with `format` in marked objects' members until it was caught; one
  control changes no outcome (the mark given to a subschema that runs an
  op for another type too: an object runs the op the table names either
  way).
- Screened: Zen 3 d16 +3.76 and +1.76 (nulls at most 3.23), f64 +2.86
  and +3.54 (1.65), the A73 +1.48 and +1.61 (0.09); SchemaStore's valid
  verdict 0.964 and 0.973 of master's own time on Zen 3, 0.961 on the
  A73. Freeze condition (0) fails in d16: not frozen, not judged, not
  merged.
- Machine time: Zen 3 timed the screening (29 minutes), the A73 the
  screening (28 minutes).

**The forty-sixth round (2026-12-17): round 64's form c screened again
under freeze condition (0) as changed, frozen, judged, not merged over
four held-out cells that follow it** (`METRICS.md`, round 65; branch
`r64-obj-c`, `9d6cee2`, its pad `r64-pad-c` (`ceeba07`), master's pad
`r64-pad-m` (`a3f3202`), round 64's binaries, md5 checked against their
build records; the record on `r65-merge-c`).
- Freeze condition (0) changed by the maintainer (Decisions,
  2026-12-17): both builds above the session's largest null in Zen 3's
  d16 or in its f64. Master `f764aa3` differs from the form's parent
  `96127c8` by the record alone, so round 64's untimed gates stand.
- Screened as round 64: Zen 3 d16 +5.12 and +1.54 (largest null 2.99,
  the form's two builds against each other; master and its pad +0.05
  and -0.46), f64 +4.03 and +4.42 (0.44), the A73 +1.52 and +1.55
  (0.07); weighted d16 +5.50 and +1.93; no Zen 3 row past 5% in both
  layouts for both builds; the A73's three rows past 10% within 1.1% of
  master's when timed alone. Frozen through f64.
- Judged (Zen 3 d16, f64, l64, n23 and n23f on the full sets; the A73
  d16 and f64 on the full sets, n23 on the routine sets): weighted
  +19.94, +17.21 and +6.54, +17.22 and +17.80 under the next compiler;
  the pads' weighted nulls at most 7.54, 8.75 and 4.78 in d16, f64 and
  l64. Merge test passed; not merged: four held-out cells on the A73
  (`ss/abc-clinical-demand-forecast` 1.0.0 to 4.0.0, invalid, verdict;
  one schema in four versions) lose 14 to 15% by own time in d16 and
  f64 and follow the change by the pads. The held-out files were not
  inspected (Decisions, 2026-11-09), as no rework follows.
- Machine time: Zen 3 timed the screening (31 minutes) and the judged
  sessions (3 h 37 min), the A73 the screening (28 minutes), the rows
  alone and the judged sessions (3 h 07 min).

**Stage 6's tuning of one lead a round has ended** (Decisions,
2026-12-17): round 64's form c was not merged, and every lead with a
gap behind it left sizes +2.3 or less on the screening's scale, below
the nulls a screening has to clear. The leads below stay as the record
of where the remaining gap sits. The next step is a goal table on
master (stage 5's kind: every cell of both sets on every core, the A53
as its unscored column), read by mode, the verdict and every error, in
the validate rows, to tell whether json-schema-check's runtime mode is
faster than `jsonschema`'s runtime validator on validation alone, the
condition that holds stage 10 and the compile-time validators' column
(Decisions, 2026-11-07).

**The goal table again (2026-12-17)** (`METRICS.md`, round 66): round
31's measurement repeated on master `d24ae17`, every cell of both sets
on every core, without round 31's profile, and the validate rows read by
mode (Decisions, 2026-12-17, the reading of the condition). The rounds
since round 31 took json-schema-check's own validate time to 0.69 to
0.71 of what it was on Zen 3 and the A73 (0.72 and 0.73 on the A53).
With every error the runtime mode is faster than `jsonschema`'s on
validation alone on both cores; for the verdict it is at parity on Zen 3
and behind on the A73, so the condition that holds stage 10 is not met.
Where the verdict's gap lies, by group: on the A73 SchemaStore's invalid
instances (1.149) and valid ones (1.031) and the keyword cases (1.632, 4
of 83 faster); on Zen 3 the keyword cases (1.089), the whole schemas
(1.260) and SchemaStore's invalid instances (1.002). With every error
SchemaStore's valid instances stay behind on both cores (1.089 and
1.069). The leads below were not ranked again by this table.

**Next**, ranked by the leads' estimated shares of the validate gap on
Zen 3, the A73 and the A53 (`METRICS.md`, round 31, "The leads,
ranked"; estimates from the profile, overlapping where they say so;
ranked again on Zen 3 and the A73 in round 56, the thirty-seventh round
above: the frames 75% and 80%, smalti-json's access 57% and 53%, the
object keywords 26% and 22%), each a change with an A/B of its own:
1. **smalti-json's document access** (39%, 34% and 27% at serde_json's
   cost; overlapping 2 to 4): member iteration builds each key as a
   `&str` (two character-boundary tests and two bounds checks a
   member), every node read is bounds-checked, and the instance's type
   is matched twice (smalti-json's `value_type`, then the evaluator's
   match). An API in smalti-json, under its rules, the API the
   maintainer's (open question 27; `FINDINGS.md`, 11): what round 19
   named (a member's type with its key, a key without its `&str`
   checks) touches the key's slice and the type match, 14 to 23% of
   Zen 3's gap by round 31's reading of the instructions (their
   compares alone, all of their time); an unchecked node read 4% more,
   `unsafe` in smalti-json. Round 38 measured the safe part on a
   smalti-json branch (open question 27): the type index lost, the
   member iterator gained 1.5 to 3.6% of SchemaStore's verdict time on
   Zen 3 and under 1% on the A73; its control, the integer test of
   `type` out of line (`q27-int`), a change of the verdict's frame
   (lead 2) that needs no API, gained about as much on Zen 3 and more
   on the A73 by the routine sets; judged in round 40 (step 1 of the
   maintainer's decision): weighted +13.13, +2.76 and +0.15, its gain
   Zen 3's d16's and the A73's, not merged over one tuning cell that
   follows it (open question 29); the maintainer approved that cell
   (2026-11-25), and with master moved by round 42 the change was made
   again on the new master in round 43, where its gain was gone
   (SchemaStore's verdict 1 to 2% slower in Zen 3's d16, level in f64
   and on the A73): not judged, not merged (open question 30); step 2,
   the member iterator alone, measured against master in round 44: as
   round 38 used it, its verdict gain offset on Zen 3 by every error and
   its member pass 16 bytes deeper a level (the stack bar); in the
   verdict's passes alone with the pass split to keep the frame, judged:
   weighted +7.88, +13.08 and +5.48 (SchemaStore's verdict 2 to 3%
   faster on both cores), held back by a fixed cost on small objects
   that five held-out cells follow. **The API part (the member iterator
   and the type index) is closed** by open question 27's answer
   (2026-11-25; Decisions): no document-access API is added to smalti-json,
   the prototype stays on its branch `q27-access`, and `FINDINGS.md`'s item
   11 is a recorded gap. What is left on the lead is the unchecked node read
   (about 4% of Zen 3's gap by round 31's reading): new `unsafe` in
   smalti-json, so a reserved item, proposed to the maintainer with a
   measured ceiling and a proof plan under smalti-json's rules (its opt-in
   build already carries `unsafe` under `smalti_unchecked`, proved by
   Verus) before it is built. Sized in round 48 (open question 33; not
   built): the type is matched once already, and nothing measurable is free
   without `unsafe`; unchecked reads inside smalti-json's accessors (the
   iterators' arena reads and every string span, U2) take +35.15, +33.43 and
   +25.05 weighted by the profile's samples and +84.15, +84.08 and +65.62 by
   a measurement build's counted instructions, over nulls of 7.17, 2.66 and
   1.80; their proof is smalti-json's rung R3; the measurement build
   screened on Zen 3 before the decision at +7.95 and +8.13 in d16 and
   +9.77 and +11.12 in f64 over nulls of 0.42 and 1.04 and on the A73 at
   +4.38 and +4.49 over 0.17 (SchemaStore's verdict 4 to 9% faster),
   approved as smalti-json's rung R3, the proof first (open question 33,
   answered 2026-12-06; Decisions): proven in smalti-json (R3, branch
   `r3-wf`, `9b3a977`, its round 199) and judged here in round 59 (the
   fortieth round, above): weighted +69.41, +60.96 and +46.79,
   SchemaStore's valid verdict 7 to 8% faster on Zen 3 and 8 to 10% on
   the A73, not taken by the merge test over four cells of one family
   that follow it (`ss/abc-inventory-module-data`'s invalid instances
   with every error, 4 to 7% slower on Zen 3, three held-out); `r3-wf`'s
   merge is open question 37. The rework of the validator's reporting
   object pass on `9b3a977`, aimed at that family's tuning case, passed
   the merge test in round 60 (the forty-first round, above): weighted
   +75.14, +63.28 and +52.29, the family level with master; both landed
   on 2026-12-14 (smalti-json `17ad21c`). What is left of this lead has
   not been sized since;
2. **the verdict's frame** (29%, 32% and 28%; its own heads 11 to
   14%): `framed`'s entry and exit and its choice of the typed section;
   the small subschemas (9% of the verdict's time); the call's entry,
   the micro cell's (14 to 17% of the keyword cases' time); one keyword
   on a tiny instance still costs 6 to 7 ns over `{}` on Zen 3 against
   `jsonschema`'s 0.2 to 0.4. Round 26's remainder (the tenth round,
   above): `framed`'s entry and exit, the instance's type read, D1 at
   the root without the registers `is_valid` saves first. Round 32
   (the fourteenth round, above) took the instance's type read twice
   in the frame and in `scalar`, and the frame's dynamic scope
   (SchemaStore's verdict 0.95 to 0.98 of master's validate time on
   Zen 3 and the A73); what it leaves: the keyword cases' call entry
   (the verdict's evaluator built with fifteen words of empty
   vectors), `scalar`'s loads hoisted before its loop, `op`'s choice
   in the frame's loop. Round 33 (the fifteenth round, above) sized the
   call's entry from round 31's profile and built nothing: the four
   report vectors' stores are 3.5% of the keyword cases' verdict time
   on Zen 3 (2.1% on the A73) and 0.3 to 0.5% of SchemaStore's, a
   ceiling of weighted +1.99 (the micro cell +0.02), less than the null
   spread of a judged session in every scored layout; the whole entry
   (the evaluator's
   construction and `is_valid`'s saved registers) about +7 on Zen 3 as
   a ceiling. By their ceilings on Zen 3 (round 31's code, the whole
   time of each taken off): `op` +10.3 (D2 would take part of it),
   `scalar`'s entry +10.1 (its hoisted loads +3.8), the call's entry
   about +7. Round 37 (the nineteenth round, above) sized `op`'s choice
   in the frame's loop and `scalar`'s strings out of line on round 36's
   judged null pairs (together over the null spread, neither alone) and
   judged form c: SchemaStore's verdict at 0.937 to 0.991 of master's
   validate time on Zen 3 and 0.989 to 1.005 on the A73, weighted
   +17.60, +12.18 and -0.50, not merged over l64's score and the
   held-out `ss/vsconfig` valid's verdict, a loss that follows the
   change. Round 39 (the twentieth round, above) found that loss by
   reading the held-out file once: form a's call of `string_op` from
   `scalar` for every subschema of assertions alone with a string op;
   its form d, on form c, decides a subschema that is `{"type":
   "string"}` and one string op in `small`, runs the loss's synthetic
   shape at 0.70 to 0.90 of master's time and SchemaStore's verdict at
   0.95 to 0.98 in the screening, and was not frozen, its step over form
   c not shown in Zen 3's d16. Round 41 (the twenty-second round,
   above) made it again on master, sized it on round 40's judged null
   pairs (+17.67, +13.24 and +12.74 over nulls of 3.10, 5.50 and 1.88)
   and screened it against master (SchemaStore's verdict 0.95 to 0.97 on
   Zen 3, 0.97 on the A73): not frozen, one A73 row timed alone past the
   bound in d16 (`err/unevaluated_items`' verdict, 1.104 and 1.109),
   which f64 runs at master's pad. Round 42 (the twenty-third round,
   above) froze it by the decision of 2026-11-24, judged it against
   master and merged it: SchemaStore's verdict at 0.943 to 0.975 of
   master's validate time on Zen 3 and 0.970 to 0.991 on the A73,
   weighted +32.01, +17.87 and +12.44 (+14.30 and +19.65 under the next
   compiler). What is left on the item: D2 for the root's frame, the
   keyword cases' part;
   the call's entry (round 33's sizing, under the null by either
   reading). Round 47 (the twenty-eighth round, above) sized D2 at the
   root by a trial build's counted instructions (the keyword cases'
   verdict 0.951 and 0.955 of master's, SchemaStore's invalid 0.972) and
   screened it (form r): the keyword verdict 2.5 to 5% faster on Zen 3,
   its f64 scores negative: not frozen. What is left: the call's entry,
   under the nulls (a verdict's context without its report vectors about
   +2 over round 46's). Round 58 (the thirty-ninth round, above) took
   the frame away for a schema object that runs one op at most for an
   instance of any type (frames of one op are 81% of the verdict's on
   SchemaStore's valid instances), in both evaluators: merged, the valid
   verdict 0.941 to 0.956 of master's own time on Zen 3 and 0.958 to
   0.962 on the A73. What is left of the verdict's frame: the two-op
   frames (`minItems` with `items`, 58,901 of master's 65,420, almost
   all in the whole schemas' cases), the objects the table leaves out
   (`unevaluated*`, a dynamic scope, a leading `integer` without
   `number`), and the call's entry above; each to be counted on the new
   master; round 62 (the forty-third round, above) took the small
   subschemas of assertions alone that run one op at most after their
   `type`, by a table as round 58's, with a number op's integers read
   from the node: judged at +49.95, +49.68 and +36.17 and not merged,
   held back by the schema.org schemas with every error on Zen 3 in d16
   and l64, which a rework has to answer;
3. **the reporting evaluator's frame** (26%, 27% and 23%; its own heads
   10 to 11%): `framed`, `kept` and the small subschemas with every
   error, rounds 21, 25 and 27's remainder (the seventh, ninth and
   eleventh rounds, above); the reporting loop itself is down to 2% of
   every error's time. By round 33's ceilings on Zen 3 (the whole time
   taken off), `framed` with every error is worth +26.1 (7.8% of
   SchemaStore's samples) and `kept` +16.1; round 32's one match on the
   instance's type for a leading `type` and its section is made in the
   verdict's frame alone (`run` decides it under `!E`), so that a
   reporting frame with a leading `type` still reads the instance's node
   and matches its type twice (the section's choice, then `type_op`).
   Round 34 (the sixteenth round, above) made it in the reporting frame
   and had `scalar_kept` check before it reports: SchemaStore's every
   error 0.96 to 0.99 of master's validate time on both cores, weighted
   +15.05, +5.48 and +17.02, not merged (T2 on a held-out schema's
   invalid instances, four cells that follow the change). Round 35 (the
   seventeenth round, above) reworked the failure paths (form c: the
   frame's section chosen as master did where there is no leading
   `type`, a failing `pattern` or pair of equal items reported from the
   check): weighted +21.12, +17.33 and +13.53, round 34's held-out loss
   gone, not merged over one tuning cell that follows the change
   (`kw/pattern_properties` invalid with every error, the failure's second
   entry into `scalar_report`). Round 36 (the eighteenth round, above)
   judged form d (the failure's last op reported without
   `scalar_report`'s loop) and merged it: weighted +15.71, +13.89 and
   +12.01, round 35's blocking cell at master's own time, open question
   28 moot. What is left on the item: `kept`'s saved registers (four for
   six by round 35's build, not screened) and the reporting `framed`'s
   parts below round 34's sizing (the record test +2.43, the dynamic
   scope +1.93, the `format` test +1.39), each inside the null spread of
   round 32's judged sessions. Round 47 (the twenty-eighth round,
   above) folded `kept`'s registers into the path vectors' form s (`kept`
   saves six registers and one slot and no frame, below master's) and sized
   the reporting frame's parts on round 46's pairs: each under the nulls
   (the scope +1.65, the record test +2.54, the `format` test +1.08 in
   d16, master's pair 7.17); form s's rework, form t, merged in round 49
   (the thirtieth round, above) with `kept` as form s left it. Round 58
   (the thirty-ninth round, above) gave the reporting evaluator the
   verdict's choice: a one-op object's op runs from `one` unless the
   frame has to report or record (a failure at the depth bound, a
   failing leading `type`, a record for `unevaluated*`, `format`
   annotations); every error 0.944 to 0.960 of master's own time on
   SchemaStore on Zen 3 and 0.956 to 0.961 on the A73, merged. What is
   left: the frames that still run (several ops, or a report to make),
   their record and `format` tests among them;
4. **the object keywords' remainder** (21%, 17% and 21%; 26 to 31% in
   round 19): the passes' own cost and the lookup's key heads (the
   member iteration inside them is item 1's). Round 45 (the
   twenty-sixth round, above) profiled master again on Zen 3: the gap
   +218.26, the object keywords 24% of it, items 1 to 3 44%, 26% and 31%
   (overlapping); the passes' own work spread thin, the lookup not
   branch bound. Its form f (an object's seen slots in one word, every
   member decided without the spec's flags, each pass chosen by a
   function that saves no register; `r45-seen-f`, `948cbce`) screened
   above the nulls on both cores and was held back at the freeze by one
   keyword total row master's pad runs as slowly. Round 46 (the
   twenty-seventh round, above) froze and judged it: weighted +6.04,
   +19.74 and +11.76, held back by one keyword case's valid verdict that
   follows it (open question 31), and merged on the maintainer's approval
   of the cell (2026-11-25). What is left on the item: the lookup (7.6%
   of the verdict's samples, SchemaStore 9.4%, by round 51's profile),
   its ceiling +93, +93 and +73 over round 50's nulls. Round 51 (the
   thirty-second round, above) built six forms: an entry per length
   decides most misses with one load and, with a chain, most hits with
   one head, for about 1% of SchemaStore's validations. Every form that
   reads the entry in the reporting passes grew a recursion-path frame
   on aarch64 or x86-64, and the forms that kept the frames sized under
   the nulls. Parked as a lead. It comes back with a design that reads
   the entry before the reporting passes' other values are live, or
   once a change to those passes' own loops frees a register. A form
   whose sizing clears is now also sized on a screening's scale before
   it is screened (Decisions, 2026-12-06). Round 60 freed it, and round
   61 (the forty-second round, above) takes the lookup with the passes'
   own work a member: a pass of its own for the objects that their
   members and `required` decide, each member checked against one word
   that its name's lookup reads, the general passes kept as they were
   (form k); judged at +106.41, +108.81 and +82.67, it passes. What it
   leaves: the keyword cases of `properties` with `patternProperties`,
   which take the plain pass and count 0.6 to 3.1% more instructions;
5. `type` (8%, 5% and 4%), allocation with every error (7%, 5% and
   6%), then arrays and counts, the applicators, `const` and `enum`,
   numbers (2 to 4% each). Round 47 (the twenty-eighth round, above): of
   `type`'s samples the instance's type read (smalti-json's `value_type`,
   item 1's) is four fifths of the verdict's, the validator's own part
   under the nulls; allocation with every error built as form s, judged at
   weighted +36.40, +35.30 and +27.29, not merged over one A73 tuning cell
   (open question 32), then reworked so that each error copies the path
   whole (form t) and merged in round 49 (the thirtieth round, above):
   weighted +51.87, +49.98 and +35.86, SchemaStore's every error 5.5 to
   11% faster on both cores; allocation with every error is taken;
   arrays and counts, the applicators, `const` and `enum` and numbers
   ceilings of +38, +37, +37 and +13 in d16, no form designed. Round 52
   (the thirty-third round, above) profiled and counted arrays and
   counts: the counts hold no lead (0.3% of the verdict's samples);
   `items` alone checked once an array, a `$ref` alone followed to its
   target once (form b), judged at weighted +22.84, +9.14 and +6.97
   (+11.84 and -2.11 under the next compiler), SchemaStore's valid
   verdict 0.7 to 3.4% faster on both cores, not merged by the rules over
   one tuning cell that runs master's instructions and n23f's negative
   score, then approved by the maintainer and merged (open question 35,
   answered); `uniqueItems` without its vector sized under the
   nulls. What is left on arrays: the iteration (smalti-json's, 1.65% of
   the verdict's samples, item 1's) and `items_all`'s per-item cost.
   Round 53 (the thirty-fourth round, above) took the applicators: an
   `if` whose condition a tag's `const` or `enum` decides, decided by a
   dispatch, and an `allOf` of such `if`s that passes over the entries
   the dispatch rules out (form k), judged at weighted +26.18, +30.90
   and +21.28 (+16.26 and +23.38 under the next compiler), not merged by
   the rules over one held-out cell that follows it
   (`ss/abc-supply-plan`'s invalid instances, objects that hold none of
   the conditions' tags). Round 54 (the thirty-fifth round, above)
   reworked it on the tuning set's versions of that schema: the verdict
   reads the tag and the type once an `allOf` and evaluates an exact
   entry as its `then` (form n), judged at weighted +28.55, +36.56 and
   +24.46 (+20.09 and +35.24 under the next compiler), SchemaStore's
   valid verdict 1.6 to 3.5% faster on Zen 3 and 2.8 to 3.7% on the
   A73, the held-out loss gone, and merged. Round 55 (the thirty-sixth
   round, above) took `const` and `enum`: a subschema of one `const` or
   `enum` with a `type` before it at most, 42% of the verdict's `scalar`
   calls on SchemaStore's tuning instances, decided by one function in
   both evaluators (form d), judged at weighted +18.96, +5.86 and +8.44
   (+15.44 and +9.28 under the next compiler), SchemaStore's valid
   verdict 0.8 to 3.0% faster on Zen 3 and 1.6 to 1.7% on the A73, not
   merged by the rules over one held-out cell that follows it
   (`ss/settings.job` valid's verdict, 3 to 5 ns slower in Zen 3's d16
   and l64), with no version of that schema and no row that loses
   likewise on the tuning set. Numbers were sized and not taken up (a
   form would have to take about 62% of their work to clear d16's
   largest null). Every part of item 5 has now been sized or judged;
6. **the literal pattern shapes** (round 56: 4.6% of SchemaStore's
   valid verdict time on Zen 3, 4.4% of its instructions; work
   `jsonschema` pays as well, so that the gap's estimate gives them
   nothing): round 56's form c removed a quarter of their instructions
   by comparing bytes against a byte set a class and gained that much,
   under the screening's nulls. What is left is their other three
   quarters, the byte loop itself and the code around it; a form that
   tests several bytes a step is the next design, none built;
7. **the validator's own bounds checks** (round 56: 2.6% of
   SchemaStore's valid verdict, a ceiling of +16.28, +14.46 and +11.35):
   round 57 (the thirty-eighth round, above) took the safe
   restructuring open question 36 recommends first: a subschema's
   sections read through one window whose bounds the compiler proves
   (form a), 37.4% of the verdict's checks and 32.4% of every error's
   removed by count, judged at weighted +4.72, +11.59 and +8.31 (+12.71
   and +14.45 under the next compiler) and merged. What is left (3.16%
   of the verdict's instructions, 2.63% of every error's) lies mostly in
   the narrow object passes' slot and name indexing and in `get`; a
   safe form for the object passes must keep their frames (given their
   keyword set in form a's first version, they grew by 96 bytes); the
   rest is new `unsafe`, open question 36;
- closed as leads: es-regex's matching (round 19; 0.3% of the gap or
  less in round 31) and the cost order on invalid instances (round 30;
  Decisions, 2026-11-20): SchemaStore's invalid verdict cells are now
  at their valid ones' `r` on every core (1.56 against 1.55 on Zen 3),
  and what is left of their cost is items 2 and 4's per-call and
  per-object cost.

Round 19's ranking, as rounds 20 to 30 worked it (`METRICS.md`, round
19, "The leads, ranked"; open questions 18 and 19 are answered,
2026-11-11):
1. **the object keywords' remainder** (lead 3; round 19's estimate 31%,
   26% and 29%, of which round 20 took the member's call for objects
   without `required` and the buffer's placeholders): judged in round
   23 (form I: the verdict's `object_required` decides its members
   itself, the verdict's lookup holds no call; own validate time for
   the verdict 0.953 to 0.971 of master's on every core), merged by the
   maintainer's decision (open question 24). What it leaves: smalti-json's member
   iteration inside the passes (9.5% of the verdict's samples on Zen 3;
   with item 3), the lookup's key heads beyond the long names (the
   head's computation and the scan, about 4%), and where the verdict's
   functions after the grown `object_required` lie (`ss/mycode`'s level
   on Zen 3);
2. **the reporting evaluator's frame** (23%, 23% and 22%; its own heads
   12 to 14%): judged in round 21 (form F: the marks only where needed,
   the reporting loop in the frame, `child` inlined in every caller;
   own validate time with every error 0.86 to 0.90 of master's on every
   core), merged by the maintainer's decision (open question 23). What it leaves:
   the path kept for a child whose errors are reported (`kept`, 3.8% of
   every error's samples on Zen 3 with form F: its pushes and
   truncates, the first push of a validation growing the vector),
   `framed` (8.0%), and `object_in_order`, which holds the inlined
   checks (21.5%); with it the reporting evaluator when muted. Round 25
   judged that remainder: muted schema objects handed to the verdict's
   evaluator (form e) gain 1.6 to 1.8% with every error on Zen 3 and
   the A73 and nothing on the A53, where the two evaluators' code
   together cost held-out cells, and were merged on 2026-11-18 under
   the weighted cores, which the A53's cells do not block; the verdict
   first at a child or an object takes a valid instance's every-error rows to
   the bound (0.75 to 0.79 of master's) and costs an invalid one the
   verdict's pass again (rows to 1.76). Round 27 screened a verdict first
   that records where the verdict failed (a third copy of the
   evaluator records the failing op and member or item a level, and the
   reporting pass skips what held): valid instances with every error at
   0.81 to 0.83 of master's on Zen 3, small invalid ones 25 to 50%
   slower, and every gate on the instance's size giving back most of the
   gain with the loss; withdrawn. What it leaves: `kept`, `framed` and
   `object_in_order` as they are; a gate read in O(1), worth at most a
   third to half of the record's gain on one group of rows by round
   27's estimate, declined with its accessor (open question 26,
   Decisions 2026-11-19);
3. **smalti-json's document access** (19%, 21% and 16%; overlapping 1
   and 4): an API in smalti-json (a member's type with its key, a key
   without its `&str` checks), under its rules, the API the
   maintainer's;
4. **the verdict's frame** (17%, 20% and 19%; its own heads 6 to 8%):
   one call per subschema, the chooser inlined in the frame's loop (a
   hypothesis; on aarch64 a match inlined there must keep 13 runs of
   cases, or it is a tree of compares again, `METRICS.md`, round 17);
   the small subschemas (8% of the verdict's time); the call's entry,
   the micro cell's (21% of the keyword cases' time); with it the
   verdict's piece under one way of the A53's cache (round 17: 4.3 KB of
   rarely run functions lie inside its 19.2 KB, each mentioned by a
   function a validation runs; a function that only passes on would lay
   them elsewhere) and the root's entry on Zen 3 (`METRICS.md`, round
   15: ten instructions at the root cost 4 to 15 ns with every error in
   one form; not explained). Round 26 judged it: the piece within one
   way of the A53's cache gained nothing there (refuted for this
   piece); the small subschemas chosen by `eval` and the type read late
   or without a branch were level or worse; the call's end without the
   report vectors' drops (A3) and a leading `type` checked in `framed`
   (D1) make form kf, weighted +11.48, +5.51 and +9.40 with no cell that
   blocks and -0.02 under the next compiler in n23f, merged by the
   maintainer's decision (open question 25). What it leaves: `framed`'s
   entry and exit (5 of its 8% of SchemaStore's verdict samples), the
   instance's type read (7%), and D1 at the root without the registers
   `is_valid` then saves before it decides a boolean root;
5. **the cost order on invalid instances** (lead 4; 9% on each core by
   how much an invalid instance's `log r` exceeds its schema's valid
   one's, 14 to 15% as a bound). Round 28 merged `required` counted
   first (the invalid verdict rows 0.79 to 0.84 of master's on every
   core) and withdrew the in-place applicators run late by a call (its
   call's cost on valid instances). Round 30 made that order in the
   program's layout, with no call (the invalid verdict rows 0.92 of
   master's, 0.88 to 0.90 held-out), and did not merge it: a held-out
   schema's valid instances lost 7 to 8% (closed: a fixed order's bet on
   which keyword fails, with no tuning case of the loss). What it leaves:
   per-call and
   per-frame costs on invalid rows that fail at once
   (`odgs-data-rules`: two lookups and an `enum`), which are item 4's
   remainder (`framed`'s entry and exit) and item 3's (the lookup)
   rather than the order;
6. `type` (5%, 3% and 3%), allocation with every error (4%, 3% and
   4%), then arrays and counts, the applicators, `const` and `enum`,
   numbers (1 to 3% each);
- no longer a lead: es-regex's matching (round 12's lead 2b, 21 to 23%
  of the gap with regex-lite; now 0.1% or less, with the literal shapes
  under 0.4%); its compile time stays stage 8's.

Beside the leads, as before round 31:
- `whole/geojson`'s verdict on the A73, 6.2% slower by
  json-schema-check's own time than in round 12 (round 19): located
  (round 20): two of five builds of change 2's source run it at 7.58 ms
  against 6.58 to 6.70 on the same instructions, with 8.1 million more
  mispredicted branches a process, 70% of them in `items_op`'s loop over
  the coordinates; no merge's code; a draw of the build, which round 19's
  binary drew;
- the root-level numeric cases on the A53 (`METRICS.md`, round 17):
  in about one build in two of round 17's source their verdict rows
  sit 9 to 15% above master's in d16; not refills and not branches by
  the process's counters; not explained;
- harness questions, the maintainer's (how cells are timed or judged):
  the A53's small total rows have two levels, 12 to 24% apart, that
  follow the build and what the process ran before, and they decide
  more flags than any change does (round 17: a pad of either side
  flags 19 to 54 floor cells against its base on the A53's full sets),
  and whether a total row can be timed free of that is open (round 24:
  chunked clearing of kept documents, refuted by its diagnostic; the
  levels that flag cells are between builds of one behaviour, at every
  chunk size, and instruction-side, Decisions 2026-11-17); a stack
  offset drawn once a binary (round 16) was judged in round 24 too:
  each sample at its own depth was refused by its controls, its loop's
  new context compressing real losses on small rows at every depth,
  and master's present build shows no stack sensitivity a shift of one
  frame reaches (Decisions 2026-11-17); a later design would keep each
  row's loop in the context it has;
  a change is judged against one binary of master, whose draw is part
  of every score (round 17: master's binary is the best of its four
  d16 builds on the A53), where a pad of master timed beside it, as
  rounds 16 and 17 did on the A53, would say how far master's own
  behaviour moves; and the checks before a freeze time Zen 3 and the
  A53, where round 17's first frozen form lost on the A73 alone (a
  sweep of the routine tuning cases on the A73 takes a minute a build);
- assertions for the four invariants the rework relies on without
  asserting them (`METRICS.md`, round 14; no release build changes);
- since 2026-11-19 no round times the A53 (Decisions): the two items
  above that are the A53's (the root-level numeric cases, its two levels
  of small total rows) are left to the goal tables, and a round's checks
  before a freeze time Zen 3 and the A73.

### Stage 7 -- correctness extras

- **Unicode property escapes** (`\p{...}`): done by stage 8 (round 16).
  es-regex carries Unicode 17.0.0's property tables, and the 20, 14 and
  14 cases skipped for them pass.
- **`format` assertion, as an option**, off by default: the
  format-assertion vocabulary and the suite's `optional/format/`. Whether
  and for which formats is open.
- **Differential testing against `jsonschema`**: **done on 2026-12-22**
  (`CONFORMANCE.md`; `METRICS.md`, "Stage 7's differential"): 242,570 schemas,
  8,772 differences, none a wrong verdict here; one defect found by the runs
  before it, fixed. Again after a change to the evaluator, the compiler or a
  pin, with a new seed. As planned: on the suite and on
  generated instances (a generator of our own, no new dependency), with
  every disagreement explained in a conformance record, as smalti-json's
  `docs/CONFORMANCE.md` is. It uses stage 3's approved crate and can start
  as soon as that crate builds.
- **Coverage-guided fuzzing**: **done, and to be run again before each
  release** (`fuzz/README.md`; `METRICS.md`, "Stage 7's coverage-guided
  fuzzing"): six targets, two faults found and fixed, every planted one found.
  As planned: as smalti-json does it (`libfuzzer-sys`
  only, no cargo-fuzz), in a crate of its own; its tree needs the
  maintainer's approval here too. Targets: schema compilation, validation,
  and the ECMA-262 translation.
- The suite's `annotations/` (its `output-tests/` run, in
  `tests/output.rs`, but for `readOnly` annotations).
- **Bowtie**, possibly, later: the maintainer's decision, since it is
  outward-facing once the validator is listed in its public report.
- **Candidates after publication,** in this order, none decided:
  1. numbers whose exponent reaches 10^36 compared exactly, because it is the
     one known way to a wrong verdict (`FINDINGS.md` 1);
  2. `uniqueItems` under nested arrays: an item's key made once for all levels;
  3. errors that share the prefix of their paths (timed code: a round), or an
     option to stop after N errors (an API change: the maintainer's): `n` errors
     at depth `d` take memory in `n * d`, 917 MB for 36 kB of instance;
  4. the runtime passes over a branch that can give no annotation, as the
     generator does (timed code: a round; `METRICS.md`, "Where generated code
     and the runtime differ");
  5. two resources of one URI a compile error, which Core 2020-12, 9.1.2, says
     validators SHOULD raise; `Schema::compile` takes the first. It needs first a
     count of the schemas that hold two, among the 705 cases (counts only for the
     held-out set) and SchemaStore's schemas, and in how many the two are the same
     schema twice, since an error could refuse schemas that work today.

### Stage 8 -- an in-house ECMA-262 regex engine (a separate project)

- It replaces regex-lite behind `ecma::Pattern`; one module changes
  here.
- ECMA-262's syntax and semantics directly: lookaround, backreferences
  and Unicode property escapes, with no translation.
- A separate project, es-regex, with its own plan and rules (started by
  the maintainer on 2026-11-07; its `PLAN.md`). Its integration here is
  its stage E4 and this stage.

**Status (2026-11-11): done; merged by the maintainer's decision over
seventeen tuning cells, seven on Zen 3 and ten on the A53**
(`METRICS.md`, round 16; Decisions).
es-regex (`a41f8e0`, unchanged by the integration) is behind
`ecma::Pattern` as a path dependency, regex-lite and the translation
are gone, the suite's `\p{...}` cases pass, and the round's score is
+161 to +181 in every scored layout of every core.

**Next**, each a change with an A/B of its own:
- es-regex's 0.1.0 release: done. Round 50 judged moving `es-regex.pin`
  from `a8017de` to the release (es-regex's master `32fcbee`; no tag
  names it) as any change is (Decisions, 2026-12-06): no verdict and no
  timed instruction of its own changed, its weighted score -6.74, -2.82
  and -5.42 inside the same sessions' nulls; not merged by the merge
  test, then approved by the maintainer and merged (open question 34,
  answered; Decisions, 2026-12-06; `METRICS.md`, round 50): the pin
  names `32fcbee` since `64817df`;
- es-regex's compile time, above all DFA construction for long
  patterns, reduced where that costs no match speed (the maintainer,
  2026-11-11; es-regex's own work, judged here by the compile rows and
  the score);
- each distinct pattern of a schema compiled once: done in round 29
  (`METRICS.md`; `utcm-monitor.json` writes `pattern` 1,354 times
  and holds 457 distinct patterns; its compile 133.2 to 80.5 ms). A
  cache across compiles (per registry or per process) is a different
  change, not made: its memory outlives a schema, and a process-wide
  one needs a lock and owned keys;
- the simple shapes of `src/ecma.rs` moved into es-regex once its
  literal rung matches them (es-regex's lead; then es-regex alone is
  judged here again);
- the benchmark sets: the 28 SchemaStore schemas the pool excludes for a
  lookahead pattern compile now, and the pool's rule against a pattern
  this validator refuses would let them in; whether the sets regrow is the
  maintainer's (the sets are fixed by the decisions of 2026-11-04 and
  2026-11-06);
- a harness question (`METRICS.md`, round 16): a row's time depends on
  where the work's stack lies, a single draw for every layout of one
  source, which the rule of 2026-11-11 cannot set aside as it does one
  layout's draw; whether the harness can time a row at several stack
  offsets, or the judgement read a diagnostic of this round's kind.

### Stage 9 -- publication

All of it is the maintainer's decision.

**Published on GitHub on 2026-12-23, as version 0.1.0** (Decisions,
2026-12-23), from one clean snapshot; crates.io comes later. es-regex came
first, at `836ee66`, the tag `v0.1.0`, which `es-regex.pin` now names in
place of `32fcbee`. Moving the pin was not timed: between the two commits
`Cargo.toml` is the same and `src/` differs in `src/node_differential.rs` and
`src/schemastore.rs` alone, both compiled for es-regex's own tests only.

**What the first public run of a sibling showed.** es-regex's first CI run
failed on the runner's own Node.js, which its tests took for the pinned one
(its `PLAN.md`, "Publication"). So this project's five CI jobs were run here
first, on the published files in a clone with es-regex from a repository
tagged as the public one: the tests on Rust 1.100.1, the runner's stable
(108 pass), and on the opt-in build (108), the generated modules (26), the
build on 1.88, and the lints. None of its tests runs a program it does not
build. On GitHub four of the five passed, and the tests on stable failed once,
by a race in `tests/cli.rs` alone: a run that refuses its schema can end before
the test has written the run's input, and the test took the broken pipe for a
fault. Here 12 of 400 runs of that file failed so, and none of 400 since the
test allows it. The library and the command are unchanged.

Prepared on 2026-12-22:
- **The metaschemas are in the repository** (`metaschemas/`, 17 files, the
  bytes of `data/metaschemas/`), because the crate compiles them in and a
  clone or a package without them does not build. The exception to
  "downloaded data is never committed" is for these files alone.
  `tests/metaschemas.rs` checks each against the sha256 that
  `tools/fetch_metaschemas.sh` pins; one letter changed in one file fails
  it. `metaschemas/LICENSE` was compared with the upstream file on
  2026-12-23: the copyright line, the conditions and the disclaimer are
  the same, word for word.
- **The compile's tree is crate-private** (Decisions, 2026-11-19):
  `Keywords`, `Node`, `Pattern`, `DynRef`, `Resource` and `Loc`. That left
  `Resource::base` unread; it stays, with a lint allowed, because taking it
  out changes compiled code and is a change of its own.
- **Documents for users:** `README.md` rewritten, `docs/GENERATED-CODE.md`,
  `docs/README.md` (the index), `SECURITY.md`, `CHANGELOG.md`,
  `THIRD-PARTY-NOTICES.md`. The record files stay at the top level, as
  es-regex's do, because the source's comments and the record name them by
  their bare names. The README's speed section holds round 84's figures (since
  2026-12-23).
- **The manifest's package fields,** and `.github/workflows/ci.yml`.
- **`rust-version = "1.88"`:** the newest std item the source uses is
  `slice::as_chunks` (`src/program.rs`, `src/codegen/rt.rs`), by clippy's
  `incompatible_msrv`; then `Option::is_none_or` and `iter::repeat_n`, 1.82.
  With these three features enabled on rustc 1.81 the crate builds, so no
  newer language feature is used. Five generated modules build on 1.81 in
  the 2018 and 2021 editions with warnings denied; `LazyLock` makes 1.80
  their floor. The build on 1.88.0 itself passes (2026-12-23).
- **A clone was built as a stranger would build it:** a fresh clone, an
  empty Cargo home, no neighbouring checkout, nothing git ignores, every
  network address refused; es-regex from a local git repository tagged
  `v0.1.0` and smalti-json from a local copy of its 0.1.1 source, both by
  Cargo's source replacement. The build, the tests, clippy, rustdoc, the
  command's installation and `codegen-tests/` pass. It found one fault: a
  unit test of the generator read the test suite without asking whether it
  is there, and failed without it; it now prints a note and passes. Not
  shown: smalti-json from crates.io and es-regex from GitHub, which CI's
  first run fetches.

**The dependency commit** (the branch's last, for the day of publication):
smalti-json becomes `"0.1.1"` from crates.io, es-regex its repository at the
tag `v0.1.0` with the version beside it. The harness (`bench/`,
`bench/user/`) keeps building on the checkouts beside the repository, by
`[patch]`, with its lockfiles unchanged, and so does `fuzz/`.
`tools/pin_es_regex.sh` writes es-regex's public commit into `es-regex.pin`
and the lockfiles. `.cargo/config.toml`, which forbade the network to every
build, is gone.

The stage's list, as planned:
- **The name** (open questions), checked on crates.io at the time.
- **The licence** (open questions), with the **BSD-3-Clause notice** for
  the bundled metaschemas: they are compiled into the binary, so every
  distributed binary and crate carries them. The suite (MIT) is test data
  and is never bundled.
- **crates.io:** after smalti-json is published there; the path
  dependency becomes a version.
- **CI**, as smalti-json's.
- **`SECURITY.md`**, and private vulnerability reporting.
- **A docs index**, as smalti-json's `docs/README.md`: documents for
  users, and the record.
- **The README:** short; how it was built (by AI agents, for the
  maintainer) at the top; every performance statement relative to the
  benchmark set, machines, compilers and versions in the same paragraph;
  no "fastest" and no unqualified "faster than `jsonschema`".
- **The public API reviewed:** among others, the compile's tree
  (`schema::Keywords`, `Node`, `Pattern`, `DynRef`, `Resource`, `Loc`),
  which no public function takes or returns, made crate-private
  (Decisions, 2026-11-19).
- **Before anything goes out:** the record checked against "How the
  record is written", and every file and commit message checked for
  personal identifiers and private project names.

### Stage 10 -- code generation (a separate product; its plan in `CODEGEN.md`)

- A known schema turned into Rust when the program that uses it is
  built (`ARCHITECTURE.md`, C11; Decisions, "Code generation is a
  separate product").
- Built from the instruction set of stage 4b, once the interpreter's own
  gap is closed as far as interpretation goes, so that each
  instruction's code is what the generator emits; the suite run through
  both.
- A program writing a `.rs` file needs no dependency; a proc-macro
  would need `syn`/`quote`, a tree that runs at build time and needs
  the maintainer's approval.
- Not started; the maintainer starts it. **Held** (Decision 2026-11-07):
  not before json-schema-check's ordinary runtime mode is faster than
  `jsonschema`'s ordinary runtime validator on validation alone (the
  validate rows, not only total), if that proves possible; until then
  the compile-time validators' column (`jsm`) is not timed either.
  Read on round 66's goal table (2026-12-17; Decisions, 2026-12-17, the
  reading of the condition): not met. With every error the runtime mode
  is faster than `jsonschema`'s on validation alone on Zen 3 and the
  A73 in every layout; for the verdict it is at parity on Zen 3 and
  behind on the A73.
- **Started 2026-12-17: the hold is lifted** (Decisions, 2026-12-17,
  the maintainer's), and the `jsm` column with it. The first step is
  stage 10's own plan; its form and anything reserved stay the
  maintainer's.
- **The plan: `CODEGEN.md`** (step 10.0, 2026-12-17; Decisions,
  2026-12-17, "Stage 10's plan is a file of its own"), revised after one
  independent review against the code. A generator reads a schema as
  json-schema-check reads it (`Schema::compile`) and writes a Rust
  module that decides its verdict, from the compiled program: one
  emitter per instruction kind and per subschema kind, the operands as
  constants, the runtime's own helpers called, not copied; the
  runtime's verdict for every instance, with no `unsafe` and no network
  (Decisions, 2026-12-17, "The generated validator reads schemas as the
  runtime does and gives its verdicts"). Recommended scope, verdict
  first: errors and annotations from the runtime's own interpreter,
  compiled once per process from the documents the module carries.
  Steps 10.1 to 10.9 (the Sequence table): the probe, which confirms or
  refutes the gain before the generator is built; the runtime's part;
  the verdict; `validate`; the differential; the harness's side; the
  first goal table; tuning; publication. Estimated, verdict first, at
  1,350 to 2,250 code lines in `src/`, and at 0.65 to 0.85 of the
  interpreter's own validate time for the verdict on SchemaStore's and
  the whole schemas (0.3 to 0.6 on the keyword cases; with every error
  0.5 to 0.75 on valid instances, 1.1 to 1.3 on invalid ones); by these
  estimates ahead of `jsonschema`'s runtime validator on the verdict in
  most groups, behind its compile-time validators on validation, ahead
  of them in total on all but the smallest documents. Open questions 38
  to 42 (the scope, the form and place, the API, how it is measured,
  and the N2's build if a native one fails) are the maintainer's, and so
  is the go after the probe (given 2026-12-18; Decisions); 10.1 needs none of the answers.
- **The probe, step 10.1: done, the gain confirmed** (`METRICS.md`,
  round 67, 2026-12-17 and 18; its throwaway emitter and harness side
  on branch `s10-probe`, never merged). The interpreter's own work (the
  call's entry, frames, small subschemas, dispatch, the passes'
  bookkeeping, the name lookups) is 50.3% of SchemaStore's valid
  instances' verdict on Zen 3 (49.6% on the A73), so the stop rule (a
  tenth) does not hold. Every schema of both sets compiles; one
  (`oas31/petstore`, a dynamic scope read at run time) is refused by the
  throwaway emitter, and `jsonschema`'s macro refuses none. The
  generated verdict on the probe's 19 cases, the readings fixed before
  timing: G_other 0.478, 0.470, 0.466 and 0.476 and G_kw 0.340, 0.341,
  0.366 and 0.354 of the interpreter's own validate time (Zen 3 d16 and
  f64, the A73 d16 and f64), against bars of 0.8 and 0.6: confirmed.
  Beside it: with every error, verdict first, 0.20 to 0.55 on valid
  instances and 0.99 to 1.55 on invalid ones; `jsm` faster on
  validation alone by 1.28 to 2.04 times by group; the user's build
  keeps most of the gain (0.468 and 0.600 of the counted interpreter's
  time). The code: 5.0 lines a compiled op, 597,840 lines for the 534
  schemas, the largest module 49,634 lines; a harness binary with all
  of them builds in 8 to 9 minutes on Zen 3 at 8 to 10 GB, beyond the
  N2's 3.6 GB, so that one binary with every case is built for the N2
  on Zen 3, in the form that is the N2's own build
  (Decisions, 2026-12-17, open question 42). The go after the probe is
  the maintainer's; 10.2 has not started.
- **The design review** (2026-12-18; Decisions, 2026-12-18;
  `CODEGEN.md`, "Where it stands"). After the literature review
  (`CODEGEN-RESEARCH.md`, 2026-12-18), one independent review read the
  design against the twelve sources that review names as bearing on it,
  the code, and the probe's emitter and counts; every point was checked
  against the code, the sources and the counts before it was taken: one
  figure corrected (the schemas past 3,000 generated lines are 37 of
  534, 6.9%, not 5%), one brought up to date (the interpreter's stack at
  the bound, round 34's range, the deepest 2,792 KiB since round 59),
  and one mechanism corrected (Cargo's default release profile, `lto =
  false`, does thin LTO across a crate's own units, so that functions
  without an attribute can still be inlined between them).
  Folded in by the goals: an inlining plan under a size budget B, with
  an explicit attribute on every generated function (B = 0 was the
  probe's own choice); an object's pass in one of three forms chosen per
  object (arms of a `match` up to 8 names, a table walked by the
  support module for the objects its members and `required` alone
  decide, a hashed lookup otherwise), each member's code written once;
  a schema's functions cut into nested modules past about 3,000 lines;
  every table and number a `static` or `const`, what is built at run
  time a `LazyLock`; the depth bound checked at the 730 subschemas on a
  cycle rather than the 16,710 a cycle reaches, an instance whose
  evaluation comes near it given the runtime's verdict; bounds on code
  size and build time and their gate moved into 10.3, with size-growth
  and near-bound tests and the instance mutation check; the
  differential (10.5) beside 10.3; and step 10.1b, a design probe that
  counts and builds these choices before 10.2. Answered by the maintainer as recommended:
  open questions 43 (programs that read their dynamic scope, 1 of the
  sets' 535 schemas, left to the runtime) and 44 (10.1b's timed part).
- **Lessons** (2026-12-18): every stage 10 step reads `LESSONS.md` (the
  runtime's performance lessons, rounds 1 to 66) and
  `CODEGEN-LESSONS.md` (stage 10's own, seeded from steps 10.0 and 10.1)
  first, and adds to the latter last (`CODEGEN.md`, its opening).

## Sequence

| # | Work | Machine | Needs the maintainer | After | Effort |
|---|---|---|---|---|---|
| 1 | Exact numbers: round 177's option where a schema decides on exact values (or a cheaper way), the six verdicts fixed, then the `f64` workaround removed | PC | -- (round 177 is smalti-json's, under its rules) | smalti-json round 177 | high |
| 2 | Library API round in smalti-json (pointer, number comparison, is-integral, equality, handle, raw check); then the validator moves onto it | PC; the N2 where smalti-json's timed code changes | each helper's name and form (API) | 1 | high; smalti-json's own levels for its timed and proven code |
| 3 | Benchmark harness against `jsonschema`; the tuning and held-out sets | both | `jsonschema`'s version and crate list; the data downloads | -- | high; xhigh for the protocol |
| 4a | Architecture study: prior art, two or three prototypes on a small benchmark, `ARCHITECTURE.md` | both | the design chosen; any second product | 3 | xhigh |
| 4b | The instruction array (C1), step by step: each step built, passing the suite, the edge tests and the golden output, then measured and judged | both | new `unsafe`, floor breaks | 4a | high; xhigh for every keep/reject call on timings |
| 4c | Draft 7 and 2019-09 front end into the chosen design's internal form, their suites; then the benchmark sets regrown by the same seeded procedure | PC; both for the sets' measurements | a design over the 10% source limit, or whose speed would depend on the draft | 4b | high; xhigh for the sets |
| 5 | First goal table | both | -- (configuration and counted build decided 2026-11-04) | 4b, 4c, 2 | xhigh |
| 6 | Performance work | both | new `unsafe`, floor breaks, smalti-json API changes | 5 | xhigh |
| 7 | Correctness extras: `format` assertion (`\p{...}` came with stage 8), differential testing (**done**, 2026-12-22), fuzzing (**done**, 2026-12-23), annotation and output tests; Bowtie later | PC | `format` assertion; fuzzing's crate list; Unicode data; Bowtie | 3 (differential testing) | high |
| 8 | In-house ECMA-262 regex engine (es-regex), and its integration behind `ecma::Pattern` | both | the project itself; the dependency; floor breaks | 6's round | its own plan; xhigh for the integration's keep/reject calls |
| 9 | Publication | -- | all of it; the name and the licence first | 5, smalti-json's publication | xhigh |
| 10 | Code generation, a separate product (`CODEGEN.md`, "Steps"; rows 10.0 to 10.9, with 10.1b) | both | the product itself: its scope, form and place, API and measurement (open questions 38 to 42), the go after the probe; any proc-macro tree | 4b; the hold of 2026-11-07 lifted (Decisions, 2026-12-17, the maintainer's; its condition not met in round 66, the verdict) | as its rows |
| 10.0 | Stage 10's plan, `CODEGEN.md` | PC, untimed | open questions 38 to 42 | -- | xhigh |
| 10.1 | The probe: the interpreter's own work counted (a stop rule); the programs counted; `jsm`'s coverage found and `jsm` built for the probe's cases; a throwaway verdict emitter's code for the probe's cases timed beside `jsc` and `js` (from the counted binary) and `jsm`, d16 and f64 on both cores, with a column built as a user builds it; readings fixed before timing. **Done (round 67): confirmed** | both | the go after it, whatever it reads | 10.0 merged | xhigh |
| 10.1b | The design probe, on the probe's throwaway branch: counted (names per object, callers and the largest function by inlining budget, `.text` per op kind, cycles and their `h`, the depth flag's cost), built (the five largest modules whole and in parts, the user's release and debug profiles; the stack at the bound by budget), `jscg` against `jsm` counted with perf; timed: the two attribute policies by the three object forms on the probe's cases, the rule fixed before timing (done: the rule takes `pt`, the maintainer `b2`, Decisions, 2026-12-18) | both | open question 44, for its timed part | the go after 10.1 | xhigh |
| 10.2 | The runtime's part: the generator's module, the support module and its fingerprint, the `Send` and `Sync` assertion, `--emit-rust` and `--base-uri`; every harness binary's `.text`, `.rodata`, `.data` and `.data.rel.ro` sections master's (Zen 3's d16 build a canary while developing; every binary at the branch's head before the merge); **done** (`METRICS.md`, round 69): all 16 builds master's byte for byte, every function of `src/codegen/` `#[inline]` | PC; the N2 for the gate's builds | open questions 38 to 40 | 10.1b | high |
| 10.3 | The generator for the verdict, with its analyses (the depth at the functions on a cycle and the runtime near the bound, records, sharing, the inlining plan, the object forms, the parts); the suite through generated code; the near-bound and size-growth tests, the stack gate, the instance mutation check; the size and build gate on both sets; **done** (`METRICS.md`, round 70; closed by round 71's long run) | PC | -- | 10.2 | high |
| 10.4 | Verdict first: `validate` and `validate_with` on the runtime's interpreter; the golden hashes and the standard output through generated code; **done** (`METRICS.md`, round 74): a valid instance decided by the generated verdict; both golden hashes and the standard output through generated code | PC | -- | 10.3, closed by 10.5's long run | high |
| 10.5 | The differential of generated code against the interpreter, committed, with controls and a budget; beside 10.3, its long run closing 10.3; **done** (`METRICS.md`, round 71) | PC | -- | 10.2, beside 10.3 | high |
| 10.5b | The generator split into deciding (the lowered program to a small typed tree) and printing (the tree to Rust), its output byte for byte the same over both sets under the six designs; names and numbers printed read again and compared with the tree; an evaluator of the tree as the differential's third side (Decisions, 2026-12-18); the byte-identical gate; **done** (`METRICS.md`, round 72): no output changed, no decision reads printed text | PC | a rule of that decision broken | 10.5; the proof trial, for the tree's shape | xhigh |
| 10.5c | The printed Rust forms Verus refuses, or knows nothing of, replaced by ones it takes (the list in `CODEGEN-PROOF.md`); the six designs' verdicts as 10.5 checks them; machine code compared before and after, a difference that could cost speed sized by counters and settled in 10.7 or 10.8; **done** (`METRICS.md`, round 73): eight forms replaced and two leftovers taken out, the trees as they were but for one of those; the trial's module proved as printed | PC | a form that costs speed | 10.5b | high |
| 10.5d | Member arms that become equal once functions are shared merged again (round 73, "A lead"); counted over both sets as round 73 counted a form, kept if no worse; the trees' test, the differential, the 16-build gate; **done** (`METRICS.md`, round 75): 15% of the arms, not 73%; 4% fewer lines, the largest function 20.2 KB where it was 39.7; 0.4% fewer instructions in the mean, single schemas from -19% to +16% by the inlining plan | PC | a form that costs speed | 10.4 | high |
| 10.6 | The harness's side (`jscg-a`), `check` on both sets on both machines; every schema's build cost and code size recorded; **done** (`METRICS.md`, round 76) | both, untimed but the build times | -- | 10.4, 10.5d | high |
| 10.7 | The product's first goal table (`jscg`, `jsm`, and `jsc` and `js` from the counted binary); **done** (`METRICS.md`, round 77): 1.27 to 1.34 times `jsm` on validation for the verdict, 0.90 to 0.95 with every error, 0.42 to 0.50 in total; 0.39 to 0.47 of `js` and 0.41 to 0.47 of the interpreter on validation | both | -- | 10.6; open question 41 | xhigh |
| 10.8 | Tuning, one lead at a time, where the table and a profile point, round 77's leads in their order, and no more than those (`CODEGEN.md`, "Steps", 10.8); round 1 **dropped** (`METRICS.md`, round 78), round 2 **merged**, its floor break approved by the maintainer (`METRICS.md`, round 79), round 3 **merged**, reworked once (`METRICS.md`, round 80), round 4, the maintainer's exception, **dropped** by the held-out guard in both its forms (`METRICS.md`, round 82); round 5, the changes of rounds 1 and 4 under the changed held-out guard and the last, **merged** in its last form (`METRICS.md`, round 83), three floor breaks of the form before it approved by the maintainer after the judging (Decisions, 2026-12-22) | both | new `unsafe`, floor breaks, API changes | 10.7 | xhigh |
| 10.9 | Publication with stage 9: users' documentation (the stack at the depth bound, a package of its own for optimised debug builds, the oldest rustc generated code needs), the table before publication, the terms of generated code; the table is **done** (`METRICS.md`, round 84): over `jsm` on validation for the verdict 0.98 to 1.05 in the counted build and 1.21 to 1.33 as a user builds both, 0.72 to 0.86 with every error, 0.39 to 0.50 in total | both | all of it | 10.7; 9 | xhigh |

**Effort** is the reasoning level an item needs; the rule is
smalti-json's (`AGENTS.md`, "Effort levels"). **High** is the floor for
all plan work.
- **xhigh:** performance-judgement work: the benchmark protocol, the
  architecture study, the goal table, and every keep/reject call on
  timings.
- **xhigh:** writing that makes public claims.
- **xhigh, max if it stalls:** proofs, should any be needed.
- Any keep/reject call that leans on the placement rule, or on a
  loss under the next compiler only, is taken at xhigh, whatever its
  item's level.

## Decisions in force

- **Decision (2026-11-04): json-schema-check is a full project with
  smalti-json's scope and goals, and it will be published.** It is no
  longer only an application for finding gaps in smalti-json's API,
  because it already passes every in-scope case of the suite, so what is
  left is speed, proof of its claims and publication work, which
  smalti-json's goals and rules already cover.
- **Decision (2026-11-04): the performance goal is to be faster than the
  Rust `jsonschema` crate (Stranger6667/jsonschema) wherever possible,**
  measured as `AGENTS.md` defines it, because it is the established Rust
  validator, the one a new validator is compared with, as yyjson is for
  smalti-json.
- **Decision (2026-11-04): drafts 7 and 2019-09 too, through a
  compile-time front end, within a size limit.** The validator supports
  draft 7 and draft 2019-09 as well as 2020-12, each translated at
  compile time into the same internal form, so that validation speed does
  not depend on the draft (stage 4c). It is approved on two conditions:
  the draft 7 and 2019-09 front end adds at most about 10% to the
  validator's source, counted as the lines of `src/` without comments,
  blank lines and tests, against the same design supporting 2020-12 only;
  and validation speed does not depend on the draft. A design that cannot
  meet both goes back to the maintainer instead of ahead. Drafts 4 and 6
  are not included (they are not supported; Decisions, below). Because 906 of SchemaStore's
  schemas declare draft 7 and only 82 declare 2020-12, so a 2020-12-only
  validator misses most real schemas and the benchmark's real-world pool
  stays at 9 schemas; and because the support is worth having only if it
  does not balloon the design. The architecture study costs how each
  candidate design accommodates the front end. Until the front end
  exists, the validator and every comparison are on 2020-12 only. Once
  draft 7 is supported, the SchemaStore tuning and held-out sets are
  regrown by the same seeded procedure: the held-out set's selection rule
  stays the same, and the new seed or the extension is recorded. This
  replaces the decision of the same day that kept the project to 2020-12
  only.
- **Decision (2026-11-04): smalti-json's safety requirements apply.**
  `#![forbid(unsafe_code)]` in the default build, no `unsafe` without a
  machine-checked proof, and every dependency stated and approved before
  it is pulled, because a validator checks untrusted input, and a
  zero-`unsafe` property means something only when it holds
  transitively.
- **Decision (2026-11-04): two dependencies.** smalti-json, a path
  dependency on the checkout beside this one, and regex-lite 0.1.9 (no
  dependencies, `#![forbid(unsafe_code)]`, no build script), because both
  keep the transitive property. regex-lite sits behind `ecma::Pattern`, so
  that an in-house ECMA-262 engine, a separate project, can replace it in
  one module.
- **Decision (2026-11-04): the library/app split.** General JSON helpers
  go into smalti-json: JSON Pointer, exact number comparison,
  is-integral, deep equality, a value handle, and a public raw-literal
  check. Schema-specific logic (`multipleOf`, JSON Schema's type rules,
  every keyword) stays here, because the helpers are JSON operations, not
  schema ones (`FINDINGS.md`, 2-7), which other applications need too,
  and in smalti-json they are tested, measured and proven under its
  rules. A change needed in smalti-json is made there under its rules,
  never patched around silently.
- **Decision (2026-11-04): exact numbers come from smalti-json's opt-in
  option that keeps every number's literal text (smalti-json round
  177).** The validator decides `multipleOf`, `minimum`/`maximum`,
  `const` and every other number comparison on that literal, because the
  `f64` has lost the digits these keywords decide on, which makes six
  verdicts wrong with no workaround (`FINDINGS.md`, 1).
- **Decision (2026-11-04): the score works as in smalti-json.** It is the
  sum over cells of `log(r)`, `r` the time ratio against `jsonschema`,
  every cell weighted equally, with no cut-off. Changes within noise count
  as zero. No cell may get more than 5% worse beyond noise without the
  maintainer's approval. A cell is a benchmark case x core (Zen 3, A73,
  A53) x phase, scored on the validate and total phases. The parse phase
  is measured and reported but not scored, because it is smalti-json's
  own business and is scored there. Since 2026-11-18 the cores are
  weighted and the 5% is each core's bound (Decision 2026-11-18, the
  cores weighted); within a core every cell still weighs the same.
- **Decision (2026-11-04, by the goals): a benchmark case is one schema
  with one instance set in one mode, and both modes count** (the verdict
  only, and every error), because the goal is to be faster wherever
  possible and a validator is used in both ways. Compilation is timed and
  reported beside the cells, unscored, because the scored phases are
  validate and total, and a compiled schema is reused across instances.
- **Decision (2026-11-04; the maintainer delegated the choice): the
  tuning and held-out sets.**
  - The tuning set is `jsonschema`'s own benchmark cases, if their
    licence allows, plus a subset of SchemaStore's schemas that ship test
    instances, because `jsonschema`'s cases are what it is tuned on, and
    SchemaStore offers real schemas with instances to check them.
  - The held-out set is a separate SchemaStore subset, disjoint from the
    first, chosen once by a recorded seed and listed by file in the
    repository, because a seeded choice leaves no room to pick files with
    the results in mind. It is measured, never tuned on, never profiled
    for leads, and never used to pick between variants, and smalti-json's
    guard applies to it (about 3%, its placement exception included;
    since 2026-11-18 each core's bound, Decision 2026-11-18, the cores
    weighted).
  - Licences are checked at fetch time; SchemaStore's repository licence
    is Apache-2.0 (confirmed 2026-11-04, with its NOTICE; no file of the
    pool carries terms of its own).
- **Decision (2026-11-04): `jsonschema`'s crate tree may be fetched and
  built for the harness (`bench/`), outside the validator's graph, and
  only in an isolated build environment,** because the harness needs it
  to measure against and to test differentially, and its build scripts
  and proc-macros run code at build time. It is built with its default
  features off, because those bring network code (reqwest, rustls) and a
  native C library (aws-lc-rs), none of which validating an in-memory
  schema needs. The pinned version and features and the 66 crates a
  Linux build compiles, with each build script, proc-macro and `unsafe`
  count, are recorded in `bench/README.md`.
- **Decision (2026-11-04): `jsonschema`'s tree may also be built natively
  on the Odroid N2,** from the same vendored crates and offline, with
  nothing installed for it, because the condition of an isolated build
  environment was set for the development machine, which holds what that
  isolation protects, while the N2 is a dedicated benchmark board without
  internet access.
- **Decision (2026-11-04): the yardstick is `jsonschema` as its defaults
  configure it** (less its network code; the `js` side), not its fastest
  runtime configuration (`jsfast`, the `regex` engine), because the two
  measure the same on this set (`METRICS.md`, round 1): `fancy-regex`,
  the default engine, hands every pattern that needs no backtracking to
  the `regex` engine, and the patterns that need backtracking are ones
  this validator refuses, so no qualifying case can tell them apart; and
  the defaults are what a user of `jsonschema` gets. By the goals,
  `jsfast` stays in the harness, whose `check` still compares its
  verdicts, and is left out of routine sessions, because it times the
  same matcher.
- **Decision (2026-11-04): `jsonschema`'s compile-time validators (its
  `macros` feature) are measured as a column beside the yardstick**
  (the `jsm` side), and become a yardstick only if the maintainer decides
  so later, because they compile a schema known at build time into Rust
  code, a different product from a runtime validator (stage 4 lists
  build-time code generation as a possible second product), and their
  figures show how far that approach goes. Their crates were approved on
  the condition that none downloads anything at build time, links native
  code or needs the network; the audit found none does (`bench/README.md`,
  "The compile-time validators": 8 more crates, no build script, one
  proc-macro). They are built into a binary of their own, so that the
  yardstick's binaries build `jsonschema` exactly as approved before. A
  case the column cannot build or disagrees on loses its `jsm` rows only.
- **Decision (2026-11-04): the validator on smalti-json's opt-in build
  counts.** That is the build smalti-json's own goal table counts: its
  state-function reader with U1 and Z1, `--cfg smalti_statefn --cfg
  smalti_unchecked --cfg smalti_unzeroed` with `RUSTC_BOOTSTRAP=1` on the
  pinned 1.98.1, the same flags on every target (at smalti-json's 0.1.0,
  `c505c1f`, `smalti_unchecked` changes code on aarch64 alone, U1; since
  its `17ad21c`, 2026-12-14, on x86-64 too, U3). The validator on
  smalti-json's default build is measured and reported beside it, and
  the validator's tests and suite run on both. The validator's own code
  stays `forbid(unsafe_code)` in every build. Because it is the build
  smalti-json counts, its `unsafe` proven by Verus, whose proof gates
  every change to smalti-json's reader, so building on it keeps goal 2;
  and because the default build is what a user gets without opting in.
- **Decision (2026-11-04): every benchmark binary is built exactly as
  smalti-json's counted build is, with no `-C target-cpu=native`**
  (open question 12). The opt-in, default and compile-time validators'
  binaries all take the machine flags of smalti-json's opt-in build (its
  machine files' `SMALTI_RUSTFLAGS_STATEFN`: none on Zen 3, none on the
  N2), on both sides, because a binary holds both sides, so neither then
  gets an edge from the flag in any binary, and the yardstick's code is
  built the same way in all of them. It replaces the decision of the same
  day that gave each binary smalti-json's flags for its build kind (on
  Zen 3 `-C target-cpu=native` for the default build). Round 3's counted
  figures do not depend on it, since its counted binary had no flag
  already; its Zen 3 default-build column and `jsm` column were built
  with the flag, and are built without it from round 4 on. Every table
  still compares the binaries' `js` rows as a check on the yardstick
  (`METRICS.md`, round 3).
- **Decision (2026-11-04): `jsonschema`'s keyword micro cases count as one
  combined cell per core and phase.** Per core and scored phase, the 77
  keyword cases contribute the mean of their log r over both modes as a
  single cell; every other case (the error cases, OpenAPI,
  `unevaluated*`, SchemaStore) stays its own cell. The 5% floor still
  applies to each micro case's cells one by one, so a regression in any
  one keyword is still caught. Because 77 of the 91 tuning cases are one
  keyword with a tiny instance, where a fixed cost per call or per
  document decides the ratio: with every cell weighted the same they made
  308 of a core's 364 cells, and the score leaned on them. Combined, they
  are 2 of a core's 58 cells. The combined cell's noise is its own A/A
  spread (`AGENTS.md`, "How a change is judged").
  The maintainer confirmed the reading (2026-11-04, open question 9):
  the micro cell pools both modes, as `tables` implements it.
- **Decision (2026-11-04, by the goals): a benchmark schema without
  `$schema` qualifies when every keyword it uses means the same in draft
  2020-12 as in the draft its source runs it under, and is then run as
  2020-12 on both sides,** because the comparison's purpose is 2020-12
  semantics on both sides, which such a schema has, and leaving out
  `jsonschema`'s draft-neutral keyword cases would drop most of the cases
  it tunes itself on. A schema whose `$schema` names another draft is left
  out, because its author chose that draft's meaning; so are keyword cases
  that use `items` as an array or `additionalItems` (draft 7 meaning) or
  `format` (format assertion, which neither side does here).
- **Decision (2026-11-04, by the goals): the sets are built from JSON
  instances only.** SchemaStore's YAML and TOML test instances are not
  converted, because SchemaStore reads its YAML as YAML 1.2 and a
  conversion by another reader could change the values (YAML 1.1 reads
  `on` and `yes` as booleans), which would compare the validators on data
  SchemaStore never checked.
- **Decision (2026-11-04): architecture before tuning.** An architecture
  study (stage 4, xhigh) comes after the benchmark harness and before the
  first goal table and any performance work. It surveys the prior art,
  prototypes two or three designs on a small benchmark and picks by
  measurement, written up for the maintainer's choice, because the
  largest gains are in architectural choices made at the start rather
  than in micro-optimisation, and because smalti-json's design follows
  yyjson's, while a validator on smalti-json's flat-arena document may
  suit a different design or beat the prior art.
- **Decision (2026-11-04): the design is the instruction array (C1,
  `ARCHITECTURE.md`), improved step by step as the study recommends.**
  The schema is compiled into one flat array of instructions, which
  replaces the tree's evaluator; the tree stays as the compiler's
  output, where the draft 7 and 2019-09 front end also sits. Each
  further step, in the study's order (stage 4b), is a separate change,
  measured and judged by `AGENTS.md`'s rules: the score, the floor, the
  held-out guard and an interleaved A/B in one session. Because it was
  the fastest of the measured designs in every group of cells and in
  both modes, and the specialisations that close the rest of the gap are
  instruction kinds and compile-time analyses, which an instruction
  array takes one at a time.
- **Decision (2026-11-04): code generation is a separate product, built
  later** (stage 10; `ARCHITECTURE.md`, C11): a known schema turned into
  Rust when the program that uses it is built. It is recorded and not
  started, because it is a different product from a runtime validator
  (`jsonschema`'s compile-time validators are a column here for the same
  reason), and it is best built from the interpreter's own instruction
  set once that is done.
- **Decision (2026-11-04): drafts 4 and 6 are not supported** (open
  question 11), because SchemaStore, the source of real schemas here, has
  3 draft-4 schemas and no draft-6 ones. They can be reconsidered if
  demand appears.
- **Decision (2026-11-04): errors in every-error mode are lightweight
  records, their message text built only when it is read, and an option
  emits JSON Schema 2020-12's standard output format** (open question
  4). An error holds the instance location, the schema (keyword)
  location and the failed rule, roughly as `jsonschema` represents its
  errors. The every-error output stays identical in content: the same
  errors, the same locations, and the same message text when it is read.
  The standard format is the one draft 2020-12's core specification
  defines ("Output Formatting"); which of its forms the option emits is
  taken from the specification and recorded when the step is built
  ("basic" is the likely default). Because building every message
  eagerly is a large part of every-error mode's cost (`ARCHITECTURE.md`,
  C2), and the standard format lets other tools read the output. It is
  its own measured step (stage 4b, step 3).
- **Decision (2026-11-05, by the goals and the specification): the
  standard output option writes the specification's "flag" and "basic"
  forms, "basic" the default** (`Format`; the command line's
  `--output[=basic|flag]`). Draft 2020-12's core specification
  ("Output Formatting") asks an implementation for at least one of
  "flag", "basic" and "detailed": "basic" is the flat list of output
  units that the error records are, and "flag" the verdict alone;
  "detailed" and "verbose" nest units by schema location, which the
  records do not keep. Each unit carries `valid`, `keywordLocation`,
  `absoluteKeywordLocation`, `instanceLocation` and `error` (or
  `annotation`), which the specification's output schema
  (`output-tests/draft2020-12/output-schema.json` in the suite) requires,
  and every suite case's output is checked against it
  (`tests/output.rs`), with the suite's output content tests (one file
  skipped: `readOnly` annotations are not reported).
- **Decision (2026-11-05): stage 4b's per-step floor breaks are
  approved, and stage 4b is merged into master** (`35047c1`; "Stage 4b
  merged"). The approval covers the cells each step's A/B flagged in
  `METRICS.md`, round 4, on Zen 3 and the N2, and nothing after it:
  later changes are judged by the same rules. Because the six steps
  together win on every core (on the N2 measured as steps 1 to 3 one by
  one and steps 4 to 6 together) and, against master, break no floor
  cell on Zen 3 in any layout. The N2's losses over steps 4 to 6
  (`gen/unevaluated_properties` on the A53, seven small cells on the
  A73) stay follow-ups (stage 4b).
- **Decision (2026-11-05): stage 1 is approved and merged** (`METRICS.md`,
  round 5): the lazy strategy over option (b) of
  the decision of the same day, its four public functions
  (`Schema::verdict`, `Output::needs_number_text`,
  `registry::exact_parse_options`, `registry::parse_with`), and its
  measured cost, the floor breaks on small keyword cells included.
  Because it makes every verdict exact, at the least cost of the three
  strategies measured.
- **Decision (2026-11-05): the follow-ups of stage 4b are approved and
  merged** (`METRICS.md`, round 6): `oneOf`
  without a dispatch and the key-head hash taking the product's top bits,
  over the cells flagged in two or more layouts on every core. Because
  they win on every core, `gen/unevaluated_properties` 13 to 20% faster,
  and the flagged cells are small cases' rows that move with placement.
- **Decision (2026-11-05): on the N2, small keyword cases' `total` rows
  take their noise from their own A/A on the merged code** (`METRICS.md`,
  round 7): the same binary against a copy, six sessions on the A73 and
  the A53, each row's largest spread over them, in place of round 3's
  single session. It covers `tuning/kw/*/total/*` on the N2 only
  (extended on 2026-11-06, below); every other cell keeps round 3's
  figures. A difference of number, not of rule, because each machine's
  noise is its own measured A/A spread. The earlier N2 flags re-read
  under it change no verdict.
- **Decision (2026-11-06): no second parse; `Schema::verdict`,
  `Output::needs_number_text` and `registry::exact_parse_options` are
  removed** (open question 14; `METRICS.md`, round 10; branch
  `exact-after-182`, merged by fast-forward, `f351223`). Every number
  decides exactly on smalti-json's default parse, a float without its
  literal by its `f64`'s shortest spelling. The approval covers the cells
  the branch's final form (`f4abb54`) flagged in both layouts on the A53,
  small keyword cases' validate and total rows whose instructions do not
  change, taken as placement and kept as approved losses (listed in
  round 10), and the held-out guard cells flagged in both layouts in the
  same sessions (the A73's `ss/partial-k2f-signatures/valid` validate
  rows, Zen 3's `ss/k2f-styles/valid` total rows in f64 and l64), and
  nothing after it. Because the validator is unpublished, so nobody
  depends on the removed functions; the code is simpler, with no unsure
  record and no second parse; it carries the fix for a kept literal past
  the reader's exponent cut, whose `f64` was misread; and Zen 3 is faster
  in every layout. The held-out cells are approved because
  json-schema-check's own time on them was flat (0.988 to 1.019) while
  only `jsonschema`'s moved, in the same binaries, and a different
  held-out cell was flagged in each session.
- **Decision (2026-11-06): on the N2, small error cases' `total` rows
  and the micro cell's `total` take their noise from the same six A/A
  sessions** (`METRICS.md`, round 8), by the same method: each cell's
  largest spread over them, in place of round 3's. With the decision
  above it covers `tuning/kw/*/total/*`, `tuning/err/*/total/*` and
  `tuning/micro/total` on the N2; every other cell, the micro cell's
  `validate` included, keeps round 3's figures. Because each machine's
  noise is its own measured A/A spread, and round 3's single session
  understated these cells as it did the keyword cases' rows. Re-judged
  under it, the earlier N2 A/Bs' scores move by at most 0.22 in a core's
  layout and no verdict changes.
- **Decision (2026-11-05): a cell that moves only by code placement is
  judged by smalti-json's placement exception, the same on every core**
  (open question 13; `AGENTS.md`, "Placement"). It applies to the
  per-case floor, each case's cells one by one with the micro cases'
  included, and to the held-out guard; the score keeps the micro cell
  pooled. A loss on one core, in one of its layouts only, counts as
  placement when that core's other layouts are flat or positive on that
  cell, the other cores are clean on that case, and either the loss is
  in d16, or the build retires the same instruction count as the
  baseline on that case and the loss is absent under a further layout
  (n23f). Such a change is kept if its score is positive and the floor
  and the guard are otherwise clean, and the loss is recorded. A loss in
  two or more layouts of a core stays a loss. Because it is the rule
  smalti-json applies to the same effect, and a loss confined to one
  layout of one core, absent under another layout or compiler, is where
  the binary placed its code rather than what the change does.
  Its conditions were replaced on 2026-11-11 (below, open question 19);
  that it covers the floor and the guard alike, on every core, stands.
- **Decision (2026-11-05): an instance keeps its numbers' literal text
  only when its compiled schema decides on a number's exact value**
  (stage 1). The keywords that do are `minimum`, `maximum`,
  `exclusiveMinimum`, `exclusiveMaximum`, `multipleOf`, and `const` or
  `enum` holding a number. By the goals, `type` naming `"integer"` and
  `uniqueItems` count too, since they decide on the same exact values
  (`1e-400` is not an integer; `1` and `1.0000000000000000001` are
  distinct items). Ways that cost less are explored and measured with
  it, such as deciding on the `f64` and going back to the literal only
  where the `f64` cannot decide. All six wrong verdicts (`FINDINGS.md`,
  1) are fixed whichever way is chosen. Because keeping every literal
  costs the parse of every instance (smalti-json's round 177), and most
  schemas decide nothing on a number's exact value. A way that needs a
  smalti-json API change goes to the maintainer as a proposal.
- **Decision (2026-11-04): the record follows smalti-json's "How the
  record is written"** (`AGENTS.md`), because the record is meant to be
  publishable.
- **Decision (2026-11-04): `AGENTS.md` is the only tracked agent file;**
  machine-specific rules live in the untracked `CLAUDE.local.md`, because
  the repository will be public and one machine's rules do not belong in
  it.
- **Decision (2026-11-04): the suite harness may load the
  JSON-Schema-Test-Suite's own `remotes/` from disk** (under
  `http://localhost:1234/`, `tests/suite.rs`), so that `refRemote.json`
  runs, because that is how the suite's README says to run it, and it is
  test-only, with no network access. The tool itself still fetches
  nothing: it resolves references within the document and to the bundled
  metaschemas (and to files the caller loads with `--ref`, `AGENTS.md`).
- **Decision (2026-11-04): the scope** in `AGENTS.md` ("Scope"): draft
  2020-12, `format` as an annotation, ECMA-262 patterns translated to
  regex-lite with unsupported features refused at compile time, nothing
  fetched.
- **Decision (2026-11-07; the maintainer approved the download): the
  draft 7 and 2019-09 metaschemas are json-schema-spec's, at the heads of
  its `draft-07` and `2019-09` branches** (`tools/fetch_metaschemas.sh`,
  commits and sha256s pinned; `AGENTS.md`, "Downloaded data"), in place
  of the `referencing` crate's copies the branch first bundled, because
  they are the specification's own files, and those branches hold each
  draft's errata: the release tags' files carry errors the branches fixed
  (2019-09's `$id` pattern `^[^#]#?$`, which refuses almost every
  `$id`, and `unevaluatedProperties` as an object of subschemas; draft
  7's missing `writeOnly`). Against the crate's copies: 2019-09's
  `schema.json` is byte for byte the same; its six vocabulary
  metaschemas have no `$vocabulary`, which the branch removed on
  2023-11-01; draft 7's `enum` asks for at least one item, all unique
  (`minItems`, `uniqueItems`), which the crate's copy does not. To the
  verdicts they are data (the golden dumps are the same with either
  copy), but they are compiled into the binary, which moves its layout:
  the form timed last, `9202034`, carries them, so its sessions in every
  layout time them with the code change of the same commit.
- **Decision (2026-11-07, the maintainer, open question 16): a document
  without `$schema` is read as the root schema's dialect**
  (`Schema::compile`: the root's `$schema`, or 2020-12), **or as one a
  caller names** (`Schema::compile_as`, which the suite uses), because a
  draft 7 schema's `--ref` files and remotes mostly declare no dialect
  and mean the root's, as `jsonschema` reads a registry's resources under
  the validator's draft, and because most of the suite's draft 7 test
  schemas declare none; with it, the new public items
  `Schema::compile_as`, `registry::DRAFT_7` and `registry::DRAFT_2019_09`
  (the bundled metaschemas' URIs) are approved, additions that remove
  nothing and change no type.
- **Decision (2026-11-06, by the goals): 2019-09's `$recursiveRef` goes to
  the outermost schema resource in the dynamic scope whose root has
  `"$recursiveAnchor": true`**, when its target has it, because that is
  the specification's wording (draft 2019-09, "Enabling Recursion with
  `$recursiveAnchor`"), and it is 2020-12's `$dynamicRef` mechanism with a
  reserved anchor name. `jsonschema` and Python's `referencing` walk the
  scope outwards from the innermost resource and stop at the first
  without it; the two differ only when a resource without it sits between
  two with it, which no suite case has.
- **Decision (2026-11-06, by the goals): the suite's
  `draft2020-12/optional/cross-draft.json` is run**, because it was left
  out only for referring to other drafts, which are supported now; the
  2020-12 count goes from 1403 to 1404 passing cases, the 1403 unchanged.
  `draft7/optional/content.json` is not run, as `format-assertion.json` is
  not, because it asserts `contentMediaType` and `contentEncoding`, which
  the scope keeps as annotations; `draft2019-09/optional/
  dependencies-compatibility.json` is skipped with its reason, as
  2020-12's is, because `dependencies` is a draft 7 keyword.
- **Decision (2026-11-06, by the goals, PLAN stage 4c): the benchmark sets
  regrow by extending the split of 2026-11-04.** The SchemaStore pool
  takes the schemas declaring 2019-09 and draft 7 (under either scheme)
  by the same rules; the 2020-12 pool keeps its split, and the schemas
  that joined are split among themselves by the same rule and seed (keys
  sha256 of the seed, a newline and the name; alternately tuning and
  held-out, the first to tuning), because re-splitting the whole pool
  could move a tuning schema, already tuned on, into the held-out set,
  and the same seed leaves as little room to pick files as a new one.
  With it, by the goals: `jsonschema`'s four whole-schema cases that
  declare draft 7 join the tuning set, as stage 4c says; its three
  keyword cases with `items` as an array or `additionalItems` join it as
  draft 7 cases, because draft 7 is the draft its benches run them under
  and both sides now read it; and rule 4 reads a reference to
  `https://json.schemastore.org/<name>` as SchemaStore's `<name>.json`,
  which it is, as SchemaStore serves it, so that 6 more schemas qualify
  (the 2020-12 pool has no such reference).

- **Decision (2026-11-06, by the goals): in draft 7 cases the harness
  turns off `jsonschema`'s assertion of `contentMediaType` and
  `contentEncoding`** (`without_content_media_type_support` and
  `without_content_encoding_support` for every media type and encoding
  it checks), because draft 7 lets a validator assert them and
  `jsonschema` does by default while json-schema-check keeps them as
  annotations (`AGENTS.md`, "Scope"), and the comparison sets the same
  features on both sides, as it does for `format`. It decided the one
  verdict disagreement the regrown sets showed in three cases
  (`azure-iot-edge-deployment-template` 1.0, 2.0 and 4.0, an empty string
  under `"contentMediaType": "application/json"`), which SchemaStore
  labels valid. In 2019-09 and 2020-12 both sides keep them as
  annotations.
- **Decision (2026-11-07, the maintainer, open question 15): the regrown
  sets stay as they are, their cells unweighted by draft**, because the
  draft moves neither side's validation time (the same 163 schemas run
  as draft 7 and as 2020-12: the ratio's change 1.000, its 10th and 90th
  percentiles 0.983 and 1.018), SchemaStore's cases differ by draft by
  less than each group spreads within itself on all three cores, and
  weighing SchemaStore's cells to its catalogue's draft mix would move
  their geometric mean `r` by under 1% (`METRICS.md`, round 11).
- **Decision (2026-11-07, the maintainer): sessions are shortened outside
  goal tables.** An A/B outside a goal table times the scored rows alone,
  validate and total (`bench/run.sh` with `ROWS=scored`, the harness's
  `ab`), except for a change that moves work into the parse or into
  compilation, which times every row, as work moved between phases is
  timed where it lands. A routine A/B also times a fixed seeded subsample
  (`SETS=routine`, `bench/sets/routine/`, written by
  `bench/routine_sets.sh`): every case but SchemaStore's draft 7 ones,
  and of each set's draft 7 schemas the first 50 by the split's own key
  (sha256 of the seed, a newline and the name), 169 of the tuning set's
  406 cases and 68 of the held-out set's 299. Goal tables and the sessions
  before a merge time every row of the whole sets. A cell's noise is its
  A/A spread as before, the rows being timed as before. Because the
  regrown sets made a session about nine times as long: the compile and
  parse rows are unscored, and a subsample in the split's own seeded
  order keeps every source and kind of case while timing about a third
  of them; the 2019-09 and 2020-12 schemas are kept whole (14 of the
  pool's 482), so that every draft's paths stay in it. Fewer samples per
  row, which would need the A/A spreads measured again, was not taken.
- **Decision (2026-11-07, the maintainer): stage 4c merges over its floor
  and guard flags** (`METRICS.md`, round 11): the floor broken in two
  layouts on all three cores (Zen 3's `err/unevaluated_properties`
  validate verdict, the A53's `patternProperties` cases, the A73's
  `kw/multiple_of_number/valid` total row with every error), the A53's
  held-out guard on `ss/urai-ecma/valid`, and Zen 3's next-compiler
  session at -0.55, because the front end is the stage's goal,
  json-schema-check's own validation time on the tuning set is within
  about 1% of master's on every core and layout, every flagged case
  measured in a driver retires master's instructions in master's cycles,
  and the A53's `patternProperties` losses moved with the bundled data
  alone (the same code built twice). The risks it carries:
  `kw/pattern/valid` on the A53 at +6 to 7% by its own time in all four
  N2 binaries, which a driver does not show and nothing yet explains;
  and the next-compiler loss on the object and `unevaluated*` cells,
  which a compiler pin move may make real, so that round reads these
  cells first.
- **Decision (2026-11-07, the maintainer): code generation (stage 10)
  stays held until json-schema-check's ordinary runtime mode is faster
  than `jsonschema`'s ordinary runtime validator on validation alone**
  (the validate rows, verdict and every error, not only total), if that
  proves possible, because beating `jsonschema`'s compile-time
  validators would most likely need a scheme of its own built for each
  schema, and the runtime gap comes first. It adds a condition to the
  decision of 2026-11-04 that code generation is a separate product,
  built later; the product is still the maintainer's to start.
- **Decision (2026-11-07, the maintainer): the compile-time validators'
  column (`jsm`) stays as it is, not built for the regrown sets, until
  the condition of the decision above is met.** The goal tables leave
  the column out and say so (stage 5's bullet, amended); the harness
  keeps it (`build.sh <machine> macros`, the `jsm` side, its crates as
  approved), so it can be timed again when the condition is met.
  Because the column measures the approach stage 10 would take, which
  is held for the same reason: the runtime gap comes first. It amends
  the decision of 2026-11-04 that measures the column beside the
  yardstick, for as long as the condition is unmet.
- **Decision (2026-11-08, the maintainer, open question 17): in an A/B
  between two builds, a cell's loss in the placement A/A counts as noise
  for that cell, up to a bound; a loss larger than the bound counts as a
  real loss, whatever the placement A/A shows.** The placement A/A is two
  builds of the same behaviour (master, and master with dead code in a
  cold function), timed as an A/B is (`METRICS.md`, round 13). The bound
  was set by the maintainer from six placement A/As (the first and five
  more, varying where the dead code goes and how much of it there is),
  because one perturbation says too little about the tail: 10%, in the
  decision below. Because two builds of the same behaviour flag floor
  and guard cells in every layout of every core, which a binary against
  its copy cannot show, so that the A/A spread alone understates an
  A/B's noise; and because a large swing cannot be dismissed as layout.
- **Decision (2026-11-09, the maintainer): a held-out file that fails the
  guard may be inspected once, by reading the change and the file's
  pattern texts, never by profiling, to find the shape that regressed;
  the shape is then rebuilt as a synthetic case on the tuning side, the
  fix is made against that case, and the held-out file serves only as
  the guard afterwards.** Each such inspection is recorded in
  `METRICS.md` with the file, what was read and why. Because a guard
  failure names a real regression that must be fixed, while profiling a
  held-out file, or fixing against it, would tune on it and spend its
  worth as a guard. First used for `vsix-publish` (round 13).
- **Decision (2026-11-09, the maintainer, open question 17): the
  placement bound is 10%, the same on every core. In every A/B, a cell's
  noise is the larger of its A/A spread and its placement noise; its
  placement noise is its largest loss in the six placement A/As over
  both layouts of its core (d16 and f64), capped at 10%, and holds in
  every layout of that core. A cell the placement A/As have not measured
  keeps its A/A spread alone.** The score counts a change within that
  noise as zero; the floor flags a tuning cell more than 5% beyond it;
  the guard flags a held-out cell beyond the larger of 3% and it. The
  placement exception keeps covering the floor as well as the guard
  (Decision 2026-11-05). `tables score` and `tables guard` apply the
  bound from `bench/noise/placement-<core>.txt`, which `tables placement`
  makes from the A/As' cells (`bench/README.md`). The six A/As cover the
  routine sets; the full sets' other cells are measured by the same six
  A/As timed on the full sets, and until then keep their spread alone.
  Because, with each A/A left out in turn and judged on the other five's
  noise, false flags in both layouts stop falling at 10% on Zen 3 and the
  A73 (1.00 and 0.67 cells an A/B, against 6.50 and 1.17 on the spread
  alone; 1.33 against 2.67 on the A53); because a bound of 15% would let
  real losses of up to 15% (20% at the floor) pass as layout on 211 of
  the three cores' 2,832 routine cells, to remove about one A53 flag an
  A/B; and because without the placement exception on the floor, two
  builds of the same behaviour break the floor in one layout (2.0 to
  13.7 cells a layout) on every A/B, so that every change would
  (`METRICS.md`, round 13). The floor's 5% and the guard's 3% are each
  core's bound since 2026-11-18 (Decision 2026-11-18, the cores
  weighted); the noise is unchanged.
- **Decision (2026-11-09, the maintainer): lead 2a (`r13-patterns`,
  `2718fb4`) is merged over a floor break that the placement exception
  does not cover as written.** The cells are, on Zen 3's full sets, the
  small `patternProperties` keyword cases (pattern `"f.*o"`), each worse
  beyond the floor in one layout (f64 with every error, 6.4 to 11.4%;
  l64 on the verdict, 10.6 and 16.1%; one total row in d16, 17.0%) and
  better in d16 and in f64's verdict (by up to 11.6%); the exception
  fails on them because lead 2a retires 3 to 4 instructions more a
  validation (1,026 against 1,023, 1,232 against 1,228), because the
  same cases' total rows are flagged on the A53 (and once on the A73),
  and because two of them lose beyond noise in l64 too. With them, the
  measured cells flagged beyond the exception on every core: 80 in
  cases whose schemas hold no pattern, where lead 2a's code never runs
  (the yardstick's side or placement), and 46 in cases with patterns:
  `kw/pattern`'s recorded loss (38 instructions a validation; 4 cells),
  the `"f.*o"` cases' (16 cells, their total rows on the N2), and 26
  SchemaStore cells, none of them slower by json-schema-check's own time
  in two layouts. Because none of these cells but `kw/pattern`'s is lead
  2a's own work: on the
  `"f.*o"` cases it does the same work and is faster in the counting
  driver (51.6 against 58.3 ns on the verdict, 66.0 against 68.7 with
  every error), their loss falls in one layout a cell and reverses in
  d16, the N2 does not show it, and a rework cannot remove a layout
  effect on unchanged work; while lead 2a scores +151 to +192 in every
  layout of every core on the full sets, json-schema-check's own
  validate time 0.87 to 0.91 of master's (`METRICS.md`, round 13).
- **Decision (2026-11-10, the maintainer): every timed run records the
  kernel it ran on, and each round's figures name each machine's
  kernel.** `bench/run.sh` writes `uname -r` into each run file's first
  line (in a container, the host's kernel); a round's entry in
  `METRICS.md` names the kernel of each machine its figures come from,
  by version alone (the machines' details stay in local notes). Because
  a kernel update changed under the measurements unrecorded (Zen 3, 7.2.15
  to 7.3.3 on 2026-11-10), and the kernels of the earliest rounds can no
  longer be recovered.
- **Decision (2026-11-11, the maintainer, open question 18): change 1's
  rework (`r14-q5`, `a56e208`) is merged (`51e0019`) over the 64 cells
  that fail the placement exception as written, the A53's total rows
  with every error of `kw/minimum`, `kw/maximum`, `kw/exclusive_minimum`
  and `kw/exclusive_maximum` (valid; 12 to 13% in d16, 18% in f64)
  recorded as approved losses.** Because the rework gives form 8's gain
  and more (json-schema-check's own validate time on the tuning set 0.94
  to 0.97 of master's on the verdict, 0.90 to 0.95 with every error;
  scores +36 to +68 in every layout of every core, +58 to +59 under the
  next compiler) without form 8's 103 losses of its own; and because the
  four rows' loss does not follow the change's code: the same cases'
  validation is faster in the same binaries, a total row adds only the
  parse, which the change does not touch, a build that holds all of the
  rework has the rows at master's level, and builds of master's own
  behaviour lose as much on them (`METRICS.md`, round 14).
- **Decision (2026-11-11, the maintainer, open question 19): a cell the
  floor or the held-out guard flags is a loss of the change if, and only
  if, json-schema-check's own time on that cell's row is more than 5%
  slower than the baseline's in two or more of that core's scored
  layouts (d16, f64 and, where it is measured, l64); every other flagged
  cell is placement, recorded with its own times, and needs no
  approval.** Own time is the row's time on json-schema-check's side
  alone, the median over the session's runs of each run's median, after
  over before. The rule replaces the placement exception's conditions
  (Decision 2026-11-05: the loss in one layout only with the core's
  other layouts flat or positive, the other cores clean on the case, and
  the loss in d16 or the same instruction count with the loss absent
  under n23f) and the clause that a loss in two or more layouts of a
  core stays a loss, on every core, for the floor and the held-out guard
  alike. Unchanged: which cells are flagged (the noise rule and the 10%
  bound of 2026-11-09, the floor's 5% beyond noise, the guard's 3%), the
  score, and the next-compiler rule, under which a change that loses
  under the nightly beyond noise is rejected or reworked. A tuning cell
  that is a loss still breaks the floor and needs the maintainer's
  approval; a held-out cell that is one still means reject or rework
  (`AGENTS.md`, "Placement"). Because, on round 14's calibration
  (`METRICS.md`, round 14, "A proposed reading of flagged cells by own
  time"): builds of the same behaviour, judged leave-one-out on round
  13's twelve placement A/A sessions, are counted as a loss on 0.33,
  0.17 and 2.17 cells an A/A on the full sets (Zen 3, A73, A53) under
  it, against 46.2, 31.3 and 42.8 under the exception's conditions; all
  103 of form 8's own losses are still caught, none excused; and the
  conditions it replaces failed every change that removes work, since a
  change that retires fewer instructions cannot keep the same
  instruction count, and on the full sets a case flagged on one core is
  flagged on another by chance (93 of the 120 cells an A/A). The 5% is
  each core's bound since 2026-11-18 (Decision 2026-11-18, the cores
  weighted).
- **Decision (2026-11-08, the maintainer): es-regex, the in-house
  ECMA-262 engine of stage 8, replaces regex-lite behind
  `ecma::Pattern`, as a path dependency on the checkout beside this one,
  after stage 6's round;** on 2026-11-10 it was put first in the queue,
  and it was built and judged as round 16 (`METRICS.md`). Because it is
  the maintainer's own engine under the same safety requirements (no
  dependencies, `#![forbid(unsafe_code)]`, no build script, a stated
  worst case for every pattern it accepts), so the transitive
  zero-`unsafe` property holds as it did; because it implements
  ECMA-262's `u`-mode grammar and semantics directly, where the
  translation had to refuse lookaround, Unicode property escapes and
  backreferences; and because regex-lite's matching was 21 to 23% of the
  validate gap (`METRICS.md`, round 12). It replaces the second
  dependency of the decision of 2026-11-04; regex-lite is no longer a
  dependency, and the validator has no crate from crates.io. Publication
  replaces the path with a crates.io version, as smalti-json's.
- **Decision (2026-11-11, by the goals and the specifications): a
  pattern is read by ECMA-262's grammar with the `u` flag, as es-regex
  implements it, and one that is not valid there is a compile error,**
  the forms the translation let through among them (a lone `{`, `}` or
  `]`, `\p` without braces, an identity escape of a character that is no
  syntax character, `[\d-z]`, a quantifier on an assertion: ECMA-262's
  Annex B, which its B.1.2 applies only to patterns without the flag).
  A valid pattern is refused only for a backreference outside the class
  es-regex matches within its bound, or over one of es-regex's limits,
  each with its reason. A lone surrogate escape is valid and matches
  nothing, where the translation refused it. Because JSON Schema asks
  for ECMA-262's dialect and for the `u` flag (draft 2020-12's core,
  "Regular Expressions"; the suite's `optional/ecmascript-regex.json`),
  so that a pattern invalid with the flag is one a conforming
  ECMA-262 implementation rejects; because accepting a second dialect
  for those forms would need a second grammar beside the engine's; and
  because no pattern in SchemaStore, the benchmark sets or the suite is
  one of them (`METRICS.md`, round 16, "Every verdict that changes").
  `AGENTS.md`'s scope is amended to say so.
- **Decision (2026-11-11, by measurement): the simple shapes of
  `src/ecma.rs` stay, matched there once es-regex has accepted the
  pattern;** they do not move into es-regex in this round. Because
  es-regex alone loses on a tuning cell of the validator's own
  (`kw/pattern` invalid on the verdict, 10% by own time in both layouts
  of Zen 3: its literal rung against the shape here), and with the
  shapes kept the verdict's evaluator is master's code, instruction for
  instruction, while the two forms score the same (`METRICS.md`, round
  16). Moving them waits for es-regex's literal rung to match them, a
  lead of that project.
- **Decision (2026-11-11, by the goals): the validator gives es-regex a
  DFA budget that follows the pattern's length:** es-regex's default
  (2,048 states, 256 KiB) for a pattern of up to 2,048 bytes, and for a
  longer one a state and 128 bytes of tables for each of its bytes
  (`ecma::limits`; es-regex's `Options`, the engine unchanged). Because
  a pattern over the budget is matched by es-regex's NFA simulation,
  whose time on a string grows with the pattern, so the fixed budget
  left the longest patterns with the slowest matcher (the tuning set's
  one such pattern, 46,277 bytes: 12 us a call, against 9 for
  regex-lite, and a DFA of 2,431 states under the rule); and because a
  budget in proportion to the pattern keeps the automaton's memory and
  the work of building it in proportion to the schema's own size, which
  a larger fixed budget for every pattern would not. Its cost is
  compilation: that pattern compiles in 12.3 ms, against 4.5 ms with
  regex-lite (`METRICS.md`, round 16).
- **Decision (2026-11-11, the maintainer): the public function
  `ecma::translate` is removed with the translation it was.** It turned
  an ECMA-262 pattern into regex-lite's syntax; with es-regex behind
  `ecma::Pattern` nothing translates, and regex-lite is no longer a
  dependency to feed. `ecma::Pattern::compile`, `Pattern::is_match` and
  `Unsupported` keep their signatures. As recommended, because the
  validator is
  unpublished, so nobody depends on the function, and keeping it would
  keep a second reading of ECMA-262's syntax in the crate (one that
  accepts Annex B's forms and refuses lookaround) beside the engine's.
- **Decision (2026-11-11, the maintainer): es-regex's compile-time cost
  is accepted.** A pattern takes longer to compile than with regex-lite
  (the tuning set's 742 distinct patterns 54 ms in all against 6.8, the
  longest 12.3 ms against 4.5; a schema's compilation 1.10 of master's
  at the geometric mean, 3.2 times on `utcm-monitor` and 9.3 times on
  one held-out schema; `METRICS.md`, round 16), and that is not a
  reason against the change. Because a schema's patterns are prepared
  once, when it is compiled, and the documents validated never pay for
  it, so that setup traded for validation speed is the right trade.
  Reducing es-regex's compile time where that costs no match speed is
  listed as work to come (stage 8, "Next").
- **Decision (2026-11-11, the maintainer): round 16, es-regex behind
  `ecma::Pattern` (branch `e4m`; the form judged is `7a67ab6`), is
  merged over the seven tuning cells on Zen 3 and the ten on the A53
  that are losses by the rule of 2026-11-11, recorded as approved
  losses.** The cells and the evidence for each (`METRICS.md`, round
  16):
  - Zen 3, `kw/max_properties` valid and invalid, `kw/min_properties`
    valid and invalid, `kw/min_items` valid and invalid, on the verdict
    (validate): 12 to 13% slower by own time in d16 (13.3 to 14.9 ns), 6
    to 8% in l64, 6 to 7% in f64 but for `kw/min_items` (2%), level
    under the next compiler. The schemas hold no pattern and the
    instructions the rows run are master's. Each row changes level with
    the offset of the work's stack: in a diagnostic build of the form
    the first frame of added stack puts all six on the slow level in d16
    (14.6 to 15.1 ns) and four in f64, and other offsets take them off
    it; master's diagnostic build has the same rows slow at offsets of
    its own (up to 16.1 and 16.6 ns); a harness that differs by a few
    instructions times master's and the form's source alike (14.0 ns).
  - Zen 3, `ss/odgs-standard-metrics` invalid, total for the verdict:
    7.6% in d16 (224 to 241 ns), 8.5% in f64, 2.0% in l64. Its
    validation is level; two other builds of the form's source, from
    other directories, time the row at master's level in d16 (223 to
    228 ns against master's 223).
  - The A53, total rows of small keyword cases whose schemas hold no
    pattern, 14 to 26% in both layouts: with every error,
    `kw/additional_properties_false`, `kw/const`,
    `kw/exclusive_maximum`, `kw/exclusive_minimum`, `kw/maximum`,
    `kw/max_length` and `kw/minimum`, valid; on the verdict,
    `kw/any_of_multiple_types` invalid, `kw/exclusive_minimum` valid and
    `kw/minimum` invalid. On every one a build of master's own behaviour
    (master with dead code in a cold function), timed in the same
    sessions, is more than 5% slower than master in at least one layout
    (7 to 29%), and on six a build of the form's behaviour is within 5%
    of master in one: by the reading written down before the sessions
    all ten follow the build and none the change, the condition the
    decision set for the A53's cells. Four of them (the total rows with
    every error of `kw/minimum`, `kw/maximum`, `kw/exclusive_minimum`
    and `kw/exclusive_maximum`, valid) are round 14's approved losses.

  Because the round scores +161 to +181 in every scored layout of every
  core and is positive under the next compiler on each (+182 and +175
  on Zen 3's full sets, +41 and +42 on the N2's routine sets), with
  json-schema-check's own validate time 0.87 to 0.88 of master's on the
  verdict and 0.89 to 0.90 with every error; no held-out cell is a
  loss; and none of the seventeen cells is the change's work: the six
  keyword rows on Zen 3 follow where the harness puts the work's stack,
  a single draw for every layout of one source that the rule cannot set
  aside, the seventh is one binary's draw, and the A53's ten are rows
  that builds of the same behaviour move as far.
- **Decision (2026-11-14): lead 2's form F, the reporting evaluator's
  frame (branch `r21-frame-f`, `ec421ac`; master fast-forwarded to
  the round's record, `626747c`), is merged by the maintainer's
  decision over one A53 tuning cell,** `kw/any_of_multiple_types`
  valid's total with every error, recorded as an approved loss.
  Because its score is positive in every scored layout of every core
  (+66.43, +57.17 and +60.47 on Zen 3; +51.15 and +52.14 on the A73;
  +46.61 and +40.68 on the A53) and under the next compiler on each;
  its own validate time with every error is 0.86 to 0.90 of master's
  and the verdict's at master's; 13 of the 14 cells that are losses by
  the rule of 2026-11-11 have evidence of placement; and the one that
  follows the change by the reading written beforehand is a small
  total row whose validation is 32% faster in the same binaries, its
  extra time in the instance's parse, which the change does not touch,
  as round 18's two cells were.
- **Decision (2026-11-17): lead 3's remainder, form I (branch
  `r23-objects-i`, `444d2e5`; master fast-forwarded to the round's
  record, `d7dfbfd`), is merged by the maintainer's decision over the
  A53's d16 score (-4.39) and one A53 tuning cell,**
  `kw/any_of_multiple_types` invalid's total for the verdict, recorded
  as an approved loss. Because its score is positive in every other
  scored layout of every core (+14.51, +16.94 and +15.43 on Zen 3;
  +15.18 and +22.87 on the A73; +36.19 in f64 on the A53) and under the
  next compiler on each; its own validate time for the verdict is 0.953
  to 0.971 of master's on every core, with every error at master's;
  the A53's d16 score is negative through the total rows alone, where
  master's own pad scores lower still (-29.16) in the same session; 19
  of the 20 cells that are losses by the rule of 2026-11-11 follow the
  build by the pads; and the one that follows the change is a small
  total row whose validation runs master's instructions at master's
  time, its extra time in the instance's parse, as in rounds 18 and 21.
- **Decision (2026-11-17): the two harness drafts of stage 6's harness
  questions (chunked clearing of kept documents; each sample at its own
  stack depth) are measurement-method changes that the goals settle
  (Honest: measured claims), decided in round 24, not questions
  reserved to the maintainer;** each is adopted only if its diagnostic
  confirms the prediction written before it, the losses it names as
  controls stay losses under it, both sides run the same timing code,
  the old and new goal tables are published side by side where it
  moves the ratios, and the noise and placement files are measured
  again under it before any round is judged with it, because what a
  harness measures decides every later verdict, and a harness change
  not validated against known losses could hide them.
- **Decision (2026-11-17): chunked clearing of kept documents
  (`time_keep` keeping at most a chunk of documents alive) is not
  adopted,** because its diagnostic refuted it (`METRICS.md`, round 24):
  the A53's small total rows' levels that flag cells are between builds
  of one behaviour, persist at every chunk size (86 of the 87 keyword
  total rows beyond 5% between master's build and its pad at K = 0 are
  still beyond it at K = 256), and are instruction-side (first-level
  instruction refills 31 to 43 a unit against 16 to 18); no process sat
  on an upper level within one build. What keeping documents costs the
  A53 (memory refills, about 3 to 5% of a small total row) is not those
  levels, and on the N2, where a clock read is a system call, a chunk
  would have to last about 75 us to keep its clock reads under 0.5%.
- **Decision (2026-11-17): the stack rotation (each sample of a row at
  its own stack depth) is not adopted,** although its diagnostic
  confirmed its effect on round 16's pair (the six keyword verdict
  rows, 6 to 13% apart under the current harness, within 0.7% in f64
  and l64 and within 1.4% in d16 for a second pair of builds), because
  its controls did not stay caught (`METRICS.md`, round 24): round 20's
  form B, a loss of its own code in three tuning cells, is a loss by
  the rule in one of them under the rotation, and round 13's form 8's
  root-level every-error losses (2.4 to 7.5%) fall to 0.5 to 1.5%; and
  because the cause is the rotation's structure, not the offset: with
  every sample fixed at one depth, at each of the 85 depths the loop's
  new context makes master's small every-error rows 2 to 3 ns slower on
  Zen 3 and compresses form B's difference from 6.5% to 3.3%. It does
  not narrow the A/A spread. Master's present build shows no stack
  sensitivity that a shift of one frame reaches, on any core. The noise
  files, the placement files and the baseline stay as they are.
- **Decision (2026-11-18, by the goals): an A/B judgment stops early at
  fixed looks on two tripwires and a futility reading, and nothing of a
  stopped form is timed after it** (`METRICS.md`, "Early stopping of an
  A/B judgment"). The statistic is a validate row's own time as the rule
  of 2026-11-11 reads it (json-schema-check's side, the median over a
  session's processes of each process's median, after over before),
  taken against the slower of master and master's pad and for the faster
  of the change's builds where the session times them, and in a layout
  the smallest of the ratios over that layout's sessions. Total rows are
  never read by a tripwire, a change to the parse included: they are
  judged in full. Before the freeze tuning rows alone are read, after it
  every row. **T1, a gross loss:** a row more than 30% slower in two
  scored layouts of a core, at any look (the first is Zen 3's routine
  sessions in d16 and f64). **T2, a held-out loss in every layout:** after
  the freeze, a held-out row that the guard flags in a scored layout and
  whose own time is more than 7% slower in each of Zen 3's d16, f64
  and l64. **Futility:** a change whose best score against the master
  builds, over each layout's sessions, is in both d16 and f64 of a core
  below the lowest score a build of one behaviour has had against
  another on that core, set and layout in the record (either way
  round); not for a change made for another goal (a proof, a pin move);
  a small positive score is never futile, every gain counting. A
  stopped form is withdrawn or reworked:
  no further session, comparison column or timing for the record; a
  session of it running on the other machine is stopped and set aside;
  a loss on a tuning row may be located by a case-alone timing or a count
  for the rework, and a held-out loss only as the decision of 2026-11-09
  allows. A tuning row's loss stays the maintainer's to weigh, as the
  floor reserves it: a form stopped by T1 on tuning rows alone whose loss
  no rework removes may be brought to the maintainer as a trade-off and
  is then judged in full. A form that passes every look is judged in full
  as before; the tripwires can end a judgment, never pass one. Because
  the gates were written anew each round and forms were timed after they
  had failed; because two scored layouts of one build are not independent
  evidence (a pad moves the functions after it by the same amount in d16
  and f64, so that builds of one behaviour differ by up to 21.7% on a
  validate row in both, and by no more than 5.5% in all three of d16,
  f64 and l64); and because the thresholds clear what 73 pairs of
  builds of one behaviour (rounds 13 to 25, read both ways round) and the
  nine merged forms' rows reach, with an estimated chance of about 1%
  that a change of no own loss is stopped. On rounds 13 to 25 the
  rule stops no merged form and no pair of builds of one behaviour; it
  stops seven forms that failed (round 25's three step-2 forms and round
  15's form 2 at screening, round 13's second form of lead 2a on the A73's
  full sets, round 13's form 8 and round 20's form F at Zen 3's l64 look)
  and would have saved about 4.5 of the 203 machine-hours the rounds
  timed, the rounds having stopped gross failures by hand. Own losses of
  5 to 10% still need the full judgment: in two layouts they lie inside
  what placement reaches. Since the decision of the same day that
  weights the cores, futility reads the weighted score and T2's guard
  flag Zen 3's limit of 5% (below).
- **Decision (2026-11-18, by the rules): round 25's form e (lead 2's
  remainder, part 1: muted schema objects evaluated by the verdict's
  evaluator; branch `r25-muted-e`) is not merged,** because its score
  on the A53 in f64 is negative (-10.20, through the total rows) and
  seven A53 cells follow the change by the pads read as written before
  the judged sessions, three of them held out (`ss/omletrc` valid with
  every error, validate and total; `ss/hammerkit` invalid's total for
  the verdict), and a held-out loss means reject or rework; its gain,
  1.6 to 1.8% with every error on Zen 3 and the A73 and none on the A53,
  does not pay for another full judgment of a rework whose cost on the
  A53 is the design's working set. The verdict-first forms of part 2
  (2a, 2r, 4a) were withdrawn by the gate written before they were
  timed (invalid instances' every-error rows 12 to 24% slower, rows to
  76%, in both layouts and both builds), the case the early-stopping
  rule's T1 now stops. Both are leads (`METRICS.md`, round 25). Read
  again under the weighted cores of the same day (the decision below),
  form e passes and is merged (the decision after it).
- **Decision (2026-11-18, the maintainer): the cores are weighted by how
  close each is to the servers a validator is deployed on, in the score
  and in when a loss blocks a merge** (`AGENTS.md`, "Weighted cores").
  - **The weights:** Zen 3 1, the Cortex-A73 0.25, the Cortex-A53 0.1.
    A core's score in a layout is what it was (over its cells, the micro
    cell pooled, the sum of `log(r)` before minus after, a cell within
    its noise counting as zero); a layout's weighted score is the sum,
    over the cores timed in it, of each core's score times its weight
    (d16 and f64 the three cores, l64 Zen 3 alone).
  - **The merge test:** the weighted score is positive in every scored
    layout (d16, f64, l64). It replaces the reading under which a
    change's score had to be positive in every scored layout of every
    core (the decisions of 2026-11-04 and the standing rule of
    2026-11-11 as the rounds applied them); a core's own score may be
    negative.
  - **The bounds:** a loss blocks a merge only beyond 5% on Zen 3, 10%
    on the A73 and 20% on the A53, in each place a rule named 5% or 3%:
    the floor flags a tuning cell (each micro case's cells one by one)
    worse by more than its core's bound beyond its noise (in place of
    5%, Decision 2026-11-04); the held-out guard flags a held-out cell
    worse by more than the larger of its core's bound and its noise (in
    place of the larger of 3% and the noise, Decisions 2026-11-04 and
    2026-11-09); a flagged cell is a loss only if json-schema-check's
    own time on its row is more than its core's bound slower in two or
    more of the core's scored layouts (in place of 5%, Decision
    2026-11-11); and a loss cell read by the pads timed beside it (the
    standing rule's reading since round 20) follows the change if the
    form's pad is slower than master by more than the bound in every
    scored layout where the cell lost and master's pad within it in all
    of them, and otherwise follows the build. A tuning cell that is a
    loss and follows the change still breaks the floor and needs the
    maintainer's approval; a held-out cell that is one still means
    reject or rework. On Zen 3 only the guard moves, from 3% to 5%.
  - **Unchanged:** the noise (each cell's A/A spread, the N2's
    six-session spreads, and placement noise capped at 10%, Decisions
    2026-11-05, 2026-11-06 and 2026-11-09), the cells and the micro cell,
    the tuning and held-out sets, the protocol and the next compiler's
    column. Only the bound past the noise differs by core.
  - **The next compiler** (`AGENTS.md`, "Before believing a benchmark")
    is read by the same weights, decided by the goals: a change loses
    there if a next-compiler layout's weighted score is negative (n23:
    Zen 3's full sets with the N2's routine sets; n23f: Zen 3's alone),
    because the rule's purpose is the same score under another compiler,
    and an A53 loss the weights outweigh in the scored layouts would
    otherwise block under the nightly alone. A change made for another
    goal, read as round 22's was (Decision 2026-11-16), passes where its
    weighted score is positive or not below the weighted sum of the
    cores' lowest scores of a build of one behaviour.
  - **Early stopping** (the decision of 2026-11-18 above), decided by
    the goals: T1 (a validate row more than 30% slower in two scored
    layouts of a core) stands on every core, above every core's bound,
    so that a stop is still a loss that would block wherever it fires
    (builds of one behaviour reach 21.7%, 15.2% and 9.1% there); T2
    (Zen 3, a held-out row more than 7% slower in each of d16, f64 and
    l64) stands, its guard flag read at Zen 3's limit of 5% or the
    noise, and 7% above Zen 3's bound, so that a stop is a guard loss
    by the rule in every layout. Futility reads the weighted score: in
    both d16 and f64, the weighted sum of the change's best scores below
    the weighted sum of the cores' lowest scores of a build of one
    behaviour on that set and layout, read once every core has its d16
    and f64 sessions; one core's shortfall alone no longer stops a
    change, as the other cores may outweigh it. In the backtest of rounds
    13 to 25 futility never fired, so the change costs no stop it made.
  - **Scope:** json-schema-check's changes, and es-regex's as judged
    here (a move of `es-regex.pin`, Decision 2026-11-16). smalti-json
    keeps equal weights under its own rules, a smalti-json change made
    for this project included, because its goals of portability and
    embedded use weigh every core alike.
  - **The tool:** `bench/src/bin/tables.rs` holds the weights and bounds
    in one place (`CORES`); `tables score` and `tables guard` apply them
    to a session's cells, `tables judge` to an A/B's sessions (the
    weighted scores, the merge test, the flags, the losses by own time
    and, given the pads, their reading), and `--equal` reads by the
    rules before this decision.

  Because a validator is deployed on servers: Zen 3's out-of-order x86
  core is the closest of the three; the A73, an out-of-order ARM core,
  counts a quarter; and the A53, an old in-order core with a 32 KB
  two-way instruction cache, blocked most of the recent gains (round
  25's form e, round 23's form G) by costs that came from its
  instruction cache, and stays in at a tenth as a canary for
  instruction-cache pressure. The bounds widen with a core's distance
  from servers, so that a loss on a distant core blocks only when it is
  large. Rounds judged before are not judged again; forms e and G were
  re-read under the rule (`METRICS.md`, "Weighted cores (2026-11-18)").
- **Decision (2026-11-18, by the rules): round 25's form e is merged
  under the weighted cores** (branch `r25-muted-e-rebased`: the five
  commits of `r25-muted-e` rebased onto `f788a0f`, `8aa2eb9` to
  `84c27fb`, whose `src/` is the judged tip's; master fast-forwarded).
  Because, read again from round 25's judged sessions by `tables
  judge`, its weighted score is positive in every scored layout (+9.32
  in d16, +11.67 in f64, +13.08 in l64) and under the next compiler
  (+17.52 and +9.29, each core positive too); no cell blocks: Zen 3's
  two losses by own time (the held-out `ss/settings.job` valid's
  verdict, the tuning `kw/type_string` invalid's verdict) follow the
  build by the pads and are verdict rows whose code is master's
  instruction for instruction, the A73 has none, and the A53's cells
  that blocked it under the rules before (5.0 to 16.8% slower by own
  time, three of them held out) lie inside its 20%; its build's `.text`
  is byte for byte the judged build's; and the merge's checks pass on
  the tip (`METRICS.md`, "Weighted cores (2026-11-18)"). Its gain is
  1.6 to 1.8% of the every-error validate rows on Zen 3 and the A73; on
  the A53 it gains nothing there and costs those cells, the
  instruction-cache cost the A53's weight and bound now count at their
  share. Round 23's form G, read the same way, would have passed; no
  round is queued for it, because what it held beyond the merged form I
  (the reporting evaluator's muted object passes changed as the
  verdict's) is in form e, which runs muted schema objects on the
  verdict's passes.
- **Decision (2026-11-18, by the goals): a round's freeze conditions
  are read by the weighted cores,** from round 26 on: a tuning row
  slow by own time (in both Zen 3 layouts, or in an N2 sweep and that
  core's routine session, the second build not clearing it) is slow
  beyond its core's bound (5%, 10%, 20%) instead of 5%; the N2 sweeps'
  four-row sums no longer gate on their own, the weighted routine score
  in d16 (Zen 3's session with the N2's, by the weights) gating instead;
  and a row timed alone on Zen 3 stops the freeze only if it is over 5%
  slower in every build of the source in both layouts. Because the
  freeze exists to keep a form that would fail its judgment from being
  judged, and a gate stricter than the merge test (which weights the
  cores, and reads own time over two or more layouts) would stop forms
  the rule keeps. And when a step's rule, written before the step is
  timed, prefers the simpler of two forms and that form then fails the
  freeze, the form that remains is frozen if it passes every gate, the
  step's choice having no viable alternative left (round 26: A3 alone
  failed on the N2, and kf was frozen; `METRICS.md`, round 26).
- **Decision (2026-11-19, by the rules): round 26's form kf (lead 4,
  the verdict's frame; branch `r26-e-kf`, `f99c731`) is not merged,**
  because its weighted score under the next compiler is negative in
  n23f (-0.0246, Zen 3 alone), and a change that loses under the next
  compiler is rejected or reworked unless the maintainer decides
  otherwise (`AGENTS.md`, "Weighted cores" and "Before believing a
  benchmark"). It passes the merge test (+11.48, +5.51 and +9.40 in d16,
  f64 and l64) with no cell that blocks (Zen 3's one loss by own time
  follows the build; the N2's 17 flags are placement), and n23 is
  +4.68. The merge is the maintainer's (open question 25): merged by
  the decision below.
- **Decision (2026-11-19, the maintainer's): round 26's form kf (lead
  4, the verdict's frame; branch `r26-e-kf`, rebased onto master's
  record as `r26-e-kf-rebased`; master fast-forwarded) is merged over
  n23f's weighted score of -0.0246,** recorded as an approved
  next-compiler result. Because its weighted score is positive in every
  scored layout (+11.48, +5.51 and +9.40) and each core's in each of
  its layouts, no cell blocks, and n23 is positive on every core
  (+4.68 weighted); n23f's -0.0246 is a zero by every measure of its
  noise the round has (builds of one behaviour scored -5.93 to +4.27
  against each other in the same sessions, master's pad -5.93 against
  master in n23f itself), and kf's own validate time there is level or
  faster on every group (SchemaStore's verdict 1.003 and 0.982, the
  keyword cases' 0.940, every error 0.990 to 0.999): not the
  register-allocation luck the next-compiler rule exists to catch. The
  rebased build is byte for byte the judged build in d16 and f64, and
  the merge's checks pass on it (`METRICS.md`, round 26).
- **Decision (2026-11-19, by the rules): round 28's form a (`required`
  counted first; `r28-a-count`, `4ebe32c`) is merged, and its form b
  (the in-place applicators run late; `r28-b-late`) is withdrawn.**
  Form a's weighted score is positive in every scored layout (+26.44,
  +17.54 and +14.17 in d16, f64 and l64), no cell blocks (Zen 3's nine
  losses by own time each follow the build by the pads; the A73's 18
  flags are placement, the A53 has none), and the next compiler's
  weighted scores are not negative (+12.46, +3.29); the tip's `.text`
  is the judged build's. Form b led the screening's scores but two of
  its rows timed alone were over 5% slower than master's in every build
  in both layouts, which the freeze written before the round does not
  allow; its loss on the valid one is the late order's call, which is
  the form's design (`METRICS.md`, round 28).
- **Decision (2026-11-19, by the goals): a round whose gain lies in
  cases the routine subsample does not hold screens on a list of its
  own,** the routine tuning subsample with those cases added (round 28:
  the 53 SchemaStore tuning invalid cases outside it, 222 cases) and the
  routine held-out list, because a screening must be able to see the
  change it judges, and the routine subsample held 16 of round 28's 69
  invalid cases and none of the large gains. Its sessions are compared
  only with sessions of the same list; tuning cases only are read, and
  the judged sessions stay the full sets. A harness matter, not
  reserved.
- **Decision (2026-11-19, by the rules): round 27's forms (lead 2's
  remainder, a verdict first that records where it failed; branches
  `r27-kf-a` to `r27-kf-e`) are withdrawn, none frozen or judged.**
  Forms a and b were stopped at the first look by T1 (three small
  invalid SchemaStore instances with every error 32 to 50% slower in
  both Zen 3 layouts) and by the round's gate on invalid instances;
  forms c and e, which check a child first only for a large enough
  instance, by that gate in both layouts (SchemaStore's invalid group
  1.001 and 1.006 for c, 1.051 and 1.053 for e, master's pad within
  0.2%); form d by its located cost (its count repeated at every level,
  small valid instances 27 to 37% slower). Because the gate was written
  before any form was timed and says a failing form is reworked if its
  cause is located and removable, else withdrawn, and each rework that
  removed the loss on small invalid instances removed the gain on small
  valid ones with it (`METRICS.md`, round 27). Form a, whose routine
  scores were positive (+15.98, +14.81), is not brought to the
  maintainer as a trade-off between valid and invalid instances: the
  held-out set's small invalid instances would carry the same losses,
  and a held-out loss means reject or rework (`AGENTS.md`, "How a change
  is judged"; round 25's gate read the same case so).
- **Decision (2026-11-19, the maintainer's): the type change of two
  `pub` fields of `schema::Keywords` that round 29 makes is not an API
  change** (`pattern_properties` and `pattern` name a place in the
  compile's table of patterns instead of holding a compiled pattern),
  and the compile's tree (`schema::Keywords`, `Node`, `Pattern`,
  `DynRef`, `Resource`, `Loc`) becomes crate-private in stage 9's review
  of the public API. Because no public function takes or returns those
  types, so nothing a caller can call consumes them, and the crate is
  not published.
- **Decision (2026-11-19, by the goals): a change made for compile time
  alone, whose timed paths run master's instructions, is judged as
  round 22's change was** (the decision of 2026-11-16 below). It passes
  if, in every scored layout (d16, f64, l64), its weighted score is not
  below the lowest weighted score that builds of the same code have
  against each other in the same sessions (master's pad against master
  and the change's pad against the change, either way round); no cell
  blocks under the weighted bounds (the decision of 2026-11-18); and a
  compile session timed before any scored session shows the gain the
  change is for (round 29: the schema it targets under 0.8 of master's
  compile time, and the schemas that repeat a pattern faster than
  master by more than master's second build moves). Its next compiler
  is not timed when the evaluators and the timing path are master's
  instruction for instruction in every layout on both architectures,
  `AGENTS.md` asking for it for the hot paths and the parse. Because
  compilation is timed and reported but not scored, so such a change
  can score only a draw of placement: a strict reading (positive in
  every scored layout) would pass a change of no effect about one time
  in eight and fail a real one as often, while the null spread catches
  what the score is for, a loss on the scored rows, and the gain is
  read where it lies.
- **Decision (2026-11-19, by the rules): round 29's change (each
  distinct pattern compiled once; `r29-pattern-once`, `a06c7aa`) is
  merged.** Because its compile session passed the gain gate written
  before it was timed (`utcm-monitor` 0.605 of master's compile time,
  the schemas that repeat a source 0.945 and 0.937 against master's
  second build's 1.000 and 1.001); its weighted scores (+1.46, +4.64
  and -0.95 in d16, f64 and l64, Zen 3 and the A73) are above the lowest
  weighted score of the same sessions' pads against their bases (-3.74,
  -4.04, -6.63), as the decision above reads such a change; no cell
  blocks (Zen 3's one loss by own time, a held-out total row, follows
  the build by the pads; the A73's eight flags are placement); no
  tripwire fired; its evaluators and the timing path are master's
  instruction for instruction on both architectures; and the tip's
  `.text` is the judged build's (`METRICS.md`, round 29). It is the
  first round judged without the A53 (the maintainer's rule of the
  same day).
- **Decision (2026-11-19, the maintainer's): the Cortex-A53 is dropped
  from json-schema-check's rounds, from round 29 on** (`AGENTS.md`,
  "Weighted cores"; `METRICS.md`, "The A53 dropped from rounds
  (2026-11-19)"). It amends the decision of 2026-11-18 that weights the
  cores.
  - **In a round** the A53 weighs 0 and has no bound: no floor, guard or
    own-time reading is made on it, and nothing of a round is timed on
    it (no refill sweep, routine session, screening, freeze or judged
    session). A layout's weighted score is Zen 3's with the A73's at
    0.25 in d16 and f64 and Zen 3's alone in l64; the next compiler's
    n23 is Zen 3's full sets with the A73's routine sets; futility reads
    the weighted score once Zen 3 and the A73 have their d16 and f64
    sessions; the freeze conditions of 2026-11-18 read the A73 where
    they read the N2's sweeps and sessions, and the weighted routine
    score in d16 is Zen 3's with the A73's.
  - **Unchanged:** Zen 3 (weight 1, bound 5%) and the A73 (0.25, 10%),
    the noise and placement noise, T1 and T2, and every other rule of
    the decision of 2026-11-18.
  - **In goal tables** the A53 stays, an unscored column reported beside
    the table as stage 5 took it (its cells, its A/A noise, its distance
    to parity), and its noise, placement and baseline files stay in
    `bench/`.
  - **The tool:** `CORES` in `bench/src/bin/tables.rs` gives the A53
    weight 0 and no bound; `tables score`, `tables guard` and `tables
    judge` ignore a session of it with an `# ignored:` line, so a
    round's scripts may still list it; `--with-a53` reads by the weights
    and bounds of 2026-11-18, which judged rounds 26 to 28, and
    `--equal` by the rules before them, as it did.
  - **Scope:** json-schema-check's rounds and es-regex's as judged here
    (a move of `es-regex.pin`). smalti-json keeps its own rules and its
    A53, a smalti-json change made for this project included.
  - **Superseded,** where they name the A53: its weight of 0.1 and bound
    of 20% (the decision of 2026-11-18), "the three cores" of d16 and
    f64, the N2's routine sets of n23 read as both its cores, futility's
    "every core", the A53's sweeps and routine sessions in the freeze
    conditions (Decision 2026-11-18, the freeze conditions), and stage
    6's "on both machines" read as three cores.

  Because in the rounds judged under the weighted cores (26 to 28) the
  A53 changed no decision. In the judged sessions it flagged 9 cells in
  round 26 and none in round 28, all placement, none a loss by own time,
  none blocking; the one freeze its bound failed (round 26's A3,
  `kw/multiple_of_number`) the A73 failed as well; and in round 27 every
  form was stopped by what Zen 3 showed (T1 or the round's gate on
  invalid instances, or form d's located cost, which Zen 3's session
  showed as the N2's sweeps did), the A53 timing only refill sweeps. Its
  share of the weighted score was 0.03 to 1.88 points, 3% of d16's in
  both rounds but 23% and 11% of f64's, and without it every weighted
  score keeps its sign (round 26: +11.15, +4.23 and +9.40 in d16, f64
  and l64, n23 +4.54; round 28: +25.68, +15.66, +14.17, n23 +12.50).
  And it took about half the N2's timed hours: a full-set session took
  1 h 34 min on the A53 against 1 h 20 to 1 h 21 min on the A73 in
  rounds 26 and 28, its sessions 4 h 39 min of the N2's 9 h 25 min in
  round 26 (on `f4ec320`) and 4 h 14 min of 8 h 10 min in round 28, its
  refill sweeps beside them, and in round 29 2 h 48 min of about 6 h.
  The N2 is the longest machine of every round that reaches a judgment
  (rounds 26, 28 and 29: 9 h 25 min, 8 h 10 min and about 6 h timed,
  Zen 3 4 h 50 min, 4 h 45 min and 3 h 28 min); without the A53 its
  judged sessions of rounds 26 and 28 take about 3 h 8 min, within Zen
  3's 3 h 33 min. The
  instruction-cache canary the A53 was kept for is left to the A73's
  10% bound and to each round's code-size note (each form's `.text`
  and the sizes of the functions it changes). What is given up is
  per-round evidence on an in-order core with a 32 KB two-way
  instruction cache: on the same binaries the A73 refills its
  instruction cache a ninth to a tenth as often (rounds 26 and 27), so
  a form's instruction-cache cost shows there later and smaller; the
  goal tables keep the A53's evidence. Rounds judged before are not
  judged again. Round 29 is the rule's first application (the decision
  above; `METRICS.md`, round 29).
- **Decision (2026-11-19, the maintainer's): no smalti-json accessor
  of a value's subtree size for round 27's lead, and no round of that
  lead now** (open question 26; `FINDINGS.md`, 10). The accessor would
  cost nothing at run time, but the one change it serves would most
  likely not be kept: by round 27's measurements a gate read through it
  gives a third to half of the verdict first's gain on one group of
  every-error rows (SchemaStore's valid instances at 0.91 to 0.93 of
  master's validate time on Zen 3), while the large invalid instances
  stay 5 to 10% slower, past Zen 3's 5% bound, which the floor would
  block or bring back as a floor break; and a public API is kept once
  smalti-json is published, so it is added for a use that ships. The
  lead stays recorded; the accessor is worth adding if another use
  needs it.
- **Decision (2026-11-20, by the rules): round 30's form d (the late
  order made by the lowering, the reporting evaluator on twins;
  `r30-d-lower`, `accb257`) is not merged,** because a held-out cell is
  a loss: `ss/aspire-8.0` valid's verdict is 6.8, 8.4 and 7.5% slower
  by own time in d16, f64 and l64 (every error 5.5, 6.7 and 4.7%), in
  both builds of the form and under both compilers, master's pad level,
  which the held-out guard answers with reject or rework. Its weighted
  score was positive in every scored layout (+4.81, +8.88, +10.26) and
  not negative under the next compiler. The lead is closed: a rework
  would have to tell the subschemas where the order gains from those
  where it loses on the tuning set, which holds no case of the loss, and
  aiming one at the held-out schema is what the guard forbids
  (`METRICS.md`, round 30).
- **Decision (2026-11-20, by the goals): the stack a change may need,**
  read in the harness's profile (fat LTO, one codegen unit,
  `panic = "abort"`) on a probe of deep schemas in the four modes of
  `Options` and the verdict: no mode of a form may need more stack at
  the depth bound than master's deepest mode on the same schema, and
  the verdict's need must be master's (round 28's reading, written down),
  because the depth bound makes the stack a validation needs a fixed
  property of the code, which a change should not raise unseen; the
  command line (512 MiB) and the suite (256 MiB) run validation on large
  stacks, and master's every-error modes already need more than a
  default 2 MiB thread at the bound. Round 30's form c was withdrawn by
  it (+64 KiB at the bound in every reporting mode of its moved
  schemas).
- **Decision (2026-11-20, by the rules): round 32's form as (the
  instance's type matched once in the verdict's frame and in `scalar`,
  the dynamic scope out of the verdict's frame; `r32-as-scalar`,
  `b29ce3e`, on master as `r32-as-merge`, the same trees) is merged** by
  fast-forward. Because its weighted score is positive in every scored
  layout (+16.13, +8.93 and +16.28 in d16, f64 and l64) and not negative
  under the next compiler (+19.85, +12.51); no cell blocks (Zen 3's two
  losses by own time, the held-out `ss/changepacks` valid's total for
  the verdict and the tuning `err/unevaluated_items` verdict, follow the
  build by the pads; the A73's 13 flags are placement); no tripwire
  fired; the merge's checks, the dump of every error, the differential
  and the stack bar pass; and the tip's `.text` is the judged build's
  (`METRICS.md`, round 32).
- **Decision (2026-11-20, by the goals): a tuning row the A73's
  screening session flags past its 10% bound for both builds of a form
  is timed alone there** (five processes a build, master, both builds
  and master's pad), as Zen 3's rows are, and clears the freeze's
  condition (3) if it is within the bound timed alone; because with the
  A53 out of the rounds no refill sweep runs on the N2, and the A73's
  small total rows have two levels that a session can draw for every
  build (round 30: three keyword total rows 11 to 16% slower in the
  session for both builds and master's pad, within 1% timed alone).
- **Decision (2026-11-20, by the goals): round 33's lead, the verdict's
  evaluator built without its four empty report vectors, is not built
  or timed,** and a lead is sized against the null spread of a judged
  session before a form of it is built. Because its ceiling from round
  31's profile (the whole time sampled on the vectors' stores taken
  off) is weighted +1.99 on the validate cells (Zen 3 +1.76, the A73
  +0.93; the micro cell, into which the score pools the keyword cases
  that pay most of it, +0.02), less than the spread of what builds of
  one behaviour scored against each other in round 32's judged
  sessions in every scored layout (weighted -2.58 to +1.17 in d16,
  -4.95 to +4.17 in f64, -6.71 to +6.02 in l64), and +0.93 from the
  cells where its share is over 2%, inside all three; a judged score is
  the change's own plus a draw of placement of that width, so that its
  judgment would be decided by the draw and its sessions (about eight
  machine-hours a judged round) would measure no gain the rules can
  read; and round 26's A3, with a larger gain on the keyword cases (5
  to 6% on Zen 3, against this lead's ceiling of 3.5%), screened inside
  its pad's spread and failed its freeze by a draw of its aarch64 build
  (`METRICS.md`, round 33).
- **Decision (2026-11-21, by the rules): round 34's form b (the reporting
  frame deciding a leading `type` with its section by one match, and
  `scalar_kept` checking its ops before it reports; `r34-b-kept`,
  `43bd44a`, on `r34-a-frame`, `74826ee`) is not merged, and its
  judgment stopped after Zen 3's l64 session.** Because the
  early-stopping rule's T2 fired at that look: the held-out
  `ss/urai-ecma`'s invalid instances with every error, flagged by the
  guard in d16, f64 and l64, are 1.097, 1.077 and 1.108 slower for the
  faster of the form's builds over the slower of master's (the form
  1.128, 1.088 and 1.118 by own time), more than 7% in each, so that
  nothing of the form was timed after it (Zen 3's n23 and n23f); and
  because four cells are losses that follow the change by the pads (that
  held-out cell, reject or rework; the tuning `ss/jscsrc` valid with
  every error, validate and total, and `ss/odgs-ontology-graph` invalid's
  verdict total, the floor), although the weighted score is positive in
  every scored layout (+15.05, +5.48 and +17.02) (`METRICS.md`, round
  34).
- **Decision (2026-11-21, by the rules): round 35's form c (round 34's
  form b with the reporting frame taking `lead_typed`'s match only where
  a subschema has a leading `type`, and `scalar_report` reporting a
  failing `pattern` or pair of equal items from what the check found;
  `r35-c-fail`, `0599df2`, on master with round 34's two commits) is not
  merged.** Because one tuning cell is a loss that follows the change by
  the pads: `kw/pattern_properties`' invalid instance with every error,
  1.060 and 1.078 slower by own time in Zen 3's f64 and l64 (1.020 in
  d16), the form's pad 1.052 and 1.062 there and master's 0.995 and
  0.981, which breaks the floor and needs the maintainer's approval
  (open question 28); although its weighted score is positive in every
  scored layout (+21.12, +17.33 and +13.53) and under the next compiler
  (+14.15, +12.98), no tripwire fired, no held-out cell is a loss (round
  34's `ss/urai-ecma` is flagged in no layout), the other five losses by
  own time follow the build, and the checks, the differential and the
  stack bar pass (`METRICS.md`, round 35).
- **Decision (2026-11-21, by the goals): a judged session in which a
  pad's own-time spread against its base has a 90th percentile over 5%
  is timed again once, the same binaries and protocol, and the second
  session is the one read,** both recorded. Because round 34's form's pad
  drew a process state on Zen 3 that its environment and not its code
  decides (p90 11.7% against 1.9 to 3.3% for every other pad of the
  round), and a pad in such a state reads every loss cell of its layout
  as following the change or the build by that state; the pads of rounds
  32 to 35 otherwise lie at 1.6 to 3.4%. Round 35's pads were 1.6 to
  3.2%, and nothing was timed again; round 36's 1.7 to 3.5%, nothing
  timed again; round 42's 1.7 to 3.2%, nothing timed again.
- **Decision (2026-11-21, by the rules): round 35's form d (on form c, a
  subschema of assertions alone that fails at its last op for the
  instance's type reported by `scalar_report_last`, with no loop;
  `r35-d-last`, `89f7efc`, on form c `0599df2` and round 34's two
  commits; on master as `r36-d-merge`, the same trees) is merged** by
  fast-forward. Because its weighted score is positive in every scored
  layout (+15.71, +13.89 and +12.01 in d16, f64 and l64) and under the
  next compiler (+11.11, +19.11); no cell blocks (Zen 3's one loss by own
  time, the tuning `ss/codecov` invalid's verdict, follows the build by
  the pads; the A73's 22 flags are placement); no tripwire fired; no
  held-out cell is a loss; round 35's blocking cell runs at master's own
  time (1.001, 0.992 and 1.008 in d16, f64 and l64); the merge's checks,
  the dump of every error, the differential and the stack bar pass; and
  the tip's builds are byte for byte the judged ones (`METRICS.md`, round
  36). Open question 28 (form c over that cell) is moot: no floor break
  is merged.
- **Decision (2026-11-21, by the goals): in a screening's step from one
  form to the next, a row the step's row condition flags is not read as
  the later form's loss where its code is the same in both forms
  instruction for instruction and the later form runs it within its
  core's bound of master's own time alone,** because the step asks
  whether the later form loses by its own code against the earlier one,
  and such a row measures where the earlier form's build placed code
  both share; the judged sessions read every cell against master and its
  pads. Round 36's one such row: `ss/winutil-applications` invalid's
  verdict, which form c's build runs 6 to 9% under master's own time
  alone and form d at it (`METRICS.md`, round 36).
- **Decision (2026-11-24, by the goals): a lead's estimate is set against
  the null spread of a judged session (Decision 2026-11-20) as `tables
  score` reads a change: the estimate's per-case shares are given to the
  later build of each null pair of the latest judged round (every tuning
  cell's `r` moved by its share, a total cell's by its share of the
  row's own time), the pairs are scored by `tables score`, and the lead
  clears the null spread in a layout if its mean increment over the
  pairs' nulls is above the largest magnitude a null took there.** A
  ceiling stays an upper bound, and a form's counted instructions may
  stand in for the profile's shares. Because a cell counts in the score
  only past its noise, and in a judged session the draw alone carries
  115 to 433 of the 1,294 tuning cells past it (round 36's null pairs),
  so that a change moving many cells by less than their noise still
  moves which of them count: read cell by cell, a cell counted only
  where the lead's expected move exceeds its noise, round 37's two
  candidates together were worth +1.37 weighted in d16, under the null,
  while given to the pairs they scored +6.13 over the nulls (+4.83 at
  least), and form c, judged, scored +17.60 there. Round 33's lead, read
  this way, stays under the null in every layout (+1.69, +1.38 and
  +1.29), and its decision stands (`METRICS.md`, round 37).
- **Decision (2026-11-24, by the rules): round 37's form c (the verdict's
  frame makes `op`'s choice in its loop, its counts left to `op`, and
  `scalar` sends strings to `string_op`; `r37-c-counts`, `a1767cf`, on
  form b `e5e31f3` and form a `7caca29`) is not merged.** Because its
  weighted score is negative in l64 (-0.50, Zen 3's alone, the session
  complete and its pads without a draw), and a held-out cell is a loss
  that follows the change: `ss/vsconfig` valid's verdict 1.039, 1.066
  and 1.060 slower by own time in d16, f64 and l64 (1.062 and 1.070
  under the next compiler), the form's pad 1.063 where it lost and
  master's within the bound, which the held-out guard answers with
  reject or rework; although its weighted score is positive in d16 and
  f64 (+17.60, +12.18) and under the next compiler (+11.26, +9.66), no
  tripwire fired, the other five losses by own time follow the build,
  and the checks, the differential and the stack bar pass. Form b (`op`'s
  match in the frame's loop with the counts decided there) was refused
  by the stack bar (Decision 2026-11-20) and not timed (`METRICS.md`,
  round 37).
- **Decision (2026-11-24, by the rules): round 39's form d (on round 37's
  form c, the verdict's `small` deciding a subschema that is `{"type":
  "string"}` and one string op; `r39-d-lone`, `a51bf31`) is not frozen
  and not judged,** because its step over form c, a condition of its
  freeze written before anything was timed (each of its builds faster
  than form c on SchemaStore's verdict tuning rows, valid and invalid,
  by more than master's pad moved, in each of Zen 3's d16 and f64),
  failed in d16 (0.996 and 0.989, its second build 1.001 and 0.997,
  against the pad's 0.991 and 0.989), although it held in f64 and on
  the A73, the loss's shape is gone from the synthetic cases (0.70 to
  0.90 of master's time, form c 1.03 to 1.08 on the string arrays), its
  screening scores against master are positive in both layouts and on
  the A73, and the checks, the differential and the stack bar pass. The
  form's sizing rested on that step: on round 37's judged null pairs
  neither form c's count (+4.30 in l64) nor that of form c without form
  a's part (+3.52, not built) clears l64's null (5.09), and form d's
  (+11.42) does through its counted step over form c (+6.59)
  (`METRICS.md`, round 39).
- **Decision (2026-11-24, by the goals): a lead whose form is built and
  has been screened is sized on the judged null pairs (Decision
  2026-11-24) with the shares its screenings measured, its instruction
  count read beside them,** because a measured share is what a count
  and a profile stand in for, and a count can miss what a change moves:
  round 40's change removes 0.2% of the verdict's instructions and
  moves its frames; by its count it was +1.93, +1.94 and +1.10 over the
  nulls, by its measured shares +13.84, +6.04 and +6.26, and it was
  judged +13.13, +2.76 and +0.15. A screening's shares carry its draws
  (round 38's f64 gain of the change was master's binary drawing slow),
  so that they stay an estimate (`METRICS.md`, round 40).
- **Decision (2026-11-24, by the rules): round 40's change (the integer
  test of `type` called out of line, open question 27's step 1;
  `r40-int`, `3e445ee`) is not merged,** because one tuning cell is a
  loss that follows the change by the pads: `kw/contains`' valid
  instance with every error, 1.060, 1.066 and 1.076 slower by own time
  in Zen 3's d16, f64 and l64, the change's pad 1.058, 1.067 and 1.073
  and master's 0.991 to 1.009, which breaks the floor and needs the
  maintainer's approval (open question 29); although its weighted score
  is positive in every scored layout (+13.13, +2.76 and +0.15) and under
  the next compiler (+3.97, +2.47), no tripwire fired, no held-out cell
  is a loss of the change, the other three losses by own time follow the
  build, and the checks, the differential and the stack bar pass
  (`METRICS.md`, round 40).
- **Decision (2026-11-24, by the rules): round 41's form d (round 39's
  form d made again on master; `r41-d-lone`, `73b52b7`) is not frozen
  and not judged,** because one A73 tuning row timed alone is more than
  the A73's bound slower than master for both of its builds
  (`err/unevaluated_items`' verdict, 1.104 and 1.109; master's pad
  0.997), which a condition of its freeze written before anything was
  timed excludes; although its sizing cleared the nulls of round 40's
  judged sessions in every scored layout (+17.67, +13.24 and +12.74
  against 3.10, 5.50 and 1.88), its screening scores against master are
  positive in both of Zen 3's layouts and on the A73 (weighted +5.62 and
  +4.24 in d16), no Zen 3 row is past its bound in both layouts, no
  tripwire fired, and the checks, the code read, the differential and
  the stack bar pass (`METRICS.md`, round 41).
- **Decision (2026-11-24, by the goals): from round 42 on, a tuning row
  that the A73's screening flags for every build of a form is timed
  alone in the A73's d16 and f64, and holds the form's freeze back only
  if it is more than the A73's bound slower than master there in both
  layouts,** because Zen 3's freeze condition already reads both of its
  layouts, the floor counts a loss only in two scored layouts of a core
  (Decision 2026-11-11), and the same rules hold on every machine unless
  a reason says otherwise, while the A73's screening is timed in d16
  alone: read in d16 alone, a row that one layout's placement moves
  held back a form whose judged sessions could not have counted it as a
  loss. Round 41's `err/unevaluated_items` verdict is such a row: form
  d's d16 builds and its pad 6 to 11% slower than master alone, its f64
  build at master's pad (1.040 against 1.038), level under the next
  compiler (`METRICS.md`, round 41). Round 41's verdict stands under the
  condition it was written with.
- **Decision (2026-11-24, the maintainer's, open question 27): no
  document-access API is added to smalti-json now; the work goes in
  three steps.** First, the integer test of `type` called out of line
  (branch `q27-int`, `ad4fb61`, a change of json-schema-check alone) is
  judged as an ordinary round. Second, smalti-json's member iterator
  alone (`Value::members()` without `Value::type_index()`; branch
  `q27-access`) is measured again on top of it. Third, the member
  iterator is proposed as a smalti-json API only if it then clears the
  noise. Because the type index made this caller slower, the member
  iterator's own gain was small and at the edge of the screenings'
  noise, a public API is kept once smalti-json is published, and a
  quarter to more than half of the measured gain came from the integer
  test, which needs no API (`METRICS.md`, round 38).
- **Decision (2026-11-25, by the rules): round 41's form d (round 39's
  form d made again on master: the verdict's frame makes each op's
  choice in its loops, its counts left to `op`, `scalar` sends strings
  to `string_op`, and `small` decides a subschema that is `{"type":
  "string"}` and one string op; `r41-d-lone`, `73b52b7`, on `170c7f8`,
  `7e15402` and `ceae434`; on master as `r42-d-merge`, the same trees) is
  merged** by fast-forward. Because its weighted score is positive in
  every scored layout (+32.01, +17.87 and +12.44 in d16, f64 and l64, far
  outside the same sessions' nulls) and under the next compiler (+14.30,
  +19.65); no flagged cell is a loss (all 101 are placement: none is past
  its core's bound by own time in two scored layouts); no tripwire
  fired; no held-out cell is a loss, and round 37's held-out loss,
  `ss/vsconfig` valid's verdict, runs at 0.70 to 0.76 of master's
  validate time; its freeze held under the decision of 2026-11-24
  (`err/unevaluated_items`' verdict past the A73's bound in d16 alone);
  the merge's checks, the dump of every error, the differential and the
  stack bar pass; and the tip's builds are byte for byte the judged ones
  (`METRICS.md`, round 42).
- **Decision (2026-11-25, the maintainer's, open question 29): round
  40's change (the integer test of `type` called out of line; `r40-int`,
  `3e445ee`) is approved over its one tuning cell, `kw/contains`' valid
  instance with every error, as a recorded loss up to the size round 40
  measured (6.0, 6.6 and 7.6% slower by own time in Zen 3's d16, f64 and
  l64), and is to be merged.** Because the loss is 2 ns in code that
  runs no integer test, it shows under one compiler on one core and only
  inside the whole set's process (timed alone the change runs the case
  at master's time), and the change passes every other rule (`METRICS.md`,
  round 40). Its scope: on a master unchanged since round 40 the change
  would be made again on master with the same tree and its builds checked
  byte for byte against round 40's judged ones; round 42 moved master
  (form d merged, above), so the change is made again on the new master
  and judged in a round of its own, round 43, under the merge's rules,
  this cell approved up to the size round 40 recorded.
- **Decision (2026-11-25, by the rules): round 40's change made again on
  master `f3121c3` (the integer test of `type` called out of line;
  `r43-int`, `88d7021`) is not frozen and not judged, and so not
  merged,** because its screening scores against master are negative in
  both of Zen 3's layouts (-2.95 and -1.75 in d16, below the same
  session's nulls, -1.52 to +0.91; -0.23 and -1.33 in f64, nulls -0.43 to
  +0.38), which fails a gate written before timing (judged only if both
  builds' scores lie above the same session's nulls in Zen 3's d16 or in
  its f64) and the usual freeze conditions (Zen 3's scores positive in
  both layouts; the weighted d16 positive: -2.91 and -1.63); although
  its sizing on round 42's null pairs cleared in f64 (+2.59 against
  2.57), the merge's checks, the dump of every error and the code read
  pass, and it takes on the new master the frames and the instructions
  it took on the old one (`METRICS.md`, round 43). The maintainer's
  approval of 2026-11-25 is left unused (open question 30).
- **Decision (2026-11-25, by the rules): open question 27's step 2,
  smalti-json's member iterator alone made again on master `59daf7d`
  (`r44-mem`, `ed96fda`, on smalti-json's branch `q27-access`), is not
  frozen and not judged,** because its screening scores against master
  lie inside the same sessions' nulls in both of Zen 3's layouts (-0.91
  and -2.02 in d16, nulls -1.83 to +1.74; +0.43 and -0.24 in f64, nulls
  -0.82 to +0.46), which fails a gate written before timing (judged only
  if both builds' scores lie above the same session's nulls in Zen 3's
  d16 or in its f64), and fails the freeze conditions: Zen 3's scores
  positive in both layouts, the weighted d16 positive (-0.82 and -1.85),
  and the stack bar (Decision 2026-11-20), the verdict needing 32 KiB more
  than master at the depth bound on five of the probe's schemas
  (`object_quick`'s frame 16 bytes larger on x86-64); although its sizing
  on round 42's null pairs cleared in f64 and l64 (+8.92 and +3.03), its
  verdict on SchemaStore runs 1.7 to 2.3% faster on Zen 3 and 1 to 2% on
  the A73, the merge's checks, the dump of every error and the
  differential pass. **Its form b** (the iterator in the verdict's passes
  alone; `r44-mem-b`, `6f67bdf`), sized from that screening and clearing
  in f64 and l64, **is not screened,** because its verdict functions are
  form a's instruction for instruction, the larger frame with them, so
  that it fails the stack bar as built (`METRICS.md`, round 44).
- **Decision (2026-11-25, by the rules): round 44's form c (the member
  iterator in the verdict's passes alone, `object_quick` choosing its
  loop once an object by whether it has `patternProperties`;
  `r44-mem-c`, `afce5ed`, on smalti-json's branch `q27-access`), judged
  on the full sets, does not clear the noise by the rule written before
  timing, and so the iterator is not proposed as an API** (the decision of
  2026-11-24, step 3), because five held-out cells are losses that follow
  the change (the invalid instances' verdict of
  `abc-clinical-demand-forecast` 5.3.0 and `abc-inventory-module-data`
  1.0.0, 2.0.0, 5.1.0 and 5.2.0, 6 to 9.6% slower by own time in every
  scored layout, form c's pad as slow and master's at master's time),
  which the held-out guard answers with reject or rework, nine tuning
  cells follow it likewise, and d16's weighted score lies inside the same
  sessions' nulls (+7.88 against 8.05); although its weighted score is
  positive in every scored layout (+7.88, +13.08 and +5.48) and under the
  next compiler (+14.72, +16.19), no tripwire fired, SchemaStore's valid
  instances' verdict runs 2.1 to 3.4% faster on both cores, every error
  level to 0.9% faster, and the checks, the differential and the stack
  bar pass (`METRICS.md`, round 44). It is a measurement: nothing that
  depends on smalti-json's branch is merged in any case.
- **Decision (2026-11-25, by the rules): round 45's forms are not frozen
  and not judged.** Form a (`c9c825b`) and form e (`c550399`) because the
  stack bar refuses them (form a's reporting `object_in_order` 16 bytes
  deeper, form e's narrow passes 0x108 and 0x218 against master's 0xd8 and
  0x1d8); forms b (`d1a02a0`) and c (`d51e264`) because rows timed alone
  are more than 5% slower than master for both of their builds in both of
  Zen 3's layouts (`ss/jest` invalid's verdict 7 to 10%; for form b
  `kw/not` valid's verdict 10%), a freeze condition written before
  timing; form f (`948cbce`) because one row timed alone,
  `kw/additional_properties_and_pattern_properties` invalid's total
  verdict, is 6.2 and 6.3% slower in d16 and 7.2 and 6.0% in f64, which the
  same condition refuses by its letter; although form f's screening scores
  lie above the same sessions' nulls in both of Zen 3's layouts (+2.01 and
  +1.04 against 0.98; +3.15 and +3.10 against 0.25) and on the A73, its
  weighted d16 is positive, the A73's rows alone are within 3.2% of
  master's in both layouts, and its checks, code read on both
  architectures, differential and stack bar pass (`METRICS.md`, round 45).
- **Decision (2026-11-25, by the goals): from round 46 on, a Zen 3 row
  timed alone holds a form's freeze back only if, in a layout where both
  of the form's builds are more than the bound slower than master, master's
  pad, timed alone with them, is within the bound;** because the judged
  sessions count a flagged cell's loss as the change's only where the
  baseline's pad is within the bound, and a loss master's own pad shares
  follows the build (Decision 2026-11-11, "Placement"), while the freeze
  condition, read without the pad, held back a form whose judged sessions
  could not have counted that row: round 45's form f, its one row's total
  verdict at 1.062 to 1.072 of master's, master's pad at 1.053 and 1.056,
  the row's validate time level (the parse's placement). The same reading
  as the decision of 2026-11-24 gives the A73's rows. Round 45's verdict
  stands under the condition it was written with; as round 42 froze round
  41's form from its measurements, round 46 may freeze form f from round
  45's.
- **Decision (2026-11-25, by the rules): round 45's form f (an object's
  seen slots in one word, every member decided without the spec's flags,
  each object pass chosen by a function that saves no register;
  `r45-seen-f`, `948cbce`; on master as `r46-f-merge`, `592054e`, the same
  trees), frozen from round 45's measurements and judged on the full sets,
  is not merged,** because one tuning cell is a loss that follows the
  change by the pads: `kw/multiple_of_integer`'s valid instance, its
  verdict 6.6, 4.8 and 5.1% slower by own time in Zen 3's d16, f64 and l64,
  the form's pad 1.064, 1.048 and 1.052 and master's 0.999 to 1.006, which
  breaks the floor and needs the maintainer's approval (open question 31);
  although its weighted score is positive in every scored layout (+6.04,
  +19.74 and +11.76) and under the next compiler (+16.10, +17.25), no
  tripwire fired, no held-out cell is a loss of the change (round 44's
  held-out loss runs at 0.88 to 0.92 of master's time), the other three
  losses by own time follow the build, its freeze held under the decision
  of 2026-11-25, and the checks, the code read, the differential, the
  stack bar and the merge's checks on its tip pass (`METRICS.md`, round
  46).
- **Decision (2026-11-25, the maintainer's, open question 31): round 45's
  form f (`r45-seen-f`, `948cbce`) is approved over its one tuning cell,
  `kw/multiple_of_integer`'s valid instance's verdict, as a recorded loss up
  to the size round 46 measured (6.6, 4.8 and 5.1% slower by own time in
  Zen 3's d16, f64 and l64), and is merged.** Because the loss is 1.2 ns on
  one keyword case that runs none of the code the change touches and
  executes master's instructions, on one core under one compiler (level
  under the next compiler and on the A73), while the change passes every
  other rule with a broad gain on both cores (weighted +6.04, +19.74 and
  +11.76; SchemaStore's verdict 1.4 to 4.7% faster on Zen 3) and removes the
  small-object cost that held round 44's form back, and a rework aimed at
  one case's placement could not be shown beforehand to remove it. Its
  scope: master having moved by round 46's record alone, form f's four
  commits are made again on master `7567241` with the same trees
  (`r46-f-merge`: `5dacaaa`, `68e7c5c`, `2b1a747`, `343cc7e`), its d16 and
  f64 builds checked byte for byte against the judged ones, the merge's
  checks run on the tip, and master fast-forwarded (`METRICS.md`, round 46,
  "The merge").
- **Decision (2026-11-25, the maintainer's, open question 27): no
  document-access API is added to smalti-json, and the question is
  closed.** The prototype (`Value::members()`, `Value::type_index()`) stays
  on smalti-json's branch `q27-access` (`c4b1fca`), smalti-json's master is
  untouched, and `FINDINGS.md`'s item 11 stays a recorded gap, the API
  recorded as declined. Because by the rule written before timing (the
  decision of 2026-11-24, step 3) the member iterator does not clear the
  noise: the form that keeps the stack bar loses held-out cells with the
  change (round 44's form c: five held-out cells 6 to 9.6% slower by own
  time), its gain of 2 to 3% of SchemaStore's verdict time costs the
  evaluator a split pass and a fixed cost on small objects, and an API is
  kept for good once smalti-json is published; and because the API is the
  less clean design: a second iterator beside `object_iter`, a `Member`
  type that repeats `Value`'s methods, raw key bytes handed out beside the
  key, and a `type_index` that would make the internal numbering of the
  value types public for good. The same speed, if it is wanted, belongs
  inside smalti-json behind its existing API (a key checked as UTF-8 once
  at parse time need not be checked again at each read), which falls under
  the unchecked node read's reserved item. The iterator is not measured
  again on the current master. It closes stage 6's lead 1 in its API
  part; what is left on the lead, an unchecked node read, is new
  `unsafe` in smalti-json and so a reserved item, proposed to the
  maintainer with a measured ceiling and a proof plan under smalti-json's
  rules before it is built (`METRICS.md`, rounds 38 and 44).
- **Decision (2026-11-25, the maintainer's, open question 30): step 1 of
  open question 27, the integer test of `type` called out of line, is
  closed without the change, and the approval of `kw/contains`' cell (open
  question 29) is left unused.** Because, made again on master after round
  42 (`r43-int`, `88d7021`), its gain was gone: its screening scores
  against master lay below the same session's nulls in Zen 3's d16 and
  inside them in f64, SchemaStore's verdict 1 to 2% slower in d16
  (`METRICS.md`, round 43). `r43-int` stays a branch.
- **Decision (2026-11-26, by the rules): round 47's form s (the reporting
  evaluator's keyword and instance paths in one vector, reserved for 32
  segments at its first growth, `kept`'s room tested as the pushes test it
  and grown by a cold re-entry, a chain's `$ref` segments pushed out of
  line; `r47-pathvec`, `03078d6`, on `cf20463`), judged on the full sets,
  is not merged,** because one tuning cell is a loss that follows the
  change by the pads: `ss/linutil-tab-data`'s invalid instance with every
  error on the Cortex-A73, its validate row 12.1 and 12.8% slower by own
  time in d16 and f64, the form's pad 1.136 and 1.129 and master's 1.004 and
  1.015, past the A73's bound of 10%, which breaks the floor and needs the
  maintainer's approval (open question 32); although its weighted score is
  positive in every scored layout (+36.40, +35.30 and +27.29) and under the
  next compiler (+32.42, +27.29), no tripwire fired, no held-out cell is a
  loss of the change, the other two losses by own time follow the build,
  and the checks, the code read on both architectures, the differential
  and the stack bar pass (`METRICS.md`, round 47). Its forms p (`7ac3e69`)
  and q (`7b675c8`) were not screened or not frozen: the stack bar refused
  form p (`kept`'s frame 16 bytes larger on x86-64) and the aarch64 frame
  condition form q (`through`'s 16 bytes larger). Round 47's form r (D2 at
  the root; `r47-d2-root`, `4e93cfa`) is not frozen, because its screening
  scores in Zen 3's f64 are negative (-0.17 and -0.82), which a freeze
  condition written before timing refuses; although the judge gate held in
  d16 and its keyword verdict ran 2.5 to 5% faster on Zen 3.
- **Decision (2026-11-26, by the rules): stage 6's lead 1 keeps no safe
  part: the instance's type matched twice is closed, and no safe change to
  smalti-json's `value_type` or to its member iteration is proposed,**
  because on master `1d28e1a` the compiler already dispatches once on the
  tag's type bits at every hot site, a `value_type` that folds the raw
  number first adds 1% of the validator's instructions (weighted -5.20,
  -4.30 and -3.05, counted), and the one guaranteed check safe code may
  drop, the key's string test, sizes at +0.95 at most, under round 46's
  nulls (`METRICS.md`, round 48). What is left on the lead is new `unsafe`
  in smalti-json (open question 33).
- **Decision (2026-12-06, the maintainer's, open question 32): round 47's
  form s is not approved over its tuning cell; the rework comes first,
  judged in a round of its own.** The form is reworked so that an error
  keeps its path in the order it was entered, copied once as it is, and
  its keyword and instance locations are told apart when they are read;
  the rework is screened and judged against master under the rules as
  they stand (round 49). Because the loss on `ss/linutil-tab-data`'s
  invalid instance with every error is the change's own cost at each
  error, on the instances with the most errors, which a rework can remove
  without touching the gain (the paths' allocation and `kept`), while an
  approval would merge a known loss on a class of cells (invalid
  instances with many errors) that the held-out set holds too.
- **Decision (2026-12-06, the maintainer's, open question 33): U2, the
  unchecked reads inside smalti-json's accessors, is approved as
  smalti-json's proof rung R3, the proof first.** WF and the iterators'
  invariants are proven for the state-function reader and the accessors
  (U2a and U2b under one WF, the byte-level UTF-8 facts U2b needs as
  trusted specifications or lemmas), with the gate's new views and broken
  copies; the unchecked reads go behind `--cfg smalti_unchecked` only
  once that proof verifies; the change is then judged in smalti-json by
  its own rules and here by a judged round on the full sets; each step is
  a round of its own. smalti-json's plan names the change U3. Because the
  screening bore out the sizing on both cores (Zen 3 9 to 19 times its
  largest null, the A73 26 times, SchemaStore's verdict 4 to 9% faster,
  no row past a bound), the gain is the largest left on stage 6's list,
  and the proof is both the condition goal 2 sets for any `unsafe` and a
  step on smalti-json's own ladder that shows its accessors cannot read
  out of bounds in the opt-in build.
- **Decision (2026-12-06, the maintainer's): es-regex's pin moves to its
  0.1.0 release, in a round of its own, round 50, after round 49, judged
  as any change is.** The new pin names es-regex's master `32fcbee` or
  the release commit that tags it; round 49 builds against the pinned
  `a8017de` and does not move it. Because es-regex is prepared for
  release, and depending on published versions is stage 9's
  precondition (every path dependency replaced by a crates.io version).
- **Decision (2026-12-06, by the rules): round 49's form t (round 47's
  form s with each error's path copied whole as it was entered, its
  keyword and instance locations told apart when read; `r49-pathvec`,
  `e1be9a7`, on master `e3c4339`) is merged** by fast-forward. Because its
  weighted score is positive in every scored layout (+51.87, +49.98 and
  +35.86 in d16, f64 and l64) and under the next compiler (+31.73,
  +27.60), every score far outside the same sessions' nulls; no cell
  blocks (Zen 3's one loss by own time, the held-out `ss/rehyperc` valid
  instance's total for the verdict, follows the build by the pads; every
  other flag is placement); no tripwire fired; round 47's blocking cell,
  `ss/linutil-tab-data` invalid with every error, runs at 0.810 to 0.857
  of master's own time on Zen 3 and 0.872 and 0.889 on the A73; the
  checks, the dump of every error, the code read on both architectures,
  the differential with three controls and the stack bar pass; and the
  tip's builds are byte for byte the judged ones (`METRICS.md`, round 49).
  Open question 32 is answered: no floor break is merged.
- **Decision (2026-12-06, by the rules): round 50, es-regex's pin moved
  from `a8017de` to its 0.1.0 release `32fcbee` (`r50-pin`, `82cc640`, on
  master `9e7cea9`), is not merged.** Because its weighted score is
  negative in every scored layout (-6.74, -2.82 and -5.42 in d16, f64 and
  l64), which the merge test of 2026-11-18 answers with no merge, with no
  exception for a change made for another goal; although its scores lie
  inside the same sessions' nulls (master against its own pad -8.54 in
  d16, -4.94 in f64; the change's pad against the change -7.61 in l64),
  no cell follows it (Zen 3's eleven losses by own time all follow the
  build), the next compiler is positive (+0.29, +0.61), no tripwire
  fired, and the checks, the pattern differential, the agreement check,
  the code read on both architectures (es-regex's matching code and the
  evaluators master's instructions), the internal differential and the
  stack bar pass (`METRICS.md`, round 50). Whether to take the move is
  the maintainer's (open question 34); no es-regex rework applies
  (Decision 2026-11-16), since no loss is caused by es-regex's code.
- **Decision (2026-12-06, by the goals): a form whose sizing clears
  (Decision 2026-11-24) is sized again on a screening's scale before it
  is screened, and is screened only if it clears there too.** The
  second sizing gives the form's shares to the later build of each null
  pair of the latest Zen 3 routine screening session in d16 and in f64
  (master against its pad, a form's two trees against each other). It
  clears in a layout if its mean increment is above the largest
  magnitude a null of that session took. As the judge gate reads it, d16
  or f64 is enough. Because a screening is Zen 3's routine sets alone,
  which hold 296 of SchemaStore's 1,244 tuning cells in a layout, and
  its gate reads the same session's nulls, a gain that lies mostly on
  SchemaStore's draft 7 schemas can clear the full-set sizing and still
  be unable to pass the gate. Round 51's form c sized at +6.47 over 4.94
  in f64 on round 50's judged sessions. It then scored +0.74 and +1.05
  in its d16 screening against nulls of up to 2.22, and its counted
  shares, given to that session's null pairs, give +0.78: what the
  counts said, on the screening's scale (`METRICS.md`, round 51). The
  check costs no timed run, and it spares the screenings that cannot
  pass. The judgment rules are unchanged.
- **Decision (2026-12-06, the maintainer's, open question 34): round
  50's move of es-regex's pin from `a8017de` to its 0.1.0 release
  `32fcbee` is approved as judged and merged, over the merge test.** Its
  scope is that move alone, as round 50 judged it: the pin commit made
  again on master `270caf4` with the judged tree (`r50-pin-merge`,
  `64817df`; master had moved by the record of rounds 50 and 51 alone),
  its d16 and f64 builds checked byte for byte against the judged ones,
  the merge's checks run on the tip, master fast-forwarded, and
  `AGENTS.md`'s "Dependencies" updated with the check at `32fcbee`
  (`METRICS.md`, round 50, "The merge"); the merge test of 2026-11-18
  stands as it is for every other change. Because round 50 found the
  move speed-neutral within the nulls: its weighted scores (-6.74, -2.82
  and -5.42 in d16, f64 and l64; +0.29 and +0.61 under the next
  compiler) lie inside what master scores against its own pad in the
  same sessions, and no cell follows the change; because it changes no
  behaviour: no pattern accepted or refused otherwise and no verdict
  changed over 1,406 patterns and 42.4 million matches, the dump of
  every error byte for byte master's, and the agreement check against
  `jsonschema` identical; because es-regex's dependency and safety facts
  are unchanged (no dependency, build script, proc-macro or feature, no
  `unsafe` in any build plain rustc makes, the same licence, Unicode
  17.0.0, the toolchain 1.98.1); and because it links es-regex's release
  version, which stage 9's move onto published versions needs.
- **Decision (2026-12-07, by the rules): round 52's form b (the
  verdict's `items_op` a chooser, `items` alone checked once an array by
  `items_all`; `r52-items-b`, `2ba6d53` on form a's `a5add9e`, on master
  `1ef0743`) is not merged.** Because one tuning cell follows the change
  by the pads, `ss/minecraft-pack-mcmeta` valid's verdict on Zen 3 (own
  time 1.052 and 1.125 in f64 and l64, the form's pad 1.065 and 1.060,
  master's pad 1.019 and 0.994), which the floor reserves to the
  maintainer, and n23f's weighted score is negative (-2.11), which the
  rule on the next compiler answers with a rejection or a rework unless
  the maintainer decides otherwise; although its weighted score is
  positive in every scored layout (+22.84, +9.14 and +6.97 in d16, f64
  and l64), each outside the same sessions' nulls, and in n23 (+11.84),
  no held-out cell is a loss of the change, no tripwire fired, and the
  checks, the dump of every error, the code read on both architectures,
  the stack bar and the differential with four controls pass
  (`METRICS.md`, round 52). Whether to merge it is the maintainer's (open
  question 35).
- **Decision (2026-12-07, the maintainer's, open question 35): round
  52's form b (`r52-items-b`, `2ba6d53` on form a's `a5add9e`) is
  approved over its one tuning cell, `ss/minecraft-pack-mcmeta` valid's
  verdict, as a recorded loss up to the size round 52 measured (5.2% and
  12.5% slower by own time in Zen 3's f64 and l64), and over n23f's
  weighted score of -2.11, recorded as an approved next-compiler result,
  and is merged.** Because the cell's instances hold no array and run
  none of the code the change touches, executing master's instructions
  (5,651, counted), on one core in two layouts (2.6% faster in d16,
  faster under the next compiler and on the A73), while the change
  passes every other rule with a broad gain on both cores (weighted
  +22.84, +9.14 and +6.97, and +11.84 in n23; SchemaStore's valid
  verdict 0.7 to 3.4% faster on both cores, held-out alike); because
  n23f's score lies inside the same session's nulls (the form's pad
  against the form +9.13 and -9.84), with json-schema-check's own
  validate time there level or faster (0.995 and 1.001 of master's) and
  the difference in the total rows' parse, which the change does not
  touch: not the register-allocation luck the next-compiler rule exists
  to catch; and because a rework aimed at one case's placement could not
  be shown beforehand to remove it, and would cost a judged round. Its
  scope: master having moved by round 52's record alone, form a's and
  form b's commits are made again on master `be5026e` with the same
  trees (`r52-items-merge`: `c4c923d`, `d91f7a0`), its d16 and f64
  builds checked byte for byte against the judged ones, the merge's
  checks run on the tip, and master fast-forwarded (`METRICS.md`, round
  52, "The merge"); the merge test and the next-compiler rule stand as
  they are for every other change.
- **Decision (2026-12-07, by the goals): in a screening's weighted d16
  (freeze condition (2) of 2026-11-18), the A73's term is `tables
  score`'s printed score as it stands, which already carries the core's
  weight of 0.25.** Because `tables score` applies the weight since
  2026-11-18 (`f788a0f`), and the freezes that added a quarter of the
  printed score counted the A73 at a sixteenth (round 52's notes first
  read +5.86 and +6.59 for +6.33 and +7.08). Every A73 term written out
  in the earlier freezes is positive, so no condition that held fails
  read again; round 29's -0.32 reads +0.03, a freeze read against the
  nulls (`METRICS.md`, round 52, "Where the round stands").
- **Decision (2026-12-07, by the goals): round 53 takes item 5's
  applicators, and not `const` and `enum`.** Because the counts show one
  shape of schema whose validation is almost all `if` conditions decided
  by one property, in the tuning set's two largest `if` users, while
  `const` and `enum`'s 2.46% of the verdict's samples has no such
  concentration (`METRICS.md`, round 53).
- **Decision (2026-12-07, by the rules): round 53's form k (an `if`
  condition that is exactly a tag's test decided by a dispatch, an
  `allOf` of such `if`s passing over the entries ruled out; `r53-app-k`,
  `a8b1f57` on master `4977d96`) is not merged.** Because one held-out
  cell, `ss/abc-supply-plan-14.3.0` invalid's verdict on Zen 3, is a
  loss that follows the change (own time 1.067 and 1.076 in d16 and
  f64, the form's pad 1.197 and 1.057, master's pad 1.041 and 1.006),
  which the held-out guard answers with reject or rework; although its
  weighted score is positive in every scored layout (+26.18, +30.90 and
  +21.28) and under the next compiler (+16.26 and +23.38), each outside
  the same sessions' nulls, no tuning cell follows the change, no
  tripwire fired, and the checks, the dump of every error, the code read
  on both architectures, the stack bar and the differential with its
  controls pass. The rework is designed, counted and sized on the tuning
  set's versions of the same schema, whose invalid instances lose
  likewise (`METRICS.md`, round 53).
- **Decision (2026-12-08, by the rules): round 54's form n (round 53's
  form k with the verdict's `allOf` reading the tag and the type once
  and evaluating an exact entry as its `then`; `r54-app-n`, `4d250fb`,
  on form k `a8b1f57` on master `4977d96`'s code; on master as
  `r54-app-merge`, `d02ea3f` to `b0d71d0`, the same trees) is merged**
  by fast-forward. Because its weighted score is positive in every
  scored layout (+28.55, +36.56 and +24.46 in d16, f64 and l64) and
  under the next compiler (+20.09 and +35.24), each far outside the
  same sessions' nulls (7.13 and 5.36 at most); no cell blocks: Zen 3's
  six losses by own time follow the build by the pads (the five keyword
  cases with `patternProperties`, valid with every error, which run
  master's instructions exactly, and `ss/tsconfig` invalid's verdict),
  every other flag is placement, and the held-out cell that held form k
  back (`ss/abc-supply-plan-14.3.0` invalid's verdict) runs at 0.905 to
  1.002 of master's own time on Zen 3 and 0.913 and 0.935 on the A73,
  flagged nowhere; no tripwire fired; the checks, the dump of every
  error, the code read on both architectures, the stack bar and the
  differential with eight controls pass; and the tip's builds are byte
  for byte the judged ones (`METRICS.md`, round 54).
- **Decision (2026-12-08, by the goals): item 5's numbers are not taken
  up.** Because taking all of their work would move the scores by
  +13.75, +13.31 and +10.42 against round 50's largest nulls of 8.54,
  4.94 and 7.61, most of it in the keyword cases, which pool into one
  cell a core and phase, so that a form would have to take about 62% of
  all number work to clear d16's (`METRICS.md`, round 55).
- **Decision (2026-12-08, by the rules): round 55's form d (a subschema
  of one `const` or `enum` with a `type` before it at most decided by
  `ce_lone` in both evaluators; `r55-ce-d`, `b433c4b`, on forms c, b and
  a on master `157852f`) is not merged.** Because one held-out cell,
  `ss/settings.job` valid's verdict on Zen 3, is a loss that follows the
  change (own time 1.094 and 1.056 in d16 and l64, the form's pad 1.061
  and 1.111, master's pad 0.987 and 0.978), which the held-out guard
  answers with reject or rework; although its weighted score is positive
  in every scored layout (+18.96, +5.86 and +8.44) and under the next
  compiler (+15.44 and +9.28), each outside the same sessions' nulls, no
  tuning cell follows the change, no tripwire fired, and the checks, the
  dump of every error, the code read on both architectures, the stack
  bar and the differential with its controls pass. It is not reworked,
  because the tuning set holds no version of that schema and no validate
  row that loses as it does, and the held-out set is not profiled,
  counted or read for leads (`METRICS.md`, round 55).
- **Decision (2026-12-08, by the rules): round 56's form c (the
  literal pattern shapes that compare bytes as variants of their own,
  each class a byte set; `r56-lit-c`, `80ef79a`, on form a `b883add` on
  master `4a81025`) is not frozen, and not judged or merged.** Because
  its screening scores against master are under the largest null of
  the same session in both of Zen 3's layouts (`c1` +0.81 against 1.52
  in d16 and +0.97 against 1.04 in f64; `xc` +1.91 and +1.04), the judge
  gate written for it before anything was timed; although its counts
  and sizing cleared every null, and its checks, the stack bar, the
  frames on both architectures, the differentials and the controls pass
  (`METRICS.md`, round 56).
- **Decision (2026-12-09, by the rules): round 57's form a (a
  subschema's sections read through one window of 64 ops, each
  section's offset and length a `Span` below 32, the subschema passed
  down; `r57-bounds-a`, `779e9ba`, on master `b951def`; on master as
  `779e9ba`, with the record on `r57-bounds-merge`) is merged** by
  fast-forward. Because its weighted score is positive in every scored
  layout (+4.72, +11.59 and +8.31 in d16, f64 and l64) and under the
  next compiler (+12.71 and +14.45), each outside the same sessions'
  nulls (3.26 and 5.93 at most); no cell blocks: Zen 3's one loss by own
  time (`ss/pre-commit-hooks` invalid's verdict, a tuning cell, 1.212 and
  1.235 in d16 and l64) follows the build by the pads (the form's pad
  0.996 in d16, where form a lost, master's pad 0.997), every other flag
  is placement, and no held-out cell is a loss; no tripwire fired; the
  checks, the dump of every error, the frames on both architectures, the
  stack bar and the differential with eight controls pass; and the tip's
  builds are byte for byte the judged ones (`METRICS.md`, round 57).
- **Decision (2026-12-10, by the rules): round 58's form b (a schema
  object that runs one op at most for an instance of any type decided
  without its frame's loop, in both evaluators: the op by value type in
  `Sub`'s padding, `framed` a chooser, `one` the op at the frame's
  depth, the reporting `one` leaving to the frame what it reports or
  records; `r58-one-b`, `394e79c`, on master `559d55a`; on master as
  `394e79c`, with the record on `r58-one-merge`) is merged** by
  fast-forward. Because its weighted score is positive in every scored
  layout (+47.79, +39.43 and +47.21 in d16, f64 and l64) and under the
  next compiler (+43.91 and +43.48), each outside the same sessions'
  nulls (18.97 at most, the form's pad in f64; master's pair 6.00 at
  most); no cell blocks: no flagged cell, tuning or held-out, is past its
  core's bound by own time in two scored layouts, so every flag is
  placement; no tripwire fired; the checks, the dump of every error,
  every function's frame on both architectures, the stack bar and the
  differential with eight controls pass; and the tip's builds are byte
  for byte the judged ones. The A73's judged sessions ran before Zen 3's
  screening and the freeze, Zen 3 having no window for timed runs; they
  were built before any of them was timed, no freeze condition reads
  them, and before the freeze only their tuning rows were read, for T1
  alone, as the decision of 2026-11-18 allows (`METRICS.md`, round 58).
- **Decision (2026-12-10, by the rules): round 59, smalti-json's
  `9b3a977` (U3, the unchecked arena read at a container's slot and
  string read inside its accessors under `--cfg smalti_unchecked`, its
  branch `r3-wf`) as the validator's dependency in place of `c505c1f`,
  is not taken as it stands, and nothing in the validator changes.**
  Judged as a change here would be (open question 33's answer), its
  weighted score is positive in every scored layout (+69.41, +60.96 and
  +46.79 in d16, f64 and l64) and under the next compiler (+49.51 and
  +38.55), each outside the same sessions' nulls (7.21 at most), no
  tripwire fired, and the checks (the opt-in tests with debug assertions
  on included), the dump of every error, the agreement check, every
  function's frame on both architectures, the stack bar and the
  differential with three controls pass; but four cells of one family,
  `ss/abc-inventory-module-data`'s invalid instances with every error
  (held-out 2.0.0, 5.1.0 and 5.2.0, tuning 5.3.0), are 4 to 7% slower
  by own time on Zen 3 in every layout and follow the change by the
  pads, so the held-out guard answers three of them with reject or
  rework, and the fourth is a floor break, which is the maintainer's
  (`METRICS.md`, round 59). Because the move reaches every counted
  binary here through smalti-json's checkout, taking it is the merge of
  `r3-wf` into smalti-json's master, smalti-json's under its own rules
  and the maintainer's (open question 37); a rework here, in the
  validator's own code, is the way the rules leave open. This crate's
  counted build passes `--cfg smalti_unchecked` on x86-64 already (the
  decision of 2026-11-04 above: the same flags on every target), so the
  move needs no change to it; that decision's description of the flag
  and `bench/build.sh`'s are corrected to say that U3 compiles on x86-64
  too.
- **Decision (2026-12-11, the maintainer's; open question 37):
  smalti-json's U3 (`r3-wf`, `9b3a977`) is kept, and the validator's own
  code is reworked first so that the move passes the merge test; only if
  no form does, after an effort the record shows, is U3's loss on one
  family accepted as an exception.** The rework is safe code in the
  validator alone (no `unsafe`, nothing of smalti-json's changed), aimed
  at the tuning case `ss/abc-inventory-module-data-5.3.0` invalid with
  every error on Zen 3 and at what the tuning set shows; the held-out set
  is never profiled, counted, read for leads or used to choose between
  forms. More than one form is tried if the first fails, each diagnosed
  before the next. A form is judged as round 59 judged the move (master
  with `c505c1f` against the form with `9b3a977`), by the rules as usual,
  any other loss it brings included. The exception covers U3 as round 59
  judged it and its four cells alone, that family's invalid instances
  with every error on Zen 3: the held-out guard's answer on 2.0.0, 5.1.0
  and 5.2.0 set aside, and the floor break on the tuning 5.3.0 approved.
  Because U3's gain is large and measured on both cores (weighted
  +69.41, +60.96 and +46.79), while the loss is 11 to 18 ns on rows of
  251 to 271 ns of one family on Zen 3 alone, with a tuning case to aim
  a rework at; and because a held-out loss that follows a change is
  answered by reject or rework, so the rework comes before the
  exception. Not used: a form passed (the next decision).
- **Decision (2026-12-14, by the rules): round 60's form j (branch
  `r60-quick-j`, `1a3ab8c`), the reporting object pass looking a member
  up without a call and carrying no member index, passes the merge test
  with smalti-json's `9b3a977`, and lands on master only together with
  `r3-wf`'s merge into smalti-json.** Judged against master with
  `c505c1f`, its weighted score is positive in every scored layout
  (+75.14, +63.28 and +52.29 in d16, f64 and l64) and under the next
  compiler (+40.75 and +53.84), each outside the same sessions' nulls
  (4.29 at most in the scored layouts, 7.94 in n23); no cell blocks: the
  two losses by own time, `ss/popxf-corr-1.0` valid's validate rows,
  follow the build by the pads, every other flag is placement, and the
  four cells that blocked U3 alone run at 0.981 to 1.019 of master's on
  Zen 3; no tripwire fired; the checks, the dump of every error, the
  stack bar on both of smalti-json's builds, every function's frame on
  both architectures and the differential with four controls pass
  (`METRICS.md`, round 60). It waits for `r3-wf` because it was judged
  with U3's code and made for it: on `c505c1f` alone it was checked and
  counted (level with master), not timed, and this crate builds against
  smalti-json's checkout. At the landing the merge's checks run on the
  tip against the merged smalti-json, its d16 and f64 builds are compared
  with the judged ones, and anything the merge changes in smalti-json's
  counted build past `9b3a977` is judged as any change.
- **Decision (2026-12-14, the maintainer's; open question 37 closed):
  smalti-json's `r3-wf` is merged into its master (`17ad21c`) and round
  60's form j lands here beside it,** so that the validator is built and
  counted with U3 from here on: smalti-json's opt-in build with U1
  (aarch64), U3 (x86-64 and aarch64) and Z1, the flags unchanged. Because
  the pair passes this project's merge test (the decision above) without
  the exception of 2026-12-11, and U3 passes smalti-json's own rules (its
  round 200). Past `9b3a977`, the commit judged here, smalti-json's merge
  brings two fixes: U1, U3 and Z1 compile only where pointers have 64
  bits, as their proofs assume, and `Document::clone_from` copies its
  nodes last. Neither is judged here, because neither reaches a counted
  binary: the d16 and f64 builds with `17ad21c` have the judged builds'
  code byte for byte on x86-64 and aarch64, and differ in the line
  numbers of panic locations, the build id and debug information alone
  (`METRICS.md`, round 60, "The landing").
- **Decision (2026-12-16, by the rules): round 64's form c (a subschema
  whose object goes to its plain pass taken there by `framed`; branch
  `r64-obj-c`, `9d6cee2`) is not frozen and not judged, and so not
  merged,** because its second build's screening score in Zen 3's d16
  (+1.76) lies inside the same session's largest null (3.23, master
  against its pad), which fails freeze condition (0) as written before
  timing (both builds' scores above the session's largest null in d16
  and in f64); although its first build scored +3.76 there, both
  builds cleared f64 (+2.86 and +3.54 against 1.65) and the A73 (+1.48
  and +1.61 against 0.09), the scores are its sized gain, and every
  untimed gate passed (`METRICS.md`, round 64). The same builds were
  not screened again under that condition, because a second session
  would choose by repeated timing; the maintainer's decision of
  2026-12-17 (below) changed the condition, and round 65 screened them
  once more under it.
- **Decision (2026-12-17, the maintainer's): from round 65 on, in stage
  6's rounds, freeze condition (0) holds if both builds' screening
  scores lie above the same session's largest null in Zen 3's d16 or in
  its f64** (both builds in one layout), where rounds 61 to 64 wrote it
  as "in d16 and in f64"; conditions (1) to (6) are unchanged. Because
  Zen 3's d16 nulls are placement alone (master and its pad, one
  behaviour placed two ways, scored -3.23 and +3.06 against each other
  in round 64's screening), and placement is what the judged sessions
  and the placement rule (Decision 2026-11-11) handle, so that a d16
  null of that size refused a form whose f64 and A73 screening were
  clean; and round 64's form c failed the condition as written only
  through its second build's d16 score. It is the reading the judge
  gate of rounds 43 to 57 had (Decision 2026-12-06). Round 64's form c
  is screened once more under it, in round 65, with the same binaries,
  protocol and knobs, its freeze read from that session alone; and if
  form c is not merged, stage 6's tuning of one lead a round ends,
  because every lead left sizes at most about +2.3 on the screening's
  scale (`METRICS.md`, round 64), below the nulls a screening has to
  clear.
- **Decision (2026-12-17, by the rules): round 64's form c (a subschema
  that its table decides for every type but an object, and whose op for
  an object is a plain pass, marked when compiled and taken straight
  into the pass; `r64-obj-c`, `9d6cee2`, on master `96127c8`'s code),
  screened again in round 65 and frozen under freeze condition (0) as
  changed (through f64: +4.03 and +4.42 against 0.44), is not
  merged.** Because four held-out cells on the A73,
  `ss/abc-clinical-demand-forecast` 1.0.0 to 4.0.0 invalid's verdict
  (one schema in four versions), are losses that follow the change (own
  time 1.153 and 1.144 in d16 and f64, the form's pad 1.157 and 1.144,
  master's pad 1.000 and 1.000), which the held-out guard answers with
  reject or rework; although its weighted score is positive in every
  scored layout (+19.94, +17.21 and +6.54) and under the next compiler
  (+17.22 and +17.80), each outside the same sessions' nulls, no tuning
  cell follows the change, no tripwire fired, and round 64's untimed
  gates stand. It is not reworked, because by the decision above stage
  6's tuning of one lead a round ends when form c is not merged; the
  tuning set's versions of the same schema (5.0.0 to 6.0.0) run level
  with master (1.000 to 1.010 of its own time on the A73), so a rework
  would first need the held-out files inspected (Decision 2026-11-09),
  which is not done (`METRICS.md`, round 65).
- **Decision (2026-12-17, by the goals): the condition of the decision
  of 2026-11-07 (json-schema-check's ordinary runtime mode faster than
  `jsonschema`'s ordinary runtime validator on validation alone, the
  validate rows, verdict and every error) is read on a goal table, for
  each mode on its own and on each core a round times (Zen 3 and the
  A73), as the validate distance to parity of the tuning set's cells of
  that mode, the keyword micro cases one cell (their mean `log r` in
  that mode); a mode is faster on a core when that distance is below
  zero by more than its A/A (the same sum for the counted build's
  byte-identical copy in the same session, minus it) in every scored
  layout of the core (d16, f64 and l64 on Zen 3; d16 and f64 on the
  A73), and the condition is met when both modes are faster on both
  cores.** The held-out set, each group of cases, each cell, the next
  compiler, the default build and the A53 (an unscored column) are
  reported beside it and do not decide it. Because the distance to
  parity is the measure by which the score places json-schema-check
  against `jsonschema` (Decision 2026-11-04: each case a cell, the
  keyword micro cases one cell a phase), and reading it by mode needs
  only the micro cell split by mode; because a reading by group or by
  cell is not one the score uses: a group's verdict depends on how the
  cases are grouped, and a reading cell by cell would be decided by the
  smallest keyword cases, where one call's fixed cost sets `r`, which
  the decision's "if that proves possible" leaves to the whole; because
  the goal tables' headline, the geometric mean over every case, counts
  the 83 keyword cases one by one, against the score's rule; because
  the rules are the same on every machine unless a reason says
  otherwise, and the weights of 2026-11-18 judge a change, not where
  the validator stands, so that a mode faster on one core and not on
  the other is not faster, and a statement of speed is relative to the
  machines it names (goal 6); because a result inside one layout's draw
  or inside its session's A/A is not one the validator holds, as the
  merge test reads every scored layout and the noise rule counts a
  change within noise as zero; and because the held-out set and the
  next compiler guard a change rather than score it. Read so on round
  66's table (`METRICS.md`), the condition is not met: every error is
  faster on both cores; the verdict is at parity on Zen 3 (below zero
  in its three scored layouts, inside the session's A/A in f64) and
  behind on the A73 (+15.94 in d16). The other readings recorded there
  (the geometric mean over every case, d16 alone, the weights of
  2026-11-18 read as the merge test reads them) give the same answer.
- **Decision (2026-12-17, the maintainer's): the hold of 2026-11-07 on
  code generation (stage 10) is lifted, and stage 10 starts; the
  compile-time validators' column (`jsm`), held by the same condition,
  is released with it.** The condition itself stands as round 66 read
  it (not met for the verdict) and is not reworded. Because the
  decision of 2026-11-07 held stage 10 until the runtime mode was faster
  on validation alone "if that proves possible", and stage 6's tuning of
  one lead a round has ended (Decision 2026-12-17, form c) with every
  remaining lead below what a screening resolves, so that closing the
  verdict's gap would need a study of its own with many more timed
  sessions; because with every error the runtime mode is faster than
  `jsonschema`'s on validation alone on Zen 3 and the A73 in every
  layout, and for the verdict at parity on Zen 3, the core weighted
  highest (Decision 2026-11-18), the gap lying on the A73 and mostly in
  the keyword micro cases, where one call's fixed cost sets `r`; and
  because code generation removes exactly the interpreter's own work
  (dispatch, operands read from the instruction array; `ARCHITECTURE.md`,
  C11), which is that fixed cost. Stage 10 is a separate product with
  its own plan (Decision 2026-11-04); its form (a generator program
  writing a `.rs` file, which needs no dependency, or a proc-macro, whose
  `syn`/`quote` tree runs at build time) and anything else this file
  reserves stay the maintainer's. The `jsm` column is built for the
  regrown sets and timed again in the next goal table, because it
  measures the approach stage 10 takes.
- **Decision (2026-12-17, by the goals): stage 10's plan is a file of
  its own, `CODEGEN.md`,** which stage 10 points to, whose steps the
  Sequence table carries as rows 10.0 to 10.9, and whose measurements
  are rounds of `METRICS.md`; the decisions taken for it and its open
  questions are this file's. Because the maintainer's decision of
  2026-12-17 gives stage 10 a plan of its own, as a separate product,
  as es-regex has one as a separate project; because the product is
  built from this repository's compiled program, measured by its
  harness and judged by its rules, so that its record belongs with this
  one; and because this file carries the runtime's stages. Should open
  question 39 place the product in a repository of its own, the file
  moves there as its plan.
- **Decision (2026-12-17, by the goals): the generated validator reads
  schemas as the runtime does and gives its verdicts.** It reads a
  schema through json-schema-check's own front end and lowering
  (`Schema::compile`: the drafts, vocabularies, references and the
  metaschema check), refuses what the runtime refuses with the
  runtime's error, and fetches nothing; generated code gives every
  instance the runtime's verdict, failing at the depth bound where the
  runtime fails; generated code is `#[forbid(unsafe_code)]` and the
  generator writes no `unsafe`; the product's counted build is
  smalti-json's opt-in build; and stage 10's steps are gated by the
  suite run through generated code with the runtime's skip lists exact,
  from step 10.4 by `tests/golden.rs`'s two hashes and
  `tests/output.rs`'s standard output through the generated validator,
  and from step 10.5 by the differential of generated code against the
  interpreter, every difference a bug of one product or the other,
  fixed before the step closes. What the generated validator reports
  beyond its verdict, and by which code, is the product's scope (open
  question 38, decided below: verdict first). Scope: stage 10's product (`CODEGEN.md`, "Its goals").
  Because goal 2 allows no `unsafe` without a proof and none is needed;
  because the approved scope (`AGENTS.md`, "Scope") is the runtime's,
  and a second product of the same project reads schemas the same way;
  because goal 5 makes a wrong verdict a bug, and two products of one
  project that disagreed would make one of them wrong; because the
  decision of 2026-11-04 counts the opt-in build as the build
  smalti-json's own goal table counts, which holds for generated code,
  whose document access is smalti-json's accessors; and because stage
  10's own text (`ARCHITECTURE.md`, C11) asks for the suite run through
  both.
- **Decision (2026-12-17, the maintainer's, open question 38): stage
  10's scope is the verdict first.** Generated code decides the
  verdict (`is_valid`); `validate` returns at once for a valid instance
  when no `format` annotation is asked, and otherwise returns the
  runtime's own report, from the runtime's `Schema` compiled once per
  process, on first need, from the documents the generated module
  carries. The reporting evaluator is not generated; reports generated
  as well would be a decision of their own, taken only if a goal table
  shows the every-error mode to need them. Scope: stage 10's product
  (`CODEGEN.md`, "The scope"). Because the verdict is where the runtime
  is behind `jsonschema` (round 66: 1.01, 1.15 and 1.20 by core on the
  tuning set's validate rows) while it leads with every error (0.91,
  0.90 and 0.95); because the one large group behind with every error,
  SchemaStore's valid instances, is served by the generated verdict
  alone; because it about halves the generator and its support module;
  and because errors, first-failure results and annotations are then
  the runtime's by construction. Accepted with it: an invalid instance
  asked for its errors pays the generated verdict's partial pass before
  the interpreter's report (estimated 1.1 to 1.3 of the interpreter's
  own time, on the group where the runtime leads most), read in step
  10.1 before the go.
- **Decision (2026-12-17, the maintainer's, open questions 39 to 41):
  stage 10's form, place, API and measurement are as recommended.** The
  form: a generator that writes a Rust source file, from the command
  line (`--emit-rust`) or from a build script calling one library
  function; no procedural macro. The place: inside json-schema-check,
  the module `json_schema_check::codegen`, with no new crate, repository
  or name; generated code depends on json-schema-check at run time. The
  API: the generator's entry taking what `Schema::compile` takes, the
  options `--emit-rust[=NAME]` and `--base-uri URI`; a hidden support
  module for generated code alone, approved as a principle (unstable,
  fingerprint-checked at compile time), not as a list; `Registry` and
  `Schema` promised `Send` and `Sync`; the generated validator's
  interface the runtime's `Schema` in small, returning the runtime's
  `Output` and errors; nothing in smalti-json or es-regex. The
  measurement: `jsm` the product's yardstick in principle, `js` and
  `jsc` from the counted binary as columns, three timed points (10.1,
  10.7, 10.9), and the goal table of question 41 (iv). Scope: stage 10.
  Because of the reasons each question gives (open questions 39 to 41):
  no dependency and nothing run inside the compiler, readable output;
  the compiled program kept private and changed in one crate with the
  interpreter; the least API that lets generated code reuse the
  runtime's code; and a like-for-like yardstick at about a third of a
  runtime goal table's machine time. The go after the probe (step 10.1)
  stays the maintainer's in every case.
- **Decision (2026-12-17, the maintainer's, open question 42): the N2's
  binaries may be built on Zen 3, in the form that is the N2's own build
  byte for byte** (`bench/build.sh`, `N2BUILD=cross`; on the N2,
  `N2BUILD=native`; `METRICS.md`, "Building the N2's binaries on Zen
  3"). Scope: every harness binary timed on the N2, from the next set of
  binaries a round, the probe of stage 10 or a goal table builds; a
  session compares only binaries built in the same form (the form
  differs from a plain native build in its symbols and placement, so a
  baseline is rebuilt in it, not mixed with round 66's binaries); the
  default build and the `jsm` build are confirmed in the form the first
  time they are built so. It amends the decision of 2026-11-04 that
  builds the harness natively on the N2 (open question 10). Because the
  check of 2026-12-17 built the counted build in d16, f64 and n23 on
  both machines and found each whole file identical, build-id included,
  so that where it is built changes no byte the N2 runs; because a build
  takes about 100 s on Zen 3 against about 420 s on the N2; and because
  Zen 3's memory removes the risk that stage 10's generated code is
  too large to build on the N2 (open question 42), which would otherwise
  leave cases out of the A73's table.
- **Decision (2026-12-17, by the goals): a commit for stage 10 that
  changes json-schema-check's source and leaves the `.text`, `.rodata`,
  `.data` and `.data.rel.ro` sections of every harness binary a judged
  round would time byte for byte as master's is not timed;** every such
  binary is built from it (the counted and default builds, every
  layout, rustc 1.98.1 and the next compiler, Zen 3 and the N2; Zen 3's
  d16 build first, the cheapest) and compared. A commit that changes any
  of them is judged as any change to the validator: by the decision of
  2026-11-19 on a change made for compile time alone where only
  compilation's paths differ, by the full rules otherwise. Scope: stage
  10's commits to json-schema-check (the generator's module, the support
  module for generated code, what it makes reachable); the command line
  is in no harness binary. Because such binaries run master's
  instructions at master's addresses on master's data, so that a session
  of them is an A/A, which the rules already count as zero; while a
  change of any instruction or constant, even outside the timed paths,
  can move the timed code, which is what the placement rule and the
  decision of 2026-11-19 are for. A function the interpreter calls from
  one place, given a second caller (a public wrapper, say), can be
  inlined differently at the first, so the support module exposes
  functions already public, or new code, and the gate catches the rest.
- **Decision (2026-12-19, by the goals): the golden output and the standard
  output's test are one text, in `tests/shared/`, which the root's tests run on
  the runtime and `codegen-tests/` on generated modules.** Because the gate of
  10.4 is that generated code gives the same hashes, and a copy of the dump
  could come to hash something else. The hashes did not change.
- **Decision (2026-12-19, by the goals): the golden output's own cases are
  generated under an `https:` URI, put back to their `file:` one in the dump
  before it is hashed.** Because the generator refuses a `file:` URI (Decision
  2026-12-17), and the hashes hold it; changing the cases' URI would have
  changed a hash for no change of the output.
- **Decision (2026-12-19, by the goals): very long reports are compared on a
  sample** (past 64 errors, their number and some 32 of them; a schema's
  reports until four were that long). Because one schema's 116 runs took
  150 s of a merge's checks, and the reports come from one function of the
  runtime whatever their length.
- **Decision (2026-12-19, by the goals): three modules' generated source is
  pinned as text, without the version and the fingerprint.** Because those two
  change with every commit to `src/`, and the pin is to show a change of what
  is generated. A control does not count the pin as catching it.
- **Decision (2026-12-19, by the goals): an instance that writes a key twice
  has no defined result, and the API's documentation says so (step 10.9);
  the interpreter stays as it is.** For `{"if": {"properties": {"t": {"const":
  1}}, "required": ["t"]}, "then": {"required": ["a"]}, "else":
  {"properties": {"a": false}}}` and `{"a": 1, "t": 1, "t": 2}`, `is_valid`
  and `validate` say valid, `validate_with` with `format` annotations invalid:
  the verdict's path decides the `if` by its tag, read from the first member,
  the annotations' path evaluates the condition on every member
  (`METRICS.md`, round 74). Because JSON Schema gives such an instance no
  meaning, so that neither verdict is the right one; because
  `registry::parse` and the command line refuse it, so that only a document a
  caller parsed with duplicate keys allowed can be one; and because making the
  two paths agree would change the interpreter's timed code for no verdict
  made right. Scope: every function that takes a `Value`, generated code's
  included.
- **Decision (2026-12-19, by the goals): the member arms that become equal
  once functions are shared are merged in a short step of its own, 10.5d,
  after 10.4 and before 10.6.** Because 10.7 should time the code that is
  kept, 73% of the arms under `b2` repeat an earlier one, and one count over
  both sets decides it. It is one lead, and no other is opened before 10.7.
  (The 73% was wrong: 15%, `METRICS.md`, round 75. The count decided it all the
  same.)
- **Decision (2026-12-19, by the goals): arms are merged where the sharing
  renames calls, and the inlining plan stays outside the fixed point.** Because
  what is merged is then what is compared and what is printed, by one plain
  function over the tree; and because the plan changes nothing that a function
  says, so that nothing has to be iterated over both.
- **Decision (2026-12-20, by the goals): reports stay the runtime's.** The
  decision of 2026-12-17 (open question 38) has reports generated only if a goal
  table shows the every-error mode to need them. Round 77's does not: with every
  error generated code is ahead of `jsm` in the mean of both sets on both machines
  (0.90 to 0.95 on validation, 0.43 to 0.50 in total), on invalid instances too
  (0.88 to 0.92), where it runs the verdict and then the runtime.
- **Decision (2026-12-20, by the goals): `b2` stays the default without a timed
  comparison with `pt`.** Because, counted on the whole tuning set in both orders
  (round 77), it takes 2.1% fewer cycles than `pt` in the mean and fewer in every
  group but the five whole schemas (0.6% more), with as much machine code, though
  27% more lines; because it is what a proof suits best (the decision of
  2026-12-18); and because the same judged session buys far more on the leads that
  round sized.
- **Decision (2026-12-20, by the stopping rule of step 10.8): names past eight stay in
  `rt::Table`.** A switch on the name's length, then a byte, then `==`, gained about a
  hundred weighted and broke the held-out guard twice: written into every pass, on the
  A73; with an `enum`'s switch out of line, the one rework, on Zen 3. Because a held-out
  loss that follows the change means reject or rework, and one rework is what the
  step allows. Judged in round 78 (`METRICS.md`).
- **Decision (2026-12-20, the maintainer's): one attempt more for that lead, an
  exception to the stopping rule,** in the form that leaves `enum`s to the table, if
  its counts show no tuning row with a loss past the bound that the form causes.
  Because the judged gain is large and broad, the loss is in a few cases, and for
  `ss/devinit` the cause is known and this form mends it by count. The condition did
  not hold (`gen/unevaluated_properties`, whose loss is in the part both forms
  share), so it was not built and the lead stays dropped (round 78).
- **Decision (2026-12-20, by the goals): a change to the generator is judged by
  `jscg`'s own time, with noise files of its own** (`bench/noise/jscg/`). Because
  the yardstick, `jsm`, is the same binary before and after such a change, so that it
  divides out of the score, the floor, the guard and the noise alike; the session
  is half as long without it. What is given up, a drift of the machine taken out of a
  cell by a neighbour in the same process's minutes, is left to the interleaving,
  as it is for the own time that decides a loss. The largest of six A/A sessions for
  the N2's small rows' totals (Decisions 2026-11-05 and 2026-11-06) is not taken
  over: a cell's placement noise is already its largest loss in six sessions.
- **Decision (2026-12-22): an instance whose evaluation cut a subschema off at the depth
  bound is invalid, whatever the evaluation came to,** and the report names the bound.
  Because the validator does not know the answer there, and a wrong "valid" is the worse
  mistake: before, `not`, `if`, `oneOf` and `contains` took the cut for a result and called
  invalid instances valid. The price: a few valid instances are refused. Scope: the
  runtime; generated code that decides without coming near the bound may call such an
  instance valid, rightly (`METRICS.md`, "The depth bound").
- **Decision (2026-12-22): the reasons an error of a failed `anyOf` or `oneOf` names end
  four levels deep, and those of one error are looked for in at most 1,000 subschemas**
  (`MAX_REASONS`, `REASONS_LEFT`). Because an untrusted instance must not cost a trusted
  schema's user a power of its depth, and no error of the tuning set's 882 or of
  `tests/golden.rs` meets either limit (`METRICS.md`, "The reasons of an error").
- **Decision (2026-12-22): a malformed keyword is a compile error in every keyword,**
  17 of which had been read as absent, because the schema then asserts less than its author
  wrote. A definition that nothing refers to is not looked at (`tests/malformed.rs`).
- **Decision (2026-12-22, the maintainer's): a changed order of the last steps:** stage 7's
  differential and fuzzing first, then the table before publication on the fixed code, then
  publication; the proofs come after it.
- **Decision (2026-12-22, the maintainer's): the held-out guard for a change to the
  generator is the held-out set's gain and a cap of 15%, in place of a bound on every
  cell** (`AGENTS.md`, "The held-out guard for the generator"). Because the guard is there
  against a change that fits the tuning set at other schemas' cost, and what it refused
  was not that: the forms it dropped gained more on the held-out set than on the tuning
  set (validation for the verdict on Zen 3, d16: round 78's form b 0.888 against 0.918,
  round 82's pair 0.942 against 0.958); and because one cell of 1,192 decided against any
  gain, so that a change to nearly every module's text was likely to be refused whatever
  it was worth (five of step 10.8's seven forms were, all five with a positive score).
  **The rule is changed after those results were seen,** which is a reason to distrust it,
  so its limits are said: the cap is the stricter end of the range considered (15% to 20%),
  and it would have refused none of those forms, as no held-out loss of theirs that
  followed the change is past it in two layouts (the largest, `ss/replit` under round 78's
  form a on the A73, +14.8 and +15.5%); it stands against something worse than what was
  seen. No earlier session decides a merge by the new rule, each form is timed again, and
  rounds 78 to 82 stand as they were judged. Scope: the
  generator alone. The runtime's tuning (stage 6) was not looked at again.
- **Decision (2026-12-22, the maintainer's): form B of step 10.8's fifth round is merged,
  over three floor breaks of form A that the round's approval did not cover:** on Zen 3, with
  every error, `ss/devinit.schema-4.0/valid` on validation (18.1% in one layout, the limit
  17%) and in total (up to 7.8%, a phase the approval did not name), and
  `ss/devinit.schema-6.0/valid` on validation (18.5% in one layout, by its pad alone). Because
  the frame asked that form A pass too, and form A is a step to form B and never the
  generator's; form B breaks the floor only where that was approved before the timing, by
  16.6% at most, and gives 12% of the time of validation for the verdict on Zen 3's tuning set
  and 15% on the held-out set. It widens an approval after the results were seen, which the
  record says (`METRICS.md`, round 83, "The outcome"). Scope: these three cells of form A, in
  this round. Tuning ends.
- **Decision (2026-12-22, the maintainer's): a fifth round of step 10.8 brings back round
  78's form b and round 82's two ideas, judged by the new guard and merged if they pass.**
  It takes back "tuning ends" (the decision below) for these three changes and no other.
  **Fixed before any timing:**
  - **Form A** is round 78's form b (names past eight found by a switch on their length, an
    `enum`'s switch out of line; branch `s10-8a`, `542d9f6`) on the present generator. **Form
    B** is form A with idea 1 (no deferral where nothing asked of a member can enter a
    container; `348a4e1`). Both are timed in one session beside master.
  - **Idea 2** writes the name table's lookup into an object's pass, and form A leaves the
    default design no table to look up in. If the 535 modules' texts under the default
    design are the same with it and without it, it is left out and recorded as replaced; if
    not, it is a form C of the same session.
  - **What is merged:** the last of A and B (and C) for which it and each before it passes
    against master, and which scores above zero, weighted, in every scored layout against
    the one before it.
  - **The floor breaks approved with the round** are those the maintainer was shown, up to
    the largest reading then of the form or its pad (17%): `ss/devinit.schema-4.0/valid` and
    `-6.0/valid` on validation and `gen/unevaluated_properties` in total for form A;
    `ss/odgs-standard-metrics/invalid` and `ss/webjea/invalid` for the verdict where idea 2
    is in. Any other goes to the maintainer.
  - No rework and no other form. Tuning ends with this round, whatever it gives.
- **Decision (2026-12-22, by the frame the maintainer fixed on 2026-12-21): ideas 1 and
  2 of round 81 are dropped, and tuning ends.** The generator stays round 80's. Because
  each form of the fourth round lost held-out cells that follow the change by the pads:
  the pair seven (6% to 12%, on both machines), and two tuning cells past the floor; idea 1
  alone, the one rework, two (7% to 12%, one on each machine). Both were past their bars in
  every scored layout (the pair +48.5, +47.4 and +34.1 weighted against +17.0, idea 1
  +21.8, +28.9 and +25.0 against +9.5), so the held-out guard decided and not the score; the
  held-out schemas were not opened. No other form of either idea, idea 3 or the word
  variant follows (`METRICS.md`, round 82). Next is step 10.9, the maintainer's to start;
  whether the generator is proved, put off until after 10.8 (Decision 2026-12-18), is open
  again with it.
- **Decision (2026-12-21, the maintainer's): a fourth round of step 10.8, ideas 1 and 2
  of round 81 together, is timed as an exception to that round's row rule.** The rule,
  fixed before the count, stands as failed by every form; the exception is for this round
  alone. Because the rule decides only whether a change is worth timing, and what decides
  a merge (the weighted score, the floor, the held-out guard) is unchanged; because the
  pair weighs +51.0 by count, has no flagged row whose instructions or misses rise, and
  asks nothing new of a proof; and because its flagged rows are no more frequent than
  those whose text did not change (2 of 271 against 3 of 134; for idea 1 alone 3 of 179
  against none of 226, at the same instructions, so there placement is the likely
  reading and not a shown one). **Fixed before any timing:** if the pair breaks the floor
  or the held-out guard, or a scored layout's judged gain is under a third of its count's
  (+17.0 weighted), the one rework is idea 1 alone (+28.5 by count), which takes code out
  where idea 2 copies the lookup into 773 places; if that fails too, both are dropped.
  Idea 3 and the word variant of idea 2 stay out. Tuning ends with this round whatever it
  gives. Its outcome: both dropped (Decision 2026-12-22, above).
- **Decision (2026-12-21, by the rules fixed before each count of step 10.8's round 3):
  an object's member function with one site is `#[inline]` whatever its size, and one
  with several only where the plan writes it in, the plan's sizes as before; the buffer
  of containers put off stays, and the budget stays at 4 KB.** Because, counted on the
  294 tuning modules in both orders (`METRICS.md`, round 80), every member function
  `#[inline]` (form A) weighs +23.4 with no tuning row of its own more than 5% slower by
  the reading fixed first, where the member function written in by the plan weighs +8.8
  with twelve such rows (the plan then puts 722 frames out of line); the second walk
  weighs -3.3 alone and at most +1.2 on either form, with 30 such rows; and the budget
  at 16 KB weighs +7.5 on the text kept, under the +10 asked of it, with two such rows.
  The rules: a change of member functions above +3 and the walk above -2, each with no
  such row on Zen 3 and none past 10% on the A73; the constant only at +10 or more, its
  largest functions and build cost no more than a third larger. Judged, form A lost two
  held-out cells with its own pad, and a held-out loss means reject or rework. The one
  rework was read from the tuning set alone: a row slower in both orders of the count,
  its module's text changed, is the change's own whatever its counters, and six such
  rows of form A's had member functions of two sites. Of three sizes up to which several
  sites are `#[inline]`, only the plan's own qualifies (above +3 on Zen 3 with no such
  row): it counts +8.2 weighted and is judged at +13.6, +3.9 and +4.8, every scored
  layout above a third of its count, with no loss of its own on the floor or the guard.
- **Decision (2026-12-21, the maintainer's; open questions 2 and 3 answered): the
  name stays `json-schema-check`, the licence is `MIT OR Apache-2.0`, and code the
  generator writes may be used without conditions of this project's.** The name is
  checked on crates.io at publication. The licence is smalti-json's and es-regex's.
  Generated code carries no licence of the generator's; where it carries a
  metaschema, the metaschemas' BSD-3-Clause notice goes with it, as it goes with
  any distributed binary. Publication itself, and the table before it, wait for
  the maintainer.
- **Decision (2026-12-23, the maintainer's): both projects are published on GitHub,
  es-regex first, crates.io later; the licence line names the metaschemas' licence,
  `(MIT OR Apache-2.0) AND BSD-3-Clause`; `codegen::Error` and `Format` are
  `#[non_exhaustive]`; the working record is published with the code.** es-regex first,
  because this project depends on it; crates.io later, because a version there can never
  be changed and neither project's CI has run. The project's own code stays under the
  licence of 2026-12-21: the line adds what the package carries, as es-regex's does for
  its Unicode data. The two enums, because a new reason or format would otherwise break
  every caller that matches on them, and after the first release it is too late.
- **Decision (2026-12-21, the maintainer's): step 10.8's round 2 is merged over its
  floor break,** the total of `ss/sarif`'s five valid cases on Zen 3, both modes, 1.11
  to 1.36 of its own time before in two or three layouts (`METRICS.md`, round 79).
  Because the loss is not the generated code's work: their validation takes 0.27 of its
  time before, and the parse after it faults in again memory that glibc's allocator
  returned, which it did not while the old code allocated as it validated; with glibc
  kept from returning memory those totals take 0.54 of the old binary's, and no
  `ss/sarif` row is slower. The A73 shows none of it, and the weighted score, the next
  compiler and the held-out guard pass. Which old allocation kept the heap from
  shrinking, and whether a user's program that parses and drops a large document for
  each validation pays the same, are not shown.
- **Decision (2026-12-19, by the goals): the merged arms are kept although single
  schemas run up to 16% more instructions.** Because the rule, fixed before the
  count, reads the means and the groups, which are no worse beyond noise but for
  five families, by at most 0.3%; and because the losses, like most of the gain, come
  from the plan, which chooses other functions to write in when it reads smaller
  ones, and not from the arms (shown by counting them under the old
  attributes). How the plan chooses is a lead for 10.8.
- **Decision (2026-12-19, by the goals): the flag that generated code came near
  the depth bound is one thread-local of `codegen::rt`, not one a module.**
  Because Verus refuses `thread_local!` in a module, a verdict calls no other
  module's, and a flag left set by a panic costs a verdict of the runtime's
  and never a wrong one. It costs one register move an instance in a build
  without link-time optimisation.
- **Decision (2026-12-19, by the goals): a member's name and an `enum`'s string
  are compared by a chain of `==` up to eight names, in place of a `match`.**
  Because the two compile to code that runs as many instructions (both orders,
  two compilers, Zen 3), and Verus knows what the chain says where no name
  matches. The commit stands alone (`4092667`), so that it can be taken back
  if 10.7's table on the Cortex-A73 shows a loss.
- **Decision (2026-12-19, by the goals): the statics of numbers and tables stay
  as they are.** Because what Verus asks for, `exec` with a promise, is an
  annotation that a proof adds, not another form.
- **Decision (2026-12-19, by the goals): forms that only the measured designs
  print (the table of function pointers, the `match` with arms, the probe's
  loop over the buffer) stay.** Because no module of the default design holds
  them, and 10.8 decides which designs are kept.
- **Decision (2026-12-19, by the goals): the control that leaves an `enum`'s
  repeated string in is retired.** Because since the strings are compared by `==`
  it gives the same verdicts on both paths (the chain and the table), so that
  no check could catch it; the same fix undone for integers, which are still
  printed as patterns, is the control `ints-twice`.
- **Decision (2026-12-18, by the goals): the tree is reachable through
  `codegen::rt` (`rt::tree`, `rt::tree_with`), hidden and without any
  promise, and this is not a public API change.** Because the evaluator
  lives in the test package, outside the crate, and `rt` already gives
  that package `rt::emit_with` and `rt::Design` on the same terms.
- **Decision (2026-12-18, by the goals): a printed module that does not read
  back as its tree is reported as `Error::Reread`, the error the generator
  already had for a document that does not read back; its message names the
  line and both sides.** Because a new variant would change the public API.
- **Decision (2026-12-18, by the goals): the evaluator of the tree is test
  code and is not shipped.** Because only a fault of the generator could
  make it differ, which is the tests' to find, and it panics on a tree
  that makes no sense.
- **Decision (2026-12-18, by the goals): the control `literal-marks` is
  dropped.** Because it broke the escaping of the markers that stood around
  names in the text, and there are no markers any more.
- **Decision (2026-12-18, the maintainer's): the generator is kept
  provable, and is split into a deciding and a printing half before the
  first goal table.** A proof of the generator is a later goal (goal 3,
  long term): whenever generated code decides by itself, its verdict is
  the meaning of the compiled program, for every program the generator
  writes verdict code for and every value. Whether to do it is decided
  after 10.8. Until then:
  - **The split (step 10.5b):** the lowered program to a small typed
    tree, where every decision is made, then a printer from the tree to
    Rust that decides nothing. The output stays byte for byte the same
    over both sets under all six designs, so that 10.5's results carry
    over; if it cannot, the step stops and reports. Beside it, two
    checks: every name and number printed, read again and compared with
    the tree; and an evaluator of the tree as a third side of the
    differential.
  - **The rules from now on:** no decision reads printed text; the tree
    has few kinds of node, each stated in a sentence; the printer writes
    a small fixed set of Rust forms, ones Verus accepts; checks are
    called directly, not through function pointers; the depth bound
    stays in one place; inlining and parts never change a verdict; each
    shortcut has a written reason why it is sound, and a test; rarely
    run logic goes to the support module, hot code only where timing
    shows no loss. A tuning gain that breaks a rule is the maintainer's
    to decide.
  - **The proof trial** (done, `CODEGEN-PROOF.md`) tries the deciding half on a small subset with
    one cycle, and puts one generated module through Verus. If it
    fails, the split is done all the same, without a tree shaped for a
    proof.
  - **Trusted even with the proof:** reading and lowering the schema,
    the printer, number comparison, the JSON reader, the matcher, rustc
    and Verus, and the interpreter where it decides for generated code.
  Scope: `src/codegen/`. Because an independent review of the plan found
  nothing in the generator that makes the proof infeasible, but found
  that the step from tree to text cannot be proved once for all outputs,
  and so is kept small and checked; because decisions made on printed
  text had already caused a wrong verdict (U+27EA and U+27EB, the
  generator's own markers, were removed from a schema's names too;
  fixed in 10.5); and because after 10.7 every change to the generated
  code needs a judged timing, so that the split is cheapest before it.
- **Decision (2026-12-18, the maintainer's): the generator's default
  design is the size budget at 4 KB with the two-stage object form
  (`b2`), over the outcome of 10.1b's rule.** The timed part ran as
  fixed, and its rule takes `pt` (the probe's policy with the table
  form), the cheapest to compile, because no variant was 10% better in
  all four sessions. This decision was taken after the results were
  seen and sets that outcome aside; the rule and its outcome stay in the
  record (`METRICS.md`, round 68). Scope: `Design::DEFAULT`, until 10.8
  compares `b2` with `pt` on the whole tuning set; if the gain does not
  hold there, the default goes back to `pt`. Because `b2`'s G_other is
  5.1 to 6.7% below `pt`'s in all four sessions, on both machines, its
  G_kw level or better; because what it costs is 13% more compile time
  (223.0 against 197.8 CPU seconds over the tuning set's 294 schemas),
  about a tenth of a second on a schema's build on average, paid once a
  build, while goal 1 puts validation's speed first and no goal names
  build time; and because the 10% bar was set in place of an A/A, and a
  gain of one sign in four sessions is not what it guarded against. What
  weighs against it: G_other is seven cases and the gain is uneven
  (`whole/geojson` 17 to 26% faster, `ss/traefik-v3-file-provider` 10%
  slower on Zen 3; without `whole/geojson` the mean gain is 2 to 3%),
  and the form writes more lines than the table, though no more machine
  code than `pt` (25.5 MB against 26.7).
  **Read for a later proof as well** (goal 3; from the code, no proof
  tried): `b2` is no worse placed than the others. The inlining policy
  is an attribute, which changes no meaning, and under the budget a
  member's code is written once, so it is proved once, where the probe's
  policy copies it. The two-stage form splits each object into a lookup,
  one shared routine (`rt::Table::find`) to prove once with a check of
  each table's data, and a `match` whose arms call named functions; the
  table form has less code to prove per schema (one walk, the rest data)
  but calls through function pointers, which a proof must tie back to
  their subschemas. What stands in the way is the same for all six: no
  formal statement of what a schema means, the contracts of smalti-json's
  accessors and es-regex's matcher, and the thread-local depth flag, a
  hidden state.
- **Decision (2026-12-18, the maintainer's): between the generator's
  designs, whose speeds are similar, how well a design suits a formal
  proof of correctness weighs most,** before the differences in speed
  and in compile time that 10.1b measured. Scope: `Design::DEFAULT` (the
  inlining policy, the object form) and the channel of the depth flag;
  it amends the decision of `b2` above, which stands as the default
  until a proof trial, untimed, compares the designs on the same object
  and 10.8 reads its result beside the speeds. Because the six designs
  lie within 7% of each other on the probe's larger cases and level on
  its keyword cases, while a design that cannot be proved, or only at a
  much higher cost, would close off goal 3 for the generated code; and
  because the reading above is from the code alone.
- **Decision (2026-12-18, the maintainer's): open questions 43 and 44
  answered as recommended.** (i) A program that reads its dynamic scope
  (`Program::dynamic`) is left to the runtime in stage 10's first
  version: its module has no verdict code and its `is_valid` is the
  runtime's, as 10.3 built it; revisited after the first goal table
  (10.7). (ii) 10.1b's timed part runs as `METRICS.md` round 68 fixed
  it (six variants, the probe's 19 cases, Zen 3 and the A73, d16 and
  f64, the rule written before timing), at most an hour of timing on
  each machine, unscored and beyond the three timed points of
  2026-12-17; its result was to set `Design::DEFAULT` (set aside by the decision
  above). Scope: stage 10.
  Because of the reasons open questions 43 and 44 give: one schema of
  535 reads its scope and its verdict stays the runtime's by
  construction, and the inlining policy and object form shape every
  emitter while counts alone could not rank them.
- **Decision (2026-12-18, the maintainer's): the go after the probe.
  Stage 10 proceeds from step 10.1 to the generator** (`METRICS.md`,
  round 67), its steps taken in the order of the Sequence rows. Because
  the probe met every reading fixed before its timing in all four
  sessions (the generated verdict at 0.34 to 0.37 of the interpreter's
  own validate time on the keyword cases and 0.47 to 0.48 on the
  others, against bars of 0.6 and 0.8), its stop rule did not fire, and
  its costs (an invalid instance's every-error report at 0.99 to 1.08,
  two cases at 1.32 and 1.51; the generated code's size and the N2's
  build, met by building the N2's binaries on Zen 3) are within what the
  scope of 2026-12-17 accepted.
- **Decision (2026-12-18, by the goals): stage 10's design is revised
  after an independent design review, and step 10.1b is added before
  10.2** (`CODEGEN.md`, "Where it stands", "The analyses", "Code size",
  "Steps"). Every generated function carries an explicit inlining
  attribute, chosen at generation under a size budget; an object's pass
  takes one of three forms, chosen per object; a large schema's
  functions are cut into nested modules; constant data is `static` or
  `const`; the depth bound is checked only at the functions on a cycle
  of the program, conservatively, and `is_valid` returns the runtime's
  verdict (`Schema::is_valid`, from the carried documents) for an
  instance whose generated evaluation comes within a margin of the
  bound; the size and build gate, size-growth tests, near-bound tests
  and the instance mutation check join 10.3; the differential (10.5)
  runs beside 10.3 and its long run closes it; and 10.1b, on the probe's
  throwaway branch, counts and builds what these choices cost, untimed.
  Scope: stage 10's plan; programs that read their dynamic scope (open
  question 43) and 10.1b's timed part (open question 44) excepted; the
  go after the probe stays the maintainer's. Because the probe's
  `#[inline(never)]` on every subschema with a frame, its two-stage
  object pass and its one module per schema were its own shortcuts, not
  the plan's, while the sources point elsewhere (`jsonschema`'s
  generator writes acyclic subschemas into their parents and is 1.3 to
  2.0 times faster than the probe, the cause not shown; Corvus bounds a
  method's size; rustc optimises a module as one code-generation unit);
  because the decision of 2026-12-17 asks of generated code the
  runtime's verdict at the depth bound, which handing the instances near
  it to the runtime gives by construction, given the interpreter's order
  of evaluation that generated code keeps anyway, where copying the
  interpreter's four frameless depth rules could only be tested; because
  these choices shape every emitter of 10.3 and can be counted and built
  without timing; and because no API, dependency or `unsafe` changes.
- **Decision (2026-12-18, by the goals): steps 10.2 and 10.3 are built
  as `METRICS.md` rounds 69 and 70 record,** with the decisions those
  rounds state: every function of `src/codegen/` `#[inline]` and the
  runtime reached through public items only; the fingerprint over the
  crate's version and every library source file (about 0.43 s of
  constant evaluation a build of the library); `codegen-tests/` among
  the merge's checks; the command line's choices for `--emit-rust`; open
  question 44's options in a hidden `Design` with one default constant;
  patterns through the runtime's `ecma::Pattern`; a record passed only
  where written; a hand-over margin of 32 levels; identical slots sharing
  one arm; a warning past 100,000 lines; and the largest function past
  the budget accepted where it is an object's arms. Scope: stage 10's
  generator until 10.7 reads it. Because each keeps every harness
  binary master's byte for byte, every generated verdict the runtime's,
  and no API, dependency or `unsafe` changes; and because 10.1b showed
  the budget bounds what inlining adds, not an object's own arms.
- **Decision (2026-12-18, by the goals): from 10.1b's counts and
  builds** (`METRICS.md`, round 68): the depth flag goes through a
  thread-local, T1 is 8 names with the table form past it, parts are cut
  at 3,000 lines, `#[inline]` (not `#[inline(always)]`) is the attribute,
  the policy of the functions on a cycle alone is dropped, and 10.1b's
  timed part, if allowed (open question 44), compares six variants, its
  cost C read from the tuning set's builds alone. Scope: stage 10's
  design and 10.1b's timed part; the inlining policy and the object form
  between the remaining six variants stay open until it runs or is
  declined. Because the thread-local takes 0.8 to 5.9% fewer
  instructions than a `&Cell` on the four smallest cyclic cases; 90.1%
  of the sets' 13,797 objects have at most 8 names and the table form
  cuts the code by 16% and the tuning set's compile time by 9%; parts at
  3,000 lines make a user's release build of the largest modules 2.1 to
  3.2 times faster in wall time for 7 to 12% more CPU, where 1,000 lines
  saves little more for 2.2 to 2.8 times the extra CPU; the attribute is
  honoured in 98.2 to 98.3% of frames under fat LTO; the cycles-only
  policy plans one function of 99 MB, leaves its code to LLVM's choice
  and is the costliest to compile in every form; and the held-out set
  never picks between variants (`AGENTS.md`, "Held-out guard").
- **Decision (2026-11-12): change 2 on round 17's chooser (branch
  `r18-call`, `8d724b5`; on master as `931d7d5`, the same code) is
  merged by the maintainer's decision over two A53 tuning cells,**
  `kw/boolean_false` invalid's total with every error and `kw/one_of`
  valid's total for the verdict, recorded as approved losses. Because
  its score is positive in every scored layout of every core (+15.06,
  +6.27 and +9.74 on Zen 3; +14.26 and +17.44 on the A73; +11.31 and
  +26.68 on the A53) and under the next compiler on each; the merge's
  checks pass; the other eleven loss cells by the rule of 2026-11-11
  follow the build by the pads timed beside them; and on the two cells
  the change's own work, the validation, is 25% and 3% faster in the
  same binaries, the extra time lying in the instance's parse, whose
  code the change does not touch (`METRICS.md`, round 18; open
  question 22).
- **Decision (2026-11-12): round 17's form 11, the evaluator's
  functions laid together (branch `r17-laid`, `0836b58`), is merged
  under the maintainer's standing rule of 2026-11-11 over no loss
  cell,** by fast-forward. Because its score is positive in every
  scored layout of every core on the full sets (+78.8, +99.2 and +96.5
  on Zen 3; +65.2 and +67.2 on the A73; +56.9 and +90.3 on the A53) and
  under the next compiler on each (+96.3 in both layouts on Zen 3's
  full sets; +21.7 and +22.7 on the N2's routine sets); the merge's
  checks pass (the tests on both builds, the suite, both golden hashes,
  clippy, rustfmt, the dump of every error byte for byte master's); and
  of the 88 cells the floor and the guard flag in a scored layout (32
  on Zen 3, 5 on the A73, 51 on the A53) none has json-schema-check's
  own time more than 5% slower in two scored layouts of its core, so
  that none is a loss by the rule and none needs evidence of placement
  or an approval (`METRICS.md`, round 17). Recorded with the merge, as
  rows the rule does not count:
  - on the A53 the judged d16 binary runs the verdict rows of five
    root-level numeric keyword cases 8.5 to 15.4% slower than master
    and the f64 binary at master's level; the pad's build and one of
    two trial builds of the same source run them at master's level in
    d16. A level of about one build in two of this source, which no
    build of master showed; not explained;
  - two rows are more than 5% slower in both layouts of a core and are
    not flagged: the A73's `kw/all_of` invalid, total for the verdict
    (its validation is faster; alone the row runs at master's time in
    every build), and the A53's `kw/multiple_of_number` invalid,
    validation with every error (master's pad is as slow in the same
    sessions);
  - the round's first frozen form (`b628e97`) is not merged: three
    verdict cells on the A73, one tuning and two held-out, were losses
    of its own (a match of fewer than 13 runs of cases is a tree of
    compares on aarch64), and form 11 removes them.
- **Decision (2026-11-13, by the goals): `bench/baseline/<core>.txt`
  holds the cells of the latest goal table, and each goal table
  replaces them;** round 19's replace round 12's, which stay in the
  history (`0d79443`). Because the baseline was committed as the goal
  table's cells so that a goal table is compared with the last one
  (Decision 2026-11-07, `METRICS.md` round 12), and no score reads it,
  an A/B being judged within its own session. The noise files and the
  placement files are not part of it: they stay as rounds 12 and 13
  measured them (`AGENTS.md` has the spreads measured with the first
  goal table), and round 19's A/A, timed in its goal table's session as
  round 12's was, is read as a check alone (`METRICS.md`, round 19).
- **Decision (2026-11-14): lead 3's form G, the object keywords (branch
  `r20-objects-g`: form G `4f4ee6b` and a commit of comments only,
  `d67ac68`, seven commits on master), is merged under the maintainer's
  standing rule of 2026-11-11 over nine cells,** by fast-forward.
  Because its score is positive in every scored layout of every core on
  the full sets (+63.51, +88.27 and +73.24 on Zen 3; +60.32 and +61.77
  on the A73; +38.25 and +38.96 on the A53) and under the next compiler
  on each (+70.36 and +70.71 on Zen 3's full sets; +18.05 and +12.33 on
  the N2's routine sets); the merge's checks pass (the tests on both
  builds, the suite, both golden hashes, clippy, rustfmt, the dump of
  every error byte for byte master's, and a differential of 100,000
  random schemas; the commit of comments changes no instruction, its
  `.text` byte for byte the judged build's); and each of the nine cells
  that are losses by the rule of 2026-11-11, all tuning total rows on
  the N2 (`kw/multiple_of_number` invalid with every error on the A73;
  on the A53 `kw/any_of_multiple_types`, `kw/contains`, `kw/max_length`
  and `kw/type_multiple` invalid and `kw/items`, `kw/min_items` and
  `kw/pattern` valid with every error, `kw/min_length` invalid for the
  verdict), has evidence that it is placement and not the change's own
  code: in the same sessions the form's pad, a build of the same source
  placed otherwise, runs the row within 5% of master in at least one
  layout (`METRICS.md`, round 20). No held-out cell is a loss, and Zen 3
  has no loss cell.
- **Decision (2026-11-16, the maintainer): es-regex is pinned.**
  json-schema-check keeps a committed file, `es-regex.pin`, naming the
  es-regex commit it links; its merge's checks (the test `tests/pin.rs`)
  and its bench scripts (`bench/build.sh`) refuse to build when the
  linked es-regex is at another commit: the directory of the path
  dependency, as `Cargo.toml` names it, must be a git checkout at the
  pinned commit with its tracked files unchanged, or a `git archive`
  copy of it (its `.archive-commit`). Moving es-regex is then an
  explicit json-schema-check commit to the pin, judged as any change is.
  The check reads the dependency's directory from the manifest, so that
  nothing committed names a local path. The pin names `a8017de`, the
  commit round 22's judgement ended on. Because a path dependency on a
  checkout as it stands let es-regex's move of 2026-11-14 reach every
  later build of json-schema-check unjudged and untimed (`METRICS.md`,
  round 22).
- **Decision (2026-11-16, the maintainer): a loss an es-regex move
  causes by its own code is reworked in es-regex before it is
  accepted.** es-regex's proofs take priority, but such a loss is not
  assumed unavoidable: the proved code is first reworked in es-regex so
  that it stays proved (`tools/verus.sh proof` passing, every control
  caught) and loses nothing, for example by finding the code shape
  behind a difference in the compiled code and restoring master's code
  generation with a form the verifier still accepts; each rework is
  judged here the same way. The loss is accepted only if no proved form
  avoids it after a real attempt, and then it is brought to the
  maintainer with the evidence and one recommendation, not merged.
  es-regex's reworks go on an es-regex branch and reach es-regex's
  master only together with json-schema-check's move of the pin.
  Because the proofs come first, but speed is not given up without
  trying (goal 1), and an accepted loss is the maintainer's to see.
- **Decision (2026-11-16): round 22, the es-regex json-schema-check
  links moved from `394a744` to `a8017de`, is merged under the standing
  rule of 2026-11-11 over no loss cell.** Because no cell the floor or
  the guard flags is a loss by the rule on any core (181 on Zen 3, 37 on
  the A73, 20 on the A53); its score is positive in four of the seven
  scored layouts (Zen 3 +0.28 and +0.46 in f64 and l64, the A73 +7.03
  and the A53 +29.58 in d16), and the other three are within what builds
  of one behaviour score on those cores (Zen 3, d16, -3.36, master's pad
  -4.49 in the same session; the N2's f64, -0.35 and -0.07, where
  nothing of json-schema-check's moved and its own validate time is
  1.000 to 1.001); the next compiler is clean on every core (Zen 3's
  n23f by a control session, +3.04, after -2.13 in a session two thirds
  of whose loss lay on cases that run the same bytes at the same
  addresses in both binaries); the merge's checks pass on both
  architectures; and the code that changed costs nothing measurable in
  json-schema-check's own time on the cases that run it (`METRICS.md`,
  round 22). Its score was read, as written before the sessions, by the
  goals: the move is made for es-regex's proofs (goal 3) and runs
  master's work on every timed path, placed otherwise, so its score is a
  draw of placement; it passed where positive or not below the lowest
  score a build of one behaviour has had against its base on that core
  and set in the record.

## Open questions (the maintainer's to decide)

1. **`format` assertion:** whether it becomes an option, for which
   formats, and whether a benchmark ever turns it on (on both sides).
2. **The public name:** answered 2026-12-21: it stays `json-schema-check`, checked on crates.io at publication (Decisions). Asked: whether it stays
   `json-schema-check`.
3. **The licence:** answered 2026-12-21: `MIT OR Apache-2.0`, generated code free of conditions of this project's (Decisions). The metaschemas' BSD-3-Clause
   notice goes with any distribution either way.
4. **The output format:** answered 2026-11-04: lightweight error
   records with the message built when read, the content unchanged, and
   an option for the specification's standard output format
   (Decisions).
5. **The yardstick's configuration:** answered 2026-11-04: its defaults
   (Decisions).
6. **Which smalti-json build counts:** answered 2026-11-04: its opt-in
   build, with the default build measured beside it (Decisions).
7. **The SchemaStore pool was small** (regrown by stage 4c, below). 82
   of SchemaStore's 1,015 schemas declare draft 2020-12, and 9 qualified
   (JSON test instances, no pattern feature this validator refuses, no
   reference outside the tree): 5 in the tuning set, 4 held out (5
   cases), so the held-out guard rested on 5 cases. Answered in part on
   2026-11-04: the pool regrows with draft 7 and 2019-09 support
   (Decisions, "Drafts 7 and 2019-09 too"; stage 4c), which brings in
   the 906 schemas that declare draft 7 before the other rules. Regrown
   on 2026-11-06 (Decisions; open question 15): 482 schemas qualify, 9 of
   2020-12, 5 of 2019-09 and 468 of draft 7. Still open, each the
   maintainer's call: SchemaStore's YAML and TOML instances read by a
   YAML 1.2 reader (adds 59 schemas, 54 of them three versions each of 18
   Enonic XP schemas, so about 23 distinct ones, before the other rules),
   or another source of schemas with instances.
8. **`jsonschema`'s compile-time validators:** answered 2026-11-04:
   measured as a column, a yardstick only if the maintainer later says so
   (Decisions).
9. **The weight of the micro cases:** answered 2026-11-04: one combined
   cell per core and phase, pooling both modes, the floor per case
   (Decisions).
10. **The harness on the N2:** answered 2026-11-04: built natively there
    (Decisions); amended 2026-12-17: or on Zen 3 in the form
    that is the N2's own build byte for byte (Decisions).
11. **Drafts 4 and 6:** answered 2026-11-04: not supported (Decisions).
12. **The CPU flag of Zen 3's binaries:** answered 2026-11-04: every
    binary built as smalti-json's counted build is, with no `-C
    target-cpu=native` (Decisions).
13. **The noise of an A/B between two builds** (`METRICS.md`, rounds 4
    to 6; answered 2026-11-05, below).
    A cell's noise is its A/A spread, the same binary against a copy,
    but two builds of different code also place every function
    differently, `jsonschema`'s included, and a cell's ratio takes both
    sides from one binary. Step 2 of stage 4b changed no code that
    validates or parses (the same instructions retire per validation),
    yet scored between -1.2 and +0.7 by layout and core, with single
    cells 5 to 9% worse in two or three layouts, much of it
    `jsonschema`'s rows moving; under the next compiler, step 3's binary
    ran `jsonschema`'s verdict rows 22.5% faster than step 2's, which
    flagged most keyword cases' verdict cells while json-schema-check's
    own verdict time did not move. Step 5 broke the floor in all three
    scored layouts on the object keyword cases, whose code it does not
    change: the driver retires the same instructions in the same cycles
    on them, the loss survives moving the stack and the heap, and under
    the next compiler it falls from up to 22% to 1 to 3%; in the same
    sessions `jsonschema`'s unchanged code ran some held-out rows 4 to 5%
    faster in all three layouts. In round 6 it ran the held-out
    `k2f-styles` total rows 9 to 10% faster in all three layouts of one
    A/B, while json-schema-check's own time stayed within 1.1%. So the
    floor and the guard flag code placement as losses, the function and
    loop alignment layouts do not vary it enough to tell it apart, and
    the placement exception, as written (one layout only, or the same
    instruction count and absent in a further layout), covers neither a
    floor cell nor a placement that persists across layouts.
    Options: an A/A of two builds that differ only in code that never
    runs, as each cell's noise for A/Bs (a placement A/A); a floor or
    guard cell that the driver shows retiring the same instructions in
    the same cycles, and that the next compiler does not flag, counted
    as placement (the placement exception widened to the floor and to
    every layout); the floor and guard read on json-schema-check's own
    time as well as the ratio; or the rule as it stands, with such cases
    brought to the maintainer. Answered 2026-11-05: smalti-json's
    placement exception, the same on every core, for the floor and the
    guard (Decisions).
14. **No second parse after smalti-json's round 182** (`METRICS.md`,
    round 10; answered 2026-11-06, below). Every number decides
    exactly on smalti-json's default parse, so the second parse goes, and
    with it three of stage 1's public functions: `Schema::verdict`,
    `Output::needs_number_text` and `registry::exact_parse_options`. On
    Zen 3 it scores positive in every layout (`f4abb54`: +0.14 and +0.38
    in d16, +0.88 and +0.61 in f64, +0.80 and +1.24 in l64), the small
    keyword cases 5 to 7% faster in total and the two that parsed twice
    about 40%; on the N2 the A73 gains in d16 and is mixed in f64, and
    the A53 loses in d16 (-0.40 to -0.89) and gains in f64. The branch
    also carries a fix master needs too: a kept literal whose exponent
    is past the reader's cut (65,536) took a misread `f64`. With it, the
    A53 flags six to ten small keyword cases' every-error and total rows
    in both layouts, whose instructions do not change, which the
    placement rule (one layout only) does not cover. Options: merge it
    (the API change, the A53 cells taken as placement); keep the three
    functions as no-ops for callers (`verdict` always `Some`,
    `needs_number_text` always false) and merge the rest; take the
    exponent fix to master alone; or leave the branch. Answered
    2026-11-06: merged, the three functions removed and the A53 cells
    taken as placement (Decisions).
15. **The regrown sets' size and weight** (stage 4c; `METRICS.md`, round
    11; `bench/README.md`, "The sets"). Regrown by the procedure as
    written, the tuning set holds 406 cases (83 keyword cases, pooled into
    the micro cell, and 323 others) and the held-out set 299, from 482
    SchemaStore schemas (97% of them draft 7), against 91 and 5 before. A
    core's tuning cells go from 58 to 1,294, so the score, every cell
    weighing the same, leans on SchemaStore's schemas (the micro cell is 2
    of the cells, `jsonschema`'s other cases 48), and a session takes
    about nine times as long. The maintainer's rule (2026-11-07): keep the
    draft mix if it reflects use in the wild, else weigh the cells to
    match, which may not matter if the draft does not move performance.
    Measured: the same 163 schemas run as draft 7 and as 2020-12 take the
    same time on both sides (the ratio's change 1.000, its 10th and 90th
    percentiles 0.983 and 1.018); by draft, SchemaStore's cases differ by
    less than each spreads within itself; SchemaStore's catalogue declares
    draft 7 for 91.2% of its schemas of supported drafts, 2020-12 for
    8.3% and 2019-09 for 0.5% (the pool 97.1%, 1.9% and 1.0%), and weighing
    the cells to it moves SchemaStore's geometric mean `r` by under 1%.
    Proposed: the sets as they are, unweighted by draft, and shorter
    routine A/Bs (the unscored rows left out, a seeded subsample of
    SchemaStore's cases, or fewer samples per row), each with the whole
    sets for goal tables. Answered 2026-11-07: the sets as they are; the
    unscored rows left out of A/Bs outside goal tables and a seeded
    subsample for routine A/Bs (Decisions).
16. **New public items** (stage 4c; `METRICS.md`, round 11; Decisions,
    2026-11-06): `Schema::compile_as`, which reads documents without
    `$schema` as a given dialect (the suite's draft 7 directory needs it),
    and `registry::DRAFT_7` and `registry::DRAFT_2019_09`, the bundled
    metaschemas' URIs; `Schema::compile` now reads a document without
    `$schema` as the root's dialect. They are additions; nothing is
    removed or changed in type. Answered 2026-11-07: approved
    (Decisions).
17. **The noise of an A/B between two builds, on the regrown sets**
    (`METRICS.md`, round 13). A cell's noise is its A/A spread, the same
    binary against a copy. Two builds of different code also place every
    function differently, and with the regrown sets (1,294 tuning and
    1,192 held-out cells a core) that alone flags cells: a placement A/A
    (master against master with dead code in a cold function, the same
    routine A/B as a change's) flagged 19 floor and 38 held-out cells on
    Zen 3 in d16, 3 and 14 in f64, 1 and 5 in both; 9 and 18, 7 and 8, 1
    and 0 on the A73; 63 and 22, 15 and 7, 1 and 1 on the A53, while its
    score stayed within noise. Every change of round 13 flags cells in two
    or more layouts, as the rules count losses, and so needs the
    maintainer's approval, whatever it does. Options: the placement A/A's
    flags as the bar (a change is clean where it flags no more cells, or
    no other cells, than two builds of the same behaviour do); a flagged
    cell counted as a loss only when it is flagged in every layout of a
    core, or in two sessions; the floor and the guard read on
    json-schema-check's own time beside the ratio, with an instruction
    count for each flagged case; or the rule as it stands, each change
    brought to the maintainer with its flagged cells.
    Answered 2026-11-08 and 2026-11-09 (Decisions): a cell's loss in the
    placement A/As counts as its noise up to a bound, and the bound is
    10%, the same on every core, set from six placement A/As
    (`METRICS.md`, round 13); the placement exception keeps covering the
    floor as well as the guard.
18. **Round 14's rework of change 1** (`METRICS.md`, round 14; branch
    `r14-q5`, `a56e208`). It is not merged, because the floor and the
    guard are not clean as the rules are written. The rework scores +67
    to +68 on Zen 3, +53 to +60 on the A73 and +36 to +41 on the A53 on
    the full sets, +58 to +59 under the next compiler, with
    json-schema-check's own validate time on the tuning set 0.94 to 0.97
    of master's for the verdict and 0.90 to 0.95 with every error, and
    none of form 8's 103 losses of its own. 64 of its cells fail the
    placement exception (37 on Zen 3, 5 on the A73, 22 on the A53): 39
    on the instruction count, which a change that removes instructions
    cannot keep, 25 on two layouts, another layout or another core. By
    own time 47 are within 5% in every scored layout, 13 are slower in
    one layout, and 4 in both layouts of the A53: the total rows with
    every error of `kw/minimum`, `kw/maximum`, `kw/exclusive_minimum`
    and `kw/exclusive_maximum`, valid, 12 to 13% (d16) and 18% (f64).
    Those four are a floor break under the bound of 2026-11-08. The
    same cases' validate rows are faster in the same binaries; a total
    row adds the instance's parse, which the change does not touch;
    change 2's d16 binary, which holds all of the rework, has the four
    rows at master's level; and round 13's placement builds, which
    behave as master does, lose 12 to 24% on the same four rows in both
    layouts in two of their twelve sessions, one of them a pair of
    binaries that is level in its other session.
    Recommended: merge `r14-q5` into master over the 64 cells, the four
    A53 total rows recorded as approved losses. Because the rework gives
    form 8's gain and more without its losses; and because the four
    rows' loss does not follow the change's code, being absent from a
    build that holds all of it and present in builds that hold none of
    it, so that a further rework would only draw the same rows again.
    Change 2 (`r14-callb`, `8d10b9b`) is not part of the question: it
    loses under the next compiler on the A53 and stays parked for a
    rework (stage 6, above), unless the maintainer decides otherwise.
    Answered 2026-11-11: merged as recommended (`51e0019`), the four
    A53 total rows recorded as approved losses (Decisions).
19. **The placement exception read by own time** (`METRICS.md`, round
    14, "A proposed reading of flagged cells by own time"). **Proposed
    in round 14, not applied then; answered 2026-11-11, at the end of
    this item.** The rule proposed: a flagged cell is a loss of the change
    if, and only if, json-schema-check's own time on that cell's row is
    more than 5% slower than the baseline's in two or more of that
    core's scored layouts (d16, f64 and, where it is measured, l64); own
    time is the row's time on json-schema-check's side alone, the
    median over the session's runs of each run's median, after over
    before; every other flagged cell is placement, recorded with its
    own times, and needs no approval. It would replace the placement
    exception's conditions (the loss in one layout only with the core's
    other layouts flat or positive, the other cores clean on the case,
    and the loss in d16 or the same instruction count with the loss
    absent under n23f) and the clause that a loss in two or more layouts
    of a core stays a loss; which cells are flagged (the noise rule and
    the bound of 2026-11-09, the floor's 5% and the guard's 3%) and the
    score would stay as they are. Because two changes in a row (lead 2a,
    the rework) went to the maintainer on cells that fail the
    exception's tests with no loss by own time in two layouts: the
    same-instruction-count test cannot hold for a change that removes
    work, and the other-cores clause trips by chance on the full sets.
    Calibrated on what is measured: on round 13's twelve placement A/A
    sessions, judged leave-one-out, a build of the same behaviour is a
    loss on 46.2, 31.3 and 42.8 cells an A/A on the full sets (Zen 3,
    A73, A53) by the exception as it stands, 93 of the 120 by the
    other-cores clause, and on 0.33, 0.17 and 2.17 by the proposed rule
    (0, 0 and 2.5 on the routine sets); of form 8's 415 flagged cells it
    counts 103 as losses, the same 103 round 13 counted, none excused;
    of this round's rework it counts 5, the four A53 total rows of
    question 18 and a fifth of their kind, so those rows would stay the
    maintainer's under it, as the same rows of two placement sessions
    do; of change 2 it counts the same two cells.
    Answered 2026-11-11: adopted as worded here, in place of the
    placement exception's conditions; which cells are flagged, the
    score and the next-compiler rule are unchanged (Decisions;
    `AGENTS.md`, "Placement").
20. **`ecma::translate`** (`METRICS.md`, round 16). The public function
    that translated an ECMA-262 pattern into regex-lite's syntax has
    nothing to feed once es-regex is behind `ecma::Pattern`; removing a
    public item is the maintainer's. Recommended: remove it, since the
    validator is unpublished and the function would keep a second
    reading of ECMA-262's syntax in the crate. Answered 2026-11-11:
    removed (Decisions).
21. **Round 16's merge** (`METRICS.md`, round 16; branch `e4m`). The
    form scores +161 to +181 in every scored layout of every core, is
    positive under the next compiler on each, and has no held-out loss;
    but seventeen tuning cells are losses by the rule of 2026-11-11,
    seven on Zen 3 and ten on the A53, so the floor is not clean and the
    merge is the maintainer's. None of the seventeen is the change's
    work by what was measured: six keyword rows on Zen 3 change level
    with the offset of the work's stack, in master's build as in the
    form's; one total row there is level in two other builds of the
    form's source; the A53's ten are small total rows that builds of
    master's own behaviour move as far in the same sessions. With it,
    the cost of compiling, 7.9 times regex-lite's on the tuning set's
    patterns. Answered 2026-11-11: merged over the seventeen cells as
    approved losses, on the condition, met, that no A53 cell be the
    change's own; the compile-time cost accepted (Decisions).
22. **Round 18's merge** (`METRICS.md`, round 18; branch `r18-call`,
    `8d724b5`, one commit on master). Change 2 on round 17's chooser:
    two calls a schema object, `eval` only a chooser, a `true` or
    `false` root decided before an evaluator is built. It scores +15.06,
    +6.27 and +9.74 on Zen 3, +14.26 and +17.44 on the A73 and +11.31
    and +26.68 on the A53, and is positive under the next compiler on
    each (+7.92 and +10.91; +3.74 and +8.43); json-schema-check's own
    validate time on the tuning set is 2 to 4% under master's on every core
    (on the held-out set 0.6 to 3.9%);
    the merge's checks pass, and the dump of every error and a
    differential of 100,000 random schemas show nothing reported
    changes. Of 13 cells that are losses by the rule of 2026-11-11,
    eleven follow the build by the pads timed beside them (ten on the
    A53, one held-out on Zen 3). Two tuning cells on the A53 follow the
    change by the reading written before the sessions, where the form's
    pad is slow on them too and master's pad is not:
    `kw/boolean_false` invalid's total with every error (1.129 and
    1.109; the form's pad 1.141 and 1.082, master's pad 0.967 and 0.964)
    and `kw/one_of` valid's total for the verdict (1.135 and 1.176; 1.169
    and 1.070, 1.047 and 1.011). Under that reading a tuning cell that
    follows the change blocks a merge under the standing rule, so the
    merge is the maintainer's. Both are small total rows: the part the
    change touched, the validation, is 25% and 3% faster in the same
    binaries, and the extra time lies in the instance's parse, which
    the change does not touch. Run alone, every build of the form's
    source is 7 to 12% faster than master on the first; on the second,
    two of five builds of the form's source are at master's level and
    the others 6 to 13% above it, as builds of master's own code range
    from master's level to 8% above. Recommended: merge `r18-call` over
    the two cells, recorded as approved losses, because the change gives
    its gain on every core and in every layout without a loss in its own
    code, the two rows' extra time is the parse's and follows where a
    build's functions fall, and no further form of the change could move
    it. Answered 2026-11-12: merged over the two cells (Decisions).
23. **Round 21's merge** (`METRICS.md`, round 21; branch `r21-frame-f`:
    form F `83ab873` and a commit of comments only, `ec421ac`, seven
    commits on master). Lead 2, the reporting evaluator's frame: the
    marks kept only where a subschema's ops' ranks fall, the reporting
    loop inlined in the frame, `child` inlined in every caller of the
    reporting evaluator; the verdict's evaluator is instruction for
    instruction master's on both architectures. It scores +66.43, +57.17
    and +60.47 on Zen 3, +51.15 and +52.14 on the A73 and +46.61 and
    +40.68 on the A53, and is positive under the next compiler on each
    (+51.97 and +67.04; +15.64 and +14.37); json-schema-check's own
    validate time with every error on the tuning set is 0.863 to 0.865
    of master's on Zen 3, 0.878 and 0.887 on the A73 and 0.899 and 0.904
    on the A53, the verdict's at master's; the merge's checks pass on the
    branch's tip, and the dump of every error and a differential of
    100,000 random schemas show nothing reported changes. Of 14 cells
    that are losses by the rule of 2026-11-11, 13 have evidence of
    placement: Zen 3's held-out verdict row runs master's code and is at
    master's level in a control session, and twelve on the N2 follow the
    build by the pads timed beside them. One A53 tuning cell follows the
    change by the reading written before the sessions, where the form's
    pad is slow on it too and master's pad is not:
    `kw/any_of_multiple_types` valid's total with every error (1.168 and
    1.114; the form's pad 1.091 and 1.137, master's pad 1.022 and
    0.994). Under that reading a tuning cell that follows the change
    blocks a merge under the standing rule, so the merge is the
    maintainer's. It is a small total row: the part the change touched,
    the validation, is 32% faster in the same binaries (221 to 151 ns),
    and the extra time lies in the instance's parse, which the change
    does not touch; master's own binary runs the row at 810 ns in the
    judged session and at 992 in the screening's routine session, where
    the form ran it at 0.774 of master's; under the next compiler the
    form runs it at 0.744, and alone both builds of the form's source at
    0.956 and 0.987. Recommended: merge `r21-frame-f` over the one cell,
    recorded as an approved loss, because the change gives its gain on
    every core and in every layout without a loss in its own code, the
    row's extra time is the parse's and follows the build and the
    session, as round 18's two cells did (merged by the maintainer's
    decision, 2026-11-12), and no further form of the change could move
    it. Answered 2026-11-14: merged over the one cell (Decisions).
24. **Round 23's merge** (`METRICS.md`, round 23; branch `r23-objects-i`:
    form I `b723e43` and a commit of comments only, `444d2e5`, five
    commits on master; the record on `r23-record`). Lead 3's remainder:
    the verdict's `object_required` decides a member without patterns in
    its pass, and the verdict's passes compare a name over 16 bytes by
    words inline, so that their lookup holds no call; the reporting
    evaluator's code is master's instruction for instruction on both
    architectures. It scores +14.51, +16.94 and +15.43 on Zen 3, +15.18
    and +22.87 on the A73, -4.39 (d16) and +36.19 (f64) on the A53, and is
    positive under the next compiler on each (+6.56 and +6.62; +4.51 and
    +5.52); json-schema-check's own validate time for the verdict on the
    tuning set is 0.955 to 0.971 of master's on Zen 3, 0.953 and 0.955 on
    the A73 and 0.957 and 0.954 on the A53 (the held-out set 0.940 to
    0.956), with every error at master's; the merge's checks pass on the
    branch's tip on both architectures, and the dump of every error and
    a differential of 100,000 random schemas show nothing reported
    changes. Two conditions of the standing rule are not met, both on
    the A53. Its d16 score is negative through the total rows alone (the
    validate cells +18.78, the total cells -23.17), where master's own
    pad scores -29.16 against master in the same session (its total
    cells -29.67): master's d16 binary draws the fast level of the A53's
    small total rows, which its pad and every build of the form's source
    miss. And of 20 cells that are losses by the rule of 2026-11-11, one
    A53 tuning cell follows the change by the reading written before the
    sessions, where the form's pad is slow on it too and master's pad is
    not: `kw/any_of_multiple_types` invalid's total for the verdict
    (1.221 and 1.263; the form's pad 1.192 and 1.270, master's pad 1.001
    and 1.014). Under that reading a tuning cell that follows the change
    blocks a merge under the standing rule, so the merge is the
    maintainer's. It is a small total row: its validation runs master's
    instructions at master's time in the same binaries (119 ns in every
    build), the extra time lies in the instance's parse, which the change
    does not touch, and alone the form runs the row at 0.968 of master's.
    The other 19 loss cells follow the build by the pads timed beside
    them. Recommended: merge `r23-objects-i` over the A53's d16 score and
    the one cell, recorded as an approved loss, because the change gives
    its gain for the verdict on every core and in every layout without a
    loss in its own code, the d16 score is master's draw of the A53's
    total rows (its pad's score there is lower still), and the cell is
    round 18's and round 21's case (merged by the maintainer's decision,
    2026-11-12 and 2026-11-14), which no further form of the change
    could move. Answered 2026-11-17: merged over the d16 score and the
    one cell (Decisions).
25. **Round 26's merge** (`METRICS.md`, round 26; branch `r26-e-kf`:
    `80c40c7`, `f76bfba`, `cae3349`, `e405f19` and `f99c731` on
    `f4ec320`, the last a commit of comments; its pad `r26-e-kfp2`).
    Lead 4, the verdict's frame: `is_valid` ends the verdict's evaluator
    without dropping its report vectors, which nothing fills (A3), and
    the verdict's frame below the root checks a leading `type` itself,
    without a call of `op` (D1 in `framed`); the reporting evaluator's
    code is master's instruction for instruction on both architectures.
    Its weighted score is positive in every scored layout (+11.48 in
    d16, +5.51 in f64, +9.40 in l64; each core's own score positive in
    each of its layouts: Zen 3 +8.50, +1.95, +9.40, the A73 +10.59,
    +9.15, the A53 +3.35, +12.75), no cell blocks (Zen 3's one loss by
    own time follows the build by the pads; the A73's 8 and the A53's 9
    flags are placement), and the next compiler's n23 is +4.68 (every
    core positive). Its own validate time for the verdict on the tuning
    set is 0.97 to 0.99 of master's on SchemaStore's valid instances,
    0.96 to 0.98 on its invalid ones and 0.92 to 0.95 on the keyword
    cases, on every core, with every error at master's; the merge's
    checks, the dump of every error and a differential of 100,000 random
    schemas show nothing reported changes. One condition is not met:
    n23f's weighted score, Zen 3's alone under the next compiler with
    every function aligned to 64 bytes, is -0.0246, and a change that
    loses under the next compiler is rejected or reworked unless the
    maintainer decides otherwise. There kf's own validate time is
    master's on SchemaStore's valid instances (1.003), 0.982 on its
    invalid ones and 0.940 on the keyword cases, and builds of one
    behaviour scored -5.93 to +4.27 against each other in the same
    sessions (master's pad -5.93 against master in n23f itself).
    Recommended: merge `r26-e-kf` over n23f's -0.02, recorded as an
    approved next-compiler result, because the change gains on every
    core in every scored layout and in n23 without a blocking cell, and
    n23f's score is a zero by every measure the round has of its noise
    and kf's own time there is level or faster on every group: not the
    register-allocation luck the next-compiler rule exists to catch. The
    merge itself is a rebase of the five commits onto master's record
    and a check that the build's `.text` is the judged build's (round
    25's form e was merged so). Answered 2026-11-19: merged over n23f's
    -0.02, recorded as an approved next-compiler result (Decisions).
26. **A smalti-json accessor for a value's subtree size** (`METRICS.md`,
    round 27; `FINDINGS.md`, 10). Round 27's verdict first checks a
    child by the verdict's evaluator before reporting it, which pays on
    a large child and costs on a small one; its best gate is the number
    of values in the child's instance (itself, each member's name and
    value, each item, and theirs). smalti-json keeps that number for
    every container (its skip distance) and exposes it for a whole
    document alone (`Document::node_count`); a read-only accessor
    (`Value::subtree_len`, say: the skip distance, 1 for a scalar) would
    make the gate one load. It changes no reader or arena code, so
    smalti-json's proof gate would not apply, but it is an API change.
    Counted with the public iterators instead, the gate cost small
    instances 10 to 29% on Zen 3 and took most of the gain. With the
    accessor, round 27's measurements bound what the gate could give:
    SchemaStore's valid instances with every error at 0.91 to 0.93 of
    master's validate time on Zen 3 (0.93 and 0.94 on the N2 cores),
    against 0.81 to 0.83 for the verdict first with no gate, the
    invalid group at master's level, and the large invalid instances
    still 5 to 10% slower in both layouts (form c's gate), which the
    round's gate on invalid instances and the floor would flag; small
    valid instances lose their gain under any gate that spares small
    invalid ones. Recommended: no accessor for this lead, and no round
    of it now, because its best case is a third to half of the record's
    gain on one group of every-error rows, with losses on large invalid
    rows that would stop it or bring it back as a floor break; the lead
    is recorded, and the accessor is worth adding if another use needs
    it. Answered 2026-11-19: no accessor and no round of this lead now
    (Decisions).
27. **smalti-json's document access** (`METRICS.md`, round 31, lead 1;
    `FINDINGS.md`, 11). By round 31's profile smalti-json's code is
    24%, 23% and 22% of json-schema-check's verdict time on Zen 3, the
    A73 and the A53 (15 to 17% with every error), level in absolute
    time since round 19, and the largest estimate of the validate gap
    on Zen 3 and the A73: 39%, 34% and 27% at serde_json's cost. Read by
    instruction on Zen 3: the key's slice (`str_at`: the two
    character-boundary tests of a `&str` and its two bounds checks) is
    5.3% of the verdict's samples, the bounds-checked node read 5.2%,
    the type match (`value_type`'s jump table, which the evaluator
    matches again) 3.7%. What round 19 named, a member's type with its
    key and a key without its `&str` checks, touches the key's slice and
    the type match: 23%, 22% and 15% of the gap if all of their time
    went, 14%, 17% and 13% for their compares, branches and selects
    alone; the node read's bounds check, which only an unchecked read
    removes (`unsafe` in smalti-json's opt-in build, under its proof
    gate), 4 to 6%. Each is a public API in smalti-json, kept once
    smalti-json is published (the reason given for open question 26).
    Recommended: a prototype of the safe part on a smalti-json branch (a
    member iterator that yields each key's bytes with its value's type
    tag, and a type read the caller can index with), measured by an A/B
    of json-schema-check on it, both cores and the full sets, before
    any API is committed; the unchecked read left out. Because the safe
    part is the largest single estimate of the gap and needs no
    `unsafe`, while its worth is better measured than estimated before
    a public API is added for it; and the unchecked read is new `unsafe`
    with a proof for 4 to 6% of the gap at most.
    **Answered in part 2026-11-23: prototype approved and measured; the
    API is the maintainer's** (`METRICS.md`, round 38; smalti-json's
    branch `q27-access`, its round 183; json-schema-check's branches
    `q27-use`, `q27-v3` and the control `q27-int`). The prototype
    (`Value::members()`, each `Member` a key's bytes without the `&str`
    checks and its value's type from the tag already read;
    `Value::type_index()`, a type read by one load from a table) was
    used three ways and measured apart. The type index as a table index
    cut instructions and lost time: every keyword case 2 to 7% slower on
    both cores (a chain of dependent loads where the jump on the type
    was predicted); not judged. The member iterator with every type read
    as before (v3), judged on the full sets: weighted +24.29, +14.81 and
    +0.07 in d16, f64 and l64, +10.12 and +9.01 under the next compiler;
    SchemaStore's verdict 3 to 6% faster on Zen 3 (under 1% in l64) and
    1.4 to 3% on the A73, every error level on Zen 3 and up to 1.4%
    faster on the A73; one held-out cell (`ss/treefmt` invalid, its
    verdict 7.7% and 6.6% slower in f64 and l64) a loss of the change.
    A quarter to a half of v3's screening score on Zen 3 and 57% on the
    A73 is the control's, the integer test of `type` called out of line,
    a change of json-schema-check alone; the member iterator's own share
    is 1.5 to 3.6% of SchemaStore's verdict time on Zen 3 and under 1% on
    the A73, at the edge of the screenings' noise. Recommended: no API
    in smalti-json now; the integer test judged as json-schema-check's
    own change first, then the member iterator alone (without the type
    index) measured again on it, and proposed only if it then clears the
    noise. Because the type index makes this caller slower, the member
    iterator's own gain is small and at the edge of noise while a public
    API is kept once smalti-json is published, and the larger part of
    the measured gain needs no API.
    **Answered 2026-11-24 (the maintainer's): no API in smalti-json
    now; the recommended order is taken** (Decisions, 2026-11-24).
    **Step 1 judged (2026-11-24)** (`METRICS.md`, round 40): the integer
    test out of line, on the full sets: weighted +13.13, +2.76 and +0.15
    (+3.97 and +2.47 under the next compiler); its gain is the verdict's
    in Zen 3's d16 (SchemaStore's 3%) and on the A73 (1 to 2%), level in
    Zen 3's f64 and l64 (round 38's f64 screening gain was master's binary
    drawing slow); not merged over one tuning cell that follows it (open
    question 29). Step 2 waits on that answer: measured on the change if
    it is merged, else with the change's binaries as a third build in
    every session, the iterator's own part read as v3 over the change.
    **Step 1 on the new master (round 43):** made again on master after
    round 42, its gain was gone (SchemaStore's verdict 1 to 2% slower in
    Zen 3's d16, level in f64 and on the A73): not judged, not merged
    (open question 30), on which step 2 waits.
    **Step 2 (round 44, 2026-11-25), taken against master as open
    question 30 recommends** (`METRICS.md`, round 44; branches `r44-mem`,
    `r44-mem-b` and `r44-mem-c`): the member iterator alone (round 38's v3
    without the integer test) made again on master `59daf7d`. Sized on
    round 42's judged null pairs with round 38's measured shares of its
    own step, it cleared in f64 and l64 (+8.92 and +3.03 against 2.57
    and 2.15) and not in d16 (-2.34 against 6.80). Screened against
    master, its step is inside the same sessions' nulls in both of Zen
    3's layouts (scores
    -0.91 and -2.02 in d16, +0.43 and -0.24 in f64; the A73 +0.38 and
    +0.68): SchemaStore's verdict 1.7 to 2.3% faster on Zen 3 and 1 to 2%
    on the A73, as round 38 measured the step on the old master, and
    every error 1 to 2.6% slower on Zen 3, where the reporting pass makes
    each key's `&str` anyway. Its use also deepens the verdict's member
    pass by 16 bytes a level on x86-64, so that the verdict needs 32 KiB
    more than master at the depth bound, which the stack bar refuses. Not
    frozen, not judged. A form with the iterator in the verdict's passes
    alone sized clear in f64 and l64 (+6.49, +6.20 and +4.40 against
    6.80, 2.57 and 2.15) and, built, kept the same frame: refused by the
    stack bar, not screened. Its third form, the verdict's member pass
    choosing its loop once an object by whether it has
    `patternProperties` (`afce5ed`), keeps every frame at master's,
    passes the stack bar, was screened above the nulls in Zen 3's f64,
    frozen and judged on the full sets: weighted +7.88, +13.08 and +5.48
    in d16, f64 and l64 (+14.72 and +16.19 under the next compiler),
    SchemaStore's valid instances' verdict 2.1 to 3.4% faster on both
    cores and every error level to 0.9% faster; but a fixed cost of about
    a nanosecond on each small object makes SchemaStore's smallest invalid
    validations 5 to 10% slower, eight tuning cells and five held-out ones
    following the change, and d16's score lies inside its nulls (8.05).
    Recommended: close the question with no document-access API in
    smalti-json; the prototype stays on its branch `q27-access` and
    `FINDINGS.md`'s item 11 a recorded gap. Because the decision of
    2026-11-24 proposes the iterator only if it clears the noise, and by
    the rule written before timing it does not: the form that keeps the
    stack bar loses held-out cells with the change, which the held-out
    guard refuses, and its score in d16 is the nulls' size; the iterator's
    own gain, 2 to 3% of SchemaStore's verdict time on both cores, is what
    round 38 measured, and reaching it costs the evaluator a split pass
    and a fixed cost on small objects; while an API is kept once
    smalti-json is published.
    **Answered (2026-11-25, the maintainer):** closed as recommended, with
    no document-access API in smalti-json (Decisions, 2026-11-25): the
    prototype stays on smalti-json's branch `q27-access` (`c4b1fca`),
    smalti-json's master untouched, and `FINDINGS.md`'s item 11 a recorded
    gap; stage 6's lead 1 closed in its API part, the unchecked node read
    left on it as a reserved item (new `unsafe` in smalti-json, proposed
    with a measured ceiling and a proof plan before it is built).
28. **Round 35's form c over one tuning cell** (`METRICS.md`, round 35;
    branch `r35-c-fail`: `824a4d1` and `27c552e`, round 34's two
    commits, and `0599df2` on master `eb6dfa5`; its pad `r35-c-pad`).
    Lead 3, the reporting evaluator's frame: a leading `type` decided
    with its section by one match in the reporting frame, `scalar_kept`
    checking its ops before it reports, and the failure paths round 34
    lost on reworked. Its weighted score is positive in every scored
    layout (+21.12 in d16, +17.33 in f64, +13.53 in l64) and under the
    next compiler (+14.15, +12.98), no tripwire fired, no held-out cell
    is a loss, and the checks, the differential and the stack bar pass;
    SchemaStore's every error runs at 0.96 to 0.97 of master's validate
    time for valid instances and 0.96 to 0.99 for invalid ones on Zen 3
    and the A73, the verdict level. One tuning cell follows the change by
    the pads: `kw/pattern_properties`' invalid instance with every error,
    6 and 8% slower in f64 and l64 (10 to 12 ns of 157), which the floor
    reserves to the maintainer. Its cost is the failure's second entry: a
    `type` alone that fails is checked, then reported through
    `scalar_report`, whose loop takes six saved registers and a frame of
    0xe8 bytes. Form d (`r35-d-last`, `89f7efc`, on c) reports a failure
    whose op is the subschema's last for the instance's type without
    that loop; by its count the case runs 2,324 instructions against
    master's 2,343 (c 2,385), and the keyword cases' invalid instances
    0.999 of master's (c 1.010); its checks pass; it is not timed.
    Recommended: no approval of the floor break now; form d judged on
    the full sets as the next round, and merged if clean. Because d's
    count takes the cell under master's while it keeps c's gain
    (SchemaStore's valid instances 0.970 of master's instructions against
    c's 0.969), so that the cell need not be approved at all, and because
    a judgment of d against a master that already held c would score
    only d's own part, inside the null spread (Decision 2026-11-20),
    leaving the cost where it is; c is approved as it stands only if d
    fails its judgment for reasons of its own.
    **Moot (2026-11-21):** form d was judged on the full sets and merged
    (`METRICS.md`, round 36; Decisions, 2026-11-21); it runs the cell at
    master's own time (1.001, 0.992 and 1.008 in d16, f64 and l64), so
    that no floor break is merged and no approval is asked for.
29. **Round 40's change over one tuning cell** (`METRICS.md`, round 40;
    branch `r40-int`, `3e445ee` on `c1198db`, its pad `r40-int-pad`;
    form b `r40-b-verdict`, `0220ccd`). Open question 27's step 1: the
    integer test of `type` called out of line. Its weighted score is
    positive in every scored layout (+13.13 in d16, +2.76 in f64, +0.15
    in l64) and under the next compiler (+3.97, +2.47); no tripwire
    fired, no held-out cell is a loss of the change, and the checks, the
    differential and the stack bar pass. SchemaStore's verdict runs at
    0.969 and 0.977 of master's validate time on Zen 3 in d16, at
    master's time in f64 and l64, at 0.978 to 0.998 on the A73; the
    verdict's stack need at the depth bound is a quarter under master's
    (9,160 KiB against 12,728 summed over the probe's schemas), its
    `.text` 12 KB smaller. One tuning cell follows the change by the
    pads: `kw/contains`' valid instance with every error, 6.0, 6.6 and
    7.6% slower by own time in d16, f64 and l64 (2 ns of 30), which the
    floor reserves to the maintainer. The case has no integer test in
    it; it is level under the next compiler (0.973, 0.986), faster on
    the A73 (0.970), and, timed alone in a process that runs that case
    only, at master's time (0.994 and 0.990 in d16 and f64): the 2 ns
    appear only inside the whole set's process. Form b, the test out of
    line in the verdict's evaluator alone (the reporting evaluator, which
    runs the case, inline as master), was built and read: its verdict is
    the change's instruction for instruction; read from round 40's
    sessions it would score +12.73, +1.36 and +0.06; timed alone it runs
    the cell at master's time, as the change does (0.992 and 0.984), so
    that only a judged round could tell whether it removes the draw.
    Recommended: approve the cell as a recorded loss and merge the change
    (made again on master with the same tree, its builds checked byte for
    byte against the judged ones, as round 36's merge was). Because the
    loss is 2 ns on one keyword case's valid instance with every error,
    in code that runs no integer test, under one compiler on one core and
    only inside the whole set's process; the change passes every other
    rule, d16's score far outside its nulls; form b would cost a judged
    round (about eight machine-hours) for an expected score about zero in
    l64 and cannot be shown beforehand to remove the cell; and step 2's
    member iterator holds the same test (round 38's judged v3 drew the
    same cell, 1.061 to 1.090), so that with the change merged step 2
    measures the iterator's own part against master directly.
    **Answered (2026-11-25, the maintainer):** the cell approved as a
    recorded loss, up to the size round 40 measured, and the change to be
    merged (Decisions, 2026-11-25). Round 42 moved master (round 41's
    form d merged), so that round 40's judged builds no longer match a
    master with the change on it: the change is made again on the new
    master (it merges onto round 42's commits without a textual conflict)
    and judged in a round of its own, round 43, under the merge's rules
    but for this cell.
    **Round 43 (2026-11-25):** made again on master `f3121c3` (`r43-int`,
    `88d7021`), sized on round 42's judged null pairs and screened: its
    step over master negative in both of Zen 3's layouts; not frozen, not
    judged, not merged (`METRICS.md`, round 43; open question 30).
30. **Round 40's change on master after round 42** (`METRICS.md`, round
    43; branch `r43-int`, `88d7021` on `f3121c3`, its pad `r43-int-pad`,
    `c9c8edc`). Open question 29's answer approved the change and its one
    tuning cell, to be judged again on the new master. Made again there,
    it passed the merge's checks and the dump of every error, and it takes
    on the new master what it took on the old one: the same functions
    changed, the same frames of the verdict's recursion path (`framed`
    0x18 bytes below its pushes against master's 0x58; on aarch64 96
    against 144), and the same instructions removed (SchemaStore's
    verdict 0.998 and 1.000 of master's, counted). Its time does not
    follow: screened against master, SchemaStore's verdict runs at 1.010
    to 1.023 of master's validate time in Zen 3's d16 (round 40's
    screening on the old master: 0.970 to 0.995), 0.992 to 1.003 in f64
    and 0.994 to 0.998 on the A73 (0.977 to 0.991); scores -2.95 and
    -1.75 in d16, below the same session's nulls, -0.23 and -1.33 in f64,
    +0.15 and +0.50 on the A73. By the gates written before timing it was
    not frozen, and so not judged or merged; the approved cell ran at
    master's time (1.001 to 1.008). Why the gain is gone is a hypothesis,
    not located by counters: form d made the verdict's frame choose each
    op in its loops, which the call out of line now meets, or round 40's
    d16 gain was its builds' placement as much as their frames.
    Recommended: close step 1 of open question 27 without the change
    (`r43-int` kept as a branch, the approval of 2026-11-25 left unused),
    and take step 2 against master as it is: the member iterator's use
    without the out-of-line test, made again on master, sized on round
    42's null pairs and screened against master before anything is
    judged, the API proposed only if it then clears the noise. Because on
    master as it is the change's screening scores Zen 3's d16 below its
    nulls and f64 at or under them, while the merge test needs every
    scored layout positive, so that a judged round (about eight
    machine-hours) would be spent on a form expected to fail it; and
    because round 40's plan measured the iterator on top of the test only
    to read the iterator's own part, which against master alone is read
    directly, without a test whose effect now depends on the frame around
    it.
    **Round 44 (2026-11-25):** step 2 was taken against master as
    recommended (`METRICS.md`, round 44; open question 27): as round 38
    used it, inside the nulls and refused by the stack bar; in a form
    that keeps the stack bar, judged and held back by five held-out
    cells that follow it. Step 1's closing, this question, is unchanged
    by it.
    **Answered (2026-11-25, the maintainer):** step 1 of open question 27
    closed without the change, as recommended (Decisions, 2026-11-25):
    `r43-int` stays a branch, and the approval of `kw/contains`' cell
    (open question 29) is left unused.
31. **Round 45's form f over one tuning cell** (`METRICS.md`, round 46;
    branch `r45-seen-f`, `948cbce`, its pad `r45-seen-f-pad`, `84ba91c`;
    on master `1c7cc12` as `r46-f-merge`, `592054e`). Lead 4, the object
    keywords' remainder: an object's seen slots in one word for a spec of
    at most 64 names, every member decided without the spec's flags, each
    object pass chosen by a function that saves no register. Frozen from
    round 45's measurements and judged on the full sets: its weighted
    score is positive in every scored layout (+6.04 in d16, +19.74 in f64,
    +11.76 in l64; f64 and l64 far outside the same sessions' nulls, d16
    inside master's pad's, -7.17 to +6.11) and under the next compiler
    (+16.10, +17.25); no tripwire fired, no held-out cell is a loss of the
    change, and the checks, the code read on both architectures, the
    differential and the stack bar pass. SchemaStore's verdict runs at
    0.953 to 0.986 of master's validate time on Zen 3 in every layout and
    under both compilers and 0.956 to 0.996 on the A73, every error 0.980
    to 0.998 and 0.976 to 0.989, tuning and held-out alike; round 44's
    held-out loss, the smallest objects' invalid verdict, at 0.88 to 0.92.
    One tuning cell follows the change by the pads:
    `kw/multiple_of_integer`'s valid instance, its verdict 6.6, 4.8 and
    5.1% slower by own time in Zen 3's d16, f64 and l64 (1.2 ns of 20),
    the form's pad as slow and master's at master's time, which the floor
    reserves to the maintainer. The case is `multipleOf` on an integer: no
    object pass runs in it and form f executes master's instructions on it
    (350, counted); it is 1.8% and 0.2% slower under the next compiler and
    level on the A73; its invalid instance 3.7% slower, within the bound.
    Unlike round 40's cell (open question 29) it keeps its loss timed
    alone, in a process that runs that case only (1.058, 1.053 and 1.044;
    master's pad 0.991 to 1.006), so that the 1.2 ns lie in where form
    f's binaries, both of its builds and its pad, place the case's code: a
    hypothesis, not located by counters. Round 45's screening drew it
    already (1.063 and 1.061 in d16, 1.049 and 1.048 in f64), forms b and c
    not (1.001 to 1.028).
    Recommended: approve the cell as a recorded loss, up to the size
    measured here (6.6, 4.8 and 5.1% by own time in Zen 3's d16, f64 and
    l64), and merge form f: its four commits made again on master with
    this round's record (the same source trees), its builds checked byte
    for byte against the judged ones, as round 42's merge was. Because the
    loss is 1.2 ns on one keyword case that runs none of the code the
    change touches and executes the same instructions, on one core under
    one compiler; the change passes every other rule with a broad gain on
    both cores, SchemaStore's verdict in every layout and every error
    included, and removes the small-object cost that held round 44's form
    back on five held-out cells; a rework aimed at one case's placement
    cannot be shown beforehand to remove it and would cost a judged round
    (about seven machine-hours); and the tip `r46-f-merge` (`592054e`, on
    `1c7cc12`) is ready: its d16 and f64 builds are byte for byte the
    judged ones (`2777905fb92f`, `c806b14271b6`), and the merge's checks
    and the dump of every error passed on it.
    **Answered (2026-11-25, the maintainer):** the cell approved as a
    recorded loss, up to the size measured here, and form f merged
    (Decisions, 2026-11-25): its four commits made again on master `7567241`
    (`r46-f-merge`, `343cc7e`), its builds byte for byte the judged ones, the
    merge's checks passed, master fast-forwarded (`METRICS.md`, round 46,
    "The merge").
32. **Round 47's form s over one tuning cell** (`METRICS.md`, round 47;
    branch `r47-pathvec`, `03078d6` on `cf20463`, its pad `r47-pathvec-pad`,
    `c0c94fa`). Allocation with every error (items 3 and 5): the reporting
    evaluator's keyword and instance paths, two vectors each allocated,
    grown four segments at a time and freed in every validation that keeps
    a path, made one vector reserved for 32 segments at its first growth.
    Judged on the full sets: its weighted score is positive in every scored
    layout (+36.40 in d16, +35.30 in f64, +27.29 in l64, every one far
    outside the same sessions' nulls) and under the next compiler (+32.42,
    +27.29); no tripwire fired, no held-out cell is a loss of the change,
    and the checks, the code read on both architectures, the differential
    and the stack bar pass. SchemaStore's validation with every error runs
    at 0.935 to 0.943 of master's validate time on Zen 3 and 0.943 to 0.951
    on the A73, tuning and held-out alike, the keyword cases with every
    error 0.968 to 0.977, the verdict 0.97 to 1.00. One tuning cell follows
    the change by the pads: `ss/linutil-tab-data`'s invalid instance with
    every error on the Cortex-A73, 12.1 and 12.8% slower by own time in d16
    and f64 (1.041, 1.014 and 1.084 on Zen 3), the form's pad as slow and
    master's at master's time, which the floor reserves to the maintainer.
    Unlike the cells of open questions 29 and 31 it is the change's own
    work: the instance has many errors, and `error_path` builds each one's
    path by two filtered passes over the one vector, element by element,
    where `path` copied the two vectors whole (callgrind on that case: 16.6%
    more instructions, `error_path`'s about 4,560 against `path`'s 2,302);
    the held-out `ss/intlayer`, another instance with many errors, runs 5.3
    to 7.3% slower by own time on Zen 3 in every scored layout, read as
    following the build only because its form's pad drew 4.8% in f64.
    Recommended: no approval now; rework the form so that an error keeps
    the path in the order it was entered, copied once as it is, and its
    keyword and instance locations are told apart when they are read, as
    its texts already are; then screen and judge it against master in a
    round of its own, under the rules as they stand. Because the loss is the
    change's own cost at each error, on the instances with the most errors,
    and a rework removes it at no cost to the gain, which lies in the paths'
    allocation and `kept` and not in the errors; while an approval would
    merge a known loss on a cell class (invalid instances with many errors)
    that the held-out set holds too.
    **Answered (2026-12-06, the maintainer):** no approval; the rework
    first, judged in a round of its own (Decisions, 2026-12-06). Round 49
    built it (form t: each error's path copied whole as it was entered,
    its locations told apart when read), judged it on the full sets and
    merged it (`METRICS.md`, round 49; Decisions, 2026-12-06): weighted
    +51.87, +49.98 and +35.86, the cell at 0.872 and 0.889 of master's own
    time on the A73 and 0.810 to 0.857 on Zen 3, so that no floor break is
    merged and no approval is asked for.
33. **Lead 1's remainder: unchecked reads inside smalti-json's accessors
    (U2)** (`METRICS.md`, round 48; not built; the measurement builds in
    `bench/out/e48/`, scratch, never committed). The checks that
    smalti-json's document access pays although the parse guaranteed them,
    taken out behind the API it has (open question 27's answer): new
    `unsafe` in smalti-json, with a machine-checked proof.
    - **The measured ceiling** (master `1d28e1a`; Zen 3's profile of the
      tuning set read instruction by instruction, and callgrind counts of
      the measurement builds, the counted d16 build; sized on round 46's
      judged null pairs, whose largest magnitudes are 7.17, 2.66 and 1.80 in
      d16, f64 and l64): every check named, the lead's ceiling, weighted
      +63.70, +63.29 and +48.61; of it, what unchecked reads inside the
      accessors take, **+35.15, +33.43 and +25.05** by the samples of the
      check instructions (+53.88, +52.89 and +40.54 with the slice's
      check-only arithmetic) and **+84.15, +84.08 and +65.62** by the
      measurement build's counted instructions (SchemaStore's verdict at
      0.906 and 0.918 of master's instructions, valid and invalid; with
      every error 0.933 and 0.952). Round 47's judged form s scored +36.40,
      +35.30 and +27.29, for scale. How much of it is time was a
      hypothesis when it was sized (the screening below times it): the
      A73's figures take Zen 3's shares, the checks
      are compare-and-branch pairs that Zen 3 fuses, in a loop retiring 4.2
      instructions a cycle, and smalti-json's round 81 found its reader's input reads
      slower on Zen 3 without their bounds checks.
    - **The safe part: none.** The type is matched once already: at every
      hot site the compiler dispatches once on the tag's type bits, which
      `ValueType`'s discriminants equal; folding the raw number first adds
      1% of instructions (-5.20, -4.30 and -3.05, counted). The key's
      string test, the one guaranteed check safe code may drop, is +0.95 at
      most, under the nulls. Safe code keeps every bounds and boundary
      test: a `&str` from bytes takes the checked slice or a UTF-8 check.
    - **The `unsafe` part, U2** (`--cfg smalti_unchecked`, the opt-in build,
      x86-64 and aarch64): U2a, the arena read without its bounds check at
      a slot of a container whose node was read in bounds
      (`ObjectIter::next`'s key; `next_sibling` for `ObjectIter`,
      `ArrayIter`, `get` and `at`), +5.08 by the profile (under d16's
      nulls) to +13.25 counted, in d16; U2b, every string span by
      `str::get_unchecked` (`Document::str_at`: the keys, `as_str`, `get`),
      +24.82 to +55.11. `Value`'s own read keeps its check, since a missing
      value and an id from another document leave its index unconstrained
      by contract, and so do the writer's reads, smalti-json's scored path.
    - **The cost.** The proof is smalti-json's rung R3
      (`docs/PROOF-FEASIBILITY.md`): WF, the arena well formed (each
      container's members tile its span; each string's span lies in its
      base on character boundaries), a type invariant of `Document`,
      established by the state-function reader and kept by every
      constructor and mutator, with the iterators' span invariants and a
      `requires` on each unchecked read proven at every call, as U1's; 2,000
      to 4,000 lines of specification and proof and 10 to 20 agent
      sessions by its own estimate (its rung R1's record is rounds 149 to
      159).
      U2b's character boundaries need byte-level UTF-8 facts that vstd,
      modelling `str` as characters, does not give, as trusted
      specifications or lemmas; U2a needs the tiling alone. Then its gate's
      new views and broken copies, its tests and golden output on both
      architectures, and a way to judge it: no goal-table cell of
      smalti-json moves (the reader and the writer unchanged), and the
      parse-plus-read table that would show it is unscored but for work
      moved out of the parse. Then a judged round here (about seven to
      eight machine-hours).
    - **By the goals:** the largest estimate left on stage 6's list, and
      its proof would show the accessors cannot read out of bounds (goal
      3); but it would be smalti-json's first `unsafe` outside its reader
      and arena, resting on a structural invariant of the whole arena
      rather than on index arithmetic as U1's does (goal 2), and its time
      was unmeasured when it was sized, with a precedent of unchecked reads
      losing on Zen 3 (goals 1 and 6), until the screening below.
    - **Screened before the decision** (`METRICS.md`, round 48, "The
      screening"; a measurement only, the scratch trees, nothing entering
      smalti-json or the validator): the measurement build `v` against
      master on the routine sets, `v`'s two builds beside master and
      master's pad. On Zen 3 (three runs a layout): **+7.95 and +8.13** in
      d16 and **+9.77 and +11.12** in f64, over the same sessions' nulls of
      0.42 and 1.04; SchemaStore's verdict at 0.929 to 0.956 of master's
      validate time, every error at 0.966 to 0.989, the keyword verdict at
      0.961 to 0.983. On the A73 (d16, five runs): **+4.38 and +4.49** over
      nulls of 0.17, weighted steps +1.10 and +1.12; SchemaStore's verdict at
      0.910 to 0.917, every error at 0.938 to 0.963. The held-out set alike;
      no row past either core's bound for both builds, no tripwire. Round
      47's form s screened at +7.04 and +6.31 on Zen 3 and +2.12 on the A73
      by the same recipe. Both conditions written before timing hold. On
      Zen 3 the time lies at the profile's reading with the check-only
      arithmetic, about two thirds to three quarters of the count's; the A73
      gains more.
    Recommended: approve U2 as smalti-json's rung R3, the proof first: WF
    and the iterators' invariants proven for the state-function reader and
    the accessors (U2a and U2b under one WF, the byte-level UTF-8 facts
    U2b needs as trusted specifications added to its trusted list or as
    lemmas), its gate's new views and broken copies, and the unchecked
    reads put behind `--cfg smalti_unchecked` only once that verifies; the
    change then judged in smalti-json on its parse-plus-read table by the
    rule its reuse table has (its decision of 2026-11-05: score, floor and
    noise on that table's cells), its goal table's floor and
    guards as for every change, and here by a judged round on the full
    sets, each a round of its own. Because the time now bears out the
    sizing on both cores (Zen 3 9 to 19 times its largest null, the A73 26
    times, SchemaStore's verdict 4 to 9% faster, no row past a bound), so
    that the gain is the largest left on stage 6's list and is measured,
    not counted; the proof is the condition goal 2 sets for any `unsafe`
    and is on smalti-json's own ladder already (R3), proving its accessors
    cannot read out of bounds in the opt-in build whether or not U2 goes
    in; and nothing reaches smalti-json or the validator before the proof
    verifies.
    **Answered (2026-12-06, the maintainer):** approved as recommended
    (Decisions, 2026-12-06): U2 becomes smalti-json's proof rung R3
    (smalti-json's plan names the change U3), the proof first; the
    unchecked reads go behind `--cfg smalti_unchecked` only once the
    proof verifies; each step a round of its own, and the change judged
    here by a judged round on the full sets. Proven in smalti-json (R3,
    branch `r3-wf`, `9b3a977`, its round 199), not timed there; judged
    here in round 59, not taken by the merge test as it stands, and in
    round 60 taken with the validator's reporting object pass reworked
    for it; merged there and landed here on 2026-12-14 (open question
    37).
34. **Round 50's move of es-regex's pin to its 0.1.0 release under the
    merge test** (`METRICS.md`, round 50; branch `r50-pin`, `82cc640` on
    master `9e7cea9`; its pad `r50-pin-pad`, `075dd52`). The move
    approved on 2026-12-06 (Decisions), `a8017de` to `32fcbee`
    (es-regex's master, its 0.1.0 release; no tag names it), judged as any
    change is.
    - **What it changes.** The dependency checked again at `32fcbee`: no
      dependency, build script, proc-macro or feature; no `unsafe` in any
      build plain rustc makes; the same licence and Unicode 17.0.0; the
      toolchain 1.98.1; no API change, so `src/ecma.rs` is unchanged and
      the commit moves the pin and the version the two lock files name.
      No pattern is accepted or refused otherwise and no verdict changes:
      the 1,406 patterns of the data matched by both engines over 42.4
      million strings, the agreement check against `jsonschema`, the
      internal differential and the dump of every error, each with
      controls caught. In the binaries es-regex's matching functions and
      json-schema-check's evaluators are master's instructions on x86-64
      and aarch64; what differs is pattern construction, which the
      compile rows show unchanged within the session's drift (0.992 and
      0.998 of master's own compile time, `jsonschema`'s 0.991 and
      0.993), and where the code lies (`.text` 4.7 KB smaller on x86-64,
      7.1 KB on aarch64).
    - **The judgment.** Weighted -6.74, -2.82 and -5.42 in d16, f64 and
      l64, so the merge test fails in all three; +0.29 and +0.61 under
      the next compiler. Each score lies inside the same sessions' nulls:
      master against its own pad scores -8.54 and +7.41 in d16, -4.94
      and +4.31 in f64, the change's pad against the change +6.75 and
      -7.61 in l64. json-schema-check's own validate time is within 1.5%
      of master's in every group on both cores and under both compilers,
      the cases with a pattern alike; where it is past 1% (Zen 3's d16
      verdict, 1.011 to 1.014) master's pad runs the same groups at
      1.002 to 1.017 of master's. No cell follows the change: Zen 3's
      eleven losses by own time (six held-out) all follow the build by
      the pads, the A73 has none, and no tripwire fired.
    - **Why the rules give no merge.** Since 2026-11-18 a change is kept
      only if its weighted score is positive in every scored layout,
      with no reading for a change whose timed code is master's. Such a
      change scores a placement draw of either sign in each layout, so
      the merge test passes it only when three draws fall positive; this
      one drew all three negative. Round 22 merged the last move of the
      pin with Zen 3's d16 at -3.36 under the rules of 2026-11-11.
    - **While it is open:** master's pin names `a8017de` and the es-regex
      checkout beside the main one stands at `32fcbee`, so master's
      merge checks (`tests/pin.rs`) and `bench/build.sh` refuse the main
      checkout until the pin moves or a `git archive` of `a8017de` stands
      in the checkout's place, as it did for every build of round 50.
    Recommended: approve the move as judged: the pin commit made again on
    master (the record committed since touches the record alone), its d16
    and f64 builds checked byte for byte against the judged ones, the
    merge's checks run on the tip, master fast-forwarded, and
    `AGENTS.md`'s "Dependencies" updated with the check at `32fcbee`.
    Because the move changes no verdict and no instruction that a timed
    row runs in json-schema-check's, smalti-json's or es-regex's code but
    the parse's cold whitespace tail in Zen 3's d16; its scores lie inside
    what master scores against itself in the same sessions, and no cell
    follows it; no es-regex rework can remove a loss its code does not
    cause (Decision 2026-11-16); and linking es-regex's release is the
    precondition stage 9 sets, which staying on `a8017de` postpones with
    nothing gained in correctness or speed.
    **Answered (2026-12-06, the maintainer):** approved as recommended
    (Decisions, 2026-12-06): the pin commit made again on master
    `270caf4` (`r50-pin-merge`, `64817df`), its d16 and f64 builds byte
    for byte the judged ones, the merge's checks passed on the tip,
    master fast-forwarded, and `AGENTS.md`'s "Dependencies" updated with
    the check at `32fcbee` (`METRICS.md`, round 50, "The merge").
35. **Round 52's form b over one tuning cell and n23f** (`METRICS.md`,
    round 52; branch `r52-items-b`, `2ba6d53` on form a's `a5add9e` on
    master `1ef0743`; its pad `r52-items-b-pad`, `26d2ce5`). Item 5,
    arrays: the verdict's `items_op` chooses by the array's keywords; an
    array with `items` alone (97% of SchemaStore's arrays in the verdict)
    is checked by `items_all`, which reads the item subschema once an
    array, follows a `$ref` alone to its target once under the same depth
    bound, and loops on the target (a `type` test, `framed` or `eval`);
    every other array runs master's loop, out of line with master's
    frame. The reporting evaluator is master's. Judged on the full sets:
    its weighted score is positive in every scored layout (+22.84 in d16,
    +9.14 in f64, +6.97 in l64, each outside the same sessions' nulls of
    7.98, 1.58 and 4.25 at most) and in n23 (+11.84); no tripwire fired,
    no held-out cell is a loss of the change, and the checks, the dump of
    every error, the code read on both architectures (every
    recursion-path frame master's), the stack bar (never above master's)
    and the differential with four controls pass. SchemaStore's verdict
    on valid instances runs at 0.966 to 0.993 of master's own time on Zen
    3 and 0.966 to 0.971 on the A73, held-out alike; every error is level,
    the whole schemas with every error 4 to 10% faster. Within the bounds,
    SchemaStore's invalid verdict in Zen 3's l64 runs 2% slower with both
    of the form's builds, on fewer instructions. Two results are the
    maintainer's:
    - **One tuning cell follows the change by the pads:**
      `ss/minecraft-pack-mcmeta`'s valid instances, the verdict, on Zen 3:
      5.2% and 12.5% slower by own time in f64 and l64 (14 and 35 ns of
      272 and 282), 2.6% faster in d16, 0.7% and 4.6% faster under the
      next compiler, 0.5% and 1% faster on the A73; the form's pad 6.5%
      and 6.0% slower in f64 and l64, master's pad within 2%. Its
      instances hold no array, and form b runs master's instructions on
      the case exactly (5,651, counted), so that the loss lies in where
      the form's binaries place the code the case runs: a hypothesis, not
      located by counters, and the case was not timed alone. Master's own
      builds move the same cell from 0.950 to 1.034.
    - **n23f's weighted score is -2.11** (Zen 3 alone, the next compiler
      with every function aligned to 64 bytes), inside the same
      session's nulls (the form's pad against the form +9.13 and -9.84).
      There json-schema-check's own validate time is 0.995 of master's on
      the tuning rows and 1.001 on the held-out rows, its total time 1.010
      and 1.016, and `jsonschema`'s level: the difference lies in the
      parse, which the change does not touch.
    Recommended: approve the cell as a recorded loss, up to the size
    measured here (5.2% and 12.5% by own time in Zen 3's f64 and l64),
    and n23f's -2.11 as an approved next-compiler result, and merge form
    b: its two commits made again on master with this round's record (the
    same source trees), the tip's d16 and f64 builds checked byte for
    byte against the judged ones from the same directory, the merge's
    checks run on the tip, and master fast-forwarded. Because the cell
    runs none of the code the change touches and executes the same
    instructions, on one core in two layouts, while the change gains
    broadly on both cores and in n23; because n23f's score is a zero by
    the round's measure of its noise, with its validate rows faster, not
    the register-allocation luck the
    next-compiler rule is there to catch; because open questions 31 (a
    cell on master's instructions) and 25 (n23f at -0.02) were answered
    so; and because a rework aimed at one case's placement cannot be
    shown beforehand to remove it, and would cost a judged round (about
    eight machine-hours on two machines).
    **Answered (2026-12-07, the maintainer):** approved as recommended
    (Decisions, 2026-12-07): the cell as a recorded loss, up to the size
    measured here, and n23f's -2.11 as an approved next-compiler result;
    form a's and form b's commits made again on master `be5026e`
    (`r52-items-merge`, `c4c923d` and `d91f7a0`), its d16 and f64 builds
    byte for byte the judged ones, the merge's checks passed on the tip,
    master fast-forwarded (`METRICS.md`, round 52, "The merge").

36. **The validator's own bounds checks** (`METRICS.md`, rounds 56 and
    57; the safe step merged in round 57, the `unsafe` part not built).
    json-schema-check's evaluators index the instruction array's
    sections, a subschema's children (`subs.get`) and the object passes'
    slots and names with Rust's checked indexing; the compiler proves
    some of those indices in range and tests the rest at run time, a
    compare and a branch to a panic that never runs (`program::lower`
    builds the instruction array and its indices together, so that every
    index is in range by construction, which the compiler does not
    see). Removing the tests needs `unsafe` in this crate,
    which has none (`#![forbid(unsafe_code)]`): a reserved item.
    - **The measured ceiling** (round 56's Zen 3 profile of master,
      the verdict, the samples on the check instructions alone, the
      outermost validator function each fell in): 2.26% of SchemaStore's
      valid verdict on the index tests and 0.30% on `get`'s, 2.06% with
      every error; most in the object passes (`object_quick_narrow`
      0.51%, `object_required_narrow` 0.45%) and `framed` (0.49%). Sized
      as a form is: **+16.28, +14.46 and +11.35** on round 50's judged
      null pairs (largest nulls 8.54, 4.94 and 7.61), **+3.11 and +2.60**
      on round 55's screening (1.38): it clears both scales, if all of
      the checks' time went, which removing a compare-and-branch pair
      that Zen 3 fuses and predicts does not promise (round 48's
      measurement build of smalti-json's unchecked reads gained on Zen 3
      about half to three quarters of what its counts gave, and round 56
      found a pattern loop's time to follow its instructions).
    - **What it would take:** the instruction array well formed (every
      section, child and slot index in range, by construction in
      `lower`), stated as an invariant and proven machine-checked, as
      smalti-json proves its reader's with Verus, before any unchecked
      read; the proof would gate every later change to `program.rs` and
      the evaluators. A cheaper safe step comes first: restructuring
      the reads so that the compiler proves the indices itself (slices
      taken once per section, iterators instead of indices), which needs
      no approval and is measured as any change.
    - **The safe step, taken** (round 57; merged, Decisions,
      2026-12-09): counted on master by instruction, the checks are
      4.91% of the verdict's instructions and 3.77% of every error's,
      most of them where a subschema's sections are read. Form a reads
      the sections through one window whose bounds the compiler proves
      and removes 37.4% and 32.4% of the checks (the verdict at 0.968 of
      master's instructions, every error at 0.977); judged at weighted
      +4.72, +11.59 and +8.31 (+12.71 and +14.45 under the next
      compiler), 20 to 53% of what its count sized, its own validate
      time falling by about half as much as its instructions.
    - **What is left** (form a's counts): 3.16% of the verdict's
      instructions and 2.63% of every error's, mostly the narrow object
      passes' slot and name indexing (`object_quick_narrow` 0.73% and
      `object_required_narrow` 0.70% of SchemaStore's valid verdict,
      `object_in_order_narrow` 1.12% with every error) and `get` in
      `eval` (0.40%). Sized as a form is, if all of it went: by its
      instructions **+23.63, +21.43 and +16.73** on round 50's nulls and
      **+4.50 and +4.17** on the screening's scale; by the profile's
      share (round 56's samples on the checks times the fraction the
      count leaves: 1.52% of the verdict, 1.22% of every error) **+10.12,
      +8.43 and +6.86**, under l64's largest null (7.61), and +2.01 and
      +1.47. Form a's count sizing ran two to five times its judged
      score; by the same ratio the remainder, removed whole, would gain
      about what form a gained (an estimate).
    Recommended, as before: not now. The object passes' checks are a
    safe step of their own first, under the stack bar (given their
    keyword set to slice in form a's first version, those passes' frames
    grew by 96 bytes); propose the `unsafe` part only after it, if what
    is left still clears the nulls, with the proof plan, once
    smalti-json's R3 (open question 33) has landed and shown what
    unchecked reads gain on these cores.
37. **smalti-json's U3 as the validator's dependency: the merge of
    smalti-json's branch `r3-wf`** (`METRICS.md`, round 59; open
    question 33's last step on this side). U3, the unchecked arena read
    at a container's slot and string read in smalti-json's accessors
    under `--cfg smalti_unchecked` (opt-in build, x86-64 and aarch64),
    is proven by smalti-json's gate (its rung R3, its round 199) and
    lies on `r3-wf` (`9b3a977`, 16 commits on its master `c505c1f`, the
    0.1.0 release). Merging that branch is smalti-json's, under its own
    rules, and the maintainer's; this crate builds against smalti-json's
    checkout, so the merge also moves the dependency of every counted
    binary here.
    - **Judged here** (round 59), as a change here would be: weighted
      **+69.41, +60.96 and +46.79** in d16, f64 and l64 (+49.51 and
      +38.55 under the next compiler), each outside the same sessions'
      nulls (7.21 at most); SchemaStore's valid verdict 0.921 to 0.929
      of master's own time on Zen 3 and 0.904 to 0.916 on the A73, every
      error 0.958 to 0.967 and 0.935 to 0.939, the held-out set alike;
      no tripwire. **Not taken by the merge test:** four cells of one
      family, `ss/abc-inventory-module-data`'s invalid instances with
      every error (held-out 2.0.0, 5.1.0 and 5.2.0, tuning 5.3.0), are 4
      to 7% slower by own time on Zen 3 in every layout and under both
      compilers (11 to 18 ns on rows of 251 to 271 ns) and follow the
      change by the pads; on the A73 they are 1.6 to 3.3% faster. The
      held-out guard answers three with reject or rework; the tuning
      cell is a floor break, the maintainer's to approve. Counted, the
      move runs those rows in fewer instructions (0.963 of master's),
      nearly all of the difference in the validator's reporting object
      pass, whose registers are assigned anew as smalti-json's shorter
      accessors inline into it; round 20's form B lost the same
      instances' verdict the same way on Zen 3 alone, and was reworked
      to master's level by splitting the pass.
    - **What smalti-json's rules still ask** before its merge, none of it
      done in this round: the round that adds `--cfg smalti_unchecked`
      on x86-64 to smalti-json's counted build (its plan names it as
      U3's timing's first step); the rule for a change that speeds only
      the accessors (its open proposal: judge it on the parse-plus-read
      table); its own timing of its timed code on Zen 3, the A73 and the
      A53, equally weighted, with the goal table's floor and both
      real-world guards; its divergence count.
    - **This crate's counted build** needs no change: it passes `--cfg
      smalti_unchecked` on both architectures already (Decisions,
      2026-11-04). If smalti-json's counted build kept the flag on
      aarch64 alone, the two would part on x86-64: this crate would
      count U3 there and smalti-json's goal table would not.
    Recommended: keep `r3-wf` unmerged for one more round, a rework here
    first. The rework is in the validator's own code (no `unsafe`, no
    proof, nothing of smalti-json's changed): its reporting object pass,
    built against `9b3a977` and aimed at the tuning case
    `ss/abc-inventory-module-data-5.3.0` invalid with every error on Zen
    3, as round 20 reworked the same instances' verdict, and judged as
    round 59 judged the move (master with `c505c1f` against the form with
    `9b3a977`). If it passes, merge `r3-wf` into smalti-json's master in
    the same step as its counted build's x86-64 flag, with smalti-json's
    own steps above done, so that the two counted builds stay one, and
    merge the form here beside it. Because the gain is large and
    measured on both cores, while the one family that loses has a tuning
    case to aim at; and a held-out loss that follows the change is what
    rounds 54 and 55 were not merged over, with the guard's answer, reject
    or rework, the one the rules give. Should no form recover the family,
    the question comes back with round 59's numbers and the four cells to
    decide.
    **Answered (2026-12-11, the maintainer):** as recommended, the
    rework first, with an exception for the four cells only if no form
    passes (Decisions, 2026-12-11). **The rework passed** (round 60, the
    forty-first round; Decisions, 2026-12-14): form j (`r60-quick-j`),
    the validator's reporting object pass looking a member up without a
    call and carrying no member index, judged with `9b3a977` against
    master with `c505c1f`: weighted +75.14, +63.28 and +52.29 (+40.75
    and +53.84 under the next compiler), the family that lost level with
    master on Zen 3, no cell blocking. The exception is not used.
    **Closed (2026-12-14):** the maintainer approved both merges
    (Decisions, 2026-12-14). smalti-json's own steps were done in its
    round 200 (the accessor rule adopted, U3 timed under it on its three
    cores, the flag in its x86-64 counted build), its master is
    `17ad21c`, and form j landed here beside it.
38. **Stage 10's scope: the verdict generated, or the reports too**
    (`CODEGEN.md`, "The scope"). (a) Verdict first: `is_valid` is
    generated; `validate` returns at once for a valid instance, and
    otherwise (an invalid instance, or `format` annotations asked)
    returns the runtime's own report, from the runtime's `Schema`
    compiled once per process from the documents the generated module
    carries. (b) Reports generated too: the reporting evaluator emitted
    as well, its errors made identical to the runtime's and checked by
    the golden hashes and the differential. Recommended: (a), because
    the verdict is where the runtime is behind `jsonschema` (round 66,
    the tuning set's validate rows: 1.01, 1.15 and 1.20 by core) while
    it leads with every error (0.91, 0.90 and 0.95); because (a) serves
    the one large group behind with every error, SchemaStore's valid
    instances (1.089 and 1.069), by the generated verdict alone; because
    it about halves the generator (1,350 to 2,250 code lines in `src/`
    against 2,150 to 3,550) and the support module; and because its
    errors, first-failure results and annotations are the runtime's by
    construction. What (a) costs: an invalid instance asked for its
    errors pays the generated verdict's partial pass before the
    interpreter's report (estimated 1.1 to 1.3 of the interpreter's own
    time, on the group where the runtime leads most, 0.618 and 0.608),
    read in step 10.1 before the go. Reports generated can follow as a
    decision of their own if a table shows the every-error mode to need
    them. **Answered (2026-12-17, the maintainer's): (a), verdict first**
    (Decisions, 2026-12-17, stage 10's scope).
39. **Stage 10's form, where it lives and what it is called**
    (`CODEGEN.md`, "What a user writes", "What is shared, and how").
    The form: (a) a generator writes a Rust source file, from the
    command line (`--emit-rust`) or from a build script that calls one
    library function, and the program includes the file; or (b) a
    procedural macro, an attribute in the program's source that
    generates the code inside the compiler at every build, as
    `jsonschema`'s `macros` feature does: a crate of its own that runs
    inside the compiler, shows its output only when expanded, and needs
    `syn` and `quote` (a tree run at build time, needing approval as
    any dependency) unless it parses its arguments by hand against the
    compiler's own `proc_macro`. The place: (c) inside json-schema-check,
    a module of its own (`src/codegen/`), its tests in a package of
    their own in this repository; (d) a crate of its own in this
    repository, reading the validator's compiled program through a
    hidden module json-schema-check would export; (e) a repository of
    its own beside this one, as es-regex is. Recommended: (a) and (c),
    with no new crate, repository or name (the command is
    `json-schema-check --emit-rust`, the module
    `json_schema_check::codegen`), and generated code depending on
    json-schema-check at run time as an ordinary dependency. Because
    (a) adds no dependency and runs nothing inside the compiler, and its
    output can be read, reviewed, diffed and kept in version control as
    any source is; because the generator reads the compiled program
    (`program.rs`), which stays private (by the decision of 2026-11-19
    even the compile's tree becomes crate-private in stage 9's review of
    the public API), and must change in the same commit and build as the
    interpreter whenever an instruction changes, which a match over
    every instruction kind enforces at compile time only within one
    crate; (d) would publish that internal form as a hidden API, and (e)
    would add a pin and a second record to keep in step. What it costs:
    a user of the runtime validator also compiles the generator, while
    the runtime's binaries stay as they are (Decisions, 2026-12-17, the
    byte-identical gate). A macro over the same generator can be added
    later, as a decision of its own.
    **Answered (2026-12-17, the maintainer's): (a) and (c), as
    recommended** (Decisions, 2026-12-17, stage 10's form, place, API and
    measurement).
40. **The API stage 10 needs** (`CODEGEN.md`, "What a user writes",
    "What is generated", "What is shared, and how"). (i) In
    json-schema-check, the generator's entry: a `codegen` module whose
    builder takes what `Schema::compile` takes (a registry and its root,
    a draft for `compile_as`) and returns the Rust source, refusing a
    document under a `file:` URI; and the command-line options
    `--emit-rust[=NAME]` and `--base-uri URI` (the root loaded under the
    base URI, or its own absolute `$id`, and each `--ref` file under its
    path relative to the root's, so that no machine's paths reach
    generated code). (ii) A hidden module for generated code alone
    (`#[doc(hidden)]`), holding the runtime's functions generated code
    calls (exact numbers, `multipleOf`, string lengths, patterns,
    equality, `uniqueItems`, type tests, the bit sets of
    `unevaluated*`), approved as a principle rather than as a list: it
    is unstable, changes with any release without being an API change,
    and carries a fingerprint that generated code asserts at compile
    time, so that code generated for another version fails to build
    instead of misbehaving. (iii) `Registry` and `Schema` promised to be
    `Send` and `Sync` (as they are today, asserted at compile time), so
    that generated code can keep the runtime's schema in a static.
    (iv) The generated code's own interface, the runtime's `Schema` in
    small: `Validator::new()`, `is_valid`, `validate` and
    `validate_with` (the runtime's `Options`), returning the runtime's
    own `Output` and errors. smalti-json and es-regex: nothing.
    Recommended: as listed, because it is the least that lets generated
    code reuse the runtime's own code at run time, keeps the compiled
    program and everything else private, lets the support module grow
    with the generator without each helper coming back as an API
    change, and lets a program move between the runtime and a generated
    validator without changing its error handling.
    **Answered (2026-12-17, the maintainer's): as listed** (Decisions,
    2026-12-17, stage 10's form, place, API and measurement).
41. **How stage 10 is measured** (`CODEGEN.md`, "How it is measured").
    Recommended: (i) `jsonschema`'s compile-time validators (`jsm`) as
    the product's yardstick in principle, with `jsonschema`'s runtime
    validator (`js`) and json-schema-check's interpreter (`jsc`) as
    columns, `jsm`'s coverage of the regrown sets found in step 10.1
    (a case `jsm` cannot build keeps its other rows); (ii) `jsc` and
    `js` taken from the counted binary the rounds time, the generated
    code and `jsm` from binaries of their own in the same interleaved
    session, with `jsc` in the generated code's binary as a control;
    (iii) development untimed, each step gated by correctness, and three
    timed points: the probe (10.1), the first goal table (10.7) and a
    table before publication (10.9); (iv) a goal table: three
    interleaved runs, every row of both sets in d16 and the scored rows
    in f64, on Zen 3 and the A73 alike; a column built as a user builds
    it (Cargo's default release profile) beside the table, unscored;
    the A53, l64 and the default build in the table before publication
    alone; noise and placement A/As measured when tuning (10.8) starts;
    about 1 h 15 min of timing on Zen 3 and 1 h 30 min on the A73,
    against round 66's 3 h 48 min on Zen 3 and 7 h 39 min on the N2.
    Because a code generator is compared like for like (goal 6), while
    its gain over the interpreter is what justifies a second product
    (the decision of 2026-11-04 keeps `jsm` a column until the
    maintainer makes it a yardstick); because `jsonschema` built with
    `macros` is not the yardstick's `jsonschema` (the decision of
    2026-11-04 keeps `jsm` in a binary of its own for that reason);
    because one layout on the A73 cannot decide (round 66's verdict
    there: 1.050 in d16, 0.980 in f64); and because it meets "Before
    believing a benchmark" at about a third of a runtime goal table's
    machine time on Zen 3. A change under tuning is judged by the
    runtime's rules, with this yardstick.
    **Answered (2026-12-17, the maintainer's): (i) to (iv), as
    recommended** (Decisions, 2026-12-17, stage 10's form, place, API
    and measurement).
42. **The N2's build, if a native one fails** (`CODEGEN.md`, "Sets and
    machines"); asked only if step 10.1's count or step 10.6's builds
    show it. The harness is built natively on the N2 (Decision
    2026-11-04); the cases are first split among several native
    binaries, which needs no decision. If a single schema's generated
    code (or `jsm`'s) still cannot be compiled on the N2: (a) leave that
    case's generated and `jsm` rows out on the N2, listed with the
    reason, as a case one side cannot compile is left out today; (b)
    cross-build that binary on Zen 3 for the N2, with the same pinned
    compiler. Recommended: (a), because it keeps every A73 figure built
    as every earlier one was, while the few schemas it affects are still
    measured on Zen 3 and named in the table.
    **Answered (2026-12-17, the maintainer's): (b), and more broadly**
    (Decisions, 2026-12-17, the N2's binaries built on Zen 3): the N2's
    binaries may be built on Zen 3 in the form that is the N2's own
    build byte for byte, so a schema too large for the N2 is no reason to
    leave a case out.
43. **Programs that read their dynamic scope: generated, or left to the
    runtime** (`CODEGEN.md`, "What it is not", the `DynRef` row of "From
    the instruction set"). A program in which some `$dynamicRef` or
    `$recursiveRef` is resolved at run time (`Program::dynamic`) keeps
    the dynamic scope as a stack while it evaluates. One of the sets' 535
    schemas is such a program (`oas31/petstore`), and the probe's emitter
    refused it. (a) Generate it, as the plan of 2026-12-17 has it: the
    scope stack in generated code, kept as the interpreter keeps it, with
    its emitter, sharing that tells subschemas apart by the resource they
    push, and their tests. (b) Leave it to the runtime: the generator
    writes such a program's module with no verdict code, and its
    `is_valid` returns the verdict of the runtime's `Schema`, compiled
    once per process from the documents the module carries, through the
    `runtime()` that `validate` already uses and that `is_valid` uses
    near the depth bound (Decisions, 2026-12-18); the command line says
    so when it generates one, and the users' documentation says that
    such a schema gains nothing from generation. Recommended: (b),
    revisited after the first goal table (10.7). Because one schema of
    the sets' 535 reads its scope, so that (a)'s emitter, analysis and
    tests would serve one case; because Corvus's compiled evaluator
    leaves a schema with a live dynamic scope to its interpreter in the
    same way (`CODEGEN-RESEARCH.md`, source 3); because the verdict stays
    the runtime's by construction (goal 5) and the generated module's
    interface is the same either way, so that (a) can follow later with
    no change for its users; and because what (b) costs, the
    interpreter's speed on such a schema, is read in 10.7 on the case the
    sets hold.
    **Answered (2026-12-18, the maintainer's): (b), as recommended**
    (Decisions, 2026-12-18).
    **Read in 10.7** (`METRICS.md`, round 77): `oas31/petstore`, the one case,
    takes the interpreter's time, 2.7 (Zen 3) and 3.3 (the A73) times `jsm`'s on
    validation for the verdict, 3.9 and 4.3 with every error, 0.62 to 0.88 in
    total. It is one case of 704 and nothing else speaks for (a): (b) stays.
44. **Step 10.1b's timed part** (`CODEGEN.md`, "10.1b, the design
    probe"). The decision of 2026-12-17 (open question 41, (iii)) keeps
    development untimed, with three timed points (10.1, 10.7, 10.9).
    10.1b's counts and builds are untimed and need no decision; its timed
    part would add sessions. On the probe's 19 cases, the probe's code
    under two attribute policies (the probe's, the size budget at 4 KB;
    the third, the functions on a cycle alone, dropped by its counts,
    `METRICS.md`, round 68) by three forms of an object's pass (two
    stages, arms, table); one session per core and layout (Zen 3 and the
    A73, d16 and f64), three interleaved runs; the readings the probe's
    (`jscg`'s own validate time over the counted interpreter's, G_kw over
    the keyword cases and G_other over the others), with the rule fixed
    before timing (`METRICS.md`, round 68, "The timed part, prepared"):
    of the six variants the one cheapest to compile (C, `pt`, the
    probe's policy with the table form, 197.8 CPU seconds against the
    next, `bt`, at 203.6) is taken, unless another is at least 10%
    better on G_kw or G_other in all four sessions. Its scripts and
    binaries are ready; about 5 minutes a session on Zen 3 and 10 on
    the A73. (a) Allow it, as a continuation of 10.1 on its
    cases and protocol, unscored, at most an hour of timing on each
    machine. (b) Do not: 10.1b chooses by its counts and builds alone
    (`pt`, by a 2.9% margin in compile time, although the design starts
    from the budget and member code written once), and the
    variants' speed is first read in the first goal table (10.7) and
    changed, if at all, by 10.8's judged rounds.
    Recommended: (a). Because these choices shape every emitter 10.3
    writes, and settling them before it costs less than judged rounds
    after 10.7; because `jsonschema`'s generator, which writes acyclic
    subschemas into their parents, is 1.3 to 2.0 times faster than the
    probe's verdict on validation (`CODEGEN-LESSONS.md`, G16), inlining
    and the object pass are the review's candidates for that gap, and
    counts alone cannot rank them (`LESSONS.md`, S3: judged scores ran
    20 to 133% of their counted sizing); because the probe's runs agreed
    within 0.013 and its control within 1.4% (`CODEGEN-LESSONS.md`,
    G21), so that a 10% rule over four sessions needs no A/A; and because
    an hour on each machine is a small part of a judged round's 8 to 12
    machine-hours (`LESSONS.md`, M16). What (a) costs: up to an hour of
    each machine, in sessions beyond those the decision of 2026-12-17
    counted.
    **Answered (2026-12-18, the maintainer's): (a), as recommended**
    (Decisions, 2026-12-18); the sessions ran on 2026-12-19, UTC
    (`METRICS.md`, round 68, "The timed part, run").
