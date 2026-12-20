# The web site (issue #2)

`web/` is the engine's showcase page, modelled on dealer3's: pick a
Practice-Bidding-Scenarios (PBS) scenario, a random deal, a dealer3 script
or a deal of your own, choose the two convention cards, and watch the engine
bid seat by seat, every call explained. It is a bridge-craftwork tool, mounted
at **`bridge-craftwork.com/rusty-bidding-bot/`**, and follows the site's
LLM-friendly tool contract (bridge-craftwork-site issue #3).

**Tool path: `rusty-bidding-bot`.** Every tool on the site is mounted at its
repository's name (`pbn-to-pdf`, `dealer3`, `pdf-handouts`,
`bridge-solver`), with a Cloudflare Pages project of the same name, so the
router's table stays mechanical: `'/rusty-bidding-bot':
'https://rusty-bidding-bot.pages.dev'`. The JavaScript namespace follows the
contract's camelCase rule: `window.rustyBiddingBot`.

## Build and run

```sh
web/build.sh                 # web/dist: page, engine, dealer3, reference.txt
python3 -m http.server -d web/dist 8000   # http://localhost:8000/
node web/scripts/test.mjs web/dist        # the tool contract, in Node
PBS_DIR=../Practice-Bidding-Scenarios node web/scripts/test.mjs web/dist  # + scenarios, offline
```

`build.sh` runs `crates/wasm/build.sh` into `dist/pkg`, builds dealer3's
single-threaded WASM into `dist/dealer3` (from `DEALER3_DIR`, else a clone
of bridge-craftwork/Dealer3 at the pinned `DEALER3_REF` in `web/.cache`;
`--no-dealer3` skips it and the script input then says so), copies the
static files, and writes `dist/reference.txt`. No bundler and no npm
dependencies: plain ES modules with relative URLs, so the same build works
at `/` (pages.dev) and under `/rusty-bidding-bot/`. `wrangler.jsonc` points
Pages at `web/dist`; `npx wrangler pages dev` serves it locally with the real
`_headers` and 404 behaviour.

## Files

| File | |
|---|---|
| `index.html`, `app.js`, `table.css` | the page; `app.js` only draws and dispatches. `app.css` is shared with the explorer and the rule checker |
| `lib/scene.js` | the output as a bridge-gallery scene: the toolbar, the table and the panel's blocks, and which layout fits the window (no DOM, no WASM) |
| `vendor/bridge-gallery/` | the shared bridge-craftwork components (plain-JS renderer, core, CSS), copied from a pinned commit by `scripts/vendor-bridge-gallery.sh`; changes are made in bridge-gallery, never here |
| `lib/tool.js` | the tool: `Session` (deal, cards, calls, engine), and `INPUT` / `PARAMS`, the vocabulary the page's controls and `reference.txt` are built from |
| `lib/deal.js` | deals, rotation, boards, PBN reading (no DOM, no WASM) |
| `lib/pbs.js` | PBS manifest, corpus (`bba/<name>.pbn`, with BBA's auctions), scripts, cards: read from raw.githubusercontent.com (CORS `*`), as dealer3 and Bridge-Classroom do |
| `lib/fragment.js` | deep links |
| `lib/reference.js` | `reference.txt` |
| `styles.css` | the bridge-craftwork design tokens, copied from Bridge-Classroom (not fetched) |
| `cards/21_intermediate_card.json` | Bridge-Classroom's 2/1 Intermediate card (seed data), offered as `BC-21-Intermediate` |
| `status.html`, `status/` | the status page (below): `status.js` draws, `legend.js` the status vocabulary, `status.css`, and `status.json`, its data (committed) |
| `brill.html`, `brill/` | the Brill dashboard (below): `brill.js` draws, `brill.css`, and `brill-dd.json`, its data (committed) |
| `vendor/convention-card/` | the card importer bundle (PDF cards), vendored by `scripts/vendor-convention-card.sh` |
| `explorer.html`, `explorer/`, `lib/explorer.js`, `lib/board.js`, `lib/board-download.js` | the auction explorer (below): `explorer.js` draws, `explorer.css`; `lib/explorer.js` is its DOM-free logic; `lib/board.js` builds the saved board and `lib/board-download.js` downloads it (below), for this page and the "Bid a deal" page |
| `lib/report.js`, `lib/report-dialog.js`, `vendor/modern-screenshot/` | "Report a problem" (below): payload and sender; the `<dialog>`; the pinned screenshot library |
| `lib/live-rules.js` | the rules in use (below, "Live rules"): fetch, check, fall back |
| `build-info.js` (built) | `export default {pack_source_commit, rules_number}`, written by build.sh from `pack/pack.json`; read by the saved board |
| `validate.html`, `validate/` | the rule checker (below): `validate.js`, `validate.css` |
| `rules/` (built) | `pack.json`: the convention pack's snapshot the engine is built with (the rule files as text, and the names they are checked against), copied from `pack/pack.json` by build.sh |
| `_headers`, `404.html` | Pages headers; the real 404 |
| `scripts/` | `emit-reference.mjs`, `check-reference.mjs` (drift), `test.mjs` |

## Live rules

The pages (Bid a deal, the explorer, the rule checker) bid and check with the
newest PUBLISHED rules, as Bridge-Classroom does, so a rule change reaches
the site without a new build. `lib/live-rules.js` fetches `manifest.json`
then `pack.json?n=<rules number>` from
`https://bridge-craftwork.github.io/bridge-common-conventions/` once per
page load (shared by everything on the page), checks `pack_sha256` (one fresh
retry), and hands the pack text to the WASM `createEngine` (`pack`; later
calls use the engine handle, so the pack is parsed once per card change, not
per call). It waits at most about 5 s. The built-in rules (those compiled into
the engine, `rules/pack.json`) are used instead, and the page works as
before, when: the fetch fails or times out, the hash does not match, the
manifest's `rule_language_version` is newer than `info().language`, or
`createEngine` refuses the pack (it is then retried once with the built-in
rules). The page says which in its footer: `Rules 51, live (the newest
published rules)` or `Rules 51, built-in (the published rules could not be
reached)`. A fallback is a diagnostic of severity `info` (a failed check or a
refused pack: `warning`), never `error`.

