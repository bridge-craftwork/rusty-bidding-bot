# Does BEN play differently when doubled? (2026-12-05)

Measurement only: no rule or engine change.

**Question (Rick, 2026-12-05).** BEN plays Rusty's cards in the Brill dailies.
Does BEN play differently when its contract is doubled? For example, does it
place the strength with the doubler, or play safe for down one rather than
gamble to make? **Rick's rule:** if a robot does not use the double in its card
play, we do not adjust for it when scoring doubles against that robot.

**Expert background.** In bridge_deals_db team games, 7,023 pairs had the same
deal, declarer and contract, doubled at one table and undoubled at the other.
Actual minus DD tricks for declarer differed by −0.013 ± 0.021. For 2-3 level
majors it was +0.056 ± 0.069 (659 pairs). Experts lose no measurable trick by
doubling.

## Answer

**BEN reacts to the double, but the reactions do not move the result.** Over
300 close 2-4 level suit contracts, played by BEN at all four seats from the
same auction ending once in `P P P` and once in `X P P P`:

| | |
|---|---|
| declarer's tricks, doubled minus undoubled | **−0.003 ± 0.086** (95%, n = 300) |
| result differs at all | 124 / 300 (41%) |
| play differs at all (any card) | 273 / 300 (91%) |
| opening lead differs | 101 / 300 (34%) |
| contract made, undoubled / doubled | 220 / 213 |
| down two or more, undoubled / doubled | 7 / 13 |

The distribution of the difference is −2: 4, −1: 62, 0: 176, +1: 49, +2: 7,
+3: 2, so it is symmetric about zero. Declarer's actual minus DD tricks is
+0.080 ± 0.080 undoubled and +0.077 ± 0.091 doubled. As with the experts, the
double costs declarer no measurable trick.

Under Rick's rule, **we do not adjust for BEN's card play when scoring doubles
against it.** BEN does use the double, but only as noise that cancels out.

## Does it concentrate where the doubler holds the trumps?

No. No subgroup is distinguishable from zero:

| doubler's trump length | n | doubled − undoubled | differ |
|---|---|---|---|
| 0-1 | 57 | +0.088 ± 0.215 | 44% |
| 2 | 116 | −0.078 ± 0.113 | 31% |
| 3 | 90 | +0.100 ± 0.175 | 53% |
| 4+ | 37 | −0.162 ± 0.258 | 41% |
| doubler longer in trumps than partner | 132 | +0.068 ± 0.140 | 45% |
| doubler not longer | 168 | −0.060 ± 0.107 | 38% |

The other cuts are also null:

| cut | n | doubled − undoubled |
|---|---|---|
| level 2 | 58 | −0.017 ± 0.207 |
| level 3 | 86 | −0.070 ± 0.144 |
| level 4 | 156 | +0.038 ± 0.123 |
| DD makes | 211 | +0.024 ± 0.107 |
| DD fails | 89 | −0.067 ± 0.143 |
| DD exactly makes | 111 | −0.027 ± 0.149 |

**Who changed first.** In each pair, the first card that differs between the two
plays shows which side reacted first:

| first different card | n | doubled − undoubled |
|---|---|---|
| a defender | 163 (105 of them the opening lead) | +0.080 ± 0.131 |
| declarer or dummy | 110 (mostly tricks 1-3) | −0.127 ± 0.129 |
| identical play | 27 | 0 |

When the defenders' play changes first, the doubled declarer does a little
better. When declarer's changes first, it does a little worse. Neither figure is
significant, and their signs do not fit "declarer places the cards with the
doubler". Doubled declarers went down two or more 13 times against 7 undoubled,
and made 7 fewer contracts. That is the opposite of playing safe for down one,
but the counts are too small to read as a style.

## How BEN can use the double (from its source)

BEN v0.9.0.5 with `GIB-BBO.conf` has three channels for the double in card play:

1. **The opening-lead network** takes a `doubled` / `redoubled` input
   (`sample.py`, `compute_opening_lead_scores_nn`; `botopeninglead.py`).
2. **Sampling.** The worlds that PIMC plays out are drawn to fit the whole
   auction, including the X, as BEN's bidding network reads it (`sample.py`).
   So the doubler's hand is shaped by what an X means to the network.
3. **Scoring.** Each card is chosen by IMP (or MP) expectation over the samples,
   using the score table of the actual contract, X included (`botcardplayer.py`
   `score_by_tricks_taken`, `PIMC.py`). Down one doubled therefore costs more than
   undoubled in that evaluation.

Channel 1 explains the 34% of changed leads. Channels 2 and 3 explain why
almost every play differs somewhere. None of the three moves the mean.

