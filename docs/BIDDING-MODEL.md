# The bidding model: decisions and their basis

What the engine and the rules believe about a partnership's hands and
roles beyond what single conventions say: who decides, what a call's
range is, how slam values are counted, what controls are known. Each
entry gives the decision, who made it and when, and the evidence, so a
later change can tell a settled point from a guess.

Status words: **decided** (Rick ruled), **measured** (an experiment
settled it), **proposed** (not yet ruled or built), **open** (a question).
Related: [JUDGMENT-LAYER.md](JUDGMENT-LAYER.md) (the top-down layer and
its first decisions, 2026-09-30), [DESIGN.md](DESIGN.md) ("par decides,
BBA teaches").

## 1. Why this document

Slams are Rusty's costliest weakness: on 1,000 random deals bid by
WBridge5, Rusty lost 2.52 IMPs a board on slam deals against WBridge5's
auctions (memory: WBridge5 probes, 2026-11-24). Rick (2026-11-25): the
conventions are in decent shape; what is missing is the fundamentals
for *using* what the calls convey: who is captain, what each call's
range really is, and what is known about controls. Decisions on those
fundamentals live here.

## 2. Captaincy

**Decided (Rick, 2026-11-25).** The captain is normally the partner of
the player who limited their hand first. The captain sets the strain and
the level, sometimes by asking partner a question. The limited hand
describes and answers; it does not decide, and **it never makes a slam
move on its own**.

- A pass limits a hand (GIB: "No suitable call -- 11- HCP; 12- total
  points"), and so do a limit raise, a notrump bid with a range, a
  preempt, a weak two and a sign-off.
- Example: P–P–1♠–P–2♣ (Drury)–P–4♠. Responder limited their hand
  twice, by passing and then by Drury (10-12 support points). Opener is
  captain; responder must not bid 4NT, whatever the count opposite
  opener's top says.

**Earlier decision (Rick, 2026-09-30, JUDGMENT-LAYER.md "Decisions"
2):** define `captain` from the width of each partner's shown range
(about four points or less), not from a per-call attribute; the asker is
captain after partner answers.

**What exists** (`crates/engine/src/eval.rs`, `"captain"`,
`CAPTAIN_WIDTH = 3`): I am captain when partner's whole-point range is
four points wide or less and mine is wider, or partner has answered my
question. It is recomputed at every call. At the pack's `bottom-review` (2026-12-13)
no rule reads the term at all (`grep -w captain --include='*.bid'` finds
only comments that describe the idea); no keycard ask or control bid does.

**Gaps against the 2026-11-25 ruling:**
1. A top alone does not count as a limit: a passed hand (0-11 HCP) is
   eleven points wide, so it never makes partner captain.
2. It is not sticky. "Who limited first" is history; width is
   recomputed and can swap when a later call narrows the other hand.
3. The slam rules ignore it. In the Drury example the width rule would
   have made opener captain (responder's support points 10-12), but
   `rkcb-1430.bid:69` asked from responder's seat anyway.

**Built since (2026-12-16, KK relay E4):** a call may hand the role over
by agreement, `sets captain=me` (rule language 10): the caller becomes the
captain as if his partner had limited. The KK asker says it on his first
relay; the teller describes and makes no slam move of his own beyond the
overrides the system defines. See docs/PRIMITIVES.md 2.4.

**Proposed:** captaincy as side state, set by the first call that
limits a hand: a pass, a call whose range has a top within reach of the
rest of the auction, or the answer to a question. The partner of that
hand is captain until an ask and its answer hand the role over. Slam
moves (keycard asks, control bids, quantitative raises, grand-slam tries)
are made by the captain; the limited hand only answers and accepts or
declines invitations. To rule on: does a passed hand stay limited after a
fit jump or Drury shows a maximum pass? Is opener limited by a 1NT
rebid but not by a new suit (2026-09-30 says opener's new suit,
normally 12-18, does not limit yet)?

## 3. Ranges: floors, tops, and where tops come from

### 3.1 Counting partner's floor, not top

**Measured (2026-11-24/25).** The keycard ask facing a non-forcing
partner (`rkcb-1430.bid:69`, `slam_values_limited`) counted the
partnership's points with partner at their *maximum* and needed the
own hand to have four losers or fewer. Rick: the losers test "doesn't
make any sense" (2026-11-24). Removing it, on 100,000 random deals (the
BBA 21GF set), scored against par:

| variant | auctions changed | IMPs a board | slams bid that make | slams that fail |
|---|---|---|---|---|
| base (losers ≤ 4) | – | – | 2,712 | 797 |
| losers test removed | 6,218 | −0.217 ± 0.007 | 3,800 | 3,496 |
| width ≤ 4 instead of losers | 329 | −0.005 | | |
| losers or width ≤ 4 | 168 | −0.003 | | |
| floor, or top when partner's range is narrow (≤ 5), no losers test | 1,261 | −0.012 ± 0.003 | 3,145 | 1,198 |
| same, and the fit ask (`fit_slam_values`) on the floor only | 836 | +0.002 ± 0.003 | 2,983 | 966 |
| same, and the ask needs an eight-card fit | 749 | **+0.004 ± 0.003** | 2,944 | 922 |

Without the losers test, 2,323 of the bad asks came from that one rule,
and most went wrong for want of values (combined 22-28 HCP). Only 17% of
the extra failing slams had a side suit neither hand controlled; 19%
were missing two keycards.

Rick's reading of the two typical failures (2026-11-25):
- P–P–1♠–P–2♣(Drury)–P–4♠, asked by ♠J742 ♥2 ♦Q52 ♣KJ543 (7 HCP):
  opener's 4♠ shows game values and no interest; the Drury hand is
  limited and never asks (section 2).
- 1♦–1♥–4♥, asked by ♠K75 ♥9753 ♦6 ♣KJT64: opener shows 19-21, and 7
  HCP opposite that is not enough for slam.

**Principle (proposed, from the measurement):** count partner on their
floor. Count partner's top only when their range is narrow, and only
when the call that set the top was a real limit (not a catch-all, 3.2).
The losers test goes. The variant on the last line of the table is
in a local worktree, not committed; captaincy (section 2) may make most
of it unnecessary, and is to be measured first.

### 3.2 Tops come from stronger alternatives

**Finding (2026-11-25).** A call's top is inferred from the calls a
stronger hand would have made instead. Where a module offers no
stronger alternative, the catch-all call keeps an open top. After
P–P–1♠–P–2♣ (Drury), our opener has 2♠ (12 or less), 2♦ (13-14) and 4♠
(15+), plus natural rebids, and no slam try. So our 4♠ reads 15-31
support points. GIB's tree has 3♠ (19-22, forcing), three splinters
(18-22), 4♦/4♥ voids (18-22) and 3♣ (13-14), so its 4♠ is 14-18.

Consequences:
- partner counts a maximum that is not there (the bad keycard asks);
- a strong hand has no way to show its extras, so slams are missed
  from the other side too.

**Rick (2026-11-25), the tops these calls should have:**
- **Drury 4♠** does not go up to 28: with that much opposite a Drury
  bidder's 10 or more, opener looks for slam. Its top is where opener's
  slam try starts (GIB: 4♠ 14-18, 3♠ 19-22 forcing).
- **Splinter by responder** (1♠–4♣) is normally 10-12 HCP, 13-15
  support points: a limited bid. With more, responder uses Jacoby 2NT,
  or without it starts with a 2/1 and supports at the three level (no
  fast arrival). Ours reads 11-15 HCP.

**Proposed:** every module that ends in a game bid should either give it
a real top, or the engine should read a catch-all game bid on its floor.
Then the system needs the stronger calls (slam tries) that make the top
true. The GIB comparison (section 4) lists the open tops.

### 3.3 Which count each hand uses

**Decided (Rick, 2026-11-25).** The hand with the long trumps counts its
own points (HCP plus length), never support points; support points
(shortness counted as dummy) belong to the hand with fewer trumps.

**Finding:** our rules break this in many places. `tp(x)` is one
measure, "support points, shortness capped by trumps held", whichever
hand holds it. The pack uses it about 170 times, across Drury, Bergen,
Jacoby 2NT, jump raises, game tries, the base rebids and slam entry.
After P–P–1♠–P–2♣ (Drury), opener's rebids are written as
`tp(M)<=12`, `13..14` and `>=15`: the long-trump hand counting
shortness. Slam entry already tells the two apart (`count_long`: HCP
plus length for the longer hand). The calls do not, so what partner
reads is in the wrong unit, and our declarer points stay unnarrowed:
after opener's 4♠ the engine knows 10-27 declarer points, where GIB
says 14-18 total points.

**Proposed:** go through the `tp(x)` uses by who holds the long trumps.
A rebid by the hand that showed the suit first (opener after a raise,
responder after opener raises a major) counts HCP plus length. The raiser
keeps support points. Where a rule can be either hand, the engine could
give the term both meanings (`tp(x)` as declarer points when the hand
has shown more trumps than partner). That is a language question for
CONTRACT.md before it is built.

**Built (2026-11-25, pack `bottom-review` 71ad51d):** about 60 long-hand
uses of `tp(x)` became `hcp+length_points`. Thresholds were kept where a
5-3-3-2 counts the same, and moved to GIB's numbers where GIB's tree states
a range. **Revised (Rick, 2026-11-26):** the GIB numbers are provisional.
GIB finds flaws; it is not the target. We don't know its primitives (how it
counts points) or how honestly it bids to its own descriptions, so its
boundaries won't match ours exactly. Where a threshold matters, par tests
settle it; GIB and probes of BBA, Brill and WBridge5 show the boundaries
others use (the range probe, `probes/range-probe/`, starts with
responder's 1NT after 1x–P).

**Rules or engine (2026-11-26):** which count a hand uses (declarer points
for the long hand, support points for the short) belongs in the engine: it
knows from the auction which hand has shown more trumps, and the rules
should only state the range. Auctions where either hand may be the long
one need that engine change (a role-aware `tp`); it is on the work queue
(section 8), not yet built. Ranges themselves stay in the rules.

### 3.4 Openings have tops in points, not only HCP

**Decided (Rick, 2026-11-25).** A one-level opening cannot hold 31
points: with 22 or more the hand opens 2♣. GIB: 1♠ opening 11-21 HCP,
12-22 total points.

**Finding:** our 1♠ opening reads 10-21 HCP, with declarer points up to
27 and support points up to 31. The strong 2♣ shows `hcp>=22`, or
`hcp>=17, losers<=4, hcp+length_points>=23` for an unbalanced hand
(strong-openings.bid). The engine keeps ranges, not disjunctions, so
it cannot draw a points top from "not that" (the losers term blocks it).
Every count opposite an opening (partner's top in 3.1, the slam counts)
inherits the open top.

How the 31 arises after P–P–1♠–P–2♣–P–4♠ (`knowledge.rs`,
`support_bonus` and the `tp` narrowing): support points are bounded by
the HCP top plus the most shortness the lengths allow, capped at the
trumps held. Opener's HCP top is 21, because 2♣ takes 22+. Spades are
known 4-10 and the side suits 0-9, so two voids are allowed: 5 + 5 = 10
shortness points, capped at 10 trumps, for 21 + 10 = 31. Four things
stack up:
1. HCP and lengths are kept as separate ranges, so the HCP top and the
   shortness top are added although no hand holds both: a hand with ten
   spades and two voids holds at most 19 HCP.
2. Nothing caps opener's length (a 1♠ opening "could" hold ten spades).
3. The long-trump hand is counted in support points at all (3.3).
4. 4♠ itself says only "15+" (3.2), and the opening has no points top
   (above).

**Rick (2026-11-25):** the 1♠ opening is normally 12-21 HCP, and not
enough for a 2♣ opening by tricks. With five spades and 25 declarer
points the hand would almost always open 2♣.

**Tried (2026-11-25, pack worktree `points-tops`, not merged), on the
100,000 random deals with the freak-pattern engine:**
- the one-level openings show `hcp+length_points<=22 | hcp<=18`;
- a new 2♣ "23+ declarer points" (19+ HCP, unbalanced);
- Drury 4M becomes 15-18, with a new 3M slam try at 19+;
- responder's splinter becomes 10-12 HCP.

Together: 881 auctions changed, -931 IMPs from par, and the bidding
side's contract errors -1,306. Grouped by the first call that changed:
- the Drury 3M slam try, -666: after 3M–4M opener still asks for
  keycards, through `slam_values`' "18 support points of my own"
  branch, which counts the long hand in support points (3.3);
- the quantitative 4NT over 1m–2♠ (strong jump shift)–3NT, -350:
  opener's new 20 top lets more responders pass
  `hcp + partner.hcp.max <= 35`, and 4NT goes down;
- the splinter, -18; Jacoby 2NT +11; the new 2♣ +60.

The tops themselves read right (1♠: decl 12-22; Drury 4♠: 15-18;
splinter: 10-12 HCP). The losses are in the rules downstream, which
were tuned on the open tops. Next: give each part its own measurement,
and before the Drury slam try, settle its follow-up (opener as the
captain, counting declarer points).

**Rick (2026-11-25): the bottom first, then rebalance the top.** The
higher bids (slam thresholds, quantitative 4NT, the Drury follow-ups)
must be rebalanced for the narrower ranges at the bottom. Before that,
review the early rounds more thoroughly against GIB (section 4.2).
GIB's own Drury continuation is a candidate to adopt. After
P–P–1♠–P–2♣–P–3♠ (3♠: 19-22, forcing), responder bids:
- 4♠ with 10-12 total points;
- 3NT: 3-4 spades, 9-11 HCP, partial stoppers;
- a cue bid of an ace (4♣/4♦/4♥) with 11-12 total points;
- 4NT Blackwood with 12.

**Proposed:** the one-level openings state their points top outright
(`hcp+length_points<=22` or similar, checked against the strong 2♣
rule so no hand is left without an opening), measured on random deals.

### 3.5 Ranges cover the normal hands; freaks bid outside the system

**Decided (Rick, 2026-11-25).** A call's ranges should cover 99% or
99.9% of the hands that make it, not every hand that could. Bidding
systems are not built for super-freaks, and conventions don't work with
them, so freak hands must not widen what partner reads. A freak bids
outside the system: a high preempt (4M, 5m), or 2♣ when it is strong,
whatever its points. Rick's example: 5=8=0=0 with 5 HCP might open 4♥,
but 4♥'s meaning must not include that pattern; it may be worth far
more if partner bids spades.

Background: a ten-card suit is 1 hand in 243,000 (1 in 61,000 in any
suit), and 10-3-0-0, the shape behind the 31 in 3.4, is 1 in 2.6
million. Yet the engine sets a top from any length it cannot rule out.

**What defines a freak (decided for a first version, Rick, 2026-11-25):** by how common the shape is, with the line at 99.9% as the card's default.
Rank the 39 hand patterns by frequency; the patterns past the
coverage line are freaks:

| coverage | the last normal patterns | freaks (share of hands) |
|---|---|---|
| 99% | … 7-4-1-1, 7-4-2-0 | 7-3-3-0, every 8+ suit, 7-5-1-0, 6-6-1-0 and rarer (0.96%) |
| 99.9% | … 7-5-1-0, 6-6-1-0 | 8-4-1-0, every 9+ suit, 7-6-0-0, 8-5-0-0 and rarer (0.09%) |

At 99.9%, no suit is longer than eight and there is at most one void
unless the hand is a freak. Rick's 5=8=0=0 (8-5-0-0, 0.003%) is a freak
either way.

At 99%, 8-2-2-1 and 7-3-3-0 would be freaks, although they preempt
normally; 99.9% looks the better default.

A second test may be needed for hands whose playing strength is far
from what their HCP say (Rick's 5-HCP 5=8=0=0 has about four losers).
That could be losers against points, or the count of tricks.

**Proposed:**
1. **Engine:** a `freak` term (the pattern is outside the coverage set,
   a card setting defaulting to 99.9%). A seat that has not shown a freak
   is read as not holding one: the shortness and length tops come only
   from normal patterns (`vertex_max` skips freak patterns), and so do
   the points tops that follow from them.
2. ~~**Rules:** a freak module whose calls show `freak`.~~ **Ruled
   out (Rick, 2026-11-25):** no call is known to show a freak. An
   8-5-0-0 may open 4♠, but that is advertised as a preempt, which
   could as easily be 8-3-1-1; partner reads it as a preempt. Freak
   hands borrow normal calls and the meanings stay normal. So there is
   no `freak` term for what a call shows. A hand term for choosing the
   call may come later, if a rule needs one.

   Rick, restated: with a freak the bidder chooses a call whose
   description won't match the hand but is the best bid anyhow, and
   partner and the opponents take it in its normal meaning. Gambling
   3NT is the one convention built for a freak, because that hand is
   common enough to earn one; other freaks find nothing that matches
   or describes them as well.
3. **Measure:** how often freaks occur in our random sets (about 0.1% of
   hands at 99.9%), and the effect on the ranges partner reads. The GIB
   comparison (section 4) should then show fewer open tops.

**Built, engine part (2026-11-25; branch `freak-patterns`, not yet
merged):** `knowledge.rs` holds the 25 normal patterns
(`NORMAL_PATTERNS`, through 6-6-1-0) and `is_freak`. A seat's lengths
and the counts they allow (length points, support-point bonus) come from
the length vectors of normal patterns only, each counted exactly rather
than at the corners of the length ranges. A seat is read as holding a
freak only when its calls together leave no normal pattern (seven
spades, then six hearts): its constraints are then read again with every
pattern allowed. No call shows a freak (Rick's ruling under 2).

What partner reads now: no suit longer than eight and at most four
length points until shown otherwise. The tops below are only what the
pattern arithmetic leaves; they are not the system's tops, which come
from the stronger alternatives (3.2, 3.4 and Rick's tops there). 1♠ opener reads decl 12-25 (was
12-30); the Drury 4♠ reads ♠sup 15-28 (was 15-31); the strong 2♣
(`hcp+length_points>=23`) reads 19+ HCP (was 17+); a splinter 15-22
support points (was 15-23).

Measured on the 100,000 random deals (against the balanced fix): 358
auctions changed. Distance from par +256 IMPs (+0.72 ± 0.25 a changed
board). For the side that bid the change: contract errors +144 and
doubling errors +608 (both halves agree). Most of the doubling gain is
penalty doubles of the opponents' overcalls and competitive bids, now
that their tops are known. Slams bid with a slam par went from 2,712 to
2,721; failed slams went from 797 to 798. In the GIB comparison,
call-boards with any difference fell from 441,390 to 310,162, and "open
top" in points fell from 326,897 to 180,961.

**Side effect on the slam thresholds.** The exact counts also tighten
deductions that have nothing to do with freaks. Every hand with four
spades and four clubs has a doubleton, so after 1♠–2♣ (which denies
four spades with 13+ support points) responder is read as holding at
most three spades. In 1♠–2♣–2♠–3♠ (Lawrence style) responder then
reads as 13+ HCP and 16+ support points (was 12+ and 12+). The long
hand's slam count, `slam_count` at 30 on partner's floor, was
calibrated (2026-10-01) when that floor was understated. Five
`slam/serious-3nt.test` cases now fail:
- a 13-14 HCP opener asks for keycards instead of bidding the
  non-serious 3NT;
- the 3NT reading itself contradicts the narrower ranges, so it shows
  nothing, and responder then signs off where the test expects a
  control bid.

The pack's slam thresholds need recalibrating against the new floors
before this engine change is released.

### 3.6 A call's description is narrower than its licence

**Decided (Rick, 2026-11-25).** ACBL lets a 1NT opening hold a
singleton A, K or Q, and players open 1NT with a six-card minor
(usually 6-3-3-2). Those hands may make the call, but the call is still
described, and partner still plans, as at least two cards in every suit
and at most five (2-5 each). This is 3.5's principle again: the rare
hand that bids within the licence does not widen what partner reads.
Our 1NT rules show `balanced` or 5-4-2-2 with honours in the short
suits, and partner reads 2-5 each (4.1, "Built").

**Third and fourth seat (Rick, 2026-11-25).** It is normally accepted
that a third- or fourth-seat 1♥/1♠ may be a four-card suit even when the
card says 1M promises five. So the light four-card opening there stays,
whatever `major_openings.min_length_3rd_4th` says; GIB's 5+ is a
different treatment, not a gap.

**The power double (Rick, 2026-11-25).** A double is read as takeout
(the unbid suits, 12+). If the doubler then shows a suit of his own, or
bids notrump, it converts to a power double: it no longer promises the
takeout double's shape or strength, and shows what an overcall of that
suit (or a 1NT overcall) would, with more strength: normally 18+ for a
suit (GIB may say 17+), and 19-21 for notrump, since a 1NT overcall is
15-18. Built as the rule clause `converts X` (docs/LANGUAGE.md section
5): the doubler's suit and notrump rebids carry it, and the engine reads
the seat again without the double's meaning (what the double denied
stays). After 1♦ X P 1♥ P 1♠ the doubler reads ♠5+, 18+ declarer points,
no heart length; after 1♦ X P 1♥ P 1NT, 19-21 balanced.

**Weak twos (Rick, 2026-12-06).** A weak two with a side void or a
five-card side suit is off-normal: allowed as a least lie or a
strategic call, but partner and the opponents read the normal shapes,
and the description does not widen to cover it. The readings check
(docs/reviews/2026-12-06-readings-competitive.md, family 4) counts these
as "read as a higher rule"; that mismatch is by design. A reading
change that removed the narrower readers (pack 1d048f6) was reverted
(bottom-review d0d237e).

**The least lie (Rick, 2026-11-26).** Sometimes no call fits the hand,
and the bidder chooses the least lie: a takeout double with four cards in
opener's suit, or 1♣–P–1♠–P–1NT with a singleton spade. Descriptions
don't widen to cover those hands. The takeout double still reads short in
their suit, and the 1NT rebid still reads at least two cards in every
suit. As with freaks (3.5), the meaning assumes the normal hand, and when
someone tells a least lie the table believes it. So a gap in the GIB
comparison that comes only from least-lie hands is not a flaw to fix.

**Inferences from calls not made** are fine: after 1♦–P–1♥–P–1♠–P–1NT
GIB's tree limits hands by the calls responder didn't choose, and ours may
do the same.

**Licence that depends on scoring (Rick, 2026-11-26).** After
1♦–1♥–1♠–1NT with 4-3-5-1, GIB lets opener rebid 2♦; we pass. Players
usually leave it in 1NT at matchpoints and correct to 2♦ at IMPs: 2♦ is
more likely to make, but 1NT making two beats 2♦ making two at
matchpoints. The `gibrest` request carries no scoring (`s=` auction,
`t=g`, client fields only), so the tree is one description for both
scorings; the robot's actual choice may still depend on scoring through
its simulations. Scoring-dependent licence belongs in our rules as
`scoring` conditions, not in the description partner reads.

### 3.8 Balancing: borrowing a king (Rick, 2026-11-26)

A balancing call is normally about 3 points lighter than the same call in
the direct seat: partner is marked with some values. So (1♣)–P–(P)–1NT is
12-14 when the direct 1NT overcall is 15-17. This is "borrowing a king".
Partner correspondingly subtracts a king when answering a balancing call,
so the king is not counted twice: advancer's thresholds after a balancing
call are about 3 points higher than after the direct one. The balancing
seat also covers the pass-out seat after the opponents find a fit and stop
low (e.g. (1♥)–P–(2♥)–P–(P)), where we did not act at all before
2026-11-26.

### 3.9 Styles, grouped by robot (Rick, 2026-11-26)

Many values are partnership agreement rather than right or wrong: the
power double's strength, a third-seat four-card major, a weak two with a
four-card side suit. Eventually each becomes a card setting, so people
can practise with Rusty on their own card. For now they are grouped by
robot (`general.style=bba`, `general.style=gib`), so a comparison run
against one robot switches all of its style at once. Each style also lists
every item it changes. That list is the map of what will need its own
setting later.

### 3.10 One-point differences wait for double dummy (Rick, 2026-11-28)

Where our range is within a point of GIB's or Brill's, it stays. The
robots differ by about a point among themselves (the range probe), and
double-dummy analysis will settle those boundaries later. The lower-level
work looks for gaps (calls and rules that are missing) and larger range
issues: two points or more, or a floor below every robot's.

### 3.11 Forces come from the auction's shape (Rick, 2026-11-27)

After 1M-1NT-2NT any bid by responder is game forcing, whatever it
means. A force like that is bounded: it ends at game. A general "never
pass partner's call we cannot read" is not: if both partners take that
view the auction can run to 7NT, and after one unread call the next is
apt to be unread too. So a "no rule applies" pass of a forcing call is
fixed by marking the forcing shape in the rules (with a last-resort game
bid when forced and no rule applies, uncontested only), not by changing
the engine's fallback. Thorvald's board: Brill daily 2026-11-24 MP
strongest hand, board 6.

### 3.12 A six-card major is shown before notrump (rebalance step 1, 2026-12-02)

The largest single strain class against BEN (checkpoint ck-bottom541067b,
10k Pavlicek boards) is "we played notrump, BEN a major": 511 boards,
-1,120 IMPs, and the first differing call is usually a 2NT or 3NT that
hides a six-card major (1D-1S-2C-3NT with KQJ962 of spades; 1S-3D-3NT with
AQT872). On 100k random deals the same calls lead our "wrong strain or
declarer" class. The principle:

- **Whoever holds six of a major shows it before bidding notrump**, when
  partner's bidding has not denied a doubleton in it. Six opposite a
  doubleton is the most common eight-card fit, and the notrump call
  closes the auction before partner can say "two".
- **The notrump calls that a six-card major would borrow are read as
  denying it** (2NT/3NT by responder after opener's new-suit rebid show
  at most five of responder's major, as GIB's tree reads them: "4-5 S").
- **The six-card hand's ladder:** weak, rebid the major (2M); invitational,
  jump in it (3M, 11-12: GIB's tree "invitational jump rebid, 6+");
  game values, fourth suit forcing and then game in the major opposite
  any answer that does not show a better place, or 4M directly on a card
  without fourth suit forcing.
- **Opener too**: over responder's invitational jump shift (which denies
  three of opener's major) six of the major and a singleton or void in
  responder's minor play 4M, not 3NT.

Minors are left out: 3NT with six diamonds is still right (five of a
minor's eleven tricks are not worth the nine of notrump), and the rules
say `y<=5 | y is C | y is D` for that reason. The pack's rules are in
responder-rebids.bid, fourth-suit-forcing.bid and rebids.bid (the
rebal-placement branch); results in section 8, item 18.

### 3.13 Who declares is decided by competing, not by right-siding (rebalance step 1, 2026-12-02)

"Declaring side" is the biggest kind of difference against BEN
(checkpoint ck2, 10k Pavlicek boards: 2,264 boards, -5,209 IMPs). It
means the other side declares at the other table, so it measures who
wins the auction, not which partner plays it:

- BEN's side declared at both tables on 1,761 boards (-4,134): we were
  outbid or did not enter. Rusty's side declared at both on 439 (-926):
  we bought it too high. 64 were passed out at one table (-149).
- Where the first difference is early (calls 1-4), it is mostly our
  pass where BEN bids: opening (149 boards, -427), an overcall or
  advance (about 270 boards, -500). 628 boards (-1,536) part later,
  in the competitive rounds.

Right-siding proper, the same strain played by the other partner, is
small:

- Against BEN, "same contract, other hand" is 435 boards for -29 IMPs;
  same side and strain at another level with a different declarer
  taking a different number of tricks is about -60 more.
- On 100k random deals, letting partner declare our contract (DD
  tricks from the other hand) would cost 5,203 IMPs net; no uncontested
  auction gains more than about +50 IMPs (1D-1H-1S-3NT, 189 boards).

So step 1 has no right-siding rule to build; the declaring-side losses
belong to step 3 (competitive judgment and the style questions on light
openings and overcalls). See item 19 in section 8.

### 3.14 Game thresholds: one point lower after a major raise (rebalance step 2, 2026-12-02)

At double dummy a major-suit game pays from about 22-23 combined HCP;
uncontested we bid it 41% of the time at 22 and 62% at 23 (100k random
deals, pack 07028bb). The leak sat with opener after a raise of his
major: the 71ad51d ladder, set to GIB's numbers when the count became HCP
plus length (3.3), was a point too high. Its par test the other way (one
point higher, 8.17(d)) had lost 319.

**Built (pack `rebal-games`, 6fb5082), the count unchanged (HCP plus
length for the long hand):**
- opposite the limit raise, game from 14 (was 15);
- after 1M-2M and the competitive single raise, game from 17 (was 18),
  invite or try with 16, pass up to 15;
- responder after a game try accepts from 9 support points, or 7 with
  help in the try suit (was 10 and 8).

**Verdict:** 100k random deals, the acting side's contract errors **+791
IMPs** (halves +571 / +220), distance from par +929, 577 boards. The
limit-raise accept alone was +435; the 1M-2M game +120 on top, the try
answers +28, the competitive ladder +236.

**Not changed:** notrump. 3NT on 23 combined HCP makes 22% and we bid it
42%, but the loss is spread across many auctions (the worst, 1NT-2NT-3NT
on 23, is 44 boards and -74 IMPs). Responder's limit raise with 12
support points: game was worth +0.8 a board before the accept moved,
+0.2 to +0.5 after; left alone.

**Rick, 2026-12-02:**
- **The long hand's shortness: not counted for now.** Counting opener's
  singleton or void opposite the limit raise (tp(M)>=14 in place of HCP
  plus length 14) gained a little more in contract errors (+481 against
  +435) on twice the boards. The extra games are near break-even once a
  failing game is taken as doubled. There are advanced ways to count the
  long trump hand's shortness, but we forgo them for now and keep HCP
  plus length (the variant is on local pack branch `games-v1t`).
- **A point below GIB's tree is fine.** Game after 1M-2M from 17 where GIB
  has 18: double dummy is enough to depart from GIB here.

### 3.15 Competitive judgment: what the passes and the doubles were hiding (rebalance step 3, 2026-12-02)

Method: a static double-dummy scan of the 100k random-deal base, at each
decision the alternative scored against the contract as it stood (valid
only where the auction would have ended there, or where their last bid
was natural and not forcing: cue bids and artificial calls make the scan
lie). The BEN match (ck2, s1p1, s2) chose where to look. The verdict is
always the 100k run: the acting side's contract errors, halves agreeing,
with doubling errors and distance from par beside it.

**Built (pack `rebal-compete`, final 79194a3), increments in order:**

| change | contract | halves | doubling | par |
|---|---|---|---|---|
| a defender's own long suit when they compete (V1) | +423 | +225 / +198 | +578 | +47 |
| opener's free three-level rebid: seven cards or 17+ (V2) | +919 | +295 / +624 | -643 | +23 |
| the same, seven cards and their cue bid (V2b) | +154 | +96 / +58 | +83 | -21 |
| takeout double of a major with three of theirs only from 15 (V4) | +430 | +251 / +179 | -241 | -13 |
| 1NT over their one-level overcall 8-10, GIB's floor (V5) | +164 | +91 / +73 | -81 | -72 |
| 4M opposite the weak two over their three-level bid, 18+ (V6) | +54 | +23 / +31 | +7 | +59 |
| six-card long-suit conditions back to V1's (V1c) | +76 | +54 / +22 | -52 | -3 |
| **all, against base b4dac89** | **+1,935** | **+933 / +1,002** | **-191** | **+5** |

**Principles:**
- **A long suit does not sell out.** A defender who has bid his own suit,
  unraised, bids it again over their competition with seven cards (two
  or three level), or with six at the two level not vulnerable or short
  in their suit, and at the three level only not vulnerable, short in
  their suit, with 13+. Five cards never.
- **Partner's silence caps opener.** After 1x (*) P (*), a free rebid at
  the three level over their natural bid needs seven cards or 17+; the
  reopening seat, their cue bid of our suit and their four-level bid
  keep the 13+ rebid.
- **Shape before values for a minimum takeout double of a major:** two
  or fewer of theirs, or 15+.
- **Game before the Law:** a game-going hand opposite a weak two bids
  game, not "competes to play".

**The doubling column.** Most of the doubling losses (V2, V4, V5) are
boards where we used to play our own contract undoubled and now sell out
while their contract goes down undoubled: a penalty double we no longer
convert (V2: -724 of -643 net). That is step 5's work (doubling
re-check), not a cost of bidding on: their doubles of contracts we no
longer reach were -60. Where both columns lost (their four-level bid,
contract -75 and doubling -140) the old rebid stays.

**Tried and not built:** the opening side's seven-card compete (+31,
halves differ); the two-level overcaller's game over their raise (-9 on
9 boards); a generic "game: the fit and the values" rule in the Law's
module (it became the reading of 1H (2S) 4H and broke opener's double).
The Law's own bids were near even in the static scan (-242 at the
vulnerable three level on 1,321 boards, +630 at the two level not
vulnerable): no change.

**Style, measured for Rick (card fields, default unchanged):**

| setting | boards | contract | halves | doubling | par |
|---|---|---|---|---|---|
| `general.min_hcp_open=11` | 11,622 | -7,708 | -3,591 / -4,117 | +4,159 | -2,325 |
| `general.min_hcp_open=10` | 16,439 | -13,953 | -6,506 / -7,447 | +6,390 | -4,890 |
| `overcalls.one_level_min=7` | 438 | -170 | -40 / -130 | -117 | +31 |
| `overcalls.one_level_min=6` | 858 | -406 | -125 / -281 | -195 | -64 |
| `overcalls.two_level_min=11` | 1,625 | -360 | -222 / -138 | +319 | -792 |
| `overcalls.two_level_min=10` | 3,184 | -949 | -526 / -423 | +701 | -1,304 |

Every lighter setting loses, both halves. The light openings lose most,
but the follow-ups still read the opening as 12+ (responder's game
ladder, the common floors), so the field change alone measures the
mismatch as much as the style; a fair test of light openings needs the
follow-ups to read the lighter floor, and the very-light card fields
(`general.third_fourth_light`, `general.very_light.*`) wired. The
overcall floors cost less but lose too. BEN's opening-pass and
no-overcall losses (base:66, overcalls:500) are IMP losses at double
dummy, and the errors yardstick charged BEN more than us at
overcalls:500 over 1m (B-A +91).

**p, the opponents' doubling chance:** no decision measured here needed
it as a rule term (Rick 2026-11-30: a term only if rules need it). The
design, when a sacrifice or bid-on decision does: one engine setting,
`p` (per-seat, defaulting to the robot mean of BBA and Brill, natural
at a student table), read by the valuation as the expected cost of a
contract above par: undoubled down with 1-p, doubled down with p. A
rule would reach it through one term, `they.double_rate` (0..100), and
the obvious first reader is the bid-on decision over their game and
the sacrifice. The opponent table (robot name to p) comes from the
seat service's logged player names.

### 3.16 Slam entry: the routes were missing, not the counts (rebalance step 4, 2026-12-03)

On the 100k random deals (pack 79194a3) the slams BBA bid and we did
not cost 24,417 IMPs on 2,033 boards, against 6,768 on 600 the other
way; with 33-34 HCP between us we bid slam 58-65% of the time when we
ended in notrump (BBA 87-97%). The counts in slam-entry (30/31/32 on
partner's floor) were not the problem: the auctions that should carry
the count had no call for it, so the hand fell to a "game, no fit" 3NT
or a fallback.

- **Four of partner's minor agrees it** in a game force, on the slam
  count (it passes 3NT): 1D-2H-3C-4C, 1D-2H-3D-4D. +710.
- **Facing a limited partner, the unlimited hand asks on partner's
  floor** (no losers test, Rick 2026-11-24): 1D-1S-4S-4NT, 1S-3S-4S-4NT.
  +637.
- **Drury's slam try gets answers:** a control bid with the top of the
  raise, else 4M, which opener passes below 22. +388.
- **The bba-style minor transfers take slam hands** (a shortness with
  game values, or 14+), then splinter or try with 4m; opener cues to
  accept, never asks (Rick 2026-11-28). +75.
- **2C-2D-3m:** responder shows a five-card major instead of the 3NT
  fallback. +74 (a 4m support raise lost 314 and was dropped).
- **6NT / 7NT on 33 / 37 between us** with no fit possible: a narrow
  catch, +13.
- **Serious 3NT (Lawrence style):** the five failing tests were wrong by
  double dummy (opener's 13-14 opposite responder's 16+ 3S makes 6S
  51-56%), and now expect what the engine bids.

Together (9f0a853 against 79194a3): **+1,897 IMPs** in the acting
side's contract errors (halves +970 / +927), distance from par +1,820,
doubling +17, 831 boards; "short of slam" 9,907 boards / 122,721 IMPs
-> 9,616 / 118,936. `bid test` 3,795 of 3,795.

Still open: notrump slam invitations at 31-32 (the 2/1 responder's
3NT with 17-19 opposite an unlimited opener; quantitative 4NT is
keycard there once a suit is bid); the 2C opener's slam after a
waiting 2D (BBA's positives find them); the BEN check.

### 3.7 What "total points" means in the GIB comparison

GIB states HCP and total points: HCP plus length for the long hand,
shortness for the hand with support. Ours has hcp, declarer points
(`dp`, "decl"), support points per strain (`tp`, "sup") and `points`.
The comparison in section 4 pairs GIB's total points with our support
points in the agreed suit, for the hand that has shown fewer trumps than
partner, and with our declarer points otherwise (3.3).

### 3.17 Doubles: trump tricks, not frequency (rebalance step 5, 2026-12-03)

Judged on the acting side's doubling errors on 100k random deals
(halves agreeing), contract errors and distance from par beside it. Base:
bottom-review e9db7de. Details: pack `penalty-doubles.notes.md`, "Rebalance
step 5".

**Where the doubling errors were.** Against BBA we were -10,720 IMPs
worse in doubling. The big cells are frequency, not judgment: their
uncontested game going down undoubled (6,023 boards against BBA's 3,701,
from step 2's extra games), their part score while par is ours, and
their pushed part scores (from step 3's sell-outs). A static double-dummy
scan of every defender's last pass showed which doubles a rule can see
and that pay: pushed part scores lose everywhere; five trumps with a top
honour in their low part score, and four trumps with three of AKQJT (or
five with two) against their uncontested game, gain.

**Built (pack `rebal-double`, rules d8c7b76):**

| change | boards | doubling (halves) | contract | par |
|---|---|---|---|---|
| their two-level part score on 21 known, three trumps with an honour, two quick tricks | 25 | +25 (+22 / +3) | +8 | -44 |
| a trump stack: five of theirs with a top honour, 8 HCP, partner has bid (alone at two and three level) | 91 | +80 (+8 / +72) | -13 | -282 |
| their uncontested game on trump tricks (four with three of AKQJT, or five with two) | 446 | +786 (+309 / +477) | 0 | -1,002 |
| **all three, the stack at the two level only** | 522 | **+889 (+388 / +501)** | +4 | -1,213 |

The parts add (25 + 80 + 786 = 891 with the stack at both levels); the
stack lost at the three level (-50) and stays at the two. Distance from
par falls because a penalty double of a contract above par moves the
score away from par; the doubling column is the yardstick for a double.

**Principles:**
- **Double on trump tricks, not on the count of contracts that go down.**
  The undoubled failures that step 2 and step 3 created are mostly not
  doubleable from the auction; the ones that are, are trump holdings.
- **An uncontested game is doubled on trump tricks alone:** four trumps
  with three of the top five, or five with two. Partner's silence does
  not matter.
- **A trump stack doubles their two-level part score** when partner has
  bid: five with a top honour and 8 HCP.
- **Item 2 is built at the two level** on 21 known (20 known was even).

**The four doubling defaults, re-measured (each removed):** the
extra-trump pull's shortness clause never fires on random deals (kept);
the runout double after 1NT X, removing it +23 with halves differing
(kept); the sure-tricks slam double, removing it -125 with halves
agreeing (kept); the 1-2 level sacrifice double is the two-level item
above.

**p:** not needed; none of these doubles turns on how likely the
opponents are to double.

### 3.18 Game at 24 vulnerable at IMPs (Rick, 2026-12-06)

**Decided (Rick, 2026-12-06):** "yes 24 HCP is enough for a vul game at
imps. some of our NT decisions are based on 5- and 6-card suits. the
live sims may be the final answer here". The pack plays the study's g24
variant (docs/reviews/2026-12-06-game-thresholds-ab.md): tuning
`valuation.game_points.imps_vul` = 24; `invite_points`, matchpoints and
non-vulnerable stay at 25. The errors verdict was neutral (-47, halves
differ); real play with the expert spread +2,355 (halves agree), the BEN
check +42 at DD. Rick took real play as the referee here, with the live
sims to confirm.

The threshold is in total points, not HCP: the strength bands compare
`points` (HCP, ½ a ten, 1 a card beyond four; no length on the BBA
profile) against partner's shown range, and the notrump rebid counts are
`points + partner.hcp.min`. The bidder's own five- and six-card suits
count, partner's do not.

**Follow-up (Rick, 2026-12-13): 25 over 24 is intended; not lowered.**
With `invite_points.imps_vul` 25 above `game_points.imps_vul` 24, the
vulnerable-IMPs `invite` band (`invite - p.hi ..= game - 1 - p.lo`) is empty
opposite a partner whose likely range is under two points wide, so
`strength=invite` cannot be reached there: vulnerable at IMPs we bid game
rather than invite. Lowering the invite floor to 23 (game minus one) was
tested and not adopted (pack PR bridge-common-conventions#253, closed).
Targeted run: 2,100 selected Pavlicek deals reaching invitational
sequences, NS vulnerable at IMPs, paired `--rules-at` base against variant
on one binary; 145 boards changed. The actor's contract errors, p default,
-30 IMPs, halves +33 / -63 (differ); taken as doubled (p = 1) -257, halves
agree; DD IMPs -64; distance from par +14. By group: 1NT +5 (20 boards),
major raises +19 (73), 1x-1y-1NT -54 (52). The loss runs mostly through
`responder-rebids.bid`, whose `nt_rebid_*` counts read `invite_points`:
at 23 responder invites with 2NT on hands that bid game before, and opener
passes short of games that make.

### 3.19 Openings have a standard meaning; systems override it (Rick, 2026-12-09)

Decided for the Precision project (docs/precision-plan.md §5.1, Q4).
The pack holds one table of standard opening meanings, the common 2/1 /
SAYC base: 1♣ and 1♦ natural 3+, 1M 5+, 1NT natural, 2♣ strong
artificial, 2♦/2♥/2♠ weak, 2NT natural, 3- and 4-level preempts, 3NT
natural (Rick, 2026-12-09: Gambling 3NT is an override its convention
declares). A convention or system that the
card turns on declares an override of an opening's meaning (`opening 1C =
strong_club`; later Flannery 2♦, Multi, the Precision 2♦, Namyats).

An `after` pattern (`1x`, `1m`, `1C`) binds an opening only in its
standard meaning, so natural rules never read a strong 1♣ as clubs, on
either side of the table. A rule for the overriding meaning names it
(`after 1C:strong_club`); a rule that doesn't care writes `after any 1x`
(Rick's addition), e.g. a preemptive jump overcall over any one-level
opening. The engine supplies the mechanism only; the meanings live in the
pack, so the convention layer stays engine-independent.

Overrides are for a change of meaning, not of length: Precision's 1♦
(2+) stays the standard natural meaning with a different range. Openings
only for now; the mechanism is general and can reach responses later.
Existing opening conventions move from `when` gates to overrides
gradually. Chosen over gating each natural context with a card
condition, an engine rule keyed on the `artificial` flag, and sweeping the
natural patterns into named ones.

## 4. Checking ranges against GIB's bidding tree

**Decided (Rick, 2026-11-25):** use GIB's bidding tree to check our
readings for large differences. One request a second is fine. Archive
the answers, so the same position is never asked twice.

- **Source:** BBO's GIB robot,
  `https://gibrest.bridgebase.com/u_bm/u_bm.php?s=P-P-1S-P-*&t=g`
  (the service behind `https://netbridge.dk/gib.html?bid=P-P-1S-P-*`).
  For an auction so far it returns every call the next player can make,
  with its meaning, as XML. The meanings are cumulative: a call's
  line is all the caller has shown.
- **Tool:** `probes/tools/gib_tree.py`.
  - `show P-P-1S-P-2C-P`: one position, GIB's meaning beside ours for
    every call, and the calls GIB has where we have no rule.
  - `run --compare ALL.json --top N --tag NAME`: the positions our
    engine bid from, ranked by boards. It fetches the missing ones,
    then reports the differences grouped by our rule.
- **Archive:** `.rbb-cache/gib-tree/xml/<auction>.xml` in the main
  checkout, shared by worktrees, with `index.jsonl` recording when each
  was fetched and the tree version (`gv`). A rerun resumes; nothing is
  fetched twice.
- **Reading a difference:** "wide" means ours says less than GIB's (an
  open top, a lower floor, a looser length). That is where our model is
  missing knowledge. "Narrow" means ours says more. That is often fine:
  we infer from what partner did not bid, or our rule really is
  narrower. GIB plays its own 2/1 card (5-card majors in third seat, a
  forcing 3♠ after Drury), so judge each difference; don't copy GIB's
  ranges. Our readings use 21GF-GIB, our GIB approximation.

### 4.1 First run (2026-11-25)

The 2,000 positions our engine bid from most often on the 100,000 random
deals: 1,995 fetched in 34 minutes, no failures; 7,657 calls compared
(21GF-GIB). Weighted by boards, the differences where ours says less:

- **Points tops missing almost everywhere.** All four one-level openings
  (about 70,000 boards) read 12+ with no top, where GIB says 12-22 (3.4).
  Our passes are worse:
  - "No opening bid" allows up to 19 declarer points against GIB's 12-;
  - "No overcall" and "No further bid" have no top at all (GIB: 16-
    over a one-level opening, 20- after a response).

  Passes are the commonest limits (section 2), so captaincy needs these
  tops.
- **A passed hand's later calls forget the pass.**
  - P–P–1♦–P–1♥: ours 6-15, GIB 6-12;
  - P–P–1NT–P–2♣ (Stayman): ours 6-15, GIB 12-.
- **"Balanced" does not narrow the suit lengths.** After 1♣–1♠–1NT
  (12-14 balanced) we read clubs 3-13, hearts and diamonds 0-6; the
  1NT opening narrows no length at all. Balanced means no suit under two
  and none over five (six where the card allows 6-3-2-2). Without
  it, every count opposite a notrump bidder allows voids and singletons,
  so shortness and support-point tops are open. This is a cheap engine
  fix with a wide effect.

  **Built (2026-11-25):** the cause was `shape 5-4-2-2` (and the other
  patterns) narrowing nothing. Every notrump rule reads
  `balanced | shape 5-4-2-2`, and the hull of "2-5 each" with
  "anything" is anything. A positive `shape` pattern now narrows each
  suit to the hull of the length vectors it allows within the known
  ranges (`knowledge.rs`, `shape_hull`). After 1NT the opener reads
  2-5 in every suit; after 1♣–1♠–1NT, ♠2-3 ♥2-4 ♦2-4 ♣3-5.

  Measured on the 100,000 random deals: 164 auctions changed,
  +144 IMPs (+0.88 ± 0.42 a changed board, +0.001 a board overall).
  Almost all of the change is responder bidding game in a now-known
  eight-card major fit after opener's 1NT rebid. The GIB comparison's
  "length floor wide" fell from 109,476 to 97,639 call-boards.

  One pack test now fails for that reason, `base/fit.test:19`
  (KQ84 AJ9873 A2 4 after 1♣–1♥–1NT: expected 2♠, now 4♥, game in the
  known heart fit). The measurement favours the new call. **Rick
  (2026-11-25):** with slam in view, look for a 4-4 spade fit before
  settling in hearts, since a 4-4 fit allows ruffs in either hand and
  can add a trick. After the 1NT rebid, slam doesn't look likely, so the
  jump to 4♥ is probably best. The test changes to 4♥ with the engine
  release, with that reason. The 2♠ search belongs to slam-going hands.
- **Shape lost in either-or meanings.** Our takeout double ("the unbid
  suits and 12+, or any strong hand") narrows no length, because a range
  cannot hold the "or". GIB's double shows 3-5 in each unbid suit and 2-
  in theirs.
- **Smaller:**
  - weak twos allow side voids (GIB: one or more in each side suit);
  - one-level overcalls state total points but leave the HCP floor at 0;
  - 1♦–1♥–1♠ reads up to 21, GIB up to 18.

The report and its JSON are in `.rbb-cache/gib-tree/report-random100k.*`.

### 4.2 The early rounds as a base (Rick, 2026-11-25)

Find the most common auction positions (1,000, maybe 5,000), measure
what share of all calls they cover by call number, and check how deep
they reach. Then compare GIB's ranges with ours there, and get those
early rounds solid. Probing GIB over time to grow the archive is fine.

GIB plays many treatments we don't, some of them uncommon. The
comparison keeps only calls with basically the same meaning, at
positions whose whole path agrees. The rest go to a GIB-treatments
queue, ranked by frequency, from which rules may be added later to see
how well we track GIB. Built as `gib_tree.py coverage` and
`gib_tree.py agreed`.

**First run (2026-11-25):**
- **Input:** the 100,000 random deals bid by the freak-pattern engine on
  the pack's main rules: 971,231 calls at 82,790 positions.
- **Coverage:** the share of calls made from a top-N position.

  | N | all | uncontested | contested | whole auctions inside |
  |---|---|---|---|---|
  | 1,000 | 58% | 73% | 18% | 14% |
  | 5,000 | 75% | 87% | 41% | 41% |
  | 20,000 | 89% | 95% | 74% | 74% |

  The first two calls are covered from N = 500. By call number, the top
  5,000 cover 99%+ of the 3rd call, 96% of the 4th, 88% of the 5th, 76% of
  the 6th and 64% of the 7th. Contested positions are where coverage thins:
  74% of contested 5th calls, 52% of contested 6th calls.
- **Fetched:** the top 5,000 positions are archived (0 failures).
- **Agreed paths:** 99% of the call-boards at those positions lie on
  agreed paths (100% through the 4th call, 96-99% to the 15th). That
  share is a little generous: passes always agree, and natural calls
  agree when the meaning differs only in points (Drury 2♠: GIB 12-13,
  ours 13-14). So the range differences there mean what they say.
- **Biggest range differences on agreed calls, in call-boards:**
  1. passes without a points top ("no overcall", "no further bid"),
     about 90k;
  2. one-level openings with no points top, about 70k (this engine has
     no opening tops; the `points-tops` pack branch adds them);
  3. one-level overcalls with an HCP floor of 4 against GIB's 8, 10.5k;
  4. the takeout double showing no lengths, 8.7k;
  5. third-seat light majors (4+ from 10 HCP against GIB's 5+ from 12),
     5.4k;
  6. weak twos allowing side voids, 5.3k;
  7. floors after interference (negative double 2 against 5, redouble 6
     against 10), 3.4k;
  8. the forcing 1NT reading up to 15 against 12, 2.4k;
  9. notrump shapes: 1N–3N, 1♦–1N, opener's 1NT rebids.
- **The GIB treatments queue, at the top:**
  - 1N–2N, minor transfer against our invitation (959 call-boards,
    2,745 below it);
  - P–P–P–1♣–1N, natural against our Unusual 1NT;
  - 1♣–1♦–1♥–1♠, fourth suit forcing against our natural;
  - 1N–2♠, Minor Stayman against our transfer;
  - the superaccept after a transfer;
  - the Impossible 2♠;
  - responsive doubles and takeout doubles of their game against our
    penalty doubles.

The reports are in `.rbb-cache/gib-tree/` (main checkout):
`coverage-random100k.json` and `agreed-random100k-top5000.md` / `.json`.

### 4.3 How the lower levels are fixed (Rick, 2026-11-25)

- **Order:** settle the lower levels first, then rebalance the higher
  bidding once. Nothing merges to a release until both are done: the
  engine work stays on `freak-patterns` (PR #103 held), the pack work on
  `bottom-review`.
- **Judged by GIB, not IMPs:** a lower-level change can't be judged on
  IMPs before the higher levels are tuned to it. Checking IMPs is fine,
  but expect them to be bad. The work is the GIB comparison: find the
  limits we missed entirely and the ranges very different from GIB's,
  and fix them whatever the IMP cost. The higher-level tuning should
  recover that cost and more.
- **Drury:** adopt GIB's continuation after opener's 3M rebid (the
  slam try): 4M 10-12 total, 3NT 3-4 trumps and 9-11 HCP, cue bids an
  ace and 11-12, 4NT Blackwood with 12. Two-way Reverse Drury (2♣ exactly
  three trumps, 2♦ four or more) is already a treatment
  (`drury:two_d`), useful when a third-seat opener may hold four.
- **More GIB positions** may be fetched slowly by an agent if more
  coverage is wanted.
- **GIB's version:** the `gibrest` tree is an older GIB; BBO's robots
  run a newer one. Our browser extension can capture robot auctions
  played by the new version, which will matter later, e.g. to capture
  Precision auctions, now available online.

### 4.4 The bottom review (2026-11-25/26)

Two passes over the lower levels on pack branch `bottom-review`, measured
by `gib_tree.py agreed` at the top 5,000 and then 20,000 positions of 100k
random deals. The report, with the before and after tables, is
[reviews/2026-11-bottom-review.md](reviews/2026-11-bottom-review.md).

**Decisions (Rick, 2026-11-26):**

- Drury opener's 4♠ floor (GIB 14, ours 15) and opener's 4♥ over the
  cue-bid raise after 1♥–1♠–2♠ (GIB 15-17, ours 14+) are settled by par
  tests, not by GIB. Both are on the work queue.
- **Help-suit game tries:** when opener needs help in more than one suit,
  try the lowest-ranking one. If partner has no help there, they can show
  help in a higher suit by bidding it, as long as it is below three of the
  trump suit.
- Branches may be pushed, but nothing reaches `main` until the higher
  levels are rebalanced.

## 5. Controls

**Decided (Rick, 2026-11-24):**
- Track controls per seat, for both sides, the defenders included:
  - from first- and second-round control bids;
  - from shortness shown by splinters, Jacoby 2NT shortness answers
    and the like;
  - from keycard answers.
- Track what each call promises and what it denies. A defender can see
  which suit is unprotected and lead it.
- When neither partner controls a suit, slam is off.
- Show controls when there is room; high in the auction not all can be
  shown.
- Control bids above game normally show first-round control.
- Three styles, a card setting:
  - first-round only;
  - first or second round (the common modern style);
  - traditional: a suit's first control bid shows first-round control,
    a second one in the same suit shows second-round.
- Control-bid on slam *interest*, especially while partner's strength is
  unknown. After Jacoby 2NT and opener's shortness answer, responder may
  cue in case opener has 21.
- Not every slam needs control bids. Slam-likely hands with an
  uncontrolled side suit are rare: Rick's dealer scripts found few, and
  17% of the failing slams in 3.1 had one. Cueing is good practice,
  not a gate.

**Serious and Non-serious 3NT (decided, 2026-11-24):**
- Serious 3NT: 3NT shows serious slam interest; bypassing it to cue
  shows mild interest.
- Non-serious 3NT, which Rick plays, reverses this: 3NT shows mild
  interest, and bypassing it to cue is serious.
- Either way, control bids below 3NT are free and promise no extras.
- Rusty must play both, and neither. The pack has
  `serious_3nt/convention.toml` (proposed) with no rules yet.

**Splinters (decided, 2026-11-24):**
- The singleton treatment is a setting with three options:
  - any singleton, the ace included (common);
  - no singleton ace;
  - no singleton ace or king.
- Nobody bars a singleton queen or jack. The pack's `spl_short` (no A,
  K, Q or J) is wrong on every option.
- A later control bid in the splinter suit shows a void.

**Priority (Rick, 2026-11-25):** control bids matter, but they are a
small part of the slam loss. Valuation and captaincy come first.

**What exists:** `cued(x)` and `denied(x)` bitmasks from
`sets ladder=control` (position.rs), and `control-bids.bid` (majors only,
entered with slam values and an uncontrolled side suit). Tracked since
then: `partner.keycards`, `partner.controls` and `partner.losers` (eval.rs
`keycards`, `controls`, `losers`). Still not tracked: `partner.quick_tricks`.
`slam_try` and `grand_try` are placeholders (combined HCP 31 and 35).

## 6. Evidence and yardsticks

- **Random deals, scored against par**, are the verdict for valuation
  and slam changes. Use the 100,000-deal BBA 21GF set
  (`.rbb-cache/random/pbs`) and the 1,000 Pavlicek deals bid by WBridge5.
  Count slams bid that make and that fail, by par band.
- **WBridge5** (memory: WBridge5 probes): its behaviour can be probed,
  not its internals. It cues whenever it holds a control below 4NT and
  bids 4NT only without one.
- **Brill:**
  - its slam set (199 deals) is biased toward deals where slam makes,
    so it flatters any change that bids more slams;
  - the example hands in its bid files (`Board: N, Hand: ...
    [MS=...]`) reference 29,710 boards, none of them in our dailies;
  - its slam primitives (combined ranges per strain, keycard state,
    loser cover, trick estimation) are a list of ideas, not a
    specification.
- **GIB's tree** (section 4) is for ranges, not judgment.

### 6.1 Trip points: when game, slam or grand is worth bidding

The chance a higher contract must have, against stopping in the lower one,
for bidding it to break even. A sim verdict, a triage verdict or a
threshold study compares its P(makes) with these, for the event's scoring
and vulnerability, under plain and biased double dummy (Rick, 2026-12-08:
judge the decision by the sim, not by the one real layout).

**IMPs.** Break-even = loss / (gain + loss), in IMPs on the WBF scale. The
higher contract makes or fails by one trick; the lower one makes with the
same tricks (so it scores an overtrick when the higher one makes).
`probes/tools/trip_points.py --markdown` prints this table:

| Decision | Contracts | NV | NV, doubled | Vul | Vul, doubled |
|---|---|---|---|---|---|
| Game | 4S over 3S | +6/-5: 45.5% | +6/-6: 50.0% | +10/-6: 37.5% | +10/-8: 44.4% |
| Game | 3NT over 2NT | +6/-5: 45.5% | +6/-6: 50.0% | +10/-6: 37.5% | +10/-8: 44.4% |
| Game | 5C over 4C | +6/-5: 45.5% | +6/-6: 50.0% | +10/-6: 37.5% | +10/-8: 44.4% |
| Small slam | 6S over 4S | +11/-11: 50.0% | +11/-11: 50.0% | +13/-13: 50.0% | +13/-13: 50.0% |
| Small slam | 6NT over 3NT | +11/-11: 50.0% | +11/-11: 50.0% | +13/-13: 50.0% | +13/-13: 50.0% |
| Small slam | 6C over 5C | +11/-10: 47.6% | +11/-11: 50.0% | +13/-12: 48.0% | +13/-13: 50.0% |
| Grand | 7S over 6S | +11/-14: 56.0% | +11/-14: 56.0% | +13/-17: 56.7% | +13/-17: 56.7% |
| Grand | 7NT over 6NT | +11/-14: 56.0% | +11/-14: 56.0% | +13/-17: 56.7% | +13/-17: 56.7% |

- Game: about **45%** not vulnerable, **37.5%** vulnerable (the basis of
  game at 24 vulnerable at IMPs, section 3.18).
- Small slam: **50%**, whatever the vulnerability. Grand over small slam:
  about **56-57%**.
- A double of the failing game raises its trip point: 50% not vulnerable,
  44% vulnerable. Slams and grands are hardly moved. Whether they double
  comes from the doubling model's p (docs/TOOLS.md 2.2).
- Down two, or a lower contract that makes exactly, shifts these by a few
  points either way.

**Matchpoints and board-a-match.** Only winning the comparison counts, not
by how much, so a choice against the tables in the other contract breaks
even at **50%** at every level, vulnerable or not. Board-a-match is
matchpoints against one other table. At matchpoints the field moves it:
- a slam the field mostly stays out of breaks even at 50%;
- a slam the field mostly bids costs little to bid too (staying out loses
  to all of them);
- a grand needs well over 50% when the field is mostly in game, since
  failing scores below the game bidders as well as the small slams;
- strain and overtricks count too: a notrump game can beat a safer suit
  game.

## 7. Open questions for Rick

1. Captaincy details (section 2): passed hand after a maximum-showing
   call; opener's new suit; the hand-over after an ask.
2. Catch-all game bids (3.2): give each a top in its module, or have
   the engine read any game bid without a stated top on its floor?
3. Which control style is the default for 21GF-DEFAULT, and does the
   splinter default stay "any singleton"?

## 8. Work queue

Lower-level items found by the GIB comparison and the bottom review, so
they are not forgotten. Highest first; "par" means settle by par tests.

1. Fourth seat after their 1x–P–1NT: no overcall or double rule existed.
   Done 2026-11-26 (merged into `bottom-review`): two-level overcalls (six
   cards, or five with 16-18), weak jumps, takeout double with shortness,
   Michaels 12-17, advances. Kept tighter than GIB and the books: the
   light versions lost 407 IMPs on the acting side's contract errors in
   100k random deals; the tight ones gain 27. Still open: the opening
   side's answers to these calls.
2. Balancing in the pass-out seat over their fit, and the borrowed king
   in balancing ranges and advances (3.8). Done 2026-11-26 (merged): over
   (1x) P (2x) P P and (1x) P (1y) P (2y) P P, double and three-level
   suits need shortness in their suit, 2NT two places, advances three
   points up; +1,170 IMPs on the balancing side's contract errors in 100k
   random deals. Still open: other stops (1x P 1N P 2x, three-level),
   vulnerability, fit jumps after a balancing overcall, the balancing
   suit's 8-15 range.
3. `general.style=gib`: third-seat four-card majors, weak twos with a
   four-card side suit (3.9). Help-suit try choice (4.4). Done 2026-11-26
   (merged): the style's item list is the pack's `settings/styles.md`.
   GIB's power-double suit is 18+, like ours.
4. Range probe across BBA, Brill, WBridge5 and GIB, starting with
   responder's 1NT after 1x–P (3.3). First round done 2026-11-26
   (`probes/range-probe/REPORT.md` on branch `range-probe`): three of our
   choices sit below every robot's floor (invitational jump shift from 7
   HCP, 3NT response from 11, game-forcing 2♣ with three trumps on 10-11),
   all from length counted into points.
5. Par: Drury opener's 4♠ from 14 or 15.
6. Par: opener's 4♥ over the cue-bid raise after 1♥–1♠–2♠, 15-17 or 14+.
7. Par: the long-hand thresholds moved to GIB's numbers in 71ad51d.
8. Responder's actions over interference after our weak two (game raise,
   2NT ask): today the competitive raise has no top.
9. Engine: a role-aware `tp` for auctions where either hand may hold the
   long trumps (3.3). To do, not started.
10. Reopening double's notrump rebid range (19-21 for now).
11. Scoring-dependent licence, e.g. 1♦–1♥–1♠–1NT, correct to 2♦ at IMPs
    (3.6).
12. Done 2026-11-27 (merged): the doubler in the pass-out seat after
    their new suit, (1x) X (1y/2y/3y) P (P) (Brill 2026-11-26 MP-strongest
    board 1); `vs_to_double.jump_shift=weak` now read (off on every stock
    card). The GIB comparison could not see this position: our own
    responders never pass out a jump after a double.
13. Engine: an opponent's announced natural meaning that leaves out the
    rule's main promise should replace the rule's reading, not narrow it
    (`engine/heard.rs`): Brill's weak 2♥ over a double is still read with
    the fit-showing jump's four clubs.
14. From the Brill problem boards (docs/reviews/2026-11-27-brill-gaps.md,
    400 boards flagged "bidding", 102 lower-level gaps, none fixed by
    `bottom-review`): (a) second calls in competition, one pass: opener
    after partner's negative double when they bid on, the overcaller's
    second call, the doubler's rebid after their raise or a jump advance,
    the overcaller after partner bid and they competed, opener after their
    takeout double and advance (29 boards); (b) the GIB comparison's blind
    spot: take positions from the Brill field PBNs and other robots, or
    self-play against EW on `general.style=gib` (44 of 102 gaps never
    arise in our self-play); (c) advancer's raises of an overcall, direct
    two-level overcalls and the takeout double's minor length, raising
    partner's weak two; (d) values doubles and game over preempts; (e)
    responder passing below game with game values after a free bid; (f)
    opener after their balancing call, 1NT rebids that hide a major;
    (g) Brill partner's conventions we misread (mixed raise, super-accept
    with a doubleton, help-suit try after their double, takeout double of
    1S-P-3S read as penalty). The seat service plays the `Brill` card, not
    21GF-GIB.
    Done 2026-11-28 on `bottom-review` (db07ca7): (a) second calls in
    competition, opener side (+532 IMPs on the opener's contract errors,
    100,000 random deals; 8 of 12 boards) and defending side (+274; 16 of
    17); the 1M-1NT-2NT force and the forced-game fallback (+41; 4 of the
    9 round-3 "no rule" passes). Remaining: (b)-(g); the call grid
    (docs/reviews/2026-11-27-call-grid.md on rbb branch `undefined-calls`:
    235 "basic" holes, defined by GIB and a named Brill rule set) is the
    next fill-in queue.
15. Higher levels, after all of the above: opener's passes after game,
    GIB's Drury continuation after 3M (4.3), slam thresholds, quantitative
    4NT, `serious-3nt.test`.
16. Done 2026-11-28/30 on `bottom-review` (100k random deals; the verdict
    is the acting side's errors).
    - **The competitive round:**
      - comp-sellout: the overcaller after the advancer's raise, and
        (2x) P (3x). +738.
      - nmf-nt: the NMF fix; a natural-NT opener with a range of 3 points
        or less never asks for keycards (the `nt_opener_limited` term:
        4NT, Minorwood and Kickback, 2♣-2♦-2NT/3NT included); Stayman and
        Jacoby follow-ups; opener's 4m choice is not Minorwood; NMF after a
        minor rebid as the card treatment
        `new_minor_forcing:after_minor_rebid`. +447.
      - comp-lebensohl: over their majors two-suiter. +14.
      - comp-grid: interference over our weak two and our 2♣; the
        pass-out seat; responder after their X or overcall; vs their
        strong 2♣; natural 4M/5m over their four-level jump.
      - Together +1,134 (halves agree), distance from par +1,308.
      - Later: the takeout double of 1m with both majors (−41, kept);
        free bids at 9-11 after their X (+28); the Brill card's splinter
        over their double of our major; no keycard after a 2♣ opening
        (−79, kept by the common-floors ruling).
    - **Hedges (Rick, 2026-11-29):** two weighted hedges,
      `hedge_weight = unfavourable + imps`. The 3M competitive rule
      fires when the weight is below 2. IMP slice unchanged; MP −227
      (halves disagree).
    - **Doubles** (judged on doubling errors):
      - GIB's floors for the three missing doubles, and a freak
        two-suiter bids on rather than doubling (Rick): +183.
      - The four-level doubles are DSI. Partner leaves them in with a
        likely source of tricks (`dsi_defence(y)`: 3 quick tricks or trump
        strength) and pulls with unexpected length in partner's suit
        (Rick, 2026-11-30); Texas DSI; the sacrifice double needs a trump
        honour and 2 quick tricks ("lack of sure tricks, and lack of good
        trumps"). −52 doubling, +48 contract.
      - The expert doubling queue: +2,155 IMPs doubling (halves +932 /
        +1,223), contract −41 / +104. It includes:
        - the rescue after (1x) P (1y) X (XX): +1,017;
        - doubling a fit only in the majors: +252;
        - four trumps for a one-level double: +110;
        - the double of their overcall of our preempt: +74;
        - the slam double on two sure tricks: +186;
        - their game: +217;
        - their three-level part score: +186;
        - the pushed game: +66.
      - Card field `competitive.penalty_double_style` (`expert`
        default, `strict`; expert doubles are off on the Brill system).
    - **Open for Rick:** the extra-trump pull (kept as the default);
      the 1-2 level sacrifice double (unbuilt, about even); the runout
      double after 1NT X (kept); the sure-tricks slam double as the
      default, with Lightner as a card setting later.
17. Before the rebalance (Rick, 2026-12-02):
    - (a) the call grid's basic holes: 57 of 235 still open on
      541067b (41 competitive, 16 uncontested);
    - (b) item 13;
    - (c) the Brill card's own conventions and 14(g);
    - (d) the par tests 5-7;
    - (e) 14(e) and 14(f);
    - (f) the early differences in the Rusty vs BEN match, if the BEN
      checkpoint shows that early calls still cost most.

    Then the rebalance, in this order:
    1. placement (strain and declarer);
    2. game thresholds, with a role-aware `tp` (item 9);
    3. competitive judgment, with the opponents' doubling skill `p` in
       the valuation (one setting: expert-imp/mp/bam, brill, the robot
       mean, natural; per opponent later, from the player names the seat
       service logs);
    4. slam entry (item 15);
    5. a doubling re-check.

    Each step is judged on 100k random deals by `errors_diff.py`, with
    the BEN match as the outside check.

    **Done 2026-12-02** (pack `bottom-review` 2078ae6, rbb `freak-patterns`
    756acb2).
    - **(a)** 37 of the 41 competitive holes (+100) and 13 of the 16
      uncontested (+249).
    - **(b)** a heard meaning that contradicts our reading, omits its main
      promise or moves a range by 2+ replaces it (docs/CONTRACT.md). It
      changes no calls yet: the rules key on the auction, not on their
      ranges.
    - **(c)** the Brill card's conventions: 1M-1NT-2NT 17-18, impossible
      2♠, named super-accepts, Jacoby splinters, Texas over 3NT, the
      minor-transfer splinters, the takeout double of their limit raise.
      +11 on the Brill system over the rest.
    - **(d)** all three par tests keep the current values.
    - **(e)** +601.
    - **(f)** the jump-shift rebids and the cue raise (+2,143), and the
      1NT-2NT bottom point (+366).
    - **All but (c) together:** +3,542 on the actor's contract errors
      (halves +1,918 / +1,624), distance from par +2,760.

    For the higher levels:
    - responder's slam bidding opposite a named super-accept (−79);
    - responder's 3NT stops after a jump shift with slam values;
    - 1♥-4♠ preemptive (−22).

    For Rick:
    - **style:** light openings, light overcalls, 1NT with a five-card
      major or a six-card minor;
    - **BEN's choices:** 1♣-1♦ with a four-card major, Soloway on 21GF-GIB,
      the three-card limit raise through 1NT;
    - **Brill:** Brill's 9-HCP responder floor over its 2NT; Brill's 1NT
      (2♣) 2NT club transfer, which isn't built.

18. Rebalance step 1, placement (2026-12-02, pack branch `rebal-placement`,
    07028bb, not merged): the six-card major before notrump (3.12). On
    100,000 random deals against pack 2078ae6, the acting side's contract
    errors +439 IMPs (halves +229 / +210), distance from par +483, 480
    boards changed; `.test` all pass but the five known serious-3nt
    cases. Analysis of the BEN strain boards by strain pair (ours / BEN):
    NT/M 511 boards -1,120; m/M 278, -1,167; m/NT 289, -562; NT/m 429,
    -515. The m/M and m/NT groups start mostly at the opening or at an
    overcall decision (light openings and overcalls: style, step 3), not
    at placement. Not done yet, next candidates in this step: 1NT-3NT
    with 4-3-3-3 and a four-card major (31 of the random set's 1NT-3NT
    wrong-strain boards; BBA uses Stayman), and "who declares"
    (right-siding), which needs its own pass over the BEN boards.

19. Rebalance step 1, part 2 (2026-12-02, pack branch `rebal-declarer`,
    9bf5ba4, notes only): who declares and 1NT-3NT with 4-3-3-3.
    Right-siding is not a leak (3.13): the "declaring side" kind against
    BEN is competition. 1NT-3NT with 4-3-3-3 and a four-card major
    through Stayman, on 100k random deals against 07028bb: game values
    only -34 IMPs in the acting side's contract errors (halves -29 /
    -5), every strength -189 (halves -196 / +7); 3NT stays (Rick
    2026-09-21, confirmed 2026-12-02; stayman.notes.md). The BEN check of part 1 (pack
    07028bb) was +0.006 a board against ck2; NT where BEN played a major
    went from 510 boards, -1,089, to 478, -979. The rest is diffuse:
    half the boards part after call 4, and no first-difference group
    exceeds -23 IMPs. Step 1 ends here; step 2 (game thresholds) next.
20. Rebalance step 2, game thresholds (2026-12-02, pack branch
    `rebal-games`, 6fb5082): opener's ladder after a major raise one
    point lower (3.14), +791 IMPs in the acting side's contract errors on
    100k random deals. Open: the long hand's shortness (3.14), notrump
    invitations on 23 (diffuse), the BEN check of the branch.
21. Rebalance step 3, competitive judgment (2026-12-02/03, pack branch
    `rebal-compete`, 79194a3 plus tests and notes): +1,935 IMPs in the
    acting side's contract errors on 100k random deals (halves +933 /
    +1,002), doubling -191, par +5 (3.15). Open: the doubling column's
    missed penalty doubles after we sell out (step 5); light openings
    and overcalls (style table in 3.15, Rick's call); the BEN check.
22. Rebalance step 4, slam entry (2026-12-03, pack branch `rebal-slam`,
    9f0a853 plus notes): +1,897 IMPs in the acting side's contract
    errors on 100k random deals (halves +970 / +927), par +1,820 (3.16).
    The serious-3nt test failures are resolved by DD (0 failures).
    Open: notrump slam invitations at 31-32, the 2C opener after 2D,
    the BEN check.
23. Rebalance step 5, the doubling re-check (2026-12-03, pack branch
    `rebal-double`, d8c7b76 plus tests and notes): +889 IMPs in the
    acting side's doubling errors on 100k random deals (halves +388 /
    +501), contract +4, par -1,213 (3.17). The four defaults re-measured
    and kept. Open: the BEN check; the uncontested-game double in front
    of declarer (-36 over 8 boards), not restricted because the rule
    cannot tell declarer from dummy.

## Sources

- Rick's rulings, 2026-11-24 and 2026-11-25 (this session's
  conversation; memory files `controls-and-serious-3nt` and
  `captaincy-and-gib-tree`), and 2026-09-30 (JUDGMENT-LAYER.md).
- Measurements: the compare runs of 2026-11-24/25 (pack branches
  `slam-no-losers-gate`, `slam-gate-w4`, `slam-gate-w4or`,
  `slam-limited-floor`..`floor4`, local only), on the deal sets in
  section 6.
- GIB: BBO's published bidding tree via `gib_tree.py`, archived.
- Bridge practice: captaincy, control bids and Serious 3NT are
  standard practice, not yet cited to a book.
- Trip points (6.1): computed from the laws' duplicate scoring table and
  the WBF IMP scale (`probes/tools/trip_points.py`); the matchpoint
  reasoning is standard practice, not yet cited to a book.
