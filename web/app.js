// The page: draws a Session (lib/tool.js) and turns clicks into Session
// calls. window.rustyBiddingBot drives the same Session, so a program and a
// person see and do the same things.

import init, * as rbb from './pkg/rbb_wasm.js'
import { sharedRules } from './lib/live-rules.js'
import { Session, PARAMS, GLOBAL, DEFAULT_CARDS } from './lib/tool.js'
import { fetchManifest } from './lib/pbs.js'
import { PickerModel, filterScenarios, randomBoard } from './lib/picker.js'
import { readFragment, writeFragment } from './lib/fragment.js'
import { buildSessionSnapshot } from './lib/board.js'
import { closenessLine, CAVEAT } from './lib/closeness.js'
import { buildInfo, downloadBoard } from './lib/board-download.js'
import { installReport } from './lib/report-dialog.js'
import { SEATS, SEAT_NAMES, SUITS, SUIT_SYMBOLS, hcp, redSuits } from './lib/deal.js'
import { chromeOf, chromePlan, parOf, pickLayout, plansOf, readIndex, scoreText } from './lib/scene.js'
import { eventFrom, uiReduce } from './vendor/bridge-gallery/core/index.js'
import { renderPlan } from './vendor/bridge-gallery/js/index.js'

const $ = (id) => document.getElementById(id)
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]))
const SOURCE_URL = 'https://github.com/bridge-craftwork/rusty-bidding-bot/blob/main/'
const BC_CARD = 'BC-21-Intermediate'

await init()

async function loadDealer3() {
  const m = await import('./dealer3/dealer3_wasm.js')
  await m.default()
  return m
}

const extraCards = {}
try {
  const r = await fetch('cards/21_intermediate_card.json')
  if (r.ok) extraCards[BC_CARD] = { json: await r.json() }
} catch { /* the card list simply lacks it */ }

const session = new Session(rbb, { loadDealer3, extraCards, rules: await sharedRules(rbb) })
const uploads = new Map() // select value -> card spec
let manifest = null
let source = 'scenario'
let selected = null // index of the call shown in detail
let lastHash = null
let loading = false
let ui = {} // the shared components' own state: the bidding box's level
let scenario = null // the scenario last chosen in the Deal source dialog

const showRules = () => { $('rules-id').textContent = session.info.rules_text }
showRules()
session.onChange(showRules)

// ── Controls built from PARAMS ─────────────────────────────────────────

const LABELS = {
  rotate: { 0: 'No', 1: '1 seat', 2: '2 seats', 3: '3 seats' },
  view: { all: 'All hands', N: 'North only', E: 'East only', S: 'South only', W: 'West only' },
}
for (const el of document.querySelectorAll('select[data-param]')) {
  const spec = PARAMS.find((p) => p.name === el.dataset.param)
  if (!spec.values) continue
  if (spec.name === 'scoring') el.append(new Option("Board's (MP)", ''))
  for (const v of spec.values) el.append(new Option(LABELS[spec.name]?.[v] ?? String(v), String(v)))
}

function fillCardSelects() {
  for (const side of ['ns', 'ew']) {
    const el = $(`card-${side}`)
    const keep = el.value
    el.textContent = ''
    el.append(new Option("The scenario's card", 'scenario'))
    const stock = document.createElement('optgroup')
    stock.label = 'Practice-Bidding-Scenarios cards'
    for (const n of session.info.stock_cards) stock.append(new Option(n, n))
    el.append(stock)
    const bc = document.createElement('optgroup')
    bc.label = 'Bridge-Classroom cards'
    if (extraCards[BC_CARD]) bc.append(new Option('2/1 Intermediate', BC_CARD))
    el.append(bc)
    if (uploads.size) {
      const up = document.createElement('optgroup')
      up.label = 'Uploaded'
      for (const [v, spec] of uploads) up.append(new Option(spec.name ?? v, v))
      el.append(up)
    }
    const p = session.params[side]
    if (p && typeof p === 'object') {
      const v = `given:${side}`
      if (!uploads.has(v)) uploads.set(v, p)
      el.append(new Option(`${p.name ?? 'Given card'} (given)`, v))
      el.value = v
    } else {
      el.value = p ?? keep ?? 'scenario'
    }
  }
}

function cardValue(v) {
  return uploads.get(v) ?? v
}

function syncControls() {
  const p = session.params
  for (const el of document.querySelectorAll('[data-param]')) {
    const k = el.dataset.param
    if (k === 'ns' || k === 'ew' || k === 'xray') continue
    if (el.type === 'checkbox') el.checked = !!p[k]
    else el.value = p[k] == null ? '' : String(p[k])
  }
  fillCardSelects()
  const b = session.base
  if (b) {
    setSource(b.source === 'deal' ? 'deal' : b.source, { quiet: true })
    if (b.source === 'scenario') {
      scenario = b.scenario
      $('board').value = b.board
    } else if (b.source === 'random') {
      $('seed').value = b.seed
      $('random-board-no').value = b.board
    } else if (b.source === 'script') {
      if ($('script').value !== b.script) $('script').value = b.script
      $('script-seed').value = b.seed
    }
  }
}

