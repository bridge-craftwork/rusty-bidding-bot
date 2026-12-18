# Explorer bug reports (design, for Rick's go)

Status: revised 2026-12-17 after Rick's ruling on PR #227. Nothing is built.

**Ruling (Rick, 12-17).** The Auction Explorer (`web/explorer.html`) reuses
Bridge-Classroom's report flow exactly as it is: `POST /api/bug-report` files
the issue, with the reporter's name and email, in the private repo
`bridge-classroom-bug-artifacts`, and commits the bundle (context.json,
fixture.json, screenshot.jpg) beside it. "This is why the repo is private."
There is no public rusty-bidding-bot issue, no email table and no separate key.

## Summary

- **Server code: none.** `bridge-classroom-api/src/routes/bug_reports.rs`
  already takes a generic `context` and `fixture`. It renders
  `context.board` and the cards, and labels issues by `env.app`,
  `env.engine` and `env.phase`.
- **Server config: one env var.** Add the Explorer's two origins to
  `ALLOWED_ORIGINS` in the API's launchd plist, then do a full launchd
  reload (below).
- **Explorer: one dialog and a payload mapper**, about 2 Claude hours with
  tests.

## 1. The payload

The page sends what Classroom's `sinks/githubSink.js` sends, with the same
field names and the same `x-api-key` header.

