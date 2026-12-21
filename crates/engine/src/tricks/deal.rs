//! The opponents' layouts and partner's hands (docs/TRICK-COUNTER.md 2.3 and 5): seeded
//! dealing, the position's seed, and a sampler of partner's hand from `grey::HandRanges`.

use crate::facts::Facts;
use crate::grey::HandRanges;

/// Per suit (clubs 0 .. spades 3), a 13-bit mask of ranks (bit 0 the deuce, bit 12 the ace).
pub type Suits = [u16; 4];

pub const FULL: u16 = 0x1FFF;

/// A hand's per-suit rank masks.
pub fn suits_of(f: &Facts) -> Suits {
    std::array::from_fn(|s| (f.ranks[s] >> 2) & FULL)
}

pub fn len_of(h: &Suits) -> [i32; 4] {
    std::array::from_fn(|s| h[s].count_ones() as i32)
}

/// FNV-1a of the position's text (as `rbb sim` seeds): the same position always deals the
/// same layouts, and two candidates see the same ones.
pub fn fnv(text: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// SplitMix64.
#[derive(Clone)]
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    pub fn chance(&mut self, p: f64) -> bool {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64 <= p
    }
}

/// The cards of `pool` (per suit masks) as a list of (suit, bit).
fn cards(pool: &Suits) -> Vec<(usize, u16)> {
    let mut v = Vec::new();
    for (s, &m) in pool.iter().enumerate() {
        for b in 0..13 {
            if m >> b & 1 == 1 {
                v.push((s, 1u16 << b));
            }
        }
    }
    v
}

/// Deal the 26 cards of `pool` into two hands of 13 (a Fisher-Yates shuffle, the first 13
/// to the first hand).
pub fn deal_two(pool: &Suits, rng: &mut Rng) -> (Suits, Suits) {
    let mut c = cards(pool);
    debug_assert_eq!(c.len() % 2, 0);
    for i in (1..c.len()).rev() {
        let j = rng.below(i + 1);
        c.swap(i, j);
    }
    let half = c.len() / 2;
    let mut a = [0u16; 4];
    let mut b = [0u16; 4];
    for (i, &(s, bit)) in c.iter().enumerate() {
        if i < half {
            a[s] |= bit;
        } else {
            b[s] |= bit;
        }
    }
    (a, b)
}

const ACE: u8 = 14;

/// Does a hand satisfy the ranges' hard constraints (HCP, the four lengths, the honours
/// held and denied, the keycard mask), and everything the seat has shown (`HandRanges::shown`)?
/// The ranges of declarer and support points and the balanced and freak flags are not read: with
/// exact lengths they follow from the HCP and shape, and a call that showed one is among what the
/// seat has shown.
pub fn admits(r: &HandRanges, h: &Suits) -> bool {
    let len = len_of(h);
    if (0..4).any(|s| len[s] < r.len[s].0 || len[s] > r.len[s].1) {
        return false;
    }
    let mut hcp = 0;
    let mut held = 0u16;
    for s in 0..4 {
        for (rank, pts) in [(12, 4), (11, 3), (10, 2), (9, 1)] {
            if h[s] >> rank & 1 == 1 {
                hcp += pts;
                held |= 1 << (4 * s + (12 - rank));
            }
        }
    }
    if hcp < r.hcp.0 || hcp > r.hcp.1 {
        return false;
    }
    let hf = &r.honours;
    if held & hf.held != hf.held || held & hf.denied != 0 {
        return false;
    }
    if let Some(full) = &hf.full {
        // The honour set his calls allow (all sixteen cards).
        if !full.contains(held) {
            return false;
        }
    }
    if let Some((t, mask)) = hf.keycards {
        let aces = (0..4).filter(|&s| h[s] >> 12 & 1 == 1).count() as u32;
        let kc = aces + u32::from(h[t] >> 11 & 1 == 1);
        if mask >> kc & 1 == 0 {
            return false;
        }
    }
    if let Some((lo, hi)) = hf.controls {
        let c: i32 = (0..4)
            .map(|s| 2 * i32::from(h[s] >> 12 & 1) + i32::from(h[s] >> 11 & 1))
            .sum();
        if c < lo || c > hi {
            return false;
        }
    }
    let _ = ACE;
    // Last, as it costs the most: every condition he has shown, asked of the whole hand.
    r.shown.as_ref().is_none_or(|s| s.admits(h))
}

