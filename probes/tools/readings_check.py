#!/usr/bin/env python3
"""Which earlier call's reading excludes the real hidden hand? The readings
check of docs/reviews/2026-12-06-readings-competitive.md, over the decision
points of sim_offline_check.py (B2).

    probes/tools/readings_check.py run    --decisions B2/decisions.jsonl --out DIR \
        --s8 S8RUN --s8-rules PACK [--types competitive,double] [--other N] [--rbb RBB]
    probes/tools/readings_check.py bidder --out DIR --s8-rules PACK [--rbb RBB]
    probes/tools/readings_check.py report --out DIR [--md report.md]

B2 conditions every hidden seat on what it has shown (sim_script.py's
`shown` mode: each seat's ranges plus its translated `shown` clauses) and
found the real hidden hands meet those conditions in only 65% of
competitive and double positions. This tool finds why, for every such
position in B2's pool (not only the ones it simulated), with
doubling_sim_pilot.py's `excluded_by` idea made exact:

**run**: one `rbb call --batch --knowledge` query a position (the same
query B2's collect made: s8 positions on the s8 pack, 21GF-GIB, BEN's
explanations as heard meanings; random positions on the compiled rules,
NS 21GF-DEFAULT, EW 21GF-GIB), keeping every step's knowledge. For each
hidden seat and each step, its range clauses (HCP and suit-length ends,
balanced) are checked on the real hand in Python and its `shown` clauses
in dealer3 (one run a position, every distinct clause labelled). A
**culprit** is a step at which a failure appears that is still there in
the final condition: a range end (keyed by its kind, so a later
tightening of an already failed end is not a new culprit) or a `shown`
clause text. Each culprit records the step's caller, call, reading rule
(file:line), explanation, the failing clauses and, for range ends, by how
much the hand misses. `--other N` adds N positions of the other types
for contrast. Resumable.

**bidder**: for each culprit that is the excluded seat's own call made
by Rusty, asks the engine what it bid with the real hand there (the rule
that chose the call, and its call), so "read as a different rule than
chose it" separates from "our rules bid it on a hand our reading
excludes".

**report**: per type the share of positions whose real hands meet all
conditions (B2's 65%), the culprits grouped by (relation of the excluded
seat to the decider, the reading rule, the clause kind) weighted by
positions, and for each culprit call the outside readings of the same
call where we have them: BEN's own explanation (s8, BEN's calls), GIB's
bidding tree archive and Brill's /explain cache (the main checkout's
`.rbb-cache/gib-tree/xml/`, `.rbb-cache/brill-service/explain/`; nothing
is fetched). A culprit whose real hand meets an outside reading of its
call (HCP and suit lengths) is **too narrow**; one that meets none of
those it has is **off-system**; no outside reading, **unjudged**. Rusty's
own calls are by definition our own: a bid our reading excludes is a
reader/bidder mismatch whatever the outside readings say. A greedy pick
of five fix groups estimates how far the share would rise if those
readings admitted the real hands.
"""
from __future__ import annotations

import argparse
import collections
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import threading
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sim_script as ss  # noqa: E402
import sim_offline_check as soc  # noqa: E402

SEATS = "NESW"
SUITS = "SHDC"
LEN_IX = {"C": 0, "D": 1, "H": 2, "S": 3}
SEAT_NAME = {"North": "N", "East": "E", "South": "S", "West": "W"}
FOCUS = ("competitive", "double")


def rel(decider, seat):
    return {0: "self", 1: "LHO", 2: "partner", 3: "RHO"}[(SEATS.index(seat) - SEATS.index(decider)) % 4]


def call_text(c):
    if isinstance(c, str):
        return {"Pass": "P", "Double": "X", "Redouble": "XX"}.get(c, c)
    b = c["Bid"]
    st = {"Clubs": "C", "Diamonds": "D", "Hearts": "H", "Spades": "S", "NoTrump": "NT"}[b["strain"]]
    return f"{b['level']}{st}"


def same_call(x, y):
    def n(c):
        c = {"Pass": "P", "Double": "X", "Redouble": "XX"}.get(c, c)
        return c[:-1] if c.endswith("NT") else c.rstrip("T")
    return n(x) == n(y)


def shape_of(h):
    return {s: len(h[s]) for s in SUITS}


def balanced(h):
    d = sorted(shape_of(h).values(), reverse=True)
    return d in ([4, 3, 3, 3], [4, 4, 3, 2], [5, 3, 3, 2])


