#!/usr/bin/env python3
"""The BEN judgment reference (design: docs/JUDGMENT-REF.md).

Fixed deal sets per judgment area (probes/judgment-ref/spec.toml), bid once
by BEN-BEN and stored; Rusty-Rusty rebids them in seconds and `report`
prints Rusty minus BEN per area on the errors yardstick. The table gates
nothing.

    judgment_ref.py select [--per-area K] [--root DIR]
    judgment_ref.py ben    [--areas a,b] [--root DIR]
    judgment_ref.py report [--areas a,b] [--root DIR] [--reuse]
    judgment_ref.py diverge AREA [--top N] [--root DIR]

select   Draws each area's deals from Pavlicek's solved deals with `rbb
         select` (one stratum at a time, a record going to the first area
         of the spec's priority that it fits, then a seeded shuffle) and
         writes JR_<area>.pbn, the deals with their double-dummy tables.
ben      BEN-BEN over those deals: `match.py --a ben --b ben`, which plays
         the same robot at both tables from one cache, through
         `cpu-gate.sh -c 4`, resumable, and then writes the PBS-shaped
         `pbs/bba/JR_<area>.pbn` (BEN's auctions, both cards 21GF-GIB)
         that `rbb compare` reads as the reference. A rerun asks BEN
         nothing new. A status.json beside it says how far it is.
report   `rbb compare --pbs ... 'JR_*' --par-all --json`: Rusty-Rusty
         against the stored BEN table. Per area: the focal role's errors
         (contract errors p-weighted by the spec's p_model, doubling errors
         at the full gap; probes/tools/errors_diff.py and errors_p.py do the
         scoring), Rusty minus BEN a board with even/odd halves, the
         whole-table errors, the par-class shares and the reach rate.
         Writes results.json.
diverge  The reading list of one area: boards where the two contracts
         differ, by the focal error gap, with the first differing call and
         the rule behind Rusty's call.

Everything lives in the main checkout's gitignored .rbb-cache/judgment-ref:
Pavlicek deals and per-deal data are never committed. Environment:
JR_RBB (the rbb binary, needs `select`), JR_RULES (the pack checkout to
bid with: --rules), RBB_MATCH_ANSWERS (BEN's answer cache).
"""
import argparse
import collections
import json
import math
import os
import random
import subprocess
import sys
import threading
import time
import tomllib

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
SPEC = os.path.join(ROOT, "probes", "judgment-ref", "spec.toml")
SEATS = "NESW"
VULS = ["None", "NS", "EW", "All", "NS", "EW", "All", "None",
        "EW", "All", "None", "NS", "All", "None", "NS", "EW"]
CARDS = os.path.join("..", "Practice-Bidding-Scenarios", "bbsa")


def main_checkout():
    out = subprocess.run(["git", "-C", ROOT, "rev-parse", "--git-common-dir"], capture_output=True,
                         text=True, check=True).stdout.strip()
    return os.path.dirname(os.path.abspath(os.path.join(ROOT, out)))


MAIN = main_checkout()
DEFAULT_ROOT = os.path.join(MAIN, ".rbb-cache", "judgment-ref")


def log(*a):
    print(*a, file=sys.stderr, flush=True)


def load_spec():
    with open(SPEC, "rb") as f:
        return tomllib.load(f)


def find_rbb():
    for p in (os.environ.get("JR_RBB"), os.path.join(ROOT, "target", "release", "rbb"),
              os.path.join(MAIN, "target", "release", "rbb")):
        if p and os.path.exists(p):
            return p
    sys.exit("no rbb binary: set JR_RBB (it needs `select`)")


def rules_args():
    r = os.environ.get("JR_RULES")
    return ["--rules", r] if r else []


def ben_id(ben_dir, config):
    """match.py's cache id of a BEN robot."""
    base = os.path.basename(os.path.realpath(ben_dir))
    return (base if base.startswith("ben") else f"ben-{base}") + f"-{config}"


