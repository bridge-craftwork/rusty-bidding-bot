//! The grey level: how much is known about one hidden hand (docs/PRIMITIVES.md
//! 8.1, JUDGMENT-TOOLS 1.1a, GREY-SPEC.md).
//!
//! A hidden seat X is seen from a viewer: a seat, or nobody (the public view).
//! The **bridge class** of a 13-card hand is its four suit lengths and which
//! of the unseen honours (A, K, Q, J of each suit) it holds; spot cards, the
//! ten included, are not told apart. A class is weighted by the real hands it
//! covers. The **grey** is the entropy of the classes the knowledge allows,
//! as a share of the entropy with nothing known: 100 nothing known, 0 the
//! class known. `shape` (the lengths) and `honours` (the placement given the
//! lengths) are its two parts, `H = H_shape + H(honours | shape)`, so
//! the total is their H0-weighted mean. `cards` is the older card-count
//! measure, `100 ln W / ln W0`.
//!
//! HCP, keycards, the trump queen and controls enter as constraints on the
//! same classes ([`HandRanges`]); nothing weights them separately.
//!
//! **Monotonicity.** Shannon entropy is not monotone under conditioning, so
//! the total can rise by a fraction of a point when a range narrows (the
//! probe: at most +0.17 in 790 random steps), and the parts can trade (learning
//! "balanced" lowers `shape` and can raise `honours` above 100 before
//! clamping). Only `cards` (a count of hands) never rises. The decision greys
//! ([`grey_q`]) are never monotone: learning that partner is at the top of his
//! range can make a decision harder.
//!
//! **Not done** (Rick 2026-12-15, GREY-SPEC.md section 8):
//! - uniform weights only: every hand consistent with the hard constraints
//!   counts the same; soft beliefs and silence inference never lower the grey;
//! - one seat at a time: the joint consistency of the three hidden hands is a
//!   later extension;
//! - known cards of X (played, dummy): `View` only removes cards from the pool;
//! - not applied as constraints: quarter points (tens are spots), free-form
//!   `shown` expressions, control-bid state (cued, denied).
//!
//! Nothing in `call`, `bid`, `rules_at` or `interpret` calls this module.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use serde::Serialize;

use crate::facts::{Facts, ACE, JACK, KING, QUEEN};
use crate::honours::{self, HonSet};
use crate::knowledge::{is_freak, SeatKnowledge, Tri};

/// An inclusive range, as in `slam::PartnerRanges`.
pub type R = (i32, i32);

/// What is known of one hidden hand, by suit (C D H S): the input of the grey
/// level (and, in Phase B, the source of `slam::PartnerRanges`).
#[derive(Debug, Clone)]
pub struct HandRanges {
    pub hcp: R,
    pub len: [R; 4],
    pub balanced: Option<bool>,
    pub freak: Option<bool>,
    /// Declarer points (HCP + one a card beyond four in each suit).
    pub dp: R,
    /// Support points with each suit as trump (HCP + shortness capped by the trumps).
    pub tp: [R; 4],
    pub honours: HonourFilter,
    /// Everything the seat has shown, to ask of a complete hand (`joint`): read by the trick
    /// counter's samplers (`tricks::deal`), not by the grey. `None` when the ranges hold it all.
    pub(crate) shown: Option<Arc<crate::joint::Shown>>,
}

/// What is known of the hand's honours. Bits: `4 * suit + rank`, ranks A 0,
/// K 1, Q 2, J 3.
#[derive(Debug, Clone, Default)]
pub struct HonourFilter {
    pub held: u16,
    pub denied: u16,
    /// (trump, a bit per keycard count he may hold), as `PartnerRanges::keycards`.
    pub keycards: Option<(usize, u32)>,
    /// Controls (A 2, K 1), all suits.
    pub controls: Option<R>,
    /// The engine's exact holdings of A K Q (`SeatKnowledge::honours`), when a
    /// call said something about honours.
    pub(crate) set: Option<Arc<HonSet>>,
    /// The same knowledge over all sixteen cards (A K Q J, `honours::card_bit` layout), with
    /// the cards the viewer holds taken out: what the trick counter's samplers read
    /// (`tricks::deal`). `None` when no call said anything about honours.
    pub(crate) full: Option<Arc<HonSet>>,
}

impl HandRanges {
    /// Nothing known: every range open.
    pub fn open() -> HandRanges {
        HandRanges {
            hcp: (0, 37),
            len: [(0, 13); 4],
            balanced: None,
            freak: None,
            dp: (0, 60),
            tp: [(0, 60); 4],
            honours: HonourFilter::default(),
            shown: None,
        }
    }
}

/// What the viewer sees: the cards that are not in the hidden hands, per suit,
/// in `Facts::ranks`' layout (bit r for rank value r, 2..=14).
#[derive(Debug, Clone, Copy, Default)]
pub struct View {
    pub seen: [u16; 4],
}

impl View {
    /// Nobody's cards are seen.
    pub fn public() -> View {
        View::default()
    }
    /// A seat's own hand.
    pub fn seat(me: &Facts) -> View {
        View { seen: me.ranks }
    }
}

/// The no-constraint entropies for a view. Compute it once per viewer and
/// reuse it: the unconstrained pass is the dearest one.
#[derive(Debug, Clone, Copy)]
pub struct Baseline {
    pub h: f64,
    pub h_shape: f64,
    pub h_hon: f64,
    pub ln_w: f64,
}

/// The whole-hand grey. `grey`, `shape`, `honours` and `cards` are 0..=100;
/// the `_f` values are unrounded and unclamped.
#[derive(Debug, Clone, Serialize)]
pub struct Grey {
    pub grey: i32,
    pub shape: i32,
    pub honours: i32,
    pub cards: i32,
    pub grey_f: f64,
    pub shape_f: f64,
    pub honours_f: f64,
    pub h: f64,
    pub h_shape: f64,
    pub h_hon: f64,
    pub ln_w: f64,
    /// Chance of each HCP total, 0..=37.
    pub hcp_hist: Vec<f64>,
    /// Chance of each length, per suit (C D H S), 0..=13.
    pub len_hist: [Vec<f64>; 4],
    /// Chance of holding each honour (bit `4 * suit + rank`, A K Q J).
    pub honour_p: [f64; 16],
}

/// A decision whose grey is asked (strain 0..=3 for C D H S, 4 for notrump).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Decision {
    /// The game decision as `we.game` cuts it (Rick 2026-12-15): `bid` when
    /// the combined count reaches `threshold` (`game_points`), `try` when it
    /// reaches `invite` (`invite_points`), `stop` below.
    Game {
        strain: usize,
        threshold: i32,
        invite: i32,
    },
    /// The combined count at least `threshold`, and second-round control of
    /// every side suit between us (notrump: the count only).
    SlamEntry { strain: usize, threshold: i32 },
    /// His keycards, the trump queen and his side kings.
    Grand { trump: usize },
    /// A mask of suits (bit s for suit s): does he stop each one I do not?
    Stoppers { suits: u8 },
}

/// The grey of one decision: the entropy of its quantity over the most it can
/// be from the viewer's seat. 0 means the quantity is known.
#[derive(Debug, Clone, Serialize)]
pub struct DecisionGrey {
    pub grey: i32,
    pub grey_f: f64,
    pub bits: f64,
    pub max_bits: f64,
    /// Every value of the quantity in a fixed order, with its chance.
    pub dist: Vec<(String, f64)>,
}

