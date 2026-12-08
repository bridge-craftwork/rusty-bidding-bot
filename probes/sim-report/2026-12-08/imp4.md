# Sim report: imp4

Seat **S** holds `72.AK5.AQ9.AKJ82`; auction `Pass Pass 2S X 3S Pass Pass` (dealer W, vul All, IMP).
Note: Brill 2026-12-07 strongest-hand board
Actual contract at the table: 3♠ E; field: {'5♦ N': 3, '4♦ N': 15, '5♣ S': 7, '3♠ E': 5}.

Stamp: engine `rbb 0.21.0 (rule language 3)`, rules `98b6228`, card 21GF-GIB, variant `base`, referee DD, p none, **N = 500** (asked 500), seed 3791086499157943940, acceptance 1.474%; sim ms: deal 41, solve 559, total 601 (6 threads); 2026-12-08.

## 1. The real deal as a test case
Pre-dealt into the sim's script: **NOT emitted**.
- E (RHO) fails: `hcp(east) <= 9`; `((spades(east) >= 5) && (spades(east) <= 6) && (hcp(east) >= 4 && hcp(east) <= 9) && (clubs(east) >= 1 && clubs(east) <= 4) && (diamonds(east) >= 1 && diamonds(east) <= 4) && (hearts(east) >= 1 && hearts(east) <= 4))`; `!((((((spades(east) + 4) + 0) - 0) >= 10) && (hcp(east) >= 5) && ((hcp(east) + 5) <= 24)))`
  - excluded at call 3 `2S` by E (rules/base/preempts.bid:224: Weak two: five or six spades, 4-9): range:hcp_hi 9/10; `S>=5, S<=6, hcp=4..9, C=1..4, D=1..4, H=1..4`
  - excluded at call 7 `Pass` by E (rules/base/rebids.bid:827: No further bid): `!(S+4+0-0>=10, hcp>=5, hcp+5<=24)`

Real deal at DD: 3S E 7 tricks (fails); 3Sx E 7 tricks (fails); 4D S 11 tricks (makes); par NS 5C=; NS 5D=.

## 2. The hidden seats

HCP, `points`, `controls`, `losers` are the engine's definitions (eval.rs terms), recomputed on the samples. Variety: entropy in bits of (shape S-H-D-C × HCP band of 3); an unconditioned hand has the baseline. `real` gives the real hand's value and mid-rank percentile in the sample.

| seat | variety (bits / baseline) | HCP mean ± sd [5-95%] | real | points [5-95%] | controls | losers | S / H / D / C mean [5-95%] | top shapes | real shape freq |
|---|---|---|---|---|---|---|---|---|---|
| N partner | 5.43 / 8.17 | 4.7 ± 2.0 [1-8] | 4 (38th) | 6.0 [3-9] real 6 | 0.7 [0-2] real 0 | 9.2 [8-11] real 8 | 2.0 [2-2] r1 / 4.0 [2-5] r2 / 3.9 [2-5] r6 / 3.1 [2-5] r4 | 2-4-4-3 15%, 2-5-4-2 12%, 2-5-3-3 11%, 2-4-3-4 9% | 1-2-6-4 0% |
| E RHO | 4.81 / 8.17 | 6.6 ± 1.6 [4-9] | 10 (100th, outside 90%) | 8.1 [6-10] real 13 | 1.5 [0-3] real 3 | 8.5 [7-10] real 7 | 5.0 [5-5] r6 / 2.8 [1-4] r3 / 2.8 [1-4] r2 / 2.4 [1-4] r2 | 5-3-3-2 15%, 5-2-3-3 13%, 5-3-2-3 12%, 5-4-2-2 12% | 6-3-2-2 0% |
| W LHO | 5.34 / 8.17 | 7.7 ± 1.8 [5-10] | 5 (7th) | 8.4 [6-11] real 6 | 1.8 [0-3] real 1 | 8.5 [7-10] real 9 | 4.0 [4-4] r4 / 3.2 [1-5] r5 / 3.4 [2-5] r2 / 2.5 [1-4] r2 | 4-3-4-2 13%, 4-3-3-3 13%, 4-4-3-2 11%, 4-2-4-3 10% | 4-5-2-2 4% |

## 3. Double dummy (A: dealt and solved)

Tricks for declarer S (share of deals):

| strain | mean | <=4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| C | 9.98 |  |  |  | 3% | 10% | 17% | 35% | 30% | 4% | 1% |
| D | 8.86 | 2% | 5% | 9% | 8% | 15% | 16% | 20% | 20% | 4% | 1% |
| H | 8.95 | 2% | 5% | 7% | 12% | 9% | 18% | 22% | 21% | 4% | 0% |
| S | 5.72 | 14% | 28% | 35% | 18% | 5% | 0% |  |  |  |  |
| NT | 8.25 |  | 1% | 3% | 9% | 69% | 6% | 3% | 4% | 4% | 1% |

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| P (base) | 3S E | 11% ± 1 (theirs) | 1% ± 0 (theirs) | | | | | |
| X | 3Sx E | 11% ± 1 (theirs) | 1% ± 0 (theirs) | +5.28 ± 0.29 / +9.42 ± 0.17 | 89% / 99% | IMPs against the baseline vs 0 | 0 | **clear right** |
| 4D | 4D S | 45% ± 2 | 25% ± 2 | -5.86 ± 0.18 / -9.65 ± 0.12 | 8% / 1% | IMPs against the baseline vs 0 | 0 | **clear wrong** |

### B, library class a: 36 deals (supply est. 36; 47 views prefiltered of 2164 matching our hand; 0.1 s wall, 0.1 s CPU)

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| P (base) | 3S E | 17% ± 6 (theirs) | 3% ± 3 (theirs) | | | | | |
| X | 3Sx E | 17% ± 6 (theirs) | 3% ± 3 (theirs) | +3.89 ± 1.25 / +8.61 ± 0.78 | 83% / 97% | IMPs against the baseline vs 0 | 0 | **clear right** |
| 4D | 4D S | 33% ± 8 | 8% ± 5 | -6.25 ± 0.63 / -10.42 ± 0.36 | 8% / 0% | IMPs against the baseline vs 0 | 0 | **clear wrong** |

### B, library class b: 99 deals (supply est. 99; 137 views prefiltered of 6936 matching our hand; 0.1 s wall, 0.1 s CPU)

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| P (base) | 3S E | 16% ± 4 (theirs) | 2% ± 1 (theirs) | | | | | |
| X | 3Sx E | 16% ± 4 (theirs) | 2% ± 1 (theirs) | +4.14 ± 0.75 / +8.81 ± 0.44 | 84% / 98% | IMPs against the baseline vs 0 | 0 | **clear right** |
| 4D | 4D S | 33% ± 5 | 17% ± 4 | -6.16 ± 0.38 / -10.01 ± 0.25 | 8% / 0% | IMPs against the baseline vs 0 | 0 | **clear wrong** |

### B, library class R: 0 deals (supply est. 0; 1 views prefiltered of 153 matching our hand; 0.1 s wall, 0.1 s CPU)

