# Expert doubling: a human profile, scoring forms, and Rusty's gaps (2026-11-30)

Measurement only: no rule or engine change. This follows the doubling review of
2026-11-28 (docs/reviews/2026-11-28-doubling.md, the sections on `p`). The data
is **bridge_deals_db** v2.1 (github.com/ureshvahalia/bridge_deals_db): expert
games from BBO Vugraph 2020-25, Pavlicek's collection, lovebridge and Balcerak.
It is a sibling checkout, `../bridge_deals_db`; the data lives in
`releases/<tag>/`, taken from the GitHub release assets. **It has no licence:
internal measurement only.** Nothing from it is committed here, only the fitted
coefficients in `probes/doubling-p-model.json`.

## What was built

- **`probes/tools/bridge_deals_db.sh [--rawdb]`**: pulls the checkout, asks `gh`
  for the latest release and, when it is newer than `releases/current`,
  downloads Analysis.tar.gz (and RawDB.tar.gz with `--rawdb`) into
  `releases/<tag>/`, extracts it and moves the symlink. It is idempotent. The
  release query was run (the latest is v2.1, which is current). The git pull and
  download paths were not run from this worktree, because the worktree's sandbox
  refuses git in another checkout; run it once from the main checkout.
- **`doubling_study.py extract --source bddb RELEASE [--mp-dd FILE]`**: the
  tables, with the scoring form of each in `scoring`:
  - Team deals come from FullDeals/FullBoards, with the DD table from the
    dataset. Par is computed with brill_field.par and matches the dataset's
    ParScoreNS on all but 3 of 484,097 deals.
  - Pairs deals come from RawDB's deals.csv and boards.csv. FullDeals keeps only
    two-table deals, so this needs the RawDB files.
  - The scoring form comes from events.csv. BAM is labelled IMPs there; it is
    recognised by "BAM" or "Board-a-Match" in the event or match name.
- **The MP deals had no DD table**: deals.csv's DDS is empty for all 22,044 of
  them. `rbb dd` solved them through cpu-gate (2 min 44 s; 21,649 deals kept),
  with the cache in scratch, not in the main checkout's dd.jsonl.
- **`doubling_model.py fit`**:
  - New models `expert`, `expert-imp`, `expert-mp` and `expert-bam`, with
    `--merge` to keep the other models.
  - The runout from a direct double of their 1NT opening is now a fitted feature
    (below).
  - `errors_p.py --ruled-1nt` restores Rick's 0.95 on request.
- **`doubling_forms.py`**: IMP against MP against BAM.
- **`doubling_gaps.py`**: Rusty against the experts, ranked by IMPs at stake.
- **The sample** is the same as in the 2026-11-28 review: the final contract goes
  down at DD above par. The outcome is whether the defenders doubled it.

| form | tables kept (down at DD) | contracts down above par | doubled |
|---|---|---|---|
| IMP | 349,486 | 295,509 | 18.0% |
| MP | 90,658 | 76,501 | 21.1% |
| BAM | 20,697 | 17,616 | 28.7% |

## 1. The expert model

Validation on the held-out boards (a 20% split by deal):

| model | contracts | Brier / log loss: model | band table | constant |
|---|---|---|---|---|
| expert (all forms) | 389,626 | **0.099 / 0.327** | 0.137 / 0.436 | 0.155 / 0.489 |
| expert-imp | 295,509 | **0.093 / 0.311** | 0.130 / 0.418 | 0.149 / 0.474 |
| expert-mp | 76,501 | **0.109 / 0.354** | 0.149 / 0.468 | 0.164 / 0.511 |
| expert-bam | 17,616 | **0.125 / 0.389** | 0.174 / 0.529 | 0.200 / 0.589 |

The model is calibrated by auction type: uncontested 3.8% observed against 3.4%
fitted, sacrifice 46% against 48%, pushed 8.8% against 8.8%, competitive 15%
against 15%.

The typical cases, as the model's mean p, with the observed rate in brackets for
the expert column:

| case | Brill | Rusty (natural) | BBA | **expert-imp** | expert-mp | expert-bam |
|---|---|---|---|---|---|---|
| 1-level part score, 1 down, uncontested | 0.010 | 0.018 | 0.015 | **0.020** (0.027) | 0.026 | 0.031 |
| competitive 3-level, 1 down | 0.010 | 0.068 | 0.090 | **0.055** (0.041) | 0.112 | 0.216 |
| non-vul save over their vul game, 2 down | 0.158 | 0.232 | 0.383 | **0.541** (0.524) | 0.540 | 0.484 |
| non-vul save over their vul game, 3+ down | 0.458 | 0.355 | 0.456 | **0.644** (0.653) | 0.680 | 0.671 |
| game that failed by one, uncontested | 0.010 | 0.014 | 0.019 | **0.028** (0.021) | 0.027 | 0.030 |
| 5-level save over their 4M | 0.491 | 0.285 | 0.570 | **0.597** (0.641) | 0.623 | 0.664 |
| runout after a penalty-oriented double | 0.264 | 0.401 | 0.405 | **0.447** (0.443) | 0.560 | 0.624 |
| runout from a direct double of their 1NT opening | 0.010 (3) | 0.240 (59) | 0.295 (61) | **0.333** (0.340 of 1,393) | 0.432 | 0.350 |
| the defenders showed 20+ HCP | 0.149 | 0.269 | 0.297 | **0.329** (0.321) | 0.404 | 0.496 |

Against the robots:
- **Experts double saves far more.** A non-vul save over a vul game at two down
  is doubled 52% by experts, against 38% by BBA, 23% by Rusty and 16% by Brill.
- **Experts double failed games and uncontested part scores about as rarely as
  the robots** (2-3%).
- The weights are close to BBA's: sacrifice, NT (lower), the stronger
  defender's HCP, level, undertricks and the defenders' shown strength. The
  trump holding in front of declarer carries a negative weight; behind declarer
  it carries none.

**1NT (X) runouts: Rick's ruling is not confirmed.**
- **There is enough data:** 1,829 runouts from a direct double of their 1NT
  opening that went down above par.
- **The experts double 36% of them** (IMP 34%, MP 43%, BAM 37%).
- **Even with an "equivalent hand"** (the doubler holding 15+ HCP and no
  five-card major, read from his cards) it is 51% at IMPs (786 runouts) and 62%
  at MP (208). The 2-level runouts alone: 51% / 52%.
- **What may explain it:** the doubler's partner with nothing cannot double, and
  a runout that is down at DD is often not visibly down at the table.
- **What changed:** the model now fits this context (`pen1nt`) in every profile,
  from 0.33 to 0.43 for the experts. The ruled 0.95 stays available behind
  `--ruled-1nt`. On McCabe, Raptor and Unusual 1NT it makes no difference (no
  such runouts on those boards).
- **This is a question for Rick (below).**

## 2. Scoring forms: MP and BAM run hotter

The IMP model applied to the MP and BAM contracts, observed against predicted:

| auction type | IMP | MP | BAM |
|---|---|---|---|
| all | 18.0% / 18.1% = 1.00 | 21.1% / 18.1% = **1.17** | 28.7% / 20.7% = **1.39** |
| uncontested | 1.00 | 1.21 | 1.35 |
| competitive | 0.99 | 1.34 | 1.93 |
| pushed | 1.00 | 1.20 | 1.78 |
| balancing | 1.01 | **2.00** | **3.32** |
| sacrifice | 0.99 | 1.07 | 1.17 |
| penalty-oriented | 0.99 | 1.19 | 1.31 |

The raw rates by band:
- **Part scores at the three level, one down:** IMP 5-6%, MP 13%, BAM 23-25%.
  Two down: 12-13%, 22-23%, 32-37%.
- **Games and slams barely move:** non-vul game one down is 15% / 14% / 21%, and
  vul game one down 11% / 12% / 14%. The full table is in `doubling_forms.py`'s
  output.

**Separate profiles are needed.** The difference sits in part-score and
competitive auctions, where matchpoint (and still more BAM) defenders double a
one-down part score two to five times as often as at IMPs. A one-board-at-a-time
form rewards +100/+200 over +50/+100 regardless of the IMP scale. On a single
contract the gap moves p by 5 to 20 points, far more than the robot-to-robot
differences on those contracts. `expert-imp`, `expert-mp` and `expert-bam` are
in the model file; `expert` (all forms) is a mixture dominated by IMPs.

The re-judged conventions (the actor's contract errors, fresh runs of
2026-11-28):

| convention | default (Brill/BBA) | expert-imp | expert-mp |
|---|---|---|---|
| McCabe | +133 (z +2.3) | +106 (z +1.8) | +89 (z +1.5) |
| Raptor | -223 (z -2.6) | -196 (z -2.3) | -186 (z -2.2) |
| Unusual 1NT | +110 (z +3.1) | +107 (z +3.0) | +107 (z +3.0) |

