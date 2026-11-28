#!/usr/bin/env python3
"""Every entrant of the Brill dailies ranked by its bidding, at double dummy.

    probes/tools/brill_field.py [--brill DIR] [--since YYYY-MM-DD] [--until YYYY-MM-DD]
                                [--dd-cache FILE] [--rbb BIN] [--json OUT]
                                [--dashboard web/brill/brill-field.json]
                                [--deployments probes/brill-deployments.toml]
                                [--check-par]

Reads the field PBNs (`.rbb-cache/brill/<day>/*-field.pbn`, saved by
brill_fetch.py; default: the main checkout's cache, as brill_dd_data.py
finds it). In the Brill dailies three Brill robots sit North, East and
West at every table and the entrant sits South, so all tables of a board
share the deal and the opponents. Every table's contract is scored at
double dummy (DD), which takes the card play out: what is left is the
bidding (South's calls, and Brill's in reply to them).

What it reports (text on stdout; `--json OUT` writes everything):

1. **Ranking.** Per entrant: DD cross-IMPs a board (IMP events: each
   table against every other table of the board, IMPs averaged) and DD
   MP% (MP events), each for the normal events, the strongest-hand events
   (South holds the strongest hand) and both; boards; median ms per call
   from `[DecisionTime "bid=calls:ms ..."]` (South's own calls). One table
   per entrant per board (a second one is dropped). Boards with fewer than
   4 tables are skipped. A cross-IMP score depends on the field it was
   scored against, which changes from day to day; the paired figures in 2
   do not.
2. **Paired.** Rusty minus each entrant on the boards both played (IMP and
   MP events): IMPs of the difference of the two NS scores at DD, and the
   share of boards where the scores differ; an all-pairs matrix (row minus
   column) for the regular entrants (at least 1,000 boards).
3. **By deployment period.** Rusty minus Brill, BBOBen, BEN, BBA and
   WBridge5, paired as in 2, split at the bidding deployments of
   `probes/brill-deployments.toml` (entries with kind = "bidding").
4. **Penalty doubles.** Per entrant: of the opponents' (East-West's)
   contracts that go down at DD, the share South doubled and the share
   North doubled (the last double of the auction); doubles by North-South
   of contracts that make; of North-South's contracts that go down, the
   share the Brill opponents doubled. That last rate is also broken down
   (all tables pooled: the opponents are the same Brill robots at every
   table) by level band, by declarer's vulnerability, and for contracts
   above par (outranking every par contract, or beating par undoubled:
   `table_errors`' test), for a doubling-aware yardstick.
5. **Speed.** Per entrant: median and 90th-percentile ms per call (each
   table's `bid` time over its calls), the mean, and the hours a
   10,000-board two-table match would take: 10,000 boards x 2 tables x
   the mean calls a board (from the data) x one half (the robot makes half
   of the calls) x the mean ms per call. The Brill robots' own time, from
   `[EngineTime]` (North, East and West), is listed beside them.

All intervals are 95%, by the normal approximation: mean +- 1.96 standard
errors over boards (paired: over the per-board differences). Boards are
taken as independent; days that share a field are not modelled.

An entrant whose median time a call is over 5 seconds is flagged "not a
listed robot (slow: likely a person)"; nothing else is guessed.

**Double dummy.** The DD tables come from the cache `rbb dd` keeps
(`.rbb-cache/dd.jsonl`, the main checkout's by default: tricks only), and
par is computed here from them (a port of bridge-solver's `par::par`;
`--check-par` compares it with `rbb dd`'s on every deal). Deals the cache
lacks are solved with `rbb dd` when a binary is found (`--rbb`, default
the main checkout's `target/release/rbb`), which adds them to the cache.
Without one they are skipped and counted on stderr.

**Dashboard.** `--dashboard PATH` writes the small file the Brill
dashboard reads (`web/brill/brill-field.json`: the ranking, Rusty's paired
column, the regulars' matrix, the periods, the doubling and speed tables).

**Nightly.** `~/bin/brill-daily` (launchd, a sparse clone on the internal
drive, standard-library Python only) should run, after brill_dd_data.py,

    $PY probes/tools/brill_field.py --rbb <rbb binary> --dashboard web/brill/brill-field.json

and commit `web/brill/brill-field.json` with the other two files. That
clone has no `target/` and no `.rbb-cache/dd.jsonl`, so it needs an `rbb`
binary outside Express2T (the macOS release asset, `rbb-<os>-<arch>.tar.gz`, is
enough); with it the first run solves every Brill deal into the clone's
own `.rbb-cache/dd.jsonl` (some 2,000 deals, a minute or two) and later
runs only the new day's 32. Without a binary the tool still runs but
leaves out every deal not in the cache, so it must not then overwrite
the dashboard file (it refuses to, unless `--allow-missing`).

Standard library only. Read-only on the field PBNs.
"""

