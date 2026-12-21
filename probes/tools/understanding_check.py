#!/usr/bin/env python3
"""Auction understanding check: what the engine knows about a hand after an
auction, against the hands our own rules really bid that way, and against
the hands the simulator's dealer3 script deals from that knowledge
(docs/TOOLS.md, "Auction understanding check"). Measurement only.

    probes/tools/understanding_check.py run      --spec probes/understanding/positions.toml --out DIR [--only ID,..] [--workers 4]
    probes/tools/understanding_check.py controls --out DIR [--pool F.jsonl ...] [--deals 8000]
    probes/tools/understanding_check.py report   --out DIR [--md DIR/report.md]

Run it under the CPU gate: `./cpu-gate.sh -c 6 probes/tools/understanding_check.py run ...`.

**Part A, understanding (knowledge against reality).** For each position of
the spec (an auction prefix, dealer, vulnerability, cards, the seats to
judge), `explain-auction --json` gives every seat's knowledge after the
prefix. Real hands: deals from a loose dealer3 script (each seat's HCP
range widened by `--slack` (3) each way, a suit length floor of four or
more lowered by one, plus the position's `gen` condition when given), bid
call by call by `rbb call --batch` (NS `card`, EW `ew_card`) and dropped at
the first call that leaves the prefix; rounds of deals until `target`
deals follow it or `max_deals` are dealt. The loose script derives from
the knowledge, so a real hand far outside it is never dealt: the report
counts real hands on the edge of the widened range (`edge`), which says
the slack may be too small.

For each judged seat and each real hand: **soundness**, whether the
knowledge admits the hand (HCP and suit-length ends, balanced, in Python;
each `shown` clause in dealer3 through sim_script.py's translator), and
for the failures the **culprit**: the call at which the failing clause
first appeared (readings_check.py's `analyse`). **Sharpness**: the
knowledge's HCP and length ranges against the real hands' 5th-95th
percentiles, the slack at each end, and what the real hands hold in
honours and controls, which the knowledge row does not carry at all
(aces, kings, A=2 K=1 controls, and per suit: ace, king, void, singleton,
none of these).

**Part B, the search string (knowledge against the dealt hands).** The
simulator's own script (`rbb sim --print-script`, the decider's hand from
the spec or from the first real deal) dealt by `rbb deal run`. Per judged
seat: **fidelity**, the share of dealt hands the knowledge's ranges admit
(the script's translation of `shown` cannot be checked independently;
the translator's own account, clauses translated / partial / fallen back,
is reported); **acceptance**, the share of the real hands that seat's part
of the script admits (against Part A's soundness: lower means the script
is stricter than the knowledge, higher that the translation relaxed
clauses that excluded them); and the **distance** between dealt and real
hands (HCP, lengths, aces, kings, per-suit controls). A perfect script
from poor knowledge still deals the wrong hands: Part A says how poor the
knowledge is, Part B what the script adds or loses on top.

The in-engine sampler (`tricks::odds::layouts` from `grey::HandRanges`,
what `we.worth_ask` counts on) has no CLI; Part B measures the dealer3
path only.

**Control-bid statistics** (`controls`): self-played deals (NS 27+ HCP by
default, both sides 21GF-DEFAULT, `bid-pbn --json`), every call whose rule
lives in control_bids/ or whose meaning is a control bid: what the bidder
holds in the suit named (ace, king without the ace, void, singleton without
either, none), by rule block, by first or later control bid of the side,
by trump (major or minor) and by limited or unlimited raise before it; the
bidder's HCP; and in each suit skipped below the control bid (other than
trump), how often the bidder really has no first- or second-round control
there.
"""
from __future__ import annotations

import argparse
import collections
import json
import os
import re
import statistics
import subprocess
import sys
import tempfile
import threading
import tomllib
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sim_script as ss  # noqa: E402
import sim_offline_check as soc  # noqa: E402
import readings_check as rc  # noqa: E402

SEATS = "NESW"
SUITS = "SHDC"
LEN_IX = {"C": 0, "D": 1, "H": 2, "S": 3}
WORD = {"N": "north", "E": "east", "S": "south", "W": "west"}
SUIT_WORD = {"S": "spades", "H": "hearts", "D": "diamonds", "C": "clubs"}
REPO = Path(__file__).resolve().parents[2]
CLASSES = ("A", "K", "void", "sgl", "none")


# ---------------------------------------------------------------- hands ----

def norm(c: str) -> str:
    c = c.strip().upper()
    c = {"PASS": "P", "DOUBLE": "X", "REDOUBLE": "XX"}.get(c, c)
    if c.endswith("NT"):
        c = c[:-1]
    return c


def hand_of(deal: str, seat: str) -> dict:
    return soc.hand_dict(deal, seat)


def hand_text(h: dict) -> str:
    return ".".join(h[s] for s in SUITS)


def ctl_class(holding: str) -> str:
    if "A" in holding:
        return "A"
    if "K" in holding:
        return "K"
    if not holding:
        return "void"
    if len(holding) == 1:
        return "sgl"
    return "none"


def features(h: dict) -> dict:
    return {
        "hcp": soc.hcp(h),
        "len": {s: len(h[s]) for s in SUITS},
        "aces": sum("A" in h[s] for s in SUITS),
        "kings": sum("K" in h[s] for s in SUITS),
        "controls": sum(2 * ("A" in h[s]) + ("K" in h[s]) for s in SUITS),
        "ctl": {s: ctl_class(h[s]) for s in SUITS},
        "bal": rc.balanced(h),
    }


def pct(xs, q):
    if not xs:
        return None
    xs = sorted(xs)
    i = min(len(xs) - 1, max(0, int(round(q * (len(xs) - 1)))))
    return xs[i]


def dist_summary(feats: list[dict]) -> dict:
    """The distribution of a set of hands, for the report."""
    if not feats:
        return {"n": 0}
    hc = [f["hcp"] for f in feats]
    out = {"n": len(feats), "hcp": {"min": min(hc), "p5": pct(hc, .05), "p50": pct(hc, .5), "p95": pct(hc, .95),
                                    "max": max(hc), "mean": round(statistics.mean(hc), 2)}}
    out["len"] = {s: {"min": min(f["len"][s] for f in feats), "p5": pct([f["len"][s] for f in feats], .05),
                      "p95": pct([f["len"][s] for f in feats], .95), "max": max(f["len"][s] for f in feats),
                      "mean": round(statistics.mean(f["len"][s] for f in feats), 2)} for s in SUITS}
    for k in ("aces", "kings", "controls"):
        out[k] = round(statistics.mean(f[k] for f in feats), 2)
    out["ctl"] = {s: {c: round(sum(f["ctl"][s] == c for f in feats) / len(feats), 3) for c in CLASSES} for s in SUITS}
    out["bal"] = round(sum(f["bal"] for f in feats) / len(feats), 3)
    return out


def tvd(xs, ys):
    """Total variation distance of two samples of a discrete value."""
    if not xs or not ys:
        return None
    cx, cy = collections.Counter(xs), collections.Counter(ys)
    return round(0.5 * sum(abs(cx[k] / len(xs) - cy[k] / len(ys)) for k in set(cx) | set(cy)), 3)


def distance(gen: list[dict], real: list[dict]) -> dict:
    if not gen or not real:
        return {}
    out = {"hcp_tvd": tvd([f["hcp"] for f in gen], [f["hcp"] for f in real]),
           "hcp_mean_diff": round(statistics.mean(f["hcp"] for f in gen) - statistics.mean(f["hcp"] for f in real), 2)}
    out["len_mean_diff"] = {s: round(statistics.mean(f["len"][s] for f in gen) - statistics.mean(f["len"][s] for f in real), 2)
                            for s in SUITS}
    out["ctl_tvd"] = {s: tvd([f["ctl"][s] for f in gen], [f["ctl"][s] for f in real]) for s in SUITS}
    out["controls_mean_diff"] = round(statistics.mean(f["controls"] for f in gen) - statistics.mean(f["controls"] for f in real), 2)
    return out


