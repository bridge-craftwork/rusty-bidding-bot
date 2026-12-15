#!/usr/bin/env python3
"""The slam-odds benchmark's bin frequencies (docs/slam-bench/SCHEMA.md, "Bins"):
stream Pavlicek's rpdd.zrd and histogram every pair (NS and EW) by its features.

    uv run --with numpy python3 probes/tools/slam_bench_cells.py ../rpdd-library/rpdd.zrd \
        .rbb-cache/slam-bench/hist.npz [--cells .rbb-cache/slam-bench/cells-pavlicek.json]

Run it under cpu-gate (RBB_CPUS workers); ~1 min. The output is aggregate counts of
Richard Pavlicek's deals (c) 2007 rpbridge.net: internal use, never committed or published.
`rbb slam-bench cases --cells` reads the JSON; the Rust side (`slam_bench::features`) bins a
pair the same way.

Record layout (probes/tools/rpdd_sample.py): 23 bytes; card j (0..51, SA..S2,
H, D, C) has seat code (rec[j>>2] >> 2*(j&3)) & 3, 0 W 1 N 2 E 3 S; table:
strains NT S H D C, two bytes each, seats W N E S, a nibble each, low first.

Role count per slam.rs `sums`: for an 8+ fit in suit t, the longer hand counts
hcp + length points (sum over suits of len-4), the shorter hcp + min(shortness
pts 5/3/1, len_t); equal lengths: both HCP + the larger of the two shortness
counts. R = best over 8+ fits (ties: longer fit, then majors). S = R if a fit else H.

Outputs hist.npz:
  A[H 0..40][R 0..50 (0 = no 8+ fit)][best 0..2]  best = pair's best DD
      tricks over 5 strains and both declarers: 0 <=11, 1 = 12, 2 = 13
  B[S 26..40 (S<26 dropped)][fitcls 0 none,1 8,2 9,3 10+][short 0..2]
     [ctrl 0..24][kcmiss 0..3 (3 = 3+)][q 0/1][best 0..2]
     kcmiss: keycards of the R suit missing (no fit: aces missing)
     short: pair's best shortness class in R suit's side suits (no fit: 0)
     q: trump queen held (no fit: 0)
"""
import os
import sys
from multiprocessing import Pool

import numpy as np

TOTAL = 10_485_760
REC = 23
CHUNK = 262_144
ZRD = sys.argv[1] if len(sys.argv) > 1 else ""
OUT = sys.argv[2] if len(sys.argv) > 2 else ""
CELLS = sys.argv[sys.argv.index("--cells") + 1] if "--cells" in sys.argv else None


