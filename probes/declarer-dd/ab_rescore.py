#!/usr/bin/env python3
"""Score a self A/B (two `rbb compare --json` runs on the same deals) at
real play: each table's contract makes DD tricks plus a delta drawn from
the expert distribution of actual minus DD tricks for the same level and
DD margin, and by default strain class (NT / major / minor: the largest
split of actual - DD), from expert_delta.py's `dist_margin_strain`; a
cell of fewer than --min-cell boards falls back to the level and margin
alone (`dist_margin`). Doubled and undoubled boards are pooled, as
sac_rescore.py does by default. `--no-strain` pools strain too. Both tables of a board take
the same quantile u, and each board's score is the expectation over 200
quantiles, so there is no sampling noise beyond the deals.

On every board where the auction changed: IMPs to the side that made
the first differing call (the actor), at real play and at DD (u = the
DD result), with the even / odd board halves, and by the base and
variant contract types (partscore / game / slam) and vulnerability.

The doubling chance p (docs/TOOLS.md 2.2), after the spread: on each
quantile draw, a contract left undoubled that fails on the drawn tricks
is doubled with probability p, from the fitted doubling model
(probes/doubling-p-model.json) of `--p-model` (default `default`, the
mean of the BBA and Brill models; the profiles of errors_diff.py, and
`one`: always doubled). Its features are errors_diff.py's (the auction,
the defenders' hands, level, strain, vulnerability, par for the
"sacrifice" auction type) with the undertricks taken from the drawn
tricks, not DD. The two tables double independently, so a draw's IMPs
are the expectation over the (up to) four doubled / undoubled pairs.
`--p-scope above-par` applies p only where the drawn result is above DD
par (the sample the model was fitted on; errors_p.py's condition), `all`
(default) to every failing undoubled contract. `--p-model none` is the
script before p, output unchanged. With p, the summary, vulnerability
and contract-type lines carry both figures (`real` unweighted, `real p`)
with halves.

`--match`: BASE and VARIANT are two match.py run directories (or their
boards.jsonl) on the same deals, robot A Rusty: the change in A's IMPs
(table 1 against table 2 at the same draw) on every board where a
table's auction changed, by the first changed table's contracts and the
vulnerability of the seat that made its first differing call.

    python3 probes/declarer-dd/ab_rescore.py BASE.json VARIANT.json --expert expert.json [--p-model none]
    python3 probes/declarer-dd/ab_rescore.py --match BASE_RUN VARIANT_RUN --expert expert.json
"""

import argparse
import collections
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "tools"))
import ddstats as S  # noqa: E402
from sac_rescore import K, quantiles  # noqa: E402

SEATS = "NESW"
STRAINS = "CDHSN"
P_PROFILES = ["default", "brill", "bba", "natural", "expert-imp", "expert-mp", "expert-bam", "one", "none"]


def call(c):
    if isinstance(c, str):
        return {"Pass": "P", "Double": "X", "Redouble": "XX"}.get(c, c)
    b = c["Bid"]
    return f"{b['level']}{b['strain'][0]}"


def contract(text):
    """'4SX E' -> (4, 'S', 1, 'E'); passed out -> None."""
    parts = (text or "").split()
    if len(parts) != 2:
        return None
    c = S.parse_contract(parts[0])
    if not c:
        return None
    return (*c, parts[1][0])


def vulnerable(vul, seat):
    v = (vul or "").lower()
    if v in ("all", "both"):
        return True
    if v in ("ns", "northsouth", "north-south"):
        return seat in "NS"
    if v in ("ew", "eastwest", "east-west"):
        return seat in "EW"
    return False


class PModel:
    """p for a failing undoubled contract at drawn tricks t, cached by
    (table key, t)."""

    def __init__(self, profile, scope):
        import doubling_model as dm
        import errors_p
        self.dm, self.ep = dm, errors_p
        self.profile, self.scope = profile, scope
        self.fn = None if profile == "one" else errors_p.load_model(profile)
        self.cache = {}
        self.fallback = 0   # tables whose features could not be built: the band table's p

    def p(self, key, ctx, ct, t):
        k = (key, t)
        if k in self.cache:
            return self.cache[k]
        c4 = (ct[0], ct[1], 0, ct[3])
        if self.scope == "above-par" and not self.dm.above_par(c4, t, ctx["vul"], ctx["par_ns"], ctx["par_rank"]):
            p = 0.0
        elif self.fn is None:
            p = 1.0
        else:
            try:
                f, at, _ = self.dm.features(ctx["deal"], ctx["dealer"], ctx["calls"], c4, t, ctx["vul"], ctx["par_ns"])
                p = self.fn(f, at)
            except (ValueError, KeyError, IndexError, TypeError):
                self.fallback += 1
                p = self.ep.p_of(c4, t, ctx["vul"])
        self.cache[k] = p
        return p


