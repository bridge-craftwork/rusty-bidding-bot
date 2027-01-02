# Tools

What we measure with, what each tool costs, and the infrastructure that keeps long runs honest. How to *use* these to make a change is docs/WORKFLOW.md; where we're going is docs/ROADMAP.md. The command reference stays in CLAUDE.md.

*As of 2026-12-05.*

## 1. References

| Reference | What it gives us | How we run it |
|---|---|---|
| **Double-dummy par** | The yardstick for every contract | `rbb dd` (bridge-solver), cached in `.rbb-cache/dd.jsonl` |
| **BBA** (EPBot) | Reference auctions, 500 boards per scenario; convention scores | `bba-cli`, local; corpus in `../Practice-Bidding-Scenarios/bba` |
| **BEN** v0.9.0.5 | The strongest open-source bidder; our head-to-head opponent | Native, local (`ben_bid.py`, `.rbb-cache/ben`); also on the droplet for card play |
| **Brill** | Our partner and opponents in the dailies | Public `/bid` and `/explain` (one request a second); daily field PBNs by mail; **local Brill** (below) at full speed |
| **GIB** | Ranges of the GIB/BBO system | BBO's `gibrest` bidding tree (`gib_tree.py`), archived |
| **WBridge5** | Judgment probes; optional, by hand, Colima off | Parallels VM (`wbridge5_bid.py`) |
| **Expert humans** | Doubling rates, auctions | `../bridge_deals_db` (968K boards of expert team games; internal use only) |
| **Pavlicek's 10M deals** | Solved deals in a fixed order | Positions by record number (`--pavlicek START`) |
| **The Brill field** | 25 robots and some humans on the same boards daily | Field PBNs, `brill_field.py`, our Brill page; Bob Salita's Elo site |

**Local Brill** (2026-12-05). Thorvald Aagaard gave Rick pull access to
his private Brill image, `ghcr.io/thorvaldaagaard/brill:latest`, for our
own testing only: never redistribute, push or publish it, and keep it off
public hosts. `scripts/brill-local.sh start|stop|status|pull` runs it in
Colima on demand (no restart policy) at `http://localhost:5200`; `GET /`
is the health check (`/healthz` is admin-only, 401 from outside the
container). The tools take it with `match.py --b brill:url=local` and
`brill_probe.py` / `brill_replay.py --brill-url http://localhost:5200`;
the public service stays their default.
- **Speed:** a `/bid` ~8 ms median and `/explain` ~7 ms sequential
  (public: ~525 ms and ~845 ms, and our limit of one a second); 124 calls
  a second at one connection, 281 at two, 466 at four. A 200-board match
  against Rusty took 14 s at `--workers 4`.
- **Image:** linux/amd64 only (.NET 10), so it runs under Rosetta in
  Colima's aarch64 VM (4 CPUs, 4 GiB); it starts in ~20 s and holds
  ~2.9 GiB of the 4 GiB. More parallelism than four needs a bigger VM.
  Its CPU is the cpu-gate grant's: run under `./cpu-gate.sh -c N` with N
  workers.
- **Digest pinning:** answers are cached by the running image's digest
  (`.rbb-cache/brill-local/<digest 12 hex>/{bid,explain}/`,
  `.rbb-cache/match/answers/brill-local-<digest>.jsonl`), apart from the
  public service's (`brill-service/`, and `brill-public-<version>` in
  match). A `pull` that brings a new image starts a new cache; to run an
  old one, `BRILL_IMAGE=ghcr.io/thorvaldaagaard/brill@sha256:...`.
  The first image, `sha256:326fa2343a1b...` (Brill
  0.1.0+20261205.1013.gdd85e0c), matched the public service on 20
  `/bid` positions and 20 `/explain` auctions (162 calls) the same day,
  and 300 re-asked match positions were identical: Brill is
  deterministic.

### 1.1 Brill replay, several cards (2026-12-22)

`brill_replay.py` replays the dailies with today's Rusty and any number of
cards in one run, so the net gain or loss of each card is read off the same
boards:

    ./cpu-gate.sh -c 4 probes/tools/brill_replay.py --last 7 \
        --cards "Brill-GIB-BBO;21GF-DEFAULT;Standard-Modern-Precision-KK" \
        --brill-url http://localhost:5200

- **Cards:** `--cards` (`;` or `,` separated, repeatable) or `--variants
  FILE.toml` (`[[variant]]`: `name`, `card`, `ew_card`, `tuning`, `set`).
  A variant is `CARD[+tuning=P][+path=value]...`; `--tuning` and `--set`
  apply to all. A card field is set on a copy of the card JSON (a path the
  card lacks is refused). Stock cards come from this checkout's pack.
