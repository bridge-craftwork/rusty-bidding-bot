#!/usr/bin/env python3
"""Constructed Competition corpus (Rick, 2027-01-01): hands for testing how
we bid against interference.

    cc_corpus.py --deals 100 [--seed 1] [--name NAME] [--out DIR]
    cc_corpus.py --target 30 [...]          # deal more, in batches, until 30 survive
    cc_corpus.py --self-test

Stages (every count goes in the manifest and the summary):

1. **Deal** with dealer3's own crates (`rbb deal run probes/cc-corpus/cc.dlr
   --param ...`). One script, three parameter sets, one per level: N/S
   combined HCP, and East-West's long suit. The script only makes each level
   likely; the next stage decides.
2. **Level by double dummy.** Each board gets its dealer and vulnerability by
   the standard rotation of its board number, `rbb dd` solves it, and the
   board is kept when par belongs to N/S (the par contract is N/S's, made,
   undoubled: no sacrifice, no E/W par) and its level class is **part** (below
   game), **game** or **slam** (small or grand). The class comes from the
   par contract, whichever script dealt the board. In `--target` mode each
   class has a quota (the target split by `--ratio`, default 1:1:1).
3. **Rusty against Rusty** (`rbb bid-pbn --json`, both sides 21GF-DEFAULT by
   default, `--ns-card/--ew-card`): only boards where **E/W are the
   intervenors** survive: the first non-pass call is N/S's and E/W then make
   a non-pass call (a bid or a double). Boards where E/W bid but opened the
   auction are dropped and counted ("E/W opened"; Rick, 2027-01-01: an E/W
   opener makes arm P, where E/W pass, a different deal). The dealer script
   is left as it was: a cheap way to keep E/W hands from opening would
   duplicate the opening rules, so the bidding filter alone decides.

`--deals N` is the number of dealer3 deals before the filters (split over
the levels by `--ratio`): the output is smaller. `--target M` deals in
rounds (the deals for a class still short of its quota, sized by the yield
so far) until M boards survive or `--max-rounds`. Deterministic for a seed
(`--seed`; a round and a level derive their own seeds). The same board
numbers are kept in the corpus, so the numbering has gaps; a board's dealer
and vulnerability follow its number.

Choices (all parameters, defaults in LEVELS, `--level part=LO,HI,LONGHCP,EWMAX`):

- **part**: N/S together 19-22 HCP, E/W at most 20 and one E/W hand with
  a 5-card suit and 7+ HCP. Each side has values, so competition is natural;
  par is often a N/S part-score over an E/W contract or a contested one.
- **game**: N/S 25-30, E/W at most 14, long hand 5+ cards and 5+ HCP. E/W
  cannot be shut out by passing: they have a suit and a few points.
- **slam**: N/S 31-36, E/W at most 9, long hand 5+ cards and 3+ HCP. The
  classic pre-emptive or "cheap" interference over a slam auction.
- The E/W suit length is `--ew-suit` (default 5; 6 gives a weak-two or a
  pre-empt shape). Length and values are in the one hand, so a
  jump-overcall or a 1-level overcall is possible; the other E/W hand
  supplies raises.
- Why N/S-stronger: the corpus asks what competition costs a side that
  belongs in the contract; a deal whose par is E/W's or a sacrifice is
  a different question (the sacrifice and the penalty double).

Outputs in `--out` (default `.rbb-cache/cc-corpus/<name>/`): `corpus.pbn`
(survivors with `[OptimumResultTable]` and `[Par]`), `bid.jsonl`
(`bid-pbn --json` of the survivors), `manifest.json`, `summary.txt`.
Run it through `./cpu-gate.sh -c N`; its children run one at a time and
inherit RBB_CPUS.
"""
import argparse
import hashlib
import json
import math
import os
import re
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
SCRIPT = os.path.join(ROOT, "probes", "cc-corpus", "cc.dlr")
SEATS = "NESW"
STRAINS = ["NT", "S", "H", "D", "C"]       # OptimumResultTable order
DD_STRAINS = ["C", "D", "H", "S", "NT"]     # rbb dd order
CLASSES = ["part", "game", "slam"]

# level -> N/S HCP lo, hi, E/W long hand's lowest HCP, E/W combined HCP max
LEVELS = {
    "part": (19, 22, 7, 20),
    "game": (25, 30, 5, 14),
    "slam": (31, 36, 3, 9),
}
VULS = ["None", "NS", "EW", "All", "NS", "EW", "All", "None", "EW", "All", "None", "NS",
        "All", "None", "NS", "EW"]


def board_dealer_vul(n):
    return SEATS[(n - 1) % 4], VULS[(n - 1) % 16]


