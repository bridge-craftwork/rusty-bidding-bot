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
