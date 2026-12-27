# Workflow

How to use the tools (docs/TOOLS.md) to investigate a question or change the system, and how the work runs without waiting on Rick. The roadmap that applies this is docs/ROADMAP.md.

*As of 2026-12-05.*

## 1. Where a change belongs

| Layer | Holds | Changes by |
|---|---|---|
| **Card** | What calls mean: ranges, floors, styles, aggression, the doubling chance p | Card fields; named robot cards (Brill, BEN) set them |
| **Rules** | Which calls exist and what they show, in card terms; the auction's structure | Pack PRs; rarely, once stable |
| **Primitives** | Judgment from what's known: game per strain, competing, sacrificing, doubling, best strain, slam | Engine changes, measured |

Every literal number in a rule should belong to one of three kinds:
- **an agreement**, which moves to the card;
- **judgment**, which moves to a primitive;
- **structure**, such as "2C is 22+", which stays.

## 2. Where to look first

| Question | Look in |
|---|---|
| What a convention means | The cited definition, the module's `.notes.md`, `convention-card` field docs |
| A bidding-model decision (ranges, captaincy, forcing) | `docs/BIDDING-MODEL.md` (Rick's dated rulings) |
| A judgment call with no ruling | Par decides (docs/DESIGN.md): adopt by the rule in section 5 |
| How to measure | TOOLS 2-3; this file, section 4; CLAUDE.md "Judging a change" |
| The doubling chance for an opponent | TOOLS 2.2; `probes/doubling-p-model.json` |
| What Rick said before | The memory index, the notes files' Sources, `docs/reviews/*` "Rick's rulings" |

## 3. What counts as success

1. **No regression:** `bid test` passes, and the scenario compare
   (`--limit 50` tripwire) changes no calls outside the change.
2. **Better against par** on 100,000 random deals: the acting side's
   errors, both halves agreeing.
3. **Not worse against BEN:** the paired 10,000-board check is at or
   above zero within its interval. Judgment that only helps
   Rusty against Rusty doesn't ship on its own.
4. **Better in the Brill field:** the replay forecast first, then the
   dailies and the Elo site over months.
5. **Toward the experts** where we have them: doubling first.

**IMPs and matchpoints.** Every verdict above is in IMPs. The random
deals carry MP scoring but are judged at IMPs (memory: random deals).
The Brill MP events show Rusty at 49.1%, about the IMP picture. Rules
that depend on the scoring should be measured both ways; nothing does
that routinely yet (ROADMAP 5.10).

## 4. Kinds of change

Each kind of change has its own path. All of them start with the cheapest test (section 6) and end with the adoption rule (section 5).

| Change | Where it goes | Judged by | Extra |
|---|---|---|---|
| **New convention** | Rules plus `.test` cases; card fields for its options | The cited definition; `compare` divergences at its calls; the tripwire. A convention BBA doesn't play: `self_ab.py`, both halves. One BBA plays: `conv_ab.py` | CLAUDE.md, "Pace", the fast lane |
| **New card value** (an agreement as a range or a floor) | A card field with today's value as its default; the rule reads the param | A refactor: everything identical (5) | Then the robot cards set it |
| **New primitive** (judgment term) | Engine, `rbb bid terms`, CONTRACT.md, language version if loading changes | Offline first: how it predicts the DD result at its decision points (TOOLS 4); then rules use it, 100k and the BEN check | Register its fitted parameters (TOOLS 6.3) |
| **A simulation decision point** | The rule marks the decision; the engine simulates when the trigger fires | 100k and the BEN check, plus CPU a board | Register the trigger calibration |
| **Tuning a sequence** | A card value or a simulation trigger, not a new threshold | 100k (acting side) and the BEN check | Complexity must not grow |
| **A doubling change** | Rules, scored with p (TOOLS 2.2) | Doubling errors of the acting side; BEN check (BEN runs and redoubles) | Each condition on the double (trumps, tricks, fit, values) is set by a DD feature study first (`double_features.py`, TOOLS 4), held-out half included |
| **A refactor** | Anywhere | Everything identical: `bid test`, the scenario compare, the 100k, the BEN positions. Batched refactors (a series of PRs): light check per PR, full set once on the stack, bisect on a difference (section 5a) | Complexity should fall |
| **A question about a robot** | — | A single position first: `rbb call`, BEN or Brill one position, `rbb grid` (seconds); a match only if needed | |

## 5. The adoption rule

A judgment change, including a **style** change (lighter openings,
overcalls, preempts), is adopted on the integration branch when all of
these hold:
1. `bid test` passes, and the scenario tripwire is clean.
2. Rusty before against after, scored double-dummy: the acting side's
   errors gain, and both halves agree. A **narrow** change is measured on
   deals selected for the sequence it touches (`rbb select` on the 10M
   index, about 2,000 deals, the arms paired on the same deals, the base
   at the change's exact merge base); the 100,000 random deals are for
   broad changes and the periodic batch (Rick, 2026-12-12).
3. ~~The BEN check is not worse.~~ Dropped (Rick, 2026-12-12): BEN
   matches are a development tool, not a gate. If Rusty beats DD better
   than BEN does, ours stays, however different the auctions; where BEN
   does better, its matches are where ideas come from
   (`probes/tools/judgment_ref.py`).

**Approved by Rick (2026-12-05), with an amendment:** a style change
(lighter openings, overcalls, preempts) is a setting on the Brill or BEN
card, judged by this rule. The default and textbook cards don't change
without Rick.

If the halves disagree, keep the current behaviour and put the evidence on
the open list.

**Migrations toward primitives** (Rick, 2026-12-12): a family migration
or a named number turned into a judgment function is judged **no worse**:
not significantly negative on the acting side's DD errors (halves), and
every changed call outside the expected ones has been read and is
intended. A call that moves as a real judgment change is split out of the
migration and judged by the rule above. A **refactor** (ROADMAP 5.5; section 4) has a stricter rule: every check
must come out identical. Rick decides only changes that alter what the card
promises a human partner (a convention's meaning, a range printed on
the card) and genuinely new system.

## 5b. What a release checks (Rick, 2026-12-13)

A release re-measures nothing that already has an adoption verdict. It
checks only what is on the release path without one, and only as far as it
can change calls. The local check is the 3-card scenario tripwire (about
3 minutes): the release binary, its compiled-in rules against the pack
commit they were synced from, expecting identical calls. It checks the
build (a bad merge, a wrong compiled pack), not judgment. GitHub's release
CI (about 12 minutes, mostly compiling) builds and tests on every OS.

**Against the previous release, a foreign partner too** (2026-12-15).
When the release changes calls (a new pack snapshot, an engine change),
the check also compares it with the previous release on BBA's auctions,
not only on our self-play: `compare --limit 20` with each binary over
the same corpus copies (one per stock card: 21GF-DEFAULT, 21GF-GIB,
Brill, Brill-GIB-BBO), then `probes/tools/bba_positions_check.py
PREV.json NEW.json --base-rbb PREV --new-rbb NEW` on each pair. It
reports three things:

1. self-play: the boards whose own auction changed (what tripwire.py
   sees);
2. our call at BBA's positions: where `replay` (our call with BBA's
   calls before it) changed, with the rule and meaning each binary gives
   there (`call --batch`);
3. the readings of BBA's auctions: every auction reviewed call by call
   by both binaries (`call --batch --knowledge`, the `explain-auction`
   review). A call one binary read by a rule and the new one reads by
   none ("(no rule)") is **newly unread**, and blocks the release until
   explained.

Every changed position in 2 is attributed (the PR that moved it) and
every newly unread call in 3 is fixed or explained before the release
ships. The reason is the v0.27.0 release (pack #317): captaincy gates
written in a rule's public `when` hid partner's 4NT and control bids
from our reading. Self-play moved by 7 calls and looked harmless; the
BBA replay showed 39 changed positions, and they were the hole (fixed
by pack #326: captaincy gates which calls we choose, never how we read
partner). Our own robot never bids what our reading cannot read, so
self-play cannot see a reading hole; a foreign partner can.

**Check that the convention was on.** A `.bbsa` file holds only BBA's fields, so
Standard-Modern-Precision-KK read as a `.bbsa` is plain Precision and every KK
check on it passes. Switch the field on in `compare` (`--ns-set
bidding_conventions/kk_relay=true`), give the positions check a `--cards` folder
with the pack's JSON card, and count the convention's rules in the compare JSON.
Our own partner is checked by `bid-pbn --json --check-readings` (PRIMITIVES.md 8.3).

The **Brill replay** (`probes/tools/brill_replay.py`) is a development
tool, not a release gate: a few dozen to a hundred changed boards can't
resolve anything the adoption rule hasn't. Use it after a bad daily
board, for changes to explanations or how we read opponents' calls, and
as a trend in the periodic batch.

## 5a. Identity checks for batched refactors (Rick, 2026-12-05)

For a series of refactor PRs (the tuning-layer conversions, Phase A
card fields), every PR need not run the full set. Identity means identical
auctions, so no DD, no IMP scoring and no halves at any stage.

1. **Per PR (light, about 10 CPU minutes):** `bid test`, and the
   342-scenario compare with every robot profile and the default card
   (about 45 s each in release), auctions identical call by call. This
   catches the common mistakes.
2. **On the stack (full set):** every 4-5 PRs, or at the switch PRs,
   against the pre-conversion baseline:
   - the 100,000 random deals, auctions identical;
   - the BEN-match positions for every profile, replayed through
     `rbb call --batch` from the cached match (about 70,000 Rusty
     positions for 10,000 boards, a few minutes). If every Rusty call is
     identical, BEN's side is too: BEN is deterministic and cached, so
     no BEN run is needed for a refactor.
3. **On a difference:** attribute it first (the rule behind the first
   differing call usually names the module, and so the group PR); if
   not, bisect over the PR commits with `--rules-at` (about 4 full runs
   for 11 PRs). Fix that PR, and rerun only the profiles involved.

**When to stop batching:** if two or more PRs in a row fail at step 2,
the light check is missing the common errors; go back to the full set
per PR for the remaining groups. The trade-off pays when most PRs are
clean (about 3-4 CPU hours for the tuning conversions, against 13-18).

## 6. CPU is the budget (Rick, 2026-12-05)

The work is cheap in AI tokens and expensive in CPU on this Mac. The CPU
gate (one heavy job at a time, 10 of 12 cores) is the limiting factor,
so the timeline is planned around it:

1. **Never pay twice for the same answer.**
   - BEN's answers are cached (3-minute checks).
   - Double dummy is cached (`.rbb-cache/dd.jsonl`).
   - Brill's and GIB's answers are cached.
   - The 100k base run is reused for every variant against the same
     head.
   - Simulation results are cached by position and seed.
2. **Cheapest test first, and stop early.**
   - Targeted `bid test <module>` while working, and the full pack once
     before adopting.
   - Then the 100k (4 min), then the BEN check (3 min).
   - A refactor that already differs on the tripwire doesn't run the
     big checks.
3. **Keep the gate busy, never idle.**
   - A queue of ready jobs, so the gate never sits free while a session
     waits on a message or on Rick.
   - Long studies, such as Phase B's offline check, calibration matches
     and replays, run overnight.
4. **Don't duplicate across sessions.**
   - One session runs each kind of check (9.3).
   - Results land in shared run directories the other session reads.
5. **More hardware is Rick's call.** The droplet or a rented machine
   could take overnight batch jobs. It isn't needed while the caches
   keep checks at minutes.

The CPU ledger (TOOLS 6.1) shows where the time went.

## 6a. The supervisor session (Rick, 2026-12-05)

The session Rick talks to is a supervisor. It runs nothing that may take
more than about 10 seconds in the foreground, including anything that
waits on the CPU gate. Matches, compares, data scans, builds and studies
go to background agents or background commands, with a scheduled
check-in, and results are reported when they land. The conversation
never blocks on a job.

## 7. Long jobs and stalls (Rick, 2026-12-05)

Several times this week a session waited on a report from an agent that
had died or stalled, and nobody noticed until Rick checked in hours
later. The rules:

1. **Every delegated long job states an ETA**, and the delegating session
   schedules its own check-in at the ETA plus 30%. It does not rely on
   the agent's completion notice.
2. **Liveness comes from the job, not the agent.** Long jobs write
   progress to a log, as `match.py` does. "Alive" means the log is
   still growing.
3. **On a stall, the session doesn't wait.** It restarts the job from
   its resume point (`match.py --resume`, cached answers), or records
   the failure and moves on to the next queued job.

The watchdog (TOOLS 6.2) catches what the sessions miss.

## 8. Results that drive the system

Register the results that steer later work (baselines, fitted parameters, calibrations), not everyday compares, with their provenance, and re-run them when they go stale. The mechanics and the list are in TOOLS 6.3. A setting that came from a registered result cites its record in the notes.

## 8a. The schedule and how long things take (Rick, 2026-12-05)

Rick follows the work on his phone through a Gantt chart: iCloud Drive,
folder "Claude Roadmaps/rusty", file `roadmap.pdf`. `~/bin/rusty-gantt`
renders it every 15 minutes (launchd `com.rick.rusty-gantt`), rewriting
only when something changed. Two files in that folder feed it, and the
sessions keep both current:

- **`tasks.toml`, the schedule.** One `[[task]]` per roadmap item, with
  group, name, type, owner (`main`, `measure`, `rick`, `thorvald`),
  start, end and status. Status is one of `todo`, `running`, `done`,
  `blocked`, `rick` (waiting on Rick) or `wait` (waiting on someone
  else). Update it when a task starts, finishes, slips or blocks, and
  run `~/bin/rusty-gantt` after editing.
  Name PRs with their repo prefix (`rbb #209`, `pack #328`, `seat #24`,
  `cc #176`), or give the task `refs = ["rbb#209", "pack#328"]`: a bare
  `#209` names no repo and the drift check can't follow it.
  `~/bin/roadmap-check` (master: iCloud `Claude Roadmaps/tools/roadmap_check.py`;
  `rusty-roadmap-check` is the same file) runs as the sessions' Stop hook
  and from rusty-gantt; it lists open tasks whose PRs have all merged,
  recent merges no task mentions, slipped dates and worklog lag. When it
  blocks a stop, fix what it lists before finishing. Rusty is one of the
  projects in iCloud `Claude Roadmaps/projects.toml`; the weekly rollup across
  them is `Roadmaps/this-week.pdf`.
- **`worklog.jsonl`, how long things actually take.** One line per
  finished piece of work: `type`, `name`, `session`, `start`, `end`,
  `active_h` (working time, not counting waits), `cpu_min` (CPU-gate
  time, from the ledger once it exists), `wait_h` (time spent waiting
  on Rick or another session), `outcome` (adopted, rejected, done) and
  `source` (the log or run it came from).

  Types so far: convention, card-field group, primitive,
  simulation-decision, rule-fix, probe (a question about an auction or
  a robot), refactor, ben-check, 100k-check, calibration, study, tool,
  regression, decision. Record the common ones every time. Measured
  values only; leave a field out rather than guess.

The chart prints the median active, CPU and waiting time per type. New
tasks in `tasks.toml` are scheduled from those medians once a type has
three or more entries, and from judgment until then.

**Held for Rick (2026-12-05):** the top of the roadmap chart lists
finished work held for his review before release, and every question or
approval that blocks work (`[[hold]]` entries in `tasks.toml`). A session
adds an entry when it holds something for him, and removes it when he
decides.

## 9. Running without waiting on Rick

The work has stalled on two kinds of question: approvals (merge, push,
run) and judgment calls with a sensible default. The rules below
answer both in advance. Anything they don't cover goes on the open list
(9.1) with the default taken, and work continues.

### 9.1 The open list

One file, `docs/FOR-RICK.md`, replaces questions scattered across
BIDDING-MODEL §7, §8 "For Rick" and the notes. Each entry gives:
- the date and the question in one sentence;
- the **default taken** and where it's recorded;
- the evidence (run directory or commit);
- what reversing it would take.

Rick reads it when he can. An answer becomes a dated ruling in the
right notes file, and the entry closes.

### 9.2 Standing permissions (approved by Rick, 2026-12-05)

These run without asking:
- Push work branches in this repo and the pack, and open PRs.
- Merge a pack branch into `bottom-review` (or its successor) when section 5
  holds.
- Push measurement tools, reviews and dashboard data to rusty main.
- Run BEN checks, replays and 100k comparisons through cpu-gate,
  including Brill's public service at the existing courtesy (one
  request a second, cached).

Still Rick's:
- Merging to pack main or tagging a release.
- Deploying the Brill seat.
- Anything sent to other people (Thorvald, mailing lists, issues on
  others' repos).
- Deleting history.

### 9.3 The pipeline

Each pack commit on the integration branch triggers four steps:
1. The 100k verdict.
2. The BEN check, paired with the last accepted run (`match.py`,
   `match_families.py`, `match_game_split.py`).
3. A line in the BEN record.
4. On failure, an entry on the open list.

The main session can run the BEN check itself, since the tools are on
main once `ben-checkpoint` merges, instead of messaging the measurement
session.

**Weekly:**
- A release candidate, if the integration branch moved (5b), and the
  Brill replay as a trend, not a gate.
- One Pushover digest: what was adopted, the BEN figure, the open list's
  length, and whether a release is ready.

Failures alert at once (as `brill-daily` now does).
