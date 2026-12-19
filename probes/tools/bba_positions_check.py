#!/usr/bin/env python3
"""The release check's foreign-partner half (docs/WORKFLOW.md 5b): what
changed at BBA's positions between two engines or rule sets, not only in
our self-play.

    probes/tools/bba_positions_check.py BASE.json NEW.json \
        --base-rbb BIN [--base-arg=ARG ...] --new-rbb BIN [--new-arg=ARG ...] \
        [--readings all|changed] [--workers 4] [--cards DIR] [--json OUT] [--strict]

BASE.json and NEW.json are `rbb compare --json` runs over the same corpus
and limit, one per side of the change (the previous release's binary and
this one, or one binary with `--rules-at REF` and without). The binaries
and arguments given here must be the ones that made them: they are asked
again for the details. `--base-arg=--rules --base-arg=DIR` (each argument
its own flag, with `=` for the ones starting with a dash) passes rules,
`--rules-at` and the like.

Three sections:

1. **Self-play**: boards whose own auction (`ours`) changed. This is what
   tripwire.py reports, and on its own it misses changes in how we read
   a partner who bids differently from us.
2. **Our call at BBA's positions**: `replay` is our call at every
   position of BBA's auction (BBA's calls before it). Boards where it
   changed, at the first changed position, with the rule and meaning
   each side gives there (`rbb call --batch`).
3. **Readings of BBA's auctions**: each auction read call by call by both
   sides (`rbb call --batch --knowledge`, the review `explain-auction`
   prints, one engine load per card pair). A call read by a rule before
   and by none now ("(no rule)") is **newly unread**: partner made a call
   we no longer understand. `--readings changed` reads only the boards
   of sections 1 and 2 (fast); the default reads every board.

Why (rusty-bidding-bot v0.27.0 release, pack #317): captaincy gates in a
rule's public `when` hid partner's 4NT and control bids from our
reading. Self-play moved by 7 calls; our call at BBA's positions changed
at 39, and those showed the hole (fixed by pack #326: "captaincy gates
which calls we choose, never how we read partner").

Exit status: 1 with `--strict` when any call is newly unread.
"""

import argparse
import collections
import concurrent.futures
import json
import os
import subprocess
import sys

STRAIN = {"Clubs": "C", "Diamonds": "D", "Hearts": "H", "Spades": "S", "NoTrump": "NT"}
SEATS = "NESW"
VUL = {"None": "None", "NorthSouth": "NS", "EastWest": "EW", "Both": "All", "All": "All",
       "NS": "NS", "EW": "EW"}


def call_text(c):
    if isinstance(c, dict) and "Bid" in c:
        return f"{c['Bid']['level']}{STRAIN[c['Bid']['strain']]}"
    return {"Pass": "Pass", "Double": "X", "Redouble": "XX"}.get(c, str(c))


def load(path):
    with open(path) as f:
        return {(b["scenario"], str(b["board"])): b for b in json.load(f)["boards"]}


def hand_of(board, seat_index):
    """The hand of seat N/E/S/W (0..3) from the board's PBN deal."""
    deal = board["deal"]
    first = SEATS.index(deal[0])
    hands = deal[2:].split(" ")
    return hands[(seat_index - first) % 4]


def position(board, upto, ident):
    """A `call --batch` line for the seat to call after `upto` BBA calls."""
    dealer = SEATS.index(board["dealer"][0])
    seat = (dealer + upto) % 4
    scoring = "IMP" if str(board.get("scoring", "")).upper().startswith("IMP") else "MP"
    return {
        "hand": hand_of(board, seat),
        "auction": " ".join(call_text(c) for c in board["reference"][:upto]),
        "dealer": board["dealer"][0],
        "vul": VUL.get(board["vul"], "None"),
        "scoring": scoring,
        "id": ident,
    }


CARD_DIRS = []


