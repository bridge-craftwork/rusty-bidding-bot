// The play: who played what, tricks won, the trick in progress, and the
// targets each side is playing to.

import { RANKS, withoutCards } from './cards.js'
import { lhoOf, nextSeat, sideOf } from './seats.js'

const beats = (a, b, led, trump) => {
  // does card a beat card b? (b is the current winner)
  const [as, ar] = [a[0], a.slice(1)]
  const [bs, br] = [b[0], b.slice(1)]
  if (as === bs) return RANKS.indexOf(ar) < RANKS.indexOf(br)
  if (trump && trump !== 'NT' && as === trump) return true
  return false
}

/**
 * Replay a sequence of played cards.
 * @param {{declarer:string,strain:string}} contract
 * @param {string[]} played cards in play order, e.g. ['SK','S3','S7','S5', ...]
 * @returns {{ tricks: {ns:number,ew:number}, completed: object[], current: {leader:string, plays:{seat,card}[]}, next: string, bySeat: object }}
 */
export function replay(contract, played = []) {
  const trump = contract.strain
  let leader = lhoOf(contract.declarer)
  const tricks = { ns: 0, ew: 0 }
  const completed = []
  let current = { leader, plays: [] }
  const bySeat = { N: [], E: [], S: [], W: [] }
  for (const card of played) {
    const seat = nextSeat(current.leader, current.plays.length)
    current.plays.push({ seat, card })
    bySeat[seat].push(card)
    if (current.plays.length === 4) {
      const led = current.plays[0].card[0]
      let win = current.plays[0]
      for (const p of current.plays.slice(1)) if (beats(p.card, win.card, led, trump)) win = p
      tricks[sideOf(win.seat)]++
      completed.push({ ...current, winner: win.seat })
      current = { leader: win.seat, plays: [] }
    }
  }
  const next = nextSeat(current.leader, current.plays.length)
  return { tricks, completed, current, next, bySeat }
}

/** Hands with the played cards removed. */
export function remainingHands(deal, bySeat) {
  const out = {}
  for (const s of Object.keys(deal)) out[s] = withoutCards(deal[s], bySeat[s] || [])
  return out
}

/** Tricks each side needs: declarer's side to make, the defence to set. */
export function targets(contract) {
  const make = contract.level + 6
  const declarerSide = sideOf(contract.declarer)
  return {
    declarerSide,
    need: { [declarerSide]: make, [declarerSide === 'ns' ? 'ew' : 'ns']: 14 - make },
  }
}

/**
 * State for the L-shaped trick counter. The viewer's side stands upright and
 * overlaps the other side; each arm shows its own target and turns green when
 * its side reaches it.
 */
export function counterState(contract, tricks, viewerSide = 'ns') {
  const { need } = targets(contract)
  const arm = (side) => ({ side, count: tricks[side], need: need[side], reached: tricks[side] >= need[side] })
  const them = viewerSide === 'ns' ? 'ew' : 'ns'
  return { us: arm(viewerSide), them: arm(them) }
}

/** 'Made', 'Made +1', 'Down 2' — once the contract is decided by tricks played. */
export function resultText(contract, tricks, totalPlayed) {
  const { declarerSide, need } = targets(contract)
  const got = tricks[declarerSide]
  if (totalPlayed < 52) {
    if (got >= need[declarerSide]) return 'Made'
    const other = declarerSide === 'ns' ? 'ew' : 'ns'
    if (tricks[other] >= need[other]) return 'Set'
    return null
  }
  const diff = got - need[declarerSide]
  return diff >= 0 ? (diff === 0 ? 'Made' : `Made +${diff}`) : `Down ${-diff}`
}

/** Cards a hand may play to the current trick: follow suit if you can. */
export function legalCards(hand, current) {
  const all = []
  for (const s of ['S', 'H', 'D', 'C']) for (const r of hand[s]) all.push(s + r)
  if (!current || !current.plays.length || current.plays.length === 4) return all
  const led = current.plays[0].card[0]
  const follow = all.filter((c) => c[0] === led)
  return follow.length ? follow : all
}
