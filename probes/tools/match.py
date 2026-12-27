#!/usr/bin/env python3
"""A two-table bidding match between two robots on the same deals, seats
swapped, scored at double dummy.

    probes/tools/match.py --run DIR [--a rusty:card=21GF-GIB] [--b ben:config=GIB-BBO]
        [--count 200 --seed 1 | --pbn FILE | --pavlicek START --count N]
        [--workers 4] [--limit N] [--resume] [--scoring IMP]
    probes/tools/match.py --run DIR --summary          # the summary again
    probes/tools/match.py --run DIR --bench B [--bench-workers 1] [--bench-positions 300]
    probes/tools/match.py --run DIR --bench-diff A [--bench-robot SPEC] [--rbb BIN]
        [--bench-ref FILE] [--bench-out FILE] [--bench-workers 4]

Table 1 seats robot A North-South and B East-West; table 2 seats B
North-South and A East-West. Every call is asked of the robot at that
seat, one position at a time (hand, auction, dealer, vulnerability), so
the robots interleave call by call and neither sees the other's hands.
Each table's contract is scored at its double-dummy result; A's score on
a board is table 1's North-South score minus table 2's.

**Robots.** A spec is `kind[:key=value,...]`:

- `rusty`: `rbb call --batch` (this checkout's release binary, else the
  main checkout's, unless `--rbb`; a build from before 2026-11-28 holds its
  answers until stdin closes and hangs here), `card=` a stock card name
  (the pack's cards/json/, else cards/bbsa/: stock_cards.py), `ben:NAME` (BEN's EPBot card: cards/bbsa/BEN-NAME.bbsa,
  else BEN's tree) or a path (default 21GF-GIB), `rules=` a rules path.
  Rusty reads both sides by that card, unless `their=CARD` names the
  opponents'. `meanings` passes the opponents' explanations as announced
  meanings. `tuning=P` plays tuning profile P (`--tuning`; the card's own
  `metadata.tuning` otherwise), `their_tuning=Q` the opponents'.
- `ben`: BEN through `ben_bid.py --worker` answering single positions,
  `config=` (default GIB-BBO), `fast` (no search), `set=section.key=value`
  (repeatable, `;`-separated).
- `bba`: BBA (EPBot) through `bba-cli`, a process a call (~50 ms) with the
  calls so far as `--auction-prefix`; `card=` a .bbsa (cards/bbsa/NAME or a path), `their=`
  the opponents', `cards=` a pack checkout, `cli=`; cached by the .bbsa bytes and the binary's version.
- `mixed:SPEC1+SPEC2`: a partnership of two different robots, SPEC1 in the
  North or East seat and SPEC2 in South or West, each call asked of the
  robot in that seat (`mixed:brill:url=local,system=GIB-BBO+rusty:card=Brill-GIB-BBO,meanings`);
  each call's record carries `who`. Gaps between partners:
  `brill_partner_gaps.py`.
- `rustyadv`: Rusty with BEN as an adviser (ben-adviser-study, 2026-12-10;
  measurement only): the `rusty` options plus `adviser=` (BEN config,
  default BEN-21GF), `mode=edge` and `gap=`; see RustyAdvised.
- `brill`: Brill's `GET /bid`. `url=local` (http://localhost:5200) or
  `url=URL`: the local container of Thorvald's private image (test use
  only; `scripts/brill-local.sh start`), `--workers` requests at once and
  no rate limit; the container's CPU is the grant's, so run under
  `./cpu-gate.sh -c N` with `--workers N`. The container's memory grows
  until Colima's 4 GiB VM OOM-kills it (about 4,100 boards at 4 workers,
  2026-12-05): for long runs, restart it every 3,000 boards (`--limit N
  --resume` in steps; failed boards are not recorded, so a resume replays
  them). Without `url`, the public
  service, one request a second whatever `--workers` says. `system=`
  (ourSystem: Brill-21GF, GIB-BBO), `their=` (theirSystem), `meanings`
  (the opponents' explanations as `meanings`). Its answers are cached
  like BEN's, under the image digest (local) or the service's /version
  (public): `brill-local-<digest>` / `brill-public-<version>`.

A robot is a class with `start(workers)`, `call(position) -> dict` and
`stop()`; add one to ROBOTS (bba-cli, WBridge5 later).
Every robot gets `--workers` processes, and `--workers` boards are bid at
once.

**Deals.** `--count N --seed S`: random deals from `rbb deal run` (an
unconstrained script, the standard dealer and vulnerability rotation).
`--pbn FILE`: a PBN's deals, dealers and vulnerability. `--pavlicek START
--count N`: N consecutive records of Richard Pavlicek's solved-deal library
(`../rpdd-library/rpdd.zrd`, or `--zrd`) from record START, as the dealer3
web page reads it from a starting position; board k (from 1) gets the
standard rotation. Double dummy and par come from `rbb dd` (cached in the
main checkout's `.rbb-cache/dd.jsonl`).

**Run directory** (a rerun reuses it): `match.json` (settings), `deals.pbn`,
`dd.jsonl`, `boards.jsonl` (one line per finished board, appended as it
finishes), `match.pbn` (both tables, explanations of alerted calls as
notes), `summary.json` / `summary.txt`, `bench-*.json`, `logs/`.
`--resume` keeps the boards already played and plays the rest; without it
the boards are played again. The deals are dealt once and kept.

**Answer cache.** A deterministic robot (BEN; `deterministic = True` on
its class) answers from a persistent cache when it has seen the position
before: `.rbb-cache/match/answers/<robot-id>.jsonl` in the main checkout,
one JSON line per position, appended (under a file lock, so concurrent
workers and runs may share it). The key holds everything that can change
the answer: the robot's identity (`cache_ident`: for BEN its source path,
config, `fast` and `set=`), the full deal, dealer, vulnerability, scoring,
the seat and the auction so far (BEN is not passed the explanations, so
they are not in its key). A line keeps the call, alert, explanation and
the original ms. Rusty is never cached: its rules change between runs. A
cached robot starts its workers only on its first miss. `--no-cache`
bypasses the cache; `--verify-cache N` asks N random cached positions live
and exits nonzero on any difference; `--warm-cache RUN...` fills it from
earlier runs' boards.jsonl (positions of a run whose robot spec and
scoring match). The summary reports cached and asked calls apart, and the
latency figures cover only the calls asked live (`--bench` never uses the
cache). With BEN answered from the cache only Rusty is live, so more
workers pay: 10,000 Pavlicek boards took 310 s at `--workers 4` and 192 s
at 10, against 8,349 s live (2026-12-05).

**Summary.** IMPs a board to A with a 95% interval (boards are paired by
construction: one number a board), even and odd boards apart; a
matchpoint-style figure (each board a two-table top: win, tie, loss);
the boards by kind of difference (the contracts: same contract and the
doubling differs; another declaring side; another strain; the same strain
across the game or slam line; the level within a tier; the same contract
by the other hand); each robot's contract and doubling errors
(`brill_report.table_errors`, a port of `par::table_errors`); at the
first call where the tables part, both robots faced the same position (same
seat, hand and auction), so the record keeps both calls and the errors of
that seat's side at each table, the verdict of CLAUDE.md's "only the side
bidding the change". Response time per robot: per call as the harness
measures it (request written to answer read; worker start-up apart),
median, p90, max and calls a second; `--bench` replays a robot's recorded
positions at a chosen worker count for latency at one worker (interactive
play) and throughput at several (batch matches), and checks the calls
come out the same.

**Identity check** (`--bench-diff A`, WORKFLOW 5a): replay every
recorded position of a robot (usually Rusty) with another binary
(`--rbb`), rules or options (`--bench-robot`, a full spec; default the
run's own), and list each position whose call, alert, explanation or
reading of the call before differs from the run, or from an earlier
replay's answers (`--bench-ref`: replay once with the base rules, then
compare the change against that). Exit 1 on any difference. BEN is
never asked: when every Rusty answer is the same, so is the match.
Run it under `./cpu-gate.sh -c N` with `--bench-workers N`.
"""

import argparse
import fcntl
import hashlib
import json
import math
import os
import queue
import random
import subprocess
import sys
import threading
import time
import urllib.parse
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import brill_local  # noqa: E402
import brill_report as br  # noqa: E402
from ben_bid import hands_nesw  # noqa: E402

BRILL_UA = "rusty-bidding-bot match.py (rick.wilson.ca@gmail.com)"
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
import stock_cards  # noqa: E402
# The main checkout (a worktree lives at MAIN/.claude/worktrees/NAME).
MAIN = ROOT.split(os.sep + ".claude" + os.sep + "worktrees" + os.sep)[0]
GITHUB = os.path.dirname(MAIN)
SEATS = "NESW"
STRAINS = "CDHSN"
VULS = ["None", "NS", "EW", "All", "NS", "EW", "All", "None",
        "EW", "All", "None", "NS", "All", "None", "NS", "EW"]
VUL_NORM = {"none": "None", "love": "None", "-": "None", "ns": "NS", "n-s": "NS",
            "ew": "EW", "e-w": "EW", "all": "All", "both": "All", "b": "All"}
KINDS = [("same", "same contract"),
         ("doubling", "doubling only"),
         ("declarer", "same contract, other hand"),
         ("competition", "declaring side"),
         ("strain", "strain"),
         ("game", "game vs part score"),
         ("slam", "slam vs game or less"),
         ("level", "level within tier")]


def log(*a):
    print(*a, file=sys.stderr, flush=True)


# ---------------------------------------------------------------- auctions

def bid_rank(call):
    return (int(call[0]) - 1) * 5 + STRAINS.index(call[1]) if call[0].isdigit() else -1


def legal(call, calls):
    """Is `call` (Pass, X, XX, 1C..7N) legal after `calls`?"""
    if call == "Pass":
        return True
    last = next(((i, c) for i, c in reversed(list(enumerate(calls))) if c != "Pass"), None)
    n = len(calls)
    if call == "X":
        return bool(last) and last[1][0].isdigit() and (n - last[0]) % 2 == 1
    if call == "XX":
        return bool(last) and last[1] == "X" and (n - last[0]) % 2 == 1
    if len(call) != 2 or call[0] not in "1234567" or call[1] not in STRAINS:
        return False
    top = max((bid_rank(c) for c in calls), default=-1)
    return bid_rank(call) > top


def over(calls):
    return len(calls) >= 4 and all(c == "Pass" for c in calls[-3:])


def contract_of(calls, dealer):
    """(level, strain, dbl, declarer) or None for a pass-out; dealer an index."""
    last, dbl, who = None, 0, None
    for i, c in enumerate(calls):
        if c == "X":
            dbl = 1
        elif c == "XX":
            dbl = 2
        elif c != "Pass":
            last, dbl, who = c, 0, (dealer + i) % 4
    if last is None:
        return None
    strain = last[1]
    decl = next((dealer + i) % 4 for i, c in enumerate(calls)
                if c[0].isdigit() and c[1] == strain and (dealer + i) % 2 == who % 2)
    return (int(last[0]), strain, dbl, SEATS[decl])


def fmt_contract(c):
    if c is None:
        return "Pass"
    return f"{c[0]}{c[1]}{['', 'X', 'XX'][c[2]]} {c[3]}"


def tier(c):
    if c[0] >= 6:
        return 2
    return 1 if c[0] >= {"N": 3, "S": 4, "H": 4, "D": 5, "C": 5}[c[1]] else 0


def side(c):
    return None if c is None else ("NS" if c[3] in "NS" else "EW")