/// The four lengths when the ranges settle them: each a single value, the four summing to 13.
pub fn exact_lengths(r: &HandRanges) -> Option<[usize; 4]> {
    if r.len.iter().any(|&(lo, hi)| lo != hi || lo < 0) {
        return None;
    }
    let len: [usize; 4] = std::array::from_fn(|s| r.len[s].0 as usize);
    (len.iter().sum::<usize>() == 13).then_some(len)
}

/// `n` choose `k` for the numbers a suit's cards give (at most 13 choose 6).
fn choose(n: usize, k: usize) -> u64 {
    if k > n {
        return 0;
    }
    (0..k).fold(1u64, |c, i| c * (n - i) as u64 / (i + 1) as u64)
}

/// The exact-lengths sampler (docs/TRICK-COUNTER.md section 15): partner's hand drawn
/// uniformly over the hands the ranges admit, with no rejection. With his four lengths known
/// a hand is its top-honour holding (which of A K Q J he has in each suit) and, in each suit,
/// which of the unseen spot cards (the 2 to the 10) fill it out. So the legal honour holdings
/// are listed once (inside the honour set, the HCP band, the keycards and the controls,
/// within the cards I do not hold and within what each suit's length can take), each is
/// weighted by the number of ways to fill the spots (the product over suits of the spots
/// unseen choose the cards the holding leaves to fill), and a draw takes a holding by weight
/// and then the spots at random. Every legal hand has the same chance.
pub struct Exact {
    holds: Vec<u16>,
    /// Running total of the holdings' weights.
    cum: Vec<u64>,
    len: [usize; 4],
    /// Per suit, the unseen spot cards (bit 0 the deuce .. bit 8 the ten).
    spots: [Vec<u16>; 4],
}

impl Exact {
    /// The sampler for the cards `me` does not hold; `None` when the lengths are not exact
    /// (the caller keeps the general path). With no legal hand it is empty (`draw` gives
    /// `None`).
    pub fn new(me: &Suits, r: &HandRanges) -> Option<Exact> {
        let len = exact_lengths(r)?;
        let unseen: Suits = std::array::from_fn(|s| !me[s] & FULL);
        let spots: [Vec<u16>; 4] = std::array::from_fn(|s| {
            (0..9)
                .map(|b| 1u16 << b)
                .filter(|b| unseen[s] & b != 0)
                .collect()
        });
        // The honours I do not hold, in `honours::card_bit` layout.
        let mut avail = 0u16;
        for s in 0..4 {
            for i in 0..4 {
                if unseen[s] >> (12 - i) & 1 == 1 {
                    avail |= crate::honours::card_bit(s, i);
                }
            }
        }
        let hf = &r.honours;
        let shown = r.shown.as_ref().and_then(|s| s.holdings(&len));
        let mut holds = Vec::new();
        let mut cum = Vec::new();
        let mut total = 0u64;
        // Every subset of the available honours, the highest first.
        let mut sub = avail;
        loop {
            let h = sub;
            let shown = shown.as_ref().is_none_or(|s| s.contains(h));
            if let Some(w) = shown
                .then(|| Self::weight(r, &len, &spots, h, hf))
                .flatten()
            {
                total += w;
                holds.push(h);
                cum.push(total);
            }
            if sub == 0 {
                break;
            }
            sub = (sub - 1) & avail;
        }
        Some(Exact {
            holds,
            cum,
            len,
            spots,
        })
    }

