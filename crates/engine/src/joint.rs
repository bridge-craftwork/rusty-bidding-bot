//! What a seat has shown, held jointly for strength, honours and shape
//! (docs/PRIMITIVES.md section 8, docs/TRICK-COUNTER.md section 15.5).
//!
//! The ranges (`knowledge`) keep one interval an attribute, so a call that
//! shows two kinds of hand ("9-11 HCP, or 15+ with four controls") leaves
//! them the hull: 9 or more, any controls. A later answer ("three
//! controls") then rules the strong kind out, and the ranges cannot see
//! it. Here each condition the seat's calls left is asked of a whole
//! holding of the sixteen honours, which fixes the HCP and the controls
//! together: the holdings on which some condition is certainly false are
//! not the seat's. Nobody chooses which kind of hand it is; both stay
//! until something shown rules one out.
//!
//! What a holding does not settle (a suit length still open, tens, losing
//! tricks) is unknown, and an unknown never excludes a hand. One evaluator
//! (`cond`) reads a condition over a `View`, whose attributes are ranges:
//! exact for a complete hand, the seat's known lengths for a holding.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use bidspec::ast::{ArithOp, CmpOp, Expr};

use crate::facts::Valuation;
use crate::honours::{self, HonSet};
use crate::knowledge::{lengths_of, shape_possible, suit_index, Range, Tri};

/// What the lengths are known to be: what a condition is read against
/// beside a holding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shape {
    pub len: [Range; 4],
    pub balanced: Tri,
    pub freak: Tri,
}

impl Shape {
    fn exact(&self) -> Option<[i32; 4]> {
        let l = self.len.map(|r| r.lo);
        (self.len.iter().all(|r| r.lo == r.hi) && l.iter().sum::<i32>() == 13).then_some(l)
    }
}

/// A hand as a condition reads it: its honours, and everything else as a
/// range.
struct View {
    h: u16,
    hcp: i32,
    len: [Range; 4],
    /// Length points, and what shortness adds with each suit as trump.
    lp: Range,
    bonus: [Range; 4],
    tens: Range,
    balanced: Tri,
    exact: Option<[i32; 4]>,
    /// The suits with one card for certain, and those where it is open.
    single: (u8, u8),
    v: Valuation,
}

impl View {
    fn of(shape: &Shape, v: Valuation) -> View {
        let exact = shape.exact();
        let (lp, bonus) = lengths_of(&shape.len, shape.freak);
        let balanced = match exact {
            Some(l) => Tri::from_bool(is_balanced(&l)),
            None => shape.balanced,
        };
        View {
            h: 0,
            hcp: 0,
            len: shape.len,
            lp,
            bonus,
            tens: Range::new(0, 4),
            balanced,
            exact,
            single: honours::singles(&shape.len),
            v,
        }
    }

    /// The view of another holding in the same shape.
    fn hold(&mut self, h: u16) {
        self.h = h;
        self.hcp = honours::points(h);
    }
}

fn is_balanced(l: &[i32; 4]) -> bool {
    let mut d = *l;
    d.sort_by(|a, b| b.cmp(a));
    matches!(d, [4, 3, 3, 3] | [4, 4, 3, 2] | [5, 3, 3, 2])
}

/// The suit a one-suit term names (`tp(S)`).
fn suit_of(args: Option<&[Expr]>) -> Option<usize> {
    match args {
        Some([Expr::Path { path }]) if path.len() == 1 && path[0].args.is_none() => {
            suit_index(&path[0].name)
        }
        _ => None,
    }
}

