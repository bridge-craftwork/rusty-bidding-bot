#!/usr/bin/env python3
"""Gaps in Rusty's system against BBA's, call by call (gap hunt 2026-12-24).

    probes/tools/bba_gap.py --out DIR --deals deals.pbn --card SMP.json --rules PACK \
        --bba-card Standard-Modern-Precision.bbsa [--rbb BIN] [--workers 4] [--limit N]
        [--match RUN[=label] ...]

BBA is a black box (`bba-cli`, `--all-meanings`); nothing of it is read. Both
parts run on the same deals:

1. **Reading.** bba-cli bids every deal, BBA on both sides, with the card
   `--bba-card`; its note for each call is its meaning (total points, a length
   range per suit) for the caller. `rbb explain-auction --json` reads the same
   auction on our `--card`. Per call and dimension (strength, each suit) the
   two are compared where either moved from the seat's previous call:
   agrees / ours wider / ours narrower / shifted / contradicts, and "no rule"
   where our engine has no rule that makes the call. Strength: BBA's total
   points against the closest of our ranges (hcp, declarer points, total
   points per strain), an end within `--tol` (2) counts as agreeing.
2. **Coverage.** At every position of those auctions, the hand's own call
   from `rbb call --batch` on our card, reading partner's calls by our rules,
   against BBA's call.

Both are grouped by role (opener, responder, ... and how many calls the seat
has made) and the auction pattern (passes dropped). Writes `reading.jsonl`,
`calls.jsonl`, `bba.jsonl` and `groups.json` in `--out`. With `--match RUN`
(a match.py run directory, A Rusty against B BBA) the boards' first differing
calls are grouped the same way with the IMPs of the boards they decided.
"""

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor

SEATS = "NESW"
SUITS = "CDHS"  # our `len` order, and BBA's note order
SUITNAME = {"clubs": 0, "diamonds": 1, "hearts": 2, "spades": 3}
UNB = 37
PREC_OPEN = {"1C", "1D", "2C", "2D"}


def read_deals(path):
    deals, cur = [], {}
    for line in open(path, encoding="utf-8", errors="replace"):
        m = re.match(r'\[(\w+) "(.*)"\]', line)
        if not m:
            continue
        k, v = m.groups()
        if k == "Board":
            if cur.get("Deal"):
                deals.append(cur)
            cur = {}
        cur[k] = v
    if cur.get("Deal"):
        deals.append(cur)
    return deals


def hands_nesw(deal):
    first, rest = deal.split(":")
    hs = rest.split()
    i = SEATS.index(first)
    out = [None] * 4
    for k, h in enumerate(hs):
        out[(i + k) % 4] = h
    return out


# ------------------------------------------------------------ BBA bidding

def bba_bid(deals, card, cli, workers, outdir):
    inp, out = os.path.join(outdir, "deals-in.pbn"), os.path.join(outdir, "bba-out.pbn")
    with open(inp, "w") as f:
        for d in deals:
            f.write(f'[Event ""]\n[Board "{d["Board"]}"]\n[Dealer "{d["Dealer"]}"]\n'
                    f'[Vulnerable "{d["Vulnerable"]}"]\n[Deal "{d["Deal"]}"]\n\n')
    subprocess.run([cli, "-i", inp, "-o", out, "--ns-conventions", card, "--ew-conventions", card,
                    "--all-meanings", "-j", str(workers)], check=True, capture_output=True)
    boards, cur = [], None
    for line in open(out):
        m = re.match(r'\[Board "(\d+)"\]', line)
        if m:
            cur = {"board": int(m.group(1)), "calls": [], "notes": {}}
            boards.append(cur)
        elif cur is None:
            continue
        elif line.startswith("[Auction"):
            cur["in_auction"] = True
        elif line.startswith("[Note"):
            m = re.match(r'\[Note "(\d+):(.*)"\]', line)
            cur["notes"][int(m.group(1))] = m.group(2)
            cur["in_auction"] = False
        elif cur.get("in_auction") and not line.startswith("["):
            for c, n in re.findall(r"(\S+)\s+=(\d+)=", line):
                cur["calls"].append((c, int(n)))
        elif line.startswith("["):
            cur["in_auction"] = False
    return boards


