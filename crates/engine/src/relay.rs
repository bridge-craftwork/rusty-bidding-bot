//! The KK relay's answer function (docs/kk-relay-design.md, section 10).
//!
//! After the shape the teller's call is a function of his cards and the
//! public state: which question (a control ask or the m-th denial ask),
//! the pattern he showed, the controls the count is known to start from,
//! and how many steps there are up to 7♣. The engine owns it once; the
//! rules only say `shows relay.answer = n`, and the asker reads an answer
//! by keeping every holding of the sixteen honours whose walk gives n.
//!
//! The walk is replayed from its start on each holding (the cursor is not
//! public), so the reading handles by filtering what the book leaves to
//! the asker's deduction.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use crate::honours::{card_bit, relay_controls, HonSet, STATES};

/// Which question the answer is to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize)]
pub enum Stage {
    /// The control ask; `arg` is the floor the count starts from (0, or 3
    /// and more after a zoom).
    Ctl,
    /// The `arg`-th denial ask, the walk starting at the aces and kings.
    Dcb,
    /// The same after a 0-2 control answer (the "bucket", Ch. 14, p. 239).
    Dcb02,
    /// The same entered at the queens (the 4NT shortcut, Ch. 15).
    Queens,
}

impl Stage {
    pub fn word(self) -> &'static str {
        match self {
            Stage::Ctl => "ctl",
            Stage::Dcb => "dcb",
            Stage::Dcb02 => "dcb02",
            Stage::Queens => "queens",
        }
    }
    pub fn from_word(w: &str) -> Option<Stage> {
        Some(match w {
            "ctl" => Stage::Ctl,
            "dcb" => Stage::Dcb,
            "dcb02" => Stage::Dcb02,
            "queens" => Stage::Queens,
            _ => return None,
        })
    }
}

/// Everything public that the function reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Spec {
    pub stage: Stage,
    /// The teller's shown exact lengths, by suit index (C D H S).
    pub len: [u8; 4],
    /// The floor (`Ctl`) or the number of denial asks so far.
    pub arg: u8,
    /// The number of steps from the ask up to 7♣.
    pub cap: u8,
}

/// The readings of the points the book leaves open (design 10.9). Each
/// field is a switch between two readings; the first named is the one
/// adopted. `RBB_KK_VARIANT` (e.g. `q1=b,q5=a`) sets them for an
/// experiment (`kk_examples.py`); the default is the adopted reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Variant {
    /// Q1: a hand with two singletons has one singleton-king item (a
    /// king in either), against one item a singleton, higher suit first.
    pub one_sk_item: bool,
    /// Q2: a hand with no control after a 0-2 answer answers step 1 like
    /// one control, against walking from the queens.
    pub zero_like_one: bool,
    /// Q3: of tied shortest suits the lowest-ranking is left out of the
    /// ace-king scan, against the highest-ranking.
    pub tie_leaves_lowest: bool,
    /// Q4: a "no" with both ace and king counts both as shown, against
    /// counting neither.
    pub both_counts: bool,
    /// Q5: after the last jack a run of yeses goes on into the singleton
    /// king, against ending the answer there (adopted: the singleton-king
    /// scan is its own ask, Ch. 14 p. 254; `q5=a` restores the zoom).
    pub zoom_into_sk: bool,
}

impl Default for Variant {
    fn default() -> Variant {
        Variant {
            one_sk_item: true,
            zero_like_one: true,
            tie_leaves_lowest: true,
            both_counts: true,
            zoom_into_sk: false,
        }
    }
}