import argparse
import glob
import json
import math
import os
import re
import statistics as st
import subprocess
import sys
import tempfile
import tomllib
from collections import Counter, defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import brill_report as br  # noqa: E402

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
SEATS = "NESW"
STRAINS = "CDHSN"
EVENTS = {  # file slug -> (scoring, kind)
    "daily-imp": ("IMP", "normal"),
    "daily-imp-strongest-hand": ("IMP", "strongest"),
    "daily-mp": ("MP", "normal"),
    "daily-mp-strongest-hand": ("MP", "strongest"),
}
US = "Rusty"
PERIOD_RIVALS = ("Brill", "BBOBen", "BEN", "BBA", "WBridge5")
REGULAR = 1000          # boards for the all-pairs matrix
MIN_TABLES = 4          # tables a board needs to be scored
SLOW_MS = 5000          # median ms a call above which an entrant is flagged
Z = 1.96


# ------------------------------------------------------------ locations

def main_checkout():
    """The main checkout (a worktree's has the data), else this one."""
    try:
        common = subprocess.run(["git", "-C", ROOT, "rev-parse", "--path-format=absolute", "--git-common-dir"],
                                capture_output=True, text=True, check=True).stdout.strip()
        return os.path.dirname(common)
    except (OSError, subprocess.CalledProcessError):
        return ROOT


def first_existing(*paths):
    for p in paths:
        if p and os.path.exists(p):
            return p
    return paths[0]


# ------------------------------------------------------------------- par

def side_max(tricks, side, strain):
    i = STRAINS.index(strain)
    return max(tricks[s][i] for s in (("N", "S") if side == "NS" else ("E", "W")))


def score_to_side(level, strain, tricks, vul):
    """The side's score in the contract, doubled when it fails."""
    return br.contract_score(level, strain, 0 if tricks >= level + 6 else 1, tricks, vul)


def par(tricks, vul, rbb_quirk=True):
    """(par_ns, par_rank) from a DD table {seat: [C D H S NT]}: a port of
    bridge-solver's `par::par` (the cheapest improving outbid, by either
    side, until neither can improve), par_rank the highest tied par
    contract's rank (0 when par is a pass-out), as `rbb dd` reports them.

    bridge-solver ranks 1C as 0 inside its search, the same as "no
    contract yet", so its outbidding never stops at 1C: where 1C ties with
    a higher contract it names the higher one (par_rank 6 for 2C+2 where
    1C+3 scores the same 130), and a deal whose only par is 1C would get
    the wrong score (none among the Brill deals so far). `rbb_quirk`
    (default) reproduces that, so "above par" here means what it means in
    `compare`; drop it once bridge-solver is fixed."""
    vside = {"NS": br.vulnerable(vul, "N"), "EW": br.vulnerable(vul, "E")}
    cur_rank, cur_ns, cside = 0, 0, None
    while True:
        best = None
        for side in ("NS", "EW"):
            for level in range(1, 8):
                for strain in STRAINS:
                    r = br.rank(level, strain)
                    if r <= cur_rank or (rbb_quirk and r == 1):
                        continue
                    s = score_to_side(level, strain, side_max(tricks, side, strain), vside[side])
                    s_ns = s if side == "NS" else -s
                    if (s_ns > cur_ns if side == "NS" else s_ns < cur_ns) and (best is None or r < best[0]):
                        best = (r, s_ns, side)
        if best is None:
            break
        cur_rank, cur_ns, cside = best
    if cside is None:
        return cur_ns, 0
    top = 0
    for strain in STRAINS:
        t = side_max(tricks, cside, strain)
        for level in range(1, 8):
            if br.rank(level, strain) < cur_rank or (rbb_quirk and br.rank(level, strain) == 1):
                continue
            s = score_to_side(level, strain, t, vside[cside])
            if (s if cside == "NS" else -s) == cur_ns:
                top = max(top, br.rank(level, strain))
                break
    return cur_ns, top


