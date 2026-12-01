#!/usr/bin/env python3
"""Rusty's penalty doubling against the experts', by auction type and band:
the work queue for the doubling work (docs/reviews/2026-11-30-expert-doubling.md).

    probes/tools/doubling_gaps.py RUSTY.tables.jsonl --bddb RELEASE_DIR [--form IMP] [--mp-dd FILE]

RUSTY is doubling_study.py's tables of Rusty self-play (every contract);
the experts come from bridge_deals_db (doubling_study.load_bddb, every
contract, scoring form --form). For each cell (auction type of
doubling_model.features, band):

- down: contracts that go down at DD above par; the share the defenders
  doubled (Rusty's, the experts'), and G, the mean IMPs a double adds on
  Rusty's contracts there (static, DD);
- made: contracts that make; the share doubled, and C, the mean IMPs a
  double of them costs.

The IMPs at stake per 100 boards if Rusty doubled at the experts' rates
in the cell: (e_down - r_down) * G * N_down - (e_made - r_made) * C * N_made,
over Rusty's N contracts per 100 deals. Rates only: the experts also pick
better contracts to double inside a cell, which this does not credit.
"""
import argparse
import collections
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import brill_report as br  # noqa: E402
import doubling_model as dm  # noqa: E402
import doubling_study as ds  # noqa: E402


def cell_adder(c):
    """add(t): one table into the cells c."""
    def add(t):
        k = t["contract"]
        if not k:
            return
        k = tuple(k)
        tr = t["ddtricks"]
        made = tr >= k[0] + 6
        if not made and not dm.above_par(k, tr, t["vul"], t["par_ns"], t["par_rank"]):
            return
        try:
            f, at, bd = dm.features(t["deal"], t["dealer"], t["calls"], k, tr, t["vul"], t["par_ns"])
        except (ValueError, KeyError, IndexError):
            return
        x = k[2] >= 1 and dm.doubler_side(t["calls"], t["dealer"]) not in (None, dm.side(k[3]))
        u = br.ns_score((k[0], k[1], 0, k[3]), tr, t["vul"])
        d = br.ns_score((k[0], k[1], 1, k[3]), tr, t["vul"])
        g = br.imps(d - u) * (-1 if k[3] in "NS" else 1)   # to the defenders
        kind = "made" if made else "down"
        for key in ((at, bd), (at, "all"), ("all", bd), ("all", "all")):
            cc = c[key]
            cc[kind] += 1
            cc[kind + "_x"] += x
            cc[kind + "_g"] += g
    return add


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("rusty")
    ap.add_argument("--bddb", required=True)
    ap.add_argument("--form", default="IMP")
    ap.add_argument("--mp-dd")
    ap.add_argument("--json")
    a = ap.parse_args()
    R = collections.defaultdict(collections.Counter)
    E = collections.defaultdict(collections.Counter)
    addr, adde = cell_adder(R), cell_adder(E)
    nr = 0
    for x in open(a.rusty):
        addr(json.loads(x))
        nr += 1
    ne = collections.Counter()

    def take(t):
        if t["scoring"] == a.form:
            adde(t)
            ne["n"] += 1
    ds.load_bddb(a.bddb, only_down=False, mp_dd=a.mp_dd, callback=take)
    rows = []
    for key in sorted(set(R) | set(E)):
        r, e = R.get(key, collections.Counter()), E.get(key, collections.Counter())
        if not r["down"] or not e["down"]:
            continue
        rd, ed = r["down_x"] / r["down"], e["down_x"] / e["down"]
        rm = r["made_x"] / r["made"] if r["made"] else 0.0
        em = e["made_x"] / e["made"] if e["made"] else 0.0
        G = r["down_g"] / r["down"]
        C = -r["made_g"] / r["made"] if r["made"] else 0.0
        dp = 100.0 * (ed - rd) * G * r["down"] / nr
        mp = -100.0 * (em - rm) * C * r["made"] / nr
        rows.append({"type": key[0], "band": key[1], "rusty_down": r["down"], "exp_down": e["down"],
                     "r_down": rd, "e_down": ed, "G": G, "rusty_made": r["made"], "exp_made": e["made"],
                     "r_made": rm, "e_made": em, "C": C, "stake": dp + mp, "down_part": dp, "made_part": mp})
    print(f"Rusty self-play {nr} deals; experts ({a.form}) {ne['n']} tables\n")
    print("| auction type | band | down above par: Rusty doubled | experts | IMPs a double adds | "
          "made: Rusty doubled | experts | IMPs a double costs | stake /100 bd (down, made) |")
    print("|---|---|---|---|---|---|---|---|---|")
    for r in sorted(rows, key=lambda z: (z["type"] == "all" or z["band"] == "all", -abs(z["stake"]))):
        print(f"| {r['type']} | {r['band']} | {100 * r['r_down']:.1f}% of {r['rusty_down']} | "
              f"{100 * r['e_down']:.1f}% of {r['exp_down']} | {r['G']:+.2f} | "
              f"{100 * r['r_made']:.2f}% of {r['rusty_made']} | {100 * r['e_made']:.2f}% of {r['exp_made']} | "
              f"{r['C']:.2f} | {r['stake']:+.2f} ({r['down_part']:+.2f}, {r['made_part']:+.2f}) |")
    if a.json:
        json.dump(rows, open(a.json, "w"), indent=1)


if __name__ == "__main__":
    main()