def range_fails(k, h):
    """Failing range ends of one knowledge row on the real hand h:
    {kind: (bound, actual, miss)}; miss > 0 is how far outside."""
    out = {}
    hc = soc.hcp(h)
    lo, hi = k["hcp"]["lo"], k["hcp"]["hi"]
    if lo > 0 and hc < lo:
        out["hcp_lo"] = (lo, hc, lo - hc)
    if hi < 37 and hc > hi:
        out["hcp_hi"] = (hi, hc, hc - hi)
    for s in SUITS:
        L = len(h[s])
        lo, hi = k["len"][LEN_IX[s]]["lo"], k["len"][LEN_IX[s]]["hi"]
        if lo > 0 and L < lo:
            out[f"{s}_lo"] = (lo, L, lo - L)
        if hi < 13 and L > hi:
            out[f"{s}_hi"] = (hi, L, L - hi)
    b = k.get("balanced", "Unknown")
    if b == "True" and not balanced(h):
        out["bal"] = ("balanced", "unbalanced", 1)
    elif b == "False" and balanced(h):
        out["unbal"] = ("unbalanced", "balanced", 1)
    return out


def predeal(deal):
    return "\n".join(f"predeal {ss.SEAT_WORD[s]} " + ", ".join(
        f"{x}{soc.hand_dict(deal, s)[x]}" for x in SUITS if soc.hand_dict(deal, s)[x]) for s in SEATS)


def eval_exprs(dealer3, deal, labelled):
    """{label: bool} for each dealer3 expression on the real deal."""
    if not labelled:
        return {}
    acts = [f'  average "{lab}" ({e})' for lab, e in labelled]
    text = predeal(deal) + "\ncondition 1\naction\n" + ",\n".join(acts) + "\n"
    with tempfile.NamedTemporaryFile("w", suffix=".dlr", delete=False) as tf:
        tf.write(text)
        path = tf.name
    r = subprocess.run([dealer3, "-q", "--stats-json", "-s", "1", "-p", "1", "-R", "1", path],
                       capture_output=True, text=True)
    os.unlink(path)
    if r.returncode:
        raise RuntimeError(r.stderr[-300:])
    return {x["label"]: bool(x["value"]) for x in json.loads(r.stdout)["averages"]}


def analyse(pos, know, dealer3):
    """Culprits per hidden seat from the per-step knowledge rows."""
    decider = pos["seat"]
    calls = pos["calls"]
    steps = know
    n = len(steps)
    out = {"id": pos["qid"], "source": pos["source"], "types": pos["types"], "seat": decider,
           "k": pos["k"], "dealer": pos["dealer"], "n_steps": n, "seats": {}}
    labelled, texts = [], {}
    tr = {s: ss.ShownTranslator(s) for s in SEATS}
    for s in SEATS:
        if s == decider:
            continue
        si = SEATS.index(s)
        for i, row in enumerate(steps):
            for t in row["seats"][si].get("shown") or []:
                key = (s, t)
                if key in texts:
                    continue
                expr, missing = tr[s].clause(t)
                lab = f"c{len(texts)}"
                texts[key] = (lab, expr, missing)
                if expr not in ("0", "1"):
                    labelled.append((lab, expr))
    val = eval_exprs(dealer3, pos["deal"], labelled)
    for s in SEATS:
        if s == decider:
            continue
        si = SEATS.index(s)
        h = soc.hand_dict(pos["deal"], s)

        def fails_at(i):
            k = steps[i]["seats"][si]
            rf = {f"range:{kd}": v for kd, v in range_fails(k, h).items()}
            sf = {}
            for t in k.get("shown") or []:
                lab, expr, _ = texts[(s, t)]
                if expr in ("0", "1"):
                    continue
                if not val.get(lab, True):
                    sf[f"shown:{t}"] = None
            return rf, sf

        per = [fails_at(i) for i in range(n)]
        final = set(per[-1][0]) | set(per[-1][1])
        rec = {"rel": rel(decider, s), "ok_ranges": not per[-1][0], "ok_shown": not final,
               "hcp": soc.hcp(h), "shape": "".join(str(len(h[x])) for x in SUITS), "culprits": []}
        seen = set()
        for i in range(n):
            rf, sf = per[i]
            new = [kd for kd in list(rf) + list(sf) if kd in final and kd not in seen]
            if not new:
                continue
            seen |= set(new)
            st = steps[i]["step"]
            caller = SEAT_NAME.get(st.get("caller"), st.get("caller", "?")[:1])
            rule = st.get("rule")
            c = {"at": i, "caller": caller, "caller_rel": rel(decider, caller), "own": caller == s,
                 "call": calls[i] if i < len(calls) else "?", "prefix": " ".join(calls[:i]),
                 "rule": f"{rule['file']}:{rule['line']}" if rule else "(no rule)",
                 "explanation": st.get("explanation") or "", "artificial": bool(st.get("artificial")),
                 "fails": []}
            for kd in new:
                if kd in rf:
                    b, act, miss = rf[kd]
                    c["fails"].append({"kind": kd, "bound": b, "actual": act, "miss": miss})
                else:
                    t = kd[6:]
                    c["fails"].append({"kind": "neg" if t.startswith("!") else "pos", "text": t})
            rec["culprits"].append(c)
        out["seats"][s] = rec
    out["ok_ranges"] = all(r["ok_ranges"] for r in out["seats"].values())
    out["ok_shown"] = all(r["ok_shown"] for r in out["seats"].values())
    return out


