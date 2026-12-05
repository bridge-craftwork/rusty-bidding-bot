# Penalty-double headroom in the Brill dailies (2026-12-05)

This is a measurement only: no rule or engine change. Rick (2026-12-05): the
robots double far less than experts do, so better penalty doubling is a
near-term way for Rusty to beat the other bots. This is the first look at the
size of that prize, and the first pilot of the simulation family (ROADMAP 5.6,
TOOLS 4).

**Data.** The Brill field PBNs from 2026-10-08 to 2026-12-04: 1,854 boards
scored at double dummy (DD) and 38,305 tables. Declare-only events were
skipped, and so were 59 tables with an incomplete deal or no contract. Every
deal has a DD table. Every entrant sits South, with three Brills around it.

**Groups.**
- **Rusty.**
- **The 17 regular robots:** at least 1,000 boards, not slow.
- **Humans:** 29 entrants with a median over 5 s a call (brill_field's flag),
  pooled.
- **Other robots:** the 11 smaller robot entrants, MortyAI among them, pooled.

**Tools** (both committed with this review):
- `probes/tools/doubling_headroom.py` covers sections 1 to 5.
- `probes/tools/doubling_sim_pilot.py` runs the pilot in section 6.

## Method

- **Chance:** East-West declared, the contract was above par
  (`brill_field.above_par`), and it went down at DD.
- **Who could double.** In an undoubled contract both North and South always
  get a call after the final bid. What differs is who decides last:
  - West made the final bid: North passes, East passes, and South is in the
    pass-out seat, so **South decides last**.
  - East made the final bid: South is in the direct seat and **North (Brill)
    decides last**.
- **Event scoring.** A table's NS score is turned into event units the way
  brill_field scores tables, against the board's other tables held fixed:
  cross-IMPs in IMP events, MP% in MP events. "A board" means a board that
  group played in that scoring form.
- **Oracle.** Each undoubled chance is rescored doubled at the DD result, and
  the gain is measured in event units.
- **Trick give-away, a sensitivity check only.** The same rescoring with
  declarer making one more trick than DD when doubled.
  - Rick ruled (2026-12-05) that there is no adjustment unless the robot's
    card play uses the double.
  - bridge_deals_db shows no measurable give-away. On 7,023 same-deal pairs
    (same contract and declarer, doubled at one table and undoubled at the
    other), declarer's actual-minus-DD tricks differ by -0.013 ± 0.021.
  - Without pairing, doubled declarers do *worse* against DD than undoubled
    ones: +0.08 against +0.26 tricks at one down. That is defenders choosing
    to double when the defence is easy, not a tip-off.
- **Realistic.** The cells are simple features South sees:
  - auction type (`doubling_model.features`);
  - level band;
  - declarer vulnerable or not;
  - South's HCP: 0-7, 8-11 or 12+.

  The policy doubles every undoubled East-West contract in a chosen cell. A
  failing contract gains and a making one costs. A cell is chosen when its net
  gain is positive on **every entrant's tables of the other half of the days**
  (alternate days), and the policy is scored on the group's tables of this
  half. Every entrant plays the same deals, so choosing on "the other entrants"
  of the same days would leak. A first version did that, and it showed
  +0.19 IMP/bd for Rusty, all of it the leak.

## 1-2. Chances and doubling rates

Rates are on the chances. "X made" is the share of East-West contracts that
make which North-South doubled. "Cost" is the total those doubles cost in
event units (IMPs or MP%).

| group | tables | chances | NS X | by S | by N | undoubled | S last | N last | X made | cost IMP / MP% |
|---|---|---|---|---|---|---|---|---|---|---|
| **Rusty** | 1,854 | 267 | **9.0%** | **3.0%** | 6.0% | 243 | 118 | 125 | 3.8% (16) | -30.6 / -344 |
| BBA | 1,854 | 235 | 14.5% | 8.1% | 6.4% | 201 | 96 | 105 | 3.1% | -35.4 / -177 |
| BridgeBaron | 1,854 | 238 | 17.6% | 10.9% | 6.7% | 196 | 97 | 99 | 3.2% | -29.8 / -293 |
| BEN | 1,854 | 222 | 12.6% | 5.4% | 7.2% | 194 | 96 | 98 | 2.3% | -21.9 / -193 |
| Brill | 1,854 | 238 | 12.2% | 5.9% | 6.3% | 209 | 96 | 113 | 1.2% | -10.6 / -146 |
| BBOBen | 1,854 | 235 | 14.9% | 8.5% | 6.4% | 200 | 95 | 105 | 3.0% | -31.1 / -257 |
| WBridge5 | 1,854 | 216 | 16.2% | 7.9% | 8.3% | 181 | 92 | 89 | 5.1% | -46.6 / -376 |
| RoboBridge | 1,850 | 229 | 21.8% | 14.8% | 7.0% | 179 | 89 | 90 | 4.9% | -73.5 / -202 |
| BRL | 1,854 | 232 | 22.8% | 11.2% | 11.6% | 179 | 92 | 87 | 4.6% | -62.8 / -266 |
| Pidgin | 1,216 | 166 | 27.1% | 12.0% | 15.1% | 121 | 58 | 63 | 4.8% | -28.5 / -153 |
| humans (29) | 4,965 | 611 | 14.7% | 8.3% | 6.4% | 521 | 254 | 267 | 2.9% | -97.2 / -355 |
| **all** | 38,305 | 4,870 | **14.7%** | 7.2% | 7.5% | 4,155 | 1,999 | 2,156 | 3.3% | |

The other regulars fall in the same range: Lia, PowerShark, MicroBridge,
QPlus, DownTwo and Thorvald double 12-15%, and RaysBridgeGame and Meadowlark
8-9%. The full table is in the tool's output.

**Rusty as South almost never doubles.** It doubles 3.0% of the chances
against 7.2% for the field's Souths and 11-15% for BridgeBaron, RoboBridge and
BRL. The 6.0% that Rusty's tables do get comes from Brill as North. At the
same time Rusty doubles making contracts as often as the field (3.8% against
3.3%). So Rusty is not just under-doubling: it picks its doubles badly.

## 3. Headroom

### The oracle

The oracle doubles every undoubled chance: an upper bound, never reachable.

| | Rusty IMP | Rusty MP | field mean IMP | field mean MP |
|---|---|---|---|---|
| total | 463 IMPs on 926 boards | 5,379 MP% points on 928 boards | 8,249 on 19,634 | 85,434 on 18,671 |
| **per board** | **+0.50 IMP** | **+5.8 MP%** | +0.42 IMP | +4.6 MP% |
| South decides last | +0.21 | +2.9 | | |
| North (Brill) decides last | +0.29 | +2.9 | | |
| with every failing contract, par or not | +0.60 | +6.8 | | |
| sensitivity: +1 trick to declarer when doubled | -0.86 | -2.5 | -0.75 | -2.6 |

- **Rusty's oracle is larger than the field's** because Rusty leaves more
  chances undoubled: 243 against a median of about 195.
- **Only the South-last half is Rusty's own decision.** In the North-last
  half, Rusty can only double directly, before Brill.
- **With the trick given away the oracle turns negative.** One-down contracts
  become doubled makes. This is why the give-away matters so much in the
  simulation's sensitivity check, even though bridge_deals_db finds no
  give-away.
- **The largest single gains are all at MP,** worth 60 to 95 MP% each. They
  are mostly their sacrifices and 2-level part scores left undoubled for
  +100 or +150 where doubling gives +300 to +500. Typical boards: 2S by W
  down 2 in a sacrifice auction (100 -> 300, +94 MP%), and 2H by W down 1
  uncontested (100 -> 200, +87 MP%). The tool's JSON lists every board
  (`rusty_chances`).

### Realistic: cells of simple features, chosen on the other half of the days

Net gain a board on the group's own tables. "Blanket" doubles every undoubled
East-West contract.

| group | IMP: doubles (fail/make) | IMP net/bd | MP: doubles (fail/make) | MP net/bd | blanket IMP / MP |
|---|---|---|---|---|---|
| **Rusty** | 91 (48/43) | **-0.08** | 132 (70/62) | **+0.38%** | -1.03 / -2.9% |
| BBA | 78 (42/36) | -0.05 | 115 (57/58) | -0.11% | -0.88 / -3.8% |
| Brill | 70 (31/39) | -0.14 | 120 (59/61) | -0.07% | -1.11 / -3.5% |
| BEN | 71 (32/39) | -0.13 | 119 (61/58) | -0.06% | -1.02 / -4.0% |
| humans | 183 (78/105) | -0.14 | 247 (127/120) | -0.15% | -1.07 / -3.3% |

**Simple features do not find profitable doubles.** Out of sample, at IMPs
every group loses or breaks even. At MP the result is noise around zero: the groups range
from -1.7% to +1.3%, and Rusty's +0.38% sits inside that range.

Inside a cell, failing and making contracts look alike to these features. The
headroom is real, but reaching it needs hand-specific judgment (trump tricks,
where the high cards sit), not a looser threshold on HCP and auction type.
This agrees with BIDDING-MODEL 3.17: double on trump tricks, not on frequency.

## 4. Rusty against the best doublers

**Doubling value** compares each table with the same contract undoubled: what
North-South's doubles of East-West's contracts earned, per board.

| | Rusty | Brill | BBA | BridgeBaron | BEN | RoboBridge | Pidgin | humans |
|---|---|---|---|---|---|---|---|---|
| IMP | **+0.048** | +0.114 | +0.086 | +0.092 | +0.093 | +0.049 | +0.153 | +0.075 |
| MP% | **+0.17** | +0.33 | +0.56 | +0.73 | +0.38 | +1.01 | +0.67 | +0.61 |

**Paired** (Rusty minus each entrant, DD IMPs a board on shared boards, all
events), with both tables' North-South doubles removed:

| rival | total | without doubles | **doubling part** | share of the gap |
|---|---|---|---|---|
| BridgeBaron | -0.179 | -0.094 | **-0.084** | 47% |
| BBA | -0.228 | -0.158 | -0.070 | 31% |
| RoboBridge | -0.168 | -0.104 | -0.064 | 38% |
| Brill | -0.492 | -0.437 | -0.056 | 11% |
| BEN | -0.358 | -0.316 | -0.042 | 12% |
| WBridge5 | -0.249 | -0.214 | -0.035 | 14% |
| BBOBen | -0.533 | -0.502 | -0.032 | 6% |
| Pidgin | +0.799 | +0.926 | -0.127 | |

Rusty loses 0.03 to 0.13 IMPs a board on doubling to 14 of the 17 regulars.
Against the best doubler, BridgeBaron, doubling is about half the gap. Against
Brill, BEN and BBOBen it is a tenth or less: there the gap is in the bidding.
Matching BridgeBaron's doubling would gain about +0.08 IMP a board, a sixth of
the oracle's +0.50.

## 5. Against the experts, by auction type

Doubling rate on the chances. The expert column is the IMP tables of
bridge_deals_db v2.1, with the same definition: down at DD, above par, doubled
by the defenders. The robots are the 17 regulars and the other robots,
pooled.

| auction type | Rusty | robots | Brill-field humans | experts (IMP) |
|---|---|---|---|---|
| **all** | **9.0%** (267) | 15.1% (3,992) | 14.7% (611) | **18.0%** (295,509) |
| uncontested | 3.9% (76) | 3.1% | 5.2% | 3.3% |
| competitive | **5.5%** (55) | 13.9% | 13.3% | 13.8% |
| pushed | 11.1% (36) | 8.7% | 12.6% | 8.3% |
| balancing | 0.0% (8) | 7.1% | 13.6% | 8.3% |
| sacrifice | **15.8%** (76) | 37.5% (923) | 36.9% | **46.5%** |
| penalty-oriented | 20.0% (5) | 26.8% | 18.8% | 44.3% |
| doubled only | 9.1% (11) | 6.1% | 7.5% | 11.9% |

- **The robots already match the experts outside sacrifices.** Uncontested,
  competitive, pushed and balancing rates are within a point or two of the
  experts'.
- **Rusty is far below both in two places.** It doubles their sacrifices at
  15.8%, against 37.5% for the robots and 46.5% for the experts. It doubles
  competitive part scores at 5.5%, against about 14%.
- **The sacrifice cell is the clearest target:**
  - 76 of Rusty's 267 chances fall in it;
  - the robots double it 2.4 times as often as Rusty;
  - it was also the experts' top gap in the 2026-11-30 review.
- The 2026-11-28 review found that Rusty's double of a sacrifice over our game
  loses in this field. These numbers say that is a question of *which*
  sacrifices to double, not whether to double them.

## 6. Simulation pilot: can simulation catch these doubles?

**Positions.** All of Rusty's South-last undoubled positions in the period:
- 118 failing above-par chances, all of them (fewer than the 200 the brief
  allowed);
- 185 making contracts, all of them, sampled by auction type and band to match
  (fewer than 200 exist);
- 3 positions accepted fewer than 20 deals and were dropped, leaving 300.

**Method.**
- South's hand, the auction up to South's pass-out call, and the two
  candidates: their contract undoubled and doubled.
- The script is sim_script.py's: each other seat is conditioned on the
  knowledge view (`explain-auction`, card 21GF-GIB for every seat).
- N=100 deals, DD by dealer3.
- **IMP decision:** double when the mean `imps(doubled - undoubled)` > 0.
- **MP decision:** double when P(doubled scores better) - P(worse) > 0.
- `--p` is not relevant here: it is the opponents' chance of doubling *our*
  failing contract.

**Main result (no trick adjustment).** Hit = failing contracts the simulation
doubles. False alarm = making contracts it doubles. Gain and cost are the
real (DD) outcomes in event units.

| form | failing | **hit** | gain | making | **false alarm** | cost | net | net a board |
|---|---|---|---|---|---|---|---|---|
| IMP | 55 | **58%** (32) | +122.6 IMPs | 92 | **33%** (30) | -193.8 | -71.2 | -0.077 IMP |
| MP | 61 | **52%** (32) | +1,236 MP% | 92 | **33%** (30) | -1,450 | -214 | -0.23% |

The mean simulated chance that the contract fails is 0.61 on the failing
positions and 0.45 on the making ones (IMP; MP 0.58 against 0.41). The
simulation separates the two, but weakly.

**With a margin.** These thresholds were chosen in sample over a handful of
tries, so read them as an upper bound:

| form | threshold | hit | false alarm | net | net a board |
|---|---|---|---|---|---|
| IMP | imps > +2 | 45% (25/55) | 18% (17/92) | -26.6 | -0.029 |
| MP | P(better) - P(worse) > 0.4 | 34% (21/61) | 10% (9/92) | +415 | +0.45% |
| MP | > 0.6 | 28% (17/61) | 4% (4/92) | **+499** | **+0.54%** |

**Sensitivity: +1 trick when doubled.**
- IMP: hit 18%, false alarm 11%, net -99.6.
- MP: hit 20%, false alarm 1%, net +29.

The adjustment makes the simulation far more cautious, and still does not
make the IMP double pay.

**What it says.**
- **At MP, simulation can already catch some doubles at a conservative
  threshold.** It gains about half a percent a board on Rusty's tables, a
  tenth of the South-last oracle (2.9%).
- **At IMPs it cannot yet.** About a third of the making contracts look like
  doubles to it, and doubled makes cost more than sets gain, which is Rick's
  lopsided-risk point.
- **The likely cause is the knowledge view's per-suit ranges** (sim_script's
  known limitation). The opponents' hands are dealt from independent suit
  ranges without the relations between them, so many dealt hands are weaker or
  worse fitting than the auction allows, and their contracts fail more often
  in the simulation than at the table. Making contracts show a simulated
  P(down) of 0.45.
