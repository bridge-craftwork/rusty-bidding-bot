#!/usr/bin/env python3
"""Parity of `rbb sim` (crates/sim) with the offline Python simulation
(ROADMAP 5.6 step 3, qualification; docs/SIM.md).

    probes/tools/sim_parity.py --check DIR [--per-type 2] [--deals 100] [--live 6] [--rbb target/release/rbb]

DIR is a sim_offline_check.py run (`decisions.jsonl`, `sims.jsonl`; the
2026-12-06 review's run). Two layers:

1. **Recorded** (`--per-type` decisions of each type and source): the
   knowledge rows the offline check recorded, given to `rbb sim --batch`
   as `knowledge`, with the check's dealer3 seed (sha1 of the decision
   id) and condition mode. Compared: each seat's condition list against
   sim_script.py's `seat_conditions` (text, exactly), and the first
   `--deals` deals' DD tricks per candidate against the rows dealer3
   printed then (`printrpt`). Same text and same seed should give the
   same deals; DD tricks from bridge-solver should equal dealer3's.
2. **Live** (`--live` random-source decisions): sim_script.py run now
   (explain-auction with this rbb, dealer3's binary dealing and scoring)
   against `rbb sim` on the same position, seed and deals: the mean
   undoubled and doubled-if-down scores per candidate, the IMP difference
   against the first candidate with its standard error (sim_script prints
   3 decimals; its IMPs are dealer3's `imps()`, whose table is not the
   WBF scale, so they are recomputed from rbb sim's per-deal scores with
   that table, and the gap the WBF scale makes is reported beside), and
   the deals accepted.
3. **Real play** (the same live positions): `rbb sim --referee real
   --p none --per-deal`, every deal's score and IMPs recomputed with
   ab_rescore.py's quantile reading of the same spread table
   (`sac_rescore.quantiles`, `ddstats.score` / `imps`).

Prints a summary and exits nonzero on a mismatch. `--json OUT` keeps
every comparison.
"""

from __future__ import annotations

import argparse
import collections
import hashlib
import json
import os
import random
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import sim_script as ss  # noqa: E402

SEATS = "NESW"
SUITS = "SHDC"
# dealer3's imps() (dealer-eval score_to_imps): not the WBF scale our
# referee and the offline check use (ddstats.imps): 40 is 2 IMPs there, 1
# here; 410-420 10 there, 9 here; 1190 16 there, 15 here.
DEALER3_IMPS = [10, 40, 80, 120, 160, 210, 260, 310, 360, 410, 490, 590, 740, 890, 1090, 1190, 1490,
                1740, 1990, 2240, 2490, 2990, 3490, 3990]

# Parity is on the conditions as given: no fallback to the ranges
# (docs/SIM.md, "Empty and thin samples"). The dealing is the `dealer`
# binary's whatever --deal-chunk is.
ONE_STREAM = ["--fallback-below", "0"]


def dealer3_imps(x):
    n = sum(1 for t in DEALER3_IMPS if abs(x) >= t)
    return -n if x < 0 else n


def mean_se(xs):
    n = len(xs)
    if n == 0:
        return 0.0, 0.0
    m = sum(xs) / n
    var = sum((x - m) ** 2 for x in xs) / (n - 1) if n > 1 else 0.0
    return m, (var / n) ** 0.5


def hand_of(deal: str, seat: str) -> str:
    first, rest = deal.split(":", 1)
    hands = rest.split()
    i = (SEATS.index(seat) - SEATS.index(first)) % 4
    return hands[i]


def cand_spec(c) -> str:
    lv, s, d, decl = c
    return f"{lv}{s}{'x' * d}:{decl}"