def read_pbn_deals(path: str) -> list[str]:
    out = []
    for line in open(path):
        if line.startswith("[Deal "):
            out.append(line.split('"')[1])
    return out


# ------------------------------------------------------------- the spec ----

def load_spec(path: str) -> tuple[dict, list[dict]]:
    with open(path, "rb") as f:
        spec = tomllib.load(f)
    d = spec.get("defaults", {})
    out = []
    for p in spec["position"]:
        q = dict(d)
        q.update(p)
        q["calls"] = [norm(c) for c in q["auction"].split()]
        q.setdefault("decider", ss.seat_of(q["dealer"], len(q["calls"])))
        out.append(q)
    return d, out


def explain(rbb: str, p: dict) -> list[dict]:
    args = [rbb, "explain-auction", "-a", " ".join(p["calls"]), "-d", p["dealer"], "-v", p["vul"],
            "-c", p["card"], "--json"]
    if p.get("ew_card"):
        args += ["--ew-card", p["ew_card"]]
    r = subprocess.run(args, capture_output=True, text=True)
    if r.returncode:
        raise RuntimeError(r.stderr[-400:])
    return json.loads(r.stdout)


# ------------------------------------------------------ Part A: real hands --

def loose_script(p: dict, final: list[dict], slack: int) -> str:
    """A dealer3 condition no stricter than the knowledge widened by `slack`."""
    parts = []
    for i, s in enumerate(SEATS):
        k, w = final[i], WORD[s]
        lo, hi = k["hcp"]["lo"] - slack, k["hcp"]["hi"] + slack
        if lo > 0:
            parts.append(f"hcp({w}) >= {lo}")
        if hi < 37:
            parts.append(f"hcp({w}) <= {hi}")
        for x in SUITS:
            L = k["len"][LEN_IX[x]]["lo"]
            if L >= 4:
                parts.append(f"{SUIT_WORD[x]}({w}) >= {L - 1}")
    if p.get("gen"):
        parts.append(f"({p['gen']})")
    return "condition " + (" && ".join(parts) or "1") + "\n"


def call_batch(rbb, p, queries, workers):
    """{id: call text} for queries through `rbb call --batch` in `workers` processes."""
    args = [rbb, "call", "--batch", "-c", p["card"], "--json"]
    if p.get("ew_card"):
        args += ["--ew-card", p["ew_card"]]
    out, lock = {}, threading.Lock()

    def work(chunk):
        with tempfile.NamedTemporaryFile("w", suffix=".jsonl", delete=False) as f:
            for q in chunk:
                f.write(json.dumps(q) + "\n")
            name = f.name
        env = dict(os.environ, RBB_CPUS="1")
        pr = subprocess.Popen(args, stdin=open(name), stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                              text=True, env=env)
        for line in pr.stdout:
            try:
                r = json.loads(line)
            except ValueError:
                continue
            if "call" in r:
                with lock:
                    out[r["id"]] = norm(rc.call_text(r["call"]))
        pr.wait()
        os.unlink(name)

    chunks = [queries[i::workers] for i in range(workers)]
    th = [threading.Thread(target=work, args=(c,)) for c in chunks if c]
    for t in th:
        t.start()
    for t in th:
        t.join()
    return out


def follow(rbb, p, deals, workers, funnel=None):
    """The deals whose self-played auction starts with the prefix; `funnel`
    collects how many are still on it after each call."""
    alive = list(range(len(deals)))
    for i, want in enumerate(p["calls"]):
        seat = ss.seat_of(p["dealer"], i)
        qs = [{"hand": hand_text(hand_of(deals[j], seat)), "auction": " ".join(p["calls"][:i]),
               "dealer": p["dealer"], "vul": p["vul"], "id": j} for j in alive]
        got = call_batch(rbb, p, qs, workers)
        alive = [j for j in alive if got.get(j) == want]
        if funnel is not None:
            funnel[i] = funnel.get(i, 0) + len(alive)
        if not alive:
            break
    return [deals[j] for j in alive]


def real_hands(rbb, p, rows, a, outdir):
    path = outdir / "real" / f"{p['id']}.json"
    if path.exists() and not a.fresh:
        return json.loads(path.read_text())
    final = rows[-1]["seats"]
    script = loose_script(p, final, a.slack)
    target, maxd, batch = p.get("target", a.target), p.get("max_deals", a.max_deals), p.get("batch", a.batch)
    real, dealt, rnd, funnel = [], 0, 0, {}
    with tempfile.TemporaryDirectory() as td:
        sp = os.path.join(td, "loose.dlr")
        Path(sp).write_text(script)
        while len(real) < target and dealt < maxd:
            rnd += 1
            pbn = os.path.join(td, f"r{rnd}.pbn")
            r = subprocess.run([rbb, "deal", "run", sp, "--seed", str(1000 * rnd + 7), "-p", str(batch), "-o", pbn],
                               capture_output=True, text=True)
            if r.returncode:
                raise RuntimeError(f"{p['id']}: deal run: {r.stderr[-300:]}")
            deals = read_pbn_deals(pbn)
            dealt += len(deals)
            real += follow(rbb, p, deals, a.workers, funnel)
            print(f"  {p['id']}: round {rnd}, {dealt} dealt, {len(real)} follow; after each call "
                  + " ".join(str(funnel.get(i, 0)) for i in range(len(p["calls"]))), file=sys.stderr, flush=True)
            if not deals:
                break
    rec = {"id": p["id"], "script": script, "dealt": dealt, "funnel": [funnel.get(i, 0) for i in range(len(p["calls"]))],
           "deals": real[:target]}
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(rec))
    return rec


def judge_real(p, rows, deals, dealer3, slack):
    """Part A for each judged seat."""
    # analyse() skips its decider: give it a seat that is not judged
    other = next(x for x in SEATS if x not in p["judge"])
    pos = {"qid": p["id"], "source": "understanding", "types": [], "seat": other, "k": 0,
           "dealer": p["dealer"], "calls": p["calls"]}
    per_seat = {s: {"ok": 0, "ok_ranges": 0, "culprits": collections.Counter(), "examples": {}, "feats": []}
                for s in p["judge"]}
    for d in deals:
        pos["deal"] = d
        res = rc.analyse(pos, rows, dealer3)
        for s in p["judge"]:
            rec = res["seats"].get(s)
            if rec is None:
                continue
            ps = per_seat[s]
            ps["ok"] += rec["ok_shown"]
            ps["ok_ranges"] += rec["ok_ranges"]
            ps["feats"].append(features(hand_of(d, s)))
            for c in rec["culprits"]:
                for f in c["fails"]:
                    if f["kind"] in ("pos", "neg"):
                        what = f["text"]
                    else:
                        what = f"{f['kind'].split(':')[1]} bound {f['bound']}"
                    key = (c["call"], c["caller"], c["rule"], what)
                    ps["culprits"][key] += 1
                    ps["examples"].setdefault(key, hand_text(hand_of(d, s)))
    out = {}
    final = rows[-1]["seats"]
    for s, ps in per_seat.items():
        n = len(ps["feats"])
        k = final[SEATS.index(s)]
        dsum = dist_summary(ps["feats"])
        sharp = {}
        if n:
            lo, hi = k["hcp"]["lo"], k["hcp"]["hi"]
            sharp["hcp"] = {"known": [lo, hi], "likely": [k.get("likely", {}).get("hcp", k["hcp"])["lo"], k.get("likely", {}).get("hcp", k["hcp"])["hi"]],
                            "real_p5_p95": [dsum["hcp"]["p5"], dsum["hcp"]["p95"]],
                            "floor_slack": dsum["hcp"]["p5"] - lo, "top_slack": hi - dsum["hcp"]["p95"],
                            "edge": sum(1 for f in ps["feats"] if f["hcp"] <= lo - slack or f["hcp"] >= hi + slack)}
            # a `gen` HCP floor or top on this seat cuts real hands too: count those on it
            for op, v in re.findall(rf"hcp\({WORD[s]}\)\s*(>=|<=)\s*(\d+)", p.get("gen") or ""):
                v = int(v)
                sharp["hcp"]["gen_" + ("floor" if op == ">=" else "top")] = [
                    v, sum(1 for f in ps["feats"] if f["hcp"] == v)]
            sharp["len"] = {x: {"known": [k["len"][LEN_IX[x]]["lo"], k["len"][LEN_IX[x]]["hi"]],
                                "real_p5_p95": [dsum["len"][x]["p5"], dsum["len"][x]["p95"]]} for x in SUITS}
            shown = k.get("shown") or []
            sharp["shown_clauses"] = len(shown)
            sharp["shown_honour_clauses"] = sum(any(t in c for t in ("has(", "controls", "keycards", "top5", "top3", "quality"))
                                                for c in shown)
        cul = [{"call": c, "caller": cl, "rule": r, "fails": w, "hands": v, "share": round(v / n, 3),
                "example": ps["examples"][(c, cl, r, w)]}
               for (c, cl, r, w), v in ps["culprits"].most_common(8)]
        out[s] = {"n": n, "sound": round(ps["ok"] / n, 3) if n else None,
                  "sound_ranges": round(ps["ok_ranges"] / n, 3) if n else None,
                  "culprits": cul, "sharpness": sharp, "real": dsum, "_feats": ps["feats"]}
    return out


