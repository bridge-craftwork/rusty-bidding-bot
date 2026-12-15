#!/usr/bin/env python3
"""Bid-out supplement to sim_report.py: the same sim deals, each candidate
call followed by the engine bidding all four seats to the end, the final
contracts scored at DD (plain, and biased: every declarer one trick fewer).

    bidout.py POSITIONS.json --rbb RBB --rules PACKDIR --out DIR [--deals 500] [--procs 6]

Candidates are each position's `calls` (old call first, then the new);
the first is the base. Writes DIR/bidout.json and DIR/bidout.md.
"""
import argparse
import collections
import json
import math
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
TOOLS = None
SEATS = "NESW"


def load_tools(root):
    global br, sr
    sys.path.insert(0, str(Path(root) / "probes/tools"))
    import brill_report as br  # noqa
    import sim_report as sr  # noqa


def hands_of(deal):
    first, rest = deal.split(":", 1)
    hs = rest.split()
    i0 = SEATS.index(first)
    return {SEATS[(i0 + i) % 4]: hs[i] for i in range(4)}


def norm(c):
    c = c.strip()
    u = c.upper()
    return {"PASS": "P", "DBL": "X", "RDBL": "XX", "1N": "1NT"}.get(u, u.replace("N", "NT") if u.endswith("N") else u)


STR = {"Clubs": "C", "Diamonds": "D", "Hearts": "H", "Spades": "S", "NoTrump": "NT"}


def call_of(c):
    if c in (None, "Pass"):
        return "P"
    if c == "Double":
        return "X"
    if c == "Redouble":
        return "XX"
    b = c["Bid"]
    return f"{b['level']}{STR[b['strain']]}"


def done(calls):
    if len(calls) >= 4 and all(c == "P" for c in calls[-4:]) and len(calls) == 4:
        return True
    return len(calls) >= 4 and calls[-3:] == ["P", "P", "P"] and any(c != "P" for c in calls)


def final_contract(calls, dealer):
    d0 = SEATS.index(dealer)
    last, lvl, st, dbl, bidder = None, None, None, 0, None
    for i, c in enumerate(calls):
        if c == "P":
            continue
        if c == "X":
            dbl = 1
        elif c == "XX":
            dbl = 2
        else:
            lvl, st, dbl, bidder = int(c[0]), ("N" if c[1:] == "NT" else c[1:]), 0, (d0 + i) % 4
    if lvl is None:
        return None
    side = bidder % 2
    for i, c in enumerate(calls):
        s = (d0 + i) % 4
        if s % 2 == side and c not in ("P", "X", "XX") and ("N" if c[1:] == "NT" else c[1:]) == st:
            return (lvl, st, dbl, SEATS[s])


def run_calls(rbb, rules, card, reqs, procs):
    """reqs: list of dicts for call --batch; returns {id: call}."""
    chunks = [reqs[i::procs] for i in range(procs)]

    def one(ch):
        if not ch:
            return {}
        args = [rbb, "call", "--batch", "-c", card, "--rules", rules]
        p = subprocess.run(args, input="".join(json.dumps(r) + "\n" for r in ch), capture_output=True, text=True)
        out = {}
        for ln in p.stdout.splitlines():
            d = json.loads(ln)
            out[d["id"]] = call_of(d.get("call"))
        miss = [r["id"] for r in ch if r["id"] not in out]
        if miss:
            sys.stderr.write(f"call --batch: {len(miss)} without an answer; stderr: {p.stderr[-500:]}\n")
        return out

    res = {}
    with ThreadPoolExecutor(procs) as ex:
        for o in ex.map(one, chunks):
            res.update(o)
    return res


