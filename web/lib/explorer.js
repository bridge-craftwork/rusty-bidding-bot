// The auction explorer's logic without a DOM: legal calls, the link
// (query string) and the flags a call's meaning carries. Shared by
// explorer/explorer.js and the Node tests (web/scripts/test.mjs).

import { SEATS, normCall, auctionComplete } from './deal.js'

export const STRAINS = ['C', 'D', 'H', 'S', 'NT']
export const FIELDS = ['ns', 'ew', 'dealer', 'vul', 'scoring']
export const DEFAULTS = { ns: '21GF-DEFAULT', ew: '21GF-GIB', dealer: 'N', vul: 'None', scoring: 'MP' }

/** `Pass` becomes `P`, `1NT` `1N`: GIB's short calls, for the link. */
export const short = (c) => (c === 'Pass' ? 'P' : c.replace('NT', 'N'))

export const seatOf = (dealer, i) => SEATS[(SEATS.indexOf(dealer) + i) % 4]
export const sideOf = (seat) => (seat === 'N' || seat === 'S' ? 'ns' : 'ew')

/**
 * The state a link (a query string, or the old `#...` fragment) describes.
 * A field the link leaves out comes from `base` (the defaults, or this
 * browser's remembered choices: the URL always wins).
 */
export function parseLink(search, hash = '', base = DEFAULTS) {
  let q = new URLSearchParams(String(search).replace(/^\?/, ''))
  // Links written before the query string kept the same fields in the fragment.
  if (![...q.keys()].length && hash.length > 1) q = new URLSearchParams(hash.replace(/^#/, ''))
  const state = { ...DEFAULTS, ...base }
  for (const k of FIELDS) if (q.get(k)) state[k] = q.get(k)
  state.ewpass = q.get('ewpass') === '1'
  // The two are exclusive (both would pass every call): E/W wins.
  state.nspass = !state.ewpass && q.get('nspass') === '1'
  state.calls = (q.get('auction') ?? '').split(/[\s,-]+/).filter(Boolean).map(normCall)
  return state
}

/**
 * The query string (with the `?`, or empty) for a state. A field left out
 * is one that is the default both here and in `fallback` (what a browser
 * with these remembered choices would use), so the link reproduces the view.
 * An uploaded card is named (`upload:<name>`): it loads where it is stored.
 */
export function linkQuery(state, fallback = DEFAULTS) {
  const q = new URLSearchParams()
  for (const k of FIELDS) {
    if (state[k] !== DEFAULTS[k] || (fallback[k] ?? DEFAULTS[k]) !== DEFAULTS[k]) q.set(k, state[k])
  }
  if (state.ewpass) q.set('ewpass', '1')
  else if (state.nspass) q.set('nspass', '1')
  if (state.calls.length) q.set('auction', state.calls.map(short).join('-'))
  const s = q.toString()
  return s ? '?' + s : ''
}

// ── Auto-passes: click one side's auction only ──────────────────────

/** The side whose calls are passed for the person: 'ew', 'ns' or null. */
export const autoSide = (state) => (state.ewpass ? 'ew' : state.nspass ? 'ns' : null)

/** Pass for the auto side while it is to call (and the auction is not over). */
export function fillPasses(dealer, calls, auto) {
  const out = [...calls]
  while (auto && !auctionComplete(out) && sideOf(seatOf(dealer, out.length)) === auto) out.push('Pass')
  return out
}

/** `call` by the next seat, then the auto side's passes. */
export const pushCall = (dealer, calls, call, auto) => fillPasses(dealer, [...calls, call], auto)

/** The first `n` calls, then the auto side's passes (a breadcrumb's click). */
export const truncateTo = (dealer, calls, n, auto) => fillPasses(dealer, calls.slice(0, n), auto)

/** Indexes of the calls the person made (not auto-passes). */
export function humanIndexes(dealer, calls, auto) {
  return calls.map((_, i) => i).filter((i) => sideOf(seatOf(dealer, i)) !== auto)
}

/** Back to before the last call the person made, skipping the auto-passes. */
export function stepBack(dealer, calls, auto) {
  const h = humanIndexes(dealer, calls, auto)
  return fillPasses(dealer, h.length ? calls.slice(0, h[h.length - 1]) : [], auto)
}

/** Every legal call after `calls`: Pass, X or XX when allowed, every higher bid. */
export function legalCalls(dealer, calls) {
  const next = sideOf(seatOf(dealer, calls.length))
  let lastBid = -1
  let lastAct = null
  for (let i = calls.length - 1; i >= 0; i--) {
    if (calls[i] !== 'Pass' && lastAct == null) lastAct = { call: calls[i], side: sideOf(seatOf(dealer, i)) }
    if (/^[1-7]/.test(calls[i])) {
      lastBid = (+calls[i][0] - 1) * 5 + STRAINS.indexOf(calls[i].slice(1))
      break
    }
  }
  const out = ['Pass']
  if (lastAct && lastAct.side !== next && /^[1-7]/.test(lastAct.call)) out.push('X')
  if (lastAct && lastAct.side !== next && lastAct.call === 'X') out.push('XX')
  for (let r = lastBid + 1; r < 35; r++) out.push(`${Math.floor(r / 5) + 1}${STRAINS[r % 5]}`)
  return out
}

/**
 * What a call's step says about itself: alert / announce, artificial, and
 * forcing. Forcing comes from the engine's structured fields (`forcing`:
 * round / game / null, from the rule's `sets forcing`; `forcing_flags`: the
 * standard's F1, FG, INV, S/O), shown as chips. A call with no forcing
 * information has none: non-forcing is never inferred. An engine without the
 * fields (older than the structured `forcing`) falls back to the announcement's words.
 */
export function flagsOf(step) {
  if (!step) return { alert: null, announce: null, artificial: false, forcing: null, forcingFlags: [], slamTry: false }
  let forcing = null
  let forcingFlags = []
  if (Array.isArray(step.forcing_flags)) {
    forcing = step.forcing ?? null
    forcingFlags = step.forcing_flags
  } else {
    const text = `${step.announcement ?? ''} ${step.explanation ?? ''}`.toLowerCase()
    if (/\bgame[- ]forcing\b|\bforcing to game\b/.test(text)) forcing = 'game'
    else if (/\bforcing\b/.test(text) && !/\bnot forcing\b|\bnon-forcing\b|\bnonforcing\b/.test(text)) forcing = 'round'
    forcingFlags = forcing === 'game' ? ['FG'] : forcing ? ['F1'] : []
  }
  return {
    alert: step.alert?.kind === 'alert' ? true : null,
    announce: step.alert?.kind === 'announce' ? (step.alert.text || 'announce') : null,
    artificial: !!step.artificial,
    forcing,
    forcingFlags,
    slamTry: step.slam_try === true,
  }
}

/** The labels for a call made inside a game force, in one place (Rick may rename them). */
export const GF_LABELS = { forcing: 'Forcing', gf: 'GF' }

/** The lowest level of a game (or higher) bid in a strain: 3NT, 4 of a major, 5 of a minor; any slam. */
export function isGameBid(call) {
  const m = /^([1-7])(NT?|[CDHS])$/.exec(call)
  if (!m) return false
  const level = +m[1]
  return level >= 6 || level >= (m[2][0] === 'N' ? 3 : 'HS'.includes(m[2]) ? 4 : 5)
}

/**
 * The display of a call from the auction state, not from its rule: when the
 * caller's side is in a game force (the step's `forcing_before` is "game"),
 * every bid below game gets the Forcing and GF badges (`gf`). Game and slam
 * bids, passes, doubles and redoubles get nothing.
 * Null when the state is not a game force or the engine does not say.
 */
export function gameForceOf(call, step) {
  if (step?.forcing_before !== 'game') return null
  return /^[1-7]/.test(call) && !isGameBid(call) ? { gf: true } : null
}

/** The rule as `module  file:line`, or null. */
export function ruleText(step) {
  const r = step?.rule
  return r ? `${r.file.replace(/^.*conventions\//, '')}:${r.line}` : null
}

/**
 * What `call` (the last of `calls`) means: the WASM `meaning` of the whole
 * auction, cached per engine, board and auction in `cache` (a Map), so a
 * tooltip over a past call and the next-call list, or going back and forth,
 * ask the engine once. `rbb` is the WASM module, `engine` its engine id.
 */
export function callMeaning(rbb, engine, state, calls, cache = new Map()) {
  const key = [engine, state.dealer, state.vul, state.scoring, calls.join(' ')].join('|')
  let r = cache.get(key)
  if (!r) {
    const j = JSON.parse(rbb.meaning(JSON.stringify({ engine, dealer: state.dealer, vul: state.vul, scoring: state.scoring, auction: calls.join(' ') })))
    const step = j.ok ? j.step : null
    const known = !!j.ok && !!j.known
    r = { call: calls[calls.length - 1], known, step, flags: { ...flagsOf(known ? step : null), gameForce: gameForceOf(calls[calls.length - 1], step) }, rule: known ? ruleText(step) : null }
    cache.set(key, r)
  }
  return r
}

/** The next-call table: every legal call with the meaning of the auction extended by it. */
export function nextCalls(rbb, engine, state, cache = new Map()) {
  return legalCalls(state.dealer, state.calls).map((call) => callMeaning(rbb, engine, state, [...state.calls, call], cache))
}

// ── Remembered cards and choices (localStorage, every access guarded) ──

export const CARDS_KEY = 'rbb.explorer.cards'
export const PREFS_KEY = 'rbb.explorer.prefs'
export const MAX_CARDS = 10

/** The page's `localStorage`, or null where reading it throws (blocked, private, absent). */
export function browserStorage() {
  try { return globalThis.localStorage ?? null } catch { return null }
}

function readJson(storage, key, fallback) {
  try {
    const v = JSON.parse(storage?.getItem(key) ?? 'null')
    return v ?? fallback
  } catch { return fallback }
}

function writeJson(storage, key, value) {
  try { storage.setItem(key, JSON.stringify(value)); return true } catch { return false }
}

/** A short content hash (FNV-1a, hex): the same card text hashes the same. */
export function hashText(text) {
  let h = 0x811c9dc5
  for (let i = 0; i < text.length; i++) { h ^= text.charCodeAt(i); h = Math.imul(h, 0x01000193) >>> 0 }
  return h.toString(16).padStart(8, '0')
}

/** The stored cards, newest first: `[{name, hash, spec}]`. */
export function loadCards(storage) {
  const v = readJson(storage, CARDS_KEY, [])
  return Array.isArray(v) ? v.filter((c) => c && typeof c.name === 'string' && c.spec) : []
}

/** Store an uploaded card (`spec`: `{json|bbsa, name}`): newest first, one per name, the last MAX_CARDS kept. */
export function saveCard(storage, spec) {
  const entry = { name: spec.name, hash: hashText(JSON.stringify(spec)), spec }
  const list = [entry, ...loadCards(storage).filter((c) => c.name !== spec.name)].slice(0, MAX_CARDS)
  writeJson(storage, CARDS_KEY, list)
  return list
}

export function removeCard(storage, name) {
  const list = loadCards(storage).filter((c) => c.name !== name)
  writeJson(storage, CARDS_KEY, list)
  return list
}

/** The last choices of cards, dealer, vulnerability and scoring: `{}` when none or no storage. */
export function loadPrefs(storage) {
  const v = readJson(storage, PREFS_KEY, {})
  const out = {}
  if (v && typeof v === 'object') for (const k of FIELDS) if (typeof v[k] === 'string') out[k] = v[k]
  return out
}

export function savePrefs(storage, state) {
  const v = {}
  for (const k of FIELDS) v[k] = state[k]
  return writeJson(storage, PREFS_KEY, v)
}

/**
 * A JSON card file as the engine's card spec, plus the importer's notes.
 * Only the editor's own JSON (its export, or bare card_data) goes to the
 * engine as it is. Any other shape (Bridgodex's `{settings: {...}}` export,
 * BBO's, BridgeWinners') is read by convention-card's importer first, which
 * writes it in the card vocabulary; handed over raw, the engine finds no card
 * field in it and reads nothing. `importer` is the vendored importCard.js
 * (`{detectFormat, importCard}`).
 */
export async function jsonCardSpec(text, name, importer) {
  const j = JSON.parse(text)
  const format = importer.detectFormat(j)
  if (format == null || format === 'card') {
    return { spec: { json: j, name: j.name || j.card_data?.metadata?.name || j.metadata?.name || name }, diags: [] }
  }
  const card = await importer.importCard(j, { from: format, name })
  const cardName = card.name || name
  const n = card.recognised?.length
  const diags = [{ severity: 'info', message: `Read as ${format === 'bridgeodex' ? "Bridgodex's" : format.toUpperCase()} card JSON${n ? `; ${n} convention${n === 1 ? '' : 's'} recognised by name` : ''}.` }]
  return { spec: { json: { name: cardName, card_data: card.card_data }, name: cardName }, diags }
}

/** The name of an uploaded-card value (`upload:<name>`), or null. */
export const uploadName = (v) => (v.startsWith('upload:') ? v.slice(7) : null)

// ── Viewer preferences that stay out of the link ──

export const VIEW_KEY = 'rbb.explorer.view'

export const MEANING_MODES = ['new', 'hand', 'both']

/** `{showRule, meaning}`: the rule line is off unless turned on; `meaning` is new / hand / both, default both. */
export function loadView(storage) {
  const v = readJson(storage, VIEW_KEY, {})
  return { showRule: !!(v && v.showRule), meaning: MEANING_MODES.includes(v?.meaning) ? v.meaning : 'both' }
}

export function saveView(storage, view) {
  return writeJson(storage, VIEW_KEY, { showRule: !!view.showRule, meaning: MEANING_MODES.includes(view.meaning) ? view.meaning : 'both' })
}

export const SUIT_GLYPH = { S: '\u2660', H: '\u2665', D: '\u2666', C: '\u2663' }

/** The standard's suit markers (`!S`) as symbols. */
export const symbolize = (text) => String(text ?? '').replace(/!([SHDC])/g, (_, k) => SUIT_GLYPH[k])

/**
 * What to show for a call's meaning in a mode: `text` (the call's own text:
 * new information) and `hand` (the whole hand after the call: the six ranges
 * and the flags, each marked `changed` when this call changed it), both read
 * from the step's `standard`, never worked out here. `new`: text only; `hand`:
 * the hand (the text only when the engine sent no `standard`); `both`: both.
 */
export function meaningLines(r, mode = 'both') {
  const text = r.known ? (r.step?.announcement || r.step?.explanation || '') : 'No meaning in this system'
  const std = r.step?.standard
  if (mode === 'new' || !std) return { text, hand: null }
  const keys = std.keys.map((k) => ({ key: k.key, label: SUIT_GLYPH[k.key] ?? k.key, value: k.value, changed: !!k.changed }))
  // NAT (natural) is the default and clutters the chips (Rick, 2026-12-14); the engine's standard line keeps it.
  const flags = std.flags.filter((f) => f.flag !== 'NAT').map((f) => ({ flag: f.flag, changed: !!f.changed }))
  const plain = [...keys.map((k) => (SUIT_GLYPH[k.key] ? `${k.label}${k.value}` : `${k.label} ${k.value}`)), ...flags.map((f) => f.flag)].join(' ')
  return { text: mode === 'hand' ? null : text, hand: { keys, flags, plain } }
}

/** The rule line under a meaning (`module file:line`), or null: hidden unless `showRule`. */
export function ruleLine(r, showRule) {
  if (!showRule || !r?.rule) return null
  return `${r.step?.rule?.module ? r.step.rule.module + ' ' : ''}${r.rule}`
}
