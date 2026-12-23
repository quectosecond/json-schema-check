# docs

Start with the [README](../README.md). The files here and at the top of the
repository are of two kinds: documents for people who use the validator, and
the project's working record.

## Using the validator

- [`GENERATED-CODE.md`](GENERATED-CODE.md), for anyone who generates
  validators: how to, which compiler they need, how much stack a thread
  needs (for the library too), debug builds, and the terms of use.
- [`../CHANGELOG.md`](../CHANGELOG.md): what changed between versions.
- [`../SECURITY.md`](../SECURITY.md): what counts as a vulnerability, and
  how to report one.
- [`../THIRD-PARTY-NOTICES.md`](../THIRD-PARTY-NOTICES.md): the notices a
  program built with the validator has to carry.
- [`../CONFORMANCE.md`](../CONFORMANCE.md): the validator compared with the
  Rust crate `jsonschema` on generated schemas and instances: every kind of
  difference, and which side the specification supports.
- [`../fuzz/README.md`](../fuzz/README.md): the fuzz targets, and how to run
  them.
- [`../bench/README.md`](../bench/README.md), for anyone who wants to check
  or repeat the measurements: the benchmark, its data, and how it is run.

## The record

AI agents (Anthropic's Claude) wrote these files for the maintainer while
building the validator, as working notes rather than for outside readers.
They hold the measurements, the decisions and their reasons, with the
negative results and the conclusions later reversed. They are kept because
the statements above rest on them. Entries are dated, and a later one can
supersede an earlier one.

The repository starts from a snapshot of the development history, which is
not published. Commit hashes, branch names and paths under `bench/out/`
that these files cite refer to that history and to the machines the work
was done on; the measurements and decisions behind them are in the entries
that cite them.

- [`../AGENTS.md`](../AGENTS.md): the rules of the work: its goals, its
  scope, what is compared with what, and how a change is judged.
- [`../PLAN.md`](../PLAN.md): the state of the work, its stages, every
  decision in force with its reason, and the open questions.
- [`../METRICS.md`](../METRICS.md): one entry for each measured change, with
  its numbers and its outcome.
- [`../FINDINGS.md`](../FINDINGS.md): what building a validator showed about
  smalti-json, the JSON library under it.
- [`../ARCHITECTURE.md`](../ARCHITECTURE.md): the study behind the
  validator's design, with the prior art and the designs compared.
- [`../CODEGEN.md`](../CODEGEN.md): the code generator's design and plan.
- [`../CODEGEN-RESEARCH.md`](../CODEGEN-RESEARCH.md): the literature behind
  that design, with sources.
- [`../CODEGEN-PROOF.md`](../CODEGEN-PROOF.md): a trial of proving the
  generator correct on a small subset, and what a full proof would need. Its
  sources are in [`../proof-trial/`](../proof-trial/).
- [`../LESSONS.md`](../LESSONS.md) and
  [`../CODEGEN-LESSONS.md`](../CODEGEN-LESSONS.md): what the work taught
  about making this validator fast and about measuring it.
