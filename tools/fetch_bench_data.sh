#!/usr/bin/env bash
# Fetches the benchmark data (PLAN.md, stage 3) into data/bench/ (never
# committed):
#
#   tools/fetch_bench_data.sh
#
# WHAT IS FETCHED (licences checked 2026-11-04)
#
#   jsonschema's benchmark data (github.com/Stranger6667/jsonschema), at
#     the commit of the tag rust-v0.60.2 (0b657fa991c9333908e8c51e8a582d602aac5391),
#     the release the harness measures, as GitHub's tarball of that
#     commit; crates/benchmark/data/ and LICENSE are kept, in
#     data/bench/jsonschema/. Licence: the repository is MIT ("Copyright
#     (c) 2020-2026 Dmitry Dygalo"). The files the tuning set uses:
#       keywords.json, errors.json   the repository's own (MIT);
#       openapi31.json               the OpenAPI 3.1 schema (2022-10-07)
#                                    of the OpenAPI Initiative's
#                                    OpenAPI-Specification repository,
#                                    Apache-2.0;
#       petstore31.json              "Swagger Petstore - OpenAPI 3.1" of
#                                    swagger-api/swagger-petstore,
#                                    Apache-2.0 (also its info.license).
#     The other files there are not used (bench/README.md says why).
#
#   SchemaStore (github.com/SchemaStore/schemastore) at commit
#     5decc3eb24dc77847a428816a9dcefb44bc9cc73 (master, 2026-11-04), as
#     GitHub's tarball; src/schemas/json/, src/test/, src/negative_test/,
#     LICENSE and NOTICE are kept, in data/bench/schemastore/. Licence:
#     Apache-2.0 (LICENSE; NOTICE: "JSON Schema Store, Copyright
#     2015-Current Mads Kristensen and Contributors"). No file of the pool
#     (bench/sets/) carries terms of its own: each was searched for
#     licence, copyright and SPDX statements, and the only hits are
#     schema properties and test values about licences, not notices.
#
# Each tarball is checked against the sha256 below; a mismatch deletes it
# and stops. GitHub generates tarballs on demand, so if GitHub ever changes
# how it builds them a hash moves: check the new tarball's contents against
# the commit before changing the pin.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ -e /run/.containerenv ]; then
  echo "run this on the host, not in the container." >&2
  exit 1
fi

JS_COMMIT=0b657fa991c9333908e8c51e8a582d602aac5391
JS_SHA256=795798bf990777feb8c51df1445f29b5d5137b157644d021e083918eb246b9a6
SS_COMMIT=5decc3eb24dc77847a428816a9dcefb44bc9cc73
SS_SHA256=2609ead0c45f072df64e4fe6864dc6c74f42e2c67873fc3856ecd03e4f365cf6

fetch() { # url file sha256
  if [ -f "$2" ] && [ "$(sha256sum "$2" | cut -d' ' -f1)" = "$3" ]; then
    echo "have $(basename "$2")" >&2
    return 0
  fi
  echo "fetching $1" >&2
  curl -sSfL --max-time 600 -o "$2" "$1"
  local got
  got=$(sha256sum "$2" | cut -d' ' -f1)
  if [ "$got" != "$3" ]; then
    echo "CHECKSUM MISMATCH for $2: expected $3, got $got" >&2
    rm -f "$2"
    exit 1
  fi
}

mkdir -p data/download
js_tar="data/download/jsonschema-$JS_COMMIT.tar.gz"
ss_tar="data/download/schemastore-$SS_COMMIT.tar.gz"
fetch "https://codeload.github.com/Stranger6667/jsonschema/tar.gz/$JS_COMMIT" "$js_tar" "$JS_SHA256"
fetch "https://codeload.github.com/SchemaStore/schemastore/tar.gz/$SS_COMMIT" "$ss_tar" "$SS_SHA256"

# GitHub's tarballs hold one top directory, <repo>-<commit>/.
rm -rf data/bench/jsonschema data/bench/schemastore
mkdir -p data/bench/jsonschema data/bench/schemastore
tar -xzf "$js_tar" -C data/bench/jsonschema --strip-components=1 \
  "jsonschema-$JS_COMMIT/LICENSE" "jsonschema-$JS_COMMIT/crates/benchmark/data"
tar -xzf "$ss_tar" -C data/bench/schemastore --strip-components=1 \
  "schemastore-$SS_COMMIT/LICENSE" "schemastore-$SS_COMMIT/NOTICE" \
  "schemastore-$SS_COMMIT/src/schemas/json" "schemastore-$SS_COMMIT/src/test" \
  "schemastore-$SS_COMMIT/src/negative_test"
echo "$JS_COMMIT" > data/bench/jsonschema/COMMIT
echo "$SS_COMMIT" > data/bench/schemastore/COMMIT

echo "jsonschema's data in data/bench/jsonschema, SchemaStore in data/bench/schemastore" >&2