- **Boards:** `--since`, `--until`, `--last N`, `--events
  imp,mp,imp-sh,mp-sh`. Declare-only and defend-only events have no bidding
  and are skipped. Data is the main checkout's `.rbb-cache/brill` merged by
  day and file with the daily job's copy (`~/Library/Application
  Support/launchd-jobs/brill-daily/repo/.rbb-cache/brill`, read only), the
  larger file winning; `--brill-dir` replaces both. The report lists which
  directory each file came from.
- **Seats:** in the dailies Rusty is `[South]`, partner and opponents are
  Brill, also in the strongest-hand events (South holds the strongest hand);
  the report counts the seats by name and by the `Rusty:` notes to confirm
  it. A table where we hold both North and South replays both; one with an
  East-West seat is listed and skipped.
- **Brill is told nothing about the card**: it reads our calls by its own
  system, as live. Engine: `--rbb`, else the newest release build among the
  main checkout's and its worktrees (check it is the one you mean: a
  worktree build may hold unmerged work); its version and rules are in the
  report.
- **Output:** `replay-<card>.md/.json` per card (week, by event type, per
  day and event, origin of the first changed call, best and worst boards),
  and with several cards `replay-cards.md/.json`: overall and per event type
  per card (boards, auctions changed, net, change a board with 95% interval,
  even/odd board halves), the paired card-against-card table, and the
  biggest swings per card. Change = replayed minus actual DD score against
  the field; IMP events in cross-IMPs, MP events in MP% points, the overall
  row in IMPs with MP% x 0.12 (approximate). It measures bidding with DD
  play, with Brill's today's answers (see the determinism check).

## 2. Yardsticks



### 2.1 Par and the errors yardstick

Every contract is played double dummy and compared with par.
**Distance from par** alone counts a successful sacrifice or a penalty
double of an overbid as a loss, so judgment work uses the **errors**
yardstick (Rick, 2026-10-01):

- **Contract error:** an above-par contract that goes down undoubled is
  scored as if doubled, and the side it leaves worse off is charged.
- **Doubling error:** the gap between the actual result and that
  assumed one (failing to double, doubling a making contract,
  redoubling into a set), charged to the side it hurts.
- **Only the acting side** (Rick, 2026-10-31): a change is judged on the
  errors of the side that made the first differing call
  (`errors_diff.py`, VERDICT line). The other side's failure to double
  says nothing about the call. Its contract errors are weighted by the
  doubling chance p (2.2), not taken as doubled.

### 2.2 The doubling chance, p

"Taken as doubled" overcharges: robots and people double far less than
always. `p` is the chance the opponents double a failing contract above
par, so a contract is charged `p × doubled + (1 − p) × undoubled`.

- **Fitted, not a constant** (Rick, 2026-11-28: sacrifices expect a
  double, one-level part scores almost never do). `doubling_model.py` is
  a logistic fit on the auction type, the level, game or slam,
  vulnerability, the undertricks, and the doubler's trumps and strength.
  It is stored in `probes/doubling-p-model.json`.
- **Profiles by opponent:** brill, bba, natural (Rusty), expert-imp,
  expert-mp and expert-bam. The default is the mean of BBA and Brill.
  Use brill at the Brill Challenge and natural at a student table (Rick,
  2026-11-28 and 11-30).
- **The doubling error keeps the full gap** for now (option A; how to
  charge it is still open, ROADMAP 6).
- **Where p is used today:** the verdict is p-weighted (Rick,
  2026-12-05). `errors_diff.py`'s VERDICT line is the acting side's
  contract errors with p from the `default` profile (`--p-model
  PROFILE` for another), using `errors_p.py`'s code; `self_ab.py` and
  `conv_ab.py` take the same `--p-model`. The old p = 1 figure, "taken
  as doubled", is printed beside it for comparison, and `--p-model one`
  makes it the verdict again, exactly as before (for notes written
  before 2026-12-05; the ovc1m pair's +54 is +48 with p). `--judge
  doubling` is unchanged. `errors_p.py` still rescores any compare JSON
  with either yardstick. The real-play rescorer
  `probes/declarer-dd/ab_rescore.py` (compare pairs and, with `--match`,
  BEN match runs) applies p after the trick spread, the undertricks
  from the drawn tricks (same `--p-model`, plus `none` for no p).
  **p is not a setting in the engine yet.** `we.compete` uses fixed p
  constants (`compete.p_partscore` 30, `compete.p_high` 50, the percent chance
  that a failing contract is doubled). The design for a general p is one setting read
  by the valuation, plus a rule term `they.double_rate` (BIDDING-MODEL 3.15).
  It was not needed by any rebalance decision.

### 2.3 Where we measure

| Yardstick | What it is | Strength | Blind spot |
|---|---|---|---|
| **100,000 random deals** | Rusty against Rusty, the acting side's contract or doubling errors, halves must agree | Large and fast; finds every changed position | Both sides are Rusty, so a weakness both share costs nothing (the step 5 doubles: +889 here, flat against BEN) |
| **BEN match** | 10,000 Pavlicek boards from record 5,000,000, two tables with seats swapped, IMPs at DD, paired against the previous run (`match.py`) | Head-to-head against a strong, different robot; ±0.02 IMPs a board paired | Our 21GF-GIB card, Rusty partnering Rusty; no Brill partnership |
| **Brill replay** | Our past Brill tables with today's engine as South, Brill's live `/bid` for the rest, DD against the field (`brill_replay.py`) | The forecast for the dailies: Brill partner, Brill card, real boards | Slow (Brill's server, one request a second); only changed auctions |
| **Brill field** | Every entrant's DD cross-IMPs and MP% in the dailies, paired against each robot on the same boards (our Brill page) | The real ranking | ±0.2 IMPs a board after two months; slow to show a change |
| **Bob Salita's Elo site** | Independent rankings: Elo, Bidding (DD cross-IMPs, the same measure as ours), Par, Declarer, Defender, Lead | A second opinion with the same data | Same noise as the field |
| **Expert humans** | Doubling rates by auction type (bridge_deals_db) | The target for our own doubling | No partnership with Rusty |

**The sign of a paired BEN check (`match.py --paired`, flipped
2026-12-10).** `match.py --run NEW --paired OLD` prints NEW's A minus
OLD's A, IMPs a board, positive when the `--run` rules did better; the
output names both runs (`<run> - <paired>`) and the JSON carries
`"diff_direction": "run_minus_paired"`. Before 2026-12-10 it printed the
opposite, PAIRED minus RUN, so a figure quoted from a pairing run as
`--run NEW --paired OLD` before then has the wrong sign unless the note
says it was re-derived (the 2026-12-10 audit corrected the pack's notes:
#184 +34 on 9 boards, #187 +16 on 2; the bottom-review runs against the
v0.22.0 baseline are all gains, +38 to +95). The older reviews ran it as
`--run OLD --paired NEW`, which read NEW minus OLD then; rerun today,
those commands print OLD minus NEW. When in doubt, re-derive from the
two runs' `boards.jsonl` (mean `imps_a` on the shared deals).

**Card source differs by tool (2026-12-05).** `rbb compare` (the 100k
runs) reads the stock **`.bbsa`** cards. `match.py` and
`brill_replay.py` read the **JSON** cards. A setting that only the JSON
card carries, such as `preempts.vul_one_honour` (on in 21GF-GIB.json),
is off in a compare run unless the run adds `--ns-set`/`--ew-set`. Record
the card source in every registered result (6.3).

### 2.4 The Constructed Competition corpus and its gap hunt (2027-01-01)

Rick's request: a hand corpus for interference, and a tool that finds what
competition costs us and why.

`probes/tools/cc_corpus.py --deals N | --target M [--seed S --name X]`:
deals from one dealer3 script (`probes/cc-corpus/cc.dlr`, parameters per
level: N/S combined HCP, E/W's long suit and values), `rbb dd` decides the
level class of par (part-score, game, small or grand slam) and keeps the
boards where par is N/S's made contract; Rusty bids both sides
(`bid-pbn --json`) and only boards where **E/W are the intervenors**
survive (Rick, 2027-01-01): N/S make the first non-pass call and E/W then
make one. Boards where E/W opened are dropped and counted ("E/W opened"
in `summary.txt`): with E/W passing, arm P would hide their opening and
N/S would overbid. The dealer script is unchanged (keeping E/W hands from
opening would repeat the opening rules); the bidding filter decides.
`cc_gaps.py` applies the same rule to any input corpus, skipping and
counting the boards that fail it (the report's first line says how many). `--deals` counts dealer3 deals before the filters; `--target`
deals in rounds until M survive (quotas per class by `--ratio`, default
1:1:1). Output in `.rbb-cache/cc-corpus/<name>/`: `corpus.pbn` (DD table,
`[Par]`, `[Level]`), `bid.jsonl`, `manifest.json` (seed, script hash,
rbb version, rules number, counts per stage), `summary.txt`. Defaults and
their reasons are in the docstring; `--ew-suit 6` for pre-empt shapes.

`probes/tools/cc_gaps.py CORPUS.pbn --out DIR`: arm C (Rusty vs Rusty,
re-bid) against arm P (Rusty N/S, E/W always pass, driven with `call
--batch`), N/S's DD score, IMPs against par and the p-weighted contract
error for each; the gap scan's definitions (tier_gap_scan.py, imported) on
every N/S call of arm C. Each board is **gap**, **no-gap-worse** (arm C
worse than arm P by `--threshold` IMPs, default 1, with no gap) or
same-or-better, per level. Headlines read "C lost N IMPs to P", "C gained N IMPs on P" or "C and P
tied". `report.md`, `report.html` (sample hands of the
first two classes with both auctions, rules on hover, explorer links;
`boards/*.json` replay with `board_json.py --run`), `boards.json`.
**Same contract, doubled** (Rick, 2027-01-01): boards whose two arms reach
the same contract (level, strain, declarer) and differ only in a double or
redouble at the end are their own class, not gaps; their gap positions stay
listed in the board's section but are left out of the gap table totals (the
report says so). A board with only unconfirmed gap positions stays **gap**;
the report counts those. `--rules PATH [--rules-at REF]` goes to every
rules-reading rbb call (`bid-pbn`, `call --batch`, the gap scan), shown in
the report header; the gap-answer cache is keyed by it.
`--reference bba,brill` (off by default) forces arm C's auction to its
first E/W call and lets the robot bid the rest (all four seats) to see
where it parts from us; Brill only through the local container.
**Per-board figures (2027-01-01, Rick).** Every board carries its
double-dummy table (tricks by declarer and strain, from `rbb dd`) and par,
in `report.md` (a table of every board) and beside the hands in
`report.html`. The table follows the web explorer's style (`web/vendor/bridge-gallery/core/faces.js`
`ddTable`): a single NS row when N and S take the same tricks in every
strain (else N and S rows; likewise EW), suit symbols, par contracts'
tricks in bold, arm C's contract cell green, and a `Par: NS 4♠= (420)`
line (2027-01-01, Rick). The **featured boards** (the sample the page shows, never
the whole corpus; `--no-survey` skips this) also get:
- `two_hand_survey.py`'s single-dummy make % (1000 layouts of the other 26
  cards at DD, ~5 s a board, cached in `survey-cache.jsonl` of `--out`):
  game, small and grand slam in each strain with an 8-card fit and NT, the
  strains of both arms' contracts, and the best contract. **The survey
  ignores the E/W bidding**: the E/W layouts are not restricted to their
  calls, so a make % is the hindsight figure for the N/S pair, not a
  posterior after E/W's auction.
- "Judgment with both hands known": `rbb tricks count N S --mode dd|sd`
  for the same strains, P(10+), P(11+), P(12+), P(13).
- A fourth class, **P lucky**: arm P scored better than arm C, but the
  survey make % of arm P's contract is below the IMP break-even for its
  level (game 37% not vulnerable, 45% vulnerable; small slam 50%; grand
  slam 57%; part scores are not tested). It is a class of its own, not a
  flag inside gap or no-gap-worse, so those counts mean "a gap / a loss
  arm P did not merely gamble into" and a P-lucky board is not listed as a
  gap C failed to meet (its gaps leave the gap table too). The verdict
  needs the survey, so it is known only for surveyed boards: the sample of
  each class is filled in order of IMPs lost, surveying as it goes, and a
  class's unsurveyed boards keep their class. Reference answers
  (`ref-cache.jsonl`) and the DD cache are read from the main checkout's
  `.rbb-cache` when run from a worktree.

Yardstick caveats: the contract error is the bidding side's, p-weighted
(CLAUDE.md "Judging a change"); arm P has no opponent, so it is an upper
bound on what a better competitive auction can reach, not a target.
Registered as a result (6.3).

## 3. What each test costs

Wall time on this Mac (12 cores; cpu-gate runs one heavy job at a time
on 10 of them).
- **Measured** means timed on 2026-12-05 or taken from run logs.
- **Estimate** means derived from per-call rates.

| Test | What it answers | Time | Basis | Bottleneck |
|---|---|---|---|---|
| `rbb call`, `bid rules`, `explain-auction` | What we bid here, and why | under 1 s | measured | none |
| `rbb call --batch` | Many positions, one engine | ~5 ms a position (21 ms mean in the BEN match) | measured | none |
| `rbb grid` probe | How a decision varies with the hand, against BBA | ~0.5 s a spec | CLAUDE.md | none |
| bba-cli bidding a deal file | BBA's auctions | 500 boards in 1 s | measured | none |
| `compare` one scenario, `--limit 50` | Tripwire: did other calls change? | ~2 s | measured | none |
| `compare` all 342 scenarios | Against BBA, every scenario | ~45 s | CLAUDE.md | none |
| `bid test` (3,796 cases) | Regression: the pack's expectations | **4 min** | measured (241 s) | the whole pack every time; `bid test <module>` runs one module |
| 100,000 random deals, one variant | Net gain or loss in the acting side's errors | **4 min** with the gate free, ~8 min waiting | run logs, 12-04 | engine time; the base run is reusable |
| `errors_diff.py`, `match_families.py`, `match_game_split.py` | Verdicts and breakdowns from existing runs | seconds | measured | none |
| **BEN match, 10,000 boards** | Head to head, paired with the last run | **~3–4 min** with BEN's answers cached and 10 workers (192 s measured); 2 h 20 min before the cache | measured (s8 re-run, 2026-12-05) | Rusty's 102,000 calls; BEN only at positions a change creates (~0.3 s each) |
| BEN match, 2,000 boards | Quicker head to head, ±0.1 a board | ~28 min | estimate | BEN |
| BEN, one position (`ben_bid.py`) | What BEN bids here | ~0.3 s, plus model load | match logs | none |
| Brill `/bid` or `/explain` | Brill's call or reading | 1 s a request (our courtesy limit), cached forever | tool default | Thorvald's server |
| Local Brill `/bid` or `/explain` | The same, from our container | ~8 ms a call; 466 calls a second at 4 connections | measured | the Colima VM's 4 CPUs |
| BBA match (`match.py --b bba:card=Standard-Modern-Precision,cards=<pack>`) | Head to head against BBA with a .bbsa card; BBA's meaning of every call is kept as the explanation | ~0.55 s a board at 4 workers (bba-cli a process a call, ~30 ms; Rusty ~200 ms) | measured 2026-12-24 | Rusty |
| `bba_gap.py` + `bba_gap_report.py` | Where our reading and our calls differ from BBA's, call by call, on BBA's own auctions (both pairs one card); grouped by role and auction pattern | ~36 min for 2,400 boards at 4 workers (explain-auction a process an auction) | measured 2026-12-24 | BBA |
| `tier_gap_scan.py` | Gaps weighted by positions reached (docs/RULE-TIERS.md section 8.1): positions of ours where only a catch-all pass (or no rule) applies while a tier primitive (`we.compete`, `we.game`, `we.worth_*`, as `call --json` `tiers`) has a clear action; by tier, contested or not, who opened; confirmed by the board's double-dummy table; top positions. Input a compare JSON (`--compare`) and/or a PBN of played boards (`--pbn --us NAME --card CARD`); `--self-test` runs the synthetic fixture `probes/fixtures/tier-gap/synthetic.pbn` | ~20 min for `compare --limit 50` (17,000 boards, 170,000 positions) at 4 workers; seconds for a match PBN | measured 2026-12-30 | Rusty |
| Brill match, 200 boards (`match.py --b brill:url=local`) | Head to head against Brill | **14 s** at 4 workers (1,940 Brill calls) | measured | Rusty |
| `brill_probe.py`, 2,000 auctions | Where our reading of Brill differs | ~35 min first time, minutes after; ~1 min with `--brill-url` (estimate) | CLAUDE.md | Brill, 1 a second |
| `brill_replay.py` | Forecast in the dailies | ~1 h first run (about 8 Brill calls per changed board), minutes after; one day's tables in 6 s with `--brill-url` | estimate / measured | Brill, 1 a second |
| GIB tree (`gib_tree.py`) | GIB's ranges | 1 s a position, archived | tool default | BBO, 1 a second |
| WBridge5 | Judgment probes | ~1.3 s a call | Brill DecisionTime | a 10,000-board match would take ~3 days: probes only |
| Release build after an engine change | | a few minutes | estimate | compiler |

**Where the hours go.** A change today runs:
- the targeted tests (seconds);
- `bid test` (4 min);
- 100,000 deals (4–8 min);
- the BEN check (2 h 20 min, plus any wait for the gate).

That's about 2½–3 hours, 90% of it waiting for BEN. Since only one
heavy job runs at a time, a BEN check also blocks every other 100k run
for its duration.

**The fix, done 2026-12-05 (b64f1a1 on `ben-checkpoint`): cache BEN.** BEN is deterministic. Between s7 and
s8, all 101,439 BEN positions that occurred in both runs got the same
call, and s8 needed only 126 new ones. With a persistent answer cache,
a paired BEN check only asks BEN at positions our change created. That
makes it Rusty's ~102,000 calls (about 9 minutes on 4 workers, less on
more) plus a minute of BEN: **measured: 192 s at 10 workers, 310 s at 4, against 8,349 s; boards
identical, 500 live re-asks agree.** Brill's and GIB's answers are already cached this way.

**Other speedups:**
- Run `bid test` on the changed modules while working, and the full
  pack once before adopting.
- Reuse the 100k base run for every variant against the same head.
- Ask questions about BEN, Brill or BBA as single positions (seconds),
  not as a match.

**Human round trips cost more than any test.** These are the messages
between sessions and the waits for an approval or a ruling. WORKFLOW 9
removes most of them.

## 4. Simulation (dealer3)

Being built (ROADMAP 5.6). Simulation decides close calls by dealing the hidden hands consistent with the auction and scoring each candidate double dummy.

**The design: dealer3 does the simulation.** dealer3 is ours, and rbb
already reads scripts with its crates (`rbb deal run`). Its language has
everything a decision needs:

| Need | dealer3 |
|---|---|
| Fix our own hand | `predeal` |
| Match what each seat has shown | `hcp()`, suit lengths, `shape()`, controls, conditions |
| Play a candidate double dummy | `tricks(compass, strain)` (also `dds`), solved per deal and remembered |
| Score it | `score(vul, x4H, tricks)`, doubled `x4Hx`, redoubled `x4Hxx` |
| Compare candidates | `imps(score(...) - score(...))` |
| Par | `par(ns)`, nearly free once the deal is solved |
| Statistics over the samples | `average`, one- and two-dimensional `frequency` |
| Reproducible | `--seed`, threaded |

A decision is then a generated script:
- `predeal` our hand;
- one condition per seat from the engine's knowledge view, meaning what
  each call showed, read through the card;
- an `average` per candidate contract, plus the IMP difference between
  them.

Example: after 1S P 2S P 3H P (a help-suit game try), should we bid 4S or
3S?

```
predeal north SAKJ32.H5.D...
condition hcp(south) >= 6 and hcp(south) <= 9 and spades(south) >= 3 and ...
average "4S"  score(vul, x4S, tricks(north, spades))
average "3S"  score(vul, x3S, tricks(north, spades))
average "imps 4S-3S" imps(score(vul, x4S, tricks(north, spades)) - score(vul, x3S, tricks(north, spades)))
```

**The opponents' hands (Rick, 2026-12-05):** each opponent's condition
uses everything we know about their calls, in this order:
1. **Their explanation**, when they gave one. The engine already reads
   it: `--meanings` and `meanings::parse`, which handles Brill's
   `ranges :: text` standard and EPBot's "N-" tops. A named convention
   switches that field on in their card (`announced-names.toml`).
   - Where it narrows our reading, the two are intersected.
   - Where it contradicts ours, it replaces ours (engine item 13,
     `heard-replace`).
2. **Our reading of the same call**, under their card when we know it,
   otherwise ours. This is what we'd mean by the call.
3. **Their passes and non-actions count too.** A pass where they could
   have overcalled denies an overcall in *their* style. So the robot
   cards (Brill, BEN; ROADMAP 5.8) also model opponents: against BEN's light
   overcalls, BEN's pass denies less than ours would.

Explanations from robots can be loose or wrong, and some text won't
parse. For those, the condition falls back to our reading, and every
script records which source each seat's condition came from. The offline
check reports how often explanations were used and how much they changed
the decision. A seat whose conditions make sampling fail (too few
deals) is widened to our reading, and the event is logged: it usually
means a reading bug.

**The doubling chance, p:** a failing contract scores
`p × doubled + (1 − p) × undoubled`. Take `average` of `x4S` and `x4Sx`
and combine them with the opponents' p from the robot profile.

**What changes in the rules:** they still decide which calls the hand
qualifies for, and what each call means. At a marked **decision point**
the engine chooses among those calls by the script's averages, instead
of thresholds and priority ranks. Explanations stay the rule's own;
partner reads the call as now. The seed comes from the position, so
the same position always gets the same call. Tests stay stable, and the
BEN answer cache still works.

**Cost.** Our solver did 199 full tables (20 strain-declarer results
each) in 2.8 s wall, 15 s CPU: about 4 ms a contract on one thread. 50
samples × 2 candidate contracts is about 100 solves, roughly 0.1 s over
the cores. Limited to one or two decision points a board, that's fine
in the dailies (15 s a board) and for a person.

**The offline check** (`probes/tools/sim_offline_check.py collect | sim |
report`; docs/reviews/2026-12-06-sim-offline-check.md) finds the late
decision points in match.py runs and `bid-pbn --json` self-play, deals 700
hands a decision with `printrpt` of each candidate's DD tricks, and scores
today's rule, the range estimate and the simulation at N = 20/50/100 on
the actual deal (the deciding side's p-weighted errors), with BEN's choice,
the sampler's acceptance and the 2d curve (N-deal samples against a
500-deal reference). First result: competitive passes +0.86 and game
decisions +0.62 IMPs a decision; doubles of games +0.47 (not proven);
strain and slam nothing; N = 20 agrees with 500 deals 92-95% of the
time. Measured: about 10 ms a strain solved per deal with dealer3 under
load. B2b and B2c extend it.

**The readings check** (`probes/tools/readings_check.py run | bidder |
report`; docs/reviews/2026-12-06-readings-competitive.md) answers limit 1
below for the offline check's positions. For every position (not only
the simulated ones), it asks `call --batch --knowledge` with every step
kept, checks each hidden seat's range ends in Python and its `shown`
clauses in dealer3 on the real hand, and names each **culprit**: the
call at which a failure appears that's still there at the end. It records
the reading rule (file:line), the failing clauses and, for range ends,
by how much the hand misses. `bidder` asks which rule Rusty bid by with
the real hand there, to separate read-as mismatches. `report` groups the
culprits by reading rule and judges each against BEN's own explanation
and the GIB-tree and Brill /explain archives (nothing fetched). It also
estimates the share passing if the top N fixes were made. First result:
68.6% of competitive and double positions pass. In self-play, 96% of
failures are calls read by a different rule than chose them; against
BEN, 70% are BEN's hands outside BEN's own explanation.

**Limits, and how they're handled:**
1. **Samples are only as good as our ranges.** Where Rusty reads an
   auction too wide or wrong, simulation picks from the wrong hands.
   It will show which readings are off, which Phase A and the knowledge
   view then fix.
2. **The rest of the auction.** A call is often not the final contract.
   Start with decisions whose candidates are, or quickly become, final
   contracts: game or not, compete or pass, double or bid on, the strain
   at game, slam or not. That's where the big swings are. Bidding each
   sample out with Rusty comes later, if ever.
3. **Double dummy flatters declarer** slightly. Accept that first; fit
   a correction later on the solved-deal libraries if it matters.
4. **Textbook mode.** A student card may want textbook calls. The
   range-based primitive is the fallback when simulation is off, so it's
   still built, just second.

### Scoring a penalty double (Rick, 2026-12-05)

- **A double gives a trick away.** Declarer is warned about the strong
  hand or the bad break, so experts double normally only when they expect
  to set the contract by two or more. Double dummy doesn't know this, so
  the doubled candidate is scored with declarer making one more trick
  than DD. That one trick is a setting to be fitted: bridge_deals_db has
  actual results beside DD for doubled and undoubled contracts, so the
  real tip-off can be measured.
- **The scoring form changes the decision:**
  - **IMPs:** the risk is lopsided. A vulnerable 2S doubled and making
    scores 670 against 110, while setting it one more trick gains only
    100. So the decision is the expected IMPs of doubled against
    undoubled, using `imps()` (the WBF scale since dealer3 1.2.0; earlier
    versions gave one IMP too many at the top of every band).
  - **MP:** the double turns the board into roughly top-or-bottom. The
    decision is the chance it improves the score against the chance it
    worsens it: `average` of indicator expressions such as
    `tricks(...) < needed`.

**The tip-off, measured (2026-12-05):** in expert team games, the same
deal, declarer and contract, doubled at one table and undoubled at the
other (7,023 pairs), shows no trick given away. Declarer's
actual-minus-DD tricks differ by −0.013 ± 0.021 overall, and by
+0.056 ± 0.069 for 2-3 level majors (659 pairs). So the default is **no
adjustment**; the +1 trick is a sensitivity check only. Rick: if a robot
doesn't use the double in its card play, we don't adjust for it.
Whether BEN does is being measured (docs/reviews/2026-12-05-ben-play-doubled.md).

### Setting a condition on a double (Rick, 2026-12-05)

A condition on a double (trumps held, quick or defensive tricks, HCP,
our fit, what partner showed) is set by a **double-dummy feature
study**, not by eye: does the feature predict a set at DD, and does a
rule built on it gain against the call made instead? `probes/tools/double_features.py`
does it from one TOML config, so the next family (competitive part-score
doubles) is a new config, not a new script:

```
probes/tools/double_features.py run probes/double-features-sacrifice.toml --out DIR
```

1. **Positions.** Every call right after the opponents' bid (a double is
   legal) in tables that carry a DD table, where the config's `select`
   holds: Rusty self-play (`compare` JSON or `bid-pbn --json`), BBA's
   auctions of the same deals, expert team games (bridge_deals_db,
   internal only), the Brill field. Named `groups` narrow it, such as
   the rule's exact position and its neighbours for context.
2. **Reading.** `rbb call --batch --knowledge` at the config's rules
   (`--rules-at`) gives what the auction showed (partner's floor, our
   shown fit, their artificial calls) and the engine's own call there.
3. **Feature tables.** For each feature value: positions, P(set) at DD
   with a 95% Wilson interval, mean undertricks, the expected IMPs of
   doubling against the call actually made (below) with a 95% interval,
   and the MP figure
   P(better) − P(worse). Hidden features (`*_actual`: partner's HCP,
   the real fits) explain; only visible ones can go in a rule.
4. **Variants.** Each candidate rule is an expression over the
   features: the current rule, each condition dropped, thresholds moved.
   It is scored by doubles, sets, IMPs with an interval, and MP net,
   on the even and odd boards separately. A **sweep** moves one
   threshold; the value chosen on one half is scored on the other, and
   a threshold is kept only when that held-out figure still gains.
   `compare_to` adds each variant against a base rule, paired on the
   same positions; every interval counts a deal once (the Brill field
   has many tables a deal), so a difference is noise unless it clears
   that interval.
5. **Robots as opponents.** A `match` source reads a `match.py` run
   (Rusty against local Brill, BEN, ...): only the positions where
   robot A decides, each table read with the cards its seats play
   (probes/double-features-sacrifice-brill.toml). `profile_groups`
   prints what the opponents' bids were (their HCP, trumps, level,
   vulnerability, how often our contract made).

**The baseline is the call actually made** (2026-12-06, the default;
`baseline = "pass"` in the config or `--baseline pass` for the old
one). The double's outcome is their contract doubled at its DD result;
the alternative is the auction's real final contract at DD, scored for
the doubling side with its doubling as at the table. Where that is our
contract going down undoubled above par, it is p-weighted as the
contract errors are (p × doubled + (1 − p) × undoubled, the fitted
model, `--p-model`). Where the call at the table was itself a double,
the alternative is not seen and passing stands in. The pass figures stay
beside it in every variant and pairing, and each pairing splits the
positions changed by the call actually made (`act_kind`: pass,
double_left, double_pulled, game, raise, cue, rebid). Why: the
part-score study scored doubles against passing and recommended letting
the double beat natural rebids; in play the double displaced our own
game, raise or rebid, and the replay lost 3,111 doubling errors
(docs/reviews/2026-12-06-partscore-double-restudy.md). Positions from
self-play bid by older rules carry `actual_is_rusty` (the table's call is
the engine's call today); only there does the auction after the
position continue from the call the double would replace, so retro-check
a rule change on that group too. Where the engine's own double was the
call at the table its alternative is the stand-in pass, so judge a rule
by its pairing against the current one, not by its total across
populations.

The rescore is otherwise static: their contract doubled at its DD
result, no redouble, runout or trick given away (the tip-off above).
Bidding on is shown as context. Self-play overstates a double
where Rusty's opponents are lighter than real ones (the sacrifice
double: doubling every one of Rusty's sacrifices gains in self-play),
so a verdict needs the expert and BBA populations to agree in sign,
then the 100k and the BEN check as for any doubling change (WORKFLOW 4).
Features read from other bidders' auctions (partner's shown floor) go
through our engine's reading of their calls. First use:
docs/reviews/2026-12-05-sacrifice-double-features.md. Second:
docs/reviews/2026-12-06-partscore-double-features.md
(`probes/double-features-partscore.toml`). It added an MP figure
against a par field (`mp_par`) beside the pairwise one: the pairwise
figure is P(set) − P(make) and blind to vulnerability, so judge MP
conditions on `mp_par`. The current rule is the engine's own double
for the hand (`rusty_pen`, from the knowledge step), not a replica.
Its two recommended steps failed the replay. The restudy against the
call actually made (docs/reviews/2026-12-06-partscore-double-restudy.md)
predicts the replay's signs, and is the default since.

### Rollouts for early calls

They need one thing the late decisions don't: a **rollout**. "1S or
pass" isn't a contract, so each sample's auction is bid out to its end
after each candidate, then the final contract is scored double dummy.
The rollout bidder is Rusty itself: our side on our card, the opponents
on their card or robot card. That evaluates the call by what actually
follows it, including our own later judgment.
- **Cost, offline:** about 10 calls × 5 ms a rollout. 50 samples × 2
  candidates is about 5 s of CPU a decision, under a second on 10
  cores. 1,000 decision points is about 10 minutes of gate time.
- **Cost, live:** limited to a few close spots a board, so within the
  dailies' 15 s a board. Fast enough for a person only if capped at
  20–30 samples.

### What triggers a simulation

The trigger is fitted, not guessed. Run the simulation offline at every decision point of a decision type, record where it disagrees with the rules, whether that gains on the actual deal, and the CPU it cost. Then fit a simple trigger on features the engine has at the decision:
- how far the hand sits from the rule's threshold;
- how many calls the hand qualifies for;
- the priority gap between them;
- the decision type, the level, vulnerability and the scoring.

The trigger chosen is the one that buys the most IMPs per CPU second,
since CPU is the budget (WORKFLOW 6). That gives each decision type a
"simulate when" rule and an expected gain and cost. It can be one
setting (a simulation budget: off, close calls, generous) and tuned
like any other.

BEN does the same thing its own way: it simulates when the network's
second choice scores above a threshold that falls as the auction goes
on (`search_threshold`, from 10% on the first call).

### How many deals a decision needs (Rick, 2026-12-05)

The samples a decision needs depend on how much the auction has
already said.
- **Deep in a slam auction after keycard answers,** the hidden hands
  are tightly bounded, so a few dozen deals settle it.
- **"Open this hand or not?"** leaves three hands almost unknown and
  needs a rollout. The IMP difference between the choices is small and
  noisy, so it may take 100 to 1,000 times as many deals for the same
  confidence.

**Measured per decision type, offline:**
- Run each decision at a large reference N (e.g. 2,000 deals, or
  20,000 for openings).
- Then re-run at N = 10, 20, 50, 100, 200, 500… with different seeds.
- Record how often the small-N choice agrees with the reference, and
  the IMPs lost when it doesn't.
- The result is a curve per type: deals against decision quality, and
  the N needed for, say, 95% agreement. dealer3 gives the spread too:
  `average` of the IMP difference and of its square gives the
  variance.

**Online, the sample count adapts.** Deal in batches of 20 and stop as
soon as the 95% interval of the IMP difference between the best two
candidates excludes zero, or at the type's cap. Clear decisions stop
after one or two batches; only the genuinely close ones spend the
budget.

**Offline versus online:**
- **Online** simulation is for decision types whose curve reaches good
  quality within the time budget: late, well-described decisions such
  as game, slam, compete or double after several calls.
- **Offline** simulation is for the rest: openings, overcalls, first
  responses. There, large offline runs characterise the decision across
  hand features: HCP, shape, suit quality, seat, vulnerability, and the
  opponents' style. The result is distilled into a primitive or a card
  value, such as an opening floor by shape or an overcall's suit
  quality. Those are cheap and explainable at the table, and they
  become registered results (6.3) that go stale when their inputs
  change.

### Partner layouts from the in-engine sampler (2026-12-20)

`rbb tricks layouts ME --len H=3-4,S=0-8 --hcp 6-9 -n 1000 [--seed N] [--odds]` prints the
hands the engine's own sampler (`tricks::deal::sample_partner`, the one under `we.place`, the
counter's ranged levels and `draw_partner`'s fallback) draws for partner from the cards `ME`
(`S.H.D.C`) does not hold: JSON lines `{"hand": "S.H.D.C", "len": [S, H, D, C]}` on stdout,
the pattern tally (sorted shape, share) on stderr. `--odds` draws as `we.slam` and
`we.worth_ask` do (rejection from random hands first, the sampler after 3,000 misses).
Read-only, deterministic in `--seed`. It exists to compare the sampler's lengths with real
hands (probes/tools/understanding_check.py, rbb PR #251) and to see the natural frequency of
patterns inside a range (docs/PATTERN-KNOWLEDGE.md, stage 2).

### Likely ranges (Rick, 2026-12-05)

A shown range is not a uniform one. After a 1C opening showing 12-21,
partner holds 12-14 far more often than 19-21, and our own hand shifts
it further. Generation alone answers this, without double dummy, so it
costs milliseconds:
1. Deal a few thousand hands consistent with what every seat has shown
   and with our hand.
2. Read off each seat's distribution: HCP, points, suit lengths.

**A primitive, and a feed to other primitives:**
- Terms such as `partner.hcp.likely_max` / `likely_min` (the 5th and
  95th percentiles), `partner.hcp.median`, and `partner.chance(hcp>=18)`,
  with the same for lengths and for the opponents.
- Other primitives use the distribution instead of the range's ends.
  The game estimate weighs partner's likely strength, and the
  competitive estimate the opponents' likely fit.
- `explain-auction` can show it beside the range: "12-21 (likely
  12-16)".

**When tightening to the likely range is safe.** It's the human logic
"don't play for partner's 21": partner with the rare big hand will bid
again. So rules use the likely range when partner still has a turn
under the auction's forcing structure (BIDDING-MODEL 2 and 3.11). Where
our call ends the auction, they keep the full range, or ask for the
chance directly. Which percentile each decision type uses is a setting,
fitted offline like the triggers and judged on the 100k and the BEN
check.

**Cost and caching.** Generation is fast enough to run live. The
results are cached by (auction, card, our hand), and common auctions
can be precomputed offline as tables, which are registered results
(6.3).

### Auditing what our calls tell other robots (Rick, 2026-12-05)

The explanation a call sends (the seat API, Thorvald's `ranges :: text`
standard) must carry its **negative inferences**, and those depend on the
card. With a 13-15 1NT, for example, 1D promises either a balanced hand
outside the 1NT range or an unbalanced hand with 5+ diamonds (rarely
4-4-4-1). Static text can't keep up with that, and the knowledge view's
per-suit ranges lose it (a 1D reading of 3-8 diamonds allowed 39% three-card
diamond suits where real 1D openers have 4.5%). The `shown` list of
`explain-auction --json` keeps them; `sim_script.py --conditions shown`
(the default) deals from it translated into dealer3, 4% three-card.

**Offline only (Rick, 2026-12-05).** We don't work out inferences live
for the opponents: our card shows the basic agreements, and they draw
their own inferences. The audit runs offline, to check that our card,
our explanation text and our own reading agree with what the rules
really bid. For **our own** decisions, the same inferences come from the
likely-range primitive, or are simply baked into the rules. For example,
after (1D) P (P) to us, opener isn't a 1NT opener. A sample (PBS fragment,
RHO at most 5 HCP, 20,000 deals) gave:
- unbalanced minimum (up to 15): 38%;
- balanced 11-14: 36%;
- unbalanced 16-17: 10%;
- balanced 18-21: 9%;
- unbalanced 18+: 7%.

So the balancing decision is made on a likely minimum (74%), even though
RHO is weak.

**The audit, per card:**
1. Generate hands that make the call: random deals filtered by `rbb call
   --batch` at the position. 20,000 opener rebids took 6 s on 4 cores.
2. Read off the true bounds (HCP, each suit, balanced or not) and the
   common shapes, as promises (min and max) and as frequencies.
3. Compare them with the explanation we send and with the knowledge view
   partner and the simulation read, and report every gap.
   - Bounds we promise but break are bugs.
   - Inferences we hold but don't state are missing text.
   - Ranges the knowledge view keeps too wide are reading gaps, as in
     1H-1S-2H not capping spades.

The PBS fragments (`../Practice-Bidding-Scenarios/script/`) generate the
earlier calls of an auction cheaply, for example 1D openers and their
responses.

## 5. Complexity report

A tool (`probes/tools/pack_complexity.py`, to write) reports per module
and in total:
- rules;
- condition clauses;
- `|` alternatives;
- priority lines;
- literal strength thresholds against param or primitive references;
- `style is` branches.

Every verdict line prints the change beside the IMPs. Baselines:
- pack main (11-29): 2,417 rules, 6,347 clauses, 1,515 `|`, 1,320
  priorities;
- `bottom-review` (12-04): 2,840 rules, 8,228 clauses, 1,978 `|`, 1,665
  priorities;
- `bottom-review` thresholds: ~1,040 literal, ~110 param; 227 style
  branches.


**Built (2026-12-05): `probes/tools/pack_complexity.py`** (`--diff BASE
HEAD` for verdict lines, `--json`, `--hand` for the counting method
used above, `--scope all` to include `conventions/`). Its default counts
every rule line, as `rbb bid skills` does per module, and the conditions
written on a rule's own line too. That is about a third more than the
hand counts above, which looked only at `shows`/`when` lines. The
baselines in the default counts, which verdicts use from now on:

| | rules | clauses | `|` | priorities | literal thresholds | named | style branches |
|---|---|---|---|---|---|---|---|
| pack main d4c1a02 (11-29) | 3,118 | 9,067 | 1,863 | 1,320 | | | |
| bottom-review (12-04) | 3,760 | 11,549 | 2,453 | 1,665 | 2,400 | 170 | 242 |

## 6. Run infrastructure

### 6.0 Core quotas

This Mac has 12 cores. Rick (2026-10-05): keep two free for other work.

**Core tokens (Rick, 2026-12-05; on main as d319269).** `cpu-gate.sh
[-c N] <command>` (the work is in `scripts/cpu_gate.py`) holds a budget
of 10 tokens, every core but two.
- A job asks for N tokens and waits, in arrival order, until N are
  free. The first job waiting holds the queue, so a build isn't starved
  by checks slipping past.
- It then runs with `RBB_CPUS=N` and the cargo, test and Rayon thread
  counts set to match, at nice 5.

| Kind of job | Grant |
|---|---|
| Builds: `dev-build.sh`, cargo | all 10 (automatic) |
| Checks: BEN check, 100k compare, `bid test`, probes | 4 (the default) |
| Studies and simulations | `-c 6` |
| `brill-daily`'s field and times steps | 4 |

Two checks run side by side; a build still has the machine. Give
`match.py` no more `--workers` than its grant.

**Memory (2026-12-25).** A 6-worker `match.py` run (24 `rbb call
--batch` engines, each growing to 2-3 GB) ran the 48 GB Mac out of
memory. The cause: the suit solver's memo (`tricks::SuitOracle`), trimmed
only on one path, grew without bound on the paths the declarer plans
take (`SuitOracle::solver`): one hash table of 557 MB after 500 match
positions, 1.1 GB after 5,000. Fixes:
- The memo is trimmed on every path (`memo_cap`, 4 million states in
  the engine's per-thread oracle), in two generations so a trim keeps
  what was used lately (`tricks::suit::Memo`). On 12,000 match positions
  (Precision KK, meanings) one engine levels off near 1 GB resident
  where it reached 2.3 GB and still grew, with the same 12,000 calls; it runs about 8%
  slower than with the unbounded memo (18% with a 1 million cap).
- Each engine's caches (candidate lists, consistent sets, verdicts,
  descriptiveness; its variant engines' too) share one byte budget,
  `RBB_CACHE_MB` (default 512): past it, the cache inserting drops its
  least recently used quarter (`crates/engine/src/lru.rs`). Evicted
  entries are worked out again, the same, so answers do not change.
  `RBB_CACHE_STATS=N` prints the caches' bytes every N `call --batch`
  answers.
- `cpu-gate.sh -c N -m GB <command>` declares a job's memory. It is
  admitted when the holders' declared memory plus its own fits the
  budget (`RBB_MEM_BUDGET_GB`, default physical memory less
  `RBB_MEM_RESERVE` = 25%) and `vm_stat` shows that much available with
  no memory pressure. Undeclared jobs are admitted on tokens alone.
  `match.py` declares itself: with no `-m`, the gate runs the same
  command with `--mem-estimate` (engines × (`RBB_CACHE_MB` + 1 GB);
  BEN 2 GB a worker). Declarations are in `~/.cache/rbb/mem/<pid>`.

What's running is in `~/.cache/rbb/holders/<pid>`, which the roadmap
chart shows. `~/.cache/rbb/ledger.tsv` gets a line per job: start,
grant, pid, directory, command.

During the changeover, older copies of `cpu-gate.sh` in branches that
haven't merged main still take the old single lock
(`~/.cache/rbb/cpu.gate`). The new gate treats that lock as all tokens
busy, but the old copies don't see tokens, so merge main into working
branches.

### 6.1 The CPU ledger

cpu-gate appends a line per job to a
   ledger: start, end, wall time, checkout and command. A weekly line in
   the digest reports gate busy hours, idle hours while work was
   waiting, and the top consumers. That shows whether the next speedup
   is a cache, a smaller test or more hardware.

### 6.2 The watchdog

**Live since 2026-12-05:** `~/bin/rusty-watchdog`, launchd
`com.rick.rusty-watchdog`, every 10 minutes. A job whose process tree
uses no CPU for 15 minutes is a stall; a ledger end line with a non-zero
exit status is a crash. Each problem sends one Pushover alert ("Rusty
jobs") and a line to `alerts.log` in the iCloud Claude Roadmaps/rusty folder, and the
chart shows the latest. The original proposal follows.

**A watchdog outside the sessions** (a launchd job like
   `brill-daily`, every 10 minutes) checks:
   - the cpu-gate holder's pid is alive;
   - its log has moved in the last 15 minutes;
   - no job is past its ETA by more than half.

   On a failure it sends one Pushover alert naming the job, the
   checkout and the last log line, and writes the stall to the open
   list. It also reports the gate idle for over 30 minutes while a job
   ledger entry says work is queued.

### 6.3 The results registry

Some results steer everything after them: baselines, fitted
parameters, calibrations. These get a record of what produced them, and
a way to tell when they've gone stale and need a re-run. An everyday
compare doesn't; it is checked and thrown away.

**Registered results** (`probes/results/`, one TOML file each, a tool to
write: `probes/tools/results.py record | status | stale`):

| Result | Steers | Inputs it depends on |
|---|---|---|
| BEN baseline run (s8 and its successors) | Every BEN check's pairing | engine commit, pack commit, card, BEN version and config, deal set |
| 100k base run per integration head | Every variant's verdict | engine, pack, deal set, scoring |
| Simulation trigger calibration (ROADMAP 5.6, step 2c) | When the engine simulates | the rules that fire at those decision points, the card values they read, the explanation parser and the opponents' explanation sources, the dealer3 script generator, dealer3 and solver versions, seeds and sample counts, the decision-point set |
| Simulation offline check (ROADMAP 5.6, step 2) | Which decision types use simulation | the same as the trigger calibration |
| Fitted primitive parameters (ROADMAP 5.7) | Judgment thresholds | the feature code, the training deals, the fit settings |
| The doubling-chance model (2.2) | Doubling verdicts, and later the engine | the feature extractor, the data sets (Brill field, bridge_deals_db release, random deals) |
| Field translation factor (6: head to head ×0.27) | Forecasts | the BEN and field runs it came from |
| Complexity baselines (5) | Complexity verdicts | the pack commit |

**Each record holds:**
- the inputs as fingerprints: commits, plus content hashes of the
  specific files used (the rule modules that fired, the card file, the
  generator, the data set);
- the tool, its version and its command line;
- seeds and sample sizes;
- the date and the CPU cost;
- the outputs, or the path to them;
- the downstream results and settings that consume it.

**Narrow fingerprints, so a result goes stale only when its own inputs
change.** The engine can report which rule modules and card fields were
consulted at each decision point. A trigger calibration for opening
decisions then depends on `base.bid`, `general.min_hcp_open`
and the like, not on every pack commit. A change to the slam rules
leaves it current.

**Staleness and re-runs.**
- `results.py stale` compares each record's fingerprints with the
  current tree and lists the stale results, with the input that
  changed and the re-run cost.
- The weekly digest (WORKFLOW 9.3) lists them.
- Stale results go into the CPU queue (WORKFLOW 6), most consequential first:
  a stale baseline blocks verdicts; a stale calibration only blurs
  them.
- A result that is stale but whose rerun would be expensive can be kept
  as "stale, accepted" with the reason, so the choice is visible rather
  than silent.

**Provenance for decisions.** When a registered result drives a
setting, the setting's notes cite the record. A setting such as a
trigger threshold, a primitive weight or p for a robot can then always
be traced back to the run that set it, and re-derived from it.

**Built (2026-12-09): `probes/tools/results.py`** (standard library and
git only; its docstring has every option).

- `results.py record NAME --title T --tool T --command C [inputs] [facts]`
  writes `probes/results/NAME.toml`; recording again under the same name
  after a re-run replaces it. Inputs, repeatable, with REPO an alias
  (`rbb`, `main` for the main checkout's gitignored files, `pack`, or a
  sibling checkout's name), TRACK the ref it is checked against later and
  AT the ref it was made from:
  - `--file [REPO:]PATH[@TRACK][=AT]`: sha256 of the file, at a ref
    (`git show`) or on disk; `--files-from LIST` for many (the rule
    modules that fired);
  - `--tree [REPO:]PATH[@TRACK][=AT]`: git's tree hash of a directory
    (`crates/engine`);
  - `--commit REPO[@TRACK][=AT]`: a commit. Without a TRACK it is
    provenance only, since any commit would stale it;
  - `--link [REPO:]PATH`: a symlink's target (`bridge_deals_db`'s
    `releases/current`);
  - `--value LABEL=TEXT`: a fact that isn't checked (BEN's version, the
    scoring, a data set that can't be hashed);
  - `--upstream NAME`: another record this one is built on.

  The facts are `--seeds --sample --cpu --wall --date --tool-version
  --output --summary --steers --consumer --note`. Anything not given is
  written "unknown".
- `results.py status` gives one line a record: its state and how many
  inputs are the same, changed, accepted or unchecked.
- `results.py stale [--fetch] [-v] [--json] [--exit-code]` recomputes
  every fingerprint and lists each stale record with the inputs that
  changed (recorded → now), the re-run cost and the consumers. A missing
  file or checkout is "unchecked", not stale. A stale upstream record
  makes its dependants stale. `--fetch` runs `git fetch origin` in the
  tracked repos first.
- `results.py accept NAME --reason TEXT` keeps a stale record as "stale,
  accepted", until one of its inputs changes again.

**Seeded 2026-12-09** from the docs, with what the docs don't say marked
unknown:
- `ben-baseline-s8`: 57 inputs. The 37 rule modules Rusty's calls came
  from, read from the run's boards.jsonl, plus the pack's shared files
  and settings at bba8707, the engine and CLI trees at 55620ab, the
  stock card, the deal file, BEN's GIB-BBO config and match.py. It is
  stale against main: the pack branch has moved on. A new baseline run
  re-records it, or `accept` keeps it on purpose.
- `doubling-p-model`: doubling_model.py, doubling_study.py and the model
  JSON at 5ebd532 (the JSON is a tripwire for a refit nobody recorded),
  and bridge_deals_db named by release (`releases/current` → v2.1) and
  its Summary.csv hash. None of that data is copied or committed.
- `trip-points`: trip_points.py at 5371f60. Re-running it reproduces
  BIDDING-MODEL 6.1.
- `sim-offline-check`: its tools at 40a8e5c, rbb 0.20.0's engine tree,
  pack.json and cards, the rbb binary and the deal files of the run.
  Upstream: ben-baseline-s8 and doubling-p-model, so it is stale too.
