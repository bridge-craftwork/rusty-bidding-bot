// C1 console: every table at once, for the teacher.
//
// The teacher's view differs from a player's (Rick, 2026-12-09):
//  - the auction is a grid (a teacher reads grids), not bidding-box stacks;
//  - all 52 cards stay on view through the play — played cards are dimmed and
//    tagged with their trick number, with the leader and winner marked, as the
//    bridge-solver page does — rather than disappearing;
//  - calls and plays that differ from the source file are flagged;
//  - a seat that has been thinking a while shows how long (after 30s);
//  - the teacher can act for a table: play the card of the seat to act, or
//    bid for it from a bidding box opened on that table;
//  - any number of tables: tiles keep one size and the desk scrolls.
//    Two layouts, as Shark has: '4up' (four tables at once) and 'summary'.

import { SUITS, SYMBOL, isRed, parseDeal, rankLabel } from './cards.js'
import { auctionRows, finalContract, isComplete, parseCall, seatedCalls } from './auction.js'
import { counterState, legalCards, remainingHands, replay } from './play.js'
import { canvasFor } from './layouts.js'
import { SEATS, nextSeat, partnerOf, sideOf } from './seats.js'
import { biddingBoxState, callFace, chipText, ddTable } from './faces.js'

// Two layouts, as Shark has: '4up' (four tables fill the desk, North–South as
// card rows) and 'summary' (many small tiles, every hand as text).
const SUMMARY_MIN_W = 330
const SUMMARY_H = 172
const HEAD_H = { '4up': 40, summary: 30 }
const DENSITY = { '4-up': '4up', '4up': '4up', cards: '4up', summary: 'summary', text: 'summary' }

