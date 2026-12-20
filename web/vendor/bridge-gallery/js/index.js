// Plain-JavaScript renderer. No framework: builds DOM from a render plan.
// The Vue renderer (src/vue) is its twin; both use src/css/bridge.css and the
// plan from src/core, and the parity check compares their screenshots.
//
//   import { renderScene } from '@bridge-craftwork/bridge-components/js'
//   renderScene(el, scene, { layout: 'wide', orientation: 'viewer', viewer: 'W', width: 800 })

import { actionId, buildPlan, box, DEALER_SPOT, eventFrom, fitScale, uiAfter, uiReduce } from '../core/index.js'

function el(tag, cls, style, text, data) {
  const e = document.createElement(tag)
  if (cls) e.className = cls
  if (style) Object.assign(e.style, style)
  if (text != null) e.textContent = text
  if (data) for (const [k, v] of Object.entries(data)) if (v != null) e.dataset[k] = v
  return e
}
const cx = (...parts) => parts.filter(Boolean).join(' ')
// icon-only controls get a tooltip (CSS, from data-tip) and an accessible name
const tip = (e, text) => { e.dataset.tip = text; e.setAttribute('aria-label', text) }

export function renderCard(c, cls = 'bg-card') {
  const data = c.playable ? { act: 'card', card: c.code, seat: c.seat, table: c.table } : c.tag ? { act: 'trick', n: c.tag.n, table: c.table } : null
  const e = el('div', cx(cls, 'bg-abs', c.red && 'red', c.playable && 'playable', c.dim && 'dim', c.tag?.current && 'cur', c.tag?.focus && 'focus'), box(c), null, data)
  const idx = el('div', 'bg-idx', { width: `${c.iw}px`, fontSize: `${c.font}px` })
  idx.append(el('span', 'r', null, c.rank), el('span', 's', null, c.symbol))
  e.append(idx)
  if (c.tag) e.append(el('span', cx('tag', c.tag.lead && 'lead', c.tag.win && 'win', c.tag.diverged && 'div'), null, String(c.tag.n)))
  return e
}

export function renderLabel(it) {
  const e = el('div', cx('bg-label', 'bg-abs', it.vul && 'vul', it.active && 'active', it.thinking && 'thinking', it.alignRight && 'right', it.alignCenter && 'center', it.help && 'help'), box({ x: it.x, y: it.y, h: it.h }, { fontSize: `${it.font}px` }), null, { act: 'seat', seat: it.seat, table: it.table })
  e.append(el('span', 'seat', null, it.seat))
  if (it.name) e.append(el('span', 'name', null, it.name))
  if (it.bot) e.append(el('span', 'bot', null, 'BOT'))
  if (it.sub) e.append(el('span', 'sub', null, it.sub))
  if (it.hcp != null) e.append(el('span', 'hcp', null, `${it.hcp} HCP`))
  if (it.dealer) e.append(el('span', 'dlr', null, 'D'))
  return e
}

export function renderBid(it) {
  const f = it.face
  const e = el('div', cx('bg-bid', 'bg-abs', f.kind, f.red && 'red', it.first && 'first', it.latest && 'latest', it.alert && 'alert', it.info != null && 'info'), box(it, { fontSize: `${it.font}px`, zIndex: it.z }), null, it.info != null ? { act: 'callinfo', value: it.info } : null)
  if (it.tip) tip(e, it.tip)
  const face = el('div', 'face')
  f.lines.forEach((line, i) => face.append(el('span', i === 1 && f.nt ? 'nt' : null, null, line)))
  e.append(face)
  return e
}

export function renderTrick(it) {
  const e = el('div', cx('bg-trick', 'bg-abs', it.red && 'red', it.lead && 'lead'), box(it, { fontSize: `${it.font}px`, zIndex: it.z }))
  e.append(el('span', 'r', null, it.rank), el('span', 's', null, it.symbol))
  return e
}

