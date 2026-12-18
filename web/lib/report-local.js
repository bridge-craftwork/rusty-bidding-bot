// Local report: the beetle's second sink, for testing on a developer's own
// machine. Like Bridge-Classroom's devSink it uses the File System Access API
// (Chrome, Edge): the developer picks the checkout's `tickets/` folder once
// (the handle is kept in IndexedDB), and a report is written as a workbench
// ticket, `tickets/YYYY/MM/DD/NN.open.<slug>/{ticket.md, context.json,
// board.json, screenshot.jpg}`, which probes/tools/ticket.py lists and closes.
// A Claude Code prompt goes to the clipboard first. Without the API (Safari,
// Firefox) one `<slug>-<stamp>.bundle.json` is downloaded instead.
// The path, prompt and ticket text are pure functions, tested in Node.

export const LOCAL_FLAG = 'rbbLocalReports'
export const SINK_KEY = 'rbbBugSink'

/** Local report shows on this machine (localhost, 127.0.0.1, [::1]) and wherever localStorage `rbbLocalReports` is "1". */
export function localReportsEnabled(loc = globalThis.location, storage = null) {
  try {
    if (['localhost', '127.0.0.1', '[::1]'].includes(loc?.hostname)) return true
    return (storage ?? globalThis.localStorage)?.getItem(LOCAL_FLAG) === '1'
  } catch { return ['localhost', '127.0.0.1', '[::1]'].includes(loc?.hostname) }
}

const pad2 = (n) => String(n).padStart(2, '0')

export function slugify(note) {
  const s = String(note || '').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 40).replace(/-+$/, '')
  return s || 'report'
}

/** The next ticket folder name for a day: `NN.open.<slug>`, NN one past the largest number there (from 01). */
export function nextTicketName(existing, slug) {
  const used = existing.map((n) => /^(\d+)\./.exec(n)?.[1]).filter(Boolean).map(Number)
  return `${pad2(Math.max(0, ...used) + 1)}.open.${slug}`
}

/** `tickets/YYYY/MM/DD`, from local time (as the workbench numbers a day's tickets). */
export function dayPath(now = new Date()) {
  return `tickets/${now.getFullYear()}/${pad2(now.getMonth() + 1)}/${pad2(now.getDate())}`
}

const yamlScalar = (s) => {
  const v = String(s ?? '')
  if (!v) return ''
  return /^[A-Za-z0-9_./:+-]+$/.test(v) && !/^[-:]/.test(v) ? v : `"${v.replace(/\\/g, '\\\\').replace(/"/g, '\\"')}"`
}

const firstLine = (note) => String(note || '').split('\n').map((l) => l.trim()).find(Boolean) ?? ''
const cell = (s) => String(s ?? '').replace(/\|/g, '\\|').replace(/\n/g, ' ')

/** ticket.md: frontmatter as the workbench writes it (ticket.py edits status, resolution and refs), the note, the board and how to replay. */
export function ticketMarkdown({ context, snap, dir, now = new Date() }) {
  const b = context.board ?? {}
  const kind = context.kind === 'feature' ? 'feature' : 'bug'
  const title = `${kind === 'feature' ? 'Feature' : 'Bug'}: ${firstLine(context.note).slice(0, 80) || 'report'}`
  const rows = (b.calls ?? []).map((c) => `| ${c.index + 1} | ${c.seat} | ${cell(c.call)} | ${cell(c.by)} | ${cell(c.meaning)} | ${cell(c.rule)} |`)
  return [
    '---', 'status: open', `kind: ${kind}`, `created: ${yamlScalar(now.toISOString())}`, `commit: ${yamlScalar(context.env?.commit)}`,
    `scenario: ${yamlScalar(b.source === 'auction-explorer' || b.source === 'bid-a-deal' ? '' : b.source)}`, `board: ${yamlScalar(b.board)}`,
    'issue: ', 'resolution: ', 'refs: []', '---', '',
    `# ${title}`, '', '## Note', '', String(context.note || '').trim() || '_(no note)_', '',
    '## Board', '',
    `Auction: \`${b.auction || '(empty)'}\` · dealer ${b.dealer} · vul ${b.vulnerable} · ${b.scoring}` + (b.contract ? ` · contract ${b.contract} by ${b.declarer}` : ''),
    b.deal ? `\nDeal: \`${b.deal}\`` : '',
    snap ? `\nCards: NS ${snap.cards.ns.name} (${snap.cards.ns.kind}) · EW ${snap.cards.ew.name} (${snap.cards.ew.kind})` : '',
    '', '| # | Seat | Call | By | Meaning | Rule |', '|---|---|---|---|---|---|', ...rows, '',
    '## Replay', '', '```', `probes/tools/board_json.py ${dir}board.json --run`, '```', '',
    '`board.json` is the saved `rusty-board/1` (docs/WEB.md, "Saved boards"); `context.json` is the report context and is evidence: never edit it.', '',
    '## Env', '', '```json', JSON.stringify(context.env ?? {}, null, 2), '```', '',
  ].filter((l) => l !== null).join('\n')
}

