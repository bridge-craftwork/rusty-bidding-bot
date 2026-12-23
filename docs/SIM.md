# The simulator (`crates/sim`, `rbb sim`)

Status: **built, not yet characterized or qualified** (2026-12-06).
ROADMAP 5.6 step 3 (Rick, 2026-12-06): the simulator is built first, then
characterized and qualified, before any design that uses it is finalized.
The decision-point and band design (rbb PR #110,
docs/phase-b/decision-points.md on `b3-design`) stays a draft until then.
Nothing here changes bidding: the engine does not depend on this crate,
and no rule calls it.

## What it does

Given a **position** (our hand and seat, the auction so far, dealer,
vulnerability, scoring) and a set of **candidates** (final contracts, or
our calls taken to end the auction), it

1. **samples** deals consistent with our hand and what the auction has
   shown about the other three seats;
2. **solves** them double dummy;
3. **scores** each candidate on each deal with the **referee**;

and returns per candidate the mean score, the mean IMPs and matchpoints
against the **static choice** (the candidate the rules would make; index 0
unless told) with standard errors paired over the same deals, and,
when asked, every deal's tricks and scores. It makes no choice: `best`
is the candidate with the highest mean by the position's scoring, for
information. A decider (switch rules, margins, bands) is a later layer.

### Sampler

The engine's knowledge after the auction (`Engine::review_with`, the
opponents' announced meanings heard by our seat; the same rows
`explain-auction --json` prints) becomes a **dealer3 script**: `predeal`
our hand, then one condition per other seat. This is a Rust port of
`probes/tools/sim_script.py`'s conditions and writes the same text:

- the seat's HCP and suit-length ranges, and balanced when known (always,
  as a cheap pre-filter);
