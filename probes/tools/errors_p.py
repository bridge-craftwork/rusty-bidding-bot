#!/usr/bin/env python3
"""A doubling-aware errors yardstick, prototype (docs/reviews/2026-11-28-doubling.md).

    probes/tools/errors_p.py RUN.json                       # whole set, both yardsticks
    probes/tools/errors_p.py BASE.json VARIANT.json [--judge contract|doubling]
    probes/tools/errors_p.py --pairs DIR                    # every NAME.base/NAME.variant pair in DIR
    probes/tools/errors_p.py --bidpbn BID.jsonl ...         # `rbb bid-pbn --json` lines with dd

The errors yardstick (Rick, 2026-10-01; `par::table_errors`) takes a
contract that goes down undoubled and beats par that way (it outranks
every par contract, or its undoubled result is better than par for the
declarers) as doubled. Robots double such contracts far less often than
that (Brill as defender 5.5% of contracts that go down, BBA 12%), so the
overbidder is overcharged. Here the same contract is taken as doubled
with probability `p` (by band, declarer's vulnerability and
undertricks; never 1), from a profile in probes/doubling-p.toml chosen by
the game (`--profile default|brill|natural|bba`; Rick, 2026-11-28), or from
the fitted model of that game (`--p-model PROFILE`, probes/doubling-p-model.json,
made by doubling_model.py; the band table stays the fallback):

    contract error = p * E(doubled) + (1 - p) * E(undoubled)

E(x) being the IMPs between x and par, charged to the side x leaves worse
off (as now). The doubling error is unchanged: the defenders are still
charged the whole of what a double would have added, since that is what
they left on the table whatever the field does. errors_diff.py's verdict
uses this code with the fitted model (Rick, 2026-12-05: `--p-model`, default
`default`); this tool keeps both yardsticks side by side.

Input: `rbb compare --json` (boards with `par`: our and BBA's DD scores
and par; the contract's tricks are read back from its DD score, par's
rank from `par_contract`; where a board has no `par` because our
contract equals BBA's, the other run's is used, as errors_diff.py does),
or bid-pbn --json lines carrying `dd` (tricks and par).
"""
import argparse
import collections
import glob
import json
import os
import re
import sys
import tomllib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import brill_report as br  # noqa: E402

STRAINS = "CDHSN"

# p: the share of contracts that go down at DD above par that robot
# defenders double, rounded from the Brill field (Brill defending every
# entrant's N-S contracts, 5,379 down above par) and BBA self-play on the
# Pavlicek random deals (bba-cli 0.3.0, 25,790): roughly their mean
# (doubling_report.py defenders). Keys: band, then undertricks 1 / 2 / 3+;
# games split by declarer's vulnerability. Brill alone is about half of
# this (--scale 0.5), BBA alone about 1.5 times.
P = {
    "part 1-2": (0.03, 0.06, 0.20),
    "part 3+": (0.05, 0.12, 0.20),
    "game nv": (0.10, 0.24, 0.45),
    "game vul": (0.05, 0.12, 0.25),
    "slam": (0.02, 0.07, 0.25),
}


def band(level, strain):
    if level >= 6:
        return "slam"
    if level >= {"N": 3, "H": 4, "S": 4, "C": 5, "D": 5}[strain]:
        return "game"
    return "part 1-2" if level <= 2 else "part 3+"


# How the doubling error is charged (--doubling): full (now), p, field.
DOUBLING = "full"

# The fitted model (--p-model PROFILE): probes/doubling-p-model.json.
MODEL = None
RULED_1NT = False   # --ruled-1nt: Rick's 0.95 for the runout from a double of their 1NT opening
MODELS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "doubling-p-model.json")


def load_model(profile, path=MODELS):
    """A callable features -> p: one environment's model, or the default,
    the mean of the brill and bba models' probabilities."""
    import doubling_model as dm
    data = json.load(open(path))
    ms = data["models"]
    names = {"default": ["brill", "bba"]}.get(profile, [profile])
    for n in names:
        if n not in ms:
            sys.exit(f"errors_p: no model {n!r} in {path} (have {', '.join(ms)})")

    def one(m, f, at):
        return dm.p_of(m, f, ruled=RULED_1NT)

    def p(f, at):
        return sum(one(ms[n], f, at) for n in names) / len(names)
    return p


