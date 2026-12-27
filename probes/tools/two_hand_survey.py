#!/usr/bin/env python3
"""Would the contract make on THESE two hands? A double-dummy survey.

    probes/tools/two_hand_survey.py --deal "N:62.J97532.K2.AT8 84.KQ64.9864.QJ9 AQJT73.A.AT.7632 K95.T8.QJ753.K54" --pair NS
    probes/tools/two_hand_survey.py --pbn FIELD.pbn --board 5 [--table N] [--us Rusty]
    probes/tools/two_hand_survey.py --brill-day 2026-12-26 --event strongest --board 5
    probes/tools/two_hand_survey.py --batch BOARDS.txt [--out table.md]
    probes/tools/two_hand_survey.py --self-test

    options: [-n 1000] [--seed 1] [--split SK [--split-contract 4S]] [--json] [--rbb BIN]
             [--ns-card Brill-GIB-BBO] [--ew-card Brill-GIB-BBO]
             [--scoring IMP|MP] [--no-gate]

"Zero grey" statistics (Rick, 2026-12-27): with BOTH hands of one
partnership known, the chance each contract makes, by double dummy over
random layouts of the other 26 cards. It separates our reading of the
auction (what `rbb sim` samples: deals from the engine's knowledge) from
the value of the two hands themselves. The live bidder cannot know
partner's hand; this is the hindsight figure.

Input
  --deal "N:... E:... S:... W:..." (a PBN deal string; the two hands of
      `--pair NS|EW` are kept, the other two are ignored), or
  --pbn FILE --board N: deal, dealer, vulnerability, auction, contract,
      declarer and result of that board. A field file holds one game per
      table; the table whose [South] is `--us` (default Rusty) is used,
      else `--table N`, else the first. The pair defaults to the side of
      the entrant (North-South when South is `--us`), else declarer's.
  --brill-day DIR --event SUBSTR --board N: the same for a day's field
      PBNs in `.rbb-cache/brill/<DIR>/` (a bare day is looked up in this
      checkout's cache, then the main checkout's, then the brill-daily
      job's clone), the file whose name contains SUBSTR.
  --batch FILE: one board a line, `PBNFILE BOARD` (shell quoting for spaces) (or `DAY EVENT BOARD`),
      `#` comments; writes a markdown table (board, contract, its make %,
      the pair's best contract and its make %, explorer link).

Method
  `-n` layouts (default 1000) of the other 26 cards, seeded (`--seed`),
  written as a PBN, solved by `rbb dd` (`--rbb`, default
  target/release/rbb of this checkout; it caches in .rbb-cache/dd.jsonl)
  through `./cpu-gate.sh -c 4` when that exists (`--no-gate` skips it).

Report
  Per strain and declarer of the pair: mean tricks, then the make % at
  each level 1-7 with a +-1 SE (sqrt(p(1-p)/n)), the trick distribution,
  rows marked for part score, game (3N 4M 5m), small slam and grand; the
  actual contract's make % and the table's actual result; with
  `--split SK` (a card, suit then rank) the same for the actual contract
  (or `--split-contract 4S`) by whether that card lies with the opponent on declarer's
  left or right. Then the auction explorer link, to step back through the
  auction (`--ns-card/--ew-card`, default Brill-GIB-BBO, one of the stock
  cards of the published pack; a card name the pack does not know is
  flagged). `--json` prints the numbers as one JSON object.

Python standard library only.
"""
import argparse
import glob
import json
import math
import os
import random
import re
import shlex
import subprocess
import sys
import tempfile
from urllib.parse import urlencode

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
SEATS = "NESW"
STRAINS = "CDHSN"            # the order of `rbb dd`'s trick arrays
RANKS = "AKQJT98765432"
EXPLORER = "https://bridge-craftwork.com/rusty-bidding-bot/explorer.html"
DEFAULT_CARD = "Brill-GIB-BBO"
PBN_VUL = {"none": "None", "-": "None", "love": "None", "o": "None",
           "ns": "NS", "ew": "EW", "all": "All", "both": "All", "b": "All"}