/// The values a term may take in `x`; `None` when it is not one read here.
fn term(e: &Expr, x: &View) -> Option<Range> {
    let plus = |a: Range, b: Range| Range::new(a.lo + b.lo, a.hi + b.hi);
    match e {
        Expr::Int { value } => Some(Range::point(*value as i32)),
        Expr::Neg { expr } => term(expr, x).map(|r| Range::new(-r.hi, -r.lo)),
        Expr::Arith { arith, lhs, rhs } => {
            let (l, r) = (term(lhs, x)?, term(rhs, x)?);
            Some(match arith {
                ArithOp::Add => plus(l, r),
                ArithOp::Sub => Range::new(l.lo - r.hi, l.hi - r.lo),
            })
        }
        Expr::Path { path } if path.len() == 1 => {
            let args = path[0].args.as_deref();
            let hcp = Range::point(x.hcp);
            // Quarter points, compared by whole points as `Facts` does.
            let points = |ten: i32, w: i32| {
                Range::new(
                    (4 * x.hcp + ten * x.tens.lo + w * x.lp.lo).div_euclid(4),
                    (4 * x.hcp + ten * x.tens.hi + w * x.lp.hi).div_euclid(4),
                )
            };
            match (path[0].name.as_str(), args) {
                ("hcp", None) => Some(hcp),
                ("length_points", None) => Some(x.lp),
                ("points", None) => Some(points(x.v.ten, x.v.nt_length)),
                ("suit_points", None) => Some(points(0, x.v.length)),
                ("tens", None) => Some(x.tens),
                ("tp", Some(_)) => Some(plus(hcp, x.bonus[suit_of(args)?])),
                ("hcp_in", Some(_)) => {
                    let s = suit_of(args)?;
                    Some(Range::point(honours::points(x.h & (0b1111 << (4 * s)))))
                }
                ("shortest", None) => x.exact.and_then(|l| l.into_iter().min().map(Range::point)),
                ("longest", None) => x.exact.and_then(|l| l.into_iter().max().map(Range::point)),
                ("losers", None) => Some(Range::point(losers(x.h, &x.exact?))),
                (n, None) if suit_index(n).is_some() => Some(x.len[suit_index(n)?]),
                _ if honours::reads_lengths(e) => {
                    // A count by the relay scheme: each way of settling the
                    // suits that may be singletons.
                    let (sure, maybe) = x.single;
                    let mut out: Option<Range> = None;
                    let mut sub = maybe;
                    loop {
                        let v = honours::value(e, x.h, sure | sub)? as i32;
                        out = Some(out.map_or(Range::point(v), |r| r.hull(Range::point(v))));
                        if sub == 0 {
                            return out;
                        }
                        sub = (sub - 1) & maybe;
                    }
                }
                _ => honours::value(e, x.h, 0).map(|v| Range::point(v as i32)),
            }
        }
        _ => None,
    }
}

/// `Facts::losers` of a holding in exact lengths.
fn losers(h: u16, len: &[i32; 4]) -> i32 {
    (0..4)
        .map(|s| {
            let n = len[s].min(3);
            let held = |r: i32| (h >> (4 * s as i32 + r) & 1) as i32;
            n - held(0) - (n >= 2) as i32 * held(1) - (n >= 3) as i32 * held(2)
        })
        .sum()
}

fn compare(op: CmpOp, l: Range, r: Range) -> Tri {
    let le = |a: Range, b: Range| {
        if a.hi <= b.lo {
            Tri::True
        } else if a.lo > b.hi {
            Tri::False
        } else {
            Tri::Unknown
        }
    };
    match op {
        CmpOp::Le => le(l, r),
        CmpOp::Ge => le(r, l),
        CmpOp::Gt => le(l, r).negate(),
        CmpOp::Lt => le(r, l).negate(),
        CmpOp::Eq | CmpOp::Ne => {
            let eq = if l.hi < r.lo || r.hi < l.lo {
                Tri::False
            } else if l.lo == l.hi && l == r {
                Tri::True
            } else {
                Tri::Unknown
            };
            if op == CmpOp::Eq {
                eq
            } else {
                eq.negate()
            }
        }
    }
}

