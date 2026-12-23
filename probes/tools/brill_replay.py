#!/usr/bin/env python3
"""Replay our Brill daily tables with today's engine: how would we have
scored, bidding only, with the rules as they are now?

    probes/tools/brill_replay.py [FIELD.pbn ...] [--card 21GF-GIB] [--ew-card Brill]
        [--check 10] [--offline] [--out-dir .rbb-cache/brill]

With no files, every `.rbb-cache/brill/<date>/daily-*-field.pbn` of the
main checkout. For each of our tables (South = `--us`, Rusty):

1. Walk the actual auction; at each South turn ask today's engine (`rbb
   call`, the card, the event's scoring). Up to the first South call that
   differs, the actual auction stands.
2. From there the auction goes on: South from our engine; North, East and
   West from Thorvald Aagaard's public Brill service (`GET /bid`, the seat
   API's encodings: rusty-seat-service docs/seat-api.txt §3), until it ends.
   No `meanings` are sent (Brill reads our calls by its own system).
3. Determinism check: on `--check` boards (default 10) whose auction does
   not change at South, every Brill call of the actual auction is asked of
   the service again and compared with the PBN. A low match rate means the
   replay also measures today's Brill, not only today's Rusty.
4. Score: the replayed and the actual contract each at double dummy (`rbb
   dd`), against every other table's contract at double dummy on the same
   board (brill_report's "bidding" column): MP% in MP events, cross-IMPs
   in IMP events.
5. Report: `<out-dir>/replay-<card>.md` and `.json`.

Courtesy to the service (one person runs it): sequential, at most one
request a second, a descriptive User-Agent, every answer cached by (hand,
ctx, dealer, seat, vul, matchtype) under the main checkout's
`.rbb-cache/brill-service/bid/` and never fetched again, so a rerun
resumes; a stop after 5 consecutive failures (rerun to resume).
`--offline` uses the cache only (a board that needs a fetch is skipped).
`--brill-url http://localhost:5200` asks a local container of Brill's
private image instead (test use only; `scripts/brill-local.sh start`):
no rate limit, answers cached apart under
`.rbb-cache/brill-local/<image digest>/bid/` (brill_local.py).

`--card` is a stock name (the pack's `cards/json/<name>.json` where there is
one, as `rbb` plays it, else `cards/bbsa/<name>.bbsa`: stock_cards.py) or a file; a card that does
not exist is reported and the run skipped. It is North-South's (our engine
gives a side one card, so South and partner share it); `--ew-card` reads
the opponents with another (default: the same). The plan for the dailies is
`--card Brill`: Rusty plays Brill's card.
Build first: `./dev-build.sh --ci build --release -p rbb-cli`.

Several cards at once (the net gain or loss of each, same boards):

    ./cpu-gate.sh -c 4 probes/tools/brill_replay.py --last 7 \\
        --cards "Brill-GIB-BBO;21GF-DEFAULT;Standard-Modern-Precision-KK" \\
        --brill-url http://localhost:5200

`--cards` takes stock names or card files, separated by `;` (or `,`),
repeatable. A variant is `CARD[+tuning=P][+path=value]...`: `--tuning P`
for that card, and a card field set on a copy of its JSON (dotted path,
the value read as JSON, else text; a path the card lacks is an error).
`--variants FILE.toml` names variants: `[[variant]]` with `name`, `card`,
optional `ew_card`, `tuning`, `set = ["path=value"]`. `--tuning` and
`--set` on the command line apply to every card. Each card writes its own
`replay-<name>.md/.json`; more than one also writes `replay-cards.md/json`:
per card and event type (daily IMP, MP, and the strongest-hand events) and
overall, the boards replayed, those whose auction changed, the net change
against our actual result (IMPs, MP%) with a 95% interval and even/odd
board halves, the biggest swings, and a paired card-against-card table.

Selection: `--since`, `--until` (YYYY-MM-DD), `--last N` days, `--events
imp,mp,imp-sh,mp-sh` (the declare-only and defend-only events have no
bidding and are skipped). Data: the main checkout's `.rbb-cache/brill` and
the daily job's copy (`~/Library/Application Support/launchd-jobs/
brill-daily/repo/.rbb-cache/brill`, read only) merged by day, the larger
file of a name winning; `--brill-dir` (repeatable) names others instead.
Engine: `--rbb` or the newest release binary found (highest version, then
newest build) among the main checkout's and its worktrees'; the report
gives its version and rules. In the dailies we bid South only, Brill is
partner and opponents (the PBN's `Rusty:`-prefixed notes confirm it, and
the report counts the seats); a table where we hold other seats of one side
is replayed for all of them, one where we hold both sides is skipped.
No card is told to Brill: it reads our calls by its own system, as live.
"""

import argparse
import glob
import hashlib
import json
import math
import os
import re
import subprocess
import sys
import time
import tomllib
import urllib.error
import urllib.parse
import urllib.request
from collections import Counter, defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import brill_local  # noqa: E402
import brill_report as br  # noqa: E402

ROOT = br.ROOT
BASE = brill_local.PUBLIC
UA = "rusty-bidding-bot brill_replay (rick.wilson.ca@gmail.com)"
SEATS = "NESW"


def main_checkout():
    """The main checkout: a worktree shares its caches, so they outlive it."""
    try:
        g = subprocess.run(["git", "rev-parse", "--path-format=absolute", "--git-common-dir"],
                           capture_output=True, text=True, check=True, cwd=ROOT).stdout.strip()
        return os.path.dirname(g)
    except (subprocess.CalledProcessError, OSError):
        return ROOT


MAIN = main_checkout()
CACHE = os.path.join(MAIN, ".rbb-cache")


# ------------------------------------------------------------------ Brill

TOKEN = {"Pass": "--", "X": "Db", "XX": "Rd"}


def ctx_of(calls):
    return "".join(TOKEN.get(c) or (c[0] + ("N" if c.endswith("NT") else c[1])) for c in calls)


def from_brill(bid):
    c = br.norm_call(bid.replace("--", "P").replace("Db", "X").replace("Rd", "XX"))
    if c is None:
        raise ValueError(f"unreadable call {bid!r}")
    return c


def vul_brill(v):
    return br.vul_arg(v)  # None, NS, EW, All: the seat API's spelling


