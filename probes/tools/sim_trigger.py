#!/usr/bin/env python3
"""Does the decision grey `grey_q` predict what running the simulator gains?
(docs/SIM-TRIGGER-PROOF.md, approved by Rick 2026-12-15.)

    sim_trigger.py sample --run DIR --input corpus=compare.json [--input random=...]
                          [--seed 1] [--per-cell 250] [--subsample 2000] [--card-prefix 21GF]
    sim_trigger.py run    --run DIR [--rbb target/release/rbb] [--cores 6] [--chunk 2000]
                          [--stages n40,act,fit,n500] [--limit N] [--types game,slam] [--no-gate]
    sim_trigger.py report --run DIR [--boot 500] [--boot-logit 40] [--out DIR/report.md]
    sim_trigger.py --self-test

The input is `rbb compare --grey --json` (docs/CONTRACT.md, "Grey in the review"): per
board the `grey` array aligned with `ours`, whose row i has `q`, the bidder's decision greys
about his partner after call i, per decision type (game, slam, grand, stoppers).

A decision point is call i of our auction: the position is the auction before it, the hand
of its bidder, `q_pre` from row i (his grey_q about partner from the knowledge after call
i-1, the decision he faces; `q` is after the call and is never read; a log without `q_pre`
is refused). Types that do not apply are absent from the dict. The game q is stop/try/bid
(three outcomes) but still 0-100, so the 10-point bins stand. Whole grey: `seat` row. Per board and type one point is kept (the lowest seeded
hash), then cells (source x type x grey_q bin of 10) keep their first `--per-cell` by a
second hash; weight = cell population / cell sample. A subsample of `--subsample` points
(stratified by cell) is also run at N = 500.

`run` makes four kinds of `rbb sim --batch` line per point, in resumable chunks under
cpu-gate, a cache keyed by point and stage in RUN/cache/<stage>.jsonl:
  n40  the position, 40 deals, per deal (arm A = deals 1-20, arm B = 21-40)
  n500 the same at 500 deals, on the subsample (the reference R)
  act  the same position with the other three hands predealt and no conditions: the
       sim's own referee scores the candidates on the ACTUAL deal (the realised gain)
  fit  the same with the engine's conditions: does the actual deal fit them
Outputs stay under RUN (the expert spread table is unlicensed: never commit them).
"""
import argparse
import collections
import gzip
import hashlib
import json
import math
import os
import random
import re
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
SEATS = "NESW"
SUITS = "SHDC"
TYPES = ["game", "slam", "grand", "stoppers"]
NBINS = 10
STRAIN_ORDER = "CDHSN"
# the combined-count line of the closeness baseline, per type
THRESH = {"game": 25.0, "slam": 33.0, "grand": 37.0, "stoppers": 25.0}
GAME_LEVEL = {"C": 5, "D": 5, "H": 4, "S": 4, "N": 3}
HCP_VAL = {"A": 4, "K": 3, "Q": 2, "J": 1}
BLANK_ROW = {"hcp": {"lo": 0, "hi": 37}, "len": [{"lo": 0, "hi": 13}] * 4}


# ------------------------------------------------------------------ basics

def h64(*parts):
    return int(hashlib.sha256("|".join(str(p) for p in parts).encode()).hexdigest()[:15], 16)