- in `shown` mode (the default), every line of the seat's `shown` list
  (each call's `shows`, and `!(...)` for each alternative it passed over)
  parsed and written as dealer3. A term dealer3 cannot say (`wasted_hcp`,
  `quick_tricks`, `maybe`, a partner's term...) is relaxed by its
  polarity, so the dealt condition is always implied by the real one; the
  result records per seat how many lines were translated, partly
  translated or fell back, and which terms (`translation`);
- `ranges` mode uses the ranges alone.

**The script reads as the bidding does.** `script::script_for(&Position,
&[SeatInfo; 4], &ScriptOptions)` is the one place the text is made
(`Simulation::new` and `rbb sim --print-script` both call it; no dealing,
no solving). The conditions are the same as above, but named:

- one block a seat (`# ==== North ====`), a `#` comment naming each call
  (its position in the auction, the call, the rule's meaning text) above
  the definitions it produced;
- per call, `north_1D_shows` (what the rule shows), `north_1D_denies`,
  one `north_1D_not_1NT` for each call it passed over (the hand would
  have made that call had it qualified), and `north_1D`, their
  conjunction; a call with one definition only is named for the call
  (`north_2S`). A call made twice gets `_2`;
- helpers defined once a seat and referenced: `north_bal`,
  `north_len_pts`, `north_short_pts_S`, `north_sup_pts_S` (support
  points with spades as trump); a clause two groups both carry is
  `north_shared1`; the HCP and length ranges are `north_ranges`;
- one `condition`: the void pins of our hand and each seat's names.

Each name is a dealer3 variable, evaluated per deal and defined before it
is used (dealer3 `FILTER_LANGUAGE_STATUS.md`, "Variables"); comments are
ASCII `#` lines (suit symbols as letters). A definition is a line per
clause. The provenance of each `shown` line (call, role, the other call's
name and meaning) is `SeatKnowledge::shown_src` in the engine; knowledge
given as JSON has none and its lines go under `north_other`. Paste the
output into the dealer3 web page to read, deal and tally it.
The deals are the same as the old flat condition's (the same truth value
on every deal), so seeds and results did not move. `probes/tools/sim_script.py`
still writes the flat form; `sim_parity.py` compares the conditions list
(unchanged in the JSON), not the text.

The script is dealt **in process by dealer3's own engine**
(`dealer_run`, the crate `rbb deal run` uses). Sampling is rejection:
dealer3 deals at random and keeps the deals that meet the condition, up
to a budget of deals looked at (`--generate`, default 1,500,000 as in
the offline check). The result reports `requested`, `accepted`,
`generated`, the **acceptance rate** (accepted / generated) and `thin`
when the budget ran out first. No weighting by how well a hand fits the
calls: sim_script.py does not weight either.

**Dealing on threads** (`--deal-chunk`, `crates/sim/src/deal.rs`;
2026-12-06). dealer3 deals a script from a seed as one stream: a master
generator gives deal i its own seed and deal i is a function of that
seed alone. The stream is cut into chunks of 4,096 consecutive deals,
handed out in stream order; each thread runs one dealer3 run of its own,
on one thread, over the chunks it is given (a streamed source, one chunk
a batch: the script is parsed once a thread, nothing is handed off per
batch). The matches are gathered by chunk and read in stream order; a
chunk past the one that completes N is not dealt. So the deals, their
order and `generated` (the stream position of the N-th deal kept) are
exactly what the `dealer` binary deals for the script and seed, at any
thread count and chunk size. `--deal-chunk 0` lets dealer3 spread each
1,024-deal batch over the threads instead (same deals); that was the
only way before, and at the 0.04% acceptance of competitive and double
spots it hardly gained from threads (2 threads slower than 1: a deal
costs under a microsecond, so each batch is a millisecond of work handed
to a pool and gathered back).

**Empty and thin samples.** With no deal accepted the result says
`"empty": true` and `"best": null` (the means are zeros, not scores), and
the CLI says so on stderr. In `shown` mode, with fewer accepted deals than
`--fallback-below` (default: the deals asked for, so only a thin sample;
0 switches it off), the position is dealt again on the ranges alone from
the same seed and the result is that sample's, with `fallback` (`from`,
`below`, and the shown sample's `accepted`, `generated`, `dealer_seeds`);
the CLI says so on stderr. A sample with enough deals is unchanged.

Extra dealer3 text (`predeal` lines for hands or cards given, PBS
fragments) and extra per-seat conditions: `--extra TEXT|@FILE` and
`--seat-extra SEAT=COND` (repeatable; `extra` and `seat_extra:
["W=..."]` in a batch line), `Options::extra` and `seat_extra` in the
library, as sim_script.py's `--fragment` / `--fragment-cond`.

**The opponents' explanations** (`meanings`). The engine reads a text
for a call one of our rules reads as agreeing, narrowing, or replacing
our reading (another agreement: what the seat showed before plus the
text), and **ignores** it when it cannot stand with what the seat showed
before either; it then keeps our card's reading, which their hand need
not meet (the BEN tables' misfit, docs/phase-b/sim-qualification.md §3
item 3). With meanings given (even beside given knowledge) the result
carries `heard`: the counts by reading (`ignored`, `replaced`,
`narrowed`, `agrees`, `wider`, `unread`, `unparsed`) and every text with
its reading and what it says; the CLI notes ignored texts on stderr.
`agrees` and `wider` both say nothing our reading does not; `wider` is
a text whose HCP or a suit length it names (within what the seat showed
before) reaches past ours after the call (a point under our floor: the
engine replaces our reading only from two HCP or one card), `agrees`
one whose named ranges are ours. Total points are not compared.
`--their-explanations ignored` conditions a seat with an ignored text on
its own explanations alone (their ranges intersected, each condition a
`shown` line), `all` every opponent with a text that says something.
`calls` takes the same seats but replaces our reading call by call: the
engine's knowledge is cumulative, so each review row's new constraints
for the seat are put down to that row's call (a later call that
converts an earlier one rebuilds the list, and a constraint kept keeps
its call); the seat is then read again from nothing, each of its calls
with a text that says something by the text's conditions alone (our
reading of that call, its "would have bid X" denials included, goes),
every other call (an unexplained pass) by the constraints put down to
it. The texts are read first, so where a text contradicts our reading
of another of the seat's calls (a passed hand's "12-16 HCP" double) the
text stands; a clause that contradicts what the seat holds by then is
left out and listed in `heard.dropped` (`index:clause`); the deck's caps from
the other seats are not applied (the ranges are a pre-filter). With
given knowledge the per-call reading is still the engine's.
`heard.theirs` lists the seats. Default `off`. It changes the sample
only, never the engine's bidding.