def recorded(a, decs, sims, rbb):
    """Layer 1: conditions text and DD tricks against the recorded run."""
    lines, meta = [], []
    for d in decs:
        s = sims[d["id"]]
        seed = int(hashlib.sha1(d["id"].encode()).hexdigest()[:8], 16)
        lines.append(json.dumps({
            "id": d["id"], "hand": hand_of(d["deal"], d["seat"]), "seat": d["seat"],
            "auction": " ".join(d["calls"]), "dealer": d["dealer"], "vul": d["vul"],
            "scoring": d["scoring"], "knowledge": d["know"],
            "candidates": [cand_spec(c) for c in d["cands"]],
            "dealer_seed": seed, "deals": a.deals, "per_deal": True}))
        meta.append((d, s))
    out = {}
    for mode in ("shown", "ranges"):
        idx = [i for i, (_, s) in enumerate(meta) if s["mode"] == mode]
        if not idx:
            continue
        p = subprocess.run([rbb, "sim", "--batch", "--referee", "dd", "--p", "none", "--conditions", mode,
                            "--generate", "1500000", "--threads", str(a.threads), *ONE_STREAM],
                           input="\n".join(lines[i] for i in idx) + "\n", capture_output=True, text=True)
        if p.returncode:
            sys.exit(f"rbb sim failed:\n{p.stderr}")
        for i, ln in zip(idx, p.stdout.splitlines()):
            out[i] = json.loads(ln)
    rows = []
    for i, (d, s) in enumerate(meta):
        r = out[i]
        if "error" in r:
            rows.append({"id": d["id"], "error": r["error"]})
            continue
        cond_ok = True
        for k, seat in enumerate(SEATS):
            if seat == d["seat"]:
                continue
            py, _ = ss.seat_conditions(seat, d["know"][k], s["mode"])
            if py != r["conditions"][k]:
                cond_ok = False
        pairs = [tuple(x) for x in s["pairs"]]
        n = min(len(r["per_deal"]), len(s["rows"]))
        same = 0
        for j in range(n):
            want = dict(zip(pairs, s["rows"][j]))
            got = r["per_deal"][j]["tricks"]
            ok = all(got[ci] == want[(c[3], c[1])] for ci, c in enumerate(d["cands"]))
            same += ok
        rows.append({"id": d["id"], "type": d["type"], "mode": s["mode"], "conditions_equal": cond_ok,
                     "deals_compared": n, "deals_equal": same,
                     "acceptance_rust": r["samples"]["acceptance"],
                     "acceptance_recorded_700": s["produced"] / s["generated"] if s.get("generated") else None,
                     "ms": r["ms"]["total"]})
    return rows


def live(a, decs, rbb):
    """Layer 2: sim_script.py now against rbb sim, same position and seed."""
    rows = []
    for d in decs:
        hand = hand_of(d["deal"], d["seat"])
        specs = [cand_spec(c) for c in d["cands"]]
        seed = int(hashlib.sha1(d["id"].encode()).hexdigest()[:8], 16) % 1_000_000 + 1
        common = ["-a", " ".join(d["calls"]), "-d", d["dealer"], "-v", d["vul"], "-s", d["scoring"],
                  "-c", a.card, "--ew-card", a.ew_card]
        py = subprocess.run([sys.executable, str(HERE / "sim_script.py"), "--hand", hand, "--seat", d["seat"],
                             *common, "--contracts", ",".join(specs), "-n", str(a.live_deals),
                             "--seed", str(seed), "--threads", "1", "--rbb", rbb, "--generate", "1500000"],
                            capture_output=True, text=True)
        if py.returncode:
            rows.append({"id": d["id"], "error": "sim_script: " + py.stderr[-300:]})
            continue
        pj = json.loads(py.stdout)
        res = {}
        for pm in ("none", "const:1"):
            p = subprocess.run([rbb, "sim", hand, "--seat", d["seat"], *common, "--contracts", ",".join(specs),
                                "-n", str(a.live_deals), "--dealer-seed", str(seed), "--referee", "dd",
                                "--p", pm, "--generate", "1500000", "--threads", str(a.threads), "--per-deal",
                                *ONE_STREAM],
                               capture_output=True, text=True)
            if p.returncode:
                res = None
                rows.append({"id": d["id"], "error": "rbb sim: " + p.stderr[-300:]})
                break
            res[pm] = json.loads(p.stdout)
        if res is None:
            continue
        if pj["samples"]["accepted"] == 0 or res["none"]["samples"]["accepted"] == 0:
            rows.append({"id": d["id"], "type": d["type"], "max_abs_diff": 0.0, "imp_scale_diff": 0.0,
                         "accepted": [pj["samples"]["accepted"], res["none"]["samples"]["accepted"]],
                         "acceptance": [pj["samples"]["acceptance"], res["none"]["samples"]["acceptance"]],
                         "ms": [pj["ms"]["deal_and_solve"], round(res["none"]["ms"]["total"])]})
            continue
        # The referee p-weights only our own contracts; sim_script's
        # "doubled if down" doubles either side's, so theirs compare as they stand.
        ours = [ss.side(c[3]) == ss.side(d["seat"]) for c in d["cands"]]
        diffs, scale = [], []
        for ci, c in enumerate(pj["candidates"]):
            diffs.append(abs(c["mean"] - res["none"]["candidates"][ci]["score"]["mean"]))
            want = c["mean_doubled_if_down"] if ours[ci] else c["mean"]
            diffs.append(abs(want - res["const:1"]["candidates"][ci]["score"]["mean"]))
        imp = {x["pair"]: x for x in pj["imp_diffs"]}
        base = pj["candidates"][0]["contract"]
        for ci in range(1, len(pj["candidates"])):
            name = pj["candidates"][ci]["contract"]
            for tag, pm in (("", "none"), (" dbl-if-down", "const:1")):
                if tag and not (ours[0] and ours[ci]):
                    continue
                x = imp.get(f"{base}-{name}{tag}")
                if x is None:
                    continue
                # sim_script's pair is dealer3's imps(first - other), rounded to
                # 3 places: recompute it from our per-deal scores with dealer3's
                # table, and keep how far the WBF scale moves it apart.
                deals = res[pm]["per_deal"]
                m, se = mean_se([dealer3_imps(r["score"][0] - r["score"][ci]) for r in deals])
                diffs.append(abs(x["imps"] - m) if abs(x["imps"] - m) > 6e-4 else 0.0)
                diffs.append(abs(x["se"] - se) if abs(x["se"] - se) > 6e-4 else 0.0)
                scale.append(abs(x["imps"] + res[pm]["candidates"][ci]["imps"]["mean"]))
        acc_py = pj["samples"]["acceptance"]
        acc_rs = res["none"]["samples"]["acceptance"]
        rows.append({"id": d["id"], "type": d["type"], "max_abs_diff": max(diffs),
                     "imp_scale_diff": max(scale) if scale else 0.0,
                     "accepted": [pj["samples"]["accepted"], res["none"]["samples"]["accepted"]],
                     "acceptance": [acc_py, round(acc_rs, 4)],
                     "ms": [pj["ms"]["deal_and_solve"], round(res["none"]["ms"]["total"])]})
    return rows