export function renderBoard(it) {
  const e = el('div', 'bg-board', box(it, { fontSize: `${it.font}px` }))
  for (const p of ['top', 'right', 'bottom', 'left']) e.append(el('div', cx('bar', p, it.bars[p] && 'vul')))
  e.append(el('div', 'num', null, String(it.number)))
  e.append(el('div', 'd', { ...DEALER_SPOT[it.dealerPos], fontSize: `${Math.round(it.font * 0.6)}px` }, 'D'))
  return e
}

export function renderCounter(it) {
  const e = el('div', 'bg-counter bg-abs', box(it, { fontSize: `${it.font}px` }))
  for (const key of ['them', 'us']) {
    const a = it[key]
    const arm = el('div', cx('arm', key, a.reached && 'reached'), box(a, { paddingBottom: `${a.padBottom}px`, ...(a.padLeft ? { paddingLeft: `${a.padLeft}px` } : {}) }))
    arm.append(el('span', 'n', null, String(a.count)), el('span', 'of', null, `of ${a.need}`))
    e.append(arm)
  }
  return e
}

function chipParts(e, c) {
  e.append(el('span', 'level', null, c.level), el('span', cx('strain', c.red && 'red', c.nt && 'nt'), null, c.strain))
  if (c.doubled) e.append(el('span', 'dbl', null, c.doubled))
  e.append(el('span', 'decl', null, c.declarer))
}

export function renderChip(it) {
  const e = el('div', cx('bg-chip', 'bg-abs', it.open && 'open'), box({ x: it.x, y: it.y, h: it.h }, { fontSize: `${it.font}px` }), null, { act: 'contract' })
  chipParts(e, it)
  return e
}

export function renderResult(it) {
  const e = el('div', 'bg-result bg-abs', box(it, { fontSize: `${it.font}px` }))
  const c = el('div', 'c')
  c.append(document.createTextNode(it.contract.level), el('span', it.contract.red ? 'red' : null, null, it.contract.strain), document.createTextNode(` ${it.contract.declarer}`))
  e.append(c, el('div', 't', null, it.text))
  return e
}

export function renderAuctionGrid(g, compact = false, tiny = false) {
  const t = el('table', cx('auction', compact && 'compact', tiny && 'tiny'))
  const body = el('tbody')
  t.append(body)
  const hr = el('tr')
  for (const c of g.columns) {
    const th = el('th', c.side)
    th.append(el('span', 'seat', null, c.seat), el('span', 'nm', null, c.name))
    hr.append(th)
  }
  body.append(hr)
  for (const row of g.rows) {
    const tr = el('tr')
    for (let i = 0; i < 4; i++) {
      const c = row[i] || { kind: 'empty', side: g.columns[i].side }
      const td = el('td', cx(c.side, c.kind === 'empty' && 'empty', c.kind === 'pass' && 'pass', c.kind === 'double' && 'dbl', c.kind === 'redouble' && 'rdbl', c.red && 'red', c.diverged && 'div', c.kind === 'next' && 'next', c.alert && 'alert', c.info != null && 'info'), null, null, c.info != null ? { act: 'callinfo', value: c.info } : null)
      if (c.tip) tip(td, c.tip)
      td.textContent = c.kind === 'empty' ? '' : c.kind === 'next' ? '?' : c.kind === 'pass' ? 'Pass' : c.lines.join('')
      if (c.source) td.append(el('span', 'src', null, c.source))
      if (c.bba) td.append(el('span', 'bba', null, `BBA ${c.bba}`))
      tr.append(td)
    }
    body.append(tr)
  }
  return t
}

function renderBiddingBox(b) {
  const live = !b.waiting
  const w = el('div', cx('bg-bbox', b.waiting && 'waiting'))
  const lv = el('div', 'rowb levels')
  b.levels.forEach((l) => lv.append(el('span', cx(l < b.minLevel && 'off', l === b.level && 'on'), null, String(l), live && l >= b.minLevel ? { act: 'level', level: l } : null)))
  const st = el('div', 'rowb strains')
  b.strains.forEach((s) => {
    const sp = el('span', cx(s.red && 'red', s.off && 'off'), null, null, live && !s.off ? { act: 'call', call: s.call } : null)
    // the strain alone: the level is the one chosen on the row above
    sp.append(el('span', s.nt ? 'nt' : null, null, s.symbol))
    st.append(sp)
  })
  const calls = el('div', 'rowb calls')
  calls.append(
    el('span', 'pass', null, 'PASS', live ? { act: 'call', call: 'P' } : null),
    el('span', cx('double', !b.canDouble && 'off'), null, 'X', live && b.canDouble ? { act: 'call', call: 'X' } : null),
    el('span', cx('redouble', !b.canRedouble && 'off'), null, 'XX', live && b.canRedouble ? { act: 'call', call: 'XX' } : null),
  )
  w.append(lv, st, calls)
  return w
}

