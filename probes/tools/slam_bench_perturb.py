#!/usr/bin/env python3
"""Calibration of the slam-odds functions' sensitivity (docs/slam-bench/SCORER.md,
"Sensitivity"): the same one-input change made in the cards, solved again, and the move in
today's odds compared with the move in the truth.

    probes/tools/slam_bench_perturb.py make --dir RUN --out CAL [--every 17]
    rbb slam-bench truth --dir CAL ...          (paired: each copy names the original's shuffle_id)
    rbb slam-bench score --dir CAL              (CAL/manifest.json is RUN's)
    probes/tools/slam_bench_perturb.py compare --dir RUN --cal CAL

`make` takes every `--every`th case of RUN and changes South (the partner of North, the
decision maker) by swapping cards with E/W's pool, so all 52 cards stay valid:

- hcp+1 / hcp-1: a spot for the jack of the same suit, or the reverse (lengths fixed);
- short+ / short-: a spot moved between his longest and shortest side suits;
- trump+1 / trump-1: a side spot for a spot of the best fit's suit, or the reverse;
- queen: his trump spot for the trump queen, and a side queen for a spot of that suit
  (HCP held).

Each copy keeps the original's `shuffle_id`, so the truth of the copy and of the original
see the same permutations of E/W's cards (common random numbers).
"""
import argparse
import json
import os
import shutil
from collections import defaultdict

RANKS = "AKQJT98765432"
SUITS = "SHDC"  # PBN order
SPOTS = "T98765432"


def parse(h):
    return [list(s) for s in h.split(".")]


def fmt(h):
    return ".".join("".join(sorted(s, key=RANKS.index)) for s in h)


def pool(c):
    e, w = parse(c["east"]), parse(c["west"])
    return [e[i] + w[i] for i in range(4)]


def swap(south, pool_, give, take):
    """South gives card `give` (suit index, rank) and takes `take` from the pool."""
    s = [list(x) for x in south]
    p = [list(x) for x in pool_]
    (gs, gr), (ts, tr) = give, take
    if gr not in s[gs] or tr not in p[ts]:
        return None
    s[gs].remove(gr)
    p[ts].remove(tr)
    s[ts].append(tr)
    p[gs].append(gr)
    return s, p


def spot(cards):
    for r in reversed(SPOTS):
        if r in cards:
            return r
    return None


def perturbations(c):
    south = parse(c["south"])
    pl = pool(c)
    suit = c["features"].get("suit")
    out = {}
    # hcp+1: a spot for the jack of the same suit; hcp-1: the jack for a spot.
    for si in range(4):
        x = spot(south[si])
        if x and "J" in pl[si] and "hcp+1" not in out:
            out["hcp+1"] = swap(south, pl, (si, x), (si, "J"))
        y = spot(pl[si])
        if "J" in south[si] and y and "hcp-1" not in out:
            out["hcp-1"] = swap(south, pl, (si, "J"), (si, y))
    if not suit:
        return {k: v for k, v in out.items() if v}
    t = SUITS.index(suit)
    side = [i for i in range(4) if i != t]
    longest = max(side, key=lambda i: len(south[i]))
    shortest = min(side, key=lambda i: len(south[i]))
    # Shortness: one spot between the longest and shortest side suits.
    a, b = spot(south[longest]), spot(pl[shortest])
    if a and b and len(south[longest]) > len(south[shortest]) + 1:
        out["short-"] = swap(south, pl, (longest, a), (shortest, b))
    a, b = spot(south[shortest]), spot(pl[longest])
    if a and b:
        out["short+"] = swap(south, pl, (shortest, a), (longest, b))
    # Trump length.
    a, b = spot(south[longest]), spot(pl[t])
    if a and b:
        out["trump+1"] = swap(south, pl, (longest, a), (t, b))
    a, b = spot(south[t]), spot(pl[shortest])
    if a and b:
        out["trump-1"] = swap(south, pl, (t, a), (shortest, b))
    # The trump queen, with a side queen given back for a spot (HCP held).
    if "Q" in pl[t] and spot(south[t]):
        r = swap(south, pl, (t, spot(south[t])), (t, "Q"))
        if r:
            s2, p2 = r
            for si in side:
                if "Q" in s2[si] and spot(p2[si]):
                    out["queen"] = swap(s2, p2, (si, "Q"), (si, spot(p2[si])))
                    break
    return {k: v for k, v in out.items() if v}


