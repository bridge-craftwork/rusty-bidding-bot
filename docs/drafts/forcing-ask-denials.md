# Forcing asks and inherited denials (design draft)

Status: design and diagnosis, nothing implemented. 2026-12-13.
Rules: pack `origin/bottom-review` (a06e3f2). Engine: 0.25.0
(`bcc-worktrees/rel025`, whose `crates/engine/src` is identical to
`origin/main` 11dbb8b). Card `21GF-DEFAULT` throughout. File:line
references are to `origin/main`.

**Rick's ruling (2026-12-13):** artificial forcing asks (NMF, FSF, checkback,
F1/GF relays) must not inherit "would have bid X with 15+" denials from the
natural rules around them.

**Summary.**
- The engine's negative inference does what it is meant to do: every
  denial in the examples is true of how Rusty bids today. In each case
  `rbb call` with the same hand makes the natural call the denial names.
- The symptoms come from three natural rules whose `shows` covers more
  hands than the call should take:
  - the strong jump shift takes every 5-card suit with 15+;
  - 3NT over 1m-1M-1M' needs no stopper in the fourth suit;
  - the 4M raise over 1x-1y-1M has no slam top.
- Fixing those three rules fixes the bidding and the reading together. A
  scratch edit of the three rules was enough to make NMF read "5+ hearts"
  with no top, and FSF "13+, game forcing" with no shape (§3.4).
- The ♠4-8 example is not a denial. It is a narrowing gap (§3.2).
- The engine change the ruling asks for is still worth making, as a
  backstop:
  - **criterion:** a call whose rule is `artificial`, `sets forcing`
    (round or game), and leaves the caller's strength top open does not
    take denials that are **top slices**: rules that need more strength
    than the call and no less top;
  - shape denials and band denials stay.

  On its own, this changes none of the cited examples. The 15+ tops come
  from the earlier one-level response, not from the ask (§3.1). §4 says
  why the engine should not reach back to that call.

## 1. How the denials are made today

Reading a call is `Engine::advance_from` (`crates/engine/src/engine.rs:1179`):

1. **The rules that read the call** (`engine.rs:1192-1212`): candidates for
   this call whose public `when` can hold (`eval::publicly_impossible`,
   `eval.rs:2789`). Only the highest priority among them is kept.
2. **Meaning** (`engine.rs:1260-1302`): the union of those rules' `shows`,
   resolved (`Ctx::resolve`, `eval.rs:2522`), added with
   `SeatKnowledge::add_meaning` (`knowledge.rs:645`).
3. **Explicit `denies`** (`engine.rs:1330-1343`).
4. **Negative inference** (`engine.rs:1344-1385`): for every candidate at
   this position with a different call that `outranks` the chosen rule
   (`Cand::outranks`, `engine.rs:40`: strictly greater (priority,
   descriptiveness)):
   - the candidate's `shows` and `when` are resolved for a denial
     (`Ctx::resolve_denied`, `eval.rs:2539`: a term that cannot be judged
     becomes false, so the denial is never more than is known);
   - `!(that)` is added to the caller's knowledge (`k.add`,
     `knowledge.rs:624`); honours go through `add_honours`.
   - Nothing about the call being read is consulted: no artificial flag,
     no force, no strength comparison. Only the ranking matters
     (LANGUAGE.md §8, CONTRACT.md "Reading a call", JUDGMENT-LAYER.md §4
     "Negative inference").
5. Each constraint re-narrows the ranges (`SeatKnowledge::added`,
   `knowledge.rs:724`): the new one, then every earlier one once more on
   the new bounds. A denial added at one call can therefore cut ranges at
   a later call, once that call fixes the shape the denial was
   conditioned on. That is how a 1♥ response's denial becomes NMF's top.
6. The announcement and explain-auction's `*` show whatever changed at
   this step. A top produced by an earlier denial plus this call's shape
   is printed as if this call had shown it ("6-14 HCP").

## 2. The evidence

`explain-auction --json`, step by step for South. These are the constraints
each call added (`knowledge.shown`, new entries only).

**1♣ P 1♥ P 1NT P 2♦ (NMF)** reads "6-14 HCP, 5+ hearts":

