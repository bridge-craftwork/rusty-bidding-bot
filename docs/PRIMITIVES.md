# The engine's primitives

Status: written 2026-12-13 at rbb `886c262` (origin/main after v0.24.0, rules
number 42). Spec: Rick, 2026-12-13. Keep it current: when a primitive changes
(its inputs, its output, its tuning keys, its tests), change its section in
the same PR.

A **primitive** is a judgment function the engine computes so that rule files
do not have to. Rules call one through a term (`strength(points, hcp) >= game`,
`we.slam(M)`, `we.compete(x) is act`); the term reads the hand and what the
auction has shown, and answers a number, a band or a word. Rick's rule
(2026-12-12, ROADMAP Phase C): multi-factor judgment and table data belong in
primitives that return a word; the rules read the word and carry only
definitions and card values. The term list itself is generated and lives in
[CONTRACT.md, "Term reference"](CONTRACT.md#term-reference) (`rbb bid terms`).
This document does not repeat it. It says what each primitive computes, what
it reads, where the code and tests are, and why it is built that way.

References are `file:line` at the commit above. Pack files are in
bridge-common-conventions at the commit `pack/pack.json` was synced from
(`2fde4de`); pack lines may drift between syncs. The tests named "pack
`.test`" run in the pack's CI and with `rbb bid test`, not in
`./dev-build.sh test`.

## 0. How a term is evaluated

Every term is evaluated by `Ctx` (`crates/engine/src/eval.rs:407`) for one
actor at one position. Three facts shape all the primitives.

- **Exact while I choose, a range while I am read.** With the hand
  (`Ctx::hand`), my own terms are exact numbers (`exact_attr`,
  `eval.rs:3098`). When partner reads my call, the same term is a condition
  on my hand and narrows what he knows (`resolve`, `eval.rs:2522`). So a
  primitive that reads my hand must also be expressible as a condition, or
  the call tells partner nothing. `we.compete` and `power` are rewritten into
  conditions on HCP and lengths for this reason (`compete_cond`,
  `eval.rs:787`; `power_cond`, `eval.rs:722`). Terms that cannot be
  conditions (`we.slam`, `we.worth_*`, `we.keycards_assume_high`) say nothing
  to the reader; they are unknown without the hand. `hand_dependent`
  (`eval.rs:2802`) lists them.
- **Knowledge of other seats.** Each seat has a `SeatKnowledge`
  (`knowledge.rs:134`): HCP, lengths, points of both kinds, support points
  per suit (`tp`), declarer points (`dp`), the honours its calls allow
  (`honours.rs`: the holdings of A, K, Q and J of every suit, 65,536 states,
  since language 10; `has(J,x)` is known for partner, and `quality` and
  `controls` still count A K Q only), and, once the engine has counted them, its *likely* ranges.
  Primitives read partner's range through `Ctx::with_seat` and friends.
- **Likely, not honest.** Rick, 2026-12-09: strength is measured against the
  hands partner's calls usually hold, not the extremes (a light opening's
  honest HCP floor is 10). `Likely` (`knowledge.rs:311`) is what 90% of the
  sample hands consistent with the calls hold (5% cut from each end), counted
  by `Engine::likely_of` (`engine.rs:879`) over the fixed pool of 20,000
  random hands (`sample::pool`, `sample.rs:26`). `likely_hcp`, `likely_points` and `losers`
  (`knowledge.rs:321`, `376`, `365`) are clamped to the honest range.

## 1. Valuation: counting a hand

### 1.1 Points, suit points, length points, declarer points

