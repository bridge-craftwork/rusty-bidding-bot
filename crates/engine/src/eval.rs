//! Evaluating `.bid` expressions.
//!
//! The actor's own hand is exact when choosing a call (`Ctx::hand` is set)
//! and a set of ranges otherwise. Other seats are always ranges, so a
//! comparison about them is `Tri::True` only when it is known.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use bidspec::ast::{ArithOp, CallSpec, CmpOp, Expr, Segment, StrainSpec};
use bridge_types::{Call, Direction, Strain};

use crate::facts::{Facts, Valuation, ACE, JACK, KING, QUEEN};
use crate::knowledge::{suit_index, Range, SeatKnowledge, Tri, SUITS};
use crate::position::{Forcing, Position};

#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    Num(Range),
    Bool(Tri),
    Suit(usize),
    Strain(Strain),
    Call(Call),
    /// Shared, not owned: values are cloned out of the bindings and the
    /// card parameters on every read, and a `String` would allocate each
    /// time. Prints (`Debug`) exactly as a `String` does.
    Sym(std::sync::Arc<str>),
    /// `kind(args)` as written in `sets ask=keycards(trump)`.
    Ask(String, Vec<Strain>),
    /// No value: no trump agreed, no call made yet.
    Nothing,
}

/// A fast hasher for the short names the evaluator looks up (FxHash, as
/// rustc uses): the bindings and parameters are read on every name
/// evaluated, and SipHash was a tenth of a comparison run. Nothing
/// iterates these maps in an order that matters (`engine::sorted` sorts).
#[derive(Default, Clone, Copy)]
pub struct FxHasher {
    hash: u64,
}

impl FxHasher {
    #[inline]
    fn add(&mut self, word: u64) {
        self.hash = (self.hash.rotate_left(5) ^ word).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}

impl std::hash::Hasher for FxHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            self.add(u64::from_le_bytes(c.try_into().unwrap()));
        }
        let rest = chunks.remainder();
        if !rest.is_empty() {
            let mut w = [0u8; 8];
            w[..rest.len()].copy_from_slice(rest);
            self.add(u64::from_le_bytes(w));
        }
    }
    #[inline]
    fn write_u8(&mut self, i: u8) {
        self.add(i as u64);
    }
    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.add(i as u64);
    }
    #[inline]
    fn finish(&self) -> u64 {
        self.hash
    }
}

pub type FastHash = std::hash::BuildHasherDefault<FxHasher>;

pub type Bindings = HashMap<String, Val, FastHash>;

/// A module's parameters by name (`System::params`).
pub type Params = HashMap<String, Val, FastHash>;

/// The module parameter that carries the id of the module's relay answer
/// scheme (`relay::registry`): set when the system is built, for a module
/// of a convention that has one. Not a name a rule can write.
pub(crate) const RELAY_PARAM: &str = "$relay";

/// The module parameter (this, then the word) that carries the id of an answer
/// list (`relay::list`): set in every module. Not a name a rule can write.
pub(crate) const LIST_PARAM: &str = "$answers:";

pub fn strain_of_suit(s: usize) -> Strain {
    [
        Strain::Clubs,
        Strain::Diamonds,
        Strain::Hearts,
        Strain::Spades,
    ][s]
}

pub fn suit_of_strain(s: Strain) -> Option<usize> {
    match s {
        Strain::Clubs => Some(0),
        Strain::Diamonds => Some(1),
        Strain::Hearts => Some(2),
        Strain::Spades => Some(3),
        Strain::NoTrump => None,
    }
}

/// A strain as an index, clubs 0 to notrump 4.
pub fn strain_index(s: Strain) -> usize {
    match s {
        Strain::Clubs => 0,
        Strain::Diamonds => 1,
        Strain::Hearts => 2,
        Strain::Spades => 3,
        Strain::NoTrump => 4,
    }
}

pub fn strain_from_spec(s: bidspec::ast::Strain) -> Strain {
    use bidspec::ast::Strain as S;
    match s {
        S::C => Strain::Clubs,
        S::D => Strain::Diamonds,
        S::H => Strain::Hearts,
        S::S => Strain::Spades,
        S::N => Strain::NoTrump,
    }
}

fn quality_level(word: &str) -> Option<i32> {
    Some(match word {
        "poor" => 0,
        "fair" => 1,
        "good" => 2,
        "excellent" => 3,
        _ => return None,
    })
}

fn rank_value(word: &str) -> Option<u8> {
    Some(match word {
        "A" => ACE,
        "K" => KING,
        "Q" => QUEEN,
        "J" => JACK,
        "T" => 10,
        _ => return None,
    })
}

/// A name the evaluator accepts and what it means. The lists below are
/// both what `check_terms` allows and the reference `rbb bid terms`
/// prints (docs/CONTRACT.md), so a new term is documented where it is
/// added.
#[derive(Debug, Clone, Copy)]
pub struct Term {
    pub name: &'static str,
    /// How it takes arguments, as written: `(x)`, `(rank, x)`; empty for none.
    pub args: &'static str,
    pub meaning: &'static str,
}

const fn t(name: &'static str, meaning: &'static str) -> Term {
    Term {
        name,
        args: "",
        meaning,
    }
}

const fn f(name: &'static str, args: &'static str, meaning: &'static str) -> Term {
    Term {
        name,
        args,
        meaning,
    }
}

/// `relay.answer`, as a rule writes it.
fn is_relay_answer(path: &[Segment]) -> bool {
    path.len() == 2
        && path[0].name == "relay"
        && path[0].args.is_none()
        && path[1].name == "answer"
        && path[1].args.is_none()
}

/// The exact lengths a seat's calls have settled, by suit index.
fn exact_lengths(len: &[Range; 4]) -> Option<[u8; 4]> {
    let mut out = [0u8; 4];
    for (i, r) in len.iter().enumerate() {
        if r.lo != r.hi || !(0..=13).contains(&r.lo) {
            return None;
        }
        out[i] = r.lo as u8;
    }
    Some(out)
}

/// The honour holdings a seat's calls allow, not tied to its HCP (the
/// relay's counts are facts its calls state).
fn untied_set(k: &SeatKnowledge) -> crate::honours::HonSet {
    match &k.hon {
        Some(h) => (**h).clone(),
        None => crate::honours::HonSet::full(),
    }
}

/// A hand's holding of the sixteen honours.
pub(crate) fn holding_of(f: &Facts) -> u16 {
    let mut m = 0;
    for s in 0..4 {
        for (r, rank) in [ACE, KING, QUEEN, JACK].into_iter().enumerate() {
            if f.has(s, rank) {
                m |= crate::honours::card_bit(s, r);
            }
        }
    }
    m
}

/// A strain's rank in the bidding order C D H S N.
pub(crate) fn strain_rank(s: Strain) -> u8 {
    match s {
        Strain::Clubs => 0,
        Strain::Diamonds => 1,
        Strain::Hearts => 2,
        Strain::Spades => 3,
        Strain::NoTrump => 4,
    }
}

fn named(list: &[Term], n: &str) -> bool {
    list.iter().any(|t| t.name == n)
}

/// Words that stand for themselves (`we.forcing = game`, `quality(x) >= good`).
const SYMBOLS: &[Term] = &[
    t(
        "game",
        "a forcing level (`we.forcing = game`), and a strength band",
    ),
    t(
        "round",
        "a forcing level: partner may not pass at the next turn",
    ),
    t(
        "none",
        "no forcing level; with `is`, no trump agreed (`we.trump is none`)",
    ),
    t(
        "suit",
        "with `is`: the agreed trump is a suit (`we.trump is suit`)",
    ),
    t("notrump", "with `is`: the agreed strain is notrump"),
    t(
        "top",
        "in `strength(mine, his, top)`: partner's likely top, not his floor",
    ),
    t("poor", "suit quality 0: none of A, K, Q"),
    t("fair", "suit quality 1: one of A, K, Q"),
    t("good", "suit quality 2: two of A, K, Q"),
    t("excellent", "suit quality 3: A, K and Q"),
    t(
        "signoff",
        "strength band: too weak to invite (`strength=signoff`)",
    ),
    t(
        "invite",
        "strength band: invitational opposite partner's range",
    ),
    t("slam_invite", "strength band: enough to invite slam"),
    t(
        "slam",
        "strength band: enough for slam opposite partner's minimum",
    ),
    t("A", "the ace, in `has(A, x)`"),
    t("K", "the king, in `has(K, x)`"),
    t("Q", "the queen, in `has(Q, x)`"),
    t("J", "the jack, in `has(J, x)`"),
    t("T", "the ten, in `has(T, x)`"),
];
/// Strength bands, weakest first (see `Ctx::strength_as_hcp`).
pub const BANDS: [&str; 5] = ["signoff", "invite", "game", "slam_invite", "slam"];
/// Combined HCP for game and for small slam.
/// `captain`: partner's shown range is at most this wide (high minus low,
/// so 3 is a range of four points: 12-15).
const CAPTAIN_WIDTH: i32 = 3;

fn flip(op: CmpOp) -> CmpOp {
    match op {
        CmpOp::Lt => CmpOp::Gt,
        CmpOp::Le => CmpOp::Ge,
        CmpOp::Gt => CmpOp::Lt,
        CmpOp::Ge => CmpOp::Le,
        o => o,
    }
}

/// My own hand, exact while I choose a call (bare, or `me.`); what I
/// have shown otherwise.
const SELF_ATTRS: &[Term] = &[
    t("hcp", "high-card points (A 4, K 3, Q 2, J 1)"),
    t("tens", "tens held"),
    t(
        "wasted_hcp",
        "HCP wasted opposite partner's shown shortness: K, Q, J of a suit he has shown at most one card in, the ace too opposite a shown void",
    ),
    t(
        "working_hcp",
        "HCP that work opposite partner's shown shortness: `hcp - wasted_hcp` (all of them while he has shown none)",
    ),
    t(
        "points",
        "total points: HCP + 1/2 a ten + 1 a card beyond four (whole part)",
    ),
    t(
        "suit_points",
        "suit points: HCP + 1/2 a card beyond four (whole part)",
    ),
    t("balanced", "4-3-3-3, 4-4-3-2 or 5-3-3-2"),
    t(
        "semibalanced",
        "no singleton or void, no suit longer than six",
    ),
    t("shortest", "length of the shortest suit"),
    t("longest", "length of the longest suit"),
    t("second_longest", "length of the second-longest suit"),
    t(
        "length_points",
        "one for each card beyond four in every suit",
    ),
    t("controls", "controls: ace 2, king 1"),
    t(
        "hand_quality",
        "what the hand is worth beyond its HCP, in hundredths of a point: each honour against 4-3-2-1, tens and nines with an honour or four cards, length beyond four, unguarded honours (tuning `valuation.hand_quality.*`)",
    ),
    t(
        "good_hand",
        "a hand that plays better than its HCP: `hand_quality` at or above the cut for the scoring and my vulnerability (tuning `valuation.good_hand.*`)",
    ),
    t("losers", "losing-trick count"),
    t(
        "quick_tricks",
        "quick tricks, whole part: A-K 2, A-Q 1½, A 1, K-Q 1, K-x ½ (Culbertson)",
    ),
    t(
        "bare_suits",
        "how many side suits are `bare(x)`: 2+ cards without the ace or king",
    ),
];
/// Functions of my own hand (bare, or `me.`).
const SELF_FUNCS: &[Term] = &[
    f(
        "power",
        "[(measure)]",
        "the balance of power in a measure (`power(points) is ours`); bare `power` is HCP",
    ),
    f(
        "maximum",
        "[(measure)]",
        "my hand in the top of the range my own calls have shown (HCP, or `maximum(points)`): the top two points; in a three-point range the top one, and the middle one when `good_hand` (Rick 2026-12-10, ruling d). `maximum(tp(x))`: my support points in the top 40% (rounded up, at least two points) of the likely total-points range my calls have shown",
    ),
    f(
        "minimum",
        "[(measure)]",
        "my hand in the bottom of the range my own calls have shown: the bottom two points; in a three-point range the bottom one, and the middle one when not `good_hand`. `minimum(tp(x))`: my support points in the bottom 40% (rounded up, at least two points) of the likely total-points range my calls have shown (Rick 2026-12-14, fast arrival: a 1S opener 15 or less)",
    ),
    f(
        "strength",
        "(mine, his[, at])",
        "a band (`strength(points, hcp) >= game`): my measure (hcp, points, tp(x), hcp + length_points, ...) against partner's likely floor in his (hcp, points, suit_points), at the rules' combined values: invite 23, game 25, slam try 31, slam `valuation.slam_points`, whatever the scoring. A third argument reads him elsewhere: `top` his likely top (game opposite his maximum), or a nominal floor, a number or parameter (the card's minimum for his call, `strength(points, hcp, min_open)`), never below his honest floor",
    ),
    f(
        "tp",
        "(x)",
        "total points with x as trump: support points, shortness capped by trumps held",
    ),
    f(
        "keycards",
        "(x)",
        "aces plus the king of x (`keycards(N)`: the four aces)",
    ),
    f("has", "(rank, x)", "holds that card (A K Q J T) in x"),
    f(
        "quality",
        "(x)",
        "top honours (A, K, Q) in x: poor 0, fair 1, good 2, excellent 3",
    ),
    f("top5", "(x)", "how many of A K Q J T are held in x"),
    f(
        "hcp_in",
        "(x)",
        "my HCP in x (A 4, K 3, Q 2, J 1): `hcp - hcp_in(s)` leaves out a short suit's honour",
    ),
    f("stop", "(x)", "a stopper in x: A, Kx, Qxx or Jxxx"),
    f(
        "bare",
        "(x)",
        "x is a side suit (not the agreed trump) of 2+ cards without the ace or king",
    ),
    f(
        "hand_quality",
        "(table)",
        "a fitted count's margin, in hundredths: the hand's count by the fitted table `tuning.valuation.hand_quality.fitted.<table>` (weights by shape for honours, tens, short majors without A or K, shape and short suits) less the table's threshold; 0 or more reaches it. Unknown for another seat",
    ),
    f(
        "safe_level",
        "(x)",
        "the level our trumps make safe, the Law of Total Tricks: `we.fit(x).min - 6`",
    ),
];

/// Printed name of a strain for explanations.
pub fn strain_symbol(s: Strain) -> &'static str {
    match s {
        Strain::Clubs => "♣",
        Strain::Diamonds => "♦",
        Strain::Hearts => "♥",
        Strain::Spades => "♠",
        Strain::NoTrump => "NT",
    }
}

pub struct Ctx<'a> {
    pub pos: &'a Position,
    pub actor: Direction,
    /// The actor's exact hand, when choosing a call.
    pub hand: Option<&'a Facts>,
    /// The rule's module parameters.
    pub params: &'a Params,
    /// How total points are counted.
    pub valuation: Valuation,
    /// Another seat's knowledge capped by my own HCP (`seat_attr`), shared
    /// by the evaluations of one position: building it narrows the seat's
    /// ranges by every constraint again, once per attribute read without
    /// the cache.
    pub private: Option<&'a PrivateCache>,
}

/// Capped knowledge by (seat, HCP bound), for one position (`Ctx::private`).
pub type PrivateCache = RefCell<HashMap<(usize, i32), Rc<SeatKnowledge>, FastHash>>;

type R<T> = Result<T, String>;

/// Layer 1 and its source (`Ctx::slam_layer1`).
struct Layer1 {
    odds: crate::slam::Odds,
    top: Option<crate::slam::Odds>,
    /// The counter's layouts, main and at partner's top (`None` from the table).
    counts: Option<crate::tricks::odds::Counts>,
    top_counts: Option<crate::tricks::odds::Counts>,
}

impl Layer1 {
    /// What the menu reads (docs/TRICK-COUNTER.md section 14): the counter's distributions
    /// and its layouts split by the keycards an ask finds missing; from the table, its p11,
    /// p12 and p13 as lumped distributions, split by its three keycard classes. Each part falls back on the table's where the counter has none.
    fn menu_input(&self, vul: bool, def_vul: bool) -> crate::menu::WorthInput {
        let lump =
            |o: &crate::slam::Odds| crate::menu::lays_of(&crate::menu::lumped(o.p11, o.p12, o.p13));
        let (now, answers) = match &self.counts {
            Some(c) => (c.lays(), c.answers()),
            None => (
                lump(&self.odds),
                self.odds.by_missing.map(|m| {
                    (
                        m.w.max(0.0),
                        crate::menu::lays_of(&crate::menu::lumped(m.p11, m.p12, m.p13)),
                    )
                }),
            ),
        };
        let top = match (&self.top_counts, &self.top) {
            (Some(c), _) => c.lays(),
            (None, Some(o)) => lump(o),
            (None, None) => now.clone(),
        };
        crate::menu::WorthInput {
            now,
            answers,
            top,
            vul,
            def_vul,
            doubled: true,
        }
    }
}

/// `Ctx::keycard_odds_inputs`.
struct KcInputs {
    t: usize,
    /// My keycards; partner lacks `5 - m` of them at most.
    m: usize,
    fits: Vec<usize>,
    lo: i32,
    hi: i32,
}

impl<'a> Ctx<'a> {
    fn partner(&self) -> Direction {
        self.actor.partner()
    }

    /// Evaluate a condition.
    pub fn cond(&self, e: &Expr, b: &mut Bindings) -> R<Tri> {
        match self.eval(e, b)? {
            Val::Bool(t) => Ok(t),
            other => Err(format!("`{e}` is not a condition (it is {other:?})")),
        }
    }

    pub fn eval(&self, e: &Expr, b: &mut Bindings) -> R<Val> {
        Ok(match e {
            Expr::And { all } => {
                let mut t = Tri::True;
                for sub in all {
                    t = t.and(self.cond(sub, b)?);
                    if t == Tri::False {
                        break;
                    }
                }
                Val::Bool(t)
            }
            Expr::Or { any } => {
                let mut t = Tri::False;
                for sub in any {
                    t = t.or(self.cond(sub, b)?);
                    if t == Tri::True {
                        break;
                    }
                }
                Val::Bool(t)
            }
            Expr::Not { expr } => Val::Bool(self.cond(expr, b)?.negate()),
            Expr::Maybe { expr } => Val::Bool(Tri::from_bool(self.cond(expr, b)? != Tri::False)),
            Expr::Cmp { cmp, lhs, rhs } => {
                if let Some(e) = self.strength_as_points(*cmp, lhs, rhs)? {
                    return self.eval(&e, b);
                }
                let (l, r) = (self.eval(lhs, b)?, self.eval(rhs, b)?);
                Val::Bool(self.compare(*cmp, &l, &r)?)
            }
            Expr::InRange { expr, lo, hi } => {
                let n = self.num(&self.eval(expr, b)?)?;
                let lo = self.num(&self.eval(lo, b)?)?;
                let hi = self.num(&self.eval(hi, b)?)?;
                Val::Bool(if n.lo >= lo.hi && n.hi <= hi.lo {
                    Tri::True
                } else if n.hi < lo.lo || n.lo > hi.hi {
                    Tri::False
                } else {
                    Tri::Unknown
                })
            }
            Expr::InSet { expr, values } => {
                let n = self.num(&self.eval(expr, b)?)?;
                let hits = values
                    .iter()
                    .filter(|v| n.lo <= **v as i32 && **v as i32 <= n.hi)
                    .count();
                Val::Bool(match (n.as_point(), hits) {
                    (_, 0) => Tri::False,
                    (Some(_), _) => Tri::True,
                    _ => Tri::Unknown,
                })
            }
            Expr::Is { expr, what, not } if is_power(expr) => {
                let p = self.power_cond(expr, what)?;
                let t = self.cond(&p, b)?;
                Val::Bool(if *not { t.negate() } else { t })
            }
            Expr::Is { expr, what, not } if is_compete(expr) => {
                let p = self.compete_cond(expr, what, b)?;
                let t = self.cond(&p, b)?;
                Val::Bool(if *not { t.negate() } else { t })
            }
            Expr::Is { expr, what, not } if is_game(expr) => {
                let p = self.game_cond(expr, what, b)?;
                let t = self.cond(&p, b)?;
                Val::Bool(if *not { t.negate() } else { t })
            }
            Expr::Is { expr, what, not } => {
                let v = self.eval(expr, b)?;
                let t = match (what.as_str(), &v) {
                    // A named value: a card option (`style is relay`) or a
                    // symbol (`we.forcing is none`). Before the names below,
                    // which an option may share.
                    (name, Val::Sym(s)) => &**s == name,
                    ("suit", Val::Strain(s)) => *s != Strain::NoTrump,
                    ("suit", Val::Suit(_)) => true,
                    ("notrump", Val::Strain(s)) => *s == Strain::NoTrump,
                    ("none", Val::Nothing) => true,
                    ("suit" | "notrump" | "none", _) => false,
                    // An unset card option is none of its values.
                    (_, Val::Nothing) => false,
                    // Any other name is a suit: do both name the same one?
                    (name, _) => {
                        let other = self.eval(&path_expr(name), b)?;
                        match (strain_value(&v), strain_value(&other)) {
                            (Some(a), Some(c)) => a == c,
                            (None, None) => true,
                            _ => false,
                        }
                    }
                };
                Val::Bool(Tri::from_bool(t != *not))
            }
            Expr::Asked { kind } => {
                let ask = self
                    .pos
                    .side_state(self.actor)
                    .ask
                    .as_ref()
                    .filter(|a| a.by == self.partner());
                Val::Bool(Tri::from_bool(self.match_ask(ask, kind.as_deref(), b)?))
            }
            Expr::Answered { kind } => {
                let ans = self
                    .pos
                    .side_state(self.actor)
                    .answered
                    .as_ref()
                    .filter(|a| a.by == self.actor);
                Val::Bool(Tri::from_bool(self.match_ask(ans, kind.as_deref(), b)?))
            }
            Expr::Shape { pattern } => match self.hand {
                Some(f) => Val::Bool(Tri::from_bool(
                    f.shape_matches(pattern)
                        .ok_or_else(|| format!("bad shape `{pattern}`"))?,
                )),
                None => Val::Bool(Tri::Unknown),
            },
            Expr::Arith { arith, lhs, rhs } => {
                let l = self.num(&self.eval(lhs, b)?)?;
                let r = self.num(&self.eval(rhs, b)?)?;
                Val::Num(match arith {
                    ArithOp::Add => Range::new(l.lo + r.lo, l.hi + r.hi),
                    ArithOp::Sub => Range::new(l.lo - r.hi, l.hi - r.lo),
                })
            }
            Expr::Neg { expr } => {
                let n = self.num(&self.eval(expr, b)?)?;
                Val::Num(Range::new(-n.hi, -n.lo))
            }
            Expr::Int { value } => Val::Num(Range::point(*value as i32)),
            Expr::Call { call } => match self.concrete_call(call, b)? {
                Some(c) => Val::Call(c),
                None => Val::Nothing,
            },
            Expr::Path { path } => match self.range_position(path)? {
                Some(e) => self.eval(&e, b)?,
                None => self.path(path, b)?,
            },
        })
    }

    fn match_ask(
        &self,
        ask: Option<&crate::position::Ask>,
        kind: Option<&Expr>,
        b: &mut Bindings,
    ) -> R<bool> {
        let Some(ask) = ask else { return Ok(false) };
        let Some(kind) = kind else { return Ok(true) };
        let Expr::Path { path } = kind else {
            return Err(format!("`{kind}` is not a question kind"));
        };
        let [seg] = path.as_slice() else {
            return Err(format!("`{kind}` is not a question kind"));
        };
        if seg.name != ask.kind {
            return Ok(false);
        }
        for (i, arg) in seg.args.iter().flatten().enumerate() {
            let Some(actual) = ask.args.get(i) else {
                return Ok(false);
            };
            match arg {
                Expr::Path { path }
                    if path.len() == 1
                        && !b.contains_key(&path[0].name)
                        && path[0].args.is_none() =>
                {
                    // `transfer(M)` binds only a major, `transfer(m)` a minor.
                    let name = &path[0].name;
                    let suit = suit_of_strain(*actual);
                    if matches!(name.as_str(), "M" | "m")
                        && !suit.is_some_and(|s| crate::engine::var_allows(name, s))
                    {
                        return Ok(false);
                    }
                    let v = suit.map_or(Val::Strain(*actual), Val::Suit);
                    b.insert(name.clone(), v);
                }
                other => {
                    if strain_value(&self.eval(other, b)?) != Some(*actual) {
                        return Ok(false);
                    }
                }
            }
        }
        Ok(true)
    }

    /// `strength <op> <band>` as a condition on the actor's total points,
    /// given partner's range p in whole points (points when partner has
    /// shown points, else HCP): game needs 25 combined, slam 33.
    ///
    /// | band        | my points                      |
    /// |-------------|--------------------------------|
    /// | signoff     | at most 24 - p.max             |
    /// | invite      | 25 - p.max ..= 24 - p.min      |
    /// | game        | 25 - p.min ..= 32 - p.max      |
    /// | slam_invite | 33 - p.max ..= 32 - p.min      |
    /// | slam        | at least 33 - p.min            |
    ///
    /// Points compare by their whole part, so invite 8-9 means 8 to 9¾.
    /// A band can be empty (no invitation once partner's range is exact).
    fn strength_as_points(&self, cmp: CmpOp, lhs: &Expr, rhs: &Expr) -> R<Option<Expr>> {
        if let Some(e) = self.general_strength(cmp, lhs, rhs)? {
            return Ok(Some(e));
        }
        // Called for every comparison evaluated, so it borrows the names
        // (no allocation) until it knows this is a strength comparison.
        fn name(e: &Expr) -> Option<&str> {
            match e {
                Expr::Path { path } if path.len() == 1 && path[0].args.is_none() => {
                    Some(path[0].name.as_str())
                }
                _ => None,
            }
        }
        let kind = |s: &str| match s {
            "strength" => Some(0),
            "suit_strength" => Some(1),
            _ => None,
        };
        let (band, cmp, kind) = match (name(lhs), name(rhs)) {
            (Some(s), Some(band)) if kind(s).is_some() => (band, cmp, kind(s).unwrap()),
            (Some(band), Some(s)) if kind(s).is_some() => (band, flip(cmp), kind(s).unwrap()),
            _ => return Ok(None),
        };
        let i = BANDS
            .iter()
            .position(|b| *b == band)
            .ok_or_else(|| format!("`{band}` is not a strength band ({})", BANDS.join(", ")))?
            as i32;
        let (lo, hi) = self.band(i, kind);
        let measure = if kind == 0 { "points" } else { "suit_points" };
        let points = || Box::new(path_expr(measure));
        let int = |v: i32| Box::new(Expr::Int { value: v as i64 });
        let at_least = |v: i32| Expr::Cmp {
            cmp: CmpOp::Ge,
            lhs: points(),
            rhs: int(v),
        };
        let at_most = |v: i32| Expr::Cmp {
            cmp: CmpOp::Le,
            lhs: points(),
            rhs: int(v),
        };
        let within = Expr::InRange {
            expr: points(),
            lo: int(lo),
            hi: int(hi),
        };
        Ok(Some(match cmp {
            CmpOp::Eq => within,
            CmpOp::Ne => Expr::Not {
                expr: Box::new(within),
            },
            CmpOp::Ge => at_least(lo),
            CmpOp::Gt => at_least(hi + 1),
            CmpOp::Le => at_most(hi),
            CmpOp::Lt => at_most(lo - 1),
        }))
    }

    /// `power is ours | theirs | even` (`power(points) is ...`): the
    /// balance of power, our likely combined strength against theirs
    /// (Rick 2026-12-10). Ours is my measure plus partner's likely range;
    /// theirs is 40 less ours, narrowed by what they have shown (their
    /// floors added cap ours from above, their tops added from below).
    /// We own the hand when ours is at least `valuation.power_majority`
    /// (21), they do when ours is at most 40 less that, and it is even
    /// otherwise. As a condition on my own measure, so a call that shows
    /// it narrows the reader's ranges.
    fn power_cond(&self, expr: &Expr, what: &str) -> R<Expr> {
        let measure = power_measure(expr).ok_or("`power(x)`: x is hcp or points")?;
        let kind = if measure == "points" { Some(0) } else { None };
        let range_of = |d: Direction, likely: bool| -> Range {
            let k = self.pos.knowledge(d);
            match (kind, likely) {
                (Some(i), true) => k.likely_points(i),
                (Some(i), false) => k.whole_points(i),
                (None, true) => k.likely_hcp(),
                (None, false) => k.hcp,
            }
        };
        let p = range_of(self.partner(), true);
        let (l, r) = (self.actor.next(), self.actor.prev());
        let (ll, rr) = (range_of(l, true), range_of(r, true));
        let their_lo = ll.lo + rr.lo;
        let their_hi = (ll.hi + rr.hi).min(40);
        let major = self.valuation.power_majority;
        let minor = 40 - major;
        let mine = || Box::new(path_expr(measure));
        let int = |v: i32| Box::new(Expr::Int { value: v as i64 });
        // ours.lo = max(mine + p.lo, 40 - their_hi); ours.hi = min(mine + p.hi, 40 - their_lo).
        let ours = Expr::Or {
            any: vec![
                Expr::Cmp {
                    cmp: CmpOp::Ge,
                    lhs: mine(),
                    rhs: int(major - p.lo),
                },
                konst(40 - their_hi >= major),
            ],
        };
        let theirs = Expr::Or {
            any: vec![
                Expr::Cmp {
                    cmp: CmpOp::Le,
                    lhs: mine(),
                    rhs: int(minor - p.hi),
                },
                konst(40 - their_lo <= minor),
            ],
        };
        Ok(match what {
            "ours" => ours,
            "theirs" => theirs,
            "even" => Expr::And {
                all: vec![
                    Expr::Not {
                        expr: Box::new(ours),
                    },
                    Expr::Not {
                        expr: Box::new(theirs),
                    },
                ],
            },
            w => return Err(format!("`power is {w}`: ours, theirs or even")),
        })
    }

    /// `we.compete is act | stop | double | defer` (`we.compete(x) is
    /// ...`): the static answer of the trick model (`crate::compete`). As a
    /// condition on my HCP and my lengths in x and their suit, so a call
    /// that shows it narrows the reader's ranges; with the hand known,
    /// judged on the hand directly. False where the question does not
    /// arise (the contract is not theirs, or not in a suit).
    fn compete_cond(&self, expr: &Expr, what: &str, b: &mut Bindings) -> R<Expr> {
        self.compete_cond_bounded(expr, what, b, true)
    }

    /// `compete_cond`, bounded from above (`loose`) or below where the
    /// answer depends on more than one strain's lengths
    /// (`compete::Setting::condition_bounded`).
    fn compete_cond_bounded(
        &self,
        expr: &Expr,
        what: &str,
        b: &mut Bindings,
        loose: bool,
    ) -> R<Expr> {
        let answer = crate::compete::Answer::parse(what)
            .ok_or_else(|| format!("`we.compete is {what}`: act, stop, double or defer"))?;
        let x = match compete_arg(expr) {
            None => None,
            Some(a) => match self.eval(a, b)? {
                Val::Suit(s) => Some(s),
                Val::Strain(st) => match suit_of_strain(st) {
                    Some(s) => Some(s),
                    None => return Ok(konst(false)),
                },
                Val::Nothing => return Ok(konst(false)),
                v => return Err(format!("`we.compete({a})`: not a suit ({v:?})")),
            },
        };
        let Some(setting) = crate::compete::Setting::new(
            self.pos,
            self.actor,
            self.valuation.compete,
            crate::compete::pass_forcing(self.pos, self.actor, self.valuation.power_majority),
        ) else {
            return Ok(konst(false));
        };
        if let Some(f) = self.hand {
            let got = match x {
                Some(x) => setting.eval_strain(f.hcp, f.len[x], f.len[setting.their_suit], x),
                None => setting.eval_hand(crate::compete::Hand {
                    hcp: f.hcp,
                    len: f.len,
                }),
            };
            return Ok(konst(got.is_some_and(|e| e.answer == answer)));
        }
        Ok(setting.condition_bounded(self.self_knowledge(), x, answer, loose))
    }

    /// `we.game(x[, at[, at_try[, measure]]]) is bid | try | stop`: the game
    /// decision in strain x, on the `cuts` model (docs/PRIMITIVES.md 2.5;
    /// the design: bcc-worktrees/game-design-notes/we-game-design.md, Rick
    /// 2026-12-15). It reproduces the cut arithmetic of today's rules:
    /// `bid` when my count plus partner at the anchor `at` reaches
    /// `game_points`, `try` when it does not but my count plus partner at
    /// `at_try` reaches `invite_points`, `stop` otherwise. It is a condition
    /// on my own count, so a call that shows it narrows the reader exactly
    /// as the arithmetic it replaces did.
    ///
    /// - My count by role: in notrump my points; in a suit HCP plus length
    ///   when I hold more cards than partner has shown (the long hand
    ///   counts no shortness, Rick 2026-12-02), else support points
    ///   `tp(x)` (the short hand, and 4-4 either: Rick 2026-12-12). A
    ///   `measure` (`hcp + length_points`, `tp(M)`, `points`) replaces it
    ///   and fixes my role: `tp(..)` the short hand, any other the long.
    /// - Partner, in his role's measure: his HCP opposite notrump; his
    ///   support points `tp(x)` when I am the long hand; his declarer
    ///   points when he is.
    /// - The anchors are words, never numbers: `likely` his likely floor
    ///   (the default for `at`), `floor` his honest floor, `mid` the middle
    ///   of his likely range (rounded down), `top` his likely top (the
    ///   default for `at_try`), or a card parameter, a nominal floor never
    ///   below his honest one (as `strength(mine, his, min_open)`). Likely
    ///   ends exist for HCP; support and declarer points read the shown
    ///   range.
    fn game_cond(&self, expr: &Expr, what: &str, b: &mut Bindings) -> R<Expr> {
        #[derive(Clone, Copy, PartialEq)]
        enum Answer {
            Bid,
            Try,
            Stop,
        }
        let answer = match what {
            "bid" => Answer::Bid,
            "try" => Answer::Try,
            "stop" => Answer::Stop,
            w => return Err(format!("`we.game is {w}`: bid, try or stop")),
        };
        let args = game_args(expr).ok_or(
            "`we.game` takes a strain and up to three more: we.game(x[, at[, at_try[, measure]]]) is bid | try | stop",
        )?;
        let suit = match self.eval(&args[0], b)? {
            Val::Suit(s) => Some(s),
            Val::Strain(st) => suit_of_strain(st),
            Val::Nothing => return Ok(konst(false)),
            v => return Err(format!("`we.game({})`: not a strain ({v:?})", args[0])),
        };
        let k = self.pos.knowledge(self.partner());
        // An anchor in partner's range, given as (likely, honest).
        let anchor = |a: Option<&Expr>,
                      default: &str,
                      (likely, honest): (Range, Range)|
         -> R<i32> {
            let word = match a {
                None => default,
                Some(Expr::Path { path }) if path.len() == 1 && path[0].args.is_none() => {
                    path[0].name.as_str()
                }
                Some(other) => {
                    return Err(format!(
                        "`we.game`: an anchor is likely, floor, mid, top or a card parameter, not `{other}`"
                    ))
                }
            };
            Ok(match word {
                "likely" => likely.lo,
                "floor" => honest.lo,
                "mid" => (likely.lo + likely.hi).div_euclid(2),
                "top" => likely.hi,
                name => match self.params.get(name) {
                    Some(Val::Num(r)) => r.lo.max(honest.lo),
                    other => {
                        return Err(format!(
                            "`we.game`: the anchor `{name}` is not likely, floor, mid, top or a number parameter ({other:?})"
                        ))
                    }
                },
            })
        };
        let game = self
            .valuation
            .game_points(self.pos.is_imps(), self.pos.is_vulnerable(self.actor));
        let invite = self
            .valuation
            .invite_points(self.pos.is_imps(), self.pos.is_vulnerable(self.actor));
        // One branch: my count `m` against partner's range `p`.
        let branch = |m: Expr, p: (Range, Range)| -> R<Expr> {
            let g = game - anchor(args.get(1), "likely", p)?;
            let t = invite - anchor(args.get(2), "top", p)?;
            let int = |v: i32| Box::new(Expr::Int { value: v as i64 });
            let ge = |v: i32| Expr::Cmp {
                cmp: CmpOp::Ge,
                lhs: Box::new(m.clone()),
                rhs: int(v),
            };
            let le = |v: i32| Expr::Cmp {
                cmp: CmpOp::Le,
                lhs: Box::new(m.clone()),
                rhs: int(v),
            };
            Ok(match answer {
                Answer::Bid => ge(g),
                Answer::Try => Expr::And {
                    all: vec![ge(t), le(g - 1)],
                },
                Answer::Stop => le(t.min(g) - 1),
            })
        };
        let measure = args.get(3).cloned();
        let Some(s) = suit else {
            // Notrump: my points (or the measure named) against his HCP.
            return branch(
                measure.unwrap_or_else(|| path_expr("points")),
                (k.likely_hcp(), k.hcp),
            );
        };
        let name = ["C", "D", "H", "S"][s];
        let tp = Expr::Path {
            path: vec![Segment {
                name: "tp".into(),
                args: Some(vec![path_expr(name)]),
            }],
        };
        let long_count = Expr::Arith {
            arith: ArithOp::Add,
            lhs: Box::new(path_expr("hcp")),
            rhs: Box::new(path_expr("length_points")),
        };
        let his_len = k.len[s].lo;
        let len_cmp = |cmp: CmpOp| Expr::Cmp {
            cmp,
            lhs: Box::new(path_expr(name)),
            rhs: Box::new(Expr::Int {
                value: his_len as i64,
            }),
        };
        let his_tp = (k.tp[s], k.tp[s]);
        let his_dp = (k.dp, k.dp);
        // A measure the site names fixes my role: support points `tp(..)`
        // the short hand (he is the long one, in declarer points), any
        // other count the long hand (he shows support points).
        if let Some(m) = measure {
            let short =
                matches!(&m, Expr::Path { path } if path.len() == 1 && path[0].name == "tp");
            return branch(m, if short { his_dp } else { his_tp });
        }
        // By role: I am the long hand when I hold more cards than he has
        // shown, and then he is the short hand and shows support points.
        let long = branch(long_count, his_tp)?;
        let short = branch(tp, his_dp)?;
        Ok(Expr::Or {
            any: vec![
                Expr::And {
                    all: vec![len_cmp(CmpOp::Gt), long],
                },
                Expr::And {
                    all: vec![len_cmp(CmpOp::Le), short],
                },
            ],
        })
    }

