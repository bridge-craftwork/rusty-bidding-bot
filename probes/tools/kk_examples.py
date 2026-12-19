#!/usr/bin/env python3
"""Run the KK Relay book's worked examples through the engine.

The examples are NOT in this repository.  They live in a private,
uncommitted cache (`.rbb-cache/kk-relay/examples.jsonl` of the main
checkout, gitignored), extracted by hand from a book Rick owns, for
internal testing only.  Never commit, paste or publish any of it: this
script prints counts and ids to stdout and writes the per-call detail
(which does carry the cache's tags) only under the cache directory.

Cache line (one JSON object per example):

  {"id": "ch05-p123-1", "chapter": 5, "page": 123, "pdf_page": 140,
   "hands": {"N": "S.H.D.C", "S": "S.H.D.C"},   # only the hands shown
   "dealer": "N"|null, "vul": "None|NS|EW|All"|null,
   "auction": ["1C", "Pass", "1D", ...],
   "tags": [...],      # free text, one per call, what the call shows
   "topic": "hand type|end of line|control ask|DCB|interference|grammy|two-to-go|other",
   "notes": "..."}

What it does, per example:

* **Validate** (`--validate-only` stops here): 13 cards a hand, no card
  twice across the hands, bids ascend, X only over an opponent's bid, XX
  only over an opponent's X.  Failures are listed by id.
* **Expand** the auction.  An auction with no Pass and no X/XX in it
  (an uncontested relay sequence recorded as one side's calls only) gets
  the opponents' Passes put back between the calls.  The dealer is the
  cache's, else the opener's seat as the book draws it: N for N/S hands,
  W for W/E hands (also for a lone hand).  No hands and no dealer: the
  example is `unseated` and not run.
* **Decide**: for every call made by a seat whose hand the book shows,
  `rbb call --batch` is asked what the engine bids after the book's
  auction so far.  The example matches when every such call agrees.
* **Read**: `rbb bid rules --batch --call` says whether any rule can
  make each book call (and which module), `rbb explain-auction --json`
  gives the engine's reading of each call (explanation, rule, HCP
  range).  The tag is set beside it in the detail file, with mechanical
  checks where the tag states numbers: HCP, controls (A=2, K=1) and suit
  lengths against the shown hand, and HCP / lengths against the engine's
  reading.

The card is the stock `Standard-Modern-Precision` with the conventions
that play KK Relay switched on (`bidding_conventions/kk_relay`,
`bidding_conventions/grammy`, `bidding_conventions/two_to_go`; the
treatments `kk_relay:control_ask` and `kk_relay:denial_cuebids` default
on).  `--card` takes any card file or stock name instead.

  probes/tools/kk_examples.py [--cache FILE] [--rbb target/release/rbb] [--rules PACK]
                              [--detail FILE] [--only ch05,ch14] [--limit N]
                              [--workers 2] [--show ID] [--validate-only]
  probes/tools/kk_examples.py --self-test

Light: run it through `cpu-gate.sh -c 2` if the cache is large.
"""
import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
MAIN_CHECKOUT = "/Volumes/Express2T/Development/GitHub/rusty-bidding-bot"
DEFAULT_CACHE = os.path.join(MAIN_CHECKOUT, ".rbb-cache/kk-relay/examples.jsonl")
DEFAULT_RBB = os.path.join(MAIN_CHECKOUT, "target/release/rbb")
sys.path.insert(0, HERE)
import stock_cards  # noqa: E402

BASE_CARD = stock_cards.card_file("Standard-Modern-Precision", ("json",))
KK_FIELDS = [
    "bidding_conventions/kk_relay",
    "bidding_conventions/grammy",
    "bidding_conventions/two_to_go",
]

SEATS = "NESW"
SEAT_NAMES = {"North": "N", "East": "E", "South": "S", "West": "W"}
RANKS = "AKQJT98765432"
STRAINS = {"C": 0, "D": 1, "H": 2, "S": 3, "NT": 4}
STRAIN_FROM_JSON = {"Clubs": "C", "Diamonds": "D", "Hearts": "H", "Spades": "S", "NoTrump": "NT"}
SUITS = "SHDC"
SUIT_WORDS = {"spades": 0, "spade": 0, "hearts": 1, "heart": 1, "diamonds": 2, "diamond": 2,
              "clubs": 3, "club": 3}
