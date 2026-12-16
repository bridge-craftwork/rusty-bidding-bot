# The trick counter: declarer play as a slam primitive

Design, not built. Approved for writing by Rick on 2026-12-15. Nothing in the
engine, the rules or the benchmark changes with this note.

**What it proposes.** A code primitive, `rbb_engine::tricks`, that counts
declarer's tricks the way a declarer plans the play: losers suit by suit,
then the ways to get rid of them (ruffs, a long suit, discards, finesses),
with the opponents' splits and honour positions as probabilities. Its
output is a distribution P(t), t = 0..13, per strain, for a fixed declarer.
That distribution feeds the menu (`rbb_engine::menu`: game, five, six and
seven per strain, doubled contracts later), whose best expected value
replaces today's break-even `p* = L / (L + (1 − c) G)` (approved earlier;
the break-even retires with this work). It replaces the table lookup behind
`slam::odds`, `we.slam` and `we.grand`, or stands beside it until the
benchmark says which is better.

No neural networks and no fitted model in the shipped code: the counter is
rules of play written as code, and its only numbers are card-combination
odds, which are arithmetic. A regression over the same indicators is built
as a yardstick only (section 7.3).

**Read with:** docs/slam-bench/SCORER.md and SCHEMA.md (the benchmark),
the checkpoint-3 report (`bcc-worktrees/slam-bench-runs/r1/report.md`, not
committed), docs/PRIMITIVES.md 5.3-5.4 (today's odds and `worth`) and 8.1
(grey), docs/JUDGMENT-TOOLS.md 1-2, docs/SIM.md, docs/SIM-TRIGGER-PROOF.md,
docs/BIDDING-MODEL.md 2 (captaincy) and 5 (controls), and the reveal
inventory (`bcc-worktrees/slam-reveal-inventory/docs/slam-reveal-inventory.md`,
commit 93c841f).

---

## 1. Why: what the benchmark says (checkpoint 3)

16,935 cases: a fixed N/S pair, E/W dealt again 100 times under "E/W silent",
every deal solved double dummy. Regret is IMPs a board lost against the
menu's best under that truth. Headline weights (cell × min(1/P11, 10)).

| Arm | imp_nv | What it is |
|---|---|---|
| A0.L4 | 0.88 | today's odds and today's `worth`, partner's band, exact shape, keycards and queen known |
| A1.L4 | 0.78 | today's odds, the menu's best instead of `worth` |
| W | 0.21 | today's `worth` fed the **true** chances |
| check_best | 0 | the menu's best under the truth |

What that says about the odds, not the decision rule:

1. **The odds are the loss.** With perfect chances `worth` loses 0.21; with
   today's chances at L4, 0.78 to 0.88. About 0.6 IMP a decision is the
   estimate.
2. **It grows with fit length**: A1.L4 loses 0.56 on 8-card fits, 0.91 on
   9, 1.47 on 10+. Long fits are where ruffing, discards and side-suit
   establishment decide the count, and where a point count says least.
3. **No 8-card fit: 0.80 in every arm.** There is no notrump slam estimate,
   so every arm plays 3NT.
4. **Controls have no input** (Shapley value 0 by construction), and the
   L5 level (every A, K, Q, J placed) cannot lower regret below L4's,
   because nothing in the table reads where the honours are.
5. **P(12) runs about 0.03 low at L2-L4** (mean estimate 0.36 against
   0.39), and far low at L0.
6. The function moves the most on trump length (trump−1 moves P(12) by
   −0.14) and shortness, the least on the queen (36% dead).

The table counts points and classes. It cannot see that KQ opposite Ax is
worth two tricks more than the same points opposite a singleton, or that a
fifth trump opposite a void is a ruff while opposite a doubleton it is
nothing. A declarer sees both. Rick's direction (2026-12-15): build the
declarer's knowledge, not a better statistical fit.

---

## 2. What the counter is

```
tricks::distribution(me: &Facts, partner: Partner, strain, declarer, opts)
    -> TrickDist { p: [f64; 14], plan: PlanSummary, parts: Parts }
```

- `partner` is either a hand (`Facts`, the benchmark's L6 and the per-sample
  call of section 5) or `grey::HandRanges` (what the auction knows; section 5
  turns it into hands).
- `strain` C D H S NT. `declarer` is fixed as the benchmark fixes it: in a
  suit, the hand with more trumps (ties: more HCP, then North); in NT, the
  hand with more HCP. The counter never chooses the declarer (the benchmark
  reports the better-declarer figure beside, `fixed_vs_better` 0.05).
- `opts`: `mode = dd | sd` (section 4), the target levels to plan for, the
  number of samples, the seed.
- `parts` carries the plan's components for diagnosis (losers by suit, ruffs
  taken, tricks from the long suit, finesses taken and their odds, the
  lead's cost), the way `explain-auction` carries knowledge.

It reads no auction and no rule, like `slam.rs` today. The engine fills its
inputs from the knowledge; the benchmark fills them from clue levels.

### 2.1 Layer A: one suit at a time (a precomputed table)

For every holding of one suit between declarer and dummy (which cards each
holds, spots below the ten treated as equal, as the grey's bridge class
does), and every way the remaining cards of the suit can lie between the
defenders, the table gives the tricks the suit produces and how it must be
played:

- **tricks by layout**, double dummy for that suit alone (declarer always
  guesses right);
- **the best fixed line** for a target number of tricks: the line declarer
  chooses before seeing the layout (cash from the top, finesse toward a
  tenace, duck one, play for the drop), and its tricks by layout. This is
  the classic suit-combination problem. The standard references, cited by
  title only and with the rules written here in our own words: the suit
  combination tables of *The Official Encyclopedia of Bridge*, Roudinesco's
  *The Dictionary of Suit Combinations*, Kelsey and Glauert's *Bridge Odds
  for Practical Players*, Borel and Chéron's *The Mathematical Theory of
  Bridge* (split odds);
- **losers** in the suit (tricks the defence must take in it if declarer
  only plays it from the top), **winners** (tricks without losing the lead),
  and **tricks after giving up the lead k times**;
- **entries** it gives each hand (how often each can be reached in the
  suit), and whether the line needs a lead from a particular hand (a
  finesse);
- **blocked**: the winners in the short hand that must be cashed first.

The table is generated offline by a small single-suit solver (a few hundred
lines; no external code) and compiled in, as `slam_table.rs` is generated
today. Size: with spots merged, a few hundred thousand holdings, each with
its layouts grouped by (defenders' lengths, honour placement); stored as
compact rows, of the order of 10-30 MB uncompressed, less once identical
rows are shared. If that is too large for the WASM build, the table keeps
the common holdings and the solver runs at load time for the rest (open
question 6).

### 2.2 Layer B: the plan for a strain

With both hands and one layout of the defenders' cards, the plan counts
like a declarer.

**In a suit contract** (declarer = long-trump hand, dummy = short):

1. **Trumps.** Tricks and losers from layer A, at the split and honour
   position of this layout (the queen, a missing K, a 4-0 break). The trumps
   needed to draw theirs: their longest holding, less ruffs that draw it.
2. **Losers per side suit**, counted from declarer's side (the long-trump
   hand), as a losing-trick count with the honours opposite: KQ opposite Ax
   is no loser, Kx opposite Ax is one, a king opposite a singleton is a
   loser plus a wasted value (duplication). A loser the defence can take
   before declarer regains the lead is a **quick loser**; the count of quick
   losers against the lead decides slams.
3. **Ways to remove a loser**, each with its price, tried in order of
   certainty:
   - **ruffs in the short-trump hand**: dummy's shortness against
     declarer's length, limited by dummy's spare trumps (dummy's length
     less those needed to draw trumps, and less one when an over-ruff is
     possible at this layout). Ruffs in the long hand gain nothing and are
     not counted, except on a dummy reversal, which the plan tries when
     dummy's trumps are good enough to draw theirs;
   - **a long side suit**: established by ruffing (needs trumps and entries
     back to it) or by giving up the lead (needs the losers to be slow), its
     extra tricks at this layout's split;
   - **discards** of declarer's losers on dummy's established winners, or
     the reverse, when the lengths differ;
   - **finesses** in layer A's fixed line, whose result is decided by the
     layout (a probability over the layouts);
   - **promotion**: a suit with the honours split between the hands (QJ10
     opposite Kxx) gives tricks only after the lead is lost; counted as
     tricks after giving up the lead once.
4. **Timing**: every removal that needs the lead given up is allowed only if
   the defence cannot cash its tricks first. A slam with two quick losers
   is down whatever comes later.
5. **The opening lead** (section 4.2) picks which suit the defence attacks.

The plan is the best of a small set of candidate plans (draw trumps then
establish; ruff first; crossruff; dummy reversal; establish the side suit
before drawing), each a short script over the counts above. That set is
where most of the work and most of the iteration will be.

**In notrump** (declarer = the stronger hand):

1. **Top tricks**: winners in each suit without losing the lead, unblocked
   with the entries the hands have.
2. **Long-suit tricks**: layer A's tricks after giving up the lead k times,
   at this layout's split, if the entries let declarer return to cash them.
3. **Stoppers**: each time declarer gives up the lead, the defence cashes
   its long suit if it is not stopped; tricks lost so are subtracted (a
   6NT that must give up the lead once survives only with every suit
   stopped against the defenders' two-trick suit).
4. **Finesses and two-suit plans**: as in a suit contract, from layer A.

Not counted in the first version: squeezes, endplays, trump coups, the
defence's errors. Double dummy finds squeezes and endplays, so the dd mode
will undercount a little where they exist (section 7.1 measures how much).

### 2.3 From layouts to P(t)

The counter deals the defenders' 26 cards (or 39 less partner's when
partner is sampled, section 5) M times, evaluates the plan on each, and
histograms declarer's tricks. M = 200 to 500. A layout's evaluation is
table lookups and a few dozen integer operations: about 1-3 µs. Exact
enumeration over the defenders' length vectors (hypergeometric weights) is
possible and deterministic, but the per-suit honour placements multiply
it: about 100-500 length vectors with appreciable weight times the
placements, roughly 1-10 ms a strain, against well under 1 ms for M = 300
sampled layouts. Sampling it is; seeded by position (as `rbb sim` is:
FNV-1a of the position's text), so it is reproducible and two candidates
see the same layouts.

**Conditioning on the auction's silence** (the benchmark's E/W are silent):
silent defenders hold fewer long suits than random ones, so bad breaks are
a little rarer. Version 1 deals unconditioned and notes the bias (the
counter is slightly pessimistic on breaks). Version 2 weights each layout
by the chance both defenders pass, from a small table built once by
dealing defenders' hands and asking our engine on 21GF-DEFAULT, as the
benchmark's silence check does, keyed by the defender's longest suit and
HCP. In the engine, the defenders' own ranges (from their calls) condition
the layouts the same way, the sim's sampler being the reference
(docs/SIM.md "Sampler").

---

## 3. Output and how it plugs into the menu

- Per strain: `p[t]`, t = 0..13, declarer's tricks, the fixed declarer.
- **Per target.** An sd plan depends on what declarer needs: a safety play
  for twelve gives up an overtrick. The counter plans once per target
  (eleven for five, twelve for six, thirteen for seven, game for game) and
  returns one distribution for each; `menu::ev(level)` reads the
  distribution planned for that level. The `OddsProvider` interface takes
  one distribution a strain, so the benchmark's first arm passes the plan
  for twelve and a second arm passes per-level plans (section 7.4). In
  dd mode the plan is per layout and the target does not matter.
- **Paired across strains.** The samples are whole deals, so the counter
  gives the joint distribution of tricks in every strain on the same
  layouts. The choice between 6♠ and 6NT, or 6♥ and 6♦ in two fits, is
  then a paired comparison, not two independent guesses. The menu today
  values a level against the game in the same strain; comparing strains
  needs one reference for all (the pair's best game by EV, say). That is
  the first extension of `menu` this work needs (open question 3).
- **`worth` from the samples**:
  - *yes*: the menu's best level is six or seven;
  - *ask*: the value of an ask, computed by splitting the samples by the
    answer partner would give (his keycards, the trump queen, a king are on
    each sampled hand), taking the best level per answer, and comparing the
    mean with the best level now. `ask_ev`'s assumed contract per class
    goes away;
  - *try*: the same with partner's samples restricted to the top of his
    range (`PartnerView::top` today).
- **Doubled contracts** enter the menu later; P(t) is what they need (the
  p-weighted score of a failing contract, TOOLS 2.2).
- The terms keep their names. `we.slam(x)` and `we.grand(x)` become P(12+)
  and P(13) from the counter behind a tuning switch
  (`tuning.slam.odds = table | counter`), off by default, measured by the
  benchmark first and by the targeted slam sets after (build, then
  balance; ROADMAP 5.7).

---

## 4. Double dummy, single dummy, and the lead

### 4.1 The two modes

The benchmark's truth is double dummy: declarer always guesses right, and
the defence always leads best. Real declarers do neither. The counter has
two modes from the same tables:

- **dd**: each suit at its per-layout best, the best plan per layout, the
  worst lead for declarer per layout. Meant to reproduce the truth: it
  isolates the quality of the counting.
- **sd**: one fixed line per suit and one plan for all layouts (chosen to
  maximise the chance of the target over the samples, so the plan knows the
  odds but not the layout); the lead from a lead model (4.2).

Scoring the dd mode against the DD truth measures counting. Scoring the sd
mode against it measures counting plus a known bias: sd should come out
below DD by a fraction of a trick at slam level. How much is checked
against the expert real-play spread (`.rbb-cache/declarer-dd/expert.json`,
actual − DD by level, strain class and DD margin; from bridge_deals_db, no
licence: internal measurement only, never committed, never shipped). If
the sd − dd gap the counter predicts on the benchmark cases agrees with
that table at the slam rows, the sd mode is a fair model of real play; if
not, the gap says where (finesse guessing, leads, squeezes).

Which mode the engine decides with is open question 1. The proposal: decide
with **sd**, since bidding is about the play that will happen, and keep dd
for measurement against DD truths. The sim's `--referee real` (DD plus the
spread) and an sd counter should then agree, which is a check of both.

### 4.2 The opening lead

- dd: the lead (of the four suits) that leaves declarer fewest tricks on
  this layout.
- sd, version 1: the defence leads from the leader's longest suit, or from
  a sequence, unless declarer's side bid it; against a slam, an ace is not
  led away from (blind lead rules from standard practice, written in our
  words). Version 2 reads the auction (unbid suits, a lead-directing
  double).

DD gives the defence's knowledge no value (SCORER.md "Known limitation");
the lead is the biggest single DD bias at slam level (ROADMAP: the lead is
the defence's largest DD loss in expert play). The sd lead model is where
that enters, and the expert spread is its check.

---

## 5. Less than the whole hand: the degradation

At L6 partner's hand is known. In a real auction it is a set of ranges
(`grey::HandRanges`: HCP, four length ranges, points, the honour set from
answers). Two ways to count tricks over that:

**(a) Deal partner's hand, count each deal.** Draw partner's hands that
match the knowledge, deal the defenders the rest, run the plan, histogram.

**(b) Closed form over the ranges.** Expected losers per suit from the
length and honour distributions, summed, with corrections.

**Recommendation: (a).** The benchmark's lesson is that the loss lives in
the interactions: which suit is short against which honours, whether the
fifth trump meets a void, whether partner's side suit runs. A per-suit
closed form treats the suits as independent and loses exactly those. (a)
keeps them, because each sample is a real hand. (b) stays as a cheap
fallback where (a) cannot run (open question 5), not as a second estimator.

**The sampler is already half built.** `grey.rs` enumerates partner's
bridge classes (four lengths and which unseen A, K, Q, J he holds) with
their weights, from my seat, under the hard constraints (docs/PRIMITIVES.md
8.1; GREY-SPEC.md). Drawing a class by its weight and then the spot cards
uniformly is an exact sample of the hands the ranges allow, with no
rejection: no thin samplers, unlike the sim's dealer at 0.45% acceptance
for slam positions (docs/SIM.md). The grey and the counter then share one
reading of the knowledge, and the grey's decision value tells how many
samples are needed (grey 0: one hand; JUDGMENT-TOOLS 1.4).

Two cautions inherited from the grey:

- **Uniform weights.** Every hand the constraints allow counts the same.
  Real openers cluster higher than the uniform count says (the
  JUDGMENT-TOOLS example: uniform mean 11.3 for a 1♠ opener). In the
  benchmark the views are graded from real hands and the bands are three
  points wide, so this matters little there; in live auctions it does.
  The "suspected" weights (JUDGMENT-TOOLS 1.5) are the fix, later, and
  shared with the grey.
- **What the ranges drop.** `shown` expressions that are not ranges,
  control-bid state and jacks are not constraints today. Section 8 is the
  track that checks what the knowledge keeps.

**Cost** (one strain; estimates from the layer costs above, to be measured
in the build):

| Step | Work | ms |
|---|---|---|
| grey class enumeration for partner | once per position, cached | 2-5 |
| draw K = 200 partner hands + defenders' layouts | class draw and shuffles | < 0.5 |
| plan on 200 deals × planned targets (4) | 800 × 1-3 µs | 1-3 |
| **one strain** | | **~5-10** |
| **a decision, up to three strains** (two fits and NT) | the enumeration shared | **~10-25** |

Against the live budget (Brill design goals: 1.5 s average, 5 s at most a
call; Rusty at about 0.14 s a call today) this is small enough to run at
every slam decision without a trigger, single-threaded, in WASM as well. The
sim, for comparison, takes 25-110 ms a decision at N = 20 on six threads,
almost all of it double-dummy solving (4-14 ms a deal). The counter replaces
the solver by the plan, which is the point: it costs a thousandth of a
solve, so it can look at hundreds of hands where the sim looks at twenty.
Two hundred samples give P(12) to about ±0.035 (one standard error), below
the truth's own noise at n = 100.

---

## 6. Where the counter lives

- `crates/engine/src/tricks/`: `suit_table.rs` (generated, layer A),
  `plan.rs` (layer B: suit and NT plans, the lead), `deal.rs` (the
  samples, from a hand or from `grey::HandRanges`), `mod.rs` (the API of
  section 2). Judgment in code, not in rule files (Rick 2026-12-12).
- `scripts/suit_table_gen.rs` or a `rbb tricks gen-table` subcommand writes
  the table; a test checks the compiled-in table against a regeneration of
  a sample of holdings.
- Rust tests: hand-made positions with known answers (AKQJ opposite xxxx
  runs four in NT at any split; AQ opposite xx is one trick or two at 50%;
  a 4-4 fit with a 5-4 side suit takes the ruffs it should; KQ opposite a
  singleton is wasted, opposite Ax it is two tricks).
- `rbb tricks <S.H.D.C> <S.H.D.C> --strain S [--mode sd] [--json]`: the
  counter on one pair with its plan printed, for diagnosis and tickets.
- Engine terms: no new term; `we.slam`, `we.grand` and `worth_*` read it
  behind `tuning.slam.odds`. `we.slam(NT)` becomes possible and is the
  first new use.

---

## 7. Evaluation plan

**Iteration scope (Rick, 2026-12-15).** The counter is developed and tuned
on the slam benchmark corpus only (`slam-bench-runs/r1`: its cases, its
truth, its clue levels). No hands are re-bid while iterating: the
benchmark's partner views come from clue levels applied to the real hand,
not from auctions, so an iteration is a `score` run in seconds and
nothing else moves. Whether real auctions deliver those clue levels is
the separate track of section 8. Engine adoption (a switch in the rules,
targeted slam sets) comes only after the benchmark verdicts.

### 7.1 Step 1: L6, all of partner's cards known

The counter with both N/S hands exact and the defenders dealt, against the
DD truth and against today's odds at their best (A1.L4R; L5 equals L4 for
them).

- Arms: `T.L6.dd`, `T.L6.sd`; menu's best under each distribution.
- Measures: regret (imp_nv, imp_vul, mp), the Brier of P(12) and P(13),
  and the mean P(12) against the truth (today's runs 0.03 low), sliced by
  fit (8, 9, 10+), role band, shortness, and **no fit** (the NT rows, 0.80
  today in every arm).
- **Diagnostic arm `T.L6x`**: the plan run on each of the truth's own 100
  layouts in dd mode, one result per layout. Its error against the truth
  on the *same* layout is pure plan error (the solver said 12, the plan
  said 11), free of sampling. The worst cases by layout go to a list for
  the next iteration, with the plan's `parts` beside the DD table. This is
  the main loop of the build.
- What would count as good: `T.L6.dd` well under A1.L4's 0.78, and in
  sight of W's 0.21 (W is today's `worth` with true chances; the menu with
  true chances is 0). The plan error of `T.L6x` should shrink with each
  iteration; a floor that stays is squeezes and endplays, recorded.
- **sd against dd**: the gap per case against the expert spread's slam
  rows (internal only, never committed).

BEN's single-dummy estimator at L6 (`probes/tools/slam_bench_ben.py`, arm
`BEN.L6sd`) is scored through `--external` beside it as a development
reference only. It is not a target and never a gate.