`Session.info` carries `rules_number`, `rules_source` and `rules_text`, and
every output has `rules` (`{source, number, commit, rules_id, reason, text}`),
added compatibly. The saved board and the bug report name the rules used
(`rbb.rules_*` below, `env.rules` and `env.commit` of the report). To replay
a saved board that used published rules, use an `rbb` whose rules are those
(`--rules` a checkout of the pack at `rbb.pack_source_commit`).

`reference.txt` stays generated from the built-in rules at build time, so
it may lag the live rules.

Cost (node, this machine): fetching manifest and pack (5 MB) and checking
the hash ~0.8 s cold, ~65 ms warm; the first `createEngine` with the pack
~0.4 s against ~0.13 s built-in; the same pack again ~25 ms. The page makes
the engine once per card change (`Session.prepareEngine` keeps it while the
cards are the same).

## The contract (bridge-craftwork-site #3)

| Item | Here |
|---|---|
| `/<tool>/reference.txt`, text/plain, no JS | written at build time by `lib/reference.js` from `INPUT`/`PARAMS` (the page's controls come from the same tables), the shipped engine's `info()` and its `reference()` (the conventions, module by module); `_headers` sets `text/plain; charset=utf-8` |
| CI drift check | `.github/workflows/ci.yml`, job *Web site*: `check-reference.mjs` fails if the conventions section differs from native `rbb bid reference` (the rules compiled into the WASM are the tree's), if the file is not what the shipped engine writes, if it misses an input field, parameter, API method, card or module, or if the page has a `data-param` control that is not a `PARAMS` field |
| `window.rustyBiddingBot = {run, validate, getInput, setInput, getOutput}` (and `boardSnapshot()`, added compatibly: the saved board, below) | `app.js`, over `Session`; shapes in `reference.txt` |
| structured diagnostics | `{severity, message, line?, col?, hint?}`, the WASM API's own, plus the page's (params, script); listed under the table and returned by `validate` and in every output |
| fragment deep links | `#scenario=Stayman&board=12&stop=3&rotate=1&view=S&xray=1...`; the page rewrites its fragment as you go (`replaceState`), `hashchange` reloads; never a query string |
| real 404s | `404.html` at the root: Pages answers unknown paths with it and status 404 (checked with `wrangler pages dev`) |
| relative asset URLs | all of them; tested served under `/rusty-bidding-bot/` |
| `_headers` | nosniff, no-referrer, revalidation for the unhashed assets; no COOP/COEP (nothing threaded) |
| own Pages project | `wrangler.jsonc` (`name: rusty-bidding-bot`, output `web/dist`) |

## The table (bridge-gallery)

The "Bid a deal" page draws its toolbar, table and panel with the shared
components of bridge-gallery, in that library's layouts: wide, standard and
tall, whichever is drawn larger in the window. `lib/scene.js` turns
`getOutput()` into a scene, and `app.js` passes the plan to `renderPlan` and
the clicks to the session. The table's geometry is the shared `buildPlan`'s;
the panel's blocks are chosen here, because this page shows the auction grid
while the auction is going on. Under the grid is this page's own table of
meanings: every bid, and the passes with a special meaning (alerted, or a
penalty, trap or waiting pass), in type as large as fits, so a screenshot of a finished auction has them all. At
the end the shared double dummy and par take the middle of the table. The gallery has no phone
design yet, so under 700 px the toolbar, the table and the panel stack, each
at its own scale.

The toolbar has ‹ and *Next deal* (the next board, seed or random deal) and
opens three dialogs: *Deal source…* (scenarios, filtered boards or fresh
deals; random; a dealer script; your deal), the convention cards (the
button at the top right, a line for each side: choose, upload, coverage,
downloads) and *Table settings* (show, rotate,
scoring, meanings, double dummy). Under the table: messages, the x-ray or the
call's detail, the meanings, and BBA's auction at the end.

## Features

- **Deals**: PBS scenario boards from the corpus (500 each, with BBA's
  auction shown for comparison at the end), fresh boards from a scenario's
  own dealer script, any dealer3 script (with `# convention-card-ns:` lines
  choosing cards), random deals (seeded, so linkable), or a PBN deal with
  calls already made.
- **Bidding**: *Bid next* (the engine's call for the seat to bid, with why,
  the rule and its file and line, and the candidates it weighed), *Bid to
  end*, *Undo*, *Restart*, and a bidding box for a call of your own, from
  which the engine carries on.
- **X-ray** (button in the toolbar, key `x`, parameter `xray`, deep
  link `xray=1`): the workbench's view of a call, directly under the
  table. For the selected call (the latest when none is selected; at the end,
  the last that is not a pass), or
  for every call with *Every call* (`xray=all`): the caller's hand, every
  rule the engine weighed for it best-ranked first (call, priority,
  descriptiveness, outcome: chosen / outranked / why the hand fails,
  meaning, rule file:line linked to the source), for a call the engine did
  not make what it would have bid and whether any rule offers the call,
  warnings, then what each seat had shown before the call (HCP and suit
  ranges, balance, the constraints behind them) and each side's state
  (trump, forcing none/round/game and who set it, asks). At the end of a
  scenario it adds how the engine reads BBA's auction: each BBA call with
  BBA's note, the engine's reading, rule and what it shows, and the call
  the engine would make there. When *Show* hides a seat, that seat's hand
  and candidates stay hidden until the auction ends. The same data is
  `output.xray` (reference.txt, "output"): `{calls, now, bba}`, built on
  the WASM `bid` / `interpret` responses' `position` and `warnings`
  (docs/WASM.md).
- **Rotate** the deal 0-3 seats (dealer and vulnerability turn; the
  scenario's cards follow their hands). **Show** all hands or one seat's.
- **Alerts** (`!`) and announcements (`A`) marked; optionally every call's
  meaning; calls no rule explains flagged (`?`): a gap in the engine's system.
- **End of auction**: all hands, the double-dummy table, par and the
  contract's double-dummy result (the WASM `ddTable`, bridge-solver), and
  for a scenario BBA's auction and contract.
- **Cards**: the PBS cards built in (the scenario's by default), the
  Bridge-Classroom 2/1 card, or an uploaded `.bbsa` / Bridge-Classroom JSON
  (bare `card_data` or the editor's export, named by its `name`);
  any of them downloads as Bridge-Classroom JSON (the editor's export
  format) or `.bbsa` (the WASM `exportCard`: the mapping between the two).
  A JSON card that is not the editor's own shape (Bridgodex's `{settings}`
  export, BBO, BridgeWinners) is read by the vendored convention-card importer
  first (`jsonCardSpec` in `lib/explorer.js`); handed to the engine raw it maps
  no field.
- **Flags** on a meaning: NAT is not shown (it stays in the `standard` line);
  forcing shows as chips from the engine's structured `forcing_flags` (F1, FG,
  INV, S/O; nothing when the call says nothing), and inside a game force
  (`forcing_before` is `game`) every bid below game also shows the Forcing and
  GF badges (`GF_LABELS` in `lib/explorer.js`).
- **Missing conventions**: for each card, the settings it switches on that no
  rule reads (WASM `coverage`, the same buckets as `rbb card coverage`), and
  the settings with no card field (`.bbsa` keys, card JSON paths).

### How sure the engine was (`lib/closeness.js`)

Where the engine chose a call by judging the contract (`we.place`,
`we.worth_ask`), its answer carries `closeness` (docs/CONTRACT.md); the Bid a
deal page shows it in the call's detail as **How sure**, in one plain line
(*Clear: 4S makes about 96% of the time, 6S about 24%.*, *Close: 3NT over 4H by
about 0.4 IMPs (they make about 80% and 70%).*), and `getOutput().calls[]` has
it as `closeness`. `lib/closeness.js` is the DOM-free formatter (tested in
Node): under 0.5 IMP "Very close", 0.5-1 "Close", 1-4 "Fairly clear", over 4
"Clear", from the margin table of docs/kk-relay-finish.md section 4; at
matchpoints the margin (a share of boards) is read at ten times, a rough rule.
The words are estimates ("about", and a tooltip says the engine reckons it from
what the hand can know of partner); no term of the engine's own (grey,
entropy, margin) appears on the page. The auction explorer has no hand, so it
has no decision to show; the x-ray view does not carry the line yet.

## Status page

`status.html` (linked from the page's header, the 404 page and
`reference.txt`; Rick, 2026-10-06): where the system stands, as a compact
grid of tiles. Sections: Basic bridge, Judgment, Catch-alls, Conventions:
constructive, Conventions: competitive, Precision. Within the convention
sections tiles are grouped by convention-card's level bands (basic 1–3,
intermediate 4–6, advanced 7–8, expert 9–10) and ordered by level, then
name; a checkbox turns the grouping off (alphabetical). A tile is a
convention with its variants folded in (Reverse and Two-way Drury under
Drury; `[groups]` in `probes/status-items.toml`), its colour and glyph the
convention's status, and one dot per treatment: each card field carrying
the convention's skill, each option of an enum field. Hover gives the
summary and the reason for the colour; a click (or Enter) opens a dialog
with the spec summary, the treatments and their card settings, the
scenarios measured against BBA, the self A/B runs, the modules with rule
and test counts and links to the source and notes, and citations.
Escape closes it. Search and a status filter narrow the grid; state is
in the fragment (`#q=drury&status=gap&tile=bidding_conventions/drury&flat=1`).

Statuses (the page's legend, `status/legend.js`): **not implemented**
(no module, or no rule reads the setting), **implemented, tests only**,
**partial** (curated in `status-items.toml`), **convention good / fair /
poor** (▲ ◆ ▼; Rick, 2026-10-07: a convention BBA plays, bid by BBA and
by us on the same deals with North-South playing it and not; what it
gains us minus what it gains BBA, by errors, over the boards where
either auction changed: good at ≥ −0.1 IMPs per changed board, poor at
≤ −0.5 with both board halves agreeing, fewer than 10 changed boards
unjudged; `probes/tools/conv_ab.py`), **background good / fair / poor**
(✓ ≈ ✗; the tile's scenarios pooled against BBA, par as the yardstick:
good at errors ≥ −0.25 IMPs/board and ≥ 65% of NS calls agreeing, poor
below −1.0 or 55%), **A/B gains / neutral / loses** (`self_ab.py`'s
verdict; "leans" counts with gains and loses). A tile takes, in order:
gap, partial, its convention score, a self A/B of its own convention
(BBA does not play it), its background, tests only. A tile coloured by
its convention score also carries the background on the same deals as a
small square beside the name: a good convention with a poor background
says the judgment around it needs work, a poor convention with a good
background that the convention itself does. A tile with no convention
score (BBA cannot switch it: no .bbsa key; our rules have no fallback
without it; the scenario card does not play it) takes its background as
its colour, "background (not isolated)". The status filter and the
legend pick by either signal: a background status matches the tiles
coloured by it and those carrying it as the square. The details dialog
shows the convention score beside the background, then each `conv_ab`
run (switched off, BBA's keys, changed boards, both gains, halves).

The convention score's thresholds are per changed board, so they are
not the background's: −0.1 lets the convention do a tenth of an IMP
less for us than for BBA on each board it touches before it stops being
good (about the noise of a few hundred boards), and −0.5, half an IMP a
touched board with both halves agreeing, is a loss nobody would accept
from a convention. A treatment chip is measured only on scenarios whose NS card
switches it on. Judgment tiles compare our boards in a par class with
BBA's (good at most BBA's count, fair up to 25% more); catch-alls count
per 1,000 boards (no-rule positions, calls read as a higher rule).

**Regenerating** (not in CI: the measurements take minutes). After a
measurement run, from the repository root:

```sh
./dev-build.sh build --release -p rbb-cli
./cpu-gate.sh target/release/rbb compare --json /tmp/all.json       # every scenario, 500 boards
probes/tools/self_ab.py --batch probes/self-ab.toml                 # .rbb-cache/self-ab
probes/tools/conv_ab.py                                             # .rbb-cache/conv-ab (bba-cli twice per scenario)
probes/tools/status_data.py --compare /tmp/all.json                 # web/status/status.json
probes/tools/brill_fetch.py && probes/tools/brill_deployments.py && probes/tools/brill_dd_data.py  # the Brill dashboard
probes/tools/brill_field.py --dashboard web/brill/brill-field.json                               # its field ranking
probes/tools/brill_times.py --dashboard web/brill/brill-times.json                               # response times
```

and commit `web/status/status.json`. `status_data.py` reads the
convention-card spec at the revision `Cargo.lock` pins (cargo's
checkout, else `git show` in `../convention-card`, else GitHub), the
modules through `rbb bid skills --json`, each corpus card through
`rbb card import-bbsa`, and warns about curated module or scenario names
that match nothing. Without `--compare` the BBA columns are empty and
measured tiles fall back to tests only. `conv_ab.py` (driven by
`probes/conv-ab.toml`: per convention its tile, scenarios and `off`
changes) needs the installed bba-cli; it writes the cards, both BBA
runs and both replays under `.rbb-cache/conv-ab/<name>/` and the scores
in `.rbb-cache/conv-ab/results.json`, which `status_data.py --conv-ab`
reads (the default path). `node web/scripts/test.mjs`
checks that the shipped `status.json` parses and every tile has a known
status.

## Brill dashboard

`brill.html` (Rick, 2026-11-27): Rusty's scores in the Brill daily events
over time, to see whether deployments move them. Per scoring type (IMP
sessions as totals over 8 boards, MP in percent) the double-dummy score
(Rusty's contracts all played double dummy: the bidding's) and the actual
score, a rolling mean, the mean per deployment period as dashed steps,
and deployments as vertical lines (solid: the bidding engine; dotted: BEN,
which plays the cards); below each, the cardplay (actual minus double
dummy). A table gives each period's means with counts and the standard
error. Data: `brill/brill-dd.json`, written by
`probes/tools/brill_dd_data.py` from the daily mails
(`.rbb-cache/brill/<day>/mail.txt`, fetched by `brill_fetch.py`) and the
deployments in `probes/brill-deployments.toml`. Each entry names the
versions it puts in force (`rbb`, `seat`, `card`; `ben`), which
`brill_dd_data.py` carries forward as `in_force`, so the period and
deployment tables and the hover name the Rusty and the BEN in force;
markers of one day sit side by side. The entries up to 2026-11-21 are
hand-kept from tags and notes; from the deploy of rusty-seat-service's
`/deployments` on, `probes/tools/brill_deployments.py` appends them from
the service's own history (`ssh bridge-droplet`, the dashboard key read
on the droplet; `--from-json`, `--dry-run`), confidence "recorded",
`host = "droplet"`. From 2026-12-08 Thorvald's own hosts play the
dailies: they pull `:latest-combined` at 06:15 Copenhagen time, so each
rusty-seat-service release tag becomes an entry `host = "brill"`,
confidence "scheduled", dated by the first 06:15 after its image was
published (`published_at`, `effective_at`). From then on the droplet's
entries are the backup's record: `brill_dd_data.py` writes them to
`backup_deployments`, which the page doesn't mark. After
`brill_fetch.py`, run `brill_deployments.py` and `brill_dd_data.py` and
commit the TOML and the JSON. `node web/scripts/test.mjs` checks
that it parses and the pages link to it.

The page's last panel, "The field at double dummy", ranks every entrant of
the dailies by its bidding (each table's contract scored double dummy:
cross-IMPs and MP%, normal and strongest-hand events), with Rusty's paired
difference against each, Rusty against the regular robots by deployment
period, the regulars' all-pairs matrix and how often Brill doubles a
North-South contract that goes down. Data: `brill/brill-field.json`,
written by `probes/tools/brill_field.py --dashboard
web/brill/brill-field.json` from the field PBNs and the DD cache (its
docstring covers the method and what the nightly job needs). The panel
stays hidden when the file is missing.

"Response time" follows it: every entrant's ms a call (bidding) and ms a
card (play) from the field PBNs' `DecisionTime` tags, per-table averages
as Brill measures them, graded for play with a person (instant under
100 ms, quick under 0.5 s, noticeable under 1.5 s, slow; "stalls" when the
99th percentile is over 5 s), and Rusty's own times by day from the
results mails, against Brill's limit per player per board. Data:
`brill/brill-times.json`, written by `probes/tools/brill_times.py
--dashboard web/brill/brill-times.json` (standard library, no DD).

## Auction explorer

`explorer.html` (Rick, 2026-10-29), after GIB's bidding definitions page
(netbridge.dk/gib.html): a card for each side (stock names, a PBS card by
name in the link, or an uploaded `.bbsa` / Bridge-Classroom JSON for
North-South), dealer, vulnerability and scoring; the auction as a grid
whose calls go back to that point; and for the seat to call every legal
call with what it means: one WASM `meaning` per call, the step's
`announcement` with suit names drawn as symbols, alerts and
announcements flagged. "Calls with no meaning" lists the rest; "the
rule's own text" adds `explanation` and its rule where it differs. Each call
also shows its flags (Alert, Announce, Artificial, Forcing / Game forcing:
the last read from the announcement text, since `meaning` has no forcing
field) and its rule (module and file:line); the auction so far is a trail
of breadcrumbs, each call stepping back to it. State (Rick, 2026-12-13) is
in the **query string**, so a link reproduces the view and back/forward
step through the auction (each click pushes a history entry):
`explorer.html?ns=..&ew=..&dealer=..&vul=..&scoring=..&auction=1H-P-2N-P`
(GIB's short calls; defaults and an uploaded card stay out; old `#...`
links still read). This page is the exception to "never a query string"
above. A past call in the auction table shows the same meaning, flags
(and the rule with *Show rule file*) on hover or tap; every `meaning` is
cached per engine, board and auction. *E/W always pass* (`&ewpass=1`) and
*N/S always pass* (`&nspass=1`, exclusive with it) insert the passes after
each call of the other side (and at the start), and *Back one call* and the
breadcrumbs skip them. Uploaded cards are kept in `localStorage` (the last
ten, by name and content hash), picked for either side from "Recent cards"
and named in a link (`ns=upload:<name>`; a viewer without that card gets the
default and a note); the last cards, dealer, vulnerability and scoring are
remembered and the link wins; *Show rule file* (off by default) is a viewer
preference outside the link. Every storage access is guarded, so a blocked
`localStorage` only loses the memory. A **PDF** convention card can be uploaded too: it is read by
convention-card's importer (`importCard` with `from: 'pdf'`: ACBL Classic
and New with or without an embedded card, or Bridgodex), vendored in
`web/vendor/convention-card/` (a pinned esbuild bundle of tag v0.64.0,
pdf-lib included; `MANIFEST.json` names the tag and commit; regenerate with
`CC_DIR=../convention-card web/scripts/vendor-convention-card.sh [TAG]`,
which also rewrites the test fixture `web/scripts/fixtures/`). It is
imported only when a PDF is chosen (about 2 MB raw, 0.68 MB gzipped, served
from this site), the importer's own report (where the card came from, edits,
boxes it could not read) is shown, and so is the WASM `coverage` of the
card: the share of the settings it switches on that Rusty reads, with the
settings not played listed. The card then goes to Recent cards like any
upload.
The *Meaning* setting (new information / whole hand / both, default
both; remembered in `localStorage`, not in the link) chooses what each call
shows, in the next-call list and the past-call tooltips: the call's own text,
the seat's whole hand after the call (S H D C, HCP, Total and the flags, with
edge brackets, as the step's `standard` has them: nothing is worked out in
JS), or both, with the keys and flags this call changed marked. Nothing is
fetched: the cards are the build's stock cards. The logic
(legal calls, link, flags) is `lib/explorer.js`, tested in Node. It is also where a call
that reads oddly shows up first: 3NT over Jacoby 2NT "unbalanced" on
2026-10-29.