const POLL_BLOCKS = new Set(['pollq', 'answered', 'cardpick', 'answerbox', 'planform', 'tally', 'plantally'])

// A tally row: the answer, a bar, how many, and who (the console).
function renderTallyRow(r) {
  const d = el('div', cx('trow', r.top && 'top'))
  const bar = el('span', 'tbar')
  bar.append(el('span', 'tfill', { width: `${r.pct}%` }))
  d.append(el('span', cx('tlabel', r.red && 'red'), null, r.label), bar, el('span', 'tcount', null, String(r.count)))
  if (r.names) d.append(el('span', 'tnames', null, r.names))
  return d
}
const tallyHead = (b) => {
  const h = el('div', 'thead')
  h.append(el('b', null, null, b.head), el('span', 'tsub', null, b.sub))
  return h
}
const tallyValue = (v) => {
  const e = el('span', cx('ptv', v.top && 'top'), null, v.n)
  e.append(el('i', null, null, `×${v.count}`))
  return e
}

/** A poll's panel blocks (src/core/poll.js). The twin of src/vue/PollBlock.vue. */
function renderPollBlock(b) {
  if (b.type === 'pollq') {
    const d = el('div', 'pollq')
    d.append(el('div', 'plabel', null, b.label), el('div', 'ptext', null, b.text))
    return d
  }
  if (b.type === 'answered') {
    const d = el('div', 'answered')
    d.append(el('span', 'alabel', null, b.label), el('span', cx('avalue', b.red && 'red'), null, b.text))
    if (b.change) d.append(el('span', 'btn plain', null, b.change, { act: 'action', id: 'poll-change' }))
    return d
  }
  if (b.type === 'cardpick') {
    const d = el('div', cx('cardpick', b.hand && 'hand'))
    for (const r of b.rows) {
      const row = el('div', 'cprow')
      row.append(el('span', cx('cpsuit', r.red && 'red'), null, r.symbol))
      r.cards.forEach((c) => row.append(el('span', cx('cpc', r.red && 'red'), null, c.rank, { act: 'card', card: c.code })))
      d.append(row)
    }
    return d
  }
  if (b.type === 'answerbox') {
    // what's typed lives in the input; renderPlan carries it across a redraw (same name and reset)
    const d = el('div', cx('answerbox', b.stack && 'stack'))
    const input = el('input', 'abinput', null, null, { key: b.name || 'answer', reset: b.reset || '' })
    input.type = 'text'
    input.placeholder = b.placeholder || ''
    input.maxLength = b.max || 200
    input.value = b.value || ''
    d.append(input)
    b.buttons.forEach((x) => d.append(el('span', `btn ${x.style || 'plain'}`, null, x.label, { act: 'send', id: x.id })))
    return d
  }
  if (b.type === 'planform') {
    const live = (v) => (b.done ? null : { act: 'plan', value: v })
    const d = el('div', cx('planform', b.done && 'done'))
    const goal = el('div', 'pgoal')
    const line = el('div', 'gline')
    line.append(document.createTextNode(`${b.goalPre} `), el('b', 'gblank', null, (b.goals.find((g) => g.on) || { n: '__' }).n), document.createTextNode(` ${b.goalPost}`))
    const opts = el('div', 'gopts')
    b.goals.forEach((g) => opts.append(el('span', cx('gopt', g.on && 'on'), null, g.n, live(`goal:${g.n}`))))
    goal.append(line, opts)
    const counts = el('div', 'pcounts')
    for (const c of b.cols) {
      const col = el('div', 'pcol')
      col.append(el('span', cx('psym', c.red && 'red'), null, c.symbol), el('span', 'pstep', null, '▲', live(`${c.s}+`)), el('span', 'pn', null, c.n), el('span', 'pstep', null, '▼', live(`${c.s}-`)))
      counts.append(col)
    }
    const tot = el('div', 'pcol total')
    tot.append(el('span', 'psym', null, 'Total'), el('span', 'pn', null, b.total))
    counts.append(tot)
    const techs = el('div', 'ptechs')
    for (const t of b.techs) {
      const row = el('div', 'ptech')
      const suits = el('span', 'tsuits')
      t.suits.forEach((s) => suits.append(el('span', cx('tsuit', s.red && 'red', s.on && 'on'), null, s.symbol, live(`tech:${t.name}:${s.s}`))))
      row.append(el('span', 'tname', null, t.name), suits)
      techs.append(row)
    }
    d.append(goal, el('div', 'phead count', null, b.count), counts, el('div', 'phead develop', null, b.develop), techs)
    if (b.trumps) {
      const tr = el('div', 'ptrumps')
      tr.append(el('span', 'tq', null, 'Draw trumps first?'))
      b.trumps.forEach((t) => tr.append(el('span', cx('gopt', t.on && 'on'), null, t.label, live(`trumps:${t.v}`))))
      d.append(tr)
    }
    if (b.notes) d.append(el('div', 'pnotes', null, b.notes))
    return d
  }
  if (b.type === 'tally') {
    const d = el('div', 'tally')
    d.append(tallyHead(b))
    if (b.none) d.append(el('div', 'tnone', null, b.none))
    b.rows.forEach((r) => d.append(renderTallyRow(r)))
    if (b.waiting) d.append(el('div', 'twait', null, `Not yet: ${b.waiting}`))
    return d
  }
  if (b.type === 'plantally') {
    const d = el('div', 'tally plantally')
    d.append(tallyHead(b))
    if (b.none) d.append(el('div', 'tnone', null, b.none))
    const goal = el('div', 'ptgoal')
    goal.append(el('span', 'ptl', null, `${b.goalPre} … ${b.goalPost}`))
    b.goal.forEach((v) => goal.append(tallyValue(v)))
    const cols = el('div', 'ptcols')
    for (const c of b.cols) {
      const col = el('div', 'ptcol')
      col.append(el('span', cx('psym', c.red && 'red'), null, c.symbol))
      c.values.forEach((v) => col.append(tallyValue(v)))
      cols.append(col)
    }
    const tot = el('div', 'ptcol total')
    tot.append(el('span', 'psym', null, 'Total'))
    b.total.forEach((v) => tot.append(tallyValue(v)))
    cols.append(tot)
    d.append(goal, el('div', 'phead count', null, b.count), cols, el('div', 'phead develop', null, b.develop))
    b.tech.forEach((r) => d.append(renderTallyRow(r)))
    if (b.trumps && b.trumps.length) {
      const tr = el('div', 'ptgoal')
      tr.append(el('span', 'ptl', null, 'Draw trumps first?'))
      b.trumps.forEach((v) => tr.append(tallyValue(v)))
      d.append(tr)
    }
    if (b.notes.length) d.append(el('div', 'phead notes', null, 'Notes'))
    for (const r of b.notes) {
      const n = el('div', 'ptnote')
      n.append(el('span', 'ntext', null, r.text))
      if (r.names) n.append(el('span', 'tnames', null, r.names))
      d.append(n)
    }
    if (b.waiting) d.append(el('div', 'twait', null, `Not yet: ${b.waiting}`))
    return d
  }
  return el('div')
}

