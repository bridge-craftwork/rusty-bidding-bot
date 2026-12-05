#!/usr/bin/env python3
"""Where a match.py run's loss sits: each board by the first call where the
two tables part, grouped by the auction family of that position and the rule
robot A (Rusty) called by there, ranked by IMPs.

    probes/tools/match_families.py RUN [--top 40] [--json OUT.json] [--min-boards 5]

At the first differing call both robots faced the same seat, hand and
auction. The family is read from that auction, from the deciding seat's side:

- tier: `lower` (no bid at game level yet, and neither robot's call reaches
  it), `game decision` (no game bid yet, but one robot's call is game or
  higher: the decision is whether to bid game or slam), `after game` (a
  game-level bid is already in the auction: slam tries, sacrifices, doubles);
- the opening: who opened (`we`, the deciding side, or `they`) and what
  (1m, 1M, 1NT, 2C, weak two, 2NT, preempt), or `opening seat N` when no one
  has bid;
- the decider's role: opener, responder, overcaller (the defender who has
  acted), advancer (his partner) or defender (no action yet), and whether
  both sides have bid (`contested`).

Per family and per (family, rule): boards, IMPs to A (all of the board's
IMPs, since the auctions are identical before this call), and the deciding
side's contract errors, B's minus A's (positive: A's call was the better
one by that yardstick). The rule is A's (module:line) at its table.
"""

import argparse
import json
import os
import sys
from collections import Counter, defaultdict

SEATS = "NESW"
GAME = {"N": 3, "S": 4, "H": 4, "D": 5, "C": 5}


def is_bid(c):
    return bool(c) and c[0].isdigit()


def game_level(c):
    return is_bid(c) and int(c[0]) >= GAME[c[1]]


def opening_kind(c):
    lvl, st = int(c[0]), c[1]
    if lvl == 1:
        return {"C": "1m", "D": "1m", "H": "1M", "S": "1M", "N": "1NT"}[st]
    if lvl == 2:
        return {"C": "2C", "N": "2NT"}.get(st, "weak two")
    if lvl == 3 and st == "N":
        return "3NT"
    return "preempt"


def family(prefix, dealer, a_call, b_call):
    n = len(prefix)
    seat = (dealer + n) % 4
    side = seat % 2
    bids = [(i, c) for i, c in enumerate(prefix) if is_bid(c)]
    if any(game_level(c) for _, c in bids):
        tier = "after game"
    elif game_level(a_call or "") or game_level(b_call or ""):
        tier = "game decision"
    else:
        tier = "lower"
    if not bids:
        return tier, f"opening seat {n + 1}"
    oi, oc = bids[0]
    opener = (dealer + oi) % 4
    who = "we" if opener % 2 == side else "they"
    acted = {(dealer + i) % 4 for i, c in enumerate(prefix) if c != "Pass"}
    contested = len({s % 2 for s in acted}) == 2
    if seat == opener:
        role = "opener"
    elif seat == (opener + 2) % 4:
        role = "responder"
    elif seat in acted:
        role = "overcaller"
    elif (seat + 2) % 4 in acted:
        role = "advancer"
    else:
        role = "defender"
    return tier, f"{who} opened {opening_kind(oc)} | {role}" + (" | contested" if contested else "")


def rule_of(m):
    r = m.get("rule")
    if not r:
        return "(no rule)"
    module, _, where = r.partition(" ")
    return f"{module}:{where.rsplit(':', 1)[-1]}" if where else module


