# `we.compete`: act, stop, double (design)

Status: **design accepted, not built** (2026-12-10). Rick asked for it
on 2026-12-10, with the model below agreed beforehand, and accepted the
seven recommendations the same day (§12, "Rick 2026-12-10"). The build
starts after the 1NT invite × accept grid and the item 4 adoption;
engine PRs go to Rick for merge. This is design only:
no engine or rule code. It sits beside docs/phase-b/decision-points.md
(bands), which it feeds: `we.compete` is the static answer at the
competitive decision points, and the `compete` band (§9) is where a
simulation may overrule it near its edges.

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

## Sources

- Rick, 2026-12-10: the seven decisions of §12 and the schedule.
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
