# KK Relay: design for building it

Design note, 2026-12-16. Rick's answers to the eight open questions are
folded in (section 9, "Rulings 12-16"); steps 1-3 of section 8 (no engine
change) are being built, the engine steps are not. Section 10 details
gap E1 (the relay answer function) for its implementation; section 11
(2026-12-17) designs the Grammy and Two-to-Go tracks.

**Ruling (Rick, 2026-12-16).** KK Relay is built whether or not the A/B
shows a gain: it is a card option Rick wants to practise. The self A/B
and the grand-shape count (section 7) inform; they never block. There is
no trick-counter gate: placement at the end of the relay uses today's
slam functions, through a hook the counter plugs into later (section 6).

**What it proposes.** The shape relays are rules, generated in the pack
from a coding table written in our own words (section 4). The answers
after the shape (the control ask, denial cue bids and the queen, jack and
singleton-king scans) are one engine primitive, an answer function the
teller evaluates on his hand and the asker reads back by filtering the
honour set, so a handful of generic rules cover every position
(section 3). Captaincy is set by the relay, not by width. The engine's
gaps are listed in section 3, with the language bump they need.

**Read with:** the slam reveal inventory
(`bcc-worktrees/slam-reveal-inventory/docs/slam-reveal-inventory.md`,
section 1 maps the book stage by stage), docs/TRICK-COUNTER.md (sections
3, 8, 11.3), docs/PRIMITIVES.md (2.4 captain, 4 controls, 5.3-5.4 slam
odds and worth, 8 knowledge), docs/JUDGMENT-TOOLS.md 1.1a (grey at a
relay end), docs/BIDDING-MODEL.md 2 (captaincy), docs/CONTRACT.md and
LANGUAGE.md §5 (`step(n skip ...)`), docs/precision-asking-bids.md
(the honour-set features the asking bids already feed),
docs/slam-bench/SCORER.md (levels L4, L5, L6).

**Copyright.** Karen McCallum and Kit Woolsey, *KK Relay* (Bridge
Winners Press, 2021), Rick's private copy, read in place. This note cites
chapter and printed page only. Every description and table below is our
own wording and layout of the system's facts; nothing is quoted and no
example hand is used. The same holds for the pack's notes, `.test` hands
(our own, dealt or written for the purpose) and commit messages. Book
terms used here as labels are relay jargon or convention names
(asker, teller, zoom, super-positive, pivot); the rest is renamed.

---

## 1. The system as mapped

Terms: the **asker** is the 1♣ opener, who relays; the **teller** is the
responder, who describes. A **control** is an ace (2) or a king (1); a
singleton king does not count (Ch. 13, p. 189). A **step** is the n-th
cheapest call above the relay.

### 1.1 Opening and first response (Ch. 4, pp. 21-27; Ch. 5, pp. 29, 37-39)

The 1♣ opening is the card's strong club (SMP's, unchanged). The book's
responses replace SMP's:

| Response | Hand |
|---|---|
| 1♦ | 0-8, any |
| 1♥ | 9+, not balanced; four or more spades (also the three-suiters short in a minor) |
| 1♠ | 9+, not balanced; four or more hearts, fewer than four spades |
| 1NT | 9+, not balanced; five or more clubs and no four-card major (also the three-suiters short in a major) |
| 2♣ | 9+, not balanced; five or more diamonds, no four-card major, fewer than five clubs |
| 2♦ | balanced (4333 or 4432), 9-11, or 15+ with four or more controls |
| 2♥ | free: the optional solid-suit sequence (Ch. 16, pp. 367-369), off in v1 |
| 2♠ and up | balanced 12-14, already one step into the balanced expansion (p. 37) |

"Not balanced" means a five-card suit or a 4441; a singleton is not
promised (Introduction, p. vi). The first suit shown follows a fixed
order, majors before minors and spades before hearts, whatever the
lengths; clubs come before diamonds when both are five (pp. 23-24). A
balanced 15+ with three controls responds as 12-14 and bids again over a
sign-off (p. 168). The positive has no control floor (p. vi note, p. 239).

Hand types (p. 21; summary p. 133): balanced; one-suiter (one 5+ suit,
no second four); short two-suiter (5+ and exactly 4); long two-suiter
(5-5, 6-5); three-suiter (4441, 5440). Patterns with an eight-card suit,
and 7-5 or 6-6 two-suiters, are left out: the teller shows the nearest
pattern the structure has instead (p. 12).

### 1.2 The shape tree (Ch. 5-10; summary Ch. 10, pp. 133-141)

The asker's relay is always the next call up; the teller's answers narrow the
type, then the second suit, then where the shortness is, then the exact
pattern. The tree is built from a few node kinds that recur with every
suit, which is what makes a coding table (section 4) possible. Our
layout:

| Node kind | Answers, cheapest first | Pages |
|---|---|---|
| **Type after a first suit** (after 1♥, 1♠, 1NT, 2♣ and one relay) | the second suit or hand type, cheapest steps; then one-suiters always from 2♠ up, whatever the relay level | 134-138, 25-26 |
| **Two-suit subtype** (after the second suit and a relay) | a four-card major shown first with a longer second suit (at 2♥); long two-suiter (at 2♠); short two-suiter with the longer suit first, which goes straight on to the shortness (2NT up) | 135-136 |
| **One-suiter shortness** | high; middle; equal; low (low joins the exact pattern at once). The high step also carries the 6-3-2-2 hands whose top side suit is the doubleton | 136-137 |
| **Two- and three-suiter shortness** | high; equal; low (low joins the exact pattern) | 135, 137 |
| **Exact pattern** (the expansion) | the generic patterns of the type in frequency order, the commonest first; where two side suits differ in length, their rank order says which is which | 134-137 |
| **Balanced** | two fours of one colour (or 4333 with a four-card major); two fours of one rank; 4333 with a four-card minor; two fours of the mixed kind, the doubleton bid as itself (clubs as 3NT) | 139 |
| **Three-suiter** | entered from 1♥ (short minor) or 1NT (short major): high short; the 4441 with a singleton honour (A, K or Q) in either short-suit position; low short | 134, 138 |

The commonest exact patterns per type are where the expansion starts,
usually at 3♦ (3♥ for the long two-suiters): 5332, 5431, 5521, 4441
(the pivot points, p. 141, p. 373). The final shape call is 3♥ or lower
for most hands and reaches 4♣ only for a few extreme patterns
(pp. 12-13, 141). The shape phase never passes 3NT; a shape still open
there stays open and the asker moves on to controls (p. 377).

### 1.3 End of the line, zoom and super-positive (Ch. 12, pp. 161-174)

The **end of the line** is the highest call of an exact-pattern node.
Steps above it are free, so the teller **zooms**: the top shape call
shows the shape and 0-2 controls, and the next call up shows the same
shape with three or more controls (pp. 162-164). Rules:

- Below 3NT a zoom may land on 3NT only without a **super-positive**:
  four controls with at least 13 HCP, or five controls whatever the
  HCP (p. 165). A
  super-positive bids past 3NT, showing the shape and its exact control
  count, so that 3NT cannot be passed (pp. 165-167).
- When the end of the line is 3NT, the shape is passable there; a
  super-positive bids past it with the count (pp. 169-170).
- When the end of the line is 4♣, it stays the end: nothing zooms past
  it, and a super-positive holding the 3NT pattern shows its count from the step
  above 4♣ (pp. 170-172).
- Balanced 15+ never bids a passable 3NT: it goes past it with the
  count, starting at four (p. 168).

The teller therefore knows his shape-showing calls and their limit; the
asker knows after every call whether 3NT can still be passed.

### 1.4 After the shape: the asker's menu (Ch. 13, pp. 189-199; Ch. 15)

With the shape known and controls not yet shown (pp. 189, 196-198):

| Asker's call | Meaning |
|---|---|
| 3NT | to play, always |
| next step (skipping 3NT) | **control ask** |
| 4♦, while the teller's previous call is no higher than 3NT | puppet to 4♥, to sign off at the next turn (4♥ by passing) |
| 4♥ up to 5♦, with the 4♦ puppet available | natural slam try in that strain; the teller accepts by answering as to keycard Blackwood, with an extra step for extras in a major (p. 199) |
| 4♣, when the shape ended at 3♥ or below (so 4♣ is free) | puppet to 4♦, then a keycard ask in one of the teller's suits by length, ties to the lower suit (the book's Mulberry variant, pp. 196-197) |
| any game, over a 4♣ shape call | sign-off (p. 189) |

Options for later (Ch. 15): the **weak relay** (with the shape finished
at 3♦ or lower, skipping the control ask step asks only "super-positive
or not", pp. 318-320); **skip a step** (a control ask one step early, which gives
up the last shape detail, pp. 330-331); relay breaks in general
(p. 330). The asker must check before each relay that the worst answer,
the one a step under his intended sign-off, still lets him stop
(pp. 193-194, 226).

### 1.5 The control ask (Ch. 13, pp. 189-192)

Steps: 0-2, 3, 4, 5, ... controls (p. 190). When a zoom has already set
a floor (3+), the steps start from it (p. 190). After an equal-short
short two-suiter (5422 assumed), the 4♣ step is reserved for the 7-4-1-1
hand and the counts above it skip it (p. 191). A bare singleton king
never counts.

### 1.6 Denial cue bids and the scans (Ch. 14, pp. 225-255)

Once the count is known, the asker's next step starts **denial cue
bids** (DCB). The teller goes through items in a fixed order and bids
the step of the first item he must answer "no": step k means k − 1
yeses, then a no (pp. 228-230). Items, in order:

1. **Aces and kings**, suit by suit from the longest (equal lengths: the
   higher suit first, p. 229). Yes = exactly one of the ace and king; no
   = neither or both. Singletons and the shortest suit are left out;
   with a singleton or void only the two longest suits take part, and the
   third is inferred from the count (pp. 231-236, 380).
2. **Queens**, again from the longest suit, every suit but a singleton
   (p. 237).
3. **Jacks**, the same way (p. 238).
4. **The singleton king**, when there is a singleton: step 1 no, step 2
   yes, nothing beyond (pp. 239, 254).

Shortcuts and special cases:

- Once every control he holds has been shown by yeses, the teller moves
  straight on to the queens, as if asked (pp. 240-241). DCB itself is
  never answered unasked (p. 381).
- After a 0-2 answer, the first DCB step shows exactly one control, and a
  two-control hand starts its answers one step up (p. 239).
- The asker's next step relays through 6♠; every other call places the
  contract (pp. 228, 378). A game or slam bid in a suit the teller has
  shown six or more of is to play, and the relay slides one step up over
  it (pp. 225-228). The teller's highest call is 7♣ (p. 378). The calls
  the asker may pass are listed on p. 379.
- Over a sign-off that follows the control answer the teller passes,
  unless his own cards and the asker's sequence together say the
  controls for slam are there; bidding on, he answers in keycards
  (p. 227).
- **The 4NT queen shortcut** (ETQ in the book): after an actual control
  ask answered at the four level with four or more controls, by a teller
  who is not balanced, and with 4NT not itself the DCB step, 4NT goes
  straight to the queen scan (pp. 313-317).

At the end of a full relay the asker knows the exact pattern, every ace
and king, the queens and jacks of every suit of two or more, and a
singleton king if the last scan was reached. Unknown: tens and spot
cards, a bare queen or jack (inventory section 1, "The finest
state"). This is the benchmark's **L5** (SCORER.md: every A, K, Q, J
placed), with the singleton Q/J and possibly a singleton K as the
exceptions.

### 1.7 Interference (Ch. 20, p. 610)

The book covers only an overcall of the 1♣ opening: over a double or 1♦
the responses are unchanged from 1♥ up; over 1♥ the structure can slide
one step; over 1♠ and higher it suggests natural bidding. It says
nothing of interference later in the relay. Our choices are in section
4.4.

### 1.8 Other tracks (Ch. 20, pp. 593-614)

- **Two-to-Go** (pp. 594-596): over a **Precision 2♣ opening** (six or
  more clubs, 10-15), 2♦ is a game-forcing relay. One-suiters reuse the
  1NT-clubs one-suiter structure, with 5332 impossible so the
  expansions drop one step; a hand with a second suit begins at 2♥,
  then names it by rank (high, middle, equal, low), then shortness.
  Other responses are natural and not forcing.
- **Grammy** (pp. 597-605): over 1♥ or 1♠, 2♣ is a game-forcing relay.
  Opener's first answer gives the type (2♦ for the short two-suiters
  and the three-suiters, 2♥ the long two-suiters, 2♠ up the one-suiters,
  coded as over 1♣), then the second suit by rank, then shortness, each
  answer two steps above its place in the 1♣ structure, then the exact
  pattern. After the shape, four of opener's major is to play, never a
  relay, and with opener's hand capped by the strong club the
  responder's sign-offs stand (p. 601).
- Both tracks are designed in section 11.
- Relays after a semi-positive or double negative, a weak notrump, a 1NT
  rebid, opener's 2♦ or 2♣ rebid and a 1♦ opening (pp. 606-614): out of
  scope.

**Correction for the pack.** `two_to_go/convention.toml` says "a strong
2♣ opening". The book's Two-to-Go is over the Precision 2♣ (6+ clubs,
10-15, p. 594). Fix the summary in the first pack PR.

---

## 2. Mapping onto what exists

