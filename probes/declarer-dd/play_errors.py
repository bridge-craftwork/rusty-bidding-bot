#!/usr/bin/env python3
"""Per-card DD errors from `bridge-solver --play` output.

Each played card's cost (tricks it gave away against the best card at that
turn, from the [DoubleDummyPlay] section) is charged to its side: declarer
or dummy -> declarer (declarer plays both hands), the opening lead
separately, every later defender card -> defence. Per board: errors (cards
that cost >= 1) and tricks lost, by side. A board's DD result before the
lead plus the defence's tricks lost minus declarer's equals the DD value
at the last recorded card; the rest to the actual result is the claim (or
the unrecorded end of play).

    python3 probes/declarer-dd/play_errors.py expert ANNOTATED.pbn META.json --out e.json
    python3 probes/declarer-dd/play_errors.py brill ANNOTATED.pbn --out b.json
"""

import argparse
import collections
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import ddstats as S  # noqa: E402

SEATS = "NESW"
RANKS = "23456789TJQKA"
COST = {c: i for i, c in enumerate("0123456789abcd")}


def records(path):
    """Yield (tags, sections) for each game: sections name -> list of lines."""
    tags, secs, cur = {}, collections.defaultdict(list), None
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.rstrip("\n")
        if line.startswith("%"):
            continue
        m = re.match(r'\[(\w+) "(.*)"\]', line)
        if m:
            if m[1] in ("Event", "Board") and "Play" in tags and m[1] in tags:
                yield tags, secs
                tags, secs = {}, collections.defaultdict(list)
            if m[1] == "Event" and "Board" in tags and "Play" in tags:
                yield tags, secs
                tags, secs = {}, collections.defaultdict(list)
            tags[m[1]] = m[2]
            cur = m[1]
            continue
        if line.strip() and cur:
            secs[cur].append(line)
    if tags:
        yield tags, secs


def deal_hands(text):
    first, _, rest = text.partition(":")
    out = {}
    for i, h in enumerate(rest.split()):
        seat = SEATS[(SEATS.index(first) + i) % 4]
        out[seat] = {s: sorted(cards, key=lambda r: -RANKS.index(r)) for s, cards in zip("SHDC", h.split("."))}
    return out


def dd_start(tags, secs, decl, strain):
    """Declarer's DD tricks in the strain from OptimumResultTable."""
    for line in secs.get("OptimumResultTable", []):
        p = line.split()
        if len(p) == 3 and p[0] == decl and p[1] in ("NT" if strain == "N" else strain,):
            return int(p[2])
    return None


