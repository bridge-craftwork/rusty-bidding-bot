#!/usr/bin/env python3
"""Tier gap scan (docs/RULE-TIERS.md section 8.1): gaps weighted by the
positions our side reaches.

Every position where one of our seats is to call, in a compare JSON
(`--compare`, our auction `ours` on every board, each seat bidding its own
card) and/or a PBN of played boards (`--pbn`, our seats those whose name tag
is `--us`, bidding `--card`), is put to `rbb call --batch --json`. Each answer
carries the chosen rule and the tier trace (`tiers`: `we.aim` and the answers
of `we.compete`, `we.game` and `we.worth_*`, Engine::tier_trace).

A **gap** is a position where only a catch-all applies (a pass whose
explanation is "No further bid", "No overcall", "No suitable bid", "Not
enough to advance", "No opening bid", ... or no rule at all) while a tier
primitive has a clear action: `we.compete` act or double (low), `we.game` try
(mid), `we.game` bid (game), `we.worth_*` yes, ask or try (slam). The gap is
**confirmed** where the board's double-dummy table says our side could have
done better than it did: made a game (mid, game) or a slam (slam) it did not
bid, or made a contract that outranks the opponents' final contract (low).

The report counts positions, catch-alls and gaps by tier, contested
(an opponent of the caller has bid) against uncontested, and by who opened
(caller's side, the other side, nobody yet), and lists the top gap positions
(the auction with leading passes stripped, so a position counts however the
deal was dealt). Weights are visits: one count per position per board.

    tier_gap_scan.py --compare ALL.json --pbn MATCH.pbn --rbb target/release/rbb \\
        [--card Brill-GIB-BBO] [--us Rusty] [--workers 4] [--json OUT.json]
    tier_gap_scan.py --self-test

Run it through `./cpu-gate.sh -c 4`; `--workers` no more than the grant.
"""
import argparse
import collections
import concurrent.futures
import json
import os
import re
import subprocess
import sys
import tempfile

SEATS = "NESW"
SEAT_WORD = {"North": "N", "East": "E", "South": "S", "West": "W"}
VUL_WORD = {"None": "None", "NorthSouth": "NS", "EastWest": "EW", "Both": "All",
            "NS": "NS", "EW": "EW", "All": "All", "Love": "None", "-": "None"}
STRAIN_WORD = {"Clubs": "C", "Diamonds": "D", "Hearts": "H", "Spades": "S", "NoTrump": "NT"}
STRAINS = ["C", "D", "H", "S", "NT"]

# A pass chosen for want of anything to say: the catch-alls of the rules.
CATCH_ALL = re.compile(
    r"^(No further bid|No suitable bid|No overcall|Not enough to advance|"
    r"No opening bid|No rule applies|No interest|Nothing to say)", re.I)

TIER_ORDER = ["slam", "game", "mid", "low"]


# ── calls and auctions ───────────────────────────────────────────────────

def call_text(c):
    """A compare JSON call ({"Bid": {...}}, "Pass", "Double") as PBN text."""
    if isinstance(c, dict):
        b = c["Bid"]
        return f"{b['level']}{STRAIN_WORD[b['strain']]}"
    return {"Pass": "P", "Double": "X", "Redouble": "XX"}.get(c, c)


def pbn_calls(lines):
    """The calls of a PBN auction section, `=n=` annotations dropped."""
    out = []
    for tok in " ".join(lines).split():
        if tok.startswith("=") or tok.startswith("$") or tok.startswith("{"):
            continue
        t = {"Pass": "P", "PASS": "P", "pass": "P", "AP": "P", "-": "P",
             "X": "X", "XX": "XX", "Dbl": "X", "Rdbl": "XX"}.get(tok, tok)
        t = t.replace("NT", "N") if re.fullmatch(r"\d NT", t) else t
        out.append(t)
    return out


def norm_call(c):
    """1NT/1N -> 1N for contract reading; passes P."""
    return c.replace("NT", "N")


def contract_of(calls, dealer):
    """(level, strain, side 'NS'|'EW', doubled) of the final contract, or None."""
    last = None
    for i, c in enumerate(calls):
        if re.fullmatch(r"[1-7][CDHSN]T?", c):
            last = i
    if last is None:
        return None
    c = norm_call(calls[last])
    level, strain = int(c[0]), c[1]
    seat0 = SEATS.index(dealer)
    # declarer: first of the side that made the last bid to bid the strain
    side = (seat0 + last) % 2
    decl = None
    for i, d in enumerate(calls[: last + 1]):
        if re.fullmatch(r"[1-7][CDHSN]T?", d) and norm_call(d)[1] == strain and (seat0 + i) % 2 == side:
            decl = SEATS[(seat0 + i) % 4]
            break
    return level, "NT" if strain == "N" else strain, decl, ("NS" if side == 0 else "EW")