// ---------------------------------------------------------------------------
// Tables

const NL: usize = 560;

struct LenVec {
    l: [i32; 4],
    balanced: bool,
    freak: bool,
    /// Cards beyond four, summed.
    lp: i32,
    /// With each suit as trump: the shortness points of the other three,
    /// capped by the trumps.
    sh: [i32; 4],
}

fn short(l: i32) -> i32 {
    match l {
        0 => 5,
        1 => 3,
        2 => 1,
        _ => 0,
    }
}

fn lenvecs() -> &'static [LenVec] {
    static T: OnceLock<Vec<LenVec>> = OnceLock::new();
    T.get_or_init(|| {
        let mut v = Vec::with_capacity(NL);
        for c in 0..=13 {
            for d in 0..=13 - c {
                for h in 0..=13 - c - d {
                    let s = 13 - c - d - h;
                    let l = [c, d, h, s];
                    let mut sorted = l;
                    sorted.sort_by(|a, b| b.cmp(a));
                    v.push(LenVec {
                        l,
                        balanced: matches!(sorted, [4, 3, 3, 3] | [4, 4, 3, 2] | [5, 3, 3, 2]),
                        freak: is_freak(&l),
                        lp: l.iter().map(|x| (x - 4).max(0)).sum(),
                        sh: std::array::from_fn(|t| {
                            let side: i32 = (0..4).filter(|&j| j != t).map(|j| short(l[j])).sum();
                            side.min(l[t])
                        }),
                    });
                }
            }
        }
        debug_assert_eq!(v.len(), NL);
        v
    })
}

/// `COMB[n][k]` and `ln COMB[n][k]` for n, k <= 13 (0 when k > n).
fn comb_tables() -> &'static ([[f64; 14]; 14], [[f64; 14]; 14]) {
    static T: OnceLock<([[f64; 14]; 14], [[f64; 14]; 14])> = OnceLock::new();
    T.get_or_init(|| {
        let mut c = [[0.0f64; 14]; 14];
        for n in 0..14 {
            c[n][0] = 1.0;
            for k in 1..=n {
                c[n][k] = c[n - 1][k - 1] + if k < n { c[n - 1][k] } else { 0.0 };
            }
        }
        let mut l = [[0.0f64; 14]; 14];
        for n in 0..14 {
            for k in 0..14 {
                if c[n][k] > 0.0 {
                    l[n][k] = c[n][k].ln();
                }
            }
        }
        (c, l)
    })
}

// ---------------------------------------------------------------------------
// The view's pool

struct Prep {
    /// Unseen honours per suit: bit 0 A, 1 K, 2 Q, 3 J.
    unseen: [u8; 4],
    /// Unseen spots per suit (the ten is a spot).
    n: [usize; 4],
}

impl Prep {
    fn new(view: &View) -> Prep {
        let mut unseen = [0b1111u8; 4];
        let mut n = [9usize; 4];
        for s in 0..4 {
            for (bit, rank) in [(0, ACE), (1, KING), (2, QUEEN), (3, JACK)] {
                if view.seen[s] & (1 << rank) != 0 {
                    unseen[s] &= !(1 << bit);
                }
            }
            let spots = (2..=10).filter(|r| view.seen[s] & (1 << r) != 0).count();
            n[s] = 9 - spots;
        }
        Prep { unseen, n }
    }

    /// The unseen A, K, Q in HonSet's 12-bit layout (3 * suit + rank).
    fn unseen_akq(&self) -> u16 {
        (0..4).fold(0u16, |m, s| {
            m | (((self.unseen[s] & 0b111) as u16) << (3 * s))
        })
    }
}

/// HonSet's 12-bit layout to the 16-bit one (4 * suit + rank).
fn to16(a: u16) -> u16 {
    (0..4).fold(0u16, |m, s| m | (((a >> (3 * s)) & 0b111) << (4 * s)))
}

// ---------------------------------------------------------------------------
// The accumulation

/// Constraint tests that depend on the length vector and the HCP.
struct Cons {
    hcp: R,
    dp: R,
    dp_open: bool,
    tp: [R; 4],
    tp_open: [bool; 4],
}

impl Cons {
    fn new(h: &HandRanges) -> Cons {
        let open = |r: R| r.0 <= 0 && r.1 >= 40;
        Cons {
            hcp: h.hcp,
            dp: h.dp,
            dp_open: open(h.dp),
            tp: h.tp,
            tp_open: std::array::from_fn(|t| open(h.tp[t])),
        }
    }
    fn pass(&self, lv: &LenVec, hcp: i32) -> bool {
        if hcp < self.hcp.0 || hcp > self.hcp.1 {
            return false;
        }
        if !self.dp_open {
            let dp = hcp + lv.lp;
            if dp < self.dp.0 || dp > self.dp.1 {
                return false;
            }
        }
        for t in 0..4 {
            if !self.tp_open[t] {
                let tp = hcp + lv.sh[t];
                if tp < self.tp[t].0 || tp > self.tp[t].1 {
                    return false;
                }
            }
        }
        true
    }
}

/// A set of holdings of A, K and Q that look alike to every length vector:
/// the same per-suit counts, the same points and the same tag.
struct Group {
    q: u8,
    p: u8,
    tag: u32,
    m: f64,
    /// How many holdings of the group hold each A/K/Q (12-bit layout).
    bits: [f64; 12],
}

fn groups(prep: &Prep, hf: &HonourFilter, tagf: &dyn Fn(u16) -> u32) -> Vec<Group> {
    let unseen = prep.unseen_akq();
    let held = hf.held & 0x7777;
    let denied = hf.denied & 0x7777;
    let mut index: HashMap<(u8, u8, u32), usize> = HashMap::new();
    let mut out: Vec<Group> = Vec::new();
    let mut sub = unseen;
    loop {
        let a = sub;
        let m16 = to16(a);
        let ok = m16 & held == held
            && m16 & denied == 0
            && hf.keycards.is_none_or(|(t, mask)| {
                let kc = honours::keycards(m16, Some(t)) as u32;
                mask >> kc & 1 != 0
            })
            && hf.controls.is_none_or(|(lo, hi)| {
                let c = honours::controls(m16);
                c >= lo && c <= hi
            })
            && hf.set.as_ref().is_none_or(|s| s.contains(a));
        if ok {
            let q = (0..4).fold(0u8, |m, s| {
                m | ((((a >> (3 * s)) & 0b111).count_ones() as u8) << (2 * s))
            });
            let p = honours::points(m16) as u8;
            let tag = tagf(a);
            let i = *index.entry((q, p, tag)).or_insert_with(|| {
                out.push(Group {
                    q,
                    p,
                    tag,
                    m: 0.0,
                    bits: [0.0; 12],
                });
                out.len() - 1
            });
            let g = &mut out[i];
            g.m += 1.0;
            for (b, slot) in g.bits.iter_mut().enumerate() {
                if a >> b & 1 != 0 {
                    *slot += 1.0;
                }
            }
        }
        if sub == 0 {
            break;
        }
        sub = (sub - 1) & unseen;
    }
    out.sort_by_key(|g| g.q);
    out
}