## Method

- **Deals.** From `.rbb-cache/match/bba-21gf-gib-vs-ben-pavlicek-5000000-10k/boards.jsonl`
  (Pavlicek deals with DD tables, bid by BBA 21GF-GIB against BEN GIB-BBO), we
  took one table per deal. The final contract was 2-4 level in a suit,
  undoubled, with DD tricks for declarer within one of the contract. That gave
  5,279 candidates. After a shuffle (seed 20261205), we used the first 300:
  111 make exactly at DD, 100 make with an overtrick, 89 go down one.
- **Two auctions per deal.** Each deal was played from the table's own auction,
  ending `… P P P`. It was played again from the same auction with `X` by the
  next opponent after the final bid (the final bidder's LHO), then `P P P`. That
  opponent doubled whatever their hand held, so the X is sometimes
  "uninformed". This is the double Rusty makes against BEN, not one BEN would
  make.
- **Play.** BEN's own `src/game.py --playonly True --auto True --boards X.ben`
  with `config/GIB-BBO.conf`. BEN plays all four seats from the given
  auction: opening-lead network plus PIMC (BGADLL) for declarer and defenders,
  and claims. Output is a PBN with `[Play]` and `[Result]`. `game.py` seeds
  NumPy per board from a hash of the deal string, so both versions of a deal
  run on the same seed. The double is the only difference.
- **Determinism.** Ten boards were played undoubled twice, in two concurrent
  processes. The two PBNs were **identical card for card**. BEN's play is
  deterministic here, so every difference above comes from the double, not from
  run noise. For the same reason the 41% "result differs" has no noise floor to
  subtract. It measures how much the sampled play depends on the auction, not
  random variation.
- **Tools.** `probes/ben-play-doubled/` has `select.py` (deals), `mkben.py`
  (the two auctions per deal as `.ben`), `play.sh` / `shards.sh` (BEN through
  `cpu-gate.sh -c 4`) and `analyze.py` (pairing, intervals, first divergence).
  The work files are in `.rbb-cache/ben-play-doubled/` (main checkout): the
  PBNs, `deals.json` and `rows.json`.
- **Running BEN's play natively needed two workarounds** (`play.sh`):
  - `game.py` imports `websockets` (through `human.py`), which the venv lacks.
    Console play never uses it, so a stub in `probes/ben-play-doubled/stubs/`
    stands in.
  - BGADLL (PIMC, NativeAOT) dlopens `dds` by its bare name and aborts with
    `DllNotFoundException` unless `DYLD_LIBRARY_PATH` points at
    `bin/BGA/macos/arm64`.

  `ben_bid.py` never hit either problem, because it only bids.

## CPU

One BEN process uses about 3.7 cores. Each board took about 5.6 s wall and
about 21 CPU-s.

| run | wall | CPU (user + sys) |
|---|---|---|
| determinism (2 × 10 boards) | 65 s | 430 s |
| first 50 deals (100 boards) | 565 s | 2,300 s |
| next 250 deals (500 boards) | 2,707 s | 10,550 s |
| **total** | **about 56 min** of gate time at `-c 4` | **about 3.7 core-hours** |

## Caveats

- **BEN sat at all four seats,** so the doubled declarer and the defenders saw
  the X at the same time. What the defenders gain by reading the double and
  what declarer gains by placing the cards could cancel. For scoring Rusty's
  doubles in the Brill dailies, the net effect is the relevant one when BEN
  sits on both sides, but there BEN plays only Rusty's seat. Splitting the
  effect needs mixed play:
  1. declarer from the doubled auction against defenders from the undoubled
     one, and the reverse;
  2. this means driving BEN card by card through `BotCardPlayer` (or the
     `/play` API) with a different auction per seat.

  The first-divergence split above is the cheap proxy, and it shows nothing
  significant.
- **The doubles are synthetic.** They were made by whichever opponent was next,
  whatever they held. A real penalty double carries information, which BEN's
  sampling would then match to the actual cards. Even so, BEN's reading of the
  X did not help or hurt on average. The trump-holding cut, which is where a
  real double's information would sit, is null too.
- **Scope.** The contracts are 2-4 level suit contracts only, from a single
  corpus (BBA against BEN auctions on Pavlicek deals), scored as IMPs (the
  config's `matchpoint = False`). Notrump contracts, slams and MP scoring were
  not tested.
- **Resolution.** With n = 300 the interval is ±0.086 tricks: an effect of
  about a tenth of a trick could hide inside it. The expert interval (±0.021)
  is four times tighter. Scaling to 2,000 deals would take about 6 hours of
  gate time.
