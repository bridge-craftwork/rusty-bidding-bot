//! Layer A: one suit at a time (docs/TRICK-COUNTER.md 2.1). An offline single-suit solver,
//! written here from the rules of the game (no external code).
//!
//! A suit position is the 13 cards of one suit dealt to four hands: seat 0 declarer (`D`),
//! 1 his left-hand opponent (`W`), 2 dummy (`M`), 3 his right-hand opponent (`E`), played
//! clockwise in that order. A hand is a 13-bit mask, bit r the rank r (0 the deuce, 12 the
//! ace). The suit is played alone, every trick led in it until the cards are gone, and the
//! count is declarer's side's tricks (seats 0 and 2).
//!
//! Single-suit conventions (entries are not modelled):
//! - a hand with no card in the suit passes its turn;
//! - the winner of a trick leads the next; if he has no card left his partner leads (an
//!   entry is assumed), and if the whole side has none the next opponent with cards leads.
//!
//! Two kinds of answer:
//! - **dd** ([`Solver::dd`]): both sides see every card and play it best. The number of
//!   tricks the suit gives when the defence also knows the layout; the declarer's side
//!   "guesses right" every time.
//! - **sd** ([`Solver::pimc_row`]): declarer sees his two hands and the cards played, not the
//!   defenders' hands. He picks each play to maximise the average of the double-dummy
//!   values over the layouts still consistent with what he has seen, weighted by the
//!   chance of each (the usual "perfect information Monte Carlo" declarer, here exact:
//!   every layout is enumerated). The defenders see everything and take the play that is
//!   worst for him on the true layout, assuming he plays the rest double dummy. This is a
//!   model of a competent declarer guessing, not an optimal strategy (no strategy fusion
//!   is avoided), and it is one fixed policy for all targets.

use std::collections::HashMap;

pub const D: usize = 0;
pub const W: usize = 1;
pub const M: usize = 2;
pub const E: usize = 3;
pub const FULL: u16 = 0x1FFF;

pub type Hands = [u16; 4];

/// A fast hasher for the memo (the keys are already well mixed integers).
#[derive(Default, Clone, Copy)]
pub struct MixHasher(u64);

impl std::hash::Hasher for MixHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0.rotate_left(5) ^ u64::from(b)).wrapping_mul(0x517C_C1B7_2722_0A95);
        }
    }
    fn write_u64(&mut self, v: u64) {
        let x = (v ^ (v >> 31)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.0 = x ^ (x >> 29);
    }
}

type Map = HashMap<u64, u8, std::hash::BuildHasherDefault<MixHasher>>;

/// A memo in two generations: a value is looked up in the new one, then
/// the old (and moved up when found there); `age` drops the old one and
/// makes the new one old. So a trimmed memo keeps what was used lately
/// instead of starting empty (clearing it all cost ~12% of a match's
/// time, 2026-12-25).
#[derive(Default)]
struct Memo {
    new: Map,
    old: Map,
}

impl Memo {
    fn get(&mut self, k: &u64) -> Option<&u8> {
        if !self.new.contains_key(k) {
            let v = self.old.remove(k)?;
            self.new.insert(*k, v);
        }
        self.new.get(k)
    }

    fn insert(&mut self, k: u64, v: u8) {
        self.new.insert(k, v);
    }

    fn len(&self) -> usize {
        self.new.len() + self.old.len()
    }

    fn age(&mut self) {
        self.old = std::mem::take(&mut self.new);
    }
}

/// The ranks nobody holds are removed, so equal positions share one key.
fn compact(h: Hands) -> Hands {
    let all = h[0] | h[1] | h[2] | h[3];
    if all & (all.wrapping_add(1)) == 0 {
        // Already 0..n contiguous from rank 0.
        return h;
    }
    let mut out = [0u16; 4];
    let mut i = 0;
    for b in 0..13 {
        if all >> b & 1 == 1 {
            for s in 0..4 {
                if h[s] >> b & 1 == 1 {
                    out[s] |= 1 << i;
                }
            }
            i += 1;
        }
    }
    out
}

