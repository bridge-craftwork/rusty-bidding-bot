//! Choosing the contract, and whether another question is worth its price
//! (`we.place`, `we.worth_ask(<word>)`; docs/kk-relay-finish.md section 10,
//! docs/PRIMITIVES.md 5.6).
//!
//! Both are read from one set of layouts (`tricks::odds::counter_all`): partner's hand as his
//! calls leave it, every strain counted on the same deals. Nothing here knows a convention or
//! reads an auction: a decision is the layouts, the bids still open, and for an ask the call
//! partner's hand answers.
//!
//! Bids are numbered level-major, C D H S N from 0: 1C is 0, 3NT 14, 7NT 34.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::facts::Facts;
use crate::honours::{self, HonSet};
use crate::menu::{self, Scoring, NOTRUMP};
use crate::tricks::odds::AllCounts;

/// The last bid there is, 7NT.
pub const LAST_BID: i32 = 34;

/// The layouts the rest of the sample counts for when a group's contract is chosen: a group of
/// two or three would otherwise pick whatever happened to make.
const LEAN: f64 = 4.0;

/// The IMPs a matchpoint board is worth where a threshold is given in IMPs: about what the two
/// tables differ by when one is in the wrong contract, which is what winning the board is at
/// matchpoints. (`web/lib/closeness.js` reads matchpoint margins by the same figure.)
const IMPS_PER_BOARD: f64 = 10.0;

/// A tuning value in hundredths of an IMP, in the units `menu::value` scores by: IMPs, or at
/// matchpoints the net share of boards won. Every threshold a mean value is held to goes through
/// here: as it stands, 0.30 IMP would be three boards in ten.
pub fn threshold(hundredths: i32, imps: bool) -> f64 {
    let t = f64::from(hundredths) / 100.0;
    if imps {
        t
    } else {
        t / IMPS_PER_BOARD
    }
}

pub fn bid_number(level: u8, rank: u8) -> i32 {
    (i32::from(level) - 1) * 5 + i32::from(rank)
}

fn level(bid: i32) -> i32 {
    bid / 5 + 1
}

/// The strain of a bid, as `menu` and the counts index it.
fn strain(bid: i32) -> usize {
    (bid % 5) as usize
}

/// The contracts weighed: game and above.
fn contracts() -> impl Iterator<Item = i32> {
    (0..=LAST_BID).filter(|&b| level(b) >= menu::game_level(strain(b)))
}

/// A contract on one layout: the score undoubled and doubled, and the chance it is doubled (a
/// failing slam, as `menu`).
#[derive(Debug, Clone, Copy)]
struct Outcome {
    plain: i32,
    doubled: i32,
    p: f64,
}

impl Outcome {
    fn mean(&self) -> f64 {
        (1.0 - self.p) * f64::from(self.plain) + self.p * f64::from(self.doubled)
    }

    /// This result against the other table's `o`.
    fn against(&self, o: &Outcome, scoring: Scoring) -> f64 {
        let mut v = 0.0;
        for (ours, wo) in [(self.plain, 1.0 - self.p), (self.doubled, self.p)] {
            for (theirs, wt) in [(o.plain, 1.0 - o.p), (o.doubled, o.p)] {
                if wo * wt > 0.0 {
                    v += wo * wt * menu::value(scoring, ours - theirs);
                }
            }
        }
        v
    }
}

/// The score of every contract on every layout. A suit contract is here only when the pair holds
/// seven of the suit on every layout.
pub struct Priced {
    by_bid: HashMap<i32, Vec<Outcome>>,
    layouts: usize,
    scoring: Scoring,
}

impl Priced {
    pub fn new(all: &AllCounts, scoring: Scoring, vul: bool, def_vul: bool) -> Priced {
        let layouts = all.lays.len();
        let mut by_bid = HashMap::new();
        for s in 0..=NOTRUMP {
            let recs = all.counts(s, false).recs;
            if recs.len() != layouts {
                continue;
            }
            for b in contracts().filter(|&b| strain(b) == s) {
                let l = level(b);
                let out = recs
                    .iter()
                    .map(|r| {
                        let t = i32::from(r.tricks);
                        let down = 6 + l - t;
                        let plain = menu::score(l, s, t, vul, false);
                        if l < 6 || down <= 0 {
                            return Outcome {
                                plain,
                                doubled: plain,
                                p: 0.0,
                            };
                        }
                        Outcome {
                            plain,
                            doubled: menu::score(l, s, t, vul, true),
                            p: crate::doubling::p(
                                l,
                                s == NOTRUMP,
                                down,
                                vul,
                                def_vul,
                                Some(&r.def),
                            ),
                        }
                    })
                    .collect();
                by_bid.insert(b, out);
            }
        }
        Priced {
            by_bid,
            layouts,
            scoring,
        }
    }

    fn mean_score(&self, bid: i32) -> f64 {
        let o = &self.by_bid[&bid];
        o.iter().map(Outcome::mean).sum::<f64>() / o.len().max(1) as f64
    }

    /// `bid` against `reference`, a layout at a time.
    fn values(&self, bid: i32, reference: i32) -> Vec<f64> {
        self.by_bid[&bid]
            .iter()
            .zip(&self.by_bid[&reference])
            .map(|(a, b)| a.against(b, self.scoring))
            .collect()
    }
}

/// The strains partner's holding may leave us a grand in: the trump ace, king and queen and the
/// side aces ours, or in notrump every ace and king. The ace of a side suit in `voids` (one of
/// us certainly has none of it) is not needed: the first round is ruffed. Whether the rest of
/// the suit can be dealt with is the trick count's to say. `out[s]` is true when it is so on
/// every holding of `set`.
fn grand_strains(mine: u16, voids: [bool; 4], set: impl Iterator<Item = u16>) -> [bool; 5] {
    const TOPS: u16 = 0x3333; // the aces and kings
    let need: [u16; 5] = std::array::from_fn(|s| {
        if s == NOTRUMP {
            return TOPS;
        }
        let aces = (0..4).filter(|&x| x == s || !voids[x]);
        aces.fold(honours::card_bit(s, 1) | honours::card_bit(s, 2), |m, x| {
            m | honours::card_bit(x, 0)
        })
    });
    let mut out = [true; 5];
    for h in set {
        let all = h | mine;
        for (ok, n) in out.iter_mut().zip(need) {
            *ok &= all & n == n;
        }
        if out == [false; 5] {
            break;
        }
    }
    out
}

