# Rusty vs BEN: two-table bidding matches at double dummy (2026-11-28)

This is a measurement. No rule changed, and the only engine change was
`rbb call --batch` flushing each answer (c5d541c). Engine `rbb 0.19.0` (rule
language 2) with the compiled-in rules at c5d541c, built in the agent worktree.
BEN v0.9.0.5 runs natively in its default mode (search + DD) with config
`GIB-BBO`, IMP scoring. Rusty plays 21GF-GIB.

**Format.** `probes/tools/match.py` seats A North-South at table 1 and East-West
at table 2. Each call is asked of the robot at that seat, one position at a
time, and each table's contract is scored at its double-dummy result. A's
score on a board is table 1's NS score minus table 2's. Errors are
`table_errors` (each side charged with its own, an overbid taken as doubled).
"First differing call" is the first position where the two tables part. Both
robots met the same seat, hand and auction there, and we compare the contract
errors of that seat's side.

## 1. BEN's explanations as Rusty's announced meanings

`rusty:meanings` passes the opponents' explanation of each call to `call
--batch` as `meanings`, aligned with the auction. That explanation is the
EPBot text BEN's worker gives for every call it makes, read by the config's
card (`BBA/CC/GIB-BBO.bbsa`). Partner's entries are always blank. The engine
reads a name it knows from `announced-names.toml`; otherwise `meanings::parse`
reads the text.

There are three runs on the same 2,000 random deals (`rbb deal run`,
unconstrained, seed 2; the second and third take the first's `deals.pbn`).
BEN's calls are deterministic, so BEN answers the same position the same way
every time, and the runs can be paired board by board.

| Rusty | IMPs a board to Rusty (95%) | even / odd | MP% (win/tie/loss) |
|---|---|---|---|
| no meanings | −1.409 (−1.645 .. −1.174) | −1.473 / −1.346 | 41.2 (401/845/754) |
| **+ meanings** | **−1.375 (−1.612 .. −1.139)** | −1.425 / −1.326 | 41.4 (404/846/750) |
| + meanings, reading BEN by its card | −1.379 (−1.616 .. −1.142) | −1.425 / −1.333 | 41.4 (403/848/749) |

Paired over the same deals, meanings minus none is **+0.034 IMPs a board
(95% +0.007 .. +0.061)**. Meanings changed an auction on 28 boards, worth +68
IMPs: 23 of them were in competition (+43), 4 in strain (+19) and 1 in
doubling (+6). This is small, but it is a gain and its interval clears zero.

I checked that the no-meanings run is a fair baseline. The rebuilt binary
replays 5,000 of its Rusty positions with the same call every time, so the
merge since that run changed nothing.

By kind of difference (2,000 boards, IMPs to Rusty; "Rusty won / BEN won" in brackets):

| kind | no meanings | + meanings |
|---|---|---|
| same contract | 674 boards, 0 | 674, 0 |
| doubling only | 20, −26 (8/12) | 21, −24 (9/12) |
| same contract, other hand | 67, −1 | 67, −1 |
| declaring side | 484, −1,294 (147/301) | 486, −1,245 (149/300) |
| strain | 382, −892 (97/210) | 382, −873 (97/208) |
| game vs part score | 168, −335 (61/107) | 167, −341 (60/107) |
| slam vs game or less | 62, −91 (29/33) | 62, −91 (29/33) |
| level within tier | 143, −180 (17/53) | 141, −176 (17/52) |

Errors a board, both tables together (meanings run): Rusty contract 5.31 and
doubling 1.41; BEN contract 4.49 and doubling 0.86. At the first differing
call (1,663 boards), Rusty's side made 0.73 IMPs more contract errors than
BEN's (95% 0.51 .. 0.96) and 0.30 more doubling errors. 956 of those first
differences fall in the first four calls and 631 in calls 5 to 8. The gap is
mostly opening and response style, not slam or doubling judgment.

**How much of BEN's text Rusty reads** (`match.py --heard`, meanings run).
Rusty heard 18,391 BEN calls, each counted once, at the next Rusty seat:

- **64% read something.** Of all heard calls, 29% were narrowed, 23% agreed
  with the rule's reading, 7% were unread calls whose text became their
  meaning, 4% matched a name and 1% contradicted the rule (ignored). The other
  36% read nothing.
- **Names matched:** Blackwood 141, Stayman 114, Forcing 1NT 85, Negative
  double 52, Cappelletti 48, Support double 33, Unusual 2NT 32, Splinter 31,
  Michaels 27, Fourth suit game force 25.
- **Most "nothing" is EPBot's upper bound written `N-`.** "` -- ; 11- HCP`"
  alone is 2,898 calls and "`14- HCP`" 1,863. Those are BEN's passes with
  their maximum.
- **By clause** (the text split at ` -- ` and `;`, each clause put to the
  engine alone): 59.6% of 62,037 clauses read. The top unread patterns are
  `N- HCP` 6,992, `N-!H` 4,433, `N-!S` 4,395, `Bidable suit` 2,281, `Nat.`
  1,748, `N-!D` 1,436, `N-!C` 1,357, `NT style` 413, `Takeout double` 228,
  `Preemptive` 189 and `Weak natural NM` 175.
- **The cheap fix:** `parse.rs` does not read `N-` (at most N) as a range,
  either for HCP or for suits (`6-!H`). Reading it would cover about 18,600
  of the 25,000 unread clauses. "Bidable suit", "Nat." and "NT style" carry no
  numbers of their own. This was done afterwards; see §4.

**Response time.** Meanings cost Rusty about 1.5 times per call: on one
worker on a loaded machine, a mean of 36.5 ms against 23.0 ms and a p90 of
90 ms against 61 ms. BEN was unchanged.

**Better setup: meanings on.** The 10,000-board match below uses it.

## 2. A BEN card

**What BEN plays.** BEN's bidding is a neural network trained on GIB-on-BBO
auctions (`GIB-BBO-8744_2026-11-11-E30.keras`). The config consults EPBot
(`consult_bba = True`, `bba_trust = 0.2`) with `bba_our_cc` and
`bba_their_cc` both set to `BBA/CC/GIB-BBO.bbsa`, which is in BEN's source
tree. EPBot also writes every explanation BEN gives, reading by that card. So
there is no "BEN system" document beyond the network. That card is the
closest written description, and it is exactly the card the explanations
Rusty hears are written against.

**It maps almost entirely.** `rbb card import-bbsa` takes BEN's
`GIB-BBO.bbsa`: 129 keys map. `rbb card coverage` puts it at 98% of the
settings switched on: 63 read, and 1 that no rule reads
(`notrump.one_nt.allow_6_minor`). Five keys have no card field: 1NT opening
NT style, King ask by 5NT inviting, Natural 3N entering style, Strength
Lawrence structure and Two suit takeout double.

**It is not our 21GF-GIB.** 54 of 174 keys differ. These are the ones that
change the system:

| | BEN's GIB-BBO | 21GF-GIB |
|---|---|---|
| Forcing 1NT | on | off |
| 1NT–2♠ | Minor Suit Stayman | transfer to clubs |
| 1NT–2NT | transfer to clubs | — |
| 1NT with a 6-card minor | allowed | not allowed |
| Jump shifts | Soloway | strong |
| Drury, Exclusion, Namyats, 4NT opening, 5NT pick a slam | off | on |
| Lebensohl after 1m | off | on |
| Maximal doubles | on | off |
| 1X–(1Y)–2Z | strong | weak |
| Fourth suit | game forcing | one round |
| Unusual 4NT | off | on |
| Walsh | off | on |
| 2NT responses | Minor Suit Stayman | minor suit transfers |

21GF-GIB also has keys from a newer BBA version, such as the Lavinthal and
Mark signals, that BEN's card lacks.

**Built cheaply.** At first the card was not committed, because BEN is
GPL-3. It is now committed as `cards/bbsa/BEN-GIB-BBO.bbsa` on Rick's ruling
(§4). `match.py` resolves `card=ben:GIB-BBO` (or `their=ben:GIB-BBO`) to the
committed file, and falls back to BEN's own tree. `rusty:their=CARD` makes Rusty read
the opponents by their card: a `call --batch` pool for each side, since `-c`
is North-South's card and `--ew-card` East-West's.

**Measured:** Rusty playing 21GF-GIB, reading BEN by BEN's card, with
meanings, on the same 2,000 deals, scored −1.379 against −1.375 without the
card. Paired, that is −0.004 a board (95% −0.013 .. +0.006). The card changed
an auction on 2 boards out of 2,000. Rusty's reading of opponents mostly
doesn't look at their card fields, and the meanings already carry the
announced conventions.

**Rusty playing BEN's card** (the same system at both tables) is in §4.

## 3. 10,000 boards on Pavlicek's solved deals

**Setup.** Rusty 21GF-GIB with meanings (the better setup from §1) against
BEN GIB-BBO in default mode, over records **5,000,000 .. 5,009,999** of
Pavlicek's library: 10,000 consecutive records, chosen once. The record
range is written in `deals.pbn`. Board k gets the standard rotation's dealer
and vulnerability. `rbb dd` agrees with the library's own double-dummy table
on all 200,000 cells. Wall time was 8,207 s of bidding, about 2 h 17 min, or
4,386 boards an hour at 4 workers, plus about a minute of double dummy. The
machine was shared with other sessions' compare runs throughout.

| | 10,000 Pavlicek boards |
|---|---|
| IMPs a board to Rusty | **−1.332 (95% −1.439 .. −1.225)** |
| even / odd boards | −1.274 / −1.389 |
| MP% (win/tie/loss) | 41.7% (2,004 / 4,341 / 3,655), 95% 41.0 .. 42.5 |
| errors a board, Rusty: contract / doubling | 5.31 / 1.34 |
| errors a board, BEN: contract / doubling | 4.46 / 0.84 |
| first differing call: BEN minus Rusty, contract errors | −0.69 (95% −0.80 .. −0.59) over 8,424 boards; doubling −0.28 |
| first differing call by call number | 1–4: 4,880; 5–8: 3,134; 9–12: 394; 13+: 16 |
| Rusty read something in BEN's text | 63.8% of 92,280 calls |

| kind | boards | IMPs to Rusty | a board of kind | Rusty won / BEN won |
|---|---|---|---|---|
| same contract | 3,281 | 0 | 0.00 | — |
| doubling only | 69 | −71 | −1.03 | 29 / 40 |
| same contract, other hand | 436 | −8 | −0.02 | 16 / 23 |
| declaring side | 2,338 | −5,744 | −2.46 | 712 / 1,456 |
| strain | 1,956 | −4,041 | −2.07 | 552 / 1,056 |
| game vs part score | 824 | −1,795 | −2.18 | 297 / 526 |
| slam vs game or less | 337 | −1,223 | −3.63 | 123 / 214 |
| level within tier | 759 | −436 | −0.57 | 120 / 204 |

**Reading.** The 10,000 boards agree with the 2,000-board runs, and the
interval is a quarter the width. Rusty loses about 1.3 IMPs a board to BEN.
Of that, 43% is who declares (the competitive auction) and 30% is the
strain. Slams are the costliest per board (−3.6), though there are few of
them.

Per board, Rusty's contract errors exceed BEN's by 0.84 and its doubling
errors by 0.50. At the decision where the tables part, Rusty's side is 0.69
IMPs worse on contract errors, and that decision usually comes in the first
eight calls. This is the yardstick to watch for judgment work against BEN.

**Response time** (10,000-board run, 4 workers):

| robot | median | p90 | max | mean |
|---|---|---|---|---|
| Rusty +meanings | 4.7 ms | 43 ms | 1.2 s | 17 ms |
| BEN | 134 ms | 860 ms | 15.3 s | 307 ms |

BEN's worst calls take seconds even here. In interactive play they would be
noticeable.

## 4. Follow-up: the parser reads EPBot's maximum; Rusty plays BEN's card

Rick ruled on the three open questions (2026-11-28).

- **The card is committed.** `cards/bbsa/BEN-GIB-BBO.bbsa` is a byte-for-byte
  copy of lorserker/ben `BBA/CC/GIB-BBO.bbsa`, from tag v0.9.0.5 (commit
  `5105d309`). Rick: "ben is gpl-3, but this just defines its interface -
  it is for consumers like ours, and we will receive no pushback". The
  source and licence are recorded in `cards/README.md`. It is a stock card,
  so the binaries embed it.
- **The parser reads EPBot's maximum.** `meanings::parse` reads a number
  with a trailing dash as a maximum: "11- HCP" is `hcp<=11` and "6-!H" is
  `H<=6`. The dash in "4-card" is not read that way. There are unit tests,
  and docs/CONTRACT.md names the form. `./dev-build.sh test --workspace`
  passes.

Both runs below use the new binary, on the same 2,000 seed-2 deals as §1.

**Meanings with the new parser.** Rusty 21GF-GIB with meanings scored
−1.377 IMPs a board (95% −1.614 .. −1.140) and 41.4% MP. Before the parser
change the same setup scored −1.375.

- **Paired against the earlier meanings run:** −0.002 a board (95% −0.004 ..
  +0.001). One board changed, by −3 IMPs, in competition.
- **Paired against no meanings:** +0.033 (95% +0.006 .. +0.059), the same as
  before.
- **Recognition rose from 64% to 99.9%** of the 18,392 heard calls: 46%
  agreed with the rule's reading, 42% narrowed it, 7% were unread calls taken
  from the text, 4% matched a name and 1% contradicted the rule. Only 22
  calls read nothing.
- **By clause, reading rose from 59.6% to 89.6%.** What is left carries no
  numbers: "Bidable suit" 2,281, "Nat." 1,748, "NT style" 413, "Takeout
  double" 228, "Preemptive" 189, "Weak natural NM" 175.
- **Rusty now reads nearly everything BEN says, but bids almost the same.**
  The maxima mostly agree with what our rules already infer (a pass shows
  under an opening), or narrow it in ways no later call depends on. The
  meanings gain is the 28 boards of §1, which came from names and lengths.

**Rusty playing BEN's card** (`card=ben:GIB-BBO`, with meanings). This is
the same system at both tables: BEN reads Rusty by that card too, since its
`bba_their_cc` is the same file.

| | 21GF-GIB + meanings | BEN's card + meanings |
|---|---|---|
| IMPs a board to Rusty (95%) | −1.377 (−1.614 .. −1.140) | −1.381 (−1.619 .. −1.144) |
| even / odd | −1.428 / −1.326 | −1.439 / −1.324 |
| MP% | 41.4 | 41.4 |
| contract / doubling errors a board, Rusty | 5.31 / 1.41 | 5.32 / 1.41 |
| first differing call (boards; among calls 1–4) | 1,663; 956 | 1,657; 948 |

**Paired: −0.004 IMPs a board (95% −0.075 .. +0.066).** The auctions changed
on 138 boards (7%), and the changes cancel. Of those 138, by kind at the
BEN-card table:

| kind | boards | IMPs |
|---|---|---|
| strain | 32 | +87 |
| same contract, other hand | 9 | +26 |
| game vs part score | 12 | +14 |
| same contract | 43 | −2 |
| level within tier | 16 | −14 |
| doubling only | 2 | −19 |
| competition | 14 | −26 |
| slam vs game or less | 10 | −75 |

The kind breakdown over all 2,000 boards barely moves:

| kind | 21GF-GIB | BEN's card |
|---|---|---|
| declaring side | −1,248 | −1,272 |
| strain | −873 | −792 |
| game vs part score | −341 | −335 |
| slam vs game or less | −91 | −161 |
| level within tier | −176 | −161 |
| doubling only | −24 | −36 |

**System or judgment: judgment.** Playing BEN's own card closes none of the
1.38 IMPs a board. The two tables still part on 1,657 of 2,000 boards, 948
of them within the first four calls. With the same card, the first
difference is how a hand is valued and which call is chosen: opening or
not, overcall or not, which response. It is not the conventions. The loss
stays where §3 put it, in who declares (competition) and in the strain.

The card does matter for the system's own sequences. Minor Suit Stayman,
Soloway and Forcing 1NT gain in strain (+87 on 32 boards). Slams lose, −75
on 10 boards: BEN's card has Exclusion, Namyats and 5NT pick-a-slam off, and
plays 5NT as an inviting king ask, a key with no field here. So there is no
case for switching Rusty's default card. The work is the core judgment that
`docs/JUDGMENT-LAYER.md` names, measured by the errors at the first
differing call.

## Reproduce

    ./dev-build.sh build --release -p rbb-cli
    M=.rbb-cache/match
    ./cpu-gate.sh python3 probes/tools/match.py --run $M/rusty-vs-ben-2000 --count 2000 --seed 2 --workers 4
    ./cpu-gate.sh python3 probes/tools/match.py --run $M/rusty-meanings-vs-ben-2000 \
        --a rusty:card=21GF-GIB,meanings --pbn $M/rusty-vs-ben-2000/deals.pbn --workers 4
    ./cpu-gate.sh python3 probes/tools/match.py --run $M/rusty-bencard-meanings-vs-ben-2000 \
        --a rusty:card=21GF-GIB,their=ben:GIB-BBO,meanings --pbn $M/rusty-vs-ben-2000/deals.pbn --workers 4
    python3 probes/tools/match.py --run $M/rusty-vs-ben-2000 --paired $M/rusty-meanings-vs-ben-2000
    python3 probes/tools/match.py --run $M/rusty-meanings-vs-ben-2000 --heard
    ./cpu-gate.sh python3 probes/tools/match.py --run $M/rusty-meanings-vs-ben-pavlicek-5000000-10k \
        --a rusty:card=21GF-GIB,meanings --pavlicek 5000000 --count 10000 --workers 4 --resume
    # §4, with the parser change (a355e3d):
    ./cpu-gate.sh python3 probes/tools/match.py --run $M/rusty-meanings2-vs-ben-2000 \
        --a rusty:card=21GF-GIB,meanings --pbn $M/rusty-vs-ben-2000/deals.pbn --workers 4 --resume
    ./cpu-gate.sh python3 probes/tools/match.py --run $M/rusty-bencard-play-meanings2-vs-ben-2000 \
        --a rusty:card=ben:GIB-BBO,meanings --pbn $M/rusty-vs-ben-2000/deals.pbn --workers 4 --resume
    python3 probes/tools/match.py --run $M/rusty-meanings-vs-ben-2000 --paired $M/rusty-meanings2-vs-ben-2000
    python3 probes/tools/match.py --run $M/rusty-meanings2-vs-ben-2000 --paired $M/rusty-bencard-play-meanings2-vs-ben-2000

BEN comes from `.rbb-cache/ben/ben-0.9.0.5` in the main checkout
(`probes/ben/README.md`). The Pavlicek deals come from
`../rpdd-library/rpdd.zrd`.
