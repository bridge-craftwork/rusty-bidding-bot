#!/usr/bin/env python3
"""Bid every deal of a PBN file with BEN at all four seats, written in
bba-cli's layout so `rbb compare --pbs DIR` reads it as a reference corpus.

    probes/tools/ben_bid.py -i in.pbn -o DIR/bba/NAME.pbn \
        [--config GIB-BBO] [--fast] [--workers N] [--limit N] [--resume]

BEN (github.com/lorserker/ben) runs natively here, from a source tree
unpacked with its own Python venv (probes/ben/README.md, `setup.sh`). This
script itself needs only the standard library: it starts N worker
processes under BEN's Python (`--ben-python`), each of which loads the
config's networks, BEN's double-dummy solver and EPBot (BBA, which the
configs consult) once, then bids whole deals, one call at a time as BEN's
REST `/bid` does it (a fresh BotBid per call, `explain_auction` first),
so a call depends only on the hand and the auction.

Modes: the default plays the config as written (search: when two or more
candidates clear `search_threshold`, the samples are bid out and scored at
double dummy). `--fast` takes the network's top call (`search_threshold =
-1`, `check_final_contract = False`): about ten times quicker, weaker.
`--set section.key=value` overrides any config line.

The input's own tags (deal, dealer, vulnerability, the double-dummy table
and par) are carried over; the auction, contract and declarer are BEN's.
`% CC1` / `% CC2` name the cards Rusty plays in `rbb compare` (looked up in
DIR/bbsa/; default by config, copied there from the stock cards: stock_cards.py).
An alerted call gets bba-cli's `=n=` note with EPBot's explanation of it.

A worker (`--worker`) also answers single positions: a request with
`hand` and `auction` instead of `hands` gets one call back
(`probes/tools/match.py` interleaves BEN with other robots that way).
"""

import argparse
import json
import os
import queue
import re
import shutil
import subprocess
import sys
import threading
import time

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import stock_cards  # noqa: E402
DEFAULT_BEN = os.path.join(ROOT, ".rbb-cache", "ben", "ben-0.9.0.5")
SEATS = ["North", "East", "South", "West"]
VUL_BEN = {"None": "None", "Love": "None", "-": "None", "NS": "N-S", "EW": "E-W",
           "All": "Both", "Both": "Both"}
# The card Rusty plays against each config in compare (a stock card).
DEFAULT_CC = {"GIB-BBO": "21GF-GIB", "BEN-21GF": "21GF-DEFAULT", "Brill-21GF": "21GF-GIB",
              "BEN-Sayc": "SAYC", "BBA-Sayc": "SAYC", "BBA-21GF": "21GF-DEFAULT"}
FAST = ["bidding.search_threshold=-1", "bidding.check_final_contract=False"]


# ---------------------------------------------------------------- PBN

def parse_games(text):
    """PBN games as lists of raw lines; the file's leading % lines kept apart."""
    head, games, cur = [], [], []
    for line in text.splitlines():
        if not games and not cur and line.startswith("%"):
            head.append(line)
            continue
        if line.strip() == "":
            if cur:
                games.append(cur)
                cur = []
            continue
        cur.append(line)
    if cur:
        games.append(cur)
    return head, [g for g in games if any(l.startswith("[Deal ") for l in g)]


def tag(game, name):
    for l in game:
        m = re.match(r'\[(\w+)\s+"(.*)"\]', l)
        if m and m.group(1) == name:
            return m.group(2)
    return None


def hands_nesw(deal):
    """'N:a.b.c.d ...' -> [N, E, S, W] hands as 'S.H.D.C'."""
    first, rest = deal.split(":", 1)
    start = "NESW".index(first.strip().upper())
    out = [None] * 4
    for i, h in enumerate(rest.split()):
        out[(start + i) % 4] = h
    return out


