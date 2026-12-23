//! What is known about a hand: ranges for HCP and suit lengths, whether it
//! is balanced, and the resolved constraints it has shown.
//!
//! Narrowing is interval reasoning. It is sound (never excludes a hand that
//! satisfies the constraints) but not complete: a disjunction narrows to the
//! hull of its branches, and terms other than HCP, suit lengths, balance and
//! the point counts are kept in `constraints` without narrowing. What the
//! hull and pairwise suit relations lose through the deck (1♣ shows `C>D |
//! (C=3, D=3)` and no major above four: three or more clubs, though no
//! branch says so) comes back by shaving the suit lengths (`shave`).
//!
//! The point counts are tied to the HCP and the suit lengths both ways
//! (`Bounds::bridge`): length points are bounded by the known lengths and
//! the deck (a suit known 6-8 gives 2-4), shortness likewise, so a call
//! showing 12+ total points with a known suit raises the HCP floor, and a
//! known HCP floor raises the points.

use std::sync::Arc;

use bidspec::ast::{CmpOp, Expr};
use serde::Serialize;

use crate::facts::{Facts, Valuation};
use crate::honours::{self, HonSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct Range {
    pub lo: i32,
    pub hi: i32,
}

impl Range {
    pub const fn new(lo: i32, hi: i32) -> Range {
        Range { lo, hi }
    }
    pub const fn point(v: i32) -> Range {
        Range { lo: v, hi: v }
    }
    pub fn is_empty(&self) -> bool {
        self.lo > self.hi
    }
    pub fn intersect(&self, o: Range) -> Range {
        Range::new(self.lo.max(o.lo), self.hi.min(o.hi))
    }
    pub fn hull(&self, o: Range) -> Range {
        if self.is_empty() {
            return o;
        }
        if o.is_empty() {
            return *self;
        }
        Range::new(self.lo.min(o.lo), self.hi.max(o.hi))
    }
    pub fn as_point(&self) -> Option<i32> {
        (self.lo == self.hi).then_some(self.lo)
    }
}

impl std::fmt::Display for Range {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.lo == self.hi {
            write!(f, "{}", self.lo)
        } else {
            write!(f, "{}-{}", self.lo, self.hi)
        }
    }
}

/// Three-valued truth: known true, known false, or not known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum Tri {
    True,
    False,
    Unknown,
}

impl Tri {
    pub fn from_bool(b: bool) -> Tri {
        if b {
            Tri::True
        } else {
            Tri::False
        }
    }
    pub fn and(self, o: Tri) -> Tri {
        match (self, o) {
            (Tri::False, _) | (_, Tri::False) => Tri::False,
            (Tri::True, Tri::True) => Tri::True,
            _ => Tri::Unknown,
        }
    }
    pub fn or(self, o: Tri) -> Tri {
        match (self, o) {
            (Tri::True, _) | (_, Tri::True) => Tri::True,
            (Tri::False, Tri::False) => Tri::False,
            _ => Tri::Unknown,
        }
    }
    pub fn negate(self) -> Tri {
        match self {
            Tri::True => Tri::False,
            Tri::False => Tri::True,
            Tri::Unknown => Tri::Unknown,
        }
    }
    pub fn is_true(self) -> bool {
        self == Tri::True
    }
}

/// Suit letters in index order C, D, H, S.
pub const SUITS: [&str; 4] = ["C", "D", "H", "S"];

/// The most length points a hand can hold: thirteen cards in one suit.
const MAX_LENGTH_POINTS: i32 = 9;

pub fn suit_index(name: &str) -> Option<usize> {
    SUITS.iter().position(|s| *s == name)
}

/// A number for an expression, the same for equal expressions (equal
/// printed forms): what `Engine`'s caches key constraint lists by.
pub fn intern_expr(e: &Expr) -> u32 {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static IDS: OnceLock<Mutex<HashMap<String, u32>>> = OnceLock::new();
    let key = format!("{e:?}");
    let mut m = IDS.get_or_init(Default::default).lock().unwrap();
    let next = m.len() as u32;
    *m.entry(key).or_insert(next)
}

/// Why a line of `SeatKnowledge::shown` is there: which call of the
/// auction it came from and in what role. Provenance for readers of the
/// lines (the sim's dealer3 script names its definitions by it); it never
/// changes what is known, so two seats that know the same compare equal.
#[derive(Debug, Clone, Default)]
pub struct ShownSrc {
    /// The index of the call in the auction (0 = the dealer's first).
    pub call: Option<usize>,
    /// The call as written ("1D", "Pass").
    pub call_text: String,
    /// What the rule making the call says it means.
    pub meaning: String,
    pub kind: ShownKind,
}

impl PartialEq for ShownSrc {
    fn eq(&self, _: &ShownSrc) -> bool {
        true
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub enum ShownKind {
    /// What the call shows (the union of the rules that make it).
    Shows,
    /// What the rule making the call says it denies.
    Denies,
    /// The caller would have made `call`, had the hand qualified: its
    /// shows, denied. `meaning` is that call's text.
    Not { call: String, meaning: String },
    /// A pass's denial under `we.compete`.
    PassDenial,
    /// An unread natural suit bid of three or higher: five cards.
    Unread,
    #[default]
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SeatKnowledge {
    pub hcp: Range,
    /// Suit lengths, C D H S.
    pub len: [Range; 4],
    pub balanced: Tri,
    /// Read as holding a freak pattern (`is_freak`). No call shows one: a
    /// freak bids a normal call (an 8-5-0-0 may open 4♠, read as any
    /// preempt), so every seat is read as holding a normal pattern, and its
    /// lengths and the counts they allow come from those, unless its calls
    /// together leave none (docs/BIDDING-MODEL.md 3.5).
    pub freak: Tri,
    /// Total points in quarter points, [notrump, suit] (see
    /// `facts::Valuation`).
    pub pts: [Range; 2],
    /// Support points with each suit as trump, C D H S, in whole points:
    /// HCP plus shortness capped by the trump length. A raise shows these
    /// and nothing else, so without them partner's floor for a slam
    /// decision was unknowable.
    pub tp: [Range; 4],
    /// Declarer points, whole: HCP plus one for each card beyond four in
    /// every suit (`hcp + length_points`, the count most rules write).
    pub dp: Range,
    /// How this seat's side counts `points` and `suit_points`.
    #[serde(skip)]
    pub valuation: Valuation,
    /// The holdings of the top honours (A, K, Q) the calls allow, when a
    /// call has said something about them (an answer to an ask, a suit's
    /// quality); `None` when nothing has (`honours`).
    #[serde(
        rename = "honours",
        serialize_with = "serialize_honours",
        skip_serializing_if = "Option::is_none"
    )]
    pub hon: Option<Arc<HonSet>>,
    /// Has a call said anything about honours, alone or beside other
    /// terms (`has(Q,S) | S >= 6`)?
    #[serde(skip)]
    pub honours_mentioned: bool,
    /// What the calls showed and denied, resolved keeping the honour terms
    /// (`eval::Ctx::resolve_honours`), when that mentions honours: what the
    /// honour set is narrowed by (`add_honours`). The ranges read
    /// `constraints` alone.
    #[serde(skip)]
    pub honour_constraints: Vec<Expr>,
    /// `honour_constraints`, each as its interned number.
    #[serde(skip)]
    pub honour_constraint_ids: Vec<u32>,
    /// The likely ranges: what 90% of the sample hands consistent with the
    /// seat's calls hold, 5% cut from each end (`Likely`); `None` until
    /// the engine has counted them, or with too few hands to count.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub likely: Option<Likely>,
    /// Everything this seat has shown or denied, resolved so that it refers
    /// only to the seat's own hand (see `eval::resolve`), printed.
    pub shown: Vec<String>,
    #[serde(skip)]
    pub constraints: Vec<Expr>,
    /// `constraints`, each as its interned number (`intern_expr`): equal
    /// expressions have equal numbers, so a list of numbers names a list
    /// of constraints without printing it.
    #[serde(skip)]
    pub constraint_ids: Vec<u32>,
    /// Which constraints are the meaning of which call (the index of the
    /// call in the auction, the index into `constraints`), so a later call
    /// can convert an earlier one (`converts`, `without_meaning_of`).
    #[serde(skip)]
    pub meanings: Vec<(usize, usize)>,
    /// Where each line of `shown` came from, line for line.
    #[serde(skip)]
    pub shown_src: Vec<ShownSrc>,
    /// The source the next `add` records (set by the engine around the
    /// adds of one call, cleared after).
    #[serde(skip)]
    pub src_next: Option<ShownSrc>,
}

impl Default for SeatKnowledge {
    fn default() -> Self {
        SeatKnowledge::with_valuation(Valuation::default())
    }
}

impl SeatKnowledge {
    /// Nothing known, before the point counts are tied to the HCP.
    fn unknown(valuation: Valuation) -> SeatKnowledge {
        SeatKnowledge {
            hcp: Range::new(0, 37),
            len: [Range::new(0, 13); 4],
            balanced: Tri::Unknown,
            freak: Tri::Unknown,
            pts: [Range::new(0, 4 * 37 + 4 * 4 + 4 * 9); 2],
            tp: [Range::new(0, 37 + 13); 4],
            dp: Range::new(0, 37 + MAX_LENGTH_POINTS),
            valuation,
            hon: None,
            honours_mentioned: false,
            honour_constraints: Vec::new(),
            honour_constraint_ids: Vec::new(),
            likely: None,
            shown: Vec::new(),
            constraints: Vec::new(),
            constraint_ids: Vec::new(),
            meanings: Vec::new(),
            shown_src: Vec::new(),
            src_next: None,
        }
    }
}

/// The honour set as the review shows it: how many holdings are left,
/// the cards held in all of them and in none, and the counts of aces and
/// kings still possible.
fn serialize_honours<S: serde::Serializer>(
    hon: &Option<Arc<HonSet>>,
    ser: S,
) -> Result<S::Ok, S::Error> {
    use serde::ser::SerializeMap;
    let Some(h) = hon else {
        return ser.serialize_none();
    };
    let (held, denied) = held_and_denied(h);
    let values = |m: u32| (0..=4).filter(|v| m & (1 << v) != 0).collect::<Vec<i32>>();
    let mut map = ser.serialize_map(Some(5))?;
    map.serialize_entry("holdings", &h.count())?;
    map.serialize_entry("held", &honours::cards_text(held))?;
    map.serialize_entry("denied", &honours::cards_text(denied))?;
    map.serialize_entry("aces", &values(h.values_of(honours::aces)))?;
    map.serialize_entry("kings", &values(h.values_of(honours::kings)))?;
    map.end()
}

/// The cards held in every holding of `h`, and those held in none.
fn held_and_denied(h: &HonSet) -> (u16, u16) {
    let (mut all, mut any) = (0xffffu16, 0u16);
    for x in h.iter() {
        all &= x;
        any |= x;
    }
    if h.is_empty() {
        all = 0;
    }
    (all, !any)
}

/// The honours known, in a phrase: `♠AQ held, not ♥K, aces 1|4`.
pub fn honours_summary(h: &HonSet) -> String {
    let (held, denied) = held_and_denied(h);
    let mut parts = Vec::new();
    if held != 0 {
        parts.push(format!("{} held", honours::cards_text(held)));
    }
    if denied != 0 {
        parts.push(format!("not {}", honours::cards_text(denied)));
    }
    let counts = |m: u32| {
        (0..=5)
            .filter(|v| m & (1 << v) != 0)
            .map(|v: i32| v.to_string())
            .collect::<Vec<_>>()
            .join("|")
    };
    // Keycards in a suit where they say more than the aces do; else the aces.
    let mut keycards_shown = false;
    let aces = h.values_of(honours::aces);
    for (s, sym) in [(3, "♠"), (2, "♥"), (1, "♦"), (0, "♣")] {
        let kc = h.values_of(|x| honours::keycards(x, Some(s)));
        if kc.count_ones() < aces.count_ones() {
            parts.push(format!("{sym} keycards {}", counts(kc)));
            keycards_shown = true;
        }
    }
    if aces != 0b11111 && !keycards_shown {
        parts.push(format!("aces {}", counts(aces)));
    }
    let kings = h.values_of(honours::kings);
    if kings != 0b11111 {
        parts.push(format!("kings {}", counts(kings)));
    }
    if parts.is_empty() {
        "honours shown".into()
    } else {
        parts.join(", ")
    }
}

/// The likely ranges of a seat (Rick, 2026-12-09: the strength band
/// measures against partner's likely floor, not the honest one): over the
/// sample hands consistent with what it has shown, the lowest value 95%
/// of them reach and the highest 95% stay under, in whole points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Likely {
    pub hcp: Range,
    /// Total points, whole, [notrump, suit] (as `whole_points`).
    pub pts: [Range; 2],
    /// The losing-trick count (as `Facts::losers`).
    pub losers: Range,
}

