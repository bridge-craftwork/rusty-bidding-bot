# Sim report: imp1

Seat **S** holds `AJ76.AK72.KJ4.82`; auction `Pass 1C X Pass 1H Pass` (dealer N, vul None, IMP).
Note: Brill 2026-12-07 strongest-hand board
Actual contract at the table: 3♣ E; field: {'3♥ N': 2, '2♥ N': 23, '3♣ E': 2, '2♣ E': 1, '4♥ N': 2}.

Stamp: engine `rbb 0.21.0 (rule language 3)`, rules `98b6228`, card 21GF-GIB, variant `base`, referee DD, p none, **N = 500** (asked 500), seed 12805774978048278637, acceptance 0.415%; sim ms: deal 55, solve 374, total 430 (6 threads); 2026-12-08.

## 1. The real deal as a test case
Pre-dealt into the sim's script: **emitted**.

Real deal at DD: 1H N 8 tricks (makes); 2H N 8 tricks (makes); 3H N 8 tricks (fails); par NS 3DX-1; NS 3HX-1.

## 2. The hidden seats

HCP, `points`, `controls`, `losers` are the engine's definitions (eval.rs terms), recomputed on the samples. Variety: entropy in bits of (shape S-H-D-C × HCP band of 3); an unconditioned hand has the baseline. `real` gives the real hand's value and mid-rank percentile in the sample.

| seat | variety (bits / baseline) | HCP mean ± sd [5-95%] | real | points [5-95%] | controls | losers | S / H / D / C mean [5-95%] | top shapes | real shape freq |
|---|---|---|---|---|---|---|---|---|---|
| N partner | 5.26 / 8.17 | 7.1 ± 1.5 [4-9] | 7 (44th) | 7.8 [5-10] real 7 | 1.6 [0-3] real 1 | 8.6 [7-10] real 8 | 2.5 [1-4] r3 / 4.1 [4-5] r4 / 3.3 [2-5] r4 / 3.0 [2-5] r2 | 2-4-4-3 14%, 3-4-3-3 13%, 3-4-4-2 11%, 2-4-3-4 10% | 3-4-4-2 11% |
| E RHO | 5.00 / 8.17 | 13.2 ± 1.4 [11-16] | 14 (70th) | 14.3 [12-17] real 15 | 3.9 [2-6] real 4 | 6.6 [5-8] real 6 | 3.0 [2-4] r4 / 2.3 [1-4] r2 / 3.0 [2-4] r2 / 4.7 [3-6] r5 | 2-2-4-5 13%, 3-1-4-5 10%, 3-2-3-5 9%, 4-1-3-5 9% | 4-2-2-5 8% |
| W LHO | 5.66 / 8.17 | 3.7 ± 1.1 [2-5] | 3 (24th) | 4.6 [2-6] real 4 | 0.6 [0-2] real 1 | 9.7 [8-11] real 10 | 3.5 [2-5] r2 / 2.6 [1-4] r3 / 3.7 [2-5] r4 / 3.2 [2-4] r4 | 3-2-4-4 7%, 3-3-4-3 7%, 4-2-4-3 7%, 4-3-3-3 6% | 2-3-4-4 5% |

## 3. Double dummy (A: dealt and solved)

Tricks for declarer N (share of deals):

| strain | mean | <=4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| C | 6.11 | 10% | 24% | 29% | 20% | 12% | 4% | 1% |  |  |  |
| D | 7.49 | 4% | 10% | 17% | 17% | 22% | 15% | 11% | 3% | 0% |  |
| H | 9.39 |  |  | 1% | 3% | 13% | 35% | 36% | 11% | 1% |  |
| S | 7.78 | 1% | 6% | 14% | 22% | 22% | 19% | 12% | 2% | 1% |  |
| NT | 7.59 | 1% | 2% | 13% | 31% | 33% | 16% | 3% | 0% |  |  |

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| P (base) | 1H N | 99% ± 0 | 96% ± 1 | | | | | |
| 2H | 2H N | 96% ± 1 | 83% ± 2 | -0.14 ± 0.03 / -0.62 ± 0.06 | 48% / 41% | IMPs against the baseline vs 0 | 0 | **clear wrong** |
| 3H | 3H N | 83% ± 2 | 48% ± 2 | -0.72 ± 0.07 / -2.18 ± 0.10 | 41% / 24% | IMPs against the baseline vs 0 | 0 | **clear wrong** |

### B, library class a: 102 deals (supply est. 102; 1666 views prefiltered of 24531 matching our hand; 0.2 s wall, 0.1 s CPU)

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| P (base) | 1H N | 100% ± 0 | 96% ± 2 | | | | | |
| 2H | 2H N | 96% ± 2 | 84% ± 4 | -0.16 ± 0.08 / -0.55 ± 0.13 | 48% / 42% | IMPs against the baseline vs 0 | 0 | **clear wrong** |
| 3H | 3H N | 84% ± 4 | 41% ± 5 | -0.67 ± 0.15 / -2.43 ± 0.21 | 42% / 21% | IMPs against the baseline vs 0 | 0 | **clear wrong** |

### B, library class b: 266 deals (supply est. 266; 4942 views prefiltered of 74863 matching our hand; 0.3 s wall, 0.2 s CPU)

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| P (base) | 1H N | 99% ± 1 | 95% ± 1 | | | | | |
| 2H | 2H N | 95% ± 1 | 79% ± 2 | -0.18 ± 0.05 / -0.73 ± 0.09 | 48% / 40% | IMPs against the baseline vs 0 | 0 | **clear wrong** |
| 3H | 3H N | 79% ± 2 | 42% ± 3 | -0.86 ± 0.10 / -2.42 ± 0.13 | 40% / 21% | IMPs against the baseline vs 0 | 0 | **clear wrong** |

### B, library class R: 3 deals (supply est. 3; 60 views prefiltered of 635 matching our hand; 0.1 s wall, 0.1 s CPU)