/// The contracts open after the bid `last`: above it, or `last` itself when a pass plays it
/// (`ours`), but not one of `taken`. Sevens only in the strains of `grands`, unless nothing else
/// is left.
fn open(priced: &Priced, last: i32, ours: bool, taken: &[i32], grands: [bool; 5]) -> Vec<i32> {
    let all: Vec<i32> = contracts()
        .filter(|b| priced.by_bid.contains_key(b))
        .filter(|&b| (b > last && !taken.contains(&b)) || (ours && b == last))
        .collect();
    let some: Vec<i32> = all
        .iter()
        .copied()
        .filter(|&b| level(b) < 7 || grands[strain(b)])
        .collect();
    if some.is_empty() {
        all
    } else {
        some
    }
}

/// The order of equal contracts: a major, notrump, a minor (the 2026-12-17 ruling: equal fits
/// prefer the major), then the lower level, then the higher suit.
fn rank(bid: i32) -> (u8, i32, i32) {
    let kind = match strain(bid) {
        2 | 3 => 0,
        NOTRUMP => 1,
        _ => 2,
    };
    (kind, level(bid), -bid)
}

/// The placement now.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    /// The contract to play.
    pub best: i32,
    /// Every open contract's mean value against `best`.
    pub values: Vec<(i32, f64)>,
}

impl Choice {
    /// What the best contract by the bare mean has over `best` (0, or up to the tie).
    fn top(&self) -> f64 {
        self.values.iter().fold(0.0, |m, &(_, v)| m.max(v))
    }
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

/// The best of `cands` (None when there is none): the highest mean value against the one with the
/// best mean score, those within `tie` of it being equal (`rank` decides).
fn choose(priced: &Priced, cands: &[i32], tie: f64) -> Option<Choice> {
    // The contract the other table would play. One of the two being compared, it makes the
    // choice between two contracts the same from either side.
    let reference = cands.iter().copied().reduce(|a, b| {
        if priced.mean_score(b) > priced.mean_score(a) + 1e-9 {
            b
        } else {
            a
        }
    })?;
    let v: Vec<(i32, f64)> = cands
        .iter()
        .map(|&b| (b, mean(&priced.values(b, reference))))
        .collect();
    let max = v.iter().fold(f64::NEG_INFINITY, |m, x| m.max(x.1));
    let best = v
        .iter()
        .filter(|x| x.1 >= max - tie - 1e-9)
        .map(|x| x.0)
        .min_by_key(|&b| rank(b))?;
    let values = cands
        .iter()
        .map(|&b| (b, mean(&priced.values(b, best))))
        .collect();
    Some(Choice { best, values })
}

/// One answer to an ask: the layouts (by index) whose partner gives it, and the contracts open
/// after it.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub answer: i32,
    pub layouts: Vec<usize>,
    pub open: Vec<i32>,
    /// The answers to the question that may follow this one; empty when none does, or when it is
    /// not looked at (`slam.place.ask_depth`).
    pub then: Vec<Group>,
}

/// A question of a relay: its bid, and the step every holding of the sixteen honours answers,
/// held to the last step there is.
#[derive(Clone)]
pub struct Question {
    pub ask: i32,
    pub steps: std::sync::Arc<Vec<u8>>,
    pub cap: u8,
    /// Which question it is, as the relay scheme numbers them (stage, argument).
    pub which: (u8, u8),
}

impl Question {
    fn answer(&self, h: u16) -> i32 {
        self.ask + i32::from(self.steps[h as usize].min(self.cap))
    }
}

/// The question that may follow `q` after an answer: given the answer and the holdings partner
/// may have by the calls alone. `None` when nothing is left to ask.
pub type Follow<'a> = dyn Fn(&Question, i32, &HonSet) -> Option<Question> + 'a;

/// A group of fewer layouts than this is not asked again: there is nothing to choose and to
/// score on.
const AGAIN: usize = 8;

/// Every contract's value on every layout against the best now, as the groups need them.
struct Values<'a> {
    priced: &'a Priced,
    now: i32,
    by_bid: HashMap<i32, Vec<f64>>,
}

impl Values<'_> {
    fn fill(&mut self, groups: &[Group]) {
        for g in groups {
            for &c in &g.open {
                let (priced, now) = (self.priced, self.now);
                self.by_bid
                    .entry(c)
                    .or_insert_with(|| priced.values(c, now));
            }
            self.fill(&g.then);
        }
    }

    fn sum(&self, bid: i32, ix: &[usize]) -> f64 {
        let v = &self.by_bid[&bid];
        ix.iter().map(|&i| v[i]).sum()
    }

    /// The contract for `g` by the layouts `choose`, leaning on the rest of `parent`.
    fn pick(&self, g: &Group, parent: &[usize], choose: &[usize]) -> Option<i32> {
        let outside = (parent.len() - g.layouts.len()) as f64;
        g.open
            .iter()
            .map(|&c| {
                let rest = if outside > 0.0 {
                    LEAN * (self.sum(c, parent) - self.sum(c, &g.layouts)) / outside
                } else {
                    0.0
                };
                (c, self.sum(c, choose) + rest)
            })
            .reduce(|a, b| {
                let better =
                    b.1 > a.1 + 1e-9 || ((b.1 - a.1).abs() <= 1e-9 && rank(b.0) < rank(a.0));
                if better {
                    b
                } else {
                    a
                }
            })
            .map(|x| x.0)
    }

    /// What answer `g` comes to, summed over `score`, when the asker has only `choose` to go by:
    /// the contract he places, or the next question where that looked better by more than
    /// `margin` a layout. Whether it does is itself told on halves of `choose`, so nothing is
    /// valued on the layouts it was chosen by, at any depth.
    fn settle(
        &self,
        g: &Group,
        parent: &[usize],
        choose: &[usize],
        score: &[usize],
        margin: f64,
    ) -> Option<f64> {
        if !g.then.is_empty() && choose.len() >= AGAIN {
            let h = halves(choose);
            let (mut ask, mut stop) = (Some(0.0), 0.0);
            for (on, by) in [(0, 1), (1, 0)] {
                ask = ask
                    .zip(self.again(g, &h[by], &h[on], margin))
                    .map(|(a, b)| a + b);
                stop += self.sum(self.pick(g, parent, &h[by])?, &h[on]);
            }
            if ask.is_some_and(|a| a - stop > margin * choose.len() as f64 + 1e-9) {
                return self.again(g, choose, score, margin);
            }
        }
        Some(self.sum(self.pick(g, parent, choose)?, score))
    }

    /// The next question asked after answer `g`: its answers settled in turn.
    fn again(&self, g: &Group, choose: &[usize], score: &[usize], margin: f64) -> Option<f64> {
        let within = |ix: &[usize], of: &Group| -> Vec<usize> {
            ix.iter()
                .copied()
                .filter(|i| of.layouts.binary_search(i).is_ok())
                .collect()
        };
        let mut total = 0.0;
        for t in &g.then {
            let on = within(score, t);
            if !on.is_empty() {
                total += self.settle(t, &g.layouts, &within(choose, t), &on, margin)?;
            }
        }
        Some(total)
    }
}