impl SeatKnowledge {
    /// The HCP range at its likely ends, within the honest one.
    pub fn likely_hcp(&self) -> Range {
        match &self.likely {
            Some(l) if !l.hcp.intersect(self.hcp).is_empty() => l.hcp.intersect(self.hcp),
            _ => self.hcp,
        }
    }

    /// The losing-trick count the calls allow, honestly: per suit, over
    /// its lengths and the A, K, Q holdings left there (less `others`, the
    /// cards another hand is known to hold), counted as `Facts::losers`.
    /// Suits are taken one by one, so the bounds are safe, not tight.
    pub fn honest_losers(&self, others: u16) -> Range {
        let h = self.honours(others);
        let mut pats = [0u8; 4];
        for x in h.iter() {
            for (s, p) in pats.iter_mut().enumerate() {
                *p |= 1 << ((x >> (4 * s)) & 7);
            }
        }
        let (mut lo, mut hi) = (0, 0);
        for (s, p) in pats.iter().enumerate() {
            let (mut a, mut b) = (i32::MAX, i32::MIN);
            for l in self.len[s].lo.max(0)..=self.len[s].hi.min(13) {
                for bits in 0..8u16 {
                    if p & (1 << bits) != 0 {
                        if let Some(v) = suit_losers(l, bits) {
                            a = a.min(v);
                            b = b.max(v);
                        }
                    }
                }
            }
            if a > b {
                return Range::new(0, 12);
            }
            lo += a;
            hi += b;
        }
        Range::new(lo, hi)
    }

    /// The losing-trick count at its likely ends (5% cut from each end
    /// over the sample hands consistent with the calls), within the honest
    /// range; the honest range without a sample.
    pub fn losers(&self, others: u16) -> Range {
        let honest = self.honest_losers(others);
        match &self.likely {
            Some(l) if !l.losers.intersect(honest).is_empty() => l.losers.intersect(honest),
            _ => honest,
        }
    }

    /// `whole_points(kind)` read at its likely ends: the same measure
    /// (points of that kind when shown, else the other kind, else HCP),
    /// within the honest range. The honest range without a count.
    pub fn likely_points(&self, kind: usize) -> Range {
        let honest = self.whole_points(kind);
        let Some(l) = &self.likely else {
            return honest;
        };
        let r = if self.points_shown(kind) {
            l.pts[kind]
        } else if self.points_shown(1 - kind) {
            l.pts[1 - kind]
        } else {
            l.hcp
        };
        let r = r.intersect(honest);
        if r.is_empty() {
            honest
        } else {
            r
        }
    }
}

/// Losing tricks in a suit of `l` cards holding the honours `bits` (A 1,
/// K 2, Q 4), as `Facts::losers`; `None` when they do not fit in `l` cards.
fn suit_losers(l: i32, bits: u16) -> Option<i32> {
    if bits.count_ones() as i32 > l {
        return None;
    }
    let n = l.min(3);
    let won = (bits & 1 != 0) as i32
        + (n >= 2 && bits & 2 != 0) as i32
        + (n >= 3 && bits & 4 != 0) as i32;
    Some(n - won)
}

/// `5+` for a range open at the top, `0-3`, `4`.
fn open_range(r: Range, max: i32) -> String {
    if r.hi >= max && r.lo > 0 {
        format!("{}+", r.lo)
    } else {
        r.to_string()
    }
}

impl SeatKnowledge {
    /// What is known, in a line: the HCP range and suit lengths that are
    /// narrower than nothing known, and balance (`11-15 HCP, 5+ S,
    /// 0-3 H`). Empty when nothing is known.
    pub fn summary(&self) -> String {
        let fresh = SeatKnowledge::default();
        let mut parts = Vec::new();
        if self.hcp != fresh.hcp {
            parts.push(format!("{} HCP", open_range(self.hcp, fresh.hcp.hi)));
        }
        // Spades first, as a hand is written.
        for (i, name) in [(3, "S"), (2, "H"), (1, "D"), (0, "C")] {
            if self.len[i] != fresh.len[i] {
                parts.push(format!("{} {name}", open_range(self.len[i], 13)));
            }
        }
        match self.balanced {
            Tri::True => parts.push("balanced".into()),
            Tri::False => parts.push("unbalanced".into()),
            Tri::Unknown => {}
        }
        if let Some(h) = &self.hon {
            parts.push(honours_summary(h));
        }
        parts.join(", ")
    }

    pub fn is_contradiction(&self) -> bool {
        self.bounds().is_contradiction()
    }

    /// TEST ONLY (the oracle study, `Engine::choose_oracle`): this seat as
    /// if its hand were known, to within `slack` (0: exactly): the HCP and
    /// each suit length within `slack`, the shape flags only when exact,
    /// the points counted from the hand, and the likely ranges the same.
    /// The calls' own constraints are kept for what reads them (the
    /// sample hands). A view that contradicts itself is not used: the
    /// normal read stands.
    pub fn oracle_view(&self, f: &Facts, slack: i32) -> SeatKnowledge {
        let mut k = SeatKnowledge::unknown(self.valuation);
        k.hcp = Range::new((f.hcp - slack).max(0), (f.hcp + slack).min(37));
        for s in 0..4 {
            k.len[s] = Range::new((f.len[s] - slack).max(0), (f.len[s] + slack).min(13));
        }
        if slack == 0 {
            k.balanced = Tri::from_bool(f.balanced);
            k.freak = Tri::from_bool(is_freak(&f.len));
        }
        let mut b = k.bounds();
        b.normalize();
        if b.is_contradiction() {
            return self.clone();
        }
        k.set_bounds(b);
        let v = self.valuation;
        let around = |x: i32| Range::new(x - slack, x + slack);
        k.likely = Some(Likely {
            hcp: k.hcp,
            pts: [
                around(f.points_q(v).div_euclid(4)),
                around(f.suit_points_q(v).div_euclid(4)),
            ],
            losers: around(f.losers()),
        });
        // What the calls showed of the honours (keycards, aces) stays:
        // the hand does not change what an answer to an ask meant.
        k.hon = self.hon.clone();
        k.honours_mentioned = self.honours_mentioned;
        k.honour_constraints = self.honour_constraints.clone();
        k.honour_constraint_ids = self.honour_constraint_ids.clone();
        k.shown = self.shown.clone();
        k.constraints = self.constraints.clone();
        k.constraint_ids = self.constraint_ids.clone();
        k.meanings = self.meanings.clone();
        k.shown_src = self.shown_src.clone();
        if k.is_contradiction() {
            return self.clone();
        }
        k
    }

    /// Nothing known yet, for a side that counts points by `valuation`.
    pub fn with_valuation(valuation: Valuation) -> SeatKnowledge {
        let mut k = SeatKnowledge::unknown(valuation);
        let mut b = k.bounds();
        b.normalize();
        k.set_bounds(b);
        k
    }

    fn bounds(&self) -> Bounds {
        Bounds {
            hcp: self.hcp,
            len: self.len,
            balanced: self.balanced,
            freak: self.freak,
            pts: self.pts,
            tp: self.tp,
            dp: self.dp,
            v: self.valuation,
            hon: self.hon.clone(),
            track_hon: false,
        }
    }

    fn set_bounds(&mut self, b: Bounds) {
        self.hcp = b.hcp;
        self.len = b.len;
        self.balanced = b.balanced;
        self.freak = b.freak;
        self.pts = b.pts;
        self.tp = b.tp;
        self.dp = b.dp;
        self.hon = b.hon;
    }

    /// Length points (one a card beyond four in every suit), as far as the
    /// lengths, the deck and the declarer points allow.
    pub fn length_points(&self) -> Range {
        let lp = derived(&self.len, self.freak).lp;
        lp.intersect(Range::new(
            self.dp.lo - self.hcp.hi,
            self.dp.hi - self.hcp.lo,
        ))
    }

    /// The ranges the HCP and lengths alone allow for this kind of points
    /// (quarters), with nothing shown about points themselves.
    fn implied_points(&self, kind: usize) -> Range {
        let (ten, w) = weights(self.valuation, kind);
        let lp = derived(&self.len, self.freak).lp;
        Range::new(
            4 * self.hcp.lo + w * lp.lo,
            4 * self.hcp.hi + 4 * ten + w * lp.hi,
        )
    }

    /// Have the calls said something about declarer points beyond what the
    /// HCP and lengths imply?
    pub fn declarer_points_shown(&self) -> bool {
        let lp = derived(&self.len, self.freak).lp;
        self.dp.lo > self.hcp.lo + lp.lo || self.dp.hi < self.hcp.hi + lp.hi
    }

    /// Total points as whole points (fractions dropped), for comparisons:
    /// the shown range when a call showed that kind of points, else the
    /// other kind if shown (a suit invitation, then a notrump decision: both
    /// measure the same strength), else the HCP range with its floor raised
    /// to what the HCP floor and the known lengths make.
    pub fn whole_points(&self, kind: usize) -> Range {
        let k = if self.points_shown(kind) {
            kind
        } else if self.points_shown(1 - kind) {
            1 - kind
        } else {
            // Nothing shown about points: the HCP, with the floor the
            // HCP and the known lengths give the points.
            let floor = self.pts[kind].lo.div_euclid(4).max(self.hcp.lo);
            return Range::new(floor, self.hcp.hi.max(floor));
        };
        Range::new(self.pts[k].lo.div_euclid(4), self.pts[k].hi.div_euclid(4))
    }

    /// Has a call said something about this kind of points beyond what the
    /// HCP range implies?
    pub fn points_shown(&self, kind: usize) -> bool {
        let p = self.pts[kind];
        let implied = self.implied_points(kind);
        p.lo > implied.lo || p.hi < implied.hi
    }

    /// What a hand holds that this reading of its calls says it cannot: the
    /// reading check (docs/PRIMITIVES.md 8.3). Empty when the hand is one
    /// the reading admits. Ranges, lengths and honours; not `shown`, whose
    /// conditions the ranges only bound.
    pub fn misses(&self, f: &Facts) -> Vec<String> {
        let mut out = Vec::new();
        let mut range = |what: &str, r: Range, v: i32| {
            if v < r.lo || v > r.hi {
                out.push(format!("{what} {v}, read as {r}"));
            }
        };
        range("HCP", self.hcp, f.hcp);
        for (s, name) in ["clubs", "diamonds", "hearts", "spades"]
            .into_iter()
            .enumerate()
        {
            range(name, self.len[s], f.len[s]);
            let support = format!("support points in {name}");
            range(&support, self.tp[s], f.total_points(Some(s)));
        }
        let v = self.valuation;
        range("total points (quarters)", self.pts[0], f.points_q(v));
        range("suit points (quarters)", self.pts[1], f.suit_points_q(v));
        range("declarer points", self.dp, f.hcp + f.length_points());
        if self.balanced == Tri::from_bool(!f.balanced) {
            let is = |b| if b { "balanced" } else { "unbalanced" };
            out.push(format!("{}, read as {}", is(f.balanced), is(!f.balanced)));
        }
        if let Some(h) = &self.hon {
            let mine = crate::eval::holding_of(f);
            if !h.contains(mine) {
                out.push(format!(
                    "honours {}, read as {}",
                    honours::cards_text(mine),
                    honours_summary(h)
                ));
            }
        }
        out
    }

