# Roadmap

Where Rusty's bidding is going, where it stands, and the foundation pass now under way. The tools are docs/TOOLS.md; how a change is made and judged is docs/WORKFLOW.md.

*As of 2026-12-05; Phase B and C status and Rick's rulings updated 2026-12-13 (5.6, 5.7, 6); release C, the December round robin, the 12-14 work and rulings updated 2026-12-14 (2, 3, 5.7, 5.11, 6).*

## 1. Goal

Rusty is a "practice my card" bot: many conventions, moderately good
basic bidding (CLAUDE.md, "Pace"). The bidding should be defensible to a
human partner and competitive with the other robots in the Brill
Challenge, where it plays every day as South beside three Brills.

The work runs in two layers. The **bottom** (the call grid, conventions,
the first rounds of the auction) is fixed first. Then the **top
rebalance** (placement, game thresholds, competitive judgment, slam
entry, doubling) tunes the judgment that sits on it. Both are done and
released (releases A-C, section 3).

**Tuning is paused (Rick, 2026-12-05)** for a foundation pass (section
5). A week of small fixes moved the BEN head-to-head only from −1.33 to
−1.19 and grew the rules by a fifth.

## 2. Where we stand

**Against BEN** (10,000 boards, IMPs a board to Rusty):

| Run | Rules | IMPs a board (95%) | MP |
|---|---|---|---|
| Original, 11-28 | main 6a735a9, about what Brill runs now | −1.332 | 41.7% |
| After the bottom work (ck2) | bottom-review 2078ae6 | −1.256 | 42.2% |
| After the rebalance (s6) | b31756a | −1.214 | 42.4% |
| Latest (s8) | bba8707: plus vulnerable preempts and fourth seat | **−1.193** (−1.299 .. −1.088) | 42.6% |

Paired, original to s8: **+0.139 a board** (+0.087 .. +0.191), on 1,980
changed boards. The step-by-step record is in
`docs/reviews/2026-12-02-ben-checkpoint.md` (branch `ben-checkpoint`,
§§1-13).

**Calibration: other robots against the same BEN** (12-07, the same
10,000 deals, Pavlicek library from 5,000,000, at double dummy, bidding
only):

| Robot against BEN | IMPs a board (95%) | MP |
|---|---|---|
| BBA 21GF-GIB | −0.466 (−0.550 .. −0.382) | 47.5% |
| Brill (local container, Brill-21GF, +meanings) | −0.647 (−0.747 .. −0.547) | 45.2% |
| Rusty s8 | −1.193 (−1.299 .. −1.088) | 42.6% |

Paired on the same boards: Brill minus BBA **−0.181** (−0.293 ..
−0.068); Brill minus Rusty s8 **+0.546** (+0.430 .. +0.663); BBA minus
Rusty s8 +0.727 (+0.610 .. +0.844). Brill's halves agree (even −0.622,
odd −0.671). Brill loses to BEN mostly on declaring side (1,824
boards, −2,488 IMPs) and strain (1,916 boards, −1,871); its first differing call costs
it −0.439 a board in contract errors. So BEN at DD is a hard yardstick
for every robot, and the gap from Rusty to Brill there (+0.55) is about
the same size as in the Brill field (−0.49 ±0.18, below). The order of
Brill and BBA flips between the two (BBA ahead against BEN, Brill ahead
in the field, where play also counts). Data:
`.rbb-cache/match/calib-brill-ben-2026-12-07/` and
`bba-21gf-gib-vs-ben-pavlicek-5000000-10k/`.

**What still loses to BEN** (s7/s8):
- **The first four calls:** 58% of the boards that differ and about
  −7,050 IMPs. Mostly passes where BEN opens or overcalls. The
  overcall analysis (pack branch `overcalls-1m`) found BEN's light
  overcalls are themselves worse by the errors yardstick. The IMPs are
  lost later, by our opening side against interference and by not
  doubling light overcalls.
- **Games BEN bids and we don't:** about −1,740, mostly contested.
  BEN's game makes 63% of the time.
- **Slams BEN bids and we don't:** −1,100. BEN's slam makes 67% of the
  time.

**In the Brill field** (10-08 to 12-04, 1,854 boards, DD cross-IMPs a
board):

| Robot | Cross-IMPs | Rusty minus it, paired |
|---|---|---|
| BBOBen | +0.46 | −0.53 ±0.20 |
| Brill | +0.35 | −0.49 ±0.18 |
| BEN | +0.21 | −0.36 ±0.19 |
| WBridge5 | +0.09 | −0.25 ±0.22 |
| BBA | −0.07 | −0.23 ±0.19 |
| **Rusty** | **−0.21** ±0.20 | |

Rusty is last of the regular robots at IMPs, and 49.1% at MP. MortyAI,
Bob Salita's BEN derivative, leads the robots at +0.70 over 510 boards.

Bob's Elo site agrees. Bidding is −0.197 ±0.148, 20th of 25 robots.
Par is +0.8 ±1.3, joint 9th with BEN. Most of these boards were bid by
older engines; the latest period (rbb v0.19.0, from 11-21) is no
better.

**Against the experts:** experts double 18% of the contracts that go
down above par; Rusty doubles 10.3%. Matching them is worth about +6
IMPs per 100 boards (`docs/reviews/2026-11-30-expert-doubling.md`). The
step 5 doubles moved toward it on random deals but were flat against
BEN.

**Thorvald's December robot round robin** (2026-12-13/14, 25 robots,
16 boards a match; report `.rbb-cache/rr-2026-12/report.md`, internal):
Rusty played rbb v0.22.x (seat v0.8.x, rules 39, card `Brill`), not
v0.25.0. It finished **21st of 25** (162.1 VP, 5-1-18, −331 IMPs).
- At double dummy the whole loss is the bidding: −329 IMPs (−0.86 a
  board), play −2. Declaring was second best in the field, defence
  slightly below average. On bidding alone Rusty is 21st of 25
  (−0.47 a table).