class Layout:
    """Where everything of one spec version lives under --root."""

    def __init__(self, a, spec):
        self.spec = spec
        self.base = os.path.join(os.path.abspath(a.root), f"spec{spec['version']}")
        self.select = os.path.join(self.base, "select")
        self.ben_dir = os.path.abspath(getattr(a, "ben_dir", None) or os.path.join(MAIN, ".rbb-cache", "ben", "ben-0.9.0.5"))
        self.ben_id = ben_id(self.ben_dir, spec["ben"])
        self.ben = os.path.join(self.base, "ben", self.ben_id)
        self.pbs = os.path.join(self.ben, "pbs")
        self.runs = os.path.join(self.ben, "runs")
        self.report = os.path.join(self.ben, "report")

    def set_path(self, area):
        return os.path.join(self.select, f"JR_{area}.pbn")

    def areas(self, a):
        want = [x for x in (a.areas or "").split(",") if x] or self.spec["priority"]
        for x in want:
            if x not in self.spec["area"]:
                sys.exit(f"no area {x!r} (have {', '.join(self.spec['priority'])})")
        return [x for x in self.spec["priority"] if x in want]


# ---------------------------------------------------------------- select

def table_lines(tricks):
    st = [("NT", 4), ("S", 3), ("H", 2), ("D", 1), ("C", 0)]
    return [f"{seat} {s:>2} {tricks[seat][i]:>2}" for seat in "NSEW" for s, i in st]


def write_set(path, area, recs):
    with open(path, "w") as f:
        f.write("% PBN 2.1\n% Deals and double-dummy tables: Richard Pavlicek's 10,485,760 random solved deals "
                "(c) 2007, rpbridge.net. Noncommercial use; do not republish.\n")
        for k, r in enumerate(recs, 1):
            f.write(f'\n[Event "JR_{area}"]\n[Site "-"]\n[Board "{k}"]\n[Dealer "{SEATS[(k - 1) % 4]}"]\n'
                    f'[Vulnerable "{VULS[(k - 1) % 16]}"]\n[Deal "{r["deal"]}"]\n[Scoring "IMP"]\n'
                    f'[Source "rpdd"]\n[DealKey "{r["key"]}"]\n[RecordIndex "{r["record"]}"]\n'
                    f'[Rotation "{r["rotation"]}"]\n[JRStratum "{r["stratum"]}"]\n'
                    '[OptimumResultTable "Declarer;Denomination\\2R;Result\\2R"]\n')
            f.write("\n".join(table_lines(r["tricks"])) + "\n")


