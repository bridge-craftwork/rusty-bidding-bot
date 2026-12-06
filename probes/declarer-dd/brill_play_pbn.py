#!/usr/bin/env python3
"""A sample of Brill daily tables (their [Play] intact) as one PBN for
`bridge-solver --play`. Each game gets [Event "<day>|<event slug>"] so
the analysis can be joined back. Groups as brill_delta.py: Rusty's seat
(played by BEN), BEN, BBOBen, humans, other robots; --cap tables per group
(the BEN groups first), sampled at random with --seed.

    python3 probes/declarer-dd/brill_play_pbn.py --cap 1000 --pbn OUT.pbn
"""

import argparse
import collections
import glob
import os
import random
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "tools"))
import brill_field as bf  # noqa: E402
from brill_delta import group_of  # noqa: E402


def games_of(text):
    """Split a PBN into game blocks (list of lines), dropping % lines and
    carrying [Event] etc. from the first game."""
    blocks, cur = [], []
    for line in text.splitlines():
        if line.startswith("%"):
            continue
        if not line.strip():
            if cur:
                blocks.append(cur)
                cur = []
            continue
        cur.append(line)
    if cur:
        blocks.append(cur)
    return blocks


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--cap", type=int, default=1000)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--pbn", required=True)
    a = ap.parse_args()
    mc = bf.main_checkout()
    brill = os.path.join(mc, ".rbb-cache", "brill")
    tables, _, _ = bf.load_tables(brill, None, None)
    dd, _ = bf.load_dd(tables, os.path.join(mc, ".rbb-cache", "dd.jsonl"), None)
    sp, _, _ = bf.speed(bf.score_tables(tables, dd))
    by = collections.defaultdict(list)
    for path in sorted(glob.glob(os.path.join(brill, "*", "*-field.pbn"))):
        day = os.path.basename(os.path.dirname(path))
        slug = re.sub(r"-\d{4}-\d\d-\d\d-field\.pbn$", "", os.path.basename(path))
        if slug not in bf.EVENTS:
            continue
        for g in games_of(open(path, encoding="utf-8", errors="replace").read()):
            south = next((re.search(r'"(.*)"', x)[1] for x in g if x.startswith("[South ")), None)
            if not south or not any(x.startswith("[Play ") for x in g):
                continue
            g = [x for x in g if not x.startswith(("[Event ", "[Site ", "[Date "))]
            by[group_of(south, sp)].append([f'[Event "{day}|{slug}"]'] + g)
    rng = random.Random(a.seed)
    out = []
    for grp, gs in sorted(by.items()):
        rng.shuffle(gs)
        take = gs[:a.cap]
        out += take
        print(f"{grp}: {len(take)} of {len(gs)}", file=sys.stderr)
    open(a.pbn, "w").write("\n\n".join("\n".join(g) for g in out) + "\n")


if __name__ == "__main__":
    main()