# -------------------------------------------------------------- loading

def load_tables(brill, since, until):
    """Every table of every field PBN, with its board key and timings."""
    out, bad = [], 0
    days = sorted(d for d in os.listdir(brill) if re.fullmatch(r"\d{4}-\d\d-\d\d", d))
    days = [d for d in days if (not since or d >= since) and (not until or d <= until)]
    for day in days:
        for path in sorted(glob.glob(os.path.join(brill, day, "*-field.pbn"))):
            slug = re.sub(r"-\d{4}-\d\d-\d\d-field\.pbn$", "", os.path.basename(path))
            if slug not in EVENTS:
                print(f"brill_field: skipping {path} (unknown event)", file=sys.stderr)
                continue
            scoring, kind = EVENTS[slug]
            games = br.parse_pbn(open(path, encoding="utf-8", errors="replace").read())
            times = {}
            for g in games:
                tg = g["tags"]
                times[(tg.get("Board", "").strip(), tg.get("South", "").strip(), tg.get("Table", "").strip())] = (
                    timing(tg.get("DecisionTime")), timing(tg.get("EngineTime")))
            tables, b = br.tables_of(games, US)
            bad += len(b)
            for t in tables:
                table_no = re.sub(r"^.* ", "", t["label"]) if t["label"] != t["south"] else ""
                t["dt"], t["et"] = times.get((t["board"], t["south"], table_no), (None, None))
                t["day"], t["scoring"], t["kind"] = day, scoring, kind
                t["key"] = (day, slug, t["board"])
                out.append(t)
    return out, days, bad


def timing(tag):
    """(calls, ms) of a DecisionTime/EngineTime tag's `bid=` part."""
    m = re.search(r"\bbid=(\d+):(\d+)", tag or "")
    return (int(m[1]), int(m[2])) if m else None


def load_dd(tables, cache, rbb, check_par=False):
    """{(deal, vul): (tricks, par_ns, par_rank)}; deals not in the cache are
    solved with rbb when it exists. Returns (table, missing deals)."""
    want = {(t["deal"], t["vul"]) for t in tables}
    cached = {}
    if os.path.exists(cache):
        for line in open(cache, encoding="utf-8"):
            try:
                r = json.loads(line)
            except ValueError:
                continue
            tr = r.get("tricks")
            if isinstance(tr, list) and len(tr) == 20:
                cached[r["deal"]] = {s: tr[5 * i:5 * i + 5] for i, s in enumerate(SEATS)}
    missing = sorted({d for d, _ in want if d not in cached})
    todo, rows = [], []
    if (missing or check_par) and rbb and os.path.exists(rbb):
        todo = sorted(want) if check_par else sorted(p for p in want if p[0] in missing)
        with tempfile.TemporaryDirectory() as d:
            src = os.path.join(d, "deals.pbn")
            with open(src, "w") as f:
                for i, (deal, vul) in enumerate(todo):
                    f.write(f'[Board "{i + 1}"]\n[Vulnerable "{vul}"]\n[Deal "{deal}"]\n\n')
            os.makedirs(os.path.dirname(os.path.abspath(cache)), exist_ok=True)
            p = subprocess.run([rbb, "dd", src, "--dd-cache", cache], capture_output=True, text=True)
            if p.returncode != 0:
                sys.exit(f"brill_field: rbb dd failed: {p.stderr.strip()[:400]}")
            rows = [json.loads(line) for line in p.stdout.splitlines() if line.strip()]
            if len(rows) != len(todo):
                sys.exit(f"brill_field: rbb dd gave {len(rows)} rows for {len(todo)} deals")
            for r in rows:
                cached[r["deal"]] = r["tricks"]
        if missing:
            print(f"brill_field: solved {len(missing)} deal(s) with {rbb}", file=sys.stderr)
    out = {}
    for deal, vul in want:
        if deal in cached:
            p_ns, p_rank = par(cached[deal], vul)
            out[(deal, vul)] = (cached[deal], p_ns, p_rank)
    if check_par:
        # rbb dd returns the rows in the order of the deals it was given.
        diff = compared = 0
        for (deal, vul), r in zip(todo, rows):
            mine = out.get((deal, vul))
            if not mine:
                continue
            compared += 1
            if (mine[1], mine[2]) != (r["par_ns"], r["par_rank"]):
                diff += 1
                if diff <= 5:
                    print(f"  par differs: {deal} {vul}: here {mine[1:]}, rbb {r['par_ns'], r['par_rank']}",
                          file=sys.stderr)
        print(f"brill_field: --check-par: {compared} deals compared with rbb dd, {diff} differ", file=sys.stderr)
    return out, [d for d in missing if d not in cached]