| Piece | Mechanism | Status |
|---|---|---|
| 1♣ opening, 1♦ negative | `precision-1c-opening.bid`, `precision-1c-responses.bid` (pack) | exists; responses gated off when `kk_relay` is on |
| Responses and the shape tree | literal `after` contexts on named auction patterns (LANGUAGE.md §3), one per node, generated (section 4) | language exists; rules new |
| Step answers | literal calls in the generated rules; `step(n skip ...)` (language 5) for the asker's relays over a reserved 3NT or a teller's 6+ suit | exists |
| Exact lengths | each shape answer's `shows` (exact patterns as disjunctions narrowed branch by branch, PRIMITIVES 8) into `SeatKnowledge.len` | exists; the reading check (7.2) confirms |
| Shape-class reading for slam odds | `PartnerView::side` and `read_lengths` (slam.rs) | exists; `read_lengths` built, not adopted (see 6.3) |
| KK control count (no bare king) | new term `relay.controls` | **gap E2** |
| Control ask, DCB, scans, shortcuts | new answer function `relay.answer` and its reading | **gap E1** |
| Honours known by suit | `HonSet` (honours.rs): A, K, Q of every suit, exact | exists for A/K/Q; **jacks gap E3** |
| Where the relay is (phase, next item) | side state beside `ask` | **gap E1** |
| Captaincy | `we.captain` (first to limit, PRIMITIVES 2.4) | **gap E4**: neither hand limits in a KK auction |
| Room for the worst answer | new term `relay.room(<call>)` | **gap E5** |
| Asks and answers state | `sets ask=kind(...)`, `asked`, `answered`; the relay asks `sets relay=...` (section 10.3), which sets an ask of kind `relay` | `ask` exists; `relay=` is **gap E1** |
| Keycards, trump queen from the honours | `partner.keycards(x)`, `partner.has(Q,x)`, slam view's `q` | exists |
| Placement | `we.slam`, `we.grand`, `we.worth_*`, `we.game` | exists; the counter switch `tuning.slam.odds` planned (TRICK-COUNTER 3) |
| Card fields | `bidding_conventions/kk_relay` (`control_ask`, `denial_cuebids`), `grammy`, `two_to_go` | exist, off, read by no rule (checked: `rbb bid rules -a "1C P 1H P"` on Standard-Modern-Precision lists the same 46 rules with each set on) |

---

## 3. Engine gaps

Each is small; together they need **rule language 10** (new terms and a
new `sets` key: an older engine must refuse a pack that uses them with
"a newer engine is needed", CONTRACT.md).

### E1. The relay answer function (`rbb_engine::relay`, new)

Everything after the shape is mechanical: the teller's call is a
function of his cards and the public state. So the engine owns it once,
and the rules only name the steps.

- **State** (per side, in `Position::sides` beside the ask): the relay
  phase (`controls`, `ak`, `queens`, `jacks`, `singleton_king`, `done`),
  the control floor (0, or 3 after a zoom, or the exact count once
  shown), the reserved step (the 7-4-1-1 4♣), and the scan cursor (the
  next item). Set by the asks (`sets ask=kk_ctl`, `kk_dcb`, `kk_q` for the
  4NT shortcut) and advanced after each answer.
- **Items.** From the teller's *shown* exact pattern (public), the shown
  count and the phase: the ordered list of section 1.6, with the pruning
  rules (no singleton, no shortest suit, two suits only with a
  singleton or void) applied. A pattern not yet exact is an error the
  rules never reach (the asks are gated on it).
- **The answer, for the teller.** Walk the items with his hand; the
  first "no" at item k gives step k. The shortcut into the queens
  (every held control already shown) and the 0-2 rule (step 1 = one
  control) are part of the walk. Exposed as the hand term
  `relay.answer` (an int, exact for me).
- **The reading, for the asker.** `partner.relay.answer = k` narrows by
  filtering: keep each holding in his honour set (with his exact
  lengths) whose walk gives k. Because the walk is computed on the
  teller's cards alone, the asker's own deductions (the singleton ace
  found by elimination, the third suit from the count) fall out of the
  filter, his own cards being removed from the set as today
  (`partner.has` "less my own cards").
- **The control ask** uses the same function at phase `controls`:
  step = count − floor + 1 with 0-2 as one step, and the reserved step
  skipped.

Cost: 4,096 holdings (65,536 with jacks) a filter, microseconds.

Detailed in section 10, which revises three points above: the cursor is
not public (the walk is replayed from its start on each holding), the
7-4-1-1 reserved step is written by the generator as literal rules, and
the asks say `sets relay=controls | denial | queens` instead of free ask
kinds.

### E2. `relay.controls`

Aces 2, kings 1, a king in a suit of exactly one card not counted. With
the lengths exact (the only place it is read) it is a constraint over
the honour set alone, so `shows relay.controls >= 3` on a zoom narrows
the set exactly as `controls` does today. The narrowing must apply the
same call's lengths before its honours (a zoom shows both); check that
order in `SeatKnowledge::add_meaning` and add a test.

### E3. Jacks in the honour set

`HonSet` holds A, K, Q (12 cards, 4,096 states, 512 bytes). The jack
scan shows jacks, and the benchmark's L5 places them. Two choices:

- **(a) sixteen cards**: 65,536 states, 8 KB a seat that has a set (most
  never do). Every honour constraint keeps working; `has(J, x)` becomes
  readable for partner; HCP ties tighten (jacks were "at most 4").
- **(b) defer**: v1 still bids and reads the jack scan positionally
  (the cursor moves on, the items are public), but the answers narrow
  nothing about jacks.

Ruling (12-16): **(a), now.** Jacks go into the honour set as the first
engine PR, ahead of the relay answer function, measured by the reading
check (7.2); the jack scan then narrows jacks from its first use.

### E4. Captaincy by agreement

`we.captain` is set by the first hand to limit itself (PRIMITIVES 2.4).
In a KK auction neither does: the 1♣ opener is 16+, the unbalanced
teller 9+ with no top, so the state stays `uncertain` and
slam-entry's `may_start_slam` cannot tell who leads. The relay settles
it by agreement. New `sets captain=me` (on the asker's first relay):
the side state's captain is that hand from then on, as a limit would set
it. The teller, as the described hand, makes no slam move of his own
except the overrides the system defines (the super-positive past 3NT,
balanced 15+, the keycard answer over a sign-off). BIDDING-MODEL 2
already proposes that an ask and its answer can hand the role over; this
is that, made explicit. The gate rule (CHOOSE, never READ) holds: the
key changes who may start a slam move, not how a call is read.

### E5. Room for the worst answer: `relay.room(<call>)`

True when, after any answer partner can still give to the next relay of
the current phase, `<call>` (or a cheaper sign-off in the same strain)
is still a call the asker can make and that is not a relay. Computed from
`partner.relay.answer`'s range over his honour set (E1) and the sign-off
calls of section 1.6 (3NT, the teller's 6+ suit at game or above, the
4♦ puppet while it is on). For the shape phase it is the highest call of
the next node, a fact of the coding table. The asker's relay rules read
it as `relay.room(4{trump})`, `relay.room(5{trump})`.

### E6. The 6+ suit skip

The asker's DCB relay is `step(1 skip <teller's 6+ suit at game and
above>)`. LANGUAGE.md's skip list takes a bound suit variable or
`trump`; add one strain form, `long6` (the teller's suits shown 6+,
bare strain at every level from game up), or bind it with a `define`
the rules already allow. Small; decide in the PR.

### E7. Nothing for the counter

The placement hook (section 6) needs no engine work in this project: it
reads terms that already exist and will switch underneath them.

---

## 4. Rules in the pack

All in `conventions/bidding_conventions/kk_relay/` (bridge-common-conventions),
`kind convention`, `convention bidding_conventions/kk_relay`.

### 4.1 Files

| File | Holds |
|---|---|
| `kk-coding.toml` | our coding table: every node of the positive track, its answers (call, shape class, next node), each with a page cite. Our wording and layout |
| `scripts/gen_kk_relay.py` (pack `scripts/`) | writes the shape rules from the table, per track and per entry (base auction, step offset, impossible patterns dropped) |
| `kk-relay-shape.bid` | generated, committed; a header says so; CI checks it matches the table |
| `kk-relay-responses.bid` | 1♣ responses under KK (section 1.1), gate on SMP's responses |
| `kk-relay-eol.bid` | zooms, super-positives, balanced 15+ (section 1.3), hand-written (they read controls) |
| `kk-relay-asker.bid` | the asker: relay, 3NT, the 4♦ puppet, control ask, natural tries, DCB relays, the 4NT queen shortcut, placement (section 6) |
| `kk-relay-answers.bid` | the teller after the shape: control and DCB answers through `relay.answer` (about ten rules), accepting a slam try, the overrides |
| `kk-relay.test`, `kk-relay.notes.md` | cases (7.1); notes with Sources, deviations, open questions |
| `grammy/`, `two_to_go/` | the same generator, their own tables of differences and entries (P2 of the plan) |

Why generate: the positive track alone has on the order of a hundred
nodes, each a literal auction (the relays are always the cheapest call
during the shape phase, and the one-suiter answers sit at fixed levels),
and the tracks repeat the same nodes at other offsets. A table is
reviewable against the book page by page; the generated `.bid` is what
`rbb bid rules` shows and what the engine reads. Open question 1 asks
Rick whether generated rules are acceptable; the fallback is the same
rules written by hand, one context per node.

### 4.2 Shape of the generated rules

```
define auction kk_pos = 1C:strong_club (P)
  1C:strong_club (X)        # p. 610: unchanged over a double
  1C:strong_club (1D)       # p. 610: unchanged over 1♦

after kk_pos 1H (P) 1S (P)
  1N  "two-suiter ♠ and ♥, or 4-4-4-1 short in a minor"  alert  artificial
      shows S>=4, H>=4, ...
  2C  "second suit ♣"  ...
  ...
  2S  "one-suiter ♠, short in hearts, or six spades with a doubleton heart"  ...
```

Each answer `shows` the class as lengths (exact at the pattern node),
`alert artificial`, `sets forcing=game` implied by the 1♣-positive
context. The asker's relay is one rule per node kind, not per node:

```
when asked kk_shape, kk is on, rho.last = P
  step(1 skip 3N)  "relay"  alert artificial  sets ask=kk_shape
