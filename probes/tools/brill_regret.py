#!/usr/bin/env python3
"""Per-decision regret of every South call in the Brill dailies, Rusty's
regret summed by the rule that bid it, and a senseless-call detector that
works for every entrant.

    probes/tools/brill_regret.py [FIELD.pbn...] [--json OUT] [--md OUT]
        [--all-decisions] [--rbb target/release/rbb] [--card cards/json/Brill.json]
        [--no-engine] [--jobs N]

Run it through `./cpu-gate.sh` (it runs `rbb dd`, `rbb call --batch` and
one `rbb explain-auction` per Rusty table). The default input is every
`.rbb-cache/brill/<day>/*-field.pbn`; engine answers are cached in
`.rbb-cache/brill-regret/` per binary, so a rerun takes seconds.

**The comparison.** N, E and W are Brill robots at every table and South
is the entrant, so all tables of a board share the auction until South's
first differing call, and the robots answer the same auction the same way.
At every South decision the tables with the identical auction so far form
a group; each call made there gets the mean double-dummy result of the
tables that made it: IMPs (the mean over table pairs of the IMPs between
their NS scores at DD) and MP% (each table's MP% at DD against the whole
board). A call is *supported* when at least `--min-support` tables (3) or
`--min-share` of the group (10%, and at least 2 tables) made it.

- **Regret** of the call made: the best supported alternative (best by the
  event's scoring) minus the made call, in IMPs, floored at 0; also
  **vs consensus**, signed: the plurality call minus the made call.
- **Confounder.** After a different call the continuation comes from that
  entrant's own later calls (and the robots' answers to them), so regret
  measures the call together with its follow-ups. By default a table's
  decisions count up to and including the first one where its call leaves
  the group's plurality (after that its groups are its own path and
  small); `--all-decisions` counts every decision.
- **Senseless** (every entrant): at a decision of a group of at least
  `--sl-group` tables (8), the call was rare (made by at most one other
  table, when that is at most `--sl-rare` of the group, 12.5%; or by under
  5% of it), a consensus call exists (plurality, at least 3 tables and
  `--sl-cons` of the group, 40%), and against the consensus tables the
  call cost at
  least `--sl-imps` IMPs (5) at DD in an IMP event, or left the table at
  `--sl-mp`% (25) or worse with the consensus `--sl-mp-gap` points (30)
  better in an MP event.
- **Rusty's own meaning** (Rusty only): `explain-auction --json --deal` on
  the table; flagged when South's call puts its hand outside what our
  engine reads it as (HCP or a suit length newly contradicted), when South
  passes a call our engine reads as forcing (partner's forcing call, or
  below game in a game force), or when no rule reads the call. Counted as
  senseless when it also cost `--sl-own-imps` (3) IMPs against consensus.

**Rusty by rule.** Each Rusty decision is asked of today's engine (`rbb
call --batch`, card `cards/json/Brill.json`: the card the seat service
plays), giving the rule today and whether today's call equals the one
played; the played call's reading comes from `explain-auction`. Regret is
summed by rule (file:line and meaning), today's rule where the call is
unchanged, the played call's reading rule (marked *changed*) where it is
not; with boards, recency weight (1.0 since 2026-11-10, 0.5 for
10-25..11-09, 0.25 before) and the costliest example. The queue ranks by
the weighted regret shrunk by the better call's support, x k/(k+3) for k
tables (`--shrink`): raw regret is a maximum over noisy means, and two
lucky tables against our sixteen are mostly DD noise.

Standard library only; reuses `brill_report.py` for parsing and scoring.
"""

import argparse
import glob
import hashlib
import json
import math
import os
import subprocess
import sys
import tempfile
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import brill_report as br  # noqa: E402

ROOT = br.ROOT
SEATS = br.SEATS


# ------------------------------------------------------------------ data

def recency(date):
    d = date.replace(".", "-")
    if d >= "2026-11-10":
        return 1.0
    if d >= "2026-10-25":
        return 0.5
    return 0.25


def seat_of(t, i):
    return SEATS[(SEATS.index(t["first"]) + i) % 4]


