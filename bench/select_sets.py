"""Writes the benchmark's set lists: bench/sets/{tuning,heldout,pool}.txt.

Run in the container, never on the host, with -I, after
tools/fetch_bench_data.sh:

    python3 -I bench/select_sets.py data/bench

It reads only the fetched data (no network, nothing executed) and is
deterministic: the same data and seed write the same files, which are
committed. The rules (bench/README.md, "The sets"):

jsonschema's own benchmark cases (all in the tuning set):
  - keywords.json: every keyword schema but those with `format` (they
    measure format assertion, which neither side does here); its valid and
    its invalid instances are two cases. They have no `$schema`; those
    whose keywords mean the same in draft 2020-12 as in draft 7 (the draft
    jsonschema's own keyword benches run them under) run as 2020-12, those
    with `items` as an array or `additionalItems` (2020-12 replaced them)
    as draft 7 (a `draft 7` line; since 2026-11-06).
  - errors.json: every case (no `$schema`; jsonschema's error benches run
    them as its default draft, 2020-12).
  - openapi31.json with petstore31.json, the one whole-schema case written
    for 2020-12, and since 2026-11-06 the four written for draft 7
    (geojson.json with canada.json, citm_catalog_schema.json with
    citm_catalog.json, fast_schema.json with fast_valid.json and
    fast_invalid.json, recursive_schema.json with recursive_instance.json).
    The others declare drafts 4 and 6.
  - the two 2020-12 cases of benches/unevaluated_{properties,items}.rs,
    which build their schema and instance in code; the harness builds the
    same ones (bench/src/cases.rs).

SchemaStore: the pool is every schema in src/schemas/json/ that
  1. declares a draft both sides read: 2020-12
     (`https://json-schema.org/draft/2020-12/schema`), and since 2026-11-06
     2019-09 (`https://json-schema.org/draft/2019-09/schema`) and 7
     (`http://json-schema.org/draft-07/schema#`, either scheme), the
     empty fragment optional,
  2. has at least one .json instance in src/test/<name>/ (valid) or
     src/negative_test/<name>/ (invalid); YAML and TOML instances are not
     used,
  3. uses no `pattern` or `patternProperties` feature this validator
     refuses by its scope (lookaround, backreferences, `\\p{...}`), and
  4. refers (`$ref`, `$dynamicRef`, `$recursiveRef`) to no document outside
     the fetched tree: a reference to another SchemaStore schema is loaded
     from src/schemas/json/ on both sides, under the URI the reference
     names (`<name>` naming `<name>.json`, as SchemaStore serves it), and
     one to a draft's metaschema stays inside (2020-12's only, for the pool
     of 2026-11-04).
  The pool was split once on 2026-11-04, when it held 2020-12 schemas
  alone: each schema's key is sha256("<SEED>\\n<name>"); the schemas
  sorted by key alternate tuning, held-out, tuning, ... That split is kept.
  The schemas that joined on 2026-11-06 (drafts 2019-09 and 7, and any
  2020-12 schema that qualifies only by referring to their metaschemas)
  are split among themselves by the same rule and seed, the first to
  tuning, and added to the two sets.
  Every schema of the pool is listed in pool.txt with its set, and every
  other schema of those drafts with the rule that left it out.
"""

import hashlib
import json
import os
import re
import sys
from urllib.parse import urljoin, urldefrag

SEED = "json-schema-check benchmark sets, 2026-11-04"
# The drafts both sides read, by `$schema` without its empty fragment
# (draft 7 under either scheme, as both read it).
DIALECTS = {"https://json-schema.org/draft/2020-12/schema": "2020-12",
            "https://json-schema.org/draft/2019-09/schema": "2019-09",
            "http://json-schema.org/draft-07/schema": "7",
            "https://json-schema.org/draft-07/schema": "7"}
# The metaschemas both sides hold, so that a reference to one stays inside
# the tree: 2020-12's alone for the pool of 2026-11-04, every draft's since.
META_2020 = ("https://json-schema.org/draft/2020-12/schema",)
META = META_2020 + ("https://json-schema.org/draft/2019-09/schema",
                    "http://json-schema.org/draft-07/schema")
