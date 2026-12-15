# Per-position sim report: the sim step of hand triage (2026-12-08)

Measurement tool, no rule or engine change. Rick asked for a report per
position as the sim step of the new hand-triage process, and for a
judgment on whether to solve deals or read pre-solved ones: "If it slows
the process down too much we need to be careful. But if we're using hands
from the 10 million Pavlicek hands, those are pre-solved."

Tool: `probes/tools/sim_report.py` (`run POSITIONS --out DIR [--library]`,
`summary DIR`). Inputs and outputs: `probes/sim-report/`
(`positions-2026-12-08.json`, `imp7-seats.json`, `2026-12-08/<id>.md|json`,
`2026-12-08/summary.md`). Engine: origin/main merged with origin/sim-engine
(rbb 0.21.0, rule language 3). Rules: the pack's `bottom-review` at
**98b6228**, the last commit before ee76171 (numeric minimum lengths, card
schema 3.2), which this engine cannot read. Card 21GF-GIB, our readings
(`--variant base`; `theirs` conditions the opponents on their texts), DD
referee, p none, N = 500.

## What each report holds

1. **The real deal as a test case**: the sim's own script with all four
   real hands pre-dealt; emitted or not; the condition parts a seat fails,
   and the call and clause that excluded it (readings_check.analyse, the
   misfit attribution of sim-qualification.md).
2. **Each hidden seat over the sample**: HCP (mean, sd, 5-95%), the engine's
   `points`, `controls`, `losers` (eval.rs definitions, recomputed),
   suit lengths, top shapes, and the **variety**: entropy in bits of (shape
   S-H-D-C × HCP band of 3), against 8.2 bits for an unconditioned hand;
   the real hand's value and percentile in each.
3. **Double dummy**: tricks per strain for the relevant declarer; P(makes)
   per candidate, plain and biased (every declarer one trick fewer) with
   the binomial SE; the trip point (BIDDING-MODEL 6.1: IMP loss/(gain+loss),
   MP/BAM 50%) where the pair is a higher contract of ours against a lower
   one that gains when it makes; otherwise the expected gain against the
   baseline (IMPs vs 0, MP vs 50%). Verdict: clear right / clear wrong /
   coin flip (within 2 SE, or plain and biased on opposite sides).
4. **Stamp**: engine, rules_id, card, N, seed, acceptance, timings.

## Results (A: dealt and solved)

| pos | real deal | excluded at | variety LHO / pd / RHO | candidate | P(makes) plain / biased | test | verdict |
|---|---|---|---|---|---|---|---|
| mp4 | fits | | 5.7 / 6.4 / 5.7 | 4S vs P (defend 4H) | 75 / 49% | MP 88 / 57% vs 50 | clear right |
| mp5 | out | E's 1C (base.bid:76: 11+ HCP or at most five clubs; real 10 HCP, seven clubs) | 6.9 / 6.0 / 5.6 | 4H vs 3H | 74 / 44% | trip 50% | coin flip |
| mp6 | out | W's X (takeout-double.bid:65) | 3.4 / 6.0 / 5.9 | 2D vs P | 84 / 66% | MP 87 / 65% | clear right |
| | | | | 3C vs P | 30 / 15% | MP 61 / 23% | coin flip |
| mp8 | out | partner's 2S (preempts.bid:138: H>=1; real void) | 5.9 / 4.5 / 4.6 | 4S vs 3S | 64 / 23% | trip 50% | coin flip |
| imp1 | fits | | 5.7 / 5.3 / 5.0 | 2H vs P | 96 / 83% | IMPs -0.1 / -0.6 | clear wrong |
| | | | | 3H vs P | 83 / 48% | IMPs -0.7 / -2.2 | clear wrong |
| imp4 | out | E's 2S (preempts.bid:224: 4-9, real 10) | 5.3 / 5.4 / 4.8 | X vs P | their 3S 11 / 1% | IMPs +5.3 / +9.4 | clear right |
| | | | | 4D vs P | 45 / 25% | IMPs -5.9 / -9.6 | clear wrong |
| imp7 | fits | | 7.3 / 1.5 / 7.3 | 4S vs 3S | 79 / 27% | trip 37.5% | coin flip |
| ref-1nt | fits | | 7.6 / 4.8 / 7.6 | 3NT vs 2NT | 49 / 15% | trip 45.5% | coin flip |
| ref-1c | fits | | 7.5 / 5.4 / 7.3 | 3NT vs 2NT | 52 / 24% | trip 45.5% | coin flip |

SE is about 2 points at N = 500. The variety figure separates the seats
that matter: the explicitly conditioned 1NT opener in imp7 (1.5 bits), a
15-17 1NT (4.8) against a 1C opening (5.4; HCP sd 0.8 against 1.9, 32
shapes against 44), silent opponents near the unconditioned 8.2. The
1NT/1C gap is smaller than the HCP spread suggests because a 3-point band
holds most 1C openers (11-13).

## A against B (library, no solve)

B: Pavlicek's library, the same script, our hand matched by class (a: shape
and HCP; b: shape, HCP ± 1; R: A K Q J and lengths exact, 24 suit
relabelings), 4 rotations, the study's test ranges excluded; up to 500 deals.
Nothing of the library is committed (counts and summaries only).

- **Supply** (deals a / b / R): mp4 3 / 17 / 3, mp8 10 / 22 / 0, mp6 17 / 41 /
  1, mp5 26 / 82 / 7, imp7 29 / 83 / 35, imp4 36 / 99 / 0, imp1 102 / 266 / 3;
  the references 500 / 500 / 104-140. Competitive and contested spots are
  thin, as the pre-solved study found.
- **Verdicts**: class b agrees with A on 10 of 11 scored candidates (mp4 has
  no class with 20 deals); it differs on mp6 2D (A clear right, B coin flip
  on 41 deals). Classes a and R agree wherever they have 20 deals.
- **P(makes)**: within 5 points on the references and imp1; far off where
  our honours decide: imp7 4S 79 / 27% (A) against 55 / 8% (b), 80 / 14% (R);
  imp4 4D 45 / 25% against 33 / 17%; mp6 3C 30 / 15% against 46 / 22%; mp8
  biased 23% against 41%.
- **Time** (this Mac, 6 threads): A deals in 13-58 ms and solves in 70-1,696
  ms a position at N = 500 (the candidates only; the five-strain table for
  the report costs another 0.9-5.1 s). B: 0.1-0.2 s wall and CPU a class
  (0.4-0.5 s with full supply), numpy over the warm memory-mapped index, plus
  0.9 s to load it once; no solving.

## Recommendation

**Default A** for the triage tool on the Mac (offline): N = 500 is under 2 s a
position for the decision, every position has a sample, and our exact cards
are kept, which is what moved P(makes) by 15-25 points in imp7, imp4 and
mp6. **B for the droplet and live use**, as a pre-check and where supply is
ample (uncontested game and strain spots: the references and imp1 agree
within the SE), never as the verdict when class b has under ~100 deals, and
with R preferred where it reaches 20. The memory limit for the full index on
the droplet (sim-qualification.md, ~570 MB) still stands.

**CPU** (ledger): the full run 6 × 36 s, smoke tests 2 × ~10 s and a few
ungated single-thread seconds, one release build 10 × ~290 s: about 3,150
token-seconds, **0.9 core-hours**, most of it the build.