- **Next step:** tighten the conditions with the PBS fragments for the
  opponents' calls (`--fragment`), or with a check that the dealt hands bid
  the auction (ROADMAP 5.6 Phase B), and rerun this pilot as the yardstick.

### 6a. Re-run with the `shown` conditions (2026-12-05)

**What changed.** `sim_script.py --conditions shown` (now the default)
deals each seat from its `shown` list in `explain-auction --json`: the
`shows` of its calls and the `!(...)` of every alternative it passed over,
parsed and written as dealer3. The per-suit ranges stay in as a
pre-filter. Of the 16,565 clauses in these 303 positions, 16,562 were
translated whole. The other 3 use `wasted_hcp` and were dropped, leaving
the ranges for those clauses.

**Check on 1D openings** (21GF-GIB, 20,000 hands each):

| | 3 | 4 | 5 | 6 | 7+ | longer clubs | 5-card major | bal 15-17 |
|---|---|---|---|---|---|---|---|---|
| ranges | 39% | 35% | 19% | 6% | 2% | 23% | 21% | 11% |
| **shown** | 4% | 34% | 38% | 20% | 4% | 0 | 1% (with 6+ D) | 0 |
| PBS `oneDiamond` | 4% | 40% | 32% | 18% | 5% | 0 | 1% | 0 |

