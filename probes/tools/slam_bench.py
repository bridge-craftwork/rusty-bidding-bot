#!/usr/bin/env python3
"""The slam-odds benchmark's driver and report (docs/slam-bench/SCORER.md).

    probes/tools/slam_bench.py truth --dir RUN [--rbb target/release/rbb] [--chunk 2000] [--cores 6]
    probes/tools/slam_bench.py report --dir RUN [--cap 10] [--boot 200] [--out RUN/report.md]

`truth` runs `rbb slam-bench truth` as a sequence of cpu-gate jobs of `--chunk` cases each
(about 40 minutes at 6 cores), so other work interleaves; each job resumes where the last
stopped, and a killed job loses only the cases in flight.

`report` reads RUN/scores.jsonl (`rbb slam-bench score`): the weighted mean regret of every
arm on the primary strain, for IMPs not vulnerable, vulnerable and matchpoints, with weights
cell x min(1/P11, cap) (headline) and cell x 1/P11 (unbiased) and bootstrap 95% intervals
(cases resampled); slices by role-count band, fit and strain; calibration of today's P(12)
and P(13) against the truth (Brier, with the truth's own shuffle noise taken out).
"""
import argparse
import json
import os
import random
import subprocess
import sys
from collections import defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
SCORINGS = ["imp_nv", "imp_vul", "mp"]
S_BANDS = ["<=21", "22-24", "25-27", "28-30", "31-33", "34+"]
FITS = ["none", "8", "9", "10+"]


def count_lines(path):
    if not os.path.exists(path):
        return 0
    with open(path) as f:
        return sum(1 for line in f if line.strip())


def truth(a):
    cases = count_lines(os.path.join(a.dir, "cases.jsonl"))
    gate = os.path.join(REPO, "cpu-gate.sh")
    while True:
        done = count_lines(os.path.join(a.dir, "truth.jsonl"))
        if done >= cases:
            print(f"slam_bench truth: all {cases} cases done")
            return
        print(f"slam_bench truth: {done}/{cases} done; next chunk of {a.chunk}", flush=True)
        r = subprocess.run([gate, "-c", str(a.cores), a.rbb, "slam-bench", "truth", "--dir", a.dir,
                            "--n", str(a.n), "--limit", str(a.chunk), "--solver", a.solver])
        if r.returncode != 0:
            sys.exit(f"slam_bench truth: chunk failed ({r.returncode}); rerun to resume")
        if count_lines(os.path.join(a.dir, "truth.jsonl")) == done:
            sys.exit("slam_bench truth: no progress; stopping")


def cell_parts(cell):
    kc = cell % 3
    cell //= 3
    cb = cell % 5
    cell //= 5
    short = cell % 3
    cell //= 3
    fit = cell % 4
    sb = cell // 4
    return sb, fit, short, cb, kc


def wmean(rows, arm, i, weight):
    num = den = 0.0
    for r in rows:
        w = weight(r)
        num += w * r["arms"][arm]["regret"][i]
        den += w
    return num / den if den else float("nan")


def boot(cases_rows, arm, i, weight, reps, seed=1):
    """95% interval of the weighted mean, cases resampled."""
    parts = []
    for rs in cases_rows.values():
        parts.append((sum(weight(r) * r["arms"][arm]["regret"][i] for r in rs),
                      sum(weight(r) for r in rs)))
    rng = random.Random(seed)
    m = len(parts)
    vals = []
    for _ in range(reps):
        num = den = 0.0
        for _ in range(m):
            x, y = parts[rng.randrange(m)]
            num += x
            den += y
        vals.append(num / den if den else 0.0)
    vals.sort()
    return vals[int(0.025 * reps)], vals[int(0.975 * reps) - 1]


