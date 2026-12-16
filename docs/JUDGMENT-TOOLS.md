# Judgment tools: grey level, sensitivity, knowledge panel, decision snapshots

Design, not built. Rick's request of 2026-12-09: a measure of how much we
know about each hidden hand (the "grey level"), a measure of how much the
result hangs on the next call ("sensitivity"), the two combined into a rule
for when to call the simulator, and a way to see all of it: an interactive
panel and static snapshots of the decision points.

Status: proposal. Numbers marked *computed* come from the v0.20.0 binary
and the prototype `compute.py` (scratchpad, not committed); the rest are
illustrative.

## 0. The example used throughout

Board from a set of hand-made deals, bid by v0.20.0 on 21GF-DEFAULT (both
sides), dealer North, none vulnerable, IMPs.

| Seat | Hand | HCP |
|---|---|---|
| N | ♠AQ975 ♥KJ2 ♦KQ84 ♣6 | 15 |
| E | ♠4 ♥T96 ♦JT6 ♣Q97532 | 3 |
| S | ♠K832 ♥AQ3 ♦A5 ♣AKT8 | 20 |
| W | ♠JT6 ♥8754 ♦9732 ♣J4 | 2 |

Auction: 1♠ P 2NT (Jacoby) P 3♣ (short clubs) P 4NT (1430) P 5♣ (1 or 4)
P 6♠. 7♠ and 7NT make (DD 13 tricks). Two findings fall out of it:

- The 5♣ answer changes nothing in the engine's knowledge of North
  (`explain-auction` shows no `*`). `keycards(S) in 1|4` sits in `shown`
  as text; no range tracks it. This is the knowledge-from-answers gap
  (2027-01-11..15).
- After 5♣ the pack offers no queen ask; the candidates are 6♠ and 5NT
  (king ask, gated on holding the queen). 6♠ wins.

## 1. Grey level

### 1.1 Definition

Scale: **0 to 100, a whole number. 100 = nothing known, 0 = the hand is
known** (Rick, 2026-12-09).

For one hidden seat X seen from a viewer V (a seat, or nobody for the
public view):

- U = the cards V cannot see (39 for a seat, 52 for the public view; fewer
  once dummy is down or cards are played).
- K = X's known cards (played, or forced by the auction: rare).
- C(X) = the number of 13-card hands from U that contain K and meet every
  constraint the engine holds for X.