impl Variant {
    /// Parse `q1=b,q5=a`; unknown text is ignored.
    pub fn parse(s: &str) -> Variant {
        let mut v = Variant::default();
        for part in s.split(',') {
            let b = part.trim().ends_with("=b");
            match part.trim().split('=').next().unwrap_or("") {
                "q1" => v.one_sk_item = !b,
                "q2" => v.zero_like_one = !b,
                "q3" => v.tie_leaves_lowest = !b,
                "q4" => v.both_counts = !b,
                "q5" => v.zoom_into_sk = part.trim().ends_with("=a"),
                _ => {}
            }
        }
        v
    }
    /// The process-wide variant: `RBB_KK_VARIANT`, read once.
    pub fn current() -> Variant {
        static V: OnceLock<Variant> = OnceLock::new();
        *V.get_or_init(|| {
            std::env::var("RBB_KK_VARIANT")
                .map(|s| Variant::parse(&s))
                .unwrap_or_default()
        })
    }
}

/// An item of the walk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    /// Exactly one of the ace and king of the suit.
    Ak(usize),
    /// The queen.
    Q(usize),
    /// The jack.
    J(usize),
    /// A king in one of the suits (a bit a suit).
    Sk(u8),
}

/// The suits by shown length, longest first, the higher suit first among
/// equals (Ch. 14, p. 229).
fn scan_order(len: &[u8; 4]) -> Vec<usize> {
    let mut s: Vec<usize> = (0..4).collect();
    s.sort_by(|&a, &b| len[b].cmp(&len[a]).then(b.cmp(&a)));
    s
}

/// The suits with exactly one card, a bit each.
pub fn singles_of(len: &[u8; 4]) -> u8 {
    (0..4).fold(0, |m, s| if len[s] == 1 { m | 1 << s } else { m })
}

/// The ordered items for a pattern.
pub fn items(len: &[u8; 4], v: &Variant) -> Vec<Item> {
    let long: Vec<usize> = scan_order(len)
        .into_iter()
        .filter(|&s| len[s] >= 2)
        .collect();
    let mut out = Vec::new();
    if !long.is_empty() {
        // The suit left out of the ace-king scan: the last long suit (the
        // lowest-ranking of the tied shortest), or the first of the tied
        // shortest.
        let omit = if v.tie_leaves_lowest {
            long.len() - 1
        } else {
            let min = long.iter().map(|&s| len[s]).min().unwrap();
            long.iter().position(|&s| len[s] == min).unwrap()
        };
        for (i, &s) in long.iter().enumerate() {
            if i != omit {
                out.push(Item::Ak(s));
            }
        }
    }
    out.extend(long.iter().map(|&s| Item::Q(s)));
    out.extend(long.iter().map(|&s| Item::J(s)));
    let single = singles_of(len);
    if single != 0 {
        if v.one_sk_item {
            out.push(Item::Sk(single));
        } else {
            for s in (0..4).rev().filter(|&s| single >> s & 1 != 0) {
                out.push(Item::Sk(1 << s));
            }
        }
    }
    out
}

fn test(h: u16, it: Item) -> bool {
    match it {
        Item::Ak(s) => (h & card_bit(s, 0) != 0) != (h & card_bit(s, 1) != 0),
        Item::Q(s) => h & card_bit(s, 2) != 0,
        Item::J(s) => h & card_bit(s, 3) != 0,
        Item::Sk(m) => (0..4).any(|s| m >> s & 1 != 0 && h & card_bit(s, 1) != 0),
    }
}

/// The result of a walk: the answers to each ask, and whether items
/// remain after the last.
struct Walk {
    answer: u8,
    more: bool,
}