def run(cmd, **kw):
    r = subprocess.run(cmd, capture_output=True, text=True, **kw)
    if r.returncode:
        sys.exit(f"cc_corpus: {' '.join(cmd[:4])} failed ({r.returncode}): {r.stderr.strip()[-400:]}")
    return r


def deal_level(rbb, level, ew_suit, n, seed, tmp):
    lo, hi, lh, ewmax = LEVELS[level]
    out = os.path.join(tmp, f"deal-{level}-{seed}.pbn")
    run([rbb, "deal", "run", SCRIPT, "--seed", str(seed), "-p", str(n), "-o", out,
         "--param", f"1={lo}", "--param", f"2={hi}", "--param", f"3={ew_suit}",
         "--param", f"4={lh}", "--param", f"5={ewmax}"])
    return re.findall(r'\[Deal "([^"]+)"\]', open(out).read())


def write_pbn(path, boards, scoring, tables=None, pars=None):
    with open(path, "w") as f:
        for b in boards:
            d, v = board_dealer_vul(b["board"])
            f.write(f'[Event "Constructed Competition"]\n[Site "-"]\n[Date "-"]\n[Board "{b["board"]}"]\n'
                    f'[West "-"]\n[North "-"]\n[East "-"]\n[South "-"]\n[Dealer "{d}"]\n'
                    f'[Vulnerable "{v}"]\n[Scoring "{scoring}"]\n[Deal "{b["deal"]}"]\n')
            if b.get("tricks"):
                f.write(f'[Par "{b["par"]}"]\n[Level "{b["level"]}"]\n')
                f.write('[OptimumResultTable "Declarer;Denomination\\2R;Result\\2R"]\n')
                for decl in "NSEW":
                    for s in STRAINS:
                        f.write(f"{decl} {s:>2} {b['tricks'][decl][DD_STRAINS.index(s)]:>2}\n")
            f.write("\n")


def solve(rbb, boards, tmp, scoring):
    """Attach tricks (by declarer) and par to each board."""
    p = os.path.join(tmp, "solve.pbn")
    write_pbn(p, boards, scoring)
    cache = os.path.join(ROOT, ".rbb-cache", "dd.jsonl")
    r = run([rbb, "dd", p, "--dd-cache", cache])
    by = {}
    for line in r.stdout.splitlines():
        try:
            j = json.loads(line)
        except ValueError:
            continue
        by[(j["deal"], j.get("vul"))] = j
    for b in boards:
        d, v = board_dealer_vul(b["board"])
        j = by.get((b["deal"], v)) or next((x for (dl, _), x in by.items() if dl == b["deal"]), None)
        if j is None:
            sys.exit(f"cc_corpus: no dd line for board {b['board']}")
        t = j["tricks"]
        b["tricks"] = {k: t[k] for k in "NESW"} if isinstance(t, dict) else dict(zip("NESW", t))
        b["par"] = j.get("par") or ""
        b["par_ns"] = j.get("par_ns")


PAR_C = re.compile(r"([1-7])(NT|N|S|H|D|C)(X{0,2})([+-]\d+|=)")


def par_class(par):
    """'part' | 'game' | 'slam' when par is N/S's made, undoubled contract
    (every listed par contract N/S's); else None."""
    parts = [x.strip() for x in (par or "").split(";") if x.strip()]
    if not parts or not all(x.startswith("NS") for x in parts):
        return None
    m = PAR_C.search(parts[0])
    if not m or m[3] or m[4].startswith("-"):
        return None
    lv, st = int(m[1]), "NT" if m[2].startswith("N") else m[2]
    if lv >= 6:
        return "slam"
    return "game" if lv >= {"NT": 3, "S": 4, "H": 4, "D": 5, "C": 5}[st] else "part"


def bid(rbb, boards, tmp, ns_card, ew_card, scoring):
    p = os.path.join(tmp, "bid-in.pbn")
    write_pbn(p, boards, scoring)
    r = run([rbb, "bid-pbn", "-i", p, "-o", "-", "--ns-card", ns_card, "--ew-card", ew_card,
             "--scoring", scoring, "--json"])
    out = {}
    for line in r.stdout.splitlines():
        if line.startswith("{"):
            j = json.loads(line)
            out[str(j["board"])] = j
    return out


def ew_called(j):
    return any(c["seat"] in "EW" and c["call"] != "Pass" for c in j.get("calls", []))


