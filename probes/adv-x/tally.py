#!/usr/bin/env python3
"""tally.py GRIDDIR...: per grid (advances to a takeout double), each call BBA
made: hands, HCP quartiles, length of the named suit, BBA's meaning (the most
common bba_alert), and how often our engine made the same call."""
import collections, json, os, sys
SY = {"Clubs": "C", "Diamonds": "D", "Hearts": "H", "Spades": "S", "NoTrump": "N", "Notrump": "N", "NT": "N"}
def cs(c):
    if isinstance(c, str): return c
    if isinstance(c, dict) and "Bid" in c: return f"{c['Bid']['level']}{SY.get(c['Bid']['strain'], c['Bid']['strain'][0])}"
    if isinstance(c, dict): return next(iter(c))
    return str(c)
def q(xs):
    xs = sorted(xs); n = len(xs); return f"{xs[n//4]}/{xs[n//2]}/{xs[(3*n)//4]}"
for g in sys.argv[1:]:
    d = json.load(open(os.path.join(g, "grid.json")))
    by = collections.defaultdict(list)
    for r in d["rows"]:
        c = r["cells"][0]
        by[cs(c["bba"])].append((r["hcp"], r["shape"], c.get("bba_alert", ""), cs(c.get("ours", ""))))
    print(f"== {os.path.basename(g)}  ({len(d['rows'])} hands)")
    for call, v in sorted(by.items(), key=lambda kv: -len(kv[1])):
        s = call[-1] if len(call) == 2 and call[-1] in "SHDC" else None
        ln = q([x[1]["SHDC".index(s)] for x in v]) if s else "-"
        al = collections.Counter(x[2][:150] for x in v).most_common(1)[0][0]
        same = sum(1 for x in v if x[3] == call)
        print(f"  {call:5} n={len(v):3} hcp {q([x[0] for x in v]):9} len {ln:7} ours-same {same:3}  | {al}")