HCP_VAL = {"A": 4, "K": 3, "Q": 2, "J": 1}
CTL_VAL = {"A": 2, "K": 1}


# ---------------------------------------------------------------- calls

def norm_call(c):
    """Cache call text to rbb's spelling: Pass, X, XX, 1NT, 2C ..."""
    c = str(c).strip().upper().replace("♣", "C").replace("♦", "D").replace("♥", "H").replace("♠", "S")
    if c in ("P", "PASS", "-"):
        return "Pass"
    if c in ("X", "DBL", "DOUBLE"):
        return "X"
    if c in ("XX", "RDBL", "REDOUBLE"):
        return "XX"
    m = re.fullmatch(r"([1-7])\s*(NT|N|C|D|H|S)", c)
    if not m:
        return None
    return m.group(1) + ("NT" if m.group(2) == "N" else m.group(2))


def call_from_json(c):
    """The engine's call JSON ({"Bid": {...}} / "Pass" / "Double") as norm_call."""
    if isinstance(c, str):
        return {"Pass": "Pass", "Double": "X", "Redouble": "XX"}.get(c, c)
    if isinstance(c, dict):
        if "Bid" in c:
            b = c["Bid"]
            return str(b["level"]) + STRAIN_FROM_JSON[b["strain"]]
        for k in ("Double", "Redouble", "Pass"):
            if k in c:
                return {"Pass": "Pass", "Double": "X", "Redouble": "XX"}[k]
    return None


def bid_rank(c):
    return (int(c[0]) - 1) * 5 + STRAINS[c[1:]]


def legal_auction(calls, dealer=None):
    """Return an error string, or None.  Call i is by seat i mod 4 from the dealer."""
    last_bid_idx = None
    x_idx = None      # index of a live double
    xx = False
    last_bid = None
    for i, c in enumerate(calls):
        if c is None:
            return "unreadable call at %d" % i
        if c == "Pass":
            continue
        if c == "X":
            if last_bid_idx is None or x_idx is not None or xx:
                return "X at %d with no bid to double" % i
            if (i - last_bid_idx) % 2 == 0:
                return "X at %d of own side's bid" % i
            x_idx = i
            continue
        if c == "XX":
            if x_idx is None or xx:
                return "XX at %d with no double to redouble" % i
            if (i - x_idx) % 2 == 0:
                return "XX at %d of own side's double" % i
            xx = True
            continue
        if last_bid is not None and bid_rank(c) <= bid_rank(last_bid):
            return "bid %s at %d does not ascend" % (c, i)
        last_bid, last_bid_idx = c, i
        x_idx, xx = None, False
    return None


def uncontested_style(ex):
    """True when the auction is one side's calls only (no Pass, no X/XX)."""
    a = [norm_call(c) for c in ex["auction"]]
    return bool(a) and all(c not in ("Pass", "X", "XX") for c in a) and \
        ex.get("topic") != "interference"


def expand(ex):
    """(dealer, calls, expanded) for an example; dealer may be None."""
    calls = [norm_call(c) for c in ex["auction"]]
    expanded = False
    if uncontested_style(ex):
        out = []
        for i, c in enumerate(calls):
            if i:
                out.append("Pass")
            out.append(c)
        calls, expanded = out, True
    dealer = ex.get("dealer")
    if dealer is None:
        h = set(ex.get("hands", {}))
        if h and h <= {"N", "S"}:
            dealer = "N"
        elif h and h <= {"E", "W"}:
            dealer = "W"
        elif len(h) >= 2:
            dealer = "N" if "N" in h else None
        # (a lone hand is taken to sit where the book draws it: W or N opens)
    return dealer, calls, expanded


# ---------------------------------------------------------------- hands

def parse_hand(h):
    """'S.H.D.C' -> four strings, or None."""
    parts = h.split(".")
    if len(parts) != 4:
        return None
    return parts


def hand_stats(h):
    parts = parse_hand(h)
    if not parts:
        return None
    return {
        "len": [len(p) for p in parts],
        "hcp": sum(HCP_VAL.get(ch, 0) for p in parts for ch in p),
        "controls": sum(CTL_VAL.get(ch, 0) for p in parts for ch in p),
    }


