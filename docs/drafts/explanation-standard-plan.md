# Plan: send explanations in the robot explanation standard

Status: **active** (Rick unparked it 2026-12-13). Phase 1 is designed below
("Phase 1 design (2026-12-13)") and is the implementer's spec. The seat-service
switch is its own PR and release, and it waits for Rick's go. (Parked
2026-12-02 for the bottom review and the rebalance.)

## Source

Thorvald Aagaard, "Bid explanations between robots - draft for comments",
mailed to about 20 robot authors on 2026-12-01 (PDF draft of 2026-11-30, and
a 13-board example PBN that Brill bid in all four seats). The live copy is
https://brill.aalborgdata.dk/explanation-standard.html. Seat Robot API
section 3: https://brill.aalborgdata.dk/seat-api.html.

The format is one line per call: `<ranges> :: <readable text>`.

```
S=0-4,H=5+,D=0-6,C=0-6,HCP=0+,Total=0+,ART,TRF,F1 :: Transfer: 5+ !H
```

- **The ranges are for robots.** They describe the whole hand shown so far.
  The keys S, H, D, C, HCP and Total are required, and `0+` means not
  limited. Optional extras: `OR` / `NOT` / brackets, edge values such as
  `(14)15-17`, WBF flags, and vocabulary keys (A K KC TQ Ctrl Losers
  Pattern, Stop_H Ctrl_H Top3_H).
- **The readable text is for viewers.** It gives only what this call adds,
  with the convention name first, and suits written `!S`. It is left out
  (and `::` with it) when the call adds nothing.
- **An explanation is a hint, not a promise.** A receiver uses it as a
  prior, never as a hard filter.

## What we have (rbb-engine, `crates/engine/src/explain.rs`)

- **The whole-hand ranges** per seat after each call: `SeatKnowledge` holds
  `hcp`, `len` (C D H S), `balanced`, `pts` (quarter points, [notrump, suit])
  and `tp`. That covers five of the six required keys, plus BAL.
- **What the call added:** `Shown` / `Announced` carry the seat before and
  after the call, which gives the readable text.
- **Call properties:** artificial, the force it set (`Forcing::Round` /
  `Game`) and a transfer's target. That gives ART, F1, FG and TRF.
- **The convention name:** each rule belongs to a module. `rbb bid skills`
  maps modules to conventions.
- **Two audiences today:** `Audience::Human`, and `Audience::Brill` (lengths
  in digits for Brill's heuristic parser). The seat service sends
  `step.announcement_for(Audience::Brill)` (rusty-seat-service
  `src/bidder.rs:187`).

## Phase 1: the format with what we know (about a day)

1. **A third audience, `Audience::Standard`, in `explain.rs`:**
   - all six required keys, in the order S, H, D, C, HCP, Total, with `0+`
     where nothing is limited;
   - `Total` in whole points: the suit count once the side has a trump
     suit, the notrump count otherwise;
   - flags ART, TRF, F1, FG and BAL, plus ASK where the position records a
     question (keycards and the like);
   - the readable text: `Convention: what's new`, with `!S !H !D !C`. It is
     empty, and `::` left out, when the call adds nothing.
2. **CLI and WASM:** `rbb call --json` / `explain-auction` take the
   audience, as they take the existing ones.
3. **Checks:**
   - Ask Thorvald for his reference reader (about 140 lines of Python) and
     run every line we produce through it.
   - Bid his 13 example boards and compare our lines with Brill's, call by
     call.
   - Add tests in `explain.rs`.
4. **Seat service:**
   - switch `/bid` to `Audience::Standard`;
   - move the rbb pin, deploy, and run `scripts/conformance.py`;
   - keep the rollback tag.
   - **Before the switch, confirm with Thorvald that Brill reads the new
     lines.** Brill parses our current free text with a heuristic parser.
     Brill reads Olympus ranges, and his prototype writes this format, but
     confirm first. This can go in Rick's reply to the draft.

## Phase 1 design (2026-12-13)

This section settles what Phase 1 above leaves open. Rick's instructions
(2026-12-13): the line is `<ranges> :: <text>`; the ranges are the whole hand
shown so far (S H D C HCP Total), with edge values and with OR/NOT where this
plan puts them; the text is only what this call adds, convention name first;
WBF flags; `Audience::Standard` in `explain.rs`, tested, and exposed through
WASM `meaning()`; the seat-service switch is a separate PR that waits for his
go. The explorer will later show "new information / whole hand / both", so
the output must also say which whole-hand values this call changed.

Sources read for it: Thorvald's live draft (`explanation-standard.txt` behind
the HTML page, "Draft, 2026-11-30"), Seat API §3 and §5 (`seat-api.txt`),
`crates/engine/src/explain.rs`, `engine.rs` (`announce`, `Step`),
`review.rs` (`Flags`), `knowledge.rs` (`SeatKnowledge`, `Likely`,
`whole_points`), docs/WASM.md, and rusty-seat-service `src/bidder.rs`
(`step.announcement_for(Audience::Brill)`). Each decision below ends with its
reason after **Why:**.

