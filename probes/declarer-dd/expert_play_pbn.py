#!/usr/bin/env python3
"""A random sample of bridge_deals_db boards with a recorded play, written
as PBN for `bridge-solver --play` (card-by-card DD cost), plus a JSON of
each board's labels for the splits. The PBN holds licence-less deal data:
write it to a scratch or cache directory, never commit it.

    python3 probes/declarer-dd/expert_play_pbn.py --n 3000 --seed 1 \
        --pbn .rbb-cache/declarer-dd/expert-sample.pbn --meta .rbb-cache/declarer-dd/expert-sample.json
"""

import argparse
import csv
import json
import os
import random
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ddstats as S  # noqa: E402
from expert_delta import DB, SOURCE, tier  # noqa: E402

SEATS = "NESW"
VUL = {"Z": "None", "N": "NS", "E": "EW", "B": "All"}
RANKS = "23456789TJQKA"


def hands_of(text):
    """'W:s.h.d.c ...' -> {seat: set of 'SA' cards}."""
    first, _, rest = text.partition(":")
    parts = rest.split()
    if first not in SEATS or len(parts) != 4:
        return None
    out = {}
    for i, h in enumerate(parts):
        seat = SEATS[(SEATS.index(first) + i) % 4]
        suits = h.split(".")
        if len(suits) != 4:
            return None
        out[seat] = {s + r for s, cards in zip("SHDC", suits) for r in cards}
    if sum(len(v) for v in out.values()) != 52:
        return None
    return out


def tricks_of(cards, leader, trump, hands):
    """Play order -> [(leader, {seat: card})], checking legality; None if not."""
    hands = {k: set(v) for k, v in hands.items()}
    out = []
    for t in range(0, len(cards), 4):
        trick = cards[t:t + 4]
        seat = leader
        got = {}
        led = trick[0][0]
        for c in trick:
            if c not in hands[seat]:
                return None
            if c[0] != led and any(x[0] == led for x in hands[seat]):
                return None
            hands[seat].discard(c)
            got[seat] = c
            seat = SEATS[(SEATS.index(seat) + 1) % 4]
        out.append((leader, got))
        if len(trick) == 4:
            best = None
            for s, c in got.items():
                key = (c[0] == trump, c[0] == led, RANKS.index(c[1]))
                if c[0] != trump and c[0] != led:
                    continue
                if best is None or key > best[0]:
                    best = (key, s)
            leader = best[1]
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--n", type=int, default=3000)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--min-cards", type=int, default=8)
    ap.add_argument("--pbn", required=True)
    ap.add_argument("--meta", required=True)
    a = ap.parse_args()
    csv.field_size_limit(10 ** 9)
    events = {}
    for r in csv.DictReader(open(DB + "events.csv", encoding="utf-8", errors="replace")):
        events.setdefault(r["EventUID"], (r["EventName"], r["ScoringForm"]))
    deals = {}
    for r in csv.DictReader(open(DB + "deals.csv", encoding="utf-8", errors="replace")):
        deals[r["DealUID"]] = (r["Dealer"], r["Vulnerability"], r["Hands"], r["EventUID"])
    cand = []
    for r in csv.DictReader(open(DB + "boards.csv", encoding="utf-8", errors="replace")):
        if r["PlayEncoding"] != "order" or not r["Play"]:
            continue
        if len(r["Play"].split("_")) < a.min_cards or r["DealUID"] not in deals:
            continue
        if not S.parse_contract(r["Contract"]) or r["Declarer"] not in SEATS:
            continue
        cand.append({k: r[k] for k in ("BoardUID", "DealUID", "SourceType", "Declarer", "Contract",
                                         "TricksMade", "Auction", "Play")})
    rng = random.Random(a.seed)
    rng.shuffle(cand)
    pbn, meta, bad = [], {}, 0
    for r in cand:
        if len(meta) >= a.n:
            break
        dealer, vul, htext, ev = deals[r["DealUID"]]
        hands = hands_of(htext)
        lv, strain, dbl = S.parse_contract(r["Contract"])
        decl = r["Declarer"]
        if not hands or dealer not in SEATS or vul not in VUL:
            bad += 1
            continue
        cards = [c.upper() for c in r["Play"].split("_")]
        cards = ["".join((c[0], "T" if c[1:] == "10" else c[1:])) for c in cards]
        if any(len(c) != 2 or c[0] not in "SHDC" or c[1] not in RANKS for c in cards):
            bad += 1
            continue
        leader = SEATS[(SEATS.index(decl) + 1) % 4]
        tr = tricks_of(cards, leader, strain if strain != "N" else "-", hands)
        if tr is None:
            bad += 1
            continue
        cols = [SEATS[(SEATS.index(leader) + i) % 4] for i in range(4)]
        lines = [" ".join(got.get(s, "-") for s in cols) for _, got in tr]
        di = SEATS.index(dealer)
        bid = [False, False]
        for i, c in enumerate((r["Auction"] or "").split("-")):
            if re.match(r"[1-7]", c):
                bid[(di + i) % 2] = True
        name, form = events.get(ev, ("", ""))
        uid = r["BoardUID"]
        vul_decl = VUL[vul] == "All" or (VUL[vul] != "None" and decl in VUL[vul])
        deal_pbn = "W:" + " ".join(".".join("".join(sorted((c[1] for c in hands[s] if c[0] == su),
                                                            key=lambda x: -RANKS.index(x)))
                                             for su in "SHDC") for s in "WNES")
        pbn.append(f'[Event "{uid}"]\n[Board "{len(meta) + 1}"]\n[Dealer "{dealer}"]\n'
                   f'[Vulnerable "{VUL[vul]}"]\n[Deal "{deal_pbn}"]\n[Declarer "{decl}"]\n'
                   f'[Contract "{r["Contract"].replace("N", "NT") if "N" in r["Contract"] else r["Contract"]}"]\n'
                   f'[Result "{r["TricksMade"]}"]\n[Play "{leader}"]\n' + "\n".join(lines) + "\n\n")
        meta[uid] = {"level": lv, "strain": strain, "dbl": dbl, "decl": decl, "vul": vul_decl,
                     "comp": ("competitive" if all(bid) else "uncontested") if r["Auction"] else "?",
                     "source": SOURCE.get(r["SourceType"], r["SourceType"]), "tier": tier(name),
                     "cards": len(cards), "tricks": int(r["TricksMade"]) if r["TricksMade"].isdigit() else None}
    for p in (a.pbn, a.meta):
        os.makedirs(os.path.dirname(os.path.abspath(p)), exist_ok=True)
    open(a.pbn, "w").write("".join(pbn))
    json.dump(meta, open(a.meta, "w"))
    print(f"{len(cand):,} candidates; wrote {len(meta)}; {bad} skipped as unreadable or illegal", file=sys.stderr)


if __name__ == "__main__":
    main()