```

(the 3NT skip applies only above 3♠, where 3NT is the asker's to play;
in the shape phase every node ends at 3NT or below except the few 4♣
ends, p. 141). The teller's answers carry the node by their literal
auction, so the relay rule needs no node name.

### 4.3 Gates and priorities

- `kk_relay` on turns off `precision_1c:responses` (strength) for the
  unpassed and passed hand alike, and `asking_bids` (TAB/CAB/Beta) after
  KK positives. `precision-1c-responses.bid` and
  `precision-1c-asking-lh.bid` gain `!kk` in their `when`.
- The relay modules' rules outrank the generic slam and system rules in
  their auctions (Rick, 2026-12-14: a convention's follow-ups outrank).
  Run `probes/tools/conv_priority_sweep.py --only kk_relay` before the
  PR; its `--check` goes in CI with the others.
- Alerts: every relay and answer is alerted (`alerts.toml` entries for
  the 1♣ responses and the relay; the rest by the rules' flags).

### 4.4 Interference (our choices beyond p. 610)

- Over the 1♣ opening: a double or 1♦ changes nothing (book). Over 1♥:
  the structure slides one step (book, optional; card treatment
  `slide_over_1h`, default off, so v1 plays SMP's competitive responses
  there). Over 1♠ and higher: SMP's `vs_interference`.
- **During the relay** (the book is silent): a double of a relay or an
  answer takes no room, so the teller answers as if it had not been made
  (pass is not a step), and the asker's redouble is not part of the
  system in v1. A bid by the opponents ends the relay: both hands bid
  naturally from what is known (the shape so far is still in the
  knowledge), with the asker's double for penalty when the teller's
  shown shape has length in their suit. Ours, recorded as a deviation
  (ruled 12-16: a double is ignored, a bid ends the relay; the
  pass-as-step-1 scheme is not built).

---

## 5. Card fields

Existing (pack, `source = "proposed"`, all off): `bidding_conventions/kk_relay`
with treatments `control_ask` (default true) and `denial_cuebids`
(default true); `bidding_conventions/grammy`; `bidding_conventions/two_to_go`.

Proposed treatments on `kk_relay` (one pack PR, batched with the
`two_to_go` summary fix):

| Treatment | Kind, default | Book |
|---|---|---|
| `weak_relay` | bool, false | Ch. 15, pp. 318-320 |
| `queen_shortcut` | bool, true (the 4NT entry to the queen scan) | Ch. 15, pp. 313-317 |
| `mulberry` | bool, true (4♣ puppet then keycard by length; partial where 4♣ asks for controls) | Ch. 13, pp. 196-198 |
| `jack_scan` | bool, true | Ch. 14, p. 238 |
| `slide_over_1h` | bool, false | Ch. 20, p. 610 |
| `solid_suit` | bool, false (the 2♥ response) | Ch. 16, pp. 367-369 |
| `super_positive` | bool, false until the v1 core is measured (the over-3NT calls of the end of the line) | Ch. 12, pp. 165-174 |

Grammy on a 2/1 card (ruling 6) is an option of the `grammy`
convention, off by default; the book's sign-off rule assumes a limited
opener, so it is only offered where the card says so. Section 11.2 names
it: `grammy:unlimited_opener` (bool, false).

`control_ask = false` or `denial_cuebids = false` stop the relay after
the shape (the asker sets the contract from the shape, with keycard
Blackwood as today): useful for the A/B's decomposition (7.3). The
`.bbsa` map has no key for any of these (BBA plays none of them).

---

## 6. End-of-relay placement and the counter hook

### 6.1 Rules read today's slam functions only

At each asker turn after the shape, `kk-relay-asker.bid` chooses among
place, relay on, and sign off, reading only:

- `we.slam(x)`, `we.grand(x)`, `we.worth_yes(level, x, c)`,
  `we.worth_ask(level, x, c)`, `we.worth_try(level, x, c)` (PRIMITIVES
  5.3-5.4), with `c` = 0 (the teller passes the asker's placing calls,
  p. 379);
- `we.game` for the game decisions (PRIMITIVES 2.4a) and the fit terms
  for the strain;
- `relay.room(...)` (E5) and the phase state.

The order, in our words: place a grand when it is worth bidding; place
a small slam when it is worth bidding and a grand cannot become so on
any answer; relay on when some answer can still change the decision and
the worst answer leaves room for the contract the current knowledge
prefers; otherwise sign off at the best game (3NT or the 4♦ puppet when
available, else the game in the strain). "Some answer can change the
decision" is `we.worth_ask` or `we.worth_try` true at level 6 or 7,
which is what those terms mean today.

Strain: the longest combined fit, a major first at equal length, the
teller's 6+ suit first among equals; 3NT when no fit of eight and the
shape shows no unstopped suit opposite the asker's (the shape is exact).
Strain choice is the counter's job later (TRICK-COUNTER ruling 3);
until then this is a rule-level choice, recorded in the notes.

### 6.2 The hook: nothing in the rules changes when the counter lands

- `we.slam` and `we.grand` move to the counter behind
  `tuning.slam.odds = table | counter` (TRICK-COUNTER section 3), with
  the same names. KK's rules keep reading the terms.
- The counter samples partner from `grey::HandRanges::from_knowledge`
  (lengths, HCP, the honour set, keycards, the queen). After a relay
  those are exact lengths and placed honours, so the counter sees L5
  (L5 minus jacks until E3), the level it is built to read
  (SCORER.md L5, L6). The table sees only what `PartnerView` keeps
  (trump length, points, the queen, the shortness classes, keycards):
  most of the relay's information is invisible to it, which is why the
  hook matters.
- `we.worth_ask` becomes the value of the *next relay* under the
  counter (TRICK-COUNTER 3, "worth from the samples": split the samples
  by the answer partner would give, best level per answer, compare with
  the best now). With E1 the split is `relay.answer` over the samples,
  so the relay's next question is priced exactly. Proposal: add the ask
  kind as an optional argument, `we.worth_ask(level, x, c, kk_dcb)`;
  with the table it reads as today, with the counter it splits by the
  relay answer. That is the one term change, and it is additive.
- The strain menu (`T.L6.<mode>.X`) becomes `we.best_strain` when built;
  the placement rule reads it when it exists (a `define` in the asker
  file is the single place to change).

### 6.3 `read_lengths`

With exact lengths the shortness class is settled, so `read_lengths`
off and on read the same except at equal trump length (shortness
points). Leave it at the engine's default; the A/B records which it ran
under.

---

## 7. Evaluation

The A/B and the grand count inform; they never block (Rick 12-16).

### 7.1 `.test` plan (pack, runs in its CI)

Our own hands, none from the book; each case cites the page of the rule
it checks.

- **Every leaf of the shape tree** on the positive track: one hand a leaf
  (an exact pattern at its node), the full auction from 1♣, the teller's
  call expected. About 150 cases, generated from `kk-coding.toml` by the
  same script with a hand builder (a random hand of the leaf's pattern,
  9-12 HCP, seeded), so a coding change and its tests move together.
- **The asker relays**: one case per node kind (relay, 3NT skipped,
  the 4♣ ends).
- **End of the line**: each of the four 3♠/3NT/4♣ end kinds, below and
  at super-positive, balanced 15+ with three and four controls.
- **Control ask**: floors 0-2 and 3+, the 7-4-1-1 reserved step, a bare
  king not counted.
- **DCB**: a yes run into the queens (the shortcut), a singleton ace
  found by elimination, the third suit skipped with a singleton, the
  0-2 one-control step, the 6+ suit sign-off slide, the singleton-king
  scan, 7♣ as the ceiling.
- **Placement**: grand placed, small slam placed, sign-off when the
  worst answer has no room, 3NT chosen over a 5-3 major on a mirror.
- **Interference**: double and 1♦ over 1♣ unchanged; a bid during the
  relay ends it.
- Then `bid test` over the whole pack and a `compare --limit 50` of all
  scenarios as the tripwire (no 2/1 call changes; KK is off on every
  stock card).

### 7.2 The reading check (TRICK-COUNTER section 8, second track)

The relay's value to the counter is only as good as what the knowledge
keeps. For each KK route, written out as auctions from the coding table:

1. Deal teller hands of the leaf (the `.test` builder), bid the auction
   with the asker relaying to the end (a test-only tuning,
   `tuning.kk.asker = always_relay`), and read `explain-auction --json`
   for the teller after each call.
2. **Kept**, per call: the four length ranges are exactly what the call
   states (exact at the pattern node); the honour set allows exactly the
   holdings the answers allow (after DCB: every A and K placed, then the
   queens, then the jacks once E3 is in); the real hand lies inside
   (soundness).
3. **Against the benchmark**: at the relay's end the knowledge should
   equal the benchmark's L5 for that hand (`hand_ranges_with` at L5),
   less the singleton Q/J and an unscanned singleton K. Report per
   route the grey (JUDGMENT-TOOLS 1.1a: a full relay end reads near 0
   shape, about 20 honours without jacks, 0 with them).

Tool: extend the planned `probes/tools/knowledge_keep.py` with a KK route
list (or `probes/tools/kk_reading_check.py` if that tool does not exist
yet); seconds a route, under `cpu-gate.sh`. A loss is an engine fix
before any A/B.

### 7.3 Self A/B (option off against on)

BBA does not play KK Relay, so it is judged against ourselves (CLAUDE.md
"Pace"): the same deals, `Standard-Modern-Precision` with `kk_relay` off
and on, **for North-South only** (`--ns-set
bidding_conventions/kk_relay=true`; East-West keep the base card),
scored by `errors_diff.py` for the side that used it, p-weighted
contract errors (the default profile), **both halves agreeing**.

- **Deals.** No PBS scenario starts 1♣-positive on a Precision card, so
  select them: `rbb select --rotate --where '<North opens a Precision
  1♣ by the pack's rules, South 9+ HCP>'` over the Pavlicek index, about
  2,000 deals with their stored DD tables (Rick 12-12: targeted sets,
  not hour-long random runs). The pack's dealer scripts
  (`precision_1c/deals-opening-1c-*.dlr`, `deals-1c-12plus-*.dlr`) give
  the condition's parts. Write them PBS-shaped under
  `.rbb-cache/kk-ab/` so `self_ab.py` runs unchanged, and add an `[[ab]]`
  entry to `probes/self-ab.toml` (`base =
  ["bidding_conventions/kk_relay=false"]`, `variant = [...=true]`).
- **Report**: the verdict line; the class table (at par, short of slam,
  overbid, wrong strain); the boards by how the auctions differ (game
  choice, small slam, grand); a decomposition by switching
  `control_ask` / `denial_cuebids` off (shape only, shape and count, the
  full relay), which says where the gain or loss comes from.
- CPU: `cpu-gate.sh -c 4`, overnight or when the other job has let go.

### 7.4 The grand count on a recorded set (Rick 12-12, 12-16)

The earlier `.rbb-cache/slam67/grand-shape.pbn` was never specified (ruling 8)
and is retired. The set is recorded: `probes/tools/kk_grand_set.py`, output
in `.rbb-cache/kk-relay/grand-set/` (private: Pavlicek's deals, never
committed), with a README.md beside it that repeats this.

**Criteria** (a board qualifies when all hold; the engine on the pack in force
decides the bidding parts, card Standard-Modern-Precision):

1. N/S make 13 tricks double dummy in some strain (the stored table);
2. the first North or South seat from the dealer to speak opens 1♣ (SMP, KK off);
3. that hand's partner answers with a positive under KK (not 1♦), so the relay applies;
4. East and West are silent: each E/W hand passes when asked once after passes
   alone (the slam-bench silence check, SCHEMA.md) and the E/W seat after the
   opener passes over the 1♣. The deals that meet 1-3 but fail 4 are the
   **contested** file, reported apart.

One board per deal (the first rotation that qualifies), seeded shuffle, the
first 10,000.

**Selection** (candidates; the high-card points are a prefilter, the engine
decides openings and responses):

    rbb select --from pavlicek:1M@3 --rotate --where '<hcp(north) >= 15 && hcp(south) >= 9
        && N or S makes 13 tricks in some strain: tricks(north|south, clubs|...|notrumps) >= 13>' \
        --pbn .rbb-cache/kk-relay/grand-set/cand.pbn
    probes/tools/kk_grand_set.py build --candidates .../cand.pbn --out .rbb-cache/kk-relay/grand-set \
        [--rules <pack checkout>] --seed 20261216 --size 10000
    probes/tools/kk_grand_set.py select-cmd     # prints the exact `rbb select` line

`rbb select` can express the DD and high-card part only (dealer3 has no
bidding terms), so the opening, response and silence conditions are the
script's, through `rbb call --batch`.

**Counts**, `kk_grand_set.py count --set .../grand-set.pbn --rules <pack>` (the
same boards, both sides on SMP, N/S with `kk_relay` off and on, E/W as the card):

- (a) grands reached and made with KK off, and (b) with KK on (paired: both,
  only on, only off). Beside them the **small slams** on the same boards:
  bid and made, bid and failed, and the boards stopped short of slam, for
  each arm, so a hidden loss shows. A grand bid and failed is the overbid
  count. Until the engine steps land (asker moves after the exact pattern) (b)
  is the baseline, not a verdict.
- (c) grands the relay's end makes biddable in principle: for each board and each suit
  in which N/S make 13 and hold eight or more trumps, the 1♣ opener (the asker)
  reads the responder as the L5 benchmark does (SCORER.md: exact lengths and
  exact points, every honour placed) through `rbb slam-check` at level 7, `Yes` for
  the board's vulnerability at IMPs, `c = 0`. The table sees only length and
  points (not the placed honours), so this undercounts; with the counter
  (`T.L5`) it becomes the ceiling. The count assumes the relay reaches its end.

The eligible share is small (the grand side must open 1♣ and the partner answer
positively); that is the point of reporting it beside the A/B.

**Baseline, 2026-12-16** (pack: kk-relay-1, steps 1-3 as built; the asker's moves
after the exact pattern are the generic fallbacks, so (b) is not a verdict).
Candidates: 26,724 boards (22,610 deals) from `pavlicek:1M@3`; 10,879 deals
qualify, 8,987 with E/W silent (the main set, below the 10,000 asked for: the
1M@3 sample runs out; a larger `--from` fills it) and 1,892 contested.

| Silent set, 8,987 boards | KK off (a) | KK on (b) |
|---|---|---|
| grand bid and made | 857 | 665 |
| grand bid and failed | 55 | 45 |
| small slam made | 5,633 | 4,816 |
| small slam failed | 163 | 132 |
| below slam | 2,279 | 3,329 |

Grands made: both arms 391, only KK on 274, only KK off 466. (c), the asker's
L5 reading at level 7, the table's figure: 1,814 boards (20.2%, even/odd halves 894/920)
Yes, a further 3,650 Ask. Contested set (1,892): (a) 66 grands made, 9 failed,
692 small slams made; (b) 23, 1, 548; (c) 169 Yes, 683 Ask. The KK-on arm
loses slams and grands against the off arm at this stage because the
relay stops at the shape and the generic fallbacks take over; the figure to beat
is the off column once the engine steps land.

---

## 8. Implementation plan (Sonnet)

Claude hours of session time (actuals have run near a tenth of
day-based estimates). Engine and pack PRs alternate; each pack PR runs
`bid test` and the 50-board tripwire; `cargo` only through
`./dev-build.sh`. Never `git stash`.

| # | Step | Where | Hours |
|---|---|---|---|
| 1 | Pack: `two_to_go` summary fix; the treatments of section 5; `kk-relay.notes.md` with Sources (chapter and page) | pack `conventions/bidding_conventions/kk_relay/` | 0.5 |
| 2 | Coding table for the positive track from Ch. 4-10 (pp. 21-141), our wording; generator; generated shape rules; responses with the SMP gates; leaf `.test` cases | pack `kk-coding.toml`, `scripts/gen_kk_relay.py`, `kk-relay-shape.bid`, `kk-relay-responses.bid` | 5-7 |
| 3 | End of the line: zooms, super-positive, balanced 15+ (Ch. 12) on `controls` (to switch to `relay.controls` in 5) | pack `kk-relay-eol.bid` | 2-3 |
| 4 | Engine E1, E2, E5, E6: `rbb_engine::relay` (state, items, the walk, the filter reading), the terms, `rbb bid terms --doc docs/CONTRACT.md`, PRIMITIVES section, language 10 | `crates/engine/src/relay.rs` (new), `position.rs`, `eval.rs`, `engine.rs` (`sets`), `knowledge.rs` (order of lengths and honours) | 6-9 |
| 5 | Engine E4: `sets captain=me`; PRIMITIVES 2.4 and BIDDING-MODEL 2 updated | `engine.rs`, `eval.rs` | 1-2 |
| 6 | Pack: asker and answer rules after the shape (control ask, DCB, scans, the 4♦ puppet, natural tries and their keycard acceptance, Mulberry variant, the 4NT shortcut, overrides, placement of section 6); `.test` | `kk-relay-asker.bid`, `kk-relay-answers.bid` | 4-6 |
| 7 | Interference (section 4.4) and the priority sweep | pack; `conv_priority_sweep.py --only kk_relay` | 1-2 |
| 8 | Reading check (7.2), fix what it finds | `probes/tools/` | 2-3 |
| 9 | Engine E3: jacks in `HonSet` (16 cards), `has(J, x)` for partner; reading check again | `honours.rs`, `eval.rs` | 3-5 |
| 10 | Evaluation: deal selection, self A/B with the decomposition, grand-shape count; results in the notes | `probes/self-ab.toml`, `.rbb-cache/kk-ab/` | 2-3 (CPU overnight) |
| 11 | Two-to-Go and Grammy: their difference tables, entries, `.test`; Grammy's sign-off rule (p. 601). Superseded by section 11.9 (12-17 hours) | pack `two_to_go/`, `grammy/` | 3-5 |
| | **Total** | | **~30-46** |

Steps 1-3 need no engine change and can start at once; 4-5 can run in
parallel with 2-3. The weak relay and skip a step (Ch. 15) wait for
v1.1, behind their treatments.

---

## 9. Open questions for Rick (answered 2026-12-16; see "Rulings 12-16")

1. **Generated rules.** The shape tree as a coding table in our words
   plus a generator, with the generated `.bid` committed and checked in
   CI (section 4.1)? Or hand-written contexts, one per node?
2. **Jacks.** Extend the honour set to A-K-Q-J now (E3a, 8 KB a seat
   that has one), or read the jack scan positionally in v1 and extend
   after?
3. **Responses.** With `kk_relay` on, the book's responses replace SMP's
   wholesale (1♦ 0-8, positives 9+ by suit order, balanced 9-11/15+ and
   12-14), passed hand included (the book bids a passed hand's positive
   in the same structure, Ch. 18, p. 389)? Opener's continuations after
   1♦ stay SMP's.
4. **Interference during the relay.** Our default ends the relay on a
   bid and ignores a double (section 4.4). Or keep relaying with pass as
   the first step over a bid at or below the next step?
5. **v1 scope.** Proposal: control ask, DCB with the queen, jack and
   singleton-king scans, the 4♦ puppet, natural slam tries, the Mulberry
   variant and the 4NT queen shortcut in v1; weak relay and skip a step
   in v1.1; the solid-suit response and the other tracks of pp. 606-614
   not planned.
6. **Grammy on 2/1 cards.** The pack lists Grammy in the 2/1 context
   (`responses_rebids`). The book's version assumes opener is limited by
   a strong club, so his sign-offs are final (p. 601). On a 2/1 card
   opener is unlimited: allow Grammy there with the teller's overrides of
   section 1.3, or keep it to Precision cards?
7. **Two-to-Go.** Confirm it is over the Precision 2♣ only (the book's),
   and correct the pack's summary.
8. **grand-shape.pbn.** Confirm the selection (a DD grand with 31 or
   fewer combined HCP, as measured) so the notes can record it, and
   whether `small-only.pbn` is the right overbid check.

---

## Rulings 12-16

Rick's answers to the questions above (PR #211, merged 2026-12-16),
in our words:

1. **Generated rules.** The shape rules are generated from the coding
   table; the generated `.bid` files are committed and readable (4.1).
2. **Jacks.** The honour set holds jacks now (E3 option a, first engine
   PR; step 9 of section 8 moves ahead of step 4).
3. **Responses.** With the option on, KK's responses replace SMP's
   wholesale, passed hands included. Where the book says nothing about a
   passed hand, SMP's passed-hand positives stay. (The book bids a
   passed hand's positive in the same structure, Ch. 18, p. 389, so in
   v1 the structure is the same and SMP's passed-hand rules are gated
   off with the rest.)
4. **Interference during the relay.** A double is ignored; a bid ends
   the relay and bidding turns natural. This is our own rule, recorded
   as such (4.4).
5. **v1 scope.** The core relays, the end of the line, the control ask
   and denial cue bids. Then the weak relay, Mulberry and the
   super-positive. Grammy and Two-to-Go last.
6. **Grammy on 2/1 cards.** An option, off by default (section 5).
7. **Two-to-Go.** Over the Precision 2♣ only, as the book plays it; the
   pack's summary said "strong 2♣" and is corrected.
8. **The grand-shape set.** `grand-shape.pbn` was never specified by
   Rick and is retired. The count of 7.4 runs on a recorded selection
   (criteria and command in 7.4).

---

## 10. E1 in detail: the relay answer function

Design, 2026-12-16, for the engine PR that follows E3 (jacks) and E2
(`relay.controls`). Book facts are cited by chapter and printed page and
put in our own words; the worked holdings below are ours, made for this
note.

**Since rule language 11 (2026-12-18) the function below is data, not
engine code.** Its constants (the weights, the scan, the item groups, the
stages and their `sets relay=` words, the sign-off calls, the five open
readings q1-q5) are the pack's `kk-relay.scheme.toml`
(`bidding_conventions/kk_relay`), read by a generic walker
(`crates/engine/src/relay/`, CONTRACT.md "Relay answers"); this section is
the design the scheme was written from, and the walk it describes is the
walker's.

### 10.1 What this revises in section 3

- **No public cursor.** Section 3 put a scan cursor in the side state.
  The cursor is not public: after a "no" the teller's next item depends
  on cards the asker cannot see (a "no" may mean neither or both of ace
  and king, and whether every control is now accounted for decides
  whether the next answer scans a side suit or the queens; Ch. 14,
  pp. 240-243). So the state keeps only public facts (which question,
  how many denial asks so far), and the function **replays the walk
  from its start** on each holding. The reader's filter then handles
  every ambiguity the book leaves to the asker's deduction (pp. 246-251).
- **The 7-4-1-1 reserved step** (Ch. 13, p. 191) stays out of the
  function: the generator writes that node's control answers as literal
  rules (10.5.4). The function needs an exact pattern, and that node's
  pattern is not exact until the reserved step is or is not bid.
- **A `sets` key, not ask kinds.** The engine must update relay state
  when an ask is made; a free ask kind (`kk_ctl`) would make the engine
  depend on a convention's names. The asks write `sets relay=controls |
  denial | queens` (new key, language 10), which also sets the side's
  pending ask to kind `relay` (so `asked relay` / `answered relay` work
  as for every other ask).
- **The floor and the 0-2 start are derived**, not stored by the rules:
  from what the teller's calls have shown about `relay.controls` (10.3).

### 10.2 The function

Inputs, all public except the holding: the teller's **shown pattern**
(four exact lengths), the **stage** and its argument (10.3), the
**cap** (how many steps there are from the ask up to 7♣), and the
teller's **holding** of the sixteen honours A K Q J (E3's set; one
holding is a `u16`).

**Scan order.** The suits by shown length, longest first; equal
lengths, the higher suit first (Ch. 14, p. 229). *Long suits* are those
of two or more cards; singletons and voids are never scanned for aces,
kings, queens or jacks (pp. 231, 237-238).

**Items, in order.**

1. *Ace-king items*: the long suits in scan order **less the last one**.
   That one rule gives the book's three cases: no short suit, three
   suits scanned (the shortest left out, p. 234); one singleton or void,
   two (the third suit left out, p. 235); two singletons or voids, one
   (p. 248). Answer *yes* when the suit holds exactly one of A and K.
2. *Queen items*: every long suit, in scan order (p. 237). Yes = the
   queen.
3. *Jack items*: the same suits (p. 238). Yes = the jack.
4. *Singleton-king item*, only when the pattern has a singleton: yes =
   a singleton king (pp. 239, 254). With two singletons, one item, yes =
   a king in either (open question 1).

**Total.** `relay.controls` of the holding with the shown lengths (E2:
ace 2, king 1, a king in a one-card suit not counted; Ch. 13, p. 189).

**The control answer** (stage `controls`, argument `floor`):

    c = total
    step = if floor <= 2 { max(c, 2) - 1 }   # 0-2 is step 1, 3 is step 2, ...
           else          { c - floor + 1 }   # the steps start at the floor (p. 190)
    answer = min(step, cap)

**The denial answers** (stage `denial`, argument `m`, the m-th denial
ask; entry `normal`, `bucket` or `queens`). The walk keeps `acc`, the
controls the teller takes as shown so far:

    position = first ace-king item (entry normal, bucket) or first queen item (queens)
    acc = 0;  skip_ak_if_done()                       # total 0: straight to the queens
    for ask in 1..=m:
        steps = 0
        if entry == bucket and ask == 1:              # after a 0-2 answer (p. 239)
            if total <= 1: answer = 1; continue       # one control (or none); the walk has not started
            steps = 1                                 # two controls start one step up
        loop:
            if position is past the last item: answer = steps + 1; break   # all yes, nothing left
            yes = test(position)
            if position is an ace-king item: acc += (yes ? control of the one held : 3 if A and K else 0)
            advance(position); skip_ak_if_done()
            if yes: steps += 1 else: answer = steps + 1; break
    return min(answer of ask m, cap)

    skip_ak_if_done(): if position is an ace-king item and acc == total,
                       move to the first queen item   # every control shown (pp. 240-243)

A "no" ends the answer; a run of yeses carries on into the next phase
within the same answer (ace-kings into queens, queens into jacks, jacks
into the singleton king), which is the book's rule that the teller
answers the next question unasked once he has finished one (pp. 240-243).
A walk that has run past its last item answers step 1 to any further
ask; the asker's rules never ask then (`partner.relay.more`, 10.5.1).
The function never moves from the control answer into the denial answers
(p. 381): they are separate stages.

**Worked holdings (ours).**

| Pattern | Holding | Shown count | Answers |
|---|---|---|---|
| 5=3=3=2 | ♠A8642 ♥K75 ♦Q93 ♣J4 | 3 | denial 1: ♠ yes, ♥ yes (all three shown), ♠Q no = **step 3**; 2: ♥Q no = 1; 3: ♦Q yes, ♣Q no = 2; 4-6: J♠, J♥, J♦ no = 1 each; 7: ♣J yes, nothing left = 2 |
| 1=5=4=3 | ♠7 ♥K9852 ♦K643 ♣Q74 | 0-2 | denial 1 (bucket): two controls, ♥ yes, ♦ yes, ♥Q no = **step 4** |
| 1=5=4=3 | ♠7 ♥K9852 ♦8643 ♣Q74 | 0-2 | denial 1: one control = step 1; 2: ♥ yes (all shown), ♥Q no = 2 |
| 2=6=3=2 | ♠73 ♥AK10864 ♦Q52 ♣J4 | 3 | denial 1: ♥ both = no = **step 1** (all three now shown); 2: ♥Q no = 1; 3: ♦Q yes, ♠Q no = 2 |
| 5=4=3=1 | ♠KQJ62 ♥A964 ♦982 ♣K | 3 (♣K not counted) | denial 1: ♠ yes, ♥ yes (all three shown), ♠Q yes, ♥Q no = **step 4**; 2: ♦Q no = 1; 3: ♠J yes, ♥J no = 2; 4: ♦J no = 1; 5: singleton ♣K yes, nothing left = 2 |

The first row shows why the reader filters instead of decoding: with
three controls, step 3 to the first denial ask is also given by ♠K ♥K
with nothing in diamonds and ♣K; the set keeps both until a later
answer or the asker's own cards decide.

**The cap.** The teller never bids above 7♣ (Ch. 14, p. 249; Ch. 17,
p. 378): a step that would pass it is 7♣, and the reader of 7♣ keeps
every holding whose walk reaches that step or beyond. The cap counts
plain steps (the teller's answers skip nothing: his own long suit is a
step like any other).

### 10.3 Public state

`Position::sides[s].relay: Option<RelayState>` (position.rs), beside
`ask`:

    struct RelayState {
        asker: Direction,
        stage: Controls | Denial,
        entry: Normal | Bucket | Queens,   // fixed at the first denial ask
        floor: u8,                         // controls stage: the count's public floor
        asks: u8,                          // denial asks so far, the pending one included (m)
        at: Call,                          // the pending ask's call (for the cap)
        ended: bool,                       // the asker placed the contract, or they bid
    }

Transitions, applied with the `sets` of the call (engine.rs, `apply_sets`
and `advance`):

| Event | Effect |
|---|---|
| `sets relay=controls` | stage `Controls`; `floor` = the least `relay.controls` the teller's shown honours allow (below) |
| `sets relay=denial`, first time | stage `Denial`, `asks = 1`; entry `Bucket` when the shown count lies within 0-2 and is not a single value, else `Normal` |
| `sets relay=denial`, again | `asks += 1` |
| `sets relay=queens` (the 4NT shortcut, Ch. 15, pp. 313-317) | stage `Denial`, entry `Queens`, `asks = 1` |
| any of them | the side's `ask` = `Ask { kind: "relay", by: asker }`; `at` = the call |
| the asker calls without `relay=` | `ended`; the pending ask cleared as today |
| an opponent bids (not a double) | `ended` and the relay ask cleared: bidding turns natural (ruling 4) |
| an opponent doubles | nothing: steps count bids only, so a double changes no step (ruling 4) |

**"What the calls have shown"** is the teller's honour set as narrowed by
his calls' honour constraints (`SeatKnowledge::hon`), with his lengths
applied, **not** tied to his HCP range: the floor and the 0-2 start are
facts the calls state (a zoom's 3+, balanced 15+'s 4+, a 0-2 answer),
and an HCP tie must not move the step numbering. Teller and asker read
it from the same public knowledge, so both number the steps alike.

### 10.4 The reading

**Resolution.** In a `shows`, `relay.answer = n` (or `in`, `>=`) is
resolved by `Ctx::resolve_honours` into a self-contained honour term
with every public input frozen as a literal argument:

    relay_walk(<stage>, <♠>, <♥>, <♦>, <♣>, <floor or m>, <cap>) = n
    stage: ctl | dcb | dcb02 | queens

`honours::value` evaluates `relay_walk(...)` on a holding by calling
`relay::answer`. The term then rides the existing machinery unchanged:
`condition_set` builds the set of holdings that give step n,
`SeatKnowledge::add_honours` intersects the teller's set with it, the
negative inference of the outranking rules adds `!(relay_walk(...) =
n')` the same way, and `without_meaning_of` can replay it later because
nothing in it refers to live state. For the ranges (`resolve`, not
keeping honours) the term is dropped as unknown, as `has(Q,S)` is.

**Lengths.** The pattern is the teller's public lengths before the call.
When they are not all exact (only the 7-4-1-1 node, which the rules
handle literally, 10.5.4), the term resolves to unknown, and `bid check`
warns on any `relay.answer` in a context that does not require
`relay.ready`.

**Where it lands.** In the teller's honour set, which every honour
reader already uses: `partner.has(Q,x)`, `partner.keycards(x)`,
`partner.controls`, the slam view's trump queen and keycard mask
(`PartnerRanges::q`, `keycards`), and the grey level and the trick
counter's sampler (`grey::HandRanges::from_knowledge` reads
`k.honours(others)`, the asker's own cards removed). After a full
relay the set is the benchmark's L5 (every A, K, Q, J placed) up to the
singleton Q and J and an unscanned singleton K, which is what
section 7.2 checks. One dependency on E3: with jacks in the set the
holding's value is the exact HCP, so the HCP range should be tightened
from the set (`hon.range_of(points)`) when the set narrows; the slam
table reads `hcp` and `dp`, not the set. If E3 does not do it, E1 does
(knowledge.rs, `add_honours`).

**Speed.** A filter is one walk per holding: 65,536 walks of at most
~20 bit tests, a few milliseconds. `relay::table(spec)` computes the
answer of every holding once per frozen spec (a 64 KB `[u8; 65536]`,
cached per thread like `condition_set`), and `condition_set` takes a
fast path for `relay_walk(...) <cmp> n`, so the ten-odd denials of one
call cost a table lookup each.

### 10.5 The rule-language surface (language 10)

#### 10.5.1 Terms

A new namespace `relay.` with its own table (`RELAY_ATTRS` in eval.rs),
read as `relay.<x>` (mine) and `partner.relay.<x>` (another seat's,
`check_path` taking `relay` as a second segment after a seat prefix).
E2's `relay.controls` and E5's `relay.room(...)` live in the same
table; whichever PR lands first adds the namespace.

| Term | Type | Meaning |
|---|---|---|
| `relay.answer` | int | the step my hand gives to partner's pending relay ask (control answer or denial answer), capped at 7♣; a hand term: refused in a context's `when` (`hand_terms`), as `we.game` is. No pending relay ask: no value, the condition is false |
| `relay.ready`, `partner.relay.ready` | bool | the seat's four lengths are publicly exact (the function can run) |
| `partner.relay.counted` | bool | the count is settled for the denial asks: a single value, or within 0-2 (the next relay is a denial ask, not a control ask; Ch. 12-13, pp. 162-164, 190) |
| `partner.relay.more` | bool (may be unknown) | some holding partner may have can still say something to the next denial ask (`true` when all can, unknown when some can) |
| `partner.relay.next` | range | the steps partner may answer to the next relay ask, over his set less my cards, capped at 7♣ from the cheapest bid; `.max` is the worst answer E5's `relay.room` builds on |

`names_honours` recognises `relay.answer` (so the honour pass runs for a
`shows` that uses it); `mentions_self` counts it as a term of my hand.

#### 10.5.2 `sets relay=`

`SET_KEYS` gains `relay` with `=controls/denial/queens` (meanings as in
10.3); `check_sets` and `apply_sets` take it. E4's `captain=me` is the
other new key of language 10.

#### 10.5.3 The teller's rules (generated)

One module, `kk-relay-answers.bid`, written by `gen_kk_relay.py`: a
rule per step, from 1 to the most steps any ask the coding table allows
can need (about 17: a denial ask at 3♠ has 7♣ as its 17th step; the
generator computes the bound from the table's lowest exact-pattern
call).

    when asked relay, relay.ready
      step(1)   "KK Relay: relay answer, {relay.says}"  alert  artificial
          shows relay.answer = 1
          priority 8
      step(2)   ...  shows relay.answer = 2
      ...
      step(17)  ...  shows relay.answer = 17

The control answers, the denial answers and every scan are the same
rules: the stage is the state's, not the rule's. A step beyond 7♣ never
matches (the answer is capped); a step that is not a legal bid is no
candidate. `{relay.says}` is an interpolation the engine fills with the
public reading of the step: for a control answer the count ("3 controls",
"0-2 controls"), for a denial answer the items it covers when every
holding the step allows covers the same ones ("yes ♠, yes ♥, no ♠Q"),
else "step n". It is text only.

#### 10.5.4 The 7-4-1-1 node (generated, literal)

At the equal-short short two-suiter node (5-4-2-2 shown, 7-4-1-1
possible; Ch. 13, p. 191) the pattern is not exact, so `relay.ready` is
false and the generic rules stand aside. The generator writes the
control answers there literally, on E2's count:

    after <that node's auction> 3D (P)
      4C               "KK Relay: 7-4-1-1, the reserved step"  ...  shows <the 7-4-1-1 lengths>
      step(1 skip 4C)  "KK Relay: 0-2 controls"  ...  shows <the 5-4-2-2 lengths>, relay.controls <= 2
      step(2 skip 4C)  "KK Relay: 3 controls"    ...  shows <the 5-4-2-2 lengths>, relay.controls = 3
      ...

After 4♣ the pattern is exact and the next control ask is the generic
one.

#### 10.5.5 The asker's relay rules (pack step 6; the E1 part only)

A sketch: the room conditions are E5's and the skip form E6's.

    when partner.relay.ready, !partner.relay.counted, <asker's turn after the shape>
      step(1 skip 3N)  "KK Relay: control ask"  alert artificial  sets relay=controls
          when <room, E5>  ...
    when answered relay, partner.relay.counted, partner.relay.more
      step(1 skip long6)  "KK Relay: denial ask"  alert artificial  sets relay=denial
          when <room, E5>  ...
    # the 4NT shortcut: an actual control ask answered at the four level,
    # four or more controls, teller not balanced, 4NT not the denial step
      4N  "KK Relay: show your queens"  alert artificial  sets relay=queens
          when <those conditions>

Placement and the room checks are section 6 and E5; E1 only gives them
`partner.relay.*` and the narrowed set.

#### 10.5.6 Language 10

- `LANGUAGE_VERSION = 10` (contract.rs); `OLDEST_LANGUAGE_VERSION`
  unchanged. As with 8 (`we.captain`) and 9 (`we.game`), an older engine
  refuses the new terms and the `relay` key by name ("unknown term",
  "unknown key"), so a pack that uses them asks for
  `rule_language_version = 10`; no earlier file loads or reads
  differently.
- CONTRACT.md, "Tools for a conventions author": a section "Relay answers
  (rule language 10)", in substance: the teller's step to a relay ask is
  a function of his cards and the public state, the asks say which
  question with `sets relay=`, the answer rules write `shows
  relay.answer = n` and partner reads them by keeping the holdings that
  give n; the state and its transitions as in 10.3; the cap; the
  `partner.relay.*` terms. The first paragraph's version list gains
  "language 10 `relay.*` and `sets relay=`, `captain=me`".
- `rbb bid terms --doc docs/CONTRACT.md` after the table changes (a test
  checks the doc); docs/LANGUAGE.md gets the `relay=` key in its `sets`
  list; docs/PRIMITIVES.md a new section "Relay answers" (inputs,
  outputs, code, tests, the rulings it rests on).
- Pack: `bridge-pack.toml` `rule_language_version = 10` in the PR that
  first uses the terms.

### 10.6 Edge cases

- **Room.** The function knows only the cap. Whether the worst answer
  leaves the asker his sign-off is E5's, from `partner.relay.next`.
- **The asker's relay through 6♠ only** (Ch. 14, p. 228): after a 6♠
  denial ask the answers are 6NT (step 1) and 7♣ (step 2, everything
  from step 2 up).
- **The 6+ suit.** The asker's denial ask skips the teller's 6+ suit at
  game or above (E6, `skip long6`); the teller's answers do not (his own
  suit is a step). `at` records the call actually made, so the cap is
  right either way.
