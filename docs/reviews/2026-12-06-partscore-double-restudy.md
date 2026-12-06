# Part-score doubles restudied against the call actually made (2026-12-06)

Measurement only: no rule or engine change. The part-score double study
(docs/reviews/2026-12-06-partscore-double-features.md, 1b5d73e)
recommended two steps that then failed the adoption replay in the main
session (pack branch `partscore-double`, 4ea9d63; notes 80a6beb,
`penalty-doubles.notes.md`, "Part-score doubles by the double-dummy
study"). The diagnosis was that the study scored each double against
passing, while in play the double displaces our own game, raise or
rebid. This restudy changes the method to score the double against the
call actually made, checks that the new method predicts the replay, and
reruns the part-score family and the sacrifice double.

## Verdict

**The new method predicts the replay.** Every variant the main session
replayed comes out with the replay's sign in Rusty's self-play (200,000
deals) and against local Brill. The old pass baseline had them as large
gains.

| replayed variant | replay (100k, the actor's doubling errors) | new: Rusty 200k, IMPs (halves) | new: Rusty vs local Brill | old pass baseline, Rusty 200k |
|---|---|---|---|---|
| (a) the first block's double over every bid | **-3,111** (-1,601 / -1,510) | **-1,953** ± 673 (-1,149 / -804) | -1,065 ± 475 | +3,715 |
| (a) except raises and advances (the study's step 1) | not replayed alone | -1,593 ± 634 (-1,006 / -587) | -694 ± 436 | +3,752 |
| (a) over the passes that say nothing only (-6 to -5) | +82 at MP, +66 at IMPs; BEN -40 | -117 ± 263 (-56 / -61); MP vs par **+31** | +49; MP vs par +16 | +315 |
| (b) IMPs: their 3-level vulnerable needs 4 trumps, 2 trump tricks or 3 quick tricks | **-82** (-78 / -4) | **-95** ± 284 (-58 / -37) | -187 ± 220 | -95 |

The loss of (a) comes from the calls the double replaces. In self-play
the double displaced a game bid on 622 positions: -2,206 IMPs against the
game, where the pass baseline had +1,342. Natural rebids were about even
(+354 on 471), raises even (+45 on 228) and passes slightly negative
(-117 on 332). The over-passes-only version is near zero at IMPs and
slightly positive at MP, as the replay found (a small gain at home, a
small loss against BEN). Step (b) already had the right sign under the
old method in self-play: there the call it changes is the engine's own
double, whose alternative is the same pass either way.

**No condition of the part-score family survives for adoption.**
- Step 1 (the double beats natural rebids) loses at IMPs in every
  population but the Brill field, halves agreeing: BBA -1,516 ± 402,
  experts -2,159 ± 1,237, Rusty -1,593 ± 634, local Brill -694 ± 436. At
  MP vs par it is small and mixed: +39, -30, +101, +27, +14.
- Step 2 (IMPs, their vulnerable three level) keeps the old split: BBA
  +918 ± 273 (+431 / +487) and experts +2,176 ± 612 (+1,179 / +997), but
  Rusty -95 and local Brill -187. It helps only against BBA-like or
  expert opponents, and the replay lost it. Not for Rusty's current
  opponents.
- Step 3 (good trumps with 14 known) shrinks to noise once it is limited
  to the positions where the engine passes. Rusty -103 ± 274, BBA
  +103 ± 206, experts +468 ± 492, Brill +159 ± 133, local Brill
  +52 ± 216.
- The MP rule (step 1 at any vulnerability) is the same doubles as step
  1, with the same mixed MP figures.

**One weak IMP candidate, not ready to build:** where the engine
passes, double with **five or more of their trumps and 14 known**
(`P_t5_km14`). It gains at IMPs in all five populations with halves that
agree everywhere:
- Rusty 200k +301 ± 296 (+96 / +205);
- BBA +68 ± 201 (+2 / +66);
- experts +1,422 ± 459 (+682 / +739);
- Brill +146 ± 134;
- local Brill +277 ± 202 (+92 / +185).

It is small, about 0.0015 IMP a board in self-play. BBA's figure is
flat, and the method's rule (experts and BBA agree in sign) passes only
narrowly. MP vs par is slightly negative (-16, -17, +23, 0, -2), so it
would be IMP-only. The threshold sweep is in "Five trumps" below.

**The sacrifice double's adopted rule still comes out ahead.**
`sac_or_known16` against the rule before it:
- experts +3,690 ± 1,145 (+2,384 / +1,306), against +3,941 by the pass
  baseline;
- BBA +121 ± 113 (+90 / +31);
- Brill +89 ± 196;
- Rusty 300k +27 ± 59 (-4 / +31).

The figures hardly move because, passed round to the game bidder after
their sacrifice, the call actually made is almost always a pass or our
own double.

## Method

`probes/tools/double_features.py` now scores each double against the
call actually made (`baseline = "actual"`, the default; TOOLS 4).
- **The double:** their bid doubled at its DD result, static, as before.
- **The alternative:** the auction's real final contract at DD, scored
  for the doubling side, doubled or redoubled as at the table. Rusty
  self-play, BBA's, the experts' and Brill's auctions all continue past
  the position, so it is observed.
  - Where that contract is ours, undoubled, down and above par, it is
    p-weighted as the contract errors are: p × doubled + (1 − p) ×
    undoubled. p comes from the fitted doubling model, profile `default`
    (TOOLS 2.2). This touched 4,904 of Rusty's 85,267 positions in the
    first 100k.
  - Where the call at the table was itself a double, left in or taken
    out, the alternative is not seen. Passing stands in.
- **The old figure:** the pass baseline stays as a column beside every
  variant and pairing.
- **Pairings:** each one splits the changed positions by the call
  actually made (`act_kind`):
  - pass;
  - double_left (the double became the final contract);
  - double_pulled (taken out);
  - game (a game or slam bid);
  - raise (a strain partner bid);
  - cue (their strain);
  - rebid (any other bid).

  `compare_to = ["current"]` pairs every variant with the engine's
  current penalty doubles (`rusty_pen`).
- **Inputs:** the same positions, sources and engine readings (rules
  number 37) as the first study. Extraction was redone; the knowledge
  cache was reused unchanged. Position counts are identical to the first
  study's.

Variants as replayed:
- `replay_a_all`: `current or (free and b1)`.
- `replay_a_step1`: also excludes the raise and advance rules.
- `replay_a_pass`: `free and b1` where the engine's call is a pass. This
  approximates the -5 step, which outranks only the "no further bid"
  passes.
- `replay_b`: the vulnerable three-level narrowing on top of that.

Doubles over the engine's pass are the `P_*` variants and the
`rule_pass` group in `probes/double-features-partscore.toml`.

## What the double displaces

The rule's domain (positions where a penalty double can be meant),
doubling everything, by the call actually made. Each cell gives
positions and IMPs a position against that call. The pass baseline put
the game row near zero.

| call made | Rusty 200k | BBA | experts | Brill |
|---|---|---|---|---|
| pass | 62,811: -5.8 | 30,458: -5.8 | 51,091: -4.6 | 7,608: -4.9 |
| rebid | 6,089: -5.6 | 5,551: -5.3 | 10,233: -4.6 | 1,108: -3.6 |
| raise | 5,411: -7.3 | 5,869: -6.7 | 8,943: -5.7 | 950: -4.8 |
| game | 2,475: **-6.7** | 1,580: -7.3 | 6,012: -4.9 | 708: -4.3 |
| a double taken out | 2,159: -2.9 | 1,765: -3.8 | 5,685: -1.0 | 432: -1.4 |
| a double left in | 2,999: +2.7 | 797: +0.6 | 1,114: +4.0 | 54: +0.4 |

Their bid is set at DD in half of the positions where our side bid game,
yet doubling it loses 5-7 IMPs a position against the game.

**The engine's current doubles against what others called.** Rusty
self-play cannot show this: the engine's own call there is the double,
whose alternative is unseen. In BBA's and the experts' auctions, the
engine's penalty doubles lose against the call those players made:
- BBA -1,142 IMPs ± 607 on 1,486 doubles (+270 by the pass baseline);
- experts -1,492 ± 1,478 on 4,692 (+5,222 by the pass baseline).

The losses are where they bid game (experts -1,956 on 812), rebid
(-1,272 on 550), raised (-553 on 291) or passed (-1,204 on 1,927, the
auction continuing). The penalty double the experts made, or a takeout
double they made that was pulled, scores as a gain (+2,631 on 781 taken
out, scored against passing). So against expert choices the current rule
is not obviously a gain at IMPs. This is a lead for a later study, not a
verdict: their positions are not Rusty's, and their hands are read by our
engine.

## Five trumps

Where the engine passes, double with five or more of their trumps. Each
cell gives the total IMPs on top of the current doubles (even / odd
halves):

| | Rusty 200k | BBA | experts | Brill | local Brill |
|---|---|---|---|---|---|
| any strength (`P_t5`) | +58 ± 408 (-103 / +161) | +61 ± 270 (-42 / +103) | +2,984 ± 641 (+1,528 / +1,456) | +18 ± 400 | +282 ± 261 (+124 / +158) |
| 14 known (`P_t5_km14`) | +301 ± 296 (+96 / +205) | +68 ± 201 (+2 / +66) | +1,422 ± 459 (+682 / +739) | +146 ± 134 | +277 ± 202 (+92 / +185) |

Four trumps loses heavily everywhere (-6,346 to -12,814). The held-out
choice of the strength threshold with five trumps is in the sweep below.

**The threshold.** Five trumps where the engine passes, with my HCP
plus partner's shown floor of at least t, chosen on one half and scored
on the other:
- Rusty 200k: 14 on both halves. On top of the current doubles, t = 14
  adds +301 and t = 0 adds +58.
- Local Brill: 10 or 14.
- Experts: 0 on both halves. Any five trumps gains there, and more the
  lower the threshold: +2,984 at 0, +1,422 at 14.
- BBA: no stable choice. Every threshold adds +60 to +120, inside the
  noise.

The same sweep for good trumps over the engine's pass chooses 16-18 in
self-play and 12-14 in the expert games. It adds +60 to +90 in self-play
and about +450 in the expert games, and loses at IMPs on held-out halves
in BBA's auctions.

If anything from this family is replayed, it should be five trumps with
14 known, at IMPs, over the engine's pass only. The expected gain is
about +150 IMPs a 100k in self-play: a tripwire-sized change that the
100k and BEN checks may not resolve.

## Caveats

- **Static after the double.** The double is still scored as their bid
  doubled at DD: no runout, redouble or pull. The alternative, though,
  includes everything after the actual call. That favours the double
  where they would run, and the replay remains the test.
- **Partner's reading is not seen.** The replay of (a) also lost because
  partner read takeout and reopening doubles as penalty (-1,534 at
  "leaves the double in"). No DD rescore of the doubler's hand can see
  that.
- **Whose call is displaced.** In Rusty's self-play and against local
  Brill, the call at the table is the engine's call today at every
  position (100%). So the alternative continues from the call the double
  would replace. In BBA's auctions it is 72%, the experts' 64% and the
  Brill field's 73%. There the double displaces their call, which is
  usually better chosen than ours.
- **Unobserved alternatives.** Where the table's call was a double, the
  alternative falls back to passing. So a rule's absolute total is not
  comparable between self-play, where Rusty's own doubles are such
  positions, and the other populations. Pairings on the same positions
  are comparable.
- **Thin cells:** the Brill field (about 1,800 distinct deals, halves
  not independent) and the five-trump candidate (a few hundred positions
  in each population).

## CPU

About 1.1 core-hours of gate grants: 2,039 s at 2 cores (ledger).
- Extraction of both configs: 18 min, the expert source (all of it for
  the sacrifice config) the longest.
- The full part-score report: 12 min, most of it loading 617,000
  positions.
- The two follow-up reports: 3 min.
- The sacrifice report: under 1 min.

Most of the wall time went to waiting at the gate.

No engine calls: the knowledge cache of the first study covered every
position.

## Sources

- docs/reviews/2026-12-06-partscore-double-features.md (1b5d73e), the
  study restudied; docs/reviews/2026-12-05-sacrifice-double-features.md,
  the sacrifice study.
- Pack notes `rules/competitive/penalty-doubles.notes.md`, "Part-score
  doubles by the double-dummy study: measured, not adopted (2026-12-06)"
  (branch `partscore-double-notes`, 80a6beb): the replay figures.
- Pack rules number 37 (b93508a), read through the first study's
  knowledge cache.
- 100,000 random deals (7e86657) and 100,000 more (offset 30, 98b6228),
  Rusty and BBA; Rusty against local Brill (bdcf3db).
- bridge_deals_db v2.1 team games: internal measurement only; aggregate
  numbers here, nothing of it committed.
- The Brill dailies' field PBNs (2026-10-08 to 2026-12-04).