| call | added | from |
|---|---|---|
| 1♥ (`responses.bid:109`, F1) | `!(D>=5, hcp>=15)`, `!(H>=5, hcp>=15)`, `!(S>=5, hcp>=15)` | the strong jump shifts 2♦/2♥/2♠ (`responses.bid:148/203/205`, `shows X>=5, hcp>=15`), which outrank 1♥ |
| 2♦ NMF (`new-minor-forcing.bid:34`) | `H>=5, points>=11` | NMF's own `shows` (both-majors branch gone: `w1n_sp` is false) |
| | `!(balanced, points>=20)` | Gerber 4♣ (`gerber.bid:149`), which outranks NMF |
| | `!(H>=6 game in the fit, no slam room)` | the 4♥ fit game (`fit.bid:99`), a band |

The top comes from row 1 (`!(H>=5, hcp>=15)`), once row 2 fixes H>=5.
NMF's own denials (Gerber, the 4♥ game) do not cap the HCP range. With
`--set bidding_conventions/strong_jump_shifts:two_level=false`, the same
auction reads "5+ hearts" with no top.

**1♦ P 1♥ P 1♠ P 2♣ (FSF, `fourth-suit-forcing.bid:39`)** reads "7-14 HCP,
unbalanced, 0-3 spades, 6+ hearts". FSF (prio 0, descr 0.650) is outranked
by every natural rebid. `bid rules -a "1D P 1H P 1S P"` lists them:

| outranking rule | as read | denial's effect on FSF (13+) |
|---|---|---|
| 3NT "Game: 13+" `responder-rebids.bid:187` | `points>=13, S<=3`; no stopper | `!(13+, S<=3, H<=5)`: with ≤3 spades, 6+ hearts |
| 4♠ "Game raise" `responder-rebids.bid:195` | `S>=4, points>=13`; no top | `!(S>=4, 13+)`: 0-3 spades |
| 6NT/7NT `slam-entry.bid:400/404`, `over-3nt.bid:130` | `points>=21`… | a top slice (`!(points+12>=33, !shortest<=1)`) |
| 3♥, 2♥, 3♠, 2♠, 2NT, 1NT | bands below 13 | none (FSF is 13+) |

"Unbalanced" follows from 6+ hearts. "7-14" is the 1♥ response's
strong-jump-shift denial again, now with H>=6. With the jump shifts off,
FSF reads "7+ HCP, unbalanced, 0-3 spades, 6+ hearts".

**Our own bidding agrees with every one of those readings** (`rbb call`,
same rules):

| hand | auction | Rusty bids |
|---|---|---|
| A2.KQ943.AQ2.J32, 16 balanced, weak suit | 1♣ P | 2♥ strong jump shift |
| 32.AKJ65.KQ3.Q32 | 1♣ P | 2♥ strong jump shift |
| K32.AQJ43.K32.32, no club stopper | 1♦ P 1♥ P 1♠ P | 3NT |
| A2.KQ943.AQ2.432, no club stopper | 1♦ P 1♥ P 1♠ P | 3NT |
| KQ54.AK43.A2.K32, 4 spades, 19 | 1♦ P 1♥ P 1♠ P | 4♠ |
| Q2.AKJ652.K3.432 | 1♦ P 1♥ P 1♠ P | 2♣ FSF, the only kind of hand that bids it |

So the readings are sound: they never exclude a hand Rusty would bid that
way. The *bidding* is what departs from the conventions:
- The strong jump shift's own definition (`strong_jump_shifts/convention.toml`)
  is "a strong hand with a good suit or a fit". The rule takes any 5-card
  suit with `t_strong_jump_shift_hcp_min` (15).
- 3NT in this position promises a stopper in the fourth suit.
- A direct 4♠ raise is not the hand with slam interest. The fit-game rule
  `fit.bid:96/101` already has a `!fit_slam_room` top, but the
  responder-rebid raise lacks one.

## 3. Each example

### 3.1 NMF after 1♣-1♥-1NT: "6-14"

Root cause: the denial `!(H>=5, hcp>=15)` from the strong jump shift
(`responses.bid:203`), made when **1♥** was read (`engine.rs:1344`, at call
3). It is inherited only through the knowledge (step 5 of §1).