# The brill-daily job's clone, where the field PBNs land.
CACHE_DIRS = [
    os.path.join(ROOT, ".rbb-cache", "brill"),
    os.path.expanduser("~/Library/Application Support/launchd-jobs/brill-daily/repo/.rbb-cache/brill"),
]


# ------------------------------------------------------------------- deals

def parse_deal(s):
    """'N:<N> <E> <S> <W>' (first seat may be any) -> {seat: 'S.H.D.C'}."""
    first, _, rest = s.strip().partition(":")
    hands = rest.split()
    if first not in SEATS or len(hands) != 4:
        sys.exit(f"two_hand_survey: bad deal string: {s!r}")
    i = SEATS.index(first)
    return {SEATS[(i + k) % 4]: h for k, h in enumerate(hands)}


def cards_of(hand):
    suits = hand.split(".")
    if len(suits) != 4:
        sys.exit(f"two_hand_survey: bad hand {hand!r}")
    return [("SHDC"[i], r) for i, suit in enumerate(suits) for r in suit]


def hand_str(cards):
    return ".".join("".join(r for r in RANKS if (s, r) in cards) for s in "SHDC")


def layouts(known, n, seed):
    """n deals: the two known hands fixed, the other 26 cards dealt 13/13."""
    kc = {seat: set(cards_of(h)) for seat, h in known.items()}
    used = set().union(*kc.values())
    if len(used) != 26 or any(len(c) != 13 for c in kc.values()):
        sys.exit("two_hand_survey: the two known hands must be 13 distinct cards each")
    rest = sorted(set((s, r) for s in "SHDC" for r in RANKS) - used)
    unknown = [s for s in SEATS if s not in known]
    rng = random.Random(seed)
    out = []
    for _ in range(n):
        rng.shuffle(rest)
        hs = dict((s, hand_str(kc[s])) for s in known)
        hs[unknown[0]] = hand_str(set(rest[:13]))
        hs[unknown[1]] = hand_str(set(rest[13:]))
        out.append("N:" + " ".join(hs[s] for s in SEATS))
    return out


# --------------------------------------------------------------------- PBN

TAG = re.compile(r'^\[(\w+)\s+"(.*)"\]$')
CALL = re.compile(r"^(?:[1-7](?:NT?|[CDHS])|Pass|P|XX|X|AP)$", re.I)


def parse_boards(text):
    """PBN games: dicts of tags plus 'calls' (the auction, as written)."""
    games, cur, in_auction = [], None, False
    for raw in text.splitlines():
        line = raw.strip()
        if not line:
            if cur and cur["tags"]:
                games.append(cur)
            cur, in_auction = None, False
            continue
        if line.startswith("%") or line.startswith(";"):
            continue
        m = TAG.match(line)
        if m:
            if cur is None:
                cur = {"tags": {}, "calls": []}
            tag, val = m.groups()
            if tag != "Note":
                cur["tags"][tag] = val
            in_auction = tag == "Auction"
        elif cur is not None and in_auction:
            line = re.sub(r"\{[^}]*\}", " ", line)
            line = re.sub(r"=\d+=", " ", line)
            for tok in line.split():
                if CALL.match(tok):
                    cur["calls"].append(tok)
    if cur and cur["tags"]:
        games.append(cur)
    return games


def norm_call(c):
    u = c.upper()
    if u in ("P", "PASS"):
        return "P"
    if u == "AP":
        return None
    if len(u) >= 2 and u[0].isdigit():
        return u[0] + ("N" if u[1:] in ("N", "NT") else u[1:])
    return u


def find_pbn(day, event):
    if os.path.isfile(day):
        return day
    for base in CACHE_DIRS:
        d = day if os.path.isdir(day) else os.path.join(base, day)
        hits = sorted(glob.glob(os.path.join(d, f"*{event}*field.pbn")) or
                      glob.glob(os.path.join(d, f"*{event}*.pbn")))
        if hits:
            return hits[0]
    sys.exit(f"two_hand_survey: no field PBN for day {day!r} event {event!r}")