def real_play(a, decs, rbb):
    """Layer 3: the real-play referee against ab_rescore.py's reading."""
    sys.path.insert(0, str(HERE.parent / "declarer-dd"))
    import ddstats as S
    from sac_rescore import K, quantiles
    rows, cache, table = [], {}, None
    for d in decs:
        hand = hand_of(d["deal"], d["seat"])
        p = subprocess.run([rbb, "sim", hand, "--seat", d["seat"], "-a", " ".join(d["calls"]), "-d", d["dealer"],
                            "-v", d["vul"], "-s", d["scoring"], "-c", a.card, "--ew-card", a.ew_card,
                            "--contracts", ",".join(cand_spec(c) for c in d["cands"]), "-n", str(a.live_deals),
                            "--referee", "real", "--p", "none", "--per-deal", "--threads", str(a.threads),
                            *ONE_STREAM],
                           capture_output=True, text=True)
        if p.returncode:
            rows.append({"id": d["id"], "error": p.stderr[-300:]})
            continue
        r = json.loads(p.stdout)
        if table is None:
            table = json.load(open(r["spread_table"]))
        dm, dms = table["dist_margin"], table["dist_margin_strain"]

        def q(lv, margin, strain):
            m = max(-4, min(3, margin))
            key = (min(lv, 7), m, S.sclass(strain))
            if key not in cache:
                c = collections.Counter()
                for k, v in dms.get(f"{key[0]}|{key[2]}|{m}", {}).items():
                    c[k] += v
                if sum(c.values()) < 200:
                    c = collections.Counter()
                    for x in (0, 1):
                        for k, v in dm.get(f"{key[0]}|{x}|{m}", {}).items():
                            c[k] += v
                cache[key] = quantiles(c)
            return cache[key]
        worst = 0.0
        for row in r["per_deal"]:
            vals = []
            for ci, c in enumerate(d["cands"]):
                lv, st, dbl, decl = c
                t = row["tricks"][ci]
                sg = 1 if ss.side(decl) == ss.side(d["seat"]) else -1
                vul = ss.side(decl) in {"None": "", "NS": "NS", "EW": "EW", "All": "NSEW"}[d["vul"]]
                vals.append([sg * S.score(lv, st, dbl, max(0, min(13, t + x)), vul) for x in q(lv, t - lv - 6, st)])
                worst = max(worst, abs(sum(vals[-1]) / K - row["score"][ci]))
            for ci in range(len(vals)):
                im = sum(S.imps(y - x) for x, y in zip(vals[0], vals[ci])) / K
                worst = max(worst, abs(im - row["imps"][ci]))
        rows.append({"id": d["id"], "deals": len(r["per_deal"]), "max_abs_diff": worst})
    return rows


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--check", required=True, help="the sim_offline_check.py run directory")
    ap.add_argument("--per-type", type=int, default=2, help="recorded decisions per (source, type)")
    ap.add_argument("--deals", type=int, default=100, help="deals compared per recorded decision")
    ap.add_argument("--live", type=int, default=6, help="random-source decisions run live through sim_script.py")
    ap.add_argument("--live-deals", type=int, default=50)
    ap.add_argument("--card", default="21GF-DEFAULT")
    ap.add_argument("--ew-card", default="21GF-GIB")
    ap.add_argument("--threads", type=int, default=int(os.environ.get("RBB_CPUS", "4")))
    ap.add_argument("--rbb", default=str(HERE.parents[1] / "target/release/rbb"))
    ap.add_argument("--seed", type=int, default=7)
    ap.add_argument("--json")
    a = ap.parse_args()
    a.rbb = str(Path(a.rbb).resolve())
    sims = {}
    for ln in open(os.path.join(a.check, "sims.jsonl")):
        r = json.loads(ln)
        if "rows" in r:
            sims[r["id"]] = r
    by = collections.defaultdict(list)
    for ln in open(os.path.join(a.check, "decisions.jsonl")):
        d = json.loads(ln)
        if d["id"] in sims:
            by[(d["source"], d["type"])].append(d)
    rng = random.Random(a.seed)
    picked = []
    for k in sorted(by):
        rs = by[k][:]
        rng.shuffle(rs)
        picked += rs[:a.per_type]
    rec = recorded(a, picked, sims, a.rbb)
    pool = [d for k in sorted(by) if k[0] == "random" for d in by[k]]
    rng.shuffle(pool)
    lv = live(a, pool[:a.live], a.rbb) if a.live else []
    rp = real_play(a, pool[:a.live], a.rbb) if a.live else []

    bad = 0
    print(f"recorded: {len(rec)} decisions, first {a.deals} deals each")
    for r in rec:
        if "error" in r:
            bad += 1
            print(f"  {r['id']:40} ERROR {r['error']}")
            continue
        ok = r["conditions_equal"] and r["deals_equal"] == r["deals_compared"]
        bad += not ok
        print(f"  {r['id']:40} {r['mode']:6} conditions {'same' if r['conditions_equal'] else 'DIFFER'}  "
              f"deals {r['deals_equal']}/{r['deals_compared']}  acceptance {r['acceptance_rust']:.4f}  "
              f"{r['ms']:.0f} ms")
    if lv:
        print(f"live: {len(lv)} decisions, {a.live_deals} deals each (sim_script.py vs rbb sim)")
    for r in lv:
        if "error" in r:
            bad += 1
            print(f"  {r['id']:40} ERROR {r['error']}")
            continue
        ok = r["max_abs_diff"] < 1e-3 and r["accepted"][0] == r["accepted"][1]
        bad += not ok
        print(f"  {r['id']:40} max |diff| {r['max_abs_diff']:.2e}  WBF vs dealer3 IMP scale {r['imp_scale_diff']:.2f}  "
              f"accepted {r['accepted']}  "
              f"acceptance {r['acceptance']}  ms py/rs {r['ms']}")
    if rp:
        print(f"real play: {len(rp)} decisions (rbb sim --referee real vs ab_rescore.py's reading)")
    for r in rp:
        if "error" in r:
            bad += 1
            print(f"  {r['id']:40} ERROR {r['error']}")
            continue
        bad += r["max_abs_diff"] > 1e-6
        print(f"  {r['id']:40} deals {r['deals']}  max |diff| {r['max_abs_diff']:.2e}")
    print("PARITY " + ("OK" if bad == 0 else f"FAILED on {bad}"))
    if a.json:
        json.dump({"recorded": rec, "live": lv, "real_play": rp}, open(a.json, "w"), indent=1)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
