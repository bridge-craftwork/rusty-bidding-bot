#!/usr/bin/env python3
"""Gaps and competition losses on a Constructed Competition corpus
(cc_corpus.py; any PBN of deals works, its par decides the level).

    cc_gaps.py CORPUS.pbn --out DIR [--rbb target/release/rbb] [--threshold 1]
                [--ns-card 21GF-DEFAULT] [--ew-card 21GF-DEFAULT]
                [--reference bba,brill] [--sample 12] [--workers 1]

Two arms on the same deals, N/S's result at double dummy:

- **Arm C (competition)**: Rusty against Rusty, bid again with today's
  binary (`rbb bid-pbn --json`).
- **Arm P (no competition)**: Rusty N/S, E/W always pass. Driven here with
  `rbb call --batch` (N/S answer, E/W pass); no engine change.

Each arm's final contract is scored for N/S at DD: the score, IMPs against
par, and the **contract error** yardstick (errors_p.py, p-weighted by the
fitted doubling model, CLAUDE.md "Judging a change"; IMPs against par
beside it when the model is missing).

**Gaps** are tier_gap_scan.py's definitions (its code is imported), asked of
every N/S call of arm C: no rule at all in a live auction (a bid has been
made), or a catch-all pass (or no rule) while a tier primitive says act
(`we.compete` act or double, `we.game` try or bid, `we.worth_*` yes, ask
or try), unless our side already holds the tier's contract. A board is
**(a) gap** when arm C has a gap at an N/S call; **(b) no-gap-worse** when
it has none yet arm C's N/S score is worse than arm P's by at least
`--threshold` IMPs (competition hurt us with no rule missing: a call
taken from a rule, a wrong reading, too high or too low); **(c) same or
better** otherwise. Reported per level (part, game, slam: the corpus's
`[Level]` tag, else from par).

**Same contract, doubled** (a fifth class, Rick 2027-01-01): both arms reach
the same contract (level, strain, declarer) and differ only in the double or
redouble at the end (E/W doubled a contract arm P left undoubled). Not a
gap: the board leaves gap and no-gap-worse, its gap positions stay listed in
its section but are left out of the gap table's totals, and the report says
so. A board with only unconfirmed gap positions is still class gap (the
report counts them).

**--rules PATH [--rules-at REF]**: passed to every rbb call that reads rules
(`bid-pbn`, `call --batch`, and the gap scan's); printed in the header. The gap
answers cache is named by the rules, so reruns on other rules do not reuse it.

**--reference bba,brill** (off by default): for the gap and no-gap-worse
boards, the auction is forced up to and including arm C's first E/W
non-pass call, then the reference robot bids the rest for **all four
seats** (its own system for both sides: the continuation is what that
robot would do from the same spot). The report gives the first N/S call
where it differs from Rusty's arm C, its final contract and its DD result
and IMPs against par, next to arms C and P. BBA runs through `bba-cli`
(match.py's Bba); Brill only through the local container
(http://localhost:5200, `scripts/brill-local.sh`; never the public
service); answers are cached in `.rbb-cache/cc-corpus/ref-cache.jsonl`.

**Per board** (every board): the double-dummy table (tricks by declarer
and strain) and par, from the corpus PBN's deal via `rbb dd`.

**Featured boards only** (the sample boards the page shows, never the whole
corpus; `--no-survey` skips): `two_hand_survey.py`'s make % over 1000
random layouts of the other 26 cards at DD (it ignores the E/W bidding:
the E/W layouts are not restricted to their calls), and the trick counter
with both N/S hands known (`rbb tricks count`, DD and SD modes, strains
with an 8-card fit and NT): P(10+), P(11+), P(12+), P(13).

**P lucky** (a fourth class): arm P scored better than arm C, but the
survey's make % for arm P's contract is below the IMP break-even for its
level: game 37% not vulnerable, 45% vulnerable, small slam 50%, grand
slam 57%. Those boards are not gaps C failed to meet (P gambled and
won), so they leave the gap and no-gap-worse counts and get a section of
their own. The verdict needs the survey, so it is known only for the boards
surveyed: the sample is filled in order of IMPs lost, surveying as it
goes, and a class's unsurveyed boards stay in it.

Outputs in `--out`: `report.md`, `report.html` (self-contained: the four
hands, both auctions with each call's rule, the results, a link into the
auction explorer for each arm), `boards.json` (every board), `gaps.json`,
`boards/bd<N>-<arm>.json` (rusty-board/1 files that `board_json.py --run`
replays). Run it under `./cpu-gate.sh -c N`; children run one at a time.
"""
import argparse
import hashlib
import collections
import html
import json
import os
import re
import subprocess
import sys
import tempfile
import time
from urllib.parse import urlencode

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import brill_report as br  # noqa: E402
import errors_p as ep  # noqa: E402
import tier_gap_scan as tg  # noqa: E402
import cc_corpus  # noqa: E402
import two_hand_survey as ths  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(HERE))
EXPLORER = "https://bridge-craftwork.com/rusty-bidding-bot/explorer.html"
SEATS = "NESW"
DD_STRAINS = "CDHSN"
BID = re.compile(r"[1-7](NT|N|[CDHS])")


def main_cache():
    """.rbb-cache of the main checkout (a worktree's own is empty): the
    reference answers and the DD cache live there."""
    try:
        cd = subprocess.run(["git", "rev-parse", "--path-format=absolute", "--git-common-dir"], cwd=ROOT,
                            capture_output=True, text=True).stdout.strip()
        if cd.endswith("/.git"):
            return os.path.join(os.path.dirname(cd), ".rbb-cache")
    except OSError:
        pass
    return os.path.join(ROOT, ".rbb-cache")


# ── auctions and results ─────────────────────────────────────────────────

def tgc(c):
    """A call in tier_gap_scan's spelling (P for Pass)."""
    return "P" if c == "Pass" else c


def complete(calls):
    if len(calls) >= 4 and calls[-3:] == ["Pass"] * 3 and any(BID.fullmatch(c) for c in calls):
        return True
    return len(calls) >= 4 and all(c == "Pass" for c in calls)


def final_contract(calls, dealer):
    """(level, strain C/D/H/S/N, doubled 0-2, declarer) or None."""
    last = None
    for i, c in enumerate(calls):
        if BID.fullmatch(c):
            last = i
    if last is None:
        return None
    dbl = 0
    for c in calls[last + 1:]:
        dbl = 1 if c == "X" else 2 if c == "XX" else dbl
    c = calls[last]
    st = "N" if c[1] == "N" else c[1]
    s0 = SEATS.index(dealer)
    side = (s0 + last) % 2
    for i, d in enumerate(calls[: last + 1]):
        if BID.fullmatch(d) and ("N" if d[1] == "N" else d[1]) == st and (s0 + i) % 2 == side:
            return int(c[0]), st, dbl, SEATS[(s0 + i) % 4]


def contract_text(ct):
    if ct is None:
        return "Pass out"
    lv, st, dbl, d = ct
    return f"{lv}{'NT' if st == 'N' else st}{'X' * dbl} {d}"