Exempting NMF from negative inference does nothing to it. Dropping NMF's
own denials removes only `!(balanced, points>=20)` and the 4♥ band, and
neither is what caps the range.

The fix: the strong jump shift `shows` follows its definition (a good
suit, or a fit for opener). The 1♥ denial then carries the suit-quality or
fit terms, so it no longer caps every 5-card holding.

### 3.2 NMF after 1♣-1♠-1NT: "♠4-8"

This is not a denial.
- NMF's `shows` for M=S is `S>=5 | (H>=4, …)` (`new-minor-forcing.bid:34`).
  The hull of that disjunction keeps S>=4.
- The 1♠ response already said `S>H | S>=5` (four spades only without four
  hearts). So the H>=4 branch forces S>=5.
- But `SeatKnowledge::added` (`knowledge.rs:724`) re-narrows the earlier
  constraints on the **hull** of the new one, not branch by branch. So
  ♠4 survives.

The fix belongs to the knowledge layer, separately: narrow each branch of
a disjunctive constraint by the earlier constraints before taking the
hull. That is one more `narrow` pass per branch, and only for disjunctions.
It needs a soundness test in the family of
`narrowing_never_excludes_a_hand_that_fits` (`eval.rs`). It is out of scope
here, and listed as item K in §6.

### 3.3 FSF 1♦-1♥-1♠-2♣: "7-14, unbalanced, 0-3 spades, 6+ hearts"

There are three roots. Two are FSF's own negative inference; one is
inherited:
- **6+ hearts / unbalanced:** 3NT without a stopper outranks FSF
  (`responder-rebids.bid:187`). Fix: `stop(w)` for the fourth suit. In a
  denial `stop()` cannot be judged and counts as false (CONTRACT.md), so
  FSF then denies nothing on the 3NT account.
- **0-3 spades:** the 4M raise has no top (`responder-rebids.bid:195`).
  Fix: `when !fit_slam_room(M)`, as `fit.bid` has. FSF then denies only
  the game-only 4-card raise, and FSF with four spades means slam
  interest.
- **7-14:** inherited from 1♥ (§3.1).

### 3.4 Verified by a scratch edit (not committed)

The edits, in a scratch pack worktree at `origin/bottom-review`, since
removed:
- 3NT `shows … , stop(C)` (C only, enough for this auction);
- 4M `when !fit_slam_room(M)`;
- 2♥ jump shift `shows H>=6, …` (a stand-in for "good suit").

Results:

| | today | edited rules |
|---|---|---|
| 1♦-1♥-1♠-2♣ FSF reads | 7-14, unbal, ♠0-3, ♥6+ | 7+ HCP, game forcing |
| 1♣-1♥-1NT-2♦ NMF reads | 6-14, ♥5+ | ♥5+ (no top) |
| A2.KQ943.AQ2.J32 after 1♣ P | 2♥ | 1♥ |
| K32.AQJ43.K32.32 after 1♦-1♥-1♠ | 3NT | 2♣ FSF |
| AQ2.KQ943.Q32.32 after 1♦-1♥-1♠ | 3NT | 2♣ FSF |
| KQ54.AK43.A2.K32 after 1♦-1♥-1♠ | 4♠ | 2♣ FSF |
| KJ54.AQ43.32.K32 after 1♦-1♥-1♠ | 4♠ | 4♠ |
| 2.AKQJ94.A32.K32 after 1♣ P | 2♥ | 2♥ |
| A2.KQ943.AQ2.J32 after 1♣-1♥-1NT | 2♦ | 2♦ |

No engine change was needed for any of these.

### 3.5 The ones that read fine

- **Checkback 2♣** (`--set bidding_conventions/checkback=true`) shows
  `H>=5 | (H>=4, S>=4)`. The hull keeps ♥4, so the jump-shift denial stays
  a residual constraint and caps nothing visible.
- **XYZ 2♣** is 6-12 by its own `shows`, a deliberate top.
- **XYZ 2♦** (GF) has no 3NT-without-stopper above it.
- **Three-level FSF** (1♥-1♠-2♦-3♣) has no stopperless 3NT above it either.

## 4. The criterion for the engine backstop

