# The generator's proof trial (stage 10, for step 10.5b)

2026-12-18. Untimed. It answers what the Decision of 2026-12-18
(`PLAN.md`, "the generator is kept provable") needs before step 10.5b:
whether the proof is possible, what shape the tree should have, and which
printed Rust a proof can read. It is a trial on a subset, not the product's
proof. Its sources are in `proof-trial/`. (H) marks a hypothesis: not tried.

## The answer

- **Possible, in two parts.** The deciding half is proved once, for every
  program of the subset and every value. The printed text cannot be covered
  that way: what ties it to its tree is either trust with checks, or a proof
  step for each module. The proof of the first and one module's were done.
- **One module the generator wrote was proved** against the decision's
  theorem, after five of its printed forms were written another way.
- **Recommended:** split as decided, with the tree below. Trust the printer,
  with the two checks of step 10.5b. Use the proof of a module as a tool for
  a sample of modules, not as a step users run. Whether to do the whole
  proof stays a question for after step 10.8.

## The theorem

> If a function of the tree gives an answer (does not hand over), the
> program says that answer of that value.

"The program says" (`split/program.rs`, `says`) has no depth and no order of
evaluation: a subschema's answer is the "and" of its keywords' answers, a
missing answer counts for nothing, and unfolding further never changes an
answer (`lemma_more`). A program that never reaches an answer
(`{"$ref": "#"}`) says nothing, so generated code must hand over there.
Against the first version (`gen/`), which counted the interpreter's depth:

| | `gen/` | `split/` |
|---|---|---|
| stated against | the meaning with the interpreter's depth | the meaning alone |
| covers | the emitters as running Rust; three object forms; arms shared; `$ref`s followed; the name table built and looked up; four deferred containers | the step as a function; `$ref` followed once |
| code lines (Rust, specification and proof) | 2,274, the table and the loop included | 511 (`program`, `tree`, `step`) |
| checked | 93 items, 12.2 M units | 19 items, 1.1 M units |

Units are the solver's resource count, which does not depend on the
machine's load. **What the weaker statement gives up:** the margin. Where
the interpreter itself stops at its bound, generated code that decides is
right by the meaning and differs from the interpreter. The near-bound tests
keep that (`CODEGEN-LESSONS.md`, G46, G53).

## Cycles: a certificate, checked

The graph analysis needs no proof. It hands over, for each function,
whether it checks the depth and a rank; a checker of 50 lines, itself
proved (`split/step.rs`, `check`), accepts them if every call goes to a
lower rank or into a function that checks the depth (every call enters one
level deeper or more). So every cycle has a check and the depth grows round
it. Today's `h` (`graph.rs`) should serve as the rank (H). The same measure
proves that the module terminates.

## The tree

Six kinds were proved: `Test` (types), `True`, `Call` (a function, how much
deeper), `Not`, `Each` (an array's elements), `Members` (an object: names, a
node for each, one for any other name, the required slots). A function is a
list of nodes, its check and its rank. Proposed for step 10.5b:

| node | says | `emit.rs` today | tried |
|---|---|---|---|
| `Const`, `Test(types)` | always, never; the value has one of the types | `type_test`, `code` | yes |
| `Call(f, inc, record)` | function `f` holds, entered `inc` deeper | `follow`, `call`, `code`, `function` | yes, without the record |
| `Not(n)`, `All`, `Any`, `One` | of nodes: none, all, some, exactly one holds | `any_of`, `one_of`, `all_of_by`, `body` | `Not` and `All`; `Any` in `gen/` |
| `If(c, then, else)` | the branch `c` picks holds | `if_op` | (H) |
| `Number(tests)`, `Text(tests)`, `Size(min, max)` | bounds and multiples; lengths and a pattern; a count within bounds | `number_expr`, `string_expr`, `pattern_expr`, `op` | (H) |
| `Equal(values)` | the value equals one of them | `const_expr`, `enum_expr`, `str_set` | (H) |
| `Elements(prefix, rest, contains, unique)` | an array's keywords in one pass | `items` | `rest` alone |
| `Members(names, nodes, other, required, patterns, dependents, name)` | an object's keywords in one pass | `object` | without the last three |
| `Tagged(key, cases, n)` | `n`, the cases the tag rules out left away | `ruled_out`, `tag_line`, `all_of_by` | (H) |
| `Unevaluated(n)`, and a "marks" field on the nodes that write a record | `n` holds of what nothing marked | `takes_rec`, `body`, `items`, `object` | (H) |