/// Does the hand `x` meet `e`? Unknown for what `x` leaves open and for
/// every term not read here.
fn cond(e: &Expr, x: &View) -> Tri {
    match e {
        Expr::And { all } => {
            let mut out = Tri::True;
            for c in all {
                out = out.and(cond(c, x));
                if out == Tri::False {
                    break;
                }
            }
            out
        }
        Expr::Or { any } => {
            let mut out = Tri::False;
            for c in any {
                out = out.or(cond(c, x));
                if out == Tri::True {
                    break;
                }
            }
            out
        }
        Expr::Not { expr } => cond(expr, x).negate(),
        _ => leaf(e, x),
    }
}

fn leaf(e: &Expr, x: &View) -> Tri {
    match e {
        Expr::Cmp { cmp, lhs, rhs } => match (term(lhs, x), term(rhs, x)) {
            (Some(l), Some(r)) => compare(*cmp, l, r),
            _ => Tri::Unknown,
        },
        Expr::InRange { expr, lo, hi } => match (term(expr, x), term(lo, x), term(hi, x)) {
            (Some(v), Some(l), Some(h)) => compare(CmpOp::Ge, v, l).and(compare(CmpOp::Le, v, h)),
            _ => Tri::Unknown,
        },
        Expr::InSet { expr, values } => match term(expr, x) {
            Some(v) => {
                let inside = |n: &&i64| (v.lo as i64..=v.hi as i64).contains(n);
                match values.iter().filter(inside).count() {
                    0 => Tri::False,
                    n if n as i32 == v.hi - v.lo + 1 => Tri::True,
                    _ => Tri::Unknown,
                }
            }
            None => Tri::Unknown,
        },
        Expr::Shape { pattern } => shape_possible(&x.len, pattern),
        Expr::Path { path } if path.len() == 1 => match (path[0].name.as_str(), &path[0].args) {
            ("balanced", None) => x.balanced,
            ("has", Some(_)) => match honours::value(e, x.h, 0) {
                Some(v) => Tri::from_bool(v != 0),
                None => Tri::Unknown,
            },
            _ => Tri::Unknown,
        },
        _ => Tri::Unknown,
    }
}

// ── Over every holding at once ───────────────────────────────────────

/// What of a holding a condition reads.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Reads {
    /// Nothing: the same for every holding.
    Nothing,
    /// The HCP alone.
    Hcp,
    /// The cards.
    Cards,
}

fn reads(e: &Expr) -> Reads {
    let max = |x: &[&Expr]| x.iter().map(|e| reads(e)).max().unwrap_or(Reads::Nothing);
    match e {
        Expr::Neg { expr } | Expr::InSet { expr, .. } => reads(expr),
        Expr::Arith { lhs, rhs, .. } | Expr::Cmp { lhs, rhs, .. } => max(&[lhs, rhs]),
        Expr::InRange { expr, lo, hi } => max(&[expr, lo, hi]),
        Expr::Path { path } if path.len() == 1 => match path[0].name.as_str() {
            "hcp" | "points" | "suit_points" | "tp" => Reads::Hcp,
            "hcp_in" | "has" | "quality" | "controls" | "keycards" | "losers" | "relay_count"
            | "relay_walk" => Reads::Cards,
            _ => Reads::Nothing,
        },
        _ => Reads::Nothing,
    }
}

/// The holdings on which a condition is possible (not false), and those on
/// which it is certain (true). `None`: every holding.
type Sets = (Arc<HonSet>, Arc<HonSet>);

