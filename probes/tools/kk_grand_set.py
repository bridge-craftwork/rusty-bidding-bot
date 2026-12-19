#!/usr/bin/env python3
"""The recorded grand set for KK Relay (docs/kk-relay-design.md, 7.4) and its counts.

Replaces the unrecorded .rbb-cache/slam67/grand-shape.pbn. Internal use: the deals
are Pavlicek's (no licence), so the set lives in .rbb-cache/kk-relay/grand-set/ and
is never committed.

  # 1. candidates: the deals of the Pavlicek index where one side (rotated to
  #    North-South) makes thirteen tricks double dummy in some strain, the
  #    opener-to-be holds 15+ and his partner 9+ (a cheap prefilter; the engine
  #    decides below).  The command is printed by `select-cmd`.
  probes/tools/kk_grand_set.py select-cmd
  # 2. filter with the engine and write the set (+ README.md):
  probes/tools/kk_grand_set.py build --candidates cand.pbn --out DIR [--rules PACK]
  # 3. counts (grands and small slams, KK off and on; the L5 reading):
  probes/tools/kk_grand_set.py count --set DIR/grand-set.pbn --rules PACK [--contested]

Eligible board (all of it from the rules in force, `--rules`, on the card
Standard-Modern-Precision, not vulnerable-specific, IMPs):
  * N/S make 13 tricks double dummy in some strain (the candidate's table);
  * the first North or South seat to speak from the dealer opens 1C (SMP, KK off);
  * that hand's partner answers with a positive under KK, i.e. not 1D;
  * East and West are silent: each, asked once after passes alone (the slam-bench
    silence check, docs/slam-bench/SCHEMA.md) and once over the 1C opening, passes.
Silent boards go to grand-set.pbn, the rest of the deals that pass the first three
conditions to grand-set-contested.pbn.  One board per deal (DealKey), the first
rotation that qualifies, then a seeded shuffle and the first --size (10000).

Everything runs `rbb call --batch` / `bid-pbn`: run it under cpu-gate (-c 4).
"""
import argparse
import json
import os
import random
import re
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
MAIN = "/Volumes/Express2T/Development/GitHub/rusty-bidding-bot"
RBB = os.path.join(MAIN, "target/release/rbb")
sys.path.insert(0, HERE)
import stock_cards  # noqa: E402

BASE_CARD = stock_cards.card_file("Standard-Modern-Precision", ("json",))
SEATS = "NESW"
STRAINS = [("C", "clubs"), ("D", "diamonds"), ("H", "hearts"), ("S", "spades"), ("NT", "notrumps")]
WHERE = ("hcp(north) >= 15 && hcp(south) >= 9 && ("
         + " || ".join("tricks(%s,%s)>=13" % (d, s) for d in ("north", "south") for _, s in STRAINS) + ")")
SELECT_ARGS = ["select", "--from", "pavlicek:1M@3", "--rotate", "--where", WHERE]


def select_cmd(out="cand.pbn"):
    return "rbb " + " ".join(SELECT_ARGS[:6]) + " --where '" + WHERE + "' --pbn " + out


# ---------------------------------------------------------------- PBN
def read_boards(path):
    boards, cur = [], {}
    for line in open(path):
        line = line.rstrip("\n")
        m = re.match(r'\[(\w+) "(.*)"\]', line)
        if m:
            k, v = m.groups()
            if k == "Event" and cur:
                boards.append(cur)
                cur = {}
            cur[k] = v
        elif cur and re.match(r"^[NESW]\s+(NT|S|H|D|C)\s+\d+$", line.strip()):
            cur.setdefault("table", []).append(line.strip())
    if cur:
        boards.append(cur)
    return boards


def hands_of(deal):
    first, rest = deal.split(":")
    order = SEATS[SEATS.index(first):] + SEATS[:SEATS.index(first)]
    return dict(zip(order, rest.split()))


