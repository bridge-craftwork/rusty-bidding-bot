# Finishing KK Relay: the end of the relay

2026-12-18. Design; section 3.1 is built (PR 2: docs/TRICK-COUNTER.md section 15), the rest is not. Sections 8 and 9 (Rick's rulings) replace the limits in 3.3 and 3.4. Builds on
`docs/kk-relay-design.md` (cited as "design n"). Book citations are chapter and
page only.

**Short version.** The relay itself works. What fails is the contract chosen when
it stops: the asker bids six whenever no more than one keycard is missing, without
asking whether twelve tricks are likely, and he almost never plays 3NT. Choosing the
contract by expected score at the moment the control count is known is worth about
+1,500 IMPs on the 2,000 boards and halves the failing contracts. Everything
else measured is small beside it.

How each fact was established is marked: **[run]** measured or run for this note;
**[read]** from the rules, engine source, design or book.

## 0. Evidence and its limits

- Boards [run]: the four SCS_1C files (2,000 boards), our auctions with
  Standard-Modern-Precision-KK against 21GF-DEFAULT, rbb v0.30.0. The asker places a
  contract on **873**; all figures below are for those unless marked. A fifth
  file (SCS16, 500 boards, 311 positions) is the check set.
- "Better contract" means: 40 deals for partner and the opponents, consistent with the
  exact shape and the control count shown, solved double dummy; the contract with the best mean
  IMPs was then scored on the **real** board. So the gains are real-board results
  of a choice made without seeing partner's hand.
- Limits: double dummy, undoubled, 3NT's lead advantage not modelled. The boards are scenario deals (a strong club
  facing a positive), not random ones: they rank the work, they do not predict
  IMPs per board in general. The deals ignore the denial answers, so they say nothing on
  grands.

## 1. Where the auctions finish badly [run]

Total against par on the 873: **-5,504 IMPs** (BBA on the same boards: 531 better
than us). Final contracts: six of a suit 297 made / 137 down, 6NT 28 / 72, seven 56 / 28,
five of a minor 77 / 38, 3NT on **4** boards.

| Cause | Boards | Against par | Better contract gains |
|---|---|---|---|
| **KK ending faults** | | | |
| A. Slam bid with no 8-card fit (6NT), game was the better bet | 80 | -864 | **+524** |
| B. Slam bid with a fit, game was the better bet | 115 | -932 | **+370** |
| C. 3NT was best; played a suit or 4NT/5NT | 80 | -428 | **+259** |
| D. Game bid, slam was the better bet | 30 | -304 | +192 |
| E. Right strain, a level too high (5M for 4M) | 32 | -249 | +167 |
| F. Right level, wrong strain (27 game, 61 slam) | 88 | -571 | +120 |
| **Not ending faults** | | | |
| G. Same contract as the simulation's, failed | 65 | -771 | +43 |
| H. Same contract, made; par was higher (mostly a grand only double dummy finds) | 299 | -958 | -34 |
| I. Grand bid: 56 made, 28 down | 84 | -427 | net **+357 ahead** of playing six |

- **Root of A and B**: the rules that bid six test keycards only. 6NT with no fit asks for
  three of the four aces and no strength; a suit six asks for four keycards.
  `we.slam` is read only when the keycards are still open. [read]
- **C and E have two halves.** On 44 of the 80 boards in C the answer to the control ask had already passed
  3NT; those need a sign-off *before* the ask. On the 32 boards in E, 28 had no way
  back; on 23 boards the right game was itself the next relay (4H 17, 4S 6), as with
  spades after a 4H answer.
- **Grands are not the problem.** Keep the 12-17 rules for going on.

### What each remedy is worth [run]

IMPs against today, real boards. SE is for the difference from the row above it.

| Policy | 2,000 | SCS16 | Contracts failing | 4NT/5M/5NT | 3NT |
|---|---|---|---|---|---|
| Today | 0 | 0 | 305 | 42 | 4 |
| 1. Best contract once the count is known (grands as today) | **+1,496** (SE 193) | **+445** (SE 122) | 157 | 68 | 96 |
| 2. And sign off before the control ask when clearly better (1 IMP), teller may override | +1,607 (+103, SE 65) | +522 (+102, SE 45) | 143 | 35 | 152 |
| 2b. The same without overrides | +1,468 | +477 | 136 | 32 | 171 |

- Step 1 is the finish; it turns -531 against BBA into about +1,000.
- Step 2 is a modest gain in IMPs (about 1.6 and 2.3 SE) but halves the
  contracts step 1 leaves stranded above game (68 to 35), which is what a visitor notices.
- **The override is part of step 2**: signing off freely without it loses 366 IMPs
  against step 1 alone, because the teller may hold a maximum.
- **The trick counter can make this choice.** I ran it on the same positions (20 partner
  hands x 10 layouts): +1,354 on the 2,000 where the DD choice gets 1,496; +429 of
  445 on SCS16. Its slam chance is close to double dummy on average (suits 0.573
  against 0.549, notrump 0.303 against 0.294).

## 2. Inventory

Counts are of the 873; best-on counts for the sign-offs come from the simulation and run high (see the last section). "Finished" = in the definition recommended in section 2.1.