def load(paths, us, rbb, dd_cache):
    games = []
    for p in paths:
        with open(p, encoding="utf-8", errors="replace") as f:
            games.extend(br.parse_pbn(f.read()))
    tables, warnings = br.tables_of(games, us)
    dd = br.dd_tables(tables, rbb, dd_cache)
    boards = defaultdict(list)
    for t in tables:
        boards[(t["event"], t["date"], t["board"])].append(t)
    events = defaultdict(list)
    for t in tables:
        events[(t["event"], t["date"])].append(t)
    scoring = {k: br.event_scoring(v, "MP") for k, v in events.items()}
    out = []
    for key, bt in boards.items():
        deal = Counter(t["deal"] for t in bt).most_common(1)[0][0]
        dropped = [t for t in bt if t["deal"] != deal]
        for t in dropped:
            warnings.append(f"{key}: {t['label']} has another deal; dropped")
        bt = [t for t in bt if t["deal"] == deal]
        row = dd[deal]
        for t in bt:
            c = t["contract"]
            t["dd_tricks"] = br.dd_of(row, c[3], c[1]) if c else None
            t["ns_dd"] = br.ns_score(c, t["dd_tricks"], t["vul"]) if c else 0
        for t in bt:
            others = [o["ns_dd"] for o in bt if o is not t]
            t["mp_dd"] = br.mp_percent(t["ns_dd"], others)
            t["imp_dd"] = br.cross_imps(t["ns_dd"], others)
        sc = scoring[(key[0], key[1])]
        out.append({"event": key[0], "date": key[1], "board": key[2], "scoring": sc,
                    "strong": "strongest" in key[0].lower(), "weight": recency(key[1]),
                    "deal": deal, "dd": row, "tables": bt})
    out.sort(key=lambda b: (b["date"], b["event"], int(b["board"]) if b["board"].isdigit() else 0))
    return out, warnings


# ------------------------------------------------------------- decisions

def pair_imps(a_tables, c_tables):
    """Mean IMPs of the a-tables' NS scores at DD over the c-tables'."""
    if not a_tables or not c_tables:
        return 0.0
    s = sum(br.imps(a["ns_dd"] - c["ns_dd"]) for a in a_tables for c in c_tables)
    return s / (len(a_tables) * len(c_tables))


def mean(xs):
    xs = [x for x in xs if x is not None]
    return sum(xs) / len(xs) if xs else None


def decisions_of(board, args):
    """Every South decision at every table of the board, with its group's
    calls and the regret and senseless verdicts."""
    groups = defaultdict(list)  # prefix -> [(table, call)]
    for t in board["tables"]:
        calls = [c for c, _ in t["calls"]]
        for i, c in enumerate(calls):
            if seat_of(t, i) == "S":
                groups[tuple(calls[:i])].append((t, c, i))
    mp_event = board["scoring"] == "MP"
    out = []
    for prefix, members in groups.items():
        n = len(members)
        by_call = defaultdict(list)
        for t, c, _ in members:
            by_call[c].append(t)
        if len(by_call) < 2:
            # unanimous: nothing to compare, but it keeps tables on the path
            for t, c, i in members:
                out.append({"table": t, "index": i, "prefix": prefix, "call": c,
                            "n": n, "unanimous": True, "plural": True})
            continue
        stats = {}
        for c, ts in by_call.items():
            stats[c] = {"n": len(ts), "imp": mean(t["imp_dd"] for t in ts),
                        "mp": mean(t["mp_dd"] for t in ts),
                        "ns": mean(t["ns_dd"] for t in ts)}
        top = max(s["n"] for s in stats.values())
        plural = sorted(c for c, s in stats.items() if s["n"] == top)

        def supported(c):
            k = stats[c]["n"]
            return k >= args.min_support or (k >= 2 and k >= args.min_share * n)

        key = (lambda c: stats[c]["mp"]) if mp_event else (lambda c: stats[c]["imp"])
        cons = max(plural, key=key)
        for t, c, i in members:
            alts = [a for a in stats if a != c and supported(a)]
            best = max(alts, key=key) if alts else None
            d = {"table": t, "index": i, "prefix": prefix, "call": c, "n": n,
                 "unanimous": False, "plural": c in plural, "consensus": cons,
                 "field": {k: dict(v) for k, v in stats.items()}}
            if best is not None:
                gain = pair_imps(by_call[best], by_call[c])
                gain_mp = stats[best]["mp"] - stats[c]["mp"]
                better = gain_mp > 0 if mp_event else gain > 0
                d["best_alt"] = best
                d["regret_imps"] = max(0.0, gain) if better else 0.0
                d["regret_mp"] = max(0.0, gain_mp) if better else 0.0
                k_alt = stats[best]["n"]
                d["regret_shrunk"] = d["regret_imps"] * k_alt / (k_alt + args.shrink)
            else:
                d["best_alt"], d["regret_imps"], d["regret_mp"] = None, 0.0, 0.0
                d["regret_shrunk"] = 0.0
            if c != cons:
                d["vs_cons_imps"] = pair_imps(by_call[cons], by_call[c])
                d["vs_cons_mp"] = stats[cons]["mp"] - stats[c]["mp"]
                d["own_cost_imps"] = pair_imps(by_call[cons], [t])
                d["own_cost_mp"] = stats[cons]["mp"] - t["mp_dd"]
            else:
                d["vs_cons_imps"] = d["vs_cons_mp"] = 0.0
                d["own_cost_imps"] = d["own_cost_mp"] = 0.0
            # senseless (a) + (b)
            k = stats[c]["n"]
            rare = (k <= 2 and k <= args.sl_rare * n) or k < 0.05 * n
            cons_ok = (c != cons and stats[cons]["n"] >= 3
                       and stats[cons]["n"] >= args.sl_cons * n)
            if mp_event:
                costly = (t["mp_dd"] is not None and t["mp_dd"] <= args.sl_mp
                          and d["own_cost_mp"] >= args.sl_mp_gap)
            else:
                costly = d["own_cost_imps"] >= args.sl_imps
            d["senseless"] = bool(n >= args.sl_group and rare and cons_ok and costly)
            out.append(d)
    # mark each table's counted decisions: up to its first off-plurality call
    by_table = defaultdict(list)
    for d in out:
        by_table[id(d["table"])].append(d)
    for ds in by_table.values():
        ds.sort(key=lambda d: d["index"])
        left = False
        for d in ds:
            d["counted"] = not left
            if not d["plural"]:
                d["first_diff"] = not left
                left = True
            else:
                d["first_diff"] = False
    return out


