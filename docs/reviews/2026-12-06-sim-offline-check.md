# Simulation offline check: late decisions (2026-12-06)

Measurement only: no rule or engine change. This is ROADMAP 5.6 Phase B
step 2 (the offline check on real decisions) and step 2d (deals against
quality) for the late decisions, the ones whose candidates are final
contracts and need no rollout. The tool is
`probes/tools/sim_offline_check.py`, which B2b (rollouts) and B2c
(triggers) can extend.

## Verdict

Measured on 1,033 simulated decisions, each scored on the actual deal at
double dummy against the call today's rule made. The yardstick is the
deciding side's errors: contract errors, p-weighted, for the bidding
types, and doubling errors for the double type. Results are weighted back
to the pool of 43,801 decision points.

| type | sim at N = 100, IMPs a decision (95%) | even / odd | where it gains | verdict |
|---|---|---|---|---|
| **competitive** | **+0.86 (+0.36 .. +1.36)** | +0.72 / +0.98 | today's rule passes with a known 8-card fit: the simulation competes in 52% of them, +0.97 | **helps; mark first** |
| **game** | **+0.62 (+0.10 .. +1.14)** | +0.50 / +0.75 | today's rule stops in a part score: the simulation bids game in 33% of them, +1.20 | **helps** |
| double (their 3NT or higher) | +0.47 (−0.01 .. +0.96) | +0.44 / +0.50 | spread out; s8 +0.12, random +0.70 | probably helps; not proven |
| strain (3NT or 4M with an 8-card major fit) | +0.05 (−0.01 .. +0.12) | +0.02 / +0.09 | only where today's rule bids 3NT: 4M in 93% of those, **+1.67 (+0.55 .. +2.79)**, but that is 2% of strain spots | a rule fix, not live simulation |
| slam (stop or six) | +0.09 (−0.51 .. +0.69) | +0.39 / −0.16 | none | doesn't help with today's conditions |

All figures are IMPs a decision. The 2d curve says **N = 20 is enough
for every type**: it picks what a 500-deal run picks 92-95% of the time,
and loses 0.04-0.11 IMPs a decision when it doesn't. At N = 50 that's
95-97% and at most 0.05 IMPs. N = 50 and 100 add no measurable gain over
N = 20 on the actual deals.

**Cost.** With the dealer3 build used here, it takes about 10 ms to solve
one strain of a deal, on one thread of a loaded machine. Generating the
deals is negligible, even at 0.04% acceptance. N = 20 then costs about
210 ms a decision with one strain to solve and 420 ms with two, on one
thread. Spread over 8 threads, that's 26-53 ms, inside the 100 ms online
budget. So every late-decision type fits the budget **at N = 20 on 8
threads**, and the one-strain types (game, double, slam) fit it at
N ≈ 40-50. On one thread, nothing fits at N = 20. TOOLS 4's 4 ms a
contract would halve all of this.

The range-based estimate (combined points, the fit, a law-of-total-tricks
rule, a defensive trick count) **gains nothing in any type**. For slam it
loses 0.70 (−1.37 .. −0.04). As TOOLS 4 says, it stays only as the
textbook fallback.

**The upper bound, and what holds it down.** With hindsight (the better
candidate on the actual deal, "oracle"), each type is worth +1.4 to +2.3
IMPs a decision (strain +0.34). The simulation recovers about 60% of that
for competitive decisions and about 35% for game decisions. Its main limit
is the conditions: **for competitive and double decisions, the actual
hidden hands meet our dealer3 conditions in only 65% of positions**
(88-94% for the other types). That is TOOLS 4's limit 1 (the samples are
only as good as our ranges), and it matters most exactly where the gain
is.

## What it means for B2c (triggers) and B3 (decision points in the engine)

