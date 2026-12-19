// How sure the engine was of a contract decision, in words a club player reads.
//
// The engine returns a `closeness` record (docs/CONTRACT.md) with a call it chose through
// `we.place` / `we.worth_ask`: the best contract, the next best, how much better the first is
// and how often each makes in the layouts the engine counted. These are estimates from what the
// hand can know of partner, not facts about the deal, and the line says so ("about"; the title).
// DOM-free: the page and the tests both import this.

/** Where "close" ends, from the margin table of docs/kk-relay-finish.md section 4 (IMPs). */
export const VERY_CLOSE = 0.5
export const CLOSE = 1
export const CLEAR = 4

/** What the line is hedged with, for a tooltip. */
export const CAVEAT = "The engine's estimate from what this hand can know of partner's hand. The real deal may differ."

const pct = (p) => `${Math.round(p * 100)}%`

const SYMBOL = { C: '♣', D: '♦', H: '♥', S: '♠' }
/** "4S" as the page writes a call: 4♠; notrump stays "3NT". */
const bidWord = (b) => String(b).replace(/([CDHS])$/, (m) => SYMBOL[m])

/** The margin as the table reads it: IMPs, or for matchpoints (net share of boards won) the nearest IMP-sized figure. */
export function marginInImps(c) {
  return c.unit === 'MP' ? c.margin * 10 : c.margin
}

/** `clear` / `fair` / `close` / `toss-up`, by the table's margins. */
export function levelOf(c) {
  const m = marginInImps(c)
  if (c.next == null) return 'clear'
  if (m < VERY_CLOSE) return 'toss-up'
  if (m < CLOSE) return 'close'
  if (m < CLEAR) return 'fair'
  return 'clear'
}

const LABEL = { 'toss-up': 'Very close', close: 'Close', fair: 'Fairly clear', clear: 'Clear' }

function by(c) {
  if (c.unit === 'MP') {
    const share = Math.round(c.margin * 100)
    return share < 1 ? 'by a hair' : `by about ${share}% of the boards`
  }
  const v = Math.round(c.margin * 10) / 10
  return v === 1 ? 'by about 1 IMP' : `by about ${v.toFixed(1)} IMPs`
}

/**
 * The one line for a call, or null when there is nothing to say. `closeness` is the engine's
 * record. Examples: "Clear: 4S makes about 96% of the time, 6S about 24%." and
 * "Close: 3NT over 4H by about 0.4 IMPs (they make about 80% and 70%)."
 * An ask says what asking was worth instead.
 */
export function closenessLine(closeness) {
  const c = closeness
  if (!c || typeof c !== 'object' || !c.best) return null
  const level = levelOf(c)
  const makes = c.next == null
    ? `${bidWord(c.best)} makes about ${pct(c.p_make_best)} of the time`
    : `${bidWord(c.best)} makes about ${pct(c.p_make_best)} of the time, ${bidWord(c.next)} about ${pct(c.p_make_next ?? 0)}`
  // An ask: the question beats stopping now, which is what the line says.
  if (typeof c.ask_worth === 'number') {
    if (c.unit === 'MP') return `Asking looked better than settling for ${bidWord(c.best)} now (${makes}).`
    if (c.ask_worth < 0.05) return `Asking is about as good as settling for ${bidWord(c.best)} now (${makes}).`
    return `Asking is worth about ${c.ask_worth.toFixed(1)} IMPs more than settling for ${bidWord(c.best)} now (${makes}).`
  }
  let line
  if (c.next == null) {
    line = `${LABEL[level]}: ${bidWord(c.best)} is the only contract left, and makes about ${pct(c.p_make_best)} of the time.`
  } else if (level === 'clear' || level === 'fair') {
    line = `${LABEL[level]}: ${makes}.`
  } else {
    line = `${LABEL[level]}: ${bidWord(c.best)} over ${bidWord(c.next)} ${by(c)} (they make about ${pct(c.p_make_best)} and ${pct(c.p_make_next ?? 0)}).`
  }
  return line
}

/** The line as a short HTML paragraph with the caveat as its tooltip, or ''. `esc` escapes text. */
export function closenessHtml(closeness, esc = (s) => s) {
  const line = closenessLine(closeness)
  if (!line) return ''
  return `<span class="closeness closeness-${levelOf(closeness)}" title="${esc(CAVEAT)}">${esc(line)}</span>`
}