    /// `maximum` / `minimum` (`maximum(points)`): my hand in the top or
    /// bottom of the range my own calls have shown in that measure (HCP
    /// unless named): the top two points; in a three-point range the top
    /// one, and the middle one by hand quality (`good_hand`; Rick 2026-12-09
    /// and 12-10, ruling d). As a comparison on my measure, `hcp >= 17`
    /// for `maximum` after a 15-18 range, `hcp >= 17 | (hcp = 16, good_hand)`
    /// after 15-17.
    fn range_position(&self, path: &[Segment]) -> R<Option<Expr>> {
        if !is_range_position(path) {
            return Ok(None);
        }
        let seg = &path[0];
        // Support points, `minimum(tp(x))` (Rick 2026-12-14, fast
        // arrival): the hand counted as the short-trump hand counts it,
        // placed in the total-points range my calls have shown, at its
        // likely ends: the bottom (top) 40% of it, rounded up, at least two
        // points. A 1S opener (likely 12-19) is a minimum at 15 support
        // points or less, a 2/1 responder (13-21) at 16 or less.
        if let Some([Expr::Path { path: m }]) = seg.args.as_deref() {
            if m.len() == 1 && m[0].name == "tp" && m[0].args.is_some() {
                let measure = Expr::Path { path: m.clone() };
                let r = self.self_knowledge().likely_points(0);
                // The bottom 40%, rounded up: 15 or less for a 1S opener's
                // likely 12-19 (the pack's measured cut); a third lost a
                // point there (-65 IMPs on 2,000 selected deals).
                let width = r.hi - r.lo + 1;
                let third = ((width * 2 + 4) / 5).max(2);
                let max = seg.name == "maximum";
                let (cmp, n) = if max {
                    (CmpOp::Ge, r.hi - third + 1)
                } else {
                    (CmpOp::Le, r.lo + third - 1)
                };
                return Ok(Some(Expr::Cmp {
                    cmp,
                    lhs: Box::new(measure),
                    rhs: Box::new(Expr::Int { value: n as i64 }),
                }));
            }
        }
        let measure = match seg.args.as_deref() {
            None => "hcp".to_string(),
            Some([Expr::Path { path: m }]) if m.len() == 1 && m[0].args.is_none() => {
                m[0].name.clone()
            }
            _ => {
                return Err(format!(
                    "`{}(x)`: x is hcp, points, suit_points or tp(x)",
                    seg.name
                ))
            }
        };
        let k = self.self_knowledge();
        let r = match measure.as_str() {
            "hcp" => k.hcp,
            "points" => k.whole_points(0),
            "suit_points" => k.whole_points(1),
            m => {
                return Err(format!(
                    "`{}({m})`: the measure is hcp, points, suit_points or tp(x)",
                    seg.name
                ))
            }
        };
        let width = r.hi - r.lo + 1;
        let max = seg.name == "maximum";
        let cmp = |cmp, n: i32| Expr::Cmp {
            cmp,
            lhs: Box::new(path_expr(&measure)),
            rhs: Box::new(Expr::Int { value: n as i64 }),
        };
        if width == 3 {
            // The middle point goes by hand quality (ruling d, Rick
            // 2026-12-10): a good 16 of 15-17 is a maximum, any other a
            // minimum. The reader, who cannot see the quality, takes
            // `maximum` as 16-17 and `minimum` as 15-16.
            let good = path_expr("good_hand");
            let (end, middle) = if max {
                (cmp(CmpOp::Ge, r.hi), good)
            } else {
                (
                    cmp(CmpOp::Le, r.lo),
                    Expr::Not {
                        expr: Box::new(good),
                    },
                )
            };
            return Ok(Some(Expr::Or {
                any: vec![
                    end,
                    Expr::And {
                        all: vec![cmp(CmpOp::Eq, r.lo + 1), middle],
                    },
                ],
            }));
        }
        Ok(Some(if max {
            cmp(CmpOp::Ge, r.hi - 1)
        } else {
            cmp(CmpOp::Le, r.lo + 1)
        }))
    }

    /// `strength(mine, his) <op> <band>`: my measure (`hcp`, `points`,
    /// `tp(x)`, `hcp + length_points`, any number term) against partner's
    /// likely floor in his measure (`hcp` or `points`), at the rules'
    /// combined values (`fixed_band`). `strength(points, hcp) >= game` is
    /// `points + partner.hcp.min >= 25` without the number.
    fn general_strength(&self, cmp: CmpOp, lhs: &Expr, rhs: &Expr) -> R<Option<Expr>> {
        let parts = |e: &Expr| match e {
            Expr::Path { path } if path.len() == 1 && path[0].name == "strength" => {
                match path[0].args.as_deref() {
                    Some([m, h]) => Some((m.clone(), h.clone(), None)),
                    Some([m, h, f]) => Some((m.clone(), h.clone(), Some(f.clone()))),
                    _ => None,
                }
            }
            _ => None,
        };
        let band_name = |e: &Expr| match e {
            Expr::Path { path } if path.len() == 1 && path[0].args.is_none() => {
                Some(path[0].name.clone())
            }
            _ => None,
        };
        let ((mine, his, at), band, cmp) = match (parts(lhs), parts(rhs)) {
            (Some(p), None) => match band_name(rhs) {
                Some(b) => (p, b, cmp),
                None => return Ok(None),
            },
            (None, Some(p)) => match band_name(lhs) {
                Some(b) => (p, b, flip(cmp)),
                None => return Ok(None),
            },
            _ => return Ok(None),
        };
        let i = BANDS
            .iter()
            .position(|b| *b == band)
            .ok_or_else(|| format!("`{band}` is not a strength band ({})", BANDS.join(", ")))?
            as i32;
        let k = self.pos.knowledge(self.partner());
        let (range, honest) = match &his {
            Expr::Path { path } if path.len() == 1 && path[0].name == "hcp" => {
                (k.likely_hcp(), k.hcp)
            }
            Expr::Path { path } if path.len() == 1 && path[0].name == "points" => {
                (k.likely_points(0), k.whole_points(0))
            }
            Expr::Path { path } if path.len() == 1 && path[0].name == "suit_points" => {
                (k.likely_points(1), k.whole_points(1))
            }
            other => {
                return Err(format!(
                    "strength(mine, his): partner's measure is hcp, points or suit_points, not `{other}`"
                ))
            }
        };
        // Where in partner's range: his likely floor; `top`, his likely
        // top (`hcp >= 25 - partner.hcp.max`: game opposite his maximum);
        // or a nominal floor the rule names, the card's own minimum for
        // his call (`strength(points, hcp, min_open)`: an opening read as
        // holding the card's opening minimum, as the rules' literals
        // assume), never below his honest floor.
        let floor = match &at {
            None => range.lo,
            Some(Expr::Path { path }) if path.len() == 1 && path[0].name == "top" => range.hi,
            Some(f) => {
                let n = match f {
                    Expr::Int { value } => *value as i32,
                    Expr::Path { path } if path.len() == 1 && path[0].args.is_none() => {
                        match self.params.get(&path[0].name) {
                            Some(Val::Num(r)) => r.lo,
                            other => {
                                return Err(format!(
                                    "strength(mine, his, floor): `{}` is not a number parameter ({other:?})",
                                    path[0].name
                                ))
                            }
                        }
                    }
                    other => {
                        return Err(format!(
                            "strength(mine, his, floor): the floor is `top`, a number or a parameter, not `{other}`"
                        ))
                    }
                };
                n.max(honest.lo)
            }
        };
        let (lo, hi) = self.fixed_band(i, floor);
        let m = || Box::new(mine.clone());
        let int = |v: i32| Box::new(Expr::Int { value: v as i64 });
        let at_least = |v: i32| Expr::Cmp {
            cmp: CmpOp::Ge,
            lhs: m(),
            rhs: int(v),
        };
        let at_most = |v: i32| Expr::Cmp {
            cmp: CmpOp::Le,
            lhs: m(),
            rhs: int(v),
        };
        let within = Expr::InRange {
            expr: m(),
            lo: int(lo),
            hi: int(hi),
        };
        Ok(Some(match cmp {
            CmpOp::Eq => within,
            CmpOp::Ne => Expr::Not {
                expr: Box::new(within),
            },
            CmpOp::Ge => at_least(lo),
            CmpOp::Gt => at_least(hi + 1),
            CmpOp::Le => at_most(hi),
            CmpOp::Lt => at_most(lo - 1),
        }))
    }

    /// Band `i` for my measure opposite partner's floor `lo`, at the rules'
    /// combined values: invite from 23, game from 25, a slam try from 31,
    /// slam from `valuation.slam_points` (33), whatever the scoring.
    fn fixed_band(&self, i: i32, lo: i32) -> (i32, i32) {
        let slam = self.valuation.slam;
        match i {
            0 => (0, 22 - lo),
            1 => (23 - lo, 24 - lo),
            2 => (25 - lo, 30 - lo),
            3 => (31 - lo, slam - 1 - lo),
            _ => (slam - lo, 40),
        }
    }

    /// The whole-point range of strength band `i` (see
    /// `strength_as_points`).
    pub fn band(&self, i: i32, kind: usize) -> (i32, i32) {
        // Partner's range at its likely ends (Rick, 2026-12-09): measured
        // against the hands his calls usually hold, not the extremes (a
        // light opening's honest HCP floor is 10).
        let p = self.pos.knowledge(self.partner()).likely_points(kind);
        let slam = self.valuation.slam;
        // Game by scoring and our vulnerability (tuning
        // `valuation.game_points.*`, 25 unless a profile moves it).
        let game = self
            .valuation
            .game_points(self.pos.is_imps(), self.pos.is_vulnerable(self.actor));
        let invite = self
            .valuation
            .invite_points(self.pos.is_imps(), self.pos.is_vulnerable(self.actor));
        match i {
            0 => (0, invite - 1 - p.hi),
            1 => (invite - p.hi, game - 1 - p.lo),
            2 => (game - p.lo, slam - 1 - p.hi),
            3 => (slam - p.hi, slam - 1 - p.lo),
            _ => (slam - p.lo, 40),
        }
    }

    /// A value as a number range. Suits count as the actor's length there.
    pub fn num(&self, v: &Val) -> R<Range> {
        match v {
            Val::Num(r) => Ok(*r),
            Val::Suit(s) => Ok(self.self_len(*s)),
            Val::Strain(st) => match suit_of_strain(*st) {
                Some(s) => Ok(self.self_len(s)),
                None => Err("notrump has no length".into()),
            },
            Val::Sym(w) => quality_level(w)
                .map(Range::point)
                .ok_or_else(|| format!("`{w}` is not a number")),
            // A condition in arithmetic counts 1 when it holds, 0 when it
            // does not (`we.fit(x).min - unfavourable`).
            Val::Bool(t) => Ok(match t {
                Tri::True => Range::point(1),
                Tri::False => Range::point(0),
                Tri::Unknown => Range::new(0, 1),
            }),
            other => Err(format!("expected a number, found {other:?}")),
        }
    }

    fn self_knowledge(&self) -> &SeatKnowledge {
        self.pos.knowledge(self.actor)
    }

    fn self_len(&self, s: usize) -> Range {
        match self.hand {
            Some(f) => Range::point(f.len[s]),
            None => self.self_knowledge().len[s],
        }
    }

    fn compare(&self, op: CmpOp, l: &Val, r: &Val) -> R<Tri> {
        // Numbers and suit lengths, by far the most common, go straight to
        // the range comparison the last arm below makes of them.
        let quick = |v: &Val| match v {
            Val::Num(r) => Some(*r),
            Val::Suit(s) => Some(self.self_len(*s)),
            _ => None,
        };
        if let (Some(a), Some(b)) = (quick(l), quick(r)) {
            return Ok(compare_ranges(op, a, b));
        }
        let eq_only = |t: bool| -> R<Tri> {
            match op {
                CmpOp::Eq => Ok(Tri::from_bool(t)),
                CmpOp::Ne => Ok(Tri::from_bool(!t)),
                _ => Err(format!("cannot order {l:?} and {r:?}")),
            }
        };
        // A card field holding a bid ("through 2♥") compares as that bid.
        let as_bid = |v: &Val, other: &Val| match (v, other) {
            (Val::Sym(s), Val::Call(_)) => bid_of_text(s).map(Val::Call),
            _ => None,
        };
        // Borrowed unless one side is a bid written as text (no clone of
        // every value compared).
        let (lb, rb) = (as_bid(l, r), as_bid(r, l));
        let (l, r) = (lb.as_ref().unwrap_or(l), rb.as_ref().unwrap_or(r));
        match (l, r) {
            (Val::Strain(a), Val::Strain(b)) => eq_only(a == b),
            // Bids are ordered by rank (`rho.last <= 2H`); other calls
            // only compare equal or not.
            (Val::Call(a), Val::Call(b)) => match (op, bid_rank(a), bid_rank(b)) {
                (CmpOp::Eq | CmpOp::Ne, _, _) => eq_only(a == b),
                (_, Some(x), Some(y)) => Ok(Tri::from_bool(match op {
                    CmpOp::Ge => x >= y,
                    CmpOp::Gt => x > y,
                    CmpOp::Le => x <= y,
                    _ => x < y,
                })),
                _ => eq_only(a == b),
            },
            // "No call yet" (`partner.last` before partner has called) is
            // equal only to itself and orders against nothing: `partner.last
            // <= 4S` is false then, not an error. `partner_bid` (`!(last =
            // P)`, ...) is true of a seat that has not called, so a rule
            // guarded by it still reaches the ordering.
            (Val::Nothing, _) | (_, Val::Nothing) => match op {
                CmpOp::Eq | CmpOp::Ne => eq_only(matches!((l, r), (Val::Nothing, Val::Nothing))),
                _ => Ok(Tri::False),
            },
            (Val::Call(_), _) | (_, Val::Call(_)) => eq_only(false),
            (Val::Sym(a), Val::Sym(b)) => eq_only(a == b),
            _ => {
                let (a, b) = (self.num(l)?, self.num(r)?);
                Ok(compare_ranges(op, a, b))
            }
        }
    }

    /// `relay.<term>`: the KK relay's own counts. `relay.controls` is my
    /// hand's controls without a king alone in its suit; for a seat whose
    /// hand I do not see, what its honours and lengths allow.
    fn relay_attr(&self, seg: &Segment, b: &mut Bindings) -> R<Val> {
        match (seg.name.as_str(), &seg.args) {
            ("room", Some(args)) if args.len() == 1 => self.relay_room(&args[0], b),
            ("room", _) => {
                Err("`relay.room(<call>)` takes one call, `relay.room(4{trump})`".into())
            }
            ("controls", None) => {
                let Some((_, sch)) = self.relay_scheme() else {
                    return Ok(Val::Nothing);
                };
                Ok(match self.hand {
                    Some(f) => {
                        let single = (0..4).fold(0u8, |m, s| m | ((f.len[s] == 1) as u8) << s);
                        Val::Num(Range::point(sch.count(holding_of(f), single)))
                    }
                    None => {
                        let k = self.self_knowledge();
                        let (sure, _) = crate::honours::singles(&k.len);
                        Val::Num(
                            k.honour_range(self.others_honours(self.actor), |h| sch.count(h, sure)),
                        )
                    }
                })
            }
            ("answer", None) => Ok(Val::Num(Range::point(
                self.relay_spec(self.actor)
                    .and_then(|sp| {
                        let f = self.hand?;
                        Some(crate::relay::answer(holding_of(f), &sp) as i32)
                    })
                    .unwrap_or(0),
            ))),
            ("ready", None) => Ok(Val::Bool(Tri::from_bool(
                exact_lengths(&self.self_knowledge().len).is_some(),
            ))),
            (n @ ("counted" | "more" | "next" | "denial"), None) => Err(format!(
                "`relay.{n}` is read of a seat: `partner.relay.{n}`"
            )),
            (n, _) => Err(format!("unknown term `relay.{n}`")),
        }
    }

    /// The relay scheme of the module whose rule is being read: its id and
    /// the scheme. `None` for a module of a convention with no scheme.
    fn relay_scheme(&self) -> Option<(u16, std::sync::Arc<crate::relay::Scheme>)> {
        let id = match self.params.get(RELAY_PARAM) {
            Some(Val::Num(r)) => r.lo as u16,
            _ => return None,
        };
        crate::relay::get(id).map(|s| (id, s))
    }

    /// The relay function's inputs for seat `d` as the next ask stands:
    /// its shown exact pattern and the pending (or, with `next`, the next)
    /// question. `None` when no relay is pending or the pattern is not exact.
    fn relay_spec(&self, d: Direction) -> Option<crate::relay::Spec> {
        let st = self.pos.side_state(d);
        let r = st.relay.as_ref().filter(|r| !r.ended)?;
        let ask = st.ask.as_ref()?;
        if ask.kind != "relay" || ask.by != d.partner() {
            return None;
        }
        let sch = crate::relay::get(r.scheme)?;
        Some(crate::relay::Spec {
            scheme: r.scheme,
            stage: r.stage,
            len: exact_lengths(&self.pos.knowledge(d).len)?,
            arg: if sch.is_count(r.stage) {
                r.floor
            } else {
                r.asks
            },
            cap: sch.cap_after(r.at.0, r.at.1),
        })
    }

    /// The question partner `d` is asked next, with `cap` steps to the
    /// scheme's last bid: the count ask while his count is not settled,
    /// else the next walk ask (`Scheme::next_ask`), from what his calls
    /// have shown.
    fn relay_next_spec(
        &self,
        id: u16,
        sch: &crate::relay::Scheme,
        d: Direction,
        len: [u8; 4],
        cap: u8,
    ) -> crate::relay::Spec {
        let k = self.pos.knowledge(d);
        let (sure, _) = crate::honours::singles(&k.len);
        let shown = untied_set(k).range_of(|h| sch.count(h, sure));
        let live = self
            .pos
            .side_state(d)
            .relay
            .as_ref()
            .filter(|r| !r.ended && r.scheme == id && sch.is_walk(r.stage))
            .map(|r| (r.stage, r.asks));
        let (stage, arg) = sch.next_ask(live, shown);
        crate::relay::Spec {
            scheme: id,
            stage,
            len,
            arg,
            cap,
        }
    }

    /// `relay.room(<call>)`: after the worst answer partner can give to the
    /// asker's next relay (the cheapest call above the last bid that is not
    /// a sign-off: 3NT, game and above in partner's 6+ suit; `step(1 skip 3N
    /// long6)`), is `call` still a call the asker can make that is not
    /// itself the relay? Every answer partner can give over the holdings he
    /// may have (my cards removed) must leave room: the answer is the call
    /// itself or a cheaper bid in its strain (the asker passes), or the call
    /// lies above the answer and is not the next relay (the Death Response,
    /// Ch. 13 p. 193, Ch. 14 pp. 226-227, Ch. 17 p. 378: the answer one step
    /// under the planned sign-off makes the sign-off a relay). Unknown when
    /// the hand is not seen (a reader never finds the rule impossible), the
    /// pattern is not exact or no call is named; false when some answer
    /// leaves no room.
    fn relay_room(&self, arg: &Expr, b: &mut Bindings) -> R<Val> {
        use crate::relay::long6_of;
        let unknown = Ok(Val::Bool(Tri::Unknown));
        if self.hand.is_none() {
            return unknown;
        }
        let Some((id, sch)) = self.relay_scheme() else {
            return unknown;
        };
        let want = match self.eval(arg, b)? {
            Val::Call(Call::Bid { level, strain }) => (level, strain_rank(strain)),
            Val::Nothing => return unknown,
            other => return Err(format!("`relay.room({arg})` needs a bid, not {other:?}")),
        };
        let d = self.partner();
        let k = self.pos.knowledge(d);
        let (Some(len), Some(last)) = (exact_lengths(&k.len), self.last_bid()) else {
            return unknown;
        };
        let long = long6_of(&k.len);
        // Bids are numbered level-major, C D H S N from 0 (1C); 7C is 30.
        let at = |(l, r): (u8, u8)| crate::place::bid_number(l, r);
        let bid = |n: i32| ((n / 5 + 1) as u8, (n % 5) as u8);
        let relay_after = |n: i32| crate::relay::next_step(&sch, n, &long);
        let Some(ask) = relay_after(at(last)) else {
            return unknown;
        };
        let cap = (sch.cap_index() - ask).clamp(0, 255) as u8;
        if cap == 0 {
            return unknown;
        }
        let sp = self.relay_next_spec(id, &sch, d, len, cap);
        let table = crate::relay::table(&sp);
        let mut seen = [false; 256];
        for h in k.honours(self.others_honours(d)).iter() {
            seen[table[h as usize] as usize] = true;
        }
        let call = at(want);
        let mut any = false;
        for n in (1..=cap as i32).filter(|&n| seen[n as usize]) {
            any = true;
            let answer = ask + n;
            let (_, ar) = bid(answer);
            // Pass: the answer is the call or a cheaper bid in its strain.
            let pass = answer <= call && ar == want.1;
            let above = call > answer && relay_after(answer) != Some(call);
            if !(pass || above) {
                return Ok(Val::Bool(Tri::False));
            }
        }
        Ok(Val::Bool(if any { Tri::True } else { Tri::Unknown }))
    }

