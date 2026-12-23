# Findings about smalti-json

What building a JSON Schema validator turned up about smalti-json: what was
easy, awkward or missing, and every bug with the input that showed it.
Ranked by importance; each gap says what was needed, what the tool did
instead, and what API would help. API changes are the maintainer's decision.

## Summary (2026-11-05)

- **No bug found.** The suite's 1403 in-scope cases pass, 431 schemas
  validate against the metaschema, and every smalti-json behaviour the
  tool met was the documented one.
- **The one correctness gap was numbers' exact values** (1 below): a
  validator decides on the mathematical value of the literal, and for
  ordinary floats smalti-json kept only the `f64`. Its round 177 keeps the
  literal on request, and the six verdicts in `tests/edges.rs` are right
  since stage 1; what it costs, and what in smalti-json would make it
  free, is in 1.
- **The largest amount of workaround code is numbers too** (2-4):
  telling a raw number from a float, "is this an integer", exact
  comparison across the three forms, `multipleOf`: `src/num.rs`, about 550
  lines with tests.
- Then deep equality, JSON Pointer, value identity, and making a `Value`
  from a Rust string (5-8). Lookup cost (9) is documented and cheap to
  work around.
- **Easy, and worth saying:** `reject_duplicate_keys` made the data-model
  question a one-liner; the reuse path (`parse_from_with`) fitted the
  JSON-lines input directly; the writer builders wrote the `--json` output
  with no friction; strings are `&str`, so code-point lengths are std's
  `chars().count()`; `object_iter`/`array_iter` plus `len()` covered every
  walk.

## 1. A float's literal is lost, so some verdicts are wrong (important; fixed in stage 1, and without a second parse since smalti-json's round 182)

**Needed:** JSON Schema compares the numbers the document *spells*:
`{"maximum": 0.1}` rejects `0.1000000000000000000001`, `1e41` is
10^41 exactly, `1e-400` is not an integer. Until its round 182
smalti-json kept the literal only for a raw number (an integer past 64
bits, a float past `f64`'s range); every other float was its correctly
rounded `f64`.

**Wrong verdicts this gave** (pinned in `tests/edges.rs`,
`numbers_as_written`):

| schema | instance | right | before stage 1 | why |
|---|---|---|---|---|
| `{"maximum":0.1}` | `0.1000000000000000000001` | invalid | valid | rounds to the `f64` of 0.1 |
| `{"multipleOf":0.1}` | `0.1000000000000000000001` | invalid | valid | same |
| `{"const":0.1}` | `0.1000000000000000000001` | invalid | valid | same |
| `{"minimum":100000000000000000000000000000000000000001}` | `1e41` | invalid | valid | `1e41` reads as 100000000000000000620008645040778319495168 |
| `{"type":"integer"}` | `1e-400` | invalid | valid | reads as `0.0` |
| `{"multipleOf":7}` | `1e-400` | invalid | valid | same |

The suite has no such case (its "bignum" tests use integers, which are
raw, and `1e308`, which `multipleOf` decides the same either way), so the
suite passes regardless.

**Done (stage 1, 2026-11-05):** smalti-json's round 177 added the
opt-in literal of every number (`ParseOptions::keep_number_text`,
`Value::as_number_text`). The tool parsed every schema with it, decided
an instance's numbers on their `f64` wherever the `f64` decides (correct
rounding is monotone, so floats that differ order their numbers exactly)
and on the literal where it does not (a tie, an integral float,
`multipleOf`), and parsed an instance again with its literals when a
float could not decide. The six verdicts above are right.