def make(a):
    os.makedirs(a.out, exist_ok=True)
    shutil.copy(os.path.join(a.dir, "manifest.json"), os.path.join(a.out, "manifest.json"))
    n = 0
    with open(os.path.join(a.dir, "cases.jsonl")) as f, \
            open(os.path.join(a.out, "cases.jsonl"), "w") as out:
        for k, line in enumerate(f):
            if k % a.every:
                continue
            c = json.loads(line)
            for name, (s, p) in perturbations(c).items():
                # E/W's pool split back in the original's layout order does not matter: the
                # truth reshuffles the pool; East and West here only carry its cards.
                cards = [p[i] for i in range(4)]
                east = [x[: len(x) // 2] for x in cards]
                west = [x[len(x) // 2:] for x in cards]
                d = dict(c)
                d.update(id=f"{c['id']}~{name}", shuffle_id=c.get("shuffle_id", c["id"]),
                         south=fmt(s), east=fmt(east), west=fmt(west), perturb=name,
                         original=c["id"])
                out.write(json.dumps(d) + "\n")
                n += 1
    print(f"slam_bench_perturb: {n} perturbed cases in {a.out}")


def primary_rows(path):
    rows = {}
    with open(path) as f:
        for line in f:
            r = json.loads(line)
            if r["primary"] and r["me"] == "N":
                rows[r["id"]] = r
    return rows


def compare(a):
    base = primary_rows(os.path.join(a.dir, "scores.jsonl"))
    cal = primary_rows(os.path.join(a.cal, "scores.jsonl"))
    by = defaultdict(list)
    for cid, r in cal.items():
        orig, name = cid.split("~", 1)
        b = base.get(orig)
        if not b or b["strain"] != r["strain"]:
            continue
        fi, fb = r["arms"]["A0.L4"].get("info"), b["arms"]["A0.L4"].get("info")
        if not fi or not fb:
            continue
        by[name].append((fi["p12"] - fb["p12"], r["truth"]["p12"] - b["truth"]["p12"],
                         fi["p13"] - fb["p13"], r["truth"]["p13"] - b["truth"]["p13"]))
    print("| input | pairs | mean dP12 function | mean dP12 truth | slope | sign agrees | "
          "mean dP13 function | mean dP13 truth |")
    print("|---|---|---|---|---|---|---|---|")
    for name in sorted(by):
        v = by[name]
        n = len(v)
        mf = sum(x[0] for x in v) / n
        mt = sum(x[1] for x in v) / n
        vt = sum((x[1] - mt) ** 2 for x in v)
        slope = sum((x[0] - mf) * (x[1] - mt) for x in v) / vt if vt else float("nan")
        agree = sum(1 for x in v if x[0] * x[1] > 0) / max(1, sum(1 for x in v if x[1] != 0))
        print(f"| {name} | {n} | {mf:+.4f} | {mt:+.4f} | {slope:.2f} | {agree:.0%} | "
              f"{sum(x[2] for x in v) / n:+.4f} | {sum(x[3] for x in v) / n:+.4f} |")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    m = sub.add_parser("make")
    m.add_argument("--dir", required=True)
    m.add_argument("--out", required=True)
    m.add_argument("--every", type=int, default=17)
    c = sub.add_parser("compare")
    c.add_argument("--dir", required=True)
    c.add_argument("--cal", required=True)
    a = ap.parse_args()
    {"make": make, "compare": compare}[a.cmd](a)


if __name__ == "__main__":
    main()