    /// The arguments of `we.place` and `we.worth_ask(<word>)`: the positional
    /// ones, and the calls written `!<call>`, which mean something else here.
    fn split_taken<'e>(&self, args: &'e [Expr], b: &mut Bindings) -> R<(Vec<&'e Expr>, Vec<i32>)> {
        let mut plain = Vec::new();
        let mut taken = Vec::new();
        for a in args {
            match a {
                Expr::Not { expr } => taken.extend(self.bid_arg(expr, b)?),
                _ => plain.push(a),
            }
        }
        taken.sort_unstable();
        taken.dedup();
        Ok((plain, taken))
    }

    /// An argument that is a bid, numbered (`place::bid_number`); `None` when
    /// it names none here.
    fn bid_arg(&self, e: &Expr, b: &mut Bindings) -> R<Option<i32>> {
        match self.eval(e, b)? {
            Val::Call(Call::Bid { level, strain }) => {
                Ok(Some(crate::place::bid_number(level, strain_rank(strain))))
            }
            Val::Nothing => Ok(None),
            v => Err(format!("`{e}` is not a bid ({v:?})")),
        }
    }

    /// The position as `place` reads it, with the bids in `taken` (and the
    /// asker's next relay step, in a module with a relay scheme) not open as
    /// contracts. `None` without the hand or with too little known.
    fn place_turn(&self, mut taken: Vec<i32>) -> R<Option<std::rc::Rc<crate::place::Turn>>> {
        let Some(hand) = self.hand else {
            return Ok(None);
        };
        let last = self
            .pos
            .calls
            .iter()
            .enumerate()
            .rev()
            .find_map(|(i, c)| match c {
                Call::Bid { level, strain } => {
                    Some((i, crate::place::bid_number(*level, strain_rank(*strain))))
                }
                _ => None,
            });
        // The calls since the last bid tell whose it is: the actor is to call.
        let ours = last.is_some_and(|(i, _)| (self.pos.calls.len() - i) % 2 == 0);
        let last = last.map_or(-1, |(_, n)| n);
        let d = self.partner();
        if let Some((_, sch)) = self.relay_scheme() {
            let len = &self.pos.knowledge(d).len;
            if exact_lengths(len).is_some() {
                let long = crate::relay::long6_of(len);
                taken.extend(crate::relay::next_step(&sch, last, &long));
                taken.sort_unstable();
                taken.dedup();
            }
        }
        let others = self.others_honours(d);
        let known = self.with_seat(d, |k| {
            let set = k.honours(others);
            let mut h = crate::grey::HandRanges::open();
            h.hcp = (k.hcp.lo, k.hcp.hi);
            h.len = [0, 1, 2, 3].map(|s| (k.len[s].lo, k.len[s].hi));
            if k.hon.is_some() {
                h.honours.full = Some(std::sync::Arc::new(set.clone()));
            }
            h.shown = self.shown_by(d);
            Ok(crate::place::Known {
                hand: h,
                set: Rc::new(set),
            })
        })?;
        Ok(crate::place::turn(
            hand,
            known,
            crate::place::Spot {
                last,
                ours,
                taken,
                imps: self.pos.is_imps(),
                vul: self.pos.is_vulnerable(self.actor),
                def_vul: self.pos.is_vulnerable(self.actor.next()),
                tie: self.valuation.place_tie,
            },
        ))
    }

    /// `we.place(<call>[, !<taken>...])`: is the contract this call leaves us
    /// in the one with the best expected score of those still open
    /// (`place::Choice`)? Unknown when the hand is not seen (so no reader takes
    /// anything from it), partner's lengths are not exact or nothing is open.
    fn place(&self, seg: &Segment, b: &mut Bindings) -> R<Val> {
        let (plain, taken) = self.split_taken(seg.args.as_deref().unwrap_or(&[]), b)?;
        let [call] = plain[..] else {
            return Err("`we.place(<call>[, !<taken>...])` takes one call".into());
        };
        let unknown = Ok(Val::Bool(Tri::Unknown));
        let want = match self.eval(call, b)? {
            Val::Call(Call::Pass) => None,
            Val::Call(Call::Bid { level, strain }) => {
                Some(crate::place::bid_number(level, strain_rank(strain)))
            }
            Val::Nothing => return unknown,
            v => return Err(format!("`we.place({call})` needs a bid or P, not {v:?}")),
        };
        if self.hand.is_none() || exact_lengths(&self.pos.knowledge(self.partner()).len).is_none() {
            return unknown;
        }
        let Some(turn) = self.place_turn(taken)? else {
            return unknown;
        };
        crate::place::seen_note(&turn, None);
        let last = self.last_bid().map(|(l, r)| crate::place::bid_number(l, r));
        // A pass plays the last bid, which no bid can name again.
        let contract = want.or(last);
        Ok(Val::Bool(Tri::from_bool(contract == Some(turn.now.best))))
    }

    /// The word of `we.worth_ask(<word>, ...)`: a bare name, or a parameter
    /// whose value is one. `None` for the keycard form (a level first).
    fn ask_word(&self, seg: &Segment, b: &Bindings) -> Option<String> {
        let Some(Expr::Path { path }) = seg.args.as_deref().and_then(|a| a.first()) else {
            return None;
        };
        let [s] = path.as_slice() else { return None };
        if s.args.is_some() {
            return None;
        }
        match b.get(&s.name).or_else(|| self.params.get(&s.name)) {
            None => Some(s.name.clone()),
            Some(Val::Sym(w)) => Some(w.to_string()),
            Some(_) => None,
        }
    }

    /// `we.worth_ask(<word>[, <call>[, <trump>[, <stepped over>...]]][,
    /// !<taken>...])`: is the ask worth more than the best contract now
    /// (`place::Turn::gain`)? The word is the one the ask puts in `sets
    /// relay=`, answered as the module's relay scheme says, or the name of an
    /// answer list. Unknown as `we.place`, except that an answer list does not
    /// need partner's exact lengths, only seven trumps between us for certain.
    fn worth_asking(&self, word: &str, seg: &Segment, b: &mut Bindings) -> R<Tri> {
        use crate::place::{bid_number, AskKey, LAST_BID};
        let (plain, taken) = self.split_taken(seg.args.as_deref().unwrap_or(&[]), b)?;
        let Some(hand) = self.hand else {
            return Ok(Tri::Unknown);
        };
        let d = self.partner();
        let k = self.pos.knowledge(d);
        let last = self.last_bid().map_or(-1, |(l, r)| bid_number(l, r));
        let named = match plain.get(1) {
            Some(e) => match self.bid_arg(e, b)? {
                Some(n) => Some(n),
                None => return Ok(Tri::Unknown),
            },
            None => None,
        };
        let worth = |t: &Rc<crate::place::Turn>, ask: i32, g: Option<f64>| match g {
            Some(g) => {
                crate::place::seen_note(t, Some((ask, g)));
                let margin = self.valuation.place_ask_margin;
                Tri::from_bool(g > crate::place::threshold(margin, self.pos.is_imps()) + 1e-9)
            }
            None => Tri::Unknown,
        };
        if let Some((id, sch)) = self
            .relay_scheme()
            .filter(|(_, s)| s.words().contains(&word))
        {
            let Some(len) = exact_lengths(&k.len) else {
                return Ok(Tri::Unknown);
            };
            let long = crate::relay::long6_of(&k.len);
            let Some(ask) = named.or_else(|| crate::relay::next_step(&sch, last, &long)) else {
                return Ok(Tri::Unknown);
            };
            let cap = (sch.cap_index() - ask).clamp(0, 255) as u8;
            let shown =
                untied_set(k).range_of(|h| sch.count(h, crate::relay::Scheme::singles_of(&len)));
            let live = self
                .pos
                .side_state(d)
                .relay
                .as_ref()
                .filter(|r| !r.ended && r.scheme == id && sch.is_walk(r.stage))
                .map(|r| (r.stage, r.asks));
            let entered = sch.enter(word, live, shown.unwrap_or(Range::new(0, 11)));
            let (Some((stage, floor, asks)), true) = (entered, ask > last && cap > 0) else {
                return Ok(Tri::Unknown);
            };
            // One table a question, whatever is left up to the cap: the same one serves every
            // answer it may follow.
            let question = |ask: i32, stage: u8, arg: u8, cap: u8| crate::place::Question {
                ask,
                steps: crate::relay::table(&crate::relay::Spec {
                    scheme: id,
                    stage,
                    len,
                    arg,
                    cap: u8::MAX,
                }),
                cap,
                which: (stage, arg),
            };
            let arg = if sch.is_count(stage) { floor } else { asks };
            let Some(turn) = self.place_turn(taken.clone())? else {
                return Ok(Tri::Unknown);
            };
            let depth = if turn.now.best / 5 + 1 < self.valuation.place_ask_depth_level {
                1
            } else {
                self.valuation.place_ask_depth.max(1)
            };
            let key = AskKey {
                ask,
                answers: [i32::from(id), i32::from(stage), i32::from(arg), -1],
                over: Vec::new(),
                taken: taken.clone(),
                depth,
                margin: self.valuation.place_ask_margin,
            };
            let singles = crate::relay::Scheme::singles_of(&len);
            return Ok(worth(
                &turn,
                ask,
                turn.gain(key, || {
                    Some(turn.relay_groups(
                        &question(ask, stage, arg, cap),
                        &untied_set(k),
                        &|q, answer, left| {
                            let live = sch.is_walk(q.which.0).then_some(q.which);
                            let shown = left.range_of(|h| sch.count(h, singles));
                            let (stage, arg) = sch.next_ask(live, shown);
                            let ask = crate::relay::next_step(&sch, answer, &long)?;
                            let cap = sch.cap_index() - ask;
                            (sch.is_walk(stage) && cap > 0)
                                .then(|| question(ask, stage, arg, cap.min(255) as u8))
                        },
                        &|answer| {
                            let mut t = taken.clone();
                            t.extend(crate::relay::next_step(&sch, answer, &long));
                            t
                        },
                        depth,
                    ))
                }),
            ));
        }
        let list = match self.params.get(&format!("{LIST_PARAM}{word}")) {
            Some(Val::Num(r)) => crate::relay::list::get(r.lo as u16).map(|l| (r.lo, l)),
            _ => None,
        };
        let (Some((id, list)), Some(ask)) = (list, named) else {
            return Ok(Tri::Unknown);
        };
        let trump = match plain.get(2) {
            None => None,
            Some(Expr::Path { path }) if path.len() == 1 && path[0].name == "N" => None,
            Some(e) => match self.eval(e, b)? {
                Val::Suit(s) => Some(s),
                Val::Strain(s) => suit_of_strain(s),
                Val::Nothing => return Ok(Tri::Unknown),
                v => return Err(format!("`{e}` is not a strain ({v:?})")),
            },
        };
        if trump.is_some_and(|t| hand.len[t] + k.len[t].lo < 7) || !(last < ask && ask <= LAST_BID)
        {
            return Ok(Tri::Unknown);
        }
        let mut over = Vec::new();
        for e in plain.iter().skip(3) {
            over.extend(self.bid_arg(e, b)?);
        }
        let Some(turn) = self.place_turn(taken.clone())? else {
            return Ok(Tri::Unknown);
        };
        let key = AskKey {
            ask,
            answers: [-1, id, trump.map_or(4, |t| t as i32), 0],
            over: over.clone(),
            taken: taken.clone(),
            depth: 1,
            margin: self.valuation.place_ask_margin,
        };
        Ok(worth(
            &turn,
            ask,
            turn.gain(key, || {
                turn.groups(
                    &|h, len| {
                        let trumps = trump.map_or(0, |t| hand.len[t] as u8 + len[t]);
                        crate::relay::list::call_of_step(ask, list.step(h, trump, trumps), &over)
                    },
                    &|_| taken.clone(),
                )
            }),
        ))
    }

    /// `partner.relay.<x>`: the relay terms of another seat, read from its
    /// public knowledge.
    fn relay_seat_attr(&self, d: Direction, seg: &Segment) -> R<Val> {
        let k = self.pos.knowledge(d);
        let lens = exact_lengths(&k.len);
        // The seat's scheme: its live relay's, else the reading module's.
        let live_state = self.pos.side_state(d).relay.as_ref().filter(|r| !r.ended);
        let scheme = live_state
            .and_then(|r| crate::relay::get(r.scheme).map(|s| (r.scheme, s)))
            .or_else(|| self.relay_scheme());
        match seg.name.as_str() {
            "ready" => Ok(Val::Bool(Tri::from_bool(lens.is_some()))),
            "controls" | "counted" | "more" | "next" | "denial" => {
                let Some((id, sch)) = scheme else {
                    return Ok(if seg.name == "denial" {
                        Val::Bool(Tri::False)
                    } else {
                        Val::Nothing
                    });
                };
                self.relay_seat_scheme_attr(d, seg, id, &sch, lens)
            }
            n => Err(format!("unknown term `relay.{n}`")),
        }
    }

    fn relay_seat_scheme_attr(
        &self,
        d: Direction,
        seg: &Segment,
        id: u16,
        sch: &crate::relay::Scheme,
        lens: Option<[u8; 4]>,
    ) -> R<Val> {
        use crate::relay::Spec;
        let k = self.pos.knowledge(d);
        match seg.name.as_str() {
            "controls" => {
                let (sure, _) = crate::honours::singles(&k.len);
                Ok(Val::Num(k.honour_range(self.others_honours(d), |h| {
                    sch.count(h, sure)
                })))
            }
            "denial" => Ok(Val::Bool(Tri::from_bool(
                self.pos
                    .side_state(d)
                    .relay
                    .as_ref()
                    .is_some_and(|r| !r.ended && sch.is_walk(r.stage)),
            ))),
            "counted" => {
                let (sure, _) = crate::honours::singles(&k.len);
                let r = untied_set(k).range_of(|h| sch.count(h, sure));
                Ok(Val::Bool(match r {
                    Some(r) => Tri::from_bool(r.lo == r.hi || r.hi <= sch.lump()),
                    None => Tri::Unknown,
                }))
            }
            "more" | "next" => {
                let Some(len) = lens else {
                    return Ok(if seg.name == "more" {
                        Val::Bool(Tri::Unknown)
                    } else {
                        Val::Num(Range::new(1, 40))
                    });
                };
                let set = k.honours(self.others_honours(d));
                let st = self.pos.side_state(d);
                let live = st
                    .relay
                    .as_ref()
                    .filter(|r| !r.ended && r.scheme == id && sch.is_walk(r.stage));
                let asked = live.map_or(0, |r| r.asks);
                let cap = self
                    .last_bid()
                    .map_or(sch.cap_index().clamp(1, 255) as u8, |(l, s)| {
                        sch.cap_after(l, s).saturating_sub(1).max(1)
                    });
                if seg.name == "more" {
                    if asked == 0 {
                        return Ok(Val::Bool(Tri::True));
                    }
                    let Some(stage) = live.map(|r| r.stage) else {
                        return Ok(Val::Bool(Tri::Unknown));
                    };
                    let sp = Spec {
                        scheme: id,
                        stage,
                        len,
                        arg: asked,
                        cap,
                    };
                    return Ok(Val::Bool(crate::relay::more_range(&set, &sp)));
                }
                let sp = self.relay_next_spec(id, sch, d, len, cap);
                let t = crate::relay::table(&sp);
                Ok(Val::Num(
                    set.range_of(|h| t[h as usize] as i32)
                        .unwrap_or(Range::new(1, cap as i32)),
                ))
            }
            n => Err(format!("unknown term `relay.{n}`")),
        }
    }

    /// The last bid of the auction as (level, strain rank C D H S N).
    fn last_bid(&self) -> Option<(u8, u8)> {
        self.pos.calls.iter().rev().find_map(|c| match c {
            Call::Bid { level, strain } => Some((*level, strain_rank(*strain))),
            _ => None,
        })
    }

    /// `relay.answer` of the actor frozen for the honour set: the term
    /// `relay_walk(...)` with every public input a literal, or `None` when
    /// no relay ask is pending or the pattern is not exact.
    fn relay_frozen(&self) -> Option<Expr> {
        self.relay_spec(self.actor)
            .map(|sp| crate::relay::frozen_term(&sp))
    }

    fn path(&self, path: &[Segment], b: &mut Bindings) -> R<Val> {
        // The partnership sums, for a caller that did not expand them
        // (rules are expanded when they are flattened: `macros`).
        // `sugar` answers only `safe_level(x)` and `we.` paths; the test
        // spares every other path the call (this runs for every name).
        let first = &path[0];
        if first.name == "we" || (path.len() == 1 && first.name == "safe_level") {
            if let Some(e) = crate::macros::sugar(path) {
                return self.eval(&e?, b);
            }
        }
        let (val, rest) = match first.name.as_str() {
            "partner" | "lho" | "rho" | "shown" | "me" | "we" | "they" if path.len() > 1 => {
                let seat = match first.name.as_str() {
                    "partner" => Some(self.partner()),
                    "lho" => Some(self.actor.next()),
                    "rho" => Some(self.actor.prev()),
                    _ => None,
                };
                let seg = &path[1];
                if seg.name == "relay" && path.len() > 2 {
                    if let Some(d) = seat {
                        let v = self.relay_seat_attr(d, &path[2])?;
                        return self.apply_rest(v, &path[3..]);
                    }
                }
                let v = match (first.name.as_str(), seat) {
                    (_, Some(d)) => self.seat_attr(d, seg, b)?,
                    ("shown", _) => {
                        self.knowledge_attr(self.self_knowledge(), self.actor, seg, b)?
                    }
                    // `me.opened`, `me.named(x)`: the seat attributes, of my seat.
                    ("me", _) if matches!(seg.name.as_str(), "opened" | "named") => {
                        self.seat_attr(self.actor, seg, b)?
                    }
                    ("me", _) => self.name(seg, b)?,
                    ("we", _) => self.we_attr(seg, b)?,
                    _ => self.they_attr(seg, b)?,
                };
                (v, &path[2..])
            }
            "relay" if path.len() > 1 => (self.relay_attr(&path[1], b)?, &path[2..]),
            _ => (self.name(first, b)?, &path[1..]),
        };
        self.apply_rest(val, rest)
    }

    /// `.min` and `.max` after a range.
    fn apply_rest(&self, mut val: Val, rest: &[Segment]) -> R<Val> {
        for seg in rest {
            val = match (seg.name.as_str(), &val) {
                ("min", Val::Num(r)) => Val::Num(Range::point(r.lo)),
                ("max", Val::Num(r)) => Val::Num(Range::point(r.hi)),
                (n, v) => return Err(format!("`.{n}` does not apply to {v:?}")),
            };
        }
        Ok(val)
    }

    fn suit_arg(&self, args: &[Expr], i: usize, b: &mut Bindings) -> R<Option<usize>> {
        let e = args.get(i).ok_or("missing argument")?;
        match self.eval(e, b)? {
            Val::Suit(s) => Ok(Some(s)),
            Val::Strain(s) => Ok(suit_of_strain(s)),
            Val::Nothing => Ok(None),
            v => Err(format!("`{e}` is not a suit ({v:?})")),
        }
    }

    /// A bare name: bindings, parameters, suits, the actor's hand, state.
    fn name(&self, seg: &Segment, b: &mut Bindings) -> R<Val> {
        let n = seg.name.as_str();
        if let Some(args) = &seg.args {
            return self.self_func(n, args, b);
        }
        if let Some(v) = b.get(n) {
            return Ok(v.clone());
        }
        if let Some(v) = self.params.get(n) {
            return Ok(v.clone());
        }
        if let Some(s) = suit_index(n) {
            return Ok(Val::Suit(s));
        }
        if n == "N" || n == "NT" {
            return Ok(Val::Strain(Strain::NoTrump));
        }
        if n == "power" {
            return Err("`power` is compared with `is`: power is ours | theirs | even".into());
        }
        if n == "strength" || n == "suit_strength" {
            return Err(format!(
                "`strength` is compared with a band: strength=invite, strength>=game ({})",
                BANDS.join(", ")
            ));
        }
        if n == "bare_suits" {
            let trump = self
                .pos
                .side_state(self.actor)
                .trump
                .and_then(suit_of_strain);
            return Ok(Val::Num(match self.hand {
                Some(f) => {
                    Range::point((0..4).filter(|&s| Some(s) != trump && f.bare(s)).count() as i32)
                }
                None => Range::new(0, 4),
            }));
        }
        if let ("hand_quality" | "good_hand", Some(f)) = (n, self.hand) {
            let w = &self.valuation.quality;
            let q = f.hand_quality(w);
            return Ok(if n == "good_hand" {
                let cut = w.cut_for(self.pos.is_imps(), self.pos.is_vulnerable(self.actor));
                Val::Bool(Tri::from_bool(q >= cut))
            } else {
                Val::Num(Range::point(q))
            });
        }
        if let ("wasted_hcp" | "working_hcp", Some(f)) = (n, self.hand) {
            let w = self.wasted_hcp(f);
            return Ok(Val::Num(Range::point(if n == "wasted_hcp" {
                w
            } else {
                f.hcp - w
            })));
        }
        if named(SELF_ATTRS, n) {
            return Ok(match self.hand {
                Some(f) => exact_attr(f, n, self.valuation),
                None => self.knowledge_attr(self.self_knowledge(), self.actor, seg, b)?,
            });
        }
        Ok(match n {
            "opening" => Val::Bool(Tri::from_bool(self.pos.is_opening())),
            // `me.last`: my own last call, as `partner.last` is theirs.
            "last" => self
                .pos
                .last_call_of(self.actor)
                .cloned()
                .map_or(Val::Nothing, Val::Call),
            "passed_hand" => Val::Bool(Tri::from_bool(self.pos.passed_hand(self.actor))),
            "bids" => Val::Num(Range::point(self.pos.bids_of(self.actor))),
            // `me.has_bid`: I have made a bid, not only passes or doubles.
            "has_bid" => Val::Bool(Tri::from_bool(self.pos.has_bid(self.actor))),
            "seat" => Val::Num(Range::point(self.seat())),
            // The combined total points of game at this scoring and my
            // vulnerability (tuning `valuation.game_points.*`; 25).
            "game_points" => Val::Num(Range::point(
                self.valuation
                    .game_points(self.pos.is_imps(), self.pos.is_vulnerable(self.actor)),
            )),
            // Where invitations start (tuning `valuation.invite_points.*`; 25).
            "invite_points" => Val::Num(Range::point(
                self.valuation
                    .invite_points(self.pos.is_imps(), self.pos.is_vulnerable(self.actor)),
            )),
            "vul" => Val::Bool(Tri::from_bool(self.pos.is_vulnerable(self.actor))),
            // Our side's last bid is game or higher (and it is our contract).
            "game_reached" => Val::Bool(Tri::from_bool(
                self.pos.side_acted(self.actor) && !self.pos.below_game(self.actor),
            )),
            // My pass is forcing here (docs/phase-b/we-compete.md §5.1).
            "pass_forcing" => Val::Bool(Tri::from_bool(crate::compete::pass_forcing(
                self.pos,
                self.actor,
                self.valuation.power_majority,
            ))),
            // Our side's last bid is the contract so far and a rule marked
            // it artificial: passing it out plays a contract nobody chose.
            "artificial_contract" => {
                Val::Bool(Tri::from_bool(self.pos.artificial_contract(self.actor)))
            }
            "imps" => Val::Bool(Tri::from_bool(self.pos.is_imps())),
            "matchpoints" => Val::Bool(Tri::from_bool(!self.pos.is_imps())),
            "favourable" | "unfavourable" => {
                let (us, them) = (
                    self.pos.is_vulnerable(self.actor),
                    self.pos.is_vulnerable(self.actor.next()),
                );
                Val::Bool(Tri::from_bool(if n == "favourable" {
                    !us && them
                } else {
                    us && !them
                }))
            }
            // I place the contract: partner has put his hand in a range of
            // four points or less and mine is wider, or partner has
            // answered my question (Rick, 2026-09-30).
            "captain" => {
                let side = self.pos.side_state(self.actor);
                let width = |d: Direction| {
                    let r = self.pos.knowledge(d).whole_points(0);
                    r.hi - r.lo
                };
                let (p, me) = (width(self.partner()), width(self.actor));
                Val::Bool(Tri::from_bool(
                    side.answered.as_ref().is_some_and(|a| a.by == self.actor)
                        || (p <= CAPTAIN_WIDTH && p < me),
                ))
            }
            "trump" => self.we_attr(seg, b)?,
            // Judgment hooks. Placeholders until real evaluators are written.
            "slam_try" => {
                let we = self.num(&self.we_attr(&plain("hcp"), b)?)?;
                Val::Bool(cmp3(we.lo >= 31, we.hi < 31))
            }
            "grand_try" => {
                let we = self.num(&self.we_attr(&plain("hcp"), b)?)?;
                Val::Bool(cmp3(we.lo >= 35, we.hi < 35))
            }
            w if named(SYMBOLS, w) => Val::Sym(w.into()),
            _ => return Err(format!("unknown term `{n}`")),
        })
    }

    /// My seat from the dealer, 1 to 4.
    fn seat(&self) -> i32 {
        let mut d = self.pos.dealer;
        let mut seat = 1;
        while d != self.actor {
            d = d.next();
            seat += 1;
        }
        seat
    }

    fn self_func(&self, n: &str, args: &[Expr], b: &mut Bindings) -> R<Val> {
        match n {
            // A card's seat / vulnerability text (`notrump.one_nt_alt.seat_vul`
            // read as a text param) covers my seat and vulnerability.
            "seat_vul" => {
                let what = "seat_vul(p): p is a card text param (\"NV\", \"Vul 1st/2nd\")";
                let v = match args.first() {
                    Some(e) => self.eval(e, b)?,
                    None => return Err(what.into()),
                };
                let covers = match &v {
                    Val::Sym(t) => {
                        seat_vul_covers(t, self.seat(), self.pos.is_vulnerable(self.actor))
                    }
                    // An unset text field covers nothing.
                    Val::Nothing => false,
                    _ => return Err(what.into()),
                };
                return Ok(Val::Bool(Tri::from_bool(covers)));
            }
            // My own side of the control-bid dialogue (`me.denied(x)`).
            "denied" | "cued" => {
                return self.knowledge_attr(
                    self.self_knowledge(),
                    self.actor,
                    &Segment {
                        name: n.to_string(),
                        args: Some(args.to_vec()),
                    },
                    b,
                );
            }
            // Is the cheapest bid in x still below game in our agreed suit?
            "under_game" => {
                let s = self
                    .suit_arg(args, 0, b)?
                    .ok_or("under_game(x): x is a suit")?;
                // Game in the agreed suit: 4H 22, 4S 23, 5C 25, 5D 26; else 3NT.
                let game = match self.pos.side_state(self.actor).trump {
                    Some(Strain::Hearts) => 22,
                    Some(Strain::Spades) => 23,
                    Some(Strain::Clubs) => 25,
                    Some(Strain::Diamonds) => 26,
                    _ => 19,
                };
                return Ok(Val::Bool(Tri::from_bool(
                    self.pos.cheapest_rank(s).is_some_and(|r| r < game),
                )));
            }
            // The cheapest bid in x, as level * 5 + strain (C0 .. S3): for
            // `prefer 0 - cheapest_rank(x)`, the cheapest of several calls.
            "cheapest_rank" => {
                let s = self
                    .suit_arg(args, 0, b)?
                    .ok_or("cheapest_rank(x): x is a suit")?;
                return Ok(Val::Num(Range::point(
                    self.pos.cheapest_rank(s).unwrap_or(99),
                )));
            }
            _ => {}
        }
        if n == "power" {
            return Err("`power(x)` is compared with `is`: power(points) is ours".into());
        }
        if n == "strength" {
            return Err(
                "`strength(mine, his)` is compared with a band: strength(points, hcp) >= game"
                    .into(),
            );
        }
        if !named(SELF_FUNCS, n) {
            return Err(format!("unknown function `{n}`"));
        }
        if n == "hand_quality" {
            let name = fitted_arg(args)?;
            let Some(f) = self.hand else {
                // Nobody can read a fitted count from the calls alone.
                return Ok(Val::Num(Range::new(-FITTED_SPAN, FITTED_SPAN)));
            };
            let t = self
                .valuation
                .fitted
                .and_then(|t| t.get(name))
                .ok_or_else(|| {
                    format!(
                        "hand_quality({name}): no fitted table tuning.{}{name}",
                        crate::tuning::FITTED_PREFIX
                    )
                })?;
            let m = f.fitted_margin(t).ok_or_else(|| {
                format!("hand_quality({name}): no row for this shape and no `any` row")
            })?;
            return Ok(Val::Num(Range::point(m)));
        }
        if n == "safe_level" {
            let e = crate::macros::sugar(&[Segment {
                name: n.into(),
                args: Some(args.to_vec()),
            }])
            .expect("safe_level is sugar")?;
            return self.eval(&e, b);
        }
        let Some(f) = self.hand else {
            // Not tracked in knowledge yet.
            return Ok(match n {
                "has" | "stop" | "bare" => Val::Bool(Tri::Unknown),
                _ => Val::Num(Range::new(0, 40)),
            });
        };
        Ok(match n {
            "tp" => Val::Num(Range::point(f.total_points(self.suit_arg(args, 0, b)?))),
            "keycards" => Val::Num(Range::point(f.keycards(self.suit_arg(args, 0, b)?))),
            "quality" => Val::Num(Range::point(
                self.suit_arg(args, 0, b)?.map_or(0, |s| f.quality(s)),
            )),
            "top5" => Val::Num(Range::point(
                self.suit_arg(args, 0, b)?.map_or(0, |s| f.top5(s)),
            )),
            "hcp_in" => Val::Num(Range::point(
                self.suit_arg(args, 0, b)?.map_or(0, |s| f.hcp_in(s)),
            )),
            "stop" => Val::Bool(Tri::from_bool(
                self.suit_arg(args, 0, b)?.is_some_and(|s| f.stop(s)),
            )),
            "bare" => {
                let trump = self
                    .pos
                    .side_state(self.actor)
                    .trump
                    .and_then(suit_of_strain);
                Val::Bool(Tri::from_bool(
                    self.suit_arg(args, 0, b)?
                        .is_some_and(|s| Some(s) != trump && f.bare(s)),
                ))
            }
            "has" => {
                let rank = match args.first() {
                    Some(Expr::Path { path }) => rank_value(&path[0].name),
                    _ => None,
                }
                .ok_or("has(rank, suit): rank is A K Q J or T")?;
                Val::Bool(Tri::from_bool(
                    self.suit_arg(args, 1, b)?.is_some_and(|s| f.has(s, rank)),
                ))
            }
            _ => unreachable!(),
        })
    }

    /// `wasted_hcp`: my honours opposite partner's shown shortness. K 3, Q 2,
    /// J 1 in a suit he has shown at most one card in (`partner.x.max <=
    /// 1`); opposite a void (`partner.x.max = 0`) the ace too, which
    /// opposite a singleton still takes its trick.
    fn wasted_hcp(&self, f: &Facts) -> i32 {
        let short = &self.pos.knowledge(self.partner()).len;
        (0..4)
            .map(|s| {
                if short[s].hi > 1 {
                    return 0;
                }
                let mut w =
                    3 * f.has(s, KING) as i32 + 2 * f.has(s, QUEEN) as i32 + f.has(s, JACK) as i32;
                if short[s].hi == 0 {
                    w += 4 * f.has(s, ACE) as i32;
                }
                w
            })
            .sum()
    }

    fn knowledge_attr(
        &self,
        k: &SeatKnowledge,
        seat: Direction,
        seg: &Segment,
        b: &mut Bindings,
    ) -> R<Val> {
        let n = seg.name.as_str();
        if let Some(s) = suit_index(n) {
            return Ok(Val::Num(k.len[s]));
        }
        if let Some(Val::Suit(s)) = b.get(n) {
            return Ok(Val::Num(k.len[*s]));
        }
        // `partner.trump`: the length in our agreed suit.
        if n == "trump" {
            return match self
                .pos
                .side_state(self.actor)
                .trump
                .and_then(suit_of_strain)
            {
                Some(s) => Ok(Val::Num(k.len[s])),
                None => Err("no trump suit agreed".into()),
            };
        }
        Ok(match n {
            "hcp" => Val::Num(k.hcp),
            "likely_hcp" => Val::Num(k.likely_hcp()),
            // What this seat may waste opposite its partner's shown
            // shortness: K, Q, J there (6), and the ace too opposite a
            // void (10), as far as its HCP allow.
            "wasted_hcp" | "working_hcp" => {
                let short = &self.pos.knowledge(seat.partner()).len;
                let cap: i32 = short
                    .iter()
                    .map(|r| match r.hi {
                        0 => 10,
                        1 => 6,
                        _ => 0,
                    })
                    .sum();
                if n == "wasted_hcp" {
                    Val::Num(Range::new(0, cap.min(k.hcp.hi)))
                } else {
                    Val::Num(Range::new((k.hcp.lo - cap).max(0), k.hcp.hi))
                }
            }
            // Nobody tracks another hand's tens.
            "tens" => Val::Num(Range::new(0, 4)),
            // Nor its quality beyond the HCP.
            "hand_quality" => Val::Num(Range::new(-1000, 1000)),
            "good_hand" => Val::Bool(Tri::Unknown),
            "points" => Val::Num(k.whole_points(0)),
            "suit_points" => Val::Num(k.whole_points(1)),
            "balanced" => Val::Bool(k.balanced),
            "shortest" => Val::Num(Range::new(
                k.len.iter().map(|r| r.lo).min().unwrap_or(0),
                k.len.iter().map(|r| r.hi).min().unwrap_or(13),
            )),
            "longest" => Val::Num(Range::new(
                k.len.iter().map(|r| r.lo).max().unwrap_or(0),
                k.len.iter().map(|r| r.hi).max().unwrap_or(13),
            )),
            "second_longest" => {
                let mut los: Vec<i32> = k.len.iter().map(|r| r.lo).collect();
                let mut his: Vec<i32> = k.len.iter().map(|r| r.hi).collect();
                los.sort_unstable_by(|a, b| b.cmp(a));
                his.sort_unstable_by(|a, b| b.cmp(a));
                Val::Num(Range::new(los[1], his[1]))
            }
            "length_points" => Val::Num(k.length_points()),
            "last" => self
                .pos
                .last_call_of(seat)
                .cloned()
                .map_or(Val::Nothing, Val::Call),
            "opened" => Val::Bool(Tri::from_bool(self.pos.opener() == Some(seat))),
            "bids" => Val::Num(Range::point(self.pos.bids_of(seat))),
            "has_bid" => Val::Bool(Tri::from_bool(self.pos.has_bid(seat))),
            // `partner.jumped`: their last bid skipped a level in its strain.
            "jumped" => Val::Bool(Tri::from_bool(self.pos.jumped(seat))),
            // `partner.unread`: no rule read their last call.
            "unread" => Val::Bool(Tri::from_bool(self.pos.unread(seat))),
            // `rho.last_artificial`: their last call is a bid that is not
            // natural: marked artificial or alerted by the rule that read
            // it, a side suit under their trump game, or announced
            // artificial (Position::last_artificial).
            "last_artificial" => Val::Bool(Tri::from_bool(self.pos.last_artificial(seat))),
            // `partner.bypassed(x)`: their last bid skipped a bid in x that
            // was available (Position::bypassed). Public, like `last`.
            // The control-bid dialogue: `denied(x)`, a suit this seat skipped;
            // `cued(x)`, a suit it has shown a control in.
            "denied" | "cued" => {
                let st = &self.pos.sides[crate::position::side(seat)];
                let mask = if n == "denied" { st.denied } else { st.cued }[seat.to_index()];
                match self.suit_arg(seg.args.as_deref().unwrap_or(&[]), 0, b)? {
                    Some(s) => Val::Bool(Tri::from_bool(mask & (1 << s) != 0)),
                    None => Val::Bool(Tri::False),
                }
            }
            // An optional second argument, a call, is where the ladder
            // starts: `partner.bypassed(C, 3{trump})`.
            "bypassed" => {
                let args = seg.args.as_deref().unwrap_or(&[]);
                let floor = match args.get(1) {
                    Some(e) => match self.eval(e, b)? {
                        Val::Call(c) => Some(c),
                        v => return Err(format!("bypassed: `{e}` is not a call ({v:?})")),
                    },
                    None => None,
                };
                match self.suit_arg(args, 0, b)? {
                    Some(s) => Val::Bool(Tri::from_bool(self.pos.bypassed_above(
                        seat,
                        s,
                        floor.as_ref(),
                    ))),
                    None => Val::Bool(Tri::False),
                }
            }
            // Public history: a natural bid in the strain, ever.
            "named" => Val::Bool(Tri::from_bool(
                self.pos.named(seat, self.strain_arg(seg, b)?),
            )),
            // Honours: the holdings the calls allow (`honours`), less the
            // cards my own hand holds when I am choosing.
            "has" => {
                let args = seg.args.as_deref().unwrap_or(&[]);
                let rank = match args.first() {
                    Some(Expr::Path { path }) if path.len() == 1 => match path[0].name.as_str() {
                        "A" => Some(0),
                        "K" => Some(1),
                        "Q" => Some(2),
                        "J" => Some(3),
                        "T" => None,
                        r => return Err(format!("has(rank, suit): `{r}` is not A K Q J or T")),
                    },
                    _ => return Err("has(rank, suit): rank is A K Q J or T".into()),
                };
                match (rank, self.suit_arg(args, 1, b)?) {
                    (_, None) => Val::Bool(Tri::False),
                    (_, Some(s)) if k.len[s].hi <= 0 => Val::Bool(Tri::False),
                    (None, Some(_)) => Val::Bool(Tri::Unknown),
                    (Some(r), Some(s)) => Val::Bool(
                        k.honours(self.others_honours(seat))
                            .card(crate::honours::card_bit(s, r)),
                    ),
                }
            }
            "keycards" => {
                let trump = self.suit_arg(seg.args.as_deref().unwrap_or(&[]), 0, b)?;
                Val::Num(k.honour_range(self.others_honours(seat), |h| {
                    crate::honours::keycards(h, trump)
                }))
            }
            "controls" => {
                Val::Num(k.honour_range(self.others_honours(seat), crate::honours::controls))
            }
            "quality" => match self.suit_arg(seg.args.as_deref().unwrap_or(&[]), 0, b)? {
                Some(s) => Val::Num(
                    k.honour_range(self.others_honours(seat), |h| crate::honours::quality(h, s))
                        .intersect(Range::new(0, k.len[s].hi.max(0))),
                ),
                None => Val::Num(Range::point(0)),
            },
            "stop" | "semibalanced" | "bare" => Val::Bool(Tri::Unknown),
            // Support points are known when a raise showed them.
            "tp" => match self.suit_arg(seg.args.as_deref().unwrap_or(&[]), 0, b)? {
                Some(t) => Val::Num(k.tp[t]),
                None => Val::Num(k.hcp),
            },
            // Another seat's losing-trick count: what its honours and
            // lengths allow, at its likely ends. My own, while my call is
            // being read, stays open: a rule's `losers` gate tells partner
            // nothing he can count on.
            "losers" if seat != self.actor => Val::Num(k.losers(self.others_honours(seat))),
            // A control in x (P6, Rick 2026-11-24 and 12-10): second round or
            // better (A, K, a singleton or void; a control bid in x shows at
            // least that in every style), or first round (A or void; a
            // control bid that skipped x denies it in every style).
            "control" | "first_control" => {
                match self.suit_arg(seg.args.as_deref().unwrap_or(&[]), 0, b)? {
                    Some(s) => Val::Bool(self.seat_control(k, seat, s, n == "first_control")),
                    None => Val::Bool(Tri::False),
                }
            }
            // The round of x's best control: 1 ace or void, 2 king or
            // singleton, 3 queen or doubleton, 4 none (a range while open).
            "control_round" => match self.suit_arg(seg.args.as_deref().unwrap_or(&[]), 0, b)? {
                Some(s) => Val::Num(self.seat_round(k, seat, s)),
                None => Val::Num(Range::new(1, 4)),
            },
            "losers" | "top5" | "hcp_in" | "quick_tricks" => Val::Num(Range::new(0, 40)),
            "bare_suits" => Val::Num(Range::new(0, 4)),
            _ => return Err(format!("unknown attribute `{n}`")),
        })
    }

    /// The cards of the top honours (A, K, Q) another seat cannot hold
    /// because my own hand holds them, when I am choosing and `seat` is
    /// not me (bits as in `honours`).
    /// Does `seat` control suit `s`, as its calls show it: second round
    /// or better (`first` false) or first round. From the control-bid
    /// dialogue (a cue shows a control, a skip denies a first-round one)
    /// and from its honours and lengths (an ace or a void; a king or a
    /// singleton for the second round).
    fn seat_control(&self, k: &SeatKnowledge, seat: Direction, s: usize, first: bool) -> Tri {
        self.seat_round_le(k, seat, s, if first { 1 } else { 2 })
    }

    /// Does `seat` hold a control of round `round` or better in suit `s`
    /// (1: ace or void; 2: king or singleton too; 3: queen or doubleton
    /// too)? As `seat_control`, and when the honours and lengths each leave
    /// it open, from the two together (an answer of "ace or void",
    /// `SeatKnowledge::control_round_settled`).
    fn seat_round_le(&self, k: &SeatKnowledge, seat: Direction, s: usize, round: usize) -> Tri {
        let st = &self.pos.sides[crate::position::side(seat)];
        let bit = 1 << s;
        let others = self.others_honours(seat);
        let h = k.honours(others);
        let card = |r: usize| h.card(crate::honours::card_bit(s, r));
        let len = k.len[s];
        let short = round as i32 - 1;
        let top = &[0usize, 1, 2][..round];
        if top.iter().any(|&r| card(r) == Tri::True)
            || len.hi <= short
            || (round >= 2 && st.cued[seat.to_index()] & bit != 0)
        {
            return Tri::True;
        }
        let no_short = len.lo > short;
        let none = if round == 1 {
            st.denied[seat.to_index()] & bit != 0 || (card(0) == Tri::False && no_short)
        } else {
            top.iter().all(|&r| card(r) == Tri::False) && no_short
        };
        if none {
            Tri::False
        } else {
            // The joined fact, from the seat's own answers: the view `k` may be
            // a narrowed copy (my own honours taken out) that kept no answers.
            let own = if seat == self.actor {
                k
            } else {
                self.pos.knowledge(seat)
            };
            own.control_round_settled(s, round, others)
        }
    }

    /// The round of `seat`'s best control in suit `s`, as a range in 1..=4
    /// (1 ace or void, 2 king or singleton, 3 queen or doubleton, 4 none).
    fn seat_round(&self, k: &SeatKnowledge, seat: Direction, s: usize) -> Range {
        let (mut lo, mut hi, mut lo_open) = (1, 4, false);
        for r in 1..=3 {
            match self.seat_round_le(k, seat, s, r) {
                Tri::True => {
                    hi = r as i32;
                    break;
                }
                Tri::False if !lo_open => lo = r as i32 + 1,
                _ => lo_open = true,
            }
        }
        Range::new(lo, hi.max(lo))
    }

    /// What `we.keycards_high` and `we.grand` read: the keycards the deck
    /// leaves partner (`n`), the counts his answer and the deck allow
    /// (`fits`, as `we.keycards`), his HCP range (narrowed by my own HCP and
    /// the opponents' shown minimums, as `with_seat` does). `None` without
    /// the hand, a trump suit, or a count that fits.
    fn keycard_odds_inputs(&self, seg: &Segment, b: &mut Bindings) -> R<Option<KcInputs>> {
        let args = seg.args.as_deref().unwrap_or(&[]);
        let (Some(t), Some(hand)) = (self.suit_arg(args, 0, b)?, self.hand) else {
            return Ok(None);
        };
        let mine = hand.keycards(Some(t));
        let others = self.others_honours(self.partner());
        let theirs = self.with_seat(self.partner(), |k| {
            Ok(k.honours(others)
                .values_of(|h| crate::honours::keycards(h, Some(t))))
        })?;
        let fits: Vec<usize> = (0..=5usize)
            .filter(|&v| theirs & (1 << v) != 0 && mine + v as i32 <= 5)
            .collect();
        if fits.is_empty() {
            return Ok(None);
        }
        // Combined HCP: mine and partner's range, whose top `with_seat` has
        // already cut to 40 less mine and the opponents' shown minimums.
        let hcp = self.with_seat(self.partner(), |k| Ok(k.hcp))?;
        Ok(Some(KcInputs {
            t,
            m: mine as usize,
            fits,
            lo: hand.hcp + hcp.lo,
            hi: hand.hcp + hcp.hi,
        }))
    }

    /// Layer 1 for trump `t`: partner's ranges as the knowledge holds them and the
    /// keycard state (`slam::odds`), with the odds at his top beside. `None` without
    /// the hand or a table row.
    fn slam_odds(&self, t: usize) -> R<Option<(crate::slam::Odds, Option<crate::slam::Odds>)>> {
        let m = self.valuation.make_rate;
        Ok(self
            .slam_layer1(t)?
            .map(|l| (m.apply(&l.odds), l.top.as_ref().map(|o| m.apply(o)))))
    }

    /// Layer 1 with what it was counted from: the odds (`slam_odds`), and under the counter its
    /// layouts (`tricks::odds::Counts`, main and top), which the menu reads
    /// (`tuning.slam.worth = menu`). The one place the source of the odds is chosen.
    fn slam_layer1(&self, t: usize) -> R<Option<Layer1>> {
        let Some(hand) = self.hand else {
            return Ok(None);
        };
        // `slam::partner_view` turns the ranges into the table's view (`PartnerView`)
        // and the keycard weights.
        let mut ranges = self.slam_ranges(t)?;
        let table = crate::slam::odds_from(hand, t, &ranges.p);
        let from_table = |x: (crate::slam::Odds, Option<crate::slam::Odds>)| Layer1 {
            odds: x.0,
            top: x.1,
            counts: None,
            top_counts: None,
        };
        if self.valuation.slam_odds != crate::facts::SlamOdds::Counter {
            return Ok(table.map(from_table));
        }
        // The counter (`tuning.slam.odds = counter`): the same ranges, the same output. Where
        // its sampler finds no hands, the table's answer stands. The table is read for the
        // top of the range (its `PartnerView::top` hcp) and as the fallback.
        let top_hcp = crate::slam::partner_view(hand, t, &ranges.p).top.hcp.0;
        // A minor under the menu counts notrump on the same layouts: 3NT is its reference
        // (docs/TRICK-COUNTER.md section 14, Rick 2026-12-16). The trump counts, and so the
        // odds, are the same either way.
        let nt = t < 2 && self.valuation.slam_worth == crate::facts::SlamWorth::Menu;
        // Every layout it deals is asked everything partner has shown.
        ranges.hand.shown = self.shown_by(self.partner());
        let (main, top) = crate::tricks::odds::counter_counts(hand, t, &ranges, top_hcp, nt);
        let Some(main) = main else {
            return Ok(table.map(from_table));
        };
        Ok(Some(Layer1 {
            odds: main.odds(),
            top: top
                .as_ref()
                .map(|c| c.odds())
                .or_else(|| table.and_then(|x| x.1)),
            counts: Some(main),
            top_counts: top,
        }))
    }

    /// Everything seat `d` has shown, to ask of a complete hand (`joint::Shown`).
    fn shown_by(&self, d: Direction) -> Option<std::sync::Arc<crate::joint::Shown>> {
        let k = self.pos.knowledge(d);
        crate::joint::Shown::new(k.conditions(), k.valuation).map(std::sync::Arc::new)
    }

    /// Partner's ranges for trump `t` as the knowledge holds them, as the actor reads
    /// them (`with_seat`): what `slam_odds` feeds `slam::odds_from`.
    pub(crate) fn slam_ranges(&self, t: usize) -> R<crate::slam::SlamRanges> {
        let others_p = self.others_honours(self.partner());
        self.with_seat(self.partner(), |k| {
            let q = match k.honours(others_p).card(crate::honours::card_bit(t, 2)) {
                Tri::True => Some(true),
                Tri::False => Some(false),
                Tri::Unknown => None,
            };
            let mut side = [(0, 13); 3];
            for (slot, s) in side.iter_mut().zip((0..4).filter(|&s| s != t)) {
                *slot = (k.len[s].lo, k.len[s].hi);
            }
            let p = crate::slam::PartnerRanges {
                len: (k.len[t].lo, k.len[t].hi),
                side,
                hcp: (k.hcp.lo, k.hcp.hi),
                dp: (k.dp.lo, k.dp.hi),
                tp: (k.tp[t].lo, k.tp[t].hi),
                q,
                keycards: k
                    .honours(others_p)
                    .values_of(|h| crate::honours::keycards(h, Some(t))),
                // The lengths go as ranges; reading them fully waits for its adoption
                // (docs/PRIMITIVES.md, slam odds: identity until then).
                read_lengths: false,
            };
            // The whole of what is known, for the counter's sampler: the honour set his calls
            // allow (A K Q J, my cards out), which `PartnerRanges` cannot carry.
            let mut hand = crate::tricks::odds::hand_ranges(t, &p);
            if k.hon.is_some() {
                hand.honours.full = Some(std::sync::Arc::new(k.honours(others_p)));
            }
            Ok(crate::slam::SlamRanges { p, hand })
        })
    }

    /// `we.worth_yes / worth_ask / worth_try(level, x, c)`: Layer 2 for a small slam (level 6)
    /// or a grand (7), with `c` the percent chance partner corrects a wrong stop (0 when nobody
    /// does); unknown without a table row. The break-even (`slam::worth`), or under
    /// `tuning.slam.worth = menu` the menu's expected value (`menu::worth`): the one place the
    /// gate is chosen.
    fn worth_of(&self, seg: &Segment, b: &mut Bindings) -> R<Option<crate::slam::Worth>> {
        let args = seg.args.as_deref().unwrap_or(&[]);
        let level = match self.eval(args.first().ok_or("worth(level, x[, c])")?, b)? {
            Val::Num(r) if r.lo == r.hi => r.lo,
            v => return Err(format!("worth: the level is 6 or 7 ({v:?})")),
        };
        let Some(t) = self.suit_arg(args, 1, b)? else {
            return Ok(None);
        };
        let c = match args.get(2) {
            Some(e) => match self.eval(e, b)? {
                Val::Num(r) => f64::from(r.lo) / 100.0,
                v => return Err(format!("worth: c is a percent ({v:?})")),
            },
            None => 0.0,
        };
        self.worth_at(level, t, c)
    }

    /// `worth_of` for a level, a trump suit and the chance `c` (0 to 1) that
    /// partner corrects a wrong stop. Also the tier trace's one question
    /// (`Engine::tier_trace`), so it is asked once a suit, not once an answer.
    pub(crate) fn worth_at(&self, level: i32, t: usize, c: f64) -> R<Option<crate::slam::Worth>> {
        let Some(l1) = self.slam_layer1(t)? else {
            return Ok(None);
        };
        let asked = self.valuation_asked(t);
        if self.valuation.slam_worth == crate::facts::SlamWorth::Menu {
            // The menu's expected value (`tuning.slam.worth = menu`, docs/TRICK-COUNTER.md
            // section 14) in place of the break-even.
            return Ok(Some(crate::menu::worth(
                level,
                t,
                crate::menu::scoring_of(self.pos.is_imps(), self.pos.is_vulnerable(self.actor)),
                c,
                &l1.menu_input(
                    self.pos.is_vulnerable(self.actor),
                    self.pos.is_vulnerable(self.actor.next()),
                ),
                asked,
            )));
        }
        // Chances as played (`tuning.slam.make`), or double dummy's.
        let m = self.valuation.make_rate;
        let (odds, top) = (m.apply(&l1.odds), l1.top.as_ref().map(|o| m.apply(o)));
        let st = crate::slam::stakes(
            level,
            t < 2,
            self.pos.is_vulnerable(self.actor),
            self.pos.is_imps(),
        );
        let pick = |o: &crate::slam::Odds| if level >= 7 { o.p13 } else { o.p12 };
        Ok(Some(crate::slam::worth(
            level,
            st,
            crate::slam::Ctx {
                minor: t < 2,
                vul: self.pos.is_vulnerable(self.actor),
                imps: self.pos.is_imps(),
            },
            c,
            pick(&odds),
            top.as_ref().map_or(pick(&odds), pick),
            &odds.by_missing,
            asked,
        )))
    }

    /// Whether partner has answered a keycard ask in `t`: his answer narrowed the counts.
    fn valuation_asked(&self, t: usize) -> bool {
        let Some(hand) = self.hand else { return false };
        let m = hand.keycards(Some(t));
        let others = self.others_honours(self.partner());
        let Ok(theirs) = self.with_seat(self.partner(), |k| {
            Ok(k.honours(others)
                .values_of(|h| crate::honours::keycards(h, Some(t))))
        }) else {
            return false;
        };
        let possible = (0..=(5 - m).max(0) as usize).count();
        let fits = (0..=(5 - m).max(0) as usize)
            .filter(|&v| theirs & (1 << v) != 0)
            .count();
        fits > 0 && fits < possible
    }

    fn others_honours(&self, seat: Direction) -> u16 {
        match self.hand {
            Some(f) if seat != self.actor => {
                let mut m = 0;
                for s in 0..4 {
                    for (r, rank) in [ACE, KING, QUEEN, JACK].into_iter().enumerate() {
                        if f.has(s, rank) {
                            m |= crate::honours::card_bit(s, r);
                        }
                    }
                }
                m
            }
            _ => 0,
        }
    }

    fn seat_attr(&self, d: Direction, seg: &Segment, b: &mut Bindings) -> R<Val> {
        self.with_seat(d, |k| self.knowledge_attr(k, d, seg, b))
    }

    /// `f` of seat `d`'s knowledge as the actor reads it (`seat_attr`).
    fn with_seat<T>(&self, d: Direction, f: impl FnOnce(&SeatKnowledge) -> R<T>) -> R<T> {
        // Choosing a call, I also know my own HCP: another seat holds at
        // most 40 minus mine and the other two seats' minimums. Narrowing a
        // copy lets that seat's earlier disjunctions collapse too (partner's
        // takeout double is the shape one when he cannot hold 17).
        if let (Some(hand), true) = (self.hand, d != self.actor) {
            let k = self.pos.knowledge(d);
            let others: i32 = Direction::ALL
                .iter()
                .filter(|&&t| t != d && t != self.actor)
                .map(|&t| self.pos.knowledge(t).hcp.lo)
                .sum();
            let bound = 40 - hand.hcp - others;
            // A seat whose calls spoke of honours is read again without
            // the honours I hold, so that "the trump queen or ten trumps"
            // facing my queen is ten trumps (Rick, 2026-12-09).
            let mine = if k.honours_mentioned {
                self.others_honours(d)
            } else {
                0
            };
            if bound < k.hcp.hi || mine != 0 {
                let capped = || {
                    let cap = hcp_at_most(bound);
                    Rc::new(if mine != 0 {
                        k.narrowed_view_with_honours(&Expr::And {
                            all: vec![cap, crate::honours::none_of(mine)],
                        })
                    } else {
                        k.narrowed_view(&cap)
                    })
                };
                let private = match self.private {
                    Some(cache) => {
                        let key = (d.to_index(), bound);
                        let hit = cache.borrow().get(&key).cloned();
                        hit.unwrap_or_else(|| {
                            let p = capped();
                            cache.borrow_mut().insert(key, p.clone());
                            p
                        })
                    }
                    None => capped(),
                };
                return f(&private);
            }
        }
        f(self.pos.knowledge(d))
    }

    /// A strain argument: a suit, a suit variable, `N` or `trump`.
    fn strain_arg(&self, seg: &Segment, b: &mut Bindings) -> R<Strain> {
        let e = match seg.args.as_deref() {
            Some([e]) => e,
            _ => return Err(format!("`{}(x)` takes one strain", seg.name)),
        };
        if matches!(e, Expr::Path { path } if path.len() == 1 && path[0].name == "N") {
            return Ok(Strain::NoTrump);
        }
        match self.eval(e, b)? {
            Val::Suit(s) => Ok(strain_of_suit(s)),
            Val::Strain(st) => Ok(st),
            v => Err(format!("`{e}` is not a strain ({v:?})")),
        }
    }

    fn we_attr(&self, seg: &Segment, b: &mut Bindings) -> R<Val> {
        let side = self.pos.side_state(self.actor);
        Ok(match seg.name.as_str() {
            "trump" => side.trump.map_or(Val::Nothing, Val::Strain),
            "named" => {
                let st = self.strain_arg(seg, b)?;
                Val::Bool(Tri::from_bool(
                    self.pos.named(self.actor, st) || self.pos.named(self.partner(), st),
                ))
            }
            "forcing" => Val::Sym(
                match side.forcing {
                    Forcing::None => "none",
                    Forcing::Round => "round",
                    Forcing::Game => "game",
                }
                .into(),
            ),
            "gf" => Val::Bool(Tri::from_bool(side.forcing == Forcing::Game)),
            // Captaincy (Rick 2026-12-14): `me` when partner limited his hand
            // first, `partner` when I did, `uncertain` while neither has.
            "captain" => Val::Sym(
                match side.limited {
                    Some(d) if d == self.partner() => "me",
                    Some(_) => "partner",
                    None => "uncertain",
                }
                .into(),
            ),
            "compete" => return Err(
                "`we.compete` is compared with `is`: we.compete(x) is act | stop | double | defer"
                    .into(),
            ),
            "game" => {
                return Err(
                    "`we.game` is compared with `is`: we.game(x[, at[, at_try[, measure]]]) is bid | try | stop"
                        .into(),
                )
            }
            "systems_on" => {
                let n = self.pos.calls.len();
                Val::Bool(Tri::from_bool(n >= 2 && side.systems == Some(n - 2)))
            }
            "hcp" => {
                let mine = self.num(&self.name(&plain("hcp"), b)?)?;
                let theirs = self.pos.knowledge(self.partner()).hcp;
                Val::Num(Range::new(mine.lo + theirs.lo, mine.hi + theirs.hi))
            }
            // The partnership's support points with `t` as trump: what the
            // slam decision is made on, since a fit is worth more than the
            // high cards say.
            "tp" => {
                let args = seg.args.as_deref().unwrap_or(&[]);
                let mine = self.num(&self.self_func("tp", args, b)?)?;
                let theirs = match self.suit_arg(args, 0, b)? {
                    Some(t) => self.pos.knowledge(self.partner()).tp[t],
                    None => self.pos.knowledge(self.partner()).hcp,
                };
                Val::Num(Range::new(mine.lo + theirs.lo, mine.hi + theirs.hi))
            }
            "keycards" => {
                let mine = self.num(&self.self_func(
                    "keycards",
                    seg.args.as_deref().unwrap_or(&[]),
                    b,
                )?)?;
                // Partner's answer ("1 or 4"), limited by the deck: five
                // keycards in all, so "1 or 4" facing my 2 can only be 1.
                // With no trump suit (`keycards(N)`) they are the four aces.
                // The counts partner's honours allow (`honours`): his
                // answer, the deck (my own aces and trump king are not
                // his) and his HCP (four keycards are 15 HCP at least).
                let suit = self.suit_arg(seg.args.as_deref().unwrap_or(&[]), 0, b)?;
                let deck = if suit.is_some() { 5 } else { 4 };
                let others = self.others_honours(self.partner());
                let theirs = self.with_seat(self.partner(), |k| {
                    Ok(k.honours(others)
                        .values_of(|h| crate::honours::keycards(h, suit)))
                })?;
                let fits: Vec<i32> = (0..=deck)
                    .filter(|v| theirs & (1 << v) != 0 && mine.lo + v <= deck)
                    .collect();
                match (fits.first(), fits.last()) {
                    (Some(lo), Some(hi)) => Val::Num(Range::new(mine.lo + lo, mine.hi + hi)),
                    _ => Val::Num(Range::new(mine.lo, deck)),
                }
            }
            // The odds between the keycard counts partner's answer leaves
            // (`keycards::share_fit`, a table of deals with a trump fit by the combined HCP, my own
            // keycards and partner's count): `we.keycards_high(x) >= 60`,
            // the share in percent of the hands holding the highest count
            // left. 100 when one count is left; unknown without the hand or
            // a trump suit.
            "keycards_high" => {
                let Some(k) = self.keycard_odds_inputs(seg, b)? else {
                    return Ok(Val::Num(Range::new(0, 100)));
                };
                let top = *k.fits.last().unwrap();
                if k.fits.len() == 1 {
                    return Ok(Val::Num(Range::point(100)));
                }
                match crate::keycards::share_fit(k.m, k.lo, k.hi, &[top], &k.fits) {
                    Some(p) => Val::Num(Range::point(p)),
                    None => Val::Num(Range::new(0, 100)),
                }
            }
            // The asker's choice after an ambiguous answer ("1 or 4", "0 or 3"): six now on
            // the higher count, or five and let partner correct. True when the odds
            // `we.keycards_high` reads reach L / (L + (1 - c) G) of six over five at this
            // scoring and vulnerability (`slam::p_star`); `c` is the chance partner corrects
            // a wrong stop, from the card's self-correct style (`always`, `never`,
            // `unless_strong`, or true / false: true is `unless_strong`) and the teller's shown strength
            // (`slam::correct_chance`).
            "keycards_assume_high" => {
                let args = seg.args.as_deref().unwrap_or(&[]);
                let style = match args.get(1) {
                    Some(e) => self.eval(e, b)?,
                    None => Val::Sym("always".into()),
                };
                let style = match &style {
                    Val::Bool(Tri::True) => crate::slam::SelfCorrect::UnlessStrong,
                    Val::Bool(Tri::False) => crate::slam::SelfCorrect::Never,
                    Val::Sym(w) => crate::slam::SelfCorrect::parse(w)
                        .ok_or_else(|| format!("keycards_assume_high: style {w}"))?,
                    v => return Err(format!("keycards_assume_high: style {v:?}")),
                };
                let Some(k) = self.keycard_odds_inputs(seg, b)? else {
                    return Ok(Val::Bool(Tri::Unknown));
                };
                let top = *k.fits.last().unwrap();
                let p = if k.fits.len() == 1 {
                    Some(100)
                } else {
                    crate::keycards::share_fit(k.m, k.lo, k.hi, &[top], &k.fits)
                };
                let Some(p) = p else {
                    return Ok(Val::Bool(Tri::Unknown));
                };
                let floor = self.with_seat(self.partner(), |k| Ok(k.hcp.lo))?;
                let c = crate::slam::correct_chance(style, floor);
                let st = crate::slam::stakes(
                    6,
                    k.t < 2,
                    self.pos.is_vulnerable(self.actor),
                    self.pos.is_imps(),
                );
                Val::Bool(Tri::from_bool(
                    f64::from(p) / 100.0 >= crate::slam::p_star(st, c),
                ))
            }
            // Layer 1 (`slam::odds`, a table of double-dummy counts): the chance in
            // percent of twelve (`we.slam(x)`) or thirteen (`we.grand(x)`) tricks in
            // x, over what partner may hold. Unknown without the hand, a trump suit
            // or a table row.
            n @ ("slam" | "grand") => {
                let args = seg.args.as_deref().unwrap_or(&[]);
                let Some(t) = self.suit_arg(args, 0, b)? else {
                    return Ok(Val::Num(Range::new(0, 100)));
                };
                match self.slam_odds(t)? {
                    Some((o, _)) => {
                        let p = if n == "slam" { o.p12 } else { o.p13 };
                        Val::Num(Range::point((p * 100.0).round() as i32))
                    }
                    None => Val::Num(Range::new(0, 100)),
                }
            }
            // Layer 2 (`slam::worth`): is the slam (`worth_yes(6, x, c)`) or grand
            // (7) worth bidding now, worth asking for (`worth_ask`), or only with partner
            // at his top (`worth_try`). `c`: the percent chance partner corrects a wrong stop.
            "place" => self.place(seg, b)?,
            // The same question of any ask whose answers are data
            // (`we.worth_ask(<word>)`); a level first is the keycard form.
            "worth_ask" if self.ask_word(seg, b).is_some() => {
                let word = self.ask_word(seg, b).unwrap_or_default();
                Val::Bool(self.worth_asking(&word, seg, b)?)
            }
            n @ ("worth_yes" | "worth_ask" | "worth_try") => match self.worth_of(seg, b)? {
                None => Val::Bool(Tri::Unknown),
                Some(w) => {
                    let want = match n {
                        "worth_yes" => crate::slam::Worth::Yes,
                        "worth_ask" => crate::slam::Worth::Ask,
                        _ => crate::slam::Worth::Try,
                    };
                    Val::Bool(Tri::from_bool(w == want))
                }
            },
            // A control in x between us (second round or better): mine, or
            // partner's as his calls show it (`partner.control(x)`).
            "control" => {
                let s = self
                    .suit_arg(seg.args.as_deref().unwrap_or(&[]), 0, b)?
                    .ok_or("we.control(x): x is a suit")?;
                Val::Bool(self.we_control(s))
            }
            // The side suits (all four with no suit agreed) neither of us
            // controls: slam is off with one (Rick 2026-11-24). With a round,
            // those without a control of that round or better.
            "uncontrolled" => {
                let round = match seg.args.as_deref() {
                    None | Some([]) => 2,
                    Some([Expr::Int { value }]) if (1..=3).contains(value) => *value as usize,
                    _ => return Err("we.uncontrolled(round): round is 1, 2 or 3".into()),
                };
                let trump = side.trump.and_then(suit_of_strain);
                let (mut lo, mut hi) = (0, 0);
                for s in (0..4).filter(|&s| Some(s) != trump) {
                    match self.we_round_le(s, round) {
                        Tri::False => {
                            lo += 1;
                            hi += 1;
                        }
                        Tri::Unknown => hi += 1,
                        Tri::True => {}
                    }
                }
                Val::Num(Range::new(lo, hi))
            }
            // The round of our best control in x: mine, or partner's.
            "control_round" => {
                let s = self
                    .suit_arg(seg.args.as_deref().unwrap_or(&[]), 0, b)?
                    .ok_or("we.control_round(x): x is a suit")?;
                let mine = match self.hand {
                    Some(f) => Range::point(hand_round(f, s)),
                    None => self.seat_round(self.self_knowledge(), self.actor, s),
                };
                let partner = self.partner();
                let theirs = self.seat_round(self.pos.knowledge(partner), partner, s);
                Val::Num(Range::new(mine.lo.min(theirs.lo), mine.hi.min(theirs.hi)))
            }
            // How many of A, K, Q in x we hold together.
            "quality" => {
                let args = seg.args.as_deref().unwrap_or(&[]);
                self.suit_arg(args, 0, b)?
                    .ok_or("we.quality(x): x is a suit")?;
                let mine = self.num(&self.self_func("quality", args, b)?)?;
                let theirs = self.num(&self.seat_attr(self.partner(), seg, b)?)?;
                Val::Num(
                    Range::new(mine.lo + theirs.lo, mine.hi + theirs.hi)
                        .intersect(Range::new(0, 3)),
                )
            }
            // My losers plus partner's (`partner.losers`).
            "losers" => {
                let mine = self.num(&self.name(&plain("losers"), b)?)?;
                let theirs = self.num(&self.seat_attr(self.partner(), &plain("losers"), b)?)?;
                Val::Num(Range::new(mine.lo + theirs.lo, mine.hi + theirs.hi))
            }
            n => return Err(format!("unknown attribute `we.{n}`")),
        })
    }

    /// `we.control(x)`: my second-round control in suit `s` (exact while I
    /// choose: an ace, a king, a singleton or void), or partner's.
    fn we_control(&self, s: usize) -> Tri {
        self.we_round_le(s, 2)
    }

    /// A control of round `round` or better in suit `s` between us (`seat_round_le`):
    /// mine exact while I choose, or partner's.
    fn we_round_le(&self, s: usize, round: usize) -> Tri {
        let mine = match self.hand {
            Some(f) => Tri::from_bool(hand_round(f, s) <= round as i32),
            None => self.seat_round_le(self.self_knowledge(), self.actor, s, round),
        };
        let partner = self.partner();
        let theirs = self.seat_round_le(self.pos.knowledge(partner), partner, s, round);
        match (mine, theirs) {
            (Tri::True, _) | (_, Tri::True) => Tri::True,
            (Tri::False, Tri::False) => Tri::False,
            _ => Tri::Unknown,
        }
    }

    fn they_attr(&self, seg: &Segment, b: &mut Bindings) -> R<Val> {
        let opp = self.actor.next();
        // Both opponents' ranges added: `they.hcp`, `they.fit(x)`.
        let sum = |a: Val, c: Val| -> R<Val> {
            let (a, c) = (self.num(&a)?, self.num(&c)?);
            Ok(Val::Num(Range::new(a.lo + c.lo, a.hi + c.hi)))
        };
        // The opponents' last bid, level and strain.
        let last_bid = || {
            (0..self.pos.calls.len())
                .rev()
                .filter(|&i| {
                    crate::position::side(self.pos.caller(i)) != crate::position::side(self.actor)
                })
                .find_map(|i| match self.pos.calls[i] {
                    Call::Bid { level, strain } => Some((level, strain)),
                    _ => None,
                })
        };
        Ok(match seg.name.as_str() {
            "bid" => Val::Bool(Tri::from_bool(self.pos.side_acted(opp))),
            "vul" => Val::Bool(Tri::from_bool(self.pos.is_vulnerable(opp))),
            "hcp" => sum(
                self.seat_attr(opp, seg, b)?,
                self.seat_attr(opp.partner(), seg, b)?,
            )?,
            "fit" => {
                let x = match seg.args.as_deref() {
                    Some([x]) => x,
                    _ => return Err("`they.fit(x)` takes one suit".into()),
                };
                let suit = match self.eval(x, b)? {
                    Val::Suit(s) => s,
                    Val::Strain(st) => {
                        suit_of_strain(st).ok_or("they.fit: notrump has no length")?
                    }
                    v => return Err(format!("they.fit: `{x}` is not a suit ({v:?})")),
                };
                let len = Segment {
                    name: SUITS[suit].into(),
                    args: None,
                };
                sum(
                    self.seat_attr(opp, &len, b)?,
                    self.seat_attr(opp.partner(), &len, b)?,
                )?
            }
            "level" => last_bid().map_or(Val::Nothing, |(l, _)| Val::Num(Range::point(l as i32))),
            "strain" => last_bid().map_or(Val::Nothing, |(_, s)| match suit_of_strain(s) {
                Some(x) => Val::Suit(x),
                None => Val::Strain(s),
            }),
            // One of their last calls is not a pass (a seat yet to call
            // counts as still bidding).
            "still_bidding" => Val::Bool(Tri::from_bool(
                self.pos.last_call_of(opp) != Some(&Call::Pass)
                    || self.pos.last_call_of(opp.partner()) != Some(&Call::Pass),
            )),
            "game_reached" => Val::Bool(Tri::from_bool(
                self.pos.side_acted(opp) && !self.pos.below_game(opp),
            )),
            "over_our_game" => Val::Bool(Tri::from_bool(crate::compete::over_our_game(
                self.pos, self.actor,
            ))),
            n => return Err(format!("unknown attribute `they.{n}`")),
        })
    }

    /// A rule's call with variables filled in. `None` when it names a strain
    /// that has no value (no trump agreed).
    pub fn concrete_call(&self, spec: &CallSpec, b: &mut Bindings) -> R<Option<Call>> {
        Ok(Some(match spec {
            CallSpec::Pass => Call::Pass,
            CallSpec::Double => Call::Double,
            CallSpec::Redouble => Call::Redouble,
            CallSpec::Bid { level, strain } => {
                let strain = match strain {
                    StrainSpec::Lit(s) => strain_from_spec(*s),
                    StrainSpec::Var(v) | StrainSpec::Interp(v) => {
                        match self.eval(&path_expr(v), b)? {
                            Val::Suit(s) => strain_of_suit(s),
                            Val::Strain(s) => s,
                            Val::Nothing => return Ok(None),
                            other => return Err(format!("`{v}` is not a strain ({other:?})")),
                        }
                    }
                };
                Call::Bid {
                    level: *level,
                    strain,
                }
            }
            CallSpec::Any
            | CallSpec::Named { .. }
            | CallSpec::Systems { .. }
            | CallSpec::Relative { .. }
            | CallSpec::Step { .. } => return Ok(None),
        }))
    }

    /// Replace `{name}` in an explanation with its value.
    pub fn interpolate(&self, text: &str, b: &mut Bindings) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            let Some(close) = rest[open..].find('}') else {
                break;
            };
            let name = &rest[open + 1..open + close];
            if let Some(i) = BANDS.iter().position(|x| *x == name) {
                let (lo, hi) = self.band(i as i32, 0);
                out.push_str(&match (lo.max(0), hi) {
                    (lo, hi) if lo > hi => "—".to_string(),
                    (lo, 40) => format!("{lo}+"),
                    (lo, hi) if lo == hi => lo.to_string(),
                    (lo, hi) => format!("{lo}-{hi}"),
                });
                rest = &rest[open + close + 1..];
                continue;
            }
            // `known(...)` is filled once the call is made (`fill_known`).
            if name.starts_with("known(") {
                out.push_str(&rest[open..open + close + 1]);
                rest = &rest[open + close + 1..];
                continue;
            }
            // A single name reads as ever; anything else (rule language 11)
            // is an expression.
            let expr = if name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                Some(path_expr(name))
            } else {
                placeholder_expr(name)
            };
            let shown = match expr.map(|e| self.eval(&e, b)).unwrap_or(Err(String::new())) {
                Ok(Val::Suit(s)) => strain_symbol(strain_of_suit(s)).to_string(),
                Ok(Val::Strain(s)) => strain_symbol(s).to_string(),
                Ok(Val::Num(r)) => r.to_string(),
                _ => format!("{{{name}}}"),
            };
            out.push_str(&shown);
            rest = &rest[open + close + 1..];
        }
        out.push_str(rest);
        out
    }

    /// `e` with every condition that does not depend on the hand and is
    /// known from the auction replaced by its value, for evaluating it on
    /// many hands (`descriptiveness_of`). Exact: a hand only narrows what
    /// the auction says about the other seats, so what is known without it
    /// stays so. Not under `maybe`, which a narrower range can turn false.
    pub fn fold_public(&self, e: &Expr, b: &mut Bindings) -> Expr {
        let known = |e: &Expr, b: &mut Bindings| {
            if hand_dependent(e, b) || has_maybe(e) {
                return None;
            }
            match self.eval(e, b) {
                Ok(Val::Bool(Tri::True)) => Some(konst(true)),
                Ok(Val::Bool(Tri::False)) => Some(konst(false)),
                _ => None,
            }
        };
        match e {
            Expr::And { .. }
            | Expr::Or { .. }
            | Expr::Not { .. }
            | Expr::Cmp { .. }
            | Expr::Is { .. }
            | Expr::InRange { .. }
            | Expr::InSet { .. }
            | Expr::Path { .. } => match known(e, b) {
                Some(k) => k,
                None => self.fold_parts(e, b),
            },
            _ => self.fold_parts(e, b),
        }
    }

    /// `fold_public` below the top of `e`.
    fn fold_parts(&self, e: &Expr, b: &mut Bindings) -> Expr {
        let rec = |x: &Expr, b: &mut Bindings| Box::new(self.fold_public(x, b));
        match e {
            Expr::And { all } => Expr::And {
                all: all.iter().map(|x| *rec(x, b)).collect(),
            },
            Expr::Or { any } => Expr::Or {
                any: any.iter().map(|x| *rec(x, b)).collect(),
            },
            Expr::Not { expr } => Expr::Not { expr: rec(expr, b) },
            Expr::Cmp { cmp, lhs, rhs } => Expr::Cmp {
                cmp: *cmp,
                lhs: rec(lhs, b),
                rhs: rec(rhs, b),
            },
            Expr::Arith { arith, lhs, rhs } => Expr::Arith {
                arith: *arith,
                lhs: rec(lhs, b),
                rhs: rec(rhs, b),
            },
            _ => e.clone(),
        }
    }

    /// Rewrite a `shows` (or denial) as a constraint on the actor's own hand:
    /// variables become suit letters, parameters and other seats' values
    /// become numbers, and state conditions become true or false. Terms that
    /// cannot be resolved to a number are dropped (treated as true), which
    /// loses information but never excludes a possible hand.
    pub fn resolve(&self, e: &Expr, b: &mut Bindings) -> Expr {
        simplify(self.resolve_with(e, b, true, false))
    }

    /// `resolve`, keeping the honour terms (`has(Q,S)`, `quality(H) >=
    /// good`) that `resolve` drops: what the seat's honour set is narrowed
    /// by (`SeatKnowledge::add_honours`). The ranges and the sample of
    /// consistent hands keep reading `resolve`'s form.
    pub fn resolve_honours(&self, e: &Expr, b: &mut Bindings) -> Expr {
        simplify(self.resolve_with(e, b, true, true))
    }

    /// `e` resolved for a denial: the result is to be negated, so a term
    /// that cannot be resolved becomes false where `resolve` makes it true
    /// (and the reverse under a further negation). `not` of the result is
    /// then implied by `not e`: weaker, never more than is known. "Not (A
    /// or B)" with B unknown keeps "not A"; "not (A and B)" keeps nothing.
    pub fn resolve_denied(&self, e: &Expr, b: &mut Bindings) -> Expr {
        simplify(self.resolve_with(e, b, false, false))
    }

    /// `resolve_denied`, keeping the honour terms (`resolve_honours`).
    pub fn resolve_denied_honours(&self, e: &Expr, b: &mut Bindings) -> Expr {
        simplify(self.resolve_with(e, b, false, true))
    }

    /// `positive`: whether `e` stands where weakening it weakens the
    /// whole (`resolve`), or under a negation, where strengthening it does.
    /// A dropped term is replaced by whichever constant weakens the whole.
    fn resolve_with(&self, e: &Expr, b: &mut Bindings, positive: bool, keep: bool) -> Expr {
        let dropped = || konst(positive);
        match e {
            Expr::And { all } => Expr::And {
                all: all
                    .iter()
                    .map(|x| self.resolve_with(x, b, positive, keep))
                    .collect(),
            },
            Expr::Or { any } => Expr::Or {
                any: any
                    .iter()
                    .map(|x| self.resolve_with(x, b, positive, keep))
                    .collect(),
            },
            // A term dropped inside the negation becomes the constant that
            // makes the negation weaker.
            Expr::Not { expr } => Expr::Not {
                expr: Box::new(self.resolve_with(expr, b, !positive, keep)),
            },
            Expr::Shape { .. } => e.clone(),
            Expr::Is { expr, what, not } if is_power(expr) => match self.power_cond(expr, what) {
                Ok(p) => {
                    let p = if *not {
                        Expr::Not { expr: Box::new(p) }
                    } else {
                        p
                    };
                    self.resolve_with(&p, b, positive, keep)
                }
                Err(_) => dropped(),
            },
            Expr::Is { expr, what, not } if is_compete(expr) => {
                // Inside a denial (or a `not`), the bound that keeps the
                // whole sound is the tight one.
                match self.compete_cond_bounded(expr, what, b, positive != *not) {
                    Ok(p) => {
                        let p = if *not {
                            Expr::Not { expr: Box::new(p) }
                        } else {
                            p
                        };
                        self.resolve_with(&p, b, positive, keep)
                    }
                    Err(_) => dropped(),
                }
            }
            Expr::Is { expr, what, not } if is_game(expr) => match self.game_cond(expr, what, b) {
                Ok(p) => {
                    let p = if *not {
                        Expr::Not { expr: Box::new(p) }
                    } else {
                        p
                    };
                    self.resolve_with(&p, b, positive, keep)
                }
                Err(_) => dropped(),
            },
            Expr::Cmp { cmp, lhs, rhs } => {
                if let Ok(Some(e)) = self.strength_as_points(*cmp, lhs, rhs) {
                    return self.resolve_with(&e, b, positive, keep);
                }
                // A comparison that does not involve the actor's own hand is
                // a fact about the auction: fold it to a constant if known.
                if !mentions_self(e, b, self.params) {
                    match self.cond(e, b) {
                        Ok(Tri::True) => return konst(true),
                        Ok(Tri::False) => return konst(false),
                        _ => {}
                    }
                }
                match (self.term(lhs, b, keep), self.term(rhs, b, keep)) {
                    (Some(l), Some(r)) => Expr::Cmp {
                        cmp: *cmp,
                        lhs: Box::new(l),
                        rhs: Box::new(r),
                    },
                    _ => dropped(),
                }
            }
            Expr::InRange { expr, lo, hi } => {
                match (
                    self.term(expr, b, keep),
                    self.term(lo, b, keep),
                    self.term(hi, b, keep),
                ) {
                    (Some(x), Some(l), Some(h)) => Expr::InRange {
                        expr: Box::new(x),
                        lo: Box::new(l),
                        hi: Box::new(h),
                    },
                    _ => dropped(),
                }
            }
            Expr::InSet { expr, values } => match self.term(expr, b, keep) {
                Some(x) => Expr::InSet {
                    expr: Box::new(x),
                    values: values.clone(),
                },
                None => dropped(),
            },
            Expr::Path { path } if is_range_position(path) => match self.range_position(path) {
                Ok(Some(x)) => self.resolve_with(&x, b, positive, keep),
                _ => dropped(),
            },
            Expr::Path { path }
                if path.len() == 1
                    && path[0].args.is_none()
                    && named(SELF_ATTRS, &path[0].name) =>
            {
                e.clone()
            }
            // An honour held (`has(Q,t)`): kept, with its suit resolved, for
            // the honour set; dropped for the ranges (as an unknown).
            Expr::Path { path }
                if path.len() == 1 && path[0].name == "has" && path[0].args.is_some() =>
            {
                if keep {
                    self.term(e, b, keep).unwrap_or_else(dropped)
                } else {
                    dropped()
                }
            }
            _ => match self.cond(e, b) {
                Ok(Tri::False) => konst(false),
                Ok(Tri::True) => konst(true),
                _ => dropped(),
            },
        }
    }

    /// A term of a comparison, resolved (see `resolve`).
    fn term(&self, e: &Expr, b: &mut Bindings, keep: bool) -> Option<Expr> {
        match e {
            Expr::Int { .. } => Some(e.clone()),
            Expr::Path { path } if crate::honours::is_raw_relay_controls(path) => self
                .relay_scheme()
                .map(|(id, _)| crate::honours::relay_count_term(id)),
            Expr::Path { path } if is_relay_answer(path) => {
                if keep {
                    self.relay_frozen()
                } else {
                    None
                }
            }
            Expr::Path { path } if path.len() == 1 => {
                let seg = &path[0];
                let n = seg.name.as_str();
                if let Some(args) = &seg.args {
                    let args = args
                        .iter()
                        .map(|a| match self.eval(a, b) {
                            Ok(Val::Suit(s)) => Some(path_expr(SUITS[s])),
                            // Notrump (`keycards(N)`: aces only) stays as written.
                            Ok(Val::Strain(st)) => Some(
                                suit_of_strain(st)
                                    .map_or_else(|| a.clone(), |s| path_expr(SUITS[s])),
                            ),
                            _ => Some(a.clone()),
                        })
                        .collect::<Option<Vec<_>>>()?;
                    return Some(Expr::Path {
                        path: vec![Segment {
                            name: n.into(),
                            args: Some(args),
                        }],
                    });
                }
                if named(SELF_ATTRS, n) || suit_index(n).is_some() {
                    return Some(e.clone());
                }
                match self.eval(e, b).ok()? {
                    Val::Suit(s) => Some(path_expr(SUITS[s])),
                    // A suit quality (`quality(S) >= good`) as its number.
                    Val::Sym(w) if keep && quality_level(&w).is_some() => {
                        quality_level(&w).map(|v| Expr::Int { value: v as i64 })
                    }
                    // `trump`: the agreed suit, a length like a suit letter.
                    Val::Strain(st) => suit_of_strain(st).map(|s| path_expr(SUITS[s])),
                    Val::Num(r) => r.as_point().map(|v| Expr::Int { value: v as i64 }),
                    Val::Bool(Tri::True) => Some(Expr::Int { value: 1 }),
                    Val::Bool(Tri::False) => Some(Expr::Int { value: 0 }),
                    _ => None,
                }
            }
            Expr::Arith { arith, lhs, rhs } => {
                let (l, r) = (self.term(lhs, b, keep)?, self.term(rhs, b, keep)?);
                match (&l, &r) {
                    (Expr::Int { value: a }, Expr::Int { value: c }) => Some(Expr::Int {
                        value: if *arith == ArithOp::Add { a + c } else { a - c },
                    }),
                    _ => Some(Expr::Arith {
                        arith: *arith,
                        lhs: Box::new(l),
                        rhs: Box::new(r),
                    }),
                }
            }
            Expr::Neg { expr } => match self.term(expr, b, keep)? {
                Expr::Int { value } => Some(Expr::Int { value: -value }),
                other => Some(Expr::Neg {
                    expr: Box::new(other),
                }),
            },
            _ => match self.eval(e, b).ok()? {
                Val::Num(r) => r.as_point().map(|v| Expr::Int { value: v as i64 }),
                Val::Bool(Tri::True) => Some(Expr::Int { value: 1 }),
                Val::Bool(Tri::False) => Some(Expr::Int { value: 0 }),
                _ => None,
            },
        }
    }
}

