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
4. **Time budget, per host** (changed 2026-12-09, Rick; was "on the
   droplet, p95 <= 100 ms"). Rusty has two modes (concept of 12-08,
   kept): **fast**, for the droplet, which Rick expects to see little use
   and which must not constrain live simulation, so it runs no live sim
   and needs no mark; and **advanced**, for the hosts that matter, each
   with its own limit:
   - (a) **Brill**: the seat service in Thorvald's combined image on his
     hosts. The limit comes from the time Brill allows a call and the
     cores and memory a seat may use there. **Design goals (Rick,
     2026-12-09): 1.5 s a call on average, 5 s for the slowest call.**
     The seat API allows 5 minutes a request; on Brill's dailies the
     robots take 5 ms (Brill) to 3.7 s (Micro Bridge) a call, BEN and
     WBridge5 about 1.2-2.2 s, and Rusty 0.14 s on Thorvald's host
     (12-08; 0.3 s before, on the droplet). No quota of cores is asked
     of Thorvald until the sim has shown that that much time pays.
   - (b) **The browser**: the WASM build in Bridge-Classroom and the web
     site, in a web worker so the page stays responsive. The limit comes
     from a measured per-decision time on a typical laptop and phone (to
     be established; the sim is not built for wasm32 yet, SIM.md).

   At the N the type will use, p95 per decision must be within the
   host's limit with the threads that host can spare (measured, not
   assumed). A type over a host's limit is not live on that host; it may
   be live at a smaller N only if mark 6 still passes at that N. The
   limits are fixed before mark 4 is run on a host; until then mark 4 is
   reported, not judged. Changed before any qualification run (the
   12-06 droplet figures below were characterization), so this is not a
   loosening after a run was seen.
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

   **Reading (Rick, 2026-12-07; set after the characterization run, so
   recorded as such).** This is a bias test:
   - The mean must lie within ±0.15 **and** its 95% interval must
     contain 0. The whole interval need not fit inside ±0.15.
   - "No worse than DD" compares the bias and the RMS error. Mean
     absolute error is reported, not judged: the real-play prediction
     is an expectation, never itself an attainable score, so MAE
     penalises it for that alone.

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
(2026-12-09: the droplet is now the fast mode and needs no live sim;
mark 4 is judged per advanced host, Brill and the browser.)
The Mac figures here are a side product of the reference runs, not the
Mac characterization (§1 item 1), which is reported separately.

Run directory (Mac, not committed): `.rbb-cache/sim-qual/droplet-2026-12-06/`
in the main checkout: the position files, the Mac and droplet outputs, the
build log, the Linux binary, and the scripts (`make_positions.py`,
`mac_runs.sh`, `droplet_runs.sh`, `cmp.py`, `timing.py`).

### Characterization (Mac), 2026-12-06

