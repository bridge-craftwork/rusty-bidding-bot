//! The engine switch (`tuning.slam.odds = counter`, docs/TRICK-COUNTER.md section 13): Layer 1's
//! chances of 11+, 12+ and 13 tricks from the trick counter instead of the table.
//!
//! The same input as the table (`slam::PartnerRanges`: partner's ranges as the knowledge holds
//! them) and the same output (`slam::Odds`), so `we.slam`, `we.grand` and `we.worth_*` change
//! their source and nothing else. Partner's hand is sampled uniformly from the ranges
//! (`deal::sample_partner`, ruling 7), the defenders are dealt from the other cards, and the
//! plan counts declarer's tricks double dummy (ruling 1) with the fixed declarer of the
//! benchmark (the longer trump hand, then more HCP, then me). The trump suit is the strain.
//!
//! One call asks for the same odds many times (every rule that reads `we.slam(x)`), so the
//! answer is memoised by its whole input and the dealing is seeded by it: the same position
//! always gives the same number. The oracle's suit memo is kept per thread across calls.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::doubling::Defenders;
use crate::facts::Facts;
use crate::grey::HandRanges;
use crate::menu::Lay;
use crate::slam::{Missing, Odds, PartnerRanges, SlamRanges};

use super::deal::{self, Rng, Suits};
use super::{frame, plan_on, DeclarerPlan, Mode, SuitOracle};

/// Layouts a decision is counted on (the benchmark used 200; at L4 that is about 24 ms a
/// strain in double dummy). `RBB_COUNTER_SAMPLES` overrides it for experiments.
pub const SAMPLES: usize = 200;

/// The odds at partner's top are counted on this share of the samples.
const TOP_SHARE: usize = 2;

/// Random hands tried for one partner sample before the suit-by-suit sampler is used.
const TRIES: usize = 3000;

/// The suit solver's memo (per thread) is aged at this many entries (`suit::Memo`, about
/// 70 MB at most): the engine runs for hours in a server. 2026-12-25: the declarer plans'
/// path never trimmed it (1.1 GB after 5,000 match positions); at 1 million a match ran
/// about 15% slower than with no cap, so 4 million.
const MEMO_CAP: usize = 4_000_000;

/// Entries kept in the answer cache before it is dropped.
const CACHE_CAP: usize = 4096;

fn samples() -> usize {
    use std::sync::OnceLock;
    static N: OnceLock<usize> = OnceLock::new();
    *N.get_or_init(|| {
        std::env::var("RBB_COUNTER_SAMPLES")
            .ok()
            .and_then(|v| v.parse().ok())
            .filter(|&n| n >= 10)
            .unwrap_or(SAMPLES)
    })
}

thread_local! {
    static ORACLE: RefCell<SuitOracle> = RefCell::new(SuitOracle {
        memo_cap: MEMO_CAP,
        ..SuitOracle::default()
    });
    static PLAN: DeclarerPlan = DeclarerPlan::default();
    static CACHE: RefCell<HashMap<String, Option<Counts>>> = RefCell::new(HashMap::new());
    static CACHE_ALL: RefCell<HashMap<String, Option<std::rc::Rc<AllCounts>>>> =
        RefCell::new(HashMap::new());
}

/// Partner's ranges for trump `t` as the suit-indexed ranges the sampler reads.
pub fn hand_ranges(t: usize, p: &PartnerRanges) -> HandRanges {
    let mut h = HandRanges::open();
    h.hcp = p.hcp;
    h.len[t] = p.len;
    for (r, s) in p.side.iter().zip((0..4).filter(|&s| s != t)) {
        h.len[s] = *r;
    }
    let qbit = 1u16 << (4 * t + 2);
    match p.q {
        Some(true) => h.honours.held |= qbit,
        Some(false) => h.honours.denied |= qbit,
        None => {}
    }
    if p.keycards & 0b11_1111 != 0b11_1111 {
        h.honours.keycards = Some((t, p.keycards));
    }
    h
}

/// Draw partner's hand with the frequency a hand has among those the ranges admit: random
/// thirteen-card hands from the cards I do not hold, kept when `deal::admits` takes them.
/// Falls back on `deal::sample_partner` (the length vector by its natural weight, then the
/// cards) for ranges so tight that rejection finds nothing; that fallback once drew each
/// suit's length uniformly within its range, which over-weighted voids and long suits.
pub fn draw_partner(me: &Suits, r: &HandRanges, rng: &mut Rng) -> Option<Suits> {
    let mut cards: Vec<(usize, u16)> = Vec::with_capacity(39);
    for s in 0..4 {
        for b in 0..13 {
            if me[s] >> b & 1 == 0 {
                cards.push((s, 1u16 << b));
            }
        }
    }
    for _ in 0..TRIES {
        // A partial shuffle: the first 13 cards are the hand.
        for i in 0..13 {
            let j = i + rng.below(cards.len() - i);
            cards.swap(i, j);
        }
        let mut h = [0u16; 4];
        for &(s, bit) in &cards[..13] {
            h[s] |= bit;
        }
        if deal::admits(r, &h) {
            return Some(h);
        }
    }
    deal::sample_partner(me, r, rng)
}

