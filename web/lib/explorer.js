// The auction explorer's logic without a DOM: legal calls, the link
// (query string) and the flags a call's meaning carries. Shared by
// explorer/explorer.js and the Node tests (web/scripts/test.mjs).

import { SEATS, normCall } from './deal.js'

export const STRAINS = ['C', 'D', 'H', 'S', 'NT']
export const FIELDS = ['ns', 'ew', 'dealer', 'vul', 'scoring']
export const DEFAULTS = { ns: '21GF-DEFAULT', ew: '21GF-GIB', dealer: 'N', vul: 'None', scoring: 'MP' }

/** `Pass` becomes `P`, `1NT` `1N`: GIB's short calls, for the link. */
export const short = (c) => (c === 'Pass' ? 'P' : c.replace('NT', 'N'))

export const seatOf = (dealer, i) => SEATS[(SEATS.indexOf(dealer) + i) % 4]
export const sideOf = (seat) => (seat === 'N' || seat === 'S' ? 'ns' : 'ew')

/** The state a link (a query string, or the old `#...` fragment) describes. */
export function parseLink(search, hash = '') {
  let q = new URLSearchParams(String(search).replace(/^\?/, ''))
  // Links written before the query string kept the same fields in the fragment.
  if (![...q.keys()].length && hash.length > 1) q = new URLSearchParams(hash.replace(/^#/, ''))
  const state = { ...DEFAULTS }
  for (const k of FIELDS) if (q.get(k)) state[k] = q.get(k)
  state.calls = (q.get('auction') ?? '').split(/[\s,-]+/).filter(Boolean).map(normCall)
  return state
}

/** The query string (with the `?`, or empty) for a state; defaults and uploaded cards stay out. */
export function linkQuery(state) {
  const q = new URLSearchParams()
  for (const k of FIELDS) {
    if (!state[k].startsWith('upload:') && state[k] !== DEFAULTS[k]) q.set(k, state[k])
  }
  if (state.calls.length) q.set('auction', state.calls.map(short).join('-'))
  const s = q.toString()
  return s ? '?' + s : ''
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
 * forcing (`forcing`, `game forcing`; read from the announcement text, which
 * the engine words from the rule: `meaning` itself carries no forcing field).
 */
export function flagsOf(step) {
  if (!step) return { alert: null, announce: null, artificial: false, forcing: null }
  const text = `${step.announcement ?? ''} ${step.explanation ?? ''}`.toLowerCase()
  let forcing = null
  if (/\bgame[- ]forcing\b|\bforcing to game\b/.test(text)) forcing = 'game'
  else if (/\bforcing\b/.test(text) && !/\bnot forcing\b|\bnon-forcing\b|\bnonforcing\b/.test(text)) forcing = 'round'
  return {
    alert: step.alert?.kind === 'alert' ? true : null,
    announce: step.alert?.kind === 'announce' ? (step.alert.text || 'announce') : null,
    artificial: !!step.artificial,
    forcing,
  }
}

/** The rule as `module  file:line`, or null. */
export function ruleText(step) {
  const r = step?.rule
  return r ? `${r.file.replace(/^.*conventions\//, '')}:${r.line}` : null
}

/**
 * The next-call table: every legal call with the WASM `meaning` of the
 * auction extended by it. `rbb` is the WASM module (or anything with
 * `meaning(json)`), `engine` an engine id from `createEngine`.
 */
export function nextCalls(rbb, engine, state) {
  const base = { engine, dealer: state.dealer, vul: state.vul, scoring: state.scoring }
  return legalCalls(state.dealer, state.calls).map((call) => {
    const r = JSON.parse(rbb.meaning(JSON.stringify({ ...base, auction: [...state.calls, call].join(' ') })))
    const step = r.ok ? r.step : null
    const known = !!r.ok && !!r.known
    return { call, known, step, flags: flagsOf(known ? step : null), rule: known ? ruleText(step) : null }
  })
}
