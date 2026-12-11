//! Shared pieces of the static judgment terms: `we.compete` today, and
//! `we.game` to come (docs/phase-b/we-compete.md). Each is separate so a
//! term takes the ones it needs:
//!
//! - [`PartnerModel`]: partner's whole range from the auction (his shown
//!   lengths, his likely HCP, our combined strength's bounds from the
//!   opponents' ranges), and the estimates built on it;
//! - [`TrickModel`]: the trick model (version 0: the Law's total split by
//!   power, spread as a normal distribution over whole tricks; version 1
//!   fitted later);
//! - [`score`], [`compare`], [`imps`] and [`break_even`]: scoring by
//!   vulnerability and scoring method, and the break-even table.

use bridge_types::Direction;

use crate::knowledge::Range;
use crate::position::Position;

/// Duplicate score of `level strain` with `dbl` (0, 1 doubled, 2
/// redoubled), taking `tricks`, for the declaring side. `strain`: 0 clubs
/// to 3 spades, 4 notrump.
pub fn score(level: u8, strain: usize, dbl: u8, tricks: i32, vul: bool) -> i32 {
    let level = level as i32;
    let need = level + 6;
    if tricks < need {
        let down = need - tricks;
        return -match dbl {
            0 => down * if vul { 100 } else { 50 },
            _ => {
                let doubled = if vul {
                    200 + (down - 1) * 300
                } else {
                    match down {
                        1 => 100,
                        2 => 300,
                        3 => 500,
                        n => 500 + (n - 3) * 300,
                    }
                };
                doubled * if dbl == 2 { 2 } else { 1 }
            }
        };
    }
    let per = if strain < 2 { 20 } else { 30 };
    let mult = match dbl {
        0 => 1,
        1 => 2,
        _ => 4,
    };
    let base = (per * level + if strain == 4 { 10 } else { 0 }) * mult;
    let mut s = base;
    s += match (base >= 100, vul) {
        (true, true) => 500,
        (true, false) => 300,
        _ => 50,
    };
    s += match (level, vul) {
        (6, false) => 500,
        (6, true) => 750,
        (7, false) => 1000,
        (7, true) => 1500,
        _ => 0,
    };
    s += [0, 50, 100][dbl.min(2) as usize];
    let over = tricks - need;
    s += over
        * match (dbl, vul) {
            (0, _) => per,
            (1, false) => 100,
            (1, true) => 200,
            (_, false) => 200,
            (_, true) => 400,
        };
    s
}

/// IMPs for a difference in points (the WBF scale), signed.
pub fn imps(diff: i32) -> i32 {
    const STEPS: [i32; 24] = [
        20, 50, 90, 130, 170, 220, 270, 320, 370, 430, 500, 600, 750, 900, 1100, 1300, 1500, 1750,
        2000, 2250, 2500, 3000, 3500, 4000,
    ];
    let n = STEPS.iter().take_while(|&&s| diff.abs() >= s).count() as i32;
    if diff < 0 {
        -n
    } else {
        n
    }
}

/// The break-even table: the chance of making `level strain` at which
/// bidding it scores as well as stopping in `stop_level` of the same
/// strain, when the higher contract fails by one and the lower then makes
/// exactly. At IMPs by the IMPs won and lost, at matchpoints one half.
/// (A 4♥ game against 3♥: 45% not vulnerable, 37.5% vulnerable at IMPs.)
pub fn break_even(level: u8, strain: usize, stop_level: u8, vul: bool, imps_scoring: bool) -> f64 {
    if !imps_scoring {
        return 0.5;
    }
    let made = (level + 6) as i32;
    let gain = imps(score(level, strain, 0, made, vul) - score(stop_level, strain, 0, made, vul));
    let loss =
        imps(score(stop_level, strain, 0, made - 1, vul) - score(level, strain, 0, made - 1, vul));
    if gain + loss <= 0 {
        return 0.5;
    }
    loss as f64 / (gain + loss) as f64
}