fn hcp_of(h: &Suits) -> i32 {
    (0..4)
        .map(|s| {
            [(12, 4), (11, 3), (10, 2), (9, 1)]
                .iter()
                .map(|&(r, pts)| pts * i32::from(h[s] >> r & 1))
                .sum::<i32>()
        })
        .sum()
}

fn keycards_of(h: &Suits, t: usize) -> i32 {
    (0..4).map(|s| i32::from(h[s] >> 12 & 1)).sum::<i32>() + i32::from(h[t] >> 11 & 1)
}

/// One counted layout: the keycards missing from the pair (0, 1, 2 for two or more), declarer's
/// tricks in the trump suit (and in notrump when asked), and the defenders' holdings the doubling chance reads
/// (`doubling::Defenders`, from declarer's seat).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rec {
    pub missing: u8,
    pub tricks: u8,
    /// Declarer's tricks in notrump on the same layout, when counted (a minor under the menu).
    pub nt: Option<u8>,
    pub def: Defenders,
}

/// Declarer's tricks counted on the layouts of one decision (docs/TRICK-COUNTER.md section 14).
/// The odds (`Counts::odds`) and the menu's layouts (`Counts::lays`, `Counts::answers`) are
/// read from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counts {
    pub recs: Vec<Rec>,
}

impl Counts {
    /// Layouts counted.
    pub fn total(&self) -> u32 {
        self.recs.len() as u32
    }

    /// The trick histogram of a keycard class.
    fn class(&self, m: usize) -> [u32; 14] {
        let mut c = [0u32; 14];
        for r in self.recs.iter().filter(|r| usize::from(r.missing) == m) {
            c[usize::from(r.tricks).min(13)] += 1;
        }
        c
    }

    /// The chances of 11+, 12+ and 13 tricks, overall and by keycard class (`slam::Odds`).
    pub fn odds(&self) -> Odds {
        let by: [[u32; 14]; 3] = std::array::from_fn(|m| self.class(m));
        let ge = |c: &[u32; 14], k: usize| f64::from(c[k..].iter().sum::<u32>());
        let all: [u32; 14] = std::array::from_fn(|k| by.iter().map(|b| b[k]).sum());
        let done = self.total();
        let total = f64::from(done);
        let mut by_missing = [Missing::default(); 3];
        for (m, c) in by_missing.iter_mut().zip(&by) {
            let w: f64 = c.iter().map(|&x| f64::from(x)).sum();
            if w > 0.0 {
                *m = Missing {
                    w: w / total,
                    p11: ge(c, 11) / w,
                    p12: ge(c, 12) / w,
                    p13: ge(c, 13) / w,
                };
            }
        }
        Odds {
            p11: ge(&all, 11) / total,
            p12: ge(&all, 12) / total,
            p13: ge(&all, 13) / total,
            n: u64::from(done),
            by_missing,
        }
    }

    /// The menu's layouts, of equal weight, from the records `keep` takes.
    fn lays_where(&self, keep: impl Fn(&Rec) -> bool) -> Vec<Lay> {
        let n = self.recs.iter().filter(|r| keep(r)).count().max(1) as f64;
        self.recs
            .iter()
            .filter(|r| keep(r))
            .map(|r| Lay {
                w: 1.0 / n,
                t: i32::from(r.tricks),
                nt: r.nt.map(i32::from),
                def: Some(r.def),
            })
            .collect()
    }

    /// Every layout, for the menu.
    pub fn lays(&self) -> Vec<Lay> {
        self.lays_where(|_| true)
    }

    /// The layouts split by the keycards an ask finds missing (none, one, two or more): each
    /// class's share and its layouts (empty for an empty class).
    pub fn answers(&self) -> [(f64, Vec<Lay>); 3] {
        let total = f64::from(self.total().max(1));
        std::array::from_fn(|m| {
            let n = self
                .recs
                .iter()
                .filter(|r| usize::from(r.missing) == m)
                .count();
            if n == 0 {
                return (0.0, Vec::new());
            }
            (
                n as f64 / total,
                self.lays_where(|r| usize::from(r.missing) == m),
            )
        })
    }
}

/// The defenders as the doubling chance reads them: trumps, trump honours (A, K, Q) and HCP of
/// the hand on declarer's left (behind him) and on his right (in front).
fn defenders(t: usize, lho: &Suits, rho: &Suits) -> Defenders {
    let tr = |h: &Suits| {
        (
            h[t].count_ones() as i32,
            (h[t] >> 10 & 0b111).count_ones() as i32,
        )
    };
    let (t_behind, h_behind) = tr(lho);
    let (t_front, h_front) = tr(rho);
    Defenders {
        t_behind,
        h_behind,
        t_front,
        h_front,
        hcp_behind: hcp_of(lho),
        hcp_front: hcp_of(rho),
    }
}

