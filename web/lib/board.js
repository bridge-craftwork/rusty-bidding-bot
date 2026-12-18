// The board snapshot: everything the auction explorer shows, as one plain JSON
// object ("rusty-board/1"), so a person can hand over a file instead of a
// screenshot. DOM-free and network-free: `buildBoardSnapshot` reads only what
// the page already has and what the WASM API gives, and returns a
// self-contained, serializable object (no functions, no live engine
// references: `JSON.parse(JSON.stringify(s))` equals `s`). The download is
// the page's business (`explorer/explorer.js`); the same object can later be
// a bug report's fixture.json unchanged.

import { callMeaning, sideOf, seatOf, autoSide, ruleText, uploadName, flagsOf } from './explorer.js'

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

/** One side's card: its name, whether it is a stock card or text the page holds, that text, and the engine's export of it. */
function cardEntry(rbb, engine, name, spec, stock) {
  const held = spec != null && typeof spec !== 'string'
  let exported = null
  if (spec != null) {
    const x = parse(rbb.exportCard(JSON.stringify({ card: spec, engine })))
    if (x.ok) exported = x.bridge_classroom ?? x.json ?? null
  }
  return { name, kind: held || (spec != null && !stock) ? 'uploaded' : 'stock', upload: held ? plain(spec) : null, card_json: plain(exported) }
}

function envelope(rbb, o, body) {
  const { build = null, url = null, now, rules = null } = o
  const info = parse(rbb.info())
  // The rules the page bid with (lib/live-rules.js `describe()`), else what the build says.
  const published = rules?.source === 'published'
  return plain({
    format: BOARD_FORMAT,
    saved_at: now ?? new Date().toISOString(),
    page_url: url,
    rbb: {
      version: info.version ?? null,
      api: info.api ?? null,
      rules_id: rules?.rules_id ?? info.rules_id ?? null,
      rules_number: published ? rules.number : (build?.rules_number ?? rules?.number ?? null),
      pack_source_commit: published ? (rules.commit ?? null) : (build?.pack_source_commit ?? null),
      rules_source: rules?.source ?? 'built-in', // 'published' (fetched live) or 'built-in'
      rules_reason: rules?.reason ?? null, // why the built-in rules, when they are
    },
    ...body,
  })
}

/**
 * The board of the "Bid a deal" page, from its Session (lib/tool.js): deal,
 * scenario, board, the engine's and the person's calls, the double-dummy table
 * and par, and BBA's corpus auction, as the page shows them.
 * @param {object} session the Session (after run/load)
 * @param {object} o       `{build, url, now}` as for buildBoardSnapshot
 */
export function buildSessionSnapshot(rbb, session, o = {}) {
  const out = session.getOutput()
  if (!out.hands) throw new Error('no board loaded')
  const engine = session.engine
  const calls = out.calls.map((c, i) => {
    const step = session.steps[i] ?? null
    const f = flagsOf(step)
    const rule = c.rule ?? step?.rule ?? null
    return {
      index: i,
      seat: c.seat,
      call: c.call,
      by: c.by === 'you' ? 'user' : c.by, // engine | user | forced (given in the input's auction)
      known: !!step?.rule,
      rule: rule ? { module: rule.module ?? null, file: rule.file ?? null, line: rule.line ?? null, text: ruleText({ rule }) } : null,
      meaning: step?.announcement || step?.explanation || null,
      explanation: step?.explanation ?? null,
      alert: c.alert ?? step?.alert ?? null,
      artificial: f.artificial,
      forcing: f.forcing,
      forcing_flags: f.forcingFlags,
      slam_try: f.slamTry,
    }
  })
  const specs = session.cards ?? {}
  const cards = {}
  for (const side of ['ns', 'ew']) {
    cards[side] = cardEntry(rbb, engine, session.cardNames[side] ?? out.cards[side], specs[side] ?? null, session.stock.has(specs[side]))
  }
  return envelope(rbb, { ...o, rules: o.rules ?? session.rules?.describe() }, {
    board: {
      deal: out.deal,
      scenario: out.scenario,
      board: out.board,
      dealer: out.dealer,
      vul: out.vul,
      scoring: out.scoring,
      rotate: out.rotate ?? 0,
    },
    input: session.getInput(),
    cards,
    set: session.params.set ?? [],
    auction: {
      text: out.calls.map((c) => c.call).join(' '),
      complete: !!out.complete,
      next: out.next ?? null,
      contract: out.contract ?? null,
      declarer: out.declarer ?? null,
      calls,
    },
    dd: out.dd ? { tricks: out.dd.tricks, par: out.dd.par, result: out.dd.result ?? null } : null,
    bba_auction: out.bba ?? null,
    review: { source: 'interpret', steps: session.steps ?? [], position: session.position ?? null },
  })
}

/**
 * The explorer's board.
 * @param {object} rbb       the WASM module
 * @param {object} o
 * @param {number} o.engine  engine handle for state.ns / state.ew
 * @param {object} o.state   explorer state: ns, ew, dealer, vul, scoring, calls, ewpass, nspass
 * @param {Map}    o.uploads `upload:<name>` -> card spec (`{bbsa|json, name}`)
 * @param {object} [o.board] `{scenario, board, deal}` when the page has a deal (the explorer has none: null fields)
 * @param {object} [o.build] `{pack_source_commit, rules_number}` from the build, or null
 * @param {object} [o.rules] the rules in use (`Rules.describe()`): number, commit, source, reason
 * @param {string} [o.url]   the page URL
 * @param {string} [o.now]   ISO timestamp (default: now)
 * @param {Array}  [o.set]   `path=value` overrides in force (none on the explorer)
 * @param {object} [o.bba]   BBA's corpus auction when the page shows it
 */
export function buildBoardSnapshot(rbb, o) {
  const { engine, state, uploads = new Map(), board = {}, set = [], bba = null } = o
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
    cards[side] = cardEntry(rbb, engine, up ?? name, up != null ? uploads.get(name) ?? null : name, up == null)
  }

  let dd = null
  if (board.deal) {
    const d = parse(rbb.ddTable(JSON.stringify({ deal: board.deal, vul: state.vul, dealer, ...(interp.complete ? { auction: state.calls.join(' ') } : {}) })))
    if (d.ok) dd = { tricks: d.tricks, par: d.par, result: d.result ?? null }
  }

  return envelope(rbb, o, {
    board: {
      deal: board.deal ?? null,
      scenario: board.scenario ?? null,
      board: board.board ?? null,
      dealer,
      vul: state.vul,
      scoring: state.scoring,
      rotate: 0,
    },
    input: null,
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