def expected_imps(sg, ob, ov):
    """IMPs to the side of sign sg, variant minus base, one draw: each
    table a list of (weight, NS score), independent."""
    return sum(wb * wv * S.imps(sg * (y - x)) for wb, x in ob for wv, y in ov)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("base")
    ap.add_argument("variant")
    ap.add_argument("--expert", required=True, help="expert_delta.py's JSON (dist_margin)")
    ap.add_argument("--json", help="write the per-board rows here")
    ap.add_argument("--no-strain", action="store_true", help="pool strain (level and margin only)")
    ap.add_argument("--min-cell", type=int, default=200,
                    help="a level|strain|margin cell smaller than this falls back to level|margin (default 200)")
    ap.add_argument("--p-model", default="default", choices=P_PROFILES,
                    help="the doubling chance of a failing undoubled contract (default: the mean of the BBA and "
                         "Brill models); 'one' always doubled; 'none' never (the script before p)")
    ap.add_argument("--p-scope", default="all", choices=["all", "above-par"],
                    help="where p applies: every failing undoubled contract (default) or only above DD par")
    ap.add_argument("--match", action="store_true", help="BASE and VARIANT are match.py runs (boards.jsonl)")
    a = ap.parse_args()
    ex = json.load(open(a.expert))
    dm, dms = ex["dist_margin"], ex.get("dist_margin_strain")
    if dms is None and not a.no_strain:
        sys.exit("no dist_margin_strain in the expert JSON: rerun expert_delta.py, or pass --no-strain")
    qcache = {}
    fallback = collections.Counter()
    pm = None if a.p_model == "none" else PModel(a.p_model, a.p_scope)

    def q(lv, margin, strain):
        m = max(-4, min(3, margin))
        sc = None if a.no_strain else S.sclass(strain)
        key = (min(lv, 7), m, sc)
        if key not in qcache:
            c = collections.Counter()
            if sc is not None:
                for k, v in dms.get(f"{key[0]}|{sc}|{m}", {}).items():
                    c[k] += v
                if sum(c.values()) < a.min_cell:
                    fallback[f"{key[0]}|{sc}|{m}"] += 1
                    c = collections.Counter()
            if not c:
                for x in (0, 1):
                    for k, v in dm.get(f"{key[0]}|{x}|{m}", {}).items():
                        c[k] += v
            qcache[key] = quantiles(c)
        return qcache[key]

    def ns_scores(ct, b):
        """NS score of contract ct on board b: DD and the K real-play draws."""
        if ct is None:
            return 0, [0] * K
        lv, st, dbl, decl = ct
        tr = b["dd"]["tricks"][SEATS.index(decl)][STRAINS.index(st)]
        vul = vulnerable(b["vul"], decl)
        sg = 1 if decl in "NS" else -1
        dd = sg * S.score(lv, st, dbl, tr, vul)
        draws = [sg * S.score(lv, st, dbl, max(0, min(13, tr + d)), vul) for d in q(lv, tr - lv - 6, st)]
        return dd, draws

    def outcomes(ct, tr, vulstr, key, ctx):
        """The K draws of contract ct (DD tricks tr) with p: each a list of
        (weight, NS score), a failing undoubled contract doubled with p."""
        if ct is None:
            return [[(1.0, 0)]] * K
        lv, st, dbl, decl = ct
        vul = vulnerable(vulstr, decl)
        sg = 1 if decl in "NS" else -1
        out = []
        for d in q(lv, tr - lv - 6, st):
            t = max(0, min(13, tr + d))
            s0 = sg * S.score(lv, st, dbl, t, vul)
            if dbl == 0 and t < lv + 6:
                p = pm.p(key, ctx, ct, t)
                out.append([(1 - p, s0), (p, sg * S.score(lv, st, 1, t, vul))])
            else:
                out.append([(1.0, s0)])
        return out

    if a.match:
        rows = match_rows(a, q, outcomes, pm)
    else:
        rows = compare_rows(a, ns_scores, outcomes, pm)

    tot = lambda rs, k: sum(r[k] for r in rs)  # noqa: E731
    halves = lambda rs, k: (tot([r for r in rs if r["half"] == 0], k), tot([r for r in rs if r["half"] == 1], k))  # noqa: E731
    n = len(rows)
    who = "Rusty (robot A)" if a.match else "the actor"
    print(f"boards changed {n}")
    keys = [("dd", f"DD IMPs to {who}"), ("real", f"real-play IMPs to {who}")]
    if pm:
        keys.append(("real_p", f"real play, p {a.p_model}" + (" above par" if a.p_scope == "above-par" else "")))
    w = 30 if not a.match else 36
    for k, name in keys:
        e, o = halves(rows, k)
        print(f"  {name:{w}} {e + o:+9.1f}  halves {e:+.1f} / {o:+.1f}")
    if pm:
        h = lambda rs, k: "({:+.1f} / {:+.1f})".format(*halves(rs, k))  # noqa: E731
        print("by actor vulnerability:" if not a.match else "by the vulnerability of the first changed call:")
        for vul in (False, True):
            rs = [r for r in rows if r["vul"] == vul]
            print(f"  {'vul' if vul else 'not vul':8} {len(rs):6}  DD {tot(rs, 'dd'):+8.1f}  "
                  f"real {tot(rs, 'real'):+9.1f} {h(rs, 'real'):18}  real p {tot(rs, 'real_p'):+9.1f} {h(rs, 'real_p')}")
        print("by contract type (base -> variant), top 12 by boards:")
        g = collections.defaultdict(list)
        for r in rows:
            g[r["kinds"]].append(r)
        for k, rs in sorted(g.items(), key=lambda kv: -len(kv[1]))[:12]:
            print(f"  {k:28} {len(rs):6}  DD {tot(rs, 'dd'):+8.1f}  "
                  f"real {tot(rs, 'real'):+9.1f} {h(rs, 'real'):18}  real p {tot(rs, 'real_p'):+9.1f} {h(rs, 'real_p')}")
        nd = sum(1 for k, v in pm.cache.items() if v > 0)
        print(f"p: {len(pm.cache)} (table, drawn tricks) failing undoubled, {nd} with p > 0; "
              f"{pm.fallback} read from the band table (features failed)")
    else:
        print("by actor vulnerability:")
        for vul in (False, True):
            rs = [r for r in rows if r["vul"] == vul]
            print(f"  {'vul' if vul else 'not vul':8} {len(rs):6}  DD {tot(rs, 'dd'):+8.1f}  real {tot(rs, 'real'):+9.1f}")
        print("by contract type (base -> variant), top 12 by boards:")
        g = collections.defaultdict(list)
        for r in rows:
            g[r["kinds"]].append(r)
        for k, rs in sorted(g.items(), key=lambda kv: -len(kv[1]))[:12]:
            print(f"  {k:28} {len(rs):6}  DD {tot(rs, 'dd'):+8.1f}  real {tot(rs, 'real'):+9.1f}")
    if fallback:
        print(f"cells under {a.min_cell} boards, read as level|margin: {', '.join(sorted(fallback))}")
    if a.json:
        json.dump(rows, open(a.json, "w"))