/// One dealt layout: partner's hand and the two defenders' (`east` is the hand that sits
/// on declarer's left when I declare). My hand is the count's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub p: Suits,
    pub east: Suits,
    pub west: Suits,
}

/// How partner's hand is drawn: uniformly over the legal hands when his lengths are exact
/// (`deal::Exact`, with the honours he has shown), else as the counter always did.
enum Draw<'a> {
    Exact(deal::Exact),
    Wide(&'a Suits, &'a HandRanges),
}

impl Draw<'_> {
    fn one(&self, rng: &mut Rng) -> Option<Suits> {
        match self {
            Draw::Exact(e) => e.draw(rng),
            Draw::Wide(me, r) => draw_partner(me, r, rng),
        }
    }
}

/// `n` layouts of partner's hand (drawn from `r`) and the defenders', seeded by `key`: the
/// same position always gives the same ones, and every strain is counted on them. Fewer when
/// the ranges let no hand through.
///
/// A hand is also asked everything partner has shown (`HandRanges::shown`). When the first draw
/// finds none that meets it all (an auction that contradicts itself), the ranges stand alone.
pub fn layouts(me: &Suits, r: &HandRanges, n: usize, key: &str) -> Vec<Layout> {
    if r.shown.is_some() {
        let out = layouts_in(me, r, n, key);
        if !out.is_empty() {
            return out;
        }
        let mut alone = r.clone();
        alone.shown = None;
        return layouts_in(me, &alone, n, key);
    }
    layouts_in(me, r, n, key)
}

fn layouts_in(me: &Suits, r: &HandRanges, n: usize, key: &str) -> Vec<Layout> {
    let mut rng = Rng(deal::fnv(key));
    let draw = match deal::Exact::new(me, r) {
        Some(e) => Draw::Exact(e),
        None => Draw::Wide(me, r),
    };
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let Some(p) = draw.one(&mut rng) else {
            // An exact sampler with no legal hand has none to give; the wide one may fail
            // one draw and succeed on the next.
            if matches!(draw, Draw::Exact(_)) || (r.shown.is_some() && out.is_empty()) {
                break;
            }
            continue;
        };
        let pool: Suits = std::array::from_fn(|i| !(me[i] | p[i]) & deal::FULL);
        let (east, west) = deal::deal_two(&pool, &mut rng);
        out.push(Layout { p, east, west });
    }
    out
}

/// The fixed declarer in trump `t`: more trumps, then more HCP, then me. True when I declare.
fn i_declare(me: &Suits, my_hcp: i32, p: &Suits, t: usize) -> bool {
    (deal::len_of(p)[t], hcp_of(p)) <= (deal::len_of(me)[t], my_hcp)
}

/// The hands in declarer's order (declarer, dummy, left, right) and the defenders as the
/// doubling chance reads them.
fn seated<'a>(
    me: &'a Suits,
    l: &'a Layout,
    t: usize,
    declare: bool,
) -> ([&'a Suits; 4], Defenders) {
    if declare {
        ([me, &l.p, &l.east, &l.west], defenders(t, &l.east, &l.west))
    } else {
        ([&l.p, me, &l.west, &l.east], defenders(t, &l.west, &l.east))
    }
}

fn missing_of(me: &Suits, p: &Suits, t: usize) -> u8 {
    (5 - keycards_of(me, t) - keycards_of(p, t)).clamp(0, 2) as u8
}

/// The tricks counted on `n` layouts, or `None` when partner's ranges let fewer than 10 hands
/// through the sampler. With `nt`, notrump is counted on the same layouts by the same declarer
/// (the plan draws nothing from the generator, so the layouts are those of the count without).
fn count(mine: &Facts, t: usize, r: &HandRanges, n: usize, key: &str, nt: bool) -> Option<Counts> {
    let me = deal::suits_of(mine);
    let my_hcp = mine.hcp;
    let lays = layouts(&me, r, n, key);
    if lays.len() < 10 {
        return None;
    }
    let mut recs = Vec::with_capacity(lays.len());
    ORACLE.with(|o| {
        PLAN.with(|plan| {
            let mut o = o.borrow_mut();
            for l in &lays {
                let declare = i_declare(&me, my_hcp, &l.p, t);
                let (h, def) = seated(&me, l, t, declare);
                let d = frame(t, h[0], h[1], h[2], h[3]);
                let tricks = plan_on(plan, &mut o, &d, Mode::Dd).tricks;
                let nt_tricks = nt.then(|| {
                    let d = frame(crate::menu::NOTRUMP, h[0], h[1], h[2], h[3]);
                    plan_on(plan, &mut o, &d, Mode::Dd).tricks.min(13)
                });
                recs.push(Rec {
                    missing: missing_of(&me, &l.p, t),
                    tricks: tricks.min(13),
                    nt: nt_tricks,
                    def,
                });
            }
        })
    });
    Some(Counts { recs })
}

/// Every strain counted on one set of layouts (docs/TRICK-COUNTER.md section 15): a suit where
/// the pair has seven cards or more on the layout, and notrump. What a placement reads
/// (every contract the caller could pick, scored on the same deals) and, by partner's hand
/// (`Layout::p`), what an ask's answers split.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllCounts {
    pub me: Suits,
    pub my_hcp: i32,
    pub lays: Vec<Layout>,
    /// Per layout, declarer's tricks in clubs, diamonds, hearts, spades and notrump (index
    /// `menu::NOTRUMP`); `None` for a suit the pair holds fewer than seven of on that layout.
    /// A suit's declarer is the fixed one for that trump; notrump's, the hand with more HCP
    /// (then me).
    pub tricks: Vec<[Option<u8>; 5]>,
}