def evaluate(calls, b):
    """N/S's result of an auction on board `b`: contract, tricks, NS score,
    IMPs against par, the p-weighted and the plain contract error of N/S."""
    ct = final_contract(calls, b["dealer"])
    tr = b["dd"]
    t = tr[ct[3]][DD_STRAINS.index(ct[1])] if ct else 0
    score = br.ns_score(ct, t, b["vul"])
    pr = ep.par_rank_of(b["par"], b["par_ns"], b["vul"])
    ctx = {"deal": b["deal"], "dealer": b["dealer"], "calls": calls}
    ePlain = ep.errors(ct, t, b["vul"], b["par_ns"], pr)
    try:
        eP = ep.errors(ct, t, b["vul"], b["par_ns"], pr, ctx, pmode=True)
    except Exception:  # noqa: BLE001 - a feature the model cannot read: the band table
        eP = ep.errors(ct, t, b["vul"], b["par_ns"], pr, None, pmode=True)
    return {"contract": contract_text(ct), "ct": ct, "tricks": t, "score": score,
            "imps_par": br.imps(score - b["par_ns"]),
            "err_p": eP["contract"][0], "err": ePlain["contract"][0]}


# ── running the engine ───────────────────────────────────────────────────

RULES_ARGS = []      # ["--rules", PATH, "--rules-at", REF], set by main(); passed to every rules-reading rbb call


def run(cmd, inp=None):
    r = subprocess.run(cmd, input=inp, capture_output=True, text=True)
    if r.returncode:
        sys.exit(f"cc_gaps: {' '.join(cmd[:3])} failed ({r.returncode}): {r.stderr.strip()[-300:]}")
    return r.stdout


def load_boards(path, rbb):
    boards = tg.parse_pbn(path)
    dd = {}
    for line in run([rbb, "dd", path, "--dd-cache", os.path.join(main_cache(), "dd.jsonl")]).splitlines():
        try:
            j = json.loads(line)
        except ValueError:
            continue
        t = j["tricks"]
        dd[j["deal"]] = ({"N": t["N"], "E": t["E"], "S": t["S"], "W": t["W"]} if isinstance(t, dict)
                         else dict(zip("NESW", t)), j)
    out = []
    for b in boards:
        tr, j = dd[b["Deal"]]
        vul = {"NS": "NS", "EW": "EW", "All": "All", "Both": "All", "None": "None"}.get(b.get("Vulnerable"), "None")
        level = b.get("Level") or cc_corpus.par_class(j.get("par")) or "other"
        out.append({"board": int(b["Board"]), "deal": b["Deal"], "dealer": b["Dealer"], "vul": vul,
                    "scoring": b.get("Scoring", "IMP"), "dd": tr, "par": j.get("par") or "",
                    "par_ns": j["par_ns"], "level": level, "hands": tg.seat_hands(b["Deal"])})
    return out


def arm_c(rbb, path, boards, ns_card, ew_card, scoring):
    by = {}
    for line in run([rbb, "bid-pbn", "-i", path, "-o", "-", "--ns-card", ns_card, "--ew-card", ew_card,
                     "--scoring", scoring, "--json"] + RULES_ARGS).splitlines():
        if line.startswith("{"):
            j = json.loads(line)
            by[int(j["board"])] = j
    for b in boards:
        j = by[b["board"]]
        b["C"] = {"calls": [c["call"] for c in j["calls"]],
                  "rules": [[c["rule"], c.get("meaning")] for c in j["calls"]]}


def imp_phrase(loss):
    """Headline wording (Rick, 2027-01-01): loss is the IMPs C lost to P,
    negative when C did better."""
    if loss > 0:
        return f"C lost {loss} IMPs to P"
    if loss < 0:
        return f"C gained {-loss} IMPs on P"
    return "C and P tied"


def arm_p(rbb, boards, card, scoring):
    """Rusty N/S, E/W pass: one `call --batch` a round for every open board."""
    for b in boards:
        b["P"] = {"calls": [], "rules": []}
    for _ in range(60):
        live = [b for b in boards if not complete(b["P"]["calls"])]
        if not live:
            break
        ask, ids = [], []
        for b in live:
            n = len(b["P"]["calls"])
            seat = SEATS[(SEATS.index(b["dealer"]) + n) % 4]
            if seat in "EW":
                b["P"]["calls"].append("Pass")
                b["P"]["rules"].append([None, "E/W pass"])
                continue
            ask.append({"id": b["board"], "hand": b["hands"][seat],
                        "auction": " ".join(tgc(c) for c in b["P"]["calls"]),
                        "dealer": b["dealer"], "vul": b["vul"], "scoring": scoring})
            ids.append(b)
        if not ask:
            continue
        out = run([rbb, "call", "--batch", "-c", card] + RULES_ARGS, "\n".join(json.dumps(x) for x in ask) + "\n")
        ans = {}
        for line in out.splitlines():
            r = json.loads(line)
            ans[r["id"]] = r
        for b in ids:
            r = ans.get(b["board"])
            if not r or "error" in r:
                sys.exit(f"cc_gaps: arm P board {b['board']}: {r}")
            c = tg.call_text(r["call"])
            b["P"]["calls"].append("Pass" if c == "P" else c)
            rl = r.get("rule")
            if isinstance(rl, dict):
                rl = f"{rl.get('file')}:{rl.get('line')}"
            b["P"]["rules"].append([rl, r.get("explanation") if isinstance(r.get("explanation"), str) else None])


# ── gaps ────────────────────────────────────────────────────────────────

def find_gaps(rbb, boards, card_ns, card_ew, scoring, workers, cache):
    positions = []
    for b in boards:
        dd = [b["dd"][k] for k in "NESW"]
        calls = [tgc(c) for c in b["C"]["calls"]]
        positions += tg.board_positions(
            str(b["board"]), calls, b["dealer"], b["vul"], scoring, b["deal"],
            {"N": card_ns, "S": card_ns, "E": card_ew, "W": card_ew}, {"N", "S"}, "cc", dd)
    tg.ask(rbb, positions, workers, RULES_ARGS, cache)
    gaps = collections.defaultdict(list)
    for p in positions:
        a = p.get("answer")
        if not a or not tg.catch_all(a):
            continue
        live = any(c != "P" for c in p["calls"])
        act = tg.tier_of(a["tiers"] or {})
        kind = None
        if a.get("rule") is None and live:
            kind, why = "no rule", "no rule applies in a live auction"
        elif act and not tg.already_there(act[0], p["all_calls"], p["dealer"], p["i"]):
            kind, why = act[0], act[1]
        if not kind:
            continue
        conf = tg.confirmed(kind, p["side"], p["all_calls"], p["dealer"], p["dd"]) if kind != "no rule" else None
        gaps[int(p["board"])].append({
            "i": p["i"], "seat": p["seat"], "kind": kind, "why": why, "contested": p["contested"],
            "auction": " ".join(tg.strip_passes(p["calls"])) or "(opening seat)",
            "chosen": a.get("explanation") or "no rule", "confirmed": conf})
    return gaps


# ── reference robots ────────────────────────────────────────────────────

def rcall(c):
    return re.sub(r"^([1-7])NT$", r"\1N", c)


def ref_robots(names, workers):
    sys.path.insert(0, HERE)
    import match
    out = {}
    for n in names:
        if n == "bba":
            import stock_cards
            r = match.Bba({"card": stock_cards.card_file("21GF-DEFAULT", ("bbsa",))}, None)
        elif n == "brill":
            r = match.Brill({"url": "local"}, None)
            if r.public:
                sys.exit("cc_gaps: Brill is only ever the local container")
            try:
                match.brill_local.require_up(r.url)
            except SystemExit:
                print("cc_gaps: local Brill is not up (scripts/brill-local.sh start); skipping Brill", file=sys.stderr)
                continue
            except Exception as e:  # noqa: BLE001
                print(f"cc_gaps: local Brill unavailable ({e}); skipping Brill", file=sys.stderr)
                continue
        else:
            sys.exit(f"cc_gaps: unknown reference robot {n!r}")
        logd = os.path.join(main_cache(), "cc-corpus", "ref-tmp")
        os.makedirs(logd, exist_ok=True)
        r.start(workers, logd)
        out[n] = r
    return out


