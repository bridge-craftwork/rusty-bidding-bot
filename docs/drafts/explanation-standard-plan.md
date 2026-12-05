# Plan: send explanations in the robot explanation standard

Status: **parked** (Rick, 2026-12-02). The bidding work comes first: the
lower-level fundamentals on pack branch `bottom-review`, then the top
rebalance. Pick this up after that, or sooner if Brill's host starts
expecting the format.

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
