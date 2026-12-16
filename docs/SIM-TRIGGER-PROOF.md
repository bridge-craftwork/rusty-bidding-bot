# Proving the sim trigger

Status: **approved by Rick on 2026-12-15, in its cheaper version** (40 sim
deals a point, the N = 500 reference on a subsample; sections 1, 3, 8 and 10
are updated to it). The tool is `probes/tools/sim_trigger.py` (section 9).
The measurement itself has not been run: it waits for the grey logs and a
free gate in the daytime.

**Why this exists.** Rick approved the grey definition
(`rbb_engine::grey`; spec in bcc-worktrees/grey-spec/GREY-SPEC.md), adding:
"I am not certain it will prove sufficient to decide whether to run sims or
not. I think it will need to be proven."

**What it proposes.** A measurement that answers one question:

> At a decision point, does the decision grey `grey_q` predict how much
> running the simulator gains over the static choice?

If it does, the result also says how high a threshold should be. If it does
not, the note says what to conclude.

**Inputs.**

- The simulator: `crates/sim`, `rbb sim`, docs/SIM.md.
- The grey: `grey_q` for game (stop/try/bid), slam entry, grand and 3NT
  stoppers.
- The decision-point logging that is coming: `compare --grey`.
- JUDGMENT-TOOLS §2.3 (the trigger) and §8 Q2 (starting marks).

## 1. The measurement in one paragraph

**Sampling.** Take decision points from our own auctions, from the corpus
and from random deals. Stratify them by decision type and by `grey_q` bin.

**Per decision point,** run `rbb sim` once at N = 40 deals, with
`--per-deal`. Its first 20 deals are the sim as a live trigger would run it
(arm **A**). Deals 21–40 are an independent replica (**B**). On a stratified
subsample of 2,000 points, run it again at N = 500: the low-noise reference
(**R**). (The deals of one position come from one seeded stream, so the 40
are the first 40 of the 500; the tool checks this.)

**Scoring.** On the **actual deal**, score both A's choice and the static
choice. Use the sim's own referee: DD plus the real-play spread, with
p-weighted failing contracts. The **gain** is the IMP difference. It is 0
when A keeps the static choice.

**Analysis.** Gain by grey bin, the trigger curve, and the AUC of "A changes
the call and gains". Paired standard errors, clustered by board; even/odd
board halves.

## 2. Decision points

### 2.1 Where they come from

- **Logging.** `compare --grey` (the logging another agent is adding)
  writes one record per decision point. A decision point is a position where
  our side is to call and the call is classified as one of the four decision
  types. The record holds:
  - board id, seat, hand, auction, dealer, vul;
  - type, with strain, threshold or suit mask;
  - `grey_q`, `grey` (whole, shape, honours);
  - the engine's call and the contract our auction finally reached.
- **Sources, kept apart in every table:**
  - **corpus:** the Practice-Bidding-Scenarios boards, only scenarios
    played on a 21GF card, so the tables are not mixed;
  - **random:** the 100k `Random_Pavlicek_21GF` deals, 21GF-DEFAULT on
    both sides. Their PBN says MP; we score them at IMPs anyway (Q6).

### 2.2 Stratified sample

- **Cells.** A cell is (decision type × `grey_q` bin of 10 points). That is
  4 × 10 = 40 cells per source.
- **Selection.** In each cell, keep the first 250 records by a seeded hash
  of (source, board, seat, auction prefix). Keep at most one decision point
  per board per type. A cell with fewer records gives all it has.
- **Weights.** A sampled point weighs (cell's population) / (cell's
  sample). Every population figure uses these weights: the overall gain,
  the trigger curve and the AUC. "By bin" tables are unweighted within the
  bin.

### 2.3 Sample size

**The AUC.** The label is "A changes the call and the realised gain > 0".
Rough expectations:

- A changes the static choice on about 15–25% of decisions;
- about 55% of those changes gain on the actual deal;
- so positives are about 10%.

The Hanley–McNeil SE is about √(AUC(1−AUC)/n₊). At AUC ≈ 0.65, a 95% CI
of ±0.05 (SE 0.025) needs n₊ ≈ 360, which is about **3,600 decisions per
type**.