fn both(e: &Expr, x: &mut View) -> Sets {
    thread_local! {
        static ENDS: (Arc<HonSet>, Arc<HonSet>) =
            (Arc::new(HonSet::empty()), Arc::new(HonSet::full()));
    }
    let none = || ENDS.with(|s| s.0.clone());
    let every = || ENDS.with(|s| s.1.clone());
    let pick = |t: Tri| match t {
        Tri::True => (every(), every()),
        Tri::False => (none(), none()),
        Tri::Unknown => (every(), none()),
    };
    let meet = |a: Arc<HonSet>, b: Arc<HonSet>| {
        if a.is_full() {
            b
        } else if b.is_full() {
            a
        } else {
            Arc::new(a.and(&b))
        }
    };
    let join = |a: Arc<HonSet>, b: Arc<HonSet>| {
        if a.is_empty() {
            b
        } else if b.is_empty() {
            a
        } else {
            Arc::new(a.or(&b))
        }
    };
    match e {
        Expr::And { all } => {
            let mut out = pick(Tri::True);
            for c in all {
                let s = both(c, x);
                out = (meet(out.0, s.0), meet(out.1, s.1));
            }
            return out;
        }
        Expr::Or { any } => {
            let mut out = pick(Tri::False);
            for c in any {
                let s = both(c, x);
                out = (join(out.0, s.0), join(out.1, s.1));
            }
            return out;
        }
        Expr::Not { expr } => {
            let s = both(expr, x);
            return (Arc::new(s.1.not()), Arc::new(s.0.not()));
        }
        _ => {}
    }
    match reads(e) {
        Reads::Nothing => pick(leaf(e, x)),
        Reads::Hcp => {
            // One verdict for each HCP total.
            let by: [Tri; 41] = std::array::from_fn(|p| {
                x.hcp = p as i32;
                leaf(e, x)
            });
            let of = |t: Tri| {
                Arc::new(HonSet::with_points(|p| {
                    by[p] == Tri::True || (t == Tri::Unknown && by[p] == Tri::Unknown)
                }))
            };
            (of(Tri::Unknown), of(Tri::True))
        }
        Reads::Cards => {
            // Honour conditions come from their own cache.
            let (sure, maybe) = x.single;
            if let Some(may) = honours::condition_set(e, sure, maybe) {
                if !honours::reads_lengths(e) || maybe == 0 {
                    return (may.clone(), may);
                }
                let not = Expr::Not {
                    expr: Box::new(e.clone()),
                };
                if let Some(fails) = honours::condition_set(&not, sure, maybe) {
                    return (may, Arc::new(fails.not()));
                }
            }
            let (mut may, mut sure) = (HonSet::empty(), HonSet::empty());
            for h in 0..=u16::MAX {
                x.hold(h);
                match leaf(e, x) {
                    Tri::True => {
                        may.insert(h);
                        sure.insert(h);
                    }
                    Tri::Unknown => may.insert(h),
                    Tri::False => {}
                }
            }
            (Arc::new(may), Arc::new(sure))
        }
    }
}

/// The key of a condition's holdings: its number (`intern_expr`), the
/// lengths, and the weights `points` and `suit_points` are counted by.
type SetKey = (u32, Shape, [i32; 3]);

/// Conditions remembered a thread, 8 KB each at most.
const SETS: usize = 1024;

/// The holdings on which condition `e` (numbered `id`) is not ruled out,
/// for a hand of `shape`; `None` when it rules none out.
pub fn possible(id: u32, e: &Expr, shape: &Shape, v: Valuation) -> Option<Arc<HonSet>> {
    thread_local! {
        static CACHE: RefCell<HashMap<SetKey, Option<Arc<HonSet>>>> = RefCell::default();
    }
    let key = (id, *shape, [v.ten, v.nt_length, v.length]);
    if let Some(s) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return s;
    }
    let s = both(e, &mut View::of(shape, v)).0;
    let s = (!s.is_full()).then_some(s);
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= SETS {
            c.clear();
        }
        c.insert(key, s.clone());
    });
    s
}

// ── Over a complete hand ─────────────────────────────────────────────