def p_for(contract, tricks, vul, par_ns, ctx, table):
    """p from the fitted model when one is loaded and the auction is known,
    else the band table."""
    if MODEL is not None and ctx is not None:
        import doubling_model as dm
        try:
            f, at, _ = dm.features(ctx["deal"], ctx["dealer"], ctx["calls"], contract, tricks, vul, par_ns)
            return MODEL(f, at)
        except (ValueError, KeyError, IndexError):
            pass
    return p_of(contract, tricks, vul, table)


PROFILES = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "doubling-p.toml")


def load_profile(name="default", path=PROFILES):
    """A `p` table from probes/doubling-p.toml ([profile.NAME]); the
    built-in P when the file is missing and the name is the default."""
    if not os.path.exists(path):
        if name == "default":
            return dict(P)
        sys.exit(f"errors_p: no {path} for profile {name!r}")
    with open(path, "rb") as f:
        profiles = tomllib.load(f).get("profile", {})
    if name not in profiles:
        sys.exit(f"errors_p: no profile {name!r} in {path} (have {', '.join(profiles)})")
    return {k: tuple(v) for k, v in profiles[name].items()}


def p_of(contract, tricks, vul, table=P):
    lv, s, _, decl = contract
    b = band(lv, s)
    v = " vul" if br.vulnerable(vul, decl) else " nv"
    row = table.get(b + v) or table[b]
    ut = lv + 6 - tricks
    return min(0.95, row[min(ut, 3) - 1])


def charge(e, slot, result, bench, w=1.0):
    e[slot][0 if result < bench else 1] += w * br.imps(abs(result - bench))


def errors(contract, tricks, vul, par_ns, par_rank, ctx=None, pmode=False, table=P):
    """Contract and doubling errors [NS, EW]; pmode: the doubled assumption
    weighted by p."""
    e = {"contract": [0.0, 0.0], "doubling": [0.0, 0.0]}
    actual = br.ns_score(contract, tricks, vul)
    if contract is None:
        charge(e, "contract", actual, par_ns)
        return e
    lv, s, dbl, decl = contract
    made = tricks >= lv + 6
    mine = (lambda x: x) if decl in "NS" else (lambda x: -x)
    as_ = lambda d: br.ns_score((lv, s, d, decl), tricks, vul)  # noqa: E731
    if dbl and made:
        assumed = as_(0)
    elif dbl == 2 and not made:
        assumed = as_(1)
    elif dbl == 0 and not made and (br.rank(lv, s) > par_rank or mine(actual) > mine(par_ns)):
        assumed = as_(1)
        if pmode:
            p = p_for(contract, tricks, vul, par_ns, ctx, table)
            charge(e, "contract", assumed, par_ns, p)
            charge(e, "contract", actual, par_ns, 1 - p)
            charge(e, "doubling", actual, assumed, p if DOUBLING in ("p", "field") else 1.0)
            return e
    elif pmode and DOUBLING == "field" and dbl == 1 and not made and (
            br.rank(lv, s) > par_rank or mine(as_(0)) > mine(par_ns)):
        # The defenders doubled where the field doubles with p: credit them
        # (1 - p) of the gap (a negative error), as a result against the field.
        p = p_for(contract, tricks, vul, par_ns, ctx, table)
        e["doubling"][1 if decl in "NS" else 0] -= (1 - p) * br.imps(abs(actual - as_(0)))
        assumed = actual
    else:
        assumed = actual
    charge(e, "contract", assumed, par_ns)
    charge(e, "doubling", actual, assumed)
    return e


# ------------------------------------------------------------ compare JSON

def parse_contract(text):
    """'4SX S' -> (4, 'S', 1, 'S'); 'Pass' -> None."""
    t = (text or "").strip()
    m = re.fullmatch(r"([1-7])(N|NT|S|H|D|C)(XX|X)?\s+([NESW])", t)
    if not m:
        return None
    return (int(m[1]), "N" if m[2].startswith("N") else m[2], {None: 0, "X": 1, "XX": 2}[m[3]], m[4])


def vul_of(v):
    return {"None": "None", "NorthSouth": "NS", "EastWest": "EW", "Both": "All"}.get(v, v)


def tricks_from_score(contract, ns, vul):
    for t in range(14):
        if br.ns_score(contract, t, vul) == ns:
            return t
    return None