def kind_of(c1, c2):
    """The kind of difference between the two tables' contracts."""
    if c1 == c2:
        return "same"
    if c1 and c2 and c1[:2] == c2[:2] and side(c1) == side(c2):
        return "doubling" if c1[2] != c2[2] else "declarer"
    if side(c1) != side(c2):
        return "competition"
    if c1[1] != c2[1]:
        return "strain"
    t1, t2 = tier(c1), tier(c2)
    if t1 != t2:
        return "slam" if max(t1, t2) == 2 else "game"
    return "level"


# ---------------------------------------------------------------- robots

class Pool:
    """Worker processes speaking JSON lines; `ask` checks one out."""

    def __init__(self, label, argv, n, log_dir, hello=None, env=None):
        self.label, self.argv, self.n, self.log_dir = label, argv, n, log_dir
        self.hello, self.env = hello, env
        self.free = queue.Queue()
        self.startup_s, self.restarts, self.rss_mb = [], 0, 0
        self.lock = threading.Lock()
        self.count = 0

    def spawn(self):
        with self.lock:
            k = self.count
            self.count += 1
        err = open(os.path.join(self.log_dir, f"{self.label}-{k}.err"), "w")
        t = time.time()
        p = subprocess.Popen(self.argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=err,
                             text=True, bufsize=1, env=self.env)
        p.err = err
        if self.hello:
            self.hello(p)
        with self.lock:
            self.startup_s.append(round(time.time() - t, 2))
        return p

    def start(self):
        out, errs = [], []

        def one():
            try:
                out.append(self.spawn())
            except Exception as e:  # noqa: BLE001
                errs.append(e)
        ts = [threading.Thread(target=one) for _ in range(self.n)]
        for th in ts:
            th.start()
        for th in ts:
            th.join()
        if errs:
            raise RuntimeError(f"{self.label}: {errs[0]}")
        for p in out:
            self.free.put(p)

    def ask(self, req):
        """(answer, seconds from request written to answer read)."""
        p = self.free.get()
        try:
            t = time.perf_counter()
            p.stdin.write(json.dumps(req) + "\n")
            p.stdin.flush()
            line = p.stdout.readline()
            secs = time.perf_counter() - t
            if not line:
                raise BrokenPipeError(f"{self.label}: worker died (see {self.log_dir})")
            return json.loads(line), secs
        except (BrokenPipeError, OSError):
            self.restarts += 1
            p.kill()
            p = self.spawn()
            raise
        finally:
            self.free.put(p)

    def stop(self):
        while not self.free.empty():
            p = self.free.get()
            try:
                p.stdin.close()
                p.wait(timeout=30)
            except Exception:  # noqa: BLE001
                p.kill()
            p.err.close()


class Robot:
    """A bidder. `call(pos)` takes {"hand": "S.H.D.C", "calls": [...],
    "dealer": "N", "vul": "None|NS|EW|All", "scoring": "IMP|MP"} and gives
    {"call", "alert", "explanation", "rule"?, "secs"}."""
    kind = None
    deterministic = False  # the same position always gets the same answer: cacheable

    def __init__(self, opts, args):
        self.opts, self.args = opts, args

    def cache_ident(self):
        """What, besides the position, decides the answer (a deterministic robot)."""
        raise NotImplementedError

    def start(self, workers, log_dir, threads=None):
        raise NotImplementedError

    def call(self, pos):
        raise NotImplementedError

    def stop(self):
        self.pool.stop()

    def mem_gb(self, workers):
        """The memory the robot's processes need at most with `workers`
        (for the CPU gate's memory admission, `--mem-estimate`)."""
        return 0.0

    def startup(self):
        return {"workers_s": self.pool.startup_s, "restarts": self.pool.restarts}


def card_path(card, args=None):
    """A stock card name (JSON then .bbsa, this checkout's: a stock card that also comes as card JSON plays the JSON, as
    `rbb -c NAME` does), `ben:NAME` (the EPBot card BEN's config consults:
    the stock card BEN-NAME (JSON or .bbsa),
    else BEN's tree, BBA/CC/NAME.bbsa), or a path."""
    # The pack's stock cards (stock_cards.py): this checkout's compiled-in
    # copy, or RBB_PACK_DIR's `cards/` when set.
    stock = [(stock_cards.card_dir("json"), ".json"), (stock_cards.card_dir("bbsa"), ".bbsa")]
    if card.startswith("ben:"):
        for d, ext in stock:
            p = os.path.join(d, "BEN-" + card[4:] + ext)
            if os.path.exists(p):
                return p
        ben = args.ben if args else os.path.join(MAIN, ".rbb-cache", "ben", "ben-0.9.0.5")
        return os.path.join(os.path.abspath(ben), "BBA", "CC", card[4:] + ".bbsa")
    for d, ext in stock:
        p = os.path.join(d, card + ext)
        if os.path.exists(p):
            return p
    return os.path.abspath(card)


class Rusty(Robot):
    kind = "rusty"

    @property
    def name(self):
        return (f"Rusty {self.opts.get('card', '21GF-GIB')}"
                + (f" tuning {self.opts['tuning']}" if self.opts.get("tuning") else "")
                + (f" vs {self.opts['their']}" if self.opts.get("their") else "")
                + (" +meanings" if self.opts.get("meanings") else ""))

    def start(self, workers, log_dir, threads=None):
        mine = card_path(self.opts.get("card", "21GF-GIB"), self.args)
        their = card_path(self.opts["their"], self.args) if self.opts.get("their") else None
        for c in (mine, their):
            if c and not os.path.exists(c):
                raise RuntimeError(f"no card {c}")

        def argv(ns, ew, ns_tuning=None, ew_tuning=None):
            a = [self.args.rbb, "call", "--batch", "-c", ns]
            if ew:
                a += ["--ew-card", ew]
            if self.opts.get("rules"):
                a += ["--rules", self.opts["rules"]]
            if ns_tuning:
                a += ["--ns-tuning", ns_tuning]
            if ew_tuning:
                a += ["--ew-tuning", ew_tuning]
            return a

        ours, theirs = self.opts.get("tuning"), self.opts.get("their_tuning")
        if not their:  # one card for both sides: one profile too
            theirs = ours

        def hello(p):  # the rules load at start; one position proves it is up
            p.stdin.write(json.dumps({"hand": "AKQ2.KJ3.Q42.A32", "id": "hello"}) + "\n")
            p.stdin.flush()
            if not json.loads(p.stdout.readline() or "{}").get("call"):
                raise RuntimeError("rbb call --batch did not answer")
        # `-c` is North-South's card and `--ew-card` East-West's: reading
        # the opponents by their own card takes a pool for each side.
        self.pool = Pool("rusty", argv(mine, their, ours, theirs), workers, log_dir, hello)
        self.pool.start()
        self.pool_ew = None
        if their:
            self.pool_ew = Pool("rusty-ew", argv(their, mine, theirs, ours), workers, log_dir, hello)
            self.pool_ew.start()

    def mem_gb(self, workers):
        # One engine per worker, and a second pool with their card; each
        # engine levels off at its cache budget (RBB_CACHE_MB) plus its
        # rules and tables (RUSTY_ENGINE_BASE_GB).
        engines = workers * (2 if self.opts.get("their") else 1)
        return engines * rusty_engine_gb()

    def stop(self):
        self.pool.stop()
        if self.pool_ew:
            self.pool_ew.stop()

    def call(self, pos):
        n = len(pos["calls"])
        seat = (SEATS.index(pos["dealer"]) + n) % 4
        req = {"hand": pos["hand"], "auction": " ".join(pos["calls"]), "dealer": pos["dealer"],
               "vul": pos["vul"], "scoring": pos["scoring"]}
        if self.opts.get("meanings") and pos.get("texts"):
            # The opponents' explanations as their announced meanings; a
            # partner's are never passed (the engine would not read them).
            req["meanings"] = [(t or "") if (n - i) % 2 == 1 else "" for i, t in enumerate(pos["texts"])]
        pool = self.pool_ew if (self.pool_ew and seat % 2 == 1) else self.pool
        d, secs = pool.ask(req)
        if d.get("error"):
            return {"error": d["error"], "secs": secs}
        return self.answer(req, d, secs, n)

    def answer(self, req, d, secs, n):
        call = call_str(d["call"])
        r = d.get("rule")
        out = {"call": call, "alert": d.get("alert") is not None, "explanation": d.get("explanation"),
               "rule": f"{r['module']} {r['file']}:{r['line']}" if r else None, "secs": secs}
        if req.get("meanings") and n:
            # How the engine heard right-hand opponent's call (the call just
            # made): every opponent's call is heard first by the next seat.
            steps = (d.get("auction") or {}).get("steps") or []
            if len(steps) >= n and req["meanings"][n - 1]:
                h = steps[n - 1].get("heard") or {"text": req["meanings"][n - 1]}
                out["heard"] = {k: v for k, v in h.items() if k != "text"}
        return out


