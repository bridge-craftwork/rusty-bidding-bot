# Decision points and bands (design)

Status: **proposal, not built** (2026-12-06). ROADMAP 5.6 Phase B step 3:
"a rule marks a decision point", designed around Rick's **Bands** ruling
(ROADMAP 5.7a, 2026-12-06, commit 93289ec). Nothing here changes bidding
until a family's band passes the adoption rule (WORKFLOW 5).

It builds on two branches that are not on main yet:
- the tuning layer (rbb PR #108, `tuning-engine`, rule language 3):
  `param x = tuning.…` is how a band's numbers reach the rules;
- the game-threshold engine (`game-threshold-engine`): the engine
  values `valuation.game_points.*` / `invite_points.*` and the terms
  `game_points` / `invite_points`, which the strength bands read. They
  are the first family's centre.

## 0. Summary

- **A family is a named decision with one centre.** A module declares
  `band <family> = <param>`: the centre is a numeric param (a tuning
  value, an engine tuning value, or a card field). The sibling rules
  that make the decision carry `decide <family>`, one rule at a time or
  on a whole `when` block.
- **The width is tuning, default 0.** `tuning.band.<family>.below` /
  `.above` (and `.min_margin`, `.k`, `.deals`) in the pack's
  `tuning/common.toml`, overridden per profile. Width 0 is "no band".
- **Inside the band is found by sweeping the centre.** The engine
  ranks the hand with the centre at every value in
  `[c − below, c + above]`. If the winner is the same at every value,
  the hand is outside the band and the static rule decides (exactly
  today's call). If it differs, the hand is inside, and the
  **candidates are the distinct winners of the sweep**: calls the rules
  offer, each one some centre in the band admits for this hand.
- **The engine calls a `Decider` trait** with the position, the
  knowledge, the candidates and a seed. The simulation lives in a new
  crate (`rbb-sim`: dealer3's crates, bridge-solver, the referee); the
  engine crate has none. The CLI and the seat service attach it; WASM
  does not, in the first version.
- **Partner reads a call at a live band by the band**: the union of
  today's reading at each centre value in it. Ranking
  (priority, descriptiveness, `prefer`) is computed at the centre, so it
  stays hand-independent and the reader finds the same rule.
- **Seeded by position, budgeted in deals,** so the same hand and
  auction give the same call on every machine. A wall-clock deadline
  exists only for the seat service, and firing it is reported.
- **Identity:** width 0, or no decider attached, gives today's calls,
  readings and traces byte for byte (§2.8).
- **First families:** competing with a known fit (`compete_fit`, the
  LoTT rules), then the accept of a 1NT invitation (`game_accept`).
- **The competitive decision points have a static answer of their own:**
  `we.compete(x) is act | stop | double` (and `defer`, the forcing
  pass), designed in [we-compete.md](we-compete.md) (Rick, 2026-12-10).
  Once it lands, `compete_fit` is centred on its act margin instead of
  `lott_shift` (§1.5, we-compete.md §9).

**The decision points designed so far:**

| family | decision | static answer | centre | design |
|---|---|---|---|---|
| `compete_fit` → `compete` | compete, stop or double in a part-score battle | the Law today; `we.compete` | `lott_shift`; then `tuning.compete.margin` | §1.5; we-compete.md §2, §9 |
| (none yet) | over our game, or in a force: double, bid on, or a forcing pass | `we.compete` with `defer` | (the edge test, no band) | we-compete.md §5 |
| `game_accept` | accept a 1NT invitation | `strength>=game` | `valuation.game_points` | §1.6 |
| (later) | responder's invitation over 1NT, the raises | the game ladder | `valuation.game_points` / `invite_points` | §1.6, §5 stage 4 |

## 1. Syntax

### 1.1 Declaring a family

In a module header, beside `param`:

```
band <family> = <param-or-tuning-path>
```

- `<family>` is a name unique in the rule set (load error on a second
  declaration). It is the key for the width, the calibration and the
  outputs.
- The right side names the centre:
  - a module `param` of a number (`band compete_fit = lott_shift`);
  - or an engine tuning value the engine reads itself (`band
    game_accept = tuning.valuation.game_points`), from the tuning
    layer's `ENGINE_TUNING` list. The engine knows which terms read it
    (§1.4).
  - A card field is allowed by the grammar (`param x = notrump...`) but
    refused by the load check in the first version: a band on an
    agreement would widen what the card promises a human partner (open
    question 2).
- The family's numbers are tuning keys that `bid check` requires in
  `tuning/common.toml` once a `band` line exists:

```toml
[band]
"compete_fit.below"      = { value = 0, min = 0, max = 3, kind = "judgment", desc = "Centre values below the Law the decision point may try (lott_shift)" }
"compete_fit.above"      = { value = 0, min = 0, max = 3, kind = "judgment", desc = "Centre values above the Law the decision point may try" }
"compete_fit.min_margin" = { value = 200, min = 0, max = 1000, kind = "judgment", desc = "Centi-IMPs a decision the simulation must beat the static call by" }
"compete_fit.deals"      = { value = 20, min = 10, max = 200, kind = "judgment", desc = "Deals per batch; a second batch when the result is within k SE of min_margin" }
"compete_fit.k"          = { value = 100, min = 0, max = 300, kind = "judgment", desc = "Hundredths of a paired standard error: the confidence the switch needs" }
```

  `below` and `above` are in the centre's own units (whole points for
  `game_points`, trumps for `lott_shift`). A band need not be
  symmetric: the game study found the gain only below 25 (g24, review
  2026-12-06-game-thresholds-ab), the offline check only where the Law
  passes (review 2026-12-06-sim-offline-check). `width = n` is not a
  key: two numbers say it.

### 1.2 Joining a decision

```
decide <family>
```

- On a rule, as a clause like `priority`; or after a `when` block's
  condition, for every rule in the block
  (`when asked nt_invite decide game_accept`).
- Only rules marked `decide` see the swept centre. Every other rule at
  the position is ranked at the centre, so sweeping `game_points` for
  the accept does not move a Texas transfer's game bound.
- A pass need not be marked: when the static winner is a pass from
  another module (after-interference's silence pass), it is a
  candidate because it wins at some centre (§2.1).
- Load checks (`bid check`, refusing): `decide` names an undeclared
  family; a rule marked `decide` that does not read the centre (directly,
  through a `define`, or through an engine term in §1.4); two `decide`
  clauses on one rule. Warning: a rule reads a family's centre at a
  position where a sibling is marked but it is not ("reads the centre of
  compete_fit but is not in the decision").

### 1.3 Which term is the centre

Only the comparisons whose value depends on the centre param move;
everything else in the condition stays fixed. The engine knows the
dependence by data flow: the expression mentions the param, a `define`
that mentions it, or an engine term that reads the engine value. In
`shows lott_trumps(x) = 9` with `lott_trumps` defined over `lott_shift`,
the count moves; `partner.x>=3`, `hcp>=5` and
`hcp+partner.hcp.min<=24` do not. A condition with two thresholds that
should move independently is two families, and a rule may join only one
(first version). That is the point of "one centre": a family is one
judgment, and the rule's other conditions stay rulings.

### 1.4 Engine terms that read an engine centre

| Engine value | Terms that move with it |
|---|---|
| `valuation.game_points.*` | `strength=` / `suit_strength=` band edges between invite and game (`eval::band`, `GAME` there), `game_points` |
| `valuation.invite_points.*` | the signoff / invite edge, `invite_points` |

The table is a const beside `ENGINE_TUNING`; `bid terms` prints it.

### 1.5 Case 1: competing with a known fit (`compete_fit`)

Today (rules number 37, `rbb bid rules -a "1H P 2H 2S P P" -d N`, South
to call): `total-tricks.bid:97` 3x "Competes: to play" shows
`lott_trumps(x) = 9` at priority −4, `:117` 4x at `>= 10`, `:89` 2x at
8, the hedge rule `:109` (3x on 8 at unfavourable matchpoints), and below
them the silence pass `after-interference.bid:925` at −20.

The Phase A identity step adds the centre; the band step marks the
block:

```
module total-tricks "The Law of Total Tricks"
  kind   judgement
  param  lott_shift = tuning.competitive.lott_shift   # 0: the Law itself
  band   compete_fit = lott_shift

define lott_trumps(x) = we.fit(x).min + (!defending_named(x), doubler_four(x)) - unfavourable + lott_shift

when they.bid, they.still_bidding, !game_reached  decide compete_fit
  2x  "Competes: to play"   shows lott_trumps(x) = 8   ...  priority -4
  3x  "Competes: to play"   shows lott_trumps(x) = 9   ...  priority -4
  4x  "Competes: to play"   shows lott_trumps(x) >= 10 ...  priority -4
```

With `above = 1, below = 0` (the shape B2 found), South holding
`Q73.K82.J9654.82` after 1♥ P 2♥ 2♠ P P, eight trumps, not
unfavourable:
- centre 0: `lott_trumps(H) = 8`, 2♥ is illegal, so the pass at −20
  wins;
- centre +1: the count is 9, 3♥ wins.

The winners differ: inside the band, candidates {Pass, 3♥}, and the
decider chooses. With nine trumps, 3♥ wins at 0 and 4♥ at +1:
candidates {3♥, 4♥}. With seven trumps, the pass wins at both: outside,
no simulation.

Partner reads each call as the union of its readings at each centre
(§2.6): South's 3♥ as eight or nine trumps (today: nine), South's pass
as at most eight (today: not nine, not ten or more). The hedge rule at `:109` and the
`- unfavourable` term are what the band replaces: inside the band the
simulation scores vulnerability and scoring itself. Deleting them is
the family's complexity gain (5.6 step 4), measured separately once the
band is adopted.

**With `we.compete`** ([we-compete.md](we-compete.md), 2026-12-10) the
order changes. The hedge and the "not clearly our hand" cap move into
the static model (its vulnerability, scoring and balance of power)
before any band, the Law's calls become descriptions (`shows
lott_trumps(x) = ...` stays as what partner reads), and the family's
centre becomes the model's act-versus-stop margin
(`tuning.compete.margin`, `band compete = ...`). The sweep, the
candidates and the decider are unchanged: the centre is still one
number.

### 1.6 Case 2: accepting a 1NT invitation (`game_accept`)

Today (`rbb bid rules -a "1N P 2N P" -d N`): opener answers
`when asked nt_invite` with `one-nt.bid:368` 3NT "Accepts the
invitation" shows `strength>=game`, and `:369` Pass "Declines: not a
maximum" shows `strength<=invite` (and the 4-4 fit variants at
`:364-367`). The strength bands read `game_points` on
`game-threshold-engine`.

```
module notrump-base "..."
  band  game_accept = tuning.valuation.game_points

when asked nt_invite  decide game_accept
  4H  "Accepts, in the 4-4 heart fit"   shows H>=4, strength>=game    when partner.H>=4
  ...
  3N  "Accepts the invitation"          shows strength>=game
  P   "Declines: not a maximum"         shows strength<=invite
```

Opposite 8-9 with game at 25, opener accepts with 17. With
`below = 1, above = 0`: at centre 24 opener accepts with 16. So 16 is
inside (candidates {Pass, 3NT}), 15 and 17 are outside. Responder reads
3NT as `points>=16` and Pass as `points<=16`, instead of 17+ and 16-.
Both candidates are final contracts, which the first decider needs
(§2.3).

Responder's own choice over 1NT (Pass, 2NT, 3NT at `:191`, `:168`,
`:149`) is the bigger game family (g24's largest positions), but 2NT is
not final: it needs a rollout of opener's answer (§2.3, stage 4).

## 2. Engine semantics

### 2.1 Forming the candidate set

At the actor's turn, as today: `cands_at` (the hand-free candidate list,
cached by position) and `choose_from` (filter by the hand, rank). Then:

1. **Is a band live here?** Some candidate rule carries `decide F`, F's
   width for the actor's side is not 0, and a decider is attached.
   Otherwise stop: today's path, untouched.
2. **Sweep.** For each centre value `c'` in `[c − below, c + above]`
   (whole steps), evaluate `cands_at` and `choose_from` with an override
   `(F, c')` in the evaluation context. Rules not marked `decide F` read
   `c`. The candidate cache key gains the override. The cost is
   `below + above + 1` rankings, all hand-local: microseconds.
3. **Outside** if every `c'` gives the same winning (call, rule): return
   it, with `decision.inside = false` in the trace.
4. **Inside** otherwise. The candidates are the distinct winners
   `(call, rule)`, each with the centre values where it wins. This is
   "the rules whose `when` holds with the threshold relaxed to the
   band's edges, filtered to meanings that admit the hand": a winner
   satisfies its own `shows` and `when` at that centre, so its meaning
   (read over the band, §2.6) admits the hand.
5. **Reader check.** Drop a candidate whose rule is not the rule
   partner reads the call by (`read_as`, the first top-priority rule
   for that call here), unless it is the static winner. So the decider
   never picks a call partner would read by another rule (review
   2026-12-06-readings-competitive).
6. **Forcing** is already applied: a pass a force forbids never wins
   at any centre. That includes `we.compete`'s self-imposed force
   (`act`, `double`) and its ceiling (`stop`), which are evaluated at
   each swept centre (we-compete.md §3, §9).

The static winner (at `c`) is always a candidate and is the fallback.

### 2.2 The distance from the centre

The sweep also gives each hand its distance: the smallest `|c' − c|`
at which the winner changes, probed out to a cap. `rbb call --json
--band-probe F=3` (and `call --batch`) report it with no decider and
any width: the calibration needs it on every decision point (§3), and
it costs no simulation.

### 2.3 The decider hook

In `rbb_engine` (no simulation code, no new dependencies):

```rust
pub trait Decider: Send + Sync {
    fn decide(&self, q: &DecisionQuery) -> DecisionOutcome;
}

pub struct DecisionQuery<'a> {
    pub family: &'a str,
    pub actor: Direction,
    pub hand: &'a Hand,
    pub position: &'a Position,           // auction, dealer, vul, scoring
    pub review: &'a Review,               // every seat's ranges and `shown` (explain-auction --json)
    pub candidates: Vec<DecisionCandidate>, // call, rule, shows as read, final: bool
    pub static_choice: usize,
    pub seed: u64,
    pub budget: Budget,                   // deals per batch, max batches, min_margin, optional deadline
    pub rollout: Option<&'a dyn Rollout>, // the engine bidding the rest, for non-final candidates
}

pub enum DecisionOutcome {
    Chosen { index: usize, per_candidate: Vec<Estimate>, deals: u32, accepted: f64, ms: u32 },
    Abstain { reason: Abstain },          // thin sample, non-final candidate, deadline, error
}
```

- `Engine::with_decider(Arc<dyn Decider>)`; without it, no band is
  live (§2.1, step 1).
- **The implementation** is a new crate, `crates/sim` (`rbb-sim`):
  in-process dealer3 script generation from the `Review` (the Rust port
  of `sim_script.py`'s `shown` mode, with its relaxation by polarity),
  dealer3's crates to deal, bridge-solver for the DD tricks, and the
  referee: DD plus a spread of actual − DD by level, strain class and DD
  margin, the same quantile for every candidate (`ab_rescore.py`; review
  2026-12-06-declarer-vs-defence-dd §3), failing undoubled contracts
  p-weighted by the doubling model (TOOLS 2.2), at the board's scoring.
  The p model is a data file the crate embeds (a registered result,
  TOOLS 6.3).
- **The order of spread and p** (so `crates/sim` and
  `probes/declarer-dd/ab_rescore.py` agree): the spread first. For each
  quantile, the contract's tricks are DD plus the drawn delta; if the
  contract fails on that draw, it scores p × doubled + (1 − p) ×
  undoubled, with p from the doubling model at the **drawn** down
  count; if it makes, it scores as bid. The expectation is over the
  quantiles. p is never taken from the DD result and then spread.
  (`ab_rescore.py` today applies no p at all: it scores each draw as the
  auction left the contract, doubled or not. It needs this step before
  it can serve as the parity reference for a p-weighted referee.)
- **The spread table and its licence (open question 6).** The expert
  table comes from bridge_deals_db, which has no licence and is for
  internal measurement only. So nothing derived from it is embedded in
  `crates/sim`, committed to the repo, or shipped in the seat-service
  binary. A decider used for measurement reads it at run time from
  `.rbb-cache/` (path in the decider's config; no table, no spread:
  the decider abstains rather than fall back silently to pure DD). The
  proposed product source is a licence-clean table of our own: actual −
  DD from robot play (CardBot or BEN self-play on the 100k deals, plus
  the played tables of the Brill dailies), built by the same
  `expert_delta.py` cells. bridge_deals_db stays as the internal check
  that the two tables agree, cell by cell.
- **Final candidates first.** A candidate is final when it is a pass,
  or sets `ask=signoff`, or the decider is told the auction ends after
  it as B2 assumed (the opponents bidding on is not modelled, as in
  B2). The first decider abstains on a non-final candidate. Rollouts
  come later through `Rollout`, which bids the remaining calls with the
  same engine **without a decider** (no recursion).
- **The choice:** the best candidate against the static one, measured
  against the switch threshold, not against zero. With `diff` its mean
  IMP gain over the static call and `SE` the standard error of that
  difference **paired over the same deals**: switch when `diff −
  min_margin > k·SE`; keep the static call when `diff − min_margin <
  −k·SE`; in between, deal the second batch and decide on both batches
  by the same rule (still undecided: the static call). `k` is fitted
  with `min_margin` (§3).
- **WASM:** not in the first version. One thread at ~10 ms a strain
  gives 210-420 ms for N = 20, over the 100 ms budget, and a WASM engine
  without a decider reads and bids exactly as today, consistently for
  all four seats. Revisit with a worker pool (open question 5).
- **The seat service** attaches it, with a deadline.

### 2.4 Seeding by position

`seed = fnv1a64("rbb-sim/1|" + family + "|" + actor + "|" + hand PBN +
"|" + dealer + "|" + vul + "|" + scoring + "|" + auction PBN)`.

- A fixed, platform-independent hash over canonical text; no
  `std::hash` (randomly keyed).
- The rules number and the card are left out on purpose: two variants
  of the rules see the same deals at the same position (common random
  numbers), which makes A/B runs less noisy. Leaving the card out does
  the same for runs with different cards (a self A/B with a card field
  off and on, `--ns-set`): where they reach the same position they
  share deals, which is wanted. The `/1` is bumped when the sampler
  changes its stream.
- dealer3 gives the same deals for the same script and seed on every
  platform (`rbb deal run`'s promise).
- Solving runs on `RBB_CPUS` threads, but results are folded in deal
  order, and adaptive stopping counts deals, not time. So the answer
  does not depend on the thread count. The determinism check (§5)
  runs it at 1 and 4.

### 2.5 Time budget and fallback

- **The budget is in deals,** per family: a batch of `deals` (20),
  a second batch when `|diff − min_margin| < k·SE` (§2.3), then stop
  (sim-offline-check: N = 20 picks the 500-deal choice 92-95% of the
  time). A cap on generated deals (thin sample) makes it abstain. All
  deterministic.
- **A wall-clock deadline** is for the seat service only (100 ms
  online): when it fires, the static call is made and the trace says
  `decided_by: "rule (deadline)"`. That is the one non-deterministic
  path; the service logs it, and measurement runs never set it.
- **Every fallback is the static call**: no decider, abstain, deadline,
  margin not met, error. The static call is always inside the banded
  meaning, so partner's reading stays sound.

### 2.6 Readings, explanations and `read_as`

- **Ranking is at the centre.** Priority, descriptiveness (on the fixed
  20,000-hand sample) and `prefer` use the static `shows`. The order of
  the rules does not depend on the hand or the band, which negative
  inference needs (LANGUAGE §8).
- **What a call shows at a live band** is the union, over the centre
  values in the band, of today's reading at that centre (its `shows`
  and the denial of what outranks it there). The bidder chose a call
  that wins at some centre, so this is exactly what the call tells
  partner. In 1.5: 3♥ reads 8-9 trumps, the pass at most 8. It applies
  to every call at the position, marked or not (the pass there is
  after-interference's).
- **A sound shortcut** if the exact union is too costly for the
  knowledge store: the union of the `shows`, and the denial only of
  what outranks the call at every centre (the negation of the
  intersection). It never excludes a hand the call allows, but it is
  looser (the pass above would read "not ten or more" instead of "at
  most eight"). The engine PR measures which one the store can carry;
  `knowledge_soundness` (eval.rs) gains banded rules either way.
- **Who reads by the band:** the engine reads a side's calls by the
  band when that side's width is not 0 and a decider is attached, for
  every seat that reads them (partner, and the opponents reading with
  our card and profile). With one engine instance all four seats agree.
- **Explanations:** the rule's text is unchanged ("Competes: to play"),
  and `{invite}`-style interpolations print the static range. What the
  call showed, in `explain-auction` and `shows_resolved`, is the banded
  range, marked: `points>=16 (band game_accept; 17+ by rule)`. The
  alerts and the regulator logic are untouched.
- **`read_as`** holds by §2.1 step 5. `compare` keeps counting "calls
  read as a higher rule than chose them" and adds "decided by
  simulation" and "changed from the static call".

### 2.7 What the tools show

- **`rbb bid rules`** prints, per candidate in a family, a `band` line:
  `band compete_fit: centre lott_shift = 0, below 0, above 1 (profile
  gib); read as lott_trumps(H) = 8..9`. JSON: `band: {family, centre:
  {name, value}, below, above, min_margin, shows_banded}` (null outside
  a family). Without a decider it says "band inactive (no decider)".
- **`rbb call --json`** gains `decision` (null when no band is live):
  `{family, centre, below, above, inside, distance, static_choice,
  candidates: [{call, rule, centres, mean_imps, se}], chosen,
  decided_by: "rule" | "simulation" | "rule (margin)" | "rule (abstain:
  …)" | "rule (deadline)", deals, accepted, ms, seed}`. The text trace
  prints one line: `inside band compete_fit (distance 1): Pass (rule)
  vs 3♥, 20 deals, 3♥ +2.4 ± 0.9 IMPs: chose 3♥ (simulation)`.
- **`call --batch`, `bid-pbn --json`, `compare --json`** carry
  `decided_by` per call, so a run can be split by it.
- **`--decider none|sim`** on `call`, `compare`, `bid-pbn`,
  `explain-auction`, `grid` (default `none` until a family is adopted,
  then `sim`); `--set tuning.band.F.above=1` as for any tuning value.

### 2.8 Identity requirement

Width 0 on every family, **or** no decider attached, must give exactly
today's calls, readings, traces and JSON (apart from new null fields).
That holds by construction (§2.1 step 1 returns before any new code
runs; §2.6 reads by the band only when it is live), and is checked
(§5). A `.bid` file that declares bands and marks rules, at width 0,
must also be identical to the same file without them: the marking alone
changes nothing.

## 3. Calibration

**Where a width comes from** (ROADMAP 5.7a: "measured, not guessed"):

1. **Decision points.** The B2 pool for the family (43,801 points over
   five types; competitive 12,077, game 13,342), extended to every
   position where a `decide F` rule is a candidate, from the 100k random
   deals and the s8 BEN boards.
2. **Distance.** `rbb call --batch --band-probe F=3` gives each
   position's distance from the centre (§2.2) and the sweep's winners.
3. **Referee.** `sim_offline_check.py sim` (extended to take the
   sweep's candidates) at N = 100 plus a 500-deal reference, scored on
   the actual deal by the deciding side's errors and at real play
   (the referee of §2.3).
4. **The curve.** Gain against the static call and CPU, by distance
   (1, 2, 3) and by side of the centre. The band ends where the hands
   at its edge no longer pay their CPU (IMPs per CPU second, 2c), or
   where rule and referee agree on nearly every hand.
5. **One joint fit.** Width (`below`, `above`), `min_margin` and `k`
   are fitted together on the even half over a small grid (widths 0-3
   each side, margins 0-3 IMPs in halves, k in {0, 1, 1.5, 2}), each
   cell scored by replaying the decision rule of §2.3 at the live N
   (20, then 40) against the referee; checked on the odd half. Not
   separately: B2's "2-3 IMPs" is the margin seen at 500 deals, and at
   N = 20 the right margin is probably lower, with the SE term doing
   the rest. `deals` stays 20 unless the grid says otherwise.

**Where it is stored:**
- **The width** (`below`, `above`, `min_margin`, `k`, `deals`): the pack's
  `tuning/common.toml` `[band]` section, default 0; a profile may
  override (BEN's card may want wider bands than the textbook card). It
  belongs with the rules because it changes what calls show, and
  `--rules-at` versions it with them. Not the card: it is not an
  agreement (open question 2).
- **The evidence** (the curve, halves, the adoption verdict, inputs):
  an rbb registered result, `probes/results/band-<family>.toml`
  (TOOLS 6.3), with the module's `.notes.md` citing it. It goes stale
  when the family's rules, the card values they read, the opponents'
  explanation sources, the script generator, the spread table or the p
  model change.

**The offline fit freezes the opponents.** B2 scored each candidate as
a final contract; in a competitive auction they bid on, so the fit is
too generous for `compete_fit` (and for any family where the
opponents still have a call). Before the width PR, the fitted width,
margin and k are checked in the 100k replay itself (the engine with the
decider, the opponents bidding on as they do), the family's acting side
by its errors. Only if that check fails does the decider get a
one-round rollout: their next call from the engine on their card and
explanations, then ours, before scoring.

**Switching a band on** is a pack PR that sets the family's width in
`[band]` from 0, made only after:
- the adoption rule (WORKFLOW 5) on the 100k self A/B (both sides the
  variant, `--decider sim`), the acting side's p-weighted contract
  errors gaining with both halves agreeing, real play reported beside
  it (open question 3);
- the BEN check not worse;
- the family's clause and priority counts falling, or a follow-up PR
  that deletes what the band replaces (the LoTT hedge) queued with it.

Until then the threshold decides alone, everywhere.

## 4. Language version, CONTRACT and compatibility

- **Rule language 4.** `band` and `decide` are new syntax; an engine
  that reads 3 would fail with a parse error, so the version exists to
  give the clear refusal ("a newer engine is needed"). At width 0 no
  file reads differently. The engine reads 1-4. If PR #108's language 3
  is still unreleased when the B3 engine merges, the two can share 3; the
  release order decides, not the design.
- **Order:** rbb release with the reader; the pack's CI pin moves; the
  pack bumps in the first PR that declares a band (still width 0), as
  for tuning.
- **`tuning/common.toml`:** `[band]` keys, checked like any tuning key;
  a `band` declaration without its five keys refuses the load.
- **CONTRACT.md (rbb):**
  - "The language, and its version": 4 = 3 plus `band` / `decide`.
  - "How a call is chosen": step 3b, the sweep and the decider; the
    static call as fallback.
  - "Reading a call": banded `shows` and denials.
  - **"Determinism" is rewritten:** randomness at bidding time exists,
    but only at a live band, seeded by position and budgeted in deals,
    so the promise (same inputs, same call, every platform) still holds,
    except when a wall-clock deadline is set (seat service), which the
    trace reports.
  - `bid rules --json`: `band`; `call --json`: `decision`; `bid-pbn
    --json`: `decided_by`.
- **LANGUAGE.md:** §3 `band`, §5 `decide`, §7 the decision step, §8
  banded readings.
- **The pack's CONTRACT:** section 9 (`band`, `decide`, the `[band]`
  keys), and that `.test` runs without a decider: a case inside a band
  expects the static call. A `decider=sim` word on a `.test` card line
  can come later for cases that test the band itself.
- **WASM.md:** unchanged in the first version (no decider; outputs gain
  null fields compatibly, `API_VERSION` stays 1).

## 5. Staged plan

Every stage is an rbb or pack PR; identity per WORKFLOW 5a.

0. **Prerequisites.** PR #108 (tuning layer) merged; the game-threshold
   engine values merged at their defaults (0 boards differ, already
   checked); the pack's `lott_shift = 0` conversion in total-tricks.bid
   (a Phase A identity PR).
1. **Engine PR (rbb `b3-engine`).** Grammar and checks in `bidspec`
   (`band`, `decide`, the dependence analysis of §1.3); the sweep in
   `choose_from`; banded readings; `Decider`, `DecisionQuery`, the
   `with_decider` builder; `--band-probe`; the JSON fields; a test-only
   `StaticDecider` (always the static call) and `FlipDecider` (always
   the other candidate) to exercise the paths. Identity (5a, per PR and
   full set, since it is a switch PR):
   - no decider: `bid test`; the 342 scenarios on every profile and the
     default card; the 100k; the BEN-match positions replayed through
     `call --batch`: all identical;
   - `StaticDecider` attached, all widths 0: identical;
   - a pack branch with the two families declared and marked, width 0,
     `StaticDecider`: identical (the marking alone changes nothing);
   - unit tests: sweep detection on hand-made positions (`rbb grid`
     morphs across the centre), banded readings sound on random hands.
2. **Simulator PR (rbb `b3-sim`).** `crates/sim`: the script from the
   `Review`, dealing, solving, the referee, seeding, budget. Parity with
   the offline tools: on 200 positions from the B2 pool, the same choice
   as `sim_script.py` at the same N and seed source in at least 95%,
   and the referee's per-deal scores equal to `ab_rescore.py`'s once
   that has the p step of §2.3 (on the internal table, from
   `.rbb-cache/`).
   Determinism: 1,000 decisions twice, and at `RBB_CPUS` 1 and 4,
   identical. Timing per decision reported (the 100 ms question).
3. **First family: `compete_fit`** (B4). Pack PR declaring and marking
   it (width 0, language bump); calibration (§3, about 5 core-hours at
   `cpu-gate -c 6`); the 100k replay check of the fitted width and
   margin with the opponents bidding on (§3), and the one-round rollout
   only if it fails; the width PR judged by the adoption rule; then the
   hedge-deletion PR, measured on its own. If `we.compete`
   (we-compete.md §11) lands first, the hedge deletion comes with its
   family 2, and this stage bands `tuning.compete.margin` instead of
   `lott_shift`. The 100k with a decider costs
   roughly a decision every few boards at ~0.2-0.4 s on one thread: a
   few core-hours per run, so it runs in the periodic batch.
4. **Second family: `game_accept`**, the same way; then responder's
   invitation over 1NT and the raises, which need `Rollout`.
5. **Seat service:** attach the decider with the deadline, after the
   first family is adopted; record `decided_by` in its logs.

## 6. Open questions for Rick

1. **Does partner read a banded call by the band?** (§2.6.) If not,
   partner's knowledge excludes hands we really bid that way (an 8-trump
   3♥ read as 9). *Recommended: yes, widened `shows`, narrowed denials;
   the explanation text stays the rule's.*
2. **Bands on ranges the card prints** (responder's 8-9 invitation
   over 1NT, a weak two's HCP) would change what the card promises a
   human partner. *Recommended: no, not for now: bands only on
   judgment centres (tuning `kind = "judgment"`, engine values), never
   on card fields; ask again per family if one is needed.*
3. **What the live referee and the adoption verdict score.** The game
   review found the p-weighted errors and real play disagree in sign
   for game decisions. *Recommended: the live referee scores as 5.7a
   says (DD plus the real-play spread by level, strain and margin, then
   failing contracts p-weighted per draw, §2.3; the table per question
   6); the adoption verdict stays WORKFLOW 5's
   errors line, with real play printed beside it, until you rule on the
   game review's question 1.*
4. **The switch margin.** Simulation changes the static call only when
   it beats it by `min_margin` plus `k` paired standard errors.
   *Recommended: `min_margin` and `k` fitted jointly with the band
   width per family on the even half (a small grid, §3), checked on the
   odd. B2's 2-3 IMPs is the margin at 500 deals; at N = 20 expect a
   lower margin plus the SE term.*
5. **WASM without simulation.** *Recommended: the web build has no
   decider in the first version and bids and reads exactly as today;
   revisit once a family is adopted and a worker pool can meet the
   budget.*
6. **The source of the real-play spread** (§2.3). The expert table is
   from bridge_deals_db, unlicensed, internal only. *Recommended: the
   product uses a licence-clean table of our own, actual − DD from
   robot play (CardBot or BEN self-play on the 100k deals, plus the
   Brill dailies' played tables); measurement deciders may read the
   expert table from `.rbb-cache/` at run time; nothing derived from
   bridge_deals_db is committed or shipped, and it stays the internal
   check that the two tables agree.*

## Sources

- ROADMAP 5.6 (Phase B steps), 5.7a (the judgment pipeline, Bands, Rick
  2026-12-06).
- docs/LANGUAGE.md §3, §5, §7, §8; docs/CONTRACT.md "How a call is
  chosen", "Determinism", tools; docs/JUDGMENT-LAYER.md §4 (reading
  partner's judgment call, negative inference).
- docs/phase-a/tuning-layer.md (branch `tuning-engine`, PR #108):
  `param x = tuning.…`, `ENGINE_TUNING`, language 3, precedence.
- docs/reviews/2026-12-06-game-thresholds-ab.md (`game_points`,
  `invite_points`, g24), 2026-12-06-sim-offline-check.md (gains, N = 20,
  margins, cost), 2026-12-06-declarer-vs-defence-dd.md (the referee),
  2026-12-06-readings-competitive.md; `probes/tools/sim_script.py`,
  `probes/declarer-dd/ab_rescore.py`.
- WORKFLOW 5 (adoption), 5a (identity), TOOLS 4 (simulation,
  triggers, deals against quality), 6.3 (results registry).
- Rule positions from `rbb bid rules` (rbb 0.20.0, rules number 37).
- [we-compete.md](we-compete.md): the static competitive answer the
  `compete` family is centred on, the forcing pass, and the reading of a
  pass (Rick, 2026-12-10).
