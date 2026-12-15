# Sim reports: summary

Engine `rbb 0.21.0 (rule language 3)`, rules `98b6228`, card 21GF-GIB, variant `base`, DD, p none, N asked 500, 2026-12-08.

| pos | real deal | excluded by | variety LHO / partner / RHO (bits; baseline) | candidate | P(makes) plain / biased (A) | ref | verdict A | verdict B (b) | P(makes) B (b) | B deals a / b / R |
|---|---|---|---|---|---|---:|---|---|---|---|
| imp1 | fits |  | 5.7 / 5.3 / 5.0 (8.2) | 2H (2H N) vs P | 96 / 83% ± 2 | IMPs -0.1/-0.6 vs 0 | clear wrong | clear wrong | 95 / 79% | 102 / 266 / 3 |
| imp1 | fits |  | 5.7 / 5.3 / 5.0 (8.2) | 3H (3H N) vs P | 83 / 48% ± 2 | IMPs -0.7/-2.2 vs 0 | clear wrong | clear wrong | 79 / 42% | 102 / 266 / 3 |
| imp4 | excluded | E: 2S (preempts.bid:224) range:hcp_hi 9/10 | 5.3 / 5.4 / 4.8 (8.2) | X (3Sx E) vs P | 11 / 1% ± 1 | IMPs +5.3/+9.4 vs 0 | clear right | clear right | 16 / 2% | 36 / 99 / 0 |
| imp4 | excluded | E: 2S (preempts.bid:224) range:hcp_hi 9/10 | 5.3 / 5.4 / 4.8 (8.2) | 4D (4D S) vs P | 45 / 25% ± 2 | IMPs -5.9/-9.6 vs 0 | clear wrong | clear wrong | 33 / 17% | 36 / 99 / 0 |
| imp7 | fits |  | 7.3 / 1.5 / 7.3 (8.2) | 4S:S (4S S) vs 3S:S | 79 / 27% ± 2 | trip 37.5% | coin flip (plain and biased disagree) | coin flip (plain and biased disagree) | 55 / 8% | 29 / 83 / 35 |
| mp4 | fits |  | 5.7 / 6.4 / 5.7 (8.2) | 4S (4S S) vs P | 75 / 49% ± 2 | MP 88/57% vs 50% | clear right |  |  | 3 / 17 / 3 |
| mp5 | excluded | E: 1C (base.bid:76) hcp>=10, hcp+length_points>=12, hcp<=21, hcp+length_points<= | 6.9 / 6.0 / 5.6 (8.2) | 4H (4H N) vs P | 74 / 44% ± 2 | trip 50.0% | coin flip (plain and biased disagree) | coin flip (plain and biased disagree) | 67 / 43% | 26 / 82 / 7 |
| mp6 | excluded | W: X (takeout-double.bid:65) hcp+length_points>=12, (S>=3, H>=3, C>=3) | (S>=4, H>=4, D<= | 3.4 / 6.0 / 5.9 (8.2) | 2D (2D S) vs P | 84 / 66% ± 2 | MP 87/65% vs 50% | clear right | coin flip (within 2 SE) | 80 / 68% | 17 / 41 / 1 |
| mp6 | excluded | W: X (takeout-double.bid:65) hcp+length_points>=12, (S>=3, H>=3, C>=3) | (S>=4, H>=4, D<= | 3.4 / 6.0 / 5.9 (8.2) | 3C (3C S) vs P | 30 / 15% ± 2 | MP 61/23% vs 50% | coin flip (plain and biased disagree) | coin flip (plain and biased disagree) | 46 / 22% | 17 / 41 / 1 |
| mp8 | excluded | N: 2S (preempts.bid:138) range:H_lo 1/0 | 5.9 / 4.5 / 4.6 (8.2) | 4S (4S N) vs 3S | 64 / 23% ± 2 | trip 50.0% | coin flip (plain and biased disagree) | coin flip (plain and biased disagree) | 64 / 41% | 10 / 22 / 0 |
| ref-1c | fits |  | 7.5 / 5.4 / 7.3 (8.2) | 3NT:N (3NT N) vs 2NT:N | 52 / 24% ± 2 | trip 45.5% | coin flip (plain and biased disagree) | coin flip (plain and biased disagree) | 54 / 25% | 500 / 500 / 104 |
| ref-1nt | fits |  | 7.6 / 4.8 / 7.6 (8.2) | 3NT:N (3NT N) vs 2NT:N | 49 / 15% ± 2 | trip 45.5% | coin flip (plain and biased disagree) | coin flip (plain and biased disagree) | 50 / 20% | 500 / 500 / 140 |

## A (dealt and solved) against B (library, no solve)

P(makes) of each non-baseline candidate (ours unless marked), plain / biased; B per class with its deal count; `=` the verdict agrees with A's, `≠` it differs; `-` under 20 deals. Times: A is the sim's deal + solve (ms, at the threads shown, decision candidates only); B is the class lookup on this Mac's numpy scan (prefilter over the whole index plus the exact dealer3 pass; wall / CPU s), no solve.

| pos | candidate | A: P(makes) | A verdict | B a | B b | B R | A ms deal / solve (thr) | B a / b / R wall s (CPU s) |
|---|---|---|---|---|---|---|---|---|
| imp1 | 2H | 96 / 83% | clear wrong | 96 / 84% n=102 = | 95 / 79% n=266 = | - (3) | 55 / 374 (6) | 0.2 / 0.3 / 0.1 (0.1 / 0.2 / 0.1) |
| imp1 | 3H | 83 / 48% | clear wrong | 84 / 41% n=102 = | 79 / 42% n=266 = | - (3) | 55 / 374 (6) | 0.2 / 0.3 / 0.1 (0.1 / 0.2 / 0.1) |
| imp4 | X | 11 / 1% (theirs) | clear right | 17 / 3% (theirs) n=36 = | 16 / 2% (theirs) n=99 = | - (0) | 41 / 559 (6) | 0.1 / 0.1 / 0.1 (0.1 / 0.1 / 0.1) |
| imp4 | 4D | 45 / 25% | clear wrong | 33 / 8% n=36 = | 33 / 17% n=99 = | - (0) | 41 / 559 (6) | 0.1 / 0.1 / 0.1 (0.1 / 0.1 / 0.1) |
| imp7 | 4S:S | 79 / 27% | coin flip | 59 / 7% n=29 = | 55 / 8% n=83 = | 80 / 14% n=35 = | 50 / 236 (6) | 0.1 / 0.2 / 0.1 (0.1 / 0.2 / 0.1) |
| mp4 | 4S | 75 / 49% | clear right | - (3) | - (17) | - (3) | 37 / 246 (6) | 0.1 / 0.1 / 0.1 (0.1 / 0.1 / 0.1) |
| mp5 | 4H | 74 / 44% | coin flip | 69 / 50% n=26 = | 67 / 43% n=82 = | - (7) | 33 / 127 (6) | 0.1 / 0.1 / 0.1 (0.1 / 0.1 / 0.1) |
| mp6 | 2D | 84 / 66% | clear right | - (17) | 80 / 68% n=41 ≠ coin flip | - (1) | 56 / 1696 (6) | 0.1 / 0.1 / 0.1 (0.1 / 0.1 / 0.1) |
| mp6 | 3C | 30 / 15% | coin flip | - (17) | 46 / 22% n=41 = | - (1) | 56 / 1696 (6) | 0.1 / 0.1 / 0.1 (0.1 / 0.1 / 0.1) |
| mp8 | 4S | 64 / 23% | coin flip | - (10) | 64 / 41% n=22 = | - (0) | 58 / 70 (6) | 0.1 / 0.1 / 0.1 (0.1 / 0.1 / 0.1) |
| ref-1c | 3NT:N | 52 / 24% | coin flip | 57 / 26% n=500 = | 54 / 25% n=500 = | 59 / 26% n=104 = | 18 / 423 (6) | 0.4 / 0.5 / 0.2 (0.3 / 0.5 / 0.1) |
| ref-1nt | 3NT:N | 49 / 15% | coin flip | 47 / 16% n=500 = | 50 / 20% n=500 = | 49 / 16% n=140 = | 13 / 1229 (6) | 0.2 / 0.4 / 0.1 (0.2 / 0.4 / 0.1) |