# ---------------------------------------------------------------- engine

def engine_id(rbb):
    v = subprocess.run([rbb, "--version"], capture_output=True, text=True).stdout.strip()
    st = os.stat(rbb)
    return hashlib.sha1(f"{v} {st.st_mtime} {st.st_size}".encode()).hexdigest()[:12], v


class Cache:
    def __init__(self, path):
        self.path, self.data = path, {}
        if path and os.path.exists(path):
            with open(path) as f:
                for line in f:
                    try:
                        r = json.loads(line)
                        self.data[r["k"]] = r["v"]
                    except (ValueError, KeyError):
                        pass
        self.new = {}

    def get(self, k):
        return self.data.get(k)

    def put(self, k, v):
        self.data[k] = v
        self.new[k] = v

    def save(self):
        if not self.path or not self.new:
            return
        os.makedirs(os.path.dirname(self.path), exist_ok=True)
        with open(self.path, "a") as f:
            for k, v in self.new.items():
                f.write(json.dumps({"k": k, "v": v}) + "\n")
        self.new = {}


def rule_str(r):
    return f"{r['file']}:{r['line']}" if r else None


def reduce_explain(rows):
    out = []
    for r in rows:
        s = r["step"]
        k = r["seats"][2]
        out.append({"call": br.call_name(s["call"]), "rule": rule_str(s["rule"]),
                    "module": (s["rule"] or {}).get("module"),
                    "explanation": s.get("explanation"),
                    "south": {"hcp": k["hcp"], "len": k["len"]},
                    "forcing": bool(r["flags"].get("forcing") or r["flags"].get("game_force")),
                    "ns_forcing": r["sides"][0].get("forcing"),
                    "ns_forcing_by": r["sides"][0].get("forcing_by")})
    return out


def explain_table(t, scoring, args):
    calls = " ".join(c for c, _ in t["calls"])
    cmd = [args.rbb, "explain-auction", "-a", calls, "-d", t["first"], "-v", br.vul_arg(t["vul"]),
           "-s", scoring, "-c", args.card, "--deal", t["deal"], "--json"]
    p = subprocess.run(cmd, capture_output=True, text=True, cwd=ROOT)
    if p.returncode != 0:
        return {"error": p.stderr.strip()[:300]}
    return {"rows": reduce_explain(json.loads(p.stdout))}


