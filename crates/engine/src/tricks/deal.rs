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
/// held and denied, the keycard mask)? Declarer points, support points and the balanced
/// and freak flags are not read: with exact lengths they follow from the HCP and shape, and
/// with wide lengths this sampler is looser than the ranges.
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
    true
}

/// Draw partner's hand from the cards `me` does not hold, meeting `r`. Exact or narrow
/// lengths are drawn suit by suit (the honours the ranges place are put in or kept out
/// first), then the hand is kept if it passes `admits` (HCP band, keycards, controls);
/// `None` after 400 tries. Uniform over the hands that fit (version 1, as the grey).
pub fn sample_partner(me: &Suits, r: &HandRanges, rng: &mut Rng) -> Option<Suits> {
    let unseen: Suits = std::array::from_fn(|s| !me[s] & FULL);
    for _ in 0..400 {
        // Lengths: uniform within each suit's range, rejected unless the total is 13.
        let mut len = [0usize; 4];
        let mut ok = false;
        for _ in 0..50 {
            let mut tot = 0;
            for s in 0..4 {
                let (lo, hi) = r.len[s];
                let hi = hi.min(unseen[s].count_ones() as i32);
                if hi < lo {
                    return None;
                }
                len[s] = (lo + rng.below((hi - lo + 1) as usize) as i32) as usize;
                tot += len[s];
            }
            if tot == 13 {
                ok = true;
                break;
            }
        }
        if !ok {
            continue;
        }
        let mut h = [0u16; 4];
        let mut fail = false;
        for s in 0..4 {
            let hf = &r.honours;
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
            let need = len[s] as i32 - forced.count_ones() as i32;
            let free: Vec<u16> = (0..13)
                .map(|b| 1u16 << b)
                .filter(|b| unseen[s] & b != 0 && forced & b == 0 && forbidden & b == 0)
                .collect();
            if need < 0 || need as usize > free.len() {
                fail = true;
                break;
            }
            // Choose `need` of the free cards uniformly.
            let mut pool = free;
            let mut pick = forced;
            for _ in 0..need {
                let i = rng.below(pool.len());
                pick |= pool.swap_remove(i);
            }
            h[s] = pick;
        }
        if fail {
            continue;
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
}