# -------------------------------------------------------------- scoring

def score_tables(tables, dd):
    """Attach DD tricks, the DD NS score and par to every table; group by board
    with one table per entrant. {key: [tables]}."""
    boards = defaultdict(dict)
    for t in tables:
        row = dd.get((t["deal"], t["vul"]))
        if row is None:
            continue
        tricks, par_ns, par_rank = row
        c = t["contract"]
        t["par_ns"], t["par_rank"] = par_ns, par_rank
        if c is None:
            t["ddtricks"], t["ddns"] = None, 0
        else:
            lv, s, dbl, decl = c
            t["ddtricks"] = tricks[decl][STRAINS.index(s)]
            t["ddns"] = br.ns_score(c, t["ddtricks"], t["vul"])
        boards[t["key"]].setdefault(t["south"], t)
    return {k: v for k, v in boards.items() if len(v) >= MIN_TABLES}


def ci(xs):
    """[mean, half-width of the 95% interval, n] or None."""
    xs = [x for x in xs if x is not None]
    if not xs:
        return None
    m = st.mean(xs)
    h = Z * st.stdev(xs) / math.sqrt(len(xs)) if len(xs) > 1 else None
    return [round(m, 3), round(h, 3) if h is not None else None, len(xs)]


def pct(sorted_xs, q):
    if not sorted_xs:
        return None
    i = min(len(sorted_xs) - 1, max(0, math.ceil(q * len(sorted_xs)) - 1))
    return sorted_xs[i]


def ranking(boards):
    vals = defaultdict(lambda: defaultdict(list))   # name -> (scoring, kind) -> [score]
    for k, ts in boards.items():
        for name, t in ts.items():
            others = [o["ddns"] for n, o in ts.items() if n != name]
            v = br.cross_imps(t["ddns"], others) if t["scoring"] == "IMP" else br.mp_percent(t["ddns"], others)
            vals[name][(t["scoring"], t["kind"])].append(v)
            vals[name][(t["scoring"], "all")].append(v)
    out = {}
    for name, d in vals.items():
        out[name] = {f"{sc.lower()}_{kind}": ci(d.get((sc, kind), []))
                     for sc in ("IMP", "MP") for kind in ("all", "normal", "strongest")}
        out[name]["boards"] = sum(len(d[(sc, "all")]) for sc in ("IMP", "MP"))
    return out


def ns_index(boards):
    idx = defaultdict(dict)
    for k, ts in boards.items():
        for name, t in ts.items():
            idx[name][k] = t["ddns"]
    return idx


def paired(idx, a, b, keys=None):
    sh = [k for k in idx[a] if k in idx[b] and (keys is None or k in keys)]
    if not sh:
        return None
    d = [br.imps(idx[a][k] - idx[b][k]) for k in sh]
    r = ci(d)
    r.append(round(sum(1 for k in sh if idx[a][k] != idx[b][k]) / len(sh), 3))
    return r   # [mean, half, n, share differing]


def load_periods(path, first_day):
    deps = []
    if os.path.exists(path):
        with open(path, "rb") as f:
            deps = [d for d in tomllib.load(f).get("deployment", []) if d.get("kind") == "bidding"]
    deps.sort(key=lambda d: (d["date"], d.get("started_at", "")))
    ps = []
    if first_day and (not deps or deps[0]["date"] > first_day):
        ps.append({"start": first_day, "label": "before the first recorded deployment"})
    for d in deps:
        if ps and ps[-1]["start"] == d["date"]:
            ps[-1]["label"] = d.get("label", d["date"])
        else:
            ps.append({"start": d["date"], "label": d.get("label", d["date"])})
    for i, p in enumerate(ps):
        p["end"] = ps[i + 1]["start"] if i + 1 < len(ps) else "9999-12-31"
    return ps


