#!/usr/bin/env python3
"""Response times in the Brill dailies, for the dashboard.

    probes/tools/brill_times.py [--brill DIR] [--json OUT] [--dashboard web/brill/brill-times.json]

Two sources, both Thorvald's:

1. The daily results mails (`.rbb-cache/brill/<day>/mail.txt`) carry, since
   2026-11-04, a section on Rusty's own response time as Brill measures it:

       Response time of Rusty (measured from our side; limit 15 s per player per board):
         Daily IMP: per call 0.4 s x23, per card 1.0 s x169, slowest 14 s; per board 43 s x8,
                    per player 15 s, slowest player 32 s (over 15 s); total 177 s

   (one line per event). "per player" is the time for one of Rusty's
   seats on one board, so "slowest player" against the limit says whether
   Rusty ran over it that session. Bidding is Rusty; card play is BEN on
   the droplet, so the card figures are BEN's as Rusty's seat service runs it.

2. The field PBNs (`*-field.pbn`) carry `[DecisionTime "bid=calls:ms
   lead=cards:ms declare=cards:ms defence=cards:ms"]` for South (every
   entrant) and `[EngineTime ...]` for Brill's North, East and West. These
   are totals per table, so the figures here are per-table averages: ms a
   call and ms a card. Thorvald times them from his side, so they include
   each robot's network.

Per entrant: tables, bidding ms a call (median, 90th and 99th percentile,
max), play ms a card (median, 90th), and a grade for play with a person:
instant (median under 100 ms), quick (under 500 ms), noticeable (under
1.5 s), slow. A 99th percentile over 5 s is flagged as stalls. Entrants
with fewer than 100 timed tables are left out of the dashboard.

Standard library only. The nightly job (~/bin/brill-daily) runs it after
brill_field.py: `$PY probes/tools/brill_times.py --dashboard web/brill/brill-times.json`.
"""

import argparse
import glob
import json
import os
import re
import statistics
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from brill_dd_data import default_brill_dir  # noqa: E402

US = "Rusty"
MIN_TABLES = 100

HEAD = re.compile(r"^Response time of (?P<who>.+?) \((?:.*limit (?P<limit>[\d.]+) s per player per board|[^)]*)\):")
LINE = re.compile(
    r"^\s+(?P<event>Daily[^:]*): per call (?P<call>[\d.]+) s x(?P<calls>\d+), per card (?P<card>[\d.]+) s x(?P<cards>\d+), "
    r"slowest (?P<slowest>[\d.]+) s; per board (?P<board>[\d.]+) s(?: x(?P<boards>\d+), per player (?P<player>[\d.]+) s"
    r"(?: \(over [\d.]+ s\))?, slowest player (?P<slowest_player>[\d.]+) s|, of which \S+ (?P<ours>[\d.]+) s)")
TAG = re.compile(r'^\[(South|DecisionTime|EngineTime) "([^"]*)"\]')
PART = re.compile(r"(\w+)=(\d+):(\d+)")


def mails(brill):
    days, limit, unparsed = [], None, []
    for path in sorted(glob.glob(os.path.join(brill, "*", "mail.txt"))):
        day = os.path.basename(os.path.dirname(path))
        events, inside = [], False
        for line in open(path, encoding="utf-8", errors="replace"):
            m = HEAD.match(line)
            if m:
                inside = m["who"] == US
                if m["limit"]:
                    limit = float(m["limit"])
                continue
            if not inside:
                continue
            m = LINE.match(line)
            if m:
                g = m.groupdict()
                ev = {"event": g.pop("event").strip()}
                ev.update({k: (int(v) if k in ("calls", "cards", "boards") else float(v))
                           for k, v in g.items() if v is not None})
                # Mails before 2026-11-20 give no per-player figure and no limit.
                ev["over"] = ev["slowest_player"] > limit if "slowest_player" in ev and limit else None
                events.append(ev)
            elif line.strip() and line.startswith("  ") and line.strip().startswith("Daily"):
                unparsed.append(f"{day}: {line.strip()}")
            elif not line.strip() or not line.startswith(" "):
                inside = False
        if events:
            calls = sum(e["calls"] for e in events)
            cards = sum(e["cards"] for e in events)
            days.append({
                "date": day,
                "call_s": round(sum(e["call"] * e["calls"] for e in events) / calls, 3) if calls else None,
                "card_s": round(sum(e["card"] * e["cards"] for e in events) / cards, 3) if cards else None,
                "slowest_s": max(e["slowest"] for e in events),
                "slowest_player_s": max((e["slowest_player"] for e in events if "slowest_player" in e), default=None),
                "events_over": (sum(e["over"] for e in events) if all(e["over"] is not None for e in events) else None),
                "events": events,
            })
    return days, limit, unparsed


