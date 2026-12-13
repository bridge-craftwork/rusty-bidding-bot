#!/usr/bin/env python3
"""Rusty on one side against BBA on the other, call by call.

    probes/tools/bba_opp.py run   --pbn Mathe.pbn --out DIR --rusty-card ns_on.json
        [--rusty-side NS] [--bba-bbsa cards/bbsa/Precision.bbsa] [--bba-read Precision]
        [--rusty-bbsa cards/bbsa/21GF-DEFAULT.bbsa] [--rules PACK] [--limit N] [--workers 4]
    probes/tools/bba_opp.py score A_DIR B_DIR      # B against A, double dummy

For a defence to BBA's strong club (Mathe, CRASH, Suction ...): the boards of
a corpus PBN (deals, dealers, vulnerability), the Rusty side bid by
`rbb call --batch` with `--rusty-card`, the other side by bba-cli: every BBA
call is asked of bba-cli with the auction so far as `--auction-prefix` and the
next call taken. `--bba-read` names the card Rusty reads BBA's calls by.
BBA's own calls are not influenced by Rusty's beyond the prefix. Run it twice
(the defence off and on) and `score` the pair: IMPs to the Rusty side at
double dummy, with the even and odd board halves. Heavy: run through
cpu-gate.sh; bba-cli is spawned once per BBA call.

Output DIR: `boards.jsonl` (board, dealer, vul, deal, calls, contract).
"""
import argparse, json, os, re, subprocess, sys, tempfile, concurrent.futures as cf

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
RBB = os.path.join(ROOT, "target", "release", "rbb")
BBA = "/Applications/Bridge Utilities/bba-cli"
STR = {"C": 0, "D": 1, "H": 2, "S": 3, "N": 4}


def read_boards(path):
    text = open(path, errors="replace").read()
    out = []
    for b in re.split(r"(?m)^(?=\[Event )", text):
        m = {k: re.search(r'\[%s "([^"]*)"\]' % k, b) for k in ("Board", "Dealer", "Vulnerable", "Deal", "Scoring")}
        if not (m["Board"] and m["Deal"] and m["Dealer"]):
            continue
        out.append({"board": m["Board"].group(1), "dealer": m["Dealer"].group(1),
                    "vul": m["Vulnerable"].group(1) if m["Vulnerable"] else "None",
                    "deal": m["Deal"].group(1)})
    return out


def norm(t):
    t = t.strip()
    if t in ("Pass", "P", "PASS"):
        return "P"
    if t in ("X", "Dbl", "Double"):
        return "X"
    if t in ("XX", "Rdbl", "Redouble"):
        return "XX"
    t = t.replace("NT", "N")
    return t if re.fullmatch(r"[1-7][CDHSN]", t) else None


def fmt(c):
    return "Pass" if c == "P" else c[0] + "NT" if c.endswith("N") and len(c) == 2 else c


def hands(deal):
    f, rest = deal.split(":")
    order = "NESW"
    i = order.index(f)
    hs = rest.split()
    return {order[(i + k) % 4]: hs[k] for k in range(4)}


def bba_next(board, calls, bbsa_ns, bbsa_ew):
    pbn = (f'[Event "x"]\n[Board "{board["board"]}"]\n[Dealer "{board["dealer"]}"]\n'
           f'[Vulnerable "{board["vul"]}"]\n[Deal "{board["deal"]}"]\n')
    with tempfile.TemporaryDirectory() as d:
        i, o = os.path.join(d, "i.pbn"), os.path.join(d, "o.pbn")
        open(i, "w").write(pbn)
        cmd = [BBA, "-i", i, "-o", o, "--ns-conventions", bbsa_ns, "--ew-conventions", bbsa_ew]
        if calls:
            cmd += ["--auction-prefix", " ".join(fmt(c) for c in calls)]
        r = subprocess.run(cmd, capture_output=True, text=True)
        if r.returncode != 0 or not os.path.exists(o):
            raise RuntimeError(r.stderr[-300:])
        text = open(o).read()
    m = re.search(r'\[Auction "[^"]*"\]\n((?:[^\[\n].*\n?)*)', text)
    toks = []
    if m:
        for t in m.group(1).split():
            if t == "AP":
                toks += ["P"] * 3
                continue
            if t.startswith("="):
                continue
            c = norm(t)
            if c:
                toks.append(c)
    return toks[len(calls)] if len(toks) > len(calls) else "P"


