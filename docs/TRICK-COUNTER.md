# The trick counter: declarer play as a slam primitive

Design (2026-12-15), approved to build by Rick on 2026-12-16 with the rulings of the next
section. **Stage 1 is built** (section 11: the suit solver and table, the layout sampler, the
plan interface with a placeholder plan, the benchmark's counter arms), and **so is the plan
layer** (section 12: `DeclarerPlan`, with its measurements and what remains). Nothing in the
rules changes. **The engine switch is built** (section 13: `tuning.slam.odds = counter`, off by
default, measured neutral on real auctions: the counter is not adopted). **The menu in the
worth gate is built** (section 14: `tuning.slam.worth = menu`, off by default; v2 with Rick's
rulings of 12-16 measured neutral with the counter, +76 IMPs on 12,000 boards, and identical to
the break-even with the table: not adopted).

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

## Rulings 12-16

Rick's rulings (2026-12-16, on PR #207) on the open questions of section 10, and what they
change below:

1. **DD decides in v1; SD is reported beside it** (open question 1). The counter's dd mode
   is what the benchmark scores and what the engine switch will use first; the sd mode is
   built and reported beside every dd figure. The engine switches to sd when the DD-to-SD
   ruler exists (the as-played ruler of JUDGMENT-TOOLS / the spread of section 4.1).
2. **No squeezes or endplays in v1** (open question 2). The undercount is recorded by the
   per-layout arm.
3. **Strain choice is in the menu, as a separate arm** (open question 3): the counter's
   paired distributions choose among every strain's menu (6S against 6NT, two fits) and the
   choice is priced on its own arm (`T.<level>.<mode>.X`, with `.P` beside it), apart from
   the primary-strain arm `T.<level>.<mode>`.
4. **Adoption** (open question 4): `T.L4` must be **clearly below A1.L4's 0.78 (imp_nv)**,
   with the two halves of the cases agreeing, and **no worse at any grey level** (the
   regret-by-grey bins of `score --grey`). Whether the table stays as the fallback is
   decided by that result.
5. **The suit table is native-only** for now (open questions 5 and 6): it sits behind the
   `suit-table` cargo feature and the WASM build leaves it off; its compressed size is
   measured (section 11) before any WASM build asks for it.
6. **E/W silence weights come later** (open question 7): version 1 deals the defenders
   unconditioned and the bias stays noted.
7. **Uniform partner draws for now** (open question 8): until the grey's "suspected" weights
   exist.

Also: iterate on the benchmark corpus only, no re-bidding; the full 16,935-pair BEN run is
skipped (the 500-pair subset suffices).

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

The single-suit solver is a small program (`tricks::suit`, no external code): double-dummy
play of one suit alone, memoised, with equivalent cards played once. It is fast enough
(a whole class table in about a second) that **the exact solver is the default** and the
table is an accelerator and a measured artefact, generated by `rbb tricks gen-table`,
checked by `rbb tricks verify-table`, and compiled in behind the `suit-table` cargo feature
(native only, Rick 2026-12-16; the WASM build leaves it off). Size and accuracy are in
section 11: with the low spots merged the table is ~1 MB (95 KB gzipped) and agrees with the
exact solver on ~95% of random layouts, the rest differing by one trick where the order of
the spots decides, which is why the counter solves exactly unless asked to use the table.
The single-dummy answers (section 4.1) are computed on demand and cached, not tabulated: a
PIMC play depends on all the layouts of a holding together.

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
  needs one reference for all. Built (ruling 3): the reference is the primary
  strain's game by the fixed declarer, the choice is the best (level, strain) of
  every strain's menu on the counter's paired layouts, and it is priced as a
  contract on its own arm (`T.L6.<mode>.X`, with `.P`), as the robot entrants are.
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

Which mode the engine decides with: **dd in v1** (Rick 2026-12-16; the truth is DD), with
sd reported beside every dd figure. The engine moves to sd, since bidding is about the play
that will happen, when the DD-to-SD ruler exists; the sim's `--referee real` (DD plus the
spread) and an sd counter should then agree, which is a check of both. The sd mode of stage 1
is the PIMC declarer of `tricks::suit` (module docs there): one fixed policy for all
layouts, not yet a plan per target.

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

## 10. Open questions for Rick (answered 2026-12-16: see Rulings 12-16)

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

---

## 11. Stage 1 as built (2026-12-16)

What exists, where, and what the next stage (the plan layer proper) implements against.

### 11.1 What is in

- **`rbb_engine::tricks`** (crates/engine/src/tricks/):
  - `suit.rs`, layer A: the single-suit solver. `Solver::dd` / `dd_by_leader` (double dummy,
    memoised on the compacted position, equivalent cards played once, entries not modelled:
    an empty winner's side leads from the partner) and `Solver::pimc_row` (the sd declarer:
    the PIMC player of section 4.1, every layout of a holding enumerated, weighted by the
    vacant-places chance; defenders double dummy). Hand-checked in tests: AQ opposite xx is a
    finesse (two tricks with the king over the lead, one behind it; two tricks about half the
    time single dummy); AKQJ opposite xxxx is four at every split; AKxx opposite xxx makes the
    long card exactly in the 3-3 break (35.5%).
  - `table.rs`: the per-suit table (native only, behind the `suit-table` feature): the top
    six ranks exact, the seven low spots merged to counts; 491,520 classes, each the four
    leaders' double-dummy tricks. Generated by `rbb tricks gen-table` (1.3 s on 4 threads),
    checked by `rbb tricks verify-table`, committed as crates/engine/data/suit_table.bin
    (rbb-cli enables the feature; rbb-wasm does not).
  - `deal.rs`: seeded dealing (SplitMix64 from an FNV-1a of the position text), the
    defenders' two hands from the unseen cards, and `sample_partner`: partner's hand drawn
    from `grey::HandRanges` (lengths in range, the honours the ranges place put in or kept
    out, then HCP, keycards and controls checked; up to 400 tries). It does not use the grey's
    class enumeration (that is an accumulator, not a sampler) and does not read declarer or
    support points, which follow from HCP and shape at the exact-length levels it is used at.
  - `plan.rs`: the plan interface (11.3) and **the placeholder `BaselinePlan`**.
  - `mod.rs`: `count_pair` (the counter on a North-South pair: layouts dealt once, every
    strain counted on each, so the strains are paired), `TrickDist`, `SuitOracle`, `Mode`.
- **`rbb tricks count N S [--strain S] [--mode dd|sd] [--json]`**: the counter on one pair;
  `gen-table`, `verify-table`.
- **Benchmark** (`rbb slam-bench score`, crates/cli/src/slam_bench/counter.rs, SCORER.md):
  `Level::L6`, `OddsProvider::tricks_for`, `CounterOdds`, `--counter dd,sd`,
  `--counter-samples`, `--counter-levels` (L6, and L2, L4, L5 with partner sampled),
  `--counter-per-layout` (arm `T.L6x`, the plan on the truth's own layouts, with the plan
  error and `--counter-worst`), the strain-choice arms `T.L6.<mode>.X` and `.P`, `--ids`,
  `--limit`; report slices (`probes/tools/slam_bench.py`): the counter arms in the band and
  fit slices, a strain slice (primary, notrump, every decided strain), calibration of P(12)
  and P(13) for the counter and BEN, and the plan-error table.
- Engine wiring: none. `slam::odds`, `we.slam`, `we.grand` and the rules are unchanged, and
  `compare --limit 50 --json` is byte-identical to origin/main.

### 11.2 Measured

Suit table (the top `EXACT` ranks exact, the rest merged; agreement with the exact solver on
20,000 random layouts of a suit, 80,000 leader cells):

| EXACT | classes | raw | gzip -9 | xz -9e | layouts that differ | cells that differ |
|---|---|---|---|---|---|---|
| 5 (A to T) | 168,960 | 337,932 B | 37,116 B | 22,356 B | 11.5% | 6.7% |
| **6 (A to 9), committed** | 491,520 | 983,052 B | 95,157 B | 44,832 B | 5.2% | 2.7% |
| 7 (A to 8) | 1,376,256 | 2,752,524 B | 227,063 B | 87,180 B | 2.0% | 1.0% |

Every difference is one trick (where the order of the merged spots decides). Because the
exact solver fills a whole table in a second or two, the counter solves exactly by default
(`--counter-table` uses the table). Native-only stays the ruling: the table is not needed for
speed, and a WASM build would carry the solver (a few hundred lines) instead.

Time, one thread, 200 layouts (or 200 partner hands), cold caches, on the benchmark cases:

| What | Time |
|---|---|
| dd, L6, a whole case (3 strains on average) | ~5 ms (about 1.7 ms a strain) |
| sd, L6, a whole case | ~17 ms (about 6 ms a strain; the PIMC rows are cached by holding) |
| dd at L2 / L4 / L5, both decision makers, a whole case | 40 / 30 / 25 ms (partner sampled) |
| sd at L4, a whole case | ~1 s (about 170 ms a decision and strain: partner's hand varies, so no PIMC row repeats) |
| the whole r1 set, dd and sd at L6, 4 threads | 72 s |
| `--counter-per-layout`, a case | ~3.7 s, all of it regenerating the accepted E/W layouts (the silence check); the plan itself is about 1 ms per strain |

The sd mode at ranged levels is the one place the counter is slow; the live budget of
section 5 (10-25 ms a decision) holds for dd and for sd with partner's hand known, not yet
for sd with partner sampled.

### 11.3 The interface the plan layer implements

```rust
pub trait Plan: Sync {
    fn name(&self) -> String;
    fn count(&self, cx: &mut PlanCx<'_>) -> PlanOut;      // declarer's tricks on ONE layout
}
pub struct PlanDeal { pub hands: [Suits; 4], pub strain: usize }   // [D, W, M, E], per suit
                                                  // rank masks (bit 0 deuce .. bit 12 ace);
                                                  // strain 0..3 trump suit (C D H S), 4 NT
pub struct PlanCx<'a> { pub deal: &'a PlanDeal, pub mode: Mode, pub oracle: &'a mut SuitOracle }
impl PlanCx { fn suit_tricks(&mut self, s: usize, lead: Lead) -> i32;   // layer A, one suit alone
              fn rounds(&self, s: usize) -> i32; }
pub struct PlanOut { pub tricks: u8, pub parts: Parts }     // `parts` is free-form diagnosis
```

`D` is the fixed declarer (`tricks::a_declares`), `W` his left-hand opponent (the opening
leader). `oracle.solver()` gives the suit solver directly (`dd_by_leader`, `pimc_row`) for
anything `suit_tricks` does not ask. `mode` says dd (the plan may use the layout, as the
truth does) or sd (it may not: use `suit_tricks`' sd answers and the lead model). Register a
plan in `counter::make_plan` (crates/cli/src/slam_bench/counter.rs) and select it with
`--counter-plan NAME`; the benchmark, the strain choice, the per-layout arm and the report
need no change. Whole-strain distributions come from `tricks::count_pair`; `plan_on` runs
one plan on one deal (the per-layout arm).

### 11.4 The placeholder plan and the first L6 numbers

`BaselinePlan` (formula `race`) counts, per layout: each suit's tricks played alone with
declarer leading it (dd, or the PIMC declarer's) and with West leading it; the sure tricks
(the top cards declarer's side holds, no more than its longer hand); dummy ruffs where it is
shorter than declarer in a side suit (a count, limited by its spare trumps); and then
`max(sure, min(all tricks, 13 - what the defence takes if it gets in))`, the defence's
tricks counted only in rounds where declarer's side still has a card (all rounds in notrump).
The opening lead is the dd-worst suit (dd) or a simple lead model (sd). It has no
establishment, no entries, no stoppers or quick-loser counting, no timing and no ruff-and-draw
interaction. It was chosen among four ways of combining the suits (plain sum: +2.5 tricks
too high, regret 6.9; thirteen less the defence's tricks: regret 1.98; the defence's top
cards only: 2.89; race: 1.63) by the benchmark's own regret, which is the iteration of
section 7 and not a fit. **It is the floor the plan layer must beat, not a result.**

First L6 run (r1, 16,935 cases; imp_nv, capped weights, 95% intervals; the numbers are in
the stage-1 PR):

All of r1 (primary strain, two decision makers a case; the truth's own DD):

| arm | imp_nv | imp_vul | mp |
|---|---|---|---|
| A1.L4 (today's odds, the menu's best) | 0.778 [0.747, 0.810] | 0.931 [0.894, 0.969] | 0.067 [0.064, 0.070] |
| A0.L4 (today's odds and `worth`) | 0.879 [0.842, 0.916] | 1.040 [0.995, 1.082] | 0.087 [0.084, 0.091] |
| W (`worth`, true chances) | 0.206 [0.189, 0.222] | 0.232 [0.213, 0.251] | 0.031 [0.029, 0.033] |
| **T.L6.dd** (placeholder plan) | 1.627 [1.563, 1.684] | 1.935 [1.856, 2.003] | 0.138 [0.133, 0.145] |
| **T.L6.sd** | 1.624 [1.564, 1.683] | 1.933 [1.864, 2.004] | 0.138 [0.133, 0.145] |
| T.L6.dd.P (strain choice, priced in the primary menu) | 2.389 [2.317, 2.459] | 2.867 [2.776, 2.954] | 0.206 [0.199, 0.215] |
| T.L6.dd.X (strain choice, whole contract) | 2.704 [2.618, 2.791] | 3.239 [3.135, 3.347] | 0.263 [0.255, 0.274] |
| T.L6.sd.X | 2.695 [2.618, 2.789] | 3.235 [3.140, 3.348] | 0.263 [0.256, 0.274] |

By strain decided (imp_nv, capped): the primary strain 1.627 (A1.L4 0.778); **notrump, all
cases, 0.811 for dd and 0.830 for sd against 0.979 for every arm of today's odds** (they have
no notrump estimate and play 3NT); every decided strain 1.292 (A1.L4 0.881, W 0.535). P(12)
calibration: mean estimate 0.144 (dd) against the truth's 0.379, Brier 0.205 (today's L4:
0.070). The sd arm equals dd to within noise: with the placeholder plan the sd declarer
mostly agrees with double dummy; the sd - dd gap against the expert spread (4.1) waits for a
plan that is good enough to make it meaningful.

The 500-pair subset (the BEN set; per-layout arm and the sampled-partner levels; 500 cases,
wide intervals):

| arm | imp_nv | imp_vul | mp |
|---|---|---|---|
| A1.L4 | 0.288 [0.184, 0.418] | 0.344 [0.218, 0.500] | 0.023 [0.014, 0.034] |
| BEN.L6sd (development reference) | 0.260 [0.151, 0.391] | 0.313 [0.186, 0.469] | 0.024 [0.014, 0.037] |
| W | 0.136 [0.074, 0.237] | 0.155 [0.082, 0.274] | 0.018 [0.011, 0.029] |
| T.L6.dd / T.L6.sd | 0.751 [0.532, 1.070] / 0.768 [0.541, 1.082] | 0.894 / 0.911 | 0.060 / 0.062 |
| T.L6x (the plan on the truth's own layouts) | 0.729 [0.498, 1.050] | 0.864 | 0.059 |
| T.L5.dd / sd (partner sampled from L5's ranges) | 0.695 / 0.705 | 0.836 / 0.840 | 0.057 / 0.057 |
| T.L4.dd / sd | 0.682 / 0.679 | 0.818 / 0.815 | 0.059 / 0.059 |
| T.L2.dd / sd | 0.707 / 0.697 | 0.848 / 0.828 | 0.061 / 0.061 |

(The subset's regret is lower than r1's for every arm: it is 500 pairs under the same
weights.) The sampled-partner levels do about as well as L6 with the placeholder, and L5 is not below
L4 (all within noise): a plan that errs by a trick swamps what the extra clues add, so the
levels cannot separate until the plan is good (7.2). T.L6.dd and T.L6x agree (0.751, 0.729), so sampling
200 layouts costs about 0.02 against the truth's own 100.

Plan error against the DD table of the same layout (T.L6x, plan minus truth, 500 pairs,
capped weights):

| strain | exact | bias | mean abs |
|---|---|---|---|
| C | 26.9% | -0.93 | 1.18 |
| D | 26.8% | -0.84 | 1.11 |
| H | 22.4% | -1.09 | 1.34 |
| S | 16.3% | -0.77 | 1.49 |
| NT | 21.3% | -0.10 | 1.27 |

The placeholder is a trick low in suits (it forgets establishment and long-suit tricks), and
about right on average in notrump with a wide spread. The strain choice (`.X`) is worse than
the primary-strain arm because every wrong estimate in any strain can win the comparison:
paired strains need the plan to be right in all of them.

Adoption (ruling 4): T.L4 must come in clearly below 0.78 (imp_nv) on r1, with the halves
agreeing and no worse at any grey level. This floor is at 1.6, twice A1.L4's 0.78 and eight
times W's 0.21, which is where the plan layer starts.

### 11.5 Left for the plan layer

Everything of section 2.2 that the baseline lacks: the loser count with honours opposite,
ruffs and dummy reversals, establishing a long suit (entries and timing), discards,
promotion, stoppers and the notrump timing, per-target plans, the sd lead model beyond the
placeholder, and the engine switch (`tuning.slam.odds`, off). Also open: partner sampling by
the grey's class weights (stage 1 draws uniformly, ruling 7), E/W silence weights (ruling 6),
the regression yardstick of 7.3, and the second track of section 8.

---

## 12. The plan layer as built (2026-12-16)

`rbb_engine::tricks::declarer::DeclarerPlan` (crates/engine/src/tricks/declarer.rs), registered in
`counter::make_plan` as `declarer` (now the default of `rbb tricks count`; `rbb tricks plan "N:..."
--strain S` runs it on one whole deal and prints its parts beside the double-dummy result).
`BaselinePlan` stays, as `--counter-plan baseline`. Parts can be switched off for ablation
(`declarer-norev`, `-notl`, `-noor`, `-noquick`, `-noattack`, `-nodefruff`, `-noentries`,
`-noourlead`, `-norounds`; `declarer-revstrict`). Squeezes, endplays and trump coups are not
counted (ruling 2). The logic below is written from the standard declarer-play technique
(loser counting, ruffing, establishment, timing, entries); nothing is fitted: every choice was
made by reading the per-layout errors and the benchmark's regret, as section 7.1 prescribes.

### 12.1 Layer A additions

`Solver::capped_kind` (suit.rs): the single-suit double-dummy value with four switches.

- **capped**: our tricks in the first n rounds. A hand's losers are the rounds lost while it still
  follows; a hand's "extra" tricks are those taken after it is void.
- **run**: tricks taken one after another before the other side wins one (cashing without losing
  the lead; the defence's quick tricks when the hands are rotated).
- **our side leads every round**: in a suit played alone, a round the defence wins hands it the
  lead, and it must lead the suit back, often into our tenace. In a whole deal it exits in another
  suit. This mode gives the lead back to our better hand after every round the defence wins; it
  is what the plan counts with (it cut the suit bias by about 0.1 trick and the per-layout regret
  by a third).
- **no free transfer**: the solver assumes an entry when the winning hand has no card left (its
  partner leads). With this switch the suit stops there instead; the notrump count uses it when
  the long hand has no outside entry.

### 12.2 Suit contracts

A loser count from a **master hand**: declarer (the long-trump hand), or dummy on a **dummy
reversal**. Every card of the master is a winner or a loser; the plan counts how many losers
survive. (Points 2, 5 and 6 were tightened on 2026-12-20: section 16.)

1. **Losers per side suit**, with the honours opposite seen: the rounds the suit loses while the
   master still follows (capped, our side leading). KQ opposite Ax is no loser; Kx opposite Ax is
   one; a king opposite a singleton is a loser and a wasted value.
2. **Quick losers** (timing): the defence leads first and cashes its run in each suit while both
   declarer's hands still follow (a hand with trumps stops it once void). Those losers are fixed:
   nothing later removes them. A second class: the defence's winners in those rounds when it is
   on lead later; they are cashed as soon as declarer concedes anything (a trump loser, an
   unremovable loser, a slow establishment), unless a fast discard has removed them first.
3. **Ruffs in the other hand**: the master's losers in rounds after the other hand is void, as
   many as its trumps allow, after
   - the defence's **trump leads**: one after it has cashed its quick tricks (unless it attacks a
     suit instead), and one each time it gets in before a ruff that needs a round lost first; a
     trump lead that gives declarer a trump trick is not made;
   - **over-ruffs**: the defender who plays after the ruffing hand, void in the suit with a trump
     above the ruffing hand's best, beats the ruffs in rounds he no longer follows; declarer may
     draw any number of rounds first (each costs the ruffing hand a trump), and the best is taken;
   - **transport**: each ruff needs the lead back in the master hand: its side winners the other
     hand can lead to, a ruff of the other hand's suit there (with spare trumps), or the master's
     trumps above the defence's (each costs the other hand a trump).
4. **Trumps**: the master's trump losers, counted with the ruffing hand's lowest trumps removed;
   and every trump trick the defence takes in rounds after the master is void (a defender longer
   in trumps than the master, or a winner there): a loss on which the master throws one of its
   losers. This is what keeps a dummy reversal honest (dummy's two trumps do not draw KT87).
5. **Discards** on the other hand's winners in rounds after the master is void (its long suit,
   its aces in a suit the master is void in): fast when they come within our run and no defender
   who keeps a trump trick can ruff them, slow otherwise (after a concession, when the second-class
   losers have gone).
6. **The defence's ruffs**: at the opening, West leads a suit East is void in (or holds a singleton
   under West's winner) and East ruffs a trick declarer would have won, with a trump that is not a
   trump trick anyway, again as often as West gets back in; later, when declarer concedes before
   the defenders' trumps are drawn, one ruff for a defender void in a suit his partner can lead
   (declarer may draw first, at the price of the ruffing hand's trumps).
7. **The opening**: the defence picks the worst for declarer among "cash, then lead a trump" and
   "cash, then attack suit s" (the attacked suit valued with the defence leading it); declarer
   picks the master hand and the number of ruffs. A dummy reversal counts only when it ruffs at
   least once and takes no discards on the long hand's trump length (its gain is the ruffs).

### 12.3 Notrump

A race over the four suits: per suit our tricks and our run (our side leading, without a free
transfer when the long hand has no outside entry), our tricks when the defence leads it, the
defence's quick tricks and its tricks when it plays the suit out, and the concessions a suit needs
(the fewest rounds that give its tricks, less the tricks). Declarer chooses which suits to develop
(the others give only their run); the defence chooses the suit it attacks. The defence takes per
suit the most of its quick tricks, our concessions there, and its long cards when it gets in once
more after knocking out our stoppers and its long hand can reach them (an outside entry, or the
winner of one of our concessions). Our hands have thirteen cards each: the rounds left after the
defence's tricks are shared among our suits (a small knapsack), so a hand that must discard on its
partner's long suit loses winners of its own. Tricks = min(ours, 13 − theirs), the best set against
the worst attack.

### 12.4 Single dummy

`Mode::Sd`: the defence leads by the lead model of section 4.2 (no dd-worst lead), and in each suit
declarer loses what the PIMC declarer of layer A loses against double dummy on that layout. The
plan's own choices (master hand, number of ruffs, developed suits) are still made per layout: a
small double-dummy leak, left for the per-target plans (12.7).

### 12.5 How it was built: the iteration

On the per-layout arm (`T.L6x`), with the truth's layouts cached (`slam-bench deals`,
`--counter-layouts`): first the 500-pair subset, then 2,000 pairs drawn from r1 (every seventh case
outside the subset). Development used the **even half** (by the parity of the case's deal number)
of each set; the odd halves were read at the end only. Each round: the error by strain, by truth,
by trump split and by plan component (`--counter-worst-all`), the worst layouts through
`rbb tricks plan`, a structural fix, and an ablation of each part. The steps that mattered, on the
even half of the 500 (suit bias / NT bias):

| step | suits | NT | T.L6x regret |
|---|---|---|---|
| placeholder (stage 1) | -0.7 to -1.3 | -0.06 | 0.666 |
| master-hand loser count, ruffs, discards, quick losers | +0.7 to +0.9 | (race) | |
| timing: second-chance losers, fast and slow removals | +0.3 to +0.8 | | |
| dummy reversal off (it double-counted) | -0.06 to +0.34 | | |
| NT: undeveloped suits give only their run | | +0.13 | 0.170 |
| our side leads every round (no gift leads into tenaces) | -0.13 to +0.28 | +0.42 | 0.118 |
| defence trump tricks beyond the master; reversal back on, restricted | (2,000 set) -0.04 to +0.08 | -0.01 | (2,000 set) 0.405 |

Ablations that did not survive: a strict reversal (dummy's trumps as long as the defenders'),
worse; the NT entry rule without the concession entries, worse at low trick counts. The squeeze
and endplay floor of ruling 2 shows as the remaining underestimates at twelve and thirteen tricks
in notrump (about -0.2 trick there).

### 12.6 Measured

**Plan error on the truth's own layouts** (`T.L6x`, dd, plan minus truth, capped weights):

| set, half | C bias / MAE | D | H | S | NT | T.L6x regret (A1.L4, W) |
|---|---|---|---|---|---|---|
| 2,000 even (dev) | +0.02 / 0.36 | +0.08 / 0.35 | -0.00 / 0.31 | +0.03 / 0.36 | -0.02 / 0.54 | 0.405 (0.803, 0.190) |
| 2,000 odd (held out) | +0.06 / 0.32 | +0.05 / 0.34 | +0.05 / 0.33 | +0.02 / 0.31 | -0.01 / 0.54 | 0.460 (0.809, 0.191) |
| 500 even (dev) | +0.10 / 0.37 | +0.17 / 0.37 | -0.08 / 0.38 | +0.47 / 0.57 | +0.31 / 0.71 | 0.118 (0.265, 0.149) |
| 500 odd (held out) | +0.05 / 0.41 | +0.15 / 0.43 | +0.03 / 0.43 | +0.02 / 0.46 | -0.07 / 0.67 | 0.240 (0.312, 0.121) |
| 500, placeholder (stage 1) | -0.93 / 1.18 | -0.84 / 1.11 | -1.09 / 1.34 | -0.77 / 1.49 | -0.10 / 1.27 | 0.729 |

The exact share is 60-72% in suits and 50-62% in notrump (placeholder: 16-27%). The 500's spade
row on the even half is a few heavily weighted cases (5-3 and 7-1 fits); the held-out half does
not show it.

**All of r1** (16,935 cases, primary strain, two decision makers a case, imp_nv capped with 95%
intervals; `slam-bench-runs/tc2/full`, `full-sd`; partner sampled uniformly from the level's
ranges, 200 samples):

| arm | imp_nv | imp_vul | mp | even half | odd half |
|---|---|---|---|---|---|
| A1.L4 (today's odds, menu's best) | 0.778 [0.747, 0.810] | 0.931 [0.894, 0.969] | 0.067 | 0.791 | 0.766 |
| W (today's `worth`, true chances) | 0.206 [0.189, 0.222] | 0.232 [0.213, 0.251] | 0.031 | 0.205 | 0.207 |
| **T.L6.dd** | 0.477 [0.450, 0.509] | 0.572 [0.540, 0.608] | 0.035 | 0.462 | 0.492 |
| **T.L6.sd** | 0.509 [0.484, 0.537] | 0.616 [0.585, 0.653] | 0.042 | 0.506 | 0.512 |
| **T.L5.dd** | 0.480 [0.454, 0.509] | 0.575 [0.544, 0.608] | 0.036 | 0.468 | 0.492 |
| **T.L4.dd** | 0.518 [0.498, 0.545] | 0.623 [0.599, 0.654] | 0.040 | 0.520 | 0.517 |
| **T.L2.dd** | 0.819 [0.792, 0.851] | 0.980 [0.947, 1.018] | 0.071 | 0.820 | 0.818 |
| A1.L2 (for T.L2) | 1.024 [0.982, 1.064] | 1.221 [1.171, 1.273] | 0.091 | | |
| T.L6.dd.P (strain choice, primary menu) | 0.581 [0.548, 0.616] | 0.697 [0.656, 0.736] | 0.047 | | |
| T.L6.dd.X (strain choice, whole contract) | 0.732 [0.697, 0.769] | 0.873 [0.831, 0.917] | 0.069 | 0.713 | 0.750 |
| T.L6.sd.X | 0.834 [0.798, 0.871] | 0.991 [0.948, 1.033] | 0.079 | 0.833 | 0.834 |
| stage-1 placeholder: T.L6.dd / .X | 1.627 / 2.704 | | | | |

By strain decided (imp_nv): **notrump, all cases: T.L6.dd 0.195, T.L5 0.218, T.L4 0.293, T.L2
0.430, T.L6.sd 0.350, against 0.979 for every arm of today's odds**; every decided strain T.L6.dd
0.356, T.L4.dd 0.425 (A1.L4 0.881, W 0.535).

By fit (imp_nv; A1.L4 / T.L4.dd / T.L6.dd / T.L6.sd): no fit 0.796 / 0.267 / 0.154 / 0.287; 8 cards
0.558 / 0.537 / 0.528 / 0.512; 9 cards 0.905 / 0.557 / 0.505 / 0.553; 10+ 1.469 / 0.675 / 0.612 /
0.683. By role-count band (A1.L4 / T.L4.dd): 28-30 0.814 / 0.583; 31-33 1.629 / 0.921; 34+ 1.114 /
0.708; below 28 the counter is a little behind (25-27: 0.119 / 0.152; game is almost always right
there and any slam estimate can only lose).

Calibration of P(12) (primary strain, unweighted; truth 0.379): T.L6.dd mean 0.393, Brier 0.034;
T.L5.dd 0.392 / 0.035; T.L4.dd 0.387 / 0.038; T.L2.dd 0.366 / 0.072; T.L6.sd 0.329 / 0.039 (sd is
below dd by design: a real declarer makes fewer tricks than double dummy). Today's L4: 0.363 / 0.070;
placeholder 0.144 / 0.205.

**The 500-pair subset with BEN** (`tc2/sub500`, imp_nv capped): A1.L4 0.288, BEN.L6sd 0.260, W
0.136; T.L6.dd 0.178, T.L6.sd 0.161, T.L5.dd 0.194, T.L5.sd 0.181, T.L4.dd 0.212, T.L4.sd 0.193,
T.L2.dd 0.294, T.L2.sd 0.309; T.L6x 0.176. P(12) Brier: BEN 0.050, T.L6.dd 0.030, T.L6.sd 0.027.

**Ruling 4 (adoption).** T.L4.dd is clearly below A1.L4 (0.518 [0.498, 0.545] against 0.778
[0.747, 0.810]), the halves agree (0.520 and 0.517 against 0.791 and 0.766), and no grey bin at L4
is worse: by the whole grey the counter's gain is 0.22 to 0.37 IMP in every populated bin, by the
slam-entry grey 0.20 to 1.60, every interval below zero (one bin of 5 decisions ties). That is the
dd mode, which ruling 1 says decides in v1. T.L4.sd was run on the 500 subset only (0.193 against
0.288; sd at a ranged level is the slow path). Levels: T.L5 is below T.L4 (0.480 against 0.518),
the first odds that read L5's honour placement; T.L2 (shape only) is below today's L2 (0.819
against 1.024).

**Time** (4 threads, thread time per unit, 200 layouts or partner hands; r1 has 2.1 strains a
case):

| what | time |
|---|---|
| dd, L6, a whole case | ~19 ms (about 9 ms a strain); all of r1 in 82 s on 4 threads |
| sd, L6, a whole case | ~30 ms (about 14 ms a strain); all of r1 in 127 s |
| dd at L4 (partner sampled), a decision and strain | ~24 ms |
| sd at L4, a decision and strain | ~170 ms |
| the solver cap normalisation (same counts) | 2.6x faster than before it at L6 + L4 |

dd at L6 is inside section 5's budget (5-10 ms a strain); the ranged levels are 2-3 times over it
in dd and far over it in sd.
### 12.7 What remains

- **Eight-card fits.** The counter's gain is smallest there (T.L4.dd 0.537 against A1.L4 0.558;
  on the 500 subset it was behind), because today's table is already good on 8-card fits and the
  plan's per-layout error (MAE about 0.3 trick at eleven and twelve tricks) lands on the slam
  boundary. (0.23 since section 16, which also cut the regret here.) The remaining 4-4 and 5-3 errors are mostly single structural miscounts of a pair (the
  same trick missed on most layouts): transport for discards (an entry to the hand with the long
  suit is checked for ruffs, not yet for discards), ruffing finesses and trump communications.
- **Dummy reversal.** On when it ruffs at least once; on the layouts where it wins it is still
  about half a trick high (the other hand's transport and the ruffing hand's trump control are
  approximations). It improves regret overall, so it stays on.
- **Notrump dynamics.** The race does not see the attack destroy an entry (a heart lead that
  knocks out the only entry to the long spades), squeezes (ruling 2) or the defence's discarding
  problems; NT is about right on average (bias near 0) with a mean absolute error of half a trick.
- **sd.** The single-dummy mode subtracts the PIMC declarer's per-suit guessing loss and uses the
  blind lead model; the plan's own choices are still per layout. The per-target plans of section 3
  (a safety play for twelve) and the check of the sd - dd gap against the expert spread (4.1,
  internal) are not done.
- **Speed.** At the ranged levels (partner sampled) the solver's memo hits less: about 24 ms a
  decision and strain in dd and 170 ms in sd at 200 samples, against section 5's 5-10 ms.
  Precomputing each suit's vector (capped values for every round count and both leaders in one
  pass) is the next optimisation; fewer samples where the grey is low is the other.
- Unchanged from 11.5: grey class weights for partner (ruling 7), E/W silence weights (ruling 6),
  the regression yardstick of 7.3, the second track of section 8, and the engine switch.

---

## 13. The engine switch: `tuning.slam.odds = counter` (2026-12-16)

Rick approved the switch and the targeted real-auction A/B (the targeted-tests rule of 12-12).
Built and measured; **default stays `table`**. The counter changes nothing unless a side's tuning
says `slam.odds = counter` (`--set tuning.slam.odds=counter`, `--ns-set`, a profile).

### 13.1 Wiring

- **The key.** `slam.odds`, enum `table | counter`, declared in the pack's `tuning/common.toml`
  (bridge-common-conventions PR 344, `[slam]`), read by the engine by name (`tuning::SLAM_ODDS`,
  in `ENGINE_TUNING`; `Valuation::slam_odds`). A pack without the key plays `table`; the
  compiled-in pack in this repo has no key until its next sync, so `--set tuning.slam.odds=...`
  needs `--rules <pack checkout>` until then.
- **One choke point.** `Ctx::slam_odds(t)` (eval.rs) is the only caller of Layer 1 for `we.slam`,
  `we.grand`, `we.worth_yes/ask/try` and the ask's EV. Under `counter` it returns
  `tricks::odds::counter_odds` in place of `slam::odds_from`, same type (`slam::Odds`): p11, p12,
  p13, the three keycard classes (`by_missing`, for `worth_ask`'s EV), and the odds at partner's
  top. `slam::worth`, `p_star` and `ask_ev` are untouched, so only the source of the odds changes.
  (`menu::ev` is not called by the engine yet; the rules read `worth_*`.)
- **The count** (`crates/engine/src/tricks/odds.rs`). Input: my exact hand, trump `t`, and
  `slam::PartnerRanges` (what the knowledge holds of partner: his trump length, side-suit lengths,
  HCP, the trump queen, the keycard counts his answers allow). Partner is drawn from those
  ranges, the defenders from the remaining cards, and `DeclarerPlan` counts declarer's tricks
  double dummy (ruling 1), with the benchmark's fixed declarer (longer trumps, then more HCP,
  then me) and trump `t` as the strain. The keycard classes are the samples split by the
  keycards the pair misses (none, one, two or more); "at his top" is a second count with his HCP
  at his maximum, on half the samples. Uniform partner draws (ruling 7), no E/W silence weights
  (ruling 6), no per-target planning.
- **Samples and cost.** 200 layouts for the main count and 100 for the top
  (`odds::SAMPLES`; `RBB_COUNTER_SAMPLES` overrides it for experiments). Measured in release,
  one decision and strain (main plus top): **30 to 50 ms** (`odds_timing`, an ignored test:
  narrow ranges 36-52 ms, open 31-36 ms). A decision asks the same question from many rules, so
  the answer is memoised per thread by its whole input and the dealing is seeded by it: one
  counted answer per position and trump suit, the same number on every call. Bidding 2,000 slam-
  zone boards (`bid-pbn`, 21GF-DEFAULT, whole auctions, both tables): table 105 / 122 s, counter
  109 / 130 s (noisy machine), about 3 ms a board more, 5%. Far inside the live budget (1.5 s an
  average call). The solver's memo is capped at a million entries a thread (the benchmark's three
  million is for one batch).
- **Fallbacks.** Where the sampler finds fewer than ten partner hands the table answers (as it
  does where it has no row); at his top, too.
- **Sampling frequency (found by the A/B, section 13.3).** `deal::sample_partner`, the
  benchmark's sampler, draws each suit's length uniformly within its range: right for the
  benchmark's exact lengths, wrong for the engine's wide ranges (a side suit "0 to 13" gets
  voids and eight-card suits at the frequency of three-card ones), which inflates slam chances.
  The engine's `odds::draw_partner` draws random thirteen-card hands from the unseen cards and
  keeps those `deal::admits` takes (3,000 tries, then the old sampler). Since 2026-12-20 the
  sampler draws the length vector at natural frequency (PRIMITIVES.md 5, "Natural lengths"), so the
  uniform-in-range draw this paragraph describes is gone, from the fallback and the benchmark
  alike; the benchmark's L2, L4 and L5 numbers above were taken with it.
- **WASM.** The counter does not depend on the suit table (`use_table` is off: the exact solver
  runs), so it compiles for `wasm32-unknown-unknown` (`./dev-build.sh check -p rbb-wasm --target
  wasm32-unknown-unknown` passes) and the switch works there in principle. Not timed in a browser
  (the native cost is 30-50 ms a decision; expect two to three times that in WASM). The default
  stays `table` there, and a request's tuning decides.
- **Reading partner is untouched.** `slam_odds` needs my exact hand, which only the actor's own
  choice has; the reading of partner's calls (a hand-free interpretation) never reaches it.
  Checked in 13.4.

### 13.2 Identity with the switch off

`compare --limit 50 --json`, all 345 scenarios (17,205 boards), release binaries of origin/main
(25b9792) and of this branch, compiled-in rules, no key set: the two JSON files are
**byte-identical** (`cmp`). Unit test `eval::term_tests::the_odds_switch_changes_the_source_only`:
`we.slam(S)` and `we.grand(S)` are bit-for-bit the same under the default valuation and under
`table`, differ under `counter`, and `counter` gives the same answer twice.

### 13.3 The targeted real-auction A/B

**Selection.** Deals of the 10M Pavlicek set that reach slam decisions: North-South hold 27 to
36 HCP between them (the zone where `we.slam`, `we.grand` and `worth_*` decide), first 2,000
matches of three seeded samples; the opponents are free to compete. The exact commands (from the
main checkout, which holds the index):

```
rbb select --from pavlicek:1M@3  --where 'hcp(north)+hcp(south) >= 27 && hcp(north)+hcp(south) <= 36' --limit 2000 --pbn selA.pbn
rbb select --from pavlicek:1M@7  ... selB.pbn      # a second sample
rbb select --from pavlicek:1M@11 ... selC.pbn      # a third, fresh sample (see below)
```

Each is bid on 21GF-DEFAULT and on 21GF-GIB (both tables the same card; two seats of each pair
over boards of varied dealer and vulnerability). The A/B is `probes/tools/self_ab.py --side ns`:
one binary, the pack at bridge-common-conventions PR 344, North-South play
`--ns-set tuning.slam.odds=table` against `=counter` on the same deals; East-West play `table`.
The verdict is the deciding side's (North-South's) p-weighted contract errors
(`errors_diff.py`), both board halves, with the change in distance from par beside it. The
selections are PBN files (Pavlicek's deals: not committed).

**First sampler (v1, `deal::sample_partner`), selections A and B** (not adopted: it draws
shapes unrealistically, see 13.1):

| selection, card | boards changed | verdict (IMPs, +: fewer errors) | halves | slams (table / counter), made-failed |
|---|---|---|---|---|
| A, DEFAULT | 51 | +77.9 | +49.9 / +28.0, agree | 338 / 361: 250-88 / 267-94 |
| A, GIB | 52 | +75.0 | +46.9 / +28.0, agree | 339 / 362: 248-91 / 265-97 |
| B, DEFAULT | 28 | -122.1 | -65.0 / -57.0, agree | 376 / 393: 295-81 / 299-94 |
| B, GIB | 28 | -84 | -49 / -35, agree | 374 / 391: 289-85 / 295-96 |

The v1 sampler bid 17 to 23 more slams in every selection and the result swung with the
selection (+78 on A, -122 on B, the second selection overturning the first): the loss is made
of keycard asks (`P 4S P : P -> 4N`, `3D P : 3N -> 4N`) that end in a failing six.

**Engine sampler (v2, `odds::draw_partner`), what ships behind the switch.** A and B are now
in-sample (v2 was written after seeing B); **C is fresh**:

| selection, card | boards changed | verdict (IMPs) | halves | distance from par | slams table / counter, made-failed | grands | missed 12+ (DD slam available) |
|---|---|---|---|---|---|---|---|
| A, DEFAULT | 30 | +5.0 (as doubled +7) | +3 / +2 agree | -5 | 338 / 336: 250-88 / 251-85 | 13 / 13 | 642 / 644 (of 932) |
| A, GIB | 30 | +6.1 | +4 / +2 agree | -4 | 339 / 336: 248-91 / 249-87 | 13 / 13 | 642 / 644 |
| B, DEFAULT | 21 | -10.0 (as doubled -14) | -18 / +8 differ | -3 | 376 / 374: 295-81 / 294-80 | 14 / 14 | 633 / 634 (of 971) |
| B, GIB | 21 | -11.0 | -15 / +4 differ | -4 | 374 / 372: 289-85 / 288-84 | 18 / 18 | 631 / 632 |
| **C, DEFAULT (fresh)** | 26 | **+33.0** (as doubled +35) | +24 / +9 agree | +33 | 389 / 380: 293-96 / 290-90 | 14 / 14 | 609 / 612 |
| **C, GIB (fresh)** | 25 | **+22.0** (as doubled +24) | +15 / +7 agree | +22 | 385 / 379: 289-96 / 287-92 | 17 / 17 | 607 / 609 |

Pooled over the three selections (6,000 boards a card): DEFAULT +28 IMPs on 77 changed boards,
GIB +17 on 76; z under 1 everywhere, so every row is "neutral" by `self_ab.py`'s rule (a
verdict needs a 3 IMP total, both halves agreeing and |z| >= 2). Distance from par agrees with
the verdict's sign in C and is within 5 IMPs in A and B. In short: with realistic partner draws
the counter changes about 1% of the boards (21 to 30 in 2,000), bids a few slams fewer and
fails a few fewer, and the effect is not distinguishable from zero.

### 13.4 The reading check (gates-need-foreign-partner-check)

The switch must change only our own choices. Checked three ways, switch off against on, same
binary, the pack at PR 344:

- `compare --limit 50`, all scenarios (17,205 boards), and the 17 slam-relevant scenarios in full
  (9,000 boards: the Gerber, Exclusion, Grand_Slam, Serious, Slam_after_*, Minor_Game_Or_Slam
  and Preempt_Keycard scenarios): **"no rule in a live auction" is 623 and 175, the same in both
  arms** (the problem lists by kind are identical on the slam set; on all scenarios one board's
  "short_fit" note goes away because our own auction changed there). The engine's reading of the
  auction (`knowledge`) differs only on boards where our own auction differs (85 of 17,205;
  43 of 9,000): on every board where our auction is unchanged, `knowledge` and `problems` are
  identical (17,137 and 8,957 boards).
- `read_as` (our calls that partner reads by a higher-priority rule than chose them) differs on
  31 boards of the first set whose auctions are unchanged: the call is the same, the rule that
  chose it is the fallback rather than a slam rule (the slam rule's `worth` condition no longer
  holds). It is an attribution of our own choice, not a reading of partner.
- `explain-auction --json` on 400 of BBA's reference auctions (250 with a slam-level call, 150
  other), with and without `--deal` (800 runs an arm, both cards of each board, the final binary):
  **no run differs**, byte for byte, between `table` and `counter` (the whole review: what each call
  shows, what is known about every seat, each hand's own view). The engine's reading of partner
  does not move; only our own choices can.

### 13.5 What it says, and what next

- The benchmark's gain (T.L4.dd 0.518 against 0.778 imp_nv, section 12.6) does **not** carry
  into the engine's real auctions: neutral on three independent selections once the partner draws
  are realistic. The benchmark's partner ranges were exact (L4: lengths known) and its decision
  was the menu's best level; the engine's `worth_*` gate asks the table's break-even `p*` of the
  counter's p12, with partner's real, wide ranges. Both the gate and the ranges are different
  conditions. The counter's calibration (Brier 0.038 at L4 against 0.070) cannot show up if the
  rules rarely read p12 in a position where the table and counter straddle `p*` (1 to 1.5% of the
  boards do).
- **Next steps, if the switch is to be adopted**, in the order the A/B suggests: (1) the menu's
  expected value in place of `p*` (section 3: "the break-even retires with this work"): the gate
  is where the benchmark's gain came from, and it is not built in the engine; (2) the sd mode
  once the DD-to-SD ruler exists (ruling 1): dd overstates what a real declarer makes, so a gate
  tuned on DD errors bids a slam too many on the boards DD scores as fine; (3) grey-weighted
  partner draws (ruling 7).
- The switch stays available (`--set tuning.slam.odds=counter`) for those; the default is the
  table.

---

## 14. The menu's expected value in the gate: `tuning.slam.worth = menu` (2026-12-16)

Rick approved it on 2026-12-15 (section 3: "the break-even retires with this work"); 13.5 named
it the first next step. Built behind a second switch, **off by default**: `slam.worth`,
`break_even | menu`, declared in the pack's `tuning/common.toml` beside `slam.odds` and read by
the engine by name (`tuning::SLAM_WORTH`, `Valuation::slam_worth`). The two switches are
independent, so the A/B can tell the gate's effect from the source's.

### 14.1 Design (frozen before any measurement)

**One choke point.** `Ctx::worth_of` (eval.rs) is the only place `we.worth_yes / ask / try`
are decided; it reads Layer 1 from `Ctx::slam_layer1` (the one place the odds source is
chosen; `slam_odds` is its odds part) and hands it to `slam::worth` (break-even) or
`menu::worth` (menu). `keycards_assume_high`'s p* (six on the higher of an ambiguous count)
is not a `worth` decision and keeps its break-even.

**What the menu reads** (`menu::WorthInput`): declarer's trick distribution now, the same split
by what an ask would tell (each class's share and distribution), and at partner's top.

- *Under `counter`*: the counter's layouts, kept as counts (`tricks::odds::Counts`, the
  histogram of tricks by keycards missing, none / one / two or more, and by whether the pair
  holds the trump queen). The odds `we.slam`, `we.grand` and the break-even read are computed
  from the same counts, summed over the queen, so `counter + break_even` is bit-for-bit what it
  was (no draw of the generator moves). The distribution now is all layouts; the answers are
  the six (keycards, queen) classes; the top is the count at his top.
- *Under `table`*: the table's p11, p12 and p13 as `menu::lumped` distributions (13 with p13,
  12 with p12 - p13, 11 with p11 - p12, ten the rest), and the answers are its three keycard
  classes (the queen is averaged inside each: the table has no queen split per class). So
  `table + menu` changes the gate and not the source.
- Where the counter has no answer (fewer than ten hands through the sampler) the table's
  distributions stand, part by part, as the odds do.

**The decision** (`menu::worth(target, strain, scoring, c, input, asked)`):

- *yes*: the best level now is `target` or higher. For a small slam (`target` 6) the levels are
  the menu's: game, five, six, seven (five is game in a minor). For a grand (7) they are six and
  seven: the grand is decided over the small slam, as the break-even of seven over six was.
- *ask* (only before partner has answered, as before): each answer class takes its best level
  among those an ask leaves, and the classes' mean beats the best now. An ask passes the game
  below five, so the levels after it are five, six and seven for a small slam (six and seven
  for a grand): five going down where the game made is what the ask costs, as `ask_ev`
  counted it. Seven stays on the menu after a small-slam ask (the rules go on to kings with
  none missing). `ask_contract`'s fixed contract per class goes: each class plays its best.
- *try*: the best level with partner at his top is `target` or higher.
- The four answers stay exclusive (yes, then ask, then try, then no), as `slam::worth`'s.

**The reference contract.** Each level is valued against the other table's contract in the same
strain: the game for a small slam (as `menu::ev` and the benchmark do), six for a grand. At
IMPs the reference matters, because the scale is not linear: valued against game, 7S vulnerable
on 13 tricks over 6S is 17 - 13 = 4 IMPs and one down is -13 - 13 = -26, a break-even of 87%;
against six it is +13 / -17, 57%, the break-even's own figure. Valued against the level below,
a two-level choice on a lumped distribution is exactly the break-even (unit test
`the_menu_agrees_with_the_break_even_on_a_lumped_major`); the menu differs where the
distribution has more than two outcomes (down two, five down, overtricks) and where the ask's
classes are split more finely.

**Partner's correction `c`** (the rules' third argument, the chance he corrects a wrong stop):
a stop below `target` is credited, on the layouts where `target` makes, with `target`'s score
with chance `c` (`menu::ev_corrected`). This is the break-even's `c`: L / (L + (1 - c) G) is
exactly where `target` and the corrected stop are equal on a two-outcome distribution. Every
rule in the pack passes 0 today.

**The fixed declarer.** The counter's (more trumps, then more HCP, then me, section 13.1): the
distribution is that hand's tricks with `x` as trumps. No other strain is on this menu: `worth`
asks about a suit; the choice among strains (6NT against 6S, two fits) stays the benchmark's
X arm (ruling 3) and is not part of this gate.

**Scoring.** IMPs at the bidder's vulnerability (`imp_nv` / `imp_vul`), or matchpoints as the
sign of the difference against the reference (`menu::scoring_of`): at matchpoints the sign of
the difference between two levels on the same layout does not depend on vulnerability.
Undoubled throughout: a failing contract is not taken as doubled (the p-weighted doubled score
of TOOLS 2.2 is the next thing the menu needs, below).

**Determinism.** The menu is arithmetic over the counts; the counts are the counter's, seeded by
the whole input and memoised, so a position gives the same answer every time (unit test
`the_worth_switch_is_identity_off_and_deterministic_on`, which also checks that the default
valuation answers `worth_*` exactly as `break_even` under the table).

**What the menu lacks** (not built here, recorded for the next step):

1. Doubled contracts: a failing slam is scored undoubled; the opponents' double (p-weighted,
   TOOLS 2.2) would make the failing layouts dearer, mostly at seven.
2. Notrump and other strains: 6NT at matchpoints, the second fit.
3. The kings: the answer classes split by keycards and the queen only; the king ask after
   them is not resolved, so the grand's ask is credited less than it could be.
4. A minor's answer can pass five of the minor (4NT - 5S over clubs): the levels after an ask
   are taken as available, as the break-even's `ask_contract` took them.
5. Single dummy (ruling 1): the distributions are double dummy, so the menu sees declarer
   making what only DD makes; the DD-to-SD ruler comes first.
6. Partner's draws are uniform within his ranges (ruling 7); the grey weights come later.

**Selections.** The design and its unit tests were frozen before any run with the switch.
None of the three selections was looked at for this design; A and B shaped the counter's
sampler (section 13.3), C did not.

### 14.2 Measured (2026-12-16)

**Identity.** `compare --limit 50 --json --pbs <PBS>`, all 345 scenarios (17,205 boards), release
binaries of main (298b2e6) and of this branch, compiled-in rules (no key): **byte-identical**
(`cmp`).

**Real-auction A/B** (13.3's method: `self_ab.py --side ns`, one binary, the pack at
bridge-common-conventions `menu-ev-pack`; selections A, B and C of 13.3, 2,000 boards each, both
tables on 21GF-DEFAULT or 21GF-GIB). North-South play each arm against `table + break_even`;
East-West play the baseline. Verdict: North-South's p-weighted contract errors
(`errors_diff.py`), positive = fewer errors. The `counter + break_even` rows re-run 13.3's with
this binary and agree with it to the IMP on all six rows (the counts refactor moved nothing).

| selection, card, arm | changed | verdict (IMPs, +: fewer errors) | halves | z | distance from par | small slams base / arm, made-failed | grands | missed 12+ |
|---|---|---|---|---|---|---|---|---|
| A, DEFAULT, counter + menu | 32 | +29.0 (as doubled +31) | +16 / +13 agree | +0.6 | +16 | 338 / 337: 250-88 / 252-85 | 13 / 13 | 642 / 643 (of 932) |
| B, DEFAULT, counter + menu | 25 | -42.1 (as doubled -45) | -26 / -16 agree | -0.9 | -32 | 376 / 380: 295-81 / 295-85 | 14 / 14 | 633 / 633 (of 971) |
| C, DEFAULT, counter + menu | 30 | +15.9 (as doubled +13) | +43 / -27 differ | +0.3 | +16 | 389 / 387: 293-96 / 293-94 | 14 / 14 | 609 / 608 (of 936) |
| A, GIB, counter + menu | 33 | +26.1 (as doubled +28) | +13 / +13 agree | +0.5 | +13 | 339 / 338: 248-91 / 250-88 | 13 / 13 | 642 / 642 (of 932) |
| B, GIB, counter + menu | 23 | +3.0 (as doubled +4) | -10 / +13 differ | +0.1 | +13 | 374 / 377: 289-85 / 290-87 | 18 / 18 | 631 / 630 (of 971) |
| C, GIB, counter + menu | 29 | +29.0 (as doubled +27) | +34 / -5 differ | +0.6 | +29 | 385 / 384: 289-96 / 290-94 | 17 / 17 | 607 / 605 (of 936) |
| A, DEFAULT, table + menu | 3 | -0.0 (as doubled -2) | -0 / +0 differ | -0.0 | -3 | 338 / 341: 250-88 / 252-89 | 13 / 13 | 642 / 640 (of 932) |
| B, DEFAULT, table + menu | 6 | -34.0 (as doubled -35) | +0 / -34 differ | -1.7 | -31 | 376 / 380: 295-81 / 295-85 | 14 / 14 | 633 / 633 (of 971) |
| C, DEFAULT, table + menu | 7 | -14.1 (as doubled -17) | -3 / -11 agree | -0.6 | -14 | 389 / 394: 293-96 / 296-98 | 14 / 14 | 609 / 605 (of 936) |
| A, GIB, table + menu | 2 | +13.0 (as doubled +13) | +13 / +0 differ | +3.7 | +10 | 339 / 341: 248-91 / 250-91 | 13 / 13 | 642 / 640 (of 932) |
| B, GIB, table + menu | 6 | -6.0 (as doubled -5) | +3 / -9 differ | -0.3 | -3 | 374 / 379: 289-85 / 291-88 | 18 / 18 | 631 / 629 (of 971) |
| C, GIB, table + menu | 7 | -12.0 (as doubled -14) | -12 / -0 agree | -0.5 | -12 | 385 / 390: 289-96 / 292-98 | 17 / 17 | 607 / 603 (of 936) |
| A, DEFAULT, counter + break_even | 30 | +5.0 (as doubled +7) | +3 / +2 agree | +0.1 | -5 | 338 / 336: 250-88 / 251-85 | 13 / 13 | 642 / 644 (of 932) |
| B, DEFAULT, counter + break_even | 21 | -10.0 (as doubled -14) | -18 / +8 differ | -0.2 | -3 | 376 / 374: 295-81 / 294-80 | 14 / 14 | 633 / 634 (of 971) |
| C, DEFAULT, counter + break_even | 26 | +33.0 (as doubled +35) | +24 / +9 agree | +0.7 | +33 | 389 / 380: 293-96 / 290-90 | 14 / 14 | 609 / 612 (of 936) |
| A, GIB, counter + break_even | 30 | +6.1 (as doubled +8) | +4 / +2 agree | +0.1 | -4 | 339 / 336: 248-91 / 249-87 | 13 / 13 | 642 / 644 (of 932) |
| B, GIB, counter + break_even | 21 | -11.0 (as doubled -15) | -15 / +4 differ | -0.3 | -4 | 374 / 372: 289-85 / 288-84 | 18 / 18 | 631 / 632 (of 971) |
| C, GIB, counter + break_even | 25 | +22.0 (as doubled +24) | +15 / +7 agree | +0.5 | +22 | 385 / 379: 289-96 / 287-92 | 17 / 17 | 607 / 609 (of 936) |
| **pooled A+B+C, DEFAULT, counter + menu** | 87 | +2.9 (as doubled -1) | +33 / -30 differ | +0.0 | +0 | 1103 / 1104: 838-265 / 840-264 | 41 / 41 | 1884 / 1884 (of 2839) |
| **pooled A+B+C, both, counter + menu** | 172 | +61.0 (as doubled +58) | +70 / -9 differ | +0.5 | +55 | 2201 / 2203: 1664-537 / 1670-533 | 89 / 89 | 3764 / 3761 (of 5678) |
| **pooled A+B+C, GIB, counter + menu** | 85 | +58.1 (as doubled +59) | +37 / +21 agree | +0.7 | +55 | 1098 / 1099: 826-272 / 830-269 | 48 / 48 | 1880 / 1877 (of 2839) |
| **pooled A+B+C, DEFAULT, table + menu** | 16 | -48.1 (as doubled -54) | -3 / -45 agree | -1.3 | -48 | 1103 / 1115: 838-265 / 843-272 | 41 / 41 | 1884 / 1878 (of 2839) |
| **pooled A+B+C, both, table + menu** | 31 | -53.1 (as doubled -60) | +1 / -54 differ | -1.1 | -53 | 2201 / 2225: 1664-537 / 1676-549 | 89 / 89 | 3764 / 3750 (of 5678) |
| **pooled A+B+C, GIB, table + menu** | 15 | -5.0 (as doubled -6) | +4 / -9 differ | -0.2 | -5 | 1098 / 1110: 826-272 / 833-277 | 48 / 48 | 1880 / 1872 (of 2839) |
| **pooled A+B+C, DEFAULT, counter + break_even** | 77 | +28.0 (as doubled +28) | +9 / +19 agree | +0.4 | +25 | 1103 / 1090: 838-265 / 835-255 | 41 / 41 | 1884 / 1890 (of 2839) |
| **pooled A+B+C, both, counter + break_even** | 153 | +45.1 (as doubled +45) | +13 / +32 agree | +0.4 | +39 | 2201 / 2177: 1664-537 / 1659-518 | 89 / 89 | 3764 / 3775 (of 5678) |
| **pooled A+B+C, GIB, counter + break_even** | 76 | +17.1 (as doubled +17) | +4 / +13 agree | +0.2 | +14 | 1098 / 1087: 826-272 / 824-263 | 48 / 48 | 1880 / 1885 (of 2839) |

**What it says.**

- **The candidate, `counter + menu`, is neutral**: +61 IMPs pooled over both cards and 172
  changed boards (12,000 board-tables), z +0.5, halves +70 / -9 differing. Its spread by
  selection is the counter's (A +29 / +26, B -42 / +3, C +16 / +29): the fresh selection C is
  positive on both cards, but B on DEFAULT is -42 with both halves agreeing. Against the
  counter with the break-even (+45, 153 boards), the menu adds about +16 IMPs on 12,000
  board-tables: nothing measurable. Slams: the same number bid (2,203 against 2,201 small slams,
  failures 533 against 537), grands unchanged (89), missed 12+ 3,761 against 3,764.
- **`table + menu` loses a little**: -53 pooled on 31 boards (z -1.1, halves +1 / -54); DEFAULT
  -48, halves agreeing, z -1.3: neutral by the rule but the sign is clear where it moves. It
  bids 24 more small slams, 12 of them failing. So the gate change alone, without the counter's
  distribution, is not a gain; the counter's distribution is what keeps the candidate level.
- **Where the menu arms move** (first differing calls): mostly `P 3D P : 3N -> 4N`, the
  minor-suit verdict of `slam-entry.bid` (`minor_layer`: `worth_yes | worth_ask` in a minor).
  Two things the design left out show up there, both in section 14.1's list of what the menu
  lacks:
  1. *3NT is not on a minor's menu.* For a minor the menu's floor is five of the minor, so the
     ask is compared with 5m, not with the 3NT the auction actually offers; the menu asks where
     3NT was the better spot (B-DEFAULT 239, 1489: 3NT made, the ask reached 6D one down).
  2. *The continuation after the ask is the rules', not each class's best.* The menu credits
     every answer class with its best level; the rules after the answer bid six with at most one
     keycard missing (`ask_contract`'s model), so the classes where the menu would stop in five
     still reach six. `ask_ev`'s fixed contract per class was the honest model of the rules
     that follow; the menu's best-per-class is the model of rules that would also read the
     menu after the answer.
  The counter + menu arm also moves `P 4S P : P -> 4N` and `P 4H P : 4N -> P` (rkcb-1430's
  `worth_yes`, the major-suit raises), in both directions about evenly.

**Reading check** (13.4's method), switch off (`table + break_even`) against on, one binary, the
pack worktree:

- `compare --limit 50`, all 345 scenarios (17,205 boards): `counter + menu` changes our auction on
  56 boards, `table + menu` on 5; on every board whose auction is unchanged (17,149 and 17,200)
  `knowledge` and `problems` are identical, and the problem counts by kind are the same in both
  arms (no_rule 627, contradiction 376, short_fit 246, artificial_contract 37, broken_force 10).
  `read_as` differs on 17 unchanged boards under `counter + menu` (0 under `table + menu`): the
  attribution of our own unchanged call to a fallback rather than a slam rule, as in 13.4.
- `explain-auction --json` on the 400 BBA reference auctions of 13.4 (250 with a slam-level call,
  150 other), with and without `--deal`: 800 runs an arm, **no run differs**, for either
  `counter + menu` or `table + menu`.

**Speed** (release, `tricks::odds::tests::worth_timing`, five fresh hands, partner 3-5 trumps and
10-14): **table + menu 0.04 ms** a decision, **counter + menu 41 ms** (the counter's two counts;
the menu itself is 1.5 us). The menu adds nothing measurable to either source; the cost is the
counter's (13.1: 30-50 ms), memoised per position.

### 14.3 What next

The switch stays, off by default; nothing is adopted. Neither arm clears the bar (a 3 IMP total
with agreeing halves and |z| >= 2). Before the menu can be judged as the gate it was designed to
be, the two gaps above need closing: a minor's menu with 3NT on it (the reference and the levels
per strain; ruling 3's strain arm), and an ask whose continuation is what the rules will bid
(either `ask_contract`'s fixed classes under the menu's distributions, or the rules after the
answer reading the menu too). Rick answered the questions on 2026-12-16 (below): v2 builds
them (14.4) and is measured in 14.5.

### Rulings 12-16 (menu)

Rick's answers (2026-12-16, after 14.2) to the questions of this work:

1. **The ask's continuation is what the rules bid today.** The ask keeps `ask_contract`'s
   classes (six with at most one keycard missing, else five; for a grand seven with none, else
   six) and values them with the menu's distributions. The rules after the answer reading the
   menu is a later, separate step.
2. **A minor's menu includes 3NT** as the cross-strain reference: the minor ask is weighed
   against the 3NT on offer.
3. **A grand's reference stays six**, as p*'s.
4. **A failing slam is scored doubled, p-weighted**, as the yardstick scores it (TOOLS 2.2, the
   default p model).

### 14.4 Design deltas (menu v2)

All under `slam.worth = menu`; the default and `break_even` are unchanged.

- **The ask** (ruling 1, `menu::worth`): the answer classes are the three keycard classes, and
  class k plays `slam::ask_contract(target, minor, k)` against the reference. The best level per
  class and the trump-queen split are gone.
- **The doubled slam** (ruling 4, `rbb_engine::doubling`): the yardstick's fitted models
  (`probes/doubling-p-model.json`, compiled in; profile `default`, the mean of BBA and Brill,
  clamped 0.01-0.97 as `rbb_compare::errors` does). A failing six or seven, ours or the
  reference's, is valued p doubled and 1 - p undoubled (four combinations, so the IMP scale is
  applied to each score difference). The model's auction features are those of an uncontested
  auction: at a decision the auction is not over, and the opponents' calls so far are not
  read (a gap). The defenders' trumps, trump honours and HCP behind and in front of declarer
  come from each counted layout: the counter now keeps its layouts as records
  (`tricks::odds::Rec`: keycards missing, tricks, notrump tricks, defenders) and derives its
  odds from them, unchanged. Under the table the defenders' features sit at the model's means.
  Contracts below six are never doubled, as the ruling names slams.
- **3NT on a minor's menu** (ruling 2): under the counter a minor counts notrump on the same
  layouts, by the same fixed declarer, seeded by the same position (the plan draws nothing from
  the generator, so the trump counts are identical; unit test
  `notrump_is_counted_on_the_same_layouts`). The menu is then 3NT, 5m, 6m, 7m, valued against
  3NT; "yes" is six or seven of the minor. The table has no notrump count, so `table + menu`
  keeps five as a minor's floor (the two arms now differ in this too). The cost: a minor
  decision under the menu counts twice as many plans.
- **The grand** (ruling 3): unchanged, six and seven against six.
- Tests: `menu::tests::worth_from_the_menu` (the one-missing class plays six and loses),
  `a_failing_slam_is_doubled_with_p`, `a_minor_weighs_the_ask_against_three_notrump`,
  `doubling::tests::slams_are_doubled_more_as_they_go_further_down`,
  `tricks::odds::tests::counts_split_by_answer_and_add_up` and
  `notrump_is_counted_on_the_same_layouts`.

### 14.5 Measured, v2 (2026-12-16)

Same method as 14.2: one binary (menu-ev2, 09f2d40), the pack with `slam.worth` (bridge-common-
conventions #352 at d6a7283d), selections A, B and C of 13.3, North-South arms against
`table + break_even`, East-West the baseline; the verdict is North-South's p-weighted contract
errors. The design was frozen before any v2 run; all three selections were seen by v1 (14.2).

**Identity.** Switch off, `compare --limit 50 --json` on all 345 scenarios (17,205 boards),
release binaries of main (36238be) and of this branch, compiled-in rules: **byte-identical**.

| selection, card, arm | changed | verdict (IMPs, +: fewer errors) | halves | z | distance from par | small slams base / arm, made-failed | grands | missed 12+ |
|---|---|---|---|---|---|---|---|---|
| A, DEFAULT, counter + menu | 31 | +14.0 (as doubled +16) | +16 / -2 differ | +0.3 | +4 | 338 / 336: 250-88 / 251-85 | 13 / 13 | 642 / 644 (of 932) |
| B, DEFAULT, counter + menu | 21 | -0.0 (as doubled -3) | -9 / +9 differ | -0.0 | +7 | 376 / 376: 295-81 / 295-81 | 14 / 14 | 633 / 633 (of 971) |
| C, DEFAULT, counter + menu | 27 | +24.0 (as doubled +23) | +35 / -11 differ | +0.5 | +24 | 389 / 383: 293-96 / 291-92 | 14 / 14 | 609 / 611 (of 936) |
| A, GIB, counter + menu | 31 | +15.1 (as doubled +17) | +17 / -2 differ | +0.3 | +5 | 339 / 336: 248-91 / 249-87 | 13 / 13 | 642 / 644 (of 932) |
| B, GIB, counter + menu | 22 | +10.0 (as doubled +7) | -6 / +16 differ | +0.2 | +17 | 374 / 375: 289-85 / 290-85 | 18 / 18 | 631 / 630 (of 971) |
| C, GIB, counter + menu | 26 | +13.0 (as doubled +12) | +26 / -13 differ | +0.3 | +13 | 385 / 382: 289-96 / 288-94 | 17 / 17 | 607 / 608 (of 936) |
| A, DEFAULT, table + menu | 0 | +0.0 (as doubled +0) | +0 / +0 differ | +0.0 | +0 | 338 / 338: 250-88 / 250-88 | 13 / 13 | 642 / 642 (of 932) |
| B, DEFAULT, table + menu | 0 | +0.0 (as doubled +0) | +0 / +0 differ | +0.0 | +0 | 376 / 376: 295-81 / 295-81 | 14 / 14 | 633 / 633 (of 971) |
| C, DEFAULT, table + menu | 0 | +0.0 (as doubled +0) | +0 / +0 differ | +0.0 | +0 | 389 / 389: 293-96 / 293-96 | 14 / 14 | 609 / 609 (of 936) |
| A, GIB, table + menu | 0 | +0.0 (as doubled +0) | +0 / +0 differ | +0.0 | +0 | 339 / 339: 248-91 / 248-91 | 13 / 13 | 642 / 642 (of 932) |
| B, GIB, table + menu | 0 | +0.0 (as doubled +0) | +0 / +0 differ | +0.0 | +0 | 374 / 374: 289-85 / 289-85 | 18 / 18 | 631 / 631 (of 971) |
| C, GIB, table + menu | 0 | +0.0 (as doubled +0) | +0 / +0 differ | +0.0 | +0 | 385 / 385: 289-96 / 289-96 | 17 / 17 | 607 / 607 (of 936) |
| A, DEFAULT, counter + break_even | 30 | +5.0 (as doubled +7) | +3 / +2 agree | +0.1 | -5 | 338 / 336: 250-88 / 251-85 | 13 / 13 | 642 / 644 (of 932) |
| B, DEFAULT, counter + break_even | 21 | -10.0 (as doubled -14) | -18 / +8 differ | -0.2 | -3 | 376 / 374: 295-81 / 294-80 | 14 / 14 | 633 / 634 (of 971) |
| C, DEFAULT, counter + break_even | 26 | +33.0 (as doubled +35) | +24 / +9 agree | +0.7 | +33 | 389 / 380: 293-96 / 290-90 | 14 / 14 | 609 / 612 (of 936) |
| A, GIB, counter + break_even | 30 | +6.1 (as doubled +8) | +4 / +2 agree | +0.1 | -4 | 339 / 336: 248-91 / 249-87 | 13 / 13 | 642 / 644 (of 932) |
| B, GIB, counter + break_even | 21 | -11.0 (as doubled -15) | -15 / +4 differ | -0.3 | -4 | 374 / 372: 289-85 / 288-84 | 18 / 18 | 631 / 632 (of 971) |
| C, GIB, counter + break_even | 25 | +22.0 (as doubled +24) | +15 / +7 agree | +0.5 | +22 | 385 / 379: 289-96 / 287-92 | 17 / 17 | 607 / 609 (of 936) |
| **pooled A+B+C, DEFAULT, counter + menu** | 79 | +38.0 (as doubled +36) | +42 / -4 differ | +0.5 | +35 | 1103 / 1095: 838-265 / 837-258 | 41 / 41 | 1884 / 1888 (of 2839) |
| **pooled A+B+C, both, counter + menu** | 158 | +76.1 (as doubled +72) | +79 / -3 differ | +0.7 | +70 | 2201 / 2188: 1664-537 / 1664-524 | 89 / 89 | 3764 / 3770 (of 5678) |
| **pooled A+B+C, GIB, counter + menu** | 79 | +38.0 (as doubled +36) | +37 / +1 agree | +0.5 | +35 | 1098 / 1093: 826-272 / 827-266 | 48 / 48 | 1880 / 1882 (of 2839) |
| **pooled A+B+C, DEFAULT, table + menu** | 0 | +0.0 (as doubled +0) | +0 / +0 differ | +0.0 | +0 | 1103 / 1103: 838-265 / 838-265 | 41 / 41 | 1884 / 1884 (of 2839) |
| **pooled A+B+C, both, table + menu** | 0 | +0.0 (as doubled +0) | +0 / +0 differ | +0.0 | +0 | 2201 / 2201: 1664-537 / 1664-537 | 89 / 89 | 3764 / 3764 (of 5678) |
| **pooled A+B+C, GIB, table + menu** | 0 | +0.0 (as doubled +0) | +0 / +0 differ | +0.0 | +0 | 1098 / 1098: 826-272 / 826-272 | 48 / 48 | 1880 / 1880 (of 2839) |
| **pooled A+B+C, DEFAULT, counter + break_even** | 77 | +28.0 (as doubled +28) | +9 / +19 agree | +0.4 | +25 | 1103 / 1090: 838-265 / 835-255 | 41 / 41 | 1884 / 1890 (of 2839) |
| **pooled A+B+C, both, counter + break_even** | 153 | +45.1 (as doubled +45) | +13 / +32 agree | +0.4 | +39 | 2201 / 2177: 1664-537 / 1659-518 | 89 / 89 | 3764 / 3775 (of 5678) |
| **pooled A+B+C, GIB, counter + break_even** | 76 | +17.1 (as doubled +17) | +4 / +13 agree | +0.2 | +14 | 1098 / 1087: 826-272 / 824-263 | 48 / 48 | 1880 / 1885 (of 2839) |

**What it says.**

- **`counter + menu`: +76 IMPs pooled** on 158 changed boards of 12,000 (z +0.7, halves +79 /
  -3 differing): **neutral**, a little better than v1 (+61, z +0.5) and than the counter with the
  break-even (+45, z +0.4). Positive or zero in every row (A +14 / +15, B 0 / +10, C +24 / +13):
  v1's B-DEFAULT -42 is gone. Thirteen fewer failing small slams in 12,000 boards (524 failures
  against 537, 2,188 bid against 2,201), grands unchanged, missed 12+ 3,770 against 3,764.
- **`table + menu` changes no board** in the 12,000 nor in the 17,205 of `compare --limit 50`:
  with the table's lumped counts, `ask_contract`'s classes (ruling 1) make the menu's ask the
  break-even's `ask_ev`, "yes" over two outcomes is p* (14.1), a failing six on the lumped
  counts is down one, where p-weighted doubling moves 500-550 points within one IMP band, and
  the table has no notrump count. So the gate change is now neutral by construction under the
  table, and everything the menu does comes from the counter's layouts.
- **The minor position `P 3D P : 3N -> 4N`** (the first differing call, both cards, three
  selections): v1 counter + menu 10 boards, -8 IMPs; v1 table + menu 16 boards, -117; v2 counter
  + menu 2 boards, 0; v2 table + menu none (the counter + break_even arm: 4 boards, -14, both
  rounds). With 3NT as the reference (ruling 2) and the rules' continuation (ruling 1) the menu
  no longer asks over 3NT where 3NT was the spot.

**Reading check** (switch off against on, one binary, the pack snapshot): `compare --limit 50`,
17,205 boards: `counter + menu` changes our auction on 43 boards, `table + menu` on none; on
every unchanged board (17,162 and 17,205) `knowledge` and `problems` are identical, and the
problem counts by kind are the same (no_rule 627, contradiction 376, short_fit 246,
artificial_contract 37, broken_force 10). `read_as` differs on 17 unchanged boards under
`counter + menu` (our own unchanged call attributed to a fallback, as in 13.4).
`explain-auction --json` on the 400 BBA auctions of 13.4, with and without `--deal`: no run
differs, either arm.

**Speed** (release, `worth_timing`, five fresh hands, spades): table + menu 0.12 ms a decision,
counter + menu 43 ms, of which the menu itself 1.4 ms (the doubling model per layout, four
score combinations per contract; v1's menu took 1.5 us). A minor decision under the menu counts
notrump too: about twice the counter's cost (not timed apart).

**Verdict.** Not adopted: neutral by the rule (a 3 IMP total with agreeing halves and |z| >= 2).
The candidate is now no worse than the counter alone on every selection, and the menu's v1
failure (the minor ask over 3NT) is fixed. What remains open: the auction features of the
doubling model (uncontested assumed), the kings in the grand's ask, single dummy (ruling 1 of
the counter), and the rules after the answer reading the menu (Rick's later step).

## 15. The counter sees what a relay showed (2026-12-18)

Section 3.1 of docs/kk-relay-finish.md. Under `tuning.slam.odds = counter` the odds were counted
on partner hands drawn from his HCP, his lengths, the trump queen and the keycard count alone.
`Ctx::slam_ranges` built `PartnerRanges` from the knowledge and `odds::hand_ranges` rebuilt the
suit-indexed `HandRanges` from it, so every other honour his calls had placed (the kings and aces
by suit, the jacks, the controls) was dropped; after exact lengths and a control count the
layouts included hands the auction had already excluded.

### 15.1 What changed

- **`slam::SlamRanges`** = `PartnerRanges` (the table's input, unchanged) + the whole
  `grey::HandRanges`. `Ctx::slam_ranges` fills `HonourFilter::full`, the 16-card honour set from
  `SeatKnowledge::honours(others)` (my cards out, tied to his HCP and lengths), when his calls said
  anything about honours. `counter_counts` and `counter_odds` take it.
- **`deal::Exact`**, the sampler for exact lengths (four single-value ranges summing to 13).
  Given the lengths a hand is its honour holding plus, in each suit, which unseen spots fill it. The
  legal holdings are listed once (subsets of the honours I do not hold that lie in the set, meet
  `held`/`denied`, the HCP band, the keycard mask and the controls, and fit each suit's length),
  each weighted by the product over suits of C(unseen spots, length - honours), and a draw takes a
  holding by weight, then the spots at random. Uniform over legal hands, no rejection, nothing to
  fail after 400 tries; no legal hand gives `None` (and the count, the table's answer).
  Setup is one pass over at most 65,536 holdings. DP, support points and the balanced and freak
  flags are not read, as in `admits` (with exact lengths they follow from the HCP and shape).
- **Inexact lengths** keep the earlier path (`draw_partner`: random hands from the unseen cards,
  kept when `admits` takes them, then `sample_partner`). `admits` now also checks the honour set.
- **`odds::layouts`** deals the layouts (partner's hand, the two defenders') seeded by the key;
  `count` is built on it with the order of draws unchanged, so ranges that carry no honour set and
  inexact lengths give the layouts they gave before.
- **`odds::counter_all` / `AllCounts`**: every suit where the pair has seven cards or more on the
  layout, and notrump, counted on the same layouts, memoised on the whole input. Per layout it keeps
  partner's hand (`Layout::p`), so `counts_where` and `split_by` can split the layouts by what
  partner holds (an ask's answer) and `counts(t, nt)` gives the `Counts` the menu reads. A suit's
  declarer is the fixed one for that trump; notrump's the hand with more HCP, then me. Nothing in
  the rules calls it yet: it is the input of `we.place` and of the extension of `we.worth_ask`
  to any ask whose answers the engine can compute (docs/kk-relay-finish.md 3.2 and section 8),
  which score each answer's group of layouts (`split_by`, then `counts_where(..).lays()`, the
  menu's `Lay`s) over every strain. Nothing in the layouts assumes the ask is a relay: they are
  partner's hand and the defenders' under what is known, so a keycard ask, minorwood or a relay
  split them alike (docs/kk-relay-finish.md section 9).
- The seed of a count whose ranges carry an honour set includes the set; one without keeps its
  earlier seed.

### 15.2 Checks

Identity with `tuning.slam.odds = table` (the default): `compare` over all scenarios, the build
before and after, no auction differs (the numbers are in the pull request). Sampler against full
enumeration (`exact_sampler_is_uniform_over_the_legal_hands`): every hand with 8-2-2-1 lengths from
the cards left by a given hand, filtered by `admits` (honour set, keycards, controls, HCP), 2.1
million hands: the legal count agrees exactly and 200,000 draws put every honour holding at its
share within 5 sigma. Edge cases: no legal hand (empty sampler, no layouts, no count) and one legal
hand (every honour placed, no free spot). Deterministic by position: the same key, the same layouts.
The strains of `AllCounts` equal a count of that suit alone on the same layouts, and a shown king
raises the mean trick count.

### 15.3 Time

Release, native, 200 layouts, partner exact with honours shown, my hand a spade fit with diamonds at
seven and notrump (three strains): sampling 0.2 ms, every strain counted about 90 ms (cold; the
suit solver's memo then warms). `all_strains_timing` (ignored test) reruns it.

### 15.4 Browser and layout-count measurements (2026-12-18)

Twelve real relay positions (after the shape: the control ask, and later asks after the count) from
the SCS_1C boards, the KK card, trump the asker's longest suit, `counter_all` counted cold per
position (the suit solver's memo warms across positions in a session; the first figure is the
first position, memo cold). Counter only (the auction's reading excluded), mean and worst over the
twelve:

| Layouts | Native release | WASM release, node |
|---|---|---|
| 50 | 24 ms, worst 36 (first 26) | 37 ms, worst 56 (first 43) |
| 100 | 40 ms, worst 63 (first 47) | 62 ms, worst 97 (first 75) |
| 200 | 75 ms, worst 109 (first 84) | 102 ms, worst 165 (first 136) |

WASM is about 1.4 times native, well under 0.5 s at 200 layouts. The counter never reads the
compiled suit table in the engine (`tricks::odds` keeps `use_table` off; only the CLI's
slam-bench turns it on), so the `suit-table` feature changes nothing here: 69 ms against 75 ms at
200 layouts native is noise. So the counter works in WASM as built; section 13's "native only"
wording is about the table, not the counter. Choice of contract against 2,000 layouts (undoubled
score against 3NT on the same layouts, five independent seeds a position, 60 draws): the best
contract differs from the 2,000-layout choice 12 times in 60 at 50 layouts (mean expected score
lost 0.11 IMP), 10 in 60 at 100 (0.08 IMP), 8 in 60 at 200 (0.04 IMP).

### 15.5 Strength and honours held jointly (2026-12-19)

A balanced 2D in KK Relay shows 9-11 HCP, or 15+ with four controls (Ch. 5 p. 139, Ch. 13
p. 190). As ranges that is 9 or more HCP and any controls, so after "three controls" partner was
still dealt 12 to 25 points in one layout of five, which no such 2D holds. Now his honour set
keeps only the holdings on which none of the conditions he has shown is false, and his HCP are
read back from it (docs/PRIMITIVES.md 8, `joint.rs`): 9-11 after three controls, 9-11 or 15+
(nothing between) after four.

The samplers ask the same conditions of the hand they deal (`HandRanges::shown`): with exact
lengths of the holdings at once (`joint::Shown::holdings`), with open lengths of each complete
hand (`Shown::admits`), so "either 5+ spades and 12 points, or at most five points" is never
dealt as four spades and ten points. When no hand meets them all (an auction that contradicts
itself) the ranges stand alone, as before. What he has shown does not enter the seed. With open
lengths only `tuning.slam.odds = counter` reads this; the default slam odds come from the table.

Measured against v0.31.2, double dummy:

| Run | Boards | Changed | Result |
|---|---|---|---|
| KK card, 1C deals, IMPs | 4,000 | 695 | +180 IMPs (halves +49 / +131; 95% interval ±324) |
| KK card, 1C deals, matchpoints | 4,000 | 760 | 202 better, 180 worse |
| KK card, responder deals | 4,000 | 155 | +47 IMPs (±140) |
| KK card, two-way 2D hands, IMPs | 6,000 | 1,362 | -62 IMPs (-34 / -28; ±451) |
| KK card, two-way 2D hands, matchpoints | 6,000 | 1,387 | 345 better, 338 worse |
| Scenarios, KK off | 17,205 | 25 | contract errors +40.7 IMPs (halves +8.7 / +32.0) |
| Scenarios, KK off, slam odds from the counter | 17,205 | 38 | contract errors +8.6 IMPs (halves -4.3 / +13.0, they differ) |

So it is a correction of what is known, not a gain that can be measured. Most of the changed KK
boards are only other layouts in a sample of the same size (the honour set is in the seed): the
same engine with another seed changes 680 to 1,200 boards of these sets and moves their totals by
50 to 285 IMPs. In the two-way auctions there are fewer slams bid, failing (421 to 378 at IMPs, 398 to
374 at matchpoints) and making (1,086 to 1,034, 991 to 939) alike, and fewer odd contracts (4NT, 5NT,
five of a major: 161 to 115, 266 to 172). What limits the placement is the counter: over the same auctions it gave its suit
slams 77% and they made 68%, its notrump slams 79% and they made 84% (section 16 looks into it).

A partner who does not play our methods can contradict them, and a tighter reading is then wrong
more often. Over 83,026 calls of BBA's auctions (KK off) 1,210 are read with other HCP, on average
12 points wide where it was 18; the true hand is outside the range on 5,164 calls where it was
5,062. The largest group of new ones is 1M - 1NT - 2m - 3M: our 1NT denies the three-card raise that 3M
shows.

Time a call in the browser (WASM in node, the same positions, other work running): KK positions
247 ms before and 269 after (95th percentile 545 and 577), ordinary ones 100 and 106; a first call
in a fresh engine 966 ms and 1,004 for KK, 780 and 789 for ordinary.

## 16. Suit slams: the count was too high (2026-12-20)

The contracts `we.place` chose were priced too high in suits: grands it gave 85% made 73%, small
slams it gave 77% made 73%. Notrump was not.

**Method.** At the last decision of every KK auction the counter's 200 layouts were kept. For 24 of
them and for the actual deal every strain was solved double dummy. That splits the gap between what
was said and what was made into two parts:

- *count*: the counter against double dummy on the same layouts, nothing inferred;
- *layouts*: double dummy on the sampled layouts against double dummy on the deal, so the partner
  (and defenders) we sample against the real ones.

The same figures over every candidate contract, not only the chosen ones, show the winner's curse:
choosing the highest of several estimates picks out the ones that are too high.

### 16.1 The cause

It is the count. In percentage points, 8,000 fresh deals at IMPs, the old count, 95% intervals:

| Chosen | n | Said | Made | Gap | Count | Layouts |
|---|---|---|---|---|---|---|
| Suit small slams | 1,629 | 77.3 | 72.9 | +4.5 ±2.1 | **+5.5 ±0.8** | -1.0 ±2.0 |
| Suit grands | 472 | 85.5 | 72.9 | +12.6 ±3.8 | **+12.8 ±2.0** | -0.2 ±3.5 |
| Notrump small slams | 550 | 75.4 | 74.2 | +1.2 ±3.4 | +1.6 ±1.3 | -0.4 ±3.1 |

1. **Partner's sampled hands** are not the cause: no share that can be measured. (Split by a trump
   honour the pair misses the layouts column is not zero: the split itself looks at partner's real hand.)
2. **The winner's curse** makes a small error large. Over all candidate small slams in a suit the count is
   only 1.9 points high, over the chosen ones 5.5. It has no effect of its own: without errors in the count there is
   nothing to select on (layouts stay at zero for chosen contracts too).
3. **Diamonds** are not special: the count error is 6.4, 6.9, 4.4 and 4.9 points in clubs, diamonds,
   hearts and spades. Their larger gap (9.2 ±4.9) is the size of the sample.

### 16.2 The fix: six rules of play

The old plan took any loser away with any discard, let the defence cash winners it could not reach, and
knew one way only to set up a suit. No fitted numbers; `declarer-no...` switches each off (`rbb tricks plan-batch`).

| Switch | Rule |
|---|---|
| `nobyround` | A discard takes the master hand's *last* card of a suit. A loser in an early round stays until every later card of the suit has gone: AJ6 opposite Q85 with the king wrong is one loser and takes two discards. |
| `nolate` | When the defence's only trumps left are its winners, the long suit is run before the trump trick is conceded; its ruff is that trick. |
| `nowest` | East's quick tricks count at the opening only when West can put him in. |
| `nostop` | A later winner is cashed only when the leads the defence has had in the suit have used up our stoppers. |
| `nosingle` | West's singleton, led, is a ruff when East wins the first round or gets in later. |
| `noout` | The other hand's long suit is ruffed good in the master hand, with trumps to spare after drawing and an entry after each ruff: AK432 opposite a singleton. |

On 411,925 suit layouts of the development deals, counter against double dummy:

| | Exact | Mean absolute error | 12 or more: over / under | 13: said / true | 13: over / under |
|---|---|---|---|---|---|
| Old | 65.5% | 0.381 | 5.8 / 4.4 | 13.3 / 11.3 | 2.9 / 0.9 |
| New | 73.4% | 0.290 | 3.9 / 2.8 | 11.4 / 11.3 | 1.0 / 0.9 |
| New, 8-card fits | 78.2% | 0.233 | 3.9 / 3.2 | 13.5 / 13.4 | 1.2 / 1.1 |
| New, 9-card fits | 86.3% | 0.144 | 2.0 / 3.2 | 18.6 / 19.1 | 0.7 / 1.2 |
| New, 10 or more | 90.9% | 0.093 | 0.9 / 2.7 | 21.9 / 22.6 | 0.3 / 1.1 |

The notrump plan is not touched.

### 16.3 Calibration before and after

The same 8,000 fresh deals bid again (IMPs). Said and made in percent, gap in points. The first five rules were
confirmed on these deals; the sixth was added afterwards, for pack cases it explained, and the deals run again.

| Chosen | Before: n, said, made | Gap | After: n, said, made | Gap |
|---|---|---|---|---|
| Suit small slams | 1,629: 77.3, 72.9 | +4.5 ±2.1 | 1,719: 78.3, 75.3 | +3.0 ±2.0 |
| 8 cards | 730: 73.1, 67.5 | +5.6 ±3.3 | 796: 74.3, 69.1 | +5.2 ±3.1 |
| 9 cards | 629: 79.7, 76.9 | +2.8 ±3.2 | 643: 80.9, 80.4 | +0.5 ±3.0 |
| 10 cards | 213: 83.3, 80.3 | +3.0 ±5.2 | 219: 83.8, 83.6 | +0.3 ±4.5 |
| 4-4 | 267: 71.6, 66.7 | +4.9 ±5.6 | 283: 73.4, 70.0 | +3.5 ±5.2 |
| 5-3 | 342: 74.1, 69.9 | +4.2 ±4.6 | 370: 74.8, 71.4 | +3.5 ±4.4 |
| 6-2 | 104: 73.8, 62.5 | +11.3 ±9.3 | 125: 74.5, 61.6 | +12.9 ±8.3 |
| Trumps missing the ace | 79: 77.1, 72.2 | +4.9 ±9.3 | 81: 75.5, 70.4 | +5.2 ±9.3 |
| missing the king | 149: 74.7, 73.2 | +1.6 ±6.9 | 153: 75.2, 76.5 | -1.3 ±6.4 |
| missing the queen | 355: 77.2, 67.6 | +9.6 ±4.6 | 365: 78.0, 69.3 | +8.7 ±4.5 |
| Suit grands | 472: 85.5, 72.9 | +12.6 ±3.8 | 391: 86.3, 81.1 | +5.3 ±3.6 |
| 8 cards | 239: 81.2, 65.7 | +15.5 ±5.8 | 195: 81.8, 73.3 | +8.5 ±6.0 |
| 9 cards | 163: 89.3, 78.5 | +10.8 ±6.0 | 135: 90.0, 87.4 | +2.6 ±5.2 |
| 10 cards | 59: 91.8, 84.7 | +7.1 ±8.9 | 52: 92.8, 94.2 | -1.4 ±5.7 |
| Notrump small slams | 550: 75.4, 74.2 | +1.2 ±3.4 | 495: 76.7, 75.6 | +1.1 ±3.4 |
| Notrump grands | 78: 80.7, 87.2 | -6.4 ±6.6 | 77: 80.6, 88.3 | -7.7 ±6.6 |
| 3NT | 1,054: 85.7, 92.5 | -6.8 ±1.5 | 974: 85.7, 92.9 | -7.2 ±1.6 |
| Four of a major | 1,771: 88.3, 85.3 | +3.0 ±1.5 | 1,896: 88.8, 85.8 | +3.0 ±1.4 |

At matchpoints (4,000 of the deals) suit grands go from +13.6 ±6.0 to +6.9 ±5.7; small slams do not move (+6.2 ±3.8,
+6.6 ±3.8).

Over all candidates the new count is level: suit grands said 11.0 made 10.4 (12.7 before), small slams said 37.4
made 35.2 (37.9 before), seven-card fits the worst (+3.1).

**What is left.** Small slams on eight-card fits. Over all candidates the count is 1.3 points high there and over the
chosen ones 6.5: the winner's curse on the layouts still miscounted (an endplay, transport, a ruffing finesse).
A fitted correction would remove it: in eight-card fits, count a layout said to make as 91%
and one said to fail as 6% (the shares on the development layouts), and 74% becomes 69%, what was made. Not done:
the counter is rules of play and no fit, and its effect on the bidding is not measured.

### 16.4 Measured

Standard-Modern-Precision-KK against 21GF-DEFAULT, old count against new, double dummy, the SE of the total in
brackets:

| 8,000 fresh deals | Changed | IMPs | Halves | Boards better/worse | Slams made/failed, changed boards |
|---|---|---|---|---|---|
| IMPs | 1,596 | **+1,046** (300) | +511/+535 | 483/465 | 533/319 to 582/223 |
| Matchpoints | 1,540 | +604 (304) | +403/+201 | **521/434** | 420/270 to 457/208 |

Suit sevens at IMPs: 356 made and 129 down, to 329 and 75.

The slam-odds benchmark (12.6; 16,935 pairs, truth from 100 layouts each; none of it used here), regret in IMPs a board not vulnerable: T.L6.dd 0.477
to **0.241**, T.L4.dd 0.518 to **0.336** (today's table, A1.L4: 0.778). In suits, primary strain, L4: chance of
thirteen tricks true 10.8%, said 12.7 and now 11.3; of twelve, true 39.2, said 40.4 both times; mean squared error of the
first 0.0158 to 0.0092, of the second 0.0398 to 0.0294.

**KK off.** The counter is read only by relay terms and under `slam.odds = counter`. 21GF-DEFAULT, 21GF-GIB and
Standard-Modern-Precision on 3,000 boards each: every call and meaning the same. With `slam.odds = counter`, 50 boards of
every scenario (the first five rules): 15 boards change, contract errors +17 IMPs (halves +22 / -5, they
differ). No reading of partner changes: the terms are unknown to a reader.

**Time.** Native, 500 KK boards: 98 and 100 s before, 93 and 91 after. WASM in node, a KK decision: 264 ms mean before
and 275 after, 95th percentile 572 and 574, worst 935 and 959; ordinary cards 110 and 109.

**Pack cases.** Five of the 6,643 change, all KK Relay: cases that expect the old prices. Judged double dummy at
depth 1 on 400 of partner's hands that make all his calls, the new choice against the expected one:

| Case | Expected | Now | IMPs a board | Boards |
|---|---|---|---|---|
| kk-relay-asker:56 | 7H | 4D, asks | -0.82 ±0.78 | -0.11 ±0.06 |
| kk-relay-room:35 (matchpoints) | 4D, to 4H | 3NT | -2.12 ±0.49 | -0.21 ±0.06 |
| kk-relay-signoff:10 | 3NT | 3H, asks | -0.41 ±0.26 | -0.08 ±0.06 |
| kk-relay-signoff:13 | 4D, to 4S | 3S, asks | -0.23 ±0.15 | -0.04 ±0.02 |
| kk-relay-signoff:44 | 6H | 4NT, asks | +0.58 ±0.75 | +0.23 ±0.08 |

Four are losses, against a gain over all boards. The cases were kept because the old engine got them right, so
a change among them is more likely to lose. The grand of asker:56 makes 83%: the old count said 95%, the new one 79%, nearer, and
close enough to the price that an ask looks worth it. Room:35 is 3NT against 4H, level within 5 boards in a
hundred under either count and tied before; what is off there is notrump. Signoff:10 is a spade suit of 3-5
whose ten tricks (86%) the count still gives only 69% (57% before).

## 17. The counter against CardBot and double dummy (2026-12-21)

2,000 whole deals from the slam benchmark's cases (`slam-bench-runs/r1`; the pair is always N/S),
one strain each (the 8+ fit's suit, else notrump), the fixed declarer, contract 6 of the strain.
Stratified (strain class x fit 8/9/10+/none x combined-points band x the counter's own 11/12/13
band), so every rate below is of the sample, not of deals. The counter is `plan-batch`'s
`declarer` plan in dd mode on the deal; CardBot is BEN's CardBot 0.9.0.8 (arm64 image) in all four
seats, the auction `6X` by declarer as dealer then three passes, IMPs, nobody vulnerable.
Tools: `probes/tools/counter_cardbot_{sample,report}.py`, `cardbot_play.py`.

| | n | counter - DD | SD | CardBot - DD | SD | DD 12+ | counter 12+ | CardBot 12+ |
|---|---|---|---|---|---|---|---|---|
| all | 2000 | +0.04 | 0.56 | -0.08 | 0.76 | 45% | 52% | 47% |
| fit 8 | 563 | +0.14 | 0.59 | -0.21 | 0.79 | 39% | 52% | 39% |
| fit 9 | 593 | +0.02 | 0.46 | -0.09 | 0.71 | 47% | 52% | 50% |
| fit 10+ | 591 | -0.01 | 0.37 | -0.01 | 0.57 | 53% | 55% | 58% |
| notrump | 253 | +0.01 | 0.92 | +0.08 | 1.06 | 38% | 42% | 36% |

Played against DD, by the DD margin (DD tricks - 12), P(CardBot makes 12+): -1: 0.18, 0: 0.79,
+1: 0.97, <= -2: 0.07 (notrump at 0: 0.64). Even/odd halves agree within 0.05 in every cell.
Where the counter says 12 (a count of 12 to 12.5), CardBot makes 12 in 70% against DD's 77%; the
counter is highest against CardBot at fit 8 (+0.35 tricks). CardBot's own errors dominate the
largest counter-CardBot differences (a 6C with 13 tricks DD played for 9), so read the played
rates as a bound on a weak single-dummy player, not of experts. The arm64 and amd64 images
play identically on 91% of 140 deals (the rest differ by a card from some point on, trick
differences symmetric, mean -0.01); the arm64 image is deterministic against itself. The
runs are in `.rbb-cache/counter-cardbot/2026-12-21/` (not committed).

---

## 18. The slam odds as played, and the counter's optimism in eight-card fits (2026-12-21)

Two changes Rick approved on 2026-12-21, from section 17: a tuning value for the chance a slam
makes as played, and a look at why the counter said 12+ tricks too often in eight-card fits. Both
are in `tuning.slam.*` and the plan layer; PRIMITIVES.md 5.3 has the reference.

### 18.1 Part A: `tuning.slam.make` and `slam.make_rate.*`

Both odds sources estimate double-dummy (DD) tricks, and real declarers fall short of DD near the
line. The value is P(the contract makes as played | DD margin), the margin being DD tricks minus
the tricks needed:

| margin | -2 or worse | -1 | 0 | +1 | +2 or more |
|---|---|---|---|---|---|
| experts (common file, "default profile") | 0.05 | 0.21 | 0.84 | 0.97 | 1.0 |
| CardBot (`brill` profile) | 0.07 | 0.18 | 0.81 | 0.97 | 1.0 |

Sources, summary rates only: the experts' as-played results from an internal deal database
against bridge-solver double-dummy tricks (2026-12-21); CardBot's from `.rbb-cache/expert-vs-cardbot/2026-12-21`
(expert lead and defence until declarer diverges), the figures of section 17. The same shape serves
the grand (margin 0 is thirteen tricks). The Brill seats play `general.system = brill`, which picks
the `brill` profile (the Brill-GIB-BBO card carries no `metadata.tuning`), so the CardBot rates are
set there. Notrump has its own measured row (0.80 experts, 0.75 CardBot at margin 0) but the odds
are for a suit, so nothing reads it.

- **Keys.** `slam.make` (`dd` | `played`, default `dd`) and `slam.make_rate.m2`, `.m1`, `.m0`, `.p1`
  (percent), declared in the pack's `tuning/common.toml` (experts' values) and the `brill` profile.
  The switch is the identity: `dd` skips the transform and returns the odds as they were, so the
  A/B below runs this branch with `--ns-set tuning.slam.make=played` against the merge base's
  binary. Rates of (0, 0, 100, 100) under `played` give the same chances to rounding (a unit test).
- **Where.** One transform, `slam::MakeRates::apply`, at the two places the odds leave Layer 1:
  `Ctx::slam_odds` (`we.slam`, `we.grand`) and `worth_of`'s break-even branch (`we.worth_yes`,
  `_ask`, `_try`, and through `by_missing` the ask's expected value). `slam_layer1` still returns DD
  odds and layouts, which the menu (`slam.worth = menu`) and `we.place` read: they are DD under
  either setting. Both sources go through it, since the odds are the same type.
- **The table.** It stores P(11+), P(12+) and P(13) (`Odds::p11/p12/p13`), which is exactly the mass
  at the margins: for a small slam P(10 or less) = 1 - p11 (margin -2), P(11) = p11 - p12 (-1),
  P(12) = p12 - p13 (0), P(13) = p13 (+1), so the transform is
  `p12' = r2 (1 - p11) + r1 (p11 - p12) + r0 (p12 - p13) + r+ p13`. A grand reads the same rates
  one trick up: `p13' = r2 (1 - p12) + r1 (p12 - p13) + r0 p13`. The five-level chance `p11` is
  not measured and stays DD, floored at `p12'` (a six makes no more often than a five). Applied to
  the three keycard classes and to the odds at partner's top as well. No approximation is needed.
- **The counter.** Per sampled layout P(make) = rate[margin] instead of 0/1 is the same as the above
  applied to the layouts' trick histogram, which `Counts::odds` already forms (the histogram is
  summed first, then transformed: linear, so equal).

### 18.2 Part B: why the plan overcounts eight-card fits

What the 2,000 layouts say (`probes/tools/counter_cardbot_sample.py`'s sample, `rbb tricks
plan-batch`, plan against DD on the same deal; fit 8, 563 layouts, bias +0.144 trick, 71% exact):

- The error is in the **ruff plans**. By the plan's own ruff count (suit contracts, eight-card fits):
  no ruff 383 layouts, bias +0.02, 11% over and 11% under; one ruff 116, +0.27, 33% over and 8% under;
  two 46, +0.46, 50% over, 4% under; three or more 18, +0.47, 41% over. Discards show the same
  (none: -0.20; two: +0.31). Nine-card fits (one ruff: 6% over, bias -0.03) and ten-card fits
  (one ruff: 1% over) do not: with 5 defender trumps and 8 of ours, a ruff costs trump control the
  plan does not charge.
- The dummy reversal is high where it wins (37 layouts at +0.54), as 12.7 said.
- Ablations: `declarer-nostop` lowers the fit-8 bias to +0.04 but loses exact matches (stoppers are
  right in 30 of 54 changed layouts, wrong in 23), so it is a refinement and not a switch.
  Counting every ruffed suit as a defence lead, or one more lead in `stoppers`, lowered the 8-fit bias
  to +0.08 and made the 9 and 10+ fits low (-0.03, -0.05): rejected.
- Three principled additions went in (each a switch: `declarer-noforced`, `-noslowleads`,
  `-nodiscent`):
  1. **Forced ruffs.** When the other hand has cards in a suit the master hand cannot follow, and the
     defence wins those rounds, the master discards its losers on them (free: those losers are
     lost anyway) and ruffs the rest with its lowest trumps, which then no longer draw the defence's
     (`SideSuit::forced`, `suit_count`). A void master facing a long dummy suit led by the
     defence, with 3-2 trumps against it, loses control.
  2. **Slow ruffs hand over the lead.** A round lost so that a ruff can follow gives the defence a
     lead, one more entry for the stoppers' count (`slow_leads`).
  3. **Discards need an entry.** The other hand's long suit is cashed for discards only with a way
     into it (an outside card above the defenders', or a ruff), as the notrump count already did
     (`discard_entries`). Neutral on the calibration (it rarely binds).

Calibration, the 2,000 layouts (counter - DD, and 12+ rates; base = main's plan, new = this branch):

| stratum | n | bias base | bias new | exact base | exact new | DD 12+ | 12+ base | 12+ new |
|---|---|---|---|---|---|---|---|---|
| all | 2000 | +0.042 | +0.027 | 0.78 | 0.78 | 45% | 52% | 51% |
| fit 8 | 563 | +0.144 | +0.123 | 0.71 | 0.71 | 39% | 52% | 51% |
| fit 9 | 593 | +0.015 | -0.003 | 0.81 | 0.81 | 47% | 52% | 51% |
| fit 10+ | 591 | -0.014 | -0.025 | 0.87 | 0.88 | 53% | 55% | 54% |
| notrump | 253 | +0.008 | +0.008 | 0.64 | 0.64 | 38% | 42% | 42% |
| 25-27 points | 474 | +0.105 | +0.089 | 0.74 | 0.73 | 32% | 43% | 42% |
| 28-30 | 557 | +0.059 | +0.048 | 0.78 | 0.77 | 49% | 54% | 53% |
| 31+ | 630 | -0.013 | -0.021 | 0.87 | 0.87 | 66% | 67% | 66% |

Halves (even / odd) of the fit-8 bias: base +0.141 / +0.147, new +0.116 / +0.129. **Not fixed:** the
eight-card fit is still +0.12 trick and 12 points high on the 12+ rate; the three additions take
about a seventh of the bias off and cost nothing in the 9+ fits and 31+ points (their bias moves by
0.01 to 0.02 toward low and their exact share does not fall). The 12+ gap is mostly ruff plans whose
second-order costs (transport for the second ruff, the defence's trump leads when it wins a trick
before the ruff, uppercuts) the plan prices singly; each single layout needs its own double-dummy
line, and `rbb tricks plan` has no line to compare against. Next: a plan for ruff lines that plays
the defence's best trump leads as a search over the three or four leads, not as a count.

Slam benchmark (r1, dd, the benchmark's capped weights, regret in IMPs a board, imp_nv; the counter
at L6 (partner's hand known) and L4 (partner sampled), `slam-bench score --counter dd
--counter-levels L6,L4 --counter-plan declarer[-noforced-...]`):

| arm | base (main's plan) | new | even half base / new | odd half base / new |
|---|---|---|---|---|
| T.L6.dd | 0.241 | 0.233 | 0.199 / 0.190 | 0.222 / 0.217 |
| T.L4.dd | 0.339 | 0.332 | 0.285 / 0.279 | 0.278 / 0.271 |
| T.L6.dd.X (strain choice) | 0.452 | 0.442 | | |

(The halves are the case number's parity under the weights `w_cell x min(1/P11, 10)`, whose
headline differs from the scorer's own in the third decimal; the direction is the same in the
unweighted and `w_sel` weightings, all in both halves.)

### 18.3 Part C: the real-auction A/B

2,000 slam-zone deals a selection (27 to 36 HCP between North and South, from `rbb select`, the
three seeded samples of 13.3, A, B and C, 21GF-DEFAULT, NS play the variant and EW the base), the
base the exact merge base (b2a6d04, built apart), the pack of this branch. The verdict is North-South's contract
errors, p-weighted (`errors_diff.py`, p model `default`), with halves; distance from par is the
IMPs between the table's score and par on the boards that changed; MP is the paired boards won
against lost on double-dummy scores. Arm 1: Part A alone, table odds (variant `--ns-set
tuning.slam.make=played`). Arm 2: A and B, counter odds. Arm 3: B alone, counter odds.

| selection | arm | boards changed | verdict (IMPs, + better) | halves | distance from par (closer by) | NS IMPs / MP (won-lost-tied) | slams bid-made base / variant |
|---|---|---|---|---|---|---|---|
| C (2,000) | 1 | 5 | -13 | -12 / -1 agree | -13 | -15 / 2-3-0 | 382-290 / 386-292 |
| C | 2 | 6 | -11 | -11 / 0 | -11 | -11 / 1-2-3 | 396-302 / 395-301 |
| C | 3 | 2 | +2 | +2 / 0 | +2 | +2 / 1-1-0 | 396-302 / 394-301 |
| A | 1 | 7 | +35 | +24 / +11 agree | +33 | +37 / 3-0-4 | 349-262 / 352-265 |
| A | 2 | 3 | +9 | +9 / 0 | +9 | +11 / 2-1-0 | 365-275 / 364-275 |
| A | 3 | 3 | +13 | +13 / 0 | +13 | +13 / 2-1-0 | 365-275 / 362-274 |
| B | 1 | 6 | -27 | -10 / -17 agree | -24 | -17 / 2-3-1 | 389-308 / 393-309 |
| B | 2 | 1 | -13 | 0 / -13 | -13 | -13 / 0-1-0 | 397-313 / 396-312 |
| B | 3 | 2 | -13 | 0 / -13 | -13 | -13 / 0-1-1 | 397-313 / 396-312 |
| **pooled (6,000)** | 1 | 18 | -5 | +2 / -7 differ | -4 | +5 / 7-6-5 | 1120-860 / 1131-866 |
| **pooled** | 2 | 10 | -15 | -2 / -13 agree | -15 | -13 / 3-4-3 | 1158-890 / 1155-888 |
| **pooled** | 3 | 7 | +2 | +15 / -13 differ | +2 | +2 / 3-3-1 | 1158-890 / 1152-887 |

Grands bid-made: 44-38 in both arms of every pairing. Every verdict is neutral by `self_ab.py`'s
rule except selection A's arm 1 (gains, z +2.3), which selection B's arm 1 (leans loss, z -1.7)
undoes: with 5 to 18 boards changed in 6,000, nothing here can be read as a gain or a loss. The
likely reason, not measured separately: the experts' rates put the chance at 0.84 where DD is sure of
twelve and at 0.21 where it is one short, which moves `we.slam` a little near the break-even (a half)
and most at its ends, away from the rules' gates; the plan change moves a count by one trick on
roughly one layout in seven, which averages out over 200 layouts. No captain-survey sequence
was targeted; the selections are the earlier ones (13.3).

**Pack tests** (`bid test`, pack worktree at origin/main plus the tuning keys, this branch's
binary): 6,668 of 6,669 pass; main's binary passes all. The one new failure is
`kk-relay-signoff.test:45` (`N KJ642.KT8.KJ4.AK`, `1C 1N 2C 2S 2N 3D 3N 4C`, expected 6NT, got 4D),
a case the test file itself calls narrow ("6NT 56% double dummy"); it flips with the forced-ruff
addition (`declarer-noforced` restores it) and with nothing else. Rust tests: `./dev-build.sh test
--workspace` all pass, with the new `slam::tests::make_rates_turn_margins_into_chances` and
`eval::term_tests::the_make_switch_is_identity_off_and_lowers_the_line`.

### 18.4 Follow-up (Rick, 2026-12-21): a ruff-line model, and where each odds source wins

**The ruff-line search that was asked for was not built; one principled correction was.**
What the ablations of the 180 eight-card layouts whose plan ruffs say (plan minus DD, one trick
= 1.0):

- The error rises with the plan's own count: plan 11 is +0.04, plan 12 +0.56, plan 13 +0.49,
  plan 10 or less negative. With a discard in the plan it is +0.39 (one) to +0.49 (two), without
  one -0.13. That is the shape of a best-of-many-lines maximum over estimates that each leave
  something out.
- The transport count does bind, but crudely. Dropping the side entries from `returns` takes the
  bias from +0.34 to +0.17 but changes 29 layouts, 12 to right and 17 to wrong; dropping the free
  "+1" 7 right and 8 wrong; both -0.20, 37 right and 51 wrong. (`declarer-noentries`, which
  makes the count unlimited, changes no layout, so the count rarely binds as it is.) The
  trump-lead pricing changes nothing on these 180 (`declarer-notl` changes no layout): with 3 or
  4 trumps in the ruffing hand a single defensive lead never exhausts them.
- Where the transport count is wrong is not a function of any plan field (`ret`, `L`, `fix`,
  `tl`, `disc`, trump split: no field separates the over-counted from the right layouts), so a
  count of entries cannot be tuned into a model. A model that searches needs the cross-suit
  position (which cards are on lead, which entries are spent) and not the per-suit counts
  `suit_count` works from; that is a different plan layer (a small cross-suit solver for the ruff
  suits and trumps), not an addition to this one. Not built.

What was found and built, `declarer-noruffcard` switch (`Knobs::ruff_card`): a ruff the
over-ruffer could beat was assumed made with the lowest trump and checked against his top, so a
high trump in the ruffing hand both made the ruff safe (the check) and kept its trick as a trump
winner (the count). Now the ruffs in rounds where the over-ruffer follows suit (`safe_all`) are
made low, the rest with the lowest trumps above his top, which then leave the trump suit's
winners. It is correct but rare: it changes 5 of the 2,000 layouts (3 toward double dummy, 2
away), so it is a small part of the table below, not the cure.

Calibration, the 2,000 layouts, plan before (main's) and after (this branch: forced ruffs, slow
leads, discard entries, ruff card), counter minus DD in tricks, then the counter's 12+ rate; the
ruffs are the plan's own count, so a layout moves between rows when the plan changes (even / odd
halves after the all-layouts bias):

| stratum | n | DD 12+ | bias before > after | even before > after | odd before > after | 12+ before > after |
|---|---|---|---|---|---|---|
| all | 2000 | 45% | +0.042 > +0.025 | +0.050 > +0.027 | +0.033 > +0.022 | 52% > 51% |
| fit 8 | 563 | 39% | +0.144 > +0.117 | +0.141 > +0.108 | +0.147 > +0.126 | 52% > 51% |
| fit 9 | 593 | 47% | +0.015 > -0.007 | +0.029 > -0.010 | +0.000 > -0.004 | 52% > 51% |
| fit 10+ | 591 | 53% | -0.014 > -0.025 | +0.010 > +0.000 | -0.037 > -0.051 | 55% > 54% |
| notrump | 253 | 38% | +0.008 > +0.008 | +0.000 > +0.000 | +0.016 > +0.016 | 42% > 42% |
| 25-27 points | 474 | 32% | +0.105 > +0.084 | +0.129 > +0.105 | +0.080 > +0.062 | 43% > 42% |
| 28-30 | 557 | 49% | +0.059 > +0.045 | +0.043 > +0.014 | +0.076 > +0.076 | 54% > 53% |
| 31+ | 630 | 66% | -0.013 > -0.021 | -0.022 > -0.031 | -0.003 > -0.010 | 67% > 66% |
| <25 | 339 | 20% | +0.027 > -0.009 | +0.089 > +0.045 | -0.027 > -0.055 | 34% > 31% |
| fit 8, plan with 0 ruffs | 379 | 39% | +0.042 > +0.021 | +0.000 > -0.027 | +0.082 > +0.066 | 45% > 43% |
| fit 8, 1 ruff | 120 | 40% | +0.233 > +0.267 | +0.316 > +0.357 | +0.159 > +0.183 | 62% > 65% |
| fit 8, 2+ ruffs | 64 | 38% | +0.578 > +0.429 | +0.600 > +0.455 | +0.552 > +0.400 | 75% > 71% |

**The target (eight-card bias near 0) is not met:** +0.144 to +0.117, the 12+ rate 52% to 51% against
39% DD. The 9-card and 10+ and 31+ strata did not worsen beyond 0.01 to 0.02 low (fit 10+ odd
half -0.037 to -0.051). Exact matches are unchanged (fit 8 0.71, all 0.78). The one-ruff row
rises because layouts the older plan counted as two ruffs are now one. Decision time: 2,000
layouts take 0.13 s in both plans (`plan-batch --no-dd`, one thread, 0.065 ms a layout), so no
change in the 30 to 50 ms a decision; `cargo check -p rbb-wasm --target wasm32-unknown-unknown`
passes. `kk-relay-signoff.test:45` still fails (the forced-ruff addition, not this one).

#### 18.4.1 Table against counter, by stratum

Two measurements, both against double dummy.

1. **The slam benchmark** (r1, 16,935 cases, 33,870 primary decisions, E/W silent, truth from 100
   shuffles each; weights cell x min(1/P11, 10)). Regret in IMPs a decision (imp_nv) of the
   table's menu-best at the same information (`A1.L4`: partner's band, exact shape, keycards and
   queen known; `A1.L5`: every honour placed) against the counter's (`T.L4.dd`: partner
   sampled; `T.L6.dd`: partner's hand known), the counter with main's plan and with this
   branch's (both halves: even / odd):

| stratum | table L4 | counter L4, main plan | counter L4, new | table L5 | counter L6, main | counter L6, new |
|---|---|---|---|---|---|---|
| all | 0.63 (0.64/0.63) | 0.28 (0.29/0.28) | 0.27 (0.28/0.27) | 0.63 | 0.21 (0.20/0.22) | 0.20 (0.19/0.21) |
| fit 8 | 0.50 | 0.32 | 0.31 | 0.50 | 0.26 | 0.24 |
| fit 9 | 0.88 | 0.33 | 0.32 | 0.88 | 0.22 | 0.21 |
| fit 10+ | 1.44 | 0.31 | 0.31 | 1.44 | 0.16 | 0.15 |
| no fit (notrump) | 0.37 | 0.14 | 0.14 | 0.37 | 0.12 | 0.12 |
| 25-27 points | 0.08 | 0.07 | 0.07 | 0.08 | 0.08 | 0.07 |
| 28-30 | 0.66 | 0.34 | 0.32 | 0.66 | 0.27 | 0.26 |
| 31+ | 1.46 | 0.52 | 0.52 | 1.46 | 0.32 | 0.32 |
| shortness | 0.80 | 0.35 | 0.34 | 0.80 | 0.27 | 0.26 |
| flat | 0.55 | 0.27 | 0.26 | 0.55 | 0.17 | 0.15 |

   The counter is lower in every stratum and in both halves (e.g. fit 8 L4: even 0.32/0.31,
   odd 0.33/0.31; 31+ L6: even 0.29, odd 0.35 and 0.34); the table's menu does not win anywhere,
   including the eight-card fit (0.50 against 0.31). A table level above L5 does not exist (no
   information the cell can read).

2. **Chances against the truth's chances** (the benchmark's primary decisions; the table is
   the pair cell at the cards' combined count, fit, shortness and queen, keycards unknown, read
   from `slam_table.rs`; the counter at L6, partner known). Bias of P(12+) and mean squared error
   (the Brier score against the truth's probability) of P(12+) and P(13), table | counter main
   plan | counter new plan:

| stratum | bias P(12+) | MSE P(12+) | bias P(13) | MSE P(13) |
|---|---|---|---|---|
| all | -0.011 / +0.014 / +0.007 | 0.087 / 0.021 / 0.020 | +0.008 / +0.003 / 0.000 | 0.042 / 0.006 / 0.006 |
| fit 8 | -0.016 / +0.037 / +0.024 | 0.069 / 0.026 / 0.024 | +0.006 / +0.013 / +0.006 | 0.029 / 0.008 / 0.007 |
| fit 9 | -0.017 / +0.010 / +0.003 | 0.088 / 0.020 / 0.019 | +0.004 / +0.002 / 0.000 | 0.044 / 0.005 / 0.005 |
| fit 10+ | +0.005 / -0.005 / -0.007 | 0.116 / 0.015 / 0.015 | +0.016 / -0.004 / -0.005 | 0.062 / 0.004 / 0.005 |
| notrump | n/a / -0.018 / -0.018 | n/a / 0.019 / 0.019 | n/a / -0.013 / -0.013 | n/a / 0.003 / 0.003 |
| 25-27 points | -0.048 / +0.028 / +0.021 | 0.054 / 0.020 / 0.018 | +0.001 / +0.001 / 0.000 | 0.006 / 0.001 / 0.001 |
| 28-30 | -0.025 / +0.019 / +0.010 | 0.085 / 0.025 / 0.023 | +0.005 / +0.005 / +0.003 | 0.016 / 0.005 / 0.005 |
| 31+ | +0.027 / +0.002 / -0.004 | 0.113 / 0.019 / 0.018 | +0.015 / +0.003 / -0.004 | 0.092 / 0.010 / 0.010 |
| shortness | -0.033 / +0.026 / +0.017 | 0.094 / 0.023 / 0.022 | +0.003 / +0.009 / +0.004 | 0.047 / 0.007 / 0.007 |
| flat | +0.049 / -0.006 / -0.012 | 0.067 / 0.016 / 0.015 | +0.020 / -0.006 / -0.007 | 0.030 / 0.002 / 0.003 |

   The table's P(12+) is the less biased (by 0.01 to 0.03) in a few strata (all, fit 10+, 31+ against
   the new plan) and the more biased in others (flat +0.049, 25-27 points -0.048), and the
   counter's mean square error is a quarter to a fifth of the table's in every stratum; the
   halves agree throughout (even and odd differ by 0.006 at most). The table's input is the cell and so it carries less information than the
   counter's at L6 (the layout); that gap is the whole point of the counter, and the regret
   rows at equal information (table L5 against counter L6) say the same.

3. **The 2,000 calibration layouts** (a stratified sample, its deals not the benchmark's E/W
   silent ones): the table's cell mean sits 0.12 below the double-dummy 12+ rate here (the
   cells' deals are Pavlicek's unconditioned ones, these are not), so its bias there is not a
   property of the table and no split is read from it; the counter's own 12+ rate, by stratum, is
   the section 18.2 table. The unit of that table, the layout's own double-dummy tricks, has no
   table equivalent.

**A hybrid is not built.** There is no stratum (fit length, points band, notrump, shortness) where
the table's regret or square error is lower, in either half, with either plan, so
`slam.odds = hybrid` has nothing to split on and is not added; "table for eight-card fits, counter
for nine and up" is the split the numbers argue against (fit 8 regret 0.50 against 0.31).
The ruff count is the one stratum of the plan that cannot be cut on the benchmark's rows (they
carry no plan); on the calibration layouts it is where the counter's bias is (plan with two or
more ruffs +0.19, fit 8 with two or more +0.43), and the table cannot answer there either (it
reads no ruffs).

#### 18.4.2 A/B, table against the counter on real auctions

Selections A, B and C (2,000 deals each), North-South play the variant, 21GF-DEFAULT, base the
exact merge base (b2a6d04), offsets `dd`; variant `--ns-set tuning.slam.odds=counter` on this
branch (new plan). The same score as 18.3 (contract errors p-weighted; distance from par on the
changed boards; MP boards won-lost-tied):

| selection | boards changed | verdict (IMPs) | halves | distance from par (closer by) | NS IMPs | MP | small slams bid-made base / variant |
|---|---|---|---|---|---|---|---|
| A | 39 | +83 | +40 / +43 | +72 | +131 | 21-9-9 | 349-262 / 362-274 |
| B | 26 | -2 | +3 / -5 | +6 | +5 | 10-10-6 | 389-308 / 396-312 |
| C | 40 | +105 | +37 / +68 | +113 | +110 | 19-10-11 | 382-290 / 394-301 |
| **pooled (6,000)** | 105 | **+186** (as doubled +178) | +80 / +106 | +191 | +246 | 50-29-26 | 1120-860 / 1152-887 |

Grands 44-38 in both. z +2.2, "gains" by `self_ab.py`'s rule, both halves positive; selection B
alone is neutral. The plan changes in this section move the counter by 2, 4 and 3 boards
against the previous plan on the three selections (pooled +2 IMPs, 9 boards, halves +15 and -13,
neutral): the gain is the counter against the table, not the plan.

Not run: `slam.make = played` on the counter arm (offsets stay `dd`, Rick), the Brill card, the
captain-survey sequences.

### 18.5 The make-rate offsets on top of counter odds (Rick, 2026-12-21)

Base `slam.odds = counter, slam.make = dd`, variant `slam.make = played`, the same binary (this
branch), North-South play the variant, scored as in 18.3 (contract errors p-weighted; halves
even / odd; distance from par on the changed boards; MP boards won-lost-tied). Rates: 5/21/84/97
on 21GF-DEFAULT, 7/18/81/97 (the `brill` profile, CardBot's) on Brill-GIB-BBO (both sides).

| set | deals | boards changed | verdict (IMPs) | halves | distance from par (closer by) | MP | small slams bid-made base / variant |
|---|---|---|---|---|---|---|---|
| 21GF-DEFAULT, A / B / C | 3 x 2,000 | 3 / 2 / 4 | -4 / 0 / -13 | | | | |
| 21GF-DEFAULT pooled | 6,000 | 9 | -17 (as doubled -17) | -17 / 0 | -17 | 1-2-6 | 1152-887 / 1155-888 |
| Brill-GIB-BBO, A / B / C | 3 x 2,000 | 2 / 3 / 7 | +11 / -12 / -31 | | | | |
| Brill-GIB-BBO pooled | 6,000 | 12 | -32 (as doubled -33) | -20 / -12 | -29 | 2-4-6 | 1155-882 / 1161-884 |
| captain-survey, IMP | 2,832 | 48 | +120 (as doubled +117) | +30 / +90 | +124 | 23-13-12 | 715-538 / 747-559 |
| captain-survey, MP | 2,832 | 50 | +105 (as doubled +102) | +37 / +68 | +109 | 21-14-15 | 713-537 / 741-555 |

Grands: 44-38 and 53-43 in the random-slam-zone sets (unchanged), 5-5 to 7-6 in the captain-survey
sets. **How often the offsets change a decision:** 9 and 12 boards in 6,000 (0.15% and 0.2%) in
the slam-zone selections; 48 and 50 in 2,832 (1.7%) in the captain-survey sets, whose boards
are chosen to reach the slam-asking sequences. Where it matters the offsets bid more small
slams (+32 and +28 in the captain-survey sets, 21 made of 32) and gain; on the random selections
too few boards change to read (verdicts neutral, Brill's -32 on 12 boards "leans loss" at z -1.3,
halves agree in sign, so the CardBot rates on Brill's card are not confirmed there).