def run_select(rbb, source, where):
    p = subprocess.Popen([rbb, "select", "--from", source, "--where", where, "--json", "-"],
                         stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    for line in p.stdout:
        if line.startswith("{"):
            yield json.loads(line)
    err = p.stderr.read()
    if p.wait() != 0:
        sys.exit(f"rbb select failed: {err}")
    log("  " + err.strip().splitlines()[-1] if err.strip() else "")


def cmd_select(a, spec):
    L = Layout(a, spec)
    rbb = find_rbb()
    os.makedirs(L.select, exist_ok=True)
    claimed, manifest = set(), {"spec_version": spec["version"], "areas": {}}
    for area in spec["priority"]:
        ad = spec["area"][area]
        strata = ad.get("strata") or [{"name": "all", "n": ad["n"], "where": ad["where"]}]
        scale = (a.per_area / ad["n"]) if a.per_area else 1.0
        chosen, info = [], {}
        mine = set()
        for st in strata:
            n = max(1, round(st["n"] * scale)) if a.per_area else st["n"]
            log(f"{area}/{st['name']}: {st['where'][:70]}...")
            pool = []
            for r in run_select(rbb, spec["source"], st["where"]):
                mine.add(r["key"])
                if r["key"] not in claimed:
                    r["stratum"] = st["name"]
                    pool.append(r)
            pool.sort(key=lambda r: (r["record"], r["rotation"]))
            random.Random(f"{spec['seed']}:{area}:{st['name']}").shuffle(pool)
            if len(pool) < n:
                log(f"  WARNING: {area}/{st['name']} has {len(pool)} deals, wanted {n}")
            chosen += pool[:n]
            info[st["name"]] = {"after_priority": len(pool), "chosen": min(n, len(pool))}
        random.Random(f"{spec['seed']}:{area}:order").shuffle(chosen)
        claimed |= mine
        write_set(L.set_path(area), area, chosen)
        manifest["areas"][area] = {"matches": len(mine), "strata": info, "boards": len(chosen)}
        log(f"{area}: {len(chosen)} boards -> {L.set_path(area)}")
    with open(os.path.join(L.select, "select.json"), "w") as f:
        json.dump(manifest, f, indent=1)


# ---------------------------------------------------------------- ben

def count_lines(path):
    try:
        with open(path) as f:
            return sum(1 for _ in f)
    except OSError:
        return 0


def read_pbn_boards(path):
    n = 0
    with open(path) as f:
        for l in f:
            if l.startswith("[Board "):
                n += 1
    return n


def auction_lines(calls):
    cells = [("Pass" if c == "Pass" else c) for c in calls]
    return ["  ".join(f"{x:<5}" for x in cells[i:i + 4]).rstrip() for i in range(0, len(cells), 4)]


def write_pbs(L, area, run_dir, spec):
    """BEN's table 1 of every board played, as a PBS file for compare."""
    from match import load_boards, read_pbn_deals  # noqa: E402
    boards = load_boards(run_dir)
    deals = {d["board"]: d for d in read_pbn_deals(L.set_path(area))}
    card = os.path.join(CARDS, spec["rusty_card"] + ".bbsa")
    out = ["% PBN 2.1", "% Generated by judgment_ref.py (BEN-BEN, table 1)",
           f"% CC1 - {card}", f"% CC2 - {card}",
           "% Deals and double-dummy tables: Richard Pavlicek's 10,485,760 random solved deals (c) 2007, "
           "rpbridge.net. Noncommercial use; do not republish."]
    tags = {}
    with open(L.set_path(area)) as f:  # keep the set's own tags (key, record, stratum)
        cur = {}
        for l in f:
            if l.startswith("[Event "):
                cur = {"_tbl": []}
            if l.startswith("[") and '"' in l:
                k = l[1:].split()[0]
                cur[k] = l.split('"')[1]
                if k == "Board":
                    tags[int(cur["Board"])] = cur
            elif l[:1] in ("N", "S", "E", "W") and len(l.split()) == 3:
                cur["_tbl"].append(l.rstrip())
    n = 0
    for b in sorted(boards):
        bd, t = boards[b], boards[b]["tables"][0]
        tg = tags[b]
        c = t["c"]
        out += ["", f'[Event "JR_{area}"]', '[Site "-"]', f'[Board "{b}"]', '[West "BEN"]', '[North "BEN"]',
                '[East "BEN"]', '[South "BEN"]', f'[Dealer "{bd["dealer"]}"]', f'[Vulnerable "{bd["vul"]}"]',
                f'[Deal "{bd["deal"]}"]', f'[Scoring "{spec["scoring"]}"]', f'[RecordIndex "{tg["RecordIndex"]}"]',
                f'[JRStratum "{tg.get("JRStratum", "")}"]', f'[Declarer "{c[3] if c else ""}"]',
                f'[Contract "{t["contract"].split()[0]}"]', f'[Result "{t["tricks"] if c else ""}"]',
                f'[Auction "{bd["dealer"]}"]', *auction_lines(t["calls"]),
                '[OptimumResultTable "Declarer;Denomination\\2R;Result\\2R"]', *tg["_tbl"]]
        n += 1
    os.makedirs(os.path.join(L.pbs, "bba"), exist_ok=True)
    link = os.path.join(L.pbs, "bbsa")
    if not os.path.islink(link):
        os.symlink(os.path.join(MAIN, CARDS), link)
    with open(os.path.join(L.pbs, "bba", f"JR_{area}.pbn"), "w") as f:
        f.write("\n".join(out) + "\n")
    return n


def write_status(L, st):
    tmp = os.path.join(L.ben, "status.json.tmp")
    with open(tmp, "w") as f:
        json.dump(st, f, indent=1)
    os.replace(tmp, os.path.join(L.ben, "status.json"))


def cmd_ben(a, spec):
    L = Layout(a, spec)
    areas = L.areas(a)
    for ar in areas:
        if not os.path.exists(L.set_path(ar)):
            sys.exit(f"{L.set_path(ar)}: run `judgment_ref.py select` first")
    os.makedirs(L.runs, exist_ok=True)
    rbb = find_rbb()
    totals = {ar: read_pbn_boards(L.set_path(ar)) for ar in areas}
    benspec = f"ben:config={spec['ben']}"
    t0 = time.time()
    st = {"state": "running", "started": time.strftime("%Y-%m-%d %H:%M:%S"), "ben_id": L.ben_id,
          "spec_version": spec["version"], "total": sum(totals.values()),
          "areas": {ar: {"total": totals[ar], "done": count_lines(os.path.join(L.runs, ar, "boards.jsonl")),
                         "state": "waiting"} for ar in areas}}
    base_done = sum(v["done"] for v in st["areas"].values())
    stop = threading.Event()
    first = {}

    def tick():
        while not stop.wait(20):
            for ar in areas:
                if st["areas"][ar]["state"] == "running":
                    st["areas"][ar]["done"] = count_lines(os.path.join(L.runs, ar, "boards.jsonl"))
            done = sum(v["done"] for v in st["areas"].values())
            el = time.time() - t0
            new = done - base_done
            st["done"], st["elapsed_s"] = done, round(el)
            if new > 0:  # the pace counts from the first board, not the wait in the CPU gate
                first.setdefault("t", time.time() - 20)
                el = time.time() - first["t"]
                eta = (st["total"] - done) * el / new
                st["eta"] = time.strftime("%Y-%m-%d %H:%M", time.localtime(time.time() + eta))
                st["s_per_board"] = round(el / new, 2)
            write_status(L, st)

    write_status(L, st)
    th = threading.Thread(target=tick, daemon=True)
    th.start()
    env = dict(os.environ)
    try:
        for ar in areas:
            run = os.path.join(L.runs, ar)
            a_st = st["areas"][ar]
            a_st["state"] = "running"
            cmd = [os.path.join(ROOT, "cpu-gate.sh"), "-c", "4", sys.executable, os.path.join(HERE, "match.py"),
                   "--run", run, "--a", benspec, "--b", benspec, "--pbn", L.set_path(ar),
                   "--workers", "4", "--scoring", spec["scoring"], "--resume", "--rbb", rbb,
                   "--ben", L.ben_dir, "--dd-cache", os.path.join(MAIN, ".rbb-cache", "dd.jsonl")]
            if a.limit:
                cmd += ["--limit", str(a.limit)]
            os.makedirs(run, exist_ok=True)
            if (not a.limit and count_lines(os.path.join(run, "boards.jsonl")) >= totals[ar]
                    and os.path.exists(os.path.join(L.pbs, "bba", f"JR_{ar}.pbn"))):
                a_st.update(done=totals[ar], state="done")  # complete: BEN is asked nothing
                log(f"{ar}: already complete")
                continue
            with open(os.path.join(run, "ben.log"), "a") as lf:
                rc = subprocess.call(cmd, stdout=lf, stderr=lf, env=env, cwd=ROOT)
            a_st["done"] = count_lines(os.path.join(run, "boards.jsonl"))
            a_st["state"] = "done" if rc == 0 else f"match.py exited {rc}"
            if rc == 0:
                a_st["pbs_boards"] = write_pbs(L, ar, run, spec)
            log(f"{ar}: {a_st['done']}/{a_st['total']} boards, {a_st['state']}")
            write_status(L, st)
    finally:
        stop.set()
        bad = [ar for ar in areas if st["areas"][ar]["state"] != "done"]
        st["state"] = "finished" if not bad else "incomplete: " + ", ".join(bad)
        st["finished"] = time.strftime("%Y-%m-%d %H:%M:%S")
        write_status(L, st)
    print(f"BEN {L.ben_id}: {st['state']}; PBS in {L.pbs}")
    return 1 if bad else 0


# ---------------------------------------------------------------- report

PAR_CLASSES = ["at_par", "short_of_slam", "short_of_game", "short_level", "wrong_strain", "overbid",
               "did_not_compete", "no_sacrifice", "doubling_only", "passed_out"]


def canon_calls(x, which):
    import errors_p
    return [errors_p.canon(c) for c in x["ours" if which == "ours" else "reference"]]


def sides_of(calls, dealer):
    """[(index, level, strain, side)] of the bids of an auction."""
    out = []
    for i, c in enumerate(calls):
        if c[:1].isdigit():
            seat = (SEATS.index(dealer) + i) % 4
            out.append((i, int(c[0]), c[1:], "NS" if seat % 2 == 0 else "EW"))
    return out


def reached(area, calls, dealer):
    """Did this auction reach the area's decision (the sanity check of the design: a low share means the
    condition misses its decision; it filters nothing)."""
    b = sides_of(calls, dealer)
    ns = [t for t in b if t[3] == "NS"]
    ew = [t for t in b if t[3] == "EW"]
    if area == "slam":
        return any(t[1] >= 5 for t in ns)
    if area == "game":
        return any(t[1] >= 3 or (t[1] >= 2 and t[2] == "NT") for t in ns)
    if area == "compete":
        return bool(ns and ew)
    if area == "balance":
        return bool(ns and ew and ew[0][0] < ns[0][0])
    if area == "preempt":
        prev = 0
        for i, lv, st, sd in b:
            if st != "NT" and (lv - prev >= 2 or (prev == 0 and lv >= 2)) and 2 <= lv <= 4 and not (lv == 2 and st == "C" and prev == 0):
                return True
            prev = lv
        return False
    if area == "sacrifice":
        return bool(ns and ew and any(t[1] >= 4 and t[2] != "NT" and t[0] > ew[0][0] for t in ns))
    if area == "penalty":
        return "X" in calls
    return False


def board_errors(x, which, score):
    """(focal, whole): the focal role's errors in IMPs and the whole table's. Contract errors p-weighted,
    doubling errors at the full gap (compare's own)."""
    import errors_diff
    r = errors_diff.p_contract_errors(x, which)
    full = (x.get("par") or {}).get(f"{which}_errors")
    if r is None or full is None:
        return None
    e = {"contract": r, "doubling": full["doubling"]}
    focal = sum(e[k]["NS EW".split().index(s)] for k, s in score)
    return focal, sum(r) + sum(full["doubling"])


def mean_se(xs):
    n = len(xs)
    if n == 0:
        return 0.0, 0.0
    m = sum(xs) / n
    if n < 2:
        return m, 0.0
    v = sum((x - m) ** 2 for x in xs) / (n - 1)
    return m, math.sqrt(v / n)


def score_boards(boards, spec, areas):
    """results per area from a compare JSON's boards."""
    import errors_diff
    errors_diff.set_p_model(spec["p_model"])
    res = {}
    for ar in areas:
        score = spec["area"][ar]["score"]
        rows = [x for x in boards if x["scenario"] == f"JR_{ar}"]
        gain, whole, halves = [], [], [[], []]
        cls = {"ours": collections.Counter(), "reference": collections.Counter()}
        foc = {"ours": [], "reference": []}
        who = {"ours": [], "reference": []}
        reach = [0, 0, 0]
        differ = same = 0
        for x in rows:
            eo, er = board_errors(x, "ours", score), board_errors(x, "reference", score)
            for w in ("ours", "reference"):
                c = (x["par"] or {}).get(f"{w}_class") or {}
                cls[w][c.get("class") or "unclassified"] += 1
            co, cr = canon_calls(x, "ours"), canon_calls(x, "reference")
            ro, rr = reached(ar, co, x["dealer"][0]), reached(ar, cr, x["dealer"][0])
            reach[0] += ro
            reach[1] += rr
            reach[2] += (ro or rr)
            if x["our_contract"] == x["reference_contract"]:
                same += 1
            else:
                differ += 1
            if eo is None or er is None:
                continue
            g = er[0] - eo[0]  # BEN's focal errors minus Rusty's: positive, Rusty is better
            gain.append(g)
            whole.append(er[1] - eo[1])
            try:
                halves[int(x["board"]) % 2].append(g)
            except ValueError:
                halves[0].append(g)
            foc["ours"].append(eo[0])
            foc["reference"].append(er[0])
            who["ours"].append(eo[1])
            who["reference"].append(er[1])
        n = len(gain)
        m, se = mean_se(gain)
        hm = [mean_se(h)[0] for h in halves]
        res[ar] = {
            "n": n, "boards": len(rows), "differ": differ, "same": same,
            "focal": spec["area"][ar]["score"],
            "rusty_errors": round(sum(foc["ours"]) / n, 4) if n else None,
            "ben_errors": round(sum(foc["reference"]) / n, 4) if n else None,
            "gain": round(m, 4), "se": round(se, 4), "z": round(m / se, 2) if se else 0.0,
            "halves": [round(h, 4) for h in hm], "halves_n": [len(h) for h in halves],
            "halves_agree": (hm[0] > 0 and hm[1] > 0) or (hm[0] < 0 and hm[1] < 0),
            "whole_rusty": round(sum(who["ours"]) / n, 4) if n else None,
            "whole_ben": round(sum(who["reference"]) / n, 4) if n else None,
            "whole_gain": round(sum(whole) / n, 4) if n else None,
            "shares": {w: {k: round(v / len(rows), 4) for k, v in sorted(cls[w].items())} for w in cls} if rows else {},
            "reach": {"rusty": round(reach[0] / len(rows), 3), "ben": round(reach[1] / len(rows), 3),
                      "either": round(reach[2] / len(rows), 3)} if rows else {},
        }
    return res


def render(res, spec, ben_id):
    out = [f"BEN judgment reference, spec v{spec['version']}, BEN {ben_id}, Rusty {spec['rusty_card']}, "
           f"{spec['scoring']}, p-model {spec['p_model']}",
           "Focal errors, IMPs a board (contract p-weighted, doubling full gap). gain = BEN's errors minus "
           "Rusty's: positive means Rusty is better.", "",
           f"{'area':<10}{'n':>6}{'Rusty':>8}{'BEN':>8}{'gain':>8}{'+-se':>7}{'even':>8}{'odd':>8}  "
           f"{'whole gain':>10}{'differ':>8}{'reach':>7}", ""]
    for ar, r in res.items():
        flag = "" if r["halves_agree"] else "  halves disagree"
        out.append(f"{ar:<10}{r['n']:>6}{r['rusty_errors']:>8.3f}{r['ben_errors']:>8.3f}{r['gain']:>+8.3f}"
                   f"{r['se']:>7.3f}{r['halves'][0]:>+8.3f}{r['halves'][1]:>+8.3f}  {r['whole_gain']:>+10.3f}"
                   f"{r['differ'] / max(1, r['boards']):>8.0%}{r['reach'].get('either', 0):>7.0%}{flag}")
    out += ["", "Par-class shares (boards): Rusty / BEN"]
    top = sorted({k for r in res.values() for w in r["shares"].values() for k in w},
                 key=lambda k: (PAR_CLASSES.index(k) if k in PAR_CLASSES else 99, k))
    out.append(f"{'area':<10}" + "".join(f"{k[:13]:>14}" for k in top))
    for ar, r in res.items():
        out.append(f"{ar:<10}" + "".join(
            f"{r['shares']['ours'].get(k, 0):>7.0%}/{r['shares']['reference'].get(k, 0):<5.0%}" for k in top))
    out += ["", "Reach rate (share of boards where Rusty / BEN reached the area's decision):"]
    for ar, r in res.items():
        out.append(f"  {ar:<10}Rusty {r['reach']['rusty']:.0%}  BEN {r['reach']['ben']:.0%}  either {r['reach']['either']:.0%}")
    return "\n".join(out)


def run_compare(a, spec, L, areas):
    os.makedirs(L.report, exist_ok=True)
    out = os.path.join(L.report, "compare.json")
    if a.reuse and os.path.exists(out):
        return out
    for ar in areas:
        if not os.path.exists(os.path.join(L.pbs, "bba", f"JR_{ar}.pbn")):
            sys.exit(f"no BEN table for {ar}: run `judgment_ref.py ben` first")
    cmd = [os.path.join(ROOT, "cpu-gate.sh"), "-c", "4", find_rbb(), "compare", "--pbs", L.pbs,
           *[f"JR_{ar}" for ar in areas], "--par-all", "--json", out, *rules_args()]
    log(" ".join(cmd))
    subprocess.run(cmd, check=True, cwd=ROOT, stdout=subprocess.DEVNULL)
    return out


def cmd_report(a, spec):
    if a.p_model:
        spec["p_model"] = a.p_model
    L = Layout(a, spec)
    areas = L.areas(a)
    path = run_compare(a, spec, L, areas)
    boards = json.load(open(path))["boards"]
    res = score_boards(boards, spec, areas)
    text = render(res, spec, L.ben_id)
    print(text)
    doc = {"spec_version": spec["version"], "ben_id": L.ben_id, "rusty_card": spec["rusty_card"],
           "scoring": spec["scoring"], "p_model": spec["p_model"], "rules": os.environ.get("JR_RULES"),
           "date": time.strftime("%Y-%m-%d"), "areas": res}
    for d in (L.report, L.base):
        with open(os.path.join(d, "results.json"), "w") as f:
            json.dump(doc, f, indent=1)
    with open(os.path.join(L.report, "report.txt"), "w") as f:
        f.write(text + "\n")
    log(f"results.json in {L.report}")


def cmd_diverge(a, spec):
    import errors_diff  # noqa: F401
    if not a.area:
        sys.exit("diverge needs an AREA")
    if a.p_model:
        spec["p_model"] = a.p_model
    a.areas = a.area
    L = Layout(a, spec)
    path = run_compare(argparse.Namespace(reuse=True), spec, L, [a.area])
    boards = [x for x in json.load(open(path))["boards"] if x["scenario"] == f"JR_{a.area}"]
    import errors_diff as ed
    ed.set_p_model(spec["p_model"])
    score = spec["area"][a.area]["score"]
    rows = []
    for x in boards:
        if x["our_contract"] == x["reference_contract"]:
            continue
        eo, er = board_errors(x, "ours", score), board_errors(x, "reference", score)
        if eo is None or er is None:
            continue
        rows.append((er[0] - eo[0], x))
    rows.sort(key=lambda t: -abs(t[0]))
    print(f"{a.area}: {len(rows)} of {len(boards)} boards differ; the {min(a.top, len(rows))} largest focal gaps "
          f"(gain > 0: Rusty better)\n")
    for g, x in rows[:a.top]:
        co, cr = canon_calls(x, "ours"), canon_calls(x, "reference")
        i = x.get("first_divergence")
        if i is None:
            i = next((k for k, (p, q) in enumerate(zip(co, cr)) if p != q), min(len(co), len(cr)))
        seat = SEATS[(SEATS.index(x["dealer"][0]) + i) % 4]
        rule = (x.get("our_rules") or [])[i] if i < len(x.get("our_rules") or []) else "-"
        rule = rule.replace(ROOT, "").split("/rules/")[-1]
        print(f"board {x['board']}  gain {g:+.2f}  vul {x['vul']}  dealer {x['dealer'][0]}  seat {seat} at call {i + 1}")
        print(f"  deal   {x['deal']}")
        print(f"  Rusty  {' '.join(co)}  -> {x['our_contract']}")
        print(f"  BEN    {' '.join(cr)}  -> {x['reference_contract']}")
        print(f"  first difference: Rusty {co[i] if i < len(co) else '-'} ({rule}), "
              f"BEN {cr[i] if i < len(cr) else '-'}")
        p = x.get("par") or {}
        print(f"  par {p.get('par_contract')}  Rusty ns {p.get('ours_ns')}  BEN ns {p.get('reference_ns')}")
        ex = subprocess.run([find_rbb(), "explain-auction", "-a", " ".join(co[:i + 1]), "-d", x["dealer"][0],
                             "-c", spec["rusty_card"], "--deal", x["deal"], *rules_args()],
                            capture_output=True, text=True, cwd=ROOT)
        lines = (ex.stdout or ex.stderr).strip().splitlines()
        print("  explain-auction (Rusty's auction through its call):")
        for l in lines[-8:]:
            print("    " + l[:200])
        print()


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cmd", choices=["select", "ben", "report", "diverge"])
    ap.add_argument("area", nargs="?", help="diverge: the area")
    ap.add_argument("--root", default=DEFAULT_ROOT, help="cache root (default: the main checkout's .rbb-cache/judgment-ref)")
    ap.add_argument("--areas", help="comma-separated areas (default: all)")
    ap.add_argument("--ben-dir", help="BEN's source (default: .rbb-cache/ben/ben-0.9.0.5)")
    ap.add_argument("--per-area", type=int, help="select: K deals an area instead of the spec's counts (checks)")
    ap.add_argument("--limit", type=int, help="ben: play only the first N boards of each set")
    ap.add_argument("--reuse", action="store_true", help="report: reuse the last compare JSON")
    ap.add_argument("--top", type=int, default=30)
    ap.add_argument("--p-model", help="report: a doubling model profile (default: the spec's)")
    a = ap.parse_args()
    spec = load_spec()
    if a.cmd == "select":
        return cmd_select(a, spec)
    if a.cmd == "ben":
        return cmd_ben(a, spec)
    if a.cmd == "report":
        return cmd_report(a, spec)
    return cmd_diverge(a, spec)


if __name__ == "__main__":
    sys.exit(main())