# ---------------------------------------------------- Part B: the script --

def sim_script(rbb, p, hand, n, seed):
    args = [rbb, "sim", hand, "-a", " ".join(p["calls"]), "-d", p["dealer"], "-v", p["vul"], "--seat", p["decider"],
            "-c", p["card"], "--contracts", "3NT", "--referee", "dd", "--print-script"]
    if p.get("ew_card"):
        args += ["--ew-card", p["ew_card"]]
    r = subprocess.run(args, capture_output=True, text=True)
    if r.returncode or "condition" not in r.stdout:
        raise RuntimeError(f"sim --print-script: {(r.stderr or r.stdout)[-300:]}")
    text = r.stdout
    script = "\n".join(line for line in text.splitlines() if not line.startswith(("produce", "generate", "action")))
    with tempfile.TemporaryDirectory() as td:
        sp, pbn = os.path.join(td, "s.dlr"), os.path.join(td, "s.pbn")
        Path(sp).write_text(script + "\n")
        r = subprocess.run([rbb, "deal", "run", sp, "--seed", str(seed), "-p", str(n), "-g", "20000000", "-o", pbn],
                           capture_output=True, text=True)
        stats = (r.stderr or "").strip().splitlines()[-1:] if r.returncode == 0 else [r.stderr[-200:]]
        deals = read_pbn_deals(pbn) if os.path.exists(pbn) else []
    return text, deals, stats


def seat_part(script: str, seat: str) -> str | None:
    """That seat's part of the printed condition (one line a seat)."""
    w = f"({WORD[seat]})"
    for line in script.splitlines():
        t = line.strip()
        if t.startswith("condition "):
            t = t[len("condition "):]
        elif t.startswith("and "):
            t = t[4:]
        else:
            continue
        if w in t and not any(f"({WORD[o]})" in t for o in SEATS if o != seat):
            return t
    return None


def accepts(dealer3, deals, expr):
    """Share of deals on which the dealer3 expression holds."""
    if not deals or not expr:
        return None
    ok = 0
    # one dealer3 run a deal (predeal); batch the expression over many deals with `average`
    for d in deals:
        v = rc.eval_exprs(dealer3, d, [("x", expr)])
        ok += v.get("x", False)
    return round(ok / len(deals), 3)


def judge_script(rbb, dealer3, p, rows, real_deals, a):
    hand = p.get("hand") or (hand_text(hand_of(real_deals[0], p["decider"])) if real_deals else None)
    if not hand:
        return {"error": "no decider hand (no real deal and no `hand`)"}
    text, deals, stats = sim_script(rbb, p, hand, a.script_deals, 17)
    final = rows[-1]["seats"]
    out = {"hand": hand, "dealt": len(deals), "deal_run": stats, "seats": {}}
    for s in p["judge"]:
        if s == p["decider"]:
            continue
        k = final[SEATS.index(s)]
        feats = [features(hand_of(d, s)) for d in deals]
        fid = sum(not rc.range_fails(k, hand_of(d, s)) for d in deals)
        _, tr = ss.seat_shown_condition(s, k.get("shown") or [])
        part = seat_part(text, s)
        sample = real_deals[: a.accept_sample]
        out["seats"][s] = {"n": len(deals), "fidelity_ranges": round(fid / len(deals), 3) if deals else None,
                           "translation": tr, "accepts_real": accepts(dealer3, sample, part),
                           "accept_sample": len(sample), "dealt": dist_summary(feats), "_feats": feats}
    return out


# ------------------------------------------------------------------ run ----

def cmd_run(a):
    rbb, dealer3 = ss.find_rbb(a.rbb), ss.find_dealer(None)
    _, positions = load_spec(a.spec)
    if a.only:
        keep = set(a.only.split(","))
        positions = [p for p in positions if p["id"] in keep]
    outdir = Path(a.out)
    (outdir / "pos").mkdir(parents=True, exist_ok=True)
    for p in positions:
        path = outdir / "pos" / f"{p['id']}.json"
        if path.exists() and not (a.fresh or a.rescore):
            continue
        print(f"{p['id']}: {' '.join(p['calls'])}", file=sys.stderr, flush=True)
        try:
            rows = explain(rbb, p)
            real = real_hands(rbb, p, rows, a, outdir)
            partA = judge_real(p, rows, real["deals"], dealer3, a.slack)
            partB = judge_script(rbb, dealer3, p, rows, real["deals"], a)
        except Exception as e:  # noqa: BLE001
            print(f"  {p['id']}: error {e}", file=sys.stderr)
            path.write_text(json.dumps({"id": p["id"], "error": str(e)[:400]}))
            continue
        for s, ra in partA.items():
            rb = partB.get("seats", {}).get(s)
            if rb:
                rb["distance"] = distance(rb.pop("_feats"), ra["_feats"])
            ra.pop("_feats")
        steps = [{"call": rc.call_text(r["step"]["call"]), "caller": r["step"]["caller"][0],
                  "rule": f"{r['step']['rule']['file']}:{r['step']['rule']['line']}" if r["step"].get("rule") else None,
                  "explanation": r["step"].get("explanation")} for r in rows]
        rec = {"id": p["id"], "auction": " ".join(p["calls"]), "dealer": p["dealer"], "vul": p["vul"],
               "card": p["card"], "ew_card": p.get("ew_card"), "tags": p.get("tags", []), "decider": p["decider"],
               "note": p.get("note", ""), "steps": steps, "dealt": real["dealt"], "followed": len(real["deals"]),
               "loose_script": real["script"], "A": partA, "B": partB}
        path.write_text(json.dumps(rec, indent=1))
    return 0


# ------------------------------------------------------------- controls ----

def trump_of(deal, seat):
    """The agreed trump, for the control-bid rules (which cue only with a
    major agreed): the major with the longer combined length of the pair."""
    h, p = hand_of(deal, seat), hand_of(deal, SEATS[(SEATS.index(seat) + 2) % 4])
    return max("SH", key=lambda s: (len(h[s]) + len(p[s]), s == "S"))


