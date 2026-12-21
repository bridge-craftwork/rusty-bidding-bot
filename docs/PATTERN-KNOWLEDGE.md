# Pattern knowledge: what a seat's calls show about its shape, held as patterns

Status: **design for Rick's decision, 2026-12-20.** Nothing here is built.
Asked for by Rick on 2026-12-20: after 1♥ P 2♥ the engine reads responder
as "♠0-8 ♦0-8 ♣0-8", which no player would; players think in patterns by
how often they occur, and patterns constrain the suits jointly. KK Relay
and the modified Jacoby 2NT work in patterns already.

## 0. What the engine does today, and what it gets wrong

Read in the code, checked by running (v0.32.0 binary):

- **Per-suit ranges, with the patterns already enumerated and thrown
  away.** `SeatKnowledge::len` holds four independent ranges.
  `knowledge.rs` `derive` already walks every length vector (C D H S,
  summing to 13) inside them, skips the freak patterns (`is_freak`,
  `NORMAL_PATTERNS`: the 25 patterns through 6-6-1-0, 372 of the 560
  vectors, 99.91% of hands; Rick 2026-11-25, BIDDING-MODEL 3.5), and keeps
  only the per-suit hull, the length-point range and the shortness bonus
  per trump. Which vectors survived is lost at once.
- **Disjunctions of shapes collapse to hulls.** KK Relay's 2♠ answer
  shows one of six exact patterns (`kk-relay-shape.bid`); the knowledge
  keeps 2-4 in every suit. Mini-Roman 2♦ (4-4-4-1 or 5-4-4-0, short suit
  unknown) leaves 0-5 everywhere. `shave` (`knowledge.rs`) wins back what
  the deck forces, not which combinations remain.
- **No weights.** Every length a range allows is equally "known". The
  only probabilistic reading is `Likely` (5-95% HCP, points and losers
  over the 20,000-hand pool `sample.rs`), with no lengths, and absent when
  fewer than 40 pool hands fit (most deep auctions).
- **The in-engine sampler is not at natural frequency when it falls
  back.** `tricks::deal::sample_partner` draws each suit's length
  *uniformly* within its range and rejects totals other than 13: after
  1♥-2♥ that makes 8-3-1-1 as likely as 4-3-3-3. `tricks::odds::draw_partner`
  (what `we.slam`/`we.worth_ask`/`we.place` count on) uses rejection from
  random hands first, which is right, but falls back to that sampler after
  3,000 misses, i.e. exactly in the narrow positions that matter; and
  `tricks/mod.rs` `Src::Ranges` calls it directly. dealer3 scripts (the
  sim) are at natural frequency. So "the sims self-correct" holds for
  dealer3 and for the first path only.
- **The understanding check sees it** (rbb PR #251, report
  2026-12-20): `ctl-try-1M2M-ans` (1♥ P 2♥ P 2♠ P 3♣), South known
  ♠0-8 ♦0-8 ♣0-8, real p5-p95 2-4 / 2-4 / 2-5. Soundness is 1.0 there:
  the ranges are honest, only useless.

For scale, responder with three or four hearts (combinatoric prior, my
cards unseen, normal patterns): spades 0 1.1%, 5+ 15.1%, 6+ 3.7%, 7+
0.54%, 8 0.04%: the 5th-95th percentiles are ♠1-5, the 99th ♠6; the real
self-played hands are 2-4 because responder's other calls take some
hands away (soft inference, §2.4).

## 1. Representation

**A pattern set per seat.** Beside today's `Bounds`, each seat keeps

- `vecs`: a bitset over the 560 length vectors (9 words), the vectors the
  calls leave; normal ones only unless no normal vector survives
  (§2.3);
- `hcp_of[v]`: for each surviving vector, the HCP interval the calls
  leave *given those lengths* (one `Range` per vector, a dense array of
  560 or a short list indexed by the set bits).

That is the whole public state. It is viewer-independent, so it is keyed,
memoised and reviewed as the ranges are now.