1. **Mark the competitive pass first.** The spot: their part score (up
   to the 4-level) stands, we pass, and our side has a known 8-card fit.
   It gains the most a decision and is frequent (0.20 a table in the s8
   match, 0.33 a board in self-play). The gain is all in positions where
   the 500-deal reference is clear: margin of 3 IMPs or more, +2.27
   (+1.25 .. +3.28), with 57% of those calls changed. Where the margin is
   under 3 IMPs, changing the call gains nothing (−0.15, −0.12). So for
   B2c, simulate, but **change the call only when the simulated margin is
   about 2-3 IMPs or more**. Most of the changes compete one level
   higher. That fits what the BEN record says: Rusty passes where BEN
   acts.
2. **Then the game decision after an invitation or a raise**, where
   today's rule stops in a part score (+1.20 when the rule stopped, +0.15
   when it bid game). The trigger is our part score at the 2- or 3-level
   with combined points of 21-28 by the range estimate. That window was
   the collection filter, so whether to widen it is untested. Margins of
   1-3 IMPs carry the gain (+0.99); clear margins (3 or more) carry
   less (+0.37).
3. **3NT with a known 8-card major fit is a rule question, not a
   simulation one.** It's rare (134 of 5,990 strain spots), and 4M wins
   by a wide margin when it happens. Look at the rules that bid 3NT
   there (Phase A); a live trigger isn't worth it.
4. **Penalty doubles of their game or higher: not proven here.** The
   +0.47 has an interval touching zero. The two sources disagree (s8
   +0.12, random +0.70), and BEN in the same spots does no better than
   today's rule. Rick chose doubles as the first family end to end (5.6
   step 4). This check doesn't contradict that, but it doesn't support
   it over competitive and game decisions either. Two things before
   trusting it: the readings (a third of positions exclude the real
   hands), and the opponents' escape. Doubles they ran from are not in
   the sample, because their run makes the double non-final.
5. **Slam: simulation with today's conditions doesn't beat the rules.**
   The conditions carry no controls or keycards for most hands (the
   `shown` terms translate, but few calls show them), and a slam decision
   turns on them. Leave slam to the controls work and to rollouts (B2b).
6. **Online, if it goes live:** N = 20, solving in parallel over 8
   threads, with adaptive stopping. Stop at N = 20 when the margin is
   large; go on to N = 50 when it's under about 1 IMP. A wrong choice
   under 1 IMP costs little by definition. The seed comes from the
   position, as TOOLS 4 says. N = 20 is enough by the curve; the time
   budget, not quality, is what sets N.

## Where the data is thin

- **Sample sizes.** 90 decisions per type from each source, plus 40 from
  each source for the rare strata (strain where the rule bid 3NT; double
  where the rule doubled). That's 170-260 per type. Intervals are about
  ±0.5 IMPs a decision. The double and slam results can't be told from
  zero. A full run of all 43,801 decision points at 700 deals would need
  about 130 core-hours. At 120 deals (N = 100 plus a small reference) it
  would need about 22.
- **BEN agreement** rests on 24-42 decisions per type where BEN reached
  the same auction with the same seat to call and chose a candidate (40
  for doubles). In the game spots, the simulation at N = 100 agrees with
  BEN 100% of the time (26 positions), against 85% for today's rule. In
  competitive spots it's 71% against 67%. In double, strain and slam
  spots, today's rule already agrees with BEN 84-100%, and the
  simulation agrees no more often.
- **Thin samples.** In 47 of 176 competitive and 106 of 240 double
  decisions, the sampler found fewer than 500 deals within its 1.5
  million generated. Those are left out of the 2d curve. In 13 and 43 of
  them (competitive and double), the `shown` conditions dealt fewer than
  100 deals and the seat set was rerun on the ranges alone.
- **Near-final contracts.** The candidates are taken as final. After our
  competitive bid the opponents may bid again, and after our game bid
  they may double. Neither is modelled. The rule's own choice is scored
  the same way, so the comparison is fair, but it probably flatters
  competing a little.
- **The game window** (combined 21-28) and the **slam window** (29-36)
  come from the range estimate. Spots outside them weren't examined.
- **Double dummy** flatters declarer (TOOLS 4, limit 3). Nothing is
  corrected here.
