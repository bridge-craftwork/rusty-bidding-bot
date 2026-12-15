# Hand index and `rbb select`: notes

Phase 1 (Rick approved 2026-12-11). Design: `bcc-worktrees/index-design/design.md`,
Part 1 and the amendments. Usage: docs/INDEX.md.

## Step 0

dealer3's `EvalContext::for_deal` takes the deal, the vulnerability and a
`DealTricks` (from `DealTricks::from_table`), so a condition is checked
against a deal and table we supply; no dealer3 change was needed. `tricks()`
reads the supplied table and never solves.

## Built (2026-12-11, this machine)

- `pavlicek.feat`: 10,485,760 deals, 4 rotations, 640 MB (671 million bytes),
  1.4 s on 4 cores, 0.9 GB resident. `rpdd.zrd` is untouched.
- `expert.bin`: 217,365 distinct deals (deals.csv 703,518 rows, FullDeals
  484,097 rows), 178,796 with a table: 177,620 from FullDeals, 1,176 more
  from deals.csv's DDS; **38,569 without**, for the overnight `rbb dd` job
  (`probes` PBN prepared in index-design/expert-nodd.pbn), then
  `rbb index load-dd .rbb-cache/dd.jsonl`. No table disagreed between the
  sources and none failed `is_solved`.
- A round trip: boards `rbb select --pbn` wrote (rotations 1 and 2 among
  them) solved by `rbb dd` give the OptimumResultTable written.

## First study: 1NT 15-17 opener, balanced responder without a 4-card major

3NT makes (`tricks(north, notrumps) >= 9`, North the opener, all rotations):

| | n | rate | 95% CI | halves |
|---|---|---|---|---|
| pooled, 10M | 358,748 | 0.407 | 0.405-0.409 | 0.406 / 0.408 |
| 16 + 8 (opener, responder), 10M | 12,807 | 0.370 | 0.362-0.379 | 0.376 / 0.365 |
| 16 + 8, the 1M@3 view | 1,320 | 0.369 | 0.343-0.395 | 0.363 / 0.375 |
| responder 9, pooled over 15-17, 10M | 36,037 | 0.525 | 0.520-0.530 | 0.525 / 0.525 |
| responder 9, 1M@3 view | 3,676 | 0.518 | 0.502-0.534 | 0.521 / 0.515 |
| 24 total points, 10M | 38,083 | 0.371 | 0.366-0.376 | 0.375 / 0.368 |

The 1M figures to check against (16+8 = 36.3%, pooled 9 = 54.5%) come from
`rpdd-1m-offset3.pbn`, which I did not find on disk, so the 1M study's
definition is not known here: its 16+8 sits inside our 1M@3 interval (36.3%
is our even half), its pooled 9 is 2 to 3 points above ours (a different
opener or pooling; the opener's 4-card major hand in a 1M study has a fit
more often than a balanced 1NT).

Speed: a count over all 10M x 4 rotations takes 0.3 s because the features
prefilter leaves 1.0 million deals for dealer3; with `--no-prefilter` the
1M@3 view takes 0.5 s (4.2 million evaluations) and gives the same count.

## Decisions

- Seats N E S W; rotation `r` moves hands `r` seats clockwise; DD moves with
  it (tested against the reference zrd reader and the solver).
- Feature flag layout differs from the design: controls take 4 bits (0-12),
  not 3.
- `1M` in a view spec is 1,000,000; the stride is `round(10485760 / count)`
  = 10, so the view is 1,048,576 deals.
- Halves are the even and odd positions in the view (view positions, not
  record indices: with stride 10 from offset 3 every index is odd).
- A deal with no table is skipped, and counted, only when the condition,
  `--rate` or `--by` mentions `tricks(`, `dds(`, `par(` or `score(`.
- Expert deals keep dealer and vulnerability from their first row; in a
  rotation the dealer moves with the hands and an odd rotation swaps NS and
  EW.
- Not built (phase 2 or later): the auction index, `--seed`/random sampling,
  `--one-per-deal`, `--auction`/`--first3`/`--contract` filters, grid
  specs from selections, the sim's id-list sampler.

## Sources

- Richard Pavlicek's rpdd (c) 2007, rpbridge.net, used with his permission
  (Rick, 2026-12-11): deals and tables; the features header carries the line.
- bridge_deals_db v2.1 (no licence): `expert.bin`, local and internal only.
- dealer3 v1.2.0 for the condition language (`dealer-parser`,
  `dealer-eval`, `dealer-dds`).
- Counts above: this machine, 2026-12-11, `rbb select` as committed.