### D1. The line

```
line   := ranges [ " :: " text ]
ranges := key "," key "," key "," key "," key "," key { "," flag }
key    := ("S"|"H"|"D"|"C"|"HCP"|"Total") "=" value
value  := [ "(" n ")" ] range [ "(" n ")" ]
range  := n | n "-" m | n "+"
```

- The six keys always, in the order S, H, D, C, HCP, Total, then the flags
  in the fixed order of D5. No spaces in the ranges, no closing `.`, no line
  break, no `Infos.`/`Alert.` prefix (D12 says where that prefix goes).
  **Why:** the draft's 4.1 and 4.4 form, and Seat API §5 strips a TM prefix
  anyway.
- ` :: ` and the text are left out when the text is empty (D8).
  **Why:** draft 4.1 and 4.6.
- No `OR`, `NOT` or brackets in Phase 1 (D4), no vocabulary keys (KC, TQ,
  Ctrl, Stop_x...). **Why:** they are Phase 2 in this plan, and the draft
  makes OR/NOT something a receiver must read, not something a sender must
  write.

### D2. How a value is written

From the caller's `SeatKnowledge` after the call (D9), with the caps worked
out as `render` does now (`others` = the other three seats after the call):

| Key | `lo` | The top is written (`lo-hi`, or `n` when lo = hi) when | Otherwise |
|---|---|---|---|
| S H D C | `len[i].lo` | `hi < min(13 - Σ len[j].lo for the hand's other suits, 13 - Σ others' len[i].lo)` **and** `hi <= 6` (`LENGTH_CEILING`) | `lo+` |
| HCP | `hcp.lo` | `hi < min(37, 40 - Σ others' hcp.lo)` | `lo+` |
| Total | D3 | the HCP top is written | `lo+` |

- `0+` is just this rule with lo = 0. `H=5+`, `S=4`, `HCP=15-17`,
  `D=0-6`. **Why:** the draft's own examples write a real limit (`D=0-6` after
  a transfer) and send `0+`/`n+` for one the arithmetic or the deck implies
  (`D=0+` beside `S=5+,C=0-1`).
- A suit top of 7 or more is not written. The engine reads every seat as a
  normal pattern, so a 5-card suit carries a top of 8 and the others 0-7 or
  0-8 (`1NT P 2D`: hearts 5-8, the rest 0-7). Those are the reading's
  arithmetic, not anything shown, and WBridge5's 0-7/0-8 caps are exactly
  what the draft (6.1) tells readers to discount. A 7-card preempt is then
  `S=7+`, which reads right. **Why:** reuse `LENGTH_CEILING`, the threshold the
  `Human` text already uses for the same reason.
- Total's top only when HCP's is written. **Why:** a Total top is only a limit
  if the HCP are limited; otherwise it is the deck again (the draft's transfer
  line: `HCP=0+,Total=0+`).

**Edge values: HCP only, from the likely range.** Let `hard = k.hcp` and
`L = k.likely_hcp()` (already `likely.hcp ∩ hcp`; equal to `hard` when the
engine has not counted the seat).

- Low edge: when `L.lo == hard.lo + 1`, write `(hard.lo)L.lo`.
- High edge: when the top is written (table above) and `L.hi == hard.hi - 1`,
  write `L.hi(hard.hi)`.
