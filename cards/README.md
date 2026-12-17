# Stock cards

`bbsa/*.bbsa` are the stock cards: embedded by `crates/assets`
(`rbb_assets::card("SAYC")`), listed by the WASM build (`stock_cards`), named
by `rbb ... -c`/`--ns-card` and `.test` `card` lines, and valid BBA cards.
They are read with the names of the rules in use (the pack's conventions and
settings) and convention-card's `.bbsa` map (`spec/formats/bbsa-map.toml`). The BBA ones (`21GF-*`, `Basic-Bridge`,
`Precision*`) are copies of `Practice-Bidding-Scenarios/bbsa/`.

`json/*.json` are the sources of the cards made here, in the card vocabulary:
`rbb card check json/X.json`, then `rbb card export-bbsa json/X.json -o
bbsa/X.bbsa`. A JSON card says more than its `.bbsa`: a field with no `.bbsa`
key (weak jump overcalls, the 1NT overcall range, negative doubles through 2♠,
...) does not survive the export, and the stock card falls back on the
rules' default for it. Use the JSON (`-c cards/json/SAYC.json`) where that
matters.

Made 2026-10-10 for Thorvald Aagaard's Brill round robin, whose Seat Robot
API names each side's system (`ourSystem` / `theirSystem`:
`../rusty-seat-service/docs/seat-api.txt`).

## SAYC