- **The 4NT shortcut.** Entry `queens`: the ace-king items are never
  walked; queens, jacks and the singleton king follow as usual (Ch. 15,
  pp. 313-317).
- **Trump.** No suit is agreed during the relay; the scan order is by
  length, so trump plays no part in the walk. It enters only at
  placement, where `partner.keycards(x)` and `partner.has(Q,x)` read the
  narrowed set; a natural slam try accepted with keycard answers
  (p. 199) narrows the same set further, consistently.
- **Singletons and voids.** Never scanned. A singleton ace is in the
  count, so the filter places it by elimination; a singleton king is
  out of the count and found only by the singleton-king item; a
  singleton queen or jack stays unknown (the set leaves it free), as in
  the book.
- **Shortest suit with ties** (4-3-3-3, 5-4-2-2, 6-3-2-2): "the last long
  suit in scan order" is the lowest-ranking of the tied shortest suits,
  so the higher doubleton of a 5-4-2-2 is scanned (our reading of the
  higher-suit-first order for equal lengths, p. 229; open question 3).
- **A hand shown with another shape** (the book allows a slam-going
  teller to show a singleton king as a doubleton, pp. 233, 250-251): the
  walk takes the order from the *shown* pattern and the cards from the
  hand, so it stays well defined. v1 never distorts.
