# Readings check: competitive and double spots (2026-12-06)

Measurement only: no rule or engine change. The B2 offline check
(docs/reviews/2026-12-06-sim-offline-check.md) found that the real hidden
hands meet our dealer3 conditions in only about 65% of competitive and
double positions. This study finds which earlier call's reading excluded
each real hand, and by what. The tool is `probes/tools/readings_check.py`.

## Verdict

**Over B2's whole pool, not its sample, the agreement is 68.6%**:
competitive 69.1%, double 65.6%. The two sources are very different.
In random self-play, where every seat is Rusty, it's 81.1%. In the s8 BEN
match it's 44.7%. B2's sample weighted the two sources equally, which is
why it reported about 65%. Other decision types are at 88.5% in the same
run.

There are two separate causes, and each has one systemic fix.

1. **Self-play (Rusty's own calls): the reading uses a different rule
   from the one that bid.** For 2,214 of the 2,308 own-call culprits
   (96%), the engine, given the real hand, makes the same call by a
   *different* rule from the one partner reads it by. That is the
   "calls read as a higher rule than chose them" problem
   (docs/JUDGMENT-LAYER.md §4), and it is nearly the whole self-play gap.
   If each such call were read so that it admits the hand of the rule
   that chose it, self-play agreement would go from **81.1% to 98.3%**
   (competitive 79.4 → 98.5, double 82.9 → 97.9).
2. **The BEN match: BEN doesn't bid to its own explanations.** Our reading
   of BEN's calls is mostly BEN's own announced meaning, heard as
   `--meanings`. In 3,107 of the 4,405 culprits that are BEN's own calls
   (70%), **BEN's real hand is outside BEN's own explanation**. BEN opens
   1M on 10 HCP when it says 11-20, competes to 4S below its stated
   minimum, and doubles for takeout with a 5-card unbid major. Only 1,298
   culprits (30%) are hands BEN's own words admit but our rules read more
   narrowly. If BEN's calls outside its own explanation were admitted
   (a looser reading of robot explanations), s8 would go from **44.7% to
   74.8%**. If every BEN call were admitted, it would reach 93.7%.

Both fixes together take the pool from 68.6% to **91.6%** (s8 79.0%,
self-play 98.3%). That is about where the other decision types already
are.

**The top five fixes, one at a time.** Each is a family of read-as pairs
named below. Over the pool, greedy order:

| fixes | added | pool | self-play | s8 |
|---:|---|---:|---:|---:|
| 0 | today | 68.6% | 81.1% | 44.7% |
| 1 | LoTT "Competes: to play" read as a constructive raise | 71.8% | 85.7% | |
| 2 | wide takeout / reopening double read as its narrow sibling | 75.0% | 90.1% | |
| 3 | BEN's calls read by total-tricks.bid "Competes: to play" | 76.5% | | 48.8% |
| 4 | pass read as its capped sibling | 77.8% | 91.8% | |
| 5 | weak two read as its stricter sibling | 78.9% | 93.4% | |

So **the top five fixes would raise agreement from about 69% to about 79%
over the pool, and from 81% to 93% in self-play.** The rest of the s8 gap
isn't a list of rules. It's the single question of how much to trust a
robot's explanation (cause 2 above). Looked at one reading rule at a time
(the tool's own greedy pick), the top five reach only 74.7%. The fixes
pay off when they're made by family, not by rule.

**Too narrow or off-system.** For Rusty's own calls, the question doesn't
arise. A call our own rules bid, but our own reading excludes, is a
reader/bidder mismatch by definition. The outside readings (GIB's tree,
Brill's /explain) still agree that most of those hands are normal for the
call: 1,420 too narrow against 508 off-system and 380 unjudged. For BEN's
calls, by BEN's own explanation, 70% are off-system in BEN's own terms.
By any outside reading (BEN, GIB or Brill), 2,528 are too narrow, 1,878
off-system and 132 inferred from another seat's call.

## The top offenders, with file:line

Self-play lines are from the pack compiled into rbb 0.20.0, as of
2026-12-05 13:13: the rules B2 and this run used for the random deals,
and today's release binary. The s8 lines are from the s8 match pack
`open4-bba8707`. The counts are culprit calls (a seat's real hand
excluded at that call).

1. **LoTT competes read as constructive raises** (667 positions over the
   pool). The call is chosen by `competitive/total-tricks.bid:89`, `:97`
   or `:117` ("Competes: to play", `lott_trumps(x)=8`, `hcp>=5`, a low
   priority). Partner reads it by the higher-priority constructive raise
   with the same call:
   - `competitive/advances.bid:183` "Raise: 7-11 total points,
     three-card support" (62);
   - `:185` "Raise: four-card support, 8-11 total points" (65);
   - `:137` / `:149` "Raise: 8-11 with three, up to 11 with four" (83);
   - `competitive/after-interference.bid:295` "Raise: 7-10, three-card
     support, five in a minor" (41);
   - `base/weak-two-responses.bid:263` "Game: 18+ with support" (43).

   The real hands are 5-7 HCP raises with three trumps, read as 7 or 8+.
   `rbb bid rules -a "1C 1D 1H" --call 2D` shows the pair: advances.bid:149
   claims the call, and total-tricks.bid:89 is marked "not how partner
   reads it".
2. **Wide takeout doubles read as the narrow sibling** (713). The call is
   chosen by `competitive/takeout-double.bid:45` ("the unbid suits and
   12+, or any 18+") and read by `:65` ("the unbid suits and 12+",
   `x<=2`, unbid majors at most 4) in 402 culprits. Also:
   - `competitive/vs-preempts.bid:66` → `:75` (102);
   - `:130` → `:134` (43);
   - `competitive/balancing.bid:43` → `:52` (63).

   The real hands are the strong ones the wide rule admits: 17-20 HCP
   with a 5-card unbid major (to bid later), three cards in their suit,
   or a 6-card minor. They miss by one card on a suit end (D/C/H/S maximum
   +1 in most of them).
3. **The s8 reading of BEN's competitive calls through
   `competitive/total-tricks.bid:97` / `:117`** "Competes: to play" (436
   positions, almost all BEN). BEN's 3S/4S/4H competes are read with an
   HCP floor that BEN's hand misses by 1-2 (154 and 84 culprits), plus our
   exact LoTT trump count. The part where BEN's hands meet its own
   explanation (155) is ours to widen. The rest is cause 2.
4. **Passes read as the capped sibling** (240). The pass is chosen by one
   rule and read by its neighbour with the cap:
   - `base/rebids.bid:830` → `:827` "No further bid" (69);
   - `:1465` → `:1463` (60);
   - `competitive/advances.bid:202` → `:201` "Not enough to advance"
     (34).

   Opener passes with 16-20 HCP and is read as at most 15-17. The
   miss is 1-3 HCP at the top, sometimes more. That's a gap in the rebid
   rules (no forcing call fits the strong hand) as much as a reading.
5. **Weak twos read as the stricter sibling** (221). The call is chosen by
   `base/preempts.bid:82` ("Weak two: six, 4-10") and read by `:107` /
   `:111`, whose reading demands 1-4 cards in every side suit. The real
   hands have a void or a 5-card side suit (S min +1 or C max +1).

Next by size, all read-as pairs in self-play:
- `base/rebids.bid:1217` → `:1161` (35): "Raise with extras: 18+"
  read as a plain raise of three or more;
- `competitive/overcalls.bid:292` / `:295` (68): "Takeout: two suits,
  15+, unbalanced", which our bidder makes on 13-14 balanced hands;
- `competitive/takeout-double.bid:480` (30): "Free bid: five or more",
  made on four.

In s8 the long tail after the top three is BEN's natural calls:
- calls no rule of ours reads (4S 126, 3NT 116, 4H 98, 5D 53, 3C 53),
  read from BEN's text alone, which its hand misses;
- `base/base.bid:68` / `:65` major openings (BEN opens 10 HCP, 81);
- `base/base.bid:80` "No opening bid" (77): negative inferences, where
  BEN passes hands our system opens.

## How the failures look

- **Whose hand is excluded.** In self-play it's spread evenly: RHO 7.2%,
  partner 7.1%, LHO 6.3% of positions. In s8 it's the opponents: RHO
  31.8%, LHO 30.1%, partner 7.0%. Almost every culprit is the excluded
  seat's own call. Only 4-5% are inferences from another seat's call.
- **What fails.** Nearly every culprit fails a `shown` clause. Range ends
  fail beside it in about three culprits out of four. In self-play the
  range misses are mostly suit-length ends by one card (1,381 by one,
  281 by two). The HCP misses spread wider, with 106 of the low ends 4
  or more below. In s8 HCP floors dominate, missed by one (1,308 pool
  wide) or two (541). Negative inferences ("didn't bid X") alone exclude
  a hand in 416 s8 culprits and one self-play culprit. They're BEN passing
  or bidding where our system would have done something else.
- **A tolerance instead of fixes.** If every culprit whose range misses
  are all at most one were admitted, the pool would reach 81.4% (s8
  66.0%, self-play 89.5%). At most two, 86.0%. This is an upper bound,
  because a `shown` clause failing beside the range is assumed to go
  with it. It's a cheap sampler-side mitigation (widen each end by one
  when building the conditions). The read-as fix is better for
  self-play: it reaches 98.3% without loosening any reading.
- **Positions with a single culprit rule:** 3,958 of the 5,368 failing
  positions. Fixing every rule that is the only one somewhere would give
  91.7%.

## What it means

- **For B2c and B3 (simulation in the engine):** the competitive pass,
  B2's best family, is the one most hurt in self-play by the LoTT and
  takeout read-as pairs. Fixing those first makes its conditions honest.
- **For Phase A (values to the card):** the read-as pairs are rule
  questions. Either the narrow sibling admits what the wide sibling bids,
  or partner reads the call as the union of the rules that can make it.
  The second is an engine change that fixes the whole class at once.
  `compare` already counts the class ("calls read as a higher rule than
  chose them", `read_as`).
- **Against robots:** treat a robot's explanation as approximate, its
  HCP ends ±1-2 and its lengths ±1. Or read its calls through its card
  (Brill, BEN; ROADMAP 5.8) rather than its text. This matters for
  simulated decisions against BEN and in the Brill dailies alike.

## Where the data is thin

- **The rules differ by source**, as in B2: s8 on pack `open4-bba8707`,
  self-play on rbb 0.20.0's compiled pack. Groups are matched across them
  by file and explanation, not by line. Lines are given per source.
- **The bidder check** asks today's same binary and rules what it bids
  with the real hand. All 2,308 self-play own-call culprits came back
  with the same call, so the read-as split is exact for self-play. For
  Rusty's calls in s8, the heard meanings are replayed: 340 of 355 are
  read-as pairs too, the same families. BEN's own calls can't be asked.
- **Outside readings** are archives only, with nothing fetched: GIB's
  tree (20k positions) and Brill's /explain cache (3.4k auctions). Each
  reading checks HCP and suit lengths only. GIB's tree and Brill's
  reading are 2/1 systems close to ours, not BEN's. Many competitive
  auctions have neither, so they're "unjudged".
- **"If fixed" means "admits every real hand that rule now excludes".**
  It doesn't check what else the wider reading would admit, so it's
  the upper bound of each fix. The family groupings (LoTT, takeout,
  pass, weak two) are by chosen rule and are mine.
- **Double dummy, decisions and the pool** are B2's: 17,089 competitive
  or double positions, 3,920 + 3,171 from s8, 8,157 + 4,961 self-play,
  plus 3,130 other positions for contrast. This check covers the whole
  pool, not B2's 416 simulated positions. On those 416, its fit verdict
  matches B2's in every case (shown or ranges mode as B2 used).

## Method

For each position, one `rbb call --batch --knowledge` query, the same one
B2's collect made, keeping every step's knowledge rather than only the
last. For each hidden seat and step, the seat's range ends (HCP, suit
lengths, balanced) are checked on the real hand in Python. Its `shown`
clauses are checked in dealer3: sim_script.py's translation, one dealer3
run a position, each clause labelled.

A **culprit** is a step at which a failure appears that is still there in
the final condition. Range ends are keyed by kind, so tightening an
already failed end doesn't count as a new culprit. This is
doubling_sim_pilot.py's `excluded_by`, made exact per clause and per
step. The `bidder` pass asks the engine what it would bid with the real
hand at each Rusty own-call culprit, and by which rule.

```sh
R=.rbb-cache/readings   # rbb and pack-open4-bba8707 copied from B2's run dir
T=probes/tools/readings_check.py
S8=<main checkout>/.rbb-cache/match/s8-open4bba8707-meanings-vs-ben-pavlicek-5000000-10k
./cpu-gate.sh -c 4 python3 $T run --decisions $R/dec-focus.jsonl --out $R/full --other 3000 \
    --s8 $S8 --s8-rules $R/pack-open4-bba8707 --rbb $R/rbb
./cpu-gate.sh -c 2 python3 $T bidder --workers 2 --decisions $R/dec-focus.jsonl --out $R/full \
    --s8 $S8 --s8-rules $R/pack-open4-bba8707 --rbb $R/rbb
python3 $T report --out $R/full --md report.md [--source random|s8]
```

`dec-focus.jsonl` is B2's `decisions.jsonl` without its `know` field.

**CPU** (from `~/.cache/rbb/ledger.tsv`): 0.30 core-hours granted
(run 4 × 235 s, bidder 4 × 18 s and 2 × 31 s). About 2 hours went to
waiting in the cpu-gate queue.