- **The rules differ by source.** The s8 decisions use the s8 match rules
  (pack `open4-bba8707`, 21GF-GIB, with BEN's explanations as heard
  meanings). The random decisions use the rules compiled into rbb 0.20.0
  as of 2026-12-05 13:13 (NS 21GF-DEFAULT, EW 21GF-GIB). The two
  sources agree in sign for competitive and game decisions, and differ
  for double and slam decisions.

## Method

**Decision points** (`collect`). A decision point is a call by Rusty
after which nobody bids again (only passes and doubles follow), so every
candidate is a final contract. Two sources:

- the s8 BEN match: 10,000 boards, so 20,000 Rusty tables;
- 25,000 of the 100k Random_Pavlicek_21GF deals, bid by
  `rbb bid-pbn --json`, with each deal's double-dummy table from its
  PBN's `OptimumResultTable`.

Each position gets one `rbb call --batch --knowledge` query, which gives
every seat's ranges and `shown` constraints, and the types below are
read from the auction and that knowledge. "Partner's minimum" means
partner's shown minimum length in the suit.

| type | the contract standing before the call | candidates | kept when |
|---|---|---|---|
| game | our part score, both of us have bid | pass; game in its strain (3NT or 5m over a minor) | combined points 21-28 |
| slam | ours, at the 3- to 5-level | stop at game (or the cheapest legal level of the strain); six | combined points 29-36 |
| strain | below 3NT | 3NT; 4M | our length + partner's minimum ≥ 8 in M |
| competitive | theirs, undoubled, 4-level at most | pass; our fit suit at its cheapest legal level | our length + partner's minimum ≥ 8 |
| double | theirs, undoubled, 3NT or higher | pass; double | our HCP + partner's HCP midpoint ≥ 15 |

The call Rusty made must be one of the candidates. The pool:

| type | s8 | random |
|---|---:|---:|
| game | 3,452 | 9,890 |
| competitive | 3,920 | 8,157 |
| double | 3,171 | 4,961 |
| strain | 1,583 | 4,407 |
| slam | 1,169 | 3,091 |

**Simulation** (`sim`). The dealer3 conditions are sim_script.py's
`shown` mode: our hand is predealt and every other seat is conditioned on
what it has shown. One run per decision deals 700 hands, with `printrpt`
giving each candidate's double-dummy tricks. Every sample size is read
from that one run:

- the method at N = 20, 50 and 100 uses the first N deals;
- the reference is deals 200-699 (500 deals);
- the 2d curve uses disjoint blocks of N within the first 200, scored
  against that reference.

The simulation picks the candidate with the best mean IMPs against the
first candidate. Our own failing undoubled contract is scored as p ×
doubled + (1 − p) × undoubled, with p from errors_p's band table. The
opponents' contract, when we pass or double, is scored as it stands. The
sampler also checks whether the actual hidden hands meet each seat's
condition.

**Scoring** (`report`). Each method's candidate is scored on the actual
deal by `errors_p.errors(pmode=True)`, using the fitted default doubling
model (the mean of the BBA and Brill models). The context is the auction
up to the decision, the candidate's call, then passes. Gain is today's
rule's error minus the method's error, for the deciding side only (Rick,
2026-10-31). Raw IMPs (the score difference, p-weighted) and an MP figure
(the chance the method's choice scores better minus worse, shown as a
two-table top percentage) are reported beside it.