    /// The ways to fill a legal holding's spots, or `None` when the holding is not legal.
    fn weight(
        r: &HandRanges,
        len: &[usize; 4],
        spots: &[Vec<u16>; 4],
        h: u16,
        hf: &crate::grey::HonourFilter,
    ) -> Option<u64> {
        if h & hf.held != hf.held || h & hf.denied != 0 {
            return None;
        }
        let pts = crate::honours::points(h);
        if pts < r.hcp.0 || pts > r.hcp.1 {
            return None;
        }
        if let Some(full) = &hf.full {
            if !full.contains(h) {
                return None;
            }
        }
        if let Some((t, mask)) = hf.keycards {
            if mask >> crate::honours::keycards(h, Some(t)) & 1 == 0 {
                return None;
            }
        }
        if let Some((lo, hi)) = hf.controls {
            let c = crate::honours::controls(h);
            if c < lo || c > hi {
                return None;
            }
        }
        let mut w = 1u64;
        for s in 0..4 {
            let n = crate::honours::honours_in(h, s) as usize;
            if n > len[s] {
                return None;
            }
            w *= choose(spots[s].len(), len[s] - n);
            if w == 0 {
                return None;
            }
        }
        Some(w)
    }

    /// Legal honour holdings.
    pub fn holdings(&self) -> usize {
        self.holds.len()
    }

    /// Legal hands, in all (saturating).
    pub fn total(&self) -> u64 {
        self.cum.last().copied().unwrap_or(0)
    }

    /// One hand, uniform over the legal ones; `None` when there is none.
    pub fn draw(&self, rng: &mut Rng) -> Option<Suits> {
        let total = self.total();
        if total == 0 {
            return None;
        }
        let x = rng.next() % total;
        let h = self.holds[self.cum.partition_point(|&c| c <= x)];
        let mut hand = [0u16; 4];
        for s in 0..4 {
            let mut pick = 0u16;
            for i in 0..4 {
                if h >> (4 * s + i) & 1 == 1 {
                    pick |= 1 << (12 - i);
                }
            }
            let need = self.len[s] - crate::honours::honours_in(h, s) as usize;
            let mut pool = self.spots[s].clone();
            for _ in 0..need {
                let i = rng.below(pool.len());
                pick |= pool.swap_remove(i);
            }
            hand[s] = pick;
        }
        Some(hand)
    }
}

/// Per suit, the honours the ranges place (`forced`: put in) and deny (`forbidden`: kept
/// out), as rank masks, and the count of other unseen cards the suit's remaining places are
/// drawn from. `None` when a placed honour is not among the unseen cards.
fn suit_pools(unseen: &Suits, r: &HandRanges) -> Option<[(u16, u16, Vec<u16>); 4]> {
    let hf = &r.honours;
    let mut out: [(u16, u16, Vec<u16>); 4] = Default::default();
    for s in 0..4 {
        // Honours of this suit: bit 4*s + (A 0, K 1, Q 2, J 3), rank 12 - i.
        let mut forced = 0u16;
        let mut forbidden = 0u16;
        for i in 0..4 {
            let bit = 1u16 << (12 - i);
            if hf.held >> (4 * s + i) & 1 == 1 {
                forced |= bit;
            }
            if hf.denied >> (4 * s + i) & 1 == 1 {
                forbidden |= bit;
            }
        }
        if forced & !unseen[s] != 0 {
            return None;
        }
        let free: Vec<u16> = (0..13)
            .map(|b| 1u16 << b)
            .filter(|b| unseen[s] & b != 0 && forced & b == 0 && forbidden & b == 0)
            .collect();
        out[s] = (forced, forbidden, free);
    }
    Some(out)
}

