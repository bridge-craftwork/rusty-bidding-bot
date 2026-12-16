#!/usr/bin/env python3
"""BEN as an entrant in the slam-odds benchmark (Rick 2026-12-15), entry (b): BEN's bidding.

    probes/tools/slam_bench_ben_b.py --dir RUN --ids RUN/ben/ids500.txt --out OUT \\
        [--ben .rbb-cache/ben/ben-0.9.0.5] [--config GIB-BBO] [--workers 3] [--tf-threads 1]
    rbb slam-bench from-auction --dir RUN --auctions OUT/auctions.jsonl --out OUT/ours.jsonl \\
        --calls-out OUT/calls.jsonl
    rbb slam-bench score --dir RUN --out OUT/scores.jsonl --external OUT/ours.jsonl \\
        [--external RUN/ben/l6.jsonl] --contracts OUT/contracts.jsonl

For each case the pair sits North-South and BEN bids both hands to a final contract while
East and West pass throughout (the truth's assumption of silence), from the case's dealer,
not vulnerable, IMP scoring, one call at a time as BEN's REST `/bid` makes it: a fresh
`BotBid` per call, `explain_auction` first (the same single-position path as
`ben_bid.py --worker` and `match.py`'s ben robot). East and West's actual cards are never
shown to BEN.

Writes under OUT:
    auctions.jsonl   {"id", "dealer", "calls": [from the dealer, engine spelling], "ben": [...]}
    contracts.jsonl  {"id", "level", "strain", "declarer"}  (level 0: passed out)
    detail.jsonl     per call: BEN's candidates (its sampled expected tricks, scores) where
                     it ran a simulation, the explanation, the seconds
Resumable (ids already in auctions.jsonl are skipped). BEN is read only; run under cpu-gate
(-c 3), in chunks (--limit).

BEN is a development reference, never a gate (Rick 2026-12-15).
"""
import argparse
import json
import os
import queue
import subprocess
import sys
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
DEFAULT_BEN = os.path.join(ROOT, ".rbb-cache", "ben", "ben-0.9.0.5")
SEATS = "NESW"


def to_ben(call):
    return {"Pass": "PASS", "P": "PASS", "1NT": "1N"}.get(call, call[:-1] if call.endswith("NT") else call)


def from_ben(call):
    return {"PASS": "Pass"}.get(call, call + "T" if call.endswith("N") and call[0].isdigit() else call)


def contract_of(calls, dealer):
    """(level, strain letter, declarer N/S) of an auction by North-South, from the dealer's
    first call; level 0 when passed out. Declarer: the first of the side to bid the strain."""
    last = None
    first = {}
    for i, c in enumerate(calls):
        seat = (SEATS.index(dealer) + i) % 4
        if c[0].isdigit():
            level, strain = int(c[0]), c[1:].replace("NT", "NT")
            last = (level, strain)
            first.setdefault((seat % 2, strain), seat)
    if last is None:
        return {"level": 0, "strain": None, "declarer": None}
    # The side that bid it last.
    for i in range(len(calls) - 1, -1, -1):
        if calls[i][0].isdigit():
            side = ((SEATS.index(dealer) + i) % 4) % 2
            break
    decl = first[(side, last[1])]
    return {"level": last[0], "strain": last[1], "declarer": SEATS[decl]}


def worker(a):
    """One BEN: JSON lines of single positions on stdin, answers on the protocol fd."""
    proto = os.fdopen(os.dup(1), "w", buffering=1)
    os.dup2(os.open(os.devnull, os.O_WRONLY), 1)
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
    import conf
    from nn.models_tf2 import Models
    from sample import Sample
    from botbidder import BotBid
    from ddsolver import ddsolver

    cfg = a.config if os.path.isfile(a.config) else os.path.join(ben, "src", "config", a.config + ".conf")
    configuration = conf.load(cfg)
    models = Models.from_conf(configuration, ben, False)
    sampler = Sample.from_conf(configuration, False)
    dds = ddsolver.DDSolver(max_threads=a.dds_threads)
    if models.use_bba or models.consult_bba or models.use_bba_rollout or models.use_bba_to_count_aces:
        from bba.BBA import BBABotBid
        BBABotBid(None, None, None, None, None, None, None, None)
    models.matchpoint = False
    proto.write(json.dumps({"ready": True}) + "\n")
    for line in sys.stdin:
        req = json.loads(line)
        t = time.time()
        out = {}
        try:
            dealer_i = SEATS.index(req["dealer"])
            auction = ["PAD_START"] * dealer_i + list(req["auction"])
            seat = len(auction) % 4
            bot = BotBid([False, False], req["hand"], models, sampler, seat, dealer_i, dds, False, False)
            _, bba_controlled, _ = bot.explain_auction(auction)
            bot.bba_is_controlling = bba_controlled
            resp = bot.bid(auction)
            call = resp.bid
            expl = None
            try:
                expl, _alert = bot.bbabot.explain_last_bid(auction + [call])
            except Exception:  # noqa: BLE001 - an explanation is optional
                pass
            cands = []
            for c in resp.candidates or []:
                cands.append({k: getattr(c, k, None) for k in
                              ("bid", "insta_score", "expected_tricks", "expected_score",
                               "expected_imp", "adjust")})
            samples = resp.samples
            out = {"call": call, "explanation": expl, "candidates": cands,
                   "samples": len(samples) if samples is not None else None}
        except Exception as e:  # noqa: BLE001 - reported, the caller decides
            out = {"error": f"{type(e).__name__}: {e}"}
        out["secs"] = round(time.time() - t, 3)
        proto.write(json.dumps(out, default=float) + "\n")


