//! Relay answers: the teller's call as a function of his cards and the
//! public state, read from a pack's answer scheme (`scheme.rs`, rule
//! language 11; docs/CONTRACT.md "Relay answers").
//!
//! After the shape the teller's call depends on which question is pending
//! (a count ask or the m-th walk ask), the pattern he showed, the count the
//! answer starts from, and how many steps there are up to the scheme's cap.
//! The engine owns the function once; the rules only say `shows
//! relay.answer = n`, and the asker reads an answer by keeping every
//! holding of the sixteen honours whose walk gives n.
//!
//! The walk is replayed from its start on each holding (the cursor is not
//! public), so the reading handles by filtering what the scheme leaves to
//! the asker's deduction.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use crate::honours::{HonSet, STATES};

pub mod check;
pub mod list;
pub mod scheme;
mod walk;

pub use list::AnswerList;
pub use scheme::{get, register, registry, Answer, Item, Scheme, Schemes};
pub use walk::walk;

/// Everything public that the function reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Spec {
    /// The scheme, by registry id.
    pub scheme: u16,
    /// The stage, as its index in the scheme.
    pub stage: u8,
    /// The teller's shown exact lengths, by suit index (C D H S).
    pub len: [u8; 4],
    /// The floor (a count stage) or the number of walk asks so far.
    pub arg: u8,
    /// The number of steps from the ask up to the scheme's cap.
    pub cap: u8,
}

/// The step the teller holding `h` gives to the pending ask.
pub fn answer(h: u16, sp: &Spec) -> u8 {
    walk(h, sp).0
}

/// Can the holding still say something to the next walk ask (items remain
/// after the asks so far)?
pub fn more(h: u16, sp: &Spec) -> bool {
    walk(h, sp).1
}

type Table = Arc<Vec<u8>>;

/// The answer of every holding, once per spec, cached per thread.
pub fn table(sp: &Spec) -> Table {
    thread_local! {
        static CACHE: RefCell<HashMap<Spec, Table>> = RefCell::new(HashMap::new());
    }
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(t) = c.get(sp) {
            return t.clone();
        }
        let s = scheme::get(sp.scheme).expect("a spec names a registered scheme");
        let items = walk::items_for(&s, sp);
        let t: Table = Arc::new(
            (0..STATES)
                .map(|h| walk::walk_in(&s, h as u16, sp, &items).0)
                .collect(),
        );
        if c.len() > 256 {
            c.clear();
        }
        c.insert(*sp, t.clone());
        t
    })
}

/// The suits (C D H S = 0..3) a seat has shown six or more of, from the
/// least length its calls settled.
pub fn long6_of(len: &[crate::knowledge::Range; 4]) -> [bool; 4] {
    [0, 1, 2, 3].map(|s| len[s].lo >= 6)
}

/// Is the bid at `level` in strain rank `rank` (C D H S N = 0..4) game or
/// above in a suit the teller has shown six or more of (`long6`, the
/// language-10 strain form of a step skip)? `long` is [`long6_of`] the
/// teller.
pub fn long6_game(level: u8, rank: u8, long: &[bool; 4]) -> bool {
    if rank == 4 {
        return false;
    }
    let game = if rank >= 2 { 4 } else { 5 };
    long[rank as usize] && level >= game
}

/// The asker's next relay after the bid `after`: the cheapest bid above it the
/// scheme does not step over. Bids are numbered level-major, C D H S N from 0
/// (1C); `long` is [`long6_of`] the teller.
pub fn next_step(s: &Scheme, after: i32, long: &[bool; 4]) -> Option<i32> {
    (after + 1..35).find(|&m| !s.steps_over((m / 5 + 1) as u8, (m % 5) as u8, long))
}

