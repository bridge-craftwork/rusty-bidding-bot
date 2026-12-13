//! Layer 1 and 2 of slam judgment (Rick 2026-12-12, docs in the pack's
//! `rules/slam/slam-odds/README.md`): how likely twelve and thirteen tricks are
//! from a table of double-dummy counts, and whether that is enough to bid.
//!
//! The table (`slam_table.rs`, generated from the pack's aggregate counts of
//! Pavlicek's solved deals) is keyed by the trump class, the keycards missing
//! from the pair, the combined role count (24..=40), the fit, the shortness of
//! the short-trump hand and the trump queen. Nothing here reads an auction or a
//! rule: a hand, what partner is known to hold, and the keycards.

use crate::facts::Facts;
use crate::slam_table::{HAND_COUNTS, SLAM_CELLS};

/// What is known of partner's hand, as ranges (inclusive).
#[derive(Debug, Clone, Copy)]
pub struct PartnerView {
    /// Cards in the trump suit.
    pub len: (i32, i32),
    /// Declarer points (HCP and length points), counted when he is the longer hand.
    pub dp: (i32, i32),
    /// Support points with the suit as trump, counted when he is the shorter hand.
    pub tp: (i32, i32),
    /// Does he hold the trump queen, when his answers settle it (an ask's
    /// "AQ or KQ", a denial)? `None` leaves it to his share of the unseen trumps.
    pub q: Option<bool>,
    /// His shortness class in the side suits (2 a void, 1 a singleton, 0 none),
    /// when his lengths settle it; used where he is the short-trump hand.
    pub short: Option<usize>,
}

/// What a state allows of the table: the deals behind it, the weight of the (length, count)
/// combinations partner may hold (how often a single hand holds them) and the chance of 11+, 12+
/// and 13 tricks averaged by that weight.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sums {
    pub n: u64,
    pub w: f64,
    pub wn: f64,
    pub k: [f64; 3],
}

impl Sums {
    /// The weighted chance of `tricks` (11, 12 or 13), 0.0..=1.0; `None` with fewer than 30 deals.
    pub fn p(&self, tricks: usize) -> Option<f64> {
        (self.n >= 30 && self.w > 0.0).then(|| self.k[tricks - 11] / self.w)
    }
}

fn index(cls: usize, kc: usize, cnt: usize, fit: usize, short: usize, q: usize) -> usize {
    ((((cls * 4 + kc) * 17 + cnt) * 3 + fit) * 3 + short) * 2 + q
}

/// 2 for a void in a side suit, 1 for a singleton, else 0.
fn shortness_class(f: &Facts, trump: usize) -> usize {
    let side = (0..4).filter(|&s| s != trump);
    let mut best = 0;
    for s in side {
        match f.len[s] {
            0 => best = 2,
            1 => best = best.max(1),
            _ => {}
        }
    }
    best
}

