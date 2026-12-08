#!/usr/bin/env python3
"""Big hand stopped by a fallback call (measurement, no rule change).

    probes/tools/fallback_stops.py collect --out DIR [--bidpbn BIDPBN.jsonl]
        [--brill-dir .rbb-cache/brill --since 2026-11-01]
    probes/tools/fallback_stops.py ask --out DIR --rbb target/release/rbb
        --rules PACK [--card 21GF-DEFAULT --ew-card 21GF-GIB --brill-card 21GF-GIB]
    probes/tools/fallback_stops.py report --out DIR [--margin 3] [--md FILE]

**collect** reads Rusty's calls from two sources:
- `rbb bid-pbn --json --all-meanings` over a PBN with double-dummy tables
  (the 100k Random_Pavlicek deals: every seat is Rusty, NS and EW cards as
  bid);
- the Brill daily field PBNs (`.rbb-cache/brill/<day>/*-field.pbn`, Rusty
  at South), from `--since`.
It keeps the positions where the caller's hand is strong enough to matter
(prefilter: 12+ HCP, or 9+ HCP with a 5-5 or longer two-suiter), and
measures the **last-chance table** over every call of the 100k: for each
cell (pass or bid; partner's last call: none, a pass, a limited call, an
unlimited call; the contract's level and holder after the call; whether a
pass would end the auction) how often the caller's side makes another
non-pass call later.

**ask** puts each kept position to the engine (`rbb call --batch
--knowledge`, so the candidates, the chosen rule with its priority and
explanation, and every seat's knowledge before the call), and the position
one call later with the next seat's real hand (the knowledge after our
call: what partner now reads us as). Shards run in parallel, RBB_CPUS of
them (run it through cpu-gate.sh).

**report** flags a call when
- a **fallback** rule chose it: the chosen rule's priority is at or under
  `--fallback-priority` (default -10: the catch-all passes and floor
  calls sit at -15..-20), or its explanation reads as a floor ("No further
  bid", "Minimum", "Sign-off", "Weak", a "to play" pass), or Pass was the
  only call among the candidates; the chosen rule's priority against the
  best-priority candidate that reached the hand is kept too;
- and the hand is **well above** what the auction now shows for the seat:
  HCP over the shown maximum (after the call) by `--margin` or more, or
  HCP + length points over the largest shown total-points maximum by the
  margin, or a 6-5 or longer two-suiter with 10+ HCP.
Each flag carries the **last-chance** feature: the cell's measured rate of
our side calling again is under `--last-chance` (default 0.15) and nothing
forces partner (the side's forcing state before our call, and a forcing
pass is not a fallback). Flags are grouped by (rule file:line, auction
pattern: the calls before ours, leading passes dropped, ours last as `_`)
and weighted by count and by the DD cost for the caller's side (contract
errors against par, `brill_report.table_errors`, an undoubled overbid
taken as doubled).

Sources: Rick's request 2026-12-08 (the Brill 2026-12-07 strongest-hand
boards); last-chance primitive idea from Rick the same day.
"""
import argparse
import collections
import glob
import json
import os
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import brill_report as br  # noqa: E402

SEATS = "NESW"
HCPV = {"A": 4, "K": 3, "Q": 2, "J": 1}


# ------------------------------------------------------------------ hands

def hand_of(deal, seat):
    first, _, rest = deal.partition(":")
    hs = rest.split()
    i = SEATS.index(first)
    return {SEATS[(i + k) % 4]: hs[k] for k in range(4)}[seat]


def hand_features(hand):
    suits = hand.split(".")  # S H D C
    hcp = sum(HCPV.get(c, 0) for c in hand.upper())
    lens = [len(s) for s in suits]
    srt = sorted(lens, reverse=True)
    lp = sum(max(0, l - 4) for l in lens)
    return {"hcp": hcp, "lens": lens, "shape": srt, "lp": lp,
            "two_suiter": srt[0] >= 5 and srt[1] >= 5,
            "six_five": srt[0] >= 6 and srt[1] >= 5}


def strong_enough(f):
    return f["hcp"] >= 12 or (f["two_suiter"] and f["hcp"] >= 9)


# ---------------------------------------------------------------- auction

def is_bid(c):
    return c not in ("Pass", "X", "XX")