function renderPanelBlock(b) {
  if (POLL_BLOCKS.has(b.type)) return renderPollBlock(b)
  if (b.type === 'title') return el('h3', null, null, b.text)
  if (b.type === 'callout') return el('div', 'callout', null, b.text)
  if (b.type === 'text') {
    const d = el('div', 'text')
    b.paragraphs.forEach((para) => d.append(el('p', null, null, para)))
    return d
  }
  if (b.type === 'notice') return el('div', `notice ${b.tone}`, null, b.text)
  if (b.type === 'claim') {
    const d = el('div', 'claimbox')
    d.append(el('div', 'cq', null, b.question))
    const o = el('div', 'options')
    b.options.forEach((x) => o.append(el('span', cx('opt', x.on && 'on'), null, x.value, { act: 'claimtricks', value: x.value })))
    const bt = el('div', 'pbuttons')
    bt.append(el('span', 'btn primary', null, b.send, { act: 'action', id: 'claim-send' }), el('span', 'btn plain', null, 'Cancel', { act: 'action', id: 'claim-cancel' }))
    d.append(o, bt)
    if (b.error) d.append(el('div', 'notice error', null, b.error))
    return d
  }
  if (b.type === 'list') {
    const d = el('div', 'list')
    b.lines.forEach((line) => d.append(el('div', 'li', null, line)))
    return d
  }
  if (b.type === 'auction') return renderAuctionGrid(b)
  if (b.type === 'biddingbox') return renderBiddingBox(b)
  if (b.type === 'tabs') {
    const d = el('div', 'ptabs')
    b.items.forEach((x) => {
      const tab = el('span', cx('ptab', x.id === b.active && 'on', x.planned && 'planned'), null, x.label, { act: 'tab', value: x.id })
      if (x.count) tab.append(el('span', 'count', null, String(x.count)))
      d.append(tab)
    })
    return d
  }
  if (b.type === 'status') {
    const d = el('div', 'statusgrid')
    for (const c of b.cells) {
      const s = el('span', cx('st', c.kind, c.slow && 'slow', c.help && 'help', c.sel && 'sel'), null, null, { act: 'jump', table: c.table })
      tip(s, c.tip)
      s.append(el('span', 'n', null, c.n), el('span', 'c', null, c.code))
      d.append(s)
    }
    return d
  }
  if (b.type === 'dd') {
    const tb = el('table', 'ddt')
    const body = el('tbody')
    tb.append(body)
    const hr = el('tr')
    hr.append(el('th'))
    b.columns.forEach((c) => hr.append(el('th', c.red ? 'red' : null, null, c.symbol)))
    body.append(hr)
    for (const r of b.rows) {
      const tr = el('tr')
      tr.append(el('th', 'seat', null, r.seat))
      r.cells.forEach((c) => tr.append(el('td', c.hit ? 'hit' : null, null, String(c.v))))
      body.append(tr)
    }
    const wrap = el('div', 'ddwrap')
    wrap.append(el('div', 'ddcap', null, 'Double dummy'), tb)
    if (b.par) {
      const pl = el('div', 'ddpar')
      pl.append(el('span', 'pk', null, 'Par'))
      for (const p of b.par.items) {
        const it = el('span', 'pitem')
        it.append(el('span', 'plev', null, p.level), el('span', p.red ? 'psym red' : 'psym', null, p.symbol))
        if (p.x) it.append(el('span', 'px', null, p.x))
        it.append(el('span', 'pby', null, p.by), el('span', 'pres', null, p.result))
        pl.append(it)
      }
      pl.append(el('span', 'pscore', null, b.par.score))
      wrap.append(pl)
    }
    return wrap
  }
  if (b.type === 'options') {
    const d = el('div', cx('options', b.planned && 'planned'))
    if (b.head) d.append(el('div', 'ohead', null, b.head))
    b.items.forEach((x) => d.append(el('span', cx('opt', x.on && 'on'), null, x.label, { act: b.act, value: x.value || x.label })))
    if (b.note) d.append(el('div', 'onote', null, b.note))
    return d
  }
  if (b.type === 'buttons') {
    const d = el('div', 'pbuttons')
    b.items.forEach((x) => d.append(el('span', `btn ${x.style || 'plain'}`, null, x.label, { act: 'action', id: x.id })))
    return d
  }
  return el('div')
}

