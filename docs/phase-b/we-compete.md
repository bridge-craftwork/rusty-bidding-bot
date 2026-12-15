# `we.compete`: act, stop, double (design)

> **Note (2026-12-13, brought into main from branch `b3-design`).** The
> design was written before the build. `we.compete` is built (`crates/engine/src/compete.rs`,
> `tuning.compete.*`, tests in `crates/engine/tests/compete.rs`); the sections below
> that say "not built", the estimates (§11) and the rule positions (rbb 0.22.0) are
> as of 2026-12-10/11 and are stale. §13 (`we.game`) is a proposal, not built.
> docs/PRIMITIVES.md describes what exists.

Status: **design accepted, not built** (2026-12-10). Rick asked for it
on 2026-12-10, with the model below agreed beforehand, and accepted the
seven recommendations the same day (§12, "Rick 2026-12-10"). The build
starts after the 1NT invite × accept grid and the item 4 adoption;
engine PRs go to Rick for merge. This is design only:
no engine or rule code. It sits beside docs/phase-b/decision-points.md
(bands), which it feeds: `we.compete` is the static answer at the
competitive decision points, and the `compete` band (§9) is where a
simulation may overrule it near its edges.

**Added 2026-12-11 (proposal, for Rick's review): §13, `we.game`**, the
game-level sibling (`bid | try | stop`), on the same machinery. It does
not change §0-§12.

Rule positions are from `rbb bid rules` (rbb 0.22.0, rule language 4)
on the pack's `bottom-review` branch (`--rules-at origin/bottom-review`).
Double-dummy results are from `rbb dd`.

## 0. Summary

- **One primitive, one question:** "should our side act here, stop
  here, or double?" `we.compete(x) is act | stop | double`, per strain
  `x` we might play in. A fourth answer, `defer`, exists only where my
  pass is forcing (§5).
- **Inputs, as agreed:** the balance of power (`power`, #127,
  `valuation.power_majority` 21); total trumps (our fit and theirs, the
  Law of Total Tricks); vulnerability and scoring; their shown floors and
  tops. The answer comes from comparing three expected scores (stop,
  double, act) from a small trick model (§2). It is a static answer,
  computed in microseconds, and it can be read back as a condition on
  the bidder's hand.
- **`act` is a self-imposed force.** In scope (§3), the engine removes
  my pass from the candidates, exactly as partner's forcing call does.
  The sequence rules then pick the call, with the keep-alive band (−16
  to −45) as the fallback. A call is picked only if its `shows` admits
  my hand. If none does, I pass: never misdescribe.
- **`stop` is the mirror:** a ceiling. Competitive bids above the safe
  level are removed, unless I am forced.
- **`double`:** penalty doubles that admit my hand are preferred to
  bids, and the pass is removed. If no double admits my hand, I pass.
- **Partner reads my pass** as "`we.compete` did not say act or double,
  or it did and no call fitted". Today a pass says only what priority
  gives it. This new denial is the main engine work (§4).
- **The forcing pass (Rick's first addition).** Where partner still
  has a call to come and my pass would be forcing (§5.1), a hand whose
  answer depends on partner's cards makes a forcing pass, and partner
  chooses between double and bidding on.
- **Each seat judges from its own view (Rick's second addition).** The
  term is evaluated for the seat to call: its own hand plus what partner
  has shown, including the new reading of partner's pass. My "stop"
  pass removes only the hands that would have acted, so partner's extra
  trumps, shortness or values can still clear the bar (§6, examples
  §7).
- **Identity:** with no `compete` scope declared (the pack as it is),
  the engine bids and reads exactly as today. A shadow mode evaluates
  the answer everywhere without acting on it, which gives the work queue
  before any rule changes (§10).

## 1. Where the decision is made today

Competitive judgment is spread over priorities and thresholds:

- **The Law** (`total-tricks.bid`, priority −4): 2x / 3x / 4x "Competes:
  to play" at 8 / 9 / 10+ trumps by `lott_trumps(x)`, which counts our
  trumps only (plus the takeout doubler's fourth card) and takes one off
  at unfavourable. "Not clearly our hand" is `hcp + partner.hcp.min <=
  game_points − 1`, a bound on our strength alone.
- **Penalty doubles** (`penalty-doubles.bid`, priority −5/−6): their
  strength gates are named constants. `balance_known` 21 is already
  marked "primitive: balance of power"; `pen_known` 20, `pen_known_alone`
  22, `sac_balance_known` 16 and others are marked as cuts that power
  should replace (docs/DOUBLING-CONSTANTS.md in the pack).
- **Silence passes** (after-interference.bid:1044 and advances.bid:696,
  "No further bid", −20; rebids.bid:1364 "Minimum: no game", −5).
  A silence pass denies what outranks it and nothing else.
- **Balancing** (`balancing.bid`, priority 0/1): fixed floors. The
  double needs a singleton or void in their suit, 8+ HCP and three of
  each other suit. A three-level suit needs 11+ total points.
- **Over our game** (penalty-doubles.bid:404-413): after they sacrifice
  and the auction is passed round to the game bidder, "Their sacrifice:
  values, partner may bid on" or an all-offence 5M. The seat directly
  over their sacrifice has no pass and no bid-on rule
  (`1S 2H 3H P 4S 5H`, South: only the two penalty doubles; a pass there
  is "No rule applies", unread).

Two engine facts matter here:

1. **A forced pass is removed, not read.** `choose_from` drops a
   candidate pass when `Position::must_bid` holds, unless the pass rule is
   `artificial` (engine.rs, "partner's call is forcing"). If nothing is
   left, the engine passes with no rule (CONTRACT, "How a call is
   chosen", 4-5).
2. **A game force forbids every pass while they hold the contract.**
   `below_game` returns true when the last bid is theirs, so in a game
   force over their sacrifice both of us must bid or double. There is no
   forcing pass. In `1S P 2H P 3H P 4H 5D`, North is "forced to bid: 0
   rules can apply" and passes unread.

## 2. The primitive

### 2.1 Inputs

For the seat to call (the actor), a strain `x` we could play in, and
their strain `y` (their last natural bid; `they.strain`):

| input | from | today's term |
|---|---|---|
| `F`: our trumps in `x` | my length + partner's shown floor | `we.fit(x).min` |
| `G`: their trumps in `y` | their shown floors, raised by what my holding implies: `max(they.fit(y).min, 13 − me.y − partner.y.likely)` | `they.fit(y)`, `partner.y` |
| `T = F + G` | total trumps (the Law) | new |
| `H`: our strength | my HCP (points with a fit) + partner's likely range, capped by their floors and tops | `power` internals (#127) |
| `L`: the level | the cheapest legal bid in `x`; their contract's level | position |
| vulnerability, scoring | the board | `favourable`, `imps`, ... |
| `p`: their doubling chance | the fitted doubling model, profile `default` (mean of BBA and Brill) | TOOLS 2.2; BIDDING-MODEL 3.15 |

The `G` estimate is where my shape enters: a singleton in their suit
raises their likely fit, so the total trumps rise and acting gains. A
stack in their suit lowers it, and doubling gains. This is the half of
the Law that `total-tricks.bid` does not count (JUDGMENT-LAYER §2b,
item 1).

### 2.2 The trick model (version 0)

The Law gives the total tricks; power splits them:

```
t_us   = T / 2 + (H − 20) / c          c = tuning.compete.hcp_per_trick (3)
t_them = T − t_us
```

Each is spread as a normal distribution (σ = `tuning.compete.spread`,
1.25 tricks) over whole tricks. Three expected scores, at the board's
vulnerability, from our side's view:

- **stop**: they play their contract undoubled;
- **double**: they play it doubled;
- **act**: we play `L x`. If it fails, it is scored
  p × doubled + (1 − p) × undoubled, as the contract errors are
  (CLAUDE.md, "Judging a change", 2026-12-05).

At matchpoints the expected scores are replaced by the chance of
beating the other two (the frequency, not the size), since a part-score
plus is a top. This is the scoring half of the hedge that today's
`hedge_weight` approximates.

**The answer** is the best of the three, with one margin:
`tuning.compete.margin` (default 0) on act against stop. In the direct
seat, when partner still has a call (§5), a second margin
`tuning.compete.leave_to_partner` applies: close cases stop, because
partner will see my pass's meaning and his own hand (§6).

**The safe level** for `x` is the highest level at which act still
beats stop. It is the ceiling that `stop` enforces (§3.3).

Version 0's `c`, σ and the T estimate are starting values. **Version 1
fits them**: P(our contract makes) and P(their contract fails) by T,
the power margin and the level, on the DD tables of the 100k random
deals at the decision points (the B2 pool, decision-points §3), even
half fitted, odd half checked. This is the same way the doubling
constants are being set (Rick 2026-12-05: thresholds come from DD
feature studies). The fit is registered (TOOLS 6.3,
`probes/results/compete-model.toml`). The rules never see a number.

### 2.3 As a term, and resolved for reading

`we.compete(x) is act | stop | double | defer` in a condition; `we.compete
is act` means "for some `x`". It is hand-dependent: `hand_dependent`
lists it beside `power`.

For reading, the term resolves to **a condition on the bidder's hand**,
as `power` does (`Ctx::power_cond`). The answer depends on the hand only
through three numbers: my measure (HCP, or points with a fit), my length
in `x` and my length in `y`. The engine evaluates the answer on that
grid (38 × 14 × 14 cells, microseconds, cached by position), merges the
cells into boxes, and writes the result as a disjunction of ranges:
`(hcp >= 11, H >= 4) | (hcp >= 13, H = 3, S <= 1) | ...`. That is the
form the knowledge store already holds for disjunctive `shows`. Where
the store can keep only a projection, it keeps the projection, which is
looser but still sound (CONTRACT: a reading never excludes a hand the
calls allow). `knowledge_soundness` gains the case.

## 3. Engine semantics at the actor's turn

### 3.1 Scope

Opt-in, in the pack, by a declaration like `force game ... when`:

```
compete when they.bid, they.still_bidding, !asked, !game_reached          # part scores
compete when they.bid, they.over_our_game, !asked                           # their bid over our game (§5)
```

The engine evaluates `we.compete` only where a `compete when` context
holds. With no declaration nothing changes, and that is the identity
(§10). The pack's first scope is narrow on purpose: no first-round
actions (openings, direct overcalls of an opening, responses), which
are agreements with floors the card prints. Families join one at a time
(§8).

`they.over_our_game` is new: their last bid was made over our game bid.

### 3.2 `act`: a self-imposed force

In `choose_from`:

```
let forced = pos.must_bid(actor) || compete == Act || compete == Double;
```

The pass is filtered as a force filters it (a pass marked `artificial`
still survives). The ranking is untouched: the sequence rules at
priority ≥ 0 come first when they fit, then the judgment band (−4 to
−15), then the keep-alive band (−16 to −45). The Law's calls and the new
keep-alive compete calls (§8) are where most acts land.

**Never misdescribe.** If no candidate except the pass survives, the
force is dropped and the ranking runs again, so the pass that wins
keeps its rule and meaning (not "No rule applies"). The trace says
`compete: act; no call admits the hand: pass`. This is the difference
from a partnership force, where no candidate leads to an unread pass.

**The reader check.** A candidate may be picked only if its rule is the
one partner reads the call by (`read_as`), as decision-points §2.1 step
5 requires of a sweep's candidates. In `1H 1S 2H 2S`, North's 3♥ is read
as rebids.bid:1370's game try (16 points), not as the Law's 3♥. So
North's 3♥ "to play" never fits a minimum, and act there falls through
to the pass. (With the card's maximal doubles, 3♥ is competitive and
fits.)

### 3.3 `stop`: a ceiling

With `stop`, a candidate bid above the safe level for its strain is
removed if all of these hold:
- I am not forced (`must_bid` is false);
- its rule is in the judgment or keep-alive bands (priority ≤ −4), or
  joins the decision by `decide compete` (§9);
- it is natural and does not force or ask (no `sets forcing`, no `sets
  ask` other than `signoff`, not `artificial`).

Sequence rules at priority ≥ 0 are not capped in the first version.
They describe values and shape that the trick model does not see (game
tries, cue bids, opener's seven-card rebid). Whether a sequence rule
joins the ceiling is decided family by family, with its measurement
(§12, decision 3: only by `decide compete`).

### 3.4 `double`

The pass is removed (§3.2). Among the survivors, doubles keep their
rank, and bids below the doubles' best priority are removed. A double
must still admit the hand through its own `shows`: the penalty rules'
suit and quick-trick conditions stay, and their strength constants move
onto power (§8). If no double survives, I pass, as in §3.2.

### 3.5 Partner already forced me

When `must_bid` holds before `we.compete` is asked, `stop` and `defer`
are not available. The answer only orders double against act.

### 3.6 Traces and tools

- `rbb call --json` gains `compete: {scope, strain, answer, safe_level,
  inputs: {F, G, T, H, L, p}, scores: {stop, double, act}, fallback}`
  (null outside scope).
- `rbb bid rules` prints the scope and the answer's condition as
  resolved for the position ("act if hcp >= 11, H >= 4 | ...").
- `explain-auction` marks the knowledge a pass gained from `we.compete`
  (`*` as for any change, and the source "compete: not act").
- `compare` counts "compete: act, no call fits" and "compete: stopped
  under the ceiling" positions, for the work queue.

## 4. Reading a pass (the main engine work)

### 4.1 What the pass means

At a position in scope, a pass is made in exactly these cases:
- the answer was `stop` (or `defer`, where that is the forcing pass,
  §5);
- the answer was `act`, and no bid admitted the hand;
- the answer was `double`, and no double admitted the hand.

So the pass's reading is today's reading (its rule's `shows`, and the
denial of every candidate that outranks it) **and** this denial:

```
not ( (act    ∧ any(admits(c) for c in bids))
    ∨ (double ∧ any(admits(c) for c in doubles)) )
```

`act` and `double` are the resolved conditions of §2.3, and
`admits(c)` is candidate `c`'s `shows ∧ when`, resolved for a denial
(`resolve_denied`). The candidates are those `cands_at` lists at that
position, after the reader check. The candidates that already outrank
the pass are denied today. This adds the ones ranked below it, which a
force or an act would have lifted over the pass.

It is sound by construction. A hand that passed is either a stop hand,
or an act hand that no bid admits (then each conjunct
`act ∧ admits(c)` is false), and the same for double. A term that
cannot be judged for another hand counts as false inside the denial, as
today.

### 4.2 Where it goes

In `advance_from`, after the negative-inference loop: if the call is a
pass, the position is in scope for the caller, and the caller's side
has `compete` declared, compute the expression above and `k.add(Not)`
it. The `Review` (explain-auction) records it as its own line so a
ticket shows where the knowledge came from.

### 4.3 Reading a competitive call

A call the engine picked under `act` is read as its rule's `shows`,
plus `we.compete(x) is act` only where the rule says so. The pack's
compete calls add `shows we.compete(x) is act` (§8). A sequence rule's
call keeps its sequence reading: it was the best description, and the
force only made it eligible over a pass. The same holds for double.

### 4.4 Cost and fallback

The grid is evaluated once per (position, caller) and cached with
`cands_at`. If the store cannot carry the conjunction with the
candidates' `shows`, the sound shortcut is to deny `act` cells where
every bid's `admits` is a superset, which are usually the cells with the
fit (the Law's calls). The engine PR measures which one the store
carries, as decision-points §2.6 does for banded readings.

## 5. The forcing pass (Rick's first addition)

### 5.1 When a pass is forcing

`pass_forcing(me)` is **public**: both partners must compute the same
thing, so it reads only what the auction has shown, never my hand. A
pass is forcing when partner still has a call to come (my pass does not
end the auction) and one of these holds:

1. **A game force:** our side is in `forcing = game` (2/1, a GF relay,
   `force game` declarations) and they have bid over us below our game,
   or over our game.
2. **Our hand by the balance of power:** the shown power is ours
   (`power is ours` computed from both partners' *shown likely* ranges,
   not my hand), and they bid over our part score at the three level or
   higher. The threshold is `valuation.power_majority` (21), as #127.
3. **Their sacrifice over our game:** we bid game, the game was not
   itself a sacrifice or a preempt (the bid did not come from the Law's
   "Competes: to play", `ask=signoff` with power not ours), and they bid
   over it.

Not forcing:
- in the pass-out seat (my pass ends it);
- after partner has made a forcing pass in this round (§5.3: then I
  must double or bid);
- after a penalty double or redouble by our side in this round.

### 5.2 The answer where a pass is forcing

Where `pass_forcing(me)` holds, `stop` is not an answer: our side will
not sell out undoubled. The answers are `double`, `act` and `defer`:

- **defer** when the answer **depends on partner's cards**. The engine
  evaluates the act/double comparison at the edges of partner's likely
  ranges: his length in their suit (low and high) and his strength (low
  and high). If those evaluations disagree, partner's hand decides it,
  and partner will see it. This is "double-or-bid values": enough to do
  one or the other, not enough to know which.
- **double** or **act** when every edge agrees.

This test needs no new margin. It reuses the model of §2 four times. It
is also the "grey level / sensitivity" primitive of Rick's 2026-12-09
judgment-tools ideas, in its first use.

### 5.3 Engine changes for the forcing pass

1. **A pass rule may carry `sets forcing=round`** (a forcing pass).
   Partner then must call if RHO passes, with the existing round-force
   machinery (`opponent_acted` releases it if RHO acts). `bid check`
   refuses `sets forcing` on a pass outside a `pass_forcing` context.
2. **`must_bid` and the forcing pass:** today, in a game force over
   their bid, both partners must act. The force stays as it is, with one
   exception: a forcing-pass candidate (item 1) survives it when
   `pass_forcing(me)` holds, as an `artificial` pass survives today.
   Every other pass is still removed. So the first of us to call after
   their bid may make the forcing pass, and the second, now under the
   pass's round force or the game force, must double or bid. With no
   forcing-pass rule in the pack, nothing changes.
3. **`we.compete is defer`** as a term, so the pack's forcing-pass rule
   reads it.

### 5.4 The rules (pack)

A new `competitive/forcing-pass.bid` (the pack writes it; sketch):

```
when pass_forcing, !asked
  X   "Penalty: I would defend"            shows we.compete is double, ...   sets ask=penalty
  P   "Forcing pass: double or bid on, partner decides"
                                           shows we.compete is defer         sets forcing=round
  5x  "Bids on: I would play"              shows we.compete(x) is act, ...   (x = our agreed suit)

when partner.last=P, partner_forcing_pass, rho.last=P
  X   "Doubles their contract (after the forcing pass)"   shows we.compete is double
  5x  "Bids on (after the forcing pass)"                  shows we.compete(x) is act
```

Partner's answer to a forcing pass is to double or bid on. Then the
forcing passer may **pull** the double. Expert standard: a direct bid
of 5x is "to play", while pass followed by pulling partner's double is
stronger, a slam try (§12, decision 4).

Over the passed-round sacrifice rules that exist today
(penalty-doubles.bid:404-413, "partner's pass is not forcing"): where
`pass_forcing` held, partner's pass *was* forcing and those rules'
premise changes. They become the "after the forcing pass" answers above,
and keep their constants (`sac_values_min`, `offence_hand`) as `shows`
until power and the trick model replace them.

## 6. Each seat judges from its own view (Rick's second addition)

`we.compete` is evaluated for the seat to call, from that seat's hand
and what partner has shown, including partner's pass under §4. Nothing
is shared but the auction. Four properties keep my stop from silencing
partner:

1. **My stop pass removes only hands that would have acted.** The
   denial of §4.1 takes out the act cells for which a call fitted. In
   the common case (no competitive call fitted), it takes out nothing,
   and partner reads exactly today's pass.
2. **Partner evaluates with my likely range, not my floor.** `power`
   uses partner's *likely* range (#127). After my stop, my likely range
   drops only by the act cells removed, which are the top of it.
3. **What I could not see, partner can.** My evaluation used partner's
   *likely* length in our suit and in theirs. His real ones (a fourth
   trump, a singleton in their suit) change T by one or two, which is a
   full level under the Law. Extra values above his likely range move H.
4. **The balancing seat needs no extra king.** BIDDING-MODEL 3.8's
   "borrow a king" is built into the model: the balancing seat's H
   already counts partner's likely values. Partner reading a balancing
   call made under `act` gets the act cells, which were computed with
   his own range. So no king is counted twice, and none needs
   subtracting. The fixed-range balancing calls (the 12-14 1NT) keep
   3.8 as written.

In the direct seat, with partner still to call and the pass not
forcing, `leave_to_partner` (§2.2) tilts the close cases to stop:
partner gets the last word with more information. In the pass-out seat
my pass is final, and the plain comparison decides.

## 7. Worked examples

Model numbers are version 0 (§2.2: `c` 3, σ 1.25, p 0.3 at a part score,
0.5 at the five level), so they illustrate the mechanism, not a
calibration. Each first round is given as a forced prefix (as `rbb
grid` forces one). Today's calls are from `rbb call` (rbb 0.22.0, pack
`bottom-review`, 21GF-DEFAULT).

### 7.1 (a) We stop at two; partner balances with shape

Dealer North, North-South vulnerable (unfavourable), IMPs.
`1♥ (1♠) 2♥ (2♠) ?`

```
North  ♠Q74 ♥AQ852 ♦K6 ♣J53      12 HCP
East   ♠AKT96 ♥J7 ♦A97 ♣K87
South  ♠82 ♥K964 ♦Q853 ♣Q42       7 HCP     (South' below: ♠2 ♥K96 ♦Q8532 ♣Q942)
West   ♠J53 ♥T3 ♦JT42 ♣AQT6
```

**North over 2♠ (direct seat, partner to call, pass not forcing).**
F = 5 + 3 (the raise's floor) = 8. G = 8 (five shown by East, three by
West's raise; North's three spades leave the estimate at the shown
floor). So T = 16. H = 12 + South's likely 6 = 18: power theirs.
t_us 7.3, t_them 8.7. Scores: stop −106, act (3♥) −224, double −449.
**Answer: stop.** North passes. Today he passes too: rebids.bid:1364
"Minimum: no game", 10-14.

**What North's pass tells South.** The act cells for North are a sixth
heart or a singleton spade with 13+. The bids that could carry them in
North's seat: 3♥ is read as the game try (rebids.bid:1370, 16 points),
so it admits no minimum (§3.2). No act call fitted, so the denial of §4.1
is empty. South reads North as today: 10-14 HCP, five or more hearts,
spades 0-4, likely 12. (With the card's maximal doubles, 3♥ is
competitive, and North's pass would also deny "six hearts and 13-14".)

**East passes. South, in the pass-out seat (the pass is final).**
F = 4 + 5 = 9. G = 13 − 2 − North's likely 3 = 8. T = 17.
H = 7 + 12 = 19: even. t_us 8.2, t_them 8.8. Scores: stop −116, act
(3♥) −83, double −483. **Answer: act.** The two seats combine as
designed: North's stop said nothing that silenced South, and South's
fourth trump, which North could not count, cleared the bar.

Which call? Today the Law hedges at unfavourable IMPs:
`lott_trumps(H)` is 4 + 5 − 1 = 8, the 3x rule needs 9, and the hedge
rule's exception is for matchpoints only. So no bid admits the hand,
and South passes, both today (`rbb call`: "No further bid") and under
`we.compete` with today's pack (act, no call fits). Not vulnerable, or at
matchpoints, today's engine bids 3♥. Family 2 of §8 is what makes the
answer reach the table: the hedge moves out of the rule's count and into
the model's vulnerability and scoring (§9). Then the Law's 3♥ shows nine
trumps, admits South's hand, and South bids 3♥.

**South' (three hearts and a singleton spade):** `♠2 ♥K96 ♦Q8532
♣Q942`. F = 8, but G = 13 − 1 − 3 = 9, so T = 17 again, and H = 19.
**Answer: act**, by the same scores. Even without the hedge, the Law's
3♥ does not admit this hand: eight trumps. No bid in South's candidates
fits, so South passes (never misdescribe), with the trace `compete:
act; no call admits the hand`. This is the gap §8 fills with a
keep-alive call, "3♥: competes, eight trumps and shortness in theirs"
(`shows we.fit(H).min >= 8, S <= 1, we.compete(H) is act`). Today
South' passes at every vulnerability and scoring ("No further bid").

### 7.2 (b) A forcing pass at the five level

Dealer North, North-South vulnerable, East-West not (they are at
favourable), IMPs.
`1♠ (2♥) 3♥ (P) 4♠ (5♥) ?`. 3♥ is the cue bid, a limit raise or better
(after-interference.bid:398). 4♠ is "Accepts: game in ♠"
(after-interference.bid:888).

```
North  ♠AQJ53 ♥2 ♦KQT74 ♣A5      16 HCP
East   ♠—  ♥AKJT74 ♦J83 ♣KJ72
South  ♠K872 ♥85 ♦A96 ♣Q943       9 HCP
West   ♠T964 ♥Q963 ♦52 ♣T86
```

Double dummy: North-South make 11 tricks in spades (5♠ +650); 5♥ by
East makes 9 (5♥ doubled −2, +300; undoubled +100).

**Is South's pass forcing?** Partner has a call to come. Power by the
shown likely ranges: North about 15 (opened, accepted), South about 11
(the cue's 7-19 HCP, likely), so 26: ours. We bid game, not as a
sacrifice, and they bid over it. So `pass_forcing` holds by §5.1 items
2 and 3. (Not by item 1: the cue was forcing for one round only.)

**South's evaluation.** F = 4 + 5 = 9. North's hearts are 0-6 as shown,
likely 0-3. H = 9 + 15 = 24, ours. At the edges of North's heart length
(§5.2):

| North's hearts | G | T | act (5♠) | double | better |
|---|---|---|---|---|---|
| 0 | 11 | 20 | +450 | +351 | act |
| 1 | 10 | 19 | +310 | +491 | double |
| 3 | 8 | 17 | −24 | +766 | double |

The answer flips on North's heart length, so **South defers: a forcing
pass.** (With a third heart South doubles at every edge, so his direct
double shows that. With five spades and a void he bids 5♠ at every edge,
so his direct 5♠ shows that.)

**What the forcing pass tells North:** South's cells are those whose
answer flips, which here means at most two hearts (three doubles
directly) and not the five-spade void that bids directly. So South's
likely hearts are 1.

**West passes. North must double or bid** (the round force of the
forcing pass; with a game force he would be forced as well). Stop and
defer are not available (§3.5). F = 5 + 4 = 9. G = 13 − 1 (his own
singleton) − 1 (South's likely) = 11. T = 20. H 24. Scores: act (5♠)
+450, double +351. **Answer: act: 5♠** (+650 at the table).

With `♥K32` instead of the singleton (and one diamond fewer), North
counts G = 13 − 3 − 1 = 9, T = 18: double +627, act +147. **Double.**
The forcing pass handed the decision to the hand whose heart holding
decides it.

**Today:** South has only the two penalty doubles
(penalty-doubles.bid:166, :128), neither fits, and South passes with "No
rule applies", unread. North, passed round, doubles with "Their
sacrifice: values, partner may bid on" (penalty-doubles.bid:404): +300
instead of +650, 8 IMPs.

## 8. Floors to move first

A competing hand finds a call only if some rule's `shows` admits it.
`act` removes the pass, but the pass comes back whenever nothing fits.
So `we.compete` is worth only what the candidate calls cover. These
families need their fixed floors moved onto power and the trick model,
in this order (the order is by the JUDGMENT-LAYER §1 loss table: "W
outbid, did not compete" and "W let them play" were the two largest
competitive losses):

1. **Balancing when they stop low with a fit** (`balancing.bid`, the
   pass-out seat after `1x P 2x P P`). Today the double needs a
   singleton or void in their suit, 8+ HCP and three of each other suit
   (balancing.bid:336). The three-level suit needs 11+ total points
   (:399-409). Move: the double admits a doubleton in their suit and the
   suits at 8+ total points when `we.compete is act`; add a keep-alive
   "balances: the cheapest four-card suit" at −30 for act hands no
   descriptive call fits. The 1NT and the jumps stay as agreed (3.8).
2. **The raise in competition by the side with the fit**
   (`total-tricks.bid`, advances.bid's raises, after-interference.bid's
   raises). The Law's calls become the descriptions: `shows
   lott_trumps(x) = 8 / 9 / >= 10` stay as what partner reads, the
   `hcp + partner.hcp.min <= game_points − 1` cap moves onto `power is
   not ours`, and the act/stop question goes to `we.compete`. New
   keep-alive calls carry the hands the Law's count misses: eight trumps
   and shortness in theirs (South' in §7.1). This is also the family the
   `compete_fit` band centres on (§9).
3. **Free bids and advances over their raise** (advances.bid's "Not
   enough to advance" pass at −10, the raise floors 7-11 and 8-11 total
   points; responder's free bids in after-interference.bid). Move: the
   floors stay for the call's meaning, and the keep-alive band gets the
   act hands below them (a six-card suit at the two level with 5+ and
   power even).
4. **Two-level overcalls in the competitive seats** (overcalls.bid
   two-level 12-17 total points): only over their raise (`1x P 2x ?`)
   and in the reopening seat, never the direct overcall of an opening.
   BIDDING-MODEL 3.15 measured a lower card floor everywhere and it lost
   (`overcalls.two_level_min=11`: −360, both halves). The floor moves
   only where the trick model says act.
5. **The opening side's re-raise** (rebids.bid's "Minimum: no game"
   pass at −5, opener's free three-level rebid V2 "seven cards or 17+"):
   the competitive three-level raise collides with the game try (§7.1).
   The fix is a card question, not a floor: maximal doubles where the
   card plays them. Otherwise this family stays as it is, and the reading
   of §4 keeps it sound.
6. **The defenders' second action** (the overcaller's long suit V1, the
   takeout doubler after they raise): the V1 conditions (seven cards; six
   at the two level, not vulnerable or short in theirs) become `we.compete
   is act` plus the six-card `shows`.
7. **Penalty doubles' strength constants** (`balance_known`,
   `pen_known`, `pen_known_alone`, `sac_balance_known`;
   DOUBLING-CONSTANTS.md): onto `we.compete is double`, one constant per
   PR, each measured on the doubling errors.
8. **Over our game: the forcing pass** (§5, new module) and the
   passed-round sacrifice rules that follow it.

## 9. Bands and decision points

`we.compete` is the static call at the competitive decision points, and
it changes what decision-points.md's first family is:

- **The `compete` family's centre is `tuning.compete.margin`**, the act
  versus stop margin of §2.2, in place of `lott_shift`
  (decision-points §1.5). The rules that act join with `decide
  compete`. The sweep over the margin's band gives the candidates {stop
  call, act call}, and the decider simulates as decision-points §2
  describes.
- **The Law's hedge** (`- unfavourable`, `hedge_weight`, the 3x hedge
  rule at total-tricks.bid:109) is replaced by the model's vulnerability
  and scoring, before any band. That deletion is the complexity gain
  decision-points §1.5 expected from the band. It comes earlier and
  cheaper here.
- **`defer`** is the band idea at zero cost: "the answer differs across
  what I do not know". The decider could later replace the edge test by
  a simulation over partner's hands.
- **The stop ceiling and the band:** a call removed by the ceiling at
  the centre may come back inside the band. The ceiling is evaluated at
  each swept margin, like any other part of `choose_from`.

## 10. Identity and measurement

**Identity (engine PRs):** with no `compete when` declaration in the
pack, every call, reading, trace and JSON field is as today (new fields
null). Checked per WORKFLOW 5a: `bid test`, the 342 scenarios, both
100k sets, the BEN positions through `call --batch`, all identical.

**Shadow mode.** `tuning.compete.enforce` (default false while families
are measured): the engine evaluates `we.compete` in scope and reports it
in the trace and the JSON, but neither forces, caps nor reads by it. A
pack branch with the whole scope declared and `enforce = false` must be
identical too. The same runs then count, for free, every position where
the answer disagrees with today's call (act where we passed, stop where
we bid), by family: the work queue for §8, before any rule changes.
Each family PR switches enforcement on for its own scope
(`compete when ... enforce`).

**The yardsticks**, per family PR (the families of §8 one at a time,
"Judging a change" in CLAUDE.md):

- **Verdict: the acting side's p-weighted contract errors** on both
  100k random sets (the MP-scored Random_Pavlicek_21GF and the IMP set),
  `probes/tools/errors_diff.py BASE VARIANT`, halves agreeing. A doubling
  family (§8 item 7, the forcing pass's doubles) is judged by `--judge
  doubling`, with the contract half beside it.
- **The par classes** (`compare`'s "how each table met par",
  `parclass.rs`), the acting side:
  - "did not compete or bid on (the side with par)" (`DidNotCompete`,
    JUDGMENT-LAYER's "outbid, did not compete") and "did not compete or
    sacrifice" (`NoSacrifice`): should fall;
  - "right contract, a doubling error" with the penalty-double chances
    not taken ("let them play"): should fall for the double families;
  - "overbid (the side with par)" and "overbid or sacrificed too much"
    ("overcompeted"): the guard, must not rise beyond the gain;
  - the penalty-double block: doubles of contracts that made, and
    bail-outs (bidding on over a failing overbid instead of doubling),
    for §5.
- **BEN:** `match.py --run NEW --paired OLD` (prints NEW − OLD since
  2026-12-10), split by `match_families.py` to the competitive tiers,
  not worse.
- **The forcing-pass engine change** (§5.3) is identical with no
  forcing-pass rule (checked like the rest). With the rules, it is
  measured on the 100k sets restricted to the auctions where
  `pass_forcing` held, the doubling and contract halves both reported,
  since a forcing pass changes who doubles as much as who bids.

**Calibration (version 1 of §2.2):** a study, not a PR. P(make) and
P(set) by T, power margin and level on the 100k DD tables at the B2
decision points, even half fitted, odd half checked; `cpu-gate -c 6`.

## 11. Estimates (Claude hours)

| step | where | hours |
|---|---|---|
| E1. The term: inputs, the v0 trick model, scores by vulnerability and scoring, p from the doubling model, answers per strain, the grid resolution to a hand condition | rbb engine | 5 |
| E2. `compete when` declarations, `they.over_our_game`, shadow mode (`tuning.compete.enforce`), `bid check`, language version (shared with `band`/`decide` if they ship together) | rbb engine, bidspec | 2 |
| E3. `choose_from`: act and double forces, the stop ceiling, never-misdescribe fallback, the reader check | rbb engine | 3 |
| E4. Reading the pass (§4): the denial, its `Review` line, the store's disjunction or the sound shortcut, `knowledge_soundness` cases | rbb engine | 5 |
| E5. Forcing pass: `pass_forcing`, `must_bid` in a game force over their bid, a pass that `sets forcing`, `defer` by the edge test | rbb engine | 4 |
| E6. Tools: `call --json` `compete`, `bid rules`, `explain-auction`, `compare` counts; CONTRACT.md, LANGUAGE.md, `bid terms --doc` | rbb | 3 |
| E7. Identity runs and unit tests (grid morphs across the answer's edges) | rbb | 2 |
| **Engine total** | | **24** |
| P1. `competitive/compete.bid`: the scope declarations, the tuning keys at identity values | pack | 1 |
| P2. Family 1, balancing (§8.1), with its keep-alive call, `.test` cases, measurement | pack | 3 |
| P3. Family 2, the Law's calls as descriptions plus the shortness compete (§8.2); the hedge deletion as its own PR | pack | 4 |
| P4. Families 3, 4 and 6 (advances, competitive two-level overcalls, second actions) | pack | 6 |
| P5. Family 7, penalty constants onto `double`, one per PR | pack | 4 |
| P6. Family 8, the forcing pass module and the passed-round rules; pass-and-pull once ruled | pack | 4 |
| **Pack total** | | **22** |
| C1. Calibration study for version 1 (§10) | rbb probes | 4 |
| M. Measurement and notes per family PR (both 100k sets, BEN paired) | | 1 each, about 8 |

About 58 Claude hours over 15-20 PRs, plus CPU. By the 12-09 note on
actuals, that is probably an overestimate.

## 12. Decisions (Rick 2026-12-10)

Rick accepted all seven recommendations on 2026-12-10. They were open
questions in the first draft of this note.

1. **The trick model.** Build version 0 now, which splits the Law's
   total by power at 3 HCP a trick, so the machinery and the readings
   go in. Adopt no family until version 1 (P(make) / P(set) by T, power
   margin and level) is fitted on the 100k DD tables (§2.2, §10).
2. **`pass_forcing` item 2 stays.** Power ours, with their bid over our
   part score at the three level or higher, makes a pass forcing. It is
   measured separately from items 1 and 3 (§5.1, §10).
3. **The ceiling on sequence rules.** `stop` caps only the judgment and
   keep-alive bands. A sequence rule joins the ceiling only through
   `decide compete`, opted in family by family, each in its own
   measured PR (§3.3).
4. **Pass and pull is a slam try.** After my forcing pass and partner's
   double, my pull to 5x is a slam try. Bidding on directly means no
   defence and no slam interest. In the first version the forcing
   passer pulls only with the slam try, and otherwise sits (§5.4).
5. **`leave_to_partner`** is fitted along with the band
   (decision-points §3). Its default is 0 until then (§2.2, §6).
6. **Their unread calls.** An opponent's natural suit bid at the three
   level or higher that no rule reads is read as five or more cards in
   that suit. This is a generic reading, for the opponents only, in a
   small separate PR. Preempts keep their own reading (§2.1, §7.2).
7. **Order.** First the engine at identity (no scope declared). Then the
   whole scope in shadow mode, whose disagreement counts rank the
   families. Then balancing (family 1) is the first enforced scope
   (§10).

**Schedule.** The build starts after the 1NT invite × accept grid and
the item 4 adoption. Engine PRs go to Rick for merge.

## 13. `we.game`: the game decision (proposal, 2026-12-11)

Status: **proposal, for Rick's review.** Sections 0-12 are the agreed
`we.compete` design, and this section does not change them. Where
sharing the machinery would change a step of §11, §13.7 says what
changes. Rick asked for it after Brill 2026-12-10 board 4, which he
wants decided by `we.game` in the end: "ultimately use we.game to
decide to bid on".

### 13.1 The board that asks for it

Brill daily 2026-12-10, IMPs, board 4. Dealer West, all vulnerable.
`N:QJT54.Q63.JT3.AT K982..AK84.J7632 A63.AKJ9852.Q5.K 7.T74.9762.Q9854`.
The auction was `P P 1♣ X(S) P 3♠(N) P P(S) P`. South held
A63.AKJ9852.Q5.K, 20 support points in spades, and stopped in 3♠. North-South
make 11 tricks in spades, hearts or notrump, and 28 of 30 tables bid
game.

- **Why South passed (pack `bottom-review`).** North's 3♠ was read as
  the Law's compete (total-tricks.bid:116: 5-6 HCP, six spades, `sets
  ask=signoff`). Under `when asked signoff, !partner.opened`
  (rebids.bid:911), the game rules wanted `suit_points>=19`
  (rebids.bid:936-937), the read pass `suit_points<=15` (:916), and
  there was no try below 3♠. So 16-18 points fell into a gap that only
  the unread fallback passes (:919, −6) covered.
- **The interim fix is pack #199.** It is open, on `brill-b4-hole`. The
  4M rules there read `strength(hcp+length_points, hcp) >= game` and
  `strength(tp(M), hcp) >= game` (`rbb bid rules -a "P P 1C X P 3S P"
  -d W` on that branch: rebids.bid:942-943, read as 20+). That is a band
  measured against partner's *likely floor* (`Ctx::band`:
  `game − p.lo`). The pass reading at :916 is unchanged, so the "not
  game" reading is still open. Section 13.2 closes it.

### 13.2 Interface and semantics

`we.game(x) is bid | try | stop` answers "is game in `x` worth bidding
from here?", where `x` is a suit or N. `we.game is bid` means "for some
`x`". The term is hand-dependent and resolves to a condition on the
bidder's hand, as `we.compete` does (§2.3). The grid is my measure (HCP,
or points with a fit) × my length in `x`.

- **The quantity:** P(game in `x` makes), integrated over partner's
  whole range (§13.4), compared with the **break-even** for the scoring
  and our vulnerability (§13.4, table).
  - `bid`: P ≥ break-even, and it still is at the bottom of partner's
    range.
  - `stop`: P < break-even, and it still is at the top of partner's
    range.
  - `try`: the answer differs between the bottom and the top of
    partner's range, so his cards decide it. This is the same edge test
    as `defer` (§5.2).
- **The cheapest try.** `try` makes partner the judge. The engine picks
  the cheapest call among the candidates at the position whose rule
  invites game: a rule that sets `ask=` with an invitation kind
  (`nt_invite`, `help_try`, `short_try`, a re-raise that reads
  `strength=invite`). The rule must be the one partner reads the call
  by (the reader check, §3.2). It must also leave a part score below
  game: a try at or above the safe level of a contested auction is not
  a try.
- **No room for a try.** If no try call exists, `try` collapses to
  `bid` or `stop` by the integrated P against the break-even, which is
  the whole-range expected value with no second look. Board 4 is this
  case: after 3♠ there is no try below 4♠ (3NT would be to play).
- **The answers act as `we.compete`'s do (§3).** With `bid`, every pass
  is removed (a self-imposed force, as in §3.2), the game calls the
  rules offer pick the strain, and if none admits the hand I pass
  (never misdescribe). With `stop`, game calls in the judgment and
  keep-alive bands are removed, unless I am forced; sequence rules join
  only by `decide game` (as decision 3 of §12 for `compete`). With
  `try`, the pass is removed and the try call wins over bids at game.
- **Scope:** `game when <context>` declarations in the pack, as
  `compete when` (§3.1). There is none at first, so it starts at
  identity.

**How a `stop` pass reads.** As in §4.1, the pass keeps today's reading
and adds:

```
not ( (bid ∧ any(admits(c) for c in game calls))
    ∨ (try ∧ any(admits(c) for c in try calls)) )
```

On board 4 this is the "not game" reading #199 left open. South's pass
of 3♠ is read as "game was below the break-even for my hand opposite
your range", the complement of the bid cells. That is a continuous
bound, with no 16-19 gap between a `suit_points<=15` pass and a 19+
game, so nothing falls to the unread fallback. A sound shortcut exists
as in §4.4.

### 13.3 Board 4 under `we.game`

These are version 0 numbers (§13.4: 3 points a trick, σ 1.25, 10 tricks
at 25 combined total points in a major fit). North is read as #199
reads him: 5-6 HCP and six spades (declarer points 7-8).

- **Hearts:** South's 17 + 3 length = 20, and North's likely 5.5 makes
  25.5. That gives 10.2 tricks, so P(4♥) ≈ 0.70.
- **Spades:** 20 support points + 7.5 makes 27.5. That gives 10.8
  tricks, so P(4♠) ≈ 0.86.
- Both are above the IMP-vulnerable break-even of 37.5%, there is no
  try left, and the answer is **bid**. The rules pick the strain as
  today: 4♥ (#199's test).

**Where range and floor differ.** Take #199's own gap hand, 18 suit
points. Against the likely floor the band gives 18 + 5 = 23 < 24, so it
stops. Integrated over the range: 23.5 points, 9.5 tricks, P ≈ 0.50.
That is above 37.5% vulnerable and above 45% not vulnerable, so **bid**
at IMPs. At matchpoints (50%) it is the edge. The floor is the wrong
yardstick whenever partner's range is wide: a passed hand, a 6-10
response, a takeout double's advance.

Once the advances PR stacked on #199 reads North's 3♠ as what a passed
hand's jump shows (North had 10 HCP), every count above rises and
nothing changes in the answer.

### 13.4 Machinery shared with `we.compete`

There is one model module, used by both primitives:

1. **The partner-range model.** Partner's hand is a distribution, not a
   point. The engine's fixed hand sample (`sample.rs`, the 20,000 hands
   behind descriptiveness) is filtered by partner's knowledge at the
   position and cached with `cands_at`. It gives the joint distribution
   of his measure and his lengths. `we.game` integrates over it, and
   its edges (the 10th and 90th percentiles) are the edge test for
   `try` and `defer`. `we.compete` §2 uses partner's likely midpoint
   and edges. With the module shared, it reads the same distribution
   (§13.7, and question 1).
2. **The trick model.** It gives the mean tricks for our side in a
   strain, with a normal spread σ:
   - *contested*, the Law's split of §2.2 (T/2 + (H − 20)/3);
   - *uncontested*, by combined points: 10 tricks at 25 total points in
     a major fit, 9 at 25 HCP in notrump, 11 at 28 in a minor fit, 3
     points a trick;
   - *version 1* (decision 1 of §12) fits one model for both, P(tricks
     ≥ k) by combined points, fit, T and level, on the 100k DD tables
     at the decision points, with halves;
   - *later*, the simulation (decision-points §2.3) or the as-played
     ruler, if bridge-solver's steps 0-1 pan out. These would replace DD
     with tricks at real play. The interface does not change: a
     distribution of tricks for a strain from a position.

   The trick model is scoring-free. Today's `valuation.game_points.*`
   (25 / 25 / 24) mixes the break-even into the count: 24 at
   IMP-vulnerable is "bid a point lighter because the break-even is
   lower". Under `we.game` the count stays at the DD 50% point and the
   break-even moves instead. The rules' `strength` bands keep reading
   `game_points` until their family adopts `we.game`.
3. **The break-even table and the expected-score code.** The scores
   come from the scoring table (the code of §2.2). The break-evens fall
   out of it and are printed for the trace and `bid rules`:

| scoring, our vulnerability | game against a part score making one over | break-even P(game) |
|---|---|---|
| IMPs, vulnerable | +10 IMPs when it makes (620 against 170), −6 when it fails (−100 against +140) | 37.5% |
| IMPs, not vulnerable | +6 against −5 (420 against 170; −50 against +140) | 45% |
| Matchpoints | frequency: game is right when it makes more often than not | 50% |

   The minor games (5m) and 3NT come out within a point or two of the
   same figures (vulnerable 600 against 150, −100 against 130: 37.5%).
   Slam break-evens are the same table one level up, for a later
   `we.slam`. The table is derived, not tuned. The only tuning is σ
   and the trick model's fit.
4. **The grid resolution and the pass denial** (§2.3, §4.1): written
   once, generic over the primitive.

### 13.5 Where it replaces cuts

Counts come from the rule text on pack `bottom-review` 3fd10b6:
conditions that read `strength … game|invite`, `game_points` or
`invite_points`, comment lines excluded. There are **252 such
conditions in 28 files**. The positions below are from `rbb bid rules`.

| family | sites | today | what `we.game` replaces |
|---|---|---|---|
| **Signoff then game** (#199) | rebids.bid: the two 4M rules and two passes under `asked signoff, !partner.opened` (:936-937, :916, :919) and opener's block under `asked signoff, partner.opened` (:945), of the file's 12 sites; responder-rebids.bid:1718 (`asked signoff` in competition); 6 `asked signoff` contexts in the pack in all | `suit_points>=19` (#199: a band against the likely floor); the pass reads `<=15` | the band becomes `we.game is bid`, a one-line rewrite; the pass reads by §13.2 |
| **1NT invite and accept** (ruling d) | one-nt.bid 29, stayman.bid 33, jacoby-transfers.bid 15, minor-transfers 6, smolen 4, nt-splinter 3, puppet, range and minor-suit Stayman 1 each; the six ruling-d params `invite_answer.{mp, imps_nonvul, imps_vul}` and `invite_floor.{…}` (one-nt.bid:36-41), the three `good_hand.*` cuts, and the switch `one_nt.responder_values` | per-scoring switches: the answer (maximum / maximum / **top** at IMP-vulnerable), the floor (band / good eight / good eight), and good_hand 33 / 33 / −8 | the switches become one break-even lookup. At `1N P 2N P` (one-nt.bid:416-417) accept is `we.game(N) is bid` |
| **Game tries after a raise** | game-tries.bid 5 (help-suit, short-suit and two-way tries, card fields off by default); opener's re-raise at `1S P 2S P` (rebids.bid:560 3♠, :564 4♠, :556 pass) | the re-raise and 4M by total points | `try` picks the re-raise or the card's try; `bid` / `stop` the rest |
| **2NT invites and their accept** | responder-rebids.bid 33 (`1D P 1S P 1N P`: 2NT :97, 3NT :99, pass :91), new-minor-forcing.bid 6, two-nt-responses.bid 11, two-nt-minors 2; opener's accept at `1D P 1S P 1N P 2N P` (one-nt.bid:416-417 again: the same notrump-base rules) | the strength bands | as the 1NT accept |
| **Competitive game, shared with `we.compete`** | total-tricks.bid 7, after-interference.bid 8, advances.bid 5, two-suited-overcalls.bid 9, vs-preempts.bid 3, takeout-double.bid 2, balancing.bid 2, their-1nt-overcall 1, nt-interference.bid 12, lebensohl.bid 20 | game by bands or the Law's 4-level count | where we have the balance and a game is on, `we.game` decides game against a part score, and `we.compete` decides against their contract. Section 13.6 says which one asks |

The rest (rebids.bid outside the signoff context, responses.bid,
fit.bid, reverse-flannery) are invitations inside sequences. They join
by `decide game` one by one, as decision 3 of §12 for the ceiling.

**The audit of ruling d's IMP-vulnerable pick belongs here.** At
IMP-vulnerable the accept of a 1NT invitation is set to "top" (accept
only with 17), while the break-even there is the lowest of the three
(37.5%). A lower break-even should accept *more* hands, not fewer. The
pick came from the invite × accept grid by scoring, so it may be noise
in that grid, or a wrong break-even in how the grid was scored. It is
an open audit. `we.game` in shadow mode answers it directly: on every
`1N P 2N P` position, the integrated P against 37.5%, by opener's
point count, beside the grid's choice. *Recommendation: re-score the
grid's IMP-vulnerable cell against the table above before the next
pack release, whatever happens to `we.game`.*

### 13.6 Who asks: `we.game` and `we.compete` together

- **No contract of theirs to beat** (uncontested, or they have passed
  and the last bid is ours): `we.game` alone.
- **They are bidding, and we are below game:** `we.compete` first. If
  its answer is `act` and the act level is at or past game in `x`,
  `we.game(x)` decides whether we bid the game (`bid`), make the
  cheapest try (`try`), or act only to the safe part-score level.
- **Over our game** (§5): `we.compete` with `defer`. `we.game` is not
  asked.

The two share the trick model and the partner range, so their answers
cannot contradict each other on the same numbers. Where both are in
scope, the trace prints both.

### 13.7 Order, schedule and estimates

**Order:** as `we.compete` (decision 7 of §12).
1. The engine at identity (no `game when` declared).
2. Shadow mode (`tuning.game.enforce = false`): every position in the
   families of §13.5 where `we.game`'s answer differs from today's call,
   by family. This is the work queue and the ruling-d audit.
3. One family at a time under the adoption rule (WORKFLOW 5):
   signoff-then-game first (#199 becomes the one-line rewrite), then the
   1NT accept, then the rest.

The yardsticks are the uncontested ones in CLAUDE.md "Judging a
change": contract errors and distance from par on both 100k sets with
halves; the par classes "short of game" and "overbid (the side with
par)" as the pair; the BEN check, paired. Nothing is adopted before
version 1 of the trick model (decision 1 of §12, which covers both).

**Schedule:** one combined build of the shared machinery. Another agent
is building `we.compete` E1-E7 now. What changes there if the
machinery is shared:

| step | change | extra hours |
|---|---|---|
| E1 | split into **E1a**, the model module (partner-range distribution from the filtered sample, trick model by strain and level, contested and uncontested forms, scores and break-evens), and **E1b**, `we.compete`'s answers on top. `we.compete`'s inputs read the distribution's midpoint and edges, so §2's numbers are unchanged (question 1 asks whether to integrate instead) | +2 |
| E2 | the declaration grammar generalises to `compete when` / `game when` (one parser, a kind); shadow mode per kind | +0.5 |
| E4 | the grid resolution and the pass denial become generic over the primitive (§13.4 item 4) | +1 |
| E6 | `call --json` / `bid rules` print a `game` block beside `compete` | +0.5 |
| E3, E5, E7 | unchanged (E7's identity run covers both kinds at once) | 0 |

If E1 has already merged without the split, a refactor PR (identity)
moves the model into its own module first, for about the same 2 hours.

**`we.game` itself, after the shared build:**

| step | where | hours |
|---|---|---|
| G1. The term, the answers per strain, the try selection and the no-room collapse | rbb engine | 3 |
| G2. The `stop` pass reading and the `bid` force, reusing E3/E4 | rbb engine | 1.5 |
| G3. Tools, CONTRACT.md and LANGUAGE.md text, `bid terms --doc` | rbb | 1 |
| G4. Identity and shadow runs; the ruling-d audit read from shadow | rbb | 1.5 |
| **Engine** (plus 4 for the shared changes above) | | **7 + 4** |
| P-G1. Signoff then game (#199 → `we.game is bid`, the pass reading) | pack | 1.5 |
| P-G2. The 1NT accept and invite (ruling d's switches retire) | pack | 3 |
| P-G3. Game tries, 2NT invites, the competitive game hand-off | pack | 4 |
| Calibration: the uncontested positions added to version 1's fit | rbb probes | 2 |
| Measurement per family PR | | 1 each, about 4 |
| **Total** | | **about 25** |

Engine PRs go to Rick for merge, as for `we.compete`. The build starts
after `we.compete`'s E1-E7 (with the split above), and so after the 1NT
invite × accept grid and the item 4 adoption, as §12 schedules.

### 13.8 Questions for Rick

1. **Partner's range as a distribution.** `we.game` integrates over
   the hands consistent with partner's calls (the filtered sample,
   uniform over them). Should `we.compete` read the same distribution
   (the E1a change), or keep its likely midpoint and edges as approved?
   *Recommended: share the distribution, keep §2's midpoint and edge
   formulas as its summaries for now, and switch `we.compete` to the
   integral only with version 1.*
2. **`try` by the edge test.** Is "the answer differs between the
   bottom and the top of partner's range, and a try call fits" the
   right test, with the no-room case collapsing to the whole-range
   expected value? *Recommended: yes.*
3. **The matchpoint basis.** Is 50% by frequency (game against the
   field's part score) right for now, with no field model?
   *Recommended: yes, revisited if the Brill MP dailies say otherwise.*
4. **`game_points` and the break-even.** Under `we.game` the trick
   count stays at the DD 50% point and the break-even moves, while the
   bands keep 24 at IMP-vulnerable until their family adopts.
   *Recommended: yes, and retire `game_points.imps_vul` once every
   family that reads it has moved.*
5. **The ruling-d audit.** Re-score the IMP-vulnerable "accept only
   with 17" cell against 37.5% now, independent of `we.game`?
   *Recommended: yes.*

### 13.9 Rick's rulings (2026-12-11)

Rick accepted all five recommendations of §13.8:

1. The partner-range distribution is shared. §2's midpoint and edge formulas stay as its summaries, and `we.compete` moves to the integral only with version 1.
2. `try` is chosen by the edge test.
3. The matchpoint basis is 50% by frequency, with no field model, to be revisited if the Brill MP dailies say otherwise.
4. Under `we.game` the trick count stays at the DD 50% point and the break-even moves. The bands keep 24 at IMP-vulnerable until their family adopts, and `game_points.imps_vul` retires once every family that reads it has moved.
5. The IMP-vulnerable "accept only with 17" cell is re-scored now, independently of `we.game`. That audit is done and the rerun on a million deals is under way.

## Sources

- Rick, 2026-12-10: the seven decisions of §12 and the schedule.
- Rick, 2026-12-11: `we.game` requested for Brill 2026-12-10 board 4
  ("ultimately use we.game to decide to bid on"); pack #199
  (`brill-b4-hole`) as the interim fix; §13 counts from pack
  `bottom-review` 3fd10b6; positions from `rbb bid rules` (rbb 0.22.0).
- Rick, 2026-12-10: the `we.compete` model (three answers, inputs,
  act as a self-imposed force, stop as a ceiling, the pass's reading,
  floors to move) and the two additions (forcing pass; each seat's own
  view).
- #127, `power is ours | theirs | even` (`Ctx::power_cond`,
  `valuation.power_majority` 21).
- docs/JUDGMENT-LAYER.md §2(b) (the Law's missing halves, "replacing the
  defending-side pass"), §4 (priority bands, negative inference,
  reading a fallback); BIDDING-MODEL.md 3.6 (least lie), 3.8 (balancing,
  borrowing a king), 3.11 (forces from structure), 3.15 (competitive
  rebalance, measured floors, p); CONTRACT.md "How a call is chosen".
- Engine: `Position::must_bid`, `below_game`, `SideState::opponent_acted`
  (position.rs); `choose_from`, `advance_from` and the negative-inference
  loop (engine.rs); `power_cond`, `hand_dependent`, `publicly_impossible`
  (eval.rs).
- Pack (`bottom-review`): total-tricks.bid, penalty-doubles.bid (the
  sacrifice rules at :404-413 and the named constants),
  balancing.bid, advances.bid, after-interference.bid, rebids.bid:1364 /
  :1370, game-force.bid; docs/DOUBLING-CONSTANTS.md.
- The Law of Total Tricks (Vernes; Cohen, *To Bid or Not to Bid*); the
  forcing pass and "pass then pull is stronger" are standard expert
  practice, not yet cited to a text.
- Example deals: hands made for this note. DD by `rbb dd`; today's calls
  by `rbb call` and `rbb bid rules` (rbb 0.22.0, `--rules-at
  origin/bottom-review`).
