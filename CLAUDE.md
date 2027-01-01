# rusty-bidding-bot

Rule-based bridge bidding engine in Rust (native + WASM). Design: docs/DESIGN.md;
the proposed top-down judgment layer (placement, competition, slam entry): docs/JUDGMENT-LAYER.md.
How the rules are organised so contested auctions have no gaps (low/mid/game/slam tiers, convention vs natural owners; proposal): docs/RULE-TIERS.md.
Decisions on the bidding model (captaincy, floors and tops of ranges, controls) and
their basis: docs/BIDDING-MODEL.md; add to it when Rick rules or an experiment settles one.
Which test or probe to use for a question or change, and when: docs/TESTING.md.

## Hard rules

- **Clean room.** Never read the decompiled EPBot/BBA source
  (`bba-mac-private/decompile/` and similar) or model code on it. BBA is used
  only as a black box via `bba-cli` outputs and `.bbsa` imports. See
  CONTRIBUTING.md.
- **Convention layer is engine-independent.** `bridge-card` (now in the
  convention-card repo), `crates/bidspec`, and the rule files (now in
  bridge-common-conventions) must never depend on `rbb-engine` or `rbb-cli`.
- **The rules are not edited here.** They live in bridge-common-conventions
  (sibling checkout `../bridge-common-conventions`). `pack/pack.json` is a
  copy of its published snapshot, compiled in; it is replaced whole by
  `python3 scripts/sync_pack.py` at a release, never edited by hand.

## Pace (Rick, 2026-10-05)

The goal is "practice my card": many conventions, moderately good basic
bidding. Conventions now come first; the core improves later. Cheap
breakage beats slow progress: no users yet, and git bisect finds a
regression.

- **Conventions take the fast lane.** The cited definition is the spec
  (par judges only the judgment inside one). Rules plus `.test` cases
  for the auctions it defines and a little interference; then
  `compare <matching scenario> --limit 50` and read the divergences
  at the convention's calls only (bug / BBA style / don't care, no IMP
  verdict); then `bid test` and a `--limit 50` compare of all scenarios
  as a tripwire: did calls outside the convention change? Notes:
  sources, deviations, open questions. Several conventions per PR;
  batch convention-card field changes into one PR and tag.
- **A convention BBA does not play is judged against ourselves**
  (Rick, 2026-10-05): the same deals with the card field off and on
  (`probes/tools/self_ab.py --batch probes/self-ab.toml`, all 500
  boards, verdict needs both board halves to agree), scored by
  `errors_diff.py` for the side that used it. `compare --ns-set` /
  `--ew-set` change one pair's card only (random deals need it). A convention should usually gain, or nobody would play
  it; one that loses points to a bug or a misread definition.
- **A convention BBA plays is judged by its convention score**
  (Rick, 2026-10-07): the same deals bid by BBA and by us with NS
  playing it and not; Rusty's gain minus BBA's gain, by errors, on the
  boards where either auction changed (`probes/tools/conv_ab.py`,
  `probes/conv-ab.toml`). The scenarios' pooled score against BBA is
  the background: good convention with poor background means the
  judgment around it needs work, the reverse the convention itself.
- **Judgment changes** (competition, slams, valuation) keep the
  yardsticks in "Judging a change", but the big runs (full corpus,
  random deals, vanilla) run as a periodic batch, not on every change.
- **Do not stall on Rick.** Decide what you can probably get right,
  record the decision and why in the notes, and collect questions for
  his next check-in; he would rather redo a wrong turn than wait.
- **CPU:** heavy work goes through `cpu-gate.sh [-c N] <command>`,
  across all checkouts. The budget is 6 core tokens by day and 10 (every
  core but two) from 23:00 to 07:00 (Rick, 2026-12-05 and 2026-12-30: the
  day budget keeps performance cores free; `RBB_CPU_TOKENS` fixes it). A job
  waits in arrival order until its N are free, then runs with
  `RBB_CPUS=N`, niced; a grant above the budget is cut to it. The gate
  measures each job's real CPU (its whole process tree), warns when it runs
  over its grant, and logs `cpu=mean/peak` on the ledger's end line. A
  program must stay within `RBB_CPUS` all told: `dev-build.sh test` gives
  the grant to test threads and one thread to anything a test starts.
  Grants:
  - builds (`dev-build.sh`, cargo): the whole budget, by default;
  - checks (BEN check, 100k compare, `bid test`, probes): 4, the
    default;
  - studies and simulations: `-c 6`.

  Run Python probes and bba-cli batches through it too. A waiting job
  prints what is running; `~/.cache/rbb/holders/` lists the holders and
  `~/.cache/rbb/ledger.tsv` logs every job. Give `match.py` `--workers`
  no more than its grant. A new worktree seeds `target/` from the main checkout's
  (copy-on-write), so it builds in seconds, not minutes.

  **Memory** (2026-12-25): a job may declare what it needs,
  `cpu-gate.sh -c N -m GB <command>`; it then also waits until the
  running jobs' declared memory plus its own fits the budget (physical
  RAM less 25%, `RBB_MEM_BUDGET_GB`) and the machine has that much free
  and is not under memory pressure. `match.py` declares its own (the gate
  asks `match.py ... --mem-estimate`: engines × (cache budget + 1 GB)).
  Each `rbb` engine's caches stop at `RBB_CACHE_MB` (default 512 MB,
  shared with its variant engines); `RBB_CACHE_STATS=N` makes `call
  --batch` print their size every N answers.

