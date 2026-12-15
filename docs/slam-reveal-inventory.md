# What a slam auction reveals: KK Relay against our 2/1 routes

A reading-only inventory for the slam-odds benchmark, which grades what
the asker knows about partner's hand in levels:

| Level | Content |
|---|---|
| L1 | strength band |
| L2 | exact shape |
| L3 | controls by suit |
| L4 | keycards and the trump queen |
| L5 | everything KK Relay would reveal |

Section 1 sets out L5 from the book. Section 2 does the same for our 2/1
routes in the rules pack, section 3 maps both onto the levels, and section 4
says what the engine's `PartnerView` (crates/engine/src/slam.rs) can hold.

**Sources.** Karen McCallum and Kit Woolsey, *KK Relay* (Bridge Winners
Press, 2021), Rick's private copy. It is copyrighted, so this note cites
chapter and page only and describes the system in its own words: it
quotes nothing and reproduces no tables. Precision: Neill, *Standard
Modern Precision*, Rick's private copy, cited by page in the same way.
Rules: bridge-common-conventions `origin/bottom-review` at 57e20a3
(every cited file unchanged since 0e1d0a6), cited as file:line. Engine:
rusty-bidding-bot `main` at f367d26 (rbb 0.27.0). Every pack citation
was checked with `rbb bid rules` and `explain-auction`; see
"Verification" at the end of section 2.

Terms used below. The **asker** is the 1♣ opener, who relays; the
**teller** is the responder, who describes. **Controls** count an ace as
2 and a king as 1.

---

## 1. KK Relay, stage by stage

KK Relay is a strong-club relay system. After 1♣ and a positive
response, the 1♣ opener relays (usually the cheapest step) and the
responder describes his hand in coded steps. The order is fixed: shape
first, then a control count, then where the aces and kings are, then
queens, then jacks. Shape comes first because the book puts it first
(Ch. 3, p. 11). The inventory below assumes a positive response; the
1♦ negative (0-8 HCP) is not a relay hand (Ch. 4, p. 22).

### Stage 0: the first response (hand type and a strength floor)

Ch. 4, pp. 21-27; summary Ch. 10, pp. 133-140.

- **Shape:** one of five hand types: balanced (4333, 4432), one-suiter,
  short two-suiter (5+ and exactly 4), long two-suiter (5-5 or 6-5), or
  three-suiter (4441, 5440). The first response names the suit shown
  first, in a fixed order with 4-card majors first, or says "balanced".
  Hands with an 8-card suit, or twelve cards in two suits, are not in
  the structure: the teller re-sorts them to the nearest shape it has
  (Ch. 3, p. 12; Ch. 4, p. 21).
- **Strength:** 9+ HCP and game forcing for an unbalanced hand. A
  balanced hand falls in one of three bands: 9-11, 12-14 (a response of
  its own), or 15+ with at least 4 controls (Ch. 5, pp. 29, 37-39). A
  15+ hand with fewer than 4 controls shows 12-14.
- **Specific cards:** none.
- **Unknown:** everything else. An unbalanced hand has no upper limit.

### Stage 1: shape relays down to the exact pattern

Balanced: Ch. 5, pp. 29-39. One-suiters, two-suiters and three-suiters:
Ch. 6-9, pp. 55-132. Summary of every sequence: Ch. 10, pp. 133-141.

The second relay sorts the hand type: for a two-suiter, which second
suit, short or long, and which suit is the four-card one. The next relay
locates the shortness: high, middle or low, or "equal" (no single
shortest suit). At the **pivot point**, the lowest shortness step and
usually 3♦, both the hand type and the shortness are known, and the last
steps fix the exact pattern in numerical order. The balanced
hands use a colour / rank / 4333 / shape split, and the doubleton is
named last (Ch. 5, pp. 29-35).

- **Shape:** **exact** pattern (e.g. 1=4=5=3) at the exact-shape-showing
  call. That call is 3♥ or lower for most hand types, and up to 4♣ for
  the rare extreme ones (Ch. 3, pp. 12-13; Ch. 10, p. 141).
- **HCP / controls:** nothing new from the shape steps. The exception is
  the top shape step (end of line, Ch. 12, pp. 161-174). There the
  teller may skip ahead and fold a control count into the shape call: a
  low end-of-line call shows 0-2 controls, the next step 3+. A
  "super-positive" (4 controls and 13+ HCP, or 5+ controls) bids past
  3NT, so that it cannot be passed there, and shows its exact control
  count as it does so (Ch. 12, pp. 165-171).
- **Specific cards:** the shape steps reveal none, with one exception.
  A 4441 hand says whether its singleton is an honour (A, K or Q) or a
  small card (Ch. 10, p. 134; Ch. 12, p. 167).
  The two specialty openings also show suit quality: a solid suit
  (AKQJ six or AKQT seven) and a semi-solid major (three of the top
  four, six long). Both are optional (Ch. 16, pp. 367-370).
- **Unknown after stage 1:** all honour locations; HCP of an unbalanced
  hand beyond 9+ (and beyond "not super-positive" when the end-of-line
  zoom was used).

