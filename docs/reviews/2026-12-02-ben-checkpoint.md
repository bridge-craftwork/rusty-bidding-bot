# BEN checkpoint before the top rebalance (2026-12-02)

This reruns Rusty against BEN on the unreleased lower-level work. It is a
measurement only: nothing here changes a rule or the engine.

**Under test**
- Engine: rbb `origin/freak-patterns` at **9576dd6** (it contains main
  04fd9ce, so it has match.py and the EPBot-maximum parser). Built here on
  local branch `ben-checkpoint`; `rbb 0.19.0`, rule language 2. Sibling
  crates came from the local checkouts (`dev-build.sh`).
- Rules: bridge-common-conventions `origin/bottom-review` at **541067b**
  (`541067bffbce7dc44ae66a2374b3049dd6333675`, 95 commits ahead of the
  pack's main). It is a fresh clone in the worktree's `target/pack/`. The
  main session's checkout was not touched. The pack declares
  `rule_language_version = 2`, which this binary reads.
- Robots: Rusty `rusty:card=21GF-GIB,meanings,rules=<that clone>` against
  BEN v0.9.0.5 GIB-BBO in default mode (search + DD), at 4 workers, IMP
  scoring. The setup is the same as the 2026-11-28 runs
  (`docs/reviews/2026-11-28-rusty-vs-ben.md`), but the earlier runs used the
  compiled-in rules of main at their commit (a355e3d).

Every comparison is paired on the same deals. BEN is deterministic, so
every change at a table is Rusty's.

## 1. The 2,000 seed-2 boards

`ck-bottom541067b-meanings-vs-ben-2000`, against `rusty-meanings2-vs-ben-2000`:

| | before (main a355e3d) | bottom-review 541067b |
|---|---|---|
| IMPs a board to Rusty (95%) | −1.377 (−1.614 .. −1.140) | **−1.256 (−1.493 .. −1.020)** |
| even / odd | −1.428 / −1.326 | −1.349 / −1.164 |
| MP% (win/tie/loss) | 41.4 (404/846/750) | 42.3 (421/850/729) |
| errors a board, Rusty: contract / doubling | 5.31 / 1.41 | 5.26 / 1.33 |
| errors a board, BEN: contract / doubling | 4.49 / 0.86 | 4.51 / 0.86 |
| first differing call: Rusty's side's extra contract errors | 0.73 (0.51 .. 0.96) | 0.68 (0.45 .. 0.91) |

**Paired: +0.120 IMPs a board (95% +0.033 .. +0.208).** The auctions
changed on 259 boards, worth +241 IMPs (+0.93 a changed board, 95% +0.26
.. +1.60). Of the changed boards, classified by the kind of difference at
the new table:

| now | boards | IMPs |
|---|---|---|
| same contract as BEN (the tables converged) | 64 | +134 |
| declaring side | 64 | +59 |
| strain | 35 | +34 |
| same contract, other hand | 12 | +24 |
| level within tier | 23 | +14 |
| slam vs game or less | 17 | +9 |
| doubling only | 6 | 0 |
| game vs part score | 38 | −33 |

By kind over all 2,000 boards (IMPs to Rusty):

| kind | before | now | change |
|---|---|---|---|
| declaring side | −1,248 (486 boards) | −1,003 (464) | **+245** |
| strain | −873 (382) | −860 (378) | +13 |
| game vs part score | −341 (167) | −352 (185) | −11 |
| level within tier | −176 (141) | −144 (146) | +32 |
| slam vs game or less | −91 (62) | −112 (66) | −21 |
| doubling only | −24 (21) | −31 (23) | −7 |
| same contract, other hand | −1 (67) | −11 (66) | −10 |

First differing call, by call number:

| call | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9–12 | 13+ | boards | in 1–4 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| before | 162 | 169 | 318 | 307 | 226 | 142 | 156 | 107 | 75 | 1 | 1,663 | 57.5% |
| now | 161 | 171 | 329 | 302 | 225 | 148 | 148 | 97 | 82 | 1 | 1,664 | 57.9% |

**Answers.**
- **The who-declares loss shrank**, by a fifth: −1,248 to −1,003, on 22 fewer
  boards. This is the competitive work of bottom-review.
- **The strain loss did not shrink** (−873 to −860).
- **The early-call share is unchanged**: 57.9% of the first differences
  still fall in the first four calls. The lower-level work changes what
  Rusty does after the tables part, and how often the result goes its way.
  It does not change how often Rusty's calls in the first round differ
  from BEN's.

## 2. The 10,000 Pavlicek boards (records 5,000,000 .. 5,009,999)

`ck-bottom541067b-meanings-vs-ben-pavlicek-5000000-10k`, against
`rusty-meanings-vs-ben-pavlicek-5000000-10k` (2026-11-28). The deals are the
same, read from that run's `deals.pbn`. **This is the baseline the top
rebalance will be judged against.**

The comparison is not a pure bottom-review effect. The old run used main
6a735a9's compiled-in rules, before the EPBot-maximum parser. The parser
alone was worth −0.002 a board on the 2,000 (2026-11-28 §4), so the change
here is almost all rules: bottom-review plus whatever main gained since.

| | before | bottom-review 541067b |
|---|---|---|
| IMPs a board to Rusty (95%) | −1.332 (−1.439 .. −1.225) | **−1.286 (−1.393 .. −1.179)** |
| even / odd | −1.274 / −1.389 | −1.271 / −1.302 |
| MP% (win/tie/loss) | 41.7 (2,004/4,341/3,655) | 42.1 (2,030/4,365/3,605) |
| errors a board, Rusty: contract / doubling | 5.31 / 1.34 | 5.31 / 1.28 |
| errors a board, BEN: contract / doubling | 4.46 / 0.84 | 4.45 / 0.86 |
| first differing call: Rusty's side's extra contract errors | 0.69 (0.59 .. 0.80) | 0.72 (0.62 .. 0.83) |
| wall time, 4 workers | 8,207 s | 8,279 s |

**Paired: +0.046 IMPs a board (95% +0.007 .. +0.085).** 1,243 boards changed,
worth +457 IMPs (+0.37 a changed board, 95% +0.05 .. +0.68). Of the changed
boards, classified by the kind of difference at the new table:

| now | boards | IMPs |
|---|---|---|
| same contract as BEN (the tables converged) | 283 | +434 |
| strain | 210 | +194 |
| declaring side | 388 | +141 |
| same contract, other hand | 30 | +16 |
| level within tier | 130 | +14 |
| doubling only | 19 | −23 |
| slam vs game or less | 49 | −140 |
| game vs part score | 134 | −179 |

By kind over all 10,000 boards (IMPs to Rusty):

| kind | before | now | change |
|---|---|---|---|
| declaring side | −5,744 (2,338) | −5,144 (2,268) | **+600** |
| strain | −4,041 (1,956) | −3,693 (1,959) | **+348** |
| game vs part score | −1,795 (824) | −2,074 (838) | **−279** |
| slam vs game or less | −1,223 (337) | −1,341 (343) | −118 |
| level within tier | −436 (759) | −508 (805) | −72 |
| doubling only | −71 (69) | −81 (73) | −10 |
| same contract, other hand | −8 (436) | −20 (428) | −12 |

First differing call, by call number:

| call | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9–12 | 13+ | boards | in 1–4 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| before | 809 | 898 | 1,622 | 1,551 | 1,176 | 724 | 732 | 502 | 394 | 16 | 8,424 | 57.9% |
| now | 805 | 903 | 1,644 | 1,547 | 1,176 | 722 | 727 | 496 | 398 | 15 | 8,433 | 58.1% |

**Answers.**
- **Who declares** shrank by 600 IMPs (10%).
- **Strain** shrank by 348 (9%). On the 2,000 boards strain did not move; on
  10,000 it does.
- **Game and slam got worse**: −279 on game vs part score and −118 on slam.
  This is the "higher-level" half the top rebalance is for, and the lower
  work has passed some of its gains on to it. More auctions now reach the
  game decision, and the decision there loses.
- **The early-call share is unchanged** (58.1% against 57.9%), as on the
  2,000.
- **Net:** +0.046 IMPs a board, smaller than on the 2,000 boards (+0.12) but
  with an interval that clears zero. MP rose from 41.7% to 42.1%, and
  doubling errors fell from 1.34 to 1.28.

## 3. Where the remaining loss sits (run 2, by auction family and rule)

`probes/tools/match_families.py` (new) groups each board by the position
of its first differing call. Both robots met the same seat, hand and
auction there, so all of the board's IMPs follow from that decision. The
**tier** is:
- `lower`: no game bid yet, and neither call reaches game;
- `game decision`: one robot's call is game or higher;
- `after game`: a game bid is already in the auction.

The family is who opened what, and the decider's role. The rule is the one
Rusty called by (module:line in the bottom-review pack). The full tables are
in the run directory (`families.md`, `families.json`).

| tier | boards with a first difference | IMPs to Rusty | contract errors, BEN − Rusty |
|---|---|---|---|
| lower | 6,836 | **−9,700** | −3,979 |
| higher (game decision + after game) | 1,597 | −3,161 | −2,117 |

Three quarters of the loss starts below game. Per board, though, the higher
decisions cost more (−1.98 against −1.42), and by the contract-error
yardstick they are worse for us (−1.33 against −0.58 a board).

**Lower-level families** (the top 15 of 38 with at least 30 boards):

| family | boards | IMPs | errors B−A | calls (Rusty→BEN) |
|---|---|---|---|---|
| opening seat 1 | 776 | −1,066 | −199 | 1C→1N 81, 1D→1N 68, Pass→1D 48 |
| they opened 1m, defender | 835 | −959 | −63 | Pass→1S 117, Pass→1H 108, Pass→X 55 |
| they opened 1M, defender | 452 | −774 | −144 | X→Pass 44, Pass→1S 41, Pass→X 41 |
| we opened 1m, responder, contested | 486 | −736 | −408 | X→Pass 53, 1N→Pass 35, 2H→X 19 |
| we opened 1m, responder | 507 | −662 | −591 | Pass→1H 54, 1D→1H 49, 1D→1S 36 |
| opening seat 2 | 403 | −625 | −235 | 1D→1N 45, 1C→1N 37, 1N→1D 21 |
| we opened 1M, responder, contested | 240 | −521 | −221 | X→Pass 18, 2S→Pass 12, 1N→Pass 11 |
| they opened 1m, advancer, contested | 323 | −517 | −200 | 2H→Pass 22, 3S→Pass 15, 2S→Pass 14 |
| we opened 1M, responder | 440 | −513 | −519 | 3S→1N 34, 1N→Pass 26, 2C→1N 26 |
| opening seat 3 | 310 | −424 | −165 | 1C→1N 21, Pass→2S 21, 1D→1N 20 |
| we opened 1m, opener, contested | 277 | −374 | +43 | Pass→X 60, Pass→1S 15, Pass→1H 9 |
| we opened 1M, opener, contested | 144 | −354 | −99 | Pass→2D 17, Pass→3H 13, Pass→X 13 |
| they opened 1m, overcaller, contested | 117 | −278 | −100 | Pass→X 10, Pass→3H 8, Pass→2S 7 |
| we opened 1m, opener | 258 | −261 | −227 | 1N→1H 25, 2H→2N 24, 1N→Pass 16 |
| they opened 1M, advancer, contested | 149 | −207 | −60 | Pass→3C 10, Pass→3D 8, Pass→2S 8 |

**Higher-level families** (game decisions and after game):

| family | boards | IMPs | errors B−A | calls (Rusty→BEN) |
|---|---|---|---|---|
| we opened 1M, responder, contested | 70 | −308 | −156 | 4S→3S 9, 2H→4H 5, 3H→4H 4 |
| we opened 1M, responder | 184 | −257 | −229 | 3H→4H 9, 3N→4C 9, 3S→4S 8 |
| we opened 1m, responder | 191 | −251 | −212 | 3N→3C 18, 4H→1H 10, 4S→3S 9 |
| we opened 1m, responder, contested | 53 | −163 | −147 | Pass→3N 7, Pass→4H 5, 3H→4H 4 |
| we opened 1M, opener, contested | 54 | −155 | −105 | 3H→4H 12, 3S→4S 7, 2S→4S 7 |
| we opened 1m, opener, contested | 48 | −138 | −92 | 3S→4S 4, 4C→3N 3, 4D→3N 3 |
| we opened 1m, opener | 82 | −133 | −112 | 2N→3N 8, 3N→2N 7, 3N→3H 7 |
| after game: we opened 1m, responder (base:92) | 14 | −121 | −82 | Pass→4N 8, Pass→4D 4 |
| we opened 1M, opener | 166 | −105 | −81 | 2S→4S 14, 4H→3S 14, 4H→3N 13 |
| we opened 1NT, responder | 150 | −102 | −98 | 3N→2S 21, 3N→3C 20, 3N→2C 20 |

**The work queue: (family, Rusty's rule), ranked by IMPs lost** (top 20; 40
are in `families.md`):

| tier | family | rule | boards | IMPs | errors B−A | what differs (Rusty→BEN) |
|---|---|---|---|---|---|---|
| lower | opening seat 1 | base:66 (no opening) | 300 | −596 | −90 | Pass→1D 48, Pass→2S 43, Pass→1H 41 |
| lower | they opened 1m, defender | overcalls:491 (no overcall) | 361 | −527 | +73 | Pass→1H 105, Pass→1S 99, Pass→1D 48 |
| lower | opening seat 2 | base:66 | 114 | −263 | −47 | Pass→1H 19, Pass→1D 17, Pass→1S 15 |
| lower | they opened 1M, defender | overcalls:491 | 123 | −193 | −36 | Pass→1S 41, Pass→2C 19, Pass→2D 17 |
| lower | they opened 1m, overcaller, contested | advances:585 | 61 | −178 | −63 | Pass→3H 8, Pass→X 8, Pass→3S 7 |
| lower | they opened 1M, defender | takeout-double:45 | 65 | −145 | −71 | X→Pass 38, X→2D 9, X→2C 7 |
| lower | we opened 1M, opener, contested | rebids:1330 | 40 | −129 | −15 | Pass→2C 9, Pass→2D 8, Pass→3C 4 |
| lower | opening seat 1 | base:60 (1♦) | 129 | −128 | −29 | 1D→1N 68, 1D→Pass 45, 1D→2N 12 |
| lower | opening seat 2 | base:60 | 76 | −127 | −23 | 1D→1N 45, 1D→Pass 15, 1D→2N 10 |
| after game | we opened 1m, responder | base:92 | 14 | −121 | −82 | Pass→4N 8, Pass→4D 4, Pass→4C 2 |
| lower | we opened 1M, responder, contested | after-interference:250 | 38 | −120 | −83 | X→Pass 11, X→3C 6, X→3H 5 |
| lower | opening seat 2 | base:63 (1♣) | 69 | −112 | −61 | 1C→1N 37, 1C→Pass 18, 1C→2N 13 |
| lower | opening seat 3 | base:66 | 88 | −110 | +21 | Pass→2S 21, Pass→2H 19, Pass→2D 18 |
| lower | we opened 1M, responder | responses:226 | 45 | −109 | −93 | 1N→Pass 18, 1N→3D 8, 1N→3H 7 |
| lower | we opened 1m, opener, contested | rebids:1316 | 21 | −108 | −50 | 2D→1H 3, 2D→2C 3, 2D→3D 3 |
| lower | opening seat 1 | base:63 | 135 | −100 | +37 | 1C→1N 81, 1C→Pass 40, 1C→2N 11 |
| lower | we opened 1m, responder, contested | after-interference:258 | 34 | −99 | −100 | 3S→X 7, 3H→2S 3, 3S→Pass 3 |
| lower | we opened 1m, responder | responses:44 | 89 | −97 | −53 | 1D→1H 49, 1D→1S 36 |
| lower | opening seat 1 | notrump-base:110 (1NT) | 56 | −95 | −30 | 1N→1C 27, 1N→1D 20, 1N→1S 5 |
| lower | we opened 1m, responder | responses:110 + :108 combined (strong jump shift) | 63 | −175 | −187 | 2S→1S 31, 2H→1H 32 |

These come from BEN's own explanations of its calls, in the early-diff
export below.

- **BEN opens hands Rusty passes:** "3+♦ 11-21", "5+♥ 11-20", and weak twos
  in first and third seat. This is the base:66 family: 502 boards and −969
  IMPs over seats 1–3. The contract-error yardstick is only mildly against
  us here (−90 in seat 1). The IMPs come from what the opening does to the
  rest of the auction, so this is a style question for Rick, not a
  clear-cut error.
- **BEN overcalls at the one level with 8-17 where Rusty passes:** "Bidable
  suit, 5+♠/♥, 8-17". overcalls:491, 484 boards, −720 IMPs. Here the
  yardstick favours our pass (+73 against 1m), so this too is IMPs from
  the auction, not from the call itself.
- **1NT against a minor, both ways:** BEN opens 1NT where Rusty opens 1m
  (BEN's "NT style 2-6♣, 2-6♦", which allows a 6-card minor and a
  five-card major), and opens 1m where Rusty opens 1NT. That is base:60/63
  and notrump-base:110 in seats 1–2: 465 boards, −562 IMPs.
- **Strong jump shifts** (responses:108/110, 1m–2M "15+, 5+") lose −175 on
  63 boards, with contract errors heavily against us (−187). BEN bids 1M
  first. This is the clearest single rule to look at.
- **Takeout doubles of 1M that BEN passes** (takeout-double:45, 65 boards,
  −145) and **responder's 1NT over 1M** (responses:226, −109) are the next
  rule-level items.

## Early differences, as positions to work from

There are 4,899 boards on which Rusty and BEN first differ within the first
four calls, worth **−7,822 IMPs** of the run's −12,861. They are in the run
directory (`.rbb-cache/match/ck-bottom541067b-meanings-vs-ben-pavlicek-5000000-10k/`
in the main checkout):

- `early-diffs.jsonl`, one row per board: the deal, dealer, vul,
  `rpdd_index`, the deciding seat and its hand, and the auction up to the
  difference. Then Rusty's call with its rule (module:line) and meaning,
  BEN's call with BEN's explanation, the IMPs to Rusty, each side's
  contract errors at the deciding seat, and both contracts.
- `early-diffs.md`, grouped by (auction prefix, Rusty's rule) and ranked by
  IMPs. The top groups are the opening-seat passes (base:66 −596, −263,
  −110), the no-overcall over 1m and 1M (overcalls:491), and the 1m against
  1NT openings (base:60/63, notrump-base:110).

Both files are written by `match_families.py RUN --early 4`.

## 4. Second checkpoint: lower-level items a–f done

This checkpoint re-measures after the main session finished lower-level
items a–f. The setup is run 2's, and only run 2 was rerun.

- Engine: rbb `origin/freak-patterns` at **2d1e26c** ("BIDDING-MODEL: the
  lower levels done", the commit after 756acb2). Merged into `ben-checkpoint`
  and built through cpu-gate; `rbb 0.19.0`, rule language 2.
- Pack: `origin/bottom-review` at **2078ae6**
  (`2078ae606e0c604af64923955e2528dd07b6293c`). This is the branch head,
  taken as a fresh clone in `target/pack/bottom-review-2078ae6`, and it
  declares rule language 2.
- Deals: the same 10,000 Pavlicek boards (records 5,000,000 ..). Rusty is
  21GF-GIB with meanings, against BEN GIB-BBO, at 4 workers.
- Run directory: `ck2-bottom2078ae6-meanings-vs-ben-pavlicek-5000000-10k`.
  Wall time 8,205 s.

| | original (11-28) | checkpoint 1 (541067b) | **checkpoint 2 (2078ae6)** |
|---|---|---|---|
| IMPs a board to Rusty (95%) | −1.332 (−1.439 .. −1.225) | −1.286 (−1.393 .. −1.179) | **−1.256 (−1.363 .. −1.150)** |
| even / odd | −1.274 / −1.389 | −1.271 / −1.302 | −1.235 / −1.278 |
| MP% (win/tie/loss) | 41.7 | 42.1 | 42.2 (2,018/4,411/3,571) |
| errors a board, Rusty: contract / doubling | 5.31 / 1.34 | 5.31 / 1.28 | 5.28 / 1.28 |
| first differing call: Rusty's side's extra contract errors | 0.69 | 0.72 | 0.70 (0.59 .. 0.80) |
| first differences in calls 1–4 | 57.9% | 58.1% | 58.1% (4,893 of 8,421) |

**Paired:**
- **Against checkpoint 1: +0.030 a board (95% +0.006 .. +0.054).** 305
  boards changed, worth +298 IMPs (+0.98 a changed board).
- **Against the original: +0.075 a board (95% +0.031 .. +0.120).** 1,488
  boards changed, worth +755 IMPs.

Kinds over all 10,000 boards (IMPs to Rusty):

| kind | original | checkpoint 1 | checkpoint 2 | ck1 → ck2 |
|---|---|---|---|---|
| declaring side | −5,744 | −5,144 | −5,209 | −65 |
| strain | −4,041 | −3,693 | −3,420 | **+273** |
| game vs part score | −1,795 | −2,074 | −2,078 | −4 |
| slam vs game or less | −1,223 | −1,341 | −1,300 | +41 |
| level within tier | −436 | −508 | −448 | +60 |
| doubling only | −71 | −81 | −79 | +2 |
| same contract, other hand | −8 | −20 | −29 | −9 |

Strain carries this checkpoint (+273). Who-declares gives back a little
(−65). The game loss that checkpoint 1 created (−279) is still there, so
that is for the top rebalance. First differences by call number (ck1 → ck2):

| call | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9–12 | 13+ |
|---|---|---|---|---|---|---|---|---|---|---|
| ck1 | 805 | 903 | 1,644 | 1,547 | 1,176 | 722 | 727 | 496 | 398 | 15 |
| ck2 | 805 | 904 | 1,633 | 1,551 | 1,167 | 713 | 732 | 502 | 399 | 15 |

**The families the main session fixed.** Rule lines move between packs, so
these are positions. Each is measured two ways. "Same boards" takes the
boards whose first difference fell in the family at checkpoint 1 and sums
their IMPs in every run. The rule rows come from the early-diff export.

| family | boards | original | ck1 | ck2 |
|---|---|---|---|---|
| strong jump shift after 1m (1m–P–?, either robot jumps in a new suit) | 103 | −317 | −346 | **−235** |
| cue raise over their 2- or 3-level overcall (either robot bids their suit) | 99 | −335 | −345 | **−293** |
| 1NT–P–? with 2NT or Pass by either robot | 115 | −92 | −97 | **−70** |

- **Strong jump shifts (responses:108/110):** they still fire on the same
  hands. responses:110 (1m–2♠) has 31 boards, −89 → −70. responses:108
  (1m–2♥) has 32 boards, −86 → −60. The gain is in what follows the jump,
  not in the jump itself. BEN still bids the major at the one level.
  responses:64 (1♣–2♦) improved most, −71 → −16 on 23 boards. The family
  as a whole went from −346 to −235 (+111).
- **The cue raise** (after-interference:258 at ck1, :285 now): Rusty's
  cue raise is now the first difference on 15 boards, against 47 at ck1
  (−196 → −33). On the same 99 boards the family went from −345 to −293
  (+52). The boards where Rusty now bids something else lose some of
  that back.
- **1NT–2NT on the bottom point:** "2NT where BEN passes" fell from 22
  boards (−58) to 16 (−42). "3NT where BEN bids 2NT" is unchanged (12
  boards, −39). The family went from −97 to −70 (+27).

The three families together gained about 190 IMPs (−788 → −598) of the run's
+298 against checkpoint 1.

**Work queue, top 20 (family, rule) at checkpoint 2** (the full 40 are in
the run's `families.md`):

| tier | family | rule | boards | IMPs | errors B−A | calls (Rusty→BEN) |
|---|---|---|---|---|---|---|
| lower | opening seat 1 | base:66 | 300 | −587 | −74 | Pass→1D 48, Pass→2S 43, Pass→1H 41 |
| lower | they opened 1m, defender | overcalls:500 | 361 | −426 | +91 | Pass→1H 105, Pass→1S 99, Pass→1D 48 |
| lower | opening seat 2 | base:66 | 114 | −263 | −47 | Pass→1H 19, Pass→1D 17, Pass→1S 15 |
| lower | they opened 1M, defender | overcalls:500 | 123 | −194 | −42 | Pass→1S 41, Pass→2C 19, Pass→2D 17 |
| lower | they opened 1m, overcaller, contested | advances:602 | 62 | −145 | −64 | Pass→3H 8, Pass→X 8, Pass→3S 7 |
| lower | they opened 1M, defender | takeout-double:45 | 65 | −144 | −71 | X→Pass 38, X→2D 9, X→2C 7 |
| lower | opening seat 2 | base:60 | 76 | −142 | −36 | 1D→1N 45, 1D→Pass 15, 1D→2N 10 |
| lower | opening seat 1 | base:60 | 129 | −134 | −35 | 1D→1N 68, 1D→Pass 45, 1D→2N 12 |
| lower | we opened 1M, opener, contested | rebids:1423 | 39 | −134 | −15 | Pass→2C 9, Pass→2D 8, Pass→3C 4 |
| after game | we opened 1m, responder | base:92 | 14 | −121 | −82 | Pass→4N 8, Pass→4D 4, Pass→4C 2 |
| lower | we opened 1M, responder, contested | after-interference:269 | 38 | −120 | −83 | X→Pass 11, X→3C 6, X→3H 5 |
| lower | opening seat 3 | base:66 | 88 | −110 | +21 | Pass→2S 21, Pass→2H 19, Pass→2D 18 |
| lower | we opened 1M, responder | responses:226 | 45 | −109 | −93 | 1N→Pass 18, 1N→3D 8, 1N→3H 7 |
| lower | opening seat 2 | base:63 | 69 | −105 | −58 | 1C→1N 37, 1C→Pass 18, 1C→2N 13 |
| lower | opening seat 1 | base:63 | 135 | −104 | +46 | 1C→1N 81, 1C→Pass 40, 1C→2N 11 |
| lower | opening seat 1 | notrump-base:110 | 56 | −95 | −30 | 1N→1C 27, 1N→1D 20, 1N→1S 5 |
| lower | we opened 1m, opener, contested | rebids:1409 | 20 | −95 | −39 | 2D→2C 3, 2D→3D 3, 4C→Pass 3 |
| lower | we opened 1m, responder | responses:44 | 89 | −90 | −52 | 1D→1H 49, 1D→1S 36, 1D→2H 3 |
| lower | they opened 1M, advancer, contested | advances:201 | 26 | −87 | −16 | Pass→3C 6, Pass→2S 6, Pass→3D 4 |
| lower | opening seat 4 | base:84 | 27 | −82 | −73 | Pass→1H 11, Pass→1C 7, Pass→1D 7 |

The top of the queue has not moved: opening-seat passes, no overcall over
1m/1M, 1m against 1NT openings. These are the style questions of §3. The
no-overcall rule (overcalls:491 at ck1, :500 now) improved over 1m,
−527 → −426, and its contract errors now favour our pass even more (+91).

Below game: 6,826 boards and −9,410 IMPs (was −9,700). Higher: 1,595 boards
and −3,161 → −3,153. The higher families lead the family table: we opened
1m, responder, game decision −317; we opened 1M, responder, contested, game
decision −308; we opened 1M, responder, game decision −269. That is the
rebalance's ground.

**Regenerated in the run directory:**
- `early-diffs.jsonl` (4,893 boards first differing in calls 1–4, −7,558
  IMPs) and `early-diffs.md`;
- `families.md` and `families.json`.

## 5. Rebalance step 1, part 1: a six-card major before notrump

The step adds "a six-card major before notrump" (BIDDING-MODEL 3.12), and
this run checks it against BEN.

- **Pack:** `origin/bottom-review` at **07028bb**
  (`07028bb981395b9301b60b00385b65b51382982d`). It fast-forwards 2078ae6 by 4
  commits and is the branch head, in a fresh clone at
  `target/pack/bottom-review-07028bb`, rule language 2.
- **Engine:** rbb freak-patterns c8aa20e, which changes only
  docs/BIDDING-MODEL.md on top of 2d1e26c. So the checkpoint 2 binary was
  reused.
- **Run:** the same 10,000 deals and setup as checkpoint 2, in
  `s1p1-bottom07028bb-meanings-vs-ben-pavlicek-5000000-10k`. Wall time
  8,228 s.

**Result: −1.250 IMPs a board (95% −1.356 .. −1.144)**, against −1.256 at
checkpoint 2; MP 42.2%.
- **Paired: +0.006 a board (95% −0.004 .. +0.016).** Even boards +0.009, odd
  boards +0.004.
- **51 boards changed, worth +64 IMPs** (+1.25 a changed board, 95% −0.68 ..
  +3.19). The gain is in the right direction but within noise at 10,000
  boards.
- **Rusty's contract errors:** 5.279 → 5.275 a board; doubling unchanged at
  1.278.

**Kinds, ck2 → s1p1:**

| kind | ck2 | s1p1 | change |
|---|---|---|---|
| strain | −3,420 (1,933) | −3,311 (1,912) | **+109** |
| game vs part score | −2,078 | −2,101 | −23 |
| slam vs game or less | −1,300 | −1,313 | −13 |
| level within tier | −448 | −459 | −11 |
| same contract, other hand | −29 | −27 | +2 |
| declaring side | −5,209 | −5,209 | 0 |
| doubling only | −79 | −79 | 0 |

**Strain by contract pair** (Rusty's side's contract against BEN's, on
strain boards; boards and IMPs to Rusty, ck2 → s1p1):

| pair | ck2 | s1p1 | change |
|---|---|---|---|
| **Rusty NT / BEN major** | 510, −1,089 | 478, −979 | **+110** |
| Rusty major / BEN NT (the reverse) | 165, −116 | 173, −130 | −14 |
| Rusty major / BEN minor | 101, +82 | 103, +104 | +22 |
| Rusty minor / BEN major | 254, −1,054 | 253, −1,055 | −1 |
| Rusty NT / BEN minor | 434, −547 | 432, −556 | −9 |
| Rusty minor / BEN NT | 273, −455 | 273, −455 | 0 |
| Rusty major / BEN major | 146, −174 | 150, −173 | +1 |
| Rusty minor / BEN minor | 50, −67 | 50, −67 | 0 |

**On the 51 changed boards:**
- **NT to the major:** Rusty's side now plays the major where it played NT
  at 43 tables (43 boards), worth **+82 IMPs** (+1.9 a board).
- **Minor to NT:** one more table, −7.
- **Nothing else:** no other strain changes.
- **Where they went:** of the 51, 20 now reach BEN's contract (+86). The
  rest are mixed: strain −16 on 21 boards, game −14 on 6.
- **The reverse pair:** "Rusty major / BEN NT" grew by 8 boards and lost
  14. These are boards where the six-card major was worse than BEN's
  notrump.

**Early diffs and the work queue:**
- **No first difference moved.** The same 4,893 boards first differ in calls
  1–4 (58.1%), and the distribution by call number changed only at calls
  7–13. The step changes a later call (opener's or responder's choice
  between 3NT and the major), not the call where the tables first part.
- **IMPs on the early-diff boards:** −7,558 → −7,534 (+24).
- **The top of the work queue is unchanged:** base:66, overcalls:500,
  advances:602 and takeout-double:45 (−144 → −142). The lines in rebids
  moved (:1423 → :1431).
- **Families:**
  - *Game decision, we opened 1m, responder* went from −317 on 198 boards to
    −214 on 179 (+103).
  - *Lower, we opened 1m, responder* went from −558 on 507 boards to −587 on
    519 (−29).
  - Some boards moved tier: the decision there is now a part-score call in
    the major rather than 3NT.
- **Regenerated in the run directory:** `early-diffs.jsonl` and `.md`
  (4,893 boards, −7,534), plus `families.md` and `families.json`.

## 6. Rebalance step 2: game thresholds after a major raise

**The change.** Opener's game thresholds after a major raise drop by one point:
- 1M–3M is accepted from 14.
- After 1M–2M, opener bids game from 17 and invites at 16.
- Responder accepts a game try from 9 support points, or 7 with help.
- The same applies after their call.

On the random 100k the main session measured +791 contract and +929 par
over 577 boards.

**Setup:**
- **Pack:** `origin/bottom-review` at **6fb5082**
  (`6fb50821a9f0cecd8337ae126c1cbdea4bdc0167`). It fast-forwards 9bf5ba4 by
  5 commits and is the branch head, in a fresh clone at
  `target/pack/bottom-review-6fb5082`, rule language 2.
- **Engine:** rbb freak-patterns b94ec07, which changes only
  docs/BIDDING-MODEL.md over 2d1e26c (3 commits). So the 2d1e26c binary was
  reused.
- **Run:** the same 10,000 deals and setup, in
  `s2-bottom6fb5082-meanings-vs-ben-pavlicek-5000000-10k`. Wall time
  8,379 s.

**Result: −1.245 IMPs a board (95% −1.351 .. −1.139)**, against −1.250 at
s1p1; MP 42.2%.
- **Paired against s1p1: +0.005 a board (95% −0.004 .. +0.014).** Even
  boards +0.008, odd +0.001.
- **51 boards changed, worth +47 IMPs** (+0.92 a changed board, 95% −0.82 ..
  +2.66). This is in the right direction and within noise, as at s1p1.
- **Rusty's contract errors:** 5.275 → 5.272 a board; doubling 1.278 →
  1.277.

**Kinds, s1p1 → s2:**

| kind | s1p1 | s2 | change |
|---|---|---|---|
| game vs part score | −2,101 (832) | −2,050 (820) | **+51** |
| declaring side | −5,209 | −5,200 | +9 |
| level within tier | −459 | −454 | +5 |
| doubling only | −79 | −84 | −5 |
| slam vs game or less | −1,313 | −1,326 | −13 |
| strain | −3,311 | −3,311 | 0 |
| same contract, other hand | −27 | −27 | 0 |

**Game vs part score, by who bid the game** (boards and IMPs to Rusty):

| | s1p1 | s2 | change |
|---|---|---|---|
| Rusty part score, BEN game | 535, −1,724 | 511, −1,633 | **+91** |
| Rusty game, BEN part score (the reverse) | 297, −377 | 309, −417 | −40 |

**The new games.** On the 51 changed boards, Rusty's side now bids a game it
did not bid before at 40 tables.
- **At double dummy: 20 make and 20 fail.**
- **Worth:** those boards together gained +60 IMPs.
- **Made worth more than failed:** the games that made gained more than the
  failing ones cost.
- **Dropped games:** Rusty gave up a game it used to bid at no table.

**The three game-decision families on the same boards** (the boards whose
first difference fell in each family at s1p1; IMPs, s1p1 → s2):

| family | boards | s1p1 | s2 |
|---|---|---|---|
| we opened 1m, responder | 179 | −214 | −214 |
| we opened 1M, responder | 186 | −261 | −245 (+16) |
| we opened 1M, responder, contested | 70 | −308 | −300 (+8) |

The major-raise families gained a little, and the minor family is untouched,
as expected.

**Early diffs and the work queue:**
- **No first difference moved:** the same 4,893 boards first differ in calls
  1–4 (58.1%).
- **IMPs on those boards:** −7,534 → −7,498 (+36).
- **The top of the queue is unchanged:** base:66 −587, overcalls:500 over 1m
  −426.
- **Over 1M:** overcalls:500 went −194 → −178, and takeout-double:45 went
  −142 → −140.
- **Lines:** only rule line numbers moved (rebids :1431 → :1434).
- **Regenerated in the run directory:** `early-diffs.jsonl` and `.md`
  (4,893 boards, −7,498), plus `families.md` and `families.json`.

## 7. Where Rusty stops in a part score and BEN bids game (s2 run)

This analyses the 511 boards of the s2 run where Rusty's side played a part
score and BEN's side bid game on the same cards ("game vs part score", BEN
in game), worth **−1,633 IMPs**. It is read-only over the run's
`boards.jsonl`, done by `probes/tools/match_game_split.py` (new). The full
tables and examples are `game-split.md` and `game-split.json` in
`.rbb-cache/match/s2-bottom6fb5082-meanings-vs-ben-pavlicek-5000000-10k/`.

**What the boards look like.** BEN's game makes at double dummy on
**62.6%**. The decisive side holds 22.9 HCP on average (median 23). The
longest combined fit is mostly 8–10 cards.

**No strain errors here, by construction.** Every board is in the same strain
at both tables: match.py's kind needs the same side and strain, and a
different strain counts under "strain". So "missed fit/strain" cannot occur
among these boards, and the classes describe where the part score was
decided:

| class | boards | IMPs | BEN's game makes |
|---|---|---|---|
| competitive, they opened (the decisive side defended, or they preempted first) | 191 | −743 | 68.6% |
| competitive, we opened (they bid over our opening) | 145 | −562 | 67.6% |
| threshold (uncontested, stopped below game in the strain) | 175 | −328 | 52.0% |

**Contested auctions are four fifths of the loss** (336 boards, −1,305), and
there BEN's games make more often (68%) than in uncontested ones (52%).

The uncontested families, by IMPs:

| family | boards | IMPs | BEN makes | HCP mean / median |
|---|---|---|---|---|
| 1m opening | 49 | −155 | 59% | 24.2 / 24 |
| 1M, major raise | 31 | −56 | 55% | 21.9 / 22 |
| 1M, responder no raise | 43 | −51 | 44% | 22.6 / 23 |
| other (2♣, preempts) | 12 | −40 | 67% | 21.2 / 21 |
| NT opening (1NT, 2NT) | 40 | −26 | 45% | 23.4 / 24 |

After step 2 the major raises are a small part of what remains. The
uncontested residue is spread thin, and BEN's games there make only about
half the time.

**Who made the first difference.**
- The decisive side made it on 388 boards (−1,239).
- Its opponents made it on 123 boards (−394). This is mostly an opening or
  overcall that BEN makes and Rusty doesn't, after which the other side
  bids its game into a different auction.

**Who decided, at Rusty's table:**
- opener bid the final part score: 263 boards, −751;
- responder bid it: 201, −749;
- opener passed an invitation: 37, −76;
- responder passed an invitation: 10, −57.

**Top groups** (family, who made the first difference, Rusty's rule):
1. Contested, other side, base:66 "No opening bid": 22 boards, −123. BEN
   opens (often a weak two) where Rusty passes, and Rusty's side then
   stops below game in the contested auction.
2. Contested, other side, overcalls:500 "No overcall": 16 boards, −64.
   BEN's overcall or double moves the opponents into a game Rusty's
   opponents don't reach.
3. Contested, decisive side, advances:602 "No further bid": 11 boards,
   −61. Advancer passes a part score where BEN raises to game.
4. Contested, decisive side, total-tricks:97 "Competes: to play": 8
   boards, −60, and BEN's game makes on all 8. Example, board 6650: over
   partner's weak 2♥ and their 3♣, W holds KJ32.QJ7.KQT7.AQ (21 HCP) and
   Rusty bids 3♥ "competes: to play". BEN bids 4♣ (a limit raise or
   better) and plays 4♥, which makes 11 tricks. This looks like a rule
   ordering problem: the to-play competitive raise takes a hand far too
   strong for it.
5. Contested, decisive side, base:63 (1♣ opening): 10 boards, −56. BEN
   opens 1NT on hands Rusty opens 1♣.

These five groups total −364 of −1,633. The rest is a long tail; no group
below them exceeds −40.

**Reading.**
- What is left of the game gap after step 2 is mostly competitive: −1,305
  contested against −328 uncontested.
- The competitive groups point at:
  - the total-tricks "to play" raise with game-going strength;
  - advancer's pass;
  - the opening and overcall style already at the top of the work queue,
    which changes the auction the game decision is made in.
- The uncontested threshold residue is −328 on 175 boards, and BEN's games
  there make only 52%. That leaves little room for a further across-the-board
  threshold cut.

## 8. Rebalance step 3: competitive judgment

**The changes:**
- a defender rebids his long suit when outbid;
- opener's free rebid after partner passed needs 17+ at the three level
  not vulnerable, and 15+ at the two level vulnerable;
- a takeout double of a major while holding three of theirs needs 15;
- 1NT over their one-level overcall is 8–10;
- game opposite a weak two over their three-level bid with 18+ (the
  total-tricks:97 fix).

On the random 100k the main session measured +1,935 contract and −191
doubling over 2,728 boards.

**Setup:**
- **Pack:** `origin/bottom-review` at **bec1245**
  (`bec1245ad6fed629a93d63a4c80835cbaac99a80`). It fast-forwards 6fb5082 by
  15 commits and is the branch head, in a fresh clone at
  `target/pack/bottom-review-bec1245`, rule language 2.
- **Engine:** rbb freak-patterns 4baebb2, which changes only
  docs/BIDDING-MODEL.md over 2d1e26c (6 commits). So the 2d1e26c binary was
  reused.
- **Run:** the same 10,000 deals, in
  `s3-bottombec1245-meanings-vs-ben-pavlicek-5000000-10k`. Wall time
  8,350 s.

**Result: −1.232 IMPs a board (95% −1.338 .. −1.126)**, against −1.245 at
s2; MP 42.4% (was 42.2%).
- **Paired against s2: +0.013 a board (95% −0.004 .. +0.029).** Even boards
  +0.015, odd +0.011.
- **286 boards changed, worth +128 IMPs** (+0.45 a changed board, 95% −0.13
  .. +1.03).
- This is the largest of the rebalance steps against BEN so far. It points
  the same way as the 100k but is still inside noise at 10,000 boards.

**Kinds, s2 → s3:**

| kind | s2 | s3 | change |
|---|---|---|---|
| declaring side | −5,200 (2,262) | −5,060 (2,255) | **+140** |
| strain | −3,311 | −3,286 | +25 |
| doubling only | −84 | −65 | +19 |
| slam vs game or less | −1,326 | −1,311 | +15 |
| same contract, other hand | −27 | −14 | +13 |
| level within tier | −454 | −473 | −19 |
| game vs part score | −2,050 (820) | −2,115 (834) | **−65** |

**Declaring side, by which pair declares at both tables** (boards and IMPs
to Rusty):

| | s2 | s3 | change |
|---|---|---|---|
| BEN's pair declares at both tables (Rusty's pair is outbid, or defends both) | 1,758, −4,131 | 1,767, −4,024 | **+107** |
| Rusty's pair declares at both tables | 440, −920 | 424, −887 | +33 |
| passed out at one table | 64, −149 | 64, −149 | 0 |

**Errors a board** (both tables together):

| | contract | doubling |
|---|---|---|
| Rusty, s2 → s3 | 5.272 → **5.259** | 1.277 → 1.286 |
| BEN, s2 → s3 | 4.439 → 4.452 | 0.853 → 0.845 |

Rusty's contract errors fell. Its doubling errors rose slightly (+0.009),
in line with the 100k's −191 doubling.

**The 336 contested game boards from §7, same boards, s2 → s3:**

| | boards | s2 | s3 |
|---|---|---|---|
| competitive, they opened | 191 | −743 | −728 |
| competitive, we opened | 145 | −562 | −559 |
| all contested | 336 | −1,305 | −1,287 (+18) |
| total-tricks:97 "competes: to play" | 8 | −60 | **−50** |
| advances:602 "no further bid" | 11 | −61 | −61 |
| takeout-double:95 | 4 | −36 | −30 |
| base:66 (all first differences there) | 33 | −135 | −135 |
| overcalls:500 (all first differences there) | 24 | −90 | −91 |

- **The total-tricks:97 fix recovered 10 of its 60 IMPs.**
- **advances:602 is untouched.**
- **base:66 and overcalls:500** are opening and overcall style, which this
  step does not address, and are unchanged.
- **The game gap grew:** the s3 game split has 522 boards at −1,700 (s2:
  511, −1,633). Part of that is reclassification. 16 boards moved from
  "declaring side" to "game vs part score", and they gained +31 IMPs on
  the way: Rusty's pair now declares on the same side as BEN, but below
  game.

**Early diffs and the work queue:**
- **First differences:** 4,893 → 4,881 boards now first differ in calls 1–4
  (58.1%), and their IMPs went from −7,498 to −7,409 (+89).
- **base:66:** −587 → −573.
- **overcalls:500 over 1m:** −426 → −409, and its contract errors now
  favour Rusty's pass by +112.
- **overcalls:500 over 1M** grew from 123 boards (−178) to **154 (−216)**,
  with errors B−A 0. This is the new 15-point floor for a takeout double of
  a major with three of theirs. Rusty now passes where BEN doubles
  (Pass→X on 42 boards), and the yardstick calls that even, but it costs
  38 IMPs. This trade is worth a look in step 4.
- **Line numbers moved:** advances:602 → :641 (−141) and rebids:1434 →
  :1465 (−139).
- **Regenerated in the run directory:** `early-diffs.jsonl` and `.md`
  (4,881 boards, −7,409), `families.md` and `families.json`, and
  `game-split.md` and `.json`.

## 9. Rebalance step 4: slam entry

**The changes:**
- a 4m raise agrees the minor in a game force;
- Drury continuations over 3M;
- keycard facing a limited partner, on partner's floor;
- minor transfers carry slam hands;
- 2♣–2♦–3m shows a five-card major;
- a narrow 6NT/7NT on 33/37.

On the random 100k the main session measured +1,897 contract and +1,820 par
over 831 boards.

**Setup:**
- **Pack:** `origin/bottom-review` at **e9db7de**
  (`e9db7de90b04ab33c321171fd6607f0d69607926`, the rebal-slam merge). It
  includes 2c25f78, fast-forwards bec1245 by 15 commits, and is the branch
  head. Fresh clone at `target/pack/bottom-review-e9db7de`, rule language 2.
- **Engine:** rbb freak-patterns 4dec00f, which changes only
  docs/BIDDING-MODEL.md over 2d1e26c (7 commits). So the 2d1e26c binary was
  reused.
- **Run:** the same 10,000 deals, in
  `s4-bottome9db7de-meanings-vs-ben-pavlicek-5000000-10k`. Wall time
  8,308 s.

**Result: −1.213 IMPs a board (95% −1.319 .. −1.108)**, against −1.232 at
s3; MP 42.4%.
- **Paired against s3: +0.019 a board (95% +0.001 .. +0.037).** Even and odd
  boards are both +0.019. **This is the first rebalance step whose interval
  clears zero against BEN.**
- **71 boards changed, worth +190 IMPs** (+2.68 a changed board, 95% +0.24
  .. +5.12).
- **Rusty's contract errors:** 5.259 → 5.250 a board; doubling unchanged at
  1.286.

**Kinds, s3 → s4:**

| kind | s3 | s4 | change |
|---|---|---|---|
| slam vs game or less | −1,311 (337) | −1,203 (327) | **+108** |
| strain | −3,286 | −3,226 | +60 |
| level within tier | −473 | −459 | +14 |
| game vs part score | −2,115 | −2,107 | +8 |
| declaring side | −5,060 | −5,060 | 0 |
| doubling only | −65 | −65 | 0 |
| same contract, other hand | −14 | −14 | 0 |

**Slam, both ways** (boards, IMPs to Rusty, and how often the slam makes at
DD):

| | s3 | s4 |
|---|---|---|
| Rusty short of a slam BEN bid | 242, −1,214; BEN's slam makes 165 (68%) | **227, −1,102**; makes 153 (67%) |
| Rusty in slam, BEN in game or less | 95, −97; Rusty's slam makes 43 (45%) | 100, −101; makes 45 (45%) |

**On the 71 changed boards:**
- **New slams:** Rusty's side now bids a slam at 36 tables. 23 make at DD
  and 13 fail; those boards together gained +197 IMPs.
- **Grand slams:** 4 of the new slams are grands, and all 4 make.
- **Dropped slams:** Rusty gave up a slam at 6 tables, 2 that made and 4
  that failed; those boards gained +26 IMPs.
- **5-level overshoots:** Rusty's side plays 5♥, 5♠ or 5NT at 75 tables in
  both runs. Those going down rose from 32 to 33. On the changed boards, 2
  new failing 5-level contracts cost −18 IMPs. The game kind also shows 2
  making games Rusty no longer stops in (−21), probably the same boards.
  That is the keycard overshoot the coordinator asked about, and it is
  small next to the slam gain.

**Game kind:** −2,115 → −2,107 (+8).
- Rusty part score, BEN game: unchanged at 522 boards, −1,700.
- Rusty game, BEN part score: 312, −415 → 311, −407.

**Early diffs and the work queue:**
- **First differences:** 4,878 boards now first differ in calls 1–4 (was
  4,881), 58.0%. Their IMPs went from −7,409 to −7,374 (+35).
- **The top of the queue is the same lower-level style list:**
  - base:66 in seat 1: −573 → −596 on the same 300 boards, because their
    later auctions changed;
  - overcalls:500 over 1m: −409 → −420;
  - overcalls:500 over 1M: unchanged at −216;
  - advances:641 and rebids:1465 are unchanged;
  - rebids:1463 (−118) is now in the top ten.
- **Regenerated in the run directory:** `early-diffs.jsonl` and `.md`
  (4,878 boards, −7,374), `families.md` and `families.json`, and
  `game-split.md` and `.json` (522 boards, −1,700, unchanged).

## 10. Rebalance step 5 (doubling) and the rebalance summary

### Step 5: three new penalty doubles

**The change:** three new penalty doubles in `competitive/penalty-doubles`:
- their uncontested game, doubled on trump tricks alone (lines 282–297);
- a trump stack at the two level (lines 257–267);
- their two-level part score when our side has 21+ HCP known (lines 231–246).

On the random 100k the main session measured +889 doubling, +4 contract and
−1,213 par over 522 boards.

**Setup:**
- **Pack:** `origin/bottom-review` at **c092e68**, which fast-forwards
  e9db7de by 5 commits. Fresh clone at `target/pack/bottom-review-c092e68`,
  rule language 2.
- **Engine:** rbb freak-patterns e18d17d changes only docs/BIDDING-MODEL.md
  over 2d1e26c, so the 2d1e26c binary was reused.
- **Run:** the same 10,000 deals, in
  `s5-bottomc092e68-meanings-vs-ben-pavlicek-5000000-10k`. Wall time
  8,382 s.

**Result: −1.216 IMPs a board (95% −1.322 .. −1.111)**, against −1.213 at
s4; MP 42.4%.
- **Paired against s4: −0.003 a board (95% −0.012 .. +0.006)**, with even
  boards −0.011 and odd boards +0.005. The step is flat against BEN.
- **67 boards changed, worth −30 IMPs.**
- **Kinds on the changed boards (s5's kind):**

  | kind | boards | IMPs |
  |---|---|---|
  | doubling only | 19 | +40 |
  | strain | 19 | −34 |
  | declaring side | 10 | −22 |
  | same contract | 7 | −11 |
  | slam | 8 | −3 |
  | level | 4 | 0 |

- **Errors a board, both tables:**

  | side | contract | doubling |
  |---|---|---|
  | Rusty | 5.250 → 5.250 | 1.286 → 1.285 |
  | BEN | 4.454 → 4.453 | 0.847 → 0.847 |

**The new doubles.** All 67 new doubles by Rusty's side on changed boards
come from these rules:

| rule | doubles | BEN's response | their contract set / made | IMPs |
|---|---|---|---|---|
| their game, trump tricks (282 ♠, 287 ♥, 292 ♦, 297 ♣) | 54 | pass 29, ran 22, redoubled 3 | 26 / 28 | −25 |
| trump stack (257 ♠, 262 ♥, 267 ♦) | 10 | pass 9, ran 1 | 7 / 3 | 0 |
| two-level part score, the balance is ours (231 ♠) | 3 | pass 2, ran 1 | 2 / 1 | −5 |

The per-board list (rule, contract and level, set or made at DD, BEN's
response, IMPs) is in `new-doubles.json` in the run directory.

**The game double misfires on artificial calls.** 19 of the 54 game
doubles are of a call BEN explained as artificial:
- 15 keycard replies at the five level (5♣, 5♦, 5♥, 5♠);
- 2 cue bids at the four level;
- one 4♥ keycard reply and one king ask.

`natural_theirs(x)` checks the strain of their last bid and their fit in it,
not that the bid was natural, and `they.game_reached` counts 5♥ as game.
BEN simply continues: it ran on 18 of the 19 and redoubled once. Most are
worth 0, but the double changed BEN's slam decision on five boards: 6066
(−13), 6800 (−13), 5727 (−11), 4646 (−3) and 7645 (+12). Net −28 IMPs.

**The natural game doubles, 35 of them, gain +3 IMPs:**
- BEN passed 29, ran 4 and redoubled 2.
- **Of the 29 doubles left in, 18 set the game and 11 made.** Those 29
  boards net +5 IMPs.
- **The 11 doubles of a making contract:** boards 476, 932, 1094, 1999,
  3553, 4041, 4676, 5976, 6418, 7878 and 8070, all 4♥X, 4♠X or 5♣X making
  exactly or with an overtrick.
  - Most cost 4–6 IMPs.
  - 7878 cost −15: the double stopped BEN at 4♥X making, where it had gone
    on to 5♥ before and gone down.
- Redoubles: 5484, 4♥XX making (−3), and 5261 (BEN redoubled then bid a
  failing 6♥, 0).

**Two-level doubles, 13 of them, −5 IMPs:**
- **Trump stack:** 10 doubles, 0 net.
  - 2♦X is set all 4 times (+17).
  - 2♠X made twice for −14 and −10 (boards 4322, 7234).
- **Part score, 21+:** 3 doubles, −5. 2♠X made on board 6315 (−9).

**Why the 100k gain does not show here.** On the 100k the opponents are Rusty;
against BEN:
- BEN stays in only 29 of 35 natural game doubles.
- Of those it stays in, 38% make, so the double is right only a little more
  often than wrong.
- The artificial-call misfires take back what the natural doubles gain.

**Suggested follow-up (pack, not done here):** require their last bid to be
natural for the game double, for example by excluding an alerted or
artificial last bid. Re-measure the natural-only trump-tricks double after
that; at +3 on 35 here it is break-even against BEN.

**Elsewhere s5 matches s4:**
- **Slams:** Rusty short of BEN's slam stays at 227 boards, −1,102. Rusty
  in slam with BEN in game or less: 100, −101 → 99, −115.
- **Game split:** unchanged at 522 boards, −1,700.
- **Early diffs:** 4,878 → 4,880 boards, −7,374 → −7,379.
- **Families:** the top of the queue is unchanged.
- **Regenerated in the run directory:** `early-diffs.jsonl` and `.md`,
  `families.md` and `.json`, `game-split.md` and `.json`, and
  `new-doubles.json`.

### Rebalance summary, ck2 → s5

**Per step** (paired, the same 10,000 deals, IMPs a board to Rusty):

| step | pack | paired IMPs a board (95%) | boards changed | IMPs | main kind moved |
|---|---|---|---|---|---|
| s1p1: six-card major before NT | 07028bb | +0.006 (−0.004 .. +0.016) | 51 | +64 | strain +109 |
| s2: game thresholds after a major raise | 6fb5082 | +0.005 (−0.004 .. +0.014) | 51 | +47 | game +51 |
| s3: competitive judgment | bec1245 | +0.013 (−0.004 .. +0.029) | 286 | +128 | declaring side +140, game −65 |
| s4: slam entry | e9db7de | **+0.019 (+0.001 .. +0.037)** | 71 | +190 | slam +108 |
| s5: penalty doubles | c092e68 | −0.003 (−0.012 .. +0.006) | 67 | −30 | doubling +40, strain −34 |

**Cumulative:**

| | ck2 (2078ae6) | s5 (c092e68) | original (11-28) |
|---|---|---|---|
| IMPs a board (95%) | −1.256 (−1.363 .. −1.150) | **−1.216 (−1.322 .. −1.111)** | −1.332 (−1.439 .. −1.225) |
| MP | 42.2% | 42.4% | 41.7% |
| Rusty contract / doubling errors | 5.279 / 1.278 | 5.250 / 1.285 | 5.306 / 1.336 |
| BEN contract / doubling errors | 4.440 / 0.845 | 4.453 / 0.847 | 4.463 / 0.841 |
| boards first differing in calls 1–4 | 4,893 | 4,880 | 4,880 |

- **Paired ck2 → s5: +0.040 a board (95% +0.011 .. +0.069)**, 517 boards
  changed, +399 IMPs. The five steps together clear zero.
- **Paired original → s5: +0.115 a board (95% +0.065 .. +0.166)**, 1,841
  boards changed, +1,154 IMPs, MP 41.7% → 42.4%.

**Kinds over all 10,000 boards, IMPs to Rusty:**

| kind | original | ck2 | s5 | ck2 → s5 | original → s5 |
|---|---|---|---|---|---|
| declaring side | −5,744 | −5,209 | −5,082 | +127 | +662 |
| strain | −4,041 | −3,420 | −3,253 | +167 | +788 |
| game vs part score | −1,795 | −2,078 | −2,107 | −29 | −312 |
| slam vs game or less | −1,223 | −1,300 | −1,217 | +83 | +6 |
| level within tier | −436 | −448 | −466 | −18 | −30 |
| doubling only | −71 | −79 | −25 | +54 | +46 |
| same contract, other hand | −8 | −29 | −14 | +15 | −6 |

**What's left: −12,164 IMPs over 10,000 boards.**

- **Early differences:** calls 1–4 cover 4,880 boards and −7,379 IMPs,
  about 60% of the loss. The top ten (family, rule), from `families.md`:

  | family | Rusty's rule | boards | IMPs | errors B−A | top call pairs (Rusty → BEN) |
  |---|---|---|---|---|---|
  | opening seat 1 | base:66 | 300 | −593 | −96 | Pass→1♦ 48, Pass→2♠ 43, Pass→1♥ 41 |
  | they opened 1m, defender | overcalls:500 | 361 | −413 | +112 | Pass→1♥ 105, Pass→1♠ 99, Pass→1♦ 48 |
  | opening seat 2 | base:66 | 114 | −253 | −34 | Pass→1♥ 19, Pass→1♦ 17, Pass→1♠ 15 |
  | they opened 1M, defender | overcalls:500 | 154 | −213 | 0 | Pass→X 42, Pass→1♠ 41, Pass→2♣ 19 |
  | they opened 1m, overcaller, contested | advances:641 | 55 | −141 | −62 | Pass→3♥ 7, Pass→X 7, Pass→2♠ 6 |
  | we opened 1M, opener, contested | rebids:1465 | 41 | −139 | −18 | Pass→2♣ 9, Pass→2♦ 9, Pass→3♣ 5 |
  | opening seat 1 | base:60 | 129 | −120 | −21 | 1♦→1NT 68, 1♦→Pass 45, 1♦→2NT 12 |
  | we opened 1M, responder, contested | after-interference:272 | 38 | −120 | −83 | X→Pass 11, X→3♣ 6, X→3♥ 5 |
  | opening seat 2 | base:63 | 69 | −118 | −58 | 1♣→1NT 37, 1♣→Pass 18, 1♣→2NT 13 |
  | we opened 1M, opener, contested | rebids:1463 | 35 | −118 | −48 | Pass→2♠ 8, Pass→X 7, Pass→2♦ 5 |

  The top four are the lower-level style list: opening light in first and
  second seat, and overcalling at the one level over their 1m and 1M. On
  overcalls:500 over 1m, BEN's own errors are the larger (errors B−A
  +112), so part of that loss is BEN's style paying off at the table
  rather than a Rusty error.
- **Game split:** Rusty in a part score where BEN bids game is 522 boards,
  −1,700, unchanged since s2.
  - 346 boards (−1,374) are contested: 205 where they opened, 141 where
    we opened.
  - 176 are threshold boards.
  - BEN's game makes at DD 63%.
- **Slam short:** Rusty short of BEN's slam is 227 boards, −1,102; BEN's
  slam makes on 153 of them (67%). This was −1,214 on 242 boards before
  s4.

## 11. Step 5 fix: no penalty double of an artificial bid

**The change:** the step 5 doubles now need their last bid to be natural,
through `natural_last(x)`. This covers the line-231 part-score double, the
trump stack and the game double.

**Setup:**
- **Pack:** bridge-common-conventions **b31756a** on `rebal-double-fix`
  ("Step 5 doubles: not over an artificial bid"). It is one commit over
  c092e68. Fresh clone at `target/pack/dblfix-b31756a`, checked out at
  exactly b31756a, without the later a519eee and 82b2ac7. Rule language 2.
- **Engine:** rbb freak-patterns e18d17d is still docs-only over 2d1e26c,
  so the 2d1e26c binary was reused.
- **Run:** the same 10,000 deals, in
  `s6-dblfixb31756a-meanings-vs-ben-pavlicek-5000000-10k`. Wall time
  8,360 s.

**Result: −1.214 IMPs a board (95% −1.320 .. −1.108)**; MP 42.4%.
- **Paired against s5: +0.003 a board (95% −0.002 .. +0.008).** Even boards
  are +0.006 and odd boards −0.000.
- **19 boards changed, worth +28 IMPs.** On the changed boards, strain is
  +17 on 6 and slam +11 on 8.
- **Errors a board:**

  | side | contract | doubling |
  |---|---|---|
  | Rusty | 5.250 → 5.250 | 1.285 → 1.285 |
  | BEN | 4.453 → 4.454 | 0.847 → 0.847 |

**The changed boards.** Each is a double that s5 made and s6 no longer
makes, except board 3393.

| board | s5 double | s6 | contract change | IMPs |
|---|---|---|---|---|
| 1823 | 5♥ keycard reply | none | 6♠ both | 0 |
| 1879 | 5♣ keycard reply | none | 6♥ both | 0 |
| 2726 | 5♣ keycard reply | none | 6♠ both | 0 |
| 3224 | 5♥ keycard reply | none | 6♣ both | 0 |
| 3393 | 5♦ keycard reply | **6♦, a queen-ask answer** | 6♥ both | 0 |
| 4018 | 5♣ keycard reply | none | 6♥ both | 0 |
| 4646 | 5♦ keycard reply | none | 5NT → 5♦ | +3 |
| 4674 | 5♥ keycard reply | none | 5♠ both | 0 |
| 4998 | 5♥ queen ask | none | 6♠ both | 0 |
| 5261 | 5♦ queen ask | none | 6♥ both | 0 |
| 5311 | 5♣ keycard reply | none | 6♥ both | 0 |
| 5550 | 5♣ keycard reply | none | 6♠ both | 0 |
| 5727 | 5♣ king ask | none | 6NT → 5NT (12 tricks) | +11 |
| 6066 | 5♥ keycard reply | none | 5♠ → 6♠ making | +13 |
| 6800 | 5♠ keycard reply | none | 6NT → 5♠ | +13 |
| 7326 | 5♦ keycard reply | none | 5♠ both | 0 |
| 7645 | 5♦ keycard reply | none | 5♠ → 6♠ making | −12 |
| 8874 | 5♥ keycard reply | none | 6♠ both | 0 |
| 9554 | 4♥ keycard reply | none | 6NT both | 0 |

The five boards where the s5 double changed BEN's slam decision all
reverse: 4646, 5727, 6066, 6800 and 7645, +28 together. That is s5's −28
returned.

**Correction to §10.** §10 counted 19 artificial-call doubles by looking for
"Artificial" in BEN's explanation. BEN explains a queen ask as "Forcing"
without "Artificial", so two more were missed: 4998 and 5261, both queen
asks. s5 therefore made 21 doubles of artificial calls, not 19, and 33
natural game doubles, not 35. Neither of the two changed the result.

**Are the artificial doubles gone? 17 of the 21 are.** Rusty's side still
doubles an artificial call on four boards:

| board | doubled call | BEN's meaning | what happens | IMPs |
|---|---|---|---|---|
| 542 | 4♥ in 1♣–1♥–2♠–4♣–4♦–4♥ | cue bid by opener; responder bid 1♥ | BEN goes on to 6♣, set | +11, unchanged |
| 8528 | 4♥ in 1NT–2♣–2♦–3♥–3♠–4♦–4♥ | cue bid by opener; responder bid 3♥ | BEN runs to 4♠, set | 0, unchanged |
| 7712 | 5♠ in 1♥–1♠–2♥–4NT–5♦–5♠ | queen ask, in the asker's own suit | BEN bids 6♥, set | +13, unchanged |
| 3393 | 6♦ in …4NT–5♦–5♠–6♦ | queen-ask answer, "♥Q and ♦K" | BEN bids 6♥, making | 0; new in s6 (s5 doubled 5♦) |

**Why these four get through.** `natural_last(x)` (line 75) has two
branches:
- the direct seat: the suit is one their last bidder has named, and the
  call is not an answer to 4NT or 5NT;
- the passed-round seat: the suit is one the other opponent has named.

It does not catch:
- a cue bid or queen ask in a suit their side named earlier (542, 8528,
  7712);
- an answer to a queen ask, which follows 5♠ rather than 4NT (3393).

None of the four costs anything here. A rule fix would be to check that
their last call was not alerted or artificial, rather than inferring
naturalness from the suit. The other route is that `rho.named(x)` ignores
cue-bid and asking rounds.

**New doubles, s5 → s6:** one, on board 3393: 6♦X (game, rule 302), BEN
ran to 6♥, which made; 0 IMPs. The list is in
`new-doubles.json` in the s6 run directory.

**Elsewhere s6 matches s5:**
- **Slams:** Rusty short of BEN's slam stays at 227 boards, −1,102. Rusty
  in slam with BEN in game or less: 99, −115 → 100, −104.
- **Game split:** unchanged at 522 boards, −1,700.
- **Early diffs:** 4,880 boards, now −7,391 IMPs.
- **Families:** the top ten is unchanged.
- **Regenerated in the s6 run directory:** early diffs, families and game
  split.

**Cumulative, with s6:**

| | IMPs a board (95%) | MP | paired gain a board (95%) | boards changed | IMPs |
|---|---|---|---|---|---|
| original (11-28) | −1.332 (−1.439 .. −1.225) | 41.7% | | | |
| ck2 | −1.256 (−1.363 .. −1.150) | 42.2% | | | |
| s6 | **−1.214 (−1.320 .. −1.108)** | 42.4% | | | |
| ck2 → s6 | | | **+0.043 (+0.014 .. +0.071)** | 500 | +427 |
| original → s6 | | | **+0.118 (+0.068 .. +0.168)** | 1,827 | +1,182 |

Kinds over all boards, s5 → s6: strain −3,253 → −3,236 and slam −1,217 →
−1,206. Every other kind is unchanged.

## 12. Vulnerable preempts on one top honour

**The change, all in `base/preempts.bid`:** when vulnerable, a weak two or a
three-level major preempt now opens with a good suit, or with one of A, K
or Q in the suit and 6+ HCP. It aims at the openings where Rusty passed and
BEN preempted.

On the random 100k the main session measured the opening side's contract
errors 241 IMPs better, with both halves agreeing.

**Setup:**
- **Pack:** bridge-common-conventions **d093193** on `preempt-floor`. It is
  based on bottom-review dd73167, which is b31756a plus notes only. Fresh
  clone at `target/pack/preempt-d093193`, checked out at exactly d093193.
  Rule language 2.
- **Engine:** rbb freak-patterns e18d17d is still docs-only over 2d1e26c,
  so the 2d1e26c binary was reused.
- **Run:** the same 10,000 deals, in
  `s7-preemptd093193-meanings-vs-ben-pavlicek-5000000-10k`. Wall time
  8,309 s.

**Result: −1.201 IMPs a board (95% −1.307 .. −1.095)**; MP 42.5%.
- **Paired against s6: +0.013 a board (95% −0.001 .. +0.026).** Even boards
  are +0.008 and odd boards +0.017: both halves gain.
- **145 boards changed, worth +126 IMPs.** Every changed board starts at an
  opening preempt by Rusty's side.
- **Errors a board:**

  | side | contract | doubling |
  |---|---|---|
  | Rusty | 5.250 → 5.245 | 1.285 → 1.285 |
  | BEN | 4.454 → 4.465 | 0.847 → 0.845 |

  BEN's contract errors grow by more than Rusty's shrink: the preempts
  push BEN into worse contracts.
- **Kinds on the changed boards (s7's kind):**

  | kind | boards | IMPs |
  |---|---|---|
  | same contract | 62 | +72 |
  | declaring side | 24 | +41 |
  | doubling only | 5 | +21 |
  | level | 10 | +17 |
  | slam | 3 | 0 |
  | declaring hand | 2 | −1 |
  | game | 11 | −4 |
  | strain | 28 | −20 |

**The changed boards by kind of preempt.** "Our side declares" counts the
tables where the preempting side ends up declaring, made or down at DD.

| preempt | Rusty before | tables (boards) | IMPs | our side declares: made / down | doubled |
|---|---|---|---|---|---|
| weak two (2♦ 38, 2♥ 31, 2♠ 36) | Pass | 105 | +56 | 44: 27 / 17 | 6 |
| weak two 2♦ | 1♦ | 5 | +4 | 1: 1 / 0 | 0 |
| weak two 2♥ | 1♥ | 8 | 0 | 5: 4 / 1 | 0 |
| weak two 2♠ | 1♠ | 11 | +21 | 7: 4 / 3 | 0 |
| **all weak twos** | | **129** | **+81** | 57: 36 / 21 | 6 |
| three-level (3♥ 8, 3♠ 8) | Pass | 16 | +45 | 8: 4 / 4 | 0 |

- **Weak twos instead of a one-level opening:** 24 tables open a weak two
  where s6 opened at the one level, worth +25 together.
- **Doubled preempts:** 6, all going down, −4 IMPs net:
  - 250: 2♥X, 4 tricks, −9;
  - 266: 2♠ then 4♠X, 9 tricks, −8;
  - 1218: 2♦X, 5 tricks, 0;
  - 3052: 2♥X, 7 tricks, +6;
  - 6916: 3♥X, 7 tricks, +3;
  - 7773: 2♦X, 6 tricks, +4.

  Several are cheap sacrifices against their game.
- **Non-vulnerable positions:** none of the 145 new preempts is
  non-vulnerable.

**The early-diff rows it aims at.** The coordinator's figure was 203 rows
(−480). I counted the s6 early differences in an unopened auction where
Rusty passed and BEN preempted:
- 291 rows (−601) with weak twos and all three-level preempts;
- 202 rows (−339) with weak twos only;
- **151 rows (−378) for the change's target**: vulnerable, with BEN opening
  2♦, 2♥, 2♠, 3♥ or 3♠.

| | rows | gone in s7 | those boards, s6 → s7 | all the rows' boards, s6 → s7 |
|---|---|---|---|---|
| target (vulnerable 2♦/2♥/2♠/3♥/3♠) | 151 | **105** | −293 → −198 (+95) | −378 → −283 (+95) |

- **What replaced them:** every gone row is one where Rusty now makes BEN's
  call: 2♦ 33, 2♠ 31, 2♥ 25, 3♥ 8, 3♠ 8.
- 46 target rows remain.
- No non-vulnerable row changed.

**Elsewhere:**
- **Early diffs:** 4,880 → 4,812 boards first differing in calls 1–4;
  −7,391 → −7,151 IMPs.
- **Work queue:**
  - base:66 in seat 1: 300 boards, −593 → 229 boards, −403;
  - base:66 in seat 2: 114, −253 → 82, −150;
  - overcalls:500 over 1m (−413) now tops the queue.
- **Game split:** 522, −1,700 → 521, −1,737. The game kind lost 27 IMPs, on
  boards where the preempt kept Rusty's side out of a game BEN bid.
- **Slams:** Rusty short of BEN's slam is unchanged at 227 boards, −1,102.
  Rusty in slam with BEN in game or less: 100, −104 → 98, −78.
- **Regenerated in the s7 run directory:** early diffs, families and game
  split.

**Cumulative, with s7:**

| | IMPs a board (95%) | MP | paired gain a board (95%) | boards changed | IMPs |
|---|---|---|---|---|---|
| original (11-28) | −1.332 (−1.439 .. −1.225) | 41.7% | | | |
| ck2 | −1.256 (−1.363 .. −1.150) | 42.2% | | | |
| s7 | **−1.201 (−1.307 .. −1.095)** | 42.5% | | | |
| ck2 → s7 | | | **+0.055 (+0.023 .. +0.087)** | 642 | +553 |
| original → s7 | | | **+0.131 (+0.079 .. +0.183)** | 1,955 | +1,308 |

Kinds over all boards, s6 → s7:

| kind | s6 | s7 | change |
|---|---|---|---|
| declaring side | −5,082 | −4,941 | +141 |
| slam | −1,206 | −1,180 | +26 |
| strain | −3,236 | −3,232 | +4 |
| doubling only | −25 | −42 | −17 |
| game | −2,107 | −2,134 | −27 |

## 13. Fourth seat: a normal opening opens

**The change:** the Rule-of-15 pass in fourth seat now applies only below the
normal opening floor (Cohen), so a hand with a normal opening opens in fourth
seat. It aims at 27 early-diff rows where Rusty passed by base:84 (−82).

On the random 100k the main session measured +291, with both halves
agreeing.

**Setup:**
- **Pack:** bridge-common-conventions **bba8707** on `open-fourth-4m`.
  - Fresh clone at `target/pack/open4-bba8707`, checked out at exactly
    bba8707.
  - Its base, bottom-review f7bc07a, is s7 (d093193) plus `last_artificial`
    in the step 5 doubles and the `third_fourth_light` field (off by
    default).
  - The next commit, 36099b5, does not affect 21GF-GIB and was not run.
  - Rule language 2.
- **Engine:** a new release binary built in this worktree with
  `./dev-build.sh build --release -p rbb-cli`, through cpu-gate.
  - It was built from ben-checkpoint 7a08388, a merge of
    origin/freak-patterns at **55620ab**. Its crates, Cargo.toml and
    Cargo.lock are identical to 55620ab.
  - The engine change over 2d1e26c is the term `last_artificial` (8aef66e,
    55620ab), which the pack needs.
  - The old binary is kept at `target/rbb-2d1e26c`.
- **Run:** the same 10,000 deals, in
  `s8-open4bba8707-meanings-vs-ben-pavlicek-5000000-10k`. Wall time
  8,349 s.

**Result: −1.193 IMPs a board (95% −1.299 .. −1.088)**; MP 42.6%.
- **Paired against s7: +0.008 a board (95% +0.003 .. +0.013).** Even and
  odd boards are both +0.008. The interval clears zero.
- **34 boards changed, worth +79 IMPs.**
- **Errors a board:**

  | side | contract | doubling |
  |---|---|---|
  | Rusty | 5.245 → 5.240 | 1.285 → 1.286 |
  | BEN | 4.465 → 4.466 | 0.845 → 0.847 |

**Where the first change is.** s7 → s8 mixes an engine change with two pack
changes, so each changed board is assigned by its first differing call:

| | boards | IMPs |
|---|---|---|
| (a) fourth-seat openings: base:84, or Rusty now opening in seat 4 | 30 | +79 |
| (b) the step 5 doubles (`competitive/penalty-doubles`, `last_artificial`) | 4 | 0 |
| (c) everything else, the engine-only estimate | **0** | 0 |

- **(b):** the four doubles of an artificial call that §11 left are gone:
  - 542: 4♥ cue bid;
  - 3393: 6♦ queen-ask answer;
  - 7712: 5♠ queen ask;
  - 8528: 4♥ cue bid.

  Rusty now passes on each. The contracts are the same and the IMPs
  unchanged.
- **(c):** no other board changed, so the 55620ab engine has no effect of
  its own here.

**The fourth-seat boards, by opening.** Every one was passed out at Rusty's
table in s7.

| s8 opening | boards | IMPs | opening side declares: made / down at DD | pass-out now a loss |
|---|---|---|---|---|
| 1♥ | 9 | +50 | 8: 7 / 1 | 1 |
| 1♣ | 7 | +2 | 7: 4 / 3 | 3 |
| 1♦ | 7 | +3 | 7: 4 / 3 | 3 |
| 2♦ | 4 | +12 | 4: 4 / 0 | 0 |
| 2♥ | 3 | +12 | 3: 3 / 0 | 0 |
| **all** | **30** | **+79** | 29: 22 / 7 | 7 |

- **The pass-outs that became a loss** are 7 boards, −20 together: six minor-suit openings and one 1♥, going one or two
  down in notrump or 2♥:
  - 74: 1♣, 2NT, 7 tricks, −3;
  - 1517: 1♦, 2NT, 7 tricks, −3;
  - 1944: 1♣, 1NT, 6 tricks, −2;
  - 7044: 1♦, 3NT, 7 tricks, −4;
  - 7110: 1♥, 2♥, 7 tricks, −1;
  - 8349: 1♣, 2NT, 6 tricks, −4;
  - 8612: 1♦, 1NT, 6 tricks, −3.
- **The gain is in the majors:** 1♥, 2♦ and 2♥ together give +74. 1♣ and
  1♦ break about even.

**The 27 base:84 rows:**
- **All 27 are gone as base:84 rows**, and their boards went from −82 to
  −28 (+54).
- 21 now match BEN's opening: 1♣ 7, 1♥ 7, 1♦ 6, 2♦ 1.
- 4 open differently from BEN: 2♥ where BEN opens 1♥ three times, and 2♦
  where BEN opens 1♦ once.
- 2 still pass by another rule, against BEN's 2♦ and 1♥.

**Elsewhere:**
- **Early diffs:** 4,812 → 4,791 boards first differing in calls 1–4;
  −7,151 → −7,051 IMPs.
- **Kinds over all boards, s7 → s8:** declaring side −4,941 → −4,851 (+90),
  strain −3,232 → −3,245 (−13), level +2; the rest unchanged.
- **Game split:** 521 → 523 boards, still −1,737.
- **Slams:** unchanged. Rusty short of BEN's slam is 227 boards, −1,102;
  Rusty in slam with BEN in game or less is 98, −78.
- **Regenerated in the s8 run directory:** early diffs, families and game
  split.

**Cumulative, with s8:**

| | IMPs a board (95%) | MP | paired gain a board (95%) | boards changed | IMPs |
|---|---|---|---|---|---|
| original (11-28) | −1.332 (−1.439 .. −1.225) | 41.7% | | | |
| ck2 | −1.256 (−1.363 .. −1.150) | 42.2% | | | |
| s8 | **−1.193 (−1.299 .. −1.088)** | 42.6% | | | |
| ck2 → s8 | | | **+0.063 (+0.031 .. +0.095)** | 668 | +632 |
| original → s8 | | | **+0.139 (+0.087 .. +0.191)** | 1,980 | +1,387 |

## Reproduce

    git worktree add <dir> origin/freak-patterns        # rbb 9576dd6
    ./dev-build.sh build --release -p rbb-cli
    git clone --branch bottom-review https://github.com/bridge-craftwork/bridge-common-conventions P   # 541067b
    M=.rbb-cache/match
    ./cpu-gate.sh python3 probes/tools/match.py --run $M/ck-bottom541067b-meanings-vs-ben-2000 \
        --a rusty:card=21GF-GIB,meanings,rules=P --pbn $M/rusty-vs-ben-2000/deals.pbn --workers 4 --resume
    ./cpu-gate.sh python3 probes/tools/match.py --run $M/ck-bottom541067b-meanings-vs-ben-pavlicek-5000000-10k \
        --a rusty:card=21GF-GIB,meanings,rules=P \
        --pbn $M/rusty-meanings-vs-ben-pavlicek-5000000-10k/deals.pbn --workers 4 --resume
    python3 probes/tools/match.py --run $M/rusty-meanings2-vs-ben-2000 --paired $M/ck-bottom541067b-meanings-vs-ben-2000
    python3 probes/tools/match.py --run $M/rusty-meanings-vs-ben-pavlicek-5000000-10k \
        --paired $M/ck-bottom541067b-meanings-vs-ben-pavlicek-5000000-10k
    python3 probes/tools/match_families.py $M/ck-bottom541067b-meanings-vs-ben-pavlicek-5000000-10k --early 4