def contract_after(calls, dealer):
    """(level, holder seat) of the last bid, or (0, None)."""
    lvl, who = 0, None
    for i, c in enumerate(calls):
        if is_bid(c):
            lvl, who = int(c[0]), SEATS[(SEATS.index(dealer) + i) % 4]
    return lvl, who



def at_game(calls):
    """True when the last bid is a game or higher (3NT, 4H/4S, any 5-level)."""
    bids = [c for c in calls if is_bid(c)]
    if not bids:
        return False
    lvl, strain = int(bids[-1][0]), bids[-1][1:].upper()
    return lvl >= 5 or (lvl == 4 and strain in ("H", "S", "NT", "N")) or (lvl == 3 and strain in ("NT", "N"))

LIMIT_RE = re.compile(r"sign-?off|to play|preference|weak|preempt|minimum|no further|"
                      r"non-?forcing|limited|competitive|correct", re.I)
RANGE_RE = re.compile(r"(\d+)-(\d+) (?:HCP|points|total|support)", re.I)


def limited_meaning(m):
    if not m:
        return False
    if LIMIT_RE.search(m):
        return True
    for a, b in RANGE_RE.findall(m):
        if int(b) - int(a) <= 4:
            return True
    return False


def cell_of(calls, metas, dealer, i, call):
    """The last-chance cell of call i (call `call`) by its seat."""
    seat = SEATS[(SEATS.index(dealer) + i) % 4]
    part = SEATS[(SEATS.index(seat) + 2) % 4]
    seat_of = lambda j: SEATS[(SEATS.index(dealer) + j) % 4]  # noqa: E731
    pl = "none"
    for j in range(i - 1, -1, -1):
        if seat_of(j) == part:
            c = calls[j]
            if c == "Pass":
                pl = "pass"
            else:
                pl = "limited" if limited_meaning(metas[j]) else "unlimited"
            break
    after = calls[:i] + [call]
    lvl, who = contract_after(after, dealer)
    holder = "none" if who is None else ("us" if who in (seat, part) else "them")
    ends = (call == "Pass" and i >= 3 and calls[i - 1] == "Pass" and calls[i - 2] == "Pass"
            and any(c != "Pass" for c in calls[:i]))
    kind = "pass" if call == "Pass" else ("dbl" if call in ("X", "XX") else "bid")
    return f"{kind}|p={pl}|L{min(lvl, 4)}|{holder}|{'ends' if ends else 'open'}"


def side_calls_again(calls, dealer, i):
    seat = SEATS[(SEATS.index(dealer) + i) % 4]
    part = SEATS[(SEATS.index(seat) + 2) % 4]
    for j in range(i + 1, len(calls)):
        s = SEATS[(SEATS.index(dealer) + j) % 4]
        if s in (seat, part) and calls[j] != "Pass":
            return True
    return False


def par_rank_of(par):
    """rank of the par contract text ('4S N', '3NTX E', ...), 0 if passed out."""
    m = re.match(r"\s*([1-7])(NT|N|S|H|D|C)", par or "")
    if not m:
        return 0
    return br.rank(int(m[1]), "N" if m[2] in ("N", "NT") else m[2])


# ---------------------------------------------------------------- collect

def collect(args):
    os.makedirs(args.out, exist_ok=True)
    pos, cells = [], collections.defaultdict(lambda: [0, 0])
    if args.bidpbn:
        with open(args.bidpbn) as f:
            for line in f:
                b = json.loads(line)
                if "error" in b or not b.get("dd"):
                    continue
                calls = [c["call"] for c in b["calls"]]
                metas = [c.get("meaning") for c in b["calls"]]
                dealer = b["dealer"][0]
                for i, c in enumerate(calls):
                    cell = cell_of(calls, metas, dealer, i, c)
                    cells[cell][0] += 1
                    cells[cell][1] += side_calls_again(calls, dealer, i)
                    seat = SEATS[(SEATS.index(dealer) + i) % 4]
                    hand = hand_of(b["deal"], seat)
                    f_ = hand_features(hand)
                    if not strong_enough(f_):
                        continue
                    nxt = SEATS[(SEATS.index(seat) + 1) % 4]
                    pos.append({
                        "id": f"r:{b['board']}:{i}", "src": "random", "board": b["board"],
                        "seat": seat, "hand": hand, "next_hand": hand_of(b["deal"], nxt),
                        "auction": calls[:i], "call": c, "rule": b["calls"][i].get("rule"),
                        "dealer": dealer, "vul": b["vul"], "scoring": b.get("scoring", "MP"),
                        "cell": cell, "full": calls, "deal": b["deal"],
                        "contract": b["contract"], "declarer": b.get("declarer"),
                        "dd": b["dd"],
                    })
    if args.brill_dir:
        brill_positions(args, pos)
    with open(os.path.join(args.out, "positions.jsonl"), "w") as f:
        for p in pos:
            f.write(json.dumps(p) + "\n")
    with open(os.path.join(args.out, "cells.json"), "w") as f:
        json.dump({k: {"n": v[0], "again": v[1]} for k, v in sorted(cells.items())}, f, indent=0)
    print(f"collect: {len(pos)} positions, {len(cells)} cells", file=sys.stderr)