def write_board(f, n, b, extra=()):
    f.write('[Event "KK Relay grand set"]\n[Board "%d"]\n[Dealer "%s"]\n[Vulnerable "%s"]\n' % (
        n, b["Dealer"], b["Vulnerable"]))
    f.write('[Deal "%s"]\n' % b["Deal"])
    for k in ("Source", "DealKey", "RecordIndex", "Rotation"):
        if k in b:
            f.write('[%s "%s"]\n' % (k, b[k]))
    for k, v in extra:
        f.write('[%s "%s"]\n' % (k, v))
    f.write('[OptimumResultTable "Declarer;Denomination\\2R;Result\\2R"]\n')
    for t in b.get("table", []):
        f.write(t + "\n")
    f.write("\n")


# ---------------------------------------------------------------- engine
def call_batch(rows, card, rules):
    if not rows:
        return []
    cmd = [RBB, "call", "--batch", "-c", card] + (["--rules", rules] if rules else [])
    p = subprocess.run(cmd, input="\n".join(json.dumps(r) for r in rows) + "\n", capture_output=True, text=True)
    out = [json.loads(l) for l in p.stdout.splitlines() if l.strip()]
    if len(out) != len(rows):
        raise RuntimeError("call --batch: %d answers for %d rows: %s" % (len(out), len(rows), p.stderr[-300:]))
    return out


def call_text(o):
    c = o.get("call")
    if isinstance(c, dict) and "Bid" in c:
        return str(c["Bid"]["level"]) + {"Clubs": "C", "Diamonds": "D", "Hearts": "H", "Spades": "S",
                                          "NoTrump": "NT"}[c["Bid"]["strain"]]
    return {"Pass": "Pass", "Double": "X", "Redouble": "XX"}.get(c, str(c))


def make_cards(tmp):
    base = json.load(open(BASE_CARD))
    on = json.loads(json.dumps(base))
    on.setdefault("conventions", {}).setdefault("bidding_conventions/kk_relay", {})["play"] = True
    off = json.loads(json.dumps(base))
    off.setdefault("conventions", {}).setdefault("bidding_conventions/kk_relay", {})["play"] = False
    a, b = os.path.join(tmp, "smp-kk-off.json"), os.path.join(tmp, "smp-kk-on.json")
    json.dump(off, open(a, "w"))
    json.dump(on, open(b, "w"))
    return a, b


def vul_text(v):
    return {"None": "None", "NS": "NS", "EW": "EW", "All": "All"}.get(v, v)


def classify(boards, off, on, rules):
    """Per board: opener, KK positive, silence flags (engine calls, batched)."""
    info = []
    # round 1: the first N/S seat from the dealer
    rows = []
    for i, b in enumerate(boards):
        h = hands_of(b["Deal"])
        d = SEATS.index(b["Dealer"])
        first = next(k for k in range(4) if SEATS[(d + k) % 4] in "NS")
        seat = SEATS[(d + first) % 4]
        rows.append({"hand": h[seat], "auction": " ".join(["Pass"] * first), "dealer": b["Dealer"],
                     "vul": vul_text(b["Vulnerable"]), "id": i})
        info.append({"first_pos": first, "first_seat": seat})
    res = call_batch(rows, off, rules)
    # round 2: the second N/S seat for those whose first passed
    rows2, idx2 = [], []
    for i, (b, r) in enumerate(zip(boards, res)):
        c = call_text(r)
        info[i]["first_call"] = c
        if c == "1C":
            info[i]["opener"] = info[i]["first_seat"]
        elif c == "Pass":
            h = hands_of(b["Deal"])
            d = SEATS.index(b["Dealer"])
            k = info[i]["first_pos"] + 2
            seat = SEATS[(d + k) % 4]
            rows2.append({"hand": h[seat], "auction": " ".join(["Pass"] * k), "dealer": b["Dealer"],
                          "vul": vul_text(b["Vulnerable"]), "id": i})
            idx2.append((i, k, seat))
    for (i, k, seat), r in zip(idx2, call_batch(rows2, off, rules)):
        if call_text(r) == "1C":
            info[i]["opener"] = seat
    # round 3: the responder's call on the KK card; E/W silence
    rows3, idx3, rows4, rows5 = [], [], [], []
    for i, b in enumerate(boards):
        op = info[i].get("opener")
        if not op:
            continue
        h = hands_of(b["Deal"])
        d = SEATS.index(b["Dealer"])
        pos = (SEATS.index(op) - d) % 4
        resp = SEATS[(SEATS.index(op) + 2) % 4]
        # the responder, after the passes, 1C and the next player's pass
        rows3.append({"hand": h[resp], "auction": " ".join(["Pass"] * pos + ["1C", "Pass"]),
                      "dealer": b["Dealer"], "vul": vul_text(b["Vulnerable"]), "id": i})
        idx3.append(i)
        # E/W asked once after passes alone (the slam-bench silence check)
        for s in "EW":
            k = (SEATS.index(s) - d) % 4
            rows4.append({"hand": h[s], "auction": " ".join(["Pass"] * k), "dealer": b["Dealer"],
                          "vul": vul_text(b["Vulnerable"]), "id": "%d%s" % (i, s)})
        # and the E/W seat that follows the opener, over the 1C
        nxt = SEATS[(SEATS.index(op) + 1) % 4]
        rows5.append({"hand": h[nxt], "auction": " ".join(["Pass"] * pos + ["1C"]), "dealer": b["Dealer"],
                      "vul": vul_text(b["Vulnerable"]), "id": i})
    for i, r in zip(idx3, call_batch(rows3, on, rules)):
        info[i]["resp_call"] = call_text(r)
    r4 = call_batch(rows4, off, rules)
    for j, r in enumerate(r4):
        i = int(rows4[j]["id"][:-1])
        info[i].setdefault("ew_open", []).append(call_text(r))
    for row, r in zip(rows5, call_batch(rows5, off, rules)):
        info[row["id"]]["ew_over1c"] = call_text(r)
    return info


