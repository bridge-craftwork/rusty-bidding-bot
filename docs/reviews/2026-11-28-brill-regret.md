# Brill dailies: regret per decision and senseless calls (2026-11-28)

1600 boards (2026-10-08 .. 2026-11-26, 4 events a day), 31227 tables, 77174 South decisions of which 50174 had more than one call at the table's auction. Engine for the rule map: rbb 0.19.0 (rule language 2), card `cards/json/Brill.json`, compiled-in rules. Produced by `probes/tools/brill_regret.py`; rules and engine untouched.

Regenerate with `./cpu-gate.sh python3 probes/tools/brill_regret.py --md
docs/reviews/2026-11-28-brill-regret.md --json OUT.json` (this section is written by hand
and would be lost).

## Findings

- **Senseless calls (field test, same for all).** Rusty makes 2.94 per 100 boards
  (95% CI 2.22-3.88), in the middle of the field, level with BridgeBaron and PowerShark.
  The cleanest robots are BEN 0.81, BBA 1.44, Brill and BBOBen 1.62, Lia 2.50. WBridge5 is
  3.69 overall and 5.88 in the strongest-hand events. BRL is 7.44, RaysBridgeGame 13.5 and
  Pidgin 16.5. Rusty since 2026-11-10 (the current engine line): 2.94, no better than before.
  Rusty's own-meaning test adds 11 more costly calls that the field test missed.
- **Regret per board** (mean IMPs left on the table at counted decisions): Rusty 2.44, the
  highest of the established robots (BBA 2.34, BEN 2.19, Brill 2.03, BRL 1.97); only
  RaysBridgeGame and Pidgin are higher. So Rusty has more ordinary leaks than howlers.
- **Work queue.** The top of the queue is passes. `advances.bid:402` "No further bid" (209
  decisions, +133 IMPs signed against the consensus) is the advancer, and often the
  responder in competitive auctions, passing where the field bids on. Next come the 43
  decisions no rule reads (+117 vs consensus), the `overcalls.bid:381` no-overcall pass,
  `rebids.bid:1233` opener's pass, `base.bid:61` no opening, and `base.bid:156` 3NT
  (+26 vs consensus, where the field went slamming). The opening rows (1C, 1D, 1NT, 1M)
  have large raw regret but near-zero or negative *vs cons*. That is mostly DD noise from
  two-table alternatives; the shrinkage halves it, but read those rows as "no clear signal".
- **Today's engine** bids the played call at 2558 of 2623 Rusty decisions (97.5%), so the
  queue is nearly all still live.

## Method

**The comparison.** N, E and W are Brill robots at every table and South
is the entrant, so all tables of a board share the auction until South's
first differing call, and the robots answer the same auction the same way.
At every South decision the tables with the identical auction so far form
a group; each call made there gets the mean double-dummy result of the
tables that made it: IMPs (the mean over table pairs of the IMPs between
their NS scores at DD) and MP% (each table's MP% at DD against the whole
board). A call is *supported* when at least `--min-support` tables (3) or
`--min-share` of the group (10%, and at least 2 tables) made it.

- **Regret** of the call made: the best supported alternative (best by the
  event's scoring) minus the made call, in IMPs, floored at 0; also
  **vs consensus**, signed: the plurality call minus the made call.
- **Confounder.** After a different call the continuation comes from that
  entrant's own later calls (and the robots' answers to them), so regret
  measures the call together with its follow-ups. By default a table's
  decisions count up to and including the first one where its call leaves
  the group's plurality (after that its groups are its own path and
  small); `--all-decisions` counts every decision.
- **Senseless** (every entrant): at a decision of a group of at least
  `--sl-group` tables (8), the call was rare (made by at most one other
  table, when that is at most `--sl-rare` of the group, 12.5%; or by under
  5% of it), a consensus call exists (plurality, at least 3 tables and
  `--sl-cons` of the group, 40%), and against the consensus tables the
  call cost at
  least `--sl-imps` IMPs (5) at DD in an IMP event, or left the table at
  `--sl-mp`% (25) or worse with the consensus `--sl-mp-gap` points (30)
  better in an MP event.
- **Rusty's own meaning** (Rusty only): `explain-auction --json --deal` on
  the table; flagged when South's call puts its hand outside what our
  engine reads it as (HCP or a suit length newly contradicted), when South
  passes a call our engine reads as forcing (partner's forcing call, or
  below game in a game force), or when no rule reads the call. Counted as
  senseless when it also cost `--sl-own-imps` (3) IMPs against consensus.