### 7.2 Step 2: L4 and L5 through the sampler

- Arms `T.L2`, `T.L2W`, `T.L4`, `T.L5` (and the R variants where the
  lengths are read fully): partner's `HandRanges` at that level
  (`hand_ranges_with`, already the grey's and the odds' common source),
  sampled as in section 5, sd and dd.
- Expected: `T.L5` **below** `T.L4`, the first odds that can use L5's
  placement of the honours (today's odds cannot: L5 = L4 by
  construction). And the clue Shapley values (`--sensitivity`) recomputed
  with the counter: controls should no longer be 0.
- The grey columns (`score --grey`) unchanged, so regret against grey and
  the trigger curve can be redrawn for the counter.

### 7.3 Step 3: the regression yardstick (never shipped)

An ordinal regression of the true trick distribution on the counter's own
indicators (losers by suit, ruffs available, long-suit tricks, top tricks,
quick losers against the lead, keycards, trump queen, controls, role count,
fit, shortness), fitted on even cases and scored on odd ones and the
reverse. It answers one question: given the same indicators, how much
better could a fitted combination do? If the counter is far behind the
regression, the combination logic of the plan is wrong; if both are
behind the truth by much, an indicator is missing. Python, under
`probes/tools/`, its outputs in the run directory only. Never in the
engine, never a source of constants for the plan (Rick: judgment from
declarer play, not from a fit).

