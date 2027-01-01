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

Outputs in `--out`: `report.md`, `report.html` (self-contained: the four
hands, both auctions with each call's rule, the results, a link into the
auction explorer for each arm), `boards.json` (every board), `gaps.json`,
`boards/bd<N>-<arm>.json` (rusty-board/1 files that `board_json.py --run`
replays). Run it under `./cpu-gate.sh -c N`; children run one at a time.
"""
import argparse
import collections
import html
import json
import os
import re
import subprocess
import sys
import time
from urllib.parse import urlencode

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import brill_report as br  # noqa: E402
import errors_p as ep  # noqa: E402
import tier_gap_scan as tg  # noqa: E402
import cc_corpus  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(HERE))
EXPLORER = "https://bridge-craftwork.com/rusty-bidding-bot/explorer.html"
SEATS = "NESW"
DD_STRAINS = "CDHSN"
BID = re.compile(r"[1-7](NT|N|[CDHS])")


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

def run(cmd, inp=None):
    r = subprocess.run(cmd, input=inp, capture_output=True, text=True)
    if r.returncode:
        sys.exit(f"cc_gaps: {' '.join(cmd[:3])} failed ({r.returncode}): {r.stderr.strip()[-300:]}")
    return r.stdout


def load_boards(path, rbb):
    boards = tg.parse_pbn(path)
    dd = {}
    for line in run([rbb, "dd", path, "--dd-cache", os.path.join(ROOT, ".rbb-cache", "dd.jsonl")]).splitlines():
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
                     "--scoring", scoring, "--json"]).splitlines():
        if line.startswith("{"):
            j = json.loads(line)
            by[int(j["board"])] = j
    for b in boards:
        j = by[b["board"]]
        b["C"] = {"calls": [c["call"] for c in j["calls"]],
                  "rules": [[c["rule"], c.get("meaning")] for c in j["calls"]]}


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
        out = run([rbb, "call", "--batch", "-c", card], "\n".join(json.dumps(x) for x in ask) + "\n")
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
    tg.ask(rbb, positions, workers, [], cache)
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
        logd = os.path.join(ROOT, ".rbb-cache", "cc-corpus", "ref-tmp")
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

def classify(boards, gaps, threshold):
    for b in boards:
        c, p = b["C"], b["P"]
        c.update(evaluate(c["calls"], b))
        p.update(evaluate(p["calls"], b))
        b["gaps"] = gaps.get(b["board"], [])
        b["loss"] = br.imps(p["score"] - c["score"])            # IMPs C lost to P (N/S view)
        b["cls"] = ("gap" if b["gaps"] else "nogap-worse" if b["loss"] >= threshold else "same-or-better")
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
    return f"""<section class="bd"><h3>Board {b['board']} ({b['level']}, {b['dealer']} deals, vul {b['vul']}) - {b['cls']}, C lost {b['loss']} IMPs to P</h3>