The ruling still deserves an engine rule. Rules will keep being written
with a natural strong call that has no top. An ask is exactly the slow
route a strong hand takes, so it should never read as capped by "would
have jumped".

**Criterion (chosen).** When a call is read, skip the negative inference
from an outranking candidate when both of these hold:

1. **The call is a forcing ask.** Its rule is `artificial` **and** `sets
   forcing=round|game` **and** its resolved `shows` leaves the caller's
   strength top where it was. The test for that last part: add the meaning
   to a copy of `before` and compare `hcp.hi` and `pts[*].hi`. A call with
   a top of its own (XYZ 2♣ 6-12, splinters 12-15) is limited and keeps
   every denial.
2. **The denial is a top slice.** Add the candidate's resolved
   conditions (`resolve_denied`, as the denial would be built) to the
   call's own reading, on a range-only copy (`SeatKnowledge::narrowed_view`,
   `knowledge.rs`). The result must raise the HCP or points floor (or
   declarer points) and lower none of the tops. That is a rule needing more
   strength than the ask, with nothing above it, so its negation could
   only cap the ask.

Everything else stays denied:
- **shape denials:** the denied rule's floor is no higher than the ask's
  (3NT with a stopper, the 4M game raise, up-the-line);
- **band denials:** the denied rule has a top (Texas game 10-13, 3♥ 11-12
  invite, 4♥ fit game without slam room, quantitative 4NT 16-17).

**Why "top slice" and not "no denials".** An artificial forcing call has
real denials:
- a Jacoby transfer still denies the natural game hands: Texas 4♦/4♥
  (`points>=10, suit_points<=13`, a band) and 3NT 10-15 balanced (a band);
- Stayman still denies the 3NT 4333 hand that skips it (a band);
- FSF, once 3NT has its stopper, rightly denies the 4-card game-only
  raise. Before the rule fix it denies 4-card raises of any strength;
- a 2/1 response denies Jacoby 2NT's four-card support
  (`!(S>=4, tp(S)>=13)`, the same floor);
- each of these is also true of Rusty's own bidding.

"No denials" would also drop FSF's ♥6+/♠0-3 while Rusty still bids 3NT
and 4♠ with those hands. Opener would then lose a fit it can count today
(the game-force fallback reads `H+6>=8` after FSF), and the reading would
disagree with the bidding.