def validate_example(ex):
    """List of problem strings (empty when fine)."""
    probs = []
    seen = {}
    for seat, h in (ex.get("hands") or {}).items():
        if seat not in SEATS:
            probs.append("unknown seat %r" % seat)
            continue
        parts = parse_hand(h)
        if not parts:
            probs.append("%s: not S.H.D.C" % seat)
            continue
        n = 0
        for si, p in enumerate(parts):
            for ch in p:
                if ch not in RANKS + "x":
                    probs.append("%s: bad card %r" % (seat, ch))
                    continue
                n += 1
                if ch != "x" and (si, ch) in seen:
                    probs.append("%s%s%s held by %s and %s" % (SUITS[si], ch, "", seen[(si, ch)], seat))
                if ch != "x":
                    seen[(si, ch)] = seat
            if len(set(p.replace("x", ""))) != len(p.replace("x", "")):
                probs.append("%s: repeated card in a suit" % seat)
        if n != 13:
            probs.append("%s: %d cards" % (seat, n))
    err = legal_auction(expand(ex)[1], None)
    if err:
        probs.append("auction: " + err)
    tags = ex.get("tags")
    if tags is not None and len(tags) != len(ex["auction"]):
        probs.append("tags %d for %d calls" % (len(tags), len(ex["auction"])))
    return probs


# ---------------------------------------------------------------- tags

HCP_RE = re.compile(r"(\d+)\s*(?:-|–|to)\s*(\d+)\s*hcp|(\d+)\s*\+\s*hcp|(\d+)\s*hcp", re.I)
CTL_RE = re.compile(r"(\d+)\s*(\+)?\s*controls?", re.I)
LEN_RE = re.compile(r"(\d+)\s*(\+)?\s*(spades?|hearts?|diamonds?|clubs?)", re.I)


def tag_numbers(tag):
    """What a free-text tag states that can be checked mechanically."""
    out = {}
    m = HCP_RE.search(tag)
    if m:
        if m.group(1):
            out["hcp"] = (int(m.group(1)), int(m.group(2)))
        elif m.group(3):
            out["hcp"] = (int(m.group(3)), 99)
        else:
            out["hcp"] = (int(m.group(4)), int(m.group(4)))
    m = CTL_RE.search(tag)
    if m:
        n = int(m.group(1))
        out["controls"] = (n, 99 if m.group(2) else n)
    lens = []
    for m in LEN_RE.finditer(tag):
        n = int(m.group(1))
        lens.append((SUIT_WORDS[m.group(3).lower()], n, 99 if m.group(2) else n))
    if lens:
        out["lens"] = lens
    return out


def check_tag_vs_hand(nums, st):
    """{'hcp': True/False, ...} for the numbers the tag states, against a hand."""
    res = {}
    if "hcp" in nums:
        res["hcp"] = nums["hcp"][0] <= st["hcp"] <= nums["hcp"][1]
    if "controls" in nums:
        res["controls"] = nums["controls"][0] <= st["controls"] <= nums["controls"][1]
    if "lens" in nums:
        res["lens"] = all(lo <= st["len"][s] <= hi for s, lo, hi in nums["lens"])
    return res


def overlap(a, b):
    return a[0] <= b[1] and b[0] <= a[1]


def check_tag_vs_reading(nums, know):
    """Relation of the tag's numbers to the engine's knowledge of the caller."""
    res = {}
    if not know:
        return res
    if "hcp" in nums and know.get("hcp"):
        r = (know["hcp"]["lo"], know["hcp"]["hi"])
        t = nums["hcp"]
        res["hcp"] = "same" if r == t else ("inside" if t[0] <= r[0] and r[1] <= t[1] else
                                            ("overlap" if overlap(r, t) else "disjoint"))
    if "lens" in nums and know.get("len"):
        rel = []
        for s, lo, hi in nums["lens"]:
            r = (know["len"][s]["lo"], know["len"][s]["hi"])
            rel.append("same" if r == (lo, hi) else ("inside" if lo <= r[0] and r[1] <= hi else
                                                     ("overlap" if overlap(r, (lo, hi)) else "disjoint")))
        res["lens"] = "disjoint" if "disjoint" in rel else ("overlap" if "overlap" in rel else
                                                           ("inside" if "inside" in rel else "same"))
    return res


# ---------------------------------------------------------------- rbb