def quantile(xs, q):
    xs = sorted(xs)
    return xs[min(len(xs) - 1, int(q * len(xs)))]


def grade(median_ms):
    return ("instant" if median_ms < 100 else "quick" if median_ms < 500
            else "noticeable" if median_ms < 1500 else "slow")


def field(brill):
    bid, card, engine = {}, {}, []
    for path in glob.glob(os.path.join(brill, "*", "*-field.pbn")):
        south = None
        for line in open(path, encoding="utf-8", errors="replace"):
            m = TAG.match(line.strip())
            if not m:
                continue
            kind, val = m.groups()
            if kind == "South":
                south = val.strip()
                continue
            parts = {k: (int(n), int(ms)) for k, n, ms in PART.findall(val)}
            if kind == "EngineTime":
                n, ms = parts.get("bid", (0, 0))
                if n:
                    engine.append(ms / n)
                continue
            n, ms = parts.get("bid", (0, 0))
            if n:
                bid.setdefault(south, []).append(ms / n)
            cn = sum(parts.get(k, (0, 0))[0] for k in ("lead", "declare", "defence"))
            cms = sum(parts.get(k, (0, 0))[1] for k in ("lead", "declare", "defence"))
            if cn:
                card.setdefault(south, []).append(cms / cn)

    def stats(xs):
        return {"tables": len(xs), "median_ms": round(statistics.median(xs)), "p90_ms": round(quantile(xs, .9)),
                "p99_ms": round(quantile(xs, .99)), "max_ms": round(max(xs))}

    rows = []
    for name, xs in bid.items():
        s = stats(xs)
        c = card.get(name)
        s.update({"name": name, "grade": grade(s["median_ms"]), "stalls": s["p99_ms"] > 5000,
                  "card_median_ms": round(statistics.median(c)) if c else None,
                  "card_p90_ms": round(quantile(c, .9)) if c else None})
        rows.append(s)
    rows.sort(key=lambda r: r["median_ms"])
    return rows, (stats(engine) if engine else None)


def report(res):
    print(f"Rusty's response time from the mails (limit {res['limit_s']} s per player per board)")
    for d in res["rusty"]:
        over = ("" if d["events_over"] is None else
                f", slowest player-board {d['slowest_player_s']:.0f} s, events over the limit {d['events_over']}/{len(d['events'])}")
        print(f"  {d['date']}: call {d['call_s']:.2f} s, card {d['card_s']:.2f} s, slowest decision {d['slowest_s']:.1f} s{over}")
    print("\nEvery entrant (field PBNs; per-table averages): bidding ms a call median/p90/p99/max, play ms a card median/p90")
    for r in res["entrants"]:
        print(f"  {r['name'][:18]:18} {r['tables']:5}  {r['median_ms']:6} {r['p90_ms']:6} {r['p99_ms']:6} {r['max_ms']:8}"
              f"  | {r['card_median_ms'] or '-':>6} {r['card_p90_ms'] or '-':>6}  {r['grade']}{' (stalls)' if r['stalls'] else ''}")
    e = res["brill_nesw"]
    if e:
        print(f"  {'Brill N/E/W':18} {e['tables']:5}  {e['median_ms']:6} {e['p90_ms']:6} {e['p99_ms']:6} {e['max_ms']:8}")
    for u in res["unparsed"]:
        print(f"unparsed: {u}", file=sys.stderr)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--brill", default=default_brill_dir())
    ap.add_argument("--json", help="the full result")
    ap.add_argument("--dashboard", help="the dashboard's data file (web/brill/brill-times.json)")
    args = ap.parse_args()
    days, limit, unparsed = mails(args.brill)
    entrants, engine = field(args.brill)
    res = {
        "about": "Response times in the Brill dailies: Rusty's from the results mails (Brill's measurement, "
                 "with its per-player-per-board limit), every entrant's from the field PBNs' DecisionTime "
                 "(per-table averages). Generated by probes/tools/brill_times.py.",
        "through": max((os.path.basename(os.path.dirname(p)) for p in glob.glob(os.path.join(args.brill, "*", "*-field.pbn"))), default=None),
        "limit_s": limit, "us": US, "rusty": days, "entrants": entrants, "brill_nesw": engine, "unparsed": unparsed,
    }
    report(res)
    if args.json:
        with open(args.json, "w") as f:
            json.dump(res, f, indent=1)
    if args.dashboard:
        dash = dict(res, entrants=[r for r in entrants if r["tables"] >= MIN_TABLES])
        dash.pop("unparsed")
        with open(args.dashboard, "w") as f:
            json.dump(dash, f, separators=(",", ":"))
        print(f"brill_times: {args.dashboard}", file=sys.stderr)


if __name__ == "__main__":
    main()