STRAIN_ORDER = "CDHSN"


def rank(call):
    if not call[0].isdigit():
        return None
    return (int(call[0]) - 1) * 5 + STRAIN_ORDER.index(call[1] if call[1] != "N" else "N")


def is_control(c):
    return "control_bids/" in (c.get("rule") or "") and (c.get("meaning") or "").lower().startswith("control bid") \
        or (c.get("meaning") or "").lower().startswith("control bid")


def block_of(c):
    m = (c.get("meaning") or "").lower()
    rule = c.get("rule") or ""
    line = int(rule.rsplit(":", 1)[1]) if ":" in rule else 0
    if "control_bids/" not in rule:
        return "other module: " + rule.split("/")[-1].rsplit(":", 1)[0]
    if 66 <= line < 100:
        return "open, game force"
    if 100 <= line < 134:
        return "open, over a limited raise"
    if 149 <= line < 181:
        return "slam try over a raise"
    if 208 <= line < 230:
        return "one-level slam try"
    if 250 <= line < 313:
        return "answer" + (", first-round" if "first-round" in m else "")
    if 329 <= line < 399:
        return "second-round (traditional)"
    if 408 <= line < 437:
        return "after a sign-off"
    return f"control_bids:{line}"


def cmd_controls(a):
    outdir = Path(a.out)
    outdir.mkdir(parents=True, exist_ok=True)
    rbb = ss.find_rbb(a.rbb)
    pools = a.pool
    if not pools:
        pbn = outdir / "controls-deals.pbn"
        dlr = outdir / "controls.dlr"
        dlr.write_text(f"condition hcp(north)+hcp(south) >= {a.min_hcp}\nproduce {a.deals}\n")
        subprocess.run([rbb, "deal", "run", str(dlr), "--seed", "7", "-o", str(pbn)], check=True, capture_output=True)
        js = outdir / "controls-bid.jsonl"
        subprocess.run([rbb, "bid-pbn", "-i", str(pbn), "-o", str(js), "--ns-card", a.card, "--ew-card", a.card, "--json"],
                       check=True, capture_output=True)
        pools = [str(js)]
    rows = []
    for f in pools:
        for line in open(f):
            b = json.loads(line)
            calls = b["calls"]
            seen_side = set()
            cued = collections.defaultdict(set)
            for i, c in enumerate(calls):
                t = c["call"]
                side = c["seat"] in "NS"
                if not is_control(c):
                    continue
                if not (t[0].isdigit() and t[1] in "CDHS"):
                    continue
                first = side not in seen_side
                seen_side.add(side)
                h = hand_of(b["deal"], c["seat"])
                trump = trump_of(b["deal"], c["seat"])
                partner = SEATS[(SEATS.index(c["seat"]) + 2) % 4]
                partners_suits = {x["call"][1] for x in calls[:i] if x["seat"] == partner and x["call"][0].isdigit()
                                  and x["call"][1] in "CDHS" and not is_control(x)}
                block = block_of(c)
                prev_bid = next((x["call"] for x in reversed(calls[:i]) if x["call"][0].isdigit()), None)
                skipped = {}
                # a skipped suit is a denial on the ladder: not trump, not the suit named, not
                # partner's suit (shortness there is not shown), not a suit either of us cued
                # already; the one-level route's 4-level tries are not on a ladder
                if prev_bid and block != "one-level slam try":
                    lo, hi = rank(prev_bid), rank(t)
                    for s_ in "CDHS":
                        if s_ in (trump, t[1]) or s_ in partners_suits or s_ in cued[side]:
                            continue
                        r_ = next(rank(f"{lv}{s_}") for lv in range(1, 8) if rank(f"{lv}{s_}") > lo)
                        if r_ < hi:
                            skipped[s_] = ctl_class(h[s_])
                cued[side].add(t[1])
                first_round = "first-round" in block or block == "after a sign-off"
                rows.append({"board": b["board"], "seat": c["seat"], "call": t, "suit": t[1], "rule": c["rule"],
                             "meaning": c.get("meaning"), "block": block, "first": first, "trump": trump,
                             "first_round": first_round,
                             "class": ctl_class(h[t[1]]), "hcp": soc.hcp(h), "len": len(h[t[1]]),
                             "skipped": skipped, "deal": b["deal"],
                             "auction": " ".join(x["call"] for x in calls[: i + 1])})
    (outdir / "controls.json").write_text(json.dumps(rows))
    print(f"controls: {len(rows)} control bids", file=sys.stderr)
    return 0


def control_tables(rows):
    def tab(group):
        g = collections.defaultdict(list)
        for r in rows:
            g[group(r)].append(r)
        out = []
        for k, rs in sorted(g.items(), key=lambda kv: -len(kv[1])):
            n = len(rs)
            hc = [r["hcp"] for r in rs]
            out.append({"group": k, "n": n, **{c: round(sum(r["class"] == c for r in rs) / n, 3) for c in CLASSES},
                        "hcp_p5": pct(hc, .05), "hcp_p50": pct(hc, .5), "hcp_p95": pct(hc, .95), "hcp_min": min(hc)})
        return out
    skipped = {}
    for fr in (False, True):
        sk = [v for r in rows if r["first_round"] == fr for v in r["skipped"].values()]
        bad = ("A", "void") if fr else ("A", "K", "void", "sgl")
        skipped["first-round only" if fr else "first or second round"] = (
            {"n": len(sk), **{c: round(sum(v == c for v in sk) / len(sk), 3) for c in CLASSES},
             "held_control": round(sum(v in bad for v in sk) / len(sk), 3)} if sk else {"n": 0})
    return {"all": tab(lambda r: "all"), "by_block": tab(lambda r: r["block"]),
            "by_first": tab(lambda r: "first of the side" if r["first"] else "later"),
            "by_trump": tab(lambda r: f"trump {r['trump']}"), "by_suit": tab(lambda r: r["suit"]),
            "by_hcp_band": tab(lambda r: "<=10" if r["hcp"] <= 10 else ("11-13" if r["hcp"] <= 13 else "14+")),
            "skipped": skipped}


# --------------------------------------------------------------- report ----

def fmt_rng(x):
    return f"{x[0]}-{x[1]}"


