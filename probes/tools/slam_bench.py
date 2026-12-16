#!/usr/bin/env python3
"""The slam-odds benchmark's driver and report (docs/slam-bench/SCORER.md).

    probes/tools/slam_bench.py truth --dir RUN [--rbb target/release/rbb] [--chunk 2000] [--cores 6]
    probes/tools/slam_bench.py report --dir RUN [--cap 10] [--boot 200] [--out RUN/report.md]
                                      [--out-json RUN/grey.json]

`truth` runs `rbb slam-bench truth` as a sequence of cpu-gate jobs of `--chunk` cases each
(about 40 minutes at 6 cores), so other work interleaves; each job resumes where the last
stopped, and a killed job loses only the cases in flight.

`report` reads RUN/scores.jsonl (`rbb slam-bench score`): the weighted mean regret of every
arm on the primary strain, for IMPs not vulnerable, vulnerable and matchpoints, with weights
cell x min(1/P11, cap) (headline) and cell x 1/P11 (unbiased) and bootstrap 95% intervals
(cases resampled); slices by role-count band, fit and strain; calibration of today's P(12)
and P(13) against the truth (Brier, with the truth's own shuffle noise taken out).

When the rows carry `grey` (`rbb slam-bench score --grey`), the report adds regret against
measured grey: by grey bin, the ladder, the trigger curve and the rank correlation
(`grey_sections`). The levels L0-L5 stay the clue ladder that generates the views.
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
        a = r["arms"].get(arm)
        if a is None:
            continue
        w = weight(r)
        num += w * a["regret"][i]
        den += w
    return num / den if den else float("nan")


def boot(cases_rows, arm, i, weight, reps, seed=1):
    """95% interval of the weighted mean, cases resampled."""
    parts = []
    for rs in cases_rows.values():
        rs = [r for r in rs if arm in r["arms"]]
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


GREY_LADDER = ["L0", "L1", "L2", "L3", "L4", "L5"]
GREY_KINDS = [("whole", "whole grey"), ("slam", "slam-entry grey"), ("grand", "grand grey")]
GREY_BINS = [(10 * k, 10 * k + 9 if k < 9 else 100) for k in range(10)]
# Arm families on the grey ladder: name -> the arm at level `lv` (today's odds, and the trick
# counter's arms when the rows carry them).
ARM_FAMILIES = {"A0": "A0.{lv}", "A1": "A1.{lv}", "T.dd": "T.{lv}.dd", "T.sd": "T.{lv}.sd"}


def grey_bin(g):
    return min(g // 10, 9)


def grey_points(rows, weight):
    """(case, level, kind, arm family) points: one per (decision, ladder level) with a grey."""
    pts = []
    for r in rows:
        gr = r.get("grey")
        if not gr:
            continue
        for lv in GREY_LADDER:
            gl = gr.get(lv)
            if not gl:
                continue
            for fam, tmpl in ARM_FAMILIES.items():
                arm = r["arms"].get(tmpl.format(lv=lv))
                if not arm:
                    continue
                pts.append({"id": r["id"], "lv": lv, "fam": fam, "w": weight(r),
                            "reg": arm["regret"], "g": gl})
    return pts


def boot_ratio(parts, reps, seed=1):
    """95% interval of sum(num)/sum(den), the cases (keys of parts) resampled."""
    keys = list(parts.values())
    if not keys or not reps:
        return float("nan"), float("nan")
    rng = random.Random(seed)
    m = len(keys)
    vals = []
    for _ in range(reps):
        num = den = 0.0
        for _ in range(m):
            x, y = keys[rng.randrange(m)]
            num += x
            den += y
        vals.append(num / den if den else 0.0)
    vals.sort()
    return vals[int(0.025 * reps)], vals[max(int(0.975 * reps) - 1, 0)]


def wranks(xs, ws):
    """Weighted midranks (ties share the mean rank), as fractions of the total weight."""
    order = sorted(range(len(xs)), key=lambda i: xs[i])
    total = sum(ws)
    out = [0.0] * len(xs)
    acc = 0.0
    i = 0
    while i < len(order):
        j = i
        while j + 1 < len(order) and xs[order[j + 1]] == xs[order[i]]:
            j += 1
        wsum = sum(ws[order[k]] for k in range(i, j + 1))
        mid = (acc + wsum / 2) / total
        for k in range(i, j + 1):
            out[order[k]] = mid
        acc += wsum
        i = j + 1
    return out


def wspearman(xs, ys, ws):
    if len(xs) < 3 or sum(ws) <= 0:
        return float("nan")
    rx, ry = wranks(xs, ws), wranks(ys, ws)
    tw = sum(ws)
    mx = sum(w * x for w, x in zip(ws, rx)) / tw
    my = sum(w * y for w, y in zip(ws, ry)) / tw
    cov = sum(w * (x - mx) * (y - my) for w, x, y in zip(ws, rx, ry))
    vx = sum(w * (x - mx) ** 2 for w, x in zip(ws, rx))
    vy = sum(w * (y - my) ** 2 for w, y in zip(ws, ry))
    return cov / (vx * vy) ** 0.5 if vx > 0 and vy > 0 else float("nan")


def grey_sections(rows, capped, reps, p):
    """Regret against measured grey (docs/slam-bench/SCORER.md, "Grey"). Returns the JSON."""
    pts = grey_points(rows, capped)
    if not pts:
        return None
    result = {"bins": {}, "ladder": {}, "trigger": {}, "spearman": {}}
    p("\n## Regret by grey bin (primary strain, capped weights, ladder L0-L5)\n")
    p("Each point is a decision at one ladder level: that level's arm (A0.Lx / A1.Lx) against "
      "that level's grey. imp_nv here; imp_vul and mp are in the JSON. The interval resamples "
      "cases.\n")
    for kind, label in GREY_KINDS:
        for fam in ARM_FAMILIES:
            sel = [x for x in pts if x["fam"] == fam and x["g"].get(kind) is not None]
            if not sel:
                continue
            total = sum(x["w"] * x["reg"][0] for x in sel)
            p(f"\n**{label}, {fam}**\n")
            p("| grey | decisions | mean regret [95%] | share of regret |")
            p("|---|---|---|---|")
            for b, (lo, hi) in enumerate(GREY_BINS):
                bs = [x for x in sel if grey_bin(x["g"][kind]) == b]
                if not bs:
                    continue
                parts = defaultdict(lambda: [0.0, 0.0])
                for x in bs:
                    parts[x["id"]][0] += x["w"] * x["reg"][0]
                    parts[x["id"]][1] += x["w"]
                num = sum(v[0] for v in parts.values())
                den = sum(v[1] for v in parts.values())
                ci = boot_ratio(parts, reps)
                p(f"| {lo}-{hi} | {len(bs)} | {num / den:.3f} [{ci[0]:.3f}, {ci[1]:.3f}] | "
                  f"{num / total if total else float('nan'):.1%} |")
                result["bins"].setdefault(kind, {}).setdefault(fam, {})[f"{lo}-{hi}"] = {
                    "n": len(bs),
                    "regret": [sum(x["w"] * x["reg"][i] for x in bs) / den for i in range(3)],
                    "imp_nv_ci": ci, "share_imp_nv": num / total if total else None}
    p("\n## The ladder: mean grey and regret per level\n")
    fams = [f for f, t in ARM_FAMILIES.items()
            if any(t.format(lv=lv) in r["arms"] for r in rows[:50] for lv in GREY_LADDER)]
    p("| level | whole | shape | honours | slam | grand | " +
      " | ".join(f"{f} regret" for f in fams) + " |")
    p("|---" * (6 + len(fams)) + "|")
    for lv in GREY_LADDER:
        by = [r for r in rows if r.get("grey") and r["grey"].get(lv)]
        if not by:
            continue
        den = sum(capped(r) for r in by)
        cells = []
        for key in ("whole", "shape", "honours", "slam", "grand"):
            v = [(capped(r), r["grey"][lv][key]) for r in by if r["grey"][lv].get(key) is not None]
            d = sum(w for w, _ in v)
            cells.append(sum(w * g for w, g in v) / d if d else float("nan"))
        regs = []
        for fam in fams:
            arm = ARM_FAMILIES[fam].format(lv=lv)
            hv = [r for r in by if arm in r["arms"]]
            dn = sum(capped(r) for r in hv)
            regs.append(sum(capped(r) * r["arms"][arm]["regret"][0] for r in hv) / dn
                        if dn else float("nan"))
        p(f"| {lv} | " + " | ".join(f"{c:.1f}" for c in cells) + " | " +
          " | ".join(f"{x:.3f}" for x in regs) + " |")
        result["ladder"][lv] = {"grey": cells, "regret_imp_nv": regs}
    p("\n## Trigger curve (decisions with grey above t, and the regret they carry; imp_nv)\n")
    p("Feeds JUDGMENT-TOOLS 2.3 and 8 Q2.\n")
    for kind in ("slam", "grand"):
        for fam in ARM_FAMILIES:
            sel = [x for x in pts if x["fam"] == fam and x["g"].get(kind) is not None]
            if not sel:
                continue
            tw = sum(x["w"] for x in sel)
            tr = sum(x["w"] * x["reg"][0] for x in sel)
            p(f"\n**{kind} grey, {fam}**\n")
            p("| t | share of decisions | share of regret |")
            p("|---|---|---|")
            for t in range(10, 100, 10):
                above = [x for x in sel if x["g"][kind] > t]
                sd = sum(x["w"] for x in above) / tw if tw else float("nan")
                sr = sum(x["w"] * x["reg"][0] for x in above) / tr if tr else float("nan")
                p(f"| {t} | {sd:.1%} | {sr:.1%} |")
                result["trigger"].setdefault(kind, {}).setdefault(fam, {})[t] = [sd, sr]
    p("\n## Rank correlation of grey with regret (weighted Spearman, imp_nv)\n")
    p("| grey | " + " | ".join(ARM_FAMILIES) + " |")
    p("|---" * (1 + len(ARM_FAMILIES)) + "|")
    for kind, label in GREY_KINDS:
        vals = []
        for fam in ARM_FAMILIES:
            sel = [x for x in pts if x["fam"] == fam and x["g"].get(kind) is not None]
            vals.append(wspearman([x["g"][kind] for x in sel], [x["reg"][0] for x in sel],
                                  [x["w"] for x in sel]))
        p(f"| {label} | " + " | ".join(f"{v:+.3f}" for v in vals) + " |")
        result["spearman"][kind] = dict(zip(ARM_FAMILIES, vals))
    return result


def adoption_section(rows, capped, reps, p):
    """Ruling 4 (docs/TRICK-COUNTER.md): the counter's T.L4 against A1.L4, by the L4 grey's
    bins (whole and slam-entry), so "no worse at any grey level" can be read off; with the
    difference's interval (cases resampled)."""
    pairs = [(f"T.L4.{m}", "A1.L4") for m in ("dd", "sd")]
    pairs = [x for x in pairs if any(x[0] in r["arms"] for r in rows[:50])]
    if not pairs or not any(r.get("grey", {}).get("L4") for r in rows[:200]):
        return
    p("\n## Adoption check: the counter at L4 against A1.L4 by L4 grey (capped, imp_nv)\n")
    p("Difference = counter minus A1.L4 (negative: the counter loses less). Ruling 4 asks for "
      "no bin clearly worse.\n")
    for arm, ref in pairs:
        for kind in ("whole", "slam"):
            p(f"\n**{arm} vs {ref}, {kind} grey at L4**\n")
            p("| grey | decisions | counter | A1.L4 | difference [95%] |")
            p("|---|---|---|---|---|")
            for b, (lo, hi) in enumerate(GREY_BINS):
                sel = [r for r in rows if arm in r["arms"] and ref in r["arms"]
                       and r.get("grey", {}).get("L4", {}).get(kind) is not None
                       and grey_bin(r["grey"]["L4"][kind]) == b]
                if not sel:
                    continue
                parts = defaultdict(lambda: [0.0, 0.0])
                for r in sel:
                    w = capped(r)
                    parts[r["id"]][0] += w * (r["arms"][arm]["regret"][0] - r["arms"][ref]["regret"][0])
                    parts[r["id"]][1] += w
                den = sum(v[1] for v in parts.values())
                ma = sum(capped(r) * r["arms"][arm]["regret"][0] for r in sel) / den
                mr = sum(capped(r) * r["arms"][ref]["regret"][0] for r in sel) / den
                ci = boot_ratio(parts, reps)
                p(f"| {lo}-{hi} | {len(sel)} | {ma:.3f} | {mr:.3f} | {ma - mr:+.3f} "
                  f"[{ci[0]:+.3f}, {ci[1]:+.3f}] |")


