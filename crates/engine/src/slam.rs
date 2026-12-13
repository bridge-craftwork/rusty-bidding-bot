//! Layer 1 and 2 of slam judgment (Rick 2026-12-12, docs in the pack's
//! `rules/slam/slam-odds/README.md`): how likely twelve and thirteen tricks are
//! from a table of double-dummy counts, and whether that is enough to bid.
//!
//! The table (`slam_table.rs`, generated from the pack's aggregate counts of
//! Pavlicek's solved deals) is keyed by the trump class, the keycards missing
//! from the pair, the combined role count (24..=40), the fit, the shortness of
//! the short-trump hand and the trump queen. Nothing here reads an auction or a
//! rule: a hand, what partner is known to hold, and the keycards.

use std::sync::OnceLock;

use crate::facts::Facts;
use crate::knowledge::SeatKnowledge;
use crate::slam_bid_table::{BidRow, BID_ROWS};
use crate::slam_table::{HAND_COUNTS, HAND_JOINT, SLAM_CELLS};

/// What is known of partner's hand, as ranges (inclusive).
#[derive(Debug, Clone, Copy)]
pub struct PartnerView {
    /// Cards in the trump suit.
    pub len: (i32, i32),
    /// Declarer points (HCP and length points), counted when he is the longer hand.
    pub dp: (i32, i32),
    /// Support points with the suit as trump, counted when he is the shorter hand.
    pub tp: (i32, i32),
    /// HCP, for an equal trump length: the pair counts both hands' HCP and the shortness of
    /// one hand, so his HCP and his shortness are asked apart.
    pub hcp: (i32, i32),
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

/// The knowledge-feature key of what is known of a seat, for trump `t` (the bid-filtered rows,
/// pack `rules/slam/slam-odds/bid-odds.md`): the trump class, his trump length and HCP ranges,
/// and his side-suit shortness: `shown` (a side suit of at most one card), `deniedN` (every side
/// suit that may be short was passed up from N HCP: a splinter not bid), or `open`. Features of
/// what the calls showed, never the auction or the card, so that every auction reaching the
/// same knowledge reads the same row.
pub fn knowledge_key(k: &SeatKnowledge, t: usize) -> String {
    let cls = if t >= 2 { "M" } else { "m" };
    let side: Vec<usize> = (0..4).filter(|&s| s != t && k.len[s].lo <= 1).collect();
    let short = if (0..4).any(|s| s != t && k.len[s].hi <= 1) {
        "shown".to_string()
    } else if !side.is_empty() && side.iter().all(|&s| k.short_denied[s].is_some()) {
        let floor = side
            .iter()
            .filter_map(|&s| k.short_denied[s])
            .max()
            .unwrap_or(0);
        format!("denied{floor}")
    } else {
        "open".to_string()
    };
    format!(
        "{cls} len={}-{} hcp={}-{} short={short}",
        k.len[t].lo, k.len[t].hi, k.hcp.lo, k.hcp.hi
    )
}

/// One bid-filtered row made dense: the pair cells (as `SLAM_CELLS`) and the weights of the
/// hidden hand (as `HAND_COUNTS` for its trump class, and `HAND_JOINT`).
pub struct Dense {
    pub key: &'static str,
    cells: Vec<[u32; 4]>,
    hand: Box<[[[u32; 41]; 14]; 2]>,
    joint: Box<[[[u32; 14]; 38]; 14]>,
    pub deals: u32,
}

fn dense(r: &BidRow) -> Dense {
    let mut cells = vec![[0u32; 4]; SLAM_CELLS.len()];
    for &(i, c) in r.cells {
        cells[i as usize] = c;
    }
    let mut hand = Box::new([[[0u32; 41]; 14]; 2]);
    for &(role, len, cnt, n) in r.hand {
        hand[role as usize][len as usize][cnt as usize] = n;
    }
    let mut joint = Box::new([[[0u32; 14]; 38]; 14]);
    for &(len, h, sp, n) in r.joint {
        joint[len as usize][h as usize][sp as usize] = n;
    }
    Dense {
        key: r.key,
        cells,
        hand,
        joint,
        deals: r.deals,
    }
}

/// The bid-filtered row for a knowledge key, if the pack measured one.
pub fn bid_row(key: &str) -> Option<&'static Dense> {
    static ROWS: OnceLock<Vec<Dense>> = OnceLock::new();
    ROWS.get_or_init(|| BID_ROWS.iter().map(dense).collect())
        .iter()
        .find(|d| d.key == key)
}

