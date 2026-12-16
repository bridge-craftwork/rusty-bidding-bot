# Slam-odds benchmark: the scorer

What the benchmark measures and how a choice is scored, written so that another
implementation can reproduce the numbers from the files in [SCHEMA.md](SCHEMA.md).

## What it tests

It tests the slam odds functions on their own, without rules or an auction:

- Layer 1, `slam::odds`: the chances of 11+, 12+ and 13 tricks for a trump suit, from my
  hand and what is known of partner (`PartnerView` and the keycard weights, built by
  `slam::partner_view` from plain ranges, the same function `we.slam`, `we.grand` and
  `we.worth_*` use).
- Layer 2, `slam::worth`: whether six or seven is worth bidding.

Each is compared with a double-dummy truth for a fixed N/S pair: the 26 E/W cards dealt
again `n` times (100) under the case's E/W constraint, every deal solved.

## The test set

The deals are our own: dealer3, our seed (Rick 2026-12-15). The odds table was built from
Pavlicek's deals, so testing on them would be testing on the training set. Pavlicek's
library gives only the aggregate bin frequencies that size the draw.

A pair is a case when:

- on its actual deal it makes 11+ tricks double dummy in some strain, by either of its
  declarers; and
- E/W are silent: both pass at their turn, North and South passing, each E/W hand asked
  once by our engine on 21GF-DEFAULT. This is the only scenario in version 1.

This selects distributional hands that an HCP gate would miss.

The draw is stratified by 1,080 bins (SCHEMA.md, "Bins"). The target is min(N, 20) per
populated bin plus the rest of 20,000 in proportion to N, where N is the bin's population
of 11+ pairs. Bins that our deals cannot fill within the deal budget stay short, and the
manifest says by how much.

## Weights

Each decision carries two weights:

- **Cell weight**: N(cell) × silent share(cell) / cases(cell). It scales the cell back to
  the population of 11+ pairs with E/W silent.
- **Selection weight**: 1 / P̂11, where P̂11 = (k11 + 1)/(n + 2) is the chance the pair
  makes 11+ (given E/W silent), measured by the truth's reshuffles. It undoes the
  selection, so that the weighted sample stands for every pair that could have been
  chosen.

Headline: cell × min(1/P̂11, 10) (Rick 2026-12-15). Beside it, the unbiased cell × 1/P̂11
with a bootstrap 95% interval (cases resampled). Each case has two decision makers, North
and South, weighted ½ each.

## The truth of a decision

- Declarer is fixed (Rick 2026-12-15): in a suit, the hand with more trumps (ties: more
  HCP, then North); in NT, the hand with more HCP (ties: North).
- The truth distribution P(t), t = 0..13, is the share of reshuffles where that declarer
  takes exactly t tricks.
- The better-declarer figure (either N/S declarer, whichever takes more) is reported
  beside it (`fixed_vs_better`).

## The menu and its values

- **Menu** of a strain: its game (3NT, 4M, 5m), the five level, six and seven: 3/5/6/7 NT,
  4/5/6/7 of a major, 5/6/7 of a minor. No part scores or doubled contracts in version 1;
  those come with the E/W scenarios and the doubling model.
- **Scores**: undoubled duplicate scores. Not vulnerable for `imp_nv` and `mp`, vulnerable
  for `imp_vul`.
- **Value of a level** L in strain s against the game g in the same strain, on a
  distribution P:

  EV(L) = Σ_t P(t) · f(score(L, t) − score(g, t))

  where f is the IMP scale (`slam::imps`) or, at matchpoints, the sign of the difference.
  Both contracts are in the same strain with the same declarer, so one strain's
  distribution is enough.
- **Best**: the level with the highest EV. A tie goes to the lowest level.
- **Regret** of choosing L: EV_true(best_true) − EV_true(L), never negative, 0 ideal. It is
  in IMPs a board, or for `mp` in sign units, where 1.0 is the whole span from losing to
  winning against the other table.

## Odds providers

A provider returns, per strain, a distribution of declarer's tricks, or nothing.

