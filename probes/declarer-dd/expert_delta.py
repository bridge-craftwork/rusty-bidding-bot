#!/usr/bin/env python3
"""Declarer's actual tricks minus double-dummy tricks in expert play
(bridge_deals_db FullBoards.csv, which carries the DD tricks of the
contract played and the IMPs of the actual score against the DD score).

Aggregates only (the data has no licence): writes OUT.json and prints the
tables. Standard library only.

    python3 probes/declarer-dd/expert_delta.py --out .rbb-cache/declarer-dd/expert.json
"""

import argparse
import collections
import csv
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ddstats as S  # noqa: E402

DB = "/Volumes/Express2T/Development/GitHub/bridge_deals_db/releases/current/"
SEATS = "NESW"
TOP = re.compile(r"world|bermuda|venice|olympiad|rosenblum|mcconnell|transnational|d'orsi|"
                 r"european (open |team |bridge )?(team )?champ|vanderbilt|spingold|reisinger|"
                 r"usbc|cavendish|champions cup|team trials", re.I)
YOUTH = re.compile(r"youth|junior|u2\d|u1\d|school|girls|student|university", re.I)
SOURCE = {"LIN": "Vugraph (LIN)", "CSV": "lovebridge (CSV)", "JSON": "federations (JSON)",
          "RBN": "Pavlicek (RBN)", "PBN": "PBN archives"}


def tier(name):
    if YOUTH.search(name or ""):
        return "youth"
    if TOP.search(name or ""):
        return "top championships"
    return "other events"


