# Precision plan: Standard Modern Precision as Rusty's strong-club card

*Plan written 2026-12-09, nothing built yet. The work is charted in
`Claude Roadmaps/rusty/precision-tasks.toml` (rendered to `precision-roadmap.pdf`);
the main chart carries one summary bar.*

## 1. Goal

Rusty plays a strong-club system well enough to be a practice partner for
it: a human who plays Precision opens 1♣ on a 17-count, and Rusty answers,
rebids and competes as a Precision partner would. That is the "practice my
card" goal (CLAUDE.md, "Pace") applied to the most popular artificial
system. Heavy-memory systems are what people want to drill, so Bridge
Classroom practice sets are a deliverable (P6), not an afterthought.

**The default system is Standard Modern Precision (SMP)** as Daniel Neill
describes it (Master Point Press, 2nd edition; Rick, 2026-12-09). Other
Precision styles become card options where they differ from SMP. The
convention layer stays engine-independent: everything Precision-specific is
rules, card fields and tests in bridge-common-conventions, plus a few
engine terms (section 5) that are general, not Precision-shaped.

Out of scope here: the Polish club and Acol (other system projects), and
changing what our 2/1 cards bid. A Precision card must not change one call
on a 2/1 card; every phase's tripwire checks that.

## 2. Sources and licence status

Systems are not copyrightable; text and example hands are. Our rules,
notes and tests are written in our own words with our own hands, and cite
the source by chapter and page. **No PDF, extract or example deal from any
of these is committed anywhere.** Working copies live only in the
session scratchpad (`precision-src/`) and are read as data.

| Source | What it is | Licence | How we use it |
|---|---|---|---|
| Daniel Neill, *Standard Modern Precision*, 2nd ed., Master Point Press (ISBN 978-1-55494-584-9 ebook) | The spec. Part 1 basics, Part 2 full system (competition, Kickback, Serious 3NT/Last Train, XYZ, implied cue bid), Part 3 optional gadgets | © 2017 Daniel Neill, all rights reserved | **Not yet available: Rick buys the ebook.** Every SMP detail below the openings is marked *needs the book* until then |
| Master Point Press's free sample of the same book (22 pages: contents, preface, opening table, start of 1♣–1♦) | Publisher's preview | Same copyright | Used now for the contents (the system's shape) and the opening-bid table (pp. 12–15). Cite as "SMP sample" |
| Chris Lambie-Hanson and Marla Slusky, *Precision Notes* (2014), math.cmu.edu/~clambieh/precision.pdf | A partnership's notes: transfer positives, NT ladder, TAB/TAB4/SAB/SCAB/CAB asking bids, interference over 1♣ | **No licence stated**: all rights reserved by default | Reference (Rick: "a good reference"); cite section numbers. Its two authors should both be named |
| Paul F. Dubois, *Imprecise Precision*, Release 10.3 (2022) | Strength-first 1♣ responses (1♥ 8-11 any non-three-suiter), transfer positives 12+, Beta control steps, heart relay, TAB/CAB/ETA | **No licence stated**: all rights reserved by default | Second source and the strength-first variant; cite section numbers |
| Andrew Rowberg's lessons, `../Bridge-Lessons-by-Andrew-Rowberg/Original Material/Precision 1C Auctions and System.txt` | Transfer positives (1♥=♠, 1NT=♣, 2♣=♦, 2♦=♥), 1♠ balanced, 4441 by the singleton, waiting relays after them; 40 sample auctions | **Public domain** (the repo's Unlicense) | May be adapted freely, still credited. Basis of the relay-response option (P5) and of practice deals (P6) |
| Karen McCallum and Kit Woolsey, *KK Relay* (Bridge Winners Press 2021), Rick's copy | Symmetric-style shape relays over 1♣ positives, Control Ask, Denial Cue-Bidding; ch. 20 adds Two-to-Go (2♣ opener relay) and Grammy (1M–2♣ GF relay) | © 2021 the authors, all rights reserved | Contents and ch. 20 read for scope only (2026-12-09). A later optional layer (P5); rules in our own words, citing chapter |
| BBA's `Precision.bbsa` and `Precision-14-16.bbsa` (the pack's `cards/bbsa/`, identical to `../Practice-Bidding-Scenarios/bbsa/`) and the PBS corpus | The yardstick | Black box only (clean room) | `compare` against BBA's auctions; never model BBA's code |
| Bridge Bum pages (Precision 2♦, impossible negative, Mathe, CRASH) | Short public descriptions | Copyrighted web text | Already cited by `precision-2d.notes.md`; cite, don't copy |

