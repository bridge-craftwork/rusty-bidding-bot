#!/usr/bin/env python3
"""Simulation for one decision, offline: the dealer3 script generator
(ROADMAP 5.6 Phase B step 1, docs/TOOLS.md section 4). No engine change.

Given a position (our hand, the auction, dealer, vulnerability, card, our
seat) and the candidate final contracts, it

1. asks `rbb explain-auction --json` what every seat has shown after the
   auction (and again with `--meanings`, when given, to see which
   opponents' explanations changed our reading);
2. writes a dealer3 script: `predeal` our hand; one condition per other
   seat from its shown ranges (HCP, each suit's length, balanced when
   known), ANDed with any `--fragment-cond` for that seat; an `average`
   per candidate of its score undoubled, doubled (`x4Sx`) and doubled
   only when it fails; the IMP difference of each candidate against the
   first, and its square (for the standard error);
3. runs it with dealer3 (`../dealer3/target/release/dealer -q
   --stats-json`: `rbb deal run` only writes PBN, so it cannot report
   `average`), and prints JSON: per candidate the mean scores, the IMP
   difference against the first with its standard error, the deals
   generated and accepted, the acceptance rate, and ms.

Scores are to our side (a contract the opponents declare counts negative).
`--p P` adds the doubling chance: a failing contract scores
`P * doubled + (1 - P) * undoubled` (TOOLS 2.2).

Example (the help-suit game try, TOOLS 4):

    probes/tools/sim_script.py --hand AKJ32.5.AQ4.K932 --seat N \\
        --auction "1S P 2S P 3H P" --dealer N --card 21GF-GIB \\
        --contracts 4S,3S -n 50

A candidate is `4S`, `4Sx` (doubled), or `4S:N` with its declarer;
without one, the declarer is the first seat of the candidate's side that
named the strain in the auction, else our seat (for an opponents'
contract name the declarer: `4H:E`).

**Known limitation (not fixed here).** The knowledge view keeps each suit
as its own range and loses the relations and exclusions between them: a
1D opener reads 3-8 diamonds with clubs 0-6, which admits longer clubs, a
five-card major and a balanced 15-17. Where a call's real conditions
matter, add the PBS dealer fragment that defines it (Rick, 2026-12-05):

    --fragment Predict-Opening-1-Bid-North --fragment-cond N=oneDiamond

A fragment is a file, or a name in ../Practice-Bidding-Scenarios/script/;
its text goes in ahead of the conditions, and the condition is ANDed with
the seat's knowledge (fragments are written for a fixed seat: pick the
file for the seat you condition). Every seat's source is recorded in the
JSON (`sources`): `knowledge`, `meanings` (their announced explanation
changed our reading of that seat), and `fragment:<name>`.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
SEATS = "NESW"
SEAT_WORD = {"N": "north", "E": "east", "S": "south", "W": "west"}
SUITS = "SHDC"  # our order; the knowledge view's `len` is C, D, H, S
LEN_INDEX = {"C": 0, "D": 1, "H": 2, "S": 3}
SUIT_WORD = {"S": "spades", "H": "hearts", "D": "diamonds", "C": "clubs"}
STRAIN_WORD = {**SUIT_WORD, "N": "notrumps"}
CALL_STRAIN = re.compile(r"^([1-7])(NT|N|S|H|D|C)$", re.I)
CONTRACT_RE = re.compile(r"^([1-7])(NT|N|S|H|D|C)(x{0,2})(?::([NESW]))?$", re.I)


def main_checkout() -> Path:
    try:
        common = subprocess.run(
            ["git", "-C", str(REPO), "rev-parse", "--path-format=absolute", "--git-common-dir"],
            check=True, capture_output=True, text=True,
        ).stdout.strip()
        return Path(common).parent
    except (subprocess.CalledProcessError, FileNotFoundError):
        return REPO


def find_rbb(arg: str | None) -> str:
    for c in [arg, REPO / "target/release/rbb", main_checkout() / "target/release/rbb"]:
        if c and Path(c).exists():
            return str(c)
    sys.exit("sim_script: no rbb binary; ./dev-build.sh build --release -p rbb-cli")


def find_dealer(arg: str | None) -> str:
    cands = [arg, os.environ.get("DEALER3"), main_checkout().parent / "dealer3/target/release/dealer"]
    for c in cands:
        if c and Path(c).exists():
            return str(c)
    sys.exit("sim_script: no dealer3 binary (../dealer3/target/release/dealer, or --dealer3 / $DEALER3)")


def seat_of(dealer: str, i: int) -> str:
    return SEATS[(SEATS.index(dealer) + i) % 4]


def side(seat: str) -> str:
    return "NS" if seat in "NS" else "EW"


def norm_call(c: str) -> str:
    c = c.strip()
    u = c.upper()
    if u in ("P", "PASS"):
        return "Pass"
    if u in ("X", "DBL"):
        return "X"
    if u in ("XX", "RDBL"):
        return "XX"
    m = CALL_STRAIN.match(c)
    if m:
        return m.group(1) + ("N" if m.group(2).upper() in ("N", "NT") else m.group(2).upper())
    return c


def parse_hand(h: str) -> dict[str, str]:
    parts = h.split(".")
    if len(parts) != 4:
        sys.exit(f"sim_script: hand {h!r} is not S.H.D.C")
    out = {}
    for s, p in zip(SUITS, parts):
        p = p.upper().replace("10", "T")
        out[s] = "" if p in ("-", "") else p
    if sum(len(v) for v in out.values()) != 13:
        sys.exit(f"sim_script: hand {h!r} does not hold 13 cards")
    return out


def parse_contract(spec: str, auction: list[str], dealer: str, our: str) -> dict:
    m = CONTRACT_RE.match(spec.strip())
    if not m:
        sys.exit(f"sim_script: contract {spec!r} is not like 4S, 3NTx or 4H:E")
    level, strain = int(m.group(1)), m.group(2).upper()
    strain = "N" if strain in ("N", "NT") else strain
    dbl = m.group(3).lower()
    decl = m.group(4).upper() if m.group(4) else None
    if decl is None:
        for i, c in enumerate(auction):
            s = seat_of(dealer, i)
            mm = CALL_STRAIN.match(c)
            if side(s) == side(our) and mm and ("N" if mm.group(2).upper() in ("N", "NT") else mm.group(2).upper()) == strain:
                decl = s
                break
        decl = decl or our
    return {"name": spec.strip(), "level": level, "strain": strain, "doubled": dbl, "declarer": decl}


def explain(rbb: str, a, meanings: str | None) -> list[dict]:
    cmd = [rbb, "explain-auction", "--json", "-a", a.auction, "-d", a.dealer, "-v", a.vul,
           "-c", a.card, "-s", a.scoring]
    for s in a.set or []:
        cmd += ["--set", s]
    if a.rules:
        cmd += ["--rules", a.rules]
    if meanings:
        cmd += ["--meanings", meanings, "--heard-by", a.seat]
    p = subprocess.run(cmd, capture_output=True, text=True)
    if p.returncode:
        sys.exit(f"sim_script: explain-auction failed:\n{p.stderr}")
    rows = json.loads(p.stdout)
    if not rows:
        sys.exit("sim_script: explain-auction returned no rows (empty auction?)")
    return rows


def seat_ranges(k: dict) -> dict:
    return {
        "hcp": (k["hcp"]["lo"], k["hcp"]["hi"]),
        "len": {s: (k["len"][LEN_INDEX[s]]["lo"], k["len"][LEN_INDEX[s]]["hi"]) for s in SUITS},
        "balanced": k.get("balanced", "Unknown"),
    }


def seat_condition(seat: str, r: dict) -> list[str]:
    w = SEAT_WORD[seat]
    out = []
    lo, hi = r["hcp"]
    if lo > 0:
        out.append(f"hcp({w}) >= {lo}")
    if hi < 37:
        out.append(f"hcp({w}) <= {hi}")
    for s in SUITS:
        lo, hi = r["len"][s]
        if lo > 0:
            out.append(f"{SUIT_WORD[s]}({w}) >= {lo}")
        if hi < 13:
            out.append(f"{SUIT_WORD[s]}({w}) <= {hi}")
    bal = f"shape({w}, any 4333 + any 4432 + any 5332)"
    if r["balanced"] == "True":
        out.append(bal)
    elif r["balanced"] == "False":
        out.append(f"not {bal}")
    return out


def fragment_text(spec: str) -> tuple[str, str]:
    p = Path(spec)
    if not p.exists():
        p = main_checkout().parent / "Practice-Bidding-Scenarios/script" / spec
    if not p.exists():
        sys.exit(f"sim_script: fragment {spec!r} not found (a file or a name in PBS script/)")
    return p.name, p.read_text()


def score_expr(c: dict, vul_sides: set[str], dbl: str | None = None) -> str:
    """dealer3 score of the contract to its declarer."""
    v = "vul" if side(c["declarer"]) in vul_sides else "nv"
    d = c["doubled"] if dbl is None else dbl
    word = f"x{c['level']}{c['strain']}{d}"
    return f"score({v}, {word}, tricks({SEAT_WORD[c['declarer']]}, {STRAIN_WORD[c['strain']]}))"


def our_score(c: dict, our: str, vul_sides: set[str], dbl: str | None = None) -> str:
    e = score_expr(c, vul_sides, dbl)
    return e if side(c["declarer"]) == side(our) else f"(0 - {e})"


def down_doubled(c: dict, our: str, vul_sides: set[str]) -> str:
    """Doubled only when it fails (undoubled when it makes)."""
    t = f"tricks({SEAT_WORD[c['declarer']]}, {STRAIN_WORD[c['strain']]})"
    plain = score_expr(c, vul_sides, c["doubled"])
    dbl = score_expr(c, vul_sides, c["doubled"] or "x")
    e = f"({t} < {c['level'] + 6} ? {dbl} : {plain})"
    return e if side(c["declarer"]) == side(our) else f"(0 - {e})"


def build_script(a, hand, cands, conds, fragments, vul_sides) -> str:
    us = SEAT_WORD[a.seat]
    lines = [
        "# Generated by probes/tools/sim_script.py (ROADMAP 5.6, TOOLS 4)",
        f"# auction: {a.auction} (dealer {a.dealer}, vul {a.vul}, card {a.card}); we are {a.seat}",
        f"# candidates: {', '.join(c['name'] + ' by ' + c['declarer'] for c in cands)}",
        "",
    ]
    for name, text in fragments:
        lines += [f"# ---- fragment {name} ----", text.rstrip(), f"# ---- end {name} ----", ""]
    held = ", ".join(f"{s}{hand[s]}" for s in SUITS if hand[s])
    lines.append(f"predeal {us} {held}")
    parts = []
    for s in SUITS:  # a void: predeal leaves it open, so pin our lengths
        if not hand[s]:
            parts.append(f"{SUIT_WORD[s]}({us}) == 0")
    for seat in SEATS:
        if seat != a.seat and conds[seat]:
            parts.append("(" + " and ".join(conds[seat]) + ")")
    lines.append("condition " + ("\n    and ".join(parts) if parts else "1"))
    lines.append("action")
    acts = []
    for c in cands:
        acts.append(f'  average "{c["name"]}" {our_score(c, a.seat, vul_sides)}')
        acts.append(f'  average "{c["name"]} dbl" {our_score(c, a.seat, vul_sides, c["doubled"] or "x")}')
        acts.append(f'  average "{c["name"]} dbl-if-down" {down_doubled(c, a.seat, vul_sides)}')
    base = cands[0]
    for c in cands[1:]:
        for tag, f in (("", our_score), (" dbl-if-down", down_doubled)):
            diff = f"imps({f(base, a.seat, vul_sides)} - {f(c, a.seat, vul_sides)})"
            acts.append(f'  average "imps {base["name"]}-{c["name"]}{tag}" {diff}')
            acts.append(f'  average "imps2 {base["name"]}-{c["name"]}{tag}" {diff} * {diff}')
    lines.append(",\n".join(acts))
    return "\n".join(lines) + "\n"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--hand", required=True, help="our hand, S.H.D.C")
    ap.add_argument("--seat", required=True, choices=list(SEATS), help="our seat")
    ap.add_argument("-a", "--auction", required=True, help='the calls so far, "1S P 2S P 3H P"')
    ap.add_argument("-d", "--dealer", default="N", choices=list(SEATS))
    ap.add_argument("-v", "--vul", default="None", choices=["None", "NS", "EW", "All"])
    ap.add_argument("-s", "--scoring", default="IMP", choices=["IMP", "MP"])
    ap.add_argument("-c", "--card", default="21GF-DEFAULT")
    ap.add_argument("--set", action="append", help="card change, path=value (repeatable)")
    ap.add_argument("--rules", help="rules for explain-auction (default: compiled in)")
    ap.add_argument("--contracts", required=True, help="candidates, comma-separated: 4S,3S or 4H:E,4Sx")
    ap.add_argument("--meanings", help="the opponents' announced meanings, a JSON array aligned with the auction")
    ap.add_argument("--fragment", action="append", default=[], help="a dealer fragment file or PBS script name")
    ap.add_argument("--fragment-cond", action="append", default=[], metavar="SEAT=EXPR",
                    help="a condition for a seat, ANDed with its knowledge (uses the fragments' names)")
    ap.add_argument("--p", type=float, help="the opponents' doubling chance of a failing contract")
    ap.add_argument("-n", "--samples", type=int, default=50)
    ap.add_argument("--generate", type=int, default=2_000_000, help="deals dealer3 may look at")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--threads", type=int, default=int(os.environ.get("RBB_CPUS", "4")))
    ap.add_argument("--rbb"), ap.add_argument("--dealer3")
    ap.add_argument("--script-out", help="keep the script here")
    ap.add_argument("--print-script", action="store_true", help="print the script and stop")
    a = ap.parse_args()

    t0 = time.perf_counter()
    rbb, dealer3 = find_rbb(a.rbb), find_dealer(a.dealer3)
    a.dealer, a.seat = a.dealer.upper(), a.seat.upper()
    auction = [norm_call(c) for c in a.auction.split()]
    hand = parse_hand(a.hand)
    cands = [parse_contract(c, auction, a.dealer, a.seat) for c in a.contracts.split(",") if c.strip()]
    if len(cands) < 2:
        sys.exit("sim_script: give at least two candidates")
    vul_sides = {"None": set(), "NS": {"NS"}, "EW": {"EW"}, "All": {"NS", "EW"}}[a.vul]

    rows = explain(rbb, a, None)
    ranges = {SEATS[i]: seat_ranges(k) for i, k in enumerate(rows[-1]["seats"])}
    sources = {s: ["knowledge"] for s in SEATS if s != a.seat}
    if a.meanings:
        heard = explain(rbb, a, a.meanings)
        hr = {SEATS[i]: seat_ranges(k) for i, k in enumerate(heard[-1]["seats"])}
        for s in SEATS:
            if s != a.seat and side(s) != side(a.seat):
                if hr[s] != ranges[s]:
                    sources[s] = ["meanings"]
                ranges[s] = hr[s]
    t_explain = time.perf_counter() - t0

    conds = {s: seat_condition(s, ranges[s]) for s in SEATS}
    fragments = [fragment_text(f) for f in a.fragment]
    for fc in a.fragment_cond:
        seat, _, expr = fc.partition("=")
        seat = seat.strip().upper()[:1]
        if seat not in SEATS or not expr.strip() or seat == a.seat:
            sys.exit(f"sim_script: --fragment-cond {fc!r} is not SEAT=EXPR for another seat")
        conds[seat].append(f"({expr.strip()})")
        sources[seat].append("fragment:" + ",".join(n for n, _ in fragments) + f" ({expr.strip()})")

    script = build_script(a, hand, cands, conds, fragments, vul_sides)
    if a.print_script:
        print(script)
        return 0
    tmpdir = None
    if a.script_out:
        path = Path(a.script_out)
        path.write_text(script)
    else:
        tmpdir = tempfile.mkdtemp(prefix="sim_script-")
        path = Path(tmpdir) / "decision.dlr"
        path.write_text(script)

    t1 = time.perf_counter()
    p = subprocess.run(
        [dealer3, "-q", "--stats-json", "-s", str(a.seed), "-p", str(a.samples),
         "-g", str(a.generate), "-R", str(a.threads), str(path)],
        capture_output=True, text=True,
    )
    t_deal = time.perf_counter() - t1
    if tmpdir:
        shutil.rmtree(tmpdir, ignore_errors=True)
    if p.returncode:
        sys.exit(f"sim_script: dealer3 failed:\n{p.stderr}\n--- script ---\n{script}")
    stats = json.loads(p.stdout)
    avg = {x["label"]: x["value"] for x in stats["averages"]}
    n = stats["produced"]

    out_c = []
    for c in cands:
        u, d, dd = avg.get(c["name"]), avg.get(c["name"] + " dbl"), avg.get(c["name"] + " dbl-if-down")
        row = {"contract": c["name"], "declarer": c["declarer"], "mean": u, "mean_doubled": d,
               "mean_doubled_if_down": dd}
        if a.p is not None and u is not None and dd is not None:
            row["mean_with_p"] = u + a.p * (dd - u)
        out_c.append(row)
    diffs = []
    for c in cands[1:]:
        for tag in ("", " dbl-if-down"):
            key = f"{cands[0]['name']}-{c['name']}{tag}"
            m, m2 = avg.get("imps " + key), avg.get("imps2 " + key)
            if m is None:
                continue
            var = max(m2 - m * m, 0.0) * n / (n - 1) if n > 1 else 0.0
            diffs.append({"pair": key, "imps": round(m, 3), "se": round(math.sqrt(var / n), 3) if n else None,
                          "sd": round(math.sqrt(var), 3)})

    result = {
        "position": {"hand": a.hand, "seat": a.seat, "auction": a.auction, "dealer": a.dealer,
                     "vul": a.vul, "card": a.card, "scoring": a.scoring},
        "candidates": out_c,
        "imp_diffs": diffs,
        "sources": sources,
        "conditions": {s: conds[s] for s in SEATS if s != a.seat},
        "samples": {"requested": a.samples, "accepted": n, "generated": stats["generated"],
                    "acceptance": round(n / stats["generated"], 4) if stats["generated"] else None,
                    "timed_out": stats.get("timed_out", False), "seed": a.seed, "threads": a.threads},
        "ms": {"explain": round(t_explain * 1000), "deal_and_solve": round(t_deal * 1000),
               "dealer3_reported": round(stats.get("seconds", 0) * 1000),
               "total": round((time.perf_counter() - t0) * 1000)},
    }
    if a.script_out:
        result["script"] = str(path)
    json.dump(result, sys.stdout, indent=1)
    print()
    return 0


if __name__ == "__main__":
    sys.exit(main())
