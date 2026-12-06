# Sacrifice double: the trump condition, with local Brill (2026-12-06)

Follow-up to docs/reviews/2026-12-05-sacrifice-double-features.md, which
left one question for Rick: should the sacrifice double keep a condition
on the doubler's trumps? In expert play no trump condition was best
(+4,486 IMPs); in BBA's auctions it lost (-24 on 711 positions) and in
the Brill field (-29 on 217). Rick suspected the robot losses were
noise. Measurement only: no rule or engine change.

## Verdict

**Keep the three-trump condition, as the alternative to the balance
branch: build `sac_or_known16` as recommended. Do not drop it, and do
not replace it with "four trumps or a trump trick".** Fairly sure, from
two populations beyond noise and none against.

- **Rick was right about the old comparison.** Dropping the trump
  condition against the current rule is noise in every robot
  population: BBA -41 ± 154 IMPs, the Brill field -84 ± 322 (40
  distinct deals), local Brill **+126 ± 91** (it *gains* there), Rusty
  self-play +59 ± 107. Pooled robots (BBA and local Brill on the same
  100k deals): +85 ± 180. The robot losses in the first study were
  noise.
- **But that is the wrong comparison once the balance branch is in.**
  Against `sac_or_known16` (three trumps, *or* 16 known), dropping the
  trump condition loses in the experts, **-1,649 ± 1,259** (halves
  -870 / -779), and in BBA's auctions, **-163 ± 110** (halves -75 /
  -88), both beyond noise with the halves agreeing. Local Brill +25 ±
  66, the Brill field -133 ± 295, self-play +32 ± 90: noise. Pooled
  robots -138 ± 128 (halves -54 / -84). The expert gain of "no trump
  condition" (+4,486) came from hands that 16 known also catches; with
  the balance branch built, the remaining trump-less doubles lose.
- **The three-trump branch on top of 16 known** (`sac_or_known16`
  against `known16`): experts +222 ± 448, BBA -36 ± 74, local Brill +31
  ± 31, the Brill field +31 ± 43, Rusty self-play +231 ± 98; pooled
  robots -5 ± 80. Flat against robots, positive in the experts and
  beyond noise in self-play. Keep it: it costs nothing where it does
  not help.
- **"Four trumps or a trump trick" instead of three trumps**
  (`trick_or_known16` against `sac_or_known16`): experts +85 ± 457, BBA
  +41 ± 63, local Brill -26 ± 27, self-play -47 ± 57. Noise in all;
  no reason to change. (The first study's preference for it rested on
  point estimates.)

Intervals: 95%, deal-clustered (one deal at many tables, or both tables
of a match board, counts once), on the IMP sum against the base rule,
paired on the same positions. Static DD rescore as in the first study.

## The local Brill sample

`probes/tools/match.py`: Rusty (21GF-GIB, reading Brill's calls by the
`Brill` card: `rusty:card=21GF-GIB,their=Brill`) against local Brill
(`brill:url=local`, its default system; image digest 326fa2343a1b),
seats swapped, on the 100,000 Random_Pavlicek_21GF deals
(`.rbb-cache/random/rpdd-100k-offset1.pbn`, DD tables from the library,
nothing solved), robots told MP as the corpus is scored. The Brill card
describes what Brill plays, so it went to Rusty's reading of the
opponents, not to Rusty's own seat: Rusty plays its own card, as at
the Brill dailies.

- Run directory, kept for the Brill-vs-Rusty calibration:
  `.rbb-cache/match/rusty-vs-brill-local-rpdd100k` (main checkout):
  boards.jsonl, match.pbn, summary.txt, deals.pbn, dd.jsonl.