/** The Claude Code prompt for a saved report (copied to the clipboard when it is saved). */
export function buildPrompt({ path, context, singleFile = false }) {
  const env = context?.env ?? {}
  const note = String(context?.note || '').trim()
  const v = env.viewport
  const coords = [
    env.page && `page: ${env.page}`,
    env.version && `rbb ${env.version}`,
    env.rules != null && `rules ${env.rules}`,
    env.commit && `pack ${String(env.commit).slice(0, 8)}`,
    env.browser,
    v && `viewport ${v.w}x${v.h}@${v.dpr}`,
  ].filter(Boolean).join(' · ')
  const where = singleFile
    ? `The report is one JSON file, \`${path}\`: \`context\`, \`board\` (the rusty-board/1 snapshot) and \`screenshot\` (a data URL). Save its \`board\` field as board.json to replay it.`
    : `The ticket dir is \`${path}\`: \`ticket.md\`, \`context.json\`, \`board.json\` (rusty-board/1) and \`screenshot.jpg\`.`
  return [
    `${context?.kind === 'feature' ? 'Feature request' : 'Bug report'} captured from the rusty-bidding-bot web site.`,
    [`Reporter note: ${note || '(none)'}`, coords ? `Env: ${coords}` : null].filter(Boolean).join('\n'),
    `${where}\nRead \`ticket.md\` and \`context.json\` first (\`context.json\` is evidence: never edit it). Replay the board with \`probes/tools/board_json.py ${singleFile ? '<board.json>' : `${path}board.json`} --run\`, and use \`rbb bid rules\` and \`rbb explain-auction\` on the position to see which rules apply.`,
    `Follow CLAUDE.md "Tickets": diagnose before changing anything, then record the verdict with \`probes/tools/ticket.py status <dir> resolved|wontfix|duplicate --resolution "..." --refs ...\`.`,
  ].join('\n\n')
}

// ── the directory handle, kept in IndexedDB ──
const IDB_NAME = 'rbb-report-local'
const idb = () => new Promise((resolve, reject) => {
  const r = indexedDB.open(IDB_NAME, 1)
  r.onupgradeneeded = () => r.result.createObjectStore('handles')
  r.onsuccess = () => resolve(r.result)
  r.onerror = () => reject(r.error)
})
async function idbGet(key) {
  const db = await idb()
  return new Promise((resolve, reject) => { const q = db.transaction('handles').objectStore('handles').get(key); q.onsuccess = () => resolve(q.result); q.onerror = () => reject(q.error) })
}
async function idbSet(key, val) {
  const db = await idb()
  return new Promise((resolve, reject) => { const q = db.transaction('handles', 'readwrite').objectStore('handles').put(val, key); q.onsuccess = () => resolve(); q.onerror = () => reject(q.error) })
}

export const supportsDirectoryPicker = () => typeof globalThis.showDirectoryPicker === 'function'

async function permitted(handle) {
  if (!handle?.queryPermission) return true
  const o = { mode: 'readwrite' }
  return (await handle.queryPermission(o)) === 'granted' || (await handle.requestPermission(o)) === 'granted'
}

