#!/usr/bin/env python3
"""Reading gaps between Rusty and Brill as partners, from a mixed match.

    probes/tools/match.py --run RUN --a "mixed:brill:url=local,system=GIB-BBO+rusty:card=Brill-GIB-BBO,meanings,rules=PACK" \\
        --b "brill:url=local,system=GIB-BBO" --pavlicek 8000000 --count 2000 --zrd ... --rbb ...
    ./cpu-gate.sh -c 4 probes/tools/brill_partner_gaps.py --run RUN --rbb BIN --rules PACK \\
        --out .rbb-cache/gap-hunt/DATE/brill-partner [--card Brill-GIB-BBO] [--jobs 4]

For every auction the mixed pair (slot A of the run: Brill and Rusty
partners) bid, in both tables, each call of the pair is compared two ways:

- **Brill's call, Rusty's reading** (`brill>rusty`): the bidder's own
  meaning is Brill's `/explain` (extractedConstraints, local container);
  the reader is `rbb explain-auction --json` of the auction on the card,
  which is how Rusty reads a partner (a partner's explanation is never
  passed to the engine, as in the seat service).
- **Rusty's call, Brill's reading** (`rusty>brill`): the bidder's own
  meaning is Rusty's knowledge after the call, the reader Brill's
  `/explain` of the auction.

The comparison is `brill_probe.compare_auction` (HCP against the closest
of our strength ranges within `--hcp-tol`, suit minimum/maximum, artificial
against natural, a call one side has no rule for); each call gets one class
by the worst of its differences:

  contradicts   disjoint HCP or suit range, or one reads it artificial and
                the other natural
  no rule       the reader has no rule for the call (an inferred reading)
                or the bidder's own side has none
  shifted       the readings overlap but neither contains the other
  narrowed      the reader assumes MORE than the bidder shows (inside the
                bidder's range: a constraint the bidder does not promise)
  wider         the reader assumes LESS than the bidder shows (loses info)
  agrees        no difference

Groups: (direction, bidder's rule or rule set, role, kind of gap) with
`role` = the call's place for its side (open, response, rebid, ...), whether
the opponents had bid, and the call type. Each group carries the calls and
boards (frequency) and, for boards where the gap is at or before the
first call at which the mixed table's auction differs from the Brill-Brill
table's, the IMPs the mixed pair gained or lost there (a board counts once
per group; IMPs are the board's result, so a board with several gaps is in
each of their groups).

Brill's `/explain` answers are cached in the same place as brill_probe's
(`.rbb-cache/brill-local/<digest>/explain/`); our readings in the output
directory (`ours.jsonl`, keyed by auction and card). Output: `report.md`,
`calls.jsonl` (every call record), `groups.json`.
"""

import argparse
import hashlib
import json
import os
import subprocess
import sys
import urllib.parse
import urllib.request
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import brill_local  # noqa: E402
import brill_probe as bp  # noqa: E402

UA = "rusty-bidding-bot brill_partner_gaps (local container)"
CLASSES = ["contradicts", "no rule", "shifted", "narrowed", "wider", "agrees"]


def match_to_ours(calls):
    """match.py's calls (1N, Pass, X) as the engine writes them."""
    return " ".join(c + "T" if len(c) == 2 and c[1] == "N" else c for c in calls)


def to_brill(calls):
    return " ".join("P" if c == "Pass" else c for c in calls)


def load_boards(run):
    out = {}
    with open(os.path.join(run, "boards.jsonl")) as f:
        for line in f:
            b = json.loads(line)
            out[b["board"]] = b
    return out


def mixed_tables(boards, slot="A"):
    """(board, table index, table) for the tables of the mixed pair's boards."""
    for b in boards.values():
        for ti, t in enumerate(b["tables"]):
            yield b, ti, t


