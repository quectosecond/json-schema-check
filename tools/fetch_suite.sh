#!/usr/bin/env bash
# Fetches the test oracle, the official JSON-Schema-Test-Suite, into
# data/suite/ (never committed). Without it the tests that need it print a
# note and pass:
#
#   tools/fetch_suite.sh
#
# WHAT IS FETCHED
#
#   JSON-Schema-Test-Suite (github.com/json-schema-org/JSON-Schema-Test-Suite)
#     at commit 245a45abc90190c0bff04d97e6d2b541b4bb9f12 (main, 2026-11-03),
#     as GitHub's tarball of that commit, into data/suite/.
#     Licence: MIT ("Copyright (c) 2012 Julian Berman", LICENSE in the
#     tarball; checked 2026-11-04).
#
# The tarball is checked against the sha256 below; a mismatch deletes it and
# stops. GitHub generates tarballs on demand, so if GitHub ever changes how
# it builds them the suite's hash moves: check the new tarball's contents
# against the commit before changing the pin.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ -e /run/.containerenv ]; then
  echo "run this on the host, not in the container." >&2
  exit 1
fi

SUITE_COMMIT=245a45abc90190c0bff04d97e6d2b541b4bb9f12
SUITE_SHA256=b60bdf58fd414e9b86c8be70b03e3b2d596b8bc3bc822a2083d86041cea4b20e

check() { # file expected-sha256
  local got
  got=$(sha256sum "$1" | cut -d' ' -f1)
  if [ "$got" != "$2" ]; then
    echo "CHECKSUM MISMATCH for $1: expected $2, got $got" >&2
    rm -f "$1"
    exit 1
  fi
}

mkdir -p data/download
tarball="data/download/suite-$SUITE_COMMIT.tar.gz"
if [ -f "$tarball" ] && [ "$(sha256sum "$tarball" | cut -d' ' -f1)" = "$SUITE_SHA256" ]; then
  echo "have the suite tarball" >&2
else
  echo "fetching JSON-Schema-Test-Suite $SUITE_COMMIT" >&2
  curl -sSfL --max-time 300 -o "$tarball" \
    "https://codeload.github.com/json-schema-org/JSON-Schema-Test-Suite/tar.gz/$SUITE_COMMIT"
  check "$tarball" "$SUITE_SHA256"
fi
rm -rf data/suite
mkdir -p data/suite
tar -xzf "$tarball" -C data/suite --strip-components=1
echo "$SUITE_COMMIT" > data/suite/COMMIT

echo "suite in data/suite" >&2
