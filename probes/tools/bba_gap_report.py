#!/usr/bin/env python3
"""Group the output of bba_gap.py and of match runs (A Rusty, B BBA) into gap tables.

    probes/tools/bba_gap_report.py --scan DIR [--match RUN=label ...] [--top 30] --out gaps.md

- Reading groups: per (role, auction pattern incl. the call) the classes of
  `reading.jsonl` (agrees, narrower, wider, shifted, contradicts, no rule),
  ranked by the calls that are not "agrees".
- Coverage groups: per (role, auction before the call, BBA's call, ours) of
  `calls.jsonl`, the positions where our call with BBA's hand differs.
- Match groups: first differing calls of each match run, per (role, auction
  before, A's call, B's call), with the IMPs: the boards' IMPs to A, and the
  deciding seat's contract error B minus A (positive: A's call was closer).
"""

import argparse
import json
import os
import sys
from collections import Counter, defaultdict

PREC = {"1C", "1D", "2C", "2D"}


def jl(path):
    with open(path) as f:
        return [json.loads(x) for x in f if x.strip()]


def pat(calls):
    return "-".join(c for c in calls if c != "Pass") or "(opening)"


def role(calls, i):
    first = next((k for k, c in enumerate(calls) if c != "Pass"), None)
    if first is None or i < first:
        return "opener#1" if i == first else "before the opening"
    r = (i - first) % 4
    nth = sum(1 for k in range(first, i) if (k - first) % 4 == r and calls[k] != "Pass")
    return ["opener", "left-hand opp", "responder", "right-hand opp"][r] + f"#{min(nth + 1, 3)}"


def precision(calls):
    first = next((c for c in calls if c != "Pass"), None)
    return first in PREC


def reading_groups(rows):
    g = defaultdict(lambda: {"n": 0, "cls": Counter(), "dims": Counter(), "ex": None, "prec": False, "rules": Counter()})
    for r in rows:
        k = (r["role"], r["pattern"])
        d = g[k]
        d["n"] += 1
        d["cls"][r["class"]] += 1
        d["prec"] = r["prec"]
        if r["our_rule"]:
            d["rules"][r["our_rule"]] += 1
        if r["class"] != "agrees":
            for dim, v in r["dims"].items():
                if v["rel"] not in ("agrees",):
                    d["dims"][f'{dim}:{v["rel"]}'] += 1
            sev = {"contradicts": 3, "no rule": 3, "shifted": 2}.get(r["class"], 1)
            if d["ex"] is None or sev > d["ex"][0]:
                d["ex"] = (sev, r)
    return g


def cls_line(c):
    return ", ".join(f"{k} {v}" for k, v in sorted(c.items(), key=lambda kv: -kv[1]))


