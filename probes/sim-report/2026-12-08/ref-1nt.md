# Sim report: ref-1nt

Seat **S** holds `J3.K85.AJ64.T853`; auction `1NT Pass` (dealer N, vul None, IMP).
Note: Narrow reference: responder to a 15-17 1NT with 9 HCP balanced, 2NT against 3NT (board 37489 of the 100k Random_Pavlicek corpus, a range excluded from the library index)

Stamp: engine `rbb 0.21.0 (rule language 3)`, rules `98b6228`, card 21GF-GIB, variant `base`, referee DD, p none, **N = 500** (asked 500), seed 17179720565767914493, acceptance 5.325%; sim ms: deal 13, solve 1229, total 1243 (6 threads); 2026-12-08.

## 1. The real deal as a test case
Pre-dealt into the sim's script: **emitted**.

Real deal at DD: 2NT N 9 tricks (makes); 3NT N 9 tricks (makes); par S 3N+1.

## 2. The hidden seats

HCP, `points`, `controls`, `losers` are the engine's definitions (eval.rs terms), recomputed on the samples. Variety: entropy in bits of (shape S-H-D-C × HCP band of 3); an unconditioned hand has the baseline. `real` gives the real hand's value and mid-rank percentile in the sample.

| seat | variety (bits / baseline) | HCP mean ± sd [5-95%] | real | points [5-95%] | controls | losers | S / H / D / C mean [5-95%] | top shapes | real shape freq |
|---|---|---|---|---|---|---|---|---|---|
| N partner | 4.75 / 8.17 | 15.8 ± 0.8 [15-17] | 17 (87th) | 16.4 [15-18] real 17 | 5.1 [4-7] real 5 | 6.4 [5-7] real 6 | 3.4 [2-5] r4 / 3.3 [2-5] r3 / 3.1 [2-5] r2 / 3.3 [2-5] r4 | 4-3-3-3 9%, 3-4-3-3 6%, 4-3-2-4 5%, 4-4-2-3 5% | 4-3-2-4 5% |
| E RHO | 7.58 / 8.17 | 7.3 ± 3.0 [3-12] | 10 (81th) | 8.4 [4-13] real 11 | 1.8 [0-4] real 4 | 8.4 [7-10] real 7 | 3.8 [2-6] r4 / 3.3 [2-5] r1 / 3.0 [1-5] r5 / 2.9 [1-5] r3 | 4-3-3-3 5%, 4-4-3-2 4%, 4-3-2-4 4%, 5-2-3-3 3% | 4-1-5-3 0% |
| W LHO | 7.63 / 8.17 | 7.8 ± 3.0 [3-13] | 4 (11th) | 8.9 [4-14] real 6 | 2.1 [0-4] real 0 | 8.2 [6-10] real 9 | 3.8 [2-6] r3 / 3.4 [2-5] r6 / 2.9 [1-5] r2 / 2.8 [1-5] r2 | 4-3-3-3 4%, 4-4-2-3 4%, 4-4-3-2 4%, 5-3-3-2 4% | 3-6-2-2 0% |

## 3. Double dummy (A: dealt and solved)

Tricks for declarer N (share of deals):

| strain | mean | <=4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| C | 8.73 |  | 0% | 3% | 13% | 26% | 29% | 24% | 5% |  |  |
| D | 8.71 |  | 1% | 3% | 12% | 26% | 33% | 19% | 6% | 0% |  |
| H | 7.73 | 1% | 4% | 12% | 28% | 25% | 20% | 9% | 1% |  |  |
| S | 6.88 | 6% | 14% | 21% | 25% | 19% | 11% | 3% | 1% |  |  |
| NT | 8.43 | 0% | 0% | 2% | 16% | 32% | 34% | 14% | 1% |  |  |

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| 2NT:N (base) | 2NT N | 81% ± 2 | 49% ± 2 | | | | | |
| 3NT:N | 3NT N | 49% ± 2 | 15% ± 2 | +0.98 ± 0.23 / -1.85 ± 0.16 | 49% / 15% | P(makes) vs trip point (IMP +6/-5 (trip_points.py rule: loss / (gain + loss))) | 45.5% | **coin flip (plain and biased disagree)** |

### B, library class a: 500 deals (supply est. 3621; 4555 views prefiltered of 67128 matching our hand; 0.2 s wall, 0.2 s CPU)

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| 2NT:N (base) | 2NT N | 80% ± 2 | 47% ± 2 | | | | | |
| 3NT:N | 3NT N | 47% ± 2 | 16% ± 2 | +0.74 ± 0.23 / -1.62 ± 0.16 | 47% / 16% | P(makes) vs trip point (IMP +6/-5 (trip_points.py rule: loss / (gain + loss))) | 45.5% | **coin flip (plain and biased disagree)** |

### B, library class b: 500 deals (supply est. 10325; 13423 views prefiltered of 198184 matching our hand; 0.4 s wall, 0.4 s CPU)

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| 2NT:N (base) | 2NT N | 82% ± 2 | 50% ± 2 | | | | | |
| 3NT:N | 3NT N | 50% ± 2 | 20% ± 2 | +1.01 ± 0.23 / -1.34 ± 0.17 | 50% / 20% | P(makes) vs trip point (IMP +6/-5 (trip_points.py rule: loss / (gain + loss))) | 45.5% | **coin flip (plain and biased disagree)** |

### B, library class R: 140 deals (supply est. 140; 175 views prefiltered of 2200 matching our hand; 0.1 s wall, 0.1 s CPU)

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| 2NT:N (base) | 2NT N | 87% ± 3 | 49% ± 4 | | | | | |
| 3NT:N | 3NT N | 49% ± 4 | 16% ± 3 | +0.81 ± 0.44 / -1.67 ± 0.31 | 49% / 16% | P(makes) vs trip point (IMP +6/-5 (trip_points.py rule: loss / (gain + loss))) | 45.5% | **coin flip (plain and biased disagree)** |
