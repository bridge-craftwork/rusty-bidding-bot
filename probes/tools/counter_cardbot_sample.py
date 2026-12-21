#!/usr/bin/env python3
"""Stage 1 of the counter-vs-CardBot qualification: build the pool (whole deals from the slam
benchmark cases, one strain each), run `rbb tricks plan-batch` on it (counter and DD), then
draw the stratified sample. See docs/TRICK-COUNTER.md.
  counter_cardbot_sample.py pool CASES.jsonl OUTDIR --n 8000
  counter_cardbot_sample.py pick OUTDIR --n 2000
"""
import argparse, json, random, subprocess, sys, os

SEATS = "NESW"
ST = ["C", "D", "H", "S", "NT"]
HCPV = {"A": 4, "K": 3, "Q": 2, "J": 1}


def hcp(h):
    return sum(HCPV.get(c, 0) for c in h)


def slen(h, s):
    return len(h.split(".")["SHDC".index(s)])


def declarer(a, b, st):
    """a, b = the pair's first/second hand (N,S after rotation); same tie rule as a_declares."""
    def key(h):
        return (hcp(h), 0) if st == "NT" else (slen(h, st), hcp(h))
    return "a" if key(b) <= key(a) else "b"


def pool(a):
    rnd = random.Random(7)
    cases = [json.loads(l) for l in open(a.cases)]
    cells = {}
    for c in cases:
        f = c["features"]
        if f["fit"] >= 8:
            st = f["suit"]
            fit = "8" if f["fit"] == 8 else "9" if f["fit"] == 9 else "10+"
        else:
            st, fit = "NT", "nofit"
        cls = "NT" if st == "NT" else "maj" if st in "HS" else "min"
        S = f["S"]
        band = "<25" if S < 25 else "25-27" if S < 28 else "28-30" if S < 31 else "31+"
        cells.setdefault((cls, fit, band), []).append((c, st))
    per = a.n // len(cells)
    os.makedirs(a.out, exist_ok=True)
    rows = []
    for k, v in sorted(cells.items()):
        rnd.shuffle(v)
        for c, st in v[:per]:
            pair = c["id"].split(":")[-1]
            hs = [c["north"], c["east"], c["south"], c["west"]]
            rot = 0  # the cases always put the pair at N/S; the id suffix only says which side dealt
            hs = hs[rot:] + hs[:rot]
            who = declarer(hs[0], hs[2], st)
            seat = SEATS[(0 if who == "a" else 2 + rot) % 4] if False else \
                SEATS[((0 if who == "a" else 2) + rot) % 4]
            rows.append(dict(id=c["id"], strain=st, cell="|".join(k), pair=pair, rot=rot,
                             rotated=hs, declarer=seat, hands=dict(zip(SEATS, [c["north"], c["east"], c["south"], c["west"]])),
                             S=c["features"]["S"], hcp=c["features"]["hcp"]))
    inp = "\n".join(f"N:{' '.join(r['rotated'])}|{r['strain']}" for r in rows) + "\n"
    exe = a.rbb
    out = subprocess.run([exe, "tricks", "plan-batch"], input=inp, capture_output=True, text=True, check=True).stdout.splitlines()
    assert len(out) == len(rows)
    with open(os.path.join(a.out, "pool.jsonl"), "w") as f:
        for r, o in zip(rows, out):
            n, dd = json.loads(o)[0]
            r["counter"], r["dd"] = n, dd
            del r["rotated"]
            f.write(json.dumps(r) + "\n")
    print(len(rows), "pool rows,", len(cells), "cells")


def pick(a):
    rnd = random.Random(11)
    rows = [json.loads(l) for l in open(os.path.join(a.out, "pool.jsonl"))]
    def cb(r):
        c = r["counter"]
        return "lo" if c < 11.5 else "mid" if c < 12.5 else "hi"
    groups = {}
    for r in rows:
        groups.setdefault((r["cell"], cb(r)), []).append(r)
    # equal take per (cell, band) where available, then fill by cell with the remainder
    per = a.n // len(groups)
    chosen = []
    rest = []
    for k, v in sorted(groups.items()):
        rnd.shuffle(v)
        chosen += v[:per]; rest += v[per:]
    rnd.shuffle(rest)
    chosen += rest[: a.n - len(chosen)]
    with open(os.path.join(a.out, "sample.jsonl"), "w") as f:
        for r in chosen:
            f.write(json.dumps(r) + "\n")
    with open(os.path.join(a.out, "cardbot_in.jsonl"), "w") as f:
        for r in chosen:
            f.write(json.dumps(dict(id=r["id"] + "|" + r["strain"], hands=r["hands"], declarer=r["declarer"], strain=r["strain"], level=6)) + "\n")
    print(len(chosen), "picked")


ap = argparse.ArgumentParser()
sp = ap.add_subparsers(dest="cmd", required=True)
p = sp.add_parser("pool"); p.add_argument("cases"); p.add_argument("out"); p.add_argument("--n", type=int, default=8000)
p.add_argument("--rbb", default="target/release/rbb")
q = sp.add_parser("pick"); q.add_argument("out"); q.add_argument("--n", type=int, default=2000)
a = ap.parse_args()
{"pool": pool, "pick": pick}[a.cmd](a)
