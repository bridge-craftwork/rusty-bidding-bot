# Sacrifice double: which conditions predict a set (2026-12-05)

Measurement only: no rule or engine change. Rick (2026-12-05): conditions
on doubles are set by double-dummy studies of whether they predict a set,
not by eye. This is the first such study, of the sacrifice double merged
today (pack `bottom-review`, 8e91878, notes 98b6228), and the first use of
the tool built for the next ones (`probes/tools/double_features.py`,
docs/TOOLS.md 4, "Setting a condition on a double").

## Recommendation

The rule under study is the third branch of the sacrifice double
(`sac_trumps`): passed round to the game bidder after their five-level
bid over our game, double with **three of their trumps, a quick trick,
their bid not artificial, and no ten-card major fit of ours shown**.

1. **Keep "a quick trick".** Below one quick trick the set rate is
   0.27-0.45 in the three large populations and doubling loses 1-4 IMPs
   a position. Dropping the condition costs about 900 of the branch's
   2,194 IMPs in the expert games, where the held-out choice is one
   quick trick on both halves.
2. **Keep "no ten-card major fit shown".** With ten trumps of ours
   shown, their bid is set less often and doubling loses in all four
   populations (P(set) 0.35-0.50; -0.6 to -2.4 IMPs a position).
   Moving the cut to nine trumps loses in every population; to eleven
   is flat or better only in self-play. "Ten in any suit" scores the
   same or better than "ten in a major".
3. **Three trumps: length is a weak predictor, trump tricks a strong
   one.** In the expert games and BBA's auctions three trumps are set
   little more often than one or two (expert 0.55 / 0.51 / 0.53; BBA
   0.51 / 0.43 / 0.48), and doubling them loses a little on average.
   Four trumps (expert 0.71, +2.6 IMPs a position) and a trump trick
   (an ace, a guarded king, Qxx, Jxxx: expert 0.64; two of them 0.90)
   predict the set in every population, self-play included.
4. **Add the balance as the auction shows it.** My HCP plus partner's
   shown floor (`we.hcp.min`) of **16 or more**, with a quick trick and
   no ten-card major fit, predicts the set whatever my trumps (expert
   0.64 at 16-19, 0.74 at 20+; BBA 0.57 / 0.79; Rusty 0.71 / 1.00).
   It is the largest gain found: on top of the old branches, expert
   +5,913 IMPs alone against the current branch's +2,194, BBA +175
   against +17, halves positive everywhere. The held-out threshold is
   14 in the expert games (chosen on either half, it gains on the
   other), 14-16 in BBA's; 16 is the conservative choice.

**What the main session should build**, each judged by the usual
doubling verdict (100k, halves) and the BEN check:

- **First: add the balance branch** (`sac_or_known16` in the config):
  double also with `we.hcp.min>=16`, a quick trick, no ten-card major
  fit, their bid not artificial, any trumps. It gains over the current
  rule in all four populations.
- **Second, separately: replace "three trumps" by "four trumps or a
  trump trick"** (`trick_or_known16` with the first). Better in the
  expert, BBA and Brill populations, slightly worse in self-play.

| on top of the old branches (old passes) | Rusty 300k | BBA's auctions | experts | Brill field |
|---|---|---|---|---|
| current branch (three trumps) | 75: +315 | 68: +17 (halves differ) | 1,309: +2,194 | 19: +55 |
| **three trumps, or 16 known** (first) | 101: **+342** | 157: +139 | 3,845: +6,135 | 45: +104 |
| **four or a trump trick, or 16 known** (both) | 90: +295 | 143: **+180** | 3,704: **+6,220** | 42: +119 |

(doubles: IMPs against passing, DD, static; halves agree in every cell
but the one marked.)

**Settled 2026-12-06** (docs/reviews/2026-12-06-sacrifice-double-brill.md):
keep three trumps as the alternative to 16 known; the robot losses
below were noise, but with the balance branch built, dropping the trump
condition loses in the experts and BBA beyond noise.

**What Rick must decide.** The trump-length condition is where the
populations disagree: in the expert games the best held-out choice is
*no trump condition at all* (any trumps, a quick trick, no ten-card
fit: +4,486), while in BBA's and Brill's auctions that loses (-24, -29)
and three or four trumps are needed. The recommendation keeps a trump
condition because Rusty's opponents in practice are robots. Also open:
their vulnerability (below), which halves the set rate in BBA's
auctions but not in self-play.