| Item | State | What a user sees | How often | Finished? |
|---|---|---|---|---|
| Contract by expected score (strain, level, 3NT) | not built; keycard tests | hopeless slams, odd games | about 425 boards (A-F) | **yes** |
| 3NT to play (p. 189) | only with two aces missing, after the count | a flat minimum relays past 3NT | best on 179 positions at the shape | **yes** |
| 4D puppet to 4H (p. 189) | not built; 4D is read as a natural bid [run] | no 4M sign-off before the ask | best on 156 | **yes** |
| Teller's override of a sign-off (pp. 200-205) | not built; he always passes [run] | a maximum passes 3NT | 173 tellers qualify; 84 of the sign-offs above | **yes**, with the two above |
| The right game is the next relay | by design impossible | 5S where 4S was wanted | 23 | **yes**, by not asking |
| 7-4-1-1 after the reserved 4C | **bug**: no control ask; falls to generic rules (5NT, or 4NT keycard) [run] | a nonsense tail | 0 here, 2 on SCS16 | **yes** |
| A double during the relay | **bug**: ends the relay, except over the control ask [run] | passes or bids a fake suit; 4H doubled is passed out | 1 in all five files | **yes** (section 5) |
| Responses over 1C doubled or 1D (p. 610) | SMP's are used, not KK's [run] | the system vanishes over a double | 0 here | **yes** |
| Grey shown at the decision | engine only | the demo cannot show it | every board | **yes** |
| Reading check (design 7.2) | not built | a wrong inference, unseen | unknown | **yes**, as a check |
| Natural slam tries 4H-5D and acceptance (pp. 195-199) | not built | nothing missing | clearly best on about 12 of 1,043 positions | later |
| Mulberry variant (pp. 196-198) | `mulberry` is **on** in the card and read by no rule | the card claims it | room on 549 | later; set the default **off** now |
| Weak relay (pp. 318-323) | treatment read by no rule | nothing | room on 284; clearly best on about 2 of 1,043 | later (the book lets it wait) |
| `super_positive` at the end of the shape | built for the immediate calls; off | nothing | 167 unbalanced tellers | later |
| `room_check` | built; off | nothing | - | **retire**: section 3.3 replaces it |
| `slide_over_1h`, `solid_suit`, `jack_scan` | read by no rule | nothing | - | later; `jack_scan` is already inherent |
| Grammy, Two-to-Go | card switch only | switching it on does nothing | - | next project, same endings |

### 2.1 Recommended definition of finished

> On any board where a strong club meets a positive, the auction ends in a contract a
> sensible player could defend from what the asker knew; every call has a correct
> explanation; an opponent's double does not break it; and the page shows how close the final
> decision was.

In scope: every **yes** above. Acceptance: at least +1,200 IMPs against today on the 2,000,
the same sign on SCS16, no rule outside the relay bidding during an uninterrupted relay,
and no reading failure.

## 3. Design of the endings

### 3.1 The counter must see what the relay showed (engine, first)

Today the counter receives partner's lengths, HCP, points and keycard count; the
**placed honours are dropped** in `Ctx::slam_ranges`, and `sample_partner` rejects
at most 400 tries [read]. After exact lengths and, say, five controls, that is too weak.

- `SlamRanges` carries the whole `HandRanges` (with its honour set) instead of rebuilding it.
- New sampler for **exact lengths**: list the honour holdings (A K Q J by suit) allowed by the
  set, the HCP band, the keycards and the controls; weight each by the number of ways to
  fill the remaining cards (product over suits of C(unseen spots, length - honours)); draw by weight; fill
  the spots at random. No rejection, uniform over legal hands. With lengths not exact, today's path.
- The count returns tricks for **every strain with a 7-card fit or better, and notrump, on the same
  layouts**. Notrump is already counted this way for the menu.
- Identity: no change while `tuning.slam.odds = table`. The relay uses the counter through
  its own term, so the global default stays as ruled.

### 3.2 One new term: `we.place(<call>)` (rule language 12)

True when, of all contracts the caller can place **now**, the one this call leaves the side in
has the best expected score.

- **Inputs**: the caller's hand; partner's `HandRanges`; vulnerability and scoring; the auction;
  the list of calls that are *not* available as a placement.
- **Candidates**: 3NT, 4NT, 5NT, 6NT, 7NT; 4M-7M; 5m-7m, in strains with a 7-card fit or better.
  `P` is the contract of partner's last call. A candidate is
  available if it is above the last call and is not the next relay step (the `steps_over` logic
  `relay.room` already has). An optional second argument adds a track's own sign-offs:
  `we.place(4S, 4H 4S)`. That is design 11.4's E8, so Grammy needs nothing further.
- **Score**: the existing menu value (`slam::menu`: actual score, failing contracts
  doubled with the fitted chance), as mean IMPs against the cheapest available game on the same layouts.
- **Grands**: seven is offered only where the 12-17 conditions (`kk_grand_keys`) hold; those stay in the rules.
- **Ties**: within `tuning.slam.kk_relay.place_tie` (0.3 IMP): a major, then notrump, then a
  minor; then the lower level. This keeps the ruling that equal fits prefer the major.
- **Unknown**: if partner's lengths are not exact, or fewer than 10 hands fit, the term is
  *unknown*. For a reader it is always unknown, so it never excludes a hand and changes no reading.
- **Cost**: one count per decision, memoised on the position, shared by every rule. From the
  counter's recorded 25-50 ms a strain, expect 0.1-0.2 s native once per relay auction and two to three times that in
  the browser. Measure it in PR 2; if too slow, use 100 layouts.

### 3.3 Whether to ask at all: `we.ask_gain`

`we.ask_gain` (a number, IMPs) = value of making the next relay, minus value of the best placement now.

- Split the same layouts by `relay.answer` (the engine already computes the answer for a
  sampled hand). For each answer take the best placement still available after it; average by share.
- It contains the Death Response check (pp. 193-194, 226), the case of the game that is the next
  relay, and the book's advice not to ask when the answer cannot help (p. 379). It replaces `relay.room(game)`.
- **Small groups flatter the best of many**: choose each group's contract on half the layouts and score it
  on the other half, both ways round. Without exact lengths: unknown.
