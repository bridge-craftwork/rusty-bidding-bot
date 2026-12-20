// The page's output (Session.getOutput) as a bridge-gallery scene and render
// plan: the shared table, its toolbar and its panel. No DOM and no WASM, so
// the tests can reach it. The table itself comes from the shared buildPlan;
// the panel's blocks are the shared block types, chosen here, because this
// page explains an auction and so wants the auction grid while it is going on.

import { CHROME_ROW_H, SEAT_NAME, auctionRows, buildPlan, ddTable, fitScale, LAYOUTS, parseCall, sideOf } from '../vendor/bridge-gallery/core/index.js'
import { biddingBoxState, callFace } from '../vendor/bridge-gallery/core/faces.js'

export const PHONE = 700 // px: narrower than this, the pieces stack

/** The layout whose canvas is drawn largest in a width × height box; `phone` when narrow. */
export function pickLayout(width, height) {
  if (width < PHONE) return 'phone'
  if (width / height < 1) return 'tall'
const area = (k) => fitScale(LAYOUTS[k], width, height) ** 2 * LAYOUTS[k].w * LAYOUTS[k].h
  return area('wide') >= area('standard') ? 'wide' : 'standard'
}

const signed = (n) => (n > 0 ? `+${n}` : n < 0 ? `−${-n}` : '0')
export const scoreText = (ns) => (ns === 0 ? '0' : ns > 0 ? `N-S +${ns}` : `E-W +${-ns}`)

/** out.dd.tricks ({seat: {strain: n}}) as the solver's 20-character string, which ddTable reads. */
export function ddString(tricks) {
  if (!tricks) return null
  return ['N', 'S', 'E', 'W'].map((seat) => ['NT', 'S', 'H', 'D', 'C'].map((s) => tricks[seat][s].toString(16)).join('')).join('')
}

/** Par as parFace reads it, from the engine's text ("NS 6N=", "EW 5Hx-2"); null when a contract is not in that form. */
export function parOf(par) {
  if (!par) return null
  const contracts = []
  for (const text of par.contracts ?? []) {
    const m = /^(NS|EW|N|S|E|W)\s+([1-7])(NT|N|S|H|D|C)([xX*]?)([=]|[+-]\d+)?$/.exec(text.trim())
    if (!m) return null
    contracts.push({
      declarer: m[1], side: m[1].length === 2 ? m[1] : sideOf(m[1]).toUpperCase(), level: +m[2],
      strain: m[3] === 'N' ? 'NT' : m[3], doubled: !!m[4], result: !m[5] || m[5] === '=' ? 0 : +m[5],
    })
  }
  return { contracts, score_ns: par.score_ns }
}

/** "6S", "3NTX" and a declarer, as the shared components hold a contract; null when passed out. */
export function contractOf(out) {
  const m = /^([1-7])(NT|N|S|H|D|C)(X{0,2})$/.exec(out.contract ?? '')
  if (!m || !out.declarer) return null
  return { level: +m[1], strain: m[2] === 'N' ? 'NT' : m[2], declarer: out.declarer, doubled: m[3].length }
}

/** The line under the contract in the middle of the table. */
export function resultLine(out, solving) {
  const r = out.dd?.result
  if (r?.tricks == null) return solving ? 'Solving…' : ''
  const c = contractOf(out)
  const diff = c ? r.tricks - c.level - 6 : 0
  return `${diff === 0 ? 'Makes' : diff > 0 ? `Makes ${signed(diff)}` : `Down ${-diff}`} · ${scoreText(r.score_ns)}`
}