def cmd_build(a):
    boards = read_boards(a.candidates)
    # one board per deal, the first rotation seen
    seen, uniq = set(), []
    for b in boards:
        k = b.get("DealKey") or b["Deal"]
        if k in seen:
            continue
        seen.add(k)
        uniq.append(b)
    # all rotations of a deal are tried; a deal qualifies through its first qualifying rotation
    by_key = {}
    for b in boards:
        by_key.setdefault(b.get("DealKey") or b["Deal"], []).append(b)
    allb = [b for bs in by_key.values() for b in bs]
    with tempfile.TemporaryDirectory() as tmp:
        off, on = make_cards(tmp)
        info = classify(allb, off, on, a.rules)
    elig = {}
    for b, f in zip(allb, info):
        k = b.get("DealKey") or b["Deal"]
        if f.get("opener") and f.get("resp_call") not in (None, "1D", "Pass"):
            silent = (f.get("ew_open", []) == ["Pass", "Pass"] and f.get("ew_over1c") == "Pass")
            cur = elig.get(k)
            if cur is None or (silent and not cur[2]):
                elig[k] = (b, f, silent)
    rng = random.Random(a.seed)
    silent = sorted([v for v in elig.values() if v[2]], key=lambda v: v[0].get("RecordIndex", "0").zfill(12) + v[0].get("Rotation", ""))
    contested = sorted([v for v in elig.values() if not v[2]], key=lambda v: v[0].get("RecordIndex", "0").zfill(12) + v[0].get("Rotation", ""))
    rng.shuffle(silent)
    rng.shuffle(contested)
    os.makedirs(a.out, exist_ok=True)
    stats = {"candidate_boards": len(allb), "candidate_deals": len(by_key), "eligible_deals": len(elig),
             "silent_eligible": len(silent), "contested_eligible": len(contested)}
    for name, lst, lim in (("grand-set.pbn", silent, a.size), ("grand-set-contested.pbn", contested, a.size)):
        with open(os.path.join(a.out, name), "w") as f:
            for n, (b, fi, s) in enumerate(lst[:lim], 1):
                write_board(f, n, b, [("Opener", fi["opener"]), ("KKResponse", fi["resp_call"])])
        stats[name] = min(len(lst), lim)
    json.dump(stats, open(os.path.join(a.out, "stats.json"), "w"), indent=1)
    readme(a, stats)
    print(json.dumps(stats))