- **0 controls** after a 0-2 answer: step 1, with one control (the book
  sets it aside, p. 239; open question 2).
- **Asked again after the walk is done**: step 1 (10.2); the asker's
  rules require `partner.relay.more`.
- **Interference.** Uncontested only in v1: a double changes nothing (no
  step moves and the teller answers as if it were a pass); a bid ends
  the relay (10.3) and `asked relay` is false from then on, so the
  generic rules take over. A redouble by us is not part of the system.
- **Lengths not exact** at an answer: the reading is unknown (10.4);
  only the 7-4-1-1 node, written literally.

### 10.7 Test plan

- **Engine unit tests** (`crates/engine/src/relay.rs`):
  - the item lists for every pattern of `kk-coding.toml` (the generator
    can print them), checked against hand-built expectations for a dozen
    (4-3-3-3, 4-4-3-2, 5-3-3-2, 5-4-2-2, 5-4-3-1, 5-5-2-1, 5-4-4-0,
    6-3-3-1, 6-5-1-1, 7-4-1-1, 4-4-4-1, 7-3-3-0);
  - the walk on the worked holdings of 10.2 and on a case for each rule:
    the shortcut into queens after a yes and after a both-honours no,
    the zoom into jacks and into the singleton king, the 0-2 start with
    one and with two controls, the queen entry, the cap at 7♣;
  - **round trip, exhaustive**: for each pattern above, every holding of
    the 65,536, every m up to the walk's end: the set built through
    `add_honours` from the frozen terms of answers 1..m contains the
    holding (soundness) and equals the brute-force set of holdings with
    the same answers (exactness). Seconds in release.
  - state transitions: each row of 10.3's table, interference included;
    the floor and the bucket from a zoom, a 0-2 answer, balanced 15+.
- **Engine integration test** (eval.rs test module, a small inline
  module as the existing honour tests use): a full uncontested auction
  where the teller chooses each step with `relay.answer` and the review
  (`Engine::review`) shows the honours held and denied after each.
- **Generated `.test` cases** (pack, `kk-relay-answers.test`):
  `gen_kk_relay.py` gets its own Python walk, written from section 10.2
  and not from the Rust, and emits, for a seeded sample of leaves, our
  own random hands with the full auction (shape, control ask, denial
  asks to the end of the walk) and the expected step at each ask. Two
  implementations meeting in `bid test` is the cross-check. Plus
  hand-written cases: the 7-4-1-1 node, the 4NT shortcut, a double of
  an answer (unchanged), a bid over an answer (relay over).