def report(a):
    rows = []
    with open(os.path.join(a.dir, "scores.jsonl")) as f:
        for line in f:
            r = json.loads(line)
            if r["primary"]:
                rows.append(r)
    by_case = defaultdict(list)
    for r in rows:
        by_case[r["id"]].append(r)
    arms = sorted(rows[0]["arms"]) if rows else []
    capped = lambda r: 0.5 * r["w_cell"] * min(r["w_sel"], a.cap)  # noqa: E731
    unbiased = lambda r: 0.5 * r["w_cell"] * r["w_sel"]  # noqa: E731
    out = []
    p = out.append
    p(f"# Slam-odds benchmark: {a.dir}\n")
    p(f"{len(by_case)} cases, {len(rows)} primary-strain decisions (two decision makers a case). "
      f"Regret: IMPs a board lost against the menu's best under the truth (MP: fraction of a top "
      f"in sign units). Weights: cell x min(1/P11, {a.cap}) (headline), cell x 1/P11 (unbiased).\n")
    p("| arm | " + " | ".join(f"{s} capped [95%]" for s in SCORINGS) + " | " +
      " | ".join(f"{s} unbiased [95%]" for s in SCORINGS) + " |")
    p("|---" * (1 + 2 * len(SCORINGS)) + "|")
    for arm in arms:
        cells = []
        for wf in (capped, unbiased):
            for i in range(3):
                m = wmean(rows, arm, i, wf)
                lo, hi = boot(by_case, arm, i, wf, a.boot) if a.boot else (float("nan"),) * 2
                cells.append(f"{m:.3f} [{lo:.3f}, {hi:.3f}]")
        p(f"| {arm} | " + " | ".join(cells) + " |")
    # Slices (capped weights, IMPs not vulnerable).
    for name, key, labels in (("role-count band", 0, S_BANDS), ("fit", 1, FITS)):
        p(f"\n## By {name} (capped, imp_nv)\n")
        show = [x for x in arms if x in ("A0.L0", "A0.L2", "A0.L4", "A1.L4", "W", "check_best")]
        p(f"| {name} | cases | " + " | ".join(show) + " |")
        p("|---" * (2 + len(show)) + "|")
        for k, lab in enumerate(labels):
            sub = [r for r in rows if cell_parts(r["cell"])[key] == k]
            if not sub:
                continue
            p(f"| {lab} | {len({r['id'] for r in sub})} | " +
              " | ".join(f"{wmean(sub, x, 0, capped):.3f}" for x in show) + " |")
    # Calibration of today's chances (A0 at each level), Brier with the truth's noise removed.
    p("\n## Calibration of today's P(12), P(13) (primary strain, unweighted)\n")
    p("| level | P(12) Brier | P(13) Brier | mean est P(12) | mean true P(12) | decisions |")
    p("|---|---|---|---|---|---|")
    for lv in ("L0", "L1", "L2", "L3", "L4"):
        b12 = b13 = e12 = t12 = 0.0
        k = 0
        for r in rows:
            info = r["arms"].get(f"A0.{lv}", {}).get("info")
            if not info:
                continue
            n = r["n"]
            t = r["truth"]
            b12 += (info["p12"] - t["p12"]) ** 2 - t["p12"] * (1 - t["p12"]) / n
            b13 += (info["p13"] - t["p13"]) ** 2 - t["p13"] * (1 - t["p13"]) / n
            e12 += info["p12"]
            t12 += t["p12"]
            k += 1
        if k:
            p(f"| {lv} | {b12 / k:.4f} | {b13 / k:.4f} | {e12 / k:.3f} | {t12 / k:.3f} | {k} |")
    # Sensitivity (`score --sensitivity`): Shapley values of the clues, and function moves.
    sens = [r for r in rows if r.get("sensitivity")]
    if sens:
        clues = sens[0]["sensitivity"]["shapley"]["clues"]
        p("\n## Clue value: Shapley drop in regret (primary suit strain, capped weights)\n")
        p("| arm | scoring | " + " | ".join(clues) + " | sum | regret with none | with all |")
        p("|---" * (5 + len(clues)) + "|")
        for arm, ai in (("A0", 0), ("A1", 1)):
            for i, sc in enumerate(SCORINGS):
                num = [0.0] * len(clues)
                e = f = den = 0.0
                for r in sens:
                    w = capped(r)
                    sh = r["sensitivity"]["shapley"]
                    for c in range(len(clues)):
                        num[c] += w * sh[arm][i][c]
                    e += w * sh["empty"][ai][i]
                    f += w * sh["full"][ai][i]
                    den += w
                p(f"| {arm} | {sc} | " + " | ".join(f"{x / den:.3f}" for x in num) +
                  f" | {sum(num) / den:.3f} | {e / den:.3f} | {f / den:.3f} |")
        p("\n## Function sensitivity at L4 (today's odds; no truth)\n")
        p("| input moved | decisions | mean dP(12) | mean abs dP(12) | dead (dP12 = 0) | mean dP(13) | mean abs dP(13) |")
        p("|---|---|---|---|---|---|---|")
        moves = defaultdict(list)
        for r in sens:
            fn = r["sensitivity"].get("function")
            if fn:
                for k, v in fn["delta"].items():
                    moves[k].append(v)
        for k in sorted(moves):
            v = moves[k]
            n = len(v)
            p(f"| {k} | {n} | {sum(x[0] for x in v) / n:+.4f} | {sum(abs(x[0]) for x in v) / n:.4f} | "
              f"{sum(1 for x in v if abs(x[0]) < 1e-12) / n:.0%} | {sum(x[1] for x in v) / n:+.4f} | "
              f"{sum(abs(x[1]) for x in v) / n:.4f} |")
    text = "\n".join(out) + "\n"
    with open(a.out or os.path.join(a.dir, "report.md"), "w") as f:
        f.write(text)
    print(text)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    t = sub.add_parser("truth")
    t.add_argument("--dir", required=True)
    t.add_argument("--rbb", default=os.path.join(REPO, "target", "release", "rbb"))
    t.add_argument("--chunk", type=int, default=2000)
    t.add_argument("--cores", type=int, default=6)
    t.add_argument("--n", type=int, default=100)
    t.add_argument("--solver", default="unrecorded",
                   help="the DD solver's revision, recorded on every truth line")
    r = sub.add_parser("report")
    r.add_argument("--dir", required=True)
    r.add_argument("--cap", type=float, default=10.0)
    r.add_argument("--boot", type=int, default=200)
    r.add_argument("--out")
    a = ap.parse_args()
    {"truth": truth, "report": report}[a.cmd](a)


if __name__ == "__main__":
    main()