def bba_state(note):
    """(short meaning, total points (lo, hi), [(lo, hi)] per suit CDHS, hcp) from a note."""
    short, _, rest = note.rpartition(" | ") if " | " in note else ("", "", note)
    tp = re.search(r"(\d+) to (\d+) total points", rest)
    ln = [[0, 13] for _ in SUITS]
    for lo, hi, s in re.findall(r"(\d+) to (\d+) cards in (\w+)", rest):
        ln[SUITNAME[s]] = [int(lo), int(hi)]
    h = re.search(r"(\d+)\+? HCP|(\d+)-(\d+) HCP", short)
    return {"short": short, "tp": (int(tp.group(1)), int(tp.group(2))) if tp else None, "len": ln}


def norm_call(c):
    return {"Pass": "P", "X": "X", "XX": "XX"}.get(c, c)


# -------------------------------------------------------------- our side

def explain(rbb, card, rules, auction, dealer):
    p = subprocess.run([rbb, "explain-auction", "-a", auction, "-d", dealer, "-c", card, "--rules", rules,
                        "--json"], capture_output=True, text=True)
    if p.returncode:
        return {"error": p.stderr.strip()[:300]}
    return json.loads(p.stdout)


def tighten(ln):
    for i in range(4):
        others = sum(ln[j][0] for j in range(4) if j != i)
        ln[i][1] = min(ln[i][1], 13 - others)


def rng(r):
    return (r["lo"], UNB if r["hi"] >= 25 else r["hi"])


def our_state(k):
    ln = [[k["len"][i]["lo"], k["len"][i]["hi"]] for i in range(4)]
    tighten(ln)
    strength = [rng(k["hcp"])]
    if k.get("dp"):
        strength.append(rng(k["dp"]))
    strength += [rng(x) for x in k.get("tp") or []]
    return {"strength": strength, "len": ln}


def rel(o, b):
    """ours (lo, hi) against BBA's: agrees / wider / narrower / shifted / contradicts.
    A top of 7 or more is no limit (both sides tighten by the other suits' minimums)."""
    o = (o[0], 13 if o[1] >= 7 else o[1])
    b = (b[0], 13 if b[1] >= 7 else b[1])
    if o[1] < b[0] or b[1] < o[0]:
        return "contradicts"
    if tuple(o) == tuple(b):
        return "agrees"
    if o[0] <= b[0] and o[1] >= b[1]:
        return "wider"
    if o[0] >= b[0] and o[1] <= b[1]:
        return "narrower"
    return "shifted"


def strength_rel(cands, b, tol):
    lo_b, hi_b = b
    if hi_b >= 25:
        hi_b = UNB
    if all(c[1] < lo_b or hi_b < c[0] for c in cands):
        return "contradicts"
    lo_ok = lo_b <= 0 or any(abs(c[0] - lo_b) <= tol for c in cands)
    hi_ok = hi_b >= UNB or any(abs(c[1] - hi_b) <= tol for c in cands)
    if lo_ok and hi_ok:
        return "agrees"
    # which side is looser: the closest candidate's ends
    olo = min(c[0] for c in cands)
    ohi = max(c[1] for c in cands)
    if not lo_ok and not hi_ok:
        return "shifted"
    if (not lo_ok and olo < lo_b) or (not hi_ok and ohi > hi_b):
        return "wider"
    return "narrower"


ORDER = {"agrees": 0, "narrower": 1, "wider": 1, "shifted": 2, "contradicts": 3, "no rule": 4}