function renderPiece(p) {
  switch (p.t) {
    case 'brand': return el('span', 'brand', null, p.text)
    case 'heading': return el('span', 'heading', null, p.text)
    case 'title': {
      const e = el('span', 'title')
      e.append(el('b', null, null, p.text))
      if (p.sub) e.append(el('span', 'sub', null, p.sub))
      return e
    }
    case 'boards': {
      const e = el('span', 'boards')
      if (p.intro) e.append(el('span', 'intro', null, 'Intro'))
      for (let n = 1; n <= p.count; n++) e.append(el('i', cx('num', p.marks?.[n], n === p.current && 'current'), null, String(n), { act: 'board', n }))
      return e
    }
    case 'circles': {
      const e = el('span', 'circles')
      if (p.label) e.append(el('span', 'clabel', null, p.label))
      p.marks.forEach((m) => e.append(el('i', `dot ${m}`)))
      return e
    }
    case 'button': { const b = el('span', `btn ${p.style || 'plain'}`, null, p.text, { act: 'action', id: actionId(p) }); if (p.title) { b.dataset.tip = p.title; b.setAttribute('aria-label', p.title) } return b }
    case 'source': {
      const e = el('span', 'source')
      e.append(el('b', null, null, p.text), el('span', 'sub', null, p.sub))
      return e
    }
    case 'pill': return el('span', `pill ${p.tone || 'grey'}`, null, p.text, { act: 'action', id: actionId(p) })
    case 'badge': return el('span', `badge ${p.tone || 'info'}`, null, p.text)
    case 'url': return el('span', 'url', null, p.text)
    case 'avatar': return el('span', 'avatar', null, p.text)
    case 'seg': {
      const e = el('span', 'tabs')
      p.items.forEach((x) => e.append(el('span', x === p.active ? 'tab on' : 'tab', null, x, { act: p.act, value: x.toLowerCase() })))
      return e
    }
    case 'tabs': {
      const e = el('span', 'tabs')
      p.items.forEach((x) => e.append(el('span', x === p.active ? 'tab on' : 'tab', null, x, { act: 'mode', mode: x })))
      return e
    }
    default: return el('span')
  }
}

