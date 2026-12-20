//! What is known about a seat's top honours: the set of holdings of the
//! sixteen cards A, K, Q and J in each suit that its calls allow.
//!
//! An answer to an ask shows honours, not ranges: "1 or 4 keycards", "the
//! trump queen and the club king", "no side king". Interval reasoning loses
//! that ("1 or 4" is not 1-4), so honours are kept exactly, as the set of
//! the 65,536 holdings of those sixteen cards a seat may have (a bit each,
//! 8 KB; language 10, jacks added to the earlier A K Q set of 4,096).
//! A constraint over honours alone (`keycards(S) in 1|4`, `has(Q,H)`,
//! `has(J,H)`, `controls - 2 * keycards(N) - has(K,S) = 1`, `quality(D) >=
//! good`) filters the set; disjunctions stay exact. Everything else about
//! the hand stays in the ranges (`knowledge::Bounds`), and the two are tied:
//! the HCP range bounds what the honours can be worth (an ace is 4, a king
//! 3, a queen 2, a jack 1: the sixteen cards are all of a hand's HCP), a
//! suit's length bounds how many of its honours the seat holds. A condition
//! that mixes strength and honours ("9-11 HCP, or 15+ with four controls")
//! is asked of each holding too, and the holdings left give the HCP back
//! (`joint`, `SeatKnowledge::settle_honours`). Tens are not tracked.
//!
//! A seat's set is `None` until a call says something about its honours;
//! most seats never get one, and they pay nothing.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use bidspec::ast::{ArithOp, CmpOp, Expr};

use crate::knowledge::{suit_index, Range};

/// The holdings of the sixteen top honours: bit `4 * suit + rank` (suits C
/// D H S, ranks A 0, K 1, Q 2, J 3; the layout `grey::HonourFilter` uses).
pub const STATES: usize = 65536;

/// A, K, Q, J: the ranks tracked, by their index in a holding's bits.
pub const RANKS: [&str; 4] = ["A", "K", "Q", "J"];

/// The bit of one card in a holding.
pub fn card_bit(suit: usize, rank: usize) -> u16 {
    1 << (4 * suit + rank)
}

/// A set of holdings, one bit each. On the heap: 8 KB a set would crowd
/// the stack of a thread with a small one (tests, WASM).
#[derive(Clone, PartialEq, Eq)]
pub struct HonSet(pub Box<[u64]>);

impl std::fmt::Debug for HonSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HonSet({} holdings)", self.count())
    }
}

