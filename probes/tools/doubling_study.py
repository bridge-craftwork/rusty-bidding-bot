#!/usr/bin/env python3
"""Penalty doubles: the chances, who takes them, a frontier of simple rules,
and how often robots double us (docs/reviews/2026-11-28-doubling.md).

    probes/tools/doubling_study.py extract --source brill|pbn|rbbjson [FILES...] --out POS.jsonl
    probes/tools/doubling_study.py know POS.jsonl --card CARD [--workers N] --out FEAT.jsonl
    probes/tools/doubling_study.py report POS.jsonl FEAT.jsonl [--brill] [--json OUT]

Measurement only: reads tables, asks `rbb call --batch --knowledge` what
each position showed, and tabulates. Nothing is bid differently.

**Tables.** `brill`: the Brill field PBNs (brill_field.py's loader, DD
from the main checkout's `.rbb-cache/dd.jsonl`); `pbn`: a bba-cli-shaped
PBN with an `OptimumResultTable` (BBA on the Pavlicek random deals);
`rbbjson`: `rbb bid-pbn --json` lines over a PBN with DD tables (Rusty
self-play). Every table is normalised to: deal, dealer, vul, scoring,
calls, final contract, the contract's DD tricks, par.

**Positions** (the doubling decision on the final contract). With L the
final bid, the defender after it (L+1) and, when the two calls after the
bid were passes, his partner in the pass-out seat (L+3), each with the
call made (Pass or X). The rescore of a decision is static: a double is
taken to stand, undoubled by the declarer side and not run from (that
is the DD caveat: in play they may run or redouble, and declarer knows
more after a double).
"""
import argparse
import collections
import gzip
import json
import math
import os
import subprocess
import sys
import tempfile
import threading

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import brill_report as br  # noqa: E402

SEATS = "NESW"
STRAINS = "CDHSN"
LEN_IX = {"C": 0, "D": 1, "H": 2, "S": 3}
HCP = {"A": 4, "K": 3, "Q": 2, "J": 1}


# ------------------------------------------------------------- tables

def contract_of(calls, first):
    c = br.final_contract([(x, None) for x in calls], first)
    return c


def last_bid_index(calls):
    for i in range(len(calls) - 1, -1, -1):
        if calls[i][0].isdigit():
            return i
    return None


def seat_at(first, i):
    return SEATS[(SEATS.index(first) + i) % 4]


def band(level, strain):
    if level >= 6:
        return "slam"
    if level >= {"N": 3, "H": 4, "S": 4, "C": 5, "D": 5}[strain]:
        return "game"
    return "part 1-2" if level <= 2 else "part 3+"


def load_brill():
    import brill_field as bf
    mc = bf.main_checkout()
    root = bf.ROOT
    brill = bf.first_existing(os.path.join(root, ".rbb-cache", "brill"), os.path.join(mc, ".rbb-cache", "brill"))
    cache = bf.first_existing(os.path.join(root, ".rbb-cache", "dd.jsonl"), os.path.join(mc, ".rbb-cache", "dd.jsonl"))
    rbb = bf.first_existing(os.path.join(root, "target", "release", "rbb"), os.path.join(mc, "target", "release", "rbb"))
    tables, days, bad = bf.load_tables(brill, None, None)
    dd, missing = bf.load_dd(tables, cache, rbb)
    boards = bf.score_tables(tables, dd)
    out = []
    for k, ts in boards.items():
        for name, t in ts.items():
            tr = dd[(t["deal"], t["vul"])][0]
            out.append({
                "src": "brill", "key": "|".join(k), "entrant": name, "deal": t["deal"],
                "dealer": t["first"], "vul": t["vul"], "scoring": t["scoring"], "kind": t["kind"],
                "day": t["day"], "calls": [c for c, _ in t["calls"]], "contract": t["contract"],
                "ddtricks": t["ddtricks"], "par_ns": t["par_ns"], "par_rank": t["par_rank"],
                "tricks": tr,
            })
    return out