def early(run, boards, within=4, top=60):
    """RUN/early-diffs.jsonl: every board whose first differing call is
    among the first `within` calls, as a position to work from; and
    RUN/early-diffs.md, grouped by (auction prefix, A's rule), by IMPs."""
    rows = []
    for b in sorted(boards, key=lambda b: b["board"]):
        fd = b.get("first_diff")
        if not fd or fd["index"] >= within:
            continue
        i = fd["index"]
        seat_ns = SEATS.index(fd["seat"]) % 2 == 0
        ta = next(t for t in b["tables"] if (t["ns"] == "A") == seat_ns)
        tb = next(t for t in b["tables"] if t is not ta)
        ma = ta["meta"][i] if i < len(ta["meta"]) else {}
        mb = tb["meta"][i] if i < len(tb["meta"]) else {}
        first, rest = b["deal"].split(":", 1)
        start = SEATS.index(first.strip().upper())
        hands = {SEATS[(start + k) % 4]: h for k, h in enumerate(rest.split())}
        rows.append({"board": b["board"], "deal": b["deal"], "dealer": b["dealer"], "vul": b["vul"],
                     **({"rpdd_index": b["rpdd_index"]} if "rpdd_index" in b else {}),
                     "seat": fd["seat"], "hand": hands.get(fd["seat"]),
                     "auction": fd["auction"], "call_number": i + 1,
                     "rusty": {"call": fd["calls"].get("A"), "rule": rule_of(ma), "meaning": ma.get("expl")},
                     "ben": {"call": fd["calls"].get("B"), "explanation": mb.get("expl")},
                     "imps_rusty": b["imps_a"],
                     "contract_err": fd["contract_err"], "contracts": [t["contract"] for t in b["tables"]]})
    with open(os.path.join(run, "early-diffs.jsonl"), "w") as f:
        for r in rows:
            f.write(json.dumps(r) + "\n")
    groups = defaultdict(lambda: {"boards": 0, "imps": 0, "err": 0, "pairs": Counter()})
    for r in rows:
        key = (" ".join(r["auction"]) or "(opening)", r["rusty"]["rule"])
        g = groups[key]
        g["boards"] += 1
        g["imps"] += r["imps_rusty"]
        g["err"] += r["contract_err"]["B"] - r["contract_err"]["A"]
        g["pairs"][f"{r['rusty']['call']}→{r['ben']['call']}"] += 1
    total = sum(r["imps_rusty"] for r in rows)
    lines = [f"# Early differences: {os.path.basename(run)}", "",
             f"{len(rows)} boards where Rusty (A) and BEN (B) first differ within the first {within} calls, "
             f"{total:+d} IMPs to Rusty (of {sum(b['imps_a'] for b in boards):+d} on all {len(boards)} boards). "
             "One row per board in `early-diffs.jsonl` (deal, dealer, vul, auction to the difference, the seat's "
             "hand, Rusty's call, rule and meaning, BEN's call and explanation, IMPs to Rusty). Grouped here by "
             "(auction before the difference, Rusty's rule), ranked by IMPs; errors are the deciding side's "
             "contract errors, BEN's minus Rusty's (negative: Rusty's call was worse).", "",
             "| auction | Rusty's rule | boards | IMPs to Rusty | errors B−A | calls (Rusty→BEN) |",
             "|---|---|---|---|---|---|"]
    for (auction, rule), g in sorted(groups.items(), key=lambda kv: kv[1]["imps"])[:top]:
        pairs = ", ".join(f"{p} {n}" for p, n in g["pairs"].most_common(3))
        lines.append(f"| {auction} | {rule} | {g['boards']} | {g['imps']:+d} | {g['err']:+d} | {pairs} |")
    with open(os.path.join(run, "early-diffs.md"), "w") as f:
        f.write("\n".join(lines) + "\n")
    print(f"wrote {len(rows)} early differences ({total:+d} IMPs) to {run}/early-diffs.jsonl and early-diffs.md")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("run")
    ap.add_argument("--top", type=int, default=40)
    ap.add_argument("--min-boards", type=int, default=5)
    ap.add_argument("--json")
    ap.add_argument("--early", type=int, metavar="N",
                    help="also write RUN/early-diffs.jsonl and .md: boards first differing within N calls")
    a = ap.parse_args()
    boards = []
    with open(os.path.join(a.run, "boards.jsonl")) as f:
        for l in f:
            if l.strip():
                boards.append(json.loads(l))
    if a.early:
        early(a.run, boards, a.early)
    fam = defaultdict(lambda: {"boards": 0, "imps": 0, "err": 0, "pairs": Counter()})
    famrule = defaultdict(lambda: {"boards": 0, "imps": 0, "err": 0, "pairs": Counter()})
    tiers = defaultdict(lambda: {"boards": 0, "imps": 0, "err": 0})
    total = sum(b["imps_a"] for b in boards)
    for b in boards:
        fd = b.get("first_diff")
        if not fd:
            continue
        i = fd["index"]
        seat_ns = SEATS.index(fd["seat"]) % 2 == 0
        ta = next(t for t in b["tables"] if (t["ns"] == "A") == seat_ns)
        a_call, b_call = fd["calls"].get("A"), fd["calls"].get("B")
        tier, f = family(fd["auction"], SEATS.index(b["dealer"]), a_call, b_call)
        rule = rule_of(ta["meta"][i]) if i < len(ta["meta"]) else "(none)"
        err = fd["contract_err"]["B"] - fd["contract_err"]["A"]
        for key, d in (((tier, f), fam), ((tier, f, rule), famrule)):
            x = d[key]
            x["boards"] += 1
            x["imps"] += b["imps_a"]
            x["err"] += err
            x["pairs"][f"{a_call}→{b_call}"] += 1
        t = tiers["lower" if tier == "lower" else "higher"]
        t["boards"] += 1
        t["imps"] += b["imps_a"]
        t["err"] += err
    out = {"run": a.run, "boards": len(boards), "imps_a": total,
           "tiers": tiers,
           "families": [{"tier": k[0], "family": k[1], **{kk: vv for kk, vv in v.items() if kk != "pairs"},
                         "pairs": v["pairs"].most_common(3)} for k, v in sorted(fam.items(), key=lambda kv: kv[1]["imps"])],
           "family_rules": [{"tier": k[0], "family": k[1], "rule": k[2],
                             **{kk: vv for kk, vv in v.items() if kk != "pairs"}, "pairs": v["pairs"].most_common(3)}
                            for k, v in sorted(famrule.items(), key=lambda kv: kv[1]["imps"])]}
    if a.json:
        with open(a.json, "w") as f:
            json.dump(out, f, indent=1)
    print(f"{len(boards)} boards, IMPs to A {total:+d}")
    for k in ("lower", "higher"):
        t = tiers[k]
        print(f"  {k}: {t['boards']} boards with a first difference, IMPs {t['imps']:+d}, "
              f"contract errors B-A {t['err']:+d}")
    print("\n| tier | family | boards | IMPs to A | errors B−A | top call pairs (A→B) |\n|---|---|---|---|---|---|")
    for r in out["families"]:
        if r["boards"] >= a.min_boards:
            pairs = ", ".join(f"{p} {n}" for p, n in r["pairs"])
            print(f"| {r['tier']} | {r['family']} | {r['boards']} | {r['imps']:+d} | {r['err']:+d} | {pairs} |")
    print(f"\nTop {a.top} (family, rule) by IMPs lost:\n")
    print("| tier | family | Rusty's rule | boards | IMPs to A | errors B−A | top call pairs (A→B) |\n"
          "|---|---|---|---|---|---|---|")
    for r in out["family_rules"][:a.top]:
        pairs = ", ".join(f"{p} {n}" for p, n in r["pairs"])
        print(f"| {r['tier']} | {r['family']} | {r['rule']} | {r['boards']} | {r['imps']:+d} | {r['err']:+d} | {pairs} |")


if __name__ == "__main__":
    sys.exit(main())
