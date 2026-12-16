# KK Relay: design for building it

Design note, 2026-12-16. Rick's answers to the eight open questions are
folded in (section 9, "Rulings 12-16"); steps 1-3 of section 8 (no engine
change) are being built, the engine steps are not.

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
| Asks and answers state | `sets ask=kind(...)`, `asked`, `answered` | exists (kinds: `kk_ctl`, `kk_dcb`, `kk_q`) |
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
opener, so it is only offered where the card says so.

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
| 11 | Two-to-Go and Grammy: their difference tables, entries, `.test`; Grammy's sign-off rule (p. 601) | pack `two_to_go/`, `grammy/` | 3-5 |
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
- Rick's rulings: 2026-12-16 (build regardless; A/B informs), 2026-12-12
  (the grand-shape count; targeted deal sets), 2026-12-14 (convention
  follow-ups outrank; captaincy as engine state), 2026-10-05 (self A/B
  for conventions BBA does not play).
- `.rbb-cache/slam67/grand-shape.pbn`: profiled 2026-12-16 (10,000 deals,
  grand side 14-31 combined HCP); retired by ruling 8, replaced by the
  recorded set of 7.4.