/// Every other layout, both ways.
fn halves(ix: &[usize]) -> [Vec<usize>; 2] {
    std::array::from_fn(|k| ix.iter().copied().skip(k).step_by(2).collect())
}

/// What the ask is worth over placing the contract now, in the scoring's units: each answer's
/// best contract on its own layouts, or the next question's answers where one follows, less the
/// best now. A group's contract is chosen on one half of its layouts, leaning on the rest of the
/// sample, and valued on the other, both ways round: the best of many on its own deals looks
/// better than it is.
fn ask_gain(priced: &Priced, now: &Choice, groups: &[Group], margin: f64) -> Option<f64> {
    if groups.iter().any(|g| g.open.is_empty()) {
        return None;
    }
    let mut v = Values {
        priced,
        now: now.best,
        by_bid: HashMap::new(),
    };
    v.fill(groups);
    let all: Vec<usize> = (0..priced.layouts).collect();
    let mut total = 0.0;
    for g in groups {
        let h = halves(&g.layouts);
        for (on, by) in [(0, 1), (1, 0)] {
            total += v.settle(g, &all, &h[by], &h[on], margin)?;
        }
    }
    Some(total / priced.layouts.max(1) as f64 - now.top())
}

/// What a decision reads besides the hands.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Spot {
    /// The last bid (-1 before any), and whether it is our side's.
    pub last: i32,
    pub ours: bool,
    /// Bids that mean something else now.
    pub taken: Vec<i32>,
    pub imps: bool,
    pub vul: bool,
    pub def_vul: bool,
    /// `tuning.slam.place.tie`, in hundredths of an IMP at either scoring (`threshold`).
    pub tie: i32,
}

/// What is known of partner.
#[derive(Debug, Clone)]
pub struct Known {
    pub hand: crate::grey::HandRanges,
    /// The honour holdings he may have, my cards out.
    pub set: Rc<HonSet>,
}

/// A position decided: the layouts priced and the best contract now. Both terms of a turn read
/// it, whichever is asked first.
pub struct Turn {
    counts: Rc<AllCounts>,
    priced: Priced,
    mine: u16,
    /// The suits one of us certainly has none of: mine, or partner's as his calls show it.
    voids: [bool; 4],
    known: Known,
    pub now: Choice,
    gains: RefCell<HashMap<AskKey, Option<f64>>>,
}

/// An ask, as far as its worth depends on it: the bid, whose answers (a scheme, its stage and
/// argument; or a list and the trump), and the bids not open as contracts after an answer.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AskKey {
    pub ask: i32,
    pub answers: [i32; 4],
    pub over: Vec<i32>,
    pub taken: Vec<i32>,
    /// `tuning.slam.place.ask_depth`, and the margin a further question is held to (hundredths
    /// of an IMP): they count only where a question may follow.
    pub depth: i32,
    pub margin: i32,
}

/// The honours of a hand, as `honours` numbers them.
fn holding(h: &crate::tricks::deal::Suits) -> u16 {
    let mut out = 0;
    for (s, cards) in h.iter().enumerate() {
        for r in 0..4 {
            if cards >> (12 - r) & 1 == 1 {
                out |= honours::card_bit(s, r);
            }
        }
    }
    out
}

impl Turn {
    /// `None` when too few hands fit what partner has shown, or no contract is open.
    fn new(mine: &Facts, known: Known, spot: &Spot) -> Option<Turn> {
        let counts = crate::tricks::odds::counter_all(mine, &known.hand)?;
        Turn::from_counts(counts, known, spot)
    }

    fn from_counts(counts: Rc<AllCounts>, known: Known, spot: &Spot) -> Option<Turn> {
        let priced = Priced::new(
            &counts,
            menu::scoring_of(spot.imps, spot.vul),
            spot.vul,
            spot.def_vul,
        );
        let held = holding(&counts.me);
        let voids = std::array::from_fn(|s| counts.me[s] == 0 || known.hand.len[s].1 <= 0);
        let grands = grand_strains(held, voids, known.set.iter());
        let cands = open(&priced, spot.last, spot.ours, &spot.taken, grands);
        let now = choose(&priced, &cands, threshold(spot.tie, spot.imps))?;
        Some(Turn {
            counts,
            priced,
            mine: held,
            voids,
            known,
            now,
            gains: RefCell::default(),
        })
    }