export function buildConsolePlan(scene, opts) {
  // a bar can take two lines on narrower layouts (`lines: { standard: 2 }`) rather than clip
  const chromeList = scene.chrome ? (scene.chrome.rows || [scene.chrome]) : []
  const lines = (r) => (r.lines && r.lines[opts.layout]) || 1
  const units = chromeList.reduce((n, r) => n + lines(r), 0)
  const canvas = canvasFor(opts.layout, { panel: scene.panel === false ? 'none' : scene.panel?.mode || 'compact', chrome: units })
  const ui = opts.ui || {}
  const items = []
  let cy = 0
  for (const r of chromeList) {
    const hh = lines(r) * canvas.chrome.rowH
    items.push({ type: 'chrome', x: 0, y: cy, w: canvas.w, h: hh, layout: opts.layout, kind: r.kind || 'bar', left: r.left || [], right: r.right || [] })
    cy += hh
  }
  const T = canvas.table
  const density = DENSITY[ui.density || scene.density || (scene.tables.length > 4 ? 'summary' : '4up')]
  const gap = 12
  const bar = 14 // room for the desk's scrollbar
  let cols, tw, th
  if (density === '4up') {
    // two by two fills the desk; more tables scroll on in fours
    cols = 2
    tw = Math.floor((T.w - gap * 3 - bar) / 2)
    th = Math.max(320, Math.floor((T.h - gap * 3) / 2))
  } else {
    cols = Math.max(1, Math.floor((T.w - gap - bar) / (SUMMARY_MIN_W + gap)))
    tw = Math.floor((T.w - gap * (cols + 1) - bar) / cols)
    th = SUMMARY_H
  }
  const rows = Math.ceil(scene.tables.length / cols)
  const contentH = gap + rows * (th + gap)
  items.push({ type: 'desk', x: T.x, y: T.y, w: T.w, h: T.h, contentH, density })
  let deskScroll = null
  scene.tables.forEach((t, i) => {
    const x = gap + (i % cols) * (tw + gap)
    const y = gap + Math.floor(i / cols) * (th + gap)
    // jumping from the status grid scrolls the desk to this table and flags it
    const jumped = ui.jumpTo === t.name
    if (jumped) deskScroll = Math.max(0, y - gap)
    for (const it of buildTile({ ...t, sameBoard: t.board === scene.board, jumped }, tw, th, density, ui, scene)) items.push({ ...shift(it, x, y), inDesk: true })
  })
  let panel = null
  if (canvas.panel) {
    const P = canvas.panel
    const pc = scene.panel || {}
    const blocks = []
    // tabs: this hand's narrative from the PBN, the lobby, the deal source, rotation
    // results at a glance: one box per table (A-E: East to bid; T4-S: South to play to trick 4; =, +1, -2: done)
    if (pc.status !== false) blocks.push({ type: 'status', cells: scene.tables.map((t) => statusCell(t, ui)) })
    const tabs = pc.tabs || null
    if (tabs) {
      const want = ui.panelTab || pc.tab // the viewer's choice, else the scene's opening tab
      const active = tabs.find((x) => x.id === want) ? want : tabs[0].id
      blocks.push({ type: 'tabs', items: tabs.map((x) => ({ id: x.id, label: x.label, count: x.count || 0, planned: !!x.planned })), active })
      const tab = tabs.find((x) => x.id === active)
      if (tab.title) blocks.push({ type: 'title', text: tab.title })
      if (tab.narrative) blocks.push({ type: 'text', paragraphs: String(tab.narrative).split(/\n\s*\n/) })
      if (tab.lines) blocks.push({ type: 'list', lines: tab.lines })
      // a line to type in with its buttons (the Poll tab's question), and a poll's answers so far
      if (tab.ask) blocks.push({ type: 'answerbox', ...tab.ask })
      if (tab.tally) blocks.push(tab.tally)
      if (tab.options) blocks.push({ type: 'options', act: tab.act || 'option', items: tab.options })
      if (tab.buttons) blocks.push({ type: 'buttons', items: tab.buttons })
      // further choices under their own headings (a planned group is marked like a planned control)
      for (const g of tab.groups || []) blocks.push({ type: 'options', act: g.act || 'option', head: g.head, note: g.note, items: g.options, planned: !!g.planned })
      // the board's double-dummy table at the foot of the Hand tab
      if (tab.dd) {
        const dd = ddTable(tab.dd, tab.ddContract ? finalContract(tab.ddContract.auction, tab.ddContract.dealer) : null, tab.ddPar)
        if (dd) blocks.push({ type: 'dd', ...dd })
      }
    }
    if (pc.title) blocks.push({ type: 'title', text: pc.title })
    if (pc.narrative) blocks.push({ type: 'text', paragraphs: String(pc.narrative).split(/\n\s*\n/) })
    if (pc.lines) blocks.push({ type: 'list', lines: pc.lines })
    panel = { x: P.x, y: P.y, w: P.w, h: P.h, side: canvas.corners === 'panel' ? 'bottom' : 'right', blocks }
  }
  return { canvas: { w: canvas.w, h: canvas.h }, items, panel, meta: { stage: 'console', density, cols, deskScroll } }
}

function shift(it, dx, dy) {
  const o = { ...it, x: it.x + dx, y: it.y + dy }
  if (it.cards) o.cards = it.cards.map((c) => ({ ...c, x: c.x + dx, y: c.y + dy }))
  return o
}

