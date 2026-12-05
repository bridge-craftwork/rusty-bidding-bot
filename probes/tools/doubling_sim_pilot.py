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
condition, and `excluded_by`, for each seat whose hand does not, the first
call after which the seat's condition excludes it (its caller, call, rule
and explanation) and the clauses of that condition the hand fails.
Resumable: the positions already in --out are skipped.

**Reading the seats as Brill** (section 6b): `--card` is every seat's
card, `--ew-card` the opponents' (default `--card`); in the dailies Rusty
plays the Brill card too, so `--card Brill` reads all four seats as
Brill. `--notes` feeds each opponent's `[Note]` from the field PBN (Brill's
explanation of its call) as its announced meaning, heard by South
(partner's are never read); `clean_note` keeps the explanation and drops
the example deal (`Board: n, Hand: ...`), the `[...]` formula, `{tags}`
and the default's boilerplate.
"""
import argparse
import collections
import json
import os
import re
import subprocess
import sys
import tempfile
import time
from types import SimpleNamespace

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sim_script as ss  # noqa: E402

DEFAULT_BRILL = os.path.expanduser("~/Library/Application Support/launchd-jobs/brill-daily/repo/.rbb-cache/brill")
# Rusty's boards in the period (section 3): the "a board" denominators
BOARDS = {"IMP": 926, "MP": 928}
THRESHOLDS = {"imp": (0, 2), "mp": (0, 0.4, 0.6), "imp1": (0,), "mp1": (0,)}

VULMAP = {"None": "None", "NS": "NS", "EW": "EW", "All": "All", "Both": "All", "-": "None", "Love": "None"}


def clean_note(text):
    """Brill's note on a call as a meaning to hear: the explanation, without
    the example deal, the formula in brackets or the default's boilerplate."""
    if not text or text == "?":
        return ""
    t = re.sub(r"\[[^\]]*\]", " ", text)                 # [formula], [MS=...]
    t = re.sub(r"\bBoard:\s*\S+,?", " ", t)
    t = re.sub(r"\bHand:\s*[AKQJT2-9x.-]*\s*(\([A-Za-z]+\))?", " ", t)
    t = re.sub(r"Default, when no other bid found", " ", t)
    t = re.sub(r"Inferred in ProcessBid\s*(\([^)]*\))?", " ", t)
    t = re.sub(r"\{[^}]*\}", " ", t)                       # {Splinter}: a tag
    parts = [" ".join(x.split()).strip(" ,;") for x in t.split("::")]
    # "NOT (Comb. Pts >= 32 & ...)": a partnership total denied, not the hand
    return " :: ".join(x for x in parts if x and not x.startswith("NOT "))


def load_notes(brill):
    """key -> [(call, note)] of Rusty's own table, from the field PBNs."""
    import contextlib
    import io

    import brill_field as bf
    with contextlib.redirect_stderr(io.StringIO()):
        tables, _, _ = bf.load_tables(brill, None, None)
    return {"|".join(t["key"]): t["calls"] for t in tables if t["south"] == bf.US}


def meanings_for(pos, calls):
    """The opponents' cleaned notes aligned with the auction (partner's and
    ours left empty), or None when the table's calls do not match."""
    auction = [ss.norm_call(c) for c in pos["auction"].split()]
    if calls is None or [ss.norm_call(c) for c, _ in calls[:len(auction)]] != auction:
        return None
    return [clean_note(note) if ss.seat_of(pos["dealer"], i) in "EW" else ""
            for i, (_, note) in enumerate(calls[:len(auction)])]


def explain_rows(pos, card, rbb, ew_card=None, meanings=None):
    vul = VULMAP.get(pos["vul"], pos["vul"])
    a = SimpleNamespace(auction=pos["auction"], dealer=pos["dealer"], vul=vul, card=card, ew_card=ew_card,
                        scoring=pos["scoring"], set=None, rules=None, seat="S")
    m = json.dumps(meanings) if meanings and any(meanings) else None
    return ss.explain(rbb, a, m)


def script_for(pos, card, rbb, mode="shown", ew_card=None, meanings=None):
    vul = VULMAP.get(pos["vul"], pos["vul"])
    rows = explain_rows(pos, card, rbb, ew_card, meanings)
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
    return "\n".join(lines) + "\n", conds, trans, rows


def real_predeal(pos):
    first, _, hands = pos["deal"].partition(":")
    order = [ss.SEATS[(ss.SEATS.index(first) + i) % 4] for i in range(4)]
    pre = []
    for seat, h in zip(order, hands.split()):
        hd = ss.parse_hand(h)
        pre.append(f"{ss.SEAT_WORD[seat]} " + ", ".join(f"{x}{hd[x]}" for x in ss.SUITS if hd[x]))
    return "predeal " + " ".join(pre)


def eval_real(pos, labelled, dealer3):
    """Each (label, expression) on the real deal: {label: bool}."""
    if not labelled:
        return {}
    acts = [f'  average "{lab}" ({e})' for lab, e in labelled]
    text = real_predeal(pos) + "\ncondition 1\naction\n" + ",\n".join(acts) + "\n"
    with tempfile.NamedTemporaryFile("w", suffix=".dlr", delete=False) as tf:
        tf.write(text)
        path = tf.name
    r = subprocess.run([dealer3, "-q", "--stats-json", "-s", "1", "-p", "1", path], capture_output=True, text=True)
    os.unlink(path)
    if r.returncode:
        return None
    return {x["label"]: bool(x["value"]) for x in json.loads(r.stdout)["averages"]}


def excluded_by(pos, rows, mode, fits, dealer3):
    """For each seat whose real hand misses its final condition: the first
    call after which its condition excludes the hand, and the clauses
    (ranges or `shown`) of that condition the hand fails."""
    bad = [s for s, ok in (fits or {}).items() if not ok]
    if not bad:
        return {}
    lab = []
    for i, row in enumerate(rows):
        for s in bad:
            c, _ = ss.seat_conditions(s, row["seats"][ss.SEATS.index(s)], mode)
            lab.append((f"{i}|{s}", " and ".join(c) if c else "1"))
    v = eval_real(pos, lab, dealer3) or {}
    calls = pos["auction"].split()
    out = {}
    for s in bad:
        i = next((i for i in range(len(rows)) if not v.get(f"{i}|{s}", True)), None)
        if i is None:
            continue
        st = rows[i]["step"]
        rule = st.get("rule") or {}
        k = rows[i]["seats"][ss.SEATS.index(s)]
        ranges = ss.seat_condition(s, ss.seat_ranges(k))
        tr = ss.ShownTranslator(s)
        shown = [(text, tr.clause(text)[0]) for text in ((k.get("shown") or []) if mode == "shown" else [])]
        lab2 = [(f"r{j}", e) for j, e in enumerate(ranges)] + [(f"s{j}", e) for j, (_, e) in enumerate(shown)]
        v2 = eval_real(pos, lab2, dealer3) or {}
        fails = [ranges[j] for j in range(len(ranges)) if not v2.get(f"r{j}", True)] + \
                [shown[j][0] for j in range(len(shown)) if not v2.get(f"s{j}", True)]
        caller = st["caller"][0]
        out[s] = {"at": i, "caller": caller, "call": calls[i] if i < len(calls) else "?",
                  "own_call": caller == s, "explanation": st.get("explanation"),
                  "rule": f"{rule.get('file', '-')}:{rule.get('line', '')}" if rule else "-",
                  "prefix": " ".join(calls[:i + 1]), "fails": fails[:6]}
    return out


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
    notes = load_notes(a.brill) if a.notes else {}
    for i, p in enumerate(todo):
        t0 = time.perf_counter()
        modes = [a.conditions] + (["ranges"] if a.conditions == "shown" and not a.no_fallback else [])
        rec = None
        meanings = meanings_for(p, notes.get(p["key"])) if a.notes else None
        for mode in modes:
            try:
                text, conds, trans, rows = script_for(p, a.card, rbb, mode, a.ew_card, meanings)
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
                rec = {**p, "conditions": mode, "card": a.card, "ew_card": a.ew_card or a.card,
                       "meanings": meanings, "translation": trans, "actual_fits": fits,
                       "excluded_by": excluded_by(p, rows, mode, fits, dealer3)}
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
            g = "gain1" if meas.endswith("1") else "gain"
            nf = sum(r["label"] == "failing" for r in S)
            nm = sum(r["label"] == "making" for r in S)
            for th in THRESHOLDS[meas]:
                hit = [r for r in S if r["label"] == "failing" and r["sim"][meas] > th]
                fa = [r for r in S if r["label"] == "making" and r["sim"][meas] > th]
                net = sum(r[g] for r in hit + fa)
                print(f"   {sc} {meas} > {th}: hit {len(hit)}/{nf} ({len(hit) / max(1, nf):.0%}), "
                      f"false alarm {len(fa)}/{nm} ({len(fa) / max(1, nm):.0%}), net {net:+.1f}, "
                      f"{net / BOARDS[sc]:+.3f} a board ({BOARDS[sc]} boards)")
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
    thin = [r for r in R if "fallback" in r or ("sim" in r and r["accepted"] < 20)]
    if thin:
        print(f"dealt fewer than 20 with their conditions: {len(thin)}: " +
              ", ".join(f"{r['key']} ({r['fallback']['shown_accepted'] if 'fallback' in r else r['accepted']})"
                        for r in thin))
    kinds = collections.Counter()
    exs = collections.defaultdict(list)
    for r in R:
        for s, e in (r.get("excluded_by") or {}).items():
            k = (e["rule"], e["explanation"], "own call" if e["own_call"] else f"at {e['caller']}'s call")
            kinds[k] += 1
            if len(exs[k]) < 3:
                exs[k].append(f"{r['key']} {s} {r['deal']} | {e['prefix']} | fails {e['fails'][:2]}")
    if kinds:
        print(f"real hands excluded, by the call that excluded them ({sum(kinds.values())} seats):")
        for k, n in kinds.most_common(12):
            print(f"  {n:3}  {k[0]}  {k[1]!r} ({k[2]})")
            for x in exs[k]:
                print(f"         {x}")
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
    ap.add_argument("--card", default="21GF-GIB", help="every seat's card (North-South's with --ew-card)")
    ap.add_argument("--ew-card", help="the opponents' card (default --card)")
    ap.add_argument("--notes", action="store_true",
                    help="hear each opponent's field-PBN note (Brill's explanation) as its meaning")
    ap.add_argument("--brill", default=DEFAULT_BRILL, help="the field PBNs, <day>/*-field.pbn")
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