    /// The layouts grouped by the bid partner answers. `answer` gives it from his honours and
    /// lengths (`None`: he has no answer); `taken` the bids not open after a given one.
    pub fn groups(
        &self,
        answer: &dyn Fn(u16, &[u8; 4]) -> Option<i32>,
        taken: &dyn Fn(i32) -> Vec<i32>,
    ) -> Option<Vec<Group>> {
        let lens = |p: &crate::tricks::deal::Suits| p.map(|x| x.count_ones() as u8);
        let split = self.counts.split_by(|p| answer(holding(p), &lens(p)));
        // The holdings behind each answer, not only the sampled ones: what a grand needs to
        // know. With his lengths open, a holding is behind the answers of both ends.
        let r = &self.known.hand.len;
        let ends = [
            r.map(|x| x.0.clamp(0, 13) as u8),
            r.map(|x| x.1.clamp(0, 13) as u8),
        ];
        let mut grands: HashMap<i32, [bool; 5]> = HashMap::new();
        for h in self.known.set.iter() {
            let g = grand_strains(self.mine, self.voids, std::iter::once(h));
            for a in ends.iter().filter_map(|l| answer(h, l)) {
                let e = grands.entry(a).or_insert([true; 5]);
                for (x, y) in e.iter_mut().zip(g) {
                    *x &= y;
                }
            }
        }
        split
            .into_iter()
            .map(|(a, layouts)| {
                let a = a?;
                let g = grands.get(&a).copied().unwrap_or([false; 5]);
                Some(Group {
                    answer: a,
                    layouts,
                    open: open(&self.priced, a, true, &taken(a), g),
                    then: Vec::new(),
                })
            })
            .collect()
    }

    /// The layouts grouped by the answer to a relay's question and, to `depth` questions in all,
    /// each group by the answer to the one that follows. `public` is every holding partner may
    /// have by his calls alone, which is what the scheme goes by.
    pub fn relay_groups(
        &self,
        q: &Question,
        public: &HonSet,
        follow: &Follow,
        taken: &dyn Fn(i32) -> Vec<i32>,
        depth: i32,
    ) -> Vec<Group> {
        let held: Vec<u16> = self.counts.lays.iter().map(|l| holding(&l.p)).collect();
        let all: Vec<usize> = (0..held.len()).collect();
        let set: Vec<u16> = self.known.set.iter().collect();
        self.relay_split(q, &held, &all, &set, public, follow, taken, depth)
    }

    #[allow(clippy::too_many_arguments)]
    fn relay_split(
        &self,
        q: &Question,
        held: &[u16],
        layouts: &[usize],
        set: &[u16],
        public: &HonSet,
        follow: &Follow,
        taken: &dyn Fn(i32) -> Vec<i32>,
        depth: i32,
    ) -> Vec<Group> {
        // The answers in the order the layouts give them, with the holdings behind each: what a
        // grand needs to know.
        let mut out: Vec<(i32, Vec<usize>, Vec<u16>)> = Vec::new();
        for &i in layouts {
            let a = q.answer(held[i]);
            match out.iter_mut().find(|x| x.0 == a) {
                Some(x) => x.1.push(i),
                None => out.push((a, vec![i], Vec::new())),
            }
        }
        for &h in set {
            let a = q.answer(h);
            if let Some(x) = out.iter_mut().find(|x| x.0 == a) {
                x.2.push(h);
            }
        }
        out.into_iter()
            .map(|(a, layouts, set)| {
                let grands = if set.is_empty() {
                    [false; 5]
                } else {
                    grand_strains(self.mine, self.voids, set.iter().copied())
                };
                let mut then = Vec::new();
                if depth > 1 && layouts.len() >= AGAIN {
                    let mut left = HonSet::empty();
                    public
                        .iter()
                        .filter(|&h| q.answer(h) == a)
                        .for_each(|h| left.insert(h));
                    if let Some(n) = follow(q, a, &left) {
                        then = self.relay_split(
                            &n,
                            held,
                            &layouts,
                            &set,
                            &left,
                            follow,
                            taken,
                            depth - 1,
                        );
                        // One answer tells nothing; an answer past every contract rules the
                        // question out.
                        if then.len() < 2 || then.iter().any(|g| g.open.is_empty()) {
                            then.clear();
                        }
                    }
                }
                Group {
                    answer: a,
                    layouts,
                    open: open(&self.priced, a, true, &taken(a), grands),
                    then,
                }
            })
            .collect()
    }

    /// `ask_gain`, remembered under `key`.
    pub fn gain(&self, key: AskKey, groups: impl FnOnce() -> Option<Vec<Group>>) -> Option<f64> {
        if let Some(g) = self.gains.borrow().get(&key) {
            return *g;
        }
        let margin = threshold(key.margin, self.priced.scoring.imps());
        let g = groups().and_then(|g| ask_gain(&self.priced, &self.now, &g, margin));
        self.gains.borrow_mut().insert(key, g);
        g
    }
}

/// Turns kept; a decision is asked for many times in a row, then not again.
const TURNS: usize = 64;

type TurnKey = (
    Spot,
    [u16; 4],
    (i32, i32),
    [(i32, i32); 4],
    [u64; 2],
    String,
);

thread_local! {
    static CACHE: RefCell<HashMap<TurnKey, Option<Rc<Turn>>>> = RefCell::default();
}

fn fingerprint(s: &HonSet) -> [u64; 2] {
    let mut h = [0xcbf2_9ce4_8422_2325u64, 0x9e37_79b9_7f4a_7c15];
    for &w in s.0.iter() {
        h[0] = (h[0] ^ w)
            .wrapping_mul(0x0000_0100_0000_01b3)
            .rotate_left(23);
        h[1] = (h[1].rotate_left(5) ^ w).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    h
}

/// The position decided, from the memo when it was decided before.
pub fn turn(mine: &Facts, known: Known, spot: Spot) -> Option<Rc<Turn>> {
    let key = (
        spot,
        mine.ranks,
        known.hand.hcp,
        known.hand.len,
        fingerprint(&known.set),
        crate::tricks::odds::shown_key(&known.hand),
    );
    if let Some(t) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return t;
    }
    let t = Turn::new(mine, known, &key.0).map(Rc::new);
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= TURNS {
            c.clear();
        }
        c.insert(key, t.clone());
    });
    t
}

// ---------------------------------------------------------------------------
// How close the decision was (docs/kk-relay-finish.md section 4)