def alt_contract(level, strain, ct):
    """The contract one step down the ladder: (level) or None."""
    game = {"N": 3, "S": 4, "H": 4, "D": 5, "C": 5}[strain]
    if ct == "partscore":
        return level - 1 if level >= 2 else None
    if ct == "game":
        return game - 1 if level == game else None
    if ct == "small slam":
        return game
    return 6


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    a = ap.parse_args()
    csv.field_size_limit(10 ** 9)
    events = {}
    for r in csv.DictReader(open(DB + "events.csv", encoding="utf-8", errors="replace")):
        events.setdefault(r["EventUID"], (r["EventName"], r["ScoringForm"]))
    deals = {}
    for r in csv.DictReader(open(DB + "deals.csv", encoding="utf-8", errors="replace")):
        deals[r["DealUID"]] = (r["Dealer"], r["EventUID"], r["SourceType"])

    groups = collections.defaultdict(list)       # (split, value) -> deltas
    gimps = collections.defaultdict(list)        # (split, value) -> IMPs actual vs DD
    dist = collections.defaultdict(collections.Counter)   # ctype -> delta -> count (undoubled)
    dist_x = collections.defaultdict(collections.Counter)  # ctype -> delta (doubled)
    value = collections.defaultdict(lambda: collections.defaultdict(list))  # (ct, vul, margin) -> imps/mp
    margin_res = collections.defaultdict(collections.Counter)  # (ct, margin) -> made/failed
    dist_m = collections.defaultdict(collections.Counter)  # (level, dbl, DD margin) -> delta -> count
    dist_ms = collections.defaultdict(collections.Counter)  # (level, strain class, DD margin) -> delta -> count
    skipped = collections.Counter()
    for r in csv.DictReader(open(DB + "FullBoards.csv", encoding="utf-8", errors="replace")):
        if r["ContractType"] == "AllPass" or not r["_DDTricks"] or not r["Level"]:
            skipped["no contract or DD"] += 1
            continue
        try:
            tm, dd = int(r["TricksMade"]), int(r["_DDTricks"])
            dimp = float(r["DeclIMPsvsDD"])
        except ValueError:
            skipped["unreadable"] += 1
            continue
        level, strain = int(r["Level"]), r["Strain"]
        dbl = {"1": 0, "2": 1, "4": 2}.get(r["Premium"], 0)
        decl = r["Declarer"]
        if decl not in SEATS or strain not in "CDHSN" or not 0 <= tm <= 13:
            skipped["unreadable"] += 1
            continue
        d = tm - dd
        if abs(d) >= 5:
            # 0.3% of boards; mostly a contract, declarer or deal on record
            # that does not match the play (e.g. an undoubled slam "made"
            # four tricks above DD)
            skipped["|delta| >= 5, taken as a data error"] += 1
            continue
        ct = S.ctype(level, strain)
        vul = r["DeclarerVul"] in ("We", "Both")
        dealer, ev, src = deals.get(r["DealUID"], ("", "", ""))
        name, form = events.get(ev, ("", ""))
        comp = "?"
        if dealer in SEATS and r["Auction"]:
            di = SEATS.index(dealer)
            bid = [False, False]
            for i, c in enumerate(r["Auction"].split("-")):
                if re.match(r"[1-7]", c):
                    bid[(di + i) % 2] = True
            comp = "competitive" if all(bid) else "uncontested"
        need = level + 6
        dd_res = "DD makes with overtricks" if dd > need else ("DD makes exactly" if dd == need else
                                                             ("DD one short" if dd == need - 1 else "DD two+ short"))
        keys = [("all", "all"), ("contract type", ct), ("strain", S.sclass(strain)),
                ("level", str(level)), ("doubled", ("undoubled", "doubled", "redoubled")[dbl]),
                ("auction", comp), ("declarer vulnerable", "vul" if vul else "not vul"),
                ("source", SOURCE.get(src, src or "?")), ("event tier", tier(name)),
                ("scoring", form or "?"), ("DD result", dd_res),
                ("type x strain", f"{ct} {S.sclass(strain)}"),
                ("type x doubled", f"{ct} {'X' if dbl else 'undbl'}")]
        for k in keys:
            groups[k].append(d)
            gimps[k].append(dimp)
        (dist_x if dbl else dist)[ct][d] += 1
        dist_m[(level, 1 if dbl else 0, max(-4, min(3, dd - level - 6)))][d] += 1
        dist_ms[(level, S.sclass(strain), max(-4, min(3, dd - level - 6)))][d] += 1
        if dbl == 0:
            margin = dd - need
            if margin in (-2, -1, 0):
                margin_res[(ct, margin)]["made" if tm >= need else "failed"] += 1
                alt = alt_contract(level, strain, ct)
                if alt:
                    own = S.score(level, strain, 0, tm, vul)
                    low = S.score(alt, strain, 0, tm, vul)
                    own_dd = S.score(level, strain, 0, dd, vul)
                    low_dd = S.score(alt, strain, 0, dd, vul)
                    v = value[(ct, "vul" if vul else "nv", margin)]
                    v["imp"].append(S.imps(own - low))
                    v["mp"].append(1.0 if own > low else (0.5 if own == low else 0.0))
                    v["imp_dd"].append(S.imps(own_dd - low_dd))
                    v["mp_dd"].append(1.0 if own_dd > low_dd else (0.5 if own_dd == low_dd else 0.0))

    out = {"skipped": dict(skipped), "groups": {}, "dist": {}, "dist_doubled": {}, "value": {}, "margin": {}}
    order = collections.defaultdict(list)
    for (k, v), xs in groups.items():
        s = S.stats(xs)
        s["imps"] = S.stats(gimps[(k, v)])
        out["groups"].setdefault(k, {})[v] = s
        order[k].append(v)
    for ct, c in dist.items():
        out["dist"][ct] = {str(k): n for k, n in sorted(c.items())}
    for ct, c in dist_x.items():
        out["dist_doubled"][ct] = {str(k): n for k, n in sorted(c.items())}
    for (ct, vul, m), v in value.items():
        out["value"][f"{ct}|{vul}|{m}"] = {k: S.stats(xs) for k, xs in v.items()}
    out["dist_margin"] = {f"{lv}|{x}|{m}": {str(k): n for k, n in sorted(c.items())} for (lv, x, m), c in dist_m.items()}
    # By strain class too (NT, major, minor), doubled and undoubled pooled:
    # strain is the largest split of actual - DD (ab_rescore.py --strain).
    out["dist_margin_strain"] = {f"{lv}|{sc}|{m}": {str(k): n for k, n in sorted(c.items())}
                                 for (lv, sc, m), c in dist_ms.items()}
    for (ct, m), c in margin_res.items():
        out["margin"][f"{ct}|{m}"] = dict(c)

    P = print
    P(f"skipped: {dict(skipped)}")
    for k in out["groups"]:
        P(f"\n== {k}")
        for v, s in sorted(out["groups"][k].items(), key=lambda x: -x[1]["n"]):
            P(f"  {v:28} {S.fmt(s)}  P+1 {s['p_plus']:.3f}  P-1 {s['p_minus']:.3f}  IMPs {S.fmt(s['imps'], 2)}")
    P("\n== value of bidding (undoubled, vs one level/step lower, same tricks)")
    for key in sorted(out["value"]):
        v = out["value"][key]
        P(f"  {key:26} IMP {S.fmt(v['imp'], 2)}  MP {v['mp']['mean']:.3f}   at DD: IMP {v['imp_dd']['mean']:+.2f} MP {v['mp_dd']['mean']:.3f}")
    P("\n== made / failed by DD margin (undoubled)")
    for key in sorted(out["margin"]):
        c = out["margin"][key]
        n = sum(c.values())
        P(f"  {key:20} made {c.get('made', 0) / n:.3f} of {n:,}")
    if a.out:
        os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
        json.dump(out, open(a.out, "w"), indent=1)


if __name__ == "__main__":
    main()
