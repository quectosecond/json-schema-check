"""Which crates.io index entries cargo's resolver will read for bench/.

Run in the container, never on the host, with -I:

    python3 -I bench/index_closure.py vendor/bench/index

It reads bench/Cargo.toml's [dependencies] (name, version requirement,
default-features, features) and walks the dependency graph through the
index entries already fetched into the local registry: for each crate, the
newest non-yanked release matching every requirement seen, its normal and
build dependencies on every platform (cargo's resolver reads those whatever
the target), and its optional ones only when a feature turns them on. It
prints the names whose entry is missing, one per line, for
`tools/fetch_bench_deps.sh index ...`, and with --all the crates it chose.

This is an over-approximation of cargo's resolver, used only to fetch
index entries in a few rounds rather than one crate at a time; cargo's own
resolution (`cargo generate-lockfile --offline` in bench/) is the one that
counts, and bench/Cargo.lock records it.
"""

import json
import os
import re
import sys
import tomllib


def index_path(root, name):
    n = name.lower()
    if len(n) == 1:
        p = os.path.join("1", n)
    elif len(n) == 2:
        p = os.path.join("2", n)
    elif len(n) == 3:
        p = os.path.join("3", n[0], n)
    else:
        p = os.path.join(n[:2], n[2:4], n)
    return os.path.join(root, p)


def parse_version(v):
    core = v.split("+")[0]
    pre = ""
    if "-" in core:
        core, pre = core.split("-", 1)
    parts = [int(x) for x in core.split(".")]
    while len(parts) < 3:
        parts.append(0)
    return tuple(parts), pre


def matches_one(req, ver):
    req = req.strip()
    m = re.match(r"^(\^|~|=|>=|<=|>|<)?\s*([0-9*xX][0-9A-Za-z.*\-+]*)$", req)
    if not m:
        raise ValueError("unknown requirement " + req)
    op, rv = m.group(1) or "^", m.group(2)
    (v, vpre) = parse_version(ver)
    if rv in ("*", "x", "X"):
        return vpre == ""
    fields = rv.split(".")
    wild = [f in ("*", "x", "X") for f in fields]
    nums = [0 if w else int(f.split("-")[0].split("+")[0]) for f, w in zip(fields, wild)]
    n = len(fields)
    if any(wild):
        n = wild.index(True)
        op = "^" if op == "^" else op
        nums = nums[:n]
        lo = tuple(nums + [0] * (3 - n))
        if n == 0:
            return vpre == ""
        hi = list(nums)
        hi[-1] += 1
        hi = tuple(hi + [0] * (3 - n))
        return lo <= v < hi and vpre == ""
    r, rpre = parse_version(rv)
    if vpre and not (rpre and v == r):
        return False  # pre-releases match only an exact pre-release requirement
    if op == "=":
        return v[: n] == r[: n] and (n < 3 or vpre == rpre)
    if op == ">=":
        return v >= r
    if op == ">":
        return v > r
    if op == "<=":
        return v <= r
    if op == "<":
        return v < r
    if op == "~":
        if n == 1:
            return r[0] == v[0] and v >= r
        return v[:2] == r[:2] and v >= r
    # caret
    if r[0] > 0 or n == 1:
        return v[0] == r[0] and v >= r
    if r[1] > 0 or n == 2:
        return v[0] == 0 and v[1] == r[1] and v >= r
    return v == r


def matches(req, ver):
    return all(matches_one(p, ver) for p in req.split(","))


def main():
    root = sys.argv[1]
    show_all = "--all" in sys.argv
    with open(os.path.join(os.path.dirname(__file__), "Cargo.toml"), "rb") as f:
        manifest = tomllib.load(f)
    reqs = {}  # name -> list of reqs
    feats = {}  # name -> set of features
    want_default = {}
    queue = []

    def add(name, req, default, features):
        reqs.setdefault(name, set()).add(req)
        fs = feats.setdefault(name, set())
        new = set(features) - fs
        fs |= set(features)
        if default and not want_default.get(name):
            want_default[name] = True
            new.add("default")
        queue.append(name)

    for name, spec in manifest.get("dependencies", {}).items():
        if isinstance(spec, str):
            spec = {"version": spec}
        if "path" in spec:
            continue
        add(spec.get("package", name), spec["version"], spec.get("default-features", True), spec.get("features", []))

    missing = set()
    chosen = {}
    seen_state = {}
    while queue:
        name = queue.pop()
        path = index_path(root, name)
        if not os.path.exists(path):
            missing.add(name)
            continue
        with open(path) as f:
            entries = [json.loads(l) for l in f if l.strip()]
        ok = [e for e in entries if not e["yanked"] and all(matches(r, e["vers"]) for r in reqs[name])]
        if not ok:
            ok = [e for e in entries if not e["yanked"] and matches(sorted(reqs[name])[-1], e["vers"])]
        if not ok:
            print("no version of %s matches %s" % (name, sorted(reqs[name])), file=sys.stderr)
            continue
        e = max(ok, key=lambda e: parse_version(e["vers"]))
        chosen[name] = e["vers"]
        fmap = dict(e.get("features", {}))
        fmap.update(e.get("features2") or {})
        active = set()
        stack = list(feats.get(name, set()))
        if want_default.get(name) and "default" in fmap:
            stack.append("default")
        dep_on = set()  # optional deps turned on
        dep_feats = {}  # dep name -> features requested through this crate's features
        while stack:
            ft = stack.pop()
            if ft in active:
                continue
            active.add(ft)
            if ft.startswith("dep:"):
                dep_on.add(ft[4:])
                continue
            if "/" in ft:
                d, df = ft.split("/", 1)
                weak = d.endswith("?")
                d = d.rstrip("?")
                if not weak:
                    dep_on.add(d)
                dep_feats.setdefault(d, set()).add(df)
                continue
            if ft in fmap:
                stack.extend(fmap[ft])
            else:
                dep_on.add(ft)  # an optional dependency's implicit feature
        state = (e["vers"], frozenset(active), frozenset(dep_on))
        if seen_state.get(name) == state:
            continue
        seen_state[name] = state
        for d in e["deps"]:
            if d.get("kind") == "dev":
                continue
            local = d["name"]
            real = d.get("package") or local
            if d["optional"] and local not in dep_on:
                continue
            fs = set(d["features"]) | dep_feats.get(local, set())
            add(real, d["req"], d["default_features"], fs)

    for m in sorted(missing):
        print(m)
    if show_all:
        for n in sorted(chosen):
            print("# %s %s" % (n, chosen[n]), file=sys.stderr)


main()