impl AllCounts {
    /// The layouts counted.
    pub fn total(&self) -> u32 {
        self.lays.len() as u32
    }

    /// The count in strain `t` (a suit or notrump) as `Counts`, from the layouts `keep` takes
    /// that were counted in it (in a suit, the ones with a 7-card fit). For a suit the
    /// records are those `counter_counts` makes on the same layouts; `t` is the trump for
    /// the keycards missing and the defenders, and notrump (`nt`) is the all-strain
    /// column's. For notrump itself the trump is taken as spades and `missing` counts aces
    /// only.
    pub fn counts_where(&self, t: usize, nt: bool, keep: impl Fn(&Layout) -> bool) -> Counts {
        let trump = t.min(3);
        let mut recs = Vec::new();
        for (l, tr) in self.lays.iter().zip(&self.tricks) {
            let Some(x) = tr[t] else { continue };
            if !keep(l) {
                continue;
            }
            let declare = if t == crate::menu::NOTRUMP {
                (hcp_of(&l.p), 0) <= (self.my_hcp, 0)
            } else {
                i_declare(&self.me, self.my_hcp, &l.p, t)
            };
            let (_, def) = seated(&self.me, l, trump, declare);
            recs.push(Rec {
                missing: missing_of(&self.me, &l.p, trump),
                tricks: x,
                nt: if nt { tr[crate::menu::NOTRUMP] } else { None },
                def,
            });
        }
        Counts { recs }
    }

    /// `counts_where` over every layout.
    pub fn counts(&self, t: usize, nt: bool) -> Counts {
        self.counts_where(t, nt, |_| true)
    }

    /// The layouts' indexes grouped by what `key` reads of partner's hand (an ask's answer,
    /// say), in order of first appearance: the split a later term scores each group on.
    pub fn split_by<K: PartialEq>(&self, key: impl Fn(&Suits) -> K) -> Vec<(K, Vec<usize>)> {
        let mut out: Vec<(K, Vec<usize>)> = Vec::new();
        for (i, l) in self.lays.iter().enumerate() {
            let k = key(&l.p);
            match out.iter_mut().find(|(x, _)| *x == k) {
                Some((_, v)) => v.push(i),
                None => out.push((k, vec![i])),
            }
        }
        out
    }
}

/// Count every strain on `n` layouts of partner's hand drawn from `r`, seeded by `key`; `None`
/// when fewer than 10 hands go through the sampler.
fn count_all(mine: &Facts, r: &HandRanges, n: usize, key: &str) -> Option<AllCounts> {
    let me = deal::suits_of(mine);
    let my_len = deal::len_of(&me);
    let lays = layouts(&me, r, n, key);
    if lays.len() < 10 {
        return None;
    }
    let mut tricks = Vec::with_capacity(lays.len());
    ORACLE.with(|o| {
        PLAN.with(|plan| {
            let mut o = o.borrow_mut();
            for l in &lays {
                let p_len = deal::len_of(&l.p);
                let mut row = [None; 5];
                for (t, slot) in row.iter_mut().enumerate() {
                    let declare = if t == crate::menu::NOTRUMP {
                        hcp_of(&l.p) <= mine.hcp
                    } else if my_len[t] + p_len[t] >= 7 {
                        i_declare(&me, mine.hcp, &l.p, t)
                    } else {
                        continue;
                    };
                    let (h, _) = seated(&me, l, t.min(3), declare);
                    let d = frame(t, h[0], h[1], h[2], h[3]);
                    *slot = Some(plan_on(plan, &mut o, &d, Mode::Dd).tricks.min(13) as u8);
                }
                tricks.push(row);
            }
        })
    });
    Some(AllCounts {
        me,
        my_hcp: mine.hcp,
        lays,
        tricks,
    })
}

