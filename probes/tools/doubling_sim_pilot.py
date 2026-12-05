#!/usr/bin/env python3
"""Can a simulation catch penalty doubles? The pilot of
docs/reviews/2026-12-05-doubling-headroom.md (ROADMAP 5.6, TOOLS 4).

    probes/tools/doubling_sim_pilot.py POS.jsonl --out RES.jsonl [-n 100] [--card 21GF-GIB]
    probes/tools/doubling_sim_pilot.py --report RES.jsonl

POS.jsonl: doubling_headroom.py --pilot-out (South's hand, the auction up
to South's call in the pass-out seat, their contract). For each position
it builds sim_script.py's script (the same conditions, `--conditions
shown|ranges`, its functions) with its own averages. The main scoring is plain DD (Rick,
2026-12-05: no adjustment unless the robot's play uses the double;
bridge_deals_db shows no trick given away); the doubled candidate is also
scored with declarer making one more trick than DD when it would fail,
as a sensitivity check (`imp1`, `mp1`):

- IMP decision: the mean IMPs of doubled against undoubled, at DD and
  with the trick given away (`imps(D - U)`, `imps(D1 - U)`);
- MP decision: the chance doubling scores better minus the chance it
  scores worse (`D > U ? 1 : D < U ? -1 : 0`), at DD and with the trick.

The simulation says double when the measure is positive. With `shown`
conditions a position that deals fewer than 20 is rerun on the ranges
(`fallback` in its record; `--no-fallback` keeps the thin result).
`actual_fits` records whether each other seat's real hand meets its
condition. Resumable: the positions already in --out are skipped.
"""
import argparse
import collections
import json
import os
import subprocess
import sys
import tempfile
import time
from types import SimpleNamespace

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sim_script as ss  # noqa: E402

VULMAP = {"None": "None", "NS": "NS", "EW": "EW", "All": "All", "Both": "All", "-": "None", "Love": "None"}


def script_for(pos, card, rbb, mode="shown"):
    vul = VULMAP.get(pos["vul"], pos["vul"])
    a = SimpleNamespace(auction=pos["auction"], dealer=pos["dealer"], vul=vul, card=card,
                        scoring=pos["scoring"], set=None, rules=None, seat="S")
    rows = ss.explain(rbb, a, None)
    conds, trans = {}, {}
    for i, k in enumerate(rows[-1]["seats"]):
        s = ss.SEATS[i]
        conds[s], rec = ss.seat_conditions(s, k, mode)
        if rec is not None and s != "S":
            trans[s] = rec
    hand = ss.parse_hand(pos["hand"])
    auction = [ss.norm_call(c) for c in pos["auction"].split()]
    c = ss.parse_contract(pos["contract"], auction, pos["dealer"], "S")
    vs = {"None": set(), "NS": {"NS"}, "EW": {"EW"}, "All": {"NS", "EW"}}[vul]
    v = "vul" if ss.side(c["declarer"]) in vs else "nv"
    word = f"x{c['level']}{c['strain']}"
    t = f"tricks({ss.SEAT_WORD[c['declarer']]}, {ss.STRAIN_WORD[c['strain']]})"
    t1 = f"({t} < 13 ? {t} + 1 : 13)"
    U = f"(0 - score({v}, {word}, {t}))"
    D = f"(0 - score({v}, {word}x, {t}))"
    # the trick given away only when it would fail by DD; making stays as DD
    D1 = f"({t} < {c['level'] + 6} ? (0 - score({v}, {word}x, {t1})) : {D})"
    held = ", ".join(f"{s}{hand[s]}" for s in ss.SUITS if hand[s])
    parts = [f"{ss.SUIT_WORD[s]}(south) == 0" for s in ss.SUITS if not hand[s]]
    parts += ["(" + " and ".join(conds[s]) + ")" for s in ss.SEATS if s != "S" and conds[s]]
    acts = [f'  average "U" {U}', f'  average "D" {D}', f'  average "D1" {D1}',
            f'  average "down" ({t} < {c["level"] + 6} ? 1 : 0)']
    for tag, x in (("", D), ("1", D1)):
        acts += [f'  average "imp{tag}" imps({x} - {U})',
                 f'  average "imp2{tag}" imps({x} - {U}) * imps({x} - {U})',
                 f'  average "mp{tag}" ({x} > {U} ? 1 : ({x} < {U} ? -1 : 0))']
    lines = [f"# doubling_sim_pilot: {pos['auction']} ({pos['dealer']}, {vul}); {pos['contract']}",
             f"predeal south {held}",
             "condition " + ("\n    and ".join(parts) if parts else "1"),
             "action", ",\n".join(acts)]
    return "\n".join(lines) + "\n", conds, trans