**Checked against the examples:**
- **♠4-8:** not a denial, unchanged by any choice.
- **6+ hearts, 0-3 spades:** shape denials (floor 13 = FSF's 13), kept
  until the 3NT and 4M rules are fixed.
- **The 15+ tops:** top slices, but from the 1♥ response, which is not an
  ask, so unchanged until the jump-shift rule is fixed.
- **Dropped at the ask itself:**
  - Gerber under NMF and checkback;
  - 6NT/7NT under FSF;
  - Gerber, 6NT and the Texas slam variant (`H>=6, suit_points>=18`)
    under a Jacoby transfer;
  - Gerber and 6NT under Stayman.

**Options not chosen:**
- *"Sets an ask":* natural calls set asks too (`ask=signoff` on 2♥ "Weak:
  6+ ♥", `ask=invite(y)` on 3♥, `ask=nt_invite` on 2NT), so this would
  exempt natural limit bids, whose top-slice denials ("would have bid game")
  are right.
- *"The denied rule is natural and the asking rule is in a convention
  module":* a rule's place in the tree is not its meaning. FSF lives in
  `rules/base/`, and the most common top slice under an ask is Gerber,
  which is itself a convention.
- *Any forcing, unlimited call, natural included:* this would fix the cited
  tops at the 1♥ response. But the same structure is a correct denial
  there: 1♦-1♥ denies `!(C>=4, hcp>=12, points>=13, C>H…)`, "with longer
  clubs and game values I respond 2♣ (2/1)". That is a top slice of the 1♥
  response, just like the jump shift, and the engine cannot tell the two
  apart. Only the rule can: one says where strong hands go, the other
  claims hands that do not go there.
- *Retroactively dropping the caller's earlier top-slice denials when the
  ask is made:* the same objection. It would throw away the 2/1 denial in
  1♦-1♥-1♠-2♣. It also needs per-constraint tags and a rebuild, as
  `without_meaning_of` does (`knowledge.rs`).
- *Presentation only* (do not print a range change the call's own
  `shows` did not cause): this would hide the symptom and leave the
  bidding as it is. It may still be worth doing after the fixes, as
  "newly shown" versus "now known". Not proposed here.

**Language version.** This changes how existing rule files read, so it is
a `rule_language_version` bump (CLAUDE.md). The text to change is
LANGUAGE.md §8 "Negative inference", CONTRACT.md "Reading a call" and
JUDGMENT-LAYER.md §4.

**Measurement switch.** Put the backstop behind an engine tuning key
(`ENGINE_TUNING`, `tuning.rs:29`), e.g. `reading.ask_top_slices = deny |
skip`, default `deny`. Then one binary runs both arms of `self_ab.py`, and
the key is flipped, then removed, on adoption.

## 5. Predicted bidding changes

Partner's reading feeds later calls through four channels:
- partner's ranges in later `when`/`shows` (`partner.hcp.max`,
  `partner.points.max`, `fit_slam_room`, `we.slam`, quantitative
  acceptance, the over-3NT rules);
- the likely ranges (the consistent-hands sampler,
  `Engine::consistent_hands`, `engine.rs` ~780, which also reads residual
  constraints);
- the **descriptiveness of the asker's own later candidates**. It is
  measured over the hands consistent with what the asker has shown, so a
  wider ask reading re-ranks the asker's next calls;
- negative inference at later steps.

**The engine backstop alone.** Only top slices under forcing asks go:
- Gerber under NMF, checkback and Stayman;
- 6NT/7NT under FSF;
- Texas slam, Gerber and 6NT under transfers;
- the same pattern under Jacoby 2NT, cue-bid raises, a strong 2♣ and
  Precision relays.

Rusty's own bidding never holds those hands at the ask, because the
outranking rule takes them. Partner's tops therefore rise on hands that
never occur. Under captaincy the hand that asked is usually captain, and
opener, the limited hand, does not move to slam on partner's maximum.

Expected: few changed calls, mostly in slam auctions after Stayman,
transfers or Jacoby 2NT on responder hands of 15+. The visible change is
in the explanations. The verdict sought is **no worse**.

**Pack fix P1, strong jump shift to its definition.** Responder hands of
15+ with a 5-card suit, no fit and no good suit stop jumping. They respond
at the one level, then use NMF, FSF, a 2/1, or a jump rebid.

Expected changes:
- responder's first call;
- opener's rebid (now opposite an unlimited 1-level response that can
  be strong);
- every later call, slam auctions above all.

This also changes the card's promise for a human partner: 2♥ now shows a
good suit or a fit. That is Rick's call (WORKFLOW §5, "Rick decides only
changes that alter what the card promises").

**Pack fix P2, 3NT needs a stopper in the fourth suit** (1m-1M-1M',
`responder-rebids.bid:187`, and the parallel 1x-1y-2z positions if they
have the same gap). Stopperless game hands move from 3NT to FSF.

Expected changes:
- opener's FSF answers, which are judged now. Note that opener's 2NT
  answer to FSF (`fourth-suit-forcing.bid:67`, "as read: H<=2") has no
  stopper condition either, and it will be used far more after P2. Check
  it in the same PR;
- responder's continuation;
- contracts: 3NT becomes 4♥, 5m or a better 3NT.

**Pack fix P3, the 4M raise gets a slam top** (`responder-rebids.bid:195`).
Slam-interest 4-card raises go through FSF and then support. Expected:
- slam auctions with a 4-4 fit in opener's second suit;
- the FSF reading gains ♠4 with 17+.

Order: P2 and P3 first (clear bridge errors, narrow sequences), then P1
(wider, and a card-promise question), then the engine backstop (reading
only).

## 6. Test plan

### `.test` lines (pack)