    /// The honour holdings this seat may have (`honours`): what its calls
    /// allow, within its HCP and lengths, with none of the cards in
    /// `others` (another hand holds them).
    pub fn honours(&self, others: u16) -> HonSet {
        let shown = match &self.hon {
            Some(h) => (**h).clone(),
            None => HonSet::full(),
        };
        let out = if others != 0 {
            shown.and(&honours::without(others))
        } else {
            shown.clone()
        };
        // Within the HCP and lengths; when the answers and the ranges
        // cannot both hold (a deal the auction says is impossible), the
        // answers alone, then what was shown alone.
        let tied = match honours::allowed_by(self.hcp, &self.len) {
            Some(a) => out.and(&a),
            None => out.clone(),
        };
        [tied, out, shown]
            .into_iter()
            .find(|h| !h.is_empty())
            .unwrap_or_else(HonSet::full)
    }

    /// The range of an honour count over `honours(others)`.
    pub fn honour_range(&self, others: u16, f: impl Fn(u16) -> i32) -> Range {
        self.honours(others)
            .range_of(f)
            .unwrap_or(Range::new(0, 40))
    }

    /// Record a constraint (already resolved to this seat's own hand) and
    /// narrow the ranges by it. Returns false if it contradicts what was
    /// known, in which case the ranges are left unchanged.
    pub fn add(&mut self, e: Expr) -> bool {
        let id = intern_expr(&e);
        self.add_with_id(e, id)
    }

    /// `add(e)` where `id` is `intern_expr(&e)` already.
    fn add_with_id(&mut self, e: Expr, id: u32) -> bool {
        match self.added(&e) {
            Some(b) => {
                self.shown.push(e.to_string());
                self.shown_src
                    .push(self.src_next.clone().unwrap_or_default());
                self.constraints.push(e);
                self.constraint_ids.push(id);
                self.set_bounds(b);
                true
            }
            None => false,
        }
    }

    /// `add(e)` for the meaning of the call at `call` (its index in the
    /// auction), remembered as that call's so a later call may convert it.
    pub fn add_meaning(&mut self, e: Expr, call: usize) -> bool {
        let at = self.constraints.len();
        let ok = self.add(e);
        if ok {
            self.meanings.push((call, at));
        }
        ok
    }

    /// Narrow the honour set by `e` (a meaning or denial resolved keeping
    /// its honour terms), leaving the ranges alone: they read `add`'s
    /// form. A condition the honours cannot meet with what is known leaves
    /// the set as it was (a misread auction), as `add` does the ranges.
    pub fn add_honours(&mut self, e: Expr) {
        if !honours::mentions_honours(&e) {
            return;
        }
        // A condition on honours alone narrows the set by itself, untied
        // to the ranges (`honours` ties them when read, and can fall back
        // to the answers alone when the two cannot both hold); one mixed
        // with other terms is narrowed through the ranges.
        let (sure, maybe) = honours::singles(&self.len);
        if let Some(set) = honours::condition_set(&e, sure, maybe) {
            let n = match &self.hon {
                Some(h) => h.and(&set),
                None => (*set).clone(),
            };
            if !n.is_empty() {
                self.hon = Some(Arc::new(n));
            }
        } else {
            let mut b = self.bounds();
            b.track_hon = true;
            let n = narrow(b, &e, true);
            if !n.is_contradiction() {
                self.hon = n.hon;
            }
        }
        self.honours_mentioned = true;
        self.honour_constraint_ids.push(intern_expr(&e));
        self.honour_constraints.push(e);
    }

    /// Everything the seat has shown and denied, numbered: the ranges' form
    /// of each condition, then the ones that keep their honour terms.
    pub fn conditions(&self) -> impl Iterator<Item = (u32, &Expr)> {
        let ids = self
            .constraint_ids
            .iter()
            .chain(&self.honour_constraint_ids);
        let all = self.constraints.iter().chain(&self.honour_constraints);
        ids.copied().zip(all)
    }

    /// Hold what the calls showed jointly for strength, honours and shape
    /// (`joint`): the honour set keeps the holdings on which no condition is
    /// certainly false, and the HCP range is what they are worth. So "9-11
    /// HCP, or 15+ with four controls", then "three controls", is 9-11 in
    /// both. Nothing for a seat whose calls spoke of no honours: its set is
    /// not tracked.
    pub fn settle_honours(&mut self) {
        if self.honours_mentioned {
            let b = self.settled(self.bounds());
            self.set_bounds(b);
        }
    }

    /// `b` (this seat's ranges, or a narrower view of them) with the honour
    /// set and the HCP settled (`settle_honours`). A condition that would
    /// leave no holding is passed over, as `add_honours` does.
    fn settled(&self, mut b: Bounds) -> Bounds {
        for _ in 0..3 {
            let shape = crate::joint::Shape {
                len: b.len,
                balanced: b.balanced,
                freak: b.freak,
            };
            let mut set: Option<HonSet> = b.hon.as_deref().cloned();
            for (id, e) in self.conditions() {
                if let Some(may) = crate::joint::possible(id, e, &shape, self.valuation) {
                    let n = set.as_ref().map_or_else(|| (*may).clone(), |s| s.and(&may));
                    if !n.is_empty() {
                        set = Some(n);
                    }
                }
            }
            let Some(set) = set else { return b };
            // Not tracked so far, and nothing here that the ranges do not say.
            if b.hon.is_none() {
                let open = honours::within(b.hcp, &b.len);
                if set.and(&open) == open {
                    return b;
                }
            }
            // What they are worth, within what the lengths can hold.
            let tied = match honours::allowed_by(b.hcp, &b.len) {
                Some(a) => set.and(&a),
                None => set.clone(),
            };
            b.hon = Some(Arc::new(set));
            let Some(worth) = tied.points_range() else {
                return b;
            };
            let hcp = b.hcp.intersect(worth);
            if hcp == b.hcp || hcp.is_empty() {
                return b;
            }
            let mut n = b.clone();
            n.hcp = hcp;
            n.normalize();
            // Earlier disjunctions may settle now, and the lengths with them.
            for c in &self.constraints {
                let again = narrow(n.clone(), c, true);
                if !again.is_contradiction() {
                    n = again;
                }
            }
            if n.is_contradiction() {
                return b;
            }
            let same = n.len == b.len;
            b = n;
            if same {
                return b;
            }
        }
        b
    }

    /// The seat read again without the meaning of the call at `call`: what
    /// a later call that converts it leaves (a takeout double, then the
    /// doubler's own suit or notrump: a power double, read by the second
    /// call alone; Rick 2026-11-25, docs/BIDDING-MODEL.md 3.6). What the
    /// call denied, and everything else the seat showed, stays. `None`
    /// when that call recorded no meaning.
    pub fn without_meaning_of(&self, call: usize) -> Option<SeatKnowledge> {
        let drop: Vec<usize> = self
            .meanings
            .iter()
            .filter(|(c, _)| *c == call)
            .map(|(_, i)| *i)
            .collect();
        if drop.is_empty() {
            return None;
        }
        let mut k = SeatKnowledge::with_valuation(self.valuation);
        for e in &self.honour_constraints {
            k.add_honours(e.clone());
        }
        for (i, c) in self.constraints.iter().enumerate() {
            if drop.contains(&i) {
                continue;
            }
            let at = k.constraints.len();
            k.src_next = self.shown_src.get(i).cloned();
            let added = k.add_with_id(c.clone(), self.constraint_ids[i]);
            k.src_next = None;
            if added {
                if let Some((call, _)) = self.meanings.iter().find(|(_, j)| *j == i) {
                    k.meanings.push((*call, at));
                }
            }
        }
        Some(k)
    }

    /// The ranges `add(e)` leaves, or `None` if `e` contradicts them.
    /// A seat read as holding a normal pattern whose calls rule every
    /// normal pattern out (seven spades, then six hearts) has shown a
    /// freak: its constraints are read again with freaks allowed.
    fn added(&self, e: &Expr) -> Option<Bounds> {
        let narrowed = narrow(self.bounds(), e, true);
        if narrowed.is_contradiction() {
            if self.freak != Tri::Unknown {
                return None;
            }
            let mut k = SeatKnowledge::unknown(self.valuation);
            k.freak = Tri::True;
            let mut b = k.bounds();
            b.normalize();
            k.set_bounds(b);
            for c in &self.constraints {
                if !k.add(c.clone()) {
                    return None;
                }
            }
            return k.added(e);
        }
        // A disjunction is narrowed branch by branch against everything
        // known before the hull is taken: a branch the earlier calls
        // exclude drops out, and the others keep what those calls leave of
        // them (`1S` said `S>H | S>=5`; a later `S>=5 | (H>=4, S>=4)` is
        // S>=5 in both branches, not the hull's S>=4).
        let mut b = narrowed;
        if let Some(branches) = branches(e) {
            if let Some(refined) = self.narrowed_by_branches(&branches) {
                b = refined;
            }
        }
        // Earlier disjunctions may settle now ("4 hearts or 4 spades",
        // then "not 4 hearts"): narrow by everything once more, `e` last
        // (it is the last constraint once recorded).
        for c in self.constraints.iter().chain(std::iter::once(e)) {
            let again = narrow(b.clone(), c, true);
            if !again.is_contradiction() {
                b = again;
            }
        }
        // Shaved by `e`, and by the earlier constraints too when the
        // lengths moved: the lengths they were shaved against have changed
        // (most added constraints leave them alone, and shaving by every
        // constraint each time cost a fifth of a compare run).
        if b.len == self.len {
            Some(shave(b, std::iter::once(e)))
        } else {
            Some(shave(b, self.constraints.iter().chain(std::iter::once(e))))
        }
    }

