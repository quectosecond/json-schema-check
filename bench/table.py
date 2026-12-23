"""Reads timed sessions (bench/run.sh) and prints the tables, the cells and the A/A noise.

Run in the container, never on the host, with -I:

    python3 -I bench/table.py table <session-dir>            # the comparison tables
    python3 -I bench/table.py cells <session-dir> [js|jsfast] # one line per cell: cell r
    python3 -I bench/table.py aa <session-dir>                # A/A: jscb-b against jscb-a
    python3 -I bench/table.py score <before-cells> <after-cells> <aa-cells>

Pooling is smalti-json's: a row's time is the median, over a session's runs,
of each run's median (ns per instance set, or per compile).

A cell (AGENTS.md, "How a change is judged") is one case x one scored phase
(validate, total) x one mode (verdict, errors), on one machine; its ratio r
is json-schema-check's time over jsonschema's (below 1: faster). The score
of a change is the sum over cells of log(r) before minus log(r) after; a
cell whose ratio moved by less than its A/A spread counts as zero; a cell
more than 5% worse beyond its spread breaks the floor. Parse and compile
are reported beside the cells, unscored; the held-out set is reported on
its own and not scored.
"""

import math
import os
import re
import sys
from collections import defaultdict

ROW = re.compile(r"^row (\S+) (\S+) (\S+) (\S+) (\S+) inst=(\d+) bytes=(\d+) .*?med=([0-9.]+) .*?dist=(\S+)")
FILE = re.compile(r"^(jsc|js|jsfast)\.(\S+)\.(\d+)\.txt$")


