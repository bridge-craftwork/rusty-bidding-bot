#!/usr/bin/env python3
"""Does penalty doubling run hotter at matchpoints and BAM than at IMPs?
(docs/reviews/2026-11-30-expert-doubling.md)

    probes/tools/doubling_forms.py EXPERT.tables.jsonl [--model probes/doubling-p-model.json --base expert-imp]

The expert tables (doubling_study.py extract --source bddb, with the
scoring form in `scoring`), the doubling sample of doubling_model.py
(down at DD above par; outcome: the defenders doubled). Per form: the
raw share doubled by band, declarer's vulnerability and undertricks; then
the IMP model applied to the MP and BAM contracts: observed against
predicted overall and by auction type. A ratio near 1 means the form's
doubling is the IMP doubling of the same situations; well above 1, the
form runs hotter and needs its own profile.
"""
import argparse
import collections
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import doubling_model as dm  # noqa: E402

FORMS = ("IMP", "MP", "BAM")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("tables")
    ap.add_argument("--model", default=os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "doubling-p-model.json"))
    ap.add_argument("--base", default="expert-imp")
    a = ap.parse_args()
    rows = dm.rows_of(a.tables, "")
    by = collections.defaultdict(list)
    for r in rows:
        by[r["form"]].append(r)
    print("| form | contracts down above par | doubled |\n|---|---|---|")
    for f in FORMS:
        rs = by.get(f, [])
        if rs:
            print(f"| {f} | {len(rs)} | {100 * sum(r['y'] for r in rs) / len(rs):.1f}% |")
    print("\nShare doubled by band, declarer's vulnerability and undertricks (contracts):\n")
    print("| band | " + " | ".join(FORMS) + " |\n|---|" + "---|" * len(FORMS))
    for b in ("part 1-2", "part 3+", "game", "slam"):
        for v in (False, True):
            for ut in (1, 2, 3):
                cells = []
                for f in FORMS:
                    rs = [r for r in by.get(f, []) if r["band"] == b and r["vul"] == v and r["ut"] == ut]
                    cells.append(f"{100 * sum(r['y'] for r in rs) / len(rs):.0f}% ({len(rs)})" if len(rs) >= 20 else
                                 (f"({len(rs)})" if rs else "-"))
                print(f"| {b}, {'vul' if v else 'nv'}, {ut}{'+' if ut == 3 else ''} down | " + " | ".join(cells) + " |")
    models = json.load(open(a.model))["models"]
    m = models[a.base]
    print(f"\nThe {a.base} model applied to every form (observed / predicted share doubled, and the ratio):\n")
    types = list(dm.AUCTION_TYPES)
    print("| auction type | " + " | ".join(FORMS) + " |\n|---|" + "---|" * len(FORMS))
    for at in ["all"] + types:
        cells = []
        for f in FORMS:
            rs = [r for r in by.get(f, []) if at == "all" or r["at"] == at]
            if len(rs) < 30:
                cells.append("-")
                continue
            o = sum(r["y"] for r in rs) / len(rs)
            p = sum(dm.p_of(m, r["f"], ruled=False) for r in rs) / len(rs)
            cells.append(f"{100 * o:.1f}% / {100 * p:.1f}% = {o / p:.2f} ({len(rs)})")
        print(f"| {at} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    main()