export function renderChrome(it) {
  const e = el('div', cx('bg-chrome', 'bg-abs', it.layout, it.kind), box(it))
  for (const side of ['left', 'right']) {
    const g = el('div', `grp ${side}`)
    it[side].forEach((p) => {
      const n = renderPiece(p)
      // a piece that's designed but not built yet (`planned: true`) is marked
      if (p.planned) n.classList.add('planned')
      g.append(n)
    })
    e.append(g)
  }
  return e
}

export function renderTextHand(it) {
  const e = el('div', cx('bg-texthand', 'bg-abs', it.alignRight && 'right', it.rich && 'rich', it.inline && 'inline'), box(it, { fontSize: `${it.font}px`, lineHeight: `${it.lh}px` }))
  for (const l of it.lines) {
    const ln = el('div', 'ln')
    ln.append(el('span', cx('s', l.red && 'red'), null, l.symbol))
    if (typeof l.ranks === 'string') ln.append(el('span', 'rk', null, l.ranks))
    else {
      for (const r of l.ranks) {
        const sp = el('span', cx('rk', r.played && 'played', r.playable && 'playable', r.diverged && 'div', r.current && 'cur', r.focus && 'focus'), null, r.rank,
          r.playable ? { act: 'card', card: r.code, seat: it.seat, table: it.table } : r.played ? { act: 'trick', n: r.trick, table: it.table } : null)
        if (r.played) sp.append(el('sup', cx(r.lead && 'lead', r.win && 'win'), null, String(r.trick)))
        ln.append(sp)
      }
    }
    e.append(ln)
  }
  return e
}