def kind(ct):
    return "passed" if ct is None else S.ctype(ct[0], ct[1])


def half_of(board):
    try:
        return int(board) % 2
    except ValueError:
        return 0


def compare_rows(a, ns_scores, outcomes, pm):
    if pm:
        import errors_p
        import brill_field as bf
    base = {(x["scenario"], x["board"]): x for x in json.load(open(a.base))["boards"]}
    rows = []
    par_bad = 0
    for v in json.load(open(a.variant))["boards"]:
        b = base.get((v["scenario"], v["board"]))
        if not b or not v.get("dd"):
            continue
        ov, ob = [call(c) for c in v["ours"]], [call(c) for c in b["ours"]]
        if ov == ob:
            continue
        i = 0
        while i < min(len(ov), len(ob)) and ov[i] == ob[i]:
            i += 1
        seat = SEATS[(SEATS.index(v["dealer"][0]) + i) % 4]
        sg = 1 if seat in "NS" else -1
        cb, cv = contract(b["our_contract"]), contract(v["our_contract"])
        db, rb = ns_scores(cb, b)
        dv, rv = ns_scores(cv, v)
        dd_imps = S.imps(sg * (dv - db))
        real = sum(S.imps(sg * (y - x)) for x, y in zip(rb, rv)) / K
        h = half_of(v["board"])
        row = {"board": v["board"], "half": h, "actor": "NS" if seat in "NS" else "EW",
               "vul": vulnerable(v["vul"], seat), "base": b["our_contract"], "variant": v["our_contract"],
               "kinds": f"{kind(cb)} -> {kind(cv)}", "dd": dd_imps, "real": real}
        if pm:
            vul = errors_p.vul_of(v["vul"])
            tricks = v["dd"]["tricks"]
            pns, prank = bf.par({s: tricks[j] for j, s in enumerate(SEATS)}, vul)
            for x in (b, v):
                cp = (x.get("par") or {}).get("par_ns")
                if cp is not None and cp != pns:
                    par_bad += 1
            ctx = lambda x: {"deal": x["deal"], "dealer": x["dealer"][0], "vul": vul, "par_ns": pns,  # noqa: E731
                             "par_rank": prank, "calls": [errors_p.canon(c) for c in x["ours"]]}

            def tr(ct):
                return 0 if ct is None else tricks[SEATS.index(ct[3])][STRAINS.index(ct[1])]
            kb, kv = ("base", v["scenario"], v["board"]), ("variant", v["scenario"], v["board"])
            xb = outcomes(cb, tr(cb), v["vul"], kb, ctx(b))
            xv = outcomes(cv, tr(cv), v["vul"], kv, ctx(v))
            row["real_p"] = sum(expected_imps(sg, p, r) for p, r in zip(xb, xv)) / K
        rows.append(row)
    if par_bad:
        print(f"(par computed here differs from compare's on {par_bad} tables)", file=sys.stderr)
    return rows