/// How close a decision made through `we.place` / `we.worth_ask` was, read from the layouts the
/// decision already counted: nothing is counted again, and no call depends on it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Closeness {
    /// What `margin` is in: "IMP", or "MP" (matchpoints at the table: the net share of
    /// layouts won, from -1 to 1).
    pub unit: &'static str,
    /// The contract with the best expected score of those still open ("4S", "3NT").
    pub best: String,
    /// The best of the others, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    /// What `best` has over `next` on average, never below 0 (the tie rule may pick a contract
    /// whose mean is a hair under).
    pub margin: f64,
    /// The share of layouts in which each contract makes.
    pub p_make_best: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub p_make_next: Option<f64>,
    /// Of the layouts where the two score differently, the share where `best` is ahead.
    pub p_right: f64,
    /// The entropy of `p_right`, 0 (one is plainly better) to 100 (a coin toss): the grey scale.
    pub grey: u8,
    /// The layouts counted.
    pub layouts: usize,
    /// For an ask: what asking was judged worth over placing the contract now (`unit`s a deal;
    /// above `tuning.slam.place.ask_margin`, in the same unit, it was asked).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ask_worth: Option<f64>,
}

/// "4S", "3NT".
pub fn bid_name(bid: i32) -> String {
    let strain = ["C", "D", "H", "S", "NT"][strain(bid)];
    format!("{}{strain}", level(bid))
}

impl Turn {
    /// How close the placement now was; `ask_worth` the gain of an ask made in the same position.
    pub fn closeness(&self, ask_worth: Option<f64>) -> Closeness {
        let best = self.now.best;
        let next = self.now.values.iter().filter(|x| x.0 != best).fold(
            None,
            |m: Option<(i32, f64)>, &x| match m {
                Some(y)
                    if y.1 > x.1 + 1e-9
                        || ((y.1 - x.1).abs() <= 1e-9 && rank(y.0) <= rank(x.0)) =>
                {
                    m
                }
                _ => Some(x),
            },
        );
        let make = |b: i32| {
            let o = &self.priced.by_bid[&b];
            o.iter().filter(|x| x.plain > 0).count() as f64 / o.len().max(1) as f64
        };
        let (mut won, mut lost) = (0usize, 0usize);
        if let Some((n, _)) = next {
            for v in self.priced.values(best, n) {
                if v > 1e-9 {
                    won += 1;
                } else if v < -1e-9 {
                    lost += 1;
                }
            }
        }
        let p_right = if won + lost == 0 {
            1.0
        } else {
            won as f64 / (won + lost) as f64
        };
        let h = |p: f64| {
            if p <= 0.0 || p >= 1.0 {
                0.0
            } else {
                -p * p.log2() - (1.0 - p) * (1.0 - p).log2()
            }
        };
        Closeness {
            unit: if self.priced.scoring.imps() {
                "IMP"
            } else {
                "MP"
            },
            best: bid_name(best),
            next: next.map(|x| bid_name(x.0)),
            margin: next.map_or(0.0, |x| (-x.1).max(0.0)),
            p_make_best: make(best),
            p_make_next: next.map(|x| make(x.0)),
            p_right,
            grey: (100.0 * h(p_right)).round() as u8,
            layouts: self.priced.layouts,
            ask_worth,
        }
    }
}

/// What the terms evaluated for one candidate rule read: the turn, and for an ask its bid and
/// worth. The engine takes the chosen rule's after the choice.
pub struct Seen {
    turn: Rc<Turn>,
    ask: Option<(i32, f64)>,
}

thread_local! {
    static SEEN: RefCell<Option<Seen>> = const { RefCell::new(None) };
}

/// Forget what was read: a candidate's evaluation begins.
pub fn seen_clear() {
    SEEN.with(|s| *s.borrow_mut() = None);
}

/// The terms report the turn they read (and an ask's bid and worth).
pub fn seen_note(turn: &Rc<Turn>, ask: Option<(i32, f64)>) {
    SEEN.with(|s| {
        let mut s = s.borrow_mut();
        let ask = ask.or_else(|| s.as_ref().and_then(|x| x.ask));
        *s = Some(Seen {
            turn: turn.clone(),
            ask,
        });
    });
}

/// What the candidate just evaluated read, taken.
pub fn seen_take() -> Option<Seen> {
    SEEN.with(|s| s.borrow_mut().take())
}