def card_arg(name):
    """A card as the compare JSON names it: a file, a `.bbsa` in one of the
    `--cards` directories (the corpus's own, e.g. Practice-Bidding-Scenarios/bbsa),
    or a stock card name for rbb to resolve."""
    if os.path.exists(name):
        return name
    for d in CARD_DIRS:
        for ext in ("", ".bbsa", ".json"):
            path = os.path.join(d, name + ext)
            if os.path.isfile(path):
                return path
    return name


def run_batch(rbb, args, ns_card, ew_card, lines, knowledge):
    cmd = [rbb, "call", "--batch", "--json", "-c", card_arg(ns_card)]
    if ew_card and ew_card != ns_card:
        cmd += ["--ew-card", card_arg(ew_card)]
    if knowledge:
        cmd.append("--knowledge")
    cmd += args
    out = subprocess.run(cmd, input="\n".join(json.dumps(x) for x in lines),
                         capture_output=True, text=True)
    if out.returncode != 0 and not out.stdout:
        sys.exit(f"{' '.join(cmd)} failed:\n{out.stderr[-2000:]}")
    res = {}
    for line in out.stdout.splitlines():
        d = json.loads(line)
        res[d.get("id")] = d
    return res


def ask(arm, groups, knowledge, workers, chunk=400):
    """Run every group's positions through one arm, in parallel chunks."""
    rbb, args = arm
    jobs = []
    for (ns, ew), lines in groups.items():
        for i in range(0, len(lines), chunk):
            jobs.append((ns, ew, lines[i:i + chunk]))
    res = {}
    with concurrent.futures.ThreadPoolExecutor(max_workers=workers) as ex:
        for r in ex.map(lambda j: run_batch(rbb, args, j[0], j[1], j[2], knowledge), jobs):
            res.update(r)
    return res


def decision_summary(d):
    if d is None:
        return "-"
    if "error" in d:
        return f"error: {d['error']}"
    dec = d.get("decision", d)
    rule = dec.get("rule")
    where = f"{rule['file']}:{rule['line']}" if isinstance(rule, dict) else "(no rule)"
    return f"{call_text(dec.get('call'))} {dec.get('explanation') or ''} [{where}]"


def rules_dir(args):
    """The arm's `--rules` directory: rule files are compared relative to it."""
    for i, x in enumerate(args):
        if x == "--rules" and i + 1 < len(args):
            return args[i + 1].rstrip("/") + "/"
        if x.startswith("--rules="):
            return x[len("--rules="):].rstrip("/") + "/"
    return ""