def reference(robots, boards, cache_path, scoring):
    cache = {}
    if os.path.exists(cache_path):
        for line in open(cache_path):
            k, v = json.loads(line)
            cache[k] = v
    f = open(cache_path, "a")
    for b in boards:
        if not b.get("ref_wanted"):
            continue
        cc = b["C"]["calls"]
        s0 = SEATS.index(b["dealer"])
        k0 = next((i for i, c in enumerate(cc) if c != "Pass" and SEATS[(s0 + i) % 4] in "EW"), None)
        if k0 is None:
            continue
        b["ref"] = {}
        for name, robot in robots.items():
            calls = [rcall(c) for c in cc[: k0 + 1]]
            err = None
            while not complete([c.replace("1N", "1NT") for c in calls]) and len(calls) < 60:
                seat = SEATS[(s0 + len(calls)) % 4]
                key = json.dumps([name, b["deal"], b["dealer"], b["vul"], scoring, calls])
                if key in cache:
                    r = cache[key]
                else:
                    r = robot.call({"hand": b["hands"][seat], "deal": b["deal"], "calls": list(calls),
                                    "dealer": b["dealer"], "vul": b["vul"], "scoring": scoring})
                    if "error" not in r:
                        r = {"call": r["call"], "explanation": r.get("explanation")}
                        cache[key] = r
                        f.write(json.dumps([key, r]) + "\n")
                        f.flush()
                if "error" in r:
                    err = r["error"]
                    break
                calls.append(r["call"])
            if err:
                b["ref"][name] = {"error": err}
                continue
            full = [c.replace("1N", "1NT") if re.fullmatch(r"[1-7]N", c) else c for c in calls]
            res = evaluate(full, b)
            res["calls"] = full
            res["from"] = k0 + 1
            res["first_diff_ns"] = next((i for i in range(k0 + 1, min(len(full), len(cc)))
                                         if full[i] != cc[i] and SEATS[(s0 + i) % 4] in "NS"), None)
            res["first_diff"] = next((i for i in range(k0 + 1, min(len(full), len(cc))) if full[i] != cc[i]), None)
            b["ref"][name] = res
    f.close()


# ── classification ──────────────────────────────────────────────────────

def same_contract_doubled(ct_c, ct_p):
    """Both arms reach the same contract (level, strain, declarer) and differ
    only in the double or redouble at the end (Rick, 2027-01-01)."""
    return bool(ct_c and ct_p and ct_c[:2] == ct_p[:2] and ct_c[3] == ct_p[3] and ct_c[2] != ct_p[2])


def classify(boards, gaps, threshold):
    for b in boards:
        c, p = b["C"], b["P"]
        c.update(evaluate(c["calls"], b))
        p.update(evaluate(p["calls"], b))
        b["gaps"] = gaps.get(b["board"], [])
        b["loss"] = br.imps(p["score"] - c["score"])            # IMPs C lost to P (N/S view)
        b["same_doubled"] = same_contract_doubled(c["ct"], p["ct"])
        b["cls"] = ("same-doubled" if b["same_doubled"] else "gap" if b["gaps"] else "nogap-worse" if b["loss"] >= threshold else "same-or-better")
        s0 = SEATS.index(b["dealer"])
        n = min(len(c["calls"]), len(p["calls"]))
        b["first_ew"] = next(({"i": i, "call": c["calls"][i], "seat": SEATS[(s0 + i) % 4]}
                              for i in range(len(c["calls"]))
                              if c["calls"][i] != "Pass" and SEATS[(s0 + i) % 4] in "EW"), None)
        d = next((i for i in range(n) if c["calls"][i] != p["calls"][i]), None)
        b["diverge"] = None if d is None else {"i": d, "seat": SEATS[(s0 + d) % 4], "C": c["calls"][d], "P": p["calls"][d]}
        dn = next((i for i in range(n) if c["calls"][i] != p["calls"][i] and SEATS[(s0 + i) % 4] in "NS"), None)
        b["diverge_ns"] = None if dn is None else {"i": dn, "seat": SEATS[(s0 + dn) % 4], "C": c["calls"][dn], "P": p["calls"][dn]}
        b["ref_wanted"] = b["cls"] in ("gap", "nogap-worse") or b["C"]["contract"] != b["P"]["contract"] and b.get("ref_differ")


# ── featured boards: survey, counter, P lucky ────────────────────────────

def breakeven(level, st, declarer, vul):
    """IMP break-even make % of a contract (None: no test, a part score)."""
    if level == 7:
        return 57.0
    if level == 6:
        return 50.0
    if level >= ths.game_level(ths.STRAINS.index(st)):
        vulnerable = vul == "All" or (vul == "NS" and declarer in "NS") or (vul == "EW" and declarer in "EW")
        return 45.0 if vulnerable else 37.0
    return None


def fit_strains(b):
    """Strains where N/S hold 8+ cards, and NT (the strains that matter)."""
    n, s_ = b["hands"]["N"].split("."), b["hands"]["S"].split(".")
    out = [st for i, st in enumerate("SHDC") if len(n[i]) + len(s_[i]) >= 8]
    return out + ["N"]


def counter(rbb, b):
    """`rbb tricks count` both N/S hands known, DD and SD: strain -> mode ->
    {"p": P(exactly k), "ge": {10..13: P(k or more)}}."""
    out = {}
    for mode in ("dd", "sd"):
        r = run([rbb, "tricks", "count", b["hands"]["N"], b["hands"]["S"], "--mode", mode, "--json"])
        for line in r.splitlines():
            if not line.startswith("{"):
                continue
            for st in json.loads(line)["strains"]:
                p = st["p"]
                out.setdefault(st["strain"], {})[mode] = {
                    "mean": st["mean"], "ge": {str(k): sum(p[k:]) for k in (10, 11, 12, 13)}}
    return out


def survey_board(b, rbb, n, seed, cache):
    """The survey and the counter for one featured board (cached by deal)."""
    key = json.dumps([b["deal"], n, seed])
    if key in cache:
        b["survey"] = cache[key]["survey"]
        b["counter"] = cache[key]["counter"]
        return
    args = argparse.Namespace(n=n, seed=seed, rbb=rbb, no_gate=True, split=None, compare=None, batch=None)
    sb = {"deal": b["deal"], "dealer": "N", "vul": "None", "scoring": "IMP", "calls": [], "contract": None,
          "declarer": None, "result": None, "board": b["board"], "pair": "NS"}
    with tempfile.TemporaryDirectory() as wd:
        res = ths.run_one(sb, args, wd)
    strains = {}
    for key2, row in res["strains"].items():
        seat, st = key2.split(":")
        strains[key2] = {"mean": row["mean"], "make": {str(lv): row["make"][lv][0] for lv in range(1, 8)}}
    bc = res["best_contract"]
    b["survey"] = {"n": n, "strains": strains, "best": res["best"],
                   "best_contract": {"level": bc["level"], "strain": bc["strain"], "declarer": bc["declarer"],
                                     "make": bc["make"]}}
    b["counter"] = counter(rbb, b)
    cache[key] = json.loads(json.dumps({"survey": b["survey"], "counter": b["counter"]}))
    b["survey"], b["counter"] = cache[key]["survey"], cache[key]["counter"]
    with open(cache["_path"], "a") as f:
        f.write(json.dumps([key, cache[key]]) + "\n")