def load_match(path):
    if os.path.isdir(path):
        path = os.path.join(path, "boards.jsonl")
    return {json.loads(ln)["board"]: json.loads(ln) for ln in open(path) if ln.strip()}


def match_rows(a, q, outcomes, pm):
    """A's IMPs (table 1 against table 2) at DD and at real play, variant
    minus base, on boards where a table's auction changed."""
    import brill_report as br
    import errors_p
    B, V = load_match(a.base), load_match(a.variant)
    rows = []
    both = 0

    def ct_of(t):
        c = t.get("c")
        return None if not c else (int(c[0]), "N" if c[1].startswith("N") else c[1], int(c[2]), c[3][0])

    def unweighted(ct, tr, vulstr):
        if ct is None:
            return [0] * K
        lv, st, dbl, decl = ct
        vul = vulnerable(vulstr, decl)
        sg = 1 if decl in "NS" else -1
        return [sg * S.score(lv, st, dbl, max(0, min(13, tr + d)), vul) for d in q(lv, tr - lv - 6, st)]

    def a_sign(t):
        return 1 if t["ns"] == "A" else -1

    def board_imps(bd, tag):
        """(A's DD IMPs, A's real IMPs, A's real IMPs with p) on board bd."""
        t1, t2 = bd["tables"]
        if a_sign(t1) != 1:
            t1, t2 = t2, t1
        dd = S.imps(t1["ns_score"] - t2["ns_score"])
        c1, c2 = ct_of(t1), ct_of(t2)
        r1 = unweighted(c1, t1.get("tricks") or 0, bd["vul"])
        r2 = unweighted(c2, t2.get("tricks") or 0, bd["vul"])
        real = sum(S.imps(x - y) for x, y in zip(r1, r2)) / K
        rp = None
        if pm:
            vul = errors_p.vul_of(bd["vul"])
            pr = errors_p.par_rank_of(bd.get("par"), bd["par_ns"], vul)

            def ctx(t):
                return {"deal": bd["deal"], "dealer": bd["dealer"][0], "vul": vul, "par_ns": bd["par_ns"],
                        "par_rank": pr, "calls": [br.norm_call(c) for c in t["calls"]]}
            o1 = outcomes(c1, t1.get("tricks") or 0, bd["vul"], (tag, bd["board"], 1), ctx(t1))
            o2 = outcomes(c2, t2.get("tricks") or 0, bd["vul"], (tag, bd["board"], 2), ctx(t2))
            # IMPs to A: table 1 (A NS) minus table 2; expected_imps takes (base, variant)
            rp = sum(expected_imps(1, y, x) for x, y in zip(o1, o2)) / K
        return dd, real, rp

    for n, v in V.items():
        b = B.get(n)
        if not b:
            continue
        changed = [j for j in (0, 1) if b["tables"][j]["calls"] != v["tables"][j]["calls"]]
        if not changed:
            continue
        if len(changed) == 2:
            both += 1
        j = changed[0]
        tb, tv = b["tables"][j], v["tables"][j]
        i = 0
        while i < min(len(tb["calls"]), len(tv["calls"])) and tb["calls"][i] == tv["calls"][i]:
            i += 1
        seat = SEATS[(SEATS.index(v["dealer"][0]) + i) % 4]
        db, rb, pb = board_imps(b, "base")
        dv, rv, pv = board_imps(v, "variant")
        row = {"board": n, "half": half_of(n), "actor": "NS" if seat in "NS" else "EW",
               "vul": vulnerable(v["vul"], seat), "base": tb.get("contract"), "variant": tv.get("contract"),
               "kinds": f"{kind(ct_of(tb))} -> {kind(ct_of(tv))}", "dd": dv - db, "real": rv - rb}
        if pm:
            row["real_p"] = pv - pb
        rows.append(row)
    if both:
        print(f"({both} boards changed at both tables: classed by the first changed table)", file=sys.stderr)
    return rows


if __name__ == "__main__":
    main()
