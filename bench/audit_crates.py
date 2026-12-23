"""What each crate in the harness's tree does at build time, and its `unsafe`.

Run in the container, never on the host, with -I, after cargo has unpacked
the crates (any `cargo build` or `cargo tree` in bench/):

    python3 -I bench/audit_crates.py <unpacked-registry-dir> <name-version>...

For each crate it prints one Markdown row:
  - build script: the `build` key of its Cargo.toml, or a build.rs at its
    root unless `build = false`;
  - proc-macro: `proc-macro = true` in [lib];
  - links: the `links` key, which declares a native library;
  - unsafe: the number of lines with the word `unsafe` in the .rs files
    the library compiles from (src/ and the build script; tests, benches
    and examples are not counted), and whether the crate root forbids or
    denies `unsafe_code`.
It reads files only; nothing in the crates is run. The rows go into
bench/README.md, read beside each build script's source.
"""

import os
import re
import sys
import tomllib

root = sys.argv[1]
names = sys.argv[2:]

print("| crate | version | build script | proc-macro | links | `unsafe` lines | lint |")
print("|---|---|---|---|---|---|---|")
for nv in names:
    d = os.path.join(root, nv)
    with open(os.path.join(d, "Cargo.toml"), "rb") as f:
        m = tomllib.load(f)
    pkg = m.get("package", {})
    lib = m.get("lib", {})
    build = pkg.get("build")
    if build is None:
        build = "build.rs" if os.path.exists(os.path.join(d, "build.rs")) else "--"
    elif build is False:
        build = "--"
    pm = "yes" if lib.get("proc-macro") or lib.get("proc_macro") else "--"
    links = pkg.get("links", "--")
    count = 0
    files = []
    srcdirs = [os.path.join(d, "src")]
    if build not in ("--",):
        b = os.path.join(d, build)
        if os.path.isdir(b):
            srcdirs.append(b)
        elif os.path.exists(b):
            files.append(b)
    for sd in srcdirs:
        for dp, _, fs in os.walk(sd):
            for fn in fs:
                if fn.endswith(".rs"):
                    files.append(os.path.join(dp, fn))
    for fp in files:
        with open(fp, encoding="utf-8", errors="replace") as f:
            for line in f:
                s = line.strip()
                if s.startswith("//"):
                    continue
                if re.search(r"\bunsafe\b", s):
                    count += 1
    lint = "--"
    level = m.get("lints", {}).get("rust", {}).get("unsafe_code")
    if isinstance(level, dict):
        level = level.get("level")
    if level:
        lint = level + " (Cargo.toml)"
    lib_path = lib.get("path", "src/lib.rs")
    rootfile = os.path.join(d, lib_path)
    if os.path.exists(rootfile):
        with open(rootfile, encoding="utf-8", errors="replace") as f:
            text = f.read()
        if re.search(r"#!\[forbid\([^)]*unsafe_code", text):
            lint = "forbid"
        elif re.search(r"#!\[deny\([^)]*unsafe_code", text):
            lint = "deny"
        elif re.search(r"#!\[cfg_attr\([^]]*forbid\([^)]*unsafe_code", text):
            lint = "forbid (cfg)"
        elif re.search(r"#!\[cfg_attr\([^]]*deny\([^)]*unsafe_code", text):
            lint = "deny (cfg)"
    name, ver = pkg.get("name"), pkg.get("version")
    print("| %s | %s | %s | %s | %s | %d | %s |" % (name, ver, build, pm, links, count, lint))