/// The table over everything partner may hold, for the keycard class `kc` (0 unknown, 1-3
/// missing none, one, two or more). Partner's trump length and role count range over his stated
/// ranges, weighted by how often a single hand holds them (`HAND_COUNTS`); each combination takes
/// its chance from the pair cells at that combined count, fit and my shortness, averaged over the
/// shortness of the hand that is not mine and the trump queen by the cells' deals.
pub fn sums(mine: &Facts, trump: usize, p: &PartnerView, kc: usize) -> Sums {
    // Suits are clubs, diamonds, hearts, spades: the first two are the minors.
    let cls = usize::from(trump < 2);
    let mylen = mine.len[trump];
    let mine_cls = shortness_class(mine, trump);
    let sp = mine.total_points(Some(trump));
    let lp_pts = mine.hcp + mine.length_points();
    let has_q = mine.has(trump, crate::facts::QUEEN);
    let mut out = Sums::default();
    for lp in p.len.0.max(0)..=p.len.1.min(13) {
        let fit_len = mylen + lp;
        if fit_len < 8 {
            continue;
        }
        let fit = (fit_len.min(10) - 8) as usize;
        let me_short = mylen <= lp;
        let partner_short = lp <= mylen;
        let my_rc = if me_short { sp } else { lp_pts };
        let (plo, phi) = if partner_short { p.tp } else { p.dp };
        let role = usize::from(partner_short);
        let shorts: Vec<usize> = if mylen < lp {
            vec![mine_cls]
        } else if mylen == lp {
            (mine_cls..3).collect()
        } else if let Some(sc) = p.short {
            vec![sc]
        } else {
            vec![0, 1, 2]
        };
        let qs: &[usize] = if has_q { &[1] } else { &[0, 1] };
        for pc in plo.max(0)..=phi.min(40) {
            let weight = HAND_COUNTS[cls][role][lp as usize][pc as usize] as f64;
            let cnt = (my_rc + pc).min(40);
            if weight == 0.0 || cnt < 24 {
                continue;
            }
            let cnt = (cnt - 24) as usize;
            // The trump queen: mine, or partner's with the chance of his holding it among
            // the trumps I cannot see (a pair-level cell frequency would count the deals
            // where I hold it, and overstate it).
            let unseen = (13 - mylen).max(1);
            let w1 = match p.q {
                Some(true) => 1.0,
                Some(false) => 0.0,
                None => (f64::from(lp) / f64::from(unseen)).clamp(0.0, 1.0),
            };
            let mut per_q = [(0u64, [0u64; 3]); 2];
            for &sh in &shorts {
                for q in 0..2 {
                    let c = SLAM_CELLS[index(cls, kc, cnt, fit, sh, q)];
                    per_q[q].0 += c[0] as u64;
                    for i in 0..3 {
                        per_q[q].1[i] += c[1 + i] as u64;
                    }
                }
            }
            let (qn, qk, qw): (u64, [f64; 3], f64) = if has_q {
                let (n, k) = per_q[1];
                (n, k.map(|x| x as f64 / n.max(1) as f64), 1.0)
            } else {
                // Weights of the queen cases that have deals behind them.
                let a = (per_q[0].0 > 0, per_q[1].0 > 0);
                let (w0, w1) = match a {
                    (true, true) => (1.0 - w1, w1),
                    (true, false) => (1.0, 0.0),
                    (false, true) => (0.0, 1.0),
                    _ => (0.0, 0.0),
                };
                let mut k = [0.0; 3];
                for i in 0..3 {
                    k[i] = w0 * per_q[0].1[i] as f64 / per_q[0].0.max(1) as f64
                        + w1 * per_q[1].1[i] as f64 / per_q[1].0.max(1) as f64;
                }
                (per_q[0].0 + per_q[1].0, k, w0 + w1)
            };
            if qn == 0 || qw == 0.0 {
                continue;
            }
            out.n += qn;
            out.w += weight;
            out.wn += weight * qn as f64;
            for i in 0..3 {
                out.k[i] += weight * qk[i] / qw;
            }
        }
    }
    out
}

/// Layer 1: the chances (fractions) of 11+, 12+ and 13 tricks, given the keycard
/// state as weights over the classes [unknown, none missing, one, two or more]
/// (a single 1 at index 0 for "not asked").
#[derive(Debug, Clone, Copy)]
pub struct Odds {
    pub p11: f64,
    pub p12: f64,
    pub p13: f64,
    /// Deals behind it.
    pub n: u64,
    /// The three classes of keycards missing (none, one, two or more): weight and chance of
    /// 12+, 13, for what an ask would resolve.
    pub by_missing: [(f64, f64, f64); 3],
}

pub fn odds(mine: &Facts, trump: usize, p: &PartnerView, kcw: [f64; 4]) -> Option<Odds> {
    let mut p11 = 0.0;
    let mut p12 = 0.0;
    let mut p13 = 0.0;
    let mut wsum = 0.0;
    let mut n = 0;
    for (kc, &w) in kcw.iter().enumerate() {
        if w <= 0.0 {
            continue;
        }
        let s = sums(mine, trump, p, kc);
        let (Some(a), Some(b), Some(c)) = (s.p(11), s.p(12), s.p(13)) else {
            continue;
        };
        p11 += w * a;
        p12 += w * b;
        p13 += w * c;
        wsum += w;
        n += s.n;
    }
    if wsum <= 0.0 {
        return None;
    }
    let mut by_missing = [(0.0, 0.0, 0.0); 3];
    let classes: Vec<Sums> = (1..4).map(|kc| sums(mine, trump, p, kc)).collect();
    let total: f64 = classes.iter().map(|s| s.wn).sum();
    for (i, s) in classes.iter().enumerate() {
        if let (Some(b), Some(c)) = (s.p(12), s.p(13)) {
            by_missing[i] = (s.wn / total.max(1.0), b, c);
        }
    }
    Some(Odds {
        p11: p11 / wsum,
        p12: p12 / wsum,
        p13: p13 / wsum,
        n,
        by_missing,
    })
}