fn key(h: Hands, leader: usize) -> u64 {
    u64::from(h[0])
        | u64::from(h[1]) << 13
        | u64::from(h[2]) << 26
        | u64::from(h[3]) << 39
        | (leader as u64) << 52
}

/// Who leads when `leader` has no card: his partner, else the next opponent with cards.
fn lead_from(h: &Hands, leader: usize) -> usize {
    for k in [0, 2, 1, 3] {
        let s = (leader + k) % 4;
        if h[s] != 0 {
            return s;
        }
    }
    leader
}

/// One representative of each run of equivalent cards of `seat`: his cards with no card of
/// another hand (or on the table) between them play identically, so only the lowest of each
/// run is tried. `table` is the ranks already played to this trick.
fn reps(h: &Hands, seat: usize, table: u16) -> impl Iterator<Item = u16> {
    let all = h[0] | h[1] | h[2] | h[3] | table;
    let mine = h[seat];
    let mut out = [0u16; 13];
    let mut n = 0;
    let mut prev_mine = false; // the next lower card present in `all` is mine
    for b in 0..13 {
        let bit = 1u16 << b;
        if all & bit == 0 {
            continue;
        }
        if mine & bit != 0 {
            if !prev_mine {
                out[n] = bit;
                n += 1;
            }
            prev_mine = true;
        } else {
            prev_mine = false;
        }
    }
    out.into_iter().take(n)
}

fn rank_of(bit: u16) -> i8 {
    bit.trailing_zeros() as i8
}

#[derive(Default)]
pub struct Solver {
    memo: Memo,
    /// The memo of the round-limited and run variants ([`Solver::capped`], [`Solver::run`]).
    memo_k: Memo,
}

/// How the first trick is led.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lead {
    /// Declarer's side leads, from either hand (declarer chooses; dd: best, sd: by belief).
    Ours,
    /// A given seat leads (the defence's lead: the opening lead is West's).
    Seat(usize),
}

impl Solver {
    pub fn new() -> Solver {
        Solver::default()
    }

    /// Age the memo when its new generation has grown past half of `max`
    /// states: what was not used since the last time is dropped (`Memo`),
    /// so the two generations together hold about `max` at most.
    pub fn trim(&mut self, max: usize) {
        if self.memo.new.len() + self.memo_k.new.len() > max / 2 {
            self.memo.age();
            self.memo_k.age();
        }
    }

    pub fn memo_len(&self) -> usize {
        self.memo.len() + self.memo_k.len()
    }

    /// Our tricks within the first `cap` rounds of the suit, `leader` on lead (double dummy,
    /// both sides playing to that count). With `cap` at least the longest hand it is
    /// [`Solver::dd`]. The plan reads a hand's losers from it: the rounds lost while that
    /// hand still follows.
    pub fn capped(&mut self, h: Hands, leader: usize, cap: u8) -> u8 {
        self.value_k(h, leader, cap.min(13))
    }

    /// Our tricks taken one after another from the start, before the other side wins one
    /// (at most `cap` rounds): what can be cashed without losing the lead (double dummy).
    pub fn run(&mut self, h: Hands, leader: usize, cap: u8) -> u8 {
        self.value_k(h, leader, 0x80 | cap.min(13))
    }

    /// [`Solver::capped`] with our side leading every round after the first: a round the
    /// defence wins does not give us its lead back into our tenace (in a whole deal it
    /// exits in another suit). What declarer gets from the suit by his own leads.
    pub fn capped_ours_lead(&mut self, h: Hands, leader: usize, cap: u8) -> u8 {
        self.value_k(h, leader, 0x40 | cap.min(13))
    }