class Brill:
    def __init__(self, args):
        self.base = (args.brill_url or BASE).rstrip("/")
        self.local = not brill_local.is_public(self.base)
        if self.local and not args.offline:
            brill_local.require_up(self.base)
        root = brill_local.cache_root(CACHE, self.base)
        self.dir = os.path.join(root, "bid")
        os.makedirs(self.dir, exist_ok=True)
        self.offline = args.offline
        # The public service: at most one request a second. A local
        # container: no limit (the replay is sequential anyway).
        self.interval = 0.0 if self.local else max(1.0, args.interval)
        self.last = 0.0
        self.fails = 0
        self.fetched = 0
        self.hits = 0
        self.errors = 0
        self.log = os.path.join(root, "replay-failures.jsonl")
        # The explanation of each answer, by (ctx, seat): what Brill would
        # tell the opponents (seat API `meanings`).
        self.said = {}

    def key(self, q):
        return hashlib.sha1(json.dumps(q, sort_keys=True).encode()).hexdigest()

    def bid(self, hand, calls, dealer, seat, vul, scoring):
        q = {"hand": br.sorted_hand(hand), "ctx": ctx_of(calls), "dealer": dealer, "seat": seat,
             "vul": vul_brill(vul), "matchtype": scoring}
        path = os.path.join(self.dir, self.key(q) + ".json")
        if os.path.exists(path):
            self.hits += 1
            with open(path) as f:
                ans = json.load(f)["answer"]
            self.said[(q["ctx"], seat)] = ans.get("explanation") or ""
            return from_brill(ans["bid"])
        if self.offline:
            raise LookupError("not cached (offline)")
        url = f"{self.base}/bid?" + urllib.parse.urlencode({**q, "details": "false"})
        delay = 2.0
        while True:
            wait = self.last + self.interval - time.time()
            if wait > 0:
                time.sleep(wait)
            self.last = time.time()
            try:
                req = urllib.request.Request(url, headers={"User-Agent": UA, "Accept": "application/json"})
                with urllib.request.urlopen(req, timeout=60) as r:
                    raw = r.read()
                ans = json.loads(raw)
                call = from_brill(ans["bid"])
                self.said[(q["ctx"], seat)] = ans.get("explanation") or ""
                tmp = path + ".tmp"
                with open(tmp, "w") as f:
                    json.dump({"query": q, "answer": ans,
                               "time": time.strftime("%Y-%m-%dT%H:%M:%S")}, f)
                os.replace(tmp, path)
                self.fails = 0
                self.fetched += 1
                return call
            except (urllib.error.URLError, ValueError, KeyError, TimeoutError, OSError) as e:
                self.errors += 1
                self.fails += 1
                code = getattr(e, "code", None)
                with open(self.log, "a") as f:
                    f.write(json.dumps({"query": q, "error": str(e)[:300], "code": code,
                                        "time": time.strftime("%Y-%m-%dT%H:%M:%S")}) + "\n")
                print(f"  Brill error {q['seat']} ctx={q['ctx']!r}: {str(e)[:120]}", flush=True)
                if self.fails >= 5:
                    raise SystemExit("stopping: 5 consecutive Brill failures; rerun to resume")
                if code and 400 <= code < 500 and code != 429:
                    raise LookupError(f"refused ({code})")
                time.sleep(delay)
                delay = min(delay * 4, 300)


# ----------------------------------------------------------------- engine

def find_card(card):
    for p in (br.stock_cards.card_file(card) or "", card):
        if os.path.isfile(p):
            return os.path.abspath(p)
    return None


def rule_id(rule):
    if not rule:
        return "(no rule)"
    return f"{rule['file'].split('conventions/')[-1]}:{rule['line']}"


class Engine:
    def __init__(self, args, card, ew_card=None, tuning=None):
        self.rbb, self.card = args.rbb, card
        self.meanings = args.meanings
        self.ew = ["--ew-card", ew_card] if ew_card else []
        if tuning:
            self.ew += ["--tuning", tuning]
        # The rules: compiled in unless --rules (a pack checkout), at
        # --rules-at when given.
        self.rules = (["--rules", args.rules] if args.rules else []) + (
            ["--rules-at", args.rules_at] if args.rules and args.rules_at else [])
        self.memo = {}

    def call(self, hand, calls, dealer, vul, scoring, heard=None):
        """`heard`: the opponents' explanations, aligned with `calls`
        (passed as `--meanings` unless `--meanings none`)."""
        said = []
        if heard and self.meanings != "none":
            said = [said_text(h, self.meanings) for h in heard]
            if not any(said):
                said = []
        k = (hand, tuple(calls), dealer, vul, scoring, tuple(said))
        if k not in self.memo:
            extra = ["--meanings", json.dumps(said)] if said else []
            d = br.run_json([self.rbb, "call", br.sorted_hand(hand), "-a", " ".join(calls),
                             "-d", dealer, "-v", br.vul_arg(vul), "-s", scoring, "-c", self.card,
                             *self.ew, *self.rules, *extra, "--json"])
            self.memo[k] = {"call": br.call_name(d["call"]), "rule": rule_id(d.get("rule")),
                            "module": (d.get("rule") or {}).get("module") or "(no rule)",
                            "explanation": d.get("explanation") or ""}
        return self.memo[k]


def said_text(text, mode):
    """An explanation as the opponents would hear it: `full` as Brill gives
    it, `text` its readable part only (before ` :: ` or a PBN note's
    ` [rule]`)."""
    text = text or ""
    if mode == "text":
        for sep in (" :: ", "::", " ["):
            if sep in text:
                text = text.split(sep, 1)[0]
    return text.strip()


# ----------------------------------------------------------------- replay

def seat_at(first, i):
    return SEATS[(SEATS.index(first) + i) % 4]


def replay(t, scoring, eng, brill):
    """The board replayed: (calls, divergence index or None, first changed
    call info). Raises LookupError when a needed Brill answer is missing."""
    actual = [c for c, _ in t["calls"]]
    notes = ["" if n in (None, "?") else n for _, n in t["calls"]]
    first = t["first"]
    calls, div, change = [], None, None
    heard = []

    mine = t.get("our_seats") or "S"

    def hear(i, text):
        # We bid North-South only: we hear East and West.
        heard.append(text if seat_at(first, i) in ("E", "W") else "")

    for i, c in enumerate(actual):
        if seat_at(first, i) in mine:
            e = eng.call(t["hands"][seat_at(first, i)], calls, first, t["vul"], scoring, heard)
            if e["call"] != c:
                div, change = i, {**e, "was": c, "index": i, "prefix": " ".join(calls)}
                calls.append(e["call"])
                hear(i, "")
                break
        calls.append(c)
        hear(i, notes[i])
    if div is None:
        return calls, None, None
    while not br.auction_complete(calls):
        if len(calls) > 80:
            raise RuntimeError("auction did not end")
        s = seat_at(first, len(calls))
        i = len(calls)
        if s in mine:
            calls.append(eng.call(t["hands"][s], calls, first, t["vul"], scoring, heard)["call"])
            hear(i, "")
        else:
            ctx = ctx_of(calls)
            calls.append(brill.bid(t["hands"][s], calls, first, s, t["vul"], scoring))
            hear(i, brill.said.get((ctx, s), ""))
    return calls, div, change


