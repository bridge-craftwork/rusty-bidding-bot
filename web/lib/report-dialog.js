// The beetle: a floating bug button (lower right) and the report dialog, a
// plain-JS port of Bridge-Classroom's BeetleButton.vue and ReportDialog.vue,
// so the two sites report the same way. Shared by the auction explorer and the
// "Bid a deal" page. A press captures the screenshot (the vendored
// modern-screenshot, loaded only now) and opens the dialog; Submit either
// files the report (POST to Classroom's /api/bug-report, lib/report.js) or
// saves a local ticket (lib/report-local.js, on this machine only).
// Classroom's long-press field kit is not ported: it belongs to its arranger.

import { apiBaseFrom, reportBody, reportMessage, sendReport, pageEnv, NOTE_MAX, NAME_MAX } from './report.js'
import { localReportsEnabled, saveLocal, ensureDirHandle, writeClipboard, SINK_KEY } from './report-local.js'
import { reportContext } from './report.js'

// Read when the module loads: the explorer rewrites the query string as you click.
const API_BASE = apiBaseFrom(globalThis.location?.search ?? '')
const SHOT = '../vendor/modern-screenshot/modern-screenshot.mjs'
const ANON_KEY = 'rbbReportAnonymous'
const NAME_KEY = 'rbbReportName'
const PUBLIC_KEY = 'rbbReportPublic'

const store = {
  get: (k) => { try { return localStorage.getItem(k) } catch { return null } },
  set: (k, v) => { try { localStorage.setItem(k, v) } catch { /* private mode */ } },
}
const esc = (s) => String(s ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c])

/** The page as a JPEG blob, or null (best effort: a report without a screenshot is still useful). */
async function captureScreenshot(maxWidth = 1600, quality = 0.8) {
  const freeze = document.createElement('style')
  freeze.textContent = '*,*::before,*::after{transition:none!important;animation:none!important}.beetle-root{visibility:hidden!important}'
  try {
    document.head.append(freeze)
    const { domToBlob } = await import(SHOT)
    const el = document.body
    const scale = Math.min(1, maxWidth / Math.max(1, el.scrollWidth || el.clientWidth || maxWidth))
    return await domToBlob(el, { type: 'image/jpeg', quality, scale })
  } catch (e) {
    console.warn('report: screenshot failed', e)
    return null
  } finally { freeze.remove() }
}

function toBase64(blob) {
  return new Promise((resolve, reject) => {
    const r = new FileReader()
    r.onload = () => { const s = String(r.result); resolve(s.slice(s.indexOf(',') + 1)) }
    r.onerror = () => reject(r.error)
    r.readAsDataURL(blob)
  })
}

/** The "what gets sent" lines for the current choices. */
export function manifestLines({ hasShot, anonymous, name, email, isPublic, sink }) {
  if (sink === 'local') return ['Nothing is sent: the report is saved to a local ticket folder on this machine.']
  const lines = [
    hasShot ? 'A screenshot of this page (approximate), kept private' : 'No screenshot',
    'The board on screen: auction, deal (if any), cards and what each call means, kept private with the bundle',
    "This page's address, the rbb version and your browser and window size",
    'Your note above',
  ]
  if (anonymous) lines.push('No name or contact: filed anonymously')
  else {
    lines.push(`Your name: ${name || '(blank)'}`)
    if (email) lines.push(`Contact email: ${email} (the private issue only)`)
  }
  lines.push(isPublic
    ? 'PUBLIC issue on GitHub (bridge-craftwork/rusty-bidding-bot): your note, the auction, deal and cards. Never your name, email or screenshot.'
    : 'No public issue: filed privately only')
  return lines
}

/**
 * Mount the beetle. `getSnapshot` returns the page's board snapshot (async);
 * `page` is "explorer" or "bid-a-deal". `deps` replaces fetch, the screenshot
 * and local saving in tests.
 */