def run_engine(rusty, args):
    """Today's call at every Rusty decision and the explain rows of every
    Rusty table, cached per binary."""
    eid, version = engine_id(args.rbb)
    card_h = hashlib.sha1(open(args.card, "rb").read()).hexdigest()[:8]
    cache = Cache(None if args.no_cache else
                  os.path.join(args.cache_dir, f"engine-{eid}-{card_h}.jsonl"))
    # call --batch
    want = []
    for b, t, ds in rusty:
        calls = [c for c, _ in t["calls"]]
        for d in ds:
            q = {"hand": br.sorted_hand(t["hands"]["S"]), "auction": " ".join(calls[:d["index"]]),
                 "dealer": t["first"], "vul": br.vul_arg(t["vul"]), "scoring": b["scoring"]}
            k = "call " + json.dumps(q, sort_keys=True)
            d["_ck"] = k
            if cache.get(k) is None:
                want.append((k, q))
    if want:
        print(f"rbb call --batch: {len(want)} positions", file=sys.stderr)
        lines = "\n".join(json.dumps(dict(q, id=str(i))) for i, (_, q) in enumerate(want))
        p = subprocess.run([args.rbb, "call", "--batch", "-c", args.card], input=lines,
                           capture_output=True, text=True, cwd=ROOT)
        got = {}
        for line in p.stdout.splitlines():
            if not line.strip():
                continue
            r = json.loads(line)
            got[r.get("id")] = r
        for i, (k, _) in enumerate(want):
            r = got.get(str(i))
            if r is None or "call" not in r:
                cache.put(k, {"error": (r or {}).get("error", "no answer")})
            else:
                cache.put(k, {"call": br.call_name(r["call"]), "rule": rule_str(r.get("rule")),
                              "module": (r.get("rule") or {}).get("module"),
                              "explanation": r.get("explanation")})
        cache.save()
    # explain-auction, one per table
    todo = []
    for b, t, _ in rusty:
        k = "explain " + json.dumps([t["deal"], t["vul"], t["first"], b["scoring"],
                                     [c for c, _ in t["calls"]]])
        t["_ek"] = k
        if cache.get(k) is None:
            todo.append((k, t, b["scoring"]))
    if todo:
        print(f"rbb explain-auction: {len(todo)} tables on {args.jobs} threads", file=sys.stderr)
        with ThreadPoolExecutor(args.jobs) as ex:
            for n, ((k, _, _), res) in enumerate(zip(todo, ex.map(
                    lambda x: explain_table(x[1], x[2], args), todo))):
                cache.put(k, res)
                if n % 200 == 199:
                    cache.save()
                    print(f"  {n + 1}/{len(todo)}", file=sys.stderr)
        cache.save()
    for b, t, ds in rusty:
        ex = cache.get(t["_ek"]) or {}
        rows = ex.get("rows")
        t["explain_error"] = ex.get("error")
        for d in ds:
            d["today"] = cache.get(d.pop("_ck"))
            d["played_read"] = None
            d["own_flags"] = []
            if rows and d["index"] < len(rows):
                r = rows[d["index"]]
                d["played_read"] = {"rule": r["rule"], "module": r["module"],
                                    "explanation": r["explanation"]}
                d["own_flags"] = own_flags(t, rows, d["index"])
    return version


def south_contradiction(k, hand):
    hcp, lens = br.hand_shape(hand)
    bad = []
    if hcp < k["hcp"]["lo"] or hcp > k["hcp"]["hi"]:
        bad.append(f"{hcp} HCP, read as {k['hcp']['lo']}-{k['hcp']['hi']}")
    for j, s in enumerate("CDHS"):
        r = k["len"][j]
        if lens[j] < r["lo"] or lens[j] > r["hi"]:
            rng = f"{r['lo']}+" if r["hi"] >= 13 else f"{r['lo']}-{r['hi']}"
            bad.append(f"{lens[j]} {br.SUIT_SYMBOL[s]}, read as {rng}")
    return bad


def own_flags(t, rows, i):
    """Rusty's call at row i against its own reading."""
    flags = []
    r = rows[i]
    hand = t["hands"]["S"]
    if r["rule"] is None:
        flags.append(("no-rule", f"no rule reads {r['call']}"))
    now = set(south_contradiction(r["south"], hand))
    before = set()
    for j in range(i - 1, -1, -1):
        if seat_of(t, j) == "S":
            before = set(south_contradiction(rows[j]["south"], hand))
            break
    new = sorted(now - before)
    if new:
        flags.append(("contradicts", f"{r['call']} read as \"{r['explanation']}\": the hand has "
                      + "; ".join(new)))
    if r["call"] == "Pass" and i >= 2:
        prev = rows[i - 1]
        nrow = rows[i - 2]
        calls = [x["call"] for x in rows]
        if prev["call"] == "Pass" and nrow["forcing"] and seat_of(t, i - 2) == "N":
            flags.append(("forcing-passed", f"passed partner's {nrow['call']} "
                          f"(\"{nrow['explanation']}\"), read as forcing"))
        elif prev["call"] == "Pass" and prev["ns_forcing"] == "game":
            last = next((c for c in reversed(calls[:i]) if c[0].isdigit()), None)
            if last:
                who = seat_of(t, max(j for j in range(i) if calls[j] == last))
                lv, st = int(last[0]), ("N" if last.endswith("NT") else last[1])
                if who in "NS" and lv < br.GAME[st]:
                    flags.append(("forcing-passed", f"passed {last} below game in a game force"))
    return flags


# --------------------------------------------------------------- summary

def wilson(k, n, z=1.96):
    if n == 0:
        return (0.0, 0.0)
    p = k / n
    den = 1 + z * z / n
    c = (p + z * z / (2 * n)) / den
    h = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / den
    return (max(0.0, c - h), min(1.0, c + h))


