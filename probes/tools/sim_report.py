#!/usr/bin/env python3
"""Per-position simulation report: the sim step of hand triage.

    probes/tools/sim_report.py run POSITIONS.json --out DIR [--rbb RBB] [--rules PACK]
        [--card 21GF-GIB] [--deals 500] [--threads 6] [--variant base|theirs]
        [--library | --no-library] [--zrd FILE] [--index DIR] [--only id,id]
    probes/tools/sim_report.py summary DIR

One report per position (DIR/<id>.md and DIR/<id>.json), and DIR/summary.md:

1. **The real deal as a test case.** The script `rbb sim` deals on, with all
   four real hands pre-dealt: is the deal emitted? If not, the seat, the
   condition parts it fails, and the call and clause that excluded it
   (readings_check.analyse, the misfit attribution of
   docs/phase-b/sim-qualification.md).
2. **How constrained each hidden seat is**, over the accepted sample: HCP
   (mean, sd, 5-95%), total points, controls and losers (the engine's own
   definitions from eval.rs / facts.rs, recomputed here), suit lengths, the
   top shapes, and the variety: the entropy in bits of (shape S-H-D-C x HCP
   band of 3) against an unconditioned hand's; where the real hand sits.
3. **Double dummy.** Tricks per strain for the relevant declarer; P(makes)
   per candidate contract, plain DD and biased DD (every declarer one trick
   fewer), with the binomial SE; the trip point (IMP: trip_points.py's
   break-even, loss / (gain + loss) on the WBF scale, worked out here for
   the pair against the baseline since trip_points.py is on PR #116; MP/BAM
   50%; docs/BIDDING-MODEL.md 6.1); a verdict: clear right, clear wrong, or coin flip (within
   2 SE of the trip point, or on opposite sides plain against biased). Where
   no trip point applies (a pass that defends, a double, a raise that gains
   nothing when it makes) the verdict is on the expected gain against the
   baseline (IMPs against 0, MP against 50%), which is always shown.
4. **Stamp:** rules_id, engine version, N, seed, timings.

Two ways to get the deals:
- **A, dealt and solved**: `rbb sim` (our hand fixed, the others dealt by
  dealer3, solved by bridge-solver), N deals, `--referee dd --p none`.
- **B, library, no solve** (`--library`): Pavlicek's pre-solved deals
  (rpdd.zrd, 10,485,760 deals; licensed: nothing of it is written out but
  counts and summaries) filtered by the same script, our hand matched by
  class (a: same shape and HCP; b: same shape, HCP +- 1; R: A K Q J and
  length exact in every suit, spots free, with the 24 suit relabelings), all
  4 rotations, the study's test ranges excluded
  (docs/phase-b/sim-qualification.md, "Pre-solved deals"). Needs Python
  3.11+ with numpy (readings_check imports tomllib; ~/venvs/pss is 3.10)
  and the study's feature index (`--index`, build_index.py of that study).

Positions file: a JSON list as probes/fallback-stops/sim-positions.json
(`id hand auction dealer vul scoring seat candidates`, optional `meanings
deal knowledge_file seat_extra field actual note`); `knowledge_file` is
resolved against the positions file's directory.
"""
import argparse
import collections
import itertools
import json
import math
import os
import re
import resource
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import brill_report as br  # noqa: E402
import readings_check as rc  # noqa: E402
import sim_script as ss  # noqa: E402

SEATS = "NESW"
SUITS = "SHDC"
SEAT_WORD = {"N": "north", "E": "east", "S": "south", "W": "west"}
CONTRACT = re.compile(r"([1-7])(NT|[CDHS])(XX|X|xx|x)? ([NESW])")
MAIN = Path("/Volumes/Express2T/Development/GitHub/rusty-bidding-bot")
ZRD = MAIN.parent / "rpdd-library/rpdd.zrd"
INDEX = MAIN / ".rbb-cache/simchar/rpdd-2026-12-07/index"


# ------------------------------------------------------------------ hands

def hands_of(deal):
    first, rest = deal.split(":", 1)
    hs = rest.split()
    i0 = SEATS.index(first)
    return {SEATS[(i0 + i) % 4]: hs[i] for i in range(4)}


HCPV = {"A": 4, "K": 3, "Q": 2, "J": 1}


def feats(hand):
    """HCP, lengths S H D C, and the engine's points / controls / losers
    (eval.rs term table, facts.rs: points = HCP + 1/2 a ten + 1 a card beyond
    four, whole part; controls A 2 K 1; losers: per suit the top min(len, 3)
    cards less A, K with 2+, Q with 3+)."""
    parts = hand.split(".")
    L = [len(p) for p in parts]
    h = sum(HCPV.get(c, 0) for p in parts for c in p)
    tens = sum(p.count("T") for p in parts)
    excess = sum(max(0, x - 4) for x in L)
    pts = int(h + tens / 2 + excess)
    ctl = sum(2 * ("A" in p) + ("K" in p) for p in parts)
    los = 0
    for p, n in zip(parts, L):
        m = min(n, 3)
        los += m - (("A" in p) + (m >= 2 and "K" in p) + (m >= 3 and "Q" in p))
    return {"hcp": h, "len": L, "points": pts, "controls": ctl, "losers": los}


def quantile(xs, q):
    s = sorted(xs)
    if not s:
        return None
    k = (len(s) - 1) * q
    a, b = int(math.floor(k)), int(math.ceil(k))
    return s[a] + (s[b] - s[a]) * (k - a)


def dist_stats(xs, real=None):
    n = len(xs)
    m = sum(xs) / n
    sd = math.sqrt(sum((x - m) ** 2 for x in xs) / max(1, n - 1))
    out = {"mean": round(m, 2), "sd": round(sd, 2), "p5": quantile(xs, 0.05), "p95": quantile(xs, 0.95),
           "min": min(xs), "max": max(xs)}
    if real is not None:
        below = sum(x < real for x in xs)
        eq = sum(x == real for x in xs)
        out["real"] = real
        out["real_pct"] = round(100 * (below + eq / 2) / n, 1)   # mid-rank percentile
        out["real_in_90"] = out["p5"] <= real <= out["p95"]
    return out


def entropy(counter):
    n = sum(counter.values())
    return -sum(c / n * math.log2(c / n) for c in counter.values() if c)


def shape_key(L):
    return "-".join(map(str, L))


