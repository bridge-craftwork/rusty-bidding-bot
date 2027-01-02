# Testing and probing: what we have and when to use each

A map of every way we test or probe the engine and the rules, ordered from
cheapest to most expensive, with the question each one answers and when we
reach for it. The details of each tool are in CLAUDE.md ("Commands"),
docs/TOOLS.md (yardsticks, costs, simulation), docs/ADOPT.md (the adoption
rule) and docs/WORKFLOW.md (how a change moves through them). Times are on
this Mac through `cpu-gate.sh`.

Written 2026-12-24, at Rick's request.

## The short version

| Situation | Run | Run time |
|---|---|---|
| "Why did we bid that?" | `rbb call`, `bid rules`, `explain-auction` | seconds |
| Writing or changing a rule | `.test` cases, `bid test <module>`, `bid check` | seconds |
| A convention (fast lane) | `.test` cases, `compare <scenario> --limit 50`, full `bid test`, `compare --limit 50` tripwire | ~10 min |
| A narrow judgment change | `rbb select` ~2k deals that reach the sequence, paired before/after | ~10–30 min |
| A broad judgment change | `rbb adopt` (bid test, tripwire, 100k sets, BEN check) | ~30–60 min |
| Choosing between two cards or systems | `match.py` Rusty vs Rusty, 10k deals, paired | ~3 h an arm at 6 workers |
| "Would game make, given what the auction shows?" | `rbb sim` (deals from the engine's knowledge, real-play referee or DD) | ~1 s for 1000 deals |
| "Would game make on these two hands?" (zero grey) | `probes/tools/two_hand_survey.py` (both hands known, random layouts of the rest, DD; explorer link) | ~5 s for 1000 deals |
| A bad board from Brill or a ticket | `explain-auction`, `rbb call`, then the fix's own tests | minutes |
| How we did in the dailies | the `brill-daily` job (automatic), then `brill_report.py` or a quick parse of the day's field PBNs | nightly; seconds to read |
| A release | the tripwire only; nothing adopted is re-measured | ~3 min |

Run times are wall time through `cpu-gate.sh` with the gate free; a busy
gate adds the wait. The full `bid test` alone is ~4–6 min (about 6,800
cases).

## 1. Asking the engine (seconds, any time)

These answer "what do we do here, and why". Use them first, before reading
rule files and before any run.

- **`rbb call <hand> -a <auction>`**: our call and every candidate with the
  reason it lost. `--batch` asks thousands of positions with one engine
  (~5 ms each). Use for one board, or for any study that asks "what would
  we bid with these hands".
- **`rbb bid rules -a <auction>`**: which rules can make the next call,
  their priority and what each shows; `--rule file:line` says why one rule
  did or did not fire; `--all` lists the failures. Use this, not grep, to
  find the rule behind a call.
- **`rbb explain-auction`**: what every call shows and what is known about
  each seat after it, with each hand's own view when given `--deal`. Use
  to check a reading (how partner and the opponents understand our calls).
- **`rbb bid alerts`**: alerts.toml against what the engine alerts. Use
  after changing alert flags or the alert table.
- **`rbb tuning show / diff`**: what each tuning profile plays. Use when a
  card or robot profile behaves differently from expected.
- **The workbench** and its knowledge view: the same questions in a GUI,
  over BBA's corpus; tickets are filed from it.

## 2. Correctness checks (seconds to minutes, on every change)

These say whether the code and rules are still right as written. They
are pass/fail and carry no IMP verdict.

- **`.test` cases and `rbb bid test`** (pack): `seat hand | auction |
  expect | why` lines next to each module. The pack's regression suite
  (about 6,800 cases, ~4 min whole; `bid test <module>` for one). Every
  rule change adds cases; call expectations live here, not in Rust tests.
- **`rbb bid check`**: parses and checks the `.bid` files (unknown terms,
  syntax). Runs inside `bid test` and the pack CI.
- **Pack scripts**: `scripts/check.py` (soundness), `desc_lint.py` (meaning
  texts), `conv_priority_sweep.py --check` (a generic rule outranking a
  convention's own follow-ups; `--check` is its CI mode). The pack CI runs
  the first two.
- **`./dev-build.sh test --workspace`** (engine): Rust unit and
  integration tests, including the doc checks (`bid terms --doc`). Run on
  every engine change; the engine CI runs it on Linux, the full OS matrix
  at release.
- **`rbb deal check`**: dealer scripts read as dealer3 reads them.
- **Web contract**: `node web/scripts/test.mjs web/dist` after
  `web/build.sh`, for any change to the WASM API or the site.
- **Parity checks**: `sim_parity.py --check` (the simulator against the
  offline tools), `rbb slam-check` and `rbb tricks` checks (the slam layers
  and the trick counter without an auction).

## 3. Probes: how one decision varies (seconds to minutes)

A probe makes hands to see what a decision turns on, instead of searching
for boards (Rick, 2026-09-24). Use while designing a rule or a threshold.

- **`rbb grid probes/<name>.toml`**: one decision over a list of hands, a
  survey (single-card swaps) or a morph, against BBA's call, by
  vulnerability and scoring (~0.5 s). `gen_hands.py`, `grid_tally.py`,
  `grid_diff.py` for bulk hands and tallies.
- **`rbb probe`**: ask bba-cli how it bids chosen hands.
- **`rbb simulate`** and **`rbb sim`**: double-dummy yardstick for a
  decision: deal the hidden hands from what the auction showed, solve them,
  score candidate contracts. Use when the question is "which contract is
  better from here" (slam tries, competitive decisions, NT vs suit).
- **`rbb sim`**, the question "would game make, given what the auction
  shows": the hidden hands are dealt from the engine's knowledge of the
  auction, solved at double dummy and scored by the referee (DD plus the
  real-play spread, or plain DD with `--referee dd`). Example, Daily IMP
  strongest hand 2026-12-26 board 5 (2H P 2S P 3H P P P, NS vul): 4S makes
  28% at DD from what the auction shows, and 4S scores +0.85 IMPs against
  3H with the real-play referee, -0.41 with DD. ~1 s for 1000 deals.
- **`probes/tools/two_hand_survey.py`**, the question "would game make on
  these two hands" (Rick, 2026-12-27): "zero grey" statistics. Both hands of
  one partnership are known (a `--deal` string, or a board of a PBN such as
  a Brill daily field file with `--pbn F --board N`); the other 26 cards are
  dealt at random, 1000 layouts, solved with `rbb dd`. Prints, per strain
  and declarer, the make % at every level with its standard error and the
  trick distribution, the actual contract's make % beside the table's
  result, the pair's best contract, and with `--split SK` the make % by
  which opponent holds a named card. It also prints the **auction explorer
  link** for the actual auction (Brill-GIB-BBO cards by default), so the
  auction can be stepped back through with "back up one call". Run it next
  to `rbb sim`: sim reads the auction, the survey values the hands, and the
  gap between them is the cost of what the auction left unknown. Board 5:
  4S by South makes 67.6% on the two hands (3S 99.5%, 3NT 96.5%, 3H 41.3%),
  85-88% with the spade king onside, 45% offside. ~5 s for 1000 deals.
  `--batch FILE` makes a markdown table over boards (for the boards
  `brill_report.py` flags). `--compare 4S:N,3NT:N` scores named contracts
  (level strain:declarer, undoubled duplicate scores, board vulnerability)
  over the same layouts and reports wins/ties/losses, matchpoint share,
  mean IMPs and mean score for each pair. Daily MP 2026-12-26 board 8
  (NS, none vul): 3NT by N beats 4S by N on 67% of layouts, ties 3%, loses
  30%, 69% of the matchpoints, +3.1 IMPs a layout (mean score 388 against
  234; 3NT makes 93%, 4S 60%). Not in `--batch`.
- **dealer3 scripts** (`rbb deal run`, or dealer3 in the browser) with
  `action average`/`frequency`: quick DD statistics for a hand type, such
  as how often a slam makes or how often partner has a control.
- **`dd_auction_test.py`**: DD tally of a fixed auction's contracts over a
  spec of hands.
- **Other robots, one position at a time**: BEN (`ben_bid.py`), local Brill
  (`localhost:5200`), the GIB tree (`gib_tree.py`, archived answers),
  WBridge5 (by hand). Use for "what does another robot do here"; ask single
  positions, not matches. Public Brill and BBO only with approval.

## 4. Tripwires: did anything else change? (minutes, on every rules change)

- **`compare --limit 50` over all scenarios** (17,205 boards), before
  (`--rules-at origin/main`) and after with one binary, then
  **`tripwire.py`** (which boards changed and at which call) and
  **`errors_diff.py`** (the acting side's contract errors, p-weighted, with
  halves). Use on every pack PR: changes outside the PR's own sequences are
  questions to explain. The release tripwire is this run (~3 min).
- **`compare <scenario> --limit 50`**: the convention's own scenario
  against BBA; read the divergences at the convention's calls (bug, BBA
  style, don't care).

## 5. Measuring a change (minutes to hours)

These give an IMP verdict. Which one depends on the kind of change
(CLAUDE.md "Pace" and "Judging a change").

- **Targeted paired test** (`rbb select` from the hand index, ~2k deals
  that reach the touched sequence; both arms bid with `bid-pbn`, scored by
  `errors_diff.py` or `rbb rescore`). The default for a narrow change
  (Rick, 2026-12-12): no hours-long runs for one sequence.
- **`compare` against BBA's corpus** (342 scenarios, ~45 s; `--by-imps`,
  `--par`, `--par-all`): the "vs BBA, errors" score, the work queue of
  divergence points, and the status page's numbers.
- **`self_ab.py`**: a convention BBA does not play, the same deals with
  the card field off and on, judged against ourselves; both halves must
  agree.
- **`conv_ab.py`**: a convention BBA plays, its convention score (Rusty's
  gain minus BBA's) on the boards either auction changed.
- **100k random deals** (`compare` on Random_Pavlicek): net gain in the
  acting side's errors on random deals; part of the periodic batch and of
  `rbb adopt`, not every change.
- **`rbb adopt`**: the adoption rule in one command (bid test, tripwire,
  100k before/after, halves, BEN paired check) with a `VERDICT:` line. Use
  before adopting a broad judgment change.
- **`rbb rescore`**: the same paired runs under several yardsticks (p
  models, DD IMPs, par, expected IMPs under the expert trick offsets). Use
  when the verdict might depend on the yardstick.

- **Constructed Competition corpus and gap hunt** (`cc_corpus.py`, then
  `cc_gaps.py`; docs/TOOLS.md 2.4): N/S-par deals with an E/W long suit,
  kept where Rusty-vs-Rusty E/W intervene (N/S open, then E/W call; E/W openers are dropped). The gap hunt re-bids them with E/W
  passing and lists the boards where competition cost N/S (gap = a rule
  is missing at an N/S call; no-gap-worse = every call had a rule and we
  still lost; same-doubled = same contract in both arms, only an E/W
  double differs, not a gap; `--rules PATH [--rules-at REF]` reruns on a
  rules checkout). Use to find interference gaps before and after a
  rule-tiers phase (docs/RULE-TIERS.md section 8); a 100-deal run is
  about a minute, 1,000 a quarter hour. A corpus to read, not a verdict:
  judge changes by the paired methods above. The report shows every
  board's DD table and par; the featured boards also get the
  single-dummy survey (which ignores E/W's bidding) and the trick
  counter with both hands known, and a board where arm P beat arm C with
  a contract below its IMP break-even make % is "P lucky", not a gap
  (docs/TOOLS.md 2.4).

## 6. Matches: robot against robot (an hour to several hours)

`match.py`: a two-table IMP match, seats swapped, at double dummy, with a
95% interval, halves, matchpoints, the boards by kind of difference, each
side's errors and the first differing call.

- **Rusty vs Rusty, two cards** (for example Standard-Modern-Precision-KK
  against 21GF-DEFAULT, 10,000 Pavlicek deals, ~3 h at 6 workers). Use to
  choose a card or system, and as a paired before/after of a pack change
  on the same deals (`analyze_p3.py`: the change by board, by gap). Our
  bots read the opponents' explanations (`meanings`).
- **Rusty vs BEN**: head to head against the strongest neural bidder,
  paired with the last run, BEN's answers cached (~3–4 min for 10k). A
  development check only, never a gate (Rick, 2026-12-12).
- **Rusty vs local Brill** (`--b brill:url=local`): against the robots of
  the dailies (~14 s for 200 boards). One Brill job at a time.
- **Card-play studies**: DD after a real opening lead (CardBot leads, then
  bridge-solver), as in the 2026-12-23 lead study, when the question is
  whether DD flatters an auction.

## 7. Against the real world (daily, and on demand)

- **Brill dailies, collected every night.** Brill mails a results report
  with the field PBNs as attachments. An Apps Script in Rick's Google
  account (`probes/tools/brill-drive-saver.gs`) saves each mail's
  attachments to Drive. The launchd job `~/bin/brill-daily` (its own clone
  on the internal drive; log `~/Library/Logs/brill-daily.log`, a Pushover
  notice only on failure) then runs:
  `brill_fetch.py` (new days into `.rbb-cache/brill/<day>/`: the field
  PBNs per event and `mail.txt`), `brill_deployments.py` (which seat
  version played), `brill_dd_data.py`, `brill_field.py` (every entrant
  ranked by its bidding at DD) and `brill_times.py` (response times), and
  pushes the dashboard data (`web/brill.html`).
- **Parsing a day's results.** The field PBN holds every table of every
  board: the entrant in `[South]` (ours is `Rusty`), `[Contract]`,
  `[Declarer]`, `[Result]`, the auction with each call's explanation as
  `[Note]`s (ours prefixed `Rusty:`, with Brill's reading beside it), and
  the play. `mail.txt` has the placings and the boards where the points
  went, with handviewer links. Tools that read them:
  `brill_report.py` (per board: our auction, score against the field,
  bidding vs play, par and errors, flags, what today's engine bids),
  `brill_regret.py` (regret of every South call, summed by rule),
  `brill_field.py`, `brill_times.py`, and `brill_to_normalized.py` (a day
  as Bridge Classroom's Game Analysis JSON). For a one-off question (for
  example "which doubled contracts made, and who doubled") a short script
  over the PBN tags answers in seconds. Use every day to find bad boards;
  each gets a bin (system loss, missing convention, judgment, gap).
- **`brill_replay.py`**: our past Brill tables replayed with today's engine
  up to the first changed South call. A development forecast, not a gate.
- **`brill_probe.py`**: where our reading of auctions differs from Brill's
  `/explain`. Use after reading changes and to find misreadings.
- **Expert corpus** (bridge_deals_db, internal only): our calls against
  experts' at the same positions (for example the 2026-12-24 strong-club
  check), expert doubling, DD vs played results. Use to find gaps and to
  calibrate, never as a published number.
- **Tickets** (workbench Report…): Rick's flagged boards; diagnose from
  `ticket.md` and `context.json`, then fix with the tests above.

## 8. Benchmarks for a single function

- **`rbb slam-bench`**: the slam-odds functions against DD truth (E/W
  dealt again). Use when changing slam odds or make-rate values.
- **`rbb tricks`**: the trick counter's table and its check.
- **Survey scripts** (`keycard_survey.py`, `fit_survey.py`,
  `slam_count.py`, the doubling studies): one-off measurements behind a
  ruling; cite the run from the module's notes.

## Rules that apply to all of them

- Heavy work goes through `cpu-gate.sh` (builds 10 tokens, checks 4,
  studies 6). Nothing long runs in an interactive session.
- Judge a bidding change on the acting side's contract errors (p-weighted)
  and a doubling change on its doubling errors; both halves must agree.
- Par decides where BBA and par disagree.
- A gate that changes our own calls must not change how we read partner:
  self-play cannot see that, so check it against BBA's corpus or Brill.
- Results with expert or book data stay in `.rbb-cache/`; never commit
  them.
