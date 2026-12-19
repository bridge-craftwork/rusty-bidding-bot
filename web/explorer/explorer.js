// The auction explorer: a card for each side, an auction clicked through
// call by call, and for the seat to call every legal call with what it
// means to the engine (WASM `meaning`, its `announcement`). Like GIB's
// bidding definitions browser, for our system and any card.
//
// State lives in the URL's query string (ns, ew, dealer, vul, scoring,
// auction), so a link reproduces the view; each click pushes a history
// entry (back and forward step through the auction). An uploaded card stays
// out of the link. Nothing is fetched: cards and meanings are the WASM's.

import init, * as rbb from '../pkg/rbb_wasm.js'
import { SEAT_NAMES, SUIT_SYMBOLS, auctionComplete } from '../lib/deal.js'
import {
  DEFAULTS, parseLink, linkQuery, seatOf as seatAt, sideOf, nextCalls, callMeaning,
  autoSide, fillPasses, pushCall, truncateTo, humanIndexes, stepBack,
  browserStorage, loadView, saveView, ruleLine, meaningLines, loadCards, saveCard, removeCard, loadPrefs, savePrefs, uploadName, jsonCardSpec, GF_LABELS,
} from '../lib/explorer.js'
import { buildBoardSnapshot } from '../lib/board.js'
import { buildInfo, downloadBoard } from '../lib/board-download.js'
import { sharedRules } from '../lib/live-rules.js'
import { installReport } from '../lib/report-dialog.js'

await init()
const rules = await sharedRules(rbb) // one fetch per page load, at most ~5 s; built-in rules on any failure

const $ = (id) => document.getElementById(id)
const esc = (s) => String(s ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c])

function call(fn, req) {
  try {
    return JSON.parse(rbb[fn](JSON.stringify(req ?? {})))
  } catch (e) {
    return { ok: false, diagnostics: [{ severity: 'error', message: `${fn}: ${e?.message ?? e}` }] }
  }
}

const info = JSON.parse(rbb.info())
const STOCK = rules.stockCards() // the published pack's stock cards when it is in use
const uploads = new Map()
const store = browserStorage()
const meanings = new Map()
const view = loadView(store)

const state = { ...DEFAULTS, ewpass: false, nspass: false, calls: [] }
let engine = null
let engineKey = ''
let diagnostics = []

// ── The link ──────────────────────────────────────────────────────────

function readLink() {
  // The URL wins; what it leaves out is this browser's last choice, then the default.
  const prefs = loadPrefs(store)
  for (const side of ['ns', 'ew']) if (prefs[side] && uploadName(prefs[side]) != null && !uploads.has(prefs[side])) delete prefs[side]
  Object.assign(state, parseLink(location.search, location.hash, { ...DEFAULTS, ...prefs }))
  state.calls = fillPasses(state.dealer, state.calls, autoSide(state))
}

/** Put the state in the address bar: a new history entry when the auction or board changed. */
function writeLink(push) {
  const url = location.pathname + linkQuery(state, loadPrefs(store))
  if (url === location.pathname + location.search && !location.hash) return
  history[push ? 'pushState' : 'replaceState'](null, '', url)
}

/** Cards stored by earlier uploads, ready to pick for either side. */
function loadStoredCards() {
  for (const c of loadCards(store)) uploads.set(`upload:${c.name}`, c.spec)
}

// ── Cards and the engine ──────────────────────────────────────────────

async function cardSpec(name) {
  if (uploads.has(name)) return uploads.get(name)
  if (STOCK.includes(name)) return name
  diagnostics.push(uploadName(name) != null
    ? { severity: 'info', message: `This link uses an uploaded card you don't have (${uploadName(name)}); the default card is used.` }
    : { severity: 'warning', message: `${name} is not a card this build knows; using the default` })
  return null
}

/** Which rules are in use, in the page's footer. */
function showRules() {
  $('rules-id').textContent = `Rules ${rules.describe().text}.`
}

async function prepareEngine() {
  const key = `${state.ns}|${state.ew}`
  if (engine != null && key === engineKey) return
  diagnostics = []
  const ns = (await cardSpec(state.ns)) ?? DEFAULTS.ns
  const ew = (await cardSpec(state.ew)) ?? DEFAULTS.ew
  const r = await rules.createEngine({ cards: { ns, ew } })
  diagnostics.push(...(r.diagnostics ?? []).filter((d) => d.severity !== 'info'), ...rules.diagnostics())
  showRules()
  engine = r.ok ? r.engine : null
  engineKey = key
}

