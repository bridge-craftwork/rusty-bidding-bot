// "Report a problem": the payload of Bridge-Classroom's bug-report endpoint
// (POST /api/bug-report, which files a private issue and commits the bundle
// context.json, fixture.json and screenshot.jpg), built from a saved board
// (lib/board.js). DOM-free and testable in Node; the dialog is
// lib/report-dialog.js. Design: PR #227; docs/WEB.md, "Report a problem".

/** Classroom's API and its public key (it is in Classroom's public repo and deployed bundle: not a secret). */
export const API_BASE = 'https://api.bridge-classroom.com/api'
export const API_KEY = '8a3ccc23767bdcbe6bb1709dfe3f20194dc0b8b4874939244e802dc71a21a568'

/** The server's request limit is 2 MB; stay under it. */
export const MAX_BYTES = 1_800_000
export const NOTE_MAX = 4000
export const NAME_MAX = 60
export const MEANING_MAX = 300

/**
 * The API base for a page: Classroom's, or, for testing, `?report_api=<url>`
 * when that is on this machine (127.0.0.1, localhost or [::1]); any other
 * value is ignored, so a link cannot send a report (or the key) elsewhere.
 */
export function apiBaseFrom(search = '') {
  const v = new URLSearchParams(search).get('report_api')
  if (v) {
    try {
      const u = new URL(v)
      if (['127.0.0.1', 'localhost', '[::1]'].includes(u.hostname) && /^https?:$/.test(u.protocol)) return v.replace(/\/+$/, '')
    } catch { /* not a URL */ }
  }
  return API_BASE
}

/** A browser name and major version from navigator (Classroom's detectBrowser). */
export function detectBrowser(nav = globalThis.navigator) {
  const brands = nav?.userAgentData?.brands
  if (Array.isArray(brands) && brands.length) {
    const real = brands.find((b) => b && !/not.?[a/].?brand/i.test(b.brand))
    if (real) return `${real.brand} ${real.version}`
  }
  const ua = nav?.userAgent || ''
  const tests = [
    [/Edg\/(\d+)/, 'Edge'], [/OPR\/(\d+)/, 'Opera'], [/Firefox\/(\d+)/, 'Firefox'], [/CriOS\/(\d+)/, 'Chrome (iOS)'],
    [/Chrome\/(\d+)/, 'Chrome'], [/Version\/(\d+)[.\d]* Mobile.*Safari/, 'Safari (iOS)'], [/Version\/(\d+)[.\d]* Safari/, 'Safari'],
  ]
  for (const [re, name] of tests) {
    const m = ua.match(re)
    if (m) return `${name} ${m[1]}`
  }
  return null
}

const trim = (s, n) => (typeof s === 'string' && s.length > n ? `${s.slice(0, n - 1)}…` : s ?? null)

/** `module file:line` for a rule object (the server renders a string in code style; an object renders empty). */
export const ruleString = (r) => (r ? `${r.module ? `${r.module} ` : ''}${String(r.file ?? '').replace(/^.*conventions\//, '')}:${r.line}` : null)

/**
 * The report's `context` (context.json, rendered in the issue) from a board
 * snapshot. `page` is "explorer" or "bid-a-deal"; `env` carries what the
 * browser says (`route`, `browser`, `viewport`, `language`, `timestamp`). The
 * email is never in it.
 */
export function reportContext(snap, { note, name = null, page, env = {}, kind = 'bug', isPublic = false }) {
  const calls = snap.auction.calls
  const b = snap.board
  const context = {
    note,
    kind,
    // What the server reads to honour the checkbox: `public` asks for the public issue (only where the server maps env.app to a repo).
    report: { public: !!isPublic, kind },
    env: {
      app: 'auction-explorer',
      engine: 'rusty',
      page,
      route: env.route ?? null,
      version: snap.rbb.version,
      commit: snap.rbb.pack_source_commit,
      rules: snap.rbb.rules_number,
      browser: env.browser ?? null,
      viewport: env.viewport ?? null,
      language: env.language ?? null,
      timestamp: env.timestamp ?? snap.saved_at,
    },
    board: {
      auction: calls.map((c) => c.call).join(' '),
      deal: b.deal ?? null,
      dealer: b.dealer,
      vulnerable: b.vul,
      scoring: b.scoring,
      source: b.scenario ?? (page === 'explorer' ? 'auction-explorer' : page),
      board: b.board ?? null,
      contract: snap.auction.contract ?? null,
      declarer: snap.auction.declarer ?? null,
      calls: calls.map((c) => ({
        index: c.index,
        seat: c.seat,
        call: c.call,
        by: c.by,
        meaning: trim(c.meaning, MEANING_MAX),
        rule: ruleString(c.rule),
        alert: c.alert?.kind === 'alert' ? (c.alert.text || 'alert') : null,
        ...(c.alert?.kind === 'announce' ? { announce: c.alert.text ?? null } : {}),
      })),
    },
    table: { bidder: { cards: { ns: { name: snap.cards.ns.name, kind: snap.cards.ns.kind }, ew: { name: snap.cards.ew.name, kind: snap.cards.ew.kind } } } },
  }
  if (name) context.identity = { name }
  return context
}