**Weights are computed at query time, per viewer.** The weight of a
vector is the number of hands with those lengths and HCP in `hcp_of[v]`
that the viewer cannot rule out: the product over suits of the ways to
choose `v[s]` of the unseen cards of the suit, restricted to the HCP
interval by convolving the four suits' honour distributions (a
hypergeometric table per suit, indexed by length, unseen cards and which
honours are unseen; the grey level does the same count per class,
`grey.rs`). Viewer = a seat (its own 13 cards removed) or the public view
(nothing removed; explanations, opponents' reading). Priors are therefore
the combinatorics conditioned on everything shown and on the viewer's
cards; nothing is fitted. When a seat has an honour set (`joint.rs`), the
weight counts only holdings in it; the cost is the grey level's
(milliseconds), so it is done only for the queries that need it (§5).

**Ranges become a view of the set.** `len[s]` = the hull of `v[s]` over
`vecs`; `hcp` = the hull of `hcp_of`; `dp`, `tp[t]` and the length points
per vector are `hcp_of[v]` plus the vector's own length points and
shortness bonus, so their hulls replace `derive`'s per-suit bounds.
Every existing reader keeps working and sees ranges at least as tight as
today's (never a hand excluded that the calls allow: the soundness
property `narrowing_never_excludes_a_hand_that_fits` extends to vectors).

**Shape and strength together.** The per-vector HCP interval is what
carries the coupling Rick pointed at: North's 2♠ rebid after 1♥-2♥
shows 12-15 *support* points; with a singleton the HCP are lower, so
`hcp_of` differs between 5-3-3-2 and 5-4-3-1 vectors. Today's `tp`
range hulls that away. Honours stay where they are (`joint.rs`'s honour
set, which already reads lengths through `Shape`); tens, quarter points
and suit quality stay in `constraints`, unknown per vector, and exclude
nothing.

**Exactness vs cost.** Keep the full set always: 560 bits plus at most
372 small intervals is cheaper than the `Bounds` clone it sits beside.
Summarise only for output: the hull (ranges, as now), the most likely
pattern classes (§3), and coverage ends. No approximation is needed in the
state; the weights are the only expensive part and are lazy.

