# Third-party notices

json-schema-check's own code is licensed MIT OR Apache-2.0 (`LICENSE-MIT`,
`LICENSE-APACHE`). Some of what it carries comes from other projects, and
this file holds their notices.

**If you distribute a program built with json-schema-check,** it contains
what sections 1 to 3 name: pass their notices on with it, for example by
including this file and smalti-json's. Section 4 concerns this repository
only, and section 5 lists what its scripts download.

## 1. The JSON Schema metaschemas

- **Licence:** BSD-3-Clause, text below.
- **Copyright:** "Copyright (c) 2022 JSON Schema Specification Authors".
- **Used in:** `metaschemas/`, 17 files, unchanged, compiled into the library
  (`src/registry.rs`), and so into every program that links it.
- **Where the notice comes from:** the files are from three commits of
  [json-schema-spec](https://github.com/json-schema-org/json-schema-spec),
  named in `metaschemas/README.md`. None of the three carries a licence
  file. The notice is that of the `LICENSE` file the repository gained later
  in 2022, compared with the text below, word for word, on 2026-12-23.
- **In generated code:** a module that json-schema-check writes does not
  contain the bundled metaschemas' text. If your own schema refers to one of
  them, though, the module holds code made from it, and if you load a
  metaschema as a document of your own, the module holds its text. Keep this
  notice with such a module.

## 2. Unicode data, through es-regex

- **Licence:** Unicode License v3 (Unicode-3.0), text below and in
  `LICENSE-UNICODE`.
- **Copyright:** "Copyright © 1991-2026 Unicode, Inc."
- **Used in:** [es-regex](https://github.com/quectosecond/es-regex), which
  matches `pattern` and `patternProperties`. Its property and case-folding
  tables are made from the Unicode Character Database 17.0.0. No Unicode data
  is in this repository.

## 3. Code adapted in smalti-json

[smalti-json](https://github.com/quectosecond/smalti-json), which reads and
writes the JSON, contains code adapted from Rust's standard library, yyjson
and zmij, each under the MIT licence. Their notices are in its own
[`THIRD-PARTY-NOTICES.md`](https://github.com/quectosecond/smalti-json/blob/HEAD/THIRD-PARTY-NOTICES.md).

## 4. In this repository, not in the library

- **`jsonschema`** (MIT, "Copyright (c) 2020-2026 Dmitry Dygalo", text
  below). `bench/src/cases.rs` rebuilds the schema and the instance of two of
  its benchmarks, `benches/unevaluated_properties.rs` and
  `benches/unevaluated_items.rs` of version 0.60.2. `CODEGEN-RESEARCH.md` and
  `ARCHITECTURE.md` describe how it works, naming its files and functions.
- **SchemaStore** (Apache-2.0; its NOTICE: "JSON Schema Store, Copyright
  2015-Current Mads Kristensen and Contributors"). The lists in `bench/sets/`
  name its files, and the record (`METRICS.md` above all) quotes short
  pieces of its schemas as examples. No file of it is here.
- **The JSON-Schema-Test-Suite** (MIT, "Copyright (c) 2012 Julian Berman").
  The tests and their skip lists name its files and cases. No file of it is
  here.

## 5. Downloaded, not redistributed

These scripts download into `data/` and `vendor/`, which git ignores. Each
script names its sources and pins every file by SHA-256.

| What | Script | Source and licence |
|---|---|---|
| The JSON-Schema-Test-Suite at `245a45a` | `tools/fetch_suite.sh` | json-schema-org/JSON-Schema-Test-Suite; MIT |
| The benchmark's schemas and instances | `tools/fetch_bench_data.sh` | `jsonschema`'s repository at its tag `rust-v0.60.2`, MIT, with two OpenAPI files under Apache-2.0; SchemaStore at `5decc3e`, Apache-2.0 |
| `jsonschema` 0.60.2 and the crates under it, for `bench/` | `tools/fetch_bench_deps.sh` | crates.io; each crate's licence is in `bench/README.md` |
| `libfuzzer-sys` 0.4.13 and the crates under it, for `fuzz/` | `tools/fetch_fuzz_deps.sh` | crates.io; each crate's licence is in `fuzz/README.md` |
| The metaschemas, to check the copies in `metaschemas/` | `tools/fetch_metaschemas.sh` | json-schema-spec; BSD-3-Clause (section 1) |

## Licence texts

### BSD-3-Clause, for the metaschemas (section 1)

```text
Copyright (c) 2022 JSON Schema Specification Authors

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its contributors may
   be used to endorse or promote products derived from this software without
   specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON
ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### Unicode License v3, for the Unicode data (section 2)

```text
UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 1991-2026 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.
```

### MIT, for `jsonschema` (section 4)

From `LICENSE` in its repository at the tag `rust-v0.60.2`:

```text
MIT License

Copyright (c) 2020-2026 Dmitry Dygalo

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
