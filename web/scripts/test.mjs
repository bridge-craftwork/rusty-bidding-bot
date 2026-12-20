// Smoke tests of the tool contract (lib/tool.js) against the built WASM, in
// Node: run, validate, getInput/getOutput round trips, rotation, undo, the
// dd table. Offline by default; with PBS_DIR=<a Practice-Bidding-Scenarios
// checkout> it also deals a scenario from the local corpus.
//
//   node web/scripts/test.mjs [web/dist]

import { readFile } from 'node:fs/promises'
import assert from 'node:assert/strict'
import { fileURLToPath, pathToFileURL } from 'node:url'
import path from 'node:path'

const here = path.dirname(fileURLToPath(import.meta.url))
const dist = path.resolve(process.argv[2] ?? path.join(here, '..', 'dist'))
const rbb = await import(pathToFileURL(path.join(dist, 'pkg', 'rbb_wasm.js')).href)
await rbb.default({ module_or_path: await readFile(path.join(dist, 'pkg', 'rbb_wasm_bg.wasm')) })
const { Session } = await import(pathToFileURL(path.join(dist, 'lib', 'tool.js')).href)
const { PBS_RAW } = await import(pathToFileURL(path.join(dist, 'lib', 'pbs.js')).href)

let loadDealer3 = null
try {
  const js = path.join(dist, 'dealer3', 'dealer3_wasm.js')
  await readFile(js)
  globalThis.self ??= globalThis
  loadDealer3 = async () => {
    const m = await import(pathToFileURL(js).href)
    await m.default({ module_or_path: await readFile(path.join(dist, 'dealer3', 'dealer3_wasm_bg.wasm')) })
    return m
  }
} catch { /* built without dealer3 */ }

const pbsDir = process.env.PBS_DIR
const fetchImpl = async (url) => {
  if (pbsDir && url.startsWith(PBS_RAW)) {
    try {
      const text = await readFile(path.join(pbsDir, url.slice(PBS_RAW.length)), 'utf8')
      return { ok: true, status: 200, text: async () => text, json: async () => JSON.parse(text) }
    } catch { return { ok: false, status: 404 } }
  }
  return { ok: false, status: 599 }
}

let failed = 0
async function test(name, f) {
  try {
    await f()
    console.log(`ok    ${name}`)
  } catch (e) {
    failed++
    console.log(`FAIL  ${name}\n${e.stack}`)
  }
}

const ex0 = await import(pathToFileURL(path.join(dist, 'lib', 'explorer.js')).href)
const DEAL = 'N:AK52.KJ7.Q94.K83 QJ3.Q95.KJ3.QJ74 T64.AT832.A2.T62 987.64.T8765.A95'

await test('run bids a deal to the end and solves it', async () => {
  const s = new Session(rbb, { fetchImpl, loadDealer3 })
  const out = await s.run({ deal: DEAL, dealer: 'N', vul: 'None' }, { scoring: 'IMP' })
  assert.equal(out.ok, true, JSON.stringify(out.diagnostics))
  assert.equal(out.complete, true)
  assert.equal(out.calls[0].call, '1NT')
  assert.equal(out.calls[0].by, 'engine')
  assert.ok(out.calls[0].why)
  assert.ok(out.contract)
  assert.equal(out.dd.tricks.N.NT + out.dd.tricks.E.NT, 13)
  assert.equal(out.dd.result.contract.replace('NT', 'N'), out.contract.replace('NT', 'N'))
  assert.equal(out.cards.ns, '21GF-DEFAULT')
  assert.ok(out.coverage.ns.read.length > 0)
})

await test('stop, undo, your own call and getInput', async () => {
  const s = new Session(rbb, { fetchImpl })
  let out = await s.run({ deal: DEAL, dealer: 'N' }, { stop: 1 })
  assert.equal(out.calls.length, 1)
  assert.equal(out.complete, false)
  assert.equal(out.next, 'E')
  const r = s.play('2C')
  assert.equal(r.ok, true, JSON.stringify(r))
  assert.equal(s.getInput().auction, '1NT 2C')
  const bad = s.play('1C')
  assert.equal(bad.ok, false)
  assert.ok(bad.diagnostics[0].message.includes('not legal'))
  s.undo()
  assert.equal(s.calls.length, 1)
  assert.equal(s.getInput().auction, undefined)
  s.bidTo('end')
  out = s.getOutput()
  assert.equal(out.complete, true)
})

await test('input auction is forced; rotation turns the deal', async () => {
  const s = new Session(rbb, { fetchImpl })
  let out = await s.run({ deal: DEAL, dealer: 'N', vul: 'NS', auction: '1C' }, { rotate: 0 })
  assert.equal(out.calls[0].by, 'forced')
  assert.equal(out.calls[0].call, '1C')
  out = await s.run(null, { rotate: 1 })
  assert.equal(out.dealer, 'E')
  assert.equal(out.vul, 'EW')
  assert.equal(out.hands.E, 'AK52.KJ7.Q94.K83')
  assert.equal(out.calls[0].call, '1C')
  assert.equal(out.calls[0].seat, 'E')
})

await test('validate reports problems in the contract shape', async () => {
  const s = new Session(rbb, { fetchImpl })
  const v = await s.validate({ deal: 'N:AK52.KJ7.Q94 x y z', auction: '1NT 1C' }, { scoring: 'rubber', bogus: 1 })
  assert.equal(v.ok, false)
  for (const x of v.diagnostics) {
    assert.ok(['error', 'warning', 'info'].includes(x.severity))
    assert.equal(typeof x.message, 'string')
  }
  assert.ok(v.diagnostics.some((x) => x.message.startsWith('params.scoring')))
  assert.ok(v.diagnostics.some((x) => x.message.startsWith('params.bogus')))
  const good = await s.validate({ deal: DEAL, dealer: 'S', auction: '1NT Pass 2C' }, { scoring: 'IMP' })
  assert.equal(good.ok, true, JSON.stringify(good.diagnostics))
})

await test('random deals are reproducible from the seed', async () => {
  const a = await new Session(rbb, { fetchImpl }).run({ random: true, seed: 7, board: 3 }, { stop: 0 })
  const b = await new Session(rbb, { fetchImpl }).run({ random: true, seed: 7, board: 3 }, { stop: 0 })
  assert.equal(a.deal, b.deal)
  assert.equal(a.dealer, 'S')
  assert.equal(a.vul, 'EW')
})

await test('a Bridge-Classroom card and an uploaded .bbsa', async () => {
  const card = JSON.parse(await readFile(path.join(dist, 'cards', '21_intermediate_card.json'), 'utf8'))
  const bbsa = JSON.parse(rbb.exportCard(JSON.stringify({ card: 'Precision' }))).bbsa
  const s = new Session(rbb, { fetchImpl })
  const out = await s.run({ deal: DEAL, dealer: 'N' }, { ns: { json: card }, ew: { bbsa, name: 'My Precision' } })
  assert.equal(out.ok, true, JSON.stringify(out.diagnostics))
  assert.equal(out.cards.ns, '2/1 Intermediate')
  assert.equal(out.cards.ew, 'My Precision')
  assert.ok(Array.isArray(out.coverage.ew.ignored))
})

await test('a Bridge-Classroom export, as its "Export content" writes it', async () => {
  // A small synthetic export: the wrapper, a raw BBO record and one setting.
  const exported = {
    schema: 'bridge-classroom/card_data@v1', name: 'Pat and Sam', description: 'Imported from BBO',
    exportedAt: '2026-09-28T20:04:58.311Z',
    card_data: { metadata: { name: 'Pat and Sam' }, _bbo_raw: { conventions: { '1NStayman': 'y' } },
      notrump: { stayman: { play: true } } },
  }
  const out = await new Session(rbb, { fetchImpl }).run({ deal: DEAL, dealer: 'N' }, { ns: { json: exported } })
  assert.equal(out.ok, true, JSON.stringify(out.diagnostics))
  assert.equal(out.cards.ns, 'Pat and Sam')
  assert.ok(out.coverage.ns.read.includes('bidding_conventions/stayman'))
  // Written back out in the same wrapper, which reads back as the same card.
  const r = JSON.parse(rbb.exportCard(JSON.stringify({ card: { json: exported }, exported_at: 'now' })))
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics))
  assert.equal(r.bridge_classroom.schema, 'bridge-classroom/card_data@v1')
  assert.equal(r.bridge_classroom.name, 'Pat and Sam')
  assert.deepEqual(r.bridge_classroom.card_data._bbo_raw, exported.card_data._bbo_raw)
  const again = JSON.parse(rbb.exportCard(JSON.stringify({ card: { json: r.bridge_classroom } })))
  assert.deepEqual(again.json, r.json)
})

if (loadDealer3) {
  await test('a dealer3 script deals', async () => {
    const s = new Session(rbb, { fetchImpl, loadDealer3 })
    const script = '# convention-card-ns: Precision\ndealer south\ncondition hcp(south) >= 16 && hcp(south) <= 21\n'
    const out = await s.run({ script, seed: 3 }, { stop: 1 })
    assert.equal(out.ok, true, JSON.stringify(out.diagnostics))
    assert.equal(out.dealer, 'S')
    assert.equal(out.cards.ns, 'Precision')
    const v = await s.validate({ script: 'condition hcp(north) >=' })
    assert.equal(v.ok, false)
  })
}

await test('the WASM takes a rule set and its card vocabulary at run time', async () => {
  const J = (name, req) => JSON.parse(rbb[name](JSON.stringify(req)))
  const ruleSet = (rule) => ({
    manifest: 'name = "demo"\nlanguage = 1\n',
    fields: '[demo]\n"strong_nt" = { kind = "bool", label = "1NT", default = true }\n' +
      '"nt_min" = { kind = "int", label = "1NT minimum", min = 10, max = 20, default = 15 }\n',
    bbsa_map: '',
    rules: {
      'demo/one-nt.bid': 'module demo "Demo"\n  card   demo.strong_nt\n  param  lo = demo.nt_min default 15\n\n' +
        `when opening\n${rule}\n`,
    },
  })
  const RULE = '  1N  "Demo 1NT"  shows hcp=lo..17, balanced'

  const v = J('validate', ruleSet(RULE))
  assert.equal(v.ok, true, JSON.stringify(v.diagnostics))
  assert.equal(v.rule_set.modules, 1)
  assert.equal(v.rule_set.name, 'demo')

  const e = J('createEngine', { ...ruleSet(RULE), cards: { ns: { json: { demo: { nt_min: 15 } } } } })
  assert.equal(e.ok, true, JSON.stringify(e.diagnostics))
  assert.deepEqual(e.ns.modules, ['demo'])
  const r = J('bid', { engine: e.engine, hand: 'AK52.KJ7.Q94.K83', dealer: 'N', auction: '' })
  assert.equal(r.call, '1NT')
  assert.equal(r.rule.file, 'demo/one-nt.bid')
  // The card's own field, in the rule set's vocabulary.
  const high = J('createEngine', { ...ruleSet(RULE), cards: { ns: { json: {} }, set: ['demo.nt_min=17'] } })
  assert.equal(J('bid', { engine: high.engine, hand: 'AK52.KJ7.Q94.K83', dealer: 'N' }).call, 'Pass')
  // The embedded rules still bid as before.
  const std = J('bid', { cards: { ns: '21GF-DEFAULT' }, hand: 'AK52.KJ7.Q94.K83', dealer: 'N' })
  assert.equal(std.rule.file, 'rules/notrump/one-nt.bid')

  // Compile errors and unknown terms come back with file and line.
  const bad = J('validate', ruleSet('  1N  "Demo"  shows hcpx>=15'))
  assert.equal(bad.ok, false)
  const err = bad.diagnostics.find((x) => x.severity === 'error')
  assert.equal(err.file, 'demo/one-nt.bid')
  assert.equal(err.line, 6)
  assert.match(err.message, /^rules: demo\/one-nt\.bid:6: /)
  const noEngine = J('createEngine', { ...ruleSet('  1N  "Demo"  shows hcpx>=15'), cards: { ns: { json: {} } } })
  assert.equal(noEngine.engine, null)
})

