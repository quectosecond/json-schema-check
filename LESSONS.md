# Lessons from the runtime validator's performance work

Budget: about 150 to 250 lines (at most about 5k tokens); a lesson takes
two to four lines, its detail stays behind its pointer. Merge or cut a
weaker lesson before adding one.

What stages 3 to 6 (`METRICS.md`, rounds 1 to 66) showed about making
this validator fast and about measuring it, kept short for stage 10's
steps, which read it first (`CODEGEN.md`). Stage 10's own lessons are in
`CODEGEN-LESSONS.md`. Pointers: `rN` is `METRICS.md` round N, a quoted
title one of its sections; `D date` a decision in `PLAN.md`'s "Decisions
in force"; `Cn` a candidate of `ARCHITECTURE.md`; `sj` smalti-json's
`AGENTS.md` ("Before believing a benchmark") and `docs/DESIGN.md`
("Benchmark variance"). Tags: **[shown]** measured in the record;
**[hyp]** the record's reading, not measured; **[rule]** a decision in
force, its reason at the pointer.

## 1. Measuring

- **M1. One session, interleaved, medians.** Sessions drift together: an
  unchanged binary timed 15 minutes later scored -1.74, 165 of 384 cells
  outside their spread. Apply: score only within one session, order
  reversed on even runs, each row the median of run medians. [shown; r1, sj]
- **M2. A copy's A/A understates an A/B's noise.** Two builds of one
  behaviour (a pad: dead code in a cold function) moved single cells by
  up to 22% on Zen 3 and 44% on the A73; one placement A/A understated
  the tail six showed. Apply: pads of both sides in every judged
  session. [shown; r13 "The placement A/A"; D 2026-11-08, 2026-11-09]
- **M3. Own time decides a flag, not the ratio.** A cell is a ratio in
  one binary, and `jsonschema`'s side moves with its own placement (a
  third faster on some rows between two binaries, r31; target-cpu moved
  it up to 25%, r3). Own time in two scored layouts cut false losses
  from 46.2, 31.3, 42.8 cells an A/A to 0.33, 0.17, 2.17. [shown; r14
  "A proposed reading of flagged cells by own time"; D 2026-11-11]
- **M4. Two layouts of one build are not two samples.** A pad shifts all
  later code by the same amount in d16 and f64: builds of one behaviour
  differed by 21.7% on a row in both, by at most 5.5% on Zen 3 in all
  of d16, f64 and l64. Apply: a third layout decorrelates. [shown;
  "Early stopping of an A/B judgment"]