def dd_from_ort(lines):
    """{seat: [C D H S NT]} from OptimumResultTable lines."""
    tr = {s: [0] * 5 for s in SEATS}
    for ln in lines:
        p = ln.split()
        if len(p) == 3 and p[0] in SEATS:
            tr[p[0]][STRAINS.index("N" if p[1] == "NT" else p[1])] = int(p[2])
    return tr


def read_pbn_games(path):
    op = gzip.open if path.endswith(".gz") else open
    with op(path, "rt", encoding="utf-8", errors="replace") as f:
        text = f.read()
    games, cur, section = [], None, None
    for raw in text.splitlines():
        ln = raw.strip()
        if ln.startswith("[") and ln.endswith("]"):
            name, _, val = ln[1:-1].partition(" ")
            val = val.strip().strip('"')
            if name == "Event" or cur is None:
                if cur is not None:
                    games.append(cur)
                cur = {"tags": {}, "auction": [], "ort": []}
            cur["tags"][name] = val
            section = name if name in ("Auction", "OptimumResultTable", "Play") else None
            continue
        if not ln or ln.startswith("%") or ln.startswith("{") or cur is None:
            continue
        if section == "Auction":
            cur["auction"].extend(ln.split())
        elif section == "OptimumResultTable":
            cur["ort"].append(ln)
    if cur is not None:
        games.append(cur)
    return games


def par_of(tricks, vul):
    import brill_field as bf
    return bf.par(tricks, vul)


def load_pbn(paths, src):
    out = []
    for path in paths:
        for g in read_pbn_games(path):
            t = g["tags"]
            if not g["ort"] or "Deal" not in t:
                continue
            tr = dd_from_ort(g["ort"])
            first = (t.get("Auction") or t.get("Dealer") or "N")[:1]
            calls = [c for c in (br.norm_call(x) for x in g["auction"] if not x.startswith("=")) if c]
            c = contract_of(calls, first) if calls else None
            hands = br.deal_hands(t["Deal"])
            deal = br.deal_north(hands)
            vul = t.get("Vulnerable", "None")
            p_ns, p_rank = par_of(tr, vul)
            out.append(table_row(src, f"{os.path.basename(path)}|{t.get('Board')}", deal, first, vul,
                                 t.get("Scoring", "MP"), calls, c, tr, p_ns, p_rank))
    return out


def table_row(src, key, deal, first, vul, scoring, calls, c, tr, p_ns, p_rank):
    return {"src": src, "key": key, "entrant": src, "deal": deal, "dealer": first, "vul": vul,
            "scoring": "IMP" if scoring.upper().startswith("I") else "MP", "calls": calls,
            "contract": c, "ddtricks": tr[c[3]][STRAINS.index(c[1])] if c else None,
            "par_ns": p_ns, "par_rank": p_rank, "tricks": tr}


def load_rbbjson(paths, src, dd_pbn):
    """bid-pbn --json lines; DD tables from the input PBN (dd_pbn)."""
    dds = {}
    for g in read_pbn_games(dd_pbn):
        t = g["tags"]
        if g["ort"] and "Deal" in t:
            dds[br.deal_north(br.deal_hands(t["Deal"]))] = dd_from_ort(g["ort"])
    out = []
    for path in paths:
        for line in open(path, encoding="utf-8"):
            if not line.strip():
                continue
            b = json.loads(line)
            deal = br.deal_north(br.deal_hands(b["deal"]))
            tr = dds.get(deal)
            if tr is None:
                continue
            first = b["dealer"][0]
            calls = [norm_any(x) for x in b["auction"]]
            c = contract_of(calls, first) if calls else None
            vul = b.get("vul") or b.get("vulnerable") or "None"
            vul = {"Both": "All", "NorthSouth": "NS", "EastWest": "EW"}.get(vul, vul)
            p_ns, p_rank = par_of(tr, vul)
            row = table_row(src, f"{os.path.basename(path)}|{b['board']}", deal, first, vul,
                            b.get("scoring") or "MP", calls, c, tr, p_ns, p_rank)
            row["rules"] = [x.get("rule") for x in b.get("calls", [])]
            out.append(row)
    return out