def brill_positions(args, pos):
    paths = []
    for d in sorted(glob.glob(os.path.join(args.brill_dir, "20*"))):
        if os.path.basename(d) >= args.since:
            paths += sorted(glob.glob(os.path.join(d, "*-field.pbn")))
    tables = []
    for p in paths:
        ts, _ = br.tables_of(br.parse_pbn(open(p).read()), args.us)
        sc = br.event_scoring(ts, "MP") if ts else "MP"
        for t in ts:
            t["scoring"] = sc
            t["file"] = os.path.basename(p)
        tables += ts
    rbb = args.rbb or "target/release/rbb"
    dd = br.dd_tables(tables, os.path.abspath(rbb), os.path.abspath(args.dd_cache))
    by_board = collections.defaultdict(list)
    for t in tables:
        by_board[(t["event"], t["date"], t["board"])].append(t)
    for t in tables:
        if not t["ours"]:
            continue
        calls = [c for c, _ in t["calls"]]
        metas = [m for _, m in t["calls"]]
        row = dd.get(t["deal"])
        if not row:
            continue
        field = [ft for ft in by_board[(t["event"], t["date"], t["board"])] if not ft["ours"]]
        field_c = collections.Counter(br.fmt_contract(ft["contract"]) for ft in field)
        dealer = t["first"]
        con = t["contract"]
        tricks = br.dd_of(row, con[3], con[1]) if con else 0
        ddrec = {"tricks": tricks, "score_ns": br.ns_score(con, tricks, t["vul"]),
                 "par_ns": row["par_ns"], "par": row.get("par"), "par_rank": row.get("par_rank")}
        for i, c in enumerate(calls):
            seat = SEATS[(SEATS.index(dealer) + i) % 4]
            if seat != "S":
                continue
            f_ = hand_features(t["hands"]["S"])
            if not strong_enough(f_):
                continue
            pos.append({
                "id": f"b:{t['date']}:{t['file']}:{t['board']}:{i}", "src": "brill",
                "event": t["event"], "date": t["date"], "board": t["board"],
                "seat": "S", "hand": t["hands"]["S"], "next_hand": t["hands"]["W"],
                "auction": calls[:i], "call": c, "rule": None, "dealer": dealer,
                "vul": t["vul"], "scoring": t["scoring"],
                "cell": cell_of(calls, metas, dealer, i, c), "full": calls,
                "deal": t["deal"], "contract": br.fmt_contract(con),
                "contract_t": con, "dd": ddrec, "field": dict(field_c.most_common(6)),
                "field_n": len(field),
            })


# -------------------------------------------------------------------- ask

FLOOR_RE = re.compile(r"^no further bid|^minimum|sign-?off|^weak|^competes|no game|"
                      r"nothing (more|extra)|^pass|preference", re.I)
GAME = {"C": 5, "D": 5, "H": 4, "S": 4, "N": 3}


def below_game(call):
    """A pass, double or a bid under game: the calls that can stop low."""
    if call in ("Pass", "X", "XX"):
        return True
    st = "N" if call.endswith("NT") else call[1]
    return int(call[0]) < GAME[st]

def compact_seat(s):
    return {"hcp": [s["hcp"]["lo"], s["hcp"]["hi"]],
            "tp": max(x["hi"] for x in s["tp"]),
            "len": [[x["lo"], x["hi"]] for x in s["len"]]}