def make_pct(b, ct):
    """Survey make % of a contract tuple (level, strain, dbl, declarer) of N/S."""
    if not ct or ct[3] not in "NS":      # the survey knows the N/S pair only
        return None
    return b["survey"]["strains"][f"{ct[3]}:{ct[1]}"]["make"][str(ct[0])]


def lucky_check(b):
    """Arm P better than C, but P's contract below its break-even make %."""
    ct = b["P"]["ct"]
    if b["loss"] < 1 or not ct:
        return None
    be = breakeven(ct[0], ct[1], ct[3], b["vul"])
    mk = make_pct(b, ct)
    if be is None or mk is None or mk >= be:
        return None
    return {"contract": b["P"]["contract"], "make": mk, "breakeven": be}


def featured(boards, sample, threshold, survey_fn, enabled=True):
    """Choose the sample boards of gap and no-gap-worse, surveying as we
    go; boards that turn out P lucky leave the class for 'p-lucky' and
    the sample is filled from the next boards. Returns the shown lists."""
    shown = {}
    for cls in ("gap", "nogap-worse"):
        shown[cls] = []
        for b in sorted((x for x in boards if x["cls"] == cls), key=lambda x: (-x["loss"], x["board"])):
            if len(shown[cls]) >= sample:
                break
            if not enabled:
                shown[cls].append(b)
                continue
            survey_fn(b)
            lk = lucky_check(b)
            if lk:
                b["lucky"] = lk
                b["cls_before"] = b["cls"]
                b["cls"] = "p-lucky"
                continue
            shown[cls].append(b)
    shown["same-doubled"] = sorted((x for x in boards if x["cls"] == "same-doubled"), key=lambda x: (-x["loss"], x["board"]))
    shown["p-lucky"] = sorted((x for x in boards if x["cls"] == "p-lucky"), key=lambda x: (-x["loss"], x["board"]))
    return shown


DD_SYM = {"C": "\u2663", "D": "\u2666", "H": "\u2665", "S": "\u2660", "N": "NT"}


def dd_rows(dd):
    """The explorer's rows (web/vendor/bridge-gallery/core/faces.js ddTable):
    N and S in one "NS" row when their tricks are equal in every strain, else
    two rows; likewise E and W. dd: seat -> tricks in C D H S NT order.
    Returns [(label, tricks)]."""
    rows = []
    for a, c, pair in (("N", "S", "NS"), ("E", "W", "EW")):
        if dd[a] == dd[c]:
            rows.append((pair, list(dd[a])))
        else:
            rows += [(a, list(dd[a])), (c, list(dd[c]))]
    return rows


def par_items(par):
    """The corpus par text ('NS 4S+1', 'NS 2D+1; NS 2H=') as
    [(side, level, strain, doubled, result)]; unparsed parts are skipped."""
    out = []
    for part in (par or "").split(";"):
        m = re.match(r"\s*(NS|EW|N|S|E|W)\s+([1-7])(N|S|H|D|C)(X?)(=|[+-]\d+)", part)
        if m:
            out.append((m[1], int(m[2]), m[3], m[4], m[5]))
    return out


def par_text(b, md=False):
    """The explorer's par line: 'Par: NS 4\u2660= (420)' (the score to the
    declaring side); 'Par: passed out' when there is none."""
    items = par_items(b["par"])
    if not items:
        return "Par: passed out"
    side = items[0][0]
    score = b["par_ns"] if side[0] in "NS" else -b["par_ns"]
    return "Par: " + "; ".join(f"{sd} {lv}{DD_SYM[st]}{x}{res}" for sd, lv, st, x, res in items) + f" ({score})"


def dd_cells(b, label, tricks):
    """[(text, hit, par)] for one row: hit = the contract of arm C is
    declared by this row's seat(s) in this strain (the explorer's green cell),
    par = a par contract of this side's, in this strain, at this many tricks
    (bold)."""
    ct = b.get("C", {}).get("ct")
    pars = par_items(b["par"])
    cells = []
    for i, t in enumerate(tricks):
        st = DD_STRAINS[i]
        hit = bool(ct) and ct[1] == st and ct[3] in label
        bold = any(st == ps and lbl_side(label) == psd_side(psd) and t == lv + 6 + (0 if r == "=" else int(r))
                   for psd, lv, ps, _x, r in pars)
        cells.append((str(t), hit, bold))
    return cells


def psd_side(sd):
    return "NS" if sd in ("NS", "N", "S") else "EW"


def lbl_side(label):
    return "NS" if label in ("NS", "N", "S") else "EW"


def dd_table_html(b):
    head = "<tr><th></th>" + "".join(f'<th class="{"red" if st in "DH" else ""}">{DD_SYM[st]}</th>' for st in DD_STRAINS) + "</tr>"
    rows = ""
    for label, tricks in dd_rows(b["dd"]):
        rows += f"<tr><th>{label}</th>" + "".join(
            f'<td class="{"hit" if hit else ""}">{"<b>" + t + "</b>" if bold else t}</td>'
            for t, hit, bold in dd_cells(b, label, tricks)) + "</tr>"
    return (f'<table class="ddt">{head}{rows}</table><div class="par">{html.escape(par_text(b))}'
            f' <i>(green: arm C\'s contract)</i></div>')


def dd_md(b):
    """The merged rows for a markdown cell: 'NS 10 10 9 9 8' lines, par cells bold."""
    return "<br>".join(f"{label} " + " ".join(f"**{t}**" if bold else t for t, _h, bold in dd_cells(b, label, tricks))
                       for label, tricks in dd_rows(b["dd"]))


def survey_html(b):
    sv = b.get("survey")
    if not sv:
        return ""
    names = {"N": "NT"}
    strains = fit_strains(b)
    ctn = {b[arm]["ct"][1] for arm in "CP" if b[arm].get("ct") and b[arm]["ct"][3] in "NS"}
    strains += [x for x in ctn if x not in strains]
    rows = ""
    for st in strains:
        dc = sv["best"][st]
        row = sv["strains"][f"{dc}:{st}"]["make"]
        ge = b["counter"].get(st)
        g = ths.game_level(ths.STRAINS.index(st))
        cells = "".join(f"<td>{row[str(lv)]:.0f}%</td>" for lv in (g, 6, 7))
        cnt = ""
        for mode in ("dd", "sd"):
            m = ge.get(mode) if ge else None
            cnt += ("".join(f"<td>{100 * m['ge'][str(k)]:.0f}%</td>" for k in (10, 11, 12, 13)) if m else "<td colspan=4>-</td>")
        rows += (f"<tr><td>{names.get(st, st)} by {dc}</td><td>{sv['strains'][f'{dc}:{st}']['mean']:.1f}</td>"
                 f"<td>{g}</td>{cells}{cnt}</tr>")
    bc = sv["best_contract"]
    lk = b.get("lucky")
    arms = ""
    for arm in "CP":
        ct = b[arm].get("ct")
        mk = make_pct(b, ct)
        be = breakeven(ct[0], ct[1], ct[3], b["vul"]) if ct and ct[3] in "NS" else None
        arms += (f"<li>Arm {arm}: {b[arm]['contract']}, survey make {mk:.0f}%" if mk is not None else f"<li>Arm {arm}: {b[arm]['contract']} (E/W declare: no N/S survey figure)")
        if be is not None:
            arms += f" (IMP break-even {be:.0f}%)"
        arms += "</li>"
    lk_txt = (f'<p class="lucky"><b>P lucky</b>: arm P reached {html.escape(lk["contract"])}, which makes only {lk["make"]:.0f}% '
              f'with both hands known, below its break-even {lk["breakeven"]:.0f}%; not counted as a gap.</p>') if lk else ""
    return (f'<div class="sv"><h4>Both N/S hands known (single dummy, {sv["n"]} layouts)</h4>'
            '<table class="ref"><tr><th rowspan=2>strain</th><th rowspan=2>mean tricks</th><th colspan=4>survey make %</th>'
            '<th colspan=4>counter DD</th><th colspan=4>counter SD</th></tr><tr><th>game is</th><th>game</th><th>6</th><th>7</th>'
            '<th>10+</th><th>11+</th><th>12+</th><th>13</th><th>10+</th><th>11+</th><th>12+</th><th>13</th></tr>'
            + rows + "</table>"
            f"<ul>{arms}<li>Best contract: {bc['level']}{'NT' if bc['strain'] == 'N' else bc['strain']} by {bc['declarer']}, {bc['make']:.0f}%</li></ul>"
            f"{lk_txt}</div>")