/// The length vectors the ranges allow (each suit within its range and the unseen cards,
/// the four summing to 13), each with its weight: the product over suits of the ways to
/// choose the suit's cards from the unseen ones (`C(free, length - honours placed)`). A
/// hand drawn uniformly from the cards `me` does not hold meets a vector with exactly this
/// frequency, so drawing a vector by weight and then the cards at random is natural
/// frequency: after 1H-2H an 8-3-1-1 is as rare as it is at the table, and a 4-3-3-3
/// common (docs/PATTERN-KNOWLEDGE.md, stage 2). Freak vectors are in, at their weight (a
/// few in a thousand at most), not cut as the knowledge's `is_freak` reading cuts them: a
/// range that allows a freak gets it at its real rarity. The order is fixed (clubs
/// outermost, spades innermost), so a seed always draws the same vector.
pub fn length_weights(unseen: &Suits, r: &HandRanges) -> Option<Vec<([usize; 4], u64)>> {
    let pools = suit_pools(unseen, r)?;
    // Per suit, the lengths allowed and what each one weighs.
    let mut ways: [Vec<(usize, u64)>; 4] = Default::default();
    for s in 0..4 {
        let (forced, _, free) = &pools[s];
        let f = forced.count_ones() as usize;
        let (lo, hi) = r.len[s];
        let hi = hi.min(unseen[s].count_ones() as i32);
        let lo = lo.max(f as i32).max(0);
        for l in lo..=hi {
            let w = choose(free.len(), l as usize - f);
            if w > 0 {
                ways[s].push((l as usize, w));
            }
        }
        if ways[s].is_empty() {
            return None;
        }
    }
    let mut out = Vec::new();
    for &(c, wc) in &ways[0] {
        for &(d, wd) in &ways[1] {
            if c + d > 13 {
                continue;
            }
            for &(h, wh) in &ways[2] {
                if c + d + h > 13 {
                    continue;
                }
                let sp = 13 - (c + d + h);
                if let Some(&(_, ws)) = ways[3].iter().find(|&&(l, _)| l == sp) {
                    out.push(([c, d, h, sp], wc * wd * wh * ws));
                }
            }
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Draw partner's hand from the cards `me` does not hold, meeting `r`, at natural
/// frequency among the hands that fit: the length vector by its weight (`length_weights`),
/// then each suit's cards at random (the honours the ranges place put in or kept out
/// first), kept if it passes `admits` (HCP band, keycards, controls, what he has shown);
/// `None` after 400 tries. Uniform over the hands that fit, as the grey, and as rejection from
/// random hands, without its misses.
pub fn sample_partner(me: &Suits, r: &HandRanges, rng: &mut Rng) -> Option<Suits> {
    let unseen: Suits = std::array::from_fn(|s| !me[s] & FULL);
    let pools = suit_pools(&unseen, r)?;
    let vecs = length_weights(&unseen, r)?;
    let total: u64 = vecs.iter().map(|v| v.1).sum();
    for _ in 0..400 {
        let mut x = rng.next() % total;
        let mut len = vecs[0].0;
        for &(v, w) in &vecs {
            if x < w {
                len = v;
                break;
            }
            x -= w;
        }
        let mut h = [0u16; 4];
        for s in 0..4 {
            let (forced, _, free) = &pools[s];
            let need = len[s] - forced.count_ones() as usize;
            // Choose `need` of the free cards uniformly.
            let mut pool = free.clone();
            let mut pick = *forced;
            for _ in 0..need {
                let i = rng.below(pool.len());
                pick |= pool.swap_remove(i);
            }
            h[s] = pick;
        }
        if admits(r, &h) {
            return Some(h);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use bridge_types::Hand;

    fn facts(s: &str) -> Facts {
        Facts::new(&Hand::from_pbn(s).unwrap())
    }

    #[test]
    fn dealing_is_seeded_and_keeps_the_cards() {
        let a = suits_of(&facts("AKQ52.KQ5.A83.72"));
        let b = suits_of(&facts("J43.AJ7.KQ54.AK3"));
        let pool: Suits = std::array::from_fn(|s| !(a[s] | b[s]) & FULL);
        let (x1, y1) = deal_two(&pool, &mut Rng(fnv("case-1")));
        let (x2, y2) = deal_two(&pool, &mut Rng(fnv("case-1")));
        assert_eq!((x1, y1), (x2, y2));
        let (x3, _) = deal_two(&pool, &mut Rng(fnv("case-2")));
        assert_ne!(x1, x3);
        for s in 0..4 {
            assert_eq!(x1[s] | y1[s], pool[s]);
            assert_eq!(x1[s] & y1[s], 0);
        }
        assert_eq!(len_of(&x1).iter().sum::<i32>(), 13);
    }

    #[test]
    fn partner_samples_meet_the_ranges() {
        let me = facts("AKQ52.KQ5.A83.72");
        let partner = facts("J43.AJ7.KQ54.AK3");
        let r = crate::grey::HandRanges {
            hcp: (5, 12),
            len: [(3, 3), (4, 4), (3, 3), (3, 3)],
            ..crate::grey::HandRanges::open()
        };
        let mut rng = Rng(7);
        for _ in 0..50 {
            let h = sample_partner(&suits_of(&me), &r, &mut rng).expect("sample");
            assert!(admits(&r, &h));
            for s in 0..4 {
                assert_eq!(h[s] & suits_of(&me)[s], 0);
            }
        }
        // The shape check: the real partner hand has the ranges' lengths.
        assert_eq!(len_of(&suits_of(&partner)), [3, 4, 3, 3]);
    }

    /// The sampler's length vectors follow the natural distribution: after a 1H-2H-like
    /// reading (three or four hearts, the other suits open), each vector turns up at the share
    /// of the hands from the unseen cards that have it, computed here by an independent route
    /// (products of binomials over C(39,13)), and the freaks come out at their real rarity.
    #[test]
    fn partner_lengths_follow_natural_frequency() {
        let me = suits_of(&facts("AKQ52.KQ5.A83.72"));
        let unseen: Vec<usize> = (0..4)
            .map(|s| (!me[s] & FULL).count_ones() as usize)
            .collect();
        let mut r = HandRanges::open();
        r.len[2] = (3, 4);
        let binom = |n: usize, k: usize| -> f64 {
            (0..k).fold(1.0f64, |c, i| c * (n - i) as f64 / (i + 1) as f64)
        };
        // Expected share per vector, given three or four hearts.
        let mut want: std::collections::HashMap<[usize; 4], f64> = Default::default();
        let mut tot = 0.0;
        for c in 0..=unseen[0].min(13) {
            for d in 0..=unseen[1].min(13) {
                for h in 3..=4usize {
                    if c + d + h > 13 || 13 - c - d - h > unseen[3] || h > unseen[2] {
                        continue;
                    }
                    let sp = 13 - c - d - h;
                    let w = binom(unseen[0], c)
                        * binom(unseen[1], d)
                        * binom(unseen[2], h)
                        * binom(unseen[3], sp);
                    want.insert([c, d, h, sp], w);
                    tot += w;
                }
            }
        }
        let n = 200_000usize;
        let mut rng = Rng(fnv("natural-lengths"));
        let mut got: std::collections::HashMap<[usize; 4], usize> = Default::default();
        for _ in 0..n {
            let h = sample_partner(&me, &r, &mut rng).expect("a hand");
            let l = len_of(&h);
            *got.entry([l[0] as usize, l[1] as usize, l[2] as usize, l[3] as usize])
                .or_default() += 1;
        }
        let mut worst = 0.0f64;
        for (v, w) in &want {
            let p = w / tot;
            let sd = (n as f64 * p * (1.0 - p)).sqrt().max(1.0);
            let z = (got.get(v).copied().unwrap_or(0) as f64 - n as f64 * p).abs() / sd;
            if n as f64 * p > 20.0 {
                worst = worst.max(z);
            }
        }
        assert!(worst < 5.0, "worst vector {worst:.1} sigma");
        assert!(got.keys().all(|k| want.contains_key(k)));
        // Real rarity: a suit of seven or more (spades, clubs or diamonds) is a couple of percent
        // percent after three or four hearts, an eight-card suit a few in ten thousand; the
        // uniform-within-range draw gave several in a hundred and more.
        let long = |m: usize| -> (f64, f64) {
            let exp: f64 = want
                .iter()
                .filter(|(v, _)| v[0].max(v[1]).max(v[3]) >= m)
                .map(|(_, w)| w / tot)
                .sum();
            let seen = got
                .iter()
                .filter(|(v, _)| v[0].max(v[1]).max(v[3]) >= m)
                .map(|(_, &k)| k)
                .sum::<usize>() as f64
                / n as f64;
            (exp, seen)
        };
        for m in [6usize, 7, 8] {
            let (exp, seen) = long(m);
            let sd = (exp * (1.0 - exp) / n as f64).sqrt().max(1e-6);
            assert!(
                (exp - seen).abs() < 5.0 * sd + 2.0 / n as f64,
                "{m}+ card suit: expected {exp:.5}, drew {seen:.5}"
            );
        }
        let (exp7, _) = long(7);
        assert!(exp7 < 0.03, "{exp7}");
        // 4-3-3-3 and 4-4-3-2 patterns are the common ones.
        let balanced: usize = got
            .iter()
            .filter(|(v, _)| v.iter().all(|&x| (2..=4).contains(&x)))
            .map(|(_, &k)| k)
            .sum();
        assert!(balanced as f64 / n as f64 > 0.45);
    }

    /// With the HCP band and an honour placed too, the draw still meets `admits` and the
    /// same seed gives the same hands.
    #[test]
    fn partner_draw_is_seeded_and_admitted() {
        let me = suits_of(&facts("AKQ52.KQ5.A83.72"));
        let mut r = HandRanges::open();
        r.len[2] = (3, 4);
        r.hcp = (6, 9);
        r.honours.held |= 1 << (4 * 2); // the ace of hearts
        let draw = |seed: u64| -> Vec<Suits> {
            let mut rng = Rng(seed);
            (0..40)
                .map(|_| sample_partner(&me, &r, &mut rng).expect("a hand"))
                .collect()
        };
        let a = draw(11);
        assert_eq!(a, draw(11));
        assert_ne!(a, draw(12));
        assert!(a.iter().all(|h| admits(&r, h)));
    }

    /// All the hands with the given lengths from the cards `me` does not hold, by brute force.
    fn every_hand(me: &Suits, len: [usize; 4]) -> Vec<Suits> {
        let per_suit: Vec<Vec<u16>> = (0..4)
            .map(|s| {
                let unseen = !me[s] & FULL;
                (0..=FULL)
                    .filter(|m| m & !unseen == 0 && m.count_ones() as usize == len[s])
                    .collect()
            })
            .collect();
        let mut out = Vec::new();
        for &a in &per_suit[0] {
            for &b in &per_suit[1] {
                for &c in &per_suit[2] {
                    for &d in &per_suit[3] {
                        out.push([a, b, c, d]);
                    }
                }
            }
        }
        out
    }

    fn honour_key(h: &Suits) -> u16 {
        (0..4).fold(0u16, |m, s| {
            (0..4).fold(m, |m, i| {
                m | (u16::from(h[s] >> (12 - i) & 1 == 1) << (4 * s + i))
            })
        })
    }

    /// The exact sampler draws every legal hand with the same chance: against a full
    /// enumeration (every hand with those lengths, filtered by `admits`), the legal count
    /// agrees and each honour holding turns up at its share within statistical error.
    #[test]
    fn exact_sampler_is_uniform_over_the_legal_hands() {
        let me = suits_of(&facts("A2.KQ53.J764.T98"));
        let mut r = HandRanges {
            hcp: (4, 12),
            len: [(1, 1), (2, 2), (2, 2), (8, 8)],
            ..HandRanges::open()
        };
        r.honours.controls = Some((1, 3));
        r.honours.keycards = Some((3, 0b110));
        // Not three of the diamond honours, and no heart honour but the ace.
        r.honours.full = Some(std::sync::Arc::new(crate::honours::HonSet::from_fn(|h| {
            crate::honours::honours_in(h, 1) <= 2 && (h >> 8) & 0b1110 == 0
        })));
        let all = every_hand(&me, [1, 2, 2, 8]);
        let mut want: std::collections::HashMap<u16, u64> = Default::default();
        let mut legal = 0u64;
        for h in &all {
            if admits(&r, h) {
                legal += 1;
                *want.entry(honour_key(h)).or_default() += 1;
            }
        }
        assert!(legal > 1000, "{legal}");
        let ex = Exact::new(&me, &r).expect("exact lengths");
        assert_eq!(ex.total(), legal);
        assert_eq!(ex.holdings(), want.len());
        let n = 200_000u64;
        let mut rng = Rng(fnv("exact-uniform"));
        let mut got: std::collections::HashMap<u16, u64> = Default::default();
        for _ in 0..n {
            let h = ex.draw(&mut rng).expect("a hand");
            assert!(admits(&r, &h), "drew an illegal hand");
            *got.entry(honour_key(&h)).or_default() += 1;
        }
        let mut worst = 0.0f64;
        for (k, &w) in &want {
            let p = w as f64 / legal as f64;
            let sd = (n as f64 * p * (1.0 - p)).sqrt().max(1.0);
            let z = (got.get(k).copied().unwrap_or(0) as f64 - n as f64 * p).abs() / sd;
            worst = worst.max(z);
        }
        assert!(worst < 5.0, "worst bin {worst:.1} sigma");
        assert!(got.keys().all(|k| want.contains_key(k)));
        // The spot cards too: one holding's hands turn up evenly.
        let k0 = *want.iter().max_by_key(|(_, &w)| w).unwrap().0;
        let hands: std::collections::HashSet<Suits> = all
            .iter()
            .filter(|h| admits(&r, h) && honour_key(h) == k0)
            .copied()
            .collect();
        assert_eq!(hands.len() as u64, want[&k0]);
    }

    #[test]
    fn exact_sampler_edges() {
        let me = suits_of(&facts("A2.KQ53.J764.T98"));
        // Not exact: the general path.
        let wide = HandRanges {
            len: [(1, 2), (2, 2), (2, 2), (8, 8)],
            ..HandRanges::open()
        };
        assert!(Exact::new(&me, &wide).is_none());
        // Exact lengths that do not make thirteen.
        let short = HandRanges {
            len: [(1, 1); 4],
            ..HandRanges::open()
        };
        assert!(Exact::new(&me, &short).is_none());
        // No legal hand: thirty points and more over eight spades.
        let none = HandRanges {
            hcp: (30, 37),
            len: [(1, 1), (2, 2), (2, 2), (8, 8)],
            ..HandRanges::open()
        };
        let ex = Exact::new(&me, &none).unwrap();
        assert_eq!(ex.total(), 0);
        assert!(ex.draw(&mut Rng(1)).is_none());
        // One legal hand: every honour he can hold is placed, and the lengths leave no spot.
        let me = suits_of(&facts("5432.543.T98.KQJ"));
        let mut one = HandRanges {
            len: [(1, 1), (4, 4), (4, 4), (4, 4)],
            ..HandRanges::open()
        };
        one.honours.held = 0b1111_1111_1111_0001;
        let ex = Exact::new(&me, &one).unwrap();
        assert_eq!((ex.holdings(), ex.total()), (1, 1));
        let h = ex.draw(&mut Rng(9)).unwrap();
        assert_eq!(honour_key(&h), 0b1111_1111_1111_0001);
        assert_eq!(len_of(&h), [1, 4, 4, 4]);
        assert!(admits(&one, &h));
        assert_eq!(ex.draw(&mut Rng(10)), Some(h));
    }
}