export function renderTileHead(it) {
  const e = el('div', cx('bg-tilehead', 'bg-abs', it.watched && 'watched', it.compact && 'compact', it.help && 'help', it.takenOver && 'taken', it.jumped && 'jumped'), box(it), null, { table: it.name })
  // left: what's happening (may clip); right: the buttons (never clip)
  const l = el('span', 'lhs')
  l.append(el('b', null, null, it.name))
  if (it.status) l.append(el('span', cx('tchip', it.status), null, it.status))
  if (it.contract) {
    const c = el('span', 'tchip contract')
    chipParts(c, it.contract)
    l.append(c)
  }
  if (it.takenOver && !it.compact) l.append(el('span', 'tchip taken', null, 'You'))
  if (it.help) l.append(el('span', cx('helpme', it.planned?.help && 'planned'), null, it.compact ? 'Help!' : `Help: ${it.help.name}`))
  if (it.waiting) l.append(el('span', cx('wait', it.waiting.level), null, `${it.waiting.seat} ${it.waiting.text}`))
  if (it.diverged) l.append(el('span', 'tchip div', null, `⚑ ${it.diverged}`))
  const r = el('span', 'rhs')
  if (it.canBid) r.append(el('span', cx('tbtn', it.bidOpen && 'on', it.planned?.bid && 'planned'), null, 'Bid…', { act: 'tilebid' }))
  if (it.canClaim) r.append(el('span', cx('tbtn', it.planned?.claim && 'planned'), null, 'Claim', { act: 'claim' }))
  const rs = el('span', cx('tbtn', 'icon', it.planned?.restart && 'planned'), null, '↺', { act: 'action', id: 'restart' }); tip(rs, 'Restart this deal')
  const u = el('span', cx('tbtn', 'icon', it.planned?.undo && 'planned'), null, '↶', { act: 'action', id: 'undo' }); tip(u, 'Undo the last call or card')
  const m = el('span', cx('tbtn', 'icon', it.menuOpen && 'on'), null, '⋯', { act: 'tilemenu' }); tip(m, 'More for this table')
  r.append(rs, u, m)
  e.append(l, r)
  return e
}

export function renderMenu(it) {
  const e = el('div', 'bg-menu bg-abs', box({ x: it.x, y: it.y, w: it.w }), null, { table: it.table })
  it.entries.forEach((x) => e.append(el('span', cx('mi', x.planned && 'planned'), null, x.label, { act: 'action', id: x.id })))
  return e
}

export function renderPopup(it) {
  const e = el('div', 'bg-popup bg-abs', box(it))
  e.append(el('div', 'ptitle', null, 'Auction'), renderAuctionGrid(it.grid))
  return e
}

const ITEM = {
  chrome: renderChrome,
  tilebody: (it) => el('div', 'bg-tilebody bg-abs', box(it), null, { table: it.table }),
  grid: (it) => { const e = el('div', 'bg-gridbox bg-abs', box(it), null, { table: it.table }); e.append(renderAuctionGrid(it.grid, true, it.tiny)); return e },
  bbox: (it) => { const e = el('div', 'bg-abs', box({ x: it.x, y: it.y }, { zIndex: 45, transform: `scale(${it.scale ?? 1})`, transformOrigin: '0 0' }), null, { table: it.table }); e.append(renderBiddingBox(it)); return e },
  tilehead: renderTileHead,
  menu: renderMenu,
  felt: (it) => el('div', 'bg-felt bg-abs', box(it)),
  frame: (it) => el('div', 'bg-frame bg-abs', box(it)),
  row: (it) => it.cards.map((c) => renderCard(c)),
  side: (it) => it.cards.map((c) => renderCard(c, 'bg-mini')),
  backs: (it) => el('div', 'bg-backs bg-abs', box(it)),
  texthand: renderTextHand,
  label: renderLabel,
  bid: renderBid,
  trick: renderTrick,
  board: renderBoard,
  counter: renderCounter,
  chip: renderChip,
  result: renderResult,
  popup: renderPopup,
  page: renderPage,
}

// the gallery's stand-in for the teacher's page, under a poll card
function renderPage(it) {
  const bg = el('div', 'bg-pagebg bg-abs', box(it))
  const sheet = el('div', 'bg-page bg-abs', box(it.sheet))
  sheet.append(el('h2', null, null, it.title))
  it.lines.forEach((l) => sheet.append(el('p', null, null, l)))
  bg.append(sheet)
  return bg
}