## Related repos (sibling checkouts, `../<repo>`)

- `bridge-types`: Hand, Call, Auction (git dependency).
- `bridge-rulebot`: cardplay bot; reference for the WASM wrapper and the
  local-dev `[patch]` + dev-build.sh pattern.
- `Bridge-Classroom`: convention card editor (`src/utils/conventionCatalog.js`,
  `src/components/conventionCard/`), seed card in
  `bridge-classroom-api/seed_data/21_intermediate_card.json`.
- `Practice-Bidding-Scenarios`: reference corpora `bba/` (BBA, 500 boards per
  scenario), `GIB/`, card settings `bbsa/`, scenario definitions `btn/`.
- `BBA-tools`: `bba-cli` for producing reference auctions.
- `bridge_deals_db`: expert human deals (Vugraph, Pavlicek, lovebridge; data in
  `releases/current/`, from the GitHub release assets); `probes/tools/bridge_deals_db.sh`
  updates it. No licence: internal measurement only, never commit any of it.

## Commands

**Use `./dev-build.sh` for local builds, not bare cargo** (as in the other
bridge-craftwork Rust repos). This repo depends on sibling crates
(`bridge-types`, `bridge-encodings`, `bridge-solver`, and `bridge-card` from
`convention-card`) as git dependencies, with gitignored `[patch]` overrides in
`.cargo/config.toml` redirecting them to the local checkouts in `../`. Bare
cargo with those patches either silently builds the GitHub revisions or, when
the patch takes effect, rewrites `Cargo.lock` with local-path entries that must
never be committed (CI has no sibling checkouts). The script keeps a separate
local lock (`.cargo/dev.lock`), verifies each patched crate resolved to its
checkout, and leaves the committed `Cargo.lock` untouched. For CI parity
(patches off, the committed lock's git pins) use `./dev-build.sh --ci <args>`.
`cargo fmt` resolves nothing, so bare cargo is fine for it.
`crates/wasm/build.sh` restores `Cargo.lock` after its `wasm-pack` run for the
same reason. To get a sibling change into CI: push and tag it there, move the
pin here, and commit the re-resolved lock (docs/RELEASING.md, "Building against
local checkouts").

- `./dev-build.sh test --workspace`
- `./dev-build.sh run -q -p rbb-cli -- card import-bbsa <file.bbsa>`: card JSON on stdout,
  passthrough report on stderr. Also `export-bbsa`, `check`, `schema`.
- `./dev-build.sh run -q -p rbb-cli -- card coverage <file.bbsa>...`: how much of each
  card the rules read — settings honoured, settings ignored, `.bbsa` keys with
  no field (`-v` lists them). `compare --min-coverage 50` restricts the
  comparison to scenarios whose cards we cover that well.
- `--rules` on every command defaults to the compiled-in snapshot. It also
  takes a snapshot file (`pack.json`) or a checkout of the pack
  (`--rules ../bridge-common-conventions`).
- `./dev-build.sh run -q -p rbb-cli -- bid check <paths> --rules <pack checkout>`:
  parse and check the `.bid` files under the paths (default `.`), so it
  needs a checkout of the pack; `bid compile <file>` prints the JSON IR.
- docs/CONTRACT.md is the contract between engine and conventions (they
  will split into two repos): what the engine promises, what a good
  convention file does. The pack's `bridge-pack.toml` names its rule
  language (`rule_language_version`); it must be one the engine reads
  (`rbb_engine::LANGUAGE_VERSION`, shown by `rbb --version`), or loading
  refuses. A change that alters how existing rule files load or read
  needs a language version bump. `rbb bid terms` prints every term a
  condition may use; the meanings live in the term tables in
  `crates/engine/src/eval.rs`, and after changing them run
  `rbb bid terms --doc docs/CONTRACT.md` (a test checks the doc).
  docs/PRIMITIVES.md explains the judgment primitives behind the terms (inputs,
  outputs, code, tests, rulings): update its section when a primitive changes.
- Teaching skills: each module names the conventions and skills it
  implements (`skill bidding_conventions/stayman` header lines). Known IDs
  are the pack's definitions (a new one is a pull request there). `rbb bid
  skills` prints the map; docs/SKILLS.md, which held it, is gone.
- `./dev-build.sh run -q -p rbb-cli -- bid test [paths] --rules <pack checkout>`: run the
  `<module>.test` cases (`seat hand | auction | expect | why`) next to the
  modules; `-v` lists passes. The `.test` files are in the pack and run in
  its CI, not in `./dev-build.sh test` here. Put call expectations there,
  not in Rust tests.
- **Par decides, BBA teaches**: where agreement with BBA and distance from
  double-dummy par disagree, par wins, and the trade goes in the notes and
  the commit message (docs/DESIGN.md).
- `<module>.notes.md` next to each module: Rick's guidance, probe and corpus
  evidence, accepted differences from BBA, gaps and open questions. Update it
  when a decision is made or a probe settles something. Each ends with a
  **Sources** section: where the rules come from (books, articles, URLs,
  Rick's dated rulings, probe specs, corpus measurements) and where they
  differ from that source; "standard practice, not yet cited" when that
  is the truth (docs/CONTRACT.md, Part 2).
- `./dev-build.sh run -q -p rbb-cli -- bid rules -a "1C P 1D 1H" [-d N] [-v NS] [-c CARD] [--set path=value]... [--rules DIR] [--call 2D] [--rule SPEC]... [--all] [--no-knowledge] [--json]`:
  which rules can make the next call after an auction, asked of the
  engine (`Engine::rules_at`, the candidate list `call` ranks a hand
  against): each with module, file:line, the concrete call (pattern
  variables bound), meaning, alert/artificial/`sets`, priority and
  descriptiveness, in the engine's order; its `shows` as written and as
  partner reads it, its `when` with what the auction settles folded in;
  the same call from other rules, which one partner reads it by, and a
  pass a force rules out. The review of the auction so far comes first
  (as `explain-auction`). `--call` keeps one call; `--all` adds every
  rule that failed and why (`after` line, context `when`, the public part
  of its `when`, legality) and the modules the card leaves off. Card
  default `21GF-DEFAULT`; JSON shape in docs/CONTRACT.md. **Use this, not
  grep or sed over `.bid` files, to find which rules apply after an
  auction**; grep stays for finding text and comments. To troubleshoot a
  rule, `--rule file:line` (or a module, `module:line`, a file; repeatable):
  its verdict here, matched or not, and why. `--batch` answers many
  positions with one engine, as `call --batch` does: JSON lines on stdin
  (`{"auction", "dealer", "vul", "scoring", "card", "ew_card", "call",
  "knowledge", "id"}`, all optional), one `--json` listing a line out
  (~a few ms a position instead of ~0.4 s a process; an engine is kept
  per card pair; `probes/tools/conv_priority_sweep.py` uses it).
- `./dev-build.sh run -q -p rbb-cli -- bid alerts --rules <pack> [--regulator acbl|ebu|wbf] [-v] [--json] [--strict]`:
  each `alerts.toml` entry against what the engine alerts and against the
  rules' own `alert`/`announce` flags (the entry's fields on
  `21GF-DEFAULT`, its `after` written out as auctions, `rules_at` for its
  call; agree / mixed / differ / unresolved with file:line, the entry that
  decided or why the rule's flag stood), plus alerted or artificial rules
  in modules no entry names. Read-only; `--strict` exits nonzero where the
  engine differs. The parser is `bidspec::alerts`.
- **Alerts come from `alerts.toml` and a regulator** (bridge-common-conventions#132,
  Rick 2026-11-20): `Engine::with_regulator(Regulator::Acbl|Ebu|Wbf)`
  (default ACBL; `--regulator` on `call`, `explain-auction`, `bid-pbn`;
  `regulator` in WASM requests). Where an entry is written for the
  auction and call, the card plays its field and the rule making the call
  is one of its modules', its kind for the regulator is the alert
  (`delayed` is `{"kind": "alert", "delayed": true}`); elsewhere the
  rule's flag. Never changes bidding: systems-on reads the rule's flag.
  The matching is `rbb_engine::alerting` (`AlertTable::decide`).
- `./dev-build.sh run -q -p rbb-cli -- call <S.H.D.C> -a "1NT Pass" -d S -c <card.bbsa>`:
  the engine's call with the candidate trace (`--json` for everything;
  `--knowledge` reviews the auction so far first). `call --batch -c <card>`
  answers many positions with one engine: JSON lines on stdin
  (`{"hand", "auction", "dealer", "vul", "scoring", "id"}`, all but `hand`
  optional), one `--json` decision a line out, ~5 ms a position instead
  of ~200 ms a process.
- **The opponents' announced meanings** (`--meanings '["", "Cappelletti:
  ..."]'` aligned with the auction, or `--meaning N=text`, on `call`,
  `call --batch` as `meanings`, and `explain-auction` with `--heard-by
  SEAT`): a convention name the pack's `announced-names.toml` knows
  switches that field on in their card; otherwise an unread call shows
  what its text says (`meanings::parse`). Partner's are never read.
  `Engine::bid_with` / `interpret_with`; docs/CONTRACT.md.
- `probes/tools/board_json.py FILE.json [--run]`: replays a board saved from the web explorer's "Save board (JSON)" (`rusty-board/1`, docs/WEB.md) as the matching `rbb explain-auction` command; uploaded cards go to temp files.
- `./dev-build.sh run -q -p rbb-cli -- explain-auction -a "1NT Pass 2C Pass 2H" -d N -c <card> --deal "N:..."`:
  the auction call by call: what is known about every seat after each
  call (`*` marks what the call changed), the flags (F1, GF, inv, ask,
  alert, art), each side's state, and with `--deal` each hand's own view
  (HCP, points, and with a fit the count by role: `decl` declarer points,
  `sup` support points, `sup=` equal length; `♥?` a fit only that hand
  can see). `--set path=value` as in compare; `--json` for the rows
  (`Engine::review`). Paste it into a ticket.
- `./dev-build.sh run -q --release -p rbb-cli -- compare [SCENARIO...] [--limit N] [--par]`:
  compare with BBA's auctions in `../Practice-Bidding-Scenarios` (all 342
  scenarios in ~45 s in release). The top divergence points are the work
  queue. Par comes free for boards whose corpus file carries an
  `OptimumResultTable`; `--par` solves the deals that have none.
  A scenario argument may be a pattern: `compare 'Basic_*'`, quoted so the
  shell leaves it alone. The workbench takes the same arguments. The cards
  each side played come from the PBN's own `% CC1/CC2` header, falling back
  to the `.btn`.
  `--by-imps` orders the divergence points by what they cost against BBA
  instead of by how often they happen.
  **"vs BBA" / "bba/bd"** (the workbench column too) is our score against
  BBA's in IMPs, with double-dummy par as the yardstick: on each board
  where the contracts differ, BBA's IMP distance from par minus ours.
  Positive means ours was closer. It is not our distance from par. Notes
  written before 2026-09-25 call it "par".
  **"vs BBA, errors"** (Rick, 2026-10-01; `par::table_errors`) charges
  each side with its own errors instead: a contract that goes down
  undoubled and beats par that way is taken as doubled, the **contract
  error** (assumed result against par) goes to the side it leaves worse
  off, the **doubling error** (actual against assumed: not doubling, a
  double of a making contract, a redouble into a set) to the side the
  actual result leaves worse off. Two errors at a table add instead of
  cancelling, and a penalty double of an overbid is no longer a loss.
  The JSON has both tables' errors per board (`reference_errors`,
  `ours_errors`: `contract` and `doubling`, each `[NS, EW]`). A contract
  counts as above par when it outranks every par contract (or beats par
  undoubled): DD fact, not a judgment of whether anyone would double.
  **"how each table met par"** (`parclass`) puts every board with a DD
  table in one class per engine: at par, short of slam / game / level,
  wrong strain or declarer, overbid, did not compete, the other side's
  overbid or missing sacrifice, passed out, a doubling error only; with
  boards and the table's errors. **"penalty doubles"** counts the chances
  (a contract above par that goes down), how many each engine doubled,
  doubles of contracts that made, and bail-outs (bidding on over a failing
  overbid instead of doubling). JSON: `reference_class`, `ours_class`.
  `--set general.style=bba` plays BBA's treatments where we have them
  (docs/DESIGN.md, "Treatments"), for A/B tests; `--set path=value` works
  for any card field, on both sides.
  `--auctions ns|ew|competitive` keeps only the boards where, in BBA's
  auction, one side bid alone or both sides bid (the workbench has the same
  filter in its toolbar).
  "calls read as a higher rule than chose them" counts our own calls
  that partner reads by a higher-priority rule than the one that bid
  them (a judgment or fallback rule claiming a call a higher rule
  offers; docs/JUDGMENT-LAYER.md §4), with the top (chosen -> read as)
  pairs; `read_as` in `--json`.
  `--par-all` solves every board, not only differing contracts, so
  every board in the JSON carries both tables' errors.