The SMP book's Appendix D (cheat sheet) and Appendix C (ACBL card) will be
the quickest way to check the field list once it arrives.

## 3. What exists

### 3.1 In the pack (bridge-common-conventions at cd2b2fd)

- **Definitions with no rules yet:** `bidding_conventions/precision_1c`
  (summary only, no module), `competitive_bidding/mathe` and
  `competitive_bidding/crash` (defences to a strong club, no modules).
  `inventory/conventions.csv` still lists the old lesson-set IDs
  `precision/1c_opener|1c_responder|1c_mixed` with no switch.
- **Precision 2♦** (`conventions/bidding_conventions/precision_2d/`):
  opening, responses and the 2NT ask, from Bridge Bum, honoured on any
  card with `Precision 2D` on. Its notes stand a 4-3-1-5 in for the
  missing natural 2♣. To be checked against SMP (which includes 4315 and
  3415 in 2♦).
- **Card fields that already say "Precision":**
  `general.system_category = precision`, `general.forcing_opening_1c`,
  `general.forcing_opening_2c`, `minor_openings.one_club.art_forcing`,
  `minor_openings.one_diamond.min_length` (options 2-5),
  `minor_openings.one_club.one_diamond_response` (text),
  `two_level.two_clubs.meaning` (has `natural`), the `two_level.two_diamonds.*`
  range fields, `notrump.one_nt.range_*` and `one_nt.seat_vul`.
- **base.bid and strong-openings.bid read `forcing_1c`** only to keep the
  strong 2♣ as a stand-in "until a forcing 1♣ is built", and to lift the
  21 HCP cap. Nothing caps a one-level opening at 15.
- **Reused as they are (systems on):** the whole 1NT system (Stayman,
  Jacoby and Texas transfers, minor transfers, Smolen, puppet, super-accept,
  interference over 1NT), the 2NT system, weak twos and Ogust, preempts,
  Gambling 3NT, Kickback, RKCB 0314/1430, Serious 3NT, Last Train is a
  definition only, XYZ, Checkback, NMF, two-way NMF, Bergen/reverse Bergen,
  Jacoby 2NT, splinters, the competitive modules (negative, support,
  responsive doubles, Lebensohl, Rubensohl, Michaels, Unusual 2NT), DOPI/ROPI,
  the control-bid and slam-entry layer. The named auction patterns
  (`define auction nt1 = ...`) are how 1♣–1♦–1NT (17-19) and 1♣–1♦–2NT
  (22-24) reach the existing NT systems without copying them
  ("Systems reused, not reimplemented").
- **Pack notes mentioning Precision** (grep): one-nt, rkcb-1430, base,
  rebids, responses, responder-rebids, two-way-nmf, strong-openings,
  preempts, and several competitive notes. The deferred questions are in
  the memory note `precision-project.md`: after-interference batch1 #1 (a
  13+ responder over their overcall when new suits don't force), batch2
  #15 (Precision 2♦ honoured on non-Precision cards) and batch1 #30
  (keeping 2♣ until 1♣ exists). They are settled in P1/P3.
- **Pack PLAN.md, "System switches":** "the 21 system modules are always
  on; each system's modules must switch on from the card's system setting
  before Precision or Acol is added." That is P0's main item.

### 3.2 What the engine does with a Precision card today

`rbb card coverage` reads 67 of BBA's Precision settings (99%), because
almost all of them are the 2/1 conventions the card keeps. The bbsa map
expands `System type = 3` into `forcing_opening_1c = true`,
`forcing_opening_2c = false`, `one_club.art_forcing = true` and five-card
majors. **No rule reads `one_club.art_forcing`**, and there is no 1♣
module, so (checked 2026-12-09 with `rbb call` on `Precision.bbsa`):

- 18 HCP balanced opens a natural 1♣ ("3+ clubs"); 14 HCP with six clubs
  opens 1♣, not 2♣; the 1NT opening follows the card (13-15).
- After 1♣ P the candidates come from `responses` and `inverted-minors`;
  after 1♣ P 1♦ P from `rebids`; over 1♣ (1♥) from `after-interference`
  and `fit-showing-jumps`: the natural system reads our strong 1♣ as a
  minor opening. Gating those is the first job.