**Done since (smalti-json's round 182, 2026-11-06, and round 10 here):**
smalti-json now keeps, on its default parse, the literal of every float
whose `f64` cannot stand for it: sixteen significant digits or more, a
subnormal or zero `f64` for a value that is not zero, an exponent of
65,536 or more. Every other float is a decimal of at most 15 significant
digits whose `f64` is normal, and such a decimal is its `f64`'s shortest
spelling (`src/num.rs`, module documentation). So the tool decides every
number exactly on the default parse, with no option and no second parse.
A kept literal whose explicit exponent is 65,536 or more, which
smalti-json's reader (as core's) stops reading, takes its `f64` from its
exact digits rather than from `as_f64`, which can misread it when leading
zeros bring the value back into range (its docs/CONFORMANCE.md). One
limit remains: a number whose exponent, as written or once its digits are
normalised, reaches 10^36 in magnitude is read with an exponent of 10^36
or near it. Two such numbers may compare as equal though they differ, or
as different though they are one number spelled twice, and the verdict is
then wrong, in either direction: `{"const": 1e(10^37)}` accepts
`1e(2*10^37)`, and `uniqueItems` refuses the two as equal and accepts
`[1e(10^36), 0.1e(10^36+1)]`, one number twice, so that an instance alone
can bring it about.

**What would have helped** before round 177, from smallest to largest:
- **Underflow as raw**: read a non-zero literal that rounds to zero
  (`1e-400`) as a raw number, as `1e400` already is. Symmetric with
  overflow, rare in practice, and it fixes the two `1e-400` rows.
- **A literal for every number**, opt-in: e.g.
  `ParseOptions::keep_number_literals(true)`, after which
  `Value::number_literal() -> Option<&'a str>` returns any number's text
  as written (a float would keep an offset into the copied input, as a raw
  number does). Fixes every row. Its cost on the parse is a measurement
  question under smalti-json's rules.
- Or: read a float whose literal is not exactly its `f64` as raw, behind
  an option. Most decimal fractions round, so this is close to the
  previous option in cost.

## 2. No public way to know a number is raw

**Needed:** to pick the comparison: integer, float, or literal.
`Value::raw_number` exists but is `pub(crate)`.

**Done instead:** `to_number_text` returns `Cow::Borrowed` for a raw
number and `Cow::Owned` (a new `String`) for every other number, so the
tool first matched on the `Cow` variant, which allocated for every float.
Now (`num::Num::of`) a float below 2^127 in magnitude is taken as not raw
without asking (a raw integer is at least that large, a raw float
infinite), and only larger ones pay for the text. Both are inferences
from documented behaviour, not a contract.

**What would help:** make `raw_number` public (say
`Value::as_raw_number() -> Option<&'a str>`), or a number enum:
`Value::as_number() -> Option<Number<'a>>` with `U64(u64)`, `I64(i64)`,
`F64(f64)`, `Raw(&'a str)`, which says in one call which form a number is
in, with `match` exhaustiveness over the forms.

## 3. "Is this number an integer" in JSON Schema's sense

**Needed:** `"type": "integer"` accepts any number with a zero fractional
part: `1.0`, `1e3`, `1.5e400`. smalti-json's integer accessors follow
JSON's grammar on purpose (`as_i64` is `None` for `1.0`), and a raw float
like `1.5e400` has no accessor but its text.

**Done instead:** `as_f64().fract() == 0` for floats; for raw literals,
the tool's own decimal parser (`num::Decimal::parse`, normalising digits
and exponent) and `exp >= 0`.

**What would help:** `Value::is_integral()` (true for any number whose
value is an integer, whatever its spelling), or `is_integral` on the enum
of 2. Cheap for every form; the raw case needs the normalisation the tool
wrote.

## 4. Exact comparison of numbers across forms

**Needed:** `minimum`, `maximum`, `const`, `enum`, `uniqueItems` compare
numbers by value across forms: `u64` against `f64` (`9007199254740993`
is above `9007199254740992.0`, which `as_f64` cannot see), a raw integer
against a float (`18446744073709551616` equals `18446744073709551616.0`),
a raw float against anything (`1e400` against `1.7976931348623157e308`).

**Done instead:** `num::cmp`: integer against integer and float against
float directly; integer against float exactly (truncate the float, compare
as `i128`, then the fraction); anything with a raw number through an exact
decimal. `multipleOf` is decided with a small big-integer remainder whose
cost is bounded by the digit strings, not the exponents (`1e1000000000`
costs nothing extra).

**What would help:** `Value::cmp_number(&self, other: &Value) ->
Option<Ordering>` (exact; `None` if either is not a number), or `Ord` on
the `Number` enum of 2. `multipleOf` is JSON Schema's own and can stay in
the application.

