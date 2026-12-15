# Sim report: mp6

Seat **S** holds `JT.A.AKT75.K9852`; auction `Pass 1D X 1H 1S` (dealer E, vul EW, MP).
Note: Brill 2026-12-07 strongest-hand board
Actual contract at the table: 1♠ E; field: {'2♠ E': 13, '3♦ S': 15, '1NT S': 1}.

Stamp: engine `rbb 0.21.0 (rule language 3)`, rules `98b6228`, card 21GF-GIB, variant `base`, referee DD, p none, **N = 500** (asked 500), seed 946581710210874702, acceptance 0.357%; sim ms: deal 56, solve 1696, total 1753 (6 threads); 2026-12-08.

## 1. The real deal as a test case
Pre-dealt into the sim's script: **NOT emitted**.
- W (LHO) fails: `(((hcp(west) + ((spades(west) > 4 ? spades(west) - 4 : 0) + (hearts(west) > 4 ? hearts(west) - 4 : 0) + (diamonds(west) > 4 ? diamonds(west) - 4 : 0) + (clubs(west) > 4 ? clubs(west) - 4 : 0))) >= 12) && (((spades(west) >= 3) && (hearts(west) >= 3) && (clubs(west) >= 3)) || ((spades(west) >= 4) && (hearts(west) >= 4) && (diamonds(west) <= 3))) && (spades(west) <= 4) && (hearts(west) <= 4) && (clubs(west) <= 5) && (diamonds(west) <= 2))`
  - excluded at call 3 `X` by W (rules/competitive/takeout-double.bid:65: Takeout: the unbid suits and 12+): `hcp+length_points>=12, (S>=3, H>=3, C>=3) | (S>=4, H>=4, D<=3), S<=4, H<=4, C<=5, D<=2`

Real deal at DD: 1S E 7 tricks (makes); 2D S 11 tricks (makes); 3C S 9 tricks (makes); par NS 5D=.

## 2. The hidden seats

HCP, `points`, `controls`, `losers` are the engine's definitions (eval.rs terms), recomputed on the samples. Variety: entropy in bits of (shape S-H-D-C × HCP band of 3); an unconditioned hand has the baseline. `real` gives the real hand's value and mid-rank percentile in the sample.

| seat | variety (bits / baseline) | HCP mean ± sd [5-95%] | real | points [5-95%] | controls | losers | S / H / D / C mean [5-95%] | top shapes | real shape freq |
|---|---|---|---|---|---|---|---|---|---|
| N partner | 5.95 / 8.17 | 6.0 ± 1.2 [4-8] | 7 (78th) | 7.4 [6-10] real 7 | 1.1 [0-2] real 2 | 8.4 [7-10] real 9 | 2.6 [1-4] r3 / 5.1 [4-6] r4 / 3.3 [1-5] r4 / 2.0 [1-4] r2 | 3-5-3-2 8%, 3-4-4-2 6%, 3-6-3-1 6%, 2-5-4-2 5% | 3-4-4-2 6% |
| E RHO | 5.94 / 8.17 | 6.4 ± 1.2 [5-8] | 7 (70th) | 7.4 [6-10] real 8 | 1.3 [0-3] real 2 | 8.3 [7-10] real 8 | 4.8 [4-6] r4 / 3.3 [2-5] r5 / 3.0 [1-5] r2 / 1.9 [1-4] r2 | 5-4-2-2 7%, 4-4-3-2 7%, 5-3-3-2 7%, 4-3-4-2 5% | 4-5-2-2 1% |
| W LHO | 3.37 / 8.17 | 12.6 ± 1.1 [11-15] | 11 (5th) | 13.1 [12-15] real 11 | 3.6 [2-5] real 2 | 7.0 [6-8] real 8 | 3.6 [3-4] r4 / 3.6 [3-4] r3 / 1.7 [1-2] r2 / 4.1 [3-5] r4 | 4-4-2-3 25%, 4-3-2-4 17%, 3-4-2-4 16%, 3-3-2-5 14% | 4-3-2-4 17% |

## 3. Double dummy (A: dealt and solved)

Tricks for declarer S (share of deals):

| strain | mean | <=4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| C | 7.62 | 1% | 7% | 19% | 23% | 20% | 15% | 11% | 3% | 0% | 0% |
| D | 9.00 |  | 1% | 5% | 9% | 18% | 26% | 25% | 14% | 1% | 0% |
| H | 6.35 | 13% | 17% | 22% | 26% | 15% | 6% | 2% | 0% |  |  |
| S | 4.47 | 54% | 28% | 10% | 6% | 1% | 0% |  |  |  |  |
| NT | 6.34 | 7% | 19% | 26% | 29% | 16% | 2% | 0% |  |  |  |

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| P (base) | 1S E | 80% ± 2 (theirs) | 62% ± 2 (theirs) | | | | | |
| 2D | 2D S | 84% ± 2 | 66% ± 2 | +4.02 ± 0.14 / +1.11 ± 0.19 | 87% / 65% | MP against the baseline vs 50% | 50.0% | **clear right** |
| 3C | 3C S | 30% ± 2 | 15% ± 2 | +0.74 ± 0.17 / -2.66 ± 0.17 | 61% / 23% | MP against the baseline vs 50% | 50.0% | **coin flip (plain and biased disagree)** |

### B, library class a: 17 deals (supply est. 17; 50 views prefiltered of 4710 matching our hand; 0.1 s wall, 0.1 s CPU)


### B, library class b: 41 deals (supply est. 41; 133 views prefiltered of 14477 matching our hand; 0.1 s wall, 0.1 s CPU)

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| P (base) | 1S E | 78% ± 6 (theirs) | 46% ± 8 (theirs) | | | | | |
| 2D | 2D S | 80% ± 6 | 68% ± 7 | +3.80 ± 0.50 / +0.44 ± 0.62 | 85% / 56% | MP against the baseline vs 50% | 50.0% | **coin flip (within 2 SE)** |
| 3C | 3C S | 46% ± 8 | 22% ± 6 | +1.56 ± 0.67 / -2.41 ± 0.68 | 63% / 34% | MP against the baseline vs 50% | 50.0% | **coin flip (plain and biased disagree)** |

### B, library class R: 1 deals (supply est. 1; 1 views prefiltered of 165 matching our hand; 0.1 s wall, 0.1 s CPU)

