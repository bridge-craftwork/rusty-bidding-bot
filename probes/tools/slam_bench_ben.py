#!/usr/bin/env python3
"""BEN as an entrant in the slam-odds benchmark (Rick 2026-12-15), entry (a): BEN's
single-dummy trick estimator (`BotBid.expected_tricks_sd`) given all 26 cards of the pair
and each of the truth's E/W reshuffles (L6, the 52 cards of every layout), against the
double-dummy truth.

    rbb slam-bench deals --dir RUN --ids IDS --out RUN/ben/deals.jsonl
    probes/tools/slam_bench_ben.py --dir RUN --deals RUN/ben/deals.jsonl --out RUN/ben/l6.jsonl \\
        [--ben .rbb-cache/ben/ben-0.9.0.5] [--config GIB-BBO] [--limit N] [--tf-threads 2]
    rbb slam-bench score --dir RUN --external RUN/ben/l6.jsonl

For each case and each strain decided (every suit with an 8+ fit, and NT), the contract is
six of the strain by the fixed declarer (SCORER.md), and BEN's softmax over declarer's
tricks is averaged over the layouts: one distribution, arm `BEN.L6sd`. Resumable (ids
already in --out are skipped). BEN is read only; run under cpu-gate (-c 2 to 4), after the
truth, the baseline and the sensitivity runs.

BEN's estimate is single dummy (it models a real defence and opening lead); the truth is
double dummy. Part of any gap is that difference, not error.
"""
import argparse
import json
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
DEFAULT_BEN = os.path.join(ROOT, ".rbb-cache", "ben", "ben-0.9.0.5")
HCP = {"A": 4, "K": 3, "Q": 2, "J": 1}


def facts(h):
    suits = h.split(".")  # S H D C
    return {"len": [len(s) for s in suits], "hcp": sum(HCP.get(c, 0) for s in suits for c in s)}


def declarer(n, s, strain):
    """0 North, 2 South: the longer trump hand (ties: more HCP, then North); NT: more HCP."""
    if strain == 4:
        kn, ks = (n["hcp"], 0), (s["hcp"], 0)
    else:
        kn, ks = (n["len"][strain], n["hcp"]), (s["len"][strain], s["hcp"])
    return 2 if ks > kn else 0


def worker(a):
    proto = os.fdopen(os.dup(1), "w", buffering=1)
    os.dup2(os.open(os.devnull, os.O_WRONLY), 1)
    ben = os.path.abspath(a.ben)
    os.environ.setdefault("BEN_HOME", ben)
    os.environ.setdefault("TF_CPP_MIN_LOG_LEVEL", "3")
    sys.path.insert(0, os.path.join(ben, "src"))
    os.chdir(os.path.join(ben, "src"))
    import warnings
    warnings.filterwarnings("ignore")
    import tensorflow as tf
    if a.tf_threads:
        tf.config.threading.set_intra_op_parallelism_threads(a.tf_threads)
        tf.config.threading.set_inter_op_parallelism_threads(1)
    import numpy as np
    import conf
    import binary
    from nn.models_tf2 import Models
    from sample import Sample
    from botbidder import BotBid
    from bidding import bidding
    from ddsolver import ddsolver

    cfg = a.config if os.path.isfile(a.config) else os.path.join(ben, "src", "config", a.config + ".conf")
    configuration = conf.load(cfg)
    models = Models.from_conf(configuration, ben, False)
    sampler = Sample.from_conf(configuration, False)
    dds = ddsolver.DDSolver(max_threads=1)
    parse = binary.parse_hand_f(models.n_cards_bidding)
    proto.write(json.dumps({"ready": True}) + "\n")
    # Rust/engine strain index: C D H S NT = 0..4; PBN suit order S H D C.
    pbn_index = {0: 3, 1: 2, 2: 1, 3: 0}
    letters = "CDHSN"
    for line in sys.stdin:
        req = json.loads(line)
        t0 = time.time()
        deals = [d[2:].split() for d in req["deals"]]  # N E S W
        n, s = facts(deals[0][0]), facts(deals[0][2])
        strains = [st for st in range(4) if n["len"][pbn_index[st]] + s["len"][pbn_index[st]] >= 8] + [4]
        out = []
        hands_np = np.zeros((len(deals), 4, models.n_cards_bidding), dtype=np.int32)
        for i, d in enumerate(deals):
            for seat in range(4):
                hands_np[i, seat, :] = parse(d[seat])[0]
        for st in strains:
            fn = {"len": [n["len"][pbn_index[x]] for x in range(4)], "hcp": n["hcp"]}
            fs = {"len": [s["len"][pbn_index[x]] for x in range(4)], "hcp": s["hcp"]}
            decl = declarer(fn, fs, st)
            auction = ["PAD_START"] * decl + [f"6{letters[st]}", "PASS", "PASS", "PASS"]
            ids = np.array([[bidding.BID2ID[b] for b in auction]] * len(deals), dtype=np.int32)
            bot = BotBid([False, False], deals[0][decl], models, sampler, decl, decl, dds, False, False)
            _, soft = bot.expected_tricks_sd(hands_np, ids)
            dist = np.asarray(soft, dtype=np.float64).mean(axis=0)
            out.append({"arm": "BEN.L6sd", "id": req["id"], "strain": ["C", "D", "H", "S", "NT"][st],
                        "declarer": "NS"[decl // 2], "dist": [round(float(x), 6) for x in dist]})
        proto.write(json.dumps({"id": req["id"], "rows": out, "secs": round(time.time() - t0, 3)}) + "\n")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--dir")
    ap.add_argument("--deals")
    ap.add_argument("--out")
    ap.add_argument("--ben", default=os.environ.get("BEN_SRC", DEFAULT_BEN))
    ap.add_argument("--ben-python")
    ap.add_argument("--config", default="GIB-BBO")
    ap.add_argument("--limit", type=int)
    ap.add_argument("--tf-threads", type=int, default=2)
    ap.add_argument("--worker", action="store_true", help=argparse.SUPPRESS)
    a = ap.parse_args()
    if a.worker:
        return worker(a)
    done = set()
    if os.path.exists(a.out):
        with open(a.out) as f:
            done = {json.loads(l)["id"] for l in f if l.strip()}
    todo = []
    with open(a.deals) as f:
        for line in f:
            r = json.loads(line)
            if r["id"] not in done:
                todo.append(line)
    if a.limit:
        todo = todo[: a.limit]
    py = a.ben_python or os.path.join(os.path.dirname(os.path.abspath(a.ben)), "venv", "bin", "python")
    p = subprocess.Popen([py, os.path.abspath(__file__), "--worker", "--ben", a.ben, "--config", a.config,
                          "--tf-threads", str(a.tf_threads)],
                         stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
    ready = json.loads(p.stdout.readline())
    assert ready.get("ready"), ready
    t0 = time.time()
    with open(a.out, "a") as out:
        for k, line in enumerate(todo):
            p.stdin.write(line if line.endswith("\n") else line + "\n")
            p.stdin.flush()
            res = json.loads(p.stdout.readline())
            for row in res["rows"]:
                out.write(json.dumps(row) + "\n")
            out.flush()
            if (k + 1) % 25 == 0:
                print(f"slam_bench_ben: {k + 1}/{len(todo)} in {time.time() - t0:.0f} s", flush=True)
    p.stdin.close()
    p.wait()
    print(f"slam_bench_ben: {len(todo)} cases in {time.time() - t0:.0f} s")


if __name__ == "__main__":
    main()