### 7.4 What exists and what is new in `rbb slam-bench`

Exists (crates/cli/src/slam_bench.rs, probes/tools/slam_bench.py):

- `cases`, `truth`, `deals` (the accepted reshuffles as deals, for other
  entrants), `score` with `--sensitivity`, `--grey`, `--external`.
- The `OddsProvider` trait (`tricks(&CaseView, strain) -> Option<[f64;
  14]>`), `TodayOdds`, `TruthOdds`; `CaseView` already carries partner's
  real hand; `hand_ranges_with` and the clue bits (`CLUE_*`, levels
  L0-L5, L2R/L2W/L2WR/L4R).
- `menu::{ev, best, regret}` and the fixed-declarer rule.
- The report reads whatever arms the rows carry; its slices show a fixed
  list of arms.

New:

- `Level::L6` (`CLUE_EXACT`): partner's hand exact. Today's odds at L6
  are their L5 (they cannot read more).
- `CounterOdds { mode, samples, seed }` implementing `OddsProvider`, arms
  `T.<level>.<mode>`; `score --counter dd,sd --counter-samples 200
  --counter-levels L2,L4,L5,L6`.
- The per-layout diagnostic: `score --counter-per-layout` (arm `T.L6x`),
  which needs the truth's layouts. `accepted_deals` already regenerates
  them from the case id, so no new truth file and no solving.