def par_rank_of(par_contract, par_ns, vul):
    """The rank of the highest par contract compare lists in `par_contract`
    ('NS 3N+2', 'EW 4HX-1; EW 4SX-1', 'E 4D='): crates/compare's
    `par_rank` (board.rs), the listed contracts only."""
    top = 0
    for part in (par_contract or "").split(";"):
        m = re.search(r"([1-7])(N|S|H|D|C)X?(?:[+-]\d+|=)", part.strip())
        if m:
            top = max(top, br.rank(int(m[1]), m[2]))
    return top


def table_of(x, which, y=None):
    """(contract, tricks, vul, par_ns, par_rank) for 'ours' or 'reference' on
    board x; with y the other run's same board for a board without par."""
    vul = vul_of(x["vul"])
    c = parse_contract(x[f"{'our' if which == 'ours' else 'reference'}_contract"])
    p = x.get("par") or {}
    ns = p.get(f"{which}_ns")
    src = p
    if ns is None and y is not None and which == "ours" and x["our_contract"] == x["reference_contract"]:
        src = y.get("par") or {}
        ns = src.get("reference_ns")
    if ns is None or src.get("par_ns") is None:
        return None
    if c is None:
        return (None, 0, vul, src["par_ns"], par_rank_of(src.get("par_contract"), src["par_ns"], vul), None)
    if x.get("dd") and isinstance(x["dd"].get("tricks"), list) and len(x["dd"]["tricks"]) == 4:
        t = x["dd"]["tricks"]["NESW".index(c[3])][STRAINS.index(c[1])]
    else:
        t = tricks_from_score(c, ns, vul)
    if t is None:
        return None
    ctx = {"deal": x["deal"], "dealer": x["dealer"][0],
           "calls": [canon(k) for k in x["ours" if which == "ours" else "reference"]]}
    return (c, t, vul, src["par_ns"], par_rank_of(src.get("par_contract"), src["par_ns"], vul), ctx)


def canon(c):
    """A compare JSON call as '1NT', '4S', 'Pass', 'X', 'XX'."""
    if isinstance(c, str):
        return {"Double": "X", "Redouble": "XX"}.get(c, c)
    b = c["Bid"]
    return f"{b['level']}{ {'Clubs': 'C', 'Diamonds': 'D', 'Hearts': 'H', 'Spades': 'S', 'NoTrump': 'NT'}[b['strain']]}"


def whole(boards, table=P):
    """Our errors and BBA's on every board with par, both yardsticks."""
    tot = {k: collections.Counter() for k in ("now", "p")}
    n = chk = bad = 0
    for x in boards:
        for which in ("ours", "reference"):
            r = table_of(x, which)
            if r is None:
                continue
            if which == "ours":
                n += 1
            for mode in ("now", "p"):
                e = errors(*r, pmode=(mode == "p"), table=table)
                for kind in ("contract", "doubling"):
                    tot[mode][f"{which} {kind}"] += sum(e[kind])
            # check against compare's own errors
            ref = (x.get("par") or {}).get(f"{which}_errors")
            if ref:
                e = errors(*r)
                chk += 1
                if [round(v) for v in e["contract"]] != ref["contract"] or [round(v) for v in e["doubling"]] != ref["doubling"]:
                    bad += 1
    return tot, n, chk, bad


def call(c):
    if isinstance(c, str):
        return {"Pass": "P", "Double": "X", "Redouble": "XX"}.get(c, c)
    b = c["Bid"]
    return f"{b['level']}{b['strain'][0]}"


