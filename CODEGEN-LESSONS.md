# Code generation: stage 10's own lessons

Capped at about 300 lines ("How to add a lesson", below). Every step of stage
10 (`CODEGEN.md`; its rules are `AGENTS.md`'s) reads `LESSONS.md` (the
runtime's, stages 3 to 6) and this file first, and adds to this file last.
Pointers as in `LESSONS.md` (`rN`, `D date`, `sj`), and `CG` for a section
of `CODEGEN.md`, `Qn` for `PLAN.md`'s open question n, a commit by its
hash. Tags: **[shown]** measured or checked; **[hyp]** a reading, not
measured; **[rule]** a decision in force, its reason at the pointer.

## The plan and its review (step 10.0)

- **G1. Review the plan against the code, and again after the first counts.**
  The first review found seven gaps before anything was built; the second, given
  the probe's counts, a throwaway's shortcuts taken for the design (list where it departs
  from the plan before counting) and costs (G29). Check each point: three were
  corrected. [shown; `187afa8`; D 2026-12-18; Q43, Q44]
- **G3. Errors borrow their schema.** A runtime error borrows `Program`,
  whose `const` and `enum` values are the registry's documents, so a
  `Validator` cannot own both in safe Rust: two `OnceLock` statics, which
  need `Registry` and `Schema` `Send` and `Sync` (asserted, promised).
  [rule; CG "What is shared, and how"; Q40]
- **G4. Read ratios against the counted binary.** `jsc` and `js` come
  from `jsco-a`; `jsc` in `jscg-a` is a control (within 1.4% in the probe);
  `jsm` has a binary of its own, since `macros` changes `jsonschema`. [rule; CG
  "Sides, binaries, phases, modes"; r67]
- **G5. The byte-identical gate.** A runtime commit for stage 10 whose
  `.text`, `.rodata`, `.data` and `.data.rel.ro` stay master's in every
  harness binary is not timed (Zen 3's d16 compared first). A public
  wrapper around a private function could change its inlining: expose
  public functions or new code. [rule; D 2026-12-17]
- **G6. Choose cases by compiled size, before timing:** percentiles by ops and
  the largest object, not file sizes, which count text a compile never reaches.
  [rule; r67 "Fixed before timing"]
- **G7. Know a session's own noise before reading a small gain.** Single cases
  moved more between layouts (`kw/any_of/valid` 0.436 and 0.350 on the A73) than
  the means (0.012); the same code ran at 24.1 and 31.3 ns in two binaries of one
  session. Two layouts on every core, the cases no variant changes read first, and
  the product's own A/As, placement too (r78). [shown; r67, r68; Q41; CG "The protocol"]

## Building the N2's binaries on Zen 3 (2026-12-17)

- **G9. A cross build differs from a native one in three places:** the host
  line of `rustc -vV` in build scripts' and proc-macros' metadata, rust-src's
  path in std's panic locations, the link (the N2's script). With them equal,
  Zen 3 builds the N2's binaries byte for byte, 101-110 s against 407-428 s.
  Confirm each build kind its first time; compare loaded sections, not md5s
  (r76). [shown; METRICS.md "The link"; D 2026-12-17; Q42; r67]

## The probe (step 10.1, round 67)

- **G13. Count before timing,** and count every head generation removes: the
  interpreter's own work is 50.3% of SchemaStore's valid verdict (Zen 3), half of
  it outside round 31's narrow heads. The estimate was conservative: 0.23-0.48 of
  the interpreter by group (0.3-0.85 estimated); verdict first costs invalid
  instances with every error 1.10-1.12, still ahead of `jsm`. [shown; r67, r77]
- **G16. `jsm` stays ahead on validation alone, for the verdict:** 1.27-1.34
  times until r77, level (0.98-1.05) in the counted build since step 10.8, but
  1.21-1.33 as a user builds both, as smalti-json's opt-in build is worth 1.3 to
  `jscg` and its profile 1.05 to `jsm`. State a user's build first, with both sides
  built so: r77's set ours against their fat LTO and read 1.32-1.39 for 1.27-1.33.
  The rest is fixed costs a call, names (G65), work kept
  at run time (a document for each key and `uniqueItems` by text until r79) and
  the document: stepping over a tape element takes 10 instructions, over a
  `serde_json` value 4. [shown; r67, r68 part 3, r77, r84]

## The design review (2026-12-18)

- **G23. Hand the edge to the runtime; do not copy its rules.** The depth
  bound: a conservative check (`d + h`) at the 730 subschemas on a cycle and the
  runtime's verdict past it, not four rules copied at the 16,710 a cycle reaches
  (G2). Look for a fallback exact by construction (also: an `unevaluated*` record a
  call, duplicate keys deferred). The depth flag is one thread-local for all modules, 0.8%
  to 5.9% fewer instructions than a `&Cell`. [rule; CG "The analyses"; r68, r73]

## The design probe (step 10.1b, round 68)

- **G27. The largest function is a wide object's, not inlining's.** At every
  finite B it was `utcm-monitor`'s 288-name pass (39 KB, fat LTO), past the
  table's one word of 64 names. A bit set past 64 took that away; the next was a
  member function by slot, of an object with `propertyNames`, which no table takes.
  B sets the 90th percentile (2.4 KB at B = 0, 4.1 at 4, 8.1 at 8). Objects' passes
  were 62.5% of the probe's lines, 24 bytes of code a line. [shown; r67, r68, r70]
- **G28. Put `#[inline]` on every generated function; `inline(always)` is not
  needed.** Fat LTO wrote in 98.2% of the `#[inline]` frames, a user's release
  94.5%. A plan that writes in everything off a cycle is not what is built: it
  expands to 99 MB (`sarif`). [shown; r68; CG "The analyses"]
- **G29. Copies and records made `ss/vector`'s 60 bytes a line:** copied member
  functions 36% of its code, 81% of the rest in functions carrying an
  `unevaluatedProperties` record. Written once, a member called from two sites is
  a call: 50% more instructions than with copies on `unist`. [shown; r68]
- **G32. Parts buy a user's release build its parallelism.** Cut at 3,000 lines,
  a large module builds 2.1 to 3.2 times faster in wall time for 7% to 12% more
  CPU; finer cuts buy little more for twice the CPU. In a crate of many modules
  (the harness) they change nothing. [shown; r68]
- **G57. Fix before timing, or counting, how a result is weighed.** The rule's
  fallback on compile cost took the slowest of six, and a decision after the
  results set it aside. The held-out set picks no variant, compile cost included.
  Round 80's rules, written before its count, settled its four choices. [shown,
  the last a rule; r68, r80; D 2026-12-18]