class Rusty:
    def __init__(self, card, ew_read, rules, cpus):
        argv = [RBB, "call", "--batch", "-c", card, "--ew-card", ew_read]
        if rules:
            argv += ["--rules", rules]
        self.p = subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
                                  env=dict(os.environ, RBB_CPUS=str(cpus)))

    def ask(self, items):
        for it in items:
            self.p.stdin.write(json.dumps(it) + "\n")
        self.p.stdin.flush()
        res = []
        for _ in items:
            d = json.loads(self.p.stdout.readline())
            c = d.get("call")
            if isinstance(c, dict):
                b = c["Bid"]
                c = f"{b['level']}{b['strain'][0] if b['strain'] != 'NoTrump' else 'N'}"
            res.append({"Pass": "P", "Double": "X", "Redouble": "XX"}.get(c, c) if c else "P")
        return res


def finished(calls):
    return len(calls) >= 4 and calls[-3:] == ["P", "P", "P"] or (len(calls) == 4 and set(calls) == {"P"})


def run(a):
    boards = read_boards(a.pbn)[: a.limit] if a.limit else read_boards(a.pbn)
    os.makedirs(a.out, exist_ok=True)
    rusty_dirs = "NS" if a.rusty_side == "NS" else "EW"
    ns_bbsa = a.rusty_bbsa if a.rusty_side == "EW" else a.bba_bbsa
    ew_bbsa = a.bba_bbsa if a.rusty_side == "NS" else a.rusty_bbsa
    ru = Rusty(a.rusty_card, a.bba_read, a.rules, a.workers)
    st = [{"b": b, "calls": []} for b in boards]
    pool = cf.ThreadPoolExecutor(a.workers)
    while True:
        live = [s for s in st if not finished(s["calls"])]
        if not live:
            break
        rs, bs = [], []
        for s in live:
            seat = "NESW"[("NESW".index(s["b"]["dealer"]) + len(s["calls"])) % 4]
            (rs if seat in rusty_dirs else bs).append((s, seat))
        if rs:
            items = [{"hand": hands(s["b"]["deal"])[seat], "auction": " ".join(fmt(c) for c in s["calls"]),
                      "dealer": s["b"]["dealer"], "vul": {"NorthSouth": "NS", "EastWest": "EW", "Both": "All"}.get(s["b"]["vul"], s["b"]["vul"])} for s, seat in rs]
            for (s, seat), c in zip(rs, ru.ask(items)):
                s["calls"].append(c)
        if bs:
            fut = [pool.submit(bba_next, s["b"], s["calls"], ns_bbsa, ew_bbsa) for s, seat in bs]
            for (s, seat), f in zip(bs, fut):
                s["calls"].append(f.result())
        for s in st:
            if len(s["calls"]) > 60:
                s["calls"] = s["calls"][:4]
    ru.p.stdin.close()
    with open(os.path.join(a.out, "boards.jsonl"), "w") as f:
        for s in st:
            f.write(json.dumps({**s["b"], "calls": s["calls"], "contract": contract(s["b"]["dealer"], s["calls"])}) + "\n")
    print(f"wrote {a.out}/boards.jsonl ({len(st)} boards)")


def contract(dealer, calls):
    last = None
    dbl = 0
    for i, c in enumerate(calls):
        seat = "NESW"[("NESW".index(dealer) + i) % 4]
        if c == "X":
            dbl = 1
        elif c == "XX":
            dbl = 2
        elif c != "P":
            last = (c, seat)
            dbl = 0
    if not last:
        return None
    c, seat = last
    decl = None
    side = "NS" if seat in "NS" else "EW"
    for i, d in enumerate(calls):
        s = "NESW"[("NESW".index(dealer) + i) % 4]
        if d[0:1].isdigit() and d[1] == c[1] and ("NS" if s in "NS" else "EW") == side:
            decl = s
            break
    return {"level": int(c[0]), "strain": c[1], "declarer": decl, "dbl": dbl}


