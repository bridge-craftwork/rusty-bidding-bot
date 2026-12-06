#!/usr/bin/env python3
"""Offline check of simulation on real late decisions (ROADMAP 5.6 Phase B
step 2 and 2d; docs/TOOLS.md section 4). No engine or rule change.

    probes/tools/sim_offline_check.py collect --out DIR [--s8 RUNDIR] [--random BIDPBN.jsonl --random-pbn PBN]
    probes/tools/sim_offline_check.py sim --out DIR [--per-type 80] [--deals 700] [--stratum TYPE:RULE]
    probes/tools/sim_offline_check.py report --out DIR [--md FILE]

**collect** finds the decision points in two kinds of tables:
- a match.py run directory (`--s8`): Rusty's calls (robot A), with the
  BEN table of the same board beside it (`boards.jsonl`, `dd.jsonl`);
  the knowledge is asked at the run's rules (`--s8-rules`, card
  `--s8-card`) with BEN's explanations as the opponents' meanings;
- Rusty self-play from `rbb bid-pbn --json` (`--random`) on deals whose
  PBN (`--random-pbn`) carries the double-dummy table.

A decision point is a call after which nobody bids again (passes and
doubles only), so each candidate is a final contract and needs no
rollout. Types, by the contract standing before the call (`prev`) and the
deciding side's knowledge (`rbb call --batch --knowledge`):
- **game**: prev is our part score (both of us have bid); pass or game in
  its strain (3NT also over a minor); kept when the range estimate's
  combined points are 21-28;
- **slam**: prev is ours at the 3-level or higher; stop in game (or the
  cheapest legal level of the strain, at most 5) or bid six; combined
  29-36; grands are left out;
- **strain**: 3NT or 4M with both legal and a known 8-card major fit
  (our length plus partner's shown minimum);
- **competitive**: prev is theirs, undoubled, at most the 4-level, and we
  have a known 8-card fit: pass, or our suit at its cheapest level (5 at
  most);
- **double**: prev is theirs, undoubled, 3NT or higher: pass or double;
  kept when our HCP plus partner's shown midpoint is 15 or more.

The call Rusty made must be one of the candidates (else the spot is
dropped). Each record keeps the candidates, today's choice (`rule`), the
range estimate's (`range`: combined points, the fit, a law-of-total-tricks
rule, a defensive trick count), BEN's choice where BEN's table reached the
same auction with the same seat to call (`ben`), every seat's knowledge
row (for the dealer3 conditions), and the deal's double-dummy table and
par.

**sim** draws `--per-type` decisions of each type from each source
(seeded), writes the dealer3 script of each (sim_script.py's conditions,
`shown`: our hand predealt, every other seat from what it has shown; a
seat set falling under 100 deals is rerun on the ranges and marked), and
deals `--deals` hands with `printrpt` of each candidate's double-dummy
tricks, so every sample size is read from one run: the first 20/50/100 for
the method, blocks of the first 200 against the remaining 500 for the
quality curve (2d). It also checks whether the actual hidden hands meet
the conditions. Runs `RBB_CPUS` dealer3 processes of one thread each;
resumable, and run order is round-robin over (source, type). `--stratum
TYPE:RULE` (repeatable) draws only decisions where today's rule chose
that candidate, to fill a rare stratum (strain:0, the rule's 3NT;
double:1, the rule's double).

**report**, per type and source, every figure weighted back to the pool
(each sampled decision stands for its source, type and today's choice):
- each method's choice scored on the actual deal at double dummy, against
  today's rule, by the errors yardstick of the deciding side (CLAUDE.md
  "Judging a change"): contract errors, p-weighted with the fitted default
  model, for the bidding types; doubling errors for the double type. IMPs
  a decision with a 95% interval and even/odd halves (by decision id), the
  raw IMP difference beside it, and an MP figure (the chance the choice
  scores better minus worse, as a two-table top percentage);
- agreement with BEN where it was in the same spot;
- the sampler's acceptance rate and ms a decision (solving, one thread,
  scaled from the run);
- 2d: how often an N-deal sample (N = 10, 20, 50, 100, 200) chooses what
  the 500-deal reference chooses, and the IMPs it loses by the reference's
  own estimate when it doesn't;
- where the gain sits (by today's choice and by the reference's margin),
  and a cost model (ms a strain solved, us a deal generated).

The simulation decides by expected IMPs against the first candidate, each
deal's score p-weighted when our own contract fails undoubled (p from
errors_p's band table); the opponents' contract, when we pass or double,
is scored as it stands.
"""
from __future__ import annotations

import argparse
import collections
import hashlib
import json
import math
import os
import random
import re
import subprocess
import sys
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sim_script as ss  # noqa: E402
import errors_p  # noqa: E402
import brill_report as br  # noqa: E402

SEATS = "NESW"
STRAINS = "CDHSN"            # dd order
SUITS = "SHDC"
LEN_IX = {"C": 0, "D": 1, "H": 2, "S": 3}
GAME_LEVEL = {"N": 3, "S": 4, "H": 4, "D": 5, "C": 5}
TYPES = ["game", "competitive", "double", "strain", "slam"]
NS_SMALL = [10, 20, 50, 100, 200]
N_METHOD = [20, 50, 100]
BLOCK = 200


def seat_at(dealer, i):
    return SEATS[(SEATS.index(dealer) + i) % 4]


def side(s):
    return "NS" if s in "NS" else "EW"


def norm(c):
    c = ss.norm_call(c)
    return c


def bid_of(c):
    m = re.match(r"^([1-7])([CDHSN])$", c)
    return (int(m.group(1)), m.group(2)) if m else None


def rank(level, strain):
    return (level - 1) * 5 + STRAINS.index(strain) + 1