def qbin(q):
    return min(NBINS - 1, int(q) * NBINS // 100)


def vul_text(v):
    t = str(v).lower().replace("-", "").replace("_", "")
    if t in ("none", "nil", "o"):
        return "None"
    if t in ("ns", "northsouth"):
        return "NS"
    if t in ("ew", "eastwest"):
        return "EW"
    return "All"


def call_text(c):
    if isinstance(c, str):
        return {"Pass": "P", "Double": "X", "Redouble": "XX"}.get(c, c)
    b = c["Bid"]
    s = b["strain"]
    return f"{b['level']}{'NT' if s.startswith('No') else s[0]}"


def bid_rank(level, strain):
    return level * 5 + STRAIN_ORDER.index(strain)


def parse_contract(text):
    """'3N N', '4SX E' -> (level, strain, declarer); passed out or unparsable -> None."""
    m = re.match(r"^\s*(\d)(NT|N|C|D|H|S)(X*)\s+([NESW])", text or "")
    if not m:
        return None
    return int(m.group(1)), m.group(2)[0], m.group(4)


def parse_deal(deal):
    """'N:hand hand hand hand' -> {seat: 'S.H.D.C'}."""
    first, rest = deal.split(":", 1)
    hands = rest.split()
    i0 = SEATS.index(first)
    return {SEATS[(i0 + k) % 4]: hands[k] for k in range(4)}


def hcp(hand):
    return sum(HCP_VAL.get(ch, 0) for ch in hand)


def predeal_text(hand, seat):
    word = {"N": "north", "E": "east", "S": "south", "W": "west"}[seat]
    held = [f"{s}{h}" for s, h in zip(SUITS, hand.split(".")) if h]
    return f"predeal {word} {', '.join(held)}"


def side(seat):
    return "NS" if seat in "NS" else "EW"


def open_any(path):
    return gzip.open(path, "rt") if path.endswith(".gz") else open(path)


def read_jsonl(path):
    if not os.path.exists(path):
        return []
    with open(path) as f:
        return [json.loads(ln) for ln in f if ln.strip()]


def write_jsonl(path, rows):
    with open(path, "w") as f:
        for r in rows:
            f.write(json.dumps(r, separators=(",", ":")) + "\n")


# ------------------------------------------------------------- candidates

def rung_contract(level, strain, decl):
    return f"{level}{'NT' if strain == 'N' else strain}" + (f":{decl}" if decl else "")


def highest_bid(calls):
    best = -1
    for c in calls:
        m = re.match(r"^(\d)(NT|C|D|H|S)$", c)
        if m:
            best = max(best, bid_rank(int(m.group(1)), m.group(2)[0]))
    return best


def alt_game(prefix_calls, bidder, static_strain):
    """The strain of the alternative game of a 3NT-stoppers decision: the static strain if it is
    a suit, else the suit our side named in the auction so far (a major both of us named, else a
    major, else a minor both named, else a minor); None if there is none."""
    if static_strain != "N":
        return static_strain
    named = {"S": set(), "H": set(), "D": set(), "C": set()}
    for k, c in enumerate(prefix_calls):
        seat = SEATS[(SEATS.index(bidder) - len(prefix_calls) + k) % 4]
        m = re.match(r"^\d(C|D|H|S)$", c)
        if m and side(seat) == side(bidder):
            named[m.group(1)].add(seat)
    for pool in ("SH", "DC"):
        both = [s for s in pool if len(named[s]) == 2]
        if both:
            return both[0]
        one = [s for s in pool if named[s]]
        if one:
            return one[0]
    return None


def candidate_set(typ, contract, prefix_calls, bidder):
    """The candidate contracts of one decision and the index of the static one (the contract our
    auction reached). Returns ((candidates, static_index), None) or (None, reason)."""
    lv, st, decl = contract
    if typ == "stoppers":
        alt = alt_game(prefix_calls, bidder, st)
        if alt is None:
            return None, "no alternative game"
        pair = [(3, "N"), (GAME_LEVEL[alt], alt)]
    else:
        g = GAME_LEVEL[st]
        pair = {"game": [(g - 1, st) if lv >= g else (lv, st), (g, st)],
                "slam": [(g, st), (6, st)],
                "grand": [(6, st), (7, st)]}[typ]
    cands = []
    for lv_c, st_c in pair + [(lv, st)]:
        if (lv_c, st_c) not in [(x, y) for x, y, _ in cands]:
            cands.append((lv_c, st_c, decl if st_c == st else None))
    cur = highest_bid(prefix_calls)
    cands = [c for c in cands if c[0] <= 7 and (bid_rank(c[0], c[1]) >= cur or (c[0], c[1]) == (lv, st))]
    if len(cands) < 2:
        return None, "one candidate"
    cands.sort(key=lambda c: bid_rank(c[0], c[1]))
    idx = [i for i, c in enumerate(cands) if (c[0], c[1]) == (lv, st)][0]
    return ([rung_contract(*c) for c in cands], idx), None


# ----------------------------------------------------------------- sample

def extract_points(board, source, card_prefix, drops):
    """Every decision point of one compare board, as records (before sampling)."""
    ours = board.get("ours") or []
    grey = board.get("grey")
    if not grey or len(grey) != len(ours):
        drops["no grey"] += 1
        return []
    if card_prefix and not (str(board.get("ns_card", card_prefix)).startswith(card_prefix)
                            and str(board.get("ew_card", card_prefix)).startswith(card_prefix)):
        drops["card"] += 1
        return []
    contract = parse_contract(board.get("our_contract"))
    if not contract:
        drops["passed out"] += 1
        return []
    dealer = board["dealer"][0]
    hands = parse_deal(board["deal"])
    calls = [call_text(c) for c in ours]
    out = []
    for i, row in enumerate(grey):
        if "q_pre" not in row:
            sys.exit("sim_trigger: grey row without `q_pre` (board %s, call %d): this log predates the "
                     "decision grey before the call; regenerate it with a rbb that writes `q_pre` "
                     "(`q` is computed after the call and is not the decision point)" % (board.get("board"), i))
        bidder = SEATS[(SEATS.index(dealer) + i) % 4]
        for typ in TYPES:
            q = (row["q_pre"] or {}).get(typ)   # a type that does not apply is absent
            if q is None:
                continue
            if side(contract[2]) != side(bidder):
                drops["their contract"] += 1
                continue
            cs, why = candidate_set(typ, contract, calls[:i], bidder)
            if cs is None:
                drops[why] += 1
                continue
            pi = (SEATS.index(bidder) + 2) % 4
            sg = (row.get("seat") or [None] * 4)[pi]   # the bidder's view of his partner
            out.append({
                "source": source, "scenario": board.get("scenario", ""), "board": str(board["board"]),
                "i": i, "type": typ, "q": int(q), "qbin": qbin(q),
                "seat": bidder, "dealer": dealer, "vul": vul_text(board["vul"]),
                "hand": hands[bidder], "auction": " ".join(calls[:i]),
                "candidates": cs[0], "static": cs[1], "deal": board["deal"],
                "ns": board.get("ns_card", "21GF-DEFAULT"), "ew": board.get("ew_card", "21GF-DEFAULT"),
                "gwhole": sg[0] if sg else None, "hcp": hcp(hands[bidder]),
                "contract": board.get("our_contract"),
            })
    return out


def load_boards(path):
    with open_any(path) as f:
        d = json.load(f)
    return d["boards"] if isinstance(d, dict) else d


def sample_points(inputs, seed, per_cell, subsample, card_prefix, boards_by_source=None):
    drops = collections.Counter()
    picked = {}   # (source, scenario, board, type) -> the record with the lowest hash
    for source, path in inputs:
        boards = boards_by_source[source] if boards_by_source else load_boards(path)
        for b in boards:
            for r in extract_points(b, source, card_prefix, drops):
                key = (r["source"], r["scenario"], r["board"], r["type"])
                r["h1"] = h64(seed, "unit", *key, r["i"])
                if key not in picked or r["h1"] < picked[key]["h1"]:
                    picked[key] = r
    cells = collections.defaultdict(list)
    for r in picked.values():
        cells[(r["source"], r["type"], r["qbin"])].append(r)
    pts, stats = [], []
    for key in sorted(cells):
        pop = cells[key]
        pop.sort(key=lambda r: h64(seed, "cell", r["source"], r["scenario"], r["board"], r["type"]))
        keep = pop[:per_cell]
        for r in keep:
            r["weight"] = len(pop) / len(keep)
        stats.append({"source": key[0], "type": key[1], "bin": key[2], "population": len(pop), "sample": len(keep)})
        pts.extend(keep)
    # the R subsample: stratified by cell, proportional, at least min(2, n) a cell
    frac = min(1.0, subsample / max(1, len(pts)))
    bycell = collections.defaultdict(list)
    for r in pts:
        bycell[(r["source"], r["type"], r["qbin"])].append(r)
    for rs in bycell.values():
        rs.sort(key=lambda r: h64(seed, "sub", r["source"], r["scenario"], r["board"], r["type"]))
        k = min(len(rs), max(2, round(frac * len(rs))))
        for j, r in enumerate(rs):
            r["r_sample"] = j < k
            r["r_weight"] = r["weight"] * len(rs) / k if j < k else 0.0
    for r in pts:
        r["id"] = f"{r['source']}/{r['scenario']}/{r['board']}/{r['type']}"
        r.pop("h1", None)
    return pts, stats, drops


def cmd_sample(a):
    os.makedirs(a.run, exist_ok=True)
    inputs = [tuple(x.split("=", 1)) for x in a.input]
    pts, stats, drops = sample_points(inputs, a.seed, a.per_cell, a.subsample, a.card_prefix)
    write_jsonl(os.path.join(a.run, "points.jsonl"), pts)
    json.dump({"seed": a.seed, "per_cell": a.per_cell, "subsample": a.subsample, "cells": stats,
               "drops": dict(drops), "inputs": [list(i) for i in inputs]},
              open(os.path.join(a.run, "sample.json"), "w"), indent=1)
    sub = sum(1 for p in pts if p["r_sample"])
    print(f"sample: {len(pts)} points ({sub} in the N=500 subsample); drops {dict(drops)}")
    print("by type:", dict(collections.Counter(p["type"] for p in pts)))


# -------------------------------------------------------------------- run

def sim_line(p, stage):
    line = {"id": f"{p['id']}|{stage}", "hand": p["hand"], "auction": p["auction"], "dealer": p["dealer"],
            "vul": p["vul"], "scoring": "IMP", "seat": p["seat"], "candidates": p["candidates"],
            "static": p["static"]}
    if stage in ("n40", "n500"):
        line.update(deals=40 if stage == "n40" else 500, per_deal=True)
        return line
    hands = parse_deal(p["deal"])
    line["extra"] = "\n".join(predeal_text(hands[s], s) for s in SEATS if s != p["seat"])
    line["deals"] = 1
    line["fallback_below"] = 0
    if stage == "act":
        line["per_deal"] = True
        line["knowledge"] = [BLANK_ROW] * 4
    return line


def compact(res, stage, cores):
    """What one sim result line keeps in the cache."""
    if "error" in res:
        return {"id": res.get("id"), "error": res["error"]}
    out = {"id": res["id"], "empty": bool(res.get("empty")), "fallback": res.get("fallback") is not None,
           "accepted": (res.get("samples") or {}).get("accepted", 0),
           "ms": (res.get("ms") or {}).get("total", 0.0), "threads": res.get("threads", cores)}
    if stage in ("n40", "n500", "act"):
        out["imps"] = [[round(x, 3) for x in r["imps"]] for r in (res.get("per_deal") or [])]
    if stage == "n40":
        out["conditions"] = res.get("conditions")
    return out


def real_runner(a):
    gate = os.path.join(REPO, "cpu-gate.sh")

    def run(lines, ns, ew, stage):
        with tempfile.TemporaryDirectory() as td:
            fin, fout, ferr = (os.path.join(td, n) for n in ("in", "out", "err"))
            with open(fin, "w") as f:
                f.write("".join(json.dumps(x) + "\n" for x in lines))
            cmd = ([] if a.no_gate else [gate, "-c", str(a.cores)]) + [
                a.rbb, "sim", "--batch", "-c", ns, "--ew-card", ew, "--threads", str(a.cores)]
            if stage == "fit":
                cmd += ["--generate", "100"]
            with open(fin) as i, open(fout, "w") as o, open(ferr, "w") as e:
                r = subprocess.run(cmd, stdin=i, stdout=o, stderr=e)
            if r.returncode != 0:
                sys.exit(f"sim_trigger: rbb sim failed ({r.returncode}); stderr tail:\n" + open(ferr).read()[-800:])
            return [json.loads(ln) for ln in open(fout) if ln.strip()]
    return run


def run_stages(run_dir, stages, cores, chunk, limit, runner, log=print, types=None):
    pts = read_jsonl(os.path.join(run_dir, "points.jsonl"))
    cdir = os.path.join(run_dir, "cache")
    os.makedirs(cdir, exist_ok=True)
    for stage in stages:
        path = os.path.join(cdir, f"{stage}.jsonl")
        done = {r["id"] for r in read_jsonl(path)}
        todo = [p for p in pts if f"{p['id']}|{stage}" not in done and (stage != "n500" or p["r_sample"])
                and (not types or p["type"] in types)]
        if limit:
            todo = todo[:limit]
        log(f"stage {stage}: {len(todo)} to do, {len(done)} cached")
        groups = collections.defaultdict(list)
        for p in todo:
            groups[(p["ns"], p["ew"])].append(p)
        for (ns, ew), ps in groups.items():
            for k in range(0, len(ps), chunk):
                part = ps[k:k + chunk]
                t0 = time.time()
                res = runner([sim_line(p, stage) for p in part], ns, ew, stage)
                wall = time.time() - t0
                byid = {r.get("id"): r for r in res}
                with open(path, "a") as f:
                    for p in part:
                        r = byid.get(f"{p['id']}|{stage}")
                        if r is None:
                            continue
                        c = compact(r, stage, cores)
                        c["chunk_wall"], c["chunk_points"], c["cores"] = round(wall, 2), len(part), cores
                        f.write(json.dumps(c, separators=(",", ":")) + "\n")
                log(f"  {stage} {ns}/{ew}: {len(part)} points in {wall:.1f}s ({wall * cores / len(part):.2f} core-s each)")


def cmd_run(a):
    run_stages(a.run, a.stages.split(","), a.cores, a.chunk, a.limit, real_runner(a),
               types=a.types.split(",") if a.types else None)


# ------------------------------------------------------------------ score

def partner_hcp(conditions, bidder):
    """Partner's HCP range from the sim's condition lines for his seat (the leading lines are
    `hcp(seat) >= lo` and `hcp(seat) <= hi`; the long lines after them are not read): (lo, hi) or None."""
    if not conditions:
        return None
    pi = SEATS.index(bidder) ^ 2
    lines = conditions[pi] if pi < len(conditions) and conditions[pi] else []
    lo = hi = None
    for ln in lines:
        m = re.fullmatch(r"hcp\(\w+\)\s*(>=|<=|==)\s*(\d+)", ln.strip())
        if not m:
            continue
        v = int(m.group(2))
        if m.group(1) in (">=", "=="):
            lo = v if lo is None else max(lo, v)
        if m.group(1) in ("<=", "=="):
            hi = v if hi is None else min(hi, v)
    if lo is None and hi is None:
        return None
    return (lo if lo is not None else 0, hi if hi is not None else 37)


def choose(imps, lo, hi):
    """An arm's choice from per-deal IMPs against the static (deals lo..hi): the candidate with the
    highest mean IMPs, or None (keep the static) unless something beats it."""
    rows = imps[lo:hi]
    if not rows:
        return None
    n = len(rows[0])
    means = [sum(r[j] for r in rows) / len(rows) for j in range(n)]
    best = max(range(n), key=lambda j: (means[j], -j))
    return best if means[best] > 1e-9 else None


def join_results(run_dir):
    """One row per scored point, the stages joined."""
    pts = read_jsonl(os.path.join(run_dir, "points.jsonl"))
    cache = {s: {r["id"]: r for r in read_jsonl(os.path.join(run_dir, "cache", f"{s}.jsonl"))}
             for s in ("n40", "n500", "act", "fit")}
    rows, excluded = [], collections.Counter()
    for p in pts:
        n40, act = cache["n40"].get(f"{p['id']}|n40"), cache["act"].get(f"{p['id']}|act")
        if not n40 or not act:
            excluded["not run"] += 1
            continue
        if "error" in n40 or "error" in act:
            excluded["error"] += 1
            continue
        if n40["empty"] or n40["accepted"] < 40 or not act.get("imps"):
            excluded["empty or thin sample"] += 1
            continue
        st = p["static"]
        imps, aimp = n40["imps"], act["imps"][0]
        a_ch, b_ch = choose(imps, 0, 20), choose(imps, 20, 40)
        ach, bch = (st if a_ch is None else a_ch), (st if b_ch is None else b_ch)
        g = aimp[ach] if a_ch is not None else 0.0
        pr = partner_hcp(n40.get("conditions"), p["seat"])
        row = dict(p)
        row.update({
            "a_choice": ach, "b_choice": bch, "changed": a_ch is not None, "gain": g, "agree": ach == bch,
            "pos": (a_ch is not None and g > 0),
            "half": (int(p["board"]) if p["board"].isdigit() else h64(p["board"])) % 2,
            "bkey": f"{p['source']}|{p['scenario']}|{p['board']}",
            "pwidth": (pr[1] - pr[0]) if pr else None,
            "closeness": (abs(p["hcp"] + (pr[0] + pr[1]) / 2 - THRESH[p["type"]]) if pr else None),
            "fit": None,
        })
        f = cache["fit"].get(f"{p['id']}|fit")
        if f and "error" not in f:
            row["fit"] = (not f["empty"]) and f["accepted"] >= 1 and not f["fallback"]
        r5 = cache["n500"].get(f"{p['id']}|n500")
        if r5 and "error" not in r5 and not r5["empty"] and r5["accepted"] >= 100:
            ri = r5["imps"]
            means = [sum(r[j] for r in ri) / len(ri) for j in range(len(ri[0]))]
            best = max(range(len(means)), key=lambda j: (means[j], -j))
            row["r_gain_a"] = means[ach]
            row["r_best"] = max(means[best], 0.0)
            row["r_choice"] = best if means[best] > 1e-9 else st
            row["r_a_agree"] = row["r_choice"] == ach
            # the 40 deals of the n40 run should be the first 40 of the 500 (one seeded stream)
            row["stream_same"] = all(abs(x - y) < 1e-6 for r1, r2 in zip(ri[:40], imps) for x, y in zip(r1, r2))
        rows.append(row)
    return rows, excluded, cache


# ------------------------------------------------------------------- stats

def wmean(rows, key, wkey="weight"):
    w = sum(r[wkey] for r in rows)
    return sum(r[key] * r[wkey] for r in rows) / w if w else float("nan")


def auc(scores, labels, weights):
    """Weighted AUC, ties as half; nan when a class is empty."""
    idx = sorted(range(len(scores)), key=lambda i: scores[i])
    wp = sum(w for w, l in zip(weights, labels) if l)
    wn = sum(w for w, l in zip(weights, labels) if not l)
    if wp <= 0 or wn <= 0:
        return float("nan")
    acc = neg_below = 0.0
    i = 0
    while i < len(idx):
        j = i
        while j < len(idx) and scores[idx[j]] == scores[idx[i]]:
            j += 1
        tp = sum(weights[k] for k in idx[i:j] if labels[k])
        tn = sum(weights[k] for k in idx[i:j] if not labels[k])
        acc += tp * (neg_below + 0.5 * tn)
        neg_below += tn
        i = j
    return acc / (wp * wn)


def clusters(rows):
    c = collections.defaultdict(list)
    for r in rows:
        c[r["bkey"]].append(r)
    return list(c.values())


def resample(cl, rng):
    out = []
    for _ in range(len(cl)):
        out.extend(cl[rng.randrange(len(cl))])
    return out


def pct_ci(vals):
    v = sorted(x for x in vals if x == x)
    if len(v) < 5:
        return (float("nan"), float("nan"))
    return v[int(0.025 * (len(v) - 1))], v[int(math.ceil(0.975 * (len(v) - 1)))]


def boot(rows, fn, nboot, seed=7):
    """Board-clustered bootstrap of fn(rows): (value, lo, hi)."""
    v = fn(rows)
    if nboot <= 0 or not rows:
        return v, float("nan"), float("nan")
    rng = random.Random(seed)
    cl = clusters(rows)
    lo, hi = pct_ci([fn(resample(cl, rng)) for _ in range(nboot)])
    return v, lo, hi


# the predictors of the label: grey_q and the baselines (higher score = more likely positive)
PREDICTORS = [
    ("grey_q", lambda r: r["q"]),
    ("whole grey", lambda r: r["gwhole"]),
    ("closeness", lambda r: None if r["closeness"] is None else -r["closeness"]),
    ("range width", lambda r: r["pwidth"]),
    ("my HCP", lambda r: r["hcp"]),
]


def auc_of(rows, pred, label="pos", wkey="weight"):
    xs = [(pred(r), bool(r[label]), r[wkey]) for r in rows if pred(r) is not None]
    return auc([x[0] for x in xs], [x[1] for x in xs], [x[2] for x in xs])


def best_orient(v):
    return v if v != v else max(v, 1 - v)


def solve(A, b):
    n = len(b)
    M = [row[:] + [b[i]] for i, row in enumerate(A)]
    for c in range(n):
        piv = max(range(c, n), key=lambda r: abs(M[r][c]))
        M[c], M[piv] = M[piv], M[c]
        d = M[c][c] if abs(M[c][c]) > 1e-12 else 1e-12
        for r in range(c + 1, n):
            f = M[r][c] / d
            for k in range(c, n + 1):
                M[r][k] -= f * M[c][k]
    x = [0.0] * n
    for r in range(n - 1, -1, -1):
        d = M[r][r] if abs(M[r][r]) > 1e-12 else 1e-12
        x[r] = (M[r][n] - sum(M[r][k] * x[k] for k in range(r + 1, n))) / d
    return x


def fit_logistic(X, y, w, iters=8, ridge=1e-4):
    """Weighted logistic regression by IRLS; X rows include the intercept."""
    k = len(X[0])
    beta = [0.0] * k
    for _ in range(iters):
        H = [[0.0] * k for _ in range(k)]
        g = [0.0] * k
        for xi, yi, wi in zip(X, y, w):
            z = sum(b * x for b, x in zip(beta, xi))
            p = 1 / (1 + math.exp(-max(-30, min(30, z))))
            s = wi * p * (1 - p)
            for a in range(k):
                g[a] += wi * (yi - p) * xi[a]
                for b in range(a, k):
                    H[a][b] += s * xi[a] * xi[b]
        for a in range(k):
            H[a][a] += ridge
            for b in range(a):
                H[a][b] = H[b][a]
        step = solve(H, g)
        beta = [b + s for b, s in zip(beta, step)]
        if max(abs(s) for s in step) < 1e-6:
            break
    return beta


LOGIT_NAMES = (["intercept", "grey_q/100"] + [f"type={t}" for t in TYPES[1:]]
               + ["my HCP/10", "closeness/10", "range width/10"])


def design(rows):
    """Intercept, grey_q/100, type dummies (game is the base), my HCP/10, closeness/10, partner's
    range width/10; rows lacking closeness or width are dropped. Weights average 1."""
    X, y, w = [], [], []
    for r in rows:
        if r["closeness"] is None or r["pwidth"] is None:
            continue
        X.append([1.0, r["q"] / 100.0] + [1.0 if r["type"] == t else 0.0 for t in TYPES[1:]]
                 + [r["hcp"] / 10.0, r["closeness"] / 10.0, r["pwidth"] / 10.0])
        y.append(1.0 if r["pos"] else 0.0)
        w.append(r["weight"])
    s, n = sum(w) or 1.0, len(w)
    return X, y, [wi * n / s for wi in w]


# ------------------------------------------------------------------ report

def fmt(x, d=2):
    return "n/a" if x != x else f"{x:.{d}f}"


def fci(t, d=2):
    return f"{fmt(t[0], d)} [{fmt(t[1], d)}, {fmt(t[2], d)}]"


def gain_table(rows, nboot):
    """Gain by grey_q bin: n, weighted mean realised gain with CI, share changed, A/B agreement,
    R's expected gain of A's choice on the subsample."""
    out = ["| bin | n | mean gain (IMPs) [95% CI] | A changes | A/B agree | R exp. gain of A's choice (n) |",
           "|---|---:|---|---:|---:|---|"]
    for b in range(NBINS):
        rs = [r for r in rows if r["qbin"] == b]
        if not rs:
            continue
        t = boot(rs, lambda x: wmean(x, "gain"), nboot) if len(rs) > 1 else (rs[0]["gain"], float("nan"), float("nan"))
        rr = [r for r in rs if "r_gain_a" in r and r["r_weight"] > 0]
        rtxt = f"{wmean(rr, 'r_gain_a', 'r_weight'):+.2f} ({len(rr)})" if rr else "-"
        out.append(f"| {b * 10}-{b * 10 + 9 if b < 9 else 100} | {len(rs)} | {fci(t)} | "
                   f"{100 * wmean(rs, 'changed_i'):.0f}% | {100 * wmean(rs, 'agree_i'):.0f}% | {rtxt} |")
    return "\n".join(out)


def curve(rows):
    """The trigger curve: threshold t, share of decisions simmed, share of the net and of the
    positive gain captured; with the sim always / never / oracle lines."""
    W = sum(r["weight"] for r in rows)
    net = sum(r["weight"] * r["gain"] for r in rows)
    pos = sum(r["weight"] * max(r["gain"], 0) for r in rows)
    out = ["| t (grey_q >=) | simmed | net gain captured | positive gain captured |", "|---:|---:|---:|---:|"]
    for t in range(0, 101, 10):
        s = [r for r in rows if r["q"] >= t]
        sw = sum(r["weight"] for r in s)
        n = sum(r["weight"] * r["gain"] for r in s)
        p = sum(r["weight"] * max(r["gain"], 0) for r in s)
        if net > 0 and pos > 0:
            out.append(f"| {t} | {100 * sw / W:.0f}% | {100 * n / net:.0f}% | {100 * p / pos:.0f}% |")
        else:
            out.append(f"| {t} | {100 * sw / W:.0f}% | n/a | n/a |")
    out.append("")
    out.append(f"Reference lines (IMPs a decision, weighted): sim always {net / W:+.3f}; sim never +0.000; "
               f"oracle (sim exactly where its choice gains on the deal) {pos / W:+.3f}.")
    return "\n".join(out)


def marks(rows):
    """Section 7's bar for the trigger curve: a threshold with at most 40% simmed and at least 70%
    of sim-always's net gain, a positive mean gain above it."""
    W = sum(r["weight"] for r in rows)
    net = sum(r["weight"] * r["gain"] for r in rows)
    ok = []
    for t in range(0, 100, 10):
        s = [r for r in rows if r["q"] >= t]
        if not s or net <= 0:
            continue
        sw = sum(r["weight"] for r in s) / W
        cap = sum(r["weight"] * r["gain"] for r in s) / net
        if sw <= 0.40 and cap >= 0.70 and wmean(s, "gain") > 0:
            ok.append((t, sw, cap))
    if ok:
        t, sw, cap = ok[0]
        return f"Curve mark (section 7, item 2): met at t = {t} ({100 * sw:.0f}% simmed, {100 * cap:.0f}% of the net gain)."
    return "Curve mark (section 7, item 2): not met at any threshold (at most 40% simmed and at least 70% of the net gain)."


def report_text(rows, excluded, cache, nboot, nlogit, run_dir):
    for r in rows:
        r["changed_i"] = 1.0 if r["changed"] else 0.0
        r["agree_i"] = 1.0 if r["agree"] else 0.0
    L = ["# Sim trigger proof: report\n"]
    L.append(f"Run: `{run_dir}`. {len(rows)} decision points scored; excluded {dict(excluded)}. "
             f"Gain is in IMPs on the ACTUAL deal (the sim's referee) of arm A's choice (deals 1-20) "
             f"against the static, the contract our auction reached; 0 where A keeps the static. "
             f"Weights are cell population / cell sample. Intervals: board-clustered bootstrap, "
             f"{nboot} resamples.\n")
    srcs = sorted({r["source"] for r in rows})
    groups = [("all sources", rows)] + [(f"source {s}", [r for r in rows if r["source"] == s]) for s in srcs]
    for gname, grows in groups:
        L.append(f"## {gname}\n")
        halves = " / ".join((f"{wmean([r for r in grows if r['half'] == h], 'gain'):+.3f}"
                             if any(r["half"] == h for r in grows) else "n/a") for h in (0, 1))
        L.append(f"Mean gain over all decisions: {fci(boot(grows, lambda x: wmean(x, 'gain'), nboot), 3)}; "
                 f"halves (even / odd boards): {halves}.\n")
        for typ in ["all types"] + TYPES:
            tr = grows if typ == "all types" else [r for r in grows if r["type"] == typ]
            if len(tr) < 5:
                L.append(f"### {gname}, {typ}: {len(tr)} points (too few)\n")
                continue
            npos = sum(1 for r in tr if r["pos"])
            L.append(f"### {gname}, {typ} ({len(tr)} points, {npos} where A changes and gains)\n")
            L.append("**Gain by grey_q bin**\n")
            L.append(gain_table(tr, max(nboot // 2, 0)))
            L.append("\n**Trigger curve**\n")
            L.append(curve(tr))
            L.append("\n" + marks(tr))
            L.append("\n**AUC of \"A changes the call and gains\"** (95% CI; the difference from grey_q is paired)\n")
            L.append("| predictor | AUC [95% CI] | ΔAUC grey_q minus this [95% CI] | halves (even / odd) |")
            L.append("|---|---|---|---|")
            if npos < 5:
                L.append("| (fewer than 5 positives: no AUC) | | | |")
            else:
                q_auc = lambda x: auc_of(x, PREDICTORS[0][1])  # noqa: E731
                for name, fn in PREDICTORS:
                    orient = name in ("whole grey", "my HCP")
                    f1 = (lambda x, fn=fn, o=orient: best_orient(auc_of(x, fn)) if o else auc_of(x, fn))
                    t = boot(tr, f1, nboot)
                    d = "-" if name == "grey_q" else fci(boot(tr, lambda x, f1=f1: q_auc(x) - f1(x), nboot), 3)
                    hv = [f1([r for r in tr if r["half"] == h]) for h in (0, 1)]
                    L.append(f"| {name}{' (best orientation)' if orient else ''} | {fci(t, 3)} | {d} | "
                             f"{fmt(hv[0], 3)} / {fmt(hv[1], 3)} |")
            rr = [r for r in tr if "r_best" in r and r["r_weight"] > 0]
            if len(rr) >= 20:
                for r in rr:
                    r["pos_r"] = r["r_best"] > 0.1
                if sum(1 for r in rr if r["pos_r"]) >= 5:
                    t = boot(rr, lambda x: auc_of(x, PREDICTORS[0][1], "pos_r", "r_weight"), nboot // 2)
                    L.append(f"\nAUC of grey_q for the R label (the best candidate's expected gain > 0.1 IMP), "
                             f"on the N=500 subsample ({len(rr)} points): {fci(t, 3)}")
            L.append("\n**AUC of grey_q within strata of my HCP**\n")
            L.append("| my HCP | n | positives | AUC [95% CI] |\n|---|---:|---:|---|")
            for nm, lo, hi in (("<= 11", 0, 11), ("12-15", 12, 15), ("16+", 16, 40)):
                s = [r for r in tr if lo <= r["hcp"] <= hi]
                np_ = sum(1 for r in s if r["pos"])
                cell = fci(boot(s, lambda x: auc_of(x, PREDICTORS[0][1]), nboot // 2), 3) if np_ >= 5 and len(s) - np_ >= 5 else "n/a"
                L.append(f"| {nm} | {len(s)} | {np_} | {cell} |")
            fit = [r for r in tr if r["fit"] is not None]
            if fit:
                L.append("\n**Gain by sampler fit** (the actual deal meets every hidden seat's conditions)\n")
                for lab, val in (("fits", True), ("does not fit", False)):
                    s = [r for r in fit if r["fit"] is val]
                    if s:
                        L.append(f"- {lab}: {len(s)} points, mean gain {wmean(s, 'gain'):+.3f}")
            ra = [r for r in tr if "r_a_agree" in r]
            if ra:
                ag = [r for r in ra if r["r_a_agree"]]
                dg = [r for r in ra if not r["r_a_agree"]]
                L.append(f"\n**A against R** ({len(ra)} points): A makes R's choice on {100 * len(ag) / len(ra):.0f}%; "
                         f"mean gain where it does {wmean(ag, 'gain') if ag else float('nan'):+.3f}, "
                         f"where it does not {wmean(dg, 'gain') if dg else float('nan'):+.3f}. "
                         f"The N=40 stream is the first 40 of the N=500 on "
                         f"{100 * sum(1 for r in ra if r.get('stream_same')) / len(ra):.0f}% of them.")
            L.append("")
    L.append("## Logistic fit (all points)\n")
    X, y, w = design(rows)
    if len(X) >= 30 and 5 <= sum(y) < len(y) - 5:
        beta = fit_logistic(X, y, w)
        rng = random.Random(11)
        cl = clusters([r for r in rows if r["closeness"] is not None and r["pwidth"] is not None])
        boots = []
        for _ in range(nlogit):
            Xb, yb, wb = design(resample(cl, rng))
            if 5 <= sum(yb) < len(yb) - 5:
                boots.append(fit_logistic(Xb, yb, wb))
        L.append(f"Label: A changes the call and gains. {len(X)} points, {int(sum(y))} positive; "
                 f"{len(boots)} cluster-bootstrap refits.\n")
        L.append("| term | coefficient [95% CI] |\n|---|---|")
        for k, nm in enumerate(LOGIT_NAMES):
            lo, hi = pct_ci([b[k] for b in boots])
            L.append(f"| {nm} | {beta[k]:+.3f} [{fmt(lo, 3)}, {fmt(hi, 3)}] |")
    else:
        L.append("Too few points or positives (or no closeness / width) for the logistic fit.")
    L.append("\n## Timing\n")
    L.append(timing_text(rows, cache))
    return "\n".join(L)


def timing_text(rows, cache):
    out = ["| stage | type | points | mean sim ms | core-s a point (sim) | wall core-s a point (with engine) |",
           "|---|---|---:|---:|---:|---:|"]
    types = {r["id"]: r["type"] for r in rows}
    for stage in ("n40", "n500", "act", "fit"):
        for typ in TYPES:
            rs = [c for i, c in cache[stage].items() if types.get(i.rsplit("|", 1)[0]) == typ and "ms" in c]
            if not rs:
                continue
            ms = sum(c["ms"] for c in rs) / len(rs)
            cs = sum(c["ms"] / 1000 * max(1, c.get("threads", 1)) for c in rs) / len(rs)
            wall = sum(c["chunk_wall"] * c["cores"] / c["chunk_points"] for c in rs) / len(rs)
            out.append(f"| {stage} | {typ} | {len(rs)} | {ms:.0f} | {cs:.2f} | {wall:.2f} |")
    return "\n".join(out)


def cmd_report(a):
    rows, excluded, cache = join_results(a.run)
    if not rows:
        sys.exit("sim_trigger report: no scored points (run first)")
    txt = report_text(rows, excluded, cache, a.boot, a.boot_logit, a.run)
    out = a.out or os.path.join(a.run, "report.md")
    open(out, "w").write(txt + "\n")
    json.dump(rows, open(os.path.join(a.run, "scored.json"), "w"))
    print(f"wrote {out}")


# --------------------------------------------------------------- self-test

def synth_board(rng, k):
    """A compare-shaped board: a random deal, a 1NT-2C-2D-3NT auction, a grey log with random q."""
    deck = [s + r for s in "SHDC" for r in "AKQJT98765432"]
    rng.shuffle(deck)
    hands = []
    for h in range(4):
        cs = deck[13 * h:13 * h + 13]
        hands.append(".".join("".join(sorted((c[1] for c in cs if c[0] == s), key="AKQJT98765432".index))
                              for s in "SHDC"))
    calls = ["1NT", "P", "2C", "P", "2D", "P", "3NT", "P", "P", "P"]

    def c(t):
        if t == "P":
            return "Pass"
        return {"Bid": {"level": int(t[0]), "strain": {"NT": "NoTrump", "C": "Clubs", "D": "Diamonds"}[t[1:]]}}
    grey = []
    for i in range(len(calls)):
        q = {}
        if i < 8:
            q["game"] = rng.randrange(0, 101)
        if i in (2, 4, 6):
            q["slam"] = rng.randrange(0, 101)
        if i == 4:
            q["stoppers"] = rng.randrange(0, 101)
        seat = [[60, 50, 70]] * 4
        seat[i % 4] = None   # the bidder's own seat
        grey.append({"public": [[100, 100, 100]] * 4, "seat": seat, "q_pre": q,
                     "q": {"game": rng.randrange(0, 101)}})
    return {"scenario": "Synth", "ns_card": "21GF-DEFAULT", "ew_card": "21GF-DEFAULT", "board": str(k),
            "dealer": "North", "vul": rng.choice(["None", "NS", "EW", "All"]), "scoring": "Matchpoints",
            "deal": "N:" + " ".join(hands), "ours": [c(t) for t in calls], "our_contract": "3N N", "grey": grey}


def stub_runner(qbyid):
    """A fake `rbb sim --batch` with a planted effect: candidate j > 0 beats the static by an edge
    that grows with the position's q (read from qbyid), plus noise. Deterministic by position."""
    def run(lines, ns, ew, stage):
        out = []
        for ln in lines:
            q = qbyid[ln["id"].rsplit("|", 1)[0]]
            nc, st, n = len(ln["candidates"]), ln["static"], ln.get("deals", 1)
            edge = 3.0 * (q / 100.0) ** 2 - 0.3
            r0 = random.Random(h64("stub", ln["hand"], ln["auction"], stage == "act"))
            rows = [[0.0 if j == st else r0.gauss(edge, 6.0) for j in range(nc)] for _ in range(n)]
            res = {"id": ln["id"], "samples": {"accepted": n}, "ms": {"total": 5.0}, "threads": 2,
                   "conditions": [[], ["hcp(east) >= 15", "hcp(east) <= 17", "((hcp(east) >= 16) || (x))"], [], []]}
            if stage == "fit":
                res["samples"]["accepted"] = 1 if r0.random() < 0.8 else 0
                res["empty"] = res["samples"]["accepted"] == 0
            else:
                res["per_deal"] = [{"imps": r, "score": r, "mp": r} for r in rows]
            out.append(res)
        return out
    return run


def cmd_self_test(a):
    rng = random.Random(5)
    with tempfile.TemporaryDirectory() as td:
        boards = [synth_board(rng, k) for k in range(1, 401)]
        for k in range(10):   # boards our side did not declare
            b = synth_board(rng, 1000 + k)
            b["our_contract"] = "3N E"
            boards.append(b)
        bsrc = {"corpus": boards[:250], "random": boards[250:]}
        ins = [("corpus", ""), ("random", "")]
        pts, stats, drops = sample_points(ins, 1, 40, 150, "21GF", bsrc)
        assert pts and all("weight" in p for p in pts), "sample empty"
        assert drops["their contract"] > 0, "declarer filter did not fire"
        assert len({(p["source"], p["board"], p["type"]) for p in pts}) == len(pts), "two points a board and type"
        cells = collections.defaultdict(float)
        for p in pts:
            cells[(p["source"], p["type"], p["qbin"])] += p["weight"]
        pop = {(s["source"], s["type"], s["bin"]): s["population"] for s in stats}
        assert all(abs(cells[k] - pop[k]) < 1e-6 for k in pop), "weights do not sum to the population"
        assert 0 < sum(1 for p in pts if p["r_sample"]) <= 200
        for p in pts:
            assert 2 <= len(p["candidates"]) <= 4 and p["static"] < len(p["candidates"])
        pts2, _, _ = sample_points(ins, 1, 40, 150, "21GF", bsrc)
        assert [p["id"] for p in pts] == [p["id"] for p in pts2], "sampling not deterministic"
        run_dir = os.path.join(td, "run")
        os.makedirs(run_dir)
        write_jsonl(os.path.join(run_dir, "points.jsonl"), pts)
        base = stub_runner({p["id"]: p["q"] for p in pts})
        calls = []

        def runner(lines, ns, ew, stage):
            calls.append((stage, len(lines)))
            return base(lines, ns, ew, stage)
        quiet = lambda s: None  # noqa: E731
        run_stages(run_dir, ["n40", "act", "fit", "n500"], 2, 100, 0, runner, log=quiet)
        n1 = len(calls)
        run_stages(run_dir, ["n40", "act", "fit", "n500"], 2, 100, 0, runner, log=quiet)
        assert len(calls) == n1, "second run did work: the cache is not keyed"
        path = os.path.join(run_dir, "cache", "n40.jsonl")
        rows = read_jsonl(path)
        write_jsonl(path, rows[:len(rows) // 2])
        run_stages(run_dir, ["n40"], 2, 100, 0, runner, log=quiet)
        assert len(read_jsonl(path)) == len(rows), "resume did not refill"
        scored, excluded, cache = join_results(run_dir)
        assert len(scored) > len(pts) * 0.9, (len(scored), len(pts), excluded)
        hi = [r for r in scored if r["q"] >= 70]
        lo = [r for r in scored if r["q"] < 30]
        assert wmean(hi, "gain") > wmean(lo, "gain"), "planted effect not seen"
        t = boot(scored, lambda x: auc_of(x, PREDICTORS[0][1]), 100)
        assert t[0] > 0.55 and t[1] > 0.5, f"AUC {t}"
        txt = report_text(scored, excluded, cache, 60, 5, run_dir)
        for needle in ("Gain by grey_q bin", "Trigger curve", "AUC of \"A changes", "Logistic fit", "Timing",
                       "within strata", "Curve mark"):
            assert needle in txt, needle
        assert abs(auc([1, 2, 3, 4], [0, 0, 1, 1], [1] * 4) - 1) < 1e-9
        assert abs(auc([4, 3, 2, 1], [0, 0, 1, 1], [1] * 4)) < 1e-9
        assert abs(auc([1, 1, 1, 1], [0, 1, 0, 1], [1] * 4) - 0.5) < 1e-9
        r2 = random.Random(2)
        X = [[1.0, r2.random()] for _ in range(600)]
        y = [1.0 if r2.random() < 1 / (1 + math.exp(-(-1 + 3 * x[1]))) else 0.0 for x in X]
        b = fit_logistic(X, y, [1.0] * 600)
        assert 1.5 < b[1] < 4.5, b
        cs, _ = candidate_set("game", (3, "N", "N"), ["1NT", "P", "2C", "P"], "N")
        assert cs == (["2NT:N", "3NT:N"], 1), cs
        cs, _ = candidate_set("slam", (4, "S", "S"), ["1S", "P"], "N")
        assert cs == (["4S:S", "6S:S"], 0), cs
        assert candidate_set("stoppers", (3, "N", "N"), ["1NT", "P"], "N")[0] is None
        cs, _ = candidate_set("stoppers", (3, "N", "N"), ["1S", "P", "2S", "P"], "N")
        assert cs == (["3NT:N", "4S"], 0), cs
        bad = dict(boards[0])
        bad["grey"] = [{k: v for k, v in r.items() if k != "q_pre"} for r in bad["grey"]]
        try:
            extract_points(bad, "x", "21GF", collections.Counter())
            raise AssertionError("a log without q_pre was accepted")
        except SystemExit as e:
            assert "q_pre" in str(e)
        pb = extract_points(boards[0], "x", "21GF", collections.Counter())
        assert pb and all(p["hand"].count(".") == 3 for p in pb)
        line = sim_line(pts[0], "act")
        assert line["extra"].count("predeal") == 3 and line["deals"] == 1
        print(txt[:1800])
    print("sim_trigger self-test: OK")


# -------------------------------------------------------------------- main

def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--self-test", action="store_true")
    sub = ap.add_subparsers(dest="cmd")
    s = sub.add_parser("sample")
    s.add_argument("--run", required=True)
    s.add_argument("--input", action="append", required=True, help="NAME=compare.json[.gz] (repeatable)")
    s.add_argument("--seed", type=int, default=1)
    s.add_argument("--per-cell", type=int, default=250)
    s.add_argument("--subsample", type=int, default=2000)
    s.add_argument("--card-prefix", default="21GF", help="keep boards whose cards both start with this ('' keeps all)")
    r = sub.add_parser("run")
    r.add_argument("--run", required=True)
    r.add_argument("--rbb", default=os.path.join(REPO, "target", "release", "rbb"))
    r.add_argument("--cores", type=int, default=6)
    r.add_argument("--chunk", type=int, default=2000, help="points a cpu-gate job")
    r.add_argument("--stages", default="n40,act,fit,n500")
    r.add_argument("--limit", type=int, default=0, help="at most this many points a stage (testing)")
    r.add_argument("--types", default="", help="only these decision types, comma-separated (testing)")
    r.add_argument("--no-gate", action="store_true", help="skip cpu-gate (not for real runs)")
    p = sub.add_parser("report")
    p.add_argument("--run", required=True)
    p.add_argument("--boot", type=int, default=500)
    p.add_argument("--boot-logit", type=int, default=40)
    p.add_argument("--out")
    a = ap.parse_args()
    if a.self_test:
        return cmd_self_test(a)
    {"sample": cmd_sample, "run": cmd_run, "report": cmd_report}.get(a.cmd, lambda _: ap.print_help())(a)


if __name__ == "__main__":
    main()