function fillCardSelects() {
  const label = (n) => (uploads.has(n) || STOCK.includes(n) ? n.replace(/^upload:/, '') : `${n.replace(/^upload:/, '')} (not stored here)`)
  for (const side of ['ns', 'ew']) {
    const sel = $(`card-${side}`)
    const recent = [...uploads.keys()]
    const missing = !STOCK.includes(state[side]) && !uploads.has(state[side]) ? [state[side]] : []
    sel.innerHTML = `<optgroup label="Cards">${[...STOCK, ...missing].map((n) => `<option value="${esc(n)}">${esc(label(n))}</option>`).join('')}</optgroup>` +
      (recent.length ? `<optgroup label="Recent cards">${recent.map((n) => `<option value="${esc(n)}">${esc(label(n))}</option>`).join('')}</optgroup>` : '')
    sel.value = state[side]
  }
  $('recent').innerHTML = [...uploads.keys()].map((n) =>
    `<li><span>${esc(n.replace(/^upload:/, ''))}</span><button type="button" class="rm" data-rm="${esc(n)}" aria-label="Remove ${esc(n.replace(/^upload:/, ''))}" title="Remove from recent cards">\u00d7</button></li>`).join('')
  $('recent-box').hidden = !uploads.size
}

// ── The auction ───────────────────────────────────────────────────────

const seatOf = (i) => seatAt(state.dealer, i)

function callHtml(c) {
  if (c === 'Pass') return 'Pass'
  if (c === 'X' || c === 'XX') return c
  const m = /^([1-7])(C|D|H|S|NT)$/.exec(c)
  if (!m) return esc(c)
  return m[2] === 'NT' ? `${m[1]}NT` : `${m[1]}<span class="s-${m[2]}">${SUIT_SYMBOLS[m[2]]}</span>`
}

/** Suit names in a meaning shown with their symbols ("5+ spades" → "5+ ♠"). */
function suitsHtml(text) {
  return esc(text).replace(/!([SHDC])/g, (_, k) => `<span class="s-${k}">${SUIT_SYMBOLS[k]}</span>`).replace(/\b(spade|heart|diamond|club)s?\b/gi, (w, s) => {
    const k = { spade: 'S', heart: 'H', diamond: 'D', club: 'C' }[s.toLowerCase()]
    return `<span class="s-${k}">${SUIT_SYMBOLS[k]}</span>`
  })
}

const request = (calls) => ({ engine, dealer: state.dealer, vul: state.vul, scoring: state.scoring, auction: calls.join(' ') })

// ── Drawing ───────────────────────────────────────────────────────────

function renderAuction() {
  const order = ['W', 'N', 'E', 'S']
  const lead = order.indexOf(state.dealer)
  const auto = autoSide(state)
  const cells = Array(lead).fill('<td></td>')
  state.calls.forEach((c, i) => {
    const isAuto = sideOf(seatOf(i)) === auto
    cells.push(`<td${isAuto ? ' class="auto"' : ''}><button type="button" class="xc past" data-at="${i}" aria-label="${esc(c)}: what it means">${callHtml(c)}</button></td>`)
  })
  const done = auctionComplete(state.calls)
  if (!done) cells.push('<td class="next">?</td>')
  const rows = []
  for (let i = 0; i < cells.length; i += 4) rows.push(`<tr>${cells.slice(i, i + 4).join('')}</tr>`)
  $('auction').innerHTML = `<thead><tr>${order.map((s) => `<th>${s} <span class="side">${esc(state[sideOf(s)].replace(/^upload:/, ''))}</span></th>`).join('')}</tr></thead><tbody>${rows.join('')}</tbody>`
  const any = humanIndexes(state.dealer, state.calls, auto).length > 0
  $('back').disabled = !any
  $('restart').disabled = !any
}

// ── The tooltip on a past call: hover (mouse) or tap, as the next-call list ──

let tipFor = null
let tipPinned = false

/** A call's meaning for the chosen mode: its text, the whole hand (changed keys marked in "both"), the flags. */
function meaningHtml(r) {
  const m = meaningLines(r, view.meaning)
  const mark = view.meaning === 'both'
  const cls = (c) => (mark && c ? ' class="chg"' : '')
  const hand = m.hand
    ? `<div class="hand">${m.hand.keys.map((k) => {
      const label = SUIT_SYMBOLS[k.key] ? `<span class="s-${k.key}">${SUIT_SYMBOLS[k.key]}</span>` : esc(k.key)
      return `<span${cls(k.changed)}>${label}${SUIT_SYMBOLS[k.key] ? '' : ' '}${esc(k.value)}</span>`
    }).join(' ')} ${m.hand.flags.map((f) => `<span${cls(f.changed)}>${esc(f.flag)}</span>`).join(' ')}</div>`
    : ''
  return `${m.text != null ? suitsHtml(m.text) : ''} ${flagChips(r.flags)}${hand}`
}

