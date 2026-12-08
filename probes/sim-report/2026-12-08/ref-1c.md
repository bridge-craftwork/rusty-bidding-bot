# Sim report: ref-1c

Seat **S** holds `AK7.T9.Q764.QJT7`; auction `1C Pass` (dealer N, vul None, IMP).
Note: Wide reference: responder to a 1C opening with 12 HCP balanced, 2NT against 3NT (board 53105 of the 100k corpus)

Stamp: engine `rbb 0.21.0 (rule language 3)`, rules `98b6228`, card 21GF-GIB, variant `base`, referee DD, p none, **N = 500** (asked 500), seed 11737984772548251690, acceptance 5.378%; sim ms: deal 18, solve 423, total 442 (6 threads); 2026-12-08.

## 1. The real deal as a test case
Pre-dealt into the sim's script: **emitted**.

Real deal at DD: 2NT N 8 tricks (makes); 3NT N 8 tricks (fails); par NS 1N+1.

## 2. The hidden seats

HCP, `points`, `controls`, `losers` are the engine's definitions (eval.rs terms), recomputed on the samples. Variety: entropy in bits of (shape S-H-D-C × HCP band of 3); an unconditioned hand has the baseline. `real` gives the real hand's value and mid-rank percentile in the sample.

| seat | variety (bits / baseline) | HCP mean ± sd [5-95%] | real | points [5-95%] | controls | losers | S / H / D / C mean [5-95%] | top shapes | real shape freq |
|---|---|---|---|---|---|---|---|---|---|
| N partner | 5.43 / 8.17 | 13.2 ± 1.9 [11-18] | 13 (52th) | 13.9 [12-18] real 13 | 4.8 [3-7] real 5 | 7.2 [5-9] real 7 | 3.0 [1-4] r4 / 3.2 [2-4] r4 / 2.5 [1-4] r2 / 4.3 [3-6] r3 | 3-4-3-3 10%, 3-3-3-4 8%, 4-4-2-3 7%, 2-4-2-5 7% | 4-4-2-3 7% |
| E RHO | 7.30 / 8.17 | 6.3 ± 2.8 [2-11] | 7 (60th) | 7.2 [3-11] real 7 | 1.8 [0-4] real 2 | 8.9 [7-11] real 9 | 3.6 [2-5] r3 / 3.7 [2-5] r4 / 3.3 [2-5] r2 / 2.5 [1-4] r4 | 5-3-3-2 4%, 3-4-4-2 4%, 4-4-3-2 4%, 3-5-3-2 4% | 3-4-2-4 1% |
| W LHO | 7.53 / 8.17 | 8.4 ± 2.8 [4-13] | 8 (45th) | 9.4 [5-14] real 9 | 2.5 [0-5] real 2 | 8.1 [6-10] real 9 | 3.5 [2-5] r3 / 4.1 [2-6] r3 / 3.2 [1-5] r5 / 2.2 [1-4] r2 | 4-4-3-2 5%, 3-4-3-3 5%, 3-5-3-2 4%, 4-5-3-1 4% | 3-3-5-2 2% |

## 3. Double dummy (A: dealt and solved)

Tricks for declarer N (share of deals):

| strain | mean | <=4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| C | 9.90 |  |  |  | 1% | 8% | 27% | 35% | 22% | 6% | 1% |
| D | 8.21 | 2% | 3% | 8% | 18% | 23% | 23% | 13% | 6% | 2% |  |
| H | 6.80 | 6% | 16% | 22% | 21% | 23% | 8% | 3% | 0% | 1% |  |
| S | 7.51 | 3% | 9% | 16% | 24% | 20% | 17% | 8% | 2% | 1% | 0% |
| NT | 8.65 | 1% | 0% | 4% | 12% | 31% | 29% | 15% | 5% | 3% | 0% |

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| 2NT:N (base) | 2NT N | 83% ± 2 | 52% ± 2 | | | | | |
| 3NT:N | 3NT N | 52% ± 2 | 24% ± 2 | +1.26 ± 0.23 / -0.95 ± 0.18 | 52% / 24% | P(makes) vs trip point (IMP +6/-5 (trip_points.py rule: loss / (gain + loss))) | 45.5% | **coin flip (plain and biased disagree)** |

### B, library class a: 500 deals (supply est. 3112; 15857 views prefiltered of 57805 matching our hand; 0.4 s wall, 0.3 s CPU)

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| 2NT:N (base) | 2NT N | 85% ± 2 | 57% ± 2 | | | | | |
| 3NT:N | 3NT N | 57% ± 2 | 26% ± 2 | +1.68 ± 0.23 / -0.86 ± 0.19 | 57% / 26% | P(makes) vs trip point (IMP +6/-5 (trip_points.py rule: loss / (gain + loss))) | 45.5% | **coin flip (plain and biased disagree)** |

### B, library class b: 500 deals (supply est. 8837; 47311 views prefiltered of 171014 matching our hand; 0.5 s wall, 0.5 s CPU)

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| 2NT:N (base) | 2NT N | 80% ± 2 | 54% ± 2 | | | | | |
| 3NT:N | 3NT N | 54% ± 2 | 25% ± 2 | +1.57 ± 0.22 / -0.88 ± 0.19 | 54% / 25% | P(makes) vs trip point (IMP +6/-5 (trip_points.py rule: loss / (gain + loss))) | 45.5% | **coin flip (plain and biased disagree)** |

### B, library class R: 104 deals (supply est. 104; 462 views prefiltered of 1500 matching our hand; 0.2 s wall, 0.1 s CPU)

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| 2NT:N (base) | 2NT N | 86% ± 3 | 59% ± 5 | | | | | |
| 3NT:N | 3NT N | 59% ± 5 | 26% ± 4 | +1.88 ± 0.49 / -0.90 ± 0.42 | 59% / 26% | P(makes) vs trip point (IMP +6/-5 (trip_points.py rule: loss / (gain + loss))) | 45.5% | **coin flip (plain and biased disagree)** |