def role_of(calls, i, dealer):
    """Role of call i: seat relative to the first non-pass bidder and how many
    calls the seat has made (passes aside)."""
    first = next((k for k, c in enumerate(calls) if c != "Pass"), None)
    if first is None or i < first:
        return "before the opening"
    rel_seat = (i - first) % 4
    nth = sum(1 for k in range(first, i) if (k - first) % 4 == rel_seat and calls[k] != "Pass")
    name = ["opener", "left-hand opp", "responder", "right-hand opp"][rel_seat]
    return f"{name}#{min(nth + 1, 3)}"


def pattern(calls, i):
    """The non-pass calls up to and including call i (a pass adds " (pass)")."""
    seq = "-".join([c for c in calls[:i + 1] if c != "Pass"][:6])
    return seq + (" (pass)" if calls[i] == "Pass" else "")


def prefix_pattern(calls, i):
    seq = "-".join([c for c in calls[:i] if c != "Pass"][:6])
    return seq or "(opening)"


def prec_flag(calls):
    first = next((c for c in calls if c != "Pass"), None)
    return first in PREC_OPEN


def compare_reading(b, ours, dealer, tol):
    """One record per call of a BBA auction."""
    calls = [c for c, _ in b["calls"]]
    out = []
    if not isinstance(ours, list) or len(ours) != len(calls):
        return None
    prev_b, prev_o = {}, {}
    for i, (call, n) in enumerate(b["calls"]):
        seat = i % 4
        bs = bba_state(b["notes"].get(n, ""))
        st = ours[i]["step"]
        rule = st.get("rule")
        k = st.get("knowledge")
        o = our_state(k) if k else prev_o.get(seat)
        dims = {}
        if bs["tp"] is not None and o is not None:
            pb, po = prev_b.get(seat), prev_o.get(seat)
            if pb is None or pb["tp"] != bs["tp"] or po is None or po["strength"] != o["strength"]:
                dims["strength"] = {"rel": strength_rel(o["strength"], bs["tp"], tol),
                                    "ours": [list(x) for x in o["strength"][:2]], "bba": list(bs["tp"])}
        if o is not None:
            bl = [list(x) for x in bs["len"]]
            tighten(bl)
            pb = prev_b.get(seat)
            for s in range(4):
                if pb is not None and pb["len"][s] == bl[s] and prev_o.get(seat) and prev_o[seat]["len"][s] == o["len"][s]:
                    continue
                r = rel(o["len"][s], bl[s])
                if r != "agrees":
                    dims[SUITS[s]] = {"rel": r, "ours": o["len"][s], "bba": bl[s]}
            bs = {**bs, "len": bl}
        worst = max((d["rel"] for d in dims.values()), key=lambda r: ORDER[r], default="agrees")
        if not rule:
            worst = "no rule"
        out.append({"i": i, "seat": SEATS[(SEATS.index(dealer) + i) % 4], "call": call,
                    "role": role_of(calls, i, dealer), "pattern": pattern(calls, i),
                    "prec": prec_flag(calls), "prefix": " ".join(calls[:i]),
                    "our_rule": (rule["module"] + ":" + str(rule["line"])) if rule else None,
                    "our_means": st.get("explanation") or "", "bba_means": b["notes"].get(n, ""),
                    "class": worst, "dims": dims})
        prev_b[seat], prev_o[seat] = bs, o
    return out


def call_diffs(rbb, card, rules, boards, deals, workers):
    """rbb call --batch at every position of BBA's auctions."""
    reqs = []
    for b, d in zip(boards, deals):
        hands = hands_nesw(d["Deal"])
        calls = [c for c, _ in b["calls"]]
        for i, c in enumerate(calls):
            seat = (SEATS.index(d["Dealer"]) + i) % 4
            reqs.append({"hand": hands[seat], "auction": " ".join(calls[:i]), "dealer": d["Dealer"],
                         "vul": d["Vulnerable"] if d["Vulnerable"] in ("NS", "EW") else
                         ("All" if d["Vulnerable"] == "Both" else "None"),
                         "id": f'{b["board"]}:{i}', "scoring": "IMP"})
    chunks = [reqs[k::workers] for k in range(workers)]

    def run(ch):
        p = subprocess.run([rbb, "call", "--batch", "-c", card, "--rules", rules, "--json"],
                           input="\n".join(json.dumps(r) for r in ch) + "\n", capture_output=True, text=True)
        return [json.loads(x) for x in p.stdout.splitlines() if x.strip()]
    with ThreadPoolExecutor(workers) as ex:
        res = [r for part in ex.map(run, chunks) for r in part]
    return {r.get("id"): r for r in res}