- **G39. What the steps cost on Zen 3:** 10.1b 2 h 40 min, 10.2 1 h 10, 10.3 2 h
  10, the held checks of 10.5 to 10.5c 3 h 18 as one queue, 10.5d's 2 h; 10.7's
  sessions 1 h 14, its profiles and counts 1 h; 10.8's round 1, G79; a form's checks
  1 h 49 to 2 h 30 beside 13 or 14 builds, its judged sessions 1 h 30 (the A73's 1 h 27);
  two forms together 2 h 14 (2 h 11).
  Apply: chained units; a canary a commit, the gate at the head. [cost; r68 to r83]

## The runtime's part (step 10.2, round 69)

- **G40. Dead code still moves a fat-LTO binary.** Functions no harness binary
  calls, dropped by LTO, still reordered the compile side. In a crate gated by
  bytes, new library code is `#[inline]`, compiled only where called, but not
  past the callee (a private function it calls, a derived `Debug`); compare the
  rlib's pre-link IR (`--emit=llvm-ir`, at the gate's path) first, a minute
  against the gate's 22. [shown; r69]

## The verdict's generator (step 10.3, round 70)

- **G47. Merge identical arms, again once functions are shared.** One or-pattern
  per distinct arm halved the longest member function and cut the sets' code by 3%;
  the arms that sharing made equal (15% under `b2`) cut 4% more, and the largest
  function from 39.7 KB to 20.2. [shown; r70, r75]
- **G49. Both sets' checks take minutes: run them on every emitter change,
  every design.** All six designs written in 6 s, each one's 535 modules in about a
  minute (4.4 to 4.8 GB). A fix of the arms form had changed the table form too.
  Before a rewrite, hash the old output. [shown; r68, r70, r72]
- **G50. A `git archive` tree is dated at its commit.** A commit made while a
  gate ran was older than master's artifacts, and Cargo reused them. Apply:
  date the unpacked tree when unpacking. Also: killing the shell that
  entered a container leaves its children running; kill the tree by PID. [shown; r70]

## The differential (step 10.5, round 71)

