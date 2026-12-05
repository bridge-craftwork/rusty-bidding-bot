#!/usr/bin/env python3
"""Penalty-double headroom in the Brill dailies, per entrant
(docs/reviews/2026-12-05-doubling-headroom.md).

    probes/tools/doubling_headroom.py [--brill DIR] [--json OUT] [--pilot-out POS.jsonl]
                                      [--expert BDDB.tables.jsonl]

Measurement only. Reads the field PBNs with brill_field's loader (declare-
only events and incomplete deals are skipped there), DD from the main
checkout's `.rbb-cache/dd.jsonl`, and for every table where East-West
declared:

1. **Chances**: their contract above par (brill_field.above_par) and down at
   DD. Undoubled ones split by who decides last: the final bid by West
   (South in the pass-out seat: South decides last) or by East (South
   direct; North decides last).
2. **Rates**: the share of chances North-South doubled; doubles of contracts
   that make (rate and cost).
3. **Oracle headroom**: every undoubled chance doubled, the DD result
   rescored doubled, converted to the event's scoring against the other
   tables of the board held fixed (cross-IMPs at IMP events, MP% at MP
   events, as brill_field scores tables). Also with declarer given one more
   trick when doubled (Rick, 2026-12-05: a double gives a trick away).
   **Realistic**: cells of simple features South sees (auction type from
   doubling_model.features, level band, declarer vulnerable, South's HCP
   0-7/8-11/12+); double every undoubled East-West contract in a cell
   (failing gains, making costs). Cells are chosen where the net gain is
   positive on every entrant's tables of the other half of the days
   (alternate days), and scored on the entrant's own tables of this half:
   all entrants share each board's deal, so choosing on the other entrants
   of the same days would leak.
4. **Doubling value**: each table's score against the same score with
   North-South's double of the final contract removed; Rusty paired with
   every regular on shared boards, total and with both doubles removed.
5. **By auction type** beside the experts (`--expert`, doubling_study's
   bddb extract; IMP tables).

`--pilot-out` writes the simulation pilot's positions (Rusty, South last).
"""
import argparse
import collections
import json
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import brill_field as bf  # noqa: E402
import brill_report as br  # noqa: E402
import doubling_model as dm  # noqa: E402

SEATS = "NESW"
US = "Rusty"
DEFAULT_BRILL = os.path.expanduser("~/Library/Application Support/launchd-jobs/brill-daily/repo/.rbb-cache/brill")
HCPV = {"A": 4, "K": 3, "Q": 2, "J": 1}


def seat_at(first, i):
    return SEATS[(SEATS.index(first) + i) % 4]


def hcp(h):
    return sum(HCPV.get(c, 0) for c in h)


def hcp_bucket(h):
    x = hcp(h)
    return "0-7" if x <= 7 else "8-11" if x <= 11 else "12+"


def value(t, ns, others):
    return br.cross_imps(ns, others) if t["scoring"] == "IMP" else br.mp_percent(ns, others)


def rescore(t, dbl, extra=0):
    lv, s, _, decl = t["contract"]
    return br.ns_score((lv, s, dbl, decl), min(13, t["ddtricks"] + extra), t["vul"])


