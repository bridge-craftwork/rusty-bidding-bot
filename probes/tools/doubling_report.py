#!/usr/bin/env python3
"""Tables for docs/reviews/2026-11-28-doubling.md from doubling_study.py's files.

    probes/tools/doubling_report.py brill PREFIX [--json OUT]
    probes/tools/doubling_report.py selfplay PREFIX [--json OUT]
    probes/tools/doubling_report.py defenders NAME=PREFIX... [--json OUT]

PREFIX is doubling_study.py's `--out` (PREFIX.tables.jsonl, .pos.jsonl,
and .know.jsonl after `know`).

- brill: (1) the chances (final E-W contract down at DD, each defender's
  last chance) by band and seat, (2) what the field and Rusty did at the
  same South positions and which features separate good doubles from bad,
  (3) the frontier: simple rules applied to South's decisions, rescored
  against the board's field at DD (IMP events: cross-IMPs; MP events:
  MP%), with each entrant's own doubles valued the same way.
- selfplay: the same chances and frontier on Rusty self-play (static
  rescore, IMPs to the defenders).
- defenders: how often each source's defenders double a contract that
  goes down at DD, by band, vulnerability, undertricks and par.

Rescoring: a South double the table did not make is taken from a table
of the same board that doubled at the same auction (the Brill robots are
deterministic, so its continuation is what would have happened: runs and
redoubles included) where there is one, else static (doubled, no run);
likewise a pass in place of a double. `realised` counts the first kind.
"""
import argparse
import collections
import json
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import brill_report as br  # noqa: E402
import doubling_study as ds  # noqa: E402

BANDS = ("part 1-2", "part 3+", "game", "slam")


def load(prefix, know=True):
    tables = [json.loads(x) for x in open(prefix + ".tables.jsonl")]
    pos = [json.loads(x) for x in open(prefix + ".pos.jsonl")]
    kn = {}
    if know and os.path.exists(prefix + ".know.jsonl"):
        for x in open(prefix + ".know.jsonl"):
            r = json.loads(x)
            kn[r["id"]] = r
    for p in pos:
        p["contract"] = tuple(p["contract"])
        p["f"] = ds.features(p, kn.get(p["q"]))
        k = kn.get(p["q"]) or {}
        p["today"] = k.get("rusty_call")
        p["today_rule"] = k.get("rusty_rule")
        p["today_expl"] = k.get("rusty_expl")
    for t in tables:
        if t["contract"]:
            t["contract"] = tuple(t["contract"])
    return tables, pos


def down(c, tricks):
    return tricks < c[0] + 6


def undertricks(c, tricks):
    return c[0] + 6 - tricks


def def_gain(t_or_p, vul):
    """IMPs to the defenders of doubling the final contract (undoubled -> X), static."""
    lv, s, _, decl = t_or_p["contract"]
    u = br.ns_score((lv, s, 0, decl), t_or_p["ddtricks"], vul)
    x = br.ns_score((lv, s, 1, decl), t_or_p["ddtricks"], vul)
    g = br.imps(x - u)
    return -g if decl in "NS" else g


def fmt(x, d=2):
    return "-" if x is None else f"{x:+.{d}f}"


def table(rows, head):
    out = ["| " + " | ".join(head) + " |", "|" + "---|" * len(head)]
    for r in rows:
        out.append("| " + " | ".join(str(x) for x in r) + " |")
    return "\n".join(out)


def bin_est(e):
    if e is None:
        return "?"
    lo = int(math.floor(e / 2.0) * 2)
    lo = max(14, min(lo, 28))
    return f"{lo}-{lo + 1}" if 14 < lo < 28 else ("<16" if lo <= 14 else "28+")


def est_order(k):
    return -1 if k == "<16" else (99 if k == "28+" else (100 if k == "?" else int(k.split("-")[0])))


# ------------------------------------------------------------- Q1: chances