# ── output ──────────────────────────────────────────────────────────────

def explorer(b, arm, ns_card, ew_card):
    calls = b[arm]["calls"]
    q = [("ns", ns_card), ("ew", ew_card if arm == "C" else ns_card), ("dealer", b["dealer"]), ("vul", b["vul"]),
         ("scoring", b["scoring"] if b["scoring"] in ("IMP", "MP") else "IMP"),
         ("auction", "-".join("P" if c == "Pass" else c for c in calls))]
    return EXPLORER + "?" + urlencode(q, safe="-")


def board_file(b, arm, ns_card, ew_card, path):
    calls = b[arm]["calls"]
    json.dump({"format": "rusty-board/1", "rbb": {},
               "board": {"deal": b["deal"], "scenario": "cc", "board": b["board"], "dealer": b["dealer"],
                         "vul": b["vul"], "scoring": b["scoring"]},
               "auction": {"text": " ".join("P" if c == "Pass" else c for c in calls), "contract": b[arm]["contract"]},
               "cards": {"ns": {"kind": "stock", "name": ns_card},
                         "ew": {"kind": "stock", "name": ew_card if arm == "C" else ns_card}}},
              open(path, "w"), indent=1)


SUIT_SYM = "♠♥♦♣"
SUIT_COL = ["#111", "#b00", "#b00", "#111"]


def hand_html(h):
    parts = h.split(".")
    return "".join(f'<div><span style="color:{SUIT_COL[i]}">{SUIT_SYM[i]}</span> {html.escape(p or "-")}</div>'
                   for i, p in enumerate(parts))


def auction_html(b, arm, gap_idx=()):
    a = b[arm]
    rows = ['<table class="auc"><tr><th>W</th><th>N</th><th>E</th><th>S</th></tr>']
    pos = ["W", "N", "E", "S"].index(b["dealer"])
    cells = [("", "", False)] * pos
    for i, c in enumerate(a["calls"]):
        rule = a["rules"][i] if i < len(a["rules"]) else [None, None]
        tip = " | ".join(x for x in (rule[0], rule[1]) if x)
        cells.append((c.replace("Pass", "P"), tip, i in gap_idx))
    for r in range(0, len(cells), 4):
        rows.append("<tr>" + "".join(
            f'<td class="{"gap" if g else ""}" title="{html.escape(t or "")}">{html.escape(c)}</td>'
            for c, t, g in cells[r:r + 4]) + "</tr>")
    rows.append("</table>")
    return "".join(rows)


def board_html(b, ns_card, ew_card, refs):
    h = b["hands"]
    gi = {g["i"] for g in b["gaps"]}
    ref_rows = ""
    for name, r in (b.get("ref") or {}).items():
        if "error" in r:
            ref_rows += f"<tr><td>{name}</td><td colspan=4>{html.escape(r['error'])}</td></tr>"
            continue
        fd = b["C"]["calls"][r["first_diff_ns"]] if r.get("first_diff_ns") is not None else "-"
        ref_rows += (f"<tr><td>{name}</td><td>{r['contract']}</td><td>{r['score']}</td><td>{r['imps_par']:+d}</td>"
                     f"<td>{' '.join(c.replace('Pass', 'P') for c in r['calls'][r['from']:])} "
                     f"<i>(first N/S difference from Rusty C: {html.escape(str(r['calls'][r['first_diff_ns']]) if r.get('first_diff_ns') is not None else '-')} "
                     f"for {html.escape(str(fd))})</i></td></tr>")
    gtxt = "".join(f'<li><b>{html.escape(g["kind"])}</b> {g["seat"]} after <code>{html.escape(g["auction"])}</code>: '
                   f'{html.escape(g["chosen"])} ({html.escape(g["why"])}){" - confirmed" if g["confirmed"] else ""}</li>'
                   for g in b["gaps"])
    return f"""<section class="bd"><h3>Board {b['board']} ({b['level']}, {b['dealer']} deals, vul {b['vul']}) - {b['cls']}, {imp_phrase(b['loss'])}</h3>
<div class="row"><table class="dia"><tr><td></td><td>{hand_html(h['N'])}</td><td></td></tr>
<tr><td>{hand_html(h['W'])}</td><td></td><td>{hand_html(h['E'])}</td></tr>
<tr><td></td><td>{hand_html(h['S'])}</td><td></td></tr></table>
<div><h4>Double dummy</h4>{dd_table_html(b)}</div>
<div><h4>Arm C (E/W bid)</h4>{auction_html(b, 'C', gi)}<div>{b['C']['contract']}, {b['C']['tricks']} tricks, N/S {b['C']['score']}, {b['C']['imps_par']:+d} vs par, error {b['C']['err_p']:.1f}<br>
<a href="{html.escape(explorer(b, 'C', ns_card, ew_card))}">explorer</a> &middot; <code>boards/bd{b['board']}-C.json</code></div></div>
<div><h4>Arm P (E/W pass)</h4>{auction_html(b, 'P')}<div>{b['P']['contract']}, {b['P']['tricks']} tricks, N/S {b['P']['score']}, {b['P']['imps_par']:+d} vs par, error {b['P']['err_p']:.1f}<br>
<a href="{html.escape(explorer(b, 'P', ns_card, ew_card))}">explorer</a> &middot; <code>boards/bd{b['board']}-P.json</code></div></div></div>
{('<ul>' + gtxt + '</ul>') if gtxt else ''}
{survey_html(b)}
{('<table class="ref"><tr><th>robot</th><th>contract</th><th>N/S score</th><th>vs par</th><th>continuation after the first E/W call</th></tr>' + ref_rows + '</table>') if ref_rows else ''}
</section>"""


CSS = """body{font:14px system-ui,sans-serif;max-width:1100px;margin:1em auto;padding:0 1em}
.bd{border:1px solid #ccc;border-radius:6px;padding:.5em 1em;margin:1em 0}.row{display:flex;gap:2em;flex-wrap:wrap}
.dia td{vertical-align:top;padding:2px 10px;font-family:monospace}.par{font-size:11px;color:#555;text-align:center}
.ddt td.hit{background:#e2f1e8;border-color:#1f7a4f;color:#1f7a4f}.ddt th.red{color:#c00}
.auc{border-collapse:collapse}.auc td,.auc th{border:1px solid #ddd;padding:1px 8px;text-align:center}.auc td.gap{background:#fcc;font-weight:bold}
.ddt{border-collapse:collapse}.ddt td,.ddt th{border:1px solid #ddd;padding:1px 7px;text-align:center}.sv{margin-top:.5em}.lucky{background:#ffd;padding:3px 6px}
.ref{border-collapse:collapse;margin-top:.5em}.ref td,.ref th{border:1px solid #ddd;padding:2px 8px}h4{margin:.3em 0}"""