def analyse(boards, groups):
    rows = []
    for key, ts in boards.items():
        for name, t in ts.items():
            c = t["contract"]
            if not c or c[3] not in "EW":
                continue
            lv, s, dbl, decl = c
            calls = [x for x, _ in t["calls"]]
            L = max(i for i, x in enumerate(calls) if x[:1].isdigit())
            last_bidder = seat_at(t["first"], L)
            who = bf.doubler(t) if dbl else None
            others = [o["ddns"] for n, o in ts.items() if n != name]
            made = t["ddtricks"] >= lv + 6
            _f, at, bd = dm.features(t["deal"], t["first"], calls, c, t["ddtricks"], t["vul"], t["par_ns"])
            r = {
                "key": "|".join(key), "day": key[0], "entrant": name, "group": groups[name],
                "scoring": t["scoring"], "contract": c, "made": made, "above": bf.above_par(t),
                "dbl": dbl, "nsx": who in ("N", "S"), "who": who,
                "south_last": last_bidder == "W", "at": at, "band": bd,
                "decl_vul": br.vulnerable(t["vul"], decl), "s_hcp": hcp_bucket(t["hands"]["S"]),
                "val": value(t, t["ddns"], others),
            }
            # doubled / undoubled rescoring, NS doubles only
            r["val_x"] = value(t, rescore(t, 1), others)
            r["val_x1"] = value(t, rescore(t, 1, 1 if not made else 0), others)
            r["val_u"] = value(t, rescore(t, 0), others)
            r["ns_u"], r["ns_x"] = rescore(t, 0), rescore(t, 1)
            if dbl == 0:
                r["gain"] = r["val_x"] - r["val"]          # doubling an undoubled contract
                r["gain1"] = r["val_x1"] - r["val"]        # with a trick given away when it fails
            if r["nsx"]:
                r["dbl_value"] = r["val"] - r["val_u"]     # what NS's double earned (negative: cost)
            r["pilot"] = {"hand": ".".join(t["hands"]["S"].split(".")), "auction": " ".join(calls[:L + 3]),
                          "dealer": t["first"], "vul": t["vul"], "scoring": t["scoring"],
                          "contract": f"{lv}{'NT' if s == 'N' else s}:{decl}", "deal": t["deal"]}
            rows.append(r)
    return rows


