#!/usr/bin/env python3
"""Rescore the sacrifice-double feature study with declarer's real-play
bias: their contract's tricks are DD tricks plus a delta drawn from the
expert distribution of actual minus DD tricks for the same level, doubled
or not, and DD margin (expert_delta.py's `dist_margin`). The pass and the
double branches are coupled by quantile (the same draw u in both), and each
position's IMPs, MP and set are the expectation over 200 quantiles, so
there is no sampling noise.

    python3 probes/declarer-dd/sac_rescore.py --run DIR --expert expert.json
"""

import argparse
import json
import os
import sys
import tomllib

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "tools"))
import ddstats as S  # noqa: E402
import double_features as dfe  # noqa: E402

K = 200
VARIANTS = ["current", "sac_or_known16", "trick_or_known16", "old"]


def quantiles(dist):
    """{delta: count} -> list of K deltas at the mid-quantiles."""
    items = sorted((int(k), v) for k, v in dist.items())
    n = sum(v for _, v in items)
    out, cum, i = [], 0, 0
    for j in range(K):
        q = (j + 0.5) / K * n
        while cum + items[i][1] < q:
            cum += items[i][1]
            i += 1
        out.append(items[i][0])
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--run", required=True, help="double_features run dir (positions, know.jsonl)")
    ap.add_argument("--config", default=os.path.join(HERE, "..", "double-features-sacrifice.toml"))
    ap.add_argument("--expert", required=True)
    ap.add_argument("--out")
    ap.add_argument("--branch", choices=["pooled", "split"], default="pooled",
                    help="pooled (default): one distribution, doubled and undoubled boards together, for both "
                    "branches, as the paired doubled-vs-undoubled expert boards show no trick lost to the double; "
                    "split: the doubled distribution for the double, the undoubled one for the pass")
    a = ap.parse_args()
    cfg = tomllib.load(open(a.config, "rb"))
    dm = json.load(open(a.expert))["dist_margin"]
    qcache = {}

    def q(lv, dbl, margin):
        m = max(-4, min(3, margin))
        key = (min(lv, 7), dbl, m, a.branch)
        if key not in qcache:
            if a.branch == "split":
                qcache[key] = quantiles(dm[f"{key[0]}|{dbl}|{m}"])
            else:   # pooled: the same distribution for both branches
                c = {}
                for x in (0, 1):
                    for k, v in dm.get(f"{key[0]}|{x}|{m}", {}).items():
                        c[k] = c.get(k, 0) + v
                qcache[key] = quantiles(c)
        return qcache[key]

    recs = dfe.load_recs(a.run, cfg)
    for r in recs:
        lv, st, decl, tr = r["lv"], r["strain"], r["declarer"], r["tricks"]
        vul = dfe.br.vulnerable(r["vul"], decl)
        sign = 1 if dfe.side(r["me"]) == dfe.side(decl) else -1   # +1 if I declare (never here)
        qu, qd = q(lv, 0, tr - lv - 6), q(lv, 1, tr - lv - 6)
        imp = mp = st_ = 0.0
        for du, dd in zip(qu, qd):
            tu, td = max(0, min(13, tr + du)), max(0, min(13, tr + dd))
            u = sign * S.score(lv, st, 0, tu, vul)
            d = sign * S.score(lv, st, 1, td, vul)
            imp += S.imps(d - u)
            mp += (d > u) - (d < u)
            st_ += td < lv + 6
        r["imp_b"], r["mp_b"], r["set_b"] = imp / K, mp / K, st_ / K
    groups = cfg["groups"]
    pools = {s: [s] for s in sorted({r["src"] for r in recs})}
    pools.update({k: v for k, v in (cfg.get("pools") or {}).items()})
    res = {}
    P = print
    for pname, members in pools.items():
        for gname in ("rule", "rule_old_passes"):
            gc = compile(groups[gname], gname, "eval")
            rs = []
            for r in recs:
                if r["src"] not in members:
                    continue
                try:
                    if eval(gc, {}, dict(r["f"])):
                        rs.append(r)
                except TypeError:
                    pass
            if not rs:
                continue
            row = {"n": len(rs), "set_dd": sum(r["set"] for r in rs) / len(rs),
                   "set_bias": sum(r["set_b"] for r in rs) / len(rs),
                   "all_dd": sum(r["imp"] for r in rs), "all_bias": sum(r["imp_b"] for r in rs), "variants": {}}
            for v in VARIANTS + ["never"]:
                vc = compile(cfg["variants"][v], v, "eval")
                sel = []
                for r in rs:
                    try:
                        if eval(vc, {"math": dfe.math}, dict(r["f"])):
                            sel.append(r)
                    except TypeError:
                        pass
                row["variants"][v] = {"n": len(sel), "imp_dd": sum(r["imp"] for r in sel),
                                      "imp_bias": round(sum(r["imp_b"] for r in sel), 1),
                                      "mp_dd": sum(r["mp"] for r in sel),
                                      "mp_bias": round(sum(r["mp_b"] for r in sel), 1),
                                      "set_dd": sum(r["set"] for r in sel) / len(sel) if sel else 0,
                                      "set_bias": sum(r["set_b"] for r in sel) / len(sel) if sel else 0}
            res[f"{pname} / {gname}"] = row
            P(f"\n{pname} / {gname}: {len(rs)} positions; set rate DD {row['set_dd']:.3f} -> with bias "
              f"{row['set_bias']:.3f}; double all {row['all_dd']:+d} -> {row['all_bias']:+.0f} IMPs")
            for v, x in row["variants"].items():
                if x["n"]:
                    P(f"   {v:18} {x['n']:6} doubles  IMPs {x['imp_dd']:+6d} -> {x['imp_bias']:+8.1f}   "
                      f"MP {x['mp_dd']:+5d} -> {x['mp_bias']:+7.1f}   set {x['set_dd']:.3f} -> {x['set_bias']:.3f}")
    if a.out:
        json.dump(res, open(a.out, "w"), indent=1)


if __name__ == "__main__":
    main()