def entrant_rates(boards, decisions, min_boards):
    """Field-test senseless calls (the same test for everyone) per 100
    boards; Rusty's extra own-meaning ones in a column of their own."""
    played = defaultdict(lambda: [0, 0, 0])  # name -> [normal, strong, recent] boards
    for b in boards:
        for t in b["tables"]:
            played[t["south"]][1 if b["strong"] else 0] += 1
            played[t["south"]][2] += b["weight"] == 1.0
    sl = defaultdict(lambda: [0, 0, 0])
    own = Counter()
    reg = defaultdict(float)
    for d in decisions:
        name = d["table"]["south"]
        if d.get("senseless"):
            sl[name][1 if d["board"]["strong"] else 0] += 1
            sl[name][2] += d["board"]["weight"] == 1.0
        elif d.get("senseless_own"):
            own[name] += 1
        if d["counted"]:
            reg[name] += d.get("regret_imps", 0.0)
    rows = []
    for name, (nn, ns, nr) in played.items():
        n = nn + ns
        if n < min_boards:
            continue
        k = sl[name][0] + sl[name][1]
        lo, hi = wilson(k, n)
        rows.append({"entrant": name, "boards": n, "senseless": k,
                     "per100": 100 * k / n, "ci": [100 * lo, 100 * hi],
                     "normal_per100": 100 * sl[name][0] / nn if nn else None,
                     "strong_per100": 100 * sl[name][1] / ns if ns else None,
                     "recent_boards": nr,
                     "recent_per100": 100 * sl[name][2] / nr if nr else None,
                     "own_meaning_extra": own[name],
                     "regret_per_board": reg[name] / n})
    rows.sort(key=lambda r: r["per100"])
    return rows


def rule_queue(rusty_decisions):
    q = defaultdict(lambda: {"decisions": 0, "boards": set(), "regret": 0.0, "weighted": 0.0,
                             "vs_cons": 0.0, "with_regret": 0, "example": None, "changed": 0})
    for d in rusty_decisions:
        if not d["counted"] or d["unanimous"]:
            continue
        today = d.get("today") or {}
        same = today.get("call") == d["call"]
        src = today if same else (d.get("played_read") or {})
        key = (src.get("rule") or "(no rule)", src.get("explanation") or "", not same)
        e = q[key]
        b = d["board"]
        e["decisions"] += 1
        e["boards"].add((b["event"], b["date"], b["board"]))
        r = d.get("regret_imps", 0.0)
        rs = d.get("regret_shrunk", 0.0)
        e["regret"] += r
        e["shrunk"] = e.get("shrunk", 0.0) + rs
        e["weighted"] += rs * b["weight"]
        e["vs_cons"] += d.get("vs_cons_imps", 0.0)
        e["changed"] += 0 if same else 1
        if r > 0:
            e["with_regret"] += 1
            if e["example"] is None or rs > e["example"]["regret_shrunk"]:
                e["example"] = d
    rows = []
    for (rule, expl, changed), e in q.items():
        rows.append({"rule": rule, "meaning": expl, "changed_today": changed,
                     "decisions": e["decisions"], "boards": len(e["boards"]),
                     "with_regret": e["with_regret"], "regret": e["regret"],
                     "shrunk": e.get("shrunk", 0.0),
                     "weighted": e["weighted"], "vs_cons": e["vs_cons"],
                     "example": e["example"]})
    rows.sort(key=lambda r: -r["weighted"])
    return rows


# ---------------------------------------------------------------- render

def where(d):
    b = d["board"]
    kind = ("IMP" if b["scoring"] == "IMP" else "MP") + ("-strong" if b["strong"] else "")
    return f"{b['date'].replace('.', '-')} {kind} b{b['board']}"


def fmt_field(d, mp):
    parts = []
    for c, s in sorted(d["field"].items(), key=lambda x: -x[1]["n"]):
        v = f"{s['mp']:.0f}%" if mp else f"{s['imp']:+.1f}"
        mark = "*" if c == d["call"] else ""
        parts.append(f"{c}{mark} {s['n']} ({v})")
    return ", ".join(parts)


def fmt_prefix(d):
    t = d["table"]
    p = list(d["prefix"])
    return " ".join(p) if p else "(South deals)"


def fmt_cost(d):
    if d["board"]["scoring"] == "MP":
        return f"{d['table']['mp_dd']:.0f}% vs {d['own_cost_mp']:+.0f}"
    return f"{d['own_cost_imps']:.1f} IMPs"


def example_line(d, md=False):
    t = d["table"]
    mp = d["board"]["scoring"] == "MP"
    cons = d.get("consensus")
    s = (f"{where(d)} {t['south']}: dealer {t['first']}, {fmt_prefix(d)} -> **{d['call']}**"
         if md else f"{where(d)} {t['south']}: dealer {t['first']}, {fmt_prefix(d)} -> {d['call']}")
    s += (f" with {br.sorted_hand(t['hands']['S'])}; field {fmt_field(d, mp)}; consensus {cons}; "
          f"cost {fmt_cost(d)}; ended {br.fmt_contract(t['contract'], t['dd_tricks'])} (DD)")
    return s