def chances(tables, pos, def_side=None, label=""):
    """Contracts down at DD, by band: share doubled by the defenders, by whom,
    and what the double is worth statically."""
    out = []
    by = collections.defaultdict(collections.Counter)
    for t in tables:
        c = t["contract"]
        if not c:
            continue
        dside = "EW" if c[3] in "NS" else "NS"
        if def_side and dside != def_side:
            continue
        b = ds.band(c[0], c[1])
        dn = down(c, t["ddtricks"])
        for key in ("all", b):
            k = by[key]
            k["contracts"] += 1
            if dn:
                k["down"] += 1
                k["down_x"] += c[2] >= 1
                if c[2] == 0:
                    k["undoubled_value"] += def_gain(t, t["vul"])
            else:
                k["made_x"] += c[2] >= 1
    rows = []
    for key in ("all",) + BANDS:
        k = by[key]
        if not k["contracts"]:
            continue
        und = k["down"] - k["down_x"]
        rows.append([key, k["contracts"], k["down"], pct(k["down"], k["contracts"]), pct(k["down_x"], k["down"]),
                     k["made_x"], f"{k['undoubled_value'] / und:.2f}" if und else "-",
                     f"{k['undoubled_value']:.0f}"])
    return rows, by


def pct(a, b):
    return f"{100.0 * a / b:.1f}%" if b else "-"


def doubler_of(t):
    first = t["dealer"]
    who = None
    for i, c in enumerate(t["calls"]):
        s = ds.seat_at(first, i)
        if c == "X":
            who = s
        elif c not in ("Pass", "XX"):
            who = None
    return who


# ---------------------------------------------------- Brill: the field

def brill_boards(tables):
    B = collections.defaultdict(list)
    for i, t in enumerate(tables):
        t["ddns"] = br.ns_score(t["contract"], t["ddtricks"], t["vul"]) if t["contract"] else 0
        B[t["key"]].append(i)
    return B


def field_value(tables, B, ti, new_ns):
    """The change in table ti's score against its board's other tables."""
    t = tables[ti]
    others = [tables[j]["ddns"] for j in B[t["key"]] if j != ti]
    if not others:
        return 0.0
    if t["scoring"] == "IMP":
        return br.cross_imps(new_ns, others) - br.cross_imps(t["ddns"], others)
    return br.mp_percent(new_ns, others) - br.mp_percent(t["ddns"], others)


def continuation_index(tables, B):
    """(board key, auction prefix incl. the call) -> NS score of a table that
    made that call there (the first one met)."""
    cont = {}
    for key, idx in B.items():
        for j in idx:
            t = tables[j]
            for i in range(len(t["calls"])):
                k = (key, tuple(t["calls"][:i + 1]))
                cont.setdefault(k, t["ddns"])
    return cont


def alt_score(tables, cont, p, call):
    """NS score at DD if South had made `call` at position p: from a table
    that did (realised), else static."""
    t = tables[p["table"]]
    k = (t["key"], tuple(t["calls"][:p["i"]]) + (call,))
    if k in cont:
        return cont[k], True
    lv, s, dbl, decl = t["contract"]
    if call == "X":
        return br.ns_score((lv, s, 1, decl), t["ddtricks"], t["vul"]), False
    return br.ns_score((lv, s, 0, decl), t["ddtricks"], t["vul"]), False


def south_positions(pos):
    return [p for p in pos if p["seat"] == "S" and p["contract"][3] in "EW" and p["call"] in ("Pass", "X")]


def policy_value(tables, B, cont, sp, decide, entrants=None):
    """Value of a doubling policy at South's positions against never
    doubling there: per entrant {IMP: [sum, boards], MP: [...], good, bad,
    doubles, realised}."""
    acc = collections.defaultdict(lambda: collections.Counter())
    for p in sp:
        t = tables[p["table"]]
        if entrants is not None and t["entrant"] not in entrants:
            continue
        a = acc[t["entrant"]]
        want_x = decide(p)
        if not want_x:
            continue
        sx, rx = (t["ddns"], True) if p["call"] == "X" else alt_score(tables, cont, p, "X")
        sp_, rp = (t["ddns"], True) if p["call"] == "Pass" else alt_score(tables, cont, p, "Pass")
        v = field_value(tables, B, p["table"], sx) - field_value(tables, B, p["table"], sp_)
        a[t["scoring"]] += v
        a[t["scoring"] + "_sq"] += v * v
        a["doubles"] += 1
        a["realised"] += (rx and rp)
        if down(t["contract"], t["ddtricks"]):
            a["good"] += 1
        else:
            a["bad"] += 1
    return acc


def boards_per_entrant(tables):
    n = collections.defaultdict(collections.Counter)
    for t in tables:
        n[t["entrant"]][t["scoring"]] += 1
        n[t["entrant"]]["all"] += 1
    return n


# ----------------------------------------------------------- rules

def need(level, strain):
    """HCP a side needs for level+6 tricks (a crude table)."""
    return 19 + 2 * level if strain == "N" else 14 + 3 * level