def contract_of(calls, dealer):
    last, dbl, who = None, 0, None
    for i, c in enumerate(calls):
        seat = (dealer + i) % 4
        if c == "X":
            dbl = 1
        elif c == "XX":
            dbl = 2
        elif c != "Pass":
            last, dbl, who = c, 0, seat
    if last is None:
        return "Pass", None
    strain = last[1:]
    side = who % 2
    decl = next((dealer + i) % 4 for i, c in enumerate(calls)
                if c not in ("Pass", "X", "XX") and (dealer + i) % 2 == side and c[1:] == strain)
    return last.replace("NT", "N") + ["", "X", "XX"][dbl], "NESW"[decl]


def render(game, result, event, name):
    keep = ("Board", "Dealer", "Vulnerable", "Deal", "RpddIndex", "Scoring", "DoubleDummyTricks",
            "OptimumScore", "ParContract")
    calls, dealer = result["calls"], result["dealer"]
    contract, decl = contract_of(calls, dealer)
    out = [f'[Event "{event}"]', '[Site "-"]']
    for t in keep:
        v = tag(game, t)
        if v is not None:
            out.append(f'[{t} "{v}"]')
        if t == "Deal":
            out += [f'[{s} "{name}"]' for s in ("West", "North", "East", "South")]
    out.append(f'[Declarer "{decl or ""}"]')
    out.append(f'[Contract "{contract}"]')
    out.append(f'[Auction "{"NESW"[dealer]}"]')
    notes, cells = [], []
    for c, alert, expl in zip(calls, result["alerts"], result["explanations"]):
        cell = c.replace("NT", "N")
        if alert and expl:
            notes.append(expl.replace('"', "'"))
            cell += f" ={len(notes)}="
        cells.append(cell)
    for i in range(0, len(cells), 4):
        out.append("  ".join(f"{c:<5}" for c in cells[i:i + 4]).rstrip())
    out += [f'[Note "{i}:{n}"]' for i, n in enumerate(notes, 1)]
    in_table = False
    for l in game:
        if l.startswith("[OptimumResultTable"):
            in_table = True
            out.append(l)
            continue
        if in_table:
            if l.startswith("["):
                in_table = False
            else:
                out.append(l)
    return out


# ---------------------------------------------------------------- worker