def made_contracts(dd, side):
    """The contracts `side` ('NS'|'EW') makes double dummy: {strain: level}
    (best declarer of the side; tricks[declarer N E S W][C D H S NT])."""
    rows = [0, 2] if side == "NS" else [1, 3]
    return {s: max(dd[r][j] for r in rows) - 6 for j, s in enumerate(STRAINS)}


def rank_of(level, strain):
    return (level - 1) * 5 + STRAINS.index(strain)


def game_level(strain):
    return {"C": 5, "D": 5, "H": 4, "S": 4, "NT": 3}[strain]


def already_there(tier, calls, dealer, i):
    """Our side already holds a contract at or above the tier's goal before
    call `i` (game for mid and game, a small slam for slam): passing is not a
    gap there."""
    seat0 = SEATS.index(dealer)
    me = (seat0 + i) % 2
    pre = calls[:i]
    c = contract_of(pre, dealer)
    if not c or (0 if c[3] == "NS" else 1) != me:
        return False
    if tier == "slam":
        return c[0] >= 6
    return c[0] >= game_level(c[1])


def confirmed(tier, side, calls, dealer, dd):
    """Does the board's double-dummy table say our `side` could have done
    better than its auction did (module docstring)?"""
    if not dd:
        return None
    mine = made_contracts(dd, side)
    final = contract_of(calls, dealer)
    ours = final is not None and final[3] == side
    reached = final[0] if ours else 0
    if tier in ("mid", "game"):
        return any(l >= game_level(s) for s, l in mine.items()) and not (
            ours and (reached >= game_level(final[1])))
    if tier == "slam":
        return any(l >= 6 for s, l in mine.items()) and not (ours and reached >= 6)
    # low: they play, and we could make a contract that outranks theirs
    if final is None or ours:
        return False
    top = rank_of(final[0], final[1])
    return any(l >= 1 and rank_of(l, s) > top for s, l in mine.items())


# ── positions ────────────────────────────────────────────────────────────

def seat_hands(deal):
    """{'N': 'S.H.D.C', ...} from a PBN deal tag `N:... ... ... ...`."""
    first, rest = deal.split(":", 1)
    hands = rest.split()
    i = SEATS.index(first)
    return {SEATS[(i + k) % 4]: h for k, h in enumerate(hands)}


def relation(calls, i, dealer):
    """(contested, opener) at call index `i`: contested when an opponent of
    the caller has bid (not passed); opener 'us' | 'them' | 'none' by the
    side of the first bid."""
    seat0 = SEATS.index(dealer)
    me = (seat0 + i) % 2
    contested = any(c != "P" and (seat0 + j) % 2 != me for j, c in enumerate(calls[:i]))
    opener = "none"
    for j, c in enumerate(calls[:i]):
        if c != "P":
            opener = "us" if (seat0 + j) % 2 == me else "them"
            break
    return contested, opener


def strip_passes(calls):
    k = 0
    while k < len(calls) and calls[k] == "P":
        k += 1
    return calls[k:]


def board_positions(board, calls, dealer, vul, scoring, deal, cards, ours, src, dd):
    """One entry per position of ours: `cards[seat]` bids it."""
    hands = seat_hands(deal)
    final = contract_of(calls, dealer)
    out = []
    seat0 = SEATS.index(dealer)
    for i in range(len(calls)):
        seat = SEATS[(seat0 + i) % 4]
        if seat not in ours:
            continue
        contested, opener = relation(calls, i, dealer)
        out.append({
            "src": src, "board": board, "seat": seat, "i": i, "card": cards[seat],
            "dealer": dealer, "vul": vul, "scoring": scoring, "hand": hands[seat],
            "calls": calls[:i], "contested": contested, "opener": opener,
            "side": "NS" if seat in "NS" else "EW",
            "all_calls": calls, "dd": dd, "final": final,
        })
    return out