def write_html(path, boards, info, ns_card, ew_card, shown):
    sections = []
    titles = {"gap": "Gap: arm C has a gap at an N/S call",
              "nogap-worse": "No gap, but competition cost us (arm C worse than arm P)",
              "same-doubled": "Same contract, doubled: both arms reach the same contract and differ only in an E/W double at the end (not a gap; any gap positions stay listed)",
              "p-lucky": "P lucky: arm P scored better, but its contract was below break-even with both hands known (not a gap)"}
    for cls in ("gap", "nogap-worse", "p-lucky", "same-doubled"):
        bs = shown[cls]
        sections.append(f"<h2>{titles[cls]} ({sum(1 for b in boards if b['cls'] == cls)} boards, sample {len(bs)})</h2>"
                        + "".join(board_html(b, ns_card, ew_card, None) for b in bs))
    open(path, "w").write(f"<!DOCTYPE html><html><head><meta charset=utf-8><title>Constructed Competition gaps</title>"
                          f"<style>{CSS}</style></head><body><h1>Constructed Competition: gaps and competition losses</h1>"
                          f"<p>{html.escape(info)}</p><p>Auction cells show the rule on hover; red = an N/S call with a gap. "
                          f"The double-dummy table is tricks by declarer and strain. The single-dummy survey and the trick counter run "
                          f"on the boards shown only; the survey deals random layouts of the other 26 cards and <b>ignores the "
                          f"E/W bidding</b> (the layouts are not restricted to E/W's calls). P lucky: arm P beat arm C, but the survey "
                          f"make % of arm P's contract is below the IMP break-even for its level (game 37% not vulnerable, 45% vulnerable; "
                          f"small slam 50%; grand slam 57%). Class counts of gap and no-gap-worse include boards not surveyed, whose "
                          f"P lucky status is unknown.</p>"
                          + "".join(sections) + "</body></html>")