**Gain by bin.** With 250 per cell, and a per-decision IMP SD of about 2.5
(0 where unchanged, about 6 where changed), each bin's mean gain has an SE of
about 0.16 IMP. That is enough to see a slope of 0.5 IMP across the scale.

**Plan:**

- 4 types × 10 bins × 250 = 10,000 per source, so **20,000 decision
  points**, each at N = 40 (A and B). The R subsample is 2,000 of them,
  stratified (a cell contributes in proportion, at least 2 points where it
  has them), so R's tables are by bin, not by cell.
- That gives about 5,000 per type across both sources, over the
  3,600 target.
- **Grands are rare.** The grand cells will be thin. Report them by bin, and
  give an AUC only if n₊ ≥ 150.

## 3. Sim settings

| Setting | Value | Why |
|---|---|---|
| `--deals` | 40 on every point (A = deals 1–20, B = 21–40); 500 on the 2,000-point subsample (R = 1–500) | A is the live budget (docs/SIM.md: N = 20 picks the 500-deal choice 92–95% of the time); B costs 20 more deals and separates sim noise from trigger value; R is dear, so a subsample |
| `--referee` | `real` (DD + real-play spread, `.rbb-cache/declarer-dd/expert.json`) | as the sim plays; internal measurement only, the table is never shipped |
| `--p` | `band` (default) | the errors yardstick's band; `model` solves whole tables, 2–5× the cost |
| `-s` | IMP | the trigger is an IMP decision; MP is a later run |
| cards | 21GF-DEFAULT both sides (corpus: the scenario's 21GF card) | one card per table |
| `--their-explanations`, tolerance | off | self-play positions: our reading of our own engine, which fit about 80% |
| fallback | default | a position that comes back `empty` is recorded and excluded, and counted |
| batch | `rbb sim --batch`, one engine; `--threads 6` | under `cpu-gate.sh -c 6` |

**Candidates.** The sim has no rollouts, so it scores final contracts only:

| Type | Candidates |
|---|---|
| game | the part score our auction would stop in, and the game (3NT / 4M / 5m as the strain says) |
| slam entry | the game, 6x |
| grand | 6x, 7x |
| 3NT stoppers | 3NT, and the alternative game (4M on a 4-4 or 5-3 fit if there is one, else 5m) |

Static choice: the candidate equal to the contract **our own auction
reached** on that deal, added as a candidate if it is not one already. A
try or an ask resolves into a contract later in the auction, so this is the
only fair static we can score without rollouts. The question it answers:
"had we simmed here and placed the contract, how much better?" (Q2)

## 4. The referee and the truth

**Gain on the actual deal** (primary): for each decision,

    g = IMP(score(A's best on the actual deal) − score(static on the actual deal))

- Each score is the referee's: DD tricks from the deal's DD table (the
  `compare` cache), spread over the 200 quantiles, p-weighted when our
  undoubled contract fails.
- `probes/declarer-dd/ab_rescore.py` already scores exactly this way, and
  `rbb sim`'s per-deal scores match it.
- The actual deal is an honest draw from the real distribution, so the mean
  of g is unbiased. It is noisy, one deal per decision: that is the reason
  for the sample size.

**Expected gain under the model** (secondary): R's mean IMP difference
between A's choice and the static, at N = 500, on the 2,000-point
subsample only. It is low-noise but uses the sampler's picture, which may be
wrong. It is reported beside the primary, never in place of it.

**The opponents** do not bid on after a candidate. That is a known
limitation (docs/SIM.md, "Not yet"), and it is the same for every arm.

## 5. Statistics

- **Paired.** Each g is a difference on one deal, so the static's luck
  cancels.
- **Clustered by board.** Two seats or two types can share a board. SEs are
  a board-cluster bootstrap with 1,000 resamples.
- **Halves.** Split by even/odd board number, within each source. Every
  headline figure is printed for both halves; a verdict needs both halves
  to agree in sign and threshold (as self_ab does).
- **AUC.** Bootstrap the AUC CI over board clusters. Also report AUC with
  the label taken from R (expected gain > 0.1 IMP), on the subsample, with
population weights. The gap between the two
  AUCs shows how much of the result rides on deal luck.

**What is reported, per source and per type, and pooled:**

1. **Gain by `grey_q` bin:**
   - mean g with its CI;
   - the share of decisions where A changed the call;
   - the A/B agreement (how often the two independent 20-deal sims choose
     the same);
   - R's expected gain.
2. **The trigger curve.** For a threshold t from 0 to 100, plot the
   share of decisions simmed (grey_q ≥ t) against the share of the total
   positive gain captured (Σ max(g,0) and Σ g, both shown). Add the
   reference lines:
   - **sim always:** gain if every decision were simmed;
   - **sim never:** 0;
   - **oracle:** sim exactly where R says it gains.
3. **AUC of "A changes and gains"** for:
   - `grey_q`;
   - the whole-hand `grey`;
   - and the baselines of §6.

## 6. Confounds

**Sim noise vs true gain.** At N = 20 the sim's choice is itself noisy.
Where its expected gain is small, it switches on noise, and a switch on
noise loses a little on average (the static was already near-best).

- High-grey decisions are exactly where the candidates are close, so A
  changes the call more often there, and partly on noise.
- Three readings separate this:
  - **A/B agreement by bin:** low agreement means changes there are noise;
  - **R's expected gain by bin:** the true value of a sim that does not err;
  - **g split by whether A agrees with R.**
- If gain rises with grey under R but not under A, the trigger is right but
  N = 20 is too small at high grey. That result is about the budget, not the
  trigger.

**`grey_q` partly measures closeness, and it correlates with HCP.** For a
binary q, grey_q is the binary entropy of P(game), so it peaks at P = ½.
Any closeness measure will look predictive too. And wide ranges come with
early positions and middling strength.

- So `grey_q` must beat simple predictors, not just chance:
  - **closeness:** |E[combined count] − threshold| from the same knowledge;
  - **range width:** partner's HCP range width;
  - **my HCP;**
  - **whole grey.**
- Report each one's AUC and ΔAUC against grey_q, with a cluster-bootstrap
  CI.
- Also fit a logistic regression of the label on grey_q plus those
  covariates and type. Report grey_q's coefficient and its CI.
- Within strata of my HCP (≤ 11, 12–15, 16+), report the AUC separately.

**Sampler misfit.** Where the real hands do not meet the sim's conditions,
the sim answers a different question.

- Record whether the actual deal fits every hidden seat's conditions (the
  sim's `fit` check, as in docs/SIM.md).
- Report g by fit. Gain that holds only on fitting deals is a sampler
  problem, not a trigger problem.

**Selection.** Corpus scenarios reach unusual positions on purpose. The
random source is the population figure; the corpus is the stress test.

## 7. What would justify a threshold, and what would not

**Adopt a threshold t for a decision type** only when all of these hold:

1. **The sim helps at all.** Mean g over grey_q ≥ t is positive, with the
   95% CI above 0, in both halves and in the random source.
2. **The trigger earns its keep.** Simming grey_q ≥ t captures at least
   70% of "sim always"'s net gain while simming at most 40% of decisions.
   (Q4: these two numbers.)
3. **It predicts.** The AUC of grey_q has a CI lower bound above 0.60.
4. **It beats closeness.** ΔAUC against the closeness predictor is ≥ 0,
   with the CI not below −0.02.
   - If closeness is significantly better, adopt closeness (or the two
     combined) instead. The goal is a good trigger, not grey for its own
     sake (Q7).
5. **Stability.** The chosen t agrees within one bin across the halves.

**Results that would not justify a threshold:**

- **"Sim always" loses**, overall or in a type: the sim does not beat the
  rules there. That is a sim or sampler finding, and there is nothing to
  trigger.
- **The AUC CI includes 0.55**, or grey_q adds nothing over closeness or
  my HCP.
- **Gain at high grey under R but not A:** fix the budget (an adaptive
  second batch) before choosing t.
- **The halves disagree,** or the result holds in one source only.
- **The gain sits in one decision type:** adopt for that type only.

## 8. Cost (cpu-gate, `-c 6`, daytime)

Measured sim speeds (docs/SIM.md, N = 100, real referee, one thread):
slam 0.48 s, game 1.4 s, strain-type (two strains) 2.2 s. Mixed over the
four types, about 6.4 core-seconds a decision at N = 500, so about 1.3 at
N = 40.

| Step | Work | Core-hours |
|---|---|---|
| Decision-point logging (`compare --grey`, corpus + 100k random) | given by the logging PR | ~4 (not part of this run) |
| Sim, all 20,000 points at N = 40 (A and B) | 20,000 × ~0.5 core-s | ~3 |
| Sim, the 2,000-point subsample at N = 500 (R) | 2,000 × ~6.4 core-s | ~4 |
| Actual-deal scoring and fit (one deal a point, in the sim) | | < 0.5 |
| Analysis | Python, seconds | 0 |

**Total: about 7 core-hours, roughly 1 hour at `-c 6`**, run in the daytime
under cpu-gate (Rick, 2026-12-15).

**Measured (tiny sample, 2026-12-15, `-c 2`, real referee; sim core-seconds
a point, and a point's wall core-seconds with the engine reading the
auction, about 0.2 s a line):** N = 40: 0.25 / 0.46; N = 500: game 2.5 / 2.8,
slam 3.1 / 3.6, grand 3.2 / 3.7, stoppers 3.9 / 6.2 (two points); the actual
deal 0.03 / 0.07; the fit check 0.03 / 0.24. Projected for the full run:
20,000 × (0.46 + 0.07 + 0.24) + 2,000 × ~3.5 ≈ 22,400 core-s, **about
6.2 core-hours, about 1 hour at `-c 6`**. The fit line is mostly the engine's
reading, not the dealing; it can be dropped if time is short.

- Run `cpu-gate.sh -c 6 rbb sim --batch --threads 6` in resumable chunks,
  with a cache keyed by point, so a killed job loses only the chunk in
  flight and other jobs interleave.

## 9. The tool

`probes/tools/sim_trigger.py` (built 2026-12-15 on the logging PR's JSON,
`compare --grey --json`, docs/CONTRACT.md "Grey in the review"). Steps:

- `sample`: read the compare JSONs, take every call whose row carries a
  `q` (one decision point per type), stratify by type × `grey_q` bin, keep
  at most one point per board per type by a seeded hash, weight by
  population, mark the R subsample, write `points.jsonl`;
- `run`: chunked cpu-gate jobs of `rbb sim --batch --per-deal`, a cache
  keyed by point, at N = 40 (all points), N = 500 (subsample), and one line
  per point for the actual deal (the position with the other three hands
  predealt, so the sim's own referee scores it) and for the fit check;
- `report`: the tables of sections 5 and 6, halves, bootstrap, a markdown
  report;
- `--self-test` on a small synthetic fixture.

Its outputs go under `.rbb-cache/sim-trigger/<run>/` and are never committed
(the spread table is unlicensed). **No engine change:** `rbb sim --batch`
already takes everything needed. A decision point is "at call i": the
auction before it, the hand of call i's bidder, and `q_pre` from row i of
the log (his grey_q about partner from the knowledge after call i-1, the
decision he faces; `q` is after the call and is not read, and a log without
`q_pre` is refused). The whole-grey baseline is the `seat` view of partner. The candidates (section
3) come from the contract our auction reached; the alternative game of the
3NT-stoppers type is the major (else minor) named by our side in the
auction so far, and a point without one is dropped and counted.

## 10. Rick's rulings (2026-12-15)

1. **The truth label.** The realised gain on the actual deal is primary; the
   N = 500 expected gain is secondary, from the subsample.
2. **The static** is the contract our auction reached.
3. **The referee** is the expert spread table, for internal use only.
4. **The adoption marks** stay as proposed: at least 70% of "sim always"'s
   gain at no more than 40% simmed; AUC lower bound above 0.60; ΔAUC against
   closeness not worse than −0.02.
5. **Competitive and double decisions** stay out of this run.
6. **IMPs first,** MP later (the random set's PBN says MP; it is scored at
   IMPs now).
7. **If closeness or range width predicts as well, adopt the simpler
   signal.** The goal is a good trigger, not grey as such.
8. **Cost:** every one of the 20,000 points gets 40 sim deals (1–20 the live
   arm, 21–40 the replica), about 3 core-hours; the N = 500 reference runs
   only on a stratified 2,000-point subsample, about 4 core-hours; about 7
   in all, roughly 1 hour at `-c 6`, in the daytime under cpu-gate.