def readme(a, stats):
    open(os.path.join(a.out, "README.md"), "w").write("""# KK Relay grand set

Private (Pavlicek's deals, no licence): never commit or publish any of it.
Replaces `.rbb-cache/slam67/grand-shape.pbn`, whose criteria were never recorded.
Built by `probes/tools/kk_grand_set.py build` (docs/kk-relay-design.md, 7.4).

## Criteria

- N/S make 13 tricks double dummy in some strain (the file's table).
- The first North or South seat to speak, from the board's dealer, opens 1C on
  Standard-Modern-Precision (KK off).
- That hand's partner answers with a positive under KK (any call but 1D) with
  `bidding_conventions/kk_relay` on.
- East and West are silent: each E/W hand, asked once after passes alone (the
  slam-bench silence check, docs/slam-bench/SCHEMA.md), passes, and the E/W seat
  after the opener passes over the 1C. Boards where either bids are the contested
  file (`grand-set-contested.pbn`), reported apart.
- One board per deal (DealKey), the first rotation that qualifies; seeded shuffle
  (seed %d), first %d.

## Selection

Candidates (`rbb select`, rotated so the grand side is North-South; hcp are a
prefilter only, the engine decides openings and responses):

    %s

then `probes/tools/kk_grand_set.py build --candidates cand.pbn --out %s --seed %d --size %d%s`

Rules in force: %s

## Sizes

%s
""" % (a.seed, a.size, select_cmd("cand.pbn"), a.out, a.seed, a.size,
       (" --rules " + a.rules) if a.rules else "", a.rules or "the compiled-in snapshot",
       "\n".join("- %s: %s" % kv for kv in stats.items())))


# ---------------------------------------------------------------- counts
def run_bid_pbn(path, card, rules, out):
    cmd = [RBB, "bid-pbn", "-i", path, "-o", out, "--ns-card", card, "--ew-card", card, "--json", "--par"]
    if rules:
        cmd += ["--rules", rules]
    p = subprocess.run(cmd, capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-400:])
    return [json.loads(l) for l in open(out) if l.strip()]


def level_of(contract):
    return int(contract[0]) if contract and contract[0].isdigit() else 0


def tally(rows):
    t = dict(boards=len(rows), grand_made=0, grand_failed=0, small_made=0, small_failed=0, short=0, passed_out=0)
    ids = {"grand_made": [], "small_made": []}
    for r in rows:
        c = r.get("contract")
        lv = level_of(c)
        tr = (r.get("dd") or {}).get("tricks")
        if not c or c == "Pass" or lv == 0:
            t["passed_out"] += 1
        elif lv == 7:
            k = "grand_made" if tr is not None and tr >= 13 else "grand_failed"
            t[k] += 1
        elif lv == 6:
            k = "small_made" if tr is not None and tr >= 12 else "small_failed"
            t[k] += 1
        else:
            t["short"] += 1
        if lv == 7 and tr is not None and tr >= 13:
            ids["grand_made"].append(r["board"])
        if lv == 6 and tr is not None and tr >= 12:
            ids["small_made"].append(r["board"])
    return t, ids


def points(h):
    """(hcp, declarer points with a long suit, per-suit lengths)."""
    suits = h.split(".")
    hcp = sum({"A": 4, "K": 3, "Q": 2, "J": 1}.get(c, 0) for s in suits for c in s)
    return hcp, [len(s.replace("-", "")) for s in suits]


def partner_state(h, trump_idx):
    """len, dp, tp of a hand for a trump suit (slam.rs sums: length points for the
    declarer side, shortness points capped by the trump length for the dummy side)."""
    hcp, ln = points(h)
    lp = sum(max(0, n - 4) for n in ln)
    sh = 0
    for i, n in enumerate(ln):
        if i == trump_idx:
            continue
        sh += {0: 5, 1: 3, 2: 1}.get(n, 0)
    return ln[trump_idx], hcp + lp, hcp + min(sh, ln[trump_idx])