def dd_tables(rbb, deals):
    with tempfile.NamedTemporaryFile("w", suffix=".pbn", delete=False) as tf:
        for i, d in enumerate(deals):
            tf.write(f'[Board "{i + 1}"]\n[Dealer "N"]\n[Vulnerable "None"]\n[Deal "{d}"]\n\n')
        path = tf.name
    p = subprocess.run([rbb, "dd", path], capture_output=True, text=True)
    out = {}
    for ln in p.stdout.splitlines():
        x = json.loads(ln)
        out[x.get("deal")] = x["tricks"]
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("positions")
    ap.add_argument("--rbb", required=True)
    ap.add_argument("--rules", required=True)
    ap.add_argument("--root", required=True, help="rbb checkout holding probes/tools")
    ap.add_argument("--card", default="21GF-GIB")
    ap.add_argument("--deals", type=int, default=500)
    ap.add_argument("--threads", type=int, default=6)
    ap.add_argument("--procs", type=int, default=6)
    ap.add_argument("--out", required=True)
    ap.add_argument("--only")
    a = ap.parse_args()
    load_tools(a.root)
    pos = json.load(open(a.positions))
    if a.only:
        pos = [q for q in pos if q["id"] in a.only.split(",")]
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    # 1. the sim's deals (the same seed as sim_report: the position's own)
    lines = [{k: q[k] for k in ("id", "hand", "auction", "dealer", "vul", "scoring", "seat", "candidates")}
             | {"deals": a.deals, "per_deal": True} for q in pos]
    dec, _ = sr.sim_batch(a.rbb, lines, argparse.Namespace(card=a.card, threads=a.threads, rules=a.rules))
    # 2. bid out
    state = {}   # (qid, k, i) -> calls
    meta = {}
    for q in pos:
        d = dec[q["id"]]
        if d.get("error") or d.get("empty"):
            continue
        deals = [r["deal"] for r in d["per_deal"]]
        meta[q["id"]] = {"deals": deals, "seed": d["seed"], "N": len(deals)}
        pre = [norm(c) for c in q["auction"].split()]
        for k, c in enumerate({"call": x} for x in q["calls"]):
            for i in range(len(deals)):
                state[(q["id"], k, i)] = pre + [norm(c["call"])]
    qd = {q["id"]: q for q in pos}
    rnd = 0
    while True:
        todo = [key for key, calls in state.items() if not done(calls) and len(calls) < 40]
        if not todo:
            break
        rnd += 1
        reqs = []
        for key in todo:
            q = qd[key[0]]
            calls = state[key]
            seat = SEATS[(SEATS.index(q["dealer"]) + len(calls)) % 4]
            hand = hands_of(meta[key[0]]["deals"][key[2]])[seat]
            reqs.append({"id": "|".join(map(str, key)), "hand": hand, "auction": " ".join(calls), "dealer": q["dealer"],
                         "vul": q["vul"], "scoring": q["scoring"]})
        got = run_calls(a.rbb, a.rules, a.card, reqs, a.procs)
        for key in todo:
            state[key].append(got.get("|".join(map(str, key)), "P"))
        sys.stderr.write(f"round {rnd}: {len(todo)} calls\n")
    # 3. DD
    alld = sorted({d for m in meta.values() for d in m["deals"]})
    dd = dd_tables(a.rbb, alld)
    # 4. score
    rep = {}
    for q in pos:
        if q["id"] not in meta:
            continue
        m = meta[q["id"]]
        res = {"N": m["N"], "seed": m["seed"], "candidates": []}
        sc = {}
        for k, c in enumerate({"call": x} for x in q["calls"]):
            cons = collections.Counter()
            rows = []
            for i, deal in enumerate(m["deals"]):
                calls = state[(q["id"], k, i)]
                con = final_contract(calls, q["dealer"])
                t = dd.get(deal) or dd.get(" ".join(deal.split()))
                if t is None:
                    raise SystemExit(f"no DD for {deal}")
                tr = None if con is None else t[con[3]]["CDHSN".index(con[1])]
                cons[sr.cname(con)] += 1
                rows.append((con, tr, calls))
            for bias in (0, 1):
                sc[(k, bias)] = [sr.our_score(con, max(0, tr - bias) if con else 0, q["vul"], q["seat"]) for con, tr, _ in rows]
            ours = [(con, tr) for con, tr, _ in rows if con and (con[3] in "NS") == (q["seat"] in "NS")]
            res["candidates"].append({
                "call": c["call"], "contracts_top": cons.most_common(6),
                "ours_declares": len(ours) / m["N"],
                "ours_makes_plain": sum(tr >= con[0] + 6 for con, tr in ours) / m["N"],
                "ours_makes_biased": sum(tr - 1 >= con[0] + 6 for con, tr in ours) / m["N"],
                "mean_score_plain": sum(sc[(k, 0)]) / m["N"], "mean_score_biased": sum(sc[(k, 1)]) / m["N"],
                "sample_auctions": [" ".join(rows[i][2]) for i in range(3)]})
        for k in range(1, len(q["calls"])):
            for bias, lab in ((0, "plain"), (1, "biased")):
                diff = [x - y for x, y in zip(sc[(k, bias)], sc[(0, bias)])]
                im = [br.imps(x) for x in diff]
                mi = sum(im) / len(im)
                se = math.sqrt(sum((x - mi) ** 2 for x in im) / (len(im) - 1) / len(im))
                mp = [1 if x > 0 else 0.5 if x == 0 else 0 for x in diff]
                mm = sum(mp) / len(mp)
                mse = math.sqrt(sum((x - mm) ** 2 for x in mp) / (len(mp) - 1) / len(mp))
                res["candidates"][k][f"imps_{lab}"] = [mi, se]
                res["candidates"][k][f"mp_{lab}"] = [mm, mse]
                res["candidates"][k][f"changed_{lab}"] = sum(x != 0 for x in diff) / len(diff)
        rep[q["id"]] = res
    json.dump(rep, open(out / "bidout.json", "w"), indent=1)
    L = ["# Bid-out: each candidate call bid to the end by the engine, all four seats", "",
         "| pos | old | new | old's contracts (top 3) | new's contracts (top 3) | IMPs new vs old plain | biased | MP plain / biased |",
         "|---|---|---|---|---|---:|---:|---:|"]
    for q in pos:
        r = rep.get(q["id"])
        if not r:
            continue
        c0 = r["candidates"][0]
        for c in r["candidates"][1:]:
            top = lambda x: ", ".join(f"{n} {100 * v / r['N']:.0f}%" for n, v in x["contracts_top"][:3])  # noqa
            L.append(f"| {q['id']} | {c0['call']} | {c['call']} | {top(c0)} | {top(c)} | {c['imps_plain'][0]:+.2f} ± {c['imps_plain'][1]:.2f} | "
                     f"{c['imps_biased'][0]:+.2f} ± {c['imps_biased'][1]:.2f} | {100 * c['mp_plain'][0]:.0f} / {100 * c['mp_biased'][0]:.0f}% |")
    open(out / "bidout.md", "w").write("\n".join(L) + "\n")


if __name__ == "__main__":
    main()
