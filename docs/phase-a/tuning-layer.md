# The tuning layer (design)

Status: **approved; step 1 (the engine) built** (2026-12-05). Rick asked
for it on 2026-12-05 and approved the design and all seven
recommendations of section 11 the same day (answers below). It changes
Phase A step 2 (ROADMAP 5.5): the "new" values in the Phase A inventory
become **tuning values**, not card fields. Most of them are named in
`docs/phase-a/fields.md` on branch `phase-a-inventory`.

Progress against section 7:

1. **Engine PR (rbb): built** (branch `tuning-engine`). Rule language 3
   readable; `tuning/` loaded from a pack checkout, a plain directory,
   a snapshot's `tuning` key and WASM's runtime `tuning`; `param x =
   tuning.*` and `priority <name>`; profile selection and precedence;
   the `--set` split; `.test` words; WASM `cards.tuning`; `rbb tuning
   show` / `diff`; `Valuation` reads `valuation.nt_length_points` where
   declared. Identity with today's pack checked (the PR lists the runs).
   Departures from the text below are listed under "As built".
2. Pack PR "tuning skeleton": not started.
3. rbb PR "cards pick profiles": not started.
4. to 6.: not started.

Rick's answers to section 11 (2026-12-05): 1. profile files live in the
pack (`tuning/`); 2. a profile's `[card]` fills card fields a card leaves
unset; 3. profiles are flat, no `extends`; 4. `standard` is a sixth
profile; 5. only agreement values become tuning values now, judgment
thresholds wait for Phase C; 6. `priority` may read a tuning value;
7. `general.style` goes once nothing reads it, with a card migration
(step 6, later).

**As built (step 1).**
- `priority <name>` is stored beside the literal (`Rule::priority_param`)
  so the JSON IR of existing rules is unchanged; the system fills in
  `priority` per side. A param the card leaves unset ranks as 0.
- A rule set whose manifest says language 1 or 2 may not use `tuning.*`
  params or `priority <name>`: the load is refused, so a pack cannot use
  them before it bumps (and stranding older engines is impossible).
- The legacy selectors pick a profile only when the rules have one of
  that name, `general.system = brill` before `general.style` (Brill.json
  leaves the style unset; a card that leaves it unset selects no profile
  and plays `common.toml`, which holds the no-style defaults, so
  `standard.toml` carries only the textbook values a card asks for by
  setting `style = standard`); an explicit `--tuning` or `metadata.tuning` naming a
  missing profile is an error. `none` names "common.toml alone".
- Without a declared `valuation.nt_length_points` the engine keeps its
  built-in rule (4; 0 under `general.style = bba`), so today's pack
  bids exactly as before.
- `rbb tuning show` takes `--set tuning.k=v` too, and `rbb tuning diff`
  came with it. `bid rules` does not yet print a tuning param's value
  and profile (`js_minor = 18 (bba)`), and `explain-auction` /
  `call --json` / the compare JSON do not yet name the profile: small
  follow-ups, left out to keep outputs identical for the identity check.
- The probe tools' `--set` words reach the split unchanged (grid specs'
  `our`, `probe --our-set`, `self_ab.py`, `conv_ab.py`); `match.py`'s
  Rusty robot gained `tuning=P` and `their_tuning=Q` options (it bids
  through `call --batch`, which has no `--set`).

## 0. Summary and recommendation

**What Rick asked for.**
- The numbers that vary move out of the `.bid` rules into named values.
- Those names are not card vocabulary. They are not in the card editor,
  not in a `.bbsa` export, and not in the names we share with
  Thorvald's Brill.
- Every Rusty tool reads them: the engine, the CLI, the WASM build and
  the seat service.
- They live in several files:
  - one common file with every value and its default, which is today's
    literal;
  - one override file per robot, holding only what differs.
- A robot card picks its file.
- Style branches that differ only in numbers collapse into these files.
- A value can later graduate to a shared card field.

**Recommendation: separate tuning files in the pack, read by `param`.**
Option B below.

- **Files.** The pack gets a `tuning/` directory:
  - `tuning/common.toml` holds every value, with its default and
    description.
  - `tuning/<profile>.toml` holds a profile's overrides. The profiles
    are `bba`, `gib`, `brill`, `ben` and `standard`.
- **Reading a value.** A rule reads a value through the `param` line it
  already uses for card values: `param js_minor = tuning.rebids.after_1nt.jump_shift_minor_min`.
  - The parser does not change.
  - The `tuning.` prefix is resolved against the tuning files instead of
    the card vocabulary.
  - A name that is not in `common.toml` refuses the load.
  - An explanation string can print the value (`{js_minor}`), as it
    prints a card param today.