SCHEMASTORE_HOSTS = ("https://json.schemastore.org/", "https://www.schemastore.org/",
                     "http://json.schemastore.org/", "http://www.schemastore.org/")
REFUSED = re.compile(r"\(\?<?[=!]|\\[1-9]|\\k<|\\[pP]\{")

root = sys.argv[1]
here = os.path.dirname(os.path.abspath(__file__))
js_data = os.path.join(root, "jsonschema/crates/benchmark/data")
ss = os.path.join(root, "schemastore")
ss_rel = "schemastore"


def keywords_of(s, out):
    """Keyword names used anywhere in schema `s` (subschemas included)."""
    if isinstance(s, dict):
        for k, v in s.items():
            out.add(k)
            if k in ("properties", "patternProperties", "$defs", "definitions",
                     "dependentSchemas"):
                if isinstance(v, dict):
                    for sub in v.values():
                        keywords_of(sub, out)
            elif k in ("enum", "const", "required", "dependentRequired", "examples",
                       "default", "type"):
                pass
            elif isinstance(v, (dict, list)):
                keywords_of(v, out)
    elif isinstance(s, list):
        for x in s:
            keywords_of(x, out)


def items_is_array(s):
    if isinstance(s, dict):
        if isinstance(s.get("items"), list):
            return True
        return any(items_is_array(v) for v in s.values())
    if isinstance(s, list):
        return any(items_is_array(x) for x in s)
    return False


def walk(s, fn):
    if isinstance(s, dict):
        fn(s)
        for v in s.values():
            walk(v, fn)
    elif isinstance(s, list):
        for x in s:
            walk(x, fn)


def patterns(s):
    out = []

    def f(d):
        p = d.get("pattern")
        if isinstance(p, str):
            out.append(p)
        pp = d.get("patternProperties")
        if isinstance(pp, dict):
            out.extend(pp.keys())
    walk(s, f)
    return out


def refs(s):
    out = []

    def f(d):
        for k in ("$ref", "$dynamicRef", "$recursiveRef"):
            v = d.get(k)
            if isinstance(v, str):
                out.append(v)
    walk(s, f)
    return out