def slam_check(hand, trump, partner, level, c=0):
    cmd = [RBB, "slam-check", "--hand", hand, "--trump", trump, "--partner",
           "len=%d-%d,dp=%d-%d,tp=%d-%d" % (partner[0], partner[0], partner[1], partner[1], partner[2], partner[2]),
           "--c", str(c)]
    out = subprocess.run(cmd, capture_output=True, text=True).stdout
    verdicts = {}
    for line in out.splitlines():
        m = re.match(r"\s+(\d)([SHDC]|NT)\s+(nv|vul)\s+(IMPs|MP)\s+(Yes|Ask|No)", line)
        if m:
            verdicts[(int(m.group(1)), m.group(3), m.group(4))] = m.group(5)
    return verdicts


def cmd_count(a):
    boards = read_boards(a.set)
    with tempfile.TemporaryDirectory() as tmp:
        off, on = make_cards(tmp)
        r_off = run_bid_pbn(a.set, off, a.rules, os.path.join(tmp, "off.jsonl"))
        r_on = run_bid_pbn(a.set, on, a.rules, os.path.join(tmp, "on.jsonl"))
    t_off, i_off = tally(r_off)
    t_on, i_on = tally(r_on)
    both = len(set(i_off["grand_made"]) & set(i_on["grand_made"]))
    only_on = sorted(set(i_on["grand_made"]) - set(i_off["grand_made"]), key=int)
    only_off = sorted(set(i_off["grand_made"]) - set(i_on["grand_made"]), key=int)
    # (c): the asker's L5 reading, the table's figure: worth at level 7, partner exact
    yes = ask = 0
    halves = [0, 0]
    biddable = []
    for b in boards:
        h = hands_of(b["Deal"])
        op = b.get("Opener", "N")
        resp = SEATS[(SEATS.index(op) + 2) % 4]
        vul = "vul" if b["Vulnerable"] in ("All", "NS" if op in "NS" else "EW") else "nv"
        table = {}
        for t in b.get("table", []):
            seat, den, n = t.split()
            table[(seat, den)] = int(n)
        best = None
        for idx, (code, _) in enumerate([("S", ""), ("H", ""), ("D", ""), ("C", "")]):
            if max(table.get((op, code), 0), table.get((resp, code), 0)) >= 13:
                ln_o = len(h[op].split(".")[idx].replace("-", ""))
                ln_r = len(h[resp].split(".")[idx].replace("-", ""))
                if ln_o + ln_r >= 8:
                    st = partner_state(h[resp], idx)
                    v = slam_check(h[op], code, st, 7)
                    verdict = v.get((7, vul, "IMPs"), "No")
                    if best is None or {"Yes": 2, "Ask": 1, "No": 0}[verdict] > {"Yes": 2, "Ask": 1, "No": 0}[best]:
                        best = verdict
        if best == "Yes":
            yes += 1
            halves[int(b["Board"]) % 2] += 1
            biddable.append(b["Board"])
        elif best == "Ask":
            ask += 1
    res = {"set": a.set, "rules": a.rules or "compiled-in", "boards": len(boards),
           "a_kk_off": t_off, "b_kk_on": t_on, "grands_made_both": both,
           "grands_made_only_kk_on": len(only_on), "grands_made_only_kk_off": len(only_off),
           "c_biddable_in_principle_yes": yes, "c_ask": ask, "c_yes_halves_even_odd": halves}
    print(json.dumps(res, indent=1))
    if a.json:
        json.dump(res, open(a.json, "w"), indent=1)
        json.dump({"only_on": only_on, "only_off": only_off, "biddable": biddable},
                  open(a.json + ".boards", "w"))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("select-cmd")
    b = sub.add_parser("build")
    b.add_argument("--candidates", required=True)
    b.add_argument("--out", required=True)
    b.add_argument("--rules")
    b.add_argument("--seed", type=int, default=20261216)
    b.add_argument("--size", type=int, default=10000)
    c = sub.add_parser("count")
    c.add_argument("--set", required=True)
    c.add_argument("--rules")
    c.add_argument("--json")
    a = ap.parse_args()
    if a.cmd == "select-cmd":
        print(select_cmd())
    elif a.cmd == "build":
        cmd_build(a)
    else:
        cmd_count(a)


if __name__ == "__main__":
    main()