/** The scene: the deal, the auction, the toolbar. `head` is {title, sub, next, prev}. */
export function sceneOf(out, { view = 'all', head, xray = false, solving = false } = {}) {
  const contract = out.complete ? contractOf(out) : null
  return {
    deal: out.deal, dealer: out.dealer, vul: out.vul, board: out.board || 1,
    auction: out.calls.map((c) => c.call),
    names: SEAT_NAME, showHcp: true, orientation: 'compass',
    show: view === 'all' || out.complete ? ['all'] : [view],
    notes: out.calls.map((c) => ({ text: callText(c), alert: !!c.alert })),
    stage: contract ? 'review' : 'bidding',
    result: contract ? resultLine(out, solving) : null,
    chrome: chromeOf(head, { xray, cards: out.cards }),
    panel: { mode: 'compact' },
  }
}

/** The toolbar. The convention cards are its last button, top right: a line for each side. */
export function chromeOf(head, { xray = false, empty = false, cards = null } = {}) {
  const button = (id, text, extra = {}) => ({ t: 'button', id, text, ...extra })
  return {
    left: [
      { t: 'source', text: head.title, sub: head.sub ?? '' },
      ...(head.prev ? [button('prev', '‹', { title: 'Previous board' })] : []),
      ...(head.next ? [button('next', 'Next deal ›', { style: 'primary' })] : []),
      button('source', 'Deal source…', head.next ? {} : { style: 'primary' }),
    ],
    right: [
      ...(empty ? [] : [button('xray', 'X-ray', { style: xray ? 'primary' : 'plain' }), button('save', 'Save board')]),
      button('settings', '⚙ Table settings'),
      button('cards', cards ? `N\u2011S  ${cards.ns}\nE\u2011W  ${cards.ew}` : 'Convention cards…'),
    ],
  }
}

/** What a call says, as one line: the alert, then its meaning. */
export function callText(c) {
  const alert = c.alert ? `${c.alert.kind === 'announce' ? 'Announced' : 'Alert'}${c.alert.text ? `: ${c.alert.text}` : ''}` : ''
  const meaning = c.meaning ?? c.why ?? ''
  return [alert, meaning && meaning !== c.alert?.text ? meaning : ''].filter(Boolean).join(' · ')
}

/** The auction grid block, West first; every call carries its index, so a click says which. */
export function gridBlock(out) {
  const g = auctionRows(out.calls.map((c) => c.call), out.dealer, 'W')
  const side = (s) => (sideOf(s) === 'ns' ? 'us' : 'them')
  const rows = g.rows.map((r) => r.map((c, i) => {
    if (!c) return { kind: 'empty', side: side(g.columns[i]) }
    const call = out.calls[c.index]
    return { ...callFace(c), side: side(c.seat), alert: !!call.alert, info: c.index, tip: callText(call) || undefined }
  }))
  if (!out.complete) {
    if (!rows.length || rows[rows.length - 1].length === 4) rows.push([])
    const last = rows[rows.length - 1]
    last.push({ kind: 'next', side: side(g.columns[last.length]) })
  }
  return { type: 'auction', columns: g.columns.map((s) => ({ seat: s, side: side(s), name: SEAT_NAME[s] })), rows }
}

/** The call being read: the one chosen, else the latest (at the end, the last that is not a pass). -1 when there is none. */
export function readIndex(out, selected = null) {
  if (selected != null) return selected
  const last = out.calls.length - 1
  if (!out.complete) return last
  const bid = out.calls.findLastIndex((c) => c.call !== 'Pass')
  return bid < 0 ? last : bid
}

// Passes that mean something though the rules do not alert them, by how their texts begin.
const SPECIAL_PASS = /^(forcing pass|penalty|trap pass|waiting)\b/i

/**
 * The calls worth reading, for the panel's table of meanings: every bid, and
 * the passes with a special meaning (an alerted one, such as a forcing pass or
 * a DOPI answer; a penalty, trap or waiting pass), not the ordinary ones.
 */
