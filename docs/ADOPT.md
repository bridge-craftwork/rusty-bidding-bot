# `rbb adopt` and `rbb rescore`

One-shot measurement commands (design: the index-design note, Part 2). Rust
does the arithmetic; each prints one table and one `VERDICT:` line and exits 0.
Both are built on `crates/compare/src/errors.rs`, a port of
`probes/tools/errors_diff.py`, `errors_p.py` (the p-weighted contract errors)
and `doubling_model.py` (the p model's features and prediction), so the
verdict is what the Python tools printed.

## The errors core (`rbb_compare::errors`)

- `diff(base, variant, DiffOpts)`: the board-by-board comparison of two
  `compare --json` runs, as `errors_diff.diff`: cells (contract / doubling,
  actor / other, `contract actor p`, distance from par, side IMPs) by board
  halves, and a `Changed` row per board whose auction changed.
- `PModel`: `one` (taken as doubled), `default` (mean of the brill and bba
  models), any model of `probes/doubling-p-model.json` (compiled in;
  `--model-file` overrides), `p=0.03` a constant.
- `Target`: `dd` scores on DD tricks (listed first everywhere). `expert`
  (Rick, 2026-12-11) scores by bridge-solver's expert as-played distribution
  of the trick offset (tricks taken minus DD tricks, -3..+2 clipped) in each
  (class, strain, doubled, DD margin) cell; the errors are the expectation
  over it, tricks clamped to 0..13, and the p weighting applies on top. The
  distribution form ties DD on IMP partscores (+0.03), where P(make) alone
  loses 0.47 IMP a deal (bridge-solver's paired test), so P(make) is not
  used. The file is internal
  (`.rbb-cache/ppar/offset_dist_dedup.json` in the main checkout, gitignored,
  aggregates of bridge_deals_db; `--lookup` overrides). Never commit it or
  its numbers; the tests use a tiny synthetic offset file.

## `rbb adopt`

```
rbb adopt --rules ../bridge-common-conventions --base main --variant my-branch \
          --root /path/to/main/checkout [--expect 'Weak_*'] [--refactor] \
          [--ben-new RUN --ben-old RUN] [--target dd|expert|both] [--json out.json]
```

The adoption rule (WORKFLOW 5), word for word, thresholds in
`probes/adopt-sets.toml` (no new threshold):

1. `bid test` passes and the `compare --limit 50` tripwire has no board
   changed outside `--expect` (scenario globs);
2. each 100k set (o1, o2, i1, i2) and the pooled sum: the acting side's
   errors gain (p-weighted contract errors, or doubling errors with
   `--judge doubling`) is positive and both board halves are positive;
3. the BEN check, a call-out to `match.py --run NEW --paired OLD`: the
   interval's upper bound above zero and the mean not below -0.005.

Both scoring targets print by default (`--target dd|expert|both`). The
`VERDICT:` line is `ADOPT dd+expert (profile common)`, `ADOPT dd (profile dd)`,
`PENDING-BEN ...` (everything but BEN passes and BEN was not run) or
`KEEP (reasons)`. The profile named is the target whose tuning profile the
change belongs to (tuning profiles live in the pack, not here).
**The screen** (default; `--full` skips it): stage 1 runs the tripwire and the
sets marked `screen = true` (o1). A change that fails the tripwire, or fails o1
on any scoring target of the run, stops with `VERDICT: SCREENED-OUT (...)` and the
numbers, and the results record logs it; a change that passes goes on to the
other sets, BEN and bid test. `each_set` still decides the final verdict.

`--refactor` requires everything identical (`VERDICT: IDENTICAL`).

`--override "reason"` is Rick's call to adopt over a failing mechanical
verdict (an automatic ADOPT needs `each_set = true`): the line reads
`VERDICT: OVERRIDDEN (reason); mechanical: KEEP (...)`, the JSON carries
`override` and `mechanical_verdict`, and a results record
(`probes/results/adopt-VARIANT-over-BASE.toml`, via `results.py record`,
written in `--root`) logs the reason with each set's gain. `--record NAME`
writes a record without an override.

Runs go through `cpu-gate.sh -c 4`. Base runs are cached in
`<root>/.rbb-cache/adopt/` by rules commit (and binary fingerprint), so a
second variant against the same base runs only the variant. A `WORKTREE`
variant is never cached.

## `rbb rescore`

```
rbb rescore BASE.json VARIANT.json [BASE2.json VARIANT2.json ...] \
     --yardstick p:default,p:natural,p:one,p=0.03,ddimps,par,pmake \
     [--slice open=1N] [--by vul,actor] [--target dd|expert|both]
```

One row per (target, yardstick, group): changed boards, gain per board, sum,
even/odd board halves and the sum of each pair (the audit scripts' `[i1 / i2 |
even / odd]`). `pmake[:FILE]` is the expected IMPs under the expert
trick-offset distribution. The `VERDICT:` line says whether the sign is stable
across the yardsticks in every group, and where it splits.

## Parity

`rbb_compare::errors` against `errors_diff.py` on `floor-runs/c50-base.json`
vs `c50-tp.json` (46 changed boards): the same VERDICT figures, +271.0 IMPs
(halves +120.0 / +151.0) at p default, natural, brill and bba, +267
(+116 / +151) at p one, and +0 doubling errors. The models only differ on
boards with a failing contract above par; the run that exercises them (the
`audit1.py` cells of 1NT openings on the i1/i2 slices) is in the rescore PR.

`audit1.py` against `rbb rescore` on the rd-runs grid pair (i1, i2 base vs
good_eight-top, slice 1N openings, by actor vulnerability): every figure
agrees, e.g. IMP vul p default +364.5 ([i1 +140 / i2 +225 | even +129 / odd
+236]), nv +11.4; natural +364.2 / +23.9; one +1141 / +723; p=0.03 +378.6 /
+3.3; plain DD IMPs +516 / +324; distance from par +392 / -150.