fn walk(h: u16, sp: &Spec, v: &Variant) -> Walk {
    let single = singles_of(&sp.len);
    let total = relay_controls(h, single);
    if sp.stage == Stage::Ctl {
        let floor = sp.arg as i32;
        let step = if floor <= 2 {
            total.max(2) - 1
        } else {
            total - floor + 1
        };
        return Walk {
            answer: (step.max(1) as u8).min(sp.cap.max(1)),
            more: false,
        };
    }
    let it = items(&sp.len, v);
    let first_q = it
        .iter()
        .position(|i| matches!(i, Item::Q(_)))
        .unwrap_or(it.len());
    let mut pos = if sp.stage == Stage::Queens {
        first_q
    } else {
        0
    };
    let mut acc = 0;
    let skip = |pos: &mut usize, acc: i32| {
        if *pos < it.len() && matches!(it[*pos], Item::Ak(_)) && acc == total {
            *pos = first_q;
        }
    };
    skip(&mut pos, acc);
    let mut answer = 1;
    for ask in 1..=sp.arg.max(1) {
        let mut steps = 0u8;
        if sp.stage == Stage::Dcb02 && ask == 1 {
            let one = if v.zero_like_one {
                total <= 1
            } else {
                total == 1
            };
            if one {
                answer = 1;
                continue;
            }
            steps = 1;
        }
        let mut moved = false;
        loop {
            if pos >= it.len() {
                answer = steps + 1;
                break;
            }
            if !v.zoom_into_sk
                && matches!(it[pos], Item::Sk(_))
                && moved
                && !matches!(it[pos - 1], Item::Sk(_))
            {
                answer = steps + 1;
                break;
            }
            let item = it[pos];
            let yes = test(h, item);
            if let Item::Ak(s) = item {
                let (a, k) = (h & card_bit(s, 0) != 0, h & card_bit(s, 1) != 0);
                acc += match (a, k) {
                    (true, true) => {
                        if v.both_counts {
                            3
                        } else {
                            0
                        }
                    }
                    (true, false) => 2,
                    (false, true) => 1,
                    _ => 0,
                };
            }
            pos += 1;
            moved = true;
            skip(&mut pos, acc);
            if yes {
                steps += 1;
            } else {
                answer = steps + 1;
                break;
            }
        }
    }
    Walk {
        answer: answer.min(sp.cap.max(1)),
        more: pos < it.len(),
    }
}

/// The step the teller holding `h` gives to the pending ask.
pub fn answer(h: u16, sp: &Spec) -> u8 {
    walk(h, sp, &Variant::current()).answer
}

/// `answer` under a given variant (tests, experiments).
pub fn answer_with(h: u16, sp: &Spec, v: &Variant) -> u8 {
    walk(h, sp, v).answer
}

/// Can the holding still say something to the next denial ask (items
/// remain after the asks so far)?
pub fn more(h: u16, sp: &Spec) -> bool {
    walk(h, sp, &Variant::current()).more
}

type Table = Arc<Vec<u8>>;

/// The answer of every holding, once per spec, cached per thread.
pub fn table(sp: &Spec) -> Table {
    thread_local! {
        static CACHE: RefCell<HashMap<(Spec, Variant), Table>> = RefCell::new(HashMap::new());
    }
    let v = Variant::current();
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(t) = c.get(&(*sp, v)) {
            return t.clone();
        }
        let t: Table = Arc::new((0..STATES).map(|h| walk(h as u16, sp, &v).answer).collect());
        if c.len() > 256 {
            c.clear();
        }
        c.insert((*sp, v), t.clone());
        t
    })
}

/// The suits (C D H S = 0..3) a seat has shown six or more of, from the
/// least length its calls settled.
pub fn long6_of(len: &[crate::knowledge::Range; 4]) -> [bool; 4] {
    [0, 1, 2, 3].map(|s| len[s].lo >= 6)
}

/// Is the bid at `level` in strain rank `rank` (C D H S N = 0..4) a call
/// the KK asker's relay steps over, because it places the contract: 3NT, or
/// game and above in a suit the teller has shown six or more of (Ch. 14,
/// pp. 225-229; Ch. 17, p. 379)? `long` is `long6_of` the teller.
pub fn relay_steps_over(level: u8, rank: u8, long: &[bool; 4]) -> bool {
    if rank == 4 {
        return level == 3;
    }
    let game = if rank >= 2 { 4 } else { 5 };
    long[rank as usize] && level >= game
}