- Two rule problems caused about 80% of it: the strong takeout doubler
  who never showed his strength (board 12) and the cue raise chosen over
  a free 5-card major, then left in doubled (board 14). Both are fixed
  on bottom-review (#287 +113.9, #285 +81.3), with the overcaller's
  rebids (#291) and the penalty double of their 1NT overcall (#292,
  +201 on natural runouts; it needs rbb #187 and seat #25 released).

## 3. Done, not yet released

**Released 2026-12-15 (release D).** The Brill seat runs **seat v0.12.0
on rbb v0.27.0**, rules number 46, convention-card v0.65.0, default card
`Brill-GIB-BBO` (droplet deployed 12-15; Brill's hosts from the next
06:15 pull); rollback seat v0.11.0.
- rbb v0.26.0 (rules 44, pack c76f5f0): weak jump shifts on 21GF-DEFAULT
  (Soloway opt-in; 21GF-GIB keeps Soloway), doubleton super-accepts, fast
  arrival, FSF/NMF continuations, the strong one-level slam route, the
  round-robin fixes, Precision P2-P4; engine #178 #181-#192.
- rbb v0.27.0 (rules 46, pack fbb2c7b; bridge-card v0.65.0): captaincy
  gates (#317) with the reading fix (#326), splinter valuation, ACBL suit
  announcements, Feature ask, fast arrival by `minimum(tp)`, the
  convention-priority CI tripwire; #115 and convention-card #173 #177.
- The v0.27.0 release check found #317 reading partner's 4NT and control
  bids as "(no rule)" (27 of 39 changed positions); self-play could not
  see it. Fixed before the tag (#326). Gates on calls now get a
  foreign-partner reading check.

**Released 2026-12-13 (release C).** The Brill seat runs **seat v0.11.0
on rbb v0.25.0**, rules number 43, default card `Brill-GIB-BBO` (Brill's
hosts pull at 06:15); rollback seat v0.10.0.
- Release A (rbb v0.23.0, rules 41): the bottom review and rebalance,
  the Precision fields.
- Release B (rbb v0.24.0, rules 42): the 1x-1M-4M slam change, the
  keycard asker through `roman_keycard.self_correct`.
- Release C (rbb v0.25.0, rules 43): #157-#163, convention-card #176,
  the Mathe and CRASH fixes, suction.

**Released in D (was waiting 2026-12-14):**
- rbb main: #178 announcement texts by regulator and option matching
  (rule language 7), #181 "forcing one round", #182 the slam-try
  chip, #183 `minimum`/`maximum(tp(x))`, #185 `hcp_in(x)`, #187 an
  unannounced runout after our penalty double reads as natural, #188
  `rbb bid rules --batch` and the convention-priority sweep (#184),
  #189 `likely_hcp`, #190 21GF-GIB plays Soloway. The explorer (#179)
  is already live through Pages.
- Pack drafts that need that engine: #270 (ACBL announces transfers by
  the suit shown), #284 (fast-arrival cut as `minimum(tp)`), #296
  (splinter singleton honour counted once), #303 (the CI tripwire for
  generic rules over a convention's own).
- Seat: #25 (an absent `meanings` becomes an all-blank array) is
  merged; it acts once the seat pins an rbb with #187.
- Pack `bottom-review`, merged 12-14 (one targeted A/B each, halves
  noted in the PRs): strong 2C forcing one round (#267) and 2C
  (overcall) X-bust / pass-GF (#279); super-accepts by doubleton, the
  default (#269, #275); fast arrival in 2/1 (#274, #280); the gap-scan
  fixes (#271, #282 high-jump overcalls on GIB's treatment); a strong
  hand waits over their transfer or Stayman (#276); the round-robin
  fixes (#285, #287, #291, #292, #297, #299); raise slam tries (#288,
  #300); FSF and NMF continuations (#290, #298, #307, #311, #318: NMF
  also after 1H-1S-1NT); the convention-priority fixes (#294, #301);
  the Brill 1NT rebid read honestly (#302); competitive gaps (#304);
  splinters read by their floor (#306, #309) and the singleton setting
  (#281); weak jump shifts the 2/1 default with Soloway optional (#310;
  Soloway follow-ups #286, #308, #272); the strong one-level route
  (#312, #313, #314, #316); Rowberg Mini-Roman (#295); explanation
  wording (#268).
- **Release baseline** (12-14, rbb main 244cb92, one binary; bottom-review
  1466384 vs dafae06, through #314; actor's contract errors, default p):
  no set shows a halves-agreeing loss. Tripwire +212.8 on 479 changed
  boards (+0.44, halves agree); S-FSFX +316.0, S-WJS +266.0, SC +217.7,
  S-RST +95.9, S-SOLU +90.9, S-RR +77.3, S-OST +71.9 (all halves agree);
  S-NMFX +154.9, S-SOLN +90.8 (halves differ). Soft negatives, halves
  differ: S-OL12 −67.2 (the one-level jump-shift change; watch it),
  S-STRX −14.6 (opener's game decisions after the strong X: we.game
  territory), S-SPL −4.0 (8 boards). Report:
  bcc-worktrees/release-baseline/report.md.

## 4. Forecast: what releasing it does to the ranking

**Calibration.** In the dailies Rusty trails BEN by 0.36 cross-IMPs a
board (paired, same boards, both with Brill partners). Head to head,
with each robot bidding both seats in its own system, Rusty trails BEN
by 1.33 IMPs a board. So a head-to-head difference shows up in the
field at roughly a quarter of its size (0.36 / 1.33 = 0.27). That makes
sense: in the dailies Rusty bids one seat of four, and its partner is
Brill.

**Forecast.** The +0.139 gained against BEN since the version Brill
runs should be worth about **+0.04 cross-IMPs a board** in the field,
say +0.03 to +0.07. That would take Rusty from −0.21 to about −0.17,
still last of the regular robots and still about 0.1 behind BBA. On
Bob's Bidding ranking it is about −0.16: no change of place, since the
next robot up (Jack) is at −0.075.

Two cautions:
- **Undetectable in the dailies for months.** After two months the
  field's interval is ±0.2, five times the effect. The **Brill
  replay** is the way to check the forecast before release (WORKFLOW 9.3).
- **Measured on 21GF-GIB, not the Brill card,** and without Brill as
  partner. The Brill-card work (bottom review item c) gained +11 on
  random deals, and its replay showed no real difference.

**What would move the ranking.** Catching Brill and BBOBen needs about
+0.5 in the field, or roughly the whole of today's head-to-head gap to
BEN. In order of the evidence:
1. Our opening side against interference, and penalty doubles of
   light overcalls. This is the biggest early-call loss, and the
   overcall study points here rather than at our own overcalls.
2. Contested game decisions (−1,374 of the −1,737 game loss).
3. The Brill partnership itself: what Brill reads into our calls and
   what we read into Brill's (`brill_probe.py`). It is invisible to the
   BEN match, and possibly large.
4. Slam entry where BEN's slam makes (−1,100).
5. Doubling toward the experts, measured against BEN and not only on
   random deals.

## 5. The foundation pass (Rick, 2026-12-05; approved the same day)



### 5.1 Why

- **The loss is spread thin and sits in big swings.** The auctions differ
  on 8,359 of the 10,000 BEN boards (s8). Swings of 10 IMPs or more are
  about 60% of the net loss: 1,008 boards lost, 376 won, net −7,036.
  Part-score swings of 1 to 5 IMPs net only −830.
  - Of the big swings, 61% start in the first four calls. The cost comes
    from the game or slam decision they lead to, not from the call
    itself.
  - A typical fix touches 50 to 500 boards and recovers part of them,
    worth +0.005 to +0.02 a board.
  - Per board, the 100k random-deal verdicts agree with the BEN checks.
    Doubling is the exception, because BEN runs or redoubles. The
    yardstick was right; each change was simply small.
- **The rules are turning into patchwork.** Between pack main (11-29)
  and `bottom-review` (12-04):
  - rules rose from 2,417 to 2,840 (+18%);
  - condition clauses from 6,347 to 8,228 (+30%);
  - `|` alternatives from 1,515 to 1,978 (+31%);
  - priority lines from 1,320 to 1,665 (+26%).
- **The card barely drives the rules.**
  - The rules read 60 distinct card fields through 264 `param`s.
  - About 90% of the ~1,150 strength comparisons in rule conditions
    are literal numbers (`hcp>=10`); only ~110 read a param or an
    expression.
  - 227 `style is …` branches (165 of them `bba`/`not bba`) put robot
    styles in the rules.
- **Judgment has no primitives.** Brill's rule files call engine
  predicates for the decisions that matter:
  - game: `S_game`, `H_compgame`, `NT_trickgame`, `covergame`;
  - competition: `competitive`, `cansacrifice`, `penalty`,
    `safety3level`, `lottraise`;
  - strain and level: `BestPartscore`, `losers`, `loserlevel`;
  - slam: `slammish`, `slamislikely`.

  Rusty has counts for its own hand: points, support points, losers,
  controls, quick tricks, the Law of Total Tricks safe level. But
  `slam_try` and `grand_try` are placeholders (combined HCP 31 and 35),
  and partner's losers, controls and quick tricks aren't tracked. So
  every rule re-derives its judgment from HCP thresholds.

### 5.2 The end-state target (Rick, 2026-12-05)

**Within 0.3 IMPs a board of BEN head to head (21GF-GIB, 10,000 Pavlicek
boards), at or above BBA in the Brill field, on any card.** We are at
−1.19 head to head and last of the regular robots in the field.

Why that and not "match BEN":
- **BEN's training made it smooth, not wise.** Its network learned GIB's
  auctions on BBO, and GIB is itself rules plus simulation. The millions
  of deals taught it GIB's system and style smoothly; its edge in
  judgment comes from its own simulation at close decisions. Our design
  (rules, card-driven primitives, simulation where it pays) is the same
  family as BEN's teacher.
- **Rule-based robots already compete with BEN in the field.** Brill is
  above it (+0.35 against +0.21 in our ranking), though helped by
  partnering itself. WBridge5 and BBA are within noise of BEN on Bob's
  Bidding ranking (+0.03 and +0.02 against +0.08). Rusty's gap is to the
  rule-based robots, not to neural networks.
- **Networks keep an edge** in smooth judgment across common auctions,
  in the competitive long tail, and in putting all their capacity into
  one system. Rusty has to play any card and explain itself.
- **Our substitute for training is fitting.** The primitives' few
  parameters can be fitted on millions of solved deals (Pavlicek's 10
  million, bridge_deals_db's 968,000), as the doubling chance was. These
  are small, explainable, card-independent models, not a network.

Estimated path, head to head:
- after Phases A–C done well, about −0.3 to −0.5, roughly where we'd
  guess BBA and WBridge5 stand (not measured yet);
- with good simulation in competition and slam, −0.2 to 0 is plausible;
- clearly beating BEN on its own system is unlikely, and not Rusty's
  purpose.

**Calibration measured (2026-12-05):** BBA, playing the same 21GF-GIB
card on the same 10,000 boards, scores **−0.466 IMPs a board** against
BEN (95% −0.550 .. −0.382; halves −0.470 / −0.461; MP 47.5%). Rusty (s8)
trails BBA by **0.727 a board** on the same deals (−0.844 .. −0.610).
The gap is mostly:
- competition: −3,079 IMPs;
- strain: −2,487;
- game: −1,600;
- slam: −936.

So a mature rule-based robot is about −0.5 head to head. Phases A–C aim
for that, and the target of −0.3 needs something beyond BBA's level.

In the field, BBA trails BEN by 0.28 cross-IMPs a board against 0.47
head to head (a ratio of about 0.6), while Rusty's ratio is 0.27. The
head-to-head-to-field factor isn't one number per robot, so forecasts
should come from Brill replays, not from that factor.

**Calibration runs:**
- BBA against BEN on the same 10,000 boards (running 2026-12-05);
- Brill against BEN, with Brill's Docker image (6, item 6).

They replace the guesses about where rule-based robots stand head to
head.

### 5.3 Rick's decisions (2026-12-05)

1. **Tuning is paused** for the foundation pass, accepting little IMP
   movement meanwhile.
2. **Robot styles become cards.** A Brill card and a BEN card do nothing
   but set card fields. They exist for our testing and contests, not for
   students to choose.
3. **No neural-network bidding.** A trained network plays one system:
   BEN knows GIB plus BBA keycard and can't "play my card". It has no
   variable 1NT range, no light doubles, no configurable number field.
4. **Simulation stays on the table** for judgment primitives. It samples
   the hidden hands from what our engine says the auction showed, which
   the card drives, and solves them double dummy. A 10-12 1NT changes
   the samples with no retraining.

### 5.4 The architecture

Card for what calls mean, rules for which calls exist, primitives (and simulation) for judgment: WORKFLOW 1. Every literal number in a rule becomes an agreement (card), judgment (primitive) or structure (stays).

### 5.5 Phase A: values to the card (a refactor; bidding must not change)


**Revised (Rick, 2026-12-05):** existing card fields first, and a private
tuning layer instead of hundreds of new shared fields.
1. The literals that duplicate existing fields read those fields: 164
   bounds on 14 fields, mostly the weak-two ranges in preempts.bid (a
   plays-my-card bug). A full cross-check is running.
2. A **tuning layer**: a common file holding every tuning value with
   today's literal as its default, plus one override file per robot
   profile (BEN, Brill, GIB, BBA), so adding a robot never changes another
   robot's file. Rules read the values like params. They are not in the
   shared card vocabulary, the editor, the `.bbsa` export or the shared
   naming, but they ship with the pack so the rules load. Style branches
   that differ only in numbers collapse into the profile files. A value
   graduates to a shared field only if players need it as an agreement.
3. The 3+-sites cut decides shared field versus tuning value.

All conversions are identical refactors, as below.

1. **Inventory.** List every literal strength threshold and every
   `style is` branch with module, file:line, the value, the kind, and
   the card field it maps to (existing, or new).
2. **Card fields.** Add the missing agreement fields to the pack's
   vocabulary, one pack PR per group (openings, responses, rebids,
   competitive, slam). Each field's default is today's literal value.
   Most won't map to `.bbsa`; they stay ours.
3. **Robot cards.** Rewrite `general.style=bba`/`gib` and Brill's
   treatments as named cards: `21GF-GIB`, a Brill card, a BEN card,
   BBA's card. Each sets fields and holds no rule branches. Retire each
   `style is` branch as its values reach the card.
4. **Verification, per PR, all exact:**
   - `bid test` passes;
   - the scenario compare is identical for every card;
   - the 100,000 random deals are identical;
   - the BEN check is identical (3 minutes with the answer cache).

   Any difference is a bug in the refactor, not a judgment.
5. **Expected result:** fewer rules, since style duplicates collapse;
   literal strength thresholds well under half of comparisons; style
   branches near zero.

This phase needs no bridge judgment, so it can run unattended under WORKFLOW 9.2.

### 5.6 Phase B: simulation for close calls, with the primitives (starts now, beside Phase A)

**Rick, 2026-12-05:** close calls (accept a game try, compete or pass,
double or bid on, 4M or 3NT, slam or not) are where the tuning effort
went and where it paid least. They should be decided by **simulation**,
built early, in parallel with the primitives study. Every threshold and
priority it replaces is rule complexity removed.

How simulation works (dealer3 scripts, the opponents' explanations, p, cost, limits, rollouts, triggers): TOOLS 4.

**Steps:**
1. **Script generator, offline.** From `explain-auction --json` at a
   position, write the dealer3 script: `predeal`, one condition per
   seat, `average` per candidate. Run it with dealer3 or `rbb deal run`.
   No engine change yet.
2. **Offline check on real decisions.** Collect the game, competitive,
   double, strain and slam decision points in the s8 BEN boards and the
   100k random deals. For each, compare what each method would have
   chosen, scored on the actual deal's DD result:
   - today's rule;
   - a range-based estimate (combined points, fit, losers);
   - simulation at N = 20, 50 and 100.

   Report by decision type: IMPs gained against today's rule, agreement
   with BEN's choice where BEN was in the same spot, the sampler's
   acceptance rate, and ms per decision. This sizes the gain before any
   rule changes.
3. **In the engine, engine first (Rick, 2026-12-06).** Build the
   simulator (`crates/sim`: the script from the review, dealer3's crates,
   bridge-solver, the referee, seeding by position, a budget in deals)
   and characterize and qualify it **before** finalizing any design that
   uses it: the decision-point and band design (rbb PR #110) stays a
   draft until then, and the families in step 4 wait for it.
   - **Characterization** (measured, reported, no pass mark): ms per
     decision by type, deals and threads, on the Mac and on the droplet
     (preview done 2026-12-06, sim-qualification.md); acceptance rate and how often the real
     hidden hands fit the sampler's conditions, by type; the sampled
     hands' HCP and length distributions against the real hands at the
     same positions; choice stability against a 500-deal reference by N
     (2d); the referee's predicted scores against real results where
     play is recorded (the Brill dailies, BEN tables): is it calibrated,
     by contract type?; behaviour at the edges (thin samples, contested
     auctions with conventional calls, opponents' explanations missing).
   - **Qualification** (pass marks set before the runs): determinism
     (same position, same answer, at 1 and N threads, on both machines);
     parity with the offline tools (`sim_script.py`, `ab_rescore.py`)
     on the B2 positions; identity with no decider attached; the
     time budget met on each live host at the chosen N (mark 4 per
     host: Brill on Thorvald's hosts, the browser; the droplet must not
     drive the design, Rick 2026-12-09/12-13); the referee's
     calibration within a stated error by contract type; sampler fit
     per decision type at or above a stated floor, or the type is not
     simulated live.
   - Only then is the design finalized (where to fire, bands, margins,
     rollouts), from what the characterization shows.
   - **The referee's real-play table** (Rick, 2026-12-06) ships built
     from our own robot play (CardBot or BEN self-play on the 100k
     deals, the Brill dailies' played tables), not from bridge_deals_db,
     for now; bridge_deals_db stays the internal check that the two
     agree. Integrating it later is low-risk (free open-source tool,
     scraped deals) and the table is replaceable, so this is caution, not
     a bar.
   - **Opponents bidding on** after our competitive call is not only a
     bias to correct: it often pushes them too high, where we double.
     Rollouts should model it as a gain as well as a cost.
4. **One family end to end: competing with a known fit first, then the
   game decision (Rick, 2026-12-06).** The B2 offline check (review
   2026-12-06-sim-offline-check) found the gains there: competitive +0.86
   IMPs a decision, game +0.62, halves agreeing; penalty doubles +0.47 not
   proven, so doubles stay on their DD-tuned static rules for now (the
   sacrifice and part-score studies). The family's thresholds become band
   edges (5.7a, "Bands"): outside the band the rule decides, inside it the
   decision point does.
   It's judged by the adoption rule (WORKFLOW 5: Rusty before against
   after, double dummy; BEN is a development reference, not a gate, Rick
   2026-12-12) and a fall in the family's clause and priority counts.
   This order is where live simulation goes first; the order the
   primitives are built is 5.7's.

**2b. Low-level close calls (Rick, 2026-12-05):** whether to open, overcall or double when it's close. These are the biggest early-call losses against BEN: passes where BEN opens or overcalls (base:66, overcalls:500, about −1,400 IMPs on the s8 boards). They need rollouts (TOOLS 4).
- **How to test:** take the close opening, overcall and double decisions
  from the s8 boards and the 100k deals, choose by rollout simulation,
  then run the 100k with that choice in place (adoption rule,
  WORKFLOW 5).
- **Order:** step 2 covers the late decisions first, since they need no
  rollout. The rollout is step 2b. It can start as soon as the script
  generator works, because the rollouts reuse `rbb call --batch`.

**2d. Deals against quality (Rick, 2026-12-05):** for each decision
type, measure how often a small sample agrees with a large reference
run, and the IMPs lost when it doesn't (TOOLS 4). Types whose curve
reaches good quality within the online budget get live simulation, with
adaptive stopping. The rest (openings, overcalls, first responses) are
simulated offline at scale and distilled into primitives or card
values. The curve is cheap to measure for late decisions and needs
overnight runs for openings.

**2c. Fit the trigger (Rick, 2026-12-05):** simulate every decision of a type offline and fit when to simulate by IMPs per CPU second (TOOLS 4). Register the calibration (TOOLS 6.3): it goes stale when those rules, the card values they read, the opponents' explanation sources, the parser or the script generator change.

With Brill's Docker image (6, item 6), Brill's choices at the same decision points are one more reference.

### 5.7 Phase C: build the primitives, rewrite the hot families

**First primitive candidate: likely ranges (Rick, 2026-12-05).** Each
seat's likely HCP and lengths from fast generation, with no double
dummy (TOOLS 4). It feeds the other primitives, and rules use it where
partner still has a turn, replacing "what if partner has the top of the
range" hedging with the measured odds. It's cheap enough to build early
and to measure on its own (adoption rule, WORKFLOW 5).

1. Engine terms such as `we.game(x)`, `we.compete(x)`, `we.sacrifice(x)`
   (reading p), `we.penalty`, `we.best_strain`, `we.slam(x)`, with
   partner's losers, controls and quick tricks tracked where calls show
   them. Each gets a `rbb bid terms` entry and a CONTRACT.md line.
2. Rewrite the families in this order (Rick, 2026-12-13, from the rules
   complexity audit and the BEN judgment reference): **slam**
   (`we.slam`/`we.grand`, `worth`, the keycard asker), **game**
   (`we.game`), **preempts**, **penalty doubles** (`we.penalty`),
   **competing** (the `we.compete` ladder). Each rewrite replaces
   thresholds and priorities with one primitive call.
3. **Adopted by the adoption rule (WORKFLOW 5), plus complexity:** the family's clause and
   priority counts must fall. A migration that moves rule logic into a
   primitive is judged "no worse" (Rick, 2026-12-12): not significantly
   negative, and every changed call read and intended; real judgment
   moves are split out and measured on their own.

**Rulings for Phase C (Rick, 2026-12-12/13):**
- **Judgment in code, not rules.** Multi-factor judgment and table data
  belong in engine primitives that return a word; the rules read only
  the word. The rules complexity audit (pack bottom-review cf28117,
  2026-12-12) sorted its findings into judgment (four primitives absorb
  about 145) and definition (about 170, which stay in rules as named
  defines with card values; light openings stay a style setting).
- **One shared break-even** p* = L / (L + (1−c)·G) for all primitives,
  from scoring, vulnerability and c (partner's correction setting);
  each family keeps its own words (yes/ask/try/no, bid/try/stop,
  act/stop/double/defer, yes/no).
- **`strength` cuts** move to `we.game` family by family, not as one
  A/B over every site. The 12 fitted `hand_quality` tables and the
  `band` switches stay only in the bba profile.
- **Tables first, simulation where tables run out.** Slam odds come
  from the pre-solved 10M index bid with our rules per card variant
  (splinters on/off first), keeping the deals whose auction matches, so
  every denial ("not a splinter", "not 2♣") is enforced. Table keys are
  features of what the auction revealed (fit, shape class or exact,
  shortness located, keycards and controls shown, HCP band), not
  auction × card combinations. Relays and control auctions with
  uncertain coverage go to live simulation. Tables are the baseline on
  every host; live simulation is enabled per host, possibly by load.
- **BEN judgment reference** (TOOLS, measurement session): BEN-BEN bid
  once on area-stratified sets, compared with Rusty-Rusty per area, DD
  scored; a development tool, never a gate. First run (2026-12-13,
  9,000 boards, IMPs a board, Rusty minus BEN): slam −1.26, preempt
  −0.44, game −0.43, sacrifice −0.22, penalty −0.16, balance −0.10,
  compete −0.04.

**Status (2026-12-13):** slam is first, and its first pass is released
(rbb v0.24.0, rules 42): `we.slam`, `we.grand`, `worth`, the keycard
asker `we.keycards_assume_high` and the fit keycard table. Next for slam:
odds tables built by bidding the 10M index per card variant (keys are
features of what the auction revealed), then `we.game`.

**Status (2026-12-14):** a day of slam-entry work on the rules side,
driven by the Soloway measurements (5.11): fast arrival, raise slam
tries for responder and opener, the strong one-level route (responder's
NT slams, keycard over partner's limited game, the minor-fit keycard
route, the major-fit 4-level try), FSF/NMF continuations. On the
targeted sets the one-level judgment work alone is about +304 (17-24
responders), +64 (15-16), +99 (an unbiased pool), +226 (tripwire).
Findings for the primitives:
- No call on the one-level route shows responder's strength; after FSF
  opener still read 7-30 HCP. `likely_hcp` (#189) exposes the engine's
  realistic ends; a notrump slam primitive (`we.slam(N)`/`we.game(N)`,
  a DD table by combined HCP, longest suit and shape) is designed in
  #313's notes and would replace the literals 33/28/19.
- `minimum`/`maximum(tp)` (#183) replaced the fast-arrival cut exactly
  but lost as a slam-try gate (rbb #186 closed); `losers<=5` stays.
- Keycard hygiene and a values check before the "all suits controlled"
  ask changed nothing that gains; the queen-missing stop loses at DD
  (55% of those slams make) and waits for the DD→SD ruler.
- Captaincy becomes engine state (Rick 12-14; rbb #191, pack #317).
Still not started: the 10M-index odds tables and `we.game`.

**Build, then balance (Rick, 2026-12-14).** Holding each new primitive
to "no worse" against thresholds tuned without the others is circular:
a primitive's first version tends to come out neutral or slightly
negative until its neighbours exist (rbb #186 is the example). So the
rest of Phase C runs in two steps per family:
1. **Build.** A primitive that replaces existing logic lands as
   identity or "no worse" (the 12-12 migration ruling). New judgment it
   enables lands behind a tuning switch, off by default, measured and
   reported but not gating.
2. **Balance.** When a family's primitives all exist, its switches and
   thresholds are tuned together, DD tables first and simulation where
   the tables run out, and adopted as one family bundle on unbiased sets
   with halves.

Order: **`we.game` next** (slam, compete, penalty and sacrifice all
compare against game), then `we.compete`/`we.sacrifice`, `we.penalty`,
the preempt primitive, `we.best_strain`. Still owed in slam:
`we.slam(N)` (NT slams) and trick counting. Cross-cutting: grey level,
sensitivity, concealment. A primitive that will later ask the simulation
(B3 decision points, B4 competing with a known fit) gets a table-based
version first behind the same interface, so switching to simulation
doesn't touch the rules; simulation feeds the balance step, after sim
qualification.

**Explanation audit (Rick, 2026-12-05).** The same sampling checks what
our calls tell other robots and partner, per card (TOOLS 4, "Auditing").
It runs offline, never live for the opponents; our card carries the
basics and they draw their own inferences. It feeds Phase A (reading
gaps, card-dependent inferences) and the Brill seat's explanations. It's
cheap: seconds per auction.

### 5.7a The judgment pipeline (Rick, 2026-12-05)

**Why.** Conventions have a specification (a book, Brill's explanation,
BBA's behaviour), so closing them is finite work. Judgment has none,
only outcomes, and it is most of the remaining work (Rick's estimate:
about 80%). This is the standing method for it. Phases B and C are its
first passes; it continues after the foundation.

**The referee.** The best call is the one with the best expected score
given what is known. Simulation estimates it: deal hands consistent
with the auction (the shown conditions, the opponents' explanations,
likely ranges), score each candidate at double dummy plus the real-play
spread (actual − DD drawn from the expert table by level, DD margin and
strain, the same draw for every candidate; review
2026-12-06-declarer-vs-defence-dd, `probes/declarer-dd/ab_rescore.py`),
p-weighted for doubles (TOOLS 2.2, 4). Pure DD would undo decisions real
play supports: vulnerable games at 24 gain +2,355 per 100k at real play
and are neutral at DD (review 2026-12-06-game-thresholds-ab). Early calls need rollouts: our engine bids the
rest of the auction, the opponents by their card and explanations or
their field data. Double dummy is corrected where expert data shows it
misleads (the tip-off when doubled measured as none, 2026-12-05). The
BEN check, local Brill and the Brill dailies check that the referee is
not fooling us.

**Concealment, a later referee term (Rick, 2026-12-06).** The opening
lead is the defence's biggest DD loss (0.23 tricks a board, 19% of expert
leads; review 2026-12-06-declarer-vs-defence-dd), and some methods aim at
it: our modified Jacoby 2NT (opener's 3C shows a minimum with shape;
responder usually signs off in 4M, the leader learns only 5332 or not,
and a responder interested in slam asks with 3D, so nothing is given up)
against standard Jacoby, where opener shows a singleton whatever the
strength; Walsh 1D-1H-1NT, which does not deny four spades. Two
measurements, not yet scheduled:
1. **Expert data:** lead error rate and actual − DD by what the auction
   revealed (e.g. 1M-2NT-3x shortness against 1M-2NT-4M), at the same
   contract and DD margin. Indicative only: no system labels, and the
   hands differ between auction groups.
2. **Controlled test** once CardBot runs locally: the same deal, two
   auctions differing only in what they show, the robot's lead cost
   compared.
If either shows a real effect, the real-play spread gains an
information term (what the auction showed the leader), so the referee
can weigh a revealing call against a concealing one, and system choices
like these get a number.

**Roles.**
- Simulation is the referee and, where it is fast and stable enough
  (TOOLS 4, deals against quality), the live decision.
- Primitives are fast approximations of the referee, distilled offline,
  for decisions where live simulation is too slow or too noisy (mostly
  early calls).
- Primitives are small, transparent fitted models (like the doubling p
  model, `probes/doubling-p-model.json`) or tables. Not neural networks
  (5.3).
- Bot and expert comparisons are checks, not targets.

**Primitives first, simulation where they fall short (Rick, 2026-12-07).**
Engines that don't simulate have developed primitives as proxies for
it. Ours are tested offline against the referee in two ways:
1. **Random deals, solved by us,** each tried in all 4 rotations
   (one match per deal). The referee is exact here; this measures the
   primitive.
2. **Hand approximations on pre-solved deals:** our hand as a pattern
   (honours and suit lengths exact, spot cards free, suit-agnostic
   through relabeling), matched in the Pavlicek library (rehosting
   approved 2026-09-21, rpdd-library) or in curated sets of our own,
   with rotations off for curated sets. No solving, so it can run on
   the droplet; its cost against the exact-hand referee is measured
   first (sim-qualification.md §3, "Pre-solved deals").
The comparison shows how far primitives get, and which decisions really
need live simulation; only those get bands.

**The loop, one decision type at a time,** in order of IMP loss (today:
competition, strain, game, slam; 61% of the big swings start in calls
1-4):
1. **Collect** thousands of real instances: the 100k random deals, the
   BEN-match boards, local Brill matches, expert deals (internal only).
2. **Referee** each: simulation, or rollouts for early calls, scored
   on the actual deal and over samples.
3. **Mine features** (below): which features predict the referee's best
   answer. Thresholds are chosen on one half and checked on the other.
4. **Fit the primitive**, and the trigger for live simulation (2c).
5. **Integrate at one decision point** (Phase B step 3): the rules
   propose the candidate calls and their meanings; the decision point
   picks, inside the threshold's band (below). The priorities it
   replaces are deleted; the threshold stays as the band's centre.
6. **Adopt** by the adoption rule (WORKFLOW 5), plus a fall in the
   family's clause and priority counts. Register the calibration
   (TOOLS 6.3) so it goes stale when its inputs change.

**Bands (Rick, 2026-12-06).** A threshold is not deleted; it becomes the
centre of a band. Hands clearly outside the band follow the static rule
(fast, explainable, the fallback when time runs out); hands inside it go
to live simulation. The close calls that used to come to Rick as
questions (invite with 6 or not, double with a void or not, 3NT or 4M)
are the hands inside a band, so his rulings set the band and the scoring
policy, not the threshold. Rules:
- **Only calls whose meaning admits the hand.** Simulation chooses among
  the candidates the rules offer for this hand; partner reads the call by
  the same rule, so no reader/bidder mismatch (review
  2026-12-06-readings-competitive).
- **Meanings stay rulings.** What a call shows (an opening, a convention)
  is system, decided by Rick and the card, never by simulation.
- **Band width is measured, not guessed.** From the offline referee runs
  (steps 2-4): widen while the hands at the edge still gain from
  simulation at IMPs per CPU second (2c), stop where the rule and the
  referee agree on nearly every hand.
- **Only where simulation wins.** A family gets a band only after its
  decision point beats the static rule by the adoption rule; until then
  the threshold decides alone.
- **Seeded by position,** so the same hand and auction give the same call.

The DD feature studies of doubles (TOOLS 4, "Setting a condition on a
double"; the sacrifice double 2026-12-05) are this loop in small. B2
is steps 1-3 across five late-decision types. B4 (competing with a known
fit, then the game decision) is the first type to complete it.

**Finding the features: not a fixed list (Rick, 2026-12-05).** A
hand-made menu (HCP, controls, losers, fit, shortness) will miss
things, and Brill's list helps but may not be complete either. So
features are discovered, and the gaps are measured:
- **Generated, not listed.** Features are built from parts: per suit
  (length, each honour A K Q J T, the 9), per location (trumps,
  partner's suits, the opponents' suits, unbid suits), per relation
  (fit length, honours in partner's long suit, values opposite known
  shortness, wasted values in their suit, misfit), and per auction
  (known ranges, likely ranges, who is limited, vulnerability,
  scoring). Thousands of combinations are generated automatically, and
  a sparse fit keeps the few that carry weight. Classic counts
  (controls, quick tricks, losers) come out as special cases.
- **A ceiling.** The referee sees whole hands, so the most any feature
  set can reach is known. For each decision type, report the fitted
  model's agreement with the referee and the IMPs it loses to it. The
  gap is the value of the features still missing. When it is small,
  stop looking.
- **Residuals.** The decisions where the model and the referee
  disagree most are grouped and looked at, by Rick where judgment
  helps. A shared trait among them is a candidate feature.
- **Single-card probes.** `rbb grid` surveys and morphs (every
  single-card exchange) run against the referee show what it responds
  to: a queen moved into partner's suit, a ten in trumps. Against BBA
  the same probes show what BBA responds to, through its outputs only
  (clean room).
- **Sources for candidates:** Brill's list; Edward's public BBA GitHub
  issues (stated valuation fixes); published evaluation studies
  (Kaplan-Rubens, Zar, losing-trick variants, double-dummy studies of
  honour values); GIB's tree; Rick. Each is a candidate, kept only if
  it closes part of the ceiling gap.

**Where it can fail.** Double dummy misjudges real play in some
decision types; rollouts are only as good as our continuations; some
choices (tempo, matchpoint psychology) resist modelling. The BEN and
Brill matches and the expert data are how we notice. A decision type
whose ceiling gap stays large is reported, not forced.

### 5.8 Phase D: robot cards by settings alone

Tune the Brill card and the BEN card (aggression, light openings and
overcalls, preempt floors, p) as settings only. Judge each against BEN
and against a local Brill field: Rusty as South beside three Brills,
against BEN, BBA or Brill in that seat on the same 10,000 deals, once
the Brill image is available. The questions about style ("open light
like BEN?") become card settings, not rule changes.

### 5.9 Who does what

- **The main session** (pack and engine):
  - Phase A's card-field PRs and rule conversions;
  - Phase B steps 3-4: the decision point in the engine and the first
    family;
  - Phase C's primitives and rewrites.
- **The measurement session:**
  - the complexity tool;
  - Phase A's identity checks;
  - Phase B steps 1-2: the dealer3 script generator and the offline
    check;
  - BEN and local-Brill checks, and the BEN record;
  - this file.

### 5.10 Parked and after the foundation

- **Parked branches:**
  - `open-fourth-4m` (36099b5): natural 4C/4D without Namyats. +85 on
    100k, halves split. Rick's call.
  - `overcalls-1m` (b4ed321): vulnerable weak jump overcalls over a
    major. +54 on 100k, post hoc. Needs a BEN check.
- **After the foundation:**
  - the opening side against interference;
  - ~~p in the yardstick~~: done 2026-12-05 (`errors_diff.py --p-model`, the verdict p-weighted);
  - the Brill partnership (`brill_probe.py` refreshed);
  - measuring the scoring-dependent rules at MP.
- **Release:** whether to release the finished bottom work now (+0.14
  against BEN, forecast about +0.04 in the field) or after Phase A is
  Rick's call (6, item 3). Phase A's refactor starts from
  `bottom-review` either way.

### 5.11 Rulings of 2026-12-14

- **Jump shifts:** Soloway is an available convention, not the 2/1
  default. 21GF-DEFAULT plays weak jump shifts; strong hands go through
  the one level with NMF, FSF and 2-over-1. 21GF-GIB keeps Soloway
  (JSON only; the .bbsa files stay BBA's byte for byte). A plain 15-16
  jump below Soloway's floor was rejected. Pushed although strong
  hands measure about −0.1 a board: the loss is judgment on the
  one-level route, which the strong jump masked.
- **A convention's own follow-ups outrank generic rules** in its
  auctions (Soloway leaked through generic 2/1 lines). Checked by
  `probes/tools/conv_priority_sweep.py`; a CI tripwire follows (#303).
- **Floor, not width:** splinters are read by their floor (+138 on the
  splinter scenarios); other conventions' caps mostly don't matter.
- **The −0.1 a board line is per changed board.**
- **Captaincy is auction state:** the partner of the first hand to
  limit; uncertain with two unlimited hands. A limited hand never
  initiates a slam move, but may ask keycard once the captain has
  started control bids.
- **System choices:** follow GIB's tree on 21GF-GIB, keep ours on
  21GF-DEFAULT. Super-accepts by doubleton (Rick's scheme) and
  retransfer sign-offs are the default; fast arrival in 2/1; strong 2C
  forces one round; 2C (overcall): X = bust, pass = GF waiting;
  non-serious 3NT stays off on DEFAULT (neutral) and is dropped after a
  limit raise.
- **Announcements (ACBL):** transfers announce the suit shown
  ("Hearts", "Clubs"), Texas included; the relay minor transfer stays
  an alert.
- **Phase C runs build-then-balance** (5.7): primitives land as identity
  or behind off switches; each family is tuned and adopted as a bundle
  once complete; `we.game` next.
- **Rowberg treatment** for Mini-Roman 2D, a card setting (default off);
  the short-suit slam-interest rebid is left out.

## 6. Open for Rick now

1. ~~Standing permissions~~: approved 2026-12-05 (WORKFLOW 9.2).
2. ~~The adoption rule~~: approved 2026-12-05, with style changes as robot-card settings (WORKFLOW 5).
3. ~~Release~~: approved 2026-12-05: release now, after a Brill replay check. The vulnerable preempt floor becomes a card setting (default off, on for the Brill, BEN and 21GF-GIB cards); overcalls-1m V4 likewise if its BEN check holds.
4. ~~The doubling error~~: decided 2026-12-05. It keeps option A, the full gap. The verdict moves to the p-weighted contract side now (robot-mean profile by default, brill for Brill-seat decisions), with the p = 1 figure printed beside it for a few weeks. Done the same day: `errors_diff.py --p-model PROFILE` (`one` for the old figure), also in `self_ab.py` and `conv_ab.py`.
5. ~~Merge `ben-checkpoint`~~: done 2026-12-05 (e03bd0d: the tools, the answer cache, the record and these docs).
6. ~~Brill's Docker image~~ (asked for in Rick's reply to Thorvald, 2026-12-05): Thorvald offers it for our own testing
   (`ghcr.io/thorvaldaagaard/brill`, private; his RobotDockerImages.md,
   2026-12-03). It needs your GitHub user name sent to him, and it pairs
   with the Rusty image you offered him.
7. ~~The foundation plan (5.2 to 5.9)~~: approved 2026-12-05; Phase A and B start.
8. ~~The results registry (TOOLS 6.3)~~: approved 2026-12-05; the tool is built in Phase B.
9. ~~The CPU ledger and the watchdog~~: approved and live 2026-12-05 (TOOLS 6.1-6.2, WORKFLOW 6-7):
   - a cpu-gate change (a ledger line per job);
   - a launchd watchdog with Pushover, like `brill-daily`;
   - scheduled check-ins for delegated jobs.
10. ~~Testing scope and BEN's role~~: decided 2026-12-12 (WORKFLOW 5). Narrow
    changes are measured on ~2,000 selected deals, not hours-long random
    runs; BEN is a development reference, not an adoption gate.
11. ~~Phase C order and the audit questions~~: decided 2026-12-13 (5.7).
12. ~~Where live simulation runs~~: decided 2026-12-13. The droplet must
    not drive the simulation design (its users are some Bridge-Classroom
    tables). It may still simulate where refined performance tests after
    qualification allow, possibly by processor load. The Brill dailies
    run on Thorvald's hosts.
13. ~~The next release~~: released 2026-12-15 (release D, section 3).
14. **Seat #24**, explanations in Thorvald's standard
    (`RUSTY_EXPLANATIONS`): its own release, needs Rick's go and
    Thorvald's confirmation.
15. ~~rbb #191~~: captaincy released in D (rules 46).
16. ~~Old PRs~~: triaged 12-14 (merged #138 #132 #115, cc #173; closed pack #166, seat #2; #110 and #242 stay drafts).