### Stage 2: the control ask (strength in controls)

Ch. 12, p. 161; Ch. 13, pp. 189-192.

The asker's next step after the shape is complete asks for controls:
first step 0-2, then 3, 4, 5 and so on. A bare king does not count
toward the total (p. 189). When an earlier zoom has already bounded the count, the steps
start from that floor (p. 190). The **weak relay** is a cheaper
alternative when the shape ends at 3♦ or lower. It asks only "super-positive
or not?" and gives the exact count only when the answer is yes
(Ch. 15, pp. 318-319).

- **Shape:** unchanged (exact).
- **Controls:** **exact total** (except within the 0-2 step, which DCB
  later splits into 1 and 2: Ch. 14, p. 239).
- **HCP:** still a band. Balanced: the opening band. Unbalanced: 9+,
  with the super-positive split.
- **Specific cards:** none located yet. The count plus the asker's own
  hand often narrows the possibilities (Ch. 3, pp. 17-19).

After the count the asker may sign off, make a natural slam try, or ask
RKC in any of the teller's suits by length order ("Woolberry", Ch. 13,
pp. 196-197). The RKC route gives keycards and the trump queen in the
usual way (L4) instead of DCB's map.

### Stage 3: denial cue-bidding (DCB), the aces and kings

Ch. 14, pp. 225-236 (mechanics), p. 239 (0-2 controls), pp. 240-241
(shortcuts).

With the count known, a further relay opens **denial cue-bidding**. The teller goes
through his suits from longest to shortest (equal lengths: the higher
suit first). In each suit, holding exactly one of the ace and king
counts as a yes, and holding neither, or both, counts as a no. He bids
the step that marks his first no. The rules that save room:

- a **singleton is never scanned** (so a singleton king is invisible,
  and a singleton ace is found by elimination from the count);
- the **shortest suit is never scanned** for aces and kings, even a
  doubleton or tripleton;
- with a singleton or void, **only the two longest suits** are scanned;
  the third follows from the control count (pp. 231-236);
- once all of the counted controls are accounted for, the teller moves
  on to the queens without being asked (pp. 240-241).

"Neither or both" in a scanned suit is resolved by the control count,
by the asker's own hand, or by the next scan.

- **Shape:** exact (unchanged).
- **Controls:** **every ace and king located by suit**, through the
  scans, the count and the asker's own 26 cards. A singleton king is the
  exception: it is not counted and not scanned.
- **Unknown:** queens, jacks, spot cards; a singleton king.

### Stage 4: "Queensland", the queens

Ch. 14, pp. 237-238, 240-241; reached early by the **Early Train to
Queensland** (4NT after a 4-level answer of 4+ controls), Ch. 15,
pp. 313-317.

The teller goes back to his longest suit and scans for queens in the
same way, through **every suit except a singleton**. A singleton queen
is never shown.

- **Specific cards:** each queen in a suit of two or more cards, the
  trump queen included whichever suit becomes trumps.
- **Unknown:** jacks, spots, a singleton queen or king.

### Stage 5: "JackScan", the jacks

Ch. 14, p. 238.

The same scan again, for jacks, every suit except a singleton. **Tens
are never shown.**

### Stage 6: "SingKingScan", a singleton king

Ch. 14, pp. 239, 254-255.

With a known singleton, and only after the jacks, one more relay asks
whether the singleton is the king. A bare queen or jack is never
looked for. Teller has two other ways to show a singleton king. He
can re-sort his shape at the outset (show Kx in place of a singleton K
and a small card elsewhere, never shortening a major), or he can
override the asker's final call (Ch. 14, pp. 233-234, 251-254).

### Room: how far a real auction gets

Every scan costs steps. Relays and DCB run up to 6♠ (p. 228), and the
asker must stop where a "death response" (an answer one step below his
intended contract) could still be handled (p. 226). A teller's 6+ suit
turns the next step in it into a sign-off, which costs one step
(pp. 225-229). So the full sequence is often cut short: the asker gets
what he needs for the decision and then places the contract (p. 13,
pp. 255-256). The worked example in the Introduction (pp. v-xi) reaches
every honour from the ace to the jack.

### The finest state: what a complete relay reveals of the teller's 13 cards

At the end of a complete relay (shape, count, DCB, Queensland, JackScan,
SingKingScan, all with room to spare) the asker knows:

1. **The exact pattern**, e.g. 1=4=5=3. Exceptions: an 8-card suit and
   a 12-card two-suiter are re-sorted, and the teller may have shown a
   singleton king as a doubleton.
2. **Every ace and king**, by suit. A singleton king shows up only
   through the last scan or a re-sort.
3. **Every queen and jack** in a suit of two or more cards.
4. **A singleton king**, if the last scan was reached. Not a singleton
   queen or jack.
5. **HCP**, which follow from 2-4 (exact, apart from a singleton Q or
   J).
6. **What stays unknown:** the **tens and spot cards** (which spots fill
   each suit). That is 13 minus the honours shown, so typically 8-10 of
   the 13 cards are known only as "small". Also unknown: a singleton
   queen or jack.