def trump_bonus(f):
    if f["strain"] == "N":
        return 0.0
    return 1.5 * (f["tlen"] - 2) + 1.0 * f["top3"]


def margin(f):
    """Their shortfall in HCP for the contract, from my side's estimate."""
    return f["est"] + need(f["level"], f["strain"]) - 40


RULES = {
    "known_min >= T": lambda f, T: f["known_min"] >= T,
    "est >= T": lambda f, T: f["est"] >= T,
    "est + trumps >= T": lambda f, T: f["est"] + trump_bonus(f) >= T,
    "margin + trumps >= T": lambda f, T: margin(f) + trump_bonus(f) >= T,
    "margin + trumps >= T, 2 trumps": lambda f, T: margin(f) + trump_bonus(f) >= T and (f["strain"] == "N" or f["tlen"] >= 2),
}
SWEEP = {
    "known_min >= T": range(16, 27),
    "est >= T": range(18, 29),
    "est + trumps >= T": range(20, 31),
    "margin + trumps >= T": range(-2, 9),
    "margin + trumps >= T, 2 trumps": range(-2, 9),
    "est >= T (game, slam), T+4 (part score)": range(18, 29),
    "known_min >= T (game, slam), T+3 (part score)": range(14, 25),
    "known_min >= T (game, slam), T+3 (part), not 1 trump": range(14, 25),
}


def game(f):
    return f["band"] in ("game", "slam")


SWEEP["(not knowable) true HCP >= T (game, slam), T+3 (part)"] = range(18, 29)
RULES["(not knowable) true HCP >= T (game, slam), T+3 (part)"] = lambda f, T: f["true"] >= (T if game(f) else T + 3)
RULES["est >= T (game, slam), T+4 (part score)"] = lambda f, T: f["est"] >= (T if game(f) else T + 4)
RULES["known_min >= T (game, slam), T+3 (part score)"] = lambda f, T: f["known_min"] >= (T if game(f) else T + 3)
RULES["known_min >= T (game, slam), T+3 (part), not 1 trump"] = lambda f, T: (
    f["known_min"] >= (T if game(f) else T + 3) and (f["strain"] == "N" or f["tlen"] != 1))


def rule_fn(name, T):
    f = RULES[name]
    return lambda p: p["f"].get("est") is not None and f(p["f"], T)


def runs_line(tables, seats="NESW"):
    """How often a double of an opponents' bid at the two level or higher
    was run from (they bid again), against doubles that stood."""
    ran = stood = 0
    for t in tables:
        for s, lv in ds.runs(t):
            if s in seats:
                ran += 1
        c = t["contract"]
        if c and c[2] >= 1 and c[0] >= 2:
            d = doubler_of(t)
            if d and d in seats and ds.side(d) != ds.side(c[3]):
                stood += 1
    return (f"Doubles of their bid at the two level or higher by {seats}: {stood} stood as the final "
            f"contract, {ran} were run from ({pct(ran, ran + stood)} run).")