def cmd_report(a):
    outdir = Path(a.out)
    recs = [json.loads(p.read_text()) for p in sorted((outdir / "pos").glob("*.json"))]
    order = {}
    if a.spec:
        _, ps = load_spec(a.spec)
        order = {p["id"]: i for i, p in enumerate(ps)}
    recs.sort(key=lambda r: order.get(r["id"], 999))
    L = ["# Auction understanding check", "",
         "Part A: the engine's knowledge after the auction against the hands our rules really bid that way "
         "(self-play). Part B: the simulator's dealer3 script from that knowledge. docs/TOOLS.md.", ""]
    summary = []
    for r in recs:
        if "error" in r:
            L.append(f"- {r['id']}: error {r['error']}")
            continue
        for s, ra in r["A"].items():
            rb = r["B"].get("seats", {}).get(s, {})
            sh = ra["sharpness"]
            summary.append({"id": r["id"], "seat": s, "tags": r["tags"], "n": ra["n"], "sound": ra["sound"],
                            "sound_ranges": ra["sound_ranges"],
                            "hcp_known": sh.get("hcp", {}).get("known"), "hcp_real": sh.get("hcp", {}).get("real_p5_p95"),
                            "floor_slack": sh.get("hcp", {}).get("floor_slack"), "top_slack": sh.get("hcp", {}).get("top_slack"),
                            "edge": sh.get("hcp", {}).get("edge"),
                            "fidelity": rb.get("fidelity_ranges"), "accepts_real": rb.get("accepts_real"),
                            "hcp_tvd": rb.get("distance", {}).get("hcp_tvd"),
                            "hcp_mean_diff": rb.get("distance", {}).get("hcp_mean_diff")})
    L += ["## Summary", "",
          "sound: share of real hands the knowledge admits (ranges and `shown`); ranges: by the ranges alone. "
          "HCP known vs real p5-p95, slack at the floor and top (4+ flags a vague reading). "
          "B fid: dealt hands inside the knowledge's ranges; B acc: real hands the script admits; "
          "B ΔHCP: dealt mean minus real mean, TVD of HCP.", "",
          "| position | seat | real | sound | ranges | HCP known | HCP real | floor slack | top slack | B fid | B acc | B ΔHCP | B TVD |",
          "|---|---|---|---|---|---|---|---|---|---|---|---|---|"]
    for x in summary:
        def f(v):
            return "-" if v is None else v
        L.append(f"| {x['id']} | {x['seat']} | {x['n']} | {f(x['sound'])} | {f(x['sound_ranges'])} | "
                 f"{fmt_rng(x['hcp_known']) if x['hcp_known'] else '-'} | {fmt_rng(x['hcp_real']) if x['hcp_real'] else '-'} | "
                 f"{f(x['floor_slack'])} | {f(x['top_slack'])} | {f(x['fidelity'])} | {f(x['accepts_real'])} | "
                 f"{f(x['hcp_mean_diff'])} | {f(x['hcp_tvd'])} |")
    L.append("")
    for r in recs:
        if "error" in r:
            continue
        L += [f"## {r['id']}: {r['auction']} (dealer {r['dealer']}, vul {r['vul']}; {', '.join(r['tags'])})", ""]
        if r.get("note"):
            L += [r["note"], ""]
        L.append(f"Real hands: {r['followed']} of {r['dealt']} loose deals followed the auction. "
                 f"Decider {r['decider']}.")
        L.append("")
        for s, ra in r["A"].items():
            sh = ra["sharpness"]
            if not ra["n"]:
                L += [f"**{s}**: no real hands.", ""]
                continue
            re_ = ra["real"]
            L.append(f"**{s}** ({ra['n']} real): sound {ra['sound']} (ranges {ra['sound_ranges']}). "
                     f"HCP known {fmt_rng(sh['hcp']['known'])} (likely {fmt_rng(sh['hcp']['likely'])}), "
                     f"real p5-p95 {fmt_rng(sh['hcp']['real_p5_p95'])} (min {re_['hcp']['min']}, median {re_['hcp']['p50']}, "
                     f"max {re_['hcp']['max']}); on the widened edge: {sh['hcp']['edge']}"
                     + "".join(f"; on the `gen` {k[4:]} {v[0]}: {v[1]}" for k, v in sh["hcp"].items() if k.startswith("gen_"))
                     + ".")
            L.append("Lengths known / real p5-p95: " + ", ".join(
                f"{x} {fmt_rng(sh['len'][x]['known'])} / {fmt_rng(sh['len'][x]['real_p5_p95'])}" for x in SUITS) + ".")
            L.append(f"Held: aces {re_['aces']}, kings {re_['kings']}, controls {re_['controls']}; known: no honour "
                     f"ranges in the knowledge row, {sh['shown_honour_clauses']} of {sh['shown_clauses']} `shown` clauses "
                     "name honours or controls.")
            L.append("Per suit (A / K / void / singleton / none): " + "; ".join(
                f"{x} " + " ".join(f"{int(100 * re_['ctl'][x][c])}" for c in CLASSES) for x in SUITS) + ".")
            if ra["culprits"]:
                L.append("")
                L.append("| excluded by | caller | rule | clause | hands | example |")
                L.append("|---|---|---|---|---|---|")
                for c in ra["culprits"]:
                    L.append(f"| {c['call']} | {c['caller']} | {c['rule']} | `{c['fails'][:90]}` | {c['hands']} ({c['share']}) | {c['example']} |")
            rb = r["B"].get("seats", {}).get(s)
            if rb:
                d = rb.get("distance", {})
                tr = rb["translation"]
                L.append("")
                L.append(f"Script (decider hand {r['B']['hand']}): {rb['n']} dealt; inside the ranges {rb['fidelity_ranges']}; "
                         f"admits {rb['accepts_real']} of {rb['accept_sample']} real hands; `shown` clauses "
                         f"{tr['clauses']}: translated {tr['translated']}, partial {tr['partial']}, fell back {tr['fell_back']}"
                         + (f" ({', '.join(f'{k} {v}' for k, v in tr['terms'].items())})" if tr["terms"] else "") + ".")
                if d:
                    dd = rb["dealt"]
                    L.append(f"Dealt vs real: HCP mean {dd['hcp']['mean']} vs {re_['hcp']['mean']} (TVD {d['hcp_tvd']}), "
                             f"p5-p95 {dd['hcp']['p5']}-{dd['hcp']['p95']}; controls {dd['controls']} vs {re_['controls']}; "
                             "lengths Δ " + ", ".join(f"{x} {d['len_mean_diff'][x]:+}" for x in SUITS)
                             + "; per-suit control TVD " + ", ".join(f"{x} {d['ctl_tvd'][x]}" for x in SUITS) + ".")
            L.append("")
    cpath = outdir / "controls.json"
    ctab, rows = None, []
    if cpath.exists():
        rows = json.loads(cpath.read_text())
        ctab = control_tables(rows)
        L += ["## Control bids in self-play", "",
              f"{len(rows)} control bids. What the bidder holds in the suit named; HCP of the bidder.", ""]
        for name, key in (("All", "all"), ("By rule block", "by_block"), ("First of the side or later", "by_first"),
                          ("By trump (the pair's longer major)", "by_trump"), ("By suit named", "by_suit"),
                          ("By the bidder's HCP", "by_hcp_band")):
            L += [f"**{name}**", "", "| group | n | ace | king | void | singleton | none | HCP p5 | median | p95 | min |",
                  "|---|---|---|---|---|---|---|---|---|---|---|"]
            for t in ctab[key]:
                L.append(f"| {t['group']} | {t['n']} | {t['A']} | {t['K']} | {t['void']} | {t['sgl']} | {t['none']} | "
                         f"{t['hcp_p5']} | {t['hcp_p50']} | {t['hcp_p95']} | {t['hcp_min']} |")
            L.append("")
        L.append("**Suits skipped below a control bid** (a denial: not trump, not the suit named, not partner's "
                 "suit, not one the side cued already; the one-level route's 4-level tries left out). "
                 "`held` is the share where the bidder had what the skip denies.")
        L.append("")
        L += ["| controls shown | skipped suits | ace | king | void | singleton | none | held |", "|---|---|---|---|---|---|---|---|"]
        for k, sk in ctab["skipped"].items():
            if sk["n"]:
                L.append(f"| {k} | {sk['n']} | {sk['A']} | {sk['K']} | {sk['void']} | {sk['sgl']} | {sk['none']} | {sk['held_control']} |")
        L.append("")
    md = Path(a.md) if a.md else outdir / "report.md"
    md.write_text("\n".join(L) + "\n")
    (outdir / "summary.json").write_text(json.dumps({"positions": summary, "controls": ctab}, indent=1))
    print(html_report(recs, outdir, summary, ctab, rows))
    print(md)
    return 0



# ----------------------------------------------------------- HTML report ----
#
# Hands and suits as the web site shows them (web/app.js `handLine`, web/app.css
# `.s-H/.s-D` red #b91c1c, `.s-S/.s-C` #1a1a1a; T as 10); the compass as the
# workbench's (crates/workbench/src/detail.rs `compass`): N top, W left, E right,
# S bottom; the auction as a W N E S grid.

import html as _html