In short: exact shape plus every A-K-Q-J except a singleton Q/J,
nothing below the jack. On a typical hand that names the teller's
honours card by card. This is **L5**.

---

## 2. Our 2/1 routes (the rules pack, `origin/bottom-review`)

The modules involved, and what each tells the asker about partner. Cited
lines are in bridge-common-conventions at 0e1d0a6. The default card,
21GF-DEFAULT, plays splinters, control bids (`Cue bid = 1`), Jacoby 2NT,
RKCB 1430 with the 5NT king ask, and Gerber (cards/bbsa/21GF-DEFAULT.bbsa).

### 2a. After a splinter and control bids

**The splinter** (conventions/bidding_conventions/splinters/splinters.bid):

- Responder's 1M-4x (or 1♥-3♠): **4+ trumps, a singleton or void in x**
  (splinters.bid:81-95, 64-79). Strength: a limited raise. It is bid
  with 10-12 HCP and 13+ support points, and partner reads 10+ HCP; a
  passed hand bids it with 10-11 (comment at splinters.bid:340-344,
  `limit=splinter`). By default the singleton holds
  **no honour** at all, A, K, Q or J (`spl_short`, splinters.bid:352;
  style comment at 340-351), so a splinter singleton is known to be
  small. A void and a singleton look the same.
- Opener's splinter after 1x-1M: **4 trumps, ≤1 in y, 16-21 HCP**
  (19+ support points) (splinters.bid:132-143). Over a 2/1: 14+ HCP
  (splinters.bid:362-364).
- Partner over the splinter: 4M is no slam interest. A control bid
  (or 4NT) shows working values above a threshold, counted without the
  honours wasted in the short suit (splinters.bid:166-202, 208-245,
  254-333).

**Control bids** (conventions/bidding_conventions/control_bids/control-bids.bid;
definitions in rules/slam/slam-entry.bid):

- Majors only. A game force (or a limited raise, or the 2/1
  one-level slam try) with a major agreed. The cheapest control is bid,
  and skipping a suit denies a control there (control-bids.bid:28-58,
  66-94, 100-132, 149-177, 208-226).
- **What one control bid shows:** under the default style
  `first_or_second_round`, a "control" in the suit is **the ace, the
  king, a singleton or a void** (`controlled`, slam-entry.bid:132). A
  singleton or void in a suit partner has shown four of does not count.
  The bid does not say which of the four it is. Under `first_round` it
  is the ace or a void; under `traditional` a first cue is first-round
  and a repeat is second-round, the king or a singleton
  (control-bids.bid:313-361, `second_round` at 327).
- **What skipping shows:** no control (by that definition) in every
  side suit cheaper than the one bid (control-bids.bid:49-54; the
  engine records `partner.denied(x)`). Continuing past a suit that
  partner denied promises it (`denials_promised`, slam-entry.bid:147-152).
- **Past game:** first-round controls only, the ace or a void
  (control-bids.bid:279-306, 408-436; `first_round`, slam-entry.bid:135).
- **4M:** a sign-off, no further control to show (control-bids.bid:307-311).

So after a splinter and a round or two of control bids, the asker
knows of partner:

- **Shape:** a class. Trump length floor (4+), one known short suit
  (≤1, singleton or void not separated), nothing else about the side
  suits.
- **Strength:** a band from the splinter (responder 10-12, a passed
  hand 10-11; opener 16-21, or 14+ over a 2/1), with a slam-try
  threshold if partner moved.
- **Controls:** per suit, a yes or no for "some control" (A, K,
  singleton or void) in the suits the dialogue passed. That is a set
  over four kinds of holding, not a card; suits above the last cue are
  unknown.
- **Specific cards:** none directly. The splinter's small singleton
  rules out honours there.
- **Unknown:** exact shape, which control (A or K) in each cued suit,
  side queens and jacks, the trump honours beyond what RKCB later
  shows.

### 2b. After RKCB, the queen ask and specific kings

rules/slam/rkcb-1430.bid. The ask is 4NT with a suit agreed or implied
(rkcb-1430.bid:102-152, 165-311, 328-355).

- **Keycard answers** (rkcb-1430.bid:360-385): 1430 or 0314 by the card,
  plus the `minor_0314` swap. The steps are {1 or 4}, {0 or 3},
  {2 or 5 without the queen}, {2 or 5 with the queen, or ten trumps
  between us} (the 5♠ lines, 378 and 384). The ambiguous count is
  settled by the asker's own keycards or the deck limit, and the
  answerer corrects a sign-off with the higher count
  (rkcb-1430.bid:584-587).
- **Queen ask** (rkcb-1430.bid:589-614 ask, 654-713 answers): after 5♣
  or 5♦ the next step except trumps asks for the trump queen. No queen:
  sign off in trumps. The queen: bid the **cheapest side king below the
  trump suit**, or 5NT with none (`q_mine` counts ten trumps between us
  as the queen, rkcb-1430.bid:614).