**Pilot re-run:** the same 303 positions, N=100, plain DD, seed 1.
`--conditions ranges` reproduces section 6 exactly. With `shown`, 15
positions dealt fewer than 20 hands and were rerun on the ranges; 3
stayed thin and were dropped, as before.

| form | threshold | hit (ranges -> shown) | false alarm | net a board |
|---|---|---|---|---|
| IMP | > 0 | 58% -> 55% (30/55) | 33% -> **25%** (23/92) | -0.077 -> -0.026 IMP |
| IMP | > +2 | 45% -> 35% | 18% -> 16% | -0.029 -> -0.026 |
| MP | > 0 | 52% -> **61%** (37/61) | 33% -> **21%** (19/92) | -0.23% -> **+0.74%** |
| MP | > 0.4 | 34% -> 41% | 10% -> **2%** (2/92) | +0.45% -> **+0.96%** |
| MP | > 0.6 | 28% -> 30% | 4% -> 2% | +0.54% -> +0.66% |

The +1 trick check: IMP net -0.090 a board (was -0.108), MP +0.08% (was
+0.03%).

- **Making contracts now go down in 40% of the samples (IMP; was 45%)
  and 34% at MP (was 41%).** Failing ones go down in 57% and 60%. The gap
  widened from 16 points to 17 at IMP and from 17 to 26 at MP.
