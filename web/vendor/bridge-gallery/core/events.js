// Clicks, shared by both renderers. Interactive elements carry data-act (and
// data-* details); one delegated listener turns a click into an event:
//
//   { type: 'card', card: 'SK', seat: 'W' }     a playable card
//   { type: 'call', call: '1H' | 'P' | 'X' | 'XX' }
//   { type: 'level', level: 3 }                 bidding box level (handled inside)
//   { type: 'contract' }                        contract chip: toggles the auction (handled inside)
//   { type: 'action', id: 'invite' }            a chrome button
//   { type: 'board', n: 5 }                     a board circle
//   { type: 'mode', mode: 'Watch' }             Watch / Answer / Play
//   { type: 'watch', table: 'Table 2' }         a console table's Watch button
//   { type: 'tilebid', table } / { type: 'density', value }   console UI (handled inside)
//   { type: 'claim', table }                    a console table's Claim button
//   { type: 'trick', n } / tilemenu / tab        UI: highlight a trick, open a table's menu, switch panel tab (handled inside)
//   { type: 'jump', table }                     status grid box: scroll to that table (handled inside)
//   { type: 'rotation', value }                 rotation option in the console panel
//   any event inside a console table also carries { table }
//   { type: 'seat', seat: 'N' }                 a nameplate (in a console table, with its { table })
//   { type: 'callinfo', value: '3' }            a call that has a meaning or a BBA note: its auction index
//   { type: 'claimtricks', value: '4' }         the claim panel: tricks chosen
//   { type: 'send', id, text }                  a button beside a line of text (Enter sends too): a typed answer, the teacher's question
//   { type: 'plan', value: 'S+' | 'goal:9' | 'tech:Finesse:H' }   the declarer's-plan form (poll.js planReduce)
//   a poll's bidding box and card picker send 'call' and 'card'; pollReduce turns all of these into an answer

export function eventFrom(target, root) {
  const ev = baseEvent(target, root)
  if (!ev) return null
  // events inside a console table carry the table's name
  for (let n = target; n && n !== root && n.nodeType === 1; n = n.parentElement) {
    if (n.dataset && n.dataset.table) { ev.table = n.dataset.table; break }
  }
  return ev
}

function baseEvent(target, root) {
  for (let n = target; n && n !== root && n.nodeType === 1; n = n.parentElement) {
    const d = n.dataset
    if (!d || !d.act) continue
    switch (d.act) {
      case 'card': return { type: 'card', card: d.card, seat: d.seat }
      case 'call': return { type: 'call', call: d.call }
      case 'level': return { type: 'level', level: Number(d.level) }
      case 'trick': return { type: 'trick', n: Number(d.n) }
      case 'board': return { type: 'board', n: Number(d.n) }
      case 'action': return { type: 'action', id: d.id }
      case 'mode': return { type: 'mode', mode: d.mode }
      case 'watch': return { type: 'watch' }
      case 'seat': return { type: 'seat', seat: d.seat }
      case 'send': {
        // a button beside a line of text: the event carries what was typed
        const box = n.closest('.answerbox')
        const input = box ? box.querySelector('input') : null
        return { type: 'send', id: d.id, text: input ? input.value : '' }
      }
      default: return d.value != null ? { type: d.act, value: d.value } : { type: d.act }
    }
  }
  return null
}

/** A stable id for a chrome button: its `id`, or its text as a slug. */
export const actionId = (p) => p.id || String(p.text).toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '')

/** UI-only events the table handles itself; returns the new ui state, or null if not one. */
export function uiReduce(ui, ev) {
  if (ev.type === 'level') return { ...ui, level: ev.level }
  if (ev.type === 'contract') return { ...ui, auctionOpen: !ui.auctionOpen }
  // console: open a bidding box on one table to bid for it; switch tile density
  if (ev.type === 'tilebid') return { ...ui, tileBid: ui.tileBid === ev.table ? null : ev.table }
  if (ev.type === 'density') return { ...ui, density: ev.value }
  if (ev.type === 'tilemenu') return { ...ui, tileMenu: ui.tileMenu === ev.table ? null : ev.table }
  if (ev.type === 'tab') return { ...ui, panelTab: ev.value }
  if (ev.type === 'jump') return { ...ui, jumpTo: ev.table }
  // a played card: highlight that trick's four cards round the table (click again to clear)
  if (ev.type === 'trick') {
    const same = ui.focus && ui.focus.table === ev.table && ui.focus.n === ev.n
    return { ...ui, focus: same ? null : { table: ev.table ?? null, n: ev.n } }
  }
  return null
}

/** After an event goes out to the host: close any open table menu. */
export const uiAfter = (ui) => (ui.tileMenu ? { ...ui, tileMenu: null } : ui)