def report(boards, gaps, info, threshold, ref_names):
    L = ["# Constructed Competition gap report", "", info, ""]
    levels = [l for l in ("part", "game", "slam", "other") if any(b["level"] == l for b in boards)]
    classes = ["gap", "nogap-worse", "p-lucky", "same-doubled", "same-or-better"]
    L += ["## Boards by class and level", "", "| level | boards | " + " | ".join(classes) + " | gap and C worse |", "|---|--:|" + "--:|" * 6]
    for lv in levels + ["all"]:
        bs = [b for b in boards if lv == "all" or b["level"] == lv]
        L.append(f"| {lv} | {len(bs)} | " + " | ".join(str(sum(1 for b in bs if b['cls'] == c)) for c in classes)
                 + f" | {sum(1 for b in bs if b['cls'] == 'gap' and b['loss'] >= threshold)} |")
    L += ["", "## Results at double dummy, N/S (all boards)", "",
          "| level | arm | mean score | mean IMPs vs par | contract error (p-weighted) total | boards at the same contract |",
          "|---|---|--:|--:|--:|--:|"]
    for lv in levels + ["all"]:
        bs = [b for b in boards if lv == "all" or b["level"] == lv]
        if not bs:
            continue
        same = sum(1 for b in bs if b["C"]["contract"] == b["P"]["contract"])
        for arm in "CP":
            L.append(f"| {lv} | {arm} | {sum(b[arm]['score'] for b in bs) / len(bs):.0f} | "
                     f"{sum(b[arm]['imps_par'] for b in bs) / len(bs):+.2f} | {sum(b[arm]['err_p'] for b in bs):.1f} | {same} |")
    net = sum(br.imps(b["P"]["score"] - b["C"]["score"]) for b in boards)
    L += ["", f"Competition cost against the no-competition arm: {net} IMPs over {len(boards)} boards "
          f"({net / len(boards):+.2f} a board, positive = arm P better; each board's IMPs of P over C).", ""]
    L += ["## First divergence of the two arms", "",
          "| where the auctions first differ | boards |", "|---|--:|"]
    cnt = collections.Counter()
    for b in boards:
        d = b["diverge"]
        cnt["same auction (E/W passed in arm C too)" if d is None else
            f"{d['seat']} ({'E/W call' if d['seat'] in 'EW' else 'N/S call'})"] += 1
    for k, v in cnt.most_common():
        L.append(f"| {k} | {v} |")
    cnt = collections.Counter()
    for b in boards:
        d = b["diverge_ns"]
        if d:
            cnt[f"{d['P']} (arm P) instead of {d['C']} (arm C)"] += 1
    L += ["", "First N/S call that differs (both arms' N/S to call at that index):", "", "| call | boards |", "|---|--:|"]
    for k, v in cnt.most_common(15):
        L.append(f"| {k} | {v} |")
    gb = [b for b in boards if b["gaps"] and b["cls"] not in ("p-lucky", "same-doubled")]
    sd = [b for b in boards if b["cls"] == "same-doubled"]
    gcl = [b for b in boards if b["cls"] == "gap"]
    unc = [b for b in gcl if not any(g["confirmed"] for g in b["gaps"])]
    L += ["", "## Gaps in arm C (N/S calls)", "", f"{sum(len(b['gaps']) for b in gb)} gap positions on "
          f"{len(gb)} boards (boards found P lucky excluded: {sum(1 for b in boards if b['cls'] == 'p-lucky' and b['gaps'])}; "
          f"**same contract, doubled** boards excluded from these totals: {len(sd)} boards, "
          f"{sum(len(b['gaps']) for b in sd)} gap positions, still listed in each board's section).", "",
          f"Class gap is any board with a gap position, confirmed or not: {len(gcl)} boards, of which {len(unc)} have only "
          f"unconfirmed gaps (double dummy does not say the side could do better; boards {', '.join(str(b['board']) for b in unc) or '-'}).", "", "| # | kind | auction | chosen | positions | boards C lost to P | contested |", "|--:|---|---|---|--:|--:|---|"]
    agg = collections.defaultdict(lambda: {"n": 0, "lost": set(), "cont": False})
    for b in gb:
        for g in b["gaps"]:
            a = agg[(g["kind"], g["auction"], g["chosen"])]
            a["n"] += 1
            a["cont"] = a["cont"] or g["contested"]
            if b["loss"] >= threshold:
                a["lost"].add(b["board"])
    for i, (k, a) in enumerate(sorted(agg.items(), key=lambda kv: -kv[1]["n"])[:25], 1):
        L.append(f"| {i} | {k[0]} | {k[1]} | {k[2]} | {a['n']} | {len(a['lost'])} | {'yes' if a['cont'] else 'no'} |")
    L += ["", "## The biggest losses (arm C against arm P, N/S)", "",
          "| board | level | class | arm C | arm P | IMPs C lost to P (negative: C gained) | first E/W call | first N/S difference |", "|--:|---|---|---|---|--:|---|---|"]
    for b in sorted(boards, key=lambda b: (-b["loss"], b["board"]))[:15]:
        fe = b["first_ew"]
        d = b["diverge_ns"]
        L.append(f"| {b['board']} | {b['level']} | {b['cls']} | {b['C']['contract']} | {b['P']['contract']} | {b['loss']} | "
                 f"{(fe['seat'] + ' ' + fe['call']) if fe else '-'} | "
                 f"{(d['seat'] + ' ' + d['P'] + ' vs ' + d['C']) if d else '-'} |")
    lk = [b for b in boards if b["cls"] == "p-lucky"]
    L += ["", "## P lucky (featured boards only)", "",
          "Arm P scored better than arm C, but with both N/S hands known (`two_hand_survey.py`, random layouts of the other 26 cards "
          "at double dummy, **ignoring the E/W bidding**: layouts are not restricted to E/W's calls) arm P's contract makes less than its "
          "IMP break-even: game 37% not vulnerable / 45% vulnerable, small slam 50%, grand slam 57%. Counter figures (`rbb tricks count`, "
          "P(12+) or P(13) as the level needs) beside. These boards are not gaps C failed to meet: P gambled and won. "
          "A separate class, not a flag, so the gap and no-gap-worse counts mean what they say. The verdict needs the survey, run only "
          "on the boards the report features (the sample is filled in order of IMPs lost), so P lucky is known only for surveyed boards.", ""]
    if lk:
        L += ["| board | vul | arm C | arm P | P's contract: survey make % | break-even | counter DD / SD | IMPs P over C |",
              "|--:|---|---|---|--:|--:|---|--:|"]
        for b in lk:
            ct = b["P"]["ct"]
            cn = b["counter"].get(ct[1], {})
            need = ct[0] + 6
            cf = " / ".join(f"P({need}+) {100 * cn[m]['ge'][str(need)] :.0f}% {m.upper()}" if m in cn and str(need) in cn[m]["ge"] else f"{m.upper()} -"
                            for m in ("dd", "sd"))
            L.append(f"| {b['board']} | {b['vul']} | {b['C']['contract']} | {b['P']['contract']} | {b['lucky']['make']:.0f}% | "
                     f"{b['lucky']['breakeven']:.0f}% | {cf} | {b['loss']} |")
    else:
        L.append("(none among the surveyed boards)")
    fb = [b for b in boards if b.get("survey")]
    L += ["", f"## Featured boards: single dummy and counter ({len(fb)} boards surveyed)", "",
          "Make % over the survey's layouts for the better declarer of each strain (N/S 8-card fits and NT, and the contracts "
          "reached); the counter's P(k+) with both hands known. The survey ignores the E/W bidding.", "",
          "| board | class | arm C (survey make %) | arm P (survey make %) | best contract | strain: game / 6 / 7 make %; counter DD P(10+,11+,12+,13); SD |",
          "|--:|---|---|---|---|---|"]
    for b in fb:
        sv = b["survey"]
        def mk(arm):
            ct = b[arm].get("ct")
            m = make_pct(b, ct)
            return f"{b[arm]['contract']} ({m:.0f}%)" if m is not None else b[arm]["contract"]
        strains = fit_strains(b) + [x for x in {b[a]["ct"][1] for a in "CP" if b[a].get("ct") and b[a]["ct"][3] in "NS"} if x not in fit_strains(b)]
        cells = []
        for st in strains:
            dc = sv["best"][st]
            row = sv["strains"][f"{dc}:{st}"]["make"]
            g = ths.game_level(ths.STRAINS.index(st))
            cn = b["counter"].get(st, {})
            cs = "; ".join(m.upper() + " " + ",".join(f"{100 * cn[m]['ge'][str(k)]:.0f}" for k in (10, 11, 12, 13)) for m in ("dd", "sd") if m in cn)
            cells.append(f"{'NT' if st == 'N' else st}/{dc}: {row[str(g)]:.0f} / {row['6']:.0f} / {row['7']:.0f}" + (f" [{cs}]" if cs else ""))
        bc = sv["best_contract"]
        L.append(f"| {b['board']} | {b['cls']} | {mk('C')} | {mk('P')} | {bc['level']}{'NT' if bc['strain'] == 'N' else bc['strain']} {bc['declarer']} {bc['make']:.0f}% | "
                 + "<br>".join(cells) + " |")
    L += ["", "## Double-dummy tables and par, every board", "",
          "Tricks by declarer in strain order \u2663 \u2666 \u2665 \u2660 NT, as the explorer shows them: N and S merged into one NS row when "
          "equal in every strain, split when any strain differs; likewise E and W. Bold: a par contract's trick count.", "",
          "| board | level | vul | DD (\u2663 \u2666 \u2665 \u2660 NT) | par |", "|--:|---|---|---|---|"]
    for b in boards:
        L.append(f"| {b['board']} | {b['level']} | {b['vul']} | {dd_md(b)} | {par_text(b)} |")
    refs = [b for b in boards if b.get("ref")]
    if refs:
        L += ["", "## Reference robots (from the first E/W call, all four seats bid by the robot)", "",
              "| board | class | Rusty C | Rusty P | " + " | ".join(f"{n} contract | {n} vs par | {n} first N/S diff" for n in ref_names) + " |",
              "|--:|---|---|---|" + "---|--:|---|" * len(ref_names)]
        for b in refs:
            cells = []
            for n in ref_names:
                r = (b["ref"] or {}).get(n)
                if not r or "error" in r:
                    cells += ["(none)", "", ""]
                else:
                    fd = r.get("first_diff_ns")
                    cells += [r["contract"], f"{r['imps_par']:+d}",
                              f"{r['calls'][fd]} for {b['C']['calls'][fd]}" if fd is not None else "-"]
            L.append(f"| {b['board']} | {b['cls']} | {b['C']['contract']} ({b['C']['imps_par']:+d}) | "
                     f"{b['P']['contract']} ({b['P']['imps_par']:+d}) | " + " | ".join(cells) + " |")
        for n in ref_names:
            rs = [(b["C"]["imps_par"], b["P"]["imps_par"], b["ref"][n]["imps_par"]) for b in refs
                  if b.get("ref") and n in b["ref"] and "error" not in b["ref"][n]]
            if rs:
                L.append(f"\n{n}: {len(rs)} boards, mean IMPs vs par: Rusty C {sum(x[0] for x in rs) / len(rs):+.2f}, "
                         f"Rusty P {sum(x[1] for x in rs) / len(rs):+.2f}, {n} {sum(x[2] for x in rs) / len(rs):+.2f}")
    return "\n".join(L) + "\n"


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("corpus", nargs="?")
    ap.add_argument("--out")
    ap.add_argument("--rbb", default=os.path.join(ROOT, "target", "release", "rbb"))
    ap.add_argument("--ns-card", default="21GF-DEFAULT")
    ap.add_argument("--ew-card", default=None)
    ap.add_argument("--scoring", default="IMP")
    ap.add_argument("--threshold", type=int, default=1, help="IMPs arm C must be worse than arm P to count (default 1)")
    ap.add_argument("--sample", type=int, default=12, help="boards per class in the HTML page")
    ap.add_argument("--workers", type=int, default=1)
    ap.add_argument("--reference", default="", help="bba, brill or bba,brill (off by default)")
    ap.add_argument("--reference-differ", action="store_true",
                    help="--reference also for boards where arms C and P reach different contracts")
    ap.add_argument("--cache", default=None, help="tier_gap_scan answer cache (default: in --out)")
    ap.add_argument("--no-survey", action="store_true", help="skip the featured boards' survey, counter and P lucky class")
    ap.add_argument("--survey-n", type=int, default=1000, help="layouts a featured board's survey deals (default 1000)")
    ap.add_argument("--rules", default=None, help="rules: a pack checkout or a snapshot file, passed to every rbb call that reads rules "
                    "(default: the rules compiled into the binary)")
    ap.add_argument("--rules-at", default=None, help="with --rules (a checkout): the rules as at this git ref")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        assert complete(["Pass"] * 4) and complete(["1S", "Pass", "Pass", "Pass"]) and not complete(["1S", "Pass"])
        ct = final_contract(["1S", "X", "XX", "Pass", "2H", "Pass", "Pass", "Pass"], "N")
        assert ct == (2, "H", 0, "N"), ct
        ct = final_contract(["1NT", "Pass", "3NT", "X", "Pass", "Pass", "Pass"], "S")
        assert ct == (3, "N", 1, "S"), ct
        assert breakeven(4, "S", "N", "None") == 37.0 and breakeven(4, "H", "S", "All") == 45.0
        assert breakeven(3, "N", "N", "EW") == 37.0 and breakeven(3, "C", "N", "None") is None
        assert breakeven(6, "S", "N", "None") == 50.0 and breakeven(7, "N", "S", "All") == 57.0
        assert same_contract_doubled((4, "H", 1, "S"), (4, "H", 0, "S")) and not same_contract_doubled((4, "H", 0, "S"), (4, "H", 0, "S"))
        assert not same_contract_doubled((4, "H", 1, "S"), (4, "S", 0, "S")) and not same_contract_doubled((4, "H", 1, "S"), (4, "H", 0, "N"))
        assert not same_contract_doubled((4, "H", 1, "S"), (5, "H", 0, "S")) and not same_contract_doubled(None, (4, "H", 0, "S"))
        bd = {"dealer": "N", "vul": "None", "deal": "", "par": "", "par_ns": 0, "dd": {k: [10] * 5 for k in "NESW"},
              "C": {"calls": ["1H", "Pass", "4H", "X", "Pass", "Pass", "Pass"]}, "P": {"calls": ["1H", "Pass", "4H", "Pass", "Pass", "Pass"]}}
        gp = {1: [{"i": 2, "kind": "game", "confirmed": None}]}
        bd["board"] = 1
        classify([bd], gp, 1)
        assert bd["cls"] == "same-doubled", bd["cls"]
        eq = {"N": [9, 9, 10, 10, 8], "S": [9, 9, 10, 10, 8], "E": [3, 3, 3, 2, 5], "W": [3, 3, 4, 2, 5]}
        assert dd_rows(eq) == [("NS", [9, 9, 10, 10, 8]), ("E", [3, 3, 3, 2, 5]), ("W", [3, 3, 4, 2, 5])]
        assert [l for l, _ in dd_rows({k: [7] * 5 for k in "NESW"})] == ["NS", "EW"]
        pb = dict(bd, par="NS 4S=", par_ns=420, dd=eq, C={"ct": (4, "S", 0, "S")})
        assert par_text(pb) == "Par: NS 4\u2660= (420)", par_text(pb)
        assert [c[1:] for c in dd_cells(pb, "NS", eq["N"])][3] == (True, True)
        assert dd_cells(pb, "E", eq["E"])[3][1:] == (False, False)
        assert imp_phrase(8) == "C lost 8 IMPs to P" and imp_phrase(-8) == "C gained 8 IMPs on P" and imp_phrase(0) == "C and P tied"
        assert cc_corpus.ew_intervened(["1D", "1S", "2C", "Pass", "2NT"], "W") is False
        print("self-test ok")
        return
    t0 = time.time()
    if a.rules_at and not a.rules:
        sys.exit("cc_gaps: --rules-at needs --rules")
    RULES_ARGS[:] = (["--rules", a.rules] if a.rules else []) + (["--rules-at", a.rules_at] if a.rules_at else [])
    ew_card = a.ew_card or a.ns_card
    os.makedirs(os.path.join(a.out, "boards"), exist_ok=True)
    boards = load_boards(a.corpus, a.rbb)
    print(f"{len(boards)} boards", file=sys.stderr)
    arm_c(a.rbb, a.corpus, boards, a.ns_card, ew_card, a.scoring)
    # E/W must be the intervenors in arm C (Rick, 2027-01-01): N/S make the first non-pass call
    n_in = len(boards)
    boards[:] = [b for b in boards if cc_corpus.ew_intervened(b["C"]["calls"], b["dealer"])]
    dropped = n_in - len(boards)
    print(f"{dropped} of {n_in} boards dropped: E/W opened or never called in arm C", file=sys.stderr)
    arm_p(a.rbb, boards, a.ns_card, a.scoring)
    gaps = find_gaps(a.rbb, boards, a.ns_card, ew_card, a.scoring, a.workers,
                     a.cache or os.path.join(a.out, "gap-answers" + ("-" + hashlib.sha1(" ".join(RULES_ARGS).encode()).hexdigest()[:8] if RULES_ARGS else "") + ".jsonl"))
    for b in boards:
        b["ref_differ"] = a.reference_differ
    classify(boards, gaps, a.threshold)
    names = [x for x in a.reference.split(",") if x]
    scache = {"_path": os.path.join(a.out, "survey-cache.jsonl")}
    if os.path.exists(scache["_path"]):
        for line in open(scache["_path"]):
            k, v = json.loads(line)
            scache[k] = v
    shown = featured(boards, a.sample, a.threshold,
                     lambda b: survey_board(b, a.rbb, a.survey_n, 1, scache), enabled=not a.no_survey)
    robots = {}
    if names:
        robots = ref_robots(names, a.workers)
        reference(robots, boards, os.path.join(main_cache(), "cc-corpus", "ref-cache.jsonl"), a.scoring)
        for r in robots.values():
            try:
                r.stop()
            except Exception:  # noqa: BLE001
                pass
    version = run([a.rbb, "--version"]).strip()
    info = (f"{len(boards)} boards from {os.path.basename(os.path.dirname(os.path.abspath(a.corpus)))}, {version}, "
            f"({dropped} of {n_in} boards in the input corpus dropped: in arm C E/W opened the auction or made no call, "
            f"so they are not the intervenors), "
            f"rules {' '.join(RULES_ARGS) if RULES_ARGS else 'compiled into the binary'}, "
            f"N/S {a.ns_card}, E/W {ew_card}, threshold {a.threshold} IMP, "
            f"contract errors p-weighted by the fitted doubling model ({'on' if ep.MODEL else 'band table'}).")
    for b in boards:
        for arm in "CP":
            board_file(b, arm, a.ns_card, ew_card, os.path.join(a.out, "boards", f"bd{b['board']}-{arm}.json"))
    text = report(boards, gaps, info, a.threshold, list(robots))
    open(os.path.join(a.out, "report.md"), "w").write(text)
    write_html(os.path.join(a.out, "report.html"), boards, info, a.ns_card, ew_card, shown)
    json.dump([{k: v for k, v in b.items() if k not in ("dd", "hands", "ct")} for b in boards],
              open(os.path.join(a.out, "boards.json"), "w"), indent=1, default=str)
    print(text)
    print(f"wall {time.time() - t0:.0f} s; {os.path.join(a.out, 'report.html')}", file=sys.stderr)


if __name__ == "__main__":
    try:
        ep.MODEL = ep.load_model("default")
    except (SystemExit, Exception):  # noqa: BLE001 - no fitted model: the band table
        ep.MODEL = None
    main()
