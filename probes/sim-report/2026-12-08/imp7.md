# Sim report: imp7

Seat **N** holds `Q9872.532.AT43.9`; auction `1NT Pass 2H Pass 3H Pass` (dealer S, vul All, IMP).
Note: North's 3S/4S after 1NT P 2H P 3H P; South conditioned explicitly (16-17 balanced, 4+ spades, two hearts) on the knowledge after 2H, as in the fallback-stops run
Actual contract at the table: 3♠ N; field: {'3♠ N': 5, '4♠ N': 3, '3♠ S': 15, '4♠ S': 7}.

Stamp: engine `rbb 0.21.0 (rule language 3)`, rules `98b6228`, card 21GF-GIB, variant `base`, referee DD, p none, **N = 500** (asked 500), seed 5819552799108396117, acceptance 0.220%; sim ms: deal 50, solve 236, total 287 (6 threads); 2026-12-08.

## 1. The real deal as a test case
Pre-dealt into the sim's script: **emitted**.

Real deal at DD: 3S S 10 tricks (makes); 4S S 10 tricks (makes); par NS 4S=.

## 2. The hidden seats

HCP, `points`, `controls`, `losers` are the engine's definitions (eval.rs terms), recomputed on the samples. Variety: entropy in bits of (shape S-H-D-C × HCP band of 3); an unconditioned hand has the baseline. `real` gives the real hand's value and mid-rank percentile in the sample.

| seat | variety (bits / baseline) | HCP mean ± sd [5-95%] | real | points [5-95%] | controls | losers | S / H / D / C mean [5-95%] | top shapes | real shape freq |
|---|---|---|---|---|---|---|---|---|---|
| E LHO | 7.32 / 8.17 | 9.3 ± 2.9 [4-14] | 12 (82th) | 10.7 [6-16] real 14 | 2.5 [0-5] real 4 | 7.5 [5-10] real 7 | 1.8 [0-3] r3 / 4.0 [3-6] r3 / 2.8 [1-5] r1 / 4.4 [3-6] r6 | 2-4-3-4 6%, 1-4-3-5 5%, 2-3-3-5 5%, 2-5-2-4 5% | 3-3-1-6 1% |
| S partner | 1.49 / 8.17 | 16.4 ± 0.5 [16-17] | 16 (30th) | 16.8 [16-18] real 17 | 5.5 [4-7] real 5 | 6.5 [6-7] real 6 | 4.2 [4-5] r5 / 2.0 [2-2] r2 / 3.3 [3-4] r3 / 3.5 [3-4] r3 | 4-2-3-4 49%, 4-2-4-3 33%, 5-2-3-3 19% | 5-2-3-3 19% |
| W RHO | 7.32 / 8.17 | 8.2 ± 2.8 [4-13] | 6 (22th) | 9.4 [5-14] real 9 | 2.0 [0-4] real 1 | 8.0 [6-10] real 7 | 2.0 [0-4] r0 / 4.0 [2-5] r5 / 2.9 [1-5] r5 / 4.2 [2-6] r3 | 2-4-3-4 6%, 2-4-2-5 6%, 2-5-2-4 5%, 3-4-2-4 4% | 0-5-5-3 0% |

## 3. Double dummy (A: dealt and solved)

Tricks for declarer S (share of deals):

| strain | mean | <=4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| C | 4.94 | 37% | 30% | 23% | 10% | 1% |  |  |  |  |  |
| D | 8.87 |  | 0% | 2% | 8% | 28% | 35% | 17% | 9% | 0% | 0% |
| H | 5.12 | 29% | 31% | 29% | 10% | 1% |  |  |  |  |  |
| S | 10.05 |  |  |  |  | 2% | 19% | 52% | 25% | 2% |  |
| NT | 7.47 | 2% | 4% | 12% | 26% | 43% | 9% | 4% | 0% |  |  |

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| 3S:S (base) | 3S S | 98% ± 1 | 79% ± 2 | | | | | |
| 4S:S | 4S S | 79% ± 2 | 27% ± 2 | +6.65 ± 0.29 / -1.04 ± 0.31 | 79% / 27% | P(makes) vs trip point (IMP +10/-6 (trip_points.py rule: loss / (gain + loss))) | 37.5% | **coin flip (plain and biased disagree)** |

### B, library class a: 29 deals (supply est. 29; 1230 views prefiltered of 14330 matching our hand; 0.1 s wall, 0.1 s CPU)

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| 3S:S (base) | 3S S | 93% ± 5 | 59% ± 9 | | | | | |
| 4S:S | 4S S | 59% ± 9 | 7% ± 5 | +3.59 ± 1.45 / -3.66 ± 0.75 | 59% / 7% | P(makes) vs trip point (IMP +10/-6 (trip_points.py rule: loss / (gain + loss))) | 37.5% | **coin flip (plain and biased disagree)** |

### B, library class b: 83 deals (supply est. 83; 3629 views prefiltered of 43221 matching our hand; 0.2 s wall, 0.2 s CPU)

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| 3S:S (base) | 3S S | 93% ± 3 | 55% ± 5 | | | | | |
| 4S:S | 4S S | 55% ± 5 | 8% ± 3 | +3.08 ± 0.86 / -3.31 ± 0.47 | 55% / 8% | P(makes) vs trip point (IMP +10/-6 (trip_points.py rule: loss / (gain + loss))) | 37.5% | **coin flip (plain and biased disagree)** |

### B, library class R: 35 deals (supply est. 35; 1020 views prefiltered of 12318 matching our hand; 0.1 s wall, 0.1 s CPU)

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| 3S:S (base) | 3S S | 91% ± 5 | 80% ± 7 | | | | | |
| 4S:S | 4S S | 80% ± 7 | 14% ± 6 | +7.06 ± 1.02 / -3.11 ± 0.94 | 80% / 14% | P(makes) vs trip point (IMP +10/-6 (trip_points.py rule: loss / (gain + loss))) | 37.5% | **coin flip (plain and biased disagree)** |