/// `power`, `power(points)`: the balance of power (`Ctx::power_cond`).
fn is_power(e: &Expr) -> bool {
    power_measure(e).is_some()
}

/// `we.compete`, `we.compete(x)`: the competitive answer
/// (`Ctx::compete_cond`).
fn is_compete(e: &Expr) -> bool {
    let Expr::Path { path } = e else { return false };
    path.len() == 2 && path[0].name == "we" && path[0].args.is_none() && path[1].name == "compete"
}

/// `we.game(x, ...)`: the game decision (`Ctx::game_cond`).
fn is_game(e: &Expr) -> bool {
    let Expr::Path { path } = e else { return false };
    path.len() == 2 && path[0].name == "we" && path[0].args.is_none() && path[1].name == "game"
}

/// The arguments of `we.game(x[, at[, at_try[, measure]]])`: one to four.
fn game_args(e: &Expr) -> Option<&[Expr]> {
    let Expr::Path { path } = e else { return None };
    match path.get(1)?.args.as_deref() {
        Some(a) if (1..=4).contains(&a.len()) => Some(a),
        _ => None,
    }
}

/// The strain argument of `we.compete(x)`, if any.
fn compete_arg(e: &Expr) -> Option<&Expr> {
    let Expr::Path { path } = e else { return None };
    match path.get(1)?.args.as_deref() {
        Some([x]) => Some(x),
        _ => None,
    }
}

fn power_measure(e: &Expr) -> Option<&'static str> {
    let Expr::Path { path } = e else { return None };
    if path.len() != 1 || path[0].name != "power" {
        return None;
    }
    match path[0].args.as_deref() {
        None => Some("hcp"),
        Some([Expr::Path { path: m }]) if m.len() == 1 && m[0].name == "hcp" => Some("hcp"),
        Some([Expr::Path { path: m }]) if m.len() == 1 && m[0].name == "points" => Some("points"),
        _ => None,
    }
}

/// `maximum`, `minimum`, `maximum(points)`: my place in my shown range
/// (`Ctx::range_position`).
fn is_range_position(path: &[Segment]) -> bool {
    path.len() == 1 && matches!(path[0].name.as_str(), "maximum" | "minimum")
}

/// Can `when` be ruled out from public knowledge alone? Its public parts
/// must be known true: a conjunction is impossible when any part is, a
/// disjunction when every branch is, and a condition on the caller's own
/// hand is never impossible (the hand is not known). So `style is bba, H>=4`
/// is ruled out when the style is not bba, whatever the hand.
pub fn publicly_impossible(ctx: &Ctx, e: &Expr, b: &Bindings) -> bool {
    match e {
        Expr::And { all } => all.iter().any(|x| publicly_impossible(ctx, x, b)),
        Expr::Or { any } => any.iter().all(|x| publicly_impossible(ctx, x, b)),
        _ if hand_dependent(e, b) => false,
        _ => ctx.cond(e, &mut b.clone()) != Ok(Tri::True),
    }
}