def fetch_explain(url, cache_dir, auctions, jobs):
    cache_dir.mkdir(parents=True, exist_ok=True)
    todo = [a for a in auctions if not (cache_dir / f"{bp.sha(to_brill(a.split()))}.json").exists()]
    errors = []

    def one(a):
        ba = to_brill(a.split())
        try:
            u = f"{url}/explain?auction={urllib.parse.quote(ba)}"
            with urllib.request.urlopen(urllib.request.Request(u, headers={"User-Agent": UA}), timeout=120) as r:
                raw = r.read()
            if not isinstance(json.loads(raw), list):
                raise ValueError(raw[:200])
            (cache_dir / f"{bp.sha(ba)}.json.tmp").write_bytes(raw)
            (cache_dir / f"{bp.sha(ba)}.json.tmp").rename(cache_dir / f"{bp.sha(ba)}.json")
        except Exception as e:  # noqa: BLE001
            errors.append((a, str(e)[:200]))
    with ThreadPoolExecutor(jobs) as ex:
        list(ex.map(one, todo))
    print(f"Brill /explain: {len(todo)} fetched, {len(errors)} errors", file=sys.stderr)
    return errors


def our_readings(args, auctions, out):
    """auction -> `explain-auction --json` (cached in out/ours.jsonl by auction, card and rules)."""
    path = out / "ours.jsonl"
    ident = hashlib.sha1(json.dumps([args.card, args.rules, args.rbb, args.set]).encode()).hexdigest()[:10]
    have = {}
    if path.exists():
        for line in open(path):
            r = json.loads(line)
            if r["id"] == ident:
                have[r["a"]] = r["o"]
    todo = [a for a in auctions if a not in have]
    card = bp.resolve_card(args.card)

    def one(a):
        return a, bp.our_reading(args.rbb, card, args.rules, match_to_ours(a.split()), args.set)
    with ThreadPoolExecutor(args.jobs) as ex, open(path, "a") as f:
        for i, (a, o) in enumerate(ex.map(one, todo)):
            have[a] = o
            f.write(json.dumps({"id": ident, "a": a, "o": o}) + "\n")
            if (i + 1) % 500 == 0:
                print(f"ours {i + 1}/{len(todo)}", file=sys.stderr)
    return have


# ---------------------------------------------------------------- classify

def rng_rel(bidder, reader):
    """How the reader's (lo, hi) stands to the bidder's."""
    (bl, bh), (rl, rh) = bidder, reader
    if rh < bl or bh < rl:
        return "contradicts"
    if (rl, rh) == (bl, bh):
        return "agrees"
    if rl <= bl and rh >= bh:
        return "wider"
    if rl >= bl and rh <= bh:
        return "narrowed"
    return "shifted"


def hcp_pair(d):
    """(ours, brill) as numeric (lo, hi) ranges for an hcp diff."""
    o = d["ours_pts"] if d.get("ours_pts") else d["ours"]
    b = d["brill"]
    return (o[0], o[1]), (b[0] or 0, bp.UNB if b[1] is None else b[1])


def classify(rec, who):
    """One class for the call and the list of (dimension, class, text)."""
    brill_bids = who == "brill"
    items = []
    for d in rec["diffs"]:
        k = d["kind"]
        if k in bp.INFO_KINDS:
            continue
        if k in ("ours-no-rule", "brill-no-rule"):
            items.append(("Rusty-no-rule" if k == "ours-no-rule" else "Brill-no-rule", "no rule",
                          "Rusty has no rule" if k == "ours-no-rule" else "Brill has no rule"))
        elif k == "artificial":
            items.append(("artificial", "contradicts", f"artificial: Rusty {d['ours']}, Brill {d['brill']}"))
        elif k.startswith("hcp"):
            o, b = hcp_pair(d)
            bidder, reader = (b, o) if brill_bids else (o, b)
            c = "contradicts" if k == "hcp-conflict" else rng_rel(bidder, reader)
            items.append(("hcp", c if c != "agrees" else "shifted", bp.describe(d)))
        elif k.startswith("len"):
            o, b = tuple(d["ours"]), tuple(d["brill"])
            bidder, reader = (b, o) if brill_bids else (o, b)
            c = "contradicts" if k == "len-conflict" else rng_rel(bidder, reader)
            items.append((d["dim"], c if c != "agrees" else "shifted", bp.describe(d)))
    cls = "agrees"
    for c in CLASSES[:-1]:
        if any(i[1] == c for i in items):
            cls = c
            break
    return cls, items


