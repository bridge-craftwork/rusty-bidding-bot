//! The generic walker: a relay answer as a function of the teller's
//! holding, from a [`Scheme`]'s data (docs/kk-relay-design.md, section 10,
//! for the one scheme written so far).
//!
//! After the shape the answer is a function of his cards and the public
//! state: which stage asks (a count or a walk), the pattern he showed, the
//! count the walk starts from, and how many steps there are up to the
//! cap. The walk is replayed from its start on each holding (the cursor is
//! not public), so the reading handles by filtering what the scheme
//! leaves to the asker's deduction.

use super::scheme::{Answer, Item, Scheme};
use super::Spec;

/// The step the holding `h` gives to the ask `sp` names, and whether items
/// remain after the asks so far. The scheme is the registry's `sp.scheme`.
pub fn walk(h: u16, sp: &Spec) -> (u8, bool) {
    let s = super::scheme::get(sp.scheme).expect("a spec names a registered scheme");
    let items = items_for(&s, sp);
    walk_in(&s, h, sp, &items)
}

/// The items of the walk `sp` asks about (none for a count).
pub(super) fn items_for(s: &Scheme, sp: &Spec) -> Vec<Item> {
    if s.answer_of(sp.stage) == Answer::Count {
        Vec::new()
    } else {
        s.items(&sp.len)
    }
}