impl Seen {
    /// The closeness record of a decision whose call was `call` (a bid number, or `None` for
    /// anything else): the ask's worth is part of it when `call` is the ask.
    pub fn closeness(&self, call: Option<i32>) -> Closeness {
        let worth = self.ask.filter(|a| Some(a.0) == call).map(|a| a.1);
        self.turn.closeness(worth)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::relay::list::{call_of_step, testing::RKC_1430, AnswerList};
    use crate::tricks::deal::suits_of;
    use crate::tricks::odds::Layout;
    use bridge_types::Hand;

    fn bid(s: &str) -> i32 {
        let b = s.as_bytes();
        bid_number(b[0] - b'0', "CDHSN".find(b[1] as char).unwrap() as u8)
    }

    fn suits(pbn: &str) -> crate::tricks::deal::Suits {
        suits_of(&Facts::new(&Hand::from_pbn(pbn).unwrap()))
    }

    fn spot(last: &str, taken: &[&str]) -> Spot {
        Spot {
            last: bid(last),
            ours: true,
            taken: taken.iter().map(|b| bid(b)).collect(),
            imps: true,
            vul: false,
            def_vul: false,
            tie: 30,
        }
    }

    /// A turn on made-up counts: partner's hands with how often each comes and the tricks it
    /// takes in C D H S N (0: no fit, not counted).
    fn turn_on(mine: &str, hands: &[(&str, usize, [u8; 5])], spot: &Spot) -> Turn {
        let me = suits(mine);
        let (mut lays, mut tricks) = (Vec::new(), Vec::new());
        // Turn about, so no answer's layouts sit together.
        let most = hands.iter().map(|h| h.1).max().unwrap();
        for i in 0..most {
            for (p, _, t) in hands.iter().filter(|h| i < h.1) {
                let p = suits(p);
                lays.push(Layout {
                    p,
                    east: [0; 4],
                    west: [0; 4],
                });
                tricks.push(t.map(|t| (t > 0).then_some(t)));
            }
        }
        let held: Vec<u16> = hands.iter().map(|h| holding(&suits(h.0))).collect();
        let known = Known {
            hand: crate::grey::HandRanges::open(),
            set: Rc::new(HonSet::from_fn(|h| held.contains(&h))),
        };
        let counts = Rc::new(AllCounts {
            me,
            my_hcp: 0,
            lays,
            tricks,
        });
        Turn::from_counts(counts, known, spot).expect("a turn")
    }

    /// The gain of a 1430 ask made at `ask` with `trump`, and the calls of the answers.
    fn ask_1430(t: &Turn, ask: &str, trump: usize, over: &[&str], taken: &[&str]) -> f64 {
        let l = AnswerList::from_toml(RKC_1430, "t").unwrap();
        let over: Vec<i32> = over.iter().map(|b| bid(b)).collect();
        let taken: Vec<i32> = taken.iter().map(|b| bid(b)).collect();
        let g = t
            .groups(
                &|h, _| call_of_step(bid(ask), l.step(h, Some(trump), 8), &over),
                &|_| taken.clone(),
            )
            .expect("answers");
        ask_gain(&t.priced, &t.now, &g, 0.0).expect("a gain")
    }

    #[test]
    fn contracts_are_game_and_above() {
        let c: Vec<i32> = contracts().collect();
        assert_eq!(c[0], bid("3N"));
        assert!(c.contains(&bid("4H")) && !c.contains(&bid("4D")) && c.contains(&bid("5C")));
        assert_eq!(*c.last().unwrap(), LAST_BID);
    }

    const ME: &str = "A5.AQ762.K43.A43";

    #[test]
    fn an_even_choice_goes_to_the_major_and_a_clear_one_does_not() {
        let t = |tr| {
            turn_on(ME, &[("KQ2.K543.Q52.K52", 20, tr)], &spot("3S", &[]))
                .now
                .best
        };
        // Ten tricks in both: 4H and 3NT are within the tie (420 to 430).
        assert_eq!(t([0, 0, 10, 0, 10]), bid("4H"));
        assert_eq!(t([0, 0, 9, 0, 9]), bid("3N"));
        assert_eq!(t([0, 0, 12, 0, 11]), bid("6H"));
        // Five of a minor only when nothing else plays.
        assert_eq!(t([11, 0, 0, 0, 8]), bid("5C"));
    }

    /// Matchpoints count boards, so the tie is a share of boards there: 0.30 IMP is three boards
    /// in a hundred, not thirty.
    #[test]
    fn at_matchpoints_the_tie_is_a_few_boards_in_a_hundred() {
        // 3NT beats 4S by a trick on `notrump` layouts of 100 (460 to 420), and loses to it on the
        // rest (430 to 450).
        let hands = |notrump: usize| {
            [
                ("KQ2.K543.Q52.K52", notrump, [0, 0, 0, 10, 11]),
                ("KQ2.K543.Q52.K42", 100 - notrump, [0, 0, 0, 11, 10]),
            ]
        };
        let at = |imps: bool, h: &[(&str, usize, [u8; 5])]| {
            let s = Spot {
                imps,
                ..spot("3S", &[])
            };
            let t = turn_on(ME, h, &s);
            (t.now.best, t.now.top())
        };
        // Level: 3NT wins 51 boards and loses 49, and the major is taken at either scoring.
        for imps in [true, false] {
            let (best, top) = at(imps, &hands(51));
            assert_eq!(best, bid("4S"), "imps {imps}");
            assert!(top <= threshold(30, imps) + 1e-9);
        }
        // 3NT wins 60 and loses 40, a fifth of a board better: a tie when 30 hundredths of
        // an IMP were read as 30 boards in a hundred. At IMPs it is 0.2, still a tie.
        let h = hands(60);
        assert_eq!(at(false, &h), (bid("3N"), 0.0));
        assert_eq!(at(true, &h).0, bid("4S"));
    }

    /// Two majors, the slam making in 75 layouts of 100 in one and 57 in the other: the spades,
    /// first in the order of equals, are not equal.
    #[test]
    fn at_matchpoints_the_worse_major_is_not_a_tie() {
        let both = ("KQ2.K543.Q52.K52", 57, [0, 0, 12, 12, 9]);
        let hearts = |n| ("KQ2.K543.Q52.K42", n, [0, 0, 12, 11, 9]);
        let neither = ("KQ2.K543.Q52.K32", 25, [0, 0, 11, 11, 9]);
        let s = Spot {
            imps: false,
            ..spot("5S", &[])
        };
        let t = turn_on(ME, &[both, hearts(18), neither], &s);
        assert_eq!(t.now.best, bid("6H"));
        // Truly level, the higher of the two.
        let t = turn_on(ME, &[both, neither], &s);
        assert_eq!(t.now.best, bid("6S"));
    }

    #[test]
    fn thresholds_are_in_the_units_of_the_scoring() {
        assert!((threshold(30, true) - 0.30).abs() < 1e-12);
        assert!((threshold(30, false) - 0.03).abs() < 1e-12);
        assert!((threshold(-50, false) + 0.05).abs() < 1e-12);
        assert_eq!(threshold(0, false), 0.0);
    }

    #[test]
    fn a_taken_or_passed_bid_is_no_contract() {
        let hands = [("KQ2.K543.Q52.K52", 20, [0, 0, 10, 0, 9])];
        let best = |s: &Spot| turn_on(ME, &hands, s).now.best;
        assert_eq!(best(&spot("4D", &[])), bid("4H"));
        // Our own last bid is played by a pass.
        assert_eq!(best(&spot("4H", &[])), bid("4H"));
        let theirs = Spot {
            ours: false,
            ..spot("4H", &[])
        };
        assert_ne!(best(&theirs), bid("4H"));
        assert_eq!(best(&spot("3D", &["4H"])), bid("3N"));
    }

    #[test]
    fn seven_needs_the_keys_for_certain() {
        // Thirteen tricks whatever he holds: seven only when the keycards and the queen are
        // known ours, not when the count of the sample says so.
        let keys = ("K32.K543.A52.K52", 10, [0, 0, 13, 0, 12]);
        let best = |h: &[(&str, usize, [u8; 5])], last| turn_on(ME, h, &spot(last, &[])).now.best;
        assert_eq!(best(&[keys], "4D"), bid("7H"));
        let off = ("KQ2.J543.A52.K52", 10, [0, 0, 13, 0, 12]);
        assert_eq!(best(&[keys, off], "4D"), bid("6H"));
        // Past every small slam there is nothing else to play.
        assert_eq!(best(&[off], "7C"), bid("7H"));
    }

    /// An ace missing in a suit one of us has none of is ruffed: it does not bar seven in a suit.
    /// With a singleton there, in notrump, or with a trump honour missing it does.
    #[test]
    fn a_void_does_without_the_ace_in_a_suit_contract() {
        let him = ("QJ2.AK76532.2.KQ", 20, [0, 11, 13, 0, 11]);
        let best = |me: &str, last| turn_on(me, &[him], &spot(last, &[])).now.best;
        assert_eq!(best("AK5.Q94.AKQT973.", "5C"), bid("7H"));
        assert_eq!(best("AK5.Q94.AKQT97.2", "5C"), bid("6H"));
        // The queen of trumps missing, the void as before.
        assert_eq!(best("AK5.J94.AKQT973.", "5C"), bid("6H"));
        // Thirteen tricks in notrump too: the ace is needed there.
        let him = ("QJ2.AK76532.2.KQ", 20, [0, 0, 12, 0, 13]);
        let t = turn_on("AK5.Q94.AKQT973.", &[him], &spot("6S", &[]));
        assert_eq!(t.now.best, bid("6N"));
        // The trump ace is never spared: a void cannot be the trump suit.
        let no_club_ace = 0xFFFE;
        let out = grand_strains(0, [true; 4], std::iter::once(no_club_ace));
        assert_eq!(out, [false, true, true, true, false]);
    }

    /// Partner's void counts when his calls show it, not when he may have it.
    #[test]
    fn partners_void_must_be_known() {
        let mine = "AK5.AK7653.A3.32";
        let him = "QJ42.Q942.KQ974.";
        let t = |len| {
            let s = spot("5C", &[]);
            let t = turn_on(mine, &[(him, 20, [0, 0, 13, 0, 11])], &s);
            let mut known = t.known.clone();
            known.hand.len[0] = len;
            Turn::from_counts(t.counts.clone(), known, &s).unwrap()
        };
        assert_eq!(t((0, 0)).now.best, bid("7H"));
        assert_eq!(t((0, 1)).now.best, bid("6H"));
        // The same after an answer.
        let open = |len| {
            let g = t(len)
                .groups(&|_, _| Some(bid("5D")), &|_| Vec::new())
                .unwrap();
            g[0].open.contains(&bid("7H"))
        };
        assert!(open((0, 0)) && !open((0, 1)));
    }

    /// Rick's example: 3NT is 80%, 6H is 20%. A question whose answers pass 3NT is not worth it;
    /// one that leaves 3NT to pass is.
    #[test]
    fn a_likely_game_is_not_passed_looking_for_an_unlikely_slam() {
        let t = turn_on(
            ME,
            &[
                ("Q32.KJ43.A52.K52", 20, [0, 0, 12, 0, 9]),
                ("QJ2.J543.QJ2.K52", 80, [0, 0, 8, 0, 9]),
            ],
            &spot("3D", &[]),
        );
        assert_eq!(t.now.best, bid("3N"));
        let gain = |good: &'static str, bad: &'static str| {
            let g = t
                .groups(
                    &|h, _| {
                        let two = honours::keycards(h, Some(2)) == 2;
                        Some(bid(if two { good } else { bad }))
                    },
                    &|_| Vec::new(),
                )
                .unwrap();
            ask_gain(&t.priced, &t.now, &g, 0.0).unwrap()
        };
        assert!(gain("4D", "4C") < 0.0);
        assert!(gain("3S", "3H") > 1.0);
        // Answers that say nothing are worth nothing.
        let same = t.groups(&|_, _| Some(bid("3H")), &|_| Vec::new()).unwrap();
        assert!(ask_gain(&t.priced, &t.now, &same, 0.0).unwrap().abs() < 0.2);
    }

    /// Rick's clubs: over 4NT every answer but 5C has lost 5C, which is right only when 6C is good
    /// after it. The same answers from Minorwood leave 5C.
    #[test]
    fn an_answer_above_five_clubs_needs_six() {
        let me = "A5.KQ2.K4.KQ9876";
        let zero = "KQJ2.J543.QJ2.J5"; // step 2: 5D over 4NT, 4S over 4D
        let one = "KQJ2.A543.QJ2.J5"; // step 1: 5C, 4H
        let two = "K432.A543.A32.J5"; // step 3: 5H, 4NT (no queen: I hold it)
        let turn = |hands: &[(&str, usize, [u8; 5])], last| turn_on(me, hands, &spot(last, &[]));
        let eleven = [11, 0, 0, 0, 8];
        let twelve = [12, 0, 0, 0, 8];
        // Two keycards make six, one makes five: the ask pays from anywhere.
        let good = [(one, 50, eleven), (two, 50, twelve)];
        // Six is on three times in ten.
        let none = [(zero, 45, eleven), (one, 25, eleven), (two, 30, twelve)];
        let t = turn(&good, "3D");
        assert!(ask_1430(&t, "4N", 0, &[], &[]) > 1.0);
        assert!(ask_1430(&t, "4D", 0, &[], &[]) > 1.0);
        let t = turn(&none, "3D");
        assert_eq!(t.now.best, bid("5C"));
        // 5D lost 5C, and 6C goes down; under Minorwood the answer is 4S.
        assert!(ask_1430(&t, "4N", 0, &[], &[]) < 0.0);
        assert!(ask_1430(&t, "4D", 0, &[], &[]) > 1.0);
        assert!(ask_1430(&t, "4C", 0, &[], &[]) > 1.0);
        // Stepping over 4H to 4NT puts the same answers past 5C again.
        let over = ["4H", "4S", "4N", "5C"];
        assert!(ask_1430(&t, "4D", 0, &over, &[]) < 0.0);
    }

    /// Kickback: with hearts, 4S asks and every answer is at or under 5H; over 4NT the answer 5S
    /// (two with the queen) is past it.
    #[test]
    fn kickback_keeps_five_hearts() {
        let me = "A5.K9762.KQ3.AQ3"; // three keycards, no queen of hearts
        let two_q = "K432.AQ43.A42.52";
        let one = "KQJ2.AJ43.J42.K2";
        let t = turn_on(
            me,
            &[
                // Two with the queen, and yet no slam: 5S has passed five hearts.
                (two_q, 50, [0, 0, 11, 0, 9]),
                (one, 50, [0, 0, 12, 0, 9]),
            ],
            &spot("4C", &[]),
        );
        let (four_nt, kickback) = (
            ask_1430(&t, "4N", 2, &[], &[]),
            ask_1430(&t, "4S", 2, &[], &[]),
        );
        assert!(kickback > four_nt + 1.0, "{kickback} {four_nt}");
    }

    #[test]
    fn a_relay_taken_after_the_answer_is_no_contract() {
        let t = turn_on(
            ME,
            &[("KQ2.K543.Q52.K52", 20, [0, 0, 10, 0, 8])],
            &spot("3S", &[]),
        );
        let at = |taken: &'static str| {
            let g = t
                .groups(&|_, _| Some(bid("4D")), &|_| vec![bid(taken)])
                .unwrap();
            ask_gain(&t.priced, &t.now, &g, 0.0).unwrap()
        };
        // After 4D the next relay is 4H: the game has gone.
        assert!(at("4H") < 0.0);
        assert!(at("4S").abs() < 1e-9);
    }

