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

    python3 probes/declarer-dd/ab_rescore.py BASE.json VARIANT.json --expert expert.json
"""

import argparse
import collections
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import ddstats as S  # noqa: E402
from sac_rescore import K, quantiles  # noqa: E402

SEATS = "NESW"
STRAINS = "CDHSN"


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


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("base")
    ap.add_argument("variant")
    ap.add_argument("--expert", required=True, help="expert_delta.py's JSON (dist_margin)")
    ap.add_argument("--json", help="write the per-board rows here")
    ap.add_argument("--no-strain", action="store_true", help="pool strain (level and margin only)")
    ap.add_argument("--min-cell", type=int, default=200,
                    help="a level|strain|margin cell smaller than this falls back to level|margin (default 200)")
    a = ap.parse_args()
    ex = json.load(open(a.expert))
    dm, dms = ex["dist_margin"], ex.get("dist_margin_strain")
    if dms is None and not a.no_strain:
        sys.exit("no dist_margin_strain in the expert JSON: rerun expert_delta.py, or pass --no-strain")
    qcache = {}
    fallback = collections.Counter()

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

    base = {(x["scenario"], x["board"]): x for x in json.load(open(a.base))["boards"]}
    rows = []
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
        try:
            h = int(v["board"]) % 2
        except ValueError:
            h = 0

        def kind(ct):
            return "passed" if ct is None else S.ctype(ct[0], ct[1])
        rows.append({"board": v["board"], "half": h, "actor": "NS" if seat in "NS" else "EW",
                     "vul": vulnerable(v["vul"], seat), "base": b["our_contract"], "variant": v["our_contract"],
                     "kinds": f"{kind(cb)} -> {kind(cv)}", "dd": dd_imps, "real": real})
    tot = lambda rs, k: sum(r[k] for r in rs)
    halves = lambda rs, k: (tot([r for r in rs if r["half"] == 0], k), tot([r for r in rs if r["half"] == 1], k))
    n = len(rows)
    print(f"boards changed {n}")
    for k, name in (("dd", "DD IMPs to the actor"), ("real", "real-play IMPs to the actor")):
        e, o = halves(rows, k)
        print(f"  {name:30} {e + o:+9.1f}  halves {e:+.1f} / {o:+.1f}")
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


if __name__ == "__main__":
    main()