Experts double more, so overbidding costs more and the verdicts shrink a little.
None changes direction.

## 3a. The opponents' doubling as an input to competitive judgment (design note)

**Where it enters.** A bid past par is one where our side expects to go down:
- a sacrifice over their game;
- bidding on at the three level in a part-score fight;
- the five level over their 4M;
- the LoTT's "Competes: to play" when the trumps say nine tricks and the HCP say
  eight.

The judgment layer compares two expected scores, with tricks taken from the
knowledge (LoTT, fit, HCP):

- **bid:** p · score(doubled) + (1 - p) · score(undoubled), with p the
  opponents' p of the contract we would bid;
- **defend:** their contract's expected result, and our own double of it where
  that applies.

**How p is read.**
- The profile is evaluated on the would-be final contract: auction type (our bid
  would make it a sacrifice, pushed, competitive), level, strain, vulnerability,
  the shown strengths, and undertricks taken from our trick estimate (an
  expectation over 1 / 2 / 3+).
- The doubler-hand features (his trumps and HCP) are unknown to the bidder.
  Either average them over hands consistent with the auction (exact, and it
  needs a dealer), or use a "bidder's view" refit without them. The refit is
  cheap with `doubling_model.py`; I'd add it as a variant of each profile.
- p is only read for our bids past par. It never justifies our own doubles,
  which are the defenders' decision and judged on their own (the 2026-11-28
  review).

**Which profile applies where.**

| setting | profile | why |
|---|---|---|
| The Brill Challenge (seat service) | `brill` | N/E/W are always Brill's robot in the field PBNs: the environment is known |
| Robots unknown (BBO robot games, other bots) | robot mean (`default`: Brill and BBA; add BEN when measured) | no better information |
| A human table, team game | `expert-imp` | experts' doubling, which is also our target (3b) |
| A human table, pairs | `expert-mp` | pairs defenders double part scores two or more times as often |
| A human table, BAM | `expert-bam` | hotter still |
| Rusty against Rusty (self-play, the yardstick of self A/Bs) | `natural` | what our own defenders do (the 2026-11-28 ruling) |
| Rusty at a table with a student | `natural`, or `expert-*` by form | Rick's call; students double less than experts, so `natural` is nearer |

The setting should be one engine input (an `opponents_doubling` profile name in
the request, defaulting by scoring form). The errors yardstick should read the
same profile (`errors_p.py --p-model`), so that judgment and measurement agree.
The rules would read it through a new term, a rule-language question for Rick
and the contract doc. Engine work is not started.

## 3b. Our own doubling target: the experts

The comparison:
- **Rusty:** self-play on 100,000 random deals (rbb 0.19.0, NS 21GF-DEFAULT, EW
  21GF-GIB).
- **Experts:** the IMP tables (912,849), and separately the MP tables.
- **Sample:** above par for the contracts that go down; every contract that
  makes, for the bad doubles.
- **Stake:** the IMPs per 100 boards if Rusty doubled at the experts' rate in the
  cell, counting more good doubles of contracts that go down, and more or fewer
  bad doubles of contracts that make (doubling_gaps.py). These are rates only:
  the experts also choose better contracts inside a cell, so this understates
  what copying them would gain.

**Overall** (IMP experts): Rusty doubles 10.3% of the contracts that go down
above par, the experts 18.0%. Rusty doubles 1.42% of the contracts that make,
the experts 2.08%. At the experts' rates Rusty would gain +6.1 IMPs per 100
boards: +9.5 from good doubles, -3.3 from the bad ones that come with them.
Against MP experts it is +5.7 (+13.3, -7.6).

The work queue (IMP experts; cells of auction type x band, by stake):