    /// A question answered by one queen: the next step without it, the one after with it.
    fn queen(ask: &str, suit: usize) -> Question {
        let q = honours::card_bit(suit, 2);
        Question {
            ask: bid(ask),
            steps: std::sync::Arc::new((0..=u16::MAX).map(|h| 1 + u8::from(h & q > 0)).collect()),
            cap: 40,
            which: (0, suit as u8),
        }
    }

    /// The spade queen and the diamond queen, with and without: the first two have the spade
    /// queen, the first and third the diamond queen.
    const QUEENS: [&str; 4] = [
        "KQ2.K543.Q52.K52",
        "KQ2.K543.J52.K52",
        "KJ2.K543.Q52.K52",
        "KJ2.K543.J52.K52",
    ];

    /// `n` of those hands as they come, hearts taking the tricks `tricks` says (by the hand and a
    /// throw of a coin).
    fn queens(n: usize, seed: &mut u32, tricks: impl Fn(usize, bool) -> u8) -> Turn {
        let mut throw = |of: u32| {
            *seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (*seed >> 16) % of
        };
        let lot: Vec<(&str, usize, [u8; 5])> = (0..n)
            .map(|_| {
                let k = throw(4) as usize;
                (QUEENS[k], 1, [0, 0, tricks(k, throw(2) == 1), 0, 11])
            })
            .collect();
        turn_on(ME, &lot, &spot("4C", &[]))
    }