    /// The hull of the branches of a disjunction, each narrowed by every
    /// constraint recorded so far before it joins the hull. A branch that
    /// one of them contradicts is impossible and is left out. `None` when
    /// no branch survives (the old reading stands).
    fn narrowed_by_branches(&self, branches: &[(Expr, bool)]) -> Option<Bounds> {
        let mut acc = Bounds::contradiction();
        for (sub, positive) in branches {
            let (sub, positive) = (sub, *positive);
            let mut x = narrow(self.bounds(), sub, positive);
            if x.is_contradiction() {
                continue;
            }
            let mut possible = true;
            // Twice: a constraint narrowed late may tighten an earlier one.
            'passes: for _ in 0..2 {
                for c in &self.constraints {
                    let n = narrow_within(&x, c, (sub, positive));
                    if n.is_contradiction() {
                        possible = false;
                        break 'passes;
                    }
                    x = n;
                }
            }
            if possible {
                acc = acc.hull(&x);
            }
        }
        (!acc.is_contradiction()).then_some(acc)
    }

    /// A copy whose ranges are exactly what `add(e)` would leave on a
    /// clone (unchanged if `e` contradicts them), without copying what
    /// the seat has shown: its `shown` and `constraints` are empty. For a
    /// short-lived view that reads only the ranges (another seat capped by
    /// my own HCP while choosing, `eval::Ctx::seat_attr`), where cloning
    /// every constraint was most of the cost.
    pub fn narrowed_view(&self, e: &Expr) -> SeatKnowledge {
        let mut k = SeatKnowledge {
            shown: Vec::new(),
            constraints: Vec::new(),
            ..SeatKnowledge::unknown(self.valuation)
        };
        let b = self.added(e).unwrap_or_else(|| self.bounds());
        k.set_bounds(if self.honours_mentioned {
            self.settled(b)
        } else {
            b
        });
        k
    }

    /// `narrowed_view(e)`, with the honours tracked through: `e` and every
    /// condition the seat's honour set was narrowed by
    /// (`honour_constraints`) narrow the ranges too, so a condition
    /// mixing honours and lengths settles once `e` rules its honour
    /// branch out (`has(Q,S) | S >= 6` facing my queen: six spades). For
    /// the view of another seat with my own honours taken out
    /// (`eval::Ctx::seat_attr`). A condition the view contradicts is
    /// skipped, as `add` would refuse it.
    pub fn narrowed_view_with_honours(&self, e: &Expr) -> SeatKnowledge {
        let mut b = self.added(e).unwrap_or_else(|| self.bounds());
        b.track_hon = true;
        for c in std::iter::once(e).chain(self.honour_constraints.iter()) {
            let n = narrow(b.clone(), c, true);
            if !n.is_contradiction() {
                b = n;
            }
        }
        b.track_hon = false;
        let b = self.settled(b);
        let mut k = SeatKnowledge {
            shown: Vec::new(),
            constraints: Vec::new(),
            ..SeatKnowledge::unknown(self.valuation)
        };
        k.set_bounds(b);
        k
    }

    /// Is "a control of round `round` or better in suit `s`" (round 1: an
    /// ace or a void; 2: a king or a singleton too; 3: a queen or a
    /// doubleton too) settled by what the seat's honour answers and lengths
    /// allow together? True when the negation contradicts them, False when
    /// the condition does. This reads the joined fact "A or void" an answer
    /// shows, which the ace and the length alone leave open. `others` are
    /// the cards another hand holds (bits as in `honours`). Unknown at once
    /// for a seat whose calls spoke of no honours.
    pub fn control_round_settled(&self, s: usize, round: usize, others: u16) -> Tri {
        if self.honour_constraints.is_empty() {
            return Tri::Unknown;
        }
        let word = |w: &str| Expr::Path {
            path: vec![bidspec::ast::Segment {
                name: w.into(),
                args: None,
            }],
        };
        let has = |r: &str| Expr::Path {
            path: vec![bidspec::ast::Segment {
                name: "has".into(),
                args: Some(vec![word(r), word(SUITS[s])]),
            }],
        };
        let mut any: Vec<Expr> = ["A", "K", "Q"][..round.clamp(1, 3)]
            .iter()
            .map(|r| has(r))
            .collect();
        any.push(Expr::Cmp {
            cmp: CmpOp::Le,
            lhs: Box::new(word(SUITS[s])),
            rhs: Box::new(Expr::Int {
                value: round as i64 - 1,
            }),
        });
        let cond = Expr::Or { any };
        let mut base: Vec<&Expr> = self.honour_constraints.iter().collect();
        let held = (others != 0).then(|| honours::none_of(others));
        base.extend(held.iter());
        // Does `extra` contradict the seat's answers (read again after it,
        // as `added` does, so earlier disjunctions settle)?
        let mut b0 = self.bounds();
        b0.track_hon = true;
        let mut usable: Vec<&Expr> = Vec::new();
        for c in base.iter().copied() {
            let n = narrow(b0.clone(), c, true);
            if !n.is_contradiction() {
                b0 = n;
                usable.push(c);
            }
        }
        let contradicts = |extra: &Expr| {
            let mut b = narrow(b0.clone(), extra, true);
            if b.is_contradiction() {
                return true;
            }
            for c in usable.iter().copied() {
                b = narrow(b, c, true);
                if b.is_contradiction() {
                    return true;
                }
            }
            false
        };
        let not = Expr::Not {
            expr: Box::new(cond.clone()),
        };
        if contradicts(&not) {
            Tri::True
        } else if contradicts(&cond) {
            Tri::False
        } else {
            Tri::Unknown
        }
    }

    /// Narrow by a fact the deck implies (another seat's shown length),
    /// without recording it among what this seat has shown: the ranges
    /// take it, and earlier disjunctions narrow again, but `constraints`
    /// (the calls' own meaning, which keys the sample of consistent hands)
    /// stay as they were.
    pub fn narrow_by_deck(&mut self, e: &Expr) {
        let narrowed = narrow(self.bounds(), e, true);
        if narrowed.is_contradiction() {
            return;
        }
        let mut b = narrowed;
        for c in &self.constraints {
            let again = narrow(b.clone(), c, true);
            if !again.is_contradiction() {
                b = again;
            }
        }
        self.set_bounds(shave(b, self.constraints.iter()));
    }

    /// What the constraints alone say, without the deck's narrowing from
    /// other seats: the same ranges whenever the constraints are the same.
    pub fn from_constraints(&self) -> SeatKnowledge {
        let mut k = SeatKnowledge::with_valuation(self.valuation);
        for (c, &id) in self.constraints.iter().zip(&self.constraint_ids) {
            k.add_with_id(c.clone(), id);
        }
        k.hon = self.hon.clone();
        k.honours_mentioned = self.honours_mentioned;
        k.honour_constraints = self.honour_constraints.clone();
        k.honour_constraint_ids = self.honour_constraint_ids.clone();
        k
    }
}

/// The ranges `narrow` works on: the part of `SeatKnowledge` that is cheap
/// to copy (no printed or stored constraints).
#[derive(Clone, PartialEq)]
struct Bounds {
    hcp: Range,
    len: [Range; 4],
    balanced: Tri,
    freak: Tri,
    pts: [Range; 2],
    /// Support points per trump suit, C D H S (whole points).
    tp: [Range; 4],
    /// Declarer points: HCP plus length points (whole points).
    dp: Range,
    v: Valuation,
    /// The honour holdings allowed (`honours`), `None` for any.
    hon: Option<Arc<HonSet>>,
    /// Is `hon` narrowed and tied to the ranges here? Off for the ranges'
    /// own narrowing (`add`), which reads no honour terms and so is what
    /// it was before honours were tracked; on for `add_honours` and the
    /// views that take the honours another hand holds out.
    track_hon: bool,
}

/// Per kind of points (0 `points`, 1 `suit_points`), in quarters: what a
/// ten adds and what a card beyond four adds (`facts::Facts::points_q`).
fn weights(v: Valuation, kind: usize) -> (i32, i32) {
    if kind == 0 {
        (v.ten, v.nt_length)
    } else {
        (0, v.length)
    }
}

/// The hand patterns (longest suit first) that cover 99.9% of all hands,
/// through 6-6-1-0 (Rick, 2026-11-25; docs/BIDDING-MODEL.md 3.5). The rest
/// (8-4-1-0, every nine-card suit, 7-6-0-0, 8-5-0-0, ...; 0.09% of hands)
/// are freaks: a call that has not shown one is read as not holding one.
const NORMAL_PATTERNS: [[i32; 4]; 25] = [
    [4, 4, 3, 2],
    [5, 3, 3, 2],
    [5, 4, 3, 1],
    [5, 4, 2, 2],
    [4, 3, 3, 3],
    [6, 3, 2, 2],
    [6, 4, 2, 1],
    [6, 3, 3, 1],
    [5, 5, 2, 1],
    [4, 4, 4, 1],
    [7, 3, 2, 1],
    [6, 4, 3, 0],
    [5, 4, 4, 0],
    [5, 5, 3, 0],
    [6, 5, 1, 1],
    [6, 5, 2, 0],
    [7, 2, 2, 2],
    [7, 4, 1, 1],
    [7, 4, 2, 0],
    [7, 3, 3, 0],
    [8, 2, 2, 1],
    [8, 3, 1, 1],
    [8, 3, 2, 0],
    [7, 5, 1, 0],
    [6, 6, 1, 0],
];

/// Is this distribution (any order) a freak pattern, outside the 99.9%
/// most common ones?
pub fn is_freak(len: &[i32; 4]) -> bool {
    let mut d = *len;
    d.sort_by(|a, b| b.cmp(a));
    !NORMAL_PATTERNS.contains(&d)
}

/// Length points the known lengths allow: at least the sum of each suit's
/// sure excess over four, at most what the most lopsided hand that fits
/// the ranges and the deck holds.
fn length_points_of(l: &[i32; 4]) -> i32 {
    l.iter().map(|x| (x - 4).max(0)).sum()
}

/// Shortness points for one side suit (`Facts::total_points`).
fn shortness(l: i32) -> i32 {
    match l {
        0 => 5,
        1 => 3,
        2 => 1,
        _ => 0,
    }
}

/// What support points add to the HCP with `t` as trump: shortness in the
/// side suits, capped by the trumps held (`Facts::total_points`).
fn support_bonus_of(l: &[i32; 4], t: usize) -> i32 {
    let side: i32 = (0..4).filter(|&j| j != t).map(|j| shortness(l[j])).sum();
    side.min(l[t])
}

/// What the lengths alone bound: the per-suit hull of the hands that fit
/// them, the length points and, per trump suit, what shortness adds to
/// the HCP. Taken over the normal patterns only, unless the seat has shown
/// a freak or no normal pattern fits (then over every pattern).
#[derive(Clone, Copy)]
struct Derived {
    hull: [Range; 4],
    lp: Range,
    bonus: [Range; 4],
}

/// Every length vector (C D H S, summing to 13) inside `len`, normal
/// patterns only when `normal`.
fn derive(len: &[Range; 4], normal: bool) -> Option<Derived> {
    let lo = |i: usize| len[i].lo.max(0);
    let hi = |i: usize| len[i].hi.min(13);
    let mut out: Option<Derived> = None;
    for c in lo(0)..=hi(0) {
        for d in lo(1)..=hi(1).min(13 - c) {
            for h in lo(2)..=hi(2).min(13 - c - d) {
                let s = 13 - c - d - h;
                if s < lo(3) || s > hi(3) {
                    continue;
                }
                let v = [c, d, h, s];
                if normal && is_freak(&v) {
                    continue;
                }
                let lp = Range::point(length_points_of(&v));
                let bonus: [Range; 4] =
                    std::array::from_fn(|t| Range::point(support_bonus_of(&v, t)));
                out = Some(match out {
                    None => Derived {
                        hull: v.map(Range::point),
                        lp,
                        bonus,
                    },
                    Some(o) => Derived {
                        hull: std::array::from_fn(|i| o.hull[i].hull(Range::point(v[i]))),
                        lp: o.lp.hull(lp),
                        bonus: std::array::from_fn(|t| o.bonus[t].hull(bonus[t])),
                    },
                });
            }
        }
    }
    out
}

/// `Derived` for these lengths, from a small per-thread cache: narrowing
/// asks for the same few length ranges over and over, and each answer
/// takes a walk over the length vectors. Nothing fits: the lengths
/// themselves, and the widest counts.
fn derived(len: &[Range; 4], freak: Tri) -> Derived {
    let compute = || {
        let normal = if freak == Tri::True {
            None
        } else {
            derive(len, true)
        };
        normal.or_else(|| derive(len, false)).unwrap_or(Derived {
            hull: *len,
            lp: Range::new(0, MAX_LENGTH_POINTS),
            bonus: [Range::new(0, 13); 4],
        })
    };
    if len.iter().any(|r| r.lo < 0 || r.hi > 13 || r.is_empty()) {
        return compute();
    }
    // Eight numbers 0..=13, four bits each, and the freak flag.
    let key = len.iter().fold(u64::from(freak == Tri::True), |k, r| {
        (k << 8) | ((r.lo as u64) << 4) | r.hi as u64
    });
    const SLOTS: usize = 1 << 12;
    thread_local! {
        static CACHE: std::cell::RefCell<Vec<Option<(u64, Derived)>>> =
            std::cell::RefCell::new(vec![None; SLOTS]);
    }
    let slot = (key.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 52) as usize % SLOTS;
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        match c[slot] {
            Some((k, d)) if k == key => d,
            _ => {
                let d = compute();
                c[slot] = Some((key, d));
                d
            }
        }
    })
}

/// `-(-a).div_euclid(b)`: division rounding up.
fn ceil_div(a: i32, b: i32) -> i32 {
    -(-a).div_euclid(b)
}

impl Bounds {
    fn is_contradiction(&self) -> bool {
        self.hcp.is_empty()
            || self.pts.iter().any(Range::is_empty)
            || self.tp.iter().any(Range::is_empty)
            || self.dp.is_empty()
            || self.len.iter().any(Range::is_empty)
            || (self.track_hon && self.hon.as_ref().is_some_and(|h| h.is_empty()))
    }

    /// Deck and shape consequences: lengths sum to 13; balanced means every
    /// suit has 2 to 5 cards. Then the point counts against the HCP and
    /// the lengths (`bridge`).
    fn normalize(&mut self) {
        for _ in 0..3 {
            let before = self.clone();
            self.shape();
            if self.is_contradiction() {
                return;
            }
            self.bridge();
            if *self == before {
                break;
            }
        }
        self.tie_honours();
        if self.balanced == Tri::Unknown && self.len.iter().any(|r| r.hi <= 1 || r.lo >= 6) {
            self.balanced = Tri::False;
        }
    }

    /// The honours the HCP range and the lengths allow (`honours::allowed_by`),
    /// when the honours are tracked at all.
    fn tie_honours(&mut self) {
        if !self.track_hon {
            return;
        }
        let Some(h) = &self.hon else { return };
        if let Some(allowed) = honours::allowed_by(self.hcp, &self.len) {
            let n = h.and(&allowed);
            if n != **h {
                self.hon = Some(Arc::new(n));
            }
        }
    }