- **Book examples** (`probes/tools/kk_examples.py`, counts only). The
  private cache holds 32 examples in Ch. 13 (13 tagged control ask,
  19 other), 81 in Ch. 14 (all denial cue-bidding, 79 with a hand
  shown) and 79 in Ch. 15 (18 denial, 25 control ask, 36 other). With
  E1 and the pack's answer rules, expect **every teller call after the
  shape in the Ch. 13 control-ask and Ch. 14 examples** to agree, except
  where the teller distorts his shape or overrides a sign-off (counted
  and listed by id in the notes, not as failures). Ch. 15 agrees on the
  4NT shortcut examples once the asker's rule exists; weak relay and
  skip-a-step examples are v1.1 and expected to differ. Report
  teller-call agreement apart from asker-call agreement (placement is
  section 6, not E1).
- **Identity**: with `kk_relay` off nothing reads the new terms and no
  rule sets `relay=`; `compare --limit 50` over all scenarios
  byte-identical to main, and `bid test` over the whole pack unchanged.
  The reading check of section 7.2 then measures the set against L5.

### 10.8 Implementation steps (Sonnet)

Claude hours; `./dev-build.sh` only; never `git stash`. After E3 and E2
are merged (E1 uses E3's 16-card holding and `holding_of(hand)`, and
E2's count function, which should live in `relay.rs` or `honours.rs` as
one function both terms call).

| # | Step | Files | Hours |
|---|---|---|---|
| 1 | `relay.rs`: pattern and scan order, item lists, `answer(h, &Spec)`, `more`, `table(spec)` with its cache, the `{relay.says}` text; unit tests incl. the exhaustive round trip | `crates/engine/src/relay.rs` (new), `lib.rs` | 2-2.5 |
| 2 | State: `RelayState` in `SideState`; `relay=` in `SET_KEYS`, `check_sets`, `apply_sets`; ending on the asker's other calls and on an opponent's bid | `position.rs`, `engine.rs`, `engine/heard.rs` (the same transitions when hearing) | 1-1.5 |
| 3 | Honours: `relay_walk(...)` in `value`, `names_honours`, the `condition_set` fast path; HCP tightened from the set if E3 has not | `honours.rs`, `knowledge.rs` | 1 |
| 4 | Terms: `RELAY_ATTRS`, the namespace in `check_path`, eval of `relay.answer` (hand) and `partner.relay.*`, the frozen term in `term()` (keep) and drop otherwise, `mentions_self`, `hand_terms`, the `{relay.says}` interpolation | `eval.rs` | 1.5-2 |
| 5 | Language 10 and docs: `LANGUAGE_VERSION`, CONTRACT.md section, `rbb bid terms --doc`, LANGUAGE.md `sets`, PRIMITIVES.md section; integration test | `contract.rs`, `docs/` | 1 |
| 6 | Pack PR: the generator's walk and answer module, the 7-4-1-1 literal node, the `.test` cases, `rule_language_version = 10`; notes updated (Sources, deviations, the open questions below) | bridge-common-conventions `scripts/gen_kk_relay.py`, `conventions/bidding_conventions/kk_relay/` | 2-3 |
| 7 | Checks: identity `compare --limit 50`, `bid test`, `kk_examples.py --only ch13,ch14,ch15` (through `cpu-gate.sh`), results in the notes | | 0.5 |
| | **Total** | | **9-11.5** |

Section 8's step 4 (6-9 hours for E1, E2, E5 and E6 together) is
superseded for E1 by this table; E2 is in hand, E5 and E6 stay small.

### 10.9 Open questions for Rick

1. **Two singletons and the singleton-king item.** The book describes
   one last item for a singleton king (pp. 239, 254) and says nothing of
   a hand with two singletons. Ours: one item, yes = a king in either. The other
   reading is one item per singleton, the higher suit first.
2. **No controls after a 0-2 answer.** The book sets the hand aside
   (p. 239). Ours: it answers the first denial ask with step 1, like one
   control.
3. **The shortest suit among ties** (4-3-3-3, 5-4-2-2, 6-3-2-2): ours
   leaves out the lowest-ranking of the tied shortest suits for aces and
   kings, following the higher-suit-first order for equal lengths
   (p. 229), so the higher doubleton is scanned. Confirm.
4. **Moving on after a "no" with both ace and king.** Ours: the teller
   counts both as shown, so when that completes his count his next
   answer is the queens (the book's case on pp. 242-243 reads that
   way). Confirm it holds for every suit, not only the longest.
5. **Zooming into the singleton king.** Ours: after a run of yeses
   through the last jack the same answer goes on to the singleton king,
   as between the other phases. The book shows the singleton-king scan
   only as its own ask (p. 254).
6. **Distorted shapes.** The book lets a slam-going teller show a
   singleton king as a doubleton (pp. 233, 250-251). The function supports
   it; v1 never does it. Later, behind a treatment?

---

## 11. Grammy and Two-to-Go: the tracks where opener describes

Design, 2026-12-17, for the pack PRs that follow the KK core (ruling 5:
these two last). Book facts are cited by chapter and printed page and
put in our own words; no example hand is used. It replaces step 11 of
section 8. The ruling of 2026-12-16 holds here too: the tracks are built
as card options, and the A/B of 11.8 informs, it never blocks.

**The result in one line.** No engine gap for v1: both tracks are
coding tables for the existing generator (generalised), pack rules, and
two small shared modules carved out of today's KK files. One optional
engine change (E8, `relay.room` with extra sign-offs) makes the
off-by-default room check exact on Grammy; it can wait.

### 11.1 What the two tracks have in common

- **Roles swap.** On both tracks the **opener is the teller** and the
  responder is the asker (Ch. 20, pp. 594, 597). Everything after the
  shape in the engine is already seat-free: `RelayState.asker` is
  whichever seat says `sets relay=` (10.3), `relay.answer` is a hand term
  of whoever is asked, `sets captain=me` names its caller (E4). What is
  not seat-free is the pack: the KK asker's rules carry `me.opened`
  (`kk-relay-asker.bid`), and the teller's answer rules live in a module
  switched on by `kk_relay` alone.
- **Opener is capped.** A Precision 1M or 2♣ opening is 10-15 (the
  engine reads both so on Standard-Modern-Precision), so the book's
  premise holds: no super-positive, no teller override, the asker's
  sign-offs are final (p. 601, said for Grammy; we apply it to
  Two-to-Go, whose opener is capped the same way, p. 594).
- **Normal principles after the shape** (p. 601): the control ask (the
  next step, 3NT skipped), the zoom where an exact-pattern node ends
  below 3NT, the denial cue bids with the scans, the sign-offs of
  section 1.6. Both tracks read KK's treatments for these
  (`kk_relay:control_ask`, `denial_cuebids`, `queen_shortcut`,
  `room_check`): one partnership setting for the relay method, whichever
  track started it. A card with Grammy on and KK off still has their
  defaults.
- **No 7-4-1-1 reserved step.** Both tracks give 7-4-1-1 its own route
  (Grammy p. 598, Two-to-Go p. 595), so every equal-short answer is an
  exact pattern and the literal node of 10.5.4 has no counterpart here.
- **Uncontested only in v1.** Ruling 4 and section 4.4 as KK has them
  built: the generated contexts are written with passes, so an
  opponent's bid ends the track and bidding turns natural; a double
  ends it too until KK's generator learns the `(X)` alternatives of
  4.2, which the tracks then inherit. The entry is off over a double or
  an overcall of the opening (the book's interference page, Ch. 20,
  p. 610, covers only the 1♣ opening; p. 593 counts competition against
  relays in general). Our choice, recorded as such.

**Reuse.**

| Piece | Source | Change |
|---|---|---|
| Shape tree | `scripts/gen_kk_relay.py`, node kinds of `kk-coding.toml` | generalised to a track table (11.6); own tables `grammy/grammy-coding.toml`, `two_to_go/two-to-go-coding.toml` |
| One-suiter node and its patterns | KK's `one`, `one_hs`, `one_ms`, `one_hd`, `one_eq`, `one_pat`, verbatim | Two-to-Go drops 5-3-3-2 (11.3) |
| Shortness and pattern nodes | KK's `short2`, `long2` kinds | offsets and patterns per track (tables below) |
| Teller's control and denial answers | the 17 `step(n)` rules of `kk-relay-answers.bid` (`relay.answer`) | moved to a shared module (11.5) |
| Asker's denial asks, queen shortcut, room sign-offs | `kk-relay-asker.bid` | an opener-teller copy, shared by both tracks (11.5) |
| Engine: walk, reading, floor, cap, captaincy, `long6` | E1-E6 | none |

### 11.2 Grammy (Ch. 20, pp. 597-605)

**Entry.** `1M (P) 2C`: a game-forcing relay, alerted and artificial,
`sets forcing=game, captain=me` (the key makes the responder captain
on every card, whether or not the opening's range already did).
Conditions:

- unpassed responder (`!passed_hand`): the relay lives only in a game
  force (p. 593), and a passed hand cannot force game opposite a capped
  opener;
- the opening is capped: the card plays a strong club
  (`param strong = bidding_conventions/precision_1c default false`), or
  the new treatment `grammy:unlimited_opener` is on (ruling 6, below);
- game-forcing values by the card's own floor for a 2/1 game force (the
  strength terms of the 2/1 2♣ rule in `rules/base/responses.bid`);
- at most three cards in opener's major.

**Which hands relay.** The book offers two schemes for the other
responses (p. 601): keep them all (a natural game-forcing 2♦, Jacoby
2NT and so on), leaving responder the choice; or make 2♣ the only game
force and the other calls non-forcing, which the book only outlines
(some transfers may be included). The second is not defined well enough
to be a spec, so we play the first (settled by text, p. 601). The choice
it leaves responder is ours: **2♣ takes every game-forcing hand without
four-card support** for opener's major. Fit hands keep Jacoby 2NT, the
splinters, Bergen and the direct raises: the relay shows at most three
of the major, so it never competes for them. At priority 1 the relay
outranks the natural game-forcing responses (the 2/1 suits, 1♠
over 1♥, the strong jump shift, 3NT and the three-card-fit starts, all
priority 0 to -3 on SMP today). Basis: the relay's gains are slam and
choice-of-game decisions in a game force (p. 593), and every Grammy
deal of pp. 602-605 relays without a four-card fit, a long own suit
included.

**Gates.** The natural 2♣ responses of `rules/base/responses.bid` (the
standard 11+ one and the 2/1 game-forcing one, about lines 316 and 321
today, and the three-card-fit start near line 458) take `!grammy_on`
(`grammy_on` = the convention and its cap condition above), so a 2♣
after 1M is never read as clubs while Grammy is on. Nothing else is
gated: opener's 2/1 rebids are outranked by the generated answers
(priority 6, as on KK), and the conv_priority_sweep checks it. On a
card whose 1M-2♣ was not game forcing (SMP with `major_responses =
standard`), the invitational club hands lose 2♣ and take the card's next
choice; the book's 2♣ is a game force (p. 597), so this is the card's
cost, recorded in the notes. The stock SMP card plays
`major_responses = two_over_one`.

**Opener's answers** (our layout; F the opened major, OM the other
major; calls after `1M (P) 2C (P)` and each relay, the relay always the
cheapest call). Grammy shows the type first, then the second suit by
rank (OM high, diamonds middle, clubs low), then the shortness, then the
pattern (pp. 597-601):

| Node | Answers |
|---|---|
| Type, after 2♣ | 2♦ short two-suiter, or the three-suiter (5-4-4-0); 2♥ long two-suiter; 2♠ and up one-suiter, KK's one-suiter node at **the same calls** (p. 597): 2♠ high-short or six with a high doubleton, 2NT middle-short, 3♣ equal, 3♦ up low-short with the patterns 5332, 6331, 7231, 7321, 7330 |
| Short two: second suit, after 2♦ 2♥ | 2♠ OM, or the three-suiter; 2NT diamonds; 3♣ the 7-4-1-1 (fast route); 3♦ and up clubs, answered at once with the shortness node's own calls |
| After 2♠ 2NT | 3♣ the three-suiter (slow route); 3♦ and up the shortness node with OM as the second suit |
| Short two: shortness (after the second suit and a relay; clubs at once) | 3♦ high-short, relay 3♥, then the patterns from 3♠; 3♥ 5-4-2-2 (exact); 3♠ and up low-short: 5431, 6421, 6430, 7420 at 3♠, 3NT, 4♣, 4♦ (KK's short two-suiter answers two steps up, p. 598) |
| 7-4-1-1 or 5-4-4-0, after 3♣ and the 3♦ relay | 3♥, 3♠, 3NT: the three patterns the opening allows, in ascending order of the other three suits' lengths read in rank order as a three-digit number (p. 598) |
| Long two: second suit, after 2♥ 2♠ | 2NT OM, or six clubs with five of F and 1-1 (slow route); 3♣ diamonds; 3♦ six diamonds with five of F and 1-1 (exact); 3♥ and up clubs, answered at once with the shortness node's own calls (p. 599) |
| After 2NT 3♣ | 3♦ six clubs, five of F, 1-1 (exact); 3♥ and up the shortness node with OM |
| Long two: shortness | 3♥ high-short, relay 3♠, then the patterns from 3NT; 3♠ 6-5-1-1 with six of F (exact); 3NT and up low-short: 5521, 5530, 5620, 6520 at 3NT, 4♣, 4♦, 4♥ (KK's long two-suiter patterns two steps up, pp. 600-601) |

**Patterns the opening rules out are skipped** in the final expansion
(p. 601): the generator drops every concrete pattern the opening cannot
hold and numbers the rest from the node's first call. The opening
(5-card majors, as base.bid and SMP open): after 1♥, hearts five or
more and spades at most four, or five spades with six or more hearts;
after 1♠, spades five or more and hearts no longer than spades (5-5
opens 1♠; five spades with six hearts opens 1♥). So after 1♥ the
major-major long two-suiter is 5=6=0=2 on high-short and 5=6=2=0 on
low-short, nothing else.

**A node left with one pattern is a leaf**: its answer is exact and no
relay follows (the next relay is the control ask). Settled by text: the
book names the single pattern left as known (p. 601) and treats
Two-to-Go's lone equal-short pattern the same way (p. 595).

**After the shape.**

- **Four of opener's major is a sign-off** wherever opener has shown
  five or more in it, both majors when he has shown five of each
  (p. 601: four of any such major). The asker's relays, the control ask
  included, step over it; the teller's answers do not (they count plain
  steps, 10.6). The book's reason is the Death Response: the asker with
  a fit must be able to stop in four (p. 601). The control ask is
  covered because the text makes that call a sign-off after the shape,
  and a control ask on it would contradict that.
- **The control ask is generated literally**, one rule a leaf (11.6):
  the leaf's auction is known, so is the call (the next step over 3NT,
  game and up in a suit shown six or more, and four of a major shown
  five or more). A zoom leaf's 0-2 call is followed by the denial ask
  instead (the count is settled, 1.6), as `kk-relay-asker.bid` does
  today. The arithmetic: a one-suiter shown at 3♠ or at 3NT is asked
  with 4♣; after 1♠, a major two-suiter shown at 4♦ (six spades, five
  hearts) is asked with 4NT, both 4♥ and 4♠ being sign-offs.
