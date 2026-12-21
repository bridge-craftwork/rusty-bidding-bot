//! Layer 1 and 2 of slam judgment (Rick 2026-12-12; the pack's
//! `rules/slam/keycard-odds/README.md` documents the keycard tables and the source
//! deals; the slam table's own source, `rules/slam/slam-odds/slam-odds.txt`, is not in
//! the pack's `bottom-review`): how likely twelve and thirteen tricks are
//! from a table of double-dummy counts, and whether that is enough to bid.
//!
//! The table (`slam_table.rs`, generated from the pack's aggregate counts of
//! Pavlicek's solved deals) is keyed by the trump class, the keycards missing
//! from the pair, the combined role count (24..=40), the fit, the shortness of
//! the short-trump hand and the trump queen. Nothing here reads an auction or a
//! rule: a hand, what partner is known to hold, and the keycards.

use crate::facts::Facts;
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
    /// Does he hold the trump queen, when his answers settle it (an ask's
    /// "AQ or KQ", a denial)? `None` leaves it to his share of the unseen trumps.
    pub q: Option<bool>,
    /// His length in each side suit, as ranges (Rick 2026-12-15: suit lengths are a main
    /// component of the grey level). Where he is the short-trump hand they give his
    /// shortness class; `(0, 13)` each when nothing is known.
    pub side: [(i32, i32); 3],
    /// Read the lengths fully: the shortness classes his ranges leave possible (not only a
    /// settled one), and at equal trump length the shortness points they allow. Off, only
    /// a settled class is read (the engine's reading before 2026-12-15).
    pub read_lengths: bool,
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

fn index(cls: usize, kc: usize, cnt: usize, fit: usize, short: usize, q: usize) -> usize {
    ((((cls * 4 + kc) * 17 + cnt) * 3 + fit) * 3 + short) * 2 + q
}

/// The side-suit shortness classes (0 none, 1 a singleton, 2 a void) a hand with these
/// side-suit length ranges may hold. A class the ranges settle is the only one; otherwise
/// all three, or with `read` only those the ranges allow.
pub fn shortness_classes(side: &[(i32, i32); 3], read: bool) -> Vec<usize> {
    if side.iter().any(|r| r.1 <= 0) {
        return vec![2];
    }
    if side.iter().all(|r| r.0 >= 1) && side.iter().any(|r| r.1 <= 1) {
        return vec![1];
    }
    if side.iter().all(|r| r.0 >= 2) {
        return vec![0];
    }
    if !read {
        return vec![0, 1, 2];
    }
    let mut out = Vec::new();
    // None: every side suit may hold two or more.
    if side.iter().all(|r| r.1 >= 2) {
        out.push(0);
    }
    // A singleton and no void: some suit may hold one, and none must be void.
    if side.iter().any(|r| r.0 <= 1 && r.1 >= 1) {
        out.push(1);
    }
    // A void: some suit may hold none.
    if side.iter().any(|r| r.0 <= 0) {
        out.push(2);
    }
    out
}

