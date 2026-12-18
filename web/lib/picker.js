// The scenario picker's logic, kept free of the DOM so the tests can reach it:
// a random start board, the name filter, and the keyboard model.

/** A board 1..count chosen with `random` (a float in [0, 1)); 500 boards by default. */
export function randomBoard(count = 500, random = Math.random) {
  return Math.min(count, Math.floor(random() * count) + 1)
}

/**
 * The menu sections ({label, items: [{name, label}]}) narrowed to the items
 * whose name or label contains `query` (case-insensitive substring);
 * sections left empty drop out. An empty query keeps everything.
 */
export function filterScenarios(sections, query) {
  const q = String(query ?? '').trim().toLowerCase()
  if (!q) return sections
  return sections
    .map((s) => ({ ...s, items: s.items.filter((it) => `${it.name} ${it.label ?? ''}`.toLowerCase().includes(q)) }))
    .filter((s) => s.items.length)
}

/** Every item of the sections, in menu order. */
export const flatItems = (sections) => sections.flatMap((s) => s.items)

/**
 * The keyboard model of the filter box: `{query, active}` plus the matches.
 * `key(k)` takes ArrowDown, ArrowUp, Enter, Escape and returns
 * `{pick}` (a scenario name), `{clear: true}`, or null.
 */
export class PickerModel {
  constructor(sections) {
    this.sections = sections
    this.query = ''
    this.active = 0
  }
  get matches() { return flatItems(filterScenarios(this.sections, this.query)) }
  type(query) { this.query = query; this.active = 0 }
  key(k) {
    const n = this.matches.length
    if (k === 'ArrowDown') { if (n) this.active = (this.active + 1) % n; return null }
    if (k === 'ArrowUp') { if (n) this.active = (this.active - 1 + n) % n; return null }
    if (k === 'Enter') return n ? { pick: this.matches[this.active].name } : null
    if (k === 'Escape') { this.query = ''; this.active = 0; return { clear: true } }
    return null
  }
}