impl HonSet {
    pub fn full() -> HonSet {
        HonSet(vec![u64::MAX; STATES / 64].into_boxed_slice())
    }
    pub fn empty() -> HonSet {
        HonSet(vec![0; STATES / 64].into_boxed_slice())
    }
    pub fn from_fn(f: impl Fn(u16) -> bool) -> HonSet {
        let mut s = HonSet::empty();
        for h in 0..STATES {
            if f(h as u16) {
                s.0[h / 64] |= 1 << (h % 64);
            }
        }
        s
    }
    /// The set over the twelve cards A, K, Q alone, in the older 12-bit
    /// layout (bit `3 * suit + rank`, states 0..4096): a holding of A K Q
    /// is in it when some holding of jacks makes a member. `grey` counts
    /// the jacks itself and reads this.
    pub fn project_akq(&self) -> HonSet {
        let mut out = HonSet::empty();
        for h in self.iter() {
            let a = (0..4).fold(0u16, |m, s| m | (((h >> (4 * s)) & 0b111) << (3 * s)));
            out.0[a as usize / 64] |= 1 << (a % 64);
        }
        out
    }
    /// The holdings whose worth (`points`, 0..=40) `f` takes.
    pub fn with_points(f: impl Fn(usize) -> bool) -> HonSet {
        let t = tables();
        let mut out = HonSet::empty();
        let mut p = 0;
        // Each run of totals is one difference of two tables.
        while p <= 40 {
            if !f(p) {
                p += 1;
                continue;
            }
            let lo = p;
            while p < 40 && f(p + 1) {
                p += 1;
            }
            for (i, w) in out.0.iter_mut().enumerate() {
                let below = if lo > 0 { t.le[lo - 1].0[i] } else { 0 };
                *w |= t.le[p].0[i] & !below;
            }
            p += 1;
        }
        out
    }
    pub fn insert(&mut self, h: u16) {
        self.0[h as usize / 64] |= 1 << (h % 64);
    }
    /// The HCP the holdings are worth, lowest and highest; `None` when the
    /// set is empty. As `range_of(points)`, by halving over the tables.
    pub fn points_range(&self) -> Option<Range> {
        if self.is_empty() {
            return None;
        }
        let t = tables();
        let first = |ok: &dyn Fn(usize) -> bool| {
            let (mut lo, mut hi) = (0, 40);
            while lo < hi {
                let mid = (lo + hi) / 2;
                if ok(mid) {
                    hi = mid;
                } else {
                    lo = mid + 1;
                }
            }
            lo as i32
        };
        let words = |p: usize| self.0.iter().zip(t.le[p].0.iter());
        Some(Range::new(
            first(&|p| words(p).any(|(a, b)| a & b != 0)),
            first(&|p| words(p).all(|(a, b)| a & !b == 0)),
        ))
    }
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|w| *w == 0)
    }
    pub fn is_full(&self) -> bool {
        self.0.iter().all(|w| *w == u64::MAX)
    }
    pub fn count(&self) -> u32 {
        self.0.iter().map(|w| w.count_ones()).sum()
    }
    pub fn contains(&self, h: u16) -> bool {
        self.0[h as usize / 64] & (1 << (h % 64)) != 0
    }
    pub fn and(&self, o: &HonSet) -> HonSet {
        HonSet(self.0.iter().zip(o.0.iter()).map(|(a, b)| a & b).collect())
    }
    pub fn or(&self, o: &HonSet) -> HonSet {
        HonSet(self.0.iter().zip(o.0.iter()).map(|(a, b)| a | b).collect())
    }
    pub fn not(&self) -> HonSet {
        HonSet(self.0.iter().map(|a| !a).collect())
    }
    /// The holdings in the set, in order.
    pub fn iter(&self) -> impl Iterator<Item = u16> + '_ {
        self.0.iter().enumerate().flat_map(|(i, &w)| {
            let mut w = w;
            std::iter::from_fn(move || {
                if w == 0 {
                    return None;
                }
                let b = w.trailing_zeros();
                w &= w - 1;
                Some((i * 64) as u16 + b as u16)
            })
        })
    }
    /// The range of `f` over the holdings; `None` when the set is empty.
    pub fn range_of(&self, f: impl Fn(u16) -> i32) -> Option<Range> {
        let mut out: Option<Range> = None;
        for h in self.iter() {
            let v = f(h);
            out = Some(match out {
                None => Range::point(v),
                Some(r) => Range::new(r.lo.min(v), r.hi.max(v)),
            });
        }
        out
    }
    /// The values `f` takes over the holdings, as a bit mask (values 0..=31).
    pub fn values_of(&self, f: impl Fn(u16) -> i32) -> u32 {
        self.iter().fold(0, |m, h| m | 1 << f(h).clamp(0, 31))
    }
    /// Is the card held in every holding (true), none (false), or some?
    /// `bit` is one card's bit (`card_bit`); a word at a time.
    pub fn card(&self, bit: u16) -> crate::knowledge::Tri {
        use crate::knowledge::Tri;
        debug_assert_eq!(bit.count_ones(), 1);
        let k = bit.trailing_zeros() as usize;
        let (mut yes, mut no) = (false, false);
        if k < 6 {
            // The card is a bit of the position in a word.
            const HELD: [u64; 6] = [
                0xAAAA_AAAA_AAAA_AAAA,
                0xCCCC_CCCC_CCCC_CCCC,
                0xF0F0_F0F0_F0F0_F0F0,
                0xFF00_FF00_FF00_FF00,
                0xFFFF_0000_FFFF_0000,
                0xFFFF_FFFF_0000_0000,
            ];
            let m = HELD[k];
            for &w in self.0.iter() {
                yes |= w & m != 0;
                no |= w & !m != 0;
            }
        } else {
            // The card is a bit of the word's index.
            for (i, &w) in self.0.iter().enumerate() {
                if w != 0 {
                    if i >> (k - 6) & 1 != 0 {
                        yes = true;
                    } else {
                        no = true;
                    }
                }
            }
        }
        match (yes, no) {
            (true, false) => Tri::True,
            (false, true) => Tri::False,
            _ => Tri::Unknown,
        }
    }
}