    /// The general variant: our tricks in the first `cap` rounds; `ours_lead` as in
    /// [`Solver::capped_ours_lead`]; `run` stops at the first round lost; `no_transfer`
    /// gives no free entry: when our hand that should lead has no card left in the suit,
    /// partner may not take over (the suit stops there), so a blocked suit counts only
    /// what it gives without an outside entry.
    pub fn capped_kind(
        &mut self,
        h: Hands,
        leader: usize,
        cap: u8,
        ours_lead: bool,
        run: bool,
        no_transfer: bool,
    ) -> u8 {
        let mut kind = cap.min(13);
        if ours_lead {
            kind |= 0x40;
        }
        if run {
            kind |= 0x80;
        }
        if no_transfer {
            kind |= 0x20;
        }
        self.value_k(h, leader, kind)
    }

    /// The variants: `kind` low bits (0..=13) the rounds left, bit 5 set for no free
    /// transfer to partner, bit 6 when our side leads every round, bit 7 for a run.
    fn value_k(&mut self, h: Hands, leader: usize, kind: u8) -> u8 {
        if kind & 0x1F == 0 || h.iter().all(|&x| x == 0) {
            return 0;
        }
        if kind & 0x20 != 0 && leader % 2 == 0 && h[leader] == 0 && h[leader ^ 2] != 0 {
            return 0;
        }
        let leader = lead_from(&h, leader);
        // A cap at or above the longest holding is no cap: one memo entry for all of them.
        let longest = h.iter().map(|x| x.count_ones()).max().unwrap_or(0) as u8;
        let kind = if kind & 0x1F > longest {
            (kind & !0x1F) | longest
        } else {
            kind
        };
        let h = compact(h);
        let k = key(h, leader) | u64::from(kind) << 54;
        if let Some(&v) = self.memo_k.get(&k) {
            return v;
        }
        let v = self.trick_k(h, leader, 0, -1, leader, 0, kind);
        self.memo_k.insert(k, v);
        v
    }

    #[allow(clippy::too_many_arguments)]
    fn trick_k(
        &mut self,
        h: Hands,
        leader: usize,
        pos: usize,
        best_rank: i8,
        best_seat: usize,
        table: u16,
        kind: u8,
    ) -> u8 {
        if pos == 4 {
            let won = best_seat % 2 == 0;
            let run = kind & 0x80 != 0;
            if run && !won {
                return 0;
            }
            if !won && kind & 0x40 != 0 {
                // We lead again, from the better of our hands (with no free transfer,
                // an empty hand cannot lead: value_k returns 0 for it).
                let a = if h[0] != 0 {
                    self.value_k(h, 0, kind - 1)
                } else {
                    0
                };
                let b = if h[2] != 0 {
                    self.value_k(h, 2, kind - 1)
                } else {
                    0
                };
                return a.max(b);
            }
            return u8::from(won) + self.value_k(h, best_seat, kind - 1);
        }
        let seat = (leader + pos) % 4;
        if h[seat] == 0 {
            return self.trick_k(h, leader, pos + 1, best_rank, best_seat, table, kind);
        }
        let ours = seat % 2 == 0;
        let mut best = if ours { 0u8 } else { u8::MAX };
        for c in reps(&h, seat, table) {
            let mut h2 = h;
            h2[seat] &= !c;
            let r = rank_of(c);
            let (br, bs) = if r > best_rank {
                (r, seat)
            } else {
                (best_rank, best_seat)
            };
            let v = self.trick_k(h2, leader, pos + 1, br, bs, table | c, kind);
            if ours {
                best = best.max(v);
            } else {
                best = best.min(v);
            }
        }
        best
    }

    /// Our tricks from a trick boundary: `leader` to lead.
    pub fn value(&mut self, h: Hands, leader: usize) -> u8 {
        if h.iter().all(|&x| x == 0) {
            return 0;
        }
        let leader = lead_from(&h, leader);
        let h = compact(h);
        let k = key(h, leader);
        if let Some(&v) = self.memo.get(&k) {
            return v;
        }
        let v = self.trick(h, leader, 0, -1, leader, 0);
        self.memo.insert(k, v);
        v
    }