- Baseline, 31 scenarios × 100 boards (`SCS*`, `Mathe`, `Weak_NT_*`, rules
  cd2b2fd, binary 0.20.0): NS calls agree with BBA 49.7% (EW 87.6%),
  identical auctions 8.3%, vs BBA −0.37 IMP/board by par and −0.43 by
  errors; first divergence at call 1 on 1,487 of 3,100 boards.

### 3.3 What BBA's Precision cards play (from the corpus, black box)

Read from BBA's auctions in the 23 SCS* files (8,019 strong 1♣ openings):

- 1♣ 16+ (BBA's own note); 1♦ may be short (the card's 1♦ length keys
  off); five-card majors; Precision 2♦ on; natural 2♣ (701 openings).
  `Precision` has 1NT **13-15**, `Precision-14-16` 14-16; they differ also
  in 4NT opening, Bergen, Blackwood 0314/1430, Kokish, Multi-Landy and
  Cappelletti, so they are two profiles, not one system.
- **1♣ responses are strength-first**, as in SMP and Dubois 10: 1♦ 0-7
  (the corpus shows up to 10 on 4441 hands, its impossible-negative
  scenario); **1♥ 8-11 artificial, any shape but 4441** (6-11 seen);
  2♠ 4441 8-11, 2NT 4441 12+; 1♠, 2♣, 2♦, 2♥ natural 5+ with 12+; 1NT
  12+ balanced; jumps to three or four weak (4-7, 6-7 cards).
- Opener's continuations are natural: 2NT ask over 2♠, 3♣ ask over 2NT,
  then cue bids and Blackwood 0314. **No asking bids** (TAB/CAB) appear.