**Tolerance on their explanations** (Rick, 2026-12-07). A robot's
explanation is a description, and its hands stray past the bounds it
states; `--their-tolerance PROFILE` (batch key `their_tolerance`,
`knowledge_heard_with` / `Tolerance` in the library) widens the bounds
before dealing, per opponent profile, as the doubling p has profiles.
The table is read at run time from `probes/their-tolerance.json` (here,
an ancestor or the main checkout; `--their-tolerance-file FILE`
replaces it):

```json
{"profiles": {"ben":   {"hcp": 2, "length": 1, "source": "..."},
              "brill": {"hcp": 0, "length": 0, "source": "0 until measured"}}}
```

`hcp` moves every HCP bound a text states out by that many points
(within 0-37), `length` every suit-length bound by that many cards
(within 0-13); an open end stays open ("5+ hearts" becomes 4+, "13-17
HCP" 11-19 under `ben`). Total points, balance and the flags are kept as
the text says them: a total-points bound is rare in the texts, and its
spread is not the HCP one. Only the texts are widened: the conditions a
`--their-explanations` mode (`ignored`, `all`, `calls`) takes from an
opponent's text; in `calls` the seat's unexplained calls keep our
reading as it is, and our partnership's readings are never touched. With
no profile (the default), or `--their-explanations off`, nothing
changes and the output is byte-identical to before. When applied,
`heard.tolerance` gives the profile and each widened text its
`tolerated` conditions beside `says` (what the text says).

### Solver

bridge-solver, one (deal, strain) a work item, the declarers a candidate
needs in that strain solved together on that thread's caches (each seeds
the next, as bridge-solver's own table solve does). A rayon pool of
`--threads` threads (0: `RBB_CPUS`, else every core). Results are
gathered in deal order, so **the thread count never changes the answer**.
The fitted p model needs par, so with `--p model` every deal's whole DD
table is solved (about 2-5 times the work).

### Referee

Our score for a candidate on one deal:

- **`--referee dd`**: at double dummy.
- **`--referee real`** (default): DD plus the real-play spread. For each
  of K = 200 quantiles, declarer's tricks are DD plus a delta (actual −
  DD) read from a table by level, strain class (NT, major, minor) and DD
  margin (clamped −4..3); a strain cell under 200 boards falls back to
  level and margin alone. Every candidate is read at the same quantile.
  The score is the expectation over the quantiles
  (`probes/declarer-dd/ab_rescore.py`, which this matches).