## 5. Deep equality

**Needed:** `const`, `enum`, `uniqueItems`: values equal by type and
content, numbers by value (`1` equals `1.0`), objects whatever their member
order. `Value` has no `PartialEq`.

**Done instead:** `equal::equal` (recursive; pairwise member lookup for
small objects, a sorted copy of one side for larger ones) and
`equal::canonical` (a text equal exactly for equal values, for hashing
the items of a large `uniqueItems` array).

**What would help:** a documented `Value::json_eq(&other)`, perhaps with
the number rule as a parameter: JSON Schema's (by value) is one of several
reasonable choices; "same spelling" and "same form" are others. Lower
priority than 1-4: the recursion is short once numbers compare.

## 6. JSON Pointer

**Needed:** following `$ref` fragments (`#/$defs/a~1b/0`), and writing the
instance and keyword locations of every error.

**Done instead:** `src/pointer.rs` (about 100 lines): escape, parse,
follow (RFC 6901's array-index rule: digits, no leading zero, `-` never
resolves). Locations are built from token stacks during evaluation.

**What would help:** `Value::pointer(&str) -> Value` (serde_json has
`Value::pointer`, with the same RFC rules) and a token escaper. Building
locations stays the application's.

## 7. A `Value` has no identity outside its borrow

**Needed:** the compiler turns each subschema into a node once, keyed by
subschema, and finds `$ref` targets again later.

**Done instead:** every subschema is named by (document, JSON Pointer),
and compiling a node re-walks from the document root by that pointer
(`pointer::follow`). Holding `Value<'r>`s in the compiled schema (for
`const` and `enum`) works because the schema borrows the registry; but two
`Value`s cannot be compared for being *the same node*, and there is no way
back from a `Value` to its position.

**What would help:** an opaque, `Copy` handle: `Value::id() -> NodeId`
(the arena index it already holds) and `Document::value(NodeId) ->
Value`, so applications can key maps by node and store positions without
lifetimes.

## 8. Making a `Value` from Rust data

**Needed:** `propertyNames` validates each member's *key* against a
schema, as a JSON string value. A key is a `&str`; a `Value` exists only
inside a `Document`.

