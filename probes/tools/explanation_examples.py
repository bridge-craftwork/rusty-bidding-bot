#!/usr/bin/env python3
"""Thorvald's example boards against our robot explanation lines.

    probes/tools/explanation_examples.py [PBN] [--card Brill] [--summary-only]
                                         [--bid] [--rbb PATH] [--board N]

PBN defaults to `.rbb-cache/explanation-standard/brill-examples-2026-11-30.pbn`
in the main checkout: the 13 boards of Thorvald Aagaard's draft ("Bid
explanations between robots"), every call explained by Brill and bid by
Brill in all four seats. It is his file: it stays in `.rbb-cache`, never
committed (docs/drafts/explanation-standard-plan.md, D13.6).

For each board this reads Brill's auction and its `[Note]`s, asks
`rbb explain-auction -c CARD --audience standard --json` along that same
auction, and prints our line under Brill's note, call by call, with what
differs key by key and flag by flag. The review is by eye, not a gate:
Brill's prototype is looser (`Total=15+`, `S=2+` after 2-5, no `F1` on its
transfer), so differences are expected. The end summary counts, over every
call, the keys and flags the two agree on.

`--bid` is the second pass: it bids the 13 deals with
`rbb bid-pbn --audience standard --all-meanings` and prints our own
auctions in the same note form (`Infos.` / `Alert.`), for comparison.
"""
import argparse
import json
import pathlib
import re
import subprocess
import sys
import tempfile
from collections import Counter

HERE = pathlib.Path(__file__).resolve()
ROOT = HERE.parents[2]
# The saved file lives in the main checkout's `.rbb-cache` (gitignored),
# which a worktree does not have: look beside this checkout, then in the
# main one.
CACHE = pathlib.Path(".rbb-cache/explanation-standard/brill-examples-2026-11-30.pbn")
KEYS = ["S", "H", "D", "C", "HCP", "Total"]


def find_pbn():
    for base in [ROOT, *ROOT.parents]:
        if (base / CACHE).exists():
            return base / CACHE
        # Sibling main checkout.
        main = base / "rusty-bidding-bot" / CACHE
        if main.exists():
            return main
    return ROOT / CACHE


def boards(text):
    """The boards of a PBN file: tags, the auction's calls with the note
    number each carries, and the notes."""
    out = []
    for chunk in re.split(r"\n\s*\n(?=\[Event)", text):
        tags = dict(re.findall(r'^\[(\w+) "(.*)"\]$', chunk, re.M))
        if "Board" not in tags:
            continue
        notes = {}
        for n, body in re.findall(r'^\[Note "(\d+):(.*)"\]$', chunk, re.M):
            notes[int(n)] = body
        m = re.search(r'^\[Auction "\w"\]\n((?:(?!\[).+\n?)*)', chunk, re.M)
        calls = []
        for tok in (m.group(1).split() if m else []):
            if tok == "AP":
                break
            if re.fullmatch(r"=\d+=", tok):
                calls[-1][1] = int(tok.strip("="))
            else:
                calls.append([tok, None])
        out.append({"tags": tags, "calls": calls, "notes": notes})
    return out


def to_call(c):
    return {"P": "Pass", "1N": "1NT", "2N": "2NT", "3N": "3NT", "4N": "4NT",
            "5N": "5NT", "6N": "6NT", "7N": "7NT"}.get(c, c)


def split_line(line):
    """(ranges, text) of a line, without any Infos./Alert. marker."""
    line = re.sub(r"^(Infos|Alert)\.\s*", "", line.strip())
    if " :: " in line:
        r, t = line.split(" :: ", 1)
    else:
        r, t = line, ""
    return r, t


def parse_ranges(r):
    """({key: value}, [flags and other items]) of the top-level items."""
    keys, flags = {}, []
    depth, cur, items = 0, "", []
    for ch in r.rstrip("."):
        depth += (ch == "(") - (ch == ")")
        if ch == "," and depth == 0:
            items.append(cur)
            cur = ""
            continue
        cur += ch
    items.append(cur)
    for it in items:
        if "=" in it and re.match(r"^[A-Za-z_]+=", it):
            k, v = it.split("=", 1)
            keys[k] = v
        else:
            flags.append(it)
    return keys, flags


def explain(rbb, card, board):
    calls = [to_call(c) for c, _ in board["calls"]]
    t = board["tags"]
    cmd = [str(rbb), "explain-auction", "-a", " ".join(calls), "-d", t["Dealer"],
           "-c", card, "--audience", "standard", "--json"]
    vul = {"None": "None", "-": "None", "NS": "NS", "EW": "EW", "All": "All",
           "Both": "All"}.get(t.get("Vulnerable", "None"), "None")
    cmd += ["-v", vul]
    out = subprocess.run(cmd, capture_output=True, text=True)
    if out.returncode:
        sys.exit(f"{' '.join(cmd)}\n{out.stderr}")
    return [r["step"]["announcement"] for r in json.loads(out.stdout)]