- "Strength Lawrence structure" (unmapped in passthrough) is not about
  1♣: it is the 2/1 rebid style (`two_over_one:rebid_style = lawrence`,
  convention-card's pack), so it belongs in the bbsa map regardless of
  this project.

## 4. The systems side by side

What the free sources say, and where SMP needs the book. These rows are
the card options.

| Topic | SMP (sample, p. 12-15; rest *needs the book*) | Lambie-Hanson & Slusky | Dubois 10.3 | BBA Precision cards |
|---|---|---|---|---|
| 1♣ | 16+, 17+ balanced; upgrade a 15 with a good suit and shape | 16+, 17+ balanced | 16+ (15 with a good six-card suit and a shortness); flat hands −1, good 5-card +1 | 16+ |
| 1♦ | good 10-15, 2+♦, or 11-13 balanced; no five-card major unless six ♦ | 11-15, 2+♦, no 5M | 11-15, 2+♦, catch-all | short possible |
| 1M | 5+, good 10-15 | 11-15 | 11-15; 1M–4M may be strong-ish | 5+ |
| 1NT | 14-16, may hold 5M332 or 5m422; Part 2: 15-17 3rd seat vul and 4th | 14-16 | 14-16 (12-15 1st/2nd optional) | 13-15 / 14-16 |
| 2♣ | 6+♣, good 10-15, may hold a side four or five card suit | 6+♣ or 4-3-1-5, usually short ♦ | 6+♣, 10-15 | natural, 5+ in SCS_Two_Clubs |
| 2♦ | 4414, 4405, 4315, 3415 | 4414, 4405 | 4315, 3415, 4414, 4405 | Precision 2♦ |
| 2M | weak, 6 to bad 10 (Part 2: five-card weak twos) | weak, 6 cards | weak | weak |
| 2NT | 20-21 (Part 2: 19-20 option) | 20-21 | 5-5 minors preemptive with the heart relay | 20-21 |
| 1♣–1♦ | 0-7, any | 0-7 | 0-7 | 0-7 (impossible negative in one scenario) |
| 1♣ positives | **strength-first**: 1♥ = 8-11 game force ("minimum GF"); 12+ responses show extras; passed-hand positives; Part 3 options (1♥ denying 5♠, 1♣–1NT = 5♥ 12+). Details *needs the book* | **transfer positives 8+**: 1♥=♠ or 11-13 bal, 1♠=♥, 1NT=♣, 2♣=♦; 2♦ 8-10 bal, 2♥ 14+ bal, 2♠/2NT three-suiters | **strength-first**: 1♥ 8-11 non-three-suited; 1♠ natural and 1NT/2♣/2♦ transfers 12+; 2♥ 14+ bal; 2♠ three-suited 8-11; 2NT 11-13 bal; 3x 12+ three-suited by shortness | strength-first: 1♥ 8-11, 2♠/2NT 4441, natural 12+ positives |
| Impossible negative | *needs the book* | no | no (2♠ and 3x cover 4441) | in a PBS scenario |
| 1♣–1♦ rebids | 1NT 17-19, 2NT 22-24, 3NT 25-27; Kokish 2♥ optional | 1NT 17-19, 2NT 22-24, 2♥ GF relay to 2♠ then 2NT 25-26, 3NT 27+ | 1♥ heart relay (hearts or 20+ balanced), 1NT 17-19, 2♥/2♠ strong majors | natural, 1NT/2NT ladder |
| After positives | natural, Kickback, Serious 3NT / Last Train, implied cue bid (*needs the book*) | TAB, TAB4, modified TAB, SAB, SCAB, CAB | Beta (control steps), TAB, CAB, ETA, RKC | natural, cue bids, Blackwood 0314 |
| Interference over 1♣ | semipositive (6-7) double; two-suited / random interference section (*needs the book*) | pass/double split by strength, submarine transfers, full system over X and low natural overcalls | pass 0-5 / XX 6-8 over X; double 6-8 over a suit; 3-level doubles penalty | from the corpus (P3 reads it) |
| 1♦ responses | *needs the book* (Part 2 "responding to 1♦ in competition"; transfers after 1♦–(2♣); Part 3 shape relays 1♦–1M–2♣–2oM) | 1M 4+ any strength; 1♦–1M–X–1oM and 1♦–1♥–1♠–2♣ GF; 2♣ 12+; 2♦ 12+ 5+♦ | inverted or standard minors | natural |
| 2♣ responses | *needs the book* | 2♦ ask (major, then club quality), 2M 8-13, 3♣ inv | 2♦ inquiry | natural |

The main differences, then: **SMP, Dubois and BBA are strength-first
over 1♣; Lambie-Hanson and Rowberg show the suit first (by transfer).**
SMP and BBA play the later rounds naturally with Kickback/Blackwood and
cue bids; Lambie-Hanson and Dubois use asking bids; KK Relay and
Rowberg's waiting bids are relays. So the 1♣ response structure and the
slam method are the two big options; everything else is ranges.

## 5. How much the engine must change

Mostly rules. The engine's model (rules describe calls, the engine tracks
what each call shows) already carries artificial forcing openings (2♣),
relays and asks (`sets ask=...`, `answered ...`, Kokish, Puppet), forcing
levels, named auction patterns for system reuse, and the
`card <path> = value` module switch. What it needs, in order:

1. **System switch: standard opening meanings with overrides** (Rick,
   2026-12-09, Q4 option (d); replaces (a) rules-only `when !forcing_1c`
   gating, (b) an engine rule on the `artificial` flag, and (c) a sweep of
   named patterns).
   - The pack holds a table of **standard opening meanings** (the common
     2/1 / SAYC base: 1♣/1♦ natural 3+, 1M 5+, 1NT natural, 2♣ strong
     artificial, 2♦/2♥/2♠ weak, 2NT natural, 3- and 4-level preempts,
     3NT natural; Rick 12-09: Gambling 3NT is an override its
     convention declares). The engine supplies only
     the mechanism, so the convention layer stays engine-independent.
   - A convention or system **declares an override** when the card turns
     it on: `opening 1C = strong_club` (Precision); later Flannery 2♦,
     Multi, the Precision 2♦, Namyats.
   - Existing `after` patterns (`1x`, `1m`, a literal `1C`) bind a call
     **only in its standard meaning**, so the ~284 natural patterns need
     no edits. A rule for the overriding meaning names it:
     `after 1C:strong_club`.
   - **Opt-out** (Rick): `after any 1x` binds the call whatever its
     meaning, for rules that don't care (a preemptive 3♥ jump overcall
     over any one-level opening, natural or artificial).
   - **Both sides:** the opponents' card's overrides stop our natural
     rules reading their strong 1♣ as clubs; P3's defences match
     `1C:strong_club`.
   - Defaults (accepted with the decision): openings only for now (the
     mechanism is general; responses later). A short minor (Precision 1♦
     2+) stays the standard natural meaning with a range: overrides are
     for a change of meaning, not of length. Existing opening conventions
     move from `when` gates to overrides gradually, not in P0. A
     rule-language version bump is fine.
   - **Adoption:** an engine change, so two binaries; identical calls on
     every 2/1 card (the all-scenario tripwire and the 100k random deals),
     since no 2/1 card declares an override.
   - Size: 2-3 days of engine and language work before the Precision 1♣
     module.