- A = the number of 13-card hands from U with no constraint (C(39,13) =
  8.1 × 10⁹ for a seat's view).

    grey(X) = round(100 × ln C(X) / ln A)

It is 100 when nothing is known, 0 when one hand is left, and roughly
linear in "bits known": each halving of the candidate hands lowers it by
100 × ln 2 / ln A ≈ 3 points for a seat's view.

### 1.1a Revised measure: spot cards ignored, shape and honours (Rick 12-09)

The card count of 1.1 is dominated by spot cards, which no player tracks
("236 or 345"). On the example North stays at 78 after 1♠ 3♣ and only
reaches 56 at the end of a relay auction that fixes the shape and every
A, K and Q. Rick: a KK Relay ending should read close to 0.

So the grey level is computed over the **bridge class** of the hand: the
four suit lengths plus which of the missing A, K, Q, J it holds; spot
cards are indistinguishable. It is the **entropy** of that class over the
consistent hands (each class weighted by how many real hands it covers,
so likely patterns count more than freaks), as a share of the entropy
with nothing known, 0-100. Two parts are shown beside it: **shape** (the
lengths alone) and **honours** (the placement alone).

| After | shape | honours | grey (both) | old card count |
|---|---:|---:|---:|---:|
| 1♠ | 75 | 86 | 81 | 84 |
| 3♣ | 53 | 80 | 69 | 78 |
| 5♣ (♠A placed) | 53 | 77 | 68 | 78 |
| 6♦ (♠Q, ♦K) | 52 | 59 | 57 | 73 |
| 7♠ (♥K) | 53 | 47 | 50 | 69 |
| relay end: shape + every A, K, Q | 0 | 33 | 20 | 56 |
| ... and the jacks (all honours placed) | 0 | 0 | 0 | |

The remaining 20 at a relay end is the four jacks; with every honour
placed it is 0. The opponents' honour grey falls as honours are placed
with partner (after 7♠: 62), which the card count hid. Computed exactly
by enumeration in well under a second in Python (prototype grey3.py), so
milliseconds in Rust. This replaces 1.1 as the displayed grey; the card
count stays available as `grey_cards` for comparison.

### 1.2 Computing it exactly and cheaply

The constraints the engine tracks per seat (`SeatKnowledge`): an HCP range,
four suit-length ranges, `balanced` / `freak` (tri-state), points and
support-point ranges. HCP and length are sums over suits, so C(X) is a
dynamic program over the four suits:

1. For each suit, enumerate the subsets of the unseen cards in that suit
   (at most 2¹³ = 8,192) and tally them by (length, HCP, extra features).
2. Combine suit by suit, keeping the length vector (needed for `balanced`
   and shape constraints) and the running HCP; prune on the ranges.
3. Sum the states that meet the totals (13 cards, HCP in range, shape
   conditions).

States stay below about 10⁶ (length vectors summing to at most 13, times
HCP 0-37, times a few feature values). In Rust this is a few ms a seat;
the Python prototype takes seconds. Points (`HCP + length points`) fall out
of the length vector for free. Support points need the partner's trump
length, which is a range: use the range's hull, as the engine does.

The same DP gives the **uniform distributions** for free: HCP histogram,
length histogram per suit, keycard and queen probabilities among the
consistent hands. These are the panel's first "suspected" values (1.5).

### 1.3 What the HCP/length DP cannot express, and the extensions

| Constraint | Today | Extension |
|---|---|---|
| Keycards, trump queen, controls (A=2, K=1), aces, kings | text in `shown` only | add the count to the per-suit state (each is a per-suit sum; trump suit known from side state). Cheap: a factor of 3-6 in states |
| Specific honours (`has(Q,♠)`, stoppers, `top5`, quality) | not tracked | per-suit flags or counts in the suit state; a stopper is a per-suit predicate over the subset, so it is free in step 1 |
| Negations from `shown` (`!(15-17 balanced)`, "did not open 1NT") | ignored by the ranges | inclusion-exclusion when the negated part is DP-expressible: C(A and not B) = C(A) − C(A and B) |
| Losers, quick tricks, anything not a per-suit sum | not tracked | per-suit tables already hold them (losers and QT are per-suit sums of the suit's top cards) |
| Arbitrary `shown` expressions | not expressible | importance correction: draw hands from the DP, test the full expression, scale C(X) by the acceptance |
| Joint consistency of the three hidden hands (E and W share the rest) | marginal only: each opponent alone can show 8 diamonds though together they hold what we and partner don't | **combined holding** (Rick 12-09): their combined length per suit follows from partner's range (13 − ours − partner's); the split between them by vacant places. Shown as its own table in the panel, and offered as terms (`they.len(x)`, split odds). It matters to judgment: if they hold at most 4 trumps, 3-1 is likelier than 2-2, so against their sacrifice we rarely take more than one trump trick |
| What their calls and passes deny (no preempt with an 8-card suit, no overcall with a good 6-card suit) | not modelled: the engine reads an opponent's pass as wide | **silence inference** (Rick 12-09): long-suit holdings are much rarer than the uniform count says. Acknowledge it in the panel now; model it later as a soft weight from their card (the hands that would have preempted or overcalled), not a hard range |

**Known vs suspected.** A hard constraint (range from a rule's `shows`, a
seen card) lowers C(X) and so the grey level. A soft belief (the hand is
more likely near the bottom of the range; opener holds the queen 71% of
the time) does not. It is shown beside the known value, never folded into
the grey level.

### 1.4 Whole hand vs decision-relevant

The whole-hand grey level answers "how well do I know this hand?". A
decision usually turns on one quantity: combined HCP for game, partner's
keycards and queen for a grand, a stopper for 3NT. The second version is
the grey level of that quantity:

    grey_q(X) = round(100 × H(q | constraints) / log2(number of values q can take))

H is the entropy of q over the consistent hands (uniform weight, or the
suspected weight once available). `q` comes from the decision type:

| Decision type | q |
|---|---|
| Game / invite | combined HCP (or points) in bands around the game threshold |
| Slam entry | combined strength band + controls |
| Grand | keycards, trump queen, side kings (eventually: tricks, from trick counting) |
| 3NT placement | stopper in each unbid suit |
| Compete / double | combined trumps (LoTT) and combined HCP |

*Computed* on the example, South's view:

| Point | Call just made | N grey | N grey (keycards + ♠Q) | E grey | W grey | N HCP known | N HCP mean (uniform) |
|---|---|---|---|---|---|---|---|
| Start | none | 100 | 51 | 100 | 100 | 0-37 | 6.7 |
| D1: S to call | 1♠ P | 84 | 34 | 100 | 100 | 10-20 | 11.3 |
| D2: S to call | 3♣ P | 78 | 35 | 99 | 99 | 10-19 | 11.3 |
| D3: S to call (today) | 5♣ P | 78 | 35 | 99 | 99 | 10-19 | 11.3 |
| D3 with answers read | 5♣ = 1 keycard | 78 | 24 | | | 10-19 | 11.4 |
| D4 (hypothetical) | queen ask: ♠Q held | 76 | 0 | | | 10-19 | 11.6 |

Three things to read off it:

1. The whole-hand grey moves on natural calls and hardly at all on asking
   sequences (78 → 76 through keycard and queen). It is a poor sim trigger.
   The decision grey drops from 35 to 0 through the same calls. **The
   trigger must use the decision grey.**
2. In this deal the keycard answer tells South little: South holds four
   keycards, so North holds the ♠A 92% of the time already. The queen is
   the open question (71-73%).
3. The uniform HCP mean (11.3 for a 1♠ opener) is too low: real openers
   cluster higher. Uniform counting ignores the rules North did not use
   (no 1NT, no strong 2♣) and the shape of real deals. That is why
   "suspected" needs the importance correction (1.3) or rule-weighted
   samples (1.5).

### 1.5 Suspected values

Three tiers, cheapest first:

| Tier | Source | Cost | Used for |
|---|---|---|---|
| Uniform | the grey DP's own tallies | ms | first panel values; always available, also in WASM |
| Corrected | DP draws filtered by the full `shown` expressions | 10-50 ms | the panel, likely ranges (TOOLS §4) |
| Sampled | `rbb sim` sampled deals (`per_deal`): joint, with their-tolerance and announced meanings | the sim's cost | snapshots; the decision's own picture |

A fourth, later: **self-consistent** samples, keeping only hands for which
the engine itself would have made the same calls (the likely-ranges idea
in its strongest form). Expensive; offline only.

### 1.6 Cost and where it lives

**Status (2026-12-15):** built (`rbb_engine::grey`, docs/PRIMITIVES.md 8.1);
terms not added; review column next.

- Library: `rbb_engine::grey` beside `knowledge.rs`:
  `grey(&SeatKnowledge, unseen: &CardSet, known: &CardSet, features) ->
  GreyResult { grey, count_ln, hcp_hist, len_hist[4], features }`.
  Cached per (auction prefix, viewer, seat).
- Review: an optional `grey` object per seat on each `ReviewRow`
  (`explain-auction --json`; `--grey` adds a column to the text, with the
  viewer from `--deal` and `--view S`). Optional field: no contract break.
- Terms: `partner.grey`, `lho.grey`, `rho.grey` (0-100), and
  `partner.grey(keycards)` style decision greys. Rick's rule (11-30): a term
  only when rules need it. Expect the **decider** (B3, Decider trait) to be
  the first reader, not `.bid` rules; add the terms when a rule asks.
- Not in the hot path of `call`: computed once per position, only when
  the decider or a viewer asks.

## 2. Sensitivity

How much the result of the hand depends on this call.

### 2.1 Range-based estimate (cheap, every call)

From the suspected distribution of the decision quantity q and the
candidate calls' outcome thresholds:

    straddle(c) = P(q on the winning side of c's threshold)
    stake(c)    = IMP swing between c and the next candidate when c is wrong
                  (trip-point table, BIDDING-MODEL §6.1: game ~10, slam 11-13,
                  grand 13-17 at IMPs)
    sens_range  = max over candidate pairs of min(p, 1 − p) × stake

High when the window straddles a threshold and the stake is large.
Near zero when every hand in the window leads to the same contract, or
when the candidates all land in the same place (a forcing ask: the next
call is not final, so its stake is the value of the information it
brings, below).

### 2.2 Sim-based check (when triggered)

From `rbb sim` over the candidates, per sampled deal:

| Measure | Meaning | Example D3 (*computed*, 200 deals, DD) |
|---|---|---|
| EV(c) − EV(static choice), ± SE | value of changing the call | 7♠ vs 6♠: +1.5 ± 0.86 IMPs |
| spread | mean IMPs between the best and the worst candidate on each deal | 13.5 |
| regret of the static choice | mean IMPs lost to the per-deal best (value of perfect information) | 6.8 |
| verdict | clear right / clear wrong / coin flip, by 2 SE against the trip point (sim report 12-08) | coin flip (P(7♠ makes) 0.62 vs trip ~0.56) |
| VOI of an ask | EV after the answer, best per answer, minus EV now | queen ask: ≈ 0 in this sample (both answers say 7♠ under DD) |

The last line is the useful surprise. The hand is very sensitive (13 IMPs
ride on the grand), but the queen ask does not settle it in the sample:
DD finds the missing trump queen too often, and the side kings decide.
That points at trick counting and the king ask, not at the queen.
(A DD caveat: the "biased DD" of the sim report, one trick worse, makes
every grand fail; grands need the real-play referee.)

### 2.3 The sim trigger

Call the sim at a position only when all hold:

1. **Mode allows it.** Fast mode (droplet): never. Advanced: within the
   host's per-call limit (Brill: 1.5 s average, 5 s slowest; Rick 12-09).
2. **No informative ask is pending.** Our side has an ask outstanding, or
   the next call is a forcing ask whose answer will narrow q (the side
   state already records `asked keycards(♠) by S`). Wait for the end of
   the queen ask, as Rick put it.
3. **The window is narrow enough.** decision grey ≤ G (start G = 40, to be
   tuned), or no further call can narrow it (last chance, or the next
   calls are all signoffs).
4. **The stake is high enough.** sens_range ≥ S (start S = 1.5 IMPs).
5. **The decision type is qualified** (sim qualification, 2026-12-12..13).

Budget: with Rusty at 0.14 s a call and a triggered decision at 2-3 s
(N=50-100 deals on the host's threads), the 1.5 s average holds if fewer
than about 1 call in 2 triggers; the real rate is far lower (slam and
competitive decisions are a few percent of calls). The 5 s cap sets N per
type. On the example: D1 off (grey 84/34, no stake yet, a forcing ask
coming), D2 off (ask about to be made), D3 on (the asks are over,
sens_range high), D4 on.

## 3. Knowledge panel (interactive)

A deal (or one hand), an auction, optional play. Step through the calls;
pick the viewing seat.

Layout, per step:

- The auction, the current call highlighted, its meaning and rule link.
- **The table**: all four hands when rbb knows them (a test deal, a ticket, the dailies), marked "hidden from Rusty" except the viewer's (Rick 12-09). The knowledge is always the viewer's; the real hands show how close it came.
- **Our hand** (the viewer's), with HCP, points, and fit counts.
- **Their combined holding**: per suit, the opponents' combined length and the likeliest splits, with the actual split when the deal is known.
- **Left out of the model**: a short list of what the knowledge ignores at this point (their silence, honour locations, tempo), so a gap is visible rather than silent.
- **Three hidden-hand cards** (partner, LHO, RHO), each showing:
  - grey level, a 0-100 bar, and its change on the last call (`84 → 78`);
    the decision grey beside it when a decision type is known;
  - known cards (played or shown) in a hand diagram, unknown slots as dots;
  - shape: the four length ranges as bars on a 0-13 scale, the known part
    solid, the suspected histogram as a faint overlay;
  - HCP and points: known range, suspected mean and 80% band;
  - keycards, trump queen, controls, stoppers: known (solid chip), suspected
    (outlined chip with %), unknown (grey chip);
  - what the last call changed (the review's `*`), highlighted.
- **Public view**: the same three cards with no hand seen (the
  explain-auction rows as they are today), one toggle away.
- **Side state**: trump, forcing, captain, asks pending.

Known vs suspected is the one visual rule: solid for hard constraints,
outlined or faint for suspected, with the source named (uniform /
corrected / sim N=…).

### 3.1 The auction walk-through (Rick 12-09)

The panel's main view is the four hands in compass order, with the
double-dummy table beside them. Click any call and each hidden hand shows
what South knows after it: the grey level (0-100) and its bar, an HCP bar
with the known range, and one row per suit with the placed cards in bold,
a dot for each further card the minimum length requires, and the length
range. What the call changed is highlighted. A checkbox shows the actual
hands underneath. A switch runs the auction as bid or along a proposed
line (here the queen ask and a king ask), so a missing convention shows
what it would have told us.

On the example the placed honours appear one by one: the ♠A after 5♣
(we hold the other four keycards), the ♠Q and ♦K after the queen ask's
6♦, the ♥K after the 6♥ king ask's 7♠. The whole-hand grey barely moves
for them (78 after 5♣, 73 after 6♦, 69 after 7♠): spot cards dominate the
count. So the view lists the missing top honours separately (placed / not
placed), which is what trick counting reads, and the decision grey is the
number to watch.

**Likely, not just possible (Rick 12-09).** A range like "spades 5-8,
hearts 2-6" shows the possible extremes, which a player never considers:
after 1♠ and a 3♣ splinter we expect 5431, 5440, 5521, not 8-7-0-0. Each
suit therefore shows the likely range (every length with at least 5% of
the consistent hands) in front of the possible one, and each hidden hand
lists its likeliest patterns. The same count as the grey level gives them,
with no sim: after 1♠ 3♣ partner is 5431 40%, 5521 19%, 6421 11%, 6331 8%;
after 1♠ alone 5332 25%, 5431 20%, 5422 17%. Display only for now; no rule
needs it yet. Freak hands stay outside the system (BIDDING-MODEL §3.5).

## 4. Decision snapshots

A static report for one or more decision points. For each:

| Block | Source |
|---|---|
| Position: deal or hand, auction to here, vul, scoring, card | the request |
| Knowledge panel at that moment | review row + grey + suspected |
| Candidates and the rules offering them, why each lost | `call --json` candidate trace, `bid rules --json` |
| Primitives | strength band, `we.hcp` window, LoTT/`safe_level`, `slam_count`, `controlled`, keycards, decision grey, sens_range |
| Sim verdict per candidate | `rbb sim` JSON: P(make), EV vs static ± SE, verdict, VOI of asks |
| Judgment | the chosen rule, its `when`, and a one-line why; where the sim disagrees, flagged |
| Outcome (when the deal is known) | DD tricks for the candidates, the table's result |

Generated by a CLI command that emits JSON, plus one HTML renderer:

    rbb snapshot -d N --deal "N:..." -a "1S P 2NT P ..." --view S \
        [--at 3,7,9 | --decisions] [--sim N] [--json out.json] [--html out.html]

`--decisions` picks the points itself: every call of the viewer's side
where sens_range ≥ S, or where the sim trigger fires. `--html` inlines the
JSON into a copy of the renderer, so one file goes into a ticket, a triage
bin or a review for Rick. The workbench's **Report…** adds the file to the
ticket folder.

## 5. Architecture

### 5.1 Data sources that exist

| Source | Gives |
|---|---|
| `explain-auction --json` (`Engine::review`) | per call: caller, rule, explanation, flags, every seat's `SeatKnowledge` (ranges, `shown`), side state |
| `call --json`, `call --batch` | the candidate trace: each rule, call, priority, why it failed or lost |
| `bid rules --json` | every rule that can make the next call, its `when` folded, partner's reading |
| `rbb sim` JSON (SIM.md) | candidates' score/IMPs/MP with SE, samples, conditions per seat, `per_deal` deals and tricks |
| WASM `interpret` | `steps` and a `position` with `knowledge` for N E S W and `sides` |
| Workbench Knowledge view (egui) | the review as a table, changes highlighted, hands' own views |

### 5.2 Decision

| Use | Path | Why |
|---|---|---|
| Interactive panel | **web page** (`web/knowledge.html`), plain JS on the WASM build | shareable, no install, runs in Bridge-Classroom later, the review already flows through `interpret` |
| Snapshots | **CLI `rbb snapshot` → JSON → the same renderer, inlined** | native engine has the sim (not built for wasm32); one file per ticket |
| Workbench | add a grey column and a "Snapshot…" button that calls the CLI path | cheap; no second renderer in egui |

One JSON shape for both, `rbb.snapshot/1`:

    {"schema": "rbb.snapshot/1", "engine": "...", "rules_id": "...",
     "deal": "N:...", "dealer": "N", "vul": "None", "scoring": "IMP",
     "card": {"NS": "21GF-DEFAULT", "EW": "21GF-DEFAULT"}, "view": "S",
     "steps": [ {"index", "seat", "call", "rule", "explanation", "flags",
                 "seats": {"N": <seatview>, "E": ..., "W": ...},
                 "public": {...}, "side": {...}} ],
     "decisions": [ {"step", "candidates": [...], "primitives": {...},
                     "sim": {...} | null, "trigger": {"fired", "why"},
                     "judgment": {"rule", "why"}, "outcome": {...}} ]}

    <seatview> = {"known": <SeatKnowledge as today>,
                  "known_cards": "AQ...", "grey": 78, "grey_prev": 84,
                  "grey_decision": {"q": "keycards+Q", "value": 35},
                  "suspected": {"source": "uniform|corrected|sim",
                                "n": 200, "hcp_mean": 11.3, "hcp_80": [10, 13],
                                "len_hist": [...], "features": {...}}}

The page builds the same object from WASM calls, minus `sim`.

### 5.3 WASM additions

All additive, so `API_VERSION` stays 1 (docs/WASM.md: new optional fields
and new functions do not bump it):

- `interpret`: optional request field `view: {"seat": "S", "hand": "..."}`
  (or a full `deal`); with it, each step's `position` carries `grey` and
  `suspected` (uniform tier) per seat.
- New `snapshot(request)`: the `rbb.snapshot/1` object without `sim`
  (candidates from the `bid` trace, primitives from the decider's inputs).
- `info()` lists the new function. If the sim ever builds for wasm32
  (in a web worker), `snapshot` grows an optional `sim` field.

## 6. Vendoring from Bridge-Classroom

Surveyed read-only: `gallery/` (12 component specimens: AuctionTable,
BiddingBox, BoardIndicator, BridgeTable, CardSelectorPopup, ContextPanel,
HandDisplay, SeatChip, SeatControlTable, SeatIndicator, SeatPanel,
StatusStrip; 4 scenes), `gallery-a1/` (lesson scenes), `src/components`.

- **Tech:** Vue 3 single-file components with scoped CSS; metrics in
  small JS files (`handMetrics.js`, `auctionMetrics.js`); tokens in
  `src/assets/design-tokens.css` (DM Sans, Source Serif 4, a green palette).
- **Licence:** `LICENSE` is the Unlicense (public domain). Vendoring is
  free; credit the source in a header comment anyway.
- **Rusty's web/**: plain JS modules, no dependencies, no bundler
  (`web/package.json`); it has its own small `suitsHtml` and
  `renderAuction` in `web/explorer/explorer.js`. No Vue.

| Component | Lines | Worth it | Adapting |
|---|---|---|---|
| `utils/cardFormatting.js` | 289 | yes: suit symbols, colours, call formatting | none: plain JS, no imports. Copy |
| `design-tokens.css` | 58 | yes: palette and fonts, so both sites look kin | rename to rusty's tokens, add the dark theme it lacks |
| `HandDisplay.vue` | 521 | yes, the look only | port template + CSS to a render function (~120 lines); drop the fit/truncation/popup logic, add "unknown slot" dots and known/suspected styling |
| `AuctionTable.vue` | 663 | yes | port the grid and alert marks (~100 lines); merge with explorer's `renderAuction` |
| `DoubleDummyTable.vue` | 238 | yes, for snapshots | port (~60 lines); `buildDdRows` in `handAnalysis.js` is plain JS |
| `SeatChip.vue`, `BoardIndicator.vue` | 121, 117 | small, nice | port (~40 lines each) |
| `BridgeTable`, `BiddingBox`, `SeatPanel`, `ContextPanel` | | no | app-specific (presence, play, lessons) |

**Look at existing plain-JS ports first (Rick 12-09).** Before porting from
Vue, reuse what other repos already converted. A search on 12-09 found
plain-JS copies of the logic, not of the rendering components:
`cardFormatting.js` (dealer3, Bridge-Offline-Practice, lesson-stage),
`handMetrics.js`, `auctionMetrics.js`, `handFit.js`, `seatOrder.js`
(lesson-stage's popout vendor folder) and `ddTable.js` (dealer3, from
bridge-solver, from Bridge-Classroom). HandDisplay, AuctionTable and
DoubleDummyTable are still Vue in every repo found (bridge-solver,
lesson-studio, lesson-stage, pbn-to-pdf); rusty's own `web/explorer`
has a plain-JS auction renderer. Rick has suggested that the gallery move
to its own repo; a parallel plain-JS gallery there would be the place for
these pieces, and rusty would vendor from it.

Estimate: about 2 Claude hours to port the five pieces to plain JS with light/dark
tokens. Do not pull Vue into `web/`.

## 7. Phases and estimates

| Phase | Work | Claude hours | Depends on |
|---|---|---|---|
| G1 | `rbb_engine::grey`: DP, uniform tallies, 0-100 scale, review field, `explain-auction --grey --view`; workbench grey column | 2-3 h | none |
| G2 | `rbb snapshot` JSON (review + candidates + primitives + optional `rbb sim`), HTML renderer with the vendored pieces, `--html` inlined | 3-4 h | G1, vendoring |
| G3 | Interactive page `web/knowledge.html`; WASM `interpret` `view` + `snapshot` | 3 h | G1, G2 renderer |
| G4 | Honour features in the DP (keycards, queen, controls, stoppers), decision greys | 2 h | knowledge-from-answers (2027-01-11..15) |
| G5 | sens_range, the sim trigger in the decider, measured on the B2 decision set (does it fire where the sim gains?) | 3-5 h | B3 decision points and bands, sim qualification |
| G6 | Corrected and self-consistent suspected tiers | 2-3 h | G1; likely ranges |

Total about 15-20 hours of Claude Code session time, plus CPU-gated checks (Rick 12-09: estimate in Claude effort; roadmap actuals ran about a tenth of day-based estimates). G1-G3 give Rick the panel and snapshots without
any judgment change and can start now. G4 waits for the
knowledge-from-answers primitive: before it, the panel cannot show "known
keycards / queen", only the uniform guess. Trick counting (2026-12-09..11)
supplies the grand's real decision quantity (G4's q for grands). The bin
libraries and the triage atlas get snapshots as their standard exhibit
(one `--html` per binned hand).

## 8. Open questions for Rick

1. **Grey from whose view by default?** The viewer's (our hand removed) or
   the public one (what the table knows)? Proposal: viewer's in the panel
   and the trigger, public in tickets beside it.
2. **Starting trigger marks:** decision grey ≤ 40 and stake ≥ 1.5 IMPs,
   then tune on the B2 decisions. Acceptable as a start?
3. **Snapshot page or workbench first?** Proposal: snapshots (G2) first,
   since tickets and triage need them; the interactive web page after.
4. **The queen ask after 1430's 5♣/5♦** is not in the pack (the example's
   6♠ with 7♠ cold). A pack gap to file, or deliberate?