# ------------------------------------------------------------- doubling

def doubler(t):
    """The seat of the double that stands in the final contract, or None."""
    first = SEATS.index(t["first"])
    who = None
    for i, (c, _n) in enumerate(t["calls"]):
        s = SEATS[(first + i) % 4]
        if c == "X":
            who = s
        elif c not in ("Pass", "XX"):
            who = None
    return who


def band(level, strain):
    if level >= 6:
        return "slam"
    if level >= {"N": 3, "H": 4, "S": 4, "C": 5, "D": 5}[strain]:
        return "game"
    return "part score 1-2" if level <= 2 else "part score 3 (and 4C/4D)"


BANDS = ("part score 1-2", "part score 3 (and 4C/4D)", "game", "slam")


def above_par(t):
    lv, s, dbl, decl = t["contract"]
    undoubled = br.ns_score((lv, s, 0, decl), t["ddtricks"], t["vul"])
    mine = (lambda x: x) if decl in "NS" else (lambda x: -x)
    return br.rank(lv, s) > t["par_rank"] or mine(undoubled) > mine(t["par_ns"])


def doubling(boards):
    per = defaultdict(Counter)
    pooled = defaultdict(Counter)   # (dimension, value) -> n / doubled
    rusty = defaultdict(Counter)
    for k, ts in boards.items():
        for name, t in ts.items():
            c = per[name]
            c["boards"] += 1
            if not t["contract"]:
                continue
            lv, s, dbl, decl = t["contract"]
            made = t["ddtricks"] >= lv + 6
            who = doubler(t) if dbl else None
            if decl in "EW":
                if made:
                    c["their_made"] += 1
                    if who in ("N", "S"):
                        c[f"x_made_by_{who}"] += 1
                else:
                    c["their_down"] += 1
                    if who in ("N", "S"):
                        c[f"x_down_by_{who}"] += 1
                continue
            if made:
                continue
            c["our_down"] += 1
            c["our_down_x"] += bool(dbl)
            vul = "vulnerable" if br.vulnerable(t["vul"], decl) else "not vulnerable"
            ap = "above par" if above_par(t) else "at or below par"
            b = band(lv, s)
            for tgt in (pooled,) + ((rusty,) if name == US else ()):
                for key in (("all", "all"), ("band", b), ("vul", vul), ("par", ap),
                            ("band above par", b) if ap == "above par" else None,
                            ("band x vul", f"{b}, {vul}")):
                    if key:
                        tgt[key]["n"] += 1
                        tgt[key]["x"] += bool(dbl)
    rows = {}
    for name, c in per.items():
        td, od = c["their_down"], c["our_down"]
        rows[name] = {
            "boards": c["boards"],
            "their_down": td,
            "x_by_S": round(c["x_down_by_S"] / td, 3) if td else None,
            "x_by_N": round(c["x_down_by_N"] / td, 3) if td else None,
            "x_made": c["x_made_by_S"] + c["x_made_by_N"],
            "x_made_by_S": c["x_made_by_S"], "x_made_by_N": c["x_made_by_N"],
            "x_made_per_100": round(100 * (c["x_made_by_S"] + c["x_made_by_N"]) / c["boards"], 2),
            "our_down": od,
            "brill_x": round(c["our_down_x"] / od, 3) if od else None,
        }

    def table(cnt):
        return [{"dimension": d, "value": v, "n": x["n"], "doubled": x["x"],
                 "rate": round(x["x"] / x["n"], 3) if x["n"] else None}
                for (d, v), x in sorted(cnt.items(), key=lambda kv: (order(kv[0])))]
    return rows, table(pooled), table(rusty)


def order(key):
    d, v = key
    dims = ["all", "band", "vul", "par", "band above par", "band x vul"]
    vals = list(BANDS) + ["not vulnerable", "vulnerable", "at or below par", "above par"]
    vi = next((i for i, x in enumerate(vals) if v.startswith(x)), 99)
    return (dims.index(d), vi, v)


# ----------------------------------------------------------------- speed

