#!/usr/bin/env python3
"""Play whole deals to the end with BEN's CardBot over HTTP (/lead, /play), all four seats
CardBot, and report declarer's tricks (docs/TRICK-COUNTER.md, CardBot qualification).

Input JSONL lines: {"id", "hands": {"N":"S.H.D.C","E":..,"S":..,"W":..}, "declarer": "N",
"strain": "S|H|D|C|NT", "level": 6}. Output JSONL: id, tricks, secs, plays (card list).
Usage: cardbot_play.py IN.jsonl OUT.jsonl --url http://127.0.0.1:18085 [--url ...] [--workers N]
The auction is one call, the contract bid by declarer as dealer, then three passes.
"""
import argparse, json, sys, time, threading, urllib.parse, urllib.request
from concurrent.futures import ThreadPoolExecutor

SEATS = "NESW"
RANKS = "AKQJT98765432"


def rank_val(c):
    return 13 - RANKS.index(c[1])


def ask(url, ep, params):
    q = urllib.parse.urlencode(params)
    for attempt in range(3):
        try:
            with urllib.request.urlopen(f"{url}/{ep}?{q}", timeout=300) as r:
                return json.load(r)
        except Exception as e:  # noqa
            err = e
            time.sleep(1)
    raise RuntimeError(f"{ep} failed: {err}")


def play_deal(url, case):
    hands = case["hands"]
    decl = case["declarer"]
    st = case["strain"]
    ctx = f"{case.get('level', 6)}{'N' if st == 'NT' else st}" + "------"
    trump = None if st == "NT" else st
    dummy = SEATS[(SEATS.index(decl) + 2) % 4]
    leader = SEATS[(SEATS.index(decl) + 1) % 4]
    base = dict(dealer=decl, ctx=ctx, vul="None", matchtype="IMP", board=case["id"])
    played = []
    plays = []
    tricks = {"NS": 0, "EW": 0}
    t0 = time.time()
    for trick in range(13):
        cards = []
        seat = leader
        for pos in range(4):
            if trick == 0 and pos == 0:
                r = ask(url, "lead", dict(base, seat=seat, hand=hands[seat]))
            else:
                dealt = decl if seat == dummy else seat
                p = dict(base, seat=dealt, hand=hands[dealt], dummy=hands[dummy],
                         played="".join(played))
                if seat != dummy and seat == decl or seat == dummy:
                    pass
                r = ask(url, "play", p)
            c = r["card"]
            cards.append((seat, c))
            played.append(c)
            plays.append(c)
            seat = SEATS[(SEATS.index(seat) + 1) % 4]
        led = cards[0][1][0]
        def key(sc):
            c = sc[1]
            if trump and c[0] == trump:
                return (2, rank_val(c))
            if c[0] == led:
                return (1, rank_val(c))
            return (0, 0)
        win = max(cards, key=key)[0]
        tricks["NS" if win in "NS" else "EW"] += 1
        leader = win
    d = "NS" if decl in "NS" else "EW"
    return dict(id=case["id"], tricks=tricks[d], secs=round(time.time() - t0, 1), plays=plays)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("inp"); ap.add_argument("out")
    ap.add_argument("--url", action="append", required=True)
    ap.add_argument("--workers", type=int, default=0, help="per url")
    a = ap.parse_args()
    done = set()
    try:
        for l in open(a.out):
            done.add(json.loads(l)["id"])
    except FileNotFoundError:
        pass
    cases = [json.loads(l) for l in open(a.inp)]
    cases = [c for c in cases if c["id"] not in done]
    lock = threading.Lock()
    out = open(a.out, "a")
    # each worker thread is bound to one url, round robin
    queue = list(reversed(cases))
    qlock = threading.Lock()

    def worker(url):
        while True:
            with qlock:
                if not queue:
                    return
                c = queue.pop()
            try:
                r = play_deal(url, c)
            except Exception as e:  # noqa
                print("error", c["id"], e, file=sys.stderr)
                continue
            with lock:
                out.write(json.dumps(r) + "\n"); out.flush()

    n = a.workers or 1
    ths = [threading.Thread(target=worker, args=(u,)) for u in a.url for _ in range(n)]
    [t.start() for t in ths]; [t.join() for t in ths]


main()
