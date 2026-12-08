# Big hand stopped by a fallback call

Positions put to the engine: {'random': 110061}; flagged: random 22993, brill 0. Margin 3, fallback priority <= -10, last chance under 0.15.

## Last-chance cells (100k, every call): how often our side calls again

| cell | calls | again |
|---|---:|---:|
| pass|p=none|L0|none|open | 75924 | 59.9% |
| bid|p=none|L1|us|open | 71920 | 83.1% |
| pass|p=pass|L1|them|open | 65492 | 5.4% |
| pass|p=pass|L2|them|open | 65219 | 2.5% |
| bid|p=unlimited|L2|us|open | 60371 | 70.0% |
| pass|p=pass|L3|them|open | 49974 | 1.6% |
| bid|p=unlimited|L1|us|open | 44937 | 83.4% |
| bid|p=unlimited|L3|us|open | 44610 | 44.2% |
| pass|p=pass|L4|them|open | 38949 | 1.7% |
| bid|p=unlimited|L4|us|open | 35204 | 34.6% |
| pass|p=pass|L3|them|ends | 34529 | 0.0% |
| bid|p=pass|L1|us|open | 31755 | 72.9% |
| pass|p=pass|L4|them|ends | 29138 | 0.0% |
| pass|p=none|L1|them|open | 28234 | 24.7% |
| pass|p=unlimited|L3|us|open | 23756 | 0.3% |
| pass|p=unlimited|L4|us|open | 21985 | 0.2% |
| pass|p=pass|L2|them|ends | 21320 | 0.0% |
| bid|p=limited|L3|us|open | 14689 | 30.5% |
| bid|p=pass|L2|us|open | 14633 | 40.2% |
| bid|p=limited|L2|us|open | 14476 | 77.8% |
| pass|p=unlimited|L2|us|open | 14431 | 4.6% |
| pass|p=limited|L3|us|open | 13520 | 1.0% |
| pass|p=unlimited|L1|us|open | 13270 | 17.2% |
| pass|p=limited|L2|us|open | 13211 | 3.6% |
| pass|p=unlimited|L2|them|open | 12921 | 21.8% |
| bid|p=none|L2|us|open | 12858 | 56.4% |
| pass|p=pass|L1|them|ends | 9768 | 0.0% |
| pass|p=limited|L4|us|open | 9104 | 0.1% |
| bid|p=limited|L4|us|open | 8881 | 18.7% |
| pass|p=unlimited|L1|them|open | 8518 | 22.1% |

## random: severity split

| group | flags | share | mean cost | total cost | cost>0 |
|---|---:|---:|---:|---:|---:|
| big + last chance | 11853 | 52% | 3.46 | 40968 | 48% |
| big, partner still to speak | 2190 | 10% | 4.41 | 9648 | 60% |
|   only Pass a candidate | 1489 | 6% | 3.78 | 5629 | 49% |
|   passed partner's force | 288 | 1% | 8.34 | 2401 | 73% |
|   kind over-max | 1220 | 5% | 4.84 | 5902 | 66% |
|   kind 6-5 | 2644 | 11% | 3.98 | 10517 | 51% |
|   kind extras | 11230 | 49% | 3.55 | 39908 | 50% |
| top of range only + last chance | 7853 | 34% | 3.58 | 28122 | 44% |
| top of range only, partner to speak | 1097 | 5% | 4.33 | 4748 | 57% |

## random: top groups by total DD cost