    /// Narrow the honours by an honour condition's holdings.
    fn narrow_honours(&mut self, set: &HonSet) {
        let n = match &self.hon {
            Some(h) => h.and(set),
            None => match honours::allowed_by(self.hcp, &self.len) {
                Some(a) => a.and(set),
                None => set.clone(),
            },
        };
        self.hon = Some(Arc::new(n));
    }

    fn shape(&mut self) {
        if self.balanced == Tri::True {
            for r in &mut self.len {
                *r = r.intersect(Range::new(2, 5));
            }
        }
        for _ in 0..2 {
            for i in 0..4 {
                // Clamped to the deck first: an open range ends at i32::MAX,
                // and three of those overflow the sum.
                let others = (0..4).filter(|&j| j != i);
                let others_lo: i32 = others.clone().map(|j| self.len[j].lo.clamp(0, 14)).sum();
                let others_hi: i32 = others.map(|j| self.len[j].hi.clamp(-1, 13)).sum();
                self.len[i] = self.len[i].intersect(Range::new(13 - others_hi, 13 - others_lo));
            }
        }
        // The hands that fit: normal patterns unless a freak was shown.
        let h = derived(&self.len, self.freak).hull;
        for i in 0..4 {
            self.len[i] = self.len[i].intersect(h[i]);
        }
    }

    /// Each point count is the HCP plus a bonus the lengths bound, so each
    /// bounds the other: points >= HCP + the least bonus, HCP >= points -
    /// the most bonus, and the same at the top. Declarer points are HCP +
    /// length points (`dp - hcp` also bounds the length points, and so the
    /// lengths); `points` and `suit_points` add tens and length by the
    /// side's valuation; support points add shortness capped by the trumps.
    /// A raise showing 10-12 support points therefore says 12 is the
    /// ceiling on the high cards, and a 2♥ overcall of 12+ total points
    /// with five or six hearts says 10+ HCP.
    fn bridge(&mut self) {
        let mut d = derived(&self.len, self.freak);
        let lp = d.lp;
        // Declarer points.
        self.dp = self
            .dp
            .intersect(Range::new(self.hcp.lo + lp.lo, self.hcp.hi + lp.hi));
        self.hcp = self
            .hcp
            .intersect(Range::new(self.dp.lo - lp.hi, self.dp.hi - lp.lo));
        let len = self.len;
        self.narrow_length_points(Range::new(
            self.dp.lo - self.hcp.hi,
            self.dp.hi - self.hcp.lo,
        ));
        if self.len != len {
            d = derived(&self.len, self.freak);
        }
        let lp = d.lp;
        // Total points, quarters: 4 HCP + ten a ten + w a card beyond four.
        for kind in 0..2 {
            let (ten, w) = weights(self.v, kind);
            let bonus = Range::new(w * lp.lo, 4 * ten + w * lp.hi);
            let p = &mut self.pts[kind];
            *p = p.intersect(Range::new(
                4 * self.hcp.lo + bonus.lo,
                4 * self.hcp.hi + bonus.hi,
            ));
            self.hcp = self.hcp.intersect(Range::new(
                ceil_div(p.lo - bonus.hi, 4),
                (p.hi - bonus.lo).div_euclid(4),
            ));
            // Against declarer points: points - 4 dp = ten a ten + (w - 4)
            // a card beyond four.
            let d = w - 4;
            let (dl, dh) = if d >= 0 {
                (d * lp.lo, 4 * ten + d * lp.hi)
            } else {
                (d * lp.hi, 4 * ten + d * lp.lo)
            };
            *p = p.intersect(Range::new(4 * self.dp.lo + dl, 4 * self.dp.hi + dh));
            self.dp = self.dp.intersect(Range::new(
                ceil_div(p.lo - dh, 4),
                (p.hi - dl).div_euclid(4),
            ));
        }
        // Support points, whole: HCP + shortness capped by the trumps.
        for t in 0..4 {
            let b = d.bonus[t];
            let r = &mut self.tp[t];
            *r = r.intersect(Range::new(self.hcp.lo + b.lo, self.hcp.hi + b.hi));
            self.hcp = self.hcp.intersect(Range::new(r.lo - b.hi, r.hi - b.lo));
        }
    }

    /// Lengths from a bound on the length points: with at most `m`, no
    /// suit is longer than four plus `m` less what the other suits surely
    /// add; with at least `m`, a suit must make up what the others cannot.
    fn narrow_length_points(&mut self, r: Range) {
        let excess = |x: i32| (x - 4).max(0);
        for i in 0..4 {
            let others_lo: i32 = (0..4)
                .filter(|&j| j != i)
                .map(|j| excess(self.len[j].lo))
                .sum();
            let others_hi: i32 = (0..4)
                .filter(|&j| j != i)
                .map(|j| excess(self.len[j].hi))
                .sum();
            // Below four only when the bound is already contradicted (the
            // declarer-point intersection has emptied the range then).
            self.len[i].hi = self.len[i].hi.min(4 + r.hi - others_lo);
            let need = r.lo - others_hi;
            if need > 0 {
                self.len[i].lo = self.len[i].lo.max(4 + need);
            }
        }
    }

    fn contradiction() -> Bounds {
        Bounds {
            hcp: Range::new(1, 0),
            ..SeatKnowledge::unknown(Valuation::default()).bounds()
        }
    }

    fn hull(&self, o: &Bounds) -> Bounds {
        if self.is_contradiction() {
            return o.clone();
        }
        if o.is_contradiction() {
            return self.clone();
        }
        let mut k = self.clone();
        k.hon = match (&self.hon, &o.hon) {
            (Some(a), Some(b)) if a == b => Some(a.clone()),
            (Some(a), Some(b)) => Some(Arc::new(a.or(b))),
            _ => None,
        };
        k.hcp = self.hcp.hull(o.hcp);
        for i in 0..4 {
            k.len[i] = self.len[i].hull(o.len[i]);
        }
        for i in 0..2 {
            k.pts[i] = self.pts[i].hull(o.pts[i]);
        }
        for i in 0..4 {
            k.tp[i] = self.tp[i].hull(o.tp[i]);
        }
        k.dp = self.dp.hull(o.dp);
        k.balanced = if self.balanced == o.balanced {
            self.balanced
        } else {
            Tri::Unknown
        };
        k.freak = if self.freak == o.freak {
            self.freak
        } else {
            Tri::Unknown
        };
        k
    }

    fn range_mut(&mut self, attr: Attr) -> &mut Range {
        match attr {
            Attr::Hcp => &mut self.hcp,
            Attr::Len(s) => &mut self.len[s],
            Attr::Pts(i) => &mut self.pts[i],
            Attr::Tp(s) => &mut self.tp[s],
            Attr::Dp => &mut self.dp,
        }
    }
}

#[derive(Clone, Copy)]
enum Attr {
    Hcp,
    Len(usize),
    /// Total points (0 notrump, 1 suit): kept in quarters, compared by
    /// whole points.
    Pts(usize),
    /// Support points with one suit as trump, in whole points.
    Tp(usize),
    /// Declarer points, `hcp + length_points` written together.
    Dp,
}

/// A term of a comparison as `narrow` sees it: one attribute, the length
/// points alone (not stored: they bound the lengths), or a sum of suit
/// lengths (`S + H >= 9`).
#[derive(Clone)]
enum Term {
    One(Attr),
    LengthPoints,
    Lengths(Vec<usize>),
}

/// One summand of `sum_of`.
#[derive(Clone, Copy)]
enum Part {
    A(Attr),
    LengthPoints,
}

fn attr_of(e: &Expr) -> Option<Attr> {
    let Expr::Path { path } = e else { return None };
    if path.len() != 1 {
        return None;
    }
    // `tp(S)`: the suit is a literal by the time a `shows` is recorded, a
    // bound variable having been substituted by `eval::term`.
    if let Some(args) = &path[0].args {
        if path[0].name == "tp" && args.len() == 1 {
            if let Expr::Path { path: arg } = &args[0] {
                if arg.len() == 1 {
                    return suit_index(&arg[0].name).map(Attr::Tp);
                }
            }
        }
        return None;
    }
    match path[0].name.as_str() {
        "hcp" => Some(Attr::Hcp),
        "points" => Some(Attr::Pts(0)),
        "suit_points" => Some(Attr::Pts(1)),
        n => suit_index(n).map(Attr::Len),
    }
}

/// The attributes added up in `e`, and the constant: `hcp +
/// length_points - 1` is `([hcp, length points], -1)`. `None` when an
/// attribute is taken away or anything else appears.
fn sum_of(e: &Expr) -> Option<(Vec<Part>, i32)> {
    use bidspec::ast::ArithOp;
    match e {
        Expr::Arith { arith, lhs, rhs } => {
            let (mut l, lk) = sum_of(lhs)?;
            let (r, rk) = sum_of(rhs)?;
            if *arith == ArithOp::Add {
                l.extend(r);
                Some((l, lk + rk))
            } else if r.is_empty() {
                Some((l, lk - rk))
            } else {
                None
            }
        }
        Expr::Int { value } => Some((vec![], *value as i32)),
        Expr::Path { path }
            if path.len() == 1 && path[0].args.is_none() && path[0].name == "length_points" =>
        {
            Some((vec![Part::LengthPoints], 0))
        }
        _ => attr_of(e).map(|a| (vec![Part::A(a)], 0)),
    }
}

