# Sim report: mp4

Seat **S** holds `AK652.A.KQ7532.5`; auction `1H Pass 4H` (dealer W, vul All, MP).
Note: Brill 2026-12-07 strongest-hand board
Actual contract at the table: 4♥ W; field: {'4♥ W': 7, '4♠ S': 18, '6♠ N': 1, '4♠ N': 1, '5♦ S': 2}.

Stamp: engine `rbb 0.21.0 (rule language 3)`, rules `98b6228`, card 21GF-GIB, variant `base`, referee DD, p none, **N = 500** (asked 500), seed 2590361454940383420, acceptance 0.540%; sim ms: deal 37, solve 246, total 284 (6 threads); 2026-12-08.

## 1. The real deal as a test case
Pre-dealt into the sim's script: **emitted**.

Real deal at DD: 4H W 8 tricks (fails); 4S S 12 tricks (makes); par EW 7CX-5; EW 7HX-5.

## 2. The hidden seats

HCP, `points`, `controls`, `losers` are the engine's definitions (eval.rs terms), recomputed on the samples. Variety: entropy in bits of (shape S-H-D-C × HCP band of 3); an unconditioned hand has the baseline. `real` gives the real hand's value and mid-rank percentile in the sample.

| seat | variety (bits / baseline) | HCP mean ± sd [5-95%] | real | points [5-95%] | controls | losers | S / H / D / C mean [5-95%] | top shapes | real shape freq |
|---|---|---|---|---|---|---|---|---|---|
| N partner | 6.40 / 8.17 | 5.3 ± 1.9 [2-8] | 6 (63th) | 7.2 [4-11] real 8 | 1.0 [0-2] real 2 | 8.6 [7-10] real 10 | 3.6 [2-5] r5 / 1.6 [1-2] r2 / 2.9 [1-5] r3 / 5.0 [3-7] r3 | 3-2-3-5 9%, 4-2-3-4 7%, 3-2-2-6 7%, 4-2-2-5 6% | 5-2-3-3 4% |
| E RHO | 5.69 / 8.17 | 6.7 ± 1.3 [5-9] | 7 (61th) | 8.5 [6-11] real 9 | 1.4 [0-3] real 2 | 8.1 [7-10] real 8 | 2.4 [1-4] r2 / 5.2 [5-6] r5 / 2.0 [0-4] r2 / 3.4 [2-5] r4 | 3-5-2-3 12%, 2-5-2-4 12%, 3-5-1-4 8%, 2-5-3-3 8% | 2-5-2-4 12% |
| W LHO | 5.68 / 8.17 | 12.1 ± 1.6 [10-15] | 11 (29th) | 13.8 [12-17] real 13 | 3.6 [2-5] real 2 | 6.5 [5-8] real 7 | 2.0 [1-4] r1 / 5.2 [5-6] r5 / 2.1 [1-4] r2 / 3.6 [2-5] r5 | 2-5-2-4 13%, 2-5-3-3 10%, 2-5-1-5 9%, 1-5-2-5 9% | 1-5-2-5 9% |

## 3. Double dummy (A: dealt and solved)

Tricks for declarer S (share of deals):

| strain | mean | <=4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| C | 6.20 | 29% | 11% | 14% | 15% | 13% | 11% | 5% | 2% | 0% | 0% |
| D | 10.39 |  | 0% | 0% | 0% | 4% | 14% | 33% | 33% | 15% | 0% |
| H | 3.60 | 78% | 20% | 2% |  |  |  |  |  |  |  |
| S | 10.29 |  |  | 1% | 2% | 3% | 18% | 26% | 36% | 13% | 0% |
| NT | 6.64 | 7% | 9% | 42% | 16% | 13% | 9% | 2% | 2% | 1% | 0% |

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| P (base) | 4H W | 39% ± 2 (theirs) | 10% ± 1 (theirs) | | | | | |
| 4S | 4S S | 75% ± 2 | 49% ± 2 | +9.53 ± 0.29 / +1.94 ± 0.40 | 88% / 57% | MP against the baseline vs 50% | 50.0% | **clear right** |

### B, library class a: 3 deals (supply est. 3; 4 views prefiltered of 809 matching our hand; 0.1 s wall, 0.1 s CPU)


### B, library class b: 17 deals (supply est. 17; 21 views prefiltered of 2347 matching our hand; 0.1 s wall, 0.1 s CPU)


### B, library class R: 3 deals (supply est. 3; 4 views prefiltered of 159 matching our hand; 0.1 s wall, 0.1 s CPU)

