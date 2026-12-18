// The "Report a problem" dialog: a plain <dialog> over lib/report.js. Shared
// by the auction explorer and the "Bid a deal" page. On click it captures the
// screenshot (the vendored modern-screenshot, loaded only now), then opens
// the form; sending POSTs to Classroom's /api/bug-report.

import { apiBaseFrom, reportBody, reportMessage, sendReport, pageEnv, NOTE_MAX, NAME_MAX } from './report.js'

// Read when the module loads: the explorer rewrites the query string as you click.
const API_BASE = apiBaseFrom(globalThis.location?.search ?? '')
const SHOT = '../vendor/modern-screenshot/modern-screenshot.mjs'

/** The page as a JPEG blob, or null (best effort: a report without a screenshot is still useful). */
async function captureScreenshot(maxWidth = 1600, quality = 0.8) {
  try {
    const { domToBlob } = await import(SHOT)
    const el = document.body
    const scale = Math.min(1, maxWidth / Math.max(1, el.scrollWidth || el.clientWidth || maxWidth))
    return await domToBlob(el, { type: 'image/jpeg', quality, scale })
  } catch (e) {
    console.warn('report: screenshot failed', e)
    return null
  }
}

function toBase64(blob) {
  return new Promise((resolve, reject) => {
    const r = new FileReader()
    r.onload = () => { const s = String(r.result); resolve(s.slice(s.indexOf(',') + 1)) }
    r.onerror = () => reject(r.error)
    r.readAsDataURL(blob)
  })
}

const FORM = `
<form method="dialog" class="report-form">
  <h2>Report a problem</h2>
  <label>What went wrong? <span class="hint">(required)</span>
    <textarea name="note" rows="5" maxlength="${NOTE_MAX}" required></textarea></label>
  <p class="hint"><span data-count>0</span> / ${NOTE_MAX}</p>
  <label>Your name <span class="hint">(optional)</span> <input name="name" maxlength="${NAME_MAX}" autocomplete="name"></label>
  <label>Your email <span class="hint">(optional, if you want an answer)</span> <input name="email" type="email" autocomplete="email"></label>
  <label class="check"><input name="shot" type="checkbox" checked> include a screenshot</label>
  <p class="hint">This sends your note, the auction and cards on screen, your browser and window size (and a screenshot if ticked) to the bridge-craftwork maintainers, filed privately. Your name and email are seen only by them.</p>
  <p class="status" role="status" aria-live="polite" hidden></p>
  <div class="row"><button type="submit" value="send" class="primary">Send report</button> <button type="button" data-close>Close</button></div>
</form>`

/**
 * Wire `button` to the dialog. `getSnapshot` returns the page's board
 * snapshot (async); `page` is "explorer" or "bid-a-deal". `deps` replaces
 * fetch and the screenshot in tests.
 */
export function installReport(button, { getSnapshot, page, deps = {} }) {
  const dlg = document.createElement('dialog')
  dlg.className = 'report'
  dlg.innerHTML = FORM
  document.body.append(dlg)
  const form = dlg.querySelector('form')
  const status = dlg.querySelector('.status')
  const send = form.querySelector('button[type=submit]')
  let blob = null
  const say = (text, kind = '') => { status.hidden = !text; status.textContent = text; status.className = `status ${kind}` }

  form.note.addEventListener('input', () => { dlg.querySelector('[data-count]').textContent = form.note.value.length })
  dlg.querySelector('[data-close]').addEventListener('click', () => dlg.close())

  button.addEventListener('click', async () => {
    button.disabled = true
    try {
      blob = await (deps.capture ?? captureScreenshot)()
    } finally { button.disabled = false }
    form.shot.disabled = !blob
    form.shot.checked = !!blob
    say('')
    send.disabled = false
    dlg.showModal()
  })

  form.addEventListener('submit', async (e) => {
    e.preventDefault()
    const note = form.note.value.trim()
    if (!note) { say('Please say what went wrong.', 'error'); return }
    send.disabled = true
    say('Sending…')
    try {
      const snap = await getSnapshot()
      const shot = form.shot.checked && blob ? await toBase64(blob) : null
      const { body, left_out } = reportBody(snap, {
        note, name: form.name.value.trim() || null, email: form.email.value.trim() || null, page, env: pageEnv(), screenshot: shot,
      })
      const r = await sendReport(body, { fetchImpl: deps.fetchImpl, apiBase: API_BASE })
      say(reportMessage(r) + (r.ok && left_out.length ? ` (Left out, to fit: ${left_out.join(', ')}.)` : ''), r.ok ? 'ok' : 'error')
      send.disabled = r.ok
      if (r.ok) form.note.value = ''
    } catch (err) {
      say(`Could not build the report: ${err?.message ?? err}`, 'error')
      send.disabled = false
    }
  })
  return dlg
}