def analyse(tags, secs):
    decl = tags.get("Declarer", "")
    m = re.fullmatch(r"([1-7])(NT|S|H|D|C)(XX|X)?", tags.get("Contract", "").upper())
    if decl not in SEATS or not m or "DoubleDummyPlay" not in secs:
        return None
    strain = m[2][0]
    hands = deal_hands(tags["Deal"])
    leader = tags["Play"]
    cols = [SEATS[(SEATS.index(leader) + i) % 4] for i in range(4)]
    cards = []
    for line in secs["Play"]:
        toks = [t for t in line.split() if not t.startswith("{")]
        toks = [t for t in toks if t not in ("*", "+")]
        cards += (toks + ["-"] * 4)[:4]
    entries = " ".join(secs["DoubleDummyPlay"]).split()
    side = {decl, SEATS[(SEATS.index(decl) + 2) % 4]}
    res = {"lead": [0, 0], "decl": [0, 0], "def": [0, 0], "cards": 0, "decl_cards": 0, "def_cards": 0,
           "costs": []}
    rest_zero = False
    for k, c in enumerate(cards):
        if c == "-" or len(c) != 2:
            break
        seat = cols[k % 4]
        if rest_zero:
            e = "*"
        elif k < len(entries):
            e = entries[k]
        else:
            break
        if e == "*+":
            rest_zero, e = True, "*"
        suit, rank = c[0].upper(), c[1].upper()
        if e == "-":
            hands[seat][suit].remove(rank)
            continue
        if e == "*":
            cost = 0
        else:
            groups = e.split(".")
            g = groups["SHDC".index(suit)]
            idx = hands[seat][suit].index(rank)
            ch = g[idx]
            if ch == "?":
                hands[seat][suit].remove(rank)
                continue
            cost = COST[ch]
        hands[seat][suit].remove(rank)
        res["cards"] += 1
        who = "lead" if k == 0 else ("decl" if seat in side else "def")
        if who == "decl":
            res["decl_cards"] += 1
        elif who == "def":
            res["def_cards"] += 1
        if cost:
            res[who][0] += 1
            res[who][1] += cost
            res.setdefault("seat_lost", {}).setdefault((who, seat), 0)
            res["seat_lost"][(who, seat)] += cost
            res["costs"].append((k // 4 + 1, who, cost))
    res["level"], res["strain"], res["dbl"] = int(m[1]), strain, {None: 0, "X": 1, "XX": 2}[m[3]]
    res["decl_seat"] = decl
    res["dd0"] = dd_start(tags, secs, decl, strain)
    r = tags.get("Result", "")
    res["tricks"] = int(r) if r.isdigit() else None
    return res


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("kind", choices=["expert", "brill"])
    ap.add_argument("pbn")
    ap.add_argument("meta", nargs="?")
    ap.add_argument("--out")
    a = ap.parse_args()
    meta = json.load(open(a.meta)) if a.meta else {}
    sp = None
    if a.kind == "brill":
        sys.path.insert(0, os.path.join(HERE, "..", "tools"))
        import brill_field as bf
        from brill_delta import group_of
        mc = bf.main_checkout()
        tables, _, _ = bf.load_tables(os.path.join(mc, ".rbb-cache", "brill"), None, None)
        dd, _ = bf.load_dd(tables, os.path.join(mc, ".rbb-cache", "dd.jsonl"), None)
        sp, _, _ = bf.speed(bf.score_tables(tables, dd))
    acc = collections.defaultdict(lambda: collections.defaultdict(list))
    by_trick = collections.defaultdict(lambda: collections.Counter())
    n = skipped = 0
    for tags, secs in records(a.pbn):
        r = analyse(tags, secs)
        if r is None:
            skipped += 1
            continue
        n += 1
        ct = S.ctype(r["level"], r["strain"])
        vul_s = tags.get("Vulnerable", "None")
        vul = vul_s in ("All", "Both") or (vul_s in ("NS", "EW") and r["decl_seat"] in vul_s)
        keys = [("all", "all"), ("contract type", ct), ("strain", S.sclass(r["strain"])),
                ("doubled", "doubled" if r["dbl"] else "undoubled"),
                ("declarer vulnerable", "vul" if vul else "not vul")]
        if a.kind == "expert":
            m = meta.get(tags.get("Event"), {})
            keys += [("auction", m.get("comp", "?")), ("source", m.get("source", "?")),
                     ("event tier", m.get("tier", "?"))]
            whos = ["experts"]
        else:
            south = tags.get("South", "")
            g = group_of(south, sp)
            # NS declares: the entrant plays declarer; EW declares: Brill robot
            # declares, the entrant defends with a Brill robot North.
            if r["decl_seat"] in "NS":
                whos = [f"{g} declares"]
            else:
                whos = [f"Brill robot declares vs {g}"]
            whos.append("all tables")
        played_all = r["cards"] >= 52
        full = r["dd0"] is not None and r["tricks"] is not None
        resid = (r["tricks"] - (r["dd0"] + r["def"][1] + r["lead"][1] - r["decl"][1])) if full else None
        for w in whos:
            for k in keys:
                d = acc[(w,) + k]
                d["decl_err"].append(r["decl"][0])
                d["decl_lost"].append(r["decl"][1])
                d["def_err"].append(r["def"][0])
                d["def_lost"].append(r["def"][1])
                d["lead_err"].append(r["lead"][0])
                d["lead_lost"].append(r["lead"][1])
                d["net"].append(r["def"][1] + r["lead"][1] - r["decl"][1])
                d["cards"].append(r["cards"])
                d["decl_cards"].append(r["decl_cards"])
                d["def_cards"].append(r["def_cards"])
                if a.kind == "brill" and r["decl_seat"] in "EW":
                    sl = r.get("seat_lost", {})
                    d["entrant_def_lost"].append(sl.get(("def", "S"), 0))
                    d["brill_partner_def_lost"].append(sl.get(("def", "N"), 0))
                    if r["decl_seat"] == "E":
                        d["entrant_lead_lost"].append(r["lead"][1])
                    else:
                        d["brill_partner_lead_lost"].append(r["lead"][1])
                if resid is not None:
                    d["claim_resid"].append(resid)
                    d["actual_minus_dd"].append(r["tricks"] - r["dd0"])
            for t, who, cost in r["costs"]:
                by_trick[(w, who)][t] += cost
    out = {"boards": n, "skipped": skipped, "groups": {}, "by_trick": {}}
    for key, d in acc.items():
        out["groups"]["|".join(key)] = {k: S.stats(v) for k, v in d.items()}
    for (w, who), c in by_trick.items():
        out["by_trick"][f"{w}|{who}"] = {str(t): v for t, v in sorted(c.items())}
    P = print
    P(f"{n} boards analysed, {skipped} skipped")
    for key in sorted(out["groups"], key=lambda k: (k.split("|")[0], k.split("|")[1] != "all", k)):
        g = out["groups"][key]
        P(f"{key:50} n={g['net']['n']:5} decl err {g['decl_err']['mean']:.3f} lost {S.fmt(g['decl_lost'])} | "
          f"lead err {g['lead_err']['mean']:.3f} lost {g['lead_lost']['mean']:.3f} | "
          f"def err {g['def_err']['mean']:.3f} lost {S.fmt(g['def_lost'])} | net {g['net']['mean']:+.3f}"
          + (f" | claim {g['claim_resid']['mean']:+.3f} act-DD {g['actual_minus_dd']['mean']:+.3f}"
             if g.get('claim_resid', {}).get('n') else ""))
    if a.out:
        json.dump(out, open(a.out, "w"), indent=1)


if __name__ == "__main__":
    main()