def actual_fits(pos, conds, dealer3):
    """Does each other seat's real hand (the deal's) meet its condition?"""
    first, _, hands = pos["deal"].partition(":")
    order = [ss.SEATS[(ss.SEATS.index(first) + i) % 4] for i in range(4)]
    pre = []
    for seat, h in zip(order, hands.split()):
        hd = ss.parse_hand(h)
        pre.append(f"{ss.SEAT_WORD[seat]} " + ", ".join(f"{x}{hd[x]}" for x in ss.SUITS if hd[x]))
    acts = [f'  average "{s}" ' + ("(" + " and ".join(conds[s]) + ")" if conds[s] else "1")
            for s in ss.SEATS if s != "S"]
    text = "predeal " + " ".join(pre) + "\ncondition 1\naction\n" + ",\n".join(acts) + "\n"
    with tempfile.NamedTemporaryFile("w", suffix=".dlr", delete=False) as tf:
        tf.write(text)
        path = tf.name
    r = subprocess.run([dealer3, "-q", "--stats-json", "-s", "1", "-p", "1", path], capture_output=True, text=True)
    os.unlink(path)
    if r.returncode:
        return None
    return {x["label"]: bool(x["value"]) for x in json.loads(r.stdout)["averages"]}


def run(a):
    rbb, dealer3 = ss.find_rbb(None), ss.find_dealer(None)
    done = set()
    if os.path.exists(a.out):
        done = {json.loads(x)["key"] for x in open(a.out) if x.strip()}
    pos = [json.loads(x) for x in open(a.pos) if x.strip()]
    todo = [p for p in pos if p["key"] not in done]
    print(f"pilot: {len(todo)} positions to run ({len(done)} done)", file=sys.stderr)
    f = open(a.out, "a")
    threads = os.environ.get("RBB_CPUS", "4")
    for i, p in enumerate(todo):
        t0 = time.perf_counter()
        modes = [a.conditions] + (["ranges"] if a.conditions == "shown" and not a.no_fallback else [])
        rec = None
        for mode in modes:
            try:
                text, conds, trans = script_for(p, a.card, rbb, mode)
            except SystemExit as e:
                rec = {**p, "error": f"explain: {e}"}
                break
            with tempfile.NamedTemporaryFile("w", suffix=".dlr", delete=False) as tf:
                tf.write(text)
                path = tf.name
            r = subprocess.run([dealer3, "-q", "--stats-json", "-s", "1", "-p", str(a.n), "-g", str(a.generate),
                                "-R", threads, path], capture_output=True, text=True)
            os.unlink(path)
            if r.returncode:
                rec = {**p, "error": r.stderr[-400:], "script": text}
                break
            st = json.loads(r.stdout)
            avg = {x["label"]: x["value"] for x in st["averages"]}
            fits = actual_fits(p, conds, dealer3)
            if rec is None:
                rec = {**p, "conditions": mode, "translation": trans, "actual_fits": fits}
            else:
                # shown dealt too few: the ranges' result stands, marked
                rec["fallback"] = {"conditions": mode, "shown_accepted": rec["accepted"]}
            rec.update({"sim": avg, "accepted": st["produced"], "generated": st["generated"]})
            if st["produced"] >= 20:
                break
        rec["ms"] = round(1000 * (time.perf_counter() - t0))
        f.write(json.dumps(rec) + "\n")
        f.flush()
        if i % 20 == 0:
            print(f"  {i}/{len(todo)} {p['label']} {rec.get('sim', {}).get('imp1')} {rec['ms']} ms",
                  file=sys.stderr)