def showed(sp, P, who):
    """Q1: what the auction showed at the positions sp."""
    # what the auction showed at South's chances
    P(f"\n{who} positions by our side's HCP estimate (my HCP + the middle of partner's range as our "
      "engine reads the auction, clipped by the deck): all tables. *P(down)* the share that goes down; "
      "*X value* the static IMPs of a double over all positions in the bin (down and made).\n")
    rows = []
    g = collections.defaultdict(list)
    for p in sp:
        g[bin_est(p["f"].get("est"))].append(p)
    for k in sorted(g, key=est_order):
        ps = g[k]
        dn = [p for p in ps if down(p["contract"], p["ddtricks"])]
        xs = [p for p in ps if p["call"] == "X"]
        val = sum(def_gain(p, p["vul"]) for p in ps) / len(ps)
        rows.append([k, len(ps), pct(len(dn), len(ps)), f"{val:+.2f}", pct(len(xs), len(ps)),
                     pct(sum(1 for p in xs if down(p["contract"], p["ddtricks"])), len(xs))])
    P(table(rows, ["our est.", "positions", "P(down)", "X value (IMPs)", "field doubled", "of those, down"]))

    # by band x est for down chances
    P("\nThe same by band (positions / P(down) / static X value):\n")
    rows = []
    gb = collections.defaultdict(list)
    for p in sp:
        gb[(p["f"]["band"], bin_est(p["f"].get("est")))].append(p)
    keys = sorted({k for _, k in gb}, key=est_order)
    for b in BANDS:
        r = [b]
        for k in keys:
            ps = gb.get((b, k), [])
            if len(ps) < 10:
                r.append("-")
                continue
            dn = sum(down(p["contract"], p["ddtricks"]) for p in ps)
            val = sum(def_gain(p, p["vul"]) for p in ps) / len(ps)
            r.append(f"{len(ps)} / {100 * dn / len(ps):.0f}% / {val:+.1f}")
        rows.append(r)
    P(table(rows, ["band"] + keys))

    # what was known at the down chances: feature means
    P(f"\nWhat the auction showed at {who} down chances (all tables), means:\n")
    rows = []
    for b in BANDS:
        ps = [p for p in sp if p["f"]["band"] == b and down(p["contract"], p["ddtricks"]) and p["f"].get("est") is not None]
        if not ps:
            continue
        m = lambda k: sum(p["f"][k] for p in ps) / len(ps)  # noqa: E731
        rows.append([b, len(ps), f"{m('my_hcp'):.1f}", f"{m('known_min'):.1f}", f"{m('est'):.1f}",
                     f"{m('they_lo'):.1f}", f"{m('their_fit'):.1f}", f"{m('tlen'):.1f}",
                     pct(sum(p['f']['partner_bid'] for p in ps), len(ps)),
                     pct(sum(p['f']['their_suits'] >= 2 and not p['f']['their_fit_bid'] for p in ps), len(ps)),
                     f"{sum(undertricks(p['contract'], p['ddtricks']) for p in ps) / len(ps):.2f}"])
    P(table(rows, ["band", "chances", "my HCP", "known min", "est.", "their shown min", "their shown fit",
                   "my trumps", "partner bid", "they bid 2 suits, no fit", "undertricks"]))


# ------------------------------------------------------------ brill report