| rule | auction | n | last% | cost | cost/n | example (board seat hand -> call; contract, par) |
|---|---|---:|---:|---:|---:|---|
| base/rebids.bid:919 | 1a P 1N P 2b P 2a P _ | 158 | 100% | 885 | 5.60 | 13846 W 16 HCP 5-3-0-5 -> Pass (No further bid); 2S, par EW 6H= |
| base/rebids.bid:919 | 1a P 1b P 1c P 1N P _ | 109 | 0% | 721 | 6.61 | 48506 W 18 HCP 4-0-5-4 -> Pass (No further bid); 1N, par EW 7D= |
| base/rebids.bid:1570 | 1a P P 2b _ | 174 | 100% | 690 | 3.96 | 88837 N 18 HCP 4-5-0-4 -> Pass (No further bid); 2D, par EW 7DX-6 |
| competitive/advances.bid:236 | 1a P P 2b P _ | 125 | 100% | 648 | 5.19 | 9036 N 14 HCP 4-3-2-4 -> Pass (Not enough to advance); 2C, par NS 7N= |
| base/rebids.bid:1093 | 1a P 1b 1N _ | 113 | 0% | 592 | 5.24 | 7781 S 20 HCP 3-1-3-6 -> Pass (No further bid); 2HX, par EW 7HX-6 |
| base/rebids.bid:1570 | 1a P P 1b _ | 175 | 100% | 560 | 3.20 | 70004 W 20 HCP 2-2-4-5 -> Pass (No further bid); 1S, par EW 6D= |
| competitive/advances.bid:675 | 1a X P 3b P _ | 53 | 100% | 556 | 10.49 | 91138 N 19 HCP 2-3-3-5 -> Pass (No further bid); 3D, par NS 7N= |
| competitive/advances.bid:675 | 2a 3b P 4b P _ | 80 | 100% | 526 | 6.58 | 76930 S 16 HCP 4-1-3-5 -> Pass (No further bid); 4C, par EW 7HX-7 |
| base/rebids.bid:1570 | 1a P P X _ | 333 | 100% | 523 | 1.57 | 45079 S 21 HCP 5-3-1-4 -> Pass (No further bid); 4S, par NS 6N= |
| base/base.bid:183 | 1a P 1b P 1c P 3N P _ | 62 | 100% | 511 | 8.24 | 10858 S 18 HCP 4-2-4-3 -> Pass (No further bid); 3N, par NS 7N= |
| base/responses.bid:499 | 1a P 4b P _ | 94 | 100% | 506 | 5.38 | 4087 W 18 HCP 1-1-8-3 -> Pass (No further bid); 4H, par NS 6SX-4 |
| competitive/overcalls.bid:517 | 1a _ | 315 | 55% | 503 | 1.60 | 76516 E 16 HCP 4-2-3-4 -> Pass (No overcall); 1D, par EW 4H= |
| base/rebids.bid:919 | 1a P 1b P 2c P 2a P _ | 98 | 100% | 482 | 4.92 | 493 W 17 HCP 3-5-1-4 -> Pass (No further bid); 2H, par EW 6H= |
| base/rebids.bid:1570 | 1a 2b P 3b _ | 95 | 100% | 442 | 4.66 | 63557 N 17 HCP 0-2-6-5 -> Pass (No further bid); 3S, par EW 7SX-7 |
| competitive/advances.bid:675 | 1a X 3a P P _ | 72 | 100% | 404 | 5.61 | 55204 S 21 HCP 4-1-3-5 -> Pass (No further bid); 3H, par EW 7HX-7 |
| base/base.bid:183 | 1a P 2b P 3c P 3N P _ | 36 | 100% | 372 | 10.33 | 21939 W 16 HCP 5-1-2-5 -> Pass (No further bid); 3N, par EW 7N= |
| competitive/advances.bid:675 | 2a X 3a P P _ | 79 | 100% | 371 | 4.70 | 17445 S 18 HCP 3-1-2-7 -> Pass (No further bid); 3H, par EW 7HX-6 |
| competitive/advances.bid:684 | 1a 2b P _ | 100 | 100% | 368 | 3.69 | 38938 N 13 HCP 1-4-2-6 -> Pass (No further bid); 2S, par EW 6DX-4 |
| base/rebids.bid:919 | 1a P 1b P 1c P 2c P _ | 53 | 100% | 363 | 6.85 | 10876 S 18 HCP 4-2-2-5 -> Pass (No further bid); 2S, par NS 6S= |
| competitive/vs-preempts.bid:598 | 2a 3b P _ | 29 | 100% | 362 | 12.48 | 76749 W 19 HCP 3-4-3-3 -> Pass (Nothing to add); 3C, par EW 7N= |
| competitive/two-suited-overcalls.bid:797 | 1a 2N P 3b P _ | 70 | 100% | 358 | 5.12 | 89911 N 14 HCP 1-1-5-6 -> Pass (Minimum: no further bid); 3C, par NS 6C= |
| competitive/advances.bid:361 | 1a 1b P 2c P _ | 49 | 100% | 346 | 7.06 | 74227 W 15 HCP 5-1-3-4 -> Pass (No further bid); 2D, par EW 7N= |
| competitive/advances.bid:684 | 1a _ | 172 | 57% | 326 | 1.89 | 85376 E 16 HCP 3-1-4-5 -> Pass (No further bid); 3N, par EW 3D= |
| competitive/advances.bid:675 | 2a X P 2N P 3b P 3c P _ | 39 | 100% | 293 | 7.51 | 50483 E 20 HCP 1-4-5-3 -> Pass (No further bid); 3D, par EW 6D= |
| competitive/vs-preempts.bid:150 | 2a _ | 104 | 55% | 288 | 2.77 | 82791 N 18 HCP 3-2-4-4 -> Pass (No overcall); 2D, par NS 6C= |
(example: the group's costliest board; cost is the caller's side's contract errors in IMPs against par, an undoubled overbid taken as doubled, shared among that side's flags on the board)