**Where the data is thin.** Rusty's sacrifices are weak: doubling
*every* one of them gains in self-play (+973 IMPs on 837 rule
positions in 300,000 deals), so self-play cannot separate the
conditions; nearly every variant gains there. The Brill field has 217
positions on few distinct boards (many entrants per board), so its
halves are not independent. The expert games (16,850 positions) and
BBA's auctions of the 100,000 deals (711) carry the verdicts; BBA's
711 give intervals of about ±0.04 on a set rate and ±40 IMPs on a
variant.

## Method

`probes/tools/double_features.py run probes/double-features-sacrifice.toml --out DIR`.

- **Positions.** Every call right after the opponents' bid, once our
  side has bid a game, their bid in a suit at the four level or higher.
  The **rule** group is the rule's exact position: passed round (LHO
  bid, partner and RHO passed), my last call a game (4H 4S 5C 5D 5H
  5S), their bid at the five level or higher. **Old passes** is the
  rule group where the two older branches (18+ HCP, or two trumps with
  an honour or two aces with 12+ or 20 known, and two quick tricks) do
  not double: the positions the new branch decides.
- **Populations.**
  - Rusty self-play: the 100,000 Pavlicek deals of the sacrifice-double
    base run (7e86657, NS 21GF-DEFAULT, EW 21GF-GIB), and 200,000 more
    deals bid at 98b6228 (`rpdd_sample.py --count 100000`, offsets 30
    and 60: no deal shared; `rbb bid-pbn --json`, same cards).
  - BBA's auctions of the same 100,000 deals (the reference auctions).
  - Expert team games, bridge_deals_db (IMP and BAM; 964,673 tables).
  - The Brill field (31,227 tables, every entrant and its Brills).
- **Reading.** `rbb call --batch --knowledge` at 98b6228 for every
  position: partner's shown floor, our shown fits, their shown fit,
  which calls were artificial, and the engine's own call. The tool's
  replica of the rule agrees with the engine's call at 98% of the rule
  positions (expert 16,546 of 16,850; the engine doubles 298 more
  through other rules).
- **Truth.** Their bid at its DD result, undoubled against doubled,
  scored at IMPs and at MP (+1 if the double scores better, -1 worse).
  Static: no redouble, no runout, no trick given away
  (docs/reviews/2026-12-05-ben-play-doubled.md: none by BEN; none in
  expert play). p does not enter (it is their chance of doubling us).
- **Check.** The static rescore of the current branch on the base
  100,000 deals is +115 IMPs on 24 doubles; the real run, with
  partner's pulls and the auctions played out, measured +106 on 24
  boards. The static figure is a fair proxy here.
- **Halves.** Even and odd boards (expert games: by deal, so both
  tables of a match fall in one half). A sweep's threshold chosen on
  one half is scored on the other.

## The positions

| | rule positions | set at DD | doubled at the table | double all |
|---|---|---|---|---|
| Rusty 300k | 837 | 60% | 21% | +973 IMPs |
| BBA's auctions | 711 | 53% | 23% | -221 |
| experts | 16,850 | 60% | 27% | +10,045 |
| Brill field | 217 | 56% | 24% | +36 |

In the old-passes group (what the new branch decides) doubling all is
+259 (Rusty), -649 (BBA), -3,097 (experts), -60 (Brill): a condition is
needed everywhere but in self-play.

**Bid on, as context.** Our strain one level up makes in 136 of 837
Rusty positions and 115 of 708 BBA ones; against the better of pass and
double it loses 4,529 and 2,289 IMPs. Bidding on is rarely right here.

## Feature tables (old passes)

Each cell: positions: P(set), mean IMPs if doubled, a position. With
n = 100 a P(set) is about ±0.10, with n = 1,000 ±0.03; the tool's
report has every interval.