| # | auction type, band | down above par: Rusty / experts | made: Rusty / experts | stake /100 bd | Rusty doubles |
|---|---|---|---|---|---|
| 1 | sacrifice, game | 33.8% / 58.3% (1,596) | 22.5% / 21.5% | **+2.40** | too little |
| 2 | sacrifice, part 1-2 | 22.8% / 26.5% (2,785) | 6.1% / 6.1% | +0.67 | too little |
| 3 | competitive, part 1-2 | 13.1% / 10.6% (1,890) | **3.9% / 2.2%** (5,370) | +0.59 | too much (doubles that make) |
| 4 | uncontested, part 1-2 | 4.1% / 3.1% (3,000) | **1.7% / 0.9%** (10,142) | +0.50 | too much (doubles that make) |
| 5 | sacrifice, part 3+ | 21.2% / 24.4% (2,628) | 7.3% / 8.6% | +0.41 | too little |
| 6 | penalty-oriented runout, part 1-2 | 36.6% / 52.6% (298) | 9.4% / 10.7% | +0.25 | too little |
| 7 | pushed, game | 2.9% / 9.4% (1,766) | 0.9% / 1.8% | +0.23 | too little |
| 8 | competitive, part 3+ | 11.5% / 8.2% (1,385) | **2.6% / 1.6%** | +0.18 | too much |
| 9 | uncontested, game | 0.3% / 3.0% (5,937) | 0.1% / 0.4% | +0.15 | too little (net of bad doubles) |
| 10 | uncontested, slam | 0.0% / 5.5% (909) | 0.0% / 0.3% | +0.14 | never doubles slams |
| 11 | doubled only (takeout passed), game | 19.5% / 14.9% | **9.9% / 3.1%** | +0.12 | too much |
| 12 | balancing, part 1-2 | 11.1% / 7.7% | 1.2% / 2.0% | -0.11 | slightly too much, but the experts' bad doubles cost more |

Against MP experts (gaps-mp), the sacrifices rise to the top three: game +2.55,
part 1-2 +1.70 and part 3+ +1.36. The competitive and pushed three-level part
scores turn negative (-0.48, -0.60): there the MP experts double more contracts
that make than Rusty does, and copying them loses IMPs. Read those two cells by
MP scoring, not by IMPs.

What it says:
- **Doubling their sacrifices is the big gap,** about half the total.
  Rusty doubles a save over our game a third of the time; the experts double it
  58-61%. The rule for this, `penalty-doubles.bid:99-114` (over our game: 12+ or
  20 known and two trumps), is the place to look first. The 2026-11-28 review
  found it losing in the Brill field (Brill's bids over our game make), so it
  needs judging in both environments.
- **Rusty doubles too many part scores that make,** uncontested and
  competitive: 1.7% against 0.9%, and 3.9% against 2.2%. These are the
  reopening and takeout doubles left in, and the one-level penalty doubles. The
  2026-11-28 review's rules list them (`rebids.bid:1242`,
  `penalty-doubles.bid:201`, `takeout-double.bid:30` left in).
- **The rest is small:** never doubling slams (+0.14), the pushed game (+0.23),
  and the runouts after our penalty double (+0.25).

## Questions for Rick

1. **1NT (X) runouts.** Expert defenders double them 36% of the time when they go
   down above par, and 51-62% when the doubler holds an equivalent hand. Keep
   the fitted value (now the default), or rule it back to 0.95 (`--ruled-1nt`)?
2. **Separate profiles by scoring form:** the data says yes for part scores and
   competitive auctions. Agree that the engine's opponents' profile defaults by
   scoring form?
3. **The student table:** `natural` or `expert-*`?
4. **The first doubling work:** doubling their sacrifice over our game, the
   largest gap, against the Brill-field finding that the same double loses
   there. Which environment decides?
5. **A rule-language term for the opponents' p**: should the judgment layer read
   it as a term in the rules or keep it inside the engine's valuation?

## Sources

- bridge_deals_db v2.1 (Analysis and RawDB release assets), Uresh Vahalia; no
  licence; internal measurement only.
- Measurements: `doubling_study.py extract --source bddb`, `rbb dd` on the pairs
  deals, `doubling_model.py fit`, `doubling_forms.py`, `doubling_gaps.py`,
  `errors_p.py --p-model`. Intermediate files are in the session scratch, not
  committed.

## Rick's rulings (2026-11-30)

1. **1NT (X) runouts:** keep the fitted value as the default (the experts
   double 36% overall, 51-62% with an equivalent hand). `--ruled-1nt` keeps
   the 0.95 for comparison.
2. **The opponents' default `p` follows the scoring form:** `expert-imp`,
   `expert-mp`, `expert-bam` at a human table; `brill` at the Brill
   Challenge; the robot mean for unknown robots.
3. **Student table:** the opponents are modelled with `natural`; the experts
   are the target for Rusty's own doubling.
4. **The sacrifice double:** Rusty's default is tuned toward the experts;
   Brill play gets its own setting.
5. **Where `p` lives:** inside the engine's valuation, one setting read by
   both the yardstick and the bid-past-par judgment; a rule-language term
   later only if rules need it.