const bytes = (o) => new TextEncoder().encode(JSON.stringify(o)).length

/**
 * The request body, within MAX_BYTES. Over it: the cards' JSON and uploaded
 * text leave the fixture first (their names stay), then the screenshot.
 * Returns `{body, left_out}`; `left_out` says what went, for the dialog.
 */
export function reportBody(snap, { note, name = null, email = null, page, env, screenshot = null, max = MAX_BYTES, kind = 'bug', isPublic = false }) {
  const left_out = []
  let fixture = snap
  const body = () => ({
    note,
    kind,
    context: reportContext(snap, { note, name, page, env, kind, isPublic }),
    fixture,
    screenshot_base64: screenshot,
    screenshot_boxes_base64: null,
    reporter_name: name || null,
    contact_email: email || null,
  })
  let b = body()
  if (bytes(b) > max) {
    fixture = { ...snap, cards: Object.fromEntries(Object.entries(snap.cards).map(([k, c]) => [k, { ...c, upload: null, card_json: null }])) }
    left_out.push('the cards\' JSON')
    b = body()
  }
  if (bytes(b) > max && screenshot) {
    screenshot = null
    left_out.push('the screenshot')
    b = body()
  }
  return { body: b, left_out }
}

/** What the dialog tells the person for a result of `sendReport`. */
export function reportMessage(r) {
  if (r.ok) return 'Report filed. Thank you.'
  if (r.status === 503 || r.reason === 'not_configured') return 'Reporting is off at the moment; use "Save board (JSON)" and send the file instead.'
  if (r.status === 413) return 'The report was too large for the server. Try without the screenshot, or use "Save board (JSON)".'
  if (r.status === 400) return `The server did not accept the report${r.text ? `: ${r.text}` : ''}.`
  if (r.status) return `The server answered ${r.status}${r.text ? `: ${r.text}` : ''}. Try again later, or use "Save board (JSON)".`
  return `Could not reach the server (${r.reason || 'network error'}). Try again later, or use "Save board (JSON)".`
}

/** POST the report; `{ok, status?, text?, reason?, issue_number?}`, never throws. */
export async function sendReport(body, { fetchImpl = (...a) => fetch(...a), apiBase = API_BASE } = {}) {
  try {
    const resp = await fetchImpl(`${apiBase}/bug-report`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', 'x-api-key': API_KEY },
      body: JSON.stringify(body),
    })
    if (resp.status === 503) return { ok: false, status: 503, reason: 'not_configured' }
    if (!resp.ok) return { ok: false, status: resp.status, text: (await resp.text().catch(() => '')).slice(0, 200) }
    const j = await resp.json().catch(() => ({}))
    return { ok: true, status: resp.status, issue_number: j.issue_number ?? null, public_issue_url: j.public_issue_url ?? null, public_issue_number: j.public_issue_number ?? null }
  } catch (e) {
    return { ok: false, reason: e?.message || 'network error' }
  }
}

/** The environment the page reports, from a window-like object. */
export function pageEnv(win = globalThis.window) {
  return {
    route: `${win.location.pathname}${win.location.search}`,
    browser: detectBrowser(win.navigator),
    viewport: { w: win.innerWidth, h: win.innerHeight, dpr: win.devicePixelRatio ?? 1 },
    language: win.navigator?.language ?? null,
    timestamp: new Date().toISOString(),
  }
}