/// Does the truth of `e` depend on the actor's own hand? (Everything else
/// in a condition is public: what each seat has shown, and the state.) A
/// `when` that does not depend on the hand, and is not known true, cannot
/// be what the caller relied on.
pub fn hand_dependent(e: &Expr, b: &Bindings) -> bool {
    match e {
        Expr::And { all } => all.iter().any(|x| hand_dependent(x, b)),
        Expr::Or { any } => any.iter().any(|x| hand_dependent(x, b)),
        Expr::Not { expr } | Expr::Maybe { expr } | Expr::Neg { expr } => hand_dependent(expr, b),
        Expr::Cmp { lhs, rhs, .. } => hand_dependent(lhs, b) || hand_dependent(rhs, b),
        Expr::InRange { expr, lo, hi } => {
            hand_dependent(expr, b) || hand_dependent(lo, b) || hand_dependent(hi, b)
        }
        Expr::InSet { expr, .. } => hand_dependent(expr, b),
        Expr::Arith { lhs, rhs, .. } => hand_dependent(lhs, b) || hand_dependent(rhs, b),
        Expr::Shape { .. } => true,
        // The balance of power reads my own measure.
        Expr::Is { expr, .. } if is_power(expr) => true,
        // So does the competitive answer.
        Expr::Is { expr, .. } if is_compete(expr) => true,
        // And the game decision.
        Expr::Is { expr, .. } if is_game(expr) => true,
        Expr::Is { .. } | Expr::Asked { .. } | Expr::Answered { .. } => false,
        Expr::Int { .. } | Expr::Call { .. } => false,
        Expr::Path { path } => {
            let first = path[0].name.as_str();
            match first {
                // My own calls are public history: `me.opened` and
                // `me.named(x)` read the auction, not my hand, so a reader
                // can rule out a rule whose `when` they contradict.
                "me" => !path
                    .get(1)
                    .is_some_and(|s| matches!(s.name.as_str(), "opened" | "named")),
                // Every `we.` term that adds my own hand to partner's
                // range. One missing from this list is not an error: the
                // condition is judged with no hand, comes out false, and
                // the candidate vanishes silently.
                "we" => path.get(1).is_some_and(|s| {
                    matches!(
                        s.name.as_str(),
                        "hcp"
                            | "keycards"
                            | "keycards_high"
                            | "keycards_assume_high"
                            | "grand"
                            | "slam"
                            | "worth_yes"
                            | "worth_ask"
                            | "place"
                            | "worth_try"
                            | "points"
                            | "tp"
                            | "fit"
                            | "working_hcp"
                            | "control"
                            | "control_round"
                            | "uncontrolled"
                            | "quality"
                    )
                }),
                "partner" | "lho" | "rho" | "shown" | "they" => false,
                // `relay.controls` counts my own hand.
                "relay" => true,
                _ if path.len() > 1 => false,
                n => {
                    named(SELF_ATTRS, n)
                        || named(SELF_FUNCS, n)
                        || matches!(n, "slam_try" | "grand_try" | "strength" | "suit_strength")
                        || suit_index(n).is_some()
                        || matches!(b.get(n), Some(Val::Suit(_)))
                        // Bare `trump` in a comparison or a sum is my
                        // length in the agreed suit (`trump > partner.trump.min`).
                        || n == "trump"
                }
            }
        }
    }
}

/// Does `e` count a condition in arithmetic (`we.fit(x).min +
/// doubler_four(x)`)?
pub fn counts_conditions(e: &Expr) -> bool {
    let condition = |x: &Expr| {
        matches!(
            x,
            Expr::And { .. }
                | Expr::Or { .. }
                | Expr::Not { .. }
                | Expr::Maybe { .. }
                | Expr::Cmp { .. }
                | Expr::Is { .. }
                | Expr::InRange { .. }
                | Expr::InSet { .. }
        ) || matches!(x, Expr::Path { path } if path.iter().any(|s| matches!(
            s.name.as_str(),
            "vul" | "favourable" | "unfavourable" | "imps" | "matchpoints" | "balanced"
                | "opening" | "game_reached" | "artificial_contract" | "captain" | "still_bidding" | "bid"
        )))
    };
    match e {
        Expr::Arith { lhs, rhs, .. } => {
            condition(lhs) || condition(rhs) || counts_conditions(lhs) || counts_conditions(rhs)
        }
        Expr::And { all } => all.iter().any(counts_conditions),
        Expr::Or { any } => any.iter().any(counts_conditions),
        Expr::Not { expr } | Expr::Maybe { expr } | Expr::Neg { expr } => counts_conditions(expr),
        Expr::Cmp { lhs, rhs, .. } => counts_conditions(lhs) || counts_conditions(rhs),
        Expr::InRange { expr, lo, hi } => {
            counts_conditions(expr) || counts_conditions(lo) || counts_conditions(hi)
        }
        _ => false,
    }
}

fn has_maybe(e: &Expr) -> bool {
    match e {
        Expr::Maybe { .. } => true,
        Expr::And { all } => all.iter().any(has_maybe),
        Expr::Or { any } => any.iter().any(has_maybe),
        Expr::Not { expr } | Expr::Neg { expr } => has_maybe(expr),
        Expr::Cmp { lhs, rhs, .. } | Expr::Arith { lhs, rhs, .. } => {
            has_maybe(lhs) || has_maybe(rhs)
        }
        Expr::InRange { expr, lo, hi } => has_maybe(expr) || has_maybe(lo) || has_maybe(hi),
        Expr::InSet { expr, .. } | Expr::Is { expr, .. } => has_maybe(expr),
        Expr::Path { path } => path.iter().any(|s| s.args.iter().flatten().any(has_maybe)),
        _ => false,
    }
}

/// Does `e`, judged on a hand, read nothing but that hand, the bindings
/// and the module's parameters: no other seat, no auction or side state,
/// no board conditions? Its value on a hand is then the same at every
/// position (`descriptiveness_of` shares it). Conservative: a name or form
/// not known to be the hand's own counts as reading the position.
pub fn hand_only(e: &Expr, b: &Bindings, params: &Params) -> bool {
    let rec = |x: &Expr| hand_only(x, b, params);
    // A bare name that `Ctx::name` resolves without the position.
    let pure_name = |n: &str| {
        b.contains_key(n)
            || params.contains_key(n)
            || suit_index(n).is_some()
            || n == "N"
            || n == "NT"
            || quality_level(n).is_some()
            || rank_value(n).is_some()
            // `good_hand`'s cut depends on the scoring and vulnerability.
            || (named(SELF_ATTRS, n) && n != "bare_suits" && n != "good_hand")
    };
    match e {
        Expr::And { all } => all.iter().all(rec),
        Expr::Or { any } => any.iter().all(rec),
        Expr::Not { expr } | Expr::Neg { expr } => rec(expr),
        Expr::Cmp { lhs, rhs, .. } | Expr::Arith { lhs, rhs, .. } => rec(lhs) && rec(rhs),
        Expr::InRange { expr, lo, hi } => rec(expr) && rec(lo) && rec(hi),
        Expr::InSet { expr, .. } => rec(expr),
        Expr::Is { expr, what, .. } => {
            rec(expr) && (matches!(what.as_str(), "suit" | "notrump" | "none") || pure_name(what))
        }
        Expr::Shape { .. } | Expr::Int { .. } => true,
        Expr::Path { path } => {
            let [seg] = path.as_slice() else {
                return false;
            };
            match &seg.args {
                None => pure_name(&seg.name),
                // A fitted count reads the hand and the side's tables.
                Some(args) if seg.name == "hand_quality" => fitted_arg(args).is_ok(),
                Some(args) => {
                    matches!(
                        seg.name.as_str(),
                        "tp" | "keycards" | "quality" | "top5" | "hcp_in" | "stop" | "has"
                    ) && args.iter().all(rec)
                }
            }
        }
        Expr::Maybe { .. } | Expr::Asked { .. } | Expr::Answered { .. } | Expr::Call { .. } => {
            false
        }
    }
}

/// Does `e` refer to the actor's own hand (so it must not be folded to a
/// constant from knowledge)?
fn mentions_self(e: &Expr, b: &Bindings, params: &Params) -> bool {
    match e {
        Expr::Path { path } => {
            let n = path[0].name.as_str();
            if path.len() == 1 && path[0].args.is_some() {
                return named(SELF_FUNCS, n);
            }
            if is_relay_answer(path) {
                return true;
            }
            path.len() == 1 && !params.contains_key(n) && !b.contains_key(n) && named(SELF_ATTRS, n)
        }
        Expr::Cmp { lhs, rhs, .. } => {
            // A suit or suit variable in a comparison is a length.
            let suitish = |x: &Expr| match x {
                Expr::Path { path } if path.len() == 1 && path[0].args.is_none() => {
                    suit_index(&path[0].name).is_some()
                        || matches!(b.get(&path[0].name), Some(Val::Suit(_)))
                        || (path[0].name == "trump" && !b.contains_key("trump"))
                }
                _ => false,
            };
            suitish(lhs)
                || suitish(rhs)
                || mentions_self(lhs, b, params)
                || mentions_self(rhs, b, params)
        }
        Expr::Arith { lhs, rhs, .. } => {
            mentions_self(lhs, b, params) || mentions_self(rhs, b, params)
        }
        Expr::Neg { expr } | Expr::Not { expr } => mentions_self(expr, b, params),
        Expr::Shape { .. } => true,
        _ => false,
    }
}

/// A suit or strain as a strain, for `is` comparisons.
fn strain_value(v: &Val) -> Option<Strain> {
    match v {
        Val::Suit(s) => Some(strain_of_suit(*s)),
        Val::Strain(s) => Some(*s),
        _ => None,
    }
}

/// A card's text as a bid ("2♥", "2H", "3NT"), for comparing a call with
/// a card field such as `doubles.support.through`.
fn bid_of_text(s: &str) -> Option<Call> {
    let t: String = s
        .trim()
        .chars()
        .map(|c| match c {
            '♠' => 'S',
            '♥' => 'H',
            '♦' => 'D',
            '♣' => 'C',
            c => c,
        })
        .collect();
    Call::from_pbn(&t).filter(|c| matches!(c, Call::Bid { .. }))
}

/// A bid's place in the bidding order (1♣ lowest, 7NT highest).
fn bid_rank(c: &Call) -> Option<i32> {
    match c {
        Call::Bid { level, strain } => {
            let s = match strain {
                Strain::Clubs => 0,
                Strain::Diamonds => 1,
                Strain::Hearts => 2,
                Strain::Spades => 3,
                Strain::NoTrump => 4,
            };
            Some(*level as i32 * 5 + s)
        }
        _ => None,
    }
}

/// `a op b` over ranges: true when every pair of values satisfies it,
/// false when none does.
fn compare_ranges(op: CmpOp, a: Range, b: Range) -> Tri {
    match op {
        CmpOp::Ge => cmp3(a.lo >= b.hi, a.hi < b.lo),
        CmpOp::Gt => cmp3(a.lo > b.hi, a.hi <= b.lo),
        CmpOp::Le => cmp3(a.hi <= b.lo, a.lo > b.hi),
        CmpOp::Lt => cmp3(a.hi < b.lo, a.lo >= b.hi),
        CmpOp::Eq => cmp3(a.as_point().is_some() && a == b, a.hi < b.lo || a.lo > b.hi),
        CmpOp::Ne => cmp3(a.hi < b.lo || a.lo > b.hi, a.as_point().is_some() && a == b),
    }
}

/// What a fitted count of another seat, or of mine read from my calls,
/// may be: anything (a margin in hundredths).
const FITTED_SPAN: i32 = 100_000;

/// The table name of `hand_quality(<table>)`: one plain name, not a suit
/// or suit variable.
fn fitted_arg(args: &[Expr]) -> R<&str> {
    match args {
        [Expr::Path { path }]
            if path.len() == 1
                && path[0].args.is_none()
                && suit_index(&path[0].name).is_none()
                && !is_variable(&path[0].name) =>
        {
            Ok(path[0].name.as_str())
        }
        _ => Err(
            "hand_quality(table): one table name, as in `hand_quality(nt_invite_mp) >= 0`".into(),
        ),
    }
}

fn cmp3(known_true: bool, known_false: bool) -> Tri {
    if known_true {
        Tri::True
    } else if known_false {
        Tri::False
    } else {
        Tri::Unknown
    }
}

fn exact_attr(f: &Facts, n: &str, v: Valuation) -> Val {
    match n {
        "hcp" => Val::Num(Range::point(f.hcp)),
        "tens" => Val::Num(Range::point(f.tens)),
        // Whole points: 9¾ counts as 9.
        "points" => Val::Num(Range::point(f.points_q(v).div_euclid(4))),
        "suit_points" => Val::Num(Range::point(f.suit_points_q(v).div_euclid(4))),
        "balanced" => Val::Bool(Tri::from_bool(f.balanced)),
        "semibalanced" => Val::Bool(Tri::from_bool(f.dist[3] >= 2 && f.dist[0] <= 6)),
        "shortest" => Val::Num(Range::point(f.dist[3])),
        "longest" => Val::Num(Range::point(f.dist[0])),
        "second_longest" => Val::Num(Range::point(f.second_longest())),
        "length_points" => Val::Num(Range::point(f.length_points())),
        "controls" => Val::Num(Range::point(f.controls())),
        "losers" => Val::Num(Range::point(f.losers())),
        "quick_tricks" => Val::Num(Range::point(f.quick_trick_halves().div_euclid(2))),
        _ => unreachable!(),
    }
}

/// The round of a hand's best control in suit `s`: 1 an ace or void, 2 a
/// king or singleton, 3 a queen or doubleton, 4 none.
fn hand_round(f: &Facts, s: usize) -> i32 {
    let len = f.len[s];
    if f.has(s, ACE) || len == 0 {
        1
    } else if f.has(s, KING) || len == 1 {
        2
    } else if f.has(s, QUEEN) || len == 2 {
        3
    } else {
        4
    }
}

fn plain(name: &str) -> Segment {
    Segment {
        name: name.into(),
        args: None,
    }
}

/// The expression of a `{...}` placeholder in an explanation (rule
/// language 11), parsed once per text; `None` when it does not parse.
pub(crate) fn placeholder_expr(text: &str) -> Option<Expr> {
    thread_local! {
        static CACHE: RefCell<HashMap<String, Option<Expr>>> = RefCell::new(HashMap::new());
    }
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(e) = c.get(text) {
            return e.clone();
        }
        let e = bidspec::expr::parse_str(text).ok();
        if c.len() > 4096 {
            c.clear();
        }
        c.insert(text.to_string(), e.clone());
        e
    })
}

pub fn path_expr(name: &str) -> Expr {
    Expr::Path {
        path: vec![plain(name)],
    }
}

/// Constant true (`And []`) or false (`Or []`).
/// `hcp <= n`, as a constraint for the knowledge store.
pub fn hcp_at_most(n: i32) -> Expr {
    Expr::Cmp {
        cmp: CmpOp::Le,
        lhs: Box::new(path_expr("hcp")),
        rhs: Box::new(Expr::Int { value: n as i64 }),
    }
}

/// `S<=n`: at most `n` cards in suit `s` (C D H S).
pub fn length_at_most(s: usize, n: i32) -> Expr {
    Expr::Cmp {
        cmp: CmpOp::Le,
        lhs: Box::new(path_expr(SUITS[s])),
        rhs: Box::new(Expr::Int { value: n as i64 }),
    }
}

/// Fold the constants `resolve` leaves: a conjunction with a false part is
/// false and its true parts go; a disjunction with a true branch is true
/// and its false branches go; a negated constant flips.
pub fn simplify(e: Expr) -> Expr {
    let is = |e: &Expr, v: bool| match e {
        Expr::And { all } => v && all.is_empty(),
        Expr::Or { any } => !v && any.is_empty(),
        _ => false,
    };
    match e {
        Expr::And { all } => {
            let all: Vec<Expr> = all.into_iter().map(simplify).collect();
            if all.iter().any(|x| is(x, false)) {
                return konst(false);
            }
            let mut all: Vec<Expr> = all.into_iter().filter(|x| !is(x, true)).collect();
            if all.len() == 1 {
                all.pop().unwrap()
            } else {
                Expr::And { all }
            }
        }
        Expr::Or { any } => {
            let any: Vec<Expr> = any.into_iter().map(simplify).collect();
            if any.iter().any(|x| is(x, true)) {
                return konst(true);
            }
            let mut any: Vec<Expr> = any.into_iter().filter(|x| !is(x, false)).collect();
            if any.len() == 1 {
                any.pop().unwrap()
            } else {
                Expr::Or { any }
            }
        }
        Expr::Not { expr } => {
            let inner = simplify(*expr);
            if is(&inner, true) {
                konst(false)
            } else if is(&inner, false) {
                konst(true)
            } else {
                Expr::Not {
                    expr: Box::new(inner),
                }
            }
        }
        e => e,
    }
}

pub fn konst(b: bool) -> Expr {
    if b {
        Expr::And { all: vec![] }
    } else {
        Expr::Or { any: vec![] }
    }
}

// ── Checking names before anything runs ─────────────────────────────
//
// The evaluator reports an unknown name only when a rule is tried, and a
// failed `when` just rules the candidate out, so a misspelt term (or a
// term an older engine does not have) silently switched rules off.
// `check_terms` walks every condition at load time instead. The lists
// below are what `name`, `self_func`, `knowledge_attr`, `we_attr` and
// `they_attr` accept; `terms_match_the_evaluator` keeps them in step.

/// Bare state names (`name`).
/// Bare state names (`name`).
const STATE_TERMS: &[Term] = &[
    t("opening", "no one has bid yet"),
    t(
        "last",
        "my own last call (`me.last`); compare with a call: `me.last=1N`",
    ),
    t("passed_hand", "I have called, and only passed"),
    t(
        "bids",
        "how many bids I have made, not counting passes and doubles (`me.bids`)",
    ),
    t(
        "has_bid",
        "I have made a bid, not only passes or doubles (`me.has_bid`)",
    ),
    t("seat", "my seat from the dealer, 1 to 4"),
    t(
        "game_points",
        "the combined total points of game at this scoring and my side's vulnerability (tuning `valuation.game_points.*`, 25 unless a profile moves it); the strength bands use it",
    ),
    t(
        "invite_points",
        "the combined total points from which a hand invites game rather than signing off, at this scoring and my side's vulnerability (tuning `valuation.invite_points.*`, 25 unless a profile moves it)",
    ),
    t("vul", "my side is vulnerable"),
    t(
        "game_reached",
        "our side's last bid is game or higher and it is our contract",
    ),
    t(
        "pass_forcing",
        "my pass would be forcing (docs/phase-b/we-compete.md §5.1): RHO's bid holds the contract, partner has not called over it, and we are in a game force, or the shown power is ours and they bid at the three level or higher over our part score, or they bid over our game and the shown power is not theirs; a pass rule here may `sets forcing=round` (a forcing pass), and survives a game force"),
    t(
        "artificial_contract",
        "our side made the auction's last bid, a rule marks it artificial, and it answered no question of partner's (relay completions and keycard answers are left out): passing it out plays a contract nobody chose",
    ),
    t("imps", "IMPs or other total-point scoring"),
    t("matchpoints", "matchpoints or board-a-match"),
    t("favourable", "we are not vulnerable and they are"),
    t("unfavourable", "we are vulnerable and they are not"),
    t(
        "captain",
        "I place the contract: partner's shown points span 4 or fewer (12-15) and mine more, or partner has answered my question; read afresh at each call (the auction's captaincy, set once, is `we.captain`)",
    ),
    t("trump", "`we.trump`"),
    t(
        "slam_try",
        "judgment hook: slam is worth trying (placeholder: combined HCP >= 31)",
    ),
    t(
        "grand_try",
        "judgment hook: grand slam is worth trying (placeholder: combined HCP >= 35)",
    ),
];
/// Functions of my own hand or position (`self_func`), besides SELF_FUNCS.
/// Functions of my own position (`self_func`), besides SELF_FUNCS.
const POSITION_FUNCS: &[Term] = &[
    f(
        "denied",
        "(x)",
        "in the control-bid dialogue I skipped x (`me.denied(x)`)",
    ),
    f(
        "cued",
        "(x)",
        "in the control-bid dialogue I have shown a control in x",
    ),
    f(
        "under_game",
        "(x)",
        "the cheapest bid in x is below game in our agreed suit (3NT if none)",
    ),
    f(
        "cheapest_rank",
        "(x)",
        "the cheapest bid in x as level x 5 + C0 D1 H2 S3 (`prefer 0 - cheapest_rank(x)`)",
    ),
    f(
        "seat_vul",
        "(p)",
        "the card text in param p covers my seat and vulnerability: `NV` (`Not Vul`), `Vul`, `1st/2nd`, `3rd-4th`, both in one clause (`NV 1st/2nd`), clauses joined by `or` or `;`; unset or unreadable text covers nothing",
    ),
];

/// Does a card's seat / vulnerability text cover `seat` (1 to 4 from the
/// dealer) at this vulnerability? As players fill the seat/vul box of a
/// 1NT range: `Vul`, `NV` (`Not Vul`, `Non-vul`, `white`), `1st/2nd`,
/// `3rd/4th`, `1-3`, both kinds in one clause (`NV 1st/2nd`: all must
/// hold), clauses joined by `or` or `;` (any may hold). `any`, `all`,
/// `both` lift the vulnerability condition. A clause with nothing
/// recognisable covers nothing, so text we cannot read never changes
/// the range.
pub fn seat_vul_covers(text: &str, seat: i32, vul: bool) -> bool {
    let lower = text.to_ascii_lowercase().replace(" or ", ";");
    lower.split(';').any(|clause| {
        // Words, with a dash kept as its own token (`1st-3rd`, `non-vul`).
        let spaced = clause.replace('-', " - ");
        let tokens: Vec<&str> = spaced
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .filter(|t| !t.is_empty())
            .collect();
        let seat_of = |t: &str| -> Option<i32> {
            match t {
                "first" => return Some(1),
                "second" => return Some(2),
                "third" => return Some(3),
                "fourth" => return Some(4),
                _ => {}
            }
            let split = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len());
            let (digits, rest) = t.split_at(split);
            let n: i32 = digits.parse().ok()?;
            ((1..=4).contains(&n) && matches!(rest, "" | "st" | "nd" | "rd" | "th")).then_some(n)
        };
        let (mut nv, mut v, mut any_vul) = (false, false, false);
        let mut seats = [false; 5];
        let (mut last_seat, mut dash, mut negated) = (None::<i32>, false, false);
        for &t in &tokens {
            if t == "-" {
                dash = last_seat.is_some();
                continue;
            }
            if matches!(t, "not" | "non" | "none") {
                negated = true;
                continue;
            }
            if t.starts_with("vul") || t == "v" || t == "red" {
                if negated {
                    nv = true;
                } else {
                    v = true;
                }
            } else if matches!(t, "nv" | "nonvul" | "nonvulnerable" | "white") {
                nv = true;
            } else if matches!(t, "any" | "all" | "both" | "either") {
                any_vul = true;
            } else if let Some(n) = seat_of(t) {
                match (dash, last_seat) {
                    (true, Some(from)) if from <= n => {
                        (from..=n).for_each(|s| seats[s as usize] = true)
                    }
                    _ => seats[n as usize] = true,
                }
                last_seat = Some(n);
            }
            negated = false;
            dash = false;
        }
        let any_seat = !seats.iter().any(|s| *s);
        if any_seat && !nv && !v && !any_vul {
            return false; // nothing we can read
        }
        let vul_ok = any_vul || nv == v || (vul && v) || (!vul && nv);
        let seat_ok = any_seat || seats.get(seat as usize).copied().unwrap_or(false);
        vul_ok && seat_ok
    })
}
/// What `partner.`, `lho.`, `rho.` and `shown.` take (`knowledge_attr`),
/// besides suits and variables. Values are ranges: a comparison
/// holds when it is known (`maybe` for "not ruled out").
const SEAT_ATTRS: &[Term] = &[
    t("hcp", "HCP shown"),
    t(
        "likely_hcp",
        "HCP shown, at its likely ends: 5% cut from each end of the hands the calls allow, the floor and top the strength bands read (after 1D-1S-2C-2H, fourth suit forcing on 13 total points: 11-18 where `hcp` is 7-30); the shown range without a sample",
    ),
    t(
        "working_hcp",
        "HCP shown, less what may be wasted opposite a shortness that seat's partner has shown",
    ),
    t(
        "wasted_hcp",
        "what of the HCP shown may be wasted opposite a shortness that seat's partner has shown",
    ),
    t("tens", "tens (never tracked: 0..4)"),
    t("hand_quality", "not tracked: -1000..1000"),
    t("good_hand", "not tracked: unknown"),
    t(
        "points",
        "total points shown (HCP when no call showed points)",
    ),
    t("suit_points", "suit points shown"),
    t("balanced", "shown balanced"),
    t("shortest", "length of the shortest suit, as far as shown"),
    t("longest", "length of the longest suit, as far as shown"),
    t(
        "second_longest",
        "length of the second-longest suit, as far as shown",
    ),
    t("length_points", "cards beyond four, as far as shown"),
    t(
        "last",
        "that seat's last call (`partner.last=3N`, `=P`, `=X`, `=XX`)",
    ),
    t("opened", "that seat made the opening bid (`me.opened`: I did)"),
    t("bids", "how many bids that seat has made"),
    t(
        "has_bid",
        "that seat has made a bid, not only passes or doubles",
    ),
    t(
        "jumped",
        "that seat's last bid was at least a level above the cheapest in its strain",
    ),
    t(
        "unread",
        "no rule read that seat's last call: our system gives it no meaning",
    ),
    t(
        "last_artificial",
        "that seat's last call is a bid that is not natural: the rule that read it marks it artificial or alerts it, it is a side suit under the game in the suit its side agreed (a cue bid, a try: 4D or 4H with clubs agreed), or the opponents announced it as artificial (a cue bid, an ask, a keycard answer); an answer to partner's question or an ask only when so marked (`rho.last_artificial`)",
    ),
    f(
        "denied",
        "(x)",
        "in the control-bid dialogue that seat skipped x",
    ),
    f(
        "cued",
        "(x)",
        "in the control-bid dialogue that seat has shown a control in x",
    ),
    f(
        "bypassed",
        "(x[, call])",
        "that seat's last bid went past an available bid in x (above `call` when given)",
    ),
    f(
        "named",
        "(x)",
        "that seat has made a natural bid in x (a suit or N) at any point; calls a rule marks artificial do not count (`me.named(x)`: I have)",
    ),
    f(
        "has",
        "(rank, x)",
        "A, K, Q or J in x as the calls show it (an answer to an ask, a quality), less my own cards; T unknown",
    ),
    f("stop", "(x)", "not tracked: unknown"),
    t("semibalanced", "not tracked: unknown"),
    f(
        "tp",
        "(x)",
        "support points with x as trump, when a raise showed them; else HCP",
    ),
    f(
        "keycards",
        "(x)",
        "aces plus the king of x as shown (\"1 or 4\" reads 1-4 publicly, exact once my own keycards are out)",
    ),
    t("controls", "ace 2, king 1, as the honours shown allow"),
    t(
        "losers",
        "losing-trick count: what that seat's honours and lengths allow, at its likely ends (5% cut from each end of the hands its calls allow); my own while my call is read: 0..40",
    ),
    f(
        "control",
        "(x)",
        "a second-round control in x or better, as the calls show it: an ace, a king, a singleton or void, or a control bid in x",
    ),
    f(
        "first_control",
        "(x)",
        "a first-round control in x (an ace or void) as the calls show it; a control bid that skipped x denies it",
    ),
    f(
        "control_round",
        "(x)",
        "the round of the best control in x as the calls show it, 1..4: 1 ace or void, 2 king or singleton, 3 queen or doubleton, 4 none; a range while open (\"ace or void\" is 1 with the ace unknown); `control(x)` is `<= 2`, `first_control(x)` is `= 1`",
    ),
    t("quick_tricks", "not tracked: 0..40"),
    t("bare_suits", "not tracked: 0..4"),
    f("bare", "(x)", "not tracked: unknown"),
    t("trump", "length in our agreed suit (`partner.trump.min`)"),
    f("quality", "(x)", "A, K, Q in x as the honours shown allow"),
    f("top5", "(x)", "not tracked: 0..40"),
    f("hcp_in", "(x)", "not tracked: 0..40"),
];
/// `we.`: our partnership, my hand and partner's range together.
const WE_ATTRS: &[Term] = &[
    t(
        "trump",
        "the agreed strain (`is suit`, `is notrump`, `is none`), usable as a suit",
    ),
    t("forcing", "`none`, `round` or `game`"),
    f(
        "named",
        "(x)",
        "either of us has made a natural bid in x (a suit or N) at any point; artificial calls do not count",
    ),
    t("gf", "we are in a game force (`we.forcing = game`)"),
    t(
        "captain",
        "who places the contract, compared with `is`: `we.captain is me` when partner was the first of us to limit his hand, `is partner` when I was, `is uncertain` while neither has (Rick 2026-12-14). A call limits its bidder when it is a pass he was free to make (a passed hand), a sign-off (its rule `sets ask=signoff`), a preempt or responder's splinter (`sets limit=preempt`, `limit=splinter`), or leaves his HCP or total points at their likely ends, or his support points in our suit, within about four points (high less low at most 4: 15-17, 6-9, 10-12, a minimum rebid; not a forcing 1NT's 6-12); set once, at that call",
    ),
    t(
        "systems_on",
        "partner's last call is the notrump where our notrump system came on (`systems on`): I am answering it",
    ),
    t(
        "hcp",
        "my HCP plus partner's range: `hcp + partner.hcp` (`.min`, `.max` are partner's ends)",
    ),
    t(
        "points",
        "my points plus partner's range: `points + partner.points`",
    ),
    t(
        "working_hcp",
        "my working HCP plus partner's: `working_hcp + partner.working_hcp` (his HCP shown while I have shown no shortness)",
    ),
    f(
        "fit",
        "(x)",
        "my length in x plus partner's range: `x + partner.x`; `.min` is the known fit",
    ),
    f(
        "tp",
        "(x)",
        "my support points with x as trump plus partner's: `tp(x) + partner.tp(x)`",
    ),
    f(
        "keycards",
        "(x)",
        "my keycards plus partner's answer, within the deck's five",
    ),
    f(
        "keycards_high",
        "(x)",
        "the odds, in percent, that partner holds the higher of the keycard counts his answer and the deck leave (\"1 or 4\" facing my 1: 1 or 4), from the combined HCP range and my own keycards (a table of random solved deals with an eight-card trump fit, the pack's keycards-fit.txt); 100 when one count is left, unknown without the hand",
    ),
    f(
        "keycards_assume_high",
        "(x, style)",
        "bid six now on the higher keycard count rather than sign off in five and let partner correct: the odds of `we.keycards_high` reach L / (L + (1 - c) G) of six over five at this scoring and vulnerability, `c` the chance partner corrects a wrong stop from the card's style (`always`, `never`, `unless_strong`; true is unless_strong, false never) and the teller's shown HCP floor; unknown without the hand",
    ),
    f(
        "slam",
        "(x)",
        "layer 1: the chance, percent, of twelve tricks with x trumps, from a table of double-dummy counts (the pack's slam-odds) over what partner may hold: his length, declarer and support points ranges, and the keycards once answered; unknown without the hand",
    ),
    f(
        "grand",
        "(x)",
        "layer 1: the chance, percent, of thirteen tricks with x trumps (as `we.slam`; the trump queen is a key of the table)",
    ),
    f(
        "worth_yes",
        "(level, x, c)",
        "layer 2: a small slam (level 6) or grand (7) in x is worth bidding now: its chance reaches L / (L + (1 - c) G) of the scoring, vulnerability and `c`, the percent chance partner corrects a wrong stop (tuning `slam.worth = menu`: the menu's best contract over the trick distribution, against the other table's, failing slams doubled with the yardstick's p, is the level or higher)",
    ),
    f(
        "worth_ask",
        "(level, x, c)",
        "layer 2: not worth bidding blind, but worth asking for keycards: it pays on the answers that keep it (`slam.worth = menu`: each class of keycards missing playing what the rules bid after the answer, valued over the trick distribution, beats the best now). With a word first (rule language 12), `we.worth_ask(word[, call[, trump[, stepped over...]]][, !taken...])`: asking partner the question `word` (a `sets relay=` word of the module's relay scheme, or an answer list of the pack) is worth more than the best contract now (`we.place`): every answer is the call it is, and is worth the best contract still open after it. `call` is the ask (left out, the next relay step); one question of look-ahead; unknown as `we.place`",
    ),
    f(
        "place",
        "(call[, !taken...])",
        "rule language 12: of the contracts I can still play (game and above, in notrump and in suits of seven cards together), the one `call` leaves us in has the best expected score: counted on 200 deals of partner's hand as his calls leave it, every strain on the same deals, at this scoring and vulnerability, a failing slam doubled with the yardstick's p. `P` is our last bid. True for one call only. The relay's next step, and each call written `!4N` (it means something else here), is no placement; seven only with every keycard and the trump queen ours for certain. A hand term: unknown to a reader, and when partner's lengths are not exact or too few hands fit (docs/PRIMITIVES.md 5.6)",
    ),
    f(
        "worth_try",
        "(level, x, c)",
        "layer 2: worth bidding only with partner at the top of what he has shown (an invitation, a control bid)",
    ),
    f(
        "control",
        "(x)",
        "a second-round control in x between us: mine (A, K, a singleton or void) or partner's (`partner.control(x)`)",
    ),
    f(
        "uncontrolled",
        "([round])",
        "how many side suits (all four with no suit agreed) neither of us controls, as a range: slam is off with one. With a round (`we.uncontrolled(1)`) the suits without a control of that round or better: 1 is the grand gate (first-round controls); no round is 2",
    ),
    f(
        "control_round",
        "(x)",
        "the round of our best control in x, 1..4 (see `partner.control_round`): mine exactly, partner's as the calls show it, the better of the two",
    ),
    f(
        "quality",
        "(x)",
        "how many of A, K, Q in x we hold together: mine and partner's shown range, limited by the deck (`we.quality(t) = 3` is a solid trump suit)",
    ),
    t("losers", "my losing-trick count plus partner's (`partner.losers`)"),
    f(
        "compete",
        "(x)",
        "the competitive answer (docs/phase-b/we-compete.md), compared with `is`: `we.compete(x) is act` in our strain x (or `stop`, `double`, `defer`), bare `we.compete is act` for some strain; from the trick model (the Law's total split by power, `tuning.compete.*`), my HCP and my lengths in x and their suit, partner's shown ranges, vulnerability and scoring; false where their contract is not a suit bid; `defer` only where my pass is forcing",
    ),
    f(
        "game",
        "(x[, at[, at_try[, measure]]])",
        "the game decision in strain x (a suit or N), compared with `is`: `we.game(x) is bid` (or `try`, `stop`). The `cuts` model, today's arithmetic: bid when my count plus partner at `at` reaches `game_points`, try when my count plus partner at `at_try` reaches `invite_points`, stop otherwise. My count is `measure` if given, else by role: points in N; in a suit HCP plus length when I hold more cards than partner has shown, else `tp(x)`. Partner is read in his role's measure (HCP opposite N; support points when I am the long hand; declarer points when he is). Anchors are words: `likely` his likely floor (default for `at`), `floor` his honest floor, `mid` the middle of his likely range, `top` his likely top (default for `at_try`), or a card parameter (a nominal floor, never below his honest one); hand-dependent",
    ),
];
/// `relay.`: the KK relay's counts (docs/kk-relay-design.md).
const RELAY_ATTRS: &[Term] = &[
    t(
        "controls",
        "my count as the convention's relay scheme counts it (rule language 11: the scheme file of the module's convention; its `[count]` weights); `controls` stays as it was. For a seat whose hand I do not see, what its honours allow, with the lengths its calls settled. No value in a module whose convention has no scheme",
    ),
    t(
        "answer",
        "the step my hand gives to partner's pending relay ask (a count ask or a walk ask of the convention's relay scheme), capped at the scheme's last bid (its `[flow]` last bid): a function of my cards, my shown exact pattern and the public state (`sets relay=`); a hand term, and no value (the condition is false) when no relay ask is pending or my pattern is not exact. Partner reads `shows relay.answer = n` by keeping the honour holdings that give n",
    ),
    f(
        "room",
        "(call)",
        "`relay.room(4{trump})`: after any answer partner can give to my next relay (the cheapest call above the last bid that is not a sign-off: the scheme's `[stepover]`, as `step(1 skip 3N long6)` reads it), `call` is still a call I can make that is not itself the relay: the answer is that call or a cheaper bid in its strain (I pass), or the call lies above the answer and is not the next relay (the Death Response, Ch. 14 pp. 226-227). False when some answer, over the holdings he may have less my cards, leaves no room; unknown when I do not see the hand (a reader never finds the rule impossible), his pattern is not exact or the call is unknown; a hand term",
    ),
    t(
        "ready",
        "the seat's four lengths are publicly exact, so the relay function can run (`relay.ready`, `partner.relay.ready`)",
    ),
    t(
        "counted",
        "`partner.relay.counted`: partner's count is settled for the walk asks, a single value or within the scheme's lump (a lump: the next relay is a walk ask, not a count ask)",
    ),
    t(
        "denial",
        "`partner.relay.denial`: a denial ask (or the queens shortcut) has been made in this relay, so the control ask is behind it",
    ),
    t(
        "more",
        "`partner.relay.more`: some holding partner may have can still say something to the next denial ask (true when all can, unknown when some can)",
    ),
    t(
        "next",
        "`partner.relay.next`: the range of steps partner may answer to the next relay ask over the holdings he may have (my cards removed), capped at 7♣ from the cheapest bid; `.max` is the worst answer",
    ),
];
/// `they.`: the opponents.
const THEY_ATTRS: &[Term] = &[
    t("bid", "the opponents have bid or doubled"),
    t("vul", "the opponents are vulnerable"),
    t("hcp", "LHO's and RHO's HCP ranges added"),
    f("fit", "(x)", "LHO's and RHO's lengths in x added"),
    t(
        "level",
        "the level of the opponents' last bid (none before they bid)",
    ),
    t(
        "strain",
        "the strain of the opponents' last bid, usable as a suit",
    ),
    t(
        "still_bidding",
        "one of the opponents' last calls is not a pass (or one has not called yet)",
    ),
    t(
        "game_reached",
        "the opponents' last bid is game or higher and it is their contract",
    ),
    t(
        "over_our_game",
        "their last bid holds the contract and was made over our bid of game or higher",
    ),
];
/// Other bare names (`name`).
const BARE_NAMES: &[Term] = &[
    t("N", "notrump, as a strain (`NT` too)"),
    t("NT", "notrump, as a strain"),
    t(
        "strength",
        "my total points as a band against partner's likely range (5% cut from each end of the hands his calls allow): `strength=invite`, `strength>=game`, `strength is game`; game from `valuation.game_points.*`, slam from `valuation.slam_points` (33)",
    ),
    t("suit_strength", "the same with suit points"),
    t(
        "power",
        "the balance of power: `power is ours` (our likely combined HCP, my own and partner's likely range, at least `valuation.power_majority`, 21), `power is theirs` (at most 40 less that), `power is even`; theirs narrowed by their shown floors and tops; `power(points)` with total points",
    ),
];
/// Names accepted by pattern rather than by list: documented here, checked
/// by `bare_name_ok` and `seat_attr_ok`.
const PATTERN_NAMES: &[Term] = &[
    t("S H D C", "a suit: its length in a comparison (`S>=5`), else the suit (`stop(S)`)"),
    t("M, m, x, y, z, t, ...", "suit variables, bound by a pattern (`after 1M (P)`) or a question; `M` a major, `m` a minor"),
    t("<param>", "a module `param`, the card value it names"),
    t(".min / .max", "the ends of a range: `partner.hcp.min`"),
];