- **The denial asks** are the opener-teller copy of 11.5, with the skip
  list per majors shown five or more.
- **The teller passes every non-relay call of the asker from 3NT up**
  (p. 601: responder's sign-offs are final; no overrides). A rule in the
  Grammy module at priority 8: `me.opened, relay.ready, we.captain is
  partner, !asked, partner.last >= 3N` with Grammy's discriminator
  (`shown.H>=5 | shown.S>=5`). `!asked` leaves room for the natural slam
  tries of section 6 when they land (they will set an ask).
- **Placement** (3NT, the 4♦ puppet, natural slam tries, the strain) is
  section 6's shared work, not built for KK either. Until it lands the
  asker's non-relay calls come from the generic fallbacks, as on KK. The
  4♦ puppet is redundant when hearts are opener's major (4♥ is already a
  sign-off); section 6 decides.
- **No super-positive and no zoom past 3NT** (opener capped, p. 601;
  KK's `super_positive` is off anyway). A zoom at an end below 3NT
  stays: the book's Grammy grand on pp. 604-605 shows one (the
  equal-short one-suiter ends at 3♠, so 3NT shows that pattern with
  three or more controls), and the control ask then counts from the
  floor of three.

**Grammy on a 2/1 card** (ruling 6). New treatment
`bidding_conventions/grammy:unlimited_opener` (bool, default false;
label: Grammy also when the 1M opening is not limited by a strong club).
With it, the entry above holds on a card without a strong club. The
book's no-override premise does not hold there; the teller's override
over a sign-off is the 1♣ track's (bid on in keycards when his cards
and the asker's sequence say the controls are there, Ch. 14, p. 227),
which is section 6's work for KK. Until that lands the 2/1 teller passes
like the capped one, recorded as a known weakness of the option.

### 11.3 Two-to-Go (Ch. 20, pp. 594-596)

**The opening.** The book's 2♣ is six or more clubs, 10-15, possibly a
four-card major, never a five-card major (opened as the major, p. 594).
SMP's 2♣ (`precision-1c-opening.bid`) takes 6♣ with a five-card major
too (checked: 1=5=1=6 and 5=1=1=6 hands open 2♣ there today). With
`two_to_go` on, the 2♣ opening gains `S<=4, H<=4` and those hands open
the major (settled by text, p. 594: the structure has no place for
them). The opening change is part of the option and shows in the A/B
(11.8).