§1 items 1-7 on this Mac (12 cores, shared with other gated jobs), with
`rbb sim` at origin/sim-engine **`e696312`** (PR #111), built with
`./dev-build.sh build --release -p rbb-cli`. Every run went through
`cpu-gate.sh`, with the grant equal to the thread count for the timing
runs and 6 for the rest. Aggregates only. Run directory (not committed):
`.rbb-cache/simchar/2026-12-06/` in the main checkout: inputs, outputs,
`analysis.json`, `calib/` (item 6), `parity2.json`, and the scripts
(`scripts/`: `prep.py`, `run.sh`, `ana.py`, `calib.py`, `parity2.py`,
`edge.py`).

**Positions.** These come from the B2 pool: `sim_offline_check.py`'s run
of 2026-12-05 (`decisions.jsonl`, `sims.jsonl`). There are 30 per source
(s8 BEN boards, random self-play) and type, drawn with seed 20261206 from
the 1,052 decisions B2 simulated. That's 300 positions, each with B2's
recorded knowledge rows and candidates. I ran `rbb sim --batch` with its
defaults: `shown` conditions, the position's own seed, `--referee real`
with the spread table `.rbb-cache/declarer-dd/expert.json`, `--p band`,
`--generate` 1,500,000, cards 21GF-DEFAULT / 21GF-GIB (they don't matter
when the knowledge is given). Pooled figures are weighted by the type's
pool size in each source, the weighting mark 5 uses: s8 / random =
3,920 / 8,157 competitive, 3,171 / 4,961 double, 3,452 / 9,890 game,
1,583 / 4,407 strain, and 1,169 / 3,091 slam.

**1. Time.** Twenty positions a type (10 per source), wall ms a decision,
median / p95, real-play referee. The deal and solve split is the median
at 6 threads. "Thin" counts positions that hit the deal cap at that N.

| type | N | 1 thread | 2 threads | 4 threads | 6 threads | deal / solve at 6 | thin |
|---|---:|---:|---:|---:|---:|---:|---:|
| competitive | 10 | 103 / 431 | 99 / 279 | 44 / 158 | 40 / 132 | 22 / 21 | 1/20 |
| competitive | 20 | 210 / 668 | 166 / 715 | 73 / 219 | 64 / 194 | 26 / 30 | 1/20 |
| competitive | 50 | 445 / 1,425 | 363 / 1,191 | 145 / 442 | 120 / 336 | 38 / 63 | 1/20 |
| competitive | 100 | 977 / 2,626 | 732 / 1,837 | 272 / 710 | 237 / 567 | 58 / 125 | 3/20 |
| double | 10 | 75 / 284 | 88 / 345 | 31 / 112 | 32 / 98 | 19 / 5 | 1/20 |
| double | 20 | 119 / 428 | 108 / 563 | 46 / 161 | 41 / 147 | 24 / 9 | 1/20 |
| double | 50 | 280 / 1,277 | 235 / 1,414 | 88 / 392 | 72 / 349 | 38 / 18 | 3/20 |
| double | 100 | 554 / 1,488 | 421 / 1,223 | 157 / 420 | 127 / 393 | 64 / 39 | 4/20 |
| game | 10 | 88 / 383 | 78 / 211 | 45 / 134 | 42 / 114 | 20 / 20 | 0/20 |
| game | 20 | 153 / 679 | 103 / 418 | 56 / 216 | 53 / 195 | 20 / 27 | 0/20 |
| game | 50 | 312 / 1,465 | 214 / 910 | 96 / 393 | 84 / 294 | 21 / 56 | 0/20 |
| game | 100 | 630 / 2,756 | 382 / 1,561 | 166 / 637 | 143 / 513 | 22 / 105 | 0/20 |
| strain | 10 | 95 / 230 | 64 / 180 | 37 / 122 | 34 / 124 | 15 / 21 | 0/20 |
| strain | 20 | 164 / 367 | 99 / 237 | 58 / 132 | 53 / 149 | 17 / 36 | 0/20 |
| strain | 50 | 404 / 1,052 | 239 / 633 | 118 / 277 | 84 / 252 | 23 / 77 | 0/20 |
| strain | 100 | 830 / 2,157 | 451 / 1,186 | 202 / 493 | 177 / 398 | 27 / 156 | 0/20 |
| slam | 10 | 46 / 177 | 40 / 218 | 27 / 81 | 26 / 79 | 17 / 9 | 0/20 |
| slam | 20 | 68 / 287 | 59 / 164 | 34 / 97 | 33 / 85 | 21 / 12 | 0/20 |
| slam | 50 | 184 / 471 | 142 / 478 | 63 / 162 | 55 / 137 | 25 / 24 | 0/20 |
| slam | 100 | 380 / 914 | 271 / 814 | 107 / 263 | 89 / 240 | 28 / 43 | 0/20 |

Script build and scoring are under 1 ms everywhere. Each thread count
ran at a different time of day under a different load, so the columns
are not a clean scaling curve. Going from 4 to 6 threads gains only
10-25%. Dealing does not get faster with threads in the competitive and
double spots: at 2 threads the median deal time is higher than at 1
(competitive N = 10: 46 against 35 ms), and at 6 threads dealing is
still a third to half of the time. The p95 tails are the positions with
acceptance under about 0.01%, where dealing alone takes 0.1-1 s.

**2. Sampler** (the 300 positions; acceptance = accepted / generated).
The thin columns count positions with fewer accepted deals than N
within 1.5 million generated. For one position, the first N deals of a
larger run equal the N-deal run (296/296 checked), so thin at N is
exact from the 700-deal run.

| type | acceptance median (p10) | generated per accepted (median) | 0 accepted | thin at N = 10 / 20 / 50 / 100, pool-weighted |
|---|---:|---:|---:|---|
| competitive | 0.04% (<0.01%) | 2,170 | 2/60 | 4.4% / 5.5% / 9.9% / 15.4% |
| double | 0.04% (<0.01%) | 2,546 | 2/60 | 4.6% / 9.3% / 16.5% / 21.9% |
| game | 1.05% (0.06%) | 95 | 0/60 | 0% / 2.5% / 2.5% / 2.5% |
| strain | 0.41% (0.06%) | 243 | 0/60 | 0% / 0% / 0% / 0.9% |
| slam | 0.54% (0.04%) | 186 | 0/60 | 0% / 2.4% / 2.4% / 2.4% |

**3. Fit of the real hands** (readings_check.py, 8eb7d88: its run over
B2's whole competitive and double pool plus 3,000 positions of the other
types, rbb 0.20.0 knowledge, the same conditions `rbb sim` writes). This
is the share of positions where every hidden hand meets its seat's
condition, ranges and `shown`. The ranges-only share is in brackets.

| type | random self-play | s8 BEN boards | pool-weighted |
|---|---:|---:|---:|
| competitive | 79.4% (84.9) n = 8,157 | 47.8% (57.9) n = 3,920 | **69.1%** |
| double | 82.9% (86.8) n = 4,961 | 38.6% (46.1) n = 3,171 | **65.6%** |
| game | 91.3% (92.8) n = 1,427 | 81.0% (89.6) n = 521 | **88.6%** |
| strain | 91.6% (92.9) n = 746 | 79.7% (87.7) n = 261 | **88.4%** |
| slam | 93.1% (93.8) n = 452 | 86.3% (89.6) n = 183 | **91.3%** |

By seat, the opponents are the misfits in competitive and double spots
(LHO 87% / 82%, RHO 86% / 81%, partner 91% / 95%). In game, strain and
slam spots every seat is at 94-99%. **Local Brill: not measured.** There
is no decision pool from Rusty's Brill tables yet: sim_offline_check's
`collect` reads only the s8 match and bid-pbn output. Building one needs
Brill's meanings for the opponents' calls, which come from the cached
`/explain` answers only.

**4. Shape of the samples.** Over the 300 positions and all accepted
deals, by hidden seat: the bias of the sampled mean HCP against the real
hand, its mean absolute size, and how often the real hand's HCP and all
four suit lengths fall inside the samples' 5-95% range.

| type | seat | HCP bias | mean abs HCP diff | HCP in 90% range | lengths: mean abs diff | all lengths in 90% range |
|---|---|---:|---:|---:|---:|---:|
| competitive | partner / LHO / RHO | −0.14 / +0.05 / +0.09 | 1.3 / 1.3 / 1.2 | 91 / 97 / 93% | 0.60 / 0.61 / 0.61 | 79 / 91 / 90% |
| double | partner / LHO / RHO | −0.13 / +0.16 / −0.04 | 1.1 / 1.2 / 1.2 | 93 / 88 / 91% | 0.66 / 0.68 / 0.72 | 81 / 88 / 85% |
| game | partner / LHO / RHO | 0.00 / −0.12 / +0.12 | 1.1 / 1.7 / 1.5 | 97 / 87 / 98% | 0.53 / 0.75 / 0.75 | 95 / 97 / 95% |
| strain | partner / LHO / RHO | +0.04 / −0.07 / +0.03 | 0.9 / 1.8 / 1.6 | 98 / 95 / 95% | 0.63 / 0.74 / 0.74 | 90 / 93 / 90% |
| slam | partner / LHO / RHO | +0.01 / −0.35 / +0.34 | 0.9 / 1.9 / 2.0 | 98 / 93 / 93% | 0.57 / 0.86 / 0.86 | 92 / 83 / 88% |

There's no systematic HCP bias in any seat. The real hand usually sits
inside the sampled spread even where it fails a condition, so the
misfits of item 3 are mostly a clause the hand misses, not a wrong
center. The weakest cell is partner's lengths in competitive and double
spots (79-81% inside the 90% range).

**5. Stability.** This is B2's 2d curve on `rbb sim`, from 700 deals a
position: disjoint blocks of N within the first 200 deals, each scored
against the choice of deals 200-699 (best mean IMPs against candidate 0,
as B2 chose). Positions with fewer than 500 accepted deals are left out:
23 competitive, 29 double, 2 game, 3 strain and 5 slam of 60 each. So
the competitive and double figures cover only their easier half. Agreement
with the reference / IMPs lost a decision over all positions,
pool-weighted:

| type | N = 10 | N = 20 | N = 50 | N = 100 (2 blocks) |
|---|---|---|---|---|
| competitive | 91.6% / 0.063 | 93.3% / 0.040 | 94.1% / 0.025 | 98.1% / 0.007 |
| double | 93.9% / 0.056 | 96.9% / 0.022 | 97.8% / 0.003 | 100% / 0.000 |
| game | 91.8% / 0.074 | 95.2% / 0.031 | 97.2% / 0.007 | 97.8% / 0.006 |
| strain | 91.7% / 0.074 | 95.5% / 0.019 | 96.0% / 0.007 | 96.9% / 0.003 |
| slam | 88.0% / 0.159 | 89.8% / 0.085 | 93.4% / 0.033 | 93.9% / 0.035 |

This is close to B2's 92-95% at N = 20. Slam is the least stable: s8
slam loses 0.13 at N = 20.

**6. Referee calibration** (the Brill dailies' field PBNs,
`.rbb-cache/brill/<day>/*-field.pbn`, 2026-10-08 to 11-26). There were
31,227 played tables on 1,600 deals; 143 were passed out, leaving
31,084. For each table I scored the contract as played (level, strain,
doubled, declarer, vulnerability) against the table's own result, from
declarer's side. DD tricks came from `rbb dd`. The **real** prediction
is `rbb sim`'s real-play reading: the 200 quantiles of DD plus the
spread table's delta by level, strain class and DD margin, computed with
ab_rescore.py's functions, which docs/SIM.md shows equal `rbb sim
--referee real` exactly. The **dd** prediction is the score at DD tricks.
p is none: the doubling is as the table played it. Bias is the mean of
IMPs(actual − prediction); for real that is the mean over the quantiles,
which is 0 in expectation when the spread is right. The 95% interval is
clustered by deal. "abs / RMS" is the point error of the prediction's
mean in IMPs.

| contract class | tables | deals | actual − DD tricks | bias, real (95%) | bias, dd (95%) | abs / RMS, real | abs / RMS, dd |
|---|---:|---:|---:|---|---|---|---|
| all | 31,084 | 1,600 | +0.11 | −0.01 ± 0.10 | +0.28 ± 0.12 | 2.68 / 3.98 | 1.87 / 3.86 |
| partscore | 14,217 | 1,237 | +0.18 | +0.02 ± 0.09 | +0.36 ± 0.11 | 1.71 / 2.43 | 1.43 / 2.57 |
| partscore NT | 3,550 | 514 | +0.35 | +0.07 ± 0.24 | +0.63 ± 0.30 | 2.12 / 2.87 | 1.98 / 3.19 |
| partscore major | 6,236 | 816 | +0.14 | +0.09 ± 0.12 | +0.39 ± 0.14 | 1.63 / 2.32 | 1.30 / 2.40 |
| partscore minor | 4,431 | 722 | +0.10 | −0.10 ± 0.13 | +0.10 ± 0.15 | 1.48 / 2.19 | 1.17 / 2.24 |
| game | 15,451 | 1,268 | +0.07 | −0.03 ± 0.17 | +0.25 ± 0.22 | 3.35 / 4.74 | 2.24 / 4.60 |
| game NT | 5,513 | 708 | +0.12 | −0.12 ± 0.31 | +0.39 ± 0.40 | 3.73 / 5.16 | 2.68 / 5.09 |
| game major | 8,779 | 861 | +0.04 | +0.02 ± 0.22 | +0.15 ± 0.27 | 3.12 / 4.51 | 2.02 / 4.31 |
| game minor | 1,159 | 271 | +0.04 | +0.02 ± 0.57 | +0.26 ± 0.64 | 3.28 / 4.38 | 1.89 / 4.16 |
| slam | 1,416 | 282 | −0.09 | −0.25 ± 0.55 | −0.08 ± 0.60 | 5.09 / 6.53 | 2.27 / 5.53 |
| slam NT (reported only) | 220 | 71 | −0.17 | −0.44 ± 0.90 | −0.51 ± 0.81 | 4.76 / 6.07 | 1.75 / 4.76 |
| slam major | 817 | 170 | −0.09 | −0.08 ± 0.74 | −0.01 ± 0.84 | 5.26 / 6.80 | 2.49 / 5.91 |
| slam minor | 379 | 119 | −0.05 | −0.52 ± 1.06 | +0.01 ± 1.16 | 4.92 / 6.16 | 2.10 / 5.10 |
| doubled (any) | 1,334 | 329 | +0.31 | −0.33 ± 0.48 | +1.74 ± 0.57 | 4.62 / 5.57 | 3.31 / 5.46 |
| doubled, game or higher | 901 | 201 | +0.26 | −0.37 ± 0.57 | +1.47 ± 0.71 | 4.50 / 5.41 | 3.07 / 5.23 |
| declarer South (the entrant) | 11,870 | 1,132 | +0.06 | −0.12 ± 0.14 | +0.07 ± 0.16 | 2.62 / 3.94 | 1.79 / 3.77 |
| declarer North (Brill robot) | 8,070 | 933 | +0.03 | −0.23 ± 0.22 | +0.06 ± 0.27 | 2.78 / 4.19 | 1.97 / 4.11 |
| declarer E/W (Brill robots) | 11,144 | 897 | +0.22 | +0.25 ± 0.18 | +0.68 ± 0.22 | 2.67 / 3.87 | 1.89 / 3.78 |

In the Brill field declarers take more tricks than DD (+0.11 a table,
+0.22 when a Brill robot declares against the human entrant). The
expert spread table removes the DD referee's bias (+0.28 down to −0.01
overall, and +1.74 down to −0.33 on doubled contracts). The opposite
holds for the point error: the real-play expectation is between
results and never itself an attainable score, so its mean absolute
IMP error is larger than DD's, while the RMS errors are about equal.
**The BEN-match tables have no played results:** match.py scores at
double dummy, so they can't calibrate the referee.

**7. Edges** (the 300 positions, plus probes of single positions by hand
with `edge.py` and `rbb sim` on hand-made auctions):

- **No deals at all.** With a condition no deal meets (partner given
  30-37 HCP) or a budget that runs out, `rbb sim` returns no error. It
  sets `accepted: 0`, `thin: true`, every candidate's mean and SE 0.0,
  and `best` = the static choice. It abstains in effect, but only a
  caller that reads `accepted` knows. This happened in 4 of the 300
  positions (2 competitive, 2 double).
- **Few deals.** With 5 accepted deals out of 100 requested, it reports
  `best`, means and SEs from those 5, with `thin: true`. It doesn't
  widen the budget or relax to `ranges` on its own. B2 reran on ranges
  below 100 deals; `rbb sim` leaves that to the caller. So it can
  mislead a decider that ignores `thin` and the SE.
- **Terms it cannot say** are relaxed by polarity and counted. Over the
  300 positions, 46 of 16,554 `shown` clauses fell back and 3 were
  partly translated: `quick_tricks` (47 of the 49), `working_hcp` (1),
  `longest` (3 partial). 29 of the 46 are in slam spots.
- **Opponents' conventional calls and explanations.** `1H (2H) 3H (3S)
  P P` with 2H Michaels (EW 21GF-GIB plays it): no meanings, an
  explanation "Michaels: 5+ spades and a 5+ minor", and an unparsable
  "frobnicate the wombat" all give identical conditions, deals and means.
  The card's own reading wins, and the text is ignored for a call a rule
  already reads. The same holds for `1NT (2D) P P` with a free-text
  "both majors" explanation. A named convention the pack knows ("DONT:
  ...") switches the field on. It changes East's condition (diamonds 4+,
  one-suiter) and acceptance (0.08% to 0.28%), and the translation shows
  4 partial clauses (`longest`).

  **Correction (sim-engine 9104799):** the conclusion first drawn here,
  that an explanation contradicting the card's reading is silently
  dropped and that this is the s8 misfit of item 3, was wrong. The
  engine (`heard.rs`) already replaces our reading with theirs; it
  ignores a text only when it contradicts what that seat showed
  before. The Michaels test above is that case. On 600 s8 BEN
  decisions, of 2,555 texts: 785 replaced our reading, 822 narrowed
  it, 534 agreed, 397 were unread, 1 unparsed, and only 16 were
  ignored. The output now carries `heard` counts. So ignored texts do
  not explain the s8 misfit. A new option, `--their-explanations
  ignored|all` (default off), samples the opponents on their own texts
  alone with `all`. That lifts s8 fit in competitive / double spots
  from 47.3 / 33.7% (off) to 58.0 / 43.7%, still well short of about
  80% in self-play. The rest of the gap is open, to be attributed by
  seat and clause.

**Mark preview** (informational, not a verdict: the marks are judged
on the qualification run).

| mark | competitive | double | game | strain | slam |
|---|---|---|---|---|---|
| 1 determinism, Mac | 300/300 identical at 1, 3, 6 threads and a second 6-thread run, N = 20 with per-deal results, apart from `ms` and `threads` (raw bytes differ only there); with the droplet entry above: passes on everything run | = | = | = | = |
| 2 parity (200 positions, 40 a type, B2's seed and condition mode, `--referee dd --p band`, N = 100) | DD tricks 3,950/3,950 deals; choice = sim_offline_check's at N = 20 / 50 / 100: 40/40, 40/40, 39/39 | 4,000/4,000; 40/40 each | 4,000/4,000; 40/40 each | 4,000/4,000; 40/40 each | 4,000/4,000; 40/40 each |
| 5 fit >= 85%, thin <= 10% | **fails**: 69.1%; thin 5.5% at N = 20, 15.4% at N = 100 | **fails**: 65.6%; thin 9.3% at N = 20, 21.9% at 100 | passes: 88.6%; 2.5% | passes: 88.4%; 0-0.9% | passes: 91.3%; 2.4% |
| 6 stability at N = 20 (>= 90%, <= 0.15) | 93.3%, 0.040 (easier half only) | 96.9%, 0.022 (easier half only) | 95.2%, 0.031 | 95.5%, 0.019 | **89.8%**, 0.085: misses agreement at 20; passes at 50 (93.4%, 0.033) |
| 7 calibration, ±0.15 (95%), real no worse than dd | partscores: −0.10 to +0.09 by strain, intervals ±0.12-0.24: point within, interval within only for partscores pooled (+0.02 ± 0.09) | doubled game+: −0.37 ± 0.57, not within | game: −0.03 ± 0.17 pooled, by strain intervals ±0.22-0.57: not within | game NT / major: same as game | slam: −0.25 ± 0.55; NT under 300 tables |

Mark 2 is a partial preview. It checks the DD tricks and the choice on
200 positions. The real-play per-deal scores against `ab_rescore.py`
were checked exactly on 10 positions (docs/SIM.md), not yet on these
200. One competitive position had 95 deals rather than 100: B2 had
dealt that position with a 3-million budget and `rbb sim` with 1.5
million. That's a difference in the run settings, not in the code.

Mark 7 depends on a reading the marks leave open:

- **"Within ±0.15 (95% interval)."** If it means the whole interval
  inside ±0.15, then with 1,600 Brill deals only pooled partscores pass:
  the deal-clustered half-width is already ±0.09-0.17 for the large
  classes. If it means the interval contains 0 and the point estimate is
  within ±0.15, most classes pass. The exceptions are doubled contracts,
  slam, and partscore NT (+0.07 ± 0.24) at the edge.
- **"Error."** In bias, real is better than dd in every class. In the
  mean absolute IMP error of the expectation, it is worse in every
  class.

Rick to choose the reading before the qualification run. These are
questions about what the mark means, not changes to it.

**CPU** (`~/.cache/rbb/ledger.tsv`, grant × wall): timing 1 × 170 s +
2 × 122 s + 4 × 52 s + 6 × 44 s; determinism 6 × 140 s; the 700-deal
run 6 × 275 s; parity 6 × 36 s; `rbb dd` of the Brill deals 4 × 57 s.
That's about 3,800 token-seconds (**1.05 core-hours**), plus one
incremental build and a few single-position probes. The readings and
the item 3 fit reuse earlier runs.

### Misfit attribution (s8 BEN), 2026-12-06

Why the real opponents' hands on BEN's tables fit the samples so poorly
(item 3, and item 7's correction). `rbb sim` at origin/sim-engine
**`9104799`**, compiled-in rules, s8 on 21GF-GIB with BEN's texts as
meanings (as the 600-decision run of item 7), random self-play on
21GF-DEFAULT / 21GF-GIB. Positions: B2's pool (the same
`decisions.jsonl` as items 1-5 and readings_check.py), drawn with seed
20261206: 1,000 s8 and 600 random positions a type. Each position was
run through `rbb sim --batch` with one deal (`--generate 1
--fallback-below 0`) in both explanation modes, which gives the exact
condition parts it deals on and the `heard` report, and through `rbb
call --batch --knowledge` for the per-call knowledge. The truth is every
condition part evaluated on the real hand by dealer3. The attribution
is readings_check.py's (8eb7d88) for a seat on the engine's knowledge:
the call at which each finally failing clause first appeared. For a seat
conditioned on its own texts (`all`), it is each text's `says` lines
evaluated alone. The attribution agrees with the truth on every seat of
all 5,000 position-modes. Run directory (not committed):
`.rbb-cache/simchar/misfit-2026-12-06/` in the worktree that ran it
(`scripts/`: `prep.py`, `run.sh`, `attr.py`, `rep*.py`).

**Fit by seat** (share of positions whose real hand at that seat meets
its condition; "all" changes only the opponents):

| source | type | mode | n | fit | LHO | partner | RHO |
|---|---|---|---:|---:|---:|---:|---:|
| s8 BEN | competitive | off | 1,000 | 47.3% | 73.6% | 92.7% | 69.3% |
| s8 BEN | competitive | all | 1,000 | 61.2% | 82.5% | 92.7% | 78.9% |
| s8 BEN | double | off | 1,000 | 38.7% | 64.7% | 95.1% | 63.1% |
| s8 BEN | double | all | 1,000 | 47.5% | 71.6% | 95.1% | 70.1% |
| random | competitive | off (= all) | 600 | 78.8% | 93.0% | 91.3% | 91.5% |
| random | double | off (= all) | 600 | 83.2% | 93.2% | 95.3% | 93.2% |

These reproduce item 7's 47.3 / 33.7% (off) and 58.0 / 43.7% (all)
within sampling. **The misfit is BEN's two seats, and nothing else.**
Partner is a Rusty seat on both sources and fits the same on both (92.7
against 91.3%, 95.1 against 95.3%). LHO and RHO fail about equally
often, 26-37% of positions in the off mode against 7% in self-play.

**By cause.** Positions with a misfit from each cause, and in brackets
the points of fit recovered if that cause alone admitted the real hand
(it was the position's only cause):

| cause | comp. off | comp. all | double off | double all | random comp. / double |
|---|---|---|---|---|---|
| BEN's call, the hand outside its own text (all: every opponent misfit) | see the next rows | 34.8% (+31.5) | see the next rows | 50.3% (+47.6) | - |
| BEN's call, text `narrowed` our reading | 19.1% (+11.2) | | 23.5% (+11.4) | | - |
| BEN's call, text `replaced` our reading | 18.5% (+11.0) | | 22.1% (+11.3) | | - |
| BEN's call, text `unread` (no rule reads the call) | 8.5% (+3.4) | | 20.1% (+8.6) | | - |
| BEN's call, our `!(alternative)` clauses beside the text (`narrowed` / `agrees`, summed) | about 13.5% (+7.7) | (gone) | about 12.3% (+4.9) | (gone) | - |
| BEN's call, text `agrees` | 2.6% (+1.2) | | 3.9% (+1.2) | | - |
| BEN's text `ignored` | 1.0% | 1.2% | 0.3% | 2.2% | - |
| partner (Rusty) own call | 7.3% | 7.3% | 4.9% | 4.9% | 8.7% / 4.7% |
| opponents (Rusty) own call | - | - | - | - | 14.2% (+12.0) / 12.5% (+11.5) |

**By clause** (opponent seats in the `all` mode: the clause of BEN's
own text the hand fails; per 1,000 positions, competitive / double):

| failing clause | competitive | double | miss size |
|---|---:|---:|---|
| HCP below the text's floor | 391 | 661 | 1 HCP 253 / 376, 2 HCP 98 / 160, 3+ 40 / 125 |
| HCP above the text's ceiling | 56 | 73 | mostly 1-2 |
| suit length below | 87 | 179 | 1 card in 85-90% |
| suit length above | 47 | 71 | 1 card in 76-87% |
| `balanced` | 0 | 9 | |

By kind of call (seat-calls, competitive / double): an HCP floor missed
on a suit bid explained "Bidable suit -- ..." 125 / 146 and on a
natural raise or response ("Nat. -- 3+!H; 7-9 HCP") 116 / 231, on a pass
(EPBot's pass texts give the hand's cumulative range) 57 / 91, on an
opening 21 / 35; takeout and reopening doubles miss a 3-card floor in an
unbid suit 35 / 57. In the off mode the same failures show up under
`narrowed`, `replaced` and `unread`, since those carry the text's ranges.

What the off mode adds on top (opponent seats that fit their texts but
fail our reading: 187 of 2,000 competitive, 156 of 2,000 double) is our
own system laid on BEN's calls: the `!(...)` clauses for the calls our
rules would have made instead (100 / 75 seats), our total-point and
suit-quality clauses on a call whose text we narrowed (`hcp+length_points`,
`tp(S)`, `suit_points`; 101 / 83), and our tighter suit-length ends
(47 / 52). Two seats in competitive and 17 in double go the other way
(they fit our reading but not their text).

**Examples** (auction to the decision, BEN's call and text, the clause,
the real hand as HCP and S-H-D-C):

1. *BEN's hand below its text's HCP floor.*
   - `1H P 2H 2N P 3C P P` (decide 3H): 2H "Nat. -- 3+!H; 7-9 HCP",
     `hcp=7..9`, real 6 HCP, 6-3-2-2.
   - Openings: 1H "5+ !H -- 5+!H; 11-20 HCP",
     `hcp=11..20`, real 10 HCP, 4-5-3-1 (s8|2323); 1C "3+ !C -- 11-21
     HCP", real 10 HCP, 0-5-2-6 (s8|1458).
   - `P 1C 1S X 2S 3H 3S P 4S`: 4S "Nat. -- 3+!S; 8-10 HCP", real 7 HCP,
     4-4-3-2.
   - `P P 1S 2C ...`: 2C "Bidable suit -- 5+!C; 6-!D; 12-17 HCP", real
     11 HCP, 4-0-3-6.
   - `1D X 1S 2H 2S 3H P P`: the X "Takeout double -- 3+!C; 3+!H; 3+!S;
     12+ HCP", `S>=3`, real 17 HCP, 1-3-3-6.

   An independent parse of the same texts (readings_check.py's
   `parse_gib`) excludes the same hands on 549 of 551 (competitive) and
   907 of 919 (double) failing seat-calls. So meanings::parse reads the
   texts right; BEN's hands are outside BEN's own explanations. **BEN's
   explanation is too narrow** for the hands BEN's network actually bids:
   the texts are EPBot's descriptions of the call in its system, and BEN
   bids lighter. Of the HCP-floor misses, 65% (comp.) / 57% (double) are
   1 HCP, 71% / 67% are made up by length points (HCP + 1 a card over 4)
   and 88% / 85% by shortness points, so it may be that EPBot's "HCP"
   counts some distribution. That can't be settled from the outside here.
2. *Our system laid on BEN's calls.*
   - s8|9221: BEN passes in first seat, "-- ; 11- HCP" (`agrees`). Our
     base.bid:80 pass adds `hcp+length_points<=11` and
     `!(open 1C: 10+ HCP, 12+ total points ...)`. Real 11 HCP,
     2-4-2-5: in the text, out of our reading.
   - s8|1403: `P 1H 2C X` then BEN's Pass, "-- ; 9- HCP" (`narrowed`).
     advances.bid:201 adds `!(C>=4, hcp+length_points=7..10)` (we would
     have raised). Real 8 HCP, 3-3-3-4.
   - s8|472: 2S over 2H, "Bidable suit -- 5+!S; 12-17 HCP" (`narrowed`).
     vs-preempts.bid:81 adds `!(S>=6, hcp=15..16)` (our 3S). Real 15
     HCP, 6-2-3-2.

   **Our reading is wrong for BEN**: the negative inferences assume BEN
   would have bid what our card bids.
3. *Partner (Rusty): our reading against our own bidding.* Mostly
   takeout-double.bid:65 "Takeout: the unbid suits and 12+" (16 of 73
   competitive partner misfits; 19 in random self-play, where it also
   leads the opponents' misfits). Examples: X of 1S with 19 HCP 4-4-2-3
   (`S<=2`, `D>=3`); X of 1C with 12 HCP 3-4-3-3 (`C<=2`). This is the
   readings review's fix 2 (wide takeout doubles read as the narrow
   sibling). It is not BEN-specific.
4. *Not a cause:* texts meanings::parse cannot read (1 unparsed of
   2,555 in item 7; `unread` texts are read, as the call's only
   meaning), ignored texts (1% of positions), and the sim's condition
   builder (the attribution, which uses sim_script.py's translator on
   the engine's rows and the texts' `says` lines, matches `rbb sim`'s
   own condition parts on every seat; fallen-back terms are rare in
   these spots, item 7).

**What fixes would recover** (s8, from the `all` mode's 61.2 / 47.5%;
the same positions, a fixed rule rather than a fitted one; partner's
92.7 / 95.1% is the ceiling):

| fix (opponent seats conditioned on BEN's texts, `all`, then) | competitive | double |
|---|---:|---:|
| none | 61.2% | 47.5% |
| HCP floors − 1 | 74.0% | 65.0% |
| HCP floors − 2 | 79.2% | 72.0% |
| HCP floors as HCP + length points | 74.6% | 66.1% |
| HCP ± 1, lengths ± 1 | 82.2% | 74.5% |
| HCP floors − 1, lengths ± 1 | 79.8% | 72.5% |
| HCP ± 2, lengths ± 1 | **88.9%** | **84.6%** |
| HCP ± 3, lengths ± 1 | 90.7% | 89.1% |

So: (1) **condition BEN's seats on BEN's own texts** (`all`, or keeping
our reading only where the text is silent) recovers +13.9 / +8.8 points
by dropping our system's inferences on their calls; (2) **a tolerance on
BEN's texts** of ±2 HCP and ±1 card recovers a further +27.7 / +37.1.
With both, s8 is at 88.9 / 84.6% against self-play's 78.8 / 83.2%, and
the pool-weighted fit (with this sample's self-play figures) would be
about 82% (competitive) and 84% (double). The rest of the way to mark
5's 85% is then in self-play: our own reader/bidder mismatches
(takeout-double.bid:65 first), as in the readings review. A tolerance
loosens the sample for every hand, not only the ones BEN misdescribes.
It should be judged on acceptance and stability (items 2 and 5) as well
as fit, and on the other half of the pool, before anyone adopts it.

**rbb sim observations (sim-engine 9104799, not fixed here):** no
errors on 5,000 position-modes; `--generate 1 --fallback-below 0`
works as a cheap way to get the conditions and `heard`. Two design
points for the sim owner, not bugs. In `all` mode, `from_texts` replaces
the whole seat with the texts, so what our reading knew from calls
without a text (BEN's silent passes) is dropped too. And `agrees` covers
a text wider than our reading (the 11-HCP pass above), so `ignored|all`
can't tell "theirs is wider" from "same". A mode that keeps our reading
only for calls without a text, and treats a wider text as replacing ours,
would be fix (1) without the loss.

**CPU** (ledger): the batch runs 6 × 122 s, the attribution 2 × 150 s,
plus one release build (10 × 29 s): about 1,320 token-seconds, **0.37
core-hours**.

### Pre-solved deals (Pavlicek library), 2026-12-07

Rick (2026-12-07): "For the sim we could use the pavlicek 10m pre solved
deals." Richard Pavlicek's library (10,485,760 random deals with their
20-cell DD tables, (c) 2007 rpbridge.net, noncommercial use, unmodified,
credited; nothing of it committed) would remove the two costs found above:
DD solving, and dealing at 0.04% acceptance. The catch is that a live
decision fixes our 13 cards, which the library essentially never holds, so
our hand can only be matched by **class**. This measures what that costs.

**Setup.** The 300 characterization positions (B2's knowledge rows,
`shown` conditions). Conditions from `rbb sim --batch --generate 1
--fallback-below 0` at origin/sim-engine **`5d89cae`**: identical, all 300,
to those of `e696312` that the 700-deal run dealt on. A per-seat feature index of the
library (HCP, suit lengths, A K Q J T per suit; numpy, 6 s to build). Each
position, each class and each of the 4 rotations (any library seat can be
ours): the index prefilters on our class and the other seats' HCP and
length ranges, then dealer3 evaluates the exact conditions (the sim's
script without our `predeal`) on the rotated deals (`--input-deals`;
check: 1,175 of 1,175 deals the sim had accepted pass). Up to 500 passing
deals a class, in a seeded random order, are scored with the library's DD
tables by a numpy port of the sim's referee (`referee.rs`), equal to
`rbb sim`'s per-deal score, IMPs and MP on all 174,927 deals of the
700-deal run (largest difference 0). Classes of our hand:

- **a**: same shape (lengths by suit), same HCP;
- **b**: same shape, HCP ± 1;
- **c**: HCP ± 1, and in each candidate strain's suit the same length and
  the same A K Q J; the other suits' lengths the same as a set (NT-only
  candidates: the sorted pattern);
- **d**: a, plus the same A K Q J in the candidate suits and the same
  number of aces (NT-only: and kings);
- **R** (Rick's, added mid-study): A K Q J and length exact in every suit,
  spot cards free; **R′**: A K Q exact, the J a spot card. Both with **suit
  relabeling**: a library deal is also read under each of the 24
  relabelings of the suits, the conditions and the DD table relabeled with
  it (NT unchanged), so a record gives up to 4 × 24 = 96 views; one view a
  record is kept (Rick's ruling), the others counted.

**Leakage (question 4).** Every one of the 300 positions is itself a library
deal: the 150 random self-play positions are boards of
`rpdd-100k-offset1.pbn` (record ⌊(board − 1) × 10,485,760 / 100,000⌋ + 1),
the 150 s8 BEN positions are records 5,000,000 + board − 1 (all 300
checked by deal). The real deal meets every seat's condition in 248 of 300
positions, so without an exclusion it sits in its own sample, one deal of a
median 25 in class a. **Excluded, and every figure here is with them
out:** the four `rpdd_sample.py` sets in use (count 10,000 offset 0;
count 100,000 offsets 1, 30, 60: the 100k corpus and the 200k of the
doubling and sacrifice studies) and records 5,000,000-5,009,999 (every BEN
match so far; `.rbb-cache/match/` has no other start). 310,000 records,
3.0% of the library. Any later test set drawn from the library adds its
range to this list.

**1. Supply** (deals per position, 4 rotations, after the exact conditions;
estimated where a class had more than 300,000 candidates to evaluate):
median, and the share of positions under 20 and under 100 deals.

| type | a | b | c | d | R (96 views) | R′ (96 views) |
|---|---|---|---|---|---|---|
| competitive | 12; 65% / 92% | 38; 40% / 80% | 2; 85% / 90% | 0; 95% / 100% | 1; 90% / 95% | 9; 63% / 88% |
| double | 8; 70% / 98% | 24; 47% / 87% | 14; 55% / 75% | 0; 97% / 100% | 0; 93% / 100% | 3; 77% / 92% |
| game | 140; 18% / 42% | 413; 10% / 28% | 162; 20% / 37% | 5; 72% / 88% | 5; 73% / 93% | 52; 33% / 65% |
| strain | 40; 30% / 68% | 124; 17% / 43% | 42; 33% / 68% | 1; 83% / 98% | 2; 87% / 98% | 16; 55% / 82% |
| slam | 32; 38% / 70% | 94; 18% / 53% | 112; 25% / 50% | 2; 83% / 100% | 2; 83% / 98% | 10; 63% / 87% |
| all 300 | 25; 44% / 74% | 74; 26% / 58% | 32; 44% / 64% | 1; 86% / 97% | 2; 85% / 97% | 13; 58% / 83% |

The s8 BEN positions have more supply than self-play in game spots (b:
635 against 221) and about the same elsewhere. Zero deals: 10% of
positions in class a, 5% in b; 15% / 23% of competitive / double
positions in a.

**Rick's arithmetic for R.** For AKQxxx Kxx xx Qx (spots 432/32/3/2),
the views of the library where our seat matches, before the other seats:
**1,550 (R) and 3,773 (R′)**, as he estimated (1,500 and 3,900); 66 and
161 with rotations only, 14 and 36 as stored. Over the 300 positions the
median is 1,322 (R) and 7,234 (R′). **The other three seats' conditions
then keep about 1 view in 500-700:** a median of 2 deals (R) and 13 (R′)
per position, 52 for R′ in game spots. So "enough for game, strain and
slam" is refuted for R: 73-87% of game, strain and slam positions get
fewer than 20 deals; R′ reaches 20 deals in two thirds of game spots and
under half of the others. Competitive and double spots are too thin under
every class, as he expected.

**Rotations and relabelings (Rick's follow-up).** The deal as stored (1
rotation) against 4 rotations: the supply ratio (sum over positions) is
**3.9-4.3** in every type and class (3.7-5.9 in class d, a few deals). The
gain is the full 4: two rotations of one deal both passing is **≤ 0.1%** of
passing deals (classes enumerated to the end: 182-250 positions). With
rotations only, the median supply as stored is a quarter of the table's
(a: 6, b: 19). Under R / R′ the 24 relabelings multiply the hand views by
20-24 (1,550 against 66 for Rick's hand). Among records with a passing view,
1.5-11% have more than one (game the most: 1.44 / 1.34 views a record);
keeping one a record loses that little and the question of weighting by
matches hardly arises (≤ 11% of records). Relabeling was run for R and R′
only; for a and b the library is exchangeable over suits, so the expected
supply with relabeling is the table's times the number of orderings of our
shape (12 for 5-4-3-1, 24 for 6-4-2-1, 4 for 4-3-3-3). **Projected, not
run:** b would then have a median of 434 / 188 / 5,606 / 1,686 / 1,452
(competitive / double / game / strain / slam) and under 20 deals in 13% /
20% / 2% / 3% / 3% of positions.

**2. Accuracy.** The reference is the exact-hand `rbb sim` run of 700
deals: the choice (best mean IMPs against candidate 0, as item 5) on deals
200-699, on the positions with at least 500 accepted (37 competitive, 31
double, 58 game, 57 strain, 55 slam). The exact-hand rows are item 5's
blocks of N within deals 0-199, scored here with both referees (the real
row reproduces item 5, e.g. competitive N = 20 93.3% / 0.040). A library
row is the choice from up to 500 library deals of that class, judged on
the positions where the class gave at least 20 (the share in brackets);
"casc" takes the finest class with at least 20 (d, a, b, c in that
order). Agreement / IMPs lost a decision over those positions,
pool-weighted:

| referee | rows | competitive | double | game | strain | slam |
|---|---|---|---|---|---|---|
| dd | exact N = 20 | 94.8% / 0.031 | 93.4% / 0.071 | 92.6% / 0.090 | 95.8% / 0.036 | 93.9% / 0.124 |
| dd | exact N = 100 | 98.1% / 0.005 | 97.8% / 0.018 | 98.7% / 0.006 | 99.1% / 0.002 | 97.6% / 0.018 |
| dd | a, ≤ 500 deals | 87.9% / 0.144 (48%) | 92.4% / 0.063 (58%) | 86.1% / 0.174 (80%) | 96.7% / 0.017 (69%) | 89.8% / 0.233 (60%) |
| dd | b | 98.1% / 0.017 (85%) | 94.9% / 0.042 (78%) | 84.9% / 0.184 (91%) | 97.0% / 0.016 (87%) | 92.5% / 0.144 (88%) |
| dd | c | 100% / 0 (22%) | 87.8% / 0.087 (69%) | 88.1% / 0.183 (79%) | 97.4% / 0.008 (71%) | 95.8% / 0.067 (75%) |
| dd | d | 100% / 0 (7%) | 100% / 0 (5%) | 84.2% / 0.195 (27%) | 91.2% / 0.025 (21%) | 93.1% / 0.016 (21%) |
| dd | casc | 93.6% / 0.073 (85%) | 94.9% / 0.042 (82%) | 85.3% / 0.175 (94%) | 97.1% / 0.015 (88%) | 92.9% / 0.165 (93%) |
| dd | R | 100% / 0 (11%) | 100% / 0 (11%) | 96.8% / 0.011 (28%) | 100% / 0 (14%) | 93.1% / 0.144 (21%) |
| dd | R′ | 100% / 0 (46%) | 100% / 0 (44%) | 83.9% / 0.249 (69%) | 92.7% / 0.065 (49%) | 95.4% / 0.126 (39%) |
| real | exact N = 20 | 93.3% / 0.040 | 96.9% / 0.022 | 95.2% / 0.031 | 95.5% / 0.019 | 89.8% / 0.085 |
| real | exact N = 100 | 98.1% / 0.007 | 100% / 0 | 97.8% / 0.006 | 96.9% / 0.003 | 93.9% / 0.035 |
| real | a | 100% / 0 | 100% / 0 | 91.3% / 0.117 | 96.7% / 0.010 | 87.3% / 0.252 |
| real | b | 89.1% / 0.034 | 100% / 0 | 94.4% / 0.099 | 93.9% / 0.010 | 83.9% / 0.209 |
| real | c | 100% / 0 | 100% / 0 | 94.6% / 0.103 | 98.7% / 0.001 | 95.8% / 0.071 |
| real | casc | 93.6% / 0.018 | 100% / 0 | 94.5% / 0.102 | 94.0% / 0.009 | 84.8% / 0.196 |
| real | R | 100% / 0 | 100% / 0 | 100% / 0 | 100% / 0 | 100% / 0 |
| real | R′ | 88.7% / 0.088 | 91.3% / 0.011 | 95.0% / 0.078 | 92.7% / 0.035 | 85.9% / 0.121 |

(The real rows cover the same positions as the dd rows of the same class.)

**The price of the class.** With up to 500 library deals the sampling
noise is below exact N = 100's, so what remains is the class's bias, and
it is large where it matters: in **game** spots every class except R loses
0.08-0.25 IMPs a decision (exact N = 20: 0.03-0.09; N = 100: 0.006), and in
**slam** spots a and b lose 0.14-0.25 (exact N = 100: 0.02-0.04). Shape and
HCP leave out where the honours are, which decides games and slams. On the
same positions at N = 20, class b agrees 88.4% / 86.0% (game / slam, dd)
against the exact hand's 93.3% / 93.1%, losing 0.17 / 0.53 against 0.10 /
0.14. **Strain** spots (3NT against 4M) are the exception: a, b, c are
within 0.02 IMPs of exact. Competitive and double rows look perfect but
cover only the easier positions (a quarter to a half of 37 and 31, those
that also had a library sample) and say little. **R** (honours exact)
matches the exact hand wherever it has 20 deals, but that is 11-28% of
positions; R′ already gives up most of the gain (game 0.25 dd, 0.08 real).

**3. Speed and memory.** A live index: every (record, seat) hand outside
the test ranges, sorted by (ordered shape, HCP), 41.9M u32 entries (record
× 4 + seat, **163 MB**) and a 0.9 MB offset table; for the prefilter a u32
per hand of HCP and three lengths (**168 MB**); the hands and DD tables
from the 241 MB `.zrd`. A decision in class b (3 buckets), measured in
numpy on one thread on this Mac: bucket median 52,000 hands (p95
198,000), gather and range prefilter **8.6 ms median, 72 ms p95, 149 ms
max**, leaving a median of 222 deals to evaluate exactly. dealer3 reads
library deals with a simple condition at 0.57 µs a deal, so the exact
pass is well under 1 ms in process (the study ran dealer3 as a subprocess
per chunk, 250 µs a deal with its start-up and files, not a live
figure). Scoring is a table lookup. A Rust port would plausibly be a few
ms on the Mac and 10-30 ms on the droplet (2.5-4 times slower), within
100 ms. **Memory does not fit:** entries, features and the `.zrd` are
~570 MB, ~400 MB without the feature table (decoding the bucket's records
instead); the droplet has ~600 MB free with the seat service and BEN
resident, and the N = 50 sim run already pushed it into swap. A quarter of
the library (~100-140 MB) fits, at a quarter of the supply above.

**4. Leakage**: above. The excluded ranges must stay out of any library
index used by the sim, and a test set drawn from the library later adds
its range.

**5. Offline use.** Without a fixed hand the library has none of these
limits: a study conditions all four seats by class and has thousands of
deals in every cell, solved, for free.

- **Band-width tuning** suits it well: a band edge (an HCP or length
  threshold) is a question about hands across a range, and the library
  answers it by class directly at the cost of the prefilter (seconds),
  with deal-clustered halves for the verdict. It is still DD (the
  real-play spread can be applied as in `referee.py`).
- **Decision tables keyed by hand class.** Example, built here in 1.6 s:
  1NT (15-17) - 2NT (8-9, no 4-card major, no shortness), opener accepts
  or passes, keyed by opener's ordered balanced shape (28: 4333, 4432,
  5332 in each suit order) × HCP (15-17) = **84 cells**; 80,135 deals in
  all, at least 335 a cell (median 894), the mean IMPs of 3NT over 2NT at
  DD, vulnerable and not. Result: at 15 decline in all 28 cells non-vul
  (vul, accept in 9 of 28: the flattest 4333s and 5332s), at 16 accept in
  22/28 non-vul and 28/28 vul, at 17 accept always. The table is 84 ×
  (two signed bytes) under 1 KB, looked up live in nanoseconds. The
  opponents were left unconditioned and the cell is shape and HCP only:
  per (2) above, a real table for game decisions would need a finer key
  (honours in the long suit, tens and nines), which costs supply.

**Curated sets (Rick's suggestion).** A bundled set of our own, rotations
off, would be built from what limits supply here: the other three seats'
conditions keep one view in 500-700 of those matching our hand, so a set
pre-filtered by kind of auction (the opponents' and partner's shown
ranges for a family of positions, e.g. "they overcalled at the 2-level,
partner raised") stores only deals that can pass for that family; it
raises density, not the count, which still scales with the source
library.

**Recommendation: offline, plus a cheap live pre-check; not live via
hand-class lookup.** Where the library has supply (game, strain, slam)
the class costs 0.1-0.5 IMPs a decision in game and slam, several times
the exact N = 20 loss, and the class that avoids it (R) has 20 deals in
under a third of positions; where the sim is too slow (competitive,
double, 0.04% acceptance) the library is too thin under every class
(median 2-38 deals; with suit relabeling projected to ~200-400 for b, but
b's bias is untested there). A hybrid that uses the library for the
other seats cannot keep our cards. What the library can do live, at ~10
ms: tell from the class-b count whether the conditions are satisfiable
at all and roughly how often (the 4 positions with no deal in 1.5M, and
the thin ones), so the decider relaxes, waits or abstains before
dealing; and serve strain decisions (3NT vs 4M), where class b is as good
as the exact hand. The main use is offline: band tuning and decision
tables by class, which put the judgment into primitives (5.7) instead of
solving at the table.

Run directory (not committed; licensed data, this machine only):
`.rbb-cache/simchar/rpdd-2026-12-07/` in the main checkout: the feature
index (`index/`, 377 MB), `gen1.jsonl` (conditions), `supply.jsonl` and
`supply_r.jsonl` (counts and the library records used, by index),
`report.txt`, `report_r.txt`, `bench.json`, `nt_table.json`, and the
scripts (`scripts/`: `build_index.py`, `gen1.sh`, `supply.py`,
`supply_r.py`, `referee.py`, `check_referee.py`, `report.py`,
`report_r.py`, `bench.py`, `nt_table.py`). Python with numpy:
`~/venvs/pss`.

**CPU** (ledger): index 1 × 6 s, build 4 × ~50 s, supply 6 × 38 s, R / R′
6 × 20 s, table and bench 1 × 15 s: about 570 token-seconds, **0.16
core-hours**, plus single-position tests outside the gate.

## Sources

- ROADMAP 5.6 step 3 and 5.7a (Bands); docs/SIM.md (PR #111).
- Reviews 2026-12-06: sim-offline-check (B2, the quality curve and the
  85-95% fit of other types), readings-competitive (65-69% fit in
  competitive and double spots), declarer-vs-defence-dd (the referee),
  game-thresholds-ab (p-weighted real-play rescore).
- The 100 ms budget: PR #110 §2.3 (seat service online budget).