def load_board(path, board, table, us):
    games = [g for g in parse_boards(open(path, encoding="utf-8", errors="replace").read())
             if g["tags"].get("Board") == str(board)]
    if not games:
        sys.exit(f"two_hand_survey: board {board} not in {path}")
    pick = None
    if table:
        pick = next((g for g in games if g["tags"].get("Table") == str(table)), None)
    if pick is None:
        pick = next((g for g in games if us and g["tags"].get("South", "").lower() == us.lower()), None)
    if pick is None:
        pick = games[0]
    t = pick["tags"]
    calls = [norm_call(c) for c in pick["calls"]]
    calls = [c for c in calls if c]
    if pick["calls"] and pick["calls"][-1].upper() == "AP" and calls[-3:] != ["P", "P", "P"]:
        calls += ["P"] * 3
    return {
        "deal": t["Deal"], "dealer": t.get("Dealer", "N"),
        "vul": PBN_VUL.get(t.get("Vulnerable", "None").lower(), "None"),
        "scoring": t.get("Scoring", "IMP"), "calls": calls,
        "contract": t.get("Contract"), "declarer": t.get("Declarer"),
        "result": t.get("Result"), "south": t.get("South", ""),
        "table": t.get("Table"), "event": t.get("Event", ""), "board": board,
    }


# ----------------------------------------------------------------- the DD

def solve(deals, rbb, gate, workdir):
    path = os.path.join(workdir, "layouts.pbn")
    with open(path, "w") as f:
        for i, d in enumerate(deals, 1):
            f.write(f'[Board "{i}"]\n[Dealer "N"]\n[Vulnerable "None"]\n[Deal "{d}"]\n\n')
    cmd = [rbb, "dd", path]
    cg = os.path.join(ROOT, "cpu-gate.sh")
    if gate and os.path.exists(cg):
        cmd = [cg, "-c", "4"] + cmd
    p = subprocess.run(cmd, capture_output=True, text=True, cwd=ROOT)
    if p.returncode:
        sys.exit(f"two_hand_survey: rbb dd failed: {p.stderr.strip()[:400]}")
    rows = [json.loads(l) for l in p.stdout.splitlines() if l.startswith("{")]
    by = {r["deal"]: r["tricks"] for r in rows}
    miss = [d for d in deals if d not in by]
    if miss:
        sys.exit(f"two_hand_survey: rbb dd lacks {len(miss)} of {len(deals)} deals")
    return [by[d] for d in deals]


# ----------------------------------------------------------------- stats

def pct(k, n):
    p = k / n
    return 100 * p, 100 * math.sqrt(p * (1 - p) / n)


def strain_stats(tr, seat, si, pred=None):
    """Tricks list for one declarer and strain (over the deals `pred` keeps)."""
    return [t[seat][si] for i, t in enumerate(tr) if pred is None or pred[i]]


def make_row(tricks):
    n = len(tricks)
    row = {"n": n, "mean": sum(tricks) / n if n else 0.0,
           "dist": {k: sum(1 for t in tricks if t == k) for k in range(0, 14)}}
    row["make"] = {}
    for lv in range(1, 8):
        k = sum(1 for t in tricks if t >= lv + 6)
        row["make"][lv] = pct(k, n) if n else (0.0, 0.0)
    return row


def game_level(si):
    return {0: 5, 1: 5, 2: 4, 3: 4, 4: 3}[si]


def survey(tr, pair, contract, declarer, split_card, dealer_hands):
    a, b = (pair[0], pair[1])
    out = {"n": len(tr), "pair": pair, "strains": {}}
    for si, st in enumerate(STRAINS):
        for seat in (a, b):
            out["strains"][f"{seat}:{st}"] = make_row(strain_stats(tr, seat, si))
    # the better declarer of each strain by mean tricks
    out["best"] = {}
    for si, st in enumerate(STRAINS):
        s = max((a, b), key=lambda x: out["strains"][f"{x}:{st}"]["mean"])
        out["best"][st] = s
    out["split"] = None
    if split_card:
        sc = (split_card[0].upper(), split_card[1].upper())
        out["split_card"] = "".join(sc)
        # which of the two unknown seats holds it: needs the layouts
        out["split_need"] = sc
    return out


def parse_contract(c, declarer):
    """'4S' / '3NT' / '4SX' -> (level, strain letter, declarer) or None."""
    if not c or c.upper().startswith("PASS") or not declarer:
        return None
    m = re.match(r"^([1-7])(NT?|[CDHS])", c.upper())
    if not m:
        return None
    return int(m.group(1)), ("N" if m.group(2).startswith("N") else m.group(2)), declarer.upper()


