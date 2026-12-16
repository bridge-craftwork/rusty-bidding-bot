//! The engine switch (`tuning.slam.odds = counter`, docs/TRICK-COUNTER.md section 13): Layer 1's
//! chances of 11+, 12+ and 13 tricks from the trick counter instead of the table.
//!
//! The same input as the table (`slam::PartnerRanges`: partner's ranges as the knowledge holds
//! them) and the same output (`slam::Odds`), so `we.slam`, `we.grand` and `we.worth_*` change
//! their source and nothing else. Partner's hand is sampled uniformly from the ranges
//! (`deal::sample_partner`, ruling 7), the defenders are dealt from the other cards, and the
//! plan counts declarer's tricks double dummy (ruling 1) with the fixed declarer of the
//! benchmark (the longer trump hand, then more HCP, then me). The trump suit is the strain.
//!
//! One call asks for the same odds many times (every rule that reads `we.slam(x)`), so the
//! answer is memoised by its whole input and the dealing is seeded by it: the same position
//! always gives the same number. The oracle's suit memo is kept per thread across calls.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::facts::Facts;
use crate::grey::HandRanges;
use crate::slam::{Missing, Odds, PartnerRanges};

use super::deal::{self, Rng, Suits};
use super::{frame, plan_on, DeclarerPlan, Mode, SuitOracle};

/// Layouts a decision is counted on (the benchmark used 200; at L4 that is about 24 ms a
/// strain in double dummy). `RBB_COUNTER_SAMPLES` overrides it for experiments.
pub const SAMPLES: usize = 200;

/// The odds at partner's top are counted on this share of the samples.
const TOP_SHARE: usize = 2;

/// Random hands tried for one partner sample before the suit-by-suit sampler is used.
const TRIES: usize = 3000;

/// The suit solver's memo (per thread) is dropped at this many entries: the engine runs for
/// hours in a server, the benchmark's 3 million is for one batch.
const MEMO_CAP: usize = 1_000_000;

/// Entries kept in the answer cache before it is dropped.
const CACHE_CAP: usize = 4096;

fn samples() -> usize {
    use std::sync::OnceLock;
    static N: OnceLock<usize> = OnceLock::new();
    *N.get_or_init(|| {
        std::env::var("RBB_COUNTER_SAMPLES")
            .ok()
            .and_then(|v| v.parse().ok())
            .filter(|&n| n >= 10)
            .unwrap_or(SAMPLES)
    })
}

thread_local! {
    static ORACLE: RefCell<SuitOracle> = RefCell::new(SuitOracle {
        memo_cap: MEMO_CAP,
        ..SuitOracle::default()
    });
    static PLAN: DeclarerPlan = DeclarerPlan::default();
    static CACHE: RefCell<HashMap<String, Option<Odds>>> = RefCell::new(HashMap::new());
}

/// Partner's ranges for trump `t` as the suit-indexed ranges the sampler reads.
pub fn hand_ranges(t: usize, p: &PartnerRanges) -> HandRanges {
    let mut h = HandRanges::open();
    h.hcp = p.hcp;
    h.len[t] = p.len;
    for (r, s) in p.side.iter().zip((0..4).filter(|&s| s != t)) {
        h.len[s] = *r;
    }
    let qbit = 1u16 << (4 * t + 2);
    match p.q {
        Some(true) => h.honours.held |= qbit,
        Some(false) => h.honours.denied |= qbit,
        None => {}
    }
    if p.keycards & 0b11_1111 != 0b11_1111 {
        h.honours.keycards = Some((t, p.keycards));
    }
    h
}