class Rbb:
    def __init__(self, binary, card, rules=None):
        self.binary, self.card = binary, card
        self.rules = ["--rules", rules] if rules else []

    def batch(self, args, rows, timeout=600):
        if not rows:
            return []
        inp = "\n".join(json.dumps(r) for r in rows) + "\n"
        p = subprocess.run([self.binary] + args + ["-c", self.card, "--batch"] + self.rules, input=inp,
                           capture_output=True, text=True, timeout=timeout)
        out = [json.loads(l) for l in p.stdout.splitlines() if l.strip()]
        if len(out) != len(rows):
            raise RuntimeError("rbb %s: %d answers for %d positions: %s" %
                               (args[0], len(out), len(rows), p.stderr[-300:]))
        return out

    def explain(self, auction, dealer, vul):
        cmd = [self.binary, "explain-auction", "-a", " ".join(auction), "-d", dealer,
               "-c", self.card, "--json"] + self.rules
        if vul:
            cmd += ["-v", vul]
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=120)
        try:
            return json.loads(p.stdout)
        except ValueError:
            return {"error": (p.stderr or p.stdout)[-300:]}


def make_card(base, out_dir):
    """Base card with the KK Relay conventions on; returns the file path."""
    with open(base) as f:
        card = json.load(f)
    for k in KK_FIELDS:
        card.setdefault("conventions", {}).setdefault(k, {})["play"] = True
    path = os.path.join(out_dir, "card-kk-relay.json")
    with open(path, "w") as f:
        json.dump(card, f)
    return path


# ---------------------------------------------------------------- run