- Per-level distributions: an `OddsProvider::tricks_for(case, strain,
  level)` with a default that calls `tricks`, so today's providers are
  untouched; the scorer uses it when present.
- `info` per arm: P(12), P(13), and the plan's `parts` (so the report can
  slice by "plan used" and "quick losers").
- Report: the counter's arms in the fit and band slices, a NT slice, the
  calibration table for any arm with `info.p12`, and a "plan error" table
  for `T.L6x`.
- The regression: `probes/tools/slam_bench_regress.py --dir RUN` over the
  scores' `parts`.

**CPU.** The truth exists: no solving at all. The counter over 16,935
cases × 2 decision makers × about 2 strains at L6 is about 70,000 counts,
seconds. At K = 200 samples and four levels, about 50 core-minutes in
total, under `cpu-gate.sh -c 4` (a check). The per-layout diagnostic is
about the same. Iterations run in minutes, overnight jobs keep priority.

---

## 8. Second track: does the knowledge keep what the counter reads?

Design only, a separate piece of work. The benchmark grants partner's
clues by level; a real auction grants what the engine's knowledge keeps.
The reveal inventory (slam-reveal-inventory.md, 93c841f, section 2
"Verification") already found losses: Mini-Roman's three-suiter shape is
not kept (the long suits read 2-8), Modified Jacoby's "no shortness" does
not narrow the side suits, a fourth-suit major rebid reads 5-7 instead of
six, and several repeat calls have no rule. The counter makes each such
loss cost tricks, so this track checks it systematically.