    /// Our tricks from a point inside a trick: `pos` plays made, `best_rank`/`best_seat` the
    /// winner so far, `table` the ranks played.
    fn trick(
        &mut self,
        h: Hands,
        leader: usize,
        pos: usize,
        best_rank: i8,
        best_seat: usize,
        table: u16,
    ) -> u8 {
        if pos == 4 {
            let won = u8::from(best_seat % 2 == 0);
            return won + self.value(h, best_seat);
        }
        let seat = (leader + pos) % 4;
        if h[seat] == 0 {
            return self.trick(h, leader, pos + 1, best_rank, best_seat, table);
        }
        let ours = seat % 2 == 0;
        let mut best = if ours { 0u8 } else { u8::MAX };
        for c in reps(&h, seat, table) {
            let mut h2 = h;
            h2[seat] &= !c;
            let r = rank_of(c);
            let (br, bs) = if r > best_rank {
                (r, seat)
            } else {
                (best_rank, best_seat)
            };
            let v = self.trick(h2, leader, pos + 1, br, bs, table | c);
            if ours {
                best = best.max(v);
            } else {
                best = best.min(v);
            }
        }
        best
    }

    /// Double-dummy tricks for declarer's side with `leader` on lead at the start.
    pub fn dd(&mut self, h: Hands, leader: usize) -> u8 {
        self.value(h, leader)
    }

    /// Best of declarer's two hands to lead (double dummy).
    pub fn dd_ours(&mut self, h: Hands) -> u8 {
        let a = if h[D] != 0 { self.value(h, D) } else { 0 };
        let b = if h[M] != 0 { self.value(h, M) } else { 0 };
        a.max(b)
    }

    /// The tricks of every leader at once, `[D, W, M, E]` on lead (an empty hand's lead
    /// passes as the rule says).
    pub fn dd_by_leader(&mut self, h: Hands) -> [u8; 4] {
        [
            self.value(h, D),
            self.value(h, W),
            self.value(h, M),
            self.value(h, E),
        ]
    }

    // ---- single dummy: the PIMC declarer ----------------------------------------