- **Fields without meaning** stay out of what is proved and are still
  decided in the tree, so that the printer decides nothing: the lookup (a
  chain or a table), the form, "defer containers", the early length test,
  slots sharing an arm, inlining, parts. With no order in the meaning,
  **deferral needs no lemma in the deciding half**, only in the loop's.
- **Each shortcut needs its reason as a lemma.** The early length test's was
  proved as the example (`lemma_len`: fewer members than required names
  cannot hold them all; 16 lines). A rule-out by tag, the collapsed `$ref`s
  and the dispatches need one each (H).
- **Records are the largest unknown** (H): a node then gives an answer and a
  set of marks, and the order of merging may matter.

**What in `emit.rs` breaks the rule "no decision reads printed text"**, so
must move onto the tree (read at `1b91688`):

1. slots share an arm when their texts are equal (`arms_of`);
2. functions are shared by text, to a fixed point, with marked names renamed
   (the cause of step 10.5's wrong verdict);
3. the call graph and the taken addresses are read back from the marked
   names (`tokens`);
4. `any_of` and `one_of` compare a rule-out's text with `"false"`, and
   `fail` any test's with `"true"` and `"false"`;
5. the inlining plan's sizes and the cut into parts are line counts of text
   (`lines`);
6. statics are interned by their text (`item`).

The output can stay the same byte for byte (H, from reading): 1, 2 and 6
become equality of nodes, if no two different nodes print alike; 5 needs the
line count as a function of the node, which a test compares with the text,
and is where identity is most likely to break.

## The printed Rust

`order.rs`, the module of a schema with a nested object, `required`, and a
cycle through an array's elements (`module/order.json`), written by the
generator at `1fd2370` under `b2`, unchanged: Verus refuses it. Form by form
(`run.sh forms`; the last seven rows from other keywords and designs, each
form alone):

| printed form | Verus | a form it takes |
|---|---|---|
| `NEAR.with(..)`, `thread_local!`, or a `&Cell` | refused | two functions of the support module, `near()` and `take()` |
| `for (j, (key, val)) in v.object_iter().enumerate()` | refused | `while let Some((key, val)) = it.next()` and a counter |
| `.enumerate().skip(n)` | refused | the support module's iterator from the `n`th member |
| `for item in v.array_iter()` | taken, nothing known of it | `while let` over `next` |
| `match key { "at" => 0, .. }`, `matches!(s, "a" \| "b")` | taken, nothing known when no name matches | a chain of `==` |
| the merged loop over kept and later members, `let .. else`, `continue`, `[None; 4]`, `seen \|= 1 << slot`, `match slot` | taken | -- |
| a table of function pointers (`rt::Code::F`) | refused | a direct call |
| `static T: rt::Table = ..` | refused | `exec static` with what it promises (a word plain Rust does not have), or a function returning it |
| `P[1]`, `K[0]` (`LazyLock`) | refused | a function for each |
| `cmp(a, b).is_gt()` | refused | a `match` on the `Ordering` |
| `n.div_ceil(4)` | refused | `(n + 3) / 4`, where it cannot overflow |
| `contained += 1` | needs a bound | a test, or a loop that bounds it |
| `v.as_str() == Some("x")`, `i128::from(i)`, `unwrap_or`, guards, a block as a test, `&mut *a` | taken | -- |

Since step 10.5c (`METRICS.md`, round 73) the generator prints the third
column's forms, but for the table of function pointers and the statics, and
the trial's module, written anew, is proved with no replacement. `module/`
and `split/` here keep the text of `1fd2370`, which the table describes.

Accepted forms change the text, so they are not for step 10.5b's
byte-identical gate but for a step of their own after it, its machine code
compared and, where it differs, judged. That they cost no speed is (H).

**A loop shared by every object** (in the support module, proved once) may
call back into the module only through a closure. Through a trait or a
function's name Verus refuses it as soon as the schema has a cycle ("cyclic
self-reference"). Through a closure it is proved, with termination and the
flag, and a depth that does not grow is refused (`forms/closure.rs`, on a
small loop). `gen/walk.rs` proves the real loop, over a trait; that its proof
carries over to a closure, and that the closure costs no speed, is (H). It
would take most of the proof out of each module, and most of the text.

**The proof of the module** (`split/order.rs`): its verdict is the meaning
of its program, given only what "Assumed" lists. 18 items, 15.1 M units, 4.4 s
of solver time. 128 lines of proof beside 141 of code, with 82 lines of
constants and lemmas before them; the lines in its two object functions are
the same text but for names and numbers, so the printer could write them.
`run.sh split` checks that the code proved is the accepted text. Its program
and tree were written by hand from the schema, not taken from the generator.

**Growth** (`run.sh modules`): a proof of one object alone, no deferral or
cycle, by its number of names (looked up by a chain), in millions of units:

| names | 4 | 8 | 16 | 32 | 48 |
|---|---:|---:|---:|---:|---:|
| two stages | 1.41 | 1.54 | 1.97 | 3.56 | 6.10 |
| arms | 1.42 | 1.62 | 2.52 | 6.62 | 20.17 |

So a proof for every module costs more than the one proof, for ever: the two
sets have 535 modules, some with hundreds of names.

## The designs

| | once for all | in a module's text | rank |
|---|---|---|---|
| two stages (`b2`, `p2`) | 154 lines (arms shared) | taken; one member function, a loop that is the same for every object | 1 |
| arms (`ba`, `pa`) | 60 lines | taken; the loop's control flow repeated in each arm; grows fastest | 2 |
| table (`bt`, `pt`) | 53 lines, and the arms' up to 8 names | refused: function pointers | 3 |

- **In the deciding half the forms hardly differ** (about 100 lines of
  2,274). In the printed text they do, and there two stages is best.
- **The inlining policy does not reach the proof:** an attribute has no
  meaning. The probe's two loops with a nested function were not proved; the
  budget's one merged loop was.
- **Default: `b2`.** Confidence: high that the table forms come last, medium
  that two stages beats arms, and none either way between `b2` and `p2`.

## What each proof would have caught

The project's recorded wrong verdicts and faults, by where they were:

| target | recorded faults there | a proof would exclude | stays trusted | tuning undoes it |
|---|---|---|---|---|
| front end (`schema.rs`, lowering) | 1 wrong verdict (a metaschema named by its `$id`, round 11) | it, if the specification's reading is right | a formal JSON Schema for three drafts, written by us | rarely: 6 commits since 2026-11-05 (33 in `program.rs`) |
| the interpreter | none that a search of the record found after a merge | wrong placement, reordering | accessors, matcher, numbers | at each round: 81 commits to `validate.rs` |
| the deciding half | none | the controls' kinds (below) | the printer, the lowering | when a node or a shortcut changes |
| the printer, by a proof of each module | 4: three modules rustc refuses or warns of, one wrong verdict (names cut) | the fourth; rustc finds the other three | Verus, rustc | never: run again |
| shared routines (`num.rs`, `rt`) | 5, found by review (rounds 5 and 10): wrong keys for `uniqueItems`, exponents cut or overflowing, a divisor's overflow, a guess not recorded, an `f64` misread; and 6 verdicts lost to the reader's rounding | the first four; the misread `f64` only if the accessor's contract says it can be wrong | accessors | rarely: 5 commits to `num.rs` |
| no panics, termination | 2 of those (overflows) | them | -- | at each change of the code covered |

- **By faults found, `num.rs` comes first,** for the interpreter and generated
  code alike. It needs no tree and no meaning of a program.
- **A proof of the generator is not worth doing yet.** It would have caught
  none of the four bugs the generator had: all were in printing. It is
  possible, and cheap to keep possible, which is what step 10.5b does.
- **The four were in the part that stays trusted,** and so was one of this
  trial's: its printer (`proof-trial/print.rs`) first left out "if the value
  is an object", with the theorem proved. Step 10.5b's two checks aim there:
  reading names and numbers back catches cut names, the tree's evaluator a
  wrong printed test.

**The proof's statement in two steps:** generated code against the lowered
program (this trial), then, if ever, the front end against JSON Schema. The
first does not need the second. **The tool:** Verus, because it checked the
emitters, the certificate's checker and a printed module as Rust. Lean or
Rocq could hold the theorem, but would need a model of the Rust beside it
(H; neither tried).

## Controls

Each is one change that Verus must reject; 39 of 39 were rejected, and 4
more of the modules by size (one type, one required name, in each form).

- `split/`: **the wrong compile step** (`additionalProperties` forgotten),
  the step's others (a required name dropped, a lone `$ref` taken as true,
  `not` forgotten), the certificate (an equal rank let through, in its
  statement and in its checker), the text (another type, a short mask, the
  bound without the flag, no check, no growth of the depth, another member's
  function, a name misspelt, the fifth container skipped, the length test
  one too high).
