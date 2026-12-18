# Explorer bug reports (design, for Rick's go)

Status: proposal, 2026-12-17. Nothing is built. Rick's decision (12-17): the
Auction Explorer (`web/explorer.html`) gets an in-page report button that
reuses Bridge-Classroom's report backend (`POST /api/bug-report`), filing
issues in bridge-craftwork/rusty-bidding-bot. The site is about to be
publicised, so this is designed for strangers, not for Rick.

## Decisions (recommended)

1. **One endpoint, a `source` field.** `/api/bug-report` takes
   `"source": "auction-explorer"`; without it the request is Classroom's beetle,
   unchanged. The source picks the target repo, token, labels, body renderer,
   limits and CORS. No Classroom behaviour changes.
2. **Public issue, private bundle.** The issue in rusty-bidding-bot carries a
   board summary the *server* renders from the snapshot (cards by stock name,
   dealer, vulnerability, scoring, the auction with each call's rule and
   meaning, versions) and a reproduce link the server builds itself. The full
   `rusty-board/1` JSON and the screenshot go to the existing private repo
   `bridge-classroom-bug-artifacts` under `explorer/YYYY/MM/<slug>-<stamp>/`,
   linked from the issue (only its collaborators can open it). Reason: an
   uploaded card is the reporter's own file (an ACBL PDF carries player names
   and numbers) and the snapshot embeds it raw (`cards.*.upload`); the JSON
   with two exported cards can also approach GitHub's 65,536-character body
   limit. Stock-card boards, the common case, reproduce fully from the public
   link anyway.
3. **The email is never public.** It goes to a SQLite table in the API's own
   database, keyed by issue number, nowhere else (not the issue, not the
   bundle, not the log). Classroom puts the email in the issue body, which is
   fine only because its issues live in a private repo; the explorer path must
   not.
4. **The page key is a label, not a credential.** A separate `EXPLORER_API_KEY`
   (public by design, committed in `web/`), accepted only with
   `source=auction-explorer`. Classroom's `API_KEY` stays out of a public repo.
   What protects the endpoint is rate limits, size caps, schema validation and
   the kill switch.
5. **Screenshot: yes, opt-out.** A checkbox, on by default, captured before the
   dialog opens.

## 1. Explorer side

- **Button and form.** A "Report a problem" button in the explorer's header
  nav opens a native `<dialog>`: the note (required, 4,000 characters max,
  counter shown); a name (optional, 60 max, "shown publicly on the issue");
  a contact email (optional, "kept private, used only to reply"); "include a
  screenshot" (checked); a hidden honeypot input; and the consent line:
  *"This sends your note, the auction and cards on screen, your browser
  version and window size (and a screenshot if ticked) to the
  rusty-bidding-bot maintainers. It becomes a public GitHub issue, with your
  name if you give one. Your email is never published. An uploaded card is
  kept private."* On success: the issue link; on 429/503: "Reports are paused
  or you have sent several; use *Save board* and email the file."
- **Payload.** `{source, note, reporter_name, contact_email, board:
  await boardSnapshot(), env: {browser, viewport, language},
  screenshot_base64, website (honeypot), elapsed_ms}`. The board is the
  save-board PR's `window.rustyBiddingBotExplorer.boardSnapshot()` unchanged
  (the explorer has no deal, DD or BBA auction: those fields are null).