Decisions were drawn at random within each (source, type), with BEN's
same-spot decisions first for s8, plus the rare strata. So every figure
is weighted back to the pool by stratum: each sampled decision stands for
its (source, type, today's choice) cell. Even and odd halves split by a
hash of the decision id.

**Reproduce** (worktree paths; the data stays in gitignored `.rbb-cache/`):

```sh
W=.rbb-cache/simcheck
rbb bid-pbn -i $W/rp25k.pbn -o $W/rp25k.jsonl --json --ns-card 21GF-DEFAULT --ew-card 21GF-GIB
T=probes/tools/sim_offline_check.py
./cpu-gate.sh -c 6 python3 $T collect --out $W/full \
    --s8 ../.rbb-cache/match/s8-open4bba8707-meanings-vs-ben-pavlicek-5000000-10k \
    --s8-rules <pack open4-bba8707> --random $W/rp25k.jsonl --random-pbn $W/rp25k.pbn
./cpu-gate.sh -c 6 python3 $T sim --out $W/full --per-type 90 --generate 1500000
./cpu-gate.sh -c 6 python3 $T sim --out $W/full --per-type 40 --stratum strain:0 --stratum double:1 --generate 1500000
python3 $T report --out $W/full --md report.md
```

`rp25k.pbn` is the first 25,000 boards of
`.rbb-cache/random/rpdd-100k-offset1.pbn`.

**CPU** (from `~/.cache/rbb/ledger.tsv`): 4.4 core-hours granted, as
grant × wall time. The simulations took 2.9 of that (with 0.3 lost to a
run stopped and resized), the knowledge queries 1.4 and bid-pbn 0.2. The
3-hour budget was exceeded slightly, so the sample was cut from 150 per
type to 90.

## Full tables

These are the tool's report, abridged. `report-rows.json` in the run
directory has every decision.

### Gain against today's rule, IMPs a decision, both sources

| type | n | method | IMPs/decision (95%) | even | odd | raw IMPs | MP % | changed |
|---|---:|---|---|---:|---:|---:|---:|---:|
| game | 180 | range | −0.01 (−0.53 .. +0.52) | −0.13 | +0.15 | +0.22 | 52.4 | 24% |
| game | 180 | sim20 | +0.64 (+0.16 .. +1.13) | +0.49 | +0.82 | +0.79 | 54.8 | 29% |
| game | 180 | sim50 | +0.69 (+0.17 .. +1.21) | +0.63 | +0.77 | +0.87 | 55.5 | 26% |
| game | 180 | sim100 | +0.62 (+0.10 .. +1.14) | +0.50 | +0.75 | +0.77 | 54.6 | 26% |
| game | 172 | ref 500 | +0.41 (−0.08 .. +0.90) | +0.36 | +0.47 | +0.60 | 53.8 | 24% |
| game | 26 | BEN | +1.00 (−0.69 .. +2.69) | +0.56 | +1.48 | +1.34 | 55.9 | 23% |
| game | 180 | oracle | +1.81 (+1.31 .. +2.31) | +2.10 | +1.46 | +2.34 | 66.8 | 35% |
| competitive | 176 | range | +0.11 (−0.06 .. +0.29) | +0.31 | −0.06 | +0.12 | 51.0 | 11% |
| competitive | 176 | sim20 | +0.80 (+0.31 .. +1.29) | +0.68 | +0.90 | +1.72 | 61.6 | 47% |
| competitive | 173 | sim50 | +0.82 (+0.32 .. +1.31) | +0.72 | +0.90 | +1.86 | 62.3 | 51% |
| competitive | 168 | sim100 | +0.86 (+0.36 .. +1.36) | +0.72 | +0.98 | +1.91 | 62.8 | 48% |
| competitive | 129 | ref 500 | +0.83 (+0.26 .. +1.40) | +0.86 | +0.80 | +1.95 | 63.0 | 51% |
| competitive | 42 | BEN | +0.46 (−0.28 .. +1.20) | +0.64 | +0.25 | +1.57 | 60.9 | 35% |
| competitive | 176 | oracle | +1.43 (+0.98 .. +1.87) | +1.21 | +1.62 | +1.94 | 62.7 | 36% |
| double | 240 | range | +0.07 (−0.38 .. +0.52) | +0.09 | +0.05 | +0.07 | 53.3 | 20% |
| double | 240 | sim20 | +0.29 (−0.21 .. +0.79) | +0.36 | +0.23 | +0.38 | 55.4 | 30% |
| double | 236 | sim50 | +0.24 (−0.24 .. +0.72) | +0.44 | +0.04 | +0.38 | 55.9 | 29% |
| double | 227 | sim100 | +0.47 (−0.01 .. +0.96) | +0.44 | +0.50 | +0.62 | 56.8 | 28% |
| double | 134 | ref 500 | +0.36 (−0.22 .. +0.95) | +0.80 | −0.08 | +0.43 | 55.8 | 26% |
| double | 40 | BEN | −0.16 (−0.66 .. +0.33) | −0.28 | +0.00 | −0.16 | 49.0 | 10% |
| double | 240 | oracle | +1.68 (+1.27 .. +2.09) | +1.50 | +1.85 | +1.68 | 68.9 | 38% |
| strain | 258 | range | +0.02 (−0.01 .. +0.04) | +0.00 | +0.03 | −0.01 | 49.8 | 8% |
| strain | 258 | sim20 | −0.02 (−0.10 .. +0.07) | −0.04 | +0.01 | −0.01 | 50.6 | 5% |
| strain | 257 | sim100 | +0.05 (−0.01 .. +0.12) | +0.02 | +0.09 | +0.05 | 50.6 | 4% |
| strain | 238 | ref 500 | +0.06 (−0.00 .. +0.13) | +0.02 | +0.11 | +0.07 | 51.0 | 3% |
| strain | 258 | oracle | +0.34 (+0.07 .. +0.61) | +0.44 | +0.21 | +0.23 | 56.2 | 38% |
| slam | 179 | range | −0.70 (−1.37 .. −0.04) | −0.41 | −0.95 | −0.84 | 46.1 | 21% |
| slam | 179 | sim20 | −0.17 (−0.77 .. +0.44) | −0.29 | −0.06 | +0.13 | 50.3 | 20% |
| slam | 179 | sim100 | +0.09 (−0.51 .. +0.69) | +0.39 | −0.16 | +0.40 | 51.6 | 18% |
| slam | 165 | ref 500 | −0.02 (−0.67 .. +0.63) | +0.41 | −0.39 | +0.28 | 51.1 | 20% |
| slam | 179 | oracle | +2.32 (+1.60 .. +3.03) | +3.08 | +1.69 | +3.05 | 62.8 | 26% |

The "ref 500" rows are below sim100 for some types. The 500-deal choice
differs from the 100-deal choice in only 2-5% of decisions, so this is
noise in the actual deals.

### By source, sim at N = 100

| type | s8 (BEN match) | random self-play |
|---|---|---|
| game | +1.08 (+0.35 .. +1.81) | +0.46 (−0.19 .. +1.11) |
| competitive | +0.66 (−0.06 .. +1.37) | +0.96 (+0.30 .. +1.61) |
| double | +0.12 (−0.48 .. +0.71) | +0.70 (−0.00 .. +1.40) |
| strain | +0.19 (−0.04 .. +0.41) | +0.01 (−0.03 .. +0.04) |
| slam | +0.44 (−0.57 .. +1.46) | −0.04 (−0.78 .. +0.69) |

How often each decision comes up: per s8 table, game 0.17, competitive
0.20, double 0.16, strain 0.08, slam 0.06. Per self-play board (both
sides Rusty), 0.40, 0.33, 0.20, 0.18 and 0.12.

### Where the gain sits (sim100)

| type | split | n | changed | IMPs/decision |
|---|---|---:|---:|---|
| game | rule stopped (part score) | 100 | 33% | +1.20 (+0.50 .. +1.90) |
| game | rule bid game | 80 | 16% | +0.15 (−0.30 .. +0.59) |
| game | ref margin < 1 / 1-3 / ≥ 3 IMPs | 27 / 56 / 89 | 44 / 29 / 13% | +0.52 / +0.99 / +0.37 |
| competitive | rule passed | 138 | 52% | +0.97 (+0.40 .. +1.54) |
| competitive | rule competed | 30 | 27% | +0.12 (−0.04 .. +0.28) |
| competitive | ref margin < 1 / 1-3 / ≥ 3 | 25 / 55 / 49 | 52 / 44 / 57% | −0.15 / −0.12 / **+2.27** |
| double | rule passed | 149 | 28% | +0.43 (−0.07 .. +0.93) |
| double | rule doubled | 78 | 13% | +0.28 (−0.20 .. +0.77) |
| strain | rule bid 3NT | 83 | 93% | **+1.67 (+0.55 .. +2.79)** |
| strain | rule bid 4M | 174 | 2% | +0.05 (−0.06 .. +0.17) |
| slam | rule stopped | 154 | 24% | +0.36 (−0.36 .. +1.07) |
| slam | rule bid six | 25 | 4% | −0.52 (−1.54 .. +0.50) |

### Agreement with BEN where it was in the same spot (s8)

| type | same spot | BEN chose a candidate | rule | range | sim20 | sim50 | sim100 | ref |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| game | 45 | 26 | 85% | 85% | 85% | 96% | 100% | 100% |
| competitive | 44 | 42 | 67% | 69% | 71% | 71% | 71% | 76% |
| double | 54 | 40 | 85% | 85% | 88% | 82% | 82% | 84% |
| strain | 60 | 25 | 84% | 92% | 88% | 92% | 92% | 92% |
| slam | 44 | 24 | 100% | 88% | 79% | 79% | 88% | 83% |

### Sampler

| type | acceptance (median) | under 500 deals | ranges fallback | real hands meet all conditions | ms at N = 20, 1 thread | N = 20, 8 threads |
|---|---:|---:|---:|---:|---:|---:|
| game | 0.95% | 8 / 180 | 2 | 93% | 206 | 26 |
| competitive | 0.05% | 47 / 176 | 13 | **65%** | 424 | 53 |
| double | 0.04% | 106 / 240 | 43 | **65%** | 221 | 28 |
| strain | 0.63% | 20 / 258 | 5 | 88% | 411 | 51 |
| slam | 0.52% | 14 / 179 | 4 | 94% | 206 | 26 |

The cost model, fitted by least squares over all the runs: 10.3 ms a
strain solved per deal, and 0.36 µs a deal generated. That's dealer3
built 2026-10-28, run single-threaded at nice 5 while the machine was
fully loaded. The knowledge query adds about 5-50 ms a position (`call
--batch`).

### 2d: deals against quality

Each cell is agreement with the 500-deal reference, then the IMPs lost a
decision when the N-deal sample chooses differently (by the reference's
own means).

| type | n | N = 10 | N = 20 | N = 50 | N = 100 | N = 200 |
|---|---:|---|---|---|---|---|
| game | 172 | 88% / 0.16 | 92% / 0.09 | 95% / 0.03 | 97% / 0.01 | 99% / 0.00 |
| competitive | 129 | 89% / 0.11 | 93% / 0.05 | 95% / 0.03 | 97% / 0.01 | 99% / 0.00 |
| double | 134 | 91% / 0.10 | 93% / 0.06 | 96% / 0.03 | 97% / 0.01 | 99% / 0.00 |
| strain | 238 | 93% / 0.09 | 95% / 0.04 | 97% / 0.02 | 99% / 0.01 | 99% / 0.00 |
| slam | 165 | 89% / 0.26 | 94% / 0.11 | 96% / 0.05 | 98% / 0.02 | 98% / 0.01 |

All five types reach good quality within the online budget: 92% or more
at N = 20 and 95% or more at N = 50, with expected losses of a tenth of
an IMP or less. Slam is the slowest to settle, at N = 10 (0.26 IMPs
lost). The curve covers only decisions with at least 500 reference deals,
so the competitive and double positions with the hardest conditions are
under-represented.

## Questions for Rick

1. **Which family goes end to end first (5.6 step 4)?** On this
   evidence, the competitive pass with a known fit (+0.86, interval clear
   of zero, frequent) and the game decision after an invitation or raise
   (+0.62) beat penalty doubles of games (+0.47, not proven). The doubles
   would come first only if the reading gaps there are fixed first.
2. **Reading gaps.** In a third of competitive and double positions, the
   real hidden hands fall outside our conditions. Should the
   `excluded_by` diagnosis that doubling_sim_pilot.py does (which call
   excluded the real hand) run over these positions as a Phase A input?
3. **3NT over an 8-card major fit.** Hand to Phase A as a rule
   question, or wait for the engine trigger?