def worker_main(a):
    """One BEN: JSON lines of deals on stdin, JSON lines of auctions on the
    protocol fd. BEN prints freely, so fd 1 goes to stderr (or nowhere)."""
    proto = os.fdopen(os.dup(1), "w", buffering=1)
    sink = os.open(os.devnull, os.O_WRONLY) if not a.verbose else 2
    os.dup2(sink, 1)
    ben = os.path.abspath(a.ben)
    os.environ.setdefault("BEN_HOME", ben)
    os.environ.setdefault("TF_CPP_MIN_LOG_LEVEL", "3")
    os.environ.setdefault("GRPC_VERBOSITY", "ERROR")
    sys.path.insert(0, os.path.join(ben, "src"))
    os.chdir(os.path.join(ben, "src"))
    import warnings
    warnings.filterwarnings("ignore")
    import logging
    logging.getLogger().setLevel(logging.ERROR)
    import tensorflow as tf
    if a.tf_threads:
        tf.config.threading.set_intra_op_parallelism_threads(a.tf_threads)
        tf.config.threading.set_inter_op_parallelism_threads(1)
    import numpy as np
    import conf
    from nn.models_tf2 import Models
    from sample import Sample
    from botbidder import BotBid
    from bidding import bidding
    from ddsolver import ddsolver

    t0 = time.time()
    cfg_path = a.config if os.path.isfile(a.config) else os.path.join(ben, "src", "config", a.config + ".conf")
    configuration = conf.load(cfg_path)
    for kv in a.set or []:
        key, value = kv.split("=", 1)
        section, option = key.split(".", 1)
        configuration.set(section, option, value)
    models = Models.from_conf(configuration, ben, False)
    sampler = Sample.from_conf(configuration, False)
    dds = ddsolver.DDSolver(max_threads=a.dds_threads)
    if models.use_bba or models.consult_bba or models.use_bba_rollout or models.use_bba_to_count_aces:
        from bba.BBA import BBABotBid
        BBABotBid(None, None, None, None, None, None, None, None)
    vul_map = {"None": [False, False], "N-S": [True, False], "E-W": [False, True], "Both": [True, True]}
    import psutil
    me = psutil.Process()
    proto.write(json.dumps({"ready": True, "load_s": round(time.time() - t0, 2),
                            "rss_mb": round(me.memory_info().rss / 2**20)}) + "\n")

    def one_call(hand, auction, seat, dealer_i, vuln):
        """BEN's call for `hand` at `seat` after `auction` (BEN's notation,
        PAD_START first): (call, alert, explanation), as REST /bid makes it."""
        bot = BotBid(vuln, hand, models, sampler, seat, dealer_i, dds, False, False)
        _, bba_controlled, _ = bot.explain_auction(auction)
        bot.bba_is_controlling = bba_controlled
        call = bot.bid(auction).bid
        alert, expl = False, None
        try:
            expl, alert = bot.bbabot.explain_last_bid(auction + [call])
            alert = alert is True or str(alert).lower() == "true"
        except Exception:  # noqa: BLE001 - an explanation is optional
            pass
        return call, bool(alert), expl

    for line in sys.stdin:
        req = json.loads(line)
        if "hand" in req:
            # One position (match.py): {"id", "hand", "auction": [calls in
            # BEN's notation], "dealer", "vul", "mp"?} -> {"id", "call", ...}.
            dealer_i = "NESW".index(req["dealer"])
            if req.get("mp") is not None:
                models.matchpoint = req["mp"]
            auction = ["PAD_START"] * dealer_i + list(req["auction"])
            t = time.time()
            out = {"id": req.get("id")}
            try:
                call, alert, expl = one_call(req["hand"], auction, len(auction) % 4, dealer_i,
                                             vul_map[req["vul"]])
                out.update(call={"PASS": "Pass"}.get(call, call), alert=alert, explanation=expl)
            except Exception as e:  # noqa: BLE001 - reported, the caller decides
                out["error"] = f"{type(e).__name__}: {e}"
            out["secs"] = round(time.time() - t, 4)
            out["rss_mb"] = round(me.memory_info().rss / 2**20)
            proto.write(json.dumps(out) + "\n")
            continue
        hands = req["hands"]
        dealer_i = "NESW".index(req["dealer"])
        vuln = vul_map[req["vul"]]
        if req.get("mp") is not None:
            models.matchpoint = req["mp"]
        auction = ["PAD_START"] * dealer_i
        calls, alerts, expls, secs = [], [], [], []
        err = None
        try:
            while not bidding.auction_over(auction):
                seat = len(auction) % 4
                t = time.time()
                bot = BotBid(vuln, hands[seat], models, sampler, seat, dealer_i, dds, False, False)
                _, bba_controlled, _ = bot.explain_auction(auction)
                bot.bba_is_controlling = bba_controlled
                resp = bot.bid(auction)
                call = resp.bid
                alert, expl = False, None
                try:
                    expl, alert = bot.bbabot.explain_last_bid(auction + [call])
                    alert = alert is True or str(alert).lower() == "true"
                except Exception:  # noqa: BLE001 - an explanation is optional
                    pass
                auction.append(call)
                secs.append(round(time.time() - t, 3))
                calls.append({"PASS": "Pass"}.get(call, call))
                alerts.append(bool(alert))
                expls.append(expl)
        except Exception as e:  # noqa: BLE001 - reported, the run goes on
            err = f"{type(e).__name__}: {e}"
        proto.write(json.dumps({"id": req["id"], "calls": calls, "alerts": alerts,
                                "explanations": expls, "secs": secs, "dealer": dealer_i,
                                "error": err, "rss_mb": round(me.memory_info().rss / 2**20)}) + "\n")


# ---------------------------------------------------------------- driver