class Worker:
    def __init__(self, a, k):
        py = a.ben_python or os.path.join(os.path.dirname(os.path.abspath(a.ben)), "venv", "bin", "python")
        self.p = subprocess.Popen(
            [py, "-I", os.path.abspath(__file__), "--worker", "--ben", a.ben, "--config", a.config,
             "--tf-threads", str(a.tf_threads), "--dds-threads", str(a.dds_threads)],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
        ready = json.loads(self.p.stdout.readline() or "{}")
        assert ready.get("ready"), f"worker {k} did not start"

    def ask(self, req):
        self.p.stdin.write(json.dumps(req) + "\n")
        self.p.stdin.flush()
        line = self.p.stdout.readline()
        if not line:
            raise RuntimeError("BEN worker died")
        return json.loads(line)


def bid_case(w, case):
    """BEN bids North and South, East and West pass: (calls from dealer in BEN's spelling,
    per-call detail)."""
    dealer = case["dealer"]
    hands = {"N": case["north"], "S": case["south"]}
    auction, detail = [], []
    while True:
        seat = SEATS[(SEATS.index(dealer) + len(auction)) % 4]
        if len(auction) >= 4 and (all(c == "PASS" for c in auction[-3:]) and any(c != "PASS" for c in auction)
                                  or all(c == "PASS" for c in auction)):
            break
        if len(auction) > 60:
            raise RuntimeError("auction too long")
        if seat in "EW":
            auction.append("PASS")
            continue
        r = w.ask({"hand": hands[seat], "auction": auction, "dealer": dealer})
        if r.get("error"):
            raise RuntimeError(r["error"])
        detail.append({"index": len(auction), "seat": seat, "call": r["call"], "secs": r["secs"],
                       "explanation": r.get("explanation"), "candidates": r.get("candidates"),
                       "samples": r.get("samples")})
        auction.append(r["call"])
    return auction, detail


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--dir")
    ap.add_argument("--ids")
    ap.add_argument("--out")
    ap.add_argument("--ben", default=os.environ.get("BEN_SRC", DEFAULT_BEN))
    ap.add_argument("--ben-python")
    ap.add_argument("--config", default="GIB-BBO")
    ap.add_argument("--workers", type=int, default=3)
    ap.add_argument("--tf-threads", type=int, default=1)
    ap.add_argument("--dds-threads", type=int, default=1)
    ap.add_argument("--limit", type=int)
    ap.add_argument("--worker", action="store_true", help=argparse.SUPPRESS)
    a = ap.parse_args()
    if a.worker:
        return worker(a)
    os.makedirs(a.out, exist_ok=True)
    files = {k: os.path.join(a.out, f"{k}.jsonl") for k in ("auctions", "contracts", "detail", "errors")}
    done = set()
    if os.path.exists(files["auctions"]):
        with open(files["auctions"]) as f:
            done = {json.loads(l)["id"] for l in f if l.strip()}
    want = None
    if a.ids:
        with open(a.ids) as f:
            want = {l.strip() for l in f if l.strip()}
    todo = []
    with open(os.path.join(a.dir, "cases.jsonl")) as f:
        for line in f:
            c = json.loads(line)
            if c["id"] not in done and (want is None or c["id"] in want):
                todo.append(c)
    if a.limit:
        todo = todo[: a.limit]
    q = queue.Queue()
    for c in todo:
        q.put(c)
    lock = threading.Lock()
    t0 = time.time()
    count = [0]

    def run(k):
        w = Worker(a, k)
        while True:
            try:
                c = q.get_nowait()
            except queue.Empty:
                return
            try:
                auction, detail = bid_case(w, c)
            except Exception as e:  # noqa: BLE001 - recorded, the run goes on
                with lock, open(files["errors"], "a") as f:
                    f.write(json.dumps({"id": c["id"], "error": str(e)}) + "\n")
                if "died" in str(e):
                    w = Worker(a, k)
                continue
            calls = [from_ben(x) for x in auction]
            ct = contract_of(calls, c["dealer"])
            with lock:
                with open(files["auctions"], "a") as f:
                    f.write(json.dumps({"id": c["id"], "dealer": c["dealer"], "calls": calls,
                                        "ben": auction}) + "\n")
                with open(files["contracts"], "a") as f:
                    f.write(json.dumps({"id": c["id"], **ct}) + "\n")
                with open(files["detail"], "a") as f:
                    f.write(json.dumps({"id": c["id"], "calls": detail}, default=float) + "\n")
                count[0] += 1
                if count[0] % 10 == 0:
                    print(f"slam_bench_ben_b: {count[0]}/{len(todo)} in {time.time() - t0:.0f} s", flush=True)

    ts = [threading.Thread(target=run, args=(k,)) for k in range(a.workers)]
    for t in ts:
        t.start()
    for t in ts:
        t.join()
    print(f"slam_bench_ben_b: {count[0]} of {len(todo)} cases in {time.time() - t0:.0f} s")


if __name__ == "__main__":
    main()