def speed(boards):
    per = defaultdict(list)
    calls_board = []
    engine = []
    for k, ts in boards.items():
        for name, t in ts.items():
            calls_board.append(len(t["calls"]))
            if t["dt"] and t["dt"][0]:
                per[name].append(t["dt"])
            if t["et"] and t["et"][0]:
                engine.append(t["et"])
    cpb = st.mean(calls_board) if calls_board else 0

    def row(pairs):
        if not pairs:
            return None
        each = sorted(ms / n for n, ms in pairs)
        mean = sum(ms for _, ms in pairs) / sum(n for n, _ in pairs)
        return {"tables": len(pairs), "median_ms": round(st.median(each)), "p90_ms": round(pct(each, .9)),
                "mean_ms": round(mean), "match_hours": round(10000 * 2 * cpb * 0.5 * mean / 3.6e6, 1)}
    rows = {name: row(v) for name, v in per.items()}
    return rows, row(engine), round(cpb, 2)


# ---------------------------------------------------------------- output

def f_imp(r, signed=True):
    if not r:
        return "-"
    return (f"{r[0]:+.2f}" if signed else f"{r[0]:.1f}") + (f" ±{r[1]:.2f}" if signed and r[1] is not None
                                                             else f" ±{r[1]:.1f}" if r[1] is not None else "")


def f_mp(r):
    return "-" if not r else f"{r[0]:.1f} ±{r[1]:.1f}" if r[1] is not None else f"{r[0]:.1f}"


def flag(sp):
    if sp and sp["median_ms"] > SLOW_MS:
        return "not a listed robot (slow: likely a person)"
    return ""


def report(res):
    out = []
    p = out.append
    p(f"Brill dailies {res['from']} to {res['through']}: {res['boards']} boards scored at double dummy "
      f"({res['days']} days); 95% intervals, normal approximation over boards.")
    if res["missing_deals"]:
        p(f"  {res['missing_deals']} deal(s) had no DD table and were left out.")
    p("")
    p("1. Ranking: DD cross-IMPs a board (IMP events) and DD MP% (MP events); normal and strongest-hand events")
    p(f"{'entrant':18} {'boards':>6}  {'xIMP all':>13} {'normal':>13} {'strongest':>13}  {'MP% all':>11} "
      f"{'normal':>11} {'strongest':>11} {'ms/call':>8}  note")
    for e in res["entrants"]:
        r, sp = e, res["speed"].get(e["name"])
        p(f"{e['name'][:18]:18} {e['boards']:>6}  {f_imp(r['imp_all']):>13} {f_imp(r['imp_normal']):>13} "
          f"{f_imp(r['imp_strongest']):>13}  {f_mp(r['mp_all']):>11} {f_mp(r['mp_normal']):>11} "
          f"{f_mp(r['mp_strongest']):>11} {sp['median_ms'] if sp else '-':>8}  {e['note']}")
    p("")
    p(f"2. Paired: {US} minus each entrant on shared boards (IMPs of the DD NS score difference, IMP and MP events)")
    p(f"{'entrant':18} {'boards':>6} {US + ' minus':>14} {'differ':>7}")
    for e in res["entrants"]:
        v = e.get("rusty_minus")
        if v:
            p(f"{e['name'][:18]:18} {v[2]:>6} {f_imp(v):>14} {v[3]:>7.0%}")
    p("")
    regs = res["regulars"]
    p(f"   All pairs, regulars (>= {REGULAR} boards): row minus column, IMPs a board (±95%)")
    p(" " * 12 + "".join(f"{n[:11]:>13}" for n in regs))
    for a in regs:
        p(f"{a[:12]:12}" + "".join(f"{f_imp(res['matrix'][a].get(b)) if b != a else '':>13}" for b in regs))
    p("")
    p(f"3. {US} minus each rival by deployment period (paired DD IMPs a board, ±95%, boards)")
    for per in res["periods"]:
        cells = "  ".join(f"{n} {f_imp(per['vs'][n])} ({per['vs'][n][2]})" if per["vs"].get(n) else f"{n} -"
                          for n in PERIOD_RIVALS)
        p(f"  {per['start']} {per['label'][:28]:28} {cells}")
    p("")
    p("4. Penalty doubles. Their (E-W) contracts down at DD: share doubled by South / by North; "
      "N-S doubles of contracts that make; our (N-S) contracts down at DD: share Brill doubled")
    p(f"{'entrant':18} {'their down':>10} {'X by S':>7} {'X by N':>7} {'X made':>7} {'/100bd':>7} "
      f"{'our down':>9} {'Brill X':>8}")
    for e in res["entrants"]:
        d = res["doubling"][e["name"]]
        if d["boards"] < 100:
            continue
        pc = lambda x: "-" if x is None else f"{x:.1%}"  # noqa: E731
        p(f"{e['name'][:18]:18} {d['their_down']:>10} {pc(d['x_by_S']):>7} {pc(d['x_by_N']):>7} {d['x_made']:>7} "
          f"{d['x_made_per_100']:>7.2f} {d['our_down']:>9} {pc(d['brill_x']):>8}")
    p("")
    p("   Brill (E-W) doubling N-S contracts that go down at DD, all tables pooled "
      f"(and {US}'s tables alone)")
    rus = {(r["dimension"], r["value"]): r for r in res["brill_doubles_rusty"]}
    p(f"   {'':12} {'':38} {'n':>6} {'doubled':>8}   {US + ' n':>8} {'doubled':>8}")
    for r in res["brill_doubles"]:
        q = rus.get((r["dimension"], r["value"]))
        p(f"   {r['dimension']:12} {r['value']:38} {r['n']:>6} {r['rate']:>8.1%}   "
          f"{q['n'] if q else 0:>8} {format(q['rate'], '.1%') if q else '-':>8}")
    p("")
    p(f"5. Speed: ms per call (South's calls, DecisionTime); hours for a 10,000-board two-table match at "
      f"{res['calls_per_board']} calls a board, half by the robot, at the mean")
    p(f"{'entrant':18} {'tables':>6} {'median':>7} {'p90':>7} {'mean':>7} {'hours':>7}")
    rows = sorted(((n, s) for n, s in res["speed"].items() if s), key=lambda x: x[1]["median_ms"])
    if res["engine_speed"]:
        rows.append(("(Brill N/E/W)", res["engine_speed"]))
    for n, s in rows:
        p(f"{n[:18]:18} {s['tables']:>6} {s['median_ms']:>7} {s['p90_ms']:>7} {s['mean_ms']:>7} {s['match_hours']:>7}")
    return "\n".join(out)