def walk(calls, dealer, k):
    """State before call k: last bid (level, strain, seat), doubled, and the
    first seat of each side to name each strain."""
    last, dbl, first = None, 0, {}
    for i, c in enumerate(calls[:k]):
        s = seat_at(dealer, i)
        b = bid_of(c)
        if b:
            last, dbl = (b[0], b[1], s), 0
            first.setdefault((side(s), b[1]), s)
        elif c == "X":
            dbl = 1
        elif c == "XX":
            dbl = 2
    return last, dbl, first


def hand_dict(deal, seat):
    """'N:s.h.d.c ...' -> {S: 'AKJ', ...} for the seat."""
    first, rest = deal.split(":", 1)
    hands = rest.split()
    i = (SEATS.index(seat) - SEATS.index(first)) % 4
    return dict(zip(SUITS, hands[i].split(".")))


def hcp(h):
    return sum({"A": 4, "K": 3, "Q": 2, "J": 1}.get(ch, 0) for v in h.values() for ch in v)


def cname(c):
    lv, s, d, decl = c
    return f"{lv}{'NT' if s == 'N' else s}{'x' * d}:{decl}"


def call_for(c, prev):
    """The call that leaves candidate c as the contract (prev = standing)."""
    lv, s, d, decl = c
    if prev and (lv, s) == (prev[0], prev[1]):
        return "X" if d else "Pass"
    return f"{lv}{s}"


# ---------------------------------------------------------------- collect

def iter_s8(rundir):
    dd = {}
    for line in open(os.path.join(rundir, "dd.jsonl")):
        r = json.loads(line)
        dd[r["deal"]] = r
    for line in open(os.path.join(rundir, "boards.jsonl")):
        b = json.loads(line)
        t = b["tables"]
        d = dd.get(b["deal"])
        if d is None or len(t) != 2:
            continue
        for ti in range(2):
            calls = [norm(c) for c in t[ti]["calls"]]
            other = [norm(c) for c in t[1 - ti]["calls"]]
            by = [m.get("by") for m in t[ti]["meta"]]
            expl = [m.get("expl") or "" for m in t[ti]["meta"]]
            yield {"source": "s8", "board": b["board"], "table": ti, "deal": b["deal"], "dealer": b["dealer"],
                   "vul": b["vul"], "scoring": "IMP", "calls": calls, "other": other, "by": by, "expl": expl,
                   "dd": {"tricks": d["tricks"], "par_ns": d["par_ns"], "par_rank": d["par_rank"]}}


def read_dd_tables(pbn):
    """deal -> {seat: [C, D, H, S, N]} from OptimumResultTable."""
    out, deal, tab = {}, None, None
    order = {"C": 0, "D": 1, "H": 2, "S": 3, "NT": 4, "N": 4}
    for line in open(pbn):
        line = line.rstrip("\n")
        if line.startswith("[Deal "):
            deal = line.split('"')[1]
            tab = None
        elif line.startswith("[OptimumResultTable"):
            tab = {s: [0] * 5 for s in SEATS}
            out[deal] = tab
        elif tab is not None and line and not line.startswith("["):
            p = line.split()
            if len(p) == 3 and p[0] in SEATS:
                tab[p[0]][order[p[1]]] = int(p[2])
        elif not line:
            tab = None
    return out


def par_rank_of(par):
    m = re.search(r"([1-7])(NT|N|S|H|D|C)", par or "")
    if not m:
        return 0
    return rank(int(m.group(1)), "N" if m.group(2) in ("N", "NT") else m.group(2))


def iter_random(bidpbn, pbn):
    tabs = read_dd_tables(pbn)
    for line in open(bidpbn):
        r = json.loads(line)
        if not r.get("complete") or r["deal"] not in tabs or not r.get("dd"):
            continue
        calls = [norm(c["call"]) for c in r["calls"]]
        yield {"source": "random", "board": int(r["board"]), "table": 0, "deal": r["deal"], "dealer": r["dealer"],
               "vul": r["vul"], "scoring": r.get("scoring", "MP"), "calls": calls, "other": None,
               "by": ["A"] * len(calls), "expl": [""] * len(calls),
               "dd": {"tricks": tabs[r["deal"]], "par_ns": r["dd"]["par_ns"],
                      "par_rank": par_rank_of(r["dd"].get("par"))}}


def spots(t):
    """Positions where Rusty calls and nobody bids afterwards."""
    calls = t["calls"]
    bids = [i for i, c in enumerate(calls) if bid_of(c)]
    if not bids:
        return
    lastbid = bids[-1]
    for k in range(lastbid, len(calls)):
        if t["by"][k] != "A":
            continue
        last, dbl, _ = walk(calls, t["dealer"], k)
        if last is None:
            continue
        c = calls[k]
        b = bid_of(c)
        ours = side(last[2]) == side(seat_at(t["dealer"], k))
        # a structural pre-filter for classify(), before asking the engine
        if ours and (c == "Pass" or (b and (b[0] >= GAME_LEVEL[b[1]] or b[0] == 6))):
            yield k
        elif b in [(3, "N"), (4, "H"), (4, "S")]:
            yield k
        elif not ours and dbl == 0 and (c in ("Pass", "X") or (b and b[1] in SUITS)):
            yield k


def auction_text(calls):
    return " ".join("P" if c == "Pass" else (c[0] + "NT" if c.endswith("N") and bid_of(c) else c) for c in calls)