def best_contract(res, pair):
    """The pair's best game-or-better by make probability, preferring
    higher score: the highest level whose make % is at least 50% (else the
    most likely to make at any level >= 1)."""
    best = None
    for key, row in res["strains"].items():
        seat, st = key.split(":")
        if res["best"][st] != seat:
            continue
        for lv in range(1, 8):
            p = row["make"][lv][0]
            if p >= 50 and (best is None or (lv, p) > (best[0], best[3])):
                best = (lv, st, seat, p)
    if best is None:
        key = max(res["strains"], key=lambda k: res["strains"][k]["mean"])
        seat, st = key.split(":")
        best = (1, st, seat, res["strains"][key]["make"][1][0])
    return best


def label(lv, st):
    return f"{lv}{'NT' if st == 'N' else st}"


def level_tag(lv, st):
    g = game_level(STRAINS.index(st))
    return "7" if lv == 7 else "6" if lv == 6 else "G" if lv >= g else "p"


# --------------------------------------------------------------- explorer

def explorer_link(b, ns_card, ew_card):
    q = [("ns", ns_card), ("ew", ew_card), ("dealer", b["dealer"]), ("vul", b["vul"]),
         ("scoring", b["scoring"] if b["scoring"] in ("IMP", "MP") else "IMP"),
         ("auction", "-".join(b["calls"]))]
    return EXPLORER + "?" + urlencode(q, safe="-")


def stock_cards():
    try:
        p = json.load(open(os.path.join(ROOT, "pack", "pack.json")))
        return set(p.get("stock_cards", {}))
    except (OSError, ValueError):
        return None


# ------------------------------------------------------------------- main

def run_one(b, args, workdir):
    known_seats = ("N", "S") if b["pair"] == "NS" else ("E", "W")
    hands = parse_deal(b["deal"])
    known = {s: hands[s] for s in known_seats}
    deals = layouts(known, args.n, args.seed)
    tr = solve(deals, args.rbb, not args.no_gate, workdir)
    res = survey(tr, known_seats, None, None, args.split, hands)
    res["known"] = known
    res["contract"] = None
    con = parse_contract(b.get("contract"), b.get("declarer"))
    if con:
        lv, st, dc = con
        row = res["strains"].get(f"{dc}:{st}")
        if row:
            res["contract"] = {"name": label(lv, st) + " by " + dc, "level": lv, "strain": st,
                               "declarer": dc, "make": row["make"][lv], "mean": row["mean"]}
    res["best_contract"] = dict(zip(("level", "strain", "declarer", "make"), best_contract(res, known_seats)))
    if args.split:
        sc = (args.split[0].upper(), args.split[1].upper())
        tgt = res["contract"] or res["best_contract"]
        if args.split_contract:
            lv, st = parse_contract(args.split_contract, "N")[:2]
            tgt = {"level": lv, "strain": st, "declarer": res["best"][st]}
        si = STRAINS.index(tgt["strain"])
        dc = tgt["declarer"]
        # holder of the card: the unknown seat; left of declarer = next seat clockwise
        unknown = [s for s in SEATS if s not in known_seats]
        left = SEATS[(SEATS.index(dc) + 1) % 4]
        parts = {}
        for side, seat in (("left", left), ("right", SEATS[(SEATS.index(dc) + 3) % 4])):
            keep = [sc in set(cards_of(parse_deal(d)[seat])) for d in deals]
            row = make_row(strain_stats(tr, dc, si, keep))
            parts[side] = {"seat": seat, "n": row["n"], "make": row["make"][tgt["level"]]}
        res["split"] = {"card": args.split.upper(), "contract": label(tgt["level"], tgt["strain"]) + " by " + dc,
                        "parts": parts, "unknown": unknown}
    if b.get("result") is not None:
        res["result_tricks"] = b["result"]
    return res