The `.test` cases are calls, so the readings are tested through the calls
that depend on them.
- `rules/base/responder-rebids.test` (P2, P3), `dealer N`:
  ```
  S K32.AQJ43.K32.32      | 1D P 1H P 1S P | 2C  | game values, no club stopper: fourth suit, not 3NT
  S AQ2.KQ943.Q32.32      | 1D P 1H P 1S P | 2C  | no club stopper: fourth suit
  S A2.KQ943.AQ2.Q32      | 1D P 1H P 1S P | 3NT | club stopper, game values: 3NT
  S KQ54.AK43.A2.K32      | 1D P 1H P 1S P | 2C  | four spades, slam interest (19): fourth suit, not 4S
  S KJ54.AQ43.32.K32      | 1D P 1H P 1S P | 4S  | four spades, 13, no slam: game raise
  ```
- `rules/base/fourth-suit-forcing.test` (the answers after P2), `dealer N`:
  ```
  N AQ32.K2.KJ543.Q2      | 1D P 1H P 1S P 2C P | 2D  | no club stopper, five diamonds: not 2NT
  N AQ32.K2.KJ54.Q32      | 1D P 1H P 1S P 2C P | 2NT | Qxx club stopper, two hearts
  ```
  Set the first line's expectation after reading the answer rules. If 2NT
  promises a stopper, 2♦ is right with five diamonds.
- `rules/base/responses.test` (P1), `dealer N`:
  ```
  S A2.KQ943.AQ2.J32      | 1C P | 1H | 16, a weak five-card suit, no fit: not a strong jump shift
  S 2.AKQJ94.A32.K32      | 1C P | 2H | a good six-card suit, 17: strong jump shift
  S A2.KQ943.AQ2.J32      | 1C P 1H P 1NT P | 2D | 16, five hearts: NMF, unlimited
  ```
- `conventions/bidding_conventions/new_minor_forcing/new-minor-forcing.test`:
  a continuation that reads NMF's top. For example, after 1♣-1♥-1NT-2♦-2♥
  (three hearts), responder with 16 and five hearts moves toward slam
  rather than signing off in 4♥. Write the expected call from `rbb call`
  once P1 is in. Today that hand never reaches the position.

### Engine tests (Rust, for the backstop)

`crates/engine/src/engine.rs` tests, on small inline rule sets:
1. An artificial F1 ask outranked by a natural `X>=5, hcp>=15` rule:
   reading the ask adds no `!(…hcp>=15)` (top slice skipped).
2. The same ask outranked by a band (`X>=6, points=11..12`): the denial
   is added.
3. The same ask outranked by a same-floor shape rule (`S>=4, points>=13`
   against an ask `points>=13`): denied.
4. A non-forcing artificial call (Texas-like, no `sets forcing`): every
   denial kept.
5. A natural forcing response outranked by a top slice (the 2/1 2♣
   case): denial kept.
6. An ask with its own top (`points=11..12`): every denial kept.
7. The tuning key at `deny` gives today's knowledge exactly.

Plus a property run (`narrowing_never_excludes_a_hand_that_fits`): the
backstop only removes constraints, so soundness cannot get worse.

### Deal selection (`rbb select`, 10M Pavlicek index, `--rotate`, 2,000 each)

`--pbn` writes the source board's dealer. Rewrite `[Dealer]` to `N` before
bidding, because the conditions put the opener North.

Reach check on today's rules (`bid-pbn --json`, first 200-300 deals, dealer
rewritten):

| set | reached |
|---|---|
| S-NMF | 35% NMF (1m-1M-1NT-new minor); 15% a strong jump shift instead |
| S-FSF | 42% 1m-1♥-1♠. Responder's next call: 3NT 53%, 4♠ 17%, FSF 16% (P2 and P3 move most of the 3NT and 4♠ into FSF) |
| S-1NT | 53% Stayman or a transfer; 6% Gerber 4♣ direct, the rule that outranks Stayman |
| S-SJS | 83% a two-level jump shift, the population P1 moves |