def dup_score(level, strain, dbl, tricks, vul):
    need = level + 6
    m = (1, 2, 4)[dbl]
    if tricks >= need:
        per = 20 if strain in "CD" else 30
        pts = (per * level + (10 if strain == "N" else 0)) * m
        s = pts + (500 if vul else 300 if pts >= 100 else 50) if pts >= 100 else pts + 50
        s += {0: 0, 1: 50, 2: 100}[dbl]
        over = tricks - need
        s += over * (per if not dbl else (100 if not vul else 200) * dbl)
        if level == 6:
            s += 750 if vul else 500
        if level == 7:
            s += 1500 if vul else 1000
        return s
    down = need - tricks
    if not dbl:
        return -down * (100 if vul else 50)
    if not vul:
        pen = 100 + 200 * min(down - 1, 2) + 300 * max(0, down - 3)
        pen = {1: 100, 2: 300, 3: 500}.get(down, 500 + 300 * (down - 3))
    else:
        pen = 200 + 300 * (down - 1)
    return -pen * (1 if dbl == 1 else 2)


IMPS = [20, 50, 90, 130, 170, 220, 270, 320, 370, 430, 500, 600, 750, 900, 1100, 1300, 1500, 1750, 2000, 2250, 2500, 3000, 3500, 4000]


def imp(d):
    n = sum(1 for v in IMPS if abs(d) >= v)
    return n if d >= 0 else -n


def ns_scores(path):
    boards = [json.loads(l) for l in open(os.path.join(path, "boards.jsonl"))]
    pbn = os.path.join(path, "deals.pbn")
    with open(pbn, "w") as f:
        for b in boards:
            f.write(f'[Board "{b["board"]}"]\n[Dealer "{b["dealer"]}"]\n[Vulnerable "{b["vul"]}"]\n[Deal "{b["deal"]}"]\n\n')
    out = subprocess.run([RBB, "dd", pbn], capture_output=True, text=True).stdout
    dd = {}
    for l in out.splitlines():
        try:
            j = json.loads(l)
            dd[j["deal"]] = j["tricks"]
        except Exception:
            pass
    res = {}
    for b in boards:
        c = b["contract"]
        if not c:
            res[b["board"]] = 0
            continue
        t = dd[b["deal"]]
        tr = t["NESW".index(c["declarer"]) * 5 + STR[c["strain"]]]
        v = {"None": False, "NS": c["declarer"] in "NS", "NorthSouth": c["declarer"] in "NS",
             "EW": c["declarer"] in "EW", "EastWest": c["declarer"] in "EW", "All": True, "Both": True}.get(b["vul"], False)
        s = dup_score(c["level"], c["strain"], c["dbl"], tr, v)
        res[b["board"]] = s if c["declarer"] in "NS" else -s
    return res


def score(a):
    A, B = ns_scores(a.a), ns_scores(a.b)
    sg = 1 if a.rusty_side == "NS" else -1
    ev = od = n = 0
    for k in A:
        d = imp(sg * (B[k] - A[k]))
        if A[k] != B[k]:
            n += 1
        if int(k) % 2 == 0:
            ev += d
        else:
            od += d
    print(f"{n} boards differ; IMPs to the Rusty side, {a.b} against {a.a}: {ev + od:+} (even {ev:+}, odd {od:+}; {(ev + od) / max(1, len(A)):+.3f}/bd)")


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run")
    r.add_argument("--pbn", required=True)
    r.add_argument("--out", required=True)
    r.add_argument("--rusty-card", required=True)
    r.add_argument("--rusty-side", default="NS", choices=["NS", "EW"])
    r.add_argument("--rusty-bbsa", default=os.path.join(ROOT, "cards/bbsa/21GF-DEFAULT.bbsa"))
    r.add_argument("--bba-bbsa", default=os.path.join(ROOT, "cards/bbsa/Precision.bbsa"))
    r.add_argument("--bba-read", default="Precision")
    r.add_argument("--rules")
    r.add_argument("--limit", type=int)
    r.add_argument("--workers", type=int, default=int(os.environ.get("RBB_CPUS", "4")))
    s = sub.add_parser("score")
    s.add_argument("a")
    s.add_argument("b")
    s.add_argument("--rusty-side", default="NS", choices=["NS", "EW"])
    a = ap.parse_args()
    (run if a.cmd == "run" else score)(a)


if __name__ == "__main__":
    main()
