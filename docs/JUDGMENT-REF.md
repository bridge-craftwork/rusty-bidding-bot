# BEN judgment reference: design (2026-12-12)

Goal: a fixed set of deals per judgment area. BEN-BEN bids them once and the
result is stored. Rusty-Rusty rebids them in seconds, and a table shows Rusty
minus BEN per area on the DD errors yardstick. The table gates nothing.

## 1. Areas and conditions

Spec: `probes/judgment-ref/spec.toml` (versioned). It holds macros
(`T(ns,s)` is the side's best DD tricks in strain s, `FIT`, `H`, `game_near`),
each area's `where`, quota, strata and `modules`, and the priority order.
Counts below are from `rbb select --from pavlicek:1M@0 --count` (1,048,576
deals, rotation 0, condition read for N-S). The full 10.49M index has about
10 times as many (slam: 737,686 matches in 1.4 s). Expanded conditions:
`/private/tmp/claude-501/judgment-ref/conds.py`.

| Area | Condition (N-S is the focal side) | 1M hits | After priority | Rusty modules |
|---|---|---|---|---|
| slam | `H(ns)>=27 && best fit/NT tricks >=11`; strata by best tricks 11 (stop at 5, the 6-over-5 decision) 42%, 12 (small) 42%, 13 (grand) 16% | 73,713 (7.0%) | 7.0% | slam/* (we.slam primitive, RKCB 1430, controls, Non-serious 3NT, quantitative 4NT), judgment slam layer |
| game | `22<=H(ns)<=27`, best game within one trick (M 9-10, m 10-11, NT 8-9 with an 8-fit for suits), no 12 tricks; makes 64% / fails 36% | 231,739 (22%) | 14.2% | invites and accepts (1NT/2NT invites, game tries, limit raises, 2NT/3NT rebids), NT-vs-suit choice, the game thresholds |
| compete | `18<=H(ns)<=22`, both sides an 8+ fit taking 8+ tricks, `-300<=par(ns)<=300` | 180,996 (17%) | 10.5% | competitive/* (free raises, competitive doubles, LAW-style 3-over-3, the sell-out judgment) |
| balance | `16<=H(ns)<=22`, N and S each <=11, N-S 8-fit, one E-W hand 12+ with partner <=8, part-score par | 65,110 (6.2%) | 4.5% | balancing (reopening X, 1NT, suit), protective ranges |
| preempt | an N/S hand with 5-10 HCP and a 6-8 card suit holding 2 of the top 4, `H(ns)<=24` | 110,661 (10.6%) | 8.3% | weak twos, 3- and 4-level openings, weak jump overcalls, responses (raises, 2NT feature/Ogust, new suit) |
| sacrifice | E-W make 4M or 5m with an 8-fit and no slam; N-S a 9+ fit taking 7+ tricks; N-S make no game. Par is the sacrifice in 32% (at none vul) | 76,013 (7.2%) | 7.2% | sacrifice and save judgment, 5-level decisions, and E-W's high penalty doubles |
| penalty | `20<=H(ns)<=26`, an E-W hand with a 5+ suit where an N-S hand holds 4+ with 2 of the top 4, and that E-W hand takes <=6 tricks in it | 84,861 (8.1%) | 8.0% | penalty doubles (low), the passes for penalty and their reopening X |

- **Merged or split.** High penalty doubles are scored inside **sacrifice**:
  they are E-W's doubles of N-S's saves and need the same deals. Low
  doubles keep their own area. **Balancing** stays separate from compete
  because its hand shape (values split thin, one E-W opener) is too rare in
  compete to measure. Small, grand and 6-over-5 stay one area with
  three strata.
- **Overlap.** 55% of the union fits more than one condition. Each record
  goes to one area in this priority order: slam, sacrifice, penalty,
  preempt, balance, compete, game. The column "After priority" gives the
  rates. The rare and specific areas go first, so the broad ones lose the
  shared deals, and every set is still at least 100 times its quota. The
  draw is a seeded shuffle of each area's remaining ids, without rotation.
- **Not auctions in disguise.** The conditions use only HCP, lengths,
  honours, DD tricks and `par()`. None names a dealer, an opening shape
  (no "15-17 balanced in N") or a seat order. Dealer and vulnerability come
  from the output board number, so they are independent of the condition and
  each vulnerability gets a quarter of the deals. `par()` is read at none
  vul only as a part-score band, which does not change with vul. Sanity
  check, which filters nothing: the report gives, per area, the share of
  boards where either table reached the decision (preempt area: someone
  opened or jumped at 2-4). A low share means the condition misses its
  decision.

## 2. Deal counts

slam 1,500 (500/600/400 by stratum), game 1,500, compete 1,500, sacrifice
1,300, penalty 1,200, balance 1,000, preempt 1,000. **Total 9,000.** At a
per-board s.d. of about 3 IMPs, 1,000-1,500 boards give an s.e. of about
0.08-0.1 IMP a board per robot.

## 3. BEN-BEN mechanism

`match.py --a ben:config=GIB-BBO --b ben:config=GIB-BBO --pbn <area>.pbn`
runs today, but it doubles the work. `with_cache` builds two `Cached`
robots, each with its own in-memory `AnswerCache` dict and its own pool, so
8 BEN processes start. Table 2 also misses, because B's dict never sees A's
puts, and is asked live again. The fix is a small change in
`probes/tools/match.py`, `main()`: when `a.b == a.a`, set `B = A` (one
pool, one cache) and skip the second `start`/`stop`. About 6 lines.
Table 2 then replays from the cache in milliseconds, and the IMPs are 0
by construction.

`judgment_ref.py ben` runs that on all areas through `cpu-gate.sh -c 4`,
with `--workers 4 --scoring IMP --resume`. It turns `boards.jsonl` (table 1)
into one PBS-shaped file per area,
`.rbb-cache/judgment-ref/<ben-id>/pbs/bba/JR_<area>.pbn`, in bba-cli's
layout: `% CC1`/`% CC2` set to `21GF-GIB.bbsa`, which is how Rusty bids
against BEN GIB-BBO in match.py; `[Auction]`, `[Contract]` and
`[OptimumResultTable]` from select. The run is keyed by `<ben-id>` (match.py's
`cache_ident`, which carries the BEN version) and the spec's version. It is
redone only when one of those changes. Every BEN answer also stays in
`.rbb-cache/match/answers/`.

## 4. Scoring

Rusty-Rusty and BEN-BEN are two complete tables, so compare's model fits
exactly: BEN-BEN is the "reference", and `rbb compare --pbs <dir> 'JR_*'
--par-all --json` rebids Rusty-Rusty. The DD tables are already in the
PBN, so this takes seconds. Per board, compare gives `reference_errors` /
`ours_errors` (`contract`, `doubling`, each `[NS, EW]`), `reference_class` /
`ours_class` (`crates/compare/src/parclass.rs`) and the first divergence.
For each area, `judgment_ref.py report` computes:

- **The verdict.** Both sides at a table are the same robot, so the
  "actor" is the area's focal role, not the first differing call:
  - slam, game, compete, balance, preempt: N-S contract errors;
  - sacrifice: N-S contract errors (the save), plus E-W doubling errors
    (high doubles);
  - penalty: N-S doubling errors.

  The contract errors are p-weighted with `errors_p.errors(..., pmode=True)`
  and its `--p-model` (default), as `errors_diff.p_contract_errors` does
  them; the doubling errors take the full gap. The report gives Rusty minus
  BEN in IMPs a board, with even/odd board halves, and the whole-table
  errors (both sides, both kinds) beside it.
- **Parclass shares** per robot: at par, short of slam, short of game,
  overbid, did not compete, no sacrifice, doubling only, wrong strain.
- **Reading list** (`judgment_ref.py diverge AREA`): the boards where the
  two robots' contracts differ, sorted by the error gap. Each shows the
  first differing call, Rusty's rule and BEN's call, and an
  `explain-auction` line. Read these before probing BEN with new hands, and
  keep any such probe small: `match.py --pbn` on a few dozen made-up hands.

Output: `results.json` (per area: n, both robots' figures, the difference
and its halves, the shares) and a text table. Display: one `[[judgment]]`
block per area in `probes/status-items.toml`, with `measure =
"judgment_ref:<area>"`. `status_data.py` reads `results.json` the same way it
reads `conv_ab`'s. Each tile shows Rusty minus BEN with its halves.

## 5. Runtime

- **BEN.** The 12-board timing sample was queued behind the gate and did not
  run in time (see the report). The estimate uses existing measurements:
  - Half-BEN matches ask BEN about 10.2 calls a board (101.7k for 10k
    boards). That is one table's worth, the same number of calls as a
    BEN-BEN table.
  - A live BEN call averages 1.1-1.3 s per worker (two uncached runs in
    `.rbb-cache/match/*/summary.json`).
  - The 1.64 s a board includes cache hits from earlier runs on the same
    deals, so it is optimistic.
  - These deals are richer (slam, competitive), so take about 11-12 calls a
    board: 12 × 1.2 / 4 workers ≈ **3.3 s a board**. That is Rick's "2×",
    though the reason is the cache, not the seats.
  - 9,000 boards ≈ **8.5 h wall at 4 tokens (≈ 34 core-token hours)**:
    one overnight run.
- **Rusty rebid and report:** under a minute.
- **Claude time** (build), about 6 h:
  - spec and select step: 1 h;
  - match.py change and a 20-board check: 0.5 h;
  - `judgment_ref.py` (ben / report / diverge): 3 h;
  - status tile: 1.5 h.

## 6. Questions for Rick

1. Which Rusty card: 21GF-GIB, matching BEN's GIB-BBO and match.py's
   default, or 21GF-DEFAULT? I propose 21GF-GIB.
2. Scoring IMP only, or MP too? MP doubles BEN's run.
3. Should the verdict be the focal role's errors, as above, or the
   whole-table errors? Both robots fill both sides, so the whole-table
   errors also count the opponents' share of each decision.