for (const el of document.querySelectorAll('[data-param]')) {
  if (el.dataset.param === 'xray') continue // drawn and wired by drawXray
  el.addEventListener('change', async () => {
    const k = el.dataset.param
    let v = el.type === 'checkbox' ? el.checked : el.value
    if (k === 'ns' || k === 'ew') v = cardValue(v)
    if (k === 'scoring' && v === '') v = null
    if (k === 'rotate') v = +v
    await session.setParams({ [k]: v })
  })
}

// ── Deal sources ───────────────────────────────────────────────────────

function setSource(name, { quiet = false } = {}) {
  source = name
  for (const b of document.querySelectorAll('[data-source]')) b.setAttribute('aria-selected', String(b.dataset.source === name))
  for (const s of document.querySelectorAll('.source')) s.hidden = s.dataset.for !== name
  if (!quiet) $('source-error').hidden = true
}
for (const b of document.querySelectorAll('[data-source]')) b.addEventListener('click', () => setSource(b.dataset.source))

/** Load a deal chosen in the dialog: close it, or say there why the deal did not load. */
async function loadFromDialog(input) {
  $('source-error').hidden = true
  await load(input)
  const errors = session.diagnostics.filter((d) => d.severity === 'error')
  if (!errors.length) { $('source-dialog').close(); return }
  $('source-error').textContent = errors.map((d) => d.message + (d.hint ? ` (${d.hint})` : '')).join(' · ')
  $('source-error').hidden = false
}

async function load(input, params = {}) {
  loading = true
  selected = null
  ui = {}
  render()
  try {
    await session.run(input, { stop: 0, ...params })
  } finally {
    loading = false
    syncControls()
    render()
  }
}

function dealRandom(seed) {
  seed ??= Math.floor(Math.random() * 2 ** 31)
  const board = Math.floor(Math.random() * 16) + 1
  return load({ random: true, seed, board })
}

$('deal-random').addEventListener('click', async () => { await dealRandom(); $('source-dialog').close() })
$('deal-seed').addEventListener('click', () => loadFromDialog({ random: true, seed: +$('seed').value || 1, board: +$('random-board-no').value || 1 }))

/** A scenario picked from the list: one of its 500 boards, or a fresh deal from its script. */
function pickScenario(name) {
  scenario = name
  if ($('fresh').checked) return loadFromDialog({ scenarioScript: name, seed: Math.floor(Math.random() * 1e6) + 1 })
  return loadFromDialog({ scenario: name, board: randomBoard() })
}
const boardInput = (n) => {
  const count = session.base?.count ?? 500
  return { scenario, board: ((n - 1) % count + count) % count + 1 }
}
$('go-board').addEventListener('click', () => { if (scenario) loadFromDialog(boardInput(+$('board').value || 1)) })
$('random-board').addEventListener('click', () => { if (scenario) pickScenario(scenario) })

/** The toolbar's ‹ and Next deal, whatever the source. */
function stepDeal(by) {
  const b = session.base
  if (!b || loading) return
  if (b.source === 'scenario') load(boardInput(b.board + by))
  else if (b.source === 'random') dealRandom()
  else if (b.source === 'script') {
    $('script-seed').value = Math.max(1, (+$('script-seed').value || 1) + by)
    load(scriptInput(+$('script-seed').value))
  }
}

// The script as typed, or (unchanged) the scenario's by name, which keeps
// the link short.
function scriptInput(seed) {
  const b = session.base
  const text = $('script').value
  if (b?.scenarioScript && b.script === text) return { scenarioScript: b.scenarioScript, seed }
  return { script: text, seed }
}
$('deal-script').addEventListener('click', () => loadFromDialog(scriptInput(+$('script-seed').value || 1)))
$('deal-own').addEventListener('click', () => {
  const auction = $('deal-auction').value.trim()
  loadFromDialog({ deal: $('deal-text').value.trim(), dealer: $('deal-dealer').value, vul: $('deal-vul').value, ...(auction ? { auction } : {}) })
})