def render(b, res, args):
    L = []
    n = res["n"]
    L.append(f"Board {b.get('board', '?')}: dealer {b['dealer']}, vul {b['vul']}, pair {b['pair']}, "
             f"{n} layouts (seed {args.seed}), declarers by mean tricks")
    L.append(f"Known: " + "  ".join(f"{s} {h}" for s, h in res["known"].items()))
    L.append("")
    hdr = "contract    mean | " + " ".join(f"{lv:>9}" for lv in range(1, 8))
    L.append("make % (+-1 SE); p part score, G game, 6 small slam, 7 grand")
    for si, st in enumerate(STRAINS):
        for seat in res["pair"]:
            row = res["strains"][f"{seat}:{st}"]
            mark = "*" if res["best"][st] == seat else " "
            L.append(f"{mark}{'NT' if st == 'N' else st:>2} by {seat}  mean {row['mean']:5.2f} | " +
                     " ".join(f"{row['make'][lv][0]:5.1f}±{row['make'][lv][1]:.1f}{level_tag(lv, st)}"
                              for lv in range(1, 8)))
    L.append("(* better declarer of the strain; tags after each figure: p part score, G game level, 6, 7)")
    L.append("")
    L.append("Trick distribution (per cent of layouts) for the better declarer of each strain:")
    L.append("tricks      " + " ".join(f"{k:>5}" for k in range(0, 14)))
    for si, st in enumerate(STRAINS):
        seat = res["best"][st]
        row = res["strains"][f"{seat}:{st}"]
        L.append(f"{'NT' if st == 'N' else st:>2} by {seat}     " +
                 " ".join(f"{100 * row['dist'][k] / n:5.1f}" for k in range(0, 14)))
    L.append("")
    if res["contract"]:
        c = res["contract"]
        L.append(f"Actual contract {c['name']}: makes {c['make'][0]:.1f}% ±{c['make'][1]:.1f} (mean {c['mean']:.2f} tricks)"
                 + (f"; table result: {res['result_tricks']} tricks" if "result_tricks" in res else ""))
    bc = res["best_contract"]
    L.append(f"Best contract for the pair (highest level making at least 50%): "
             f"{label(bc['level'], bc['strain'])} by {bc['declarer']}, makes {bc['make']:.1f}%")
    if res.get("split"):
        sp = res["split"]
        L.append("")
        L.append(f"Split by {sp['card']} for {sp['contract']}:")
        for side, p in sp["parts"].items():
            L.append(f"  {sp['card']} with {p['seat']} ({side} of declarer): {p['make'][0]:.1f}% ±{p['make'][1]:.1f} over {p['n']} layouts")
    L.append("")
    return "\n".join(L)


def link_lines(b, args):
    link = explorer_link(b, args.ns_card, args.ew_card)
    stock = stock_cards()
    out = [f"Auction explorer: {link}"]
    if stock is not None:
        for card in {args.ns_card, args.ew_card}:
            if card not in stock:
                out.append(f"  note: {card!r} is not a stock card of this checkout's pack; the explorer cannot load it")
    out.append("  (the published explorer loads stock cards from its own pack release; "
               f"{args.ns_card} is stock here: {stock is None or args.ns_card in stock})")
    return "\n".join(out)


def board_from_args(args):
    if args.deal:
        pair = (args.pair or "NS").upper()
        return {"deal": args.deal, "dealer": "N", "vul": "None", "scoring": args.scoring or "IMP",
                "calls": [], "contract": None, "declarer": None, "result": None, "board": "-", "pair": pair}
    path = args.pbn
    board = args.board
    if args.brill_day:
        path = find_pbn(args.brill_day, args.event or "")
    if not path or not board:
        sys.exit("two_hand_survey: need --deal, or --pbn/--brill-day with --board (or --batch, --self-test)")
    b = load_board(path, board, args.table, args.us)
    if args.scoring:
        b["scoring"] = args.scoring
    declarer = (b["declarer"] or "").upper()
    if args.pair:
        b["pair"] = args.pair.upper()
    elif b["south"].lower() == (args.us or "").lower():
        b["pair"] = "NS"
    else:
        b["pair"] = "NS" if declarer in ("N", "S") or not declarer else "EW"
    return b