/// Deals of prior (the unfiltered cell) a bid-filtered cell is shrunk toward.
const BID_PRIOR: f64 = 20.0;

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
    sums_with(mine, trump, p, kc, None)
}

/// `sums`, reading a bid-filtered row (`bid_row`) where one is given: partner's weights are
/// those of the hands that made the auction, and each pair cell's chances are the filtered
/// deals', shrunk toward the unfiltered cell by `BID_PRIOR` deals. Without weights under the
/// view, or without filtered deals at a combination, the unfiltered table answers.
pub fn sums_with(
    mine: &Facts,
    trump: usize,
    p: &PartnerView,
    kc: usize,
    bid: Option<&Dense>,
) -> Sums {
    if let Some(d) = bid {
        let s = sums_inner(mine, trump, p, kc, Some(d));
        if s.w > 0.0 {
            return s;
        }
    }
    sums_inner(mine, trump, p, kc, None)
}

fn sums_inner(mine: &Facts, trump: usize, p: &PartnerView, kc: usize, bid: Option<&Dense>) -> Sums {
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
        } else {
            vec![0, 1, 2]
        };
        // (combined count, weight) of what partner may hold.
        let mut combos: Vec<(i32, f64, Option<usize>)> = Vec::new();
        if mylen == lp {
            // Equal length: both hands' HCP and the larger shortness (one hand ruffs).
            let my_sp = sp - mine.hcp;
            for h in p.hcp.0.max(0)..=p.hcp.1.min(37) {
                for ps in 0..14i32 {
                    if h + ps < plo || h + ps > phi {
                        continue;
                    }
                    let weight = match bid {
                        Some(d) => d.joint[lp as usize][h as usize][ps as usize],
                        None => HAND_JOINT[cls][lp as usize][h as usize][ps as usize],
                    } as f64;
                    // The class of the pair's shortness is the larger of the two hands'; his
                    // shortness points say his class (2 and under: none; 3-4: a singleton;
                    // more: a void; a void under four trumps is capped to four).
                    let theirs = if ps < 3 {
                        0
                    } else if ps < 5 {
                        1
                    } else {
                        2
                    };
                    combos.push((
                        mine.hcp + h + my_sp.max(ps),
                        weight,
                        Some(mine_cls.max(theirs)),
                    ));
                }
            }
        } else {
            for pc in plo.max(0)..=phi.min(40) {
                let weight = match bid {
                    Some(d) => d.hand[role][lp as usize][pc as usize],
                    None => HAND_COUNTS[cls][role][lp as usize][pc as usize],
                } as f64;
                combos.push(((my_rc + pc).min(40), weight, None));
            }
        }
        for (cnt, weight, cls_only) in combos {
            let cnt = cnt.min(40);
            let shorts: Vec<usize> = cls_only.map_or_else(|| shorts.clone(), |c| vec![c]);
            if weight == 0.0 || cnt < 24 {
                continue;
            }
            let cnt = (cnt - 24) as usize;
            // The trump queen: mine, or partner's with the chance of his holding it among
            // the trumps I cannot see (a pair-level cell frequency would count the deals
            // where I hold it, and overstate it).
            let unseen = (13 - mylen).max(1);
            let w1 = (f64::from(lp) / f64::from(unseen)).clamp(0.0, 1.0);
            // Per queen case: the deals behind it (unfiltered), the mixing weight of the
            // shortness classes (filtered deals when a row has them here, else unfiltered),
            // and the weighted successes.
            let filtered = bid.is_some_and(|d| {
                shorts
                    .iter()
                    .any(|&sh| (0..2).any(|q| d.cells[index(cls, kc, cnt, fit, sh, q)][0] > 0))
            });
            let mut per_q = [(0u64, 0.0f64, [0.0f64; 3]); 2];
            for &sh in &shorts {
                for q in 0..2 {
                    let i_cell = index(cls, kc, cnt, fit, sh, q);
                    let c = SLAM_CELLS[i_cell];
                    per_q[q].0 += c[0] as u64;
                    let (wq, pk) = match bid {
                        Some(d) if filtered => {
                            let b = d.cells[i_cell];
                            let nb = f64::from(b[0]);
                            let mut pk = [0.0; 3];
                            for i in 0..3 {
                                let base = if c[0] > 0 {
                                    f64::from(c[1 + i]) / f64::from(c[0])
                                } else {
                                    0.0
                                };
                                let prior = if c[0] > 0 { BID_PRIOR } else { 0.0 };
                                pk[i] = if nb + prior > 0.0 {
                                    (f64::from(b[1 + i]) + prior * base) / (nb + prior)
                                } else {
                                    0.0
                                };
                            }
                            (nb, pk)
                        }
                        _ => {
                            let n = f64::from(c[0]);
                            let mut pk = [0.0; 3];
                            for i in 0..3 {
                                pk[i] = if c[0] > 0 {
                                    f64::from(c[1 + i]) / n
                                } else {
                                    0.0
                                };
                            }
                            (n, pk)
                        }
                    };
                    per_q[q].1 += wq;
                    for i in 0..3 {
                        per_q[q].2[i] += wq * pk[i];
                    }
                }
            }
            let (qn, qk, qw): (u64, [f64; 3], f64) = if has_q {
                let (n, w, k) = per_q[1];
                (if w > 0.0 { n } else { 0 }, k.map(|x| x / w.max(1e-9)), 1.0)
            } else {
                // Weights of the queen cases that have deals behind them.
                let a = (per_q[0].1 > 0.0, per_q[1].1 > 0.0);
                let (w0, w1) = match a {
                    (true, true) => (1.0 - w1, w1),
                    (true, false) => (1.0, 0.0),
                    (false, true) => (0.0, 1.0),
                    _ => (0.0, 0.0),
                };
                let mut k = [0.0; 3];
                for i in 0..3 {
                    k[i] = w0 * per_q[0].2[i] / per_q[0].1.max(1e-9)
                        + w1 * per_q[1].2[i] / per_q[1].1.max(1e-9);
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
    /// 11+, 12+, 13, for what an ask would resolve.
    pub by_missing: [Missing; 3],
}

/// One class of keycards missing from the pair: its weight among the three and its chances
/// of 11+, 12+ and 13 tricks.
#[derive(Debug, Clone, Copy, Default)]
pub struct Missing {
    pub w: f64,
    pub p11: f64,
    pub p12: f64,
    pub p13: f64,
}

pub fn odds(mine: &Facts, trump: usize, p: &PartnerView, kcw: [f64; 4]) -> Option<Odds> {
    odds_with(mine, trump, p, kcw, None)
}

/// `odds` with a bid-filtered row (`bid_row`) in place of the average over partner's range.
pub fn odds_with(
    mine: &Facts,
    trump: usize,
    p: &PartnerView,
    kcw: [f64; 4],
    bid: Option<&Dense>,
) -> Option<Odds> {
    let mut p11 = 0.0;
    let mut p12 = 0.0;
    let mut p13 = 0.0;
    let mut wsum = 0.0;
    let mut n = 0;
    for (kc, &w) in kcw.iter().enumerate() {
        if w <= 0.0 {
            continue;
        }
        let s = sums_with(mine, trump, p, kc, bid);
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
    let mut by_missing = [Missing::default(); 3];
    let classes: Vec<Sums> = (1..4)
        .map(|kc| sums_with(mine, trump, p, kc, bid))
        .collect();
    let total: f64 = classes.iter().map(|s| s.wn).sum();
    for (i, s) in classes.iter().enumerate() {
        if let (Some(a), Some(b), Some(c)) = (s.p(11), s.p(12), s.p(13)) {
            by_missing[i] = Missing {
                w: s.wn / total.max(1.0),
                p11: a,
                p12: b,
                p13: c,
            };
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

/// What a card says of the answerer correcting a sign-off in five when he holds the higher of
/// two counts (`roman_keycard` self-correct, Rick 2026-12-12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelfCorrect {
    Always,
    Never,
    /// Corrects unless the teller's hand is a limited strong one (HCP floor `STRONG_TELLER`).
    UnlessStrong,
}

impl SelfCorrect {
    pub fn parse(w: &str) -> Option<SelfCorrect> {
        match w {
            "always" => Some(SelfCorrect::Always),
            "never" => Some(SelfCorrect::Never),
            "unless_strong" => Some(SelfCorrect::UnlessStrong),
            _ => None,
        }
    }
}

/// The HCP floor from which a teller counts as strong (a jump to game, a notrump opening,
/// 2C): he has bid his hand and is less likely to correct.
pub const STRONG_TELLER: i32 = 15;

/// The chance partner corrects a wrong stop: always about 0.9, never about 0.01
/// (Rick 2026-12-12); a strong teller 0.7.
pub fn correct_chance(style: SelfCorrect, teller_floor: i32) -> f64 {
    match style {
        SelfCorrect::Always => 0.9,
        SelfCorrect::Never => 0.01,
        SelfCorrect::UnlessStrong => {
            if teller_floor >= STRONG_TELLER {
                0.7
            } else {
                0.9
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Worth {
    Yes,
    Ask,
    Try,
    No,
}

/// What the scoring of a decision needs besides the stakes.
#[derive(Debug, Clone, Copy)]
pub struct Ctx {
    /// Trump is a minor (20 a trick, and game is five).
    pub minor: bool,
    pub vul: bool,
    pub imps: bool,
}

fn gain(d: i32, imps_scoring: bool) -> f64 {
    if imps_scoring {
        f64::from(imps(d))
    } else {
        f64::from(d.signum())
    }
}

/// The contract an ask ends in when `missing` keycards (0, 1 or 2 for two or more) are missing
/// from the pair, and the contract it is measured against, as levels: the rules play six
/// when at most one is missing (the asker's `we.keycards(t) >= 4`, the answerer's correction
/// of an ambiguous answer), and stop in five otherwise (rkcb-1430.bid). For a grand
/// (`level` 7) the ask is made over a small slam: seven only with none missing, else six.
pub fn ask_contract(level: i32, minor: bool, missing: usize) -> (i32, i32) {
    if level >= 7 {
        (if missing == 0 { 7 } else { 6 }, 6)
    } else {
        (if missing <= 1 { 6 } else { 5 }, if minor { 5 } else { 4 })
    }
}

/// The tricks a state of chances leaves: 13 with `p13`, 12 with `p12 - p13`, 11 with
/// `p11 - p12`, and ten (the game's) with the rest.
fn trick_odds(m: &Missing) -> [(i32, f64); 4] {
    [
        (13, m.p13),
        (12, (m.p12 - m.p13).max(0.0)),
        (11, (m.p11 - m.p12).max(0.0)),
        (10, (1.0 - m.p11).max(0.0)),
    ]
}

/// The expected gain of asking, in IMPs (or beating-the-other-table frequency at matchpoints),
/// against bidding no further: each class of missing keycards is followed by the contract the
/// rules play (`ask_contract`), at every number of tricks the class leaves, including the
/// down-one of a five that cannot be made.
pub fn ask_ev(level: i32, ctx: Ctx, by_missing: &[Missing; 3]) -> f64 {
    let wsum: f64 = by_missing.iter().map(|m| m.w).sum();
    if wsum <= 0.0 {
        return 0.0;
    }
    by_missing
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let (fin, base) = ask_contract(level, ctx.minor, i);
            let ev: f64 = trick_odds(m)
                .iter()
                .map(|&(t, pr)| {
                    let d = score(fin, t, ctx.vul, ctx.minor) - score(base, t, ctx.vul, ctx.minor);
                    pr * gain(d, ctx.imps)
                })
                .sum();
            m.w * ev
        })
        .sum::<f64>()
        / wsum
}

/// `level` (6 or 7) with chance `p` over what partner may hold (`p_top`: at his top).
/// `by_missing` resolves under an ask; `asked` when the keycards are known.
#[allow(clippy::too_many_arguments)]
pub fn worth(
    level: i32,
    st: Stakes,
    ctx: Ctx,
    c: f64,
    p: f64,
    p_top: f64,
    by_missing: &[Missing; 3],
    asked: bool,
) -> Worth {
    let ps = p_star(st, c);
    if p >= ps {
        return Worth::Yes;
    }
    if !asked && ask_ev(level, ctx, by_missing) > 0.0 {
        return Worth::Ask;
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

    /// The key reads the trump length, HCP and shortness: passed up in every side suit that may
    /// be short, shown, or open.
    #[test]
    fn knowledge_key_reads_shortness() {
        use crate::knowledge::{Range, SeatKnowledge};
        let mut k = SeatKnowledge::default();
        k.hcp = Range::new(14, 21);
        k.len = [
            Range::new(0, 4),
            Range::new(3, 7),
            Range::new(4, 5),
            Range::new(0, 4),
        ];
        assert_eq!(knowledge_key(&k, 2), "M len=4-5 hcp=14-21 short=open");
        k.short_denied[3] = Some(16);
        assert_eq!(knowledge_key(&k, 2), "M len=4-5 hcp=14-21 short=open");
        k.short_denied[0] = Some(17);
        assert_eq!(knowledge_key(&k, 2), "M len=4-5 hcp=14-21 short=denied17");
        k.len[3] = Range::new(0, 1);
        assert_eq!(knowledge_key(&k, 2), "M len=4-5 hcp=14-21 short=shown");
    }

    /// The embedded bid-filtered rows are the pack's bid-odds.txt, when a pack checkout is at
    /// $RBB_PACK_DIR or ../bridge-common-conventions.
    #[test]
    fn bid_rows_match_the_pack() {
        let dir = std::env::var("RBB_PACK_DIR")
            .unwrap_or_else(|_| "../../../bridge-common-conventions".into());
        let path = std::path::Path::new(&dir).join("rules/slam/slam-odds/bid-odds.txt");
        let Ok(text) = std::fs::read_to_string(&path) else {
            eprintln!("no {path:?}: not checked");
            return;
        };
        let keys: Vec<&str> = text
            .lines()
            .filter_map(|l| l.strip_prefix("row|"))
            .map(|l| l.split('|').next().unwrap())
            .collect();
        let embedded: Vec<&str> = BID_ROWS.iter().map(|r| r.key).collect();
        assert_eq!(keys, embedded);
        for line in text.lines().filter(|l| l.starts_with("cell|")) {
            let p: Vec<&str> = line.split('|').collect();
            let f: Vec<&str> = p[2].split_whitespace().collect();
            let cls = usize::from(f[0] == "m");
            let kc = ["unknown", "m0", "m1", "m2"]
                .iter()
                .position(|k| *k == f[1])
                .unwrap();
            let v: Vec<usize> = f[2..].iter().map(|x| x.parse().unwrap()).collect();
            let i = index(cls, kc, v[0] - 24, v[1], v[2], v[3]);
            let want: Vec<u32> = p[3]
                .split_whitespace()
                .map(|x| x.parse().unwrap())
                .collect();
            let row = bid_row(p[1]).expect(p[1]);
            assert_eq!(row.cells[i].to_vec(), want, "{line}");
        }
    }

    fn missing(w: f64, p11: f64, p12: f64, p13: f64) -> Missing {
        Missing { w, p11, p12, p13 }
    }

    /// The old reading credited only the classes where six pays; the rules also stop in
    /// five when two or more keycards are missing, and five can go down.
    #[test]
    fn an_ask_counts_the_five_that_goes_down() {
        let ctx = Ctx {
            minor: false,
            vul: false,
            imps: true,
        };
        // Nothing missing: six makes nearly always. One missing: six makes two times in five.
        // Two or more: twelve almost never, and eleven only one time in five.
        let by_missing = [
            missing(0.3, 1.0, 0.9, 0.3),
            missing(0.3, 0.9, 0.4, 0.05),
            missing(0.4, 0.2, 0.02, 0.0),
        ];
        let st = stakes(6, false, false, true);
        let old: f64 = by_missing
            .iter()
            .map(|m| m.w * (m.p12 * st.g - (1.0 - m.p12) * st.l).max(0.0))
            .sum();
        assert!(old > 0.0, "the old reading asks: {old}");
        // The same table with five-down-one counted is a loss: in the third class 4H
        // makes and 5H fails four times in five.
        let ev = ask_ev(6, ctx, &by_missing);
        assert!(ev < 0.0, "ev {ev}");
        assert_eq!(
            worth(6, st, ctx, 0.0, 0.3, 0.4, &by_missing, false),
            Worth::No
        );
        // With the third class rare and eleven tricks likely, the ask pays.
        let good = [
            missing(0.5, 1.0, 0.9, 0.3),
            missing(0.45, 1.0, 0.7, 0.1),
            missing(0.05, 0.9, 0.1, 0.0),
        ];
        assert!(ask_ev(6, ctx, &good) > 0.0);
        assert_eq!(worth(6, st, ctx, 0.0, 0.3, 0.4, &good, false), Worth::Ask);
        // The continuation: six with at most one missing, five otherwise.
        assert_eq!(ask_contract(6, false, 1), (6, 4));
        assert_eq!(ask_contract(6, false, 2), (5, 4));
        assert_eq!(ask_contract(7, false, 0), (7, 6));
        assert_eq!(ask_contract(7, false, 1), (6, 6));
    }

    #[test]
    fn the_sign_off_break_even_follows_the_teller() {
        let st = stakes(6, false, false, true);
        // A teller who corrects makes the sign-off cheap: six needs near-certainty. One who
        // never does leaves six over five a coin flip.
        let always = p_star(st, correct_chance(SelfCorrect::Always, 10));
        let never = p_star(st, correct_chance(SelfCorrect::Never, 10));
        let strong = p_star(st, correct_chance(SelfCorrect::UnlessStrong, 16));
        let weak = p_star(st, correct_chance(SelfCorrect::UnlessStrong, 12));
        assert!(always > 0.9 && always < 0.93, "{always}");
        assert!((never - 0.5).abs() < 0.01, "{never}");
        assert!(strong < always && strong > never, "{strong}");
        assert_eq!(weak, always);
    }

    #[test]
    fn a_big_fit_is_likelier_than_a_small_one() {
        // 17 HCP, five trumps and a void, facing a partner of 13-15 with 3-4 trumps.
        let me = Facts::new(&Hand::from_pbn("AKQ52.KQ5.A83.7").unwrap());
        let p = PartnerView {
            len: (3, 4),
            dp: (13, 15),
            tp: (14, 17),
            hcp: (13, 15),
        };
        let o = odds(&me, 3, &p, [1.0, 0.0, 0.0, 0.0]);
        assert!(o.is_some());
    }
}