def dashboard(res):
    """The small file web/brill.html reads."""
    keep = lambda r: r and [round(r[0], 2), round(r[1], 2) if r[1] is not None else None, r[2]]  # noqa: E731
    return {
        "about": "Every Brill daily entrant ranked by its bidding: each table's contract scored at double dummy. "
                 "Intervals are 95%, normal approximation over boards. Generated by probes/tools/brill_field.py.",
        "from": res["from"], "through": res["through"], "boards": res["boards"], "us": US,
        "regular": REGULAR,
        "entrants": [{"name": e["name"], "boards": e["boards"], "note": e["note"],
                      **{k: keep(e[k]) for k in ("imp_all", "imp_normal", "imp_strongest",
                                                 "mp_all", "mp_normal", "mp_strongest")},
                      "rusty_minus": e.get("rusty_minus") and keep(e["rusty_minus"]) + [e["rusty_minus"][3]],
                      "ms": (res["speed"].get(e["name"]) or {}).get("median_ms")}
                     for e in res["entrants"] if e["boards"] >= 100],
        "others": sum(1 for e in res["entrants"] if e["boards"] < 100),
        "regulars": res["regulars"],
        "matrix": {a: {b: keep(v) for b, v in row.items()} for a, row in res["matrix"].items()},
        "periods": [{"start": p["start"], "label": p["label"], "vs": {n: keep(v) for n, v in p["vs"].items()}}
                    for p in res["periods"]],
        "brill_doubles": [r for r in res["brill_doubles"] if r["dimension"] in ("all", "band", "vul", "band above par")],
        "speed": {n: s for n, s in res["speed"].items() if s and s["tables"] >= 100},
        "calls_per_board": res["calls_per_board"],
    }