def determinism(t, scoring, brill):
    """Brill's calls along the actual auction against the PBN's."""
    actual = [c for c, _ in t["calls"]]
    out = []
    for i, c in enumerate(actual):
        s = seat_at(t["first"], i)
        if s in (t.get("our_seats") or "S"):
            continue
        got = brill.bid(t["hands"][s], actual[:i], t["first"], s, t["vul"], scoring)
        out.append({"i": i, "seat": s, "pbn": c, "now": got, "prefix": " ".join(actual[:i])})
    return out


# ---------------------------------------------------------------- scoring

def contract_of(calls, first):
    return br.final_contract([(c, None) for c in calls], first)


def score_dd(contract, row, vul):
    if contract is None:
        return 0, None
    tr = br.dd_of(row, contract[3], contract[1])
    return br.ns_score(contract, tr, vul), tr


def mean_se(xs):
    if not xs:
        return None, None
    m = sum(xs) / len(xs)
    if len(xs) < 2:
        return m, None
    sd = math.sqrt(sum((x - m) ** 2 for x in xs) / (len(xs) - 1))
    return m, sd / math.sqrt(len(xs))


# ------------------------------------------------------------ selection

DAILY_JOB = os.path.expanduser("~/Library/Application Support/launchd-jobs/brill-daily/repo/"
                               ".rbb-cache/brill")
KINDS = {"imp": "imp", "mp": "mp", "imp-strongest-hand": "imp-sh", "mp-strongest-hand": "mp-sh"}
KIND_NAME = {"imp": "Daily IMP", "mp": "Daily MP", "imp-sh": "IMP strongest hand",
             "mp-sh": "MP strongest hand"}
FILE_RE = re.compile(r"^daily-(.+?)-(\d{4}-\d\d-\d\d)-field\.pbn$")


def kind_of_event(name):
    """The event type of an `[Event]` name, None for declare/defend only."""
    n = name.lower()
    if "declare only" in n or "defend only" in n:
        return None
    sh = "strongest" in n
    imp = "imp" in n
    return ("imp" if imp else "mp") + ("-sh" if sh else "")


def discover(dirs):
    """{(date, kind): (path, source dir)} over the directories'
    `<day>/daily-*-field.pbn`, the larger file of a name winning (a partial
    save of the same mail is smaller)."""
    found, skipped = {}, Counter()
    for d in dirs:
        for p in glob.glob(os.path.join(d, "*", "daily-*-field.pbn")):
            m = FILE_RE.match(os.path.basename(p))
            if not m:
                continue
            raw, date = m.groups()
            kind = KINDS.get(raw)
            if kind is None:
                skipped[raw] += 1
                continue
            k = (date, kind)
            if k not in found or os.path.getsize(p) > os.path.getsize(found[k][0]):
                found[k] = (p, d)
    return found, skipped


def select(found, args):
    dates = sorted({d for d, _ in found})
    if args.since:
        dates = [d for d in dates if d >= args.since]
    if args.until:
        dates = [d for d in dates if d <= args.until]
    if args.last:
        dates = dates[-args.last:]
    kinds = {k.strip() for k in args.events.split(",") if k.strip()}
    bad = kinds - set(KIND_NAME)
    if bad:
        raise SystemExit(f"--events: unknown {sorted(bad)}; known {sorted(KIND_NAME)}")
    return [(k, v) for k, v in sorted(found.items()) if k[0] in dates and k[1] in kinds]


def load_tables(paths, us):
    """Tables of the files; each gets `kind` (event type, None for declare
    or defend only) and `our_seats` (the seats named `us`)."""
    games = []
    for p in paths:
        with open(p, encoding="utf-8", errors="replace") as f:
            games.extend(br.parse_pbn(f.read()))
    tables, bad = br.tables_of(games, us)
    usre = re.compile(us, re.I)
    for t in tables:
        t["kind"] = kind_of_event(t["event"])
        seats = "".join(s for s, k in (("N", "north"), ("E", "east"), ("S", "south"),
                                       ("W", "west")) if usre.fullmatch(t[k]))
        t["our_seats"] = seats
        t["ours"] = bool(seats)
    return tables, bad


# --------------------------------------------------------- engine, cards

def rbb_version(path):
    try:
        out = subprocess.run([path, "--version"], capture_output=True, text=True,
                             timeout=20).stdout
    except (OSError, subprocess.SubprocessError):
        return None
    m = re.search(r"rbb (\d+)\.(\d+)\.(\d+).*?rule language (\d+)", out)
    return (tuple(int(x) for x in m.groups()), out.strip()) if m else None


def newest_rbb():
    """The newest release binary: highest version, then newest build, among
    the main checkout's and its worktrees' `target/release/rbb`."""
    cands = {br.RBB, os.path.join(MAIN, "target", "release", "rbb")}
    cands |= set(glob.glob(os.path.join(os.path.dirname(MAIN), "rbb-worktrees", "*",
                                        "target", "release", "rbb")))
    best = None
    for c in cands:
        if not os.access(c, os.X_OK):
            continue
        v = rbb_version(c)
        if v:
            key = (v[0], os.path.getmtime(c))
            if best is None or key > best[0]:
                best = (key, c)
    if not best:
        raise SystemExit("no rbb binary found: build one or pass --rbb")
    return best[1]


def engine_info(args):
    v = rbb_version(args.rbb)
    info = {"rbb": args.rbb, "version": v[1] if v else "?",
            "built": time.strftime("%Y-%m-%d %H:%M", time.localtime(os.path.getmtime(args.rbb))),
            "auto": args.rbb_auto}
    if args.rules:
        info["rules"] = args.rules + (f" at {args.rules_at}" if args.rules_at else "")
    else:
        try:
            ref = subprocess.run([args.rbb, "bid", "reference"], capture_output=True, text=True,
                                 timeout=120).stdout.splitlines()
            info["rules"] = next((ln.lstrip("# ") for ln in ref[:4] if "rules" in ln),
                                 "compiled in")
        except (OSError, subprocess.SubprocessError):
            info["rules"] = "compiled in"
    return info


def slug(text):
    return re.sub(r"[^A-Za-z0-9._-]+", "_", text).strip("_")[:80] or "card"