## random: by rule

| rule | n | last% | cost | cost/n |
|---|---:|---:|---:|---:|
| base/base.bid:183 | 5920 | 88% | 30960 | 5.23 |
| competitive/advances.bid:675 | 5910 | 95% | 18389 | 3.11 |
| base/rebids.bid:919 | 1078 | 82% | 5305 | 4.92 |
| base/rebids.bid:1570 | 1465 | 100% | 3769 | 2.57 |
| competitive/after-interference.bid:1040 | 1351 | 99% | 3572 | 2.64 |
| competitive/advances.bid:684 | 979 | 87% | 2014 | 2.06 |
| base/rebids.bid:916 | 463 | 84% | 1555 | 3.36 |
| competitive/after-interference.bid:1034 | 1176 | 99% | 1471 | 1.25 |
| base/rebids.bid:1568 | 611 | 100% | 1129 | 1.85 |
| base/rebids.bid:1093 | 243 | 4% | 1036 | 4.26 |
| base/rebids.bid:946 | 85 | 95% | 820 | 9.65 |
| competitive/advances.bid:236 | 148 | 89% | 778 | 5.25 |
| competitive/total-tricks.bid:116 | 199 | 0% | 693 | 3.48 |
| competitive/penalty-doubles.bid:557 | 185 | 29% | 674 | 3.64 |
| competitive/vs-preempts.bid:598 | 52 | 100% | 582 | 11.18 |
| base/responses.bid:499 | 94 | 100% | 506 | 5.38 |
| competitive/overcalls.bid:517 | 315 | 55% | 503 | 1.60 |
| competitive/total-tricks.bid:136 | 81 | 0% | 361 | 4.45 |
| competitive/two-suited-overcalls.bid:797 | 70 | 100% | 358 | 5.12 |
| competitive/advances.bid:361 | 49 | 100% | 346 | 7.06 |
| competitive/after-interference.bid:1048 | 36 | 100% | 301 | 8.36 |
| competitive/vs-preempts.bid:150 | 104 | 55% | 288 | 2.77 |
| competitive/vs-preempts.bid:466 | 46 | 100% | 247 | 5.37 |
| base/rebids.bid:848 | 36 | 100% | 230 | 6.39 |
| competitive/advances.bid:355 | 29 | 0% | 218 | 7.52 |