/// Is `e` a bound on the HCP or one suit's length alone (or several of
/// them, all to hold)? The ranges a hand is drawn from hold it already.
fn drawn_by(e: &Expr) -> bool {
    let simple = |e: &Expr| {
        matches!(e, Expr::Path { path } if path.len() == 1 && path[0].args.is_none()
            && (path[0].name == "hcp" || suit_index(&path[0].name).is_some()))
    };
    let int = |e: &Expr| matches!(e, Expr::Int { .. });
    match e {
        Expr::And { all } => all.iter().all(drawn_by),
        Expr::Cmp { cmp, lhs, rhs } => {
            *cmp != CmpOp::Ne && (simple(lhs) && int(rhs) || int(lhs) && simple(rhs))
        }
        Expr::InRange { expr, lo, hi } => simple(expr) && int(lo) && int(hi),
        _ => false,
    }
}

/// Everything a seat has shown, to ask of a complete hand: the conditions
/// its ranges do not already hold.
#[derive(Clone)]
pub struct Shown {
    conds: Vec<(u32, Expr)>,
    v: Valuation,
}

/// The conditions by number, which is what tells two apart.
impl std::fmt::Debug for Shown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list()
            .entries(self.conds.iter().map(|c| c.0))
            .finish()
    }
}

impl Shown {
    /// `None` when the ranges hold every condition.
    pub fn new<'a>(
        conds: impl IntoIterator<Item = (u32, &'a Expr)>,
        v: Valuation,
    ) -> Option<Shown> {
        let mut out: Vec<(u32, Expr)> = Vec::new();
        for (id, e) in conds {
            if !drawn_by(e) && !out.iter().any(|c| c.0 == id) {
                out.push((id, e.clone()));
            }
        }
        (!out.is_empty()).then_some(Shown { conds: out, v })
    }

    /// May a hand of these cards (a bit a rank, the deuce lowest) be the
    /// seat's? Not when a condition is certainly false of it.
    pub fn admits(&self, cards: &[u16; 4]) -> bool {
        let len = cards.map(|c| Range::point(c.count_ones() as i32));
        let shape = Shape {
            len,
            balanced: Tri::Unknown,
            freak: Tri::True,
        };
        let mut x = View::of(&shape, self.v);
        let mut h = 0;
        for (s, c) in cards.iter().enumerate() {
            for r in 0..4 {
                if c >> (12 - r) & 1 == 1 {
                    h |= honours::card_bit(s, r);
                }
            }
        }
        x.hold(h);
        x.tens = Range::point(cards.iter().filter(|c| *c >> 8 & 1 == 1).count() as i32);
        self.conds.iter().all(|(_, e)| cond(e, &x) != Tri::False)
    }