**Trumps (doubler's length in their suit)**

| | Rusty 300k | BBA | experts | Brill |
|---|---|---|---|---|
| 0 | 46: 0.46, -0.8 | 94: 0.40, -1.8 | 1,722: 0.63, +0.6 | 28: 0.68, +0.4 |
| 1 | 159: 0.53, -0.3 | 178: 0.43, -1.7 | 5,026: 0.51, -0.7 | 37: 0.81, +2.4 |
| 2 | 218: 0.50, -0.3 | 166: 0.48, -1.0 | 3,817: 0.53, -0.4 | 100: 0.38, -1.8 |
| 3 | 178: 0.56, +0.4 | 96: 0.51, -0.5 | 1,919: 0.55, -0.3 | 5: 0.20, -2.8 |
| 4+ | 111: 0.71, +3.2 | 28: 0.57, +1.1 | 592: 0.71, +2.6 | 20: 0.75, +1.7 |

**Trump tricks** (A; K with one more; Q with two; J with three)

| | Rusty 300k | BBA | experts | Brill |
|---|---|---|---|---|
| 0 | 525: 0.51, -0.3 | 481: 0.44, -1.5 | 11,316: 0.53, -0.5 | 150: 0.46, -0.9 |
| 1 | 159: 0.64, +1.8 | 79: 0.59, +0.9 | 1,635: 0.64, +1.0 | 27: 0.78, +1.3 |
| 2+ | 28: 0.86, +5.4 | 2: 1.00, +12.0 | 125: 0.90, +6.0 | 13: 1.00, +3.5 |

**Quick tricks** (Culbertson, as the engine counts them)

| | Rusty 300k | BBA | experts | Brill |
|---|---|---|---|---|
| 0 | 76: 0.37, -2.5 | 52: 0.35, -2.8 | 1,013: 0.27, -3.5 | 3: 0.67, -0.3 |
| ½ | 107: 0.41, -1.1 | 61: 0.36, -2.2 | 1,199: 0.41, -2.0 | 3: 0.67, -0.3 |
| 1 | 200: 0.55, +0.1 | 142: 0.41, -2.0 | 3,016: 0.50, -0.9 | 25: 0.36, +0.0 |
| 1½ | 142: 0.61, +1.3 | 124: 0.48, -0.8 | 2,737: 0.60, +0.5 | 37: 0.81, +2.2 |
| 2-2½ | 178: 0.66, +2.0 | 162: 0.56, +0.1 | 4,549: 0.62, +0.7 | 93: 0.33, -2.7 |
| 3+ | 9: 0.67, +0.4 | 21: 0.52, -0.2 | 562: 0.66, +1.6 | 29: 1.00, +4.0 |

**Defensive tricks** (side-suit quick tricks plus trump tricks)

| | Rusty 300k | BBA | experts | Brill |
|---|---|---|---|---|
| <1 | 126: 0.33, -2.8 | 104: 0.34, -2.7 | 1,951: 0.33, -2.9 | 3: 0.67, +0.3 |
| 1-1½ | 332: 0.53, -0.0 | 253: 0.43, -1.6 | 5,521: 0.53, -0.4 | 52: 0.63, +0.9 |
| 2-2½ | 232: 0.68, +2.4 | 183: 0.56, +0.2 | 4,880: 0.62, +0.7 | 97: 0.31, -2.5 |
| 3+ | 22: 0.73, +2.2 | 22: 0.55, -0.1 | 724: 0.69, +2.1 | 38: 1.00, +3.5 |

**HCP**

| | Rusty 300k | BBA | experts | Brill |
|---|---|---|---|---|
| <6 | 127: 0.41, -1.5 | 101: 0.30, -3.2 | 1,873: 0.36, -2.5 | 11: 0.55, +0.6 |
| 6-8 | 318: 0.55, +0.3 | 188: 0.45, -1.5 | 4,251: 0.52, -0.5 | 43: 0.60, +0.8 |
| 9-11 | 222: 0.61, +1.2 | 205: 0.55, +0.0 | 4,954: 0.61, +0.6 | 112: 0.44, -1.4 |
| 12-14 | 41: 0.66, +1.9 | 58: 0.47, -0.9 | 1,712: 0.59, +0.3 | 5: 0.60, -0.4 |
| 15-17 | 4: 0.75, +0.8 | 10: 0.50, +0.1 | 286: 0.64, +1.0 | 19: 1.00, +3.0 |

**Known balance: my HCP plus partner's shown floor**

| | Rusty 300k | BBA | experts | Brill |
|---|---|---|---|---|
| <12 | 305: 0.46, -0.9 | 142: 0.35, -2.9 | 3,535: 0.43, -1.7 | 66: 0.23, -2.6 |
| 12-15 | 286: 0.58, +0.8 | 221: 0.41, -1.9 | 4,660: 0.50, -0.9 | 83: 0.60, -0.5 |
| 16-19 | 113: 0.71, +2.3 | 166: 0.57, +0.4 | 3,475: 0.64, +1.1 | 32: 1.00, +4.5 |
| 20+ | 8: 1.00, +5.8 | 33: 0.79, +3.4 | 1,406: 0.74, +2.4 | 9: 0.67, +0.9 |

The real (hidden) combined HCP behind it is the strongest predictor of
all, as expected: under 17 the set rate is 0.16-0.36 everywhere, at
20-22 0.66-0.92. What the auction shows of it is the usable part.

**Our shown fit** (my length plus partner's shown floor, our strain)

| | Rusty 300k | BBA | experts | Brill |
|---|---|---|---|---|
| ≤8 | 157: 0.65, +1.6 | 147: 0.56, +0.1 | 5,327: 0.59, +0.4 | 98: 0.46, -0.8 |
| 9 | 143: 0.61, +1.8 | 142: 0.58, +0.2 | 2,788: 0.57, +0.0 | 32: 1.00, +3.0 |
| 10 | 309: 0.50, -0.4 | 190: 0.39, -2.1 | 2,890: 0.52, -0.5 | 44: 0.39, -1.6 |
| 11+ | 103: 0.47, -1.1 | 83: 0.25, -3.8 | 2,071: 0.41, -1.9 | 16: 0.56, -0.4 |

**Vulnerability**

| | Rusty 300k | BBA | experts | Brill |
|---|---|---|---|---|
| equal | 390: 0.55, +0.3 | 288: 0.45, -1.2 | 6,002: 0.53, -0.4 | 74: 0.34, -2.1 |
| they vulnerable, we not | 210: 0.55, +0.6 | 160: 0.32, -2.8 | 4,160: 0.47, -1.1 | 95: 0.61, +0.3 |
| we vulnerable, they not | 112: 0.58, +0.2 | 114: 0.68, +1.2 | 2,914: 0.67, +1.4 | 21: 0.95, +3.2 |

BBA and the experts sacrifice at unfavourable vulnerability only with
better hands, which are set less often (0.32, 0.47); Rusty's sacrifices
do not change with the vulnerability. Excluding it from the new branch
keeps the experts' gain with a third fewer doubles (+2,296 on 855) and
lifts BBA's (+66, halves differ), but costs in self-play (+230 against
+315). A question for Rick, not built.

**Other features, little or no signal.**
- *Their shown fit* (7, 8, 9+): no consistent direction.
- *The level*: the six level is set less often than the five (expert
  0.46 against 0.56, BBA 0.31 against 0.47, Rusty 0.50 against 0.56);
  a doubled slam sacrifice that makes is expensive.
- *My length in our suit*: shortness (0-2) is set more often in the
  experts (0.68-0.81, n = 510); too rare elsewhere to use.
- *Their bid artificial*: 9 of 13,076 expert positions, none
  elsewhere. The condition is harmless and untested.
- *Partner bid at all*: no signal beyond partner's shown floor.

## Variants (old passes: what the new branch adds)

Doubles: IMPs against passing (even / odd halves where they matter).
The rule-group tables, MP figures, sweeps and 95% intervals are in the
tool's report. At MP (P(better) − P(worse)) every variant gains in
every population except "two trumps" in Brill (-5): the doubled make
costs no more than the set gains, so the conditions matter less than
at IMPs (dropping the trump condition gains at MP even in BBA's
auctions, +26, while it loses 24 IMPs).

| variant | Rusty 300k | BBA | experts | Brill |
|---|---|---|---|---|
| current: 3 trumps, a QT, no 10-card major | 75: +315 (+172/+143) | 68: +17 (+35/-18) | 1,309: +2,194 (+1,179/+1,015) | 19: +55 |
| drop the trump condition | 154: +374 | 254: -24 (+60/-84) | 6,693: +4,486 (+2,717/+1,769) | 135: -29 |
| two trumps | 126: +382 | 154: +3 (+69/-66) | 3,348: +2,918 | 93: -101 |
| four trumps | 35: +190 | 14: +55 | 302: +1,168 | 15: +62 |
| drop the quick trick | 126: +358 | 85: +27 (+31/-4) | 1,740: +1,282 | 20: +48 |
| two quick tricks | 15: +65 | 20: +22 | 466: +1,147 | 9: +18 |
| half a quick trick | 104: +394 | 79: +38 | 1,526: +1,992 | 19: +55 |
| drop the ten-card fit | 175: +414 | 100: -16 | 1,870: +2,193 | 24: +27 |
| nine-card fit instead | 25: +86 | 46: +6 | 958: +1,532 | 9: +29 |
| ten in any suit | 74: +313 | 53: +51 | 1,101: +2,140 | 19: +55 |
| current, 8+ HCP | 39: +176 | 45: +69 | 987: +2,194 | 12: +42 |
| current, not they vulnerable | 57: +230 | 50: +66 | 855: +2,296 | 12: +42 |
| a trump trick (any length) | 46: +235 | 46: +87 (+69/+18) | 981: +1,886 | 15: +62 |
| four or a trump trick | 55: +272 | 50: +86 (+69/+17) | 1,107: +2,114 | 15: +62 |
| three or a trump trick | 82: +341 | 84: +23 (+44/-21) | 1,720: +2,566 | 19: +55 |
| 16 known (any trumps) | 49: +111 | 111: +175 (+144/+31) | 3,076: +5,913 (+3,449/+2,464) | 29: +73 |
| three trumps, or 14 known | 106: +374 | 196: +136 | 4,807: +6,141 | 75: +138 |
| **three trumps, or 16 known** | 101: **+342** (+168/+174) | 157: +139 (+135/+4) | 3,845: +6,135 (+3,587/+2,548) | 45: +104 |
| **four or a trump trick, or 16 known** | 90: +295 (+156/+139) | 143: **+180** (+162/+18) | 3,704: **+6,220** (+3,723/+2,497) | 42: +119 |

**Held-out sweeps** (threshold chosen on one half, scored on the other;
old passes):

- *Trumps ≥ t*: experts choose 0 on both halves (+1,769 / +2,717 on
  the other half); BBA 2 then 4 (-66 / +39); Brill 4 and 3; Rusty 1
  and 2. The populations disagree (recommendation 3 and "What Rick
  must decide").
- *Quick tricks ≥ t*: experts choose 1 on both halves (+1,015 /
  +1,179); BBA 1½ on both (+7 / +62); Rusty 0 and ½.
- *Our shown major fit < t*: experts 11 and 10; BBA 9 and 11; Rusty
  99 and 11. Ten is the middle; nine loses everywhere.
- *Known balance ≥ t* (a quick trick, no ten-card fit): experts 14 on
  both halves (+2,593 / +3,551); BBA 16 and 14 (+31 / +111); Brill 16
  and 12; Rusty 12 and 10 (self-play gains at any threshold).
- *HCP on top of the current branch*: experts 8 and 0; BBA 8 and 10;
  Rusty 0 on both. No HCP floor is needed once the trick conditions
  hold.

## Caveats

- **Static rescore.** No runout or redouble; partner's pull after the
  DSI double is not modelled. The 100k check (+115 static against +106
  played) says it is close for this rule.
- **Our reading of other bidders.** The known balance and our shown fit
  come from our engine reading BBA's, Brill's and the experts' calls on
  our cards. Where our reading of a call is wrong, so is the feature.
  The experts' partners show values Rusty's partners do not: the
  balance branch fires in 3,076 of 13,076 expert positions and 49 of
  712 of Rusty's (the notes' "20 known in 2 of 61").
- **Expert positions are not Rusty's.** The experts reach these
  positions by their own auctions (their pass may be forcing, their
  sacrifices sounder). They are the best sample of real sacrificers we
  have, not of Rusty's opponents.
- **Brill field:** one board is played by many entrants, so its 217
  positions are perhaps 60 independent deals.
- **BEN:** the notes' BEN check (two boards, +4) remains the only
  head-to-head figure; each recommended variant needs its own.

## CPU

About 30 CPU-minutes, most of the wall time spent waiting behind other
sessions' jobs at the gate: Rusty bidding the 200,000 extra deals (2 ×
~5 min on 6 cores), the engine's knowledge of 145,000 positions (~10
min on 4 cores), the bridge_deals_db and Brill extracts (~4 min); each
report runs in under 20 s. A third 100,000-deal batch was dropped when
the gate stayed busy; it would have added about 280 Rusty positions,
and self-play cannot settle the open question anyway.

## Sources

- Pack 98b6228 (`penalty-doubles.bid`, `sac_trumps`; notes "Their
  five-level bid over my game: three trumps").
- Rick, 2026-12-05: conditions on doubles are set by DD feature studies.
- 100,000 random deals, base run 7e86657 (the sacrifice-double
  session's `sacdbl-runs/base.json`); 200,000 more Pavlicek deals (rpdd
  library, offsets 30 and 60), bid by `rbb bid-pbn` at 98b6228.
- bridge_deals_db v2.1 team games (no licence; internal measurement
  only; aggregate numbers here, nothing of it committed).
- The Brill dailies field PBNs (2026-10-08 to 2026-12-04).
- docs/reviews/2026-12-05-doubling-headroom.md (the same lesson at all
  levels: hand-specific trump tricks, not frequency cells),
  docs/reviews/2026-12-05-ben-play-doubled.md (no tip-off).