/// Markdown reference of every name a condition may use, grouped as
/// `check_terms` reads them: what `rbb bid terms` prints, and what the
/// generated section of docs/CONTRACT.md holds.
pub fn terms_reference() -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let mut table = |title: &str, intro: &str, prefix: &str, list: &[Term]| {
        let _ = writeln!(out, "### {title}\n");
        if !intro.is_empty() {
            let _ = writeln!(out, "{intro}\n");
        }
        let _ = writeln!(out, "| Term | Meaning |\n|---|---|");
        for term in list {
            let _ = writeln!(
                out,
                "| `{prefix}{}{}` | {} |",
                term.name, term.args, term.meaning
            );
        }
        out.push('\n');
    };
    table(
        "My own hand",
        "Exact while I choose a call; what I have shown when my call is being \
         read. Bare or with `me.` (`me.hcp`). They may not appear in a \
         context's `when`.",
        "",
        SELF_ATTRS,
    );
    table(
        "Functions of my own hand",
        "Bare or with `me.`. `x` is a suit, a suit variable or `trump`.",
        "",
        SELF_FUNCS,
    );
    table(
        "Auction state",
        "Bare or with `me.`. Public, so fine in a context's `when`, except the \
         judgment hooks `slam_try` and `grand_try`.",
        "",
        STATE_TERMS,
    );
    table(
        "My position in the auction",
        "Bare or with `me.`.",
        "",
        POSITION_FUNCS,
    );
    table(
        "Other seats",
        "With `partner.`, `lho.`, `rho.`, or `shown.` (what I have shown), \
         besides a suit or suit variable for its length (`partner.S`, \
         `partner.M`). Values are ranges: a comparison holds when it is \
         known; `maybe` asks whether it is still possible.",
        "partner.",
        SEAT_ATTRS,
    );
    table("Our partnership", "", "we.", WE_ATTRS);
    table("The opponents", "", "they.", THEY_ATTRS);
    table("The relay", "", "relay.", RELAY_ATTRS);
    table("Other names", "", "", BARE_NAMES);
    table("Words", "Values compared with `=` or `is`.", "", SYMBOLS);
    table(
        "Names accepted by form",
        "Checked by shape rather than listed.",
        "",
        PATTERN_NAMES,
    );
    table(
        "State set by `sets`",
        "Not conditions: what a rule's `sets` clause may assign \
         (`sets forcing=game, trump=x`). Another name, or a value of another \
         form, refuses the load.",
        "sets ",
        crate::engine::SET_KEYS,
    );
    out.truncate(out.trim_end().len());
    out.push('\n');
    out
}

/// A suit variable (`x`, `M`, `t`, ...), bound by a pattern or a question.
pub(crate) fn is_variable(n: &str) -> bool {
    n == "M" || (n.len() == 1 && n.chars().all(|c| c.is_ascii_lowercase()))
}

fn bare_name_ok(n: &str, params: &[&str]) -> bool {
    is_variable(n)
        || params.contains(&n)
        || suit_index(n).is_some()
        || named(BARE_NAMES, n)
        || named(SELF_ATTRS, n)
        || named(STATE_TERMS, n)
        || named(SYMBOLS, n)
        // `maximum`, `minimum` without a measure (HCP).
        || matches!(n, "maximum" | "minimum")
}

fn seat_attr_ok(n: &str) -> bool {
    suit_index(n).is_some() || is_variable(n) || named(SEAT_ATTRS, n)
}

/// The arguments of `we.worth_ask(<word>, ...)`, the word first; `None` for
/// the keycard form, whose first argument is a level.
pub(crate) fn worth_ask_word(path: &[Segment]) -> Option<&[Expr]> {
    let [we, seg] = path else { return None };
    if we.name != "we" || we.args.is_some() || seg.name != "worth_ask" {
        return None;
    }
    let args = seg.args.as_deref()?;
    match args.first() {
        Some(Expr::Path { path }) if path.len() == 1 && path[0].args.is_none() => Some(args),
        _ => None,
    }
}

/// Does `e` use a term of rule language 12 (`we.place`, `we.worth_ask(<word>)`)?
fn language_12(e: &Expr) -> Option<&'static str> {
    match e {
        Expr::And { all: v } | Expr::Or { any: v } => v.iter().find_map(language_12),
        Expr::Not { expr } | Expr::Maybe { expr } | Expr::Neg { expr } => language_12(expr),
        Expr::Cmp { lhs, rhs, .. } | Expr::Arith { lhs, rhs, .. } => {
            language_12(lhs).or_else(|| language_12(rhs))
        }
        Expr::Path { path } if path.len() == 2 && path[0].name == "we" => {
            if path[1].name == "place" {
                Some("`we.place`")
            } else {
                worth_ask_word(path).map(|_| "`we.worth_ask` with a word")
            }
        }
        _ => None,
    }
}

/// The arguments of `we.place` (`skip` 0) and those of `we.worth_ask` after
/// its word (1): calls, calls written `!4N`, and for an ask its trump, the
/// second of them.
fn check_call_args(term: &str, args: &[Expr], skip: usize, params: &[&str], out: &mut Vec<String>) {
    let plain = args.iter().filter(|a| !matches!(a, Expr::Not { .. }));
    if skip == 0 && plain.clone().count() != 1 {
        out.push(format!(
            "`{term}` takes one call, then `!<call>` for each call that means something else"
        ));
    }
    for (i, a) in plain.enumerate() {
        if skip == 1 && i == 1 {
            check_expr(a, params, out);
        } else if !matches!(a, Expr::Call { .. }) {
            out.push(format!("`{term}`: `{a}` is not a call"));
        }
    }
    for a in args {
        if let Expr::Not { expr } = a {
            if !matches!(**expr, Expr::Call { .. }) {
                out.push(format!(
                    "`{term}`: `{a}` is not a call that means something else"
                ));
            }
        }
    }
}

fn check_path(path: &[Segment], params: &[&str], out: &mut Vec<String>) {
    let first = &path[0];
    let prefixed = path.len() > 1
        && matches!(
            first.name.as_str(),
            "partner" | "lho" | "rho" | "shown" | "me" | "we" | "they" | "relay"
        );
    let seat_relay = prefixed
        && path.len() > 2
        && path[1].name == "relay"
        && matches!(first.name.as_str(), "partner" | "lho" | "rho" | "shown");
    let (head, rest) = if seat_relay {
        let seg = &path[2];
        if !named(RELAY_ATTRS, &seg.name) {
            out.push(format!("unknown term `{}.relay.{}`", first.name, seg.name));
        }
        (seg, &path[3..])
    } else if prefixed {
        let seg = &path[1];
        let n = seg.name.as_str();
        let ok = match first.name.as_str() {
            "we" => named(WE_ATTRS, n),
            "they" => named(THEY_ATTRS, n),
            "relay" => named(RELAY_ATTRS, n),
            "me" => match &seg.args {
                Some(_) => n == "named" || named(SELF_FUNCS, n) || named(POSITION_FUNCS, n),
                None => n == "opened" || bare_name_ok(n, params),
            },
            _ => seat_attr_ok(n),
        };
        if !ok {
            out.push(format!("unknown term `{}.{n}`", first.name));
        }
        (seg, &path[2..])
    } else {
        let n = first.name.as_str();
        let ok = match &first.args {
            Some(_) => named(SELF_FUNCS, n) || named(POSITION_FUNCS, n),
            None => bare_name_ok(n, params),
        };
        if !ok {
            let what = if first.args.is_some() {
                "function"
            } else {
                "term"
            };
            out.push(format!("unknown {what} `{n}`"));
        }
        (first, &path[1..])
    };
    if head.name == "hand_quality" && head.args.is_some() {
        // The argument names a table, not a term.
        if let Err(e) = fitted_arg(head.args.as_deref().unwrap_or(&[])) {
            out.push(e);
        }
    } else if prefixed && first.name == "we" && head.name == "place" {
        check_call_args(
            "we.place",
            head.args.as_deref().unwrap_or(&[]),
            0,
            params,
            out,
        );
    } else if let Some(args) = worth_ask_word(path) {
        // The word names a scheme, not a term (`relay::check`).
        check_call_args("we.worth_ask", &args[1..], 1, params, out);
    } else if prefixed && first.name == "we" && head.name == "game" {
        // `we.game(x[, at[, at_try[, measure]]])`: the anchors are words
        // (or card parameters), the rest conditions' terms.
        let args = head.args.as_deref().unwrap_or(&[]);
        if !(1..=4).contains(&args.len()) {
            out.push("`we.game` takes a strain and up to three more: we.game(x[, at[, at_try[, measure]]])".into());
        }
        for (i, a) in args.iter().enumerate() {
            let word = match a {
                Expr::Path { path } if path.len() == 1 && path[0].args.is_none() => {
                    Some(path[0].name.as_str())
                }
                _ => None,
            };
            match (i, word) {
                (1 | 2, Some("likely" | "floor" | "mid" | "top")) => {}
                (1 | 2, Some(p)) if params.contains(&p) => {}
                (1 | 2, _) => out.push(format!(
                    "`we.game`: an anchor is likely, floor, mid, top or a card parameter, not `{a}`"
                )),
                _ => check_expr(a, params, out),
            }
        }
    } else {
        for a in head.args.iter().flatten() {
            check_expr(a, params, out);
        }
    }
    for seg in rest {
        if !matches!(seg.name.as_str(), "min" | "max") {
            out.push(format!("`.{}` is not `.min` or `.max`", seg.name));
        }
    }
}

fn check_expr(e: &Expr, params: &[&str], out: &mut Vec<String>) {
    match e {
        Expr::And { all } => all.iter().for_each(|x| check_expr(x, params, out)),
        Expr::Or { any } => any.iter().for_each(|x| check_expr(x, params, out)),
        Expr::Not { expr } | Expr::Maybe { expr } | Expr::Neg { expr } => {
            check_expr(expr, params, out)
        }
        Expr::InSet { expr, .. } | Expr::Is { expr, .. } => check_expr(expr, params, out),
        Expr::Cmp { lhs, rhs, .. } | Expr::Arith { lhs, rhs, .. } => {
            check_expr(lhs, params, out);
            check_expr(rhs, params, out);
        }
        Expr::InRange { expr, lo, hi } => {
            check_expr(expr, params, out);
            check_expr(lo, params, out);
            check_expr(hi, params, out);
        }
        Expr::Path { path } => check_path(path, params, out),
        // Question kinds are free names (`asked keycards(t)`), shapes and
        // calls are checked by the parser.
        Expr::Asked { .. }
        | Expr::Answered { .. }
        | Expr::Shape { .. }
        | Expr::Int { .. }
        | Expr::Call { .. } => {}
    }
}

/// Terms in `e` that depend on the chooser's own hand: my HCP, points,
/// shape, a suit or suit variable compared as a length, `me.hcp`, and
/// the `we.` sums that add my hand. A context's `when` is checked before
/// the hand is known, so such a term makes it never true.
fn hand_terms(e: &Expr, out: &mut Vec<String>) {
    let length = |x: &Expr, out: &mut Vec<String>| {
        if let Expr::Path { path } = x {
            if path.len() == 1 && path[0].args.is_none() {
                let n = path[0].name.as_str();
                if suit_index(n).is_some() || is_variable(n) {
                    out.push(format!("`{n}` (my length)"));
                }
            }
        }
    };
    match e {
        Expr::And { all } => all.iter().for_each(|x| hand_terms(x, out)),
        Expr::Or { any } => any.iter().for_each(|x| hand_terms(x, out)),
        Expr::Not { expr } | Expr::Maybe { expr } | Expr::Neg { expr } => hand_terms(expr, out),
        // A suit compared, or in arithmetic, is my length there.
        Expr::Cmp { lhs, rhs, .. } | Expr::Arith { lhs, rhs, .. } => {
            length(lhs, out);
            length(rhs, out);
            hand_terms(lhs, out);
            hand_terms(rhs, out);
        }
        Expr::InRange { expr, lo, hi } => {
            length(expr, out);
            hand_terms(expr, out);
            hand_terms(lo, out);
            hand_terms(hi, out);
        }
        Expr::InSet { expr, .. } => {
            length(expr, out);
            hand_terms(expr, out);
        }
        Expr::Shape { pattern } => out.push(format!("`shape {pattern}`")),
        Expr::Is { expr, .. } if is_game(expr) => out.push("`we.game`".into()),
        Expr::Path { path } => {
            let n = path[0].name.as_str();
            let self_term = |m: &str, args: bool| {
                if args {
                    named(SELF_FUNCS, m)
                } else {
                    named(SELF_ATTRS, m)
                        || matches!(m, "slam_try" | "grand_try" | "strength" | "suit_strength")
                }
            };
            match (n, path.get(1)) {
                ("relay", Some(seg)) if matches!(seg.name.as_str(), "answer" | "room") => {
                    out.push(format!("`relay.{}`", seg.name))
                }
                ("me", Some(seg)) if self_term(&seg.name, seg.args.is_some()) => {
                    out.push(format!("`me.{}`", seg.name))
                }
                ("we", Some(seg))
                    if matches!(
                        seg.name.as_str(),
                        "hcp"
                            | "keycards"
                            | "keycards_high"
                            | "keycards_assume_high"
                            | "grand"
                            | "slam"
                            | "worth_yes"
                            | "worth_ask"
                            | "place"
                            | "worth_try"
                            | "points"
                            | "tp"
                            | "fit"
                            | "working_hcp"
                            | "control"
                            | "control_round"
                            | "uncontrolled"
                            | "quality"
                    ) =>
                {
                    out.push(format!("`we.{}`", seg.name))
                }
                (_, None) if self_term(n, path[0].args.is_some()) => out.push(format!("`{n}`")),
                _ => {}
            }
        }
        Expr::Is { .. }
        | Expr::Asked { .. }
        | Expr::Answered { .. }
        | Expr::Int { .. }
        | Expr::Call { .. } => {}
    }
}

/// Every name in every condition (`when`, `shows`, `denies`, `prefer`)
/// is one the engine knows, and so is every `sets` state and value
/// (`check_sets`). Conditions are checked as the engine runs them, with
/// every definition inlined (`macros`); the definitions themselves are
/// checked too. Errors name the file and line.
pub fn check_terms(modules: &[bidspec::Module]) -> Vec<bidspec::Diagnostic> {
    check_terms_for(modules, crate::LANGUAGE_VERSION)
}

/// The `{...}` placeholders of an explanation text, as written between
/// the braces.
fn placeholders(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else {
            break;
        };
        out.push(&rest[open + 1..open + close]);
        rest = &rest[open + close + 1..];
    }
    out
}

