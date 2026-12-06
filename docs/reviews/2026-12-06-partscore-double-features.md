# Competitive part-score doubles: which conditions predict a set (2026-12-06)

Measurement only: no rule or engine change. Rick (2026-12-05): conditions
on doubles are set by double-dummy studies of whether they predict a set,
not by eye. This is the second such study, after the sacrifice double
(docs/reviews/2026-12-05-sacrifice-double-features.md, the model for this
one), with the same tool (`probes/tools/double_features.py`, docs/TOOLS.md 4)
and the config `probes/double-features-partscore.toml`. Background: in the
doubling-headroom review (2026-12-05, section 5) competitive part scores
are the second-largest doubling gap. Rusty doubles 5.5% of the failing
above-par ones, experts 13.8%.

## Recommendation

The rule under study is `penalty-doubles.bid` at rules number 37: the
first block (`pen_suit` with `fit_pen` for the majors, at priority -6), and
the `expert_dbl` part-score branches (`e2`, `e2b`) and the trump stack. The
IMP and MP verdicts differ, as Rick expected, so the conditions should
depend on the scoring.

**What the main session should build.** Judge each step by the usual
doubling verdict (100k, halves) and the BEN check, at IMPs and at MP
separately.

1. **Both scorings: the first block's own test should win over the bid
   the engine makes instead.** On 1,663 Rusty positions (3,084 expert, 708
   BBA, 278 Brill) the first block's test holds (20 known with four trumps,
   21 with three, 22, or good trumps with 17), but the engine bids at a
   higher priority. The bid comes from rebids.bid, responder-rebids.bid,
   after-interference.bid or strong-openings.bid. A double there gains in
   every population at both scorings:
   - IMPs: Rusty +3,752, experts +5,960, BBA +404, Brill +320, Rusty
     against local Brill +1,249;
   - MP against a par field: +211, +408, +50, +41, +98.

   **The exception:** keep the bid where it is a competitive raise
   (total-tricks.bid) or an advance of partner's overcall (advances.bid).
   There the double loses at IMPs: experts -1,041, BBA -454, against
   local Brill -196, Rusty -37.
   This is a priority change, not a new condition.
2. **IMPs only: at their three-level vulnerable, a penalty double needs
   four trumps, two trump tricks or three quick tricks.** The engine's
   doubles there without any of the three lose:
   - BBA -777 IMPs on 212 doubles (halves -384 / -393);
   - experts -1,606 on 629 (-921 / -685);
   - Brill -91;
   - Rusty +95, flat;
   - against local Brill +187 ± 219 (halves +172 / +15): there the
     doubles gain, as in self-play.

   At MP the same doubles are even or better (MP vs par +0, +8, +9, +49),
   so keep them at MP. The held-out choice of the quick-trick count is 3
   in the expert games (both halves) and 3 or 4 in BBA's auctions. At MP
   it is 0 to 2: no condition. This step is the one where Rusty's real
   opponents (local Brill) side with self-play, not with BBA and the
   experts; see "What Rick must decide".
3. **IMPs only, small: also double with good trumps (four with two of
   the top three, or three of the top five) and 14 known, except at their
   two-level vulnerable.** On its own it gains in all four populations:
   +259 / +258 / +1,462 / +191 IMPs, and +380 against local Brill, halves
   agreeing. On top of steps 1
   and 2 it adds little (experts +180, BBA +29, Rusty -176). The held-out
   threshold is 14 in the expert games (both halves), 14 or 16 in BBA's,
   17 in self-play, and 16 against local Brill. Build it last, or not at
   all.
4. **IMPs only: at their two-level vulnerable, step 1's new doubles and
   step 3 stay out.** Their two-level vulnerable contract is where IMPs
   and MP part most. A doubled make costs 470-670 against 110, and a set
   gains only 100 against 200.
   - With 22 known and the engine passing: experts -1,210 IMPs, BBA -296,
     but MP vs par +92 and +19.
   - With good trumps and 14 known: -69 / -198 IMPs.
   - At MP the +200 beats the field's part scores (Rick's point), so the
     double belongs in the MP rule.