def render_text(rep, args):
    out = []
    out.append(f"Brill regret: {rep['n_boards']} boards, {rep['n_tables']} tables, "
               f"{rep['n_decisions']} South decisions ({rep['n_split']} with more than one call), "
               f"engine {rep['engine']}")
    out.append("")
    out.append("Senseless calls per entrant (>= %d boards), per 100 boards [95%% CI], normal / strongest, "
               "since 11-10, regret per board (IMPs, counted decisions), + own-meaning only" % args.min_boards)
    for r in rep["rates"]:
        out.append(f"  {r['entrant']:<16} {r['boards']:5d}  {r['senseless']:4d}  {r['per100']:5.2f} "
                   f"[{r['ci'][0]:.2f}-{r['ci'][1]:.2f}]  "
                   f"{r['normal_per100'] or 0:5.2f} / {r['strong_per100'] or 0:5.2f}  "
                   f"{r['recent_per100'] or 0:5.2f}  {r['regret_per_board']:.2f}"
                   + (f"  +{r['own_meaning_extra']}" if r["own_meaning_extra"] else ""))
    out.append("")
    out.append("Rusty's regret by rule (top %d by recency-weighted shrunk regret; raw IMPs; "
               "decisions)" % args.top)
    for r in rep["rules"][:args.top]:
        ch = " (changed today)" if r["changed_today"] else ""
        out.append(f"  {r['weighted']:6.1f} w  {r['regret']:6.1f} IMPs  {r['decisions']:4d} dec "
                   f"{r['with_regret']:3d} w/regret  vs-cons {r['vs_cons']:+6.1f}  {r['rule']} "
                   f"\"{r['meaning']}\"{ch}")
        if r["example"]:
            out.append("      e.g. " + example_line(r["example"]))
    out.append("")
    out.append("Rusty's senseless calls, worst first")
    for d in rep["rusty_senseless"][:args.top]:
        out.append("  " + example_line(d) + (" [" + "; ".join(m for _, m in d.get("own_flags", []))
                                             + "]" if d.get("own_flags") else ""))
    out.append("")
    out.append("Other entrants' senseless calls (sample)")
    for d in rep["other_senseless"][:15]:
        out.append("  " + example_line(d))
    return "\n".join(out)


def render_md(rep, args):
    o = []
    o.append("# Brill dailies: regret per decision and senseless calls (2026-11-28)")
    o.append("")
    o.append(f"{rep['n_boards']} boards ({rep['first']} .. {rep['last']}, 4 events a day), "
             f"{rep['n_tables']} tables, {rep['n_decisions']} South decisions of which "
             f"{rep['n_split']} had more than one call at the table's auction. "
             f"Engine for the rule map: {rep['engine']}, card `cards/json/Brill.json`, compiled-in "
             "rules. Produced by `probes/tools/brill_regret.py`; rules and engine untouched.")
    o.append("")
    o.append("## Method")
    o.append("")
    o.append(__doc__.split("\n\n", 3)[3].split("Standard library only")[0].strip())
    o.append("")
    o.append(f"Thresholds: support >= {args.min_support} tables or >= {args.min_share:.0%} "
             f"(and 2); senseless: group >= {args.sl_group}, made by <= 1 other table "
             f"(<= {args.sl_rare:.1%} of the group) or < 5%, consensus >= 3 tables and "
             f"{args.sl_cons:.0%}, cost >= {args.sl_imps} IMPs (IMP events) or "
             f"MP% <= {args.sl_mp} with the consensus >= {args.sl_mp_gap} points better (MP "
             f"events); Rusty's own-meaning flags count when they cost >= {args.sl_own_imps} IMPs "
             "against consensus.")
    o.append("")
    o.append("## Senseless calls by entrant")
    o.append("")
    o.append(f"Entrants with at least {args.min_boards} boards; per 100 boards played, 95% Wilson "
             "interval; *regret/bd* is the mean regret per board over counted decisions (IMPs at "
             "DD, MP events on the IMP scale), the same yardstick for everyone.")
    o.append("")
    o.append("| entrant | boards | senseless | per 100 | 95% CI | normal | strongest | since 11-10 | regret/bd |")
    o.append("|---|---|---|---|---|---|---|---|---|")
    for r in rep["rates"]:
        name = f"**{r['entrant']}**" if r["entrant"] == args.us else r["entrant"]
        o.append(f"| {name} | {r['boards']} | {r['senseless']} | {r['per100']:.2f} | "
                 f"{r['ci'][0]:.2f}-{r['ci'][1]:.2f} | {r['normal_per100'] or 0:.2f} | "
                 f"{r['strong_per100'] or 0:.2f} | {r['recent_per100'] or 0:.2f} | "
                 f"{r['regret_per_board']:.2f} |")
    o.append("")
    extra = sum(r["own_meaning_extra"] for r in rep["rates"] if r["entrant"] == args.us)
    o.append(f"The table uses the field test only, the same for every entrant. Rusty's own-meaning "
             f"test adds {extra} more costly calls the field test missed (listed below with the "
             f"rest). Rusty's own-meaning flags at all decisions, costly or not: "
             f"{rep['rusty_flag_counts']}.")
    o.append("")
    o.append(f"## Rusty's regret by rule (top {args.top})")
    o.append("")
    o.append("Counted decisions only, groups with more than one call. *w* = recency-weighted "
             f"shrunk regret (each decision's regret x k/(k+{args.shrink:g}), k the tables that "
             "made the better call: a 2-table alternative counts 40%, a 12-table one 80%), the "
             "ranking; *IMPs* = raw regret, unweighted; *vs cons* = signed IMPs of the plurality "
             "call over ours (negative: ours did better than the crowd). *changed* = today's "
             "engine bids something else here, so the row is keyed by the played call's reading "
             "rule.")
    o.append("")
    o.append("| # | w | IMPs | decisions | w/ regret | vs cons | rule | meaning | today | example |")
    o.append("|---|---|---|---|---|---|---|---|---|---|")
    for i, r in enumerate(rep["rules"][:args.top]):
        ex = r["example"]
        exs = (f"{where(ex)}: {fmt_prefix(ex)} -> {ex['call']} ({br.sorted_hand(ex['table']['hands']['S'])}); "
               f"{ex['best_alt']} ({ex['field'][ex['best_alt']]['n']} tables) "
               f"+{ex['regret_imps']:.1f}") if ex else "-"
        o.append(f"| {i + 1} | {r['weighted']:.1f} | {r['regret']:.1f} | {r['decisions']} | "
                 f"{r['with_regret']} | {r['vs_cons']:+.1f} | `{r['rule']}` | {r['meaning']} | "
                 f"{'changed' if r['changed_today'] else 'same'} | {exs} |")
    o.append("")
    o.append("## Rusty's senseless calls, worst first")
    o.append("")
    for d in rep["rusty_senseless"][:args.top]:
        fl = "; ".join(m for _, m in d.get("own_flags", []))
        today = d.get("today") or {}
        tl = "" if today.get("call") == d["call"] else f" Today: {today.get('call')} ({today.get('explanation')})."
        o.append("- " + example_line(d, md=True) + (f". Engine: {fl}." if fl else ".") + tl)
    o.append("")
    o.append("## Other entrants' senseless calls (sanity check)")
    o.append("")
    for d in rep["other_senseless"][:15]:
        o.append("- " + example_line(d, md=True) + ".")
    o.append("")
    o.append("## Caveats")
    o.append("")
    o.append(CAVEATS)
    return "\n".join(o) + "\n"


