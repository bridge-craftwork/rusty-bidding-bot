# The Brill card for Thorvald (2026-12-06)

Thorvald Aagaard asked for our Brill card as a BBA `.bbsa` and probed our
seat server (card `Brill`, `cards/json/Brill.json`) against a GIB 2/1 card
he built; he found eight differences. Rick's standing ruling: the Brill
card follows what Brill plays, not GIB, where they differ. This note asks
Brill what it plays for the items in question and says what the Brill
card should change. **Nothing in `Brill.json` has been changed here**: the
recommendations are for Rick.

Method: local Brill (`scripts/brill-local.sh`, image
`sha256:326fa2343a1b...`, Brill 0.1.0+20261205.1013.gdd85e0c), `GET /explain`
for each auction and its alternatives (dealer N; answers cached under
`.rbb-cache/brill-local/326fa2343a1b/explain/`), and `GET /bid` with
made-up hands where the reading alone was not enough (dealer N, none vul,
IMP, Brill's own system). Our side: `rbb bid rules -c cards/json/Brill.json
--call X`, and the same with `--set` for the proposed change.

## Verdicts

| Item | Auction | Brill plays | Our Brill card plays | Recommended `Brill.json` change |
|---|---|---|---|---|
| 2 | 1♣–(1♦)–2♠ | Strong jump shift: 6+ ♠, 13+ total points, single-suited, game forcing | Weak jump shift, 6+ ♠, 2-7 HCP | `competitive.jump_shift_after_overcall = "strong"` (keep `vs_to_double.jump_shift = "weak"`: Brill's 1♣–(X)–2♠ is 6+ ♠, 6-9) |
| 6 | P–P–1♠–P–2♣ | Reverse Drury: opener's 2♠ minimum (12-13), 2♦ a full opening (13-14), 4♠ 15+ | Standard Drury: 2♦ sub-minimum, 2♠ 13-14 | `major_openings.drury.reverse = true` |
| 1 | 1♥–(1♠)–3♥ | Preemptive: **4+** ♥, 2-8 HCP (4♥ 5+ ♥, 0-8; 2♠ cue limit+ with 3+; 3♠ splinter) | Preemptive with **5+** ♥, under 8 | None: no card field reaches it (`jump_raise_after_overcall.weak` leaves it alone). A rule question in the pack: allow four trumps for the preemptive jump raise over an overcall |
| 7 | 1♠–2♥–3♣, 1♠–2♦–3♣ | Extras: 4+ ♣ and 15+ total points (after 2♥) / 14+ HCP (after 2♦). With a minimum Brill rebids 2♠ (5+, any strength; 2♦–2♥ is any 4+ ♥, 2NT 12-14 balanced) | Bergen style: 3♣ 4+ ♣, no extras promised; 2♠ shows six | `major_openings.two_over_one.rebid_style = "lawrence"` (3♣ "4+ clubs, extras", 2♠ 5+ any, 2NT balanced with stoppers) |
| 8 | P–1♦–1♠–P–3♣ | No fit jump. 3♣ is Brill's unpassed-hand rule (14+ HCP, 5+ ♣, forcing), impossible for a passed hand; **3♦ is a mixed raise** (4+ ♠, 7-9 TP, forcing to 3♠), 2♦ a limit raise or better (10+, 3+ ♠), 3♠ preemptive (4+, ≤7), 4♠ to play with shortness | 3♣ fit-showing jump (4+ ♠, 5+ ♣ with an honour, 10+); 3♦ mixed raise, 2♦ cue raise as Brill | `competitive.fit_showing_jumps.play = false` (Brill plays no fit jumps in the positions probed: 1♥–(1♠)–3♦ is only "inferred" by Brill, 6+ ♦ competitive). With it off we have no 3♣ there, which is what Brill's partner can read |
| 5 | 5NT king ask after RKCB | **Specific kings**: 6♣ the ♣K, 6♦ the ♦K without the ♣K, 6♥ the ♥K without the minor kings, 6♠ none, 7♠ with a grand in view | Number of kings (6♣ none, 6♦ one, ...) | `bidding_conventions/roman_keycard:king_ask_specific = true` (checked with `--set`: 6♣ "the club king", 6♦ "the diamond king, not the club king") |

Notes per item:

- **Item 2.** `/bid`: 6 ♠ and 17 HCP bids 2♠ ("Strong jump shift"); 6 ♠
  and 4 HCP passes; 6 ♠ and 7 HCP bids 1♠. 3♠ has no rule in Brill
  (`requires: false`). With `jump_shift_after_overcall = strong` **our
  rules have no 2♠ at all** after 1♣–(1♦) (0 rules), so we would stop
  bidding the weak 2♠ but would not read partner's strong one: a rule
  gap to fill in the pack (a strong jump shift in competition) if Brill
  partners bid it often.
- **Item 6.** Brill's /explain also lists 2♥ after P–P–1♠–P–2♣ as an
  inferred game try (12-21, forcing). With `drury.reverse = true` our 2♦
  reads "Reverse Drury: a full opening, 13-14", 2♠ "sub-minimum": the
  same split as Brill's.
- **Item 1.** `/bid`: 4 ♥ with 4 or 7 HCP bids 3♥; 4 ♥ with 9 HCP bids 2♠;
  3 ♥ with 8 bids 2♥.
- **Item 7.** `/bid`: 5-4 with 12 HCP rebids 2♠ after both 2♦ and 2♥;
  5-4 with 16 HCP bids 3♣ after 2♦. The stored `.bbsa` already carries
  BBA's `Strength Lawrence structure = 1` in passthrough (no card field
  is mapped to it); it may well be BBA's switch for this, but the map
  should say so, not a guess (convention-card's `bbsa-map.toml`).
- **Item 8.** `/bid` as a passed hand after P–1♦–1♠–P: 4 ♠ and 8 HCP bids
  3♦ (mixed raise); 3 ♠, 9 HCP, 5 ♣ bids 2♦; 4 ♠, 5 ♣, a singleton, 10 HCP
  bids 4♠. Brill's 3♣ by a passed hand has no meaning it could hold; to
  Thorvald: 3♣ here is a natural strong jump in Brill's rules and does
  not know the advancer passed.
- **Item 5.** Brill's `/explain` gives the *count* reading first ("One
  side king (KingAnswersCount)", priority 18) and the specific reading
  second, but its `/bid` answers specific kings with every hand tried
  (♣K alone: 6♣ "King of clubs"; ♦K alone: 6♦; ♥K alone: 6♥; no king:
  6♠). The count rules are behind `conventionsettingtrue('RKC0314_x',
  'KingAnswersCount', false)`, which is off in Brill's system: worth
  telling Thorvald that /explain does not apply that setting.

## Round trip and the stored `.bbsa`

`cards/bbsa/Brill.bbsa` was refreshed from `Brill.json` with `rbb card
export-bbsa` (the only change: `Imposible 2S = 1`; the file keeps its CRLF
lines and no final newline). `rbb card import-bbsa` of the new file maps
146 keys and keeps 26 in `bba_passthrough` (the same 26 `Brill.json`
carries); exporting the imported card again gives the same file byte for
byte. The fields lost on the way to `.bbsa` are the ones below.

## What a `.bbsa` cannot say

Each field of `Brill.json` was changed alone and exported; these changed
nothing in the `.bbsa` (BBA has no key for them, or our map has none):

| Field (`Brill.json`) | Value | What it changes in our bidding |
|---|---|---|
| `general.system` | `brill` | Brill's own treatments where our rules carry one (about ten places: Truscott 2NT over a minor, Texas over a 3NT opening, Gerber in places, 1♣–1♠–2♣–2♦ natural, 1M–1NT–2NT–3♣ may stop in 3♦, the 1NT overcall and 3NT treatments) |
| `general.system_category` | `two_over_one` | Only `sayc` and `acol` reach BBA's `System type`; 2/1 and Standard American export alike |
| `general.forcing_opening_1c` / `forcing_opening_2c` | off / on | Whether 1♣ is a strong forcing opening, whether 2♣ is the strong artificial one |
| `major_openings.five_card_majors`, `min_length_1st_2nd` | on, 5 | Five-card majors in first and second seat (four allowed otherwise) |
| `major_openings.two_over_one.game_force` | on | A 2/1 response is game forcing |
| `major_openings.two_over_one.rebid_style` | `bergen` | Opener's rebid after a 2/1 (item 7); BBA's `Strength Lawrence structure` / `Shape Bergen structure` are unmapped |
| `major_openings.bergen_raises.reverse` | off | Which of 3♣/3♦ is the constructive and which the limit raise |
| `major_openings.jump_raise.mixed` | off | 1M–3M as a mixed raise (BBA has only inviting and blocking) |
| `minor_openings.one_club.art_forcing` | off | An artificial forcing 1♣ |
| `notrump.stayman.play` | on | Stayman itself (BBA always plays it) |
| `notrump.minor_transfers` | `two_nt_three_c` | Only on/off reaches BBA; the 2♠/2NT style is not told apart |
| `notrump.three_nt.range_min` / `range_max` | 25-27 | The 3NT opening's range |
| `nt_overcalls.direct.range_min` / `range_max` | 15-17 | The direct 1NT overcall's range |
| `nt_overcalls.balance.range_min` / `range_max` | 11-15 | The balancing 1NT's range |
| `other_conventions.two_way_nmf_by_passed_hand` | off | Two-way NMF by a passed hand |
| `preempts.vul_one_honour` | on | A vulnerable preempt may have one top honour (Brill does) |
| `vs_to_double.jump_shift` | `weak` | Responder's jump shift over a takeout double (1♣–(X)–2♠ weak, 6-9) |

Fields the recommendations add that no `.bbsa` key carries either:
`roman_keycard:king_ask_specific` (item 5; BBA's `King ask by 5NT` says
only that 5NT asks) and `jump_raise_after_overcall`. The Walsh nuance:
BBA's `Walsh style` is on in the card, but BBA still bids 1♦ over 1♣ with
four diamonds and a major, so our rules read `one_club_responses`
(`up_the_line` / `walsh`), which no `.bbsa` key sets; `Brill.json` leaves it
at the default (`up_the_line`).