/** mm:ss */
const clock = (s) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`

/** Tags for played cards: trick number, led, won, and whether it departs from the source play. */
function playTags(play, sourcePlayed) {
  const tags = {}
  let k = 0
  const tricks = [...play.completed, ...(play.current.plays.length ? [{ ...play.current, winner: null }] : [])]
  tricks.forEach((tr, ti) => {
    tr.plays.forEach((p, pi) => {
      const src = sourcePlayed ? sourcePlayed[k] : null
      tags[p.card] = { trick: ti + 1, lead: pi === 0, win: tr.winner === p.seat, diverged: !!src && src !== p.card, current: tr.winner === null }
      k++
    })
  })
  return tags
}

function buildTile(t, w, h, density, ui, scene) {
  const out = []
  const dealer = t.dealer || 'N'
  const deal = parseDeal(t.deal)
  const auction = t.auction || []
  const complete = isComplete(auction)
  const contract = complete ? finalContract(auction, dealer) : null
  const stage = t.stage === 'review' ? 'review' : contract ? 'play' : complete ? 'review' : 'bidding'
  const play = contract ? replay(contract, t.played || []) : null
  const tags = play ? playTags(play, t.sourcePlayed) : {}
  const toAct = stage === 'bidding' ? nextSeat(dealer, auction.length) : stage === 'play' ? play.next : null
  const remaining = play ? remainingHands(deal, play.bySeat) : deal
  const legal = stage === 'play' && toAct ? new Set(legalCards(remaining[toAct], play.current)) : new Set()
  const names = t.names || {}
  const bidOpen = ui.tileBid === t.name && stage === 'bidding'
  const planned = new Set(scene?.plannedIds || [])
  // a played card clicked on this table: highlight its whole trick
  const focus = ui.focus && ui.focus.table === t.name ? ui.focus.n : null
  const cardState = (tag) => (tag ? { n: tag.trick, lead: tag.lead, win: tag.win, diverged: tag.diverged, current: tag.current, focus: tag.trick === focus } : null)

  // ---- header strip
  const headH = HEAD_H[density]
  const waiting = toAct && (t.waitingSec || 0) >= 30 ? { seat: toAct, text: clock(t.waitingSec), level: t.waitingSec >= 120 ? 'red' : t.waitingSec >= 60 ? 'amber' : 'calm' } : null
  out.push({
    // every table plays the same board, so no board number; tricks are an L in the tile, not text here
    type: 'tilehead', x: 0, y: 0, w, h: headH, name: t.name, status: contract && stage === 'play' ? null : stage === 'review' ? 'done' : stage,
    contract: contract ? chipText(contract) : null, watched: !!t.watched, waiting, compact: density === 'summary',
    canBid: stage === 'bidding', canClaim: stage === 'play', bidOpen, diverged: divergedCount(auction, t.sourceAuction, t.played, t.sourcePlayed),
    help: t.help ? { seat: t.help, name: names[t.help] || t.help } : null, takenOver: !!t.takenOver, menuOpen: ui.tileMenu === t.name, jumped: !!t.jumped,
    // controls that are designed but not built yet, by id (scene.plannedIds): marked so
    planned: Object.fromEntries(['bid', 'claim', 'restart', 'undo', 'help'].map((k) => [k, planned.has(k)])),
  })
  if (ui.tileMenu === t.name) {
    // the table's less-used actions
    const entries = [
      { id: 'watch', label: 'Watch full size' },
      t.takenOver ? { id: 'release', label: 'Release this table' } : { id: 'take-over', label: 'Take over this table' },
      ...(t.takenOver ? [{ id: 'sync-here', label: 'Sync all tables to here' }] : []),
      { id: 'restart', label: 'Restart this deal' },
    ].map((x) => ({ ...x, planned: planned.has(x.id) }))
    out.push({ type: 'menu', x: w - 220, y: headH - 4, w: 214, entries, table: t.name })
  }
  const bodyY = headH
  const bodyH = h - headH
  out.push({ type: 'tilebody', x: 0, y: bodyY, w, h: bodyH, table: t.name })

  const pad = density === 'summary' ? 5 : 8
  const labelH = density === 'summary' ? 18 : 24
  const labelFont = density === 'summary' ? 11 : 14
  const label = (seat, x, y, right = false) => ({
    type: 'label', seat, name: names[seat] && !['Bot', 'BBA'].includes(names[seat]) ? names[seat] : '', bot: ['Bot', 'BBA'].includes(names[seat]),
    sub: density === 'summary' ? '' : contract && stage !== 'bidding' ? (seat === contract.declarer ? 'Declarer' : seat === partnerOf(contract.declarer) ? 'Dummy' : '') : '',
    dealer: seat === dealer, vul: false, active: seat === toAct, font: labelFont, x, y, h: labelH, alignRight: right === true, alignCenter: right === 'center',
    help: t.help === seat, table: t.name,
  })

  // a hand as text, suits in fixed order ♠ ♥ ♦ ♣ (they're on separate lines already, so no colour alternation)
  const textHand = (seat, x, y, width, lh, right, inline = false) => {
    const lines = SUITS.map((s) => ({
      symbol: SYMBOL[s], red: isRed(s),
      ranks: deal[seat][s].map((r) => {
        const tag = tags[s + r]
        return { rank: rankLabel(r), code: s + r, ...(tag ? { played: true, trick: tag.trick, lead: tag.lead, win: tag.win, diverged: tag.diverged, current: tag.current, focus: tag.trick === focus } : {}), playable: seat === toAct && legal.has(s + r) }
      }),
    }))
    // shrink the type until the longest line fits: once the play is over every
    // card carries a trick number (two digits from trick 10), and a full suit
    // of them ran past the tile's edge
    const font = Math.max(7, Math.min(Math.round(lh * 0.78), Math.floor(width / handEm(lines, inline))))
    return { type: 'texthand', seat, x, y, w: width, h: inline ? lh : lh * 4, font, lh, alignRight: right, lines, table: t.name, rich: true, inline }
  }

  // ---- hands
  if (density === '4up') {
    const ch = Math.round(Math.min(bodyH * 0.21, 92))
    const cw = Math.round(ch * 0.68)
    const gapS = 5
    const row = (seat, y) => {
      const hand = deal[seat]
      const order = ['S', 'H', 'C', 'D'].filter((s) => hand[s].length) // alternating colours in a row
      const step = Math.min(cw + 3, Math.floor((w - 2 * pad - cw - 3 * gapS) / 12))
      const n = order.reduce((k, s) => k + hand[s].length, 0)
      let x = (w - (cw + (n - 1) * step + (order.length - 1) * gapS)) / 2
      const cards = []
      order.forEach((s, si) => {
        if (si) x += gapS
        for (const r of hand[s]) {
          const tag = tags[s + r]
          cards.push({
            suit: s, rank: rankLabel(r), red: isRed(s), symbol: SYMBOL[s], code: s + r, seat, table: t.name,
            x, y, w: cw, h: ch, iw: Math.min(step, cw), font: Math.round(cw * 0.6),
            playable: seat === toAct && legal.has(s + r), dim: !!tag && !tag.current && tag.trick !== focus, tag: cardState(tag),
          })
          x += step
        }
      })
      return { type: 'row', seat, cards }
    }
    const nY = bodyY + pad
    const sY = h - pad - ch
    out.push(row('N', nY))
    out.push(label('N', w / 2, nY + ch + 4, 'center'))
    out.push(row('S', sY))
    out.push(label('S', w / 2, sY - labelH - 4, 'center'))
    const bandY = nY + ch + labelH + 10
    const bandH = sY - labelH - 10 - bandY
    const lh = Math.max(14, Math.min(24, Math.floor((bandH - labelH - 4) / 4)))
    const sideW = Math.round(w * 0.24)
    out.push(label('W', pad, bandY))
    out.push(textHand('W', pad, bandY + labelH + 4, sideW, lh, false))
    out.push(label('E', w - pad, bandY, true))
    out.push(textHand('E', w - pad - sideW, bandY + labelH + 4, sideW, lh, true))
    centre(out, { x: pad + sideW + 8, y: bandY, w: w - 2 * (pad + sideW + 8), h: bandH }, { stage, auction, dealer, t, play, contract, cw, ch, names, bidOpen, density })
  } else {
    // summary: North and South each one line of text, East and West four short lines
    const lh = 15
    const nY = bodyY + pad
    const lw = 70 // nameplate column for the one-line hands
    out.push(label('N', pad, nY - 1))
    out.push(textHand('N', pad + lw, nY, w - 2 * pad - lw, lh, false, true))
    const sY = h - pad - lh
    out.push(label('S', pad, sY - 1))
    out.push(textHand('S', pad + lw, sY, w - 2 * pad - lw, lh, false, true))
    const midY = nY + lh + 5
    const midH = sY - 5 - midY
    const sideW = Math.round(w * 0.3)
    out.push(label('W', pad, midY))
    out.push(textHand('W', pad, midY + labelH + 1, sideW, lh, false))
    out.push(label('E', w - pad, midY, true))
    out.push(textHand('E', w - pad - sideW, midY + labelH + 1, sideW, lh, true))
    centre(out, { x: pad + sideW + 4, y: midY, w: w - 2 * (pad + sideW + 4), h: midH }, { stage, auction, dealer, t, play, contract, cw: 22, ch: 32, names, bidOpen, density })
  }
  return out
}

// A text hand's width in em, as bridge.css sets it out in DM Sans bold (measured,
// then rounded up so the estimate errs wide): the suit symbol, each rank with
// its gap, and its trick number in 0.55em type where one is shown.
function handEm(lines, inline) {
  const lineEm = (l, symbol, gap) => symbol + l.ranks.reduce((k, r) =>
    k + (r.rank === '10' ? 1.34 : 0.86) + gap + (r.played ? 0.46 * String(r.trick).length : 0), 0)
  return inline
    ? lines.reduce((k, l) => k + lineEm(l, 0.95, 0.16), 0) + 0.55 * (lines.length - 1)
    : Math.max(...lines.map((l) => lineEm(l, 1.1, 0.32)))
}

function divergedCount(auction, srcA, played, srcP) {
  let n = 0
  if (srcA) auction.forEach((c, i) => { if (srcA[i] && parseCall(srcA[i]).call !== parseCall(c).call) n++ })
  if (srcP) (played || []).forEach((c, i) => { if (srcP[i] && srcP[i] !== c) n++ })
  return n
}

/** The middle of a tile: the auction grid while bidding (with a bidding box if the teacher opened one), the trick in play. */
function centre(out, box, { stage, auction, dealer, t, play, contract, cw, ch, names, bidOpen, density }) {
  const tiny = density === 'summary'
  if (stage === 'bidding' || stage === 'review') {
    const g = auctionRows(auction, dealer, 'W')
    const src = t.sourceAuction
    let k = 0
    const rows = g.rows.map((r) => r.map((c, i) => {
      if (!c) return { kind: 'empty', side: sideOf(g.columns[i]) === 'ns' ? 'us' : 'them' }
      const idx = k++
      const srcCall = src && src[idx] ? parseCall(src[idx]) : null
      const diverged = !!srcCall && srcCall.call !== c.call
      return { ...callFace(c), side: sideOf(c.seat) === 'ns' ? 'us' : 'them', diverged, source: diverged ? srcLabel(srcCall) : null }
    }))
    // a cell for the call to come
    if (stage === 'bidding') {
      const last = rows[rows.length - 1]
      const nextCol = (g.columns.indexOf(dealer) + auction.length) % 4
      if (!last || last.length === 4 || nextCol === 0) rows.push([])
      const lr = rows[rows.length - 1]
      while (lr.length < nextCol) lr.push({ kind: 'empty', side: sideOf(g.columns[lr.length]) === 'ns' ? 'us' : 'them' })
      lr.push({ kind: 'next', side: sideOf(g.columns[nextCol]) === 'ns' ? 'us' : 'them' })
    }
    const columns = g.columns.map((s) => ({ seat: s, side: sideOf(s) === 'ns' ? 'us' : 'them', name: names[s] || '' }))
    // the grid keeps narrow fixed columns rather than stretching across the tile
    const colW = tiny ? 26 : 46
    const rowH = tiny ? 15 : 27
    const gHead = tiny ? 16 : 30
    const fit = Math.max(2, Math.floor((box.h - gHead) / rowH))
    const visibleRows = rows.slice(-Math.min(4, fit))
    const gw = colW * 4 + 6
    out.push({ type: 'grid', x: box.x + (box.w - gw) / 2, y: box.y + 2, w: gw, h: gHead + visibleRows.length * rowH + 4, grid: { columns: tiny ? columns.map((c) => ({ ...c, name: '' })) : columns, rows: visibleRows }, compact: true, tiny, table: t.name })
    if (bidOpen) {
      // a bidding box for this table, at a size that suits the tile (the full box is 372 × 190)
      const b = biddingBoxState(auction, dealer, null)
      const scale = tiny ? 0.5 : 0.72
      const bw = 372 * scale
      const bh = 190 * scale
      out.push({ type: 'bbox', x: box.x + box.w / 2 - bw / 2, y: box.y + box.h - bh, w: bw, h: bh, scale, table: t.name, ...b, waiting: false })
    }
  } else if (stage === 'play' && play) {
    const tr = play.current.plays.length ? play.current : play.completed[play.completed.length - 1]
    if (!tr) return
    const th = Math.round(Math.min(ch * 0.95, box.h / 2 - 2))
    const tw = Math.round(th * 0.68)
    // the trick moves right of the small trick counter, which sits bottom-left
    const reserve = Math.round(168 * (tiny ? 0.3 : 0.48)) + 6
    const mx = box.x + reserve + (box.w - reserve) / 2
    const my = box.y + box.h / 2
    const spot = { N: [mx - tw / 2, box.y], S: [mx - tw / 2, box.y + box.h - th], W: [mx - tw * 1.65, my - th / 2], E: [mx + tw * 0.65, my - th / 2] }
    tr.plays.forEach((p, i) => {
      const s = p.card[0]
      out.push({ type: 'trick', x: spot[p.seat][0], y: spot[p.seat][1], w: tw, h: th, font: Math.round(tw * 0.6), suit: s, rank: rankLabel(p.card.slice(1)), symbol: SYMBOL[s], red: isRed(s), lead: i === 0, z: 5 + i })
    })
  }
  // tricks as a small L in the tile's corner (North–South upright), not as text in the header
  if (play && contract && stage === 'play') {
    const k = tiny ? 0.3 : 0.48
    const cw2 = Math.round(168 * k)
    const ch2 = Math.round(124 * k)
    const cs = counterState(contract, play.tricks, 'ns')
    const usW = Math.round(cw2 * 0.39)
    const themX = Math.round(cw2 * 0.31)
    const themY = Math.round(ch2 * 0.4)
    out.push({
      type: 'counter', x: box.x, y: box.y + box.h - ch2, w: cw2, h: ch2, font: Math.round(16 * k),
      us: { ...cs.us, x: 0, y: 0, w: usW, h: ch2, padBottom: Math.round(6 * k) },
      them: { ...cs.them, x: themX, y: themY, w: cw2 - themX, h: ch2 - themY, padBottom: Math.round(6 * k), padLeft: usW - themX },
    })
  }
}

/** One table's box in the status grid. */
export function statusCell(t, ui = {}) {
  const dealer = t.dealer || 'N'
  const auction = t.auction || []
  const complete = isComplete(auction)
  const contract = complete ? finalContract(auction, dealer) : null
  const n = (t.name.match(/\d+/) || [t.name])[0]
  const base = { table: t.name, n, slow: (t.waitingSec || 0) >= 60, help: !!t.help, sel: ui.jumpTo === t.name }
  // "South (Hal)" — compass and the player's name; bots stay "East (BBA)"
  const who = (s) => {
    const nm = (t.names || {})[s]
    return nm ? `${SEAT_LONG[s]} (${nm})` : SEAT_LONG[s]
  }
  if (complete && !contract) return { ...base, kind: 'done', code: 'P/O', tip: `${t.name}: passed out` }
  if (!contract) { const s = nextSeat(dealer, auction.length); return { ...base, kind: 'bid', code: `A-${s}`, tip: `${t.name}: ${who(s)} to bid` } }
  const play = replay(contract, t.played || [])
  const done = t.stage === 'review' || (t.played || []).length >= 52
  if (done) {
    // from the result text if the table has one ("Made +1", "Down 2"), else from the tricks
    const r = t.result || ''
    const down = /down\s*(\d+)/i.exec(r)
    const over = /made\s*\+\s*(\d+)/i.exec(r)
    const diff = down ? -Number(down[1]) : over ? Number(over[1]) : /made/i.test(r) ? 0 : play.tricks[sideOf(contract.declarer)] - (contract.level + 6)
    const ct = `${contract.level}${contract.strain === 'NT' ? 'NT' : SYMBOL[contract.strain]} by ${who(contract.declarer)}`
    return { ...base, kind: diff >= 0 ? 'made' : 'down', code: diff === 0 ? '=' : diff > 0 ? `+${diff}` : `${diff}`, tip: `${t.name}: ${ct}, ${diff === 0 ? 'made exactly' : diff > 0 ? `made with ${diff} over` : `down ${-diff}`}` }
  }
  const tn = play.completed.length + 1
  return { ...base, kind: 'play', code: `T${tn}-${play.next}`, tip: `${t.name}: ${who(play.next)} to play to trick ${tn}${base.slow ? ' (thinking a while)' : ''}${base.help ? ' — asked for help' : ''}` }
}

const SEAT_LONG = { N: 'North', E: 'East', S: 'South', W: 'West' }

const srcLabel = (c) => (c.kind === 'pass' ? 'Pass' : c.kind === 'bid' ? `${c.level}${SYMBOL[c.strain]}` : c.call)
