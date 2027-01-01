# Rule tiers: organising the rules so contested auctions have something to say

Status: **design, 2026-12-30; Rick's rulings of the same day are in
§0a** (questions 1-4, 7 and 8 answered; 5 and 6 open; a new ruling on
how conventions behave in competition, §3.3). Docs only; no rule or
engine change. It builds on docs/JUDGMENT-LAYER.md (the top-down
layer, 2026-09), docs/PRIMITIVES.md (the judgment primitives) and
docs/BIDDING-MODEL.md (captaincy, ranges). Decisions taken here without a
ruling were marked **Decided (proposal)**; those Rick has confirmed now
say **Decided (Rick, 2026-12-30)**. Open questions are in §10.

Measured at rbb 0.33.0, rules 74 (pack `51e397a`, what played the Brill
Cup), card `Brill-GIB-BBO` unless said otherwise.

## 0. Summary

Once the opponents bid, our rules often have nothing to say, and the call
falls to a catch-all pass or to an unlimited placement (3NT "13+"). The
cause is structural: three quarters of the rules are bottom-up (`after
<auction pattern>`), interference breaks the pattern, and the top-down
rules that would decide from what the side knows are mostly gated off
in contested auctions (`!they.bid`, `rho.last=P`, `we.trump is suit`). We
patch one position at a time (after-interference.bid alone has 208 rules
written for named interference) and the next match finds the next hole.

The proposal organises the rules on Rick's two axes:

1. **Four tiers by what our side is aiming at**: low (partscore:
   compete, balance, rescue, raise), mid (invite or force below game,
   notrump with a top), game, slam. Each tier decides from state (fit,
   combined strength, forcing state, captaincy) through the primitives
   that already exist (`we.compete`, `we.game`, `we.slam` and
   `we.worth_*`, `we.captain`), so interference does not switch it off.
2. **Conventions own artificial meanings and their own interference;
   the natural system owns natural meanings, including a default reading
   for any call no rule maps; the tiers own the choice.** A tier rule is
   a natural meaning (its `shows`, from the natural system) plus a
   chooser gate (its `when`, read from a primitive). Partner reads the
   tier's call by the natural meaning, so self-play and a foreign
   partner read it alike.

The Cup's twelve-board test set (§1) maps onto the matrix in §4: five
boards are low-tier or convention-interference holes (18, 59, 16, 39,
57), two are game-tier (22, 49), five are slam-tier (54, 60, 14, 36, and the uncontested 28). The plan
(§9) is seven phases, about 44-63 Claude hours, measurement first, with
each convention's competition declarations (§3.3) as their own phase.

## 0a. Rick's rulings (2026-12-30)