def report(path):
    R = [json.loads(x) for x in open(path) if x.strip()]
    ok = [r for r in R if "sim" in r and r["accepted"] >= 20]
    print(f"{len(R)} positions, {len(ok)} simulated with >= 20 deals; errors {sum('error' in r for r in R)}, "
          f"thin {sum('sim' in r and r['accepted'] < 20 for r in R)}; "
          f"shown dealt < 20 so the ranges stand {sum('fallback' in r for r in R)}")
    for sc in ("IMP", "MP"):
        S = [r for r in ok if r["scoring"] == sc]
        for meas in (("imp", "imp1") if sc == "IMP" else ("mp", "mp1")):
            c = collections.Counter()
            gain = collections.Counter()
            for r in S:
                say = r["sim"][meas] > 0
                c[(r["label"], say)] += 1
                c[r["label"]] += 1
                if say:
                    gain[r["label"]] += r["gain1" if meas.endswith("1") else "gain"]
            hit = c[("failing", True)] / c["failing"] if c["failing"] else 0
            fa = c[("making", True)] / c["making"] if c["making"] else 0
            print(f"{sc} {meas:5} failing {c['failing']:>3}: double {c[('failing', True)]:>3} ({hit:.0%}) "
                  f"gain {gain['failing']:+.1f}; making {c['making']:>3}: double {c[('making', True)]:>3} ({fa:.0%}) "
                  f"cost {gain['making']:+.1f}; net {gain['failing'] + gain['making']:+.1f} "
                  f"({(gain['failing'] + gain['making']) / max(1, len(S)):+.3f} a position)")
        for lab in ("failing", "making"):
            L = [r for r in S if r["label"] == lab]
            if L:
                m = sum(r["sim"]["down"] for r in L) / len(L)
                print(f"   {sc} {lab}: mean simulated P(down) {m:.2f}")
    fits = [r["actual_fits"] for r in R if r.get("actual_fits")]
    if fits:
        allfit = sum(all(v.values()) for v in fits)
        print(f"real hands meet their seats' conditions: {allfit}/{len(fits)} positions "
              f"(by seat: " + ", ".join(f"{s} {sum(v[s] for v in fits)}" for s in "WNE") + ")")
    terms = collections.Counter()
    tot = collections.Counter()
    for r in R:
        for rec in (r.get("translation") or {}).values():
            terms.update(rec["terms"])
            tot.update({k: rec[k] for k in ("clauses", "translated", "partial", "fell_back")})
    if tot:
        print(f"shown clauses: {dict(tot)}; fell back on {dict(terms)}")
    ms = [r["ms"] for r in ok]
    if ms:
        print(f"ms a position: mean {sum(ms) / len(ms):.0f}, total {sum(ms) / 1000:.0f} s")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("pos", nargs="?")
    ap.add_argument("--out")
    ap.add_argument("--report")
    ap.add_argument("-n", type=int, default=100)
    ap.add_argument("--generate", type=int, default=2_000_000)
    ap.add_argument("--card", default="21GF-GIB")
    ap.add_argument("--conditions", choices=["shown", "ranges"], default="shown",
                    help="sim_script's conditions: shown (translated, ranges as pre-filter) or ranges")
    ap.add_argument("--no-fallback", action="store_true",
                    help="with shown: do not rerun with the ranges when shown deals fewer than 20")
    a = ap.parse_args()
    if a.report:
        report(a.report)
    else:
        run(a)


if __name__ == "__main__":
    main()