- **Today** (`TodayOdds`): `slam::odds_from` gives p11, p12, p13, read as P(13) = p13,
  P(12) = p12 − p13, P(11) = p11 − p12, and the rest at 10 tricks (as `slam::trick_odds`
  reads them). It gives nothing for NT, and nothing below a role count of 24.
- **Truth** (`TruthOdds`): the truth distribution itself, for the self-check.

Later providers (trick counting, BEN, the sim, `we.game`'s inputs) plug in the same way.

## Partner levels (what the provider sees of partner)

| Level | Partner's ranges |
|---|---|
| L0 | nothing: length 0–13 in every suit, HCP 0–37, points open, queen and keycards unknown |
| L1 | his exact 3-point HCP band, 3k to 3k + 2 (generic, Rick 2026-12-15) |
| L2 | + exact shape: trump and side-suit lengths exact; declarer and support points = band + his length or shortness points |
| L3 | + controls by suit: no input today, so the same as L2 (a structural zero) |
| L4 | + keycards (his count exact) and the trump queen |
| L5 | L4 + **every A, K, Q and J placed** (the relay level, `CLUE_RELAY` 128). No odds input reads the placement, so its regret equals L4's; its grey is 0 to a few points. Not a Shapley clue |
| L6 | partner's **whole hand** known. Today's odds read it as L5 (no clue bit is left, `Level::L6.clues()` is L5's); only the trick counter reads the hand itself. Not in `Level::ALL`, so today's arms and the grey are unchanged |
| L2R, L4R | L2, L4 with his lengths **read fully** (`PartnerView::read_lengths`): the shortness classes his ranges leave possible, and at equal trump length the shortness points they allow (Rick 2026-12-15: suit lengths are a main component of the grey level) |
| L2W | L2 with his lengths known only to one card either way (a grey shape), read as a class |
| L2WR | L2W read fully |

## Arms

| Arm | Odds | Decision |
|---|---|---|
| `A0.Lk` | today's, at level k | today's `slam::worth` (keycards taken as known, c = 0): six when P(12) reaches six's break-even, seven when P(13) reaches seven's; else game. Never the five level |
| `A1.Lk` | today's, at level k | the menu's best under the estimated distribution |
| `W` | the truth | today's `worth`: its error given perfect chances |
| `check_best` | the truth | the menu's best: 0 by construction |
| `check_provider` | the truth through the provider interface | the menu's best: 0 by construction |

A0 − A1 is the cost of today's break-even formula p* = L/(L + (1 − c)G). That formula
assumes the contract one level lower always makes, which matters most in the five-level
and preempted cases. Where a provider has no estimate, the arm plays game.

## The trick counter's arms (`score --counter`; docs/TRICK-COUNTER.md, Rick 2026-12-16)

| Arm | Odds | Decision |
|---|---|---|
| `T.<level>.<mode>` | the counter's P(t) for the fixed declarer in the decision's strain, `mode` dd or sd, at `level` (L6: both hands; L2, L4, L5: partner drawn from `hand_ranges_with`, `tricks::deal::sample_partner`) | the menu's best |
| `T.L6.<mode>.X` | the counter's layouts at L6, paired across strains | the best (level, strain) of every strain's menu against the primary strain's game by the fixed declarer, priced as a contract (`bid_score`: the strain-choice arm, whole-contract cost) |
| `T.L6.<mode>.P` | same | the same contract, priced against the best of the primary strain's menu only |
| `T.L6x` | the plan (dd) run on each of the truth's own accepted layouts (`--counter-per-layout`); its distribution over them | the menu's best; and the row's `plan_error` object: `n`, `exact` (share equal to the table), `bias` and `abs` (plan minus truth tricks) and `hist` (count by difference, -4..+4 clipped) |

Layouts are dealt from the position's own seed (FNV-1a of `id|level[|me|strain]`, `--counter-seed`),
so dd and sd see the same layouts and any two runs agree. `--counter-samples` (default 200) is
the number of layouts a distribution, or of partner hands a ranged level. `--ids FILE` and
`--limit N` score a subset. `--counter-worst FILE` writes the plan's worst layouts
(`|plan - truth| >=` `--counter-worst-min`, default 2; two a case and strain, or every layout with
`--counter-worst-all`) with the plan's parts and the layout's East and West hands.
`--counter-plan` picks the plan layer: `declarer` (docs/TRICK-COUNTER.md 12; `declarer-no<part>`
switches a part off for ablation) or `baseline` (the stage-1 placeholder). The per-layout arm
regenerates the truth's accepted layouts (the silence check, ~4 s a case); `slam-bench deals`
writes them once and `--counter-layouts FILE` reads them instead (seconds for 500 cases). The
plan-error table is printed for all cases and for the two halves by the parity of the case's
deal number, and `probes/tools/slam_bench.py report` adds a halves table for every arm, the
counter's arms on the grey ladder, and the adoption check of ruling 4 (`T.L4.<mode>` against
`A1.L4` by the L4 grey's bins). `rbb tricks plan "N:..." --strain S` runs a plan on one whole deal
and prints its parts beside the double-dummy result.

## Sensitivity (`score --sensitivity`; Rick 2026-12-15)

These need no extra truth.

**Clue value.** The five clues about partner are his HCP band, exact shape, controls by
suit, keycards and the trump queen.

- For each subset S of them (32), today's odds are given exactly those clues, and A0 and
  A1 are scored against the truth: R(S).
- A clue's Shapley value is the average over the orders of arrival of the drop in regret it
  brings: φ_i = Σ_{S ∌ i} |S|!(4 − |S|)!/5! · (R(S) − R(S ∪ i)).
- The values add up to R(none) − R(all).
- Controls have no input today, so φ = 0 by construction.

**Function sensitivity.** At L4, one input is moved with the rest held, and today's P(12)
and P(13) are recorded before and after. The moves:

- `hcp±1`: his HCP band and his points shifted one point.
- `short+` / `short-`: a card moved between his longest and shortest side suits.
- `queen`: the trump queen flipped.
- `trump±1`: one more or one fewer trump, the card taken from or given to a side suit.

The report gives the mean move, the mean absolute move, and the share of decisions where
the input changes nothing (a dead input).

**Calibrating the sensitivity (later, with re-solves).** Make the same change in the
cards, by swapping a card between the pair and E/W's pool. Solve the changed pair again as
a case whose `shuffle_id` is the original's, so both see the same permutations of E/W's
cards. Then compare the move in the function with the move in the truth.

## Grey (`score --grey`; Rick 2026-12-15, docs/PRIMITIVES.md 8.1)

Off by default, so existing runs keep their seconds. With it, each row gains a `grey`
object, one entry per level (`L0` ... `L5`, and the other levels):
`{"whole", "shape", "honours", "cards", "slam", "grand"}`, integers 0-100 (`null` where
there is none: `grand` in notrump).

- The view is the decision maker's seat (`grey::View::seat`); the baseline is computed once
  per hand.
- Partner's `HandRanges` at a level come from `hand_ranges_with` (band, exact or wide
  shape with his declarer and support points, controls = his A and K of every suit placed,
  keycards, the trump queen, and at L5 every A, K, Q and J). `ranges_with`, the odds'
  input, is `PartnerRanges::from_hand` of the same ranges (a test holds it identical to the
  pre-grey function for every clue mask 0..128).
- `slam` is `grey_q(SlamEntry {strain, threshold: 33})`, `grand` `grey_q(Grand {trump})`.
  The whole-hand values are cached per (me, clues) unless a keycard or queen clue names
  the trump.
- Computed in parallel over cases (`--threads`, default `RBB_CPUS`).

The report then adds **regret against measured grey** (the levels stay the clue ladder that
generates the views; the Shapley table is unchanged):

1. regret by grey bin (0-9 ... 90-100) for whole, slam and grand grey, A0 and A1, primary
   strain, capped weights, with bootstrap intervals (cases resampled) and the share of all
   regret; imp_vul and mp go to `--out-json`;
2. the ladder: mean grey of each kind and the mean regret per level;
3. the trigger curve: for t = 10 ... 90 the share of decisions with grey above t and the
   share of regret they carry (slam and grand), for JUDGMENT-TOOLS 2.3 and 8 Q2;
4. the weighted Spearman correlation of grey with regret.

Expected: regret falls with the decision grey much more steeply than with the whole grey
(JUDGMENT-TOOLS 1.4); L3 and L5 lower the grey without lowering regret, which shows the
odds' missing inputs (controls, exact honours).

## Report

`probes/tools/slam_bench.py report` gives the weighted mean regret per arm for each
scoring, on the primary strain (the best fit, or NT). It also gives slices by role-count
band and fit, and the Brier score of today's P(12) and P(13) per level, with the truth's
own shuffle noise p(1 − p)/n removed.

## Entrant (b): a robot's bidding (`from-auction`, `score --contracts`; Rick 2026-12-15)

A robot bids the pair (East and West pass throughout, as the truth assumes silence), and the
auction is scored two ways. BEN is the first (`probes/tools/slam_bench_ben_b.py`; a
development reference, never a gate).

1. **The robot's contract** (`score --contracts FILE`, rows `{"id", "level", "strain",
   "declarer"}` in the pair's frame, level 0 a pass-out). Its value is
   `EV(c) = mean over the n tables of f(score(c, t) - score(ref, t))`, the contract played by
   its own declarer (so declarer choice is part of the skill), against a common reference,
   the primary strain's game by the fixed declarer. Two arms, regret never negative:
   - `<arm>.P`: the best of the primary strain's menu minus `EV(c)`. In the primary strain
     it is the scorer's own regret (part scores included: level below game is priced like any
     level); a contract in another strain is priced on the same reference.
   - `<arm>.X`: the best contract of every strain's menu (and `c` itself) minus `EV(c)`: the
     whole-contract cost, strain choice included.
   Both decision makers of a case carry the same figure (half weight each), so the arm sits
   in the headline table beside A0 and A1. The slam table prints how often the robot bids
   six or more against the truth's best (the primary menu's best, by scoring): both, false
   slams, missed slams, and grands.
2. **Ours from its auction** (`rbb slam-bench from-auction`): the auction is read by our
   engine (card `21GF-GIB`, not vulnerable, IMPs, every call from the dealer, the pair's
   frame), and for each decision maker (North, South) and strain decided partner's ranges are
   what the knowledge after the whole auction holds, read as `we.slam` reads them
   (`Engine::slam_ranges`: the same `with_seat` narrowing by the reader's own HCP and
   honours, then `slam::odds_from`). The arms `A0.<arm>` (today's `worth`) and `A1.<arm>`
   (the menu's best) go through `score --external` (`"decision": "worth"` selects A0; a row
   without `dist` plays game, as the A arms do without an estimate). Notrump has no estimate.
   The knowledge is the auction's end: a decision maker who had passed earlier is still asked
   at the end. `--calls-out` lists each call with the rule that read it, so calls our rules do
   not read ("no rule") can be counted.

The robot plays its own system and our rules read it with the closest card, so a call read
as no rule or read differently leaves the ranges wider or wrong; that is part of what the
row measures, and the count is reported.

## Reproducibility

- Results are tagged by the rbb version, the rules id and this scorer's version
  (`slam-bench/scorer/2`).
- The same `cases.jsonl` and `truth.jsonl` give the same scores.
- The reshuffles are specified bit for bit (SCHEMA.md), so another implementation can
  regenerate and check the truth.

## Licensing

- Cases and truths are drawn from our own deals, so they are ours to publish once Rick
  agrees.
- The bin frequencies are aggregate counts of Richard Pavlicek's library ((c) 2007
  rpbridge.net, used with his permission, noncommercial). They are read from a file
  outside the repository and never committed or published until Rick has checked the
  terms.
- bridge_deals_db is not used.

## Known limitation

Double dummy gives the opponents' knowledge of the cards no value, so the benchmark cannot
price what an auction tells the defenders or a declaring opponent. That is a future term
in `worth` (the design note's roadmap).
