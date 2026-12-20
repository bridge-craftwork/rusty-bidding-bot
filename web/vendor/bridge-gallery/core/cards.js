// Cards, hands and deals. Plain data, no DOM.
//
// A card is a two-character string: suit letter then rank, e.g. 'SK', 'HT'.
// A hand is { S: ['A','K'], H: [...], D: [...], C: [...] } with ranks high to low.

export const SUITS = ['S', 'H', 'D', 'C']
export const RANKS = ['A', 'K', 'Q', 'J', 'T', '9', '8', '7', '6', '5', '4', '3', '2']
export const SYMBOL = { S: '♠', H: '♥', D: '♦', C: '♣', NT: 'NT' }
export const RED = new Set(['H', 'D'])

export const isRed = (suit) => RED.has(suit)
export const rankLabel = (r) => (r === 'T' ? '10' : r)
export const cardOf = (suit, rank) => suit + rank

/** 'AKQ.JT9.876.5432' (S.H.D.C) → hand */
export function parseHand(text) {
  const parts = text.trim().split('.')
  if (parts.length !== 4) throw new Error(`bad hand: ${text}`)
  const hand = {}
  SUITS.forEach((s, i) => {
    hand[s] = parts[i].toUpperCase().replace(/10/g, 'T').split('').filter(Boolean)
      .sort((a, b) => RANKS.indexOf(a) - RANKS.indexOf(b))
  })
  return hand
}

/** PBN deal 'N:hand hand hand hand' (clockwise from the first seat) → { N, E, S, W } */
export function parseDeal(pbn) {
  const m = /^([NESW]):(.+)$/.exec(pbn.trim())
  if (!m) throw new Error(`bad deal: ${pbn}`)
  const order = ['N', 'E', 'S', 'W']
  const start = order.indexOf(m[1])
  const hands = m[2].trim().split(/\s+/)
  if (hands.length !== 4) throw new Error(`deal needs four hands: ${pbn}`)
  const deal = {}
  hands.forEach((h, i) => { deal[order[(start + i) % 4]] = parseHand(h) })
  return deal
}

export const handSize = (hand) => SUITS.reduce((n, s) => n + hand[s].length, 0)

export function withoutCards(hand, cards) {
  const gone = new Set(cards)
  const out = {}
  for (const s of SUITS) out[s] = hand[s].filter((r) => !gone.has(s + r))
  return out
}

/**
 * Suit order for display: suits alternate black and red, trumps first when held.
 * A void can force two suits of one colour together; ties go to ♠ ♥ ♣ ♦.
 * @param {object} hand
 * @param {'S'|'H'|'D'|'C'|'NT'|null} trump
 */
export function suitOrder(hand, trump = null) {
  const present = ['S', 'H', 'C', 'D'].filter((s) => hand[s].length)
  const perms = (a) => (a.length < 2 ? [a] : a.flatMap((x, i) => perms(a.filter((_, j) => j !== i)).map((p) => [x, ...p])))
  let best = present
  let bestScore = Infinity
  for (const p of perms(present)) {
    if (trump && trump !== 'NT' && present.includes(trump) && p[0] !== trump) continue
    let clash = 0
    for (let i = 1; i < p.length; i++) if (isRed(p[i]) === isRed(p[i - 1])) clash++
    const tie = p.reduce((t, s, i) => t + 'SHCD'.indexOf(s) * 4 ** (3 - i), 0)
    const score = clash * 1000 + tie
    if (score < bestScore) { bestScore = score; best = p }
  }
  return best
}

/** High-card points. */
export function hcp(hand) {
  const v = { A: 4, K: 3, Q: 2, J: 1 }
  return SUITS.reduce((n, s) => n + hand[s].reduce((m, r) => m + (v[r] || 0), 0), 0)
}