/// One cell of the table for a length vector: the jack masks of one count
/// (or, in mask mode, one mask).
#[derive(Clone, Copy)]
struct Slot {
    jc: u8,
    mask: u8,
    /// Hands in the cell, per holding of A, K, Q of the group.
    w: f64,
    /// `w * ln w` summed over the cell's masks (each mask's own `ln N`).
    z: f64,
    /// The share of `w` with the jack of each suit.
    wj: [f64; 4],
}

/// What a decision reads of a cell.
struct Cell {
    li: usize,
    hcp: i32,
    tag: u32,
    jmask: u8,
}

struct Acc {
    w: f64,
    z: f64,
    wl: Vec<f64>,
    hcp_hist: [f64; 41],
    /// A, K, Q bits (12-bit layout) then jacks 12..16 by suit.
    honour: [f64; 16],
    q: Vec<f64>,
}

/// The core pass. `mask_mode` keeps the jack mask (for a decision that reads
/// a particular jack); otherwise jacks are told by their count.
fn accumulate(
    prep: &Prep,
    hand: &HandRanges,
    tagf: &dyn Fn(u16) -> u32,
    mask_mode: bool,
    nq: usize,
    qf: &mut dyn FnMut(&Cell) -> usize,
) -> Option<Acc> {
    let lvs = lenvecs();
    let (comb, lnc) = comb_tables();
    let cons = Cons::new(hand);
    let hf = &hand.honours;

    // Admissible length vectors.
    let adm: Vec<usize> = (0..NL)
        .filter(|&li| {
            let lv = &lvs[li];
            (0..4).all(|s| lv.l[s] >= hand.len[s].0 && lv.l[s] <= hand.len[s].1)
                && hand.balanced.is_none_or(|b| lv.balanced == b)
                && hand.freak.is_none_or(|f| lv.freak == f)
        })
        .collect();
    if adm.is_empty() {
        return None;
    }

    // Which jack states each suit allows.
    let mut allow_absent = [true; 4];
    let mut allow_present = [true; 4];
    for s in 0..4 {
        if hf.held >> (4 * s + 3) & 1 != 0 {
            allow_absent[s] = false;
        }
        if hf.denied >> (4 * s + 3) & 1 != 0 || prep.unseen[s] & 0b1000 == 0 {
            allow_present[s] = false;
        }
    }

    let gs = groups(prep, hf, tagf);
    let mut acc = Acc {
        w: 0.0,
        z: 0.0,
        wl: vec![0.0; NL],
        hcp_hist: [0.0; 41],
        honour: [0.0; 16],
        q: vec![0.0; nq],
    };

    let mut slots: Vec<Slot> = Vec::new();
    let mut ranges: Vec<(usize, usize, usize)> = Vec::new(); // (li, start, end)
    let mut gi = 0;
    while gi < gs.len() {
        let qv = gs[gi].q;
        let mut gj = gi;
        while gj < gs.len() && gs[gj].q == qv {
            gj += 1;
        }
        let group_slice = &gs[gi..gj];
        gi = gj;
        let q: [usize; 4] = std::array::from_fn(|s| ((qv >> (2 * s)) & 3) as usize);

        // The table for this per-suit count of A, K, Q.
        slots.clear();
        ranges.clear();
        for &li in &adm {
            let lv = &lvs[li];
            let mut w0 = [[0.0f64; 2]; 4];
            let mut l0 = [[0.0f64; 2]; 4];
            let mut feasible = true;
            for s in 0..4 {
                let k = lv.l[s] - q[s] as i32;
                if k < 0 {
                    feasible = false;
                    break;
                }
                let k = k as usize;
                if allow_absent[s] && k <= prep.n[s] {
                    w0[s][0] = comb[prep.n[s]][k];
                    l0[s][0] = lnc[prep.n[s]][k];
                }
                if allow_present[s] && k >= 1 && k - 1 <= prep.n[s] {
                    w0[s][1] = comb[prep.n[s]][k - 1];
                    l0[s][1] = lnc[prep.n[s]][k - 1];
                }
            }
            if !feasible {
                continue;
            }
            let start = slots.len();
            let mut by_count = [Slot {
                jc: 0,
                mask: 0,
                w: 0.0,
                z: 0.0,
                wj: [0.0; 4],
            }; 5];
            for (jc, c) in by_count.iter_mut().enumerate() {
                c.jc = jc as u8;
            }
            for mask in 0u8..16 {
                let mut w = 1.0;
                let mut lw = 0.0;
                for s in 0..4 {
                    let b = (mask >> s & 1) as usize;
                    w *= w0[s][b];
                    lw += l0[s][b];
                }
                if w == 0.0 {
                    continue;
                }
                let jc = mask.count_ones() as usize;
                if mask_mode {
                    slots.push(Slot {
                        jc: jc as u8,
                        mask,
                        w,
                        z: w * lw,
                        wj: std::array::from_fn(|s| if mask >> s & 1 != 0 { w } else { 0.0 }),
                    });
                } else {
                    let c = &mut by_count[jc];
                    c.w += w;
                    c.z += w * lw;
                    for s in 0..4 {
                        if mask >> s & 1 != 0 {
                            c.wj[s] += w;
                        }
                    }
                }
            }
            if !mask_mode {
                slots.extend(by_count.iter().filter(|c| c.w > 0.0));
            }
            if slots.len() > start {
                ranges.push((li, start, slots.len()));
            }
        }

        for g in group_slice {
            if (g.p as i32 + 4) < hand.hcp.0 || g.p as i32 > hand.hcp.1 {
                continue;
            }
            let (mut gw, mut gz) = (0.0f64, 0.0f64);
            for &(li, a, b) in &ranges {
                let lv = &lvs[li];
                for sl in &slots[a..b] {
                    let hcp = g.p as i32 + sl.jc as i32;
                    if !cons.pass(lv, hcp) {
                        continue;
                    }
                    gw += sl.w;
                    gz += sl.z;
                    let mw = g.m * sl.w;
                    acc.wl[li] += mw;
                    acc.hcp_hist[hcp as usize] += mw;
                    for s in 0..4 {
                        acc.honour[12 + s] += g.m * sl.wj[s];
                    }
                    if nq > 1 {
                        let v = qf(&Cell {
                            li,
                            hcp,
                            tag: g.tag,
                            jmask: sl.mask,
                        });
                        acc.q[v] += mw;
                    }
                }
            }
            if gw > 0.0 {
                acc.w += g.m * gw;
                acc.z += g.m * gz;
                for b in 0..12 {
                    acc.honour[b] += g.bits[b] * gw;
                }
            }
        }
    }
    if acc.w <= 0.0 {
        return None;
    }
    Some(acc)
}

/// Entropy of the class (nats) and of the lengths alone.
fn entropies(a: &Acc) -> (f64, f64) {
    let lw = a.w.ln();
    let h = (lw - a.z / a.w).max(0.0);
    let zl: f64 = a.wl.iter().filter(|&&x| x > 0.0).map(|&x| x * x.ln()).sum();
    let hs = (lw - zl / a.w).max(0.0);
    (h, hs)
}