def parse_cards(args):
    """The variants: [{label, card, ew_card, tuning, set: [path=value]}]."""
    out = []
    for spec in args.cards or []:
        for item in (spec.split(";") if ";" in spec else spec.split(",")):
            item = item.strip()
            if not item:
                continue
            name, *mods = item.split("+")
            v = {"label": item, "card": name.strip(), "ew_card": args.ew_card,
                 "tuning": args.tuning, "set": list(args.set or [])}
            for m in mods:
                k, eq, val = m.partition("=")
                if not eq:
                    raise SystemExit(f"--cards {item!r}: modifier {m!r} is not key=value")
                if k.strip() == "tuning":
                    v["tuning"] = val.strip()
                else:
                    v["set"].append(m.strip())
            out.append(v)
    if args.variants:
        with open(args.variants, "rb") as f:
            for e in tomllib.load(f).get("variant", []):
                out.append({"label": e["name"], "card": e["card"],
                            "ew_card": e.get("ew_card", args.ew_card),
                            "tuning": e.get("tuning", args.tuning),
                            "set": list(args.set or []) + list(e.get("set", []))})
    if not out:
        out.append({"label": args.card, "card": args.card, "ew_card": args.ew_card,
                    "tuning": args.tuning, "set": list(args.set or [])})
    labels = [v["label"] for v in out]
    if len(set(labels)) != len(labels):
        raise SystemExit("--cards: duplicate variants")
    return out


def card_with_sets(path, sets, rbb, label):
    """A copy of the card JSON with `path=value` set, in the cache."""
    if path.endswith(".bbsa"):
        card = br.run_json([rbb, "card", "import-bbsa", path])
    else:
        with open(path) as f:
            card = json.load(f)
    for item in sets:
        k, _, val = item.partition("=")
        if k.startswith("tuning."):
            raise SystemExit(f"--set {item}: tuning values are not settable here; use +tuning=P")
        try:
            val = json.loads(val)
        except ValueError:
            pass
        node, parts = card, k.split(".")
        for q in parts[:-1]:
            if not isinstance(node, dict) or q not in node:
                raise SystemExit(f"--set {item}: the card has no {k!r}")
            node = node[q]
        if not isinstance(node, dict) or parts[-1] not in node:
            raise SystemExit(f"--set {item}: the card has no {k!r}")
        node[parts[-1]] = val
    d = os.path.join(CACHE, "replay-cards")
    os.makedirs(d, exist_ok=True)
    out = os.path.join(d, slug(label) + "-" + hashlib.sha1(
        json.dumps([path, sets]).encode()).hexdigest()[:8] + ".json")
    with open(out, "w") as f:
        json.dump(card, f, indent=1)
    return out


# ----------------------------------------------------------------- run

def seat_check(tables, us):
    """Which seats we hold by the names, and which seats' calls carry our
    `Rusty:` notes (explanations written by us)."""
    prefix = (re.sub(r"[^A-Za-z0-9 _-]", "", us) or "Rusty") + ":"
    named, noted = Counter(), Counter()
    for t in tables:
        if not t["ours"] or t["kind"] is None:
            continue
        named[(t["kind"], t["our_seats"])] += 1
        seats = "".join(sorted({seat_at(t["first"], i) for i, (_, n) in enumerate(t["calls"])
                                if n and str(n).startswith(prefix)}))
        noted[(t["kind"], seats)] += 1
    return named, noted


def replay_card(var, ours, args, brill, dd, ev_scoring):
    """Replay every board for one variant: (records, missing)."""
    card = find_card(var["card"])
    if card is None:
        print(f"card {var['card']!r} not found (a stock card or a path): skipped",
              file=sys.stderr)
        return None, None
    if var["set"]:
        card = card_with_sets(card, var["set"], args.rbb, var["label"])
    ew = find_card(var["ew_card"]) if var["ew_card"] else None
    if var["ew_card"] and ew is None:
        print(f"card {var['ew_card']!r} not found: skipped", file=sys.stderr)
        return None, None
    eng = Engine(args, card, ew, var["tuning"])
    records, missing = [], []
    for n, ((ev, date, bno), t, field) in enumerate(ours, 1):
        scoring = ev_scoring[(ev, date)]
        try:
            calls, div, change = replay(t, scoring, eng, brill)
        except LookupError as e:
            missing.append(f"{ev} board {bno}: {e}")
            continue
        except RuntimeError as e:
            missing.append(f"{ev} board {bno}: engine: {e}")
            continue
        row = dd[t["deal"]]
        actual = [c for c, _ in t["calls"]]
        ca = t["contract"]
        cr = contract_of(calls, t["first"]) if div is not None else ca
        a_ns, a_tr = score_dd(ca, row, t["vul"])
        r_ns, r_tr = score_dd(cr, row, t["vul"])
        others = [score_dd(o["contract"], row, o["vul"])[0] for o in field]
        fn = br.mp_percent if scoring == "MP" else br.cross_imps
        rec = {
            "event": ev, "kind": t["kind"], "date": date, "board": bno, "scoring": scoring,
            "dealer": t["first"], "vul": t["vul"], "hands": t["hands"], "deal": t["deal"],
            "actual": actual, "replay": calls, "diverge": div, "change": change,
            "actual_contract": ca, "replay_contract": cr, "actual_dd_tricks": a_tr,
            "replay_dd_tricks": r_tr, "actual_ns_dd": a_ns, "replay_ns_dd": r_ns,
            "field_n": len(field), "field_contracts": [o["contract"] for o in field],
            "actual_score": fn(a_ns, others), "replay_score": fn(r_ns, others),
            "par_ns": row["par_ns"], "par": row["par"],
        }
        if rec["actual_score"] is not None:
            rec["delta"] = rec["replay_score"] - rec["actual_score"]
        records.append(rec)
        if div is not None:
            print(f"[{var['label']} {n}/{len(ours)}] {date} {ev} b{bno}: S {change['was']} -> "
                  f"{change['call']} ({change['rule']}); {br.fmt_contract(ca)} -> "
                  f"{br.fmt_contract(cr)}; {scoring} {rec.get('delta', 0):+.1f}", flush=True)
    return records, missing