def diff(base, var, judge="contract", table=P):
    key = lambda x: (x["scenario"], x["board"])  # noqa: E731
    B = {key(x): x for x in base}
    cells = collections.defaultdict(lambda: [0.0, 0.0])
    n = [0, 0]
    flips = 0
    diff.gains = {"now": [], "p": []}
    for v in var:
        b = B.get(key(v))
        if not b:
            continue
        ov = [call(c) for c in v["ours"]]
        ob = [call(c) for c in b["ours"]]
        if ov == ob:
            continue
        rb, rv = table_of(b, "ours", v), table_of(v, "ours", b)
        if rb is None or rv is None:
            continue
        try:
            h = int(v["board"]) % 2
        except ValueError:
            h = 0
        n[h] += 1
        i = 0
        while i < min(len(ov), len(ob)) and ov[i] == ob[i]:
            i += 1
        seat = "NESW"[("NESW".index(v["dealer"][0]) + i) % 4]
        actor = 0 if seat in "NS" else 1
        for mode in ("now", "p"):
            eb = errors(*rb, pmode=(mode == "p"), table=table)
            ev = errors(*rv, pmode=(mode == "p"), table=table)
            for kind in ("contract", "doubling"):
                for s in (0, 1):
                    who = "actor" if s == actor else "other"
                    cells[f"{mode} {kind} {who}"][h] += eb[kind][s] - ev[kind][s]
        gn = errors(*rb)[judge][actor] - errors(*rv)[judge][actor]
        gp = errors(*rb, pmode=True, table=table)[judge][actor] - errors(*rv, pmode=True, table=table)[judge][actor]
        sg = lambda x: (x > 1e-9) - (x < -1e-9)  # noqa: E731
        if sg(gn) != sg(gp):
            flips += 1
        diff.gains["now"].append(gn)
        diff.gains["p"].append(gp)
    return cells, n, flips


def zscore(g):
    """The total over its standard error, board swings independent (self_ab.py's z)."""
    if len(g) < 2:
        return 0.0
    m = sum(g) / len(g)
    sd = (sum(x * x for x in g) / len(g) - m * m) ** 0.5
    return sum(g) / (sd * len(g) ** 0.5) if sd else 0.0


def verdict_line(cells, n, judge, mode):
    e, o = cells[f"{mode} {judge} actor"]
    N = n[0] + n[1]
    agree = "agree" if (e > 0 and o > 0) or (e < 0 and o < 0) else "differ"
    return e + o, (e + o) / N if N else 0.0, e, o, agree


def load_boards(path):
    return json.load(open(path))["boards"]


