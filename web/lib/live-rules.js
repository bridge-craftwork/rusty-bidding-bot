// Rusty's rules, live: the page bids with the newest PUBLISHED rules (the
// convention pack's snapshot from bridge-common-conventions, served by GitHub
// Pages), so a rule change needs no new build of this site. The engine carries
// a copy of the rules it was built with; the page uses it when the published
// ones cannot be had, did not pass their check, are in a rule language the
// engine does not read, or were refused by the engine.
//
// The same scheme as Bridge-Classroom's rbbPack.js / rbbDispatch.js:
// manifest.json says which rules these are (rules number, source commit, rule
// language) and the hash of pack.json, which is checked (one fresh retry: the
// two files are published together, a cache may serve one from before the
// other). One fetch per page load, shared; at most `timeoutMs` of waiting.
//
// Rules.createEngine(request) is the one way the page makes an engine: it
// hands the published pack to the WASM `createEngine`, later calls use the
// engine handle it returns (so the pack is parsed once per engine).

export const PACK_BASE = 'https://bridge-craftwork.github.io/bridge-common-conventions/'
export const TIMEOUT_MS = 5000

/** Why the built-in rules are in use, in plain words. */
export const REASONS = {
  unreachable: 'the published rules could not be reached',
  timeout: 'the published rules took too long to arrive',
  hash: 'the published rules did not pass their check',
  language: 'the published rules need a newer engine than this page has',
  rejected: 'the engine could not use the published rules',
  none: 'this page was not asked to look for published rules',
}

class RulesError extends Error {
  constructor(kind, detail) {
    super(detail || REASONS[kind])
    this.kind = kind
  }
}

async function sha256Hex(text, subtle) {
  const digest = await subtle.digest('SHA-256', new TextEncoder().encode(text))
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, '0')).join('')
}

async function get(fetchFn, url, init) {
  let resp
  try {
    resp = await fetchFn(url, init)
  } catch (e) {
    if (e instanceof RulesError) throw e
    throw new RulesError('unreachable', `${url}: ${e?.message ?? e}`)
  }
  if (!resp.ok) throw new RulesError('unreachable', `${url}: HTTP ${resp.status}`)
  return resp
}

/**
 * Fetch the published snapshot: `{text, rules_number, source_commit, language}`
 * (pack.json as text, what the engine's `pack` field takes). Rejects with a
 * RulesError (`kind`: unreachable, timeout, hash) when it can't be had.
 */
export async function fetchPublishedPack({ fetchFn = globalThis.fetch?.bind(globalThis), base = PACK_BASE, subtle = globalThis.crypto?.subtle, timeoutMs = TIMEOUT_MS } = {}) {
  if (!fetchFn) throw new RulesError('unreachable', 'no fetch here')
  const ac = new AbortController()
  let timer
  const deadline = new Promise((_, reject) => {
    timer = setTimeout(() => { ac.abort(); reject(new RulesError('timeout')) }, timeoutMs)
  })
  const work = async () => {
    let last = null
    for (const cache of ['no-cache', 'reload']) {
      const init = { cache, signal: ac.signal }
      const manifest = await (await get(fetchFn, `${base}manifest.json`, init)).json()
      const text = await (await get(fetchFn, `${base}pack.json?n=${manifest.rules_number}`, init)).text()
      if (manifest.pack_sha256 && subtle && (await sha256Hex(text, subtle)) !== manifest.pack_sha256) {
        last = new RulesError('hash', `pack.json is not the snapshot manifest.json names (rules number ${manifest.rules_number})`)
        continue
      }
      return { text, rules_number: manifest.rules_number ?? null, source_commit: manifest.source_commit ?? null, language: manifest.rule_language_version ?? null }
    }
    throw last
  }
  try {
    return await Promise.race([work(), deadline])
  } catch (e) {
    if (e instanceof RulesError) throw e
    throw new RulesError(ac.signal.aborted ? 'timeout' : 'unreachable', e?.message)
  } finally {
    clearTimeout(timer)
  }
}

// The rules number in a built-in rules id (`51-728f03101b723d6a`).
const numberOf = (rulesId) => {
  const m = /^(\d+)-/.exec(String(rulesId || ''))
  return m ? Number(m[1]) : null
}

function runEngine(rbb, req) {
  try {
    return JSON.parse(rbb.createEngine(JSON.stringify(req)))
  } catch (e) {
    return { ok: false, diagnostics: [{ severity: 'error', message: `createEngine: ${e?.message ?? e}` }] }
  }
}

/**
 * The rules one page bids with. `rbb` is the initialised WASM module;
 * `load` () => Promise<published pack>, or null for built-in rules only.
 */
