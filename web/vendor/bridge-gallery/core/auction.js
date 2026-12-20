// Auctions: calls in order from the dealer, the final contract, and the
// per-seat stacks shown as bidding-box cards.
//
// A call is 'P' (pass), 'X', 'XX', or level+strain: '1C', '3NT', '4S'.

import { SEATS, nextSeat, sideOf } from './seats.js'

const STRAINS = ['C', 'D', 'H', 'S', 'NT']

export function parseCall(call) {
  const c = String(call).toUpperCase().replace(/^PASS$/, 'P').replace(/^DBL$/, 'X').replace(/^RDBL$/, 'XX')
  if (c === 'P') return { call: 'P', kind: 'pass' }
  if (c === 'X') return { call: 'X', kind: 'double' }
  if (c === 'XX') return { call: 'XX', kind: 'redouble' }
  const m = /^([1-7])(C|D|H|S|NT|N)$/.exec(c)
  if (!m) throw new Error(`bad call: ${call}`)
  const strain = m[2] === 'N' ? 'NT' : m[2]
  return { call: m[1] + strain, kind: 'bid', level: Number(m[1]), strain }
}

/** Calls with the seat that made each, in order. */
export function seatedCalls(auction, dealer) {
  return auction.map((call, i) => ({ ...parseCall(call), seat: nextSeat(dealer, i), index: i }))
}

export function isComplete(auction) {
  if (auction.length < 4) return false
  const last3 = auction.slice(-3).map((c) => parseCall(c).kind)
  return last3.every((k) => k === 'pass') && auction.length >= 4
}

/** The final contract, or null if passed out / not finished. */
export function finalContract(auction, dealer) {
  const calls = seatedCalls(auction, dealer)
  let lastBid = null
  let doubled = 0
  for (const c of calls) {
    if (c.kind === 'bid') { lastBid = c; doubled = 0 }
    else if (c.kind === 'double') doubled = 1
    else if (c.kind === 'redouble') doubled = 2
  }
  if (!lastBid) return null
  const side = sideOf(lastBid.seat)
  const declarer = calls.find((c) => c.kind === 'bid' && c.strain === lastBid.strain && sideOf(c.seat) === side).seat
  return { level: lastBid.level, strain: lastBid.strain, declarer, doubled }
}

/** Calls grouped by seat, oldest first — each seat's bidding-box stack. */
export function stacksBySeat(auction, dealer) {
  const out = Object.fromEntries(SEATS.map((s) => [s, []]))
  const calls = seatedCalls(auction, dealer)
  calls.forEach((c, i) => out[c.seat].push({ ...c, first: i === 0, latest: i === calls.length - 1 }))
  return out
}

/** Calls laid out in rows of four for a grid, starting with `firstColumn`. */
export function auctionRows(auction, dealer, firstColumn = 'W') {
  const cols = [firstColumn, nextSeat(firstColumn), nextSeat(firstColumn, 2), nextSeat(firstColumn, 3)]
  const lead = cols.indexOf(dealer)
  const cells = [...Array(lead).fill(null), ...seatedCalls(auction, dealer)]
  const rows = []
  for (let i = 0; i < cells.length; i += 4) rows.push(cells.slice(i, i + 4))
  return { columns: cols, rows }
}

export const strainRank = (s) => STRAINS.indexOf(s)