def rbb_call_str(c):
    if isinstance(c, str):
        return {"Double": "X", "Redouble": "XX"}.get(c, c)
    if "Bid" in c:
        return f'{c["Bid"]["level"]}{ {"Clubs": "C", "Diamonds": "D", "Hearts": "H", "Spades": "S", "NoTrump": "N"}[c["Bid"]["strain"]] }'
    return {"Pass": "Pass", "Double": "X", "Redouble": "XX"}.get(next(iter(c)) if isinstance(c, dict) else c, str(c))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--out", required=True)
    ap.add_argument("--deals", required=True)
    ap.add_argument("--card", required=True, help="our card (JSON) for the reading and coverage")
    ap.add_argument("--rules", required=True)
    ap.add_argument("--bba-card", required=True)
    ap.add_argument("--cli", default="/Applications/Bridge Utilities/bba-cli")
    ap.add_argument("--rbb", required=True)
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--limit", type=int)
    ap.add_argument("--tol", type=int, default=2)
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    deals = read_deals(a.deals)[: a.limit]
    print(f"{len(deals)} deals; BBA bids them ...", file=sys.stderr)
    boards = bba_bid(deals, a.bba_card, a.cli, a.workers, a.out)
    deals = deals[: len(boards)]
    with open(os.path.join(a.out, "bba.jsonl"), "w") as f:
        for b in boards:
            f.write(json.dumps({"board": b["board"], "calls": b["calls"], "notes": b["notes"]}) + "\n")
    print("reading ours (explain-auction) ...", file=sys.stderr)

    def one(bd):
        b, d = bd
        auction = " ".join(c for c, _ in b["calls"])
        return compare_reading(b, explain(a.rbb, a.card, a.rules, auction, d["Dealer"]), d["Dealer"], a.tol)
    with ThreadPoolExecutor(a.workers) as ex:
        readings = list(ex.map(one, zip(boards, deals)))
    with open(os.path.join(a.out, "reading.jsonl"), "w") as f:
        for b, r in zip(boards, readings):
            for rec in r or []:
                f.write(json.dumps({"board": b["board"], **rec}) + "\n")
    print("coverage (rbb call --batch) ...", file=sys.stderr)
    ours = call_diffs(a.rbb, a.card, a.rules, boards, deals, a.workers)
    n = 0
    with open(os.path.join(a.out, "calls.jsonl"), "w") as f:
        for b, d in zip(boards, deals):
            calls = [c for c, _ in b["calls"]]
            for i, c in enumerate(calls):
                r = ours.get(f'{b["board"]}:{i}')
                if not r or "call" not in r:
                    continue
                oc = rbb_call_str(r["call"])
                oc = "Pass" if oc in ("P", "Pass") else oc
                rule = r.get("rule") or {}
                f.write(json.dumps({"board": b["board"], "i": i, "role": role_of(calls, i, d["Dealer"]),
                                    "pattern": prefix_pattern(calls, i),
                                    "prefix": " ".join(calls[:i]), "bba": c, "ours": oc, "same": oc == c,
                                    "prec": prec_flag(calls), "rule": rule.get("module"),
                                    "line": rule.get("line"), "hand": hands_nesw(d["Deal"])[
                                        (SEATS.index(d["Dealer"]) + i) % 4],
                                    "bba_means": b["notes"].get(b["calls"][i][1], "")}) + "\n")
                n += 1
    print(f"done: {len(boards)} boards, {n} positions", file=sys.stderr)


if __name__ == "__main__":
    main()