- **At MP the simulation now pays at any threshold.** At 0.4 it catches
  two fifths of the failing contracts for 2 false alarms in 92: about a
  third of the South-last oracle (2.9%).
- **At IMPs it still does not.** A quarter of the making contracts still
  look like doubles.
- **The new limit is our reading of Brill's calls, not the translation.**
  The real opponents' hands meet every seat's condition in only 115 of
  303 positions with `shown`, against 185 with the ranges. Examples: a
  9-count 5-4 in the minors passes in first seat, where 21GF-GIB reads the
  pass as denying a minor two-suiter; a takeout double with four spades.
  The samples exclude the real hand there. Brill's card is not 21GF-GIB,
  so the next step is the opponents' own card, or announced meanings
  (`--meanings`), before tuning thresholds.
- **Time per decision:** 1.6 s mean with `shown`, against 1.0 s with the
  ranges. Each decision includes explain (~0.25 s), 100 DD deals on 4
  cores, and the reruns. Acceptance is lower: 1D alone accepts 11%,
  against 34% with the ranges. In all, 492 s wall-clock and 705 s user
  for the 303 positions.

### 6b. Reading the other three seats as Brill (2026-12-05)

**What changed.**
- `sim_script.py --ew-card` and `doubling_sim_pilot.py --card/--ew-card`
  read each side with its own card. In the dailies Rusty plays the Brill
  card too, so `--card Brill` reads all four seats as Brill.