2. **Opening caps.** One-level suit openings and 1NT capped at 15 when
   the card overrides 1♣ (`strong_club`); the strong 2♣ off. Rules-only (base.bid, strong-openings.bid).
3. **Knowledge from answers to asks** (P4). `partner.controls`,
   `partner.quality(x)`, `partner.has(rank, x)` and `partner.keycards`
   are "not tracked" today (`rbb bid terms`). Control steps (Beta, SMP's
   1♥ answers if it has any), trump asks and control asks need the engine
   to record what an answer shows. Engine work, general (it helps 2♣–2♦
   steps and Kokish too). About 2-3 days.
4. **Step answers.** Asking-bid and relay answers are "the Nth step,
   skipping reserved calls". Written out call by call they are hundreds of
   rules; a `step(n)` call form (cheapest call above the ask, n steps up,
   with a skip list) keeps them short and readable. Engine plus language,
   probably a language-version bump. About 2 days. Needed for P4's asking
   bids and P5; SMP's natural core can do without it.
5. **Trick counting from known holdings** (main roadmap, "Trick counting
   for the grand"). Relay and asking-bid endings leave the asker knowing
   the teller's shape and honours suit by suit; placement should count
   tricks from that (and, with the whole hand known, a sim over the
   opponents' cards). Built there; P4/P5 consume it.
6. **Opponents' strong 1♣.** Our overcall modules read their 1♣ as
   natural. Defences (Mathe, CRASH) match `1C:strong_club` through the
   overrides of item 1 (their card's override stops our natural rules).

P0 needs the engine change of item 1 (overrides); P1-P3 need nothing
more from the engine.

## 6. Phases

Sizes are working days of one session's active time, from the worklog
medians (a rule fix ~1 h, a convention 1-2 h, a study 1.5 h, an engine
change 1-3 h) plus measurement. Calendar dates are in the side chart.

### P0. Sources, opening overrides and card fields (5 days, now)

- Source register: this table in the pack's notes (a `precision.notes.md`
  beside the new modules), licence lines, what each source covers.
- **Opening meanings with overrides** (section 5.1, Rick Q4): the
  standard-meanings table in the pack, the engine mechanism (`opening 1C
  = strong_club`, `after 1C:strong_club`, `after any 1x`), a language
  version bump; tripwire: every 2/1 card bids the same (all scenarios and
  the 100k random deals, two binaries). 2-3 days.
- **Card fields** in the pack (one PR, one tag; then convention-card if
  the bbsa map changes):
  - `precision_1c` gets its module switch and treatments:
    `precision_1c:responses = strength | natural | transfer` (SMP/BBA/Dubois
    strength-first; classic natural 8+ positives; Lambie-Hanson/Rowberg
    transfers), `precision_1c:min_hcp` (16), `:min_hcp_balanced` (17),
    `:impossible_negative` (bool), `:three_suited = two_s | by_shortness`,
    `:passed_hand` (positives by a passed hand), `:rebid_ladder`
    (1NT 17-19 / 2NT 22-24 / 3NT 25-27), `:kokish` (1♣–1♦–2♥).
  - Interference over 1♣: `precision_1c:vs_interference = smp |
    pass_double | transfer` (*names wait on the book*).
  - Slam method after positives: `precision_1c:asking_bids = none | tab_cab | beta`.
  - Relay options (P5): `rowberg_relay`, `kk_relay`, `grammy`,
    `two_club_relay` as their own definitions.
  - Existing fields carry the rest: `one_diamond.min_length = 2`,
    `two_clubs.meaning = natural` (+ a `two_clubs.side_major` option),
    `two_level.precision_2d` (shapes as a treatment: `4414_4405` |
    `with_4315`).
- **Stock cards:** `Standard-Modern-Precision` (our default; Rick, Q3: 1NT 14-16, the SMP fields) and the
  two BBA profiles kept as they are. The bbsa map's Precision preset
  derives the new fields' defaults (convention-card PR).
- Judged by: `bid check`, `card coverage`, the 2/1 tripwire. Nothing bids
  differently on a Precision card yet except that natural 1♣ rules stop.

### P1. Openings and the first response to 1♣ (5 days)

- Openings: 1♣ 16+/17+ balanced with the upgrade rule; 1♦ 2+ good 10-15
  and 11-13 balanced; 1M 10-15; 1NT 14-16 (card range); natural 2♣ 6+;
  Precision 2♦ with the SMP shapes; weak twos; 2NT 20-21; 3NT Gambling.
  "Good 10" needs a definition (Rick, Q6).
- 1♣ responses on `strength` (default): 1♦ 0-7; 1♥ 8-11 GF; 12+
  positives; three-suiters; balanced ranges; passed-hand positives; weak
  jumps. Then `natural` and `transfer` as treatments (transfer from
  Lambie-Hanson's §2 and Rowberg; both available now).
- Impossible negative as an option (SCS_Impossible_Negative).
- `.test` cases in our own hands for every response, and the deferred
  memory questions batch1 #30 (2♣ stand-in retired) and batch2 #15
  (Precision 2♦ on other cards) settled.
- Judged by: fast lane. `compare 'SCS*' --limit 50` with the cards as the
  scenario headers name them (NS Precision / Precision-14-16), read the
  divergences at the opening and first response only; then all scenarios
  `--limit 50` as the tripwire.
- *Needs the book:* SMP's exact positive structure (which 12+ responses,
  1NT/2NT meanings, passed hand), upgrade rules, impossible negative.
  Built now on BBA's corpus shape plus Dubois where SMP is silent, then
  corrected (P1-B).

### P2. Opener's rebids and the limited openings (8 days)

- After 1♣–1♦: the NT ladder reusing the 1NT/2NT systems by named
  auction patterns; suit rebids; responder's second call (0-4 vs 5-7);
  Kokish option; the 1♣–1♦–1M–? structure.
- After 1♣–1♥ (8-11 GF) and 1♣–positive: natural development to game,
  fit finding, the hand-off to the slam layer.
- 1♦ structure: responses with a 2+♦ opening (raises need 4-5 cards; no
  minor raise on four when opener may hold two), 1♦–1M rebids, 11-13 NT
  rebid with the existing Checkback/XYZ/NMF.
- 1M with a 15 HCP top: responses re-ranged (no strong-opener branches),
  2/1 auctions, Jacoby 2NT/Bergen/Drury as the card says; Part 3 SMP Jacoby
  2NT and 2♠ NF over 1♥ as options.
- 2♣ opening: the 2♦ ask and its answers; 2♦ opening checked against SMP.
- Judged by: fast lane at these calls (SCS_Major_with_2nd_Suit,
  SCS_Major_Open_2-Suit_Resp, SCS_Two_Clubs, SCS16_1or2C, SCS_1C_*);
  `Weak_NT_*` for the 1♦ opening's NT rebid.
- *Needs the book:* nearly all of SMP's 1♦ and 2♣ responses, 1♣–1♦
  rebid meanings above 1NT, 1♣–1♥ continuations.

### P3. Competition (5 days)

- Over our 1♣: double, overcalls at one/two/three levels, two-suited and
  conventional interference (Mathe, CRASH, Suction); after 1♣–1♦ and
  after a positive. SMP's semipositive double as default; Lambie-Hanson's
  and Dubois's methods only if Rick wants them as options.
- Over our 1♦ / 2♣ / 2♦ (SMP Part 2: transfers after 1♦–(2♣) and (3♣),
  negative free bids, a limited opener's licence to compete).
- **Their strong 1♣**: Mathe (BBA plays it: the `Mathe` scenario, EW
  Precision) and CRASH (BBA doesn't: self A/B). Our 2/1 cards get a
  default defence (Rick, Q10).
- The deferred question batch1 #1 (13+ responder over their overcall) for
  the Precision card.
- Judged by: Mathe and the SCS scenarios with interference by the
  convention score (`conv_ab.py`) where BBA plays it; `self_ab.py` (500
  boards, both halves agree, the side's own contract errors) for CRASH and
  anything BBA lacks.
- *Needs the book:* SMP's interference structure.

### P4. Slam: asking bids and the knowledge they give (8 days)

- Engine: knowledge from answers (section 5.3), `step(n)` answers (5.4).
- SMP's slam tools (Kickback, Serious 3NT/Last Train, implied cue bid:
  most exist and only need the Precision contexts).
- `asking_bids = tab_cab` (Lambie-Hanson §12: TAB, TAB4, SAB, SCAB with
  reserved bids and re-asks, CAB) and `beta` (Dubois's control steps,
  TAB, CAB, ETA) as treatments.
- Placement from known holdings via the trick-count term (main roadmap).
- Judged by: slam boards in SCS_1C_any_8plus_Resp, SCS16_1C_1SuitedResp,
  SCS16_1C_1SuitedOpnr (vs BBA, errors), and **random deals** for slam
  work (memory: "Judgment layer next"): a dealer script of 1♣ openers
  opposite positives, self A/B of `asking_bids` none vs tab_cab.
- *Needs the book:* whether SMP plays any asking bid or control-step
  answer after 1♣–positive.

### P5. Options: relays (Rowberg now; KK Relay, Grammy, Two-to-Go later; 4 + 12 days)

- **Rowberg relays** (public domain): transfer positives, the waiting
  relay and its answers (shape, then strength 8-10 / 11-13 / 14-15 / 16+),
  4441 by singleton, his interference scheme. Own module, own `.test`
  built from his sample auctions re-dealt (they are public domain, but we
  still write our own hands so the tests check our reading).
- **KK Relay** (copyrighted; scope from the contents and ch. 20): hand
  types (balanced, one-suiters, short and long two-suiters,
  three-suiters), the Fibonacci step coding, end of the line, Control Ask,
  Denial Cue-Bidding. Needs `step(n)`, exact-shape knowledge and trick
  counting. Then Grammy (1M–2♣ GF relay: hand type first, then second
  suit by high/middle/equal/low, then shortness) and Two-to-Go (2♣
  opener, 2♦ GF relay), which reuse the same codings (ch. 20).
- Judged by: self A/B against the same card with the option off (BBA
  plays none of them), slam and game boards on random 1♣/1M/2♣ deals,
  both halves agreeing.

### P6. Bridge Classroom practice (4 days)

- Practice sets: PBS-style dealer scripts per sequence (1♣ openers by
  response type, 1♦ short, 2♣, 2♦, impossible negative), from the PBS
  script fragments (memory "PBS script fragments"), SCS* scenarios reused.
- Rowberg's leveled 1♣ PBN (public domain) as a ready set.
- The SMP card in Bridge Classroom's catalog and seed cards, the
  convention reference (`rbb bid reference`) for the new modules, and
  WASM `API_VERSION` untouched (new card fields are data).
- Judged by: Rick and a student partner on the site; the explanations
  read in our own words (no SMP text).

## 7. Dependencies

- P0 before everything (its engine change, opening overrides, first);
  P1 before P2-P4.
- **The SMP book** arrived 12-09; rules are built from it (Q1). The "B"
  tasks of P1-P4 re-check against it what came from other sources.
- P4 and P5's KK part need the engine items 5.3-5.5; 5.5 is the main
  roadmap's "Trick counting for the grand".
- The foundation pass (main roadmap) has priority for the main session;
  Precision runs beside it, mostly in a convention-batch agent.
- convention-card pin moves (bbsa map) and a pack tag per batch of card
  fields (CLAUDE.md "Pace": batch field changes into one PR and tag).

## 8. Risks

- **Overrides break 2/1 cards.** The engine change touches how every
  `after` pattern binds an opening. Mitigation: identical-calls tripwire on all scenarios and
  the 100k random deals before merging.
- **Building SMP before reading SMP.** Resolved 12-09: the book is in hand and
  Rick's Q1 says build from it; the B tasks still re-check what was
  written from other sources (P0 card fields, the BBA-derived 2♦).
- **The 1♦ catch-all** is a third of Precision openings; raising a 2+♦
  opening, and opener's rebid problems, may hurt more than 1♣ gains.
  Measured on Weak_NT_* and random deals, not only SCS.
- **Competition over 1♣** is Precision's weak spot (SMP's own preface);
  our engine's competitive judgment is built on 2/1 ranges and may not
  use the narrow 10-15 opener well.
- **Rule growth** (foundation pass, "watch complexity"): asking-bid
  answers written call by call would add hundreds of rules; `step(n)`
  first.
- **Copyright slips**: test hands copied from a book. Rule: every `.test`
  hand is ours, made with `rbb grid` or by hand, and the notes cite pages
  only.
- **BBA's two profiles differ from SMP** (1NT 13-15, no asking bids,
  impossible negative): agreement with BBA is the yardstick, not the
  goal; par and errors decide (DESIGN "Par decides").

## 9. Rick's decisions

1. **1♣ response structure** — *decided (Rick, 2026-12-09):* the default
   is strength-first, as SMP (and BBA) play it, with `transfer`
   (Lambie-Hanson / Rowberg) and classic `natural` as options. Build it
   from the book (SMP arrived 12-09), not provisionally: no A/B split for
   this part; each rule cites SMP chapter and page.
2. **Which BBA card is the yardstick** — *decided (Rick, 2026-12-09):*
   BBA's `Precision-14-16` (it matches SMP's 1NT). Precision (13-15) is
   not the yardstick.
3. **Stock card** — *decided (Rick, 2026-12-09):* named
   `Standard-Modern-Precision` (not `SMP`). The SMP Part 2 items
   (Kickback, Serious 3NT, XYZ) are on by default.
4. **System switch** — *decided (Rick, 2026-12-09):* option (d),
   standard opening meanings with overrides, plus an `after any` opt-out
   (section 5.1). Not (a) rules-only gating, (b) the artificial-flag rule
   or (c) a named-pattern sweep.
5. **Asking bids**: build Lambie-Hanson's TAB/SAB/SCAB/CAB and Dubois's
   Beta as options, or only what SMP plays?
6. **"Good 10" openings in first and second seat** on the Precision card:
   the system calls for them, but the opening-style ruling (12-03) tests
   light openings in 3rd/4th seat only. Precision as its own case?
7. **Impossible negative**: play it on SMP only if the book does?
8. **2♣ opening**: SMP's 6+ with a side four/five card suit, or
   Lambie-Hanson's 4-3-1-5 in 2♣ (we put it in 2♦ now)?
9. **Interference over 1♣**: SMP only, or Lambie-Hanson's and Dubois's as
   options too?
10. **Defence to their strong 1♣** on our 2/1 cards: natural, Mathe or
    CRASH by default?
11. **Relay order**: Rowberg's relays before KK Relay (smaller, public
    domain), and KK Relay only after trick counting?