/// [`walk`] with the scheme and the items given, for a loop over holdings.
pub(super) fn walk_in(s: &Scheme, h: u16, sp: &Spec, it: &[Item]) -> (u8, bool) {
    let single = Scheme::singles_of(&sp.len);
    let total = s.count(h, single);
    let st = s.stage_def(sp.stage);
    if st.answer == Answer::Count {
        let (floor, lump) = (sp.arg as i32, s.lump());
        let step = if floor <= lump {
            total.max(lump) - lump + 1
        } else {
            total - floor + 1
        };
        return ((step.max(1) as u8).min(sp.cap.max(1)), false);
    }
    let mut pos = match st.start {
        Some(g) => Scheme::first_of(it, g),
        None => 0,
    };
    let mut acc = 0;
    let skip = |pos: &mut usize, acc: i32| {
        if *pos < it.len() {
            if let Some(g) = s.when_tallied(it[*pos].group) {
                if acc == total {
                    *pos = Scheme::first_of(it, g);
                }
            }
        }
    };
    skip(&mut pos, acc);
    let mut answer = 1;
    for ask in 1..=sp.arg.max(1) {
        let mut steps = 0u8;
        if st.first_step == super::scheme::FirstStep::LumpTop && ask == 1 {
            let one = if st.zero_like_one {
                total < s.lump()
            } else {
                total == s.lump() - 1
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
            if s.own_ask(it[pos].group) && moved && it[pos - 1].group != it[pos].group {
                answer = steps + 1;
                break;
            }
            let item = it[pos];
            let yes = s.test(h, item);
            acc += s.tally(h, item);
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
    (answer.min(sp.cap.max(1)), pos < it.len())
}

/// The walker against the verbatim copy of the walker it replaced
/// (`legacy.rs`): every answer and every `more` must agree.
#[cfg(test)]
mod equiv {
    use super::super::legacy::{self, Stage, Variant};
    use super::super::{register, scheme::Scheme, testing};
    use super::*;
    use crate::honours::STATES;
    use crate::knowledge::Range;

    const STAGES: [(Stage, &str); 4] = [
        (Stage::Ctl, "count0"),
        (Stage::Dcb, "walk"),
        (Stage::Dcb02, "walk02"),
        (Stage::Queens, "walk_q"),
    ];

    /// All 560 exact patterns, by suit index (C D H S).
    fn patterns() -> Vec<[u8; 4]> {
        let mut out = Vec::new();
        for c in 0..=13u8 {
            for d in 0..=13 - c {
                for h in 0..=13 - c - d {
                    out.push([c, d, h, 13 - c - d - h]);
                }
            }
        }
        out
    }

    /// The (stage, arg) of every ask worth comparing: the control ask from
    /// floors 0 and 3..=12, the walks' 1..=8th ask.
    fn asks() -> Vec<(Stage, u8)> {
        let mut out = Vec::new();
        for floor in std::iter::once(0).chain(3..=12) {
            out.push((Stage::Ctl, floor));
        }
        for st in [Stage::Dcb, Stage::Dcb02, Stage::Queens] {
            for asks in 1..=8 {
                out.push((st, asks));
            }
        }
        out
    }

    fn word_of(st: Stage) -> &'static str {
        STAGES.iter().find(|s| s.0 == st).unwrap().1
    }

    /// Compare the two walks for one (pattern, stage, arg, cap) over the
    /// holdings `h0, h0 + step, ...`.
    fn compare(
        sch: &Scheme,
        id: u16,
        v: &Variant,
        len: [u8; 4],
        (st, arg): (Stage, u8),
        cap: u8,
        (h0, step): (usize, usize),
    ) {
        let old = legacy::Spec {
            stage: st,
            len,
            arg,
            cap,
        };
        let new = Spec {
            scheme: id,
            stage: sch.stage_by_word(word_of(st)).unwrap(),
            len,
            arg,
            cap,
        };
        let items = items_for(sch, &new);
        for h in (h0..STATES).step_by(step) {
            let a = legacy::walk(h as u16, &old, v);
            let b = walk_in(sch, h as u16, &new, &items);
            assert_eq!(
                (a.answer, a.more),
                b,
                "pattern {len:?} {st:?} arg {arg} cap {cap} holding {h:#06x}"
            );
        }
    }

    const CAPS: [u8; 4] = [1, 2, 3, 30];

    #[test]
    fn equiv_strided() {
        let sch = testing::scheme();
        let id = testing::id();
        let v = Variant::default();
        for len in patterns() {
            for ask in asks() {
                for cap in CAPS {
                    compare(&sch, id, &v, len, ask, cap, (0, 97));
                }
            }
        }
    }

    /// All 32 combinations of the five variants, legacy against the scheme
    /// with the same choices.
    #[test]
    fn equiv_variants() {
        for combo in 0..32u32 {
            let picks: Vec<(String, &str)> = (0..5)
                .map(|i| {
                    (
                        format!("q{}", i + 1),
                        if combo >> i & 1 == 1 { "b" } else { "a" },
                    )
                })
                .collect();
            let picks_ref: Vec<(&str, &str)> =
                picks.iter().map(|(l, v)| (l.as_str(), *v)).collect();
            let text = picks
                .iter()
                .map(|(l, v)| format!("{l}={v}"))
                .collect::<Vec<_>>()
                .join(",");
            let v = Variant::parse(&text);
            let sch = testing::scheme().with_variants(&picks_ref);
            let id = register(sch.clone());
            for len in patterns() {
                for ask in asks() {
                    for cap in [3, 30] {
                        compare(&sch, id, &v, len, ask, cap, (0, 997));
                    }
                }
            }
        }
    }

    /// Every spec of `spec_pairs` against all 65,536 holdings, the default
    /// variant. Run once, in release: `./cpu-gate.sh -c 4 ./dev-build.sh
    /// test --release -p rbb-engine equiv_exhaustive -- --ignored`.
    #[test]
    #[ignore]
    fn equiv_exhaustive() {
        let sch = testing::scheme();
        let id = testing::id();
        let v = Variant::default();
        let pats = patterns();
        let threads: usize = std::env::var("RBB_CPUS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(4);
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|sc| {
            for _ in 0..threads {
                sc.spawn(|| loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(&len) = pats.get(i) else { break };
                    for ask in asks() {
                        for cap in CAPS {
                            compare(&sch, id, &v, len, ask, cap, (0, 1));
                        }
                    }
                });
            }
        });
        let n = pats.len() * asks().len() * CAPS.len();
        eprintln!("exhaustive: {n} specs x {STATES} holdings agree");
    }

    /// `engine.rs`'s stage choice, `Scheme::enter`, against the old code.
    #[test]
    fn relay_ask_transitions() {
        let sch = testing::scheme();
        let ranges: Vec<Range> = (0..=12)
            .flat_map(|lo| (lo..=12).map(move |hi| Range::new(lo, hi)))
            .collect();
        let words = [
            ("controls", "ask_count"),
            ("denial", "ask_walk"),
            ("queens", "ask_q"),
        ];
        let mut prevs: Vec<Option<(Stage, u8)>> = vec![None];
        for st in [Stage::Dcb, Stage::Dcb02, Stage::Queens] {
            for asks in [1, 2, 3, 255] {
                prevs.push(Some((st, asks)));
            }
        }
        let mut n = 0;
        for (old_word, new_word) in words {
            for prev in &prevs {
                for r in &ranges {
                    let (st, floor, asks) = legacy::relay_ask(old_word, *prev, *r);
                    let new_prev = prev.map(|(s, a)| (sch.stage_by_word(word_of(s)).unwrap(), a));
                    let got = sch.enter(new_word, new_prev, *r).unwrap();
                    let want = (sch.stage_by_word(word_of(st)).unwrap(), floor, asks);
                    assert_eq!(got, want, "{old_word} {prev:?} {r:?}");
                    n += 1;
                }
            }
        }
        assert!(sch.enter("nonsense", None, Range::new(0, 11)).is_none());
        // `relay_next_spec`'s choice.
        let mut lives: Vec<Option<(Stage, u8)>> = vec![None];
        for st in [Stage::Dcb, Stage::Dcb02, Stage::Queens] {
            for asks in [0, 1, 2, 7] {
                lives.push(Some((st, asks)));
            }
        }
        let shown: Vec<Option<Range>> = std::iter::once(None)
            .chain(ranges.iter().map(|r| Some(*r)))
            .collect();
        for live in &lives {
            for r in &shown {
                let (st, arg) = legacy::relay_next(*r, *live);
                let new_live = live.map(|(s, a)| (sch.stage_by_word(word_of(s)).unwrap(), a));
                let got = sch.next_ask(new_live, *r);
                let want = (sch.stage_by_word(word_of(st)).unwrap(), arg);
                assert_eq!(got, want, "next {live:?} {r:?}");
                n += 1;
            }
        }
        eprintln!("{n} transition cases agree");
    }
}