- **What to reuse from Classroom's `src/report/`.** The Explorer is plain ES
  modules, no Vue, no bundler, so `BeetleButton.vue` and `ReportDialog.vue` are
  not reusable; their consent wording and anonymous/named/contactable logic
  are ported into about 150 lines of `<dialog>` code. Ported nearly verbatim:
  `sinks/githubSink.js` (the fetch and `blobToBase64`, ~40 lines),
  `screenshot.js` (`captureScreenshot`, minus the Classroom-specific capture
  CSS) and `detectBrowser` from `env.js` (its other imports are Classroom's).
  Not needed: layout forensics, arranger snapshots, `ReportCollector`,
  dev sink, tape.
- **Screenshot cost.** `modern-screenshot` (MIT, already Classroom's choice),
  vendored as one pinned ESM file in `web/vendor/` like convention-card,
  imported only when the report button is pressed (tens of KB; nothing on page
  load). The explorer is text on a plain background, so a JPEG at 0.8, at most
  1,600 px wide, is about 80-200 KB, 110-270 KB as base64. Client cap 600 KB
  base64; above that it retries at quality 0.6, then drops the screenshot.
- **Tests** (`web/scripts/test.mjs`, Node, no network): the payload builder
  (fields, caps, honeypot, screenshot dropped above the cap); the consent
  text names the email as private; a stubbed `fetch` maps 200/429/503/network
  errors to the right messages; the vendored screenshot module loads only on
  demand (`index.html` and `explorer.html` do not import it).

## 2. Backend (Bridge-Classroom `bridge-classroom-api`)

`routes/bug_reports.rs` today: `x-api-key` check against `API_KEY`, token
`BUG_ARTIFACTS_TOKEN`, repo `BUG_ARTIFACTS_REPO`, issue filed first, bundle
committed after in a background task, email in the issue body, emails scrubbed
from committed files. No rate limit; the global axum body limit (2 MB) only.

- **Routing by source.** `source: Option<String>`; `None` or `"classroom"`
  keeps today's path byte for byte. `"auction-explorer"` uses an
  `ExplorerRoute { issues_repo: "bridge-craftwork/rusty-bidding-bot",
  artifacts_repo, token, label: "explorer-report" }` from config, its own body
  renderer (`build_explorer_body`, from the snapshot), bundle files
  `board.json` and `screenshot.jpg` under `explorer/`, and the private contact
  row. Unknown sources: 400.
- **Validation.** `board.format == "rusty-board/1"`, the auction is a list of
  legal-looking calls (regex), dealer/vul/scoring from their small sets, card
  names either stock (`21GF-…`, PBS names: `[A-Za-z0-9_.-]{1,60}`) or rendered
  as "uploaded card". Anything else: 400, nothing filed.
- **CORS.** Explorer origins: `https://bridge-craftwork.com` (the router mounts
  the site at `/rusty-bidding-bot/`, so that is the page's origin) and
  `https://rusty-bidding-bot.pages.dev` (docs/WEB.md, `wrangler.jsonc`).
  Preview deploys (`*.rusty-bidding-bot.pages.dev`) and localhost are left
  out; local testing uses a local API. Add them as a **route-scoped**
  `CorsLayer` on `/api/bug-report` only, POST + OPTIONS, `content-type` and
  `x-api-key`, **no credentials**, rather than to the global
  `ALLOWED_ORIGINS`, which allows credentials on every Classroom route. New
  env var `EXPLORER_ALLOWED_ORIGINS`.
- **Token.** New env var `EXPLORER_ISSUES_TOKEN`: a fine-grained PAT, resource
  owner bridge-craftwork, repositories rusty-bidding-bot (Issues: read and
  write; Metadata: read) and bridge-classroom-bug-artifacts (Contents: read
  and write). Unset: the explorer source answers 503 and the page says
  reports are off. The label `explorer-report` is created once by hand
  (issue creation with an unknown label creates it silently, but by hand
  gives it a colour and description).
- **Tests** (Rust unit tests next to the existing ones in `bug_reports.rs`):
  routing (no source = today's body and repo, unchanged golden output);
  explorer body golden test from a fixture snapshot; the email appears in no
  issue body, bundle file or log line for the explorer source; every
  sanitizer case below; validation rejections; rate limiter (token bucket
  with a fake clock); dedup; kill switch; a CORS preflight test with
  `tower::ServiceExt::oneshot` for an allowed origin, a refused origin, and
  that the route answers without `Access-Control-Allow-Credentials`.

## 3. Public-facing safety

- **Email.** Table `explorer_report_contacts(issue_number, email, created_at)`
  in the API's SQLite (`DATABASE_URL`, on Rick's Mac, in its backups). Read
  with `sqlite3` or an `ADMIN_SECRET`-guarded GET. Deleted a year after
  filing. The issue says only "the reporter left a contact address (held
  privately)". Format-checked, 254 characters max.
- **Limits.** Per IP (from `CF-Connecting-IP`: the API binds 127.0.0.1 and is
  reached only through the Cloudflare Tunnel, so the header is trustworthy):
  3 reports per 10 minutes, 10 per day; across all IPs, 50 explorer issues a
  day, then 429 until midnight UTC. In memory (a restart resets them; fine).
  Route body limit 1 MB (`DefaultBodyLimit` on the route); note 4,000
  characters, name 60, board JSON 256 KB, screenshot 700 KB of base64.
- **Spam guard.** A filled honeypot answers 200 with no issue link and files
  nothing, so a bot learns nothing. `elapsed_ms` under 4,000 (a speed bump;
  the client sets it) answers 400 "please take a moment", since a quick human
  should be told. Schema validation stops generic form spam. No third-party
  captcha.
- **Sanitizing.** Everything from the client is untrusted, the snapshot's
  meanings and rule text included. The note goes in a fenced code block whose
  fence is longer than any backtick run in it: no markdown, no HTML, no
  images or tracking pixels, no links, no `@` mentions, no `#123`
  cross-references. Title: the note's first line, control characters removed,
  `@` and `#` followed by a zero-width joiner, 80 characters. Name: letters,
  digits, spaces, `.'-`, 60 characters, same `@` treatment. Table cells (call
  meanings, rule text): `|`, `<`, `>`, `` ` ``, `[`, `]`, `@`, `#` escaped,
  newlines removed, 300 characters each. The reproduce link is rebuilt by the
  server from validated fields on a fixed base
  (`https://bridge-craftwork.com/rusty-bidding-bot/explorer.html?...`); the
  snapshot's `url` is never echoed into the public issue.
- **The page key.** Assumed known to everyone. It selects the explorer path;
  it authorizes nothing the limits above do not already allow.
- **Dedup and abuse.** Board key = SHA-256 of (cards, dealer, vul, scoring,
  auction). Table `explorer_report_boards(board_key, issue_number,
  created_at)`. The same board again within 7 days while that issue is open:
  no new issue; the note is added as a comment (same sanitizing, same rate
  limits) and the reporter gets the existing link. Flooding beyond that is
  the daily global cap. **Kill switch:** the route reads a flag file
  (`EXPLORER_REPORTS_OFF_FILE`, a path) on every request; `touch` it and the
  explorer source answers 503 at once, no restart (an env var would need a
  full launchd `bootout`/`bootstrap`). Removing the token is the hard stop.
  Abusive issues: close and lock by hand; a blocklist of IP hashes can come
  later if needed.
- **Privacy and logs.** Logged: `explorer_report_filed` with issue number,
  bundle path, board key, payload sizes. Never logged: note, name, email, IP.
  Rate-limit state holds IPs in memory only (gone on restart, at most a day).
  Nothing stores an IP on disk; the dedup table holds no IP. The Cloudflare
  Tunnel log is Cloudflare's/Rick's existing log and unchanged. A short
  privacy line goes in docs/WEB.md and on the dialog.

## 4. Deployment (Rick's)

Classroom API (merging does not deploy it; its CLAUDE.md):

1. Create the PAT (above) and the `explorer-report` label in
   rusty-bidding-bot.
2. Add to the launchd plist's `EnvironmentVariables` (the canonical source):
   `EXPLORER_ISSUES_TOKEN`, `EXPLORER_API_KEY`, `EXPLORER_ALLOWED_ORIGINS`,
   `EXPLORER_REPORTS_OFF_FILE`; mirror in `.env` for dev.
3. In the live checkout after merging: `cargo build --release` in
   `bridge-classroom-api`, then `launchctl bootout` and `launchctl bootstrap`
   of `com.bridgeclassroom.api` (a `kickstart -k` would not pick up the new
   env vars). The SQLite tables come from the migration at start.
4. Check: a preflight `OPTIONS` from the explorer origin answers with that
   origin; then one real report from the live page by Rick, closed after.

Explorer: merging to main deploys through `.github/workflows/pages.yml`
(Cloudflare Pages project `rusty-bidding-bot`, mounted by the
bridge-craftwork.com router). The button ships hidden behind `?report=1`
until the API is live, then a one-line change turns it on.

## 5. Estimate and order (Claude hours)

| Order | Part | Estimate |
|---|---|---|
| 1 | Save-board button (rbb, in progress, stays the first PR) | as planned |
| 2 | Classroom API: source routing, explorer body, validation, sanitizer, route CORS and body limit, rate limits, dedup and contact tables, kill switch, tests | 4-5 h |
| 3 | Explorer: dialog, sink, vendored screenshot, `?report=1` flag, Node tests, docs/WEB.md section | 2-3 h |
| 4 | Rick deploys the API (section 4); one live report; button on | 0.5 h of Claude for the runbook and checks |

Total about 7-9 Claude hours. Part 2 can start once this note is approved;
part 3 needs part 1 merged (it calls `boardSnapshot()`).

## 6. Open questions for Rick

1. **Whose name is on the issues?** A PAT is the issue author, so with
   Rick's PAT every report reads "opened by Rick" and GitHub sends Rick no
   notification for it. *Recommend:* Rick's PAT now, the body opening with
   "Filed from the Auction Explorer by a visitor", Rick watching the label;
   a machine user or GitHub App if volume grows.
2. **Is the private artifacts repo the right home?** Its collaborators
   (David included, if he is one) would see explorer bundles and could not
   see the emails (those are in SQLite). *Recommend:* yes, under `explorer/`;
   a separate private repo only if Rick wants Classroom and Rusty kept apart.
3. **Screenshot default.** *Recommend:* on, with the checkbox; the board JSON
   already reproduces the view, so drop it if size or flakiness bites.
4. **Daily cap of 50 explorer issues.** *Recommend:* 50 for the launch, 20 if
   spam appears.
5. **Bid-a-deal page (`index.html`) too?** It has deals and BBA auctions, so
   reports there are richer. *Recommend:* explorer first, the same dialog on
   `index.html` right after, as its own small PR.
6. **Email retention.** *Recommend:* one year, or on request.