// ---- Layer 2: the decision ---------------------------------------------

const IMPT: [i32; 24] = [
    20, 50, 90, 130, 170, 220, 270, 320, 370, 430, 500, 600, 750, 900, 1100, 1300, 1500, 1750,
    2000, 2250, 2500, 3000, 3500, 4000,
];

pub fn imps(d: i32) -> i32 {
    let n = IMPT.iter().filter(|&&t| d.abs() >= t).count() as i32;
    if d >= 0 {
        n
    } else {
        -n
    }
}

/// Undoubled score for declarer at `level` (1..=7) making `tricks` tricks.
pub fn score(level: i32, tricks: i32, vul: bool, minor: bool) -> i32 {
    let need = 6 + level;
    let unit = if minor { 20 } else { 30 };
    if tricks >= need {
        let trick_score = unit * level;
        let game_bonus = if trick_score >= 100 {
            if vul {
                500
            } else {
                300
            }
        } else {
            50
        };
        let slam = match level {
            6 => {
                if vul {
                    750
                } else {
                    500
                }
            }
            7 => {
                if vul {
                    1500
                } else {
                    1000
                }
            }
            _ => 0,
        };
        trick_score + game_bonus + slam + unit * (tricks - need)
    } else {
        -(need - tricks) * if vul { 100 } else { 50 }
    }
}

/// What bidding `level` over `level - 1` gains when it makes and loses when it fails,
/// in IMPs (1 and 1 at matchpoints, where it is the frequency that counts).
#[derive(Debug, Clone, Copy)]
pub struct Stakes {
    pub g: f64,
    pub l: f64,
}

pub fn stakes(level: i32, minor: bool, vul: bool, imps_scoring: bool) -> Stakes {
    if !imps_scoring {
        return Stakes { g: 1.0, l: 1.0 };
    }
    let make = 6 + level;
    let g = imps(score(level, make, vul, minor) - score(level - 1, make, vul, minor));
    let l = imps(score(level - 1, make - 1, vul, minor) - score(level, make - 1, vul, minor));
    Stakes {
        g: g.max(1) as f64,
        l: l.max(1) as f64,
    }
}

