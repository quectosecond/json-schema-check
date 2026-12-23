#!/usr/bin/env bash
# Checks the bundled metaschemas in metaschemas/ against the sums below, and
# fetches any that is missing or differs. The files are committed, the one
# exception to "downloaded data is never committed": src/registry.rs
# compiles them into the library, so that without them nothing builds.
# Nothing else needs this script; it says where each file comes from.
#
# WHAT IS FETCHED
#
#   From github.com/json-schema-org/json-schema-spec:
#     2020-12   commit add836e705c9a07434c467b6b90946ba45258a73 (the tag
#               draft-bhutton-json-schema-01, the 2022 patch release):
#               schema.json and meta/*.json, into metaschemas/draft2020-12/;
#     2019-09   commit c8eb3d320f60eca7cfb18da25337a426ceb40eaa (the head
#               of the branch that holds the draft's errata, 2024-01-08):
#               schema.json and meta/{core,applicator,validation,meta-data,
#               format,content}.json, into metaschemas/draft2019-09/;
#     draft-07  commit 20a3fee852db88519dcb3bb329b7a872ebad8953 (likewise):
#               schema.json, into metaschemas/draft-07/.
#   For 2019-09 and 7 not the release tags (draft-handrews-json-schema-02
#   and -01), whose files carry errors the branches fixed: 2019-09's `$id`
#   pattern `^[^#]#?$` and `unevaluatedProperties` as an object of
#   subschemas, draft 7's missing `writeOnly`.
#   Licence: metaschemas/README.md and metaschemas/LICENSE (BSD-3-Clause).
#
# Every file is checked against the sha256 below; a download that differs is
# deleted and stops the script. tests/metaschemas.rs reads the same list.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ -e /run/.containerenv ]; then
  echo "run this on the host, not in the container." >&2
  exit 1
fi

C20=add836e705c9a07434c467b6b90946ba45258a73
C19=c8eb3d320f60eca7cfb18da25337a426ceb40eaa
C7=20a3fee852db88519dcb3bb329b7a872ebad8953

FILES=$(cat <<'FILES_EOF'
draft2020-12 C20 schema.json 41da76f5afb7ce062d248f762463a92f7ca47e4e0f905b224ba6afeef91ded0f
draft2020-12 C20 meta/applicator.json c4a6e4147b91fef7fea6dc058cb1bf93402f7414b76578a8b16aaf1dad6aacef
draft2020-12 C20 meta/content.json 08343747764e4a5814262793cf4d652057a7913863c5950d43297e8e1fdac5b6
draft2020-12 C20 meta/core.json c2d12a8e4dd11d336dfc83a3f663aa4c69f0b49b3beb094ffeb25b5316f4803d
draft2020-12 C20 meta/format-annotation.json abc775adfefd89d22358170d9bf93f4ebd2349563bbbedd60f02bef7c812bcc0
draft2020-12 C20 meta/format-assertion.json c52242b9a1bb786b26c3e82c7add428c31f9c96e575dce99e56ea5feaa6da20c
draft2020-12 C20 meta/meta-data.json 8f76d6e14f41b9b92ef933b708cdc5144c8b5268651ad11918485fb1754f1c76
draft2020-12 C20 meta/unevaluated.json 2dbfbcb73994b670b0976492adee1fffb46c21682784d2f5a4ca561f9e2d0cb4
draft2020-12 C20 meta/validation.json 7010a31e541f32d2be721e2de348df75c9b36876a3ed304877fc0abda1d37a58
draft2019-09 C19 schema.json 7b761b3e121f0a0ca1ea2a0b8e2cc856bcf801604b8268d71bacaa202bc0c13b
draft2019-09 C19 meta/core.json a6751523406d9ca767032ae97eb1c00c2de6d3cac9fc7d619babb460131cc1cb
draft2019-09 C19 meta/applicator.json 6b5f4e2fbc326d63cef6f6a3fa53bbfd3da39323116bc2eee866d716afc0e52c
draft2019-09 C19 meta/validation.json c83c5121d0afd313846002429cd16b08ab77be022f423c70f0cfb64adc1069b7
draft2019-09 C19 meta/meta-data.json ebcce1cded976590c75b4e5ee18ac471ffd8d21575a41d3ba05f59946fcbb5ce
draft2019-09 C19 meta/format.json a53cf235aab26c7639e70e94656136b20bcc364379c6a129cc06377982f91e96
draft2019-09 C19 meta/content.json 9054737ada8e2ffbd9c9487ea406a86af8b57dcfd269543f04aba782936e3385
draft-07 C7 schema.json 692e1d165e47afcb5f11b2ce1c639635ffa834035d6ecb6bcf3087481dae8404
FILES_EOF
)

sum() { sha256sum "$1" | cut -d' ' -f1; }

while read -r dir commit path want; do
  [ -n "$dir" ] || continue
  case $commit in C20) commit=$C20 ;; C19) commit=$C19 ;; C7) commit=$C7 ;; esac
  f="metaschemas/$dir/$path"
  mkdir -p "$(dirname "$f")"
  if [ -f "$f" ] && [ "$(sum "$f")" = "$want" ]; then
    echo "have $dir/$path" >&2
    continue
  fi
  echo "fetching $dir/$path" >&2
  curl -sSfL --max-time 60 -o "$f" \
    "https://raw.githubusercontent.com/json-schema-org/json-schema-spec/$commit/$path"
  if [ "$(sum "$f")" != "$want" ]; then
    echo "CHECKSUM MISMATCH for $f: expected $want, got $(sum "$f")" >&2
    rm -f "$f"
    exit 1
  fi
done <<< "$FILES"
echo "the metaschemas in metaschemas/ are the pinned ones" >&2
