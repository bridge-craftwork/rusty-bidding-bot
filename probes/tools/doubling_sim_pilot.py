#!/usr/bin/env python3
"""Can a simulation catch penalty doubles? The pilot of
docs/reviews/2026-12-05-doubling-headroom.md (ROADMAP 5.6, TOOLS 4).

    probes/tools/doubling_sim_pilot.py POS.jsonl --out RES.jsonl [-n 100] [--card 21GF-GIB]
    probes/tools/doubling_sim_pilot.py --report RES.jsonl

POS.jsonl: doubling_headroom.py --pilot-out (South's hand, the auction up
to South's call in the pass-out seat, their contract). For each position
it builds sim_script.py's script (the same knowledge conditions, its
functions) with its own averages. The main scoring is plain DD (Rick,
2026-12-05: no adjustment unless the robot's play uses the double;
bridge_deals_db shows no trick given away); the doubled candidate is also
scored with declarer making one more trick than DD when it would fail,
as a sensitivity check (`imp1`, `mp1`):

- IMP decision: the mean IMPs of doubled against undoubled, at DD and
  with the trick given away (`imps(D - U)`, `imps(D1 - U)`);
- MP decision: the chance doubling scores better minus the chance it
  scores worse (`D > U ? 1 : D < U ? -1 : 0`), at DD and with the trick.

The simulation says double when the measure is positive. Resumable: the
positions already in --out are skipped.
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


def script_for(pos, card, rbb):
    vul = VULMAP.get(pos["vul"], pos["vul"])
    a = SimpleNamespace(auction=pos["auction"], dealer=pos["dealer"], vul=vul, card=card,
                        scoring=pos["scoring"], set=None, rules=None, seat="S")
    rows = ss.explain(rbb, a, None)
    ranges = {ss.SEATS[i]: ss.seat_ranges(k) for i, k in enumerate(rows[-1]["seats"])}
    conds = {s: ss.seat_condition(s, ranges[s]) for s in ss.SEATS}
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
    return "\n".join(lines) + "\n", rows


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
        try:
            text, _rows = script_for(p, a.card, rbb)
        except SystemExit as e:
            f.write(json.dumps({**p, "error": f"explain: {e}"}) + "\n")
            continue
        with tempfile.NamedTemporaryFile("w", suffix=".dlr", delete=False) as tf:
            tf.write(text)
            path = tf.name
        r = subprocess.run([dealer3, "-q", "--stats-json", "-s", "1", "-p", str(a.n), "-g", str(a.generate),
                            "-R", threads, path], capture_output=True, text=True)
        os.unlink(path)
        if r.returncode:
            f.write(json.dumps({**p, "error": r.stderr[-400:], "script": text}) + "\n")
            continue
        st = json.loads(r.stdout)
        avg = {x["label"]: x["value"] for x in st["averages"]}
        f.write(json.dumps({**p, "sim": avg, "accepted": st["produced"], "generated": st["generated"],
                            "ms": round(1000 * (time.perf_counter() - t0))}) + "\n")
        f.flush()
        if i % 20 == 0:
            print(f"  {i}/{len(todo)} {p['label']} {avg.get('imp1')} {round(1000 * (time.perf_counter() - t0))} ms",
                  file=sys.stderr)


def report(path):
    R = [json.loads(x) for x in open(path) if x.strip()]
    ok = [r for r in R if "sim" in r and r["accepted"] >= 20]
    print(f"{len(R)} positions, {len(ok)} simulated with >= 20 deals; errors {sum('error' in r for r in R)}, "
          f"thin {sum('sim' in r and r['accepted'] < 20 for r in R)}")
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
    a = ap.parse_args()
    if a.report:
        report(a.report)
    else:
        run(a)


if __name__ == "__main__":
    main()