**Entry.** `2C:natural_clubs (P) 2D`: game-forcing relay, alerted and
artificial, `sets forcing=game, captain=me`, with game values opposite
10-15 and six clubs (`strength(...) >= game` on the card's measure).
Uncontested only (11.1); over a double SMP's responses stand.

**The other responses** (p. 596), not forcing: 2♥/2♠ natural,
constructive, five or more; 2NT natural invitation; 3♣ a courtesy
raise; 3♦, 3♥, 3♠ natural invitations. Over 2NT or 3♣ an accepting
opener shows a shortness if he has one, otherwise natural bidding (a
4-4 major fit can still be found). The book defines the response set as
part of the track, so with `two_to_go` on these replace SMP's responses
in `precision-2c.bid` wholesale (`!ttg` on them, as KK gated SMP's 1♣
responses). The ranges are ours (the book gives none): 2M 8-11 (SMP's),
2NT 11-12, 3♣ 8-10 with three or more clubs, the three-level suits six
or more with 10-12. Opener's answers over 2NT and 3♣: 3♦, 3♥, 3♠ a
singleton or void there (accepting), 3NT accepting without one, 3♣ over
2NT and pass over 3♣ declining; later calls natural (generic rules).

**Opener's answers** (our layout; calls after `2C (P) 2D (P)` and each
relay). Two-to-Go shows whether there is a second suit, then the second
suit by rank (spades high, hearts middle, diamonds low), then the
shortness, then the pattern (pp. 594-596):

| Node | Answers |
|---|---|
| Type, after 2♦ | 2♥ a second suit; 2♠ and up a one-suiter: KK's one-suiter node after 1♣-1NT at **the same calls** (p. 594), with 5-3-3-2 impossible, so every expansion that does not go through 3♣ starts one pattern later: 6331, 7231, 7321, 7330 at 3♦, 3♥, 3♠, 3NT (the routes through 3♣, the six-card hands with two doubletons and the 7-2-2-2, are unchanged) |
| Second suit, after 2♥ 2♠ | 2NT spades, or six clubs, five diamonds and 1-1 (slow route); 3♣ hearts; 3♦ six clubs and five diamonds with the majors 2-0 (fast route); 3♥ and up diamonds, answered at once with the shortness node's own calls (p. 595) |
| After 2NT 3♣ | 3♦ six clubs, five diamonds, 1-1 (exact); 3♥ and up the shortness node with spades |
| After 3♦ 3♥ | 3♠ and 3NT: the two majors' 2-0 orders, by the same numerical order as Grammy's exact nodes (p. 596) |
| Shortness (after the second suit and a relay; diamonds at once) | 3♥ high-short, relay 3♠, then the patterns from 3NT; 3♠ 7-4-1-1 (exact, the only equal pattern without 5-4-2-2); 3NT and up low-short: 6421, 6430, 7420 at 3NT, 4♣, 4♦ (5-4-3-1 impossible, p. 595) |

The one-suiter low-short expansion now ends at 3NT (7330): an end at
3NT is passable and nothing zooms past it (1.3); the ends below 3NT (the
3♠ ends of the two-doubleton nodes) zoom as on KK. The two-suiter
expansions end at 4♦.

**After the shape.** As Grammy, without the four-of-a-major skip (the
teller has no five-card major). Clubs are always six or more, so
`long6` already makes 5♣ and up sign-offs for the asker (Ch. 14,
pp. 225-229). The teller passes the asker's non-relay calls from 3NT up
(the same rule, discriminator `shown.C>=6, shown.H<=4, shown.S<=4`).

### 11.4 Captaincy, room, engine gaps

- **Captaincy (E4).** `sets captain=me` on the entry relay (2♣, 2♦) and
  on every ask after the shape, as on KK. Nothing new.
- **Room (E5).** `relay.room(call)` computes the next relay as `step(1
  skip 3N long6)`. On Two-to-Go that is right. On Grammy it is wrong in
  one place, the place p. 601 is about: when the next step would be four
  of opener's five-card major, the engine takes 4M for the relay, while
  on Grammy it is a sign-off and the asker does have room. The error is
  on the safe side (the asker signs off one relay early), and the
  check is off by default (`room_check`), so v1 lives with it, recorded
  in the notes.
- **E8 (optional, later): extra sign-offs for `relay.room`.** A second
  argument naming the calls the track adds to the sign-offs:
  `relay.room(4H, 4H 4S)` (the same skip words as `step(n skip ...)`,
  so a rule writes its own track's list). Files:
  `crates/engine/src/eval.rs` (`relay_room` arguments, the term table
  text), `crates/engine/src/relay.rs` (`relay_steps_over` takes the
  extra list), CONTRACT.md and `rbb bid terms --doc`; rule language 11
  (an older engine must refuse the two-argument form). About 1-1.5
  Claude hours. Worth doing when Grammy's room check is first A/B'd.
- **The four-of-a-major skip needs no engine change**: the control asks
  are literal (the generator writes the call), and the generic denial
  asks of 11.5 come in variants conditioned on which majors partner has
  shown five of, each with a literal skip list (`skip 3N long6 4H`).
  A strain word for it (`major5`, like `long6`) would be tidier and
  could ride with E8 if E8 is built.
- **Nothing else.** The answer function, its reading, the floor from a
  zoom, the cap at 7♣, `relay.ready`, `partner.relay.counted` and
  `.more`, and the captaincy key are seat-free and track-free. Gaps
  E8 and up: none required.

### 11.5 Pack layout

| File | Holds |
|---|---|
| `kk_relay/relay-answers.bid` (new, generated) | the 17 generic `step(n)` answer rules (`shows relay.answer = n`), moved out of `kk-relay-answers.bid`. **No `convention` line**: active on every card. Safe, because nothing matches without `asked relay`, which only a track's ask sets; the teller then answers on every track, and we read an opponent pair's relay too |
| `kk_relay/kk-relay-answers.bid` | keeps KK's literal 7-4-1-1 node only |
| `kk_relay/relay-opener-asks.bid` (new, hand-written) | the responder-asker's rules after the control ask, for both tracks: the denial asks (four skip-list variants: neither major shown five or more, hearts only, spades only, both), the 4NT queen shortcut, the room sign-offs. No `convention` line; every context says `!me.opened, partner.opened, !they.bid, answered relay`, so it only ever follows a track's own control ask (KK's asker is the opener and keeps `kk-relay-asker.bid`). KK's treatments read as params |
| `grammy/convention.toml` | the `unlimited_opener` treatment |
| `grammy/grammy-coding.toml` | Grammy's coding table, our wording, page cites |
| `grammy/grammy-entry.bid` | the 2♣ relay, the teller's pass over sign-offs |
| `grammy/grammy-shape.bid`, `grammy-eol.bid`, `grammy-asks.bid` | generated: shape relays and answers, the end-of-line calls with their zooms, the literal control ask (or first denial ask) after every leaf |
| `grammy/grammy.test`, `grammy-shape.test`, `grammy-answers.test`, `grammy.notes.md` | hand-made cases, generated cases, notes with Sources |
| `two_to_go/...` | the same set: `two-to-go-coding.toml`, `two-to-go-entry.bid` (the 2♦ relay, the other responses, opener over 2NT and 3♣, the pass), the generated three, tests, notes |
| `rules/base/responses.bid` | `!grammy_on` on the natural 2♣ responses to 1M |
| `precision_1c/precision-2c.bid`, `precision-1c-opening.bid` | `!ttg` on SMP's responses to 2♣; the 2♣ opening's `S<=4, H<=4` when `two_to_go` is on |
| `alerts.toml` | entries for 1M-2♣ (Grammy) and 2♣-2♦ (Two-to-Go); the rest by the rules' flags |

A module can read another convention's field as a param, so the gates
are `param grammy = bidding_conventions/grammy default false` and so on,
as KK's gates on `precision_1c` do.

### 11.6 The generator

`scripts/gen_kk_relay.py` grows from one table to a list of tracks;
KK's output must stay byte-identical (`--check` on KK first).

1. **A track header** in each table: the root call(s) and their
   `after` form (`1H`, `1S`, `2C:natural_clubs`), the asker's entry relay
   (`2C`, `2D`), the fixed first suit (F = the opened suit), the
   opening's length condition (11.2, 11.3), the module names and the
   track's skip rule after the shape (`major5` on Grammy).
2. **Suits named by role** in the table where a track has one per
   opening: `G = "OM"` (the other major) resolved per opening, so one
   Grammy table serves 1♥ and 1♠.
3. **Drop and renumber.** A pattern node lists its generics in order
   and its first call; the generator maps each to its concrete pattern,
   drops those the opening condition rules out, and numbers the rest
   from the first call (Two-to-Go's 5-3-3-2 and 5-4-3-1, Grammy's
   impossible major pairs). An interior answer whose subtree is empty is
   dropped too; a node left with one pattern becomes a leaf (11.2).
4. **A numeric exact node**: the concrete patterns of a generic with F
   fixed, ordered by the other three suits' lengths read in rank order
   as a number, calls from the first (Grammy's 7-4-1-1 and 5-4-4-0,
   Two-to-Go's 6-5-2-0).
5. **The end of the line** per node from the calls actually used; no
   super-positive ladder on a track (`super_positive = false` in the
   header); zoom calls only for ends below 3NT.
6. **The literal post-shape ask** after every leaf (11.2), with
   `sets relay=controls, captain=me` (or `relay=denial` after a 0-2
   zoom), `when !room_check | kk_room_ok`, priority 6.
7. **Tests**: the leaf and relay cases with the track's root and seats
   (N opens, S relays), opener's hands of the leaf pattern within the
   opening's range (10-15, seeded) and a fixed responder hand that
   cannot be raised to Jacoby (three or fewer in the major); the answer
   walk cases with `relay_call` knowing the track's extra skips.
8. `--check` covers every track's generated files.

### 11.7 Test plan

- **`.test` cases** (own hands; generated, seeded, and a few by hand),
  on `21GF-DEFAULT` with `precision_1c` on,
  `precision_1c:major_responses=two_over_one` and the track's field:
  - every leaf of each track and every relay (generated, as KK's
    `kk-relay-shape.test`): about 160 Grammy leaves over both majors and
    about 40 Two-to-Go leaves;
  - the control ask after each kind of leaf, its 4M skip on Grammy
    (after 1♠, a major two-suiter shown at 4♦ is asked with 4NT), and
    the answer walk to the end for a seeded sample (generated);
  - by hand: the entry and its gates (GF without a four-card fit relays;
    a four-card fit bids Jacoby; a passed hand never relays; over a
    double or an overcall no relay; on a 2/1 card nothing changes unless
    `unlimited_opener`); the zoom on Grammy's 3♠ ends; the teller passing
    3NT and 4M; Two-to-Go's opening change (6♣ with five spades opens
    1♠), its other responses and opener's accept/decline over 2NT and
    3♣; a bid during the relay ending it.
- **Identity.** With every relay field off, `compare --limit 50` over all
  scenarios byte-identical to main and `bid test` over the pack unchanged
  (the shared modules match nothing without a relay ask). With
  `kk_relay` on, KK's generated files and `.test` results unchanged.
- **Priority sweep.** `conv_priority_sweep.py --only grammy,two_to_go`:
  the tracks' follow-ups outrank the generic rules in their auctions
  (Rick, 2026-12-14).
- **Book examples, counts only.** `kk_examples.py --only ch20` over the
  private cache: Ch. 20 holds 7 Grammy examples (pp. 598-605, 2 with
  hands), 2 tagged control ask (pp. 603-604, 1 with hands), 4 Two-to-Go
  (pp. 594-596, none with hands) and 10 others (the competing tables on
  p. 604 and the tracks of pp. 606-614, out of scope). Expect, before
  and after: (a) a rule makes every teller call of the 13 track examples
  (the read check, which needs no hands); (b) the teller's calls agree
  on the examples with hands; (c) asker calls agree up to the first
  natural slam try, which is section 6's placement (one Grammy deal
  turns on one). Report teller and asker agreement apart, mismatches by
  id in the notes.
- **Reading check** (7.2) with the tracks' routes once the tool exists:
  the lengths exact at every leaf, the honour set after the asks.

### 11.8 Evaluation: self A/B (the 7.3 pattern)

BBA plays neither track, so each is judged against ourselves: the same
deals, `Standard-Modern-Precision` (it plays `two_over_one`), the
track's field off and on **for North-South only** (`--ns-set
bidding_conventions/grammy=true`, `.../two_to_go=true`), scored by
`errors_diff.py` for the side that used it, p-weighted contract errors,
both halves agreeing; informs, never blocks.

- **Deals**, targeted (Rick 12-12), about 2,000 each, with stored DD
  tables, under `.rbb-cache/grammy-ab/` and `.rbb-cache/ttg-ab/`,
  PBS-shaped for `self_ab.py`, with `[[ab]]` entries in
  `probes/self-ab.toml`. `rbb select --rotate` over the Pavlicek index
  as the prefilter (Grammy: North 10-15 with a five-card major, South
  12+ with at most three of it; Two-to-Go: North 10-15 with six or more
  clubs, South 12+), then a build step in the pattern of
  `kk_grand_set.py` (`rbb call --batch`): North opens the major (2♣)
  and South's call with the field on is the relay.
- **Report**: the verdict line, the class table, the boards by kind of
  difference (strain, game or partscore, small slam, grand), and the
  decomposition with `kk_relay:control_ask` and `denial_cuebids` off
  (shape only, shape and count, the full relay). Two-to-Go reports the
  boards whose opening changed (six clubs with a five-card major) apart
  from the rest. Grammy also on `21GF-DEFAULT` with `unlimited_opener`,
  as a second row.
- CPU: `cpu-gate.sh -c 4`, overnight or when the machine is free.

### 11.9 Implementation steps (Sonnet)

Claude hours; `./dev-build.sh` only; never `git stash`; the pack is
edited by pull request there. No engine PR is needed.

| # | Step | Where | Hours |
|---|---|---|---|
| 1 | Shared modules: move the 17 answer rules to `relay-answers.bid` (no convention line); write `relay-opener-asks.bid`; KK identity (`gen --check`, `bid test`, `compare --limit 50`) | pack `kk_relay/`, `scripts/gen_kk_relay.py` | 1-1.5 |
| 2 | Generator: track header, role suits, drop and renumber, numeric node, one-pattern leaf, end of line per track, literal post-shape asks, track tests, `--check` for all | `scripts/gen_kk_relay.py` | 3-4 |
| 3 | Grammy table from pp. 597-601, our wording, page cites | `grammy/grammy-coding.toml` | 1-1.5 |
| 4 | Grammy entry: the 2♣ rule and its conditions, the `!grammy_on` gates in `responses.bid`, the teller's pass, `unlimited_opener` in `convention.toml`, hand-made `.test`, alerts entry | `grammy/`, `rules/base/responses.bid`, `alerts.toml` | 1.5-2 |
| 5 | Two-to-Go table from pp. 594-596 | `two_to_go/two-to-go-coding.toml` | 0.5-1 |
| 6 | Two-to-Go entry: 2♦, the other responses and opener's answers over 2NT and 3♣, `!ttg` on SMP's responses, the opening's `S<=4, H<=4`, the pass, `.test`, alerts entry | `two_to_go/`, `precision_1c/` | 1.5-2 |
| 7 | Checks: `bid test`, the priority sweep, identity compare, `kk_examples.py --only ch20` (through `cpu-gate.sh`), notes with Sources for both tracks | | 1-1.5 |
| 8 | Evaluation of 11.8, results in the notes | `probes/self-ab.toml`, `.rbb-cache/` | 2-3 (CPU overnight) |
| | **Total** | | **12-17** |
| (opt.) | E8, `relay.room` extra sign-offs, rule language 11; then `kk_room_ok` on Grammy passes the major's four | engine, pack | 1-1.5 |

Steps 1-2 first (KK identity is their gate); 3-4 and 5-6 can then run
in parallel. Placement (section 6) is not in this list: the tracks get it
when KK does.

### 11.10 Open questions, settled

Settled by the book's text (chapter and page), the rest by our choice
where the book is silent:

| # | Question | Reading adopted | Basis |
|---|---|---|---|
| 1 | Other responses beside Grammy's 2♣ | keep the card's (Jacoby 2NT, the 2/1 suits stay defined) | text, Ch. 20 p. 601: the all-non-forcing scheme is only outlined |
| 2 | Which hands relay | every game force without four-card support; fit hands keep Jacoby and the raises | text, p. 593 (relay for slam and choice of game, only in a game force); the four deals of pp. 602-605 |
| 3 | Four of opener's major after the shape | a sign-off for the asker, both majors when five of each are shown, the control ask included | text, p. 601 |
| 4 | A pattern node with one possible pattern | a leaf, no relay | text, p. 601 (the lone pattern is known) and p. 595 (the lone equal-short pattern) |
| 5 | Impossible patterns | dropped, the rest renumbered from the node's first call | text, p. 601 (Grammy) and p. 594 (Two-to-Go's one-step drop) |
| 6 | Zoom and super-positive on the tracks | zoom at ends below 3NT; no super-positive, no teller override, sign-offs final | text, p. 601 (opener capped); pp. 604-605 (a zoom on Grammy) |
| 7 | Two-to-Go's opening | six clubs with a five-card major opens the major when the option is on | text, p. 594 |
| 8 | Two-to-Go's other responses | the book's set replaces SMP's; ranges ours | text, p. 596 (ranges not given) |
| 9 | Interference | entry off over a double or overcall; during the track as KK (a bid ends it; a double too until KK's generator handles it) | ours: the book's interference page covers only 1♣ (p. 610), p. 593 counts competition against relays; ruling 4 |
| 10 | Grammy on a 2/1 card | the `unlimited_opener` treatment, off; the teller passes sign-offs until KK's override (p. 227) is built | ruling 6; text, Ch. 14 p. 227 for the override |
| 11 | KK treatments on the tracks | read from `kk_relay` (one relay method a partnership) | ours |

**Open questions for Rick: none.** No true tie was left: where the book
offers two schemes (question 1) the other is not specified enough to
build. Two choices of ours he may want to overrule at his next
check-in, neither blocking: the relay taking every no-fit game force
(question 2; the alternative is only slam-interest hands, which needs a
judgment rule we do not have), and Two-to-Go replacing SMP's other 2♣
responses wholesale (question 8; the alternative keeps SMP's and adds
only the 2♦ relay, leaving the invitational hands without a call).

---

## Sources

- Karen McCallum and Kit Woolsey, *KK Relay*, Bridge Winners Press,
  2021, Rick's copy, read in place 2026-12-16. Cited by chapter and
  printed page: Introduction (pp. v-xi); Ch. 3 Overview (pp. 11-20);
  Ch. 4 Hand types (pp. 21-27); Ch. 5 Balanced (pp. 29-53, 12-14 and 15+
  at pp. 37-39); Ch. 6-9 the unbalanced types (pp. 55-132); Ch. 10
  summary (pp. 133-141); Ch. 12 End of the line (pp. 161-187); Ch. 13
  After the shape (pp. 189-223); Ch. 14 Denial cue-bidding
  (pp. 225-311); Ch. 15 Other options (pp. 313-365); Ch. 16 Specialty
  hands (pp. 367-372); Ch. 17 Tips (pp. 373-382); Ch. 20 Other relays
  (pp. 593-614). Nothing quoted, no example hand used; the tables here
  are our own layout of the system's facts.
- The slam reveal inventory, `bcc-worktrees/slam-reveal-inventory`
  (section 1, the book stage by stage; section 4, what `PartnerView`
  holds).
- docs/TRICK-COUNTER.md (rulings 12-16; sections 3, 8, 11.3; stage 1
  merged in #209), docs/slam-bench/SCORER.md (levels), docs/PRIMITIVES.md,
  docs/JUDGMENT-TOOLS.md 1.1a, docs/BIDDING-MODEL.md 2,
  docs/precision-asking-bids.md, docs/precision-plan.md P5.
- Pack: bridge-common-conventions `origin/main` fbb2c7b
  (`kk_relay`, `grammy`, `two_to_go` convention definitions;
  `precision_1c` notes and rules). Engine checks: `rbb bid rules -a "1C
  P"` and `-a "1C P 1H P"` on `cards/bbsa/Standard-Modern-Precision.bbsa`,
  `--rules ../bridge-common-conventions --rules-at origin/main`, rbb
  0.27.0, with each KK field set on: no rule reads them.
- Section 10 (E1 detail): Ch. 12 pp. 162-164; Ch. 13 pp. 189-191;
  Ch. 14 pp. 225-255; Ch. 15 pp. 313-317; Ch. 17 pp. 378-381, read
  2026-12-16. The worked holdings in 10.2 are ours. The example counts in
  10.7 come from `probes/tools/kk_examples.py` over the private cache
  (counts by chapter and topic only).
- Section 11 (Grammy and Two-to-Go): Ch. 20 pp. 593-605 and p. 610,
  read 2026-12-17; Ch. 14 p. 227 (the teller's override, for the 2/1
  option). Engine checks: `rbb bid rules -a "1H P"` and `-a "2C P"`, and
  `explain-auction -a "1H P 2C"`, on Standard-Modern-Precision and
  21GF-DEFAULT, `--rules ../bridge-common-conventions --rules-at
  origin/bottom-review` (the pack's integration branch, with the KK E1-E6
  work), rbb origin/main d31b520 (rule language 10); `rbb call` on six-club
  hands with a five-card major (SMP opens them 2♣). Example counts for
  Ch. 20 from the private cache, by page and topic only. Pack files read:
  `scripts/gen_kk_relay.py`, `kk_relay/` (coding table, generated and
  hand-written modules, notes), `grammy/` and `two_to_go/convention.toml`,
  `precision-2c.bid`, `rules/base/responses.bid`.
- Rick's rulings: 2026-12-16 (build regardless; A/B informs), 2026-12-12
  (the grand-shape count; targeted deal sets), 2026-12-14 (convention
  follow-ups outrank; captaincy as engine state), 2026-10-05 (self A/B
  for conventions BBA does not play).
- `.rbb-cache/slam67/grand-shape.pbn`: profiled 2026-12-16 (10,000 deals,
  grand side 14-31 combined HCP); retired by ruling 8, replaced by the
  recorded set of 7.4.