- **G52. Compiling random schemas' modules tests the emitter.** The first build
  found three kinds that do not build under `deny(warnings)`. Apply: every warning
  an error wherever modules are built, and generate from the documents' texts read
  back, which catches one that does not round-trip. Size a batch by its generated
  source: 1,000 random schemas built in 30 s, 208 chains at the bound in 2 to 12
  min, and one batch ran out of 62 GB. [shown; r69, r71]
- **G53. Verdicts cannot see the margin; pin where the hand-over comes.** A
  margin of 0, or an `h` one short, changes no verdict (a dropped check fails to
  build). A check that it comes the margin's levels early caught the margin at
  0 and 20; `h` one short passed it, and only the pinned level of each schema's
  first hand-over caught it. [shown; r70, r71]
- **G54. Break the generator on purpose, and name the check meant to catch
  it.** Three of 19 one-line breaks were caught by the differential alone. Labels
  written from a slice or from no run were wrong over the full inputs (two; four of
  r79's nine; one of r81's two): run every control on its inputs first. One not caught
  is a hole until its output is shown right, or its line not to run. [shown; r71-r81]
- **G59. Text that means something to the generator must never be a schema's.** Two
  rare characters that marked names were taken out of the schema's strings too: wrong
  verdicts that 112,542 differential schemas passed, found by reading. Apply: escape
  them in one function; put them in the random inputs. [shown; r71]

## The split and the printed forms (steps 10.5b and 10.5c, rounds 72 and 73)

- **G60. What prints nothing must not be in the tree.** Two nodes that differ must
  print differently, or equal functions are not shared (6 of 535 schemas; tested). A
  printed form keeps its number of lines, or the plan's sizes move. [shown; r72, r73]
- **G62. A third side says where to look, and is cheap.** The tree's own verdict
  tells a wrong decision from a wrong print; the trees alone, without rustc, take
  54,454 schemas in 16 s. Break a new check before trusting it: tampered output
  passed the reader once. Code the trees share is blamed on deciding (r81). [shown; r72]
- **G64. Writing code for a proof found work nobody saw.** `skip(v.len())` walked
  every object with `required` twice: 5.3% of all instructions. Apply: for each loop
  the printer writes, say how often it runs in the usual case. [shown; r73]