- **Choosing a profile.** A card names its profile in
  `metadata.tuning`. Card metadata is not vocabulary, and the editor
  keeps it on a round trip. For example, the stock card JSON `Brill` (the pack's `cards/json/`) sets
  `"tuning": "brill"`. A `.bbsa` card has no such place, so the CLI and
  WASM take `--tuning PROFILE` per side.
- **Precedence**, lowest first: `common.toml`, then the profile's
  `[tuning]`, then `--set tuning.<key>=v`.
- **Retiring the old selectors.** During migration, `general.style` and
  `general.system = brill` still select their profile. At the end both
  leave the card vocabulary, so robot styles stop being card values at
  all.

**Why not the smaller change.** The smaller change would make tuning
values settings in a `tuning` section marked private, like the pack's
new `hidden = true` on `general.style`. It is smaller only in code, and
it breaks two of Rick's requirements and one pack rule:

1. **The names would still be card vocabulary.** They would sit in
   `pack.json`'s `settings`, which is the shared standard, and in
   `rbb card schema` and card JSON. `hidden` is not modelled anywhere
   today. `bridge_card::FieldDef` has no such attribute and ignores it.
   Filtering exports and the editor would need a convention-card
   release.
2. **Robot override files would have to be cards.** A `.bbsa` card,
   which is every Practice-Bidding-Scenarios run, could not pick one.
3. **Tuning would fall under the settings promise.** The pack's
   additive-only promise (pack CONTRACT section 12) says a setting's
   name and `default` never change without a migration. Tuning values
   change all the time, which is their whole purpose.

**What it costs.**
- About 8 to 10 days of engine, CLI, WASM and pack work before the
  first rule converts (section 10).
- A rule-language bump from 2 to 3, so that an older engine refuses a
  pack that reads `tuning.*` with a clear message.
- No change to the card schema, the `.bbsa` map or convention-card.

**What it retires, honestly.** The Phase A inventory counts 473
`style is` / `system is` tests. Of those, 35 are pure "values" branches.
Another 87 are "inline" and 25 are "extra-test", and most of those can
also become tuning values (a number, or a yes/no switch). That is about
150 tests that collapse.

The rest do not collapse into numbers:
- 91 are "valuation" (BBA's ways of counting), which are judgment for
  Phase C;
- 110 are "rewritten" (different conditions on each side);
- 21 are "only-here" (a call that exists only under one style);
- 102 are "block" (a whole context switched by style).

The design gives those a named yes/no or enum tuning switch, so that
rules stop naming robots (`tuning.preempts.weak_two_side_major_jack`,
not `style is not standard`). That retires the robot names, but not the
branches. "Retiring most `style is` tests" is true of the robot *names*.
The branches themselves fall by about a third.

## 1. How it fits what exists

### 1.1 Loading a rule set

`rbb_engine::load_rules(dir)` (`crates/engine/src/lib.rs`) reads three
kinds of source:

- **A pack checkout** (`bridge-pack.toml` present):
  - `read_manifest` checks `rule_language_version` against
    `LANGUAGE_VERSION` (2) and `OLDEST_LANGUAGE_VERSION` (1).
  - `rules_vocabulary` builds the card vocabulary with
    `Vocabulary::load_pack`, from the pack's `conventions/` and
    `settings/*.toml`, plus convention-card's `.bbsa` map.
  - It also reads `announced-names.toml` and `alerts.toml`.
  - Every `.bid` file is compiled against the vocabulary's registry and
    sorted by path.
- **A plain rules directory:**
  - It uses its own `card/fields.toml` and `card/bbsa-map.toml` when it
    has them (`Vocabulary::load`), and the standard vocabulary
    otherwise.
  - Its manifest is `conventions.toml`.
- **A published snapshot** (`pack.json`):
  - `compile_snapshot` does the same from one JSON document.
  - `Vocabulary::from_snapshot` reads its `settings`, `conventions` and
    so on.
  - The rule files are in `files`.
  - Optional keys (`announced_names`, `alerts`) are read when present
    and ignored when absent, so older snapshots still load.
  - `compile_rules` is the text-only path that WASM uses for rule sets
    supplied at run time (`rules`, `fields`, `bbsa_map`, `manifest`).

The result is a `RuleSet { manifest, vocab, modules, announced, alerts }`.
A card must be loaded in `rules.vocab`, and `Engine::new` asserts it.
**The tuning set becomes one more member of `RuleSet`**, loaded on all
three paths the way `alerts` is.

### 1.2 How `param` works

- **Grammar** (`crates/bidspec`): `param <name> = <path> [default <v>]`
  is stored as `ast::Param { name, path, default, line }`.
  - The path is an address in the card vocabulary: an ID, `<id>:<treatment>`,
    or a dotted setting.
  - `bidspec::check` reports unknown paths and old aliases.
- **Load-time checks in the engine:**
  - `system::check_card_refs` checks that the path is a field, that the
    default fits it, and that `x is opt` names a real enum option.
  - `eval::check_terms` refuses any bare name that is not a term, a
    param, a define or a binding.
- **Resolution in `System::new(card, modules)`:**
  - `param_value` gives `card.effective(path)`, else the param's
    `default`, else `Nothing`, so `style is bba` is false on a card
    that is silent.
  - Values become `Val`: int becomes `Num(point)`, bool becomes `Bool`,
    text becomes `Sym`.
  - Each module gets a `Params` map. Defines read their own module's
    params under qualified names.
  - In an expression, `Ctx::name` looks a bare name up in bindings
    first, then in params.
  - `interpolate` prints `{name}` in an explanation, which is how
    `"{two_nt_min}-{two_nt_max} HCP"` works today.
- **One `System` per side**, made from that side's card. Both partners
  and the opponents read a side's calls through that side's System, so
  per-side values are already the model. Tuning only has to feed
  `param_value`.

`priority` is an integer literal (`ast::Rule::priority: Option<i64>`).
It cannot read a param today. Section 3.5 shows why the refactor needs
it to.

### 1.3 Cards, `--set`, and card JSON

- `bridge_card::Card` holds `metadata` (`name`, `description`, `tags`,
  and `other`, a free map the editor keeps), `values` by canonical path,
  `bba_passthrough`, `other_agreements`, and `extra`. Keys starting with
  `_` are kept and never read.
- `--set path=value` (`card.apply_change`) is on `compare`, `call`,
  `bid-pbn`, `explain-auction` and `bid rules`. `compare` also has
  `--ns-set` and `--ew-set`. A `.test` `card` line applies its trailing
  `path=value` words the same way. All of these accept vocabulary
  paths only.
- `rbb_assets::card_json(name)` returns the stock card's JSON where one
  exists (`cards/json/`). The CLI's `card_or_stock`, the `.test` runner,
  the seat service (`Bidder::load_card`) and WASM all prefer it to the
  `.bbsa`. So `Brill.json` (`general.system = brill`), `21GF-GIB.json`
  and `BEN-GIB-BBO.json` (with `preempts.vul_one_honour`) are what those
  names play.
- `compare` reads Practice-Bidding-Scenarios' own `bbsa/` and never the
  JSON (`compare::load_card`). A robot's extra settings therefore need
  `--ew-set` there today (cards/README.md).
- `general.style` is read by rules as a param (16 modules) and by the
  engine itself: `Valuation::for_card` sets `nt_length` to 0 under
  `bba`.
- `general.system` is a text field that only the Brill card sets. Rules
  test `system is brill`.

### 1.4 The snapshot

- `scripts/build_snapshot.py` in the pack writes `pack.json` and
  `manifest.json` on every push to `main` (`publish.yml`, branch
  `published`).
  - `pack.json` holds the pack file, `conventions`, `skills`,
    `settings`, `contexts`, `functions`, `levels`, `alerts`,
    `announced_names`, `deals`, `migrations`, and `files` (the source
    text of the `.bid`, `.test` and `.notes.md` files).
  - The manifest has hashes, the source commit, the format numbers and
    the rules number, which counts commits touching a source file
    (`SOURCES`).
- `scripts/sync_pack.py` here copies it into `pack/pack.json`, keeping
  only `.bid` and `.toml` files, and `rbb-assets` compiles it in.
- A reader ignores keys it does not know (pack CONTRACT section 1).

### 1.5 Contract and versions

- docs/CONTRACT.md, "Stability": the grammar, the terms, the ranking,
  module loading and `param` defaults are fixed within a language
  version. A change that makes existing files load differently, or not
  at all, needs a new version.
- The pack's `bridge-pack.toml` says `rule_language_version = 2`.
- The pack's CONTRACT has three numbers: `pack_format_version`,
  `card_schema_version` and `rule_language_version`. Adding an optional
  key or directory changes none of them, unless an existing reader
  would misread it.

### 1.6 WASM

- `createEngine` takes `cards: {ns, ew, set}`. A card spec is a stock
  name, `{bbsa}` or `{json}`.
- A rule set can be supplied at run time as `rules`, `fields`,
  `bbsa_map` and `manifest`, or as a whole `pack` snapshot.
- `API_VERSION` is 1. New optional fields do not bump it (docs/WASM.md).

### 1.7 `hidden = true` (pack d4c1a02, PR #139)

- `hidden` is a documented attribute in `settings/README.md` and the
  pack CONTRACT section 5: "a setting an engine reads that people don't
  fill in: an editor doesn't offer it; a card keeps it".
- Nothing reads it yet. `FieldDef` (convention-card v0.47.0) has no
  `hidden` member, and serde drops the key.
- A hidden setting is still card vocabulary. It is in the snapshot's
  `settings`, in `rbb card schema`, in card JSON, and under the
  additive-only promise.
- That fits `general.style` as a card value. It does not fit
  Rick's "not part of the shared card vocabulary".

### 1.8 What Phase A already measured

`docs/phase-a/summary.json` and `fields.md` are on `phase-a-inventory`,
made from the pack's `bottom-review` (bba8707):

- 4,244 literal strength comparisons, in 93 modules. Of these, 3,078 are
  agreement, 1,425 judgment, 206 structure and 183 unsure.
- 792 proposed fields: 744 new, 31 robot-only, 3 absorbed and 14
  existing.
- 7 fields already have robot overrides.
- 473 style tests, with the verdicts in the summary above.

On `bottom-review`, `general.style` has the options `standard`, `bba`
and `gib`. On main it has only `standard` and `bba`.

The tuning layer is where the 744 "new" names go, unchanged as
proposals. The 14 "existing" stay card fields. The robot-only and
absorbed ones become profile overrides.

## 2. The options

| | A. Private settings | **B. Tuning files (recommended)** | C. A second vocabulary in bridge-card |
|---|---|---|---|
| Where values live | `settings/tuning.toml` in the pack, `private = true` | `tuning/common.toml` plus `tuning/<profile>.toml` in the pack | A new private vocabulary layer in convention-card's `bridge-card`, with values stored on the card in a separate map |
| How rules read them | `param x = tuning.y` (already works) | `param x = tuning.y` (resolved against the tuning set) | The same as B |
| Card vocabulary | **Yes**: the snapshot's `settings`, `card schema`, the vocabulary ID | No | Half: the card crate knows them |
| `.bbsa` and editor | Needs filtering: a convention-card release, and Bridge-Classroom must learn `private` | Untouched | A convention-card release |
| How a robot overrides | A robot card sets the values; `.bbsa` cards (PBS) can't, so runs need `--set` lists | A profile file; any card, `.bbsa` included, picks it with `--tuning` or `metadata.tuning` | A card |
| "Adding a robot never touches another's file" | Each robot's card JSON (in rbb) | Yes, one file each | Card JSONs |
| Changing a default or name | **Forbidden** without a migration (additive-only, section 12) | Free: tuning keys promise nothing | Free, if the promise is written that way |
| `--set` | Works today | Needs a split: `tuning.*` goes to tuning, the rest to the card | Works |
| Graduating to a shared field | Drop `private` (cheapest) | Move the key to `settings/` and the overrides to `[card]` (section 9) | Move the key between layers |
| Engine and tool work | ~2 days (filtering exports, the editor, private reads) plus a convention-card release | ~8 to 10 days (section 10) | ~10 days plus a convention-card release and pin move, across three repos |
| Repos touched | pack, convention-card, Bridge-Classroom, rbb | pack, rbb (the seat service by pin bump only) | pack, convention-card, rbb |

A fails the main requirement and the additive-only promise. C puts
Rusty-private names into the shared card crate, which is the boundary
Rick drew. B is the one that meets every requirement. Its extra cost
over A is mostly the `--set` split and the profile choice, which is
work any option needs if `.bbsa` runs are to select a robot.

## 3. The design

### 3.1 Files and where they live

```
bridge-common-conventions/
  tuning/
    README.md          what tuning is, the file format, the promise (none)
    common.toml        every key: default (today's literal), kind, bounds, desc
    bba.toml           BBA's profile: only keys that differ
    gib.toml           GIB's (21GF-GIB)
    brill.toml         Brill's
    ben.toml           BEN's (starts empty: BEN plays our default today)
    standard.toml      the textbook treatments (today's `style is standard`)
```

**Robot files live in the pack, beside `common.toml`.** That is the
recommendation, for four reasons:

1. **A conversion is one atomic change.** Each Phase A conversion
   changes a rule, adds a key to `common.toml`, and sets the robots'
   values, all at once. If the robot files lived in rbb, every
   conversion would be two PRs in two repos, and the robots would bid
   wrongly in the window between them.
2. **`--rules-at <ref>` versions them with the rules.** The before and
   after runs of an identity check then read the same profile state.
   With profiles in rbb, `--rules-at` would combine old rules with new
   profiles.
3. **The pack's own CI** (`bid test` on `.test` cases that name a robot
   card or profile) needs them.
4. **The snapshot carries them.** WASM, the seat service and a host
   that fetches `published` get the profiles with the rules they
   belong to.

The cost is that a new robot's file is a pack PR. That is the same
place its rules already go.

The pack is public, and so are the tuning files. "Private" means
outside the card vocabulary and outside any promise. It does not mean
secret (repos are public by default; Rick, 2026-12-03).

### 3.2 `tuning/common.toml`

The layout follows `settings/*.toml`:
- one table per section;
- one line per key;
- the name is `tuning.<section>.<key>`.

The kind comes from the value's type. An enum names its `options`.

```toml
# Tuning: Rusty's private constants. Not card vocabulary; no stability promise.
# A key is `tuning.<section>.<key>`. Attributes:
#   value    the default: today's literal (int, bool, or an enum option)
#   options  (enum) the values a profile may choose
#   min/max  (int) bounds a profile or --set must respect
#   kind     agreement | judgment | switch  (Phase A's kinds; `switch` is a
#            yes/no or enum that replaced a `style is` block)
#   desc     one line
#   graduated  (instead of value) the card setting it became (section 9)

[rebids]
"after_1nt.jump_shift_minor_min" = { value = 19, min = 15, max = 22, kind = "agreement", desc = "1M-1NT-3m: suit points from" }
"after_1nt.jump_shift_minor_priority" = { value = 0, min = -5, max = 5, kind = "switch", desc = "1M-1NT-3m: rank of the jump shift against the other rebids (BBA: ahead of 2m)" }
"jump_rebid.suit_points_min" = { value = 16, min = 14, max = 18, kind = "agreement", desc = "1x-1y-3x: suit points from" }

[preempts]
"weak_two.hcp_max" = { value = 10, min = 8, max = 12, kind = "agreement", desc = "Weak two: HCP up to" }
"weak_two.side_major_max" = { value = 4, min = 3, max = 5, kind = "agreement", desc = "Weak two: longest side major (a four-card one only without the jack)" }
"weak_two.side_major_jack_rule" = { value = true, kind = "switch", desc = "A four-card side major stops a weak two only when it holds the jack or better" }
"natural_5m.length_min" = { value = 8, min = 7, max = 10, kind = "agreement", desc = "Natural 5m opening: length from" }

[valuation]
"nt_length_points" = { value = 4, min = 0, max = 5, kind = "judgment", desc = "Engine: length points count from this length in notrump (0: none)" }
```

**Section names are the inventory's PR groups:** openings, responses,
rebids, competitive, doubles, majors, notrump, preempts and slam. There
is also `valuation` for the values the engine reads itself
(section 3.8).

The keys keep the inventory's proposed names
(`<round>.<band>.<measure>_<min|max>`), shortened where the section
already says it. All 744 in one file is long but greppable. Split it into `tuning/common/<section>.toml`
only if it gets unwieldy, and with the same names.

### 3.3 A profile

```toml
# tuning/bba.toml: what BBA does, as far as probes and the corpus show.
# Only keys that differ from common.toml. Each with its evidence.
[profile]
description = "BBA (EPBot) as probed; for A/B tests against BBA"

[tuning]
"rebids.after_1nt.jump_shift_minor_min" = 18        # rebids.notes.md, BBA jumps sooner
"rebids.after_1nt.jump_shift_minor_priority" = 1
"rebids.jump_rebid.suit_points_min" = 15
"valuation.nt_length_points" = 0                    # BBA counts no length in NT

[card]
# Card-field values this robot plays where the card itself is silent
# (section 3.6); none for BBA.
```

```toml
# tuning/brill.toml: Thorvald Aagaard's Brill, from /explain (2026-10-15).
[profile]
description = "Brill robots (the dailies)"

[tuning]
"preempts.weak_two.side_major_max" = 4              # "H <= 4 and S <= 4", no jack rule
"preempts.weak_two.side_major_jack_rule" = false
"preempts.natural_5m.length_min" = 9

[card]
"preempts.vul_one_honour" = true                    # Rick, 2026-12-05 (3b)
```

- **Shape.** `[tuning]` holds plain values. `[profile]` holds metadata
  only.
- **No inheritance in the first version.** There is no `extends`. Brill
  was built from 21GF-GIB, but a flat file keeps each profile's
  identity check independent, and changing `gib` can't move `brill`.
  Open question 3.
- **`[card]`** is explained in section 3.6.

### 3.4 Reading a value in a rule

```
module rebids "Opener's rebid"
  ...
  param  js_minor      = tuning.rebids.after_1nt.jump_shift_minor_min
  param  js_minor_rank = tuning.rebids.after_1nt.jump_shift_minor_priority
```

- **No grammar change.** `param` already takes a dotted path.
- **The `tuning.` prefix is reserved.** No settings section may be
  called `tuning`, and the pack's check refuses one.
- **A `tuning.` param takes no `default`.** The default is in
  `common.toml`, once. A `default` on one is a load error.
- **Checks.** `check_card_refs` sends `tuning.*` paths to the tuning
  registry:
  - the key must exist;
  - a graduated key is refused with "now `<setting>`";
  - `x is opt` must name an enum option.
- **Inside a define.** A define that reads a tuning param reads its own
  module's, as with card params.
- **In explanations.** `"{js_minor}+"` prints the value
  (`Range::point` displays as `19`).

A second form was considered: writing `tuning.rebids.x` inline in a
condition. It reads well but needs a new path namespace in `eval` and in
`hand_only`, `fold_public` and `check_terms`. It also scatters the
dependencies through the rules, where today one header lists them. The
`param` form is the smaller change and keeps "what this module reads"
in its header (`rbb bid skills --json` can list it).

**`priority` reads an int param.** The grammar becomes
`priority <int | name>`, where the name is a param, and the engine
resolves it per System. This is one parser branch and one lookup where
the rule is ranked. It is needed for exact conversions (section 3.5).
It is a language change, and it is covered by the same bump.

### 3.5 A converted rule, before and after

`rules/base/rebids.bid`, pack main, opener's rebid after 1♠–1NT. The
style branch differs only in a number, plus a priority:

```
# before
after 1S (P) 1N (P)
  2C  "4+ clubs, up to 18"                 shows C>=4, suit_points<=18
      when  !(we.forcing = round | semi_1nt(S))
  ...
  3C  "Jump shift: 4+ clubs, 19+"          shows C>=4, suit_points>=19   sets forcing=game
  3D  "Jump shift: 4+ diamonds, 19+"       shows D>=4, suit_points>=19   sets forcing=game
  ...
  3C  "Jump shift: 4+ clubs, 18+"    shows C>=4, suit_points>=18   sets forcing=game
      when  style is bba
      priority 1
  3D  "Jump shift: 4+ diamonds, 18+"  shows D>=4, suit_points>=18   sets forcing=game
      when  style is bba
      priority 1
```

```
# after
  param  js_minor      = tuning.rebids.after_1nt.jump_shift_minor_min       # 19; bba 18
  param  js_minor_rank = tuning.rebids.after_1nt.jump_shift_minor_priority  # 0;  bba 1

after 1S (P) 1N (P)
  2C  "4+ clubs, up to 18"                 shows C>=4, suit_points<=18
      when  !(we.forcing = round | semi_1nt(S))
  ...
  3C  "Jump shift: 4+ clubs, {js_minor}+"     shows C>=4, suit_points>=js_minor   sets forcing=game
      priority js_minor_rank
  3D  "Jump shift: 4+ diamonds, {js_minor}+"  shows D>=4, suit_points>=js_minor   sets forcing=game
      priority js_minor_rank
```

**Why this is exact, profile by profile:**

- **Default, gib, brill.** The old file had one 3♣ rule (19+, priority
  0) and the bba rule was off. The new rule is 19+ at priority 0.
  The rules, the meaning text and the knowledge are the same.
- **bba, choosing the call.** The old file had two 3♣ rules, and the
  18+ one at priority 1 won every hand that both fit. The new file has
  one rule, 18+ at priority 1. The same hands bid 3♣, against the same
  rivals.
- **bba, partner's reading.** Partner read 3♣ by the higher-priority
  rule (18+), and still does.
- **The wrinkle.** Under bba, an 18-count fits both 2♣ (up to 18) and
  3♣. Only the priority sends it to 3♣. Without `priority <param>`, the
  collapse would change bba's choice, so it would not be a refactor.
  Tightening 2♣ to `suit_points<=js_minor-1` would be cleaner, but it
  changes what bba's 2♣ shows. That is a bidding change for the bba
  profile, judged by the adoption rule in a later PR, not part of
  Phase A.

The "values" rows in the inventory are of this kind. Others:
- the weak two side-major lengths in `preempts.bid` (`H<=3` against
  `H<=4` for gib and Brill);
- the 5m preempt lengths (8 against Brill's 9);
- `vs-takeout-double` Jordan with three trumps for Brill.

**A switch that replaces a block:**

```
# before (preempts.bid)
      when two_d is bidding_conventions/weak_2s, weak_2d_open, style is standard, !vul
# after
  param  textbook_w2 = tuning.preempts.weak_two.textbook     # false; standard: true
      when two_d is bidding_conventions/weak_2s, weak_2d_open, textbook_w2, !vul
```

The branch stays, but it names what it does. The `standard` profile
sets the switch. Later, the adoption rule can retire a switch whose two
sides measure the same.

### 3.6 How a card selects its profile, and the `[card]` table

**Which profile a side plays**, first match wins:

1. **Explicit**, per side or both:
   - the CLI's `--tuning P`, `--ns-tuning P`, `--ew-tuning P`;
   - WASM's `cards.tuning`;
   - a `.test` `card` line's `tuning=P` word;
   - a grid spec's `our = ["tuning=bba"]`.
2. **The card's own choice:** `metadata.tuning` in card JSON
   (`"metadata": {"name": "Brill", "tuning": "brill"}`).
   - `CardMetadata.other` already keeps unknown metadata keys through
     load and save, and the editor round-trips them.
   - So this needs no convention-card change, and it never reaches the
     vocabulary, the `.bbsa` export or the editor's fields.
3. **The old selector (migration only):**
   - `general.style = bba | gib | standard` picks that profile;
   - `general.system = brill` picks `brill`.
   - Until the last `style is` test is gone, the rules still read
     `general.style` too, so before-and-after runs can use the same
     `--set general.style=bba`.
4. **None:** `common.toml` alone.

Naming a profile that does not exist is an error everywhere: CLI,
WASM (diagnostic `cards.ns: tuning: no profile "brl" (bba, ben, brill,
gib, standard)`), the seat service at start-up, and `rbb card check`.

The stock card JSONs get the field:
- `Brill.json` gets `"tuning": "brill"` (and drops `general.system`);
- `21GF-GIB.json` gets `gib`;
- `BEN-GIB-BBO.json` gets `ben`.

The `.bbsa` stock cards stay BBA's, byte for byte.

**`[card]` in a profile.** These are card-field values the robot plays
**where the card is silent**. They are applied beneath the card, before
`System::new`:
- the field's default is overridden by the profile's `[card]`;
- that is overridden by the card's own value;
- that is overridden by `--set`.

`[card]` exists for two reasons:

1. **Graduation becomes one PR** (section 9).
2. **It fixes a standing gap.** `compare` plays PBS's
   `21GF-GIB.bbsa`, which cannot carry `preempts.vul_one_honour`, so
   runs need `--ew-set` today. With `--ew-tuning gib`, the profile
   supplies it.

There is a tension with Rick's decision of 2026-12-05 that "robot
styles become cards" (ROADMAP 5.3). A profile's `[card]` is not a
second card: it only fills fields the card leaves unset, and it may only
name real card fields. Open question 2 asks whether Rick wants it, or
wants robot card values only in the card JSONs.

### 3.7 Precedence

| Tuning key | Card field |
|---|---|
| `common.toml` value | field `default` (vocabulary) |
| profile `[tuning]` | profile `[card]` (where the card is silent) |
| `--set tuning.<key>=v` (`--ns-set` and `--ew-set` per side; WASM `set`) | the card's own value |
| | `--set <path>=v` |

**A card JSON cannot set tuning values itself**, for example in
`metadata.tuning_set`. Its only tuning choice is its profile. That keeps
one place per robot, and a hand-made card stays a card. If a student's
card ever needs a tuning value, the value should graduate.

**`--set` is split before the card sees it:**
- `tuning=P` selects the profile;
- `tuning.<key>=v` is a tuning override, checked against `common.toml`
  (bounds, enum options);
- anything else goes to `card.apply_change`.

One helper in `rbb_engine` does this (`tuning::split_changes`), and the
CLI, `compare`, the `.test` runner, WASM and `grid` all use it. So every
`--set` in the probe tools (`self_ab.py`, `conv_ab.py`, `match.py`,
grid specs) works unchanged.

### 3.8 Values the engine reads itself

Some constants are engine code, not rules:
- `Valuation::nt_length` (0 under bba);
- the strength bands' 25 and 33 for game and slam (`eval::band`);
- the descriptiveness sample.

These are declared in `common.toml` under `[valuation]` (and later
`[bands]`). The engine resolves them per side from the same tuning set,
by fixed names that it lists in a const
(`rbb_engine::ENGINE_TUNING`).

Load checks that every such name is in `common.toml`. If one is
missing, the engine's built-in default applies and `bid check` warns.
That way an old snapshot still loads. `Valuation::for_card` stops
reading `general.style`.

In the first engine PR, only `nt_length` moves, because it is the one
that reads `general.style` today. The bands are Phase C's (they are
judgment).

### 3.9 Load-time validation

The tuning set is loaded with the rules, and a failure refuses the load
(CONTRACT "Failures refuse to load"). It refuses:

- **`common.toml`:**
  - a key without `value`, or with neither `value` nor `graduated`;
  - an unknown attribute;
  - a value outside `min..max` or not in `options`;
  - duplicate keys;
  - a section called `profile` or `card`.
- **A profile:**
  - a key not in `common.toml`;
  - a graduated key (the hint names the setting);
  - a value of the wrong type or out of bounds;
  - a `[card]` path that is not a card field;
  - a `[card]` value the field refuses;
  - an unknown table.
- **Rules:**
  - a `tuning.*` param with a `default`;
  - a key that is not in `common.toml`;
  - an `is` option the enum does not have;
  - `priority <name>` where the name is not an int param.
- **Warnings** (`rbb bid check`; proposed: the pack CI fails on them):
  - a `common.toml` key no rule and no engine name reads;
  - a profile key equal to the common value, which is dead weight.

The checks live in `bidspec::tuning`, which parses and checks, so the
convention layer stays engine-independent (CLAUDE.md, hard rules). The
engine-name check is in `rbb_engine`.

## 4. The snapshot (`pack.json`, `manifest.json`)

- **The build.** `build_snapshot.py` adds `"tuning"` to `SOURCES`, so
  tuning files count in the rules number: they change bids. It adds a
  structured key:

  ```json
  "tuning": {
    "common": { "rebids": { "after_1nt.jump_shift_minor_min": { "value": 19, ... } } },
    "profiles": { "bba": { "profile": {...}, "tuning": {...}, "card": {...} }, ... }
  }
  ```

  The TOML files also stay in `files`, as `settings/` do.
  `sync_pack.py` already keeps `.toml` files and needs no change.
- **Older snapshots.** `compile_snapshot` reads the key when present
  (as with `alerts`), and an older snapshot has an empty tuning set.
  Any rule that reads `tuning.*` would then fail to load, but such
  rules come only with language 3, which an older snapshot does not
  declare.
- **The manifest.** No new fields. The `tuning/` hashes come with
  `SOURCES`. The three numbers are unchanged apart from
  `rule_language_version` (section 6).
- **Runtime rule sets.** `compile_rules` (WASM and plain directories)
  takes an optional tuning text, and `load_rules` on a plain directory
  reads `tuning/` if present. A rules directory without it has an empty
  set, and its rules cannot read `tuning.*`.

## 5. What changes in each tool

| Where | Change |
|---|---|
| `rbb_engine` | `RuleSet.tuning: Arc<TuningSet>`. `TuningChoice { profile, overrides }` per side. `Engine::new` keeps its signature and reads the profile from the cards (3.6). `Engine::new_tuned(ns, ew, rules, [TuningChoice; 2])` for explicit choices. `System::new` gets the resolved values. Announced-name variants carry the side's choice. `Valuation` comes from tuning. `LANGUAGE_VERSION = 3`. |
| `bidspec` | `tuning` module (parser, registry, checks). `priority <name>`. `check_card_refs` routes `tuning.*`. |
| CLI | `--tuning`, `--ns-tuning` and `--ew-tuning` on `call`, `compare`, `bid-pbn`, `explain-auction`, `bid rules`, `grid`, `probe` and the workbench. `--set` is split (3.7). `rbb tuning show [--profile P] [--json]`: every key, its value and where it came from (common or profile), and the rules that read it. `rbb tuning diff P Q`. `bid rules` prints a tuning param as `js_minor = 18 (bba)`. `explain-auction` and `call --json` name the profile in their header. The `compare` JSON records each side's profile. |
| `.test` runner | `tuning=P` and `tuning.k=v` words on `card` lines. |
| Workbench | The profile shown beside the card. Changes come through the same `--tuning` arguments. |
| WASM | `cards.tuning: "P"` or `{"ns": "P", "ew": "Q"}`, optional. `set` accepts `tuning.*` and `tuning=`. `info()` gains `tuning_profiles`. Runtime rule sets gain an optional `tuning` (an object of file name to TOML text). `validate` checks it. New optional fields, so `API_VERSION` stays 1, and docs/WASM.md documents them. |
| Seat service | Nothing but the rbb pin bump: `Bidder::load_card` prefers the card JSON, and `Brill.json` carries `metadata.tuning`, so `Engine::new` picks `brill`. Its version output can add the profile. |
| `rbb card` | `card check` validates `metadata.tuning`. `card coverage` and `card schema` do not list tuning (it is not card). `bid skills --json` lists a module's tuning reads apart from its card fields (`tuning_read`), so the status page can count them. |
| Probe tools | Free through `--set` and `--tuning`. `match.py` robot specs `rusty:card=21GF-GIB` follow the card JSON's profile. `status_data.py` adds the tuning count. `pack_complexity.py` counts `param = tuning.*` as named, not literal. |

## 6. Contract and versions

**Yes, this needs a language version bump: rule language 3.**

- No existing file loads differently, so on that test alone language 2
  would stay.
- But a file that uses `param x = tuning.y` or `priority <name>` would
  fail on a language-2 engine with "no field tuning.y" or "expected a
  whole number". The version exists to give that refusal clearly: "a
  newer engine is needed".
- The engine reads 1 to 3 (`OLDEST_LANGUAGE_VERSION` stays 1).

**The pack** sets `rule_language_version = 3` in the **first PR that
converts a rule**. Before that it stays 2, so the engine PR, the empty
`tuning/` files and the pack check can all land first without
stranding an engine.

The release order is:
1. rbb release with the reader;
2. the pack CI engine pin moves to it;
3. the pack bumps.

`pack_format_version` stays 1. `tuning/` is a new optional directory
and a new optional snapshot key, which a reader ignores, and the rule
language number is what guards against misreading. `card_schema_version`
does not change.

**docs/CONTRACT.md (rbb)** changes in these places:
- "The language, and its version": language 3 is language 2 plus
  `tuning.*` params and `priority <name>`.
- "Loading": the tuning set and its checks.
- "Card fields the engine reads by name": the engine's tuning names.
- A new short section, "Tuning", covering precedence, profiles, and
  that tuning keys carry no stability promise.

docs/LANGUAGE.md gains the `param` and `priority` forms. docs/WASM.md
covers its fields.

**The pack's CONTRACT** changes in these places:
- section 2 (layout) gains `tuning/`;
- section 9 (what the rule language reads) gains the reserved `tuning.`
  prefix;
- section 10 (snapshot) gains the `tuning` key;
- a sentence goes in section 12: tuning keys are **outside** the
  additive-only promise and may be renamed, removed or re-valued
  freely, because nothing outside Rusty may read them.

The Brill shared-standard files (`brill-data` name map) never mention
tuning.

## 7. Migration order

Each step is identity-checked as section 8 describes.

1. **Engine PR (rbb).**
   - `bidspec::tuning`, `RuleSet.tuning`, the resolution, `--tuning`,
     the `--set` split, `.test` words, WASM fields, `priority <name>`,
     `rbb tuning show`.
   - `Valuation` reads `valuation.nt_length_points`. Its default is the
     current 4, and the `general.style` fallback picks `bba` and so 0.
   - Language 3 readable.
   - Unit tests on a plain rules directory with its own `tuning/`.
   - Identity: no pack change, so everything is identical
     automatically. That is the check that the plumbing changes nothing.
2. **Pack PR "tuning skeleton."**
   - `tuning/README.md`.
   - `common.toml` holding only `[valuation]`.
   - The five profiles: `bba.toml` holds `nt_length_points = 0` and the
     rest are empty.
   - `build_snapshot.py` and the CI check.
   - The CONTRACT text.
   - Still language 2: no rule reads tuning yet.
3. **rbb PR "cards pick profiles."**
   - `metadata.tuning` in `Brill.json`, `21GF-GIB.json` and
     `BEN-GIB-BBO.json`.
   - With the legacy selector still on, the result is identical:
     `general.system = brill` picked `brill` anyway, and `gib` and
     `ben` are empty.
4. **Conversion PRs by inventory group, in the pack**, ordered by how
   many style tests each retires per site: preempts, rebids, responses,
   notrump, openings, competitive, doubles, majors, slam.
   - Each converts that group's agreement literals that are values
     (most of the inventory's "new" fields for the group).
   - Each moves the group's robot values into profiles and collapses
     the group's values, inline and extra-test branches.
   - The first of them bumps the pack to language 3.
   - One group per PR, as Phase A planned.
5. **Switch PRs.** The block, rewritten and only-here branches get named
   switches (`tuning.<section>.<what>`, set per profile).
   - This retires the robot names from the rules.
   - The valuation branches (91) are left for Phase C. They keep
     `style is bba` until a primitive replaces them.
6. **Retire the selectors.**
   - Once no rule reads `general.style` or `general.system`, and no
     card JSON sets them, the pack removes the `bba` and `gib` options
     and the field itself.
   - That is a settings removal, so it needs a migration (3.1-to-3.2:
     `general.style = X` becomes `metadata.tuning = X`).
   - `general.system` goes back to being free text with no rule
     reading it.
   - The legacy step in 3.6 is dropped from the engine.
   - The probe specs' `our = ["general.style=bba"]` become
     `["tuning=bba"]` by script.

Steps 1 to 3 are infrastructure, about a week of engine time. Steps 4
and 5 are Phase A itself and run unattended under WORKFLOW 9.2. Step 6
is small but needs Rick's nod, because it removes a card setting.

## 8. Identity verification per PR group

A conversion PR is a refactor: every check is identical (ROADMAP 5.5
item 4; WORKFLOW 4 and 5). The difference from the plan as written is
that "every card" becomes **every profile**:

**The profile matrix.** Run with `none`, `bba`, `gib`, `brill`, `ben`
and `standard`.
- Before, the run uses the legacy selector on the old rules
  (`--rules-at <base> --set general.style=bba`).
- After, it uses the same arguments on the new rules. The legacy
  selector also picks the profile, so one command line serves both
  sides.
- After step 6, both sides use `--tuning P`. The base must then be at
  or after step 1, which it is.

**The checks**, per profile, one binary, `--rules-at` for before:

1. `bid test`, all cases. The pack's CI runs it, and runs it for the
   profiles named on `card` lines.
2. Scenario compare, all 342 scenarios, both seats playing the profile:
   `compare --rules-at <base> --json a.json` against `compare --json
   b.json`.
   - **Exact:** every board's auction, and every call's announced
     meaning and alert.
   - Rule references (file:line) may differ, since lines move.
   - A small script (`probes/tools/identity.py a.json b.json`) prints
     the first differing board and call, or "identical".
3. The 100,000 random deals. Profiles none and gib only: the random
   deals are 21GF-DEFAULT against 21GF-GIB, and the other profiles are
   covered by 2.
4. The BEN check (3 minutes with the answer cache), profile `ben`.
5. **A static check, seconds and first.** `rbb tuning show --json` for
   each profile, before against after:
   - every value the PR claims to move must equal the literal it
     replaced, in the profile where that literal applied;
   - `rbb bid rules --json` over the inventory's auctions for the
     converted call must list the same calls, meanings and resolved
     bounds per profile.
   - This catches most mistakes before the CPU-heavy runs.

**Cost.** Six profiles of the scenario compare at about 45 s each, one
100k pair, and the BEN check: about 15 minutes of gated CPU a PR. Any
difference is a bug in the refactor, not a judgment.

## 9. How a value graduates to a shared card field

A value graduates when people should be able to choose it: it prints on
a card, and a student's partnership could disagree about it.

1. **One pack PR:**
   - add the setting to `settings/<section>.toml`, with today's common
     value as its `default`, plus a label and a desc;
   - the rule's `param` path changes from `tuning.x` to the setting,
     with no `default` (the field has one);
   - in `common.toml` the key becomes
     `"x" = { graduated = "rebids.jump_shift_min" }`, a tombstone, so a
     stale `--set tuning.x` or profile entry gets "now
     `rebids.jump_shift_min`";
   - each profile's override moves from `[tuning]` to `[card]`;
   - the identity check of section 8 applies.
2. **Under the settings promise from then on.** The name and default
   are additive-only. It appears in `rbb card schema` and the snapshot's
   `settings`, so the editor and Thorvald see it.
3. **Optionally, later:** a `.bbsa` key in convention-card's map, if BBA
   has one, and the value in the robot card JSONs. Then the profile's
   `[card]` line can go.

Without `[card]` (open question 2), step 1 needs a second, rbb PR that
puts the robot values into the card JSONs. Runs on PBS `.bbsa` cards
then need `--set` for robots again.

## 10. Estimate

Agent-days of focused work, before review:

| Piece | Days |
|---|---|
| `bidspec::tuning`: format, parser, registry, checks, `priority <name>` | 1.5 |
| `rbb_engine`: RuleSet member, loading on all three paths, per-side resolution, `TuningChoice`, variants, `Valuation`, language 3, tests | 2.5 |
| CLI: flags on seven commands, the `--set` split, `rbb tuning show/diff`, `bid rules` display, JSON fields | 1.5 |
| `.test` runner and workbench | 0.5 |
| WASM: fields, `info`, runtime tuning text, docs/WASM.md, `web/scripts/test.mjs` | 1 |
| Pack: skeleton, `build_snapshot.py`, CI check, CONTRACT; rbb CONTRACT and LANGUAGE | 1 |
| Card JSON profiles, `identity.py`, `pack_complexity.py` and status counts | 0.5 |
| **Total** | **8.5**, about two calendar weeks under the CPU gate with review |

The conversions are Phase A's own work and are estimated there. The
infrastructure makes them cheaper than the card-field plan: no
convention-card or vocabulary PRs, no additive-only reviews, and no
`.bbsa` export questions. The inventory already names the keys.

**Follow-up doc edits once Rick agrees:**
- ROADMAP 5.5, steps 2 and 3: "card fields" becomes "tuning values",
  and "robot cards" becomes "profiles plus card JSON".
- WORKFLOW 1: the card layer splits into card and tuning.
- WORKFLOW 4: the "New card value" row becomes "New tuning value",
  plus a graduation row.
- CLAUDE.md: `--tuning`, and the `general.style=bba` examples.
- cards/README.md: `metadata.tuning`.

## 11. Open questions for Rick

1. **Robot files in the pack** (recommended, 3.1) or in rbb? The pack
   keeps a conversion atomic and `--rules-at` consistent. rbb would
   keep the pack free of robot names.
2. **A profile's `[card]` table** (3.6). Should a profile be able to
   fill card fields the card leaves unset? That gives one-PR graduation,
   and PBS `.bbsa` runs get robot settings with `--ew-tuning gib`
   instead of `--ew-set` lists. Or should robot card values live only
   in card JSONs, as decided on 2026-12-05?
3. **`extends`.** Should `brill.toml` be able to extend `gib.toml`?
   Smaller files, but a gib change would move Brill. Recommended: no,
   flat files.
4. **A `standard` profile.** Should the textbook style (`style is
   standard`, 36 tests) be a sixth profile, or a set of switches on
   the textbook cards (SAYC, Natural) through `metadata.tuning`?
   Recommended: a profile, which those cards name.
5. **Judgment values in tuning.** Should judgment thresholds (1,425
   sites: accept or decline, compete, game and slam on combined values)
   also become tuning keys now, so robots can differ on them? Or should
   they stay literal until Phase C's primitives and simulation replace
   them? Recommended: agreement values now, and judgment values only
   where a robot branch already differs (the 91 valuation branches stay
   `style is` until Phase C).
6. **`priority <param>`.** Should rules be able to rank by a tuning
   value, as the exact conversion in 3.5 needs? Or are such branches
   accepted as bidding changes for the bba profile, judged by the
   adoption rule?
7. **Retiring `general.style`** (step 6). Should the hidden setting be
   removed, with a card migration (3.1 to 3.2), once nothing reads it?
   `general.system` would then be free text again.
