# Sim reports: summary

Engine `rbb 0.21.0 (rule language 3) at rusty-bidding-bot 89d76a0 (main) + sim-engine 7432f64`, rules `16ac491 (PR #166 top-doubler-opener55; old call from 0876938)`, card 21GF-GIB, variant `base`, DD, p none, N asked 500, 2026-12-08.

| pos | real deal | excluded by | variety LHO / partner / RHO (bits; baseline) | candidate | P(makes) plain / biased (A) | ref | verdict A | verdict B (b) | P(makes) B (b) | B deals a / b / R |
|---|---|---|---|---|---|---:|---|---|---|---|
| p166-16 |  |  | 3.4 / 6.0 / 6.2 (8.2) | 2C (2C S) vs P | 57 / 31% ± 2 | IMPs +2.0/-2.0 vs 0 | coin flip (plain and biased disagree) |  |  | - / - / - |
| p166-65 |  |  | 3.7 / 6.0 / 6.2 (8.2) | 2C (2C S) vs 2D | 62 / 42% ± 2 | IMPs -1.9/-2.1 vs 0 | clear wrong |  |  | - / - / - |
| p166-b6 | excluded | W: X (takeout-double.bid:100) hcp+length_points>=12, (S>=3, H>=3, C>=3) | (S>=4, H>=4, D<= | 3.4 / 6.0 / 6.0 (8.2) | 2C (2C S) vs P | 49 / 27% ± 2 | IMPs +2.3/-1.1 vs 0 | coin flip (plain and biased disagree) |  |  | - / - / - |
| p166-b6mp | excluded | W: X (takeout-double.bid:100) hcp+length_points>=12, (S>=3, H>=3, C>=3) | (S>=4, H>=4, D<= | 3.4 / 6.0 / 5.9 (8.2) | 2C (2C S) vs P | 50 / 30% ± 2 | MP 78/38% vs 50% | coin flip (plain and biased disagree) |  |  | - / - / - |
| p166-h2 |  |  | 3.7 / 5.9 / 6.2 (8.2) | 2C (2C S) vs P | 45 / 25% ± 2 | IMPs +1.5/-2.1 vs 0 | coin flip (plain and biased disagree) |  |  | - / - / - |
| p166-hd |  |  | 3.8 / 5.2 / 4.5 (8.2) | 2D (2D S) vs P | 72 / 50% ± 2 | IMPs +3.7/+0.7 vs 0 | clear right |  |  | - / - / - |
| p166-hd12 |  |  | 4.0 / 5.2 / 4.5 (8.2) | 2D (2D S) vs P | 51 / 30% ± 2 | IMPs +1.7/-1.8 vs 0 | coin flip (plain and biased disagree) |  |  | - / - / - |
| p166-hd15 |  |  | 3.7 / 5.0 / 4.5 (8.2) | 2D (2D S) vs P | 70 / 46% ± 2 | IMPs +2.9/-1.3 vs 0 | coin flip (plain and biased disagree) |  |  | - / - / - |
| p166-min |  |  | 3.8 / 6.1 / 6.0 (8.2) | 2C (2C S) vs P | 48 / 27% ± 2 | IMPs +3.1/+0.4 vs 0 | clear right |  |  | - / - / - |
| p166-q2s |  |  | 3.5 / 6.1 / 5.9 (8.2) | 2C (2C S) vs P | 39 / 17% ± 2 | IMPs +2.4/-0.8 vs 0 | coin flip (plain and biased disagree) |  |  | - / - / - |

## A (dealt and solved) against B (library, no solve)

P(makes) of each non-baseline candidate (ours unless marked), plain / biased; B per class with its deal count; `=` the verdict agrees with A's, `≠` it differs; `-` under 20 deals. Times: A is the sim's deal + solve (ms, at the threads shown, decision candidates only); B is the class lookup on this Mac's numpy scan (prefilter over the whole index plus the exact dealer3 pass; wall / CPU s), no solve.

| pos | candidate | A: P(makes) | A verdict | B a | B b | B R | A ms deal / solve (thr) | B a / b / R wall s (CPU s) |
|---|---|---|---|---|---|---|---|---|
| p166-16 | 2C | 57 / 31% | coin flip | - (0) | - (0) | - (0) | 41 / 1319 (6) | - / - / - (- / - / -) |
| p166-65 | 2C | 62 / 42% | clear wrong | - (0) | - (0) | - (0) | 22 / 1172 (6) | - / - / - (- / - / -) |
| p166-b6 | 2C | 49 / 27% | coin flip | - (0) | - (0) | - (0) | 49 / 1177 (6) | - / - / - (- / - / -) |
| p166-b6mp | 2C | 50 / 30% | coin flip | - (0) | - (0) | - (0) | 47 / 1135 (6) | - / - / - (- / - / -) |
| p166-h2 | 2C | 45 / 25% | coin flip | - (0) | - (0) | - (0) | 25 / 1671 (6) | - / - / - (- / - / -) |
| p166-hd | 2D | 72 / 50% | clear right | - (0) | - (0) | - (0) | 71 / 717 (6) | - / - / - (- / - / -) |
| p166-hd12 | 2D | 51 / 30% | coin flip | - (0) | - (0) | - (0) | 64 / 1162 (6) | - / - / - (- / - / -) |
| p166-hd15 | 2D | 70 / 46% | coin flip | - (0) | - (0) | - (0) | 109 / 634 (6) | - / - / - (- / - / -) |
| p166-min | 2C | 48 / 27% | clear right | - (0) | - (0) | - (0) | 25 / 1431 (6) | - / - / - (- / - / -) |
| p166-q2s | 2C | 39 / 17% | coin flip | - (0) | - (0) | - (0) | 29 / 1631 (6) | - / - / - (- / - / -) |