/// The holdings of `set` for which more items remain after the asks so far.
pub fn more_range(set: &HonSet, sp: &Spec) -> crate::knowledge::Tri {
    use crate::knowledge::Tri;
    let s = scheme::get(sp.scheme).expect("a spec names a registered scheme");
    let items = walk::items_for(&s, sp);
    let (mut yes, mut no) = (false, false);
    for h in set.iter() {
        if walk::walk_in(&s, h, sp, &items).1 {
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

/// The frozen term `relay_walk(stage, S, H, D, C, arg, cap, scheme)`: the
/// stage by its word.
pub fn frozen_term(sp: &Spec) -> bidspec::ast::Expr {
    use bidspec::ast::{Expr, Segment};
    let word = scheme::get(sp.scheme)
        .map(|s| s.stage_word(sp.stage).to_string())
        .unwrap_or_default();
    let mut args = vec![Expr::Path {
        path: vec![Segment {
            name: word,
            args: None,
        }],
    }];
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
    if args.len() != 8 {
        return None;
    }
    let int = |i: usize, max: i64| match &args[i] {
        Expr::Int { value } if (0..=max).contains(value) => Some(*value),
        _ => None,
    };
    let id = int(7, u16::MAX as i64)? as u16;
    let sch = scheme::get(id)?;
    let stage = match &args[0] {
        Expr::Path { path } if path.len() == 1 => sch.stage_by_word(&path[0].name)?,
        _ => return None,
    };
    let b = |i: usize| int(i, 255).map(|v| v as u8);
    Some(Spec {
        scheme: id,
        stage,
        len: [b(4)?, b(3)?, b(2)?, b(1)?],
        arg: b(5)?,
        cap: b(6)?,
    })
}

/// The text of a spec as the frozen term writes it after the stage word:
/// the lengths spades first, the argument, the cap and the scheme.
pub fn term_args(sp: &Spec) -> [i64; 7] {
    [
        sp.len[3] as i64,
        sp.len[2] as i64,
        sp.len[1] as i64,
        sp.len[0] as i64,
        sp.arg as i64,
        sp.cap as i64,
        sp.scheme as i64,
    ]
}

/// The engine's test scheme (tests/fixtures/relay/walk.scheme.toml).
#[cfg(test)]
pub(crate) mod testing {
    use super::*;

    pub const FIXTURE: &str = include_str!("../../tests/fixtures/relay/walk.scheme.toml");

    pub fn scheme() -> Scheme {
        Scheme::from_toml(FIXTURE, "walk.scheme.toml").unwrap()
    }

    /// The registry id of the fixture with the adopted readings.
    pub fn id() -> u16 {
        static ID: std::sync::OnceLock<u16> = std::sync::OnceLock::new();
        *ID.get_or_init(|| register(scheme()))
    }

    /// The fixture's module parameters: the scheme id under its key.
    pub fn params() -> crate::eval::Params {
        let mut p = crate::eval::Params::default();
        p.insert(
            crate::eval::RELAY_PARAM.to_string(),
            crate::eval::Val::Num(crate::knowledge::Range::point(id() as i32)),
        );
        p
    }

    /// The fixture's `Schemes`, as a rule set carries them.
    pub fn schemes() -> Schemes {
        Schemes::new(vec![("walk.scheme.toml".into(), scheme())]).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::honours::card_bit;

    /// The fixture with the given variants chosen, registered.
    fn id_with(picks: &[(&str, &str)]) -> u16 {
        register(testing::scheme().with_variants(picks))
    }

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

    fn spec_in(id: u16, stage: &str, s: u8, hh: u8, d: u8, c: u8, arg: u8) -> Spec {
        Spec {
            scheme: id,
            stage: get(id).unwrap().stage_by_word(stage).unwrap(),
            len: [c, d, hh, s],
            arg,
            cap: 17,
        }
    }

    fn spec(stage: &str, s: u8, hh: u8, d: u8, c: u8, arg: u8) -> Spec {
        spec_in(testing::id(), stage, s, hh, d, c, arg)
    }

    #[test]
    fn worked_holdings() {
        // 5=3=3=2, three controls shown.
        let h = hold("SA HK DQ CJ");
        let a = |m| answer(h, &spec("walk", 5, 3, 3, 2, m));
        assert_eq!(
            (1..=7).map(a).collect::<Vec<_>>(),
            vec![3, 1, 2, 1, 1, 1, 2]
        );
        // 1=5=4=3 after a 0-2 answer, two controls.
        let h = hold("HK DK CQ");
        assert_eq!(answer(h, &spec("walk02", 1, 5, 4, 3, 1)), 4);
        let h = hold("HK CQ");
        let a = |m| answer(h, &spec("walk02", 1, 5, 4, 3, m));
        assert_eq!((a(1), a(2)), (1, 2));
        // 2=6=3=2 with AK of hearts and the diamond queen.
        let h = hold("HAK DQ CJ");
        let a = |m| answer(h, &spec("walk", 2, 6, 3, 2, m));
        assert_eq!((a(1), a(2), a(3)), (1, 1, 2));
        // 5=4=3=1, spade KQJ, heart A, club K (bare, not counted).
        let h = hold("SKQJ HA CK");
        let a = |m| answer(h, &spec("walk", 5, 4, 3, 1, m));
        assert_eq!((1..=5).map(a).collect::<Vec<_>>(), vec![4, 1, 2, 1, 2]);
    }

    #[test]
    fn control_answers() {
        let h = hold("SAK HA"); // 5 controls
        let a = |floor| answer(h, &spec("count0", 4, 3, 3, 3, floor));
        assert_eq!(a(0), 4); // 0-2, 3, 4, 5
        assert_eq!(a(3), 3); // 3, 4, 5
        let h = hold("SK");
        assert_eq!(answer(h, &spec("count0", 4, 3, 3, 3, 0)), 1);
    }

    /// The items of a pattern as (group kind index, suits).
    fn shape(it: &[Item]) -> Vec<(u8, u8)> {
        it.iter().map(|i| (i.group, i.suits)).collect()
    }

    #[test]
    fn items_of_patterns() {
        const AK: u8 = 0;
        const SK: u8 = 3;
        let sch = testing::scheme();
        let count = |it: &[Item], g: u8| it.iter().filter(|i| i.group == g).count();
        // 4-3-3-3: two suits of ace-king, then all queens.
        let it = sch.items(&[3, 3, 3, 4]);
        assert_eq!(shape(&it[..3]), [(AK, 8), (AK, 4), (AK, 2)]);
        assert_eq!(it.len(), 3 + 4 + 4);
        // 5-4-2-2: the higher doubleton is scanned.
        let it = sch.items(&[2, 2, 4, 5]);
        assert_eq!(shape(&it[..2]), [(AK, 8), (AK, 4)]);
        assert_eq!(it[2].group, AK);
        assert_eq!(it[2].suits, 2);
        let b = testing::scheme().with_variants(&[("q3", "b")]);
        let it = b.items(&[2, 2, 4, 5]);
        assert_eq!(count(&it, AK), 3);
        assert!(!it.contains(&Item {
            group: AK,
            suits: 1 << 1
        }));
        // 5-4-3-1: two scanned, a singleton-king item.
        let it = sch.items(&[1, 3, 4, 5]);
        assert_eq!(count(&it, AK), 2);
        assert_eq!(
            *it.last().unwrap(),
            Item {
                group: SK,
                suits: 1
            }
        );
        // 5-5-2-1 and two singletons: one or two sk items.
        let it = sch.items(&[1, 1, 5, 6]);
        assert_eq!(count(&it, SK), 1);
        let it = b.with_variants(&[("q1", "b")]).items(&[1, 1, 5, 6]);
        assert_eq!(count(&it, SK), 2);
    }

    #[test]
    fn the_singleton_king_is_its_own_ask() {
        // 5=4=3=1, all queens and jacks of the long suits, the club king: no
        // controls, so the walk starts at the queens and runs to the jacks' end.
        let h = hold("SQJ HQJ DQJ CK");
        let sp = |id, m| spec_in(id, "walk", 5, 4, 3, 1, m);
        let own = testing::id();
        assert_eq!(answer(h, &sp(own, 1)), 7);
        assert_eq!(answer(h, &sp(own, 2)), 2);
        let zoom = id_with(&[("q5", "a")]);
        assert_eq!(answer(h, &sp(zoom, 1)), 8);
    }

    #[test]
    fn cap_counts_steps_to_the_last_bid() {
        let sch = testing::scheme();
        assert_eq!(sch.cap_after(6, 3), 2); // 6S: 6NT, 7C
        assert_eq!(sch.cap_after(3, 3), 30 - 13);
    }

    /// Soundness and exactness of the filter: the table built from the
    /// answers 1..m contains the holding.
    #[test]
    fn table_matches_walk() {
        let sp = spec("walk", 5, 3, 3, 2, 2);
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
        let id = testing::id();
        for len in patterns {
            for stage in ["walk", "walk02", "walk_q"] {
                let st = get(id).unwrap().stage_by_word(stage).unwrap();
                let mk = |m| Spec {
                    scheme: id,
                    stage: st,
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
        let b = id_with(&[("q4", "b")]);
        let sp = |id, m| spec_in(id, "walk", 2, 6, 3, 2, m);
        assert_eq!(answer(h, &sp(testing::id(), 1)), 1);
        assert_eq!(answer(h, &sp(b, 1)), 1);
        assert_eq!(answer(h, &sp(testing::id(), 3)), 2);
        assert_ne!(answer(h, &sp(b, 3)), 0);
    }

    #[test]
    fn frozen_term_round_trips() {
        for (stage, len, arg) in [
            ("count0", [3, 3, 3, 4], 0),
            ("count0", [3, 3, 3, 4], 5),
            ("walk", [1, 3, 4, 5], 3),
            ("walk02", [2, 2, 4, 5], 2),
            ("walk_q", [0, 4, 4, 5], 1),
        ] {
            let sp = spec("walk", len[3], len[2], len[1], len[0], arg);
            let sp = Spec {
                stage: get(sp.scheme).unwrap().stage_by_word(stage).unwrap(),
                ..sp
            };
            let bidspec::ast::Expr::Path { path } = frozen_term(&sp) else {
                panic!("not a path")
            };
            assert_eq!(path[0].name, "relay_walk");
            assert_eq!(spec_of_args(path[0].args.as_ref().unwrap()), Some(sp));
        }
    }

    #[test]
    fn the_scheme_file_is_checked() {
        let bad = |from: &str, to: &str| {
            let text = testing::FIXTURE.replace(from, to);
            assert!(text != testing::FIXTURE, "{from} not in the fixture");
            Scheme::from_toml(&text, "x.toml").unwrap_err()
        };
        assert!(bad("lump = 2", "lumps = 2").contains("unknown field"));
        assert!(bad("cap = \"7C\"", "cap = \"8C\"").contains("cap"));
        assert!(bad("kind = \"q\"\nsuits", "kind = \"ak\"\nsuits").contains("twice"));
        assert!(bad("when_tallied = \"q\"", "when_tallied = \"zz\"").contains("zz"));
        assert!(bad("word = \"walk_q\"", "word = \"walk\"").contains("twice"));
        assert!(bad("floor_from = 3", "floor_from = \"3\"").contains("invalid type"));
        assert!(bad(
            "{ field = \"group.sk.one_item\"",
            "{ field = \"group.sk.nope\""
        )
        .contains("q1"));
        assert!(bad("test = { has = \"Q\" }", "test = { has = \"X\" }").contains("rank"));
    }
}