def from_compare(path, per_scenario=None):
    d = json.load(open(path))
    out = []
    seen = collections.Counter()
    for n, b in enumerate(d["boards"]):
        seen[b.get("scenario")] += 1
        if per_scenario and seen[b.get("scenario")] > per_scenario:
            continue
        ours = b.get("ours") or []
        if not ours or not b.get("deal"):
            continue
        calls = [call_text(c) for c in ours]
        dealer = SEAT_WORD.get(b["dealer"], b["dealer"])
        dd = (b.get("dd") or {}).get("tricks")
        out += board_positions(
            f"{b.get('scenario')}:{b.get('board')}", calls, dealer,
            VUL_WORD.get(b.get("vul"), "None"), "IMP" if b.get("scoring") == "IMPs" else "MP",
            b["deal"], {"N": b["ns_card"], "S": b["ns_card"], "E": b["ew_card"], "W": b["ew_card"]},
            set(SEATS), "compare", dd)
    return out


def parse_pbn(path):
    """Boards of a PBN: dicts of tags plus the auction calls."""
    boards, cur, aucs = [], None, None
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.rstrip("\n")
        m = re.match(r'\[(\w+) "(.*)"\]', line)
        if m:
            k, v = m.groups()
            # a game starts at its Event, or at a repeated Board (the dailies
            # carry one Event and a game a table)
            if k == "Event" or cur is None or (k == "Board" and "Board" in cur):
                cur = {}
                boards.append(cur)
            cur[k] = v
            aucs = [] if k == "Auction" else None
            continue
        if cur is not None and aucs is not None and line.strip():
            aucs.append(line)
            cur["auction_lines"] = aucs
    return [b for b in boards if "Deal" in b]


def run_dd(rbb, pbn):
    """{(deal, vul): tricks} from `rbb dd`."""
    out = subprocess.run([rbb, "dd", pbn], capture_output=True, text=True)
    table = {}
    for line in out.stdout.splitlines():
        try:
            r = json.loads(line)
        except ValueError:
            continue
        t = r.get("tricks")
        if isinstance(t, dict):
            t = [t[k] for k in SEATS]
        if t:
            table[(r.get("deal"), r.get("vul") or r.get("vulnerability"))] = t
    return table, out.stdout.splitlines()[:1]


def from_pbn(path, us, card, rbb, scoring=None):
    boards = parse_pbn(path)
    dd_table, _ = run_dd(rbb, path)
    out = []
    for b in boards:
        ours = {s for s, w in (("N", "North"), ("E", "East"), ("S", "South"), ("W", "West"))
                if b.get(w) == us}
        if not ours or "auction_lines" not in b:
            continue
        calls = pbn_calls(b["auction_lines"])
        dealer = b.get("Dealer") or b.get("Auction") or "N"
        vul = VUL_WORD.get(b.get("Vulnerable", "None"), "None")
        dd = dd_table.get((b["Deal"], b.get("Vulnerable"))) or dd_table.get((b["Deal"], None))
        if dd is None:
            for (deal, _v), t in dd_table.items():
                if deal == b["Deal"]:
                    dd = t
                    break
        out += board_positions(
            f"{b.get('Room', '')}:{b.get('Board')}", calls, dealer, vul,
            scoring or ("MP" if b.get("Scoring", "").upper().startswith("M") else "IMP"), b["Deal"],
            {s: card for s in SEATS}, ours, "pbn", dd)
    return out


# ── asking the engine ────────────────────────────────────────────────────

def pos_key(p):
    return json.dumps([p["card"], p["hand"], " ".join(p["calls"]), p["dealer"], p["vul"], p["scoring"]])