| the rule's domain: doubles, IMPs (even / odd); MP vs par field | Rusty 200k | BBA's auctions | experts (1 deal in 4) | Brill field | Rusty vs local Brill |
|---|---|---|---|---|---|
| current (the engine's penalty doubles) | 3,032: +6,508 (+3,291 / +3,217); +493 | 1,486: +270 (+1 / +269); +145 | 4,692: +5,222 (+2,664 / +2,558); +521 | 503: +231 (-273 / +504); -10 | 1,653: +4,388 (+2,419 / +1,969); +298 |
| **IMP rule** (steps 1-4) | 3,937: **+9,023** (+4,561 / +4,462); +538 | 1,746: **+1,578** (+679 / +899); +173 | 6,118: **+13,124** (+6,808 / +6,316); +786 | 611: **+478** (+219 / +259); -12 | 2,063: **+5,236** (+2,844 / +2,392); +323 |
| **MP rule** (step 1 at any vulnerability) | 4,526: +10,260; **+704** (+357 / +347) | 2,025: +674; **+194** (+96 / +98) | 7,214: +11,182; **+929** (+482 / +446) | 765: +551; **+32** (+14 / +18) | 2,305: +5,637; **+395** (+212 / +182) |

Against the current rule:
- **IMP rule:** Rusty +2,515 IMPs, BBA +1,308, experts +7,902, Brill
  +247, against local Brill +848. Halves agree
  everywhere. Per table that is about +0.013 IMP a board
  in self-play and +0.03 in the expert games.
- **MP rule:** MP vs par Rusty +211, BBA +49, experts +408, Brill +42,
  local Brill +97.
- **Share of the sets doubled:**
  - Rusty 8.2% (current), 11.5% (IMP rule), 12.7% (MP rule);
  - experts 9.4% / 14.1% / 15.9%;
  - BBA 6.5% / 8.9% / 9.5%.

  The making contracts doubled rise from 1.4% to 1.9% and 2.1% (Rusty),
  and from 2.9% to 3.5% and 4.5% (experts).

**Loosenings that lose.** Each was tested where the engine passes:
- two trump tricks with any balance;
- defensive tricks ≥ 4;
- shortness in partner's suit with four trumps;
- three trumps with 20 known;
- five trumps alone.

Each loses at IMPs in BBA's auctions and in self-play, and all but five
trumps lose in the expert games. At MP, three trumps with 20 known is
mixed on top of the MP rule (MP vs par +72, -12, +23, +44, and local
Brill +108 on its own, with a held-out threshold of 18-20). BBA dissents,
so it is not recommended yet; it is the next MP candidate.

**What Rick must decide.**
- Whether the doubling conditions may depend on the scoring. Steps 2 to
  4 are IMP-only; the MP rule is step 1 alone. The engine has the scoring
  (`call --batch` passes it); the rule files would need a term for it if
  none exists.
- Step 1 is a priority change: the double outranks natural rebids but not
  fit raises and advances. Whether to express it as priority, or as a
  condition on the competing rebids, is a design choice.
- Step 2 (narrowing at their 3-level vulnerable) is backed by BBA's
  auctions, the experts and the Brill field (-777, -1,606, -91 IMPs for
  the doubles it drops). Self-play (+95) and Rusty against local Brill
  (+187 ± 219) say those doubles gain. The method's rule (expert and BBA
  agree in sign) says build it. Against today's actual opponents it costs
  a little, inside the noise. Rick's call.

**Where the data is thin.**
- The Brill field: 10,957 positions on perhaps 1,800 distinct boards (many
  entrants a board), so its halves are not independent. Its current-rule
  figure already differs between halves.
