# Slam-odds benchmark: data schema

The benchmark's files are JSON Lines, one object a line, readable by any language. The Rust
harness (`rbb slam-bench`, crates/cli/src/slam_bench.rs) is one implementation; the scorer
it follows is in [SCORER.md](SCORER.md). Rick's spec and rulings: 2026-12-15 (design note
in the slam-bench PR).

A run directory holds:

| File | Written by | What |
|---|---|---|
| `manifest.json` | `slam-bench cases` | how the test set was drawn: seed, deals, bins, targets, weights |
| `cases.jsonl` | `slam-bench cases` | one case a line: the four actual hands, the E/W scenario, the bin |
| `truth.jsonl` | `slam-bench truth` | one line a case: the double-dummy table of every E/W reshuffle |
| `scores.jsonl` | `slam-bench score` | one line per case, decision maker and strain: each arm's regret |

## Hands, seats, strains

- A hand is PBN `S.H.D.C` (`AKQ52.KQ5.A83.72`, `-` or empty for a void).
- The pair under test always sits North-South. A case drawn from an E/W pair is rotated
  one seat (East to North, South to East, West to South, North to West).
- Seats are `N E S W`. Strains are `C D H S NT` in that order.
- A double-dummy table is 20 hex digits: declarers N, E, S, W, and within each the strains
  C, D, H, S, NT, one digit (0-13) each. `"7a9b8..."`: North makes 7 in clubs, 10 in
  diamonds, and so on.

## Case (`slam-bench/case/1`)

```json
{"schema": "slam-bench/case/1",
 "id": "s1:123456:NS",
 "source": {"kind": "dealer3", "seed": 1, "stream": 2, "index": 23456},
 "dealer": "E",
 "north": "AKT6543.A7.6.KQ5", "east": "...", "south": "Q98.K93.KQT94.94", "west": "...",
 "actual_dd": [[7,8,7,11,11], [6,3,6,2,2], [6,8,7,11,10], [6,3,6,2,2]],
 "ew": {"kind": "silent", "card": "21GF-DEFAULT"},
 "features": {"hcp": 26, "role": 30, "S": 30, "fit": 10, "suit": "S",
              "short": 1, "controls": 8, "kcmiss": 2},
 "cell": 571}
```

- `id`: unique; `s<seed>:<deal number>:<NS|EW>`.
- `source`: our own deal. dealer3 v1.2.0, script `produce 50000`, seed
  `seed * 100003 + stream`, deal `index` of that stream.
- `actual_dd`: the actual deal's table, rows N E S W, columns C D H S NT.
- `ew`: the E/W constraint set (below). Only `silent` exists in version 1.
- `features` and `cell`: the bin (below).
- `shuffle_id` (optional): the id whose reshuffle stream this case uses. A perturbed copy
  of a case names the original, so both see the same permutations of E/W's cards.

The four actual hands are kept: perturbation studies re-solve a changed pair, and an E/W
scenario is read from the actual E/W hands.

### E/W constraint sets

| kind | meaning | v1 |
|---|---|---|
| `silent` | E and W both passed at their turns, and each had at least one chance to open: the auction from `dealer` with North and South passing, each E/W hand asked once by our engine on `card` (not vulnerable, IMPs) | yes |
| `open1`, `open1nt`, `preempt`, `overcall` | E/W's call and seat, with the public meaning as dealer3 conditions | later |

## Bins

A pair's features:

- `hcp`: combined HCP.
- `role`: the role count of the pair's best 8+ card fit, or 0 without one. The longer hand
  counts HCP plus length points (each card over four in any suit). The shorter hand counts
  HCP plus shortness points in the side suits (void 5, singleton 3, doubleton 1), capped at
  its trump length. With equal length, both hands' HCP plus the larger shortness count.
  `slam::sums` reads the table this way.
- The best fit is the highest role count; ties go to the longer fit, then the higher suit.
- `S`: `role` with a fit, else `hcp`.
- `fit`: the best fit's length (0 none).
- `short`: the pair's shortness class in the best fit's side suits (0 none, 1 a singleton,
  2 a void).
- `controls`: combined controls (A 2, K 1).
- `kcmiss`: keycards of the best fit missing from the pair (four aces and the trump king),
  or aces missing without a fit.

`cell` = ((((sb·4 + fc)·3 + short)·5 + cb)·3 + kb), 1,080 cells. The parts:

- `sb`: S band, ≤21, 22–24, 25–27, 28–30, 31–33, 34+ (0–5).
- `fc`: fit, none, 8, 9, 10+ (0–3).
- `short`: 0–2.
- `cb`: controls band, ≤5, 6–7, 8–9, 10–11, 12 (0–4).
- `kb`: `kcmiss`, 0, 1, 2+ (0–2).

## Manifest (`slam-bench/manifest/1`)

The draw:

- `seed`: the deal seed.
- `deals`: deals dealt.
- `dd_solves_actual`: actual deals solved.
- `selection`: the rule, in words.
- `ew_card`: the card our engine bids E/W with for the silence check.
- `bins`: the bin edges.

The bin frequencies:

- `cells_source`: what the bin frequencies are, as their file says.
- `cells_file`: where they were read. Pavlicek aggregates are internal only (SCORER.md,
  "Licensing").

Per cell (1,080 each):

- `target`: cases wanted.
- `have`: cases drawn.
- `solved`: pairs whose actual deal was solved.
- `made11`: those making 11+.
- `silent`: those with E/W silent too.
- `cell_weight` = population(cell) · silent(cell) / made11(cell) / have(cell).

The version:

- `rbb`: the version.
- `git`: the SHA when the build knows it.
- `rules`: the pack id.

## Truth (`slam-bench/truth/1`)

```json
{"schema": "slam-bench/truth/1", "id": "s1:123456:NS",
 "n": 100, "tries": 131, "accept": 0.763,
 "shuffle": "splitmix64(...), fisher-yates ..., seed 1",
 "solver": "bridge-solver par::solve_dd_table",
 "k11": 74,
 "tables": ["7a9b8...", "..."]}
```

- `tables`: one table per accepted reshuffle, in shuffle order (20 hex digits each,
  10 bytes of information). A case at n = 100 takes about 2 KB, and 20,000 cases about
  42 MB.
- `tries` and `accept`: reshuffles dealt and the share that met the E/W constraint.
- `k11`: accepted reshuffles where North or South makes 11+ in some strain. The selection
  chance P11 is estimated as (k11 + 1) / (n + 2).
- Every distribution the scorer uses (P(t), t = 0..13, by side, declarer and strain)
  derives from `tables`, E/W's included (for sacrifices, later).

### The reshuffle (portable)

Reshuffle k of case `id`:

- The seed is s = FNV-1a-64(id) XOR (1 · 0x9E3779B97F4A7C15) XOR (k · 0xD1B54A32D192ED03),
  all wrapping 64-bit.
- The generator is SplitMix64 from s.
- E/W's 26 cards are taken in deck order: spades A to 2, then hearts, diamonds, clubs.
- Fisher-Yates: for i from 25 down to 1, j = next() mod (i + 1), swap i and j.
- East gets the first 13 cards, West the rest.
- k counts every reshuffle dealt, accepted or not, so the stream is the same for every arm
  and for a perturbed pair (common random numbers).

## Scores (`rbb slam-bench score`)

```json
{"id": "...", "me": "N", "strain": "S", "primary": true, "cell": 571,
 "w_cell": 812.4, "w_sel": 1.35, "n": 100,
 "truth": {"p11": 0.9, "p12": 0.55, "p13": 0.08, "best": [6, 6, 6]},
 "arms": {"A0.L2": {"regret": [0.0, 0.0, 0.0], "info": {"p11": ..., "p12": ..., "p13": ...}},
          "A1.L2": {"regret": [...]}, "W": {...}, "check_best": {...},
          "check_provider": {...}, "fixed_vs_better": {...}}}
```

- One row per case, decision maker (`me`: North or South, each weighted ½) and strain
  decided: every suit with an 8+ fit, and NT.
- `primary` marks the best fit's strain, or NT without a fit.
- `regret` is `[imp_nv, imp_vul, mp]`.
- `plan_error` (with `score --counter-per-layout`; null otherwise): the trick counter's plan against the
  truth's own layouts for this strain: `{"n", "exact", "bias", "abs", "hist"}` (SCORER.md, "The trick counter's arms").
- `sensitivity` (with `score --sensitivity`, suit strains only) holds two objects:
  - `shapley`: per arm (`A0`, `A1`) and scoring, each clue's Shapley value, plus the regret
    with no clue (`empty`) and with all five (`full`);
  - `function`: the L4 base P(12) and P(13), and each move's change in them (`delta`).
- `grey` (with `score --grey`; null otherwise): per level `{whole, shape, honours, cards, slam, grand}`, see SCORER.md "Grey".
- The arms are in SCORER.md.
