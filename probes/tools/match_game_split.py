#!/usr/bin/env python3
"""The boards of a match.py run where Rusty's side (robot A) played a part
score and the other robot's side bid game on the same cards ("game vs part
score", B in game), split by auction family, by the hand that made the
decision, and by the first differing call.

    probes/tools/match_game_split.py RUN [--top 15] [--examples 2]

Writes RUN/game-split.md and RUN/game-split.json. Read-only over the run's
boards.jsonl; no engine calls.

- **Decisive side**: the side that declares at both tables.
- **Family** (the decisive side's auction at Rusty's table):
  - `contested`: the other side made any call but pass;
  - otherwise by the decisive side's opening: `1m opening`, `NT opening`
    (1NT, 2NT), `1M, major raise` (responder's first call raises the
    major, or is 2NT or a jump raise), `1M, responder no raise`;
  - `other`: everything else (2C, preempts).
- **Decider**: if the final part score's meaning invites (`invit` in its
  meaning), the partner who passed it; otherwise the hand that bid it.
  Opener is the decisive side's first bidder.
- **Class**, per board. match.py's "game vs part score" kind already
  requires the same declaring side and the same strain at both tables
  (another strain is the "strain" kind), so every board here found BEN's
  strain and "missed fit/strain" cannot occur. The class says where the
  part score was decided:
  - `threshold`: uncontested, Rusty stopped below game in the strain;
  - `competitive, we opened`: they bid over the decisive side's opening;
  - `competitive, they opened`: the decisive side was the defending side
    (overcall, advance, balancing) or they preempted first.
  A group takes its boards' majority class.
"""

import argparse
import json
import os
import statistics
from collections import Counter, defaultdict

SEATS = "NESW"
GAME = {"N": 3, "S": 4, "H": 4, "D": 5, "C": 5}
HCP = {"A": 4, "K": 3, "Q": 2, "J": 1}


def hands_of(deal):
    first, rest = deal.split(":", 1)
    start = SEATS.index(first.strip().upper())
    return {SEATS[(start + k) % 4]: h for k, h in enumerate(rest.split())}


def hcp(hand):
    return sum(HCP.get(c, 0) for c in hand.replace(".", ""))


def side_of(seat):
    return "NS" if seat in "NS" else "EW"


def is_game(c):
    return bool(c) and c[0] >= GAME[c[1]]


def rule_of(m):
    r = (m or {}).get("rule")
    if not r:
        return "(no rule)"
    module, _, where = r.partition(" ")
    return f"{module}:{where.rsplit(':', 1)[-1]}" if where else module


def is_bid(c):
    return bool(c) and c[0].isdigit()


def family(calls, dealer, dside):
    seat = lambda i: SEATS[(dealer + i) % 4]  # noqa: E731
    if any(c != "Pass" and side_of(seat(i)) != dside for i, c in enumerate(calls)):
        return "contested"
    ours = [(i, c) for i, c in enumerate(calls) if is_bid(c) and side_of(seat(i)) == dside]
    if not ours:
        return "other"
    oi, oc = ours[0]
    if oc in ("1C", "1D"):
        return "1m opening"
    if oc in ("1N", "2N"):
        return "NT opening"
    if oc in ("1H", "1S"):
        opener = seat(oi)
        resp = next((c for i, c in enumerate(calls) if i > oi and seat(i) != opener
                     and side_of(seat(i)) == dside), None)
        if resp and (resp[1:] == oc[1] or resp == "2N"):
            return "1M, major raise"
        return "1M, responder no raise"
    return "other"