def readings(d, root=""):
    """index -> (call, rule key or None, explanation, file:line, HCP and lengths shown)
    of a --knowledge answer; rule files relative to `root`, the arm's rules directory."""
    out = {}
    if d is None or "error" in d:
        return out
    for row in d.get("knowledge", []):
        step = row["step"]
        rule = step.get("rule")
        file = rule["file"].removeprefix(root) if isinstance(rule, dict) else None
        key = f"{rule['module']}:{file}" if file else None
        shown = step.get("knowledge") or {}
        out[row["index"]] = (call_text(step["call"]), key, step.get("explanation"),
                             f"{file}:{rule['line']}" if file else None,
                             {k: shown.get(k) for k in ("hcp", "len")})
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("base")
    ap.add_argument("new")
    ap.add_argument("--base-rbb", required=True)
    ap.add_argument("--new-rbb", required=True)
    ap.add_argument("--base-arg", action="append", default=[])
    ap.add_argument("--new-arg", action="append", default=[])
    ap.add_argument("--readings", choices=["all", "changed"], default="all")
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--cards", action="append", default=[],
                    help="directory of .bbsa cards for names that are not stock cards (repeatable)")
    ap.add_argument("--json", dest="json_out")
    ap.add_argument("--strict", action="store_true")
    a = ap.parse_args()

    CARD_DIRS.extend(a.cards)
    base, new = load(a.base), load(a.new)
    keys = [k for k in new if k in base]
    arms = {"base": (a.base_rbb, a.base_arg), "new": (a.new_rbb, a.new_arg)}

    # 1. self-play
    selfplay = [k for k in keys if base[k]["ours"] != new[k]["ours"]]

    # 2. our call at BBA's positions
    replay = []
    for k in keys:
        rb, rn = base[k].get("replay") or [], new[k].get("replay") or []
        if rb == rn:
            continue
        i = next((i for i, (x, y) in enumerate(zip(rb, rn)) if x != y), min(len(rb), len(rn)))
        replay.append((k, i))
    groups = collections.defaultdict(list)
    for k, i in replay:
        b = new[k]
        groups[(b["ns_card"], b["ew_card"])].append(position(b, i, "|".join(k)))
    detail = {name: ask(arm, groups, False, a.workers) for name, arm in arms.items()}

    # 3. readings of BBA's auctions
    want = keys if a.readings == "all" else sorted(set(selfplay) | {k for k, _ in replay})
    rgroups = collections.defaultdict(list)
    for k in want:
        b = new[k]
        n = len(b["reference"])
        if n < 2:
            continue
        # The seat of the last call answers, with every call before it read;
        # the last call is a closing pass.
        rgroups[(b["ns_card"], b["ew_card"])].append(position(b, n - 1, "|".join(k)))
    read = {name: ask(arm, rgroups, True, a.workers) for name, arm in arms.items()}

    unread, newly_read, changed, calls = [], 0, collections.defaultdict(list), 0
    roots = {name: rules_dir(arm[1]) for name, arm in arms.items()}
    for ident in read["new"]:
        rb, rn = (readings(read[n].get(ident), roots[n]) for n in ("base", "new"))
        for idx, (c, key, expl, loc, shown) in rn.items():
            if idx not in rb:
                continue
            calls += 1
            bc, bkey, bexpl, bloc, bshown = rb[idx]
            if bkey and not key:
                unread.append((ident, idx, c, bexpl, bloc))
            elif key and not bkey:
                newly_read += 1
            elif (bkey, bexpl) != (key, expl):
                changed[(c, f"'{bexpl}' [{bloc}]", f"'{expl}' [{loc}]")].append((ident, idx))
            elif bshown != shown:
                changed[(c, f"[{bloc}]", "the same rule, other HCP or lengths")].append((ident, idx))
    changed_reading = sum(map(len, changed.values()))

    print(f"boards compared: {len(keys)}")
    print(f"1. self-play: {len(selfplay)} boards whose own auction changed")
    print(f"2. our call at BBA's positions: changed on {len(replay)} boards")
    for k, i in replay:
        ident = "|".join(k)
        b = new[k]
        print(f"   {k[0]} {k[1]} @{i} after '{' '.join(call_text(c) for c in b['reference'][:i])}'")
        print(f"      base: {decision_summary(detail['base'].get(ident))}")
        print(f"      new:  {decision_summary(detail['new'].get(ident))}")
    print(f"3. readings of BBA's auctions ({a.readings}, {len(read['new'])} auctions, {calls} calls):"
          f" {len(unread)} newly unread, {newly_read} newly read, {changed_reading} read differently")
    for ident, idx, c, bexpl, bloc in unread:
        print(f"   NEWLY UNREAD {ident} call {idx + 1} {c}: was '{bexpl}' [{bloc}]")

    for (c, was, now), where in sorted(changed.items(), key=lambda x: -len(x[1]))[:30]:
        print(f"   {len(where):5} {c}: {was} -> {now}, as {where[0][0]} call {where[0][1] + 1}")

    if a.json_out:
        with open(a.json_out, "w") as f:
            json.dump({
                "selfplay": ["|".join(k) for k in selfplay],
                "replay": [{"board": "|".join(k), "index": i,
                            "base": detail["base"].get("|".join(k)),
                            "new": detail["new"].get("|".join(k))} for k, i in replay],
                "newly_unread": [{"board": i, "index": x, "call": c, "was": e, "rule": l}
                                 for i, x, c, e, l in unread],
                "newly_read": newly_read, "read_differently": changed_reading, "calls": calls,
            }, f, indent=1)
    if a.strict and unread:
        sys.exit(1)


if __name__ == "__main__":
    main()