def brill(prefix, js):
    tables, pos = load(prefix)
    B = brill_boards(tables)
    cont = continuation_index(tables, B)
    out = []
    P = out.append
    nb = boards_per_entrant(tables)

    # Q1: chances
    rows, _ = chances(tables, pos, def_side="NS")
    P("### Q1. Their (E-W) final contracts, all tables\n")
    P(table(rows, ["band", "contracts", "down at DD", "share down", "down: doubled", "made: doubled",
                   "IMPs a double would add, per undoubled down", "total"]))
    rows, _ = chances([t for t in tables if t["entrant"] == "Rusty"], pos, def_side="NS")
    P("\nRusty's tables:\n")
    P(table(rows, ["band", "contracts", "down at DD", "share down", "down: doubled", "made: doubled",
                   "IMPs/undoubled down", "total"]))
    # per seat
    sp = south_positions(pos)
    npos = [p for p in pos if p["seat"] == "N" and p["contract"][3] in "EW" and p["call"] in ("Pass", "X")]
    c = collections.Counter()
    for p in sp + npos:
        dn = down(p["contract"], p["ddtricks"])
        c[(p["seat"], p["direct"], dn, p["call"])] += 1
    rows = []
    for seat in "SN":
        for direct in (True, False):
            d_x, d_p = c[(seat, direct, True, "X")], c[(seat, direct, True, "Pass")]
            m_x, m_p = c[(seat, direct, False, "X")], c[(seat, direct, False, "Pass")]
            rows.append([seat, "direct (after their bid)" if direct else "pass-out seat",
                         d_x + d_p, pct(d_x, d_x + d_p), m_x + m_p, pct(m_x, m_x + m_p)])
    P("\nEach defender's last chance on the final contract (all tables): positions where it goes down, "
      "share doubled; where it makes, share doubled.\n")
    P(table(rows, ["seat", "position", "down", "doubled", "makes", "doubled"]))

    showed(sp, P, "South's")
    P("\n" + runs_line(tables, "S") + " " + runs_line([t for t in tables if t["entrant"] == "Rusty"], "S")
      .replace("by S", "by Rusty from South") + " " + runs_line(tables, "N").replace("by N", "by Brill North"))

    # Q2: same positions
    P("\n### Q2. At the same South positions\n")
    grp = collections.defaultdict(list)
    for p in sp:
        grp[(p["key"], p["i"], tuple(p["calls"][:p["i"]]))].append(p)
    rows = collections.Counter()
    ex_missed, ex_bad = [], []
    for k, ps in grp.items():
        rus = [p for p in ps if p["entrant"] == "Rusty"]
        if not rus:
            continue
        r = rus[0]
        others = [p for p in ps if p["entrant"] != "Rusty"]
        if not others:
            continue
        share = sum(p["call"] == "X" for p in others) / len(others)
        sb = "0" if share == 0 else ("1-25%" if share <= .25 else ("26-50%" if share <= .5 else ">50%"))
        dn = down(r["contract"], r["ddtricks"])
        rows[(sb, dn, r["call"])] += 1
        if dn and r["call"] == "Pass" and share > .5:
            ex_missed.append((share, len(others), r))
        if not dn and r["call"] == "X" and share <= .25:
            ex_bad.append((share, len(others), r))
    rr = []
    for sb in ("0", "1-25%", "26-50%", ">50%"):
        rr.append([sb, rows[(sb, True, "X")], rows[(sb, True, "Pass")], rows[(sb, False, "X")], rows[(sb, False, "Pass")]])
    P("Rusty's South positions on the final E-W contract, by the share of the other entrants at the same "
      "auction who doubled:\n")
    P(table(rr, ["field doubled", "down: Rusty X", "down: Rusty pass", "makes: Rusty X", "makes: Rusty pass"]))
    P(f"\nRusty passed, more than half the field doubled, and it goes down: {len(ex_missed)} positions. "
      f"Rusty doubled, at most a quarter of the field did, and it makes: {len(ex_bad)}.\n")
    ex_missed.sort(key=lambda z: (-z[0], -z[1]))
    rows = []
    for share, n, r in ex_missed[:15]:
        t = tables[r["table"]]
        rows.append([t["day"], t["scoring"], " ".join(r["calls"][:r["i"]]), ds.hand_of(r["deal"], "S"),
                     f"{share:.0%} of {n}", f"{r['f'].get('est', 0):.1f}", r.get("today") or "?",
                     (r.get("today_rule") or "?") + " " + (r.get("today_expl") or "")])
    P("Missed (top 15): auction to South's call, South's hand, field share, our estimate, today's call and rule:\n")
    P(table(rows, ["day", "scoring", "auction", "South", "field X", "est.", "today", "today's rule"]))
    rows = []
    for share, n, r in ex_bad[:10]:
        t = tables[r["table"]]
        rows.append([t["day"], t["scoring"], " ".join(r["calls"][:r["i"]]), ds.hand_of(r["deal"], "S"),
                     f"{share:.0%} of {n}", f"{r['f'].get('est', 0):.1f}", r.get("today") or "?",
                     (r.get("today_rule") or "?") + " " + (r.get("today_expl") or "")])
    P("\nRusty's doubles of contracts that make where few of the field doubled:\n")
    P(table(rows, ["day", "scoring", "auction", "South", "field X", "est.", "today", "today's rule"]))

    # today's rules at the missed positions
    tr = collections.Counter()
    for share, n, r in ex_missed:
        tr[(r.get("today") or "?", (r.get("today_rule") or "?") + " " + (r.get("today_expl") or ""))] += 1
    P("\nToday's engine at those missed positions (call, rule):\n")
    P(table([[n, c, r] for (c, r), n in tr.most_common(12)], ["positions", "today", "rule"]))

    # features separating good and bad doubles (field South, Rusty, Brill North)
    def sep(ps, title):
        xs = [p for p in ps if p["call"] == "X" and p["f"].get("est") is not None]
        P(f"\n{title}: {len(xs)} doubles, {pct(sum(down(p['contract'], p['ddtricks']) for p in xs), len(xs))} go down.\n")
        rows = []
        dims = [("our est.", lambda f: bin_est(f["est"])),
                ("my trumps", lambda f: "NT" if f["strain"] == "N" else str(min(f["tlen"], 5)) + ("+" if f["tlen"] >= 5 else "")),
                ("top-3 trump honours", lambda f: "NT" if f["strain"] == "N" else str(f["top3"])),
                ("band", lambda f: f["band"]),
                ("seat", lambda f: "direct" if f["direct"] else "pass-out"),
                ("they showed a fit", lambda f: "yes" if f["their_fit_bid"] else "no"),
                ("partner bid", lambda f: "yes" if f["partner_bid"] else "no"),
                ("margin (est + need - 40)", lambda f: str(max(-4, min(6, int(math.floor(margin(f)))))))]
        for name, fn in dims:
            c = collections.defaultdict(lambda: [0, 0])
            for p in xs:
                c[fn(p["f"])][0 if down(p["contract"], p["ddtricks"]) else 1] += 1
            for v in sorted(c, key=lambda z: (est_order(z) if name == "our est." else (int(z) if z.lstrip('-').isdigit() else 50, z))):
                g_, b_ = c[v]
                rows.append([name, v, g_ + b_, pct(g_, g_ + b_)])
        P(table(rows, ["feature", "value", "doubles", "down"]))
    sep(sp, "Field South doubles")
    sep([p for p in sp if p["entrant"] == "Rusty"], "Rusty's South doubles")
    sep(npos, "Brill North doubles (the robot partner, every table)")

    # Q3: frontier
    P("\n### Q3. Frontier at South's positions\n")
    ents = [e for e, n in nb.items() if n["all"] >= 1000]
    actual = policy_value(tables, B, cont, sp, lambda p: p["call"] == "X")
    oracle_r = policy_value(tables, B, cont, sp, lambda p: down(p["contract"], p["ddtricks"]), {"Rusty"})
    rows = []

    def line(name, a, n):
        return [name, f"{100 * a['good'] / n['all']:.2f}", f"{100 * a['bad'] / n['all']:.2f}",
                f"{a['IMP'] / n['IMP']:+.3f} ±{math.sqrt(a['IMP_sq']) / n['IMP']:.3f}" if n["IMP"] else "-",
                f"{a['MP'] / n['MP']:+.2f} ±{math.sqrt(a['MP_sq']) / n['MP']:.2f}" if n["MP"] else "-",
                pct(a["realised"], a["doubles"])]
    for e in sorted(ents, key=lambda e: -(actual[e]["IMP"] / max(1, nb[e]["IMP"]))):
        rows.append(line(e + " (actual)", actual[e], nb[e]))
    rows.append(line("Rusty: double every contract that goes down (oracle)", oracle_r["Rusty"], nb["Rusty"]))
    today_r = policy_value(tables, B, cont, sp, lambda p: p.get("today") == "X", {"Rusty"})
    rows.append(line("Rusty: today's engine at the same positions", today_r["Rusty"], nb["Rusty"]))
    today_all = policy_value(tables, B, cont, sp, lambda p: p.get("today") == "X")
    tot, totn = collections.Counter(), collections.Counter()
    for e, x in today_all.items():
        tot.update(x)
        totn.update(nb[e])
    rows.append(line("today's engine at every field table's South position", tot, totn))
    P("Each regular entrant's own South doubles of the final E-W contract, valued against never doubling "
      "there (per 100 boards: good = it goes down, bad = it makes; value per board of the event's "
      "scoring, cross-IMPs or MP percentage points):\n")
    P(table(rows, ["policy", "good /100 bd", "bad /100 bd", "IMPs/bd", "MP%/bd", "realised"]))
    front = []
    for name in RULES:
        for T in SWEEP[name]:
            fn = rule_fn(name, T)
            a = policy_value(tables, B, cont, sp, fn, {"Rusty"})["Rusty"]
            allv = policy_value(tables, B, cont, sp, fn)
            tot = collections.Counter()
            totn = collections.Counter()
            for e, x in allv.items():
                tot.update(x)
                totn.update(nb[e])
            front.append({"rule": name, "T": T, "rusty": dict(a), "pooled": dict(tot), "nb_r": dict(nb["Rusty"]),
                          "nb_all": dict(totn)})
    rows = []
    for fr in front:
        a, n, t, tn = fr["rusty"], fr["nb_r"], fr["pooled"], fr["nb_all"]
        rows.append([fr["rule"].replace("T", str(fr["T"])),
                     f"{100 * a.get('good', 0) / n['all']:.2f}", f"{100 * a.get('bad', 0) / n['all']:.2f}",
                     f"{a.get('IMP', 0) / n['IMP']:+.3f} ±{math.sqrt(a.get('IMP_sq', 0)) / n['IMP']:.3f}",
                     f"{a.get('MP', 0) / n['MP']:+.2f} ±{math.sqrt(a.get('MP_sq', 0)) / n['MP']:.2f}",
                     f"{100 * t.get('good', 0) / tn['all']:.2f}", f"{100 * t.get('bad', 0) / tn['all']:.2f}",
                     f"{t.get('IMP', 0) / tn['IMP']:+.3f}", f"{t.get('MP', 0) / tn['MP']:+.2f}"])
    P("\nRules applied to South's decision at the final contract, against never doubling there. Left: "
      "on Rusty's 1,600 tables; right: on every table of the field (each entrant's South replaced by the "
      "rule at these positions only).\n")
    P(table(rows, ["rule", "good /100", "bad /100", "IMPs/bd", "MP%/bd", "field good /100", "field bad /100",
                   "field IMPs/bd", "field MP%/bd"]))
    if js:
        json.dump({"frontier": front, "actual": {e: dict(actual[e]) for e in ents},
                   "boards": {e: dict(nb[e]) for e in ents}}, open(js, "w"), indent=1)
    print("\n".join(out))