**What it is not.** Not a joint distribution over the three hidden hands
(JUDGMENT-TOOLS's "joint consistency" item stays later); seats couple
through the deck as today (`apply_deck_hcp`), and the weights for one
seat use the viewer's cards only. Not bid-filtered: a weight counts hands
that *fit* the calls, not how often our rules would have made them (§2.4).

## 2. Inference

### 2.1 Each call narrows the set

For each constraint a call adds (its `shows`, and every denial negative
inference adds), and each surviving vector `v`: run the existing
`narrow` on a `Bounds` whose lengths are fixed at `v` and whose HCP is
`hcp_of[v]`. Contradiction drops the vector; otherwise the narrowed HCP
replaces `hcp_of[v]`. With the lengths exact, the interval narrowing that
today loses information becomes exact for every shape term:

| clause kind | per vector |
|---|---|
| shape only (`S>=5`, `shape 5-4-2-2`, `shortest<=1`, `S>H`, `balanced`, `three_suiter`, a KK leaf's exact pattern, disjunctions of them) | exact: keep or drop |
| strength only (`hcp=12..14`) | narrows `hcp_of[v]` the same for all |
| mixed (`tp(H)>=12`, `dp>=16`, `S>=5, hcp>=6` denied, `(hcp=12..14 \| hcp>=15, relay.controls<=3), (S=3,H=4,...)\|...`) | the shape part is decided, the rest narrows `hcp_of[v]`; a denial of a mixed clause may leave two intervals, kept as their hull (sound) |
| honours, quality, stoppers, tens | unknown per vector: kept in `constraints` and `joint.rs` as now |

**Fast path.** A pure length range (`S>=5`) is a mask: precomputed
bitsets per (suit, length) make it a few word operations, no `narrow`
call. Only clauses that mix shape with something else, or that are
disjunctive (`has_cases`), take the per-vector loop.

### 2.2 Relations through the deck come free

`shave`'s job (what a disjunction implies through the 13-card total) is
done by the set itself: the hull of the surviving vectors is already
tight. `shave` can stay as the fallback while the set is off, and go when
it is on.

### 2.3 The freak cut and the borrowing freak

Unchanged in substance (Rick 2026-11-25): the set starts with the 372
normal vectors; a call that has not shown a freak is read as not holding
one. When the constraints leave no normal vector (a relay that ends in
7-6-0-0, three suits bid naturally to the five-level), the set is rebuilt
from all 560 with the same constraints and `freak` turns `True`, as
`derived` does today. A freak that borrows a normal call is simply misread,
as the ruling wants; the reading self-corrects only when later calls
leave no normal vector. The line stays a card setting (99.9% default);
nothing new needs deciding.

### 2.4 Soft inference is a separate, later layer

The gap between ♠1-5 (prior, 90%) and the real ♠2-4 after 1♥-2♥ is
partly hands that *could* bid 2♥ but whose holders bid something else.
Hard denials (`advance_from`) catch that only for outranking candidates;
1♠ ranks below 2♥ on that card, so nothing is denied. Weighting vectors
by how often our rules choose the call (bid-filtered weights, Rick's
2026-12-13 "bid-filtered odds" idea) would close it, but it makes the
weights depend on the rule set and on self-play tables. Proposed as a
later stage, not part of the first build (question 1).

## 3. Terms for rules

Rick's rulings shape this: judgment lives in primitives, rules say
words, not numbers (2026-12-09, 2026-12-12). So the term set is small.

**Unchanged meaning, tighter values (no language bump).** `partner.x`
ranges and their `.min`/`.max`, `maybe`, `partner.shortest`,
`partner.longest`, `partner.second_longest`, `partner.balanced`,
`partner.length_points`, `we.fit(x)`, `tp`/`dp` ranges: all read the
hull of the set, which is never wider than today and never excludes a
fitting hand. CONTRACT.md "Stability" allows this within a version
("the ranges a reading leaves may get narrower"). The rules that read
honest tops for safety (`slam-entry.bid` `covered`, `shown_short`,
`no_major_fit_possible`, `game-force.bid`'s `partner.S.max`) keep reading
them; they want "certainly short", not "usually".

**Becomes tracked (no bump).** `partner.semibalanced` (today "not
tracked: unknown") is exact over the set.

**New, rule language bump (one bump for all):**

- `partner.x.likely` (`.min`, `.max`): the length at its likely ends,
  the same 5%/95% cut as `partner.likely_hcp`, from the weights. For the
  judgment readers that today read honest ends of lengths and get
  0-8.
- `partner.pattern is <class>` / `partner.pattern in [4333, 4432,
  5332]`: true when every surviving vector is of that class (honest),
  with `maybe` for "possible".
- `partner.usually(<shape clause>)`: the clause holds on at least the
  likely share (the same 90%) of the weight. A word, not a number; one
  tuning key for the share. Only shape clauses (lengths, classes,
  `shortest`, `balanced`) are allowed inside, checked at load.
- `partner.short(x)` is `partner.x.max<=1` today; no new term needed.

No probability term with a written threshold (`chance(S>=5) >= 20`) is
proposed: that is a named number in a rule. If a judgment needs one, it
belongs in the primitive (`we.slam`, `we.place`, `we.game`), which reads
the weights directly.

## 4. Users

- **KK Relay.** Mid-relay the set holds exactly the patterns the steps
  so far allow (2♠ = six vectors); `relay.ready` is "one vector left"
  (today: "every range a point", the same thing once exact). `relay.next`
  and `relay.room`, unknown today until the pattern is exact, can run
  the walker over each remaining vector and take the union, so the
  asker sees the room problem a step earlier. The generic short
  high/mid/low nodes of `kk-coding.toml` are vector sets too, so the
  table needs no change.
- **Modified Jacoby 2NT, splinters.** `shape 5-4-2-2, M=5`, `shortest<=1`,
  `x<=1` are exact per vector. Responder's follow-ups read which side suit
  may hold the doubleton or singleton without a new term
  (`maybe partner.x<=1` is exact).
- **Three-suiters** (Mini-Roman 2♦, Precision 2♦): the four (or twelve)
  vectors stay distinct until the short suit is asked; `partner.pattern
  in [4441]` reads honestly.
- **Explanations.** The review row and the meaning text gain a pattern
  line from the public weights: the smallest set of classes reaching the
  likely share, with the suit a call named ("usually 4-3-3-3, 5-3-3-2 or
  4-4-3-2 with three or four hearts"; "one of six balanced patterns" for
  KK 2♠). Rule texts keep their wording (Rick 2026-12-18: the rule writes
  the text); the engine exposes the summary as a fact a text may use.
- **Samplers.** A weighted-vector sampler replaces both the uniform
  fallback and most of the rejection: draw a vector by weight, then the
  honours within `hcp_of[v]` (and the honour set), then spots, then
  `admits` for what is left in `shown`. That is `deal::Exact` generalised
  from one vector to a mixture. Faster (no 3,000-try loop) and at natural
  frequency everywhere, including `tricks/mod.rs`'s path. dealer3 scripts
  (`crates/sim/script.rs`) can add the pattern set as a `shape(...)`
  clause, which dealer3 evaluates cheaply, raising acceptance.
- **Grey level and fixed counts.** `grey::HandRanges` takes the vector
  set instead of four ranges; the shape part of the grey becomes exact
  for disjunctive shapes (KK 2♠ is at most log2 6, about 2.6 bits of
  shape, not what the hull's 2-4 in every suit allows). `slam::PartnerRanges.side` (the three side-suit
  ranges `we.slam`'s table reads) is a hull; it can stay so, or read the
  likely ends.
- **`we.place`** today needs exact lengths; with the weighted sampler it
  can run on any set, which opens it to natural auctions (a separate
  decision; cost in §5).

## 5. Cost

Basis: the engine answers a position in about 5 ms in batch (CLAUDE.md,
`call --batch`), and `derive` already walks the same vectors per
narrowing under a 4,096-slot cache. Not yet measured: how many narrowings
one `call` makes (negative inference narrows partner by every
outranking candidate). Stage 0 measures it before anything is built.

- **State update per call:** masks for length clauses (nanoseconds); the
  per-vector loop only for mixed or disjunctive clauses, at most 372
  `narrow` calls of a few microseconds, typically far fewer (after 1♥
  only 5+ hearts survive). Memo key: (vector-set hash, constraint id), as
  `joint.rs` keys holdings by condition number. Expected well under 1 ms
  per call; Stage 0's count decides whether a cache like `derived`'s is
  needed.
- **Weights:** per viewer, a convolution per vector, tens of
  microseconds for the whole set; with an honour set, the grey level's
  milliseconds. Computed only when a weighted term, an explanation or a
  sampler asks; memo key (set hash, viewer's unseen-card counts and
  honours, honour-set id).
- **Explain:** one public weighting per seat per call row: negligible
  beside `explain-auction`'s 0.6 s process start.
- **WASM:** the same code, single-threaded; the state is 9 words plus a
  short interval list per seat, smaller than `Bounds` with its honour
  set. Thread-local caches work as they do for `derived` and `joint.rs`.
  The web site pays for weights only when the explanation asks.

## 6. Measurement

**Understanding check (PR #251), new columns per judged seat:**

- *Length coverage*: share of real hands whose lengths lie in the
  honest ranges (must stay 1.0 where it is today) and in the likely
  ends (should be about 0.9 when the weights are calibrated).
- *Sharpness*: honest and likely length ranges against the real p5-p95,
  as for HCP today.
- *Pattern agreement*: total variation distance between the predicted
  class distribution (public weights) and the real hands' classes; and
  the mean log-likelihood of the real hands' vectors under the weights (a
  proper score, so it cannot be gamed by sharpening). Run once on the
  current hull with uniform-in-hull weights and with combinatoric weights
  as two baselines: the second isolates what the weights add, the set
  what the exact disjunctions add.

**Bidding changes** follow CLAUDE.md "Judging a change": the set is a
judgment-layer change; tighter ranges move calls only where a rule reads
them. `rbb select` about 2,000 deals reaching the touched sequences
(slam entry, KK Relay, Jacoby 2NT, splinters), paired main vs variant,
contract errors p-weighted; the migration standard is "no worse"
(Rick 2026-12-12). The sampler change is judged on the slam-odds
benchmark (odds against 100-shuffle DD truth) and `sim_parity.py`, not on
bidding. A foreign-partner check (BBA replay) before release, since
tighter readings change how we read partner (memory: gates need a
foreign-partner check).

## 7. Staged plan

Estimates in Claude-hours, only where a built analogue exists: `joint.rs`
(a set per seat, conditions evaluated per element, soundness tests;
2026-12-19) is the closest. Actuals have run well under estimates.

0. **Measure first** (about 1-2 h; basis: the understanding check is a
   script with this data already). Pattern columns in the understanding
   check over today's hull (uniform and combinatoric weights); a counter
   of narrowings per `call` on the corpus positions. Decides the cache
   and shows the gain before any engine change.
1. **The set, internal** (about 4-6 h; basis: `joint.rs`). `vecs` and
   `hcp_of` in `SeatKnowledge`, filled by every narrowing, the ranges
   read as its hull, `shave` kept as fallback behind a tuning switch
   (`knowledge.patterns = on|off`, build-then-balance). Soundness property
   extended; tests for KK 2♠, Mini-Roman 2♦, the 1♥-2♥-2♠ support-point
   coupling. No term, no bump. Judged "no worse" on targeted deals.
2. **The weighted sampler** (about 3-4 h; basis: `deal::Exact` already
   samples one vector by honours and spots). Replaces the uniform
   fallback and the `Src::Ranges` path. Judged on the slam benchmark.
   Could go first: it fixes a fidelity bug and needs only the weights,
   which can be computed from today's ranges.
3. **Terms** (`partner.x.likely`, `partner.pattern`, `partner.usually`,
   `semibalanced` tracked), one rule-language bump, CONTRACT/PRIMITIVES
   sections. No estimate until Stage 0 shows which rules would read them.
4. **Explanations**: the pattern line in the review row and a fact for
   meaning texts. Small; no estimate.
5. **Relay mid-walk** (`relay.next`/`room` over the set) and `we.place`
   beyond exact lengths: after KK Relay's current work settles.
6. **Later, by decision**: bid-filtered weights (§2.4); joint weights
   over the three hidden hands.

## 8. Questions for Rick

1. **Weights: hard constraints only (combinatoric prior, as the grey level
   v1), or bid-filtered later?** Recommended: hard only now; the gap it
   leaves (♠1-5 vs real 2-4 after 1♥-2♥) is measured in Stage 0 and
   decides whether bid-filtered weights are worth their dependence on
   self-play tables.
2. **The likely share for lengths:** the same 90% (5% each end) as
   `likely_hcp`, or 95%/99%? The freak line stays 99.9% for honest ends.
3. **`partner.usually(...)`**: acceptable as a word with one tuning key
   behind it, or should every shape judgment go into a primitive and the
   rules see no "usually" at all?
4. **Sampler first?** Stage 2 fixes the uniform-length fallback, which
   over-weights voids and long suits in exactly the narrow positions
   `we.worth_ask` and `we.place` sample. It can land before the set.
5. **The view for explanations:** public weights (what anyone at the
   table may infer) for meaning texts and the review, the bidder's own
   cards for decisions. Agreed?

## Sources

- Rick, 2026-12-20 (this request; the pattern-frequency table; KK Relay
  and modified Jacoby 2NT as pattern users); 2026-11-25 freak ruling
  (docs/BIDDING-MODEL.md 3.5); 2026-12-09 primitives, not named values;
  2026-12-12 judgment in code, "no worse" migrations; 2026-12-13
  bid-filtered odds; 2026-12-18 rules write meaning texts.
- Pattern frequencies: the standard combinatorics (product of binomials
  over C(52,13)); the conditional figures in §0 computed for this note
  from the same formula over the 372 normal vectors.
- KK Relay: McCallum and Woolsey, *KK Relay* (Bridge Winners Press,
  2021), Ch. 4-10 (shape coding, generic patterns pp. 145-149), as encoded
  in the pack's `kk-coding.toml`. Nothing quoted.
- Code read: `knowledge.rs` (`derive`, `derived`, `NORMAL_PATTERNS`,
  `shave`, `narrow`), `joint.rs`, `grey.rs`, `tricks/deal.rs`
  (`sample_partner`, `Exact`), `tricks/odds.rs` (`draw_partner`),
  `engine.rs` (`likely_of`), `sample.rs`; docs/CONTRACT.md "Stability";
  the understanding check report of 2026-12-20 (rbb PR #251).
