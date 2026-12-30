# Rule tiers: Baseline (phase 0)

Phase 0 of docs/RULE-TIERS.md section 9 (the measuring yardstick, section 8.1).
Measured 2026-12-30 at rbb 0.33.0 (this branch, the engine change is trace only),
compiled-in rules (`pack/pack.json`, rules 74, which is main after pack PR #394).
Kept apart from the design file so the two pull requests do not conflict;
fold it into section 8 when the design merges.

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
`1C 1NT` (65), "No suitable bid" after our own overcall's partner bid.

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

## Not measured

The 100k random set, the Brill dailies and the other 15 Cup matches (the
scan takes `--pbn` of any of them, `--us Rusty`); and a full 50-board
corpus scan (`--per-scenario` unset). Rerun:

    ./cpu-gate.sh -c 4 probes/tools/tier_gap_scan.py --compare ALL.json \
        --per-scenario 25 --workers 4 --cache scan.cache --json out.json
    ./cpu-gate.sh -c 4 probes/tools/tier_gap_scan.py --pbn MATCH.pbn \
        --us Rusty --card Brill-GIB-BBO

The scan costs about 0.05 to 0.2 s a position (the `tiers` trace added
about 15 ms), so 86,000 positions took 2 h at four workers under load;
`--cache` makes an interrupted scan resumable.