**Done instead:** each key is written with `write_str` and parsed into a
throw-away `Document` (`validate.rs`, `object`). Similarly, the suite
harness copies a sub-value (a test's `"schema"`) into its own document by
`to_json_bytes` and parsing it again, because the registry owns its
documents.

**What would help** (low priority): `Document::from_value(Value)` (a deep
copy, no re-parse), and perhaps a one-string document constructor. A small
owned value type would be a larger API question.

## 9. Object lookup is linear (documented)

`get` scans the members, as USAGE.md says. A validator calls it per
`required` name and per `dependentRequired`/`dependentSchemas` trigger,
so a large object with a long `required` list is O(n x m).

**Done instead:** `validate::Keys` collects the keys into a `HashSet` when
the object has more than 8 members and more than one lookup is due;
`properties` is matched by iterating the instance once against the
schema's own `HashMap`. Equality of large objects sorts one side. `at(i)`
is O(i) too; every walk uses the iterators. Nothing more is needed from
smalti-json here.

## 10. A value's subtree size has no accessor (performance; round 27)

**Needed:** the number of values in an instance's subtree (itself, each
member's name and value, each item, and theirs), in O(1), to decide
whether a child is worth checking by the verdict first before it is
reported (`METRICS.md`, round 27). Such a check pays where the child
holds and costs where it fails: about 1,300 instructions on x86-64 for
a failing one, against about 3,200 for the whole every-error validation
of a small invalid SchemaStore instance. Counted on the tuning set, a
bound of 16 values keeps 96% of the verdict work the checks hold on
valid instances and takes the failing checks on invalid ones from 1.31
to 0.40 a validation. smalti-json has the number: a container's node
keeps the distance to its next sibling in slots (its `data`, which
`Document::next_sibling` reads), and that distance is exactly this
count. `Document::node_count` gives it for a whole document; no
accessor gives it for a value.

**Done instead:** counted with `len`, `value_type` and the iterators,
stopping at 16 values (round 27's forms d and e, on branches, not
merged; master makes no check first). Tested at every child (form d),
the count read the same values again at every level of a small
instance; counted once on the way down (form e, checks off below a
small instance), it still cost the small valid SchemaStore instances 10
to 29% of their every-error validate time on Zen 3 and 10 to 25% on the
Cortex-A53, where a gate read in O(1) (the length, form c) cost them 0
to 3%. Of what form e lost against the verdict first with no gate
(0.98 against 0.81 of master's time on SchemaStore's valid instances
with every error, Zen 3), the count took about a third and the bound
the rest.

**What would help:** a read-only accessor of a value's subtree size in
nodes: the container's skip distance, 1 for any other value, in O(1)
(`Value::subtree_len`, say). It changes neither the reader nor the
arena. An API change, the maintainer's (`PLAN.md`, open question 26).
By round 27's measurements a gate built on it would give a third to
half of the verdict first's gain on valid instances, with the large
invalid instances still slower, so this lead alone does not call for
it. Decided 2026-11-19: no accessor for this lead (`PLAN.md`, open
question 26 and Decisions); the gap stays open until another use needs
it.

## 11. Member iteration and type reads cost a quarter of validation (performance; rounds 19 and 31)

**Needed:** for each member of an object, its key's bytes, to look up
in the schema's name table, and its value's type; for every value the
evaluator meets, its type in a form the evaluator can index with. Both
run for every member and every value of every instance.

**What it costs:** `object_iter` yields `(&str, Value)`, each key a
`&str` sliced from the input or the escape pool (`DocParts::str_at`),
which tests both ends for a character boundary and checks the slice's
bounds; every node read (`DocParts::node`) is bounds-checked against
the arena; and `Value::value_type` is a match over the node's tag (a
jump table, with the raw-number test) that the evaluator matches again
to choose what to run. By round 31's profile (`METRICS.md`; the
counted build, the tuning set) smalti-json's code is 24% of the
validator's verdict time on Zen 3, 23% on the Cortex-A73 and 22% on the
Cortex-A53, and 15 to 17% with every error, level in absolute time
since round 19 while the evaluator's own time fell. Read by instruction
on Zen 3: the key's slice 5.3% of the verdict's samples (4.0 points of
it compares, branches and selects), the node read 5.2% (2.1 its bounds
check), the type match 3.7% (1.5).

**Done instead:** nothing; the validator uses the public iterators and
`value_type` as USAGE.md describes them.

**What would help:** a member iterator that yields each key's bytes
(no character-boundary test: a key's bounds are a whole string's, so
always on one) together with its value's type tag; a type read a
caller can index with (the tag's type field with the raw-number case
folded in); and, in the opt-in build, a node read without its bounds
check, under smalti-json's proof gate. By round 31's estimates the
first two touch 14 to 23% of Zen 3's validate gap (their check
instructions alone, all of their time) and the third 4% more
(`METRICS.md`, round 31, "The leads, ranked"). An API change, the
maintainer's (`PLAN.md`, open question 27).

**Prototyped and measured (round 38; smalti-json's branch `q27-access`,
its round 183; not merged):** `Value::members()`, whose `Member` gives
the key's bytes without the `&str` checks and the value's type from the
tag the iterator read, and `Value::type_index()`, a type read by one
load from a table. The type index, used as a table index for every type
read of the evaluator, cut instructions and made every keyword case 2
to 7% slower on both cores: the first keyword's address then waits on a
chain of loads where the jump on the type was predicted. The member
iterator alone, with the integer test of `type` out of line beside it,
gained 3 to 6% of SchemaStore's verdict time on Zen 3 (under 1% in one
layout) and 1.4 to 3% on the A73, every error level; the member
iterator's own share, read apart from that json-schema-check change, is
1.5 to 3.6% on Zen 3 and under 1% on the A73. A `Member` that reads its
key's node when asked reads it twice for a caller that needs both the
bytes and the `&str` (patterns: +3.9% instructions). The validator still
uses `object_iter` and `value_type` on master.