# ---------------------------------------------------------- self-play

def selfplay(prefix, js):
    tables, pos = load(prefix)
    out = []
    P = out.append
    rows, _ = chances(tables, pos)
    P(f"### Self-play: {len(tables)} deals\n")
    P(table(rows, ["band", "contracts", "down at DD", "share down", "down: doubled", "made: doubled",
                   "IMPs/undoubled down", "total"]))
    # positions of the defenders: per table, first defender then second
    by_t = collections.defaultdict(list)
    for p in pos:
        if p["call"] in ("Pass", "X"):
            by_t[p["table"]].append(p)
    showed([p for p in pos if p["call"] in ("Pass", "X")], P, "The defenders'")
    P("\n" + runs_line(tables))
    # the rules that doubled
    rc = collections.Counter()
    rg = collections.Counter()
    for p in pos:
        if p["call"] == "X":
            rc[p.get("rule")] += 1
            rg[p.get("rule")] += down(p["contract"], p["ddtricks"])
    P("\nThe rules that made the final double (self-play):\n")
    P(table([[n, pct(rg[r], n), r] for r, n in rc.most_common(15)], ["doubles", "down", "rule"]))
    # the passes at down chances with big estimates
    pc = collections.Counter()
    pv = collections.Counter()
    for p in pos:
        f = p["f"]
        if p["call"] == "Pass" and down(p["contract"], p["ddtricks"]) and f.get("est") is not None \
                and margin(f) + trump_bonus(f) >= 3:
            pc[p.get("rule")] += 1
            pv[p.get("rule")] += def_gain(p, p["vul"])
    P("\nPasses at down chances where `margin + trumps >= 3` (what a simple rule would double), by the rule "
      "that passed:\n")
    P(table([[n, f"{pv[r]:+.0f}", r] for r, n in pc.most_common(15)], ["passes", "static IMPs", "rule"]))
    # frontier: static, IMPs to defenders, against never doubling
    n = len(tables)
    rows = []
    front = []

    def evaluate(decide):
        acc = collections.Counter()
        for ti, ps in by_t.items():
            ps = sorted(ps, key=lambda p: p["i"])
            t = tables[ti]
            c = t["contract"]
            if c[2] == 2:
                continue
            if any(decide(p) for p in ps):
                acc["doubles"] += 1
                acc["good" if down(c, t["ddtricks"]) else "bad"] += 1
                acc["imps"] += def_gain(t, t["vul"])
        return acc
    act = evaluate(lambda p: p["call"] == "X")
    orc = evaluate(lambda p: down(p["contract"], p["ddtricks"]))
    rows.append(["Rusty today (actual)", f"{100 * act['good'] / n:.2f}", f"{100 * act['bad'] / n:.2f}", f"{act['imps'] / n:+.3f}"])
    rows.append(["oracle", f"{100 * orc['good'] / n:.2f}", f"{100 * orc['bad'] / n:.2f}", f"{orc['imps'] / n:+.3f}"])
    for name in RULES:
        for T in SWEEP[name]:
            fn = rule_fn(name, T)
            a = evaluate(fn)
            u = evaluate(lambda p, fn=fn: fn(p) or p["call"] == "X")
            front.append({"rule": name, "T": T, "alone": dict(a), "union": dict(u)})
            rows.append([name.replace("T", str(T)), f"{100 * a['good'] / n:.2f}", f"{100 * a['bad'] / n:.2f}",
                         f"{a['imps'] / n:+.3f}", f"{100 * u['good'] / n:.2f}", f"{100 * u['bad'] / n:.2f}",
                         f"{u['imps'] / n:+.3f}"])
    P("\nFrontier in self-play (static: the double stands, no run), IMPs to the defenders against never "
      "doubling the final contract, per board; *with today* = the rule or today's double:\n")
    P(table(rows, ["policy", "good /100", "bad /100", "IMPs/bd", "with today: good", "bad", "IMPs/bd"]))
    if js:
        json.dump({"frontier": front, "actual": dict(act), "oracle": dict(orc), "n": n}, open(js, "w"), indent=1)
    print("\n".join(out))