- **Where it is used**: only *before the control ask*. The ask is made unless the best
  placement beats it by `tuning.slam.kk_relay.signoff_margin` (1.0 IMP; measured above at 0 to 2,
  all positive, best at 0.5-1).
- **After the count the 12-17 ruling stands unchanged**: relay on while a grand is possible and there is room.
  The data support it: placing at the count beat going on for lower targets.

### 3.4 The asker's rules (`kk-relay-asker.bid`)

About 50 placement rules, one per strain, level and reason, become one per call.

`when me.opened, <not overcalled>, partner.relay.ready`, **before the count**
(`!partner.relay.counted`, no ask outstanding):

| Call | Condition | Partner reads | Priority |
|---|---|---|---|
| `3N` | `we.place(3N)`, `we.ask_gain <= -margin` | to play; he may override (3.5) | 8 |
| `4D`, if his last call is 3NT or lower | `we.place(4H)` or `we.place(4S)` or `we.place(5m)`, same gain test | puppet to 4H; `sets relay=puppet` | 8 |
| `4H 4S 5C 5D`, if his last call is above 3NT | `we.place(call)`, same gain test | to play (p. 189) | 8 |
| `P` | `we.place(P)`, same gain test | - | 8 |
| next step | otherwise | control ask, as now | 6 |

After the puppet and 4H: pass, or bid 4S, 5C or 5D as `we.place` says; to play, priority 9. While
the puppet is available the asker never bids 4H-5D directly: the book gives those calls to the slam tries.

**After the count** (an answer, a zoom or an override), not relaying on:

| Call | Condition | Partner reads | Priority |
|---|---|---|---|
| `P` | `we.place(P)`, `maybe !kk_relay_on` | - | 10 |
| any contract from 3NT to 6NT | `we.place(call)`, `maybe !kk_relay_on` | to play, `sets ask=signoff` | 9 |
| next step | `kk_relay_on` | denial ask, as now | 6 |
| grands | the 12-17 rules | to play | 9, as now |

- `kk_relay_on` keeps its grand conditions. Its no-fit branch goes on merely because
  6NT has room; change it to need a possible grand too (`kk_nt_keys`). Question 1.
- The 4D puppet is not used after the control ask, though the book allows it while the last answer is at the
  three level (pp. 225-228): with no slam tries built, a direct 4H or 4S is unambiguous, and `we.place` chooses among what is left.
- The priority-1 "last resort" rules stay, for when the term is unknown.
- Alerts come from the rules, with the reason: *to play; slam is about 24%*. The engine
  supplies the percentage only (section 4).
- Sign-offs must not change how we **read** a foreign partner: check the BBA replay once before release.

### 3.5 The teller over a sign-off (`kk-relay-eol.bid`, pp. 200-205)

| Teller | Over 3NT | Over 4D |
|---|---|---|
| balanced, 9-14 | pass | 4H |
| balanced, 15 or more | count from 4C = 4 controls | count from 4S = 4 controls |
| unbalanced, 4 controls and 13+ HCP, or 5+ controls | the same | the same (the book leaves it to judgement; we always do it) |
| all others | pass | 4H |

- Priority 10, above the generic pass. `shows relay.controls = n` sets the count, so the asker lands in the
  after-the-count table with no new rules.
- No override over a sign-off at 4S or above, after the puppet has been completed, or after the control
  ask (pp. 225-228: nearly absolute; the exception rests on inference and is left out).
- On by default with the sign-offs; separate from the `super_positive` treatment for immediate calls.
- **To confirm while building**: that a sign-off leaves `partner.relay.ready` set for the asker's next turn. I have not tested it.

### 3.6 Test cases (our own hands)

Spade teller 5-3-3-2 = `1C P 1H P 1S P 2S P 2N P 3D P`; the control ask is 3H. Chances: 200 deals, DD. [run]

| # | Asker | Auction continues | Today | Chances | Expect |
|---|---|---|---|---|---|
| 1 | KQ4.KQ7.AQ52.K83 | (shape) | 3H ask | 3N 98%, 4S 97%, 6S 33% | sign-off: 3N or 4D |
| 2 | same | 3H P 4C P (4 controls) | **6S** | 4S 96%, 6S **24%** | 4S |
| 3 | same | 3H P 3N P (3 controls) | 4S | 3N 100%, 4S 93%, 6S 0% | P |
| 4 | K5.AQJ6.KQJ4.A82 | 3H P 3N P | 4C relay | 3N 98%, 6N 29% | P (question 1) |
| 5 | same | 3H P 4D P (5 controls) | 4H relay | 4N 100%, 6N 82%, 6S 74% | 6N |
| 6 | K5.KQJ6.KQJ4.A82 | 3H P 4C P | 4D relay | 4N 81%, 4S 78%, 6N 10% | 4N or 4S, never six |
| 7 | AQ4.AK7.AQ52.K83 | 3H P 4C P | 4D relay | 6N 98%, 6S 98% | still relays (grand possible) |
| 8 | AQ75.KJ4.KQ5.K92 | `1C P 2C P 2D P 3H P` (3=3=6=1) | 3S ask | 3N 88%, 5D 90%, 6D 44% | near tie: whatever `ask_gain` says; do not pin |

Teller cases: KQ852.A54.J63.82 over `... 3D P 3N P` passes and over `4D P` bids 4H (today **4S**);
AKJ85.A54.A63.82 (7 controls) over 3N bids 4S (today **passes**), and over 4D bids 5D.
7-4-1-1: after `1C P 1H P 1S P 1N P 2C P 2H P 2S P 3C P 3D P 4C P`, AQ5.A4.KQ53.KQ62 bids
4D, control ask (today 4NT); AJ54.KQJ7653.2.4 then answers 4S, three controls.