// ── Counts on a holding ──────────────────────────────────────────────

const ACES: u16 = 0x1111;
const KINGS: u16 = 0x2222;
const QUEENS: u16 = 0x4444;
const JACKS: u16 = 0x8888;

pub fn aces(h: u16) -> i32 {
    (h & ACES).count_ones() as i32
}
pub fn kings(h: u16) -> i32 {
    (h & KINGS).count_ones() as i32
}
/// Aces plus the trump king; the four aces with no trump suit.
pub fn keycards(h: u16, trump: Option<usize>) -> i32 {
    aces(h) + trump.map_or(0, |t| (h & card_bit(t, 1) != 0) as i32)
}
/// Ace 2, king 1.
pub fn controls(h: u16) -> i32 {
    2 * aces(h) + kings(h)
}
/// How many of A, K, Q in the suit (the jack is not part of quality).
pub fn quality(h: u16, suit: usize) -> i32 {
    ((h >> (4 * suit)) & 0b111).count_ones() as i32
}
/// How many of A, K, Q, J in the suit.
pub fn honours_in(h: u16, suit: usize) -> i32 {
    ((h >> (4 * suit)) & 0b1111).count_ones() as i32
}
/// What the twelve cards A, K, Q are worth: A 4, K 3, Q 2.
pub fn akq_points(h: u16) -> i32 {
    points(h & !JACKS)
}
/// What the sixteen cards are worth: A 4, K 3, Q 2, J 1.
pub fn points(h: u16) -> i32 {
    let queens = (h & QUEENS).count_ones() as i32;
    let jacks = (h & JACKS).count_ones() as i32;
    4 * aces(h) + 3 * kings(h) + 2 * queens + jacks
}

/// Tables for tying the set to the ranges: the holdings worth at most /
/// at least p (0..=40), and those with at most c of a suit's four.
struct Tables {
    le: Vec<HonSet>,
    ge: Vec<HonSet>,
    suit_le: [[HonSet; 4]; 4],
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| Tables {
        le: (0..=40)
            .map(|p| HonSet::from_fn(|h| points(h) <= p))
            .collect(),
        ge: (0..=40)
            .map(|p| HonSet::from_fn(|h| akq_points(h) >= p))
            .collect(),
        suit_le: std::array::from_fn(|s| {
            std::array::from_fn(|c| HonSet::from_fn(|h| honours_in(h, s) <= c as i32))
        }),
    })
}

/// The holdings an HCP range and suit lengths allow: worth at most the
/// HCP ceiling, at least the floor less four, and no more of a suit's
/// honours than its length. The ceiling counts the jacks a holding has;
/// the floor counts A K Q only and keeps the allowance of four for jacks
/// the A K Q set had (language 9 and before): a holding's own jacks are
/// only those the viewer does not hold, so counting them against the floor
/// would tighten what every honour reading says of partner, and the jacks
/// are to change no existing reading (docs/kk-relay-design.md E3, the
/// reading check). `None` when they allow every one.
pub fn allowed_by(hcp: Range, len: &[Range; 4]) -> Option<HonSet> {
    let t = tables();
    let mut out: Option<HonSet> = None;
    let mut and = |s: &HonSet| {
        out = Some(match &out {
            None => s.clone(),
            Some(o) => o.and(s),
        });
    };
    if hcp.hi < 0 {
        return Some(HonSet::empty());
    }
    if hcp.hi < 37 {
        and(&t.le[hcp.hi as usize]);
    }
    let floor = hcp.lo - 4;
    if floor > 36 {
        return Some(HonSet::empty());
    }
    if floor > 0 {
        and(&t.ge[floor as usize]);
    }
    for (s, r) in len.iter().enumerate() {
        if r.hi < 0 {
            return Some(HonSet::empty());
        }
        if r.hi < 4 {
            and(&t.suit_le[s][r.hi as usize]);
        }
    }
    out
}

