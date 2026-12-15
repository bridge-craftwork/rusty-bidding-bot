# Big hand stopped by a fallback call

Positions put to the engine: {'brill': 1799}; flagged: random 0, brill 160. Margin 3, fallback priority <= -10, last chance under 0.15.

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

## brill: severity split

| group | flags | share | mean cost | total cost | cost>0 |
|---|---:|---:|---:|---:|---:|
| big + last chance | 90 | 56% | 3.09 | 278 | 36% |
| big, partner still to speak | 5 | 3% | 2.30 | 12 | 40% |
|   only Pass a candidate | 14 | 9% | 4.25 | 60 | 36% |
|   kind over-max | 1 | 1% | 15.00 | 15 | 100% |
|   kind 6-5 | 7 | 4% | 7.14 | 50 | 71% |
|   kind extras | 91 | 57% | 2.98 | 271 | 35% |
| top of range only + last chance | 56 | 35% | 3.23 | 181 | 34% |
| top of range only, partner to speak | 9 | 6% | 4.78 | 43 | 44% |

## brill: top groups by total DD cost

| rule | auction | n | last% | cost | cost/n | example (board seat hand -> call; contract, par) |
|---|---|---:|---:|---:|---:|---|
| competitive/advances.bid:675 | 2a X P 5b P _ | 2 | 100% | 28 | 14.00 | 2 S AJT.QT62.AK.AQ96 -> Pass (No further bid); 5♦ N, par NS 7N= |
| base/preempts.bid:501 | 3a P _ | 2 | 100% | 22 | 11.00 | 1 S A4.QJT6.AQ52.Q76 -> Pass (No game: no fit, or not enough); 3♣ N, par NS 6C= |
| competitive/advances.bid:675 | 2a X 3a P P _ | 3 | 100% | 18 | 6.00 | 4 S KJ.AK65.AQJ952.J -> Pass (No further bid); 3♠ E, par EW 7SX-5 |
| base/base.bid:183 | 1a 3b 4b P 4a P _ | 1 | 100% | 17 | 17.00 | 5 S K63.K7652.A2.AK7 -> Pass (No further bid); 4♠ N, par NS 7N= |
| base/rebids.bid:1570 | 1a 2b P 3b _ | 2 | 100% | 15 | 7.50 | 7 S Q.AKQ82.32.KQT76 -> Pass (No further bid); 3♠ W, par EW 4SX-1 |
| competitive/after-interference.bid:1040 | 3a P 4a P P 4N _ | 1 | 100% | 15 | 15.00 | 1 S AKJT76.AKJ8.Q4.3 -> Pass (No further bid); 5♦X W, par NS 7H=; N 7S= |
| competitive/vs-preempts.bid:645 | 3a 3b _ | 1 | 100% | 15 | 15.00 | 5 S AKQJ9872..AQJ7.9 -> Pass (No further bid); 3♥ E, par EW 7HX-6 |
| competitive/advances.bid:675 | 2a P P X P 3b P 3c P 4c P _ | 1 | 100% | 14 | 14.00 | 8 S AK7653.AJ9.AKT.T -> Pass (No further bid); 4♠ S, par NS 7H= |
| competitive/advances.bid:684 | 1a P 4a _ | 1 | 100% | 14 | 14.00 | 4 S AK652.A.KQ7532.5 -> Pass (No further bid); 4♥ W, par EW 7CX-5; EW 7HX-5 |
| base/rebids.bid:919 | 1a X P 3b P _ | 1 | 100% | 13 | 13.00 | 4 S .KQT542.K4.AKQ52 -> Pass (No further bid); 3♠ N, par NS 4H+1 |
| competitive/advances.bid:675 | 2a 3b P 3N P _ | 2 | 100% | 11 | 5.50 | 2 S J7.AK.AJT5.K9532 -> Pass (No further bid); 3NT N, par NS 1N=; NS 2D= |
| base/base.bid:183 | 1a P 3N P _ | 1 | 100% | 11 | 11.00 | 3 S KQ82.A97.8.AKQT9 -> Pass (No further bid); 3NT N, par NS 6N= |
| competitive/advances.bid:675 | 2a 4N P 5b P _ | 1 | 100% | 10 | 10.00 | 2 S 6..AKQ964.Q87532 -> Pass (No further bid); 5♣ N, par EW 7SX-5 |
| competitive/advances.bid:675 | 1a 1b P 2c P 2b P 3b P _ | 1 | 100% | 10 | 10.00 | 2 S AKQJ82.A94..QT87 -> Pass (No further bid); 3♠ S, par NS 3N+1 |
| competitive/advances.bid:675 | 1a 1b 2c P 3N _ | 1 | 100% | 7 | 7.00 | 6 S 97.AQJ8543.A4.A8 -> Pass (No further bid); 3NT E, par NS 5HX-2 |
| competitive/advances.bid:675 | 4a _ | 1 | 100% | 6 | 6.50 | 5 S AKJ.AK.J72.KJ743 -> Pass (No further bid); 4♥ N, par NS 6N= |
| competitive/advances.bid:675 | 4a X P 4b P _ | 1 | 100% | 6 | 6.50 | 5 S AKJ.AK.J72.KJ743 -> Pass (No further bid); 4♥ N, par NS 6N= |
| competitive/advances.bid:422 | 1a 1b 2a P P _ | 1 | 100% | 6 | 6.00 | 4 S KQ953.Q9.AKJ42.8 -> 2D (Competes: a second suit, diamo); 2♣ E, par NS 2H+1; NS 2S+1 |
| base/rebids.bid:919 | 1a P 1N P 2b P 2a P _ | 1 | 100% | 6 | 6.00 | 3 S AQ752.AK.J654.Q8 -> Pass (No further bid); 2♠ S, par NS 4S= |
| base/responder-rebids.bid:937 | 1a P 1b 2a P P _ | 1 | 100% | 6 | 6.00 | 1 S AK7.A76.QT654.Q6 -> Pass (No further bid); 2♣ W, par NS 3S= |
(example: the group's costliest board; cost is the caller's side's contract errors in IMPs against par, an undoubled overbid taken as doubled, shared among that side's flags on the board)

