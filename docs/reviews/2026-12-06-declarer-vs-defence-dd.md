# Declarer against the defence at double dummy (2026-12-06)

Measurement only: no rule or engine change.

**Question (Rick, 2026-12-05).** Do defenders make more double-dummy
errors than declarer? If so, actual results run above DD for declarer,
which argues for bidding a little above DD par rather than aiming at it.
Addition (Rick, same day): credit declarer with dummy's errors, and
count errors card by card, since the net result hides offsetting slips.

## Answer

**Yes, declarer gains, but by a tenth of a trick, and not in slams.**

| | boards | actual − DD tricks [95%] | P(≥ +1) | P(≤ −1) | IMPs, actual vs DD score |
|---|---|---|---|---|---|
| experts (bridge_deals_db) | 963,010 | **+0.090 ± 0.002** | 25.6% | 19.3% | +0.32 |
| Brill field, entrant declares | 19,940 | +0.051 ± 0.013 | 24.5% | 21.1% | +0.06 |
| Brill field, Brill robot declares | 11,144 | +0.220 ± 0.018 | 31.0% | 15.1% | +0.68 |
| BEN declaring (Rusty's seat) | 951 | +0.073 ± 0.059 | 24.3% | 20.2% | +0.18 |
| BEN defending (Rusty's seat, with a Brill partner) | 643 | +0.184 ± 0.069 | 29.5% | 15.2% | +0.57 |

**Card by card, declarer makes more DD errors than the defence; the
opening lead tips the balance the other way.** Charging every card to
its side (dummy's to declarer), expert boards, per board:

| | DD errors | tricks given away [95%] | share of its cards |
|---|---|---|---|
| declarer (incl. dummy) | 0.545 | **0.602 ± 0.012** | 3.1% of 17.4 |
| opening lead | 0.193 | **0.227 ± 0.007** | 19% of leads |
| defence after the lead | 0.430 | **0.472 ± 0.011** | 2.6% of 16.5 |
| net to declarer | | +0.098 ± 0.013 | |

(20,000 boards; play recorded to the claim, 35 cards on average; the
claims account for −0.008.) So Rick is right that the defence gives
away more (0.70 against 0.60 tricks a board), but only because of the
blind opening lead. **From trick one on, declarer errs more than the
defenders do.** The Brill field (30,599 tables, complete play) says the
same: declarer 0.49, lead 0.23, later defence 0.37.

**BEN** in Rusty's seat gives away 0.46 tricks a board as declarer
(experts 0.60, other robots 0.52, Brill humans 0.60), and in defence
0.21 after the lead and 0.24 on its leads (other robot entrants 0.26
and 0.26, humans 0.27 and 0.28). Its Brill partner gives away 0.15
after the lead: the Brill robot is the best defender in the field.

**The gain sits in partscores, NT and doubled contracts, and turns
negative in slams.** Experts: partscores +0.155, games +0.064, small
slams −0.069, grands −0.048. NT +0.178, majors +0.050, minors +0.070.
Doubled contracts +0.201 against +0.081 undoubled (a selection effect:
see below). Vulnerability makes no difference (+0.091 / +0.089).

**What it means for bidding is larger than the mean suggests**, because
the spread is wide: a contract DD says is one trick short makes a third
of the time, and one DD says makes exactly fails a sixth of the time.
That moves the break-even for games a long way (Implication 1).

## Expert play (bridge_deals_db)

All tables of FullBoards.csv with a contract and the dataset's own DD
tricks for that contract (963,010; nothing was solved for this part).
2,450 boards (0.25%) with |actual − DD| ≥ 5 are left out as data errors
(an undoubled slam "made" four over DD is a contract or deal on record
that does not match the play); with them the mean is +0.102.

| split | value | n | actual − DD | P(≥+1) | P(≤−1) | IMPs vs DD |
|---|---|---|---|---|---|---|
| contract | partscore | 363,281 | +0.155 ± 0.003 | 29.9% | 18.5% | +0.42 |
| | game | 536,293 | +0.064 ± 0.002 | 24.5% | 20.1% | +0.33 |
| | small slam | 55,515 | −0.069 ± 0.006 | 11.9% | 17.4% | −0.34 |
| | grand | 7,921 | −0.048 ± 0.011 | 5.2% | 8.8% | −0.52 |
| strain | NT | 275,425 | +0.178 ± 0.004 | 33.0% | 22.1% | +0.54 |
| | major | 516,939 | +0.050 ± 0.002 | 22.8% | 18.6% | +0.22 |
| | minor | 170,646 | +0.070 ± 0.004 | 22.3% | 16.6% | +0.27 |
| level | 1 | 69,433 | +0.303 ± 0.008 | 38.6% | 19.2% | +0.67 |
| | 2 | 146,800 | +0.142 ± 0.005 | 30.2% | 19.5% | +0.38 |
| | 3 | 315,390 | +0.125 ± 0.004 | 29.3% | 20.9% | +0.46 |
| | 4 | 294,494 | +0.020 ± 0.003 | 21.1% | 19.2% | +0.18 |
| | 5 | 73,457 | +0.053 ± 0.005 | 19.2% | 14.6% | +0.38 |
| doubled | undoubled | 888,008 | +0.081 ± 0.002 | 25.4% | 19.9% | +0.23 |
| | doubled | 74,082 | +0.201 ± 0.006 | 28.5% | 12.2% | +1.35 |
| auction | uncontested | 480,436 | +0.081 ± 0.003 | 25.9% | 20.7% | +0.21 |
| | competitive | 482,574 | +0.099 ± 0.002 | 25.3% | 17.8% | +0.43 |
| declarer | not vulnerable | 508,214 | +0.091 ± 0.002 | 25.6% | 19.2% | +0.29 |
| | vulnerable | 454,796 | +0.089 ± 0.003 | 25.6% | 19.4% | +0.35 |
| source | lovebridge | 461,641 | +0.099 ± 0.003 | 26.5% | 19.4% | +0.35 |
| | Vugraph | 237,108 | +0.095 ± 0.004 | 25.7% | 19.4% | +0.32 |
| | federations (EBL, USBF...) | 171,126 | +0.075 ± 0.004 | 24.4% | 18.9% | +0.27 |
| | Pavlicek | 69,638 | +0.063 ± 0.006 | 23.3% | 18.8% | +0.25 |
| event | top championships | 365,292 | +0.078 ± 0.003 | 24.6% | 18.8% | +0.29 |
| | other events | 464,009 | +0.096 ± 0.003 | 26.0% | 19.4% | +0.33 |
| | youth | 133,709 | +0.103 ± 0.005 | 27.1% | 19.9% | +0.37 |

(Competitive: both sides made a bid. Event tier from the event name:
world, European and US championships and trials against the rest.)

By contract and strain together: game in a major +0.020, game in NT
+0.139, game in a minor +0.044; partscores in NT +0.302. The better the
field, the smaller the bias (top championships +0.078, Pavlicek's
archive of top events +0.063), but it never reaches zero below slam.

**The mean hides regression to the mean.** By the DD result of the
contract played: DD makes with overtricks −0.218, makes exactly
+0.066, one short +0.238, two or more short +0.531. Real play is DD
plus noise in both directions; the noise is a little more often the
defence's than declarer's (25.6% against 19.3% of boards), and which
side of par a contract sits on decides which way the noise can count.
For the same reason **doubled contracts look better for declarer
(+0.201) only because they are mostly contracts DD sets**: within one
level and DD margin, the doubled boards run *below* the undoubled ones
(5-level, DD one short: +0.027 doubled, +0.106 undoubled). The paired
boards of the BEN-doubled study (same deal, contract and declarer,
doubled at one table only) show no trick lost to the double (−0.013 ±
0.021), so the two are pooled below.

## The Brill dailies

31,084 tables, 2026-10-08 to 2026-11-26, DD from the main checkout's
`.rbb-cache/dd.jsonl` (every deal present; nothing solved). In a Brill
daily the entrant sits South. When North-South declare, the entrant
plays both hands (in Rusty's seat BEN plays); when East-West declare, a
Brill robot declares against the entrant and a Brill robot North.
Humans are the 25 entrants with a median over 5 s a call; the rest are
robots by name.

| who | declares: actual − DD | n | defends (Brill declares) | n |
|---|---|---|---|---|
| BEN in Rusty's seat | +0.073 ± 0.059 | 951 | +0.184 ± 0.069 | 643 |
| BEN (own entry) | +0.065 ± 0.055 | 1,030 | +0.153 ± 0.075 | 567 |
| BBOBen | +0.103 ± 0.056 | 1,032 | +0.179 ± 0.073 | 559 |
| other robots | +0.047 ± 0.016 | 14,553 | +0.233 ± 0.021 | 8,044 |
| humans | +0.034 ± 0.040 | 2,374 | +0.205 ± 0.054 | 1,331 |
| all entrants | +0.051 ± 0.013 | 19,940 | +0.220 ± 0.018 | 11,144 |

- **The Brill robot is the stronger card player of each pair.** Against
  the Brill robots' defence, entrants (BEN included) declare only 0.05
  over DD; against an entrant and a Brill North in defence, the Brill
  robot declares 0.22 over. BEN's defence (0.15-0.18 given away, with a
  Brill partner) is a little better than the other robots' (0.23), but
  the intervals overlap.
- **BEN declares about as experts do** (+0.07 against +0.09), and the
  splits look the same: partscores +0.08, games +0.07, slams about 0;
  NT +0.17, majors +0.01.
- **Slams again run below DD** for every declarer (field −0.12 ± 0.05,
  971 small slams), and above it for the Brill declarer (+0.09, 319).
- **Doubled: the selection effect again** (field +0.31 doubled against
  +0.04 undoubled).
- One board is played at ~20 tables, so these intervals are too narrow,
  perhaps by a factor of two.

## Card by card: who makes the errors

`bridge-solver --play` (2.3.0) writes, for every card played, the DD
cost of each legal card against the best one at that turn. A played
card that costs n is n tricks given away by its side: declarer's or
dummy's card to declarer (declarer plays both hands), the opening lead
apart, every later defender's card to the defence. Per board, the
errors (cards costing ≥ 1) and the tricks given away, each side. Before
the lead DD + defence's tricks − declarer's = the DD value at the last
recorded card; the rest to the result is the claim.

**Samples.** 20,000 expert boards drawn at random (seed 1) from the
874,648 in bridge_deals_db with a play record of 8+ cards in play order
(125 more skipped as illegal records); all 31,083 Brill tables (30,599
analysed; the rest have no contract).

**Expert boards, tricks given away a board** (declarer / opening lead /
later defence; net = defence − declarer):

| split | value | n | declarer | lead | defence | net |
|---|---|---|---|---|---|---|
| all | | 20,000 | 0.602 | 0.227 | 0.472 | +0.098 |
| contract | partscore | 7,967 | 0.677 | 0.213 | 0.647 | +0.184 |
| | game | 10,858 | 0.578 | 0.246 | 0.384 | +0.052 |
| | small slam | 1,064 | 0.321 | 0.149 | 0.108 | −0.064 |
| | grand | 111 | 0.189 | 0.036 | 0.054 | −0.099 |
| strain | NT | 5,760 | 0.782 | 0.345 | 0.626 | +0.189 |
| | major | 10,698 | 0.539 | 0.182 | 0.410 | +0.053 |
| | minor | 3,542 | 0.497 | 0.171 | 0.410 | +0.084 |
| doubled | undoubled | 18,535 | 0.614 | 0.232 | 0.472 | +0.089 |
| | doubled | 1,465 | 0.441 | 0.167 | 0.477 | +0.203 |
| auction | uncontested | 9,933 | 0.641 | 0.262 | 0.484 | +0.105 |
| | competitive | 10,061 | 0.563 | 0.192 | 0.461 | +0.090 |
| declarer | not vulnerable | 10,572 | 0.594 | 0.227 | 0.473 | +0.105 |
| | vulnerable | 9,428 | 0.610 | 0.227 | 0.472 | +0.089 |
| event | top championships | 4,780 | 0.522 | 0.230 | 0.387 | +0.095 |
| | other events | 14,592 | 0.623 | 0.225 | 0.496 | +0.098 |
| source | Vugraph | 5,672 | 0.575 | 0.221 | 0.459 | +0.105 |
| | Pavlicek | 1,595 | 0.501 | 0.218 | 0.363 | +0.080 |

Intervals: about ±0.012 on "all", ±0.02 on the large cells, ±0.04 on
cells of 1,500, ±0.1 on grands. Errors per board run about 0.9 of the
tricks (most errors cost one trick).

- **The defence's edge over declarer exists only in partscores and
  NT**; in games the defence after the lead is much cleaner than
  declarer (0.38 against 0.58), and in slams the defence hardly errs
  at all (0.11), which is why slams run below DD.
- **Better players err less on both sides by about the same amount**
  (top championships: declarer −0.10, defence −0.11 against other
  events), so the net bias barely changes with the field.
- **A double makes declarer careful, not the defence careless**:
  doubled declarers give away 0.44 against 0.61, the defence the same
  0.47. The doubled boards' larger net is mostly declarer's.
- **Most errors come early**: three quarters of declarer's and four
  fifths of the defence's costs come in tricks 2-7 (claims cut the late
  tricks short, so this overstates it a little).

**Brill tables, tricks given away a board.** Entrant declaring (it
plays both hands) against the Brill robots' defence, and the Brill
robot declaring against the entrant (South) and a Brill robot (North):

| who | as declarer | Brill's lead / defence against it | n |
|---|---|---|---|
| BEN in Rusty's seat | **0.463 ± 0.048** | 0.205 / 0.330 | 951 |
| BEN (own entry) | 0.458 ± 0.045 | 0.208 / 0.316 | 1,030 |
| BBOBen | 0.428 ± 0.047 | 0.224 / 0.307 | 1,032 |
| other robots | 0.520 ± 0.014 | 0.222 / 0.342 | 14,219 |
| humans | 0.603 ± 0.037 | 0.241 / 0.392 | 2,369 |

| entrant defending | entrant's leads | entrant after the lead | Brill partner after the lead | Brill declarer | n |
|---|---|---|---|---|---|
| BEN in Rusty's seat | 0.241 ± 0.054 | **0.208 ± 0.038** | 0.148 | 0.411 | 643 |
| BEN (own entry) | 0.269 ± 0.062 | 0.182 ± 0.041 | 0.143 | 0.407 | 567 |
| BBOBen | 0.269 ± 0.065 | 0.159 ± 0.036 | 0.138 | 0.356 | 559 |
| other robots | 0.258 ± 0.016 | 0.264 ± 0.013 | 0.168 | 0.434 | 7,898 |
| humans | 0.278 ± 0.044 | 0.270 ± 0.030 | 0.183 | 0.504 | 1,331 |

(Leads: per board where that player led, about half. Humans' play is
recorded less often to the end, 44 cards on average.)

- **BEN is among the cleanest declarers** in the field (0.46, with
  BBOBen 0.43), well ahead of the other robots (0.52) and the humans
  (0.60). In defence it is behind the Brill robot (0.21 against 0.15
  after the lead) and level with BBOBen.
- **The opening lead costs everyone about a quarter of a trick**
  (0.20-0.28), robots and humans alike.
- **Experts look worse than the robots** (declarer 0.60), but the
  boards differ: real deals of all kinds and contracts experts chose,
  against the dailies' deals; compare within a source, not across.

## Implications

### 1. How far above DD should "bid it" move?

Contracts at the table against DD, expert play, undoubled:

| contract | DD one short: made | DD exact: made | DD two short: made |
|---|---|---|---|
| partscore | 36.7% | 83.0% | 13.3% |
| game | 32.6% | 83.8% | 14.8% |
| small slam | 20.8% | 86.6% | 6.4% |
| grand | 9.1% | 93.0% | 3.8% |

The value of bidding the contract instead of stopping one step lower
(game against the partscore one below, slam against game, grand
against small slam), both played for the same actual tricks, expert
play, IMPs a board and the head-to-head MP share (1 = always better):

| contract | DD one short: IMPs (at DD) | MP (at DD) | DD exact: IMPs (at DD) | MP (at DD) | break-even P(DD makes), IMP / MP (at DD) |
|---|---|---|---|---|---|
| game, not vul | −0.97 (−5.0) | 0.33 (0) | +4.30 (+6.0) | 0.84 (1) | **18% / 34%** (45% / 50%) |
| game, vul | −0.20 (−6.0) | 0.33 (0) | +7.49 (+10.0) | 0.84 (1) | **3% / 34%** (38% / 50%) |
| small slam, not vul | −5.61 (−10.7) | 0.21 (0) | +8.17 (+11.0) | 0.87 (1) | **41% / 44%** (49% / 50%) |
| small slam, vul | −6.80 (−12.7) | 0.21 (0) | +9.62 (+13.0) | 0.87 (1) | **41% / 44%** (49% / 50%) |
| grand, not vul | −9.19 (−14.0) | 0.10 (0) | +9.47 (+11.0) | 0.93 (1) | **49% / 49%** (56% / 50%) |
| grand, vul | −12.13 (−16.7) | 0.08 (0) | +11.10 (+13.0) | 0.93 (1) | **52% / 49%** (56% / 50%) |

(n: games ~50,000 and ~70,000 per cell, small slams 5,000-13,000,
grands 500-3,000. The break-even is the share of deals, among those
where DD says "makes exactly" or "one short", at which bidding and
stopping score the same.)

- **Games: bid the borderline ones.** At IMPs a vulnerable game DD says
  is one short costs only 0.2 IMPs against stopping in three, because a
  third of them make and the rest often go one down where the partscore
  also fails. The DD break-even of 38% for a vulnerable game falls to a
  few percent; not vulnerable from 45% to about 18%. At MP from 50% to
  about a third.
- **Slams: a little.** From 49% to 41% at IMPs, 44% at MP.
- **Grands: hardly.** 56% to about 50%.
- **Partscores: no.** Raising a partscore that makes at DD gains
  nothing at DD and loses 0.6-0.8 IMPs at the table (it sometimes
  fails); one DD says is one trick short still loses 2.3-3.0 IMPs.
  Competing one level higher pays only where the alternative is
  defending their contract, which this table does not score.
- **The caveat.** These are contracts experts chose to bid, so
  "DD one short" here is a contract experts judged worth bidding; a
  contract a robot bids by thresholds may be one short in a way that
  is easier to defend. The Brill field shows the same shape: entrants
  declaring a contract DD one short made 30% (BEN 30%), the Brill
  robot 35%.

### 2. Penalty doubles: the sacrifice-double study rescored

Their contract's tricks are redrawn as DD tricks plus the expert
distribution of actual − DD for the same level and DD margin (doubled
and undoubled boards pooled, the same draw for the pass and the double,
the expectation over 200 quantiles: no sampling noise). Positions,
features and variants are the study's (`dbl/sac` run at 98b6228).

| on top of the old branches | experts | BBA's auctions | Rusty 300k | Brill field |
|---|---|---|---|---|
| set rate of the positions, DD → with bias | 0.543 → 0.520 | 0.461 → 0.457 | 0.552 → 0.535 | 0.542 → 0.505 |
| current branch (three trumps) | +2,194 → **+1,609** | +17 → **−0** | +315 → +258 | +55 → +42 |
| three trumps, or 16 known | +6,135 → **+4,322** | +139 → +85 | +342 → +276 | +104 → +72 |
| four or a trump trick, or 16 known | +6,220 → **+4,429** | +180 → +123 | +295 → +237 | +119 → +85 |

(IMPs against passing; MP net falls by about the same share.)

- **The gains shrink by 20-35%, and the order of the variants holds**
  in every population. The recommendation stands; the current branch
  alone is worth nothing on BBA's auctions once the bias is in.
- **The set rate of the doubles falls 2-5 points** (experts' current
  branch 0.676 → 0.636).
- Using the doubled boards' own distribution for the double instead
  (`--branch split`) *raises* every gain, because doubled boards at a
  given DD margin run below undoubled ones. That is selection (a
  doubler holds what makes the contract hard), not a cost of the
  double, and the paired boards say the double costs nothing; the
  pooled figures are the honest ones.

### 3. Should the referee score at DD plus a bias?

**Yes, as a distribution, not a mean shift.** The mean (+0.09) is too
small to move most decisions; the spread around DD is what moves the
game and slam thresholds above. Concretely for ROADMAP 5.7a:

- Score each simulated deal at DD, then take the expectation over
  actual − DD drawn from the expert table by **contract level, DD
  margin and strain** (what `sac_rescore.py` does; the table is
  `dist_margin` in expert_delta.py's output, 7 levels × 8 margins).
- Use the same draw for the alternatives being compared (one deal, one
  play quality), so the comparison is not noisier than DD alone.
- Do not condition on doubled: within a DD margin the doubled boards'
  extra loss is selection.
- For BEN's tables the expert table is close enough (BEN declares
  +0.07, defends 0.15-0.18 with a Brill partner); for the Brill robots'
  declaring, use a slightly larger bias, or leave it, since we are
  never in their seat.

## Method and tools

`probes/declarer-dd/` (standard library only):

- `expert_delta.py`: the expert table and the value-of-bidding cells
  from FullBoards.csv (18 s).
- `brill_delta.py`: the Brill field by role and group, reusing
  brill_field.py's loading and grouping.
- `expert_play_pbn.py`, `brill_play_pbn.py`: samples with their play
  as PBN for `bridge-solver --play` (bridge-solver 2.3.0, the
  `[DoubleDummyPlay]` section: each card's cost against the best card
  at that turn). The expert PBN holds licence-less deals and stays in
  scratch.
- `play_errors.py`: per-card attribution from that section.
- `sac_rescore.py`: Implication 2.

## CPU

The per-card analysis covered 2.26 million positions (697,758 expert
cards, 1,557,800 Brill cards), with every legal card solved at each, by
`bridge-solver --play -j 4` under `cpu-gate.sh -c 4`: 825 s for the
expert sample and 1,284 s for the Brill tables, 2,109 s of gate time
(about 140 core-minutes; 0.16 s a board on one core). The job waited
2 h 38 min in the gate queue behind other sessions. Everything else
(the expert and Brill tables, the rescore) is single-core Python of
under a minute each, about 3 core-minutes in all. No deal was solved
from scratch for the net tables: bridge_deals_db carries its own DD
tricks and every Brill deal was in `.rbb-cache/dd.jsonl`.

## Where the data is thin

- **Slams and grands in the Brill field** (42 small slams in Rusty's
  seat, 2 grands) and every doubled cell there (16-43 boards).
- **Brill intervals are too narrow**: ~20 tables share each deal.
- **Expert selection.** Every expert figure is conditional on the
  contracts experts reached; a robot's borderline contracts may be
  worse placed.
- **A DD error is not always a mistake.** Many are guesses no
  single-dummy player could get right (the opening lead above all, and
  a two-way finesse). The per-card counts say who gives tricks away
  against perfect knowledge, not who plays worse.
- **Expert play records stop at the claim** (35 of 52 cards on
  average); late errors are undercounted, but the claims themselves
  cost only −0.008 a board.
- **Matchpoints.** 3,131 expert MP boards (+0.080 ± 0.034, like IMPs);
  the MP break-evens are head-to-head shares, not a field percentage.

## Sources

- Rick, 2026-12-05: the question, and per-card attribution with
  dummy's errors charged to declarer.
- bridge_deals_db v2.1, releases/current (no licence: internal
  measurement only, aggregates here, nothing of it committed).
- The Brill dailies field PBNs, 2026-10-08 to 2026-11-26.
- docs/reviews/2026-12-05-ben-play-doubled.md (paired doubled boards),
  docs/reviews/2026-12-05-sacrifice-double-features.md (positions and
  variants rescored), ROADMAP 5.7a (the referee).