/// Draw partner's hand with the frequency a hand has among those the ranges admit: random
/// thirteen-card hands from the cards I do not hold, kept when `deal::admits` takes them.
/// `deal::sample_partner` draws each suit's length uniformly within its range, which is right
/// for the benchmark's exact lengths but over-weights voids and long suits when the ranges are
/// wide (the engine's are): that inflated slam chances. Falls back on it for ranges so tight
/// that rejection finds nothing.
fn draw_partner(me: &Suits, r: &HandRanges, rng: &mut Rng) -> Option<Suits> {
    let mut cards: Vec<(usize, u16)> = Vec::with_capacity(39);
    for s in 0..4 {
        for b in 0..13 {
            if me[s] >> b & 1 == 0 {
                cards.push((s, 1u16 << b));
            }
        }
    }
    for _ in 0..TRIES {
        // A partial shuffle: the first 13 cards are the hand.
        for i in 0..13 {
            let j = i + rng.below(cards.len() - i);
            cards.swap(i, j);
        }
        let mut h = [0u16; 4];
        for &(s, bit) in &cards[..13] {
            h[s] |= bit;
        }
        if deal::admits(r, &h) {
            return Some(h);
        }
    }
    deal::sample_partner(me, r, rng)
}

fn hcp_of(h: &Suits) -> i32 {
    (0..4)
        .map(|s| {
            [(12, 4), (11, 3), (10, 2), (9, 1)]
                .iter()
                .map(|&(r, pts)| pts * i32::from(h[s] >> r & 1))
                .sum::<i32>()
        })
        .sum()
}

fn keycards_of(h: &Suits, t: usize) -> i32 {
    (0..4).map(|s| i32::from(h[s] >> 12 & 1)).sum::<i32>() + i32::from(h[t] >> 11 & 1)
}

/// The odds from counting `n` layouts, or `None` when partner's ranges let fewer than 10 hands
/// through the sampler.
fn count(mine: &Facts, t: usize, r: &HandRanges, n: usize, key: &str) -> Option<Odds> {
    let me = deal::suits_of(mine);
    let my_len = deal::len_of(&me)[t];
    let my_hcp = mine.hcp;
    let my_kc = keycards_of(&me, t);
    let mut rng = Rng(deal::fnv(key));
    // Tricks by keycards missing from the pair: none, one, two or more.
    let mut by = [[0u32; 14]; 3];
    let mut done = 0usize;
    ORACLE.with(|o| {
        PLAN.with(|plan| {
            let mut o = o.borrow_mut();
            for _ in 0..n {
                let Some(p) = draw_partner(&me, r, &mut rng) else {
                    continue;
                };
                let pool: Suits = std::array::from_fn(|i| !(me[i] | p[i]) & deal::FULL);
                let (east, west) = deal::deal_two(&pool, &mut rng);
                // The fixed declarer: more trumps, then more HCP, then me.
                let p_len = deal::len_of(&p)[t];
                let i_declare = (p_len, hcp_of(&p)) <= (my_len, my_hcp);
                let d = if i_declare {
                    frame(t, &me, &p, &east, &west)
                } else {
                    frame(t, &p, &me, &west, &east)
                };
                let tricks = plan_on(plan, &mut o, &d, Mode::Dd).tricks as usize;
                let missing = (5 - my_kc - keycards_of(&p, t)).clamp(0, 2) as usize;
                by[missing][tricks.min(13)] += 1;
                done += 1;
            }
        })
    });
    if done < 10 {
        return None;
    }
    let ge = |c: &[u32; 14], k: usize| f64::from(c[k..].iter().sum::<u32>());
    let all: [u32; 14] = std::array::from_fn(|k| by.iter().map(|b| b[k]).sum());
    let total = done as f64;
    let mut by_missing = [Missing::default(); 3];
    for (m, c) in by_missing.iter_mut().zip(&by) {
        let w: f64 = c.iter().map(|&x| f64::from(x)).sum();
        if w > 0.0 {
            *m = Missing {
                w: w / total,
                p11: ge(c, 11) / w,
                p12: ge(c, 12) / w,
                p13: ge(c, 13) / w,
            };
        }
    }
    Some(Odds {
        p11: ge(&all, 11) / total,
        p12: ge(&all, 12) / total,
        p13: ge(&all, 13) / total,
        n: done as u64,
        by_missing,
    })
}