- **King ask by 5NT** (rkcb-1430.bid:452-465): the **number** of side
  kings (`side_kings`, rkcb-1430.bid:459). With
  `king_ask_specific` (rkcb-1430.bid:486-510) and a major as trumps it
  is the **cheapest side king below six of trumps** (6♣, 6♦, 6♥ (spades
  trumps), or six of trumps with none). The asker can then ask for one
  named king, and the answer is seven with it, else the next king up,
  else six (`king_in`, rkcb-1430.bid:519-571). The default card plays
  the count style (`King ask by 5NT = 1`, no specific flag).
- **Gerber** (conventions/bidding_conventions/gerber/gerber.bid): over
  notrump, aces by count (4♦ 0/4, 4♥ 1, 4♠ 2, 4NT 3, gerber.bid:175-179),
  then kings by count (gerber.bid:211-215). No queens, no locations.

After RKCB plus the queen ask and specific kings, the asker knows:

- **Keycards:** the exact count of aces plus the trump king (the 1/4
  and 0/3 pairs settled by the asker's own hand); which aces they are is
  not said.
- **Trump queen:** yes or no (ten trumps between us counts as yes).
- **Kings:** the count (5NT count style), or one or two specific side
  kings (specific style, majors only); the rest are bounded but not
  located.
- **Not revealed:** shape beyond the auction so far, side queens,
  jacks, which aces partner holds, A versus K in a suit.

### 2c. After Jacoby 2NT

rules/majors/jacoby-2nt.bid. We play it: on by default on 21GF-DEFAULT
(`Jacoby 2NT = 1`), off for a passed hand.

- 1M-2NT: **4+ trumps, game force, 13+ support points**
  (jacoby-2nt.bid:16-21).
- Opener's answers (jacoby-2nt.bid:24-29):
  - 3x (x not M): a singleton or void in x. Strength not shown.
  - 4x: a good 5-card side suit.
  - 3M: 18+ HCP, no shortness.
  - 3NT: 15-17 HCP, no shortness.
  - 4M: ≤14 HCP, no shortness.
- Responder over the shortness: 4NT keycard when the working count
  (honours opposite the short suit discounted) reaches slam
  (jacoby-2nt.bid:38-50; `working_slam`, slam-entry.bid:187).
  Otherwise the slam modules decide (control bids, game). Opener over
  responder's 4M goes on with extras (jacoby-2nt.bid:62-87).

So after Jacoby 2NT the asker knows **one** of:

- shortness in a named suit (class shape, strength open);
- a five-card side suit of quality (class shape);
- a strength band with no shortness (class: no singleton or void).

Never the exact pattern. Then control bids and RKCB add sections 2a-2b.

### 2d. Routes that do reach exact or near-exact shape (L2)

The slam routes above never give the pattern. A few of our conventions
do. They are rare, but when they come up the odds function should see
what they showed. In the table, **full** L2 means all four lengths are
known. **Partial** means some suits are pinned and the rest are a short
list of patterns. "Card" says when the route is in play. **Engine
reading** is what `explain-auction` ends with for the bidder (rbb 0.27.0,
2026-12-15). Where it differs from the meaning, it is marked as a
disagreement (also listed at the end of this section).

| Route | Card | What the calls mean, suit by suit | Engine reading | L2 |
|---|---|---|---|---|
| **Mini-Roman 2♦**, then the 2NT ask (mini-roman.bid:34-42 opening, rule at :39; ask :48; answers :100-103) | `mini_roman_2d` | 11-15 HCP, 4-4-4-1 or 5-4-4-0, the five in a minor (the define at :34). The answer 3x names the short suit x (0-1). The other three suits are 4+, and at most one of them, a minor, is five. Short ♥ is 4=1=4=4, 4=0=5=4 or 4=0=4=5. Every suit is known to within one card; singleton against void is open. | **Disagrees.** After 2♦: 11-15 HCP only, no lengths. After 3♥: ♥0-1, and ♠ ♦ ♣ **2-8** each (should be 4-5). After 3♣: ♣0-1 only. The three-suiter shape (a disjunction) does not reach the per-suit ranges. | **Partial**, near-full, by the rules; the engine keeps only the short suit |
| Mini-Roman with **Rowberg** (mini-roman.bid:121-300) | `mini_roman_2d:rowberg`, default off | Shape as above. **Correction to the brief:** the basic 2NT ask already locates the shortness. The ask rule without Rowberg is at :48, and the answers at :100-103 serve both; the engine gives the same four answers with Rowberg on and off. Rowberg makes the ask invitational and adds strength steps and 1430 asks in the three long suits (:144-236). It adds no shape. | As above | **Partial** |
| **Precision 2♦** opening (precision-2d.bid:42-49, rule at :48) | `precision_2d` | 11-15, short diamonds: 4=4=1=4 or 4=4=0=5. With `shapes = with_4315` 4=3=1=5 and 3=4=1=5 are added (:38-43; Neill p. 81, p. 83). | SMP card: ♠3-4 ♥3-4 ♦0-1 ♣4-5 | **Partial** |
| Precision 2♦ - 2NT, **Bridge Bum** answers (precision-2d.bid:89-103) | `precision_2d`, not `precision_1c` | Each answer names the pattern: 3♣ 3=4=1=5, 3♦ 4=3=1=5, 3♥/3♠/3NT 4=4=1=4 by strength (3NT with the ♦A or ♦K), 4♣/4♦ 4=4=0=5 by strength. | Confirmed: e.g. 3♦ gives ♠4 ♥3 ♦1 ♣5, and 4♣ gives ♠4 ♥4 ♦0 ♣5 | **Full** |
| Precision 2♦ - 2NT, **SMP** answers (precision-2d.bid:105-145, rules at :113-125 and :139-145; Neill pp. 83-84) | `precision_1c` (SMP card) | Maximum: 3♥ 4=3=1=5 or 3♠ 3=4=1=5; 3♦ 4-4 majors (4414 against 4405 open). Minimum 3♣, then 3♦ asks: 3♥/3♠ the three-card major, 3NT 4-4. Neill's optional split of 4414 and 4405 (note 7, p. 84) is not written (:105-110). | Confirmed: 3♥ gives ♠4 ♥3 ♦1 ♣5; 3♦ gives ♠4 ♥4 ♦0-1 ♣4-5 | **Full** (4315/3415), **partial** (one card in ♦/♣) |
| Precision 1♣ - 1♥ - **2♠**, 2NT asks the singleton (precision-1c-after-1h.bid:51, ask :67, answers :71-74; Neill p. 41) | `precision_1c` | 2♠ is some 4-4-4-1. The answer names the singleton. | Confirmed: after 3♦, ♠4 ♥4 ♦1 ♣4 | **Full** |
| Precision 1♣ - **2♠**, responder 4441 (12+ at precision-1c-responses.bid:68, passed hand 8-10 at :91); opener's 2NT asks (precision-1c-after-1h.bid:78, answers :83-86; Neill p. 45) | `precision_1c` | As above, responder holding the 4-4-4-1. | Rules confirmed | **Full** |
| **Modified Jacoby 2NT**, opener's rebid (modified-jacoby-2nt.bid:37-55) | `modified_jacoby_2nt` | 4M (:37): minimum 5-3-3-2. 3♥ (:46): 15+ 5-4-2-2; 3♠ asks (:279) for the four-card suit (answers :411-413), which pins **5422 by suit**. 3♠ (:49): 15+, six or more trumps, no singleton or void, so **6-3-2-2 or 7-2-2-2** with the three-card suit unnamed. 3NT (:52): 15+ 5-3-3-2. 3♦ (:43): 15+, shortness; 3♥ asks which (:272, answers :360-372), and a void is located by 3NT (:395, answers :401-403). 4x (:54): a good five-card side suit. | 5422 after the ask: ♠5 ♥2 ♦2 ♣4 (full). 3NT and 4♠: ♠5, others 2-3. Singleton ♦: ♦1, ♥1-5, ♣2-5. **Disagrees** on 3♠: ♠6-8 but ♥ ♦ ♣ **0-6** each; "no singleton or void" does not reach the ranges (should be 2-3) | **Full** (5422), **partial** (the rest) |
| Modified Jacoby, the **minimum** branch (3♣ :40, then 3♦ asks :262; answers :287-302) | as above | The same schedule. Responder asks only with 15+ HCP (:243-268, Rick 2026-11-07). After the minimum's 5-4-2-2 responder never asks for the four-card suit (:321-323). The engine offers only the 4NT keycard ask there (:446). | Confirmed | **Partial** |
| **2/1 opener's pattern**: 1M - 2x - new suit (rebids.bid:680-845; Bergen style, the default, :135-141) | 2/1 cards | A new suit shows M 5+ and the suit 4+, the 54xx class. Under Bergen a 2M rebid shows six, so the new suit **caps M at five**. A jump shift after a 2/1 shows 5-5 (rebids.bid:2086). Three-card support for responder's suit after opener's own rebid exists only below 3NT (rebids.bid:2069-2078: `cheapest_rank(x) <= 18`). | 1♠-2♣-2♥ (:761): ♠5 ♥4-5 ♦0-3 ♣0-3. 1♠-2♣-2♦ (:760): ♠5 ♦4-5 ♥0-4 ♣0-4. 1♠-2♦-3♥ (:2086): ♠5-7 ♥5-6, minors 0-3. **No rule** completes the pattern: after 1♠-2♣-2♥-2NT opener's 3♦ has no rule (the engine offers 3NT, 4NT, 6NT at rebids.bid:627-635) | **Partial**: two suits pinned within a card or two |

### 2e. The common two-suited sequences

These carry most of the L2 information in practice, because they are
frequent. **Frequency** is the share of 100,000 random deals on which
the sequence type occurs in our own uncontested auctions. The deals are
Random_Pavlicek_21GF on 21GF-DEFAULT, from the compare JSON
`bcc-worktrees/prim-runs/k100-CTSbase.json` (2026-12-10, rules of that
date). The counting method is at the end of this section. The ranges are
the engine's (`explain-auction`, rbb 0.27.0, pack 57e20a3, 21GF-DEFAULT)
for the bidder at the end of the shown sequence.

| Type | Sequence | Rule | Engine ranges (♠ ♥ ♦ ♣) | Two suits known | Open | Frequency |
|---|---|---|---|---|---|---|
| **6-4** (first suit rebid after a new suit) | 1♥-1♠-2♣-2♠-3♥ | rebids.bid:959, "invitation, six or more ♥, 16-18" | 0-2, 6-7, 0-3, 4-5 | ♥ six, ♣ four | doubleton against singleton in ♠/♦ (2-1, 1-2, 3-0 shapes) | opener 0.51% (all 6-4 repeats), responder 0.06% |
| 6-4 | 1♥-1♠-2♣-2NT-3♥ | rebids.bid:2038, "six or more hearts, not a maximum" | 0-3, 6-7, 0-3, 4-5 | ♥ six, ♣ four | as above | (in the 0.51%) |
| 6-**3+** | 1♥-1NT-2♣-2♦-2♥ | rebids.bid:955, "six or more ♥, to play" | 0-4, 6-8, 0-4, 3-6 | ♥ six; ♣ only 3+ (over the forcing 1NT, 2♣ may be three) | the other two, and ♣ 3 against 4 | (in the 0.51%) |
| 6-4 per Rick, but **5+** in the engine | 1♥-1♠-2♣-2♦ (fourth suit)-2♥ | fourth-suit-forcing.bid:83, "Five or more ♥" | 0-2, **5-7**, 0-4, 4-6 | ♥ five+, ♣ four+ | ♥ five against six | (in the 0.51%) |
| **5-5** (second suit bid twice) | 1♥-1♠-2♣-2♦ (fourth suit)-3♣ | fourth-suit-forcing.bid:85, "Five or more ♣ as well" | 0-2, 5-7, 0-3, 5-6 | ♥ and ♣ five+ | 5-5 against 6-5; doubleton against singleton | opener 0.25%, responder 0.03% |
| 5-5 | 1♥-1♠-2♣-2NT-3♣ | **no rule** | (after the no-rule call: 0-3, 5-7, 0-3, 5-6) | as above | as above | (in the 0.25%) |
| 6-5 / 5-5 (Rick's 1♥, 2♠, 3♠) | 1♥-1NT-2♠ (reverse)-2NT-3♠ | **no rule** | (0-2 ♣/♦, ♠5, ♥6-7 after the no-rule call) | ♥ and ♠ | the minors | (in the 0.25%) |
| 5-5 | 1♦-1♠-2♥ (reverse)-2NT-3♥ | **no rule** | (♠0-2, ♥5, ♦6-7, ♣0-2) | ♦ and ♥ | the black suits | (in the 0.25%) |
| 5-5 | 1♦-1♠-3♣ (jump shift)-3♦-4♣ | **no rule** | (♦5-7, ♣5-6, majors 0-3) | ♦ and ♣ | the majors | (in the 0.25%) |
| **Reverse** | 1♥-1NT-2♠ | rebids.bid:403, "Reverse: 4+ spades, longer hearts, 17+" | 4-5, 5-7, 0-4, 0-4 | ♥ longer than ♠ | the minors | 1.35% (all reverses) |
| Reverse | 1♦-1♠-2♥ | rebids.bid:332 | 0-3, 4-5, 5-7, 0-4 | ♦ longer than ♥ | ♠/♣ | (in the 1.35%) |
| **Jump shift** | 1♦-1♠-3♣ | rebids.bid:335, "jump shift, 4+ clubs, 19+" | 0-3, 0-4, 4-7, 4-6 | ♦ and ♣ (4+ each) | the majors | 0.94% (includes opener's splinters) |
| Jump shift after a 2/1 | 1♠-2♦-3♥ | rebids.bid:2086, 5-5, good suits | 5-7, 5-6, 0-3, 0-3 | ♠ and ♥ | the minors | (in the 0.94%) |
| New suit after a 2/1 | 1♠-2♣-2♥ | rebids.bid:761 (Bergen) | 5, 4-5, 0-3, 0-3 | ♠ five, ♥ four+ | the minors | 1.64% |
| Plain new suit (for scale) | 1♠-1NT-2♣; 1♦-1♠-2♣ | rebids.bid | 5+ and 4+ (minors less) | two floors | the other two | 8.30% |

**What this says.** The repeat sequences (6-4, 5-5) are rare: under 1% of
deals together. They pin two suits within a card, but four of the five
5-5 lines checked have **no rule** for the repeat call. The first-round
two-suiters are much more frequent: reverses, jump shifts and new suits
after a 2/1, about 4% of deals together. They are where most two-suit
L2 information enters our auctions. The plain new suit, at 8%, adds a
floor and little more.

**Counting method.** Our side's auction uncontested. Three consecutive
calls by one player, X - Y - X (6-4) or X - Y - Y (5-5), with no notrump
among them. Y and the third call are not suits partner has bid or raised
before the third call. Y is not the fourth suit, i.e. our side had not
already bid the other three. The second-call types are classed against
responder's first call: a jump, a 2-level reverse, a new suit after a
2/1, or other. The scripts are in the session scratchpad (not
committed): `patterns.py` and `second.py`, which take any compare JSON.

### Verification (2026-12-15)

Every pack citation in this document was checked against the engine:
`rbb bid rules --rules-at origin/bottom-review` and `explain-auction`,
with rbb 0.27.0 built from main f367d26, pack 57e20a3. All cited files
are unchanged since 0e1d0a6. Cards: 21GF-DEFAULT; `--set
bidding_conventions/mini_roman_2d=true`, `.../precision_2d=true`,
`.../modified_jacoby_2nt=true`; Standard-Modern-Precision.bbsa.

- **Confirmed (rules offered where cited, with the stated meaning):**
  - splinters (splinters.bid:82, follow-ups :209, :228, :244);
  - control bids: opening :67-88, answers :258-310;
  - Jacoby 2NT: :17, answers :25-29, 4NT :39, after 4M :65 and :68;
  - RKCB: answers :366-384, queen ask :617, queen answers :655-700,
    king count :462-465;
  - Gerber :54, :176-179, :212-215;
  - Mini-Roman :39, :48, :100-103, the same with Rowberg;
  - Precision 2♦ in both answer styles, and the 4441 relays
    (1♣-1♥-2♠-2NT, 1♣-2♠-2NT, the passed hand's 2♠ at :91);
  - Modified Jacoby at every relay step;
  - the 2/1 new suits and jump shift;
  - the 6-4 and reverse rows of 2e.
- **Disagreements, engine against the rules' stated meaning:**
  1. **Mini-Roman's three-suiter shape is not kept.** After 2♦ the
     engine knows only 11-15 HCP. After the shortness answer the three
     long suits read 2-8, not 4-5.
  2. **Modified Jacoby 3♠ "no singleton or void"** does not narrow the
     side suits (0-6 each; should be 2-3 given six or seven trumps).
  3. **1♥-1♠-2♣-2♦ (fourth suit)-2♥ reads ♥5-7**, not six. It answers
     the fourth suit with "five or more", which sits against Rick's
     2026-10-16 ruling that a major rebid reads six in any context.
  4. **No rule** for the repeat calls 1♥-1♠-2♣-2NT-3♣,
     1♥-1NT-2♠-2NT-3♠ (Rick's 6-5 / 5-5 example),
     1♦-1♠-2♥-2NT-3♥, 1♦-1♠-3♣-3♦-4♣. Opener's pattern completion
     1♠-2♣-2♥-2NT-3♦ also has no rule.
- **Citation corrections made:**
  - the passed hand's 4441 response is at :91, not :92;
  - the 2/1 jump-shift rule is rebids.bid:2086;
  - 1♥-1NT-2♣-2♦-2♥ shows 6-3+, not 6-4.

---


## 3. The levels

The cells say what each route settles at its best. **Between** marks
our information that falls between two levels.

| Level | KK Relay (book) | Splinter + control bids | RKCB + queen ask + kings | Jacoby 2NT |
|---|---|---|---|---|
| **L1** strength band | Balanced: 9-11 / 12-14 / 15+ (Ch. 5, pp. 29, 37-39). Unbalanced: 9+, split by super-positive (Ch. 12, pp. 165-171). | Yes: splinter range by route, responder 10-12 HCP (splinters.bid:64-95), opener 16-21 (132-143); slam-try threshold if partner moves (166-333) | Implied by the auction before 4NT only | Yes: ≤14 / 15-17 / 18+ without shortness (jacoby-2nt.bid:27-29); open after a shortness answer |
| **L2** exact shape | **Exact** pattern by the pivot / end-of-line call (Ch. 5-10, pp. 29-141) | **Between L1 and L2:** trump floor and one short suit (≤1, singleton or void not separated) | No | **Between L1 and L2:** one short suit, or a 5-card side suit, or "no shortness" |
| **L3** controls by suit | Exact count (Ch. 13, pp. 189-190), then every A and K located by DCB (Ch. 14, pp. 229-236) | **Between L2 and L3:** per suit "a control or not" (A, K, singleton or void, `controlled` slam-entry.bid:132) for the suits the dialogue reached. Not A versus K; first-round only past game. | Aces by count only, inside the keycards; kings by count or one or two specific side kings (rkcb-1430.bid:452-571) | No |
| **L4** keycards and trump queen | Implied by the count and the DCB map plus Queensland (Ch. 14, pp. 237-238), or asked directly by Woolberry RKC (Ch. 13, pp. 196-197) | No (only through a later RKCB) | **Yes:** keycards exact once the asker resolves 1/4 and 0/3 (rkcb-1430.bid:360-385). Trump queen yes or no, with ten trumps counting as the queen (654-713). | Through the RKCB that follows (jacoby-2nt.bid:39-50) |
| **L5** KK Relay | Exact shape, every A/K/Q/J in suits of 2+, a singleton K by the last scan. Spots and singleton Q/J unknown. (Ch. 14, pp. 237-239, 254-255) | No | **Between L4 and L5:** one or two named side kings, never side queens or jacks, never the exact shape | No |

**L2 outside the slam routes** (section 2d): Mini-Roman's 2NT ask
(partial, near-full), Precision 2♦ (full under the Bridge Bum answers;
full or one card short under SMP's), the Precision 4441 relays (full),
Modified Jacoby's 5422 ask (full) and its other answers (partial). The
common two-suiters (section 2e) are partial: two suits' floors, with
the repeat sequences pinning them within a card.

The slam routes themselves never reach L2: no 2/1 slam route gives the
exact pattern. The
most they get is a **class shape plus per-suit controls**: a splinter or
Jacoby shortness, then control bids. That is below L2 on shape and
below L3 on controls, because "control" lumps A, K, a singleton and a
void together. What we do have at L4 (keycards, trump queen) and the
step toward L5 (specific kings) the relay also has, and in finer form.
KK reaches L4 and L5 because it reaches L2 and L3 first; ours reach
L4 directly without them.

**Benchmark weighting.** Report each level's value together with how
often it is available: the gain in slam decisions from knowing that
level, times the frequency of the auctions that reveal it. The rare
exact-shape routes (2d) may be worth a lot per deal and little per 100
deals. The common two-suiters (2e: about 4% of deals at the second
call, under 1% for the repeats) may be worth less per deal and more in
total. A level's score in the benchmark should be the product, per 100
random deals, with the frequency column measured on our own auctions
(the 2e method) for each route.

---

## 4. What `PartnerView` can hold

`PartnerView` (crates/engine/src/slam.rs:16-34) is the engine's summary
of partner for the slam-odds table. It has six fields, all ranges or
small classes:

| Field | Holds |
|---|---|
| `len` | trump length range |
| `dp` | declarer points range, used when partner holds the longer trumps |
| `tp` | support points range, used when partner holds the shorter trumps |
| `q` | the trump queen: yes, no, or unknown (`Option<bool>`) |
| `short` | his side-suit shortness class: void, singleton or none, or unknown |
| `hcp` | HCP range, used when the trump lengths are equal |

Keycards are not in the struct. They come in beside it as a weight per
"missing" class (`odds(..., kcw)`, slam.rs:224; built in
crates/engine/src/eval.rs:1862-1877). The table it reads is keyed by
trump class, keycards missing, combined count, fit (8, 9, 10+), the
short-trump hand's shortness class and the trump queen (slam.rs:7-11,
54-56).

By level:

- **L1, strength band: yes.** As point ranges (`dp`, `tp`, `hcp`). The
  controls total is not held, so KK's "N controls" or the
  super-positive split cannot be stated. It can only be folded into a
  point range.
- **L2, exact shape: no.** It holds the trump length and a
  pair-level shortness class, not which suit is short, not the side
  suits' lengths, not a 5-card side suit. A splinter or Jacoby
  shortness fits (`short = Some(1)`, or `None` when void versus
  singleton is open). An exact 1=4=5=3 collapses to "four trumps,
  singleton".
- **L3, controls by suit: no.** It has no per-suit field. Control-bid
  yes and no answers, DCB locations, or "the spade ace" cannot be
  stored. The table's combined count is one number for the pair.
- **L4, keycards and trump queen: yes.** The trump queen is `q`, and
  keycards are the separate weight vector `kcw` (exact count, or a
  weighted mix for "1 or 4"). The ten-trump convention fits too: `q`
  is a fact about the pair's queen.
- **L5, KK Relay: no.** No side kings, queens or jacks, no exact
  pattern, and nothing about where partner's honours sit relative to
  my short suits (wasted versus working values). The rules compute
  that last one separately as `working_count` (slam-entry.bid:179), but
  not through `PartnerView`.

**Design implication.** A richer partner view must carry **shape when it
is known**, exactly or in part: a length range for each of the four
suits, not one pair-level shortness class. The engine already has these
ranges: the auction knowledge keeps each seat's suit lengths as ranges,
and the honour set beside them (`knowledge::SeatKnowledge`,
crates/engine/src/knowledge.rs:134; crates/engine/src/honours.rs). The
auctions of section 2d (exact 4441, 5422, 4414) and the two-suiters of
section 2e (6-4, 5-5, the reverses) are where this pays. There a 1=4=4=4
or a 6-4 with a known side suit plays very differently from "four
trumps, singleton somewhere", and today `PartnerView` keeps only the
latter. The odds function then needs either table keys for the side
suits (which suit is short against my honours, a second fit) or a
simulation that deals partner's hand from those ranges. First, the knowledge itself has to hold these shapes. Mini-Roman's
three-suiter and Modified Jacoby's "no shortness" are lost before
they reach the ranges (Verification, disagreements 1 and 2), so a
richer view built on today's ranges would still not see them.

The engine knows more than `PartnerView` carries. Its honour model
keeps the exact set of A-K-Q holdings each seat may have, all twelve
cards (crates/engine/src/honours.rs:1-17), and suit lengths as ranges
per suit. So L3, L4 and most of L5 (everything except jacks: "Jacks and
tens are not tracked", honours.rs:14) are already in the auction
knowledge. `PartnerView` drops them because the table keys have no room
for them. An L5 benchmark needs either a richer view (per-suit length
ranges plus the honour set) scored by simulation, or new table keys.
The fields cannot express it as they stand.