def role(calls, i, _unused=None):
    """The call's place for its side: who opened, which of the side's calls
    (partner's included) it is, whether the opponents have bid, the call type."""
    side = i % 2
    live = [j for j in range(i) if calls[j] != "Pass"]
    own = [j for j in live if j % 2 == side]
    opp = [j for j in live if j % 2 != side]
    c = calls[i]
    ctype = c if c in ("Pass", "X", "XX") else (f"{c[0]}NT" if c[1] == "N" else f"{c[0]}x")
    if not live:
        return f"first live call (seat {min(i, 3) + 1}), {ctype}"
    opened = "we opened" if live[0] % 2 == side else "they opened"
    cont = "contested" if (opp and own) or (opened == "we opened" and len(opp) > 0) else "uncontested"
    if opened == "they opened" and len(opp) == 1:
        cont = "over their opening"
    return f"{opened}, our call #{len(own) + 1}, {cont}, {ctype}"


def short_rule(rule, who):
    if not rule:
        return "(none)"
    if who == "rusty":
        return rule.split()[0] if " " in rule else rule  # the module
    return rule.split(" | ")[0][:70]


def group_key(who, bidder_rule_label, rolekey, items):
    kinds = sorted({f"{'len' if d in 'CDHS' else d}:{c}" for d, c, _ in items})
    return (f"{who}>{'rusty' if who == 'brill' else 'brill'}", bidder_rule_label, rolekey, ", ".join(kinds))


# ---------------------------------------------------------------- main

def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--run", required=True, help="the match run directory (mixed pair as A)")
    ap.add_argument("--out", required=True)
    ap.add_argument("--rbb", required=True)
    ap.add_argument("--rules", help="rules pack (default: compiled in)")
    ap.add_argument("--card", default="Brill-GIB-BBO")
    ap.add_argument("--set", action="append", default=[])
    ap.add_argument("--brill-url", default=brill_local.LOCAL_DEFAULT)
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--hcp-tol", type=int, default=2)
    ap.add_argument("--top", type=int, default=30)
    args = ap.parse_args()
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    run = os.path.abspath(args.run)
    settings = json.load(open(os.path.join(run, "match.json")))
    boards = load_boards(run)
    print(f"{len(boards)} boards; A = {settings['names']['A']}", file=sys.stderr)

    # the auctions of the mixed pair's tables
    auctions = sorted({" ".join(t["calls"]) for b in boards.values() for t in b["tables"]
                       if any(m.get("who") for m in t["meta"])} - {""})
    brill_url = args.brill_url.rstrip("/")
    brill_local.require_up(brill_url)
    ed = Path(brill_local.cache_root(str(bp.MAIN_CACHE), brill_url)) / "explain"
    errs = fetch_explain(brill_url, ed, auctions, args.jobs)
    bad = {a for a, _ in errs}
    ours = our_readings(args, [a for a in auctions if a not in bad], out)

    cache = {}
    for a in auctions:
        if a in bad:
            continue
        calls = a.split()
        row = {"auction": match_to_ours(calls)}
        b = json.load(open(ed / f"{bp.sha(to_brill(calls))}.json"))
        recs = bp.compare_auction(row, b, ours[a], args.hcp_tol)
        if recs is not None:
            cache[a] = (recs, b)
    print(f"{len(cache)}/{len(auctions)} auctions compared", file=sys.stderr)

    calls_out = open(out / "calls.jsonl", "w")
    totals = Counter()
    by_dir = defaultdict(Counter)
    groups = {}
    imp_seen = set()
    for b in boards.values():
        fd = b.get("first_diff")
        for ti, t in enumerate(b["tables"]):
            a = " ".join(t["calls"])
            if a not in cache:
                continue
            recs, bl = cache[a]
            for i, m in enumerate(t["meta"]):
                if m.get("by") != "A" or not m.get("who"):
                    continue
                who = m["who"]
                rec = recs[i]
                cls, items = classify(rec, who)
                if who == "brill":
                    label = (rec["brill"].get("set") or "(none)")[:70]
                else:
                    label = rec.get("our_module") or "(no rule)"
                rk = role(t["calls"], i, None)
                direction = f"{who}>{'rusty' if who == 'brill' else 'brill'}"
                totals[cls] += 1
                by_dir[direction][cls] += 1
                rowc = {"board": b["board"], "table": ti, "i": i, "who": who, "call": t["calls"][i],
                        "prefix": " ".join(t["calls"][:i]), "class": cls, "role": rk,
                        "bidder_rule": label, "our_rule": rec["our_rule"], "our_means": rec["our_means"],
                        "brill_means": rec["brill"]["means"], "brill_set": rec["brill"]["set"],
                        "own_text": m.get("expl"), "items": items}
                calls_out.write(json.dumps(rowc) + "\n")
                if cls == "agrees":
                    continue
                key = group_key(who, label, rk, items)
                g = groups.setdefault(key, {"calls": 0, "boards": set(), "imps": 0.0, "imp_boards": set(),
                                            "lost": 0.0, "ex": None, "class": Counter()})
                g["calls"] += 1
                g["class"][cls] += 1
                g["boards"].add(b["board"])
                if g["ex"] is None:
                    g["ex"] = rowc
                # IMPs: the board's result, when the gap is at or before the first differing call
                if fd is not None and i <= fd["index"] and (b["board"], key) not in imp_seen:
                    imp_seen.add((b["board"], key))
                    g["imp_boards"].add(b["board"])
                    g["imps"] += b["imps_a"]
                    g["lost"] += min(0, b["imps_a"])
    calls_out.close()

    glist = []
    for k, g in groups.items():
        glist.append({"direction": k[0], "bidder_rule": k[1], "role": k[2], "gap": k[3],
                      "calls": g["calls"], "boards": len(g["boards"]), "imp_boards": len(g["imp_boards"]),
                      "imps_net": round(g["imps"], 1), "imps_lost": round(g["lost"], 1),
                      "classes": dict(g["class"]), "example": g["ex"]})
    json.dump(glist, open(out / "groups.json", "w"), indent=1)
    write_report(out / "report.md", settings, boards, totals, by_dir, glist, len(cache), len(auctions), args)
    print(f"wrote {out / 'report.md'}", file=sys.stderr)