- **M5. A 4 KB pad keeps set-indexed state.** It moves code by about a
  page, so op-cache, instruction-cache and BTB sets stay. r62's loss was
  where its new functions put a hot pass, found by op-cache misses per
  set and removed by moving the pass (r63). [shown; r63 "Why the pads
  read it as the change"]
- **M6. The build's path is a layout.** It enters cargo's metadata hash,
  so symbol names and function order: 5,164 of 5,402 functions moved
  (r63); a rebuilt pair moved six rows from 1.10-1.13 to 0.96-1.00
  (r24). Apply: fixed paths, md5 of every binary against its record.
  [shown; r24, r53, r63]
- **M7. Rows have process-level states.** `kw/any_of/valid` ran 14.9 or
  28.7 ns by process in one binary (r65); a 2 ns loss existed only inside
  the whole set's process (r40); one binary ran rows in two states 20%
  apart by the container that ran it (r34). Apply: time a flagged row
  alone (five processes, with pads); retime a session whose pad's p90 is
  over 5%. [shown, cause hyp; D 2026-11-20, 2026-11-21]
- **M8. Size before building.** A judged score is the change plus a
  placement draw (r50's largest nulls 8.54, 4.94, 7.61); r33's lead
  (ceiling +1.99) was never built. Apply: give the estimate's per-case
  shares to the latest judged null pairs, as `tables score` reads a
  change. [rule; D 2026-11-20, 2026-11-24; r33, r37]
- **M9. Size again on the screening's scale.** Routine sets hold 296 of
  1,244 SchemaStore cells: r51's form sized +6.47 on full sets screened
  +0.74 and +1.05 against a null of 2.22, as its counts said (+0.78).
  [shown; D 2026-12-06]
- **M10. A screening resolves about 3.** Zen 3's d16 nulls were -3.23
  and +3.06 (r64); leads sizing +2.3 or less ended stage 6's one-lead
  rounds. Apply: a tuning lead must size well above 3. [shown; r64,
  r65; D 2026-12-17]
- **M11. A screening must hold the change's cases.** The routine set
  held 16 of 69 SchemaStore invalid cases and none of r28's gain; it ran
  a list of its own. [rule; D 2026-11-19; r28]
- **M12. The next compiler.** A change that loses under n23 beyond noise
  wins on register allocation; but n23f also fired at -0.02 inside nulls of
  -5.93 (r26), and r66's verdict changed sign under it. Apply: A/B hot
  paths under n23, read against its own nulls. [rule; sj; r26, r52, r66]
- **M13. Tripwires catch gross failures only.** T1 (over 30% in two
  layouts), T2 (held-out over 7% in d16, f64, l64) and futility would
  have saved 4.5 of 203 machine-hours over rounds 13-25; losses of 5 to
  10% still need full judgment. [shown; "Early stopping"; D 2026-11-18]
- **M14. Count in the binary that is timed.** Drivers built apart lie
  elsewhere (6-30% dearer on rows the harness ran at master's time,
  r23); a round sampling period beat with the workload (70% more
  samples, r15: use primes); perf throttled to 69% of a count (r63).
  [shown; r14, r15, r23, r63]
- **M15. Record what can move under a run.** Kernel (D 2026-11-10),
  dependency commits at session start and end (r4 voided sessions), the
  toolchain by explicit name (a plain `nightly` was replaced, r23), the
  N2's clock (a syscall: 518 ns a pair on the A73, 45 on Zen 3, r24).
  [shown]
- **M16. Machine time is the budget.** A judged round took about 8 to 12
  machine-hours (r43, r25), a goal table 3 h 48 on Zen 3 and 7 h 39 on
  the N2 (r66); the regrown sets made a session 9x as long, hence the
  routine subsample (r11; D 2026-11-07). Apply: untimed gates first
  (counts, frames, stack, differential), timing last. [shown]

## 2. What moved speed, and what did not

- **S1. Thrown-away work before design.** Dropping messages, paths and
  allocations from the verdict path took the keyword cases from 12.7x
  `jsonschema`'s time to 4.0x (C0); the instruction array (C1) added
  13-25%. [shown; `ARCHITECTURE.md` "In short"; r2, r4]
- **S2. Structure, not per-op work, gave the large wins.** `op` a
  chooser (+57 to +99, r17), frames of one op decided without a loop (108
  instructions to 50, +47.79, r58), the member word (+106.41, r61), a
  lone string in `small` (+32.01, r42). The interpreter's own work is
  still 50.3% of SchemaStore's verdict (r67). [shown]
- **S3. Instruction counts mislead both ways.** Same instructions, slower
  (r63: 5,463 against 5,458, 1.16 of master's time); fewer, slower (r38:
  7-11% fewer, 2-7% slower; r59: 0.963, 4-7% slower); a count missing a
  gain (r40: sized +1.93 by count, judged +13.13). Judged scores ran
  20 to 133% of the count's sizing (r57 to r65). Apply: counts locate
  and size; time decides. [shown; sj]
- **S4. Function order follows first reference.** In one fat-LTO module
  a private function lies where it is first named, in the body's order;
  on aarch64 `#[cold]` goes 1.6 MB away. Laying hot code together paid
  (r17; r63's rework put five hot functions within 6 KB). A build linked
  otherwise was never examined. [shown; r17 "Where master's functions lie"]
- **S5. Zen 3's op cache.** Its sets index by address bits 6-11; r63's
  new out-of-line functions moved a hot pass into the sets of `one` and
  `eval`: op-cache misses 31 to 97 a validation on the same
  instructions. That the misses cost the time is a reading. [shown/hyp; r63]
- **S6. The A53's 2-way instruction cache.** `op` at 13.7 KB covered 215
  of 256 sets; cycles followed refills (r14); r15's change retired 1.8%
  fewer instructions with 6.5x the refills, 6.2% slower. Yet a verdict
  laid within one way gained nothing and refilled 17% more (r26 A').
  [shown]
- **S7. Dispatch on aarch64.** LLVM builds a jump table only from 13 runs
  of cases (x86-64: 4); a 9-run match became a compare tree the A73
  mispredicted (183.5 against 157.8 ns). A 6-way jump taken in every
  frame tripled indirect mispredicts on Zen 3 (r35). [shown; r17, r35]
- **S8. Prologues charge every caller.** A function saving registers
  before it reads what to do made `{}` cost 96 instructions (r14);
  choosers that leave by a tail jump won. Argument promotion can turn
  that jump into a call; a reference argument made a pass hoist ten
  loads at every object (r61). [shown; r14, r17, r61]
- **S9. Inlining moves more than it saves.** Every op inlined: -2.79
  (r13); a choice inlined into callers changed `op`'s code, 5-30% slower
  on the same instructions (r14); `child` left out of line in two callers
  lost a held-out cell 5-8% (r21); a function left one caller is inlined
  and moves what follows (r25). Apply: read inlining per function. [shown]
- **S10. Stack per recursion level is a gate.** The depth bound fixes it
  (D 2026-11-20); many forms grew a frame by 16 bytes through
  register allocation, struct size (r57) or stack colouring (r58), up to
  +64 KiB at the bound (r30). [shown; mechanisms read from code]
- **S11. Fixed cost sets tiny cases.** `{}` 5.73 ns against 6.77, but a
  keyword adds 6-7 ns against 0.2-0.4 (r31); a member pass's setup lost
  tiny objects 6-10% at 215 against 216 instructions (r44); an object
  short of `required` paid a prologue, 1.27 (r64). Apply: time the
  smallest instance of every shape. [shown]
- **S12. Verdict first costs invalid instances.** Run before reporting,
  it took valid instances to 0.81 of master's with every error and small
  invalid ones 32-50% slower; size gates gave the gain back (r25, r27).
  [shown; r27]
- **S13. Order on invalid instances.** Counting `required` first took
  SchemaStore's invalid verdict to 0.79-0.84 (r28); a fixed keyword
  order is a bet that lost a held-out schema 7-8% (r30). [shown]
- **S14. Decide at compile time; count shapes first.** 97% of arrays have
  `items` alone (r52), 33,750 of 35,952 `if` calls are one schema's
  (r53), 81% of the frames of SchemaStore's valid instances run one op
  (r58); `Op::Required` chosen when compiled, 15.0 to 13.6 ns (r20).
  [shown; tuning set only]
- **S15. Lookups.** A hash that dropped a byte made 41.5 probes, which
  the in-order A53 paid and Zen 3 did not; an extra multiply cost Zen 3
  4-9% (r6). A loop holding a `bcmp` call lost 6-10% whether it ran or
  not (r20, r23). [shown]
- **S16. Bounds and access checks.** A 64-op window removed 37% of the
  verdict's checks for +4.72, +11.59, +8.31 (r57); smalti-json's proven
  unchecked reads gave +69.41 and cost one family on Zen 3 by a longer
  load chain (r59, r60; the chain hyp). [shown]
- **S17. Parse and compile.** smalti-json parses documents of a few
  hundred bytes in a third of `serde_json`'s time, tiny ones in twice
  (r12); total is 0.62-0.70 of `jsonschema`'s while the verdict's
  validate is 1.01-1.20 (r66). Metaschemas loaded once: compile 72.86 to
  1.49 us (r4). [shown]

## 3. Machines

- **H1. The cores pay differently.** A frame costs 17 ns on Zen 3 and 84
  on the A73 (r12); the A73 gains less from frame and dispatch changes
  (2% against 3-5%, r32) and more from access checks (8-9% against 4-7%,
  r48); allocation is 10.7% of every error there, 5.6% on Zen 3 (r31).
  [shown]
- **H2. One layout cannot decide on the A73.** The verdict read 1.050 of
  `jsonschema`'s in d16 and 0.980 in f64 (r66); its predictor drew
  `whole/geojson` 13-15% slow in two of five builds of one source (r20).
  [shown]
- **H3. A loss on one core alone.** r65's held-out A73 cells lost 14-15%
  (140.5 against 162 ns), Zen 3 within 5% in its scored layouts; r62's
  family lost on Zen 3 alone. Neither cause was located for the A73.
  [shown]
- **H4. The A53 left the rounds.** It changed no decision in rounds 26
  to 28 and took half the N2's hours; goal tables keep it, unscored.
  [rule; "The A53 dropped from rounds"; D 2026-11-19]

## 4. Process

- **P1. Fix the reading before timing.** Predictions, gates, how pads and
  flags are read: written down first, departures recorded. [rule; every
  round's "Method"]
- **P2. The held-out guard sees what tuning cannot.** `vsix-publish`
  37-40% (a pattern shape's cliff, r13), r21, r30, r37, r53, r55 (no
  tuning twin to aim at), r62, r65. Apply: read the file once, rebuild
  its shape as a synthetic tuning case, never profile it. [rule; D
  2026-11-09; r39]
- **P3. Reworks work when counters name the mechanism.** r53 to r54, r62
  to r63 (op-cache sets), r47 to r49, r34 to r36, r37 to r42; without
  one the lead closed (r30) or the form was left (r65). [shown]
- **P4. Gains do not port.** r40's change (+13.13) made again on the next
  master, same frames and instructions, was 1-2% slower (r43). Apply:
  measure again, never carry a number. [shown]
- **P5. Untimed gates catch most failures.** The merge's checks, golden
  hashes, every error dumped for both sets, the differential (about
  100,000 random schemas) with one-line-break controls, which kept
  finding gaps (r54, r60 to r64); a reviewer given the code found real
  bugs (r5, r11, r26, r27). [shown]
- **P6. Setup failures cost sessions.** Relative paths from a moved
  session directory (r55), scripts that lost their exec bits (r56),
  missing data links on the RAM disk (r58), inputs moved mid-session
  (r4, r23), other load (r22 set aside; r58 waited 1 h 39 of 5 h 55).
  Apply: a dry start of every queue before its timed run. [shown]
- **P7. A promise in the users' documents is a test nobody has run.** "Time
  stays in proportion to the instance" was false when it was first written
  down, after 83 rounds that timed ordinary instances, and measuring how much
  stack is enough showed a wrong verdict. Apply: before a document states a
  bound, make the instance that would break it. [shown; "Defects found before
  publication"]
- **P8. A planted fault counts as found only if it is not explained away.**
  The differential saw one 29 times and filed every case as `jsonschema`'s
  known error. Apply: test a label by its cause, and run the controls through
  the whole report. [shown; "Stage 7's differential"]

## 5. What this means for generated code

- **Carries over as it is:** the protocol (M1 to M13), counting in the
  timed binary (M14), untimed gates first (M16, P5), held-out rules (P2),
  fixed costs and the smallest instance of each shape (S11), the stack
  gate (S10) for functions on cycles, verdict first's cost (S12).
- **Changes shape:** there is no dispatch to place, but `.text` grows from
  4.9 MB to 26.4 MB for every schema of both sets, the largest module
  2.1 MB (r67): placement and front-end pressure become per schema, and
  the generator's order of first reference is the layout (S4, S5). Its
  `match`es on tags and names hit S7 on aarch64. Inlining is LLVM's in
  the harness's fat-LTO build and different in a user's build (S9).
- **Does not apply:** tuning `op`'s chooser, pass-ons, windows and side
  tables (S7, S8, S16's window); they are what generation removes.