### Saved boards ("Save board (JSON)")

Both the auction explorer (its Auction panel) and the "Bid a deal" page (the
Auction panel's buttons) have a **Save board (JSON)** button that downloads
everything on screen as one file, `rusty-board-<scenario>-<board>.json`
(Blob download; nothing is sent anywhere), so a person can hand over a file
instead of a screenshot. The scenario is made safe for a filename (letters,
digits, `.`, `_`, `-`); with none it is `custom`, and with no board number the
`-<board>` part is left out (`rusty-board-custom.json`). Uploaded cards are in
the file, so it is private to whoever you send it to.

`window.rustyBiddingBot.boardSnapshot()` (async, a new method; the rest of that
contract is unchanged, and `reference.txt` lists it) returns the "Bid a deal"
page's object; `window.rustyBiddingBotExplorer.boardSnapshot()` the explorer's.
`lib/board.js` builds them (`buildSessionSnapshot(rbb, session, {build, url,
now})` from a `Session`; `buildBoardSnapshot(rbb, {engine, state, uploads,
board, build, url, now, set, bba})` for the explorer) and knows nothing of the
DOM or the network: a plain JSON object (no functions, DOM nodes or engine
references; tests check that `JSON.parse(JSON.stringify(s))` equals `s`). The
download is separate code (`lib/board-download.js`). The same object is the
`fixture.json` of the bug report ("Report a problem", below).

Format `"format": "rusty-board/1"`, every field:

| Field | Meaning |
|---|---|
| `format` | `"rusty-board/1"` |
| `saved_at`, `page_url` | ISO 8601 timestamp; the page's URL (it carries cards, board and auction) |
| `rbb.version`, `rbb.api`, `rbb.rules_id` | WASM `info()`: the engine's version, API number, rule-set id |
| `rbb.rules_number`, `rbb.pack_source_commit` | the rules actually used: the published pack's number and source commit when `rules_source` is `published`; otherwise the build's (`build-info.js`; null when served from source rather than a build) |
| `rbb.rules_source`, `rbb.rules_reason` | `"published"` (fetched live) or `"built-in"`; with the built-in rules, the plain reason (null when the page was not looking for published ones). Added to `rusty-board/1` compatibly; `rbb.rules_id` is `<number>-<hash>` of the rules used |
| `board.deal` | the deal as a PBN string (as on screen, after any rotation), or null |
| `board.scenario`, `board.board` | the scenario and board number, or null |
| `board.dealer`, `board.vul`, `board.scoring` | `N/E/S/W`; `None/NS/EW/All`; `MP/IMP` |
| `board.rotate` | seats the deal was turned (Bid a deal's *Rotate*; 0 on the explorer); deal, dealer, vul, cards and BBA's auction are already the turned ones |
| `input` | the `getInput()` that reproduces the board on the Bid-a-deal page (scenario and board, or seed, or deal; calls given), null on the explorer |
| `cards.ns`, `cards.ew` | `{name, kind: "stock"\|"uploaded" (text the page holds: an upload, a PBS card it fetched), upload, card_json}`: the card's name; `upload` is the uploaded spec (`{bbsa, name}` or `{json, name}`) or null for a stock card; `card_json` is the card as Bridge-Classroom JSON (WASM `exportCard`), for stock and uploaded alike |
| `set` | `path=value` overrides as `rbb --set` takes them (the Session's `set` param; `[]` on the explorer, which has none) |
| `auction.text`, `.complete`, `.next`, `.contract`, `.declarer` | the calls as `rbb -a` takes them; `interpret`'s `complete`, `next`, `contract`, `declarer` |
| `auction.calls[]` | per call: `index`, `seat`, `call`, `by`: on Bid a deal `"engine"`, `"user"` (a call you typed) or `"forced"` (given in the input's auction); on the explorer `"user"` (clicked) or `"auto-pass"` (inserted by *E/W* or *N/S always pass*; the engine never bids there), `known` (false: no rule gives the call a meaning), `rule` (`{module, file, line, text}` or null), `meaning` (the announcement, else the explanation), `explanation`, `alert` (`{kind, text?, delayed?}` or null), `artificial`, `forcing` (`round`, `game` or null), `forcing_flags`, `slam_try` |
| `dd` | `{tricks, par, result}` (WASM `ddTable`) as the page shows it: on Bid a deal once the auction is over and *dd* is on, else null |
| `bba_auction` | Bid a deal, for a scenario board: `{auction: [{seat, call, note}], contract, declarer}`, BBA's corpus auction; else null |
| `review` | `{source: "interpret", steps, position}`: the engine's reading of the auction, each call's step with what the seat has shown, and the position (WASM `interpret`; the counterpart of `rbb explain-auction --json`, not the identical rows) |

The explorer has no deal, scenario or BBA auction (the "Bid a deal" page has
the scenarios), so there `board.deal`, `board.scenario`, `board.board`, `dd`
and `bba_auction` are null; the builder takes them when a page has them.

**Reading a file with rbb:** `probes/tools/board_json.py FILE.json` prints the
matching `rbb explain-auction -a ... -d ... -v ... -s ... -c NS [--ew-card EW]
[--set ...] [--deal ...]`; `--run` runs it (`--rbb PATH`, `--json`). A stock
card goes by name; an uploaded card is written to a temp directory (its `.bbsa`
text, or its card JSON) and named by path, removed again after `--run`.
### Report a problem

Both pages carry Bridge-Classroom's **beetle**: a floating 🐞 button, lower right
(`lib/report-dialog.js`, a plain-JS port of Classroom's `BeetleButton.vue` and
`ReportDialog.vue`; Classroom's long-press field kit is not ported). A press
captures a screenshot (the vendored `modern-screenshot` 4.7.0 in
`vendor/modern-screenshot/`, MIT, loaded only then) and opens a draggable dialog
that leaves the page usable behind it: 🐞 Bug | 💡 Feature, **File issue** |
**Local report**, the screenshot, the note (4,000 characters), *Report
anonymously* (default on; otherwise a name and an optional email), *Also file a
public issue* (default on), a "What gets sent" list, the env line, Cancel |
Submit. Success shows a toast with the issue number. Payload and sender are
the DOM-free `lib/report.js`; remembered choices (anonymous, name, public, sink)
are in `localStorage`.

**File issue** POSTs to Classroom as below. The private issue and bundle (the
note, the board, the cards, the screenshot, and the name and email if given) go
to `bridge-classroom-bug-artifacts`. With *Also file a public issue* ticked, the
server also files a public issue in `bridge-craftwork/rusty-bidding-bot` with
the note, the auction, the deal and the cards: never the name, the email, the
screenshot or a link to the private issue (Classroom's server decides by
`env.app`; see Bridge-Classroom's `BUG_PUBLIC_REPOS`).

**Local report** (`lib/report-local.js`) is for testing on one's own machine. It
shows on `localhost`, `127.0.0.1` and `[::1]`, and wherever `localStorage`
`rbbLocalReports` is `1`; nothing is sent. As in Classroom's dev sink it uses the
File System Access API (Chrome, Edge): pick the checkout's `tickets/` folder once
(or the checkout, and `tickets/` is made; the handle is kept in IndexedDB), and a
report becomes the workbench ticket `tickets/YYYY/MM/DD/NN.open.<slug>/` with
`ticket.md` (frontmatter `status: open`, `kind`, `created`, `commit`, `scenario`,
`board`, `issue`, `resolution`, `refs`, as `probes/tools/ticket.py` reads it, and
the note, the board, the replay command), `context.json` (the report context;
evidence), `board.json` (the `rusty-board/1` snapshot, which
`probes/tools/board_json.py board.json --run` replays) and `screenshot.jpg`. NN
counts from 01 within the day. A Claude Code prompt is copied to the clipboard
first (if the browser refuses, the dialog shows it to copy): the note, the env
line, the ticket dir, and the steps: read `ticket.md` and `context.json`, replay
with `board_json.py`, ask `rbb bid rules` / `explain-auction`, follow CLAUDE.md
"Tickets", diagnose before changing anything, and close with `ticket.py status`.
Safari and Firefox lack the API and download one `<slug>-<stamp>.bundle.json`
(`context`, `board`, `screenshot` as a data URL) instead.

**Sent**, as one `POST https://api.bridge-classroom.com/api/bug-report` with
Classroom's public `x-api-key` (the key is in Classroom's public repo and
bundle; it is not a secret) and these fields, as Classroom's `githubSink.js`
sends them:

| Field | Value |
|---|---|
| `note`, `kind` | the note; `"bug"` |
| `reporter_name`, `contact_email` | the name and email boxes, or null; the email goes in the private issue body only, never in `context` or `fixture` |
| `screenshot_base64` | a JPEG (at most 1,600 px wide, quality 0.8), no `data:` prefix, or null; `screenshot_boxes_base64` is null |
| `fixture` | the page's board snapshot, `rusty-board/1`, unchanged (above) |
| `context` | `note`; `kind` (`bug` or `feature`, also the request's `kind`); `report` (`{public, kind}`: `public` is the *Also file a public issue* box, which the server honours only where `env.app` maps to a public repo; a Local report never sends); `env` (`app: "auction-explorer"`, `engine: "rusty"`, `page`: `explorer` or `bid-a-deal`, `route`, `version`, `commit` (the pack source commit), `rules`, `browser`, `viewport {w, h, dpr}`, `language`, `timestamp`); `board` (`auction` as a string, `deal` (null on the explorer), `dealer`, `vulnerable`, `scoring`, `source` (the scenario, else the page), `board`, `contract`, `declarer`, and `calls[]` of `{index, seat, call, by, meaning (at most 300 characters), rule ("module file:line", a string), alert, announce?}`); `table.bidder.cards` (`{ns, ew}` of `{name, kind}`); `identity {name}` when a name is given (anonymous reports send neither name nor email) |

The fields Classroom's server reads, kept stable: `note`, `kind`, `context.env.app`, `context.report.public`, `context.board` (`auction`, `deal`, `dealer`, `vulnerable`, `scoring`, `source`, `board`, `contract`, `declarer`, `calls[]`), `context.table.bidder.cards`, `context.identity.name`, `reporter_name`, `contact_email`, `screenshot_base64`, `fixture`.

The server (private repo `bridge-classroom-bug-artifacts`) commits
`context.json`, `fixture.json` and `screenshot.jpg` and files the issue, labelled
`app:auction-explorer`, `engine:rusty`. Over about 1.8 MB (the server's limit
is 2 MB) the cards' JSON and uploaded card text leave the fixture first (their
names stay), then the screenshot, and the dialog says what was left out. The
dialog reports 413 (too large), 503 (reporting is off: use *Save board*), other
server errors and a network failure. Needs the page's origin in the API's
`ALLOWED_ORIGINS`.

**Testing without the live API:** `?report_api=http://127.0.0.1:PORT/api` (also
`localhost`, `[::1]`; any other host is ignored, so a link cannot redirect a
report) sends the POST to a local mock. `web/scripts/test.mjs` covers the
payload, the size fallback and the status messages with a stub `fetch`.


## Rule checker

`validate.html` (Rick, 2026-10-30), so that anyone writing `.bid` files
(Thorvald's Brill exports, a new convention) can check them without
installing `rbb`: open files or a folder, pick one of ours as an example,
or type; the engine's `validate` checks them as `rbb bid check` does
(grammar, terms, card paths, skills, `kind`), on their own or added to
Rusty's rule set (the newest published, else `rules/pack.json`; a file with the same path replaces ours,
so `needs`, `define`s and the named patterns resolve). With our rule set,
only the diagnostics about the files on the page are listed, the rest
counted. A diagnostic with a line jumps to it. Nothing is uploaded.

## Later

- Deploy: `.github/workflows/pages.yml` builds, checks and deploys on a push
  to main that touches the site, engine or rules (and on demand). It needs
  the Pages project (`npx wrangler pages project create rusty-bidding-bot`)
  and two org secrets: `CLOUDFLARE_PAGES_DEPLOY_TOKEN` (a token with
  Account -> Cloudflare Pages -> Edit; named for its use, mapped to
  wrangler's `CLOUDFLARE_API_TOKEN`) and `CLOUDFLARE_ACCOUNT_ID`; until
  they exist it builds and skips the deploy with a notice. Then the router
  entry in bridge-craftwork-site and an `llms.txt` line.
- Run the engine and dealer3 in a Web Worker (a hard dealer script or a
  slow double-dummy solve blocks the page briefly today).
- The scenario's chat text and a per-scenario "what this scenario teaches"
  panel; a comparison over many boards (the workbench's view) on the page.
- Treatments (`general.style=bba` and friends) as controls, not only `set`.
- Custom rules. The WASM already takes a rule set as text (docs/WASM.md,
  "Rule sets supplied at run time"), and the page already reads cards,
  coverage and card exports through its engine, so they follow whatever
  rules that engine plays. What is missing is on the page: a way to load a
  rules directory (a folder picker or a `.zip` of `*.bid`,
  `conventions.toml` and `card/*.toml`, kept per viewer), a `rules`
  parameter for `Session.prepareEngine` passed to `createEngine` with the
  cards, `validate` on load to list compile errors by file and line, the
  stock and uploaded cards re-read in that vocabulary, `reference` from
  that engine instead of the build-time `reference.txt`, and a deep link
  that says which rule set bid (its `rules_id`; the texts are too big for a
  fragment). The `.bid` editor itself would be a separate tool.