def load_positions(a):
    by = collections.OrderedDict()
    for line in open(a.decisions):
        r = json.loads(line)
        qid = r["id"].rsplit("|", 1)[0]
        p = by.get(qid)
        if p is None:
            by[qid] = {"qid": qid, "source": r["source"], "board": r["board"], "table": r["table"], "k": r["k"],
                       "seat": r["seat"], "deal": r["deal"], "dealer": r["dealer"], "vul": r["vul"],
                       "scoring": r["scoring"], "calls": r["calls"], "types": [r["type"]]}
        elif r["type"] not in p["types"]:
            p["types"].append(r["type"])
    types = set(a.types.split(","))
    focus = [p for p in by.values() if types & set(p["types"])]
    rest = [p for p in by.values() if not types & set(p["types"])]
    rest.sort(key=lambda p: hashlib.sha1(p["qid"].encode()).hexdigest())
    return focus + rest[:a.other]


def s8_meta(rundir):
    out = {}
    for t in soc.iter_s8(rundir):
        out[(t["board"], t["table"])] = (t["by"], t["expl"])
    return out


def batch(rbb, queries, card, ew_card, rules, workers, handle):
    """Run call --batch --knowledge over queries; handle(record) per answer."""
    args = [rbb, "call", "--batch", "--knowledge", "-c", card]
    if ew_card:
        args += ["--ew-card", ew_card]
    if rules:
        args += ["--rules", rules]

    def work(chunk):
        with tempfile.NamedTemporaryFile("w", suffix=".jsonl", delete=False) as f:
            for q in chunk:
                f.write(json.dumps(q) + "\n")
            name = f.name
        pr = subprocess.Popen(args, stdin=open(name), stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        for line in pr.stdout:
            try:
                handle(json.loads(line))
            except ValueError:
                continue
        pr.wait()
        os.unlink(name)

    chunks = [queries[i::workers] for i in range(workers)]
    th = [threading.Thread(target=work, args=(c,)) for c in chunks if c]
    for x in th:
        x.start()
    for x in th:
        x.join()


def cmd_run(a):
    os.makedirs(a.out, exist_ok=True)
    rbb, dealer3 = ss.find_rbb(a.rbb), ss.find_dealer(None)
    path = os.path.join(a.out, "readings.jsonl")
    done = set()
    if os.path.exists(path):
        done = {json.loads(x)["id"] for x in open(path) if x.strip()}
    pos = [p for p in load_positions(a) if p["qid"] not in done]
    meta = s8_meta(a.s8) if a.s8 and any(p["source"] == "s8" for p in pos) else {}
    print(f"readings: {len(pos)} positions to check ({len(done)} done)", file=sys.stderr)
    byid = {p["qid"]: p for p in pos}
    lock = threading.Lock()
    outf = open(path, "a")
    pool = ThreadPoolExecutor(a.workers)
    cnt = [0]

    def finish(rec):
        p = byid.get(rec.get("id"))
        k = rec.get("knowledge") or []
        if p is None or not k:
            return
        try:
            res = analyse(p, k, dealer3)
        except Exception as e:  # noqa: BLE001
            res = {"id": p["qid"], "error": str(e)[:300]}
        if p["source"] == "s8":
            by, expl = meta.get((p["board"], p["table"]), (None, None))
            if by:
                for srec in res.get("seats", {}).values():
                    for c in srec["culprits"]:
                        c["by"] = by[c["at"]]
                        c["ben_expl"] = expl[c["at"]] if by[c["at"]] != "A" else None
        with lock:
            outf.write(json.dumps(res) + "\n")
            cnt[0] += 1
            if cnt[0] % 1000 == 0:
                outf.flush()
                print(f"  {cnt[0]}/{len(pos)}", file=sys.stderr, flush=True)

    def handle(rec):
        pool.submit(finish, rec)

    for src in ("s8", "random"):
        qs = []
        for p in pos:
            if p["source"] != src:
                continue
            hd = soc.hand_dict(p["deal"], p["seat"])
            q = {"id": p["qid"], "hand": ".".join(hd[s] for s in SUITS), "auction": soc.auction_text(p["calls"]),
                 "dealer": p["dealer"], "vul": p["vul"], "scoring": p["scoring"]}
            if src == "s8":
                by, expl = meta[(p["board"], p["table"])]
                q["meanings"] = [expl[i] if by[i] != "A" else "" for i in range(p["k"])]
            qs.append(q)
        if not qs:
            continue
        if src == "s8":
            batch(rbb, qs, a.s8_card, None, a.s8_rules, a.workers, handle)
        else:
            batch(rbb, qs, a.random_card, a.random_ew_card, None, a.workers, handle)
    pool.shutdown(wait=True)
    outf.close()


def cmd_bidder(a):
    """The rule Rusty bid by at each own-call culprit, with the real hand."""
    rbb = ss.find_rbb(a.rbb)
    recs = [json.loads(x) for x in open(os.path.join(a.out, "readings.jsonl")) if x.strip()]
    dec = {}
    for line in open(a.decisions):
        r = json.loads(line)
        dec.setdefault(r["id"].rsplit("|", 1)[0], r)
    path = os.path.join(a.out, "bidder.jsonl")
    done = set()
    if os.path.exists(path):
        done = {json.loads(x)["id"] for x in open(path) if x.strip()}
    qs = {"s8": [], "random": []}
    for r in recs:
        if r.get("error") or r["ok_shown"]:
            continue
        d = dec[r["id"]]
        for s, srec in r["seats"].items():
            for c in srec["culprits"]:
                if not c["own"] or c.get("by", "A") != "A":
                    continue
                qid = f"{r['id']}|{s}|{c['at']}"
                if qid in done:
                    continue
                hd = soc.hand_dict(d["deal"], s)
                q = {"id": qid, "hand": ".".join(hd[x] for x in SUITS),
                     "auction": soc.auction_text(d["calls"][:c["at"]]),
                     "dealer": d["dealer"], "vul": d["vul"], "scoring": d["scoring"]}
                qs[r["source"]].append(q)
    meta = s8_meta(a.s8) if a.s8 and qs["s8"] else {}
    if qs["s8"]:
        for q in qs["s8"]:
            b, t = int(q["id"].split("|")[1]), int(q["id"].split("|")[2])
            by, expl = meta[(b, t)]
            n = len(q["auction"].split()) if q["auction"] else 0
            q["meanings"] = [expl[i] if by[i] != "A" else "" for i in range(n)]
    print(f"bidder: {len(qs['s8'])} s8 + {len(qs['random'])} random culprits", file=sys.stderr)
    lock = threading.Lock()
    outf = open(path, "a")

    def handle(rec):
        d = rec.get("decision") or rec
        rule = d.get("rule")
        out = {"id": rec.get("id"), "call": call_text(d.get("call", "?")),
               "rule": f"{rule['file']}:{rule['line']}" if rule else "(no rule)",
               "explanation": d.get("explanation")}
        with lock:
            outf.write(json.dumps(out) + "\n")

    args_s8 = [rbb, "call", "--batch", "-c", a.s8_card, "--rules", a.s8_rules]
    for src, qq in qs.items():
        if not qq:
            continue
        b_args = args_s8 if src == "s8" else [rbb, "call", "--batch", "-c", a.random_card,
                                              "--ew-card", a.random_ew_card]
        chunks = [qq[i::a.workers] for i in range(a.workers)]

        def work(chunk, b_args=b_args):
            with tempfile.NamedTemporaryFile("w", suffix=".jsonl", delete=False) as f:
                for q in chunk:
                    f.write(json.dumps(q) + "\n")
                name = f.name
            pr = subprocess.Popen(b_args + ["--json"], stdin=open(name), stdout=subprocess.PIPE,
                                  stderr=subprocess.DEVNULL, text=True)
            for line in pr.stdout:
                try:
                    handle(json.loads(line))
                except ValueError:
                    pass
            pr.wait()
            os.unlink(name)
        th = [threading.Thread(target=work, args=(c,)) for c in chunks if c]
        for x in th:
            x.start()
        for x in th:
            x.join()
    outf.close()


# ------------------------------------------------------- outside readings

def main_cache():
    try:
        g = subprocess.run(["git", "-C", str(Path(__file__).resolve().parent), "rev-parse", "--path-format=absolute",
                            "--git-common-dir"], capture_output=True, text=True, check=True).stdout.strip()
        return Path(g).parent / ".rbb-cache"
    except (subprocess.CalledProcessError, OSError):
        return Path(__file__).resolve().parents[2] / ".rbb-cache"


GRNG = r"(\d+)(?:-(\d+)|([+-]))?"


def g_rng(m):
    lo, hi, sign = m.group(1), m.group(2), m.group(3)
    lo = int(lo)
    if hi:
        return (lo, int(hi))
    return (lo, None) if sign == "+" else ((None, lo) if sign == "-" else (lo, lo))


def parse_gib(m):
    """GIB-style meaning ('Takeout double -- 3+!C; 4-!S; 12+ HCP', BEN's and
    GIB's tree alike): {hcp, len}; None if it states nothing checkable."""
    if not m:
        return None
    body = m.rpartition("--")[2] if "--" in m else m
    out = {"hcp": None, "len": {}}
    for part in [p.strip() for p in body.split(";") if p.strip()]:
        x = re.fullmatch(GRNG + r"\s*!([CDHS])", part)
        if x:
            out["len"][x.group(4)] = g_rng(x)
            continue
        x = re.fullmatch(GRNG + r"\s*HCP", part)
        if x:
            out["hcp"] = g_rng(x)
    if out["hcp"] is None and not out["len"]:
        return None
    return out


def meets(ref, hc, shape):
    """Does the hand (hcp, {suit: len}) meet a {hcp, len} reading?"""
    lo, hi = ref["hcp"] or (None, None)
    if lo is not None and hc < lo or hi is not None and hc > hi:
        return False
    for s, (lo, hi) in ref["len"].items():
        if lo is not None and shape[s] < lo or hi is not None and shape[s] > hi:
            return False
    return True


class Outside:
    """GIB's tree archive and Brill's /explain cache, read only."""

    def __init__(self):
        c = main_cache()
        self.gib_dir = c / "gib-tree" / "xml"
        self.brill = {}
        bd = c / "brill-service" / "explain"
        if bd.exists():
            for f in bd.iterdir():
                try:
                    rows = json.loads(f.read_text())
                except (ValueError, OSError):
                    continue
                if not isinstance(rows, list):
                    continue
                pre = []
                for e in rows:
                    bid = (e.get("bid") or "").upper()
                    key = " ".join(pre)
                    ref = self.brill_ref(e)
                    self.brill.setdefault((key, bid), ref)
                    pre.append(bid)
        self.gib_cache = {}

    @staticmethod
    def brill_ref(e):
        ex = e.get("explanation") or []
        x = ex[0] if ex else {}
        c = x.get("extractedConstraints") or {}
        if not c:
            return None
        h = c.get("hcp") or {}
        out = {"hcp": (h.get("min") or None, h.get("max") if (h.get("max") or 99) < 25 else None), "len": {},
               "name": x.get("explainingRuleSetName") or ""}
        for s, k in (("C", "clubLength"), ("D", "diamondLength"), ("H", "heartLength"), ("S", "spadeLength")):
            v = c.get(k) or {}
            if v.get("min") or v.get("max") is not None:
                out["len"][s] = (v.get("min") or None, v.get("max"))
        return out

    @staticmethod
    def gib_call(c):
        t = {"Pass": "P", "X": "D", "XX": "R"}.get(c, c)
        return t.replace("NT", "N").upper()

    def gib(self, prefix, call):
        key = "-".join(self.gib_call(c) for c in prefix) or "_"
        if key not in self.gib_cache:
            p = self.gib_dir / f"{key}.xml"
            t = None
            if p.exists():
                import xml.etree.ElementTree as ET
                try:
                    root = ET.fromstring(p.read_bytes())
                    t = {r.get("b").upper(): r.get("m") or "" for r in root.iter("r")}
                except ET.ParseError:
                    t = None
            self.gib_cache[key] = t
        t = self.gib_cache[key]
        if t is None:
            return "absent", None
        m = t.get(self.gib_call(call))
        return ("present", parse_gib(m)) if m is not None else ("nocall", None)

    def brill_at(self, prefix, call):
        key = " ".join("P" if c == "Pass" else c for c in prefix)
        return self.brill.get((key, "P" if call == "Pass" else call), "absent")


def rule_short(r):
    """file:line from the rules root, whatever directory the rules were in."""
    m = re.search(r"(?:^|/)(?:rules|conventions)/(.*)$", r)
    return m.group(1) if m else r


def kind_of(f):
    k = f["kind"]
    return ("neg" if k == "neg" else "pos" if k == "pos" else "HCP" if k.startswith("range:hcp")
            else "bal" if "bal" in k else "len")


def fix_key(c, f=None):
    """The group a culprit belongs to, the unit a fix touches: the reading
    rule (a call no rule reads: the call)."""
    r = rule_short(c["rule"])
    if r == "(no rule)":
        return f"(no rule) {c['call']}"
    # the two sources ran different rule revisions: a rule is its file and
    # explanation, with the line kept per source for the table
    ex = re.sub(r"[♠♥♦♣]|\b(spades|hearts|diamonds|clubs)\b", "<s>", c["explanation"])
    return f"{r.rsplit(':', 1)[0]} \"{ex}\""


def cmd_report(a):
    recs = [json.loads(x) for x in open(os.path.join(a.out, "readings.jsonl")) if x.strip()]
    errs = [r for r in recs if r.get("error")]
    recs = [r for r in recs if not r.get("error")]
    bidder = {}
    bp = os.path.join(a.out, "bidder.jsonl")
    if os.path.exists(bp):
        for x in open(bp):
            b = json.loads(x)
            bidder[b["id"]] = b
    out = Outside()
    L = []
    P = L.append

    def typ(r):
        for t in FOCUS:
            if t in r["types"]:
                return t
        return "other"

    # 1. agreement by type and source
    P("## Agreement: real hidden hands meet our conditions\n")
    P("| type | source | positions | ranges only | ranges + shown |")
    P("|---|---|---:|---:|---:|")
    groups = collections.defaultdict(list)
    for r in recs:
        for t in r["types"]:
            groups[(t if t in FOCUS else "other", r["source"])].append(r)
            groups[(t if t in FOCUS else "other", "both")].append(r)
    for key in sorted(groups):
        rs = list({r["id"]: r for r in groups[key]}.values())
        n = len(rs)
        P(f"| {key[0]} | {key[1]} | {n} | {100 * sum(r['ok_ranges'] for r in rs) / n:.1f}% | "
          f"{100 * sum(r['ok_shown'] for r in rs) / n:.1f}% |")
    P(f"\n{len(errs)} positions failed to analyse.\n")

    focus = [r for r in recs if set(r["types"]) & set(FOCUS) and (not a.source or r["source"] == a.source)]
    nf = len(focus)
    # 2. which seat, own call or not, kind
    P("## Excluded seats in competitive and double positions\n")
    seat_c = collections.Counter()
    for r in focus:
        for s, sr in r["seats"].items():
            if not sr["ok_shown"]:
                seat_c[sr["rel"]] += 1
    P("| seat | positions where its hand is excluded | share |")
    P("|---|---:|---:|")
    for k, v in seat_c.most_common():
        P(f"| {k} | {v} | {100 * v / nf:.1f}% |")

    # per culprit records
    cul = []
    for r in focus:
        for s, sr in r["seats"].items():
            for c in sr["culprits"]:
                shape = dict(zip(SUITS, (int(x) for x in sr["shape"])))
                cul.append((r, s, sr, c, shape))
    P("\n### Culprit calls by whose call and kind of clause\n")
    kc = collections.Counter()
    for r, s, sr, c, shape in cul:
        who = "own call" if c["own"] else f"{c['caller_rel']}'s call"
        ksum = set()
        for f in c["fails"]:
            k = f["kind"]
            ksum.add("negative inference" if k == "neg" else "shown (positive)" if k == "pos" else
                     "HCP" if k.startswith("range:hcp") else "balanced" if "bal" in k else "suit length")
        kc[(sr["rel"], who, " + ".join(sorted(ksum)))] += 1
    P("| excluded seat | culprit | failing clauses | culprits |")
    P("|---|---|---|---:|")
    for k, v in kc.most_common(25):
        P(f"| {k[0]} | {k[1]} | {k[2]} | {v} |")

    # 3. range misses
    P("\n### Range ends missed, by how much\n")
    miss = collections.Counter()
    for r, s, sr, c, shape in cul:
        for f in c["fails"]:
            if f["kind"].startswith("range:"):
                kd = f["kind"][6:]
                kd = "hcp_" + kd[4:] if kd.startswith("hcp") else ("len_" + kd[2:] if kd[1] == "_" else kd)
                miss[(kd, min(f["miss"], 4))] += 1
    P("| end | miss 1 | 2 | 3 | 4+ |")
    P("|---|---:|---:|---:|---:|")
    for kd in sorted({k[0] for k in miss}):
        P(f"| {kd} | " + " | ".join(str(miss[(kd, m)]) for m in (1, 2, 3, 4)) + " |")

    # 4. outside readings per culprit (own calls)
    verdict = collections.Counter()
    for r, s, sr, c, shape in cul:
        if not c["own"]:
            v = "inferred from another seat's call"
        else:
            refs = []
            if c.get("ben_expl") is not None:
                b = parse_gib(c["ben_expl"])
                if b:
                    refs.append(("BEN", meets(b, sr["hcp"], shape)))
            prefix = c["prefix"].split() if c["prefix"] else []
            st, g = out.gib(prefix, c["call"])
            if g:
                refs.append(("GIB", meets(g, sr["hcp"], shape)))
            br = out.brill_at(prefix, c["call"])
            if isinstance(br, dict):
                refs.append(("Brill", meets(br, sr["hcp"], shape)))
            c["refs"] = refs
            if not refs:
                v = "unjudged"
            elif any(ok for _, ok in refs):
                v = "too narrow"
            else:
                v = "off-system"
        c["verdict"] = v
        who = "Rusty" if c.get("by", "A") == "A" else "BEN"
        verdict[(r["source"], who, v)] += 1
    ben = collections.Counter()
    for r, s_, sr, c, shape in cul:
        if c.get("by", "A") != "A" and c["own"]:
            b = parse_gib(c.get("ben_expl") or "")
            ben["no checkable explanation" if not b else
                "meets BEN's own explanation" if meets(b, sr["hcp"], shape) else
                "outside BEN's own explanation"] += 1
    if ben:
        P("\n## BEN's calls against BEN's own explanation\n")
        P("| BEN's real hand | culprits |")
        P("|---|---:|")
        for k, v in ben.most_common():
            P(f"| {k} | {v} |")
    P("\n## Too narrow or off-system\n")
    P("| source | caller | verdict | culprits |")
    P("|---|---|---|---:|")
    for k, v in sorted(verdict.items()):
        P(f"| {k[0]} | {k[1]} | {k[2]} | {v} |")
    ref_seen = collections.Counter()
    for r, s, sr, c, shape in cul:
        for nm, ok in c.get("refs") or []:
            ref_seen[(nm, ok)] += 1
    P("\nOutside readings found: " + ", ".join(f"{nm} {'meets' if ok else 'excludes'} {v}"
                                              for (nm, ok), v in sorted(ref_seen.items())) + ".\n")

    # 5. Rusty's own calls: bid by which rule
    P("## Rusty's own calls our reading excludes: bid by the same rule?\n")
    same = collections.Counter()
    pairs = collections.Counter()
    for r, s, sr, c, shape in cul:
        if not c["own"] or c.get("by", "A") != "A":
            continue
        b = bidder.get(f"{r['id']}|{s}|{c['at']}")
        if not b:
            same["not asked"] += 1
            continue
        if not same_call(b["call"], c["call"]):
            same["engine now bids another call (rules or meanings differ)"] += 1
            continue
        if b["rule"] == c["rule"]:
            same["same rule bid and read it"] += 1
        else:
            same["read as a different rule than chose it"] += 1
            pairs[(rule_short(b["rule"]), rule_short(c["rule"]))] += 1
    P("| case | culprits |")
    P("|---|---:|")
    for k, v in same.most_common():
        P(f"| {k} | {v} |")
    if pairs:
        P("\nTop (chosen by -> read as) pairs:\n")
        P("| chosen by | read as | culprits |")
        P("|---|---|---:|")
        for (x, y), v in pairs.most_common(15):
            P(f"| {x} | {y} | {v} |")

    # 6. top offender groups and the greedy fix estimate
    P("\n## Top offenders\n")
    gpos = collections.defaultdict(set)
    ginfo = collections.defaultdict(lambda: {"calls": collections.Counter(), "rel": collections.Counter(),
                                             "kinds": collections.Counter(), "verdict": collections.Counter(),
                                             "src": collections.Counter(), "miss": collections.Counter(),
                                             "who": collections.Counter(), "lines": collections.Counter()})
    pos_keys = {}
    for r in focus:
        keys = set()
        for s_, sr in r["seats"].items():
            for c in sr["culprits"]:
                k = fix_key(c)
                keys.add(k)
                if r["id"] in gpos[k]:
                    continue
                gpos[k].add(r["id"])
                g = ginfo[k]
                g["calls"][c["call"]] += 1
                g["lines"][(r["source"], rule_short(c["rule"]))] += 1
                g["rel"][sr["rel"]] += 1
                g["src"][r["source"]] += 1
                g["verdict"][c.get("verdict")] += 1
                g["who"]["BEN" if c.get("by", "A") != "A" else "Rusty"] += 1
                for f in c["fails"]:
                    g["kinds"][kind_of(f)] += 1
                    if f["kind"].startswith("range:"):
                        g["miss"][f"{f['kind'][6:]}+{f['miss']}"] += 1
        if not r["ok_shown"]:
            pos_keys[r["id"]] = keys
    nfail = len(pos_keys)
    P(f"Grouped by the rule that reads the culprit call (file:line in the rules each source used). "
      f"{nfail} of {nf} competitive or double positions fail; positions = those where this rule's "
      f"reading excludes a real hand.\n")

    def top3(cn, n=3):
        return ", ".join(f"{k} {v}" for k, v in cn.most_common(n))
    P("| # | reading rule | lines (source) | calls | positions | s8 / random | caller | excluded seat | clauses | range misses | verdicts |")
    P("|---:|---|---|---|---:|---|---|---|---|---|---|")
    top = sorted(gpos, key=lambda k: -len(gpos[k]))[:a.top]
    for i, k in enumerate(top, 1):
        g = ginfo[k]
        ln = ", ".join(f"{x[1].rsplit(':', 1)[-1]} ({x[0]})" for x, _ in g["lines"].most_common(2))
        P(f"| {i} | `{k}` | {ln} | {top3(g['calls'])} | {len(gpos[k])} | {g['src']['s8']} / {g['src']['random']} | "
          f"{top3(g['who'], 2)} | {top3(g['rel'])} | {top3(g['kinds'], 4)} | {top3(g['miss'])} | "
          f"{top3(g['verdict'])} |")

    P("\n### If the top fixes were made\n")
    P("A fix admits every real hand that rule's reading excludes. A position passes when every rule "
      "excluding one of its real hands is fixed; picked greedily.\n")
    P("| fixes | rule added | positions passing | share |")
    P("|---:|---|---:|---:|")
    base_ok = nf - nfail
    P(f"| 0 | (today) | {base_ok} | {100 * base_ok / nf:.1f}% |")
    chosen, remaining = [], dict(pos_keys)
    passing = base_ok
    cand = sorted(gpos, key=lambda k: -len(gpos[k]))[:200]
    for n in range(1, a.fixes + 1):
        best, gain = None, -1
        for g in cand:
            if g in chosen:
                continue
            cg = set(chosen) | {g}
            add = sum(1 for ks in remaining.values() if ks <= cg)
            if add > gain:
                best, gain = g, add
        if best is None:
            break
        chosen.append(best)
        cg = set(chosen)
        newly = [pid for pid, ks in remaining.items() if ks <= cg]
        for pid in newly:
            remaining.pop(pid)
        passing += len(newly)
        P(f"| {n} | `{best}` | {passing} | {100 * passing / nf:.1f}% |")
    # families: one engine or rule-family fix each
    def family(k):
        if k.startswith("(no rule)"):
            return "calls no rule reads (BEN's, read from its explanation)"
        if re.search(r'"(Takeout|Reopening double)', k):
            return "takeout and reopening doubles (shape)"
        if re.search(r'"(No further bid|Not enough to advance|No opening bid|No suitable bid|Pass)', k):
            return "passes (caps and negative inferences)"
        if '"Raise' in k:
            return "raises in competition"
        if re.search(r'"(Weak two|Preempt)', k):
            return "preempts"
        return "other"
    fam_pos = collections.defaultdict(set)
    for pid, ks in pos_keys.items():
        for k in ks:
            fam_pos[family(k)].add(pid)
    P("\n### By family\n")
    P("| family | failing positions it touches | passing if only it were fixed | share |")
    P("|---|---:|---:|---:|")
    for f_, ps in sorted(fam_pos.items(), key=lambda x: -len(x[1])):
        alone = sum(1 for pid in ps if all(family(k) == f_ for k in pos_keys[pid]))
        P(f"| {f_} | {len(ps)} | +{alone} | {100 * (base_ok + alone) / nf:.1f}% |")
    only = collections.Counter(next(iter(ks)) for ks in pos_keys.values() if len(ks) == 1)
    P(f"\nPositions with a single excluding rule: {sum(only.values())} of {nfail}. "
      f"Upper bound of fixing every rule that is the only one excluding somewhere: "
      f"{100 * (base_ok + sum(only.values())) / nf:.1f}%.\n")
    nk = collections.Counter(min(len(ks), 4) for ks in pos_keys.values())
    P("Excluding rules a failing position: " + ", ".join(f"{k if k < 4 else '4+'}: {v}"
                                                       for k, v in sorted(nk.items())) + ".\n")
    # per source
    for src in ("s8", "random"):
        fs = [r for r in focus if r["source"] == src]
        if not fs:
            continue
        ok0 = sum(r["ok_shown"] for r in fs)
        ok5 = ok0 + sum(1 for r in fs if not r["ok_shown"] and pos_keys[r["id"]] <= set(chosen))
        P(f"- {src}: {100 * ok0 / len(fs):.1f}% today, {100 * ok5 / len(fs):.1f}% with the {len(chosen)} fixes.")
    md = "\n".join(L) + "\n"
    if a.md:
        Path(os.path.join(a.out, a.md)).write_text(md)
    print(md)
    # examples for the top groups
    exf = os.path.join(a.out, "examples.jsonl")
    with open(exf, "w") as f:
        for k in top:
            n = 0
            for r in focus:
                if r["id"] not in gpos[k]:
                    continue
                for s, sr in r["seats"].items():
                    for c in sr["culprits"]:
                        if fix_key(c) == k:
                            f.write(json.dumps({"group": k, "id": r["id"], "seat": s, "rel": sr["rel"],
                                                "hcp": sr["hcp"], "shape": sr["shape"], "culprit": c}) + "\n")
                            n += 1
                if n >= 8:
                    break


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cmd", choices=["run", "bidder", "report"])
    ap.add_argument("--out", required=True)
    ap.add_argument("--decisions")
    ap.add_argument("--types", default="competitive,double")
    ap.add_argument("--other", type=int, default=0)
    ap.add_argument("--s8")
    ap.add_argument("--s8-rules")
    ap.add_argument("--s8-card", default="21GF-GIB")
    ap.add_argument("--random-card", default="21GF-DEFAULT")
    ap.add_argument("--random-ew-card", default="21GF-GIB")
    ap.add_argument("--rbb")
    ap.add_argument("--workers", type=int, default=int(os.environ.get("RBB_CPUS", "4")))
    ap.add_argument("--top", type=int, default=20)
    ap.add_argument("--fixes", type=int, default=5)
    ap.add_argument("--md")
    ap.add_argument("--source", choices=["s8", "random"], help="report: one source's positions only")
    a = ap.parse_args()
    {"run": cmd_run, "bidder": cmd_bidder, "report": cmd_report}[a.cmd](a)


if __name__ == "__main__":
    main()