    /// Declarer's tricks on every layout of the cards his side does not hold, as the
    /// PIMC declarer (module docs) plays them with the first trick led per `lead`. One row
    /// per layout: the mask of the opponents' cards that West holds, and the tricks.
    pub fn pimc_row(&mut self, d: u16, m: u16, lead: Lead) -> PimcRow {
        let opp = !(d | m) & FULL;
        let k = opp.count_ones() as usize;
        let cards: Vec<u16> = (0..13)
            .map(|b| 1u16 << b)
            .filter(|b| opp & b != 0)
            .collect();
        let mut layouts = Vec::with_capacity(1 << k);
        for sub in 0..(1u32 << k) {
            let mut w = 0u16;
            for (i, c) in cards.iter().enumerate() {
                if sub >> i & 1 == 1 {
                    w |= c;
                }
            }
            layouts.push(w);
        }
        // The chance of each layout given only the sizes: West holds j of the k cards, so
        // 13 - j of his cards lie elsewhere among the 26 - k unseen: C(26-k, 13-j).
        let weights: Vec<f64> = layouts
            .iter()
            .map(|w| comb(26 - k, 13 - w.count_ones() as usize))
            .collect();
        let mut sim = Sim {
            solver: self,
            d,
            m,
            opp,
            layouts: &layouts,
            weights: &weights,
            decisions: HashMap::new(),
        };
        let tricks: Vec<u8> = layouts.iter().map(|&w| sim.play(w, lead)).collect();
        PimcRow {
            opp,
            layouts,
            weights,
            tricks,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PimcRow {
    /// The opponents' cards.
    pub opp: u16,
    /// West's cards in each layout (East holds the rest of `opp`).
    pub layouts: Vec<u16>,
    pub weights: Vec<f64>,
    pub tricks: Vec<u8>,
}

impl PimcRow {
    /// The tricks on the layout where West holds exactly `w`.
    pub fn at(&self, w: u16) -> Option<u8> {
        self.layouts
            .iter()
            .position(|&x| x == w)
            .map(|i| self.tricks[i])
    }

    /// The mean tricks over the layouts, by their chances.
    pub fn mean(&self) -> f64 {
        let tw: f64 = self.weights.iter().sum();
        self.tricks
            .iter()
            .zip(&self.weights)
            .map(|(&t, w)| f64::from(t) * w)
            .sum::<f64>()
            / tw
    }
}

fn comb(n: usize, k: usize) -> f64 {
    if k > n {
        return 0.0;
    }
    let mut r = 1.0f64;
    for i in 0..k {
        r = r * (n - i) as f64 / (i + 1) as f64;
    }
    r
}

struct Sim<'a> {
    solver: &'a mut Solver,
    d: u16,
    m: u16,
    opp: u16,
    layouts: &'a [u16],
    weights: &'a [f64],
    /// Declarer's choice at a point of the play, by what he has seen (the cards played, in
    /// order, with passes): (seat, card). The same view always chooses the same play.
    decisions: HashMap<Vec<u8>, (usize, u16)>,
}

/// The play so far on one layout.
struct Play {
    h: Hands,
    /// What each seat has played, and whether a defender is known to be out of cards.
    played: [u16; 4],
    out: [bool; 4],
    /// The plays in order (`seat << 4 | rank`, 0xFF a pass): what declarer has seen.
    hist: Vec<u8>,
}

impl Sim<'_> {
    /// Play one layout (`w`: West's cards) to the end; declarer's tricks.
    fn play(&mut self, w: u16, lead: Lead) -> u8 {
        let e = self.opp & !w;
        let mut p = Play {
            h: [self.d, w, self.m, e],
            played: [0; 4],
            out: [false; 4],
            hist: Vec::new(),
        };
        let mut ours = 0u8;
        // The first trick: declarer's side picks seat and card by belief; otherwise the
        // given seat leads.
        let (mut ls, mut forced) = match lead {
            Lead::Ours => {
                let (s, c) = self.decide(&p.h, &p.played, &p.out, &p.hist, 0, None);
                (s, Some(c))
            }
            Lead::Seat(s) => (lead_from(&p.h, s), None),
        };
        loop {
            let win = self.trick(&mut p, ls, forced.take());
            ours += u8::from(win % 2 == 0);
            if p.h.iter().all(|&x| x == 0) {
                return ours;
            }
            ls = lead_from(&p.h, win);
        }
    }

    /// One trick led by `ls` (`forced`: his card); returns the winner.
    fn trick(&mut self, p: &mut Play, ls: usize, forced: Option<u16>) -> usize {
        let mut table = 0u16;
        let (mut br, mut bs) = (-1i8, ls);
        for pos in 0..4 {
            let seat = (ls + pos) % 4;
            if p.h[seat] == 0 {
                if seat % 2 == 1 {
                    p.out[seat] = true;
                }
                p.hist.push(0xFF);
                continue;
            }
            let c = match (pos, forced) {
                (0, Some(c)) => c,
                _ => self.choose(
                    &p.h, seat, pos, ls, br, bs, table, &p.played, &p.out, &p.hist,
                ),
            };
            p.h[seat] &= !c;
            p.played[seat] |= c;
            p.hist.push((seat as u8) << 4 | rank_of(c) as u8);
            table |= c;
            let r = rank_of(c);
            if r > br {
                br = r;
                bs = seat;
            }
        }
        bs
    }

    /// The card `seat` plays: a defender takes the one that leaves declarer fewest tricks on
    /// the true layout; declarer's side by belief (`decide`).
    #[allow(clippy::too_many_arguments)]
    fn choose(
        &mut self,
        h: &Hands,
        seat: usize,
        pos: usize,
        leader: usize,
        br: i8,
        bs: usize,
        table: u16,
        played: &[u16; 4],
        out: &[bool; 4],
        hist: &[u8],
    ) -> u16 {
        if seat % 2 == 1 {
            let mut best: Option<(u8, u16)> = None;
            for c in reps(h, seat, table) {
                let mut h2 = *h;
                h2[seat] &= !c;
                let r = rank_of(c);
                let (b2r, b2s) = if r > br { (r, seat) } else { (br, bs) };
                let v = self.solver.trick(h2, leader, pos + 1, b2r, b2s, table | c);
                if best.is_none_or(|(bv, _)| v < bv) {
                    best = Some((v, c));
                }
            }
            return best.map_or(0, |b| b.1);
        }
        let (_, c) = self.decide(
            h,
            played,
            out,
            hist,
            table,
            Some((seat, pos, leader, br, bs)),
        );
        c
    }

    /// Declarer's play by belief: over the layouts consistent with what he has seen, the
    /// card with the highest weighted average of the double-dummy values. `inner` is the
    /// seat and trick state (`None`: the opening lead, either hand may lead).
    fn decide(
        &mut self,
        h: &Hands,
        played: &[u16; 4],
        out: &[bool; 4],
        hist: &[u8],
        table: u16,
        inner: Option<(usize, usize, usize, i8, usize)>,
    ) -> (usize, u16) {
        let mut memo_key = hist.to_vec();
        memo_key.push(0xFE);
        if let Some(&r) = self.decisions.get(&memo_key) {
            return r;
        }
        // Layouts consistent with the plays of West and East so far.
        let consistent: Vec<usize> = (0..self.layouts.len())
            .filter(|&i| {
                let w = self.layouts[i];
                let e = self.opp & !w;
                let ok_w =
                    played[W] & !w == 0 && (!out[W] || w.count_ones() == played[W].count_ones());
                let ok_e =
                    played[E] & !e == 0 && (!out[E] || e.count_ones() == played[E].count_ones());
                ok_w && ok_e
            })
            .collect();
        // Candidates: (seat, card).
        let seats: Vec<usize> = match inner {
            None => vec![D, M],
            Some((seat, ..)) => vec![seat],
        };
        let mut best: Option<(f64, usize, u16)> = None;
        for &seat in &seats {
            if h[seat] == 0 {
                continue;
            }
            for c in reps(h, seat, table) {
                let mut total = 0.0;
                let mut wsum = 0.0;
                for &i in &consistent {
                    let w = self.layouts[i];
                    let e = self.opp & !w;
                    let mut hh: Hands = [h[D], w & !played[W], h[M], e & !played[E]];
                    hh[seat] &= !c;
                    let v = match inner {
                        None => {
                            let r = rank_of(c);
                            self.solver.trick(hh, seat, 1, r, seat, c)
                        }
                        Some((_, pos, leader, br, bs)) => {
                            let r = rank_of(c);
                            let (b2r, b2s) = if r > br { (r, seat) } else { (br, bs) };
                            self.solver.trick(hh, leader, pos + 1, b2r, b2s, table | c)
                        }
                    };
                    total += f64::from(v) * self.weights[i];
                    wsum += self.weights[i];
                }
                let avg = if wsum > 0.0 { total / wsum } else { 0.0 };
                if best.is_none_or(|(b, ..)| avg > b + 1e-9) {
                    best = Some((avg, seat, c));
                }
            }
        }
        let (_, s, c) = best.unwrap_or((0.0, seats[0], 0));
        self.decisions.insert(memo_key, (s, c));
        (s, c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parse "AKQ J10 ..." style holdings: A K Q J T 9..2, `-` for none.
    pub fn mask(s: &str) -> u16 {
        let mut m = 0u16;
        for ch in s.chars() {
            let r = match ch {
                'A' => 12,
                'K' => 11,
                'Q' => 10,
                'J' => 9,
                'T' => 8,
                '9' => 7,
                '8' => 6,
                '7' => 5,
                '6' => 4,
                '5' => 3,
                '4' => 2,
                '3' => 1,
                '2' => 0,
                _ => continue,
            };
            m |= 1 << r;
        }
        m
    }

    fn hands(d: &str, w: &str, m: &str, e: &str) -> Hands {
        let h = [mask(d), mask(w), mask(m), mask(e)];
        assert_eq!(h.iter().fold(0, |a, x| a | x), FULL, "all 13 cards");
        assert_eq!(h.iter().map(|x| x.count_ones()).sum::<u32>(), 13);
        h
    }

    #[test]
    fn capped_and_run_variants() {
        let mut s = Solver::new();
        // AKQ opposite xxx, defenders 4-3: three quick tricks, no more.
        let h = hands("AKQ", "J987", "654", "T32");
        assert_eq!(s.capped(h, D, 3), 3);
        assert_eq!(s.run(h, D, 13), 3);
        // Axxx opposite xx (defenders KQJ.. ): the ace wins round 1, then two losers; a 3-3
        // split would give the long card, here 4-3 it does not.
        let h = hands("A543", "KQJ9", "76", "T82");
        assert_eq!(s.dd(h, D), 1);
        assert_eq!(s.capped(h, D, 1), 1);
        assert_eq!(s.run(h, D, 13), 1);
        // Kxxxx opposite A: run is two (A then K), total depends on the split.
        let h = hands("K5432", "QJ", "A", "T9876");
        assert_eq!(s.run(h, D, 13), 2);
        assert_eq!(s.capped(h, D, 1), 1);
        // The defenders' run: rotate so West sits at seat 0.
        let h = hands("Q32", "AKJ", "654", "T987");
        let rot = [h[W], h[M], h[E], h[D]];
        assert_eq!(
            s.run(rot, 0, 3),
            2,
            "AK cash, then the queen (Q32) wins the third round"
        );
        // Q opposite J983 against K6542 (W) and AT7 (E): K drops the queen, then AT sit
        // over J98, so the defence runs three before the jack wins; four in all.
        let h = hands("Q", "K6542", "J983", "AT7");
        let rot = [h[W], h[M], h[E], h[D]];
        assert_eq!(s.run(rot, 0, 13), 3);
        assert_eq!(s.dd(rot, 0), 4);
    }

    #[test]
    fn aq_opposite_xx_finesse_depends_on_the_king() {
        // AQ opposite 32, dummy leading toward the AQ: the king with East (second hand, over
        // the lead) is finessable: 2 tricks; with West (behind the AQ) only the ace: 1.
        let mut s = Solver::new();
        let h = hands("AQ", "9876", "32", "KJT54"); // king East
        assert_eq!(s.dd(h, M), 2);
        let h = hands("AQ", "K9876", "32", "JT54"); // king West
        assert_eq!(s.dd(h, M), 1);
    }

    #[test]
    fn akqj_opposite_xxxx_is_four_sure_tricks() {
        // AKQJ opposite 5432 wins four tricks at any split of the other five cards.
        let (d, m) = (mask("AKQJ"), mask("5432"));
        let opp = !(d | m) & FULL;
        let cards: Vec<u16> = (0..13)
            .map(|b| 1u16 << b)
            .filter(|b| opp & b != 0)
            .collect();
        let mut s = Solver::new();
        for sub in 0..(1u32 << cards.len()) {
            let mut w = 0u16;
            for (i, c) in cards.iter().enumerate() {
                if sub >> i & 1 == 1 {
                    w |= c;
                }
            }
            let h = [d, w, m, opp & !w];
            assert!(s.dd(h, D) >= 4, "layout {sub}");
            assert!(s.dd(h, W) >= 4, "layout {sub} West leads");
        }
    }

    #[test]
    fn pimc_declarer_finesses_the_queen() {
        // AQ opposite xx, declarer leading: he leads from dummy toward the AQ and finesses,
        // so he scores two tricks when the king is with East and one when it is with West.
        // A good-enough check that the PIMC declarer picks the finesse: a means near 2
        // and near 1.
        let (d, m) = (mask("AQ"), mask("32"));
        let mut s = Solver::new();
        let row = s.pimc_row(d, m, Lead::Ours);
        let k = mask("K");
        let (mut with_e, mut with_w) = (Vec::new(), Vec::new());
        for (i, &w) in row.layouts.iter().enumerate() {
            if w & k != 0 {
                with_w.push(f64::from(row.tricks[i]));
            } else {
                with_e.push(f64::from(row.tricks[i]));
            }
        }
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        assert!(mean(&with_e) >= 1.9, "king onside: {}", mean(&with_e));
        assert!(mean(&with_w) <= 1.1, "king offside: {}", mean(&with_w));
    }

    #[test]
    fn aq_opposite_xx_makes_two_tricks_half_the_time() {
        // The classic: a finesse for the king is 50% (the 13/13 vacant-places weights give
        // it exactly half: the king is as likely with either defender).
        let (d, m) = (mask("AQ"), mask("32"));
        let mut s = Solver::new();
        let row = s.pimc_row(d, m, Lead::Ours);
        let tw: f64 = row.weights.iter().sum();
        let p2: f64 = row
            .tricks
            .iter()
            .zip(&row.weights)
            .filter(|(&t, _)| t >= 2)
            .map(|(_, w)| w)
            .sum::<f64>()
            / tw;
        // Two tricks when the king is onside, and also when the king is alone offside and
        // falls: so a little over half.
        assert!((0.5..0.6).contains(&p2), "P(2 tricks) = {p2}");
        // Double dummy knows the layout, so it is never below the single-dummy declarer.
        let mut dd_total = 0.0;
        for (&w, wt) in row.layouts.iter().zip(&row.weights) {
            let h = [d, w, m, row.opp & !w];
            dd_total += f64::from(s.dd_ours(h)) * wt;
        }
        assert!(dd_total / tw >= row.mean() - 1e-9);
    }

    #[test]
    fn akxx_opposite_xxx_three_three_break() {
        // AKxx opposite xxx (the other 6 cards split): the long card makes when the suit
        // breaks 3-3 (a 4th-round winner): P(3-3) = 35.53%. Count dd tricks = 3 for 3-3
        // layouts with the defenders' honours below ours, 2 when 4-2.
        let (d, m) = (mask("AK32"), mask("654"));
        let opp = !(d | m) & FULL;
        let cards: Vec<u16> = (0..13)
            .map(|b| 1u16 << b)
            .filter(|b| opp & b != 0)
            .collect();
        assert_eq!(cards.len(), 6);
        let mut s = Solver::new();
        let (mut p33, mut tot) = (0.0, 0.0);
        let mut made4 = 0.0;
        for sub in 0..(1u32 << 6) {
            let mut w = 0u16;
            for (i, c) in cards.iter().enumerate() {
                if sub >> i & 1 == 1 {
                    w |= c;
                }
            }
            let j = w.count_ones() as usize;
            let wt = comb(26 - 6, 13 - j);
            tot += wt;
            // Declarer's four tricks: AK then ruff-free: AKxx opposite xxx makes 4 tricks
            // only when the defenders' cards are 3-3 (the fourth round is a winner).
            let t = s.dd_ours([d, w, m, opp & !w]);
            if j == 3 {
                p33 += wt;
                assert!(t >= 3);
            }
            if t >= 3 {
                made4 += wt;
            }
        }
        // The chance of a 3-3 split among six cards with 13/13 unseen (vacant places) is
        // C(6,3) C(20,10) / C(26,13) = 0.3553.
        let p = p33 / tot;
        assert!((p - 0.355).abs() < 0.005, "3-3 chance {p}");
        // Three tricks (the two top honours and the long card) exactly in the 3-3 layouts.
        assert!((made4 / tot - 0.3553).abs() < 0.01, "{}", made4 / tot);
    }

    #[test]
    fn memo_is_consistent_between_leaders() {
        // The same position asked twice and by different routes gives one answer.
        let h = hands("AJ52", "K98", "Q43", "T76");
        let mut s = Solver::new();
        let a = s.dd_by_leader(h);
        let b = s.dd_by_leader(h);
        assert_eq!(a, b);
        let mut fresh = Solver::new();
        assert_eq!(fresh.dd_by_leader(h), a);
    }
}