function tipHtml(i) {
  const r = callMeaning(rbb, engine, state, state.calls.slice(0, i + 1), meanings)
  const line = ruleLine(r, view.showRule)
  const rule = line ? `<div class="reason"><code>${esc(line)}</code></div>` : ''
  return `<div class="tip-head">${SEAT_NAMES[seatOf(i)]}: ${callHtml(state.calls[i])}</div>${meaningHtml(r)}${rule}`
}

function showTip(btn) {
  if (engine == null) return
  const tip = $('tip')
  tip.innerHTML = tipHtml(+btn.dataset.at)
  tip.hidden = false
  const r = btn.getBoundingClientRect()
  const w = tip.offsetWidth
  const left = Math.max(8, Math.min(window.innerWidth - w - 8, r.left + r.width / 2 - w / 2))
  tip.style.left = `${left + window.scrollX}px`
  tip.style.top = `${r.bottom + window.scrollY + 6}px`
  tipFor = btn
}

function hideTip() {
  $('tip').hidden = true
  tipFor = null
  tipPinned = false
}

function flagChips(f) {
  const out = []
  if (f.alert) out.push('<span class="flag alert">Alert</span>')
  if (f.announce) out.push(`<span class="flag announce">Announce: ${esc(f.announce)}</span>`)
  if (f.artificial) out.push('<span class="flag art">Artificial</span>')
  // Forcing status as chips (F1, FG, INV, S/O), as the engine says it; nothing when it says nothing.
  const titles = { F1: 'Forcing one round', FG: 'Game forcing', INV: 'Invitational', 'S/O': 'Sign-off' }
  // Inside a game force every bid below game is forcing: the Forcing and GF badges, from the auction state.
  if (f.gameForce?.gf) {
    out.push(`<span class="flag force">${esc(GF_LABELS.forcing)}</span>`)
    out.push(`<span class="flag force">${esc(GF_LABELS.gf)}</span>`)
  }
  for (const l of f.forcingFlags ?? []) out.push(`<span class="flag force" title="${esc(titles[l] ?? l)}">${esc(l)}</span>`)
  // A slam try invites slam, not game: its own chip, never INV.
  if (f.slamTry) out.push('<span class="flag force" title="Slam try: invites slam">slam try</span>')
  return out.join(' ')
}

function renderCalls(rows, complete, contract) {
  if (complete) {
    $('next-title').textContent = 'Auction over'
    $('calls').innerHTML = `<tbody><tr><td>${contract ? `Contract: ${esc(contract)}` : 'Passed out'}</td></tr></tbody>`
    return
  }
  const seat = seatOf(state.calls.length)
  $('next-title').textContent = `${SEAT_NAMES[seat]} to call (${state[sideOf(seat)].replace(/^upload:/, '')})`
  const showUnknown = $('show-unknown').checked
  const showReason = $('show-reason').checked && view.showRule
  const body = rows
    .filter((r) => showUnknown || r.known)
    .map((r) => {
      const reason = showReason && r.known && r.step.explanation && r.step.explanation !== r.step.announcement
        ? `<div class="reason">${suitsHtml(r.step.explanation)}</div>`
        : ''
      const line = ruleLine(r, view.showRule)
      const rule = line ? `<div class="reason"><code>${esc(line)}</code></div>` : ''
      return `<tr class="${r.known ? '' : 'unknown'}"><td class="call"><button type="button" class="xc" data-call="${esc(r.call)}">${callHtml(r.call)}</button></td>` +
        `<td class="meaning">${meaningHtml(r)}${reason}${rule}</td></tr>`
    })
  $('calls').innerHTML = `<thead><tr><th>Call</th><th>Meaning</th></tr></thead><tbody>${body.join('')}</tbody>`
}

/** The auction so far as a trail of the calls the person made: each steps back to it. */
function renderCrumbs() {
  const crumbs = ['<li><button type="button" class="xc" data-to="0">Start</button></li>']
  for (const i of humanIndexes(state.dealer, state.calls, autoSide(state))) {
    crumbs.push(`<li><button type="button" class="xc" data-to="${i + 1}" title="${SEAT_NAMES[seatOf(i)]}">${callHtml(state.calls[i])}</button></li>`)
  }
  $('crumbs').innerHTML = crumbs.join('')
}