def report(a):
    rows = []
    allrows = []
    with open(os.path.join(a.dir, "scores.jsonl")) as f:
        for line in f:
            r = json.loads(line)
            allrows.append(r)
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
    # Halves: the cases split by the parity of their deal number (`s1:2175:EW` is odd), for
    # the adoption rule's "halves agree" (docs/TRICK-COUNTER.md, ruling 4).
    def half(r):
        try:
            return int(r["id"].split(":")[1]) % 2
        except (IndexError, ValueError):
            return 0
    p("\n## Halves (capped, imp_nv; cases by the parity of their deal number)\n")
    p("| arm | even | odd |")
    p("|---|---|---|")
    for arm in arms:
        hs = []
        for h in (0, 1):
            sub = [r for r in rows if half(r) == h]
            hb = defaultdict(list)
            for r in sub:
                hb[r["id"]].append(r)
            m = wmean(sub, arm, 0, capped)
            lo, hi = boot(hb, arm, 0, capped, a.boot) if a.boot else (float("nan"),) * 2
            hs.append(f"{m:.3f} [{lo:.3f}, {hi:.3f}]")
        p(f"| {arm} | " + " | ".join(hs) + " |")
    # Slices (capped weights, IMPs not vulnerable).
    for name, key, labels in (("role-count band", 0, S_BANDS), ("fit", 1, FITS)):
        p(f"\n## By {name} (capped, imp_nv)\n")
        show = [x for x in arms if x in ("A0.L0", "A0.L2", "A0.L4", "A1.L4", "W", "check_best")
                or x.startswith("T.") and not x.endswith((".P", ".X")) or x.startswith("BEN.L")]
        p(f"| {name} | cases | " + " | ".join(show) + " |")
        p("|---" * (2 + len(show)) + "|")
        for k, lab in enumerate(labels):
            sub = [r for r in rows if cell_parts(r["cell"])[key] == k]
            if not sub:
                continue
            p(f"| {lab} | {len({r['id'] for r in sub})} | " +
              " | ".join(f"{wmean(sub, x, 0, capped):.3f}" for x in show) + " |")
    # Strain slices: notrump decisions, and every decision (all strains: each suit with an
    # 8-card fit, and notrump), capped weights, imp_nv. The headline is the primary strain.
    show = [x for x in arms if x in ("A0.L4", "A1.L4", "W", "check_best")
            or x.startswith("T.") and not x.endswith((".P", ".X")) or x.startswith("BEN.L")]
    p("\n## By strain decided (capped, imp_nv)\n")
    p("| strains | decisions | " + " | ".join(show) + " |")
    p("|---" * (2 + len(show)) + "|")
    for lab, sub in (("primary strain", rows),
                     ("notrump (all cases)", [r for r in allrows if r["strain"] == "NT"]),
                     ("every decided strain", allrows)):
        if sub:
            p(f"| {lab} | {len(sub)} | " + " | ".join(f"{wmean(sub, x, 0, capped):.3f}" for x in show) + " |")
    # Calibration of the counter's and BEN's chances (arms that carry info.p12).
    ext = [x for x in arms if (x.startswith("T.") or x.startswith("BEN.L")) and not x.endswith((".P", ".X"))]
    if ext:
        p("\n## Calibration of P(12), P(13) of the counter and other entrants (primary strain, unweighted)\n")
        p("| arm | P(12) Brier | P(13) Brier | mean est P(12) | mean true P(12) | decisions |")
        p("|---|---|---|---|---|---|")
        for arm in ext:
            b12 = b13 = e12 = t12 = 0.0
            k = 0
            for r in rows:
                info = (r["arms"].get(arm) or {}).get("info")
                if not info or "p12" not in info:
                    continue
                n = r["n"]
                t = r["truth"]
                b12 += (info["p12"] - t["p12"]) ** 2 - t["p12"] * (1 - t["p12"]) / n
                b13 += (info["p13"] - t["p13"]) ** 2 - t["p13"] * (1 - t["p13"]) / n
                e12 += info["p12"]
                t12 += t["p12"]
                k += 1
            if k:
                p(f"| {arm} | {b12 / k:.4f} | {b13 / k:.4f} | {e12 / k:.3f} | {t12 / k:.3f} | {k} |")
    # Plan error of the counter on the truth's own layouts (`--counter-per-layout`).
    pe = defaultdict(lambda: [0.0] * 13)
    for r in allrows:
        e = r.get("plan_error")
        if e and r["me"] == "N":
            w = r["w_cell"] * min(r["w_sel"], a.cap)
            acc = pe[r["strain"]]
            acc[0] += w
            acc[1] += w * e["exact"]
            acc[2] += w * e["bias"]
            acc[3] += w * e["abs"]
            nn = max(e["n"], 1)
            for k, h in enumerate(e["hist"]):
                acc[4 + k] += w * h / nn
    if pe:
        p("\n## Plan error on the truth's own layouts (T.L6x, dd; plan minus truth tricks, capped weights)\n")
        p("| strain | exact | bias | mean abs | -4 | -3 | -2 | -1 | 0 | +1 | +2 | +3 | +4 |")
        p("|---" * 13 + "|")
        for st in ["C", "D", "H", "S", "NT"]:
            if st in pe:
                v = pe[st]
                w = v[0] or 1.0
                p(f"| {st} | {v[1] / w:.1%} | {v[2] / w:+.2f} | {v[3] / w:.2f} | " +
                  " | ".join(f"{100 * v[4 + k] / w:.0f}%" for k in range(9)) + " |")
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
    grey_json = grey_sections(rows, capped, a.boot, p)
    adoption_section(rows, capped, a.boot, p)
    if grey_json is not None and a.out_json:
        with open(a.out_json, "w") as f:
            json.dump(grey_json, f, indent=1)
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
    r.add_argument("--out-json", help="the grey tables (all scorings) as JSON")
    a = ap.parse_args()
    {"truth": truth, "report": report}[a.cmd](a)


if __name__ == "__main__":
    main()