def features(rec):
    n = rec.shape[0]
    seat = np.empty((n, 52), dtype=np.uint8)
    for j in range(52):
        seat[:, j] = (rec[:, j >> 2] >> (2 * (j & 3))) & 3
    # per seat code: len[n,4suits], hcp, ace[n,4], king[n,4], queen[n,4]
    L = np.zeros((4, n, 4), dtype=np.int16)
    HCP = np.zeros((4, n), dtype=np.int16)
    A = np.zeros((4, n, 4), dtype=np.int16)
    K = np.zeros((4, n, 4), dtype=np.int16)
    Q = np.zeros((4, n, 4), dtype=np.int16)
    val = [4, 3, 2, 1] + [0] * 9
    for j in range(52):
        su, rk = divmod(j, 13)
        col = seat[:, j]
        for s in range(4):
            m = col == s
            L[s, :, su] += m
            if rk < 4:
                HCP[s] += m * val[rk]
            if rk == 0:
                A[s, :, su] += m
            elif rk == 1:
                K[s, :, su] += m
            elif rk == 2:
                Q[s, :, su] += m
    # tricks [n, strain 5, seat 4]
    tr = np.zeros((n, 5, 4), dtype=np.int8)
    for si in range(5):
        for k in range(4):
            b = rec[:, 13 + si * 2 + k // 2]
            tr[:, si, k] = (b & 0x0F) if k % 2 == 0 else (b >> 4)
    return L, HCP, A, K, Q, tr


def pair_hists(L, HCP, A, K, Q, tr, a, b):
    n = HCP.shape[1]
    H = (HCP[a] + HCP[b]).astype(np.int32)
    lp = {s: np.clip(L[s] - 4, 0, None).sum(axis=1) for s in (a, b)}
    short_pts = {}
    for s in (a, b):
        sp = np.where(L[s] == 0, 5, np.where(L[s] == 1, 3, np.where(L[s] == 2, 1, 0)))
        short_pts[s] = sp  # per suit
    R = np.zeros(n, dtype=np.int32)
    Rsuit = np.full(n, -1, dtype=np.int32)
    Rfit = np.zeros(n, dtype=np.int32)
    # suit order in record: 0 S 1 H 2 D 3 C; prefer majors on ties: iterate C,D,H,S? use key
    for t in (3, 2, 1, 0):
        la, lb = L[a][:, t].astype(np.int32), L[b][:, t].astype(np.int32)
        fit = la + lb
        side_a = short_pts[a].sum(axis=1) - short_pts[a][:, t]
        side_b = short_pts[b].sum(axis=1) - short_pts[b][:, t]
        spa = np.minimum(side_a, la)
        spb = np.minimum(side_b, lb)
        ha, hb = HCP[a].astype(np.int32), HCP[b].astype(np.int32)
        rc = np.where(
            la > lb, ha + lp[a] + hb + spb,
            np.where(lb > la, hb + lp[b] + ha + spa, ha + hb + np.maximum(spa, spb)))
        rc = np.where(fit >= 8, rc, 0)
        key_new = rc * 100 + fit * 4 + (3 - t)
        key_old = R * 100 + Rfit * 4 + np.where(Rsuit >= 0, 3 - Rsuit, -1)
        better = (fit >= 8) & (key_new > key_old)
        R = np.where(better, rc, R)
        Rsuit = np.where(better, t, Rsuit)
        Rfit = np.where(better, fit, Rfit)
    pt = tr[:, :, [a, b]].max(axis=2).astype(np.int32)  # [n, strain NT S H D C]
    best = pt.max(axis=1)
    bcls = np.clip(best - 10, 0, 3)
    fitlen = (L[a] + L[b]).astype(np.int32)  # [n, suit S H D C]
    suit_tr = pt[:, 1:]
    fit_tr = np.where(fitlen >= 8, suit_tr, 0).max(axis=1)
    any_tr = suit_tr.max(axis=1)
    strcls = np.where(fit_tr >= 11, 1, np.where(any_tr >= 11, 2, 0))
    Rc = np.clip(R, 0, 50)
    hA = np.zeros((41, 51, 4), dtype=np.int64)
    np.add.at(hA, (H, Rc, bcls), 1)
    # B
    S = np.where(R > 0, R, H)
    keep = best >= 11
    Sb = np.clip(S, 10, 40) - 10
    fitcls = np.where(Rfit == 0, 0, np.clip(Rfit, 8, 10) - 7)
    ctrl = (2 * (A[a] + A[b]).sum(axis=1) + (K[a] + K[b]).sum(axis=1)).astype(np.int32)
    aces = (A[a] + A[b]).sum(axis=1).astype(np.int32)
    ts = np.clip(Rsuit, 0, 3)
    idx = np.arange(n)
    ktr = (K[a] + K[b])[idx, ts]
    qtr = (Q[a] + Q[b])[idx, ts]
    kc = np.where(Rsuit >= 0, aces + ktr, aces)
    kcmiss = np.where(Rsuit >= 0, 5 - kc, 4 - aces)
    kcmiss = np.clip(kcmiss, 0, 3)
    q = np.where(Rsuit >= 0, qtr, 0)
    # shortness class of the pair in side suits of the R suit (void 2, singleton 1)
    sc = np.zeros(n, dtype=np.int32)
    for s in (a, b):
        for t in range(4):
            side = (Rsuit >= 0) & (ts != t)
            l = L[s][:, t]
            sc = np.where(side & (l == 0), 2, np.where(side & (l == 1), np.maximum(sc, 1), sc))
    hB = np.zeros((31, 4, 3, 25, 4, 2, 4, 3), dtype=np.int64)
    k = keep
    np.add.at(hB, (Sb[k], fitcls[k], sc[k], ctrl[k], kcmiss[k], q[k], bcls[k], strcls[k]), 1)
    return hA, hB


def work(start):
    cnt = min(CHUNK, TOTAL - start)
    with open(ZRD, "rb") as f:
        f.seek(start * REC)
        buf = f.read(cnt * REC)
    rec = np.frombuffer(buf, dtype=np.uint8).reshape(cnt, REC)
    L, HCP, A, K, Q, tr = features(rec)
    # seat codes: 0 W 1 N 2 E 3 S ; trick table seat order W N E S same as codes
    hA1, hB1 = pair_hists(L, HCP, A, K, Q, tr, 1, 3)
    hA2, hB2 = pair_hists(L, HCP, A, K, Q, tr, 0, 2)
    return hA1 + hA2, hB1 + hB2


def main():
    starts = list(range(0, TOTAL, CHUNK))
    limit = int(os.environ.get("LIMIT_CHUNKS", "0"))
    if limit:
        starts = starts[:limit]
    hA = np.zeros((41, 51, 4), dtype=np.int64)
    hB = np.zeros((31, 4, 3, 25, 4, 2, 4, 3), dtype=np.int64)
    with Pool(int(os.environ.get("RBB_CPUS", "4"))) as p:
        for i, (a, b) in enumerate(p.imap_unordered(work, starts)):
            hA += a
            hB += b
            print(f"{i + 1}/{len(starts)}", file=sys.stderr, flush=True)
    np.savez(OUT, A=hA, B=hB, deals=min(TOTAL, len(starts) * CHUNK))
    if CELLS:
        write_cells(hB, CELLS)


def write_cells(B, path):
    """Collapse B to the benchmark's 1,080 bins: S band (<=21, 22-24, 25-27, 28-30, 31-33,
    34+) x fit (none, 8, 9, 10+) x shortness (none, singleton, void) x controls (<=5, 6-7,
    8-9, 10-11, 12) x keycards missing (0, 1, 2+), row-major."""
    import json
    sb = np.digitize(np.arange(10, 41), [22, 25, 28, 31, 34])
    cv = np.digitize(np.arange(25), [6, 8, 10, 12])
    X = B.sum(axis=(5, 6))  # drop q and best: [S][fit][short][ctrl][kcm][strain]
    cell = np.zeros((6, 4, 3, 5, 3), dtype=np.int64)
    for si in range(31):
        for ci in range(25):
            part = X[si, :, :, ci, :, :].sum(axis=-1)  # [fit][short][kcm 0..3]
            cell[sb[si], :, :, cv[ci], 0] += part[..., 0]
            cell[sb[si], :, :, cv[ci], 1] += part[..., 1]
            cell[sb[si], :, :, cv[ci], 2] += part[..., 2] + part[..., 3]
    with open(path, "w") as f:
        json.dump({"source": "aggregate counts of pairs making 11+ tricks DD on the actual deal, "
                             "by bin, from Richard Pavlicek's 10,485,760 solved deals (c) 2007 "
                             "rpbridge.net; internal use, never published or committed",
                   "pairs_total": 2 * TOTAL, "counts": [int(x) for x in cell.ravel()]}, f)


if __name__ == "__main__":
    main()