**Measured again on master (round 44; not merged):** the member
iterator alone, without the integer test (which its master lacks), made
again on master after round 42. SchemaStore's verdict 1.7 to 2.3%
faster on Zen 3 and 1 to 2% on the A73, as on the old master, and every
error 1 to 2.6% slower on Zen 3, where the validator makes each key's
`&str` for its error paths anyway: the screening's step inside its
nulls in both of Zen 3's layouts. On x86-64 the verdict's member pass
holding a `Member` across its calls took a frame 16 bytes larger, so
that the verdict needs 32 KiB more stack at the depth bound, which the
validator's stack rule refuses; on aarch64 the frame did not grow. Used
in the verdict's passes alone, with that pass choosing its loop once an
object (`members()` without `patternProperties`, `object_iter` with
them) so that its frame stays as before, it was judged on the full sets:
the validator's SchemaStore verdict 2 to 3.4% faster on both cores,
every error level or faster, but about a nanosecond more for each small
object, which made the smallest invalid validations 5 to 10% slower,
held-out cases among them. No API is recommended (`PLAN.md`, open
question 27): the gap stays recorded, the prototype on smalti-json's
branch `q27-access`.

**Declined (2026-11-25):** no document-access API is added to smalti-json
(`PLAN.md`, open question 27, answered; Decisions): by the rule written
before timing the member iterator does not clear the noise, the form that
keeps the validator's stack rule loses held-out cases with the change, its
gain of 2 to 3% of SchemaStore's verdict time costs the evaluator a split
pass and a fixed cost on small objects, and an API is kept for good once
smalti-json is published. The API is also the less clean design: a second
iterator beside `object_iter`, a `Member` type that repeats `Value`'s
methods, raw key bytes handed out beside the key, and a `type_index` that
would make the internal numbering of the value types public for good. The
same speed, if it is wanted, belongs inside smalti-json behind its
existing API: a key checked as UTF-8 once at parse time need not be
checked again at each read, which falls under the unchecked node read
(below). The iterator is not measured again on the current master. The
gap stays recorded here, the prototype on smalti-json's branch
`q27-access` (`c4b1fca`). The unchecked node read is not declined with it:
it would be new `unsafe` in smalti-json, a reserved item, proposed with a
measured ceiling and a proof plan under smalti-json's rules before it is
built.

**Sized inside smalti-json (round 48; not built):** on master `1d28e1a`
the type is no longer matched twice: the compiler dispatches once on the
tag's type bits, which `ValueType`'s discriminants equal, so that the
evaluator's match and `value_type`'s are one jump; a `value_type` that
folds the raw number before its match adds 1% of instructions. What is
left are checks that safe code cannot drop: each member key's `&str`
range and boundary tests (36 instructions from the slot index's load to
the key's pointer and length in the verdict's object pass, 17 without
them), and the arena's bounds check at each slot an iterator reads. Unchecked reads inside the
accessors (`get_unchecked` at a slot of a container read in bounds,
`str::get_unchecked` for every string span; `Value`'s own read keeps its
check, since a missing value and an id from another document leave its
index unconstrained) take 4.8% of the validator's SchemaStore verdict time
by the profile's samples and 9.1% of its instructions by a measurement
build's count; timed in a screening of that build (round 48), the
validator's SchemaStore verdict ran 4.4 to 7.1% faster and every error 1.1
to 3.4% on Zen 3, and 8.3 to 9.0% and 3.7 to 6.2% on the Cortex-A73.
Their proof is smalti-json's rung R3, the arena
well formed as a type invariant of `Document` (`PLAN.md`, open question
33).