SYM = {"S": "\u2660", "H": "\u2665", "D": "\u2666", "C": "\u2663"}
CSS = """
:root { --suit-red: #b91c1c; --suit-black: #1a1a1a; --gap: #fde68a; --bad: #fecaca; --ok: #dcfce7; }
body { font: 14px/1.4 -apple-system, system-ui, sans-serif; margin: 24px; color: #1a1a1a; max-width: 1200px; }
h1 { font-size: 22px; } h2 { font-size: 18px; margin-top: 36px; border-bottom: 1px solid #ddd; }
h3 { font-size: 15px; margin: 18px 0 6px; }
.s-H, .s-D { color: var(--suit-red); } .s-S, .s-C { color: var(--suit-black); }
table { border-collapse: collapse; margin: 6px 0 12px; }
th, td { border: 1px solid #ddd; padding: 3px 8px; text-align: left; vertical-align: top; }
th { background: #f5f5f5; font-weight: 600; }
td.n { text-align: right; font-variant-numeric: tabular-nums; }
.gap { background: var(--gap); } .bad { background: var(--bad); } .ok { background: var(--ok); }
.compass { border: none; } .compass td { border: none; padding: 2px 14px; }
.hand { font-family: ui-monospace, Menlo, monospace; white-space: nowrap; }
.hand .seat { font-weight: 600; font-family: system-ui, sans-serif; }
.auction td, .auction th { text-align: center; min-width: 44px; }
.auction td.judged { font-weight: 700; }
.ex { display: flex; gap: 28px; flex-wrap: wrap; align-items: flex-start; margin: 8px 0 18px;
      padding: 10px; border: 1px solid #eee; border-radius: 6px; }
.note { color: #555; } .legend span { padding: 1px 6px; margin-right: 8px; }
code { font-size: 12px; }
.gallery { margin: 8px 0; } ol.whys { margin: 4px 0; }
"""


def h(x):
    return _html.escape(str(x))


def suit_html(x):
    return f'<span class="s-{x}">{SYM[x]}</span>'


def cards_html(c):
    return h(c.replace("T", "10")) if c else "\u2014"


def hand_block_html(seat, hd, mark=False):
    lines = "".join(f"<div>{suit_html(x)} {cards_html(hd[x])}</div>" for x in SUITS)
    star = " \u25c0 judged" if mark else ""
    return f'<div class="hand"><div class="seat">{seat} &nbsp;{soc.hcp(hd)} HCP{star}</div>{lines}</div>'


def compass_html(deal, judged):
    b = {s: hand_block_html(s, hand_of(deal, s), s in judged) for s in SEATS}
    return (f'<table class="compass"><tr><td></td><td>{b["N"]}</td><td></td></tr>'
            f'<tr><td>{b["W"]}</td><td></td><td>{b["E"]}</td></tr>'
            f'<tr><td></td><td>{b["S"]}</td><td></td></tr></table>')


def call_html(c):
    c = norm(c)
    if c == "P":
        return "Pass"
    if c == "X":
        return "Dbl"
    if c == "XX":
        return "Rdbl"
    if c[1:] == "N":
        return f"{c[0]}NT"
    return f"{c[0]}{suit_html(c[1])}"


def auction_html(calls, dealer, judged):
    order = "WNES"
    cells = [""] * order.index(dealer) + [(call_html(c), ss.seat_of(dealer, i)) for i, c in enumerate(calls)]
    cells.append(("?", ss.seat_of(dealer, len(calls))))
    rows = []
    for i in range(0, len(cells), 4):
        tds = []
        for x in cells[i:i + 4]:
            if not x:
                tds.append("<td></td>")
            else:
                tds.append(f'<td class="{"judged" if x[1] in judged else ""}">{x[0]}</td>')
        rows.append("<tr>" + "".join(tds) + "</tr>")
    return '<table class="auction"><tr>' + "".join(f"<th>{x}</th>" for x in order) + "</tr>" + "".join(rows) + "</table>"


def trump_for(deal, seat):
    """The pair's longest combined suit, majors first on ties: the trump keycards count in."""
    a, b = hand_of(deal, seat), hand_of(deal, SEATS[(SEATS.index(seat) + 2) % 4])
    return max(SUITS, key=lambda x: (len(a[x]) + len(b[x]), x in "SH"))


def keycards(hd, t):
    return sum("A" in hd[x] for x in SUITS) + ("K" in hd[t])


def seat_table_html(rec, s, ra, ex_hands, deals, slam, trump):
    """Engine knows / real hands / this deal, a row an item."""
    sh, re_ = ra["sharpness"], ra["real"]
    hands = [hand_of(d, s) for d in deals]
    rows = []

    def row(item, known, real, f, cls_known="", bad=None):
        cells = "".join(f'<td class="n {"bad" if bad and bad(x) else ""}">{f(x)}</td>' for x in ex_hands)
        rows.append(f'<tr><th>{item}</th><td class="{cls_known}">{known}</td><td>{real}</td>{cells}</tr>')

    lo, hi = sh["hcp"]["known"]
    p5, p95 = sh["hcp"]["real_p5_p95"]
    gap = "gap" if (p5 - lo >= 4 or hi - p95 >= 4) else ""
    row("HCP", f"{lo}\u2013{hi} <span class=note>(likely {sh['hcp']['likely'][0]}\u2013{sh['hcp']['likely'][1]})</span>",
        f"{p5}\u2013{p95} <span class=note>(min {re_['hcp']['min']}, median {re_['hcp']['p50']}, max {re_['hcp']['max']})</span>",
        soc.hcp, gap, lambda x: not lo <= soc.hcp(x) <= hi)
    for x in SUITS:
        kl, kh = sh["len"][x]["known"]
        rl, rh = sh["len"][x]["real_p5_p95"]
        gap = "gap" if (rl - kl >= 2 or kh - rh >= 2) else ""
        row(f"{suit_html(x)} length", f"{kl}\u2013{kh}", f"{rl}\u2013{rh}", lambda hd, x=x: len(hd[x]), gap,
            lambda hd, x=x, kl=kl, kh=kh: not kl <= len(hd[x]) <= kh)
    n = len(hands)
    for item, f in (("aces", lambda hd: sum("A" in hd[x] for x in SUITS)),
                    ("kings", lambda hd: sum("K" in hd[x] for x in SUITS)),
                    ("controls (A=2, K=1)", lambda hd: sum(2 * ("A" in hd[x]) + ("K" in hd[x]) for x in SUITS))):
        v = sorted(f(hd) for hd in hands)
        row(item, "\u2014", f"{pct(v, .05)}\u2013{pct(v, .95)} <span class=note>(mean {round(sum(v) / n, 2)})</span>",
            f, "gap" if pct(v, .05) >= 1 else "")
    if slam:
        v = sorted(keycards(hd, trump) for hd in hands)
        dist = collections.Counter(v)
        row(f"keycards ({suit_html(trump)})", "\u2014",
            " ".join(f"{k}: {round(100 * c / n)}%" for k, c in sorted(dist.items())), lambda hd: keycards(hd, trump))
    for x in SUITS:
        sh_ = re_["ctl"][x]
        ctl = sh_["A"] + sh_["K"] + sh_["void"] + sh_["sgl"]
        detail = " ".join(f"{k} {round(100 * sh_[k])}%" for k in CLASSES if sh_[k])
        row(f"{suit_html(x)} control", "\u2014",
            f"{round(100 * ctl)}% hold A/K/void/sgl <span class=note>({detail})</span>",
            lambda hd, x=x: {"A": "ace", "K": "king", "void": "void", "sgl": "singleton", "none": "\u2014"}[ctl_class(hd[x])],
            "gap" if ctl >= 0.9 or ctl <= 0.1 else "")
    heads = "".join(f"<th>example {i + 1}</th>" for i in range(len(ex_hands)))
    return ('<table><tr><th>' + h(s) + f'</th><th>engine knows</th><th>real hands, 5th\u201395th pct / share (n={n})</th>'
            + heads + '</tr>' + "".join(rows) + "</table>")