On the first draft (PR #267):

1. **Slam tier above placing calls, below descriptive ones** (§6): yes.
   The unlimited placements ("13+" 3NT, "Game values") move down.
2. **Ownership is a term, `we.convention_live`** (§3.2), derived from
   each convention's declared competition behaviour (§3.3).
3. **`we.aim` in the trace only**, for now (§3.1).
4. **Files:** the tiers live in `rules/judgment/{low,mid,game,slam}.bid`.
5. The double hierarchy for the natural defaults: **answered 12-31**, below.
6. Light action over their weak 2C (bd 39): **answered 12-31**, below.
7. **Enforce `we.compete`**, shadow mode first.
8. **#394 is merged** (bridge-common-conventions `9508f24`).

And a new ruling, built into §3.3, the matrix and the plan: **"Each
bidding convention normally describes when it is on and when it is off in
competition. We should be explicit about this in our convention rules,
and it won't be the same for all conventions."** His examples: Jacoby
transfers after 1NT (2D) are normally off, but over a 2C overcall
normally on; Texas transfers are on in either case; 2/1 is off after an
overcall, so 1H (1S) 2C is no longer game forcing; our modified Jacoby
2NT and mini-roman have their own rules for interference.

On the remaining questions (2026-12-31, the recommendations accepted):

1. **The double hierarchy** for the natural defaults: the outline in §5.2.
2. **Light action over their weak 2C:** a card field; the default is the
   weak jump overcall (3S on 6-10).
3. **Transfers over a 2C overcall:** `vs_2c` defaults to on, so
   `before 2C on when vs_2c` reads as the normal case.
4. **Stolen bids:** every convention whose call their bid takes declares
   `modified` and says what the call now means (over 1NT (2C), what X is).
5. **System modules declare too** (2/1 responses, the NT system,
   Precision's 1C), with the same header; the lint covers `kind
   convention` first and the system modules after.
6. **Plain Jacoby 2NT over interference:** the simple treatment: pass
   forcing, double penalty, bids as without the interference.

## 1. The problem, and the test set

Brill Cup 2026, round of 32, Lundi 272 - Rusty 76 (match analysis:
session scratchpad `cup-matches/report.md`, sections 1 and 3). Of the
deficit, about 97 IMPs were card play; the auctions lost the rest, and
the two biggest groups were contested:

- **Competitive coverage gaps, about -71 IMPs** (boards 49, 18, 39, 59,
  16, 22, 57).
- **Slam missed after interference, about -52 IMPs** (54, 60, 14, 36),
  plus board 28, an uncontested slam missed for a related reason (-10).

Of 119 Rusty calls made in our own auctions after Lundi had bid or
doubled, **51 were catch-all passes and 3 had no rule at all** (boards 11,
49, 57).

The test set, every position re-asked of rbb 0.33.0 (`call --batch
--json`, Lundi's announcements as `meanings`; the same engine and rules
that played):

| Bd | Position (seat, hand) | We bid (rule) | What the rules offered | Should be |
|---|---|---|---|---|
| 49 | `1S 2D P 3D X P 3H P` (S, Q9876.AKQT..AJ96, 16) | Pass, **no rule** | game-force.bid 4H (−34) fails `we.gf \| we.game(H) is bid`; 5NT pick-a-slam; 4NT keycard read-only | 4H |
| 49 | `... 3H P P 5D` (N, KT.98653.2.KT832) | Pass (after-interference:1232, silence) | penalty X only | 5H |
| 18 | `1C 2D X` (N, J8.AJT952..KJ652, 10; our weak jump overcall doubled) | Pass (advances:885) | preemptive raise, LoTT raises | 2H |
| 59 | `P 1D 1H 2D X P` (S, AQ2.KJ9863.92.53; partner's responsive X) | Pass, leaving 2DX in (advances:876) | responsive-doubles: 2S, 3C preferences only | 2H |
| 59 | `1C P 1H P P` (E, KJ83.4.Q6543.AT4; balancing seat) | Pass (advances:876, the only rule) | nothing | X |
| 16 | `2C(weak) 2S 3C` (S, AQT.865.KT32.532) | Pass (advances:885) | LoTT 3S/4S fail, penalty X | 3S |
| 39 | `2C(weak)` (E, KJT9854.A5.T.T52, 8) | Pass (vs-preempts:170) | 2S needs 12 points; 3S strong 15-16 | 2S or 3S |
| 39 | `2C P 3C` (W, AQ6.QJ984.KQ74.Q, 16) | Pass (advances:885) | penalty X, Michaels, Unusual 4NT | X (takeout) |
| 22 | `1D 1S P P X P 2H P` (E, K5.AKQJ.KQ987.63, 18) | 3NT (after-interference:1239, "18+ with a stopper") | 3NT at 0; "No game" −10; game-force 4H fails | 3H |
| 57 | `1N P 2N(♣ transfer) 3H` (S, Q765.AJ7.AT54.KQ) | Pass, **no rule** | LoTT 4C only | Pass (forcing) or X |
| 57 | `1N P 2N 3H P P` (N, AJ8.2.632.JT8432) | Pass (after-interference:1232) | minor-transfers 3NT fails | 4C |
| 57 | `1D P 2C` (E, K3.KQT9863.Q97.A, 14) | Pass (advances:885) | Unusual 2NT only | 2H |
| 54 | `1C P 1D 1H 2N P` (E, A962.AQ54.AKT9.3, 17) | 3NT (responder-rebids:1267, "game, 7+") | pick-a-slam (two fits), game raises | 6NT |
| 60 | `1H P 2C 2D 2H P` (W, AQ9.J6.KQ4.AKQJ2, 22) | 4H (responder-rebids:1907, −4) | LoTT, 3NT, 4S; no slam route: opener's 2H (rebids.bid:1345) `sets ask=signoff` inside the game force, so `!asked` closes the contested keycard route (rkcb-1430:236) | 3H (sets trump, GF) then keycard |
| 14 | `1C 2D` (W, KQ.J863.AQJ4.AT4, 17) | 3NT (after-interference:558, "13+, balanced, stopper") | negative X needs both majors; cue 3D needs a club fit | a forcing route: X or cue 3D |
| 36 | `1D 1H` (W, A7.A9874.T62.AKQ, 17) | 3NT (after-interference:228, "13+") | 3NT unlimited; no cue | cue 2H (GF) |
| 36 | `1D 1H 3N P` (E, KJ86..AKJ93.8432) | Pass (base:193, −50) | pick-a-slam only (over-3nt is `!they.bid`) | (fixed by W's call) |
| 28 | `1C P 2C(inverted) P 2N P` (E, KQ4.5.AK64.A9873, 16) | 3NT (inverted-minors:72, "Game values", 0) | keycard in ♣ fails its `when` | a slam move in clubs |

Four patterns run through the table:

- **No rule / silence while the side has more to say** (49, 18, 59, 16,
  39, 57): a catch-all pass wins because nothing at the position admits
  the hand, although partner's call, the fit or the shape says act.
- **A placement with no top** (22, 54, 14, 36, 28, and 60's fast-arrival
  4H): a sequence rule bids game "13+" or "game values" and outranks every
  slam route, so the hand never reaches one. BIDDING-MODEL §3.2 ("tops come
  from stronger alternatives") explains why: there is no stronger
  alternative at those positions to give the 3NT its top.
- **A question that is not one** (60): a minimum rebid over their
  interference `sets ask=signoff` inside a game force; the Q&A layer
  then owns responder's next call ("answer the sign-off": game), and
  every tier's `!asked` gate is shut. A limit is a description, not a
  question; `ask=signoff` belongs to placements.
- **A convention interrupted** (57's minor transfer, 59's responsive
  double): the convention's auction was broken by their call, or its
  answer was not the expected one, and the convention says nothing about
  it. (18's doubled weak jump overcall is the same shape in the natural
  system.)

## 2. Where we are, measured

### 2.1 The rules by kind

Every rule (an indented call line under a context) in the rules-74
snapshot, classed by its context. A rough text classifier (scratch
`classify.py`: a contested `after` is one whose pattern names an
opponent's bid in a `( )` slot; `(*)` admits any call; a context is
Q&A when it names `asked`/`answered` positively). Counts are ±a few
percent; the shape is the point.

| context kind | rules | share |
|---|---:|---:|
| bottom-up, our side opened, uncontested only (`(P)` slots) | 1,960 | 26.3% |
| bottom-up, our side opened, their bid named (`(2D)`, `(1y)`) | 1,637 | 21.9% |
| bottom-up, our side opened, any call (`(*)`) | 929 | 12.4% |
| bottom-up, they opened (defence) | 1,187 | 15.9% |
| question and answer (`when asked/answered`) | 1,322 | 17.7% |
| openings (`when opening`) | 114 | 1.5% |
| top-down, `!they.bid` | 109 | 1.5% |
| top-down, contested only (`they.bid`, `lho/rho.opened`) | 97 | 1.3% |
| top-down, either | 109 | 1.5% |
| **all** | **7,464** | |

By module kind: convention modules (103 of 136) hold 4,562 rules,
system modules (23) 2,747, judgement modules (8) 112, defence (2) 43.

Two things stand out. **Bottom-up is 76% of the rules** (JUDGMENT-LAYER
counted 75% in 2026-09: the share has not moved while the rule count
more than tripled, from about 2,100). And **the position patches are large**: 1,637 rules are
written for named interference over our own openings, led by
after-interference.bid (208), nt-interference.bid (128), the Precision
files (about 370 together), responder-rebids.bid (118) and
rebids.bid (79). Most of the 929 `(*)` rules are the KK relay's (727),
which are written to survive interference by design.

### 2.2 The calls by kind

From `compare --limit 50 --json` (all 342 scenarios, 50 boards each:
17,205 boards, 171,606 calls, our engine in all four seats), each call
classed by the context of the rule that made it. "Silence" is the five
catch-all passes (advances :876/:885, after-interference :1232/:1238,
base :193). A call is contested when the caller's opponents have made a
call other than pass; "our side opened" splits the contested calls by
who opened. About 1.7% of calls (rules the text classifier missed,
mostly rebids.bid and responses.bid) are left out of the shares.

| kind of rule | uncontested | contested, our side opened | contested, they opened |
|---|---:|---:|---:|
| openings | 19,182 (29.3%) | – | – |
| bottom-up | 23,264 (35.5%) | 11,415 (49.6%) | 27,561 (33.2%) |
| question and answer | 10,599 (16.2%) | 2,697 (11.7%) | 2,112 (2.5%) |
| top-down | 2,966 (4.5%) | 5,183 (22.5%), of which 1,069 not pass | 1,116 (1.3%) |
| silence | 6,823 (10.4%) | 3,114 (13.5%) | 52,122 (62.8%) |
| **no rule** | **10** | **467 (2.0%)** | 0 |
| all | 65,578 | 23,034 | 82,994 |

Read with the Cup in mind:
- **Every "no rule" but ten is in a contested auction we opened.** The
  compare report counts 491 "no rule in a live auction"; its top
  positions are interference over our 1NT conventions: `1NT P 2C 2D`
  (34 boards), `1NT P 2D X` (24), `1NT P 2C X` (22), `1NT P 2C 2S` (20),
  `1NT P 2C 2H` (15), `1NT P 2D 2S` (14), `1NT P 2C 3D` (9), and their
  jump cue bids `1C 3C` (34), `1D 3D` (16). These are the matrix's
  "convention, and its interference" cell (§4), measured.
- In contested auctions we opened, **silence makes 13.5%** of our calls
  and the top-down rules make 4.6% of them as bids or doubles. The Cup
  was worse (51 catch-all passes of 119, 43%), because Lundi interferes
  far more than the corpus's dealt scenarios do.
- The defending side's silence (62.8%) is mostly right (most defenders
  have nothing to say); it is the low tier's ground, and the gap scan
  (§8) has to tell the right passes from the missing actions.
- `compare` also counts **5,844 calls read as a higher rule than chose
  them** (JUDGMENT-LAYER's lint); the top pairs are within one module
  (takeout-double :81 read as :106, 853; one-nt :179 as :188, 427). The
  tiers must not add to it (§5.3).

### 2.3 The top-down rules today, by tier, and their gates

| tier | file:context | what it decides | contested? |
|---|---|---|---|
| low | competitive/total-tricks.bid:107 `when they.bid, they.still_bidding, !game_reached` | the LoTT level for a named suit with a known fit (−4) | yes, but only while they are still bidding; nothing once they stop (balancing) |
| low | competitive/compete-fit.bid:28 `when lho.opened \| rho.opened, they.still_bidding ...` | the defenders' four level with a nine-card fit | defence only; the only `compete` scope in the pack |
| low | competitive/penalty-doubles.bid (43 rules) | penalty doubles of their suit by trump tricks | yes |
| silence | advances.bid:876/885, after-interference.bid:1232/1238 (−20/−19); base.bid:193 `game_reached` (−50) | "No further bid" | after-interference's silence needs `me.last=P` or `partner.last=P`, so the doubler (bd 49) and opener after a free bid (bd 11) have **no rule at all** |
| mid | responder-rebids.bid:699 (the notrump ladder), and its contested block near :1880 | invite or game opposite partner's NT range | two copies: uncontested and contested |
| mid | (none general) | a try in a known fit | **missing**: tries live in sequence modules (game-tries, after-interference's cue raises) |
| game | base/game-force.bid:120 (a) pattern-out, (b) place the game (−33 … −37) | game by `we.game(x) is bid` or `we.gf`, strain by fit and stoppers | `we.trump is none ... rho.last=P`: works after interference only when RHO passed |
| game | base/game-force.bid:46 fallback (−70); base.bid:272 (−38 … −41) | game in a force when nothing else applies | `!they.bid` (game-force) / any (base.bid, `we.forcing = game`) |
| game/slam | slam/slam-catch.bid:27 `we.trump is suit, we.forcing = game, !asked` | game in the agreed major when nothing else applies | needs public agreement (`we.trump`); contested modules rarely set it |
| slam | slam/rkcb-1430.bid:119/173 `we.trump is suit`; :236 `we.trump is none, they.bid` | keycard asks | :119/:173 need public agreement (`we.trump`); the private-fit routes (:193, :211, :256, :274) are `!they.bid`; the contested route :236 (after Rick's 12-20 ruling) covers a shown **major** fit only, and is off whenever a question is pending; for a minor in competition 4NT is **read-only** (:321, `read_only`, −60) |
| slam | blackwood.bid:83/100, control-bids.bid:66/109/167 | aces; control bids | `we.trump is suit` majors; the pattern route at :167 is `!they.bid` |
| slam | slam/over-3nt.bid:34 `partner.last=3N, !they.bid, we.trump is none` | 6NT, quantitative 4NT, minor tries over partner's 3NT | **uncontested only** |
| slam | pick-a-slam.bid:23 | 5NT with 33 points or two fits | any; the only slam rule offered at most Cup positions |
| slam | slam/slam-entry.bid (defines) | slam counts, `may_start_slam`, `captain_signed_off` | defines only; read by the above |

So: **low** works while they keep bidding and partner has named a suit;
**mid** has no general tier at all; **game** works in contested auctions
only when RHO passed and nobody agreed a trump; **slam** is uncontested
except for 5NT and one keycard route (a shown major fit, no question
pending), because its routes key on `we.trump` (set by sequence rules
that interference switches off) or on `!they.bid` outright. Rick ruled
the keycard gate wrong (2026-12-20: "4NT only not in competition is
wrong, particularly when the opponents preempt"); rules 74 carry it out
for majors only, and none of the Cup's four slam boards reached that
route.

## 3. The model: tiers and owners

### 3.1 Tiers by aim

A tier is one decision, keyed on what the side knows, answered by a
primitive, with a small vocabulary of calls:

| tier | the decision | primitive (PRIMITIVES.md) | calls it makes |
|---|---|---|---|
| **low** | act, stop, double or defer below game | `we.compete(x)` (§6.1: act / stop / double / defer), `safe_level(x)`, `pass_forcing` (§6.2) | a natural raise, a new suit, the rebid of a long suit, a takeout or penalty double, a balancing call, a rescue; the pass |
| **mid** | invite, or force below game when the strain or level is open | `we.game(x) is try` (§2.4a), the strength bands (§2.1), `we.captain` (§2.4) | the cheapest natural invitation (a raise, 2NT/3NT with a top, a jump rebid); a forcing call (cue of their suit, a new suit) when the side may have game or more and the strain is open |
| **game** | place the game, choose the strain | `we.game(x) is bid`, fit (`we.fit`), stoppers in **their** suits (Rick 10-16/12-20), `we.compete` at the game level (their bid over our game) | 4M, 3NT, 5m; the forcing pass and the double of their sacrifice |
| **slam** | is slam worth bidding, asking or trying, and who decides | `we.slam(x)`, `we.worth_yes/ask/try` (§5.3-5.4), `we.place` (§5.6), `we.captain`, `may_start_slam` | the **how** comes from the card's conventions: keycard (with DOPI/ROPI over interference), control bids, quantitative 4NT/6NT, pick-a-slam; or a natural forcing route that agrees the suit first |

The tiers are **ordered by aim, decided top down**: the side's aim is the
highest tier whose primitive says yes (slam worth asking or trying, else
game bid, else game try, else compete act), and only that tier's gate
opens. A tier never asks "what was the auction"; it asks "what do we
know". Interference enters only as facts the primitives read (their
suits to stop, their length for the total trumps, their strength for the
balance of power, the level now reached), never as a pattern.

**Decided (Rick, 2026-12-30): one aim word for traces, not (yet) for rules.** The
engine computes `we.aim` (`part | invite | game | slam | unknown`) from the
existing primitives in that order and shows it in `call --json` and the
knowledge view, with each primitive's answer. Rules keep reading the
underlying primitive (`we.game(H) is try`), so no new judgment enters the
engine and nothing reads a composite whose parts it cannot see. Why: the
gap scan (§8) needs the aim at every position, and today `call --json`
shows `compete` only; a rule-readable `we.aim` can follow if the tier
rules turn out to repeat the same four-way test.

### 3.2 Convention or natural: who owns what

**Conventions own:**
- their artificial meanings and their own follow-ups (12-14: a
  convention's follow-ups outrank generic rules in its auctions);
- **how the convention handles interference**, declared in the module
  (§3.3, Rick 12-30): on, off or modified,
  what a double, a redouble and a pass mean when its auction is
  interrupted, and how the interrupted ask is completed. Today most
  conventions are silent here (bd 57: the 2NT club transfer has no rule
  over their 3H, for either hand; bd 59: responsive-doubles has
  preferences but no "rebid my six-card suit");
- the "how" of slam (keycard and its answers, control bids, Gerber,
  KK relay, exclusion, kickback, minorwood, pick-a-slam). The tier
  decides whether; the convention says how.

**The natural system owns:**
- the natural meanings of calls: overcalls, raises, new suits, jump
  rebids, notrump with its range and stoppers, the cue of their suit;
- **the default reading of any call no rule maps in a contested auction**,
  so that partner can read a tier's call and a foreign partner's call
  alike (§5);
- the double hierarchy: which double is takeout, negative, responsive,
  support, or penalty, by position (JUDGMENT-LAYER §2(b) has the
  outline; Q6 there is still open);
- silence: one "No further bid" per side, below everything.

**The hand-off.** A convention hands over to the tiers in two places:
1. **When its auction ends**: the last answer is given, or interference
   ends the convention (systems off). From the next call the tiers
   decide, reading what the convention showed.
2. **When it places the contract**: a convention's placing call
   ("Game values" 3NT, a Texas game, a Jacoby 2NT sign-off) carries a
   **top** from the tier above it. The convention keeps its slam route if
   it has one (Gerber over NT, minorwood after inverted minors, a
   Jacoby 2NT control bid); where it has none, the slam tier's rule is
   written into the convention's position at a priority above the
   placing call (bd 28: the inverted-minor 3NT outranks the club keycard
   because the keycard rule's `when` fails, and nothing else is offered).

While a convention owns the position, the tiers stay out. **Decided
(Rick, 2026-12-30): ownership is a public engine term,
`we.convention_live`**: one of our side's last two calls was made by a
rule of a `kind convention` module, and that module's **declared
competition behaviour** (§3.3) for the interference so far is `on` or
`modified`. It derives from the declarations, never from ad-hoc gates.
Public, so the reader computes it the same way. Tier contexts carry
`!we.convention_live`. Why a term and not priorities: the 12-14 sweep
(conv_priority_sweep.py) found the leaks one by one; a term makes the
rule structural, and the sweep stays as the check.

### 3.3 Each convention declares its competition behaviour (Rick, 2026-12-30)

**The ruling.** Every convention says when it is on and when it is off in
competition, explicitly, in its own module, and the answer differs by
convention. Today the behaviour is implicit, spread over `after`
patterns (`(P)` slots switch a rule off silently), `!they.bid` gates,
the notrump `systems on` declaration and card parameters (`vs_2c`,
`vs_double`, `nt_overcalls.direct.systems_on`). Nobody can read off a
module what it does over a double, and a missing case shows up only as
"no rule" in a match.

**What is declared, per kind of interference:**

| where their call comes | kinds of call |
|---|---|
| `before`: over the call that starts the convention (1NT (2C) 2D) | `X`, `XX`, a natural overcall (by level and strain), an artificial overcall, any |
| `ask`: after our convention call, before the answer (1NT P 2C (X)) | the same |
| `answer`: after the answer (1NT P 2C P 2D (2S)) | the same |

and for each, one of:
- **`on`**: the convention's uncontested rules apply as written, as if
  their call were a pass; calls their bid made illegal or took away drop
  out (a 2C overcall takes Stayman's 2C: that is `modified`, not `on`,
  unless the module says how Stayman is shown);
- **`off`**: the convention stops; its rules are not candidates,
  `we.convention_live` is false, and the **natural row** owns the
  auction (§4): 1H (1S) 2C is natural and forcing one round, not a
  game force; 1NT (2D) 2H is natural to play;
- **`modified`**: the module's own interference rules apply (its
  `after` blocks with an opponent's slot): stolen-bid doubles, DOPI and
  ROPI, mini-roman's and modified Jacoby 2NT's written answers over
  interference.

A declaration may depend on the card: Rick's examples are the normal
defaults, and some are card settings (transfers over a 2C overcall,
systems on over a double of our 1NT, systems after our 1NT overcall).
The declaration names the card field in a `when`, as rules do.

**Rick's examples as declarations** (illustrative syntax, below):

| module | declarations | today |
|---|---|---|
| jacoby-transfers | `before X on when vs_double`; `before 2C on when vs_2c`; `before natural off`; `ask X modified` (the super-accept and completion over a double); `answer any off` | the 2C case is written out (`after 1N (2C) when vs_2c`, jacoby-transfers.bid:419); the module param defaults to false, 21GF-DEFAULT plays it on; **1NT (2D) 2H has no rule at all** (natural 2H is missing, measured with `bid rules` on 21GF-DEFAULT) |
| texas-transfers | `before natural on` (any level that leaves 4D/4H legal) | on today over 2D (texas-transfers.bid:112 is offered at `1N (2D)`) |
| 2/1 game force (base/responses.bid, a system module) | `before any off` | off today by pattern (`after 1x (P)`); after-interference.bid:171 bids 2C forcing one round |
| modified-jacoby-2nt | `ask natural modified`, `ask X modified`, `answer any modified` | written (modified-jacoby-2nt.bid:72-178) |
| mini-roman | `before X modified`, `before natural modified` | written (mini-roman.bid:47-367) |
| jacoby-2nt (the plain one on 21GF-DEFAULT) | to decide | **nothing**: `1H P 2NT (3C)` offers opener only the LoTT and base.bid's game |

**Syntax: decided (proposal).** One header form, beside `kind`, `needs`
and `skill`:

```
module jacoby-transfers "Jacoby transfers"
  kind   convention
  competition before X        on        when vs_double
  competition before 2C       on        when vs_2c
  competition before natural  off
  competition ask    X        modified
  competition answer any      off
```

Why a new form and not what the language has: `systems on when` (LANGUAGE.md
§3) marks only where the *notrump system* starts, for every module at
once; card params plus `!they.bid` gates are what we have now, and they
are invisible from outside the rules. The header form is readable by
tools (`rbb bid skills --json`, the reference the WASM build serves, the
classroom's convention pages), and the engine can act on it: `on`
matches the convention's uncontested patterns through the declared call,
which is what today's hand-written `| 1N (2C)` alternatives do one by
one. It is grammar a pack must not load on an older engine, so it takes
a **rule-language version bump**; files without it read as today. Over
time the hand-written duplicates (`after 1N (2C) 2D (P) when vs_2c`)
become `on` lines and go.

**Checks.**
- `rbb bid check` flags a `kind convention` module with no `competition`
  lines (and, once the inventory is done, refuses it), and a `modified`
  declaration with no `after` block that has an opponent's slot at that
  place.
- Each declaration gets `.test` cases: at least one per line, the
  convention's call (or the natural call, for `off`) over that kind of
  interference, and the partner's reading of it (`expect` the meaning).
- `compare`'s "no rule in a live auction" by module: positions inside a
  declared `on`/`modified` convention with no candidate are the
  convention's bugs; positions after an `off` are the natural row's.

**Who owns what when it is off.** The natural row (§3.2, §5.2): an `off`
declaration is a promise that the natural system has the calls. The
inventory therefore lists, for each `off`, the natural positions it
hands over (1NT (2D) 2H, 2S, 3x; 1H (1S) 2C, 2D), and phase 1b writes
the missing ones.

## 4. The matrix

Rows: who owns the meaning. Columns: the tier. Each cell says what lives
there, the file(s) today, and the Cup boards that fell through it.

| | **Low** (partscore) | **Mid** (invite / force below game) | **Game** | **Slam** |
|---|---|---|---|---|
| **Convention: artificial meaning and its interference** (each module's `competition` declarations, §3.3) | Competitive conventions and their runouts: responsive, support and maximal doubles, Lebensohl, Rubensohl, DONT, Cappelletti, Multi-Landy, SOS redouble, transfers after a double. Each must say what happens when interrupted. **Bd 59** (responsive X: no rebid of a long suit), **bd 57** (2NT club transfer over their 3H: no rule for either hand). | Artificial invitations: Drury, Bergen, game tries, NMF / two-way NMF, Stayman and range Stayman invites, mixed raises, Jordan/Truscott. Interference over them: systems on/off. | Artificial game routes: Jacoby 2NT, Texas, Smolen, splinters, 2C-2D, KK relay end-of-line. Their placing calls carry a top from the slam tier. **Bd 28** (inverted-minor "Game values" 3NT, no top). | The how: RKCB 1430 / Blackwood with DOPI/ROPI over interference, control bids, Gerber, exclusion, kickback, minorwood, KK relay asks, pick-a-slam, serious 3NT. Their **asks** are chosen by the slam tier's gate; their **answers** are Q&A and outrank everything. |
| **Natural: meaning, and the default reading** | Overcalls, advances, raises, new suits, the takeout/penalty double hierarchy, balancing, rescues; the default reading of an unmapped call in a contested auction (§5). **Bds 18, 16, 39, 57 E, 59 E** (natural calls with no rule at the position). | Natural invitations with a top: single and limit raises, 2NT/3NT with a range and their suits stopped, jump rebids, the raise of partner's forced answer. **Bd 22** (opener's raise after the reopening double's answer). | Natural game placement: 4M with a fit, 3NT with their suits stopped, 5m without; the cue of their suit as a game force when the strain is open. **Bds 14, 36** (unlimited 3NT instead of a forcing cue). | Natural slam calls: 6NT/7NT on the count, quantitative 4NT opposite a limited NT, the forcing raise that agrees a suit before keycard (fit vs agreement, Rick 10-02). **Bd 54** (6NT over the contested 2NT), **bd 60** (3H agreeing, then keycard). |
| **Tier: the choice (top-down, reads a primitive)** | `we.compete(x)` in a `compete` scope over every contested position, enforced after shadow mode: act removes the pass where a natural call admits the hand. LoTT as the level. (Bd 49 N, 5H over their 5D, is the game tier's: `we.compete` at game level.) | `we.game(x) is try` → the cheapest natural invitation; the captain invites, the limited hand accepts or declines. A try with no room below game resolves by the game tier. | `we.game(x) is bid` → place; strain by fit, then stoppers in their suits, then 5m; when the strain is open and the side may be past game, force (cue). `we.compete` at game level for their bid over our game. **Bd 49 S** (4H). | `we.worth_ask/yes/try` by the captain (`may_start_slam`): keycard if a suit is agreed, agree first if the fit is private, quantitative if partner is a limited NT, cue/control bid otherwise. No `!they.bid` gate. **Bds 54, 60, 14, 36** via the natural row. |

The bottom row is the new layer; the top two rows exist today and grow
the missing cells. Between the first two rows runs the §3.3 line: where
a convention declares itself `off`, its cell hands the auction to the
natural cell below it (transfers off over 1NT (2D): natural 2H to
play; 2/1 off over an overcall: 2C forcing one round). A tier rule is always the **natural** meaning of the
call (its `shows`) chosen by the **tier's** gate (its `when`); it never
invents a meaning.

## 5. Reading

A tier's call must be readable by partner, who reads by the same rules,
and by a foreign partner (Brill, BBA, a student), who reads by his own
system's natural meanings. Three rules make that hold.

**5.1 A tier rule borrows its meaning.** Its `shows` is a define from the
natural module for that call at that kind of position (`nat_overcall(x)`,
`nat_raise(x)`, `nat_nt(range)`, `nat_cue_gf(x)`), the same define the
natural rule uses. Its gate is a hand-dependent `when` that reads the
primitive, OR-ed with `gate_reader` (`bare(C), !bare(C)`, as
slam-entry.bid and game-force.bid already do), so the gate restricts what
**we choose** and never what partner **reads** (pack #326: the
v0.27.0 release check found that captaincy gates written as public
`when`s made partner's 4NT "(no rule)", while self-play had scored the
breakage as −7, neutral). A tier rule with a public gate is refused in
review; `rbb bid check` could flag a `when` in a `kind judgement` module
that reads a hand-dependent primitive without `gate_reader` (a cheap lint,
Phase 1).

**5.2 The natural default reading, below every real rule.** A system
module, `rules/base/contested-defaults.bid` (the tiers go to
`rules/judgment/`, Rick 12-30; this is the natural system's), holds the
natural reading of each kind of call in contested auctions where no rule
maps it, as reading-only rules (`when read_only`, the rkcb-1430.bid:321
device) at priority −45, just above silence (−50):

| call | default reading (to be sourced in the module's notes) |
|---|---|
| a new suit, not a jump | natural, 5+ (4+ for a one-level response), forcing one round when the caller is unlimited and partner has not limited, else not |
| a jump in a new suit | natural, 6+, invitational (weak by the card's jump-shift setting) |
| a raise of partner's suit | 3+ (4+ for a raise of an overcall or a one-level opening at the three level) and the values for the level |
| the rebid of one's own suit | 6+ (Rick 10-16: 1M then M is 6+) |
| notrump | natural, a stopper in **their** suits (Rick 10-16/12-20); the range from the strength band at that level |
| the cue of their suit | game force or a limit raise of partner's suit (the card's support-cue setting), no meaning about their suit |
| double | by the hierarchy: takeout when they have bid and raised and we have no fit; penalty once partner has limited or passed for penalty, once our fit is found, or at the four level over our game; otherwise takeout of the unbid suits |
| pass | not forcing unless `pass_forcing` (§6.2) |

Two properties matter. A lower-priority rule does **not widen** a call
that a higher rule reads (CONTRACT.md, "How a call is chosen"), so the
defaults change no existing reading; they only give a reading where
there was none. And the tier's own rules use the same defines, so the
tier's choice and the default reading are the same meaning: whether
partner reads our call by the tier rule or by the default, he learns the
same thing.

**5.3 No tier rule on a call a higher rule means differently.** The
JUDGMENT-LAYER §4 trap: partner reads the highest-priority rule for a
call, so a tier 3NT under a sequence 3NT reads as the sequence's. The
discipline stays (Rick 09-30: discipline and a count, no engine change),
checked three ways: `compare`'s "calls read as a higher rule than chose
them" must not rise; `bid rules --batch` over the gap scan's positions
lists, per tier call, the rule that reads it; and **a foreign-partner
replay** for every phase that adds or gates calls: compare's replay of
BBA's auctions (our reading of BBA's calls) and `match.py --a rusty --b
brill:url=local` mixed partnerships (`brill_partner_gaps.py`), because
self-play cannot see a reading break.

**Placement calls get their tops from the tiers.** The slam tier's calls
at a position sit **above** that position's natural placing calls, so a
3NT "13+" there denies the slam hand by negative inference (§6). That is
BIDDING-MODEL §3.2 made systematic: every natural game placement has a
stronger alternative at the same position, and partner's reading gets the
top for free.

## 6. Priorities

The bands of CONTRACT.md Part 2 stay; the tiers take defined places in
them.

| band | layer | change |
|---|---|---|
| +1 … +20 | dialogue overrides; Q&A answers | none |
| 0 … −2 | sequence rules: descriptive and forcing calls, convention follow-ups | none; convention follow-ups outrank natural ones as today |
| **−3** | **slam tier** (asks, agreeing raises, quantitative 4NT, 6NT) | new: above the natural placing calls (below), below every descriptive or forcing call (the "go slow" ruling, 12-17: a forcing descriptive call is still preferred while the fit is unknown) |
| −4 … −9 | **natural placing calls** (game "13+", "game values", sign-offs) and the **game tier** | the placing calls of sequence rules that today sit at 0 … +2 with no top move here (bds 14, 22, 36, 54); measured per family |
| −10 … −15 | **mid tier** (invitations), **low tier** (compete, balance, rescue) | LoTT stays at −4 until the low tier replaces it (§7) |
| −16 … −45 | keep-alive sign-offs in a force; natural defaults (−45) | base.bid / game-force fallbacks fold into the game tier |
| ≤ −50 | silence | the −20 silence passes move here, measured (JUDGMENT-LAYER Phase 0 found the move changes 20 calls; it is a rule change of its own) |

**Decided (Rick, 2026-12-30): the slam tier sits above placements but below
descriptions.** Why: over-3nt.notes.md's warning (a slam entry "for every
uncontested position below game" overrode the notrump modules' own slam
counting, −11,422 par) is about overriding modules' descriptive calls
and convention routes. The slam tier here outranks only placing calls,
never a description, and stays out of convention-owned positions
(`!we.convention_live`).

The mid tier sits below the placing calls, so a placing call must read
the game primitive (`we.game(x) is bid`, not "18+"): a hand whose aim is
an invitation then never qualifies for the placement and falls through
to the mid tier's invitation (bd 22: 3NT "18+" today, 3H by the tier).

Judged passes and silent passes stay distinct (JUDGMENT-LAYER §4): a
module's "Minimum: no game" is a mid/game-tier stop and belongs at −9;
"No further bid" is silence.

## 7. What moves where

### 7.1 Folded into a tier (redundant once the tier exists)

| today | becomes | why |
|---|---|---|
| total-tricks.bid (4 rules), compete-fit.bid | the low tier: one `compete` scope over contested positions, LoTT as `safe_level`, `we.compete` deciding act/stop/double | they are the low tier's two existing pieces, each with its own gate |
| advances.bid :876/:885, after-interference.bid :1232/:1238, base.bid :193 "No further bid" | one silence rule per side at ≤ −50, with no `me.last=P` condition | bds 11, 49, 57 had no rule because the silence needed a pass in the history |
| game-force.bid (b) placements (−34 … −37) and its −70 fallback; base.bid :272 (−38 … −41); slam-catch.bid's game in the agreed major | the game tier, without `rho.last=P` / `!they.bid`, with their suits' stoppers for 3NT | three copies of "place the game", two of them uncontested only |
| responder-rebids.bid's NT ladder (:699) and its contested block (≈:1860-1910), over-3nt.bid's 6NT and quantitative 4NT | one NT placement keyed on partner's limited NT range and `we.trump is none`, regardless of `they.bid`: game tier (25), slam tier (quantitative/6NT on `we.place` or the calibrated 32/34) | the same decision in three places, the contested copy behind |
| after-interference.bid's 3NT "13+" (:228, :558) and "18+" (:1239) | natural notrump with a top (the game tier's band) plus the cue as the forcing route | an unlimited placement is the slam-after-interference loss |
| responder-rebids.bid's contested fast-arrival 4H (:1907) | the game tier's 4H with a top; the slam tier's agreeing 3H above it | bd 60 |
| `sets ask=signoff` on descriptive rebids inside a game force (rebids.bid:1345 and kin) | a limit (the hand's range), no question | a pending "sign-off" question shuts every tier's `!asked` gate (bd 60) |

The bottom-up rules that **describe** stay where they are: after-
interference's negative doubles, free bids and cue raises are the natural
system's contested meanings, not judgment.

### 7.2 What conventions keep, and what they must add

Conventions keep their artificial calls, their answers and their slam
protocols. Each convention module adds its **`competition` declarations**
(§3.3) and, where one says `modified`, the interference rules (the
pattern `<convention auction> (their call)`): the meaning of X/XX/P and
the completion of an interrupted ask. The Cup's
list: minor-transfers.bid over their call after the 2NT transfer (bd 57);
responsive-doubles.bid's rebid of a six-card suit (bd 59); the weak jump
overcall doubled is natural-system (advances), not a convention. The
corpus's list is longer and comes first by count (§2.2): Stayman and
Jacoby transfers interrupted (`1NT P 2C 2D/2H/2S/3D/X`, `1NT P 2D X/2S/3S`,
about 140 of the 491 no-rule boards), where the opener needs "pass,
double, or complete the ask" rules. A sweep
like conv_priority_sweep.py, over each convention's `after` positions with
an opponent's bid inserted after each of our calls, lists the missing
sections (Phase 2).

### 7.3 Example: pack PR #394 (slam after a contested 2NT rebid)

#394 (merged 2026-12-30, bridge-common-conventions `9508f24`) fixes bd 54 by copying the
uncontested catch-all's 6NT and quantitative 4NT into the contested 2NT
block at −4, capping the contested 3NT at 31, and letting the over-NT
Gerber 4C follow `1x P 1y (1z|2z) 2N P`. It is the right fix for today's
structure, and it shows the pattern this design removes: a second copy of
a decision because the first copy's context says `!they.bid`.

**Decided (Rick, 2026-12-30): #394 merged as it is.** Its 8 `.test`
cases stay, and in Phase 4 both blocks are replaced with the one NT placement of §7.1; the
cases become the slam tier's tests unchanged (bd 54 bids 6NT, a minimum
raise still bids 3NT, Gerber, opener's replies). Why: it fixes a real
loss now, carries no reading risk (its calls are the uncontested ones'),
and its tests are exactly what the fold must keep passing.

## 8. Measuring

**8.1 The gap scan, weighted by positions reached.** For every position
our side reaches (corpus `compare --json` auctions, the 100k random set,
Brill dailies, the Cup matches), ask `call --batch --json` and record:
the chosen rule's kind (convention / natural / tier / silence / no rule),
the aim (§3.1: each primitive's answer, from the new trace), whether the
position is contested, and who owns it. A **gap** is a position where:
- no rule applies (live auction), or
- silence or a catch-all pass is chosen while a tier's primitive says act
  (`we.compete is act`, `we.game is bid|try`, slam worth try/ask/yes), or
- a placing call with no top is chosen while the slam tier says try/ask,
- or the tier says act but **no call admits the hand** (a vocabulary
  gap: bd 39 E, where `act` would find no overcall whose `shows` fits
  8 HCP and seven spades).

Each gap is weighted by how often the position is reached (memory "Gap
scan by position", 12-13), and confirmed where the deal is known: the
board's DD table says the side made a higher contract than it reached
(`compare --par-all`'s `ours_class`: short of game / slam, did not
compete). The Cup's 51 catch-all passes in 119 contested calls are the
first sample.

Tools: a new `probes/tools/tier_gap_scan.py` over `compare --json`
(positions), `call --batch --json` (choices and the aim trace) and
`bid rules --batch` (which rule reads each call); `conv_priority_sweep.py
--check` for ownership; `explain-auction --json` for the readings.

**8.1a Phase 0 baseline (2026-12-30/31).** Measured in
docs/rule-tiers-baseline.md, for the four inputs. Contested gaps
(confirmed): corpus half sample (25 boards a scenario, 86,185 positions)
23,828 (2,409); 5,000 random deals sampled from the 100k (seed 20261231,
49,884 positions, MP) 12,615 (2,006); Brill dailies, 84 days and four
event types (6,550 positions) 1,339 (90); Cup R32 217 (52). "No rule in a
live auction": 244, 75, 57 and 4. The full 50-board corpus scan was not run
(no whole-corpus compare at main; cost over the 4 h allowed). The halving
target of 8.3 is read against these confirmed counts.

**8.2 Judging a change** (CLAUDE.md, "Judging a change"):
- low tier, competitive calls: the **bidding side's own contract errors,
  p-weighted** (`errors_diff.py`, `rbb adopt`), doubling errors beside;
  doubles by their **doubling** errors; thresholds on doubles from DD
  feature studies, not by eye;
- mid, game and slam tiers: contract errors and distance from par;
- targeted sets: `rbb select` deals that reach the touched positions
  (about 2,000, paired main vs variant; memory "Targeted tests"), not
  hours-long random runs per change; the 100k batch at phase ends;
- halves agree; par decides, BBA teaches;
- foreign-partner check (§5.3) for any phase that adds or gates calls;
- `brill_replay.py --cards` on the dailies and the Cup boards (local
  Brill) for the real-opponent view.

**8.3 Done looks like:**
- the test set (§1) passes as `.test` cases, one per position, in the
  modules that own them;
- `compare` "no rule in a live auction" from 491 (`--limit 50`, rules
  74) to zero, contested positions included;
- the scan's gap count on contested positions of our own auctions at
  most half its Phase 0 baseline, weighted by visits, with the acting
  side's contract errors better on both halves;
- "calls read as a higher rule" and conv_priority_sweep no worse;
- the Cup proportion (51 of 119) re-measured on the Lundi boards and on
  a fresh Brill daily sample.

## 9. Phased plan

Estimates in Claude hours, lean (memory: actuals ran about 10% of day
estimates). Opus for each phase's design note and the reading review;
Sonnet for the rules, tests and tools. Each phase: `.test` cases, notes
with Sources, the yardsticks in §8.2.

| phase | what | test-set boards | hours |
|---|---|---|---|
| **0. Baseline** | `we.aim` and each primitive's answer in `call --json` and the knowledge view (Rust, trace only); `tier_gap_scan.py`; baseline on corpus, 100k, dailies, the Cup | all, as the baseline | 3-4 |
| **1. Readings** | the natural default-reading module (§5.2) with sourced notes; one silence per side at ≤ −50 (measured); the `gate_reader` lint; `rules/judgment/` created (#394 already merged) | 11, 49 (no rule → silence at worst) | 4-6 |
| **1b. Competition declarations** (§3.3) | (a) inventory: every convention module (103) and the system modules with conventional parts (2/1, the NT system), each with its implicit behaviour today (`(P)` slots, `!they.bid` gates, `systems on`, card params, written interference blocks), as a table in the pack; (b) the `competition` header (grammar, `on` matching through the declared call, `we.convention_live` from the declarations, the `bid check` lint, a language bump); (c) the declarations, family by family, with a `.test` case per line, and the natural positions each `off` hands over (1NT (2D) 2H, 1H (1S) 2C); the interference rules where `modified` (Stayman and transfers interrupted, the top of compare's 491 no-rule list; minor transfers, bd 57; responsive doubles, bd 59; plain Jacoby 2NT) | 57, 59 | 14-21 |
| **2. Low tier** | `we.compete` enforced over contested positions, shadow mode first (Rick 12-30); natural calls for the vocabulary gaps (advance of a doubled weak jump overcall, raise of an overcall over their raise, takeout X of a raised weak 2C, a light overcall of their weak 2C once Q6 is ruled, the overcall after `1x P 2y`, balancing after `1x P 1y P P`) | 18, 16, 39, 57 E, 59 E | 5-7 |
| **3. Mid and game tiers** | game tier without `rho.last=P` / `!they.bid`, stoppers in their suits; contested placing calls read `we.game`; the try with no room resolved; invitations after a forced answer | 22, 49 | 6-8 |
| **4. Slam tier** | drop `!they.bid` from over-3nt, the rkcb private-fit routes and Blackwood, and extend the contested keycard route (rkcb-1430:236) to minors (Rick 12-20), with DOPI/ROPI answers; no `ask=signoff` on descriptions in a game force; the cue of their suit as the GF route; agree-then-ask for private fits; tops on placing calls (priority moves of §6) family by family; the NT placement fold (#394's blocks); convention hand-offs (inverted minors) | 54, 60, 14, 36, 28 | 8-11 |
| **5. Fold and prune** | retire the redundant copies of §7.1; CONTRACT.md bands and PRIMITIVES.md updated; final scan and 100k batch; notes | all | 4-6 |
| | | **total** | **44-63** |

The 1b estimate: inventory 2-3 h (a script over the pack plus `bid rules`
at each convention's positions with an opponent's call inserted), the
header and its checks 4-6 h (Rust, Sonnet; Opus reviews the `on`
matching), the declarations and tests 8-12 h (about 110 modules, most
`off` or a one-line `on`; the `modified` ones are the work).

Order: 0 first (it is the yardstick), then 1 and 1b (readings and owners
before calls; 1b can run beside 1), then 2, 3, 4 by loss in the Cup (−71 low/convention, then the slam −52,
but game before slam because the slam tier's tops need the game tier's
band). Phases 2-4 each split into family PRs.

## 10. Open questions for Rick

None open: all answered 2026-12-30 and 2026-12-31 (§0a).

## Sources

- **Rick's rulings** this design follows: the tiers and the
  convention/natural axis (2026-12-30, the request for this note); his
  answers on PR #267 and each convention declaring its competition
  behaviour, with the transfer, Texas, 2/1, modified Jacoby 2NT and
  mini-roman examples (2026-12-30, §0a); a
  convention's follow-ups outrank generic rules (12-14); judgment in
  primitives, rules read words (12-09, 12-12); captain is the partner of
  the first to limit, a limited hand never moves to slam (11-25, 12-20),
  rules by role (12-20); keycard in competition (12-20); forces from
  structure and the game-placement fallback (11-27, 12-17); go slow in a
  2/1 game force (12-17); the NT bidder promises a stopper in their suits
  (10-16, 12-20); 1M then M is 6+ (10-16); fit vs agreement (10-02);
  gates restrict choosing, never reading (pack #326, v0.27.0); doubles by
  DD studies and the competitive yardstick (CLAUDE.md, "Judging a
  change"); gap scans weighted by positions reached (12-13).
- **Evidence:** the Brill Cup 2026 round-of-32 analysis (session
  scratchpad `cup-matches/report.md`, sections 1 and 3, and its
  `work/out_bgb_m.jsonl` decision traces); `rbb call` / `bid rules` at
  the positions in §1 (rbb 0.33.0, rules 74, Brill-GIB-BBO); the rules-74
  snapshot (`pack/pack.json`, source `51e397a`) for §2.1; `compare --limit
  50 --json` for §2.2; pack origin/main `2ac0a79` for the file:line
  references in §2.3 (rule files unchanged since 51e397a in the lines
  cited).
- **Design lineage:** docs/JUDGMENT-LAYER.md (bands, reading, the
  over-3nt caution), docs/PRIMITIVES.md (§2.4, 2.4a, 5.3-5.6, 6.1-6.2),
  docs/BIDDING-MODEL.md (§2 captaincy, §3.2 tops, §3.15-3.16),
  docs/CONTRACT.md ("How a call is chosen", Part 2 bands).
- **Bridge practice:** the Law of Total Tricks (Larry Cohen, *To Bid or
  Not to Bid*, 1992); the natural default meanings in §5.2 and the
  double hierarchy are standard practice, not yet cited; the module that
  implements them cites its sources in its notes.