def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0],
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("-i", "--input")
    ap.add_argument("-o", "--output")
    ap.add_argument("--config", default="GIB-BBO",
                    help="BEN config: a name in BEN's src/config (GIB-BBO, BEN-21GF, BEN-Sayc, ...) or a .conf path")
    ap.add_argument("--fast", action="store_true", help="no search: the network's top call")
    ap.add_argument("--set", action="append", metavar="SECTION.KEY=VALUE", help="override a config line")
    ap.add_argument("--workers", type=int, default=1, help="BEN processes at once")
    ap.add_argument("--tf-threads", type=int,
                    help="TensorFlow threads per worker (default: RBB_CPUS / workers; 0: TF's own)")
    ap.add_argument("--dds-threads", type=int, help="double-dummy threads per worker (default as --tf-threads)")
    ap.add_argument("--ben", default=os.environ.get("BEN_SRC", DEFAULT_BEN), help="BEN source tree")
    ap.add_argument("--ben-python", help="BEN's Python (default: BEN/../venv/bin/python)")
    ap.add_argument("--scoring", choices=["config", "pbn", "imp", "mp"], default="config",
                    help="BEN's scoring: the config's (default), the deal's [Scoring], or IMP/MP")
    ap.add_argument("--cc1", help="card Rusty plays NS in compare (default by config)")
    ap.add_argument("--cc2", help="card Rusty plays EW in compare (default: --cc1)")
    ap.add_argument("--event", help="[Event] (default: the output's file name)")
    ap.add_argument("--limit", type=int)
    ap.add_argument("--resume", action="store_true", help="keep the boards the output already has")
    ap.add_argument("--stats", help="write timing and memory as JSON here")
    ap.add_argument("-v", "--verbose", action="store_true")
    ap.add_argument("--worker", action="store_true", help=argparse.SUPPRESS)
    a = ap.parse_args()
    if a.worker:
        return worker_main(a)
    if not a.input or not a.output:
        ap.error("-i and -o are required")

    cpus = int(os.environ.get("RBB_CPUS") or max(1, (os.cpu_count() or 4) - 2))
    per = max(1, cpus // a.workers)
    a.tf_threads = per if a.tf_threads is None else a.tf_threads
    a.dds_threads = per if a.dds_threads is None else a.dds_threads
    cfg_name = os.path.splitext(os.path.basename(a.config))[0]
    cc1 = a.cc1 or DEFAULT_CC.get(cfg_name, "21GF-DEFAULT")
    cc2 = a.cc2 or cc1
    py = a.ben_python or os.path.join(os.path.dirname(os.path.abspath(a.ben)), "venv", "bin", "python")
    with open(a.input, encoding="utf-8", errors="replace") as f:
        head, games = parse_games(f.read())
    if a.limit:
        games = games[:a.limit]
    os.makedirs(os.path.dirname(os.path.abspath(a.output)), exist_ok=True)
    # Rusty's cards beside the output, where compare --pbs looks for them.
    bbsa_dir = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(a.output))), "bbsa")
    os.makedirs(bbsa_dir, exist_ok=True)
    for cc in {cc1, cc2}:
        src = stock_cards.card_file(cc, ("bbsa",))
        if src and not os.path.exists(os.path.join(bbsa_dir, cc + ".bbsa")):
            shutil.copy(src, bbsa_dir)
    event = a.event or os.path.splitext(os.path.basename(a.output))[0]
    sets = (FAST if a.fast else []) + (a.set or [])
    mode = "fast (no search)" if a.fast else "default (search + DD)"
    if a.scoring != "config":
        mode += f", scoring {a.scoring}"
    name = f"BEN {cfg_name}" + (" fast" if a.fast else "")
    head_lines = ["% PBN 2.1", f"% Generated by ben_bid.py (BEN at all four seats: {cfg_name}, {mode}"
                  + (f", set {' '.join(a.set)}" if a.set else "") + ")"]
    head_lines += [f"% input: {l.lstrip('% ')}" for l in head if not l.startswith("% PBN")]
    head_lines += [f"% CC1 - {cc1}.bbsa", f"% CC2 - {cc2}.bbsa", f'%HRTitleEvent "{event}"']

    done = {}
    if a.resume and os.path.exists(a.output):
        with open(a.output, encoding="utf-8") as f:
            _, old = parse_games(f.read())
        by_deal = {tag(g, "Deal"): g for g in old}
        for gi, g in enumerate(games):
            if tag(g, "Deal") in by_deal:
                done[gi] = by_deal[tag(g, "Deal")]
        print(f"resuming: {len(done)} boards already bid", file=sys.stderr)
    todo = queue.Queue()
    for gi in range(len(games)):
        if gi not in done:
            todo.put(gi)
    n_todo = todo.qsize()
    lock = threading.Lock()
    errors, call_secs, board_secs, rss, loads = [], [], [], {}, []

    def write():
        lines = list(head_lines)
        for i in sorted(done):
            lines.append("")
            lines += done[i]
        tmp = a.output + ".tmp"
        with open(tmp, "w") as f:
            f.write("\n".join(lines) + "\n")
        os.replace(tmp, a.output)

    args = [py, "-I", os.path.abspath(__file__), "--worker", "--config", a.config, "--ben", a.ben,
            "--tf-threads", str(a.tf_threads), "--dds-threads", str(a.dds_threads)]
    for kv in sets:
        args += ["--set", kv]
    if a.verbose:
        args.append("-v")
    t_start = time.time()
    t_ready = []

    def run(w):
        p = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                             stderr=None if a.verbose else subprocess.DEVNULL, text=True, bufsize=1)
        try:
            hello = json.loads(p.stdout.readline() or "{}")
            if not hello.get("ready"):
                errors.append(f"worker {w}: did not start (run with -v)")
                return
            with lock:
                loads.append(round(time.time() - t_start, 1))
                t_ready.append(time.time())
            while True:
                try:
                    gi = todo.get_nowait()
                except queue.Empty:
                    return
                g = games[gi]
                deal = tag(g, "Deal")
                req = {"id": gi, "hands": hands_nesw(deal), "dealer": (tag(g, "Dealer") or "N")[0].upper(),
                       "vul": VUL_BEN.get(tag(g, "Vulnerable") or "None", "None")}
                if a.scoring == "pbn":
                    req["mp"] = (tag(g, "Scoring") or "IMP").upper().startswith("MP")
                elif a.scoring != "config":
                    req["mp"] = a.scoring == "mp"
                t = time.time()
                p.stdin.write(json.dumps(req) + "\n")
                p.stdin.flush()
                line = p.stdout.readline()
                if not line:
                    errors.append(f"worker {w}: died on board {tag(g, 'Board')}")
                    return
                res = json.loads(line)
                with lock:
                    rss[w] = max(rss.get(w, 0), res["rss_mb"])
                    if res["error"]:
                        errors.append(f"board {tag(g, 'Board')}: {res['error']}")
                        continue
                    call_secs.extend(res["secs"])
                    board_secs.append(time.time() - t)
                    done[gi] = render(g, res, event, name)
                    n = len(board_secs)
                    if n % 10 == 0 or n == n_todo:
                        el = time.time() - min(t_ready)
                        print(f"{n}/{n_todo} boards, {el / n:.2f} s a board, "
                              f"{sum(call_secs) / len(call_secs):.2f} s a call ({a.workers} workers)",
                              file=sys.stderr)
                        write()
        finally:
            p.stdin.close()
            p.wait()

    threads = [threading.Thread(target=run, args=(w,)) for w in range(a.workers)]
    for th in threads:
        th.start()
    for th in threads:
        th.join()
    write()
    wall = time.time() - t_start
    bid_wall = time.time() - min(t_ready) if t_ready else wall
    for e in errors:
        print(f"ben_bid: {e}", file=sys.stderr)
    nb = len(board_secs)
    stats = {"config": cfg_name, "mode": mode, "set": sets, "workers": a.workers,
             "tf_threads": a.tf_threads, "dds_threads": a.dds_threads, "boards": nb,
             "calls": len(call_secs), "wall_s": round(wall, 1), "bidding_wall_s": round(bid_wall, 1),
             "startup_s": loads, "s_per_call": round(sum(call_secs) / max(1, len(call_secs)), 3),
             "s_per_board_one_worker": round(sum(board_secs) / max(1, nb), 2),
             "boards_per_hour": round(3600 * nb / max(bid_wall, 1e-9)), "rss_mb": rss, "errors": errors}
    print(json.dumps(stats), file=sys.stderr)
    if a.stats:
        with open(a.stats, "w") as f:
            json.dump(stats, f, indent=1)
    print(f"{len(done)}/{len(games)} boards bid; wrote {a.output}", file=sys.stderr)


if __name__ == "__main__":
    main()