/// The counted layouts for every strain, as `count_all`, memoised on its whole input and
/// seeded by it (the same position gives the same layouts as `counter_counts` would for
/// the same ranges). Layouts: `RBB_COUNTER_SAMPLES`, else 200.
pub fn counter_all(mine: &Facts, r: &HandRanges) -> Option<std::rc::Rc<AllCounts>> {
    let n = samples();
    let hand = format!("{:?}", deal::suits_of(mine));
    let key = format!("{hand}|all|{}|{n}", ranges_key(r));
    let memo = format!("{key}{}", shown_key(r));
    if let Some(v) = CACHE_ALL.with(|c| c.borrow().get(&memo).cloned()) {
        return v;
    }
    let v = count_all(mine, r, n, &key).map(std::rc::Rc::new);
    CACHE_ALL.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= CACHE_CAP {
            c.clear();
        }
        c.insert(memo, v.clone());
    });
    v
}

/// What he has shown as text, for a memo: the numbers of its conditions.
pub(crate) fn shown_key(r: &HandRanges) -> String {
    r.shown
        .as_ref()
        .map_or_else(String::new, |s| format!("|{s:?}"))
}

/// The ranges as text for a seed or a memo: the `Debug` of the ranges (which shows an honour
/// set by its size) and a fingerprint of each honour set's holdings.
fn ranges_key(r: &HandRanges) -> String {
    let fp = |s: &Option<std::sync::Arc<crate::honours::HonSet>>| {
        s.as_ref().map_or(0, |s| {
            s.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, x| {
                (h ^ u64::from(x)).wrapping_mul(0x0000_0100_0000_01b3)
            })
        })
    };
    // What he has shown is no part of a seed (`shown_key` is the memo's), not even its absence:
    // the same ranges deal the same layouts as before it was asked.
    let mut r = r.clone();
    r.shown = None;
    let text = format!("{r:?}").replace(", shown: None", "");
    format!("{text}|{:x}|{:x}", fp(&r.honours.set), fp(&r.honours.full))
}

/// The counter's odds for trump `t`, over what partner may hold, with the odds at his top
/// beside (as `slam::odds_from`). Either is `None` when the sampler finds no hands (the caller
/// falls back on the table for it).
pub fn counter_odds(
    mine: &Facts,
    t: usize,
    p: &SlamRanges,
    top_hcp: i32,
) -> (Option<Odds>, Option<Odds>) {
    let (main, top) = counter_counts(mine, t, p, top_hcp, false);
    (main.map(|c| c.odds()), top.map(|c| c.odds()))
}

/// The counted layouts behind `counter_odds` (the same count, from the same memo): what the
/// menu reads under `tuning.slam.worth = menu`.
pub fn counter_counts(
    mine: &Facts,
    t: usize,
    p: &SlamRanges,
    top_hcp: i32,
    nt: bool,
) -> (Option<Counts>, Option<Counts>) {
    let n = samples();
    let hand = format!("{:?}", deal::suits_of(mine));
    // The seed is the position's; the memo tells the counts with notrump apart. Ranges that
    // carry honours (an honour set) seed differently from those that do not.
    let honours = if p.hand.honours.full.is_some() {
        format!("|{}", ranges_key(&p.hand))
    } else {
        String::new()
    };
    let key = format!("{hand}|{t}|{:?}{honours}|{n}", p.p);
    // What he has shown decides which hands are kept, not which are dealt: in the memo, not the
    // seed.
    let shown = shown_key(&p.hand);
    let memo = format!("{key}{shown}{}", if nt { "|nt" } else { "" });
    let main = cached(&memo, || count(mine, t, &p.hand, n, &key, nt));
    let top = if p.p.hcp.1 > p.p.hcp.0 {
        let mut hr = p.hand.clone();
        hr.hcp = (top_hcp, top_hcp);
        let tkey = format!("{key}|top{top_hcp}");
        let tmemo = format!("{tkey}{shown}{}", if nt { "|nt" } else { "" });
        cached(&tmemo, || {
            count(mine, t, &hr, (n / TOP_SHARE).max(10), &tkey, nt)
        })
    } else {
        main.clone()
    };
    (main, top)
}

