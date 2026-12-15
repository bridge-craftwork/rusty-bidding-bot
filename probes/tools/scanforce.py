#!/usr/bin/env python3
"""Passes of partner's force in a bid-pbn --json run.

Finds every pass that follows partner's bid from a rule that sets a force
(`sets forcing = round|game`), with RHO passing too (an intervening call may
release the force), skipping a game force once the contract is at game.

Input: the bid-pbn --json lines (fallback_stops.py's bidpbn.jsonl) and the
pack checkout the run used, to read each rule's `sets` from its file:line.
Prints the groups by (force, rule, meaning), largest first, and writes all
of them as JSON. Written for the 2026-12-08 passed-force fixes (pack
bottom-review a26158f); to become a mode of fallback_stops.py.

    scanforce.py BIDPBN.jsonl PACK_DIR OUT.json [--top 40]
"""
import argparse
import collections
import json
import os
import re

SETS_FORCING = re.compile(r"\bsets\b.*?\bforcing\s*=\s*(\w+)")


def rel_rule(path_line):
    """'…/rules/x/y.bid:123' -> ('rules/x/y.bid', 123)."""
    m = re.match(r"(?:.*/)?(rules/.*):(\d+)$", path_line or "")
    return (m.group(1), int(m.group(2))) if m else (None, None)


def make_rule_sets(pack):
    cache = {}

    def rule_sets(path_line):
        f, ln = rel_rule(path_line)
        if f is None:
            return None
        if f not in cache:
            try:
                with open(os.path.join(pack, f)) as fh:
                    cache[f] = fh.read().split("\n")
            except OSError:
                cache[f] = []
        lines = cache[f]
        if ln - 1 >= len(lines):
            return None
        head = lines[ln - 1]
        ind = len(head) - len(head.lstrip())
        m = SETS_FORCING.search(head)
        if m:
            return m.group(1)
        # the rule's indented body, up to the next line at or left of its head
        for x in lines[ln:ln + 12]:
            if x.strip() == "" or x.lstrip().startswith("#"):
                continue
            if len(x) - len(x.lstrip()) <= ind:
                break
            m = SETS_FORCING.search(x)
            if m:
                return m.group(1)
        return None

    return rule_sets


def is_bid(c):
    return c not in ("Pass", "X", "XX")


def at_game(call):
    lvl, st = int(call[0]), call[1:]
    return lvl >= 5 or (lvl >= 4 and st in ("H", "S", "NT")) or (lvl >= 3 and st == "NT")


def short(path_line):
    f, ln = rel_rule(path_line)
    return f"{f[len('rules/'):]}:{ln}" if f else (path_line or "NO RULE")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("bidpbn")
    ap.add_argument("pack")
    ap.add_argument("out")
    ap.add_argument("--top", type=int, default=40)
    a = ap.parse_args()
    rule_sets = make_rule_sets(a.pack)

    out = collections.defaultdict(list)
    with open(a.bidpbn) as fh:
        for line in fh:
            b = json.loads(line)
            calls = b["calls"]
            for i, c in enumerate(calls):
                if c["call"] != "Pass" or i < 2:
                    continue
                p = calls[i - 2]
                fk = rule_sets(p["rule"]) if p["call"] != "Pass" else None
                if fk not in ("round", "game"):
                    continue
                if calls[i - 1]["call"] != "Pass":
                    continue  # RHO acted: the force may be off
                last = [x["call"] for x in calls[:i] if is_bid(x["call"])][-1]
                if fk == "game" and at_game(last):
                    continue
                key = (fk, short(p["rule"]), (p.get("meaning") or "")[:50])
                out[key].append({
                    "board": b["board"], "seat": c["seat"], "dealer": b["dealer"],
                    "vul": b["vul"], "auction": " ".join(x["call"] for x in calls[:i]),
                    "deal": b["deal"], "passer_rule": short(c["rule"]) if c["rule"] else "NO RULE",
                })

    print("total", sum(len(v) for v in out.values()))
    for k, v in sorted(out.items(), key=lambda kv: -len(kv[1]))[:a.top]:
        top = collections.Counter(x["passer_rule"] for x in v).most_common(2)
        print(len(v), k, v[0]["auction"], "| passer rule", top)
    with open(a.out, "w") as fh:
        json.dump([{"force": k[0], "rule": k[1], "meaning": k[2], "passes": v}
                   for k, v in out.items()], fh)


if __name__ == "__main__":
    main()