- `probes/tools/conv_ab.py [--only bergen,drury] [--reuse]`: the
  convention score of conventions BBA plays (`probes/conv-ab.toml`):
  per scenario the NS card with the convention off (import, `off`
  changes, export; the .bbsa keys that differ are BBA's switch, none
  means unmeasurable), bba-cli bids the corpus deals on and off into
  PBS-shaped dirs under `.rbb-cache/conv-ab/<name>/`, `compare
  --par-all` replays each; Rusty's gain minus BBA's on the changed
  boards, halves, no-rule check. `results.json` feeds the status page.
- `probes/tools/conv_priority_sweep.py --rules <pack> --compare ALL.json --out DIR [--only soloway]`:
  where a generic (system, judgement) rule outranks a convention's own
  follow-ups (Rick, 2026-12-14: a convention's continuations outrank the
  generic rules in its auctions). Every convention module's `after`
  written out as auctions plus the corpus's most frequent positions,
  each asked of `bid rules --json` on 21GF-DEFAULT and 21GF-GIB; a
  position belongs to a convention that wrote it or made one of our
  side's last two calls. `report.md`: offenders by priority and by
  descriptiveness (same call flagged), leaks (generic fallbacks below the
  convention's rules), weighted by corpus visits. `--check` for CI.
- `./dev-build.sh run -q --release -p rbb-cli -- probe --hand S=<S.H.D.C> --vary-tens --prefix "1NT Pass 2NT Pass" --dealer S`:
  ask bba-cli how it bids chosen hands and compare (`--ns-card bare:2/1`,
  `--set Texas=0`, `--script file.dlr`, `--scoring IMP`).
  **Find what a decision turns on by making hands, not by searching the
  corpus** (Rick, 2026-09-24), with `rbb grid probes/<name>.toml` (half a
  second): a spec gives the card, dealer, the forced `prefix`, `vuls`,
  `scoring`, a list of `partner` hands (the first that shares no card
  with a variant is used: partner's cards do not change the decision),
  `our = ["general.style=bba"]`, and one of `hands = ["label | S.H.D.C",
  ...]`, `survey = "S.H.D.C"` (every single-card exchange with the
  opponents; prints a summary and the changes) or `morph = [from, to]`.
  It prints one row per hand and one column per vulnerability/scoring
  (BBA's call, and ours after ≠ when it differs), and writes grid.tsv and
  grid.json; each cell also keeps BBA's auction from there (`bba_rest`)
  and its meaning of the call (`bba_alert`). Keep the specs in probes/
  and cite them from the notes. For bulk random hands,
  `probes/gen_hands.py OUT.toml --hcp 9 14 --where "<python on L, h>"
  --partner-where ... --prefix ...` writes a spec, and
  `probes/grid_tally.py <name> [--by hcp] [--diff]` tallies the run;
  `probes/grid_diff.py <name> --key "L[0]" --key h` groups the
  disagreements.
- **Judging a change** (judgment work; conventions take the fast lane
  in "Pace" above): distance from par suits uncontested auctions
  but counts a successful competitive call or a penalty double of an
  overbid as a loss. For competitive and doubling changes judge by the
  **errors** line (each side charged with its own errors, an overbid taken
  as doubled; Rick, 2026-10-01) and report distance from par beside it.
  Rick (2026-10-02): judge a **bidding** change (competing,
  raising, overbidding) on its **contract** errors and distance from
  par; judge a **doubling** change on its **doubling** errors. Report
  the other half beside it.
  **Only the side bidding the change** (Rick, 2026-10-31): the verdict
  is the errors of the side that made the first differing call. Our
  defending engine's failure to double (the other side's doubling
  errors) says nothing about the call: for the Unusual 2NT, judge the
  2NT bidder's contract errors only. **The contract errors are
  p-weighted** (Rick, 2026-12-05): a contract that went down undoubled
  above par is charged p × doubled + (1 − p) × undoubled, p from the
  fitted doubling model (docs/TOOLS.md 2.2), profile `default` (the mean
  of BBA and Brill) unless `--p-model brill|bba|natural|expert-imp|...`;
  the doubling errors keep the full gap. `probes/tools/errors_diff.py
  BASE VARIANT [--judge doubling] [--p-model P]` prints that as its
  VERDICT line, the old p = 1 figure ("taken as doubled") beside it,
  the rest as context; `--p-model one` gives the old verdict exactly
  (for notes written before 2026-12-05). `self_ab.py` and `conv_ab.py`
  score the same way and take the same `--p-model` (`judge =
  "doubling"` in their TOML for a doubling convention).
  `probes/tools/sideimps.py BASE.json VARIANT.json` (IMPs to the side
  that made the first differing call) predates it and is flattered by
  weak runouts; use it only as a third opinion.
  Corpus tables mix cards (1NT ranges, transfer structures): restrict
  them to one card.
- `./dev-build.sh run -q --release -p rbb-cli -- bid-pbn -i in.pbn -o out.pbn --ns-card X.bbsa --ew-card Y.bbsa`:
  bid every deal of a PBN file, written in bba-cli's layout (`[Auction]`,
  `[Note]`s for alerts, `--all-meanings` for every call). Uses the rules
  compiled into the binary unless `--rules`; cards may be stock names
  (`21GF-DEFAULT`). docs/RELEASING.md covers it and the release builds.
  `--json` (alias `--summary`): one JSON line per board instead of PBN
  (board, dealer, vul, deal, the auction with each call's rule, alert and
  meaning, contract, declarer, and with the file's double-dummy table or
  `--par` the contract's tricks and score and par; docs/CONTRACT.md).
  **Read that, not `grep -A6 Contract` over the PBN.**
- **Tuning values** (rule language 3; docs/CONTRACT.md "Tuning",
  docs/phase-a/tuning-layer.md): Rusty's private constants, out of the
  card vocabulary, in the pack's `tuning/common.toml` (every key and its
  default) and `tuning/<profile>.toml` (a robot's overrides, `[tuning]`,
  and card fields it plays where a card is silent, `[card]`). A rule
  reads one with `param x = tuning.<key>` (no `default`) and may rank by
  one with `priority <param>`. A side's profile: `--tuning P` /
  `--ns-tuning P` / `--ew-tuning P` (or `--set tuning=P`, `ns:`/`ew:` for
  one side) on `compare`, `call`, `bid-pbn`, `explain-auction`, `bid
  rules` and the workbench, `tuning=P` in grid specs' `our` and `.test`
  card lines, WASM `cards.tuning`; else the card JSON's `metadata.tuning`;
  else, during the migration, `general.style=bba|gib|standard` or
  `general.system=brill` when the pack has that profile. `--set
  tuning.<key>=v` sets one value over the profile. `rbb tuning show
  --profile P [--json]` lists every value, where it came from and who
  reads it; `rbb tuning diff P Q`.
- **`--rules-at <git-ref>`** (`compare`, `bid-pbn`, `call`,
  `explain-auction`, `bid rules`): the rules directory (`--rules`, a
  folder in a git checkout, usually the pack's: `--rules ../bridge-common-conventions`)
  as it was at that commit, read from that repository, with the pack's
  names as they were then, named and ordered as the working tree's files
  are, so before/after runs line up. It needs `--rules`: the compiled-in
  rules have no history; refused with a clear message for a ref that is
  not a commit or a rule language this binary does not read. Before/after a
  rules change: `compare --rules-at main ... --json a.json` and `compare ...
  --json b.json` with one binary. **Use it instead of copying rule files
  or binaries.** (An engine change still needs two binaries.)
- `target/release/rbb deal check PATHS` and `rbb deal run SCRIPT [--seed N]
  [-p N] [-o FILE]`: dealer scripts (`.dlr`), read and dealt by dealer3's
  own crates, so a script means here what it means in dealer3. `check`
  reports a problem as `file:line`, as `bid check` does; `run` writes the
  deals as PBN, the same deals dealer3 deals for that script and seed, for
  `bid-pbn` to bid.
- `./dev-build.sh run -q --release -p rbb-cli -- sim <S.H.D.C> -a "1S P 2S P 3H P" -d N -c <card> --calls Pass --contracts 4S [-n 20] [--referee real|dd] [--p band|model|const:P|none] [--per-deal]`:
  the simulator (`crates/sim`, docs/SIM.md): deals from the engine's
  knowledge as a dealer3 script (sim_script.py's conditions, in process),
  bridge-solver DD on `--threads`, the referee (DD plus the real-play
  spread from `.rbb-cache/declarer-dd/expert.json` or `--spread`, read at
  run time, never committed; our failing contracts p-weighted). JSON: per
  candidate mean, IMPs/MP against the static choice (`--static`, paired
  SE), acceptance rate, ms. Seeded by position; no decider. `--batch`
  takes JSON lines as `call --batch`. Parity with the offline tools:
  `probes/tools/sim_parity.py --check <sim_offline_check run>`.
- `target/release/rbb dd FILE.pbn...`: double-dummy table and par of every
  distinct deal in PBN files, one JSON line each (tricks by declarer N E S
  W and strain C D H S NT, `par_ns`, `par`, `par_rank`), cached with
  `compare`'s in `.rbb-cache/dd.jsonl`.
- `probes/tools/two_hand_survey.py --pbn FIELD.pbn --board N [--split SK] [-n 1000]`
  (or `--deal "N:..." --pair NS`, `--batch FILE`): both hands of a pair
  known, the make % of every contract over random layouts of the other 26
  cards at DD (zero grey; ~5 s for 1000), the actual contract, and the
  auction explorer link to step back through the auction; the counterpart
  of `sim`, which deals from the auction's knowledge. docs/TESTING.md.
- `probes/tools/brill_report.py FIELD.pbn... [--out report.md]`: Rusty in
  the Brill dailies (sibling repo `rusty-seat-service`). Input: the field
  PBN of the daily results mail, one game per table, the entrant named
  in `[South]` (ours matches `--us`, default `Rusty`), events by
  `[Event]`+`[Date]`; the docstring lists the format assumptions to
  confirm on the first real file. Per board: our auction, score against
  the field (MP% or cross-IMPs), bidding vs play (every contract scored
  at its DD result, and the rest), par and the errors yardstick, flags
  from `explain-auction` (no rule, a call the hand contradicts, a
  forcing call passed, an artificial suit raised, a misfit contract),
  what today's engine would bid instead, and every table's auction on
  the worst boards. Appends to a running table
  (`--history .rbb-cache/brill/history.jsonl`, `--table-only` prints
  it). `--self-test` runs it on `probes/fixtures/brill/field.pbn`
  (synthetic, from `make_fixture.py` there).
  The daily mails reach disk through Google Drive: the Apps Script
  `probes/tools/brill-drive-saver.gs` (installed once in Rick's Google
  account) saves each mail's PBNs to Drive daily, and
  `probes/tools/brill_fetch.py [--report]` pulls new days into
  `.rbb-cache/brill/<day>/` through the script's token-protected web app
  (config `~/.config/rusty-bidding-bot/brill-drive.json`) and reports on them.
  Then `probes/tools/brill_deployments.py` (appended to
  `probes/brill-deployments.toml`: each rusty-seat-service release tag as
  `host = "brill"`, in force from the first 06:15 Copenhagen after its
  `:latest-combined` image was published, when Thorvald's hosts pull it;
  the droplet's recorded `/deployments` over `ssh bridge-droplet` as
  `host = "droplet"`, the backup's record since 2026-12-08)
  and `probes/tools/brill_dd_data.py` (the mails' actual and double-dummy scores and
  `probes/brill-deployments.toml` into `web/brill/brill-dd.json`, the dashboard `web/brill.html`); commit the JSON.
- `probes/tools/brill_probe.py run [--top 2000]`: where our reading of
  auctions on 21GF-GIB differs from Brill's. The top N auctions of a
  compare JSON (`auctions`), Brill's `/explain` of each from Thorvald's
  public service (`fetch`), against `explain-auction --json` call by
  call (`report`: HCP, suit lengths, artificial, no rule; grouped by
  (our rule, Brill rule set), weighted by corpus boards; Brill
  conventions seen). **A guest on someone's server:** sequential, one
  request a second, a named User-Agent, stops after 5 failures in a row;
  every response cached in `.rbb-cache/brill-service/explain/` (main
  checkout) and never fetched twice, so a rerun resumes. Run the fetch
  in the background (2000 auctions take ~35 min).
- `probes/tools/gib_tree.py show P-P-1S-P-2C-P` / `run --compare ALL.json --top 2000`:
  our readings against GIB's bidding tree (BBO's `gibrest` service; one
  request a second, every answer archived in `.rbb-cache/gib-tree/xml/` and
  never asked again): HCP, total points and lengths per call, "wide" where
  ours says less (an open top). `coverage --compare ALL.json` prints how
  much of all bidding the top N positions cover (by call number, contested
  or not); `agreed --tag T` compares ranges only on calls with the same
  kind of meaning on fully agreed paths, and queues the rest as GIB
  treatments by frequency. docs/BIDDING-MODEL.md section 4.
- `probes/tools/match.py --run DIR [--a rusty:card=21GF-GIB] [--b ben:config=GIB-BBO]
  [--count N --seed S | --pbn F | --pavlicek START --count N] [--workers 4] [--resume]`:
  a two-table bidding match between robots, seats swapped, at double
  dummy, the robots asked call by call (BEN through `ben_bid.py`'s worker
  answering single positions). IMPs a board to A with a 95% interval and
  even/odd halves, a matchpoint figure, the boards by kind of difference,
  each robot's contract and doubling errors, the first differing call, and
  response time a call per robot; `--bench A|B --bench-workers N` replays a
  robot's positions for latency at one worker and throughput at N. A robot
  is a class in `ROBOTS` (`rusty`, `ben`, `brill`; bba-cli, WBridge5 to
  come). `--b brill:url=local` plays local Brill (below).
- `probes/tools/brill_replay.py [FIELD.pbn...] [--card 21GF-GIB]`: our
  past Brill tables replayed with today's engine: the actual auction up
  to the first South call that changes, then South from `rbb call` and
  N/E/W from Brill's public `/bid` (same courtesy, cache
  `.rbb-cache/brill-service/bid/`, `--offline`), both contracts at DD
  against the field's at DD (MP% / cross-IMPs). A determinism check
  (`--check 10`) asks Brill again along unchanged auctions. Writes
  `.rbb-cache/brill/replay-<card>.md` and `.json`. **Several cards, one
  run** (Rick, 2026-12-22): `--cards "Brill-GIB-BBO;21GF-DEFAULT+tuning=P"`
  (also `--variants FILE.toml`, `--set path=value`) replays every card on
  the same boards and writes `replay-cards.md/.json`: per card and event
  type (daily IMP/MP, strongest hand) the boards, auctions changed, net
  change against our actual result with a 95% interval and even/odd
  halves, the biggest swings, and a paired card-against-card table.
  `--since/--until/--last N`, `--events imp,mp,imp-sh,mp-sh`; data from
  the main checkout's cache merged with the daily job's
  (`--brill-dir`); `--rbb` or the newest release build found, its
  version and rules in the report. docs/TOOLS.md "Brill replay, several
  cards".
- **Local Brill** (Thorvald's private image, pull access for our testing
  only: never redistribute, push or publish it): `scripts/brill-local.sh
  start|stop|status` runs it in Colima on demand at
  `http://localhost:5200` (no restart policy; stop it when done).
  `brill_probe.py` and `brill_replay.py --brill-url
  http://localhost:5200`, `match.py --b brill:url=local`: no rate limit,
  ~10 ms a call instead of the public service's one a second; answers
  cached apart by image digest (`.rbb-cache/brill-local/<digest>/`,
  `match/answers/brill-local-<digest>.jsonl`). The container's CPU is
  the grant's: run under `./cpu-gate.sh -c N` with N workers.
  docs/TOOLS.md §1.
- `crates/wasm/build.sh`: the WASM package (`crates/wasm/pkg`); API in
  docs/WASM.md, which a website builds on: change it compatibly or bump
  `API_VERSION`. `rbb bid reference` prints the conventions reference
  the WASM build serves. It bids with the embedded rules, or with a rule
  set a request supplies as text (`rules`, `fields`, `bbsa_map`,
  `manifest`); `validate` checks one without bidding.
- `web/build.sh`: the web site in `web/dist` (docs/WEB.md): engine,
  dealer3, `reference.txt`; `node web/scripts/test.mjs web/dist` tests
  its `window.rustyBiddingBot` contract. Serve with
  `python3 -m http.server -d web/dist`.
- `rbb tricks count N S [--strain S] [--mode dd|sd] [--json]`, `rbb tricks gen-table`,
  `rbb tricks verify-table`: the trick counter (docs/TRICK-COUNTER.md; `rbb_engine::tricks`, stage 1
  built, not called by the engine). `rbb slam-bench score --counter dd,sd [--counter-levels
  L6,L4] [--counter-per-layout]` scores it against the benchmark's truth (docs/slam-bench/SCORER.md).
  `rbb tricks layouts ME --len H=3-4 --hcp 6-9 -n N [--odds]`: partner's hands as the engine's own
  sampler draws them (JSON lines; pattern tally on stderr; docs/TOOLS.md 4).
- **Status page** (`web/status.html`, docs/WEB.md "Status page"): its data
  `web/status/status.json` is committed and regenerated by hand after
  measurement runs: a full `./cpu-gate.sh target/release/rbb compare
  --json /tmp/all.json`, `probes/tools/self_ab.py --batch
  probes/self-ab.toml`, `probes/tools/conv_ab.py`, then
  `probes/tools/status_data.py --compare /tmp/all.json`; commit the
  JSON. Groups, scenarios per tile, partial
  notes and the judgment and catch-all tiles are curated in
  `probes/status-items.toml`. `rbb bid skills --json` is its module
  inventory (skills, fields read, rule counts).
- `./dev-build.sh run --release -p rbb-workbench [SCENARIO...] [--limit N]`: the GUI over
  the same comparison; re-runs when a `.bid` file is saved. `--editor` sets how
  rule links open (default `code -g {file}:{line}`). **Knowledge view** (the
  button over a board's detail, or `--board N` / `--board SCENARIO:N` to open
  one at start), in a native window of its own that can be wider than the
  workbench: a header of the hands (compass layout), the auction shown and
  the double-dummy table with par, then one row per call of our auction or
  BBA's, the call in its seat's column, meaning, rule link, flags, what is
  known about each seat (what the call changed highlighted, everything on
  hover), each hand's own view and each side's state; column groups can be
  hidden. Its **Report…** files a ticket on the board that also carries the
  view's review of the auction shown (`knowledge` in `context.json`, a
  "Knowledge view" section in `ticket.md`).

## Tickets

Rick files tickets from the workbench's **Report…** button: his note plus
everything the workbench showed, in
`tickets/YYYY/MM/DD/NN.<status>.<slug>/` (gitignored; `NN` numbers the
day's tickets from 01, `<status>` mirrors the frontmatter), and optionally as a GitHub
issue labelled `workbench-ticket` (`--ticket-repo owner/repo` overrides the
origin remote; `--ticket-dry-run` or `RBB_TICKET_DRY_RUN=1` prints the `gh`
commands instead of running them).

- **Work one:** read `ticket.md` (the note, board, auctions, first
  difference, the engine's reading of BBA's auction, par), then
  `context.json` for anything the summary leaves out; together they are
  usually enough to diagnose (the candidates, their rules and why each
  lost, and the engine's reading of every BBA call are all there). Run
  the `rbb call` / `compare` lines only when the rules have changed
  since the ticket's commit (check `git` in the context: rules
  hot-reload, so uncommitted `.bid` edits may have shaped what Rick
  saw), or to test a fix and positions the ticket does not show.
  Diagnose before changing anything, then fix or explain, judging the
  change by the rules above (par decides, the competitive yardstick,
  `.test` cases, notes).
- **Record the verdict** with `probes/tools/ticket.py status DIR
  resolved|wontfix|duplicate --resolution "..." --refs a,b`: it sets the
  frontmatter (`status`, `resolution`: one line on what was done or why
  not, `refs`: the commits and any ticket it duplicates) and renames the
  folder to the new status, so the two never disagree. A ticket left
  for Rick stays `open` with the question in `resolution`.
  `ticket.py list [--status open]` lists them. Close the GitHub issue,
  if `issue:` names one, with the same words.
- `context.json` is evidence: never edit it.
- **The web site's beetle** (docs/WEB.md, "Report a problem"): on localhost its *Local report* writes the same layout from a browser (Chrome: pick `tickets/` once) as `NN.open.<slug>/{ticket.md, context.json, board.json, screenshot.jpg}`, and copies a prompt for you. `probes/tools/board_json.py <dir>/board.json --run` replays it.

## Card fields

The card names (conventions, treatments, settings) come from the rules in
use: the pack's snapshot, compiled in or given by `--rules`
(`rbb_engine::rules_vocabulary`). Add or change a convention or a setting in
[bridge-common-conventions](https://github.com/bridge-craftwork/bridge-common-conventions), by pull request. The
`.bbsa` map is still convention-card's (`spec/formats/bbsa-map.toml`), which
the `bridge-card` crate carries at the revision `Cargo.toml` pins
(`bridge_card::standard`); a mapping changes there, then the pin moves here.
A plain rules directory may still bring its own `card/fields.toml` and
`card/bbsa-map.toml`, and a card is always read in its rule set's vocabulary
(`rbb_engine::RuleSet`). Do not guess the
meaning of an unmapped `.bbsa` key: leave it in passthrough and ask. The stock
`.bbsa` cards are in the pack, not here (`cards/` there; moved 2026-12-18,
published in the snapshot as `stock_cards`): the engine plays a stock card
from the pack it is given (`--rules`, WASM `pack`) first and the copy in
`pack/pack.json` second (`rbb_assets::card`, `card_json`, `CARDS`,
`CARD_JSON`). A card is changed by pull request there, and moves the pack's
rules number. Tools that need one as a file: `probes/tools/stock_cards.py`
(or the name, for `rbb -c NAME`).