def mixed_summary(boards):
    imps = [b["imps_a"] for b in boards.values()]
    n = len(imps)
    if not n:
        return "no boards"
    m = sum(imps) / n
    sd = (sum((x - m) ** 2 for x in imps) / max(1, n - 1)) ** 0.5
    se = sd / n ** 0.5
    return f"{m:+.3f} IMPs a board (95% {m - 1.96 * se:+.3f} .. {m + 1.96 * se:+.3f}), n {n}, total {sum(imps):+.0f}"


def diagnose(g):
    """A first-guess one-liner; the person reading the report refines it."""
    ex = g["example"]
    gap = g["gap"]
    if "Rusty-no-rule" in gap:
        if g["direction"] == "brill>rusty":
            return "our rule missing: Rusty has no rule for its partner Brill's call here (read by fallback)"
        return "our own call came from no rule (a fallback pass or call): a rule is missing"
    if "Brill-no-rule" in gap:
        if g["direction"] == "brill>rusty":
            return "Brill's own call has no system rule (Brill fallback); nothing to read: don't care"
        return "Brill has no rule for our call (reads it by inference): fine if rare, else our call is off-system"
    if "artificial" in gap:
        return "artificial vs natural: one side treats the call as a convention the other plays naturally"
    if "contradicts" in gap:
        return "our rule wrong or Brill's meaning differs by treatment: ranges disjoint; check Brill's text"
    return "range difference: floor/top of ours differs from Brill's; fix only where par supports"