- `gen/`: 24, among them `h` one short, which no test of verdicts can see
  (G46). Removing the margin is accepted, as expected.

## Assumed

No `assume`, no `admit`. Beside Verus, its solver and rustc, every
`external_body` and uninterpreted function:

- **smalti-json's accessors** as functions of an abstract value (`is_object`,
  `is_array`, `len`, the two iterators, and fewer members than
  `usize::MAX`); `rt::type_matches`, `rt::is_container`.
- **The depth flag** behaves as a token: what `near()` sets, `take()` reads.
- **The interpreter** gives the program's meaning where generated code hands
  over, if the program has one.
- **In `gen/`:** names of at most 16 bytes are equal when their heads are;
  the hash is a function of the head; pointers of 64 bits.

## The support module after round 79

Round 79 (`METRICS.md`) changed what three keywords ask of the support module
(`rt`), which a proof of generated code takes as given, as it takes `num.rs`.
What a proof would need beside the trial's:

- **`uniqueItems` by a key** (`rt::has_duplicate`): that items `equal` holds
  between share a key and a hash. For numbers this rests on `num::cmp`, which
  compares two numbers' correctly rounded `f64`s first, so that equal numbers
  have one; `equal.rs`'s `canonical`, the old form's text, rested on the same
  (`approx`), and the faults of this kind recorded above ("wrong keys for
  `uniqueItems`") were in that `f64`.
- **`propertyNames` on the name:** the tests on a name are the tree's and
  printed as any test of a string is; where they apply, no document is built
  for the name (`rt::key_doc`), and nothing of it is left to trust.
- **`multipleOf` by a prepared divisor** (`rt::multiple_int`,
  `rt::multiple_dec`): the interpreter's arithmetic for `Mult`, copied, equal
  to the exact rule on numbers of every form. The interpreter's own needs the
  same; the support test checks both against the runtime.

Nothing else is new: each is a function of the support module, as
`rt::type_matches` is.

## Not tested

- Every (H) above, and objects of over 64 names.
- A module with a table lookup, parts, or the arms, table or probe designs
  proved as printed. `gen/` proves the table's lookup and building alone.

## Running it again

`proof-trial/run.sh all` (some minutes), or `split`, `forms`, `gen`,
`controls`, `run` or `modules` alone, with Verus 0.2026.10.04.426d8b0
(`VERUS_DIR` its directory) and rustc 1.98.1, offline; logs go to `OUT`. Not a
merge check.