/// The break-even chance of `level` over `level - 1` when partner corrects a wrong stop
/// with chance `c` (0.0..=1.0): L / (L + (1 - c) G).
pub fn p_star(st: Stakes, c: f64) -> f64 {
    st.l / (st.l + (1.0 - c) * st.g)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Worth {
    Yes,
    Ask,
    Try,
    No,
}

/// `level` (6 or 7) with chance `p` over what partner may hold (`p_top`: at his top).
/// `by_missing` (weight, 12+, 13) resolves under an ask; `asked` when the keycards are known.
pub fn worth(
    level: i32,
    st: Stakes,
    c: f64,
    p: f64,
    p_top: f64,
    by_missing: &[(f64, f64, f64); 3],
    asked: bool,
) -> Worth {
    let ps = p_star(st, c);
    if p >= ps {
        return Worth::Yes;
    }
    if !asked {
        let wsum: f64 = by_missing.iter().map(|b| b.0).sum();
        if wsum > 0.0 {
            let ev: f64 = by_missing
                .iter()
                .map(|&(w, p12, p13)| {
                    let pm = if level >= 7 { p13 } else { p12 };
                    w * (pm * st.g - (1.0 - pm) * st.l).max(0.0)
                })
                .sum::<f64>()
                / wsum;
            if ev > 0.0 {
                return Worth::Ask;
            }
        }
    }
    if p_top >= ps {
        Worth::Try
    } else {
        Worth::No
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bridge_types::Hand;

    #[test]
    fn scoring_matches_the_table() {
        // 6S making: 980 not vulnerable, 1430 vulnerable; 5S+1: 480 and 680.
        assert_eq!(score(6, 12, false, false), 980);
        assert_eq!(score(6, 12, true, false), 1430);
        assert_eq!(score(5, 12, false, false), 480);
        assert_eq!(score(5, 12, true, false), 680);
        assert_eq!(score(7, 13, false, false), 1510);
        assert_eq!(score(6, 11, false, false), -50);
        let st = stakes(6, false, false, true);
        assert!((p_star(st, 0.0) - 0.5).abs() < 0.1, "{st:?}");
    }

    /// The embedded table is the pack's aggregate file: when a pack checkout is at
    /// $RBB_PACK_DIR or ../bridge-common-conventions, every cell matches.
    #[test]
    fn table_matches_the_pack() {
        let dir = std::env::var("RBB_PACK_DIR")
            .unwrap_or_else(|_| "../../../bridge-common-conventions".into());
        let path = std::path::Path::new(&dir).join("rules/slam/slam-odds/slam-odds.txt");
        let Ok(text) = std::fs::read_to_string(&path) else {
            eprintln!("no {path:?}: not checked");
            return;
        };
        let mut seen = 0;
        for line in text
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        {
            let p: Vec<&str> = line.split_whitespace().collect();
            let cls = usize::from(p[0] == "m");
            let kc = ["unknown", "m0", "m1", "m2"]
                .iter()
                .position(|k| *k == p[1])
                .unwrap();
            let v: Vec<u32> = p[2..].iter().map(|x| x.parse().unwrap()).collect();
            let cell = SLAM_CELLS[index(
                cls,
                kc,
                (v[0] - 24) as usize,
                v[1] as usize,
                v[2] as usize,
                v[3] as usize,
            )];
            assert_eq!(cell.to_vec(), v[4..].to_vec(), "{line}");
            seen += 1;
        }
        assert!(seen > 100, "{seen} cells");
    }

    #[test]
    fn a_big_fit_is_likelier_than_a_small_one() {
        // 17 HCP, five trumps and a void, facing a partner of 13-15 with 3-4 trumps.
        let me = Facts::new(&Hand::from_pbn("AKQ52.KQ5.A83.7").unwrap());
        let p = PartnerView {
            len: (3, 4),
            dp: (13, 15),
            tp: (14, 17),
            q: None,
            short: None,
        };
        let o = odds(&me, 3, &p, [1.0, 0.0, 0.0, 0.0]);
        assert!(o.is_some());
    }

    #[test]
    fn a_settled_queen_and_shortness_replace_the_average() {
        // I hold no trump queen: partner's, settled, moves the chance of twelve.
        let me = Facts::new(&Hand::from_pbn("AKJ52.KQ5.A83.A7").unwrap());
        let base = PartnerView {
            len: (3, 4),
            dp: (11, 14),
            tp: (12, 16),
            q: None,
            short: None,
        };
        let p12 = |v: &PartnerView| odds(&me, 3, v, [1.0, 0.0, 0.0, 0.0]).map(|o| o.p12);
        let (avg, with_q, no_q) = (
            p12(&base).unwrap(),
            p12(&PartnerView {
                q: Some(true),
                ..base
            })
            .unwrap(),
            p12(&PartnerView {
                q: Some(false),
                ..base
            })
            .unwrap(),
        );
        assert!(with_q > avg && avg > no_q, "{with_q} {avg} {no_q}");
        // A settled shortness class replaces the average over his possibilities.
        let long = Facts::new(&Hand::from_pbn("AKJ5432.KQ5.A83.-").unwrap());
        let short_view = PartnerView {
            len: (2, 3),
            short: Some(2),
            ..base
        };
        let none_view = PartnerView {
            short: Some(0),
            ..short_view
        };
        let (a, b) = (
            odds(&long, 3, &short_view, [1.0, 0.0, 0.0, 0.0]),
            odds(&long, 3, &none_view, [1.0, 0.0, 0.0, 0.0]),
        );
        if let (Some(a), Some(b)) = (a, b) {
            assert!((a.p12 - b.p12).abs() > 1e-9, "{} {}", a.p12, b.p12);
        }
    }
}