## brill: by rule

| rule | n | last% | cost | cost/n |
|---|---:|---:|---:|---:|
| base/base.bid:183 | 43 | 86% | 181 | 4.21 |
| competitive/advances.bid:675 | 39 | 97% | 140 | 3.60 |
| base/rebids.bid:919 | 10 | 90% | 40 | 4.00 |
| base/preempts.bid:501 | 2 | 100% | 22 | 11.00 |
| competitive/advances.bid:684 | 9 | 89% | 20 | 2.17 |
| competitive/after-interference.bid:1040 | 8 | 100% | 19 | 2.38 |
| base/rebids.bid:1570 | 11 | 91% | 18 | 1.59 |
| base/rebids.bid:916 | 4 | 100% | 16 | 4.00 |
| competitive/vs-preempts.bid:645 | 1 | 100% | 15 | 15.00 |
| base/rebids.bid:1093 | 1 | 0% | 10 | 10.00 |
| competitive/after-interference.bid:1034 | 8 | 100% | 8 | 1.06 |
| competitive/advances.bid:422 | 1 | 100% | 6 | 6.00 |
| base/responder-rebids.bid:937 | 1 | 100% | 6 | 6.00 |
| competitive/total-tricks.bid:116 | 1 | 0% | 6 | 6.00 |
| competitive/two-suited-overcalls.bid:797 | 1 | 100% | 4 | 4.00 |
| competitive/overcalls.bid:319 | 1 | 100% | 3 | 3.00 |
| competitive/vs-preempts.bid:150 | 2 | 100% | 0 | 0.00 |
| competitive/two-suited-overcalls.bid:992 | 1 | 100% | 0 | 0.00 |
| base/rebids.bid:1568 | 7 | 100% | 0 | 0.00 |
| competitive/overcalls.bid:517 | 1 | 100% | 0 | 0.00 |