/// The holdings an HCP range and the lengths leave, jacks counted at both
/// ends: what `joint` finds when a seat's conditions say no more than its
/// ranges.
pub fn within(hcp: Range, len: &[Range; 4]) -> HonSet {
    let set = HonSet::with_points(|p| (hcp.lo..=hcp.hi).contains(&(p as i32)));
    match allowed_by(Range::new(0, 40), len) {
        Some(a) => set.and(&a),
        None => set,
    }
}

// ── Honour terms in an expression ────────────────────────────────────

/// A suit argument as written once resolved: a suit letter, or `N` for
/// no trump suit (`keycards(N)`, the four aces).
enum SuitArg {
    Suit(usize),
    NoTrump,
}

fn suit_arg(e: &Expr) -> Option<SuitArg> {
    match e {
        Expr::Path { path } if path.len() == 1 && path[0].args.is_none() => {
            let n = path[0].name.as_str();
            if n == "N" || n == "NT" {
                Some(SuitArg::NoTrump)
            } else {
                suit_index(n).map(SuitArg::Suit)
            }
        }
        _ => None,
    }
}

fn rank_arg(e: &Expr) -> Option<Option<usize>> {
    match e {
        Expr::Path { path } if path.len() == 1 && path[0].args.is_none() => {
            match path[0].name.as_str() {
                "A" => Some(Some(0)),
                "K" => Some(Some(1)),
                "Q" => Some(Some(2)),
                "J" => Some(Some(3)),
                // A known rank that is not tracked.
                "T" => Some(None),
                _ => None,
            }
        }
        _ => None,
    }
}

/// `relay.controls` as a rule writes it: the count of the convention's
/// relay scheme (`relay::Scheme::count`).
pub fn is_raw_relay_controls(path: &[bidspec::ast::Segment]) -> bool {
    path.len() == 2
        && path[0].name == "relay"
        && path[0].args.is_none()
        && path[1].name == "controls"
        && path[1].args.is_none()
}

/// `relay.controls` frozen for the honour set: `relay_count(<scheme id>)`.
pub fn relay_count_term(id: u16) -> Expr {
    use bidspec::ast::Segment;
    Expr::Path {
        path: vec![Segment {
            name: "relay_count".into(),
            args: Some(vec![Expr::Int { value: id as i64 }]),
        }],
    }
}

/// The scheme of a frozen `relay_count(<id>)`.
fn relay_count_id(path: &[bidspec::ast::Segment]) -> Option<u16> {
    match path {
        [seg] if seg.name == "relay_count" => match seg.args.as_deref() {
            Some([Expr::Int { value }]) => u16::try_from(*value).ok(),
            _ => None,
        },
        _ => None,
    }
}

/// Is `path` a frozen `relay_count(<id>)`?
pub fn is_relay_controls(path: &[bidspec::ast::Segment]) -> bool {
    relay_count_id(path).is_some()
}