    /// Twelve tricks opposite the spade queen, eleven without it.
    fn by_the_spade_queen() -> Turn {
        queens(200, &mut 7, |k, _| if k < 2 { 12 } else { 11 })
    }

    /// The gain of asking for the diamond queen at `first`, the spade queen being the question
    /// `second` after either answer, `depth` questions in all.
    fn two_questions(t: &Turn, first: &str, second: &str, depth: i32) -> f64 {
        let next = queen(second, 3);
        let public = HonSet::full();
        let follow = |q: &Question, _: i32, _: &HonSet| (q.which.1 == 1).then(|| next.clone());
        let g = t.relay_groups(&queen(first, 1), &public, &follow, &|_| Vec::new(), depth);
        ask_gain(&t.priced, &t.now, &g, 0.0).expect("a gain")
    }

    #[test]
    fn a_question_is_worth_what_the_next_one_will_tell() {
        let t = by_the_spade_queen();
        let one = two_questions(&t, "4D", "4N", 1);
        assert!(one < 0.5, "{one}");
        let two = two_questions(&t, "4D", "4N", 2);
        assert!(two > 2.0, "{two}");
        // Nothing follows the second question.
        assert_eq!(two, two_questions(&t, "4D", "4N", 3));
    }

    /// The same two questions with the second one's answers past five hearts: the hands without
    /// the queen have nowhere to stop, so nothing is gained.
    #[test]
    fn the_next_question_is_charged_for_what_its_answers_pass() {
        let t = by_the_spade_queen();
        let g = two_questions(&t, "4D", "5N", 2);
        assert!(g < 0.5, "{g}");
    }

    /// Tricks that have nothing to do with the answers: looking further must not find a gain in
    /// the accidents of small groups.
    #[test]
    fn looking_ahead_makes_nothing_of_noise() {
        let (mut seed, mut sum) = (7, 0.0);
        for _ in 0..40 {
            let t = queens(80, &mut seed, |_, coin| 11 + u8::from(coin));
            sum += two_questions(&t, "4D", "4N", 2);
        }
        assert!(sum / 40.0 < 0.05, "{}", sum / 40.0);
    }

    #[test]
    fn closeness_reads_the_same_layouts() {
        let hands = [("KQ2.K543.Q52.K52", 20, [0, 0, 12, 0, 11])];
        let c = turn_on(ME, &hands, &spot("3S", &[])).closeness(None);
        assert_eq!(c.best, "6H");
        assert_eq!(c.unit, "IMP");
        assert!((c.p_make_best - 1.0).abs() < 1e-9);
        assert!(c.margin > 4.0 && c.p_right > 0.99 && c.grey == 0, "{c:?}");
        assert_eq!(c.layouts, 20);
        // Half the layouts make slam and half do not: a coin toss between 6H and the game.
        let hands = [
            ("KQ2.K543.Q52.K52", 20, [0, 0, 12, 0, 11]),
            ("KQ2.J543.Q52.K52", 20, [0, 0, 10, 0, 9]),
        ];
        let c = turn_on(ME, &hands, &spot("3S", &[])).closeness(Some(1.5));
        assert!(c.p_make_best <= 1.0 && c.next.is_some());
        assert!(c.p_right > 0.0 && c.p_right <= 1.0 && c.grey <= 100);
        assert_eq!(c.ask_worth, Some(1.5));
        let m = serde_json::to_value(&c).unwrap();
        assert!(m["best"].is_string() && m["unit"] == "IMP");
    }

    #[test]
    fn bids_are_named() {
        assert_eq!(bid_name(bid("3N")), "3NT");
        assert_eq!(bid_name(bid("6S")), "6S");
    }
}