CAVEATS = """\
- **Double dummy, not the table.** Every contract is scored at DD; a call that wins at the
  table on a lead problem loses here, and the reverse.
- **Follow-ups ride along.** An alternative's mean includes how its entrants (and the
  robots' answers) continued. A call can carry regret because the field's followers of
  the other call bid well afterwards, not because the call itself was wrong.
- **Max of noisy means.** Regret is the best supported alternative minus ours, floored at 0,
  so noise alone gives every rule some regret; the signed *vs cons* column has no such
  bias. Read the queue for rules whose regret is large relative to their decisions and
  where *vs cons* agrees.
- **The field is mixed.** About 20 tables a board, robots and some humans; a "consensus"
  of robots that share a design (BBA, BBAZBridge, BridgeBaron...) is not independent.
- **Today's rule is a proxy** for the rule that bid the call at the time: the seat service
  ran older engines (v0.15.3 from 2026-11-10). Where today's call differs, the row is the
  played call's reading today, which may not be the rule that bid it then.
- **Brill's answers can differ** at the same auction (the tables are grouped by the exact
  auction, so that only splits groups)."""


# ------------------------------------------------------------------ main

def jsonable(d):
    t = d["table"]
    b = d["board"]
    out = {k: v for k, v in d.items() if k not in ("table", "board")}
    out["prefix"] = list(d["prefix"])
    out.update({"event": b["event"], "date": b["date"], "board_no": b["board"],
                "scoring": b["scoring"], "strong": b["strong"], "entrant": t["south"],
                "hand": br.sorted_hand(t["hands"]["S"]), "dealer": t["first"], "vul": t["vul"],
                "auction": [c for c, _ in t["calls"]],
                "contract": br.fmt_contract(t["contract"], t["dd_tricks"]),
                "ns_dd": t["ns_dd"], "mp_dd": t["mp_dd"], "imp_dd": t["imp_dd"]})
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0],
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("pbn", nargs="*", help="field PBN files (default .rbb-cache/brill/*/*-field.pbn)")
    ap.add_argument("--us", default="Rusty")
    ap.add_argument("--rbb", default=br.RBB)
    ap.add_argument("--card", default=os.path.join(ROOT, "cards", "json", "Brill.json"))
    ap.add_argument("--dd-cache", default=os.path.join(ROOT, ".rbb-cache", "dd.jsonl"))
    ap.add_argument("--cache-dir", default=os.path.join(ROOT, ".rbb-cache", "brill-regret"))
    ap.add_argument("--no-cache", action="store_true")
    ap.add_argument("--no-engine", action="store_true", help="skip the rule map and own-meaning flags")
    ap.add_argument("--jobs", type=int, default=int(os.environ.get("RBB_CPUS", "4")))
    ap.add_argument("--all-decisions", action="store_true",
                    help="count every decision, not only up to the first off-plurality call")
    ap.add_argument("--min-support", type=int, default=3)
    ap.add_argument("--min-share", type=float, default=0.10)
    ap.add_argument("--shrink", type=float, default=3.0,
                    help="the rule queue ranks by regret x k/(k+SHRINK), k the alternative's tables")
    ap.add_argument("--sl-group", type=int, default=8)
    ap.add_argument("--sl-rare", type=float, default=0.125,
                    help="a call made by at most 2 tables is rare when that is at most this share")
    ap.add_argument("--sl-cons", type=float, default=0.4, help="the consensus call's minimum share")
    ap.add_argument("--sl-imps", type=float, default=5.0)
    ap.add_argument("--sl-mp", type=float, default=25.0)
    ap.add_argument("--sl-mp-gap", type=float, default=30.0)
    ap.add_argument("--sl-own-imps", type=float, default=3.0)
    ap.add_argument("--min-boards", type=int, default=300)
    ap.add_argument("--top", type=int, default=30)
    ap.add_argument("--json", help="write the analysis here")
    ap.add_argument("--md", help="write the markdown report here")
    args = ap.parse_args()
    paths = args.pbn or sorted(glob.glob(os.path.join(ROOT, ".rbb-cache", "brill", "*", "*-field.pbn")))
    if not paths:
        ap.error("no field PBN files")
    boards, warnings = load(paths, args.us, args.rbb, args.dd_cache)
    decisions = []
    for b in boards:
        for d in decisions_of(b, args):
            d["board"] = b
            if args.all_decisions:
                d["counted"] = True
            decisions.append(d)
    rusty = defaultdict(list)
    for d in decisions:
        if d["table"]["ours"]:
            rusty[id(d["table"])].append(d)
    rusty_list = []
    for ds in rusty.values():
        ds.sort(key=lambda d: d["index"])
        rusty_list.append((ds[0]["board"], ds[0]["table"], ds))
    version = "not asked"
    if not args.no_engine:
        version = run_engine(rusty_list, args)
    for d in decisions:
        d["senseless_any"] = d.get("senseless", False)
        own = [f for f in d.get("own_flags", []) if f[0] in ("contradicts", "forcing-passed")]
        if (own and not d["unanimous"] and d["n"] >= 3
                and d.get("own_cost_imps", 0.0) >= args.sl_own_imps):
            d["senseless_own"] = True
            d["senseless_any"] = True
    cost_key = lambda d: -(d.get("own_cost_imps") or 0.0)  # noqa: E731
    rusty_dec = [d for d in decisions if d["table"]["ours"]]
    flag_counts = Counter(f[0] for d in rusty_dec for f in d.get("own_flags", []))
    rep = {
        "engine": version,
        "first": boards[0]["date"].replace(".", "-"), "last": boards[-1]["date"].replace(".", "-"),
        "n_boards": len(boards), "n_tables": sum(len(b["tables"]) for b in boards),
        "n_decisions": len(decisions), "n_split": sum(1 for d in decisions if not d["unanimous"]),
        "rates": entrant_rates(boards, decisions, args.min_boards),
        "rules": rule_queue(rusty_dec),
        "rusty_senseless": sorted([d for d in rusty_dec if d["senseless_any"]], key=cost_key),
        "other_senseless": sorted([d for d in decisions if d.get("senseless") and not d["table"]["ours"]
                                   and d["table"]["south"] in ("BBA", "BEN", "WBridge5", "Brill",
                                                               "BridgeBaron", "Lia", "BRL")],
                                  key=cost_key),
        "rusty_flag_counts": dict(flag_counts),
        "warnings": warnings,
    }
    print(render_text(rep, args))
    if args.md:
        with open(args.md, "w") as f:
            f.write(render_md(rep, args))
        print(f"wrote {args.md}", file=sys.stderr)
    if args.json:
        out = dict(rep)
        out["rules"] = [dict(r, example=jsonable(r["example"]) if r["example"] else None)
                        for r in rep["rules"]]
        out["rusty_senseless"] = [jsonable(d) for d in rep["rusty_senseless"]]
        out["other_senseless"] = [jsonable(d) for d in rep["other_senseless"]]
        out["decisions"] = [jsonable(d) for d in decisions if not d["unanimous"]]
        with open(args.json, "w") as f:
            json.dump(out, f, ensure_ascii=False, default=str)
        print(f"wrote {args.json}", file=sys.stderr)


if __name__ == "__main__":
    main()