/// `e` as a term `narrow` can bound, and the constant added to it:
/// `hcp + length_points + 2` is declarer points plus 2, `S + 4` spades
/// plus 4, `S + H` a sum of lengths.
fn linear(e: &Expr) -> Option<(Term, i32)> {
    let (parts, k) = sum_of(e)?;
    let term = match parts.as_slice() {
        [Part::A(a)] => Term::One(*a),
        [Part::LengthPoints] => Term::LengthPoints,
        [Part::A(Attr::Hcp), Part::LengthPoints] | [Part::LengthPoints, Part::A(Attr::Hcp)] => {
            Term::One(Attr::Dp)
        }
        many if many.len() > 1 => Term::Lengths(
            many.iter()
                .map(|p| match p {
                    Part::A(Attr::Len(s)) => Some(*s),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()?,
        ),
        _ => return None,
    };
    Some((term, k))
}

fn int_of(e: &Expr) -> Option<i32> {
    match e {
        Expr::Int { value } => Some(*value as i32),
        _ => None,
    }
}

fn flip(op: CmpOp) -> CmpOp {
    match op {
        CmpOp::Lt => CmpOp::Gt,
        CmpOp::Le => CmpOp::Ge,
        CmpOp::Gt => CmpOp::Lt,
        CmpOp::Ge => CmpOp::Le,
        o => o,
    }
}

fn negate(op: CmpOp) -> CmpOp {
    match op {
        CmpOp::Eq => CmpOp::Ne,
        CmpOp::Ne => CmpOp::Eq,
        CmpOp::Lt => CmpOp::Ge,
        CmpOp::Le => CmpOp::Gt,
        CmpOp::Gt => CmpOp::Le,
        CmpOp::Ge => CmpOp::Lt,
    }
}

/// `apply_const` for an attribute; points compare by whole points, so a
/// bound n covers quarters 4n..=4n+3.
fn apply_attr(attr: Attr, r: Range, op: CmpOp, n: i32) -> Range {
    match attr {
        Attr::Pts(_) => match op {
            CmpOp::Eq => r.intersect(Range::new(4 * n, 4 * n + 3)),
            CmpOp::Ne => r,
            CmpOp::Lt => apply_const(r, CmpOp::Lt, 4 * n),
            CmpOp::Le => apply_const(r, CmpOp::Le, 4 * n + 3),
            CmpOp::Gt => apply_const(r, CmpOp::Gt, 4 * n + 3),
            CmpOp::Ge => apply_const(r, CmpOp::Ge, 4 * n),
        },
        _ => apply_const(r, op, n),
    }
}

fn apply_const(r: Range, op: CmpOp, n: i32) -> Range {
    match op {
        CmpOp::Eq => r.intersect(Range::point(n)),
        CmpOp::Ne => {
            let mut r = r;
            if r.lo == n {
                r.lo += 1;
            }
            if r.hi == n {
                r.hi -= 1;
            }
            r
        }
        CmpOp::Lt => r.intersect(Range::new(i32::MIN, n - 1)),
        CmpOp::Le => r.intersect(Range::new(i32::MIN, n)),
        CmpOp::Gt => r.intersect(Range::new(n + 1, i32::MAX)),
        CmpOp::Ge => r.intersect(Range::new(n, i32::MAX)),
    }
}

/// The per-suit hull of the length vectors (C D H S, summing to 13, inside
/// `len`) whose sorted distribution matches `pattern` (as
/// `Facts::shape_matches`: `5422`, `5-4-2-2`, `5-5-x-x`). `None` when no
/// vector fits; `len` itself when the pattern does not parse.
fn shape_hull(len: &[Range; 4], pattern: &str) -> Option<[Range; 4]> {
    let parts: Vec<&str> = if pattern.contains('-') {
        pattern.split('-').collect()
    } else {
        pattern.split("").filter(|s| !s.is_empty()).collect()
    };
    if parts.len() != 4 {
        return Some(*len);
    }
    let mut want = [None; 4];
    for (i, p) in parts.iter().enumerate() {
        if *p != "x" {
            match p.parse::<i32>() {
                Ok(n) => want[i] = Some(n),
                Err(_) => return Some(*len),
            }
        }
    }
    let lo = |i: usize| len[i].lo.max(0);
    let hi = |i: usize| len[i].hi.min(13);
    let mut out: Option<[Range; 4]> = None;
    for c in lo(0)..=hi(0) {
        for d in lo(1)..=hi(1).min(13 - c) {
            for h in lo(2)..=hi(2).min(13 - c - d) {
                let s = 13 - c - d - h;
                if s < lo(3) || s > hi(3) {
                    continue;
                }
                let v = [c, d, h, s];
                let mut dist = v;
                dist.sort_by(|a, b| b.cmp(a));
                if (0..4).any(|i| want[i].is_some_and(|n| n != dist[i])) {
                    continue;
                }
                out = Some(match out {
                    None => v.map(Range::point),
                    Some(o) => std::array::from_fn(|i| o[i].hull(Range::point(v[i]))),
                });
            }
        }
    }
    out
}

/// Does a hand of these lengths match `pattern` (`Facts::shape_matches`)?
pub(crate) fn shape_possible(len: &[Range; 4], pattern: &str) -> Tri {
    match shape_hull(len, pattern) {
        None => Tri::False,
        // With every length settled, the hull of the one vector is itself.
        Some(_) if len.iter().all(|r| r.lo == r.hi) => Tri::True,
        Some(_) => Tri::Unknown,
    }
}

/// The length points the lengths allow, and what shortness adds to the HCP
/// with each suit as trump (`derived`).
pub(crate) fn lengths_of(len: &[Range; 4], freak: Tri) -> (Range, [Range; 4]) {
    let d = derived(len, freak);
    (d.lp, d.bonus)
}

/// Narrow `k` by `e` (or by its negation when `positive` is false).
fn narrow(k: Bounds, e: &Expr, positive: bool) -> Bounds {
    let mut out = k;
    // A condition on honours alone narrows the honour set, exactly.
    let (sure, maybe) = honours::singles(&out.len);
    if let Some(set) = out
        .track_hon
        .then(|| honours::condition_set(e, sure, maybe))
        .flatten()
    {
        if positive {
            out.narrow_honours(&set);
        } else {
            out.narrow_honours(&set.not());
        }
        out.normalize();
        return out;
    }
    // `hcp - hcp_in(s)` against a number: the HCP outside suit `s`. Read as
    // HCP with the honours `s` can still hold added to the top end.
    if positive {
        if let Some(r) = rewrite_hcp_outside(&out, e) {
            return narrow(out, &r, true);
        }
    }
    match e {
        Expr::And { all } if positive => {
            for sub in all {
                out = narrow(out, sub, true);
            }
            // A second pass lets later conjuncts tighten earlier relations.
            for sub in all {
                out = narrow(out, sub, true);
            }
        }
        Expr::Or { any } if !positive => {
            for sub in any {
                out = narrow(out, sub, false);
            }
        }
        Expr::And { all } => {
            // not (a and b) = not a or not b
            if all.is_empty() {
                return Bounds::contradiction();
            }
            return hull_of(out, all.iter().map(|sub| (sub, false)));
        }
        Expr::Or { any } => {
            if any.is_empty() {
                return Bounds::contradiction();
            }
            return hull_of(out, any.iter().map(|sub| (sub, true)));
        }
        Expr::Not { expr } => return narrow(out, expr, !positive),
        Expr::Cmp { cmp, lhs, rhs } => {
            let op = if positive { *cmp } else { negate(*cmp) };
            // A term plus constants against a number: a bare attribute, a
            // resolved partnership sum (`S + 4 >= 8`: four or more),
            // declarer points (`hcp + length_points >= 12`).
            if let (Some((t, k)), Some(n)) = (linear(lhs), int_of(rhs)) {
                constrain(&mut out, &t, op, n - k);
                out.normalize();
                return out;
            }
            if let (Some(n), Some((t, k))) = (int_of(lhs), linear(rhs)) {
                constrain(&mut out, &t, flip(op), n - k);
                out.normalize();
                return out;
            }
            match (attr_of(lhs), attr_of(rhs)) {
                // Relations between two attributes (S>=H); not for points,
                // which are in different units.
                (Some(a), Some(b)) if !matches!(a, Attr::Pts(_)) && !matches!(b, Attr::Pts(_)) => {
                    let (ra, rb) = (*out.range_mut(a), *out.range_mut(b));
                    let (na, nb) = match op {
                        CmpOp::Ge => (
                            ra.intersect(Range::new(rb.lo, i32::MAX)),
                            rb.intersect(Range::new(i32::MIN, ra.hi)),
                        ),
                        CmpOp::Gt => (
                            ra.intersect(Range::new(rb.lo + 1, i32::MAX)),
                            rb.intersect(Range::new(i32::MIN, ra.hi - 1)),
                        ),
                        CmpOp::Le => (
                            ra.intersect(Range::new(i32::MIN, rb.hi)),
                            rb.intersect(Range::new(ra.lo, i32::MAX)),
                        ),
                        CmpOp::Lt => (
                            ra.intersect(Range::new(i32::MIN, rb.hi - 1)),
                            rb.intersect(Range::new(ra.lo + 1, i32::MAX)),
                        ),
                        CmpOp::Eq => (ra.intersect(rb), rb.intersect(ra)),
                        CmpOp::Ne => (ra, rb),
                    };
                    *out.range_mut(a) = na;
                    *out.range_mut(b) = nb;
                }
                _ => {}
            }
        }
        Expr::InRange { expr, lo, hi } => {
            if let (Some((t, k)), Some(lo), Some(hi)) = (linear(expr), int_of(lo), int_of(hi)) {
                let (lo, hi) = (lo - k, hi - k);
                if positive {
                    constrain(&mut out, &t, CmpOp::Ge, lo);
                    constrain(&mut out, &t, CmpOp::Le, hi);
                } else {
                    // Below or above: the hull of the two, each narrowed
                    // through to the other ranges first.
                    let mut below = out.clone();
                    constrain(&mut below, &t, CmpOp::Lt, lo);
                    below.normalize();
                    let mut above = out;
                    constrain(&mut above, &t, CmpOp::Gt, hi);
                    above.normalize();
                    return below.hull(&above);
                }
            }
        }
        Expr::InSet { expr, values } => {
            if let (Some(a), true) = (attr_of(expr), positive) {
                let r = out.range_mut(a);
                let hull = values
                    .iter()
                    .map(|v| r.intersect(Range::point(*v as i32)))
                    .fold(Range::new(1, 0), |acc, x| acc.hull(x));
                *r = hull;
            }
        }
        // A shape pattern (`shape 5-4-2-2`, `shape 5-5-x-x`): each suit's
        // length is the hull over the length vectors the pattern and the
        // known ranges allow. Its negation narrows nothing.
        Expr::Shape { pattern } if positive => match shape_hull(&out.len, pattern) {
            Some(h) => {
                for i in 0..4 {
                    out.len[i] = out.len[i].intersect(h[i]);
                }
            }
            None => return Bounds::contradiction(),
        },
        Expr::Path { path } if path.len() == 1 && path[0].name == "balanced" => {
            let want = Tri::from_bool(positive);
            if out.balanced == want.negate() {
                return Bounds::contradiction();
            }
            out.balanced = want;
        }
        _ => {}
    }
    out.normalize();
    out
}

/// The suit `s` of `hcp - hcp_in(s)`.
fn hcp_outside_suit(e: &Expr) -> Option<usize> {
    use bidspec::ast::ArithOp;
    let Expr::Arith {
        arith: ArithOp::Sub,
        lhs,
        rhs,
    } = e
    else {
        return None;
    };
    let is_hcp = matches!(&**lhs, Expr::Path { path } if path.len() == 1
        && path[0].args.is_none() && path[0].name == "hcp");
    if !is_hcp {
        return None;
    }
    let Expr::Path { path } = &**rhs else {
        return None;
    };
    if path.len() != 1 || path[0].name != "hcp_in" {
        return None;
    }
    match path[0].args.as_deref() {
        Some([Expr::Path { path: a }]) if a.len() == 1 => suit_index(&a[0].name),
        _ => None,
    }
}

/// The most HCP a hand can hold in suit `s` given what is known: by its
/// length (a singleton A 4, a doubleton AK 7, else 10), and by the A K Q J
/// the honour set allows.
fn hcp_in_max(b: &Bounds, s: usize) -> i32 {
    let by_len = match b.len[s].hi {
        i32::MIN..=0 => 0,
        1 => 4,
        2 => 7,
        _ => 10,
    };
    let by_hon = b
        .hon
        .as_ref()
        .filter(|_| b.track_hon)
        .and_then(|h| {
            h.range_of(|x| {
                let c = |r: u32| ((x >> (4 * s + r as usize)) & 1) as i32;
                4 * c(0) + 3 * c(1) + 2 * c(2) + c(3)
            })
        })
        .map(|r| r.hi);
    by_hon.map_or(by_len, |v| v.min(by_len))
}

/// `hcp - hcp_in(s) <op> n` or `= lo..hi` as a condition on HCP alone: the
/// low end as written (`hcp_in` is not negative), the high end plus the
/// most the suit can hold. `None` for any other expression.
fn rewrite_hcp_outside(b: &Bounds, e: &Expr) -> Option<Expr> {
    let hcp = || Box::new(crate::eval::path_expr("hcp"));
    let int = |v: i64| Box::new(Expr::Int { value: v });
    match e {
        Expr::InRange { expr, lo, hi } => {
            let s = hcp_outside_suit(expr)?;
            let (lo, hi) = (int_of(lo)? as i64, int_of(hi)? as i64);
            Some(Expr::InRange {
                expr: hcp(),
                lo: int(lo),
                hi: int(hi + hcp_in_max(b, s) as i64),
            })
        }
        Expr::Cmp { cmp, lhs, rhs } => {
            let s = hcp_outside_suit(lhs)?;
            let n = int_of(rhs)? as i64;
            let m = hcp_in_max(b, s) as i64;
            let (cmp, n) = match cmp {
                CmpOp::Ge | CmpOp::Gt => (*cmp, n),
                CmpOp::Le => (CmpOp::Le, n + m),
                CmpOp::Lt => (CmpOp::Lt, n + m),
                CmpOp::Eq => {
                    return Some(Expr::InRange {
                        expr: hcp(),
                        lo: int(n),
                        hi: int(n + m),
                    })
                }
                CmpOp::Ne => return None,
            };
            Some(Expr::Cmp {
                cmp,
                lhs: hcp(),
                rhs: int(n),
            })
        }
        _ => None,
    }
}

/// Is `e` held exactly by the ranges once narrowed by it: a conjunction
/// of bounds on HCP, a suit length, a kind of points, support points or
/// declarer points, and balance? A hand inside the ranges then satisfies
/// it, so a filter over hands may skip it.
pub fn held_by_ranges(e: &Expr) -> bool {
    let exact = |t: Option<(Term, i32)>| matches!(t, Some((Term::One(_), _)));
    match e {
        Expr::And { all } => all.iter().all(held_by_ranges),
        Expr::Cmp { cmp, lhs, rhs } => {
            *cmp != CmpOp::Ne
                && ((exact(linear(lhs)) && int_of(rhs).is_some())
                    || (int_of(lhs).is_some() && exact(linear(rhs))))
        }
        Expr::InRange { expr, lo, hi } => {
            exact(linear(expr)) && int_of(lo).is_some() && int_of(hi).is_some()
        }
        Expr::Path { path } => path.len() == 1 && path[0].name == "balanced",
        Expr::Not { expr } => {
            matches!(&**expr, Expr::Path { path } if path.len() == 1 && path[0].name == "balanced")
        }
        _ => false,
    }
}

/// Bound `t op n` into `out` (before `normalize` carries it through).
fn constrain(out: &mut Bounds, t: &Term, op: CmpOp, n: i32) {
    match t {
        Term::One(a) => {
            let r = out.range_mut(*a);
            *r = apply_attr(*a, *r, op, n);
        }
        Term::LengthPoints => {
            if op != CmpOp::Ne {
                let r = apply_const(Range::new(0, MAX_LENGTH_POINTS), op, n);
                if r.is_empty() {
                    *out = Bounds::contradiction();
                } else {
                    out.narrow_length_points(r);
                }
            }
        }
        Term::Lengths(suits) => {
            // Each length is at least the sum's floor less what the
            // others can hold, at most its ceiling less what they must.
            let r = apply_const(Range::new(0, 13 * suits.len() as i32), op, n);
            if op == CmpOp::Ne {
                return;
            }
            for (i, &s) in suits.iter().enumerate() {
                let others = suits.iter().enumerate().filter(|&(j, _)| j != i);
                let lo: i32 = others.clone().map(|(_, &o)| out.len[o].lo).sum();
                let hi: i32 = others.map(|(_, &o)| out.len[o].hi).sum();
                out.len[s] = out.len[s].intersect(Range::new(r.lo - hi, r.hi - lo));
            }
        }
    }
}

/// Does narrowing `e` take a hull of cases, or relate two attributes?
/// Interval reasoning loses what such a constraint implies through the
/// deck (`shave`); for the others it is already as tight as shaving.
fn has_cases(e: &Expr, positive: bool) -> bool {
    match e {
        Expr::Or { any } => positive || any.iter().any(|s| has_cases(s, false)),
        Expr::And { all } => !positive || all.iter().any(|s| has_cases(s, true)),
        Expr::Not { expr } => has_cases(expr, !positive),
        Expr::InRange { .. } => !positive,
        Expr::Cmp { lhs, rhs, .. } => int_of(lhs).is_none() && int_of(rhs).is_none(),
        _ => false,
    }
}

/// Suit lengths the constraints rule out, one value at a time: a length
/// at an end of its range goes when the ranges with that length fixed
/// cannot satisfy one of the constraints (only those `has_cases` picks:
/// for the rest the ranges already say all they imply). This catches
/// what the hull of a disjunction and pairwise suit relations lose
/// through the deck: the 1♣ opening shows `C>D |
/// (C=3, D=3)` with neither major above four (or shorter than clubs), and
/// though no one of those bounds clubs, clubs of two or fewer leave the
/// four suits short of thirteen, so clubs are three or more. Sound
/// because `narrow` is: only a length no hand within the ranges can hold
/// goes.
fn shave<'a>(b: Bounds, constraints: impl Iterator<Item = &'a Expr>) -> Bounds {
    let cases: Vec<&Expr> = constraints.filter(|e| has_cases(e, true)).collect();
    if cases.is_empty() {
        return b;
    }
    let fails = |b: &Bounds, i: usize, v: i32| {
        let mut p = b.clone();
        p.len[i] = Range::point(v);
        p.normalize();
        p.is_contradiction()
            || cases
                .iter()
                .any(|e| narrow(p.clone(), e, true).is_contradiction())
    };
    let orig = b.clone();
    let mut b = b;
    // Each length narrowed lets the others narrow; a second round
    // settles nearly all of it.
    for _ in 0..2 {
        let before = b.len;
        for i in 0..4 {
            while b.len[i].lo < b.len[i].hi && fails(&b, i, b.len[i].lo) {
                b.len[i].lo += 1;
            }
            while b.len[i].lo < b.len[i].hi && fails(&b, i, b.len[i].hi) {
                b.len[i].hi -= 1;
            }
            // Shaved to one length: if that fails too, nothing holds.
            if b.len[i] != before[i] && b.len[i].lo == b.len[i].hi && fails(&b, i, b.len[i].lo) {
                return orig;
            }
        }
        if b.len == before {
            break;
        }
        b.normalize();
    }
    // Calls whose meanings cannot all hold (a misread auction) shave to
    // nothing: keep the ranges interval reasoning left, as before.
    if b.is_contradiction() {
        orig
    } else {
        b
    }
}

/// `narrow(x, c)`, where `x` is one branch of a disjunction being narrowed
/// (`branch`). A disjunction `c` is narrowed branch by branch with `branch`
/// applied again inside each, so a relation the ranges cannot hold (`S>H`)
/// still cuts every branch of `c` (`S>H`, then `S>=5 | (H>=4, S>=4)`).
fn narrow_within(x: &Bounds, c: &Expr, branch: (&Expr, bool)) -> Bounds {
    match branches(c) {
        Some(bs) => {
            let mut acc = Bounds::contradiction();
            for (sub, pos) in &bs {
                let y = narrow(x.clone(), sub, *pos);
                if y.is_contradiction() {
                    continue;
                }
                let y = narrow(y, branch.0, branch.1);
                if !y.is_contradiction() {
                    acc = acc.hull(&y);
                }
            }
            acc
        }
        None => narrow(x.clone(), c, true),
    }
}

/// The cases a constraint splits into, each with the sign it is narrowed
/// by: a disjunction (`a | b`), a denied conjunction (`!(a, b)`, "not a or
/// not b"), or a conjunction with a disjunction among its terms (`(a | b),
/// c`, which is `a, c` or `b, c`; the first such term is split). `None`
/// for anything else.
fn branches(e: &Expr) -> Option<Vec<(Expr, bool)>> {
    match e {
        Expr::Or { any } if any.len() > 1 => Some(any.iter().map(|x| (x.clone(), true)).collect()),
        Expr::Not { expr } => match &**expr {
            Expr::And { all } if all.len() > 1 => {
                Some(all.iter().map(|x| (x.clone(), false)).collect())
            }
            _ => None,
        },
        Expr::And { all } => {
            let at = all
                .iter()
                .position(|x| matches!(x, Expr::Or { any } if any.len() > 1))?;
            let Expr::Or { any } = &all[at] else {
                return None;
            };
            Some(
                any.iter()
                    .map(|alt| {
                        let mut terms = all.clone();
                        terms[at] = alt.clone();
                        (Expr::And { all: terms }, true)
                    })
                    .collect(),
            )
        }
        _ => None,
    }
}

fn hull_of<'a>(k: Bounds, branches: impl Iterator<Item = (&'a Expr, bool)>) -> Bounds {
    let mut acc = Bounds::contradiction();
    for (e, pos) in branches {
        acc = acc.hull(&narrow(k.clone(), e, pos));
    }
    acc
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expr(s: &str) -> Expr {
        let src = format!("module t \"t\"\n\nwhen opening\n  P \"x\" shows {s}\n");
        bidspec::parse(&src, "t").unwrap().contexts[0].rules[0]
            .shows
            .clone()
            .unwrap()
    }

    /// `relay.controls` leaves a singleton king out, reading the lengths
    /// the same call showed (they are added before its honours).
    #[test]
    fn relay_controls_leave_out_a_singleton_king() {
        // 4=4=4=1 with a king-alone club suit allowed: exactly 3 relay
        // controls cannot be A+K+K with the club king bare.
        let shape = "S=4, H=4, D=4, C=1";
        let rc = format!("relay_count({})", crate::relay::testing::id());
        let mut k = SeatKnowledge::default();
        assert!(k.add_meaning(expr(shape), 0));
        k.add_honours(expr(&format!("{shape}, {rc} = 0")));
        // No ace, and no king outside the singleton: a bare club king is
        // allowed (it counts nothing), a king elsewhere is not.
        let h = k.honours(0);
        assert!(h.contains(honours::card_bit(0, 1)));
        assert!(!h.contains(honours::card_bit(3, 1)));
        assert!(!h.contains(honours::card_bit(0, 0)));
        // With the lengths unsettled the club king counts as an upper bound.
        let mut open = SeatKnowledge::default();
        open.add_honours(expr(&format!("{rc} = 0")));
        assert!(open.honours(0).contains(honours::card_bit(0, 1)));
        // The plain `controls` counts it.
        let mut plain = SeatKnowledge::default();
        assert!(plain.add_meaning(expr(shape), 0));
        plain.add_honours(expr(&format!("{shape}, controls = 0")));
        assert!(!plain.honours(0).contains(honours::card_bit(0, 1)));
    }

    #[test]
    fn losers_from_honours_and_lengths() {
        // Nothing known: anything from no loser to three a suit.
        let k = SeatKnowledge::default();
        assert_eq!(k.honest_losers(0), Range::new(0, 12));
        // All four aces: at most two losers a suit, none in a singleton.
        let mut k = SeatKnowledge::default();
        k.add_honours(expr("keycards(N) = 4"));
        assert_eq!(k.honest_losers(0), Range::new(0, 8));
        // AKQ of spades: no spade loser.
        k.add_honours(expr("has(K,S), has(Q,S)"));
        assert_eq!(k.honest_losers(0).hi, 6);
        // The likely ends narrow it, within the honest range.
        k.likely = Some(Likely {
            hcp: Range::new(0, 40),
            pts: [Range::new(0, 40); 2],
            losers: Range::new(3, 9),
        });
        assert_eq!(k.losers(0), Range::new(3, 6));
    }

    /// `hcp - hcp_in(s)` is read as HCP: the range's low end as written, the
    /// high end plus what the suit can hold (a void nothing, a singleton an
    /// ace, a longer suit more).
    #[test]
    fn hcp_outside_a_suit_is_read_as_hcp() {
        let mut void = SeatKnowledge::default();
        assert!(void.add(expr("S=0, hcp - hcp_in(S) = 10..12")));
        assert_eq!((void.hcp.lo, void.hcp.hi), (10, 12));
        let mut single = SeatKnowledge::default();
        assert!(single.add(expr("S<=1, hcp - hcp_in(S) = 10..12")));
        assert_eq!((single.hcp.lo, single.hcp.hi), (10, 16));
        let mut open = SeatKnowledge::default();
        assert!(open.add(expr("S>=4, hcp - hcp_in(S) >= 10")));
        assert_eq!(open.hcp.lo, 10);
        let mut atmost = SeatKnowledge::default();
        assert!(atmost.add(expr("S<=1, hcp - hcp_in(S) <= 12")));
        assert_eq!(atmost.hcp.hi, 16);
    }

    #[test]
    fn oracle_view_pins_the_hand_and_falls_back_on_a_contradiction() {
        let hand = bridge_types::Hand::from_pbn("AK52.KJ7.Q94.K83").unwrap();
        let f = Facts::new(&hand);
        let k = SeatKnowledge::default().oracle_view(&f, 0);
        assert_eq!(k.hcp.as_point(), Some(f.hcp));
        assert_eq!(k.len.map(|r| r.as_point()), f.len.map(Some));
        assert!(!k.is_contradiction());
        // Within one: a range around the truth.
        let k1 = SeatKnowledge::default().oracle_view(&f, 1);
        assert_eq!((k1.hcp.lo, k1.hcp.hi), (f.hcp - 1, f.hcp + 1));
        // The normal read stands when the view cannot be counted: a hand
        // with the point counts out of range (none here), so check that the
        // default is what a non-contradictory read returns.
        assert_ne!(k, SeatKnowledge::default());
    }

    #[test]
    fn narrows_a_partnership_sum() {
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("S + 4 >= 8")));
        assert_eq!(k.len[3].lo, 4);
        assert!(k.add(expr("H + 3 + 1 - 1 = 8")));
        assert_eq!((k.len[2].lo, k.len[2].hi), (5, 5));
        assert!(k.add(expr("points + 15 <= 24")));
        assert_eq!(k.whole_points(0).hi, 9);
    }

    #[test]
    fn narrows_ranges_and_balance() {
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("hcp=15..17, balanced")));
        assert_eq!(k.hcp, Range::new(15, 17));
        assert_eq!(k.len[3], Range::new(2, 5));
        assert!(k.add(expr("H>=4, S<=3")));
        assert_eq!(k.len[2], Range::new(4, 5));
        assert_eq!(k.len[3], Range::new(2, 3));
    }

    #[test]
    fn a_raise_records_support_points_and_bounds_the_high_cards() {
        let mut k = SeatKnowledge::default();
        // A limit raise: support points and nothing else, which used to
        // leave partner's strength completely unknown.
        assert!(k.add(expr("tp(S)=10..12, S>=4")));
        assert_eq!(k.tp[3], Range::new(10, 12));
        assert_eq!(k.hcp.hi, 12, "support points are at least the high cards");
        // Only spades were agreed; hearts keep the bound the high cards
        // and the possible heart length imply.
        assert_eq!(k.tp[2].lo, k.hcp.lo);
        assert!(k.tp[2].hi > k.hcp.hi && k.tp[2].hi <= k.hcp.hi + k.len[2].hi);
        // Support points never fall below the high cards.
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("hcp>=13")));
        assert_eq!(k.tp[3].lo, 13);
    }

    #[test]
    fn negation_and_disjunction() {
        let mut k = SeatKnowledge::default();
        k.add(expr("hcp=12..21"));
        // Denies "15-17 and balanced": nothing narrows until balance is known.
        k.add(Expr::Not {
            expr: Box::new(expr("hcp=15..17, balanced")),
        });
        assert_eq!(k.hcp, Range::new(12, 21));
        k.add(expr("balanced"));
        // Now the denial collapses: hcp is 12-14 or 18-21, whose hull is 12-21.
        assert_eq!(k.hcp, Range::new(12, 21));
        // Relations between suits.
        let mut k = SeatKnowledge::default();
        k.add(expr("S>=5, S>=H, H>=5"));
        assert_eq!(k.len[3].lo, 5);
        // Seven hearts would need seven spades: the deck says six.
        assert_eq!(k.len[2], Range::new(5, 6));
    }

    /// Total points raise the HCP floor by what length can add at most,
    /// given the known lengths (and the deck), and the HCP floor raises
    /// the points. Soundness on random hands: eval.rs,
    /// `knowledge_soundness`.
    #[test]
    fn points_and_hcp_bound_each_other() {
        // A 2♥ overcall, 12+ total points, with the shape pinned: six
        // hearts and nothing else beyond four make two length points.
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("H=6, S<=3, D<=3, C<=4, hcp+length_points>=12")));
        assert_eq!(k.hcp.lo, 10);
        assert_eq!(k.dp.lo, 12);
        assert_eq!(k.whole_points(0).lo, 12, "declarer points feed `points`");
        // Five or six hearts, no other suit beyond four: one or two.
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("H>=5, hcp+length_points>=12")));
        assert!(k.hcp.lo < 10, "a long suit could make the points");
        assert!(k.add(expr("H<=6, S<=4, D<=4, C<=4")));
        assert_eq!(k.hcp.lo, 10, "earlier constraints narrow again");
        // A known HCP floor and a six-card suit: 17+ declarer points.
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("hcp>=15, H>=6")));
        assert_eq!(k.dp.lo, 17);
        assert_eq!(k.whole_points(1).lo, 16, "suit points: half a point a card");
        // Total points by BBA's count (no length at notrump): tens only.
        let bba = Valuation {
            nt_length: 0,
            ..Valuation::default()
        };
        let mut k = SeatKnowledge::with_valuation(bba);
        assert!(k.add(expr("points>=13")));
        assert_eq!(k.hcp.lo, 11, "four tens at a half");
        // The default count adds length, so a 10-HCP hand can hold more
        // than 12 points (the old bound assumed tens only).
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("hcp<=10")));
        // Four length points at most: no normal pattern has more.
        assert!(k.pts[0].hi >= 4 * 10 + 8 + 4 * 4);
    }

    #[test]
    fn declarer_points_bound_the_lengths() {
        // 13+ with at most 10 HCP: three length points, only clubs left.
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("hcp<=10, S<=4, H<=4, D<=4, hcp+length_points>=13")));
        assert_eq!(k.len[0].lo, 7);
        // No length points: no suit beyond four.
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("length_points<=0")));
        assert!(k.len.iter().all(|r| r.hi == 4));
        // A sum of lengths.
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("S+H>=9, S<=4")));
        assert_eq!(k.len[2].lo, 5);
        // An in-range of declarer points narrows both ends.
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("hcp+length_points=9..11, H=4, S=3, D=3, C=3")));
        assert_eq!(k.hcp, Range::new(9, 11));
    }

    #[test]
    fn support_points_bound_the_high_cards_from_below() {
        // 19+ support points with five trumps and no side suit shorter
        // than two: eight side cards make two doubletons at most (2-2-4),
        // two points.
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("tp(H)>=19, H=5, S>=2, D>=2, C>=2")));
        assert_eq!(k.hcp.lo, 17);
        // Shortness is capped by the trumps: three trumps add three.
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("tp(S)>=12, S=3")));
        assert_eq!(k.hcp.lo, 9);
    }

    #[test]
    fn each_branch_of_a_disjunction_is_narrowed_by_the_earlier_calls() {
        // 1S said spades beat hearts, or five spades. New minor forcing
        // shows five spades, or four of each major. The second branch
        // is five spades too once the 1S response is applied to it.
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("S>H | S>=5")));
        assert!(k.add(expr("S>=5 | (H>=4, S>=4)")));
        assert_eq!(k.len[3].lo, 5, "not the hull's four");
        // Written the other way round, the same.
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("S>=5 | (H>=4, S>=4)")));
        assert!(k.add(expr("S>H | S>=5")));
        assert_eq!(k.len[3].lo, 5);
        // As the rules write them: a conjunction with a disjunction among
        // its terms (the 1S response, then new minor forcing).
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("S>=4, hcp>=6, S>D | S>=5, S>H | S>=5, S>=H")));
        assert!(k.add(expr("S>=5 | H>=4, points>=11")));
        assert_eq!(k.len[3].lo, 5, "five spades, not 4-8");
        assert_eq!(k.hcp.lo, 6);
        // A branch an earlier call rules out leaves the others whole.
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("S<=3")));
        assert!(k.add(expr("S>=5 | (H>=4, D>=4)")));
        assert_eq!((k.len[2].lo, k.len[1].lo), (4, 4));
        // A denial is a disjunction of negations: not (five spades with
        // 15+) after four spades is nothing yet, after five spades caps.
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("S>=5")));
        assert!(k.add(Expr::Not {
            expr: Box::new(expr("S>=5, hcp>=15")),
        }));
        assert_eq!(k.hcp.hi, 14);
    }

    #[test]
    fn a_total_point_branch_collapses() {
        // The takeout double: 12+ and the shape, or 17+ HCP. Limited later
        // to 16 in total points, the power branch is out.
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr(
            "hcp+length_points>=12, ((S>=3, D>=3, C>=3) | hcp>=17)"
        )));
        assert_eq!(k.len[3].lo, 0);
        assert!(k.add(expr("hcp+length_points<=16")));
        assert_eq!((k.len[3].lo, k.len[1].lo, k.len[0].lo), (3, 3, 3));
        // A pass that denies the double caps the HCP at 16: either under
        // 12 in total points, or without the shape and under 17.
        let mut k = SeatKnowledge::default();
        assert!(k.add(Expr::Not {
            expr: Box::new(expr(
                "hcp+length_points>=12, ((S>=3, D>=3, C>=3) | hcp>=17)"
            )),
        }));
        assert_eq!(k.hcp.hi, 16);
    }

    /// The minor openings (base.bid, `may5` resolved true): no one
    /// branch bounds the minor, the deck does.
    #[test]
    fn suit_relations_bound_lengths_through_the_deck() {
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("hcp>=10, C>D | (C=3, D=3), H<=4 | H<C, S<=4 | S<C")));
        assert_eq!(
            k.len[0],
            Range::new(3, 8),
            "1♣: three or more clubs, eight at most"
        );
        assert_eq!(k.len[1].hi, 5, "fewer diamonds than clubs (7-6 is a freak)");
        assert_eq!(
            (k.len[2].hi, k.len[3].hi),
            (5, 5),
            "a major longer than four is shorter than clubs"
        );
        // 1♦: three or more, and never fewer than clubs.
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("D>=3, D>C | D>=4, D>=C, H<=4 | H<D, S<=4 | S<D")));
        assert_eq!(k.len[1].lo, 3);
        assert_eq!(k.len[0].hi, 6, "clubs no longer than diamonds");
        // Three diamonds means 4=4=3=2, so a later heart limit of three
        // makes diamonds four or more (the earlier constraint shaved again).
        assert!(k.add(expr("H<=3")));
        assert_eq!(k.len[1].lo, 4);
        // A relation alone: more clubs than diamonds, with both majors
        // at most four, makes clubs three or more (2C > 2D >= 5).
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("C>D, H<=4, S<=4")));
        assert_eq!(k.len[0].lo, 3);
        // A disjunction takes the hull of its branches, each carried
        // through the deck: four spades and four hearts, or five spades.
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("(S=4, H=4) | (S=5, H<=3), D<=3, C<=3")));
        assert_eq!(k.len[3], Range::new(4, 5));
        assert_eq!(k.len[2], Range::new(2, 4));
    }

    #[test]
    fn shape_patterns_narrow_lengths() {
        // The notrump rules read `balanced | shape 5-4-2-2`: both halves
        // must narrow for the hull to.
        let mut k = SeatKnowledge::default();
        k.add(expr("balanced | shape 5-4-2-2"));
        assert!(k.len.iter().all(|r| *r == Range::new(2, 5)));
        let mut k = SeatKnowledge::default();
        k.add(expr("shape 4-4-4-1, S>=2"));
        assert_eq!(k.len[3], Range::new(4, 4));
        let mut k = SeatKnowledge::default();
        k.add(expr("shape 5-5-x-x"));
        assert_eq!(k.len[0], Range::new(0, 5));
        assert!(!k.add(expr("S>=6")));
    }

    #[test]
    fn a_converted_call_is_read_again_without_its_meaning() {
        // A takeout double of 1D (three or four spades, 12+), a denial, then
        // the doubler's five spades: the double's shape goes, the rest stays.
        let mut k = SeatKnowledge::default();
        assert!(k.add_meaning(expr("S>=3, S<=4, H>=3, hcp>=12"), 1));
        assert!(k.add(expr("!(S>=5, hcp<=16)")));
        assert!(!k.add_meaning(expr("S>=5, hcp>=17"), 5));
        let mut k = k.without_meaning_of(1).unwrap();
        assert!(k.add_meaning(expr("S>=5, hcp>=17"), 5));
        assert_eq!(k.len[3].lo, 5);
        assert_eq!(k.len[2].lo, 0);
        assert!(k.without_meaning_of(1).is_none());
        assert!(k.without_meaning_of(5).is_some());
    }

    #[test]
    fn freak_patterns_are_left_out_until_shown() {
        // Nothing known: no suit beyond eight, at most four length points.
        let k = SeatKnowledge::default();
        assert!(k.len.iter().all(|r| r.hi == 8));
        assert_eq!(k.length_points(), Range::new(0, 4));
        // Seven spades: 7-5-1-0 is normal, 7-6-0-0 is not.
        let mut k = SeatKnowledge::default();
        k.add(expr("S>=7"));
        assert_eq!(k.len[3], Range::new(7, 8));
        assert!(k.len[..3].iter().all(|r| r.hi <= 5));
        // Spades as trump: a void and a singleton (7-5-1-0) at most,
        // capped by the seven trumps.
        assert_eq!(k.tp[3].hi - k.hcp.hi, 7);
        // A freak forced by the lengths is allowed.
        let mut k = SeatKnowledge::default();
        assert!(k.add(expr("S>=7, H>=6")));
        assert_eq!((k.len[3], k.len[2]), (Range::point(7), Range::point(6)));
        assert!(is_freak(&[0, 0, 5, 8]) && !is_freak(&[1, 0, 6, 6]));
    }

    #[test]
    fn contradictions_are_rejected() {
        let mut k = SeatKnowledge::default();
        k.add(expr("hcp<=7"));
        assert!(!k.add(expr("hcp>=10")));
        assert_eq!(k.hcp, Range::new(0, 7));
    }
}