- 100,000 boards in 1 h 41 min at 4 workers (gate grant 6). The
  container is OOM-killed by Colima's 4 GiB VM after about 4,100
  boards, so the run went in 3,000-board chunks, Brill restarted between
  them (now in match.py's docstring).
- The match itself: Rusty -0.48 IMPs a board (95% -0.51 .. -0.45;
  halves -0.47 / -0.49), 47.7% at matchpoints. Contract errors 5.02 a
  board against Brill's 4.88; doubling errors 1.32 against 0.96. At the
  first differing call Rusty's side has 0.15 IMPs a board more contract
  errors (0.11 .. 0.18).
- Positions with Brill's sacrifice over our game and a Rusty player in
  the doubling seat (the rule group): **371 on 367 distinct deals**
  (272 on 270 in the old-passes group). Fewer than hoped: the deciding
  seat is Rusty's only at one table in two, and the position needs our
  game, their five-level bid and two passes. Half BBA's sample, but on
  independent deals, unlike the Brill field's 217 on 40.

**Set rate (local Brill, rule group; P(set) [95%], IMPs if doubled a
position)**

| doubler's trumps | 0 | 1 | 2 | 3 | 4+ |
|---|---|---|---|---|---|
| positions | 54 | 131 | 124 | 47 | 15 |
| P(set) | 0.52 [0.39-0.65] | 0.52 [0.43-0.60] | 0.52 [0.44-0.61] | 0.62 [0.47-0.74] | 0.53 [0.30-0.75] |
| IMPs | -0.0 | +0.0 | -0.5 | +0.2 | -0.3 |

| trump tricks | 0 | 1 | 2+ |
|---|---|---|---|
| | 302: 0.50 [0.45-0.56], -0.4 | 64: 0.66 [0.53-0.76], +0.9 | 5: 0.80, +2.4 |

| quick tricks | 0 | ½ | 1 | 1½ | 2-2½ | 3+ |
|---|---|---|---|---|---|---|
| | 14: 0.36, -2.4 | 26: 0.23, -3.6 | 66: 0.33, -3.1 | 70: 0.44, -1.1 | 104: 0.62, +0.7 | 91: 0.76, +3.0 |

| HCP + partner's shown floor | <12 | 12-15 | 16-19 | 20+ |
|---|---|---|---|---|
| | 77: 0.36 [0.27-0.48], -2.6 | 163: 0.46 [0.39-0.54], -1.1 | 94: 0.65 [0.55-0.74], +1.5 | 37: 0.92 [0.79-0.97], +4.6 |

The pattern of the first study holds: trump length barely predicts the
set (flat from 0 to 2, a little higher at 3), trump tricks, quick
tricks and the known balance do. Brill's vulnerability split is the
strongest of all here: they vulnerable, we not, set 0.32 (66); we
vulnerable, they not, 0.71 (131).

## Variants on one footing (old passes)

IMPs against passing ± the deal-clustered 95% interval (halves even /
odd). The first study's sums are unchanged; its intervals assumed
independent positions, these count a deal once (it matters only for the
Brill field: ± 105 then, ± 328 now for "no trump condition").

| variant | experts (13,076 / 6,487 deals) | BBA (562) | Brill field (190 / 32 deals) | local Brill (272) | Rusty 300k (712) |
|---|---|---|---|---|---|
| current | +2,194 ± 612 | +17 ± 99 (+35/-18) | +55 ± 53 | +42 ± 36 (+33/+9) | +315 ± 120 |
| no trump condition | +4,486 ± 1,836 | -24 ± 183 (+60/-84) | -29 ± 328 | +168 ± 97 (+114/+54) | +374 ± 160 |
| known16 alone | +5,913 ± 1,121 | +175 ± 126 | +73 ± 125 | +112 ± 65 | +111 ± 91 |
| sac_or_known16 | +6,135 ± 1,217 | +139 ± 146 | +104 ± 130 | +143 ± 72 (+93/+50) | +342 ± 133 |
| trick_or_known16 | +6,220 ± 1,239 | +180 ± 141 | +119 ± 137 | +117 ± 71 | +295 ± 124 |

**Paired differences** (the same positions; ± deal-clustered 95%)

| | experts | BBA | Brill field | local Brill | Rusty 300k | robots pooled |
|---|---|---|---|---|---|---|
| no trump condition − current | **+2,292 ± 1,705** | -41 ± 154 | -84 ± 322 | **+126 ± 91** | +59 ± 107 | +85 ± 180 |
| no trump condition − sac_or_known16 | **-1,649 ± 1,259** | **-163 ± 110** | -133 ± 295 | +25 ± 66 | +32 ± 90 | **-138 ± 128** |
| no trump condition − known16 | **-1,427 ± 1,357** | **-199 ± 132** | -102 ± 300 | +56 ± 73 | **+263 ± 132** | |
| sac_or_known16 − known16 | +222 ± 448 | -36 ± 74 | +31 ± 43 | +31 ± 31 | **+231 ± 98** | -5 ± 80 |
| trick_or_known16 − sac_or_known16 | +85 ± 457 | +41 ± 63 | +15 ± 29 | -26 ± 27 | -47 ± 57 | +15 ± 69 |
| sac_or_known16 − current | **+3,941 ± 1,043** | **+122 ± 107** | +49 ± 121 | **+101 ± 63** | +27 ± 59 | **+223 ± 125** |

Bold: outside the interval. The balance branch (`sac_or_known16` −
current) gains beyond noise in the experts, BBA, local Brill and the
pooled robots, which confirms the first study's first recommendation
on an independent robot.

## The sacrifices themselves (rule group)

The sacrificing side's actual HCP and trumps, their level, the
vulnerability, and how often our game made at DD (so how often the
sacrifice was a real save rather than a phantom).

| | positions / deals | their HCP (mean; 20+) | their trumps (mean; 10+) | 6-level | they vul, we not | our game made at DD | their bid set |
|---|---|---|---|---|---|---|---|
| experts | 16,850 / 8,115 | 21.5; 73% | 9.6; 55% | 12% | 30% | **30%** [29-31] | 60% |
| BBA | 711 / 710 | 21.8; 76% | 9.8; 63% | 7% | 25% | **37%** [33-40] | 53% |
| local Brill | 371 / 367 | 21.4; 68% | 9.9; 64% | 0% | 18% | **41%** [36-46] | 53% |
| Brill field | 217 / 40 | 22.7; 87% | 9.6; 49% | 2% | 44% | 24% [18-30] | 56% |
| Rusty self-play | 837 / 837 | 22.5; 83% | 9.0; 31% | 6% | 30% | 38% [34-41] | 60% |

Robot sacrifices are tighter than experts', modestly: BBA and Brill
sacrifice with a little more trump length (9.8-9.9 against 9.6), less
often at unfavourable vulnerability (18-25% against 30%), almost never
at the six level, and over a game that makes more often (37-41%
against 30%: fewer phantoms). Their sacrifices are set less often
(53% against 60%). Rusty's own sacrifices are the loosest on trumps
(9.0, 31% with ten or more) and the most often set (60%), which is why
self-play cannot separate the conditions. The Brill field's 40 deals
are too few to profile.

This explains the first study's split without making the robots
special: against tighter sacrifices every loose double costs more, and
the trump-less doubles that the balance branch does not cover are the
loose ones in every population with the power to tell.

## Method and reproduction

- `probes/double-features-sacrifice-brill.toml`: the first study's
  sources plus `brill_local` (a new `match` source kind in
  `probes/tools/double_features.py`: both tables of each board, only the
  positions where robot A decides, each table read by the engine with
  the cards its seats play: `-c 21GF-GIB --ew-card Brill` or the
  reverse), a `robots` pool, `compare_to` (paired differences with the
  deal-clustered interval) and `profile_groups`. Every variant's sum now
  carries the deal-clustered interval beside the old one.
- The other sources' positions and readings were reused from the first
  study's run (`know.jsonl` at pack 98b6228); only the 2,381 local Brill
  positions were extracted and read (the engine's reading at 98b6228,
  as for the others).
- The run: `scripts/brill-local.sh start`, then `./cpu-gate.sh -c 6
  probes/tools/match.py --run <dir> --a rusty:card=21GF-GIB,their=Brill
  --b brill:url=local --pbn .rbb-cache/random/rpdd-100k-offset1.pbn
  --scoring MP --workers 4 --resume --limit N` for N in steps of 3,000,
  `docker rm -f brill` and start between steps. The run directory's
  `dd.jsonl` was written from the PBN's OptimumResultTables (par by
  `brill_field.par`) before the first step, so `rbb dd` solved nothing.
- `rbb` 0.20.0, the main checkout's release build of 2026-12-05 13:13
  (Rusty's calls); match.py's default `--rbb` now falls back to the
  main checkout's binary from a worktree without its own build (it
  pointed at the worktree's missing one).

## Questions for Rick

- None new on the trump condition. The vulnerability question of the
  first study gets more support here (local Brill: they vulnerable, we
  not, set 0.32; we vulnerable, they not, 0.71), still not built.