function renderDiagnostics() {
  $('diagnostics').innerHTML = diagnostics.map((d) => `<div class="diag ${esc(d.severity)}">${esc(d.message)}</div>`).join('')
}

let drawing = 0
async function draw(push = true, remember = true) {
  const ticket = ++drawing
  hideTip()
  if (remember) savePrefs(store, state)
  writeLink(push)
  fillCardSelects()
  for (const k of ['dealer', 'vul', 'scoring']) $(k).value = state[k]
  $('show-rule').checked = view.showRule
  $('meaning-mode').value = view.meaning
  $('show-reason').disabled = !view.showRule
  $('ewpass').checked = state.ewpass
  $('nspass').checked = state.nspass
  await prepareEngine()
  if (ticket !== drawing) return
  renderDiagnostics()
  if (engine == null) return
  const read = call('interpret', request(state.calls))
  if (!read.ok) {
    diagnostics.push(...(read.diagnostics ?? []))
    renderDiagnostics()
    return
  }
  renderAuction()
  renderCrumbs()
  $('position').textContent = [read.position?.sides?.ns?.summary, read.position?.sides?.ew?.summary]
    .map((s, i) => (s && s !== 'forcing none' ? `${i ? 'EW' : 'NS'}: ${s}` : ''))
    .filter(Boolean).join(' · ')
  if (read.complete) {
    renderCalls([], true, read.contract && read.contract !== 'Pass' ? `${read.contract} by ${read.declarer}` : null)
    return
  }
  const rows = nextCalls(rbb, engine, state, meanings)
  if (ticket !== drawing) return
  renderCalls(rows, false)
}

// ── Events ────────────────────────────────────────────────────────────

const auto = () => autoSide(state)

document.addEventListener('click', (e) => {
  const past = e.target.closest('button.past')
  if (past) {
    if (tipFor === past && tipPinned) hideTip()
    else { showTip(past); tipPinned = true }
    return
  }
  if (!e.target.closest('#tip')) hideTip()
  const rm = e.target.closest('button[data-rm]')
  if (rm) {
    const key = rm.dataset.rm
    removeCard(store, uploadName(key))
    uploads.delete(key)
    for (const side of ['ns', 'ew']) if (state[side] === key) state[side] = DEFAULTS[side]
    draw()
    return
  }
  const b = e.target.closest('button.xc')
  if (!b) return
  if (b.dataset.call) state.calls = pushCall(state.dealer, state.calls, b.dataset.call, auto())
  else if (b.dataset.to != null) state.calls = truncateTo(state.dealer, state.calls, +b.dataset.to, auto())
  draw()
})
// Hover shows the tooltip for a mouse (a tap's click does it for touch).
document.addEventListener('pointerover', (e) => {
  if (e.pointerType !== 'mouse') return
  const b = e.target.closest('button.past')
  if (b && !tipPinned) showTip(b)
})
document.addEventListener('pointerout', (e) => {
  if (e.pointerType !== 'mouse' || tipPinned) return
  const b = e.target.closest('button.past')
  if (b && !b.contains(e.relatedTarget)) hideTip()
})
document.addEventListener('keydown', (e) => { if (e.key === 'Escape') hideTip() })
$('back').addEventListener('click', () => { state.calls = stepBack(state.dealer, state.calls, auto()); draw() })
$('restart').addEventListener('click', () => { state.calls = fillPasses(state.dealer, [], auto()); draw() })
for (const side of ['ns', 'ew']) {
  $(`card-${side}`).addEventListener('change', (e) => { state[side] = e.target.value; draw() })
}
for (const k of ['dealer', 'vul', 'scoring']) {
  $(k).addEventListener('change', (e) => {
    state[k] = e.target.value
    // The calls belong to seats: a new dealer starts a new auction.
    if (k === 'dealer') state.calls = fillPasses(state.dealer, [], auto())
    draw()
  })
}
// "E/W always pass" and "N/S always pass" are exclusive.
for (const [id, other] of [['ewpass', 'nspass'], ['nspass', 'ewpass']]) {
  $(id).addEventListener('change', (e) => {
    state[id] = e.target.checked
    if (state[id]) state[other] = false
    state.calls = fillPasses(state.dealer, state.calls, auto())
    draw()
  })
}
for (const id of ['show-unknown', 'show-reason']) $(id).addEventListener('change', () => draw(false, false))
$('meaning-mode').addEventListener('change', (e) => { view.meaning = e.target.value; saveView(store, view); draw(false, false) })
$('show-rule').addEventListener('change', (e) => { view.showRule = e.target.checked; saveView(store, view); draw(false, false) })
// ── Importing a card: .bbsa, Bridge-Classroom JSON, or a PDF through convention-card's importer ──