### 3.7 Grammy and Two-to-Go

Both use 3.1-3.4 as they are: the asker is the responder, and the tables do not depend on the seat. Grammy
passes its extra sign-offs as the second argument (p. 601). No 3.5: their opener is limited.

## 4. Grey level at the end of the relay

**Exists** [read; run on one file, 254 relay boards]: each seat's grey in shape and honours, and a
grey for game, slam and grand decisions, in `explain-auction` and `bid-pbn --json --grey`. At the
asker's last decision partner averages shape 0, honours 63, whole 35: shape fully known, honours
half known. A good demo picture.

**Missing**

1. The *decision* grey is wrong for this moment. It asks whether combined points reach a threshold, not
   whether slam makes; no strain; the grand version needs an agreed suit, which a
   relay never has; and on 42 of the 254 boards no decision was listed at all.
2. It is not in `call --json`, the WASM API or any page; the workbench passes `grey: false`.

**Build**: `we.place` already holds the answer. Record with each placement, from the same layouts:

- `best`, `next`, and `margin` in IMPs between them;
- `p_make` for each, and `p_right`, the share of layouts where `best` beats `next`;
- `grey` = the entropy of `p_right`, 0-100, the scale in use.

The margin is an honest measure of difficulty [run]:

| Counter's margin (IMPs) | Positions | Agrees with 40-deal DD | Mean cost |
|---|---|---|---|
| under 0.5 | 119 | 39% | 1.3 |
| 0.5-1 | 117 | 57% | 0.9 |
| 1-2 | 193 | 74% | 0.4 |
| 2-4 | 301 | 81% | 0.35 |
| over 4 | 436 | 97% | 0.05 |

Shown on the page as, for example: *4S 96%, 6S 24%: clear*, or *close: 3NT by 0.4 IMP*. A margin under 1
(a fifth of positions) is the natural trigger for a live simulation later. That needs `rbb sim`'s script
to include the honour and control conditions it drops today; not part of finishing.

## 5. Interference

Design 4.4 and ruling 4 stand: a double is ignored, a bid ends the relay. The book covers only the 1C
opening (p. 610). **The bid half works; the double half mostly does not** [run]:

| Position | Today | Wanted |
|---|---|---|
| Control ask doubled | teller answers correctly | same |
| Shape relay or shape answer doubled | natural bid | relay continues |
| Last shape answer doubled | natural 4C | control ask |
| Control answer doubled | **passes** 4H doubled | places the contract |
| Opponents bid | natural; penalty double of their 4S | same |
| 1C doubled, or 1D overcall | SMP responses | KK responses, 1H and up unchanged (p. 610) |

- **Cause**: `they.bid` also counts a double, and the generated shape contexts spell out the opponents' passes.
- **Fix, pack only.** In the asker file, `!(maybe they.level >= 1)` for `!they.bid`. I tried this on a scratch
  copy: the control ask and the placement then come through the double, the undoubled auction is unchanged, and
  4S over them is still doubled. In the generator, emit `(P)|(X)` for the opponents' calls. Not tried.
- **Entry**: allow a double or 1D after 1C in the response rules. SMP uses double, 1D and pass over 1D in
  its own way; KK's 1H and up replace only the positives.
- Redouble by either of us stays undefined.

Rare here (1 double during 1,184 relays, no overcall), but a visitor who doubles will see it at once.

## 6. Build order

Claude hours, wall clock including builds, tests and measurement, not CI queues or release. **Basis**: the recorded
PR times of this week's comparable pairs: language 10 with jacks about 2 h, E1 (engine and pack) about
3 h, E4-E6 about 2.5 h, language 11 with the scheme data about 3.5 h, pack-only fixes 0.3-2 h. Approximate.

