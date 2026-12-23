# The bundled metaschemas

The metaschemas of JSON Schema's drafts 2020-12, 2019-09 and 7, unchanged,
from [json-schema-spec](https://github.com/json-schema-org/json-schema-spec).
`src/registry.rs` compiles them into the library, so every program that
links json-schema-check carries them.

| folder | commit | what it is |
|---|---|---|
| `draft2020-12/` | `add836e705c9a07434c467b6b90946ba45258a73` | the tag `draft-bhutton-json-schema-01`, the 2022 patch release |
| `draft2019-09/` | `c8eb3d320f60eca7cfb18da25337a426ceb40eaa` | the head of the branch `2019-09` (2024-01-08), with the draft's errata |
| `draft-07/` | `20a3fee852db88519dcb3bb329b7a872ebad8953` | the head of the branch `draft-07` (2024-01-08), with the draft's errata |

`tools/fetch_metaschemas.sh` holds each file's SHA-256 and fetches it from
that commit; `tests/metaschemas.rs` checks the files here against those
sums.

**Licence:** BSD-3-Clause, `LICENSE` in this folder. The three commits
carry no licence file of their own. The repository's `LICENSE`, added later
in 2022, is BSD-3-Clause, "Copyright (c) 2022 JSON Schema Specification
Authors", with the Academic Free License 3.0 for works marked with it; the
metaschemas are not so marked. The copyright line in `LICENSE` here is that
file's, and so are the conditions and the disclaimer, compared word for word
on 2026-12-23.