**Rusty by rule.** Each Rusty decision is asked of today's engine (`rbb
call --batch`, card `cards/json/Brill.json`: the card the seat service
plays), giving the rule today and whether today's call equals the one
played; the played call's reading comes from `explain-auction`. Regret is
summed by rule (file:line and meaning), today's rule where the call is
unchanged, the played call's reading rule (marked *changed*) where it is
not; with boards, recency weight (1.0 since 2026-11-10, 0.5 for
10-25..11-09, 0.25 before) and the costliest example. The queue ranks by
the weighted regret shrunk by the better call's support, x k/(k+3) for k
tables (`--shrink`): raw regret is a maximum over noisy means, and two
lucky tables against our sixteen are mostly DD noise.

Thresholds: support >= 3 tables or >= 10% (and 2); senseless: group >= 8, made by <= 1 other table (<= 12.5% of the group) or < 5%, consensus >= 3 tables and 40%, cost >= 5.0 IMPs (IMP events) or MP% <= 25.0 with the consensus >= 30.0 points better (MP events); Rusty's own-meaning flags count when they cost >= 3.0 IMPs against consensus.

## Senseless calls by entrant

Entrants with at least 300 boards; per 100 boards played, 95% Wilson interval; *regret/bd* is the mean regret per board over counted decisions (IMPs at DD, MP events on the IMP scale), the same yardstick for everyone.

| entrant | boards | senseless | per 100 | 95% CI | normal | strongest | since 11-10 | regret/bd |
|---|---|---|---|---|---|---|---|---|
| Gareth | 448 | 2 | 0.45 | 0.12-1.61 | 0.45 | 0.45 | 0.45 | 1.88 |
| BEN | 1600 | 13 | 0.81 | 0.48-1.39 | 0.75 | 0.88 | 0.37 | 2.19 |
| Creole | 416 | 4 | 0.96 | 0.37-2.45 | 0.96 | 0.96 | 0.96 | 2.11 |
| Ed_pl | 408 | 5 | 1.23 | 0.52-2.84 | 1.23 | 0.00 | 2.08 | 1.89 |
| BBA | 1600 | 23 | 1.44 | 0.96-2.15 | 1.38 | 1.50 | 1.47 | 2.34 |
| Brill | 1600 | 26 | 1.62 | 1.11-2.37 | 1.75 | 1.50 | 2.57 | 2.03 |
| BBOBen | 1600 | 26 | 1.62 | 1.11-2.37 | 1.25 | 2.00 | 1.47 | 2.11 |
| Henrik Røn | 417 | 7 | 1.68 | 0.82-3.42 | 1.38 | 2.00 | 1.89 | 2.16 |
| Etha | 400 | 9 | 2.25 | 1.19-4.22 | 2.25 | 0.00 | 1.47 | 1.82 |
| Thorvald | 1051 | 24 | 2.28 | 1.54-3.38 | 2.17 | 2.44 | 2.60 | 1.96 |
| Lia | 1600 | 40 | 2.50 | 1.84-3.39 | 2.25 | 2.75 | 2.39 | 2.20 |
| MicroBridge | 1472 | 37 | 2.51 | 1.83-3.45 | 1.49 | 3.53 | 1.65 | 2.38 |
| PowerShark | 1584 | 45 | 2.84 | 2.13-3.78 | 2.39 | 3.29 | 2.57 | 2.25 |
| **Rusty** | 1600 | 47 | 2.94 | 2.22-3.88 | 2.62 | 3.25 | 2.94 | 2.44 |
| BridgeBaron | 1600 | 47 | 2.94 | 2.22-3.88 | 2.62 | 3.25 | 3.49 | 2.27 |
| eamongall | 1205 | 36 | 2.99 | 2.17-4.11 | 3.41 | 2.63 | 2.99 | 2.09 |
| QPlus | 1344 | 44 | 3.27 | 2.45-4.37 | 2.68 | 3.87 | 3.49 | 2.38 |
| WBridge5 | 1600 | 59 | 3.69 | 2.87-4.73 | 1.50 | 5.88 | 4.04 | 2.11 |
| DownTwo | 959 | 36 | 3.75 | 2.72-5.15 | 3.54 | 3.97 | 2.94 | 2.06 |
| RoboBridge | 1596 | 90 | 5.64 | 4.61-6.88 | 5.76 | 5.51 | 5.71 | 2.41 |
| Meadowlark | 1056 | 74 | 7.01 | 5.62-8.71 | 4.92 | 9.09 | 7.54 | 2.43 |
| BRL | 1600 | 119 | 7.44 | 6.25-8.83 | 5.25 | 9.62 | 7.35 | 1.97 |
| Bob Salita | 416 | 31 | 7.45 | 5.30-10.38 | 8.17 | 6.73 | 7.45 | 2.14 |
| RaysBridgeGame | 1248 | 169 | 13.54 | 11.75-15.55 | 8.81 | 18.27 | 14.52 | 3.07 |
| Pidgin | 1216 | 200 | 16.45 | 14.47-18.64 | 13.16 | 19.74 | 12.50 | 2.91 |

The table uses the field test only, the same for every entrant. Rusty's own-meaning test adds 11 more costly calls the field test missed (listed below with the rest). Rusty's own-meaning flags at all decisions, costly or not: {'contradicts': 67, 'no-rule': 56, 'forcing-passed': 16}.

## Rusty's regret by rule (top 30)

Counted decisions only, groups with more than one call. *w* = recency-weighted shrunk regret (each decision's regret x k/(k+3), k the tables that made the better call: a 2-table alternative counts 40%, a 12-table one 80%), the ranking; *IMPs* = raw regret, unweighted; *vs cons* = signed IMPs of the plurality call over ours (negative: ours did better than the crowd). *changed* = today's engine bids something else here, so the row is keyed by the played call's reading rule.

| # | w | IMPs | decisions | w/ regret | vs cons | rule | meaning | today | example |
|---|---|---|---|---|---|---|---|---|---|
| 1 | 133.5 | 384.6 | 209 | 65 | +132.7 | `rules/competitive/advances.bid:402` | No further bid | same | 2026-11-11 IMP b2: 3S Pass 4S 4NT Pass 5C Pass 5D Pass -> Pass (AQ3.873.75.A6543); 5H (8 tables) +15.0 |
| 2 | 59.3 | 191.9 | 43 | 22 | +117.4 | `(no rule)` | No rule applies | same | 2026-11-24 MP-strong b2: Pass 1D Pass 1S Pass 2D Pass 2H Pass -> Pass (J.AJ95.KJ7543.J9); 3H (17 tables) +10.0 |
| 3 | 42.3 | 123.4 | 79 | 30 | +9.6 | `rules/competitive/overcalls.bid:381` | No overcall | same | 2026-11-17 MP b6: 1H -> Pass (9432.92.5.AKQ982); 2C (12 tables) +10.8 |
| 4 | 37.7 | 113.2 | 123 | 31 | +10.1 | `rules/base/base.bid:58` | 3+ clubs | same | 2026-10-30 IMP b4: Pass Pass Pass -> 1C (A9.J5.AKQ6.AQ654); 2NT (12 tables) +10.7 |
| 5 | 31.5 | 100.6 | 120 | 30 | -8.2 | `rules/notrump/one-nt.bid:110` | Notrump opening: 15-17 HCP, balanced | same | 2026-11-11 MP-strong b6: Pass -> 1NT (QJ2.AJT75.AQ.QT9); 1H (4 tables) +9.7 |
| 6 | 30.3 | 67.8 | 30 | 10 | +12.1 | `rules/base/rebids.bid:1233` | No further bid | same | 2026-10-19 IMP b3: 1H Pass Pass X -> Pass (AK85.KT972.83.Q5); 1S (5 tables) +11.0 |
| 7 | 26.7 | 74.9 | 74 | 16 | +11.8 | `rules/base/base.bid:61` | No opening bid | same | 2026-11-19 IMP b3: (South deals) -> Pass (2.QJT98.J43.AT84); 2H (7 tables) +13.0 |
| 8 | 26.6 | 103.3 | 123 | 32 | -6.8 | `rules/base/base.bid:55` | 3+ diamonds | same | 2026-10-18 MP-strong b7: (South deals) -> 1D (A9.QT.AK8732.AK9); 2C (4 tables) +15.2 |
| 9 | 25.0 | 62.2 | 21 | 7 | +26.3 | `rules/base/base.bid:156` | Game in notrump | same | 2026-10-25 MP-strong b7: 2C Pass 2S Pass 3D Pass 3H Pass -> 3NT (6.AKQ9.AKJT72.KQ); 4NT (9 tables) +13.6 |
| 10 | 19.8 | 46.3 | 62 | 12 | +6.9 | `rules/base/base.bid:49` | Major opening: 5+ spades | same | 2026-11-21 MP b7: (South deals) -> 1S (QT953.A42.Q965.K); Pass (11 tables) +8.3 |
| 11 | 19.2 | 52.0 | 69 | 15 | +0.0 | `rules/base/base.bid:52` | Major opening: 5+ hearts | same | 2026-11-21 MP-strong b7: (South deals) -> 1H (AQT3.AT874.JT.A4); 1NT (5 tables) +7.1 |
| 12 | 16.8 | 49.6 | 41 | 10 | -7.6 | `rules/competitive/takeout-double.bid:30` | Takeout: the unbid suits and 12+, or any 18+ | same | 2026-10-26 MP b6: 1H -> X (AK3.54.KJT95.643); Pass (9 tables) +10.0 |
| 13 | 16.3 | 39.4 | 22 | 10 | +3.5 | `rules/competitive/after-interference.bid:525` | No further bid | same | 2026-11-15 MP-strong b5: Pass Pass 1NT 4D Pass Pass -> Pass (AQ72.AK6.KJT4.98); X (6 tables) +8.0 |
| 14 | 13.9 | 35.0 | 4 | 4 | +10.0 | `rules/base/preempts.bid:233` | No game: no fit, or not enough | same | 2026-11-20 IMP-strong b4: Pass 3H Pass -> Pass (KT93.3.KQJ62.AK9); 4H (14 tables) +10.0 |
| 15 | 13.8 | 28.0 | 4 | 4 | +17.0 | `rules/competitive/after-interference.bid:496` | No further bid | same | 2026-11-25 MP-strong b5: Pass Pass 1D 2S X 3S -> Pass (.QT87.AKJ72.KQ42); 4H (24 tables) +10.0 |
| 16 | 13.1 | 32.0 | 27 | 8 | +0.0 | `rules/competitive/after-interference.bid:519` | No further bid | same | 2026-11-25 IMP-strong b8: Pass Pass Pass 1H 1NT X 2H Pass 2S Pass Pass -> Pass (KQ.KQ984.QJT74.Q); 3D (4 tables) +7.0 |
| 17 | 13.0 | 33.2 | 16 | 5 | -3.3 | `rules/competitive/overcalls.bid:272` | No overcall | same | 2026-10-31 MP-strong b4: 1D Pass 1S -> Pass (73.KQT9.K853.AQT); X (7 tables) +8.8 |
| 18 | 12.2 | 18.3 | 3 | 2 | +3.3 | `rules/slam/rkcb-1430.bid:77` | Keycard ask in ♥ | same | 2026-11-22 MP b8: Pass Pass Pass 1D Pass 1H Pass 3S Pass 4H Pass -> 4NT (7.AKQ9.AK53.KQ83); Pass (4 tables) +11.0 |
| 19 | 11.5 | 16.0 | 7 | 2 | +10.0 | `rules/base/rebids.bid:370` | Minimum: no game | same | 2026-11-15 MP-strong b2: Pass 1S Pass 2S Pass -> Pass (KT8632.J93.T.AKQ); 3S (7 tables) +10.0 |
| 20 | 11.0 | 17.5 | 6 | 3 | +17.5 | `rules/base/rebids.bid:716` | No further bid | same | 2026-11-25 IMP-strong b4: Pass 1D 1H 2C Pass 2NT Pass -> Pass (AK8.JT2.8.AKJ865); 3NT (14 tables) +10.0 |
| 21 | 11.0 | 14.0 | 2 | 1 | +14.0 | `rules/competitive/after-interference.bid:374` | Six cards in ♣, 16-18 | same | 2026-11-25 IMP-strong b7: 1C 2H X Pass -> 4C (4.AQ865.K.AQJ532); Pass (11 tables) +14.0 |
| 22 | 11.0 | 16.2 | 3 | 3 | +12.4 | `rules/competitive/balancing.bid:57` | Nothing to reopen with | same | 2026-11-21 IMP-strong b4: 1D Pass Pass -> Pass (KJ763.KQT62.8.AQ); 2D (14 tables) +10.2 |
| 23 | 10.9 | 24.0 | 6 | 4 | +14.0 | `rules/competitive/total-tricks.bid:75` | Competes: to play | same | 2026-11-26 MP b4: Pass 2D 2S -> 4D (QJ5.AKT6.T874.Q3); 3D (17 tables) +5.0 |
| 24 | 10.8 | 24.5 | 13 | 6 | +3.0 | `rules/base/strong-openings.bid:48` | 20-21 HCP, balanced | same | 2026-11-14 IMP b2: Pass -> 2NT (KT96.AT6.AKT3.AK); 2C (7 tables) +9.9 |
| 25 | 10.7 | 16.2 | 8 | 3 | +2.3 | `rules/base/rebids.bid:221` | Balanced, no game | same | 2026-11-26 MP b5: Pass Pass 1H Pass 1NT Pass -> Pass (AQ2.AKJ93.52.952); 2C (7 tables) +7.1 |
| 26 | 10.5 | 21.3 | 20 | 3 | +9.6 | `rules/base/base.bid:85` | No further bid | same | 2026-11-20 IMP-strong b5: 1S 3D 4D Pass 4S Pass -> Pass (K63.K7652.A2.AK7); 4NT (9 tables) +11.6 |
| 27 | 10.3 | 16.5 | 2 | 2 | +6.5 | `rules/base/rebids.bid:733` | Declines | same | 2026-11-25 MP b8: Pass Pass 1D 1NT Pass 2D Pass 2H Pass 2NT 3D -> Pass (AQJ.T9.AJ6.K7432); X (13 tables) +6.5 |
| 28 | 10.3 | 14.4 | 9 | 3 | +12.6 | `rules/competitive/vs-preempts.bid:514` | No further bid | same | 2026-11-25 MP-strong b4: Pass 2S 2NT -> Pass (Q.AKQ52.A62.9852); X (13 tables) +12.0 |
| 29 | 9.7 | 18.9 | 10 | 3 | +0.0 | `rules/competitive/overcalls.bid:79` | Overcall: five clubs, 12-17 total points | same | 2026-11-19 MP-strong b2: 1H -> 2C (A2.QT62.K5.KQ875); Pass (5 tables) +8.0 |
| 30 | 9.5 | 31.3 | 12 | 5 | +0.0 | `rules/base/responses.bid:71` | 4+ spades, 6+ HCP | same | 2026-10-18 IMP-strong b4: Pass 1D Pass -> 1S (AQT97.AT87.A.QJ7); 2S (3 tables) +8.3 |

## Rusty's senseless calls, worst first

- 2026-10-14 IMP-strong b4 Rusty: dealer W, 2D Pass 5D -> **X** with AQJ7.AKQT94..K84; field 5H 6 (+10.0), X* 4 (-10.3), Pass 2 (-7.8), 6H 2 (-1.5); consensus 5H; cost 17.2 IMPs; ended 5♦X W = (DD). Engine: X read as "Takeout: 16+, short in ♦": the hand has 19 HCP, read as 13-17. Today: 5H (Six or more hearts, 16+).
- 2026-10-30 MP-strong b6 Rusty: dealer E, Pass 1S Pass 2H Pass 3S Pass 4D Pass -> **Pass** with KQJT54.9.A.AK986; field 4NT 2 (97%), Pass* 1 (0%), 4H 1 (18%), 4S 1 (53%); consensus 4NT; cost 0% vs +97; ended 4♦ N -3 (DD). Engine: no rule reads Pass; passed 4D below game in a game force.
- 2026-10-19 IMP b7 Rusty: dealer S, 1D Pass 1H 1S -> **Pass** with Q.J2.AKQ94.KQT94; field 3C 11 (+4.6), 2C 6 (-5.1), Pass* 1 (-14.3), 1NT 1 (-5.6); consensus 3C; cost 15.4 IMPs; ended 2♠X E = (DD). Today: 3C (Strong: four or more clubs, 18+, forcing to game).
- 2026-11-24 MP-strong b5 Rusty: dealer N, Pass Pass 2C Pass 2D Pass 3C Pass 4C Pass -> **Pass** with A4.AKJ7.K3.AKQ84; field 5C 1 (10%), 4H 1 (10%), 4NT 1 (100%), Pass* 1 (2%); consensus 4NT; cost 2% vs +98; ended 4♣ S +2 (DD). Engine: no rule reads Pass; passed 4C below game in a game force.
- 2026-10-22 IMP-strong b5 Rusty: dealer N, 1S Pass 2C Pass 3H Pass -> **3NT** with AQ.65.AT53.AK853; field 4NT 6 (+6.5), 6NT 3 (+0.9), 4C 2 (-1.3), 3NT* 1 (-10.1), 4D 1 (-15.1); consensus 4NT; cost 14.8 IMPs; ended 3NT S +4 (DD).
- 2026-11-25 IMP-strong b7 Rusty: dealer S, 1C 2H X Pass -> **4C** with 4.AQ865.K.AQJ532; field Pass 11 (+7.8), 3NT 4 (-7.2), 3C 4 (-3.5), 4C* 2 (-7.2); consensus Pass; cost 14.0 IMPs; ended 4♣ S -1 (DD).
- 2026-10-25 MP-strong b7 Rusty: dealer S, 2C Pass 2S Pass 3D Pass 3H Pass -> **3NT** with 6.AKQ9.AKJT72.KQ; field 4NT 9 (68%), 4H 2 (41%), 4C 1 (6%), 3NT* 1 (18%), 3S 1 (76%); consensus 4NT; cost 18% vs +50; ended 3NT S -1 (DD).
- 2026-10-14 MP b7 Rusty: dealer S, 1NT Pass 2S Pass -> **3C** with A962.AJ3.AK9.987; field 2NT 7 (62%), 3C* 3 (8%), 3NT 2 (62%); consensus 2NT; cost 12% vs +50; ended 6♣ S -1 (DD). Engine: 3C read as "Four or more clubs": the hand has 3 ♣, read as 4-5. Today: 2NT (No four-card minor).
- 2026-10-08 IMP b1 Rusty: dealer N, Pass 1C Pass Pass 1NT Pass -> **4NT** with Q4.QJ9.KQ76.K653; field Pass 6 (-1.1), 3NT 5 (+5.0), 2NT 2 (-1.0), 4NT* 1 (-12.5), 2C 1 (-0.5); consensus Pass; cost 12.0 IMPs; ended 6NTX N -3 (DD). Today: Pass (No game).
- 2026-10-23 IMP b2 Rusty: dealer E, 1NT -> **3H** with 5.QJ87642.J5.JT8; field Pass 16 (+1.7), 2H 2 (-2.2), 3H* 2 (-11.3); consensus Pass; cost 12.0 IMPs; ended 4♥X S -4 (DD).
- 2026-10-26 MP b6 Rusty: dealer E, 1H -> **X** with AK3.54.KJT95.643; field Pass 9 (73%), 2D 5 (26%), X* 2 (5%); consensus Pass; cost 0% vs +73; ended 4NTX N -3 (DD).
- 2026-11-23 MP b5 Rusty: dealer N, Pass Pass 1C Pass 1H Pass 2NT Pass 3S Pass -> **3NT** with T987.AQ.A52.AKQ6; field 4S 15 (64%), 4D 2 (2%), 4C 1 (9%), 3NT* 1 (14%); consensus 4S; cost 14% vs +50; ended 3NT S -1 (DD).
- 2026-10-08 MP b5 Rusty: dealer N, 1D Pass 1S 3H Pass Pass -> **Pass** with A976.A5.A83.K987; field 3NT 10 (65%), X 1 (23%), Pass* 1 (15%); consensus 3NT; cost 15% vs +50; ended 3♥ W -3 (DD). Engine: Pass read as "No further bid": the hand has 15 HCP, read as 6-11. Today: X (Penalty double of their hearts).
- 2026-10-22 MP b6 Rusty: dealer E, Pass 1H Pass 2D 2S -> **3H** with Q85.AJT95.KT8.A2; field 2NT 5 (72%), 3D 4 (20%), 3NT 3 (72%), 3H* 1 (0%), 3S 1 (19%); consensus 2NT; cost 0% vs +72; ended 4♣ N -1 (DD). Engine: 3H read as "Rebids ♥: six or more, minimum": the hand has 5 ♥, read as 6-8.
- 2026-11-13 MP-strong b5 Rusty: dealer N, 1D Pass 1S X 1NT Pass -> **Pass** with KQT972.82.K875.A; field 4S 9 (72%), 3S 3 (25%), 2C 2 (2%), Pass* 1 (10%), 2S 1 (25%); consensus 4S; cost 10% vs +62; ended 1NT N +1 (DD). Engine: no rule reads Pass.
- 2026-11-14 IMP b3 Rusty: dealer S, 1H Pass 1S Pass 2S Pass 3C Pass -> **3D** with A943.K7542.A95.8; field 3S 11 (+1.7), 4S 9 (+1.7), 3D* 1 (-9.9), Pass 1 (-8.7); consensus 3S; cost 11.0 IMPs; ended 6♠ N -2 (DD).
- 2026-10-22 MP-strong b5 Rusty: dealer N, 1C Pass 1H Pass 1S Pass -> **3NT** with Q.AQJ9654.AJ54.5; field 2D 8 (56%), 4H 2 (44%), 3NT* 1 (9%); consensus 2D; cost 9% vs +46; ended 3NT S -1 (DD).
- 2026-11-21 IMP-strong b4 Rusty: dealer W, 1D Pass Pass -> **Pass** with KJ763.KQT62.8.AQ; field 2D 14 (+2.4), X 5 (-7.1), 1S 3 (+1.8), Pass* 1 (-8.5), 2S 1 (+4.9); consensus 2D; cost 10.2 IMPs; ended 1♦ W = (DD).
- 2026-10-11 IMP-strong b2 Rusty: dealer E, Pass 1D Pass 1S Pass 3D Pass 3S Pass -> **Pass** with A.A54.AT9873.AT8; field 3NT 7 (+2.7), Pass* 2 (-7.8); consensus 3NT; cost 10.0 IMPs; ended 3♠ N +1 (DD). Engine: no rule reads Pass; passed partner's 3S ("Five ♠, forcing: choose 3NT or 4♠"), read as forcing. Today: 3NT (No three-card support).
- 2026-10-17 MP-strong b2 Rusty: dealer E, Pass 1D Pass 1H Pass 1S Pass 3D Pass -> **Pass** with 9765.AT.KT764.AK; field 3NT 9 (33%), 5D 2 (77%), 4NT 1 (97%), 4C 1 (97%), 3H 1 (77%), Pass* 1 (0%); consensus 3NT; cost 0% vs +33; ended 3♦ S +3 (DD). Engine: no rule reads Pass.
- 2026-11-18 MP-strong b2 Rusty: dealer E, Pass 1D X 1NT Pass -> **Pass** with K4.AQ7.AKJT42.J7; field 3NT 11 (66%), 3D 6 (35%), 2NT 3 (25%), 2D 1 (14%), Pass* 1 (25%); consensus 3NT; cost 25% vs +41; ended 1NT N +2 (DD). Engine: Pass read as "Minimum": the hand has 18 HCP, read as 10-15; 6 ♦, read as 3-5.
- 2026-11-25 IMP-strong b4 Rusty: dealer W, Pass 1D 1H 2C Pass 2NT Pass -> **Pass** with AK8.JT2.8.AKJ865; field 3NT 14 (+1.1), Pass* 1 (-9.2); consensus 3NT; cost 10.0 IMPs; ended 2NT N +3 (DD).
- 2026-11-25 MP-strong b5 Rusty: dealer N, Pass Pass 1D 2S X 3S -> **Pass** with .QT87.AKJ72.KQ42; field 4H 24 (52%), Pass* 1 (0%); consensus 4H; cost 0% vs +52; ended 4♦ S +2 (DD).
- 2026-10-10 MP b3 Rusty: dealer S, Pass Pass Pass 1H -> **1NT** with T95.2.KJT87.AT98; field Pass 9 (47%), X 2 (48%), 2D 1 (93%), 1NT* 1 (3%), 2NT 1 (93%); consensus Pass; cost 3% vs +43; ended 4♥ E = (DD).
- 2026-10-20 IMP b4 Rusty: dealer W, 1C Pass 2C -> **Pass** with AKQJ85.QT8732.5.; field 3C 11 (+3.5), 2S 3 (-4.3), Pass* 2 (-4.8), X 2 (-10.8), 4S 1 (+7.5), 2H 1 (-4.8), 3S 1 (+3.5); consensus 3C; cost 9.0 IMPs; ended 3NT W -2 (DD). Today: 3C (Michaels: five or more in each major).
- 2026-10-26 IMP-strong b2 Rusty: dealer E, Pass 1D 1S X 2D -> **2NT** with JT95.63.AK86.KJ7; field Pass 14 (+0.0), X 2 (+4.7), 2NT* 1 (-9.3); consensus Pass; cost 9.0 IMPs; ended 3NTX S -2 (DD).
- 2026-11-25 MP b2 Rusty: dealer E, 1C 1H 1NT 3C Pass -> **Pass** with J7.AKJ65.Q42.976; field 3H 20 (59%), 4H 3 (9%), Pass* 1 (0%); consensus 3H; cost 0% vs +59; ended 3♣ N -5 (DD).
- 2026-10-26 MP-strong b4 Rusty: dealer W, Pass Pass Pass -> **2D** with AK.AJ3.KQ8432.Q2; field 1D 14 (55%), 2D* 1 (9%), 1NT 1 (19%), 2NT 1 (56%); consensus 1D; cost 9% vs +45; ended 2♦ S +2 (DD). Engine: 2D read as "Fourth seat: six diamonds, 12-15": the hand has 19 HCP, read as 6-13. Today: 1D (3+ diamonds).
- 2026-10-27 IMP-strong b1 Rusty: dealer N, 1D Pass 1S X XX Pass -> **Pass** with AJ543.KJ.AJ53.Q3; field 4S 5 (+3.1), Pass* 3 (+0.2), 4NT 1 (+3.1), 3D 1 (-4.3); consensus 4S; cost 8.0 IMPs; ended 2♣X W -1 (DD). Engine: Pass read as "Plays one ♠ redoubled": the hand has 16 HCP, read as 6-15.
- 2026-10-27 IMP-strong b1 Rusty: dealer N, 1D Pass 1S X XX Pass Pass 2C Pass Pass -> **X** with AJ543.KJ.AJ53.Q3; field 4S 2 (+3.1), X* 1 (-5.6); consensus 4S; cost 8.0 IMPs; ended 2♣X W -1 (DD). Engine: X read as "Penalty double of their clubs": the hand has 16 HCP, read as 7-15.

## Other entrants' senseless calls (sanity check)

- 2026-10-25 MP-strong b7 BridgeBaron: dealer S, 2C Pass 2S Pass 3D Pass 3H Pass 4NT Pass 5D Pass -> **6NT** with 6.AKQ9.AKJT72.KQ; field 6H 8 (76%), 6NT* 1 (0%); consensus 6H; cost 0% vs +76; ended 6NTX S -4 (DD).
- 2026-10-16 MP-strong b7 BRL: dealer S, 2C Pass 2NT Pass -> **4NT** with AKT542.A.9.AQJ86; field 3S 6 (59%), 4NT* 1 (0%), 3NT 1 (12%); consensus 3S; cost 0% vs +59; ended 6NT N -1 (DD).
- 2026-10-30 IMP b3 Lia: dealer S, (South deals) -> **Pass** with T.AT98764.A9.J62; field 3H 11 (+7.7), 1H 4 (-8.8), 4H 3 (-9.8), Pass* 2 (-8.9), 2H 1 (-1.6); consensus 3H; cost 17.0 IMPs; ended 3♠ E = (DD).
- 2026-11-09 MP-strong b7 BRL: dealer S, (South deals) -> **2C** with AKJ42.KQ75.Q.KQ9; field 1S 18 (60%), 2C* 2 (7%), 2NT 1 (5%), 1NT 1 (10%); consensus 1S; cost 0% vs +60; ended 5♦X N -4 (DD).
- 2026-10-15 MP-strong b2 BridgeBaron: dealer E, Pass 2C Pass 2NT Pass 3S Pass 4S Pass -> **5C** with AKQ654.AT5.A65.A; field 4NT 6 (62%), 6S 2 (73%), 5C* 1 (0%); consensus 4NT; cost 0% vs +62; ended 6♣ S -5 (DD).
- 2026-11-16 IMP-strong b7 BRL: dealer S, 1NT Pass Pass X -> **XX** with KQ7.Q7.AKQ4.9742; field Pass 20 (+1.1), XX* 1 (-15.4); consensus Pass; cost 15.5 IMPs; ended 1NTXX S -3 (DD).
- 2026-10-11 IMP-strong b4 BRL: dealer W, Pass 3C Pass -> **4NT** with AK53.Q43.AQ9.KT3; field 3NT 12 (+1.2), 4NT* 1 (-15.0); consensus 3NT; cost 15.0 IMPs; ended 5♦ N -6 (DD).
- 2026-10-14 MP-strong b2 BRL: dealer E, 4S -> **4NT** with AJ8.AKJ97.AQ.A52; field X 10 (65%), 5H 2 (19%), 4NT* 1 (0%), Pass 1 (8%); consensus X; cost 0% vs +65; ended 6♥ S -1 (DD).
- 2026-11-09 IMP-strong b2 BRL: dealer E, Pass 1H Pass 1NT X -> **XX** with KQT.AQT72.J9.643; field Pass 18 (+1.5), XX* 2 (-14.2), 2C 1 (+1.5); consensus Pass; cost 15.0 IMPs; ended 4♥X S -4 (DD).
- 2026-11-21 IMP-strong b2 BEN: dealer E, Pass 1S 2H 2NT Pass -> **4C** with AKQ987.85.AJ94.3; field 4S 12 (+2.9), 3D 5 (+0.3), 4C* 2 (-13.7), 3NT 2 (+2.9), 3C 1 (-10.9), 3S 1 (-6.6); consensus 4S; cost 15.0 IMPs; ended 4♣ S -5 (DD).
- 2026-11-16 MP-strong b4 WBridge5: dealer W, Pass 1C 1H -> **2H** with AQ32.A.JT97.AJ42; field X 19 (54%), 2H* 2 (8%), 1S 1 (52%), 3S 1 (52%); consensus X; cost 0% vs +54; ended 4♥ S -4 (DD).
- 2026-11-25 IMP b6 BRL: dealer E, Pass -> **1H** with J95.KT632.92.AT2; field Pass 25 (+0.6), 1H* 1 (-14.2); consensus Pass; cost 14.2 IMPs; ended 7♥X S -4 (DD).
- 2026-10-08 MP-strong b4 Lia: dealer W, 1D Pass Pass X Pass 3C Pass -> **3D** with AJ3.AKQ542.J6.AQ; field 3H 7 (77%), Pass 2 (12%), 4H 2 (42%), 3D* 1 (0%); consensus 3H; cost 0% vs +77; ended 6♣ N -1 (DD).
- 2026-10-26 IMP-strong b8 BRL: dealer W, Pass 1S Pass 2H Pass 2S Pass 3D Pass 4D Pass 4NT Pass 5S Pass -> **Pass** with K.AK9743.K964.AJ; field 7D 4 (+9.8), 5NT 2 (+9.8), Pass* 1 (-4.0), 6D 1 (+2.9); consensus 7D; cost 14.0 IMPs; ended 5♠ N = (DD).
- 2026-10-29 MP-strong b2 WBridge5: dealer E, Pass 1C 1D 3C 3D -> **3NT** with KT75.K63.QJ7.KQT; field Pass 15 (58%), 3NT* 2 (3%), 4C 1 (11%); consensus Pass; cost 3% vs +56; ended 3NTX S -4 (DD).

## Caveats

- **Double dummy, not the table.** Every contract is scored at DD; a call that wins at the
  table on a lead problem loses here, and the reverse.
- **Follow-ups ride along.** An alternative's mean includes how its entrants (and the
  robots' answers) continued. A call can carry regret because the field's followers of
  the other call bid well afterwards, not because the call itself was wrong.
- **Max of noisy means.** Regret is the best supported alternative minus ours, floored at 0,
  so noise alone gives every rule some regret; the signed *vs cons* column has no such
  bias. Read the queue for rules whose regret is large relative to their decisions and
  where *vs cons* agrees.
- **The field is mixed.** About 20 tables a board, robots and some humans; a "consensus"
  of robots that share a design (BBA, BBAZBridge, BridgeBaron...) is not independent.
- **Today's rule is a proxy** for the rule that bid the call at the time: the seat service
  ran older engines (v0.15.3 from 2026-11-10). Where today's call differs, the row is the
  played call's reading today, which may not be the rule that bid it then.
- **Brill's answers can differ** at the same auction (the tables are grouped by the exact
  auction, so that only splits groups).
