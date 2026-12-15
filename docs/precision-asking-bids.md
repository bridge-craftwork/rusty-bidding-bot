# Precision asking bids: design (P4)

*Design note, 2026-12-13, for docs/precision-plan.md §6 P4 (with §5.3 and
§5.4). Nothing here is built yet. A Sonnet agent implements from it after
Rick's review. Relays (KK Relay, Rowberg) are out of scope: they belong to
P5, and KK Relay is the live-simulation boundary.*

## 1. What SMP plays, and what the options add

**SMP has no asking bids and no control-step answers after 1♣ and a
positive.** (Neill, *Standard Modern Precision*, 2nd ed.)

- Part 1, "1♥ minimum game forcing response" (pp. 36-38). After 1♣–1♥
  (8-11, a step response that says nothing about shape), both hands bid
  naturally, much as in a 2/1 game force. The first hand to know of an
  eight-card major fit raises it, which agrees the suit (Neill's "flag").
  Slam interest is then shown with control cue bids. The worked example
  on p. 43 goes on to RKC, the queen ask and a king ask.
- p. 45: the 12+ positives are natural (1♠, 1NT, 2♣, 2♦, 2♥; 2♠ is any
  4441). "The auction proceeds exactly as over a 1♥ response." The one
  ask is shape, not honours: 2NT over 2♠ asks for the singleton, then
  4♣/4♦/RKC (pp. 84-85, from the 2♦-opening chapter).
- Part 2, constructive auctions: Kickback (pp. 95-98), Serious 3NT, Last
  Train and Lackwood (pp. 99-102, Lackwood is RKC that also asks about
  the Last Train suit), the implied cue bid (p. 103).
- Part 3: the shortness exchange after a major flag (pp. 166-169, steps
  that show the high/middle/low side shortness). On p. 161 Neill sets
  SMP's step-by-strength responses against the "old guard" systems that
  answer with natural 8+ bids "or controls in steps". Control steps are
  what SMP gave up.

So `asking_bids = none` is SMP, and it is the default on
`Standard-Modern-Precision`. Its slam tools already exist in the pack
(control bids, Kickback, Serious 3NT, the slam layer). P4's SMP work is
to make them reachable after 1♣–positive: `after 1C:strong_club`
contexts, `we.trump` set by the flag, and Lackwood as a Kickback option.
That is rules work, and it sits outside this note's engine scope (§4.3).

The two options come from the secondary sources:

| Option | Source | Asks |
|---|---|---|
| `tab_cab` | Lambie-Hanson & Slusky, *Precision Notes* (2014), §12 | TAB (12.1.1), TAB4 (12.1.2), modified TAB (12.1.3), SAB (12.2), SCAB with reserved bids, re-asks and the abbreviated form (12.3), CAB (12.4) |
| `beta` | Dubois, *Imprecise Precision* 10.3, §2.6, §4.4.1, §6.2-6.5 | Beta (control count in steps), TAB and repeat TAB, CAB with re-ask and five-level compression, ETA (4441 trump ask) |

**An adaptation both options need.** Lambie-Hanson's asks sit on transfer
positives, and Dubois's on transfers for 12+ hands. Our default
structure is strength-first with natural 12+ positives. The asks carry
over unchanged where responder has shown a five-card suit with 12+
(1♣–1♠ / 2♣ / 2♦ / 2♥), a balanced 12+ (1♣–1NT), or a 4441 (1♣–2♠). The
"opener accepts the suit" trigger becomes opener's raise of that natural
suit below game at his first rebid. After 1♣–1♥ (8-11, shape unknown)
nothing is accepted yet, so **P4 starts the asks only after a 12+
positive** (question 2). Opener's continuations after 1♥ stay SMP's.

## 2. The asks, their answers, and the features they show

Every answer is a `step(n)` above the ask; the responder never skips
(L-H 12.3.1). Each answer's `shows` is written in the terms the knowledge
already tracks: the A/K/Q holdings (`has`, `quality`, `controls`,
`keycards`) and lengths. A disjunction of an honour and a length is kept
exactly (§3.1). In the tables, *t* is the agreed suit and *x* the asked
suit.

### 2.1 `tab_cab` (Lambie-Hanson & Slusky §12)

**TAB** (opener raises responder's natural five-card suit below game):

| Step | Shows |
|---|---|
| 1 | `quality(t) = 0` |
| 2 | `quality(t) = 1, t = 5` |
| 3 | `quality(t) = 2, t = 5` |
| 4 | `quality(t) = 1, t >= 6` |
| 5 | `quality(t) = 2, t >= 6` |
| 6 | `quality(t) >= 2` (three of the top four; J is not tracked, see Q4) |

**TAB4** (a suit known to hold four: after 1♣–2♠ and the singleton, the
three-suiter's suit): steps 1-4 show `quality(t) = 0 | 1 | 2 | 3`.

**Modified TAB** (a guess at a multi-meaning call): the first step means
"wrong suit". Only 1♣–2♠ (4441) produces a guess in our structure, when
opener bids responder's singleton. P4 needs it there and nowhere else.

**SAB** (after a 12+ positive, opener's new suit *x*): asks for support
and a control count (A=2, K=1):

| Step | Shows |
|---|---|
| 1 | `x <= 2, controls <= 3` |
| 2 | `x <= 2, controls >= 4` |
| 3 | `x >= 3, controls <= 3` |
| 4 | `x >= 3, controls >= 4` |

Steps 3-4 agree *x*: the SCAB context is `answered sab(x)` with
`partner.x >= 3`, and the answer `sets trump=x` where the language
allows it from an answer. Steps 1-2 leave the auction natural, with
keycards the only ask left (12.2).

**SCAB** (after a TAB answer, or a SAB answer that agreed a suit): the
cheapest three non-reserved bids ask about the side suits, in the order
♥ ♠ ♣ ♦ with the trump suit left out. Opener steps over three kinds of
reserved bid: game in *t* (to play), four of the strain above *t*
(Kickback), and 3NT when *t* is a minor (to play). In the rules this is
`step(n skip 4{t} <kickback call> 3N)`.

| Step | Shows (below game) | Above game (12.3.3) |
|---|---|---|
| 1 | first-round control: `has(A,x) | x = 0` | same |
| 2 | second-round: `!has(A,x), x >= 1, (has(K,x) | x = 1)` | same |
| 3 | third-round: `!has(A,x), !has(K,x), x >= 2, (has(Q,x) | x = 2)` | none: `!has(A,x), !has(K,x), x >= 2` |
| 4 | none: `!has(A,x), !has(K,x), !has(Q,x), x >= 3` | (not used) |

**Re-ask** (a second SCAB in the same suit): it clarifies the first
answer. Step 1 says the control was length (void, singleton or
doubleton), step 2 the honour, step 3 that honour and the next one down,
step 4 that honour and the next two down. Each step is a `shows` that
settles the disjunction, so step 2 after a first-round answer gives
`has(A,x), x >= 1`.

**CAB** (12.4, notrump decided by opener below 3NT, e.g. 1♣–1NT–2NT):
after a notrump positive, responder shows controls in steps of two
(`controls in 0..2`, `3..4`, `5..6`, ...). After a suit positive he
shows HCP bands (8-9, 10-11, 12-13, ...). Our 12+ suit positives make
the first step 12-13.

### 2.2 `beta` (Dubois)

**Beta** (opener raises responder's 12+ suit, or sets a trump with a
jump; Dubois 4.4.1, 2.6): responder shows a control count in steps. The
first step is `controls <= 3` after a 12+ response (Beta(3); `<= 2` is
Beta(2), after the 8-11 response, which P4 leaves out with question 2).
Each further step is one control more: `controls = 4`, `= 5`, ...

After the Beta answer:

- **TAB** (opener bids the trump suit below game, only as his first ask;
  6.3). The answers by step: 1 `quality(t) = 0`; 2 `quality(t) = 1, t = 5`;
  3 `quality(t) = 2, t = 5`; 4 `quality(t) = 1, t >= 6`;
  5 `quality(t) = 2, t >= 6`; 6 `quality(t) = 3`.
- **Repeat TAB** (trump again at once; 6.3). What it asks depends on the
  first answer. After 0 or 3 of the top three it asks length: steps 1/2/3
  show 7+/6/5 cards. After one top honour it asks which one, steps 1/2/3
  = A/K/Q. After two it asks which pair, steps 1/2/3 = AK/AQ/KQ. Every
  case is an exact `shows`.
- **CAB** (a side suit *x*; 6.4): 1 none (`!has(A,x), !has(K,x),
  !has(Q,x), x >= 3`); 2 third-round (Q or doubleton, no A/K); 3
  second-round (K or singleton, no A); 4 first-round (A or void); 5
  `has(A,x), (has(K,x) | has(Q,x))`. **Note the order: Dubois's steps
  run the opposite way to L-H's SCAB.** Repeat CAB in the same suit:
  step 1 says length, step 2 the honour, step 3 the honour and the one
  below (or a bare ace). At the five level the answers compress to
  three: neither control / second / first.
- **ETA** (opener's choice of one of the 4441's suits after the singleton
  is shown; 4.6, 6.5). Its steps run Jxxx-or-worse / one top / one top +
  J / two top / two top + J / AKQ(J). Without jacks these read as
  `quality(t)` 0 / 1 / 1 / 2 / 2 / 3. The jack is dropped (Q4).

### 2.3 The features, not the auctions

Every answer above sets exactly one of these per-seat features, and
nothing auction-specific:

| Feature | Held as | Read by |
|---|---|---|
| top honours of a suit (count, or which ones) | HonSet (A/K/Q of each suit, exact) | `partner.has(r,x)`, `partner.quality(x)` |
| control count (A=2, K=1) | HonSet | `partner.controls` |
| keycards for *t* | HonSet | `partner.keycards(t)`, `we.keycards(t)` |
| length of a suit, exact or a bound | `len` ranges | `partner.x` |
| control round in a suit (1st/2nd/3rd/none) | HonSet plus lengths, joined (§3.1) | `partner.control_round(x)` (new), `control`, `first_control` |
| support for a suit | `len` | `partner.x >= 3` |

For the partnership these reduce to **per-suit coverage**, `we.control_round(x)`.
`we.uncontrolled(r)` turns it into Rick's three slam-table states:
**every side suit covered** (`0`), **one suit open** (`1`), and
**uncertain** (a range such as `0..1`). The slam tables (Rick 12-13)
take these as keys with no new auction-specific values, and any later
convention that shows the same features (KK Relay's Control Ask, Denial
Cue-Bidding, Lackwood) feeds the same keys.

## 3. What the engine needs

What origin/main b6d4798 already has: `step(n skip ...)` (rule language
5, #150); per-seat **HonSet** (`honours.rs`, every holding of the twelve
A/K/Q cards, so "1 or 4" stays exact); conditions that mix honours and
lengths (`honour_constraints`, `narrowed_view_with_honours`);
`partner.has / quality / controls / keycards / control / first_control`;
`we.control`, `we.uncontrolled`, `we.keycards`, `we.slam`, `we.grand`
and `worth_*` (#154); the ask state (`sets ask=kind(x)`, `asked`,
`answered`, literal suits allowed). An answer's `shows` therefore
already narrows the asker's view of the answerer. **What is missing is
reading the joined facts back out, and feeding them to the slam table.**

### 3.1 Control terms read the joined knowledge (E1)

`Ctx::seat_control` (eval.rs) tests the ace, the king and the length
**separately**. A SCAB answer of "A or void" leaves the ace and the void
each Unknown, so `partner.control(x)` returns Unknown even though the
control has been shown. Fix:

- `seat_control` first tries what it does now. If that gives Unknown and
  the seat has `honour_constraints`, it tests the condition against them:
  True when `narrowed_view_with_honours(!cond)` is a contradiction, and
  False when `narrowed_view_with_honours(cond)` is. The control-bid
  dialogue (`cued`/`denied`) stays as it is.
- New seat term **`control_round(x)`**: a range in 1..4 (1 = A or void,
  2 = K or singleton, 3 = Q or doubleton, 4 = none), each bound settled
  by the same implication test. `control(x)` ⇔ `control_round(x) <= 2`,
  and `first_control(x)` ⇔ `= 1`. The two terms stay for the existing
  rules.
- Cost: only seats with honour constraints pay, which is the asking and
  keycard auctions.

### 3.2 Partnership terms (E2)

- `we.control_round(x)`: the better of mine (exact, from the hand) and
  partner's range.
- `we.uncontrolled(r)` takes an optional round. With no round it is 2
  (today's meaning, so no rule changes); `we.uncontrolled(1)` counts side
  suits without first-round control, the grand gate.
- `we.quality(x)`: my A/K/Q in *x* plus partner's shown range, deck
  limited. With `we.keycards(t)` it says whether the trump suit is solid
  (`we.quality(t) = 3`).
- All of them go into `rbb bid terms`, then `--doc docs/CONTRACT.md`.

### 3.3 The slam layer reads the exact holdings (E3)

`slam_odds` already takes partner's keycards from his HonSet, so TAB,
SAB and Beta answers narrow the keycard weights with no change. Two
keys of the table still ignore what partner has shown:

- **Trump queen.** `slam::sums` weights partner's queen by his share of
  the unseen trumps. When his HonSet settles `has(Q,t)`, use 1.0 or 0.0.
  `PartnerView` gains `q: Option<bool>`.
- **Shortness.** The table's short-hand key (`shortness_class`) is
  averaged over partner's possibilities. When his lengths show a side
  void or singleton (a SCAB/CAB answer, a 4441 singleton, a splinter),
  use that class. `PartnerView` gains `short: Option<usize>`.

`we.slam`, `we.grand` and `worth_*` then reflect the asks. **Coverage
is a gate, not a table key**, until the 10M-index tables carry it
(ROADMAP 5.7): the asker's slam rules require `we.uncontrolled = 0`, and
his grand rules `we.uncontrolled(1) = 0` and `we.quality(t) = 3` (or the
keycards and queen).

**Trick counting** (plan §5.5, main roadmap) does not exist on
origin/main. P4 does not build it. When it lands, the asker's grand rule
reads it beside `we.grand`. Exact holdings are what it needs, and the
asks supply them.

### 3.4 Smaller items

- Explanations: the asked suit in the text (`"SCAB in {x}"`), already
  possible through interpolation.
- `explain-auction` and the knowledge view: print `control_round` per
  suit in the seat summary (`honours_summary`).
- No rule-language bump: everything above is new terms, which old packs
  do not use.

## 4. Rule files in the pack

### 4.1 The card field

The plan names one enum, `precision_1c:asking_bids = none | tab_cab |
beta`. The `precision` branch instead carries six booleans (`tab`,
`tab4`, `sab`, `scab`, `cab`, `beta`), and no rule reads them. The
answers interlock: reserved bids, step order (SCAB and CAB count in
opposite directions), and which ask may follow which. Most of the 64
combinations of six switches would mean nothing. **Replace the six with
the enum** (one pack PR; BBA has no such key, so the bbsa map does not
change). Default `none`. Question 1.

### 4.2 Modules

In `conventions/bidding_conventions/precision_1c/`:

- `precision-1c-asking-lh.bid` (`param ab = ...:asking_bids default none`,
  `when ab is tab_cab`), with one section per ask:
  - **TAB triggers:** `after 1C:strong_club (P) 1S (P)`: `2S sets
    ask=tab(S)`, and the same for 2♣/2♦/2♥ (opener's raise at the three
    level). Then `after 1C:strong_club (P) 2S (P) 2N (P) <singleton>
    (P)`: TAB4 on a known suit, and modified TAB on the singleton.
  - **SAB triggers:** opener's new suit at his first rebid over a 12+
    suit positive, `sets ask=sab(x)`.
  - **CAB trigger:** `after 1C:strong_club (P) 1N (P)`: `2N sets
    ask=cab_nt`.
  - **Answers by state, not by auction**, so they serve every trigger:
    `when asked tab(t)`, `when asked tab4(t)`, `when asked sab(x)`,
    `when asked scab(x)`, `when asked cab_nt`, each with
    `step(n) ... artificial shows ...` as in §2.1.
  - **SCAB asks:** `when answered tab(t)`, or `answered sab(x)` with support shown, and
    after each SCAB answer. Opener's `step(k skip 4{t} <kb> 3N)` sets
    `ask=scab(x)`, with *x* named per trump in the rule
    (`when trump is S` lists ♥ ♣ ♦). A second ask in the same suit is
    the re-ask (`sets ask=scab_re(x)`). Above game the answers switch to
    the three-step table (`when me.last > 4{t}`).
- `precision-1c-beta.bid` (`when ab is beta`): the Beta trigger
  (opener's raise after a 12+ positive) with `sets ask=beta`, the
  control-count answers, then `asked tab(t)` / `tab_re(t)` / `cab(x)` /
  `cab_re(x)` / `eta(t)` and the five-level compression. The answers
  reuse the `asked` kinds of the L-H module only where the steps agree
  (TAB, steps 1-5). CAB has its own kind because Dubois's order is
  reversed.
- **Gating against the natural rules.** Under `tab_cab` or `beta`,
  opener's raise below game *is* the ask, whatever his strength, so P2's
  natural raise rules in `precision-1c-rebids.bid` take `when ab is
  none`. Otherwise partner reads the raise as the ask while the bidder
  meant it natural ("calls read as a higher rule than chose them"). A
  minimum opener with a fit jumps to game or bids notrump (Q6).
- **Opener's judgment (Rick 12-12: judgment in code).** The rules hold
  no thresholds. Opener asks only when `we.worth_ask(6, t, c)` or
  `worth_yes` or `worth_try`, and otherwise bids game. He asks SCAB first
  in a side suit where `!we.control(x)`, then the next. He places with
  `we.worth_yes(6|7, t, c)` and the coverage gates of §3.3. Kickback,
  the reserved bid, stays the keycard ask.
- **Interference** over an ask or an answer: asks off and bidding goes
  natural in P4 (Dubois §5.3's uniform system, double or redouble = step
  1 and pass = step 2, is Q5).
- **Notes and alerts.** `precision-1c.notes.md` gets an "Asking bids"
  section: sources by section number, the strength-first adaptation, the
  dropped jacks, deviations. `alerts.toml` entries for every ask and
  answer (artificial, ACBL alert).

### 4.3 SMP's own slam path (`asking_bids = none`)

This is not engine work, but it is P4. Check that control bids,
Kickback, Serious 3NT and the `we.slam` entries fire after 1♣–1♥ and
after 1♣–12+ once a suit is flagged (`rbb bid rules -a "1C P 1H P 1S P
2S P"` on `Standard-Modern-Precision`). Add Lackwood as a Kickback
option if Rick wants it (Q7).

## 5. Tests and judging

**`.test` cases** in our own hands (never the books' examples):

- every step of every answer table (TAB 6, TAB4 4, SAB 4, SCAB 4 plus
  the 3 above game, re-ask 4, CAB 3+; Beta, repeat TAB, CAB 5 and its
  re-ask, ETA);
- reserved-bid skipping: a SCAB with trump ♠ steps over 4♠ and 4NT, and
  with trump ♦ over 3NT and 4♥;
- the triggers: TAB after each 12+ suit positive, TAB4 and modified TAB
  after 2♠ 4441, SAB at the first rebid, CAB after 1NT;
- opener's placement: a grand bid with all first-round controls shown,
  a stop in game with one suit open, a stop in six with a missing
  trump honour;
- the gating: with `asking_bids = none` the same auctions bid as before
  (the 2/1 tripwire, plus `bid test` on the SMP card);
- interference over an ask: natural.

**Engine tests** (Rust, `./dev-build.sh test`): `control_round` from
"A or void" then "the honour" (the re-ask settles it); `we.uncontrolled(1)`;
the queen and shortness inputs to `slam::sums`. CONTRACT.md is
regenerated with `rbb bid terms --doc`.

**Measurement** (Rick's targeted-test rule, 12-12):

1. Deals: `rbb select --from pavlicek --rotate --where '<1♣ opener
   opposite a 12+ positive, combined HCP >= 29>' --limit 2000 --pbn`,
   the condition taken from the pack's `deals-1c-12plus-*.dlr` scripts
   with a slam-zone floor. The deals are pre-solved, so no DD cost.
   Write them PBS-shaped with `% CC1/CC2` naming
   `Standard-Modern-Precision`. First check that most of them reach an
   ask in the variant arm.
2. `self_ab.py --pbs <dir> --base precision_1c.asking_bids=none
   --variant precision_1c.asking_bids=tab_cab --side ns`, and again for
   `beta`. Both arms use one binary at the exact merge base (an engine
   change is judged separately: E1-E3 must leave `none` unchanged).
3. Verdict: the `errors_diff.py` VERDICT line (p-weighted contract
   errors of the asking side), with halves that agree. Report it for all
   boards and for the boards whose first difference is at or after
   opener's rebid. Distance from par goes beside it.
4. Background: `compare SCS16_1C_1SuitedResp SCS16_1C_1SuitedOpnr
   SCS16_1C_any_8plus_Resp SCS_1C_any_8plus_Resp --limit 50` against
   BBA (`Precision-14-16`), reading only the slam boards. BBA plays no
   asks, so this is background, not the verdict.
5. The engine part (E1-E3) is a judgment-neutral reading change on
   every 2/1 card: the 3-card tripwire must show 0 changed calls. Where
   E3 moves a slam call on a 2/1 card, that is a separate adoption under
   the slam rules (rbb select on the touched sequence).

## 6. Questions for Rick

1. **Card field:** replace the six booleans on `precision` with the
   plan's enum `asking_bids = none | tab_cab | beta`? (Proposed: yes, for
   the reasons in §4.1.)
2. **Scope:** asks only after 12+ positives (1♠ / 1NT / 2♣ / 2♦ / 2♥ /
   2♠), with 1♣–1♥ sequences left to SMP's natural bidding and cue bids?
   Both sources build on shape-first positives, which 1♥ is not.
3. **Default:** `none` on `Standard-Modern-Precision`, since SMP plays
   no asks (Neill pp. 36-45, 161)? Should the options be off on the BBA
   profiles as well?
4. **Jacks** are not tracked. L-H's "three of the top four" and
   Dubois's ETA jack steps read as counts of the top three only. Is that
   acceptable, or should the trump jack be tracked (a 4096 → 8192-state
   HonSet, or one extra bit for the trump suit only)?
5. **Interference over the asks:** asks off and natural (proposed for
   P4), or Dubois's uniform steps (double/redouble = step 1, pass = step
   2) for both options?
6. Under the ask options **opener's raise is always the ask**, so a
   minimum opener with a fit bids game or notrump directly. Accept that,
   or keep a natural raise and start the asks one step later? That
   departs from both sources.
7. **Lackwood** (Neill pp. 100-102) as a Kickback option on the SMP
   card: now, or later?

## 7. Estimate (Claude hours)

| Item | Hours |
|---|---|
| E1 `control_round`, the joined control reading | 1.5-2 |
| E2 `we.control_round`, `we.uncontrolled(r)`, `we.quality` | 1 |
| E3 slam-table queen and shortness inputs | 1-1.5 |
| Engine tests, CONTRACT.md, tripwire | 1 |
| Pack: the enum field, `precision-1c-asking-lh.bid` and its tests | 3-4 |
| Pack: `precision-1c-beta.bid` and its tests | 2-3 |
| SMP path check (§4.3), notes, alerts | 1 |
| Measurement: deal selection, two self A/Bs (about 1 h CPU per arm at 4 cores), reading | 2 |
| **Total** | **12.5-15.5** |

## Sources

- D. Neill, *Standard Modern Precision*, 2nd ed., Master Point Press 2017
  (Rick's copy): pp. 36-38 (1♣–1♥ development, flag, control cue bids),
  p. 43 (an RKC example after 1♣–1♥), p. 45 (12+ and passed-hand
  positives), pp. 84-85 (4♣/4♦/RKC after relays, also after 1♣–2♠),
  pp. 95-98 (Kickback), pp. 99-102 (Serious 3NT, Last Train, Lackwood),
  p. 103 (implied cue bid), p. 161 (step responses vs control steps),
  pp. 166-169 (shortness steps). Cited by page only.
- C. Lambie-Hanson and M. Slusky, *Precision Notes* (2014), §2.2 and
  §12.1-12.4.
- P. F. Dubois, *Imprecise Precision*, Release 10.3 (2022), §2.6, §4.3,
  §4.4.1, §4.6, §5.3, §6.2-6.5.
- Engine origin/main b6d4798: `crates/engine/src/honours.rs`,
  `knowledge.rs` (`add_honours`, `narrowed_view_with_honours`),
  `eval.rs` (`seat_control`, `we_control`, `slam_odds`, `worth_of`),
  `slam.rs` (`sums`, `odds`, `worth`); #150 (`step(n skip ...)`), #154
  (slam layer); docs/precision-plan.md §5.3-5.5, §6 P4; ROADMAP 5.7
  (Rick 12-12/13: judgment in code, tables keyed by features).
- Pack `precision` 47ea2c4: `precision_1c/convention.toml` (the six
  booleans), `precision-1c-rebids.bid`, `rules/slam/kickback.bid` (the
  ask/answer pattern).