    /// The holdings the conditions leave a hand of exactly these lengths
    /// (its tens unknown); `None` for every one.
    pub fn holdings(&self, len: &[usize; 4]) -> Option<HonSet> {
        let shape = Shape {
            len: len.map(|n| Range::point(n as i32)),
            balanced: Tri::Unknown,
            freak: Tri::True,
        };
        let mut out: Option<HonSet> = None;
        for (id, e) in &self.conds {
            if let Some(s) = possible(*id, e, &shape, self.v) {
                out = Some(out.map_or_else(|| (*s).clone(), |o| o.and(&s)));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knowledge::{intern_expr, SeatKnowledge};
    use crate::tricks::deal;

    fn expr(s: &str) -> Expr {
        let src = format!("module t \"t\"\n\nwhen opening\n  P \"x\" shows {s}\n");
        bidspec::parse(&src, "t").unwrap().contexts[0].rules[0]
            .shows
            .clone()
            .unwrap()
    }

    const TWO_WAY: &str = "hcp=9..11 | (hcp>=15, controls>=4)";

    /// Partner shows a two-way hand, then 3=4=3=3, then his controls.
    fn two_way(answer: &str) -> SeatKnowledge {
        let mut k = SeatKnowledge::default();
        for s in [
            &format!("balanced, ({TWO_WAY})"),
            "S=3, H=4, D=3, C=3",
            answer,
        ] {
            k.add(expr(s));
            k.add_honours(expr(s));
            k.settle_honours();
        }
        k
    }

    #[test]
    fn an_answer_rules_out_one_kind_of_hand() {
        let k = two_way("controls=3");
        assert_eq!(k.hcp, Range::new(9, 11));
        let set = k.honours(0);
        assert!(!set.is_empty());
        for h in set.iter() {
            assert!((9..=11).contains(&honours::points(h)));
            assert_eq!(honours::controls(h), 3);
        }
    }

    #[test]
    fn both_kinds_stay_until_an_answer_decides() {
        let k = two_way("controls=4");
        let set = k.honours(0);
        let worth =
            |r: std::ops::RangeInclusive<i32>| set.iter().any(|h| r.contains(&honours::points(h)));
        assert!(worth(9..=11) && worth(15..=37));
        // Between the two there is nothing.
        assert!(!worth(12..=14) && !worth(0..=8));
        assert_eq!(k.hcp.lo, 9);
        // Seven controls cannot be had in eleven points.
        assert!(two_way("controls=7").hcp.lo >= 15);
    }

    #[test]
    fn open_lengths_rule_nothing_out() {
        let e = expr("(S>=5, hcp>=12) | hcp<=5");
        let id = intern_expr(&e);
        let mut shape = Shape {
            len: [Range::new(0, 13); 4],
            balanced: Tri::Unknown,
            freak: Tri::Unknown,
        };
        let v = Valuation::default();
        let ten = honours::card_bit(3, 0) | honours::card_bit(2, 0) | honours::card_bit(1, 2);
        let twelve = ten | honours::card_bit(0, 2);
        let set = possible(id, &e, &shape, v).unwrap();
        assert!(set.contains(twelve) && !set.contains(ten));
        // Four spades settle it: five points at most.
        shape.len[3] = Range::new(2, 4);
        let set = possible(id, &e, &shape, v).unwrap();
        assert!(!set.contains(twelve) && set.contains(honours::card_bit(3, 0)));
        // A term not read here leaves every holding.
        let e = expr("quick_tricks >= 3");
        assert!(possible(intern_expr(&e), &e, &shape, v).is_none());
    }

    /// The two evaluators agree: a complete hand meets a condition only
    /// when its holding is among those the condition leaves in its shape,
    /// and what `Facts` counts is what is counted here.
    #[test]
    fn a_hand_and_its_holding_agree() {
        let conds = [
            TWO_WAY,
            "hcp + length_points >= 12, !(S>=5, quality(S) >= 2)",
            "points >= 11 | has(Q,S)",
            "suit_points = 9..12",
            "tp(H) >= 10, H >= 3",
            "hcp - hcp_in(S) >= 8",
            "losers <= 7 | shape 4-3-3-3",
            "!(balanced, hcp=15..17)",
            "controls in 2|4|5",
            "longest >= 6 | keycards(H) = 2",
        ];
        let v = Valuation::default();
        let mut rng = deal::Rng(7);
        for c in conds {
            let e = expr(c);
            let id = intern_expr(&e);
            let shown = Shown::new([(id, &e)], v).unwrap();
            let (mut yes, mut no) = (0, 0);
            for _ in 0..40 {
                let (a, _) = deal::deal_two(&[deal::FULL; 4], &mut rng);
                let (hand, _) = deal::deal_two(&a, &mut rng);
                let len = deal::len_of(&hand).map(|n| n as usize);
                let mut h = 0;
                for s in 0..4 {
                    for r in 0..4 {
                        if hand[s] >> (12 - r) & 1 == 1 {
                            h |= honours::card_bit(s, r);
                        }
                    }
                }
                let held = shown.holdings(&len).is_none_or(|s| s.contains(h));
                if shown.admits(&hand) {
                    yes += 1;
                    assert!(held, "{c}: {hand:?}");
                } else {
                    no += 1;
                    // Only a ten can make the difference.
                    assert!(!held || c.contains("points >="), "{c}: {hand:?}");
                }
            }
            assert!(yes > 0 && no > 0, "{c}: {yes} {no}");
        }
    }
}
