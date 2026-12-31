# The contract between the engine and the conventions

The engine (`rbb-engine`, `bidspec`, the `rbb` tools, the workbench, the
WASM build) and the conventions (the `.bid` rules with their `.test` and
`.notes.md` files) live in two repositories, so that others can write
convention scripts against a stable engine. The rules are in
[bridge-common-conventions](https://github.com/bridge-craftwork/bridge-common-conventions), a convention pack,
whose own `docs/CONTRACT.md` says how a pack is laid out and published;
this repository compiles in a copy of its published snapshot
(`pack/pack.json`, refreshed by `scripts/sync_pack.py` at a release). The
probe specs stay here, in `probes/`. This document is what
each side may rely on. The first half is what the engine promises; the
second is what a good convention file does.

## Part 1: what the engine provides

### The language, and its version

The grammar and the model are in [LANGUAGE.md](LANGUAGE.md). This engine
reads **rule language 11** and still reads 10 down to 1: `rbb --version`
prints it (`rbb 0.30.0 (rule language 11)`), and so does the last line of
`rbb bid check`. Language 8 added `we.captain`, language 9 `we.game`
("Tools for a conventions author" below has a section for each) and
language 10 puts the jacks into the honour set (`has(J,x)` is known, see
"Honours" below), `relay.controls`, and the relay answer function
(`relay.answer`, `sets relay=`, the `partner.relay.*` terms; "Relay
answers" below), `sets captain=me` (captaincy by agreement, "State: `sets` and
questions" below), `step(1 skip long6)` (the KK asker's relay steps over a game bid in the
teller's long suit, LANGUAGE.md 5), the KK relay terms (docs/kk-relay-design.md); no earlier
file loads differently, but a file
that reads a jack (`has(J,x)` in a `shows`) is read with the jack known.

**Language 12 is language 11 plus the choice of contract and the worth of
any ask** (2026-12-18, docs/PRIMITIVES.md 5.6): `we.place(<call>)`,
`we.worth_ask(<word>, ...)` with a word first (with the level first it is
the keycard form it was), and answer lists (schema 2 of
`*.scheme.toml`, "Answer lists" below). No earlier file loads or reads
differently; a pack whose manifest says 11 or less may use none of them
(the load is refused, naming the file and line).

**Language 11 moves the relay answer scheme into the pack and adds
expression placeholders** (2026-12-18). A convention that has a relay
answers it with a scheme file the pack ships
(`conventions/**/<name>.scheme.toml`, "Relay answers" below); the engine
no longer carries one. From language 11 a module may use `relay.*` terms
and `sets relay=` only where its convention has a scheme, and the load is
refused otherwise, naming the file and line. **A pack in language 10 or
earlier loses the relay on this engine, and that is accepted**: its
`relay.*` terms give no value and `sets relay=` warns (it needs a scheme
the old pack does not have). Also from 11 the `{...}` of an explanation
or `alert`/`announce` text may be an expression, checked at load like a
condition, so an unknown name refuses the load; `{known(...)}`
([Explanations: `known()`](#explanations-known)) is one. A single name
(`{trump}`, `{x}`, a band) reads as before in every language. A file
whose manifest says 10 or less may not use an expression placeholder (the
load is refused).

**Language 6 is language 5 plus the reading of forcing asks** (2026-12-13,
docs/JUDGMENT-LAYER.md §4, "Asks and top slices"): the engine tuning key
`reading.ask_top_slices` (`deny`, the default, or `skip`; "Tuning" below)
decides whether an artificial call that sets `forcing=round|game` and has
no strength top of its own takes the negative inference of the outranking
rules that only cap it. No file changes; the version exists so that a rule
set that relies on `skip` is refused by an engine that does not read it.

**Language 5 is language 4 plus step skips** (2026-12-12, docs/precision-plan.md
5.4): `step(n skip <reserved>...)` (LANGUAGE.md §5, "Calls") is the n-th
cheapest legal bid, any strain, not counting the reserved calls and strains
it lists: `step(2 skip 3N 4x trump)`. A plain `step(n)` reads as before and
no older file loads or reads differently; the version exists so that an
older engine refuses a pack using the new form with "a newer engine is
needed" rather than a parse error. A rule set whose manifest says 4 or less
may not use it (the load is refused, naming the file and line).

**Language 4 is language 3 plus opening meanings** (2026-12-09,
docs/BIDDING-MODEL.md 3.19, LANGUAGE.md §3 "Opening meanings"):
`standard opening 1C = natural` and `opening 1C = strong_club` at a
module's margin, and pattern calls that name a meaning (`1C:strong_club`)
or take any (`any 1x`). A pattern written plainly binds an opening in its
standard meaning only, which is how every pattern read before, since no
module of language 3 or earlier could declare an override: no older file
loads or reads differently. A rule set whose manifest says 3 or less may
not use them (the load is refused, naming the file and line).

**Language 3 is language 2 plus tuning** (2026-12-05,
docs/phase-a/tuning-layer.md): `param x = tuning.<key>` reads a tuning
value ([Tuning](#tuning)), and `priority <name>` ranks a rule by an int
param. No language-2 file loads or reads differently; the version exists
so that an older engine refuses a pack that uses them with "a newer
engine is needed" rather than "no field tuning.x". A rule set whose
manifest says 1 or 2 may not use them: the load is refused, naming the
file and line and the version the manifest gives. In the code it is `rbb_engine::LANGUAGE_VERSION` (the
oldest still read is `OLDEST_LANGUAGE_VERSION`).

A convention pack says which language it is written in with
`rule_language_version` in its `bridge-pack.toml`; its snapshot carries
that file. A plain rules directory says it with a manifest at its root,
`conventions.toml`:

```toml
name = "rusty-bidding-bot"
description = "The base system and conventions, switched on by the convention card"
language = 1          # required: the rule language version
engine = "0.5.0"      # optional: the engine it was developed against (information only)
```

- A manifest that asks for a language this engine does not read refuses
  the load, naming the file, the version asked for and the versions read
  ("a newer engine is needed"). A manifest that does not parse, or lacks
  `name` or `language`, refuses the load too.
- **A directory without a manifest loads as the current language.**
  `rbb bid check` warns about it. This keeps a subdirectory
  (`rbb bid check rules/notrump`) and quick experiments working;
  a rule set meant for others should carry one.
- Unknown manifest keys are reported by `rbb bid check` as warnings and
  otherwise ignored.

`bidspec::manifest` reads the file (the convention layer may parse it);
`rbb_engine::read_manifest` / `check_manifest` enforce the version, and
`rbb_engine::load_rules` and `compile_snapshot` call them. The rules built
into the binary (`rbb-assets`) are `pack/pack.json`, which the tests read.

### The term vocabulary

Every name a condition may use is listed in the [generated
reference](#term-reference) at the end of this document, with its meaning.
`rbb bid terms` prints the same list; it comes from the tables in
`crates/engine/src/eval.rs`, which are also what the load-time check
accepts.

What the judgment primitives behind those terms compute, what they read,
and where their code, tests and rulings are: [PRIMITIVES.md](PRIMITIVES.md).

### Loading

`--rules` takes any of three, and with none `rbb` uses the snapshot
compiled into it:

- **A pack's published snapshot** (`pack.json`, one file): its rule files,
  rule language and names together. The WASM API takes the same as `pack`.
- **A checkout of a pack** (a directory with `bridge-pack.toml`): the
  `.bid` files under it, with the names its definitions and settings give.
- **A plain rules directory**:

| Path | |
|---|---|
| `conventions.toml` | the manifest: name, rule language version |
| `card/fields.toml`, `card/bbsa-map.toml` | the rules' own card vocabulary |
| `tuning/common.toml`, `tuning/<profile>.toml` | the tuning values and profiles (optional; [Tuning](#tuning)) |
| `**/*.bid` | the rules (with their `.test` and `.notes.md` files) |

- **Each rule set has a card vocabulary**: a pack's conventions, treatments
  and settings (with card schema 2's paths as aliases) and convention-card's
  `.bbsa` map, which the `bridge-card` crate carries; or a plain
  directory's own `card/fields.toml` and `card/bbsa-map.toml`. The engine
  uses the one for the rules it is given (`--rules`; the copy compiled
  into the release `rbb` and the WASM), checks the rules against it,
  and reads every card (`.bbsa`, card JSON, `--set path=value`) in it, so
  a field's default, aliases and `.bbsa` mapping are the ones the rules
  were written for. A rule set with its own fields needs no engine change.
  Both files must load: a missing file, a path the map names that is not a
  field, or a value that does not fit its field refuses the rule set.
- Every `.bid` file under the rules directory is compiled, **sorted by
  path**. That order is the last tie-breaker between candidates, so moving
  a file can change a call.
- A module is active when all its `card` conditions hold on the card and
  every module it `needs` is active (repeated until nothing changes).
  `param` reads a card field, with the given default when the card leaves
  it unset (no default: the value is nothing, and `style is x` is false).
- `card` and `param` paths must exist in the card vocabulary
  (the card fields); an alias is reported with its current name, and an
  enum option the field does not have is an error.

- **Tuning** (optional, rule language 3): the `tuning/` directory of a
  pack checkout or a plain directory, or the `tuning` key of a snapshot
  (`{"common": {...}, "profiles": {"bba": {"profile", "tuning", "card"}}}`,
  the files as JSON). It is parsed and checked with the rules
  (`bidspec::tuning`), and a rule set without it has none: then no rule
  may read `tuning.*`. An older snapshot has no key and loads as before.

- **Stock cards** (optional, 2026-12-18): the pack's `cards/` folder
  (`bbsa/NAME.bbsa`, `json/NAME.json`), or the `stock_cards` key of a
  snapshot (`{name: {"bbsa": text, "json": text?}}`), in
  `RuleSet::stock_cards`. A stock card's name (`--ns-card 21GF-DEFAULT`, a
  `.test` `card` line, WASM `{"stock": ...}`) is looked up in the rule set
  in use first and in the cards compiled into the binary second: a card fix
  published with the rules reaches a host that loads the snapshot, and a
  snapshot without the key (or without the name) plays the built-in card.
  A card plays its JSON where it has one, else its `.bbsa`. Which cards
  there are (`info().stock_cards`, `--help` errors) is the rule set's names
  and then the built-in names it lacks.

- **Announced names** (optional): a pack's `announced-names.toml`
  (`announced_names` in `pack.json`) maps the convention names an opponent
  announces to card fields, with the call and auction where one name means
  different things. A rule set without it reads no names; an older engine
  ignores the key, so it needs no rule language bump. `rbb bid check
  --rules <pack>` reports an entry whose pattern does not parse or whose
  change a card refuses.

### The opponents' announced meanings

`Engine::interpret_with(dealer, vul, scoring, calls, &Meanings)` and
`bid_with(hand, dealer, vul, scoring, calls, texts)` read the auction with
what the opponents announced for each call (the seat API's `meanings`:
one text per call, `""` where nothing was said). Only the listener's
opponents' entries are read; partner's never are (`bid_with`'s listener is
the seat to call; `Meanings::listener` otherwise, `None` reading every
entry given). For each opponent's text:

- a name the table knows (matched at the start of the text, case,
  punctuation and CamelCase ignored, longest name first, an entry with a
  context before one without) switches its fields on in that side's card
  for the request: the engine reads with a variant whose card carries
  them (made once per set of changes and kept), so that call and every
  other call of theirs are read by our module for it;
- then the text is parsed (`meanings::parse`: HCP and total-point ranges,
  suit lengths, balanced, shortness, artificial, forcing and game forcing,
  transfer to a suit; a maximum also as EPBot writes it, a trailing dash:
  "11- HCP", "6-!H"). For a call no rule reads, what it says is added to
  the caller's knowledge, so later rules (`partner.*`, `lho.*`, the
  opponents' terms) see it; a text that parses to nothing changes nothing.

- **Brill's predicate style** (2026-12-22, `meanings/expr.rs`): a text
  may carry an expression over the hand, after a ` :: `, ` - ` or
  ` — `, in `[..]`, or as the whole text: `Preemptive - twicerebiddable('S')
  and hcp <= 7`, `(HCP >= 7, S >= 3, HCP <= 11) or (...)`, `Nat — 12-17
  HCP and 4+ !S or ...`. It is split into `and` / `,` / `&`, `or` / `|` /
  ` / ` and `not`, and each leaf read for what it certainly says: `hcp`,
  `tp`, suit lengths (`S`, `hearts`) compared with a number;
  `twicerebiddable('S')` as 6+ in the suit; `rebiddable('S')` as 5+ (a
  quality predicate, so only the least); `balanced`; other leaves as
  prose (`4+ !S`, `max 3 !C`). An `and` keeps what each part says and
  drops what it cannot read; an `or` is the hull of its alternatives,
  and a quantity an alternative leaves open (an unknown predicate:
  `Opening1H`, `shapeopenings`, `Takeout(H, -1)`, `bestsuit`) is open for
  the whole `or`; `not` reads nothing; a level mixing `,` with `or` reads
  nothing. The expression's ranges are intersected with the prose
  before the separator; the flags are the whole text's. A text
  `<description> - <robot standard line>` reads the standard line.
  `probes/tools/brill_meanings_survey.py` counts what is read.

- **The shared standard line** (`<ranges> :: <text>`, `parse_standard`):
  read key by key. A leading alert marker, `* ` or `*`, is stripped (it
  used to turn the first key into `* S` and lose the S range). An item
  with `OR` (`H=4+ OR D=4+`, `HCP=11-14 OR HCP=18+`) is the hull of its
  alternatives, key by key: a key every alternative names gets the hull of
  their ranges (met with the key's plain item); a key an alternative
  leaves out, or an alternative that is no known key (`KC=1`), is open, so
  the item says nothing of it. Knowledge holds one range a key, so the
  correlation ("3-4 spades, or 18+") is lost; the hull is sound.
  `NOT` items are skipped. Our own line writes the strong alternative of a
  takeout double this way: the six keys plain with the shape keys open (`S=0+,H=0+,...`) and, after the flags, `S=3-4 OR Total=18+,...` (`explain.rs`,
  `or_any_floor`, from the rule's "or any 18+").
- **Statistics are not promises**: "balanced on 242 of 496 hands" reads
  `balanced` only at 90% or more, else the shape claim is dropped and the
  rest of the text stands. "Alternatively" between descriptions is an
  `or` (the hull).
- **A text that contradicts what the caller showed wins that part**
  (2026-12-30, `heard::latest_wins`): a condition that cannot stand with
  the caller's earlier knowledge replaces the earlier constraints it
  contradicts (each alone, against the condition); every other earlier
  constraint and every other condition of the text stand (`Replaced`,
  with an "overrides" warning). Only a text none of whose conditions can
  be read is ignored (`contradicts`). On the 2026 Brill Cup the new text
  fitted the caller's hand on 61% of rejected texts, the earlier reading
  on 24%.
- **Soft stated ranges** (off): `Engine::with_soft_meanings(hcp, len)` or
  `RBB_SOFT_MEANINGS=2,1` widens every stated HCP / total-point range by
  that many points and every length by that many cards (an open end stays
  open). For A/B only; not part of any card.

Rick's rulings (2026-11-20) on how a text is read:

- **Points are HCP.** "15-17 points" is `hcp=15..17`; only points
  qualified as *total* (`TP`) are total points (`points`), and *support*,
  *dummy* or *playing* points are not read.
- **A plain count is a floor.** "four hearts" is `H>=4`, as "4 hearts" is;
  "exactly 4 hearts" is `H=4`.
- **A name counts for the whole board.** A known name switches its fields
  on for every call of that side, the calls before the announced one
  included: Cappelletti named on advancer's 2D relay reads overcaller's
  2C as Cappelletti too.
- **A rule's reading is narrowed where the text describes the same
  agreement, and replaced where it describes another** (Rick, 2026-11-20;
  the replacement 2026-12-02, BIDDING-MODEL §8 item 13). When one of our
  rules reads the call, the text's ranges and lengths are first
  intersected with what the rule shows: where every part agrees, the parts
  that narrow it are added (`Step::heard.read` `narrowed`, `shows` the
  parts; `agrees` when none narrows). The text **replaces** the rule's
  reading (`replaced`, with a warning naming why) when it:
  - contradicts it (an empty intersection);
  - names suit lengths but leaves out a suit the call itself promised
    four or more cards in (the main promise: Brill's "weak, 6+ hearts" for
    a jump our rule reads as fit-showing, with four clubs);
  - or states a floor below the one the call set, or a closed range whose
    top is above the call's, by two HCP or more or by a card in a suit (their 2NT over our weak
    two is weaker than ours; "4+ hearts" for a 1H we read as five).
  Replaced, the caller shows what it showed before the call plus the
  text; the call's artificial and forcing flags are the text's, and the
  caller's side state (agreed suit, force, ask) is as before the call.
  **Refinement (Rick, 2026-12-23):** a replacing text that says nothing
  about natural, artificial or forcing (no flag word, no `natural` or
  `nat`) replaces the ranges only: our rule's artificial, alert and
  forcing flags and the side state it set stay. A text that states a flag
  still wins it, as above. (Brill's strong 2C announced as an expression
  with a 16+ floor stays artificial and forcing, with 16+ HCP.)
  The opponents' own words are the authority on their agreement; a text
  that only adds detail still narrows. Where the text cannot stand with
  what the caller showed before the call, it wins that part (see "A text
  that contradicts ... wins that part" above); only a text none of whose
  conditions can be read is ignored (`contradicts`, with a warning) and
  our reading kept. Without a rule
  reading the call, the text's flags count as well.
- **An unannounced runout is natural** (Rick, 2026-12-14). When texts are
  given at all (`meanings` present, even every entry blank: the listener
  hears alerts, so a blank is a call nobody alerted), a suit bid right
  after the double of its partner's 1NT overcall is read with the rules
  that do not mark it artificial or alert it, so a rule of ours that would
  transfer there does not read it (`Position::heard` records `natural`).
  Texts that name it still go through the rules above; no texts at all
  leave our card's reading as it was.
- **Drury is Reverse Drury.** A plain "Drury" switches on
  `bidding_conventions/drury` with `:reverse`; "Original Drury" or
  "Standard Drury" sets `:reverse=false` (the pack's table).
- **A parsed call is read.** A call no rule read whose text added to what
  is known about it counts as read: `Position::unread` is false for it, so
  the `unread` term (`lho.unread`, `partner.unread`) and fallback rules for
  unread calls leave it alone. A text that says nothing, or only a flag
  ("artificial"), leaves it unread. What the text added is in
  `Position::heard`, which keys the caches, so the two readings never
  share a cached candidate list.

`Step::heard` records each text and what it did (the name and the changes,
the conditions read, and `read`: `unread` for a call no rule read,
`narrowed`, `agrees`, `replaced` or `contradicts` for one a rule read). `review_with` and `rules_at_with` take the same
input. `rbb call` and `explain-auction` take `--meanings '["", "..."]'`
(aligned with the auction) and `--meaning N=text`; `explain-auction
--heard-by SEAT` names the listener; `call --batch` reads a `meanings`
array per line.

### Card fields the engine reads by name

Everything else on a card reaches the engine only through a module's
`card` and `param` lines. These few the Rust code reads by path, so a
vocabulary should keep them (a vocabulary without them still loads):

| Field | Read by | What it does | Without it |
|---|---|---|---|
| `general.style` | engine (`Valuation::for_card`; `tuning::select_profile`) | `bba` counts total `points` as BBA does, without the point per card beyond four (LANGUAGE.md, "Points"), unless the rules declare `tuning.valuation.nt_length_points`. During the tuning migration `bba`, `gib` or `standard` also selects the tuning profile of that name, when the rules have one. Modules also read it through `param` for treatments | the default count, length included; `--set general.style=...` is refused |
| `general.system` | engine (`tuning::select_profile`) | `brill` selects the `brill` tuning profile during the migration, when the rules have one | no profile from it |
| `metadata.tuning` (card JSON metadata, not a field) | engine (`tuning::select_profile`) | the tuning profile the card plays | the old selectors above, else none |
| `general.system_category` | `rbb card coverage` | the system shown beside each card | shown as `two_over_one` |
| `general.system_category` | `rbb probe` / `rbb grid` `bare:2/1` cards | the only field a `bare:` card sets (`two_over_one`, `sayc`, `polish_club`, `precision`, `acol`) | a `bare:` card is refused (unknown field); other cards are unaffected |
| sections `carding`, `leads`, `notes`, `metadata` | `rbb card coverage` | settings under these prefixes count as play, not bidding (neither honoured nor ignored) | nothing: they are only prefixes |
| attribute `note = true` | `rbb card coverage` | a free-text field inside a bidding section (a card's write-in line, `two_level.two_clubs.notes`) counts with carding, leads and notes | nothing: the field counts as bidding |

The engine also reads these **tuning values** by name
(`rbb_engine::tuning::ENGINE_TUNING`), when the rules' `common.toml`
declares them; where it does not, the built-in behaviour applies and
`rbb bid check` warns:

| Tuning value | Kind | What it does | Without it |
|---|---|---|---|
| `tuning.valuation.nt_length_points` | int | total points in notrump count length from this length (0: none) | 4, or 0 under `general.style = bba` |
| `tuning.valuation.hand_quality.{ace,king,queen,jack,ten,nine,length,length_honours,unguarded}` | int | `hand_quality`, in hundredths of a point: each honour's deviation from 4-3-2-1; a ten, a nine in a suit with an honour or four cards; a card beyond four; more for such a card in a suit with two of A, K, Q; an unguarded honour (singleton K/Q/J, Qx, QJ, Jx) | the double-dummy fit (Rick 2026-12-10, ruling d): +8, -9, -7, +8, +37, +18, +25, 0, -36 |
| `tuning.valuation.hand_quality.fitted.<name>` | table | a fitted count, `hand_quality(<name>)`: rows keyed by shape (spades-hearts-diamonds-clubs, `any` for the rest), each the threshold then weights in hundredths for aces, kings, queens, jacks, tens, a spade and a heart holding of two or fewer cards without A or K, the shapes 4-3-3-3, 4-4-3-2, 5-3-3-2, 5-4-2-2, a five-card or longer minor, each doubleton, singleton and void (16 numbers at most; weights left off are 0). `hand_quality(<name>)` is the hand's weighted count less the threshold, so `>= 0` reaches the fit. BBA's counts opposite 1NT and after Stayman live in the pack's `bba` profile this way (they were the engine terms `bba_nt_*` and `bba_stay_*`, deprecated 2026-12-10 and removed once a release sync brought a pack without them) | `hand_quality(<name>)` is an error when a rule reaches it |
| `tuning.valuation.good_hand.{mp,imps_nonvul,imps_vul}` | int | `good_hand` (and the middle point of a three-point range for `maximum` / `minimum`): `hand_quality` at or above this cut, by scoring and the bidder's vulnerability | 60, 32, -11 |
| `tuning.compete.enforce` | bool | act on `we.compete` in every `compete when` scope (a scope may say `enforce` for itself); off, shadow mode: the answer is reported in `call --json` (`compete`) and nothing else changes | false |
| `tuning.compete.{hcp_per_trick,spread}` | int | `we.compete`'s trick model, version 0: HCP of power a trick and the spread of the split, in hundredths | 300, 125 |
| `tuning.compete.{margin,leave_to_partner}` | int | act must beat stop by `margin` (points at IMPs, percent at matchpoints); in the direct seat with partner still to call, `leave_to_partner` more | 0, 0 |
| `tuning.compete.{p_partscore,p_high}` | int | their chance of doubling a failing contract of ours, percent: below the five level, and from it | 30, 50 |

### Tuning

Tuning values are Rusty's private constants: numbers and switches the
rules read by name instead of writing them as literals, set per robot by
**profiles**. They are not card vocabulary: no card field, editor,
`.bbsa` export or shared name list sees them, and they carry **no
stability promise** (a key may be renamed, removed or re-valued in any
pack release; nothing outside Rusty may read them). The design is
docs/phase-a/tuning-layer.md.

- **Files.** `tuning/common.toml` declares every value: one table per
  section, one key per line, `"<key>" = { value = 19, min = 15, max = 22,
  kind = "agreement", desc = "..." }`. The value's type gives its kind
  (int, bool, or an enum with `options`); `min`/`max` bound an int; `kind`
  is Phase A's class (`agreement`, `judgment`, `switch`). A value may also
  be a **table keyed by shape**, `value = { "2-2-4-5" = [738, 425, 300],
  any = [800, 400, 300] }`: a list of whole numbers per hand shape
  (spades-hearts-diamonds-clubs, 13 cards) and `any` for the other shapes,
  written in a profile as `[tuning."<key>"]` with one row a line. The
  engine reads tables by name (today the fitted counts,
  `valuation.hand_quality.fitted.*`); a rule's `param` cannot read one
  (`bidspec::tuning::Kind::Table`, `table_rows`). A key that
  became a card setting is a tombstone, `{ graduated = "<setting>" }`:
  reading or setting it is refused with that name. A dotted key written
  unquoted (TOML nested tables) names the same key.
  `tuning/<profile>.toml` holds `[profile]` (`description`), `[tuning]`
  (key = value, only keys of `common.toml`) and `[card]` (card field =
  value). Profiles are flat: none extends another. Other files in
  `tuning/` (a README) are ignored.
- **Reading one.** `param x = tuning.<section>.<key>`, with no `default`
  (LANGUAGE.md §3). `priority <param>` may rank a rule by an int param.
- **Which profile a side plays**, first match wins: an explicit choice
  (`--tuning P`, `--ns-tuning P`, `--ew-tuning P`, `--set tuning=P`, a
  `.test` card line's `tuning=P`, WASM `cards.tuning`); the card's
  `metadata.tuning` (card JSON); during the migration `general.system =
  brill`, else `general.style = bba | gib | standard` as the card sets
  it (a card that leaves the style unset selects no profile), when
  the rules have a profile of that name; else none, `common.toml` alone (`none` names that
  explicitly). Naming a profile the rules do not have is an error
  (`Engine::new_tuned`; `Engine::new` panics, as for a card in another
  vocabulary).
- **Precedence**, lowest first. A tuning value: `common.toml`, the
  profile's `[tuning]`, `--set tuning.<key>=v`. A card field: its
  default, the profile's `[card]` (only where the card leaves the field
  unset), the card's own value, `--set <path>=v`. A card cannot set a
  tuning value itself; its only tuning choice is its profile.
- **`--set` is split** before the card sees it
  (`rbb_engine::tuning::split_changes`, `apply_changes`): `tuning=P` and
  `tuning.<key>=v` go to the side's tuning, the rest to the card.
  `compare`, `bid-pbn`, `explain-auction`, `bid rules`, `probe --our-set`,
  grid specs' `our`, `.test` card lines and WASM `set` all read it that
  way; `call` takes `--tuning` and `--ew-tuning`.
- `rbb tuning show [--profile P] [--set tuning.k=v] [--json]` lists every
  value a profile plays, where it came from and the modules that read it;
  `rbb tuning diff P Q` the values two profiles play differently.
  `rbb card check` names the profile a card JSON's `metadata.tuning`
  selects (an error for one the rules do not have). `rbb bid check`
  warns about a declared key nothing reads and a profile value equal to
  the common one.

### Failures refuse to load

`rbb bid check`, `rbb bid test`, `rbb call`, `rbb compare`, the workbench
and `cargo test` all load through the same checks, and refuse the whole
rule set, with `file:line` diagnostics, when:

- a file does not parse (LANGUAGE.md §11);
- the card vocabulary (the rules' own `card/` files, when they bring them) is
  invalid, or a card path or enum option is unknown;
- a condition names a term, attribute or function the engine does not
  know (`check_terms`): an unknown name would otherwise make its
  condition false every time and silently switch the rule off;
- a `sets` names a state the engine does not keep, or gives it a value
  of the wrong form (`forcing=gam`, `trump=Q`, `ladder=cue`,
  `ask=invite(hcp)`): the forms are in the [reference](#state-set-by-sets);
  otherwise the state would silently not be set;
- a context's `when` depends on the chooser's hand (`hcp`, a suit length,
  `stop(x)`, `shape`, `we.hcp`...): contexts are tried before the hand is
  known, so such a context never holds;
- the manifest asks for a language this engine does not read;
- the tuning files are invalid ([Tuning](#tuning)): a key without a value,
  an unknown attribute, a value outside its bounds or options, a section
  `[profile]` or `[card]` in `common.toml`; in a profile, a key
  `common.toml` does not declare (or a graduated one), a value of the
  wrong kind, a `[card]` path that is not a card field or a value it
  refuses, an unknown table; a value the engine reads itself declared with
  the wrong kind;
- a `tuning.*` param names no declared key, has a `default`, or is read
  by rules whose manifest says language 1 or 2; a `priority <name>` names
  no int param of its module.

Two module names that clash are an error in `rbb bid check`; a `needs`
naming no module is a warning.

### How a call is chosen

LANGUAGE.md §7, §8 and §12 are the detail; the promises are:

1. **Candidates**: every active rule whose `after` pattern and `when`
   context hold now, with its call made concrete (variables, `{trump}`).
   Illegal calls are dropped.
2. **Filter**: the hand must satisfy the rule's `shows` and `when`.
3. **Rank** the survivors by `priority` (default 0), then
   **descriptiveness** (the share of hands consistent with what I have
   shown that the `shows` rules out, measured on a fixed sample of 20,000
   hands: the same for every hand), then `prefer`, then file order.
4. **No rule**: when no candidate survives, the engine passes and says
   so in the trace. `compare` counts these in live auctions.
5. **Forcing**: after `sets forcing=round` partner may not pass if RHO
   passes (an intervening call ends the force); after `sets forcing=game`
   neither partner may pass below game. A rule's pass that the force
   forbids is ruled out; only when no rule applies at all does the engine
   pass anyway (`compare` reports it as a forcing auction passed).

**Reading a call** (partner's or an opponent's, with the caller's card)
takes the highest-priority rules for that call whose contexts hold; the
caller's hand becomes the union of their `shows`. **Negative inference**
is automatic: the call also denies every candidate that outranks it on
priority and descriptiveness. A term that cannot be judged for another
hand (`has(A,x)`, `stop(x)`) counts as false inside the denial, so the
denial keeps what is sound: "not (A or B)" still denies A, "not (A and
B)" denies nothing. `denies` adds one by hand. With `reading.ask_top_slices
= skip`, a call whose rule is `artificial`, `sets forcing=round|game` and
whose `shows` leaves the strength top open (HCP, total points and
declarer points) does not deny a **top slice**: an outranking rule that,
added to the call's own reading, raises a strength floor and lowers no
top (Gerber or 6NT under a Stayman or new-minor-forcing ask). Shape
denials (a rule needing no more strength than the ask) and band denials
(a rule with a top) stay. What a reading knows is
**sound**: the ranges (`partner.hcp`, `partner.points`, suit lengths,
support and declarer points) never exclude a hand the calls allow.

**Honours** are known exactly, not as ranges: each seat carries the set
of holdings of the sixteen top honours (A, K, Q, J of each suit; 65,536
holdings, 8 KB, language 10) its calls allow. A `shows` (or a denial) written in honour terms, `keycards(x)`,
`has(rank,x)` for A K Q J, `controls`, `quality(x)` and arithmetic over
them (`controls - keycards(N) - keycards(N) - has(K,t) = 1`), filters
that set; "1 or 4" stays 1 or 4. The set is read within the seat's HCP
range (A 4, K 3, Q 2, J 1: with the jacks in the set the HCP is exact) and
suit lengths (no more of a suit's honours than its length). `partner.keycards(x)`,
`partner.has(rank,x)`, `partner.controls` and `partner.quality(x)` read
it, and when I am choosing a call the cards I hold are out of it: the
"1 or 4" facing my three keycards reads 1. The ranges themselves are
narrowed only by what they always read (an honour term inside a range
condition counts as unknown there, as above), so tracking honours
changes no public range. Two things read the honours into a decision:
`we.keycards(x)` counts partner's keycards from the set (his answer, my
own keycards, and his HCP: "0 or 3" from a 15-17 notrump that would
hold at most 13 without an ace or the trump king is 3); and when I am
choosing, a seat whose calls spoke of honours is read again with my
honours out and its honour conditions narrowing the ranges too, so a
condition mixing honours and lengths settles (his "trump queen or ten
trumps between us", `has(Q,t) | t >= 10 - my shown length`, facing my
queen says ten trumps). Tens are not tracked (`has(T,x)` is
unknown). `quality(x)` counts A, K and Q only; a jack is never part of it.
`relay.controls` (language 10) is the count of the convention's relay scheme
(for KK, `controls` without a king alone in its suit): `shows relay.controls >= 3`
narrows the set with the lengths the same call showed, a suit that may be a
singleton read both ways (language 11: the scheme is the module's convention's,
"Relay answers" below). The set's HCP tie keeps the allowance of four for jacks it had
before, so no existing honour reading changes.

### Relay answers (rule language 11)

After the shape the teller's call to a relay ask is a function of his cards
and the public state, so the engine owns it once (`rbb_engine::relay`) and
the rules only name the steps (docs/PRIMITIVES.md "Relay answers"). What the
function is comes from the pack: a **relay answer scheme**, a file
`conventions/**/<name>.scheme.toml` (schema 1) that names its convention
(`convention = "<category>/<name>"`); a module uses the scheme of its own
`convention`. The file says how the control count is made (the weight of
each rank, the ranks not counted in a singleton, the lump of low counts that
share the first step), how the suits are scanned (longest first, the higher
suit first among equals), the groups of the walk in order (which suits, the
test each item makes, what it adds to a tally, where a complete tally jumps
to, which group starts its own ask), which `sets relay=` word enters which
stage, the sign-off calls the asker steps over, the last bid answers reach
(`cap`), and `[variants]`: readings the book leaves open, switchable by name.
The engine reads it with one generic walker; it names no convention, no stage
and no group. Two schemes may not share a convention or a stage word. The
pack's snapshot carries each as JSON under `relay_schemes`.

The asker's call says which question it is with `sets relay=<word>`, a word
of the scheme (the count ask, the walk's ask, or a stage entered directly):
that sets the side's pending ask (kind `relay`, so `asked relay` and
`answered relay` work) and the relay state: the scheme and stage, the floor
the count starts from (0, or the shown count when it is at least the
stage's `floor_from`), the number of walk asks so far, and the ask's call
(for the cap). An asker's call that does not say `relay=` ends the relay,
and so does an opponent's bid; an opponent's double changes nothing.

The teller's rules write `shows relay.answer = n` under `step(n)`; the
answer is capped at the scheme's `cap` (never a bid above it). A partner
reads the call by keeping the honour holdings (A, K, Q, J of every suit)
whose walk gives n, with every public input frozen into the term
(`relay_walk(<stage word>, S, H, D, C, <arg>, <cap>, <scheme>)`), so a
later reading replays it unchanged. A hand term: refused in a context's
`when`. No pending relay ask, or a pattern that is not exact: no value (the
condition is false). `relay.ready` and `partner.relay.ready` say the
lengths are exact, `partner.relay.counted` that the count is settled for the
walk (exact, or within the lump), `partner.relay.more` that some holding may
still answer an item, and `partner.relay.next` is the range of steps he may
answer next (`.max` the worst answer). `relay.room(<call>)` (a hand term,
unknown to a reader) is true when every answer he may give to the asker's
next relay (the cheapest call that is not a sign-off, as the scheme's
`[stepover]` and `step(1 skip 3N long6)` read it) leaves the call available
and not itself the relay: the Death Response check. A module of a convention
with no scheme gets no value from `controls`, `more`, `next` and `counted`,
and a language-11 load refuses the module.

**Variants.** The readings the book leaves open are the scheme's
`[variants]`: each entry names a field (`count.<key>`, `group.<kind>.<key>`
or `stage.<word>.<key>`) and its two values `a` and `b`, the file's own
values being the adopted reading. `RBB_RELAY_VARIANT=label=a|b[,label=a|b...]`
(replacing the earlier `RBB_KK_VARIANT`) switches them for an experiment,
read once per process: an environment and test switch, not a tuning value.

### Answer lists (rule language 12)

What the answers to an ask show, as data: a `*.scheme.toml` file with
`schema = 2`. It serves `we.worth_ask`, which needs to know how high partner's
answer can go and what each tells.

```toml
schema = 2
ask = "rkc_1430"            # the word rules name it by
queen_from_length = 10      # optional: this many trumps between us are the queen
[[answer]]                  # step 1
keycards = [1, 4]
[[answer]]                  # step 2
keycards = [0, 3]
[[answer]]
keycards = [2, 5]
queen = false
[[answer]]
keycards = [2, 5]
queen = true
```

An answer names any of `keycards` (the aces and the trump king; with trump `N`
the aces), `queen` and `controls` (ace 2, king 1) and says nothing of what it
does not name. The first that fits a hand is its step. The load is refused when
some hand would have no answer, or two files share a word (a relay scheme's words
included). **The file names no call**: step n is the n-th bid above the ask,
bids stepped over not counted, so one list serves 4NT, Minorwood and
Kickback. The rule gives the ask, the trump and the bids stepped over:

```
when we.worth_ask(rkc_1430, 4N, S)            # 5C 5D 5H 5S
when we.worth_ask(rkc_1430, 4S, H)            # Kickback: 4N 5C 5D 5H
when we.worth_ask(rkc_1430, 4D, D, 4H)        # 4S 4N 5C 5D, 4H stepped over
```

The rules that give the answers do not read the list: keep the two in step. The
snapshot carries the lists with the relay schemes under `relay_schemes`.

### Explanations: `known()` (rule language 11)

A rule's explanation, and its `alert` and `announce` text, may say what the
call made known, whatever the convention: `{known(honours)}` the honour
facts, `{known(<term>)}` the range of a number. It is not a term and is
read only inside a `{...}` placeholder; the placeholder is filled when the
call is made (chosen or read), once what the call showed is final, so the
chooser and every reader print the same words. A listing, which has no
call, leaves it as written.

- `{known(<term>)}`: `<term>` is any term readable of another seat as
  `partner.<term>` that gives a number (`relay.controls`, `hcp`,
  `keycards(trump)`); anything else refuses the load ("known() needs a
  number or `honours`"). It prints the term's range after the call as
  `N` when one value, `lo+` when only the floor rose (`9+`), else `lo-hi`
  (`0-2`). The table's view: no seat's cards are removed.
- `{known(honours)}`: card notation, a card as its suit symbol and rank
  (`♠A`, `♥Q`), only facts that hold for every holding the call allows and
  were not already settled: a card held (`♠Q`), a card not held (`no ♠Q`),
  exactly one of two (`♠A/K`, `♦K/♣K`), both or neither (`♠AK or none`,
  `♦K♣K or none`), joined by `, ` and ordered by suit (♠ ♥ ♦ ♣) then rank;
  a relation already implied by those printed is left out and relations over
  three or more cards are never printed. With no fact it prints `–`.

A `.test` case may check the text: `4H ~ "♥Q"` passes when the call is
accepted and the explanation of the chosen call, as interpreted at that
position, contains the text.

### State: `sets` and questions

`sets` changes the calling side's state when the call is made (chosen or
read): `forcing=round|game|none`, `trump=<strain>`, `ladder=control|stopper`
(records the suits a ladder call skipped and named), `captain=me` (language
10: the caller is the captain by agreement, as if his partner had limited his
hand; it changes who may start a slam move, never how a call is read, and
the first to limit or to say so keeps it), `relay=<word>`
("Relay answers" above), and `ask=<kind>(<args>)`. An
`ask` is a question to partner: at partner's next turn `asked <kind>(...)`
holds for partner, and binds its arguments; once partner has called,
`answered <kind>(...)` holds for the asker, whatever partner bid, until
the asker calls again. The kind is a free name (`keycards`, `transfer`,
`majors`), agreed only between the rules that set and read it. A round
force never weakens a game force.

These are the only states, and each value must have the form listed
in the [reference](#state-set-by-sets) (`SET_KEYS` beside `apply_sets` in
`crates/engine/src/engine.rs`); anything else refuses the load
(`check_sets`, run with `check_terms`).

### Determinism

The same rules, card, hand, auction, dealer, vulnerability and scoring
always give the same call, trace and explanations, on every platform and in
the WASM build. There is no randomness at bidding time: the
descriptiveness sample is fixed (seeded), and ties end in file order.

### Tools for a conventions author

| Command | What it does |
|---|---|
| `rbb bid check [DIR\|FILE...] [--rules DIR]` | parse and check every rule file against the card vocabulary of `--rules`; reports the manifest and the language read. The paths default to `.`, so it runs in a folder of rule files: in a checkout of the pack, `rbb bid check --rules .` |
| `rbb bid test [PATHS] [--rules DIR] [-v]` | run the `.test` cases next to the modules (again a folder: a checkout of the pack, whose CI runs them) |
| `rbb bid terms` | print the term vocabulary (this document's generated section) |
| `rbb bid skills [--rules DIR] [--doc F]` | the teaching-skill map: each skill, the card fields and the modules that name it, and the gaps |
| `rbb bid reference [--rules DIR]` | every module and what each call means after each auction |
| `rbb bid compile FILE [--rules DIR]` | a file's compiled JSON IR |
| `rbb bid rules -a "1C P 1D 1H" [-d N] [-c CARD] [--set path=value] [--rules DIR] [--call X] [--rule SPEC] [--all] [--json]` | the rules that can make the next call, before the hand is known, in the engine's ranking; with `--all` every rule that failed and why; with `--rule` the verdict on chosen rules; with `--batch` many positions from JSON lines on stdin, one `--json` listing a line (`id` echoed, `{"id", "error"}` for a bad line) |
| `rbb call S.H.D.C -a "1NT Pass" -d S -c CARD [--rules DIR] [--json] [--knowledge]` | the engine's call with every candidate and why it lost |
| `rbb explain-auction -a "1NT Pass 2C" -d N -c CARD [--deal PBN] [--set path=value] [--json]` | the auction reviewed call by call: what is known about every seat after each call, the flags, each side's state, each hand's own view |
| `rbb compare [SCENARIO...] --rules DIR [--json F]` | compare with BBA's auctions in Practice-Bidding-Scenarios: agreement, distance from par, "no rule" in live auctions |
| `rbb-workbench --rules DIR` | the same comparison as a GUI; re-runs when a `.bid`, `.test` or `card/*.toml` file is saved |
| `rbb card coverage CARD... [--rules DIR]` | which card settings the rules read, ignore, or have no field for |
| `rbb grid probes/NAME.toml`, `rbb probe` | ask BBA how it bids hands you make |

The commands and their options are in CLAUDE.md.

Every command that loads rules (`compare`, `bid-pbn`, `call`,
`explain-auction`, `bid rules`) takes `--rules-at GIT_REF`: the rules
directory as it was at that commit, read from the repository `--rules`
is in, with the manifest's language checked as for a directory. For a
pack checkout the definitions and settings come from that commit too, so
rules are compiled against the names they were written for. It needs
`--rules` naming a folder: the compiled-in rules have no history.

#### `rbb bid-pbn --json`

One JSON object a line, one a board in file order: `board` (its
`[Board]`, else its number or place), `dealer` and `declarer` (`N`... ;
`declarer` null when passed out), `vul` (PBN), `deal` (PBN, North first),
`scoring` (`MP`/`IMP`), `auction` (PBN calls), `calls` (per call: `seat`,
`call`, `rule` (`file:line` or null), `alert` (`alert`, `announce` or
null: under `--regulator`, default ACBL, as the pack's `alerts.toml` says
where it has an entry for the call, else the rule's flag), `delayed`
(true, present only for a delayed alert), `meaning` (the rule's text where the PBN output writes a note: an
alerted call, or every explained call with `--all-meanings`), `shown`
(what the call showed, with `--all-meanings`, else null)), `complete`
(false when stopped at `--max-calls`), `contract` (`4SX`, `Pass`), and,
when the board carries a double-dummy table or `--par` solved one, `dd`:
`tricks` (declarer's, in the contract's strain), `score_ns` (North-South's
score for the contract at that result), `par_ns`, `par`, `source` (`file`
or `solved`). A board that cannot be bid is `{"board", "error"}`. With
`--grey`, each of `calls` also carries `grey` (see "Grey in the review").
With `--check-readings`, a call partner reads otherwise than it was meant
carries `reading`: `chosen`, `chosen_meaning` and `read_meaning` when another
rule than the one that chose the call reads it (the same meaning twice is
two rules for one thing, and harmless), and `misses`, what the caller's hand
holds that the reading says it cannot (PRIMITIVES.md 8.3).
A call chosen through `we.place` / `we.worth_ask` also carries `closeness`
(below, absent otherwise).

#### `closeness`: how close a contract decision was (additive, no version bump)

When the rule that chose a call read `we.place` or `we.worth_ask`, the answer
carries a `closeness` record, worked out from the layouts those terms already
counted (nothing is counted again, no call depends on it). Absent when the
chosen rule read neither. It is an estimate from what the hand can know of
partner, not a fact about the deal: show it as such.

```json
{"unit": "IMP", "best": "4S", "next": "6S", "margin": 5.2,
 "p_make_best": 0.96, "p_make_next": 0.24, "p_right": 0.97, "grey": 20,
 "layouts": 200, "ask_worth": 1.2}
```

| Field | |
|---|---|
| `unit` | what `margin` and `ask_worth` are in: `"IMP"`, or `"MP"` when the board is scored at matchpoints (the net share of layouts won, -1 to 1) |
| `best`, `next` | the contract with the best expected score of those still open, and the best of the others (`next` absent when only one is open); `"4S"`, `"3NT"` |
| `margin` | what `best` has over `next` on average, never below 0 (the tie rule can pick a contract whose mean is a hair under) |
| `p_make_best`, `p_make_next` | the share of layouts in which each makes |
| `p_right` | of the layouts where the two score differently, the share where `best` is ahead (1 when none differ) |
| `grey` | the entropy of `p_right`, 0 (plainly one) to 100 (a coin toss): the grey scale. Not the threshold-based decision grey of `--grey`, which is unchanged |
| `layouts` | how many layouts were counted |
| `ask_worth` | only where the call is the ask: what asking was judged worth over placing `best` now, in `unit`s a deal |

Margins read as in docs/kk-relay-finish.md section 4: under 0.5 IMP a toss-up
(the counter agrees with a 40-deal double-dummy check 39% of the time), 0.5-1
close (57%), 1-2 (74%), 2-4 (81%), over 4 clear (97%). Where it appears:
`rbb call --json` (`decision.closeness`, and in `call --batch`), `rbb bid-pbn
--json` (a call's `closeness`), and the WASM `bid` (top level) and `bidDeal` /
`auction` (per call) answers.

#### `tiers`: the side's aim (additive, trace only, no version bump)

`rbb call --json` and `call --batch` add `tiers` beside `decision`'s other
fields (docs/RULE-TIERS.md section 3.1, phase 0): each tier primitive's answer
for the hand at the position, and `aim`, the highest tier that says yes. It is
a trace: no rule term reads it, and no call depends on it. The text trace
prints it as `tiers: aim slam: compete double (S), game bid (N), slam try (S)`.
The engine API is `Engine::tier_trace(&Position, &Hand)`; `Engine::bid` is
unchanged, so `Decision` has no such field.

```json
{"aim": "slam", "compete": {"answer": "double", "strain": "S"},
 "game": {"answer": "bid", "strain": "N"},
 "slam": {"answer": "try", "strain": "S"},
 "partner_bid": true, "pass_forcing": false}
```

| Field | |
|---|---|
| `aim` | `slam` where `we.worth_yes`, `worth_ask` or `worth_try` (level 6, c 0) holds in a suit; else `game` where `we.game(x) is bid`; else `mid` where it is `try`; else `low` where `we.compete` says `act` or `double`; else `unknown`. `slam`, `game` and `mid` need `partner_bid` |
| `compete` | `we.compete`: `act`, `stop`, `double` or `defer`, with its strain; absent where it does not arise (their last bid is not a suit bid of theirs) |
| `game` | `we.game(x)` over notrump and every suit that can still be a fit (my length plus partner's most reaches 8): `bid`, `try`, or `stop` (no strain) |
| `slam` | `we.worth_*(6, x, 0)` over the same suits: `yes`, `ask`, `try` or `no` |
| `partner_bid` | partner has made a call other than pass. Without one the game and slam primitives read no shown strength and say `try` for any hand, so `aim` ignores them |
| `pass_forcing` | the term of the same name |

#### Grey in the review (logging only)

The grey level (docs/PRIMITIVES.md 8.1: how much is known of a hidden
hand, 0 to 100) is logged, never read: no term, no rule and no call uses
it. Where it appears:

| Command | Output | When |
|---|---|---|
| `explain-auction --json` | `grey` on every review row | always |
| `explain-auction` (text) | a `grey (whole/shape/honours): ...` line under each call | `--grey` |
| `bid-pbn --json` | `grey` on every entry of `calls` | `--grey` |
| `compare --json` | `grey` on every board: an array aligned with `ours` | `--grey` |

Without the flag, `bid-pbn --json`, `compare --json` and the text of
`explain-auction` are byte-identical to the build before. `explain-auction
--json` gains the field `grey` on each row and nothing else; the rows of
`call --knowledge` and the workbench's tickets do not carry it.

The shape, one object after each call (`RowGrey`):

```json
{"public": [[100,100,100], [80,72,86], null, [100,100,100]],
 "seat":   [[100,100,100], null, [70,54,82], [100,100,100]],
 "q":      {"game": 56, "slam": 40},
 "q_pre":  {"game": 71}}
```

- `public` and `seat` have four entries, by seat (N, E, S, W). Each is
  `[whole, shape, honours]`, integers 0..=100, or `null`.
- `public`: nobody's cards are seen. Always present, every seat.
- `seat`: the call's bidder looks at his own hand and sees the other
  three. `null` for his own seat, and for all four when his hand is not
  known (`explain-auction` without `--deal`).
- `q_pre`: the decision the bidder FACED, before his call: the same
  decision greys from his hand, about his partner as known after the
  previous call (nothing known on the first call), with "applies" judged
  at that point (the agreed trump and highest bid before his call). Same
  keys, same absence rule as `q`. This is what a trigger acting before the
  call reads.
- `q`: after his call: the bidder's decision greys, `grey_q` from his seat about his
  partner's hand (a decision is his; there is no public `q`), for each
  decision that applies after the call (what his call left); empty when his hand is not known.
  A decision applies when:
  - `game`: no game-level bid (3NT, 4M, 5m) has been made yet. It is
    stop / try / bid at his `invite_points` and `game_points`, in the
    side's agreed trump, else notrump.
  - `slam`: nobody has bid above the five level, and his side has agreed a
    trump or a game-level bid has been made. At his slam points.
  - `grand`: his side has agreed a suit and the highest bid is at the
    four, five or six level.
  - `stoppers`: his side has agreed no trump, nobody has bid 3NT or more,
    and some suit his side has not bid is one he does not stop.
- The partner's hand is what the call left known of him
  (`SeatKnowledge`); the grey is computed as `grey::grey` and `grey::grey_q`
  define it. The honours part can exceed what the whole suggests because
  the parts trade; read `whole` first.

#### `alerts.toml`: announcement text (rule language 7)

An `[[alert]]` entry may word what an announcement says: `text`, or
`<regulator>_text` (`acbl_text`) for one regulator, which wins. It is one
text, or one per alternative of `call` split by `/` in the same order
(`call = "2♦/2♥"`, `acbl_text = "Hearts/Spades"`); a count that matches
neither leaves the entry unresolved (`rbb bid alerts` says so). It applies
where the regulator's kind for the call is `announce`, and replaces the
rule's own announce text (and its explanation); without `text` the
announcement is the rule's, as before. Every earlier file loads and reads
the same, but an engine older than 7 refuses a pack that uses the keys
("unknown key"), so such a pack asks for `rule_language_version = 7`.

`only` selects an entry by a card value, on top of `fields`: a table from
an enum field's path to the option, or list of options, the card must hold
(`only = { "bidding_conventions/minor_suit_transfers:style" = ["four_way",
"four_way_reversed"] }`). The entry applies only where every named field
holds one of its options (an unset field reads at its default); a path
that is not a card field leaves the entry unresolved. `bid alerts` plays
the first option when it builds the entry's card. Together: the minor
transfers over 1NT are announced "Clubs" / "Diamonds" in the structures
that are plain transfers (one entry a structure, `call = "2♠/2NT"` and so
on, `acbl = "announce"`, `acbl_text = "Clubs/Diamonds"`), while the relay
style's entry is absent and the rule's alert stands.

#### `we.captain`: captaincy as auction state (rule language 8)

The engine keeps, for each side, the first of its players to limit his
hand (Rick 2026-11-25 and 2026-12-14: the captain is the partner of the
first hand to limit itself). `we.captain is me` when partner limited
first, `is partner` when I did, `is uncertain` while neither has. A call
limits its bidder when it is a pass he was free to make (not in a game
force, not under partner's round force: a passed hand is limited), a
sign-off (the rule that made it `sets ask=signoff`), a preempt (the rule
`sets limit=preempt`: weak twos, preempts, weak jump overcalls and shifts,
preemptive raises, Gambling 3NT, Namyats; or `sets limit=splinter`: responder's splinter, a limited raise), or a bid after which his HCP or
total points (either kind) at their likely ends, or his support points in
the agreed suit, span about four points (`LIMIT_WIDTH`, high less low at
most 4, Rick 2026-12-14: 15-17, 6-9, 10-12, a minimum rebid; a forcing
1NT's 6-12 does not, the call after it does). It is set once, at that
call, and never moves. `captain` (no `we.`) keeps its per-call reading.
Every earlier file loads and reads the same, but an engine older than 8
refuses the term, so a pack that uses it asks for
`rule_language_version = 8`.

#### `we.game`: the game decision, on the cuts model (rule language 9)

`we.game(x[, at[, at_try[, measure]]]) is bid | try | stop` answers whether
game in strain x (a suit or N) is worth bidding now, worth a try, or not
(Rick 2026-12-15; the design is `we-game-design.md` in
bcc-worktrees/game-design-notes, Phase C "build, then balance"). This
version is the **cuts model**: it is the arithmetic today's rules write,
so a rule moved onto it bids and reads as before.

- `bid` when my count plus partner at the anchor `at` reaches
  `game_points`; `try` when it does not, but my count plus partner at
  `at_try` reaches `invite_points`; `stop` otherwise. Both values come from
  the tuning (`valuation.game_points.*`, `valuation.invite_points.*`), so
  the scoring and our vulnerability move them as they move the strength
  bands.
- **My count, by role.** In notrump, my points. In a suit, HCP plus length
  points when I hold more cards than partner has shown there (the long
  hand counts no shortness: Rick 2026-12-02), else support points `tp(x)`
  (the short hand, and 4-4 either: Rick 2026-12-12). A `measure`
  (`hcp + length_points`, `tp(M)`, `points`) replaces the role's count
  where a rule writes another, and fixes my role: `tp(..)` makes me the
  short hand, any other count the long hand.
- **Partner, in his role's measure:** his HCP opposite notrump, his support
  points when I am the long hand, his declarer points when he is.
- **The anchors are words, never numbers:** `likely` (his likely floor, the
  default for `at`, as the strength bands read him), `floor` (his honest
  floor), `mid` (the middle of his likely range, rounded down), `top` (his
  likely top, the default for `at_try`), or a card or tuning parameter,
  a nominal floor that is never below his honest one, as in
  `strength(mine, his, min_open)`. Likely ends exist for HCP; support and
  declarer points read the shown range. The anchors exist so that rules
  can move onto the term with no change of calls; the table model to come
  ignores them, and they are deleted when a family adopts it.
- It reads my hand, so it may not appear in a context's `when`; a rule's
  `shows` that uses it narrows the reader exactly as the comparison it
  replaces (it resolves to a condition on my count, branch by branch).
  Compared with anything but `is bid | try | stop` it is refused.

Examples, from rules on the pack today: opener's accept of a limit raise
(`hcp+length_points >= game_points-11`) is
`we.game(M, mid, mid, hcp + length_points) is bid`; responder's 3NT after
opener's 1NT rebid (`nt_rebid_game`) is `we.game(N, t_nt_rebid_floor) is
bid`; responder's 3NT or 2NT opposite a 15-17 1NT is `we.game(N, floor) is
bid` or `we.game(N) is try`. Every earlier file loads and reads the same;
an engine older than 9 refuses the term, so a pack that uses it asks for
`rule_language_version = 9`.

#### `rbb bid rules --json`

`rbb bid rules` lists the engine's own candidate list at a position (the
list `rbb call` ranks a hand against), read without a hand: the `after`
patterns, context `when`s, card parameters, asks and what the other seats
have shown are judged exactly as when bidding, and a rule whose own `when`
has a public part known not to hold is left out; `shows` and the hand parts
of `when` stay conditions. One JSON object:

- `seat`, `dealer` (`"North"`...), `auction` (PBN calls), `forced`
  (partner's call forces this seat to bid);
- `candidates`, best-ranked first (priority, descriptiveness, file order;
  `prefer`, which reads the hand, reorders only ties), each with: `rank`
  (from 1), `call` (PBN: `2S`, `Pass`, `X`), `rule` (`module`, `file`,
  `line`), `explanation` (filled in), `alert` (the rule's own flag: `null`,
  `{"kind": "alert", "text"?}` or `{"kind": "announce", "text"}`),
  `table_alert` (what the table is told under the engine's regulator,
  ACBL by default: the same shape, with `"delayed": true` for a delayed
  alert), `alert_entry` (the `alerts.toml` entry, 1-based, that decided
  `table_alert`; absent when the rule's flag stood), `artificial`, `priority`,
  `descriptiveness`, `order` (load order), `bindings` (pattern variables:
  `{"x": "C"}`), `shows` (as written) and `shows_resolved` (as the engine
  records it for partner), `when` (as written), `when_folded` (what the
  auction settles replaced by `true`/`false`: what is left depends on the
  hand) and `when_reads_hand`, `denies`, `prefer`, `sets` (`["forcing=round",
  "ask=majors"]`), `read_as` (partner reads the call by this rule: the
  first of its top-priority rules), `same_call` (the other rules here for
  the same call, as `rule` objects), `excluded` (`"partner's call is
  forcing"` for a natural pass under a force, else `null`);
- `rejected` (only with `--all`, in load order): `spec` (the call as
  written: `2x`), `call` (PBN, when the rule got as far as one), `rule`,
  `explanation` (as written), `priority`, `stage` (`after`,
  `context-when`, `call`, `legal`, `when`) and `reason`;
- `inactive` (with `--all`): `[module, why]` pairs for modules the card
  leaves off;
- `warnings`; `knowledge` (the review rows `explain-auction --json`
  prints; left out with `--no-knowledge`).

With `--call X` only that call's candidates are kept; a rejected rule
without a concrete call stays when its written call could be `X`.

With `--rule SPEC` (repeatable; `file:line` with any path suffix,
`rebids.bid:725`, a file, a module, or `module:line`) only the selected
rules are kept in `candidates`, `rejected` and `inactive` (rejections are
collected without `--all`), and a `selection` array is added, one object a
selected rule: `spec`, `rule` (`module`, `file`, `line`), `verdict`
(`applies`: at least one of its calls is a candidate; `fails`: none is;
`inactive`: its module is off for this side; `filtered`: with `--call`,
neither a candidate nor a rejection for that call), `candidates` and
`rejected` (that rule's entries, shaped as above: one per binding or call)
and `reasons` (one line each). A SPEC that names no rule is an error that
lists the near matches.

### Stability

Within one language version, the engine keeps these, and a change to any
of them needs a new language version (and a manifest that asks for it):

- the grammar: every file that parses keeps parsing to the same meaning;
- every term in the vocabulary, with its meaning; the state kinds
  (`forcing`, `trump`, `ladder`, `ask`) and the matching of `asked` and
  `answered`;
- the ranking order (priority, descriptiveness, `prefer`, file order),
  negative inference, the forcing rules and pass when no rule applies;
- module loading: file order by path, `card` / `needs` activation,
  `param` defaults;
- the relay terms (`relay.*`, `sets relay=`) read the scheme of the module's
  convention: an engine reads a pack's scheme files from language 11 on, and a
  pack of language 10 or earlier, whose relay the engine used to carry, has
  none on an engine of language 11 (accepted, 2026-12-18);
- the load-time checks may be made stricter only for code that could never
  have worked (a condition that is always false, say); anything else
  stricter is a new version.

How much the engine derives from the same calls may grow within a
version: the ranges a reading leaves may get narrower (and only
narrower), never excluding a hand the calls allow. A rule that compares
partner's range with a threshold can then change its call, so such an
engine change is measured on the rules, and their `.test` expectations
move with it, as with any engine release. The meaning of every term and
of negative inference stays the same. (2026-10-03: total points, support
points and declarer points tied to the HCP through the known lengths,
and denials kept in their sound part, came this way, without a new
language version; so did, 2026-10-15, suit lengths shaved through the
deck, so that a 1♣ opening's `C>D | (C=3, D=3)` with no major above four
reads as three or more clubs.)

**Removed without a new version (deprecated 2026-12-10, removed after the release sync that followed): the fourteen `bba_nt_*` and
`bba_stay_*` terms** (BBA's fitted counts opposite 1NT and after Stayman),
now the tuning tables `valuation.hand_quality.fitted.*` read by
`hand_quality(<table>)`. Strictly a term leaving the vocabulary needs a new
language version; it came without one because a bump would not help: a
language-4 file that uses them fails on this engine either way, and the
only rules that did (the pack's `one-nt.bid` and `stayman.bid`) moved with
the engine. An older engine refuses the new pack too: `hand_quality(x)` is
an unknown function there, and a table an unreadable tuning value.

Additions that no existing file can notice may come without a new version:
a new term, a new function, a new tool or option. A rule set that uses one
does not load on an older engine (the unknown-term check refuses it), so
bump `engine` in the manifest when you start relying on one.

The `skill` header line (LANGUAGE.md §3, engine 0.2.0) is such an
addition. No existing file can notice it: it only records which teaching
skills a module implements, and changes nothing about loading or bidding.
It is still grammar an older engine does not read (its parser refuses a
header line other than `card`, `needs` and `param`), so it came without a
new language version, and this repository's manifest names `engine =
"0.2.0"`. A skill path is not checked against Bridge-Classroom when the
rules load; `rbb bid check` warns about one that is not a standard
convention or skill (the pack's definitions). The same goes for the `skill` attribute of a card field.

The `kind` header line (LANGUAGE.md §3, engine 0.13.0) is another:
documentation of what a module is (convention, defence, system or
judgement), refused by an older parser like `skill` was.

Engine 0.3.0 adds, the same way: named conditions (`define`, LANGUAGE.md
§3), conditions counted as 1 or 0 in arithmetic, and the terms of the
judgment layer's Phase 0 (`we.fit(x)`, `we.points`, the opponents'
totals and last bid, `favourable` / `unfavourable`, `captain`,
`safe_level(x)`, `quick_tricks`, `bare(x)`, `bare_suits`). `we.hcp` and
`we.tp(x)` are now written out as `hcp + partner.hcp` and
`tp(x) + partner.tp(x)` before a rule is used, which is what they meant
while choosing; how an unchosen call's `we.tp` resolves could differ, and
on the corpus nothing changed (170,633 boards, 2026-09-30). Engine
0.4.0 adds the `force game` declaration (LANGUAGE.md §3) and the `bids`
term. Engine 0.5.0 adds named auction patterns (`define auction`,
LANGUAGE.md §3 and §4), the `systems on` declaration and the `systems 1N`
/ `systems 2N` start of a pattern, and the terms `me.opened`,
`me.named(x)` and `we.systems_on`. No existing file can notice them
(each was a parse error or an unknown term before), so they came without
a new language version. Engine 0.7.0 adds the term `artificial_contract`
(our side's last bid is one a rule marks artificial) the same way. This
repository's manifest names `engine = "0.7.0"`.

What the
engine *knows* may also get sharper within a version (the deck limits,
how a range narrows): rules read it through the same terms, but a call can
change. Such changes are measured on the corpus like a rule change.

## Part 2: good behaviour for convention files

These are the habits the rule set in bridge-common-conventions follows
(its CLAUDE.md and this repository's are the working detail).

- **Every module has a `.test` file** next to it, with a case for each
  rule a hand can reach: `seat hand | auction | expect | why`, under
  `card` / `dealer` / `vul` / `scoring` headers (DESIGN.md, "Rule-level
  tests"); an `ew-card` line after `card` gives East-West a different card
  (a later `card` line sets both sides again). Call expectations go there, not in Rust tests. `rbb bid test`
  and `cargo test` must pass.
- **Every module has a `.notes.md`**: the agreed guidance (who ruled, and
  when), the probe and corpus evidence behind each decision, the accepted
  differences from BBA and why, gaps and open questions. Update it when a
  decision is made or a probe settles something, and cite the probe specs
  (`probes/NAME.toml`) it relies on.
- **Every `.notes.md` has a "Sources" section** saying where the module's
  rules come from (Rick, 2026-09-28: "We should document in our config
  files where we are sourcing the bidding rules"). Name each kind that
  applies:
  - books, articles and URLs, and published convention descriptions;
  - Rick's rulings, with their dates (and the ticket, if one prompted it);
  - BBA probes, by their spec (`probes/NAME.toml`, or the `rbb probe`
    command line when there is no spec), and `bba-cli --all-meanings`
    readings;
  - corpus measurements that set a threshold or decided a choice.

  A rule adopted from a source says where it **differs** from that source
  (a book's range, a convention description, BBA's treatment, Rick's
  wording), and why. Where the source is simply common practice, say
  "standard practice, not yet cited" rather than inventing a citation;
  add the reference when one is found.
- **No "no rule" in live auctions.** When the engine has no rule after its
  side has entered the auction it passes, which is usually a missing
  continuation. `rbb compare` reports these ("no rule in a live auction");
  keep the count at zero for the auctions a module opens.
- **Measure every change on the corpus** with `rbb compare --json` before
  and after, and judge it with both yardsticks: distance from double-dummy
  par (the compare report's "vs BBA") and, for competitive calls,
  `probes/tools/sideimps.py BASE.json VARIANT.json` (IMPs to the side that
  made the first differing call). Adopt it where they agree; where they do
  not, write the trade in the notes and ask. **Par decides, BBA teaches**
  (DESIGN.md): where agreeing with BBA and par disagree, par wins. Restrict
  corpus tables to one card when cards differ.
- **An answer shows what it tells the asker, in honour terms.** A
  keycard, queen, king or control answer writes its meaning in `shows`
  (`keycards(t) in 1|4`, `has(Q,t), has(K,C)`, `!has(K,t)`), not only in
  its text or its `when`: a `when` is the condition for choosing the
  call, and is never recorded as what partner learns. Where the answer
  can come from more than the honour (a queen answer made on ten trumps
  between us), the `shows` says so: `shows has(Q,t) | we.fit(t).min >=
  10` (the partnership sum resolves to the answerer's own length against
  the asker's shown minimum), so that the asker holding the queen reads
  the trump length instead.
- **Find what a decision turns on by making hands** (`rbb grid` specs in
  `probes/`), not by searching the corpus.
- **Name the teaching skills.** A module lists the skills it implements
  with `skill` lines, and a field the skill its convention is taught under
  with its `skill` attribute (Bridge-Classroom's SkillPath strings; the
  known ones are the pack's definitions). A convention Bridge-Classroom has no
  skill for gets a proposed path there. `rbb bid skills` prints the map.
- **Card fields go in the vocabulary.** A module reads only names the pack
  defines; a new treatment is a new treatment or setting there (and a
  `.bbsa` mapping in convention-card's `spec/formats/bbsa-map.toml` when BBA has one), never a guessed
  meaning. An unmapped `.bbsa` key stays in passthrough until its meaning
  is known. Treatments are enum fields tested with `is`
  (LANGUAGE.md §3); the BBA treatment is the `bba` option.
- **Clean room.** BBA is a black box: its auctions, `bba-cli` probes and
  `.bbsa` files. Never read or model rules on decompiled BBA/EPBot code
  (CONTRIBUTING.md).
- **Style.**
  - One module per file; the file is named after the module
    (`jacoby-transfers.bid` holds `module jacoby-transfers`), in the
    directory of its family (`base/`, `notrump/`, `majors/`, `competitive/`,
    `slam/`). Module and param names are lower-case with hyphens (modules)
    or underscores (params).
  - Every rule has an explanation a player would say at the table
    ("Stayman: asks for a 4-card major"), `alert` when it is alertable, and
    a `shows` for what the hand promises; `when` only for what is not
    promised to partner.
  - **The explanation is what the table is told** (Rick, 2026-10-29). The
    engine adds what the call newly showed (`Step::announcement`: "5+
    spades; 10-21 HCP"), and the classroom, the auction explorer and the
    Brill seat's opponents read the result. So the text says what the
    call *shows or asks*, not why this hand chose it:
    - The convention's name first when there is one, then what it
      shows: "Splinter: 4+ ♥, at most one ♠", "Keycard ask in {t}",
      "Mixed raise: 4+ {y}, 7-9 support points".
    - No reasons or judgment: not "the last suit we bid", "the major fit
      replaces the minor", "34 or more between us", "ten+ trumps between
      us: the four level". Keep the reason as a `#` comment above the rule.
    - No notes about the card or the rule set in the text: not "(6-12
      when no limit raise is played)"; the rule's `card` or `when` says
      that. No parentheses unless they belong to what a player would say.
    - A catch-all pass says what it shows, not that the engine ran out
      of rules: "No further bid", "No overcall", not "Defending: nothing
      more to say" or "Game reached: nothing more to say".
    - Rules that read the same call share their name before a colon
      ("Notrump opening: 15-17 HCP, balanced" and "Notrump opening:
      15-17 HCP, 5-4-2-2"): when several rules read a call, the table is
      told the text they share, else only the name, else only the facts.
    - Short: about 50 characters, one clause after the name. HCP and
      lengths are worth stating when they are the point of the call; the
      engine adds the rest.
    - Suits by symbol or `{x}`; the engine spells them out for robots
      ("spades", which Brill parses). Keep the convention names Brill
      knows (Stayman, Jacoby, transfer, splinter, Blackwood).
    `probes/tools/desc_lint.py` lists the texts that break these rules.
  - Write later rounds against state (`asked`, `answered`, `we.trump`,
    `strength` bands), not against listed auctions (LANGUAGE.md §10).
  - Use `priority` sparingly, and say why in a trailing comment.
  - Name a condition that recurs (`define`, LANGUAGE.md §3) rather than
    copying it; judgment thresholds belong in named conditions, where
    they can be cited and tuned.
- **Priority bands.** Priority ranks first, so a band says which layer a
  rule belongs to (docs/JUDGMENT-LAYER.md §4):

  | band | layer | today |
  |---|---|---|
  | +1 … +20 | overrides inside a dialogue | control-bid stop-in-game (20), keycard ask in a control dialogue (11-15), control bids (10-12), keycard ask over a limit raise (1) |
  | 0 … −3 | sequence rules and question-and-answer | the default |
  | −4 … −15 | **judgment**: competition, placement, slam entry | Law of Total Tricks −4, notrump ladder −8/−9, over-3NT −10; sequence modules' own closing passes (−5 … −10) sit here too |
  | −16 … −45 | keep-alive sign-offs in a force | slam-catch game −20, base.bid game in a known fit −38 … −41, game −40 |
  | −20 now, ≤ −50 proposed | silence ("nothing more to say") | the defending side and after-interference passes at −20; base.bid "Game reached" at −50 |

  A judgment rule sits below every sequence rule that describes the hand,
  and above silence. Two cautions. The silence passes at −20 share a
  number with slam-catch's sign-off, so a judgment rule written below −20
  loses to them; they are not yet moved to −50, because there they meet
  base.bid's "Game reached" pass (tried 2026-09-30: 6,942 passes read by
  the other rule, 20 calls changed off our own auctions), so the move is a
  measured rule change of its own. And a sequence module's closing pass is
  either a judgment ("minimum: no game", which should outrank the layer)
  or silence (which should sit below it): say which in its comment.
- **A judgment call must not be read as another rule.** Partner reads a
  call as the highest-priority rules for it whose contexts hold
  (LANGUAGE.md §8). A fallback rule that bids a call a higher rule also
  offers in the same position is read as the higher rule, which is what
  its hand did *not* have. Keep a judgment rule off calls that sequence
  rules give a meaning in the same position (Rick, 2026-09-30: discipline
  and a count, no engine change). `rbb compare` counts our calls read as
  a higher-priority rule than the one that chose them, with the top
  pairs, so a new judgment rule that adds to the count shows up.
  - Comments say why, with the source: a ruling (`Rick, 2026-09-24`), a
    probe, a corpus figure. Longer evidence belongs in the notes.

## Term reference

Generated by `rbb bid terms` from `crates/engine/src/eval.rs`; `cargo test`
fails when it is out of date. Regenerate with
`cargo run -q -p rbb-cli -- bid terms --doc docs/CONTRACT.md`. The
grammar's own words (`after`, `when`, `asked`, `answered`, `maybe`, `is`,
`in`, `shape`, `cheapest(x)`, `jump(x)`, `step(n)`) are in LANGUAGE.md.

<!-- BEGIN GENERATED: rbb bid terms -->

### My own hand

Exact while I choose a call; what I have shown when my call is being read. Bare or with `me.` (`me.hcp`). They may not appear in a context's `when`.

| Term | Meaning |
|---|---|
| `hcp` | high-card points (A 4, K 3, Q 2, J 1) |
| `tens` | tens held |
| `wasted_hcp` | HCP wasted opposite partner's shown shortness: K, Q, J of a suit he has shown at most one card in, the ace too opposite a shown void |
| `working_hcp` | HCP that work opposite partner's shown shortness: `hcp - wasted_hcp` (all of them while he has shown none) |
| `points` | total points: HCP + 1/2 a ten + 1 a card beyond four (whole part) |
| `suit_points` | suit points: HCP + 1/2 a card beyond four (whole part) |
| `balanced` | 4-3-3-3, 4-4-3-2 or 5-3-3-2 |
| `semibalanced` | no singleton or void, no suit longer than six |
| `shortest` | length of the shortest suit |
| `longest` | length of the longest suit |
| `second_longest` | length of the second-longest suit |
| `length_points` | one for each card beyond four in every suit |
| `controls` | controls: ace 2, king 1 |
| `hand_quality` | what the hand is worth beyond its HCP, in hundredths of a point: each honour against 4-3-2-1, tens and nines with an honour or four cards, length beyond four, unguarded honours (tuning `valuation.hand_quality.*`) |
| `good_hand` | a hand that plays better than its HCP: `hand_quality` at or above the cut for the scoring and my vulnerability (tuning `valuation.good_hand.*`) |
| `losers` | losing-trick count |
| `quick_tricks` | quick tricks, whole part: A-K 2, A-Q 1½, A 1, K-Q 1, K-x ½ (Culbertson) |
| `bare_suits` | how many side suits are `bare(x)`: 2+ cards without the ace or king |

### Functions of my own hand

Bare or with `me.`. `x` is a suit, a suit variable or `trump`.

| Term | Meaning |
|---|---|
| `power[(measure)]` | the balance of power in a measure (`power(points) is ours`); bare `power` is HCP |
| `maximum[(measure)]` | my hand in the top of the range my own calls have shown (HCP, or `maximum(points)`): the top two points; in a three-point range the top one, and the middle one when `good_hand` (Rick 2026-12-10, ruling d). `maximum(tp(x))`: my support points in the top 40% (rounded up, at least two points) of the likely total-points range my calls have shown |
| `minimum[(measure)]` | my hand in the bottom of the range my own calls have shown: the bottom two points; in a three-point range the bottom one, and the middle one when not `good_hand`. `minimum(tp(x))`: my support points in the bottom 40% (rounded up, at least two points) of the likely total-points range my calls have shown (Rick 2026-12-14, fast arrival: a 1S opener 15 or less) |
| `strength(mine, his[, at])` | a band (`strength(points, hcp) >= game`): my measure (hcp, points, tp(x), hcp + length_points, ...) against partner's likely floor in his (hcp, points, suit_points), at the rules' combined values: invite 23, game 25, slam try 31, slam `valuation.slam_points`, whatever the scoring. A third argument reads him elsewhere: `top` his likely top (game opposite his maximum), or a nominal floor, a number or parameter (the card's minimum for his call, `strength(points, hcp, min_open)`), never below his honest floor |
| `tp(x)` | total points with x as trump: support points, shortness capped by trumps held |
| `keycards(x)` | aces plus the king of x (`keycards(N)`: the four aces) |
| `has(rank, x)` | holds that card (A K Q J T) in x |
| `quality(x)` | top honours (A, K, Q) in x: poor 0, fair 1, good 2, excellent 3 |
| `top5(x)` | how many of A K Q J T are held in x |
| `hcp_in(x)` | my HCP in x (A 4, K 3, Q 2, J 1): `hcp - hcp_in(s)` leaves out a short suit's honour |
| `stop(x)` | a stopper in x: A, Kx, Qxx or Jxxx |
| `bare(x)` | x is a side suit (not the agreed trump) of 2+ cards without the ace or king |
| `hand_quality(table)` | a fitted count's margin, in hundredths: the hand's count by the fitted table `tuning.valuation.hand_quality.fitted.<table>` (weights by shape for honours, tens, short majors without A or K, shape and short suits) less the table's threshold; 0 or more reaches it. Unknown for another seat |
| `safe_level(x)` | the level our trumps make safe, the Law of Total Tricks: `we.fit(x).min - 6` |

### Auction state

Bare or with `me.`. Public, so fine in a context's `when`, except the judgment hooks `slam_try` and `grand_try`.

| Term | Meaning |
|---|---|
| `opening` | no one has bid yet |
| `last` | my own last call (`me.last`); compare with a call: `me.last=1N` |
| `passed_hand` | I have called, and only passed |
| `bids` | how many bids I have made, not counting passes and doubles (`me.bids`) |
| `has_bid` | I have made a bid, not only passes or doubles (`me.has_bid`) |
| `seat` | my seat from the dealer, 1 to 4 |
| `game_points` | the combined total points of game at this scoring and my side's vulnerability (tuning `valuation.game_points.*`, 25 unless a profile moves it); the strength bands use it |
| `invite_points` | the combined total points from which a hand invites game rather than signing off, at this scoring and my side's vulnerability (tuning `valuation.invite_points.*`, 25 unless a profile moves it) |
| `vul` | my side is vulnerable |
| `game_reached` | our side's last bid is game or higher and it is our contract |
| `pass_forcing` | my pass would be forcing (docs/phase-b/we-compete.md §5.1): RHO's bid holds the contract, partner has not called over it, and we are in a game force, or the shown power is ours and they bid at the three level or higher over our part score, or they bid over our game and the shown power is not theirs; a pass rule here may `sets forcing=round` (a forcing pass), and survives a game force |
| `artificial_contract` | our side made the auction's last bid, a rule marks it artificial, and it answered no question of partner's (relay completions and keycard answers are left out): passing it out plays a contract nobody chose |
| `imps` | IMPs or other total-point scoring |
| `matchpoints` | matchpoints or board-a-match |
| `favourable` | we are not vulnerable and they are |
| `unfavourable` | we are vulnerable and they are not |
| `captain` | I place the contract: partner's shown points span 4 or fewer (12-15) and mine more, or partner has answered my question; read afresh at each call (the auction's captaincy, set once, is `we.captain`) |
| `trump` | `we.trump` |
| `slam_try` | judgment hook: slam is worth trying (placeholder: combined HCP >= 31) |
| `grand_try` | judgment hook: grand slam is worth trying (placeholder: combined HCP >= 35) |

### My position in the auction

Bare or with `me.`.

| Term | Meaning |
|---|---|
| `denied(x)` | in the control-bid dialogue I skipped x (`me.denied(x)`) |
| `cued(x)` | in the control-bid dialogue I have shown a control in x |
| `under_game(x)` | the cheapest bid in x is below game in our agreed suit (3NT if none) |
| `cheapest_rank(x)` | the cheapest bid in x as level x 5 + C0 D1 H2 S3 (`prefer 0 - cheapest_rank(x)`) |
| `seat_vul(p)` | the card text in param p covers my seat and vulnerability: `NV` (`Not Vul`), `Vul`, `1st/2nd`, `3rd-4th`, both in one clause (`NV 1st/2nd`), clauses joined by `or` or `;`; unset or unreadable text covers nothing |

### Other seats

With `partner.`, `lho.`, `rho.`, or `shown.` (what I have shown), besides a suit or suit variable for its length (`partner.S`, `partner.M`). Values are ranges: a comparison holds when it is known; `maybe` asks whether it is still possible.

| Term | Meaning |
|---|---|
| `partner.hcp` | HCP shown |
| `partner.likely_hcp` | HCP shown, at its likely ends: 5% cut from each end of the hands the calls allow, the floor and top the strength bands read (after 1D-1S-2C-2H, fourth suit forcing on 13 total points: 11-18 where `hcp` is 7-30); the shown range without a sample |
| `partner.working_hcp` | HCP shown, less what may be wasted opposite a shortness that seat's partner has shown |
| `partner.wasted_hcp` | what of the HCP shown may be wasted opposite a shortness that seat's partner has shown |
| `partner.tens` | tens (never tracked: 0..4) |
| `partner.hand_quality` | not tracked: -1000..1000 |
| `partner.good_hand` | not tracked: unknown |
| `partner.points` | total points shown (HCP when no call showed points) |
| `partner.suit_points` | suit points shown |
| `partner.balanced` | shown balanced |
| `partner.shortest` | length of the shortest suit, as far as shown |
| `partner.longest` | length of the longest suit, as far as shown |
| `partner.second_longest` | length of the second-longest suit, as far as shown |
| `partner.length_points` | cards beyond four, as far as shown |
| `partner.last` | that seat's last call (`partner.last=3N`, `=P`, `=X`, `=XX`) |
| `partner.opened` | that seat made the opening bid (`me.opened`: I did) |
| `partner.bids` | how many bids that seat has made |
| `partner.has_bid` | that seat has made a bid, not only passes or doubles |
| `partner.jumped` | that seat's last bid was at least a level above the cheapest in its strain |
| `partner.unread` | no rule read that seat's last call: our system gives it no meaning |
| `partner.last_artificial` | that seat's last call is a bid that is not natural: the rule that read it marks it artificial or alerts it, it is a side suit under the game in the suit its side agreed (a cue bid, a try: 4D or 4H with clubs agreed), or the opponents announced it as artificial (a cue bid, an ask, a keycard answer); an answer to partner's question or an ask only when so marked (`rho.last_artificial`) |
| `partner.denied(x)` | in the control-bid dialogue that seat skipped x |
| `partner.cued(x)` | in the control-bid dialogue that seat has shown a control in x |
| `partner.bypassed(x[, call])` | that seat's last bid went past an available bid in x (above `call` when given) |
| `partner.named(x)` | that seat has made a natural bid in x (a suit or N) at any point; calls a rule marks artificial do not count (`me.named(x)`: I have) |
| `partner.has(rank, x)` | A, K, Q or J in x as the calls show it (an answer to an ask, a quality), less my own cards; T unknown |
| `partner.stop(x)` | not tracked: unknown |
| `partner.semibalanced` | not tracked: unknown |
| `partner.tp(x)` | support points with x as trump, when a raise showed them; else HCP |
| `partner.keycards(x)` | aces plus the king of x as shown ("1 or 4" reads 1-4 publicly, exact once my own keycards are out) |
| `partner.controls` | ace 2, king 1, as the honours shown allow |
| `partner.losers` | losing-trick count: what that seat's honours and lengths allow, at its likely ends (5% cut from each end of the hands its calls allow); my own while my call is read: 0..40 |
| `partner.control(x)` | a second-round control in x or better, as the calls show it: an ace, a king, a singleton or void, or a control bid in x |
| `partner.first_control(x)` | a first-round control in x (an ace or void) as the calls show it; a control bid that skipped x denies it |
| `partner.control_round(x)` | the round of the best control in x as the calls show it, 1..4: 1 ace or void, 2 king or singleton, 3 queen or doubleton, 4 none; a range while open ("ace or void" is 1 with the ace unknown); `control(x)` is `<= 2`, `first_control(x)` is `= 1` |
| `partner.quick_tricks` | not tracked: 0..40 |
| `partner.bare_suits` | not tracked: 0..4 |
| `partner.bare(x)` | not tracked: unknown |
| `partner.trump` | length in our agreed suit (`partner.trump.min`) |
| `partner.quality(x)` | A, K, Q in x as the honours shown allow |
| `partner.top5(x)` | not tracked: 0..40 |
| `partner.hcp_in(x)` | not tracked: 0..40 |

### Our partnership

| Term | Meaning |
|---|---|
| `we.trump` | the agreed strain (`is suit`, `is notrump`, `is none`), usable as a suit |
| `we.forcing` | `none`, `round` or `game` |
| `we.named(x)` | either of us has made a natural bid in x (a suit or N) at any point; artificial calls do not count |
| `we.gf` | we are in a game force (`we.forcing = game`) |
| `we.captain` | who places the contract, compared with `is`: `we.captain is me` when partner was the first of us to limit his hand, `is partner` when I was, `is uncertain` while neither has (Rick 2026-12-14). A call limits its bidder when it is a pass he was free to make (a passed hand), a sign-off (its rule `sets ask=signoff`), a preempt or responder's splinter (`sets limit=preempt`, `limit=splinter`), or leaves his HCP or total points at their likely ends, or his support points in our suit, within about four points (high less low at most 4: 15-17, 6-9, 10-12, a minimum rebid; not a forcing 1NT's 6-12); set once, at that call |
| `we.systems_on` | partner's last call is the notrump where our notrump system came on (`systems on`): I am answering it |
| `we.hcp` | my HCP plus partner's range: `hcp + partner.hcp` (`.min`, `.max` are partner's ends) |
| `we.points` | my points plus partner's range: `points + partner.points` |
| `we.working_hcp` | my working HCP plus partner's: `working_hcp + partner.working_hcp` (his HCP shown while I have shown no shortness) |
| `we.fit(x)` | my length in x plus partner's range: `x + partner.x`; `.min` is the known fit |
| `we.tp(x)` | my support points with x as trump plus partner's: `tp(x) + partner.tp(x)` |
| `we.keycards(x)` | my keycards plus partner's answer, within the deck's five |
| `we.keycards_high(x)` | the odds, in percent, that partner holds the higher of the keycard counts his answer and the deck leave ("1 or 4" facing my 1: 1 or 4), from the combined HCP range and my own keycards (a table of random solved deals with an eight-card trump fit, the pack's keycards-fit.txt); 100 when one count is left, unknown without the hand |
| `we.keycards_assume_high(x, style)` | bid six now on the higher keycard count rather than sign off in five and let partner correct: the odds of `we.keycards_high` reach L / (L + (1 - c) G) of six over five at this scoring and vulnerability, `c` the chance partner corrects a wrong stop from the card's style (`always`, `never`, `unless_strong`; true is unless_strong, false never) and the teller's shown HCP floor; unknown without the hand |
| `we.slam(x)` | layer 1: the chance, percent, of twelve tricks with x trumps, from a table of double-dummy counts (the pack's slam-odds) over what partner may hold: his length, declarer and support points ranges, and the keycards once answered; unknown without the hand |
| `we.grand(x)` | layer 1: the chance, percent, of thirteen tricks with x trumps (as `we.slam`; the trump queen is a key of the table) |
| `we.worth_yes(level, x, c)` | layer 2: a small slam (level 6) or grand (7) in x is worth bidding now: its chance reaches L / (L + (1 - c) G) of the scoring, vulnerability and `c`, the percent chance partner corrects a wrong stop (tuning `slam.worth = menu`: the menu's best contract over the trick distribution, against the other table's, failing slams doubled with the yardstick's p, is the level or higher) |
| `we.worth_ask(level, x, c)` | layer 2: not worth bidding blind, but worth asking for keycards: it pays on the answers that keep it (`slam.worth = menu`: each class of keycards missing playing what the rules bid after the answer, valued over the trick distribution, beats the best now). With a word first (rule language 12), `we.worth_ask(word[, call[, trump[, stepped over...]]][, !taken...])`: asking partner the question `word` (a `sets relay=` word of the module's relay scheme, or an answer list of the pack) is worth more than the best contract now (`we.place`): every answer is the call it is, and is worth the best contract still open after it. `call` is the ask (left out, the next relay step); one question of look-ahead; unknown as `we.place` |
| `we.place(call[, !taken...])` | rule language 12: of the contracts I can still play (game and above, in notrump and in suits of seven cards together), the one `call` leaves us in has the best expected score: counted on 200 deals of partner's hand as his calls leave it, every strain on the same deals, at this scoring and vulnerability, a failing slam doubled with the yardstick's p. `P` is our last bid. True for one call only. The relay's next step, and each call written `!4N` (it means something else here), is no placement; seven only with every keycard and the trump queen ours for certain. A hand term: unknown to a reader, and when partner's lengths are not exact or too few hands fit (docs/PRIMITIVES.md 5.6) |
| `we.worth_try(level, x, c)` | layer 2: worth bidding only with partner at the top of what he has shown (an invitation, a control bid) |
| `we.control(x)` | a second-round control in x between us: mine (A, K, a singleton or void) or partner's (`partner.control(x)`) |
| `we.uncontrolled([round])` | how many side suits (all four with no suit agreed) neither of us controls, as a range: slam is off with one. With a round (`we.uncontrolled(1)`) the suits without a control of that round or better: 1 is the grand gate (first-round controls); no round is 2 |
| `we.control_round(x)` | the round of our best control in x, 1..4 (see `partner.control_round`): mine exactly, partner's as the calls show it, the better of the two |
| `we.quality(x)` | how many of A, K, Q in x we hold together: mine and partner's shown range, limited by the deck (`we.quality(t) = 3` is a solid trump suit) |
| `we.losers` | my losing-trick count plus partner's (`partner.losers`) |
| `we.compete(x)` | the competitive answer (docs/phase-b/we-compete.md), compared with `is`: `we.compete(x) is act` in our strain x (or `stop`, `double`, `defer`), bare `we.compete is act` for some strain; from the trick model (the Law's total split by power, `tuning.compete.*`), my HCP and my lengths in x and their suit, partner's shown ranges, vulnerability and scoring; false where their contract is not a suit bid; `defer` only where my pass is forcing |
| `we.game(x[, at[, at_try[, measure]]])` | the game decision in strain x (a suit or N), compared with `is`: `we.game(x) is bid` (or `try`, `stop`). The `cuts` model, today's arithmetic: bid when my count plus partner at `at` reaches `game_points`, try when my count plus partner at `at_try` reaches `invite_points`, stop otherwise. My count is `measure` if given, else by role: points in N; in a suit HCP plus length when I hold more cards than partner has shown, else `tp(x)`. Partner is read in his role's measure (HCP opposite N; support points when I am the long hand; declarer points when he is). Anchors are words: `likely` his likely floor (default for `at`), `floor` his honest floor, `mid` the middle of his likely range, `top` his likely top (default for `at_try`), or a card parameter (a nominal floor, never below his honest one); hand-dependent |

### The opponents

| Term | Meaning |
|---|---|
| `they.bid` | the opponents have bid or doubled |
| `they.vul` | the opponents are vulnerable |
| `they.hcp` | LHO's and RHO's HCP ranges added |
| `they.fit(x)` | LHO's and RHO's lengths in x added |
| `they.level` | the level of the opponents' last bid (none before they bid) |
| `they.strain` | the strain of the opponents' last bid, usable as a suit |
| `they.still_bidding` | one of the opponents' last calls is not a pass (or one has not called yet) |
| `they.game_reached` | the opponents' last bid is game or higher and it is their contract |
| `they.over_our_game` | their last bid holds the contract and was made over our bid of game or higher |

### The relay

| Term | Meaning |
|---|---|
| `relay.controls` | my count as the convention's relay scheme counts it (rule language 11: the scheme file of the module's convention; its `[count]` weights); `controls` stays as it was. For a seat whose hand I do not see, what its honours allow, with the lengths its calls settled. No value in a module whose convention has no scheme |
| `relay.answer` | the step my hand gives to partner's pending relay ask (a count ask or a walk ask of the convention's relay scheme), capped at the scheme's last bid (its `[flow]` last bid): a function of my cards, my shown exact pattern and the public state (`sets relay=`); a hand term, and no value (the condition is false) when no relay ask is pending or my pattern is not exact. Partner reads `shows relay.answer = n` by keeping the honour holdings that give n |
| `relay.room(call)` | `relay.room(4{trump})`: after any answer partner can give to my next relay (the cheapest call above the last bid that is not a sign-off: the scheme's `[stepover]`, as `step(1 skip 3N long6)` reads it), `call` is still a call I can make that is not itself the relay: the answer is that call or a cheaper bid in its strain (I pass), or the call lies above the answer and is not the next relay (the Death Response, Ch. 14 pp. 226-227). False when some answer, over the holdings he may have less my cards, leaves no room; unknown when I do not see the hand (a reader never finds the rule impossible), his pattern is not exact or the call is unknown; a hand term |
| `relay.ready` | the seat's four lengths are publicly exact, so the relay function can run (`relay.ready`, `partner.relay.ready`) |
| `relay.counted` | `partner.relay.counted`: partner's count is settled for the walk asks, a single value or within the scheme's lump (a lump: the next relay is a walk ask, not a count ask) |
| `relay.denial` | `partner.relay.denial`: a denial ask (or the queens shortcut) has been made in this relay, so the control ask is behind it |
| `relay.more` | `partner.relay.more`: some holding partner may have can still say something to the next denial ask (true when all can, unknown when some can) |
| `relay.next` | `partner.relay.next`: the range of steps partner may answer to the next relay ask over the holdings he may have (my cards removed), capped at 7♣ from the cheapest bid; `.max` is the worst answer |

### Other names

| Term | Meaning |
|---|---|
| `N` | notrump, as a strain (`NT` too) |
| `NT` | notrump, as a strain |
| `strength` | my total points as a band against partner's likely range (5% cut from each end of the hands his calls allow): `strength=invite`, `strength>=game`, `strength is game`; game from `valuation.game_points.*`, slam from `valuation.slam_points` (33) |
| `suit_strength` | the same with suit points |
| `power` | the balance of power: `power is ours` (our likely combined HCP, my own and partner's likely range, at least `valuation.power_majority`, 21), `power is theirs` (at most 40 less that), `power is even`; theirs narrowed by their shown floors and tops; `power(points)` with total points |

### Words

Values compared with `=` or `is`.

| Term | Meaning |
|---|---|
| `game` | a forcing level (`we.forcing = game`), and a strength band |
| `round` | a forcing level: partner may not pass at the next turn |
| `none` | no forcing level; with `is`, no trump agreed (`we.trump is none`) |
| `suit` | with `is`: the agreed trump is a suit (`we.trump is suit`) |
| `notrump` | with `is`: the agreed strain is notrump |
| `top` | in `strength(mine, his, top)`: partner's likely top, not his floor |
| `poor` | suit quality 0: none of A, K, Q |
| `fair` | suit quality 1: one of A, K, Q |
| `good` | suit quality 2: two of A, K, Q |
| `excellent` | suit quality 3: A, K and Q |
| `signoff` | strength band: too weak to invite (`strength=signoff`) |
| `invite` | strength band: invitational opposite partner's range |
| `slam_invite` | strength band: enough to invite slam |
| `slam` | strength band: enough for slam opposite partner's minimum |
| `A` | the ace, in `has(A, x)` |
| `K` | the king, in `has(K, x)` |
| `Q` | the queen, in `has(Q, x)` |
| `J` | the jack, in `has(J, x)` |
| `T` | the ten, in `has(T, x)` |

### Names accepted by form

Checked by shape rather than listed.

| Term | Meaning |
|---|---|
| `S H D C` | a suit: its length in a comparison (`S>=5`), else the suit (`stop(S)`) |
| `M, m, x, y, z, t, ...` | suit variables, bound by a pattern (`after 1M (P)`) or a question; `M` a major, `m` a minor |
| `<param>` | a module `param`, the card value it names |
| `.min / .max` | the ends of a range: `partner.hcp.min` |

### State set by `sets`

Not conditions: what a rule's `sets` clause may assign (`sets forcing=game, trump=x`). Another name, or a value of another form, refuses the load.

| Term | Meaning |
|---|---|
| `sets forcing=round/game/none` | `round`: partner may not pass if RHO passes; `game`: neither partner may pass below game (a round force never weakens it); `none` ends a force |
| `sets trump=x` | the agreed strain: a suit, `N`/`NT`, a suit variable or `trump` |
| `sets ladder=control/stopper` | a ladder call (control or stopper bids, recorded alike): the suits it skipped, other than trump, become `denied(x)` for the caller, the suit it names `cued(x)` |
| `sets limit=preempt/splinter` | the call limits its bidder whatever its range (`preempt`: a weak two, a preempt, a weak jump overcall or shift; `splinter`: responder's splinter, a limited raise): partner is the captain (`we.captain`), unless one of us limited earlier |
| `sets captain=me` | captaincy by agreement: the caller is the captain (`we.captain`), as if his partner had limited his hand; sticky like a limit (the first of us to limit or to say so keeps it). The KK asker's first relay; it changes who may start a slam move (what a call may choose), never how any call is read |
| `sets relay=<word>` | a relay ask: the word names the stage the ask puts the relay in, one of the words of the convention's relay scheme (rule language 11; the control ask, the next denial ask, ...); also sets the pending ask (kind `relay`). Partner's answer is `shows relay.answer = n`; the call that follows any other call of the asker, or an opponent's bid, ends the relay (docs/CONTRACT.md "Relay answers") |
| `sets ask=kind(x, ...)` | a question to partner, read by `asked kind(...)` and `answered kind(...)`; the kind is a free name, the arguments (optional) each a suit, `N`/`NT`, a suit variable or `trump` |

<!-- END GENERATED: rbb bid terms -->