def run(args):
    variants = parse_cards(args)
    args.rbb_auto = args.rbb is None
    args.rbb = args.rbb or newest_rbb()
    info = engine_info(args)
    print(f"engine {info['version']} ({args.rbb}, built {info['built']}); rules {info['rules']}",
          flush=True)

    # data
    skipped = Counter()
    if args.pbn:
        paths, sources = args.pbn, {"files given": len(args.pbn)}
    else:
        dirs = args.brill_dir or [os.path.join(CACHE, "brill"), DAILY_JOB]
        dirs = [d for d in dirs if os.path.isdir(d)]
        found, skipped = discover(dirs)
        chosen = select(found, args)
        paths = [v[0] for _, v in chosen]
        sources = dict(Counter(v[1] for _, v in chosen))
    if not paths:
        raise SystemExit("no field PBN files selected")
    tables, warnings = load_tables(paths, args.us)
    named, noted = seat_check(tables, args.us)
    dd = br.dd_tables(tables, args.rbb, args.dd_cache)

    brill = Brill(args)
    boards = defaultdict(list)
    for t in tables:
        boards[(t["event"], t["date"], t["board"])].append(t)
    ev_tables = defaultdict(list)
    for (ev, date, _), ts in boards.items():
        ev_tables[(ev, date)].extend(ts)
    ev_scoring = {k: br.event_scoring(v, "MP") for k, v in ev_tables.items()}

    ours, unsupported = [], []
    for key in sorted(boards, key=lambda k: (k[1], k[0], int(k[2]) if k[2].isdigit() else 0)):
        bt = boards[key]
        us = [t for t in bt if t["ours"]]
        if not us:
            continue
        t = us[0]
        if t["kind"] is None:
            continue
        if not t["our_seats"] or set(t["our_seats"]) - set("NS"):
            unsupported.append(f"{key[0]} board {key[2]}: we hold {t['our_seats']} "
                               "(only North and/or South supported)")
            continue
        field = [o for o in bt if o is not t and o["deal"] == t["deal"]]
        ours.append((key, t, field))
    days = sorted({k[1] for k, _, _ in ours})
    print(f"{len(paths)} files, {len(ours)} of our boards, {len(days)} days "
          f"({days[0] if days else '-'} .. {days[-1] if days else '-'}), "
          f"{len(variants)} card(s)", flush=True)

    data = {"files": len(paths), "boards": len(ours), "days": days, "sources": sources,
            "skipped_events": dict(skipped), "unsupported": unsupported,
            "seats_named": {f"{k[0]} {k[1]}": v for k, v in sorted(named.items(), key=str)},
            "seats_noted": {f"{k[0]} {k[1] or '-'}": v for k, v in sorted(noted.items(), key=str)}}
    results = []
    os.makedirs(args.out_dir, exist_ok=True)
    for var in variants:
        records, missing = replay_card(var, ours, args, brill, dd, ev_scoring)
        if records is not None:
            results.append((var, records, missing))
    if not results:
        return 2

    # determinism check on boards unchanged under the first card
    det = []
    if args.check:
        unchanged = {(r["event"], r["date"], r["board"]) for r in results[0][1]
                     if r["diverge"] is None}
        same = [(t, ev_scoring[k[:2]]) for (k, t, _) in ours if k in unchanged]
        step = max(1, len(same) // args.check)
        for t, scoring in same[::step][:args.check]:
            try:
                det.append({"event": t["event"], "board": t["board"],
                            "calls": determinism(t, scoring, brill)})
            except LookupError as e:
                results[0][2].append(f"determinism {t['event']} board {t['board']}: {e}")

    outs = []
    for var, records, missing in results:
        cardpath = find_card(var["card"])
        report = summarize(records, det, args, cardpath, missing, warnings, brill)
        report.update({"variant": var, "engine": info, "data": data})
        plain = len(variants) == 1 and not var["set"] and not var["tuning"]
        stem = os.path.join(args.out_dir, "replay-" + (
            os.path.splitext(os.path.basename(cardpath))[0] if plain else slug(var["label"])))
        with open(stem + ".json", "w") as f:
            json.dump(report, f, ensure_ascii=False, indent=1, default=list)
        with open(stem + ".md", "w") as f:
            f.write(render(report))
        outs.append(stem)
    if len(results) > 1:
        multi = multi_summary(results, info, data, args)
        stem = os.path.join(args.out_dir, "replay-cards")
        with open(stem + ".json", "w") as f:
            json.dump(multi, f, ensure_ascii=False, indent=1, default=list)
        with open(stem + ".md", "w") as f:
            f.write(render_multi(multi))
        outs.append(stem)
        print(render_multi(multi, brief=True))
    print(f"Brill: {brill.fetched} fetched, {brill.hits} cached, {brill.errors} errors")
    for o in outs:
        print(f"-> {o}.md")
    return 0


# ---------------------------------------------------------------- report

def mean_ci(xs):
    """(mean, 95% half-width, n) of xs."""
    m, se = mean_se(xs)
    return m, (1.96 * se if se is not None else None), len(xs)


def norm_delta(r):
    """A board's change in IMPs: MP% points x 0.12 (a top is about 12 IMPs)
    for ranking and pooling the two kinds of event only."""
    return r["delta"] * 0.12 if r["scoring"] == "MP" else r["delta"]


def board_parity(r):
    return int(r["board"]) % 2 if str(r["board"]).isdigit() else 0


def agg(recs, f=lambda r: r["delta"]):
    out = {"boards": len(recs), "changed": sum(1 for r in recs if r["diverge"] is not None),
           "contract_changed": sum(1 for r in recs if r["replay_contract"] != r["actual_contract"])}
    sc = [r for r in recs if r.get("delta") is not None]
    if sc:
        out["scored"] = len(sc)
        out["actual"], out["actual_se"] = mean_se([r["actual_score"] for r in sc])
        out["replay"], out["replay_se"] = mean_se([r["replay_score"] for r in sc])
        d = [f(r) for r in sc]
        out["delta"], out["delta_se"] = mean_se(d)
        out["ci95"] = 1.96 * out["delta_se"] if out["delta_se"] is not None else None
        out["net"] = sum(d)
        out["even"] = mean_se([f(r) for r in sc if board_parity(r) == 0])[0]
        out["odd"] = mean_se([f(r) for r in sc if board_parity(r) == 1])[0]
    return out


KIND_ORDER = ["imp", "mp", "imp-sh", "mp-sh"]


def by_kind(records):
    """Rows (label, is_mp, agg, in_native_units) per event type present, the
    IMP and MP events together, and everything in IMPs (MP% x 0.12)."""
    rows = []
    for k in KIND_ORDER:
        rs = [r for r in records if r["kind"] == k]
        if rs:
            rows.append((KIND_NAME[k], k.startswith("mp"), agg(rs)))
    imp = [r for r in records if r["scoring"] == "IMP"]
    mp = [r for r in records if r["scoring"] == "MP"]
    if imp and mp:
        rows.append(("All IMP events", False, agg(imp)))
        rows.append(("All MP events", True, agg(mp)))
    rows.append(("**Overall (IMP-equivalent; MP% x 0.12)**", False, agg(records, norm_delta)))
    return rows


def summarize(records, det, args, card, missing, warnings, brill):
    by_event = defaultdict(list)
    by_day = defaultdict(lambda: defaultdict(list))
    by_type = defaultdict(list)
    for r in records:
        by_event[(r["date"], r["event"])].append(r)
        by_day[r["date"]][r["scoring"]].append(r)
        by_type[r["scoring"]].append(r)
    dcalls = [c for d in det for c in d["calls"]]
    origin = Counter(r["change"]["rule"] for r in records if r["change"])
    origin_mod = Counter(r["change"]["module"] for r in records if r["change"])
    return {
        "card": os.path.relpath(card, ROOT), "commit": git_head(), "generated": time.strftime("%Y-%m-%d %H:%M"),
        "events": [{"date": d, "event": e, "scoring": rs[0]["scoring"], **agg(rs)}
                   for (d, e), rs in sorted(by_event.items())],
        "days": [{"date": d, "scoring": s, **agg(rs)} for d in sorted(by_day)
                 for s, rs in sorted(by_day[d].items())],
        "totals": {s: agg(rs) for s, rs in sorted(by_type.items())},
        "all": agg(records),
        "by_kind": [{"label": lb, "mp": mp, **a} for lb, mp, a in by_kind(records)],
        "origin_rule": origin.most_common(), "origin_module": origin_mod.most_common(),
        "determinism": {"boards": len(det), "calls": len(dcalls),
                        "match": sum(1 for c in dcalls if c["pbn"] == c["now"]),
                        "mismatches": [{"event": d["event"], "board": d["board"], **c}
                                       for d in det for c in d["calls"] if c["pbn"] != c["now"]]},
        "brill_requests": {"fetched": brill.fetched, "cached": brill.hits, "errors": brill.errors},
        "missing": missing, "warnings": warnings, "boards": records,
    }


def git_head():
    try:
        return subprocess.run(["git", "rev-parse", "--short", "HEAD"], capture_output=True,
                              text=True, cwd=ROOT).stdout.strip()
    except OSError:
        return "?"


def fmt_ms(m, se, mp, delta=False):
    """MP% (or an MP% change) or IMPs a board, with its standard error."""
    if m is None:
        return "-"
    if mp:
        s = f"{m:+.1f}" if delta else f"{m:.1f}%"
        return s + (f" ± {se:.1f}" if se is not None else "")
    return f"{m:+.2f}" + (f" ± {se:.2f}" if se is not None else "")


def fmt_row(label, a, mp):
    if "scored" not in a:
        return f"| {label} | {a['boards']} | {a['changed']} | {a['contract_changed']} | - | - | - |"
    return (f"| {label} | {a['boards']} | {a['changed']} | {a['contract_changed']} | "
            f"{fmt_ms(a['actual'], a['actual_se'], mp)} | {fmt_ms(a['replay'], a['replay_se'], mp)} | "
            f"{fmt_ms(a['delta'], a['delta_se'], mp, delta=True)} |")


def auction_line(calls, first, div=None):
    out = []
    for i, c in enumerate(calls):
        s = seat_at(first, i)
        txt = f"{s}:{c}"
        if div is not None and i == div:
            txt = f"**{txt}**"
        out.append(txt)
    return " ".join(out)


def type_table(rows):
    """Per event type: boards, changes, and the net change with its 95%
    interval and the even/odd board halves (IMPs a board; MP% points a board
    in MP events)."""
    L = ["| event type | boards | auction changed | contract changed | net | change a board "
         "(95%) | even | odd |", "|---|---:|---:|---:|---:|---:|---:|---:|"]
    for r in rows:
        a = r if isinstance(r, dict) and "boards" in r else r[2]
        label = r["label"] if isinstance(r, dict) else r[0]
        mp = r["mp"] if isinstance(r, dict) else r[1]
        if "scored" not in a:
            L.append(f"| {label} | {a['boards']} | {a['changed']} | {a['contract_changed']} "
                     "| - | - | - | - |")
            continue
        u = "" if mp else ""
        ci = f" ± {a['ci95']:.2f}" if a.get("ci95") is not None else ""
        L.append(f"| {label} | {a['boards']} | {a['changed']} | {a['contract_changed']} "
                 f"| {a['net']:+.1f}{' MP%' if mp else ' IMP'} | {a['delta']:+.2f}{ci}{u} "
                 f"| {fmt_half(a['even'])} | {fmt_half(a['odd'])} |")
    return L


def fmt_half(x):
    return "-" if x is None else f"{x:+.2f}"


def render(o):
    eng = o.get("engine") or {}
    data = o.get("data") or {}
    L = [f"# Brill dailies replayed with today's engine ({o['card']}, {o['commit']})\n",
         f"Engine: {eng.get('version', '?')} at `{eng.get('rbb', '?')}` (built "
         f"{eng.get('built', '?')}{', newest found' if eng.get('auto') else ''}); rules "
         f"{eng.get('rules', '?')}. Data: {data.get('files', '?')} field files, "
         f"{len(data.get('days') or [])} days "
         f"({(data.get('days') or ['-'])[0]} .. {(data.get('days') or ['-'])[-1]}), from "
         + (", ".join(f"`{k}` ({v})" for k, v in (data.get("sources") or {}).items()) or "?")
         + ". Variant: " + json.dumps(o.get("variant", {})) + ".\n",
         f"Generated {o['generated']}. Every one of our tables: the actual auction up to the first "
         "South call today's engine makes differently, then South from our engine and the other "
         "three seats from Brill's public `/bid` service, to the end. Both contracts scored at "
         "double dummy against every other table's contract at double dummy (bidding only, no "
         "play): MP% in MP events, cross-IMPs a board in IMP events. ± is one standard error "
         "over boards.\n"]
    if data:
        L.append("## Which seats we bid\n")
        L.append("By the PBN's seat names (`[South]` is the entrant) and by the seats whose calls "
                 "carry our `Rusty:` notes, boards per event type: "
                 + "; ".join(f"named {k}: {v}" for k, v in data["seats_named"].items()) + ". Notes: "
                 + "; ".join(f"{k}: {v}" for k, v in data["seats_noted"].items()) + ". ")
        if data.get("skipped_events"):
            L.append("Events skipped (no bidding): " + ", ".join(
                f"{k} ({v} days)" for k, v in data["skipped_events"].items()) + ".")
        if data.get("unsupported"):
            L.append("\nNot replayed (seats): " + "; ".join(data["unsupported"]))
        L.append("")
    d = o["determinism"]
    rate = d["match"] / d["calls"] if d["calls"] else None
    L.append("## Determinism check\n")
    if rate is None:
        L.append("Not run.\n")
    else:
        L.append(f"Brill's calls along {d['boards']} unchanged auctions, asked again today: "
                 f"**{d['match']}/{d['calls']} ({100 * rate:.0f}%)** match the PBN.")
        if rate < 0.9:
            L.append(f"\n**WARNING: Brill today bids differently from Brill on the day in "
                     f"{100 * (1 - rate):.0f}% of calls; the replay measures today's Brill as "
                     "well as today's Rusty.**")
        for m in d["mismatches"][:20]:
            L.append(f"- {m['event']} b{m['board']} `{m['prefix']}` {m['seat']}: PBN {m['pbn']}, now {m['now']}")
        L.append("")
    br_ = o["brill_requests"]
    L.append(f"Brill requests this run: {br_['fetched']} fetched, {br_['cached']} from cache, "
             f"{br_['errors']} errors.\n")
    L.append("## Week\n")
    L.append("| | boards | auction changed | contract changed | actual (DD) | replayed (DD) | change |")
    L.append("|---|---:|---:|---:|---:|---:|---:|")
    for s, a in o["totals"].items():
        L.append(fmt_row(f"**{s}**", a, s == "MP"))
    L.append("\n## By event type\n")
    L.extend(type_table(o["by_kind"]))
    L.append(f"\nAll boards: {o['all']['boards']}, auctions changed {o['all']['changed']}, "
             f"contracts changed {o['all']['contract_changed']}.\n")
    L.append("## Per day\n")
    L.append("| day | boards | auction changed | contract changed | actual (DD) | replayed (DD) | change |")
    L.append("|---|---:|---:|---:|---:|---:|---:|")
    for r in o["days"]:
        L.append(fmt_row(f"{r['date']} {r['scoring']}", r, r["scoring"] == "MP"))
    L.append("\n## Per event\n")
    L.append("| event | boards | auction changed | contract changed | actual (DD) | replayed (DD) | change |")
    L.append("|---|---:|---:|---:|---:|---:|---:|")
    for r in o["events"]:
        L.append(fmt_row(f"{r['event']} ({r['scoring']})", r, r["scoring"] == "MP"))
    L.append("\n## Where the first changed call came from\n")
    L.append("| rule (today's) | boards |\n|---|---:|")
    for k, v in o["origin_rule"]:
        L.append(f"| `{k}` | {v} |")
    L.append("\n| module | boards |\n|---|---:|")
    for k, v in o["origin_module"]:
        L.append(f"| {k} | {v} |")

    def norm(r):  # comparable units: MP% points / 100 * 12 ~ IMPs, for ranking only
        return r["delta"] / 100 * 12 if r["scoring"] == "MP" else r["delta"]
    ch = [r for r in o["boards"] if r.get("delta") is not None and r["diverge"] is not None]
    gains = sorted((r for r in ch if norm(r) > 0), key=norm, reverse=True)
    losses = sorted((r for r in ch if norm(r) < 0), key=norm)
    L.append(f"\n{len(gains)} changed boards gained, {len(losses)} lost, "
             f"{len(ch) - len(gains) - len(losses)} scored the same.")
    for title, rs in (("gained most", gains[:10]), ("lost most", losses[:10])):
        L.append(f"\n## Boards that {title}\n")
        for r in rs:
            mp = r["scoring"] == "MP"
            u = (lambda v: f"{v:.0f}%") if mp else (lambda v: f"{v:+.1f}")
            c = r["change"]
            L.append(f"### {r['date']} {r['event']} board {r['board']}: {u(r['actual_score'])} -> "
                     f"{u(r['replay_score'])} ({r['delta']:+.1f})\n")
            L.append(f"Dealer {r['dealer']}, vul {r['vul']}. "
                     + " ".join(f"{s}: {br.sorted_hand(r['hands'][s])}" for s in SEATS)
                     + f". Par {r['par_ns']:+d} ({r['par'] or 'pass'}).\n")
            L.append(f"- actual: {auction_line(r['actual'], r['dealer'])} -> "
                     f"**{br.fmt_contract(r['actual_contract'])}** (DD NS {r['actual_ns_dd']:+d})")
            L.append(f"- replay: {auction_line(r['replay'], r['dealer'], r['diverge'])} -> "
                     f"**{br.fmt_contract(r['replay_contract'])}** (DD NS {r['replay_ns_dd']:+d})")
            L.append(f"- first change: S {c['was']} -> {c['call']}, `{c['rule']}` \"{c['explanation']}\"")
            fc = Counter(br.fmt_contract(x) for x in r["field_contracts"])
            L.append("- field: " + ", ".join(f"{k} ×{v}" if v > 1 else k for k, v in fc.most_common()) + "\n")
    if o["missing"]:
        L.append("\n## Not replayed\n")
        L.extend(f"- {m}" for m in o["missing"])
    return "\n".join(L) + "\n"


# ------------------------------------------------------ several cards

def key_of(r):
    return (r["date"], r["event"], r["board"])


def pair_stats(ra, rb):
    """B against A on the boards both scored: mean change a board (95%),
    boards where they differ."""
    ma = {key_of(r): r for r in ra if r.get("delta") is not None}
    common = [(ma[key_of(r)], r) for r in rb if r.get("delta") is not None and key_of(r) in ma]
    d = [norm_delta(b) - norm_delta(a) for a, b in common]
    m, ci, n = mean_ci(d)
    diff = sum(1 for a, b in common if a["replay_contract"] != b["replay_contract"])
    return {"boards": n, "differ": diff, "mean": m, "ci95": ci, "net": sum(d),
            "even": mean_se([norm_delta(b) - norm_delta(a) for a, b in common
                             if board_parity(a) == 0])[0],
            "odd": mean_se([norm_delta(b) - norm_delta(a) for a, b in common
                            if board_parity(a) == 1])[0]}


def swings(records, n=5):
    ch = [r for r in records if r.get("delta") is not None and r["diverge"] is not None
          and norm_delta(r) != 0]
    ch.sort(key=norm_delta)
    keep = ("date", "event", "board", "scoring", "actual_contract", "replay_contract", "delta",
            "actual_score", "replay_score", "actual_ns_dd", "replay_ns_dd")
    out = lambda rs: [{k: r[k] for k in keep} | {"was": r["change"]["was"], "call": r["change"]["call"],
                                                  "rule": r["change"]["rule"]} for r in rs]
    return {"gains": out([r for r in reversed(ch) if norm_delta(r) > 0][:n]),
            "losses": out([r for r in ch if norm_delta(r) < 0][:n])}


def multi_summary(results, info, data, args):
    cards = []
    for var, records, missing in results:
        cards.append({"label": var["label"], "variant": var, "by_kind": [
            {"label": lb, "mp": mp, **a} for lb, mp, a in by_kind(records)],
            "swings": swings(records), "missing": len(missing), "boards": len(records)})
    pairs = []
    for i in range(len(results)):
        for j in range(i + 1, len(results)):
            pairs.append({"a": results[i][0]["label"], "b": results[j][0]["label"],
                          **pair_stats(results[i][1], results[j][1])})
    return {"generated": time.strftime("%Y-%m-%d %H:%M"), "commit": git_head(), "engine": info,
            "data": data, "cards": cards, "pairs": pairs}


def render_multi(m, brief=False):
    eng, data = m["engine"], m["data"]
    L = [f"# Brill dailies replayed with several cards ({m['commit']}, {m['generated']})\n",
         f"Engine: {eng['version']} at `{eng['rbb']}` (built {eng['built']}"
         f"{', newest found' if eng.get('auto') else ''}); rules {eng['rules']}.\n",
         f"Data: {data['files']} field files, {len(data['days'])} days "
         f"({data['days'][0] if data['days'] else '-'} .. {data['days'][-1] if data['days'] else '-'}), "
         f"{data['boards']} of our boards, from "
         + ", ".join(f"`{k}` ({v} files)" for k, v in data["sources"].items())
         + ". Seats we bid (by name): " + "; ".join(f"{k}: {v}" for k, v in data["seats_named"].items())
         + "; by `Rusty:` notes: " + "; ".join(f"{k}: {v}" for k, v in data["seats_noted"].items())
         + ". Each card replays the same boards: our actual auction up to the first South call "
         "the card's engine makes differently, then South from the engine and North, East, West "
         "from Brill; both contracts at double dummy against the field's. Change = replayed "
         "minus actual; unchanged boards count 0. IMP events: cross-IMPs a board; MP events: "
         "MP% points a board; the overall row converts MP% x 0.12 (approximate). Intervals are "
         "95% over boards; even/odd are the board-number halves.\n"]
    L.append("## Overall\n")
    L.append("| card | boards | auction changed | contract changed | net IMP-eq | change a board "
             "(95%) | even | odd |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    for c in m["cards"]:
        a = next(r for r in c["by_kind"] if r["label"].startswith("**Overall"))
        if "scored" not in a:
            L.append(f"| {c['label']} | {a['boards']} | {a['changed']} | - | - | - | - | - |")
            continue
        L.append(f"| {c['label']} | {a['boards']} | {a['changed']} | {a['contract_changed']} "
                 f"| {a['net']:+.1f} | {a['delta']:+.3f} ± {a['ci95'] or 0:.3f} "
                 f"| {fmt_half(a['even'])} | {fmt_half(a['odd'])} |")
    L.append("\n## By card and event type\n")
    L.append("| card | event type | boards | auction changed | contract changed | net | change a "
             "board (95%) | even | odd |\n|---|---|---:|---:|---:|---:|---:|---:|---:|")
    for c in m["cards"]:
        for a in c["by_kind"]:
            if a["label"].startswith("**Overall"):
                continue
            if "scored" not in a:
                continue
            ci = f" ± {a['ci95']:.2f}" if a.get("ci95") is not None else ""
            L.append(f"| {c['label']} | {a['label']} | {a['boards']} | {a['changed']} | "
                     f"{a['contract_changed']} | {a['net']:+.1f}{' MP%' if a['mp'] else ' IMP'} "
                     f"| {a['delta']:+.2f}{ci} | {fmt_half(a['even'])} | {fmt_half(a['odd'])} |")
    if m["pairs"]:
        L.append("\n## Card against card (paired, same boards, IMP-equivalent)\n")
        L.append("| B | minus A | boards | contracts differ | net | per board (95%) | even | odd |"
                 "\n|---|---|---:|---:|---:|---:|---:|---:|")
        for p in m["pairs"]:
            ci = f" ± {p['ci95']:.3f}" if p["ci95"] is not None else ""
            L.append(f"| {p['b']} | {p['a']} | {p['boards']} | {p['differ']} | {p['net']:+.1f} "
                     f"| {p['mean'] or 0:+.3f}{ci} | {fmt_half(p['even'])} | {fmt_half(p['odd'])} |")
    if not brief:
        for c in m["cards"]:
            for title, key in (("gained most", "gains"), ("lost most", "losses")):
                rs = c["swings"][key]
                if not rs:
                    continue
                L.append(f"\n## {c['label']}: boards that {title}\n")
                L.append("| date | event | board | actual | replayed | first change | change |"
                         "\n|---|---|---:|---|---|---|---:|")
                for r in rs:
                    L.append(f"| {r['date']} | {r['event']} | {r['board']} | "
                             f"{br.fmt_contract(r['actual_contract'])} | "
                             f"{br.fmt_contract(r['replay_contract'])} | S {r['was']} -> "
                             f"{r['call']} `{r['rule']}` | {r['delta']:+.1f}"
                             f"{' MP%' if r['scoring'] == 'MP' else ' IMP'} |")
    return "\n".join(L) + "\n"


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0],
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("pbn", nargs="*", help="field PBN files (default: the main checkout's "
                    ".rbb-cache/brill/*/daily-*-field.pbn)")
    ap.add_argument("--card", default="21GF-GIB", help="North-South's card: stock name or file")
    ap.add_argument("--cards", action="append", help="several cards to replay and compare: stock "
                    "names or files separated by ; (or ,), repeatable; CARD[+tuning=P][+path=value]")
    ap.add_argument("--variants", help="TOML of named card variants: [[variant]] name, card, "
                    "ew_card, tuning, set = [\"path=value\"]")
    ap.add_argument("--tuning", help="tuning profile for every card (--cards: +tuning=P per card)")
    ap.add_argument("--set", action="append", help="path=value set on every card's JSON copy")
    ap.add_argument("--since", help="first day, YYYY-MM-DD")
    ap.add_argument("--until", help="last day, YYYY-MM-DD")
    ap.add_argument("--last", type=int, help="the last N days available")
    ap.add_argument("--events", default="imp,mp,imp-sh,mp-sh",
                    help="event types: imp, mp, imp-sh, mp-sh (strongest hand)")
    ap.add_argument("--brill-dir", action="append", help="a directory of <day>/daily-*-field.pbn "
                    "(repeatable; default: the main checkout's .rbb-cache/brill merged with the "
                    "daily job's copy, the larger file of a name winning)")
    ap.add_argument("--ew-card", help="East-West's card (default: --card)")
    ap.add_argument("--us", default="Rusty")
    ap.add_argument("--check", type=int, default=10, help="boards for the determinism check")
    ap.add_argument("--interval", type=float, default=1.0, help="seconds between requests (>= 1)")
    ap.add_argument("--offline", action="store_true", help="Brill cache only, no requests")
    ap.add_argument("--brill-url", help="a local Brill container (http://localhost:5200, "
                    "scripts/brill-local.sh start): no rate limit, its own cache by image digest "
                    "(default: the public service)")
    ap.add_argument("--rules", help="a pack checkout (default: the rules compiled into --rbb)")
    ap.add_argument("--rules-at", help="with --rules: the pack as at this git ref")
    ap.add_argument("--meanings", choices=["none", "text", "full"], default="none",
                    help="pass East-West's explanations to our engine as the seat service does "
                         "(the PBN notes, Brill's answers): none, the readable part, or as given")
    ap.add_argument("--out-dir", default=os.path.join(CACHE, "brill"))
    ap.add_argument("--rbb", help="the rbb binary (default: the newest release build found)")
    ap.add_argument("--dd-cache", default=os.path.join(CACHE, "dd.jsonl"))
    args = ap.parse_args()
    sys.exit(run(args))


if __name__ == "__main__":
    main()