<div class="row"><table class="dia"><tr><td></td><td>{hand_html(h['N'])}</td><td></td></tr>
<tr><td>{hand_html(h['W'])}</td><td class="par">par {html.escape(b['par'])}</td><td>{hand_html(h['E'])}</td></tr>
<tr><td></td><td>{hand_html(h['S'])}</td><td></td></tr></table>
<div><h4>Arm C (E/W bid)</h4>{auction_html(b, 'C', gi)}<div>{b['C']['contract']}, {b['C']['tricks']} tricks, N/S {b['C']['score']}, {b['C']['imps_par']:+d} vs par, error {b['C']['err_p']:.1f}<br>
<a href="{html.escape(explorer(b, 'C', ns_card, ew_card))}">explorer</a> &middot; <code>boards/bd{b['board']}-C.json</code></div></div>
<div><h4>Arm P (E/W pass)</h4>{auction_html(b, 'P')}<div>{b['P']['contract']}, {b['P']['tricks']} tricks, N/S {b['P']['score']}, {b['P']['imps_par']:+d} vs par, error {b['P']['err_p']:.1f}<br>
<a href="{html.escape(explorer(b, 'P', ns_card, ew_card))}">explorer</a> &middot; <code>boards/bd{b['board']}-P.json</code></div></div></div>
{('<ul>' + gtxt + '</ul>') if gtxt else ''}
{('<table class="ref"><tr><th>robot</th><th>contract</th><th>N/S score</th><th>vs par</th><th>continuation after the first E/W call</th></tr>' + ref_rows + '</table>') if ref_rows else ''}
</section>"""


CSS = """body{font:14px system-ui,sans-serif;max-width:1100px;margin:1em auto;padding:0 1em}
.bd{border:1px solid #ccc;border-radius:6px;padding:.5em 1em;margin:1em 0}.row{display:flex;gap:2em;flex-wrap:wrap}
.dia td{vertical-align:top;padding:2px 10px;font-family:monospace}.par{font-size:11px;color:#555;text-align:center}
.auc{border-collapse:collapse}.auc td,.auc th{border:1px solid #ddd;padding:1px 8px;text-align:center}.auc td.gap{background:#fcc;font-weight:bold}
.ref{border-collapse:collapse;margin-top:.5em}.ref td,.ref th{border:1px solid #ddd;padding:2px 8px}h4{margin:.3em 0}"""


def write_html(path, boards, info, ns_card, ew_card, sample):
    sections = []
    for cls, title in (("gap", "Gap: arm C has a gap at an N/S call"),
                       ("nogap-worse", "No gap, but competition cost us (arm C worse than arm P)")):
        bs = sorted((b for b in boards if b["cls"] == cls), key=lambda b: (-b["loss"], b["board"]))[:sample]
        sections.append(f"<h2>{title} ({sum(1 for b in boards if b['cls'] == cls)} boards, sample {len(bs)})</h2>"
                        + "".join(board_html(b, ns_card, ew_card, None) for b in bs))
    open(path, "w").write(f"<!DOCTYPE html><html><head><meta charset=utf-8><title>Constructed Competition gaps</title>"
                          f"<style>{CSS}</style></head><body><h1>Constructed Competition: gaps and competition losses</h1>"
                          f"<p>{html.escape(info)}</p><p>Auction cells show the rule on hover; red = an N/S call with a gap.</p>"
                          + "".join(sections) + "</body></html>")


def report(boards, gaps, info, threshold, ref_names):
    L = ["# Constructed Competition gap report", "", info, ""]
    levels = [l for l in ("part", "game", "slam", "other") if any(b["level"] == l for b in boards)]
    classes = ["gap", "nogap-worse", "same-or-better"]
    L += ["## Boards by class and level", "", "| level | boards | " + " | ".join(classes) + " | gap and C worse |", "|---|--:|" + "--:|" * 4]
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
    L += ["", "## Gaps in arm C (N/S calls)", "", f"{sum(len(v) for v in gaps.values())} gap positions on "
          f"{len(gaps)} boards.", "", "| # | kind | auction | chosen | positions | boards C lost to P | contested |", "|--:|---|---|---|--:|--:|---|"]
    agg = collections.defaultdict(lambda: {"n": 0, "lost": set(), "cont": False})
    for b in boards:
        for g in b["gaps"]:
            a = agg[(g["kind"], g["auction"], g["chosen"])]
            a["n"] += 1
            a["cont"] = a["cont"] or g["contested"]
            if b["loss"] >= threshold:
                a["lost"].add(b["board"])
    for i, (k, a) in enumerate(sorted(agg.items(), key=lambda kv: -kv[1]["n"])[:25], 1):
        L.append(f"| {i} | {k[0]} | {k[1]} | {k[2]} | {a['n']} | {len(a['lost'])} | {'yes' if a['cont'] else 'no'} |")
    L += ["", "## The biggest losses (arm C against arm P, N/S)", "",
          "| board | level | class | arm C | arm P | IMPs lost | first E/W call | first N/S difference |", "|--:|---|---|---|---|--:|---|---|"]
    for b in sorted(boards, key=lambda b: (-b["loss"], b["board"]))[:15]:
        fe = b["first_ew"]
        d = b["diverge_ns"]
        L.append(f"| {b['board']} | {b['level']} | {b['cls']} | {b['C']['contract']} | {b['P']['contract']} | {b['loss']} | "
                 f"{(fe['seat'] + ' ' + fe['call']) if fe else '-'} | "
                 f"{(d['seat'] + ' ' + d['P'] + ' vs ' + d['C']) if d else '-'} |")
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
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        assert complete(["Pass"] * 4) and complete(["1S", "Pass", "Pass", "Pass"]) and not complete(["1S", "Pass"])
        ct = final_contract(["1S", "X", "XX", "Pass", "2H", "Pass", "Pass", "Pass"], "N")
        assert ct == (2, "H", 0, "N"), ct
        ct = final_contract(["1NT", "Pass", "3NT", "X", "Pass", "Pass", "Pass"], "S")
        assert ct == (3, "N", 1, "S"), ct
        print("self-test ok")
        return
    t0 = time.time()
    ew_card = a.ew_card or a.ns_card
    os.makedirs(os.path.join(a.out, "boards"), exist_ok=True)
    boards = load_boards(a.corpus, a.rbb)
    print(f"{len(boards)} boards", file=sys.stderr)
    arm_c(a.rbb, a.corpus, boards, a.ns_card, ew_card, a.scoring)
    arm_p(a.rbb, boards, a.ns_card, a.scoring)
    gaps = find_gaps(a.rbb, boards, a.ns_card, ew_card, a.scoring, a.workers,
                     a.cache or os.path.join(a.out, "gap-answers.jsonl"))
    for b in boards:
        b["ref_differ"] = a.reference_differ
    classify(boards, gaps, a.threshold)
    names = [x for x in a.reference.split(",") if x]
    robots = {}
    if names:
        robots = ref_robots(names, a.workers)
        reference(robots, boards, os.path.join(ROOT, ".rbb-cache", "cc-corpus", "ref-cache.jsonl"), a.scoring)
        for r in robots.values():
            try:
                r.stop()
            except Exception:  # noqa: BLE001
                pass
    version = run([a.rbb, "--version"]).strip()
    info = (f"{len(boards)} boards from {os.path.basename(os.path.dirname(os.path.abspath(a.corpus)))}, {version}, "
            f"N/S {a.ns_card}, E/W {ew_card}, threshold {a.threshold} IMP, "
            f"contract errors p-weighted by the fitted doubling model ({'on' if ep.MODEL else 'band table'}).")
    for b in boards:
        for arm in "CP":
            board_file(b, arm, a.ns_card, ew_card, os.path.join(a.out, "boards", f"bd{b['board']}-{arm}.json"))
    text = report(boards, gaps, info, a.threshold, list(robots))
    open(os.path.join(a.out, "report.md"), "w").write(text)
    write_html(os.path.join(a.out, "report.html"), boards, info, a.ns_card, ew_card, a.sample)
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
