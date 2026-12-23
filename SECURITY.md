# Security policy

## Supported versions

Only the latest released version (0.1.0 at present) and the main branch
receive security fixes.

## Reporting a vulnerability

Please report it privately, with GitHub's **Report a vulnerability** button
on the repository's [Security tab](https://github.com/quectosecond/json-schema-check/security),
not in a public issue or pull request.

## What counts

Schemas are trusted, as code is. Instances need not be, within limits you set
([below](#what-validating-can-cost)). Generated code counts as much as the
library. Each of these is in scope:

- **A wrong verdict:** an instance called valid or invalid against what the
  schema's draft says, within the scope the [README](README.md#what-is-supported)
  states, or generated code that answers otherwise than the library.
  Programs rely on these verdicts. An instance with a key written twice has
  no defined verdict; the library's own parse refuses it. Two limits are
  known and need no report, both stated in the README: numbers whose exponent
  reaches 10^36 in size can get a wrong verdict, either way, which a later
  version is to fix; and an instance that takes evaluation deeper than 4,096
  subschemas is refused, by the library at least.
- **A panic** on any instance, or on any schema given to `Schema::compile`,
  `codegen::Generator` or the command. A schema that cannot be used is an
  error, not a panic.
- **A stack overflow** on a thread with the stack
  [`docs/GENERATED-CODE.md`](docs/GENERATED-CODE.md#the-stack-a-thread-needs)
  asks for. With less, a deeply nested instance can overflow the stack of a
  program whose schema refers to itself: that is documented, not a flaw.
- **Time or memory that grows much faster than the instance**, for a schema
  you trust, but for the costs named [below](#what-validating-can-cost).
  Patterns are matched within es-regex's stated bound, without backtracking.
- **Memory unsafety.** json-schema-check, smalti-json's default build and
  es-regex compile no `unsafe` code, and generated code forbids it, so a
  report here would concern Rust's standard library or the compiler, or
  smalti-json's opt-in build, whose `unsafe` rests on its own proof: that
  one belongs to [smalti-json](https://github.com/quectosecond/smalti-json/security).

Out of scope:

- **The time and memory a schema from a stranger takes,** to compile or to
  run.
- **`format`**, which is reported as an annotation and never checked.
- The packages and scripts that only test or measure: `bench/`,
  `codegen-tests/`, `fuzz/`, `proof-trial/`, `tools/`.

## What validating can cost

**A schema somebody else wrote** can take time and memory without a bound in
practice: subschemas that refer to each other twice double the work with each
level. The depth of evaluation is bounded, the amount of it is not. If you
must run such schemas, limit time and memory from outside.

**An instance somebody else wrote** can cost more than its size suggests, by
what the schema asks:

- Where a schema applies itself more than once to the same part of an instance
  (in two members of an `allOf`, in an `if` and its `then`, in alternatives
  with nothing to tell them apart), the work can multiply with each level of
  nesting.
- Where a schema with `uniqueItems` applies itself to the array's items, the
  innermost items are read again at every level of nesting. This one is a
  known weakness, to be fixed in a later version.
- Collecting every error costs more than the verdict. Each error keeps its
  place in the instance, so memory grows with the number of errors times their
  depth: 36 kB of instance have taken 0.9 GB.

So for instances you do not trust, use `is_valid`, or `validate_with` with
`all_errors: false`; or limit their size and nesting before you ask for every
error. `registry::parse_with` takes a limit on nesting
([how](docs/GENERATED-CODE.md#the-stack-a-thread-needs)).

## What to expect

json-schema-check is maintained by one person, on a best-effort basis, with
no promised response time. A fix is released first, then a security advisory
is published, crediting the reporter if they wish.