# ---------------------------------------------------------- defenders

def defenders(specs, js):
    """Q4: how often the defenders double a contract that goes down."""
    res = {}
    out = []
    P = out.append
    for spec in specs:
        name, _, rest = spec.partition("=")
        prefix, _, filt = rest.partition(":")
        tables = [json.loads(x) for x in open(prefix + ".tables.jsonl")]
        c = collections.defaultdict(lambda: [0, 0])
        for t in tables:
            k = t["contract"]
            if not k:
                continue
            k = tuple(k)
            fl = filt.split(",") if filt else []
            if "NS" in fl and k[3] not in "NS":
                continue
            if "EW" in fl and k[3] not in "EW":
                continue
            ent = [x[8:] for x in fl if x.startswith("entrant=")]
            if ent and t["entrant"] != ent[0]:
                continue
            if not down(k, t["ddtricks"]):
                continue
            vul = br.vulnerable(t["vul"], k[3])
            b = ds.band(k[0], k[1])
            ut = undertricks(k, t["ddtricks"])
            utk = str(min(ut, 3)) + ("+" if ut >= 3 else "")
            undoubled = br.ns_score((k[0], k[1], 0, k[3]), t["ddtricks"], t["vul"])
            mine = (lambda x: x) if k[3] in "NS" else (lambda x: -x)
            ap = br.rank(k[0], k[1]) > t["par_rank"] or mine(undoubled) > mine(t["par_ns"])
            x = k[2] >= 1
            for key in [("all",), ("band", b), ("vul", vul), ("down", utk), ("par", "above" if ap else "at/below"),
                        ("band x vul", b, vul), ("band x down", b, utk), ("band x vul x down", b, vul, utk) if ap else None,
                        ("band x par", b, "above" if ap else "at/below")]:
                if key is None:
                    continue
                c[key][0] += 1
                c[key][1] += x
        res[name] = {"|".join(map(str, k)): v for k, v in c.items()}
    names = list(res)
    keys = []
    for nm in names:
        for k in res[nm]:
            if k not in keys:
                keys.append(k)
    order = {"all": 0, "band": 1, "vul": 2, "down": 3, "par": 4, "band x vul": 5, "band x down": 6,
             "band x par": 7, "band x vul x down": 8}

    def sk(k):
        p = k.split("|")
        bo = {b: i for i, b in enumerate(BANDS)}
        return (order[p[0]],) + tuple(bo.get(x, 9) if x in bo else (0 if x in ("True", "above") else 1)
                                      if x in ("True", "False", "above", "at/below") else x for x in p[1:])
    rows = []
    for k in sorted(keys, key=sk):
        if k.startswith("band x vul x down"):
            continue
        r = [k.replace("|", " ").replace("True", "vul").replace("False", "non-vul")]
        for nm in names:
            v = res[nm].get(k)
            r.append(f"{v[1]}/{v[0]} = {100 * v[1] / v[0]:.1f}%" if v and v[0] else "-")
        rows.append(r)
    P("Contracts that go down at DD: the share the defenders doubled.\n")
    P(table(rows, ["slice"] + names))
    rows = []
    for b in BANDS:
        for vul in (False, True):
            for ut in ("1", "2", "3+"):
                k = f"band x vul x down|{b}|{vul}|{ut}"
                r = [f"{b}, {'vul' if vul else 'non-vul'}, {ut} down"]
                for nm in names:
                    v = res[nm].get(k)
                    r.append(f"{100 * v[1] / v[0]:.0f}% ({v[0]})" if v and v[0] else "-")
                rows.append(r)
    P("\nAbove par only (where the errors yardstick takes the contract as doubled), by band, declarer's vulnerability and undertricks (share doubled, and contracts):\n")
    P(table(rows, ["slice"] + names))
    if js:
        json.dump(res, open(js, "w"), indent=1)
    print("\n".join(out))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cmd", choices=["brill", "selfplay", "defenders"])
    ap.add_argument("args", nargs="+")
    ap.add_argument("--json")
    a = ap.parse_args()
    if a.cmd == "brill":
        brill(a.args[0], a.json)
    elif a.cmd == "selfplay":
        selfplay(a.args[0], a.json)
    else:
        defenders(a.args, a.json)


if __name__ == "__main__":
    main()