def norm_any(x):
    if isinstance(x, dict) and "call" in x:
        x = x["call"]
    if isinstance(x, str):
        return br.norm_call(x) or {"Double": "X", "Redouble": "XX"}.get(x, x)
    b = x["Bid"]
    st = {"Clubs": "C", "Diamonds": "D", "Hearts": "H", "Spades": "S", "NoTrump": "NT"}[b["strain"]]
    return f"{b['level']}{st}"


# ---------------------------------------------------------- positions

def positions(t):
    """The doubling decisions on the final contract of table t."""
    c = t["contract"]
    if not c:
        return []
    calls, first = t["calls"], t["dealer"]
    L = last_bid_index(calls)
    out = []
    for j in (L + 1, L + 3):
        if j >= len(calls):
            break
        if j == L + 3 and not (calls[L + 1] == "Pass" and calls[L + 2] == "Pass"):
            break
        out.append({"i": j, "seat": seat_at(first, j), "call": calls[j],
                    "direct": j == L + 1})
    return out


def runs(t):
    """Doubles of an opponents' bid (2 level+) that they bid on from:
    [(doubler seat, level)]."""
    calls, first = t["calls"], t["dealer"]
    out = []
    for i, c in enumerate(calls):
        if c != "X":
            continue
        j = i - 1
        while j >= 0 and not calls[j][0].isdigit():
            j -= 1
        if j < 0 or int(calls[j][0]) < 2:
            continue
        bidder = seat_at(first, j)
        later = [seat_at(first, k) for k in range(i + 1, len(calls)) if calls[k][0].isdigit()]
        if later and later[0] in ("NS" if bidder in "NS" else "EW"):
            out.append((seat_at(first, i), int(calls[j][0])))
    return out


def side(seat):
    return "NS" if seat in "NS" else "EW"


def score_dbl(t, dbl):
    """NS score of the final contract with dbl 0/1 at DD."""
    lv, s, _, decl = t["contract"]
    return br.ns_score((lv, s, dbl, decl), t["ddtricks"], t["vul"])


def hand_of(deal, seat):
    return br.deal_hands(deal)[seat]


def hcp(h):
    return sum(HCP.get(ch, 0) for ch in h if ch != ".")


def trump_feats(h, strain):
    """(length, top-3 honours, top-5 honours) in strain; NT: (longest, 0, 0)."""
    suits = dict(zip("SHDC", h.split(".")))
    if strain == "N":
        return max(len(x) for x in suits.values()), 0, 0
    x = suits[strain]
    return len(x), sum(ch in "AKQ" for ch in x), sum(ch in "AKQJT" for ch in x)


def extract(tables):
    """Positions (one line each) and the unique queries for `know`."""
    pos, queries = [], {}
    for ti, t in enumerate(tables):
        for p in positions(t):
            hand = hand_of(t["deal"], p["seat"])
            auction = " ".join(t["calls"][:p["i"]])
            qk = f"{t['deal']}|{t['dealer']}|{t['vul']}|{t['scoring']}|{auction}"
            queries.setdefault(qk, {"id": qk, "hand": hand, "auction": auction, "dealer": t["dealer"],
                                    "vul": t["vul"], "scoring": t["scoring"]})
            pos.append({**{k: t[k] for k in ("src", "key", "entrant", "deal", "dealer", "vul", "scoring",
                                             "contract", "ddtricks", "par_ns", "par_rank")},
                        "kind": t.get("kind"), "day": t.get("day"),
                        "calls": t["calls"], "table": ti, **p, "q": qk,
                        "rule": (t.get("rules") or [None] * len(t["calls"]))[p["i"]]})
    return pos, list(queries.values())