/// The no-constraint entropies for a view.
pub fn baseline(view: &View) -> Baseline {
    let prep = Prep::new(view);
    let acc = accumulate(&prep, &HandRanges::open(), &|_| 0, false, 1, &mut |_| 0)
        .expect("no constraint always leaves a class");
    let (h, h_shape) = entropies(&acc);
    Baseline {
        h,
        h_shape,
        h_hon: h - h_shape,
        ln_w: acc.w.ln(),
    }
}

fn pct(x: f64, d: f64) -> (f64, i32) {
    if d <= 0.0 {
        return (0.0, 0);
    }
    let f = 100.0 * x / d;
    (f, f.round().clamp(0.0, 100.0) as i32)
}

/// The whole-hand grey; `None` when no class is consistent (a contradiction).
pub fn grey(view: &View, base: &Baseline, hand: &HandRanges) -> Option<Grey> {
    let prep = Prep::new(view);
    let acc = accumulate(&prep, hand, &|_| 0, false, 1, &mut |_| 0)?;
    let (h, h_shape) = entropies(&acc);
    let h_hon = h - h_shape;
    let (grey_f, grey) = pct(h, base.h);
    let (shape_f, shape) = pct(h_shape, base.h_shape);
    let (honours_f, honours) = pct(h_hon, base.h_hon);
    let (_, cards) = pct(acc.w.ln(), base.ln_w);

    let lvs = lenvecs();
    let mut len_hist: [Vec<f64>; 4] = std::array::from_fn(|_| vec![0.0; 14]);
    for (li, &w) in acc.wl.iter().enumerate() {
        if w > 0.0 {
            for s in 0..4 {
                len_hist[s][lvs[li].l[s] as usize] += w / acc.w;
            }
        }
    }
    let hcp_hist: Vec<f64> = acc.hcp_hist[..38].iter().map(|x| x / acc.w).collect();
    let mut honour_p = [0.0; 16];
    for s in 0..4 {
        for r in 0..3 {
            honour_p[4 * s + r] = acc.honour[3 * s + r] / acc.w;
        }
        honour_p[4 * s + 3] = acc.honour[12 + s] / acc.w;
    }
    Some(Grey {
        grey,
        shape,
        honours,
        cards,
        grey_f,
        shape_f,
        honours_f,
        h,
        h_shape,
        h_hon,
        ln_w: acc.w.ln(),
        hcp_hist,
        len_hist,
        honour_p,
    })
}

// ---------------------------------------------------------------------------
// Decisions

fn entropy_bits(p: &[f64]) -> f64 {
    p.iter()
        .filter(|&&x| x > 0.0)
        .map(|&x| -x * x.log2())
        .sum::<f64>()
        .max(0.0)
}

fn finish(dist: Vec<(String, f64)>, max_bits: f64) -> DecisionGrey {
    let p: Vec<f64> = dist.iter().map(|d| d.1).collect();
    let bits = entropy_bits(&p);
    let (grey_f, grey) = if max_bits <= 0.0 {
        (0.0, 0)
    } else {
        pct(bits, max_bits)
    };
    DecisionGrey {
        grey,
        grey_f,
        bits,
        max_bits,
        dist,
    }
}

const SUIT_SYMBOLS: [&str; 4] = ["♣", "♦", "♥", "♠"];