/// The counter's odds for trump `t`, over what partner may hold, with the odds at his top
/// beside (as `slam::odds_from`). Either is `None` when the sampler finds no hands (the caller
/// falls back on the table for it).
pub fn counter_odds(
    mine: &Facts,
    t: usize,
    p: &PartnerRanges,
    top_hcp: i32,
) -> (Option<Odds>, Option<Odds>) {
    let n = samples();
    let hand = format!("{:?}", deal::suits_of(mine));
    let key = format!("{hand}|{t}|{p:?}|{n}");
    let main = cached(&key, || count(mine, t, &hand_ranges(t, p), n, &key));
    let top = if p.hcp.1 > p.hcp.0 {
        let mut hr = hand_ranges(t, p);
        hr.hcp = (top_hcp, top_hcp);
        let tkey = format!("{key}|top{top_hcp}");
        cached(&tkey, || {
            count(mine, t, &hr, (n / TOP_SHARE).max(10), &tkey)
        })
    } else {
        main
    };
    (main, top)
}

fn cached(key: &str, f: impl FnOnce() -> Option<Odds>) -> Option<Odds> {
    if let Some(v) = CACHE.with(|c| c.borrow().get(key).copied()) {
        return v;
    }
    let v = f();
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= CACHE_CAP {
            c.clear();
        }
        c.insert(key.to_string(), v);
    });
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use bridge_types::Hand;

    fn f(s: &str) -> Facts {
        Facts::new(&Hand::from_pbn(s).unwrap())
    }

    fn ranges(len: (i32, i32), hcp: (i32, i32)) -> PartnerRanges {
        PartnerRanges {
            len,
            side: [(0, 13); 3],
            hcp,
            dp: (0, 40),
            tp: (0, 40),
            q: None,
            keycards: 0b11_1111,
            read_lengths: false,
        }
    }

    #[test]
    fn counter_odds_are_seeded_and_ordered() {
        let me = f("AKQ52.KQ5.A83.72");
        let p = ranges((3, 4), (10, 14));
        let (a, ta) = counter_odds(&me, 3, &p, 14);
        let (b, _) = counter_odds(&me, 3, &p, 14);
        let a = a.expect("odds");
        let b = b.expect("odds");
        assert_eq!(a.p12, b.p12);
        assert!(a.p11 >= a.p12 && a.p12 >= a.p13);
        let w: f64 = a.by_missing.iter().map(|m| m.w).sum();
        assert!((w - 1.0).abs() < 1e-9);
        // The top of his range is no worse than the range.
        assert!(ta.expect("top").p12 >= a.p12 - 0.05);
    }

    #[test]
    fn a_strong_pair_makes_the_slam_and_a_weak_one_does_not() {
        let me = f("AKQ52.KQ5.AK3.72");
        let strong = counter_odds(&me, 3, &ranges((4, 4), (15, 17)), 17)
            .0
            .unwrap();
        let weak_me = f("AQ952.K5.A83.J72");
        let weak = counter_odds(&weak_me, 3, &ranges((3, 3), (4, 6)), 6)
            .0
            .unwrap();
        assert!(strong.p12 > 0.5, "{strong:?}");
        assert!(weak.p12 < 0.2, "{weak:?}");
    }

    /// Timing of one decision's odds (a main count and the count at his top), by how much his
    /// ranges leave open. Run with
    /// `cargo test --release -p rbb-engine --lib odds_timing -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn odds_timing() {
        let me = f("AKQ52.KQ5.A83.72");
        let cases = [
            ("narrow: 4 spades, 12-14, side lengths 3-3-3", {
                let mut r = ranges((4, 4), (12, 14));
                r.side = [(3, 3), (3, 3), (3, 3)];
                r
            }),
            ("typical: 3-5 spades, 10-14", ranges((3, 5), (10, 14))),
            ("open: 2-8 spades, 6-17", ranges((2, 8), (6, 17))),
        ];
        for (name, r) in cases {
            for round in 0..3 {
                // A different hand each time, so the memo of answers does not hit.
                let hand = ["AKQ52.KQ5.A83.72", "AKQ52.KQ5.A83.J2", "AKQ52.KQ5.A83.T2"][round];
                let t = std::time::Instant::now();
                let (m, top) = counter_odds(&f(hand), 3, &r, r.hcp.1);
                println!(
                    "{name}: round {round}: {:6.1} ms (n {} / top {})",
                    t.elapsed().as_secs_f64() * 1e3,
                    m.map_or(0, |o| o.n),
                    top.map_or(0, |o| o.n)
                );
            }
        }
        let _ = me;
    }
}