# ---------------------------------------------------------- knowledge

def reduce_know(rec):
    """Compact features of the last knowledge row: per seat hcp lo/hi and
    length lo per suit; the engine's own call."""
    k = rec.get("knowledge") or []
    out = {"id": rec.get("id")}
    d = rec.get("decision") or {}
    out["rusty_call"] = norm_any(d["call"]) if d.get("call") is not None else None
    r = d.get("rule") or {}
    out["rusty_rule"] = f"{r.get('file', '?').replace('rules/', '')}:{r.get('line', '?')}" if r else None
    out["rusty_expl"] = d.get("explanation")
    if not k:
        out["seats"] = None
        return out
    last = k[-1]
    out["seats"] = [{"lo": s["hcp"]["lo"], "hi": s["hcp"]["hi"], "len": [x["lo"] for x in s["len"]],
                     "lenhi": [x["hi"] for x in s["len"]]} for s in last["seats"]]
    return out


def run_know(qpath, card, rbb, workers, out_path, ew_card=None):
    qs = [json.loads(x) for x in open(qpath)]
    done = set()
    if os.path.exists(out_path):
        for line in open(out_path):
            try:
                done.add(json.loads(line)["id"])
            except ValueError:
                pass
    qs = [q for q in qs if q["id"] not in done]
    print(f"know: {len(qs)} positions to ask ({len(done)} cached)", file=sys.stderr)
    if not qs:
        return
    chunks = [qs[i::workers] for i in range(workers)]
    lock = threading.Lock()
    outf = open(out_path, "a", encoding="utf-8")

    def work(chunk):
        with tempfile.NamedTemporaryFile("w", suffix=".jsonl", delete=False) as f:
            for q in chunk:
                f.write(json.dumps(q) + "\n")
            name = f.name
        p = subprocess.Popen([rbb, "call", "--batch", "--knowledge", "-c", card]
                             + (["--ew-card", ew_card] if ew_card else []),
                             stdin=open(name), stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        n = 0
        for line in p.stdout:
            try:
                rec = json.loads(line)
            except ValueError:
                continue
            red = reduce_know(rec) if "decision" in rec else {"id": rec.get("id"), "seats": None,
                                                               "error": rec.get("error")}
            with lock:
                outf.write(json.dumps(red) + "\n")
            n += 1
        p.wait()
        os.unlink(name)

    th = [threading.Thread(target=work, args=(c,)) for c in chunks if c]
    for x in th:
        x.start()
    for x in th:
        x.join()
    outf.close()


def features(p, kn):
    """At-the-table features of a position, from the hand and the
    auction's public knowledge (our engine's reading of it)."""
    lv, s, _, decl = p["contract"]
    me = p["seat"]
    pi = SEATS.index(me)
    part, lho, rho = SEATS[(pi + 2) % 4], SEATS[(pi + 1) % 4], SEATS[(pi + 3) % 4]
    hand = hand_of(p["deal"], me)
    my = hcp(hand)
    tl, h3, h5 = trump_feats(hand, s)
    f = {"my_hcp": my, "true": my + hcp(hand_of(p["deal"], part)),
         "tlen": tl, "top3": h3, "top5": h5, "level": lv, "strain": s,
         "band": band(lv, s), "direct": p["direct"],
         "decl_vul": br.vulnerable(p["vul"], decl), "def_vul": br.vulnerable(p["vul"], me)}
    seats = kn.get("seats") if kn else None
    if seats:
        S = {x: seats[SEATS.index(x)] for x in SEATS}
        plo, phi = S[part]["lo"], S[part]["hi"]
        they_lo = S[lho]["lo"] + S[rho]["lo"]
        they_hi = S[lho]["hi"] + S[rho]["hi"]
        pmin = max(plo, 40 - my - they_hi, 0)
        pmax = min(phi, 40 - my - they_lo)
        if pmax < pmin:
            pmax = pmin
        f.update({"p_lo": plo, "p_hi": phi, "they_lo": they_lo, "they_hi": they_hi,
                  "known_min": my + pmin, "est": my + (pmin + pmax) / 2.0,
                  "their_fit": (S[lho]["len"][LEN_IX[s]] + S[rho]["len"][LEN_IX[s]]) if s != "N" else 0,
                  "p_tlen": S[part]["len"][LEN_IX[s]] if s != "N" else 0})
    else:
        f.update({"known_min": None, "est": None})
    # auction shape: who bid, misfit signs
    calls, first = p["calls"], p["dealer"]
    L = last_bid_index(calls)
    bids = [(seat_at(first, i), calls[i]) for i in range(L + 1) if calls[i][0].isdigit()]
    ours = [c for x, c in bids if side(x) == side(me)]
    theirs = [c for x, c in bids if side(x) != side(me)]
    their_suits = [c[1:] for c in theirs]
    f["we_bid"] = bool(ours)
    f["partner_bid"] = any(x == part for x, _ in bids)
    f["their_bids"] = len(theirs)
    f["their_suits"] = len(set(their_suits))
    f["their_fit_bid"] = any(their_suits.count(x) >= 2 and x != "NT" for x in set(their_suits)) or \
        sum(1 for x, c in bids if side(x) != side(me) and c[1:] == (s if s != "N" else "NT")) >= 2
    f["dbl_before"] = any(calls[i] == "X" and side(seat_at(first, i)) == side(me) for i in range(L))
    f["sac"] = any(band(int(c[0]), c[1] if c[1:] != "NT" else "N") in ("game", "slam") for c in ours)
    return f


# ------------------------------------------------------------- report

def pct(a, b):
    return f"{100.0 * a / b:.1f}%" if b else "-"


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    e = sub.add_parser("extract")
    e.add_argument("--source", choices=["brill", "pbn", "rbbjson"], required=True)
    e.add_argument("files", nargs="*")
    e.add_argument("--dd-pbn", help="rbbjson: the PBN with the DD tables")
    e.add_argument("--src", help="name for the tables (pbn/rbbjson)")
    e.add_argument("--out", required=True, help="prefix: OUT.tables.jsonl, OUT.pos.jsonl, OUT.q.jsonl")
    k = sub.add_parser("know")
    k.add_argument("prefix")
    k.add_argument("--card", required=True)
    k.add_argument("--ew-card")
    k.add_argument("--rbb", default=os.path.join(os.path.dirname(__file__), "..", "..", "target", "release", "rbb"))
    k.add_argument("--workers", type=int, default=int(os.environ.get("RBB_CPUS", "4")))
    a = ap.parse_args()
    if a.cmd == "extract":
        if a.source == "brill":
            tables = load_brill()
        elif a.source == "pbn":
            tables = load_pbn(a.files, a.src or "pbn")
        else:
            tables = load_rbbjson(a.files, a.src or "rbb", a.dd_pbn)
        pos, qs = extract(tables)
        with open(a.out + ".tables.jsonl", "w") as f:
            for t in tables:
                f.write(json.dumps(t) + "\n")
        with open(a.out + ".pos.jsonl", "w") as f:
            for p in pos:
                f.write(json.dumps(p) + "\n")
        with open(a.out + ".q.jsonl", "w") as f:
            for q in qs:
                f.write(json.dumps(q) + "\n")
        print(f"extract: {len(tables)} tables, {len(pos)} positions, {len(qs)} unique queries", file=sys.stderr)
    elif a.cmd == "know":
        run_know(a.prefix + ".q.jsonl", a.card, os.path.abspath(a.rbb), a.workers, a.prefix + ".know.jsonl", a.ew_card)


if __name__ == "__main__":
    main()