class Ben(Robot):
    kind = "ben"
    deterministic = True  # checked: s7 and s8 agreed on all 101,439 shared positions

    def mem_gb(self, workers):
        return workers * 2.0  # a TensorFlow worker, estimated

    def cache_ident(self):
        sets = ";".join(s for s in (self.opts.get("set") or "").split(";") if s)
        ident = {"robot": "ben", "ben": os.path.realpath(self.args.ben),
                 "config": self.opts.get("config", "GIB-BBO"), "fast": bool(self.opts.get("fast")),
                 "set": sets}
        base = os.path.basename(os.path.realpath(self.args.ben))
        rid = ((base if base.startswith("ben") else f"ben-{base}") + f"-{ident['config']}"
               + ("-fast" if ident["fast"] else "")
               + (f"-set{hashlib.sha1(sets.encode()).hexdigest()[:8]}" if sets else ""))
        return rid, ident

    @property
    def name(self):
        return f"BEN {self.opts.get('config', 'GIB-BBO')}" + (" fast" if self.opts.get("fast") else "")

    def start(self, workers, log_dir, threads=None):
        a = self.args
        cpus = int(os.environ.get("RBB_CPUS") or max(1, (os.cpu_count() or 4) - 2))
        per = threads or max(1, cpus // workers)
        py = a.ben_python or os.path.join(os.path.dirname(os.path.abspath(a.ben)), "venv", "bin", "python")
        argv = [py, "-I", os.path.join(HERE, "ben_bid.py"), "--worker",
                "--config", self.opts.get("config", "GIB-BBO"), "--ben", a.ben,
                "--tf-threads", str(per), "--dds-threads", str(per)]
        sets = (["bidding.search_threshold=-1", "bidding.check_final_contract=False"]
                if self.opts.get("fast") else [])
        sets += [s for s in (self.opts.get("set") or "").split(";") if s]
        for kv in sets:
            argv += ["--set", kv]
        self.threads = per

        def hello(p):
            h = json.loads(p.stdout.readline() or "{}")
            if not h.get("ready"):
                raise RuntimeError("BEN worker did not start (see logs/)")
            self.pool.rss_mb = max(self.pool.rss_mb, h.get("rss_mb", 0))
        self.pool = Pool("ben", argv, workers, log_dir, hello)
        self.pool.start()

    def call(self, pos):
        req = {"hand": pos["hand"], "auction": [{"Pass": "PASS"}.get(c, c) for c in pos["calls"]],
               "dealer": pos["dealer"], "vul": {"NS": "N-S", "EW": "E-W", "All": "Both"}.get(pos["vul"], "None"),
               "mp": pos["scoring"] == "MP"}
        d, secs = self.pool.ask(req)
        self.pool.rss_mb = max(self.pool.rss_mb, d.get("rss_mb", 0))
        if d.get("error"):
            return {"error": d["error"], "secs": secs}
        return {"call": d["call"], "alert": d.get("alert", False), "explanation": d.get("explanation"),
                "secs": secs, "worker_secs": d.get("secs")}


class _HttpPool:
    """Stands in for a worker pool: a bound on concurrent requests."""
    rss_mb = 0
    restarts = 0

    def __init__(self):
        self.startup_s = []

    def stop(self):
        pass


class Brill(Robot):
    """Brill's `GET /bid` (seat API encodings: rusty-seat-service
    docs/seat-api.txt §3). `url=` a local container
    (`scripts/brill-local.sh start`; `url=local` is http://localhost:5200):
    `--workers` requests at once, no rate limit. Without `url` the public
    service: one request at a time, at most one a second, whatever
    `--workers` says (a guest on Thorvald's server)."""
    kind = "brill"
    deterministic = True  # cached by the image digest (local) or /version (public)

    def __init__(self, opts, args):
        super().__init__(opts, args)
        u = opts.get("url") or brill_local.PUBLIC
        self.url = (brill_local.LOCAL_DEFAULT if u == "local" else u).rstrip("/")
        self.public = brill_local.is_public(self.url)
        self.last, self.rate = 0.0, threading.Lock()

    def cache_ident(self):
        ident = {"robot": "brill", "system": self.opts.get("system", ""), "their": self.opts.get("their", ""),
                 "meanings": bool(self.opts.get("meanings"))}
        if self.public:
            with urllib.request.urlopen(urllib.request.Request(
                    self.url + "/version", headers={"User-Agent": BRILL_UA}), timeout=30) as r:
                ver = json.loads(r.read())["version"]
            ident["version"] = ver
            rid = "brill-public-" + ver.split("+")[-1].replace("/", "_")
        else:
            brill_local.require_up(self.url)
            d = brill_local.image_digest()
            ident["digest"] = d
            rid = "brill-local-" + d.split(":")[-1][:12]
        extra = {k: v for k, v in ident.items() if k in ("system", "their") and v}
        if extra or ident["meanings"]:
            rid += "-" + hashlib.sha1(json.dumps([extra, ident["meanings"]], sort_keys=True).encode()).hexdigest()[:8]
        return rid, ident

    @property
    def name(self):
        return ("Brill" + (f" {self.opts['system']}" if self.opts.get("system") else "")
                + (" (local)" if not self.public else " (public)")
                + (" +meanings" if self.opts.get("meanings") else ""))

    def start(self, workers, log_dir, threads=None):
        if not self.public:
            brill_local.require_up(self.url)
        self.sem = threading.Semaphore(1 if self.public else workers)
        self.pool = _HttpPool()

    def call(self, pos):
        n = len(pos["calls"])
        seat = SEATS[(SEATS.index(pos["dealer"]) + n) % 4]
        q = {"hand": br.sorted_hand(pos["hand"]),
             "ctx": "".join({"Pass": "--", "X": "Db", "XX": "Rd"}.get(c) or c for c in pos["calls"]),
             "dealer": pos["dealer"], "seat": seat, "vul": pos["vul"], "matchtype": pos["scoring"],
             "details": "false"}
        if self.opts.get("system"):
            q["ourSystem"] = self.opts["system"]
        if self.opts.get("their"):
            q["theirSystem"] = self.opts["their"]
        if self.opts.get("meanings") and pos.get("texts"):
            q["meanings"] = json.dumps([(t or "") if (n - i) % 2 == 1 else "" for i, t in enumerate(pos["texts"])])
        url = self.url + "/bid?" + urllib.parse.urlencode(q)
        req = urllib.request.Request(url, headers={"User-Agent": BRILL_UA, "Accept": "application/json"})
        with self.sem:
            if self.public:
                with self.rate:
                    wait = self.last + 1.0 - time.time()
                    if wait > 0:
                        time.sleep(wait)
                    self.last = time.time()
            t = time.perf_counter()
            try:
                with urllib.request.urlopen(req, timeout=120) as r:
                    d = json.loads(r.read())
            except (OSError, ValueError) as e:
                return {"error": f"Brill: {e}", "secs": time.perf_counter() - t}
            secs = time.perf_counter() - t
        call = br.norm_call(d["bid"].replace("--", "P").replace("Db", "X").replace("Rd", "XX"))
        if call is None:
            return {"error": f"Brill: unreadable call {d['bid']!r}", "secs": secs}
        call = call[:-1] if call.endswith("NT") else call  # 1N, as the harness spells it
        return {"call": call, "alert": bool(d.get("alert") or d.get("artificial")),
                "explanation": d.get("explanation"), "rule": d.get("ruleSet"), "secs": secs}


class Bba(Robot):
    """BBA (EPBot) through `bba-cli`, a black box. One process a call (~50 ms):
    the deal as a one-board PBN, `--auction-prefix` the calls so far (EPBot
    resumes normal bidding after it), `--all-meanings`; the answer is the
    call after the prefix and its note. Options: `card=` a .bbsa (a stock
    name in cards/bbsa/ or a path; default 21GF-DEFAULT), `their=` the
    opponents' .bbsa (default the same), `cards=` a pack checkout to find them in, `cli=` the binary (default the
    installed /Applications/Bridge Utilities/bba-cli). The explanation is
    EPBot's meaning of the call as its note gives it ("short | ranges");
    a call counts as alerted when it has a short meaning that is not just an
    HCP range. Deterministic: cached by card, opponents' card and the binary."""
    kind = "bba"
    deterministic = True
    CLI = "/Applications/Bridge Utilities/bba-cli"

    def _cli(self):
        return self.opts.get("cli") or self.CLI

    def _card(self, name):
        # a name: cards/bbsa/NAME.bbsa of `cards=` (a pack checkout), this
        # checkout, the main one, or the sibling pack; else a path
        roots = [self.opts["cards"]] if self.opts.get("cards") else []
        roots += [ROOT, MAIN, os.path.join(GITHUB, "bridge-common-conventions")]
        for d in dict.fromkeys(roots):
            p = os.path.join(d, "cards", "bbsa", name + ".bbsa")
            if os.path.exists(p):
                return p
        return os.path.abspath(name)

    def cache_ident(self):
        mine = self._card(self.opts.get("card", "21GF-DEFAULT"))
        their = self._card(self.opts.get("their") or self.opts.get("card", "21GF-DEFAULT"))

        def sha(p):
            with open(p, "rb") as f:
                return hashlib.sha1(f.read()).hexdigest()[:12]
        ver = subprocess.run([self._cli(), "--version"], capture_output=True, text=True).stdout.strip()
        ident = {"robot": "bba", "cli": ver, "card": sha(mine), "their": sha(their)}
        rid = "bba-" + os.path.basename(mine)[:-5] + "-" + ident["card"][:6] \
            + ("" if their == mine else "-vs-" + ident["their"][:6])
        return rid, ident

    @property
    def name(self):
        return f"BBA {self.opts.get('card', '21GF-DEFAULT')}" + (
            f" vs {self.opts['their']}" if self.opts.get("their") else "")

    def start(self, workers, log_dir, threads=None):
        self.mine = self._card(self.opts.get("card", "21GF-DEFAULT"))
        self.their = self._card(self.opts.get("their") or self.opts.get("card", "21GF-DEFAULT"))
        for c in (self.mine, self.their):
            if not os.path.exists(c):
                raise RuntimeError(f"no card {c}")
        if not os.path.exists(self._cli()):
            raise RuntimeError(f"no bba-cli at {self._cli()}")
        self.pool = _HttpPool()
        self.sem = threading.Semaphore(workers)
        self.tmp = os.path.join(log_dir, "bba-tmp")
        os.makedirs(self.tmp, exist_ok=True)

    def call(self, pos):
        import tempfile
        n = len(pos["calls"])
        seat = (SEATS.index(pos["dealer"]) + n) % 4
        ns, ew = (self.mine, self.their) if seat % 2 == 0 else (self.their, self.mine)
        # the table's cards by side: our card for the side that is asking
        vul = {"NS": "NS", "EW": "EW", "All": "Both"}.get(pos["vul"], "None")
        with self.sem, tempfile.TemporaryDirectory(dir=self.tmp) as d:
            inp, out = os.path.join(d, "in.pbn"), os.path.join(d, "out.pbn")
            with open(inp, "w") as f:
                f.write(f'[Event ""]\n[Board "1"]\n[Dealer "{pos["dealer"]}"]\n'
                        f'[Vulnerable "{vul}"]\n[Deal "{pos["deal"]}"]\n')
            argv = [self._cli(), "-i", inp, "-o", out, "--ns-conventions", ns, "--ew-conventions", ew,
                    "--all-meanings", "-j", "1", "--scoring", pos["scoring"]]
            if n:
                argv += ["--auction-prefix", " ".join(c + "T" if len(c) == 2 and c[1] == "N" else c
                                                        for c in pos["calls"])]
            t = time.perf_counter()
            r = subprocess.run(argv, capture_output=True, text=True)
            secs = time.perf_counter() - t
            if r.returncode or not os.path.exists(out):
                return {"error": f"bba-cli: {r.stderr.strip()[-200:]}", "secs": secs}
            text = open(out).read()
        return self.parse(text, n, secs)

    @staticmethod
    def parse(text, n, secs):
        import re
        lines = text.splitlines()
        i = next((k for k, l in enumerate(lines) if l.startswith("[Auction ")), None)
        if i is None:
            return {"error": "bba-cli: no auction", "secs": secs}
        toks = []
        for l in lines[i + 1:]:
            if l.startswith("["):
                break
            toks += re.findall(r"(\S+)\s+=(\d+)=", l)
        if len(toks) <= n:
            return {"error": f"bba-cli: auction ended after {len(toks)} calls", "secs": secs}
        call, idx = toks[n]
        call = {"Pass": "Pass", "X": "X", "XX": "XX"}.get(call, call)
        note = next((l[len('[Note "'):-2].partition(":")[2] for l in lines
                     if l.startswith(f'[Note "{idx}:')), None)
        short = (note or "").partition(" | ")[0]
        alert = bool(note and " | " in note and short and not re.match(r"^[\d+\- ]+(HCP|total points)", short))
        return {"call": call, "alert": alert, "explanation": note, "secs": secs}


def call_str(c):
    """rbb's JSON call -> Pass, X, XX, 1C..7N."""
    if isinstance(c, dict):
        b = c["Bid"]
        return f"{b['level']}{dict(Clubs='C', Diamonds='D', Hearts='H', Spades='S', NoTrump='N')[b['strain']]}"
    return {"Pass": "Pass", "Double": "X", "Redouble": "XX"}[c]


# What one `rbb call --batch` engine holds at most besides its cache budget:
# the rules, tables, the suit solver's memo, per-thread caches and allocator
# slack (2026-12-25, 12,000 match positions, Precision KK with meanings:
# about 1.05 GB resident at most, 0.13 GB of it in the budgeted caches).
RUSTY_ENGINE_BASE_GB = 1.0


def rusty_engine_gb():
    mb = int(os.environ.get("RBB_CACHE_MB") or 512)
    return RUSTY_ENGINE_BASE_GB + mb / 1024


class RustyAdvised(Rusty):
    """Rusty with BEN as an adviser (measurement only, ben-adviser-study,
    2026-12-10). At each Rusty decision where two or more distinct calls
    qualify (candidate outcome `chosen` or `outranked` in `call --json`),
    BEN (`adviser=` config, default BEN-21GF, through its answer cache) is
    asked; when BEN's call is one of the qualifying calls and differs from
    ours, BEN's is made. `mode=edge` asks and takes only at close-candidate
    positions: the runner-up call (the best qualifying rule for another
    call, in the engine's own order) has the chosen rule's priority and a
    descriptiveness within `gap=` (default 0.10) of it. Each decision with
    two or more calls is recorded in the call's meta as `adv`."""
    kind = "rustyadv"

    @property
    def name(self):
        return (super().name + f" advised by BEN {self.opts.get('adviser', 'BEN-21GF')}"
                + (" (edge)" if self.opts.get("mode") == "edge" else ""))

    def start(self, workers, log_dir, threads=None):
        super().start(workers, log_dir, threads)
        opts = {"config": self.opts.get("adviser", "BEN-21GF")}
        if self.opts.get("adv_fast"):
            opts["fast"] = True
        self.ben = with_cache(Ben(opts, self.args))
        self.ben.start(workers, log_dir, threads)
        self.stats_lock = threading.Lock()

    def stop(self):
        super().stop()
        self.ben.stop()

    def mem_gb(self, workers):
        return super().mem_gb(workers) + Ben({}, self.args).mem_gb(workers)

    def raw(self, pos):
        n = len(pos["calls"])
        seat = (SEATS.index(pos["dealer"]) + n) % 4
        req = {"hand": pos["hand"], "auction": " ".join(pos["calls"]), "dealer": pos["dealer"],
               "vul": pos["vul"], "scoring": pos["scoring"]}
        if self.opts.get("meanings") and pos.get("texts"):
            req["meanings"] = [(t or "") if (n - i) % 2 == 1 else "" for i, t in enumerate(pos["texts"])]
        pool = self.pool_ew if (self.pool_ew and seat % 2 == 1) else self.pool
        d, secs = pool.ask(req)
        return req, d, secs

    def call(self, pos):
        req, d, secs = self.raw(pos)
        if d.get("error"):
            return {"error": d["error"], "secs": secs}
        out = Rusty.answer(self, req, d, secs, len(pos["calls"]))
        elig = [c for c in d.get("candidates") or [] if c.get("outcome") in ("chosen", "outranked")]
        # The engine's order: priority, descriptiveness, prefer (file order breaks ties).
        elig.sort(key=lambda c: (-c["priority"], -c["descriptiveness"], -(c.get("prefer") or 0.0)))
        best = {}
        for c in elig:
            best.setdefault(call_str(c["call"]), c)
        if len(best) < 2:
            return out
        ours = out["call"]
        top = best.get(ours) or elig[0]
        runner = next(c for k, c in best.items() if k != ours)
        dp = top["priority"] - runner["priority"]
        dd = round(top["descriptiveness"] - runner["descriptiveness"], 4)
        edge = dp == 0 and dd <= float(self.opts.get("gap", 0.10))
        adv = {"n": len(best), "edge": edge, "dp": dp, "dd": dd, "runner": call_str(runner["call"])}
        if self.opts.get("mode") == "edge" and not edge:
            out["adv"] = adv
            return out
        b = self.ben.call(pos)
        if b.get("error"):
            adv["ben_error"] = b["error"]
            out["adv"] = adv
            return out
        bc = b["call"]
        adv["ben"] = bc
        adv["inside"] = bc in best
        if bc != ours and bc in best:
            c = best[bc]
            r = c.get("rule")
            out = {"call": bc, "alert": False,  # the candidate list carries no alert; BEN reads calls only
                   "explanation": c.get("explanation"),
                   "rule": f"{r['module']} {r['file']}:{r['line']}" if r else None,
                   "secs": secs + b.get("secs", 0), "was": ours}
            adv["took"] = True
        out["adv"] = adv
        return out


ROBOTS = {"rusty": Rusty, "ben": Ben, "brill": Brill, "rustyadv": RustyAdvised, "bba": Bba}

ANSWERS = os.environ.get("RBB_MATCH_ANSWERS") or os.path.join(MAIN, ".rbb-cache", "match", "answers")


def pos_seat(pos):
    return SEATS[(SEATS.index(pos["dealer"]) + len(pos["calls"])) % 4]


class AnswerCache:
    """A deterministic robot's answers by position, kept across runs."""

    def __init__(self, robot_id, ident, path=None):
        self.ident = ident
        self.path = path or os.path.join(ANSWERS, robot_id + ".jsonl")
        os.makedirs(os.path.dirname(self.path), exist_ok=True)
        self.lock = threading.Lock()
        self.d = {}
        if os.path.exists(self.path):
            with open(self.path) as f:
                for line in f:
                    try:
                        r = json.loads(line)
                    except ValueError:  # a torn last line: ignore it
                        continue
                    self.d[r["k"]] = r

    def key(self, deal, dealer, vul, scoring, seat, calls):
        k = {**self.ident, "deal": deal, "dealer": dealer, "vul": vul, "scoring": scoring,
             "seat": seat, "calls": list(calls)}
        return hashlib.sha1(json.dumps(k, sort_keys=True).encode()).hexdigest()

    def pos_key(self, pos):
        return self.key(pos["deal"], pos["dealer"], pos["vul"], pos["scoring"], pos_seat(pos), pos["calls"])

    def get(self, k):
        return self.d.get(k)

    def put(self, k, pos_fields, call, alert, expl, ms):
        rec = {"k": k, **pos_fields, "call": call, "alert": bool(alert), "expl": expl, "ms": ms}
        with self.lock:
            if k in self.d:
                return False
            self.d[k] = rec
            line = (json.dumps(rec) + "\n").encode()
            fd = os.open(self.path, os.O_WRONLY | os.O_APPEND | os.O_CREAT, 0o644)
            try:
                fcntl.flock(fd, fcntl.LOCK_EX)
                os.write(fd, line)
            finally:
                fcntl.flock(fd, fcntl.LOCK_UN)
                os.close(fd)
        return True


class _NoPool:
    rss_mb = 0
    startup_s = []
    restarts = 0


class Cached(Robot):
    """A deterministic robot behind its answer cache; its workers start on the first miss."""

    def __init__(self, robot, cache):
        self.r, self.cache = robot, cache
        self.kind, self.name = robot.kind, robot.name
        self.hits, self.misses = 0, 0
        self.started, self.lock = False, threading.Lock()
        self.start_args = None

    @property
    def pool(self):
        return self.r.pool if self.started else _NoPool()

    def start(self, workers, log_dir, threads=None):
        self.start_args = (workers, log_dir, threads)

    def ensure(self):
        with self.lock:
            if not self.started:
                t = time.time()
                self.r.start(*self.start_args)
                log(f"{self.name}: a cache miss, {self.start_args[0]} workers up in {time.time() - t:.1f} s")
                self.started = True

    def call(self, pos):
        t = time.perf_counter()
        k = self.cache.pos_key(pos)
        hit = self.cache.get(k)
        if hit:
            with self.lock:
                self.hits += 1
            return {"call": hit["call"], "alert": hit["alert"], "explanation": hit["expl"],
                    "secs": time.perf_counter() - t, "cached": True}
        self.ensure()
        r = self.r.call(pos)
        with self.lock:
            self.misses += 1
        if not r.get("error"):
            self.cache.put(k, {"deal": pos["deal"], "dealer": pos["dealer"], "vul": pos["vul"],
                               "scoring": pos["scoring"], "seat": pos_seat(pos), "calls": list(pos["calls"])},
                           r["call"], r.get("alert"), r.get("explanation"), round(r["secs"] * 1000, 1))
        return r

    def stop(self):
        if self.started:
            self.r.stop()

    def startup(self):
        return self.r.startup() if self.started else {"workers_s": [], "restarts": 0}


def with_cache(robot, no_cache=False):
    if no_cache or not robot.deterministic:
        return robot
    rid, ident = robot.cache_ident()
    c = AnswerCache(rid, ident)
    log(f"{robot.name}: answer cache {c.path} ({len(c.d)} positions)")
    return Cached(robot, c)


def verify_cache(robot, n, workers, log_dir):
    """Ask n random cached positions live; the number that differ."""
    rid, ident = robot.cache_ident()
    c = AnswerCache(rid, ident)
    recs = list(c.d.values())
    random.Random(len(recs)).shuffle(recs)
    recs = recs[:n]
    log(f"verify {len(recs)} of {len(c.d)} cached positions of {robot.name} live ({c.path})")
    robot.start(workers, log_dir)
    todo = queue.Queue()
    for r in recs:
        todo.put(r)
    bad, asked, lock = [], [0], threading.Lock()

    def one():
        while True:
            try:
                rec = todo.get_nowait()
            except queue.Empty:
                return
            hands = hands_nesw(rec["deal"])
            pos = {"hand": hands[SEATS.index(rec["seat"])], "calls": rec["calls"], "dealer": rec["dealer"],
                   "vul": rec["vul"], "scoring": rec["scoring"], "deal": rec["deal"], "texts": []}
            assert c.pos_key(pos) == rec["k"], "the key does not rebuild from the stored position"
            r = robot.call(pos)
            got = (r.get("call"), bool(r.get("alert")), r.get("explanation"))
            want = (rec["call"], rec["alert"], rec["expl"])
            with lock:
                asked[0] += 1
                if got != want:
                    bad.append({"position": {k: rec[k] for k in ("deal", "dealer", "vul", "scoring", "seat", "calls")},
                                "cached": want, "live": got, "error": r.get("error")})
    ts = [threading.Thread(target=one) for _ in range(workers)]
    for th in ts:
        th.start()
    for th in ts:
        th.join()
    robot.stop()
    for b in bad:
        log(f"MISMATCH: {json.dumps(b)}")
    log(f"verify-cache: {asked[0]} asked, {len(bad)} differ" + (" -- THE CACHE IS NOT SAFE" if bad else ", all agree"))
    return len(bad)


def warm_cache(robot, spec, scoring, runs):
    """Fill the cache from earlier runs' boards.jsonl, where the run's robot spec and scoring match."""
    rid, ident = robot.cache_ident()
    c = AnswerCache(rid, ident)
    before, conflicts = len(c.d), []
    for run in runs:
        m = json.load(open(os.path.join(run, "match.json")))
        slots = [s for s, sp in m["robots"].items() if sp == spec]
        if not slots or m.get("scoring") != scoring:
            log(f"warm: skip {run}: no robot {spec!r} at scoring {scoring} ({m['robots']}, {m.get('scoring')})")
            continue
        n_new = n_seen = 0
        for b in load_boards(run).values():
            for tb in b["tables"]:
                for i, mt in enumerate(tb["meta"]):
                    if mt["by"] not in slots:
                        continue
                    seat = SEATS[(SEATS.index(b["dealer"]) + i) % 4]
                    calls = tb["calls"][:i]
                    k = c.key(b["deal"], b["dealer"], b["vul"], scoring, seat, calls)
                    old = c.get(k)
                    if old:
                        n_seen += 1
                        if (old["call"], old["alert"], old["expl"]) != (tb["calls"][i], bool(mt["alert"]), mt.get("expl")):
                            conflicts.append((run, b["board"], seat, calls))
                        continue
                    if mt.get("cached"):
                        continue  # not timed live; the line that cached it has the ms
                    c.put(k, {"deal": b["deal"], "dealer": b["dealer"], "vul": b["vul"], "scoring": scoring,
                              "seat": seat, "calls": calls}, tb["calls"][i], mt["alert"], mt.get("expl"), mt["ms"])
                    n_new += 1
        log(f"warm: {os.path.basename(run)}: {n_new} new positions, {n_seen} already cached")
    for x in conflicts[:20]:
        log(f"warm: CONFLICT {x}")
    log(f"warm: {before} -> {len(c.d)} positions in {c.path}; {len(conflicts)} conflicts")
    return len(conflicts)


class Mixed(Robot):
    """A partnership of two different robots (brill-partner-gaps, 2026-12-24):
    `mixed:SPEC1+SPEC2`, SPEC1 sitting North or East and SPEC2 South or West,
    each call asked of the robot in that seat. A deterministic member is
    cached as usual. Each call's record says which robot made it (`who`)."""
    kind = "mixed"
    deterministic = False

    def __init__(self, specs, args):
        super().__init__({}, args)
        self.subs = [with_cache(make_robot(s, args), args.no_cache) for s in specs]
        self.pool = _HttpPool()

    @property
    def name(self):
        return "mixed " + " + ".join(r.name for r in self.subs)

    def start(self, workers, log_dir, threads=None):
        for r in self.subs:
            r.start(workers, log_dir)

    def call(self, pos):
        i = 0 if pos_seat(pos) in "NE" else 1
        r = self.subs[i].call(pos)
        r["who"] = self.subs[i].kind
        return r

    def stop(self):
        for r in self.subs:
            r.stop()

    def startup(self):
        return {"workers_s": [], "restarts": 0}


def make_robot(spec, args):
    if spec.startswith("mixed:"):
        return Mixed(spec[6:].split("+"), args)
    kind, _, rest = spec.partition(":")
    if kind not in ROBOTS:
        sys.exit(f"unknown robot {kind!r} (known: {', '.join(ROBOTS)})")
    opts = {}
    for item in filter(None, rest.split(",")):
        k, eq, v = item.partition("=")
        opts[k] = v if eq else True
    return ROBOTS[kind](opts, args)


# ---------------------------------------------------------------- deals

def read_pbn_deals(path):
    with open(path, encoding="utf-8", errors="replace") as f:
        _, games = br_parse(f.read())
    out = []
    for g in games:
        tags = {}
        for l in g:
            if l.startswith("[") and '"' in l:
                k = l[1:].split()[0]
                tags.setdefault(k, l.split('"')[1])
        b = int(tags.get("Board") or len(out) + 1)
        out.append({"board": b, "deal": tags["Deal"],
                    "dealer": (tags.get("Dealer") or SEATS[(b - 1) % 4])[0].upper(),
                    "vul": VUL_NORM.get((tags.get("Vulnerable") or "None").lower(), "None"),
                    **({"rpdd_index": int(tags["RpddIndex"])} if "RpddIndex" in tags else {})})
    return out


def br_parse(text):
    from ben_bid import parse_games
    return parse_games(text)


def write_deals(deals, path, header=()):
    with open(path, "w") as f:
        f.write("% PBN 2.1\n")
        for h in header:
            f.write(f"% {h}\n")
        for d in deals:
            f.write(f'\n[Board "{d["board"]}"]\n[Dealer "{d["dealer"]}"]\n[Vulnerable "{d["vul"]}"]\n'
                    f'[Deal "{d["deal"]}"]\n')
            if "rpdd_index" in d:
                f.write(f'[RpddIndex "{d["rpdd_index"]}"]\n')
            if d.get("table"):  # the library's own double-dummy table
                f.write('[OptimumResultTable "Declarer;Denomination\\2R;Result\\2R"]\n')
                f.write("\n".join(d["table"]) + "\n")


def make_deals(a, run):
    path = os.path.join(run, "deals.pbn")
    if os.path.exists(path):
        return read_pbn_deals(path)
    if a.pbn:
        deals = read_pbn_deals(a.pbn)
        write_deals(deals, path, [f"deals of {os.path.abspath(a.pbn)}"])
    elif a.pavlicek is not None:
        import rpdd_sample as rp
        zrd = a.zrd or os.path.join(GITHUB, "rpdd-library", "rpdd.zrd")
        deals = []
        with open(zrd, "rb") as f:
            for k in range(a.count):
                index = a.pavlicek + k
                f.seek(index * rp.RECORD)
                hands, tricks = rp.decode(f.read(rp.RECORD))
                b = k + 1
                deals.append({"board": b, "deal": "N:" + " ".join(".".join(hands[s]) for s in SEATS),
                              "dealer": SEATS[(b - 1) % 4], "vul": VULS[(b - 1) % 16], "rpdd_index": index,
                              "table": [f"{seat} {st:>2} {tricks[(seat, st)]:>2}"
                                        for seat in "NSEW" for st in rp.STRAINS]})
        write_deals(deals, path, ["Deals: Richard Pavlicek's 10,485,760 random solved deals (c) 2007, "
                                  "rpbridge.net. Noncommercial use; do not republish.",
                                  f"records {a.pavlicek}..{a.pavlicek + a.count - 1}"])
    else:
        script = os.path.join(run, "random.dlr")
        with open(script, "w") as f:
            f.write(f"# unconstrained random deals\nproduce {a.count}\n")
        tmp = path + ".tmp"
        subprocess.run([a.rbb, "deal", "run", script, "--seed", str(a.seed), "-p", str(a.count),
                        "-g", str(a.count), "-o", tmp], check=True, capture_output=True)
        deals = read_pbn_deals(tmp)
        os.remove(tmp)
        write_deals(deals, path, [f"rbb deal run random.dlr --seed {a.seed} -p {a.count}"])
    return deals


def dd_rows(a, run, deals):
    path = os.path.join(run, "dd.jsonl")
    rows = {}
    if os.path.exists(path):
        with open(path) as f:
            for l in f:
                r = json.loads(l)
                rows[(r["deal"], r["vul"])] = r
    if any((d["deal"], d["vul"]) not in rows for d in deals):
        log(f"double dummy: {len(deals)} deals (rbb dd)")
        p = subprocess.run([a.rbb, "dd", os.path.join(run, "deals.pbn"), "--dd-cache", a.dd_cache],
                           check=True, capture_output=True, text=True)
        with open(path, "w") as f:
            f.write(p.stdout)
        rows = {}
        for l in p.stdout.splitlines():
            r = json.loads(l)
            rows[(r["deal"], r["vul"])] = r
    return rows


def dd_row(rows, d):
    r = rows.get((d["deal"], d["vul"]))
    if r is None:  # rbb dd may write the deal in its own order or vul spelling
        hs = hands_nesw(d["deal"])
        for (deal, _), row in rows.items():
            if hands_nesw(deal) == hs:
                return row
    return r


# ---------------------------------------------------------------- play

class BoardError(Exception):
    pass


def play_table(hands, deal, robots, scoring):
    """robots: {"NS": (slot, robot), "EW": (slot, robot)}."""
    dealer = SEATS.index(deal["dealer"])
    calls, meta = [], []
    while not over(calls):
        if len(calls) > 80:
            raise BoardError("auction too long")
        seat = (dealer + len(calls)) % 4
        slot, robot = robots["NS" if seat % 2 == 0 else "EW"]
        r = robot.call({"hand": hands[seat], "calls": list(calls), "dealer": deal["dealer"],
                        "vul": deal["vul"], "scoring": scoring, "texts": [m["expl"] for m in meta],
                        "deal": deal["deal"]})
        if r.get("error"):
            raise BoardError(f"{robot.name} at {SEATS[seat]} after {' '.join(calls) or '-'}: {r['error']}")
        if not legal(r["call"], calls):
            raise BoardError(f"{robot.name} at {SEATS[seat]}: illegal {r['call']} after {' '.join(calls)}")
        calls.append(r["call"])
        m = {"by": slot, "ms": round(r["secs"] * 1000, 1), "alert": bool(r.get("alert")),
             "expl": r.get("explanation")}
        if r.get("rule"):
            m["rule"] = r["rule"]
        if r.get("cached"):
            m["cached"] = True
        if r.get("who"):
            m["who"] = r["who"]
        if "adv" in r:  # ben-adviser-study: the adviser's record
            m["adv"] = r["adv"]
            if "was" in r:
                m["was"] = r["was"]
        if "heard" in r:  # how this robot heard the call before it
            m["heard_prev"] = r["heard"]
        meta.append(m)
    return calls, meta


def score_table(calls, deal, row):
    c = contract_of(calls, SEATS.index(deal["dealer"]))
    tricks = None if c is None else row["tricks"][c[3]][STRAINS.index(c[1])]
    ns = br.ns_score(c, tricks, deal["vul"])
    err = br.table_errors(c, tricks, deal["vul"], row["par_ns"], row["par_rank"])
    return c, tricks, ns, err


def play_board(deal, row, A, B, scoring):
    hands = hands_nesw(deal["deal"])
    tables = []
    for ns, ew in (("A", "B"), ("B", "A")):
        robots = {"NS": (ns, A if ns == "A" else B), "EW": (ew, A if ew == "A" else B)}
        calls, meta = play_table(hands, deal, robots, scoring)
        c, tricks, score, err = score_table(calls, deal, row)
        tables.append({"ns": ns, "ew": ew, "calls": calls, "meta": meta,
                       "contract": fmt_contract(c), "c": list(c) if c else None,
                       "tricks": tricks, "ns_score": score, "errors": err})
    t1, t2 = tables
    diff = t1["ns_score"] - t2["ns_score"]
    mp = 1.0 if diff > 0 else 0.5 if diff == 0 else 0.0
    c1 = tuple(t1["c"]) if t1["c"] else None
    c2 = tuple(t2["c"]) if t2["c"] else None
    first = next((i for i, (x, y) in enumerate(zip(t1["calls"], t2["calls"])) if x != y), None)
    fd = None
    if first is None and len(t1["calls"]) != len(t2["calls"]):
        first = min(len(t1["calls"]), len(t2["calls"]))
    if first is not None:
        seat = (SEATS.index(deal["dealer"]) + first) % 4
        si = seat % 2  # 0: NS, 1: EW
        by = {t["ns"] if si == 0 else t["ew"]: t for t in tables}
        fd = {"index": first, "seat": SEATS[seat], "auction": t1["calls"][:first],
              "calls": {k: (t["calls"][first] if first < len(t["calls"]) else None) for k, t in by.items()},
              "contract_err": {k: t["errors"]["contract"][si] for k, t in by.items()},
              "doubling_err": {k: t["errors"]["doubling"][si] for k, t in by.items()}}
    return {"board": deal["board"], "deal": deal["deal"], "dealer": deal["dealer"], "vul": deal["vul"],
            **({"rpdd_index": deal["rpdd_index"]} if "rpdd_index" in deal else {}),
            "par_ns": row["par_ns"], "par": row.get("par"), "tables": tables,
            "diff_ns": diff, "imps_a": br.imps(diff), "mp_a": mp, "kind": kind_of(c1, c2),
            "first_diff": fd}


# ---------------------------------------------------------------- summary

def stats(xs):
    n = len(xs)
    if n == 0:
        return {"n": 0}
    m = sum(xs) / n
    sd = math.sqrt(sum((x - m) ** 2 for x in xs) / (n - 1)) if n > 1 else 0.0
    h = 1.96 * sd / math.sqrt(n) if n > 1 else 0.0
    return {"n": n, "mean": round(m, 3), "sd": round(sd, 2), "ci95": [round(m - h, 3), round(m + h, 3)],
            "sum": round(sum(xs), 1)}


def pct(xs, q):
    if not xs:
        return None
    s = sorted(xs)
    return s[min(len(s) - 1, int(math.ceil(q * len(s))) - 1)]


def latency(ms):
    if not ms:
        return {}
    mean = sum(ms) / len(ms)
    return {"calls": len(ms), "median_ms": round(pct(ms, 0.5), 1), "p90_ms": round(pct(ms, 0.9), 1),
            "max_ms": round(max(ms), 1), "mean_ms": round(mean, 1),
            "calls_per_s_per_worker": round(1000 / mean, 1) if mean else None}


def heard_kind(h):
    """What the engine made of an announced meaning (its `heard`): a
    convention name, its reading against the rule's (`narrowed`, `agrees`,
    `contradicts`, `unread`), only the flags, or nothing."""
    if h.get("name"):
        return "name"
    if h.get("read"):
        return h["read"]
    if h.get("artificial") or h.get("forcing"):
        return "flags"
    return "nothing"


def summarize(boards, settings):
    boards = sorted(boards, key=lambda b: b["board"])
    names = settings["names"]
    imps = [b["imps_a"] for b in boards]
    s = {"names": names, "boards": len(boards), "imps_a": stats(imps),
         "imps_a_even": stats([b["imps_a"] for b in boards if b["board"] % 2 == 0]),
         "imps_a_odd": stats([b["imps_a"] for b in boards if b["board"] % 2 == 1])}
    w = sum(1 for b in boards if b["mp_a"] == 1)
    t = sum(1 for b in boards if b["mp_a"] == 0.5)
    n = max(1, len(boards))
    s["mp"] = {"win": w, "tie": t, "loss": len(boards) - w - t, "mp_pct_a": round(100 * (w + t / 2) / n, 1),
               "mp_a": stats([b["mp_a"] for b in boards])}
    decided = [b for b in boards if b["mp_a"] != 0.5]
    s["mp"]["win_share_of_decided"] = round(100 * w / max(1, len(decided)), 1)
    kinds = {}
    for k, label in KINDS:
        bs = [b for b in boards if b["kind"] == k]
        kinds[k] = {"label": label, "boards": len(bs), "imps_a": sum(b["imps_a"] for b in bs),
                    "imps_a_per_board_of_kind": round(sum(b["imps_a"] for b in bs) / len(bs), 2) if bs else None,
                    "share_of_imps_a_per_board": round(sum(b["imps_a"] for b in bs) / n, 3),
                    "a_won": sum(1 for b in bs if b["imps_a"] > 0), "b_won": sum(1 for b in bs if b["imps_a"] < 0)}
    s["kinds"] = kinds
    # Each robot's errors, over both tables (A: table 1 NS and table 2 EW).
    err = {}
    for slot in "AB":
        ce = de = 0
        for b in boards:
            for tb in b["tables"]:
                si = 0 if tb["ns"] == slot else 1
                ce += tb["errors"]["contract"][si]
                de += tb["errors"]["doubling"][si]
        err[slot] = {"contract_per_board": round(ce / n, 3), "doubling_per_board": round(de / n, 3)}
    s["errors"] = err
    fds = [b["first_diff"] for b in boards if b["first_diff"]]
    s["first_diff"] = {
        "boards": len(fds),
        # B's errors minus A's at the deciding seat: positive favours A's call.
        "contract_err_b_minus_a": stats([f["contract_err"]["B"] - f["contract_err"]["A"] for f in fds]),
        "doubling_err_b_minus_a": stats([f["doubling_err"]["B"] - f["doubling_err"]["A"] for f in fds]),
        "by_call_number": {k: sum(1 for f in fds if lo <= f["index"] < hi)
                           for k, lo, hi in (("1-4", 0, 4), ("5-8", 4, 8), ("9-12", 8, 12), ("13+", 12, 999))}}
    lat = {}
    for slot in "AB":
        ms = [m["ms"] for b in boards for tb in b["tables"] for m in tb["meta"]
              if m["by"] == slot and not m.get("cached")]
        n_cached = sum(1 for b in boards for tb in b["tables"] for m in tb["meta"]
                       if m["by"] == slot and m.get("cached"))
        lat[slot] = latency(ms)
        if n_cached:
            lat[slot]["cached"] = n_cached
    s["latency"] = lat
    heard = {}
    for slot in "AB":
        hs = [m["heard_prev"] for b in boards for tb in b["tables"] for m in tb["meta"]
              if m["by"] == slot and "heard_prev" in m]
        if not hs:
            continue
        cats = {}
        for h in hs:
            k = heard_kind(h)
            cats[k] = cats.get(k, 0) + 1
        heard[slot] = {"calls": len(hs), "by_reading": cats,
                       "recognised_pct": round(100 * (len(hs) - cats.get("nothing", 0)) / len(hs), 1)}
    if heard:
        s["heard"] = heard
    return s


def render_summary(s, settings, run_info=None):
    nA, nB = s["names"]["A"], s["names"]["B"]
    L = [f"Match: A = {nA}, B = {nB}; {s['boards']} boards, two tables, seats swapped, at double dummy",
         f"deals: {settings['deals']}; scoring told to the robots: {settings['scoring']}", ""]
    i = s["imps_a"]
    if not i.get("n"):
        return "\n".join(L + ["no boards"])
    L.append(f"IMPs a board to A: {i['mean']:+.3f}  (95% {i['ci95'][0]:+.3f} .. {i['ci95'][1]:+.3f}; "
             f"sd {i['sd']}; total {i['sum']:+.0f})")
    for h in ("even", "odd"):
        x = s[f"imps_a_{h}"]
        if x.get("n"):
            L.append(f"  {h} boards: {x['mean']:+.3f}  (95% {x['ci95'][0]:+.3f} .. {x['ci95'][1]:+.3f}; n {x['n']})")
    mp = s["mp"]
    L.append(f"Matchpoints (each board a two-table top): A {mp['mp_pct_a']}%  "
             f"(win {mp['win']}, tie {mp['tie']}, loss {mp['loss']}; 95% "
             f"{100 * mp['mp_a']['ci95'][0]:.1f} .. {100 * mp['mp_a']['ci95'][1]:.1f}%)")
    L += ["", "By kind of difference (the two contracts):",
          f"  {'kind':<28}{'boards':>7}{'IMPs to A':>11}{'a board of kind':>17}{'A won':>7}{'B won':>7}"]
    for k, v in s["kinds"].items():
        if not v["boards"]:
            continue
        per = f"{v['imps_a_per_board_of_kind']:+.2f}" if v["imps_a_per_board_of_kind"] is not None else ""
        L.append(f"  {v['label']:<28}{v['boards']:>7}{v['imps_a']:>+11}{per:>17}{v['a_won']:>7}{v['b_won']:>7}")
    e = s["errors"]
    L += ["", "Errors a board, its two tables together (each side charged with its own; IMPs against par):",
          f"  A {nA}: contract {e['A']['contract_per_board']:.3f}, doubling {e['A']['doubling_per_board']:.3f}",
          f"  B {nB}: contract {e['B']['contract_per_board']:.3f}, doubling {e['B']['doubling_per_board']:.3f}"]
    f = s["first_diff"]
    if f["boards"]:
        c, d = f["contract_err_b_minus_a"], f["doubling_err_b_minus_a"]
        L += ["", f"First differing call ({f['boards']} boards; both robots at the same seat, hand and auction):",
              f"  that side's contract errors, B minus A: {c['mean']:+.3f} a board (95% {c['ci95'][0]:+.3f} .. "
              f"{c['ci95'][1]:+.3f}); doubling {d['mean']:+.3f}",
              "  at call number: " + ", ".join(f"{k}: {v}" for k, v in f["by_call_number"].items())]
    L += ["", "Response time a call (harness, request to answer; calls asked live, not cached answers):",
          f"  {'robot':<22}{'calls':>7}{'median':>9}{'p90':>9}{'max':>9}{'mean':>9}{'calls/s/worker':>16}"]
    for slot in "AB":
        x = s["latency"].get(slot) or {}
        if x.get("calls"):
            L.append(f"  {slot} {s['names'][slot]:<20}{x['calls']:>7}{x['median_ms']:>7.1f}ms{x['p90_ms']:>7.1f}ms"
                     f"{x['max_ms']:>7.1f}ms{x['mean_ms']:>7.1f}ms{x['calls_per_s_per_worker']:>16}")
    for slot in "AB":
        x = s["latency"].get(slot) or {}
        if x.get("cached"):
            L.append(f"  {slot}: {x['cached']:,} cached, {x.get('calls', 0):,} asked")
    for slot, h in (s.get("heard") or {}).items():
        L += ["", f"{slot} {s['names'][slot]} heard the opponents' explanations of {h['calls']} calls: "
                  f"{h['recognised_pct']}% read something ("
              + ", ".join(f"{k} {v}" for k, v in sorted(h["by_reading"].items(), key=lambda x: -x[1])) + ")"]
    if run_info:
        L += ["", f"This run: {run_info['boards']} boards in {run_info['wall_s']} s at {run_info['workers']} "
                  f"workers ({run_info['boards_per_hour']} boards an hour); worker start-up: "
              + "; ".join(f"{k} {v}" for k, v in run_info["startup"].items())]
    return "\n".join(L)


# ---------------------------------------------------------------- PBN

def render_pbn(boards, settings):
    out = ["% PBN 2.1", f"% match.py: A = {settings['names']['A']}, B = {settings['names']['B']}",
           f"% deals: {settings['deals']}"]
    for b in sorted(boards, key=lambda b: b["board"]):
        for room, tb in zip(("Open", "Closed"), b["tables"]):
            nm = {"A": settings["names"]["A"], "B": settings["names"]["B"]}
            ns, ew = nm[tb["ns"]], nm[tb["ew"]]
            c = tb["c"]
            out += ["", f'[Event "{settings["event"]}"]', '[Site "-"]', f'[Board "{b["board"]}"]',
                    f'[West "{ew}"]', f'[North "{ns}"]', f'[East "{ew}"]', f'[South "{ns}"]',
                    f'[Dealer "{b["dealer"]}"]', f'[Vulnerable "{b["vul"]}"]', f'[Deal "{b["deal"]}"]',
                    f'[Room "{room}"]', f'[Declarer "{c[3] if c else ""}"]',
                    f'[Contract "{tb["contract"].split()[0]}"]',
                    f'[Result "{tb["tricks"] if c else ""}"]',
                    f'[Score "NS {tb["ns_score"]}"]', f'[Auction "{b["dealer"]}"]']
            notes, cells = [], []
            for call, m in zip(tb["calls"], tb["meta"]):
                cell = call
                if m["alert"] and m.get("expl"):
                    notes.append(f'{nm[m["by"]]}: {m["expl"]}'.replace('"', "'"))
                    cell += f" ={len(notes)}="
                cells.append(cell)
            for i in range(0, len(cells), 4):
                out.append("  ".join(f"{x:<5}" for x in cells[i:i + 4]).rstrip())
            out += [f'[Note "{i}:{n}"]' for i, n in enumerate(notes, 1)]
    return "\n".join(out) + "\n"


# ---------------------------------------------------------------- driver

def load_boards(run):
    path = os.path.join(run, "boards.jsonl")
    out = {}
    if os.path.exists(path):
        with open(path) as f:
            for l in f:
                if l.strip():
                    try:
                        b = json.loads(l)
                    except json.JSONDecodeError:  # a line cut short by a kill
                        continue
                    out[b["board"]] = b
    return out


def finish(run, boards, settings, run_info=None):
    s = summarize(list(boards.values()), settings)
    spath = os.path.join(run, "summary.json")
    if run_info is None and os.path.exists(spath):  # --summary keeps the last run's figures
        run_info = json.load(open(spath)).get("run")
    if run_info:
        s["run"] = run_info
    with open(os.path.join(run, "summary.json"), "w") as f:
        json.dump(s, f, indent=1)
    text = render_summary(s, settings, run_info)
    with open(os.path.join(run, "summary.txt"), "w") as f:
        f.write(text + "\n")
    with open(os.path.join(run, "match.pbn"), "w") as f:
        f.write(render_pbn(list(boards.values()), settings))
    print(text)


def heard_report(a, run, settings, top=25):
    """How much of the opponents' explanation text a robot given meanings
    read: per call (the engine's `heard` on the call before each of its
    calls), and per clause (the text split at ` -- ` and `;`, each clause
    put to `rbb call --batch` alone as the meaning of a pass, where any
    reading at all shows up as agrees, narrowed or contradicts)."""
    import re
    from collections import Counter
    boards = load_boards(run)
    out = {}
    for slot in "AB":
        pairs = [(tb["meta"][i - 1].get("expl") or "", m["heard_prev"])
                 for b in boards.values() for tb in b["tables"] for i, m in enumerate(tb["meta"])
                 if m["by"] == slot and "heard_prev" in m]
        if not pairs:
            continue
        cats = Counter(heard_kind(h) for _, h in pairs)
        names = Counter(h["name"] for _, h in pairs if h.get("name"))
        unread = Counter(t.strip() for t, h in pairs if heard_kind(h) == "nothing")
        clauses = Counter()
        for t, _ in pairs:
            for c in re.split(r"\s--\s|;", t):
                if c.strip():
                    clauses[c.strip()] += 1
        p = subprocess.Popen([a.rbb, "call", "--batch", "-c", card_path("21GF-GIB", a)], stdin=subprocess.PIPE,
                             stdout=subprocess.PIPE, text=True)
        keys = list(clauses)
        inp = "".join(json.dumps({"hand": "AKQ2.KJ3.Q42.A32", "auction": "Pass", "dealer": "E",
                                  "meanings": [k], "id": i}) + "\n" for i, k in enumerate(keys))
        res, _ = p.communicate(inp)
        read = {}
        for line in res.splitlines():
            d = json.loads(line)
            st = (d.get("auction") or {}).get("steps") or [{}]
            h = st[0].get("heard") or {}
            # The flag words alone (parse.rs reads them) surface in `heard`
            # only for a call no rule reads, so they count as read here.
            k = keys[d["id"]]
            read[k] = heard_kind(h) != "nothing" or k.lower() in (
                "artificial", "forcing", "gf", "f1", "game forcing", "natural", "artificial; forcing")
        n_cl = sum(clauses.values())
        un_cl = Counter({k: v for k, v in clauses.items() if not read.get(k)})
        pattern = Counter()
        for k, v in un_cl.items():
            pattern[re.sub(r"\d+", "N", k)] += v
        out[slot] = {"robot": settings["names"][slot], "calls": len(pairs), "by_reading": dict(cats),
                     "recognised_pct": round(100 * (len(pairs) - cats["nothing"]) / len(pairs), 1),
                     "names": names.most_common(top),
                     "unread_texts": unread.most_common(top),
                     "clauses": n_cl, "clauses_read_pct": round(100 * (n_cl - sum(un_cl.values())) / n_cl, 1),
                     "unread_clauses": un_cl.most_common(top), "unread_clause_patterns": pattern.most_common(top)}
    with open(os.path.join(run, "heard.json"), "w") as f:
        json.dump(out, f, indent=1)
    for slot, r in out.items():
        print(f"{slot} {r['robot']}: {r['calls']} opponents' calls heard, {r['recognised_pct']}% read something; "
              f"by reading {r['by_reading']}")
        print(f"  clauses: {r['clauses']}, {r['clauses_read_pct']}% read alone")
        print("  names matched: " + ", ".join(f"{k} {v}" for k, v in r["names"][:10]))
        print("  top texts read as nothing:")
        for k, v in r["unread_texts"][:top]:
            print(f"    {v:6}  {k}")
        print("  top clauses read as nothing (digits as N):")
        for k, v in r["unread_clause_patterns"][:top]:
            print(f"    {v:6}  {k}")


def paired(run, base):
    """Two runs of the same deals against the same B: RUN's A minus BASE's A
    in IMPs a board (one number a deal, so the deals' luck cancels), and the
    boards where either table's auction changed. `--run NEW --paired OLD`
    gives NEW - OLD. Before 2026-12-10 this printed BASE - RUN (OLD - NEW
    for that call): figures quoted before then have the opposite sign."""
    s1 = json.load(open(os.path.join(base, "match.json")))
    s2 = json.load(open(os.path.join(run, "match.json")))
    b1 = {b["deal"] + b["vul"] + b["dealer"]: b for b in load_boards(base).values()}
    b2 = {b["deal"] + b["vul"] + b["dealer"]: b for b in load_boards(run).values()}
    keys = sorted(set(b1) & set(b2), key=lambda k: b1[k]["board"])
    d = [b2[k]["imps_a"] - b1[k]["imps_a"] for k in keys]
    changed = [k for k in keys if any(t1["calls"] != t2["calls"] for t1, t2 in zip(b1[k]["tables"], b2[k]["tables"]))]
    dc = [b2[k]["imps_a"] - b1[k]["imps_a"] for k in changed]
    by = {}
    for k in changed:
        kk = b2[k]["kind"]
        by.setdefault(kk, []).append(b2[k]["imps_a"] - b1[k]["imps_a"])
    name_run, name_base = os.path.basename(run.rstrip("/")), os.path.basename(base.rstrip("/"))
    out = {"diff": f"{name_run} - {name_base}", "diff_direction": "run_minus_paired",
           "run": run, "paired": base,
           "run_a": s2["names"]["A"], "paired_a": s1["names"]["A"], "b": [s2["names"]["B"], s1["names"]["B"]],
           "boards": len(keys), "diff_imps_a": stats(d), "changed_boards": len(changed),
           "diff_on_changed": stats(dc),
           "mp_a": {"run": round(100 * sum(b2[k]["mp_a"] for k in keys) / max(1, len(keys)), 1),
                    "paired": round(100 * sum(b1[k]["mp_a"] for k in keys) / max(1, len(keys)), 1)},
           "changed_by_kind_in_run": {k: {"boards": len(v), "imps": sum(v)} for k, v in by.items()}}
    dd, dch = out["diff_imps_a"], out["diff_on_changed"]
    print(f"A's IMPs, {name_run} ({out['run_a']}) - {name_base} ({out['paired_a']}), "
          f"positive = --run better:")
    if dd.get("n"):
        print(f"  all {dd['n']} boards: {dd['sum']:+} IMPs, {dd['mean']:+.3f} a board, 95% {dd['ci95']}")
    if dch.get("n"):
        print(f"  {dch['n']} changed boards: {dch['sum']:+} IMPs, {dch['mean']:+.3f} a board")
    print(json.dumps(out, indent=1))
    return out


def bench(a, run, settings):
    boards = load_boards(run)
    slot = a.bench
    robot = make_robot(settings["robots"][slot], a)
    pos = []
    for b in sorted(boards.values(), key=lambda b: b["board"]):
        for tb in b["tables"]:
            hands = hands_nesw(b["deal"])
            dealer = SEATS.index(b["dealer"])
            for i, m in enumerate(tb["meta"]):
                if m["by"] == slot:
                    pos.append(({"hand": hands[(dealer + i) % 4], "calls": tb["calls"][:i], "dealer": b["dealer"],
                                 "vul": b["vul"], "scoring": settings["scoring"],
                                 "texts": [x.get("expl") for x in tb["meta"][:i]]}, tb["calls"][i]))
    n = a.bench_positions or 300
    if len(pos) > n:
        random.Random(1).shuffle(pos)
        pos = pos[:n]
    w = a.bench_workers
    logs = os.path.join(run, "logs")
    t = time.time()
    robot.start(w, logs)
    startup = round(time.time() - t, 2)
    todo = queue.Queue()
    for p in pos:
        todo.put(p)
    ms, same, errs = [], [0], []
    lock = threading.Lock()

    def run_one():
        while True:
            try:
                p, rec = todo.get_nowait()
            except queue.Empty:
                return
            r = robot.call(p)
            with lock:
                if r.get("error"):
                    errs.append(r["error"])
                    continue
                ms.append(r["secs"] * 1000)
                same[0] += r["call"] == rec
    t = time.time()
    ts = [threading.Thread(target=run_one) for _ in range(w)]
    for th in ts:
        th.start()
    for th in ts:
        th.join()
    wall = time.time() - t
    robot.stop()
    out = {"robot": robot.name, "workers": w, "threads_per_worker": getattr(robot, "threads", None),
           "positions": len(pos), "startup_s": startup, **latency(ms), "wall_s": round(wall, 2),
           "throughput_calls_per_s": round(len(ms) / wall, 2) if wall else None,
           "same_call_as_match": same[0], "errors": errs[:5]}
    path = os.path.join(run, f"bench-{slot}-w{w}.json")
    with open(path, "w") as f:
        json.dump(out, f, indent=1)
    print(json.dumps(out, indent=1))


def bench_diff(a, run, settings):
    """Replay a slot's recorded positions with another binary, rules or
    robot options (`--bench-robot`), and report every position whose call,
    alert, explanation (or how it heard the call before) differs from the
    reference: the run itself, or `--bench-ref`, an earlier bench-diff's
    answers. Every position, not a sample. Writes the answers to
    `--bench-out` (default RUN/bench-diff-SLOT.jsonl); exit 2 on errors or
    missing positions, else 1 on a
    difference. The identity check of a refactor (WORKFLOW 5a)."""
    boards = load_boards(run)
    slot = a.bench_diff
    spec = a.bench_robot or settings["robots"][slot]
    robot = make_robot(spec, a)
    pos = []  # (key, position, recorded answer)
    for b in sorted(boards.values(), key=lambda b: b["board"]):
        hands = hands_nesw(b["deal"])
        dealer = SEATS.index(b["dealer"])
        for t, tb in enumerate(b["tables"]):
            for i, m in enumerate(tb["meta"]):
                if m["by"] != slot:
                    continue
                rec = {"call": tb["calls"][i], "alert": bool(m.get("alert")), "explanation": m.get("expl")}
                if "heard_prev" in m:
                    rec["heard"] = m["heard_prev"]
                pos.append((f"{b['board']}:{t}:{i}",
                            {"hand": hands[(dealer + i) % 4], "calls": tb["calls"][:i], "dealer": b["dealer"],
                             "vul": b["vul"], "scoring": settings["scoring"], "deal": b["deal"],
                             "texts": [x.get("expl") for x in tb["meta"][:i]]}, rec))
    if a.bench_positions and len(pos) > a.bench_positions:
        pos = pos[:a.bench_positions]
    ref = None
    if a.bench_ref:
        ref = {}
        with open(a.bench_ref) as f:
            for line in f:
                d = json.loads(line)
                ref[d["key"]] = d["answer"]
    w = a.bench_workers
    logs = os.path.join(run, "logs")
    log(f"bench-diff {slot}: {len(pos)} positions, {robot.name} ({spec}), {w} workers, "
        f"against {a.bench_ref or 'the run'}")
    robot.start(w, logs)
    todo = queue.Queue()
    for p in pos:
        todo.put(p)
    answers, errs = {}, []
    lock = threading.Lock()

    def run_one():
        while True:
            try:
                key, p, rec = todo.get_nowait()
            except queue.Empty:
                return
            r = robot.call(p)
            with lock:
                if r.get("error"):
                    errs.append(f"{key}: {r['error']}")
                    continue
                ans = {"call": r["call"], "alert": bool(r.get("alert")), "explanation": r.get("explanation")}
                if "heard" in r:
                    ans["heard"] = r["heard"]
                answers[key] = ans
                if len(answers) % 5000 == 0:
                    log(f"  {len(answers)}/{len(pos)}")
    t = time.time()
    ts = [threading.Thread(target=run_one) for _ in range(w)]
    for th in ts:
        th.start()
    for th in ts:
        th.join()
    wall = time.time() - t
    robot.stop()
    out = a.bench_out or os.path.join(run, f"bench-diff-{slot}.jsonl")
    counts = {"call": 0, "alert": 0, "explanation": 0, "heard": 0}
    diffs, missing = [], 0
    with open(out, "w") as f:
        for key, p, rec in pos:
            if key not in answers:
                continue
            ans = answers[key]
            f.write(json.dumps({"key": key, "answer": ans}) + "\n")
            want = rec if ref is None else ref.get(key)
            if want is None:
                missing += 1
                continue
            fields = [k for k in counts if (k != "heard" or "heard" in want or "heard" in ans)
                      and want.get(k) != ans.get(k)]
            for k in fields:
                counts[k] += 1
            if fields:
                diffs.append({"key": key, "auction": " ".join(p["calls"]) or "-", "dealer": p["dealer"],
                              "vul": p["vul"], "hand": p["hand"], "fields": fields,
                              "reference": {k: want.get(k) for k in fields}, "now": {k: ans.get(k) for k in fields}})
    summary = {"robot": robot.name, "spec": spec, "rbb": a.rbb, "reference": a.bench_ref or "run",
               "positions": len(pos), "answered": len(answers), "errors": len(errs), "error_examples": errs[:5],
               "not_in_reference": missing, "differing_positions": len(diffs), "differing": counts,
               "wall_s": round(wall, 1), "answers": out, "first_differences": diffs[:20]}
    print(json.dumps(summary, indent=1))
    print("IDENTICAL" if not diffs and not errs and not missing else "DIFFERENT")
    # 2: the check could not run cleanly (errors, missing positions); 1: it ran
    # and found differences, a result like diff(1)'s, not a failure
    return 2 if errs or missing else (1 if diffs else 0)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0],
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--run", required=True, help="run directory (created; a rerun reuses it)")
    ap.add_argument("--a", default="rusty:card=21GF-GIB", help="robot A (table 1 NS, table 2 EW)")
    ap.add_argument("--b", default="ben:config=GIB-BBO", help="robot B")
    ap.add_argument("--count", type=int, default=200, help="random deals (or Pavlicek records)")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--pbn", help="the deals of a PBN file")
    ap.add_argument("--pavlicek", type=int, metavar="START", help="Pavlicek library records from START")
    ap.add_argument("--zrd", help="Pavlicek's rpdd.zrd (default ../rpdd-library/rpdd.zrd)")
    ap.add_argument("--workers", type=int, default=4, help="processes per robot and boards at once")
    ap.add_argument("--limit", type=int, help="play only the first N deals")
    ap.add_argument("--resume", action="store_true", help="keep the boards already played")
    ap.add_argument("--scoring", choices=["IMP", "MP"], default="IMP", help="the scoring the robots are told")
    ap.add_argument("--summary", action="store_true", help="only the summary of the boards played")
    ap.add_argument("--bench", choices=["A", "B"], help="replay a robot's recorded positions, timed")
    ap.add_argument("--heard", action="store_true",
                    help="how much of the opponents' explanations a robot with meanings read")
    ap.add_argument("--paired", metavar="BASE",
                    help="this run's A minus BASE's A on the deals both played (same B): "
                         "--run NEW --paired OLD gives NEW - OLD (BASE - RUN before 2026-12-10)")
    ap.add_argument("--bench-workers", type=int, default=1)
    ap.add_argument("--bench-positions", type=int,
                    help="positions to replay (--bench: a random 300 by default; --bench-diff: all)")
    ap.add_argument("--bench-diff", choices=["A", "B"],
                    help="replay every recorded position of this robot and report any call, alert or "
                         "explanation that differs (an identity check)")
    ap.add_argument("--bench-robot", metavar="SPEC",
                    help="--bench-diff: the robot spec to replay with (default: the run's), e.g. "
                         "rusty:card=21GF-GIB,meanings,rules=PACK,tuning=gib")
    ap.add_argument("--bench-ref", metavar="FILE",
                    help="--bench-diff: compare with an earlier --bench-diff's answers instead of the run")
    ap.add_argument("--bench-out", metavar="FILE",
                    help="--bench-diff: where to write the answers (default RUN/bench-diff-SLOT.jsonl)")
    ap.add_argument("--rbb", default=next(p for p in (os.path.join(ROOT, "target", "release", "rbb"),
                                                      os.path.join(MAIN, "target", "release", "rbb"))
                                          if os.path.exists(p) or p == os.path.join(MAIN, "target", "release", "rbb")),
                    help="rbb binary (default: this checkout's release build, else the main checkout's); "
                         "it must flush each `call --batch` answer (since 2026-11-28)")
    ap.add_argument("--dd-cache", default=os.path.join(MAIN, ".rbb-cache", "dd.jsonl"))
    ap.add_argument("--ben", default=os.environ.get("BEN_SRC", os.path.join(MAIN, ".rbb-cache", "ben", "ben-0.9.0.5")))
    ap.add_argument("--ben-python")
    ap.add_argument("--no-cache", action="store_true", help="ask a deterministic robot live, not its answer cache")
    ap.add_argument("--verify-cache", type=int, metavar="N",
                    help="ask N random cached positions of each cached robot live; nonzero exit on a difference")
    ap.add_argument("--warm-cache", nargs="+", metavar="RUN",
                    help="fill the answer cache from these runs' boards.jsonl (same robot spec and scoring)")
    ap.add_argument("--mem-estimate", action="store_true",
                    help="print the GB this run's robots need at most (cpu-gate.sh asks) and exit")
    a = ap.parse_args()

    if a.mem_estimate:
        # Nothing else is done: the CPU gate runs this before admitting.
        workers = a.bench_workers if a.bench else a.workers
        print(f"{sum(make_robot(x, a).mem_gb(workers) for x in (a.a, a.b)):.1f}")
        return

    run = os.path.abspath(a.run)
    os.makedirs(os.path.join(run, "logs"), exist_ok=True)
    mpath = os.path.join(run, "match.json")
    old = json.load(open(mpath)) if os.path.exists(mpath) else None
    if a.paired:
        return paired(run, os.path.abspath(a.paired))
    if a.warm_cache or a.verify_cache:
        bad = 0
        for spec in (a.a, a.b):
            r = make_robot(spec, a)
            if not r.deterministic:
                continue
            if a.warm_cache:
                bad += warm_cache(r, spec, a.scoring, [os.path.abspath(x) for x in a.warm_cache])
            if a.verify_cache:
                bad += verify_cache(r, a.verify_cache, a.workers, os.path.join(run, "logs"))
        sys.exit(1 if bad else 0)
    if a.summary or a.bench or a.heard or a.bench_diff:
        if not old:
            sys.exit(f"{run}: no match.json")
        if a.bench_diff:
            sys.exit(bench_diff(a, run, old))
        if a.bench:
            return bench(a, run, old)
        if a.heard:
            return heard_report(a, run, old)
        return finish(run, load_boards(run), old)

    if a.pbn:
        src = f"pbn {os.path.abspath(a.pbn)}"
    elif a.pavlicek is not None:
        src = f"pavlicek {a.pavlicek} count {a.count}"
    else:
        src = f"random seed {a.seed} count {a.count}"
    A, B = (with_cache(make_robot(x, a), a.no_cache) for x in (a.a, a.b))
    settings = {"robots": {"A": a.a, "B": a.b}, "names": {"A": A.name, "B": B.name}, "deals": src,
                "scoring": a.scoring, "event": os.path.basename(run)}
    if old:
        if old["deals"] != src:
            sys.exit(f"{run} holds the deals of {old['deals']!r}, not {src!r}: use another --run")
        if a.resume and (old["robots"] != settings["robots"] or old["scoring"] != a.scoring):
            sys.exit(f"{run}: --resume with other robots or scoring than {old['robots']} {old['scoring']}")
    with open(mpath, "w") as f:
        json.dump(settings, f, indent=1)

    deals = make_deals(a, run)
    if a.limit:
        deals = deals[:a.limit]
    rows = dd_rows(a, run, deals)
    bpath = os.path.join(run, "boards.jsonl")
    done = load_boards(run) if a.resume else {}
    if not a.resume and os.path.exists(bpath):
        os.remove(bpath)
    todo = [d for d in deals if d["board"] not in done]
    log(f"{len(deals)} deals, {len(done)} already played, {len(todo)} to play; A = {A.name}, B = {B.name}")

    logs = os.path.join(run, "logs")
    startup = {}
    for r in (A, B):
        t = time.time()
        r.start(a.workers, logs)
        startup[r.name] = f"{time.time() - t:.1f} s for {a.workers}"
        log(f"{r.name}: {a.workers} workers up in {time.time() - t:.1f} s")

    q = queue.Queue()
    for d in todo:
        q.put(d)
    lock = threading.Lock()
    errors, played = [], [0]
    bf = open(bpath, "a")
    t0 = time.time()

    def worker():
        while True:
            try:
                d = q.get_nowait()
            except queue.Empty:
                return
            try:
                b = play_board(d, dd_row(rows, d), A, B, a.scoring)
            except Exception as e:  # noqa: BLE001 - reported; --resume retries it
                with lock:
                    errors.append(f"board {d['board']}: {type(e).__name__}: {e}")
                    log(errors[-1])
                continue
            with lock:
                bf.write(json.dumps(b) + "\n")
                bf.flush()
                done[b["board"]] = b
                played[0] += 1
                n = played[0]
                if n % 10 == 0 or n == len(todo):
                    el = time.time() - t0
                    imps = [x["imps_a"] for x in done.values()]
                    log(f"{n}/{len(todo)} boards, {el / n:.2f} s a board ({a.workers} workers), "
                        f"A {sum(imps) / len(imps):+.2f} IMPs a board so far")

    try:
        ts = [threading.Thread(target=worker) for _ in range(a.workers)]
        for th in ts:
            th.start()
        for th in ts:
            th.join()
    finally:
        bf.close()
        A.stop()
        B.stop()
    wall = time.time() - t0
    for e in errors:
        log(f"match: {e}")
    cache = {r.name: {"cached": r.hits, "asked": r.misses} for r in (A, B) if isinstance(r, Cached)}
    for k, v in cache.items():
        log(f"{k}: {v['cached']:,} cached, {v['asked']:,} asked")
    info = {"boards": played[0], "workers": a.workers, "wall_s": round(wall, 1), "cache": cache,
            "boards_per_hour": round(3600 * played[0] / wall) if wall else None, "startup": startup,
            "errors": errors, "ben_rss_mb": {r.name: r.pool.rss_mb for r in (A, B) if r.kind == "ben"}}
    keep = {d["board"] for d in deals}
    finish(run, {k: v for k, v in done.items() if k in keep}, settings, info)


if __name__ == "__main__":
    main()