def analyse(run):
    boards = [json.loads(l) for l in open(os.path.join(run, "boards.jsonl")) if l.strip()]
    rows = []
    for b in boards:
        if b["kind"] != "game":
            continue
        t1, t2 = b["tables"]
        c1, c2 = t1["c"], t2["c"]
        dside = side_of(c1[3])
        a_t, b_t = (t1, t2) if (t1["ns"] == "A") == (dside == "NS") else (t2, t1)
        ca, cb = a_t["c"], b_t["c"]
        if is_game(ca) or not is_game(cb):
            continue  # keep: Rusty part score, BEN game
        dealer = SEATS.index(b["dealer"])
        hands = hands_of(b["deal"])
        pair = [s for s in SEATS if side_of(s) == dside]
        lens = [sum(len(hands[s].split(".")[k]) for s in pair) for k in range(4)]
        fit_len = max(lens)
        fit_suit = "SHDC"[lens.index(fit_len)]
        calls, meta = a_t["calls"], a_t["meta"]
        # Final part score and its bidder.
        last_i = max(i for i, c in enumerate(calls) if is_bid(c))
        bidder = SEATS[(dealer + last_i) % 4]
        first_bid = next(i for i, c in enumerate(calls) if is_bid(c) and side_of(SEATS[(dealer + i) % 4]) == dside)
        opener = SEATS[(dealer + first_bid) % 4]
        final_meaning = (meta[last_i].get("expl") or "")
        if "invit" in final_meaning.lower():
            decider = SEATS[(SEATS.index(bidder) + 2) % 4]
            how = "passed an invitation"
        else:
            decider = bidder
            how = "bid the final part score"
        role = "opener" if decider == opener else "responder"
        fd = b["first_diff"] or {}
        fi = fd.get("index")
        fd_seat_ns = fd.get("seat") in ("N", "S")
        ra = next((t for t in b["tables"] if (t["ns"] == "A") == fd_seat_ns), None)
        rb = next((t for t in b["tables"] if t is not ra), None)
        fam = family(calls, dealer, dside)
        same = ca[1] == cb[1]
        if not same:
            cls = "missed fit/strain"
        elif fam != "contested":
            cls = "threshold"
        else:
            first_any = next(i for i, c in enumerate(calls) if is_bid(c))
            we_opened = side_of(SEATS[(dealer + first_any) % 4]) == dside
            cls = "competitive, we opened" if we_opened else "competitive, they opened"
        rows.append({
            "board": b["board"], "deal": b["deal"], "dealer": b["dealer"], "vul": b["vul"],
            **({"rpdd_index": b["rpdd_index"]} if "rpdd_index" in b else {}),
            "side": dside, "imps_rusty": b["imps_a"], "family": fam,
            "decider": {"seat": decider, "role": role, "how": how},
            "rusty": {"contract": a_t["contract"], "auction": calls, "tricks": a_t["tricks"]},
            "ben": {"contract": b_t["contract"], "auction": b_t["calls"], "tricks": b_t["tricks"],
                    "makes": b_t["tricks"] >= cb[0] + 6},
            "same_strain": same, "class": cls,
            "hcp": sum(hcp(hands[s]) for s in pair), "fit": [fit_len, fit_suit],
            "first_diff": None if fi is None else {
                "call_number": fi + 1, "seat": fd["seat"], "auction": fd["auction"],
                "by": "decisive side" if side_of(fd["seat"]) == dside else "other side",
                "rusty": {"call": fd["calls"].get("A"), "rule": rule_of(ra["meta"][fi]),
                          "meaning": ra["meta"][fi].get("expl")},
                "ben": {"call": fd["calls"].get("B"),
                        "explanation": rb["meta"][fi].get("expl") if fi < len(rb["meta"]) else None}},
        })
    return rows


def summary(rs):
    h = [r["hcp"] for r in rs]
    return {"boards": len(rs), "imps": sum(r["imps_rusty"] for r in rs),
            "ben_makes_pct": round(100 * sum(r["ben"]["makes"] for r in rs) / max(1, len(rs)), 1),
            "hcp_mean": round(statistics.mean(h), 1) if h else None,
            "hcp_median": statistics.median(h) if h else None,
            "fit": dict(sorted(Counter(r["fit"][0] for r in rs).items())),
            "same_strain_pct": round(100 * sum(r["same_strain"] for r in rs) / max(1, len(rs)), 1),
            "classes": dict(Counter(r["class"] for r in rs))}