def compact(d, want_cands=True):
    if "decision" not in d:
        return {"error": d.get("error", "?")}
    dc = d["decision"]
    k = d["knowledge"][-1] if d.get("knowledge") else None
    out = {"call": dc["call"] if isinstance(dc["call"], str) else br.call_name(dc["call"]),
           "rule": dc.get("rule"), "explanation": dc.get("explanation")}
    if want_cands:
        cs = []
        for c in dc["candidates"]:
            cs.append({"call": br.call_name(c["call"]),
                       "rule": f"{c['rule']['file'].split('rules/')[-1]}:{c['rule']['line']}",
                       "module": c["rule"]["module"], "priority": c["priority"],
                       "outcome": c["outcome"][:60], "explanation": c["explanation"][:80]})
        out["candidates"] = cs
    if k:
        out["seats"] = [compact_seat(s) for s in k["seats"]]
        out["sides"] = [{"forcing": s.get("forcing"), "by": s.get("forcing_by")} for s in k["sides"]]
    return out


def run_batch(rbb, cmd_extra, lines, cpus, knowledge=True, want_cands=True):
    """{id: compact answer}; each shard is one `rbb call --batch` process,
    read line by line so a large run never holds the full JSON."""
    shards = [lines[i::cpus] for i in range(cpus)]

    def one(sh):
        if not sh:
            return []
        with tempfile.TemporaryFile("w+") as inp:
            inp.write("".join(json.dumps(x) + "\n" for x in sh))
            inp.seek(0)
            p = subprocess.Popen([rbb, "call", "--batch"] + (["--knowledge"] if knowledge else []) + cmd_extra,
                                 stdin=inp, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
            res = []
            for l in p.stdout:
                try:
                    d = json.loads(l)
                except json.JSONDecodeError:
                    continue
                if "decision" not in d and "candidates" in d:
                    d = {"decision": d, "id": d.get("id")}  # without --knowledge the line is the decision
                res.append((d.get("id"), compact(d, want_cands) if "decision" in d else None))
            p.wait()
        return res
    out = {}
    with ThreadPoolExecutor(cpus) as ex:
        for res in ex.map(one, shards):
            for k, v in res:
                if v is not None:
                    out[k] = v
    return out


def chosen_of(b):
    for c in b["candidates"]:
        if c["call"] == b["call"] and c["outcome"].startswith("chosen"):
            return c
    return next((c for c in b["candidates"] if c["call"] == b["call"]), None)


def is_fallback(b, args_priority):
    ch = chosen_of(b)
    if ch is None:
        return False
    if not below_game(b["call"]):
        return False
    return (ch["priority"] <= args_priority or bool(FLOOR_RE.search(b.get("explanation") or ""))
            or {c["call"] for c in b["candidates"]} == {"Pass"})


def ask(args):
    """Stage 1: every kept position without knowledge (candidates and the
    chosen rule); stage 2: knowledge before and after, for the fallback
    choices only."""
    pos = [json.loads(l) for l in open(os.path.join(args.out, "positions.jsonl"))]
    cpus = int(os.environ.get("RBB_CPUS", "4"))
    results = {}
    for src, card, ew in (("random", args.card, args.ew_card), ("brill", args.brill_card, args.brill_card)):
        sel = [p for p in pos if p["src"] == src]
        if not sel:
            continue
        extra = ["-c", card, "--ew-card", ew, "--rules", args.rules]
        line = lambda p, hand, auc: {"id": p["id"], "hand": hand, "auction": " ".join(auc),  # noqa: E731
                                     "dealer": p["dealer"], "vul": p["vul"], "scoring": p["scoring"]}
        r1 = run_batch(args.rbb, extra, [line(p, p["hand"], p["auction"]) for p in sel], cpus, knowledge=False)
        keep = []
        for p in sel:
            b = r1.get(p["id"])
            if not b:
                continue
            if is_fallback(b, args.fallback_priority):
                keep.append(p)
                results[p["id"]] = {"before": b}
            else:
                results[p["id"]] = {"before": {"call": b["call"], "rule": b["rule"], "fallback": False}}
        before, after = [], []
        for p in keep:
            before.append(line(p, p["hand"], p["auction"]))
            a = p["auction"] + [p["call"]]
            if len(a) >= 4 and a[-3:] == ["Pass"] * 3 and any(c != "Pass" for c in a):
                continue
            after.append(line(p, p["next_hand"], a))
        rb = run_batch(args.rbb, extra, before, cpus)
        ra = run_batch(args.rbb, extra, after, cpus, want_cands=False)
        for p in keep:
            if p["id"] in rb:
                results[p["id"]] = {"before": rb[p["id"]]}
            if p["id"] in ra:
                results[p["id"]]["after"] = ra[p["id"]]
        print(f"ask {src}: {len(sel)} positions, {len(keep)} fallback, {len(after)} after", file=sys.stderr)
    with open(os.path.join(args.out, "answers.jsonl"), "w") as f:
        for k, v in results.items():
            f.write(json.dumps({"id": k, **v}) + "\n")


# ----------------------------------------------------------------- report



def seat_idx(s):
    return SEATS.index(s)


def errors_cost(p):
    """IMPs of contract error charged to the caller's side (p = 1)."""
    dd = p["dd"]
    con = p.get("contract_t")
    if con is None and p["src"] == "random":
        con = br.parse_contract(p["contract"], p.get("declarer") or "")
        con = None if con in (None, "?") else con
    pr = dd.get("par_rank") or par_rank_of(dd.get("par"))
    e = br.table_errors(con, dd["tricks"] if con else 0, p["vul"], dd["par_ns"], pr)
    side = 0 if p["seat"] in "NS" else 1
    return e["contract"][side], e["doubling"][side]


def evaluate(p, a, args, cells):
    b = a.get("before") or {}
    if "error" in b or "candidates" not in b:
        return None
    chosen = chosen_of(b)
    if chosen is None:
        return None
    cand_calls = {c["call"] for c in b["candidates"]}
    only_pass = cand_calls == {"Pass"}
    fallback = is_fallback(b, args.fallback_priority)
    f = hand_features(p["hand"])
    si = seat_idx(p["seat"])
    know = (a.get("after") or {}).get("seats") or b.get("seats")
    if not know:
        return None
    hmin, hmax = know[si]["hcp"]
    tpmax = know[si]["tp"]
    over_hcp = f["hcp"] - hmax
    over_tp = f["hcp"] + f["lp"] - tpmax
    kinds = []
    if over_hcp >= args.margin or over_tp >= args.margin:
        kinds.append("over-max")
    if f["six_five"] and f["hcp"] >= 10:
        kinds.append("6-5")
    if f["hcp"] - hmin >= args.extras and f["hcp"] >= args.extras_floor:
        kinds.append("extras")
    if not kinds and f["hcp"] >= hmax - 1 and f["hcp"] >= args.extras_floor:
        kinds.append("top")
    big = bool(kinds)
    side = 0 if p["seat"] in "NS" else 1
    sides = b.get("sides") or [{}, {}]
    names = {"N": "North", "E": "East", "S": "South", "W": "West"}
    fval = str(sides[side].get("forcing")).lower()
    forcing = fval not in ("none", "null")
    # A game force is met once the contract is at game: a pass there is a
    # slam judgment, not a missed force.
    if forcing and "game" in fval and at_game(p["auction"]):
        forcing = False
    by = sides[side].get("by")
    # Our own forcing call obliges partner to bid again: not a last chance.
    forced = forcing and by == names[p["seat"]]
    # Partner's force on us, passed anyway.
    passed_force = forcing and by is not None and by != names[p["seat"]] and b["call"] == "Pass"
    cell = cells.get(p["cell"])
    rate = cell["again"] / cell["n"] if cell and cell["n"] else None
    if rate is None:
        rate = 0.0 if p["cell"].endswith("ends") else 0.5
    last = (rate < args.last_chance) and not forced
    our_forcing = forcing
    return {"fallback": fallback, "big": big, "passed_force": passed_force, "only_pass": only_pass, "last": last,
            "rate": rate, "forcing_side": our_forcing, "over_hcp": over_hcp, "over_tp": over_tp, "kinds": kinds,
            "shown_hcp": [hmin, hmax], "shown_tp": tpmax,
            "hcp": f["hcp"], "shape": "".join(map(str, f["shape"])),
            "rule": chosen["rule"], "priority": chosen["priority"],
            "best_priority": max(c["priority"] for c in b["candidates"]),
            "explanation": b.get("explanation"), "call": b["call"],
            "same_as_played": b["call"] == p["call"]}


def pattern(p):
    """The calls before ours, leading passes dropped, Pass as P, suits
    renamed a, b, c, d in order of first appearance (so 1D P 1H P 1S and
    1C P 1D P 1H fall together), ours last as `_`."""
    a = list(p["auction"])
    while a and a[0] == "Pass":
        a.pop(0)
    names, out = {}, []
    for c in a:
        if c == "Pass":
            out.append("P")
        elif c in ("X", "XX") or c.endswith("NT"):
            out.append(c.replace("NT", "N"))
        else:
            st = c[1]
            if st not in names:
                names[st] = "abcd"[len(names)]
            out.append(c[0] + names[st])
    return " ".join(out + ["_"])


def report(args):
    cells = json.load(open(args.cells or os.path.join(args.out, "cells.json")))
    answers = {}
    for l in open(os.path.join(args.out, "answers.jsonl")):
        d = json.loads(l)
        answers[d["id"]] = d
    flags, n_eval = [], collections.Counter()
    for l in open(os.path.join(args.out, "positions.jsonl")):
        p = json.loads(l)
        a = answers.get(p["id"])
        if not a:
            continue
        ev = evaluate(p, a, args, cells)
        if ev is None:
            continue
        n_eval[p["src"]] += 1
        if not (ev["fallback"] and ev["big"]):
            continue
        ce, de = errors_cost(p)
        flags.append({**p, **ev, "board_cost": ce, "dbl_cost": de, "pattern": pattern(p)})
    # A board's cost is shared by its side's flags, so totals count it once.
    per = collections.Counter((f["src"], f.get("event"), f.get("date"), f["board"], f["seat"] in "NS") for f in flags)
    for f in flags:
        f["cost"] = f["board_cost"] / per[(f["src"], f.get("event"), f.get("date"), f["board"], f["seat"] in "NS")]
    out = {"evaluated": n_eval, "flags": flags}
    json.dump(out, open(os.path.join(args.out, "flags.json"), "w"))
    lines = render(flags, n_eval, cells, args)
    text = "\n".join(lines) + "\n"
    if args.md:
        open(args.md, "w").write(text)
    print(text)


def hand_text(f):
    """Brill hands are ours to show; Pavlicek's deals are not to be
    republished, so a random board shows HCP and shape only."""
    if f["src"] == "brill":
        return f["hand"]
    return f"{f['hcp']} HCP {'-'.join(str(len(x)) for x in f['hand'].split('.'))}"


def render(flags, n_eval, cells, args):
    L = []
    rnd = [f for f in flags if f["src"] == "random"]
    L.append(f"# Big hand stopped by a fallback call\n")
    L.append(f"Positions put to the engine: {dict(n_eval)}; flagged: random {len(rnd)}, "
             f"brill {len(flags) - len(rnd)}. Margin {args.margin}, fallback priority <= "
             f"{args.fallback_priority}, last chance under {args.last_chance}.\n")
    # last-chance table (pass cells)
    L.append("## Last-chance cells (100k, every call): how often our side calls again\n")
    L.append("| cell | calls | again |")
    L.append("|---|---:|---:|")
    top = sorted(((k, v) for k, v in cells.items() if v["n"] >= 2000), key=lambda kv: -kv[1]["n"])[:30]
    for k, v in top:
        L.append(f"| {k} | {v['n']} | {v['again'] / v['n']:.1%} |")
    L.append("")
    for src in ("random", "brill"):
        fl = [f for f in flags if f["src"] == src]
        if not fl:
            continue
        L.append(f"## {src}: severity split\n")
        L.append("| group | flags | share | mean cost | total cost | cost>0 |")
        L.append("|---|---:|---:|---:|---:|---:|")
        strict = [f for f in fl if f["kinds"] != ["top"]]
        for name, sel in (("big + last chance", [f for f in strict if f["last"]]),
                          ("big, partner still to speak", [f for f in strict if not f["last"]]),
                          ("  only Pass a candidate", [f for f in strict if f["only_pass"]]),
                          ("  passed partner's force", [f for f in strict if f.get("passed_force")]),
                          ("  kind over-max", [f for f in fl if "over-max" in f["kinds"]]),
                          ("  kind 6-5", [f for f in fl if "6-5" in f["kinds"]]),
                          ("  kind extras", [f for f in fl if "extras" in f["kinds"]]),
                          ("top of range only + last chance", [f for f in fl if f["kinds"] == ["top"] and f["last"]]),
                          ("top of range only, partner to speak", [f for f in fl if f["kinds"] == ["top"] and not f["last"]])):
            if not sel:
                continue
            tc = sum(f["cost"] for f in sel)
            L.append(f"| {name} | {len(sel)} | {len(sel) / len(fl):.0%} | {tc / len(sel):.2f} | "
                     f"{tc:.0f} | {sum(1 for f in sel if f['cost'] > 0) / len(sel):.0%} |")
        L.append("")
        groups = collections.defaultdict(list)
        for f in fl:
            if f["kinds"] != ["top"]:
                groups[(f["rule"], f["pattern"])].append(f)
        L.append(f"## {src}: top groups by total DD cost\n")
        L.append("| rule | auction | n | last% | cost | cost/n | example (board seat hand -> call; contract, par) |")
        L.append("|---|---|---:|---:|---:|---:|---|")
        for (rule, pat), sel in sorted(groups.items(), key=lambda kv: -sum(f["cost"] for f in kv[1]))[:args.top]:
            ex = max(sel, key=lambda f: f["cost"])
            lc = sum(f["last"] for f in sel) / len(sel)
            tc = sum(f["cost"] for f in sel)
            L.append(f"| {rule} | {pat} | {len(sel)} | {lc:.0%} | {tc:.0f} | {tc / len(sel):.2f} | "
                     f"{ex['board']} {ex['seat']} {hand_text(ex)} -> {ex['call']} ({ex['explanation'][:30]}); "
                     f"{ex['contract']}, par {ex['dd'].get('par')} |")
        L.append("(example: the group's costliest board; cost is the caller's side's contract "
                 "errors in IMPs against par, an undoubled overbid taken as doubled, shared "
                 "among that side's flags on the board)")
        L.append("")
        rules = collections.defaultdict(list)
        for f in fl:
            rules[f["rule"]].append(f)
        L.append(f"## {src}: by rule\n")
        L.append("| rule | n | last% | cost | cost/n |")
        L.append("|---|---:|---:|---:|---:|")
        for r, sel in sorted(rules.items(), key=lambda kv: -sum(f["cost"] for f in kv[1]))[:args.top]:
            tc = sum(f["cost"] for f in sel)
            L.append(f"| {r} | {len(sel)} | {sum(f['last'] for f in sel) / len(sel):.0%} | {tc:.0f} | {tc / len(sel):.2f} |")
        L.append("")
    return L


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    c = sub.add_parser("collect")
    c.add_argument("--out", required=True)
    c.add_argument("--bidpbn")
    c.add_argument("--brill-dir")
    c.add_argument("--since", default="2026-11-01")
    c.add_argument("--us", default="Rusty")
    c.add_argument("--rbb")
    c.add_argument("--dd-cache", default=".rbb-cache/dd.jsonl")
    a = sub.add_parser("ask")
    a.add_argument("--out", required=True)
    a.add_argument("--rbb", required=True)
    a.add_argument("--rules", required=True)
    a.add_argument("--card", default="21GF-DEFAULT")
    a.add_argument("--ew-card", default="21GF-GIB")
    a.add_argument("--brill-card", default="21GF-GIB")
    a.add_argument("--fallback-priority", type=int, default=-10)
    r = sub.add_parser("report")
    r.add_argument("--out", required=True)
    r.add_argument("--cells", help="cells.json of the 100k run (default DIR's)")
    r.add_argument("--margin", type=int, default=3)
    r.add_argument("--extras", type=int, default=6, help="HCP over the shown minimum")
    r.add_argument("--extras-floor", type=int, default=15)
    r.add_argument("--fallback-priority", type=int, default=-10)
    r.add_argument("--last-chance", type=float, default=0.15)
    r.add_argument("--top", type=int, default=20)
    r.add_argument("--md")
    args = ap.parse_args()
    {"collect": collect, "ask": ask, "report": report}[args.cmd](args)


if __name__ == "__main__":
    main()