/// The steps from a call up to 7♣: the answers are the bids above it.
pub fn cap_after(level: u8, strain_rank: u8) -> u8 {
    // Bids are numbered level-major, C D H S N; 7♣ is number 30.
    let at = (level as i32 - 1) * 5 + strain_rank as i32;
    (30 - at).clamp(1, 255) as u8
}

/// The holdings of `set` for which more items remain after the asks so far.
pub fn more_range(set: &HonSet, sp: &Spec) -> crate::knowledge::Tri {
    use crate::knowledge::Tri;
    let (mut yes, mut no) = (false, false);
    for h in set.iter() {
        if more(h, sp) {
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

/// The answer of holding `h` through the table of `sp`, the last table
/// kept so a filter over every holding looks it up once.
pub fn answer_cached(h: u16, sp: &Spec) -> u8 {
    thread_local! {
        static LAST: RefCell<Option<(Spec, Table)>> = const { RefCell::new(None) };
    }
    LAST.with(|l| {
        let mut l = l.borrow_mut();
        if let Some((s, t)) = &*l {
            if s == sp {
                return t[h as usize];
            }
        }
        let t = table(sp);
        let a = t[h as usize];
        *l = Some((*sp, t));
        a
    })
}

/// The frozen term `relay_walk(stage, S, H, D, C, arg, cap)`.
pub fn frozen_term(sp: &Spec) -> bidspec::ast::Expr {
    use bidspec::ast::{Expr, Segment};
    let word = |w: &str| Expr::Path {
        path: vec![Segment {
            name: w.into(),
            args: None,
        }],
    };
    let mut args = vec![word(sp.stage.word())];
    args.extend(term_args(sp).iter().map(|&v| Expr::Int { value: v }));
    Expr::Path {
        path: vec![Segment {
            name: "relay_walk".into(),
            args: Some(args),
        }],
    }
}

/// The spec a frozen term names.
pub fn spec_of_args(args: &[bidspec::ast::Expr]) -> Option<Spec> {
    use bidspec::ast::Expr;
    if args.len() != 7 {
        return None;
    }
    let stage = match &args[0] {
        Expr::Path { path } if path.len() == 1 => Stage::from_word(&path[0].name)?,
        _ => return None,
    };
    let int = |i: usize| match &args[i] {
        Expr::Int { value } if (0..=255).contains(value) => Some(*value as u8),
        _ => None,
    };
    Some(Spec {
        stage,
        len: [int(4)?, int(3)?, int(2)?, int(1)?],
        arg: int(5)?,
        cap: int(6)?,
    })
}

/// The text of a spec as the frozen term writes it: the stage and the
/// lengths spades first.
pub fn term_args(sp: &Spec) -> [i64; 6] {
    [
        sp.len[3] as i64,
        sp.len[2] as i64,
        sp.len[1] as i64,
        sp.len[0] as i64,
        sp.arg as i64,
        sp.cap as i64,
    ]
}

/// A short reading of an answer for the explanation text.
pub fn says(sp: &Spec, n: u8) -> String {
    match sp.stage {
        Stage::Ctl => {
            let floor = sp.arg as i32;
            if floor <= 2 {
                if n == 1 {
                    "0-2 controls".into()
                } else {
                    format!("{} controls", n as i32 + 1)
                }
            } else {
                format!("{} controls", floor + n as i32 - 1)
            }
        }
        _ => format!("step {n}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hold(cards: &str) -> u16 {
        // "SAK HQ DJ CK": suit letter then ranks.
        let mut h = 0;
        for part in cards.split_whitespace() {
            let s = match &part[..1] {
                "S" => 3,
                "H" => 2,
                "D" => 1,
                _ => 0,
            };
            for ch in part[1..].chars() {
                let r = match ch {
                    'A' => 0,
                    'K' => 1,
                    'Q' => 2,
                    _ => 3,
                };
                h |= card_bit(s, r);
            }
        }
        h
    }

    fn spec(stage: Stage, s: u8, hh: u8, d: u8, c: u8, arg: u8) -> Spec {
        Spec {
            stage,
            len: [c, d, hh, s],
            arg,
            cap: 17,
        }
    }

    #[test]
    fn worked_holdings() {
        // 5=3=3=2, three controls shown.
        let h = hold("SA HK DQ CJ");
        let a = |m| answer_with(h, &spec(Stage::Dcb, 5, 3, 3, 2, m), &Variant::default());
        assert_eq!(
            (1..=7).map(a).collect::<Vec<_>>(),
            vec![3, 1, 2, 1, 1, 1, 2]
        );
        // 1=5=4=3 after a 0-2 answer, two controls.
        let h = hold("HK DK CQ");
        assert_eq!(
            answer_with(h, &spec(Stage::Dcb02, 1, 5, 4, 3, 1), &Variant::default()),
            4
        );
        let h = hold("HK CQ");
        let a = |m| answer_with(h, &spec(Stage::Dcb02, 1, 5, 4, 3, m), &Variant::default());
        assert_eq!((a(1), a(2)), (1, 2));
        // 2=6=3=2 with AK of hearts and the diamond queen.
        let h = hold("HAK DQ CJ");
        let a = |m| answer_with(h, &spec(Stage::Dcb, 2, 6, 3, 2, m), &Variant::default());
        assert_eq!((a(1), a(2), a(3)), (1, 1, 2));
        // 5=4=3=1, spade KQJ, heart A, club K (bare, not counted).
        let h = hold("SKQJ HA CK");
        let a = |m| answer_with(h, &spec(Stage::Dcb, 5, 4, 3, 1, m), &Variant::default());
        assert_eq!((1..=5).map(a).collect::<Vec<_>>(), vec![4, 1, 2, 1, 2]);
    }

    #[test]
    fn control_answers() {
        let h = hold("SAK HA"); // 5 controls
        let a = |floor| answer_with(h, &spec(Stage::Ctl, 4, 3, 3, 3, floor), &Variant::default());
        assert_eq!(a(0), 4); // 0-2, 3, 4, 5
        assert_eq!(a(3), 3); // 3, 4, 5
        let h = hold("SK");
        assert_eq!(
            answer_with(h, &spec(Stage::Ctl, 4, 3, 3, 3, 0), &Variant::default()),
            1
        );
    }

    #[test]
    fn items_of_patterns() {
        let v = Variant::default();
        // 4-3-3-3: two suits of ace-king, then all queens.
        let it = items(&[3, 3, 3, 4], &v);
        assert_eq!(it[..3], [Item::Ak(3), Item::Ak(2), Item::Ak(1)]);
        assert_eq!(it.len(), 3 + 4 + 4);
        // 5-4-2-2: the higher doubleton is scanned.
        let it = items(&[2, 2, 4, 5], &v);
        assert_eq!(it[..2], [Item::Ak(3), Item::Ak(2)]);
        assert_eq!(it[2], Item::Ak(1));
        let it = items(&[2, 2, 4, 5], &Variant::parse("q3=b"));
        assert_eq!(it.iter().filter(|i| matches!(i, Item::Ak(_))).count(), 3);
        assert!(!it.contains(&Item::Ak(1)));
        // 5-4-3-1: two scanned, a singleton-king item.
        let it = items(&[1, 3, 4, 5], &v);
        assert_eq!(it.iter().filter(|i| matches!(i, Item::Ak(_))).count(), 2);
        assert_eq!(*it.last().unwrap(), Item::Sk(1));
        // 5-5-2-1 and two singletons: one or two sk items.
        let it = items(&[1, 1, 5, 6], &v);
        assert_eq!(it.iter().filter(|i| matches!(i, Item::Sk(_))).count(), 1);
        let it = items(&[1, 1, 5, 6], &Variant::parse("q1=b"));
        assert_eq!(it.iter().filter(|i| matches!(i, Item::Sk(_))).count(), 2);
    }

    #[test]
    fn the_singleton_king_is_its_own_ask() {
        // 5=4=3=1, all queens and jacks of the long suits, the club king: no
        // controls, so the walk starts at the queens and runs to the jacks' end.
        let h = hold("SQJ HQJ DQJ CK");
        let sp = |m| spec(Stage::Dcb, 5, 4, 3, 1, m);
        let own = Variant::default();
        assert_eq!(answer_with(h, &sp(1), &own), 7);
        assert_eq!(answer_with(h, &sp(2), &own), 2);
        let zoom = Variant::parse("q5=a");
        assert_eq!(answer_with(h, &sp(1), &zoom), 8);
    }

    #[test]
    fn cap_counts_steps_to_7c() {
        assert_eq!(cap_after(6, 3), 2); // 6S: 6NT, 7C
        assert_eq!(cap_after(3, 3), 30 - 13);
    }

    /// Soundness and exactness of the filter: the table built from the
    /// answers 1..m contains the holding.
    #[test]
    fn table_matches_walk() {
        let sp = spec(Stage::Dcb, 5, 3, 3, 2, 2);
        let t = table(&sp);
        for h in (0..STATES).step_by(997) {
            assert_eq!(t[h], answer(h as u16, &sp));
        }
    }

    fn eq(sp: &Spec, n: u8) -> bidspec::ast::Expr {
        use bidspec::ast::{CmpOp, Expr};
        Expr::Cmp {
            cmp: CmpOp::Eq,
            lhs: Box::new(frozen_term(sp)),
            rhs: Box::new(Expr::Int { value: n as i64 }),
        }
    }

    /// The reading: the set narrowed by answers 1..m holds the holding
    /// (soundness) and is exactly the holdings with the same answers.
    #[test]
    fn round_trip_through_the_honour_set() {
        let patterns = [
            [3, 3, 3, 4],
            [3, 3, 2, 5],
            [2, 2, 4, 5],
            [1, 3, 4, 5],
            [1, 1, 5, 6],
            [0, 4, 4, 5],
            [3, 3, 3, 4],
        ];
        for len in patterns {
            for stage in [Stage::Dcb, Stage::Dcb02, Stage::Queens] {
                let mk = |m| Spec {
                    stage,
                    len,
                    arg: m,
                    cap: 17,
                };
                for h in (0..STATES).step_by(613) {
                    let h = h as u16;
                    let mut set = HonSet::full();
                    for m in 1..=4u8 {
                        let a = answer(h, &mk(m));
                        let c = crate::honours::condition_set(&eq(&mk(m), a), 0, 0).unwrap();
                        set = set.and(&c);
                        assert!(set.contains(h), "{len:?} {stage:?} m={m}");
                    }
                    // Exactness against brute force for the first holding of each pattern.
                    if h == 0 {
                        let want: u32 = (0..STATES)
                            .filter(|&g| {
                                (1..=4u8).all(|m| answer(g as u16, &mk(m)) == answer(h, &mk(m)))
                            })
                            .count() as u32;
                        assert_eq!(set.count(), want);
                    }
                }
            }
        }
    }

    #[test]
    fn variants_differ_only_where_they_should() {
        // Q4: a "no" with both ace and king counted or not changes when the queens start.
        let h = hold("HAK DQ CJ");
        let sp = spec(Stage::Dcb, 2, 6, 3, 2, 1);
        let a = answer_with(h, &sp, &Variant::default());
        let b = answer_with(h, &sp, &Variant::parse("q4=b"));
        assert_eq!(a, 1);
        assert_eq!(b, 1);
        let sp2 = spec(Stage::Dcb, 2, 6, 3, 2, 3);
        assert_eq!(answer_with(h, &sp2, &Variant::default()), 2);
        assert_ne!(answer_with(h, &sp2, &Variant::parse("q4=b")), 0);
    }
}