/// The options' metrics from their scores by our trick count (0..=13),
/// weighted by the trick model: expected points at IMPs; at matchpoints
/// the percent chance of the best score among the `live` options (ties
/// shared).
pub fn compare<const N: usize>(
    imps_scoring: bool,
    w: &[f64; 14],
    s: &[[f64; 14]; N],
    live: [bool; N],
) -> [f64; N] {
    let mut m = [0.0; N];
    if imps_scoring {
        for o in 0..N {
            m[o] = (0..14).map(|k| w[k] * s[o][k]).sum();
        }
        return m;
    }
    for k in 0..14 {
        let best = (0..N)
            .filter(|&o| live[o])
            .map(|o| s[o][k])
            .fold(f64::NEG_INFINITY, f64::max);
        let winners: Vec<usize> = (0..N).filter(|&o| live[o] && s[o][k] == best).collect();
        for &o in &winners {
            m[o] += 100.0 * w[k] / winners.len() as f64;
        }
    }
    m
}

/// The standard normal distribution function (Abramowitz and Stegun
/// 7.1.26, error below 1.5e-7).
pub fn phi(x: f64) -> f64 {
    let z = x.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.3275911 * z);
    let y = 1.0
        - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t
            + 0.254829592)
            * t
            * (-z * z).exp();
    let erf = if x >= 0.0 { y } else { -y };
    0.5 * (1.0 + erf)
}

/// The trick model, version 0: with `total` tricks (the Law: our trumps
/// and theirs) and our side's `power` (combined HCP), we take
/// `total / 2 + (power - 20) / hcp_per_trick` tricks on average, spread as
/// a normal distribution with `spread` over whole tricks. Version 1 fits
/// these on the 100k double-dummy tables (§2.2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrickModel {
    pub hcp_per_trick: f64,
    pub spread: f64,
}

impl TrickModel {
    /// From the tuning's hundredths (`tuning.compete.hcp_per_trick`,
    /// `spread`).
    pub fn from_hundredths(hcp_per_trick: i32, spread: i32) -> TrickModel {
        TrickModel {
            hcp_per_trick: hcp_per_trick.max(1) as f64 / 100.0,
            spread: spread.max(1) as f64 / 100.0,
        }
    }

    /// Our mean trick count.
    pub fn mean(&self, total: f64, power: f64) -> f64 {
        total / 2.0 + (power - 20.0) / self.hcp_per_trick
    }

    /// The chance of each whole number of our tricks, 0 to 13.
    pub fn weights(&self, total: f64, power: f64) -> [f64; 14] {
        trick_weights(self.mean(total, power), self.spread)
    }
}

/// The chance of each whole number of tricks, 0 to 13, around `mu`.
pub fn trick_weights(mu: f64, sigma: f64) -> [f64; 14] {
    let mut w = [0.0; 14];
    for (k, slot) in w.iter_mut().enumerate() {
        let lo = if k == 0 {
            0.0
        } else {
            phi((k as f64 - 0.5 - mu) / sigma)
        };
        let hi = if k == 13 {
            1.0
        } else {
            phi((k as f64 + 0.5 - mu) / sigma)
        };
        *slot = (hi - lo).max(0.0);
    }
    w
}

/// Partner's whole range as the auction has shown it, from the seat to
/// call: his lengths, his likely HCP (middle and ends), and our combined
/// strength's bounds from the opponents' likely ranges (as `power`).
#[derive(Debug, Clone, PartialEq)]
pub struct PartnerModel {
    /// His shown length ranges, by suit (0 clubs .. 3 spades).
    pub len: [Range; 4],
    /// His likely HCP, its middle and its ends.
    pub hcp: f64,
    pub hcp_ends: (f64, f64),
    /// Our combined HCP can be no less than 40 less their likely tops,
    /// and no more than 40 less their likely floors.
    pub ours_lo: f64,
    pub ours_hi: f64,
}

impl PartnerModel {
    pub fn new(pos: &Position, actor: Direction) -> PartnerModel {
        let pk = pos.knowledge(actor.partner());
        let (lk, rk) = (pos.knowledge(actor.next()), pos.knowledge(actor.prev()));
        let (ll, rr) = (lk.likely_hcp(), rk.likely_hcp());
        let ph = pk.likely_hcp();
        PartnerModel {
            len: pk.len,
            hcp: (ph.lo + ph.hi) as f64 / 2.0,
            hcp_ends: (ph.lo as f64, ph.hi as f64),
            ours_lo: 40.0 - ((ll.hi + rr.hi).min(40)) as f64,
            ours_hi: 40.0 - (ll.lo + rr.lo) as f64,
        }
    }