| set | for | `--where` |
|---|---|---|
| S-NMF | engine, P1 | `hcp(north) >= 12 && hcp(north) <= 14 && shape(north, any 4333 + any 4432 + any 5332) && hearts(north) <= 3 && spades(north) <= 3 && hcp(south) >= 10 && hcp(south) <= 19 && (hearts(south) >= 5 \|\| spades(south) >= 5) && hcp(east) <= 8 && hcp(west) <= 8` |
| S-FSF | P2, P3, engine | `hcp(north) >= 11 && hcp(north) <= 16 && spades(north) == 4 && hearts(north) <= 3 && (diamonds(north) >= 4 \|\| clubs(north) >= 4) && hcp(south) >= 12 && hcp(south) <= 19 && hearts(south) >= 4 && spades(south) <= 4 && hcp(east) <= 8 && hcp(west) <= 8` |
| S-1NT | engine (Stayman, transfers) | `hcp(north) >= 15 && hcp(north) <= 17 && shape(north, any 4333 + any 4432 + any 5332) && hcp(south) >= 14 && hcp(south) <= 19` |
| S-SJS | P1 | `hcp(north) >= 12 && hcp(north) <= 17 && hcp(south) >= 15 && hcp(south) <= 19 && (spades(south) >= 5 \|\| hearts(south) >= 5 \|\| diamonds(south) >= 5) && hcp(east) <= 7 && hcp(west) <= 7` |

Each condition matches 2,000 deals in under a second. Before running an
arm, check with `bid-pbn --json` on 200 deals that most of them reach the
sequence in at least one arm (WORKFLOW §5, targeted tests).

### Pairing and verdict

- **Pack changes (P1-P3):**
  - one binary, both arms on the same deals: `compare --rules
    ../bridge-common-conventions --rules-at <merge base> --json a.json`
    against `compare --rules <pack worktree> --json b.json`. Or use
    `self_ab.py --pbs <dir> --rules …` with the two rule sets;
  - base = the change's exact merge base;
  - `--par-all`, so every board carries both tables' errors.
- **Engine backstop:** one binary carrying the tuning key; `self_ab.py
  --pbs <dir> --base tuning.reading.ask_top_slices=deny --variant
  tuning.reading.ask_top_slices=skip --side ns`. NS alone plays the
  variant, so a difference is the asking side's reading.
- **Verdict:** `errors_diff.py a.json b.json`, the VERDICT line:
  p-weighted contract errors (`--p-model default`) of the side that made
  the first differing call. Report it:
  - with **even/odd halves, which must agree**;
  - overall, and for boards whose first difference is at or after the
    touched call (the response for P1, responder's rebid for P2/P3, the
    ask for the engine);
  - with distance from par beside it.
  P1-P3 are judged by the adoption rule (WORKFLOW §5): the acting side
  gains and the halves agree. The engine backstop is a reading change
  with no intended bidding change, so it is judged **no worse**, and
  every changed call is read.
- **Tripwires, every change:**
  - `bid test` against the pack checkout;
  - the 3-card scenario tripwire; the engine backstop expects 0 or a few
    changed calls, each read;
  - `compare` of the matching scenarios `--limit 50`, reading only the
    divergences at the touched calls.

## 7. Work items and open questions

| item | where | what |
|---|---|---|
| P2 | pack, responder-rebids.bid:187 (+ parallel positions) | 3NT promises a stopper in the fourth suit; check FSF answers' 2NT (fourth-suit-forcing.bid:67) |
| P3 | pack, responder-rebids.bid:195 | 4M raise `when !fit_slam_room(M)` |
| P1 | pack, responses.bid:148/203/205/284 | strong jump shift per its definition (good suit or fit); card promise, Rick |
| E | engine.rs:1344 | backstop: skip top-slice denials for artificial, forcing, unlimited calls; tuning key for A/B; language bump; LANGUAGE §8, CONTRACT, JUDGMENT-LAYER §4 |
| K | knowledge.rs:724 | narrow each branch of a disjunction by the earlier constraints (the ♠4-8 case) |

Questions for Rick:
1. Is this reading of the ruling right? The engine backstop covers the
   asks, and the "15+" tops are fixed at their source, the strong jump
   shift rule, because they come from the one-level response.
2. P1 changes what 2♥ promises on 21GF-DEFAULT: a good suit or a fit,
   as the convention's own summary says. Approve? If yes, which
   definition: Soloway's three types, or a good 6+ suit / 4+ support
   with 15+ (or 17+)?
3. Engine scope: artificial only, as ruled? A natural forcing response
   keeps its denials; §4 gives the 2/1 2♣ case.
