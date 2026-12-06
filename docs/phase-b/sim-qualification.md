# Simulator characterization and qualification

Status: **pass marks fixed 2026-12-06, before any qualification run.**
ROADMAP 5.6 step 3 (Rick, 2026-12-06): the simulator (`rbb sim`, rbb PR
#111, docs/SIM.md) is characterized and qualified before any design
that uses it is finalized (decision points and bands, PR #110; the B4
families). These marks may be tightened after characterization, never
loosened after a qualification run has been seen. A mark changed for any
reason is recorded here with the date and why.

## 1. Characterization (measured and reported, no pass mark)

On the Mac (under the usual load, through cpu-gate) and, once Rick
approves running there, on the droplet the seat service runs on:

1. **Time** per decision by type (competitive, double, game, strain,
   slam), N = 10, 20, 50, 100, threads 1, 2, 4, 6: median and p95,
   split into script build, dealing (and acceptance), solving, scoring.
2. **Sampler.** Acceptance rate by type; deals generated per accepted
   deal; the share of positions that hit the deal cap (thin sample).
3. **Fit of the real hands.** How often the real hidden hands satisfy
   the generated conditions, by type and by source (100k self-play, s8
   BEN boards, local Brill), with readings_check.py (8eb7d88).
4. **Shape of the samples.** For each hidden seat, the sampled hands'
   mean HCP and suit lengths against the real hands at the same
   positions.
5. **Stability.** Agreement of the choice at N = 10, 20, 50, 100 with a
   500-deal reference, and the IMPs lost when it differs (B2's quality
   curve, rerun on `rbb sim`).
6. **Referee calibration.** Where real play is recorded (the Brill
   dailies' played tables; the BEN-match tables), the referee's
   predicted score for the contract actually played (`--referee real`
   and `--referee dd`) against the score the table got, by contract type
   (partscore, game, slam) and strain class.
7. **Edges.** Positions with conventional calls in contested auctions,
   missing or unparsed opponents' explanations, very low acceptance:
   what the simulator does (abstains, relaxes, or misleads).

## 2. Qualification (pass marks)

A decision type is **qualified for live use** when every mark below
passes for it. A type that fails a type-level mark (4-7) may still be
used offline (distilled into primitives, 5.7); the engine-level marks
(1-3) must pass for any live use.

1. **Determinism.** The same position gives byte-identical output at 1,
   3 and 6 threads, on two runs, on the Mac; and identical between the
   Mac and the droplet (Linux x86-64) on the same binary version. 1,000
   positions across all types: **100%**.
2. **Parity with the offline tools.** On 200 B2 positions (40 per type),
   at the same N: the per-deal DD tricks equal `rbb dd`'s on every deal,
   the real-play per-deal scores equal `ab_rescore.py`'s exactly, and the
   chosen call equals `sim_offline_check.py`'s (WBF IMPs) on **>= 95%**,
   with every difference explained.
3. **Off means off.** With the simulator not attached, `rbb call
   --batch` on the BEN-match positions and `compare` on the 342
   scenarios are byte-identical to the same binary without the sim
   crate. (Rechecked by B3's identity runs once decision points exist.)
4. **Time budget.** On the droplet, at the N the type will use, p95
   **<= 100 ms** per decision with the threads the seat service can
   spare (measured, not assumed). A type over budget is not live; it may
   be live at a smaller N only if mark 6 still passes at that N.
5. **Sampler fit.** The real hidden hands satisfy the generated
   conditions in **>= 85%** of positions of the type, pooled over the
   sources weighted by how often the type occurs in each; and the
   positions that hit the deal cap are **<= 10%**.
6. **Stability.** At the type's live N, the choice agrees with the
   500-deal reference in **>= 90%** of positions, and the IMPs lost where
   it differs average **<= 0.15** a decision over all positions.
7. **Referee calibration.** For the type's contract classes, the mean of
   (actual score − referee's real-play prediction) is within **±0.15
   IMPs a board** (95% interval, deal-clustered) on the Brill dailies'
   played tables, and the real-play referee's error is no worse than
   the DD referee's. Classes with fewer than 300 boards are reported,
   not judged.

## 3. Results

(Filled in by the characterization and qualification runs, with
commits and run directories.)

### Droplet, 2026-12-06 (marks 1 and 4, preview)

Rick approved running on the production droplet (2026-12-06). This is a
preview: the binary is PR #111's head, not a release, and the timing sample
is small (10 positions a type at N = 10, 20, 50).

**Machine.** DigitalOcean "DO-Regular", **1 vCPU** (2.0 GHz, `nproc` = 1),
1,967 MB RAM of which ~620 MB available before the run (2 GB swap, ~710 MB
in use), Ubuntu 24.04.3, glibc 2.39. It runs the seat service (424 MiB
resident), BEN (220 MiB), Prometheus, Caddy and five small services. Load
0.00 before the run; seat service `GET /` 200 in 1-2 ms, `/healthz` ok.

**Binary.** origin/sim-engine `e696312` (PR #111). Linux x86-64 built in
`rust:1.98.1-bookworm` (linux/amd64, Colima), `cargo build --locked
--release -p rbb-cli` from `git archive` of that commit (CI's PR runs keep
no artifact), sha256
`5ec6123900839772ab403d90c8ac3dee45d949870157fbfb94071578bdaf749a`. Mac
reference: the same commit, `./dev-build.sh --ci build --release -p
rbb-cli`, rustc 1.98.1, sha256
`e6293e7f5fd2b230eac1671cf83ccc14a5ef144075022d99379d789040fb2940`.

**Positions.** 1,000 from the B2 pool (sim_offline_check.py's
`decisions.jsonl`, run of 2026-12-05): 200 a type, sampled with seed
20261206 (random self-play 699, s8 BEN boards 301), each with the check's
recorded knowledge rows and candidates, `per_deal` on, as `rbb sim
--batch` lines; default seeding (the position's FNV seed), `--p band`.

**What ran on the droplet** (`nice -n 19`, `--threads 1`, one chunk at a
time with a load and seat-service check before each, 6.2 CPU minutes in
all): 500 of the 1,000 positions (100 a type) at N = 5, `--referee dd`;
the 50-position timing set at N = 10, 20, 50 (`dd`); 10 of those at N =
20 with `--referee real` (the spread table copied in for the run and
deleted with the scratch directory). The full 1,000 at N = 5 would have
taken ~7 CPU minutes on its own, more than the agreed few minutes on a
production box; the other 500 are a second run when Rick wants mark 1
closed on the droplet.

**Determinism (mark 1).** On the Mac: all 1,000 positions at N = 5 at 1,
3 and 6 threads and a second 6-thread run, and the 50 timing positions at
N = 10, 20, 50 at 1, 3, 6 threads, and the 10 real-referee positions at 1
and 6 threads: **byte-identical** apart from the `threads` and `ms`
fields. Mac against droplet: **500/500** (N = 5), **50/50** at each of N =
10, 20, 50, and **10/10** with the real-play referee: byte-identical apart
from `threads`, `ms` and the spread table's path (`spread_table`, which
is the file name given). Per-deal deals, DD tricks, scores, IMPs and
matchpoints, the sampler counts and the dealer seeds all equal; no
floating-point difference between aarch64 macOS and x86-64 Linux. Mark 1:
**passes on everything run**; the droplet half covers 500 + 160 of the
1,000-position requirement.

**Time (mark 4)**, ms a decision, wall, one thread (the droplet has one
core, so `nproc` − 1 = 0: the seat service can spare no thread, and the
sim's one thread competes with it; no 2-thread row is possible). With 10
positions a cell, p95 is close to the maximum; the N = 5 row has 100.

| type | N | droplet median | droplet p95 | of which deal / solve (median) | Mac 1 thr median / p95 | Mac 6 thr median / p95 |
|---|---:|---:|---:|---:|---:|---:|
| competitive | 5 | 382 | 1,395 | 69 / 252 | 99 / 280 | |
| competitive | 10 | 632 | 1,126 | 64 / 464 | 215 / 343 | 73 / 109 |
| competitive | 20 | 1,233 | 2,180 | 87 / 1,000 | 350 / 572 | 93 / 146 |
| competitive | 50 | 2,938 | 4,549 | 179 / 2,464 | 830 / 1,346 | 188 / 319 |
| double | 5 | 178 | 3,322 | 83 / 58 | 54 / 973 | |
| double | 10 | 290 | 2,029 | 104 / 93 | 68 / 628 | 39 / 219 |
| double | 20 | 488 | 2,233 | 118 / 207 | 129 / 679 | 47 / 217 |
| double | 50 | 1,039 | 3,750 | 170 / 511 | 283 / 887 | 84 / 281 |
| game | 5 | 204 | 865 | 68 / 120 | 68 / 270 | |
| game | 10 | 394 | 1,375 | 93 / 293 | 97 / 379 | 46 / 163 |
| game | 20 | 688 | 3,733 | 71 / 594 | 205 / 974 | 70 / 285 |
| game | 50 | 1,823 | 8,821 | 78 / 1,751 | 512 / 2,206 | 129 / 535 |
| strain | 5 | 272 | 577 | 57 / 183 | 80 / 204 | |
| strain | 10 | 398 | 1,242 | 46 / 346 | 87 / 269 | 39 / 108 |
| strain | 20 | 639 | 1,666 | 50 / 576 | 174 / 449 | 53 / 142 |
| strain | 50 | 1,795 | 4,882 | 78 / 1,633 | 428 / 1,298 | 102 / 285 |
| slam | 5 | 133 | 419 | 56 / 63 | 41 / 126 | |
| slam | 10 | 240 | 381 | 74 / 89 | 51 / 99 | 32 / 55 |
| slam | 20 | 265 | 515 | 78 / 130 | 81 / 137 | 42 / 69 |
| slam | 50 | 886 | 1,769 | 143 / 721 | 202 / 328 | 66 / 113 |

Script build and scoring are under 1 ms. The droplet is 2.5-4 times the
Mac's single thread (the Mac shared with other gated jobs). The p95 tails
are the thin samplers (double: acceptance under 0.1%, dealing reaches 2-3
s; 1-5% of positions hit the deal cap) and two-pair solves (game,
strain). Real-play referee, N = 20, the same 10 positions: median 451 ms
against 509 ms with DD, total 6.5 s against 6.3 s (the spread adds no
measurable time).

**Memory.** Peak resident set of `rbb sim --batch`: 190 MB (10 positions,
N = 20) to 560-600 MB (100 positions at N = 5, 50 at N = 20) and **1.1
GB at N = 50**. During the N = 50 run the kernel paged out other
processes: swap in use went from 707 to 1,083 MB, and the seat service's
resident memory from 424 to 191 MiB (it stayed healthy: `GET /` 200 in
1.0-1.7 ms between chunks, 12.6 ms once just after the N = 50 run, 1.4 ms
after cleanup). Whether the growth is per batch (the solver's tables kept
across positions) or per decision is not yet measured; it matters for an
in-process sim in the seat service on a 2 GB host.

**Mark 4 verdict (preview).** On this droplet **no type meets p95 <= 100
ms at any N measured, N = 5 included**: even the medians are 133-382 ms
at N = 5. Not a close miss: about 4-30 times over at N = 20. On the Mac
at 6 threads, slam meets it at N <= 20 (p95 55-69 ms) and competitive and
strain come near at N = 10 (109, 108 ms). Live use on the seat service
needs a different host (several cores, 4 GB or more) or a far smaller
cost per decision; on the current droplet the simulator is offline-only.
The Mac figures here are a side product of the reference runs, not the
Mac characterization (§1 item 1), which is reported separately.

Run directory (Mac, not committed): `.rbb-cache/sim-qual/droplet-2026-12-06/`
in the main checkout: the position files, the Mac and droplet outputs, the
build log, the Linux binary, and the scripts (`make_positions.py`,
`mac_runs.sh`, `droplet_runs.sh`, `cmp.py`, `timing.py`).

## Sources

- ROADMAP 5.6 step 3 and 5.7a (Bands); docs/SIM.md (PR #111).
- Reviews 2026-12-06: sim-offline-check (B2, the quality curve and the
  85-95% fit of other types), readings-competitive (65-69% fit in
  competitive and double spots), declarer-vs-defence-dd (the referee),
  game-thresholds-ab (p-weighted real-play rescore).
- The 100 ms budget: PR #110 §2.3 (seat service online budget).