export function meaningRows(out) {
  return out.calls.map((c, index) => {
    const meaning = (c.meaning ?? c.why ?? '').trim()
    const alert = (c.alert?.text ?? '').trim()
    const text = [alert && !meaning.includes(alert) ? alert : '', meaning].filter(Boolean).join(' · ')
    const f = callFace(parseCall(c.call))
    return {
      index, seat: c.seat, side: sideOf(c.seat) === 'ns' ? 'us' : 'them', call: f.kind === 'pass' ? 'Pass' : f.lines.join(''), red: !!f.red,
      alert: c.alert ? (c.alert.kind === 'announce' ? 'A' : '!') : '', text, gap: c.noRule && c.call !== 'Pass',
    }
  }).filter((r) => r.call !== 'Pass' || r.alert || SPECIAL_PASS.test(r.text))
}

/** The double dummy and par, for the middle of the table once the auction is over; null before. */
export function ddBlock(out) {
  const dd = out.complete ? ddTable(ddString(out.dd?.tricks), contractOf(out), parOf(out.dd?.par)) : null
  return dd ? { type: 'dd', ...dd } : null
}

/** The panel: controls, auction, every call's meaning ('meanings' is this page's own, drawn by app.js), and the bidding box. */
export function panelBlocks(out, { level = null } = {}) {
  const b = (id, label, on, style = 'plain') => ({ id, label, style: on ? style : 'off' })
  const blocks = [
    // above the auction, so they stay put as it grows
    {
      type: 'buttons',
      items: [
        b('bid-next', 'Bid next', !out.complete, 'primary'), b('bid-end', 'Bid to end', !out.complete),
        b('undo', 'Undo', out.calls.length > 0), b('restart', 'Restart', out.calls.some((x) => x.by !== 'forced')),
      ],
    },
    gridBlock(out),
    { type: 'meanings', rows: meaningRows(out) },
  ]
  if (!out.complete) blocks.push({ type: 'biddingbox', ...biddingBoxState(out.calls.map((x) => x.call), out.dealer, level), waiting: false })
  return blocks
}

const DD_W = 330 // px: the double dummy's box, before it is scaled to the space

/** Put the double dummy where the auction or the result was: {x, y} its middle, and its scale. */
function centreDd(plan, out) {
  const block = ddBlock(out)
  const spot = block && (plan.items.find((i) => i.type === 'result') ?? plan.items.find((i) => i.type === 'frame'))
  if (!spot) return plan
  plan.items = plan.items.filter((i) => !['result', 'frame', 'bid'].includes(i.type))
  plan.centre = { x: spot.x + spot.w / 2, y: spot.y + spot.h / 2, w: DD_W, scale: Math.min(1.3, spot.w / DD_W), block }
  return plan
}

/**
 * The plans to draw, top to bottom: one for a desktop or tablet layout; on a
 * phone the toolbar, the table and the panel each at a readable scale (the
 * shared layouts have no phone design yet).
 */
export function plansOf(out, opts) {
  const { layout, level } = opts
  const scene = sceneOf(out, opts)
  const blocks = panelBlocks(out, { level })
  if (layout !== 'phone') {
    const plan = buildPlan(scene, { layout, panel: layout === 'tall' ? 'reading' : 'compact' })
    plan.panel.blocks = blocks
    return [centreDd(plan, out)]
  }
  return [
    chromePlan(scene.chrome, 'phone'),
    centreDd(buildPlan({ ...scene, chrome: null }, { layout: 'tall', panel: 'none' }), out),
    { canvas: { w: 420, h: 0 }, flow: true, items: [], panel: { x: 0, y: 0, w: 420, side: 'right', blocks } },
  ]
}

/** Only the toolbar: before there is a deal, and a phone's first piece. */
export function chromePlan(chrome, layout) {
  const phone = layout === 'phone'
  const w = phone ? 520 : LAYOUTS[layout].w
  const h = phone ? 0 : CHROME_ROW_H[layout]
  return { canvas: { w, h }, flow: phone, items: [{ type: 'chrome', x: 0, y: 0, w, h, layout: phone ? 'tall' : layout, kind: 'bar', ...chrome }], panel: null }
}