/** Render a plan into `container`, scaled to fit `width` × `height` CSS px. */
export function renderPlan(container, plan, { width, height } = {}) {
  const scale = width ? fitScale(plan.canvas, width, height ?? Infinity) : 1
  const outer = el('div', 'bg-outer', { width: `${plan.canvas.w * scale}px`, height: `${plan.canvas.h * scale}px`, overflow: 'hidden' })
  const stage = el('div', cx('bg-stage', plan.panel?.side === 'bottom' && 'panel-bottom'), { width: `${plan.canvas.w}px`, height: `${plan.canvas.h}px`, transform: `scale(${scale})` })
  let desk = null
  for (const it of plan.items) {
    if (it.type === 'desk') {
      // the console's scrolling desk: tiles go inside it
      const d = el('div', 'bg-desk bg-abs', box(it))
      desk = el('div', 'bg-desk-inner', { height: `${it.contentH}px` })
      d.append(desk)
      stage.append(d)
      continue
    }
    const out = ITEM[it.type] ? ITEM[it.type](it) : null
    const host = it.inDesk && desk ? desk : stage
    if (Array.isArray(out)) host.append(...out)
    else if (out) host.append(out)
  }
  if (plan.panel) {
    const p = el('div', cx('bg-panel bg-abs', plan.panel.floating && 'floating'), box(plan.panel))
    plan.panel.blocks.forEach((b) => p.append(renderPanelBlock(b)))
    stage.append(p)
  }
  outer.append(stage)
  // a redraw keeps what's being typed (and the focus) in a line of text with the same name and reset
  const typed = new Map()
  let focused = null
  for (const i of container.querySelectorAll('input[data-key]')) {
    typed.set(`${i.dataset.key}|${i.dataset.reset}`, i.value)
    if (i === document.activeElement) focused = { k: `${i.dataset.key}|${i.dataset.reset}`, a: i.selectionStart, b: i.selectionEnd }
  }
  container.replaceChildren(outer)
  for (const i of outer.querySelectorAll('input[data-key]')) {
    const k = `${i.dataset.key}|${i.dataset.reset}`
    if (typed.has(k)) i.value = typed.get(k)
    if (focused && focused.k === k) { i.focus(); i.setSelectionRange(focused.a, focused.b) }
  }
  // a jump from the console's status grid scrolls the desk to that table
  if (desk && plan.meta?.deskScroll != null) desk.parentElement.scrollTop = plan.meta.deskScroll
  return outer
}

/** Build the plan and render it. */
export function renderScene(container, scene, opts) {
  return renderPlan(container, buildPlan(scene, opts), opts)
}

/**
 * An interactive table. Handles its own small UI state (the bidding-box level,
 * the auction popup) and reports everything else through `on(event)` — see
 * src/core/events.js for the event shapes. The host decides what a click
 * means (play the card, send the call) and calls `update(scene)`.
 *
 *   const t = createTable(el, scene, { layout: 'wide', viewer: 'S', width: 1200, on: (e) => ... })
 *   t.update(nextScene)
 */
export function createTable(container, scene, opts = {}) {
  let current = scene
  let ui = {}
  let size = { width: opts.width, height: opts.height }
  const draw = () => renderPlan(container, buildPlan(current, { ...opts, ui, interactive: opts.interactive ?? true }), size)
  const onClick = (e) => {
    const ev = eventFrom(e.target, container)
    if (!ev) return
    const next = uiReduce(ui, ev)
    if (next) { ui = next; draw(); return }
    const after = uiAfter(ui)
    if (after !== ui) { ui = after; draw() }
    opts.on?.(ev)
  }
  // Enter in a line of text presses its first button
  const onKey = (e) => {
    if (e.key !== 'Enter' || !e.target.closest?.('.answerbox')) return
    const btn = e.target.closest('.answerbox').querySelector('[data-act="send"]')
    if (btn) { e.preventDefault(); onClick({ target: btn }) }
  }
  container.addEventListener('click', onClick)
  container.addEventListener('keydown', onKey)
  draw()
  return {
    update(next) { current = next; ui = { ...ui, level: null }; draw() },
    resize(width, height) { size = { width, height }; draw() },
    destroy() { container.removeEventListener('click', onClick); container.removeEventListener('keydown', onKey); container.replaceChildren() },
  }
}