def pct(a, b):
    return f"{100.0 * a / b:.1f}%" if b else "-"


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--brill", default=DEFAULT_BRILL)
    ap.add_argument("--json")
    ap.add_argument("--pilot-out")
    ap.add_argument("--pilot-n", type=int, default=200)
    ap.add_argument("--expert")
    a = ap.parse_args()
    mc = bf.main_checkout()
    cache = os.path.join(mc, ".rbb-cache", "dd.jsonl")
    rbb = os.path.join(mc, "target", "release", "rbb")
    tables, days, bad = bf.load_tables(a.brill, None, None)
    dd, missing = bf.load_dd(tables, cache, rbb)
    boards = bf.score_tables(tables, dd)
    sp, _, _ = bf.speed(boards)
    nb = collections.Counter(n for ts in boards.values() for n in ts)
    tbl_by = collections.defaultdict(collections.Counter)    # group -> scoring -> tables
    groups = {}
    for n, k in nb.items():
        if n == US:
            groups[n] = US
        elif sp.get(n) and sp[n]["median_ms"] > bf.SLOW_MS:
            groups[n] = "humans"
        elif k >= bf.REGULAR:
            groups[n] = n
        else:
            groups[n] = "other robots"
    for ts in boards.values():
        for n, t in ts.items():
            tbl_by[groups[n]][t["scoring"]] += 1
    rows = analyse(boards, groups)
    out = {"from": days[0], "through": days[-1], "boards": len(boards), "bad_tables": bad,
           "missing_deals": len(missing), "tables": {g: dict(c) for g, c in tbl_by.items()},
           "members": {g: sorted(n for n in groups if groups[n] == g) for g in set(groups.values())}}
    P = print
    P(f"Brill dailies {days[0]}..{days[-1]}: {len(boards)} boards; {bad} unreadable tables; {len(missing)} deals w/o DD")
    order = [US] + sorted((g for g in tbl_by if g not in (US, "humans", "other robots")),
                          key=lambda g: -sum(tbl_by[g].values())) + ["humans", "other robots"]
    order = [g for g in order if g in tbl_by]
    out["order"] = order

    # 1-2. chances and rates
    res = {}
    for g in order + ["all"]:
        R = [r for r in rows if g == "all" or r["group"] == g]
        for sc in ("IMP", "MP", "all"):
            S = [r for r in R if sc == "all" or r["scoring"] == sc]
            ch = [r for r in S if r["above"] and not r["made"]]
            und = [r for r in ch if r["dbl"] == 0]
            mk = [r for r in S if r["made"]]
            mkx = [r for r in mk if r["nsx"]]
            ntab = sum(tbl_by[x][s] for x in (tbl_by if g == "all" else [g]) for s in (("IMP", "MP") if sc == "all" else (sc,)))
            down_all = [r for r in S if not r["made"]]
            res[(g, sc)] = {
                "tables": ntab, "their_contracts": len(S), "chances": len(ch),
                "chances_doubled_ns": sum(r["nsx"] for r in ch), "chances_doubled_S": sum(r["who"] == "S" for r in ch),
                "chances_doubled_N": sum(r["who"] == "N" for r in ch),
                "undoubled": len(und), "und_south_last": sum(r["south_last"] for r in und),
                "und_north_last": sum(not r["south_last"] for r in und),
                "down_all": len(down_all), "down_all_x": sum(r["nsx"] for r in down_all),
                "made": len(mk), "made_x": len(mkx),
                "made_x_cost": round(sum(r["dbl_value"] for r in mkx), 2),
                "down_x_value": round(sum(r.get("dbl_value", 0) for r in ch if r["nsx"]), 2),
                "oracle": round(sum(r["gain"] for r in und), 2),
                "oracle1": round(sum(r["gain1"] for r in und), 2),
                "oracle_south_last": round(sum(r["gain"] for r in und if r["south_last"]), 2),
                "oracle_north_last": round(sum(r["gain"] for r in und if not r["south_last"]), 2),
                # all undoubled failing contracts, par or not
                "oracle_all_down": round(sum(r["gain"] for r in S if not r["made"] and r["dbl"] == 0), 2),
            }
    out["rates"] = {f"{g}|{sc}": v for (g, sc), v in res.items()}
    for sc in ("all", "IMP", "MP"):
        P(f"\n== {sc}: chances (EW above par, down at DD), NS doubled; undoubled split; made doubled")
        P(f"{'group':16}{'tables':>7}{'chances':>8}{'X':>7}{'by S':>7}{'by N':>7}{'undbl':>7}{'S last':>7}{'N last':>7}"
          f"{'made':>6}{'X made':>7}{'rate':>7}{'cost':>8}{'oracle':>8}{'/bd':>7}{'+1trk/bd':>9}")
        for g in order + ["all"]:
            v = res[(g, sc)]
            unit = v["tables"] or 1
            P(f"{g[:16]:16}{v['tables']:>7}{v['chances']:>8}{pct(v['chances_doubled_ns'], v['chances']):>7}"
              f"{pct(v['chances_doubled_S'], v['chances']):>7}{pct(v['chances_doubled_N'], v['chances']):>7}"
              f"{v['undoubled']:>7}{v['und_south_last']:>7}{v['und_north_last']:>7}{v['made']:>6}{v['made_x']:>7}"
              f"{pct(v['made_x'], v['made']):>7}{v['made_x_cost']:>8.1f}{v['oracle']:>8.1f}"
              f"{v['oracle'] / unit:>7.3f}{v['oracle1'] / unit:>9.3f}")

    top = sorted((r for r in rows if r["group"] == US and r["above"] and not r["made"] and r["dbl"] == 0),
                 key=lambda r: -r["gain"])
    out["rusty_chances"] = [{k: r[k] for k in ("key", "scoring", "contract", "at", "band", "south_last",
                                                "gain", "gain1", "ns_u", "ns_x")} | {"auction": r["pilot"]["auction"]}
                            for r in top]
    P(f"\n== {US}: largest oracle gains (event units)")
    for r in top[:12]:
        P(f"  {r['key']:40} {r['scoring']} {r['pilot']['contract']:6} {r['at']:12} {r['ns_u']:>5} -> {r['ns_x']:>5} "
          f"gain {r['gain']:+.1f} (+1 trick {r['gain1']:+.1f})  {'S last' if r['south_last'] else 'N last'}")

    # 3b. realistic: cells chosen on the other half of the days
    def cell(r):
        return (r["at"], r["band"], r["decl_vul"], r["s_hcp"])
    real = {}
    for sc in ("IMP", "MP"):
        U = [r for r in rows if r["scoring"] == sc and r["dbl"] == 0]
        days = sorted({r["day"] for r in U})
        half = {d: i % 2 for i, d in enumerate(days)}
        for g in order:
            test = [r for r in U if r["group"] == g]
            for gk in ("gain", "gain1"):
                # cells chosen on every entrant's tables of the other half of the days
                # (all entrants share a board's deal, so a split by entrant would leak)
                nets = [collections.Counter(), collections.Counter()]
                for r in U:
                    nets[half[r["day"]]][cell(r)] += r[gk]
                chosen_by = [{c for c, v in nets[1 - h].items() if v > 0} for h in (0, 1)]
                chosen = chosen_by[0] & chosen_by[1]
                net = nets[0] + nets[1]
                sel = [r for r in test if cell(r) in chosen_by[half[r["day"]]]]
                ntab = tbl_by[g][sc] or 1
                real[(g, sc, gk)] = {
                    "cells": len(chosen), "doubled": len(sel),
                    "failing": sum(not r["made"] for r in sel), "making": sum(r["made"] for r in sel),
                    "gain_failing": round(sum(r[gk] for r in sel if not r["made"]), 2),
                    "cost_making": round(sum(r[gk] for r in sel if r["made"]), 2),
                    "net": round(sum(r[gk] for r in sel), 2), "per_board": round(sum(r[gk] for r in sel) / ntab, 4),
                    "blanket_per_board": round(sum(r[gk] for r in test) / ntab, 4),
                    "chosen": sorted([list(map(str, c)) + [round(net[c], 1)] for c in chosen], key=lambda x: -x[-1])[:15]
                    if g == US else None,
                }
    out["realistic"] = {f"{g}|{sc}|{gk}": v for (g, sc, gk), v in real.items()}
    for sc in ("IMP", "MP"):
        P(f"\n== realistic {sc}: cells chosen on the others, applied to each group (per table; DD / +1 trick)")
        for g in order:
            v, w = real[(g, sc, "gain")], real[(g, sc, "gain1")]
            P(f"{g[:16]:16} cells {v['cells']:>3} dbl {v['doubled']:>4} (fail {v['failing']}, make {v['making']}) "
              f"gain {v['gain_failing']:>8.1f} cost {v['cost_making']:>8.1f} net/bd {v['per_board']:+.4f} "
              f"| +1trk net/bd {w['per_board']:+.4f} | blanket/bd {v['blanket_per_board']:+.3f} / {w['blanket_per_board']:+.3f}")

    # 4. doubling value and paired gap
    dv = {}
    for g in order:
        for sc in ("IMP", "MP"):
            R = [r for r in rows if r["group"] == g and r["scoring"] == sc and r["nsx"]]
            ntab = tbl_by[g][sc] or 1
            dv[(g, sc)] = {"doubles": len(R), "value": round(sum(r["dbl_value"] for r in R), 2),
                           "per_board": round(sum(r["dbl_value"] for r in R) / ntab, 4)}
    out["doubling_value"] = {f"{g}|{sc}": v for (g, sc), v in dv.items()}
    P("\n== doubling value per table (NS doubles of EW contracts vs the same contract undoubled)")
    for g in order:
        P(f"{g[:16]:16} IMP {dv[(g, 'IMP')]['per_board']:+.4f} ({dv[(g, 'IMP')]['doubles']})   "
          f"MP {dv[(g, 'MP')]['per_board']:+.4f}% ({dv[(g, 'MP')]['doubles']})")
    # paired: NS score per entrant per board, and stripped of NS doubles
    ns, ns0 = collections.defaultdict(dict), collections.defaultdict(dict)
    for k, ts in boards.items():
        for n, t in ts.items():
            ns[n][k] = t["ddns"]
            c = t["contract"]
            strip = c and c[3] in "EW" and c[2] and bf.doubler(t) in ("N", "S")
            ns0[n][k] = rescore(t, 0) if strip else t["ddns"]
    pair = {}
    for n in [x for x in groups if groups[x] == x and x != US]:
        sh = [k for k in ns[US] if k in ns[n]]
        if not sh:
            continue
        tot = sum(br.imps(ns[US][k] - ns[n][k]) for k in sh) / len(sh)
        st0 = sum(br.imps(ns0[US][k] - ns0[n][k]) for k in sh) / len(sh)
        pair[n] = {"boards": len(sh), "total": round(tot, 3), "without_doubles": round(st0, 3),
                   "doubling_part": round(tot - st0, 3)}
    out["paired"] = pair
    P("\n== Rusty minus each regular, paired DD IMPs a board: total, with NS doubles removed, doubling part")
    for n, v in sorted(pair.items(), key=lambda kv: kv[1]["doubling_part"]):
        P(f"{n:16} {v['boards']:>5} total {v['total']:+.3f}  w/o doubles {v['without_doubles']:+.3f}  doubling {v['doubling_part']:+.3f}")

    # 5. by auction type
    bytype = collections.defaultdict(lambda: [0, 0])
    for r in rows:
        if r["above"] and not r["made"]:
            gs = {r["group"], "field"} | ({"robots"} if r["group"] not in (US, "humans") else set())
            for g in gs:
                for k in (r["at"], "all"):
                    bytype[(g, k)][0] += 1
                    bytype[(g, k)][1] += r["nsx"]
    if a.expert:
        for line in open(a.expert):
            t = json.loads(line)
            c = t["contract"]
            if not c or t.get("scoring") != "IMP":
                continue
            c = tuple(c)
            if t["ddtricks"] >= c[0] + 6 or not dm.above_par(c, t["ddtricks"], t["vul"], t["par_ns"], t["par_rank"]):
                continue
            y = c[2] >= 1 and dm.doubler_side(t["calls"], t["dealer"]) not in (None, dm.side(c[3]))
            _f, at, _b = dm.features(t["deal"], t["dealer"], t["calls"], c, t["ddtricks"], t["vul"], t["par_ns"])
            for k in (at, "all"):
                bytype[("experts (IMP)", k)][0] += 1
                bytype[("experts (IMP)", k)][1] += y
    cols = [US, "robots", "humans", "experts (IMP)"]
    out["by_type"] = {f"{g}|{at}": v for (g, at), v in bytype.items()}
    P("\n== doubling rate on chances by auction type")
    for at in ("all",) + dm.AUCTION_TYPES:
        P(f"{at:14}" + "".join(f"{pct(bytype[(g, at)][1], bytype[(g, at)][0]):>9} ({bytype[(g, at)][0]:>5})" for g in cols))

    if a.json:
        json.dump(out, open(a.json, "w"), indent=1, default=str)
    if a.pilot_out:
        rnd = random.Random(20261205)
        R = [r for r in rows if r["group"] == US and r["south_last"] and r["dbl"] == 0]
        fail = [r for r in R if r["above"] and not r["made"]]
        rnd.shuffle(fail)
        fail = fail[:a.pilot_n]
        mk = [r for r in R if r["made"]]
        cells = collections.Counter((r["at"], r["band"]) for r in fail)
        pick = []
        bycell = collections.defaultdict(list)
        for r in mk:
            bycell[(r["at"], r["band"])].append(r)
        for c, k in cells.most_common():
            pool = bycell.get(c, [])
            rnd.shuffle(pool)
            pick += pool[:k]
        rest = [r for r in mk if r not in pick]
        rnd.shuffle(rest)
        pick = (pick + rest)[:a.pilot_n]
        with open(a.pilot_out, "w") as f:
            for lab, S in (("failing", fail), ("making", pick)):
                for r in S:
                    f.write(json.dumps({"label": lab, "key": r["key"], "at": r["at"], "band": r["band"],
                                        "gain": r["gain"], "gain1": r["gain1"],
                                        "ns_u": r["ns_u"], "ns_x": r["ns_x"], **r["pilot"]}) + "\n")
        P(f"\npilot: {len(fail)} failing, {len(pick)} making positions -> {a.pilot_out}")


if __name__ == "__main__":
    main()