**Proven in smalti-json and judged here (round 59):** smalti-json's
U3, those reads proven on its branch `r3-wf` (`9b3a977`, its round 199;
the arena read at a container's slot and the string read, each with a
`debug_assert` of its precondition, compiled only in its opt-in build,
on x86-64 and aarch64), changes no public API, dependency or toolchain.
Built into the validator against `c505c1f`, it runs 0.923 of the
verdict's instructions over the tuning set and 0.938 of every error's
(SchemaStore 0.902 and 0.931), and in the judged sessions SchemaStore's
valid verdict at 0.921 to 0.929 of master's own time on Zen 3 and 0.904
to 0.916 on the A73: weighted +69.41, +60.96 and +46.79. One schema
family's invalid instances with every error run 4 to 7% slower on Zen 3
(the validator's reporting object pass, whose registers are assigned
anew as the shorter accessors inline into it), so the merge test does
not take it as it stands (`METRICS.md`, round 59; `PLAN.md`, open
question 37). The accessors' checks are the gap this item ranked; what
removing them gains is now measured, and the lead it leaves is a rework
of that one pass in the validator's own code.

**The rework (round 60):** with the validator's reporting object pass
looking a member up without a call and carrying no member index (branch
`r60-quick-j`), the same move passes the merge test: weighted +75.14,
+63.28 and +52.29, the family that lost level with master on Zen 3,
SchemaStore's valid verdict at 0.912 to 0.933 of master's own time there
and 0.903 to 0.912 on the A73. Both are merged since 2026-12-14:
smalti-json's master has U3 from `17ad21c` on (not its 0.1.0),
in its opt-in build under `--cfg smalti_unchecked`, compiled only for
x86-64 and aarch64 with 64-bit pointers, as its proof assumes, and the
rework landed here beside it (`PLAN.md`, Decisions, 2026-12-14). So in
the counted build this item's third request, a node read without its
bounds check under smalti-json's proof gate, is met; in the default
build the accessors check as before. What it showed about the accessors:
`str_unchecked` selects the address of the text or the pool and loads the
base through it, where the checked read, as compiled here, selects between
two bases already loaded, so that a string's pointer is one load later;
whether selecting the loaded bases there too is faster was not tried, and
is smalti-json's to judge.

## Smaller notes

- **Duplicate keys** (`ParseOptions::reject_duplicate_keys`): exactly
  what a validator needs, on both the one-shot and the reuse path. The
  message ("duplicate object key at byte 8") gives the offset but not the
  key; enough for a file, less handy for one JSON line of many.
- **BOM**: stripped by the tool as USAGE.md advises, in two places
  (registry and CLI).
- **No public missing value**: the pointer code gets one with
  `Value::at(usize::MAX)`. Harmless.
- **`ValueType`'s `Display`** says `boolean`, `number`, ..., JSON Schema's
  own type names except `integer`, which is not a JSON type. Used as is.
- **A tiny document's fixed cost** (measured, `METRICS.md` round 1, Zen
  3, smalti-json's default build): parsing a one-number document with
  `parse_with` (the validator's options: duplicate keys rejected) takes
  about 85 ns, against serde_json's 15 ns for a `Value`; on documents of
  tens to hundreds of bytes the ratio goes either way with the content
  (0.47 to 1.15 on this set's cases), and from about 2 KB smalti-json is
  1.8 to 2.7x faster. A validator fed many small instances (JSON lines,
  API payloads) pays the fixed part per instance; the reuse path
  (`parse_from_with`) may avoid it and is not measured yet. Where the 85
  ns goes is not profiled. On every core (`METRICS.md` round 3) the same
  document takes 86 ns on Zen 3 (both builds), 331 ns (opt-in build) and
  410 ns (default) on the A73, and 804 and 874 ns on the A53, against
  serde_json's 14, 58 and 88 ns: a fixed cost of 6 to 9 times
  serde_json's, larger on the in-order A53.
- **One document parses 1.8x slower on Zen 3's opt-in build** (measured,
  `METRICS.md` round 3, not profiled): `k2f-nodes`'s SchemaStore test
  instance (622 bytes, pretty-printed nested objects, ASCII, no escapes)
  takes 953 ns on smalti-json's opt-in build (with U1 and Z1, no CPU
  flag, as its Zen 3 machine file builds it) against 531 ns on its
  default build (`-C target-cpu=native`), in every one of five runs,
  while on the A73 the opt-in build parses it 14% faster than the
  default build, and other pretty-printed documents of the set parse
  slightly faster on Zen 3's opt-in build. Which of the two differences
  (the reader or the flag) causes it is not measured; it is smalti-json's
  to look at, under its rules.