def ew_intervened(calls, dealer):
    """True when N/S make the first non-pass call and E/W then make a call
    (Rick, 2027-01-01: E/W are the intervenors, not the openers). `calls` are
    call strings from the dealer on."""
    s0 = SEATS.index(dealer)
    seats = [SEATS[(s0 + i) % 4] for i in range(len(calls))]
    first = next((i for i, c in enumerate(calls) if c != "Pass"), None)
    if first is None or seats[first] not in "NS":
        return False
    return any(c != "Pass" and s in "EW" for c, s in zip(calls[first:], seats[first:]))


def ew_intervened_json(j):
    return ew_intervened([c["call"] for c in j.get("calls", [])], j.get("dealer") or board_dealer_vul(int(j["board"]))[0])


def split_ratio(total, ratio):
    s = sum(ratio)
    raw = [total * r / s for r in ratio]
    out = [int(math.ceil(x)) for x in raw]
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    g = ap.add_mutually_exclusive_group()
    g.add_argument("--deals", type=int, help="dealer3 deals before the filters (split over the levels)")
    g.add_argument("--target", type=int, help="boards that must survive all filters (deals in rounds)")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--name", default=None)
    ap.add_argument("--out", default=None)
    ap.add_argument("--ratio", default="1:1:1", help="part:game:slam (default 1:1:1)")
    ap.add_argument("--ew-suit", type=int, default=5, help="length of E/W's long suit (default 5)")
    ap.add_argument("--level", action="append", default=[], metavar="NAME=LO,HI,LONGHCP,EWMAX",
                    help="override one level's parameters (see LEVELS)")
    ap.add_argument("--ns-card", default="21GF-DEFAULT")
    ap.add_argument("--ew-card", default=None, help="default: the N/S card")
    ap.add_argument("--scoring", default="IMP", choices=["IMP", "MP"])
    ap.add_argument("--max-rounds", type=int, default=30)
    ap.add_argument("--rbb", default=os.path.join(ROOT, "target", "release", "rbb"))
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        assert par_class("NS 3S=") == "part" and par_class("NS 4H+1") == "game"
        assert par_class("NS 6N=") == "slam" and par_class("NS 4HX-1") is None
        assert par_class("EW 4S=") is None and par_class("NS 3N=; EW 4SX-1") is None
        assert board_dealer_vul(1) == ("N", "None") and board_dealer_vul(2) == ("E", "NS")
        assert ew_intervened(["1S", "2H", "Pass", "Pass", "Pass"], "N")
        assert not ew_intervened(["Pass", "1D", "1S", "2C", "P", "P", "P"], "S") and not ew_intervened(["Pass"] * 4, "N")
        assert not ew_intervened(["1S", "Pass", "Pass", "Pass"], "N")
        assert ew_intervened(["1D", "1S", "2C", "Pass", "2NT"], "W") is False
        assert ew_intervened(["Pass", "1H", "X", "Pass", "Pass", "Pass"], "W")
        print("self-test ok")
        return
    if not a.deals and not a.target:
        ap.error("give --deals N or --target M")
    for s in a.level:
        k, _, v = s.partition("=")
        x = [int(t) for t in v.split(",")]
        LEVELS[k] = (x[0], x[1], x[2], x[3])
    ratio = [int(t) for t in a.ratio.split(":")]
    ew_card = a.ew_card or a.ns_card
    name = a.name or f"cc-{a.seed}-{a.deals or 't' + str(a.target)}"
    out = a.out or os.path.join(ROOT, ".rbb-cache", "cc-corpus", name)
    tmp = os.path.join(out, "tmp")
    os.makedirs(tmp, exist_ok=True)
    t0 = time.time()
    version = run([a.rbb, "--version"]).stdout.strip()
    man = {"name": name, "seed": a.seed, "script": os.path.relpath(SCRIPT, ROOT),
           "script_sha256": hashlib.sha256(open(SCRIPT, "rb").read()).hexdigest(),
           "rbb": version, "ns_card": a.ns_card, "ew_card": ew_card, "scoring": a.scoring,
           "ew_suit": a.ew_suit, "levels": {k: list(v) for k, v in LEVELS.items()},
           "ratio": ratio, "deals": a.deals, "target": a.target, "rounds": []}
    try:
        pk = json.load(open(os.path.join(ROOT, "pack", "pack.json")))
        man["rules_number"] = pk.get("rules_number") or pk.get("number")
    except (OSError, ValueError):
        man["rules_number"] = None

    quota = dict(zip(CLASSES, split_ratio(a.target, ratio))) if a.target else None
    kept = {c: [] for c in CLASSES}
    stage = {"dealt": {c: 0 for c in CLASSES}, "par_ns": {c: 0 for c in CLASSES},
             "par_ns_by_script": {}, "ew_bid": {c: 0 for c in CLASSES},
             "ew_opened": {c: 0 for c in CLASSES}}
    serial = 0
    all_bid = {}
    rounds = 1 if a.deals else a.max_rounds
    for rnd in range(rounds):
        # deals per level script this round
        if a.deals:
            want = dict(zip(CLASSES, split_ratio(a.deals, ratio)))
        else:
            want = {}
            for c in CLASSES:
                need = quota[c] - len(kept[c])
                if need <= 0:
                    continue
                seen = stage["dealt"][c]
                y = (len(kept[c]) / seen) if seen and kept[c] else 0.25
                want[c] = max(20, min(2000, int(math.ceil(need / max(y, 0.01) * 1.0))))
            if not want:
                break
        boards = []
        for li, c in enumerate(CLASSES):
            if c not in want:
                continue
            seed = a.seed * 1000003 + rnd * 101 + li
            for d in deal_level(a.rbb, c, a.ew_suit, want[c], seed, tmp):
                serial += 1
                boards.append({"board": serial, "deal": d, "script": c})
            stage["dealt"][c] += want[c]
        solve(a.rbb, boards, tmp, a.scoring)
        cand = []
        for b in boards:
            k = par_class(b["par"])
            if k:
                b["level"] = k
                stage["par_ns"][k] += 1
                key = f"{b['script']}->{k}"
                stage["par_ns_by_script"][key] = stage["par_ns_by_script"].get(key, 0) + 1
                if a.deals or len(kept[k]) < quota[k]:
                    cand.append(b)
        res = bid(a.rbb, cand, tmp, a.ns_card, ew_card, a.scoring) if cand else {}
        for b in cand:
            j = res.get(str(b["board"]))
            if j and ew_called(j) and not ew_intervened_json(j):
                stage["ew_opened"][b["level"]] += 1
            if j and ew_intervened_json(j):
                stage["ew_bid"][b["level"]] += 1
                if a.deals or len(kept[b["level"]]) < quota[b["level"]]:
                    kept[b["level"]].append(b)
                    all_bid[b["board"]] = j
        man["rounds"].append({"round": rnd, "dealt": dict(want), "boards": len(boards),
                              "par_ns_candidates": len(cand), "kept": {c: len(v) for c, v in kept.items()}})
        print(f"round {rnd}: dealt {sum(want.values())}, par N/S {len(cand)}, kept "
              + " ".join(f"{c}={len(v)}" for c, v in kept.items()), file=sys.stderr)
    final = sorted((b for v in kept.values() for b in v), key=lambda b: b["board"])
    write_pbn(os.path.join(out, "corpus.pbn"), final, a.scoring)
    with open(os.path.join(out, "bid.jsonl"), "w") as f:
        for b in final:
            f.write(json.dumps(all_bid[b["board"]]) + "\n")
    man["stages"] = stage
    man["survivors"] = {c: len(v) for c, v in kept.items()}
    man["survivors_total"] = len(final)
    man["wall_s"] = round(time.time() - t0, 1)
    json.dump(man, open(os.path.join(out, "manifest.json"), "w"), indent=1)
    lines = [f"Constructed Competition corpus {name}: {version}, rules {man['rules_number']}, seed {a.seed}, "
             f"{a.ns_card} vs {ew_card}, E/W suit {a.ew_suit}+",
             f"{'level':<6} {'dealt':>6} {'par N/S':>8} {'E/W opened':>10} {'E/W bid':>8} {'kept':>5}"
             + (f" {'quota':>6}" if quota else "")]
    for c in CLASSES:
        lines.append(f"{c:<6} {stage['dealt'][c]:>6} {stage['par_ns'][c]:>8} {stage['ew_opened'][c]:>10} {stage['ew_bid'][c]:>8} {len(kept[c]):>5}"
                     + (f" {quota[c]:>6}" if quota else ""))
    lines.append(f"total  {sum(stage['dealt'].values()):>6} {sum(stage['par_ns'].values()):>8} "
                 f"{sum(stage['ew_opened'].values()):>10} {sum(stage['ew_bid'].values()):>8} {len(final):>5}")
    lines.append("(E/W opened: E/W bid but made the first non-pass call, dropped; E/W bid: N/S first, then E/W called, kept)")
    lines.append("(par N/S is counted by the par contract's class, whichever script dealt the board; "
                 "script->class: " + ", ".join(f"{k} {v}" for k, v in sorted(stage["par_ns_by_script"].items())) + ")")
    lines.append(f"wall {man['wall_s']} s; corpus {os.path.join(out, 'corpus.pbn')}")
    text = "\n".join(lines)
    print(text)
    open(os.path.join(out, "summary.txt"), "w").write(text + "\n")


if __name__ == "__main__":
    main()