fn cached(key: &str, f: impl FnOnce() -> Option<Counts>) -> Option<Counts> {
    if let Some(v) = CACHE.with(|c| c.borrow().get(key).cloned()) {
        return v;
    }
    let v = f();
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= CACHE_CAP {
            c.clear();
        }
        c.insert(key.to_string(), v.clone());
    });
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use bridge_types::Hand;

    fn f(s: &str) -> Facts {
        Facts::new(&Hand::from_pbn(s).unwrap())
    }

    /// Partner's ranges for trump `t`, with no honours shown.
    fn sr(t: usize, p: PartnerRanges) -> SlamRanges {
        SlamRanges {
            hand: hand_ranges(t, &p),
            p,
        }
    }

    fn ranges(len: (i32, i32), hcp: (i32, i32)) -> SlamRanges {
        sr(3, pr(len, hcp))
    }

    fn pr(len: (i32, i32), hcp: (i32, i32)) -> PartnerRanges {
        PartnerRanges {
            len,
            side: [(0, 13); 3],
            hcp,
            dp: (0, 40),
            tp: (0, 40),
            q: None,
            keycards: 0b11_1111,
            read_lengths: false,
        }
    }

    #[test]
    fn counter_odds_are_seeded_and_ordered() {
        let me = f("AKQ52.KQ5.A83.72");
        let p = ranges((3, 4), (10, 14));
        let (a, ta) = counter_odds(&me, 3, &p, 14);
        let (b, _) = counter_odds(&me, 3, &p, 14);
        let a = a.expect("odds");
        let b = b.expect("odds");
        assert_eq!(a.p12, b.p12);
        assert!(a.p11 >= a.p12 && a.p12 >= a.p13);
        let w: f64 = a.by_missing.iter().map(|m| m.w).sum();
        assert!((w - 1.0).abs() < 1e-9);
        // The top of his range is no worse than the range.
        assert!(ta.expect("top").p12 >= a.p12 - 0.05);
    }

    #[test]
    fn a_strong_pair_makes_the_slam_and_a_weak_one_does_not() {
        let me = f("AKQ52.KQ5.AK3.72");
        let strong = counter_odds(&me, 3, &ranges((4, 4), (15, 17)), 17)
            .0
            .unwrap();
        let weak_me = f("AQ952.K5.A83.J72");
        let weak = counter_odds(&weak_me, 3, &ranges((3, 3), (4, 6)), 6)
            .0
            .unwrap();
        assert!(strong.p12 > 0.5, "{strong:?}");
        assert!(weak.p12 < 0.2, "{weak:?}");
    }

    #[test]
    fn counts_split_by_answer_and_add_up() {
        let me = f("AKQ52.KQ5.A83.72");
        let p = ranges((3, 4), (10, 14));
        let (c, _) = counter_counts(&me, 3, &p, 14, false);
        let c = c.expect("counts");
        let (o, _) = counter_odds(&me, 3, &p, 14);
        // The odds are the counts', summed over the queen.
        assert_eq!(format!("{:?}", c.odds()), format!("{:?}", o.unwrap()));
        let l = c.lays();
        assert!((l.iter().map(|x| x.w).sum::<f64>() - 1.0).abs() < 1e-9);
        let p12: f64 = l.iter().filter(|x| x.t >= 12).map(|x| x.w).sum();
        assert!((p12 - c.odds().p12).abs() < 1e-9);
        let a = c.answers();
        assert!((a.iter().map(|x| x.0).sum::<f64>() - 1.0).abs() < 1e-9);
        for (k, (w, l)) in a.iter().enumerate() {
            if *w > 0.0 {
                assert!((l.iter().map(|x| x.w).sum::<f64>() - 1.0).abs() < 1e-9);
                assert!((w - c.odds().by_missing[k].w).abs() < 1e-9);
            }
        }
        // Every layout deals the defenders the trumps the pair lacks.
        for r in &c.recs {
            assert!(r.def.t_behind + r.def.t_front <= 13 - 5 - 3);
        }
    }

    /// Notrump counted beside a minor leaves the trump count as it was (same layouts).
    #[test]
    fn notrump_is_counted_on_the_same_layouts() {
        let me = f("A5.KQ5.AKQ852.72");
        let p = sr(1, pr((3, 4), (10, 14)));
        let (a, ta) = counter_counts(&me, 1, &p, 14, false);
        let (b, tb) = counter_counts(&me, 1, &p, 14, true);
        let (a, b) = (a.expect("counts"), b.expect("counts"));
        assert_eq!(a.recs.len(), b.recs.len());
        for (x, y) in a.recs.iter().zip(&b.recs) {
            assert_eq!((x.missing, x.tricks, x.def), (y.missing, y.tricks, y.def));
            assert!(x.nt.is_none() && y.nt.is_some());
        }
        assert_eq!(ta.map(|c| c.odds().p12), tb.map(|c| c.odds().p12));
    }

    /// Partner's exact shape (3-4-3-3 over my spades) with honours shown: a keycard answer and
    /// the set of holdings it allows.
    fn exact_ranges() -> HandRanges {
        let mut r = HandRanges::open();
        r.hcp = (9, 13);
        r.len = [(3, 3), (4, 4), (3, 3), (3, 3)];
        r.honours.keycards = Some((3, 0b110));
        r.honours.controls = Some((2, 4));
        r.honours.full = Some(std::sync::Arc::new(crate::honours::HonSet::from_fn(|h| {
            h & crate::honours::card_bit(3, 1) != 0 || h & crate::honours::card_bit(2, 0) != 0
        })));
        r
    }

    /// The layouts of an exact-shape count are legal hands, deal the rest of the cards, and are
    /// the position's: the same key gives the same ones.
    #[test]
    fn exact_layouts_are_legal_and_seeded() {
        let me = deal::suits_of(&f("AQ952.K5.A83.J72"));
        let r = exact_ranges();
        let a = layouts(&me, &r, 40, "case");
        let b = layouts(&me, &r, 40, "case");
        let c = layouts(&me, &r, 40, "other");
        assert_eq!(a.len(), 40);
        assert_eq!(a, b);
        assert_ne!(a, c);
        for l in &a {
            assert!(deal::admits(&r, &l.p));
            for s in 0..4 {
                assert_eq!(l.p[s] | l.east[s] | l.west[s] | me[s], deal::FULL);
                assert_eq!(
                    l.p[s] & l.east[s] | l.p[s] & l.west[s] | l.east[s] & l.west[s],
                    0
                );
            }
            assert_eq!(deal::len_of(&l.east).iter().sum::<i32>(), 13);
        }
        // No legal hand: no layouts, so no count.
        let mut none = exact_ranges();
        none.hcp = (30, 37);
        assert!(layouts(&me, &none, 40, "case").is_empty());
        assert!(count(&f("AQ952.K5.A83.J72"), 3, &none, 40, "case", false).is_none());
    }

    /// Every strain on one set of layouts: a suit is counted where the pair has seven cards on
    /// the layout, notrump always, and the suit's counts are those of a count of that suit alone.
    #[test]
    fn all_strains_are_counted_on_the_same_layouts() {
        let mine = f("AQ952.K5.A83.J72");
        let r = exact_ranges();
        let all = count_all(&mine, &r, 30, "case").expect("counts");
        assert_eq!(all.total(), 30);
        for tr in &all.tricks {
            // 5 spades + 3 = 8; hearts 2 + 3 = 5; diamonds 3 + 4 = 7; clubs 3 + 3 = 6.
            assert!(tr[3].is_some() && tr[1].is_some() && tr[4].is_some());
            assert!(tr[0].is_none() && tr[2].is_none());
        }
        for (t, nt) in [(3, false), (3, true), (1, false)] {
            let one = count(&mine, t, &r, 30, "case", nt).expect("counts");
            let from_all = all.counts(t, false);
            assert_eq!(one.recs.len(), from_all.recs.len());
            for (x, y) in one.recs.iter().zip(&from_all.recs) {
                assert_eq!((x.missing, x.tricks, x.def), (y.missing, y.tricks, y.def));
            }
        }
        // Splitting by partner's hand: the groups cover every layout once.
        let by = all.split_by(|p| p[3] >> 12 & 1);
        assert_eq!(by.iter().map(|(_, v)| v.len()).sum::<usize>(), 30);
        let only: Vec<_> = all.counts_where(3, false, |l| l.p[3] >> 12 & 1 == 1).recs;
        assert_eq!(
            only.len(),
            by.iter().find(|(k, _)| *k == 1).map_or(0, |(_, v)| v.len())
        );
    }

    /// The honours reach the count: a partner shown with the spade king, facing my queen and
    /// ace, takes more tricks than one known to lack it.
    #[test]
    fn shown_honours_change_the_count() {
        let mine = f("AQ952.K5.A83.J72");
        let mk = |has_k: bool| {
            let mut r = HandRanges::open();
            r.len = [(3, 3), (3, 3), (4, 4), (3, 3)];
            let bit = crate::honours::card_bit(3, 1);
            if has_k {
                r.honours.held |= bit;
            } else {
                r.honours.denied |= bit;
            }
            count_all(&mine, &r, 60, "k")
                .expect("counts")
                .counts(3, false)
        };
        let mean = |c: Counts| {
            c.recs.iter().map(|r| f64::from(r.tricks)).sum::<f64>() / f64::from(c.total())
        };
        let (with, without) = (mean(mk(true)), mean(mk(false)));
        assert!(with > without + 0.3, "{with} vs {without}");
    }

    /// Timing of the all-strain count at exact lengths with honours shown (a relay's end), and
    /// of the sampler alone. Run with
    /// `cargo test --release -p rbb-engine --lib all_strains_timing -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn all_strains_timing() {
        let hands = [
            "AQ952.K5.A83.J72",
            "AQ952.K5.A83.T72",
            "AQ952.K5.A84.J72",
            "AQ953.K5.A83.J72",
            "AQ962.K5.A83.J72",
        ];
        let r = exact_ranges();
        let (mut sample_ms, mut all_ms, mut one_ms) = (0.0, 0.0, 0.0);
        for h in hands {
            let mine = f(h);
            let me = deal::suits_of(&mine);
            let t0 = std::time::Instant::now();
            let lays = layouts(&me, &r, samples(), h);
            sample_ms += t0.elapsed().as_secs_f64() * 1e3;
            let t1 = std::time::Instant::now();
            let all = count_all(&mine, &r, samples(), h).expect("counts");
            all_ms += t1.elapsed().as_secs_f64() * 1e3;
            let t2 = std::time::Instant::now();
            let _ = count(&mine, 3, &r, samples(), h, true).expect("counts");
            one_ms += t2.elapsed().as_secs_f64() * 1e3;
            let strains = all.tricks[0].iter().filter(|x| x.is_some()).count();
            assert_eq!(lays.len(), all.lays.len());
            println!("{h}: {} layouts, {strains} strains counted", lays.len());
        }
        let n = hands.len() as f64;
        println!(
            "per decision at {} layouts: sampling {:.2} ms, every strain {:.0} ms, one suit and notrump {:.0} ms",
            samples(),
            sample_ms / n,
            all_ms / n,
            one_ms / n
        );
    }

    /// Timing of one `worth` decision under the menu, from each source: the table's odds and
    /// the counter's counts (each hand new, so the memo does not hit), then the menu. Run with
    /// `cargo test --release -p rbb-engine --lib worth_timing -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn worth_timing() {
        use crate::menu::{lays_of, lumped, worth, Scoring, WorthInput};
        let hands = [
            "AKQ52.KQ5.A83.72",
            "AKQ52.KQ5.A83.J2",
            "AKQ52.KQ5.A83.T2",
            "AKQ52.KQ5.A84.72",
            "AKQ52.KQ6.A83.72",
        ];
        let r = ranges((3, 5), (10, 14));
        let (mut table_ms, mut counter_ms, mut menu_us) = (0.0, 0.0, 0.0);
        for h in hands {
            let me = f(h);
            let t0 = std::time::Instant::now();
            let (o, top) = crate::slam::odds_from(&me, 3, &r.p).expect("table");
            let lump = |o: &Odds| lays_of(&lumped(o.p11, o.p12, o.p13));
            let ti = WorthInput {
                now: lump(&o),
                answers: o
                    .by_missing
                    .map(|m| (m.w, lays_of(&lumped(m.p11, m.p12, m.p13)))),
                top: top.as_ref().map_or(lump(&o), lump),
                vul: false,
                def_vul: false,
                doubled: true,
            };
            let _ = worth(6, 3, Scoring::ImpNv, 0.0, &ti, false);
            table_ms += t0.elapsed().as_secs_f64() * 1e3;
            let t1 = std::time::Instant::now();
            let (c, top) = counter_counts(&me, 3, &r, 14, false);
            let c = c.expect("counts");
            let ci = WorthInput {
                now: c.lays(),
                answers: c.answers(),
                top: top.map_or(c.lays(), |x| x.lays()),
                vul: false,
                def_vul: false,
                doubled: true,
            };
            let t2 = std::time::Instant::now();
            let _ = worth(6, 3, Scoring::ImpNv, 0.0, &ci, false);
            menu_us += t2.elapsed().as_secs_f64() * 1e6;
            counter_ms += t1.elapsed().as_secs_f64() * 1e3;
        }
        let n = hands.len() as f64;
        println!(
            "per decision: table + menu {:.2} ms, counter + menu {:.1} ms (the menu itself {:.1} us)",
            table_ms / n,
            counter_ms / n,
            menu_us / n
        );
    }

    /// Timing of one decision's odds (a main count and the count at his top), by how much his
    /// ranges leave open. Run with
    /// `cargo test --release -p rbb-engine --lib odds_timing -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn odds_timing() {
        let me = f("AKQ52.KQ5.A83.72");
        let cases = [
            ("narrow: 4 spades, 12-14, side lengths 3-3-3", {
                let mut r = pr((4, 4), (12, 14));
                r.side = [(3, 3), (3, 3), (3, 3)];
                sr(3, r)
            }),
            ("typical: 3-5 spades, 10-14", ranges((3, 5), (10, 14))),
            ("open: 2-8 spades, 6-17", ranges((2, 8), (6, 17))),
        ];
        for (name, r) in cases {
            for round in 0..3 {
                // A different hand each time, so the memo of answers does not hit.
                let hand = ["AKQ52.KQ5.A83.72", "AKQ52.KQ5.A83.J2", "AKQ52.KQ5.A83.T2"][round];
                let t = std::time::Instant::now();
                let (m, top) = counter_odds(&f(hand), 3, &r, r.p.hcp.1);
                println!(
                    "{name}: round {round}: {:6.1} ms (n {} / top {})",
                    t.elapsed().as_secs_f64() * 1e3,
                    m.map_or(0, |o| o.n),
                    top.map_or(0, |o| o.n)
                );
            }
        }
        let _ = me;
    }
}