- `doubling_sim_pilot.py --notes` hears each opponent's `[Note]` from the
  field PBN (Brill's explanation of its call) as its announced meaning
  (`--meanings`, heard by South; partner's are never read). `clean_note`
  drops the example deal (`Board: n, Hand: ...`), the `[...]` formula,
  `{tags}`, the default's boilerplate and `NOT (...)` partnership totals.
- Every record now has `excluded_by`: for each seat whose real hand misses
  its condition, the first call after which the condition excludes it,
  with the rule, explanation and the clauses the hand fails. `--report`
  groups them and prints each threshold's hit, false alarm and net a
  board (926 IMP boards, 928 MP boards, as in section 3).

**Runs.** The same 303 positions, N=100, plain DD, seed 1, `shown`
conditions, falling back to the ranges below 20 deals. The 21GF-GIB
column was rerun with the new pilot and reproduces 6a exactly.

| | 21GF-GIB (6a) | Brill card | Brill card + notes |
|---|---|---|---|
| real hands meet every seat's condition | 115 | **116** | 109 |
| by seat W / N / E | 191 / 268 / 199 | 191 / 265 / 201 | 189 / 265 / 197 |
| dealt < 20 (rerun on ranges) | 15 | 17 | 19 |
| still thin, dropped | 3 | 3 | 7 |
| IMP > 0: hit / false alarm / net a board | 55% / 25% / -0.026 | 53% / 27% / -0.049 | 49% / 21% / **-0.006** |
| IMP > +2 | 35% / 16% / -0.026 | 35% / 16% / -0.032 | 34% / 13% / -0.004 |
| MP > 0 | 61% / 21% / +0.74% | 61% / 20% / +0.80% | 59% / 19% / +0.72% |
| MP > 0.4 | 41% / 2% / +0.96% | 43% / 2% / **+1.01%** | 38% / 3% / +0.83% |
| MP > 0.6 | 30% / 2% / +0.66% | 30% / 2% / +0.67% | 28% / 3% / +0.56% |

(With notes, 7 thin positions drop out: 53 failing and 89 making at IMP,
61 and 93 at MP.) The +1 trick check: IMP -0.099 / -0.061 a board, MP
+0.08% in both.

**What it says.**
- **The Brill card changes almost nothing.** 116 positions fit against
  115; the decisions move by a board or two. The engine's reading of a
  call is mostly its rule, and the Brill card shares the base rules with
  21GF-GIB: what excludes the real hands is how those rules read Brill's
  calls, not the card's settings.
- **Brill's notes make the fit worse (109).** Of 1,049 opponents' notes
  heard, 263 agree with our reading, 97 narrow it, 9 replace it, 17
  describe a call no rule reads; 662 say nothing the parser reads.
  Against the Brill card alone, the notes exclude 12 real seats and let in 6. Some are Brill's
  explanation not matching its own hand ("Nat, Inv, 10-12" with 9 HCP,
  "10+ hcp, 3+ S" with less). Some are misreads by `meanings::parse`:
  "Shapely game raise: 4+ trumps, exactly 6 losers, under 10 HCP" is
  read as `hcp=10` and replaces the rule's reading (a parser bug for the
  main session); "Asking for majors, or a single-suited minor slam try,
  Smolen ..." narrows Stayman to `!balanced`.
- **The IMP decision is now close to even** with notes (-0.006 a board at
  > 0, -0.004 at > 2), mostly by fewer false alarms; within noise of the
  Brill-card run. The MP decision stays profitable at every threshold,
  best at 0.4 with the Brill card alone (+1.01% a board).
- **Every one of the 17 positions that dealt fewer than 20 hands (Brill
  card) also excludes a real hand**: the thin deals and the misfits are
  the same reading gaps, below.

**The calls that still exclude the real hands** (Brill card, 252 seats in
187 positions). The call that first excludes the hand is the seat's own
in 250 of them: a pass in 64, a bid in 175, a double in 11. In 56 only
a passed-over alternative (`!(...)`) excludes the hand; in the rest it
is what the call shows. The tail is long: 164 rules. By kind:

1. **Passes read as denying a bid Brill would not make (64 seats).**
   "No opening bid" (15): `Pass` with AK7532.T843.5.T3 excluded by the
   denied weak two (Brill passes a 6-4 with a side major); a 10-count with
   five diamonds (T8.762.AQT76.KQ5). "No overcall" (8): 9.KQ9.8743.KJ984 over 1H (denied
   Unusual/two-suiter); AQJ63.T72.632.T9 over 1C-1H (denied 1S overcall).
   "No further bid" (8): a pass denying a competitive raise to the
   three-level with a fit (the total-tricks rule).
2. **Opener's rebids (47 seats, `base/rebids.bid`).** A five-card suit
   rebid read as six ("Rebids hearts: six or more", 1H-P-1S-2D-2H with five);
   "Minimum, no fit" passes read as `!(H>=6, suit_points<=15)` or capped
   at 15 HCP; jump rebids and 2NT/3NT rebids outside our HCP windows;
   new-suit rebids read as 4+.
3. **Raises and new suits after interference or a double (44 seats,
   `after-interference.bid`, `advances.bid`).** Brill raises 1D-(1S)-2D
   with four; raises 1C-(1D)-3C with T65.85.964.AK964 (five clubs, 7
   HCP, flat; we read six, at most 5 HCP, unbalanced); bids
   Pass-1C-X-1D with four hearts (we read no four-card major).
4. **Competing to play by the Law (11 seats, `total-tricks.bid`).** 3S
   in 1S-X-2S-3C-P-P-3S read as five spades (Brill has three); 4D over a
   double read as five diamonds. The rule counts our fit from lengths
   Brill does not hold.
5. **Responses and responder's rebids below our floors (41 seats,
   `responses.bid`, `responder-rebids.bid`).** 1H-P-1S with J764.54.64.KT975
   (4 HCP; we read 6+); "Weak: 6+ spades" (1H-1S-1NT-2S with five);
   "Invitational: 11-12" with 10; 4H preempt raise with 4 HCP. Brill's
   openings are also lighter than ours (5 seats: 1C with a flat 11, or
   10 with six clubs).

