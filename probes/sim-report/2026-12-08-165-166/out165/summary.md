# Sim reports: summary

Engine `rbb 0.21.0 (rule language 3) at rusty-bidding-bot 89d76a0 (main) + sim-engine 7432f64`, rules `08a8e03 (PR #165 top-two-suiter-max; old call from 0876938)`, card 21GF-GIB, variant `base`, DD, p none, N asked 500, 2026-12-08.

| pos | real deal | excluded by | variety LHO / partner / RHO (bits; baseline) | candidate | P(makes) plain / biased (A) | ref | verdict A | verdict B (b) | P(makes) B (b) | B deals a / b / R |
|---|---|---|---|---|---|---:|---|---|---|---|
| p165-b4 | fits |  | 5.7 / 6.4 / 5.6 (8.2) | 4S (4S S) vs P | 75 / 46% ± 2 | IMPs +9.3/+1.8 vs 0 | clear right |  |  | - / - / - |
| p165-b4mp | fits |  | 5.7 / 6.4 / 5.7 (8.2) | 4S (4S S) vs P | 75 / 49% ± 2 | MP 88/57% vs 50% | clear right |  |  | - / - / - |
| p165-h-4s-l4 |  |  | 6.3 / 6.8 / 5.9 (8.2) | 5H (5H S) vs P | 48 / 13% ± 2 | IMPs +8.8/-1.1 vs 0 | coin flip (plain and biased disagree) |  |  | - / - / - |
| p165-h-4s |  |  | 5.8 / 6.2 / 5.5 (8.2) | 5H (5H S) vs P | 52 / 17% ± 2 | IMPs +6.1/-1.5 vs 0 | coin flip (plain and biased disagree) |  |  | - / - / - |
| p165-m-4h-l4 |  |  | 5.7 / 6.4 / 5.3 (8.2) | 5C:N (5C N) vs P | 26 / 4% ± 2 | IMPs +6.3/-3.1 vs 0 | coin flip (plain and biased disagree) |  |  | - / - / - |
| p165-m-4h-l4 |  |  | 5.7 / 6.4 / 5.3 (8.2) | 5D:N (5D N) vs P | 34 / 5% ± 2 | IMPs +7.7/-2.4 vs 0 | coin flip (plain and biased disagree) |  |  | - / - / - |
| p165-m-4h |  |  | 5.4 / 6.1 / 5.5 (8.2) | 5C:N (5C N) vs P | 36 / 8% ± 2 | IMPs +5.0/-2.5 vs 0 | coin flip (plain and biased disagree) |  |  | - / - / - |
| p165-m-4h |  |  | 5.4 / 6.1 / 5.5 (8.2) | 5D:N (5D N) vs P | 39 / 10% ± 2 | IMPs +5.2/-2.1 vs 0 | coin flip (plain and biased disagree) |  |  | - / - / - |
| p165-m-4s |  |  | 5.7 / 6.4 / 5.5 (8.2) | 5C:N (5C N) vs P | 46 / 15% ± 2 | IMPs +6.3/-2.7 vs 0 | coin flip (plain and biased disagree) |  |  | - / - / - |
| p165-m-4s |  |  | 5.7 / 6.4 / 5.5 (8.2) | 5D:N (5D N) vs P | 48 / 17% ± 2 | IMPs +6.6/-2.2 vs 0 | coin flip (plain and biased disagree) |  |  | - / - / - |
| p165-s5c6 |  |  | 5.7 / 6.2 / 5.5 (8.2) | 4S (4S S) vs P | 83 / 55% ± 2 | IMPs +8.9/+1.9 vs 0 | clear right |  |  | - / - / - |
| p165-s6d5-l4 |  |  | 5.8 / 6.3 / 5.5 (8.2) | 4S (4S S) vs P | 56 / 23% ± 2 | IMPs +9.2/+1.3 vs 0 | clear right |  |  | - / - / - |
| p165-s6d5 |  |  | 5.7 / 6.2 / 5.6 (8.2) | 4S (4S S) vs P | 79 / 54% ± 2 | IMPs +9.1/+3.4 vs 0 | clear right |  |  | - / - / - |

## A (dealt and solved) against B (library, no solve)

P(makes) of each non-baseline candidate (ours unless marked), plain / biased; B per class with its deal count; `=` the verdict agrees with A's, `≠` it differs; `-` under 20 deals. Times: A is the sim's deal + solve (ms, at the threads shown, decision candidates only); B is the class lookup on this Mac's numpy scan (prefilter over the whole index plus the exact dealer3 pass; wall / CPU s), no solve.

| pos | candidate | A: P(makes) | A verdict | B a | B b | B R | A ms deal / solve (thr) | B a / b / R wall s (CPU s) |
|---|---|---|---|---|---|---|---|---|
| p165-b4 | 4S | 75 / 46% | clear right | - (0) | - (0) | - (0) | 31 / 231 (6) | - / - / - (- / - / -) |
| p165-b4mp | 4S | 75 / 49% | clear right | - (0) | - (0) | - (0) | 32 / 216 (6) | - / - / - (- / - / -) |
| p165-h-4s-l4 | 5H | 48 / 13% | coin flip | - (0) | - (0) | - (0) | 23 / 205 (6) | - / - / - (- / - / -) |
| p165-h-4s | 5H | 52 / 17% | coin flip | - (0) | - (0) | - (0) | 31 / 201 (6) | - / - / - (- / - / -) |
| p165-m-4h-l4 | 5C:N | 26 / 4% | coin flip | - (0) | - (0) | - (0) | 33 / 391 (6) | - / - / - (- / - / -) |
| p165-m-4h-l4 | 5D:N | 34 / 5% | coin flip | - (0) | - (0) | - (0) | 33 / 391 (6) | - / - / - (- / - / -) |
| p165-m-4h | 5C:N | 36 / 8% | coin flip | - (0) | - (0) | - (0) | 34 / 348 (6) | - / - / - (- / - / -) |
| p165-m-4h | 5D:N | 39 / 10% | coin flip | - (0) | - (0) | - (0) | 34 / 348 (6) | - / - / - (- / - / -) |
| p165-m-4s | 5C:N | 46 / 15% | coin flip | - (0) | - (0) | - (0) | 32 / 342 (6) | - / - / - (- / - / -) |
| p165-m-4s | 5D:N | 48 / 17% | coin flip | - (0) | - (0) | - (0) | 32 / 342 (6) | - / - / - (- / - / -) |
| p165-s5c6 | 4S | 83 / 55% | clear right | - (0) | - (0) | - (0) | 26 / 239 (6) | - / - / - (- / - / -) |
| p165-s6d5-l4 | 4S | 56 / 23% | clear right | - (0) | - (0) | - (0) | 28 / 258 (6) | - / - / - (- / - / -) |
| p165-s6d5 | 4S | 79 / 54% | clear right | - (0) | - (0) | - (0) | 30 / 164 (6) | - / - / - (- / - / -) |