/// The grey of one decision of mine, against partner's hand `partner`, seen
/// from my seat. The thresholds are the caller's, so the function stays pure
/// (the engine passes `Valuation::game_points` / `slam`; the benchmark 33).
/// `None` when no class is consistent.
pub fn grey_q(me: &Facts, partner: &HandRanges, d: Decision) -> Option<DecisionGrey> {
    let view = View::seat(me);
    let prep = Prep::new(&view);
    let lvs = lenvecs();
    let mine = me;
    let zero = |_: u16| 0u32;

    // The combined count of Game and SlamEntry for a class.
    let count_for = |strain: usize| {
        let my_tp_x = |x: usize| {
            let side: i32 = (0..4).filter(|&s| s != x).map(|s| short(mine.len[s])).sum();
            mine.hcp + side.min(mine.len[x])
        };
        let (my_tp, my_dp) = if strain < 4 {
            (my_tp_x(strain), mine.hcp + mine.excess)
        } else {
            (0, 0)
        };
        move |li: usize, h: i32| -> i32 {
            if strain == 4 {
                return mine.hcp + h;
            }
            let lv = &lvs[li];
            if lv.l[strain] > mine.len[strain] {
                my_tp + h + lv.lp
            } else {
                my_dp + h + lv.sh[strain]
            }
        }
    };

    match d {
        Decision::Game {
            strain,
            threshold,
            invite,
        } => {
            let count = count_for(strain);
            let mut qf = |c: &Cell| {
                let n = count(c.li, c.hcp);
                if n >= threshold {
                    2
                } else if n >= invite {
                    1
                } else {
                    0
                }
            };
            let acc = accumulate(&prep, partner, &zero, false, 3, &mut qf)?;
            let dist = vec![
                ("stop".to_string(), acc.q[0] / acc.w),
                ("try".to_string(), acc.q[1] / acc.w),
                ("bid".to_string(), acc.q[2] / acc.w),
            ];
            // The values he can reach from my seat, counted from my cards
            // alone: his part is at least 0 and at most every unseen point
            // plus the most length or shortness points a hand can add (11).
            let unseen_hcp: i32 = (0..4)
                .map(|s| {
                    [(0, 4), (1, 3), (2, 2), (3, 1)]
                        .iter()
                        .filter(|(b, _)| prep.unseen[s] >> b & 1 != 0)
                        .map(|(_, v)| v)
                        .sum::<i32>()
                })
                .sum();
            let (mine_lo, mine_hi, extra) = if strain == 4 {
                (mine.hcp, mine.hcp, 0)
            } else {
                let side: i32 = (0..4)
                    .filter(|&s| s != strain)
                    .map(|s| short(mine.len[s]))
                    .sum();
                let tp = mine.hcp + side.min(mine.len[strain]);
                let dp = mine.hcp + mine.excess;
                (tp.min(dp), tp.max(dp), 11)
            };
            let hi = mine_hi + unseen_hcp.min(37) + extra;
            let possible = (mine_lo < invite) as u32
                + (mine_lo < threshold && hi >= invite && invite < threshold) as u32
                + (hi >= threshold) as u32;
            Some(finish(dist, (possible.max(1) as f64).log2()))
        }
        Decision::SlamEntry { strain, threshold } => {
            let count = count_for(strain);
            if strain == 4 {
                let mut qf = |c: &Cell| (count(c.li, c.hcp) >= threshold) as usize;
                let acc = accumulate(&prep, partner, &zero, false, 2, &mut qf)?;
                let dist = vec![
                    ("no slam".to_string(), acc.q[0] / acc.w),
                    ("slam".to_string(), acc.q[1] / acc.w),
                ];
                return Some(finish(dist, 1.0));
            }
            // His A or K per suit, as the tag.
            let tagf =
                |a: u16| (0..4).fold(0u32, |m, s| m | (((a >> (3 * s)) & 0b011 != 0) as u32) << s);
            let side: Vec<usize> = (0..4).filter(|&s| s != strain).collect();
            let mine_ctl: [bool; 4] =
                std::array::from_fn(|s| mine.has(s, ACE) || mine.has(s, KING) || mine.len[s] <= 1);
            let i_control_all = side.iter().all(|&s| mine_ctl[s]);
            let mut qf = |c: &Cell| {
                let strong = count(c.li, c.hcp) >= threshold;
                let lv = &lvs[c.li];
                let ctl = side
                    .iter()
                    .all(|&s| mine_ctl[s] || c.tag >> s & 1 != 0 || lv.l[s] <= 1);
                strong as usize | (ctl as usize) << 1
            };
            let acc = accumulate(&prep, partner, &tagf, false, 4, &mut qf)?;
            let names = ["no slam-ctl", "slam-ctl", "no slam+ctl", "slam+ctl"];
            let dist = names
                .iter()
                .enumerate()
                .map(|(i, n)| (n.to_string(), acc.q[i] / acc.w))
                .collect();
            Some(finish(dist, if i_control_all { 1.0 } else { 2.0 }))
        }
        Decision::Grand { trump } => {
            let trump = trump.min(3);
            let akq = prep.unseen_akq();
            let unseen_aces = (0..4).filter(|&s| akq >> (3 * s) & 1 != 0).count();
            let unseen_tk = (akq >> (3 * trump + 1) & 1) as usize;
            let k = unseen_aces + unseen_tk;
            let z = (akq >> (3 * trump + 2) & 1) as usize;
            let m = (0..4)
                .filter(|&s| s != trump && akq >> (3 * s + 1) & 1 != 0)
                .count();
            let tagf = |a: u16| {
                let kc = honours::keycards(to16(a), Some(trump)) as u32;
                let qn = (a >> (3 * trump + 2) & 1) as u32;
                let sk = (0..4)
                    .filter(|&s| s != trump && a >> (3 * s + 1) & 1 != 0)
                    .count() as u32;
                kc | qn << 3 | sk << 4
            };
            let nq = (k + 1) * (z + 1) * (m + 1);
            let idx = |kc: usize, q: usize, sk: usize| (kc * (z + 1) + q) * (m + 1) + sk;
            let mut qf = |c: &Cell| {
                idx(
                    (c.tag & 7) as usize,
                    (c.tag >> 3 & 1) as usize,
                    (c.tag >> 4) as usize,
                )
            };
            let acc = accumulate(&prep, partner, &tagf, false, nq, &mut qf)?;
            let mut dist = Vec::with_capacity(nq);
            for kc in 0..=k {
                for q in 0..=z {
                    for sk in 0..=m {
                        dist.push((
                            format!("kc={} q={} k={}", kc, if q == 1 { "y" } else { "n" }, sk),
                            acc.q[idx(kc, q, sk)] / acc.w,
                        ));
                    }
                }
            }
            Some(finish(dist, (nq as f64).log2()))
        }
        Decision::Stoppers { suits } => {
            let open: Vec<usize> = (0..4)
                .filter(|&s| suits >> s & 1 != 0 && !mine.stop(s))
                .collect();
            let kk = open.len();
            // The highest of A K Q he holds in each open suit: 0 none, 1 Q, 2 K, 3 A.
            let tagf = |a: u16| {
                open.iter().enumerate().fold(0u32, |m, (i, &s)| {
                    let top = if a >> (3 * s) & 1 != 0 {
                        3
                    } else if a >> (3 * s + 1) & 1 != 0 {
                        2
                    } else if a >> (3 * s + 2) & 1 != 0 {
                        1
                    } else {
                        0
                    };
                    m | top << (2 * i)
                })
            };
            let mut qf = |c: &Cell| {
                let lv = &lvs[c.li];
                open.iter().enumerate().fold(0usize, |m, (i, &s)| {
                    let l = lv.l[s];
                    let top = c.tag >> (2 * i) & 3;
                    let stop = top == 3
                        || (top == 2 && l >= 2)
                        || (top == 1 && l >= 3)
                        || (c.jmask >> s & 1 != 0 && l >= 4);
                    m | (stop as usize) << i
                })
            };
            let nq = 1usize << kk;
            let acc = accumulate(&prep, partner, &tagf, true, nq.max(2), &mut qf)?;
            let mut dist = Vec::with_capacity(nq);
            for v in 0..nq {
                let label = if kk == 0 {
                    "all stopped".to_string()
                } else {
                    open.iter()
                        .enumerate()
                        .map(|(i, &s)| {
                            format!(
                                "{} {}",
                                SUIT_SYMBOLS[s],
                                if v >> i & 1 != 0 { "stop" } else { "open" }
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(" ")
                };
                dist.push((label, acc.q[v] / acc.w));
            }
            Some(finish(dist, kk as f64))
        }
    }
}

// ---------------------------------------------------------------------------
// From the engine's knowledge

/// A seat's knowledge as the grey's ranges, seen by `view` (the viewer's A, K
/// and Q are taken out of the honour set). Read by the review log
/// (`review_grey.rs`); the decider may read it later.
pub(crate) fn from_knowledge(k: &SeatKnowledge, view: &View) -> HandRanges {
    let r = |x: crate::knowledge::Range| (x.lo, x.hi);
    let tri = |t: Tri| match t {
        Tri::True => Some(true),
        Tri::False => Some(false),
        Tri::Unknown => None,
    };
    let set = k.hon.as_ref().map(|_| {
        let mut others = 0u16;
        for s in 0..4 {
            for (rank, value) in [(0, ACE), (1, KING), (2, QUEEN), (3, JACK)] {
                if view.seen[s] & (1 << value) != 0 {
                    others |= honours::card_bit(s, rank);
                }
            }
        }
        Arc::new(k.honours(others).project_akq())
    });
    HandRanges {
        hcp: r(k.hcp),
        len: std::array::from_fn(|s| r(k.len[s])),
        balanced: tri(k.balanced),
        freak: tri(k.freak),
        dp: r(k.dp),
        tp: std::array::from_fn(|s| r(k.tp[s])),
        honours: HonourFilter {
            set,
            ..HonourFilter::default()
        },
        shown: None,
    }
}

// ---------------------------------------------------------------------------
// Tests

#[cfg(test)]
mod tests {
    use super::*;
    use bridge_types::Hand;

    const E9: f64 = 1e-9;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} vs {b} (tol {tol})");
    }

    /// The cards of a "S.H.D.C" hand as a view (T counts as a spot).
    fn view_of(pbn: &str) -> View {
        let mut v = View::default();
        for (part, s) in pbn.split('.').zip([3usize, 2, 1, 0]) {
            for ch in part.chars() {
                let r = match ch {
                    'A' => 14,
                    'K' => 13,
                    'Q' => 12,
                    'J' => 11,
                    'T' => 10,
                    d => d.to_digit(10).unwrap(),
                };
                v.seen[s] |= 1 << r;
            }
        }
        v
    }

    fn facts_of(pbn: &str) -> Facts {
        Facts::new(&Hand::from_pbn(pbn).unwrap())
    }

    /// Honour bits (4 * suit + rank) of the cards of a hand.
    fn bits_of(pbn: &str, ranks: &[u32]) -> u16 {
        let v = view_of(pbn);
        let mut m = 0u16;
        for s in 0..4 {
            for (i, r) in [14u32, 13, 12, 11].iter().enumerate() {
                if ranks.contains(&(*r)) && v.seen[s] & (1 << r) != 0 {
                    m |= 1 << (4 * s + i);
                }
            }
        }
        m
    }

    fn lens(c: R, d: R, h: R, s: R) -> [R; 4] {
        [c, d, h, s]
    }

    #[test]
    fn nothing_known_is_a_hundred() {
        for (view, w0) in [
            (View::public(), 635_013_559_600f64),
            (view_of("K832.AQ3.A5.AKT8"), 8_122_425_444f64),
        ] {
            let b = baseline(&view);
            let g = grey(&view, &b, &HandRanges::open()).unwrap();
            assert_eq!((g.grey, g.shape, g.honours, g.cards), (100, 100, 100, 100));
            close(g.ln_w, w0.ln(), 1e-9);
            close(b.ln_w, w0.ln(), 1e-9);
        }
    }

    #[test]
    fn public_baseline() {
        let b = baseline(&View::public());
        // The prototype (proto.py) at full precision.
        close(b.h, 13.295124328804462, E9);
        close(b.h_shape, 4.909015003620752, E9);
        close(b.h_hon, 8.38610932518371, E9);
        // H0_shape by an independent loop: -sum p ln p, p = prod C(13,l) / C(52,13).
        let c13 = [
            1.0, 13.0, 78.0, 286.0, 715.0, 1287.0, 1716.0, 1716.0, 1287.0, 715.0, 286.0, 78.0,
            13.0, 1.0,
        ];
        let mut h = 0.0;
        for c in 0..=13usize {
            for d in 0..=13 - c {
                for hh in 0..=13 - c - d {
                    let s = 13 - c - d - hh;
                    let p = c13[c] * c13[d] * c13[hh] * c13[s] / 635_013_559_600f64;
                    h -= p * p.ln();
                }
            }
        }
        close(b.h_shape, h, 1e-9);
        close(h, 4.909015, 1e-5);
    }

    #[test]
    fn one_jack_unknown() {
        let v = View::public();
        let b = baseline(&v);
        let mut hr = HandRanges::open();
        hr.len = lens((3, 3), (3, 3), (3, 3), (4, 4));
        hr.honours.denied = 0xFFFF & !(1 << (4 * 3 + 3));
        let g = grey(&v, &b, &hr).unwrap();
        let by_hand = -(0.4f64 * 0.4f64.ln() + 0.6 * 0.6f64.ln());
        close(g.h, by_hand, 1e-12);
        close(g.h, 0.673012, 1e-6);
        assert_eq!((g.grey, g.shape, g.honours), (5, 0, 8));
        close(g.honour_p[4 * 3 + 3], 0.4, 1e-12);
        close(g.grey_f, 5.062093819996453, E9);
        close(g.honours_f, 8.025314730731969, E9);
        // The jack is forced.
        hr.hcp = (1, 1);
        let g = grey(&v, &b, &hr).unwrap();
        assert_eq!(g.grey, 0);
        close(g.honour_p[4 * 3 + 3], 1.0, 1e-12);
    }

    #[test]
    fn everything_known_is_zero() {
        let v = view_of("K832.AQ3.A5.AKT8");
        let b = baseline(&v);
        let mut hr = HandRanges::open();
        hr.len = lens((1, 1), (4, 4), (3, 3), (5, 5));
        let north = "AQ975.KJ2.KQ84.6";
        let all = [14u32, 13, 12, 11];
        let held = bits_of(north, &all);
        let mine = bits_of("K832.AQ3.A5.AKT8", &all);
        hr.honours.held = held;
        hr.honours.denied = !(held | mine);
        let g = grey(&v, &b, &hr).unwrap();
        assert_eq!((g.grey, g.shape, g.honours), (0, 0, 0));
        assert!(g.cards > 0);
        close(g.grey_f, 0.0, 1e-9);
    }

    #[test]
    fn grand_queen_open() {
        let me = facts_of("J32.J32.J32.J5432");
        let v = View::seat(&me);
        let b = baseline(&v);
        close(b.h, 11.800267480239432, E9);
        close(b.h_shape, 4.723107798579843, E9);
        close(b.h_hon, 7.077159681659589, E9);
        close(b.ln_w, 5_414_950_296f64.ln(), 1e-9);
        let mut hr = HandRanges::open();
        hr.len = lens((3, 3), (3, 3), (3, 3), (4, 4));
        let held = (1u16 << (4 * 3)) | (1 << (4 * 3 + 1));
        let mut denied = 0u16;
        for s in 0..4 {
            for r in 0..3 {
                let bit = 1u16 << (4 * s + r);
                if held & bit == 0 && !(s == 3 && r == 2) {
                    denied |= bit;
                }
            }
        }
        hr.honours.held = held;
        hr.honours.denied = denied;
        let g = grey(&v, &b, &hr).unwrap();
        close(g.h, 0.5623351446188103, E9);
        close(g.grey_f, 4.765444050827569, E9);
        close(g.honours_f, 7.945774433719476, E9);
        assert_eq!((g.grey, g.shape, g.honours), (5, 0, 8));
        close(g.honour_p[4 * 3 + 2], 0.25, 1e-12);

        let d = grey_q(&me, &hr, Decision::Grand { trump: 3 }).unwrap();
        close(d.bits, 0.8112781244591328, 1e-9);
        close(d.max_bits, 48f64.log2(), 1e-12);
        assert_eq!(d.grey, 15);
        assert_eq!(d.dist.len(), 48);
        close(d.dist.iter().map(|x| x.1).sum::<f64>(), 1.0, 1e-12);
        let q_yes = d.dist.iter().find(|(n, _)| n == "kc=2 q=y k=0").unwrap().1;
        close(q_yes, 0.25, 1e-12);
    }

    /// The doc example (JUDGMENT-TOOLS 1.1a), South's view. Reference values
    /// from proto.py.
    #[test]
    fn doc_example_south_view() {
        let south = "K832.AQ3.A5.AKT8";
        let north = "AQ975.KJ2.KQ84.6";
        let v = view_of(south);
        let b = baseline(&v);
        close(b.h, 10.622928436666559, E9);
        close(b.h_shape, 4.743231019637822, E9);
        close(b.h_hon, 5.879697417028737, E9);

        let mut hr = HandRanges::open();
        hr.hcp = (10, 20);
        hr.len = lens((0, 4), (0, 5), (0, 5), (5, 13));
        let g = grey(&v, &b, &hr).unwrap();
        assert_eq!((g.grey, g.shape, g.honours), (80, 72, 86));
        close(g.grey_f, 80.02380221390433, E9);
        close(g.shape_f, 72.2102713514493, E9);
        close(g.honours_f, 86.3270826943517, E9);
        close(g.h, 8.500871241482646, E9);
        close(g.ln_w, 222_630_344f64.ln(), 1e-9);

        hr.len = lens((0, 1), (0, 5), (0, 5), (5, 13));
        let g = grey(&v, &b, &hr).unwrap();
        assert_eq!((g.grey, g.shape, g.honours), (70, 54, 82));
        close(g.grey_f, 69.5051877307388, E9);
        close(g.shape_f, 53.5250751643708, E9);
        close(g.honours_f, 82.3965595558564, E9);

        let mut hr = HandRanges::open();
        hr.len = lens((1, 1), (4, 4), (3, 3), (5, 5));
        let akq = [14u32, 13, 12];
        let held = bits_of(north, &akq);
        let mine = bits_of(south, &akq);
        hr.honours.held = held;
        hr.honours.denied = 0x7777 & !(held | mine);
        let g = grey(&v, &b, &hr).unwrap();
        assert_eq!((g.grey, g.shape, g.honours), (20, 0, 36));
        close(g.grey_f, 19.94827204858004, E9);
        close(g.honours_f, 36.040811520928315, E9);
        close(g.ln_w, 362_880f64.ln(), 1e-9);

        let all = [14u32, 13, 12, 11];
        let held = bits_of(north, &all);
        let mine = bits_of(south, &all);
        hr.honours.held = held;
        hr.honours.denied = 0xFFFF & !(held | mine);
        let g = grey(&v, &b, &hr).unwrap();
        assert_eq!((g.grey, g.shape, g.honours), (0, 0, 0));
        close(g.ln_w, 31_360f64.ln(), 1e-9);
    }

    #[test]
    fn honset_path_matches_filter_path() {
        let v = view_of("K832.AQ3.A5.AKT8");
        let b = baseline(&v);
        let mut by_filter = HandRanges::open();
        by_filter.honours.keycards = Some((3, 0b10010));
        let mut by_set = HandRanges::open();
        by_set.honours.set = Some(Arc::new(
            HonSet::from_fn(|h| matches!(honours::keycards(h, Some(3)), 1 | 4)).project_akq(),
        ));
        let a = grey(&v, &b, &by_filter).unwrap();
        let c = grey(&v, &b, &by_set).unwrap();
        assert_eq!(a.grey_f, c.grey_f);
        assert_eq!(a.h, c.h);
        assert_eq!(a.ln_w, c.ln_w);
        assert!(a.grey < 100);
    }

    #[test]
    fn from_knowledge_default() {
        let k = SeatKnowledge::default();
        for v in [View::public(), view_of("K832.AQ3.A5.AKT8")] {
            let b = baseline(&v);
            let g = grey(&v, &b, &from_knowledge(&k, &v)).unwrap();
            assert_eq!((g.grey, g.shape, g.honours, g.cards), (100, 100, 100, 100));
        }
    }

    #[test]
    fn decision_known_is_zero() {
        // Every mask suit stopped by me: nothing to ask.
        let me = facts_of("AK5.KQ4.AQ3.K432");
        let d = grey_q(
            &me,
            &HandRanges::open(),
            Decision::Stoppers { suits: 0b1111 },
        )
        .unwrap();
        assert_eq!((d.grey, d.max_bits), (0, 0.0));
        // A game decision with partner's HCP and lengths exact, far over.
        let me = facts_of("AK5.KQ4.AQ3.K432");
        let mut hr = HandRanges::open();
        hr.hcp = (15, 15);
        hr.len = lens((3, 3), (3, 3), (3, 3), (4, 4));
        let d = grey_q(
            &me,
            &hr,
            Decision::Game {
                strain: 4,
                threshold: 25,
                invite: 23,
            },
        )
        .unwrap();
        assert_eq!(d.grey, 0);
        close(d.dist[2].1, 1.0, 1e-12);
        // And a coin flip is a hundred.
        let mut hr = HandRanges::open();
        hr.hcp = (0, 37);
        let d = grey_q(
            &me,
            &hr,
            Decision::Game {
                strain: 4,
                threshold: 25,
                invite: 23,
            },
        )
        .unwrap();
        assert!(d.grey > 0);
    }

    /// The game decision is three-valued (stop / try / bid, the `we.game`
    /// cuts): reference values from `proto.py game3` (GREY-SPEC.md).
    #[test]
    fn game_is_stop_try_bid() {
        let me = facts_of("AK5.KQ4.AQ3.K432"); // 21 HCP
        let d = Decision::Game {
            strain: 4,
            threshold: 25,
            invite: 23,
        };
        let mut hr = HandRanges::open();
        hr.hcp = (0, 6);
        let g = grey_q(&me, &hr, d).unwrap();
        assert_eq!(
            g.dist.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
            ["stop", "try", "bid"]
        );
        close(g.dist[0].1, 0.10666012881702346, 1e-9);
        close(g.dist[1].1, 0.26209521278180153, 1e-9);
        close(g.dist[2].1, 0.6312446584011749, 1e-9);
        close(g.bits, 1.2696961753649065, 1e-9);
        close(g.max_bits, 3f64.log2(), 1e-12);
        assert_eq!(g.grey, 80);
        let g = grey_q(&me, &HandRanges::open(), d).unwrap();
        close(g.dist[2].1, 0.8017618387387687, 1e-9);
        assert_eq!(g.grey, 56);
        // 23 HCP is already an invite: "stop" cannot happen, two values.
        let big = facts_of("AK5.AKQ.A43.K432");
        let g = grey_q(&big, &HandRanges::open(), d).unwrap();
        close(g.max_bits, 1.0, 1e-12);
    }

    #[test]
    fn stoppers_and_slam_entry_run() {
        let me = facts_of("AK5.432.AQ3.K432");
        let mut hr = HandRanges::open();
        hr.hcp = (8, 12);
        let d = grey_q(&me, &hr, Decision::Stoppers { suits: 0b0100 }).unwrap();
        assert_eq!(d.dist.len(), 2);
        close(d.dist.iter().map(|x| x.1).sum::<f64>(), 1.0, 1e-12);
        assert!(d.grey > 0 && d.grey <= 100);
        let d = grey_q(
            &me,
            &hr,
            Decision::SlamEntry {
                strain: 3,
                threshold: 33,
            },
        )
        .unwrap();
        assert_eq!(d.dist.len(), 4);
        close(d.dist.iter().map(|x| x.1).sum::<f64>(), 1.0, 1e-12);
    }

    #[test]
    fn contradiction_is_none() {
        let v = View::public();
        let b = baseline(&v);
        let mut hr = HandRanges::open();
        hr.hcp = (30, 37);
        for s in 0..4 {
            hr.honours.denied |= 0b11 << (4 * s);
        }
        assert!(grey(&v, &b, &hr).is_none());
    }

    // ---- Property tests -------------------------------------------------

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
        fn range(&mut self, lo: i32, hi: i32) -> i32 {
            lo + self.below((hi - lo + 1) as u64) as i32
        }
    }

    fn random_view(rng: &mut Rng) -> View {
        let mut deck: Vec<(usize, u32)> = (0..4)
            .flat_map(|s| (2..=14u32).map(move |r| (s, r)))
            .collect();
        for i in (1..deck.len()).rev() {
            deck.swap(i, rng.below(i as u64 + 1) as usize);
        }
        let mut v = View::default();
        for &(s, r) in &deck[..13] {
            v.seen[s] |= 1 << r;
        }
        v
    }

    /// Narrow one thing a little: the steps of `mono.py`.
    fn narrow(rng: &mut Rng, h: &mut HandRanges) {
        match rng.below(6) {
            0 => {
                let w = rng.range(1, 4);
                h.hcp.1 = h.hcp.1.saturating_sub(w).max(h.hcp.0);
            }
            1 => {
                let w = rng.range(1, 4);
                h.hcp.0 = (h.hcp.0 + w).min(h.hcp.1);
            }
            2 | 3 => {
                let s = rng.below(4) as usize;
                let (lo, hi) = h.len[s];
                if rng.below(2) == 0 {
                    h.len[s].0 = (lo + rng.range(1, 3)).min(hi);
                } else {
                    h.len[s].1 = (hi - rng.range(1, 4)).max(lo);
                }
            }
            4 => {
                if h.balanced.is_none() {
                    h.balanced = Some(rng.below(2) == 0);
                }
            }
            _ => {
                let b = rng.below(16);
                if rng.below(2) == 0 {
                    h.honours.held |= 1 << b;
                } else {
                    h.honours.denied |= 1 << b;
                }
            }
        }
    }

    #[test]
    fn narrowing_never_raises_the_total() {
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        let (mut steps, mut worst) = (0, 0.0f64);
        for _ in 0..300 {
            let v = random_view(&mut rng);
            let b = baseline(&v);
            let mut hr = HandRanges::open();
            let mut prev = grey(&v, &b, &hr).unwrap();
            for _ in 0..7 {
                let mut next = hr.clone();
                narrow(&mut rng, &mut next);
                let Some(g) = grey(&v, &b, &next) else { break };
                steps += 1;
                worst = worst.max(g.grey_f - prev.grey_f);
                assert!(
                    g.grey_f - prev.grey_f <= 0.5,
                    "total rose {} -> {}",
                    prev.grey_f,
                    g.grey_f
                );
                assert!(g.grey - prev.grey <= 1, "integer total rose");
                assert!(g.cards <= prev.cards, "cards rose");
                assert!(g.ln_w <= prev.ln_w + 1e-9, "ln_w rose");
                hr = next;
                prev = g;
            }
        }
        eprintln!("narrowing: {steps} steps, largest rise {worst:.3}");
        assert!(steps > 1000);
    }

    #[test]
    fn natural_chains_never_raise() {
        // The doc example's four steps.
        let south = "K832.AQ3.A5.AKT8";
        let north = "AQ975.KJ2.KQ84.6";
        let v = view_of(south);
        let b = baseline(&v);
        let mut chain: Vec<HandRanges> = Vec::new();
        let mut hr = HandRanges::open();
        hr.hcp = (10, 20);
        hr.len = lens((0, 4), (0, 5), (0, 5), (5, 13));
        chain.push(hr.clone());
        hr.len[0] = (0, 1);
        chain.push(hr.clone());
        let mut hr = HandRanges::open();
        hr.len = lens((1, 1), (4, 4), (3, 3), (5, 5));
        let akq = [14u32, 13, 12];
        let held = bits_of(north, &akq);
        hr.honours.held = held;
        hr.honours.denied = 0x7777 & !(held | bits_of(south, &akq));
        chain.push(hr.clone());
        let all = [14u32, 13, 12, 11];
        let held = bits_of(north, &all);
        hr.honours.held = held;
        hr.honours.denied = 0xFFFF & !(held | bits_of(south, &all));
        chain.push(hr);
        let mut prev = 101;
        for h in &chain {
            let g = grey(&v, &b, h).unwrap().grey;
            assert!(g <= prev, "{g} after {prev}");
            prev = g;
        }

        // A keycard chain: nothing, keycards {1, 4}, {1}, then the queen held.
        let v = view_of("K832.AQ3.A5.AKT8");
        let b = baseline(&v);
        let mut hr = HandRanges::open();
        let mut prev = 101;
        let mut step = |hr: &HandRanges| {
            let g = grey(&v, &b, hr).unwrap().grey;
            assert!(g <= prev, "{g} after {prev}");
            prev = g;
        };
        step(&hr);
        hr.honours.keycards = Some((3, 0b10010));
        step(&hr);
        hr.honours.keycards = Some((3, 0b00010));
        step(&hr);
        hr.honours.held |= 1 << (4 * 3 + 2);
        step(&hr);
    }

    #[test]
    fn fast_and_mask_paths_agree() {
        // The same class distribution whether jacks are counted or kept as masks.
        let me = facts_of("K832.AQ3.A5.AKT8");
        let prep = Prep::new(&View::seat(&me));
        let mut hr = HandRanges::open();
        hr.hcp = (8, 14);
        hr.len = lens((0, 4), (0, 5), (0, 5), (3, 13));
        hr.honours.denied = 1 << 3; // the club jack
        let a = accumulate(&prep, &hr, &|_| 0, false, 1, &mut |_| 0).unwrap();
        let b = accumulate(&prep, &hr, &|_| 0, true, 1, &mut |_| 0).unwrap();
        close(a.w, b.w, a.w * 1e-12);
        close(a.z, b.z, a.z.abs() * 1e-12);
        for s in 0..16 {
            close(a.honour[s], b.honour[s], a.w * 1e-12);
        }
    }

    /// Prints the timings of the budget in GREY-SPEC section 4.5. Run with
    /// `cpu-gate.sh -c 4 ./dev-build.sh test -p rbb-engine --release -- --ignored grey_timings --nocapture`.
    #[test]
    #[ignore]
    fn grey_timings() {
        use std::time::Instant;
        let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
        let me = facts_of("K832.AQ3.A5.AKT8");
        let seat = View::seat(&me);
        let t = Instant::now();
        let bs = baseline(&seat);
        eprintln!("baseline seat view    {:7.2} ms", ms(t));
        let t = Instant::now();
        let bp = baseline(&View::public());
        eprintln!("baseline public view  {:7.2} ms", ms(t));

        let mut band = HandRanges::open();
        band.hcp = (10, 20);
        band.len = lens((0, 4), (0, 5), (0, 5), (5, 13));
        let mut relay = HandRanges::open();
        relay.len = lens((1, 1), (4, 4), (3, 3), (5, 5));
        let akq = [14u32, 13, 12];
        let north = "AQ975.KJ2.KQ84.6";
        relay.honours.held = bits_of(north, &akq);
        relay.honours.denied = 0x7777 & !(relay.honours.held | bits_of("K832.AQ3.A5.AKT8", &akq));
        let mut kc = HandRanges::open();
        kc.hcp = (10, 14);
        kc.honours.keycards = Some((3, 0b10010));
        for (name, hr) in [
            ("1S band", &band),
            ("relay end", &relay),
            ("keycards {1,4}", &kc),
            ("open", &HandRanges::open()),
        ] {
            let t = Instant::now();
            let g = grey(&seat, &bs, hr).unwrap();
            eprintln!("grey  {name:15} {:7.2} ms  (grey {})", ms(t), g.grey);
        }
        let t = Instant::now();
        let g = grey(&View::public(), &bp, &HandRanges::open()).unwrap();
        eprintln!("grey  public open     {:7.2} ms  (grey {})", ms(t), g.grey);
        for (name, hr) in [
            ("band", &band),
            ("keycards", &kc),
            ("open", &HandRanges::open()),
        ] {
            for d in [
                Decision::Game {
                    strain: 3,
                    threshold: 26,
                    invite: 23,
                },
                Decision::SlamEntry {
                    strain: 3,
                    threshold: 33,
                },
                Decision::Grand { trump: 3 },
                Decision::Stoppers { suits: 0b0011 },
            ] {
                let t = Instant::now();
                let g = grey_q(&me, hr, d).unwrap();
                eprintln!("grey_q {name:9} {d:?} {:7.2} ms (grey {})", ms(t), g.grey);
            }
        }
    }
}