- Otherwise that end is `hard`'s, without brackets. A gap of two or more is
  not an edge: `hard` stands.
- So a 1NT that may be a point light reads `HCP=(14)15-17` when 14 is under
  5% of the hands that bid it, and a 10-21 1S opening `HCP=(10)11-21` when
  10-counts are that rare.

**Why:** Rick wants edges in Phase 1 (the plan had them in Phase 2). The
draft's meaning of an edge is "also made on, but not the agreement". The
engine has no rule-level mark for a knowing stretch, but `Likely` (5% cut
from each end over the fixed sample pool, `Engine::likely_of`) is the
nearest honest proxy, and the pool is fixed (`sample::pool()`), so lines are
deterministic. Restricting edges to one point keeps the main range from
becoming a sample statistic. A receiver that does not read brackets still
gets the hard range's inside, which is what the draft intends. Lengths and
Total get no edges in Phase 1. `Likely` has no lengths, and Total edges
would double the HCP's.

### D3. Total

- `Total = k.whole_points(kind)`, with `kind = 1` (suit points: HCP plus
  `length` per card beyond four) when the caller's side has agreed a suit
  (`Announced::trump.is_some()`, i.e. `SideState::trump` a suit, not NT),
  and `kind = 0` (total points: HCP, tens and `nt_length`) otherwise.
- Quarter points are turned to whole points as `whole_points` does: `lo` and
  `hi` each `div_euclid(4)` (down), and with nothing shown about points it
  falls back to the HCP with the length floor. **Why:** the same figures the
  explorer and `explain-auction` print, so a viewer never sees two different
  Totals for one seat. The draft lets `Total` mean what the sender counts.
- Not `tp` (support points) or `dp` (declarer points). **Why:** both depend on
  the role, and `tp` is per suit. One measure per line, switched only by
  the agreed suit, is what the plan said and what a reader can follow. The
  text still states support points when they are the news (D7).

### D4. OR and NOT