def run_knowledge(rbb, queries, card, ew_card, rules, workers, path):
    done = {}
    if os.path.exists(path):
        for line in open(path):
            r = json.loads(line)
            done[r["id"]] = r
    todo = [q for q in queries if q["id"] not in done]
    print(f"knowledge: {len(todo)} to ask, {len(done)} cached", file=sys.stderr)
    if todo:
        args = [rbb, "call", "--batch", "--knowledge", "-c", card]
        if ew_card:
            args += ["--ew-card", ew_card]
        if rules:
            args += ["--rules", rules]
        lock = threading.Lock()
        outf = open(path, "a")

        def work(chunk):
            with tempfile.NamedTemporaryFile("w", suffix=".jsonl", delete=False) as f:
                for q in chunk:
                    f.write(json.dumps(q) + "\n")
                name = f.name
            pr = subprocess.Popen(args, stdin=open(name), stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
            for line in pr.stdout:
                try:
                    rec = json.loads(line)
                except ValueError:
                    continue
                k = rec.get("knowledge") or []
                seats = None
                if k:
                    seats = [{"hcp": s["hcp"], "len": s["len"], "balanced": s.get("balanced", "Unknown"),
                              "shown": s.get("shown") or []} for s in k[-1]["seats"]]
                dec = rec.get("decision") or {}
                red = {"id": rec.get("id"), "seats": seats, "engine_call": json.dumps(dec.get("call"))}
                with lock:
                    outf.write(json.dumps(red) + "\n")
                    done[red["id"]] = red
            pr.wait()
            os.unlink(name)

        chunks = [todo[i::workers] for i in range(workers)]
        th = [threading.Thread(target=work, args=(c,)) for c in chunks if c]
        for x in th:
            x.start()
        for x in th:
            x.join()
        outf.close()
    return done


def range_estimate(hand, know, seat):
    p = know[SEATS.index(seat_at(seat, 2))]
    lo, hi = p["hcp"]["lo"], p["hcp"]["hi"]
    pmid = (lo + min(hi, lo + 6)) / 2
    plo = {s: p["len"][LEN_IX[s]]["lo"] for s in SUITS}
    ours = {s: len(hand[s]) for s in SUITS}
    fit = {s: ours[s] + plo[s] for s in SUITS}
    return {"hcp": hcp(hand), "pmid": pmid, "fit": fit, "ours": ours}


def dist_points(ours, trump):
    if trump and trump in SUITS:
        return sum({0: 3, 1: 2, 2: 1}.get(ours[s], 0) for s in SUITS if s != trump)
    return sum(max(0, ours[s] - 4) for s in SUITS)


def combined(re_, strain):
    t = strain if strain in SUITS and re_["fit"].get(strain, 0) >= 8 else None
    return re_["hcp"] + re_["pmid"] + dist_points(re_["ours"], t)


def classify(t, k, know):
    """The decision types at call k, each (type, candidates, rule index,
    range index, info)."""
    calls, dealer = t["calls"], t["dealer"]
    seat = seat_at(dealer, k)
    D = side(seat)
    last, dbl, first = walk(calls, dealer, k)
    call = calls[k]
    b = bid_of(call)
    hand = hand_dict(t["deal"], seat)
    re_ = range_estimate(hand, know, seat)
    out = []

    def decl_for(strain):
        return first.get((D, strain), seat)

    prev = None
    if last:
        prev = (last[0], last[1], dbl, first.get((side(last[2]), last[1]), last[2]))
    ours_prev = prev is not None and side(prev[3]) == D
    rest_dbl = 0
    for c in calls[k + 1:]:
        if c == "X":
            rest_dbl = 1
        elif c == "XX":
            rest_dbl = 2
    our_bids = [i for i in range(k) if side(seat_at(dealer, i)) == D and bid_of(calls[i])]
    both_bid = len({seat_at(dealer, i) for i in our_bids}) == 2

    def pick(cands, chosen):
        for i, c in enumerate(cands):
            if (c[0], c[1]) == chosen:
                return i
        return None

    # ---- game
    if ours_prev and prev[2] == 0 and prev[0] < GAME_LEVEL[prev[1]] and both_bid:
        s = prev[1]
        games = []
        if s in "CD":
            games = [(3, "N"), (5, s)]
        else:
            games = [(GAME_LEVEL[s], s)]
        games = [g for g in games if rank(*g) > rank(prev[0], prev[1])]
        cands = [prev] + [(g[0], g[1], 0, decl_for(g[1])) for g in games]
        ri = 0 if call == "Pass" else (pick(cands, b) if b else None)
        if games and ri is not None:
            cb = combined(re_, s)
            if 21 <= cb <= 28:
                rg = 0
                if any(g[1] == "N" for g in games) and cb >= 25:
                    rg = pick(cands, (3, "N"))
                elif cb >= (28 if s in "CD" else 25):
                    rg = len(cands) - 1
                out.append(("game", cands, ri, rg, {"combined": cb}))

    # ---- slam
    if prev is not None and ours_prev and prev[0] >= 3 and prev[0] <= 5:
        s = None
        if b and b[0] == 6:
            s = b[1]
        elif call == "Pass" and prev[0] >= GAME_LEVEL[prev[1]] and prev[2] == 0:
            s = prev[1]
        elif b and GAME_LEVEL[b[1]] <= b[0] <= 5:
            s = b[1]
        if s:
            # the stop: prev itself when it is game in s, else the cheapest legal level of s
            if (prev[1] == s and prev[0] >= GAME_LEVEL[s]):
                stop = prev[:2]
            else:
                lv = GAME_LEVEL[s]
                while rank(lv, s) <= rank(prev[0], prev[1]):
                    lv += 1
                stop = (lv, s)
            if stop[0] <= 5:
                stopc = prev if stop == prev[:2] else (stop[0], s, 0, decl_for(s))
                cands = [stopc, (6, s, 0, decl_for(s))]
                if b and b[0] == 6:
                    ri = 1
                elif call == "Pass":
                    ri = 0 if stopc == prev else None
                else:
                    ri = 0 if (b == stop) else None
                cb = combined(re_, s)
                if ri is not None and 29 <= cb <= 36 and (stopc[2] == 0):
                    out.append(("slam", cands, ri, 1 if cb >= 33 else 0, {"combined": cb}))

    # ---- strain: 3NT or 4M, both legal, a known 8-card major fit
    if b in [(3, "N"), (4, "H"), (4, "S")] and (prev is None or rank(prev[0], prev[1]) < rank(3, "N")):
        M = b[1] if b[1] in "HS" else max("HS", key=lambda m: re_["fit"][m])
        if re_["fit"][M] >= 8 and not (b[1] in "HS" and b[1] != M):
            cands = [(3, "N", 0, decl_for("N")), (4, M, 0, decl_for(M))]
            ri = 0 if b[1] == "N" else 1
            flat = sorted(re_["ours"].values()) == [3, 3, 3, 4]
            rg = 0 if (flat and re_["fit"][M] <= 8) else 1
            out.append(("strain", cands, ri, rg, {"fit": re_["fit"][M]}))

    # ---- competitive
    if prev is not None and not ours_prev and prev[2] == 0 and prev[0] <= 4 and (call == "Pass" or (b and b[1] in SUITS)):
        if call == "Pass":
            s = max(SUITS, key=lambda x: re_["fit"][x])
        else:
            s = b[1]
        lv = 1
        while rank(lv, s) <= rank(prev[0], prev[1]):
            lv += 1
        if re_["fit"][s] >= 8 and lv <= 5 and (call == "Pass" or b == (lv, s)):
            cands = [prev, (lv, s, 0, decl_for(s))]
            ri = 0 if call == "Pass" else 1
            rg = 1 if re_["fit"][s] >= lv + 6 else 0
            out.append(("competitive", cands, ri, rg, {"fit": re_["fit"][s], "level": lv}))

    # ---- penalty double of their 3NT or higher
    if prev is not None and not ours_prev and prev[2] == 0 and rank(prev[0], prev[1]) >= rank(3, "N") \
            and call in ("Pass", "X"):
        if not (call == "Pass" and rest_dbl) and not (call == "X" and rest_dbl == 2):
            cands = [prev, (prev[0], prev[1], 1, prev[3])]
            ri = 0 if call == "Pass" else 1
            ch = re_["hcp"] + re_["pmid"]
            tr = re_["ours"].get(prev[1], 0) if prev[1] in SUITS else 0
            est = (ch - 4) / 3.5 + max(0, tr - 2) * 0.5   # defensive tricks, roughly
            rg = 1 if est >= 8 - prev[0] + 0.5 else 0
            if ch >= 15:
                out.append(("double", cands, ri, rg, {"hcp": ch, "trumps": tr}))
    return out


def ben_choice(t, k, cands, prev):
    other = t.get("other")
    if not other or len(other) <= k or other[:k] != t["calls"][:k]:
        return None
    c = other[k]
    for i, cd in enumerate(cands):
        if call_for(cd, prev) == c:
            return i
    return -1


def collect(a):
    os.makedirs(a.out, exist_ok=True)
    tables = []
    if a.s8:
        tables += [("s8", t) for t in iter_s8(a.s8)]
    if a.random:
        tables += [("random", t) for t in iter_random(a.random, a.random_pbn)]
    print(f"collect: {len(tables)} tables", file=sys.stderr)
    qs = {"s8": [], "random": []}
    pos = []
    for src, t in tables:
        for k in spots(t):
            seat = seat_at(t["dealer"], k)
            hd = hand_dict(t["deal"], seat)
            qid = f"{src}|{t['board']}|{t['table']}|{k}"
            q = {"id": qid, "hand": ".".join(hd[s] for s in SUITS), "auction": auction_text(t["calls"][:k]),
                 "dealer": t["dealer"], "vul": t["vul"], "scoring": t["scoring"]}
            if src == "s8":
                q["meanings"] = [t["expl"][i] if t["by"][i] != "A" else "" for i in range(k)]
            qs[src].append(q)
            pos.append((src, t, k, qid))
    know = {}
    if qs["s8"]:
        know.update(run_knowledge(a.rbb, qs["s8"], a.s8_card, None, a.s8_rules, a.workers,
                                  os.path.join(a.out, "know-s8.jsonl")))
    if qs["random"]:
        know.update(run_knowledge(a.rbb, qs["random"], a.random_card, a.random_ew_card, None, a.workers,
                                  os.path.join(a.out, "know-random.jsonl")))
    n = collections.Counter()
    with open(os.path.join(a.out, "decisions.jsonl"), "w") as f:
        for src, t, k, qid in pos:
            kn = know.get(qid)
            if not kn or not kn.get("seats"):
                continue
            for typ, cands, ri, rg, info in classify(t, k, kn["seats"]):
                last, dbl, first = walk(t["calls"], t["dealer"], k)
                prev = (last[0], last[1], dbl, None) if last else None
                rec = {"id": f"{qid}|{typ}", "source": src, "type": typ, "board": t["board"], "table": t["table"],
                       "k": k, "seat": seat_at(t["dealer"], k), "deal": t["deal"], "dealer": t["dealer"],
                       "vul": t["vul"], "scoring": t["scoring"], "calls": t["calls"][:k], "call": t["calls"][k],
                       "cands": cands, "rule": ri, "range": rg, "info": info,
                       "ben": ben_choice(t, k, cands, prev) if src == "s8" else None,
                       "know": kn["seats"], "dd": t["dd"]}
                f.write(json.dumps(rec) + "\n")
                n[(src, typ)] += 1
    for (src, typ), c in sorted(n.items()):
        print(f"  {src:7} {typ:12} {c}", file=sys.stderr)


# -------------------------------------------------------------------- sim

def score_ns(c, tricks, vul):
    lv, s, d, decl = c
    return br.ns_score((lv, s, d, decl), tricks, vul)


def p_band(c, tricks, vul):
    lv, s, d, decl = c
    return errors_p.p_of((lv, s, d, decl), tricks, vul)


def exp_our_score(c, tricks, vul, D):
    """Our side's expected score: our own failing undoubled contract
    p-weighted; theirs as it stands."""
    lv, s, d, decl = c
    sign = 1 if side(decl) == "NS" else -1
    mine = side(decl) == D
    u = score_ns(c, tricks, vul)
    if mine and d == 0 and tricks < lv + 6:
        p = p_band(c, tricks, vul)
        u = (1 - p) * u + p * score_ns((lv, s, 1, decl), tricks, vul)
    return u if D == "NS" else -u


def build(rec, mode):
    seat = rec["seat"]
    hand = hand_dict(rec["deal"], seat)
    us = ss.SEAT_WORD[seat]
    conds = {}
    tr = {}
    for i, s in enumerate(SEATS):
        if s == seat:
            continue
        conds[s], r = ss.seat_conditions(s, rec["know"][i], mode)
        if r:
            tr[s] = {k: r[k] for k in ("clauses", "translated", "partial", "fell_back")}
    held = ", ".join(f"{s}{hand[s]}" for s in SUITS if hand[s])
    parts = [f"{ss.SUIT_WORD[s]}({us}) == 0" for s in SUITS if not hand[s]]
    for s in SEATS:
        if s != seat and conds[s]:
            parts.append("(" + " and ".join(conds[s]) + ")")
    pairs = sorted({(c[3], c[1]) for c in rec["cands"]})
    lines = [f"predeal {us} {held}", "condition " + ("\n    and ".join(parts) if parts else "1"), "action",
             "  printrpt(" + ", ".join(f"tricks({ss.SEAT_WORD[d]}, {ss.STRAIN_WORD[s]})" for d, s in pairs) + ")"]
    return "\n".join(lines) + "\n", pairs, conds, tr


def actual_fits(rec, conds, dealer3):
    """Do the real hidden hands meet each seat's condition?"""
    hands = {s: hand_dict(rec["deal"], s) for s in SEATS}
    pre = "\n".join(f"predeal {ss.SEAT_WORD[s]} " + ", ".join(f"{x}{hands[s][x]}" for x in SUITS if hands[s][x])
                    for s in SEATS)
    out = {}
    for s, cs in conds.items():
        if not cs:
            out[s] = True
            continue
        script = pre + "\ncondition " + " and ".join(cs) + "\naction\n  printrpt(1)\n"
        with tempfile.NamedTemporaryFile("w", suffix=".dlr", delete=False) as f:
            f.write(script)
            name = f.name
        p = subprocess.run([dealer3, "-s", "1", "-p", "1", "-g", "1", "-f", "none", "-R", "1", name],
                           capture_output=True, text=True)
        os.unlink(name)
        out[s] = p.stdout.strip() != ""
    return out


def run_one(rec, a, dealer3):
    seed = int(hashlib.sha1(rec["id"].encode()).hexdigest()[:8], 16)
    res = {"id": rec["id"]}
    mode = "shown"
    for attempt in ("shown", "ranges"):
        mode = attempt
        script, pairs, conds, tr = build(rec, mode)
        with tempfile.NamedTemporaryFile("w", suffix=".dlr", delete=False) as f:
            f.write(script)
            name = f.name
        t0 = time.perf_counter()
        p = subprocess.run([dealer3, "--stats-json", "-s", str(seed), "-p", str(a.deals), "-g", str(a.generate),
                            "-f", "none", "-R", "1", name], capture_output=True, text=True)
        el = time.perf_counter() - t0
        os.unlink(name)
        if p.returncode:
            res.update({"error": p.stderr[-500:], "mode": mode})
            return res
        txt = p.stdout
        j = txt.index("{\n") if "{\n" in txt else len(txt)
        rows = [tuple(int(x) for x in ln.split(",")) for ln in txt[:j].split("\n") if ln.strip()]
        stats = json.loads(txt[j:]) if j < len(txt) else {}
        if len(rows) >= 100 or mode == "ranges":
            break
    res.update({"mode": mode, "pairs": pairs, "rows": rows, "generated": stats.get("generated"),
                "produced": len(rows), "seconds": round(el, 3), "translation": tr,
                "fits": actual_fits(rec, conds, dealer3)})
    return res


def sim(a):
    dealer3 = ss.find_dealer(a.dealer3)
    recs = [json.loads(x) for x in open(os.path.join(a.out, "decisions.jsonl"))]
    by = collections.defaultdict(list)
    strata = {tuple(x.split(":")) for x in a.stratum or []}
    for r in recs:
        if strata and (r["type"], str(r["rule"])) not in strata:
            continue
        by[(r["source"], r["type"])].append(r)
    rng = random.Random(a.seed + (7 if strata else 0))
    chosen = []
    for key in sorted(by):
        rs = by[key]
        # BEN spots first among s8 decisions, so agreement has data
        if key[0] == "s8":
            ben = [r for r in rs if r["ben"] is not None]
            rest = [r for r in rs if r["ben"] is None]
            rng.shuffle(ben)
            rng.shuffle(rest)
            take = ben[:a.per_type // 2]
            take += rest[:a.per_type - len(take)]
            if len(take) < a.per_type:
                take += ben[a.per_type // 2:][:a.per_type - len(take)]
        else:
            rs = rs[:]
            rng.shuffle(rs)
            take = rs[:a.per_type]
        chosen += take
    path = os.path.join(a.out, "sims.jsonl")
    done = set()
    if os.path.exists(path):
        done = {json.loads(x)["id"] for x in open(path)}
    todo = [r for r in chosen if r["id"] not in done]
    # round-robin over (source, type), so a run cut short stays balanced
    groups = collections.defaultdict(list)
    for r in todo:
        groups[(r["source"], r["type"])].append(r)
    todo = [r for tier in __import__("itertools").zip_longest(*groups.values()) for r in tier if r is not None]
    print(f"sim: {len(chosen)} decisions chosen, {len(todo)} to run, {a.workers} workers", file=sys.stderr)
    lock = threading.Lock()
    outf = open(path, "a")
    t0 = time.time()
    cnt = [0]

    def go(r):
        res = run_one(r, a, dealer3)
        with lock:
            outf.write(json.dumps(res) + "\n")
            outf.flush()
            cnt[0] += 1
            if cnt[0] % 25 == 0:
                print(f"  {cnt[0]}/{len(todo)} in {time.time() - t0:.0f}s", file=sys.stderr)

    with ThreadPoolExecutor(a.workers) as ex:
        list(ex.map(go, todo))
    outf.close()


# ----------------------------------------------------------------- report

def load_model():
    errors_p.MODEL = errors_p.load_model("default")


def actual_cost(rec, ci):
    """The deciding side's errors for candidate ci on the actual deal:
    (judged, contract, doubling), and our raw expected score."""
    c = tuple(rec["cands"][ci])
    lv, s, d, decl = c
    tricks = rec["dd"]["tricks"][decl][STRAINS.index(s)]
    last, dbl, _ = walk(rec["calls"], rec["dealer"], len(rec["calls"]))
    prev = (last[0], last[1]) if last else None
    cl = call_for(c, prev)
    ctx = {"deal": rec["deal"], "dealer": rec["dealer"], "calls": rec["calls"] + [cl, "Pass", "Pass", "Pass"]}
    e = errors_p.errors((lv, s, d, decl), tricks, rec["vul"], rec["dd"]["par_ns"], rec["dd"]["par_rank"],
                        ctx=ctx, pmode=True)
    D = 0 if side(rec["seat"]) == "NS" else 1
    con, dbl_e = e["contract"][D], e["doubling"][D]
    judged = dbl_e if rec["type"] == "double" else con
    return judged, con, dbl_e, outcomes(rec, c, tricks)


def outcomes(rec, c, tricks):
    """Our score's outcomes [(prob, score)] on the actual deal."""
    lv, s, d, decl = c
    D = side(rec["seat"])
    sg = 1 if D == "NS" else -1
    u = sg * score_ns(c, tricks, rec["vul"])
    if side(decl) == D and d == 0 and tricks < lv + 6:
        p = p_band(c, tricks, rec["vul"])
        return [(1 - p, u), (p, sg * score_ns((lv, s, 1, decl), tricks, rec["vul"]))]
    return [(1.0, u)]


def raw_imps(oa, ob):
    return sum(pa * pb * br.imps(sa - sb) for pa, sa in oa for pb, sb in ob)


def mp_sign(oa, ob):
    return sum(pa * pb * ((sa > sb) - (sa < sb)) for pa, sa in oa for pb, sb in ob)


def sim_values(rec, res):
    """Per sampled deal, our expected score for each candidate."""
    pairs = [tuple(p) for p in res["pairs"]]
    D = side(rec["seat"])
    vals = []
    for row in res["rows"]:
        t = dict(zip(pairs, row))
        vals.append([exp_our_score(tuple(c), t[(c[3], c[1])], rec["vul"], D) for c in rec["cands"]])
    return vals


def choose(vals, lo, hi):
    """Index with the best mean IMPs against candidate 0 over deals [lo, hi)."""
    n = hi - lo
    if n <= 0:
        return None, None
    means = [0.0]
    for j in range(1, len(vals[0])):
        means.append(sum(br.imps(v[j] - v[0]) for v in vals[lo:hi]) / n)
    best = max(range(len(means)), key=lambda j: (means[j], -j))
    return best, means


def mean_ci(xs):
    n = len(xs)
    if n == 0:
        return None
    m = sum(xs) / n
    if n < 2:
        return (m, m, m)
    sd = math.sqrt(sum((x - m) ** 2 for x in xs) / (n - 1))
    h = 1.96 * sd / math.sqrt(n)
    return (m, m - h, m + h)


def weights(xs, allrecs):
    """Each sampled decision stands for its stratum (source, type, today's
    choice) in the pool: weight = pool count / sampled count."""
    pool = collections.Counter((r["source"], r["type"], r["rule"]) for r in allrecs)
    samp = collections.Counter((r["source"], r["type"], r["rule"]) for r in xs)
    return [pool[(r["source"], r["type"], r["rule"])] / samp[(r["source"], r["type"], r["rule"])] for r in xs]


def wmean(xs, w):
    xs, w = list(xs), list(w)
    return sum(x * wi for x, wi in zip(xs, w)) / sum(w)


def wmean_ci(xs, w):
    if not xs:
        return None
    m = wmean(xs, w)
    sw = sum(w)
    if len(xs) < 2:
        return (m, m, m)
    var = sum((wi / sw) ** 2 * (x - m) ** 2 for x, wi in zip(xs, w)) * len(xs) / (len(xs) - 1)
    h = 1.96 * math.sqrt(var)
    return (m, m - h, m + h)


def fmt(ci, d=2):
    if ci is None:
        return "-"
    return f"{ci[0]:+.{d}f} ({ci[1]:+.{d}f} .. {ci[2]:+.{d}f})"


def report(a):
    load_model()
    recs = {json.loads(x)["id"]: json.loads(x) for x in open(os.path.join(a.out, "decisions.jsonl"))}
    sims = [json.loads(x) for x in open(os.path.join(a.out, "sims.jsonl"))]
    allrecs = list(recs.values())
    rows = []
    for res in sims:
        rec = recs.get(res["id"])
        if rec is None or res.get("error") or res["produced"] < 20:
            continue
        vals = sim_values(rec, res)
        P = len(vals)
        row = {"id": rec["id"], "source": rec["source"], "type": rec["type"], "rule": rec["rule"],
               "range": rec["range"], "ben": rec["ben"], "produced": P, "generated": res["generated"],
               "mode": res["mode"], "fits": res["fits"], "seconds": res["seconds"],
               "nsolve": len(res["pairs"]), "half": int(hashlib.sha1(rec["id"].encode()).hexdigest(), 16) % 2}
        choices = {}
        for n in N_METHOD:
            if P >= n:
                choices[f"sim{n}"] = choose(vals, 0, n)[0]
        ref_lo = min(BLOCK, P // 2) if P < BLOCK + 300 else BLOCK
        if P >= BLOCK + 300:
            rc, rmeans = choose(vals, BLOCK, P)
            choices["ref"] = rc
            row["ref_n"] = P - BLOCK
            curve = {}
            for n in NS_SMALL:
                agree, loss, blocks = 0, 0.0, 0
                for b0 in range(0, BLOCK - n + 1, n):
                    c, _ = choose(vals, b0, b0 + n)
                    blocks += 1
                    if c == rc:
                        agree += 1
                    else:
                        loss += rmeans[rc] - rmeans[c]
                curve[n] = (agree / blocks, loss / blocks)
            row["curve"] = curve
            row["ref_margin"] = sorted(rmeans)[-1] - sorted(rmeans)[-2] if len(rmeans) > 1 else 0
        choices["rule"] = rec["rule"]
        choices["range"] = rec["range"]
        if rec["ben"] is not None and rec["ben"] >= 0:
            choices["ben"] = rec["ben"]
        costs = {}
        for i in range(len(rec["cands"])):
            costs[i] = actual_cost(rec, i)
        row["choices"] = choices
        rcost = costs[rec["rule"]]
        g = {}
        for m, ci in choices.items():
            if ci is None:
                continue
            cm = costs[ci]
            g[m] = {"gain": rcost[0] - cm[0], "gain_con": rcost[1] - cm[1], "gain_dbl": rcost[2] - cm[2],
                    "raw": raw_imps(cm[3], rcost[3]), "mp": mp_sign(cm[3], rcost[3]), "chg": ci != rec["rule"]}
        row["g"] = g
        # hindsight best on the actual deal (the headroom)
        best = min(costs, key=lambda i: costs[i][0])
        row["g"]["oracle"] = {"gain": rcost[0] - costs[best][0], "raw": raw_imps(costs[best][3], rcost[3]),
                              "mp": mp_sign(costs[best][3], rcost[3]), "chg": best != rec["rule"],
                              "gain_con": 0, "gain_dbl": 0}
        rows.append(row)
    json.dump(rows, open(os.path.join(a.out, "report-rows.json"), "w"))
    md = render(rows, allrecs)
    if a.md:
        open(a.md, "w").write(md)
    print(md)


def render(rows, allrecs):
    L = []
    pool = collections.Counter((r["source"], r["type"]) for r in allrecs)
    L.append("## Decision pool\n")
    L.append("| type | s8 spots | random spots | s8 BEN same spot |")
    L.append("|---|---:|---:|---:|")
    for t in TYPES:
        bs = sum(1 for r in allrecs if r["type"] == t and r["source"] == "s8" and r["ben"] is not None)
        L.append(f"| {t} | {pool[('s8', t)]} | {pool[('random', t)]} | {bs} |")
    methods = ["range", "sim20", "sim50", "sim100", "ref", "ben", "oracle"]
    for src in ["all", "s8", "random"]:
        L.append(f"\n## Gain against today's rule, IMPs a decision ({src})\n")
        L.append("Deciding side's errors (contract, p-weighted; doubling for the double type), "
                 "95% interval; even/odd halves; changed = share of decisions where the method differs from the rule. "
                 "Pool-weighted: each sampled decision stands for its stratum (source, type, today's choice) in the pool.\n")
        L.append("| type | n | method | IMPs/decision | even | odd | raw IMPs | MP % | changed |")
        L.append("|---|---:|---|---|---:|---:|---:|---:|---:|")
        for t in TYPES:
            rs = [r for r in rows if r["type"] == t and (src == "all" or r["source"] == src)]
            if not rs:
                continue
            for m in methods:
                xs = [r for r in rs if m in r["g"]]
                if not xs:
                    continue
                w = weights(xs, allrecs)
                g = [r["g"][m]["gain"] for r in xs]
                ev = [(r["g"][m]["gain"], wi) for r, wi in zip(xs, w) if r["half"] == 0]
                od = [(r["g"][m]["gain"], wi) for r, wi in zip(xs, w) if r["half"] == 1]
                raw = wmean([r["g"][m]["raw"] for r in xs], w)
                mp = 50 + 50 * wmean([r["g"][m]["mp"] for r in xs], w)
                ch = wmean([float(r["g"][m]["chg"]) for r in xs], w)
                L.append(f"| {t} | {len(xs)} | {m} | {fmt(wmean_ci(g, w))} | {wmean(*zip(*ev)) if ev else 0:+.2f} | "
                         f"{wmean(*zip(*od)) if od else 0:+.2f} | {raw:+.2f} | {mp:.1f} | {100*ch:.0f}% |")
    L.append("\n## Where the simulation's gain sits (sim100, all sources)\n")
    L.append("By today's choice (0 = the lower candidate: pass, part score, stop, 3NT, undoubled), and by the "
             "500-deal reference's margin between its best two candidates (a trigger candidate for B2c).\n")
    L.append("| type | split | n | changed | IMPs/decision | raw IMPs |")
    L.append("|---|---|---:|---:|---|---:|")
    for t in TYPES:
        rs = [r for r in rows if r["type"] == t and "sim100" in r["g"]]
        if not rs:
            continue
        splits = [(f"rule chose {i}", [r for r in rs if r["rule"] == i]) for i in sorted({r["rule"] for r in rs})]
        mg = [r for r in rs if "ref_margin" in r]
        splits += [("ref margin < 1 IMP", [r for r in mg if r["ref_margin"] < 1]),
                   ("ref margin 1-3", [r for r in mg if 1 <= r["ref_margin"] < 3]),
                   ("ref margin >= 3", [r for r in mg if r["ref_margin"] >= 3])]
        for name, xs in splits:
            if not xs:
                continue
            g = [r["g"]["sim100"]["gain"] for r in xs]
            ch = sum(r["g"]["sim100"]["chg"] for r in xs) / len(xs)
            raw = sum(r["g"]["sim100"]["raw"] for r in xs) / len(xs)
            L.append(f"| {t} | {name} | {len(xs)} | {100*ch:.0f}% | {fmt(mean_ci(g))} | {raw:+.2f} |")
    L.append("\n## Agreement with BEN (s8 decisions where BEN was in the same spot)\n")
    L.append("| type | n | BEN chose a candidate | rule | range | sim20 | sim50 | sim100 | ref |")
    L.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    for t in TYPES:
        rs = [r for r in rows if r["type"] == t and r["source"] == "s8" and r["ben"] is not None]
        if not rs:
            continue
        cand = [r for r in rs if r["ben"] >= 0]
        cells = []
        for m in ["rule", "range", "sim20", "sim50", "sim100", "ref"]:
            xs = [r for r in cand if r["choices"].get(m) is not None]
            cells.append(f"{100*sum(r['choices'][m] == r['ben'] for r in xs)/len(xs):.0f}%" if xs else "-")
        L.append(f"| {t} | {len(rs)} | {len(cand)} | " + " | ".join(cells) + " |")
    L.append("\n## Sampler\n")
    L.append("| type | n | accepted / generated (median) | thin (<500 deals) | ranges fallback | actual hands meet all conditions | ms/decision at N=50 (1 thread) | at N=100 |")
    L.append("|---|---:|---:|---:|---:|---:|---:|---:|")
    for t in TYPES:
        rs = [r for r in rows if r["type"] == t]
        if not rs:
            continue
        acc = sorted(r["produced"] / r["generated"] for r in rs if r["generated"])
        med = acc[len(acc) // 2] if acc else 0
        thin = sum(r["produced"] < 500 for r in rs)
        fb = sum(r["mode"] == "ranges" for r in rs)
        fit = sum(all(r["fits"].values()) for r in rs)
        ms = sorted(1000 * r["seconds"] / r["produced"] for r in rs)
        per = ms[len(ms) // 2]
        L.append(f"| {t} | {len(rs)} | {100*med:.2f}% | {thin} | {fb} | {100*fit/len(rs):.0f}% | "
                 f"{per*50:.0f} | {per*100:.0f} |")
    # cost model: seconds = a * (deals produced x strains solved) + b * deals generated
    xs = [(r["produced"] * r["nsolve"], r["generated"] or 0, r["seconds"]) for r in rows]
    sxx = sum(x * x for x, _, _ in xs); syy = sum(y * y for _, y, _ in xs); sxy = sum(x * y for x, y, _ in xs)
    sxt = sum(x * t for x, _, t in xs); syt = sum(y * t for _, y, t in xs)
    det = sxx * syy - sxy * sxy
    if det:
        ca = (sxt * syy - syt * sxy) / det
        cb = (syt * sxx - sxt * sxy) / det
        L.append(f"\nCost model over all runs (least squares, one thread): {1000*ca:.1f} ms a strain solved per deal, "
                 f"{1e6*cb:.2f} us a deal generated. Per decision at N deals, ms on one thread, solving + generating "
                 "(median strains and acceptance of the type):\n")
        L.append("| type | strains | acceptance | N=20 | N=50 | N=100 | N=20 on 8 threads |")
        L.append("|---|---:|---:|---:|---:|---:|---:|")
        for t in TYPES:
            rs = [r for r in rows if r["type"] == t and r["generated"]]
            if not rs:
                continue
            ns = sorted(r["nsolve"] for r in rs)[len(rs) // 2]
            acc = sorted(r["produced"] / r["generated"] for r in rs)[len(rs) // 2]
            cost = lambda n: 1000 * (ca * n * ns + cb * n / acc)  # noqa: E731
            L.append(f"| {t} | {ns} | {100*acc:.2f}% | {cost(20):.0f} | {cost(50):.0f} | {cost(100):.0f} | {cost(20)/8:.0f} |")
    L.append("\n## 2d: deals against quality (agreement with the 500-deal reference; IMPs lost a decision when it differs, by the reference's own means)\n")
    L.append("| type | n | " + " | ".join(f"N={n}" for n in NS_SMALL) + " |")
    L.append("|---|---:|" + "---|" * len(NS_SMALL))
    for t in TYPES:
        rs = [r for r in rows if r["type"] == t and "curve" in r]
        if not rs:
            continue
        cells = []
        for n in NS_SMALL:
            ag = sum(r["curve"][str(n)][0] if str(n) in r["curve"] else r["curve"][n][0] for r in rs) / len(rs)
            ls = sum(r["curve"][str(n)][1] if str(n) in r["curve"] else r["curve"][n][1] for r in rs) / len(rs)
            cells.append(f"{100*ag:.0f}% / {ls:.2f}")
        L.append(f"| {t} | {len(rs)} | " + " | ".join(cells) + " |")
    return "\n".join(L) + "\n"


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cmd", choices=["collect", "sim", "report"])
    ap.add_argument("--out", required=True)
    ap.add_argument("--s8")
    ap.add_argument("--s8-rules")
    ap.add_argument("--s8-card", default="21GF-GIB")
    ap.add_argument("--random")
    ap.add_argument("--random-pbn")
    ap.add_argument("--random-card", default="21GF-DEFAULT")
    ap.add_argument("--random-ew-card", default="21GF-GIB")
    ap.add_argument("--rbb", default=None)
    ap.add_argument("--dealer3", default=None)
    ap.add_argument("--workers", type=int, default=int(os.environ.get("RBB_CPUS", "4")))
    ap.add_argument("--per-type", type=int, default=80)
    ap.add_argument("--deals", type=int, default=700)
    ap.add_argument("--generate", type=int, default=3_000_000)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--stratum", action="append", metavar="TYPE:RULE",
                    help="sim: draw only decisions of this type where today's rule chose candidate RULE (repeatable), "
                         "to fill a rare stratum; report weights the strata by the pool")
    ap.add_argument("--md")
    a = ap.parse_args()
    a.rbb = ss.find_rbb(a.rbb)
    {"collect": collect, "sim": sim, "report": report}[a.cmd](a)


if __name__ == "__main__":
    main()