export function installReport({ getSnapshot, page, deps = {} }) {
  const localOk = (deps.localEnabled ?? localReportsEnabled)()
  const root = document.createElement('div')
  root.className = 'beetle-root'
  root.innerHTML = '<button type="button" class="beetle-btn" aria-label="Report a bug" title="Report a bug">🐞</button><div class="beetle-toast" role="status" hidden></div>'
  document.body.append(root)
  const btn = root.querySelector('.beetle-btn')
  const toast = root.querySelector('.beetle-toast')
  let toastTimer = null
  const flash = (msg) => { toast.textContent = msg; toast.hidden = false; clearTimeout(toastTimer); toastTimer = setTimeout(() => { toast.hidden = true }, 4500) }

  let overlay = null
  let shot = null
  let url = null

  const close = () => { overlay?.remove(); overlay = null; if (url) URL.revokeObjectURL(url); url = null; shot = null }

  btn.addEventListener('click', async () => {
    if (overlay || btn.disabled) return
    btn.disabled = true
    try { shot = await (deps.capture ?? captureScreenshot)() } finally { btn.disabled = false }
    open()
  })

  function open() {
    const state = {
      kind: 'bug',
      sink: localOk && store.get(SINK_KEY) === 'local' ? 'local' : 'issue',
      anonymous: store.get(ANON_KEY) !== 'false',
      name: store.get(NAME_KEY) || '',
      email: '',
      isPublic: store.get(PUBLIC_KEY) !== 'false',
      note: '',
      busy: false,
    }
    url = shot ? URL.createObjectURL(shot) : null
    overlay = document.createElement('div')
    overlay.className = 'br-overlay'
    overlay.innerHTML = `
<div class="br-dialog" role="dialog" aria-labelledby="br-title">
  <div class="br-header"><h2 id="br-title" class="br-title"></h2><button type="button" class="br-x" aria-label="Close">×</button></div>
  <div class="br-body">
    <div class="br-compose">
      <div class="br-toggle" role="tablist" aria-label="Report type">
        <button type="button" class="br-toggle-btn" data-kind="bug" role="tab">🐞 Bug</button>
        <button type="button" class="br-toggle-btn" data-kind="feature" role="tab">💡 Feature</button>
      </div>
      ${localOk ? `<div class="br-toggle" role="tablist" aria-label="Where to send">
        <button type="button" class="br-toggle-btn" data-sink="issue" role="tab">File issue</button>
        <button type="button" class="br-toggle-btn" data-sink="local" role="tab">Local report</button>
      </div>` : ''}
      ${url ? `<div class="br-shot"><img src="${url}" alt="Captured screenshot"></div>` : '<p class="br-noshot">No screenshot was captured.</p>'}
      <textarea class="br-textarea" rows="4" maxlength="${NOTE_MAX}"></textarea>
      <div class="br-issue">
        <label class="br-check"><input type="checkbox" name="anon"><span>Report anonymously</span></label>
        <div class="br-ident">
          <div class="br-field"><label class="br-label" for="br-name">Name shown on the report</label>
            <input id="br-name" class="br-input" name="name" type="text" maxlength="${NAME_MAX}" placeholder="Your name or an alias"></div>
          <div class="br-field"><label class="br-label" for="br-email">Email, if you would like an answer <span class="br-opt">(optional; the private issue only)</span></label>
            <input id="br-email" class="br-input" name="email" type="email" autocomplete="email"></div>
        </div>
        <label class="br-check"><input type="checkbox" name="public"><span>Also file a public issue on GitHub with the note, auction, deal and cards (never your name, email or screenshot)</span></label>
      </div>
      <details class="br-manifest"><summary>What gets sent</summary><ul></ul><p class="br-manifest-note">The rest goes privately to the maintainers.</p></details>
      <p class="br-env"></p>
      <p class="br-status" role="status" aria-live="polite" hidden></p>
      <div class="br-actions"><button type="button" class="br-btn br-btn-secondary" data-cancel>Cancel</button><button type="button" class="br-btn br-btn-primary" data-submit></button></div>
    </div>
    <div class="br-manual" hidden>
      <p class="br-saved">✓ Saved</p>
      <p class="br-path"><code></code></p>
      <p class="br-copyfail">Couldn't copy automatically: copy the prompt below.</p>
      <label class="br-label">Claude Code prompt</label>
      <textarea class="br-prompt" readonly rows="7"></textarea>
      <div class="br-actions"><button type="button" class="br-btn br-btn-secondary" data-cancel>Close</button><button type="button" class="br-btn br-btn-primary" data-copy>Copy prompt &amp; close</button></div>
    </div>
  </div>
</div>`
    document.body.append(overlay)
    const q = (s) => overlay.querySelector(s)
    const note = q('.br-textarea')
    const submit = q('[data-submit]')
    const status = q('.br-status')
    const env = pageEnv()
    const say = (text, kind = '') => { status.hidden = !text; status.textContent = text; status.className = `br-status ${kind}` }

    const render = () => {
      q('.br-title').textContent = state.kind === 'feature' ? '💡 Request a feature' : '🐞 Report a bug'
      note.placeholder = state.kind === 'feature' ? 'What would you like to see? Why would it help?' : 'What went wrong? What did you expect?'
      for (const b of overlay.querySelectorAll('[data-kind]')) { b.classList.toggle('active', b.dataset.kind === state.kind); b.setAttribute('aria-selected', b.dataset.kind === state.kind) }
      for (const b of overlay.querySelectorAll('[data-sink]')) { b.classList.toggle('active', b.dataset.sink === state.sink); b.setAttribute('aria-selected', b.dataset.sink === state.sink) }
      q('.br-issue').hidden = state.sink !== 'issue'
      q('.br-ident').hidden = state.anonymous
      q('[name=anon]').checked = state.anonymous
      q('[name=public]').checked = state.isPublic
      submit.disabled = state.busy || !state.note.trim()
      submit.textContent = state.busy ? (state.sink === 'issue' ? 'Filing…' : 'Saving…') : state.sink === 'local' ? 'Submit' : state.kind === 'feature' ? 'Submit request' : 'Submit report'
      q('.br-manifest ul').innerHTML = manifestLines({ hasShot: !!shot, anonymous: state.anonymous, name: state.name.trim(), email: state.email.trim(), isPublic: state.isPublic, sink: state.sink }).map((l) => `<li>${esc(l)}</li>`).join('')
      q('.br-env').textContent = [`app: ${page}`, env.browser, env.viewport && `${env.viewport.w}×${env.viewport.h}@${env.viewport.dpr}`, `rbb ${deps.version ?? ''}`.trim()].filter(Boolean).join('  ·  ')
    }
    render()
    note.focus()

    overlay.addEventListener('click', (e) => {
      const k = e.target.closest('[data-kind]'); if (k) { state.kind = k.dataset.kind; render(); return }
      const s = e.target.closest('[data-sink]'); if (s) { state.sink = s.dataset.sink; store.set(SINK_KEY, state.sink); render(); return }
      if (e.target.closest('.br-x, [data-cancel]')) close()
    })
    note.addEventListener('input', () => { state.note = note.value; render() })
    q('[name=anon]').addEventListener('change', (e) => { state.anonymous = e.target.checked; store.set(ANON_KEY, String(state.anonymous)); render() })
    q('[name=public]').addEventListener('change', (e) => { state.isPublic = e.target.checked; store.set(PUBLIC_KEY, String(state.isPublic)); render() })
    q('[name=name]').value = state.name
    q('[name=name]').addEventListener('input', (e) => { state.name = e.target.value; render() })
    q('[name=email]').addEventListener('input', (e) => { state.email = e.target.value; render() })

    // Drag by the header, so the page underneath stays visible.
    const dlg = q('.br-dialog')
    q('.br-header').addEventListener('pointerdown', (e) => {
      if (e.target.closest('.br-x')) return
      const r = dlg.getBoundingClientRect()
      dlg.style.cssText += `;position:fixed;left:${r.left}px;top:${r.top}px;margin:0`
      const dx = e.clientX - r.left, dy = e.clientY - r.top
      const move = (m) => { dlg.style.left = `${Math.max(0, Math.min(m.clientX - dx, innerWidth - dlg.offsetWidth))}px`; dlg.style.top = `${Math.max(0, Math.min(m.clientY - dy, innerHeight - dlg.offsetHeight))}px` }
      const up = () => { removeEventListener('pointermove', move); removeEventListener('pointerup', up) }
      addEventListener('pointermove', move); addEventListener('pointerup', up)
      e.preventDefault()
    })

    submit.addEventListener('click', async () => {
      if (state.busy || !state.note.trim()) return
      state.busy = true; say(''); render()
      try {
        const named = state.sink === 'issue' && !state.anonymous && state.name.trim()
        const name = named ? state.name.trim() : null
        const email = state.sink === 'issue' && !state.anonymous && state.email.trim() ? state.email.trim() : null
        if (state.sink === 'issue' && name) store.set(NAME_KEY, name)
        // The directory picker needs the click's activation: resolve it before any await that takes long.
        const dirHandle = state.sink === 'local' ? await (deps.dirHandle ?? ensureDirHandle)().catch(() => null) : null
        const snap = await getSnapshot()
        const note = state.note.trim()
        const isPublic = state.sink === 'issue' && state.isPublic
        if (state.sink === 'local') {
          const context = reportContext(snap, { note, page, env, kind: state.kind, isPublic: false })
          const r = await saveLocal({ context, snap, screenshot: shot }, { dirHandle, deps: deps.local })
          if (r.copied) { close(); flash('✓ Saved and prompt copied to clipboard') } else {
            q('.br-compose').hidden = true
            q('.br-manual').hidden = false
            q('.br-manual code').textContent = r.path
            q('.br-prompt').value = r.ccPrompt
            q('[data-copy]').addEventListener('click', async () => { if (await writeClipboard(r.ccPrompt)) { close(); flash('✓ Prompt copied') } })
          }
          return
        }
        const b64 = shot ? await toBase64(shot) : null
        const { body, left_out } = reportBody(snap, { note, name, email, page, env, screenshot: b64, kind: state.kind, isPublic })
        const r = await sendReport(body, { fetchImpl: deps.fetchImpl, apiBase: API_BASE })
        if (r.ok) {
          const what = state.kind === 'feature' ? 'Feature requested' : 'Bug reported'
          close()
          flash(`✓ ${what}${r.issue_number ? `, issue #${r.issue_number}` : ''}${left_out.length ? ` (left out, to fit: ${left_out.join(', ')})` : ''}`)
        } else say(reportMessage(r), 'error')
      } catch (err) {
        say(`Could not build the report: ${err?.message ?? err}`, 'error')
      } finally {
        state.busy = false
        if (overlay) render()
      }
    })
  }
  return { open: () => btn.click(), close, root }
}