Phase 1 emits neither. Knowledge holds each seat as one hull, so an
either/or hand (Michaels' minor, Multi, 1-or-4 keycards) comes out as the
hull (`C=0+,D=0+`), and that is true, only less sharp. The keycard answers say
"1 or 4 keycards" in the text, from the rule. **Why:** the plan puts `OR`
(alternatives must be tracked, a knowledge change) and `NOT` (simple denials
only) in Phase 2. Rick's "OR/NOT where the plan says" therefore means none
now. The writer is built so Phase 2 can append items after the plain tokens,
where draft 4.5 wants them.

### D5. Flags

Written after the six keys, in this order: `NAT ART TRF (R) ASK CUE F1 FG INV
S/O BAL`. All but BAL say what **this call** does. They are never repeated on
later calls. BAL describes the hand and is written on every line while it
holds. `ask` below is the question this call set:
`now.ask.filter(|a| a.by == caller && was.ask != Some(a))`, as `announce`
and `review.rs` already compute it.

| Flag | When | Source |
|---|---|---|
| `NAT` | a bid (not Pass/X/XX), read by a rule, not `artificial`, the rule's own `alert` is not `Alert::Alert` (an `Announce` is fine), not `Position::side_suit_under_trump_game(trump_before, call)`, and `ask` is not a TRF, (R), ASK or CUE kind | `Step::rule`, `Step::artificial`, the rule's `alert`, `Position` |
| `ART` | `Step::artificial` | the rule's `artificial` |
| `TRF` | `ask.kind` is `transfer`, `texas` or `texas2` | `Announced::transfer` (already set) |
| `(R)` | `ask.kind` contains `relay` (`relay`, `leb_relay`, `mj_relay`, `xy_relay`, `suc_relay`, ...) | `SideState::ask` |
| `ASK` | the call is `artificial` and `ask` is set and its kind is none of: TRF kinds, relay kinds, `control`, `signoff`, `penalty`, or an invitation (`review::is_invitation`) | `SideState::ask` |
| `CUE` | `ask.kind == "control"` | `SideState::ask` |
| `F1` | `Announced::forcing == Forcing::Round` | `announce` (this call set it) |
| `FG` | `Announced::forcing == Forcing::Game` | `announce` |
| `INV` | `review::is_invitation(&ask.kind)` (`*invite*`, `limit_raise`, `quant`, `slam_try`) | `SideState::ask` |
| `S/O` | `ask.kind == "signoff"` | `SideState::ask` |
| `BAL` | `after.balanced == Tri::True` | `SeatKnowledge::balanced` |

- **Not emitted in Phase 1:** `NF`, `F`, `F2NT`, `PUP`, `SPL`, `PRE`, `QUANT`,
  `LIM`, `T/O`, `PEN`, `NEG`, `G/T`, `S/T`, `MAX`/`MIN`, `SEMIBAL`.
  **Why:** none has a clean engine source yet (they need the rule to say what
  kind of call it is: a pack field, Phase 2).
- `FG`, never `GF`. **Why:** the draft prefers the WBF spelling (`review.rs`
  tags say `GF`, and they stay as they are).
- **No `BAL` from "2-5 in every suit".** The `Human` text says "balanced" for
  that (`flat`), but 2-5 everywhere includes 5-4-2-2, and the WBF `BAL` is
  4333/4432/5332. **Why:** a flag must be exact. The text can be looser.
- `ASK` is mechanical rather than a curated kind list: an artificial call
  that sets a question, less the kinds with their own flag or no question
  in them. The ask kinds number about 140 in the pack, and a list would rot.
  **Why:** Stayman (`majors`), keycard asks (`keycards`, `kickback`,
  `minorwood`, `gerber`), `stoppers`, `checkback`, `nmf` and `fsf` all come
  out ASK. A natural call that sets an ask (`signoff`, `invite`) does not.
- `alert`/announce are not flags. They travel beside the line: Seat API
  `alert`, the TM `Alert.`/`Infos.` marker (D12). **Why:** draft 4.1. Alerted
  is not artificial.
- Where the draft and the plan disagree, the draft wins: the plan listed only
  ART TRF F1 FG BAL ASK. The draft's examples also use `NAT`, and its flag
  list has `INV`, `S/O`, `CUE` and `(R)`, for which the engine already has
  exact sources.

### D6. The convention name

The text is `[name ": "] rest`. The name comes from, in order:

1. **The rule's description, when it has one before its first `": "`**
   ("Stayman: asks for a 4-card major", "Splinter: ...", "Notrump opening:
   15-17 HCP, balanced"). The text keeps it as written. **Why:**
   docs/CONTRACT.md already requires descriptions to put the convention name
   first and before a colon, and the pack is where wording is fixed, in one
   place.
2. **Otherwise the rule's module, when it is `kind convention` or
   `kind defence`:** the `name` of the definition its `convention <id>` line
   names, else its first `skill` line's (`bridge_card::Skill::name`: "Jacoby
   Transfers", "Roman Keycard", "Stayman"). For example, "Jacoby Transfers:
   Transfer to !H". **Why:** a name a player knows is guaranteed even where a
   description lacks one. Module titles are too long ("Roman Keycard
   Blackwood (1430 or 0314, as the card says)").
3. **Otherwise no name** (`kind system` / `judgement` modules, or no rule).
   **Why:** natural bidding is the card's, not a convention. The draft's 1NT
   line has no name.

- Plumbing: work the name out once per module when the rule set loads, from
  `rbb_engine::rules_definitions` for the same source (snapshot or pack
  checkout; `Skills::from_snapshot` for the compiled-in `pack.json`). Keep it
  beside the module (e.g. `System` modules' `convention_name:
  Option<String>`). `announce` looks it up by the best rule's module and
  stores it in `Announced::convention`. A plain rules directory without
  definitions gives `None`.
- After the name, any further `": "` in the rest becomes `", "`. A text
  without a name must contain no `": "`, but rule 1 already makes the first
  colon the name. **Why:** draft 4.6. A reader takes everything before the
  first `": "` as the name.
- "The card name for systems": systems are named by card (GIB-BBO, Brill,
  21GF-DEFAULT...) in the Seat API's `ourSystem`/`theirSystem`, not in the
  line. The line never carries a card or system name. **Why:** draft "The
  basics" and 4.2. The seat already sends `card` in its answer.
- A known wart: rule 1 passes through prefixes that are not convention names
  ("To play: 25 total points", "Invitational: ..."). They read as a family
  name, which is harmless. Fix them in the pack (a `desc_lint.py` check: a
  system-module description with a colon prefix), not in the engine.

**Rick, 2026-12-13: no repeated name.** After the name, the leading words of
the text that repeat the name or its key noun are dropped, with the
connector left behind (`to`, `in`, `for`, `of`, `with`, `by`): "Transfer to
!H" after "Jacoby Transfers" is `Jacoby Transfers: !H`. Words are compared
by stem against the name's own words; a text made only of repeats is kept.
A leading suit word the following range writes again is dropped too ("hearts,
5+ !H" is "5+ !H"): `drop_suit_echo`. A suit with no range after it is news
and stays ("retransfer to hearts, after the super-accept").

**The name is the module's, not the description's prefix** (12-14 regression):
pack #268's `desc_lint` forbids a "label:" prefix, so descriptions no longer
carry the name and rule 2 (the module's definition) supplies it. `--rules-at`
now builds the same `convention_names` as `load_rules` (it used to leave
them empty, so a checkout read with it had no names at all).

### D7. The text: what this call adds

`rest` is built from:

- the description (the rule's text as told: `common_description` when
  several rules read the call), with the unread-pass filler `"Pass"`
  dropped. Standard uses the description only when `Step::rule` is `Some`;
- then, after `", "`, the `extras` that `render` computes now (the bounds
  this call narrowed that are worth stating, support points in the agreed
  suit, `balanced`/`unbalanced`), **less** `artificial`, `forcing`, `game
  forcing` and `transfer to ...`. The flags carry those. **Why:** draft 4.6
  says the text need not repeat what `ART` and the forcing flags say, and
  the ranges carry the whole hand, so the text keeps only the narrowing
  (Rick: "only what this call adds").
- The "already said" filter is unchanged: an extra is dropped when the
  description contains it (`said`).
- Lengths in digits: the description goes through `robot_words` (as for
  Brill). **Why:** short, and the same wording already tested.

**Suits.** Every `♠ ♥ ♦ ♣` in the text becomes `!S !H !D !C`, after a level
too (`4♣` is `4!C`), and the extras write `5+ !H` instead of `5+ hearts`.
Words already in a description ("hearts") stay. **Why:** draft 4.6 (BBO's
form, survives any TM connection). Plain words are allowed, so no rewriting
of words is needed.

### D8. When the text is empty

The text (and ` :: `) is left out when:

- the call has no extras (D7), **and**
- either the description is empty after D7, or the call is a **Pass**, or it
  **answers partner's transfer or relay** (`was.ask` set by partner with a
  TRF or (R) kind), **and**
- the call set no call flag other than `NAT` (D5).

So "Completes transfer" (`1NT P 2D P 2H`), a forced relay answer and "No
further bid" with nothing narrowed all have no text. "No overcall, 0-14
HCP", a forcing pass and every rule with a description and a flag keep
theirs. **Why:** draft 4.6 names exactly these cases. Keeping the
description in every other case leaves the wording to the pack, and a
description is what the call shows by CONTRACT.md.

### D9. Whose knowledge

The caller's `SeatKnowledge` after the call, as `Engine::interpret` /
`interpret_with` reads the auction with no hand: the public reading by the
caller's own card, which is what partner knows from the call and so what the
opponents are entitled to be told. The opponents' card is not used. The
opponents' announced meanings (`interpret_with`) change only the other
seats, so they move the deck caps and nothing else. **Why:** full disclosure
is partner's understanding, and the seat service already explains its call
this way (`interpret_with` after `bid_with`). `Step::knowledge` is that state.

### D10. Pass, double, redouble, and the edge cases

- **Pass, X, XX:** explained like any call (draft 4.1), with the six keys
  always (a first-seat pass reads `HCP=0-11` or so). Never `NAT`. A double
  or redouble gets `ART`/`F1`/`FG`/`INV`/`ASK` only where its rule sets
  them. `T/O`, `PEN` and `NEG` wait for Phase 2. Text per D7 and D8.
- **No rule (fallback / outside the system):** the ranges as the engine
  holds them (usually unchanged), no call flags, `BAL` if it holds, and the
  text is only the extras, else empty. **Why:** say no more than is known;
  the `"Pass"` filler is a human-UI artifact.
- **Relays:** `(R)` on the relay. Partner's forced answer gets no text when
  it narrowed nothing (D8).
- **Transfers:** `ART,TRF` (+`F1` when the rule sets the force). Text
  "Jacoby Transfers: 5+ !H" or as the description gives it.
  The completion is `NAT` with no text, as the draft's own `1NT-2D-2H` line
  shows.
- **A rule with an empty `shows`:** the keys carry the hand so far (D2), the
  text is the description, and flags as D5. Stayman comes out
  `...,HCP=0+,Total=0+,ART,ASK,F1 :: Stayman: asks for a 4-card major`.

### D11. API and output

**Engine (`crates/engine/src/explain.rs`):**

- `Audience::Standard` (`"standard"`). Add it to `ALL`, `as_str`, `FromStr`
  (the error text lists all three). `Announced::render(Audience::Standard)`
  returns `standard().line()`. It does not go through `Policy`.
- `Sketch` gains `total: [Range; 2]` (`whole_points(0)`, `whole_points(1)`)
  and `likely_hcp: Range` (`likely_hcp()`).
- `Announced` gains `call_kind` (bid / pass / double / redouble), `has_rule:
  bool`, `rule_alerted: bool` (the rule's own `Alert::Alert`, or
  `side_suit_under_trump_game`), `ask: Option<String>` (the kind this call
  set), `answers: Option<String>` (the kind of partner's ask this call
  answers), and `convention: Option<String>` (D6). `announce` in
  `engine.rs` fills them; it already has `was`, `now`, `step` and `pos`.
- `pub struct Standard { keys: [Key; 6], flags: Vec<Flag>, convention:
  Option<String>, text: String }` with `Key { key: &'static str, lo, hi,
  open: bool, edge_lo: Option<i32>, edge_hi: Option<i32>, value: String,
  changed: bool }` and `Flag { flag: &'static str, changed: bool }`;
  `Standard::ranges()`, `Standard::line()`. Serialize it.
- **`changed`:** a key is changed when its written `value` after the call
  differs from the value written from `before` with the same `others`, the
  same Total kind and the same caps. Every call flag is `changed: true`;
  `BAL` is changed when `before.balanced != True`. **Why:** "changed" must be
  what a viewer sees change. Comparing raw ranges would light up arithmetic
  caps (0-8 to 0-6) that the line writes as `0+` either way.

**WASM (`crates/wasm/src/api.rs`), API version stays 1:**

- `audience: "standard"` is accepted wherever `audience` is (`bid`,
  `interpret`, `bidDeal`, `auction`, `meaning`), and `announcement` is then
  the line.
- **Every step gets a new field `standard`**, whatever the audience, so
  `meaning()` and `interpret()` (and `auction`/`bidDeal`, which share the
  step) give the explorer all three views without a second request:

  ```json
  "standard": {
    "line": "S=0-4,H=5+,D=0-6,C=0-6,HCP=0+,Total=0+,ART,TRF,F1 :: Jacoby Transfers: 5+ !H",
    "ranges": "S=0-4,H=5+,D=0-6,C=0-6,HCP=0+,Total=0+,ART,TRF,F1",
    "text": "Jacoby Transfers: 5+ !H",
    "convention": "Jacoby Transfers",
    "keys": [
      {"key": "S", "value": "0-4", "min": 0, "max": 4, "open": false, "edge_min": null, "edge_max": null, "changed": true},
      ... H, D, C, HCP, Total
    ],
    "flags": [{"flag": "ART", "changed": true}, {"flag": "TRF", "changed": true}, {"flag": "F1", "changed": true}]
  }
  ```

  The explorer shows "new information" from `text`, "whole hand" from
  `keys` and `flags` with `changed` highlighted, and "both" from the two.
  `open` is true when the value is `n+`; `max` is then the engine's top.
  **Why:** one structured field in the shared step serves both `meaning()`
  (a hover) and `interpret()` (a whole auction), and the explorer never
  parses the line.
- **No API bump.** A new optional response field and a new enum value break
  no caller (docs/WASM.md "Stability"). Add `"audiences": ["human",
  "brill", "standard"]` to `info()` so a host can tell whether this build
  has it. Document both in docs/WASM.md ("added in <next version>").

**CLI:** no new flag. `--audience standard` works wherever `--audience`
already does (`call`, `explain-auction`, `bid-pbn`), through `FromStr`.
`--json` steps carry `standard` as WASM does. `bid-pbn --audience standard`
writes each note as `Infos. <line>` or, for an alerted call, `Alert. <line>`.
Use it with `--all-meanings` for every call. **Why:** Thorvald's example
PBN uses that note form, so files compare one-to-one.

### D12. The seat-service change (separate PR, Rick's go)

- `src/bidder.rs:187`: `step.announcement_for(Audience::Standard)` instead
  of `Audience::Brill`, chosen by an environment variable
  `RUSTY_EXPLANATIONS=standard|brill` (default `standard` once switched).
  `alert` stays as it is (the WBF regulator's rule flag). `explanation` is
  the bare line, with no `Infos.`/`Alert.` (Seat API §5).
- Length: the ranges come first, so Brill's 300-character cap and its
  120/60/30 `meanings` cuts remove the text before the ranges. No
  truncation in the engine.
- Order: engine release with `Audience::Standard`, then the seat PR moves
  the rbb pin, then the deploy and `scripts/conformance.py`, after Thorvald
  confirms Brill reads the lines (plan step 4).
- **Rollback:** set `RUSTY_EXPLANATIONS=brill` and restart the container.
  That takes seconds and needs no build. If the new build itself is at
  fault, redeploy the previous seat tag. Keep that tag as the rollback tag,
  as before.
- Not in this PR: reading the format in `meanings` (`meanings::parse`,
  under "Related"). It is Phase 1b. Phase 1 adds only a guard test that
  `meanings::parse` reads a draft line without misreading it (below).

### D13. Tests

1. **`explain.rs` unit tests** (constructed `SeatKnowledge`, as the existing
   tests do):
   - the value writer: `0+`, `n`, `n-m`, `n+`; a suit top of 7 or 8 written
     `lo+`; a real top (`D=0-6`) written; a deck cap (HCP 0-25 opposite
     15-17) written `0+`; Total open when HCP is open;
   - edges: likely 15-17 inside hard 14-17 gives `(14)15-17`; a gap of 2 gives
     `13-17`; no likely gives no edge; a high edge only when the top is written;
   - Total switches from `whole_points(0)` to `(1)` when `trump` is set;
   - each flag from its source, the flag order, `FG` not `GF`, no `BAL` from
     a flat 5-4-2-2 range;
   - the name: from a description prefix, from the module (the
     `Announced::convention` field set), none for a system rule, a second
     `": "` turned into `", "`;
   - `!S !H !D !C` in descriptions (`4♣` is `4!C`) and in extras;
   - empty text: transfer completion, relay answer, a pass with nothing
     narrowed; non-empty for "No overcall, 0-14 HCP" and a forcing pass;
   - `changed` for keys and BAL;
   - `"standard".parse::<Audience>()`.
2. **The draft's lines as goldens**, from the same knowledge the engine gives
   (`1NT`, `1NT P 2D`, `1NT P 2D P 2H`, first-seat Pass, `1S P 2NT P 3C`):
   our line must parse with the draft grammar and agree with the draft's key
   by key, or differ only where D2 says why (e.g. `H=5+` vs our caps).
3. **A grammar check in Rust tests:** a small parser of draft 4.4/4.5
   (`ranges := item ("," item)*`, `item := term (" OR " term)*`, ...). It
   runs over every line a `bid-pbn --audience standard --json` run over one
   500-board scenario produces. Each line must parse, have the six keys in
   order, never `" :: "` with an empty text, and no `": "` in a text before
   the name. Report the longest lines and their lengths.
4. **WASM:** extend `announcement_audience` (api.rs): `"audience":
   "standard"` changes `announcement` to the line. `standard` is present on
   steps for every audience. `info().audiences` lists three.
5. **Guard for reading:** `meanings::parse` on
   `"S=0-4,H=5+,D=0-6,C=0-6,HCP=0+,Total=0+,ART,TRF,F1 :: Transfer: 5+ !H"`
   reads no wrong length or HCP. If it does, Phase 1b is not optional
   before the switch.
6. **Thorvald's 13 example boards:** the mail of 2026-12-01 has them ("Bid
   explanations - examples.pbn", all four seats bid by Brill). They are
   saved, not committed (Thorvald's file, not ours), at
   `.rbb-cache/explanation-standard/brill-examples-2026-11-30.pbn` in the
   main checkout. A probe script `probes/tools/explanation_examples.py`
   reads each board's auction, runs `rbb explain-auction -c Brill
   --audience standard --json` along Brill's own auction, and prints our
   line under Brill's note, key by key and flag by flag. It is reviewed by
   eye, not a gate. Brill's prototype is looser (`Total=15+`, `S=2+` after
   2-5, no `F1` on its transfer), so the differences are expected. A
   second pass bids the 13 deals with `bid-pbn --audience standard
   --all-meanings` to see our own auctions in the same note form.
   Thorvald's reference reader (about 140 lines of Python) is not on disk.
   Ask for it in Rick's reply, then run every line through it.

### Draft vs plan (the draft followed)

- `NAT`, `INV`, `S/O`, `CUE`, `(R)`: emitted now. The plan had only ART TRF F1
  FG BAL ASK, with INV, S/O and CUE in Phase 2.
- Edge values: in Phase 1 for HCP. Rick asked for them; the plan had them
  as optional Phase 2.
- The text drops "artificial"/"forcing"/"game forcing"/"transfer": draft 4.6,
  where the plan's text inherited the Brill wording.
- `FG`, not `GF`: draft 4.7.
- The `Infos.`/`Alert.` prefix only in PBN notes, never in the Seat API
  `explanation`: draft 4.1, 4.2 and Seat API §5.

### Effort

About 3-4 Claude hours for the engine, CLI and WASM (D1-D11, tests 1-5), and
1 hour for the probe script and the 13-board review. The seat PR is about 1
hour, prepared but not released.

### For Rick (decisions made here that he may veto)

- Edges from the likely range, one point only (D2). The alternative is no
  edges until rules can mark a stretch.
- Convention names from the module's definition where a description has
  none (D6 rule 2): "Transfer to !H" after "Jacoby Transfers" repeats
  the name, so it is dropped: "Jacoby Transfers: 5+ !H".
- Suit tops of 7+ written `n+` (D2): 7-card preempts read `S=7+`.

## Phase 2: richer descriptions (later)

- **Vocabulary keys from the constraints:** KC and TQ (keycard answers), A,
  Ctrl and Ctrl_x (control bids), Stop_x (notrump stoppers). Knowledge holds
  these as constraint expressions, not ranges, so each needs a translation.
- **`OR` for either/or hands:** Michaels' unknown minor, Multi, 1-or-4
  keycards. Today the ranges merge the alternatives into one hull.
- **More flags:** INV, S/O, CUE, SPL, PRE, LIM, and PEN / T/O / NEG for
  doubles. Some can be derived from the module (negative-double means NEG).
  Others need the rule to say what kind of call it is, which is a pack
  change and possibly a rule-language field.
- **`NOT`,** only for the denials a human pair would mention.
- **Edge values (`(14)15-17`),** only where a rule knowingly stretches (an
  upgrade). Optional.

## Related

- **Reading the opponents' explanations:** the seat service already passes
  `meanings` to `engine.bid_with`. `meanings::parse` should learn this
  format too, since its ranges are exact. That unblocks the lighter double
  of a weaker announced 2NT (memory: missing-doubles-rulings).
- **`theirSystem`:** the unbuilt seat-service plan
  (rusty-seat-service `docs/plan-their-system.md`), to be updated to the new
  card names (GIB-BBO, Brill, BEN-21GF, ...).
- **The players:** since PR #11 (2026-12-01) the seat service asks for and
  records `north` / `east` / `south` / `west`. Next is the engine table that
  maps an opponent robot to its doubling skill `p`.
- **Our suggested answers to the draft's open questions (section 8):**
  - keep the comma;
  - keep all six keys;
  - keep the ranges on calls that add nothing;
  - allow `!S` and plain words;
  - use `NOT` only for simple denials.