def fmt_auction(calls, dealer):
    return f"({dealer}) " + " ".join(calls)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("run")
    ap.add_argument("--top", type=int, default=15)
    ap.add_argument("--examples", type=int, default=2)
    a = ap.parse_args()
    rows = analyse(a.run)
    fams = defaultdict(list)
    groups = defaultdict(list)
    deciders = defaultdict(list)
    for r in rows:
        fams[r["family"]].append(r)
        deciders[f"{r['decider']['role']}, {r['decider']['how']}"].append(r)
        fdr = r["first_diff"]["rusty"]["rule"] if r["first_diff"] else "(none)"
        by = r["first_diff"]["by"] if r["first_diff"] else "-"
        groups[(r["family"], by, fdr)].append(r)
    total = summary(rows)
    by_side = defaultdict(list)
    for r in rows:
        by_side[r["first_diff"]["by"] if r["first_diff"] else "-"].append(r)
    side_s = {k: summary(v) for k, v in by_side.items()}
    fam_s = {k: summary(v) for k, v in sorted(fams.items(), key=lambda kv: sum(x["imps_rusty"] for x in kv[1]))}
    dec_s = {k: summary(v) for k, v in sorted(deciders.items(), key=lambda kv: sum(x["imps_rusty"] for x in kv[1]))}
    grp = sorted(groups.items(), key=lambda kv: sum(x["imps_rusty"] for x in kv[1]))[:a.top]
    grp_s = []
    for (fam, by, rule), rs in grp:
        s = summary(rs)
        s.update(family=fam, by=by, rule=rule, cls=Counter(r["class"] for r in rs).most_common(1)[0][0],
                 pairs=Counter(f"{r['first_diff']['rusty']['call']}→{r['first_diff']['ben']['call']}"
                               for r in rs if r["first_diff"]).most_common(3),
                 examples=[r["board"] for r in sorted(rs, key=lambda r: r["imps_rusty"])[:a.examples]])
        grp_s.append(s)
    out = {"run": os.path.basename(a.run.rstrip("/")), "total": total, "families": fam_s, "deciders": dec_s,
           "first_diff_by": side_s,
           "groups": grp_s, "boards": rows}
    with open(os.path.join(a.run, "game-split.json"), "w") as f:
        json.dump(out, f, indent=1)

    by_board = {r["board"]: r for r in rows}
    L = [f"# Rusty part score, BEN game: {out['run']}", "",
         f"{total['boards']} boards, {total['imps']:+d} IMPs to Rusty. BEN's game makes at DD on "
         f"{total['ben_makes_pct']}%; combined HCP of the decisive side mean {total['hcp_mean']}, median "
         f"{total['hcp_median']}; same strain on {total['same_strain_pct']}%; classes {total['classes']}.",
         "", "Made by `probes/tools/match_game_split.py` (its docstring defines family, decider and class).", "",
         "## By family", "",
         "| family | boards | IMPs | BEN makes | HCP mean / median | same strain | longest fit (boards) | classes |",
         "|---|---|---|---|---|---|---|---|"]
    for k, s in fam_s.items():
        L.append(f"| {k} | {s['boards']} | {s['imps']:+d} | {s['ben_makes_pct']}% | {s['hcp_mean']} / {s['hcp_median']} "
                 f"| {s['same_strain_pct']}% | {', '.join(f'{n}: {c}' for n, c in s['fit'].items())} | "
                 f"{', '.join(f'{c} {n}' for c, n in s['classes'].items())} |")
    L += ["", "## Who made the first differing call", "",
          "The first differing call is made by the decisive side, or by its opponents (an opening or overcall "
          "one robot makes and the other does not, which changes the auction the decisive side then bids in).", "",
          "| first difference by | boards | IMPs | BEN makes | HCP mean / median |", "|---|---|---|---|---|"]
    for k, s in sorted(side_s.items(), key=lambda kv: kv[1]["imps"]):
        L.append(f"| {k} | {s['boards']} | {s['imps']:+d} | {s['ben_makes_pct']}% | {s['hcp_mean']} / {s['hcp_median']} |")
    L += ["", "## By the hand that decided (at Rusty's table)", "",
          "| decider | boards | IMPs | BEN makes | HCP mean / median | same strain |", "|---|---|---|---|---|---|"]
    for k, s in dec_s.items():
        L.append(f"| {k} | {s['boards']} | {s['imps']:+d} | {s['ben_makes_pct']}% | {s['hcp_mean']} / {s['hcp_median']} "
                 f"| {s['same_strain_pct']}% |")
    L += ["", f"## Top {a.top} groups (family, Rusty's rule at the first differing call), by IMPs", "",
          "| family | first difference by | rule | class | boards | IMPs | BEN makes | HCP mean / median | longest fit | calls (Rusty→BEN) |",
          "|---|---|---|---|---|---|---|---|---|---|"]
    for s in grp_s:
        L.append(f"| {s['family']} | {s['by']} | {s['rule']} | {s['cls']} | {s['boards']} | {s['imps']:+d} | {s['ben_makes_pct']}% | "
                 f"{s['hcp_mean']} / {s['hcp_median']} | {', '.join(f'{n}: {c}' for n, c in s['fit'].items())} | "
                 f"{', '.join(f'{p} {n}' for p, n in s['pairs'])} |")
    L += ["", "## Examples", ""]
    for s in grp_s:
        L.append(f"### {s['family']}, first difference by the {s['by']}, {s['rule']} ({s['cls']}, {s['boards']} boards, {s['imps']:+d})")
        L.append("")
        for bn in s["examples"]:
            r = by_board[bn]
            fd = r["first_diff"]
            L.append(f"- **Board {bn}** ({r['dealer']} deals, vul {r['vul']}{', rpdd ' + str(r['rpdd_index']) if 'rpdd_index' in r else ''}), "
                     f"{r['imps_rusty']:+d} IMPs. Deal `{r['deal']}`.")
            L.append(f"  Decisive side {r['side']}: {r['hcp']} HCP, longest fit {r['fit'][0]} {r['fit'][1]}.")
            L.append(f"  Rusty's table: `{fmt_auction(r['rusty']['auction'], r['dealer'])}` → {r['rusty']['contract']}, "
                     f"{r['rusty']['tricks']} tricks.")
            L.append(f"  BEN's table: `{fmt_auction(r['ben']['auction'], r['dealer'])}` → {r['ben']['contract']}, "
                     f"{r['ben']['tricks']} tricks ({'makes' if r['ben']['makes'] else 'fails'}).")
            if fd:
                L.append(f"  First difference, call {fd['call_number']} by {fd['seat']} after "
                         f"`{' '.join(fd['auction']) or '(opening)'}`: Rusty {fd['rusty']['call']} "
                         f"({fd['rusty']['rule']}, \"{fd['rusty']['meaning']}\"), BEN {fd['ben']['call']} "
                         f"(\"{(fd['ben']['explanation'] or '').strip()}\").")
            L.append(f"  Decider at Rusty's table: {r['decider']['role']} ({r['decider']['seat']}), {r['decider']['how']}.")
        L.append("")
    with open(os.path.join(a.run, "game-split.md"), "w") as f:
        f.write("\n".join(L) + "\n")
    print("\n".join(L[:60]))


if __name__ == "__main__":
    main()
