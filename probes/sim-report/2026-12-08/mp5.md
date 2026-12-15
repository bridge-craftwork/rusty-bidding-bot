# Sim report: mp5

Seat **S** holds `9.AKQJT8.AJ854.5`; auction `Pass 1C 2NT Pass 3H Pass` (dealer N, vul NS, MP).
Note: Brill 2026-12-07 strongest-hand board
Actual contract at the table: 3♥ N; field: {'4♥ N': 15, '5♥ S': 6, '4♥ S': 2, '3♥ N': 3, '4♣ E': 1, '5♣X E': 1, '6NTX S': 1}.

Stamp: engine `rbb 0.21.0 (rule language 3)`, rules `98b6228`, card 21GF-GIB, variant `base`, referee DD, p none, **N = 500** (asked 500), seed 125981675913816928, acceptance 2.388%; sim ms: deal 33, solve 127, total 162 (6 threads); 2026-12-08.

## 1. The real deal as a test case
Pre-dealt into the sim's script: **NOT emitted**.
- E (RHO) fails: `((hcp(east) >= 10) && ((hcp(east) + ((spades(east) > 4 ? spades(east) - 4 : 0) + (hearts(east) > 4 ? hearts(east) - 4 : 0) + (diamonds(east) > 4 ? diamonds(east) - 4 : 0) + (clubs(east) > 4 ? clubs(east) - 4 : 0))) >= 12) && (hcp(east) <= 21) && (((hcp(east) + ((spades(east) > 4 ? spades(east) - 4 : 0) + (hearts(east) > 4 ? hearts(east) - 4 : 0) + (diamonds(east) > 4 ? diamonds(east) - 4 : 0) + (clubs(east) > 4 ? clubs(east) - 4 : 0))) <= 22) || (hcp(east) <= 18)) && ((clubs(east) > diamonds(east)) || ((clubs(east) == 3) && (diamonds(east) == 3))) && ((hearts(east) <= 4) || (hearts(east) < clubs(east))) && ((spades(east) <= 4) || (spades(east) < clubs(east))) && ((hcp(east) >= 11) || (clubs(east) <= 5)))`
  - excluded at call 2 `1C` by E (rules/base/base.bid:76: 3+ clubs): `hcp>=10, hcp+length_points>=12, hcp<=21, hcp+length_points<=22 | hcp<=18, C>D | (C=3, D=3), H<=4 | H<C, S<=4 | S<C, hcp>=11 | C<=5`

Real deal at DD: 3H N 10 tricks (makes); 4H N 10 tricks (makes); par EW 5CX-2.

## 2. The hidden seats

HCP, `points`, `controls`, `losers` are the engine's definitions (eval.rs terms), recomputed on the samples. Variety: entropy in bits of (shape S-H-D-C × HCP band of 3); an unconditioned hand has the baseline. `real` gives the real hand's value and mid-rank percentile in the sample.

| seat | variety (bits / baseline) | HCP mean ± sd [5-95%] | real | points [5-95%] | controls | losers | S / H / D / C mean [5-95%] | top shapes | real shape freq |
|---|---|---|---|---|---|---|---|---|---|
| N partner | 6.00 / 8.17 | 6.7 ± 2.2 [3-10] | 8 (67th) | 7.9 [4-11] real 9 | 1.7 [0-3] real 1 | 8.6 [7-10] real 8 | 4.4 [3-6] r5 / 2.8 [2-4] r3 / 2.0 [1-3] r3 / 3.8 [2-6] r2 | 4-3-2-4 11%, 4-3-3-3 11%, 5-3-2-3 8%, 3-3-3-4 8% | 5-3-3-2 5% |
| E RHO | 5.60 / 8.17 | 12.7 ± 1.3 [11-15] | 10 (0th, outside 90%) | 14.1 [12-17] real 13 | 4.0 [2-5] real 3 | 6.3 [5-8] real 5 | 3.4 [2-4] r4 / 1.9 [0-3] r1 / 2.6 [1-4] r1 / 5.1 [4-6] r7 | 4-2-3-4 9%, 4-1-3-5 9%, 4-2-2-5 8%, 3-2-3-5 5% | 4-1-1-7 0% |
| W LHO | 6.92 / 8.17 | 5.5 ± 2.3 [2-9] | 7 (75th) | 6.7 [3-10] real 8 | 1.3 [0-3] real 3 | 8.8 [7-10] real 10 | 4.3 [2-6] r3 / 2.3 [1-4] r3 / 3.3 [2-5] r4 / 3.1 [1-4] r3 | 4-2-3-4 6%, 5-2-3-3 6%, 4-3-3-3 5%, 4-2-4-3 4% | 3-3-4-3 2% |

## 3. Double dummy (A: dealt and solved)

Tricks for declarer N (share of deals):

| strain | mean | <=4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| C | 4.82 | 44% | 24% | 18% | 8% | 4% | 2% | 0% |  |  |  |
| D | 8.98 | 0% | 3% | 5% | 16% | 13% | 23% | 18% | 15% | 7% | 0% |
| H | 10.25 |  |  |  | 1% | 7% | 17% | 30% | 27% | 16% | 0% |
| S | 5.40 | 33% | 18% | 24% | 13% | 9% | 3% | 1% |  |  |  |
| NT | 7.22 | 8% | 9% | 12% | 23% | 27% | 13% | 5% | 1% | 1% | 0% |

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| P (base) | 3H N | 92% ± 1 | 74% ± 2 | | | | | |
| 4H | 4H N | 74% ± 2 | 44% ± 2 | +6.12 ± 0.30 / +1.78 ± 0.33 | 74% / 44% | P(makes) vs trip point (MP/BAM: 50%) | 50.0% | **coin flip (plain and biased disagree)** |

### B, library class a: 26 deals (supply est. 26; 229 views prefiltered of 1045 matching our hand; 0.1 s wall, 0.1 s CPU)

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| P (base) | 3H N | 96% ± 4 | 69% ± 9 | | | | | |
| 4H | 4H N | 69% ± 9 | 50% ± 10 | +5.19 ± 1.45 / +2.92 ± 1.43 | 69% / 50% | P(makes) vs trip point (MP/BAM: 50%) | 50.0% | **coin flip (plain and biased disagree)** |

### B, library class b: 82 deals (supply est. 82; 781 views prefiltered of 3131 matching our hand; 0.1 s wall, 0.1 s CPU)

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| P (base) | 3H N | 84% ± 4 | 67% ± 5 | | | | | |
| 4H | 4H N | 67% ± 5 | 43% ± 5 | +5.21 ± 0.77 / +1.82 ± 0.79 | 67% / 43% | P(makes) vs trip point (MP/BAM: 50%) | 50.0% | **coin flip (plain and biased disagree)** |

### B, library class R: 7 deals (supply est. 7; 89 views prefiltered of 388 matching our hand; 0.1 s wall, 0.1 s CPU)

