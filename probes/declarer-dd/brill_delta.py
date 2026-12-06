#!/usr/bin/env python3
"""Declarer's actual tricks minus double-dummy tricks in the Brill dailies,
by who played. In a Brill daily the entrant sits South: when North-South
declare, the entrant plays both hands (Rusty's seat is played by BEN);
when East-West declare, a Brill robot declares against the entrant and a
Brill robot North.

Entrants are grouped as doubling_headroom.py does: humans by a median
over 5 s a call (brill_field's flag), else by name. DD tricks from the
main checkout's .rbb-cache/dd.jsonl; nothing is solved here.

    python3 probes/declarer-dd/brill_delta.py --out .rbb-cache/declarer-dd/brill.json
"""

import argparse
import collections
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "tools"))
import ddstats as S  # noqa: E402
import brill_field as bf  # noqa: E402

BEN_PLAYED = {"Rusty": "BEN (Rusty's seat)", "BEN": "BEN (own entry)", "BBOBen": "BBOBen"}


def group_of(name, sp):
    if name in BEN_PLAYED:
        return BEN_PLAYED[name]
    if sp.get(name) and sp[name]["median_ms"] > bf.SLOW_MS:
        return "humans"
    return "other robots"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    a = ap.parse_args()
    mc = bf.main_checkout()
    tables, days, bad = bf.load_tables(os.path.join(mc, ".rbb-cache", "brill"), None, None)
    dd, missing = bf.load_dd(tables, os.path.join(mc, ".rbb-cache", "dd.jsonl"), None)
    boards = bf.score_tables(tables, dd)
    sp, _, _ = bf.speed(boards)
    groups = collections.defaultdict(list)
    gimps = collections.defaultdict(list)
    members = collections.defaultdict(set)
    n_tab = 0
    for ts in boards.values():
        for name, t in ts.items():
            c = t["contract"]
            if not c or t["tricks"] is None or t["ddtricks"] is None:
                continue
            n_tab += 1
            lv, s, dbl, decl = c
            d = t["tricks"] - t["ddtricks"]
            vul = bf.br.vulnerable(t["vul"], decl)
            imp = S.imps(S.score(lv, s, dbl, t["tricks"], vul) - S.score(lv, s, dbl, t["ddtricks"], vul))
            g = group_of(name, sp)
            members[g].add(name)
            gg = "robots" if g == "other robots" else g
            role = "declarer" if decl in "NS" else "defence"
            calls = [x for x, _ in t["calls"]]
            fi = "NESW".index(t["first"])
            bid = [False, False]
            for i, x in enumerate(calls):
                if re.match(r"[1-7]", x):
                    bid[(fi + i) % 2] = True
            comp = "competitive" if all(bid) else "uncontested"
            ct = S.ctype(lv, s)
            keys = [("all", "all"), ("contract type", ct), ("strain", S.sclass(s)),
                    ("doubled", "doubled" if dbl else "undoubled"), ("auction", comp),
                    ("declarer vulnerable", "vul" if vul else "not vul"), ("scoring", t["scoring"])]
            m = t["ddtricks"] - lv - 6
            keys.append(("DD result", "DD makes with overtricks" if m > 0 else ("DD makes exactly" if m == 0 else ("DD one short" if m == -1 else "DD two+ short"))))
            for k, v in keys:
                for who in {g, gg, "field (all entrants)"}:
                    groups[(role, who, k, v)].append(d)
                    gimps[(role, who, k, v)].append(imp)
    out = {"days": [days[0], days[-1]], "tables": n_tab, "missing_deals": len(missing),
           "members": {g: sorted(m) for g, m in members.items()}, "groups": {}}
    for key, xs in groups.items():
        s = S.stats(xs)
        s["imps"] = S.stats(gimps[key])
        out["groups"]["|".join(key)] = s
    P = print
    P(f"Brill {days[0]}..{days[-1]}: {n_tab} tables; {len(missing)} deals without DD")
    P(f"humans: {sorted(members['humans'])}")
    for role in ("declarer", "defence"):
        P(f"\n##### entrant's side {'declares (entrant plays)' if role == 'declarer' else 'defends (Brill robot declares)'}")
        for k in ("all", "contract type", "strain", "doubled", "auction", "declarer vulnerable", "scoring", "DD result"):
            P(f"== {k}")
            for who in ("BEN (Rusty's seat)", "BEN (own entry)", "BBOBen", "robots", "humans", "field (all entrants)"):
                rows = sorted((key for key in out["groups"] if key.startswith(f"{role}|{who}|{k}|")))
                for key in rows:
                    s = out["groups"][key]
                    P(f"  {who:20} {key.split('|')[3]:12} {S.fmt(s)}  P+1 {s['p_plus']:.3f} P-1 {s['p_minus']:.3f}  IMPs {S.fmt(s['imps'], 2)}")
    if a.out:
        json.dump(out, open(a.out, "w"), indent=1)


if __name__ == "__main__":
    main()