- **Which auctions.** The inventory's routes (splinter and control bids,
  RKCB with the queen ask and specific kings, Jacoby 2NT, the exact-shape
  routes of its section 2d, the two-suiters of 2e), written out as
  auctions, plus the most frequent slam positions of a full compare JSON
  (the corpus) and of the random deals: any position where our side has
  bid game or beyond with a fit, or is asking.
- **How.** For each auction and a set of hands that bid it (from
  `Engine::review` over real boards, or `explain-auction --json` with
  `--deal`), compare what the knowledge holds of the describing hand after
  the auction (`grey::HandRanges::from_knowledge`: four length ranges,
  HCP, the honour set, keycards, the queen) with what the rules' `shows`
  of every call on the route say, and with the real hand.
- **"Kept", per input.** Lengths: the range after the auction is the
  intersection of the calls' stated lengths (no wider). Shortness: a shown
  short suit is a range of 0-1 in *that* suit (not a pair-level class).
  Honours, controls, keycards, the trump queen, specific kings: the honour
  set allows exactly the holdings the answers allow. And always: the real
  hand lies inside the ranges (a contradiction is a reading bug).
- **How a loss is reported.** One line per (route, input): the call, the
  rule (file:line, from `bid rules`), the stated meaning, the range the
  knowledge holds, and how often it occurs (corpus positions per 100
  deals). A loss found by the check becomes a pack issue or an engine fix,
  not a counter change.
