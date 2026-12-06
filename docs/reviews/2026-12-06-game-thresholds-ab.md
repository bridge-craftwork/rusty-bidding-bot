# Game thresholds toward the real-play break-even: self A/B (2026-12-06)

Measurement and candidate branches; nothing merged. Rick (2026-12-06):
test before adopting anything. Background: the declarer-vs-defence
review (2026-12-06-declarer-vs-defence-dd.md, Implication 1) puts the
IMP break-even of a game at about 3% DD make chance vulnerable and 18%
not vulnerable once the expert spread of actual minus DD tricks is in
(38% and 45% in pure DD), and MP at about 34%.

## Answer

(Addendum below: with the doubling chance p the real-play gain is
+2,319 on the 100k and +273 on BEN, halves agreeing on both.)

**At real play, game at 24 vulnerable pays; the errors yardstick does
not see it.** Moving the vulnerable-IMP game total from 25 to 24 combined
points, with the invitation floor left where it is (variant **g24**):

| 100k random deals at IMPs, the acting side | g24 | halves |
|---|---|---|
| contract errors, p-weighted (the verdict) | **−47** | −103 / +56 (differ: neutral) |
| contract errors, taken as doubled (p = 1) | −1,532 | −806 / −726 |
| DD IMPs | −494 | −388 / −106 |
| **real-play IMPs** (DD + expert spread by level, strain, margin) | **+2,355** | **+1,014 / +1,340** |
| real-play IMPs, strain pooled (first version) | +1,776 | +732 / +1,043 |
| BEN check, 10k boards, DD IMPs to Rusty | **+42** (149 boards changed) | −31 / +73 |
| BEN check, real-play IMPs to Rusty | **+275** (pooled +217) | +107 / +168 |

**The real-play figures are an upper bound.** The expert table is
conditioned on contracts experts chose to bid: a game DD says is one
short made a third of the time in their hands, but Rusty's extra games
at 24 points may be thinner at the same DD margin (worse placed, easier
to defend), so they may make less often than the experts' did.

By the adoption rule this does **not merge**: the 100k errors verdict is
neutral (halves differ), not a gain, and DD and real-play scoring
disagree, which goes to Rick. Every other variant loses on errors with
both halves agreeing; two of them gain at real play.

**Lowering game alone beats lowering game and invitations together.**
Moving the whole ladder down (invite and game both a point lower) makes
responders invite on hands that used to pass, and the declined
invitations go down in 2NT or three of a major: −654 real-play IMPs on
the partscore-to-partscore boards at 24, −1,598 at 23. Moving only game
keeps those boards out (4-16 of them) and keeps the gain.

## Knobs

No `tuning.*` key held a game threshold (`rbb tuning show`), and the
pack's game decisions are spread over two mechanisms:

- **The strength bands** (`strength=signoff|invite|game|...`), an engine
  constant: game at 25 combined against partner's shown range. The
  notrump system reads them (one-nt.bid, Stayman, Jacoby and minor
  transfers, 2NT responses, opener's answer to `nt_invite`).
- **Literal counts** in the suit and notrump rebid auctions: fit.bid's
  `fit_game_values` (25), responder-rebids.bid's 1NT-rebid counts
  (22/23-24/25), 1x-1y-2x and 1x-1y-2y (10 / 11-12 / 13), 1M-2M opener
  (pass 15, try 16, game 17) and responder's answer (9), 1M-3M (14), the
  short-suit and help-suit try answers (game-tries.bid).

Both now read two engine values, each by scoring and the bidder's
vulnerability (matchpoints / IMPs not vul / IMPs vul):

- `tuning.valuation.game_points.*` (term `game_points`, default 25):
  where game starts.
- `tuning.valuation.invite_points.*` (term `invite_points`, default 25):
  where invitations start (the top of sign-off is one below).

With the defaults nothing changes: the 100k compare of the new engine and
pack against bottom-review fe5c7ef differs on **0** boards, and `bid test`
passes (3,900 / 3,900). The engine reads the keys only where the pack
declares them (`ENGINE_TUNING`, like `valuation.nt_length_points`). MP is
untouched in every variant.

Branches (pushed, not merged):

- rbb `game-threshold-engine` (on `tuning-minlen` ab445a9): the keys and
  the terms.
- pack `game-threshold-base` (on `bottom-review` fe5c7ef): the keys
  declared, the thresholds above written with `game_points` and
  `invite_points`.
- pack `game-threshold-v24`, `-v23`, `-n24`: game and invitations both
  moved (vul 24, vul 23, not vul 24); `-g24`, `-g23`, `-gn24`: game only.

## Results

100k random deals (Random_Pavlicek_21GF, `[Scoring]` changed to IMP, both
sides the variant), every board whose auction changed, the side that made
the first differing call. Errors by errors_diff.py (p-weighted, `default`
model); real play by `probes/declarer-dd/ab_rescore.py`: each table's
contract at DD plus a delta drawn from the expert distribution of actual
minus DD tricks for its level, strain class (NT / major / minor) and DD
margin (expert_delta.py's `dist_margin_strain`; a cell under 200 boards
falls back to level and margin, `dist_margin`; doubled and undoubled
pooled), the same quantile for both tables, the expectation over 200
quantiles (the review's recommended referee, as sac_rescore.py scores
the sacrifice doubles). The first version of this review pooled strain;
the measurement session pointed out that strain is the largest split
(NT +0.178, majors +0.050, minors +0.070). The variants that move
invitations too were scored pooled only (their compare files were not
regenerated); their sign does not depend on it.

| variant | boards | errors, p-weighted (halves) | p = 1 | DD IMPs | **real-play IMPs, by strain (halves)** | real play, strain pooled |
|---|---|---|---|---|---|---|
| v24: game and invite 24, vul | 2,573 | −1,264 (−702 / −562) | −4,043 | −2,030 | not rescored | +972 (+436 / +536) |
| v23: game and invite 23, vul | 4,835 | −4,337 (−2,430 / −1,906) | −10,897 | −6,187 | not rescored | +276 (+22 / +254) |
| n24: game and invite 24, not vul | 2,610 | −1,399 (−879 / −520) | −3,734 | −2,354 | not rescored | −9 (−130 / +121) |
| **g24: game 24, vul** | 1,580 | **−47 (−103 / +56)** | −1,532 | −494 | **+2,355 (+1,014 / +1,340)** | +1,776 (+732 / +1,043) |
| g23: game 23, vul | 3,050 | −1,067 (−824 / −244) | −4,200 | −1,879 | +3,328 (+1,451 / +1,877) | +2,324 (+934 / +1,391) |
| gn24: game 24, not vul | 1,624 | −838 (−545 / −294) | −2,207 | −1,371 | +1,065 (+440 / +625) | +532 (+177 / +355) |

**By strain, g24's 1,059 new games:** 758 in 3NT, +1,721 real-play IMPs
by strain (+1,152 pooled); 301 in four of a major, +654 (+638 pooled).
Splitting strain raises the notrump games, as expected, and leaves the
major games where they were: the pooled table did not overstate them.

Real-play IMPs (strain pooled) by what the contract became (base → variant):

Real-play IMPs by what the contract became (base → variant):

| variant | partscore → game | partscore → partscore | game → game |
|---|---|---|---|
| v24 | 1,380: +1,764 | 565: −654 | 516: +12 |
| v23 | 2,664: +1,919 | 1,093: −1,598 | 1,041: +23 |
| n24 | 1,369: +474 | 574: −493 | 543: +30 |
| g24 | 1,059: +1,790 | 4: +10 | 507: +12 |
| g23 | 1,982: +2,301 | 16: +16 | 1,034: +32 |
| gn24 | 1,076: +505 | 4: +0 | 535: +31 |

- **The gain is the new games.** Where the auction ends in game
  instead of a part score, real play gains +2.2 IMPs a board vulnerable
  (g24, by strain; +1.7 pooled), +1.7 at 23, +1.0 not vulnerable; DD
  charges the same boards −0.5, −1.0 and −1.3. The difference is the spread: a vulnerable game
  DD says is one short costs little against the partscore (the review:
  −0.20 IMPs) and makes a third of the time.
- **Where the game total moves the most.** g24's largest positions:
  1NT-2NT accepted (opener's 3NT with 16, P 2N P: P → 3N, 285 boards),
  responder's 3NT over 1NT on 9 (181), and 3NT for 2NT / a transfer /
  Stayman on the same hands; the major raises (1M-2M, 1M-3M) follow
  further down.
- **g23 gains more at real play than g24** (+3,328 against +2,355) and
  loses clearly on errors; the review's 3% break-even says a vulnerable
  game should be bid even lower. The errors yardstick charges a failing
  contract above par as partly doubled, which real play (the auction as
  bid, no double added) does not.
- **Not vulnerable** (break-even 18%): game alone at 24 is +1,065 at
  real play (+532 pooled), −838 on errors; moving invitations too loses at both.
- **"Calls outside the change"**: every changed board of a vul variant
  has the acting side vulnerable, of gn24 not vulnerable; none of the
  changes is at MP. The tripwire is the vulnerability split itself plus
  the zero-board default run.

**BEN check (g24)**, match.py, 10,000 Pavlicek boards from 5,000,000
(the deals of the earlier BEN checks), Rusty 21GF-GIB with the opponents'
meanings, `--workers 4`, the same engine for both runs: base −11,722
IMPs, g24 −11,680 (+42 on the 149 boards that changed, halves −31 / +73,
standard error ±77): no worse. Rescored at real play the same way,
+275 (+107 / +168) by strain, +217 (+78 / +140) pooled.

**bid test**: the base pack and gn24 pass 3,900 / 3,900. g24 and g23 fail
one case, by design: one-nt.test:124, 982.K74.A632.Q82 over 1NT (9
points) "invite", now 3NT vulnerable at IMPs. An adopted variant would
make that case scoring-dependent.

## Addendum: real play with the doubling chance p (2026-12-06)

**g24 still gains with p, halves agreeing, on the 100k and on BEN.**
`ab_rescore.py` now applies p after the spread: on each quantile draw a
contract left undoubled that fails on the drawn tricks is doubled with
probability p from the fitted model (`default`, the mean of BBA and
Brill; TOOLS 2.2), its undertricks from the drawn tricks, the two tables
doubling independently. p takes about 1.5% off the 100k gain and 1% off
BEN: the new games are vulnerable 3NT and 4M bid in mostly uncontested
auctions, which the model rarely doubles.

| g24, vulnerable at IMPs | boards | DD | real play, no p | **real play, p default** | p = 1 (always doubled) |
|---|---|---|---|---|---|
| 100k, IMPs to the actor | 1,580 | −494 | +2,355 (+1,014 / +1,340) | **+2,319 (+1,000 / +1,319)** | +899 (+312 / +587) |
| partscore → game | 1,059 | −480 | +2,375 (+1,045 / +1,330) | +2,339 (+1,029 / +1,310) | +882 (+335 / +548) |
| game → game | 507 | −8 | +10 (−7 / +17) | +10 (−6 / +16) | +36 (+1 / +35) |
| game → partscore | 9 | −16 | −36 (−19 / −17) | −35 (−19 / −17) | −26 (−17 / −10) |
| BEN 10k, IMPs to Rusty | 149 | +42 (−31 / +73) | +275 (+107 / +168) | **+273 (+107 / +166)** | +137 (+45 / +92) |
| partscore → game | 110 | +42 | +275 (+107 / +168) | +272 (+106 / +166) | +137 (+45 / +92) |
| game → game | 39 | 0 | 0 | +1 | 0 |

- Every changed board has the actor vulnerable (the variant only moves the
  vulnerable game total), so the vulnerability split is all in one row.
- Even always doubled (p = 1), the real-play gain stays positive with
  halves agreeing, on both. The upper-bound caveat above (the expert
  spread is conditioned on games experts chose to bid) is unchanged.
- Restricting p to results above DD par (`--p-scope above-par`, the
  model's training sample) changes the 100k figure by under 1 IMP
  (+2,318).
- Profiles on BEN: brill +273, bba +273.
- Inputs: the model reads the auction, deal, contract, vulnerability and
  par; all are in the compare JSON except par on boards where our
  contract matched BBA's, so par is computed from the DD table
  (brill_field.par, the port of the engine's), which agreed with
  compare's on every board that carries one. Nothing substituted; no
  board fell back to the band table. BEN tables carry par themselves.
- Reproduction: the compare JSONs regenerated with the study's binary
  (`rbb-gp2`) and pack commits (base fc25448, g24 516afe2) on the same
  IMP copy of the 100k; `--p-model none` reproduces the study's +2,355
  and BEN +275 byte for byte, and errors_diff.py its −47.

## For Rick

1. **Which yardstick decides a game-threshold change?** The p-weighted
   contract errors (neutral to −1,067 for the game-only variants) and
   real play with the expert spread (+1,065 to +3,328 by strain, an upper
   bound: the expert table is conditioned on games experts chose to bid)
   disagree in sign for
   every variant, as the review predicts: the errors charge a failing
   game against par, real play scores it against the partscore it
   replaced. By the adoption rule nothing merged. If real play is the
   referee for game bidding (ROADMAP 5.7a), g24 passes everything else
   (BEN no worse at DD, +275 at real play), g23 gains more at real play.
2. **Invitations should not move with game.** Moving both loses the
   part-score boards (declined invitations go down); move game only.
3. **Not vulnerable:** game at 24 gains at real play (+1,065, halves
   agree) and loses on errors (−838). Same question as 1.
4. **MP** untouched: the review's MP break-even (34% against 50%) also
   argues for a lower game total; measure at MP if game moves at IMPs.
5. **The engine branch** adds `game_points` and `invite_points` to the
   rule language's terms (no existing file reads differently); it lands
   on whatever carries `tuning-minlen` if a variant is adopted.

## Method and tools

- 100k: `rbb compare Random_Pavlicek_21GF_IMP --pbs
  .rbb-cache/random/pbs-imp --rules <pack> --par`, where `pbs-imp` is
  `.rbb-cache/random/pbs/bba/Random_Pavlicek_21GF.pbn` with
  `[Scoring "MP"]` replaced by `[Scoring "IMP"]` (100,000 boards; the BBA
  auctions are unused, our two runs pair deal by deal).
- `probes/tools/errors_diff.py BASE VARIANT` (default p model).
- `probes/declarer-dd/ab_rescore.py BASE VARIANT --expert expert.json`
  (the A/B form of sac_rescore.py's rescore, by level, strain class and
  margin; `--no-strain` pools strain, `--min-cell` sets the fallback;
  expert.json from `expert_delta.py`, which now also writes
  `dist_margin_strain`).
- BEN: `probes/tools/match.py --a rusty:card=21GF-GIB,meanings,rules=<pack>
  --b ben:config=GIB-BBO --pbn <the 10k deals> --workers 4 --rbb <engine>`;
  the real-play rescore of its tables with the same quantile draw.

## CPU and time

Twelve 100k compares (base, two default tripwires, six variants; then base, g24, g23 and gn24 again for the strain rescore) at
`cpu-gate -c 4`, about 9 minutes each when running; two BEN matches of
10,000 boards (~10 minutes each, BEN answered from the cache); three
release builds; bid test ×6. About 40 minutes of active work and two
hours waiting on the gate and the runs.

## Sources

- Rick, 2026-12-06: test before adopting; scoring-dependent conditions
  allowed (`imps`, `vul`).
- docs/reviews/2026-12-06-declarer-vs-defence-dd.md (break-evens, the
  expert spread, the referee).
- rebids.notes.md and game-tries.notes.md, "Game thresholds" (rebalance
  step 2, 2026-12-02: the current literals set at DD on the 100k).