    /// Our combined HCP with my `hcp` and his likely middle, within the
    /// bounds their ranges leave us.
    pub fn combined_hcp(&self, hcp: i32) -> f64 {
        (hcp as f64 + self.hcp).clamp(self.ours_lo.min(self.ours_hi), self.ours_hi)
    }

    /// His likely length in `suit`: his shown floor there plus an even
    /// share of the cards his calls leave unplaced (13 less his floors),
    /// shared over the suits he has not shown four or more in, rounded;
    /// capped by the cards left for him (13 less `mine` and `others`, the
    /// opponents' shown floors there). §7.1: a 1♥ opener's likely spades
    /// are 3.
    pub fn likely_length(&self, suit: usize, mine: i32, others: i32) -> i32 {
        let r = self.len[suit];
        let hi = r.hi.min(13 - mine - others).max(r.lo);
        let free = 13 - self.len.iter().map(|l| l.lo).sum::<i32>();
        let open = self.len.iter().filter(|l| l.lo < 4).count() as i32;
        let share = if r.lo < 4 && open > 0 {
            (2 * free + open) / (2 * open)
        } else {
            0
        };
        (r.lo + share).clamp(r.lo, hi)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_match_the_table() {
        assert_eq!(score(2, 3, 0, 9, false), 140);
        assert_eq!(score(2, 3, 0, 8, false), 110);
        assert_eq!(score(4, 2, 0, 10, true), 620);
        assert_eq!(score(3, 4, 0, 9, false), 400);
        assert_eq!(score(5, 1, 0, 11, false), 400);
        // Doubled down: nv 1/2/3/4 = 100/300/500/800, vul 200/500/800.
        assert_eq!(score(4, 2, 1, 9, false), -100);
        assert_eq!(score(4, 2, 1, 8, false), -300);
        assert_eq!(score(4, 2, 1, 7, false), -500);
        assert_eq!(score(4, 2, 1, 6, false), -800);
        assert_eq!(score(4, 2, 1, 8, true), -500);
        assert_eq!(score(2, 2, 1, 8, false), 470);
        assert_eq!(score(2, 3, 0, 7, true), -100);
        assert_eq!(score(6, 3, 0, 12, false), 980);
        assert_eq!(score(2, 3, 2, 8, false), 640);
    }

    #[test]
    fn imps_and_the_break_even_table() {
        assert_eq!(imps(250), 6);
        assert_eq!(imps(-190), -5);
        assert_eq!(imps(10), 0);
        assert_eq!(imps(4500), 24);
        // Game in a major against three: 5/11 not vulnerable, 6/16 vulnerable.
        assert!((break_even(4, 2, 3, false, true) - 5.0 / 11.0).abs() < 1e-9);
        assert!((break_even(4, 2, 3, true, true) - 6.0 / 16.0).abs() < 1e-9);
        assert_eq!(break_even(4, 2, 3, true, false), 0.5);
    }

    #[test]
    fn trick_weights_sum_to_one() {
        let t = TrickModel::from_hundredths(300, 125);
        assert!((t.mean(16.0, 18.0) - (8.0 - 2.0 / 3.0)).abs() < 1e-9);
        let w = t.weights(17.0, 19.0);
        assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        assert!(w[8] > w[6] && w[8] > w[10]);
    }

    #[test]
    fn partner_likely_length() {
        let r = Range::new;
        let p = PartnerModel {
            len: [r(0, 8), r(0, 8), r(5, 13), r(0, 4)],
            hcp: 12.0,
            hcp_ends: (11.0, 14.0),
            ours_lo: 0.0,
            ours_hi: 40.0,
        };
        // A 1♥ opener: 8 cards over three suits, 3 spades, capped by
        // what is left beside mine and theirs.
        assert_eq!(p.likely_length(3, 2, 8), 3);
        assert_eq!(p.likely_length(3, 3, 8), 2);
        assert_eq!(p.combined_hcp(7), 19.0);
    }
}
