//! What is known about a seat's top honours: the set of holdings of the
//! twelve cards A, K and Q in each suit that its calls allow.
//!
//! An answer to an ask shows honours, not ranges: "1 or 4 keycards", "the
//! trump queen and the club king", "no side king". Interval reasoning loses
//! that ("1 or 4" is not 1-4), so honours are kept exactly, as the set of
//! the 4,096 holdings of those twelve cards a seat may have (a bit each,
//! 512 bytes). A constraint over honours alone (`keycards(S) in 1|4`,
//! `has(Q,H)`, `controls - 2 * keycards(N) - has(K,S) = 1`, `quality(D) >=
//! good`) filters the set; disjunctions stay exact. Everything else about
//! the hand stays in the ranges (`knowledge::Bounds`), and the two are tied:
//! the HCP range bounds what the honours can be worth (an ace is 4, a king
//! 3, a queen 2; the jacks add at most 4), a suit's length bounds how many
//! of its honours the seat holds. Jacks and tens are not tracked.
//!
//! A seat's set is `None` until a call says something about its honours;
//! most seats never get one, and they pay nothing.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use bidspec::ast::{ArithOp, CmpOp, Expr};

use crate::knowledge::{suit_index, Range};

/// The holdings of the twelve top honours: bit `3 * suit + rank` (suits C
/// D H S, ranks A 0, K 1, Q 2).
pub const STATES: usize = 4096;

/// A, K, Q: the ranks tracked, by their index in a holding's bits.
pub const RANKS: [&str; 3] = ["A", "K", "Q"];

/// The bit of one card in a holding.
pub fn card_bit(suit: usize, rank: usize) -> u16 {
    1 << (3 * suit + rank)
}

/// A set of holdings, one bit each.
#[derive(Clone, PartialEq, Eq)]
pub struct HonSet(pub [u64; STATES / 64]);

impl std::fmt::Debug for HonSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HonSet({} holdings)", self.count())
    }
}

