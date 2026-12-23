# Changes

Each version's changes that matter to someone using json-schema-check. The
measurements and decisions behind them are in the project's record
([`docs/README.md`](docs/README.md)).

## 0.1.0 (2026-12-23)

The first public version.

- A validator for JSON Schema drafts 2020-12, 2019-09 and 7, as a library
  and a command, with no `unsafe` code of its own.
- A code generator: a schema known when a program is built, written as a
  Rust module that validates it (`--emit-rust`, `codegen::Generator`).