| Request field | From the Explorer |
|---|---|
| `note` | the note box (required; the server returns 400 when it is empty) |
| `kind` | `"bug"` (a "feature request" toggle can come later) |
| `reporter_name` | the name box, or `null` |
| `contact_email` | the email box, or `null` (it goes in the private issue body only) |
| `screenshot_base64` | a JPEG, without the `data:` prefix, or `null` |
| `screenshot_boxes_base64` | omitted (it is for Classroom's grid layouts) |
| `fixture` | `boardSnapshot()` unchanged: the whole `rusty-board/1` object, committed as `fixture.json` |
| `context` | built from the snapshot, as below; committed as `context.json` and rendered in the issue |

`context`, field by field (the server's reader is in brackets):

- `note`: the note again (Classroom does the same).
- `env` [`env_rows`, `build_labels`]:
  - `app: "auction-explorer"`, which gives the label `app:auction-explorer`;
  - `engine: "rusty"`, which gives `engine:rusty`;
  - `route: location.pathname + location.search`;
  - `version`: the snapshot's rbb version;
  - `commit`: its pack source commit;
  - `browser`;
  - `viewport: {w, h, dpr}`;
  - `language`;
  - `timestamp`.
  - Any other scalar is shown in the issue's table automatically.
- `board` [`build_board_section`]:
  - `auction`: the snapshot's calls joined with spaces, e.g.
    `"1H Pass 2NT Pass"`. The section is rendered only when `deal` or
    `auction` is non-empty, so a report on the empty start position has no
    board section; the fixture still holds it.
  - `deal: null`, because the Explorer has no deal.
  - `dealer`, `scoring`.
  - `vulnerable`: the snapshot's vul, named as Classroom names it.
  - `source: "auction-explorer"`.
  - `calls[]`: from the snapshot's calls, each `{index, seat, call, by,
    meaning, alert}`. `rule` must be a **string**, which the server
    renders in code style: `"module file:line"`, built from the snapshot's
    rule object (an object would render as an empty cell).
- `table.bidder.cards` [read at that path, **not** at `context.cards`]:
  - `{ns: {name, kind}, ew: {name, kind}}`, where `kind` is `"stock"` or
    `"uploaded"`, and an uploaded card's name is its file name.
  - The full cards are in `fixture.json`.
- `identity: {name}` when a name is given, as Classroom puts it.

**Origins to allow.**
- `https://bridge-craftwork.com`: the router mounts the site at
  `/rusty-bidding-bot/`, so this is the page's origin.
- `https://rusty-bidding-bot.pages.dev`.
- Leave out `www.` unless the router serves it, and leave out preview
  deploys. For local testing, run a local API.

**The key.** The endpoint requires `x-api-key`, so the page sends
Classroom's existing `VITE_API_KEY`. That puts the key in rbb's public
repo, which does not matter: it is already in Classroom's public repo
(`.env.production`) and in its deployed bundle, and Classroom's
CLAUDE.md says plainly that it is not secret.

## 2. Server change: config only

- **Code:** none. The route, its body renderer, labels, email handling
  and bundle writes all work unchanged for this payload.
- **Config:** `ALLOWED_ORIGINS`, a comma-separated list read by
  `src/config.rs`, lines 137-144, and turned into the CORS layer by
  `build_cors_layer` in `src/main.rs`. Rick appends the two origins to
  `ALLOWED_ORIGINS` in the `EnvironmentVariables` of
  `~/Library/LaunchAgents/com.bridgeclassroom.api.plist`, mirrors the
  change in `.env`, and reloads:

  ```sh
  launchctl bootout   gui/$(id -u)/com.bridgeclassroom.api
  launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/com.bridgeclassroom.api.plist
  ```

  A `kickstart -k` is not enough: it keeps the cached environment. No
  rebuild is needed.
- **Check:** a preflight `OPTIONS` from `https://bridge-craftwork.com`
  must answer with that origin. Then Rick files one real report from the
  live page.
- **Side effect:** that list is the credentialed CORS branch, so these
  origins may make credentialed calls to every Classroom route. The
  session cookie is `SameSite=Lax`, so a fetch from bridge-craftwork.com
  (another site) never carries it. The risk is low and needs no change.

## 3. What the endpoint could reject or render badly

- **Request size: 2 MB** (axum's default for the `Json` extractor; the
  route sets no limit of its own). The base64 screenshot is about
  110-270 KB at JPEG 0.8, at most 1,600 px wide (the explorer is text on a
  plain background). The snapshot is usually tens of KB. With two exported
  cards and an uploaded card's raw content it can reach a few hundred KB.
  - Client guard: above 1.8 MB, drop `card_json` and `upload` from the
    fixture (the card names stay), then drop the screenshot. The dialog
    says what was left out.
  - Over the limit, the server answers 413 and the dialog says so.
- **Issue body: 65,536 characters.** The fixture never goes in the body,
  only `context` does. The calls table is about 300 characters a call
  unbounded, so a 30-call auction is about 9 KB. The client trims each
  meaning to 300 characters in `context` (the fixture keeps the full text).
- **Expected fields:** only `note` and `context` are required.
  - `fixture` may be anything.
  - `scrub_emails` removes `email` and `contact_email` keys from `context`
    only. The fixture is committed as sent, so the page must not put an
    email in it. The snapshot holds none.
- **Rendering:**
  - `cell()` escapes `|` and newlines in meanings.
  - A `rule` sent as an object renders empty, so it is sent as a string.
  - Card names render as `NS = <name> (stock)`.
  - The screenshot renders inline, because the issue and the image are in
    the same private repo.
- **Unavailable:** when the server has no `BUG_ARTIFACTS_TOKEN` it
  answers 503. The dialog then shows "reporting is off; use *Save board*".

## 4. Explorer side

- **The button.** "Report a problem" in the explorer's header nav. On
  click, the page first captures the screenshot, then opens a native
  `<dialog>` with:
  - note: required, 4,000 characters, with a counter;
  - name: optional, 60 characters;
  - email: optional;
  - "include a screenshot": checked by default;
  - a consent line: *"This sends your note, the auction and cards on
    screen, your browser and window size (and a screenshot if ticked) to
    the bridge-craftwork maintainers, filed privately. Your name and email
    are seen only by them."*
- **After sending:** on success, a "Report filed" confirmation. The issue
  link is private, so it is not shown as a link.
- **Port, not reuse.** The Explorer is plain ES modules (no Vue, no
  bundler), so `BeetleButton.vue` and `ReportDialog.vue` are rewritten as
  about 120 lines of `<dialog>` code. Ported almost verbatim:
  - `fileGithubIssue` and `blobToBase64` from `sinks/githubSink.js`;
  - `captureScreenshot` from `screenshot.js`, without Classroom's capture
    CSS;
  - `detectBrowser` from `env.js`.
- **The screenshot library.** `modern-screenshot`, Classroom's choice
  (MIT). Vendored as one pinned ESM file in `web/vendor/`, as
  convention-card is, and imported only on click.
- **Where the code goes.** The mapping (snapshot to `context`) goes in
  `web/lib/report.js`, DOM-free so Node can test it.
- **Tests** (`web/scripts/test.mjs`, no network):
  - the mapper on a fixture snapshot, with golden `context` output: labels
    fields, `auction` string, `rule` as a string, cards at
    `table.bidder.cards`, meanings trimmed;
  - no `email` key anywhere in `context` or `fixture`;
  - the 1.8 MB guard drops card JSON, then the screenshot;
  - a stubbed `fetch` maps 200, 413, 503 and network errors to the
    dialog's messages;
  - `explorer.html` does not load the screenshot module until the button
    is pressed.

## 5. Estimate and order (Claude hours)

| Order | Part | Estimate |
|---|---|---|
| 1 | Save-board PR (in progress, stays first) | as planned |
| 2 | Explorer dialog, mapper, vendored screenshot, tests, docs/WEB.md paragraph | 2 h |
| 3 | Rick: `ALLOWED_ORIGINS` and a launchd reload; one live report | 0.25 h of Claude for the check |

The minimal path is about 2-2.5 Claude hours, with no Classroom PR. The
button ships hidden behind `?report=1` until the origins are live, so the
merge order does not matter.

## 6. Optional: hardening before the public launch

These protections apply to Classroom's endpoint as a whole, which is
already public (anyone with the public key can post today). They are not
specific to the Explorer. None is needed to ship the button.

- **Rate limits, per IP.** Read from `CF-Connecting-IP`: the API binds
  127.0.0.1 behind the Cloudflare Tunnel, so the header can be trusted.
  - A few reports per 10 minutes, and a daily cap across all IPs.
  - Kept in memory, never on disk.
- **Size caps.**
  - A route `DefaultBodyLimit` of about 1 MB.
  - Caps on the note, the name and each screenshot.
- **Spam guard.** A hidden honeypot field and a minimum time on the form.
  No third-party captcha.
- **Sanitizing.** The note is already shown only to the repo's
  collaborators, but an `@mention` in it still notifies the person named.
  Fencing the note, or neutralizing `@`, stops that.
- **Kill switch.** A flag file the route reads on every request, so `touch`
  turns reporting off without a restart. Today the only off switch is
  unsetting `BUG_ARTIFACTS_TOKEN` and reloading.
- **Estimate: about 2-3 Claude hours** in a Classroom PR with unit tests,
  plus a rebuild and restart by Rick. My earlier figure of 4-5 hours also
  covered source routing, a public-issue renderer and an email table, which
  the ruling removed.

## 7. Open questions for Rick

1. **Should the hardening (section 6) go in before the site is
   publicised?** Recommend yes, as one small Classroom PR, since publicity
   raises the traffic on an endpoint that is already open. The Explorer
   button does not wait for it.
2. **Is `www.bridge-craftwork.com` served too?** If the router answers
   there, add it to `ALLOWED_ORIGINS`. Recommend checking the router
   config when editing the plist.
3. **Who triages `app:auction-explorer` issues in the artifacts repo?**
   Recommend Rick, watching the label. Rusty fixes still land as rbb PRs
   that cite the private issue number.