await test('x-ray: the candidates, the table before each call, and the deep link', async () => {
  const s = new Session(rbb, { fetchImpl })
  let out = await s.run({ deal: DEAL, dealer: 'N', vul: 'None', auction: '1C' }, { stop: 3 })
  assert.equal(out.xray, null, 'off by default')
  out = await s.run(null, { xray: true, stop: 3 })
  assert.equal(s.params.xray, 1, 'true is read as 1')
  assert.equal(out.xray.calls.length, out.calls.length)
  // The engine's own call: its candidates, best-ranked first, the chosen one on top.
  const own = out.xray.calls[1]
  assert.equal(own.by, 'engine')
  assert.equal(own.seat, 'E')
  assert.equal(own.engineCall, own.call)
  assert.equal(own.candidates.find((k) => k.outcome === 'chosen')?.call, own.call)
  assert.ok(own.candidates.every((k) => typeof k.priority === 'number' && typeof k.descriptiveness === 'number' && k.rule.file && k.rule.line))
  assert.ok(own.candidates.some((k) => /^hand fails/.test(k.outcome)), 'some rules fail for this hand')
  // Before East's call, North has opened 1C: shown, with each side's state.
  assert.deepEqual(Object.keys(own.before.knowledge).sort(), ['E', 'N', 'S', 'W'])
  assert.ok(own.before.knowledge.N.hcp.min >= 10, JSON.stringify(own.before.knowledge.N))
  assert.ok(['none', 'round', 'game'].includes(own.before.sides.ns.forcing))
  assert.equal(typeof own.before.sides.ew.summary, 'string')
  assert.ok(own.reading && 'explanation' in own.reading)
  // A given call: what the engine would have bid with that hand there.
  const given = out.xray.calls[0]
  assert.equal(given.by, 'forced')
  assert.equal(given.engineCall, '1NT')
  assert.equal(given.offered, true)
  assert.equal(given.before.knowledge.N.hcp.min, 0, 'nothing shown before the first call')
  assert.ok(out.xray.now.sides.ns.summary.includes('forcing'))
  // Every call; then off again.
  out = await s.run(null, { xray: 'all', stop: 3 })
  assert.equal(out.xray.calls.length, 3)
  assert.equal((await s.validate(null, { xray: 'sometimes' })).ok, false)
  assert.equal((await s.validate(null, { xray: '1' })).ok, true)
  // The fragment carries it, and reads back.
  const { writeFragment, readFragment } = await import(pathToFileURL(path.join(dist, 'lib', 'fragment.js')).href)
  const hash = writeFragment(s.getInput(), { ...s.params, xray: 1 }, { xray: 0 })
  assert.match(hash, /(^#|&)xray=1(&|$)/)
  assert.equal(readFragment(hash).params.xray, '1')
  assert.doesNotMatch(writeFragment(s.getInput(), { ...s.params, xray: 0 }, { xray: 0 }), /xray/)
  out = await s.run(null, { xray: 0 })
  assert.equal(out.xray, null)
})

await test('the WASM bid and interpret give the position', async () => {
  const J = (name, req) => JSON.parse(rbb[name](JSON.stringify(req)))
  const r = J('bid', { cards: { ns: '21GF-DEFAULT' }, hand: 'T64.AT832.A2.T62', dealer: 'N', auction: '1NT Pass' })
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics))
  assert.equal(r.position.knowledge.N.hcp.min, 15)
  assert.ok(Array.isArray(r.warnings))
  const i = J('interpret', { cards: { ns: '21GF-DEFAULT' }, dealer: 'N', auction: '1C Pass 1H' })
  assert.equal(i.position.sides.ns.forcing, 'round')
  assert.equal(i.position.sides.ns.forcing_by, 'S')
})

await test('the practice-table loop: bots, a human, the fallback for a call with no rule', async () => {
  const J = (name, req) => JSON.parse(rbb[name](JSON.stringify(req)))
  const engine = J('createEngine', { cards: { ns: '21GF-DEFAULT' } }).engine
  // North and East are human; South and West are bots. After 1C (4NT) no
  // rule covers South's hand.
  const board = {
    engine, dealer: 'N', vul: 'None', scoring: 'IMP', bots: ['S', 'W'],
    hands: { S: 'AK52.KJ7.Q94.K83', W: 'QJ3.Q95.KJ3.QJ74' },
  }
  const humans = ['1C', '4NT', 'Pass', 'Pass', 'Pass', 'Pass']
  const fallback = () => 'Pass'           // stands in for BBA
  const log = []
  let calls = []
  const who = []                          // the table keeps who made each call
  let r
  for (let round = 0; round < 20; round++) {
    r = J('auction', { ...board, auction: calls })
    assert.equal(r.ok, true, JSON.stringify(r.diagnostics))
    for (const c of r.calls) {
      assert.equal(c.index, calls.length)
      calls.push(c.call)
      who.push('rusty')
    }
    assert.deepEqual(r.steps.map((s) => s.call), calls)
    if (r.stop.reason === 'complete') break
    if (r.stop.reason === 'no_rule') {
      log.push({ rules_id: r.rules_id, seat: r.stop.seat, index: r.stop.index, auction: r.stop.auction.join(' ') })
      calls.push(fallback(r.stop.auction))
      who.push('fallback')
    } else {
      assert.equal(r.stop.reason, 'human_to_call')
      calls.push(humans.shift())
      who.push('human')
    }
  }
  assert.equal(r.complete, true)
  assert.equal(r.stop.index, calls.length)
  assert.deepEqual(log[0], { rules_id: r.rules_id, seat: 'S', index: 2, auction: '1C 4NT' })
  // The last response reads every call, whoever made it.
  assert.equal(r.steps.length, calls.length)
  assert.deepEqual(who.slice(0, 4), ['human', 'human', 'fallback', 'rusty'])
  // A mouseover: one call's meaning, the same as the reading above.
  const m = J('meaning', { engine, dealer: 'N', vul: 'None', scoring: 'IMP', auction: calls, index: 3 })
  assert.equal(m.ok, true, JSON.stringify(m.diagnostics))
  assert.equal(m.known, true)
  assert.equal(m.step.explanation, r.steps[3].explanation)
  assert.deepEqual(m.step.knowledge, r.steps[3].knowledge)
  const unknown = J('meaning', { engine, dealer: 'N', auction: '2C 3NT Pass 7C' })
  assert.equal(unknown.known, false)
  assert.equal(unknown.step.explanation, null)
})

await test('the status page: status.json parses and every tile has a status', async () => {
  const { checkData, STATUS } = await import(pathToFileURL(path.join(dist, 'status', 'legend.js')).href)
  const data = JSON.parse(await readFile(path.join(dist, 'status', 'status.json'), 'utf8'))
  assert.deepEqual(checkData(data), [])
  assert.ok(data.tiles.length > 50)
  // Every section the page draws has tiles, and the legend's statuses
  // are the ones the generator writes.
  for (const s of data.sections) assert.ok(data.tiles.some((t) => t.section === s.id), s.id)
  assert.ok(data.tiles.every((t) => STATUS.some((s) => s.code === t.status)))
  const html = await readFile(path.join(dist, 'status.html'), 'utf8')
  assert.match(html, /src="status\/status\.js"/)
  assert.match(await readFile(path.join(dist, 'index.html'), 'utf8'), /href="status\.html"/)
})

await test('the Brill page: brill-dd.json parses, sessions and deployments are well formed', async () => {
  const data = JSON.parse(await readFile(path.join(dist, 'brill', 'brill-dd.json'), 'utf8'))
  const events = new Set(data.events.map((e) => e.id))
  assert.ok(data.rows.length > 0)
  for (const r of data.rows) {
    assert.match(r.date, /^\d{4}-\d\d-\d\d$/)
    assert.ok(events.has(r.event), r.event)
    assert.ok(r.scoring === 'IMP' || r.scoring === 'MP')
    assert.equal(typeof r.actual, 'number')
    assert.ok(r.dd === null || typeof r.dd === 'number')
    assert.ok(r.rank >= 1 && r.rank <= r.field, `${r.date} ${r.event}`)
  }
  let benSeen = false
  for (const d of data.deployments) {
    assert.match(d.date, /^\d{4}-\d\d-\d\d$/)
    assert.ok(d.kind === 'bidding' || d.kind === 'play', d.kind)
    assert.ok(d.label && d.what)
    // The versions in force: BEN's from the first BEN entry on, Rusty's on
    // every bidding entry (the deployment and period tables name both).
    assert.equal(typeof d.in_force, 'object', `${d.date} ${d.label}: in_force`)
    if (d.kind === 'play') { assert.ok(d.ben, `${d.date} ${d.label}: ben`); benSeen = true }
    if (d.kind === 'bidding') assert.ok(d.in_force.rbb, `${d.date} ${d.label}: in_force.rbb`)
    if (benSeen) assert.ok(d.in_force.ben, `${d.date} ${d.label}: in_force.ben`)
    if (d.confidence === 'recorded') assert.ok(d.started_at && Number.isInteger(d.recorded_id), d.label)
  }
  const field = JSON.parse(await readFile(path.join(dist, 'brill', 'brill-field.json'), 'utf8'))
  assert.ok(field.entrants.some((e) => e.name === field.us), 'the field ranking names us')
  for (const e of field.entrants) {
    for (const k of ['imp_all', 'mp_all', 'rusty_minus']) {
      if (e[k]) assert.ok(typeof e[k][0] === 'number' && e[k][2] > 0, `${e.name} ${k}`)
    }
  }
  for (const a of field.regulars) for (const b of field.regulars) if (a !== b) assert.ok(field.matrix[a][b], `${a} - ${b}`)
  const times = JSON.parse(await readFile(path.join(dist, 'brill', 'brill-times.json'), 'utf8'))
  assert.ok(times.entrants.some((e) => e.name === times.us), 'the response times name us')
  for (const e of times.entrants) assert.ok(Number.isFinite(e.median_ms) && e.tables >= 100, `${e.name} times`)
  for (const d of times.rusty) assert.ok(d.date && d.events.length, `rusty times ${d.date}`)
  const html = await readFile(path.join(dist, 'brill.html'), 'utf8')
  assert.match(html, /src="brill\/brill\.js"/)
  for (const page of ['index.html', 'status.html', 'explorer.html', 'validate.html']) {
    assert.match(await readFile(path.join(dist, page), 'utf8'), /href="brill\.html"/, page)
  }
})