def load(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def dialect(d):
    """The draft a `$schema` value names, or None."""
    if not isinstance(d, str):
        return None
    return DIALECTS.get(d[:-1] if d.endswith("#") else d)


def json_files(d):
    if not os.path.isdir(d):
        return []
    return sorted(f for f in os.listdir(d) if f.endswith(".json"))


# ---------------------------------------------------------------- jsonschema
js_cases = []
js_left_out = []
for kb in load(os.path.join(js_data, "keywords.json")):
    kws = set()
    keywords_of(kb["schema"], kws)
    if "format" in kws:
        reason = "`format`: measures format assertion, which neither side does here"
        js_left_out.append(("keyword " + kb["name"], reason))
        continue
    # `items` as an array and `additionalItems` have their draft 7 meaning,
    # changed in 2020-12: such a case runs as draft 7 (2026-11-06).
    draft7 = items_is_array(kb["schema"]) or "additionalItems" in kws
    for label in ("valid", "invalid"):
        if kb.get(label):
            js_cases.append("case kw/%s/%s keyword %s %s%s" % (
                kb["name"], label, kb["name"], label, "\ndraft 7" if draft7 else ""))
for eb in load(os.path.join(js_data, "errors.json")):
    js_cases.append("case err/%s error %s" % (eb["name"], eb["name"]))
oas = load(os.path.join(js_data, "openapi31.json"))
js_cases.append("case oas31/petstore file\n"
                "schema %s jsonschema/crates/benchmark/data/openapi31.json\n"
                "instance valid jsonschema/crates/benchmark/data/petstore31.json" % oas["$id"])
js_cases.append("case gen/unevaluated_properties generated unevaluated_properties")
js_cases.append("case gen/unevaluated_items generated unevaluated_items")
# The whole-schema cases that declare draft 7 (2026-11-06), each schema
# under its `$id` resolved against a URI of its own.
JS_REL = "jsonschema/crates/benchmark/data/"
for cid, schema, label, instance in (
        ("whole/geojson", "geojson.json", "valid", "canada.json"),
        ("whole/citm", "citm_catalog_schema.json", "valid", "citm_catalog.json"),
        ("whole/fast/valid", "fast_schema.json", "valid", "fast_valid.json"),
        ("whole/fast/invalid", "fast_schema.json", "invalid", "fast_invalid.json"),
        ("whole/recursive", "recursive_schema.json", "valid", "recursive_instance.json")):
    s = load(os.path.join(js_data, schema))
    uri = urljoin("https://json-schema-check.invalid/bench/" + schema, s.get("$id") or "")
    js_cases.append("case %s file\nschema %s %s%s\ninstance %s %s%s"
                    % (cid, uri, JS_REL, schema, label, JS_REL, instance))
whole = [("openapi.json + zuora.json", "draft 4"), ("swagger.json + kubernetes.json", "draft 4"),
         ("fhir.schema.json + patient-example-d.json", "draft 6")]
for w, d in whole:
    js_left_out.append(("whole " + w, "declares " + d))
js_left_out.append(("small_schemas.json", "schemas only, no instances"))
js_left_out.append(("subresources/", "metaschema fragments for reference-resolution benches"))

# ---------------------------------------------------------------- SchemaStore
schemas_dir = os.path.join(ss, "src/schemas/json")


def qualify(s, base, inside):
    """Rules 3 and 4 over schema `s` and every SchemaStore document it
    reaches, references to the metaschemas `inside` counting as inside the
    tree: the reason it is left out (None if it qualifies) and the
    documents it reaches."""
    resources = {}
    todo = [(base, s)]
    seen = {urldefrag(base)[0]}
    while todo:
        b, doc = todo.pop()
        bad = [p for p in patterns(doc) if REFUSED.search(p)]
        if bad:
            return "rule 3: pattern %s" % json.dumps(bad[0][:60]), resources
        own = urldefrag(doc.get("$id") or b)[0] if isinstance(doc, dict) else b
        for r in refs(doc):
            if r.startswith("#"):
                continue
            target = urldefrag(urljoin(own, r))[0]
            if target in seen or target in inside:
                continue
            host = next((h for h in SCHEMASTORE_HOSTS if target.startswith(h)), None)
            name = target[len(host):] if host else ""
            # SchemaStore serves `<name>.json` under `<name>` too.
            if name and not name.endswith(".json") and not os.path.isfile(os.path.join(schemas_dir, name)):
                name += ".json"
            local = os.path.join(schemas_dir, name) if name else None
            if not local or "/" in name or not os.path.isfile(local):
                return "rule 4: $ref to %s" % target, resources
            seen.add(target)
            resources[target] = os.path.join(ss_rel, "src/schemas/json", name)
            todo.append((target, load(local)))
    return None, resources


# pool: the 2020-12 pool of 2026-11-04, by its rules; added: the schemas
# drafts 7 and 2019-09 bring (2026-11-06), and 2020-12 ones that refer to
# their metaschemas.
pool = []
added = []
left_out = []
for fn in sorted(os.listdir(schemas_dir)):
    if not fn.endswith(".json"):
        continue
    name = fn[:-5]
    try:
        s = load(os.path.join(schemas_dir, fn))
    except ValueError:
        continue
    d = dialect(s.get("$schema")) if isinstance(s, dict) else None
    if not d:
        continue
    valid = json_files(os.path.join(ss, "src/test", name))
    invalid = json_files(os.path.join(ss, "src/negative_test", name))
    if not valid and not invalid:
        others = len(os.listdir(os.path.join(ss, "src/test", name))) if os.path.isdir(os.path.join(ss, "src/test", name)) else 0
        others += len(os.listdir(os.path.join(ss, "src/negative_test", name))) if os.path.isdir(os.path.join(ss, "src/negative_test", name)) else 0
        left_out.append((name, d, "rule 2: no .json instance (%d YAML/TOML)" % others if others else "rule 2: no test instance"))
        continue
    base = s.get("$id") or ("https://www.schemastore.org/" + fn)
    if d == "2020-12":
        reason, resources = qualify(s, base, META_2020)
        if not reason:
            pool.append((name, base, fn, valid, invalid, resources, d))
            continue
    reason, resources = qualify(s, base, META)
    if reason:
        left_out.append((name, d, reason))
        continue
    added.append((name, base, fn, valid, invalid, resources, d))


def split(entries):
    """Sorted by sha256("<SEED>\\n<name>"), alternately tuning, held-out."""
    keyed = sorted(entries, key=lambda p: hashlib.sha256((SEED + "\n" + p[0]).encode()).hexdigest())
    return keyed[0::2], keyed[1::2]


tuning, heldout = split(pool)
more_tuning, more_heldout = split(added)
tuning += more_tuning
heldout += more_heldout


def ss_cases(entries):
    out = []
    for name, base, fn, valid, invalid, resources, _ in sorted(entries):
        for label, files, sub in (("valid", valid, "test"), ("invalid", invalid, "negative_test")):
            if not files:
                continue
            lines = ["case ss/%s/%s file" % (name, label),
                     "schema %s %s/src/schemas/json/%s" % (base, ss_rel, fn)]
            for uri in sorted(resources):
                lines.append("resource %s %s" % (uri, resources[uri]))
            for f in files:
                lines.append("instance %s %s/src/%s/%s/%s" % (label, ss_rel, sub, name, f))
            out.append("\n".join(lines))
    return out


commit_js = open(os.path.join(root, "jsonschema/COMMIT")).read().strip()
commit_ss = open(os.path.join(ss, "COMMIT")).read().strip()
head = ("# Written by bench/select_sets.py; do not edit. Paths are relative to data/bench/\n"
        "# (tools/fetch_bench_data.sh): jsonschema at %s,\n# SchemaStore at %s.\n"
        "# Seed: %r.\n" % (commit_js, commit_ss, SEED))
os.makedirs(os.path.join(here, "sets"), exist_ok=True)
with open(os.path.join(here, "sets/tuning.txt"), "w") as f:
    f.write(head)
    f.write("# The tuning set: jsonschema's own cases, then the SchemaStore tuning subset.\n"
            "# Work may aim at it: profile it, tune on it.\n\n")
    f.write("\n\n".join(js_cases + ss_cases(tuning)) + "\n")
with open(os.path.join(here, "sets/heldout.txt"), "w") as f:
    f.write(head)
    f.write("# The held-out set: never tuned on, never profiled for leads, never used to\n"
            "# choose between variants (AGENTS.md, \"How a change is judged\").\n\n")
    f.write("\n\n".join(ss_cases(heldout)) + "\n")
def mark(d):
    return "" if d == "2020-12" else "  [draft %s]" % d


with open(os.path.join(here, "sets/pool.txt"), "w") as f:
    f.write(head)
    f.write("# Every SchemaStore schema that declares draft 2020-12, 2019-09 or 7 (2020-12\n"
            "# unless marked), with its set or the rule that left it out, and jsonschema's\n"
            "# benchmark data left out of the tuning set.\n\n")
    for name, *rest in sorted(tuning):
        f.write("tuning   %s%s\n" % (name, mark(rest[-1])))
    for name, *rest in sorted(heldout):
        f.write("heldout  %s%s\n" % (name, mark(rest[-1])))
    for name, d, why in sorted(left_out):
        f.write("out      %s%s  (%s)\n" % (name, mark(d), why))
    for what, why in js_left_out:
        f.write("js-out   %s  (%s)\n" % (what, why))
print("jsonschema cases: %d (left out: %d)" % (len(js_cases), len(js_left_out)), file=sys.stderr)
for d in ("2020-12", "2019-09", "7"):
    n = [len([e for e in x if e[6] == d]) for x in (pool + added, tuning, heldout)]
    out = len([e for e in left_out if e[1] == d])
    print("SchemaStore draft %s schemas: %d; pool %d: tuning %d, held-out %d"
          % (d, n[0] + out, n[0], n[1], n[2]), file=sys.stderr)