def compare(brill, ours):
    bk, bf = parse_ranges(split_line(brill)[0])
    ok, of = parse_ranges(split_line(ours)[0])
    keys = {k: (bk.get(k), ok.get(k)) for k in KEYS}
    same = {k for k, (a, b) in keys.items() if a == b}
    return keys, same, bf, of


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("pbn", nargs="?", type=pathlib.Path)
    ap.add_argument("--card", default="Brill")
    ap.add_argument("--rbb", type=pathlib.Path, default=None)
    ap.add_argument("--board", type=int)
    ap.add_argument("--summary-only", action="store_true")
    ap.add_argument("--bid", action="store_true",
                    help="also bid the deals with bid-pbn --all-meanings")
    a = ap.parse_args()
    rbb = a.rbb or ROOT / "target/release/rbb"
    pbn = a.pbn or find_pbn()
    if not pbn.exists():
        sys.exit(f"{pbn}: not found (Thorvald's file stays in .rbb-cache, never committed)")
    bs = boards(pbn.read_text())
    key_same, key_all = Counter(), Counter()
    flag_same = flag_diff = text_both = text_ours_only = text_brill_only = 0
    calls_total = 0
    flag_gaps = Counter()
    for b in bs:
        n = int(b["tags"]["Board"])
        if a.board and n != a.board:
            continue
        lines = explain(rbb, a.card, b)
        if not a.summary_only:
            t = b["tags"]
            print(f"\n=== Board {n}: dealer {t['Dealer']}, {t.get('Vulnerable')}, "
                  f"contract {t.get('Contract')} by {t.get('Declarer')}")
        for i, ((call, note), ours) in enumerate(zip(b["calls"], lines)):
            brill = b["notes"].get(note, "")
            bk, same, bf, of = compare(brill, ours)
            calls_total += 1
            for k in KEYS:
                key_all[k] += 1
                key_same[k] += k in same
            bset, oset = set(bf), set(of)
            if bset == oset:
                flag_same += 1
            else:
                flag_diff += 1
                for f in bset - oset:
                    flag_gaps[f"Brill only {f}"] += 1
                for f in oset - bset:
                    flag_gaps[f"ours only {f}"] += 1
            bt, ot = split_line(brill)[1], split_line(ours)[1]
            text_both += bool(bt and ot)
            text_ours_only += bool(ot and not bt)
            text_brill_only += bool(bt and not ot)
            if a.summary_only:
                continue
            seat = "NESW"[("NESW".index(b["tags"]["Dealer"]) + i) % 4]
            print(f"\n{seat} {call}")
            print(f"  Brill: {brill}")
            print(f"  ours:  {ours}")
            diff = [f"{k}: {bk[k][0]} vs {bk[k][1]}" for k in KEYS if k not in same]
            fl = []
            if bset != oset:
                fl = [f"flags: Brill {sorted(bset) or '-'} vs ours {sorted(oset) or '-'}"]
            print("  differs: " + ("; ".join(diff + fl) or "nothing in the keys or flags"))
    print("\n=== Summary over", calls_total, "calls")
    for k in KEYS:
        print(f"  {k:5} equal on {key_same[k]}/{key_all[k]}")
    print(f"  flags equal on {flag_same}/{calls_total}")
    for g, c in flag_gaps.most_common():
        print(f"    {g}: {c}")
    print(f"  text: both {text_both}, ours only {text_ours_only}, Brill only {text_brill_only}")
    if a.bid:
        with tempfile.TemporaryDirectory() as d:
            out = pathlib.Path(d) / "ours.pbn"
            src = pathlib.Path(d) / "in.pbn"
            src.write_text(pbn.read_text())
            r = subprocess.run([str(rbb), "bid-pbn", "-i", str(src), "-o", str(out),
                                "--ns-card", a.card, "--audience", "standard",
                                "--all-meanings"], capture_output=True, text=True)
            if r.returncode:
                sys.exit(r.stderr)
            print("\n=== Our own auctions, bid-pbn --audience standard --all-meanings")
            for b in boards(out.read_text()):
                print(f"\nBoard {b['tags']['Board']}: "
                      + " ".join(c for c, _ in b["calls"]))
                for n, note in sorted(b["notes"].items()):
                    print(f"  {n}: {note}")


if __name__ == "__main__":
    main()