- **p** (TOOLS 2.2), applied per draw after the spread: when **our** side
  declares an undoubled contract that fails on that draw, it scores
  p × doubled + (1 − p) × undoubled, p at the drawn down count. The
  opponents' contract stands as the auction leaves it (doubling it is a
  candidate of its own), as in the offline check. `--p` is `band`
  (default: errors_p.py's band table, what the offline check used),
  `model[:PROFILE]` (doubling_model.py's fitted model, `default` the
  mean of brill and bba), `const:P`, or `none`.
- IMPs per deal are the mean over the quantiles of IMPs(candidate −
  static); matchpoints the mean of 1 / 0.5 / 0 for better / equal /
  worse. The candidate's own score is the mean of its points.

**The spread table is read at run time and never shipped** (Rick,
2026-12-06). Default: `--spread FILE`, else `$RBB_SPREAD_TABLE`, else
`.rbb-cache/declarer-dd/expert.json` in this directory, an ancestor, or
the main checkout (expert_delta.py's output from bridge_deals_db, which
has no licence: internal measurement only). Without a table `--referee
real` refuses and says so; it never falls back to DD silently. The
shipping table will come from our own robot play (ROADMAP 5.6 step 3).
The fitted p model is read from `probes/doubling-p-model.json` at run
time too (its expert profiles come from bridge_deals_db); the band table
is from robot data and is built in.

### Seeding and budget

- **Seed** = FNV-1a 64 of `rbb-sim/1|seat|hand|dealer|vul|scoring|auction`
  (canonical text: hand as PBN, calls as `1S P 2S P`). The rules and the
  cards are left out on purpose: variants of the rules or cards reaching
  the same position see the same deals (common random numbers). The
  candidates are left out too, so every candidate set at a position sees
  the same deals. `rbb-sim/1` is bumped when the sampler's stream
  changes. `--seed` replaces it; `--dealer-seed` gives dealer3's 32-bit
  seed exactly (for parity with `sim_script.py --seed`).
- **Budget in deals**: one batch of `--deals` (default 20; the offline
  check's 2d curve: N = 20 picks the 500-deal choice 92-95% of the time).
  The library's `Simulation::run_batch(n)` adds a further batch with a
  seed derived from the position's (`seed|batch b`), so batches never
  repeat deals and the whole run stays deterministic. No wall-clock
  deadline: that belongs to the seat service's decider.

## Interface

### Library

```rust
let pos = rbb_sim::Position::parse(hand, auction, dealer, vul, scoring, None)?;
let know = rbb_sim::knowledge(&engine, &pos, &meanings);   // or SeatInfo rows
let cands = vec![Candidate::parse("Pass", &pos)?, Candidate::contract("4S", &pos)?];
let r = rbb_sim::simulate(pos, &know, cands, Options { deals: 20, ..Default::default() })?;
// or: let mut s = Simulation::new(...)?; s.run_batch(20)?; s.run_batch(30)?; s.result()
```

`SimResult`: `candidates[]` (`name`, `call`, `contract`, `score`, `imps`,
`mp`, each `{mean, se}`), `best` (null when `empty`), `empty`,
`fallback`, `heard`, `static_choice`, `samples`
(`requested`, `accepted`, `generated`, `acceptance`, `thin`, `batches`,
`dealer_seeds`), `seed`, `referee`, `spread_table`, `p`, `conditions`
and `translation` per seat, `threads`, `ms` (`script`, `deal`, `solve`,
`score`, `total`), and with `per_deal` every deal: `deal` (PBN),
`tricks`, `score`, `imps`, `mp` per candidate (`par_ns` with the fitted
p).

### CLI

```sh
rbb sim AKJ32.5.AQ4.K932 -a "1S P 2S P 3H P" -d N -c 21GF-GIB -s IMP \
    --calls Pass --contracts 4S -n 20 [--referee dd] [--p band] [--per-deal]
rbb sim ... --print-script            # the dealer3 script, and stop
rbb sim --batch -c 21GF-DEFAULT --ew-card 21GF-GIB < positions.jsonl
```

Candidates: `--contracts` as sim_script.py reads them (`4S`, `3NTx`,
`4H:E`; without a declarer, the first of our side to name the strain,
else us: name the declarer of an opponents' contract), then `--calls`
(`Pass`, `X`, `XX`, `4S`, each taken as ending the auction).
`--static N` picks the static choice. `--knowledge FILE` gives the four
seat rows (N E S W, as `explain-auction --json` prints a row's `seats`)
instead of asking the engine.

`--batch` reads JSON lines: `{"hand", "auction", "dealer", "vul",
"scoring", "seat", "candidates": ["Pass", "4S", {"call": "3S"},
{"contract": "4H:E"}, "call:4S"], "static", "deals", "seed",
"dealer_seed", "per_deal", "meanings", "knowledge", "extra",
"seat_extra", "deal_chunk", "fallback_below", "their_explanations",
"their_tolerance", "id"}`, all but
`hand` optional (missing ones take the command line's), and writes one
result line each, in order, or `{"id", "error"}`. The engine, the spread
table and the p model load once.

### Hooks for qualification

- **No decider**: it only scores the candidates given; nothing in the
  engine calls it.
- **Threads**: `--threads` / `Options::threads`; determinism is tested
  at 1, 3 and 4 threads (`crates/sim/src/tests.rs`).
- **Deal budget**: `--deals`, `--generate`, `run_batch`.
- **Per-deal scores**: `--per-deal`.

## Parity with the offline tools

`probes/tools/sim_parity.py --check RUN_DIR` (a sim_offline_check.py run)
compares two layers:

1. **Recorded**: the knowledge rows the offline check recorded, given to
   `rbb sim --batch`, with the check's dealer3 seed and condition mode:
   each seat's condition text against sim_script.py's, and the first N
   deals' DD tricks against the rows dealer3 printed then.
2. **Live**: sim_script.py run now (explain-auction with the same rbb,
   the `dealer` binary dealing and scoring) against `rbb sim` on the same
   position and seed: mean scores (undoubled, and doubled if down against
   `--p const:1`), the IMP difference against the first candidate and its
   standard error, the deals accepted.

Results: see "Measurements" below.

## Measurements (2026-12-06)

First runs, on this Mac (12 cores, loaded: other jobs held 4 of the
gate's 10 tokens). These are early characterization numbers, not the
qualification: that needs pass marks set first (ROADMAP 5.6 step 3).

**Parity** (`sim_parity.py --per-type 2 --deals 100 --live 10`, the
offline check's run of 2026-12-05):

- **Recorded**, 20 decisions (2 per source and type; 18 in `shown` mode,
  2 rerun on `ranges` as the check did): every seat's condition text
  identical to sim_script.py's (20/20); the deals' DD tricks per
  candidate identical to what dealer3 printed then on all 1,957 deals
  compared (100 per decision, fewer where the check's own sample was
  thin). Same script and seed give the same deals in process as the
  `dealer` binary did, and bridge-solver agrees with dealer3's DD.
- **Live**, 10 random-source decisions at N = 50: sim_script.py and `rbb
  sim` accept the same deals (same counts, same acceptance), and the mean
  scores (undoubled, and doubled if down) and the IMP differences with
  their standard errors agree to sim_script's printed precision. At the
  time **dealer3's `imps()` was not the WBF scale** (it read DealerV2_4's
  upper bounds as lower ones, one IMP too many at the top of every band:
  40 points was 2 IMPs, 410-420 10, 1190 16), so sim_script.py's IMP
  figures were slightly off; on 3 of the 10 positions this moved the mean
  by 0.02-0.34 IMPs. **dealer3 1.2.0 fixed it** (dealer3#142): its
  `imps()` is now the WBF scale, the table `rbb sim` uses (`ddstats.imps`,
  as sim_offline_check.py and ab_rescore.py do), so the parity script
  compares sim_script against our per-deal scores converted with that one
  table, and needs a `dealer` binary of 1.2.0 or later.
- **Real play**, the same 10 positions at `--referee real --p none`:
  every deal's score and IMPs equal ab_rescore.py's reading of the same
  table (sac_rescore.quantiles, ddstats) exactly.
- **Translator**: the 160 `shown` lines in
  `crates/sim/tests/fixtures/shown.json` (sim_script.py's output on the
  check's knowledge rows) translate identically.

**Determinism**: the same position gives byte-identical per-deal results
and means at 1, 3 and 4 threads (unit test); a second batch draws new
deals. Not yet run on the droplet.

**Acceptance** (median over 6 recorded decisions a type, `shown`):
competitive 0.06%, double 0.09%, slam 0.45%, strain 0.8%, game 2.6%
(the offline check: 0.05%, 0.04%, 0.52%, 0.63%, 0.95%).

**Speed** (6 decisions a type, N = 100, real-play referee, ms a decision
and deals a second per thread):

| type | strain-declarer pairs | 1 thread | 6 threads | deals/s/thread (1 / 6) |
|---|---:|---:|---:|---:|
| slam | 1.0 | 484 | 129 | 207 / 130 |
| double | 1.0 | 884 | 229 | 113 / 73 |
| game | 1.2 | 1,413 | 330 | 71 / 51 |
| competitive | 2.0 | 1,664 | 412 | 60 / 41 |
| strain | 2.0 | 2,243 | 544 | 45 / 31 |

Solving is 4-14 ms a deal on one thread with one pair (about the offline
check's 10 ms a strain), and most of the time except where acceptance is
under 0.1%, where dealing reaches 0.3-0.4 s at 1 thread for 100 deals.
At N = 20 a decision is about a fifth of these: roughly 25-110 ms on 6
threads, which is within the 100 ms budget for most types; the
two-strain types and the hardest samplers are not. The single-thread
rate falls from 1 to 6 threads because the machine was shared.

**After the qualification's reports** (2026-12-06, the 300
characterization positions at N = 20, `--referee dd`, this Mac shared
with other gated jobs):

- Dealing on threads: byte-identical to dealer3's one-stream dealing on
  all 300 positions (and the 12 hardest, acceptance 0.004-0.04%, at 1, 2
  and 6 threads), and identical across 1, 3 and 6 threads. Deal time of
  those 12, ms summed (two runs): one stream 2,590 / 1,520 / 940 at 1 /
  2 / 6 threads; chunks 2,560 / 1,410 / 680. Per position at 6 threads
  the chunks take 28-87 ms against 31-124 ms.
- Fallback (default: below the deals asked for): 12 of the 300 fell back
  to the ranges (6 double, 4 competitive, 1 game, 1 slam); 4 stayed
  empty on the ranges too and say `empty`.
- The opponents' explanations, s8 BEN tables (300 competitive and 300
  double decisions of the B2 pool, BEN's texts as meanings, rbb 0.20.0's
  compiled-in rules, 21GF-GIB): of 2,555 texts the engine replaced our
  reading for 785, narrowed 822, agreed with 534, read 397 for calls no
  rule reads, could not parse 1, and **ignored 16** (13 positions). The
  real hands meet every hidden seat's condition on 47.3% (competitive)
  and 33.7% (double); `--their-explanations ignored` gives 47.7% /
  33.7%, `all` 58.0% / 43.7%. So ignored texts are not the cause of the
  misfit; conditioning the opponents on their texts alone recovers about
  a third of the gap to self-play's ~80%, and the rest is elsewhere (our
  side's readings, and what the texts do not say).
- `--their-explanations calls` and the `wider` split (the same 600
  decisions): fit 58.7% / 44.0% (competitive / double), against
  47.3 / 33.7 off and 58.0 / 43.7 `all` (both reproduced exactly).
  Replacing our reading only of the explained calls, and keeping it for
  the unexplained ones, gains almost nothing over the texts alone: what
  our reading of their silent passes adds is not what the misfit is
  (22 text clauses in 16 positions contradicted it and were dropped).
  Of the 534 agreeing texts, 60 are `wider` than our reading (a point
  past our HCP floor or top, or a card in a length they name) and 474
  the same. With the option off the output is byte-identical on the 300
  characterization positions (no meanings) and on these 600 apart from
  the split, `ms` and `threads`.
- **Tolerance on their texts** (2026-12-07, the same 600 decisions;
  fit: the real hands meet every hidden seat's condition; acceptance:
  accepted / generated dealing 20 without the real hands, median of the
  positions, with the positions that stayed empty):

  | mode | fit comp. | fit double | acceptance comp. | acceptance double | empty |
  |---|---:|---:|---:|---:|---:|
  | off | 47.3% | 33.7% | 0.045% | 0.024% | 13 / 22 |
  | all | 58.0% | 43.7% | 0.083% | 0.042% | 14 / 25 |
  | calls | 58.7% | 44.0% | 0.083% | 0.043% | 11 / 17 |
  | calls + ben | 85.0% | 84.7% | 0.754% | 0.929% | 3 / 1 |
  | all + ben | 85.0% | 85.3% | 0.754% | 0.929% | 3 / 1 |

  The `ben` profile (2 HCP, 1 card) reaches about the 89 / 85% the
  measurement study projected, and widening also raises acceptance about
  ten-fold, so the hardest samplers mostly stop coming back empty. With
  no profile the output is identical to 5d89cae's on the 600 (off, all
  and calls) and on the 300 characterization positions, apart from `ms`
  and `threads`; `sim_parity.py` still prints PARITY OK.

## Not yet

- Rollouts for non-final candidates (B2b): the engine bidding the rest.
- The opponents bidding on after our call, as a cost and as a gain.
- The decider: switch rule, margins, adaptive second batch, bands (PR
  #110, a draft until the characterization and qualification).
- WASM: not built for wasm32 (dealer3's `parallel` feature, threads).
- A licence-clean spread table from our own robot play.