/// The shortness points (void 5, singleton 3, doubleton 1, capped at the trump length) a
/// hand with these side-suit and trump length ranges may count: (fewest, most).
pub fn shortness_points_range(side: &[(i32, i32); 3], trump: (i32, i32)) -> (i32, i32) {
    let pts = |l: i32| match l {
        0 => 5,
        1 => 3,
        2 => 1,
        _ => 0,
    };
    let lo: i32 = side.iter().map(|r| pts(r.1.max(0))).sum();
    let hi: i32 = side.iter().map(|r| pts(r.0.max(0))).sum();
    (lo.min(trump.0.max(0)), hi.min(trump.1.max(0)))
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
        } else {
            shortness_classes(&p.side, p.read_lengths)
        };
        // (combined count, weight) of what partner may hold.
        let mut combos: Vec<(i32, f64, Option<usize>)> = Vec::new();
        if mylen == lp {
            // Equal length: both hands' HCP and the larger shortness (one hand ruffs).
            let my_sp = sp - mine.hcp;
            // His shortness points as his lengths allow them (read fully), else any.
            let (ps_lo, ps_hi) = if p.read_lengths {
                shortness_points_range(&p.side, (lp, lp))
            } else {
                (0, 13)
            };
            for h in p.hcp.0.max(0)..=p.hcp.1.min(37) {
                for ps in 0..14i32 {
                    if h + ps < plo || h + ps > phi || ps < ps_lo || ps > ps_hi {
                        continue;
                    }
                    let weight = HAND_JOINT[cls][lp as usize][h as usize][ps as usize] as f64;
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
                let weight = HAND_COUNTS[cls][role][lp as usize][pc as usize] as f64;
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

/// The chance a slam or grand makes as played, by the double-dummy margin (tricks double dummy
/// takes minus tricks needed): `rate[0]` for two or more short, `rate[1]` one short, `rate[2]`
/// exactly enough, `rate[3]` one more; two or more more makes always. Real declarers fall short
/// of double dummy near the line (`tuning.slam.make`, docs/TRICK-COUNTER.md section 18). With
/// `played` off, `apply` returns the odds untouched, bit for bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MakeRates {
    pub played: bool,
    /// Percent.
    pub rate: [i32; 4],
}

impl Default for MakeRates {
    /// Off, with the experts' rates (an internal deal database, bridge-solver, 2026-12-21).
    fn default() -> Self {
        MakeRates {
            played: false,
            rate: [5, 21, 84, 97],
        }
    }
}

impl MakeRates {
    /// The identity: every double-dummy make is a make.
    pub fn identity() -> MakeRates {
        MakeRates {
            played: true,
            rate: [0, 0, 100, 100],
        }
    }

    /// One layout's chance of making a contract that needs `need` tricks when double dummy
    /// takes `tricks`.
    pub fn at(&self, tricks: i32, need: i32) -> f64 {
        match tricks - need {
            ..=-2 => f64::from(self.rate[0]) / 100.0,
            -1 => f64::from(self.rate[1]) / 100.0,
            0 => f64::from(self.rate[2]) / 100.0,
            1 => f64::from(self.rate[3]) / 100.0,
            _ => 1.0,
        }
    }

    /// The chances of making five (11), six (12) and seven (13) as played, from the chances of
    /// 11+, 12+ and 13 double-dummy tricks. Six and seven are the rates over the margin, the
    /// tricks below eleven lumped with eleven for seven and with ten for six (the odds hold
    /// no finer count; the rate there is the `m2` one either way). Five is not measured and
    /// stays double dummy, floored at six so a six never makes more often than a five.
    pub fn played_chances(&self, p11: f64, p12: f64, p13: f64) -> (f64, f64, f64) {
        if !self.played {
            return (p11, p12, p13);
        }
        let [m2, m1, m0, p1] = self.rate.map(|r| f64::from(r) / 100.0);
        let q12 = m2 * (1.0 - p11) + m1 * (p11 - p12) + m0 * (p12 - p13) + p1 * p13;
        let q13 = (m2 * (1.0 - p12) + m1 * (p12 - p13) + m0 * p13).min(q12);
        (p11.max(q12), q12, q13)
    }

    /// The odds as played: `p11`, `p12`, `p13`, and each keycard class's.
    pub fn apply(&self, o: &Odds) -> Odds {
        if !self.played {
            return *o;
        }
        let (p11, p12, p13) = self.played_chances(o.p11, o.p12, o.p13);
        let mut by_missing = o.by_missing;
        for m in &mut by_missing {
            (m.p11, m.p12, m.p13) = self.played_chances(m.p11, m.p12, m.p13);
        }
        Odds {
            p11,
            p12,
            p13,
            n: o.n,
            by_missing,
        }
    }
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
    let mut by_missing = [Missing::default(); 3];
    let classes: Vec<Sums> = (1..4).map(|kc| sums(mine, trump, p, kc)).collect();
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

/// What the knowledge holds of partner, as plain ranges (inclusive): the input of
/// `partner_view`. The engine fills it from its knowledge (`we.slam`, `we.worth_*`); the
/// slam-odds benchmark fills it from a graded view of a real hand.
#[derive(Debug, Clone, Copy)]
pub struct PartnerRanges {
    /// Cards in the trump suit.
    pub len: (i32, i32),
    /// Cards in each of the three side suits, in any order.
    pub side: [(i32, i32); 3],
    pub hcp: (i32, i32),
    /// Declarer points and support points with the suit as trump, as the knowledge
    /// holds them (open ranges fall back on HCP in `partner_view`).
    pub dp: (i32, i32),
    pub tp: (i32, i32),
    /// The trump queen, when his answers settle it.
    pub q: Option<bool>,
    /// The keycard counts he may hold, a bit per count (bit `v` for `v` keycards).
    pub keycards: u32,
    /// Read his suit lengths fully (`PartnerView::read_lengths`).
    pub read_lengths: bool,
}

/// What the slam odds read of partner's hand: the table's view of his ranges
/// (`PartnerRanges`) and the whole of what is known (`HandRanges`, suit-indexed, with
/// the honour set his calls allow), which the trick counter samples from
/// (`tricks::odds`, docs/TRICK-COUNTER.md section 15). The table reads `p` alone, so
/// the honours reach the counter and nobody else.
#[derive(Debug, Clone)]
pub struct SlamRanges {
    pub p: PartnerRanges,
    pub hand: crate::grey::HandRanges,
}

impl PartnerRanges {
    /// The slam view's ranges from the suit-indexed ones (`grey::HandRanges`), with
    /// suit `x` as trump: `len` is `h.len[x]`, `side` the other three in suit order, `hcp`
    /// and `dp` as they are, `tp` is `h.tp[x]`, `q` the held (true) or denied (false) bit
    /// of x's queen, `keycards` the filter's mask when it is for trump x (else any count).
    pub fn from_hand(h: &crate::grey::HandRanges, x: usize, read_lengths: bool) -> PartnerRanges {
        let mut side = [(0, 13); 3];
        for (slot, s) in side.iter_mut().zip((0..4).filter(|&s| s != x)) {
            *slot = h.len[s];
        }
        let qbit = 1u16 << (4 * x + 2);
        let q = if h.honours.held & qbit != 0 {
            Some(true)
        } else if h.honours.denied & qbit != 0 {
            Some(false)
        } else {
            None
        };
        PartnerRanges {
            len: h.len[x],
            side,
            hcp: h.hcp,
            dp: h.dp,
            tp: h.tp[x],
            q,
            keycards: match h.honours.keycards {
                Some((t, mask)) if t == x => mask,
                _ => 0b11_1111,
            },
            read_lengths,
        }
    }
}

/// The table's view of partner (`view`), the same at the top of his ranges (`top`), and
/// the keycard weights over [unknown, none missing, one, two or more] (`kcw`).
#[derive(Debug, Clone, Copy)]
pub struct SlamView {
    pub view: PartnerView,
    pub top: PartnerView,
    pub kcw: [f64; 4],
}

/// Partner's ranges as Layer 1 reads them. A range the calls left open falls back on his
/// HCP (support and declarer points are at least HCP; shape adds a few); his side-suit
/// lengths go to the view as ranges; the keycard state is unknown until
/// his answers leave some counts out, then each count he may hold weighs by the keycard
/// table at the pair's HCP.
pub fn partner_view(mine: &Facts, trump: usize, p: &PartnerRanges) -> SlamView {
    let (hcp, len) = (p.hcp, p.len);
    let dp = (p.dp.0.max(hcp.0), p.dp.1.min(hcp.1 + 6));
    let tp = (p.tp.0.max(hcp.0), p.tp.1.min(hcp.1 + 8));
    let view = PartnerView {
        len,
        dp,
        tp,
        q: p.q,
        side: p.side,
        read_lengths: p.read_lengths,
        hcp,
    };
    let top = PartnerView {
        len,
        dp: (dp.1, dp.1),
        tp: (tp.1, tp.1),
        q: p.q,
        side: p.side,
        read_lengths: p.read_lengths,
        hcp: (hcp.1, hcp.1),
    };
    let m = mine.keycards(Some(trump));
    let possible: Vec<usize> = (0..=(5 - m).max(0) as usize).collect();
    let fits: Vec<usize> = possible
        .iter()
        .copied()
        .filter(|&v| p.keycards & (1 << v) != 0)
        .collect();
    let mut kcw = [1.0, 0.0, 0.0, 0.0];
    if !fits.is_empty() && fits.len() < possible.len() {
        kcw = [0.0; 4];
        for &v in &fits {
            let w =
                crate::keycards::share(m as usize, mine.hcp + hcp.0, mine.hcp + hcp.1, &[v], &fits)
                    .map_or(1.0, |p| f64::from(p) + 0.01);
            let missing = (5 - m - v as i32).clamp(0, 2) as usize;
            kcw[1 + missing] += w;
        }
    }
    SlamView { view, top, kcw }
}

/// Layer 1 from partner's ranges: the odds, and the odds at his top beside. `None` without
/// a table row.
pub fn odds_from(mine: &Facts, trump: usize, p: &PartnerRanges) -> Option<(Odds, Option<Odds>)> {
    let v = partner_view(mine, trump, p);
    let o = odds(mine, trump, &v.view, v.kcw)?;
    Some((o, odds(mine, trump, &v.top, v.kcw)))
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

    /// `tuning.slam.make` (docs/TRICK-COUNTER.md section 18): off is the odds untouched; the
    /// identity rates (0, 0, 100, 100) give the same chances back; the experts' rates lower a
    /// slam that is only just there and keep the order 11 >= 12 >= 13.
    #[test]
    fn make_rates_turn_margins_into_chances() {
        let o = Odds {
            p11: 0.9,
            p12: 0.6,
            p13: 0.2,
            n: 10,
            by_missing: [Missing {
                w: 1.0,
                p11: 0.9,
                p12: 0.6,
                p13: 0.2,
            }; 3],
        };
        let off = MakeRates::default();
        assert!(!off.played);
        assert_eq!(off.apply(&o).p12, o.p12);
        let id = MakeRates::identity().apply(&o);
        assert!((id.p11 - o.p11).abs() < 1e-12);
        assert!((id.p12 - o.p12).abs() < 1e-12);
        assert!((id.p13 - o.p13).abs() < 1e-12);
        let ex = MakeRates {
            played: true,
            ..MakeRates::default()
        };
        // A sure twelve and no more makes 84 in a hundred; a sure thirteen 97 as a small slam
        // and 84 as a grand.
        let (_, p12, _) = ex.played_chances(1.0, 1.0, 0.0);
        assert!((p12 - 0.84).abs() < 1e-12);
        let (_, p12, p13) = ex.played_chances(1.0, 1.0, 1.0);
        assert!((p12 - 0.97).abs() < 1e-12 && (p13 - 0.84).abs() < 1e-12);
        let a = ex.apply(&o);
        assert!(a.p11 >= a.p12 && a.p12 >= a.p13);
        assert!(a.p12 < o.p12 + 0.2 && a.p13 < o.p13 + 0.3);
        // One layout: twelve tricks double dummy for a small slam is 84 in a hundred.
        assert!((ex.at(12, 12) - 0.84).abs() < 1e-12);
        assert!((ex.at(11, 12) - 0.21).abs() < 1e-12);
        assert_eq!(ex.at(14, 12), 1.0);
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
    fn partner_view_reads_ranges_as_the_engine_did() {
        let me = Facts::new(&Hand::from_pbn("AKQ52.KQ5.A83.7").unwrap());
        // Open ranges: points fall back on HCP, no shortness class, keycards unknown.
        let open = PartnerRanges {
            len: (3, 4),
            side: [(0, 13); 3],
            hcp: (13, 15),
            dp: (0, 40),
            tp: (0, 40),
            q: None,
            keycards: 0b111111,
            read_lengths: false,
        };
        let v = partner_view(&me, 3, &open);
        assert_eq!(v.view.dp, (13, 21));
        assert_eq!(v.view.tp, (13, 23));
        assert_eq!(v.top.hcp, (15, 15));
        assert_eq!(v.top.tp, (23, 23));
        assert_eq!(shortness_classes(&v.view.side, false), vec![0, 1, 2]);
        assert_eq!(v.kcw, [1.0, 0.0, 0.0, 0.0]);
        // A singleton settled, and an answer of one or four keycards (I hold three).
        let answered = PartnerRanges {
            side: [(1, 1), (3, 5), (3, 5)],
            keycards: 0b10010,
            ..open
        };
        let v = partner_view(&me, 3, &answered);
        assert_eq!(shortness_classes(&v.view.side, false), vec![1]);
        assert_eq!(v.kcw[0], 0.0);
        assert!(v.kcw[2] > 0.0, "one keycard: one missing {:?}", v.kcw);
        // Four is impossible with my three, so only "one" counts.
        assert_eq!(v.kcw[1] + v.kcw[3], 0.0, "{:?}", v.kcw);
        assert!(odds_from(&me, 3, &answered).is_some());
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
            side: [(0, 13); 3],
            read_lengths: false,
            hcp: (13, 15),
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
            hcp: (13, 17),
            q: None,
            side: [(0, 13); 3],
            read_lengths: false,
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
            side: [(0, 0), (4, 6), (4, 6)],
            ..base
        };
        let none_view = PartnerView {
            side: [(2, 4), (4, 6), (4, 6)],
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

    #[test]
    fn lengths_read_fully_narrow_the_classes() {
        // Unsettled: no reading gives all three; read fully, only what the ranges allow.
        let no_void = [(1, 4), (2, 5), (3, 6)];
        assert_eq!(shortness_classes(&no_void, false), vec![0, 1, 2]);
        assert_eq!(shortness_classes(&no_void, true), vec![0, 1]);
        let short_somewhere = [(0, 1), (3, 5), (3, 5)];
        assert_eq!(shortness_classes(&short_somewhere, true), vec![1, 2]);
        assert_eq!(shortness_classes(&[(0, 13); 3], true), vec![0, 1, 2]);
        // Settled classes read the same either way.
        for side in [
            [(0, 0), (3, 6), (3, 6)],
            [(1, 1), (3, 6), (3, 6)],
            [(2, 4), (3, 6), (3, 6)],
        ] {
            assert_eq!(
                shortness_classes(&side, false),
                shortness_classes(&side, true)
            );
        }
        assert_eq!(
            shortness_points_range(&[(1, 1), (3, 3), (4, 4)], (4, 4)),
            (3, 3)
        );
        assert_eq!(
            shortness_points_range(&[(0, 2), (3, 3), (4, 4)], (4, 4)),
            (1, 4)
        );
        // With no length known, reading fully changes nothing.
        let me = Facts::new(&Hand::from_pbn("AKJ52.KQ5.A83.A7").unwrap());
        let base = PartnerView {
            len: (3, 4),
            dp: (11, 14),
            tp: (12, 16),
            hcp: (13, 17),
            q: None,
            side: [(0, 13); 3],
            read_lengths: false,
        };
        let a = odds(&me, 3, &base, [1.0, 0.0, 0.0, 0.0]).unwrap();
        let b = odds(
            &me,
            3,
            &PartnerView {
                read_lengths: true,
                ..base
            },
            [1.0, 0.0, 0.0, 0.0],
        )
        .unwrap();
        assert!((a.p12 - b.p12).abs() < 1e-12 && (a.p13 - b.p13).abs() < 1e-12);
    }
}

#[cfg(test)]
mod from_hand_tests {
    use super::*;
    use crate::grey::HandRanges;

    #[test]
    fn from_hand_reads_the_trump_suit() {
        let mut h = HandRanges::open();
        h.hcp = (12, 14);
        h.len = [(1, 1), (3, 3), (2, 2), (7, 7)];
        h.tp = [(0, 40), (0, 40), (0, 40), (13, 15)];
        h.honours.denied = 1 << (4 * 3 + 2);
        h.honours.keycards = Some((3, 0b10));
        let p = PartnerRanges::from_hand(&h, 3, true);
        assert_eq!(p.len, (7, 7));
        assert_eq!(p.side, [(1, 1), (3, 3), (2, 2)]);
        assert_eq!(
            (p.hcp, p.tp, p.q, p.keycards),
            ((12, 14), (13, 15), Some(false), 0b10)
        );
        assert!(p.read_lengths);
        let p = PartnerRanges::from_hand(&h, 2, false);
        assert_eq!((p.len, p.q, p.keycards), ((2, 2), None, 0b11_1111));
    }
}