const VENDOR = '../vendor/convention-card/'

/** The import's report and how much of the card Rusty plays, under the upload. */
function showImport(name, diags, cov) {
  const box = $('import-report')
  const rows = diags.map((d) => `<div class="diag ${esc(d.severity)}">${esc(d.message)}</div>`)
  if (cov) {
    const pct = cov.score == null ? null : Math.round(cov.score * 100)
    const list = (title, xs) => (xs?.length ? `<details><summary>${esc(title)} (${xs.length})</summary><p class="hint">${xs.map(esc).join(', ')}</p></details>` : '')
    rows.push(`<div class="cov"><strong>${esc(name)}</strong>: ` +
      (pct == null ? 'no settings switched on.' : `Rusty plays ${pct}% of the settings it switches on (${cov.read?.length ?? 0} read, ${cov.ignored?.length ?? 0} not played).`) +
      `${list('Not played', cov.ignored)}${list('Not on a card field', cov.unmapped)}</div>`)
  }
  box.innerHTML = rows.join('')
  box.hidden = !rows.length
}

/** A card file's text or bytes as the engine's card spec, plus the importer's diagnostics. */
async function readCardFile(f) {
  const name = f.name.replace(/\.(bbsa|json|pdf)$/i, '')
  if (/\.pdf$/i.test(f.name) || f.type === 'application/pdf') {
    // The importer (pdf-lib and the card formats) is loaded only now, from this site.
    const [{ importCard }, { pdfReportDiagnostics }] = await Promise.all([import(VENDOR + 'importCard.js'), import(VENDOR + 'acblPdfImport.js')])
    const card = await importCard(new Uint8Array(await f.arrayBuffer()), { from: 'pdf', name })
    const diags = card.report ? pdfReportDiagnostics(card.report) : [{ severity: 'info', message: card.description || 'Read from the PDF.' }]
    const cardName = card.name || name
    return { spec: { json: { name: cardName, card_data: card.card_data }, name: cardName }, diags }
  }
  const text = await f.text()
  if (/\.json$/i.test(f.name) || /^\s*\{/.test(text)) {
    return jsonCardSpec(text, name, await import(VENDOR + 'importCard.js'))
  }
  return { spec: { bbsa: text, name }, diags: [] }
}

$('card-file').addEventListener('change', async () => {
  const f = $('card-file').files[0]
  if (!f) return
  let read
  try {
    read = await readCardFile(f)
  } catch (err) {
    showImport(f.name, [{ severity: 'error', message: `${f.name}: ${err?.message ?? err}` }], null)
    $('card-file').value = ''
    return
  }
  const { spec, diags } = read
  const key = `upload:${spec.name}`
  uploads.set(key, spec)
  saveCard(store, spec)
  state.ns = key
  $('card-file').value = ''
  // How much of the card Rusty plays: the WASM coverage, as `rbb card coverage` classifies it.
  await prepareEngine()
  const cov = engine == null ? null : call('coverage', { engine, cards: { ns: spec, ew: spec } })
  showImport(spec.name, diags, cov?.ok ? cov.ns : null)
  draw()
})
window.addEventListener('popstate', () => { readLink(); draw(false, false) })

loadStoredCards()
readLink()
draw(false, false)

// ── Save board (JSON): everything on screen as one file (docs/WEB.md, "Saved boards") ──

/** The board as a plain JSON object, `rusty-board/1`. The page has no deal, scenario or BBA auction: those fields are null. */
async function boardSnapshot() {
  await prepareEngine()
  if (engine == null) throw new Error('no engine')
  return buildBoardSnapshot(rbb, { engine, state, uploads, build: await buildInfo(), url: location.href, rules: rules.describe() })
}

$('save-board').addEventListener('click', async () => {
  try {
    const snap = await boardSnapshot()
    downloadBoard(snap)
  } catch (e) {
    diagnostics.push({ severity: 'error', message: `Save board: ${e?.message ?? e}` })
    renderDiagnostics()
  }
})

installReport({ getSnapshot: boardSnapshot, page: 'explorer', deps: { version: info.version } })

window.rustyBiddingBotExplorer = { state: () => ({ ...state, calls: [...state.calls] }), ready: () => drawing, boardSnapshot }