def ask(rbb, positions, workers, rules_args, cache=None):
    """Attach `answer` (the call --batch decision) to every position. With
    `cache` (a JSONL file), answers already in it are not asked again and new
    ones are appended as they arrive, so an interrupted scan resumes. A card
    the engine does not know (a scenario's own card) leaves its positions
    unanswered; they are counted in the report."""
    import threading
    known = {}
    if cache and os.path.exists(cache):
        for line in open(cache):
            try:
                k, v = json.loads(line)
            except ValueError:
                continue
            known[k] = v
    out_f = open(cache, "a") if cache else None
    lock = threading.Lock()
    by_card = collections.defaultdict(list)
    for n, p in enumerate(positions):
        k = pos_key(p)
        if k in known:
            p["answer"] = known[k]
        else:
            by_card[p["card"]].append(n)
    jobs = []
    for card, ids in by_card.items():
        k = max(1, min(workers, (len(ids) + 999) // 1000))
        for s in range(k):
            jobs.append((card, ids[s::k]))
    tmp = tempfile.mkdtemp(prefix="tier_gap_")

    def run(job_no):
        card, ids = jobs[job_no]
        inp = os.path.join(tmp, f"{job_no}.in")
        with open(inp, "w") as f:
            for n in ids:
                p = positions[n]
                f.write(json.dumps({
                    "id": n, "hand": p["hand"], "auction": " ".join(p["calls"]),
                    "dealer": p["dealer"], "vul": p["vul"], "scoring": p["scoring"]}) + "\n")
        with open(inp) as f:
            res = subprocess.run([rbb, "call", "--batch", "-c", card] + rules_args,
                                 stdin=f, capture_output=True, text=True)
        if res.returncode:
            print(f"warning: card {card} unusable, {len(ids)} positions skipped: "
                  f"{res.stderr.strip()[:120]}", file=sys.stderr)
            return
        for line in res.stdout.splitlines():
            r = json.loads(line)
            if "error" in r:
                continue
            a = {"call": r["call"], "explanation": r.get("explanation"),
                 "rule": r.get("rule"), "tiers": r.get("tiers")}
            positions[r["id"]]["answer"] = a
            if out_f:
                with lock:
                    out_f.write(json.dumps([pos_key(positions[r["id"]]), a]) + "\n")
        if out_f:
            with lock:
                out_f.flush()
        print(f"job {job_no + 1}/{len(jobs)} done ({card}, {len(ids)} positions)", file=sys.stderr)

    with concurrent.futures.ThreadPoolExecutor(max_workers=workers) as ex:
        list(ex.map(run, range(len(jobs))))


# ── classifying ──────────────────────────────────────────────────────────

def tier_of(t):
    """The clear action the tier trace gives, as (tier, why), or None: its
    `aim` (which already needs partner to have bid for game and slam)."""
    if not t or t.get("aim") in (None, "unknown"):
        return None
    aim = t["aim"]
    if aim == "slam":
        return aim, f"slam {t['slam']['answer']} {t['slam'].get('strain')}"
    if aim in ("game", "mid"):
        return aim, f"game {t['game']['answer']} {t['game'].get('strain')}"
    c = t["compete"]
    return aim, f"compete {c['answer']} {c.get('strain')}"


def catch_all(a):
    if a["call"] != "Pass":
        return False
    if a.get("rule") is None:
        return True
    return bool(CATCH_ALL.match(a.get("explanation") or ""))


def scan(positions):
    rows = collections.Counter()      # (aim, contested, opener, kind) -> n
    gaps = collections.defaultdict(lambda: {"n": 0, "conf": 0, "ex": None})
    norule = collections.Counter()
    for p in positions:
        a = p.get("answer")
        if not a:
            continue
        t = a["tiers"] or {}
        aim = t.get("aim", "unknown")
        ca = catch_all(a)
        key = (aim, p["contested"], p["opener"])
        rows[key + ("positions",)] += 1
        if a.get("rule") is None:
            norule[(p["contested"], p["opener"])] += 1
        if not ca:
            continue
        rows[key + ("catch_all",)] += 1
        act = tier_of(t)
        if not act:
            continue
        tier, why = act
        if already_there(tier, p["all_calls"], p["dealer"], p["i"]):
            continue
        c = confirmed(tier, p["side"], p["all_calls"], p["dealer"], p["dd"])
        rows[(tier, p["contested"], p["opener"], "gap")] += 1
        if c:
            rows[(tier, p["contested"], p["opener"], "confirmed")] += 1
        pos = (tier, " ".join(strip_passes(p["calls"])) or "(opening seat)", a.get("explanation") or "no rule")
        g = gaps[pos]
        g["n"] += 1
        g["conf"] += 1 if c else 0
        g["contested"] = p["contested"]
        g["opener"] = p["opener"]
        g["why"] = why
        if g["ex"] is None or (c and not g.get("ex_conf")):
            g["ex"] = f"{p['src']} {p['board']} {p['seat']} {p['hand']}"
            g["ex_conf"] = bool(c)
    return rows, gaps, norule


def table(rows, kind):
    out = ["| tier | contested | uncontested | we opened | they opened | nobody yet |",
           "|---|---:|---:|---:|---:|---:|"]
    tot = collections.Counter()
    for tier in TIER_ORDER + ["unknown"]:
        cells = [sum(v for (a, c, o, k), v in rows.items() if a == tier and k == kind and c == cc)
                 for cc in (True, False)]
        cells += [sum(v for (a, c, o, k), v in rows.items() if a == tier and k == kind and o == oo)
                  for oo in ("us", "them", "none")]
        if tier == "unknown" and kind in ("gap", "confirmed"):
            continue
        out.append(f"| {tier} | " + " | ".join(str(x) for x in cells) + " |")
        for i, x in enumerate(cells):
            tot[i] += x
    out.append("| **all** | " + " | ".join(str(tot[i]) for i in range(5)) + " |")
    return "\n".join(out)


def report(positions, rows, gaps, norule, top):
    n = sum(1 for p in positions if p.get("answer"))
    lines = [f"Positions asked: {len(positions)}; answered: {n}"
             + (f" ({len(positions) - n} skipped: a card the engine does not know)" if n < len(positions) else "") + ".", ""]
    for kind, title in (("positions", "Positions by aim (`we.aim` of the chosen position)"),
                        ("catch_all", "Catch-all passes (or no rule) by aim"),
                        ("gap", "Gaps: catch-all while a tier of the same name has a clear action"),
                        ("confirmed", "Confirmed gaps (double dummy says the side could do better)")):
        lines += [f"### {title}", "", table(rows, kind), ""]
    lines += [f"No rule at all: {sum(norule.values())} "
              f"(contested {sum(v for (c, o), v in norule.items() if c)}).", ""]
    lines += [f"### Top {top} gap positions (weighted by visits)", "",
              "| # | tier | auction (leading passes stripped) | chosen | visits | confirmed | contested | opener | why | example |",
              "|--:|---|---|---|--:|--:|---|---|---|---|"]
    ranked = sorted(gaps.items(), key=lambda kv: (-kv[1]["n"], kv[0]))[:top]
    for i, ((tier, auc, chosen), g) in enumerate(ranked, 1):
        lines.append(f"| {i} | {tier} | {auc} | {chosen} | {g['n']} | {g['conf']} | "
                     f"{'yes' if g['contested'] else 'no'} | {g['opener']} | {g['why']} | {g['ex']} |")
    return "\n".join(lines) + "\n", ranked


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--compare", help="a compare --json file")
    ap.add_argument("--pbn", action="append", default=[], help="a PBN of played boards (repeatable)")
    ap.add_argument("--us", default="Rusty", help="the name tag of our seats in --pbn")
    ap.add_argument("--scoring", choices=["IMP", "MP"], help="--pbn: scoring of every board (default: the board's [Scoring] tag, else IMP)")
    ap.add_argument("--card", default="Brill-GIB-BBO", help="the card our seats play in --pbn")
    ap.add_argument("--rbb", default="target/release/rbb")
    ap.add_argument("--rules", help="a pack checkout or snapshot (default: compiled in)")
    ap.add_argument("--workers", type=int, default=2)
    ap.add_argument("--limit", type=int, help="the first N positions only (testing)")
    ap.add_argument("--per-scenario", type=int, help="--compare: the first N boards of each scenario only")
    ap.add_argument("--cache", help="JSONL file of answers, read first and appended to (resumable)")
    ap.add_argument("--top", type=int, default=25)
    ap.add_argument("--json", help="write the numbers and the gap list here")
    ap.add_argument("--out", help="write the report here as well")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        here = os.path.dirname(os.path.abspath(__file__))
        a.pbn = [os.path.join(here, "..", "fixtures", "tier-gap", "synthetic.pbn")]
        a.compare = None
    if not a.compare and not a.pbn:
        ap.error("give --compare and/or --pbn")
    positions = []
    if a.compare:
        positions += from_compare(a.compare, a.per_scenario)
    for p in a.pbn:
        positions += from_pbn(p, a.us, a.card, a.rbb, a.scoring)
    if a.limit:
        positions = positions[: a.limit]
    ask(a.rbb, positions, a.workers, ["--rules", a.rules] if a.rules else [], a.cache)
    rows, gaps, norule = scan(positions)
    text, ranked = report(positions, rows, gaps, norule, a.top)
    print(text)
    if a.out:
        open(a.out, "w").write(text)
    if a.json:
        json.dump({
            "positions": len(positions),
            "rows": [{"aim": k[0], "contested": k[1], "opener": k[2], "kind": k[3], "n": v}
                     for k, v in sorted(rows.items(), key=str)],
            "gaps": [{"tier": k[0], "auction": k[1], "chosen": k[2], **{x: g[x] for x in ("n", "conf", "contested", "opener", "why", "ex")}}
                     for k, g in sorted(gaps.items(), key=lambda kv: -kv[1]["n"])],
        }, open(a.json, "w"), indent=1)
    if a.self_test:
        assert any(v for (aim, c, o, k), v in rows.items() if k == "positions"), "no positions scanned"
        print("self-test ok")


if __name__ == "__main__":
    main()