def write_report(path, settings, boards, totals, by_dir, glist, ncomp, nauc, args):
    L = []
    L.append("# Brill as Rusty's partner: reading gaps\n")
    L.append(f"Run: `{os.path.basename(args.run)}`; mixed pair A = {settings['names']['A']}; "
             f"B = {settings['names']['B']}; deals {settings['deals']}; card `{args.card}`; "
             f"rules `{args.rules or 'compiled in'}`.\n")
    L.append(f"Mixed pair vs Brill+Brill at the other table: {mixed_summary(boards)}.\n")
    L.append(f"Auctions of the mixed pair: {nauc}, compared {ncomp}.\n")
    L.append("## Calls by class\n")
    L.append("| direction | calls | " + " | ".join(CLASSES) + " |")
    L.append("|---|---|" + "---|" * len(CLASSES))
    for d in ("brill>rusty", "rusty>brill"):
        c = by_dir.get(d, Counter())
        n = sum(c.values())
        L.append(f"| {d} (bidder>reader) | {n} | " + " | ".join(
            f"{c[k]} ({100 * c[k] / n:.1f}%)" if n else "0" for k in CLASSES) + " |")
    n = sum(totals.values())
    L.append(f"| all | {n} | " + " | ".join(f"{totals[k]} ({100 * totals[k] / n:.1f}%)" if n else "0" for k in CLASSES) + " |\n")
    L.append("`brill>rusty`: Brill's call, Brill's own `/explain` against Rusty's reading. "
             "`rusty>brill`: Rusty's call and knowledge against Brill's `/explain` of it. "
             "`narrowed` = the reader assumes more than the bidder shows; `wider` = less.\n")

    def top(key, title):
        L.append(f"## {title}\n")
        L.append("| # | direction | bidder's rule | role | gap | calls | boards | IMPs net (n boards) | lost | diagnosis |")
        L.append("|---|---|---|---|---|---|---|---|---|---|")
        for i, g in enumerate(sorted(glist, key=key)[:args.top], 1):
            L.append(f"| {i} | {g['direction']} | {g['bidder_rule']} | {g['role']} | {g['gap']} | {g['calls']} | "
                     f"{g['boards']} | {g['imps_net']:+} ({g['imp_boards']}) | {g['imps_lost']:+} | {diagnose(g)} |")
        L.append("")
        for i, g in enumerate(sorted(glist, key=key)[:args.top], 1):
            e = g["example"]
            L.append(f"{i}. board {e['board']} table {e['table']}: `{e['prefix'] or '-'}` then **{e['call']}** "
                     f"({e['who']}); bidder's text: {e['own_text'] or '(none)'}; "
                     f"Rusty's reading: {e['our_means'] or '(none)'} [{e['our_rule']}]; "
                     f"Brill: {e['brill_means'] or '(none)'} [{e['brill_set']}]; "
                     f"differences: {'; '.join(t for _, _, t in e['items'])}")
        L.append("")
    byrule = {}
    for g in glist:
        r = byrule.setdefault((g["direction"], g["bidder_rule"]), {"calls": 0, "boards": 0, "imps": 0.0, "lost": 0.0,
                                                                  "gaps": Counter()})
        r["calls"] += g["calls"]
        r["boards"] += g["boards"]
        r["imps"] += g["imps_net"]
        r["lost"] += g["imps_lost"]
        r["gaps"][g["gap"]] += g["calls"]
    L.append("## Top 30 bidder rules by gap calls (all roles)\n")
    L.append("| # | direction | bidder's rule | gap calls | board-groups | IMPs net | lost | commonest gaps |")
    L.append("|---|---|---|---|---|---|---|---|")
    for i, (k, r) in enumerate(sorted(byrule.items(), key=lambda kv: -kv[1]["calls"])[:args.top], 1):
        L.append(f"| {i} | {k[0]} | {k[1]} | {r['calls']} | {r['boards']} | {r['imps']:+.1f} | {r['lost']:+.1f} | "
                 + "; ".join(f"{g} ({n})" for g, n in r["gaps"].most_common(3)) + " |")
    L.append("")
    top(lambda g: -g["calls"], f"Top {args.top} gap groups by frequency")
    top(lambda g: g["imps_lost"], f"Top {args.top} gap groups by IMPs lost (boards where the gap is at or before the first differing call)")
    open(path, "w").write("\n".join(L))


if __name__ == "__main__":
    main()