await test('explorer: 1NT lists the next calls, 2C is Stayman, the link round-trips', async () => {
  const ex = await import(pathToFileURL(path.join(dist, 'lib', 'explorer.js')).href)
  const info = JSON.parse(rbb.info())
  const made = JSON.parse(rbb.createEngine(JSON.stringify({ cards: { ns: '21GF-DEFAULT', ew: '21GF-GIB' } })))
  assert.equal(made.ok, true, JSON.stringify(made.diagnostics))
  assert.ok(info.stock_cards.includes('21GF-DEFAULT'))
  const state = { ...ex.DEFAULTS, calls: ['1NT', 'Pass'] }
  const rows = ex.nextCalls(rbb, made.engine, state)
  assert.equal(rows[0].call, 'Pass')
  assert.ok(rows.some((r) => r.call === '7NT'), 'all higher bids are offered')
  const c2 = rows.find((r) => r.call === '2C')
  assert.ok(c2.known, '2C has a meaning')
  assert.match(c2.step.announcement + c2.step.explanation, /Stayman/i)
  assert.equal(c2.flags.artificial, true)
  assert.ok(c2.flags.alert || c2.flags.announce || c2.flags.artificial)
  assert.match(c2.rule, /\.bid:\d+$/, 'the rule is a file:line')
  assert.ok(rows.some((r) => !r.known), 'some calls have no meaning in the system')
  // The link: a query string that parses back to the same state; old fragments still read.
  const q = ex.linkQuery({ ...state, vul: 'All', dealer: 'S', calls: ['1NT', 'Pass', '2C'] })
  assert.equal(q, '?dealer=S&vul=All&auction=1N-P-2C')
  assert.deepEqual(ex.parseLink(q), { ...ex.DEFAULTS, dealer: 'S', vul: 'All', ewpass: false, nspass: false, calls: ['1NT', 'Pass', '2C'] })
  assert.equal(ex.linkQuery({ ...ex.DEFAULTS, calls: [] }), '')
  assert.deepEqual(ex.parseLink('', '#auction=1H-P-2N').calls, ['1H', 'Pass', '2NT'])
  assert.deepEqual(ex.legalCalls('N', ['1NT']).slice(0, 2), ['Pass', 'X'])
  assert.equal(ex.legalCalls('N', ['1NT', 'Pass']).includes('X'), false, 'no double of partner')
  const html = await readFile(path.join(dist, 'explorer.html'), 'utf8')
  assert.doesNotMatch(html + await readFile(path.join(dist, 'explorer', 'explorer.js'), 'utf8'), /fetchBbsa|fetch\(|href="https?:\/\/(?!github\.com)/, 'no external fetches')
})

await test('explorer: the saved board is a plain rusty-board/1 object, and the filename is safe', async () => {
  const { buildBoardSnapshot, boardFilename, BOARD_FORMAT } = await import(pathToFileURL(path.join(dist, 'lib', 'board.js')).href)
  assert.equal(BOARD_FORMAT, 'rusty-board/1')
  assert.equal(boardFilename({ scenario: 'Smolen / 2C?', board: 7 }), 'rusty-board-Smolen_2C-7.json')
  assert.equal(boardFilename({ scenario: null, board: null }), 'rusty-board-custom.json')
  assert.equal(boardFilename({ scenario: '../../x', board: 3 }), 'rusty-board-x-3.json')
  const stock = JSON.parse(rbb.exportCard(JSON.stringify({ card: '21GF-DEFAULT' })))
  const uploads = new Map([['upload:My card', { json: stock.json, name: 'My card' }]])
  const state = { ...ex0.DEFAULTS, ns: 'upload:My card', dealer: 'N', vul: 'All', scoring: 'IMP', calls: ['1NT', 'Pass', '2C', 'Pass'], ewpass: true, nspass: false }
  const made = JSON.parse(rbb.createEngine(JSON.stringify({ cards: { ns: uploads.get('upload:My card'), ew: state.ew } })))
  assert.equal(made.ok, true, JSON.stringify(made.diagnostics))
  const snap = buildBoardSnapshot(rbb, {
    engine: made.engine, state, uploads, now: '2026-12-17T12:00:00.000Z', url: 'http://127.0.0.1:8080/explorer.html?auction=1N-P-2C-P',
    build: { pack_source_commit: 'a'.repeat(40), rules_number: 48 },
    board: { scenario: 'Stayman', board: 4, deal: DEAL },
  })
  assert.deepEqual(JSON.parse(JSON.stringify(snap)), snap, 'serialises and reads back equal')
  assert.equal(snap.format, 'rusty-board/1')
  assert.equal(snap.saved_at, '2026-12-17T12:00:00.000Z')
  assert.match(snap.rbb.version, /^\d+\.\d+/)
  assert.ok(snap.rbb.rules_id)
  assert.equal(snap.rbb.rules_number, 48)
  assert.equal(snap.rbb.pack_source_commit, 'a'.repeat(40))
  assert.deepEqual({ ...snap.board }, { deal: DEAL, scenario: 'Stayman', board: 4, dealer: 'N', vul: 'All', scoring: 'IMP', rotate: 0 })
  assert.equal(snap.cards.ns.kind, 'uploaded')
  assert.equal(snap.cards.ns.name, 'My card')
  assert.ok(snap.cards.ns.upload.json)
  assert.ok(snap.cards.ns.card_json)
  assert.equal(snap.cards.ew.kind, 'stock')
  assert.equal(snap.cards.ew.upload, null)
  assert.ok(snap.cards.ew.card_json)
  assert.deepEqual(snap.set, [])
  assert.equal(snap.auction.text, '1NT Pass 2C Pass')
  assert.equal(snap.auction.calls.length, 4)
  const [c0, c1, c2] = snap.auction.calls
  assert.equal(c0.seat, 'N')
  assert.equal(c0.by, 'user')
  assert.equal(c1.by, 'auto-pass', 'E/W always pass: East\'s pass is automatic')
  assert.match(c0.rule.text, /\.bid:\d+$/)
  assert.ok(c0.rule.module)
  assert.ok(c0.meaning)
  assert.equal(c2.artificial, true)
  assert.ok(c2.alert || c2.artificial)
  assert.equal(snap.auction.complete, false)
  assert.equal(snap.auction.next, 'N')
  assert.equal(snap.dd.tricks.N.NT + snap.dd.tricks.E.NT, 13)
  assert.ok(snap.dd.par)
  assert.equal(snap.bba_auction, null)
  assert.equal(snap.review.source, 'interpret')
  assert.equal(snap.review.steps.length, 4)
  // Without a deal (the explorer's case): the deal fields and the table are null.
  const bare = buildBoardSnapshot(rbb, { engine: made.engine, state: { ...state, calls: [] } })
  assert.equal(bare.board.deal, null)
  assert.equal(bare.dd, null)
  assert.equal(bare.rbb.pack_source_commit, null)
  assert.deepEqual(JSON.parse(JSON.stringify(bare)), bare)
})

await test('Bid a deal: the saved board of a scenario board carries deal, BBA, dd, sources of each call and set', async () => {
  const { buildSessionSnapshot, boardFilename } = await import(pathToFileURL(path.join(dist, 'lib', 'board.js')).href)
  // A synthetic one-board scenario (not corpus data), served in place of Practice-Bidding-Scenarios.
  const pbn = [
    '% CC1 - 21GF-DEFAULT', '% CC2 - 21GF-GIB', '',
    '[Event "Fixture"]', '[Board "1"]', '[Dealer "N"]', '[Vulnerable "None"]', `[Deal "${DEAL}"]`,
    '[Contract "3NT"]', '[Declarer "N"]', '[Auction "N"]', '1NT Pass 3NT Pass', 'Pass Pass', '',
  ].join('\n')
  const fixture = async (url) => (url.endsWith('/bba/Fixture.pbn')
    ? { ok: true, status: 200, text: async () => pbn }
    : { ok: false, status: 404 })
  const s = new Session(rbb, { fetchImpl: fixture })
  const out = await s.run({ scenario: 'Fixture', board: 1, auction: '1NT' }, { set: ['general.style=bba'], rotate: 0 })
  assert.equal(out.ok, true, JSON.stringify(out.diagnostics))
  const snap = buildSessionSnapshot(rbb, s, { build: { pack_source_commit: 'b'.repeat(40), rules_number: 48 }, url: 'http://127.0.0.1:8080/', now: '2026-12-17T12:00:00.000Z' })
  assert.deepEqual(JSON.parse(JSON.stringify(snap)), snap, 'serialises and reads back equal')
  assert.equal(snap.format, 'rusty-board/1')
  assert.deepEqual({ ...snap.board }, { deal: out.deal, scenario: 'Fixture', board: 1, dealer: 'N', vul: 'None', scoring: out.scoring, rotate: 0 })
  assert.deepEqual(snap.input, { scenario: 'Fixture', board: 1, auction: '1NT' })
  assert.deepEqual(snap.set, ['general.style=bba'])
  assert.equal(snap.cards.ns.kind, 'stock')
  assert.equal(snap.cards.ns.name, '21GF-DEFAULT')
  assert.ok(snap.cards.ns.card_json)
  assert.equal(snap.auction.complete, true)
  assert.equal(snap.auction.text, out.calls.map((c) => c.call).join(' '))
  assert.equal(snap.auction.calls[0].by, 'forced', 'a call given in the input')
  assert.ok(snap.auction.calls.slice(1).every((c) => c.by === 'engine'))
  assert.match(snap.auction.calls[0].rule.text, /\.bid:\d+$/)
  assert.ok(snap.auction.calls.every((c) => typeof c.meaning === 'string' || c.meaning === null))
  assert.equal(snap.auction.contract, out.contract)
  assert.ok(snap.dd.par)
  assert.equal(snap.dd.tricks.N.NT + snap.dd.tricks.E.NT, 13)
  assert.equal(snap.bba_auction.contract, '3NT')
  assert.deepEqual(snap.bba_auction.auction.map((c) => c.call), ['1NT', 'Pass', '3NT', 'Pass', 'Pass', 'Pass'])
  assert.equal(snap.review.steps.length, out.calls.length)
  assert.equal(boardFilename(snap.board), 'rusty-board-Fixture-1.json')
  // The person's own call is "user".
  const t = new Session(rbb, { fetchImpl: fixture })
  await t.run({ scenario: 'Fixture', board: 1 }, { stop: 1 })
  assert.equal(t.play('Pass').ok, true)
  assert.equal(buildSessionSnapshot(rbb, t).auction.calls[1].by, 'user')
})

await test('report: the payload of Classroom\'s bug-report endpoint, from a saved board', async () => {
  const board = await import(pathToFileURL(path.join(dist, 'lib', 'board.js')).href)
  const rep = await import(pathToFileURL(path.join(dist, 'lib', 'report.js')).href)
  const pbn = ['% CC1 - 21GF-DEFAULT', '% CC2 - 21GF-GIB', '', '[Event "Fixture"]', '[Board "1"]', '[Dealer "N"]', '[Vulnerable "NS"]', `[Deal "${DEAL}"]`,
    '[Contract "3NT"]', '[Declarer "N"]', '[Auction "N"]', '1NT Pass 3NT Pass', 'Pass Pass', ''].join('\n')
  const s = new Session(rbb, { fetchImpl: async (u) => (u.endsWith('/bba/Fixture.pbn') ? { ok: true, status: 200, text: async () => pbn } : { ok: false, status: 404 }) })
  await s.run({ scenario: 'Fixture', board: 1 }, {})
  const snap = board.buildSessionSnapshot(rbb, s, { build: { pack_source_commit: 'c'.repeat(40), rules_number: 48 }, now: '2026-12-17T12:00:00.000Z' })
  const env = { route: '/', browser: 'Chrome 140', viewport: { w: 1200, h: 800, dpr: 2 }, language: 'en-US', timestamp: '2026-12-17T12:01:00.000Z' }
  const ctx = rep.reportContext(snap, { note: 'bad', name: 'Rick', page: 'bid-a-deal', env })
  assert.deepEqual({ app: ctx.env.app, engine: ctx.env.engine, version: ctx.env.version, commit: ctx.env.commit, route: ctx.env.route, timestamp: ctx.env.timestamp },
    { app: 'auction-explorer', engine: 'rusty', version: snap.rbb.version, commit: 'c'.repeat(40), route: '/', timestamp: env.timestamp })
  assert.deepEqual(ctx.env.viewport, env.viewport)
  assert.equal(ctx.note, 'bad')
  assert.deepEqual(ctx.identity, { name: 'Rick' })
  assert.equal(ctx.board.deal, snap.board.deal, 'filled on Bid a deal')
  assert.equal(ctx.board.auction, snap.auction.calls.map((c) => c.call).join(' '))
  assert.equal(ctx.board.vulnerable, snap.board.vul)
  assert.equal(ctx.board.source, 'Fixture')
  assert.equal(ctx.board.calls.length, snap.auction.calls.length)
  assert.equal(typeof ctx.board.calls[0].rule, 'string')
  assert.match(ctx.board.calls[0].rule, /^\S+ \S+\.bid:\d+$/, 'rule is "module file:line"')
  assert.deepEqual(Object.keys(ctx.board.calls[0]).slice(0, 5), ['index', 'seat', 'call', 'by', 'meaning'])
  assert.deepEqual(ctx.table.bidder.cards, { ns: { name: '21GF-DEFAULT', kind: 'stock' }, ew: { name: '21GF-GIB', kind: 'stock' } })
  const long = JSON.parse(JSON.stringify(snap))
  long.auction.calls[0].meaning = 'x'.repeat(900)
  assert.equal(rep.reportContext(long, { note: 'n', page: 'bid-a-deal' }).board.calls[0].meaning.length, 300, 'meanings trimmed in the context')
  assert.equal(long.auction.calls[0].meaning.length, 900, 'the fixture keeps the full text')
  // The request: fixture is the snapshot unchanged; name and email as Classroom sends them.
  const { body, left_out } = rep.reportBody(snap, { note: 'bad', name: 'Rick', email: 'a@example.org', page: 'bid-a-deal', env, screenshot: 'QUJD' })
  assert.deepEqual(left_out, [])
  assert.deepEqual(body.fixture, snap)
  assert.deepEqual([body.kind, body.reporter_name, body.contact_email, body.screenshot_base64, body.screenshot_boxes_base64], ['bug', 'Rick', 'a@example.org', 'QUJD', null])
  assert.equal(JSON.stringify(body.fixture).includes('a@example.org'), false, 'no email in the fixture')
  assert.equal(JSON.stringify(body.context).includes('a@example.org'), false, 'no email in the context')
  assert.equal(rep.reportBody(snap, { note: 'n', page: 'bid-a-deal' }).body.contact_email, null)
  // Size: card JSON goes first, then the screenshot.
  const sized = (max, shot) => rep.reportBody(snap, { note: 'n', page: 'bid-a-deal', screenshot: shot, max })
  const full = JSON.stringify(sized(1e9, 'S'.repeat(1000)).body).length
  const noCards = sized(full - 1, 'S'.repeat(1000))
  assert.deepEqual(noCards.left_out, ['the cards\' JSON'])
  assert.equal(noCards.body.fixture.cards.ns.card_json, null)
  assert.equal(noCards.body.fixture.cards.ns.name, '21GF-DEFAULT', 'names stay')
  assert.equal(noCards.body.screenshot_base64.length, 1000)
  const none = sized(1000, 'S'.repeat(1000))
  assert.deepEqual(none.left_out, ['the cards\' JSON', 'the screenshot'])
  assert.equal(none.body.screenshot_base64, null)
  // The explorer has no deal: null.
  const made = JSON.parse(rbb.createEngine(JSON.stringify({ cards: { ns: '21GF-DEFAULT', ew: '21GF-GIB' } })))
  const esnap = board.buildBoardSnapshot(rbb, { engine: made.engine, state: { ...ex0.DEFAULTS, calls: ['1NT', 'Pass'], ewpass: false, nspass: false } })
  const ectx = rep.reportContext(esnap, { note: 'n', page: 'explorer', env })
  assert.equal(ectx.board.deal, null)
  assert.equal(ectx.board.source, 'auction-explorer')
  assert.equal(ectx.board.auction, '1NT Pass')
  // The API base: Classroom's, or this machine for tests; never another host.
  assert.equal(rep.apiBaseFrom(''), rep.API_BASE)
  assert.equal(rep.apiBaseFrom('?report_api=http://127.0.0.1:9999/api/'), 'http://127.0.0.1:9999/api')
  assert.equal(rep.apiBaseFrom('?report_api=https://evil.example/api'), rep.API_BASE)
  assert.equal(rep.apiBaseFrom('?report_api=http://127.0.0.1.evil.example/api'), rep.API_BASE)
})

await test('report: sendReport maps 200, 400, 413, 503 and network errors to messages', async () => {
  const rep = await import(pathToFileURL(path.join(dist, 'lib', 'report.js')).href)
  const calls = []
  const resp = (status, text = '', json = {}) => async (url, init) => { calls.push({ url, init }); return { ok: status < 400, status, text: async () => text, json: async () => json } }
  let r = await rep.sendReport({ note: 'n' }, { fetchImpl: resp(200, '', { issue_number: 7 }), apiBase: 'http://127.0.0.1:9/api' })
  assert.equal(r.ok, true)
  assert.equal(calls[0].url, 'http://127.0.0.1:9/api/bug-report')
  assert.equal(calls[0].init.method, 'POST')
  assert.equal(calls[0].init.headers['x-api-key'], rep.API_KEY)
  assert.match(rep.reportMessage(r), /filed/i)
  assert.match(rep.reportMessage(await rep.sendReport({}, { fetchImpl: resp(503) })), /off.*Save board/s)
  assert.match(rep.reportMessage(await rep.sendReport({}, { fetchImpl: resp(413) })), /too large/)
  assert.match(rep.reportMessage(await rep.sendReport({}, { fetchImpl: resp(400, 'note is empty') })), /note is empty/)
  assert.match(rep.reportMessage(await rep.sendReport({}, { fetchImpl: resp(500) })), /500/)
  assert.match(rep.reportMessage(await rep.sendReport({}, { fetchImpl: async () => { throw new Error('offline') } })), /offline/)
})

await test('report: kind, the public flag and anonymity in the payload', async () => {
  const board = await import(pathToFileURL(path.join(dist, 'lib', 'board.js')).href)
  const rep = await import(pathToFileURL(path.join(dist, 'lib', 'report.js')).href)
  const made = JSON.parse(rbb.createEngine(JSON.stringify({ cards: { ns: '21GF-DEFAULT', ew: '21GF-GIB' } })))
  const snap = board.buildBoardSnapshot(rbb, { engine: made.engine, state: { ...ex0.DEFAULTS, calls: ['1NT', 'Pass'], ewpass: false, nspass: false } })
  const env = { route: '/explorer.html', browser: 'Chrome 140', viewport: { w: 1, h: 2, dpr: 1 } }
  const pub = rep.reportBody(snap, { note: 'n', kind: 'feature', isPublic: true, page: 'explorer', env }).body
  assert.equal(pub.kind, 'feature')
  assert.deepEqual(pub.context.report, { public: true, kind: 'feature' })
  assert.equal(pub.context.kind, 'feature')
  const anon = rep.reportBody(snap, { note: 'n', page: 'explorer', env }).body
  assert.equal(anon.kind, 'bug')
  assert.deepEqual(anon.context.report, { public: false, kind: 'bug' })
  assert.equal(anon.reporter_name, null)
  assert.equal(anon.contact_email, null)
  assert.equal(anon.context.identity, undefined)
  // The fields the server reads, kept stable (docs/WEB.md): note, kind, env.app, report.public, board, table.bidder.cards, identity.name.
  for (const k of ['note', 'kind', 'env', 'report', 'board', 'table']) assert.ok(k in pub.context, k)
  assert.equal(pub.context.env.app, 'auction-explorer')
  // What the dialog says it sends follows the choices.
  const { manifestLines } = await import(pathToFileURL(path.join(dist, 'lib', 'report-dialog.js')).href)
  const base = { hasShot: true, anonymous: true, name: '', email: '', isPublic: true, sink: 'issue' }
  assert.match(manifestLines(base).join('\n'), /PUBLIC issue.*your note, the auction, deal and cards. Never your name, email or screenshot/)
  assert.match(manifestLines(base).join('\n'), /filed anonymously/)
  assert.match(manifestLines({ ...base, isPublic: false }).join('\n'), /No public issue/)
  assert.match(manifestLines({ ...base, anonymous: false, name: 'Rick', email: 'a@b.c' }).join('\n'), /Your name: Rick[\s\S]*Contact email: a@b\.c \(the private issue only\)/)
  assert.equal(manifestLines({ ...base, sink: 'local' }).length, 1)
})

await test('report local: ticket path, numbering, prompt, ticket.md and the file writes', async () => {
  const loc = await import(pathToFileURL(path.join(dist, 'lib', 'report-local.js')).href)
  assert.equal(loc.slugify('Why 2S?? after 1NT-2C'), 'why-2s-after-1nt-2c')
  assert.equal(loc.slugify('   '), 'report')
  assert.equal(loc.nextTicketName([], 'x'), '01.open.x')
  assert.equal(loc.nextTicketName(['01.open.a', '03.resolved.b', 'junk'], 'x'), '04.open.x')
  assert.equal(loc.dayPath(new Date(2026, 11, 17, 9)), 'tickets/2026/12/17')
  assert.equal(loc.localReportsEnabled({ hostname: '127.0.0.1' }, { getItem: () => null }), true)
  assert.equal(loc.localReportsEnabled({ hostname: 'localhost' }, { getItem: () => null }), true)
  assert.equal(loc.localReportsEnabled({ hostname: 'bridge-craftwork.com' }, { getItem: () => null }), false)
  assert.equal(loc.localReportsEnabled({ hostname: 'bridge-craftwork.com' }, { getItem: (k) => (k === 'rbbLocalReports' ? '1' : null) }), true)
  assert.equal(loc.localReportsEnabled({ hostname: 'bridge-craftwork.com' }, { getItem: () => { throw new Error('blocked') } }), false)
  const board = await import(pathToFileURL(path.join(dist, 'lib', 'board.js')).href)
  const rep = await import(pathToFileURL(path.join(dist, 'lib', 'report.js')).href)
  const made = JSON.parse(rbb.createEngine(JSON.stringify({ cards: { ns: '21GF-DEFAULT', ew: '21GF-GIB' } })))
  const snap = board.buildBoardSnapshot(rbb, { engine: made.engine, build: { pack_source_commit: 'd'.repeat(40), rules_number: 48 }, state: { ...ex0.DEFAULTS, calls: ['1NT', 'Pass', '2C'], ewpass: false, nspass: false } })
  const context = rep.reportContext(snap, { note: 'Stayman 2C | looks wrong\nsecond line', page: 'explorer', env: { browser: 'Chrome 140', viewport: { w: 10, h: 20, dpr: 2 } }, kind: 'bug' })
  // A fake directory tree.
  const files = {}
  const mkdir = (path0) => ({
    name: path0.split('/').pop(),
    dirs: {},
    async getDirectoryHandle(n, { create } = {}) { const p = `${path0}/${n}`; if (!this.dirs[n]) { if (!create) throw new Error('missing'); this.dirs[n] = mkdir(p) } return this.dirs[n] },
    async getFileHandle(n) { return { createWritable: async () => ({ write: async (c) => { files[`${path0}/${n}`] = c }, close: async () => {} }) } },
    async *entries() { for (const k of Object.keys(this.dirs)) yield [k, this.dirs[k]] },
  })
  const root = mkdir('picked')
  const now = new Date(2026, 11, 17, 9, 30, 0)
  const clip = []
  const r1 = await loc.saveLocal({ context, snap, screenshot: null }, { dirHandle: root, deps: { now, clipboard: async (t) => { clip.push(t); return true } } })
  assert.equal(r1.path, 'tickets/2026/12/17/01.open.stayman-2c-looks-wrong-second-line/')
  assert.equal(r1.copied, true)
  assert.equal(clip[0], r1.ccPrompt)
  const dir = 'picked/tickets/2026/12/17/01.open.stayman-2c-looks-wrong-second-line'
  assert.deepEqual(Object.keys(files).sort().map((f) => f.slice(dir.length + 1)), ['board.json', 'context.json', 'ticket.md'])
  const md = files[`${dir}/ticket.md`]
  assert.match(md, /^---\nstatus: open\nkind: bug\ncreated: /)
  assert.match(md, /\nissue: \nresolution: \nrefs: \[\]\n---\n/)
  assert.match(md, /probes\/tools\/board_json\.py tickets\/2026\/12\/17\/01\.open\.[a-z0-9-]+\/board\.json --run/)
  assert.match(md, /\| 1 \| N \| 1NT \|/)
  assert.deepEqual(JSON.parse(files[`${dir}/board.json`]), snap)
  assert.match(r1.ccPrompt, /ticket\.md/)
  assert.match(r1.ccPrompt, /board_json\.py tickets\/2026\/12\/17\/01\.open/)
  assert.match(r1.ccPrompt, /CLAUDE\.md "Tickets"/)
  assert.match(r1.ccPrompt, /ticket\.py status/)
  assert.match(r1.ccPrompt, /Diagnose before changing anything|diagnose before changing anything/)
  assert.match(r1.ccPrompt, /pack dddddddd/)
  // A second report the same day is 02; a picked `tickets` folder is used as it is.
  const r2 = await loc.saveLocal({ context, snap, screenshot: null }, { dirHandle: root, deps: { now, clipboard: async () => false } })
  assert.match(r2.path, /\/02\.open\./)
  assert.equal(r2.copied, false)
  const tix = mkdir('tickets')
  const r3 = await loc.saveLocal({ context, snap, screenshot: null }, { dirHandle: tix, deps: { now, clipboard: async () => true } })
  assert.match(r3.path, /^tickets\/2026\/12\/17\/01\.open\./)
  assert.ok(Object.keys(files).some((f) => f.startsWith('tickets/2026/12/17/01.open.') && f.endsWith('board.json')))
  // Without the File System Access API: one downloaded file.
  let downloaded = null
  const r4 = await loc.saveLocal({ context, snap, screenshot: null }, { dirHandle: null, deps: { now, clipboard: async () => true, download: (n, b) => { downloaded = { n, b } } } })
  assert.equal(r4.singleFile, true)
  assert.match(downloaded.n, /^stayman-2c-looks-wrong-second-line-20261217-093000\.bundle\.json$/)
  assert.match(r4.ccPrompt, /single JSON file|one JSON file/)
})

await test('report: the screenshot library is not loaded until the form opens; no hidden gate', async () => {
  for (const f of ['explorer/explorer.js', 'app.js', 'lib/report-dialog.js', 'lib/report.js']) {
    const src = await readFile(path.join(dist, f), 'utf8')
    assert.doesNotMatch(src, /^\s*import[^(\n]*modern-screenshot/m, `${f} does not import the screenshot library statically`)
    assert.doesNotMatch(src, /report=1/, `${f} has no report gate`)
  }
  assert.match(await readFile(path.join(dist, 'lib', 'report-dialog.js'), 'utf8'), /await import\(SHOT\)/)
  const lib = await readFile(path.join(dist, 'vendor', 'modern-screenshot', 'modern-screenshot.mjs'), 'utf8')
  assert.match(lib, /export \{[^}]*domToBlob/)
  for (const f of ['explorer/explorer.js', 'app.js']) assert.match(await readFile(path.join(dist, f), 'utf8'), /installReport\(\{/, `${f} mounts the beetle`)
})

await test('explorer: ewpass in the link, auto-passes and the back step (dealer W)', async () => {
  const ex = await import(pathToFileURL(path.join(dist, 'lib', 'explorer.js')).href)
  const st = { ...ex.DEFAULTS, dealer: 'W', ewpass: true, nspass: false, calls: ['Pass', '1NT', 'Pass'] }
  const q = ex.linkQuery(st)
  assert.equal(q, '?dealer=W&ewpass=1&auction=P-1N-P')
  assert.deepEqual(ex.parseLink(q), st)
  // Both on is the same as no auction: exclusive, E/W wins.
  assert.equal(ex.parseLink('?ewpass=1&nspass=1').nspass, false)
  assert.equal(ex.linkQuery({ ...st, ewpass: false, nspass: true, calls: [] }), '?dealer=W&nspass=1')
  const auto = ex.autoSide(st)
  assert.equal(auto, 'ew')
  // West deals: the start is West's pass.
  assert.deepEqual(ex.fillPasses('W', [], auto), ['Pass'])
  // North's 1NT is followed by East's pass; then South to call.
  let calls = ex.pushCall('W', ['Pass'], '1NT', auto)
  assert.deepEqual(calls, ['Pass', '1NT', 'Pass'])
  calls = ex.pushCall('W', calls, '2C', auto)
  assert.deepEqual(calls, ['Pass', '1NT', 'Pass', '2C', 'Pass'], 'West passes after South')
  // Back skips the auto-passes: to after 1NT's pass, then to the start, then stays.
  calls = ex.stepBack('W', calls, auto)
  assert.deepEqual(calls, ['Pass', '1NT', 'Pass'])
  calls = ex.stepBack('W', calls, auto)
  assert.deepEqual(calls, ['Pass'])
  assert.deepEqual(ex.stepBack('W', calls, auto), ['Pass'])
  assert.deepEqual(ex.humanIndexes('W', ['Pass', '1NT', 'Pass', '2C', 'Pass'], auto), [1, 3])
  assert.deepEqual(ex.truncateTo('W', ['Pass', '1NT', 'Pass', '2C', 'Pass'], 2, auto), ['Pass', '1NT', 'Pass'])
  // Without auto-passes back is one call.
  assert.deepEqual(ex.stepBack('N', ['1NT', 'Pass'], null), ['1NT'])
  // N/S passing instead: a passed-out auction ends there.
  assert.deepEqual(ex.pushCall('N', [], 'Pass', 'ew'), ['Pass', 'Pass'])
  assert.deepEqual(ex.fillPasses('N', ['Pass', 'Pass', 'Pass'], 'ew'), ['Pass', 'Pass', 'Pass', 'Pass'])
})

await test('explorer: a past call\'s tooltip meaning comes from the cached prefix lookup', async () => {
  const ex = await import(pathToFileURL(path.join(dist, 'lib', 'explorer.js')).href)
  const made = JSON.parse(rbb.createEngine(JSON.stringify({ cards: { ns: '21GF-DEFAULT', ew: '21GF-GIB' } })))
  let asked = 0
  const counting = { meaning: (r) => { asked++; return rbb.meaning(r) } }
  const state = { ...ex.DEFAULTS, calls: ['1NT', 'Pass', '2C', 'Pass'] }
  const cache = new Map()
  const m = ex.callMeaning(counting, made.engine, state, state.calls.slice(0, 3), cache)
  assert.equal(m.call, '2C')
  assert.ok(m.known)
  assert.match(m.step.announcement + m.step.explanation, /Stayman/i)
  assert.equal(m.flags.artificial, true)
  assert.match(m.rule, /\.bid:\d+$/)
  const again = ex.callMeaning(counting, made.engine, state, ['1NT', 'Pass', '2C'], cache)
  assert.equal(again, m)
  assert.equal(asked, 1, 'the second lookup is the cache')
  // The next-call list shares the cache: 2C after 1NT-P is already known.
  const rows = ex.nextCalls(counting, made.engine, { ...state, calls: ['1NT', 'Pass'] }, cache)
  assert.equal(rows.find((r) => r.call === '2C'), m)
  assert.equal(asked, 1 + rows.length - 1)
})

await test('explorer: remembered cards and choices, with and without storage', async () => {
  const ex = await import(pathToFileURL(path.join(dist, 'lib', 'explorer.js')).href)
  const mem = () => { const m = new Map(); return { getItem: (k) => m.get(k) ?? null, setItem: (k, v) => m.set(k, String(v)), removeItem: (k) => m.delete(k) } }
  const st = mem()
  for (let i = 0; i < 12; i++) ex.saveCard(st, { bbsa: `card ${i}`, name: `c${i}` })
  let list = ex.loadCards(st)
  assert.equal(list.length, ex.MAX_CARDS)
  assert.equal(list[0].name, 'c11')
  assert.ok(!list.some((c) => c.name === 'c0' || c.name === 'c1'), 'the oldest are dropped')
  ex.saveCard(st, { bbsa: 'card 5 changed', name: 'c5' })
  list = ex.loadCards(st)
  assert.equal(list.filter((c) => c.name === 'c5').length, 1)
  assert.equal(list[0].name, 'c5')
  assert.notEqual(ex.hashText('a'), ex.hashText('b'))
  assert.equal(ex.hashText('a'), ex.hashText('a'))
  assert.deepEqual(ex.removeCard(st, 'c5').some((c) => c.name === 'c5'), false)
  ex.savePrefs(st, { ...ex.DEFAULTS, ew: 'upload:c3', dealer: 'S' })
  assert.deepEqual(ex.loadPrefs(st), { ...ex.DEFAULTS, ew: 'upload:c3', dealer: 'S' })
  // The URL wins over the remembered choices; what it leaves out comes from them.
  const base = { ...ex.DEFAULTS, ...ex.loadPrefs(st) }
  const s1 = ex.parseLink('?dealer=E', '', base)
  assert.equal(s1.dealer, 'E')
  assert.equal(s1.ew, 'upload:c3')
  // A link names an uploaded card and reads back; a default-valued field is still written when the fallback is not the default.
  const named = { ...ex.DEFAULTS, ns: 'upload:My Card', calls: [] }
  assert.equal(ex.linkQuery(named), '?ns=upload%3AMy+Card')
  assert.equal(ex.parseLink(ex.linkQuery(named)).ns, 'upload:My Card')
  assert.equal(ex.uploadName('upload:My Card'), 'My Card')
  assert.equal(ex.uploadName('21GF-GIB'), null)
  assert.equal(ex.linkQuery({ ...ex.DEFAULTS, dealer: 'N', calls: [] }, { dealer: 'S' }), '?dealer=N', 'default written when a remembered choice would differ')
  // No storage, or storage that throws: nothing breaks.
  const throwing = { getItem() { throw new Error('blocked') }, setItem() { throw new Error('blocked') }, removeItem() { throw new Error('blocked') } }
  for (const bad of [null, undefined, throwing, { getItem: () => '{not json' }]) {
    assert.deepEqual(ex.loadCards(bad), [])
    assert.deepEqual(ex.loadPrefs(bad), {})
    assert.doesNotThrow(() => ex.saveCard(bad, { bbsa: 'x', name: 'x' }))
    assert.doesNotThrow(() => ex.savePrefs(bad, ex.DEFAULTS))
    assert.doesNotThrow(() => ex.removeCard(bad, 'x'))
  }
  const saved = globalThis.localStorage
  assert.equal(ex.browserStorage(), saved ?? null)
  Object.defineProperty(globalThis, 'localStorage', { configurable: true, get() { throw new Error('SecurityError') } })
  assert.equal(ex.browserStorage(), null)
  delete globalThis.localStorage
})

await test('explorer: the rule line is hidden by default and remembered when shown', async () => {
  const ex = await import(pathToFileURL(path.join(dist, 'lib', 'explorer.js')).href)
  const made = JSON.parse(rbb.createEngine(JSON.stringify({ cards: { ns: '21GF-DEFAULT', ew: '21GF-GIB' } })))
  const m = ex.callMeaning(rbb, made.engine, { ...ex.DEFAULTS, calls: [] }, ['1NT', 'Pass', '2C'])
  assert.ok(m.rule)
  assert.equal(ex.loadView(null).showRule, false, 'off without storage')
  const mem = new Map()
  const st = { getItem: (k) => mem.get(k) ?? null, setItem: (k, v) => mem.set(k, v) }
  assert.equal(ex.loadView(st).showRule, false, 'off by default')
  assert.equal(ex.ruleLine(m, ex.loadView(st).showRule), null, 'the default hides the rule line')
  ex.saveView(st, { showRule: true })
  assert.equal(ex.loadView(st).showRule, true)
  assert.match(ex.ruleLine(m, true), /\.bid:\d+$/)
  assert.doesNotThrow(() => ex.saveView({ setItem() { throw new Error('x') } }, { showRule: true }))
  assert.equal(ex.linkQuery({ ...ex.DEFAULTS, calls: [] }), '', 'not in the link')
})

await test('explorer: a PDF card is read by the vendored convention-card importer and played by the engine', async () => {
  const vendor = path.join(dist, 'vendor', 'convention-card')
  const manifest = JSON.parse(await readFile(path.join(vendor, 'MANIFEST.json'), 'utf8'))
  assert.equal(manifest.tag, 'v0.64.0')
  assert.match(manifest.commit, /^[0-9a-f]{40}$/)
  for (const f of manifest.files) await readFile(path.join(vendor, f.file))
  // Loaded from the local files, as the page does.
  const { importCard } = await import(pathToFileURL(path.join(vendor, 'importCard.js')).href)
  const { pdfReportDiagnostics } = await import(pathToFileURL(path.join(vendor, 'acblPdfImport.js')).href)
  const bytes = new Uint8Array(await readFile(path.join(here, 'fixtures', 'acbl-classic-boxes-only.pdf')))
  const card = await importCard(bytes, { from: 'pdf', name: 'fixture' })
  assert.equal(card.report.source, 'boxes', 'no card inside: read from the boxes')
  assert.equal(card.report.template, 'classic')
  assert.ok(card.card_data.notrump, 'a card came out')
  assert.ok(card.report.edits.length > 20, `settings read from the boxes: ${card.report.edits.length}`)
  const diags = pdfReportDiagnostics(card.report)
  assert.match(diags[0].message, /read from the boxes of the ACBL Classic card: \d+ settings/)
  // The engine takes it the way it takes a .json upload, and says how much of it Rusty plays.
  const spec = { json: { name: card.name || 'fixture', card_data: card.card_data }, name: card.name || 'fixture' }
  const made = JSON.parse(rbb.createEngine(JSON.stringify({ cards: { ns: spec, ew: '21GF-GIB' } })))
  assert.equal(made.ok, true, JSON.stringify(made.diagnostics))
  const cov = JSON.parse(rbb.coverage(JSON.stringify({ engine: made.engine, cards: { ns: spec, ew: spec } })))
  assert.equal(cov.ok, true, JSON.stringify(cov.diagnostics))
  assert.ok(cov.ns.read.length > 0 && cov.ns.score > 0 && cov.ns.score <= 1, JSON.stringify(cov.ns.score))
  // Not a card: the importer says so.
  await assert.rejects(importCard(new TextEncoder().encode('%PDF-1.4 not really'), { from: 'pdf' }))
})

await test('explorer: a Bridgodex-shaped JSON card is read by the importer, not handed to the engine raw', async () => {
  const vendor = path.join(dist, 'vendor', 'convention-card')
  const importer = await import(pathToFileURL(path.join(vendor, 'importCard.js')).href)
  const ex = await import(pathToFileURL(path.join(dist, 'lib', 'explorer.js')).href)
  // Synthetic: Bridgodex's export shape ({settings: {block: {box: value}}}), boxes from its map.
  const bd = {
    settings: {
      names: { names: 'Test Pair' },
      overview: { general_approach: '2/1', forcing_2c: 'on', '1nt_open_strong': 'on' },
      '1_no_trump': { a_range_min: '15', a_range_max: '17', '2c_stayman': 'on', '2d_tfr': 'on', '2h_tfr': 'on' },
      majors: { '1nt_semi_forcing': 'on', drury_2c: 'on' },
      slams: { '4nt_rkc_1430': 'on', gerber_directly_over_nt: 'on' },
    },
    notes: '',
  }
  const text = JSON.stringify(bd)
  // Raw, the engine reads nothing (the bug).
  const rawSpec = { json: bd, name: 'raw' }
  const rawMade = JSON.parse(rbb.createEngine(JSON.stringify({ cards: { ns: rawSpec, ew: '21GF-GIB' } })))
  assert.equal(rawMade.ok, true)
  const rawCov = JSON.parse(rbb.coverage(JSON.stringify({ engine: rawMade.engine, cards: { ns: rawSpec, ew: rawSpec } })))
  assert.equal(rawCov.ns.read.length, 0)
  // Through the page's reader it maps.
  const { spec, diags } = await ex.jsonCardSpec(text, 'pair', importer)
  assert.equal(diags[0].severity, 'info')
  const made = JSON.parse(rbb.createEngine(JSON.stringify({ cards: { ns: spec, ew: '21GF-GIB' } })))
  assert.equal(made.ok, true, JSON.stringify(made.diagnostics))
  const cov = JSON.parse(rbb.coverage(JSON.stringify({ engine: made.engine, cards: { ns: spec, ew: spec } })))
  assert.ok(cov.ns.read.length >= 5, `settings read: ${cov.ns.read.length}`)
  assert.ok(cov.ns.unmapped.length < 10, `unmapped: ${cov.ns.unmapped.length}`)
  const nt = spec.json.card_data.notrump
  assert.equal(nt.one_nt.range_min, 15)
  assert.equal(nt.one_nt.range_max, 17)
  assert.equal(nt.stayman.forcing, true)
  // The editor's own shape still goes straight to the engine.
  const own = await ex.jsonCardSpec(JSON.stringify({ name: 'mine', card_data: spec.json.card_data }), 'x', importer)
  assert.equal(own.spec.name, 'mine')
  assert.deepEqual(own.diags, [])
})

await test('explorer: forcing chips come from the engine\'s structured forcing, never guessed', async () => {
  const ex = await import(pathToFileURL(path.join(dist, 'lib', 'explorer.js')).href)
  const made = JSON.parse(rbb.createEngine(JSON.stringify({ cards: { ns: '21GF-DEFAULT', ew: '21GF-GIB' } })))
  const state = { ...ex.DEFAULTS, calls: [] }
  for (const calls of [['1NT', 'Pass', '2C'], ['1NT', 'Pass', '2D']]) {
    const f = ex.callMeaning(rbb, made.engine, state, calls).flags
    assert.equal(f.forcing, 'round', calls.join(' '))
    assert.deepEqual(f.forcingFlags, ['F1'])
  }
  // A 2C opening: whatever the pack says (GF today, F1 soon), the chip agrees with the field.
  const open2c = ex.callMeaning(rbb, made.engine, state, ['2C'])
  const want = { round: ['F1'], game: ['FG'] }[open2c.step.forcing] ?? []
  assert.deepEqual(open2c.flags.forcingFlags.filter((l) => l === 'F1' || l === 'FG'), want)
  // A call that says nothing about forcing shows no chip.
  const nt = ex.callMeaning(rbb, made.engine, state, ['1NT'])
  assert.equal(nt.step.forcing, null)
  assert.deepEqual(nt.flags.forcingFlags, [])
  // Pure: INV and S/O pass through; an engine without the fields falls back to the words.
  assert.deepEqual(ex.flagsOf({ forcing: null, forcing_flags: ['INV'] }).forcingFlags, ['INV'])
  assert.equal(ex.flagsOf({ forcing: null, forcing_flags: [], slam_try: true }).slamTry, true)
  assert.equal(ex.flagsOf({ forcing: null, forcing_flags: [] }).slamTry, false)
  assert.deepEqual(ex.flagsOf({ explanation: 'Stayman, game forcing' }).forcingFlags, ['FG'])
  assert.deepEqual(ex.flagsOf({ explanation: 'natural, non-forcing' }).forcingFlags, [])
})

await test('explorer: inside a game force every bid below game shows Forcing and GF, from the auction state', async () => {
  const ex = await import(pathToFileURL(path.join(dist, 'lib', 'explorer.js')).href)
  const made = JSON.parse(rbb.createEngine(JSON.stringify({ cards: { ns: '21GF-DEFAULT', ew: '21GF-GIB' } })))
  const state = { ...ex.DEFAULTS, calls: [] }
  const base = ['1S', 'Pass', '2D', 'Pass', '3C', 'Pass']
  const show = (c) => ex.callMeaning(rbb, made.engine, state, [...base, c])
  for (const c of ['3D', '3S']) {
    const r = show(c)
    assert.equal(r.step.forcing_before, 'game', c)
    assert.equal(r.flags.gameForce.gf, true, c)
  }
  for (const c of ['3NT', '4S', '5D', '6C']) assert.equal(show(c).flags.gameForce, null, `${c} is game or slam: no badges`)
  assert.equal(show('Pass').flags.gameForce, null, 'a pass is not marked')
  assert.deepEqual([ex.GF_LABELS.forcing, ex.GF_LABELS.gf], ['Forcing', 'GF'])
  // Outside a game force: nothing from the state.
  const nt = ex.callMeaning(rbb, made.engine, state, ['1NT'])
  assert.equal(nt.step.forcing_before, 'none')
  assert.equal(nt.flags.gameForce, null)
  assert.equal(ex.isGameBid('3NT') && ex.isGameBid('4H') && ex.isGameBid('5C') && !ex.isGameBid('3H') && !ex.isGameBid('4D'), true)
})

await test('explorer: the Meaning setting (new information / whole hand / both) from the step\'s standard', async () => {
  const ex = await import(pathToFileURL(path.join(dist, 'lib', 'explorer.js')).href)
  // The setting: both by default, remembered, not in the link, and fine without storage.
  assert.equal(ex.loadView(null).meaning, 'both')
  const mem = new Map()
  const st = { getItem: (k) => mem.get(k) ?? null, setItem: (k, v) => mem.set(k, v) }
  assert.equal(ex.loadView(st).meaning, 'both')
  ex.saveView(st, { showRule: false, meaning: 'hand' })
  assert.equal(ex.loadView(st).meaning, 'hand')
  assert.equal(ex.loadView(st).showRule, false)
  mem.set(ex.VIEW_KEY, JSON.stringify({ meaning: 'nonsense' }))
  assert.equal(ex.loadView(st).meaning, 'both', 'an unknown value falls back')
  const blocked = { getItem() { throw new Error('blocked') }, setItem() { throw new Error('blocked') } }
  assert.equal(ex.loadView(blocked).meaning, 'both')
  assert.doesNotThrow(() => ex.saveView(blocked, { meaning: 'new' }))
  assert.equal(ex.linkQuery({ ...ex.DEFAULTS, calls: [] }), '')
  // After 1NT, 2C: the whole hand has HCP and Total, as the engine's `standard` says them.
  const made = JSON.parse(rbb.createEngine(JSON.stringify({ cards: { ns: '21GF-DEFAULT', ew: '21GF-GIB' } })))
  const state = { ...ex.DEFAULTS, calls: [] }
  const r = ex.callMeaning(rbb, made.engine, state, ['1NT', 'Pass', '2C'])
  assert.ok(r.step.standard, 'the build sends standard')
  const hand = ex.meaningLines(r, 'hand')
  assert.equal(hand.text, null, 'whole hand has no text line')
  assert.deepEqual(hand.hand.keys.map((k) => k.key), ['S', 'H', 'D', 'C', 'HCP', 'Total'])
  const std = r.step.standard
  for (const k of ['HCP', 'Total']) {
    const v = hand.hand.keys.find((x) => x.key === k).value
    assert.equal(v, std.keys.find((x) => x.key === k).value, `${k} is the engine's, not recomputed`)
    assert.ok(v.length > 0)
    assert.ok(hand.hand.plain.includes(`${k} ${v}`), `${k} is in the line`)
  }
  assert.match(hand.hand.plain, /^\u2660\S+ \u2665\S+ \u2666\S+ \u2663\S+ HCP /, 'suits as symbols')
  // New information is the call's own text, with no ranges.
  const nw = ex.meaningLines(r, 'new')
  assert.equal(nw.hand, null)
  assert.match(nw.text, /Stayman/i)
  // Both: the text, then the ranges, with what this call changed marked.
  const both = ex.meaningLines(r, 'both')
  assert.match(both.text, /Stayman/i)
  assert.ok(both.hand.keys.some((k) => k.changed), 'a key this call changed is marked')
  assert.deepEqual(both.hand.keys.map((k) => k.changed), std.keys.map((k) => !!k.changed))
  assert.ok(both.hand.flags.some((f) => f.flag === 'ART' && f.changed), '2C sets ART')
  // NAT is not shown as a chip; the engine's standard line keeps it, and other flags stay.
  const withNat = { known: true, step: { standard: { text: 'x', keys: [], flags: [{ flag: 'NAT' }, { flag: 'ART', changed: true }, { flag: 'F1' }] } } }
  assert.deepEqual(ex.meaningLines(withNat, 'both').hand.flags.map((f) => f.flag), ['ART', 'F1'])
  assert.ok(!ex.meaningLines(withNat, 'hand').hand.plain.includes('NAT'))
  assert.ok(withNat.step.standard.flags.some((f) => f.flag === 'NAT'), 'the standard itself is untouched')
  // Edge brackets survive in the value, and the markers become symbols.
  assert.equal(ex.symbolize('5+ !H, !S=4'), '5+ \u2665, \u2660=4')
  const one = ex.callMeaning(rbb, made.engine, state, ['1NT'])
  assert.match(ex.meaningLines(one, 'hand').hand.keys.find((k) => k.key === 'HCP').value, /^(\(\d+\))?\d+(-\d+(\(\d+\))?|\+)$/)
  // No standard (an older engine): the text stands.
  const old = { ...r, step: { ...r.step, standard: undefined } }
  assert.match(ex.meaningLines(old, 'hand').text, /Stayman/i)
})

await test('picker: a scenario starts on a random board, a link\'s board still wins', async () => {
  const { randomBoard } = await import(pathToFileURL(path.join(dist, 'lib', 'picker.js')).href)
  assert.equal(randomBoard(500, () => 0), 1)
  assert.equal(randomBoard(500, () => 0.5), 251)
  assert.equal(randomBoard(500, () => 0.999999), 500)
  assert.equal(randomBoard(12, () => 0.999999), 12)
  // Not always board 1: a seeded stream gives several distinct boards.
  const { seeded } = await import(pathToFileURL(path.join(dist, 'lib', 'deal.js')).href)
  const rnd = seeded(7)
  assert.ok(new Set(Array.from({ length: 20 }, () => randomBoard(500, rnd))).size > 5)
  // The fragment is read before any pick, and carries its own board.
  const { readFragment } = await import(pathToFileURL(path.join(dist, 'lib', 'fragment.js')).href)
  assert.deepEqual(readFragment('#scenario=Stayman&board=42').input, { scenario: 'Stayman', board: '42' })
  const app = await readFile(path.join(dist, 'app.js'), 'utf8')
  assert.match(app, /board: randomBoard\(\)/)
  assert.ok(app.indexOf('await fromHash()') < app.indexOf("setSource('random', { quiet: true })"), 'a link is read first')
})

await test('the shared table: a scene and panel from the output, in every layout', async () => {
  const sc = await import(pathToFileURL(path.join(dist, 'lib', 'scene.js')).href)
  const s = new Session(rbb, {})
  const deal = 'N:J94.K9632.7.AJ105 1075.A107.Q10863.64 AKQ86.QJ8.AKJ2.K 32.54.954.Q98732'.replace(/10/g, 'T')
  const head = { title: 'Your deal' }
  let out = await s.run({ deal, dealer: 'S', vul: 'All' }, { stop: 5, dd: true })
  assert.equal(out.ok, true, JSON.stringify(out.diagnostics))
  const types = (o) => sc.panelBlocks(o).map((b) => b.type)
  assert.deepEqual(types(out), ['buttons', 'auction', 'meanings', 'biddingbox'])
  assert.equal(sc.ddBlock(out), null, 'no double dummy while bidding')
  const grid = sc.gridBlock(out)
  assert.deepEqual(grid.rows.flat().filter((c) => c.info != null).map((c) => c.info), [0, 1, 2, 3, 4], 'every call says which it is')
  assert.equal(grid.rows.at(-1).at(-1).kind, 'next')
  assert.equal(sc.readIndex(out), 4)
  // Only South shown: the other hands' cards are in no plan.
  for (const layout of ['wide', 'standard', 'tall', 'phone']) {
    const plans = sc.plansOf(out, { layout, head, view: 'S' })
    const items = plans.flatMap((p) => p.items)
    assert.deepEqual(items.filter((i) => i.type === 'row' || i.type === 'side').map((i) => i.seat), ['S'], layout)
    assert.ok(plans.some((p) => p.panel?.blocks.some((b) => b.type === 'auction')), layout)
    assert.ok(items.some((i) => i.type === 'chrome'), layout)
  }
  s.bidTo('end')
  out = s.getOutput()
  assert.equal(out.complete, true)
  assert.notEqual(out.calls[sc.readIndex(out)].call, 'Pass', 'at the end the last bid is read, not the last pass')
  assert.deepEqual(types(out), ['buttons', 'auction', 'meanings'])
  // The meanings: every bid, and only the passes with a special meaning.
  const rows = sc.meaningRows(out)
  assert.deepEqual(rows.filter((r) => r.call !== 'Pass').map((r) => r.index), out.calls.flatMap((c, i) => c.call === 'Pass' ? [] : [i]))
  const pass = { seat: 'N', call: 'Pass', by: 'engine', alert: null }
  const kept = (meaning, alert = null) => sc.meaningRows({ calls: [{ ...pass, meaning, alert }] }).length === 1
  for (const m of ['No further bid', 'No overcall', 'declines, minimum', 'Plays 3NT', 'game forcing or invitation, nothing more', '']) assert.ok(!kept(m), m)
  for (const m of ['penalty, five or more hearts', 'trap pass, five or more good cards in their suit', 'waiting, game forcing, 8+ HCP']) assert.ok(kept(m), m)
  assert.ok(kept('DOPI: 1 or 4 keycards', { kind: 'alert' }), 'an alerted pass')
  for (const layout of ['wide', 'standard', 'tall', 'phone']) {
    const plans = sc.plansOf(out, { layout, head })
    assert.ok(plans.some((p) => p.centre?.block.type === 'dd'), `${layout}: double dummy on the table`)
    assert.ok(!plans.some((p) => p.items.some((i) => ['result', 'bid'].includes(i.type))), layout)
  }
  assert.match(sc.sceneOf(out, { head }).chrome.right.at(-1).text, /^N\u2011S .*\nE\u2011W /, 'a line for each card')
  const dd = sc.ddBlock(out)
  assert.ok(dd && dd.par, 'double dummy with par')
  const cell = dd.rows.flatMap((r) => r.cells).filter((c) => c.hit)
  assert.deepEqual(cell.map((c) => c.v), [out.dd.result.tricks], 'the contract is marked')
  const all = sc.plansOf(out, { layout: 'wide', head, view: 'S' }).flatMap((p) => p.items).filter((i) => i.type === 'row' || i.type === 'side')
  assert.equal(all.flatMap((i) => i.cards).length, 52, 'all hands at the end')
  // Par text the engine can write, and one the component cannot draw.
  assert.deepEqual(sc.parOf({ score_ns: -200, contracts: ['EW 4SX-1', 'N 3N+1'] }).contracts.map((c) => [c.side, c.strain, c.doubled, c.result]), [['EW', 'S', true, -1], ['NS', 'NT', false, 1]])
  assert.equal(sc.parOf({ score_ns: 0, contracts: ['something else'] }), null)
  assert.deepEqual([sc.pickLayout(1400, 800), sc.pickLayout(1100, 800), sc.pickLayout(800, 1100), sc.pickLayout(390, 800)], ['wide', 'standard', 'tall', 'phone'])
})

await test('picker: the name filter narrows case-insensitively and the keyboard picks', async () => {
  const { filterScenarios, PickerModel } = await import(pathToFileURL(path.join(dist, 'lib', 'picker.js')).href)
  const sections = [
    { label: 'Notrump', items: [{ name: 'Stayman', label: 'Stayman' }, { name: 'Jacoby_Transfers', label: 'Jacoby transfers' }] },
    { label: 'Majors', items: [{ name: 'Bergen_Raises', label: 'Bergen raises' }, { name: 'Smolen', label: 'Smolen' }] },
    { label: 'Slam', items: [{ name: 'Blackwood', label: 'Blackwood' }] },
  ]
  assert.equal(filterScenarios(sections, ''), sections)
  assert.deepEqual(filterScenarios(sections, 'STAY').map((s) => s.items.map((i) => i.name)), [['Stayman']])
  assert.deepEqual(filterScenarios(sections, 'ra').map((s) => s.label), ['Notrump', 'Majors'], 'sections with no match drop out')
  assert.deepEqual(filterScenarios(sections, 'zzz'), [])
  const m = new PickerModel(sections)
  m.type('R')
  assert.deepEqual(m.matches.map((i) => i.name), ['Stayman', 'Jacoby_Transfers', 'Bergen_Raises'].filter((n) => n.toLowerCase().includes('r')))
  m.type('en')
  assert.deepEqual(m.matches.map((i) => i.name), ['Bergen_Raises', 'Smolen'])
  assert.equal(m.key('ArrowDown'), null)
  assert.equal(m.active, 1)
  assert.equal(m.key('ArrowDown'), null)
  assert.equal(m.active, 0, 'wraps')
  m.key('ArrowUp')
  assert.deepEqual(m.key('Enter'), { pick: 'Smolen' })
  assert.deepEqual(m.key('Escape'), { clear: true })
  assert.equal(m.query, '')
  m.type('nothing')
  assert.equal(m.key('Enter'), null)
})

if (pbsDir) {
  await test('a PBS scenario from the corpus, with its cards and BBA\'s auction', async () => {
    const s = new Session(rbb, { fetchImpl })
    const out = await s.run({ scenario: 'Stayman', board: 2 }, {})
    assert.equal(out.ok, true, JSON.stringify(out.diagnostics))
    assert.equal(out.cards.ns, '21GF-DEFAULT')
    assert.equal(out.cards.ew, '21GF-GIB')
    assert.ok(out.bba.auction.length > 3)
    assert.deepEqual(s.getInput(), { scenario: 'Stayman', board: 2 })
    // The x-ray reads BBA's auction too.
    const x = await s.run(null, { xray: 1 })
    assert.equal(x.xray.bba.length, out.bba.auction.length)
    assert.equal(x.xray.bba[0].call, out.bba.auction[0].call)
    assert.ok(x.xray.bba.every((r) => r.engineCall && 'reading' in r))
    const turned = await s.run(null, { rotate: 1 })
    assert.equal(turned.cards.ns, '21GF-GIB', 'odd rotation swaps the scenario cards')
  })
  if (loadDealer3) {
    await test('a PBS scenario\'s own script deals fresh boards', async () => {
      const s = new Session(rbb, { fetchImpl, loadDealer3 })
      const out = await s.run({ scenarioScript: 'Stayman', seed: 4 }, { stop: 1 })
      assert.equal(out.ok, true, JSON.stringify(out.diagnostics))
      assert.equal(out.source, 'script')
      assert.equal(out.calls[0].call, '1NT')
      assert.deepEqual(s.getInput(), { scenarioScript: 'Stayman', seed: 4, board: 1 })
    })
  }
}

await test('robot explanation standard: audience "standard", step.standard and info().audiences', async () => {
  const info = JSON.parse(rbb.info())
  assert.deepEqual(info.audiences, ['human', 'brill', 'standard'])
  assert.equal(info.api, 1, 'API_VERSION is unchanged')
  const req = (audience) => JSON.stringify({
    cards: { ns: '21GF-DEFAULT' }, dealer: 'N', auction: '1NT Pass 2D Pass 2H',
    ...(audience ? { audience } : {}),
  })
  const human = JSON.parse(rbb.interpret(req()))
  const std = JSON.parse(rbb.interpret(req('standard')))
  assert.equal(std.ok, true, JSON.stringify(std.diagnostics))
  // Every step carries `standard`, whatever the audience; `announcement` is the line for "standard".
  for (const [i, step] of std.steps.entries()) {
    assert.deepEqual(step.standard, human.steps[i].standard)
    assert.deepEqual(step.standard.keys.map((k) => k.key), ['S', 'H', 'D', 'C', 'HCP', 'Total'])
    assert.equal(step.announcement, step.standard.line)
    assert.notEqual(human.steps[i].announcement, step.announcement)
  }
  const transfer = std.steps[2].standard
  assert.match(transfer.line, /^S=0\+,H=5\+,D=0\+,C=0\+,HCP=0\+,Total=\d\+,ART,TRF,F1 :: Jacoby Transfers: .*5\+ !H$/)
  assert.equal(transfer.convention, 'Jacoby Transfers')
  assert.deepEqual(transfer.keys.filter((k) => k.changed).map((k) => k.key), ['H', 'Total'])
  assert.deepEqual(transfer.flags.map((f) => f.flag), ['ART', 'TRF', 'F1'])
  // The completion adds nothing: no text, and no " :: ".
  assert.equal(std.steps[4].standard.text, '')
  assert.ok(!std.steps[4].standard.line.includes('::'))
  // meaning() carries it too, for the explorer's hover.
  const m = JSON.parse(rbb.meaning(JSON.stringify({
    cards: { ns: '21GF-DEFAULT' }, dealer: 'N', auction: '1NT Pass 2D', index: 2,
  })))
  assert.deepEqual(m.step.standard, std.steps[2].standard)
  const bad = JSON.parse(rbb.interpret(req('robot')))
  assert.equal(bad.ok, false)
})


// ── Live rules (lib/live-rules.js): no network, a fake fetch ──────────────
await test('live rules: published pack used; every failure falls back to the built-in rules', async () => {
  const { createHash } = await import('node:crypto')
  const lr = await import(pathToFileURL(path.join(dist, 'lib', 'live-rules.js')).href)
  const board = await import(pathToFileURL(path.join(dist, 'lib', 'board.js')).href)
  const rep = await import(pathToFileURL(path.join(dist, 'lib', 'report.js')).href)
  const builtIn = JSON.parse(await readFile(path.join(dist, 'rules', 'pack.json'), 'utf8'))
  const language = JSON.parse(rbb.info()).language
  const live = { ...builtIn, rules_number: builtIn.rules_number + 1, source_commit: 'f'.repeat(40) }
  const packText = JSON.stringify(live)
  const manifestOf = (o = {}) => ({ rules_number: live.rules_number, source_commit: live.source_commit, rule_language_version: language, pack_sha256: createHash('sha256').update(packText).digest('hex'), ...o })
  const fakeFetch = (o = {}) => {
    const log = []
    const f = async (url) => {
      log.push(url)
      if (o.hang) return new Promise(() => {})
      if (o.fail) throw new Error('offline')
      if (url.includes('manifest.json')) return o.manifestStatus ? { ok: false, status: o.manifestStatus } : { ok: true, status: 200, json: async () => manifestOf(o.manifest) }
      return { ok: true, status: 200, text: async () => o.packText ?? packText }
    }
    f.log = log
    return f
  }
  const subtle = globalThis.crypto.subtle
  const rulesFor = (o, extra = {}) => new lr.Rules(rbb, { load: () => lr.fetchPublishedPack({ fetchFn: fakeFetch(o), subtle, timeoutMs: 200, ...extra }) })
  const cards = { ns: { stock: '21GF-DEFAULT' }, ew: { stock: '21GF-DEFAULT' } }

  // The published pack is used, and the engine is made with it.
  const ok = rulesFor({})
  await ok.ready()
  assert.equal(ok.source, 'published')
  const d = ok.describe()
  assert.deepEqual([d.number, d.commit, d.source, d.reason], [live.rules_number, live.source_commit, 'published', null])
  assert.match(d.text, /live/)
  const made = await ok.createEngine({ cards })
  assert.equal(made.ok, true, JSON.stringify(made.diagnostics))
  assert.match(ok.describe().rules_id, new RegExp(`^${live.rules_number}-[0-9a-f]{16}$`))
  assert.deepEqual(ok.diagnostics(), [])

  // Each failure: built-in rules, a plain reason, never an error, and the engine still works.
  const cases = [
    ['hash mismatch', { packText: packText + ' ' }, 'hash', 'warning'],
    ['HTTP failure', { manifestStatus: 503 }, 'unreachable', 'info'],
    ['network failure', { fail: true }, 'unreachable', 'info'],
    ['timeout', { hang: true }, 'timeout', 'info'],
    ['newer rule language', { manifest: { rule_language_version: language + 1 } }, 'language', 'info'],
  ]
  for (const [name, o, kind, severity] of cases) {
    const r = rulesFor(o)
    const t0 = Date.now()
    await r.ready()
    assert.ok(Date.now() - t0 < 2000, `${name}: does not wait long`)
    assert.equal(r.source, 'built-in', name)
    assert.equal(r.describe().reason, lr.REASONS[kind], name)
    assert.equal(r.describe().commit, null, name)
    assert.deepEqual(r.diagnostics().map((x) => x.severity), [severity], name)
    assert.equal((await r.createEngine({ cards })).ok, true, name)
  }
  // A hash mismatch is tried once more with a fresh fetch before giving up.
  const f2 = fakeFetch({ packText: packText + ' ' })
  await assert.rejects(lr.fetchPublishedPack({ fetchFn: f2, subtle, timeoutMs: 200 }), (e) => e.kind === 'hash')
  assert.equal(f2.log.filter((u) => u.includes('pack.json')).length, 2)

  // The engine rejects the published pack: one retry with the built-in rules.
  const bad = new lr.Rules(rbb, { load: async () => ({ text: '{"schema":"nope"}', rules_number: 99, source_commit: 'e'.repeat(40), language }) })
  const r2 = await bad.createEngine({ cards })
  assert.equal(r2.ok, true)
  assert.equal(bad.source, 'built-in')
  assert.equal(bad.describe().reason, lr.REASONS.rejected)
  assert.equal(bad.diagnostics()[0].severity, 'warning')
  // A request that is bad on its own is not blamed on the rules.
  const r3 = await ok.createEngine({ cards: { ns: { stock: 'No-Such-Card' }, ew: cards.ew } })
  assert.equal(r3.ok, false)
  assert.equal(ok.source, 'published')

  // A Session on the published rules: the board and the report name them; the engine is made once per card change.
  const pub = rulesFor({})
  await pub.ready() // the pages await this before the Session is made (sharedRules)
  const s = new Session(rbb, { fetchImpl, rules: pub })
  assert.match(s.info.rules_text, /live/)
  const out = await s.run({ deal: DEAL, dealer: 'N', vul: 'None' }, {})
  assert.equal(out.ok, true, JSON.stringify(out.diagnostics))
  assert.equal(out.rules.source, 'published')
  const first = s.engine
  await s.run({ deal: DEAL, dealer: 'E', vul: 'None' }, {})
  assert.equal(s.engine, first, 'same cards: the engine, and the pack in it, is not made again')
  const snap = board.buildSessionSnapshot(rbb, s, { build: { pack_source_commit: 'a'.repeat(40), rules_number: builtIn.rules_number } })
  assert.equal(snap.format, 'rusty-board/1')
  assert.deepEqual([snap.rbb.rules_number, snap.rbb.pack_source_commit, snap.rbb.rules_source, snap.rbb.rules_reason], [live.rules_number, live.source_commit, 'published', null])
  const env = { route: '/', browser: 'Chrome', viewport: { w: 1, h: 1, dpr: 1 }, language: 'en', timestamp: '2026-12-18T00:00:00.000Z' }
  const ctx = rep.reportContext(snap, { note: 'n', page: 'bid-a-deal', env })
  assert.deepEqual([ctx.env.rules, ctx.env.commit], [live.rules_number, live.source_commit])
  // And on the built-in rules (here after a failed fetch) the board says so, and names the build's commit.
  const down = rulesFor({ fail: true })
  await down.ready()
  const s2 = new Session(rbb, { fetchImpl, rules: down })
  await s2.run({ deal: DEAL, dealer: 'N', vul: 'None' }, {})
  assert.ok(s2.getOutput().diagnostics.some((x) => x.severity === 'info' && /built-in rules/.test(x.message)))
  const snap2 = board.buildSessionSnapshot(rbb, s2, { build: { pack_source_commit: 'a'.repeat(40), rules_number: builtIn.rules_number } })
  assert.deepEqual([snap2.rbb.rules_number, snap2.rbb.pack_source_commit, snap2.rbb.rules_source, snap2.rbb.rules_reason], [builtIn.rules_number, 'a'.repeat(40), 'built-in', lr.REASONS.unreachable])
  assert.equal(JSON.parse(JSON.stringify(snap2)).format, 'rusty-board/1')
})

// A card fix published with the rules reaches the page without an engine release (lib/live-rules.js,
// docs/WASM.md): the published pack's stock cards are played ahead of the built-in ones, and listed.
await test('live rules: the published pack\'s stock cards are played and listed', async () => {
  const { createHash } = await import('node:crypto')
  const lr = await import(pathToFileURL(path.join(dist, 'lib', 'live-rules.js')).href)
  const builtIn = JSON.parse(await readFile(path.join(dist, 'rules', 'pack.json'), 'utf8'))
  assert.ok(Object.keys(builtIn.stock_cards ?? {}).includes('21GF-DEFAULT'), 'the built-in pack carries the stock cards')
  const bbsa = builtIn.stock_cards['21GF-DEFAULT'].bbsa
  const edited = bbsa.replace('1NT opening range 15-17 = 1', '1NT opening range 15-17 = 0').replace('1NT opening range 12-14 = 0', '1NT opening range 12-14 = 1')
  assert.notEqual(edited, bbsa)
  const withCards = (cards) => ({ ...builtIn, rules_number: builtIn.rules_number + 1, source_commit: 'e'.repeat(40), stock_cards: cards })
  const rulesFor = async (live) => {
    const text = JSON.stringify(live)
    const fetchFn = async (url) => (url.includes('manifest.json')
      ? { ok: true, status: 200, json: async () => ({ rules_number: live.rules_number, source_commit: live.source_commit, rule_language_version: JSON.parse(rbb.info()).language, pack_sha256: createHash('sha256').update(text).digest('hex') }) }
      : { ok: true, status: 200, text: async () => text })
    const r = new lr.Rules(rbb, { load: () => lr.fetchPublishedPack({ fetchFn, subtle: globalThis.crypto.subtle, timeoutMs: 200 }) })
    await r.ready()
    return r
  }
  const opening = async (rules) => {
    const made = await rules.createEngine({ cards: { ns: '21GF-DEFAULT', ew: '21GF-DEFAULT' } })
    assert.equal(made.ok, true, JSON.stringify(made.diagnostics))
    const b = JSON.parse(rbb.bid(JSON.stringify({ engine: made.engine, hand: 'AK52.KJ7.Q94.K83', dealer: 'N', vul: 'None', auction: '' })))
    return b.call
  }
  const builtInNames = JSON.parse(rbb.info()).stock_cards
  // The unchanged published cards: as the built-in ones.
  const same = await rulesFor(withCards(builtIn.stock_cards))
  assert.equal(same.source, 'published')
  assert.equal(await opening(same), '1NT')
  assert.deepEqual(same.stockCards(), builtInNames)
  // 21GF-DEFAULT edited in the published pack, and a card only it has.
  const live = await rulesFor(withCards({ ...builtIn.stock_cards, '21GF-DEFAULT': { bbsa: edited }, 'Pack-Only': { bbsa: edited } }))
  assert.notEqual(await opening(live), '1NT', 'the published card is the one played')
  assert.ok(live.stockCards().includes('Pack-Only'), 'the published pack\'s new card is listed')
  assert.ok(builtInNames.every((n) => live.stockCards().includes(n)))
  const s = new Session(rbb, { fetchImpl, rules: live })
  assert.ok(s.info.stock_cards.includes('Pack-Only') && s.stock.has('Pack-Only'))
  assert.ok(!builtInNames.includes('Pack-Only'))
  // An older published snapshot without the key: the built-in cards.
  const { stock_cards: _gone, ...old } = builtIn
  const older = await rulesFor({ ...old, rules_number: builtIn.rules_number + 1, source_commit: 'd'.repeat(40) })
  assert.equal(await opening(older), '1NT')
  assert.deepEqual(older.stockCards(), builtInNames)
})

await test('closeness: the engine\'s record becomes one plain line, and the page output carries it', async () => {
  const { closenessLine, closenessHtml, levelOf } = await import(pathToFileURL(path.join(dist, 'lib', 'closeness.js')).href)
  const rec = (o) => ({ unit: 'IMP', best: '4S', next: '6S', margin: 5.2, p_make_best: 0.96, p_make_next: 0.24, p_right: 0.97, grey: 20, layouts: 200, ...o })
  assert.equal(closenessLine(rec()), 'Clear: 4♠ makes about 96% of the time, 6♠ about 24%.')
  assert.equal(closenessLine(rec({ best: '3NT', next: '4H', margin: 0.4, p_make_best: 0.8, p_make_next: 0.7 })),
    'Very close: 3NT over 4♥ by about 0.4 IMPs (they make about 80% and 70%).')
  assert.match(closenessLine(rec({ margin: 0.8 })), /^Close: 4♠ over 6♠ by about 0.8 IMPs/)
  assert.match(closenessLine(rec({ margin: 2.5 })), /^Fairly clear: /)
  assert.equal(levelOf(rec({ margin: 0.49 })), 'toss-up')
  assert.equal(levelOf(rec({ margin: 0.5 })), 'close')
  assert.equal(levelOf(rec({ margin: 1 })), 'fair')
  assert.equal(levelOf(rec({ margin: 4 })), 'clear')
  // An ask says what asking was worth; matchpoints speak of boards, not IMPs.
  assert.equal(closenessLine(rec({ ask_worth: 1.24 })), 'Asking is worth about 1.2 IMPs more than settling for 4♠ now (4♠ makes about 96% of the time, 6♠ about 24%).')
  assert.match(closenessLine(rec({ ask_worth: 0.015 })), /^Asking is about as good as settling for 4♠ now/)
  assert.match(closenessLine(rec({ unit: 'MP', margin: 0.03, best: '6S', next: '6H' })), /^Very close: 6♠ over 6♥ by about 3% of the boards/)
  assert.doesNotMatch(closenessLine(rec()) + closenessLine(rec({ margin: 0.2 })), /grey|entropy|margin/i)
  assert.equal(closenessLine(rec({ next: undefined, margin: 0 })), 'Clear: 4♠ is the only contract left, and makes about 96% of the time.')
  assert.equal(closenessLine(null), null)
  assert.equal(closenessLine({}), null)
  assert.match(closenessHtml(rec(), (t) => t), /title="The engine's estimate/)
  assert.equal(closenessHtml(null), '')
  // The page prints the line's red suits in red, as the Call row does.
  const { redSuits } = await import(pathToFileURL(path.join(dist, 'lib', 'deal.js')).href)
  assert.equal(redSuits('6♥ over 5♦, 4♠'), '6<span class="s-H">♥</span> over 5<span class="s-D">♦</span>, 4♠')
  // The session passes the engine's record through, for the engine's calls only.
  const withRecord = { ...rbb, bid: (q) => JSON.stringify({ ...JSON.parse(rbb.bid(q)), closeness: rec() }) }
  const s = new Session(withRecord, { fetchImpl })
  const out = await s.run({ deal: DEAL, dealer: 'N', vul: 'None' }, { scoring: 'IMP' })
  assert.deepEqual(out.calls[0].closeness, rec())
  const plain = await new Session(rbb, { fetchImpl }).run({ deal: DEAL, dealer: 'N', vul: 'None' }, { scoring: 'IMP' })
  assert.equal(plain.calls[0].closeness, null)
})

if (failed) {
  console.log(`\n${failed} failed`)
  process.exit(1)
}
console.log('\nall passed')