def variety_key(f):
    return (shape_key(f["len"]), min(f["hcp"] // 3, 7))


_BASELINE = {}


def baseline_variety(n=20000, seed=20261208):
    """Entropy of (shape x HCP band) for unconditioned hands, same n as asked."""
    if n in _BASELINE:
        return _BASELINE[n]
    import random
    rng = random.Random(seed)
    deck = [s + r for s in SUITS for r in "AKQJT98765432"]
    cnt = collections.Counter()
    for _ in range(n):
        h = rng.sample(deck, 13)
        hand = ".".join("".join(c[1] for c in h if c[0] == s) for s in SUITS)
        cnt[variety_key(feats(hand))] += 1
    _BASELINE[n] = entropy(cnt)
    return _BASELINE[n]


def seat_report(hands, real):
    """hands: list of hand strings (S.H.D.C); real: the real hand or None."""
    F = [feats(h) for h in hands]
    rf = feats(real) if real else None
    out = {"n": len(F)}
    for k in ("hcp", "points", "controls", "losers"):
        out[k] = dist_stats([f[k] for f in F], rf[k] if rf else None)
    out["len"] = {s: dist_stats([f["len"][i] for f in F], rf["len"][i] if rf else None) for i, s in enumerate(SUITS)}
    out["len_dist"] = {s: dict(sorted(collections.Counter(f["len"][i] for f in F).items())) for i, s in enumerate(SUITS)}
    sh = collections.Counter(shape_key(f["len"]) for f in F)
    out["shapes_top"] = [[k, round(v / len(F), 3)] for k, v in sh.most_common(6)]
    out["shapes_distinct"] = len(sh)
    vk = collections.Counter(variety_key(f) for f in F)
    out["variety_bits"] = round(entropy(vk), 2)
    out["variety_cells"] = len(vk)
    out["variety_baseline_bits"] = round(baseline_variety(len(F)), 2)
    if rf:
        out["real_shape"] = shape_key(rf["len"])
        out["real_shape_freq"] = round(sh.get(out["real_shape"], 0) / len(F), 3)
        out["real_cell_freq"] = round(vk.get(variety_key(rf), 0) / len(F), 3)
    return out


# --------------------------------------------------------------- contracts

def parse_contract(text):
    if not text or text in ("Pass", "passed out"):
        return None
    m = CONTRACT.match(text)
    return (int(m[1]), "N" if m[2] == "NT" else m[2], {None: 0, "X": 1, "XX": 2}[m[3] and m[3].upper()], m[4])


def cname(c):
    if c is None:
        return "passed out"
    lv, s, d, decl = c
    return f"{lv}{'NT' if s == 'N' else s}{'x' * d} {decl}"


def our_score(con, tricks, vul, seat):
    if con is None:
        return 0
    lvl, st, dbl, decl = con
    s = br.contract_score(lvl, st, dbl, tricks, br.vulnerable(vul, decl))
    return s if (decl in "NS") == (seat in "NS") else -s


def trip_point(base, cand, vul, seat, scoring):
    """Break-even P(cand makes) against base, or None when it does not apply:
    both ours, undoubled, cand higher, and cand gains when it makes exactly."""
    if base is None or cand is None:
        return None
    ours = lambda c: (c[3] in "NS") == (seat in "NS")  # noqa: E731
    if not (ours(base) and ours(cand)) or base[2] or cand[2]:
        return None
    if br.rank(cand[0], cand[1]) <= br.rank(base[0], base[1]):
        return None
    need = cand[0] + 6
    gain_pts = our_score(cand, need, vul, seat) - our_score(base, need, vul, seat)
    if gain_pts <= 0:
        return None
    if scoring.upper() in ("MP", "BAM"):
        return {"trip": 0.5, "basis": "MP/BAM: 50%"}
    g = br.imps(gain_pts)
    loss = br.imps(our_score(base, need - 1, vul, seat) - our_score(cand, need - 1, vul, seat))
    if g + loss <= 0:
        return None
    return {"trip": loss / (g + loss), "basis": f"IMP +{g}/-{loss} (trip_points.py rule: loss / (gain + loss))"}


def score_candidates(rows, cons, q, bias):
    """rows: per deal, tricks per candidate. Gains of each against candidate 0."""
    n = len(rows)
    seat, vul = q["seat"], q["vul"]
    sc = [[our_score(cons[i], max(0, r[i] - bias), vul, seat) if cons[i] else 0 for i in range(len(cons))] for r in rows]
    out = []
    for j in range(len(cons)):
        con = cons[j]
        mk = None
        if con is not None:
            k = sum(r[j] - bias >= con[0] + 6 for r in rows)
            p = k / n
            mk = {"p": p, "se": math.sqrt(p * (1 - p) / n), "declarer_side": "ours" if (con[3] in "NS") == (seat in "NS") else "theirs"}
        g = {"makes": mk, "mean_score": sum(s[j] for s in sc) / n}
        if j:
            diff = [s[j] - s[0] for s in sc]
            im = [br.imps(x) for x in diff]
            mi = sum(im) / n
            se = math.sqrt(sum((x - mi) ** 2 for x in im) / max(1, n - 1) / n)
            mpv = [1 if x > 0 else 0.5 if x == 0 else 0 for x in diff]
            mm = sum(mpv) / n
            mse = math.sqrt(sum((x - mm) ** 2 for x in mpv) / max(1, n - 1) / n)
            g.update(imps=mi, imps_se=se, mp=mm, mp_se=mse,
                     better=sum(x > 0 for x in diff) / n, worse=sum(x < 0 for x in diff) / n)
        out.append(g)
    return out


def verdicts(cons, plain, biased, q):
    """Per candidate j > 0: the test, its figures, and the verdict."""
    out = []
    mp = q["scoring"].upper() in ("MP", "BAM")
    for j in range(1, len(cons)):
        t = trip_point(cons[0], cons[j], q["vul"], q["seat"], q["scoring"])
        if t:
            vals = [(x[j]["makes"]["p"], x[j]["makes"]["se"]) for x in (plain, biased)]
            ref = t["trip"]
            test = "P(makes) vs trip point"
        elif mp:
            vals = [(x[j]["mp"], x[j]["mp_se"]) for x in (plain, biased)]
            ref = 0.5
            test = "MP against the baseline vs 50%"
        else:
            vals = [(x[j]["imps"], x[j]["imps_se"]) for x in (plain, biased)]
            ref = 0.0
            test = "IMPs against the baseline vs 0"
        side = [1 if v > ref + 2 * se else -1 if v < ref - 2 * se else 0 for v, se in vals]
        sign = [v > ref for v, _ in vals]
        if side[0] == side[1] == 1:
            v = "clear right"
        elif side[0] == side[1] == -1:
            v = "clear wrong"
        else:
            why = "plain and biased disagree" if sign[0] != sign[1] else "within 2 SE"
            v = f"coin flip ({why})"
        out.append({"j": j, "test": test, "ref": ref, "trip": t, "plain": vals[0], "biased": vals[1], "verdict": v})
    return out


def trick_dist(rows_by_strain):
    out = {}
    for st, xs in rows_by_strain.items():
        if not xs:
            continue
        n = len(xs)
        c = collections.Counter(xs)
        out[st] = {"n": n, "mean": round(sum(xs) / n, 2), "dist": {k: round(c[k] / n, 3) for k in sorted(c)}}
    return out


# --------------------------------------------------------------- rbb runs

def rbb_version(rbb, rules):
    v = subprocess.run([rbb, "--version"], capture_output=True, text=True).stdout.strip()
    rid = None
    try:
        p = subprocess.run(["git", "-C", rules, "rev-parse", "--short", "HEAD"], capture_output=True, text=True)
        rid = p.stdout.strip() or None
    except Exception:  # noqa: BLE001
        pass
    return v, rid


def sim_batch(rbb, lines, a):
    args = [rbb, "sim", "--batch", "-c", a.card, "--referee", "dd", "--p", "none", "--threads", str(a.threads)]
    if a.rules:
        args += ["--rules", a.rules]
    p = subprocess.run(args, input="".join(json.dumps(x) + "\n" for x in lines), capture_output=True, text=True)
    if p.returncode:
        sys.exit(p.stderr[-2000:])
    out = {}
    for ln in p.stdout.splitlines():
        d = json.loads(ln)
        out[d.get("id")] = d
    return out, p.stderr


def knowledge_steps(rbb, qs, a):
    args = [rbb, "call", "--batch", "--knowledge", "-c", a.card]
    if a.rules:
        args += ["--rules", a.rules]
    lines = []
    for q in qs:
        x = {k: q[k] for k in ("id", "hand", "auction", "dealer", "vul", "scoring")}
        if a.variant == "theirs" and q.get("meanings"):
            x["meanings"] = q["meanings"]
        lines.append(json.dumps(x) + "\n")
    p = subprocess.run(args, input="".join(lines), capture_output=True, text=True)
    out = {}
    for ln in p.stdout.splitlines():
        d = json.loads(ln)
        out[d["id"]] = d.get("knowledge") or []
    return out


def real_deal_test(dealer3, script, deal, conditions):
    """Pre-deal all four real hands into the sim's script: emitted or not, and
    each condition part's value on the real deal."""
    H = hands_of(deal)
    body = [ln for ln in script.splitlines() if not ln.strip().startswith("predeal")]
    pre = []
    for s in SEATS:
        parts = H[s].split(".")
        pre.append(f"predeal {SEAT_WORD[s]} " + ", ".join(f"{x}{p}" for x, p in zip(SUITS, parts) if p))
    text = "\n".join(pre + [ln for ln in body if not re.match(r"\s*(produce|generate|action)\b", ln)])
    text += "\nproduce 1\ngenerate 3\naction printoneline\n"
    with tempfile.NamedTemporaryFile("w", suffix=".dlr", delete=False) as tf:
        tf.write(text)
        path = tf.name
    r = subprocess.run([dealer3, "-s", "1", path], capture_output=True, text=True)
    os.unlink(path)
    if r.returncode:
        emitted, err = None, r.stderr[-400:]
    else:
        emitted, err = any(ln.startswith("n ") for ln in r.stdout.splitlines()), None
    lab = [(f"t{si}_{j}", e) for si, parts in enumerate(conditions) for j, e in enumerate(parts)]
    val = rc.eval_exprs(dealer3, deal, lab)
    fails = {}
    for si, parts in enumerate(conditions):
        f = [parts[j] for j in range(len(parts)) if not val.get(f"t{si}_{j}", True)]
        if parts:
            fails[SEATS[si]] = f
    return {"emitted": emitted, "error": err, "fails": fails}


def attribution(q, steps, dealer3):
    pos = {"qid": q["id"], "source": "report", "types": [], "seat": q["seat"], "k": len(q["auction"].split()),
           "dealer": q["dealer"], "deal": q["deal"], "calls": q["auction"].split()}
    if not steps:
        return None
    return rc.analyse(pos, steps, dealer3)


# ------------------------------------------------------------- library (B)

class Library:
    TOTAL, REC = 10_485_760, 23
    LIB = [1, 2, 3, 0]           # library seat code of N E S W
    STRAINS = "NSHDC"            # the library's table order
    RANKS = "AKQJT98765432"
    ATOM = re.compile(r"^\(?(hcp|spades|hearts|diamonds|clubs)\((north|east|south|west)\) (>=|<=|==) (\d+)\)?$")
    SNAME = {"north": 0, "east": 1, "south": 2, "west": 3}
    FEAT = {"spades": 0, "hearts": 1, "diamonds": 2, "clubs": 3}
    PERMS = list(itertools.permutations(range(4)))
    ID = PERMS.index((0, 1, 2, 3))

    def __init__(self, zrd, index, dealer3):
        import numpy as np
        self.np = np
        t0 = time.time()
        self.hcp = np.load(f"{index}/hcp.npy", mmap_mode="r")
        self.lens = np.load(f"{index}/lens.npy", mmap_mode="r")
        self.hon = np.load(f"{index}/hon.npy", mmap_mode="r")
        self.raw = np.memmap(zrd, dtype=np.uint8, mode="r").reshape(-1, self.REC)
        ex = np.zeros(self.TOTAL, bool)
        for count, offset in ((10_000, 0), (100_000, 1), (100_000, 30), (100_000, 60)):
            k = np.arange(count, dtype=np.int64)
            ex[k * self.TOTAL // count + offset] = True
        ex[5_000_000:5_010_000] = True
        self.ex = ex
        self.pat = None
        self.dealer3 = dealer3
        self.load_s = time.time() - t0

    def _pat(self):
        if self.pat is None:
            np = self.np
            p = np.sort(np.asarray(self.lens), axis=2)
            self.pat = (p[..., 0].astype(np.uint16) * 14 + p[..., 1]) * 14 + p[..., 2]
        return self.pat

    def decode(self, recs):
        np = self.np
        d = np.asarray(self.raw[recs, :13])
        codes = np.empty((len(recs), 52), np.uint8)
        for j in range(4):
            codes[:, j::4] = (d >> (2 * j)) & 3
        out = []
        for row in codes:
            hs = {c: [[], [], [], []] for c in range(4)}
            for j in range(52):
                hs[row[j]][j // 13].append(self.RANKS[j % 13])
            out.append({c: ".".join("".join(x) for x in v) for c, v in hs.items()})
        return out

    def dd(self, rec, libseat, strain):
        si = self.STRAINS.index(strain)
        b = int(self.raw[rec, 13 + si * 2 + libseat // 2])
        return b & 0x0F if libseat % 2 == 0 else b >> 4

    def run_dealer(self, script, lines):
        with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False) as tf:
            tf.write("\n".join(lines) + "\n")
            dpath = tf.name
        with tempfile.NamedTemporaryFile("w", suffix=".dlr", delete=False) as tf:
            tf.write(script)
            spath = tf.name
        r = subprocess.run([self.dealer3, "--input-deals", dpath, "-p", "1000000000", "-R", "1", "-f", "printoneline",
                            spath], capture_output=True, text=True)
        os.unlink(dpath)
        os.unlink(spath)
        if r.returncode:
            raise RuntimeError(r.stderr[-500:])
        return set(" ".join(ln.split()) for ln in r.stdout.splitlines() if ln.startswith("n "))

    def views(self, hand, seat, cls):
        """Candidate views (idx array, rotation, perm index) matching our hand by class."""
        np = self.np
        p = SEATS.index(seat)
        parts = hand.split(".")
        L = [len(x) for x in parts]
        H = sum(HCPV.get(c, 0) for x in parts for c in x)
        HON = [sum(1 << "AKQJT".index(c) for c in x if c in "AKQJT") for x in parts]
        out = []
        if cls in ("a", "b"):
            for r in range(4):
                q = (p + r) % 4
                hq = self.hcp[:, q].astype(np.int16)
                m = (np.abs(hq - H) <= (0 if cls == "a" else 1)) & ~self.ex
                idx = np.nonzero(m)[0]
                lq = np.asarray(self.lens[idx, q])
                ok = (lq == np.array(L, np.uint8)).all(1)
                out.append((idx[ok], r, self.ID))
            return out
        pat = self._pat()
        ps = sorted(L)
        code = (ps[0] * 14 + ps[1]) * 14 + ps[2]
        for r in range(4):
            q = (p + r) % 4
            m = (pat[:, q] == code) & ~self.ex & (np.asarray(self.hcp[:, q]) == H)
            idx = np.nonzero(m)[0]
            lq = np.asarray(self.lens[idx, q])
            oq = np.asarray(self.hon[idx, q]) & 15
            for pi, sg in enumerate(self.PERMS):
                ok = np.ones(len(idx), bool)
                for k in range(4):
                    ok &= (lq[:, sg[k]] == L[k]) & (oq[:, sg[k]] == (HON[k] & 15))
                if ok.any():
                    out.append((idx[ok], r, pi))
        return out

    def sample(self, q, conditions, script, cls, target, need):
        """Up to `target` library deals of class `cls` passing the exact script.
        need: list of (declarer seat, strain) to read from the DD table.
        Returns (deals: [[tricks per need]], hands per seat for stats, info)."""
        np = self.np
        t0 = time.time()
        c0 = time.process_time()
        ch0 = resource.getrusage(resource.RUSAGE_CHILDREN)
        atoms = []
        for parts in conditions:
            for e in parts:
                m = self.ATOM.match(e.strip())
                if m:
                    f, sn, op, v = m.groups()
                    atoms.append((self.SNAME[sn], f, op, int(v)))
        vs = self.views(q["hand"], q["seat"], cls)
        recs, rots, prm = [], [], []
        for idx, r, pi in vs:
            sg = self.PERMS[pi]
            ok = np.ones(len(idx), bool)
            for (s, f, op, v) in atoms:
                ls = (s + r) % 4
                col = np.asarray(self.hcp[idx, ls]) if f == "hcp" else np.asarray(self.lens[idx, ls, sg[self.FEAT[f]]])
                col = col.astype(np.int16)
                ok &= (col >= v) if op == ">=" else (col <= v) if op == "<=" else (col == v)
            recs.append(idx[ok])
            rots.append(np.full(int(ok.sum()), r, np.int8))
            prm.append(np.full(int(ok.sum()), pi, np.int8))
        recs = np.concatenate(recs) if recs else np.zeros(0, np.int64)
        rots = np.concatenate(rots) if rots else np.zeros(0, np.int8)
        prm = np.concatenate(prm) if prm else np.zeros(0, np.int8)
        t_pref = time.time() - t0
        hand_views = sum(len(v[0]) for v in vs)
        body = "\n".join(ln for ln in script.splitlines()
                         if not re.match(r"\s*(predeal|produce|generate|action)\b", ln))
        dscript = body + "\naction printoneline\n"
        seed = int.from_bytes(q["id"].encode()[:8].ljust(8, b"\0"), "little") ^ 1208
        rng = np.random.default_rng(seed)
        urec, inv = np.unique(recs, return_inverse=True)
        by_rec = [[] for _ in range(len(urec))]
        for i, u in enumerate(inv):
            by_rec[u].append(i)
        order = rng.permutation(len(urec))
        kept, n_rec_ev, pos_i, passing = [], 0, 0, {}
        while pos_i < len(order) and len(kept) < target and n_rec_ev < 400_000:
            chunk = order[pos_i:pos_i + 20000]
            pos_i += len(chunk)
            vi = [i for u in chunk for i in by_rec[u]]
            hs = self.decode(recs[vi])
            lines = []
            for i, hd in zip(vi, hs):
                r, sg = int(rots[i]), self.PERMS[int(prm[i])]
                hands = []
                for s in range(4):
                    parts = hd[self.LIB[(s + r) % 4]].split(".")
                    hands.append(".".join(parts[sg[k]] for k in range(4)))
                lines.append(" ".join(f"{SEATS[s].lower()} {hands[s]}" for s in range(4)))
            got = self.run_dealer(dscript, lines)
            ok = {i: " ".join(ln.split()) in got for i, ln in zip(vi, lines)}
            line_of = dict(zip(vi, lines))
            for u in chunk:
                n_rec_ev += 1
                pv = [i for i in by_rec[u] if ok[i]]
                if pv:
                    k = pv[int(rng.integers(len(pv)))]
                    kept.append(k)
                    passing[k] = line_of[k]
                    if len(kept) >= target:
                        break
        deals, hands = [], {s: [] for s in SEATS}
        for i in kept[:target]:
            rec, r, sg = int(recs[i]), int(rots[i]), self.PERMS[int(prm[i])]
            row = []
            for decl, st in need:
                ls = (SEATS.index(decl) + r) % 4
                lst = "N" if st == "N" else SUITS[sg[SUITS.index(st)]]
                row.append(self.dd(rec, self.LIB[ls], lst))
            deals.append(row)
            ln = passing[i].split()
            for k in range(4):
                hands[SEATS[k]].append(ln[2 * k + 1])
        ch1 = resource.getrusage(resource.RUSAGE_CHILDREN)
        info = {"class": cls, "hand_views": int(hand_views), "prefiltered_views": int(len(recs)),
                "prefiltered_records": int(len(urec)), "records_evaluated": int(n_rec_ev),
                "passed": len(kept), "exhausted": n_rec_ev >= len(urec),
                "supply_est": (len(kept) * len(urec) / n_rec_ev) if n_rec_ev else 0,
                "t_prefilter_s": round(t_pref, 3), "t_total_s": round(time.time() - t0, 3),
                "cpu_s": round(time.process_time() - c0 + (ch1.ru_utime - ch0.ru_utime) + (ch1.ru_stime - ch0.ru_stime), 3)}
        return deals, hands, info


# ------------------------------------------------------------------- run

def relevant_declarer(q, cons):
    for c in cons:
        if c and (c[3] in "NS") == (q["seat"] in "NS"):
            return c[3]
    return q["seat"]


def analyse_rows(q, cons, rows):
    plain = score_candidates(rows, cons, q, 0)
    biased = score_candidates(rows, cons, q, 1)
    return {"plain": plain, "biased": biased, "verdicts": verdicts(cons, plain, biased, q)}


def cmd_run(a):
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    pfile = Path(a.positions)
    pos = json.load(open(pfile))
    if a.only:
        keep = set(a.only.split(","))
        pos = [q for q in pos if q["id"] in keep]
    rbb = ss.find_rbb(a.rbb)
    dealer3 = ss.find_dealer(None)
    version, rules_id = rbb_version(rbb, a.rules) if a.rules else (subprocess.run(
        [rbb, "--version"], capture_output=True, text=True).stdout.strip(), "compiled-in")
    # the sim runs: decisions (timed), then the same deals with the strain probes
    lines, probes = [], {}
    for q in pos:
        base = {k: q[k] for k in ("hand", "auction", "dealer", "vul", "scoring", "seat", "candidates")}
        base.update(deals=a.deals, per_deal=True)
        if q.get("knowledge_file"):
            base["knowledge"] = json.load(open(pfile.parent / q["knowledge_file"]))
        if q.get("seat_extra"):
            base["seat_extra"] = q["seat_extra"]
        if a.variant == "theirs" and q.get("meanings"):
            base.update(meanings=q["meanings"], their_explanations="calls")
        lines.append({**base, "id": q["id"]})
    t0 = time.time()
    dec, err1 = sim_batch(rbb, lines, a)
    t_dec = time.time() - t0
    plines = []
    for q, ln in zip(pos, lines):
        d = dec[q["id"]]
        if d.get("error") or d.get("empty"):
            continue
        cons = [parse_contract(c["contract"]) for c in d["candidates"]]
        decl = relevant_declarer(q, cons)
        probes[q["id"]] = decl
        pc = [{"contract": f"1{'NT' if s == 'N' else s}:{decl}"} for s in "CDHSN"]
        plines.append({**ln, "id": q["id"], "candidates": pc})
    t0 = time.time()
    prb, err2 = sim_batch(rbb, plines, a) if plines else ({}, "")
    t_prb = time.time() - t0
    steps = knowledge_steps(rbb, pos, a)
    lib = None
    if a.library:
        lib = Library(a.zrd, a.index, dealer3)
        if "R" in a.classes.split(","):
            t0 = time.time()
            lib._pat()   # the sorted-pattern column R looks up by, built once
            lib.load_s += time.time() - t0
    stamp = {"engine": version, "rules_id": rules_id, "rules": "pack checkout" if a.rules else "compiled-in", "card": a.card, "variant": a.variant,
             "referee": "dd", "p": "none", "deals_asked": a.deals, "threads": a.threads,
             "date": time.strftime("%Y-%m-%d"), "sim_batch_wall_s": round(t_dec, 2), "probe_batch_wall_s": round(t_prb, 2)}
    for q in pos:
        d = dec[q["id"]]
        rep = {"id": q["id"], "position": {k: q.get(k) for k in ("hand", "seat", "auction", "dealer", "vul", "scoring",
                                                                  "candidates", "note", "field", "actual")},
               "stamp": stamp}
        if d.get("error") or d.get("empty"):
            rep["error"] = d.get("error") or "empty sample"
            json.dump(rep, open(out / f"{q['id']}.json", "w"), indent=1)
            continue
        cons = [parse_contract(c["contract"]) for c in d["candidates"]]
        names = [c["name"] for c in d["candidates"]]
        pd = d["per_deal"]
        rows = [[r["tricks"][i] if r["tricks"][i] is not None else 0 for i in range(len(cons))] for r in pd]
        rep["stamp_position"] = {"N": len(pd), "seed": d["seed"], "acceptance": d["samples"]["acceptance"],
                                 "generated": d["samples"]["generated"], "thin": d["samples"]["thin"],
                                 "fallback": bool(d.get("fallback")), "ms": d["ms"], "threads": d["threads"]}
        rep["candidates"] = [{"name": n, "contract": cname(c)} for n, c in zip(names, cons)]
        rep["conditions"] = {SEATS[i]: c for i, c in enumerate(d["conditions"]) if c}
        rep["translation"] = d.get("translation")
        # 1. real deal
        if q.get("deal"):
            t = real_deal_test(dealer3, d["script"], q["deal"], d["conditions"])
            att = attribution(q, steps.get(q["id"]), dealer3)
            t["culprits"] = {}
            if att:
                for s, srec in att["seats"].items():
                    t["culprits"][s] = [{"call": c["call"], "at": c["at"], "caller": c["caller"], "prefix": c["prefix"],
                                         "rule": re.sub(r"^.*/rules/", "rules/", c["rule"]), "explanation": c["explanation"], "fails": c["fails"]}
                                        for c in srec["culprits"]]
            extra = [x.split("=", 1) for x in (q.get("seat_extra") or [])]
            t["given"] = {"knowledge_file": q.get("knowledge_file"), "seat_extra": {s: c for s, c in extra}}
            rep["real"] = t
        # 2. seats
        H = [hands_of(r["deal"]) for r in pd]
        real = hands_of(q["deal"]) if q.get("deal") else {}
        rep["seats"] = {s: dict(seat_report([h[s] for h in H], real.get(s)),
                                rel=rc.rel(q["seat"], s)) for s in SEATS if s != q["seat"]}
        # 3. DD
        rep["A"] = analyse_rows(q, cons, rows)
        p = prb.get(q["id"])
        decl = probes.get(q["id"])
        if p and not p.get("error"):
            byst = {s: [r["tricks"][k] for r in p["per_deal"]] for k, s in enumerate("CDHSN")}
            rep["A"]["tricks"] = {"declarer": decl, "strains": trick_dist(byst)}
            rep["A"]["probe_ms"] = p["ms"]
        if q.get("deal"):
            # the real deal's DD for each candidate, from the probes' solver: rbb dd
            rep["real_dd"] = real_dd(rbb, q, cons, out)
        # B
        if lib:
            rep["B"] = {}
            need = [(c[3], c[1]) if c else (q["seat"], "N") for c in cons] + [(decl, s) for s in "CDHSN"]
            for cls in a.classes.split(","):
                deals, hands, info = lib.sample(q, d["conditions"], d["script"], cls, a.deals, need)
                e = {"info": info}
                if len(deals) >= a.lib_min:
                    lrows = [r[:len(cons)] for r in deals]
                    e.update(analyse_rows(q, cons, lrows))
                    byst = {s: [r[len(cons) + k] for r in deals] for k, s in enumerate("CDHSN")}
                    e["tricks"] = {"declarer": decl, "strains": trick_dist(byst)}
                    e["seats_hcp"] = {s: dist_stats([feats(h)["hcp"] for h in hands[s]]) for s in SEATS if s != q["seat"]}
                    e["seats_variety"] = {s: round(entropy(collections.Counter(variety_key(feats(h)) for h in hands[s])), 2)
                                          for s in SEATS if s != q["seat"]}
                rep["B"][cls] = e
            rep["B_load_s"] = round(lib.load_s, 2)
        json.dump(rep, open(out / f"{q['id']}.json", "w"), indent=1)
        open(out / f"{q['id']}.md", "w").write(render(rep))
        print(q["id"], "done", file=sys.stderr)
    open(out / "summary.md", "w").write(summary(out))


def real_dd(rbb, q, cons, out):
    with tempfile.NamedTemporaryFile("w", suffix=".pbn", delete=False) as tf:
        tf.write(f'[Board "1"]\n[Dealer "{q["dealer"]}"]\n[Vulnerable "{q["vul"]}"]\n[Deal "{q["deal"]}"]\n\n')
        path = tf.name
    p = subprocess.run([rbb, "dd", path], capture_output=True, text=True)
    os.unlink(path)
    try:
        d = json.loads(p.stdout.splitlines()[0])
    except Exception:  # noqa: BLE001
        return None
    t = d["tricks"]
    res = []
    for c in cons:
        if c is None:
            res.append(None)
            continue
        tr = t[c[3]]["CDHSN".index(c[1])]
        res.append({"contract": cname(c), "tricks": tr, "makes": tr >= c[0] + 6})
    return {"candidates": res, "par": d.get("par")}


# ---------------------------------------------------------------- render

def pct(x):
    return "" if x is None else f"{100 * x:.0f}%"


def fmt_val(test, v, se):
    if test.startswith("IMPs"):
        return f"{v:+.2f} ± {se:.2f}"
    return f"{100 * v:.1f}% ± {100 * se:.1f}"


def render(r):
    q, st, sp = r["position"], r["stamp"], r["stamp_position"]
    L = [f"# Sim report: {r['id']}", ""]
    L.append(f"Seat **{q['seat']}** holds `{q['hand']}`; auction `{q['auction']}` "
             f"(dealer {q['dealer']}, vul {q['vul']}, {q['scoring']}).")
    if q.get("note"):
        L.append(f"Note: {q['note']}")
    if q.get("actual"):
        L.append(f"Actual contract at the table: {q['actual']}; field: {q.get('field')}.")
    L += ["", f"Stamp: engine `{st['engine']}`, rules `{st['rules_id']}`, card {st['card']}, variant `{st['variant']}`, "
          f"referee DD, p none, **N = {sp['N']}** (asked {st['deals_asked']}), seed {sp['seed']}, acceptance "
          f"{100 * sp['acceptance']:.3f}%{' (thin)' if sp['thin'] else ''}{', FELL BACK to ranges' if sp['fallback'] else ''}; "
          f"sim ms: deal {sp['ms']['deal']:.0f}, solve {sp['ms']['solve']:.0f}, total {sp['ms']['total']:.0f} "
          f"({sp['threads']} threads); {st['date']}.", ""]
    # 1
    L.append("## 1. The real deal as a test case")
    rl = r.get("real")
    if not rl:
        L.append("No real deal given.")
    else:
        em = rl["emitted"]
        L.append(f"Pre-dealt into the sim's script: **{'emitted' if em else 'NOT emitted' if em is False else 'error: ' + str(rl['error'])}**.")
        for s, f in rl["fails"].items():
            if not f:
                continue
            L.append(f"- {s} ({rc.rel(q['seat'], s)}) fails: " + "; ".join(f"`{x}`" for x in f[:6]))
            for c in rl["culprits"].get(s, []):
                fs = "; ".join(f"{x['kind']} {x.get('bound', '')}/{x.get('actual', '')}" if "bound" in x else f"`{x['text']}`"
                               for x in c["fails"])
                L.append(f"  - excluded at call {c['at'] + 1} `{c['call']}` by {c['caller']} ({c['rule']}: "
                         f"{c['explanation']}): {fs}")
            g = rl["given"]["seat_extra"].get(s)
            if g:
                L.append(f"  - this seat is also conditioned explicitly: `{g}`")
            if not rl["culprits"].get(s) and not g:
                L.append("  - no call of the auction is the culprit (given knowledge)")
        if r.get("real_dd"):
            L.append("")
            L.append("Real deal at DD: " + "; ".join(
                f"{x['contract']} {x['tricks']} tricks ({'makes' if x['makes'] else 'fails'})"
                for x in r["real_dd"]["candidates"] if x) + f"; par {r['real_dd'].get('par')}.")
    # 2
    L += ["", "## 2. The hidden seats", "",
          "HCP, `points`, `controls`, `losers` are the engine's definitions (eval.rs terms), recomputed on the samples. "
          "Variety: entropy in bits of (shape S-H-D-C × HCP band of 3); an unconditioned hand has the baseline. "
          "`real` gives the real hand's value and mid-rank percentile in the sample.", ""]
    L.append("| seat | variety (bits / baseline) | HCP mean ± sd [5-95%] | real | points [5-95%] | controls | losers | S / H / D / C mean [5-95%] | top shapes | real shape freq |")
    L.append("|---|---|---|---|---|---|---|---|---|---|")
    for s, x in r["seats"].items():
        h = x["hcp"]
        rr = f"{h['real']} ({h['real_pct']:.0f}th{'' if h['real_in_90'] else ', outside 90%'})" if "real" in h else ""
        def d(k):
            y = x[k]
            return f"{y['mean']:.1f} [{y['p5']:.0f}-{y['p95']:.0f}]" + (f" real {y['real']}" if "real" in y else "")
        lens = " / ".join(f"{y['mean']:.1f} [{y['p5']:.0f}-{y['p95']:.0f}]" + (f" r{y['real']}" if "real" in y else "")
                          for y in x["len"].values())
        top = ", ".join(f"{k} {100 * v:.0f}%" for k, v in x["shapes_top"][:4])
        L.append(f"| {s} {x['rel']} | {x['variety_bits']:.2f} / {x['variety_baseline_bits']:.2f} | {h['mean']:.1f} ± {h['sd']:.1f} "
                 f"[{h['p5']:.0f}-{h['p95']:.0f}] | {rr} | {d('points')} | {d('controls')} | {d('losers')} | {lens} | {top} | "
                 f"{x.get('real_shape', '')} {pct(x.get('real_shape_freq'))} |")
    # 3
    L += ["", "## 3. Double dummy (A: dealt and solved)", ""]
    A = r["A"]
    if A.get("tricks"):
        T = A["tricks"]
        L.append(f"Tricks for declarer {T['declarer']} (share of deals):")
        L.append("")
        L.append("| strain | mean | <=4 | " + " | ".join(str(k) for k in range(5, 14)) + " |")
        L.append("|---|---:|---:|" + "---:|" * 9)
        for s, y in T["strains"].items():
            dd = {int(k): v for k, v in y["dist"].items()}
            low = sum(v for k, v in dd.items() if k <= 4)
            L.append(f"| {'NT' if s == 'N' else s} | {y['mean']:.2f} | {pct(low) if low else ''} | " + " | ".join(
                pct(dd.get(k)) for k in range(5, 14)) + " |")
        L.append("")
    L += table_dd(r, A, "A")
    for cls, e in (r.get("B") or {}).items():
        i = e["info"]
        L += ["", f"### B, library class {cls}: {i['passed']} deals (supply est. {i['supply_est']:.0f}; "
              f"{i['prefiltered_views']} views prefiltered of {i['hand_views']} matching our hand; "
              f"{i['t_total_s']:.1f} s wall, {i['cpu_s']:.1f} s CPU)", ""]
        if "verdicts" in e:
            L += table_dd(r, e, cls)
    return "\n".join(L) + "\n"


def table_dd(r, A, label):
    L = ["| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |",
         "|---|---|---:|---:|---:|---:|---|---:|---|"]
    vd = {v["j"]: v for v in A["verdicts"]}
    for j, c in enumerate(r["candidates"]):
        p, b = A["plain"][j], A["biased"][j]
        mk = lambda x: "" if not x["makes"] else f"{100 * x['makes']['p']:.0f}% ± {100 * x['makes']['se']:.0f}" + (  # noqa: E731
            "" if x["makes"]["declarer_side"] == "ours" else " (theirs)")
        if j == 0:
            L.append(f"| {c['name']} (base) | {c['contract']} | {mk(p)} | {mk(b)} | | | | | |")
            continue
        v = vd[j]
        ref = f"{100 * v['ref']:.1f}%" if not v["test"].startswith("IMPs") else "0"
        L.append(f"| {c['name']} | {c['contract']} | {mk(p)} | {mk(b)} | {p['imps']:+.2f} ± {p['imps_se']:.2f} / "
                 f"{b['imps']:+.2f} ± {b['imps_se']:.2f} | {100 * p['mp']:.0f}% / {100 * b['mp']:.0f}% | {v['test']}"
                 f"{' (' + v['trip']['basis'] + ')' if v['trip'] else ''} | {ref} | **{v['verdict']}** |")
    return L


def summary(out):
    out = Path(out)
    reps = [json.load(open(p)) for p in sorted(out.glob("*.json"))]
    L = ["# Sim reports: summary", ""]
    if reps:
        st = reps[0]["stamp"]
        L.append(f"Engine `{st['engine']}`, rules `{st['rules_id']}`, card {st['card']}, variant `{st['variant']}`, DD, p none, "
                 f"N asked {st['deals_asked']}, {st['date']}.")
    L += ["", "| pos | real deal | excluded by | variety LHO / partner / RHO (bits; baseline) | candidate | P(makes) plain / biased (A) | ref | verdict A | verdict B (b) | P(makes) B (b) | B deals a / b / R |",
          "|---|---|---|---|---|---|---:|---|---|---|---|"]
    for r in reps:
        if r.get("error"):
            L.append(f"| {r['id']} | | | | | {r['error']} | | | | | |")
            continue
        q = r["position"]
        rl = r.get("real") or {}
        fit = "" if not rl else ("fits" if rl.get("emitted") else "excluded")
        cul = []
        for s, f in (rl.get("fails") or {}).items():
            if not f:
                continue
            cs = rl["culprits"].get(s) or []
            if cs:
                c = cs[0]
                what = c["fails"][0]
                w = f"{what['kind']} {what.get('bound')}/{what.get('actual')}" if "bound" in what else what["text"][:60]
                cul.append(f"{s}: {c['call']} ({c['rule'].split('/')[-1]}) {w}")
            elif rl["given"]["seat_extra"].get(s):
                cul.append(f"{s}: given condition")
            else:
                cul.append(f"{s}: {f[0][:50]}")
        seats = r["seats"]
        byrel = {x["rel"]: x for x in seats.values()}
        var = " / ".join(f"{byrel[k]['variety_bits']:.1f}" for k in ("LHO", "partner", "RHO")) + \
            f" ({next(iter(seats.values()))['variety_baseline_bits']:.1f})"
        B = r.get("B") or {}
        nb = " / ".join(str(B[c]["info"]["passed"]) if c in B else "-" for c in ("a", "b", "R"))
        for v in r["A"]["verdicts"]:
            j = v["j"]
            c = r["candidates"][j]
            pm, bm = r["A"]["plain"][j]["makes"], r["A"]["biased"][j]["makes"]
            mk = "" if not pm else f"{100 * pm['p']:.0f} / {100 * bm['p']:.0f}% ± {100 * max(pm['se'], bm['se']):.0f}"
            if v["test"].startswith("P(makes)"):
                ref = f"trip {100 * v['ref']:.1f}%"
            elif v["test"].startswith("MP"):
                ref = f"MP {100 * v['plain'][0]:.0f}/{100 * v['biased'][0]:.0f}% vs 50%"
            else:
                ref = f"IMPs {v['plain'][0]:+.1f}/{v['biased'][0]:+.1f} vs 0"
            vb, mb = "", ""
            if "b" in B and "verdicts" in B["b"]:
                vb = B["b"]["verdicts"][j - 1]["verdict"]
                x, y = B["b"]["plain"][j]["makes"], B["b"]["biased"][j]["makes"]
                mb = "" if not x else f"{100 * x['p']:.0f} / {100 * y['p']:.0f}%"
            L.append(f"| {r['id']} | {fit} | {'; '.join(cul)[:160]} | {var} | {c['name']} ({c['contract']}) vs {r['candidates'][0]['name']} | {mk} | {ref} | {v['verdict']} | {vb} | {mb} | {nb} |")
    L += ["", "## A (dealt and solved) against B (library, no solve)", "",
          "P(makes) of each non-baseline candidate (ours unless marked), plain / biased; B per class with its deal count; "
          "`=` the verdict agrees with A's, `≠` it differs; `-` under 20 deals. Times: A is the sim's deal + solve "
          "(ms, at the threads shown, decision candidates only); B is the class lookup on this Mac's numpy scan "
          "(prefilter over the whole index plus the exact dealer3 pass; wall / CPU s), no solve.", "",
          "| pos | candidate | A: P(makes) | A verdict | B a | B b | B R | A ms deal / solve (thr) | B a / b / R wall s (CPU s) |",
          "|---|---|---|---|---|---|---|---|---|"]
    for r in reps:
        if r.get("error"):
            continue
        sp = r["stamp_position"]
        B = r.get("B") or {}
        tms = f"{sp['ms']['deal']:.0f} / {sp['ms']['solve']:.0f} ({sp['threads']})"
        tb = " / ".join(f"{B[c]['info']['t_total_s']:.1f}" if c in B else "-" for c in ("a", "b", "R")) + " (" + \
            " / ".join(f"{B[c]['info']['cpu_s']:.1f}" if c in B else "-" for c in ("a", "b", "R")) + ")"
        for v in r["A"]["verdicts"]:
            j = v["j"]

            def mk(e):
                x, y = e["plain"][j]["makes"], e["biased"][j]["makes"]
                if not x:
                    return f"MP {100 * e['plain'][j]['mp']:.0f}/{100 * e['biased'][j]['mp']:.0f}%" if v["test"].startswith("MP") else \
                        f"IMPs {e['plain'][j]['imps']:+.1f}/{e['biased'][j]['imps']:+.1f}"
                return f"{100 * x['p']:.0f} / {100 * y['p']:.0f}%" + ("" if x["declarer_side"] == "ours" else " (theirs)")
            cells = []
            for c in ("a", "b", "R"):
                e = B.get(c)
                if not e or "verdicts" not in e:
                    cells.append(f"- ({e['info']['passed'] if e else 0})")
                    continue
                vb = e["verdicts"][j - 1]["verdict"]
                same = vb.split(" (")[0] == v["verdict"].split(" (")[0]
                cells.append(f"{mk(e)} n={e['info']['passed']} {'=' if same else '≠ ' + vb.split(' (')[0]}")
            L.append(f"| {r['id']} | {r['candidates'][j]['name']} | {mk(r['A'])} | {v['verdict'].split(' (')[0]} | "
                     + " | ".join(cells) + f" | {tms} | {tb} |")
    return "\n".join(L) + "\n"


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run")
    r.add_argument("positions")
    r.add_argument("--out", required=True)
    r.add_argument("--rbb")
    r.add_argument("--rules")
    r.add_argument("--card", default="21GF-GIB")
    r.add_argument("--deals", type=int, default=500)
    r.add_argument("--threads", type=int, default=int(os.environ.get("RBB_CPUS", "6")))
    r.add_argument("--variant", choices=("base", "theirs"), default="base")
    r.add_argument("--library", action="store_true")
    r.add_argument("--zrd", default=str(ZRD))
    r.add_argument("--index", default=str(INDEX))
    r.add_argument("--classes", default="a,b,R")
    r.add_argument("--lib-min", type=int, default=20, help="fewest library deals to score a class")
    r.add_argument("--only")
    s = sub.add_parser("summary")
    s.add_argument("out")
    a = ap.parse_args()
    if a.cmd == "run":
        cmd_run(a)
    else:
        for p in Path(a.out).glob("*.json"):   # re-render the reports from their JSON
            r = json.load(open(p))
            for cs in ((r.get("real") or {}).get("culprits") or {}).values():
                for c in cs:
                    c["rule"] = re.sub(r"^.*/rules/", "rules/", c["rule"])
            json.dump(r, open(p, "w"), indent=1)
            if not r.get("error"):
                open(p.with_suffix(".md"), "w").write(render(r))
        open(Path(a.out) / "summary.md", "w").write(summary(a.out))


if __name__ == "__main__":
    main()