def match_groups(path):
    g = defaultdict(lambda: {"n": 0, "imps": 0, "err": 0, "ex": None, "prec": False})
    boards = jl(os.path.join(path, "boards.jsonl"))
    for b in boards:
        fd = b.get("first_diff")
        if not fd:
            continue
        auc = fd["auction"]
        k = (role(auc + ["?"], len(auc)), pat(auc), fd["calls"]["A"], fd["calls"]["B"])
        d = g[k]
        d["n"] += 1
        d["imps"] += b["imps_a"]
        d["err"] += fd["contract_err"]["B"] - fd["contract_err"]["A"]
        d["prec"] = precision(auc + [fd["calls"]["A"]]) or precision(auc + [fd["calls"]["B"]])
        if d["ex"] is None or abs(b["imps_a"]) > abs(d["ex"]["imps_a"]):
            d["ex"] = b
    return g, boards


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--scan", required=True)
    ap.add_argument("--match", nargs="*", default=[], help="RUN=label")
    ap.add_argument("--top", type=int, default=30)
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    L = []
    rows = jl(os.path.join(a.scan, "reading.jsonl"))
    tot = Counter(r["class"] for r in rows)
    L += ["# Auto-generated gap tables", "", f"## Reading: {len(rows)} calls of BBA's SMP auctions on our SMP card", "",
          "classes: " + cls_line(tot), ""]
    ptot = Counter(r["class"] for r in rows if r["prec"])
    gtot = Counter(r["class"] for r in rows if not r["prec"])
    L += [f"Precision sequences (1C/1D/2C/2D opened): {sum(ptot.values())} calls: {cls_line(ptot)}",
          f"Other: {sum(gtot.values())} calls: {cls_line(gtot)}", ""]
    g = reading_groups(rows)
    W = {"contradicts": 4, "no rule": 3, "shifted": 2, "wider": 1, "narrower": 0.2}
    ranked = sorted(g.items(), key=lambda kv: -sum(W.get(c, 0) * n for c, n in kv[1]["cls"].items()))
    L += ["ranked by severity: contradicts 4, no rule 3, shifted 2, wider (we show less than BBA) 1, narrower (we show more) 0.2 per call", ""]
    L += ["| role | pattern | prec | calls | classes | dims | example (board, our means / BBA's) |", "|---|---|---|---|---|---|---|"]
    for (rl, pt), d in ranked[: a.top]:
        ex = ""
        if d["ex"]:
            r = d["ex"][1]
            ex = f'b{r["board"]} {r["prefix"] or "-"} **{r["call"]}**: ours "{r["our_means"][:60]}" / BBA "{r["bba_means"][:80]}"'
        dims = ", ".join(f"{k} {v}" for k, v in d["dims"].most_common(3))
        L.append(f'| {rl} | {pt} | {"Y" if d["prec"] else ""} | {d["n"]} | {cls_line(d["cls"])} | {dims} | {ex} |')
    L.append("")
    calls = jl(os.path.join(a.scan, "calls.jsonl"))
    diff = [c for c in calls if not c["same"]]
    L += [f"## Coverage: our call with BBA's hand against BBA's: {len(diff)} of {len(calls)} positions differ "
          f"({100 * len(diff) / max(1, len(calls)):.1f}%)", ""]
    pc = [c for c in calls if c["prec"]]
    pd_ = [c for c in pc if not c["same"]]
    L += [f"Precision sequences: {len(pd_)} of {len(pc)} differ ({100 * len(pd_) / max(1, len(pc)):.1f}%); "
          f"other: {len(diff) - len(pd_)} of {len(calls) - len(pc)}", ""]
    cg = defaultdict(lambda: {"n": 0, "ex": None, "prec": False, "rule": Counter()})
    for c in diff:
        k = (c["role"], c["pattern"], c["bba"], c["ours"])
        d = cg[k]
        d["n"] += 1
        d["prec"] = c["prec"]
        d["rule"][f'{c["rule"]}:{c["line"]}'] += 1
        d["ex"] = d["ex"] or c
    L += ["| role | auction before | BBA | ours | prec | n | our rule | example hand (BBA's meaning) |", "|---|---|---|---|---|---|---|---|"]
    for (rl, pt, bc, oc), d in sorted(cg.items(), key=lambda kv: -kv[1]["n"])[: a.top]:
        e = d["ex"]
        L.append(f'| {rl} | {pt} | {bc} | {oc} | {"Y" if d["prec"] else ""} | {d["n"]} | {d["rule"].most_common(1)[0][0]} '
                 f'| b{e["board"]} {e["hand"]} ({e["bba_means"][:70]}) |')
    L.append("")
    tot_dp, dif_dp = Counter(), defaultdict(Counter)
    for c in calls:
        tot_dp[(c["role"], c["pattern"])] += 1
        if not c["same"]:
            dif_dp[(c["role"], c["pattern"])][f'{c["bba"]}/{c["ours"]}'] += 1
    L += ["### Coverage by decision point (the auction before; BBA/ours)", "",
          "| role | auction before | prec | positions | differ | rate | main differences (BBA/ours) |", "|---|---|---|---|---|---|---|"]
    for k, dc in sorted(dif_dp.items(), key=lambda kv: -sum(kv[1].values()))[: a.top]:
        n, d = tot_dp[k], sum(dc.values())
        pr = any(c["prec"] for c in calls if (c["role"], c["pattern"]) == k) if False else k[1][:2] in ("1C", "1D", "2C", "2D") or k[1].startswith(("Pass-1C", "Pass-1D"))
        L.append(f"| {k[0]} | {k[1]} | {'Y' if pr else ''} | {n} | {d} | {100 * d / n:.0f}% | "
                 + ", ".join(f"{x} {v}" for x, v in dc.most_common(4)) + " |")
    L.append("")
    for spec in a.match:
        run, _, label = spec.partition("=")
        mg, boards = match_groups(run)
        nd = sum(1 for b in boards if b.get("first_diff"))
        L += [f"## Match {label or run}: {len(boards)} boards, {nd} with a differing call", "",
              "ranked by IMPs Rusty lost at the first differing call (deciding seat's contract error, ours minus BBA's); "
              "`board IMPs` is the boards' IMPs to Rusty", "",
              "| role | auction before | Rusty | BBA | prec | boards | lost at the call | board IMPs | example |", "|---|---|---|---|---|---|---|---|---|"]
        for (rl, pt, ca, cb), d in sorted(mg.items(), key=lambda kv: kv[1]["err"])[: a.top]:
            e = d["ex"]
            L.append(f'| {rl} | {pt} | {ca} | {cb} | {"Y" if d["prec"] else ""} | {d["n"]} | {-d["err"]:+.1f} | {d["imps"]:+.0f} '
                     f'| b{e["board"]} {e["deal"]} |')
        L.append("")
        dp = defaultdict(lambda: {"n": 0, "err": 0.0, "imps": 0.0, "calls": Counter()})
        for (rl, pt, ca, cb), d in mg.items():
            x = dp[(rl, pt)]
            x["n"] += d["n"]
            x["err"] += d["err"]
            x["imps"] += d["imps"]
            x["calls"][f"{ca}/{cb}"] += d["n"]
        L += [f"### Match {label or run}: by decision point (the auction before, any call)", "",
              "| role | auction before | boards | lost at the call | board IMPs | main differences (Rusty/BBA) |", "|---|---|---|---|---|---|"]
        for (rl, pt), x in sorted(dp.items(), key=lambda kv: kv[1]["err"])[: a.top]:
            L.append(f'| {rl} | {pt} | {x["n"]} | {-x["err"]:+.1f} | {x["imps"]:+.0f} | '
                     + ", ".join(f"{k} {v}" for k, v in x["calls"].most_common(4)) + " |")
        L.append("")
    open(a.out, "w").write("\n".join(L) + "\n")
    print(f"wrote {a.out}", file=sys.stderr)


if __name__ == "__main__":
    main()