The ACBL Standard American Yellow Card as its booklet publishes it ("ACBL
Standard Yellow Card System Booklet"; text used:
<https://www.sao.ru/hq/dim/bridge/biddings/natural/bridgebsysyellowcard.html>).
Built from `Basic-Bridge` (BBA's SAYC preset, `System type = 1`). Each setting
and the booklet line behind it:

| Setting | Booklet |
|---|---|
| `System type` sayc: 5-card majors, 2/1 forcing one round, 2♣ strong | "1♥ and 1♠ openings show a five-card or longer suit"; "2♣, 2♦ = 11 points or more"; "A 2♣ opening shows at least 22+ points" |
| 1NT 15-17, may hold a five-card major; 2NT 20-21; 3NT 25-27 | "1NT = 15-17", "2NT = 20-21", "3NT = 25-27", "can be made with a five-card major or minor suit" |
| Stayman, non-forcing (JSON) | "2♣ is 'non-forcing' Stayman" |
| Jacoby transfers (implied by every .bbsa) | "2♦ is a transfer to hearts, 2♥ is a transfer to spades" |
| `Super acceptance after NT` | "3♥ = 17 points and four-card heart support" |
| `Transfers if RHO doubles` on, `... bids clubs` off, no Lebensohl | "If the opponents double, all conventional responses are 'on'"; "If the opponents bid over your 1NT opener, Stayman and transfers are 'off'" |
| `minor_transfers = relay` (JSON only, see gaps) | "A 2♠ response requires the 1NT bidder to rebid 3♣" |
| `1N-3D natural`; Texas off | "3♣, 3♦ = invitational to 3NT with a six-card or longer suit"; 4♦/4♥ transfers only over 3NT |
| 2NT: 3-level transfers (JSON) | "3♦, 3♥ = Jacoby transfers" |
| `Gerber`, not only over openings | "4♣ IS GERBER OVER ANY 1NT OR 2NT BID BY PARTNER INCLUDING A REBID" |
| `Quantitative 4NT` | "A direct raise of 1NT to 4NT is natural and invites 6NT" |
| `Blackwood 0123` (plain), `King ask by 5NT` | "Blackwood 4NT ... 5♣ = 0 or 4 aces ..."; "5NT is then used to ask for kings" |
| `Jacoby 2NT` | "2NT = Game-forcing raise ('Jacoby 2NT'), 13+ dummy points" |
| `1M-3M inviting` | "3♥ = limit raise (10-12 dummy points...)" |
| `Strong jump shifts 2` and `3`, `Inviting Jump Shifts` off | "2♠, 3♣, 3♦ = strong jump shifts" |
| Forcing 1NT off | "1NT = 6-10 points ... NOT forcing" |
| Inverted minors off; 1m–2NT game forcing 13-15, 3NT 16-17 (JSON) | "There is no forcing minor-suit raise"; "1♣ -- 2NT = 13-15, game forcing"; "3NT = 16-17" |
| Weak 2♦/2♥/2♠, 2NT feature ask, Ogust off, new suit forcing | "Weak two-bids show a six-card suit ... 5-11 HCP"; "bids another suit to show a 'feature'"; "A new suit response is forcing one round" |
| `Fourth suit` (one round) | "If it is a fourth suit in the auction, it may be artificial" (a one-round force) |
| `Michaels Cuebid`, `Unusual 2NT` | "(1♦) -- 2♦ = at least 5-5 in the majors"; "(1♠) -- 2♠ = at least 5-5 in hearts and a minor"; "A jump overcall of 2NT shows at least 5-5 in the lower two unbid suits" |
| Overcalls 8-16, weak jump overcalls (JSON) | "Overcalls show 8-16 points"; "Jump overcalls are preemptive" |
| 1NT overcall 15-18, balancing 10-15 (JSON) | "A 1NT overcall shows 15-18 points"; "A reopening 1NT ... shows 10-15 points" |
| Negative doubles through 2♠ (JSON) | "Negative doubles are used through 2♠" |
| Takeout doubles of preempts through 4♦ (JSON) | "Doubles are for takeout over opening partscore bids (4♦ or lower)" |
| `Jordan Truscott 2NT`; redouble 10+, 1-level new suit forcing, 2-level not, jump shifts weak (JSON) | "2NT = limit raise (at least 10 points) -- or better"; "Redouble = 10 points or more"; "1♥, 1♠ = forcing"; "2♣ = non-forcing"; "2♥, 2♠, 3♣ = six-plus-card suit, like a weak two-bid" |
| `1X-(Y)-2Z forcing`, `1X-(1Y)-2Z strong` | "Bids mean the same thing they meant without the intervening bid" |
| SOS redouble (JSON) | "SOS, requesting a different suit, if your side is doubled for penalty ... at the three level or lower" |
| Off, as the booklet does not have them | Responsive and support doubles, splinters, Drury, Bergen, NMF, Checkback, Smolen, Texas, Lebensohl, Cappelletti (natural vs 1NT), DOPI/ROPI, Walsh (up the line), `Cue bid` (control bids) |
| Carding: standard attitude and count | "high encourages, low discourages" |

Coverage (`rbb card coverage`): 96% of the `.bbsa` (25 read, 1 ignored:
`Strong jump shifts 3`; 2 keys with no field), 53% of the JSON (the JSON
records the booklet's ranges and lengths, which no rule reads yet).

## Natural

The plainest card: SAYC's openings (5-card majors, 15-17 1NT, 2NT 20-21, strong
2♣, weak twos with the 2NT feature ask), Stayman, plain Blackwood with the
5NT king ask, quantitative 4NT, negative and takeout doubles, natural
overcalls (weak jump overcalls), strong jump shifts, limit raises, and every
other convention off: no Jacoby 2NT, Michaels, Unusual 2NT, Jordan 2NT,
Gerber, inverted minors, fourth suit forcing, NMF, splinters, Drury, Texas,
super-accepts, Lebensohl, control bids, responsive or support doubles. The
JSON also turns the Jacoby transfers off (1NT–2♥ to play), and the rules
then fall back on natural responses to 1NT.

Its `.bbsa` cannot: **BBA plays Stayman and Jacoby transfers on every card**
(`bbsa-map.toml` `[implied]`), so `Natural.bbsa` transfers over 1NT and 2NT
(that is what BBA plays with it). Our engine plays the JSON whenever a stock
card has one (`rbb_assets::card_json`, the `.test` runner, `rbb` and the
WASM build, 2026-10-10), so the stock `Natural` is transfer-free everywhere
but in BBA. Coverage 94% (`.bbsa`), 54% (JSON).

## Natural-4CM

`Natural` with four-card majors (`System type = 4`, acol: 1♥/1♠ may be four
cards in every seat), for natural four-card-major systems (Vienna, Pidgin's
natural bot). **Our rules do not read the major's length yet**
(`major_openings.min_length_*` are "switched on that no rule reads"), so we
bid it exactly as `Natural`; it is right for BBA and as a description of the
opponents' system only. Coverage 84% (`.bbsa`).

## Brill

What the Brill robots play, for the Brill dailies, where Rusty sits South
with three Brill robots (partner and both opponents). Built from `21GF-GIB`
(Brill's system is a GIB-style 2/1) with the card-level differences that
`probes/tools/brill_probe.py` found against Brill's own explanations
(Thorvald Aagaard's public Brill service, `/explain`, answers cached in
`.rbb-cache/brill-service/explain/`, 2026-10-15). Each setting and Brill's
rule text behind it:

| Setting | Brill /explain |
|---|---|
| `notrump.minor_transfers.style = two_nt_three_c` (2NT clubs, 3♣ diamonds, always completed; `transfers.two_nt_clubs`, `three_c_diamonds` on, `two_s_clubs` off) | 1NT–2NT "MinorTransfer" `C >= 6 and (hcp >= 13 or hcp <= 7 or shouldinvestigateslam('C'))`; 1NT–3♣ the same with `D >= 6`; the completions 3♣ / 3♦ `true`, no super-accept |
| `notrump.minor_suit_stayman.play` | 1NT–2♠ "MinorStayman -- both minors, no 4-card major" `C >= 5 and D >= 4 and H <= 3 and S <= 3 and totalpoints >= 10`; answers 2NT `min and D <= 3 and C <= 3`, 3♣/3♦ "Shows 4+ minor", 3NT `max`, 4♣/4♦ "Shows 5+" |
| `notrump.minor_suit_stayman.over_2nt` on, `two_nt.minor_transfers` off | 2NT–3♠ "MinorStayman" `C >= 4 and D >= 4 and CombinedPointsMin >= 31` or `C >= 5 and D >= 5 and CombinedPointsMin >= 25`; no 3♠ relay |
| `notrump.jacoby_transfers.super_accept_doubleton` (and `super_accept`) | 1NT–2♦–2♠ "Superaccept, doubleton" `max and S <= 2 and hearts > 3`; 2NT "Superaccept, no doubleton" `max and ExplicitShape == '3=4=3=3'` |
| `notrump.three_nt.range_min/max = 25/27` | 3NT opening "Balanced hand, 25-27 HCP" |
| `nt_overcalls.direct.range 15-17`, `balance.range 11-15` | "Overcalling 1Mi with 1N" "15-17" `hcp>= 15 and hcp<= 17`; "Balancing 1Mi Opening" `hcp >= 11 and hcp<= 15 and balish` |
| `general.soloway.play` | 1m–2♥ "Soloway" `hcp >= 16 and (solid('H') or semisolid('H') or H >= 7) and singlesuited and controls >= 4` (and the 5-4 and 6-card balanced types) |
| `preempts.namyats.play` off | 4♣/4♦ openings are natural: "Preemptive_4_Level_Openings" `C >= 8 and hcp>= 5 and hcp<= 11 and loserlevel >= 3 and H <= 4 and S <= 4` (or `C >= 7 ... loserlevel >= 4`); at the table, 2026-10-14 IMP board 5, Brill opened 4♣ with KJT8763 in clubs |
| `general.system = brill` | Turns on Brill's rule-level treatments (below) |

As 21GF-GIB and checked against Brill: 15-17 1NT, Stayman and Smolen,
Jacoby transfers, Texas, 1NT–3♦/3♥/3♠ splinters ("SplinterOver1N"),
Cappelletti and a penalty double of 1NT, Gerber, quantitative 4NT,
inverted minors, Jacoby 2NT, splinters, two-way game tries
("TwoWayGameTrySpades": 2NT shortness, 3x help suit), Drury, Jordan 2NT,
Lebensohl over their overcall of 1NT and after doubling a weak two, NMF,
fourth suit, support doubles, Michaels and the Unusual 2NT, weak twos with
the 2NT feature ask, inviting jump shifts to three of a minor (1M–3m
"Nat, Inv, 10-12 hcp"), no Gambling 3NT.

Kept from 21GF-GIB against Brill's label: 1M–1NT is not forcing on the
card. Brill calls it "Forcing" and its opener bids a three-card minor over
it, but `one_nt_response.forcing = true` measured slightly worse in the
probe (bids agreeing 66.0% -> 65.8%); a question for Rick.

**Rule-level treatments** (`general.system = brill`): what no card field
says. `general.style` has no value for them (convention-card's options are
`standard` and `bba`), so until it takes a `brill` value the rules key on
the text field `general.system`, which only this card sets. Each is in its
module's notes ("Brill"), with Brill's rule text:

- weak twos: no five-card side major, a four-card one allowed (preempts);
  three-level preempts likewise; 4♣/4♦ natural preempts with eight (or
  seven and a void), 5♣/5♦ with nine (we had no natural 4m opening);
- the transfer completion denies four trumps (but a minimum 4-3-3-3); 3M
  is four trumps and a minimum, 2NT a maximum 4-3-3-3 (jacoby-transfers,
  super-accept, superaccept-doubleton);
- the limit raise 1M–3M has four trumps; three-card limit raises bid 1NT
  first (responses);
- Soloway has 16+ HCP (responses);
- the 1NT overcall may be semi-balanced with a five-card major (overcalls);
- Cappelletti: 10+ HCP, 2♦ five-five in the majors (cappelletti);
- 3NT opening without a five-card major (strong-openings);
- Jordan 2NT with three trumps (vs-takeout-double);
- Gerber over 3NT, where 4♣ is no jump: over a 3NT opening, and over
  opener's 3NT rebid after 2♣ (2♣–2♦–3NT, 2♣ (overcall) P P 3NT, 2♣ P 2♦
  (overcall) 3NT). Our default needs a jump for Gerber (Rick, 2026-10-31)
  and reads 4♣ over 3NT as a club slam try (gerber, over-3nt).

Measured (`brill_probe.py report --card Brill`, the top 2000 corpus
auctions, our reading against Brill's): see the commit messages and the
modules' notes. The dailies so far (`brill_replay.py --card Brill`,
224 boards to 2026-10-14, South ours, the other seats Brill's `/bid`):
IMP +0.53 ± 0.26 a board over the actual results (21GF-GIB: +0.20 ±
0.17), MP +0.8 ± 1.1% (21GF-GIB: -0.3 ± 0.8). The `.bbsa` (`bbsa/Brill.bbsa`, exported from the JSON)
loses the ranges, the 1NT overcall and `general.system`, which have no
`.bbsa` key; our engine plays the JSON.

## Brill-GIB-BBO

Brill playing the GIB-BBO system, as on the Brill dailies (`.51`, always
GIB-BBO partners). Rick (2026-12-13): Brill's two systems are two cards.
`Brill` is Brill's own default system; `Brill-GIB-BBO` is `json/Brill.json`
with the differences GIB-BBO shows. For now the only difference is
`roman_keycard.self_correct = never`: a GIB-BBO partner passes the asker's
sign-off after an ambiguous keycard answer, so the asker settles it himself
(`we.keycards_assume_high`; Brill board 6, 2026-12-11). Later GIB-BBO
differences go here. `bbsa/Brill-GIB-BBO.bbsa` is a copy of `bbsa/Brill.bbsa`:
the setting has no `.bbsa` key.

## BEN-GIB-BBO

The card BEN (lorserker/ben, the neural-network robot) consults for its
`GIB-BBO` config: `bba_our_cc` and `bba_their_cc` in `src/config/GIB-BBO.conf`.
EPBot uses it to explain every call BEN makes, and BEN uses it when it asks
EPBot for a call. BEN's bidding itself comes from a network trained on
GIB-on-BBO auctions, so the card is the nearest written description of what
BEN plays, not a full one.

- Source: <https://github.com/lorserker/ben/blob/5105d309fb397cfee0c2be326305a2f9703e22ed/BBA/CC/GIB-BBO.bbsa>
  (`BBA/CC/GIB-BBO.bbsa`, tag `v0.9.0.5`, commit `5105d309`), copied
  byte for byte (git blob `2285396d`, the same as on `main` on 2026-11-28).
- Licence: BEN is GPL-3.0. Rick (2026-11-28): "ben is gpl-3, but this just
  defines its interface - it is for consumers like ours, and we will
  receive no pushback." So the file is committed here unchanged, credited
  to BEN.
- Coverage (`rbb card coverage`): 98%. One setting is switched on that no rule
  reads (`notrump.one_nt.allow_6_minor`), and five keys have no field:
  1NT opening NT style, King ask by 5NT inviting, Natural 3N entering style,
  Strength Lawrence structure, Two suit takeout double.
- Against `21GF-GIB` it differs on 54 of 174 keys. BEN has Forcing 1NT,
  1NT–2♠ Minor Suit Stayman and 1NT–2NT to clubs, Soloway jump shifts,
  Maximal doubles, strong 1X–(1Y)–2Z, fourth suit game forcing, and Minor
  Suit Stayman over 2NT. It has Drury, Exclusion, Namyats, the 4NT opening,
  Lebensohl after 1m, Walsh and Unusual 4NT off.
- Used by `probes/tools/match.py` (`card=ben:GIB-BBO`, `their=ben:GIB-BBO`;
  the committed file first, then BEN's own tree). Measurements are in
  `docs/reviews/2026-11-28-rusty-vs-ben.md`.

## Our settings on BBA's and BEN's cards: 21GF-GIB.json, BEN-GIB-BBO.json

`json/21GF-GIB.json` and `json/BEN-GIB-BBO.json` are their `.bbsa`
(`rbb card import-bbsa bbsa/X.bbsa --rules ../bridge-common-conventions`)
plus settings no `.bbsa` key carries, so `rbb -c 21GF-GIB` (and the
`.test` runner, the WASM build, `match.py`, `brill_replay.py`) plays them.
The `.bbsa` stays BBA's card, byte for byte. When the `.bbsa` changes
(a corpus refresh), import it again and set these again:

- `preempts.vul_one_honour = true`: vulnerable, a weak two or a
  three-level major preempt on one of A K Q with 6+ HCP (Rick,
  2026-12-05, decisions group 3b; the pack's
  `rules/base/preempts.notes.md`). Also on in `json/Brill.json`. Off by
  default, so 21GF-DEFAULT and the textbook cards keep the good suit.

- GIB's tree, 2026-12-14 (Rick, "follow GIB on the GIB card", the GIB gap
  scan; the pack's notes name each): `minor_suit_transfers.style =
  two_nt_three_c` with `minor_suit_stayman` on over 1NT (2S Minor Stayman,
  2NT a transfer to clubs, 3C to diamonds), `jacoby_transfers.
  super_accept_doubleton`, and `splinters.opener_three_level` (opener's
  jump below responder's major, 1C-1H-3D, is a splinter). The last needs the
  pack that has the treatment (bridge-common-conventions `gap-fix-b`);
  older rules read the field as unknown and play the natural jump shift.

`rbb compare` reads Practice-Bidding-Scenarios' own `bbsa/` (BBA's
cards), not these: there 21GF-GIB plays the field off unless the run sets
it (`--ew-set preempts.vul_one_honour=true` for the random deals'
East-West).

## Tuning profiles: `metadata.tuning`

A card JSON may name the tuning profile it plays (rule language 3;
docs/CONTRACT.md, "Tuning"): `"metadata": {"name": "Brill", "tuning":
"brill"}`. Card metadata is not card vocabulary, so it stays out of the
editor's fields and the `.bbsa` export, and the editor keeps it on a
round trip. The profile is the rules' `tuning/<name>.toml`: values the
rules read as `tuning.*` and, in its `[card]` table, card fields it plays
where the card is silent. `rbb card check json/X.json --rules <pack>`
names the profile and refuses one the rules do not have.

A `.bbsa` card has no such place: the tools take the profile per side
instead (`--tuning P`, `--ns-tuning P`, `--ew-tuning P`, `--set
tuning=P`; WASM `cards.tuning`; a `.test` card line's `tuning=P`), and an
explicit choice wins over the card's. During the migration a card that
names none plays the profile its `general.style` (`bba`, `gib`,
`standard`) or `general.system = brill` names, when the rules have one.
The stock card JSONs get their profiles (`Brill.json` `brill`,
`21GF-GIB.json` `gib`, `BEN-GIB-BBO.json` `ben`) once the pack has them
(docs/phase-a/tuning-layer.md, step 3).

## Standard-Modern-Precision

Daniel Neill's Standard Modern Precision (SMP), 2nd ed., Master Point Press
(Rick's private copy: cited by page, never quoted). Built from BBA's
`Precision-14-16` (1NT 14-16, as SMP's table, p. 12) with these choices:

| Setting | SMP |
|---|---|
| `bidding_conventions/precision_1c`, responses `strength`, 16+ (17+ balanced), passed-hand positives | 1♣ 16+/17+ balanced; 1♦ 0-7, 1♥ 8-11, 12+ natural (pp. 13, 15, 36, 45; App. D, p. 202) |
| `precision_2d:shapes = with_4315` | 2♦ 4414, 4405, 4315, 3415 (p. 12) |
| `Kickback 0314` on (RKCB 0314 one above four of the trump suit) | Kickback Roman Keycard Blackwood, pp. 95-98 |
| `bidding_conventions/xyz` on; `checkback` off (the .bbsa: `Checkback`, `Two Way New Minor Forcing` and `Two suit takeout double` 0) | XYZ two-way checkback Stayman (Part 2, p. 109) |
| `precision_1c.major_responses = two_over_one`, `major_openings.one_nt_response.forcing` | over 1♥/1♠ a two-over-one response is game forcing and 1NT is forcing, as on the 2/1 cards (Rick 2026-12-16) |
| 1NT 14-16, Precision 2♦, Bergen, Cappelletti, Michaels/Unusual, Gambling 3NT | as BBA's `Precision-14-16`; Gambling 3NT, p. 12 |

Serious 3NT / Last Train and the implied cue bid are always on in the rules
(no card field). Part 3 options (1♥ denying five spades, 1♣-1NT 5+ hearts,
SMP Jacoby 2NT, ...) are off. The `.bbsa` (`bbsa/Standard-Modern-Precision.bbsa`)
is exported from the JSON: it carries the BBA keys only; our engine plays the
JSON, which names the strong club and the 2♦ shapes. Needs the pack's
`precision` branch (rules number 205+ once merged).

## Standard-Modern-Precision-KK

Display name "Standard-Modern-Precision + KK" (`metadata.display_name` in
the JSON; the stock name is the file name and the `-c` argument, which
cannot hold a space or a `+`). It is `json/Standard-Modern-Precision.json`
with `bidding_conventions/kk_relay` switched on and nothing else changed:
KK Relay (McCallum and Woolsey) over the Precision 1♣ positive. Its two
treatments take the pack's defaults, `control_ask` and `denial_cuebids`
both on, as docs/kk-relay-design.md section 5 intends. Design, status and
what is built so far: docs/kk-relay-design.md.

`kk_relay` has no `.bbsa` key (BBA plays none of it), so
`bbsa/Standard-Modern-Precision-KK.bbsa`, exported from the JSON, is
identical to the SMP card's: it only gives the card a name in the stock
listing (the WASM `stock_cards` and the seat service list the `.bbsa`
names). Every consumer plays the JSON when a stock card has one
(`rbb_assets::card_json`: the CLI, the `.test` runner, the WASM build, the
seat service), so KK is on wherever the name is chosen. A `.bbsa` taken
from this card elsewhere is plain SMP.

## Known gaps (fields or mappings missing)

For a convention-card pull request:

- No `.bbsa` key turns Stayman or Jacoby transfers off (`[implied]`), so no
  stock card can be transfer-free. A non-BBA key, or JSON stock cards, would
  do it.
- `notrump.minor_transfers.style = relay` (SAYC's 2♠ to 3♣) has no `.bbsa` form:
  the `[[derived]]` rule turns every `.bbsa` without BBA's 2♠/3♣ transfer
  pair into `none`. The stock SAYC therefore has no 2♠ relay (the JSON has).
- SAYC items with no field at all: the Grand Slam Force (jump to 5NT), the
  cue bid of their overcall over our 1NT as Stayman, 3♣/3♦ over 1NT
  invitational with six, 1M–3NT 15-17 with two-card support, 1M–4M weak with
  a singleton, Gerber's 5♣ king ask, the overcaller's cue-bid response asking
  about quality, "a double of their convention shows 10+".
- Fields with no `.bbsa` key (lost in the export; the rules' defaults apply):
  `overcalls.jump`, `nt_overcalls.*`, `doubles.negative.*`,
  `vs_to_double.*`, `vs_preempts.*`, `minor_openings.two_nt_response`,
  `notrump.stayman.forcing`, `notrump.jacoby_transfers.over_2nt`,
  `other_conventions.sos_redouble.play`, the weak-two ranges.

## Questions for Rick (decisions taken)

1. Natural without transfers: the stock `.bbsa` cannot say it. Taken: the
   stock Natural transfers (as BBA's would); the JSON does not. Should stock
   cards also come as JSON (embedding `cards/json/`), or should
   convention-card map a key that turns the implied fields off?
2. Control bids (`Cue bid`) are off on SAYC and Natural: the booklet slams
   by Blackwood and Gerber only. GIB's SAYC on BBO does cue-bid. Keep off?
3. Texas off on SAYC: the booklet has 4♦/4♥ transfers only over 3NT.
4. Natural-4CM is only a label for us until the rules open four-card majors.
5. Seat API names: `SAYC` and `Natural` are these cards; `21GF` would be
   `21GF-DEFAULT` and `21GF-GIB` is the stock card of that name. Aliases
   belong in the seat service, not here.