def bidpbn(paths, table=P):
    """bid-pbn --json lines with `dd`: the whole-set errors, both yardsticks."""
    tot = {k: collections.Counter() for k in ("now", "p")}
    n = 0
    for path in paths:
        for line in open(path):
            if not line.strip():
                continue
            b = json.loads(line)
            dd = b.get("dd") or {}
            if "par_ns" not in dd:
                continue
            vul = vul_of(b.get("vul", "None"))
            vul = {"Both": "All", "NorthSouth": "NS", "EastWest": "EW"}.get(vul, vul)
            if b.get("contract") in (None, "Pass", "AP", ""):
                c, t = None, 0
            else:
                m = re.fullmatch(r"([1-7])(NT|N|S|H|D|C)(XX|X)?", b["contract"])
                c = (int(m[1]), "N" if m[2].startswith("N") else m[2], {None: 0, "X": 1, "XX": 2}[m[3]], b["declarer"][0])
                t = dd["tricks"]
            pr = par_rank_of(dd.get("par"), dd["par_ns"], vul)
            n += 1
            for mode in ("now", "p"):
                ctx = {"deal": b["deal"], "dealer": b["dealer"][0],
                       "calls": [x["call"] for x in b.get("calls", [])]} if b.get("calls") else None
                e = errors(c, t, vul, dd["par_ns"], pr, ctx, pmode=(mode == "p"), table=table)
                for kind in ("contract", "doubling"):
                    for s, nm in ((0, "NS"), (1, "EW")):
                        tot[mode][f"{nm} {kind}"] += e[kind][s]
    return tot, n


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("runs", nargs="*")
    ap.add_argument("--judge", choices=["contract", "doubling"], default="contract")
    ap.add_argument("--pairs", help="a directory of NAME.base.json / NAME.variant.json pairs")
    ap.add_argument("--bidpbn", nargs="+", help="bid-pbn --json files")
    ap.add_argument("--profile", default="default",
                    help="the game's p: a [profile.NAME] of --p-file (default, brill, natural, bba)")
    ap.add_argument("--p-model", help="use the fitted model of this profile (default, brill, natural, bba); "
                    "the band table stays the fallback where the auction is not known")
    ap.add_argument("--model-file", default=MODELS)
    ap.add_argument("--ruled-1nt", action="store_true",
                    help="the runout from a double of their 1NT opening at Rick's ruled 0.95, not the fitted p")
    ap.add_argument("--p-file", default=PROFILES, help="the profiles (default probes/doubling-p.toml)")
    ap.add_argument("--scale", type=float, default=1.0, help="multiply every p by this (sensitivity)")
    ap.add_argument("--doubling", choices=["full", "p", "field"], default="full",
                    help="the doubling error with p: full gap (default, Rick 2026-11-28), p times the gap, "
                         "or field (p times the gap for a missed double, minus (1-p) times it for one taken)")
    a = ap.parse_args()
    table = load_profile(a.profile, a.p_file)
    global MODEL
    global RULED_1NT
    RULED_1NT = a.ruled_1nt
    if a.p_model:
        MODEL = load_model(a.p_model, a.model_file)
    global DOUBLING
    DOUBLING = a.doubling
    if a.scale != 1.0:
        table = {k: tuple(min(0.95, x * a.scale) for x in v) for k, v in table.items()}
    if a.bidpbn:
        tot, n = bidpbn(a.bidpbn, table)
        print(f"{n} boards")
        for mode in ("now", "p"):
            print(f"  {mode:4} " + ", ".join(f"{k} {v:,.0f}" for k, v in sorted(tot[mode].items())))
        return
    if a.pairs:
        print(f"| pair | boards | judge | verdict now (halves) | verdict with p (halves) | sign flips | "
              f"other side's contract errors now / p |")
        print("|---|---|---|---|---|---|---|")
        for bp in sorted(glob.glob(os.path.join(a.pairs, "*.base.json"))):
            vp = bp.replace(".base.json", ".variant.json")
            if not os.path.exists(vp):
                continue
            name = os.path.basename(bp)[:-len(".base.json")]
            judge = "doubling" if name in ("lead-directing-doubles", "maximal-doubles") else a.judge
            cells, n, flips = diff(load_boards(bp), load_boards(vp), judge, table)
            N = n[0] + n[1]
            if not N:
                continue
            t0, _, e0, o0, ag0 = verdict_line(cells, n, judge, "now")
            t1, _, e1, o1, ag1 = verdict_line(cells, n, judge, "p")
            oc0 = sum(cells[f"now {judge} other"])
            oc1 = sum(cells[f"p {judge} other"])
            mark = " **sign**" if (t0 > 0) != (t1 > 0) else ""
            print(f"| {name} | {N} | {judge} | {t0:+.0f} ({e0:+.0f} / {o0:+.0f}, {ag0}) | "
                  f"{t1:+.0f} ({e1:+.0f} / {o1:+.0f}, {ag1}){mark} | {flips} | {oc0:+.0f} / {oc1:+.0f} |")
        return
    if len(a.runs) == 1:
        boards = load_boards(a.runs[0])
        tot, n, chk, bad = whole(boards, table)
        print(f"{n} boards with par; the port reproduces compare's errors on {chk - bad} of {chk} tables")
        for mode in ("now", "p"):
            t = tot[mode]
            print(f"  {mode:4} ours: contract {t['ours contract']:,.0f}, doubling {t['ours doubling']:,.0f}; "
                  f"BBA: contract {t['reference contract']:,.0f}, doubling {t['reference doubling']:,.0f}; "
                  f"BBA minus ours {t['reference contract'] + t['reference doubling'] - t['ours contract'] - t['ours doubling']:+,.0f}")
        return
    if len(a.runs) == 2:
        cells, n, flips = diff(load_boards(a.runs[0]), load_boards(a.runs[1]), a.judge, table)
        N = n[0] + n[1]
        print(f"boards changed {N} (even {n[0]}, odd {n[1]})")
        for mode in ("now", "p"):
            t, per, e, o, ag = verdict_line(cells, n, a.judge, mode)
            print(f"VERDICT ({'errors now' if mode == 'now' else 'errors with p'}): the actor's {a.judge} errors "
                  f"{t:+.1f} IMPs ({per:+.2f}/bd; halves {e:+.1f} / {o:+.1f}, {ag}; z {zscore(diff.gains[mode]):+.1f}; positive = fewer)")
        for name in ("contract actor", "contract other", "doubling actor", "doubling other"):
            print(f"  {name:16} now {sum(cells['now ' + name]):+8.1f}   p {sum(cells['p ' + name]):+8.1f}")
        print(f"boards where the actor's verdict changes sign: {flips}")
        return
    ap.error("give one run, two runs, --pairs DIR or --bidpbn")


if __name__ == "__main__":
    main()
