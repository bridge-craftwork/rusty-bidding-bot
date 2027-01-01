# Rule tiers: Baseline (phase 0)

Phase 0 of docs/RULE-TIERS.md section 9 (the measuring yardstick, section 8.1).
Measured 2026-12-30 at rbb 0.33.0 (this branch, the engine change is trace only),
compiled-in rules (`pack/pack.json`, rules 74, which is main after pack PR #394).
The design merged (PR #267); section 8 of docs/RULE-TIERS.md points here.

## What was measured

`probes/tools/tier_gap_scan.py` asks every position of ours (every call of
the auction, seat by seat, each seat's own card) of `rbb call --batch` and
reads the chosen rule and the new `tiers` trace (`we.aim`, `we.compete`,
`we.game`, `we.worth_*`; docs/CONTRACT.md "tiers").

- **Catch-all**: the call is a pass explained by "No further bid", "No
  overcall...", "No suitable bid", "Not enough to advance", "No opening bid"
  and the like, or no rule applies.
- **Gap**: a catch-all where `aim` is low, mid, game or slam, that is where
  a tier primitive has a clear action: `we.compete` act or double (low),
  `we.game(x) is try` (mid) or `bid` (game), `we.worth_*(6, x)` yes, ask or
  try (slam). Game, mid and slam need partner to have bid (without a shown
  strength the primitives say `try` for any hand). Where our side already
  holds a game (slam: a small slam) the pass is not counted.
- **Confirmed**: the board's double-dummy table says the side could have done
  better: made a game (mid, game) or slam it did not bid, or made a contract
  that outranks the opponents' final contract (low).
- **Contested**: an opponent of the caller has bid. **Opener**: the side of
  the first bid (we, they, nobody yet).

Inputs: (1) `compare --limit 50` over all 342 scenarios (17,205 boards, 2h
of wall time under load), the first **25 boards of each scenario** scanned
(86,185 positions; a full scan was lost to a scenario card the engine does
not know, 99 positions skipped); (2) the Brill Cup match Round of 32, 120
boards, our two seats of each (Rusty, card `Brill-GIB-BBO`; 633 positions).
The Cup PBN is match data and is not in the repository.

## The aim, everywhere

Positions by `we.aim` (contested | uncontested):

| tier | corpus | Cup |
|---|---|---|
| slam | 4,080 \| 14,712 | 42 \| 44 |
| game | 1,258 \| 3,546 | 19 \| 17 |
| mid | 10,356 \| 4,781 | 125 \| 19 |
| low | 20,214 \| 0 | 153 \| 0 |
| unknown | 17,221 \| 9,918 | 136 \| 78 |

## Gaps (catch-all while the tier has a clear action)

Corpus, 86,185 positions (catch-alls 45,542; no rule at all 244, 221 contested):

| tier | gaps contested | gaps uncontested | confirmed contested | confirmed uncontested |
|---|--:|--:|--:|--:|
| slam | 1,226 | 1,331 | 206 | 418 |
| game | 128 | 13 | 77 | 7 |
| mid | 5,722 | 192 | 862 | 52 |
| low | 16,752 | 0 | 1,264 | 0 |
| **all** | **23,828** | **1,536** | **2,409** | **477** |

By who opened: we 6,312, they 19,052 (of 25,364 gaps); confirmed we 1,392,
they 1,494.

Cup match (633 positions; no rule at all 4, all contested):

| tier | gaps contested | gaps uncontested | confirmed contested | confirmed uncontested |
|---|--:|--:|--:|--:|
| slam | 12 | 6 | 5 | 2 |
| game | 5 | 0 | 1 | 0 |
| mid | 76 | 2 | 17 | 0 |
| low | 124 | 0 | 29 | 0 |
| **all** | **217** | **8** | **52** | **2** |

By who opened: we 57, they 168; confirmed we 15, they 39. The Cup's 348 of
475 contested positions are catch-alls (73%); the design counted 51 passes
in 119 contested calls over the same match, by a narrower definition.

## Reading the numbers

- **Low is mostly the model's `double`.** 16,649 of the 16,752 low gaps
  are `we.compete` saying `double` (103 `act`); it is enforced nowhere (shadow
  mode) and says `double` in the direct seat over nearly every opening, so
  only the confirmed column (1,264 of 16,752, 7.5%) says where the pass cost.
  Weight a change by confirmed gaps, not by raw gaps.
- **Mid is the same shape** (5,914 gaps, 914 confirmed, 15%): `we.game is try`
  holds after most one-level responses (`1D 1NT`). Treat as an upper bound.
- **Slam gaps are the strongest signal**: 2,557 gaps, 624 confirmed (24%),
  and 1,331 of them uncontested, so the slam tier is missing from plain
  auctions too (a 4M or 3NT reached, the pass over it, DD says twelve).
- Uncontested gaps are 6% of gaps but 20% of confirmed ones; contested
  ones are the volume.

## Top 10 gap positions (by visits; corpus)

Auction with leading passes stripped; all but #6, #7 contested, all low
unless noted.

| # | auction | chosen | visits | confirmed |
|--:|---|---|--:|--:|
| 1 | `1C` | No overcall | 883 | 72 |
| 2 | `1D` | No overcall | 735 | 49 |
| 3 | `1S` | No overcall | 716 | 54 |
| 4 | `1H` | No overcall | 575 | 57 |
| 5 | `1NT P 2C` | No further bid | 154 | 1 |
| 6 | `2D` | No overcall | 144 | 20 |
| 7 | `1C P 1D` | No overcall | 129 | 24 |
| 8 | `1NT P 2D` | No further bid | 94 | 9 |
| 9 | `1S P 3S` | No overcall over their jump raise | 92 | 5 |
| 10 | `1NT P 2H` | No further bid | 86 | 2 |

The first four are the direct seat over a one-level opening: a pass is
the right call on most hands, and the gap is a hand-by-hand matter (the
confirmed share is 7-9%). The first non-low rows by visits are slam: `1S P
3S P 4S P` (77 visits, 5 confirmed, "slam try S", our own 4S passed) and
`2NT P 3NT P` (40, 14 confirmed, "slam try C"); mid: `1D 1NT` (70) and
`1C 1NT` (65), "No suitable bid".

Top by confirmed (the better list for work): the four direct-seat
passes above (72, 57, 54, 49), `1C P 1D` (24), `2D` (20), `2S` (16),
`1H P 2H P P` (15), `2NT P 3NT P` slam try (14), `1NT 2C P 2D` (13).

Cup top (by visits): `1S` 10 (4 confirmed), `1H` 8 (0), `1C` 7 (3), `1D`
7 (3), `1C P 1D` 3, `1H P 1NT P 2D` 3, then 2-visit positions where our
second pass over their runout or raise was a missed double or competition
(`1S P 2C`, `1S P 2C P 2H`, `2C` 2 confirmed each).

## Done looks like (section 8.3), baselined

- "no rule in a live auction": 244 in the corpus sample (`compare
  --limit 50` of the design counted 491 over all 17,205 boards; this is
  the half sample), 4 in the Cup.
- Contested gaps to at most half: from 23,828 (2,409 confirmed) corpus and
  217 (52 confirmed) Cup. The confirmed counts are the yardstick; the raw
  low count drops by changing `we.compete`'s answer, not by adding calls.

## Brill dailies (phase 0, second part)

Measured 2026-12-31 at rbb 0.33.0 (rules 74, main at `ea5f76d`, the engine
unchanged). Every field PBN of the daily mails we hold, 2026-10-08 to
2026-12-30 (84 days; the main checkout's cache merged with the daily job's
copy, the larger file of a name winning, as `brill_replay.py` does): our
seat is South, named `Rusty` in the PBN, played by Rusty on the card
`Brill-GIB-BBO`, the partner and opponents Brill's robots. Four event types,
672 games each (2,688 in all, 6,550 positions): daily IMP, daily MP, and
the two "strongest hand" events (Rusty is dealt a strong hand). The
declare-only and defend-only events have no bidding and are skipped. Scan
changes made for this: `tier_gap_scan.py` now starts a game at a repeated
`[Board]` (the dailies carry one `[Event]` and a game a table), takes the
dealer from `[Auction]`, and reads scoring from `[Scoring]` (`--scoring`
overrides). The PBNs are Brill's data and are not in the repository.

| event | positions | catch-alls | no rule | gaps contested | gaps uncontested | confirmed contested | confirmed uncontested |
|---|--:|--:|--:|--:|--:|--:|--:|
| daily IMP | 1,676 | 950 | 8 (5 contested) | 434 | 34 | 16 | 2 |
| IMP strongest-hand | 1,570 | 378 | 19 (13) | 222 | 52 | 20 | 4 |
| daily MP | 1,724 | 999 | 13 (7) | 438 | 33 | 21 | 4 |
| MP strongest-hand | 1,580 | 389 | 17 (13) | 245 | 41 | 33 | 1 |
| **all four** | **6,550** | **2,716** | **57 (38)** | **1,339** | **160** | **90** | **11** |

All four together, by tier (aim is where `we.aim` put the position):

| tier | aim contested | aim uncontested | gaps contested | gaps uncontested | confirmed contested | confirmed uncontested |
|---|--:|--:|--:|--:|--:|--:|
| slam | 399 | 903 | 136 | 92 | 11 | 2 |
| game | 156 | 333 | 28 | 10 | 11 | 2 |
| mid | 854 | 434 | 442 | 58 | 27 | 7 |
| low | 1,175 | 0 | 733 | 0 | 41 | 0 |
| unknown | 820 | 1,476 | | | | |
| **all** | | | **1,339** | **160** | **90** | **11** |

By who opened: gaps we 575, they 924 (of 1,499); confirmed we 59, they 42.

Top gap positions by visits (auction with leading passes stripped; all
low unless noted): `1H` No overcall 35 visits (2 confirmed), `1S` 33 (1),
`1C` 32 (4), `1D` 26 (4), `2S` 9 (0), `1C P 1D` 7 (0), `1D P 1H` 6 (0),
`1H 1S P 2H` No further bid 6 (1), `1NT P 2C` 6 (0), `2D P 3D P` (mid) 6
(0). By confirmed: `1C` 4, `1D` 4, `1H` 2, `1NT P` "No rule applies" (mid)
2, `2D` 2, `2H` 2, `2H P 3H P P` 2, `1D P 1S P 2D` 2. The first non-low
row by visits is slam: `1NT P 2C P 2S P 4S P` "No further bid" (3 visits,
0 confirmed).

Reading against the corpus: the shape agrees (the low tier's direct-seat
passes dominate; 733 of 1,339 contested gaps), but the confirmed share is
lower, 6.7% of contested gaps here against 10.1% in the corpus sample, and
only 13 slam gaps are confirmed in the dailies. The strongest-hand events are not representative
of a normal deal; the two daily events alone (3,400 positions) give 872
contested gaps, 37 confirmed.

## Random deals, sampled (phase 0, second part)

Measured 2026-12-31 at rbb 0.33.0 (rules 74, main at `ea5f76d`). The 100k
set (`Random_Pavlicek_21GF`, offset 1 of Richard Pavlicek's solved random
deals, 2007, rpbridge.net, noncommercial use; the deals and their double-dummy
tables are his and are not in the repository) is too large to scan whole
(about 1.0M positions). **Sample:** 5,000 of its 100,000 deals,
`random.Random(20261231).sample(range(100000), 5000)` over the games in file
order (0-based), then sorted (the file's `RpddIndex` tag names each game's
deal). Both pairs are Rusty on `21GF-DEFAULT`: `rbb bid-pbn --ns-card
21GF-DEFAULT --ew-card 21GF-DEFAULT` bids the sample (about 15 min, four
chunks), then `tier_gap_scan.py --pbn ... --us rbb --card 21GF-DEFAULT
--scoring MP` asks every call of all four seats (49,884 distinct
positions; the deals are MP-scored, `[Scoring "MP"]`, and the scan tells
the engine so). The same deals were not bid by BBA, so this is the
engine against itself: the confirmed column uses the PBN's own
double-dummy table.

49,884 positions; catch-alls 27,669; no rule at all 75 (61 contested).

| tier | aim contested | aim uncontested | gaps contested | gaps uncontested | confirmed contested | confirmed uncontested |
|---|--:|--:|--:|--:|--:|--:|
| slam | 2,275 | 5,513 | 684 | 645 | 144 | 172 |
| game | 716 | 1,662 | 126 | 16 | 88 | 10 |
| mid | 7,626 | 3,470 | 4,236 | 252 | 691 | 67 |
| low | 9,600 | 0 | 7,569 | 0 | 1,083 | 0 |
| unknown | 9,620 | 9,402 | | | | |
| **all** | | | **12,615** | **913** | **2,006** | **249** |

By who opened: gaps we 4,235, they 9,293 (of 13,528); confirmed we 943,
they 1,312. Confirmed shares: contested 15.9% (corpus 10.1%), uncontested
27.3%; slam 316 of 1,329 (24%, as in the corpus), mid 758 of 4,488 (17%).

Top gap positions by visits (all low): `1D` No overcall 415 (64 confirmed),
`1C` 342 (53), `1S` 308 (61), `1H` 273 (40), `1D P 1H` 93 (23), `1NT P 2C`
No further bid 79 (2), `1D P 1S` 64 (11), `2H` 53 (17), `1C P 1D` 45 (6),
`1H P 1S` 44 (10), `1S P 2C` 40 (4), `2S` 40 (12). By confirmed: `1D` 64,
`1S` 61, `1C` 53, `1H` 40, `1D P 1H` 23, `2H` 17, `2S` 12, `1S P 1NT P 2H`
12, `1D P 1S` 11, `1H P 1S` 10, `1NT P 2H` 9, `1H P 2H P P` 9. The first
non-low rows by visits: slam `1S P 3S P 4S P` (25 visits, 0 confirmed), `2NT
P 3NT P` (19, 2), `1NT P 3NT P` (15, 4 confirmed, the slam row with the most
confirmed); mid `1C 1NT` No suitable bid (34, 3), `1D X` No suitable bid
(27, 0), `2D P` and `2S P` No interest (27 each, 8 confirmed each).

## Done looks like, with all inputs

| input | contested gaps | confirmed (contested) | confirmed (uncontested) | no rule (contested) |
|---|--:|--:|--:|--:|
| corpus, 25 boards a scenario (86,185 positions) | 23,828 | 2,409 | 477 | 244 (221) |
| random deals, 5,000 sampled (49,884) | 12,615 | 2,006 | 249 | 75 (61) |
| Brill dailies, four event types (6,550) | 1,339 | 90 | 11 | 57 (38) |
| Cup R32, Lundi (633) | 217 | 52 | 2 | 4 (4) |

Halving target (section 8.3): at most half of each contested-gap figure,
judged on the confirmed counts, on the same scan with the same sample (the
random sample is fixed by the seed above; the daily days by the dates).

## Not measured

- **Full corpus (50 boards a scenario).** Skipped. There is no compare JSON
  of the whole corpus at main to read (the last, a 390 MB file from
  October, is long stale and the phase 0 one was in a scratch folder that
  is gone), so it would mean a full `compare` (2 h under load) plus about
  86,000 more positions (2 h at four workers), with none of the phase 0
  scan cache left to save the first half: over the 4 h the run was allowed.
  The half sample stands as the corpus baseline.
- **The other Cup matches** (the scan takes `--pbn` of any of them).
- **The whole 100k random set.** The 5,000-deal sample above stands in.

Rerun:

    ./cpu-gate.sh -c 4 probes/tools/tier_gap_scan.py --compare ALL.json \
        --per-scenario 25 --workers 4 --cache scan.cache --json out.json
    ./cpu-gate.sh -c 4 probes/tools/tier_gap_scan.py --pbn MATCH.pbn \
        --us Rusty --card Brill-GIB-BBO
    ./cpu-gate.sh -c 4 probes/tools/tier_gap_scan.py --pbn SAMPLE-BID.pbn \
        --us rbb --card 21GF-DEFAULT --scoring MP

The scan costs about 0.05 to 0.2 s a position (the `tiers` trace added
about 15 ms): 86,000 positions took 2 h at four workers under load, the
50,000 random ones 55 min, the 6,550 dailies 16 min for all four events.
`--cache` makes an interrupted scan resumable, but a batch writes its
answers only when it ends.