def one(args):
    b = board_from_args(args)
    with tempfile.TemporaryDirectory() as wd:
        res = run_one(b, args, wd)
    if args.json:
        res["board"] = {k: v for k, v in b.items()}
        res["explorer"] = explorer_link(b, args.ns_card, args.ew_card) if b["calls"] else None
        print(json.dumps(res, default=str))
        return res
    print(render(b, res, args))
    if b["calls"]:
        print(link_lines(b, args))
    return res


def batch(args):
    rows = []
    for ln in open(args.batch):
        ln = ln.split("#")[0].strip()
        if not ln:
            continue
        f = shlex.split(ln)
        a = argparse.Namespace(**vars(args))
        a.deal = None
        if len(f) == 2:
            a.pbn, a.brill_day, a.board = f[0], None, int(f[1])
        elif len(f) == 3:
            a.pbn, a.brill_day, a.event, a.board = None, f[0], f[1], int(f[2])
        else:
            sys.exit(f"two_hand_survey: bad batch line: {ln!r}")
        a.split = None
        b = board_from_args(a)
        with tempfile.TemporaryDirectory() as wd:
            res = run_one(b, a, wd)
        c, bc = res["contract"], res["best_contract"]
        rows.append("| %s | %s | %s | %s | %.1f%% | [steps](%s) |" % (
            b["board"], b.get("event") or os.path.basename(a.pbn or f[0]),
            (c["name"] + f" ({c['make'][0]:.0f}%)") if c else "-",
            f"{label(bc['level'], bc['strain'])} by {bc['declarer']}", bc["make"],
            explorer_link(b, a.ns_card, a.ew_card)))
    text = ("| board | event | actual contract (make %) | best contract | its make % | explorer |\n"
            "|---|---|---|---|---|---|\n" + "\n".join(rows) + "\n")
    if args.out:
        open(args.out, "w").write(text)
    print(text)


def self_test(args):
    args.deal = "N:62.J97532.K2.AT8 84.KQ64.9864.QJ9 AQJT73.A.AT.7632 K95.T8.QJ753.K54"
    args.pair, args.n, args.json = "NS", 200, False
    args.split = "SK"
    b = board_from_args(args)
    b.update(dealer="N", vul="NS", scoring="IMP", calls="2H P 2S P 3H P P P".split(),
             contract="4S", declarer="S", board=5)
    with tempfile.TemporaryDirectory() as wd:
        res = run_one(b, args, wd)
    print(render(b, res, args))
    print(link_lines(b, args))
    p4s = res["strains"]["S:S"]["make"][4][0]
    p3s = res["strains"]["S:S"]["make"][3][0]
    assert 50 < p4s < 80, p4s            # 65.8% at n=1000
    assert p3s > 90, p3s                 # 99.1%
    sp = res["split"]["parts"]
    assert sp["left"]["make"][0] != sp["right"]["make"][0]
    assert explorer_link(b, DEFAULT_CARD, DEFAULT_CARD).endswith("auction=2H-P-2S-P-3H-P-P-P")
    print("self-test ok")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--deal")
    ap.add_argument("--pair", choices=["NS", "EW", "ns", "ew"])
    ap.add_argument("--pbn")
    ap.add_argument("--board", type=int)
    ap.add_argument("--table")
    ap.add_argument("--us", default="Rusty")
    ap.add_argument("--brill-day")
    ap.add_argument("--event")
    ap.add_argument("--batch")
    ap.add_argument("--out")
    ap.add_argument("-n", type=int, default=1000)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--split", help="a card, suit then rank (SK): split by which opponent holds it")
    ap.add_argument("--split-contract", help="contract to split (e.g. 4S, declarer = the better of the pair); default the actual one")
    ap.add_argument("--scoring", choices=["IMP", "MP"])
    ap.add_argument("--ns-card", default=DEFAULT_CARD)
    ap.add_argument("--ew-card", default=DEFAULT_CARD)
    ap.add_argument("--rbb", default=os.path.join(ROOT, "target", "release", "rbb"))
    ap.add_argument("--no-gate", action="store_true")
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--self-test", action="store_true")
    args = ap.parse_args()
    if args.self_test:
        return self_test(args)
    if args.batch:
        return batch(args)
    one(args)


if __name__ == "__main__":
    main()
