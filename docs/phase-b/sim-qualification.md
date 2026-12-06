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

## Sources

- ROADMAP 5.6 step 3 and 5.7a (Bands); docs/SIM.md (PR #111).
- Reviews 2026-12-06: sim-offline-check (B2, the quality curve and the
  85-95% fit of other types), readings-competitive (65-69% fit in
  competitive and double spots), declarer-vs-defence-dd (the referee),
  game-thresholds-ab (p-weighted real-play rescore).
- The 100 ms budget: PR #110 §2.3 (seat service online budget).
