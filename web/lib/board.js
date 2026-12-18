// The board snapshot: everything the auction explorer shows, as one plain JSON
// object ("rusty-board/1"), so a person can hand over a file instead of a
// screenshot. DOM-free and network-free: `buildBoardSnapshot` reads only what
// the page already has and what the WASM API gives, and returns a
// self-contained, serializable object (no functions, no live engine
// references: `JSON.parse(JSON.stringify(s))` equals `s`). The download is
// the page's business (`explorer/explorer.js`); the same object can later be
// a bug report's fixture.json unchanged.

import { callMeaning, sideOf, seatOf, autoSide, ruleText, uploadName } from './explorer.js'

export const BOARD_FORMAT = 'rusty-board/1'

/** `rusty-board-<scenario>-<board>.json`: the scenario made safe for a filename ("custom" for none), the board number when there is one. */
export function boardFilename(board) {
  const clean = (v) => String(v ?? '').normalize('NFKD').replace(/[^A-Za-z0-9._-]+/g, '_').replace(/^[._]+|[._]+$/g, '').slice(0, 60)
  const scenario = clean(board?.scenario) || 'custom'
  const n = clean(board?.board)
  return `rusty-board-${scenario}${n ? `-${n}` : ''}.json`
}

const parse = (text) => JSON.parse(text)
const plain = (v) => (v === undefined ? null : JSON.parse(JSON.stringify(v)))

/**
 * @param {object} rbb       the WASM module
 * @param {object} o
 * @param {number} o.engine  engine handle for state.ns / state.ew
 * @param {object} o.state   explorer state: ns, ew, dealer, vul, scoring, calls, ewpass, nspass
 * @param {Map}    o.uploads `upload:<name>` -> card spec (`{bbsa|json, name}`)
 * @param {object} [o.board] `{scenario, board, deal}` when the page has a deal (the explorer has none: null fields)
 * @param {object} [o.build] `{pack_source_commit, rules_number}` from the build, or null
 * @param {string} [o.url]   the page URL
 * @param {string} [o.now]   ISO timestamp (default: now)
 * @param {Array}  [o.set]   `path=value` overrides in force (none on the explorer)
 * @param {object} [o.bba]   BBA's corpus auction when the page shows it
 */
export function buildBoardSnapshot(rbb, o) {
  const { engine, state, uploads = new Map(), board = {}, build = null, url = null, set = [], bba = null } = o
  const info = parse(rbb.info())
  const dealer = state.dealer
  const auto = autoSide(state)
  const cache = new Map()
  const interp = parse(rbb.interpret(JSON.stringify({ engine, dealer, vul: state.vul, scoring: state.scoring, auction: state.calls.join(' ') })))

  const calls = state.calls.map((call, i) => {
    const seat = seatOf(dealer, i)
    const r = callMeaning(rbb, engine, state, state.calls.slice(0, i + 1), cache)
    const step = r.step
    return {
      index: i,
      seat,
      call,
      by: auto && sideOf(seat) === auto ? 'auto-pass' : 'user',
      known: r.known,
      rule: r.known && step?.rule ? { module: step.rule.module ?? null, file: step.rule.file ?? null, line: step.rule.line ?? null, text: ruleText(step) } : null,
      meaning: r.known ? (step?.announcement || step?.explanation || null) : null,
      explanation: r.known ? (step?.explanation ?? null) : null,
      alert: step?.alert ?? null,
      artificial: !!step?.artificial,
      forcing: r.flags?.forcing ?? null,
      forcing_flags: r.flags?.forcingFlags ?? [],
      slam_try: !!r.flags?.slamTry,
    }
  })

  const cards = {}
  for (const side of ['ns', 'ew']) {
    const name = state[side]
    const up = uploadName(name)
    const spec = up != null ? uploads.get(name) ?? null : name
    let exported = null
    if (spec != null) {
      const x = parse(rbb.exportCard(JSON.stringify({ card: spec, engine })))
      if (x.ok) exported = x.bridge_classroom ?? x.json ?? null
    }
    cards[side] = { name: up ?? name, kind: up != null ? 'uploaded' : 'stock', upload: up != null ? plain(spec) : null, card_json: plain(exported) }
  }

  let dd = null
  if (board.deal) {
    const d = parse(rbb.ddTable(JSON.stringify({ deal: board.deal, vul: state.vul, dealer, ...(interp.complete ? { auction: state.calls.join(' ') } : {}) })))
    if (d.ok) dd = { tricks: d.tricks, par: d.par, result: d.result ?? null }
  }

  return plain({
    format: BOARD_FORMAT,
    saved_at: o.now ?? new Date().toISOString(),
    page_url: url,
    rbb: {
      version: info.version ?? null,
      api: info.api ?? null,
      rules_id: info.rules_id ?? null,
      rules_number: build?.rules_number ?? null,
      pack_source_commit: build?.pack_source_commit ?? null,
    },
    board: {
      deal: board.deal ?? null,
      scenario: board.scenario ?? null,
      board: board.board ?? null,
      dealer,
      vul: state.vul,
      scoring: state.scoring,
    },
    cards,
    set,
    auction: {
      text: state.calls.join(' '),
      complete: !!interp.complete,
      next: interp.next ?? null,
      contract: interp.contract ?? null,
      declarer: interp.declarer ?? null,
      calls,
    },
    dd,
    bba_auction: bba,
    // The engine's reading of the auction as `interpret` gives it (each call's step with what the
    // seat has shown, and the position): the WASM counterpart of `explain-auction --json`.
    review: { source: 'interpret', steps: interp.steps ?? [], position: interp.position ?? null },
  })
}
