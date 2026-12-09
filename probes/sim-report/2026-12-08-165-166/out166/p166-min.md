# Sim report: p166-min

Seat **S** holds `32.4.AQJ75.KQ852`; auction `1D X 1H 1S` (dealer S, vul None, IMP).
Note: minimum 12 HCP, 2-1-5-5

Stamp: engine `rbb 0.21.0 (rule language 3) at rusty-bidding-bot 89d76a0 (main) + sim-engine 7432f64`, rules `16ac491 (PR #166 top-doubler-opener55; old call from 0876938)`, card 21GF-GIB, variant `base`, referee DD, p none, **N = 500** (asked 500), seed 18441467671353359269, acceptance 0.573%; sim ms: deal 25, solve 1431, total 1457 (6 threads); 2026-12-08.

## 1. The real deal as a test case
No real deal given.

## 2. The hidden seats

HCP, `points`, `controls`, `losers` are the engine's definitions (eval.rs terms), recomputed on the samples. Variety: entropy in bits of (shape S-H-D-C × HCP band of 3); an unconditioned hand has the baseline. `real` gives the real hand's value and mid-rank percentile in the sample.

| seat | variety (bits / baseline) | HCP mean ± sd [5-95%] | real | points [5-95%] | controls | losers | S / H / D / C mean [5-95%] | top shapes | real shape freq |
|---|---|---|---|---|---|---|---|---|---|
| N partner | 6.14 / 8.17 | 7.2 ± 1.6 [5-10] |  | 8.8 [6-12] | 2.0 [1-3] | 8.3 [7-10] | 2.8 [1-4] / 4.9 [4-6] / 3.2 [1-5] / 2.1 [1-4] | 3-5-3-2 10%, 3-4-4-2 6%, 3-4-3-3 6%, 2-5-4-2 5% |   |
| E RHO | 6.03 / 8.17 | 7.4 ± 1.5 [5-10] |  | 8.7 [6-11] | 2.2 [1-4] | 8.2 [7-10] | 4.6 [4-6] / 3.4 [2-5] / 3.0 [1-5] / 1.9 [0-4] | 4-4-3-2 10%, 5-3-3-2 8%, 4-3-4-2 7%, 4-3-3-3 7% |   |
| W LHO | 3.75 / 8.17 | 13.3 ± 1.6 [11-16] |  | 13.9 [12-17] | 4.8 [3-6] | 7.0 [6-8] | 3.6 [3-4] / 3.7 [3-4] / 1.7 [1-2] / 4.0 [3-5] | 4-4-2-3 28%, 3-4-2-4 20%, 4-3-2-4 15%, 3-3-2-5 13% |   |

## 3. Double dummy (A: dealt and solved)

Tricks for declarer S (share of deals):

| strain | mean | <=4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| C | 7.33 | 4% | 11% | 19% | 19% | 21% | 19% | 8% | 0% |  |  |
| D | 8.26 | 0% | 2% | 8% | 17% | 26% | 28% | 15% | 3% | 0% |  |
| H | 5.42 | 30% | 22% | 24% | 13% | 7% | 2% | 1% | 0% |  |  |
| S | 3.95 | 69% | 19% | 8% | 3% | 1% |  |  |  |  |  |
| NT | 5.55 | 21% | 21% | 37% | 13% | 6% | 1% |  |  |  |  |

| candidate | contract | P(makes) plain | biased | IMPs vs base plain / biased | MP vs base plain / biased | test | ref | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|
| P (base) | 1S E | 91% ± 1 (theirs) | 80% ± 2 (theirs) | | | | | |
| 2C | 2C S | 48% ± 2 | 27% ± 2 | +3.07 ± 0.13 / +0.43 ± 0.15 | 84% / 53% | IMPs against the baseline vs 0 | 0 | **clear right** |