**Computes.** `points` is HCP plus half a point for a ten plus one point for
each card beyond four in a suit (whole part; quarters internally).
`suit_points` is HCP plus half a point per card beyond four. `length_points`
counts the cards beyond four; declarer points (`hcp + length_points`) are what
most rules write. Rick, 2026-09-23: total points include length
(+9,718 IMPs against par; BBA's own count leaves it out). The `bba` tuning
profile sets `valuation.nt_length_points` to 0 for BBA's notrump count.

**Reads.** The hand; the side's `Valuation` (below, 9.1), which a card's
`general.style` and the tuning supply.

**Provides.** `points`, `suit_points`, `length_points`, `tens`, and on other
seats `partner.points`, `partner.suit_points`, `partner.length_points`
(ranges). Knowledge keeps both kinds of points in quarters
(`SeatKnowledge::pts`, `knowledge.rs:147`); `whole_points`
(`knowledge.rs:566`) reads the kind a call showed, else the other kind, else
HCP, and `points_shown` says which.

**Code.** `Valuation` `facts.rs:29`; `Facts::points_q` `facts.rs:345`,
`suit_points_q` `facts.rs:350`, `length_points` `facts.rs:770`;
`Valuation::for_side` `facts.rs:188`; the knowledge weights `knowledge.rs:941`.

**Tests.** Rust: `facts.rs:841` (`facts_of_a_hand`);
`knowledge.rs:1946` (`points_and_hcp_bound_each_other`), `knowledge.rs:1982`
(`declarer_points_bound_the_lengths`); `eval.rs:5024` (`phase_0_terms`).

**Why.** docs/LANGUAGE.md "Points"; docs/BIDDING-MODEL.md 3.3 and 3.7;
docs/BIDDING-MODEL.md 3.18 (the threshold is in total points; the bidder's own
long suits count, partner's do not).

### 1.2 Support points (`tp(x)`, `we.tp(x)`, `partner.tp(x)`)

**Computes.** HCP plus shortness in the side suits when x is trump: void 5,
singleton 3, doubleton 1, **capped by the number of trumps held** (Rick,
2026-09-23: a hand can only ruff as often as it has trumps). Plain HCP when
the strain is notrump. A raise shows support points and nothing else, so
`partner.tp(x)` is a range recorded from calls (`SeatKnowledge::tp`,
`knowledge.rs:152`), HCP when no call showed them.

**Provides.** `tp(x)`, `we.tp(x)` (mine plus partner's range),
`partner.tp(x)`. Slam entry reads them by role (see 5.2).

**Code.** `Facts::total_points` `facts.rs:800`; the term `eval.rs:1473`
(mine), `eval.rs:1696` (other seats), `eval.rs:2108` (`we.tp`); the
bounds the lengths give `knowledge.rs:1008` (`support_bonus_of`).

**Tests.** Rust: `facts.rs:857` (`shortness_is_capped_by_the_trumps_held`);
`knowledge.rs:1904` (`a_raise_records_support_points_and_bounds_the_high_cards`),
`knowledge.rs:2002` (`support_points_bound_the_high_cards_from_below`).
Pack `.test`: nearly every raise module (`rules/majors/*.test`,
`bidding_conventions/splinters/splinters.test`).

**Why.** docs/BIDDING-MODEL.md 3.7; the slam role rulings in 5.2.

### 1.3 Hand quality and `good_hand`

**Computes.** What a hand is worth beyond its HCP, in hundredths of a point:
each honour against 4-3-2-1, tens and nines with an honour or four cards in
the suit, length beyond four, and a penalty for unguarded honours (a singleton
K, Q or J; Qx or Jx without the ace or king). `good_hand` is that quality at
or above a cut that depends on the scoring and my vulnerability. The defaults
are a double-dummy fit: a balanced 15-17 opener making 3NT opposite a balanced
8-9 (60,000 deals, halves agreeing).

**Reads.** The hand; tuning `valuation.hand_quality.*` and
`valuation.good_hand.{mp,imps_nonvul,imps_vul}`. Not tracked for other seats
(`partner.hand_quality` is -1000..1000, `partner.good_hand` unknown,
`eval.rs:1580`).

**Provides.** `hand_quality`, `good_hand`; the middle point of `maximum` /
`minimum` (2.3).

**Code.** `HandQuality` `facts.rs:108`, `Facts::hand_quality` `facts.rs:670`,
`HandQuality::cut_for` `facts.rs:144`; terms `eval.rs:3098` onward and
`eval.rs:1580`. The engine defaults equal the pack's declared values in
`tuning/common.toml` (ten 33, nine 15, length_honours 40, the rest 0; cuts 33, 33,
-8), since the cleanup of 2026-12-13 (they were an older fit: A +8, K -9, Q -7, J +8,
ten +37, nine +18, length +25, unguarded -36; cuts 60, 32, -11). The pack wins: change
a value there, then the default here.

**Tests.** Rust: `eval.rs:4757` (`hand_quality_and_good`). Pack `.test`:
`rules/notrump/one-nt.test`.

**Why.** Rick 2026-12-10, ruling d (foundation pass): a hand's quality, not its
count, decides the middle of a range. Pack `rules/notrump/one-nt.notes.md`,
"Hand quality"; used at `rules/notrump/one-nt.bid:396`.

### 1.4 Fitted counts (`hand_quality(<table>)`)

**Computes.** A count fitted per shape: a row of integer weights (aces, kings,
queens, jacks, tens, short majors without A or K, shape flags, doubletons,
singletons, voids) less a threshold, in hundredths. 0 or more reaches the fit.
It replaces BBA's hand-written counts opposite 1NT and after Stayman.

**Reads.** Tuning `valuation.hand_quality.fitted.<name>` (declared in the
pack's `tuning/common.toml`, filled in the `bba` profile). The 12 tables and
the `band` switches stay only in the bba profile (Rick, 2026-12-12).

**Provides.** `hand_quality(name)` on my hand (unknown for others). The old
`bba_nt_*` and `bba_stay_*` terms are **deprecated**, kept until the pack
sync that stops reading them (`facts.rs:377` and on; TODO branch
`bba-fold-delete`).

**Code.** `FittedTable` `facts.rs:67`, `Facts::fitted_margin` `facts.rs:631`,
`fitted_arg` `eval.rs:3072`, the term `eval.rs:1437`;
`check_engine_names` `tuning.rs:434`.

**Tests.** Rust: `eval.rs:4827` (`fitted_hand_quality`). Pack `.test`:
`bidding_conventions/stayman/stayman.test`, `rules/notrump/one-nt.test`.

**Why.** Pack `bidding_conventions/stayman/stayman.notes.md` and
`rules/notrump/one-nt.notes.md`; Rick 2026-12-10 (BBA's counts become tuning).

### 1.5 Working and wasted HCP

**Computes.** HCP that work opposite the shortness partner has shown.
`wasted_hcp` is K 3, Q 2, J 1 in a suit partner has shown at most one card in,
plus the ace opposite a shown void. `working_hcp = hcp - wasted_hcp`. For
partner and the opponents the engine bounds it from the shortness shown
(cap 6 per singleton, 10 per void).

**Provides.** `working_hcp`, `wasted_hcp`, `partner.working_hcp`,
`we.working_hcp`.

**Code.** `Ctx::wasted_hcp` `eval.rs:1513`; the other-seat bound
`eval.rs:1561`.

**Tests.** Rust: `eval.rs:5259` (`working_hcp_discounts_honours_opposite_shortness`).
Pack `.test`: `rules/slam/slam-entry.test`, `stayman.test`
(`stayman.bid:609`).

**Why.** Rick 2026-11-07, "judge on working HCP": shortness systems find
low-HCP slams, and honours opposite shortness are wasted.

### 1.6 Controls, losers, quick tricks, quality, stoppers

**Computes.** Plain hand counts: `controls` (ace 2, king 1), `losers`
(losing-trick count: per suit the top min(length, 3) cards less the ace, the
king with 2+ cards and the queen with 3+), `quick_tricks` (Culbertson:
A-K 2, A-Q 1½, A 1, K-Q 1, K-x ½), `quality(x)` (how many of A, K, Q: poor,
fair, good, excellent), `top5(x)`, `stop(x)` (A, Kx, Qxx, Jxxx),
`bare(x)` / `bare_suits` (2+ cards without the ace or king). For other seats
the engine counts what the honours and lengths allow: `partner.controls`,
`partner.quality(x)` come from the honour set, and `partner.losers` is
counted at its likely ends (5% cut from each end), honestly bounded
suit by suit.

**Code.** `Facts::controls` `facts.rs:711`, `losers` `facts.rs:719`,
`quality` `facts.rs:733`, `quick_trick_halves` `facts.rs:742`, `bare`
`facts.rs:760`, `top5` `facts.rs:775`, `stop` `facts.rs:783`;
other seats `eval.rs:1684` (controls), `eval.rs:1687` (quality), `eval.rs:1704`
(losers); `SeatKnowledge::honest_losers` `knowledge.rs:332`, `losers`
`knowledge.rs:365`; `we.quality`, `we.losers` `eval.rs:2283`, `eval.rs:2295`.

**Tests.** Rust: `knowledge.rs:1844` (`losers_from_honours_and_lengths`),
`eval.rs:5162` (`controls_and_losers_between_us`).

**Why.** docs/BIDDING-MODEL.md section 5 (Rick 2026-11-24: controls per seat);
the "Not tracked yet" line there (`partner.keycards`, `partner.controls`,
`partner.losers`) is out of date: all three are tracked now.

## 2. Strength: how much is enough

### 2.1 The strength bands (`strength`, `suit_strength`, `strength(mine, his[, at])`)

**Computes.** My total points as a band against partner's likely range:
`signoff`, `invite`, `game`, `slam_invite`, `slam`. Three forms.

1. `strength` / `suit_strength` (`strength=invite`, `strength>=game`): my
   `points` (or `suit_points`) against partner's likely range `p`, in whole
   points. Signoff is up to `invite - 1 - p.hi`; invite is
   `invite - p.hi ..= game - 1 - p.lo`; game is `game - p.lo ..= slam - 1 -
   p.hi`; slam-invite `slam - p.hi ..= slam - 1 - p.lo`; slam is `slam - p.lo`
   and up. `game` and `invite` depend on the scoring and my vulnerability.
2. `strength(mine, his)`: my own measure (`hcp`, `points`, `tp(x)`,
   `hcp + length_points`, ...) against partner's likely **floor** in his
   measure (`hcp`, `points`, `suit_points`), at fixed combined values:
   invite 23, game 25, slam try 31, slam `valuation.slam_points` (33),
   whatever the scoring.
3. `strength(mine, his, at)`: the third argument reads partner elsewhere in
   his range: `top` (his likely top, so game opposite his maximum) or a
   nominal floor, a number or a card parameter (`strength(points, hcp,
   min_open)`: an opening read as holding the card's minimum), never below
   his honest floor.

**Reads.** Partner's `likely_points` / `likely_hcp`; tuning
`valuation.game_points.*`, `valuation.invite_points.*`,
`valuation.slam_points`; scoring and vulnerability. The pack plays game 25
(matchpoints, IMPs not vulnerable) and 24 (IMPs vulnerable, Rick 2026-12-06),
invite 25 in all three (so vulnerable at IMPs the invite band can be empty and
we bid game rather than invite; intended, Rick 2026-12-13), slam 33.

**Provides.** The comparison forms above; the numbers as `game_points`,
`invite_points`; the words `signoff invite slam_invite slam top`.

**Code.** `Ctx::band` `eval.rs:1039`; `strength_as_points` `eval.rs:653`;
`general_strength` `eval.rs:911`; `fixed_band` `eval.rs:1026`; `BANDS`
`eval.rs:227`; the numeric terms `eval.rs:1284`, `1289`; `Valuation`
`facts.rs:29`, `game_points` `facts.rs:292`, `invite_points` `facts.rs:301`.

**Tests.** Rust: `eval.rs:4596` (`the_general_band_reads_partners_floor`);
`tests/interpretation.rs:138` (`strength_bands_follow_what_partner_showed`).
Pack `.test`: every module that writes a band (31 files use `strength(`),
for example `rules/base/responses.bid:187` is covered by
`rules/base/responses.test`.

**Why.** Rick 2026-12-09, rulings (a) to (c): measure against partner's
likely floor; one slam value for engine and rules (`slam_points`). Rick
2026-12-06: game at 24 vulnerable at IMPs (docs/BIDDING-MODEL.md 3.18;
docs/reviews/2026-12-06-game-thresholds-ab.md). Rick 2026-12-02: one point
lower after a major raise (3.14). Rick 2026-12-10, foundation pass item 2: the
slam bands read partner's total points (pack `rules/slam/slam-entry.notes.md`,
"The slam bands on partner's total points"). ROADMAP Phase C: `strength` cuts
move to `we.game` family by family.

### 2.2 Balance of power (`power`)

**Computes.** `power is ours | theirs | even`: our likely combined strength
against theirs, in HCP or points (`power(points) is ours`). Ours is my measure
plus partner's likely range, narrowed by what the opponents have shown (their
floors added cap ours from above, their tops added from below). We own the
hand when ours is at least `valuation.power_majority` (21); they do when ours
is at most 40 less that; even otherwise.

**Reads.** Partner's and both opponents' likely ranges; tuning
`valuation.power_majority` (built-in 21; the pack does not declare it).

**Provides.** The condition `power is ours/theirs/even` on my measure, so a
call that shows it narrows the reader.

**Code.** `Ctx::power_cond` `eval.rs:722`; `power_measure` `eval.rs:2765`.

**Tests.** Rust: `eval.rs:4653` (`power_is_the_balance_of_strength`),
`eval.rs:4423` (`the_deck_collapses_a_power_branch`). Used in the pack at
`rules/base/rebids.bid:1537` and `rules/competitive/penalty-doubles.bid:35`.

**Why.** Rick 2026-12-10 (docs/phase-b/we-compete.md).

### 2.3 Place in my shown range (`maximum`, `minimum`)

**Computes.** Whether my hand is at the top or bottom of the range my own
calls have shown: the top two points or bottom two; in a three-point range
(15-17) only the end point, and the middle point goes by `good_hand`. The
reader, who cannot see the quality, takes `maximum` as the top two points of
the range.

**Code.** `Ctx::range_position` `eval.rs:843`; `is_range_position`
`eval.rs:2780`.

**Tests.** Rust: `eval.rs:4701` (`maximum_is_the_top_of_my_shown_range`).

**Why.** Rick 2026-12-10, ruling d. Pack `rules/notrump/one-nt.notes.md`.

### 2.4 Captain (`we.captain`, and the older `captain`)

**Computes.** `we.captain is me | partner | uncertain`: who places the
contract, from the side's auction state `side.limited` (the first of us to
limit his hand). `me` when partner limited first, `partner` when I did,
`uncertain` while neither has. Set once, at the limiting call, and never
moved. A call limits its bidder (`position::limits_hand`) when it is:
- a pass he was free to make (a passed hand);
- a sign-off (its rule `sets ask=signoff`);
- a call whose HCP or total points at their likely ends, or support points
  in our suit or the suit he bid, span at most `LIMIT_WIDTH = 4` (high
  less low: 15-17, 6-9, 10-12, a single raise's 6-10, a minimum rebid's
  11-15; not a forcing 1NT's 6-12, an opening's 12-21, a 2/1's 13+);
- a call whose rule says so by its own test, `sets limit=preempt` or
  `limit=splinter` (`LIMIT_KINDS`), for a preempt or responder's splinter.

**By agreement** (language 10, KK relay E4). Where neither hand limits
(a 1C opener of 16+ opposite an unbalanced teller of 9+ with no top), the
system hands the role over by a call of its own: `sets captain=me` on the
KK asker's first relay makes the caller the captain, which is to say the
side's `limited` hand becomes his partner, as a limit would set it. It is
sticky the same way: the first of us to limit, or to say so, keeps it,
so a hand that had already limited stays limited and the key then changes
nothing. The teller then makes no slam move of his own through
`may_start_slam`; the overrides the system defines (the super-positive,
balanced 15+, the keycard answer over a sign-off) are his own rules and do
not read the gate. It is the explicit form of BIDDING-MODEL section 2's
proposal that an ask and its answer hand the role over. Code: `engine.rs`
`apply_sets` (`captain`), `SET_KEYS`, `check_assign`; test
`captain_me_hands_the_captaincy_to_the_caller`.

The older per-call term `captain` (partner's range at most
`CAPTAIN_WIDTH = 3` wide and narrower than mine, or partner answered my
question; read afresh at each call) is still in the term table, but no
`.bid` rule reads it.

**Code.** `position.rs` `limits_hand`, `LIMIT_WIDTH`; `engine.rs` sets
`side.limited` after each call and checks `LIMIT_KINDS`; `eval.rs` the
`we.captain` term.

**Used by.** slam-entry.bid (pack `bottom-review`, rules 46): two
definitions read `we.captain is partner`. `may_start_slam` (the limited
hand never starts a control bid or keycard ask; it may ask keycards once
the captain has started control bidding) and `captain_signed_off` (no
slam move over the captain's sign-off in game, e.g. 1H-3S-4H).

**Reading.** `sets captain=me` is no exception to this: it moves the
side's captaincy, which gates only what a hand may start, and the KK pack
carries it on the asker's relay with the same OR-ed `gate_reader` rule for
any gate that reads it. The gates restrict which calls we CHOOSE, never how we READ
partner (pack #326, v0.27.0): each gate is OR-ed with `gate_reader`, a
condition on the caller's hand that no hand meets and that a reader cannot
judge. A robot partner who asks 4NT or control-bids as the limited hand
is still answered and read. A gate written as a public `when` made those
calls "(no rule)" for the reader (the v0.27.0 release check found 27 such
positions); check any new gate with the foreign-partner replay.

**Tests.** `eval.rs` `we_captain_reads_the_side_state`; the `captain`
unit test; slam-entry `.test` cases in the pack.

**Why.** Rick 2026-09-30 (width, not a per-call attribute), 2026-11-25
(captain is the partner of the first to limit; a limited hand never makes
a slam move on its own), 2026-12-14 (engine state, possibly uncertain;
about 4 points wide; preempts and splinters limit by their own test; the
limited hand may ask keycards after the captain's control bids; the cost
of −7 in self-play accepted, to revisit at the we.game/slam balance
step). docs/BIDDING-MODEL.md section 2.

### 2.4a The game decision (`we.game`), cuts model

**Computes.** `we.game(x[, at[, at_try[, measure]]]) is bid | try | stop`:
game in x now, a try, or a stop. The cuts model (Rick 2026-12-15, Phase C
build step G1) is today's arithmetic: `bid` when my count plus partner at
`at` reaches `game_points`, `try` when my count plus partner at `at_try`
reaches `invite_points`, `stop` otherwise. My count by role (notrump:
points; a suit: HCP plus length as the long hand, `tp(x)` as the short),
or the `measure` a rule names; partner in his role's measure (HCP
opposite N, support points or declarer points); the anchors are words
(`likely`, `floor`, `mid`, `top`) or a card parameter (a nominal floor).

**Reads.** My hand; partner's HCP (likely and honest), lengths, `tp`, `dp`;
tuning `valuation.game_points.*`, `valuation.invite_points.*`; card or
tuning parameters named as anchors.

**Provides.** A condition on my count, branch by branch on my length in x
against partner's shown floor there, so a call that shows it narrows the
reader as the arithmetic it replaces did. Hand-dependent.

**Code.** `Ctx::game_cond` (eval.rs), `is_game`, `game_args`; the term
check in `check_path`; `hand_terms` and `hand_dependent` list it.

**Tests.** Rust: `eval.rs` module `we_game` (the limit-raise accept at
`mid`, the notrump ladder at `floor` and `top` at both game values, a
nominal floor as a parameter, the words and arguments checked); each
compares the term with the arithmetic it replaces on 4,000 random hands
and on the reader's narrowing.

**Why.** Phase C, "build, then balance" (ROADMAP 5.7; the design in
bcc-worktrees/game-design-notes/we-game-design.md, approved 2026-12-15):
rules move onto the term with no change of calls, and the table model
(layer 1 from the 10M index, layer 2 the expected score against the
break-even) comes behind `tuning.game.model`, off by default, in G2.

### 2.5 The scoring context

`imps`, `matchpoints`, `vul`, `they.vul`, `favourable`, `unfavourable`,
`seat`, `seat_vul(param)` read the position (`eval.rs:1270` to `1330`,
`eval.rs:1367`). `seat_vul` reads a card text such as `NV 1st/2nd`
(`seat_vul_covers`, `eval.rs:3327`; test `eval.rs:4285`). Random deals in the
100k set are matchpoint scored while the yardstick is IMPs (Rick, memory
"Random deals are MP-scored"); measure scoring-dependent rules both ways.

## 3. Fit

### 3.1 Combined lengths and the Law of Total Tricks

**Computes.** `we.fit(x)`: my length in x plus partner's range; `.min` is the
known fit. `safe_level(x)` is sugar for `we.fit(x).min - 6`: the level our
trumps make safe by the Law of Total Tricks (eight trumps, the two level).
`partner.trump` is partner's length in the agreed suit; `we.trump` the agreed
strain, set by `sets trump=`. `they.fit(x)` adds the opponents' lengths.

**Code.** `safe_level` is expanded in `macros.rs:369`; `we.fit` is sugar there
too; `we_attr` `eval.rs:2073`; `they_attr` `eval.rs:2326`.

**Tests.** Rust: `macros.rs:565`; `eval.rs:4329`
(`bare_trump_in_a_comparison_is_my_own_length`). Pack `.test`:
`rules/competitive/total-tricks.test`.

**Why.** docs/JUDGMENT-LAYER.md section 3 table; docs/LANGUAGE.md
(`safe_level(x)` is `we.fit(x).min - 6`).

### 3.2 Combined strength (`we.hcp`, `we.points`, `we.working_hcp`, `we.losers`, `we.quality`)

My value plus partner's range (`eval.rs:2100` and on). The slam entry reads
`we.tp(x)` and `we.working_hcp`; docs/JUDGMENT-LAYER.md section 3 has the
original term proposal.

## 4. Controls

**Computes.** Who controls which suit, by round: 1 ace or void, 2 king or
singleton, 3 queen or doubleton, 4 none. `we.control(x)` is a second-round
control between us; `first_control(x)` first round; `control_round(x)` the best
round as a range; `we.uncontrolled([round])` how many side suits (all four
with no trump) neither of us controls, as a range. With no round it counts
second-round controls (slam is off with one); `we.uncontrolled(1)` counts
first-round, the gate for a grand. `cued(x)` and `denied(x)` record the
control-bid dialogue (`sets ladder=control`): a control bid in x shows a
control; a skipped suit denies a first-round one, in every style.

**Reads.** My hand; partner's honours, lengths, the answers to asks, the cues
and denials recorded in the side state (`Position::sides`).

**Code.** `seat_round_le` `eval.rs:1748`; `seat_round` `eval.rs:1785`;
`we_round_le` `eval.rs:2312`; the terms `eval.rs:2240` (`we.control`),
`2249` (`we.uncontrolled`), `2270` (`we.control_round`); `hand_round`
`eval.rs:3121`; `SeatKnowledge::control_round_settled` `knowledge.rs:814`.

**Tests.** Rust: `eval.rs:5095` (`control_round_reads_the_joined_answer`),
`eval.rs:5162`. Pack `.test`:
`bidding_conventions/control_bids/control-bids.test`.

**Why.** Rick 2026-11-24 (controls per seat, three styles, slam is off when
neither controls a suit: docs/BIDDING-MODEL.md section 5); docs/precision-asking-bids.md
(the three slam-table states, `we.uncontrolled(r)`). Pack
`bidding_conventions/control_bids/control-bids.bid:210`.

## 5. Slam

### 5.1 Keycards (`keycards`, `we.keycards`)

**Computes.** `keycards(x)`: aces plus the king of x (`keycards(N)`: the four
aces). `we.keycards(x)` is my count plus partner's range, within the deck's
five, narrowed by the counts his answer allows (a set of honour holdings, not a
range: "1 or 4" is `{1, 4}`), the deck and his HCP (four keycards are 15 HCP
at least). `partner.keycards(x)` reads publicly as the range, exact once my own
keycards are out.

**`relay.controls`** (language 10, KK relay E2) is `controls` less a king
alone in its suit: my hand's exact count, and for a seat whose calls showed
honours, what its set allows with the lengths the same call showed (a suit
that may or may not be a singleton is read either way, so no hand is
excluded). The general `controls` is unchanged. `Facts::relay_controls`,
`honours::relay_controls`, `honours::condition_set(e, sure, maybe)`.

**Code.** `Facts::keycards` `facts.rs:705`; `honours::keycards`
`honours.rs:149`; the honour sets `honours.rs:28` (`HonSet`),
`SeatKnowledge::honours` `knowledge.rs:591`; `we.keycards` `eval.rs:2117`;
partner `eval.rs:1678`.

**Tests.** Rust: `honours.rs:524` (`a_keycard_answer_is_a_set_not_a_range`),
`eval.rs:4476` (`answers_resolve_by_my_own_honours`), `eval.rs:4559`
(`an_open_count_resolves_by_the_hcp`). Pack `.test`:
`rules/slam/rkcb-1430.test`, `bidding_conventions/blackwood/blackwood.test`,
`rules/slam/minorwood.test`, `rules/slam/kickback.test`.

**Why.** Rick 2026-10-28 (specific kings), pack `rules/slam/rkcb-1430.notes.md`
"The keycard suit", "The queen ask", "Specific kings".

### 5.2 Keycard odds (`we.keycards_high`) and the asker's choice (`we.keycards_assume_high`)

**Computes.** `we.keycards_high(x)`: after an answer that is one of two counts
("1 or 4", "0 or 3"), the odds in percent that partner holds the higher count,
from the combined HCP range (mine plus partner's, his top cut to 40 less the
opponents' shown minimums) and my own keycards (0 to 2). It is a table lookup
over random solved deals **with an eight-card trump fit** (`keycards-fit.txt`):
a keycard ask is made with a fit, and a fit puts the trump king and the length
in the same hands (at 27 combined HCP "1 or 4" is four 52% in the
unconditional table, 75% with a fit). 100 when one count is left; 0..100
(unknown) without the hand or a table row.

`we.keycards_assume_high(x, style)`: bid six now on the higher count, rather
than sign off in five and let partner correct. True when the odds reach the
break-even `p* = L / (L + (1 - c) G)` of six over five (5.4) at this scoring
and vulnerability, with `c` the chance partner corrects a wrong stop: 0.9
always, 0.01 never, and 0.7 facing a strong teller (shown HCP floor 15 or
more) under `unless_strong`. The style is the card's
`roman_keycard:self_correct` (`always`, `never`, `unless_strong`; `true` reads
as `unless_strong`, `false` as `never`). Unknown without the hand.

**Reads.** Hand; partner's range and keycard answer; scoring, vulnerability;
the card's self-correct style.

**Code.** `keycard_odds_inputs` `eval.rs:1805`; `keycards_high` `eval.rs:2150`;
`keycards_assume_high` `eval.rs:2170`; `slam::correct_chance`
`slam.rs:375`, `slam::p_star` `slam.rs:344`, `SelfCorrect` `slam.rs:351`,
`STRONG_TELLER` `slam.rs:371`; `keycards::share_fit` `keycards.rs:22`;
the tables `keycard_table.rs:6` (unconditional, now read only by
`slam_odds`, `eval.rs:1902`) and `keycard_table.rs:141` (fit).

**Tests.** Rust: `keycards.rs:53`, `:73`, `:86`, `:109` (`four_keycards_need_strength`,
`a_fit_raises_the_higher_count`, `table_matches_the_pack`,
`fit_table_matches_the_pack`); `slam.rs:597` (`the_sign_off_break_even_follows_the_teller`).
Pack `.test`: `rules/slam/rkcb-1430.test`.

**Why.** Rick 2026-12-11 (rulings B, C, E on ambiguous answers: who settles
them, the bar depends on the partnership; grand interest keeps asking) and
2026-12-12 ("the bars are gone": the asker's choice is an engine primitive,
not arithmetic in rule files). Pack `rules/slam/rkcb-1430.notes.md`, "Ambiguous
answers: who settles them" and "The bars: a calibration study";
`rules/slam/keycard-odds/README.md`. Rule-side defines on top:
`kc_high(t)` (30 HCP on our floor settle an open count,
`rules/slam/slam-entry.bid:249`) and `grand_odds(t)` (all five keycards
possible, `we.keycards_high >= 50`, 35 combined, `slam-entry.bid:257`); they
are pack definitions, not engine terms.

### 5.3 Slam and grand odds (`we.slam`, `we.grand`)

**Computes.** Layer 1 of the slam judgment: the chance, in percent, of twelve
(`we.slam(x)`) or thirteen (`we.grand(x)`) tricks with x as trumps, from a table
of double-dummy counts over Pavlicek's solved deals (aggregates only), keyed by
trump class (major or minor), keycards missing from the pair (unknown, none,
one, two or more), the **combined role count** (24 to 40), the fit (8, 9, 10+),
the shortness class of the short-trump hand and the trump queen. Partner is
a range: his trump length, his declarer points (counted when he is the longer
hand) and support points (counted when he is the shorter), and, once he has
answered a keycard ask, the keycard classes weighted by `keycards::share`.
Each combination partner may hold is weighted by how often a single hand holds
it (`HAND_COUNTS`) and takes its chance from the cells at that combined count;
with equal trump length both hands' HCP and the larger shortness are used
(`HAND_JOINT`). Unknown (0..100) without the hand, a trump suit or a table row
(fewer than 30 deals).

**Role-aware counts.** The long-trump hand counts declarer points, the
short-trump hand support points (Rick, 2026-12-12, slam primitive by role;
4-4 either way): this is why the table's key is a role count and not HCP.

**Provides.** `we.slam(x)`, `we.grand(x)` (percent), and the inputs to 5.4.

**Reads.** My hand (exact); partner's `len`, `dp`, `tp`, `hcp`, the trump queen,
and his **length in each side suit as ranges** (`PartnerView::side`; Rick
2026-12-15: "keep track of suit lengths, one of the main components of the
grayness primitive"); keycard answers. The engine fills the side-suit ranges
from his knowledge. `slam::partner_view` builds the view from plain ranges
(`PartnerRanges`); the slam-odds benchmark calls it too (docs/slam-bench/).

**Reading the lengths (built, not adopted).** With `read_lengths` off, as
the engine plays today, only a shortness class his ranges settle is read
(a void, a singleton, none), and an unsettled class averages over all three
by the table's deals. This is the reading before 2026-12-15, kept as an
identity: `compare --limit 50`, 0 calls changed. With `read_lengths` on, two
more things are read:
- the classes his ranges leave possible: no void when every side suit has
  at least one card, none when a side suit can hold at most one
  (`slam::shortness_classes`);
- at equal trump length, only the shortness points his lengths allow
  (`slam::shortness_points_range`).

Open ranges read the same either way. Adoption needs the benchmark's L2R and
L2WR against L2 and L2W, then a switch in the engine.

**The counter behind a switch (`tuning.slam.odds`).** `table` (default) is everything
above. `counter` keeps the interface (`we.slam`, `we.grand`, `we.worth_*`, `slam::Odds`) and
changes the source of p11, p12, p13 and the three keycard classes: partner's hand is sampled
from his ranges (`tricks::deal::sample_partner`: the length vector at natural frequency, see below), the defenders are dealt from the
other cards, and `tricks::DeclarerPlan` counts declarer's tricks double dummy for the fixed
declarer (more trumps, then more HCP, then me) in x as trump (docs/TRICK-COUNTER.md section
13). The keycard classes are the samples split by the keycards the pair misses; "at his top"
is the same count with his HCP at his maximum, on half the samples. 200 layouts, seeded by
the whole input and memoised per thread, so one call asks the counter once however many
rules read `we.slam(x)`; about 25 ms a strain and input (native). Where the sampler finds
fewer than 10 hands the table answers. Reading partner never sees it: `slam_odds` needs my
exact hand. Identity with the switch off: `compare --limit 50` byte-identical.

**What the counter samples from (docs/TRICK-COUNTER.md section 15).** The slam odds read
`slam::SlamRanges`: the table's `PartnerRanges` and, beside it, partner's whole `HandRanges`
with the honour set his calls allow (A K Q J by suit, my cards out; `HonourFilter::full`). The
table reads the first and nothing else; the counter reads both. With his four lengths exact the
counter draws his hand by `tricks::deal::Exact`: it lists the honour holdings the set, the HCP
band, the keycards and the controls allow, weights each by the ways to fill the spots, and
draws by weight, uniform over the legal hands with no rejection; otherwise the earlier
rejection sampler (which now also reads the honour set). **Natural lengths (stage 2 of
docs/PATTERN-KNOWLEDGE.md, 2026-12-20).** `sample_partner`, the sampler under the benchmark's
ranged levels, `Src::Ranges`, and `odds::draw_partner`'s fallback after its 3,000 misses, no
longer draws each suit's length uniformly within its range and rejects totals other than 13
(which made 8-3-1-1 as likely as 4-3-3-3 after 1H-2H). It lists the length vectors the
ranges allow (each suit within its range and the unseen cards, summing to 13) with the weight
`prod C(free cards of the suit, length - honours placed)`, draws one by weight, then deals the
cards (the honours the ranges place put in, denied ones kept out) and keeps the hand if
`admits` takes it: uniform over the hands that fit, so every length vector comes at the share
of the real deals that have it, freaks at their real rarity (a few in ten thousand; no freak
cut, unlike the knowledge's reading, which the weights make unnecessary). Deterministic in the
seed; `rbb tricks layouts` prints what it draws (docs/TOOLS.md 4). `tricks::odds::counter_all` counts
every suit with a combined 7-card fit and notrump on one set of layouts, which keep partner's
hand so a caller can split them. Identity with `slam.odds = table`: unchanged.

**How good the count is (docs/TRICK-COUNTER.md section 16, 2026-12-20).** On single layouts the suit count
equals double dummy 73% of the time (78% in eight-card fits, 91% with ten or more), with a bias of +0.04 trick.
The contracts chosen by it, fresh deals: suit small slams said 78% made 75%, suit grands said 86% made 81%, notrump small
slams said 77% made 76%. Small slams on eight-card fits are still 5 points high, because the choice favours the layouts
it miscounts. `rbb tricks plan-batch` compares the count with double dummy on any deals, and
`--plan declarer-no<part>` switches a rule off.

**As played (`tuning.slam.make`, docs/TRICK-COUNTER.md section 18).** Both sources estimate
double-dummy (DD) tricks, and real declarers fall short of DD near the line. `slam.make = played`
(default `dd`: today, bit for bit) turns the DD chances into chances that the contract makes
as played, by the DD margin (tricks double dummy takes minus tricks needed), with the rates
`slam.make_rate.m2` (margin -2 or worse), `.m1` (-1), `.m0` (0) and `.p1` (+1), in percent; two
or more over always makes. The common file has the experts' (5, 21, 84, 97), the `brill` profile
CardBot's (7, 18, 81, 97). One place does it, `MakeRates::apply` (`slam.rs:338`), called by
`Ctx::slam_odds` (the terms `we.slam` and `we.grand`) and by `worth_of`'s break-even (`worth_*`
and the ask's expected value), so the table and the counter both read it: the odds hold the
chances of 11+, 12+ and 13 tricks, which give the margin's mass exactly (a small slam: P(10 or
fewer) = 1 - p11 at margin -2, P(11) = p11 - p12 at -1, P(12) = p12 - p13 at 0, P(13) = p13 at
+1; a grand: P(11 or fewer) = 1 - p12, P(12) = p12 - p13, P(13) = p13). Each keycard class
(`by_missing`) and the odds at partner's top are turned the same way. The five-level chance is not
measured and stays DD, floored at the six's so a six never makes more often than a five. The
menu (`slam.worth = menu`) reads the counter's layouts, not these odds, and is DD under either
setting for now. Notrump has no row: these odds are for a suit, and no notrump consumer reads them
(the measured NT rows, experts 80 and CardBot 75 at margin 0, wait for one).

**Code.** `slam::sums` `slam.rs:75`, `slam::odds` `slam.rs:222`,
`PartnerView` `slam.rs:16`; the assembly `Ctx::slam_odds` `eval.rs:1837`; the
terms `eval.rs:2211`; the table `slam_table.rs:8` (`SLAM_CELLS`),
`slam_table.rs:2461` (`HAND_COUNTS`), generated by
`scripts/slam_table_from_pack.py`.

**Tests.** Rust: `table_matches_the_pack`, `partner_view_reads_ranges_as_the_engine_did`,
`a_big_fit_is_likelier_than_a_small_one`,
`a_settled_queen_and_shortness_replace_the_average`,
`lengths_read_fully_narrow_the_classes` (all in `slam.rs`). Pack `.test`:
`rules/slam/rkcb-1430.test`, `rules/slam/slam-entry.test`. The CLI tool
`crates/cli/src/slam_check.rs` checks a table against deals.

**Why.** Rick 2026-12-12/13: "Tables first, simulation where tables run out"
(ROADMAP Phase C rulings); the odds per auction come later from the 10M deals
bid by our rules per card variant (keys are features of what the auction
revealed). Used in the pack by `rules/slam/rkcb-1430.bid:97` to `:110`
(`1x P 1M P 4M`). (`we.grand`'s old companion tuning, `grand.p_ask`, `grand.p_bid`
and `grand.ltc`, was read by nothing and is removed.)

### 5.4 Is it worth bidding (`we.worth_yes`, `we.worth_ask`, `we.worth_try`)

**Computes.** Layer 2: given the chance from 5.3, is a small slam (level 6) or
grand (level 7) in x worth bidding?

- `worth_yes`: the chance reaches the break-even
  `p* = L / (L + (1 - c) G)`, with G the IMPs (or 1 at matchpoints) gained
  when the slam makes over the contract one level lower, L the loss when it
  fails, and `c` the percent chance partner corrects a wrong stop (argument 3).
- `worth_ask`: not worth bidding blind, but worth asking for keycards:
  the expected gain of the ask, taking each class of keycards missing with its
  weight, the contract the rules play after each answer (`ask_contract`: six
  when at most one is missing, else five), at every trick count it leaves.
  Only before partner has answered.
- `worth_try`: worth bidding only with partner at the top of what he has shown
  (the chance recomputed with partner's range collapsed to its top: an
  invitation, a control bid).

**The menu behind a switch (`tuning.slam.worth`).** `break_even` (default) is everything
above. `menu` decides the same four answers from the menu's expected value
(`menu::worth`, docs/TRICK-COUNTER.md section 14, with Rick's rulings of 2026-12-16): the
layouts of tricks in x (the counter's under `slam.odds = counter`, the table's p11, p12 and p13
lumped under `table`) are valued contract by contract against the other table's contract
(game for a small slam in a major; 3NT for a minor, counted on the same layouts, when the
counter supplies it; six for a grand), at the bidder's IMPs or matchpoints, a failing slam
doubled with the yardstick's chance p (`rbb_engine::doubling`, the default p model, the
defenders' holdings from each layout). *Yes*: the best of the menu is the level or higher in x.
*Ask*: each class of keycards missing plays what the rules bid after the answer
(`ask_contract`), and their mean beats the best now. *Try*: the same "yes" at partner's top.
`c` credits a stop with the level's score on the layouts where the level makes, with chance
`c`, the break-even's own `c`. Off, bit-for-bit what it was (`compare --limit 50`
byte-identical); the switch never reaches the reading of partner. Measured in TRICK-COUNTER
14.2 (v1) and 14.5 (v2: counter + menu +76 IMPs pooled, z +0.7; table + menu changes nothing); not adopted.

**Code.** `slam::worth` `slam.rs:468`, `stakes` `slam.rs:329`, `p_star`
`slam.rs:344`, `ask_ev` `slam.rs:442`, `ask_contract` `slam.rs:419`, `score`
`slam.rs:284` and `imps` `slam.rs:274`; the term `Ctx::worth_of`
`eval.rs:1924`, `valuation_asked` `eval.rs:1968`, terms `eval.rs:2231`; under the menu
`menu::worth`, `menu::ev_corrected`, the input `menu::WorthInput` (built by
`Layer1::menu_input` in eval.rs from `Ctx::slam_layer1`) and the counter's
`tricks::odds::Counts`.

**Tests.** Rust: `slam.rs:498` (`scoring_matches_the_table`), `slam.rs:554`
(`an_ask_counts_the_five_that_goes_down`), `slam.rs:597`. Pack `.test`:
`rules/slam/rkcb-1430.test`. The menu: `menu::tests::worth_from_the_menu`,
`the_menu_agrees_with_the_break_even_on_a_lumped_major`, `correction_favours_the_stop`,
`eval::term_tests::the_worth_switch_is_identity_off_and_deterministic_on`,
`tricks::odds::tests::counts_split_by_answer_and_add_up`, `a_failing_slam_is_doubled_with_p`,
`a_minor_weighs_the_ask_against_three_notrump`, `notrump_is_counted_on_the_same_layouts`,
`doubling::tests`. Measured in the pack by slam-site A/B
(`rkcb-1430.notes.md`: `worth_ask` lost 366 IMPs on 57 boards on the `1x-1M-4M`
sequence because its answers bid six missing a keycard, so the rule uses
`worth_yes` only, `rkcb-1430.bid:99`).

**Why.** Rick 2026-12-12/13: "one shared break-even p* for all primitives"
(ROADMAP Phase C). The words are the family's own: yes / ask / try / no.

### 5.5 `slam_try` and `grand_try`, the slam bands

`slam_try` and `grand_try` are still **placeholders** (kept as such on
purpose, 2026-12-13: a real evaluator is the slam judgment of 5.3 and 5.4, not
a better count; no rule in the pack reads them): combined HCP at least 31
and 35 (`eval.rs:1339`, `eval.rs:1343`). They are public terms, but the term check refuses hand-dependent terms in a
context `when` (`eval.rs:4911`). The real slam
decisions use 5.3 and 5.4, the `slam_invite` / `slam` bands (2.1) and the
pack's `slam_values` defines. docs/BIDDING-MODEL.md section 5 and 3.16 record
that the slam routes, not the counts, were missing.

### 5.6 The best contract (`we.place`) and the worth of any ask (`we.worth_ask(<word>)`)

Rule language 12, `crates/engine/src/place.rs`. Two questions on one set of layouts:
which contract is best now, and does partner's answer to a question improve it by more than
it costs. Nothing here knows a convention: an ask is "the call each hand of partner's answers",
from a relay scheme or an answer list (CONTRACT.md, "Answer lists").

| Term | True when |
|---|---|
| `we.place(<call>[, !<taken>...])` | this call leaves us in the best contract still open. `P`: our own last bid, passed |
| `we.worth_ask(<word>[, <ask>[, <trump>[, <stepped over>...]]][, !<taken>...])` | the ask is worth more than that contract. Without `<ask>`, the next relay step |

**Inputs.** The actor's cards, what partner has shown (lengths, HCP, the honour set), the last
bid and whose it is, the vulnerability, the scoring, `tuning.slam.place.tie` (30) and
`tuning.slam.place.ask_margin` (0), both in hundredths of an IMP. At matchpoints a layout is a board won, lost or
tied, and `place::threshold` takes ten IMPs for a board: the tie of 30 is 0.30 IMP, or 3 boards in a
hundred (until 2026-12-19 it was read as 30 in a hundred, and the major-first order chose
contracts plainly worse). Opponents' doubles are not read.

**How.**
1. `tricks::odds::counter_all` deals 200 layouts, seeded by the position, every strain counted on
   the same deals. One count a turn serves both terms and every rule that asks them.
2. The contracts are 3NT and up, 4M and up, 5m and up, in strains of seven cards for certain, above the
   last bid (or that bid, when it is ours) and not `!taken`. The next relay step is taken
   without saying so. Scores are the menu's (5.4), a failing slam doubled with the chance of
   `doubling::p`, valued against the contract with the best mean score.
3. Best is the highest mean; within the tie a major comes before notrump, notrump before a minor, then the
   lower level. Exactly one call is true.
4. An ask groups the layouts by partner's answer; after an answer only the calls above it (or it) are
   open. Each group plays its best; the weighted mean less the best now is the gain. **So an
   answer above the likely contract has lost it**, by itself: over 4NT with clubs, 5D is worth
   what 6C is worth on the hands that bid it.
5. A group's contract is chosen on half its layouts (leaning on the rest of the sample) and valued on
   the other, both ways round, since the best of many on its own deals flatters.

Seven is open only when every holding partner may have gives us the trump ace, king and queen and the
three side aces (notrump: every ace and king), or when only sevens are left. The ace of a side suit one of
us certainly has none of (my void, or partner's when his calls show length 0) is not needed in a
suit contract: it is ruffed, and the trick count says whether the rest comes to thirteen.

**Unknown** to a reader, so it never changes what a call shows: a reader takes the call for the
highest rule that may have made it. **Keep the ask above the placements in priority**, or
partner reads the relay step as a contract and passes it (found in the trial, kk-relay-finish.md
10.1). Also unknown when a relay ask or a placement meets lengths that are not exact, when trump is short of
seven for certain, and when too few hands fit.

**How far it looks** (`tuning.slam.place.ask_depth`, a relay's word only). At 1, the default, an ask is
judged by its own answer: each is settled by the best contract after it, so an answer that leads only to a
better question is worth nothing. At 2 or more an answer may instead be followed by the next question, to
that many questions in all or until the scheme has none (`Scheme::next_ask`, `next_step`: the scheme
says what is asked and at which bid). Every later answer is charged for the contracts it has passed, as the
first is, so a likely contract is still not given up for an unlikely one. Whether to go on after an
answer is decided on the half of its layouts the contract is chosen on, itself split in two,
and valued on the other half; a group of fewer than eight layouts is not asked again
(`place::Values::settle`). The layouts and the seed do not depend on the depth. An answer list names no
next question, so a keycard ask looks one ahead at any depth. `tuning.slam.place.ask_depth_level` (1) is
the lowest level of the best contract now at which it looks further than one: at 6 only when that is a slam already,
where all of the gain is. Measured in kk-relay-finish.md 10.2 and 10.3.

**Tests.** `place::tests`, `relay::list::tests`, `crates/engine/tests/place.rs` (1430 from 4NT, 4C, 4D
and 4S, stepped-over calls, clubs over 4NT, a relay ask through the fixture scheme).

**Why.** Rick 2026-12-17/18: relay on while strain and level are open, never past a likely contract in
search of a less likely one; the meanings of the answers are data, one algorithm for every ask
(docs/kk-relay-finish.md sections 9 and 10).

## 6. Competition and doubling

### 6.1 The competitive answer (`we.compete`)

**Computes.** Whether our side should act, stop, double or defer after the
opponents bid a suit. A static answer from a small trick model (version 0):
the Law of Total Tricks gives the total (`F + G`: our fit plus their length in
their suit, where partner's likely length is read from his calls), the balance
of power splits it at `tuning.compete.hcp_per_trick` HCP a trick, and the split
is spread as a normal distribution over whole tricks
(`tuning.compete.spread`). Three scores are compared at the board's
vulnerability and scoring: they play their contract (`stop`), they play it
doubled (`double`), we play the cheapest bid in our strain (`act`, a failure
scored `p` doubled and `1 - p` undoubled). Act wins when it beats stop by
`margin` (points at IMPs, percent at matchpoints); in the direct seat with
partner still to call, `leave_to_partner` more. `defer` exists only where my
pass is forcing and partner's cards decide (the answers at the edges of his
range disagree). False where their contract is not a suit bid.

**Reads.** My HCP, my length in x and in their suit (the answer depends on the
hand only through these three, so a reader gets a condition on them,
`Setting::condition`, `compete.rs:417`); partner's shown ranges; the
opponents' floors; vulnerability and scoring; tuning `compete.*` (below).

**Provides.** `we.compete(x) is act | stop | double | defer`, bare
`we.compete is act` for some strain; `safe_level` per strain in the trace;
`Decision::compete` (`call --json`: `compete`, the scope, the inputs `F G T H
L P`, the scores, where the call made differs from the answer).

**Compete scopes.** `compete [name] [enforce] when <condition>` in a rule file
says where the engine evaluates the answer for its own calls (docs/LANGUAGE.md
section 4, "Compete scopes"). Enforced (the word, or `tuning.compete.enforce`):
`act` removes my pass (a pass a rule marks artificial survives) when a call
partner reads by its own rule admits the hand; `double` does the same for a
double; `stop` removes natural judgment and keep-alive bids (priority -4 and
below) above the strain's safe level; a pass there also denies the hands a
call would have carried. Not enforced: shadow mode, reported only. With no
`compete` declaration the engine never evaluates the answer for its own calls.
The only pack rule family on it today is `rules/competitive/compete-fit.bid`
(the defenders' fourth level with a known nine-card fit).

**Tuning.** `compete.enforce` (false), `compete.hcp_per_trick` (300),
`compete.spread` (125), `compete.margin` (0), `compete.leave_to_partner` (0),
`compete.p_partscore` (30: their chance of doubling a failing contract of ours
below the five level, percent) and `compete.p_high` (50, from the five level).
The pack's `tuning/common.toml` declares none of them; the built-in values
play.

**Code.** `compete.rs:1` (module), `Setting` `compete.rs:101`, `Setting::new`
`compete.rs:177`, `eval_strain` `compete.rs:301`, `edge_answer` `compete.rs:356`,
`eval_hand` `compete.rs:393`, `condition` `compete.rs:417`,
`CompeteTuning` `compete.rs:60`; shared pieces `model.rs:1` (`PartnerModel`
`model.rs:209`, `TrickModel` `model.rs:160`, `score` `model.rs:22`);
the term `Ctx::compete_cond` `eval.rs:787`; engine integration
`CompeteTrace` `engine.rs:180`, enforcement `engine.rs:1399`, `1641`, `1722`,
`1757`, `1847`.

**Tests.** Rust: `compete.rs:696` (`the_design_example_acts`), `:754`
(`the_condition_is_the_evaluation`), `:789` (`morphs_cross_the_edges_once`),
`:836` (`a_stack_doubles`), `:843` (`their_bid_over_our_game`);
`tests/compete.rs:62` (`no_scope_no_trace_and_shadow_changes_nothing`), `:103`
(`enforced_act_never_misdescribes`), `:122` (`an_enforced_pass_denies_the_act_hands`).
Pack `.test`: `rules/competitive/compete-fit.test`,
`rules/competitive/total-tricks.test`.

**Why.** Rick 2026-12-10 (we-compete design and decisions; the design doc
`docs/phase-b/we-compete.md`, with a header note on what is stale). docs/BIDDING-MODEL.md 3.13 (who declares is decided by
competing) and 3.15 (competitive judgment); pack
`rules/competitive/compete-fit.notes.md` (bba-gap study 2026-12-11). ROADMAP
Phase C: the competing ladder is the last family to be rewritten onto it.

### 6.2 The forcing pass and their bid over our game (`pass_forcing`, `they.over_our_game`)

**Computes.** `pass_forcing`: my pass would be forcing. Public (both partners
compute it from the auction alone): RHO's bid holds the contract, partner has
not called over it, and one of: we are in a game force; the shown power is ours
(the middles of our likely HCP sum to at least `power_majority`) and they bid
at the three level or higher over our part score; or they bid over our game and
the shown power is not theirs. A rule may `sets forcing=round` only under a
context or `when` that names `pass_forcing` (`rbb bid check` refuses it
elsewhere); the pass survives a game force. `they.over_our_game`: their last
bid holds the contract and was made over our game.

**Code.** `compete::pass_forcing` `compete.rs:627`, `over_our_game`
`compete.rs:602`, `is_game_bid` `compete.rs:592`; terms `eval.rs:1299`,
`eval.rs:2387`; `Engine` use `engine.rs:1555`.

**Tests.** Rust: `compete.rs:843`; `tests/compete.rs:158`
(`pass_forcing_is_public`), `:185` (`a_forcing_pass_survives_a_game_force`),
`:219` (`bid_check_refuses_a_forcing_pass_elsewhere`); `tests/interpretation.rs:219`
(`a_round_force_ends_when_the_opponents_act`).

**Why.** docs/LANGUAGE.md "The forcing pass" (we-compete §5.1); Rick
2026-11-27 (forces come from the auction's shape, docs/BIDDING-MODEL.md 3.11).

### 6.3 Doubling, and the doubling chance p

There is no single "doubling" term in the engine. What exists:

- **`double` and `stop` answers** in `we.compete` (6.1), with a fixed `p`
  (`compete.p_partscore` 30, `compete.p_high` 50) for the contract we bid.
- **Rule-side doubles**, written as conditions on trump tricks, quick tricks and
  trump length (`penalty-doubles.bid`, `maximal-doubles`, sacrifice doubles).
  Rick 2026-12-03 (docs/BIDDING-MODEL.md 3.17): doubles are judged on trump
  tricks, not frequency; Rick 2026-12-05 (memory "Double conditions by DD"):
  thresholds on doubles come from DD feature studies (P(set) by feature,
  halves agreeing), not by eye. The terms they use are `quick_tricks`,
  `they.fit(x)`, `they.level`, `they.over_our_game`, `favourable`.
- **The p model** (docs/TOOLS.md 2.2): the chance the opponents double a failing
  contract, fitted by `doubling_model.py` from the auction type, level, game or
  slam, vulnerability, undertricks and the doubler's trumps and strength; the
  profiles are brill, bba, natural, expert-imp, expert-mp, expert-bam, and
  `default` (the mean of BBA and Brill). It is a **measurement** tool: the
  errors verdict (`errors_diff.py`, `self_ab.py`, `conv_ab.py`, `--p-model`)
  charges a contract that went down undoubled above par `p x doubled +
  (1 - p) x undoubled` (Rick 2026-12-05). **p is not a setting in the engine** beyond
  the two constants above; the planned `they.double_rate` (BIDDING-MODEL 3.15)
  and a `p` read by the valuation do not exist.

**Why.** Rick 2026-11-28 (sacrifices expect a double, one-level part scores
almost never; opponents p = mean(BBA, Brill)); 2026-11-30 (tune our doubling
toward experts); docs/reviews/2026-12-05-sacrifice-double-features.md,
docs/reviews/2026-12-06-partscore-double-features.md. ROADMAP Phase C lists
`we.sacrifice` and `we.penalty` as terms still to come.

## 7. Auction state primitives

These read the position, not the hand. They matter to the primitives above
because partner reads a call by them.

- **`artificial_contract`**: our side made the auction's last bid, a rule marks
  it artificial, and it answered no question of partner's: passing it out would
  play a contract nobody chose. `Position::artificial_contract`
  `position.rs:235`; test `position.rs:523`.
- **`last_artificial`**, **`unread`**, **`named(x)`**, **`bypassed`**,
  **`jumped`**: how a seat's last call reads. `Position::last_artificial`
  `position.rs:261`; test `position.rs:560`; `eval.rs:5227`.
- **`opening`, `bids`, `has_bid`, `passed_hand`, `game_reached`, `they.*`
  state**: plain position reads, `eval.rs:1270` to `1340`, `eval.rs:2346`.
- **`we.forcing`, `we.gf`, `we.systems_on`**: side state set by `sets forcing=`
  and by the notrump system coming on; docs/CONTRACT.md "State: `sets` and
  questions"; Rick 2026-11-27 (forces come from structure).

## 8. The knowledge the primitives read

Not a term, but every primitive above depends on it: the narrowing that turns
each call's `shows` into ranges on the actor's hand. `SeatKnowledge::add_meaning`
`knowledge.rs:645` takes a call's resolved condition and narrows HCP, lengths,
points, support points, declarer points and the honour set; freak patterns are
excluded until shown (the 99.9% most common patterns, `knowledge.rs:983`; Rick
2026-11-25, docs/BIDDING-MODEL.md 3.5). Tests `knowledge.rs:1882` to `2130` and
the soundness property `eval.rs:5555`
(`narrowing_never_excludes_a_hand_that_fits`). The review of what each seat is
known to hold is `explain-auction` (`review.rs`, docs/CONTRACT.md "Tools for a
conventions author").

**Asks and top slices** (`reading.ask_top_slices`, rule language 6; design
docs/drafts/forcing-ask-denials.md on branch `forcing-ask-denials`, Rick
2026-12-13). Reading a call also denies every outranking candidate
(`advance_from`, the negative-inference loop). With the key at `skip`, a call
whose rule is `artificial`, `sets forcing=round|game` and whose own `shows`
leaves every strength top (HCP, both totals, declarer points) at its
unconstrained value (`own_reading`) does not deny a **top slice**
(`is_top_slice`): a candidate whose conditions, added to the ask's own reading,
raise a strength floor and lower no top. Shape denials (floor no higher than
the ask's) and band denials (a top of its own) stay. Default `deny`, which
reads every call as before. The test is the ask's own reading, not the
caller's ranges, so a top an earlier call put there (a one-level response's
"would have jumped") neither blocks the skip nor is lifted by it. Tests
`crates/engine/tests/ask_top_slices.rs` (the design's seven cases and the
soundness run `skipping_never_excludes_a_hand_that_bids_the_ask`).

**Disjunctions are narrowed branch by branch.** A constraint that splits into
cases (`a | b`, a denied conjunction `!(a, b)`, or a conjunction with a
disjunction among its terms, `a | b, c`) is narrowed case by case against
every constraint recorded before it, and only then are the cases joined
(`SeatKnowledge::added`, `narrowed_by_branches`, `narrow_within`): a case an
earlier call excludes drops out, and the others keep what those calls leave
of them, relations such as `S>H` included. So 1S then new minor forcing
(`S>=5 | H>=4, points>=11`) reads five or more spades, not the hull's
four-plus. Tests `knowledge.rs`
`each_branch_of_a_disjunction_is_narrowed_by_the_earlier_calls` and the
soundness property (`narrowing_never_excludes_a_hand_that_fits`, with
disjunctive entries added to its list).

**Strength and honours hold jointly** (`joint.rs`, Rick 2026-12-19). A range an
attribute cannot hold a call that shows two kinds of hand: "9-11 HCP, or 15+
with four controls" leaves 9 or more and any controls, and "three controls"
afterwards used to leave 9 or more still. Each holding of the sixteen honours
fixes the HCP, the controls, the keycards and every suit's quality together, so
the seat's honour set keeps only the holdings on which none of its conditions
(`SeatKnowledge::conditions`: everything shown and denied) is certainly false,
and its HCP are what those holdings are worth (`settle_honours`, after each
call; `settled`, for the view of a seat with my own honours taken out). Nobody
chooses which kind of hand it is: both stay until an answer rules one out. What
a holding does not settle (a length still open, tens, a term `joint` does not
read) is unknown and excludes nothing. A condition that would leave no holding
is passed over. Only for a seat whose calls spoke of honours: no other has a
set. Conditions are kept by number, lengths and point weights (8 KB each at
most, 1,024 a thread). The trick counter asks the same conditions of each whole
hand it draws (`joint::Shown`, docs/TRICK-COUNTER.md 15.5). Tests `joint.rs`
(`an_answer_rules_out_one_kind_of_hand`, `both_kinds_stay_until_an_answer_decides`,
`open_lengths_rule_nothing_out`, `a_hand_and_its_holding_agree`).

### 8.1 The grey level (`rbb_engine::grey`, not a term)

**Computes.** How much is known about one hidden hand, 0-100 (100 nothing
known, 0 the hand's bridge class known), from a viewer's seat or the public
view (JUDGMENT-TOOLS §1.1a). The bridge class is the four suit lengths and
which unseen A, K, Q, J the hand holds; spot cards are not told apart. The
grey is the entropy of the class over the hands the knowledge allows, each
class weighted by the real hands it covers, as a share of the entropy with
nothing known; two parts beside it, **shape** (the lengths) and **honours**
(the placement given the lengths), which add to the whole. HCP, keycards,
the trump queen and controls enter as constraints on the same classes.
`grey_cards` is the older card-count measure. The **decision grey**
`grey_q` is the entropy, in bits, of one decision's quantity (game: stop, try
or bid, the `we.game` cuts (2.4a) on the combined count, `game_points` and
`invite_points`, three values where all are possible from my seat; slam entry: that and second-round controls; grand:
his keycards, trump queen and side kings; 3NT: his stoppers where I have
none), over log2 of the values it can take from my seat.

**Reads.** `SeatKnowledge`: HCP, the four length ranges, balanced, freak,
declarer and support points, the honour set (`hon`); the viewer's cards.
Not read: quarter points, free-form `shown` expressions, control-bid state.

**Provides.** No term. A library call (`grey::grey`, `grey::grey_q`) for the
review, the panel and the decider; the slam benchmark's grey columns (a later
PR). **Logged** (Rick 2026-12-15; no rule or trigger reads it): on each row of
the review (`Engine::add_grey`, `review_grey.rs`), per seat, whole / shape /
honours from the public view and from the bidder's seat, and the bidder's
`grey_q` for each decision that applies (game, slam, grand, 3NT stoppers; the
definitions are in docs/CONTRACT.md "Grey in the review"). `explain-auction
--json` always carries it, its text under `--grey`; `bid-pbn --json --grey`
and `compare --grey --json` log it per call, off by default. Uniform tallies (HCP, lengths, honour chances), the panel's first
"suspected" values.

**Code.** `crates/engine/src/grey.rs` (`grey`, `grey_q`, `baseline`,
`HandRanges`, `from_knowledge`); `slam::PartnerRanges::from_hand` follows in
Phase B.

**Tests.** Rust, `grey.rs`: the hand-computed cases, the doc example, the
monotonicity property (the total rises by at most half a point on random
narrowing; parts may trade, see JUDGMENT-TOOLS §1.1a), the HonSet path
against the filter path; reference values from the prototype `proto.py`
(GREY-SPEC.md) to 1e-9.

**Why.** Rick 2026-12-09 (grey level, spot cards ignored), 2026-12-15
(build it in Rust; suit lengths a main component). The game decision's q is
three-valued, stop / try / bid, not binary: this follows Rick's 12-15
approval of the grey definition with the `we.game` cut points (the spec's
Q4 first read it binary). Exact by enumeration:
a few ms. Known vs suspected: only hard constraints lower it.

### 8.2 Relay answers (`relay.answer`, `sets relay=`, `partner.relay.*`)

**Inputs.** The teller's shown exact pattern, the stage (a count ask with
its floor, or the m-th walk ask, entered normally, after a low count or by a
shortcut: the scheme's stages), the cap (steps from the ask up to the
scheme's last bid) and his holding of the sixteen honours. All but the
holding are public (`SideState::relay`, set by `sets relay=`). Since rule
language 11 the function is **data**: the code below is generic, and what it
computes (the count's weights, the scan, the groups, the stages, the
sign-off calls, the variants) is the convention's scheme file in the pack
(`*.scheme.toml`, CONTRACT.md "Relay answers").

**Outputs.** `relay.answer`, an int step (my hand); for the asker the
honour set of the teller narrowed to the holdings giving that step; the
control floor, `partner.relay.ready|counted|more|next`, `relay.room(call)`.

**Code.** `rbb_engine::relay` (`scheme.rs` the file and registry, `walk.rs`
the walker, `table`, `Scheme::items`), `honours::value` (the frozen terms
`relay_walk(stage, S, H, D, C, arg, cap, scheme)` and `relay_count(scheme)`), `eval.rs`
(`relay_attr`, `relay_seat_attr`), `engine.rs` (`relay_ask`, `end_relay`).
The walk is replayed from its start on each holding because the cursor is
not public (design 10.1). Items: ace-king of every long suit but the last in
scan order, then queens, jacks, then the singleton king. Five readings the
book leaves open (design 10.9, q1-q5) are switchable
(the scheme's `[variants]`, `RBB_RELAY_VARIANT`); the pack notes record the
one adopted and its basis. No distorted shapes in v1 (q6).

**Room (`relay.room(<call>)`, E5).** After the worst answer partner can give
to my next relay, is `call` still a call I can make that is not the relay?
The next relay is the cheapest call above the last bid that is not a
sign-off (`Scheme::steps_over`, from the scheme's `[stepover]`: KK's 3NT, and
game and above in a suit the teller has shown six or more of; the same set `step(1 skip 3N long6)` skips,
E6). The teller's answer n is the n-th cheapest bid above that ask, over
every holding he may have less my cards (`relay_next_spec`, the same spec as
`partner.relay.next`). An answer leaves room when it is the call or a
cheaper bid in the call's strain (I pass: a cheaper sign-off in the same
strain), or when the call lies above it and is not the relay after it. The
other case is the Death Response (Ch. 13 p. 193, Ch. 14 pp. 226-227, Ch. 17
p. 378): the answer one step under the planned sign-off turns the sign-off
into a relay. The 4D puppet adds nothing to this: while it is on (the
answer at 3NT or lower) the relay is at most 4C, so every sign-off from 4H
up is already above it. False when some answer leaves no room, true when
none does, unknown when I do not see the hand (a reader, who must never
find the asker's rule impossible: the gate rule, choose never read), the
pattern is not exact or no call is known. A hand term (refused in a
context's `when`). Shape-phase room is the coding table's, not the engine's.
Code: `eval.rs` `relay_room`; tests `tests/relay_room.rs`.

**Tests.** `relay/` unit tests on the test scheme (worked holdings, items, the
round trip through the honour set, the old walker against the new), the pack's `kk-relay-answers.test` (generated from
an independent Python walk) and `kk_examples.py --only ch13,ch14,ch15`.

**Rulings.** Rick 2026-12-16 (KK Relay built regardless; jacks in the
honour set; no distorted shapes in v1); the doubles and bids during the
relay: our own rule (design 4.4).

### 8.3 The reading check (`rbb bid-pbn --json --check-readings`, not a term)

Does partner take a call the way it was meant? Two questions on every call of a bid deal:

- **The rule.** A caller picks the highest rule his hand fits; partner, who does not see the hand, reads the
  highest rule that may have made the call. When they differ (`reading.chosen`) and the meanings
  differ, the two have parted: he answers a question nobody asked, or passes one.
- **The hand.** `SeatKnowledge::misses`: HCP, points, lengths, balance and the honour set
  (`HonSet`) the reading allows, against the hand that made the call.

It sees only what our own robot bids. A partner who bids by other rules needs the replay of
his auctions (docs/WORKFLOW.md 5b, `probes/tools/bba_positions_check.py`).

**Tests.** `bid_pbn::tests::a_misread_call_says_so_when_asked`; what the check found in KK Relay is in
the pack's kk-relay.notes.md.

## 9. The tuning layer

**Computes.** Nothing by itself: it supplies the constants the primitives read.
Tuning values are Rusty's private numbers and switches, set per robot by
**profiles** (pack `tuning/common.toml` declares every value; a
`tuning/<profile>.toml` overrides some). They are not card vocabulary and carry
no stability promise (docs/CONTRACT.md "Tuning").

**Which profile a side plays**, first match wins: an explicit choice
(`--tuning P`, `--set tuning=P`, a `.test` card line's `tuning=P`, WASM
`cards.tuning`); the card's `metadata.tuning`; during the migration
`general.system = brill`, else `general.style = bba | gib | standard`; else
`common.toml` alone. A value: `common.toml`, then the profile, then
`--set tuning.<key>=v`. The profiles in the pack are `bba`, `ben`, `brill`,
`gib`, `standard`.

**What the engine reads by name** (`ENGINE_TUNING`, `tuning.rs:29`), without
the `tuning.` prefix: `valuation.nt_length_points`,
`valuation.game_points.{mp,imps_nonvul,imps_vul}`,
`valuation.invite_points.*`, `valuation.slam_points`, `valuation.power_majority`,
`valuation.hand_quality.*`, `valuation.good_hand.*`,
`valuation.hand_quality.fitted.<table>` (`FITTED_PREFIX`), `compete.*` and
`slam.odds` (an enum, `table` or `counter`; 5.3), `slam.make` (an enum, `dd` or `played`) with
`slam.make_rate.{m2,m1,m0,p1}` (5.3) and
`reading.ask_top_slices` (an enum, `deny` or `skip`; section 8). A name the pack does not declare falls back to the built-in default
(`Valuation::default` `facts.rs:153`); the pack today declares the
`nt_length`, `game`, `invite`, `slam_points`, `hand_quality` and `good_hand`
keys, and the fitted tables, not `power_majority`, `compete.*` or
`reading.ask_top_slices`.
`rbb bid check` warns about the undeclared ones (`missing_engine_names`,
`tuning.rs:492`).

**Code.** Selection and precedence `tuning.rs:305` (`select_profile`),
`tuning.rs:354` (`resolve`), `--set` splitting `tuning.rs:214`; engine
values `Valuation::for_side` `facts.rs:188`; the parser and checker are
`bidspec::tuning`; CLI `rbb tuning show | diff` `crates/cli/src/main.rs:1994`.

**Tests.** Rust: `tests/tuning.rs:126` (`loads_tuning_and_profiles`), `:143`
(`param_and_priority_follow_the_profile`), `:188` (`engine_values_follow_the_profile`),
`:205` (`selection_and_precedence`), `:301` (`set_words_are_split`), `:317`
(`refuses_unknown_names_and_old_languages`), `:359`, `:385`, `:420`.

**Why.** docs/phase-a/tuning-layer.md (approved by Rick 2026-12-05; seven
recommendations; only agreement values at first, judgment thresholds in Phase C);
Rick 2026-12-05 "values to card, judgment to primitives".

## 10. Planned, not built

Listed so nobody searches for them. ROADMAP Phase C, section 5.6: `we.game`'s
table model (layer 1, `we.game_odds`, and the switches; the cuts model is
2.4a), `we.sacrifice`, `we.penalty`, `we.best_strain`, a `they.double_rate`
reading p, the grand-slam ask words (`we.grand_ask`, `we.grand_bid`; removed
in the 2026-12-13 cleanup together with the dead `grand.*` tuning), and the
live simulator (`crates/sim`, docs/SIM.md): built, not yet characterized, and
no rule or term calls it. Judgment-tool ideas (sensitivity, sim triggers) are in
docs/JUDGMENT-TOOLS.md; the grey level is built (8.1).

## Inconsistencies found while writing this

Items 1 to 7 were fixed in the cleanup of 2026-12-13 (rbb PR `primitives-cleanup`,
pack PR into `bottom-review`); what was done:

1. `docs/phase-b/we-compete.md` is now on main (copied from branch `b3-design`,
   with a header note that the build has since happened and its estimates and rule
   positions are stale).
2. The dead `grand.p_ask`, `grand.p_bid`, `grand.ltc` tuning and
   `Valuation::grand` are removed; the terms `we.grand_ask` / `we.grand_bid` were
   not registered. The pack does not mention them.
3. The pack notes (`keycard-odds/README.md`, `rkcb-1430.notes.md`) now say
   `we.keycards_high` reads the fit-conditioned table; the comments in
   `rkcb-1430.test` say the 95 / 60 bars were replaced by `we.keycards_assume_high`.
4. `slam.rs` cites the keycard-odds README, which exists, and says the slam
   table's own source file is not in `bottom-review`.
5. `slam_try` and `grand_try` stay placeholders, now marked as such in 5.5 (a real
   evaluator would be a new judgment, not a trivial fix).
6. BIDDING-MODEL section 5 and its captaincy section are corrected:
   `partner.keycards`, `partner.controls` and `partner.losers` are tracked; no
   pack rule reads the per-call `captain` at all (the auction state `we.captain`, §2.4, came later and is read by slam-entry).
7. TOOLS 2.2 says `we.compete` uses fixed p constants; the engine's `hand_quality`
   and `good_hand` defaults now equal the pack's declared values (1.3).

Still open:

8. **`invite_points.imps_vul` (25) is above `game_points.imps_vul` (24)**, so
   the vulnerable-IMPs `invite` band (`invite - p.hi ..= game - 1 - p.lo`) is
   empty opposite a partner whose likely range is narrower than two points.
   Intended (Rick, 2026-12-13, BIDDING-MODEL 3.18 follow-up): vulnerable at
   IMPs we bid game rather than invite. Lowering it to 23 was tested and not
   adopted (145 boards changed; VERDICT -30, halves differ; -257 at p = 1,
   halves agree; the loss mostly 1x-1y-1NT through `responder-rebids.bid`).