- **G65. Size a printed form or a lead by two texts in one binary, counted, not by
  the profile.** A script rewrites all 294 modules, a minute a lead; give each text
  both sides. The profile misled both ways (4% of the samples gave 9%, 17% gave 11%);
  the counts held when timed (+95.9 counted, +110 and +99 judged; r80, +23.4 and +8.2:
  +16 to +28, +4 to +14), read in both orders (G88). Count the rival's form too.
  A result that mirrors an earlier one is an old binary; a figure that opens a step is
  counted two ways (r75's 73% of the arms were 15%). [shown; r73, r75, r77-r80]

## `validate` (step 10.4, round 74)

- **G68. "By construction" hides what is not done; compare every result.** Valid
  instances went to the runtime too, every report equal; the reports found the runtime
  giving two verdicts for a key written twice, which 193,894 schemas by `is_valid`
  could not. Apply: read the generated text, or count its calls. [shown; r74]

## Merged arms (step 10.5d, round 75), and the proof trial

- **G71. What the plan reads changes its choices more than the code.** The merged
  arms alone counted -0.1% (the compiler folds equal ones, hyp); the plan, reading
  fewer lines, wrote other functions in: -19% to +16% for one schema. Member functions
  written in by the plan put 722 frames out of line (+8.8 weighted); the same
  `#[inline]`, the plan as before, gave +23.4 (but G88). Sizing them by their arms
  (r81): +10.6. Count a change under the old plan too. [shown; r75, r80, r81]
- **G72. Aim the checks at what a proof would trust.** All four faults the
  generator had, and one of the proof trial's own, were in printing, which a
  proof of deciding leaves out; `num.rs`, where five were, is the first to
  prove. [shown; `CODEGEN-PROOF.md`, "What each proof would have caught"]
- **G73. Tuning keeps to what a proof can follow:** forms Verus takes (no
  function pointers, `LazyLock` or `enumerate`), and a reason beside each
  shortcut (*Choice*). Two stages proves cheapest; arms grow fastest (20 M units
  at 48 names against 6). [shown on a subset; `CODEGEN-PROOF.md`, "The printed
  Rust", "The designs"; D 2026-12-18]
- **G74. Prove the checker, not the analysis.** A checker of 50 lines accepts
  any placing of the depth checks that has one on each cycle. One proof for the
  generator is cheaper than a step for each module, whose cost grows with its
  names. [shown on a subset; `CODEGEN-PROOF.md`, "Cycles", "Growth"]

## The harness's side (step 10.6, round 76)

- **G75. What the compiler is told is part of the bytes, though it compiles to
  nothing.** Declaring a Cargo feature renamed the symbols of the N2's form (its
  wrapper hashes `--check-cfg`) and so reordered binaries that do not use it;
  Zen 3's own did not move. Apply: a canary of each form. [shown; r76]
- **G76. Check the yardstick's settings as you check your own side.** `jsm` asserted
  draft 7's `contentMediaType`: three cases disagreed, and five more would have been
  timed doing extra work, without a sign. Apply: `check` a side's whole set first, and
  ask which agreeing cases share a difference's cause. [shown; r76]

## Tuning (step 10.8, rounds 78 to 83)

- **G79. One memory cap for every queue, the RAM disk in it.** Five queues, each
  within a bound of its own, filled 62 GB and cost five hours. A lock asked whole waits
  while builds hold it shared: count after them. Check a batch list copied from another
  branch against the head. [cost; r78, r79]
- **G80. Code written into a pass, or a table built for every input, is paid for by
  small inputs.** An inlined `enum`'s switch cost objects of one member 15% on the A73,
  which the held-out guard alone showed; a table for every array ran
  `kw/unique_items/invalid` 2.8 times as long, 16 items on the stack 0.52. Keep rare
  keywords out of line, give small inputs a path, read their rows. [shown; r77-r79]
- **G81. A jump on the data can cost more than the instructions it saves.** On Zen 3 an
  `enum` asked for 32 strings in turn lost 6% to 16% at 19% fewer instructions, and 51
  names asked in a pass lost 3% to 9% of the total, after a parse more than in a loop. A
  hash has no such branch. Count branch misses, on lists and on total. [shown; r78]
- **G83. Key a hash by what equality compares first, and test that alone.** Numbers
  equal in smalti-json's three forms share their correctly rounded `f64`, which
  `num::cmp` reads first. 48,580 arrays held it; of two broken keys they caught both,
  the differential one. [shown; r79]
- **G84. A loss in total alone may be the allocator's: count page faults first.**
  `ss/sarif` lost 33% in total on Zen 3 at 0.27 of its validation; a rework dropping a
  heap table left the faults as they were, and glibc kept from returning its memory gave
  0.54 of the old total. Run the row alone and under `GLIBC_TUNABLES`. [shown; r79]
- **G85. Count each half of a lead alone, and a constant on the text it bounds.** Of
  round 77's +18.6 for two, the first counted +23.4, the second -3.3; the 16 KB budget
  gave +14.9 on one text, +7.5 on the kept: leads that write code in share. [shown; r80]
- **G88. Read a count's rows slower in both orders against the rows the change leaves
  alone.** Form A's six passed as placement and it lost held-out cells; a rework read from
  them lost nothing (r80). But in six forms rows of unchanged text were flagged as often
  (idea 3: 3 of 83, 5 of 322): on rows of tens of cycles neither the flag nor level
  counters settle it (G91). Leads writing different code added: +28.5, +22.2, +10.6 alone,
  +58.4 together (cf. G85). [shown; r80, r81]
- **G89. Checks drawn for the old code miss the new code's cases.** No input held two
  names of five to seven bytes alike in their first four: a control reading them by four
  bytes passed every check until random objects drew from 82 names of every length.
  "Twice as deep, under twice the code" failed linear growth once a change made its
  fixed part negative: bound growth per level. [shown; r81]
- **G90. A count promises, the clock measures, the held-out set decides.** Ideas 1 and 2
  counted +51.0 and were judged at +34 to +48, idea 1 alone at +22 to +29 of +28.5; each
  gained 3% to 4% in the mean and made held-out schemas 6% to 12% slower. Five of step
  10.8's seven judged forms lost held-out cells, all with a gain by the score. Apply: fix
  the one rework, and what a second failure drops, before timing; choose between forms by
  their worst rows, not the mean (r78). [shown; r78 to r82]
- **G91. Level counters do not clear a small row.** `ss/odgs-standard-metrics/invalid`
  lost 8% to 16% at the same 80 instructions, its counted cycles no worse; the two rows
  the count did flag were within 1%. On rows of tens of cycles, ask the clock. [shown; r82]
- **G92. Write the test for a disturbed session before reading it, and what a second
  failure means:** each run against its build's others, the median over all rows. Left
  alone, runs agree within 0.24%, beside other work up to 0.55%; but the next compiler's
  n23 stood off by 0.35% and, timed again, by 0.30% with nothing else running: a threshold
  may be one layout's. [shown, the last hyp; r82, r83]
- **G93. One build's placement can move a layout by as much as the bar, and a cell in two
  layouts.** Idea 1's d16 scored +21.8, its pad +32.2: read the change from pad to pad too.
  Of three cells slower in two layouts after the fixes of 2026-12-22, one had two levels in
  one and the same binary, and two lay in a baseline whose total was below its own parse and
  validation. Read each run, and the parts beside the total, before blaming a change.
  [shown; r82, r84]
- **G94. An approval up to "the largest reading seen" fails by chance the next time.** The
  same code repeated its score (+110 and +99, then +109 and +114) and its losing cells, but
  `ss/devinit`'s 17% limit, the largest reading of two layouts, was passed at 18.1% and
  18.5% in the third. Apply: approve a loss by its cause, naming every phase and
  mode, with a limit past the noise; say too whether a form that is not to be shipped can
  stop the one built on it. [shown; r83]
- **G95. Bringing a change back: read the diff against both parents, then ask what the later
  changes still act on.** One seam had grown (`propertyNames` asked the table the form takes
  out), and one idea had nothing left to change: 535 texts hashed with and without it showed
  that in minutes, before any build. A pinned module has to show each change. [shown; r83]
- **G96. A gain over many schemas repeats, on the held-out set too** (validation for the
  verdict 0.89 in r78, 0.88 in r83), and so does a loss with a cause (`ss/devinit`'s jump,
  G81); of round 82's two held-out losses one came back to the digit (1.124) and one did not
  follow the change again. Two changes add: +24 to +31 on top of the first, +22 to +29
  alone (cf. G88). [shown; r78, r82, r83]
- **G97. A test that skips without its data must be seen to skip.** Every test of the suite
  did but one, and only a clone without `data/` showed it: the first `cargo test` a stranger
  ran would have failed. Apply: the merge's checks once in a clean clone before publishing.
  [shown; stage 9]
- **G98. A missing answer is not `false`.** The generator took a loop of `$ref`s alone for a
  subschema that fails, as the runtime took the depth bound, and `not` made it valid. An
  analysis that gives up needs a third value, and a test under an inversion. [shown; `aef2b03`]
- **G99. Rehearse the start of a night's run on the real binaries.** The queue and its rules
  had been tried on made-up processes, clean and disturbed; the first start still stopped at
  its trial pass, since the number of rows expected was assumed and not read (48, not 52).
  Run the trial pass itself beforehand. The table: 33 binaries, 3 h 18 min on Zen 3,
  4 h 27 min on the N2. [cost; r84]

## How to add a lesson

- **When:** at the end of every stage 10 step, with its record.
- **What:** what worked, what did not, what surprised, and what the step's
  timed work and builds cost. One lesson a finding, in two to four lines: the
  lesson, how to apply it, its evidence (round, section, decision, commit) and
  its tag. Style: `AGENTS.md`, "How the record is written".
- **Numbering:** the next G number; numbers are never reused.
- **Overturned:** a lesson a later step refutes or narrows is revised, or
  marked "Superseded by Gn (step, date)" with its reason; not deleted. One
  that revises a lesson of `LESSONS.md` says so there too.
- **At the cap:** merge related lessons and retire superseded ones, their
  detail moved to `METRICS.md` or `CODEGEN.md`.
- **Merged so far:** G2 into G23; G10, G11, G12 into G9; G20 into G17; G21 and
  G58 into G7; G22 into G1; G25 into G28; G26 into G24; G34 into G16; G35, G36,
  G37 into G57; G38 into G49; G41 into G40; G45 and G51 into G39; G48 into G27;
  G56 into G55; G63 into G62; G66 into G54; G67 into G47; G8 into G23; G30
  into G29; G33 into G23; G42 into G40; G19 and G61 into G49; G18 into G14;
  G15 into G14; G43 into G40; G46 into G53; G69 into G68; G14 into G13; G44
  and G55 into G52; G77 and G78 into G65; G86 into G85;
  G17 into G27; G82 into G90; G87 into G88; G24 into G1; G31 into G23; G70 into G65.