def run_examples(examples, rbb, workers=2):
    """One result dict per example."""
    results = {}
    dec_rows, dec_keys, rule_rows, rule_keys = [], [], [], []
    plans = {}
    for ex in examples:
        dealer, calls, expanded = expand(ex)
        r = {"id": ex["id"], "chapter": ex.get("chapter"), "topic": ex.get("topic"),
             "expanded": expanded, "dealer": dealer, "calls": [], "status": None}
        results[ex["id"]] = r
        probs = validate_example(ex)
        if probs:
            r["status"], r["problems"] = "invalid", probs
            continue
        if dealer is None:
            r["status"] = "unseated"
            continue
        plans[ex["id"]] = (ex, dealer, calls, expanded)
        tags = ex.get("tags") or []
        for i, c in enumerate(calls):
            seat = SEATS[(SEATS.index(dealer) + i) % 4]
            tag = None
            if expanded:
                if i % 2 == 0 and i // 2 < len(tags):
                    tag = tags[i // 2]
            elif i < len(tags):
                tag = tags[i]
            entry = {"i": i, "seat": seat, "book": c, "tag": tag, "hand_known": seat in ex["hands"]}
            r["calls"].append(entry)
            pos = {"auction": " ".join(calls[:i]), "dealer": dealer, "id": "%s#%d" % (ex["id"], i)}
            if ex.get("vul"):
                pos["vul"] = ex["vul"]
            rule_rows.append(dict(pos, call=c))
            rule_keys.append((ex["id"], i))
            if entry["hand_known"]:
                dec_rows.append(dict(pos, hand=ex["hands"][seat]))
                dec_keys.append((ex["id"], i))
    # deciding
    for (eid, i), ans in zip(dec_keys, rbb.batch(["call"], dec_rows)):
        e = results[eid]["calls"][i]
        if "error" in ans:
            e["decide"] = {"error": ans["error"]}
            continue
        ours = call_from_json(ans.get("call"))
        e["decide"] = {"ours": ours, "match": ours == e["book"],
                       "rule": (ans.get("rule") or {}).get("module"),
                       "explanation": ans.get("explanation")}
    # which rule can make the book call
    for (eid, i), ans in zip(rule_keys, rbb.batch(["bid", "rules"], rule_rows)):
        e = results[eid]["calls"][i]
        if "error" in ans:
            e["rules"] = {"error": ans["error"]}
            continue
        mods = sorted({(c.get("rule") or {}).get("module") for c in ans.get("candidates", [])
                       if c.get("call") == e["book"]} - {None})
        e["rules"] = {"modules": mods, "any": bool(mods)}

    # our reading of each call
    def read(eid):
        ex, dealer, calls, expanded = plans[eid]
        return eid, rbb.explain(calls, dealer, ex.get("vul"))
    with ThreadPoolExecutor(max_workers=max(1, workers)) as pool:
        for eid, rows in pool.map(read, plans):
            r = results[eid]
            if not isinstance(rows, list):
                r["reading_error"] = rows.get("error") if isinstance(rows, dict) else "unreadable"
                continue
            for e in r["calls"]:
                if e["i"] >= len(rows):
                    continue
                step = rows[e["i"]].get("step", {})
                know = step.get("knowledge")
                e["reading"] = {
                    "explanation": step.get("explanation"),
                    "module": (step.get("rule") or {}).get("module"),
                    "artificial": step.get("artificial"),
                    "hcp": [know["hcp"]["lo"], know["hcp"]["hi"]] if know and know.get("hcp") else None,
                }
                st = hand_stats(plans[eid][0]["hands"][e["seat"]]) if e["hand_known"] else None
                nums = tag_numbers(e["tag"]) if e.get("tag") else {}
                if nums:
                    e["tag_numbers"] = {k: v for k, v in nums.items() if k != "lens"} | (
                        {"lens": [list(x) for x in nums["lens"]]} if "lens" in nums else {})
                    if st:
                        e["tag_vs_hand"] = check_tag_vs_hand(nums, st)
                    chk = check_tag_vs_reading(nums, know)
                    if chk:
                        e["tag_vs_reading"] = chk
    for eid, r in results.items():
        if r["status"] is not None:
            continue
        decided = [e for e in r["calls"] if "decide" in e and "match" in e["decide"]]
        if not decided:
            r["status"] = "no-hand"
        else:
            r["status"] = "match" if all(e["decide"]["match"] for e in decided) else "mismatch"
    return results


def summarize(examples, results, out=sys.stdout):
    by_id = {e["id"]: e for e in examples}
    w = out.write
    w("examples: %d\n" % len(results))
    st = Counter(r["status"] for r in results.values())
    w("status: " + ", ".join("%s %d" % kv for kv in sorted(st.items())) + "\n")
    full = sum(1 for e in examples if len(e.get("hands") or {}) == 4)
    w("hands shown: 4 hands %d, 2-3 hands %d, 1 hand %d, none %d\n" % (
        full, sum(1 for e in examples if len(e.get("hands") or {}) in (2, 3)),
        sum(1 for e in examples if len(e.get("hands") or {}) == 1),
        sum(1 for e in examples if not e.get("hands"))))
    for key, label in (("chapter", "chapter"), ("topic", "topic")):
        w("\nby %s (match / mismatch / no-hand / other)\n" % label)
        agg = defaultdict(Counter)
        for r in results.values():
            agg[r[key]][r["status"]] += 1
        for k in sorted(agg, key=lambda x: (x is None, str(x).zfill(3))):
            c = agg[k]
            other = sum(c.values()) - c["match"] - c["mismatch"] - c["no-hand"]
            w("  %-16s %4d  %4d / %4d / %4d / %4d\n" % (k, sum(c.values()), c["match"], c["mismatch"],
                                                      c["no-hand"], other))
    calls = [e for r in results.values() for e in r["calls"]]
    dec = [e for e in calls if "decide" in e and "match" in e["decide"]]
    w("\ncalls: %d, with a hand %d (our call matches %d)\n" % (
        len(calls), len(dec), sum(1 for e in dec if e["decide"]["match"])))
    rl = [e for e in calls if "rules" in e and "any" in e["rules"]]
    w("calls some rule can make: %d of %d\n" % (sum(1 for e in rl if e["rules"]["any"]), len(rl)))
    mech = Counter()
    for e in calls:
        for k, v in (e.get("tag_vs_hand") or {}).items():
            mech["tag vs hand %s %s" % (k, "ok" if v else "FAIL")] += 1
        for k, v in (e.get("tag_vs_reading") or {}).items():
            mech["tag vs our reading %s %s" % (k, v)] += 1
    if mech:
        w("\nmechanical checks of tags\n")
        for k in sorted(mech):
            w("  %-40s %d\n" % (k, mech[k]))
    bad = [r for r in results.values() if r["status"] == "invalid"]
    if bad:
        w("\nINVALID examples (%d): %s\n" % (len(bad), ", ".join(r["id"] for r in bad)))
        for r in bad[:50]:
            w("  %s: %s\n" % (r["id"], "; ".join(r["problems"])))
    err = [r["id"] for r in results.values() if r.get("reading_error")]
    if err:
        w("\nexplain-auction failed for %d: %s\n" % (len(err), ", ".join(err[:30])))
    _ = by_id


def show(example, result, out=sys.stdout):
    """One example side by side: for a terminal, never for a report."""
    out.write("%s  status %s  dealer %s\n" % (result["id"], result["status"], result["dealer"]))
    for e in result["calls"]:
        d = e.get("decide") or {}
        rd = e.get("reading") or {}
        out.write("  %d %s %-4s ours=%-4s tag=%r | reading=%r (%s) | rules=%s\n" % (
            e["i"], e["seat"], e["book"], d.get("ours", "-"), e.get("tag"), rd.get("explanation"),
            rd.get("module"), (e.get("rules") or {}).get("modules")))


def load_cache(path, only=None, limit=None):
    out = []
    with open(path) as f:
        for n, line in enumerate(f, 1):
            line = line.strip()
            if not line:
                continue
            try:
                ex = json.loads(line)
            except ValueError as err:
                print("cache line %d unreadable: %s" % (n, err), file=sys.stderr)
                continue
            if only and not any(ex["id"].startswith(p) for p in only):
                continue
            out.append(ex)
    return out[:limit] if limit else out


# ---------------------------------------------------------------- self-test

SYNTHETIC = [
    # own hands, not the book's: a 1C opener with a balanced 17, a 1S positive
    {"id": "t-1", "chapter": 0, "page": 0, "hands": {"W": "AK4.KQ3.QJ75.AK2", "E": "QJ872.J64.K3.Q95"},
     "dealer": "W", "vul": "None", "auction": ["1C", "1S", "1NT", "2H"],
     "tags": ["strong, 16+ HCP", "9+ HCP, 5+ spades", "relay", "step, 4 HCP"], "topic": "hand type",
     "notes": "synthetic"},
    # a contested one with X and XX
    {"id": "t-2", "chapter": 0, "page": 0, "hands": {"N": "AQ4.K83.AJ72.Q94"}, "dealer": "N",
     "vul": "All", "auction": ["1C", "1H", "X", "XX", "Pass"], "tags": ["", "", "", "", ""],
     "topic": "interference", "notes": "synthetic"},
    # invalid: 12 cards, duplicate card, non-ascending
    {"id": "t-bad", "chapter": 0, "page": 0, "hands": {"N": "AKQ.AKQ.AKQ.AKQ", "S": "AKQJ.QJT.KQJ.AKQ"},
     "dealer": "N", "vul": None, "auction": ["2H", "2D"], "tags": ["", ""], "topic": "other", "notes": ""},
    # no dealer, single hand: cannot be seated
    {"id": "t-one", "chapter": 0, "page": 0, "hands": {}, "dealer": None,
     "vul": None, "auction": ["1C", "1D"], "tags": ["", ""], "topic": "other", "notes": ""},
]


def self_test(rbb_path):
    # validators
    assert norm_call("P") == "Pass" and norm_call("dbl") == "X" and norm_call("1n") == "1NT"
    assert norm_call("2♥") == "2H" and norm_call("8C") is None
    assert legal_auction(["1C", "Pass", "1D", "X", "XX", "Pass"]) is None
    assert legal_auction(["1C", "X", "XX"]) is None
    assert legal_auction(["1C", "Pass", "X"]) is not None          # double of own side's bid
    assert legal_auction(["1C", "Pass", "Pass", "X"]) is None      # index 3 doubles index 0
    assert legal_auction(["X"]) is not None
    assert legal_auction(["1C", "XX"]) is not None
    assert legal_auction(["1H", "1S", "2D", "2C"]) is not None     # 2C under 2D
    assert legal_auction(["1C", "X", "Pass", "XX"]) is not None    # partner's pass between: own side's double
    assert hand_stats("AK4.KQ3.QJ75.AK2")["hcp"] == 22
    assert hand_stats("AK4.KQ3.QJ75.AK2")["controls"] == 7
    assert validate_example(SYNTHETIC[0]) == []
    assert validate_example(SYNTHETIC[1]) == []
    bad = validate_example(SYNTHETIC[2])
    assert any("cards" in p or "held by" in p for p in bad), bad
    assert any("ascend" in p for p in bad), bad
    assert tag_numbers("9-12 HCP, 5+ spades, 2 controls") == {
        "hcp": (9, 12), "controls": (2, 2), "lens": [(0, 5, 99)]}
    assert check_tag_vs_hand(tag_numbers("13+ HCP"), hand_stats("AK4.KQ3.QJ75.AK2")) == {"hcp": True}
    know = {"hcp": {"lo": 9, "hi": 12}, "len": [{"lo": 5, "hi": 8}] + [{"lo": 0, "hi": 6}] * 3}
    assert check_tag_vs_reading(tag_numbers("9-12 HCP, 5+ spades"), know) == {"hcp": "same", "lens": "inside"}
    assert expand(SYNTHETIC[0])[2] is True and expand(SYNTHETIC[0])[1][1] == "Pass"
    assert expand(SYNTHETIC[1])[2] is False
    assert expand(SYNTHETIC[3])[0] is None
    print("self-test: validators ok")
    if not os.path.exists(rbb_path):
        print("self-test: %s not found, skipping the engine run" % rbb_path)
        return 0
    with tempfile.TemporaryDirectory() as td:
        card = make_card(BASE_CARD, td)
        results = run_examples(SYNTHETIC, Rbb(rbb_path, card), workers=1)
        assert results["t-bad"]["status"] == "invalid"
        assert results["t-one"]["status"] == "unseated"
        for k in ("t-1", "t-2"):
            assert results[k]["status"] in ("match", "mismatch", "no-hand"), results[k]["status"]
        assert results["t-1"]["calls"][0]["decide"]["ours"] is not None
        assert len(results["t-1"]["calls"]) == 7          # 4 calls plus 3 restored Passes
        assert results["t-1"]["calls"][0]["tag_vs_hand"] == {"hcp": True}
        import io
        buf = io.StringIO()
        summarize(SYNTHETIC, results, buf)
        assert "examples: 4" in buf.getvalue() and "INVALID examples (1): t-bad" in buf.getvalue()
        print(buf.getvalue())
    print("self-test: ok")
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--cache", default=DEFAULT_CACHE, help="the private examples.jsonl")
    ap.add_argument("--rbb", default=DEFAULT_RBB, help="the rbb binary (read-only use)")
    ap.add_argument("--rules", help="a pack checkout or snapshot instead of the compiled-in rules")
    ap.add_argument("--card", help="a card file or stock name instead of the generated KK Relay card")
    ap.add_argument("--detail", help="detail file (default: detail.jsonl next to the cache)")
    ap.add_argument("--only", help="comma-separated id prefixes, e.g. ch05,ch14-p230")
    ap.add_argument("--limit", type=int)
    ap.add_argument("--workers", type=int, default=2)
    ap.add_argument("--show", help="print one example side by side (tags and all) to the terminal")
    ap.add_argument("--validate-only", action="store_true")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        return self_test(a.rbb)
    if not os.path.exists(a.cache):
        print("no cache at %s (it is private and never committed; see the docstring)" % a.cache,
              file=sys.stderr)
        return 2
    only = a.only.split(",") if a.only else None
    examples = load_cache(a.cache, only, a.limit)
    if a.validate_only:
        bad = [(e["id"], validate_example(e)) for e in examples]
        bad = [(i, p) for i, p in bad if p]
        print("examples %d, invalid %d" % (len(examples), len(bad)))
        for i, p in bad:
            print("  %s: %s" % (i, "; ".join(p)))
        return 1 if bad else 0
    cache_dir = os.path.dirname(os.path.abspath(a.cache))
    card = a.card or make_card(BASE_CARD, cache_dir)
    results = run_examples(examples, Rbb(a.rbb, card, a.rules), a.workers)
    detail = a.detail or os.path.join(cache_dir, "detail.jsonl")
    with open(detail, "w") as f:
        for r in results.values():
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
    if a.show:
        ex = next((e for e in examples if e["id"] == a.show), None)
        if ex is None or a.show not in results:
            print("no example %s" % a.show, file=sys.stderr)
            return 2
        show(ex, results[a.show])
        return 0
    summarize(examples, results)
    print("\ndetail: %s" % detail)
    return 0


if __name__ == "__main__":
    sys.exit(main())