12. **Priority**: Precision beside the foundation pass in a convention
    agent (this plan's dates), or after it?
13. **Practice first**: which sequences Bridge Classroom should drill
    first (suggest 1♣ responses and the 1♦ short opening).

## 10. What waits on the SMP book

The book arrived 2026-12-09 (Rick's private copy; cite chapter and page,
never commit its text or hands). This list is now what the B tasks check.

Everything marked *needs the book* above, in one list: the 12+ positive
responses and their continuations, passed-hand positives, the upgrade
rules for 1♣, the impossible negative, 1♣–1♦ rebids above 1NT and
responder's second call, 1♣–1♥ continuations, 1♦ responses and rebids
(and Part 3's shape relays), 1M responses with a 15 top, 2♣ responses,
the 2♦ shapes and answers, interference over 1♣ (the semipositive double,
two-suited and random interference) and over 1♦, slam methods after
positives, and the Part 3 gadget list as card options. Appendix C and D
give the field list in one place.

## 11. Sources

- SMP sample: Master Point Press, *Standard Modern Precision*, 2nd ed.,
  free sample PDF (contents; opening table p. 12; 1♣ and 1♣–1♦ pp. 13-15).
- C. Lambie-Hanson and M. Slusky, *Precision Notes*, 2014, §§1-12.
- P. F. Dubois, *Imprecise Precision*, Release 10.3, 2022, chs. 2-6.
- A. Rowberg, "Precision 1C Auctions and System" (public domain).
- K. McCallum and K. Woolsey, *KK Relay*, 2021: contents; ch. 20 "Other
  Relays" (pp. 593-605 of the book) for Two-to-Go and Grammy.
- BBA corpus: `../Practice-Bidding-Scenarios/bba/SCS*.pbn`, read
  2026-12-09 (response tallies in §3.3); `rbb card coverage` and
  `rbb call` on the stock `Precision*` cards, binary 0.20.0, pack cd2b2fd.
- Baseline compare: `rbb compare 'SCS*' Mathe 'Weak_NT_*' --limit 100`,
  2026-12-09.