def median(xs):
    s = sorted(xs)
    return s[len(s) // 2] if len(s) % 2 else (s[len(s) // 2 - 1] + s[len(s) // 2]) / 2


def load(session):
    """{(set, case, phase, mode, side, binary): [per-run medians]}, sizes, skips."""
    rows = defaultdict(list)
    sizes = {}
    skips = {}
    runs = set()
    for fn in sorted(os.listdir(session)):
        m = FILE.match(fn)
        if not m:
            continue
        side, binary, run = m.group(1), m.group(2), int(m.group(3))
        runs.add(run)
        with open(os.path.join(session, fn)) as f:
            for line in f:
                r = ROW.match(line)
                if r:
                    st, case, phase, mode, s = r.group(1, 2, 3, 4, 5)
                    rows[(st, case, phase, mode, s, binary)].append(float(r.group(8)))
                    sizes[(st, case)] = (int(r.group(6)), int(r.group(7)))
                elif line.startswith("skip "):
                    p = line.split(" ", 3)
                    skips[(p[1], p[2], side)] = p[3].strip()
    return rows, sizes, skips, sorted(runs)


def pooled(rows):
    return {k: median(v) for k, v in rows.items()}


SCORED = [("validate", "verdict"), ("validate", "errors"), ("total", "verdict"), ("total", "errors")]


def cells(p, yard, binary="jscb-a"):
    """{(set, case, phase, mode): r} for the yardstick side `yard`."""
    out = {}
    for (st, case, phase, mode, side, b), t in p.items():
        if side != "jsc" or b != binary or (phase, mode) not in SCORED:
            continue
        y = p.get((st, case, phase, mode, yard, binary))
        if y:
            out[(st, case, phase, mode)] = t / y
    return out


def geo(xs):
    xs = list(xs)
    return math.exp(sum(math.log(x) for x in xs) / len(xs)) if xs else float("nan")


def fmt_ns(ns):
    if ns >= 1e6:
        return "%.2f ms" % (ns / 1e6)
    if ns >= 1e3:
        return "%.2f us" % (ns / 1e3)
    return "%.0f ns" % ns


def group(case):
    return case.split("/")[0]


def cmd_table(session):
    rows, sizes, skips, runs = load(session)
    p = pooled(rows)
    print("session %s: %d runs (%s); time per instance set (compile: per schema), median of the runs' medians\n"
          % (session, len(runs), " ".join(map(str, runs))))
    for yard in ("js", "jsfast"):
        c = cells(p, yard)
        for st in ("tuning", "heldout"):
            cs = {k: v for k, v in c.items() if k[0] == st}
            if not cs:
                continue
            print("## %s set, against %s (%s)\n" % (st, yard, "jsonschema defaults" if yard == "js" else "jsonschema fastest"))
            print("| cases | cells | phase | mode | geometric mean r | cells r<1 | min r | max r | sum log r |")
            print("|---|---:|---|---|---:|---:|---:|---:|---:|")
            for g in sorted({group(k[1]) for k in cs}) + ["all"]:
                for phase, mode in SCORED:
                    v = [r for k, r in cs.items() if k[2] == phase and k[3] == mode and (g == "all" or group(k[1]) == g)]
                    if not v:
                        continue
                    print("| %s | %d | %s | %s | %.2f | %d | %.2f | %.2f | %+.2f |" % (
                        g, len(v), phase, mode, geo(v), sum(1 for r in v if r < 1), min(v), max(v),
                        sum(math.log(r) for r in v)))
            allv = list(cs.values())
            print("\n%s set against %s: %d cells, geometric mean r %.2f, sum of log r %+.2f (the score's distance to parity)\n"
                  % (st, yard, len(allv), geo(allv), sum(math.log(r) for r in allv)))
    # Unscored phases.
    print("## parse and compile (unscored): geometric mean of json-schema-check's time over jsonschema's\n")
    print("| set | cases | parse r (js) | compile r (js) | compile r (jsfast) |")
    print("|---|---|---:|---:|---:|")
    for st in ("tuning", "heldout"):
        for g in sorted({group(k[1]) for k in p if k[0] == st}) + ["all"]:
            def ratio(phase, yard):
                v = []
                for (s2, case, ph, mode, side, b), t in p.items():
                    if s2 == st and ph == phase and side == "jsc" and b == "jscb-a" and (g == "all" or group(case) == g):
                        y = p.get((s2, case, ph, mode, yard, b))
                        if y:
                            v.append(t / y)
                return geo(v), len(v)
            pr, n = ratio("parse", "js")
            if not n:
                continue
            print("| %s | %s (%d) | %.2f | %.2f | %.2f |" % (st, g, n, pr, ratio("compile", "js")[0], ratio("compile", "jsfast")[0]))
    # Per-case detail.
    print("\n## every case (validate and total in ns per instance set; r against js / jsfast)\n")
    print("| set | case | inst | bytes | phase | mode | jsc | js | jsfast | r js | r jsfast |")
    print("|---|---|---:|---:|---|---|---:|---:|---:|---:|---:|")
    keys = sorted({(k[0], k[1]) for k in p}, key=lambda k: (k[0] != "tuning", k[1]))
    for st, case in keys:
        n, b = sizes[(st, case)]
        for phase, mode in [("compile", "-"), ("parse", "-")] + SCORED:
            t = p.get((st, case, phase, mode, "jsc", "jscb-a"))
            j = p.get((st, case, phase, mode, "js", "jscb-a"))
            f = p.get((st, case, phase, mode, "jsfast", "jscb-a"))
            if t is None:
                continue
            print("| %s | %s | %d | %d | %s | %s | %s | %s | %s | %s | %s |" % (
                st, case, n, b, phase, mode, fmt_ns(t), fmt_ns(j) if j else "--", fmt_ns(f) if f else "--",
                "%.2f" % (t / j) if j else "--", "%.2f" % (t / f) if f else "--"))
    if skips:
        print("\nnot timed:")
        for (st, case, side), why in sorted(skips.items()):
            print("  %s %s %s: %s" % (st, case, side, why))


def cmd_cells(session, yard):
    rows, _, _, _ = load(session)
    for k, r in sorted(cells(pooled(rows), yard).items()):
        print("%s %.5f" % ("/".join(k), r))


def cmd_aa(session):
    """A/A: jscb-b against jscb-a, the same bytes; per row and per cell's ratio."""
    rows, _, _, runs = load(session)
    p = pooled(rows)
    print("A/A session %s: %d runs; jscb-b (a byte-identical copy) against jscb-a\n" % (session, len(runs)))
    by = defaultdict(list)
    for (st, case, phase, mode, side, b), t in p.items():
        if b != "jscb-a":
            continue
        u = p.get((st, case, phase, mode, side, "jscb-b"))
        if u:
            by[(side, phase, mode, st)].append(100 * (u / t - 1))
    print("| side | phase | mode | set | rows | median abs | p90 abs | max abs |")
    print("|---|---|---|---|---:|---:|---:|---:|")
    for k in sorted(by):
        v = sorted(abs(x) for x in by[k])
        print("| %s | %s | %s | %s | %d | %.2f%% | %.2f%% | %.2f%% |" % (k + (len(v), median(v), v[int(0.9 * (len(v) - 1))], v[-1])))
    ca = cells(p, "js", "jscb-a")
    cb = cells(p, "js", "jscb-b")
    spread = {k: 100 * (cb[k] / ca[k] - 1) for k in ca if k in cb}
    for st in ("tuning", "heldout"):
        v = sorted(abs(x) for k, x in spread.items() if k[0] == st)
        if v:
            print("\ncells' ratio r (jsc/js), %s set: %d cells, |change| median %.2f%%, p90 %.2f%%, max %.2f%%; within 1%%: %d, within 2%%: %d, within 3%%: %d"
                  % (st, len(v), median(v), v[int(0.9 * (len(v) - 1))], v[-1],
                     sum(1 for x in v if x <= 1), sum(1 for x in v if x <= 2), sum(1 for x in v if x <= 3)))
    worst = sorted(spread.items(), key=lambda kv: -abs(kv[1]))[:12]
    print("\nlargest A/A changes of a cell's ratio:")
    for k, x in worst:
        print("  %-60s %+.2f%%" % ("/".join(k), x))
    out = os.path.join(session, "aa-cells.txt")
    with open(out, "w") as f:
        for k, x in sorted(spread.items()):
            f.write("%s %.3f\n" % ("/".join(k), abs(x)))
    print("\nper-cell A/A spread (%%, absolute) written to %s" % out)


def read_cells(path):
    out = {}
    with open(path) as f:
        for line in f:
            if line.strip() and not line.startswith("#"):
                k, v = line.split()
                out[k] = float(v)
    return out


def cmd_score(before, after, aa):
    b, a, n = read_cells(before), read_cells(after), read_cells(aa)
    score, quiet, floor = 0.0, [], []
    for k in sorted(b):
        if k not in a:
            print("missing after: %s" % k)
            continue
        change = 100 * (a[k] / b[k] - 1)  # + is slower
        noise = n.get(k, 1.0)
        if abs(change) <= noise:
            quiet.append(k)
            continue
        d = math.log(b[k]) - math.log(a[k])
        score += d
        print("%-60s %+6.1f%%  r %.3f -> %.3f  score %+.4f" % (k, -change, b[k], a[k], d))
        if change > 5 + noise:
            floor.append(k)
    print("within noise (zero): %d cells" % len(quiet))
    print("SCORE %+.4f (%s)" % (score, "keep" if score > 0 else "reject"))
    if floor:
        print("FLOOR BROKEN (needs the maintainer): " + " ".join(floor))


def main():
    a = sys.argv[1:]
    if a and a[0] == "table" and len(a) == 2:
        cmd_table(a[1])
    elif a and a[0] == "cells" and len(a) in (2, 3):
        cmd_cells(a[1], a[2] if len(a) == 3 else "js")
    elif a and a[0] == "aa" and len(a) == 2:
        cmd_aa(a[1])
    elif a and a[0] == "score" and len(a) == 4:
        cmd_score(a[1], a[2], a[3])
    else:
        print(__doc__.split("\n\n")[1], file=sys.stderr)
        sys.exit(2)


main()