These are reading gaps for the main session: the rules' floors and the
alternatives a pass denies, as Brill plays them. Fixing them in the
rules changes our own bidding too, so they belong in the Brill card's
treatments or in a separate reading of the robots' calls (ROADMAP 5.5),
not in the base rules.

**Time:** about 1.7 s a decision; 510 s wall-clock a run on 4 cores, two
runs (Brill card, Brill card + notes) plus the 21GF-GIB baseline.

## Caveats

- **The DD rescore is static.** A double is assumed to stand: no redouble, no
  runout, and DD play. Section 3's sensitivity row shows how much the result
  turns on the play. bridge_deals_db says the double tips off no trick on
  average.
- **The other tables are held fixed** when one table is rescored. MP% and
  cross-IMPs depend on the field of the day.
- **Small samples:**
  - Rusty has 267 chances, 118 of them South-last;
  - the pilot has 55 and 61 failing positions per form;
  - the paired doubling parts have no confidence interval here.
- **The expert benchmark** pools every declarer side, while the Brill figures
  are East-West contracts only. The experts' auction types use the same
  classifier.
- **One card for every seat in the pilot:** 21GF-GIB for the Brill opponents'
  knowledge, as brill_replay assumes (sections 6 and 6a); section 6b reads
  every seat with the Brill card, which changes little.

## CPU

About 10 CPU-minutes in all:
- the pilot: 475 s user and 36 s system, about 5 minutes wall-clock on 4
  cores;
- the bridge_deals_db extract and the give-away check: about 3 minutes;
- the headroom runs: under 10 s each.

Most of the wall-clock time was waiting for the cpu-gate behind other jobs.

## Sources

- **Brill dailies field PBNs**, 2026-10-08 to 2026-12-04: the brill-daily
  launchd clone's `.rbb-cache/brill/`.
- **DD:** the main checkout's `.rbb-cache/dd.jsonl`.
- **bridge_deals_db v2.1** (no licence; internal measurement only; nothing
  from it committed).
- **Rick's rulings, 2026-12-05:** the double's trick give-away is not adjusted
  unless the robot's play uses it; IMP and MP are reported separately.
- docs/reviews/2026-11-28-doubling.md and 2026-11-30-expert-doubling.md.