/// A placeholder that is more than one name (an expression, `known(...)`):
/// what rule language 11 added.
fn is_expression_placeholder(p: &str) -> bool {
    !p.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// What is wrong with the placeholder `p` of a rule's text, if anything:
/// it parses and every name in it is a term (`known(x)` stands for
/// `partner.x`, which must be a number, or `honours`).
fn check_placeholder(p: &str, params: &[&str], defines: &crate::macros::Defines) -> Option<String> {
    let (what, text) = match p.strip_prefix("known(").and_then(|r| r.strip_suffix(')')) {
        Some(inner) if inner.trim() == "honours" => return None,
        Some(inner) => ("known", format!("partner.{}", inner.trim())),
        None => ("placeholder", p.to_string()),
    };
    let e = match placeholder_expr(&text) {
        Some(e) => e,
        None => return Some(format!("`{{{p}}}` is not an expression")),
    };
    let mut errors = Vec::new();
    let e = defines.expand(&e, &mut errors);
    let mut msgs = Vec::new();
    check_expr(&e, params, &mut msgs);
    errors.extend(msgs);
    if let Some(first) = errors.first() {
        return Some(format!("`{{{p}}}`: {first}"));
    }
    if what == "known" {
        // It must read as a number: try it on an empty position.
        let pos = Position::new(
            Direction::North,
            bridge_types::Vulnerability::None,
            bridge_types::ScoringMethod::Matchpoints,
        );
        let params = Params::default();
        let ctx = Ctx {
            pos: &pos,
            actor: Direction::North,
            hand: None,
            params: &params,
            valuation: Valuation::default(),
            private: None,
        };
        match ctx.eval(&e, &mut Bindings::default()) {
            Ok(Val::Num(_)) | Ok(Val::Nothing) => {}
            _ => return Some(format!("`{{{p}}}`: known() needs a number or `honours`")),
        }
    }
    None
}

/// [`check_terms`] for a rule set in rule language `language`: from 11 a
/// placeholder in an explanation or alert text may be an expression
/// (`known(...)`), checked like a condition; before it may not.
pub fn check_terms_for(modules: &[bidspec::Module], language: u32) -> Vec<bidspec::Diagnostic> {
    use crate::macros::{qualified, Auctions, Defines};
    let defines = Defines::new(modules);
    let auctions = Auctions::new(modules);
    // A definition's card parameters, as the rules that use it see them.
    let defined: Vec<String> = modules
        .iter()
        .filter(|m| !m.defines.is_empty() || !m.auctions.is_empty())
        .flat_map(|m| m.params.iter().map(|p| qualified(&m.name, &p.name)))
        .collect();
    fn walk(
        m: &bidspec::Module,
        c: &bidspec::ast::Context,
        params: &[&str],
        (defines, auctions): (&Defines, &Auctions),
        language: u32,
        out: &mut Vec<bidspec::Diagnostic>,
    ) {
        let diag = |line: usize, message: String| bidspec::Diagnostic {
            file: m.file.clone(),
            line,
            col: 0,
            message,
        };
        if let Some(alts) = &c.after {
            let mut errors = Vec::new();
            auctions.resolve(alts, defines, &mut errors);
            out.extend(errors.into_iter().map(|msg| diag(c.line, msg)));
        }
        let expand = |line: usize, e: &Expr, out: &mut Vec<bidspec::Diagnostic>| {
            let mut errors = Vec::new();
            let x = defines.expand(e, &mut errors);
            out.extend(errors.into_iter().map(|msg| diag(line, msg)));
            x
        };
        if let Some(w) = &c.when {
            let w = expand(c.line, w, out);
            let mut terms = Vec::new();
            hand_terms(&w, &mut terms);
            terms.dedup();
            if !terms.is_empty() {
                out.push(diag(
                    c.line,
                    format!(
                        "{} in a context's `when` depends on the hand: contexts are \
                         checked before the hand is known, so it is never true; move it \
                         to the rules' `when` or `shows`",
                        terms.join(", ")
                    ),
                ));
            }
            let mut msgs = Vec::new();
            check_expr(&w, params, &mut msgs);
            out.extend(msgs.into_iter().map(|msg| diag(c.line, msg)));
        }
        for r in &c.rules {
            for e in [&r.shows, &r.when, &r.denies, &r.prefer]
                .into_iter()
                .flatten()
            {
                let e = expand(r.line, e, out);
                let mut msgs = Vec::new();
                check_expr(&e, params, &mut msgs);
                if let (true, Some(t)) = (language < 12, language_12(&e)) {
                    msgs.push(format!(
                        "{t} needs rule language 12 (these rules are in {language})"
                    ));
                }
                out.extend(msgs.into_iter().map(|msg| diag(r.line, msg)));
            }
            // The texts: an expression placeholder is a language-11 form.
            let texts = std::iter::once(r.explanation.as_str()).chain(match &r.alert {
                Some(bidspec::ast::Alert::Alert { text: Some(t), .. })
                | Some(bidspec::ast::Alert::Announce { text: t }) => Some(t.as_str()),
                _ => None,
            });
            for p in texts
                .flat_map(placeholders)
                .filter(|p| is_expression_placeholder(p))
            {
                if language < 11 {
                    out.push(diag(
                        r.line,
                        format!("`{{{p}}}` needs rule language 11; the manifest says {language}"),
                    ));
                } else if let Some(msg) = check_placeholder(p, params, defines) {
                    out.push(diag(r.line, msg));
                }
            }
        }
        for inner in &c.contexts {
            walk(m, inner, params, (defines, auctions), language, out);
        }
    }
    let mut out = Vec::new();
    let mut seen: HashMap<&str, &str> = HashMap::new();
    let mut seen_auctions: HashMap<&str, &str> = HashMap::new();
    for m in modules {
        let mut params: Vec<&str> = m.params.iter().map(|p| p.name.as_str()).collect();
        params.extend(defined.iter().map(String::as_str));
        for d in &m.defines {
            let diag = |message: String| bidspec::Diagnostic {
                file: m.file.clone(),
                line: d.line,
                col: 0,
                message,
            };
            let n = d.name.as_str();
            if bare_name_ok(n, &[])
                || named(SELF_FUNCS, n)
                || named(POSITION_FUNCS, n)
                || named(BARE_NAMES, n)
            {
                out.push(diag(format!("`define {n}`: `{n}` is already a term")));
            }
            if let Some(first) = seen.insert(n, &m.file) {
                out.push(diag(format!("`{n}` is defined twice (first in {first})")));
            }
            let mut errors = Vec::new();
            let body = defines.expand(&d.body, &mut errors);
            let mut msgs = Vec::new();
            check_expr(&body, &params, &mut msgs);
            out.extend(
                errors
                    .into_iter()
                    .chain(msgs)
                    .map(|msg| diag(format!("`{n}`: {msg}"))),
            );
        }
        // Named auction patterns: defined once, every name they use
        // defined and not themselves, each line's condition public.
        for a in &m.auctions {
            let n = a.name.as_str();
            let diag = |line: usize, message: String| bidspec::Diagnostic {
                file: m.file.clone(),
                line,
                col: 0,
                message,
            };
            if let Some(first) = seen_auctions.insert(n, &m.file) {
                out.push(diag(
                    a.line,
                    format!("the auction pattern `{n}` is defined twice (first in {first})"),
                ));
            }
            let mut errors = Vec::new();
            let alts: Vec<Vec<bidspec::ast::PatternCall>> =
                a.alts.iter().map(|x| x.pattern.clone()).collect();
            auctions.resolve_def(n, &alts, &defines, &mut errors);
            errors.dedup();
            out.extend(errors.into_iter().map(|msg| diag(a.line, msg)));
            for alt in &a.alts {
                let Some(w) = &alt.when else { continue };
                let mut errors = Vec::new();
                let w = defines.expand(w, &mut errors);
                let mut msgs = Vec::new();
                check_expr(&w, &params, &mut msgs);
                let mut terms = Vec::new();
                hand_terms(&w, &mut terms);
                terms.dedup();
                if !terms.is_empty() {
                    msgs.push(format!(
                        "{} in an auction pattern's `when` depends on the hand: a pattern \
                         is matched before the hand is known",
                        terms.join(", ")
                    ));
                }
                out.extend(
                    errors
                        .into_iter()
                        .chain(msgs)
                        .map(|msg| diag(alt.line, format!("`{n}`: {msg}"))),
                );
            }
        }
        for c in &m.contexts {
            walk(m, c, &params, (&defines, &auctions), language, &mut out);
        }
        // A force is judged when a call is made, by anyone reading it: its
        // condition is public. `call` is the call being made.
        let mut fparams = params.clone();
        fparams.push("call");
        // `systems on` is public too, judged as the call is made.
        for s in &m.systems {
            let mut errors = Vec::new();
            let w = defines.expand(&s.when, &mut errors);
            let mut msgs = Vec::new();
            check_expr(&w, &fparams, &mut msgs);
            let mut terms = Vec::new();
            hand_terms(&w, &mut terms);
            terms.dedup();
            if !terms.is_empty() {
                msgs.push(format!(
                    "{} in `systems on` depends on the caller's hand: it is public, \
                     judged the same by everyone who reads the call",
                    terms.join(", ")
                ));
            }
            out.extend(
                errors
                    .into_iter()
                    .chain(msgs)
                    .map(|message| bidspec::Diagnostic {
                        file: m.file.clone(),
                        line: s.line,
                        col: 0,
                        message,
                    }),
            );
        }
        // `compete when` is public, judged on the auction for the seat to call.
        for c in &m.competes {
            let mut errors = Vec::new();
            let w = defines.expand(&c.when, &mut errors);
            let mut msgs = Vec::new();
            check_expr(&w, &params, &mut msgs);
            let mut terms = Vec::new();
            hand_terms(&w, &mut terms);
            terms.dedup();
            if !terms.is_empty() {
                msgs.push(format!(
                    "{} in `compete when` depends on the caller's hand: a scope is public, \
                     judged the same by everyone who reads the auction",
                    terms.join(", ")
                ));
            }
            out.extend(
                errors
                    .into_iter()
                    .chain(msgs)
                    .map(|message| bidspec::Diagnostic {
                        file: m.file.clone(),
                        line: c.line,
                        col: 0,
                        message,
                    }),
            );
        }
        for f in &m.forces {
            let diag = |message: String| bidspec::Diagnostic {
                file: m.file.clone(),
                line: f.line,
                col: 0,
                message,
            };
            if let Some(alts) = &f.after {
                let mut errors = Vec::new();
                auctions.resolve(alts, &defines, &mut errors);
                out.extend(errors.into_iter().map(diag));
            }
            let Some(w) = &f.when else { continue };
            let mut errors = Vec::new();
            let w = defines.expand(w, &mut errors);
            let mut msgs = Vec::new();
            check_expr(&w, &fparams, &mut msgs);
            let mut terms = Vec::new();
            hand_terms(&w, &mut terms);
            terms.dedup();
            if !terms.is_empty() {
                msgs.push(format!(
                    "{} in a `force` depends on the caller's hand: a force is public, \
                     judged the same by everyone who reads the call",
                    terms.join(", ")
                ));
            }
            out.extend(errors.into_iter().chain(msgs).map(diag));
        }
    }
    out.extend(crate::engine::check_sets(modules));
    out.extend(check_openings(modules));
    out
}

/// Every opening meaning a pattern names (`1C:strong_club`) is declared by
/// some module (`opening 1C = strong_club`, `standard opening 1C =
/// natural`) for that opening, and no opening has two standard meanings.
pub fn check_openings(modules: &[bidspec::Module]) -> Vec<bidspec::Diagnostic> {
    use bidspec::ast::{CallMeaning, CallSpec, Context, PatternCall, StrainSpec};
    let mut declared: HashMap<(u8, usize), Vec<String>> = HashMap::new();
    let mut standard: HashMap<(u8, usize), (String, String)> = HashMap::new();
    let mut out = Vec::new();
    for m in modules {
        for d in &m.openings {
            let key = (d.level, strain_index(strain_from_spec(d.strain)));
            declared.entry(key).or_default().push(d.meaning.clone());
            if d.standard {
                if let Some((other, file)) = standard.get(&key) {
                    if *other != d.meaning {
                        out.push(bidspec::Diagnostic {
                            file: m.file.clone(),
                            line: d.line,
                            col: 0,
                            message: format!(
                                "a second standard meaning for this opening: `{}` here, `{other}` in {file}",
                                d.meaning
                            ),
                        });
                    }
                } else {
                    standard.insert(key, (d.meaning.clone(), m.file.clone()));
                }
            }
        }
    }
    let check = |pc: &PatternCall, file: &str, line: usize, out: &mut Vec<bidspec::Diagnostic>| {
        let Some(CallMeaning::Named { name }) = &pc.meaning else {
            return;
        };
        let ok = match &pc.call {
            CallSpec::Bid {
                level,
                strain: StrainSpec::Lit(s),
            } => declared
                .get(&(*level, strain_index(strain_from_spec(*s))))
                .is_some_and(|v| v.contains(name)),
            // A variable (`1m:natural`): declared for some opening at that level.
            CallSpec::Bid { level, .. } => declared
                .iter()
                .any(|((l, _), v)| l == level && v.contains(name)),
            _ => false,
        };
        if !ok {
            out.push(bidspec::Diagnostic {
                file: file.to_string(),
                line,
                col: 0,
                message: format!(
                    "no module declares the meaning `{name}` for this opening (`opening <bid> = {name}`)"
                ),
            });
        }
    };
    fn walk(
        c: &Context,
        file: &str,
        check: &dyn Fn(&PatternCall, &str, usize, &mut Vec<bidspec::Diagnostic>),
        out: &mut Vec<bidspec::Diagnostic>,
    ) {
        for pc in c.after.iter().flatten().flatten() {
            check(pc, file, c.line, out);
        }
        for sub in &c.contexts {
            walk(sub, file, check, out);
        }
    }
    for m in modules {
        for c in &m.contexts {
            walk(c, &m.file, &check, &mut out);
        }
        for f in &m.forces {
            for pc in f.after.iter().flatten().flatten() {
                check(pc, &m.file, f.line, &mut out);
            }
        }
        for a in m.auctions.iter().flat_map(|a| &a.alts) {
            for pc in &a.pattern {
                check(pc, &m.file, a.line, &mut out);
            }
        }
    }
    out
}

#[cfg(test)]
mod term_tests {
    use super::*;
    use bridge_types::{ScoringMethod, Vulnerability};

    #[test]
    fn seat_vul_text() {
        let all = |t: &str| {
            let mut out = String::new();
            for vul in [false, true] {
                for seat in 1..=4 {
                    out.push(if seat_vul_covers(t, seat, vul) {
                        'x'
                    } else {
                        '.'
                    });
                }
                out.push(' ');
            }
            out.trim_end().to_string()
        };
        // Non-vulnerable seats 1-4, then vulnerable seats 1-4.
        assert_eq!(all("Vul"), ".... xxxx");
        assert_eq!(all("Not Vul"), "xxxx ....");
        assert_eq!(all("NV"), "xxxx ....");
        assert_eq!(all("non-vul"), "xxxx ....");
        assert_eq!(all("1st/2nd"), "xx.. xx..");
        assert_eq!(all("3rd/4th"), "..xx ..xx");
        assert_eq!(all("1st-3rd"), "xxx. xxx.");
        assert_eq!(all("NV 1st/2nd"), "xx.. ....");
        assert_eq!(all("NV or 3rd/4th"), "xxxx ..xx");
        assert_eq!(all("any"), "xxxx xxxx");
        assert_eq!(all(""), ".... ....");
        assert_eq!(all("see notes"), ".... ....");
    }

    fn when_of(expr: &str) -> Expr {
        let src = format!("module t \"t\"\nwhen {expr}\n  P  \"x\"\n");
        let m =
            bidspec::compile(&src, "t.bid", &bridge_card::Registry::parse("").unwrap()).unwrap();
        m.contexts[0].when.clone().unwrap()
    }

    fn errors(expr: &str) -> Vec<String> {
        let mut out = Vec::new();
        check_expr(&when_of(expr), &["style"], &mut out);
        out
    }

    #[test]
    fn bare_trump_in_a_comparison_is_my_own_length() {
        // Read for another seat, `trump > partner.trump.min` is about the
        // caller's hand: not public, so it cannot rule the call out.
        let b = Bindings::default();
        assert!(hand_dependent(&when_of("trump > partner.trump.min"), &b));
        assert!(hand_dependent(&when_of("S > partner.S.min"), &b));
        assert!(!hand_dependent(&when_of("partner.trump.min >= 3"), &b));
        assert!(!hand_dependent(&when_of("we.trump is suit"), &b));
    }

    /// Only a `shows` that reads nothing but the hand may share its
    /// descriptiveness across positions: anything that reads another
    /// seat, the auction, the side's state or the board must not.
    #[test]
    fn hand_only_reads_nothing_but_the_hand() {
        let mut b = Bindings::default();
        b.insert("x".into(), Val::Suit(1));
        let params = Params::from_iter([("min".to_string(), Val::Num(Range::point(10)))]);
        for e in [
            "H>=4, hcp+length_points=9..11",
            "balanced, hcp>=12, stop(x), (H<=3 | x is H)",
            "x>=5, quality(x)>=good, has(A, x)",
            "tp(x)>=10, shape 5-4-x-x, longest<=5",
            "hcp>=min",
        ] {
            assert!(hand_only(&when_of(e), &b, &params), "{e}");
        }
        for e in [
            "hcp>=31-partner.hcp.min",
            "vul, hcp>=10",
            "favourable",
            "imps",
            "strength=invite",
            "partner.opened",
            "maybe H>=4",
            "bare(x)",
            "bare_suits>=2",
            "safe_level(x)>=3",
            "trump>=4",
            "passed_hand",
            "seat=3",
            "asked",
        ] {
            assert!(!hand_only(&when_of(e), &b, &params), "{e}");
        }
    }

    #[test]
    fn card_text_reads_as_a_bid_and_bids_are_ordered() {
        let two_h = Call::Bid {
            level: 2,
            strain: Strain::Hearts,
        };
        assert_eq!(bid_of_text("2♥"), Some(two_h.clone()));
        assert_eq!(bid_of_text(" 2H "), Some(two_h.clone()));
        assert_eq!(bid_of_text("X"), None);
        assert_eq!(bid_of_text("e.g. 2♦"), None);
        let one_s = Call::Bid {
            level: 1,
            strain: Strain::Spades,
        };
        let two_s = Call::Bid {
            level: 2,
            strain: Strain::Spades,
        };
        assert!(bid_rank(&one_s) < bid_rank(&two_h));
        assert!(bid_rank(&two_h) < bid_rank(&two_s));
        assert_eq!(bid_rank(&Call::Double), None);
    }

    #[test]
    fn unknown_names_are_reported() {
        assert!(errors("partner.jumped, me.last=P, hcp>=12, tp(S)>=10").is_empty());
        assert!(errors("style is bba, we.forcing = game, they.bid").is_empty());
        assert!(errors("partner.hcp.min>=15, x>=4, M is not x").is_empty());
        assert!(errors("me.opened, me.named(S), we.systems_on").is_empty());
        assert!(errors("maximum, minimum, maximum(points)").is_empty());
        assert!(
            errors("power is ours, power is theirs | power is even, power(points) is ours")
                .is_empty()
        );
        assert_eq!(errors("me.jumped"), ["unknown term `me.jumped`"]);
        assert_eq!(errors("opened"), ["unknown term `opened`"]);
        assert_eq!(errors("partner.hpc>=10"), ["unknown term `partner.hpc`"]);
        assert_eq!(errors("we.bid"), ["unknown term `we.bid`"]);
        assert_eq!(errors("stopper(S)"), ["unknown function `stopper`"]);
        assert_eq!(errors("hcp.low>=3"), ["`.low` is not `.min` or `.max`"]);
    }

    /// The 40-HCP deck: publicly, a seat's maximum is 40 minus the
    /// others' minimums, and a takeout-double-like disjunction collapses
    /// to its shape branch once the power branch is out of reach;
    /// privately, the actor's own HCP counts too.
    #[test]
    fn the_deck_collapses_a_power_branch() {
        use crate::facts::Facts;
        use bridge_types::Hand;
        let double = when_of("(S>=3, D>=3, C>=3) | hcp>=17");
        let mut pos = Position::new(
            Direction::East,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
        );
        let south = Direction::South.to_index();
        assert!(pos.knowledge[south].add(double));
        assert_eq!(pos.knowledge[south].len[3].lo, 0); // spades, C D H S
                                                       // Public: East 14+, North 12+, West 0+: South holds at most 14.
        pos.knowledge[Direction::East.to_index()].add(when_of("hcp>=14"));
        pos.knowledge[Direction::North.to_index()].add(when_of("hcp>=12"));
        pos.apply_deck_hcp();
        assert_eq!(pos.knowledge[south].hcp.hi, 14);
        assert_eq!(
            pos.knowledge[south].len[3].lo, 3,
            "{:?}",
            pos.knowledge[south]
        );

        // Private: nothing public about North, but North holds 10 and East
        // 14+, so South holds at most 16 from North's seat.
        let mut pos = Position::new(
            Direction::East,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
        );
        pos.knowledge[south].add(when_of("(S>=3, D>=3, C>=3) | hcp>=17"));
        pos.knowledge[Direction::East.to_index()].add(when_of("hcp>=14"));
        let hand = Facts::new(&Hand::from_pbn("T3.J.AJ8763.KJ87").unwrap());
        let params = Params::default();
        let ctx = Ctx {
            pos: &pos,
            actor: Direction::North,
            hand: Some(&hand),
            params: &params,
            valuation: Valuation::default(),
            private: None,
        };
        let mut b = Bindings::default();
        assert_eq!(ctx.cond(&when_of("partner.S>=3"), &mut b), Ok(Tri::True));
        assert_eq!(ctx.cond(&when_of("partner.hcp<=16"), &mut b), Ok(Tri::True));
        // Publicly South is still unknown.
        assert_eq!(pos.knowledge[south].len[3].lo, 0);
    }

    /// `tuning.slam.odds` (docs/TRICK-COUNTER.md section 13): `table` is the table's answer,
    /// bit for bit what the engine gave before the switch; `counter` reads the same ranges
    /// through the trick counter and gives its own number; both answer `we.slam`, `we.grand`
    /// and `we.worth_*` from the same input.
    #[test]
    fn the_odds_switch_changes_the_source_only() {
        use crate::facts::{Facts, SlamOdds};
        use bridge_types::Hand;
        let mut pos = Position::new(Direction::North, Vulnerability::None, ScoringMethod::IMP);
        let south = Direction::South.to_index();
        for e in ["S>=4, S<=5", "hcp>=14, hcp<=17"] {
            assert!(pos.knowledge[south].add(when_of(e)));
        }
        let hand = Facts::new(&Hand::from_pbn("AKQ52.KQ5.A83.72").unwrap());
        let params = Params::default();
        let at = |odds: SlamOdds, e: &str| {
            let ctx = Ctx {
                pos: &pos,
                actor: Direction::North,
                hand: Some(&hand),
                params: &params,
                valuation: Valuation {
                    slam_odds: odds,
                    ..Valuation::default()
                },
                private: None,
            };
            ctx.eval(&when_of(e), &mut Bindings::default())
        };
        for e in ["we.slam(S)", "we.grand(S)"] {
            let table = at(SlamOdds::Table, e).unwrap();
            // The default valuation is the table.
            let default = {
                let ctx = Ctx {
                    pos: &pos,
                    actor: Direction::North,
                    hand: Some(&hand),
                    params: &params,
                    valuation: Valuation::default(),
                    private: None,
                };
                ctx.eval(&when_of(e), &mut Bindings::default()).unwrap()
            };
            assert_eq!(format!("{table:?}"), format!("{default:?}"), "{e}");
            let counter = at(SlamOdds::Counter, e).unwrap();
            assert_ne!(format!("{table:?}"), format!("{counter:?}"), "{e}");
            // The same input twice gives the same number.
            let again = at(SlamOdds::Counter, e).unwrap();
            assert_eq!(format!("{counter:?}"), format!("{again:?}"), "{e}");
        }
    }

    /// `tuning.slam.make` (docs/TRICK-COUNTER.md section 18): off, and on with the identity
    /// rates, `we.slam`, `we.grand` and `we.worth_*` are what the table says, under either odds
    /// source; with the experts' rates the small slam's chance falls where it is only just
    /// there and the term still answers the same input the same way.
    #[test]
    fn the_make_switch_is_identity_off_and_lowers_the_line() {
        use crate::facts::{Facts, SlamOdds};
        use crate::slam::MakeRates;
        use bridge_types::Hand;
        let mut pos = Position::new(Direction::North, Vulnerability::None, ScoringMethod::IMP);
        let south = Direction::South.to_index();
        for e in ["S>=4, S<=5", "hcp>=14, hcp<=17"] {
            assert!(pos.knowledge[south].add(when_of(e)));
        }
        let hand = Facts::new(&Hand::from_pbn("AKQ52.KQ5.A83.72").unwrap());
        let params = Params::default();
        let at = |odds: SlamOdds, make: MakeRates, e: &str| {
            let ctx = Ctx {
                pos: &pos,
                actor: Direction::North,
                hand: Some(&hand),
                params: &params,
                valuation: Valuation {
                    slam_odds: odds,
                    make_rate: make,
                    ..Valuation::default()
                },
                private: None,
            };
            format!(
                "{:?}",
                ctx.eval(&when_of(e), &mut Bindings::default()).unwrap()
            )
        };
        let played = MakeRates {
            played: true,
            ..MakeRates::default()
        };
        for odds in [SlamOdds::Table, SlamOdds::Counter] {
            for e in [
                "we.slam(S)",
                "we.grand(S)",
                "we.worth_yes(6, S, 0)",
                "we.worth_ask(6, S, 0)",
                "we.worth_yes(7, S, 0)",
            ] {
                let off = at(odds, MakeRates::default(), e);
                assert_eq!(off, at(odds, MakeRates::identity(), e), "{odds:?} {e}");
                let on = at(odds, played, e);
                assert_eq!(on, at(odds, played, e), "{odds:?} {e}");
            }
        }
    }

    /// `tuning.slam.worth` (docs/TRICK-COUNTER.md section 14): `break_even` is what the engine
    /// gave before the switch, under either odds source; `menu` answers from the menu, and the
    /// same input gives the same answer again under both sources.
    #[test]
    fn the_worth_switch_is_identity_off_and_deterministic_on() {
        use crate::facts::{Facts, SlamOdds, SlamWorth};
        use bridge_types::Hand;
        let terms = [
            "we.worth_yes(6, S, 0)",
            "we.worth_ask(6, S, 0)",
            "we.worth_try(6, S, 0)",
            "we.worth_yes(6, S, 50)",
            "we.worth_yes(7, S, 0)",
            "we.worth_ask(7, S, 0)",
            "we.worth_try(7, S, 0)",
        ];
        for (vul, scoring) in [
            (Vulnerability::None, ScoringMethod::IMP),
            (Vulnerability::Both, ScoringMethod::IMP),
            (Vulnerability::None, ScoringMethod::Matchpoints),
        ] {
            let mut pos = Position::new(Direction::North, vul, scoring);
            let south = Direction::South.to_index();
            for e in ["S>=4, S<=5", "hcp>=14, hcp<=17"] {
                assert!(pos.knowledge[south].add(when_of(e)));
            }
            for pbn in ["AKQ52.KQ5.A83.72", "AQ952.K5.A83.J72", "AKQJ52.KQ5.AK3.7"] {
                let hand = Facts::new(&Hand::from_pbn(pbn).unwrap());
                let params = Params::default();
                let at = |valuation: Valuation, e: &str| {
                    let ctx = Ctx {
                        pos: &pos,
                        actor: Direction::North,
                        hand: Some(&hand),
                        params: &params,
                        valuation,
                        private: None,
                    };
                    format!(
                        "{:?}",
                        ctx.eval(&when_of(e), &mut Bindings::default()).unwrap()
                    )
                };
                let v = |odds, worth| Valuation {
                    slam_odds: odds,
                    slam_worth: worth,
                    ..Valuation::default()
                };
                for e in terms {
                    // Off: the default valuation is the break-even, under the table.
                    assert_eq!(
                        at(Valuation::default(), e),
                        at(v(SlamOdds::Table, SlamWorth::BreakEven), e),
                        "{pbn} {e}"
                    );
                    for odds in [SlamOdds::Table, SlamOdds::Counter] {
                        let a = at(v(odds, SlamWorth::Menu), e);
                        assert_eq!(a, at(v(odds, SlamWorth::Menu), e), "{pbn} {e} {odds:?}");
                    }
                }
                // Exactly one of yes, ask, try holds or none: the four answers exclude
                // each other under the menu too.
                for odds in [SlamOdds::Table, SlamOdds::Counter] {
                    let held = terms[..3]
                        .iter()
                        .filter(|e| at(v(odds, SlamWorth::Menu), e).contains("True"))
                        .count();
                    assert!(held <= 1, "{pbn} {odds:?}");
                }
            }
        }
    }

    /// An answer to an ask is known exactly: "1 or 4 keycards" resolves
    /// by my own keycards, and "the trump queen or ten trumps between
    /// us" facing my queen is ten trumps (Rick, 2026-12-09).
    #[test]
    fn answers_resolve_by_my_own_honours() {
        use crate::facts::Facts;
        use bridge_types::Hand;
        let mut pos = Position::new(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
        );
        let south = Direction::South.to_index();
        // South's 5♣ to 4NT, then his queen answer: the queen, or six
        // spades facing North's public four.
        for e in ["keycards(S) in 1|4", "has(Q,S) | S >= 6, has(K,C)"] {
            assert!(pos.knowledge[south].add(when_of(e)));
            pos.knowledge[south].add_honours(when_of(e));
        }
        let params = Params::default();
        let mut b = Bindings::default();
        // Publicly: one or four, the queen or six spades.
        let public = Ctx {
            pos: &pos,
            actor: Direction::North,
            hand: None,
            params: &params,
            valuation: Valuation::default(),
            private: None,
        };
        assert_eq!(
            public.cond(&when_of("partner.keycards(S) = 1..4"), &mut b),
            Ok(Tri::True)
        );
        assert_eq!(
            public.cond(&when_of("partner.keycards(S) = 1"), &mut b),
            Ok(Tri::Unknown)
        );
        assert_eq!(
            public.cond(&when_of("partner.has(K,C)"), &mut b),
            Ok(Tri::True)
        );
        assert_eq!(
            public.cond(&when_of("partner.has(Q,S)"), &mut b),
            Ok(Tri::Unknown)
        );
        assert_eq!(
            public.cond(&when_of("partner.S >= 6"), &mut b),
            Ok(Tri::Unknown)
        );
        // North holds the ♠A K Q and the ♥A: three keycards, so South's
        // answer is one, and South's "queen" is six spades.
        let hand = Facts::new(&Hand::from_pbn("AKQ5.A42.8765.32").unwrap());
        let ctx = Ctx {
            hand: Some(&hand),
            ..public
        };
        assert_eq!(
            ctx.cond(&when_of("partner.keycards(S) = 1"), &mut b),
            Ok(Tri::True)
        );
        assert_eq!(
            ctx.cond(&when_of("we.keycards(S) = 4"), &mut b),
            Ok(Tri::True)
        );
        assert_eq!(
            ctx.cond(&when_of("partner.has(Q,S)"), &mut b),
            Ok(Tri::False)
        );
        assert_eq!(
            ctx.cond(&when_of("partner.controls >= 3"), &mut b),
            Ok(Tri::True)
        );
        assert_eq!(
            ctx.cond(&when_of("partner.quality(S) = 0"), &mut b),
            Ok(Tri::True)
        );
        // His "queen" is six spades: my queen rules the honour out.
        assert_eq!(ctx.cond(&when_of("partner.S >= 6"), &mut b), Ok(Tri::True));
        // Publicly still open.
        assert!(pos.knowledge[south].len[3].lo < 6);
    }

    /// "0 or 3" from a 15-17 notrump facing my ♠AQ ♥QJ ♣K: with no ace and
    /// no trump king he would hold at most 13 HCP, so three
    /// (Texas_Transfer board 4).
    #[test]
    fn an_open_count_resolves_by_the_hcp() {
        use crate::facts::Facts;
        use bridge_types::Hand;
        let mut pos = Position::new(
            Direction::South,
            Vulnerability::Both,
            ScoringMethod::Matchpoints,
        );
        let south = Direction::South.to_index();
        for e in ["hcp >= 15, hcp <= 17, balanced", "keycards(S) in 0|3"] {
            assert!(pos.knowledge[south].add(when_of(e)));
            pos.knowledge[south].add_honours(when_of(e));
        }
        let params = Params::default();
        let hand = Facts::new(&Hand::from_pbn("AQT8642.QJ3.7.K8").unwrap());
        let ctx = Ctx {
            pos: &pos,
            actor: Direction::North,
            hand: Some(&hand),
            params: &params,
            valuation: Valuation::default(),
            private: None,
        };
        let mut b = Bindings::default();
        assert_eq!(
            ctx.cond(&when_of("we.keycards(S) = 4"), &mut b),
            Ok(Tri::True)
        );
        assert_eq!(
            ctx.cond(&when_of("partner.keycards(S) = 3"), &mut b),
            Ok(Tri::True)
        );
    }

    /// `strength(mine, his)`: my measure against partner's floor in his,
    /// at the combined values the literals use (game 25, invite 23).
    #[test]
    fn the_general_band_reads_partners_floor() {
        use crate::facts::Facts;
        use bridge_types::Hand;
        let mut pos = Position::new(Direction::North, Vulnerability::Both, ScoringMethod::IMP);
        assert!(pos.knowledge[Direction::South.to_index()].add(when_of("hcp >= 12, hcp <= 14")));
        let params = Params::default();
        // 13 HCP, no length: game opposite 12 (25), at IMPs vulnerable too.
        let hand = Facts::new(&Hand::from_pbn("KQ54.A32.K54.J76").unwrap());
        let ctx = Ctx {
            pos: &pos,
            actor: Direction::North,
            hand: Some(&hand),
            params: &params,
            valuation: Valuation::default(),
            private: None,
        };
        let mut b = Bindings::default();
        assert_eq!(
            ctx.cond(&when_of("strength(hcp, hcp) >= game"), &mut b),
            Ok(Tri::True)
        );
        assert_eq!(
            ctx.cond(&when_of("strength(hcp, hcp) = invite"), &mut b),
            Ok(Tri::False)
        );
        let weaker = Facts::new(&Hand::from_pbn("KQ54.Q32.K54.J76").unwrap());
        let ctx = Ctx {
            hand: Some(&weaker),
            ..ctx
        };
        assert_eq!(
            ctx.cond(&when_of("strength(hcp, hcp) = invite"), &mut b),
            Ok(Tri::True)
        );
        assert_eq!(
            ctx.cond(&when_of("strength(points, hcp) <= invite"), &mut b),
            Ok(Tri::True)
        );
        // His top (14): 11 can make game opposite his maximum.
        assert_eq!(
            ctx.cond(&when_of("strength(hcp, hcp, top) >= game"), &mut b),
            Ok(Tri::True)
        );
        // A nominal floor of 13: 11 + 13 is short of game, an invitation.
        assert_eq!(
            ctx.cond(&when_of("strength(hcp, hcp, 13) = invite"), &mut b),
            Ok(Tri::True)
        );
        // Never below his honest floor (12).
        assert_eq!(
            ctx.cond(&when_of("strength(hcp, hcp, 10) = invite"), &mut b),
            Ok(Tri::True)
        );
    }

    /// `power is ours / theirs / even`: our likely combined HCP against 21.
    #[test]
    fn power_is_the_balance_of_strength() {
        use crate::facts::Facts;
        use bridge_types::Hand;
        let mut pos = Position::new(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
        );
        // Partner opened 1NT, 15-17; I hold 6: ours 21-23, ours.
        assert!(pos.knowledge[Direction::South.to_index()].add(when_of("hcp >= 15, hcp <= 17")));
        let params = Params::default();
        let six = Facts::new(&Hand::from_pbn("KJ54.Q32.854.976").unwrap());
        let ctx = Ctx {
            pos: &pos,
            actor: Direction::North,
            hand: Some(&six),
            params: &params,
            valuation: Valuation::default(),
            private: None,
        };
        let mut b = Bindings::default();
        assert_eq!(ctx.cond(&when_of("power is ours"), &mut b), Ok(Tri::True));
        assert_eq!(ctx.cond(&when_of("power is even"), &mut b), Ok(Tri::False));
        // Partner showed 0-4: with my 6, at most 10 between us, theirs.
        let mut weak = pos.clone();
        weak.knowledge[Direction::South.to_index()] = SeatKnowledge::default();
        assert!(weak.knowledge[Direction::South.to_index()].add(when_of("hcp <= 4")));
        let ctx2 = Ctx { pos: &weak, ..ctx };
        assert_eq!(
            ctx2.cond(&when_of("power is theirs"), &mut b),
            Ok(Tri::True)
        );
        // Their shown floors decide it too: they opened and overcalled
        // with 12 and 10 or more, so ours is at most 18: theirs.
        let mut shown = weak.clone();
        shown.knowledge[Direction::South.to_index()] = SeatKnowledge::default();
        assert!(shown.knowledge[Direction::East.to_index()].add(when_of("hcp >= 12")));
        assert!(shown.knowledge[Direction::West.to_index()].add(when_of("hcp >= 10")));
        let ctx3 = Ctx { pos: &shown, ..ctx };
        assert_eq!(
            ctx3.cond(&when_of("power is theirs"), &mut b),
            Ok(Tri::True)
        );
    }

    /// `maximum` / `minimum`: the top two points of my shown range, the top
    /// one in a three-point range (ruling d).
    #[test]
    fn maximum_is_the_top_of_my_shown_range() {
        use crate::facts::Facts;
        use bridge_types::Hand;
        let mut pos = Position::new(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
        );
        let north = Direction::North.to_index();
        assert!(pos.knowledge[north].add(when_of("hcp >= 15, hcp <= 18")));
        let params = Params::default();
        let sixteen = Facts::new(&Hand::from_pbn("AQ54.KJ2.K54.K76").unwrap());
        let ctx = Ctx {
            pos: &pos,
            actor: Direction::North,
            hand: Some(&sixteen),
            params: &params,
            valuation: Valuation::default(),
            private: None,
        };
        let mut b = Bindings::default();
        // 15-18: the top two points, 17-18; 16 is neither.
        assert_eq!(ctx.cond(&when_of("maximum"), &mut b), Ok(Tri::False));
        assert_eq!(ctx.cond(&when_of("minimum"), &mut b), Ok(Tri::True));
        // A good 16 is still not the top two of a four-point range.
        let good16 = Facts::new(&Hand::from_pbn("AJT9.KT8.KQ9.K54").unwrap());
        let ctxg = Ctx {
            hand: Some(&good16),
            ..ctx
        };
        assert_eq!(ctxg.cond(&when_of("maximum"), &mut b), Ok(Tri::False));
        // 15-17, three points: the top one, and the middle by quality
        // (ruling d): a poor 16 is a minimum, a good 16 a maximum.
        let mut pos3 = pos.clone();
        pos3.knowledge[north] = SeatKnowledge::default();
        assert!(pos3.knowledge[north].add(when_of("hcp >= 15, hcp <= 17")));
        let ctx3 = Ctx { pos: &pos3, ..ctx };
        assert_eq!(ctx3.cond(&when_of("maximum"), &mut b), Ok(Tri::False));
        assert_eq!(ctx3.cond(&when_of("minimum"), &mut b), Ok(Tri::True));
        let ctx3g = Ctx { pos: &pos3, ..ctxg };
        assert_eq!(ctx3g.cond(&when_of("maximum"), &mut b), Ok(Tri::True));
        assert_eq!(ctx3g.cond(&when_of("minimum"), &mut b), Ok(Tri::False));
    }

    #[test]
    fn we_captain_reads_the_side_state() {
        fn is(pos: &Position, actor: Direction, w: &str) -> R<Tri> {
            let params = Params::default();
            let ctx = Ctx {
                pos,
                actor,
                hand: None,
                params: &params,
                valuation: Valuation::default(),
                private: None,
            };
            ctx.cond(
                &when_of(&format!("we.captain is {w}")),
                &mut Bindings::default(),
            )
        }
        let mut pos = Position::new(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
        );
        assert_eq!(is(&pos, Direction::North, "uncertain"), Ok(Tri::True));
        pos.sides[0].limited = Some(Direction::South);
        assert_eq!(is(&pos, Direction::North, "me"), Ok(Tri::True));
        assert_eq!(is(&pos, Direction::South, "partner"), Ok(Tri::True));
        assert_eq!(is(&pos, Direction::South, "me"), Ok(Tri::False));
        // The other side's captaincy is its own.
        assert_eq!(is(&pos, Direction::East, "uncertain"), Ok(Tri::True));
    }

    #[test]
    fn minimum_in_support_points_is_the_bottom_two_fifths_of_the_likely_range() {
        use crate::facts::Facts;
        use bridge_types::Hand;
        let mut pos = Position::new(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
        );
        let north = Direction::North.to_index();
        // Shown 12-20 total points, no sample: nine points, 40% rounded up is four (12-15).
        assert!(pos.knowledge[north].add(when_of("points >= 12, points <= 20")));
        let params = Params::default();
        // 13 HCP, 5-3-3-2 shape with spades long: tp(H) = 13 + 1 (doubleton).
        let fourteen = Facts::new(&Hand::from_pbn("AQ874.K74.Q5.Q42").unwrap());
        let ctx = Ctx {
            pos: &pos,
            actor: Direction::North,
            hand: Some(&fourteen),
            params: &params,
            valuation: Valuation::default(),
            private: None,
        };
        let mut b = Bindings::default();
        assert_eq!(ctx.cond(&when_of("minimum(tp(H))"), &mut b), Ok(Tri::True));
        assert_eq!(ctx.cond(&when_of("maximum(tp(H))"), &mut b), Ok(Tri::False));
        // 15 HCP and a doubleton: 16 support points, above 12-15.
        let sixteen = Facts::new(&Hand::from_pbn("AQJ74.K74.Q5.K42").unwrap());
        let ctx16 = Ctx {
            hand: Some(&sixteen),
            ..ctx
        };
        assert_eq!(
            ctx16.cond(&when_of("minimum(tp(H))"), &mut b),
            Ok(Tri::False)
        );
    }

    /// `partner.likely_hcp`: the shown HCP at its likely ends, within the
    /// honest range; the honest range without a sample.
    #[test]
    fn likely_hcp_reads_the_likely_ends() {
        let mut pos = Position::new(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
        );
        let south = Direction::South.to_index();
        // Thirteen total points: the honest HCP floor allows the most bonus.
        assert!(pos.knowledge[south].add(when_of("points >= 13")));
        let params = Params::default();
        let ctx = Ctx {
            pos: &pos,
            actor: Direction::North,
            hand: None,
            params: &params,
            valuation: Valuation::default(),
            private: None,
        };
        let mut b = Bindings::default();
        let honest_lo = pos.knowledge[south].hcp.lo;
        assert!(honest_lo < 11);
        // No sample: the honest range.
        assert_eq!(
            ctx.cond(
                &when_of(&format!("partner.likely_hcp.min = {honest_lo}")),
                &mut b
            ),
            Ok(Tri::True)
        );
        let mut pos2 = pos.clone();
        pos2.knowledge[south].likely = Some(crate::knowledge::Likely {
            hcp: Range::new(11, 18),
            pts: [Range::new(13, 20), Range::new(13, 20)],
            losers: Range::new(5, 9),
        });
        let ctx2 = Ctx { pos: &pos2, ..ctx };
        assert_eq!(
            ctx2.cond(
                &when_of("partner.likely_hcp.min = 11, partner.likely_hcp.max = 18"),
                &mut b
            ),
            Ok(Tri::True)
        );
        assert_eq!(
            ctx2.cond(&when_of(&format!("partner.hcp.min = {honest_lo}")), &mut b),
            Ok(Tri::True)
        );
    }

    /// A hand attribute must not share a name with a symbol: `good` is a
    /// suit quality (`quality(S) >= good`), so the hand's is `good_hand`.
    #[test]
    fn hand_attributes_and_symbols_do_not_share_names() {
        for t in SELF_ATTRS {
            assert!(!named(SYMBOLS, t.name), "`{}` is a symbol too", t.name);
        }
    }

    /// Hand quality: the weights in hundredths, and `good_hand` by the cut for
    /// the scoring and vulnerability.
    #[test]
    fn hand_quality_and_good() {
        use crate::facts::Facts;
        use bridge_types::Hand;
        // The weights these figures are worked from (an older double-dummy
        // fit), not the defaults, which are the pack's declared values.
        let old = crate::facts::HandQuality {
            ace: 8,
            king: -9,
            queen: -7,
            jack: 8,
            ten: 37,
            nine: 18,
            length: 25,
            length_honours: 0,
            unguarded: -36,
            cut: [60, 32, -11],
        };
        let w = old;
        // A +8, J +8, three kings -27, Q -7; two tens with an honour +74,
        // two nines +36: 92.
        let good16 = Facts::new(&Hand::from_pbn("AJT9.KT8.KQ9.K54").unwrap());
        assert_eq!(good16.hand_quality(&w), 92);
        // A +8, Q -7, three kings -27, J +8: -18.
        let poor16 = Facts::new(&Hand::from_pbn("AQ54.KJ2.K54.K76").unwrap());
        assert_eq!(poor16.hand_quality(&w), -18);
        // A ten in a doubleton without an honour does not count; Jx and a
        // singleton king are unguarded; a fifth card is a point's quarter.
        let odd = Facts::new(&Hand::from_pbn("AQ765.T2.J3.K984").unwrap());
        assert_eq!(odd.hand_quality(&w), 8 - 7 + 25 + 8 - 36 - 9 + 18);
        // The fifth spade earns more with A and Q there.
        let lw = crate::facts::HandQuality {
            length_honours: 10,
            ..w
        };
        assert_eq!(odd.hand_quality(&lw), odd.hand_quality(&w) + 10);
        let params = Params::default();
        for (scoring, vul, want) in [
            (ScoringMethod::Matchpoints, Vulnerability::None, Tri::False),
            (ScoringMethod::IMP, Vulnerability::None, Tri::False),
            (ScoringMethod::IMP, Vulnerability::Both, Tri::False),
        ] {
            let pos = Position::new(Direction::North, vul, scoring);
            let ctx = Ctx {
                pos: &pos,
                actor: Direction::North,
                hand: Some(&poor16),
                params: &params,
                valuation: Valuation {
                    quality: old,
                    ..Valuation::default()
                },
                private: None,
            };
            let mut b = Bindings::default();
            assert_eq!(ctx.cond(&when_of("good_hand"), &mut b), Ok(want));
            let ctx = Ctx {
                hand: Some(&good16),
                ..ctx
            };
            assert_eq!(ctx.cond(&when_of("good_hand"), &mut b), Ok(Tri::True));
            assert_eq!(
                ctx.cond(&when_of("hand_quality = 92"), &mut b),
                Ok(Tri::True)
            );
        }
        // -18 is below every cut but the vulnerable one at IMPs (-11)
        // only by seven: a quality of -11 is good there.
        let mut v = Valuation {
            quality: old,
            ..Valuation::default()
        };
        v.quality.cut[2] = -18;
        let pos = Position::new(Direction::North, Vulnerability::Both, ScoringMethod::IMP);
        let ctx = Ctx {
            pos: &pos,
            actor: Direction::North,
            hand: Some(&poor16),
            params: &params,
            valuation: v,
            private: None,
        };
        assert_eq!(
            ctx.cond(&when_of("good_hand"), &mut Bindings::default()),
            Ok(Tri::True)
        );
    }

    /// A fitted count (`hand_quality(<table>)`): the shape's row, else the
    /// `any` row, weighted, less the threshold; unknown without the hand.
    #[test]
    fn fitted_hand_quality() {
        use crate::facts::{Facts, FittedTable, FittedTables};
        use bridge_types::Hand;
        let table = |rows: Vec<(Option<[i32; 4]>, Vec<i32>)>| FittedTable { rows };
        let tables = FittedTables(
            [
                (
                    "inv".to_string(),
                    table(vec![
                        // 3-3-3-4: aces 4.0, kings 3.0, tens 0.76, threshold 8.25.
                        (Some([3, 3, 3, 4]), vec![825, 400, 300, 200, 100, 76]),
                        // Anything else: HCP and half a ten against 8.
                        (None, vec![800, 400, 300, 200, 100, 50]),
                    ]),
                ),
                (
                    // Shape terms only: a doubleton spade without A or K
                    // -200, each doubleton +50, 4-4-3-2 -100.
                    "lin".to_string(),
                    table(vec![(
                        None,
                        vec![0, 0, 0, 0, 0, 0, -200, 0, 0, -100, 0, 0, 0, 50],
                    )]),
                ),
            ]
            .into_iter()
            .collect(),
        )
        .intern();
        let v = Valuation {
            fitted: Some(tables),
            ..Valuation::default()
        };
        // 8 HCP and a ten, 3-3-3-4: 800 + 76 - 825.
        let flat = Facts::new(&Hand::from_pbn("A54.K32.T32.J654").unwrap());
        assert_eq!(flat.fitted_margin(tables.get("inv").unwrap()), Some(51));
        // 8 HCP and a ten, 4-3-3-3 (the `any` row): 800 + 50 - 800.
        let other = Facts::new(&Hand::from_pbn("A543.K32.T32.J65").unwrap());
        assert_eq!(other.fitted_margin(tables.get("inv").unwrap()), Some(50));
        // 4-4-3-2 with a bare spade doubleton: -200 - 100 + 50.
        let short = Facts::new(&Hand::from_pbn("54.KJ32.A432.765").unwrap());
        assert_eq!(short.fitted_margin(tables.get("lin").unwrap()), Some(-250));
        let params = Params::default();
        let pos = Position::new(Direction::North, Vulnerability::None, ScoringMethod::IMP);
        let ctx = Ctx {
            pos: &pos,
            actor: Direction::North,
            hand: Some(&flat),
            params: &params,
            valuation: v,
            private: None,
        };
        let mut b = Bindings::default();
        assert_eq!(
            ctx.cond(&when_of("hand_quality(inv) >= 0"), &mut b),
            Ok(Tri::True)
        );
        assert_eq!(
            ctx.cond(&when_of("hand_quality(inv) = 51"), &mut b),
            Ok(Tri::True)
        );
        assert!(ctx
            .cond(&when_of("hand_quality(nope) >= 0"), &mut b)
            .is_err());
        assert!(hand_only(&when_of("hand_quality(inv) >= 0"), &b, &params));
        // Read from the calls, it is unknown either way.
        let ctx = Ctx { hand: None, ..ctx };
        assert_eq!(
            ctx.cond(&when_of("hand_quality(inv) >= 0"), &mut b),
            Ok(Tri::Unknown)
        );
        assert_eq!(
            ctx.cond(&when_of("hand_quality(inv) <= -1"), &mut b),
            Ok(Tri::Unknown)
        );
        // The argument is a table name.
        assert!(errors("hand_quality(nt_invite_mp) >= 0").is_empty());
        assert!(!errors("hand_quality(S) >= 0").is_empty());
        assert!(!errors("hand_quality(1) >= 0").is_empty());
    }

    /// A context's `when` is judged before the hand is known: terms about
    /// my own hand there are reported, public ones are not.
    #[test]
    fn hand_terms_in_a_context_are_reported() {
        let check = |when: &str| {
            let src = format!("module t \"t\"\nafter 1x (P)\n  when {when}\n    P  \"x\"\n");
            let m = bidspec::compile(&src, "t.bid", &bridge_card::Registry::parse("").unwrap())
                .unwrap();
            check_terms(&[m])
                .into_iter()
                .map(|d| d.message)
                .collect::<Vec<_>>()
        };
        for ok in [
            "x is not C, they.bid",
            "me.last=P, !lho.opened",
            "partner.hcp.min >= 12, partner.x>=3",
            "we.forcing = game",
        ] {
            assert!(check(ok).is_empty(), "{ok}: {:?}", check(ok));
        }
        for (bad, term) in [
            ("hcp + partner.hcp.min <= 24", "`hcp`"),
            ("x>=3", "`x` (my length)"),
            ("stop(S)", "`stop`"),
            ("shape 4333", "`shape 4333`"),
            ("we.hcp >= 25", "`hcp`"),
            ("we.fit(S).min >= 8", "`S` (my length)"),
            ("me.points >= 12", "`me.points`"),
        ] {
            let msgs = check(bad);
            assert!(
                msgs.len() == 1 && msgs[0].starts_with(term),
                "{bad}: {msgs:?}"
            );
        }
    }

    /// Named auction patterns: every name an `after` or a `force` uses is
    /// defined, none is defined in terms of itself or twice, and a
    /// pattern's `when` is public and reads its own module's parameters.
    #[test]
    fn auction_patterns_are_checked() {
        let module = |src: &str| bidspec::parse(src, "t.bid").unwrap();
        let msgs = |mods: &[bidspec::Module]| {
            check_terms(mods)
                .into_iter()
                .map(|d| format!("{}: {}", d.line, d.message))
                .collect::<Vec<_>>()
        };
        let defs = module(
            "module d \"d\"\n  param kokish = two_level.kokish.play\n\
             define auction nt2 = 2N (P)\n  2C (P) 2D (P) 2N (P) when kokish\n",
        );
        let ok = module("module u \"u\"\nafter nt2 3C (P)\n  P \"x\"\nforce game after nt2\n");
        assert!(msgs(&[defs.clone(), ok]).is_empty());
        let bad = module(
            "module u \"u\"\nafter nt3\n  P \"x\"\nforce game after nt4 3C (P)\n\
             define auction aa = bb\ndefine auction bb = aa\n\
             define auction nt2 = 1N (P)\n\
             define auction cc = 1N (P) when hcp>=10\ndefine auction dd = 1N (P) when kokish\n",
        );
        assert_eq!(
            msgs(&[defs, bad]),
            [
                "5: the auction pattern `aa` is defined in terms of itself (aa -> bb -> aa)",
                "6: the auction pattern `bb` is defined in terms of itself (bb -> aa -> bb)",
                "7: the auction pattern `nt2` is defined twice (first in t.bid)",
                "8: `cc`: `hcp` in an auction pattern's `when` depends on the hand: a pattern \
                 is matched before the hand is known",
                "9: `dd`: unknown term `kokish`",
                "2: no auction pattern `nt3` (`define auction nt3 = ...`)",
                "4: no auction pattern `nt4` (`define auction nt4 = ...`)",
            ]
        );
    }

    /// Definitions are checked where they are made and where they are
    /// used; their card parameters are their own module's.
    #[test]
    fn definitions_are_checked() {
        let module = |src: &str| bidspec::parse(src, "t.bid").unwrap();
        let msgs = |mods: &[bidspec::Module]| {
            check_terms(mods)
                .into_iter()
                .map(|d| d.message)
                .collect::<Vec<_>>()
        };
        let d = module(
            "module d \"d\"\n  param style = x.y\n\
             define held(x) = has(A,x), style is bba\n\
             define hcp = balanced\n\
             define loop = loop\n\
             define oops = hpc>=3\n",
        );
        let u = module(
            "module u \"u\"\nwhen opening\n  P \"x\"  when held(S), held\n  P \"y\"  when held(S, H)\n",
        );
        let m = msgs(&[d.clone(), u]);
        for want in [
            "`define hcp`: `hcp` is already a term",
            "`loop` is defined in terms of itself",
            "unknown term `hpc`",
            "`held` takes 1 argument (x)",
        ] {
            assert!(m.iter().any(|x| x.contains(want)), "{want}: {m:?}");
        }
        assert!(!m.iter().any(|x| x.contains("style")), "{m:?}");
        let twice = module("module e \"e\"\ndefine held(x) = x>=3\n");
        assert!(msgs(&[d, twice])
            .iter()
            .any(|x| x.contains("`held` is defined twice")));
    }

    /// The judgment layer's Phase 0 terms (docs/JUDGMENT-LAYER.md).
    #[test]
    fn phase_0_terms() {
        use crate::facts::Facts;
        use bridge_types::Hand;
        let bid = |s: &str| Call::from_pbn(s).unwrap();
        // South deals, NS vulnerable: 1NT (2H) 3S (P), North to call.
        let mut pos = Position::new(
            Direction::South,
            Vulnerability::NorthSouth,
            ScoringMethod::from_pbn("IMP").unwrap(),
        );
        for c in ["1N", "2H", "3S", "P"] {
            pos.calls.push(bid(c));
        }
        let s = Direction::South.to_index();
        let (w, e) = (Direction::West.to_index(), Direction::East.to_index());
        pos.knowledge[s].add(when_of("hcp=15..17"));
        pos.knowledge[s].add(when_of("S>=2"));
        pos.knowledge[w].add(when_of("hcp=8..11"));
        pos.knowledge[w].add(when_of("H>=6"));
        pos.knowledge[e].add(when_of("H>=2"));
        let hand = Facts::new(&Hand::from_pbn("AKJ74.K2.Q2.QT93").unwrap());
        let params = Params::default();
        let ctx = |actor, hand| Ctx {
            pos: &pos,
            actor,
            hand,
            params: &params,
            valuation: Valuation::default(),
            private: None,
        };
        let north = ctx(Direction::North, Some(&hand));
        let holds = |c: &Ctx, e: &str| {
            let e = crate::macros::Defines::default().expand(&when_of(e), &mut Vec::new());
            c.cond(&e, &mut Bindings::default())
        };
        for e in [
            "unfavourable, !favourable",
            "they.level = 2, they.strain is H, they.bid",
            "they.fit(H).min = 8, they.hcp.min = 8",
            "they.still_bidding",
            "!they.game_reached",
            "we.fit(S).min = 7, safe_level(S) = 1, we.hcp.min = 30",
            "we.points.max >= 30",
            "captain",
            "quick_tricks = 2, bare(C), bare(D), !bare(H), !bare(S), bare_suits = 2",
            // A condition counts 1 or 0.
            "we.fit(S).min + unfavourable = 8, 5 - favourable = 5",
        ] {
            assert_eq!(holds(&north, e), Ok(Tri::True), "{e}");
        }
        // South limited his hand: North places the contract, not South.
        let south = ctx(Direction::South, None);
        assert_eq!(holds(&south, "captain"), Ok(Tri::False));
        assert_eq!(holds(&south, "favourable"), Ok(Tri::False));
        // A condition not yet known counts 0..1.
        assert_eq!(holds(&north, "(partner.H>=3) + 1 >= 2"), Ok(Tri::Unknown));
        // With a trump agreed, the trump suit is not bare.
        let mut agreed = pos.clone();
        agreed.sides[0].trump = Some(Strain::Clubs);
        let north = Ctx {
            pos: &agreed,
            ..ctx(Direction::North, Some(&hand))
        };
        assert_eq!(holds(&north, "!bare(C), bare_suits = 1"), Ok(Tri::True));
    }

    /// P6: partner's controls from his honours, lengths and the control-bid
    /// dialogue; ours together; the side suits nobody controls.
    /// An answer that shows "the ace or a void" settles the control, and the
    /// round, only read as a joined fact; the re-ask then narrows it.
    #[test]
    fn control_round_reads_the_joined_answer() {
        use crate::facts::Facts;
        use bridge_types::Hand;
        let mut pos = Position::new(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
        );
        pos.sides[0].trump = Some(Strain::Spades);
        let south = Direction::South.to_index();
        // South: a first-round control in hearts ("ace or void"), a
        // second-round one in clubs ("king or singleton"), nothing known of
        // diamonds.
        assert!(pos.knowledge[south].add(when_of("H >= 0")));
        pos.knowledge[south].add_honours(when_of("has(A,H) | H = 0"));
        pos.knowledge[south].add_honours(when_of("has(A,C) | has(K,C) | C <= 1"));
        let params = Params::default();
        let hand = Facts::new(&Hand::from_pbn("AKQ52.876.432.K2").unwrap());
        let ctx = Ctx {
            pos: &pos,
            actor: Direction::North,
            hand: Some(&hand),
            params: &params,
            valuation: Valuation::default(),
            private: None,
        };
        let mut b = Bindings::default();
        let mut holds = |e: &str| ctx.cond(&when_of(e), &mut b);
        // The ace and the void are each open, the control is not.
        assert_eq!(holds("partner.first_control(H)"), Ok(Tri::True));
        assert_eq!(holds("partner.control_round(H) = 1"), Ok(Tri::True));
        assert_eq!(holds("partner.control(C)"), Ok(Tri::True));
        assert_eq!(holds("partner.first_control(C)"), Ok(Tri::Unknown));
        assert_eq!(holds("partner.control_round(C) = 1..2"), Ok(Tri::True));
        assert_eq!(holds("partner.control(D)"), Ok(Tri::Unknown));
        assert_eq!(holds("partner.control_round(D) = 1..4"), Ok(Tri::True));
        // Between us: my king of clubs is round 2, his hearts round 1; my
        // spades are the trump (left out), diamonds are open.
        assert_eq!(holds("we.control_round(H) = 1"), Ok(Tri::True));
        assert_eq!(holds("we.control_round(C) = 1..2"), Ok(Tri::True));
        assert_eq!(holds("we.uncontrolled(1) = 0..2"), Ok(Tri::True));
        assert_eq!(holds("we.uncontrolled(1) = 2"), Ok(Tri::Unknown));
        assert_eq!(holds("we.uncontrolled = 0..1"), Ok(Tri::True));
        // My own spade holding: A K Q.
        assert_eq!(holds("we.quality(S) >= 3"), Ok(Tri::True));
        // The re-ask settles it: he holds the heart ace.
        let mut again = pos.clone();
        again.knowledge[south].add_honours(when_of("has(A,H), H >= 1"));
        let ctx2 = Ctx { pos: &again, ..ctx };
        assert_eq!(
            ctx2.cond(
                &when_of("partner.has(A,H), partner.control_round(H) = 1"),
                &mut b
            ),
            Ok(Tri::True)
        );
        // A void settles the other way: no ace, no cards.
        let mut void = pos.clone();
        void.knowledge[south].add_honours(when_of("!has(A,H)"));
        let ctx3 = Ctx { pos: &void, ..ctx };
        assert_eq!(
            ctx3.cond(&when_of("partner.H = 0, partner.first_control(H)"), &mut b),
            Ok(Tri::True)
        );
    }

    #[test]
    fn controls_and_losers_between_us() {
        use crate::facts::Facts;
        use bridge_types::Hand;
        let mut pos = Position::new(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
        );
        pos.sides[0].trump = Some(Strain::Spades);
        let south = Direction::South.to_index();
        // South has shown the club ace, a heart void, no diamond A or K in
        // three or more; he cued spades (the trump; ignored) and skipped
        // nothing.
        assert!(pos.knowledge[south].add(when_of("H = 0, D >= 3")));
        pos.knowledge[south].add_honours(when_of("has(A,C), !has(A,D), !has(K,D)"));
        pos.sides[0].cued[south] |= 1 << 3;
        let params = Params::default();
        // North: KQx in diamonds would cover them; here three small.
        let hand = Facts::new(&Hand::from_pbn("AKQ52.876.432.K2").unwrap());
        let ctx = Ctx {
            pos: &pos,
            actor: Direction::North,
            hand: Some(&hand),
            params: &params,
            valuation: Valuation::default(),
            private: None,
        };
        let mut b = Bindings::default();
        let holds = |e: &str, b: &mut Bindings| ctx.cond(&when_of(e), b);
        assert_eq!(
            holds("partner.control(C), partner.first_control(C)", &mut b),
            Ok(Tri::True)
        );
        assert_eq!(holds("partner.first_control(H)", &mut b), Ok(Tri::True));
        assert_eq!(holds("partner.control(D)", &mut b), Ok(Tri::False));
        assert_eq!(holds("partner.first_control(D)", &mut b), Ok(Tri::False));
        assert_eq!(holds("partner.control(S)", &mut b), Ok(Tri::True));
        // Between us: clubs (my king, his ace), hearts (his void); diamonds
        // nobody: one uncontrolled side suit, and slam is off.
        assert_eq!(
            holds("we.control(C), we.control(H), !we.control(D)", &mut b),
            Ok(Tri::True)
        );
        assert_eq!(holds("we.uncontrolled = 1", &mut b), Ok(Tri::True));
        // A skipped suit denies the first-round control.
        let mut skipped = pos.clone();
        skipped.sides[0].denied[south] |= 1;
        let ctx2 = Ctx {
            pos: &skipped,
            ..ctx
        };
        assert_eq!(
            ctx2.cond(&when_of("partner.first_control(C)"), &mut b),
            Ok(Tri::True)
        );
        // Losers: his heart void and club ace cap them; mine are exact.
        assert_eq!(
            holds("partner.losers <= 8, losers = 7", &mut b),
            Ok(Tri::True)
        );
    }

    /// `rho.last_artificial`: their last bid, not natural by the rule
    /// that read it or by their announcement (`Position::last_artificial`).
    #[test]
    fn last_artificial_is_a_seat_attribute() {
        let bid = |s: &str| Call::from_pbn(s).unwrap();
        let mut pos = Position::new(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::from_pbn("IMP").unwrap(),
        );
        for c in ["1N", "P", "2C", "P", "2D"] {
            pos.calls.push(bid(c));
        }
        pos.artificial = vec![false, false, true, false, false];
        let params = Params::default();
        let ctx = |actor| Ctx {
            pos: &pos,
            actor,
            hand: None,
            params: &params,
            valuation: Valuation::default(),
            private: None,
        };
        let holds = |c: &Ctx, e: &str| c.cond(&when_of(e), &mut Bindings::default());
        // East: RHO North answered naturally, LHO South asked.
        let east = ctx(Direction::East);
        assert_eq!(holds(&east, "lho.last_artificial"), Ok(Tri::True));
        assert_eq!(holds(&east, "rho.last_artificial"), Ok(Tri::False));
        assert_eq!(holds(&east, "partner.last_artificial"), Ok(Tri::False));
        assert!(errors("rho.last_artificial, !lho.last_artificial").is_empty());
    }

    /// A seat that has not called has no `last`: it equals nothing but
    /// itself, and an ordering against it is false, not an error (the
    /// pack's `partner_bid` is `!(partner.last = P), ...`, true of a seat
    /// that has not called, and `partner.last <= 4S` follows it).
    #[test]
    fn ordering_against_no_call_is_false() {
        let bid = |s: &str| Call::from_pbn(s).unwrap();
        let mut pos = Position::new(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::from_pbn("IMP").unwrap(),
        );
        pos.calls.push(bid("1C"));
        let params = Params::default();
        // South's view: partner (North) has called, LHO (East) has not.
        let ctx = Ctx {
            pos: &pos,
            actor: Direction::South,
            hand: None,
            params: &params,
            valuation: Valuation::default(),
            private: None,
        };
        let holds = |e: &str| ctx.cond(&when_of(e), &mut Bindings::default());
        assert_eq!(holds("partner.last <= 4S"), Ok(Tri::True));
        assert_eq!(holds("lho.last <= 4S"), Ok(Tri::False));
        assert_eq!(holds("lho.last >= 1C"), Ok(Tri::False));
        assert_eq!(holds("lho.last < 4S"), Ok(Tri::False));
        assert_eq!(holds("lho.last = P"), Ok(Tri::False));
        assert_eq!(holds("lho.last != P"), Ok(Tri::True));
        assert_eq!(holds("!(lho.last = P), lho.last <= 4S"), Ok(Tri::False));
    }

    /// `hcp_in(x)`: my own HCP in a suit; `hcp - hcp_in(x)` leaves a short
    /// suit's honour out.
    #[test]
    fn hcp_in_counts_my_honours_in_a_suit() {
        use crate::facts::Facts;
        use bridge_types::Hand;
        let pos = Position::new(
            Direction::South,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
        );
        let hand = Facts::new(&Hand::from_pbn("AQ5.8765.KQJ.K32").unwrap());
        let params = Params::default();
        let holds = |e: &str| {
            let ctx = Ctx {
                pos: &pos,
                actor: Direction::North,
                hand: Some(&hand),
                params: &params,
                valuation: Valuation::default(),
                private: None,
            };
            let e = crate::macros::Defines::default().expand(&when_of(e), &mut Vec::new());
            ctx.cond(&e, &mut Bindings::default())
        };
        assert_eq!(
            holds("hcp_in(S) = 6, hcp_in(H) = 0, hcp_in(D) = 6, hcp_in(C) = 3"),
            Ok(Tri::True)
        );
        assert_eq!(holds("hcp - hcp_in(D) = 9"), Ok(Tri::True));
    }

    /// `wasted_hcp` and `working_hcp`: honours opposite partner's shown
    /// shortness (Rick, 2026-11-07).
    #[test]
    fn working_hcp_discounts_honours_opposite_shortness() {
        use crate::facts::Facts;
        use bridge_types::Hand;
        let mut pos = Position::new(
            Direction::South,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
        );
        let s = Direction::South.to_index();
        pos.knowledge[s].add(when_of("hcp=10..14"));
        // AQ5 of spades, KQJ of diamonds, K of clubs: 4+2+6+3 = 15.
        let hand = Facts::new(&Hand::from_pbn("AQ5.8765.KQJ.K32").unwrap());
        let params = Params::default();
        let holds = |pos: &Position, e: &str| {
            let ctx = Ctx {
                pos,
                actor: Direction::North,
                hand: Some(&hand),
                params: &params,
                valuation: Valuation::default(),
                private: None,
            };
            let e = crate::macros::Defines::default().expand(&when_of(e), &mut Vec::new());
            ctx.cond(&e, &mut Bindings::default())
        };
        // Nothing shown short: every HCP works.
        assert_eq!(
            holds(&pos, "wasted_hcp = 0, working_hcp = 15"),
            Ok(Tri::True)
        );
        // A singleton spade: the queen is wasted, the ace works.
        let mut single = pos.clone();
        single.knowledge[s].add(when_of("S<=1"));
        assert_eq!(
            holds(&single, "wasted_hcp = 2, working_hcp = 13"),
            Ok(Tri::True)
        );
        assert_eq!(holds(&single, "we.working_hcp.min = 23"), Ok(Tri::True));
        // A spade void: the ace too.
        let mut void = pos.clone();
        void.knowledge[s].add(when_of("S=0"));
        assert_eq!(
            holds(&void, "wasted_hcp = 6, working_hcp = 9"),
            Ok(Tri::True)
        );
        // And a singleton diamond besides: K, Q, J there.
        void.knowledge[s].add(when_of("D<=1"));
        assert_eq!(
            holds(&void, "wasted_hcp = 12, working_hcp = 3"),
            Ok(Tri::True)
        );
        // Partner's working HCP, seen from here: North has shown no
        // shortness, so South's honours all work (his HCP shown).
        assert_eq!(
            holds(
                &void,
                "partner.working_hcp.min = 10, partner.wasted_hcp.max = 0"
            ),
            Ok(Tri::True)
        );
    }

    /// Every name the checker accepts, the evaluator accepts too.
    #[test]
    fn terms_match_the_evaluator() {
        let pos = Position::new(
            Direction::South,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
        );
        let params = Params::default();
        let ctx = Ctx {
            pos: &pos,
            actor: Direction::South,
            hand: None,
            params: &params,
            valuation: Valuation::default(),
            private: None,
        };
        let arg = |n: &str| match n {
            "has" => "(A, S)",
            "bypassed" | "denied" | "cued" | "tp" | "keycards" | "stop" | "quality" | "top5"
            | "hcp_in" | "under_game" | "cheapest_rank" | "bare" | "safe_level" | "fit"
            | "named" | "seat_vul" | "control" | "first_control" | "control_round" => "(S)",
            _ => "",
        };
        let mut exprs: Vec<String> = Vec::new();
        // The reference's `args` column says which names take arguments.
        for n in STATE_TERMS.iter().chain(SELF_ATTRS) {
            assert!(n.args.is_empty(), "{}", n.name);
            exprs.push(format!("me.{}", n.name));
            exprs.push(n.name.to_string());
        }
        for n in SELF_FUNCS.iter().chain(POSITION_FUNCS) {
            assert!(!n.args.is_empty(), "{}", n.name);
            exprs.push(format!("{}{}", n.name, arg(n.name)));
        }
        for n in SEAT_ATTRS {
            assert_eq!(n.args.is_empty(), arg(n.name).is_empty(), "{}", n.name);
            exprs.push(format!("partner.{}{}", n.name, arg(n.name)));
        }
        for n in WE_ATTRS {
            let a = if n.args.is_empty() {
                ""
            } else if n.name == "uncontrolled" {
                "(1)"
            } else if n.name == "place" {
                "(4S)"
            } else {
                "(S)"
            };
            exprs.push(format!("we.{}{a}", n.name));
        }
        for n in THEY_ATTRS {
            exprs.push(format!("they.{}{}", n.name, arg(n.name)));
        }
        for n in RELAY_ATTRS {
            if matches!(n.name, "counted" | "more" | "next" | "denial") {
                exprs.push(format!("partner.relay.{}", n.name));
            } else {
                exprs.push(format!("relay.{}", n.name));
            }
        }
        // `strength` is only compared with a band (tested with the bands).
        exprs.extend(["N", "NT"].map(String::from));
        for x in exprs {
            let e = when_of(&format!("{x} = 1 | !{x} = 1"));
            let Expr::Or { any } = &e else { panic!("{x}") };
            let mut b = Bindings::default();
            if let Err(err) = ctx.eval(&any[0], &mut b) {
                assert!(!err.contains("unknown"), "{x}: {err}");
            }
            let mut msgs = Vec::new();
            check_expr(&e, &[], &mut msgs);
            assert!(msgs.is_empty(), "{x}: {msgs:?}");
        }
    }
}

/// Knowledge narrowing is sound: a hand that satisfies every constraint a
/// seat has shown is never excluded by the ranges the constraints narrow
/// to (`knowledge::Bounds`). Random hands against constraints in HCP,
/// declarer points, total and suit points, support points, length points,
/// sums of lengths, disjunctions and negations, alone and in pairs, with
/// both valuations.
#[cfg(test)]
mod knowledge_soundness {
    use super::*;
    use bridge_types::{Hand, ScoringMethod, Vulnerability};

    fn when_of(expr: &str) -> Expr {
        let src = format!("module t \"t\"\nwhen {expr}\n  P  \"x\"\n");
        let m =
            bidspec::compile(&src, "t.bid", &bridge_card::Registry::parse("").unwrap()).unwrap();
        m.contexts[0].when.clone().unwrap()
    }

    /// A deterministic deal of 13 cards (xorshift).
    fn hand(seed: &mut u64) -> Facts {
        let mut deck: Vec<usize> = (0..52).collect();
        for i in (1..52).rev() {
            *seed ^= *seed << 13;
            *seed ^= *seed >> 7;
            *seed ^= *seed << 17;
            deck.swap(i, (*seed % (i as u64 + 1)) as usize);
        }
        let ranks = "AKQJT98765432".as_bytes();
        let mut suits: [String; 4] = Default::default();
        let mut cards: Vec<usize> = deck[..13].to_vec();
        cards.sort_unstable();
        for c in cards {
            suits[c / 13].push(ranks[c % 13] as char);
        }
        Facts::new(&Hand::from_pbn(&suits.join(".")).unwrap())
    }

    fn contains(r: Range, v: i32) -> bool {
        r.lo <= v && v <= r.hi
    }

    fn check(k: &SeatKnowledge, f: &Facts, v: Valuation, what: &str) {
        assert!(
            contains(k.hcp, f.hcp),
            "{what}: hcp {} not in {}",
            f.hcp,
            k.hcp
        );
        for s in 0..4 {
            assert!(
                contains(k.len[s], f.len[s]),
                "{what}: len {s} {:?} {k:?}",
                f.len
            );
            let tp = f.total_points(Some(s));
            assert!(
                contains(k.tp[s], tp),
                "{what}: tp {s} {tp} not in {}",
                k.tp[s]
            );
        }
        let q = [f.points_q(v), f.suit_points_q(v)];
        for (i, (r, q)) in k.pts.iter().zip(q).enumerate() {
            assert!(contains(*r, q), "{what}: pts {i} {q} not in {r}");
        }
        let dp = f.hcp + f.length_points();
        assert!(
            contains(k.dp, dp),
            "{what}: dp {dp} not in {} ({:?})",
            k.dp,
            f.len
        );
        assert!(contains(k.length_points(), f.length_points()), "{what}: lp");
        assert!(k.balanced != Tri::from_bool(!f.balanced), "{what}: balance");
        assert!(
            k.honours(0).contains(holding(f)),
            "{what}: honours {} not allowed",
            crate::honours::cards_text(holding(f))
        );
    }

    /// The hand's top honours as an `honours` holding.
    fn holding(f: &Facts) -> u16 {
        let mut m = 0;
        for s in 0..4 {
            for (r, rank) in [ACE, KING, QUEEN, JACK].into_iter().enumerate() {
                if f.has(s, rank) {
                    m |= crate::honours::card_bit(s, r);
                }
            }
        }
        m
    }

    const SHOWS: &[&str] = &[
        "hcp+length_points>=12",
        "hcp + length_points <= 11",
        "hcp+length_points=9..11",
        "length_points + hcp >= 15",
        "H>=5, hcp+length_points>=12",
        "H>=6, hcp+length_points>=19",
        "H=6, S<=3, D<=3, C<=4, hcp+length_points>=12",
        "points>=13",
        "points<=9",
        "points=10..12",
        "suit_points>=16",
        "suit_points=16..18",
        "tp(H)>=19, H>=5",
        "tp(S)=10..12, S>=4",
        "tp(D)<=8",
        "length_points>=2",
        "length_points<=0",
        "length_points=1",
        "S+H>=9",
        "S+H<=6",
        "balanced, hcp=15..17",
        "!(hcp+length_points>=12, ((S>=3, D>=3, C>=3) | hcp>=17))",
        "!(hcp+length_points=9..11)",
        "!(points>=13)",
        "!(tp(S)>=10, S>=3)",
        "(H>=5, hcp+length_points>=12) | hcp>=17",
        "(S>=5, hcp+length_points=8..16) | (H>=5, hcp+length_points=8..16)",
        "!(H>=5, hcp+length_points>=8)",
        // The minor openings: lengths shaved through the deck.
        "C>D | (C=3, D=3), H<=4 | H<C, S<=4 | S<C",
        "D>=3, D>C | D>=4, D>=C, H<=4 | H<D, S<=4 | S<D",
        "C>D, H<=4, S<=4",
        "!(S>=H, S>=D | C>=5)",
        "H>S | D=0",
        // Honours (answers to asks), alone and beside lengths and HCP.
        "keycards(S) in 1|4",
        "keycards(H) in 0|3, !has(Q,H)",
        "keycards(N) = 0, hcp >= 12",
        "has(Q,S), has(K,C), !has(K,D)",
        "controls - keycards(N) - keycards(N) - has(K,S) = 1",
        "has(Q,S) | S >= 6",
        "!has(Q,H), H <= 4",
        "quality(D) >= 2, D >= 6, hcp <= 10",
        "!(quality(S) >= 2, S >= 5)",
        "controls >= 5 | hcp <= 8",
        // `we.compete`'s readings and a pass's denial: boxes in HCP, my
        // length in our strain and in theirs (compete::Setting::condition).
        "(hcp=7..12, H=4..6, S<=2) | (hcp>=13, H>=3)",
        "!((hcp=8..20, H=4) | (hcp>=10, H>=5, S=1..2))",
        "!((hcp=7..11, H>=4, S<=1) | (hcp=12..14, H=3, S=0..2)), !(hcp>=15, S>=4)",
        // Disjunctions narrowed branch by branch against the earlier calls:
        // new minor forcing after a 1S response.
        "S>H | S>=5",
        "S>=5 | (H>=4, S>=4)",
        "!(S>=5, hcp>=15)",
        "H>=5 | (S>=4, H>=4, hcp>=8)",
    ];

    fn holds(f: &Facts, v: Valuation, e: &Expr) -> bool {
        let pos = Position::new(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
        );
        let params = Params::default();
        let ctx = Ctx {
            pos: &pos,
            actor: Direction::North,
            hand: Some(f),
            params: &params,
            valuation: v,
            private: None,
        };
        ctx.cond(e, &mut Bindings::default()) == Ok(Tri::True)
    }

    /// Positions from real auctions (RBB_POSITIONS=file.json: a list of
    /// `{id, hand, constraints}`, a seat's constraints as the engine printed
    /// them): add them in order, then every hand that satisfies all of them
    /// (the seat's own hand, and random hands) must lie inside the ranges.
    /// Does nothing without the variable.
    #[test]
    fn positions_from_real_auctions_never_exclude_a_hand_that_fits() {
        let Ok(path) = std::env::var("RBB_POSITIONS") else {
            return;
        };
        let list: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let v = Valuation::default();
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let (mut positions, mut checked, mut own, mut skipped) = (0, 0, 0, 0);
        for p in list.as_array().unwrap() {
            let id = p["id"].as_str().unwrap();
            let mut k = SeatKnowledge::with_valuation(v);
            let mut exprs = Vec::new();
            for c in p["constraints"].as_array().unwrap() {
                let text = c.as_str().unwrap();
                let src = format!("module t \"t\"\nwhen {text}\n  P  \"x\"\n");
                let Ok(m) =
                    bidspec::compile(&src, "t.bid", &bridge_card::Registry::parse("").unwrap())
                else {
                    skipped += 1;
                    continue;
                };
                let e = m.contexts[0].when.clone().unwrap();
                if k.add(e.clone()) {
                    exprs.push(e);
                }
            }
            positions += 1;
            let satisfies = |f: &Facts| exprs.iter().all(|e| holds(f, v, e));
            let mine = Facts::new(&Hand::from_pbn(p["hand"].as_str().unwrap()).unwrap());
            if satisfies(&mine) {
                own += 1;
                check(&k, &mine, v, &format!("{id}: the seat's own hand"));
            }
            for _ in 0..30000 {
                let f = hand(&mut seed);
                if crate::knowledge::is_freak(&f.dist) || !satisfies(&f) {
                    continue;
                }
                checked += 1;
                check(&k, &f, v, id);
            }
        }
        eprintln!(
            "{positions} positions, {own} own hands inside, {checked} random hands inside, {skipped} constraints unparsed"
        );
    }

    #[test]
    fn narrowing_never_excludes_a_hand_that_fits() {
        let bba = Valuation {
            nt_length: 0,
            ..Valuation::default()
        };
        let exprs: Vec<Expr> = SHOWS.iter().map(|s| when_of(s)).collect();
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        // Freak patterns are read as absent until shown (docs/BIDDING-MODEL.md
        // 3.5), so narrowing may exclude them.
        let hands: Vec<Facts> = (0..3000)
            .map(|_| hand(&mut seed))
            .filter(|f| !crate::knowledge::is_freak(&f.dist))
            .collect();
        for v in [Valuation::default(), bba] {
            let fits: Vec<Vec<bool>> = exprs
                .iter()
                .map(|e| hands.iter().map(|f| holds(f, v, e)).collect())
                .collect();
            for (i, fit) in fits.iter().enumerate() {
                assert!(fit.iter().any(|&b| b), "no hand fits {}", SHOWS[i]);
            }
            // Alone, then in pairs (the second narrowing through the first).
            for (i, e) in exprs.iter().enumerate() {
                let mut k = SeatKnowledge::with_valuation(v);
                assert!(k.add(e.clone()), "{} contradicts nothing", SHOWS[i]);
                k.add_honours(e.clone());
                for (f, _) in hands.iter().zip(&fits[i]).filter(|(_, &fit)| fit) {
                    check(&k, f, v, SHOWS[i]);
                }
                for (j, e2) in exprs.iter().enumerate() {
                    let both = |h: usize| fits[i][h] && fits[j][h];
                    let mut k2 = k.clone();
                    k2.add_honours(e2.clone());
                    if !k2.add(e2.clone()) {
                        // Rejected as a contradiction: no hand may hold both.
                        assert!(
                            !(0..hands.len()).any(both),
                            "{} then {} rejected, but a hand holds both",
                            SHOWS[i],
                            SHOWS[j]
                        );
                        continue;
                    }
                    for h in (0..hands.len()).filter(|&h| both(h)) {
                        check(
                            &k2,
                            &hands[h],
                            v,
                            &format!("{} then {}", SHOWS[i], SHOWS[j]),
                        );
                    }
                }
            }
        }
    }
}

/// `we.game` on the `cuts` model (Rick 2026-12-15): the term is the cut
/// arithmetic it replaces, for the chooser (with the hand) and for the
/// reader (resolved into ranges), so a rule moved onto it bids and reads
/// as before.
#[cfg(test)]
mod we_game {
    use super::*;
    use bridge_types::{Hand, ScoringMethod, Vulnerability};

    fn when_of(expr: &str) -> Expr {
        let src = format!("module t \"t\"\nwhen {expr}\n  P  \"x\"\n");
        let m =
            bidspec::compile(&src, "t.bid", &bridge_card::Registry::parse("").unwrap()).unwrap();
        m.contexts[0].when.clone().unwrap()
    }

    /// A deterministic deal of 13 cards (xorshift).
    fn hand(seed: &mut u64) -> Facts {
        let mut deck: Vec<usize> = (0..52).collect();
        for i in (1..52).rev() {
            *seed ^= *seed << 13;
            *seed ^= *seed >> 7;
            *seed ^= *seed << 17;
            deck.swap(i, (*seed % (i as u64 + 1)) as usize);
        }
        let ranks = "AKQJT98765432".as_bytes();
        let mut suits: [String; 4] = Default::default();
        let mut cards: Vec<usize> = deck[..13].to_vec();
        cards.sort_unstable();
        for c in cards {
            suits[c / 13].push(ranks[c % 13] as char);
        }
        Facts::new(&Hand::from_pbn(&suits.join(".")).unwrap())
    }

    /// North to call, South (partner) having shown `partner`.
    fn position(partner: &str, scoring: ScoringMethod, vul: Vulnerability) -> Position {
        let mut pos = Position::new(Direction::North, vul, scoring);
        assert!(pos.knowledge[Direction::South.to_index()].add(when_of(partner)));
        pos
    }

    /// `a` and `b` agree on 4,000 random hands, as the chooser sees them,
    /// and narrow a reader's knowledge to the same ranges.
    fn same(pos: &Position, params: &Params, a: &str, b: &str) {
        same_at(pos, params, Valuation::default(), a, b)
    }

    fn same_at(pos: &Position, params: &Params, v: Valuation, a: &str, b: &str) {
        let (ea, eb) = (when_of(a), when_of(b));
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut hits = [0usize; 2];
        for _ in 0..4000 {
            let f = hand(&mut seed);
            let ctx = Ctx {
                pos,
                actor: Direction::North,
                hand: Some(&f),
                params,
                valuation: v,
                private: None,
            };
            let mut bb = Bindings::default();
            let (ta, tb) = (ctx.cond(&ea, &mut bb), ctx.cond(&eb, &mut bb));
            assert_eq!(ta, tb, "{a} against {b} on {:?}", f.len);
            hits[usize::from(ta == Ok(Tri::True))] += 1;
        }
        assert!(
            hits[0] > 0 && hits[1] > 0,
            "{a}: one-sided over the sample {hits:?}"
        );
        let reader = Ctx {
            pos,
            actor: Direction::North,
            hand: None,
            params,
            valuation: v,
            private: None,
        };
        let narrowed = |e: &Expr| {
            let mut k = SeatKnowledge::default();
            k.add(reader.resolve(e, &mut Bindings::default()));
            (k.hcp, k.len, k.pts, k.tp, k.dp)
        };
        assert_eq!(narrowed(&ea), narrowed(&eb), "{a} read against {b}");
    }

    #[test]
    fn the_limit_raise_accept_is_game_opposite_his_middle() {
        // 1M-3M: partner's limit raise, 10-12 support points. Opener counts
        // HCP plus length and bids game from 14 (rebids.bid,
        // `game_points-11`), the middle of the raise (Rick 2026-12-02).
        let pos = position(
            "S >= 4, tp(S) >= 10, tp(S) <= 12",
            ScoringMethod::Matchpoints,
            Vulnerability::None,
        );
        let p = Params::default();
        same(
            &pos,
            &p,
            "we.game(S, mid, mid, hcp + length_points) is bid",
            "hcp + length_points >= game_points - 11",
        );
        same(
            &pos,
            &p,
            "we.game(S, mid, mid, hcp + length_points) is stop",
            "hcp + length_points <= game_points - 12",
        );
        // By role, the long hand (five spades or more opposite his four)
        // counts HCP plus length; otherwise support points against the
        // middle of his declarer points.
        let dp = pos.knowledge[Direction::South.to_index()].dp;
        let short = 25 - (dp.lo + dp.hi).div_euclid(2);
        same(
            &pos,
            &p,
            "we.game(S, mid) is bid",
            &format!("(S > 4, hcp + length_points >= 14) | (S <= 4, tp(S) >= {short})"),
        );
    }

    #[test]
    fn the_notrump_ladder_reads_his_floor_and_top() {
        // Opposite 15-17: 3NT from 10, invite with 8-9 (one-nt.bid).
        for (scoring, vul, game) in [
            (ScoringMethod::Matchpoints, Vulnerability::None, 25),
            (ScoringMethod::IMP, Vulnerability::Both, 24),
        ] {
            let pos = position("hcp >= 15, hcp <= 17", scoring, vul);
            let p = Params::default();
            // The pack's game values: 24 vulnerable at IMPs (Rick 2026-12-06).
            let v = Valuation {
                game: [25, 25, 24],
                ..Valuation::default()
            };
            assert_eq!(v.game_points(scoring == ScoringMethod::IMP, true), game);
            let g = game - 15;
            same_at(
                &pos,
                &p,
                v,
                "we.game(N, floor) is bid",
                &format!("points >= {g}"),
            );
            same_at(
                &pos,
                &p,
                v,
                "we.game(N) is try",
                &format!("points >= 8, points <= {}", g - 1),
            );
            same_at(&pos, &p, v, "we.game(N) is stop", "points <= 7");
        }
    }

    #[test]
    fn a_nominal_floor_is_a_card_parameter() {
        // Responder's notrump ladder after opener's 1NT rebid
        // (responder-rebids.bid `nt_rebid_game`): game from 25 with
        // opener at the card's 12, or his honest floor if higher.
        let pos = position(
            "hcp >= 11, hcp <= 14",
            ScoringMethod::Matchpoints,
            Vulnerability::None,
        );
        let mut p = Params::default();
        p.insert("t_nt_rebid_floor".into(), Val::Num(Range::new(12, 12)));
        same(
            &pos,
            &p,
            "we.game(N, t_nt_rebid_floor) is bid",
            "points + partner.hcp.min >= game_points | points + t_nt_rebid_floor >= game_points",
        );
        // Never below his honest floor.
        let high = position(
            "hcp >= 13, hcp <= 14",
            ScoringMethod::Matchpoints,
            Vulnerability::None,
        );
        same(
            &high,
            &p,
            "we.game(N, t_nt_rebid_floor) is bid",
            "points >= 12",
        );
    }

    #[test]
    fn the_words_and_the_arguments_are_checked() {
        let pos = position(
            "hcp >= 15, hcp <= 17",
            ScoringMethod::Matchpoints,
            Vulnerability::None,
        );
        let p = Params::default();
        let f = Facts::new(&Hand::from_pbn("KJ54.Q32.854.976").unwrap());
        let ctx = Ctx {
            pos: &pos,
            actor: Direction::North,
            hand: Some(&f),
            params: &p,
            valuation: Valuation::default(),
            private: None,
        };
        let mut b = Bindings::default();
        assert!(ctx.cond(&when_of("we.game(N) is maybe"), &mut b).is_err());
        assert!(ctx
            .cond(&when_of("we.game(N, middle) is bid"), &mut b)
            .is_err());
        assert!(ctx.cond(&when_of("we.game(N, 12) is bid"), &mut b).is_err());
        // Bare, it is not a value.
        assert!(ctx.cond(&when_of("we.game(N) = 1"), &mut b).is_err());
        // It reads my hand, so a context's `when` may not hold it.
        assert!(hand_dependent(&when_of("we.game(N) is bid"), &b));
        let mut out = Vec::new();
        hand_terms(&when_of("we.game(N) is bid"), &mut out);
        assert_eq!(out, ["`we.game`"]);
        // The term check accepts the anchor words and card parameters, and
        // refuses a number.
        for (e, ok) in [
            ("we.game(N) is bid", true),
            ("we.game(S, mid, top, hcp + length_points) is bid", true),
            ("we.game(N, t_floor) is bid", true),
            ("we.game(N, 12) is bid", false),
            ("we.game(N, likely, top, points, hcp) is bid", false),
        ] {
            let mut msgs = Vec::new();
            check_expr(&when_of(e), &["t_floor"], &mut msgs);
            assert_eq!(msgs.is_empty(), ok, "{e}: {msgs:?}");
        }
    }
}