def main():
    mc = main_checkout()
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--brill", help="the days' folder (default: .rbb-cache/brill, the main checkout's)")
    ap.add_argument("--since")
    ap.add_argument("--until")
    ap.add_argument("--dd-cache", help="rbb dd's cache (default: .rbb-cache/dd.jsonl, the main checkout's)")
    ap.add_argument("--rbb", help="an rbb binary to solve deals the cache lacks (default: target/release/rbb)")
    ap.add_argument("--json", help="write every figure as JSON")
    ap.add_argument("--dashboard", help="write the dashboard's file (web/brill/brill-field.json)")
    ap.add_argument("--deployments", default=os.path.join(ROOT, "probes", "brill-deployments.toml"))
    ap.add_argument("--check-par", action="store_true", help="compare the par computed here with rbb dd's")
    ap.add_argument("--allow-missing", action="store_true",
                    help="write --dashboard even when deals had no DD table")
    args = ap.parse_args()

    brill = args.brill or first_existing(os.path.join(ROOT, ".rbb-cache", "brill"),
                                         os.path.join(mc, ".rbb-cache", "brill"))
    cache = args.dd_cache or first_existing(os.path.join(ROOT, ".rbb-cache", "dd.jsonl"),
                                            os.path.join(mc, ".rbb-cache", "dd.jsonl"))
    rbb = args.rbb or first_existing(os.path.join(ROOT, "target", "release", "rbb"),
                                     os.path.join(mc, "target", "release", "rbb"))
    if not os.path.isdir(brill):
        sys.exit(f"brill_field: no field PBNs under {brill}")
    tables, days, bad = load_tables(brill, args.since, args.until)
    if not tables:
        sys.exit("brill_field: no tables")
    dd, missing = load_dd(tables, cache, rbb, args.check_par)
    if missing:
        print(f"brill_field: {len(missing)} deal(s) not in {cache} and no rbb to solve them: left out",
              file=sys.stderr)
    if bad:
        print(f"brill_field: {bad} table(s) without a readable contract skipped", file=sys.stderr)
    boards = score_tables(tables, dd)
    if not boards:
        sys.exit("brill_field: no board has a DD table")

    rank = ranking(boards)
    idx = ns_index(boards)
    sp, eng, cpb = speed(boards)
    dbl_rows, pooled, rusty = doubling(boards)
    entrants = []
    for name, r in rank.items():
        e = {"name": name, **r, "note": flag(sp.get(name))}
        if name != US and US in idx:
            e["rusty_minus"] = paired(idx, US, name)
        entrants.append(e)
    entrants.sort(key=lambda e: (e["boards"] < 100, -((e["imp_all"] or [-99])[0])))
    regulars = [e["name"] for e in entrants if e["boards"] >= REGULAR]
    matrix = {a: {b: paired(idx, a, b) for b in regulars if b != a} for a in regulars}
    periods = load_periods(args.deployments, days[0])
    for p in periods:
        keys = {k for k in idx.get(US, {}) if p["start"] <= k[0] < p["end"]}
        p["vs"] = {n: paired(idx, US, n, keys) for n in PERIOD_RIVALS if n in idx and keys}
    periods = [p for p in periods if any(p["vs"].values())]

    res = {
        "from": days[0], "through": days[-1], "days": len(days), "boards": len(boards),
        "missing_deals": len(missing),
        "entrants": entrants, "regulars": regulars, "matrix": matrix, "periods": periods,
        "doubling": dbl_rows, "brill_doubles": pooled, "brill_doubles_rusty": rusty,
        "speed": sp, "engine_speed": eng, "calls_per_board": cpb,
    }
    print(report(res))
    if args.json:
        with open(args.json, "w", encoding="utf-8") as f:
            json.dump(res, f, indent=1, ensure_ascii=False)
            f.write("\n")
    if args.dashboard:
        if missing and not args.allow_missing:
            sys.exit(f"brill_field: not writing {args.dashboard}: {len(missing)} deal(s) without DD "
                     "(give --rbb, or --allow-missing)")
        text = json.dumps(dashboard(res), separators=(",", ":"), ensure_ascii=False) + "\n"
        old = open(args.dashboard, encoding="utf-8").read() if os.path.exists(args.dashboard) else None
        if text != old:
            os.makedirs(os.path.dirname(os.path.abspath(args.dashboard)), exist_ok=True)
            with open(args.dashboard, "w", encoding="utf-8") as f:
                f.write(text)
        print(f"brill_field: {args.dashboard}{' (unchanged)' if text == old else ''}", file=sys.stderr)


if __name__ == "__main__":
    main()