def gallery_bundle():
    """The bridge-gallery plain-JS bundle and CSS (sibling checkout's dist/), with the
    module's trailing export list taken off so it can sit inline in a page opened
    from disk; None when there is no checkout."""
    d = ss.main_checkout().parent / "bridge-gallery" / "dist"
    js, css = d / "bridge-components.js", d / "bridge-components.css"
    if not (js.exists() and css.exists()):
        return None
    text = js.read_text()
    i = text.rfind("\nexport {")
    return (text[:i] if i >= 0 else text), css.read_text()


def gallery_call(c):
    c = norm(c)
    return c + "T" if len(c) == 2 and c[1] == "N" else c


def console_scene(examples):
    """A C1 console scene (bridge-gallery `kind: 'console'`, 4-up) with one table an example:
    (name, deal, dealer, calls)."""
    return {"kind": "console", "orientation": "compass", "density": "4up", "board": 1, "panel": False,
            "tables": [{"name": name, "deal": deal, "dealer": dealer, "auction": [gallery_call(c) for c in calls]}
                       for name, deal, dealer, calls in examples]}


def scene_div(scene):
    return f"<div class=gallery data-scene='{h(json.dumps(scene))}'></div>"


def html_report(recs, outdir, summary, ctab, crows):
    gallery = gallery_bundle()
    gcss = gallery[1] if gallery else ""
    out = [f"<!DOCTYPE html><html><head><meta charset='utf-8'><title>Auction understanding check</title>"
           f"<style>{gcss}</style><style>{CSS}</style></head><body><h1>Auction understanding check</h1>",
           "<p>Part A: what the engine knows about a hand after the auction (<code>explain-auction --json</code>) against "
           "the hands our own rules really bid that way (self-play, both sides 21GF-DEFAULT unless noted). Part B: the "
           "simulator's dealer3 script from that knowledge (<code>rbb sim --print-script</code>). docs/TOOLS.md.</p>",
           "<p class=legend><span class=gap>vague: the engine's range is 4+ HCP or 2+ cards wider than the real hands', "
           "or the real hands nearly always hold something the engine does not know</span>"
           "<span class=bad>this deal is outside what the engine knows</span></p>"]
    out.append("<h2>Summary</h2><table><tr><th>position</th><th>auction</th><th>seat</th><th>real hands</th>"
               "<th>sound</th><th>HCP known</th><th>HCP real p5\u2013p95</th><th>floor slack</th><th>top slack</th>"
               "<th>script: in ranges</th><th>script: admits real</th><th>script \u0394HCP mean</th><th>script HCP TVD</th></tr>")
    auc = {r["id"]: r.get("auction", "") for r in recs}
    for x in summary:
        def c(v, bad=None):
            return f'<td class="n {bad or ""}">{"\u2013" if v is None else v}</td>'
        fs, ts = x["floor_slack"], x["top_slack"]
        out.append(f"<tr><td><a href='#{h(x['id'])}'>{h(x['id'])}</a></td><td>{h(auc.get(x['id'], ''))}</td>"
                   f"<td>{x['seat']}</td>{c(x['n'])}"
                   + c(x["sound"], "bad" if x["sound"] is not None and x["sound"] < 0.95 else "")
                   + f"<td>{'\u2013'.join(map(str, x['hcp_known'])) if x['hcp_known'] else '\u2013'}</td>"
                   + f"<td>{'\u2013'.join(map(str, x['hcp_real'])) if x['hcp_real'] else '\u2013'}</td>"
                   + c(fs, "gap" if fs is not None and fs >= 4 else "") + c(ts, "gap" if ts is not None and ts >= 4 else "")
                   + c(x["fidelity"]) + c(x["accepts_real"], "bad" if x["accepts_real"] is not None and x["accepts_real"] < 0.95 else "")
                   + c(x["hcp_mean_diff"], "gap" if x["hcp_mean_diff"] is not None and abs(x["hcp_mean_diff"]) >= 2 else "")
                   + c(x["hcp_tvd"]) + "</tr>")
    out.append("</table>")
    for r in recs:
        if "error" in r:
            out.append(f"<h2>{h(r['id'])}</h2><p class=bad>error: {h(r['error'])}</p>")
            continue
        judged = list(r["A"])
        slam = "slam" in r["tags"]
        out.append(f"<h2 id='{h(r['id'])}'>{h(r['id'])}: {h(r['auction'])}</h2>"
                   f"<p>Dealer {r['dealer']}, vul {r['vul']}, {h(r['card'])}"
                   + (f" / EW {h(r['ew_card'])}" if r.get("ew_card") and r["ew_card"] != r["card"] else "")
                   + f"; {h(', '.join(r['tags']))}. Real hands: {r['followed']} of {r['dealt']} loose deals followed the auction."
                   + (f" {h(r['note'])}" if r.get("note") else "") + "</p>")
        realp = outdir / "real" / f"{r['id']}.json"
        deals = json.loads(realp.read_text())["deals"] if realp.exists() else []
        if not deals:
            out.append("<p>No real hands.</p>")
            continue
        # the examples: the first real deal, and the first deal each top culprit excludes
        exs = [(deals[0], "a typical real deal (the first that followed the auction)")]
        for s, ra in r["A"].items():
            for cu in ra["culprits"][:2]:
                d = next((d for d in deals if hand_text(hand_of(d, s)) == cu["example"]), None)
                if d and all(d != e[0] for e in exs):
                    exs.append((d, f"{s}'s hand excluded by {cu['call']} ({cu['rule']}): <code>{h(cu['fails'])}</code>"))
        s0 = judged[0]
        by_hcp = sorted(deals, key=lambda d: soc.hcp(hand_of(d, s0)))
        for d, why in ((by_hcp[0], f"the real deal with {s0}'s fewest HCP"), (by_hcp[-1], f"the real deal with {s0}'s most HCP")):
            if all(d != e[0] for e in exs):
                exs.append((d, why))
        exs = exs[:4]
        trump = collections.Counter(trump_for(x, judged[0]) for x in deals).most_common(1)[0][0]
        out.append("<ol class=whys>" + "".join(f"<li>{why}</li>" for _, why in exs) + "</ol>")
        if gallery:
            out.append(scene_div(console_scene([(f"Example {i + 1}", d, r["dealer"], r["auction"].split())
                                                for i, (d, _) in enumerate(exs)])))
        else:
            for d, _ in exs:
                out.append(f"<div class=ex>{compass_html(d, judged)}{auction_html(r['auction'].split(), r['dealer'], judged)}</div>")
        out.append("<div class=ex>" + "".join(seat_table_html(r, s, ra, [hand_of(d, s) for d, _ in exs], deals, slam, trump)
                                              for s, ra in r["A"].items() if ra["n"]) + "</div>")
        for s, ra in r["A"].items():
            if ra["culprits"]:
                out.append(f"<h3>{s}: real hands the knowledge excludes (sound {ra['sound']})</h3><table><tr><th>call</th>"
                           "<th>by</th><th>rule</th><th>clause</th><th>hands</th><th>example</th></tr>")
                for cu in ra["culprits"]:
                    out.append(f"<tr><td>{h(cu['call'])}</td><td>{cu['caller']}</td><td><code>{h(cu['rule'])}</code></td>"
                               f"<td><code>{h(cu['fails'])}</code></td><td class=n>{cu['hands']} ({round(100 * cu['share'])}%)</td>"
                               f"<td class=hand>{' '.join(suit_html(x) + cards_html(c) for x, c in zip(SUITS, cu['example'].split('.')))}</td></tr>")
                out.append("</table>")
        bs = r["B"].get("seats", {})
        if bs:
            out.append("<h3>The script (Part B)</h3><table><tr><th>seat</th><th>dealt</th><th>in the ranges</th>"
                       "<th>admits real</th><th><code>shown</code> clauses: translated / partial / fell back</th>"
                       "<th>HCP mean dealt / real</th><th>HCP p5\u2013p95 dealt / real</th><th>controls dealt / real</th>"
                       + "".join(f"<th>{suit_html(x)} control TVD</th>" for x in SUITS) + "</tr>")
            for s, rb in bs.items():
                ra, d = r["A"][s], rb.get("distance", {})
                dd, re_ = rb["dealt"], ra["real"]
                tr = rb["translation"]
                if not d or not dd.get("n"):
                    continue
                out.append(f"<tr><td>{s}</td><td class=n>{rb['n']}</td><td class=n>{rb['fidelity_ranges']}</td>"
                           f"<td class=n>{rb['accepts_real']}</td><td>{tr['clauses']}: {tr['translated']} / {tr['partial']} / {tr['fell_back']}</td>"
                           f"<td class='n {'gap' if abs(d['hcp_mean_diff']) >= 2 else ''}'>{dd['hcp']['mean']} / {re_['hcp']['mean']}</td>"
                           f"<td>{dd['hcp']['p5']}\u2013{dd['hcp']['p95']} / {re_['hcp']['p5']}\u2013{re_['hcp']['p95']}</td>"
                           f"<td class=n>{dd['controls']} / {re_['controls']}</td>"
                           + "".join(f"<td class='n {'gap' if (d['ctl_tvd'][x] or 0) >= 0.3 else ''}'>{d['ctl_tvd'][x]}</td>" for x in SUITS)
                           + "</tr>")
            out.append(f"</table><p class=note>Decider's hand predealt: {h(r['B'].get('hand', ''))}. The script deals "
                       "around that one hand while the real hands come with many, so the per-suit control distances carry "
                       "that difference too; the HCP gap is the cleaner measure.</p>")
    if ctab:
        out.append(f"<h2 id=controls>Control bids in self-play</h2><p>{len(crows)} control bids by our rules "
                   "(both sides 21GF-DEFAULT). What the bidder holds in the suit named, and its HCP.</p>")
        for name, key in (("All", "all"), ("By rule block", "by_block"), ("First of the side or later", "by_first"),
                          ("By trump (the pair's longer major)", "by_trump"), ("By suit named", "by_suit"),
                          ("By the bidder's HCP", "by_hcp_band")):
            out.append(f"<h3>{name}</h3><table><tr><th>group</th><th>n</th><th>ace</th><th>king</th><th>void</th>"
                       "<th>singleton</th><th>none</th><th>HCP p5</th><th>median</th><th>p95</th><th>min</th></tr>")
            for t in ctab[key]:
                out.append(f"<tr><td>{h(t['group'])}</td><td class=n>{t['n']}</td>"
                           + "".join(f"<td class=n>{round(100 * t[c])}%</td>" for c in CLASSES)
                           + f"<td class=n>{t['hcp_p5']}</td><td class=n>{t['hcp_p50']}</td><td class=n>{t['hcp_p95']}</td>"
                           f"<td class=n>{t['hcp_min']}</td></tr>")
            out.append("</table>")
        out.append("<h3>Suits skipped below a control bid</h3><p class=note>A skip is a denial: not trump, not the suit "
                   "named, not partner's suit, not one the side cued already; the one-level route's 4-level tries left out. "
                   "<em>held</em>: the bidder had what the skip denies.</p><table><tr><th>controls shown</th><th>skipped suits</th>"
                   "<th>ace</th><th>king</th><th>void</th><th>singleton</th><th>none</th><th>held</th></tr>")
        for k, sk in ctab["skipped"].items():
            if sk["n"]:
                out.append(f"<tr><td>{h(k)}</td><td class=n>{sk['n']}</td>"
                           + "".join(f"<td class=n>{round(100 * sk[c])}%</td>" for c in CLASSES)
                           + f"<td class=n>{round(100 * sk['held_control'], 1)}%</td></tr>")
        out.append("</table>")
        low = sorted((x for x in crows if x["hcp"] <= 9), key=lambda x: x["hcp"])[:4]
        if low:
            out.append("<h3>Examples: control bids on 9 HCP or less</h3>")
            if gallery:
                sc = []
                for x in low:
                    calls = x["auction"].split()
                    sc.append((f"{x['seat']} {x['call']}, {x['hcp']} HCP", x["deal"],
                               SEATS[(SEATS.index(x["seat"]) - (len(calls) - 1)) % 4], calls))
                out.append(scene_div(console_scene(sc)))
            for x in low:
                calls = x["auction"].split()
                dealer = SEATS[(SEATS.index(x["seat"]) - (len(calls) - 1)) % 4]
                pic = "" if gallery else f"{compass_html(x['deal'], [x['seat']])}{auction_html(calls, dealer, [x['seat']])}"
                out.append(f"<div class=ex>{pic}"
                           f"<div><p>{x['seat']} bids {call_html(x['call'])}: {h(x['meaning'] or '')}<br>"
                           f"rule <code>{h(x['rule'])}</code> ({h(x['block'])}); {x['hcp']} HCP, holds "
                           f"{ {'A': 'the ace', 'K': 'the king', 'void': 'a void', 'sgl': 'a singleton', 'none': 'nothing'}[x['class']] }"
                           f" in {suit_html(x['suit'])}.</p></div></div>")
    if gallery:
        # the deals drawn by bridge-gallery's plain-JS renderer (its dist bundle, inline)
        out.append("<script type=module>\n" + gallery[0] + "\n"
                   "for (const d of document.querySelectorAll('.gallery'))\n"
                   "  renderScene(d, JSON.parse(d.dataset.scene), { layout: 'wide', width: Math.min(1150, d.clientWidth || 1150) })\n"
                   "</script>")
    out.append("</body></html>")
    path = outdir / "report.html"
    path.write_text("\n".join(out))
    return path


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run")
    r.add_argument("--spec", default=str(REPO / "probes/understanding/positions.toml"))
    r.add_argument("--out", required=True)
    r.add_argument("--only")
    r.add_argument("--rbb")
    r.add_argument("--workers", type=int, default=int(os.environ.get("RBB_CPUS", "4")))
    r.add_argument("--slack", type=int, default=3)
    r.add_argument("--target", type=int, default=200, help="real hands wanted a position")
    r.add_argument("--max-deals", dest="max_deals", type=int, default=60000)
    r.add_argument("--batch", type=int, default=4000, help="loose deals a round")
    r.add_argument("--script-deals", dest="script_deals", type=int, default=400)
    r.add_argument("--accept-sample", dest="accept_sample", type=int, default=100)
    r.add_argument("--fresh", action="store_true", help="deal the real hands again too")
    r.add_argument("--rescore", action="store_true", help="score again from the real hands already dealt")
    c = sub.add_parser("controls")
    c.add_argument("--out", required=True)
    c.add_argument("--pool", action="append", help="bid-pbn --json files (else deals and bids --deals)")
    c.add_argument("--deals", type=int, default=8000)
    c.add_argument("--min-hcp", dest="min_hcp", type=int, default=27)
    c.add_argument("--card", default="21GF-DEFAULT")
    c.add_argument("--rbb")
    p = sub.add_parser("report")
    p.add_argument("--out", required=True)
    p.add_argument("--spec", default=str(REPO / "probes/understanding/positions.toml"))
    p.add_argument("--md")
    a = ap.parse_args()
    return {"run": cmd_run, "controls": cmd_controls, "report": cmd_report}[a.cmd](a)


if __name__ == "__main__":
    sys.exit(main())