export class Rules {
  constructor(rbb, { load = null } = {}) {
    this.rbb = rbb
    this.load = load
    this.engineInfo = JSON.parse(rbb.info())
    this.pack = null // the published pack in use, or null
    this.state = load ? 'loading' : 'settled'
    this.reasonKind = load ? null : 'none'
    this.detail = null
    this._ready = null
    this.engineRulesId = null // set by the first engine made
  }

  /** Resolves (never rejects) once it is settled which rules are in use. */
  ready() {
    this._ready ??= (async () => {
      if (this.load) {
        try {
          const pack = await this.load()
          const reads = this.engineInfo.language
          if (pack.language != null && reads != null && pack.language > reads) {
            this.fallback('language', `the published rules are in rule language ${pack.language}; this engine reads ${reads}`)
          } else {
            this.pack = pack
          }
        } catch (e) {
          this.fallback(e?.kind ?? 'unreachable', e?.message)
        }
      }
      this.state = 'settled'
      return this
    })()
    return this._ready
  }

  fallback(kind, detail) {
    this.pack = null
    this.reasonKind = kind
    this.detail = detail ?? null
    console.info(`[rusty] bidding with the built-in rules: ${REASONS[kind] ?? kind}${detail ? ` (${detail})` : ''}`)
  }

  get source() { return this.pack ? 'published' : 'built-in' }

  /**
   * The stock card names of the rules in use: the published pack's own
   * (`stock_cards` of its snapshot, played ahead of the engine's built-in
   * copies), then the built-in ones it lacks; the built-in names when no
   * pack is in use. An engine from before the pack carried cards ignores
   * the request and answers with its own list, which is then right.
   */
  stockCards() {
    const builtIn = this.engineInfo.stock_cards ?? []
    if (!this.pack) return builtIn
    if (this._packStock?.text !== this.pack.text) {
      let names = null
      try {
        names = JSON.parse(this.rbb.info(JSON.stringify({ pack: this.pack.text }))).stock_cards ?? null
      } catch { /* the built-in names */ }
      this._packStock = { text: this.pack.text, names: names ?? builtIn }
    }
    return this._packStock.names
  }

  /** What is in use now, for the page, saved boards and bug reports. */
  describe() {
    const live = !!this.pack
    const number = live ? this.pack.rules_number : numberOf(this.engineInfo.rules_id)
    const reason = live ? null : this.state === 'loading' ? 'still looking for the published rules' : (REASONS[this.reasonKind] ?? null)
    const hash = this.engineRulesId ?? (live ? null : String(this.engineInfo.rules_id ?? '').replace(/^\d+-/, '') || null)
    const where = live ? 'live' : 'built-in'
    return {
      source: this.source,
      number,
      commit: live ? this.pack.source_commit : null,
      rules_id: hash && number != null ? `${number}-${hash}` : hash,
      reason,
      detail: this.detail,
      text: `${number ?? 'unknown'}, ${where}${live ? ' (the newest published rules)' : reason ? ` (${reason})` : ''}`,
    }
  }

  /**
   * The WASM createEngine under these rules: `{ok, engine, ns, ew, diagnostics}`.
   * A published pack the engine rejects is dropped for good, and the engine is
   * made once more with the built-in rules.
   */
  async createEngine(req) {
    await this.ready()
    let r
    if (this.pack) {
      r = runEngine(this.rbb, { ...req, pack: this.pack.text })
      if (r.ok) {
        this.engineRulesId = r.rules_id ?? null
        return r
      }
      const b = runEngine(this.rbb, req)
      if (!b.ok) return r // the request itself is bad; the rules are not to blame
      this.fallback('rejected', (r.diagnostics ?? []).find((d) => d.severity === 'error')?.message)
      r = b
    } else {
      r = runEngine(this.rbb, req)
    }
    if (r.ok) this.engineRulesId = r.rules_id ?? this.engineRulesId
    return r
  }

  /** Diagnostics for the page: why the built-in rules are in use (never an error). */
  diagnostics() {
    if (this.state !== 'settled' || this.source === 'published' || this.reasonKind === 'none') return []
    const severity = this.reasonKind === 'hash' || this.reasonKind === 'rejected' ? 'warning' : 'info'
    return [{ severity, message: `Bidding with the built-in rules (${this.describe().number}): ${REASONS[this.reasonKind] ?? 'the published rules are not in use'}.` }]
  }
}

let shared = null

/** The page's rules: one fetch per page load, shared by everything on it. Awaited, it is settled. */
export async function sharedRules(rbb, opts = {}) {
  shared ??= new Rules(rbb, { load: () => fetchPublishedPack(opts) })
  await shared.ready()
  return shared
}