| PR | Contents | Where | Check | Hours |
|---|---|---|---|---|
| 1 | Doubles ignored; 1C-X and 1C-1D; 7-4-1-1 control ask; `mulberry` default off | pack | `bid test`; section 5 table as tests; generator `--check`; undoubled auctions identical on the 2,000 | 1-1.5 |
| 2 | Honour set to the counter, exact sampler, all strains on one set of layouts; timing | engine | identity with the table; sampler against full enumeration on small cases | 2-2.5 |
| 3 | `we.place`, `we.ask_gain`, rule language 12, the decision record of section 4 | engine | unit tests; unknown for readers; identity on all scenarios | 2.5-3.5 |
| 4 | Placement after the count; retire the 50 rules and `room_check` | pack | cases 2-7; the 2,000 and SCS16: **at least +1,200** and positive; grands unchanged | 1.5-2 |
| 5 | 3NT, 4D puppet, overrides | pack | case 1, teller cases; not worse than PR 4 on both sets; fewer stranded games | 1.5-2 |
| 6 | Decision grey in `call --json`, WASM and the auction page | engine, web | contract test; one board by eye | 1.5-2 |
| 7 | Reading check over the 2,000 (teller's real hand always admitted); BBA replay; notes | engine tool, notes | zero failures | 1-1.5 |
| | **Total** | | | **11-15** |

- **Step 7, done 2026-12-19**: `bid-pbn --check-readings` on 4,000 deals at both scorings. Not zero at first:
  four faults, fixed in the pack (two calls at the edge of the relay, the passed hand, and the asker's rules
  running with no relay on). What is left: the shapes without an answer (19 deals) and generic competitive
  rules. Results and the foreign-partner check: the pack's kk-relay.notes.md.
- PR 1 is independent: it can start now. PRs 2 to 5 are in sequence. 6 can run beside 4.
- **PRs 1-4 are the point where it is fit to share** (7-9.5 h): about 95% of the measured gain.
- The run time of the 2,000 boards will rise with the counter; run them through the gate.
- Then Grammy and Two-to-Go. The design's 12-17 h predates the shared walker; I have not re-estimated it.
- No cheap interim fix is proposed. A strength floor on 6NT would gain about 450-500 IMPs, but that was tested with
  the *actual* combined HCP, which the asker does not know.

## 7. Questions for Rick

1. **Does "relay on while slam is possible" mean possible, or likely enough to matter?** Case 4: no fit,
   three controls, partner's answer is 3NT. 3NT is 98%, 6NT 29%. Today he relays on; the book warns against an ask
   that cannot help (p. 379) but gives no number. **Recommend**: after the count, go on only
   for a possible grand, and otherwise place the best contract, so he passes 3NT. It narrows your
   12-17 wording in the no-fit case, so it is yours to confirm.
2. **Is this the right line for "finished"?** It leaves out the slam tries, Mulberry and the weak relay. You scheduled
   the last two straight after the core (ruling 5, 12-16). **Recommend** leaving them out: together they were clearly best on
   about 14 of 1,043 positions. They matter for following the book completely, not for sensible endings.

Settled without asking:

- Override over 4D by an unbalanced maximum: the book leaves it to judgement (pp. 200-205); we always do it, since going without overrides lost IMPs on both sets at margin 0.
- Direct 4H-5D while the puppet is open: never bid until the slam tries exist (pp. 195-199).
- Strain: expected score, the major on ties (12-17 ruling); the 6NT-or-suit proxy (`nt_over_suit`) then has no use.
- Sign-off margin: 1 IMP, a tuning value.

## Checked by running, or only read

- **Run**: everything in section 1; the counter's choices; the margin table; today's calls in 3.6 and section 5; the asker half
  of the double fix and the 7-4-1-1 fix, on a scratch copy of the pack.
- **Estimated roughly**: the share of positions where the slam tries or weak relay are best (60 deals a position, so noisy; the same
  method overstated the value of early sign-offs, 0.6 IMP a board simulated against about 0.1 on the real boards).
- **Read only**: engine internals and cost, generator changes, the book. `we.place` and `we.ask_gain` are unbuilt: PR 4's +1,200
  is a target from the offline counter run, not a result.

## 8. Rick's ruling on question 1, 2026-12-18 (replaces the limits in 3.3 and 3.4)

The asker keeps relaying until he knows the right strain and level, but never goes past the
most likely contract looking for a less likely one (an 80% 3NT is not passed in search of a 20%
6H). So:

- The same test governs **every** ask after the shape, before and after the control count: make
  the next relay only when its expected value beats the best placement available now. It is not
  limited to a possible grand, and "room for six" alone is never a reason to go on.
- The value of asking counts, for each answer, the best contract still available **after** that
  answer, so losing 3NT or 4M on the way is charged to the ask.
- The 12-17 grand conditions still decide when seven may be bid.
- Build it as part of the existing family, not as a separate idea: `we.worth_ask`
  (PRIMITIVES 5.4) already compares asking with placing, but knows only the keycard ask in one
  trump suit. Extend it (or share its machinery) to any ask whose answers the engine can
  compute, all strains and notrump together. `we.place` is its companion.
- Measure against placing at the count with grands only (section 1, remedy 1) and report both.

## 9. Answers as data for every ask (Rick, 2026-12-18)

Slam tries, Mulberry and the weak relay wait until after "finished" (question 2: yes).

**Ruling.** How high partner's answer can go, and whether that passes the contract we most likely
want, is part of whether an ask is worth making. The meanings of the answers must not be coded into
the algorithm: they are given to it as data, so one algorithm serves 4NT keycard, Minorwood,
Redwood/Kickback, KK Relay and the keycard asks in the mini-roman treatment.

**Today there are three copies of this knowledge.** KK's answers are data (`kk-relay.scheme.toml`).
Keycard answers are written out in the rules of each ask. And the judgment has its own
approximations: `slam::ask_contract` (six when at most one keycard is missing, else five) and the
hand-written `kc_safe` define in `rkcb-1430.bid` (which minor-suit answers we can stand).

**Design.**
- An **answer scheme** is a pack file (the `*.scheme.toml` family): the ordered answers, each with
  what it shows (a set of keycard counts, the queen, a control count, a denial item). No calls are
  named, only steps, so the same 1430 scheme serves every start: the first step is the call above
  the ask, less any calls the ask steps over.
- The ask names its scheme, its trump and any calls that are not steps. Card settings (1430 or
  0314) choose the scheme.
- The algorithm, `we.worth_ask(<ask>)`: deal partner hands; find each hand's answer from the
  scheme; find the call that answer is; for each answer take the best contract still available
  above it; compare the mean with the best contract now. For clubs over 4NT, an answer above 5C
  counts as 5C lost, and is acceptable only when 6C (or another contract) is good after it.
- The scheme is the one source: the answering rules read it too (as KK's do, by step), so the
  asker's arithmetic and the teller's answers cannot disagree. Interference schemes (DOPI/ROPI)
  fit the same form later.
- Unknown (no scheme, partner too vague, too few hands): no value, and the rule's own gate decides.

**Order.** PR 3 builds the algorithm on the scheme interface, with KK as the first user, and proves
the interface with a 1430 scheme in unit tests (4NT, Minorwood and Kickback starts) without any pack
rule using it. After KK is finished: move 4NT, Minorwood, Kickback, then mini-roman to it, one PR
each, answers identical first, then replace `kc_safe` and `ask_contract`, measured by slam-site A/B.
An earlier `worth_ask` gate on the 1x-1M-4M sequence lost (rkcb-1430.notes.md) because the rules'
answers and the judgment's assumption differed; one shared scheme removes that cause.

## 10. PR 3 as built: `we.place` and `we.worth_ask` (design note, 2026-12-18)

Replaces 3.2 and 3.3 where they differ. One algorithm (`crates/engine/src/place.rs`) that knows
contracts, layouts and "the call partner's answer is"; it knows no convention.

**Terms** (rule language 12; hand terms, unknown to a reader, so a judged choice never changes how a
call is read).

| Term | True when |
|---|---|
| `we.place(<call>[, !<taken>...])` | of the contracts I can still play, the one this call leaves us in has the best expected score. `P`: the contract of our last bid |
| `we.worth_ask(<word>[, <call>[, <trump>[, <stepped over>...]]][, !<taken>...])` | asking partner the question `<word>` is worth more than the best contract now |

- `<word>` is the word the ask puts in `sets relay=` (the scheme of the module's convention), or the
  name of an answer list (below). `<call>` is the ask; left out, it is the next relay step.
- `!4N` says 4NT is taken: it means something else here, so it is neither a placement now nor after an
  answer. The next relay step is taken without saying so.
- `we.worth_ask(6, S, 0)` (first argument a number) is the keycard form of PRIMITIVES 5.4, untouched.

**Answers as data.** A scheme gives the step a hand answers; the engine turns a step into a call. Two
kinds of file, and `place` sees only the call each hand answers (`Turn::groups`):

- the relay scheme (schema 1, `kk-relay.scheme.toml`), unchanged;
- an **answer list** (schema 2, also `*.scheme.toml`): the ordered answers, no calls.

```toml
schema = 2
ask = "rkc_1430"
queen_from_length = 10      # optional: this many trumps between us show the queen
[[answer]]
keycards = [1, 4]
[[answer]]
keycards = [0, 3]
[[answer]]
keycards = [2, 5]
queen = false
[[answer]]
keycards = [2, 5]
queen = true
```

  An answer may name `keycards`, `queen` and `controls` (A 2, K 1). The first that fits is the step. The
  loader refuses a list some hand has no answer in. Step n is the n-th bid above the ask that is not
  stepped over, so one 1430 list serves 4NT, 4C/4D, and 4S. With no trump (`N`) keycards are aces.

**Algorithm.**

1. *Layouts*: `tricks::odds::counter_all` (200, seeded by the position): partner's hand from what he has
   shown, every strain counted on the same deals. One count a turn, shared by both terms.
2. *Contracts*: 3NT-7NT, 4M-7M, 5m-7m in strains with seven cards together on every layout. Available: above the
   last bid and not taken, or the last bid itself (pass) when it is ours.
3. *Score*: the menu's (`menu::score`; a failing slam doubled with the fitted chance, `doubling::p`), in IMPs or
   matchpoints against the sensible contract of the moment, the one with the best mean score.
   IMPs against a contract itself in the comparison make the choice between two contracts the same from
   either side, so no separate break-even is needed.
4. *Best now*: the highest mean. Those within `tuning.slam.place.tie` (0.30 IMP; at matchpoints 0.03 of a board, ten IMPs to the board) count as equal: a major, then
   notrump, then a minor; then the lower level. One contract always wins, so one call is true.
5. *Asking*: group the layouts by partner's answer. After answer A a contract is available when it is A
   or above A, not taken, not the next relay. Each group plays its best contract; the mean of the groups
   less the best now, above `tuning.slam.place.ask_margin` (0), is worth asking. An answer above 5C has lost
   5C by itself: the group then plays 6C, or whatever else is good, at its price.
6. *Small groups flatter the best of many*: a group's contract is chosen on half its layouts and scored
   on the other half, both ways round, the choice leaning on the rest of the sample (weight of four layouts).

**Grands.** Seven is a candidate only when every honour holding partner may have (after the
answer, for a group) gives us all five keycards and the queen (not the ace of a side suit one of us is known
void in), or in notrump every ace and king; that is the
12-17 key condition, read from the honour set and not from the sample. Where only seven-level contracts are left it
does not apply. The rules still decide when seven is bid.

**One question of look-ahead.** An ask is judged by what its own answer does, not by what a second ask
could add. It therefore undervalues a first step towards a grand, which is why a rule may keep
its own "grand possible" condition beside it. (Since 2026-12-20 `tuning.slam.place.ask_depth` can look further; 10.2.)

**Unknown** (no value; the rule's other conditions decide): no hand (a reader); no scheme for the word; a
relay ask or a placement with partner's lengths not exact; an ask with no trump of seven cards for
certain; fewer than ten layouts; nothing available.

**Cost.** The first term at a turn pays the count (75 ms native, 102 ms WASM on average); the scoring is
arithmetic on 200 layouts; the rest is read from a memo keyed by the position.

**Not here.** The answering rules reading a list (`shows`), DOPI-type schemes, any keycard rule, and the decision record of
section 4 on an API.

### 10.1 Trial (2026-12-18)

Experimental asker rules in a scratch copy of the pack (not pushed), the engine of this section, the
2,000 boards of section 1 (873 reach an asker's placement) and the 500 of SCS16 (313). Set to IMPs
(the files say matchpoints). Final contracts at double dummy, IMPs to North-South against today's rules; SE of the
total. Tie and margin at their defaults; neither was tuned.

| Policy | 2,000 | halves | SCS16 | Failing | 4NT/5M/5NT | 3NT | 7 made/down |
|---|---|---|---|---|---|---|---|
| Today | 0 | | 0 | 305 | 42 | 4 | 56/28 |
| (a) `we.place` once the count is known, on for grands as today | **+1,028** (193) | +364/+664 | **+507** (122) | 231 | 46 | 62 | 65/40 |
| (b) `we.worth_ask` at every ask, before the count too, nothing else | **+1,278** (215) | +579/+699 | **+605** (132) | 202 | 27 | 93 | 55/24 |
| (b) and on for grands as today | +1,279 (210) | +533/+746 | +516 (129) | 211 | 30 | 88 | 65/36 |
| `we.worth_ask` after the count only, and grands | +1,290 (204) | +470/+820 | +498 (130) | 236 | 60 | 54 | 87/49 |
| (a) and `we.worth_ask(controls)` before the count | +1,067 (204) | +446/+621 | +509 (127) | 209 | 21 | 95 | 50/30 |

- **(b) alone does as well as with the grand condition kept**, so the one-question limit costs little here,
  and leaves the fewest failing contracts. The differences between the (b) rows are inside their error.
- (a) is below the +1,354 section 1 found for the counter in the same place. Not explained; one visible part is
  sevens bid straight from the count (40 fail against 28 today).
- The teller passed every sign-off before the count: his override (pp. 200-205) is not in the trial.
- **The rules needed three goes, on these same boards.** The first two ranked a placement above the ask, or the ask above the
  known grand; partner, who cannot see the judgment, then passed relay asks as contracts (arm (a) scored
  -459). The order that reads right: known grands, the queen shortcut, the asks, then the placements.
  With it no auction ends on an ask. The pack PR must keep that order and test it.

**Time a call** (300 of the asker's decisions, one thread, the whole call with its reading of the auction; the machine was
busy, so the worst figures are upper bounds):

| | Native mean / p95 / worst | WASM (node) mean / p95 / worst |
|---|---|---|
| Today's rules | 122 / 301 / 499 ms | 215 / 523 / 848 ms |
| (a) | 139 / 328 / 524 ms | |
| (b) | 170 / 342 / 516 ms | 261 / 500 / 829 ms |

WASM makes the native trial's call on all 300.

### 10.2 Looking further than one question (2026-12-20)

`tuning.slam.place.ask_depth`: how many questions ahead a relay ask is valued, 1 (as above) when the key is
absent. The design is in PRIMITIVES.md 5.6. Layouts and seed are the same at every depth, so two runs
part only where an ask decision does, and the pairs below carry no re-dealing noise beyond that.

Standard-Modern-Precision-KK against 21GF-DEFAULT, depth 1 against 3, double dummy, IMPs to North-South with the SE of the
total. The depth was chosen on 10,000 development boards; the fresh ones are 12,000 others, the same deals at both scorings (stopped
at 12,000 of 37,000 once the answer was clear). All were picked for 16 or more HCP opposite 9 or more, 25 together (9,255 of the
12,000 reach a relay), so the gain is per such board, not per board dealt.

| Boards | Changed | IMPs | Halves | Boards better/worse | Asks | 4NT, 5NT, 5M | Slams made/failed, changed boards |
|---|---|---|---|---|---|---|---|
| IMPs, fresh 12,000 | 1,520 | **+823** (275) | +443/+380 | 375/286 | 5,285 to 7,670 | 70 to 162 | 846/285 to 823/349 |
| Matchpoints, fresh 12,000 | 1,572 | +497 (295) | +225/+272 | **396/319** | 5,535 to 8,121 | 139 to 228 | 800/330 to 757/391 |

**All of the gain is grands.** By where depth 1 ended, fresh deals: in a small slam +1,083 (223) at IMPs, +686 (245) at matchpoints; below slam
-286 (139) and -202 (147). The development boards agree on the first (+853, +795) and show nothing on the second (-42, +50).
Asks valued under 0.6 IMP gained nothing in any set; those above gained it all. More odd contracts and more failing slams
are the price. Sevens on the fresh boards at IMPs: 616 made and 219 down, to 760 and 281. Depth 2 gets most of it;
2 against 3 is inside the error.

**Time.** WASM (node), a KK decision: 258 to 270 ms mean, 555 to 572 p95, 932 to 934 worst; other cards unchanged.

**Pack cases at depth 3**: two change (kk-relay-room:17, kk-relay-signoff:44), both asking on where the case
expects 6H. Not judged; the default stays 1.

### 10.3 Again, with the corrected trick count (2026-12-20)

Suit slams were priced too high until TRICK-COUNTER.md section 16, so 10.2 was run again on that engine, with a third arm:
depth 3 only when the best contract now is a slam (`slam.place.ask_depth_level = 6`). 17,000 fresh deals not used
before, the same at both scorings, the number fixed before the run. SE of the total in brackets.

| | Changed | Gain | Halves | Asks, changed boards | 4NT, 5NT, 5M, all boards | Slams down, all boards |
|---|---|---|---|---|---|---|
| **IMPs**: depth 1 | | | | | 623 | 1,534 |
| depth 3 | 2,001 | +1,909 (294) | +1,039/+870 | 6,971 to 10,021 | 756 | 1,531 |
| depth 3 from a slam | 1,527 | **+1,857 (249)** | +1,030/+827 | 5,450 to 8,160 | 696 | 1,512 |
| **Matchpoints**: depth 1 | | | | | 1,054 | 1,655 |
| depth 3 | 2,113 | +183 boards (29) | | 7,450 to 10,903 | 1,215 | 1,647 |
| depth 3 from a slam | 1,596 | **+188 boards (25)** | | 5,773 to 8,859 | 1,146 | 1,615 |

Matchpoints in IMPs: +1,800 (314) and +1,826 (274).

Where the gain is, depth 1 against 3, by where depth 1 ended:

| Depth 1 ended | IMPs | Matchpoints, boards |
|---|---|---|
| Below slam | +79 (154) | -3 (17) |
| In a small slam | **+1,820 (238)** | **+188 (23)** |
| In a grand | +10 (72) | -2 (6) |

The gain is larger than before and still all from small slams, 887 making sevens becoming 1,062 at IMPs for 36 more
down. The loss below slam in 10.2 has gone: it came from the prices. There the deeper look now costs asks and odd contracts and
brings nothing, so the arm that leaves it out has the same gain (the two differ by +46 (157) IMPs and -6 (16) boards).

**Pack cases**, depth 3, the new choice against 6H on partner's hands that make all his calls: kk-relay-room:17 4S, asks,
+0.34 ±0.23 IMPs a board; kk-relay-signoff:44 4NT, asks (at depth 1 too now), +0.58 ±0.75 and +0.23 ±0.08 boards.
Both cases should expect the ask.

**Time.** WASM (node), a KK decision, depth 1 against depth 3 from a slam: 266 and 274 ms mean, 570 and 581 p95, 943 and 962 worst;
other cards unchanged.

**The setting.** The engine's defaults stay at 1 and 1. The pack's `tuning/common.toml` has to declare `place.ask_depth` and
`place.ask_depth_level`; 3 and 6 is the pair measured here.

## 11. The keycard asks on the answer lists (design note, 2026-12-20)

Section 9's order: 4NT first (this note), then Minorwood, then Kickback, one PR each; mini-roman later.

**The lists.** Four answer lists (schema 2) in the pack, next to the convention they belong to:
`conventions/bidding_conventions/roman_keycard/rkc_1430`, `rkc_0314`, `rkc_1430_q10`, `rkc_0314_q10`
(`.scheme.toml`). The first step is "1 or 4" or "0 or 3"; then 2 or 5 without the queen, 2 or 5 with
it. Four, not two, because the rules count ten trumps between us as the queen only where the 5♠
answer does not pass five of trumps: spades and clubs after 4NT, every Minorwood and Kickback ask
(Rick 2026-12-09, rkcb-1430.bid). `_q10` sets `queen_from_length = 10`. A list's queen by length
counts the asker's trumps and partner's in each layout; the teller's rule counts his own and what
the asker has shown (`we.fit(t).min`), so the two can still part on the rare layout where the asker
holds more trumps than he has shown. Known, not fixed.

**Which list.** No engine setting: the card picks it through the rules' own define. 1430 or 0314
(`roman_keycard:style`) and the 1430 cards' `minor_0314` already decide the answering rules'
order (`kc_first_14(t)`, dopi-ropi.bid); the asker's define reads the same and names the list:

```
define kc_ask_4n(t) = (kc_first_14(t), t is S | t is C, we.worth_ask(rkc_1430_q10, 4N, t, !4N, !5N)) | ...
```

`!4N`: the ask is no contract now; `!5N`: after an answer 5NT is the king ask.

**The answering rules keep their calls** (section 9's "answers identical first"). Reading `shows` from
a list would be an engine change and a rule-language bump for no change in any call. Instead the
pack checks that the two agree: `scripts/gen_keycard_list_tests.py` writes
`rules/slam/keycard-lists.test` from the list files (every start, trump suit and card setting; a
teller hand for each keycard count with and without the queen, and one with ten trumps and no
queen; the expected call is the list's step above the ask), `bid test` runs it, and CI fails when
the file is not what the lists write (`--check`). An edit to a list or to an answering rule that is
not matched on the other side fails CI. That is the smallest path that makes the asker's judgment
and the teller's answers impossible to disagree without anyone noticing; the `shows`-from-list
engine change can come with the DOPI/ROPI schemes, if ever.

**The gates.** `kc_safe(t)`, the hand-written "every answer leaves a contract we can stand" of
2026-12-09, is the only place the old rules guess what the answers do; the `we.worth_ask(6, x, 0)`
uses do not know the answers at all. Where the list says nothing (fewer than seven trumps for
certain, too few layouts) the old count test decides (`kc_ask_open`). The six-of-a-minor fallback
(`kc_no_room`, "out of room: bid the slam") is named so an arm can change it in one place.

**Measured** (self A/B against the pack's merge base, rbb 0.32.0, `compare --rules-at`, 21GF-DEFAULT, double
dummy; 2,000 Pavlicek deals with an eight-card minor fit and no major fit, 2,000 with a major fit, NS 29-35
HCP; each at IMPs and matchpoints; IMPs to NS on changed boards, SE of the total; the full table is in the
pack's rkcb-1430.notes.md, "The ask judged on its answers"):

| Arm | Minor set, IMPs | Minor set, MP better/worse | Major set, IMPs |
|---|---|---|---|
| **Minors: the list gates 4NT, six wherever it is not asked (adopted)** | +81 (73), halves +89/-8 | 21/23 | +46 (17) on 9 boards |
| Minors, six only where the count test said no room | -158 (96) | 27/46 | |
| Every suit, six beside the ask in a major too | +78 (73) | | -66 (59); 4NT 241 to 6 on changed boards |
| Every suit, no six in a major | +76 (75) | | -990 (143) |

In a major the list almost never finds the ask worth more than the best contract now, so the ask
either disappears (and with it the slams) or becomes six direct, which loses. Not explained yet;
one candidate is that `place` scores each answer's group at its own best contract, while the rules
after the answer bid six with four keycards (the 1x-1M-4M finding, rkcb-1430.notes.md 2026-12-12),
so asking and placing are not valued on the same continuation. Minorwood and Kickback come next on the
same lists (their answers stay below five of the minor; `kickback.bid`, `minorwood.bid`), then
`ask_contract`.