impl HonSet {
    pub fn full() -> HonSet {
        HonSet([u64::MAX; STATES / 64])
    }
    pub fn empty() -> HonSet {
        HonSet([0; STATES / 64])
    }
    pub fn from_fn(f: impl Fn(u16) -> bool) -> HonSet {
        let mut s = HonSet::empty();
        for h in 0..STATES as u16 {
            if f(h) {
                s.0[h as usize / 64] |= 1 << (h % 64);
            }
        }
        s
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
        HonSet(std::array::from_fn(|i| self.0[i] & o.0[i]))
    }
    pub fn or(&self, o: &HonSet) -> HonSet {
        HonSet(std::array::from_fn(|i| self.0[i] | o.0[i]))
    }
    pub fn not(&self) -> HonSet {
        HonSet(std::array::from_fn(|i| !self.0[i]))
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
    pub fn card(&self, bit: u16) -> crate::knowledge::Tri {
        use crate::knowledge::Tri;
        let (mut yes, mut no) = (false, false);
        for h in self.iter() {
            if h & bit != 0 {
                yes = true;
            } else {
                no = true;
            }
            if yes && no {
                return Tri::Unknown;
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

const ACES: u16 = 0b001_001_001_001;
const KINGS: u16 = 0b010_010_010_010;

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
/// How many of A, K, Q in the suit.
pub fn quality(h: u16, suit: usize) -> i32 {
    ((h >> (3 * suit)) & 0b111).count_ones() as i32
}
/// What the twelve cards are worth: A 4, K 3, Q 2.
pub fn points(h: u16) -> i32 {
    let queens = (h & (KINGS << 1)).count_ones() as i32;
    4 * aces(h) + 3 * kings(h) + 2 * queens
}

/// Tables for tying the set to the ranges: the holdings worth at most /
/// at least p (0..=36), and those with at most c of a suit's three.
struct Tables {
    le: Vec<HonSet>,
    ge: Vec<HonSet>,
    suit_le: [[HonSet; 4]; 4],
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| Tables {
        le: (0..=36)
            .map(|p| HonSet::from_fn(|h| points(h) <= p))
            .collect(),
        ge: (0..=36)
            .map(|p| HonSet::from_fn(|h| points(h) >= p))
            .collect(),
        suit_le: std::array::from_fn(|s| {
            std::array::from_fn(|c| HonSet::from_fn(|h| quality(h, s) <= c as i32))
        }),
    })
}

/// The holdings an HCP range and suit lengths allow: worth at most the
/// HCP ceiling, at least the floor less four (the jacks), and no more of
/// a suit's honours than its length. `None` when they allow every one.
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
    if hcp.hi < 36 {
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
        if r.hi < 3 {
            and(&t.suit_le[s][r.hi as usize]);
        }
    }
    out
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
                // Known ranks that are not tracked.
                "J" | "T" => Some(None),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The value of an honour term on holding `h`, or `None` when `e` is not
/// made of honour terms alone. Which it is depends on the form of `e`
/// only, never on `h`.
pub fn value(e: &Expr, h: u16) -> Option<i64> {
    match e {
        Expr::Int { value } => Some(*value),
        Expr::Neg { expr } => value(expr, h).map(|v| -v),
        Expr::Arith { arith, lhs, rhs } => {
            let (l, r) = (value(lhs, h)?, value(rhs, h)?);
            Some(if *arith == ArithOp::Add { l + r } else { l - r })
        }
        Expr::Path { path } if path.len() == 1 => {
            let seg = &path[0];
            match (seg.name.as_str(), seg.args.as_deref()) {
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
pub fn holds(e: &Expr, h: u16) -> Option<bool> {
    match e {
        Expr::Path { .. } => value(e, h).map(|v| v != 0),
        Expr::Not { expr } => holds(expr, h).map(|b| !b),
        Expr::And { all } => {
            let mut out = true;
            for x in all {
                out &= holds(x, h)?;
            }
            Some(out)
        }
        Expr::Or { any } => {
            let mut out = false;
            for x in any {
                out |= holds(x, h)?;
            }
            Some(out)
        }
        Expr::Cmp { cmp, lhs, rhs } => {
            let (l, r) = (value(lhs, h)?, value(rhs, h)?);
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
            let v = value(expr, h)?;
            Some(values.contains(&v))
        }
        Expr::InRange { expr, lo, hi } => {
            let (v, lo, hi) = (value(expr, h)?, value(lo, h)?, value(hi, h)?);
            Some(lo <= v && v <= hi)
        }
        _ => None,
    }
}

/// Is `e` a condition on honours alone, with at least one honour term in
/// it (not a constant)?
pub fn is_honour_condition(e: &Expr) -> bool {
    fn has_term(e: &Expr) -> bool {
        match e {
            Expr::Path { path } => {
                path.len() == 1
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
    holds(e, 0).is_some() && has_term(e)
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
            value(e, 0).is_some() && !matches!(e, Expr::Int { .. }) && {
                let Expr::Path { path } = e else { return false };
                !matches!(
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
            matches!(s.name.as_str(), "has" | "quality" | "keycards" | "controls")
                || s.args.iter().flatten().any(names_honours)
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
pub fn condition_set(e: &Expr) -> Option<Arc<HonSet>> {
    if !is_honour_condition(e) {
        return None;
    }
    thread_local! {
        static CACHE: std::cell::RefCell<HashMap<String, Arc<HonSet>>> =
            std::cell::RefCell::new(HashMap::new());
    }
    let key = e.to_string();
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(s) = c.get(&key) {
            return Some(s.clone());
        }
        let s = Arc::new(HonSet::from_fn(|h| holds(e, h).unwrap_or(true)));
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
#[allow(dead_code)] // the private view of the next change reads it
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
        for r in 0..3 {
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
        let ranks: String = (0..3)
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
    }

    #[test]
    fn a_keycard_answer_is_a_set_not_a_range() {
        let s = condition_set(&expr("keycards(S) in 1|4")).unwrap();
        let v = s.values_of(|h| keycards(h, Some(3)));
        assert_eq!(v, 1 << 1 | 1 << 4);
        assert!(!s.is_full() && !s.is_empty());
    }

    #[test]
    fn side_kings_arithmetic() {
        let s =
            condition_set(&expr("controls - keycards(N) - keycards(N) - has(K,S) = 1")).unwrap();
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
        assert!(!is_honour_condition(&expr("has(J,H)")));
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