- Step 3's addition: a few hundred doubles in each population.
- The expert games are a one-deal-in-four sample (`sample = 4`; 83,748
  positions in the rule's domain). Running all four quarters is about 1.5
  hours of gate time.
- Rusty against local Brill (the 100k match of bdcf3db, Rusty's seats
  only, 39,458 positions in the rule's domain) landed while this was being
  written. It is in the summary rows and steps above, not in the feature
  tables below. Its deal-clustered intervals are within 10% of the plain
  ones.

## Method

`probes/tools/double_features.py run probes/double-features-partscore.toml --out DIR`.

- **Positions.** Every call right after their bid, in these positions:
  - both sides have bid, and our side has not bid game;
  - their bid is a suit at the two or three level;
  - I am direct (RHO bid) or balancing (passed round to me);
  - not a runout from our redouble, or from a double of ours partner left
    in.

  The **rule's domain** (`rule`) narrows this to positions where a penalty
  double can be meant, as the rule reads it:
  - their suit natural: their shown fit 4+, partner and I shown 2 or fewer;
  - not over partner's notrump opening;
  - not responder's first call (there the double is negative);
  - settled: passed round to me, or their fit of 7+ shown.

  **rule_free** keeps the positions where the engine makes no double of
  any kind with this hand, so a penalty double can be added there; not
  negative, support, responsive or reopening.
- **Populations.**
  - Rusty self-play, 200,000 Pavlicek deals: the sacrifice study's base
    run (7e86657), and 100,000 more (offset 30, bid at 98b6228); NS
    21GF-DEFAULT, EW 21GF-GIB.
  - BBA's auctions of the first 100,000 deals.
  - Expert team games from bridge_deals_db: one deal in four, 235,602
    positions of 944,373. Both tables of a match fall in one half.
  - The Brill field: 31,227 tables.
  - Rusty (21GF-GIB) against local Brill on the 100k Random_Pavlicek_21GF
    deals, both tables, Rusty's seats (`match` source, bdcf3db).
- **Reading.** `rbb call --batch --knowledge` with the rules compiled into
  rusty main (rules number 37, pack b93508a), on 488,687 distinct
  positions. It gives partner's shown floor, the fits shown, artificial
  calls, and the engine's own call and rule for this hand. "Current" is
  the engine's penalty double, not a replica. A replica of the first block
  alone agrees with it in about half the positions: the engine also
  doubles through the expert_dbl branches, and loses doubles to
  higher-priority bids (step 1).
- **Truth.** Their bid at its DD result, undoubled against doubled, at
  IMPs. At MP two ways:
  - **pairwise:** +1 if the double scores better, -1 if worse. This is
    P(set) - P(make), and blind to vulnerability.
  - **against a par field** (new in the tool): each score against the
    deal's DD par as the one other table, 1 above, 1/2 equal, 0 below.
    The double's value is the difference. +200 beats their +110 part
    score and +100 does not, so it sees Rick's vulnerability point.

  The MP verdicts here use the par field. Static: no redouble, no runout,
  no trick given away.
- **Halves.** Even and odd boards. For the expert sample the halves come
  from md5 of the deal, because the crc32 sample would otherwise
  correlate with the crc32 halves; the tool now does this itself. A
  sweep's threshold chosen on one half is scored on the other.

## The positions

| the rule's domain | Rusty 200k | BBA | experts | Brill |
|---|---|---|---|---|
| positions | 82,020 | 46,170 | 83,748 | 10,957 |
| set at DD | 34% | 33% | 42% | 41% |
| doubling all, IMPs a position | -5.3 | -5.4 | -4.0 | -4.3 |
| current rule doubles | 3.7% | 3.2% | 5.6% | 4.6% |

Doubling everything loses about 5 IMPs a position everywhere. These
positions are mostly sound part scores, and the condition is everything.
Experts' opponents are set more often (42% against 33%): human
competition is pushier than the robots', which is part of why experts
double more.

**Who wins the call** where the first block's test holds and the engine
bids instead. Positions, IMPs and MP vs par if it had doubled:

| the engine's call from | positions | IMPs | MP vs par |
|---|---|---|---|
| responder-rebids.bid | 1,492 | +4,204 | +287 |
| rebids.bid | 1,271 | +1,800 | +114 |
| after-interference.bid | 1,028 | +2,171 | +161 |
| strong-openings.bid | 372 | +2,270 | +104 |
| total-tricks.bid (competitive raise) | 631 | -641 | +48 |
| advances.bid | 285 | -900 | +4 |

## Feature tables

Each cell gives positions, P(set), mean undertricks, IMPs if doubled a
position, and MP vs par a position. The group is `all` (every natural
position) unless marked. With n = 1,000 a P(set) is about ±0.03; the
tool's report has every interval.

**Seat**

| | Rusty 200k | BBA | experts | Brill |
|---|---|---|---|---|
| balancing | 40,928: 0.37, 0.61, -4.6, -0.22 | 21,329: 0.37, 0.56, -4.7, -0.22 | 33,406: 0.46, 0.75, -3.3, -0.14 | 4,847: 0.43, 0.64, -3.8, -0.20 |
| direct | 80,417: 0.31, 0.51, -5.5, -0.27 | 46,619: 0.31, 0.48, -5.7, -0.27 | 99,050: 0.39, 0.69, -4.3, -0.20 | 10,827: 0.36, 0.56, -4.9, -0.26 |

**Level and their vulnerability** (rule_free)

| | Rusty 200k | BBA | experts | Brill |
|---|---|---|---|---|
| 2, not vul | 17,889: 0.29, 0.45, -5.0, -0.26 | 9,616: 0.27, 0.40, -5.3, -0.28 | 17,132: 0.35, 0.57, -4.2, -0.21 | 2,038: 0.30, 0.50, -4.7, -0.28 |
| 2, vul | 17,104: 0.28, 0.44, -6.4, -0.24 | 8,976: 0.26, 0.37, -6.9, -0.26 | 16,270: 0.32, 0.50, -5.9, -0.20 | 2,429: 0.34, 0.46, -5.7, -0.26 |
| 3, not vul | 22,115: 0.36, 0.56, -4.9, -0.29 | 13,493: 0.38, 0.57, -4.6, -0.27 | 23,942: 0.48, 0.80, -3.0, -0.17 | 3,056: 0.47, 0.72, -3.4, -0.26 |
| 3, vul | 19,754: 0.34, 0.52, -6.4, -0.26 | 11,276: 0.33, 0.47, -6.6, -0.28 | 20,031: 0.41, 0.65, -5.0, -0.19 | 2,620: 0.44, 0.62, -5.0, -0.24 |

Their vulnerable contracts are set a little less often, and cost 1.5
IMPs a position more to double. At MP vs par the vulnerable cells are no
worse, the same or better. This is the IMP/MP split behind steps 2 and 4.

**The engine's current doubles by cell** (IMPs; MP vs par):

| | Rusty 200k | BBA | experts | Brill |
|---|---|---|---|---|
| 2nv direct / balancing | +51 / +1,707; +17 / +91 | +106 / +322; +13 / +22 | +655 / +1,509; +50 / +100 | +188 / +38 |
| 2v direct / balancing | +103 / +1,727; +19 / +149 | -37 / +179; +8 / +34 | +391 / +449; +38 / +72 | +41 / -308 |
| 3nv direct / balancing | +1,008 / +910; +46 / +51 | +73 / +130; +15 / +30 | +1,953 / +664; +98 / +60 | +22 / +61 |
| 3v direct / balancing | +404 / +598; +66 / +54 | **-456 / -47**; -0 / +22 | **-28 / -371**; +79 / +26 | -8 / +197 |

The 3v losses are the doubles of 20-23 known with three trumps or fewer,
and fewer than three quick tricks. With four trumps, two trump tricks
(+1.6 to +2.9 IMPs a double) or three quick tricks they gain everywhere,
except Brill's small two-trump-trick cell (35 doubles).

**Doubler's trumps** (rule_free)

| | Rusty 200k | BBA | experts | Brill |
|---|---|---|---|---|
| 0 | 3,540: 0.35, 0.57, -5.3, -0.17 | 1,806: 0.40, 0.63, -4.3, -0.10 | 2,765: 0.49, 0.80, -3.0, -0.06 | 320: 0.50, 0.83, -3.3, +0.03 |
| 1 | 17,044: 0.31, 0.47, -6.0, -0.25 | 9,375: 0.32, 0.46, -5.8, -0.24 | 15,924: 0.40, 0.62, -4.5, -0.16 | 2,122: 0.41, 0.59, -4.3, -0.18 |
| 2 | 28,531: 0.28, 0.43, -6.3, -0.31 | 16,402: 0.28, 0.39, -6.4, -0.31 | 28,553: 0.35, 0.55, -5.2, -0.24 | 3,745: 0.34, 0.49, -5.7, -0.35 |
| 3 | 20,678: 0.33, 0.50, -5.4, -0.27 | 11,879: 0.32, 0.45, -5.8, -0.29 | 21,787: 0.39, 0.63, -4.5, -0.20 | 2,901: 0.38, 0.58, -4.8, -0.31 |
| 4 | 6,302: 0.45, 0.76, -3.3, -0.17 | 3,574: 0.44, 0.68, -3.7, -0.19 | 7,396: 0.52, 0.90, -2.2, -0.12 | 964: 0.56, 0.83, -1.9, -0.05 |
| 5+ | 767: 0.63, 1.20, +0.1, -0.09 | 325: 0.62, 1.13, -0.3, -0.13 | 950: 0.73, 1.96, +3.1, -0.00 | 91: 0.79, 1.25, +1.1, +0.07 |

Two trumps is the worst holding, and a void the best of the short ones:
with a void, partner holds their trumps. Length alone does not pay before
five.

**Trump tricks** (A; K with one more; Q with two; J with three) and
**good trumps** (all)

| | Rusty 200k | BBA | experts | Brill |
|---|---|---|---|---|
| 0 tricks | 76,491: 0.28, 0.43, -6.1, -0.29 | 42,798: 0.29, 0.42, -6.1, -0.29 | 80,530: 0.35, 0.57, -5.0, -0.22 | 9,565: 0.32, 0.48, -5.7, -0.29 |
| 1 | 36,981: 0.38, 0.64, -4.2, -0.21 | 20,929: 0.37, 0.57, -4.7, -0.23 | 42,517: 0.45, 0.81, -3.2, -0.15 | 5,267: 0.44, 0.71, -3.4, -0.19 |
| 2+ | 7,873: 0.59, 1.13, -0.6, -0.04 | 4,221: 0.56, 0.99, -1.4, -0.07 | 9,409: 0.63, 1.38, +0.4, +0.01 | 842: 0.71, 1.12, +0.4, -0.00 |
| good trumps | 2,828: 0.69, 1.42, +1.4, +0.04 | 1,517: 0.68, 1.31, +0.9, +0.03 | 3,621: 0.73, 1.80, +2.6, +0.08 | 380: 0.84, 1.36, +2.1, +0.10 |

Good trumps is the one hand feature that gains on its own in every
population. Two trump tricks alone does not.

**Quick tricks** and **defensive tricks** (all)

| quick tricks | Rusty 200k | BBA | experts | Brill |
|---|---|---|---|---|
| <½ | 8,416: 0.16, 0.23, -8.2, -0.48 | 4,566: 0.15, 0.21, -8.4, -0.49 | 8,418: 0.20, 0.33, -7.7, -0.45 | 1,115: 0.14, 0.19, -8.7, -0.54 |
| 1-1½ | 34,808: 0.30, 0.47, -5.8, -0.28 | 20,805: 0.30, 0.45, -5.9, -0.28 | 40,149: 0.36, 0.60, -4.8, -0.23 | 4,947: 0.34, 0.50, -5.1, -0.26 |
| 2-2½ | 40,767: 0.33, 0.53, -5.2, -0.25 | 22,978: 0.35, 0.53, -5.1, -0.24 | 44,599: 0.42, 0.72, -3.8, -0.16 | 4,821: 0.41, 0.61, -4.3, -0.25 |
| 3+ | 27,322: 0.45, 0.81, -2.9, -0.10 | 13,854: 0.44, 0.71, -3.4, -0.12 | 28,763: 0.54, 1.02, -1.5, -0.03 | 3,537: 0.50, 0.86, -2.6, -0.09 |

Defensive tricks (side quick tricks plus trump tricks) at 4+: 0.55-0.73
set, -1.4 to +1.3 IMPs a position. Not enough alone, as "defensive tricks
≥ 4" shows.

**HCP and the known balance** (my HCP plus partner's shown floor;
rule_free)

| known | Rusty 200k | BBA | experts | Brill |
|---|---|---|---|---|
| <14 | 25,518: 0.22, 0.33, -7.3, -0.42 | 16,142: 0.24, 0.35, -7.0, -0.40 | 23,693: 0.29, 0.46, -6.2, -0.34 | 3,298: 0.27, 0.39, -6.8, -0.43 |
| 14-16 | 24,113: 0.30, 0.44, -6.0, -0.29 | 13,293: 0.30, 0.43, -5.9, -0.28 | 22,130: 0.37, 0.59, -4.8, -0.22 | 2,961: 0.35, 0.53, -4.8, -0.29 |
| 17-19 | 20,422: 0.39, 0.60, -4.6, -0.15 | 10,348: 0.39, 0.57, -4.6, -0.14 | 21,696: 0.46, 0.73, -3.5, -0.10 | 2,772: 0.48, 0.69, -3.6, -0.15 |
| 20-21 | 5,173: 0.53, 0.89, -2.1, +0.02 | 2,864: 0.49, 0.74, -3.1, -0.02 | 7,009: 0.56, 0.92, -1.9, +0.01 | 831: 0.68, 1.07, -0.2, +0.08 |
| 22-23 | 1,202: 0.70, 1.38, +1.0, +0.13 | 540: 0.57, 0.96, -1.5, +0.04 | 1,757: 0.64, 1.19, -0.3, +0.09 | 143: 0.88, 1.14, +1.9, +0.40 |
| 24+ | 434: 0.82, 1.86, +3.4, +0.15 | 174: 0.75, 1.51, +1.7, +0.08 | 1,090: 0.78, 1.74, +2.8, +0.16 | 138: 0.49, 1.08, -2.6, -0.18 |

Known balance is the strongest visible predictor. At MP it pays from 20
known; at IMPs from 22-24, unless the trumps are good. The real combined
HCP behind it separates more sharply (set under 17: 0.07-0.11; 26+:
0.86-0.89), and what the auction shows of it is the usable part.

**Our fit, their fit, partner** (all)
- *Our longest shown fit:* 7 cards or fewer are set 0.34-0.43. With 9
  shown it is 0.26-0.36, and with 10+ 0.18-0.32, doubling at -6 to -8
  IMPs a position. A fit of ours is offence, not defence.
- *Their shown fit:* 8 is the worst (0.27-0.35). With 9+ shown (pushed to
  the three level on a nine-card fit) it rises to 0.40-0.57: the losing
  trick count does not save them.
- *Bidder's shown length:* 6+ is set more (0.38-0.50) than 5.
- *My length in partner's suit:* a void 0.53-0.84 and a singleton
  0.43-0.52, against 0.29-0.38 with three or more. But "short with four
  trumps" loses where the engine passes. The shortness travels with the
  shape that bids, not defends.
- *Partner:* partner having bid adds 0.02-0.06 to P(set), a takeout
  double by partner 0.05-0.11, and our side's opening 0.07-0.16. All of
  them work through partner's shown floor, already in the known balance.

## Caveats

- **Static rescore, and direct seats are not the end.** In the direct
  seat LHO and partner still call after my double or pass, so the static
  "their bid, doubled or not" is only a proxy. The IMP rule gains in both
  seats:
  - balancing: Rusty +1,261 over the current rule, BBA +676, experts
    +3,033;
  - direct: +1,254, +632, +4,869.

  The 100k replay is the test (the sacrifice study's static +115 against
  the played +106 is the precedent).
- **Our reading of other bidders.** The known balance and the fits come
  from our engine reading BBA's, the experts' and Brill's calls on our
  cards.
- **Experts' positions are not Rusty's.** Their opponents compete more,
  and lighter (42% set against 33%).
- **The engine's call is for this hand.** Step 1 (who wins the call) is
  read from the engine's choice for the doubler's actual hand. A priority
  change affects exactly those hands, but the replay must confirm that
  nothing else moves.

## Tool changes (probes/tools/double_features.py)

- The position records how the auction stands:
  - who opened, whether partner did;
  - responder's first call, partner's notrump opening, partner's double;
  - a runout from our double or redouble;
  - whether their bid became the final contract.
- New features:
  - the trump honours count (`t_top5`) and `good_trumps`;
  - partner's suit and my length in it;
  - partner's and my shown length in their suit, the bidder's shown
    length;
  - the cell `lv_vul`, and the seat.
- The engine's own call carries its rule and its kind (`rusty_x_kind`:
  penalty, negative, support, responsive, reopening). `rusty_pen` is the
  current rule exactly.
- **MP against a par field** (`mp_par`), beside the pairwise MP. It is in
  every table and variant, with 95% intervals and halves for both MP
  figures; sweeps choose thresholds on held-out halves at IMPs, pairwise
  MP and MP vs par.
- `sample = N` on a bddb source: one deal in N, with md5 halves.

## CPU

About 3.2 core-hours of gate grants (11,500 token-seconds, from the
ledger):
- the build, 10 cores × 2 min;
- extraction, 2 × 6 min;
- the engine's knowledge of 488,687 positions, 4 cores × 22.5 min;
- reports and dumps, 2 cores × 15 min in all;
- the local Brill source (84,167 more positions read, with a report), 4
  cores × 13 min.

Most of the wall time went waiting at the gate behind the Brill match.

## Sources

- Pack rules number 37 (b93508a, compiled into rusty main):
  `penalty-doubles.bid` (first block, `fit_pen`, the expert_dbl `e2`,
  `e2b` and `stack` branches).
- Rick, 2026-12-05: conditions on doubles are set by DD feature studies.
- docs/reviews/2026-12-05-doubling-headroom.md (sections 5, 6a, 6b),
  docs/reviews/2026-12-05-sacrifice-double-features.md (the method).
- 100,000 random deals, base run 7e86657 (`sacdbl-runs/base.json`, Rusty
  and BBA), 100,000 more (rpdd offset 30) bid by Rusty at 98b6228.
- bridge_deals_db v2.1 team games (no licence; internal measurement only;
  aggregate numbers here, nothing of it committed).
- The Brill dailies field PBNs (2026-10-08 to 2026-12-04).