// Cards: upload and download.
$('card-file').addEventListener('change', async () => {
  const f = $('card-file').files[0]
  if (!f) return
  const text = await f.text()
  const name = f.name.replace(/\.(bbsa|json)$/i, '')
  let spec
  if (/\.json$/i.test(f.name) || /^\s*\{/.test(text)) {
    try {
      const j = JSON.parse(text)
      // Bridge-Classroom's export ({schema, name, card_data, ...}) or bare
      // card_data: the engine reads both, and ignores `_bbo_raw` and the
      // like with an info. The card's own name when it has one.
      spec = { json: j, name: j.name || j.card_data?.metadata?.name || j.metadata?.name || name }
    } catch (e) {
      session.diagnostics = [{ severity: 'error', message: `card file: ${f.name} is not JSON: ${e.message}` }]
      render()
      return
    }
  } else {
    spec = { bbsa: text, name }
  }
  const v = `upload:${name}`
  uploads.set(v, spec)
  const v2 = await session.validate(null, { ns: spec })
  session.diagnostics = v2.diagnostics.filter((d) => d.message.startsWith('cards.'))
  fillCardSelects()
  // Give it to the side whose select was last used: North-South by default.
  $('card-ns').value = v
  await session.setParams({ ns: spec })
  $('card-file').value = ''
})

function download(name, text, type) {
  const a = document.createElement('a')
  a.href = URL.createObjectURL(new Blob([text], { type }))
  a.download = name
  a.click()
  setTimeout(() => URL.revokeObjectURL(a.href), 1000)
}

async function exportCard(side, format) {
  const specs = await session.cardSpecs()
  // Read and written in the vocabulary of the rules the engine plays.
  const r = JSON.parse(rbb.exportCard(JSON.stringify({
    card: specs[side], engine: session.engine ?? undefined, exported_at: new Date().toISOString(),
  })))
  if (!r.ok) {
    session.addDiagnostics(r.diagnostics)
    render()
    return
  }
  const base = String(r.name).replace(/[^\w.-]+/g, '_')
  if (format === 'json') {
    // Bridge-Classroom's own export format: {schema, name, description, exportedAt, card_data}.
    download(`${base}.json`, JSON.stringify(r.bridge_classroom, null, 2) + '\n', 'application/json')
  } else {
    download(`${base}.bbsa`, r.bbsa, 'text/plain')
  }
}

// ── The auction controls ───────────────────────────────────────────────

const saveBoard = async () => {
  try {
    downloadBoard(await window[GLOBAL].boardSnapshot())
  } catch (e) {
    session.addDiagnostics([{ severity: 'error', message: `Save board: ${e?.message ?? e}` }])
  }
}

const canBid = () => !loading && !!session.base && !session.complete
const ACTIONS = {
  'bid-next': () => { if (canBid()) { session.bidNext(); selected = null; render() } },
  'bid-end': () => { if (canBid()) { selected = null; session.bidTo('end') } },
  undo: () => { if (!loading && session.calls.length) { selected = null; session.undo() } },
  restart: () => { if (!loading && session.base) { selected = null; session.restart() } },
  xray: () => session.setParams({ xray: session.params.xray ? 0 : 1 }),
  save: saveBoard,
  next: () => stepDeal(1),
  prev: () => stepDeal(-1),
  source: () => { openSource() },
  cards: () => $('cards-dialog').showModal(),
  settings: () => $('settings-dialog').showModal(),
}
const KEYS = { n: 'bid-next', e: 'bid-end', u: 'undo', x: 'xray' }
document.addEventListener('keydown', (e) => {
  if (e.target.closest('input, textarea, select, dialog') || e.metaKey || e.ctrlKey || e.altKey) return
  if (document.querySelector('dialog[open]')) return
  if (KEYS[e.key]) ACTIONS[KEYS[e.key]]()
})

function makeCall(call) {
  if (!canBid()) return
  const r = session.play(call === 'P' ? 'Pass' : call)
  if (!r.ok) session.addDiagnostics(r.diagnostics)
  selected = null
  render()
}

// Clicks on the shared table, toolbar and panel arrive as their events.
function onTable(e) {
  const ev = eventFrom(e.target, $('table'))
  if (!ev) return
  if (ev.type === 'action') { ACTIONS[ev.id]?.(); return }
  if (ev.type === 'call') { makeCall(ev.call); return }
  if (ev.type === 'callinfo') {
    selected = selected === +ev.value ? null : +ev.value
    render()
    return
  }
  const next = uiReduce(ui, ev)
  if (next) { ui = next; render() }
}
$('table').addEventListener('click', onTable)
$('table').addEventListener('keydown', (e) => {
  if ((e.key === 'Enter' || e.key === ' ') && e.target.dataset?.act) { e.preventDefault(); onTable(e) }
})

// Dialogs: the × and a click outside close them.
for (const d of document.querySelectorAll('dialog.sheet')) {
  d.addEventListener('click', (e) => { if (e.target === d || e.target.closest('.sheet-x')) d.close() })
}

// ── Drawing ────────────────────────────────────────────────────────────

function fmtCall(c) {
  if (!c) return ''
  const m = /^([1-7])(C|D|H|S|NT?)$/.exec(c)
  if (!m) return esc(c)
  const s = m[2].startsWith('N') ? 'N' : m[2]
  return s === 'N' ? `${m[1]}NT` : `${m[1]}<span class="s-${s}">${SUIT_SYMBOLS[s]}</span>`
}

function fmtContract(c) {
  if (!c || c === 'Pass') return 'Passed out'
  const m = /^([1-7])(NT|N|S|H|D|C)(X{0,2})$/.exec(c)
  return m ? fmtCall(m[1] + (m[2] === 'N' ? 'NT' : m[2])) + m[3] : esc(c)
}

/** The toolbar's title for the deal, and which of ‹ and Next deal it has. */
function headOf(out) {
  if (loading) return { title: 'Dealing…' }
  if (!out.hands) return { title: 'Choose a deal' }
  const rotated = out.rotate ? ` · rotated ${out.rotate}` : ''
  if (out.source === 'scenario') {
    return { title: manifest?.scenarios[out.scenario]?.label ?? out.scenario, sub: `Board ${out.board} of ${session.base.count ?? 500} · ${out.scoring}${rotated}`, prev: true, next: true }
  }
  if (out.source === 'random') return { title: 'Random deal', sub: `Seed ${session.base.seed} · ${out.scoring}${rotated}`, next: true }
  if (out.source === 'script') {
    const name = session.base.scenarioScript
    return { title: name ? manifest?.scenarios[name]?.label ?? name : 'Dealer script', sub: `Fresh deal ${session.base.seed} · ${out.scoring}${rotated}`, prev: session.base.seed > 1, next: true }
  }
  return { title: 'Your deal', sub: `${out.scoring}${rotated}` }
}

/** What identifies a control across a redraw, to give it the focus back. */
const keyOf = (el) => el?.dataset?.act ? [el.tagName, ...['act', 'id', 'value', 'call', 'level'].map((k) => el.dataset[k] ?? '')].join('|') : null

function drawTable(out) {
  const el = $('table')
  const focused = el.contains(document.activeElement) ? keyOf(document.activeElement) : null
  const width = el.clientWidth
  // Leave a strip under the table, so what is below it is seen to be there.
  const height = Math.max(520, window.innerHeight - el.getBoundingClientRect().top - window.scrollY - 56)
  const layout = pickLayout(width, height)
  const opts = {
    layout, view: session.params.view, head: headOf(out), xray: !!session.params.xray, level: ui.level,
    solving: session.params.dd && out.complete && !out.dd,
  }
  const plans = out.hands ? plansOf(out, opts) : [chromePlan(chromeOf(opts.head, { empty: true }), layout)]
  while (el.children.length > plans.length) el.lastChild.remove()
  while (el.children.length < plans.length) el.append(document.createElement('div'))
  plans.forEach((plan, i) => {
    const outer = renderPlan(el.children[i], plan, { width, height: layout === 'phone' ? undefined : height })
    if (plan.centre) drawCentre(outer.firstChild, plan.centre)
    const at = plan.panel?.blocks.findIndex((b) => b.type === 'meanings') ?? -1
    if (at >= 0) drawMeaningTable(outer.querySelector('.bg-panel').children[at], plan.panel.blocks[at].rows, { flow: plan.flow, done: out.complete })
    if (plan.flow) flowHeight(outer, width / plan.canvas.w)
  })
  el.classList.toggle('busy', loading)
  document.documentElement.style.setProperty('--table-w', `${el.firstChild.firstChild.getBoundingClientRect().width}px`)
  // The calls this page marks: the one being read, yours, and those no rule explains.
  for (const td of el.querySelectorAll('.auction [data-act=callinfo], .mt [data-act=callinfo]')) {
    const i = +td.dataset.value
    const c = out.calls[i]
    td.classList.toggle('sel', readIndex(out, selected) === i)
    td.classList.toggle('you', c.by === 'you')
    td.classList.toggle('norule', c.noRule && c.call !== 'Pass')
  }
  // The shared components are drawn as spans: make the live ones buttons for the keyboard and screen readers.
  for (const b of el.querySelectorAll('[data-act=action], [data-act=call], [data-act=level], .auction [data-act=callinfo], .mt [data-act=callinfo]')) {
    if (b.classList.contains('off')) { b.setAttribute('aria-disabled', 'true'); continue }
    b.tabIndex = 0
    if (!['TD', 'TR'].includes(b.tagName)) b.setAttribute('role', 'button')
    if (focused && keyOf(b) === focused) b.focus({ preventScroll: true })
  }
}

/** The double dummy and par in the middle of the table, as the shared panel block draws them. */
function drawCentre(stage, { x, y, w, scale, block }) {
  const off = document.createElement('div')
  renderPlan(off, { canvas: { w, h: 0 }, items: [], panel: { x: 0, y: 0, w, side: 'right', blocks: [block] } })
  const box = document.createElement('div')
  box.className = 'bg-panel centre-dd'
  Object.assign(box.style, { left: `${x}px`, top: `${y}px`, width: `${w}px`, transform: `translate(-50%, -50%) scale(${scale})` })
  box.append(off.querySelector('.ddwrap'))
  stage.append(box)
}

/**
 * Every call's meaning in the panel, all in sight for a screenshot: the type
 * is as large as fits, and a very long auction also gets a smaller grid.
 * While bidding the bidding box needs its room, so it scrolls instead, to the latest call.
 */
function drawMeaningTable(el, rows, { flow, done }) {
  el.className = 'mt'
  el.innerHTML = rows.length ? `<table><tbody>${rows.map((r) =>
    `<tr data-act="callinfo" data-value="${r.index}"><th class="${r.side}">${r.seat}</th><td class="mc${r.red ? ' red' : ''}">${r.call}${r.alert ? `<sup>${r.alert}</sup>` : ''}</td><td>${redSuits(esc(r.text))}${r.gap ? ' <span class="gap">No rule explains this call.</span>' : ''}</td></tr>`).join('')}</tbody></table>` : ''
  if (flow) { el.style.fontSize = '16px'; return }
  const fits = () => el.scrollHeight <= el.clientHeight + 1
  const shrink = (min) => {
    for (let px = 18; px >= min; px--) { el.style.fontSize = `${px}px`; if (fits()) return true }
    return false
  }
  if (shrink(done ? 13 : 15) || !done) { el.scrollTop = el.scrollHeight; return }
  el.parentElement.querySelector('.auction').classList.add('compact')
  shrink(10)
}

/** A phone's toolbar and panel: as tall as what is in them, not a fixed canvas. */
function flowHeight(outer, scale) {
  const stage = outer.firstChild
  stage.style.height = 'auto'
  Object.assign(stage.firstChild.style, { position: 'static', height: 'auto' })
  outer.style.height = `${stage.offsetHeight * scale}px`
}
let resizing = 0
window.addEventListener('resize', () => {
  cancelAnimationFrame(resizing)
  resizing = requestAnimationFrame(() => drawTable(session.getOutput()))
})

function drawDetail(out) {
  const el = $('call-detail')
  const at = readIndex(out, selected) // the call the panel is showing
  const c = out.calls[at]
  if (!c) {
    el.hidden = true
    return
  }
  const raw = session.calls[at]
  if (out.xray) {
    // The x-ray under the auction says all of this and more.
    el.hidden = true
    return
  }
  const rows = detailRows(c)
  let cands = ''
  if (raw?.candidates?.length) {
    cands = '<details class="cands"><summary>Calls the engine considered</summary><ul>' +
      raw.candidates.slice(0, 20).map((k) => `<li class="${k.outcome === 'chosen' ? 'chosen' : ''}">${fmtCall(k.call)}: ${redSuits(esc(k.explanation))} <em>(${esc(k.outcome)})</em></li>`).join('') +
      '</ul></details>'
  }
  el.innerHTML = `<dl>${rows.map(([k, v]) => `<dt>${k}</dt><dd>${v}</dd>`).join('')}</dl>${cands}`
  el.hidden = false
}

const byText = (by) => by === 'engine' ? "the engine's call" : by === 'you' ? 'your call' : 'given'

function ruleLink(r) {
  if (!r) return ''
  const short = String(r.file).replace(/^.*?conventions\//, '')
  return `<a href="${SOURCE_URL}${esc(r.file)}#L${r.line}" target="_blank" rel="noopener" title="${esc(r.module)} · ${esc(r.file)}:${r.line}">${esc(short)}:${r.line}</a>`
}

/** The rows of a call's detail: what it says, what it shows, its rule. */
function detailRows(c) {
  const rows = [
    ['Call', `${SEAT_NAMES[c.seat]}: ${fmtCall(c.call)} (${byText(c.by)})`],
  ]
  if (c.alert) rows.push([c.alert.kind === 'announce' ? 'Announced' : 'Alerted', redSuits(esc(c.alert.text ?? '(alert)'))])
  if (c.why) rows.push(['Why', redSuits(esc(c.why))])
  if (c.meaning && c.meaning !== c.why) rows.push(['Shows the table', redSuits(esc(c.meaning))])
  if (c.shows) rows.push(['Hand known', redSuits(esc(c.shows))])
  const sure = closenessLine(c.closeness)
  if (sure) rows.push(['How sure', `<span title="${esc(CAVEAT)}">${redSuits(esc(sure))}</span>`])
  if (c.noRule && c.call !== 'Pass') rows.push(['Gap', 'No rule explains this call: outside the engine\'s system here.'])
  else if (c.noRule && c.by === 'engine') rows.push(['Note', 'No rule applied, so the engine passed.'])
  if (c.rule) rows.push(['Rule', `<a href="${SOURCE_URL}${esc(c.rule.file)}#L${c.rule.line}" target="_blank" rel="noopener">${esc(c.rule.module)} · ${esc(c.rule.file)}:${c.rule.line}</a>`])
  return rows
}

// ── The x-ray: the workbench's view of a call ─────────────────────────

const FULL = { hcp: 37, len: 13 }
function fmtRange(r, full) {
  if (!r) return ''
  if (r.min <= 0 && r.max >= full) return '<span class="unk">·</span>'
  return r.min === r.max ? String(r.min) : `${r.min}–${r.max}`
}

function handLine(hand) {
  return hand.split('.').map((cards, i) => `<span class="s-${SUITS[i]}">${SUIT_SYMBOLS[SUITS[i]]}</span>${esc(cards || '—').replace(/T/g, '10')}`).join(' ')
}

/** What every seat had shown, one row a seat (West first, as the auction); `mark` is the caller. */
function knowledgeTable(pos, mark) {
  if (!pos?.knowledge) return ''
  const order = ['W', 'N', 'E', 'S']
  const rows = order.map((s) => {
    const k = pos.knowledge[s]
    if (!k) return ''
    const bal = k.balanced === true ? 'yes' : k.balanced === false ? 'no' : '<span class="unk">·</span>'
    const shown = k.shown?.length
      ? `<details><summary>${k.shown.length}</summary><ul>${k.shown.map((x) => `<li><code>${esc(x)}</code></li>`).join('')}</ul></details>` : ''
    return `<tr${s === mark ? ' class="caller"' : ''}><th>${s}</th><td>${fmtRange(k.hcp, FULL.hcp)}</td>${SUITS.map((x) => `<td>${fmtRange(k.lengths?.[x], FULL.len)}</td>`).join('')}<td>${bal}</td><td class="shown">${shown}</td></tr>`
  }).join('')
  return `<div class="xscroll"><table class="xt know"><thead><tr><th>Seat</th><th>HCP</th>${SUITS.map((x) => `<th><span class="s-${x}">${SUIT_SYMBOLS[x]}</span></th>`).join('')}<th>Bal.</th><th>Shown</th></tr></thead><tbody>${rows}</tbody></table></div>`
}

function sidesLine(pos) {
  if (!pos?.sides) return ''
  return `<p class="sides"><span><strong>N-S</strong> ${esc(pos.sides.ns.summary)}</span><span><strong>E-W</strong> ${esc(pos.sides.ew.summary)}</span></p>`
}

function outcomeClass(o) {
  return o === 'chosen' ? 'chosen' : o === 'outranked' ? 'outranked' : 'fails'
}

/** One call under the x-ray. */
function xrayCall(out, x) {
  const c = out.calls[x.index]
  const view = session.params.view
  const secret = view !== 'all' && view !== x.seat && !out.complete
  const parts = []
  const engine = x.by === 'engine'
    ? ''
    : x.engineCall
      ? ` · the engine would bid ${fmtCall(x.engineCall)}${x.engineCall === x.call ? ' too' : ''}`
      : ''
  // The head names the call: its rows from "why" on.
  parts.push(`<dl>${detailRows(c).slice(1).map(([k, v]) => `<dt>${k}</dt><dd>${v}</dd>`).join('')}</dl>`)
  if (secret) {
    parts.push(`<p class="hint">${SEAT_NAMES[x.seat]}'s hand is hidden (Show: ${SEAT_NAMES[view]} only), and so are the rules weighed for it. What the table knows is below.</p>`)
  } else {
    parts.push(`<p class="holds">${SEAT_NAMES[x.seat]} holds ${handLine(x.hand)} · ${hcp(x.hand)} HCP${engine}</p>`)
    if (x.candidates.length) {
      parts.push('<h4>Candidates, best-ranked first</h4>')
      parts.push(`<div class="xscroll"><table class="xt cands"><thead><tr><th>Call</th><th title="Priority: a higher priority wins outright">Prio</th><th title="Descriptiveness: the share of the hands the caller could hold that the call rules out; higher says more">Descr</th><th>Outcome</th><th>Meaning</th><th>Rule</th></tr></thead><tbody>` +
        x.candidates.map((k) => `<tr class="${outcomeClass(k.outcome)}${k.call === x.call ? ' made' : ''}"><td class="call">${fmtCall(k.call)}</td><td class="num">${k.priority}</td><td class="num">${Number(k.descriptiveness).toFixed(3)}</td><td class="outcome">${esc(k.outcome)}</td><td class="meaning">${esc(k.explanation)}</td><td class="rule">${ruleLink(k.rule)}</td></tr>`).join('') +
        '</tbody></table></div>')
    } else {
      parts.push('<p class="hint">No rule applies here for this hand.</p>')
    }
    if (!x.offered && x.call !== 'Pass') parts.push(`<p class="gap">No rule offers ${fmtCall(x.call)} here.</p>`)
    for (const w of x.warnings) parts.push(`<p class="warn">warning: ${esc(w)}</p>`)
  }
  parts.push('<h4>What each seat had shown before the call</h4>')
  parts.push(knowledgeTable(x.before, x.seat))
  parts.push(sidesLine(x.before))
  return parts.join('')
}

function xrayHead(x) {
  return `Call ${x.index + 1} · ${SEAT_NAMES[x.seat]} ${fmtCall(x.call)} <span class="by">(${byText(x.by)})</span>`
}

function drawXray(out) {
  const el = $('xray')
  const mode = session.params.xray
  el.hidden = !mode || !out.hands
  if (el.hidden) return
  const all = mode === 'all'
  const list = out.xray?.calls ?? []
  const bar = `<div class="xbar"><h3>X-ray</h3><label class="check"><input type="checkbox" data-param="xray" ${all ? 'checked' : ''}> Every call</label></div>`
  let body
  if (!list.length) {
    body = '<p class="hint">No calls yet. Once a call is made, the x-ray shows every rule the engine weighed for it, what each seat had shown and the forcing state.</p>'
  } else if (all) {
    body = list.map((x) => `<details class="xcall" open><summary>${xrayHead(x)}</summary>${xrayCall(out, x)}</details>`).join('')
  } else {
    const x = list[readIndex(out, selected)] ?? list[list.length - 1]
    body = `<div class="xcall"><p class="xhead">${xrayHead(x)}${selected == null ? ' <span class="hint">the last bid; click a call to x-ray it</span>' : ''}</p>${xrayCall(out, x)}</div>`
  }
  el.innerHTML = bar + body
  el.querySelector('input[data-param=xray]').addEventListener('change', (e) => session.setParams({ xray: e.target.checked ? 'all' : 1 }))
}

/** BBA's auction as the engine reads it: the workbench's table. */
function bbaReading(out) {
  const rows = out.xray?.bba
  if (!rows?.length) return ''
  return '<h4>How the engine reads BBA\'s auction</h4><div class="xscroll"><table class="xt reading"><thead><tr><th>#</th><th>Seat</th><th>BBA</th><th>BBA\'s note</th><th>The engine\'s reading</th><th>Engine would bid</th></tr></thead><tbody>' +
    rows.map((r, i) => {
      const read = r.reading?.explanation ? esc(r.reading.explanation) : '<span class="unk">no rule</span>'
      const known = r.reading?.knowledge?.summary ? `<span class="known">${esc(r.reading.knowledge.summary)}</span>` : ''
      const same = r.engineCall === r.call
      return `<tr><td class="num">${i + 1}</td><th>${r.seat}</th><td class="call">${fmtCall(r.call)}</td><td>${esc(r.note ?? '')}</td><td class="meaning">${read} ${ruleLink(r.reading?.rule)}${known}</td><td class="call ${same ? 'same' : 'differs'}">${r.engineCall ? fmtCall(r.engineCall) : ''}</td></tr>`
    }).join('') + '</tbody></table></div>'
}

function drawMeanings(out) {
  const el = $('meanings')
  el.hidden = !session.params.meanings || !out.calls.length
  if (el.hidden) return
  el.innerHTML = out.calls.map((c) => {
    const text = c.meaning ?? c.why ?? ''
    const tag = c.alert ? `<span class="alert-tag">${c.alert.kind === 'announce' ? 'Announced' : 'Alert'}${c.alert.text ? ': ' + esc(c.alert.text) : ''}</span>` : ''
    const gap = c.noRule && c.call !== 'Pass' ? '<span class="gap">no rule explains this call</span>' : ''
    return `<li><span class="seat">${c.seat}</span><span>${fmtCall(c.call)}</span><span>${esc(text)}${tag}${gap}</span></li>`
  }).join('')
}

/** Under the table at the end: what the shared panel has no place for, BBA's auction above all. */
function drawResult(out) {
  const el = $('result')
  const parts = []
  if (out.complete) {
    // The panel's double dummy shows par unless its text is in a form the shared component cannot draw.
    if (out.dd?.par && !parOf(out.dd.par)) parts.push(`<p>Par ${scoreText(out.dd.par.score_ns)} (${esc(out.dd.par.contracts.join('; '))})</p>`)
    if (out.bba) {
      const calls = out.bba.auction.map((c) => fmtCall(c.call) + (c.note ? `<span class="note" title="${esc(c.note)}">*</span>` : '')).join(' ')
      parts.push(`<h2>BBA bid this deal</h2><p class="auction-line">${calls}</p>`)
      if (out.bba.contract) {
        const cm = /^([1-7])(NT|N|S|H|D|C)/.exec(out.bba.contract)
        const t = cm && out.bba.declarer && out.dd?.tricks ? out.dd.tricks[out.bba.declarer][cm[2] === 'N' ? 'NT' : cm[2]] : null
        parts.push(`<p>BBA's contract: ${fmtContract(out.bba.contract)}${out.bba.declarer ? ` by ${SEAT_NAMES[out.bba.declarer]}` : ''}${t != null ? `, ${t} tricks double dummy` : ''}.</p>`)
      }
      const notes = out.bba.auction.filter((c) => c.note)
      if (notes.length) parts.push(`<p class="hint">${notes.map((c) => `${fmtCall(c.call)}: ${esc(c.note)}`).join(' · ')}</p>`)
      parts.push(bbaReading(out))
    }
  }
  el.hidden = !parts.length
  el.innerHTML = parts.join('')
}

function drawCoverage(out) {
  const el = $('coverage')
  const cov = out.coverage
  if (!cov) {
    el.innerHTML = ''
    return
  }
  const side = (k, label) => {
    const c = cov[k]
    if (!c) return ''
    const on = c.read.length + c.ignored.length
    const pct = Math.round(100 * c.score)
    const flag = c.ignored.length
      ? `<span class="flag">${c.ignored.length} setting${c.ignored.length === 1 ? '' : 's'} not played</span>`
      : '<span class="ok">every setting played</span>'
    const list = (items, title) => items.length
      ? `<details><summary>${title} (${items.length})</summary><ul>${items.map((x) => `<li>${esc(x)}</li>`).join('')}</ul></details>` : ''
    return `<div class="cov"><div><span class="name">${label}: ${esc(c.name)}</span></div>
      <div>The rules read ${c.read.length} of the ${on} bidding settings this card switches on (${pct}%): ${flag}.</div>
      ${list(c.ignored, 'Conventions and treatments the engine does not play')}
      ${list(c.unmapped, 'BBA settings with no card field')}
      ${list(c.read, 'Settings the rules read')}
      <div class="dl"><button data-export="${k}:json" title="Download as a Bridge-Classroom convention card">Card JSON</button><button data-export="${k}:bbsa" title="Download as a BBA .bbsa file">.bbsa</button></div></div>`
  }
  el.innerHTML = side('ns', 'N-S') + side('ew', 'E-W')
  for (const b of el.querySelectorAll('[data-export]')) {
    const [k, fmt] = b.dataset.export.split(':')
    b.addEventListener('click', () => exportCard(k, fmt))
  }
}

function drawDiagnostics(out) {
  const el = $('diagnostics')
  const list = out.diagnostics.filter((d) => d.severity !== 'info' || !/bbsa keys have no card field/.test(d.message))
  el.hidden = !list.length
  el.innerHTML = '<h2>Messages</h2><ul>' + list.map((d) =>
    `<li class="${d.severity}"><strong>${d.severity}</strong>${d.line ? ` (line ${d.line}${d.col ? `, col ${d.col}` : ''})` : d.col ? ` (col ${d.col})` : ''}: ${esc(d.message)}${d.hint ? `<span class="hint">${esc(d.hint)}</span>` : ''}</li>`).join('') + '</ul>'
}

function writeHash(out) {
  if (!out.hands || loading) return
  const params = { ...session.params, stop: out.complete ? 'end' : String(out.calls.length) }
  const hash = writeFragment(session.getInput(), params, {
    ns: 'scenario', ew: 'scenario', rotate: 0, stop: 'end', dd: true, view: 'all', meanings: false, xray: 0,
  })
  if (hash !== location.hash) {
    lastHash = hash
    history.replaceState(null, '', location.pathname + location.search + hash)
  }
}

function render() {
  const out = session.getOutput()
  drawTable(out)
  drawXray(out)
  drawDetail(out)
  drawMeanings(out)
  drawResult(out)
  drawCoverage(out)
  drawDiagnostics(out)
  writeHash(out)
}
session.onChange(() => render())

// ── The tool contract: window.rustyBiddingBot ─────────────────────────

window[GLOBAL] = {
  /** Load input (null: keep the deal), apply params, bid to params.stop. */
  async run(input, params) {
    loading = true
    render()
    try {
      return await session.run(input ?? null, params)
    } finally {
      loading = false
      syncControls()
      render()
    }
  },
  /** {ok, diagnostics} without bidding. */
  validate: (input, params) => session.validate(input, params),
  getInput: () => session.getInput(),
  /** Load input into the page; the engine does not bid. */
  async setInput(input) {
    await window[GLOBAL].run(input, { stop: 0 })
    return session.getInput()
  },
  getOutput: () => session.getOutput(),
  /** The board as one plain JSON object, "rusty-board/1" (docs/WEB.md, "Saved boards"). */
  boardSnapshot: async () => buildSessionSnapshot(rbb, session, { build: await buildInfo(), url: location.href }),
  info: session.info,
  defaults: DEFAULT_CARDS,
}

installReport({ getSnapshot: () => window[GLOBAL].boardSnapshot(), page: 'bid-a-deal', deps: { version: session.info.version } })

// ── Start ──────────────────────────────────────────────────────────────

async function fromHash() {
  const f = readFragment(location.hash)
  if (!f) return false
  const { input } = f
  // A link says everything: what it leaves out is the default, not
  // whatever the page had before.
  const params = { ...session.defaultParams(), ...f.params }
  const hasSource = ['scenario', 'scenarioScript', 'script', 'random', 'pbn', 'deal'].some((k) => input[k] != null)
  if (!hasSource) return false
  if (params.rotate != null) params.rotate = +params.rotate
  params.stop ??= 'end'
  await window[GLOBAL].run(input, params)
  return true
}

window.addEventListener('hashchange', () => {
  if (location.hash !== lastHash) fromHash()
})

// The scenario list: the menu's sections, narrowed by the name filter. Arrows
// move through the matches, Enter picks, Escape clears the filter, then closes.
let picker = null
function drawScenarios() {
  const el = $('scenarios')
  if (!picker) return
  const sections = filterScenarios(picker.sections, picker.query)
  const active = picker.query ? picker.matches[picker.active]?.name : null
  el.innerHTML = sections.length
    ? sections.map((s) => `<section><h3>${esc(s.label)}</h3><div>${s.items.map((it) =>
      `<button type="button" data-scenario="${esc(it.name)}" title="${esc(manifest.scenarios[it.name]?.title ?? '')}"${it.name === scenario ? ' aria-current="true"' : ''}${it.name === active ? ' class="active"' : ''}>${esc(it.label)}</button>`).join('')}</div></section>`).join('')
    : '<p class="hint">No matches.</p>'
  el.querySelector('.active')?.scrollIntoView({ block: 'nearest' })
}
function openSource() {
  $('source-error').hidden = true
  drawScenarios()
  $('source-dialog').showModal()
  if (source === 'scenario') {
    $('scenario-filter').focus()
    $('scenarios').querySelector('[aria-current]')?.scrollIntoView({ block: 'center' })
  }
}
$('scenarios').addEventListener('click', (e) => {
  const name = e.target.closest('[data-scenario]')?.dataset.scenario
  if (name) pickScenario(name)
})
$('scenario-filter').addEventListener('input', (e) => {
  if (!picker) return
  picker.type(e.target.value)
  drawScenarios()
})
$('scenario-filter').addEventListener('keydown', (e) => {
  if (!picker || !['ArrowDown', 'ArrowUp', 'Enter', 'Escape'].includes(e.key)) return
  if (!picker.query) return // Escape closes the dialog; nothing to pick from yet
  e.preventDefault()
  const r = picker.key(e.key)
  if (r) e.target.value = ''
  if (r?.pick) { picker.type(''); pickScenario(r.pick) }
  drawScenarios()
})
fetchManifest().then((m) => {
  manifest = m
  picker = new PickerModel(m.sections)
  drawScenarios()
  render()
}).catch((e) => {
  $('scenarios').innerHTML = '<p class="hint">Scenarios did not load.</p>'
  session.addDiagnostics([{ severity: 'warning', message: `scenarios: ${e.message}`, hint: 'Practice-Bidding-Scenarios is read from raw.githubusercontent.com; random deals, scripts and your own deals still work' }])
  render()
})

syncControls()
if (!(await fromHash())) {
  setSource('random', { quiet: true })
  await dealRandom()
}