/// The value of an honour term on holding `h`, or `None` when `e` is not
/// made of honour terms alone. Which it is depends on the form of `e`
/// only, never on `h`.
pub fn value(e: &Expr, h: u16, single: u8) -> Option<i64> {
    match e {
        Expr::Int { value } => Some(*value),
        Expr::Neg { expr } => value(expr, h, single).map(|v| -v),
        Expr::Arith { arith, lhs, rhs } => {
            let (l, r) = (value(lhs, h, single)?, value(rhs, h, single)?);
            Some(if *arith == ArithOp::Add { l + r } else { l - r })
        }
        Expr::Path { path } if relay_count_id(path).is_some() => {
            let sch = crate::relay::get(relay_count_id(path)?)?;
            Some(sch.count(h, single) as i64)
        }
        Expr::Path { path } if path.len() == 1 => {
            let seg = &path[0];
            match (seg.name.as_str(), seg.args.as_deref()) {
                ("relay_walk", Some(args)) => {
                    let sp = crate::relay::spec_of_args(args)?;
                    Some(crate::relay::answer_cached(h, &sp) as i64)
                }
                ("controls", None) => Some(controls(h) as i64),
                ("poor", None) => Some(0),
                ("fair", None) => Some(1),
                ("good", None) => Some(2),
                ("excellent", None) => Some(3),
                ("keycards", Some([x])) => Some(match suit_arg(x)? {
                    SuitArg::Suit(s) => keycards(h, Some(s)),
                    SuitArg::NoTrump => keycards(h, None),
                } as i64),
                ("quality", Some([x])) => match suit_arg(x)? {
                    SuitArg::Suit(s) => Some(quality(h, s) as i64),
                    SuitArg::NoTrump => Some(0),
                },
                ("has", Some([r, x])) => {
                    let rank = rank_arg(r)??;
                    match suit_arg(x)? {
                        SuitArg::Suit(s) => Some((h & card_bit(s, rank) != 0) as i64),
                        SuitArg::NoTrump => None,
                    }
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Does condition `e` hold on holding `h`? `None` when `e` is not made of
/// honour terms alone (again by its form only).
pub fn holds(e: &Expr, h: u16, single: u8) -> Option<bool> {
    match e {
        Expr::Path { .. } => value(e, h, single).map(|v| v != 0),
        Expr::Not { expr } => holds(expr, h, single).map(|b| !b),
        Expr::And { all } => {
            let mut out = true;
            for x in all {
                out &= holds(x, h, single)?;
            }
            Some(out)
        }
        Expr::Or { any } => {
            let mut out = false;
            for x in any {
                out |= holds(x, h, single)?;
            }
            Some(out)
        }
        Expr::Cmp { cmp, lhs, rhs } => {
            let (l, r) = (value(lhs, h, single)?, value(rhs, h, single)?);
            Some(match cmp {
                CmpOp::Eq => l == r,
                CmpOp::Ne => l != r,
                CmpOp::Lt => l < r,
                CmpOp::Le => l <= r,
                CmpOp::Gt => l > r,
                CmpOp::Ge => l >= r,
            })
        }
        Expr::InSet { expr, values } => {
            let v = value(expr, h, single)?;
            Some(values.contains(&v))
        }
        Expr::InRange { expr, lo, hi } => {
            let (v, lo, hi) = (
                value(expr, h, single)?,
                value(lo, h, single)?,
                value(hi, h, single)?,
            );
            Some(lo <= v && v <= hi)
        }
        _ => None,
    }
}

/// Does `e` read `relay.controls`, which needs the seat's lengths?
pub fn reads_lengths(e: &Expr) -> bool {
    match e {
        Expr::Path { path } => is_relay_controls(path),
        Expr::Not { expr } | Expr::Neg { expr } | Expr::Maybe { expr } => reads_lengths(expr),
        Expr::And { all } => all.iter().any(reads_lengths),
        Expr::Or { any } => any.iter().any(reads_lengths),
        Expr::Cmp { lhs, rhs, .. } | Expr::Arith { lhs, rhs, .. } => {
            reads_lengths(lhs) || reads_lengths(rhs)
        }
        Expr::InSet { expr, .. } | Expr::Is { expr, .. } => reads_lengths(expr),
        Expr::InRange { expr, lo, hi } => {
            reads_lengths(expr) || reads_lengths(lo) || reads_lengths(hi)
        }
        _ => false,
    }
}

/// The suits a seat's lengths settle as a singleton (`.0`) or leave open
/// (`.1`: one card is possible but not certain), as bits a suit, for
/// `relay.controls`.
pub fn singles(len: &[Range; 4]) -> (u8, u8) {
    let (mut sure, mut maybe) = (0u8, 0u8);
    for (s, r) in len.iter().enumerate() {
        if r.lo == 1 && r.hi == 1 {
            sure |= 1 << s;
        } else if r.lo <= 1 && r.hi >= 1 {
            maybe |= 1 << s;
        }
    }
    (sure, maybe)
}

/// Is `e` a condition on honours alone, with at least one honour term in
/// it (not a constant)?
pub fn is_honour_condition(e: &Expr) -> bool {
    fn has_term(e: &Expr) -> bool {
        match e {
            Expr::Path { path } => {
                is_relay_controls(path)
                    || path.len() == 1
                        && !matches!(
                            path[0].name.as_str(),
                            "poor" | "fair" | "good" | "excellent"
                        )
            }
            Expr::Not { expr } | Expr::Neg { expr } => has_term(expr),
            Expr::And { all } => all.iter().any(has_term),
            Expr::Or { any } => any.iter().any(has_term),
            Expr::Cmp { lhs, rhs, .. } | Expr::Arith { lhs, rhs, .. } => {
                has_term(lhs) || has_term(rhs)
            }
            Expr::InSet { expr, .. } => has_term(expr),
            Expr::InRange { expr, lo, hi } => has_term(expr) || has_term(lo) || has_term(hi),
            _ => false,
        }
    }
    holds(e, 0, 0).is_some() && has_term(e)
}

/// Does `e` mention an honour term anywhere, alone or beside other terms
/// (`has(Q,S) | S >= 6`)?
pub fn mentions_honours(e: &Expr) -> bool {
    match e {
        Expr::Not { expr } | Expr::Neg { expr } => mentions_honours(expr),
        Expr::And { all } => all.iter().any(mentions_honours),
        Expr::Or { any } => any.iter().any(mentions_honours),
        Expr::Cmp { lhs, rhs, .. } | Expr::Arith { lhs, rhs, .. } => {
            mentions_honours(lhs) || mentions_honours(rhs)
        }
        Expr::InSet { expr, .. } => mentions_honours(expr),
        Expr::InRange { expr, lo, hi } => {
            mentions_honours(expr) || mentions_honours(lo) || mentions_honours(hi)
        }
        Expr::Path { .. } => {
            value(e, 0, 0).is_some() && !matches!(e, Expr::Int { .. }) && {
                let Expr::Path { path } = e else { return false };
                is_relay_controls(path)
                    || !matches!(
                        path[0].name.as_str(),
                        "poor" | "fair" | "good" | "excellent"
                    )
            }
        }
        _ => false,
    }
}

/// Does `e`, as written in a rule (before resolving), name an honour term
/// (`has`, `quality`, `keycards`, `controls`)? Only then is it worth
/// resolving for the honour set.
pub fn names_honours(e: &Expr) -> bool {
    match e {
        Expr::Path { path } => path.iter().any(|s| {
            matches!(
                s.name.as_str(),
                "has" | "quality" | "keycards" | "controls" | "answer"
            ) || s.args.iter().flatten().any(names_honours)
        }),
        Expr::Not { expr } | Expr::Neg { expr } | Expr::Maybe { expr } => names_honours(expr),
        Expr::And { all } => all.iter().any(names_honours),
        Expr::Or { any } => any.iter().any(names_honours),
        Expr::Cmp { lhs, rhs, .. } | Expr::Arith { lhs, rhs, .. } => {
            names_honours(lhs) || names_honours(rhs)
        }
        Expr::InSet { expr, .. } | Expr::Is { expr, .. } => names_honours(expr),
        Expr::InRange { expr, lo, hi } => {
            names_honours(expr) || names_honours(lo) || names_honours(hi)
        }
        _ => false,
    }
}

/// The holdings on which honour condition `e` holds (`None` when it is not
/// one), from a per-thread cache: the same few conditions (an answer's
/// meaning, a denial) are narrowed by again and again.
///
/// `relay.controls` reads the seat's lengths: `sure` is the suits it has
/// exactly one card in, `maybe` those where one card is still possible
/// (`singles`). A holding is in the set when the condition holds for some
/// way of settling the `maybe` suits, so what the lengths leave open
/// never excludes a hand.
pub fn condition_set(e: &Expr, sure: u8, maybe: u8) -> Option<Arc<HonSet>> {
    if !is_honour_condition(e) {
        return None;
    }
    let (sure, maybe) = if reads_lengths(e) {
        (sure, maybe)
    } else {
        (0, 0)
    };
    thread_local! {
        static CACHE: std::cell::RefCell<HashMap<String, Arc<HonSet>>> =
            std::cell::RefCell::new(HashMap::new());
    }
    let key = format!("{e}|{sure}|{maybe}");
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(s) = c.get(&key) {
            return Some(s.clone());
        }
        let s = Arc::new(HonSet::from_fn(|h| {
            // Every subset of the open suits, the sure ones always in.
            let mut sub = maybe;
            loop {
                if holds(e, h, sure | sub).unwrap_or(true) {
                    return true;
                }
                if sub == 0 {
                    return false;
                }
                sub = (sub - 1) & maybe;
            }
        }));
        if c.len() > 4096 {
            c.clear();
        }
        c.insert(key, s.clone());
        Some(s)
    })
}

/// The holdings with none of the cards in `mask` (another hand holds them).
pub fn without(mask: u16) -> HonSet {
    HonSet::from_fn(|h| h & mask == 0)
}

/// `!has(A,S), !has(Q,H), ...` for the cards in `mask`: the condition a
/// seat meets when another hand holds them.
pub fn none_of(mask: u16) -> Expr {
    use bidspec::ast::Segment;
    let word = |w: &str| Expr::Path {
        path: vec![Segment {
            name: w.into(),
            args: None,
        }],
    };
    let mut all = Vec::new();
    for s in 0..4 {
        for r in 0..4 {
            if mask & card_bit(s, r) != 0 {
                all.push(Expr::Not {
                    expr: Box::new(Expr::Path {
                        path: vec![Segment {
                            name: "has".into(),
                            args: Some(vec![word(RANKS[r]), word(crate::knowledge::SUITS[s])]),
                        }],
                    }),
                });
            }
        }
    }
    Expr::And { all }
}

/// The honours a holding mask names, as `♠AQ ♥K` (spades first).
pub fn cards_text(mask: u16) -> String {
    let mut parts = Vec::new();
    for (s, sym) in [(3, "♠"), (2, "♥"), (1, "♦"), (0, "♣")] {
        let ranks: String = (0..4)
            .filter(|&r| mask & card_bit(s, r) != 0)
            .map(|r| RANKS[r])
            .collect();
        if !ranks.is_empty() {
            parts.push(format!("{sym}{ranks}"));
        }
    }
    parts.join(" ")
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

    #[test]
    fn counts() {
        let h = card_bit(3, 0) | card_bit(3, 1) | card_bit(0, 0) | card_bit(2, 2);
        assert_eq!(aces(h), 2);
        assert_eq!(kings(h), 1);
        assert_eq!(keycards(h, Some(3)), 3);
        assert_eq!(keycards(h, Some(2)), 2);
        assert_eq!(keycards(h, None), 2);
        assert_eq!(controls(h), 5);
        assert_eq!(quality(h, 3), 2);
        assert_eq!(points(h), 13);
        let j = h | card_bit(2, 3) | card_bit(0, 3);
        assert_eq!(points(j), 15);
        assert_eq!(quality(j, 2), 1);
        assert_eq!(honours_in(j, 2), 2);
        assert_eq!(controls(j), 5);
    }

    #[test]
    fn relay_controls_skip_a_bare_king() {
        let h = card_bit(3, 0) | card_bit(0, 1) | card_bit(1, 1);
        let id = crate::relay::testing::id();
        let relay_controls = |h, single| crate::relay::get(id).unwrap().count(h, single);
        let rc = format!("relay_count({id}) >= 3");
        assert_eq!(controls(h), 4);
        assert_eq!(relay_controls(h, 0), 4);
        assert_eq!(relay_controls(h, 0b0001), 3);
        assert_eq!(relay_controls(h, 0b0011), 2);
        // The ace of a singleton counts.
        assert_eq!(relay_controls(h, 0b1000), 4);
        let s = condition_set(&expr(&rc), 0b0001, 0).unwrap();
        assert!(!s.contains(card_bit(3, 0) | card_bit(0, 1)));
        assert!(s.contains(card_bit(3, 0) | card_bit(1, 1)));
        // Open lengths: either reading may qualify.
        let o = condition_set(&expr(&rc), 0, 0b0001).unwrap();
        assert!(o.contains(card_bit(3, 0) | card_bit(0, 1)));
        assert!(is_honour_condition(&expr(&rc)));
        // A bare `relay.controls` is no honour term until a rule's module
        // gives it its scheme.
        assert!(!is_honour_condition(&expr("relay.controls >= 3")));
    }

    #[test]
    fn card_reads_whole_words() {
        use crate::knowledge::Tri;
        let a = HonSet::from_fn(|h| h & card_bit(1, 2) != 0);
        assert_eq!(a.card(card_bit(1, 2)), Tri::True);
        assert_eq!(a.card(card_bit(3, 3)), Tri::Unknown);
        let n = HonSet::from_fn(|h| h & (card_bit(0, 0) | card_bit(3, 3)) == 0);
        assert_eq!(n.card(card_bit(0, 0)), Tri::False);
        assert_eq!(n.card(card_bit(3, 3)), Tri::False);
        assert_eq!(n.card(card_bit(2, 1)), Tri::Unknown);
        let one = HonSet::from_fn(|h| h == card_bit(3, 0) | card_bit(0, 1));
        assert_eq!(one.card(card_bit(3, 0)), Tri::True);
        assert_eq!(one.card(card_bit(0, 1)), Tri::True);
        assert_eq!(one.card(card_bit(1, 1)), Tri::False);
        assert_eq!(HonSet::empty().card(card_bit(1, 1)), Tri::Unknown);
    }

    #[test]
    fn jacks_are_in_the_set() {
        let s = condition_set(&expr("has(J,H)"), 0, 0).unwrap();
        assert!(s.contains(card_bit(2, 3)));
        assert!(!s.contains(card_bit(2, 0)));
        assert_eq!(s.count() as usize, STATES / 2);
        let t = condition_set(&expr("has(J,H), !has(A,S)"), 0, 0).unwrap();
        assert_eq!(t.count() as usize, STATES / 4);
        // The 12-bit projection forgets the jacks.
        let p = t.project_akq();
        assert_eq!(p.count(), 2048);
        assert!(p.contains(1 << (3 * 3 + 1)));
        assert!(!p.contains(1 << (3 * 3)));
    }

    #[test]
    fn a_keycard_answer_is_a_set_not_a_range() {
        let s = condition_set(&expr("keycards(S) in 1|4"), 0, 0).unwrap();
        let v = s.values_of(|h| keycards(h, Some(3)));
        assert_eq!(v, 1 << 1 | 1 << 4);
        assert!(!s.is_full() && !s.is_empty());
    }

    #[test]
    fn side_kings_arithmetic() {
        let s = condition_set(
            &expr("controls - keycards(N) - keycards(N) - has(K,S) = 1"),
            0,
            0,
        )
        .unwrap();
        assert_eq!(
            s.range_of(|h| kings(h) - (h & card_bit(3, 1) != 0) as i32),
            Some(Range::point(1))
        );
    }

    #[test]
    fn mixed_conditions_are_not_honour_conditions() {
        assert!(!is_honour_condition(&expr("has(Q,S) | S >= 6")));
        assert!(mentions_honours(&expr("has(Q,S) | S >= 6")));
        assert!(!mentions_honours(&expr("S >= 6, hcp >= 10")));
        assert!(is_honour_condition(&expr("quality(H) >= good")));
        assert!(is_honour_condition(&expr("has(J,H)")));
        assert!(!is_honour_condition(&expr("has(T,H)")));
    }

    #[test]
    fn hcp_and_lengths_bound_the_honours() {
        let len = [
            Range::new(0, 13),
            Range::new(0, 13),
            Range::new(0, 0),
            Range::new(1, 13),
        ];
        let s = allowed_by(Range::new(0, 5), &len).unwrap();
        // No heart honours (a void), worth at most 5.
        assert!(s.iter().all(|h| quality(h, 2) == 0 && points(h) <= 5));
        assert!(s.contains(card_bit(3, 0)));
        assert!(!s.contains(card_bit(3, 0) | card_bit(0, 0)));
        assert_eq!(allowed_by(Range::new(0, 37), &[Range::new(0, 13); 4]), None);
    }
}