- **Back to the benchmark levels.** Each route is graded by what it
  delivers: L2 (exact shape), L2W (shape within a card), L4 (keycards and
  queen), L5 (honours placed), with "between" marked as the inventory
  does. The counter's regret at that level, times the route's frequency,
  is what keeping the input is worth (the inventory's "Benchmark
  weighting"). A route whose knowledge falls a level below what its calls
  state is priced by the regret difference between the two levels.

Tooling: a `probes/tools/knowledge_keep.py` over `explain-auction --json`
batches (no engine change; seconds a route). Estimate below.

---

## 9. Estimates (Claude hours)

Roadmap actuals have run about a tenth of day-based estimates; these are
Claude hours of session time, not days.

| Piece | Hours |
|---|---|
| Layer A: single-suit solver (dd and best fixed line), spot merging, the generated table, its tests | 4-6 |
| Layouts: seeded dealing, the per-layout API; silence weights (v2) | 1-2 (+1) |
| Layer B, suit contracts: losers, trumps, ruffs, long suit, discards, finesses, duplication, timing, the candidate plans, the lead | 6-10 |
| Layer B, notrump: top tricks, long suits, stoppers, entries | 3-5 |
| `rbb tricks` diagnosis command and hand-made tests | 1-2 |
| Benchmark: L6, `CounterOdds`, per-layout arm, per-level distributions, report tables | 2-3 |
| Sampler from the grey classes, the degradation arms | 2-3 |
| Regression yardstick | 2-3 |
| Iteration on the benchmark (3-5 rounds of diagnose and fix on `T.L6x`) | 6-12 |
| **Counter to a benchmark verdict at L6 and L4/L5** | **~27-46** |
| Later: `menu` across strains, `worth` from samples, the engine switch, targeted slam sets | 4-6 |
| Second track (section 8): routes as auctions, the keep check, report | 3-5 |

CPU: a few core-hours in all, mostly iterations of minutes under
`cpu-gate.sh -c 4`; no double-dummy solving.

---

## 10. Open questions for Rick

1. **Decide in sd or dd mode?** Proposal: sd in the engine (real play), dd
   for scoring against DD truths, and the sd − dd gap checked against the
   expert spread (internal). Or dd plus a spread, as the sim's referee
   does?
2. **Squeezes and endplays.** Leave them out of version 1 and record the
   undercount the per-layout arm shows? Proposal: yes.
3. **Choosing the strain.** The counter gives paired distributions for
   every strain; should `menu` compare strains (6♠ against 6NT, two fits)
   in this work, or keep the strain choice to `we.best_strain` later?
4. **The adoption mark.** What must `T.L4.sd` reach against A1.L4 (0.78)
   to replace the table: a margin with both halves agreeing, as elsewhere?
   And is the table kept as the fallback or retired?
5. **WASM and the droplet's fast mode.** About 10-25 ms a decision should
   be fine in both. If not, is a smaller K (50) acceptable there, or the
   closed form (b) as a fast-mode fallback?
6. **Table size.** If the suit table is tens of MB, compile in the common
   holdings and solve the rest at load time?
7. **Silence weights.** Build them now (the benchmark's E/W are silent) or
   leave the counter unconditioned in version 1 and measure the bias?
8. **Uniform partner samples** in live auctions: wait for the grey's
   "suspected" weights, or bias the draw toward the middle of his range
   now?

---

## Sources

- The benchmark and its numbers: docs/slam-bench/SCORER.md, SCHEMA.md;
  checkpoint-3 report `bcc-worktrees/slam-bench-runs/r1/report.md`
  (16,935 cases, 2026-12-15).
- Today's odds and decision: crates/engine/src/slam.rs (`odds`,
  `partner_view`, `PartnerRanges`, `worth`, `ask_ev`), menu.rs; docs
  PRIMITIVES.md 5.3-5.4.
- Grey and sampler basis: crates/engine/src/grey.rs, PRIMITIVES.md 8.1,
  JUDGMENT-TOOLS.md 1-2; the sim's costs: docs/SIM.md "Measurements",
  SIM-TRIGGER-PROOF.md 8.
- What auctions reveal: the reveal inventory, slam-reveal-inventory.md
  (93c841f), which cites the private KK Relay and SMP books by chapter and
  page only; nothing from them is used here.
- Card-play literature, cited by title only, rules in our own words: *The
  Official Encyclopedia of Bridge* (suit combinations); J.-M. Roudinesco,
  *The Dictionary of Suit Combinations*; H. Kelsey and M. Glauert, *Bridge
  Odds for Practical Players*; É. Borel and A. Chéron, *The Mathematical
  Theory of Bridge*. Loser counting and the play techniques of 2.2 are
  standard practice, not yet cited further.
- Rick's rulings: declarer-play knowledge, not a statistical fit; the
  menu replacing p*; the fixed declarer; iteration on the benchmark corpus
  only; the second track (all 2026-12-15). Judgment in code primitives
  (2026-12-12); BEN a development reference only (2026-12-12).
- The expert spread (`.rbb-cache/declarer-dd/expert.json`) comes from
  bridge_deals_db: internal measurement only, never committed or shipped.
