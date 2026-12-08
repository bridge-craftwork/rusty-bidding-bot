# Sim report: mp8

Seat **S** holds `AJ2.KQT862.KQ9.3`; auction `Pass 2S X` (dealer W, vul None, MP).
Note: Brill 2026-12-07 strongest-hand board
Actual contract at the table: 3♠ N; field: {'4♠ N': 27, '3♠ N': 2}.

Stamp: engine `rbb 0.21.0 (rule language 3)`, rules `98b6228`, card 21GF-GIB, variant `base`, referee DD, p none, **N = 500** (asked 500), seed 16070434342842457624, acceptance 0.154%; sim ms: deal 58, solve 70, total 129 (6 threads); 2026-12-08.

## 1. The real deal as a test case
Pre-dealt into the sim's script: **NOT emitted**.
- N (partner) fails: `hearts(north) >= 1`; `((spades(north) >= 6 && spades(north) <= 6) && (hcp(north) >= 4 && hcp(north) <= 10) && (clubs(north) >= 1 && clubs(north) <= 4) && (diamonds(north) >= 1 && diamonds(north) <= 4) && (hearts(north) >= 1 && hearts(north) <= 4))`
  - excluded at call 2 `2S` by N (rules/base/preempts.bid:138: Weak two: six spades, 4-10): range:H_lo 1/0; `S=6..6, hcp=4..10, C=1..4, D=1..4, H=1..4`

Real deal at DD: 3S N 10 tricks (makes); 4S N 10 tricks (makes); par NS 4S=.

## 2. The hidden seats

HCP, `points`, `controls`, `losers` are the engine's definitions (eval.rs terms), recomputed on the samples. Variety: entropy in bits of (shape S-H-D-C × HCP band of 3); an unconditioned hand has the baseline. `real` gives the real hand's value and mid-rank percentile in the sample.

| seat | variety (bits / baseline) | HCP mean ± sd [5-95%] | real | points [5-95%] | controls | losers | S / H / D / C mean [5-95%] | top shapes | real shape freq |
|---|---|---|---|---|---|---|---|---|---|
| N partner | 4.53 / 8.17 | 6.5 ± 1.8 [4-10] | 8 (75th) | 8.9 [6-12] real 11 | 1.7 [0-3] real 2 | 7.6 [6-9] real 6 | 6.0 [6-6] r6 / 1.7 [1-3] r0 / 2.4 [1-4] r3 / 2.9 [1-4] r4 | 6-2-2-3 20%, 6-1-3-3 17%, 6-1-2-4 17%, 6-2-3-2 14% | 6-0-3-4 0% |
| E RHO | 4.56 / 8.17 | 13.1 ± 1.7 [11-16] | 14 (72th) | 13.9 [12-17] real 15 | 4.9 [3-7] real 6 | 7.2 [6-8] real 6 | 1.5 [1-2] r0 / 3.3 [3-4] r4 / 3.8 [3-5] r5 / 4.4 [3-5] r4 | 1-3-4-5 20%, 2-3-3-5 18%, 2-3-4-4 13%, 2-4-3-4 9% | 0-4-5-4 0% |
| W LHO | 5.88 / 8.17 | 5.4 ± 2.2 [2-9] | 3 (16th) | 6.7 [3-11] real 3 | 1.4 [0-3] real 0 | 9.0 [7-11] real 10 | 2.5 [2-3] r4 / 2.0 [1-3] r3 / 3.7 [2-5] r2 / 4.8 [3-6] r4 | 2-2-4-5 13%, 3-2-3-5 9%, 3-2-4-4 8%, 3-1-4-5 7% | 4-3-2-4 0% |

## 3. Double dummy (A: dealt and solved)

Tricks for declarer N (share of deals):

| strain | mean | <=4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| C | 4.93 | 37% | 28% | 23% | 10% | 1% | 0% |  |  |  |  |
| D | 5.63 | 28% | 25% | 20% | 15% | 6% | 2% | 2% | 3% |  |  |
| H | 9.44 |  |  | 0% | 4% | 13% | 32% | 34% | 16% | 0% |  |
| S | 9.76 |  |  | 0% | 0% | 10% | 26% | 41% | 23% | 0% |  |
| NT | 6.73 | 2% | 13% | 35% | 30% | 8% | 6% | 5% | 2% |  |  |

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| 3S (base) | 3S N | 90% ± 1 | 64% ± 2 | | | | | |
| 4S | 4S N | 64% ± 2 | 23% ± 2 | +2.35 ± 0.22 / -1.41 ± 0.19 | 64% / 23% | P(makes) vs trip point (MP/BAM: 50%) | 50.0% | **coin flip (plain and biased disagree)** |

### B, library class a: 10 deals (supply est. 10; 12 views prefiltered of 5147 matching our hand; 0.1 s wall, 0.1 s CPU)


### B, library class b: 22 deals (supply est. 22; 33 views prefiltered of 15757 matching our hand; 0.1 s wall, 0.1 s CPU)

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| 3S (base) | 3S N | 86% ± 7 | 64% ± 10 | | | | | |
| 4S | 4S N | 64% ± 10 | 41% ± 10 | +2.41 ± 1.05 / +0.59 ± 1.01 | 64% / 41% | P(makes) vs trip point (MP/BAM: 50%) | 50.0% | **coin flip (plain and biased disagree)** |

### B, library class R: 0 deals (supply est. 0; 1 views prefiltered of 148 matching our hand; 0.1 s wall, 0.1 s CPU)