/** The saved directory handle, or one the developer picks (call under a click). Null where the API is missing. */
export async function ensureDirHandle() {
  if (!supportsDirectoryPicker()) return null
  const saved = await idbGet('dir').catch(() => null)
  if (saved && await permitted(saved).catch(() => false)) return saved
  const h = await globalThis.showDirectoryPicker({ id: 'rbb-tickets', mode: 'readwrite' })
  await idbSet('dir', h).catch(() => {})
  return h
}

async function writeFile(dir, name, contents) {
  const f = await dir.getFileHandle(name, { create: true })
  const w = await f.createWritable()
  await w.write(contents)
  await w.close()
}

async function entryNames(dir) {
  const names = []
  for await (const [name] of dir.entries()) names.push(name)
  return names
}

const dataUrl = (blob) => new Promise((resolve) => {
  if (!blob) return resolve(null)
  const r = new FileReader()
  r.onload = () => resolve(r.result)
  r.onerror = () => resolve(null)
  r.readAsDataURL(blob)
})

/**
 * Save a report locally. `bundle`: `{context, snap, screenshot (Blob|null)}`.
 * `dirHandle`: the picked directory (the checkout's `tickets/`, or the
 * checkout, in which case `tickets/` is made), or null for the single-file
 * download. `deps`: `{now, clipboard(text), download(name, blob)}` for tests.
 * The prompt is copied BEFORE the writes (the freshest click activation).
 * Returns `{path, singleFile, ccPrompt, copied}`.
 */
export async function saveLocal(bundle, { dirHandle, deps = {} } = {}) {
  const { context, snap, screenshot } = bundle
  const now = deps.now ?? new Date()
  const slug = slugify(context?.note)
  const singleFile = !dirHandle
  let path
  let dayDir = null
  let name = null
  if (singleFile) {
    const stamp = `${now.getFullYear()}${pad2(now.getMonth() + 1)}${pad2(now.getDate())}-${pad2(now.getHours())}${pad2(now.getMinutes())}${pad2(now.getSeconds())}`
    path = `${slug}-${stamp}.bundle.json`
  } else {
    const root = dirHandle.name === 'tickets' ? dirHandle : await dirHandle.getDirectoryHandle('tickets', { create: true })
    dayDir = root
    for (const part of dayPath(now).split('/').slice(1)) dayDir = await dayDir.getDirectoryHandle(part, { create: true })
    name = nextTicketName(await entryNames(dayDir), slug)
    path = `${dayPath(now)}/${name}/`
  }
  const ccPrompt = buildPrompt({ path, context, singleFile })
  const copied = await (deps.clipboard ?? writeClipboard)(ccPrompt)
  if (singleFile) {
    const single = { context, board: snap, screenshot: await dataUrl(screenshot) }
    ;(deps.download ?? download)(path, new Blob([JSON.stringify(single, null, 2)], { type: 'application/json' }))
  } else {
    const dir = await dayDir.getDirectoryHandle(name, { create: true })
    await writeFile(dir, 'ticket.md', ticketMarkdown({ context, snap, dir: path, now }))
    await writeFile(dir, 'context.json', JSON.stringify(context, null, 2))
    await writeFile(dir, 'board.json', JSON.stringify(snap, null, 2))
    if (screenshot) await writeFile(dir, 'screenshot.jpg', screenshot)
  }
  return { path, singleFile, ccPrompt, copied }
}

function download(name, blob) {
  const a = document.createElement('a')
  a.href = URL.createObjectURL(blob)
  a.download = name
  document.body.append(a)
  a.click()
  a.remove()
  setTimeout(() => URL.revokeObjectURL(a.href), 1000)
}

/** Best-effort clipboard write (the Clipboard API, then a hidden textarea). */
export async function writeClipboard(text) {
  try {
    // A permission prompt that never answers must not hang the save: give the async API 1.5 s.
    await Promise.race([navigator.clipboard.writeText(text), new Promise((_, rej) => setTimeout(() => rej(new Error('clipboard timeout')), 1500))])
    return true
  } catch {
    const ta = document.createElement('textarea')
    ta.value = text
    ta.style.cssText = 'position:fixed;opacity:0'
    document.body.append(ta)
    ta.focus()
    ta.select()
    let ok = false
    try { ok = document.execCommand('copy') } catch { ok = false }
    ta.remove()
    return ok
  }
}
