//! `we.compete`: should our side act, stop or double here?
//! (docs/phase-b/we-compete.md; Rick 2026-12-10.)
//!
//! A static answer from a small trick model (version 0, §2.2): the Law of
//! Total Tricks gives the total, the balance of power splits it at
//! `tuning.compete.hcp_per_trick` HCP a trick, and the split is spread as a
//! normal distribution over whole tricks. Three scores are compared at the
//! board's vulnerability and scoring: they play their contract (stop),
//! they play it doubled (double), we play the cheapest bid in our strain
//! (act; a failure scored `p` doubled, `1 - p` undoubled).
//!
//! The answer depends on the hand only through my HCP, my length in our
//! strain and my length in theirs, so a reader can resolve it to a
//! condition on those three numbers ([`Setting::condition`]), as `power`
//! is resolved.
//!
//! The term is evaluated wherever its inputs exist: their last bid is a
//! suit bid and holds the contract. Whether the engine acts on it (a
//! self-imposed force, a ceiling, the reading of a pass) is decided by the
//! pack's `compete when` declarations and `tuning.compete.enforce`.

use bridge_types::{Call, Direction, Strain};
use serde::Serialize;

use crate::eval::{konst, path_expr, suit_of_strain};
use crate::knowledge::{Range, SeatKnowledge, SUITS};
use crate::position::{side, Position};
use bidspec::ast::{CmpOp, Expr};

/// The answers (§0). `Defer` exists only where my pass is forcing (§5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Answer {
    Act,
    Stop,
    Double,
    Defer,
}

impl Answer {
    pub const ALL: [Answer; 4] = [Answer::Act, Answer::Stop, Answer::Double, Answer::Defer];

    pub fn as_str(self) -> &'static str {
        match self {
            Answer::Act => "act",
            Answer::Stop => "stop",
            Answer::Double => "double",
            Answer::Defer => "defer",
        }
    }

    pub fn parse(s: &str) -> Option<Answer> {
        Self::ALL.into_iter().find(|a| a.as_str() == s)
    }
}

/// The model's tuning (`tuning.compete.*`), in whole numbers: hundredths
/// where a fraction is needed, percent for chances.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompeteTuning {
    /// The engine acts on the answer in every `compete when` scope (a
    /// declaration may also say `enforce` for its own). False: shadow
    /// mode, the answer is reported and nothing else.
    pub enforce: bool,
    /// HCP of power a trick is worth, hundredths (300).
    pub hcp_per_trick: i32,
    /// The spread of the trick split, hundredths of a trick (125).
    pub spread: i32,
    /// Act must beat stop by this much: points at IMPs, percent at
    /// matchpoints (0).
    pub margin: i32,
    /// The same, added to stop in the direct seat when partner still has
    /// a call and my pass is not forcing (0 until fitted, §12 decision 5).
    pub leave_to_partner: i32,
    /// Their chance of doubling a failing contract of ours below the five
    /// level, percent (30).
    pub p_partscore: i32,
    /// At the five level and above, percent (50).
    pub p_high: i32,
}

impl Default for CompeteTuning {
    fn default() -> Self {
        CompeteTuning {
            enforce: false,
            hcp_per_trick: 300,
            spread: 125,
            margin: 0,
            leave_to_partner: 0,
            p_partscore: 30,
            p_high: 50,
        }
    }
}

pub use crate::model::score;
use crate::model::{PartnerModel, TrickModel};

/// What the position gives the model, my hand aside.
#[derive(Debug, Clone)]
pub struct Setting {
    /// Their contract: level and suit (0 clubs .. 3 spades).
    pub their_level: u8,
    pub their_suit: usize,
    /// Their contract is already doubled (or redoubled): no double.
    pub doubled: bool,
    pub our_vul: bool,
    pub their_vul: bool,
    pub imps: bool,
    /// Partner's whole range (`model::PartnerModel`).
    partner: PartnerModel,
    /// The opponents' shown floors added, by suit.
    they_min: [i32; 4],
    /// The cheapest legal level in each suit (0: none).
    cheapest: [u8; 4],
    /// Partner forced me (`Position::must_bid`): no stop.
    pub forced: bool,
    /// My pass is forcing (§5.1): no stop; defer where partner's cards
    /// decide.
    pub pass_forcing: bool,
    /// The direct seat with partner still to call (RHO holds the
    /// contract): `leave_to_partner` tilts to stop.
    pub direct: bool,
    pub tuning: CompeteTuning,
}

/// The model's inputs for one strain, as the trace prints them.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Inputs {
    #[serde(rename = "F")]
    pub f: i32,
    #[serde(rename = "G")]
    pub g: i32,
    #[serde(rename = "T")]
    pub t: i32,
    #[serde(rename = "H")]
    pub h: f64,
    #[serde(rename = "L")]
    pub l: u8,
    pub p: f64,
}

/// The three scores, as the answer compares them: expected points at
/// IMPs, the percent chance of beating the others at matchpoints.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Scores {
    pub stop: f64,
    pub double: Option<f64>,
    pub act: f64,
}

/// The answer for one strain of ours.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct StrainEval {
    /// Our strain, as a letter.
    pub strain: &'static str,
    #[serde(skip)]
    pub suit: usize,
    pub answer: Answer,
    /// The highest level at which act still beats stop (0: none).
    pub safe_level: u8,
    pub inputs: Inputs,
    pub scores: Scores,
}

/// A hand as the model sees it: HCP and suit lengths.
#[derive(Debug, Clone, Copy)]
pub struct Hand {
    pub hcp: i32,
    pub len: [i32; 4],
}

impl Setting {
    /// The setting for `actor` at `pos`, or `None` where the question does
    /// not arise: the contract is not theirs, or it is in notrump (the Law
    /// counts trumps). `pass_forcing` is §5.1's public test.
    pub fn new(
        pos: &Position,
        actor: Direction,
        tuning: CompeteTuning,
        pass_forcing: bool,
    ) -> Option<Setting> {
        let (i, level, strain) = (0..pos.calls.len())
            .rev()
            .find_map(|i| match pos.calls[i] {
                Call::Bid { level, strain } => Some((i, level, strain)),
                _ => None,
            })?;
        let by = pos.caller(i);
        if side(by) == side(actor) {
            return None;
        }
        let their_suit = suit_of_strain(strain)?;
        let doubled = pos.calls[i + 1..]
            .iter()
            .any(|c| matches!(c, Call::Double | Call::Redouble));
        let (l, r) = (actor.next(), actor.prev());
        let (lk, rk) = (pos.knowledge(l), pos.knowledge(r));
        let mut they_min = [0; 4];
        for (s, m) in they_min.iter_mut().enumerate() {
            *m = lk.len[s].lo + rk.len[s].lo;
        }
        let mut cheapest = [0u8; 4];
        for (s, c) in cheapest.iter_mut().enumerate() {
            *c = pos.cheapest_rank(s).map_or(0, |r| (r / 5) as u8);
        }
        Some(Setting {
            their_level: level,
            their_suit,
            doubled,
            our_vul: pos.is_vulnerable(actor),
            their_vul: pos.is_vulnerable(l),
            imps: pos.is_imps(),
            partner: PartnerModel::new(pos, actor),
            they_min,
            cheapest,
            forced: pos.must_bid(actor),
            pass_forcing,
            direct: side(by) != side(actor) && by == actor.prev(),
            tuning,
        })
    }

    /// The strains we might play in: every suit but theirs with a legal
    /// bid left.
    pub fn strains(&self) -> impl Iterator<Item = usize> + '_ {
        (0..4).filter(move |&s| s != self.their_suit && self.cheapest[s] != 0)
    }

    /// Partner's likely length in their suit
    /// (`PartnerModel::likely_length`).
    fn partner_likely(&self, my_y: i32) -> i32 {
        let y = self.their_suit;
        self.partner.likely_length(y, my_y, self.they_min[y])
    }

    /// The model for strain `x` with my `hcp`, my length `lx` in x and
    /// `ly` in their suit, at our `level` in x.
    fn inputs(&self, hcp: i32, lx: i32, ly: i32, x: usize, level: u8) -> Inputs {
        let y = self.their_suit;
        let f = lx + self.partner.len[x].lo;
        let g = self.they_min[y].max(13 - ly - self.partner_likely(ly));
        let h = self.partner.combined_hcp(hcp);
        let p = if level >= 5 {
            self.tuning.p_high
        } else {
            self.tuning.p_partscore
        } as f64
            / 100.0;
        Inputs {
            f,
            g,
            t: f + g,
            h,
            l: level,
            p,
        }
    }

    /// Our score for each count of our tricks (0..=13), per option: they
    /// play undoubled, doubled, we play `level x`.
    fn outcome_scores(&self, inp: &Inputs, x: usize, level: u8) -> [[f64; 14]; 3] {
        let mut out = [[0.0; 14]; 3];
        for k in 0..14 {
            let theirs = (inp.t - k as i32).clamp(0, 13);
            out[0][k] = -score(self.their_level, self.their_suit, 0, theirs, self.their_vul) as f64;
            out[1][k] = -score(self.their_level, self.their_suit, 1, theirs, self.their_vul) as f64;
            let ours = k as i32;
            out[2][k] = if ours >= level as i32 + 6 {
                score(level, x, 0, ours, self.our_vul) as f64
            } else {
                inp.p * score(level, x, 1, ours, self.our_vul) as f64
                    + (1.0 - inp.p) * score(level, x, 0, ours, self.our_vul) as f64
            };
        }
        out
    }

    fn weights(&self, inp: &Inputs) -> [f64; 14] {
        TrickModel::from_hundredths(self.tuning.hcp_per_trick, self.tuning.spread)
            .weights(inp.t as f64, inp.h)
    }

    /// The options' metrics (`model::compare`).
    fn metrics(&self, w: &[f64; 14], s: &[[f64; 14]; 3], live: [bool; 3]) -> [f64; 3] {
        crate::model::compare(self.imps, w, s, live)
    }

    /// Act at `level` against stop alone (the safe level's test): does act
    /// win by more than the margin?
    fn act_beats_stop(&self, hcp: i32, lx: i32, ly: i32, x: usize, level: u8) -> bool {
        let inp = self.inputs(hcp, lx, ly, x, level);
        let w = self.weights(&inp);
        let s = self.outcome_scores(&inp, x, level);
        let m = self.metrics(&w, &s, [true, false, true]);
        m[2] > m[0] + self.tuning.margin as f64
    }

    /// The answer for strain `x` with my `hcp`, my length `lx` in x and
    /// `ly` in theirs (`None`: no bid in x is left).
    pub fn eval_strain(&self, hcp: i32, lx: i32, ly: i32, x: usize) -> Option<StrainEval> {
        let level = self.cheapest[x];
        if level == 0 || x == self.their_suit {
            return None;
        }
        let inp = self.inputs(hcp, lx, ly, x, level);
        let w = self.weights(&inp);
        let s = self.outcome_scores(&inp, x, level);
        let can_double = !self.doubled;
        let can_stop = !self.forced && !self.pass_forcing;
        let m = self.metrics(&w, &s, [true, can_double, true]);
        let mut stop = m[0] + self.tuning.margin as f64;
        if self.direct && !self.pass_forcing {
            stop += self.tuning.leave_to_partner as f64;
        }
        let dbl = can_double.then_some(m[1]);
        let act = m[2];
        let answer = {
            let mut best = (Answer::Act, act);
            if let Some(d) = dbl {
                if d > best.1 {
                    best = (Answer::Double, d);
                }
            }
            if can_stop && stop >= best.1 {
                best = (Answer::Stop, stop);
            }
            best.0
        };
        let answer = if self.pass_forcing && !self.forced {
            self.edge_answer(hcp, lx, ly, x, answer)
        } else {
            answer
        };
        let safe_level = (level..=7)
            .take_while(|&l| self.act_beats_stop(hcp, lx, ly, x, l))
            .last()
            .unwrap_or(0);
        Some(StrainEval {
            strain: SUITS[x],
            suit: x,
            answer,
            safe_level,
            inputs: inp,
            scores: Scores {
                stop: m[0],
                double: dbl,
                act,
            },
        })
    }

    /// Where my pass is forcing (§5.2): the act / double comparison at
    /// the edges of partner's shown length in their suit and of his
    /// likely strength. If they disagree, partner's hand decides: defer.
    fn edge_answer(&self, hcp: i32, lx: i32, ly: i32, x: usize, centre: Answer) -> Answer {
        if self.doubled {
            return centre;
        }
        let y = self.their_suit;
        let r = self.partner.len[y];
        let hi_len = r.hi.min(13 - ly - self.they_min[y]).max(r.lo);
        let mut seen: Option<Answer> = None;
        for py in [r.lo, hi_len] {
            for ph in [self.partner.hcp_ends.0, self.partner.hcp_ends.1] {
                let mut s = self.clone();
                s.partner.len[y] = Range::new(py, py);
                s.partner.hcp = ph;
                let level = s.cheapest[x];
                let inp = s.inputs(hcp, lx, ly, x, level);
                let w = s.weights(&inp);
                let sc = s.outcome_scores(&inp, x, level);
                let m = s.metrics(&w, &sc, [false, true, true]);
                let a = if m[1] > m[2] {
                    Answer::Double
                } else {
                    Answer::Act
                };
                match seen {
                    None => seen = Some(a),
                    Some(b) if b != a => return Answer::Defer,
                    _ => {}
                }
            }
        }
        seen.unwrap_or(centre)
    }

    /// The answer over every strain of ours (`we.compete is ...`): act
    /// when act wins in some strain (the best of them reported);
    /// otherwise the answer in our longest fit by the Law (`F`), the
    /// higher-ranking on a tie.
    pub fn eval_hand(&self, h: Hand) -> Option<StrainEval> {
        let ly = h.len[self.their_suit];
        let all: Vec<StrainEval> = self
            .strains()
            .filter_map(|x| self.eval_strain(h.hcp, h.len[x], ly, x))
            .collect();
        let acts = all
            .iter()
            .filter(|e| e.answer == Answer::Act)
            .max_by(|a, b| a.scores.act.total_cmp(&b.scores.act));
        if let Some(a) = acts {
            return Some(a.clone());
        }
        all.into_iter().max_by_key(|e| (e.inputs.f, e.suit))
    }

    /// `we.compete(x) is answer` (or, with `x` `None`, `we.compete is
    /// answer`) as a condition on the hand of a seat that has shown `me`:
    /// a disjunction of boxes in HCP, my length in x and my length in
    /// their suit. Without a strain, act in some strain is the disjunction
    /// over strains, exactly. Another answer depends on every length, so
    /// it is bounded: "not act" in every strain with the answer in some
    /// strain (`loose`, a superset of the hands: for a reading) or in
    /// every strain (tight, a subset: for a denial).
    pub fn condition(&self, me: &SeatKnowledge, x: Option<usize>, answer: Answer) -> Expr {
        self.condition_bounded(me, x, answer, true)
    }

    /// `condition`, `loose` (a superset of the hands) or tight (a subset).
    pub fn condition_bounded(
        &self,
        me: &SeatKnowledge,
        x: Option<usize>,
        answer: Answer,
        loose: bool,
    ) -> Expr {
        match x {
            Some(x) => self.strain_condition(me, x, answer),
            None => {
                let xs: Vec<usize> = self.strains().collect();
                if answer == Answer::Act {
                    simplify_or(xs.iter().map(|&x| self.strain_condition(me, x, answer)))
                } else {
                    let not_act = xs.iter().map(|&x| Expr::Not {
                        expr: Box::new(self.strain_condition(me, x, Answer::Act)),
                    });
                    let each = xs.iter().map(|&x| self.strain_condition(me, x, answer));
                    let some = if loose {
                        simplify_or(each)
                    } else if xs.is_empty() {
                        konst(false)
                    } else {
                        crate::eval::simplify(Expr::And {
                            all: each.collect(),
                        })
                    };
                    crate::eval::simplify(Expr::And {
                        all: not_act.chain(std::iter::once(some)).collect(),
                    })
                }
            }
        }
    }

    fn strain_condition(&self, me: &SeatKnowledge, x: usize, answer: Answer) -> Expr {
        let y = self.their_suit;
        if x == y || self.cheapest[x] == 0 {
            return konst(false);
        }
        let hr = Range::new(me.hcp.lo.max(0), me.hcp.hi.min(37));
        let xr = Range::new(me.len[x].lo.max(0), me.len[x].hi.min(13));
        let yr = Range::new(me.len[y].lo.max(0), me.len[y].hi.min(13));
        // Per (lx, ly), the HCP intervals where the answer is `answer`.
        let mut cells: Vec<(i32, i32, Vec<(i32, i32)>)> = Vec::new();
        let mut any_miss = false;
        let mut any_hit = false;
        for lx in xr.lo..=xr.hi {
            for ly in yr.lo..=yr.hi {
                if lx + ly > 13 {
                    continue;
                }
                let mut ivs: Vec<(i32, i32)> = Vec::new();
                for h in hr.lo..=hr.hi {
                    let hit = self
                        .eval_strain(h, lx, ly, x)
                        .is_some_and(|e| e.answer == answer);
                    if hit {
                        any_hit = true;
                        match ivs.last_mut() {
                            Some(last) if last.1 == h - 1 => last.1 = h,
                            _ => ivs.push((h, h)),
                        }
                    } else {
                        any_miss = true;
                    }
                }
                cells.push((lx, ly, ivs));
            }
        }
        if !any_hit {
            return konst(false);
        }
        if !any_miss {
            return konst(true);
        }
        // Merge lx runs with the same (ly, intervals), then ly runs with
        // the same (lx run, intervals).
        type Key = (i32, Vec<(i32, i32)>);
        let mut by_ly: Vec<(Key, Vec<i32>)> = Vec::new();
        for (lx, ly, ivs) in cells {
            if ivs.is_empty() {
                continue;
            }
            let key = (ly, ivs);
            match by_ly.iter_mut().find(|(k, _)| *k == key) {
                Some((_, v)) => v.push(lx),
                None => by_ly.push((key, vec![lx])),
            }
        }
        let mut boxes: Vec<((i32, i32), Vec<(i32, i32)>, Vec<i32>)> = Vec::new();
        for ((ly, ivs), lxs) in by_ly {
            for run in runs(&lxs) {
                match boxes.iter_mut().find(|(r, iv, _)| *r == run && *iv == ivs) {
                    Some((_, _, lys)) => lys.push(ly),
                    None => boxes.push((run, ivs.clone(), vec![ly])),
                }
            }
        }
        let mut any = Vec::new();
        for (xrun, ivs, lys) in boxes {
            for yrun in runs(&lys) {
                let mut all = Vec::new();
                if (xrun.0, xrun.1) != (xr.lo, xr.hi) {
                    all.push(in_range(SUITS[x], xrun.0, xrun.1));
                }
                if (yrun.0, yrun.1) != (yr.lo, yr.hi) {
                    all.push(in_range(SUITS[y], yrun.0, yrun.1));
                }
                let hcp: Vec<Expr> = ivs
                    .iter()
                    .filter(|&&(a, b)| (a, b) != (hr.lo, hr.hi))
                    .map(|&(a, b)| in_range("hcp", a, b))
                    .collect();
                if hcp.len() == ivs.len() {
                    all.push(simplify_or(hcp.into_iter()));
                }
                any.push(match all.len() {
                    0 => konst(true),
                    1 => all.pop().unwrap(),
                    _ => Expr::And { all },
                });
            }
        }
        simplify_or(any.into_iter())
    }
}

/// Consecutive runs of sorted-on-insert integers.
fn runs(v: &[i32]) -> Vec<(i32, i32)> {
    let mut v = v.to_vec();
    v.sort_unstable();
    v.dedup();
    let mut out: Vec<(i32, i32)> = Vec::new();
    for n in v {
        match out.last_mut() {
            Some(last) if last.1 == n - 1 => last.1 = n,
            _ => out.push((n, n)),
        }
    }
    out
}

fn in_range(name: &str, lo: i32, hi: i32) -> Expr {
    let int = |v: i32| Box::new(Expr::Int { value: v as i64 });
    if lo == hi {
        Expr::Cmp {
            cmp: CmpOp::Eq,
            lhs: Box::new(path_expr(name)),
            rhs: int(lo),
        }
    } else {
        Expr::InRange {
            expr: Box::new(path_expr(name)),
            lo: int(lo),
            hi: int(hi),
        }
    }
}

fn simplify_or(it: impl Iterator<Item = Expr>) -> Expr {
    let any: Vec<Expr> = it.collect();
    match any.len() {
        0 => konst(false),
        1 => any.into_iter().next().unwrap(),
        _ => crate::eval::simplify(Expr::Or { any }),
    }
}

/// A bid of game or higher: 3NT, 4 of a major, 5 of a minor, any slam.
pub fn is_game_bid(level: u8, strain: Strain) -> bool {
    match strain {
        Strain::NoTrump => level >= 3,
        Strain::Hearts | Strain::Spades => level >= 4,
        Strain::Clubs | Strain::Diamonds => level >= 5,
    }
}

/// `they.over_our_game`: the last bid is theirs (seen from `actor`'s
/// side) and the bid before it was ours, at game or higher.
pub fn over_our_game(pos: &Position, actor: Direction) -> bool {
    let mut bids = (0..pos.calls.len())
        .rev()
        .filter_map(|i| match pos.calls[i] {
            Call::Bid { level, strain } => Some((pos.caller(i), level, strain)),
            _ => None,
        });
    let (Some((by, ..)), Some((before, level, strain))) = (bids.next(), bids.next()) else {
        return false;
    };
    side(by) != side(actor) && side(before) == side(actor) && is_game_bid(level, strain)
}

/// §5.1: is `actor`'s pass forcing? Public: both partners compute it from
/// the auction alone, never from a hand. Partner still has a call to come
/// (RHO made the last bid, so my pass does not end the auction, partner
/// has not called over it, and our side has not doubled it), and one of:
///
/// 1. a game force: our side is in `forcing = game`;
/// 2. our hand by the balance of power: the shown likely strength of us
///    both (the middles of our likely HCP) is at least `majority`, and
///    their bid, at the three level or higher, was made over our part
///    score;
/// 3. their bid over our game, where the game was not a sacrifice: the
///    shown power is not theirs.
pub fn pass_forcing(pos: &Position, actor: Direction, majority: i32) -> bool {
    let Some((i, level, _)) = (0..pos.calls.len()).rev().find_map(|i| match pos.calls[i] {
        Call::Bid { level, strain } => Some((i, level, strain)),
        _ => None,
    }) else {
        return false;
    };
    if pos.caller(i) != actor.prev() || i + 1 != pos.calls.len() {
        return false;
    }
    if pos.side_state(actor).forcing == crate::position::Forcing::Game {
        return true;
    }
    let mid = |d: Direction| {
        let r = pos.knowledge(d).likely_hcp();
        (r.lo + r.hi) as f64 / 2.0
    };
    let ours = mid(actor) + mid(actor.partner());
    let before = (0..i).rev().find_map(|j| match pos.calls[j] {
        Call::Bid { level, strain } => Some((pos.caller(j), level, strain)),
        _ => None,
    });
    let Some((by, our_level, our_strain)) = before else {
        return false;
    };
    if side(by) != side(actor) {
        return false;
    }
    if is_game_bid(our_level, our_strain) {
        ours > (40 - majority) as f64
    } else {
        level >= 3 && ours >= majority as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// §7.1, South in the pass-out seat: `1♥ (1♠) 2♥ (2♠) P (P) ?`,
    /// North-South vulnerable, IMPs; North's 1♥ and the 2♥ raise.
    fn south_7_1() -> Setting {
        let r = Range::new;
        Setting {
            their_level: 2,
            their_suit: 3,
            doubled: false,
            our_vul: true,
            their_vul: false,
            imps: true,
            partner: PartnerModel {
                len: [r(0, 8), r(0, 8), r(5, 13), r(0, 4)],
                hcp: 12.0,
                hcp_ends: (11.0, 14.0),
                ours_lo: 0.0,
                ours_hi: 40.0,
            },
            they_min: [0, 0, 0, 8],
            cheapest: [3, 3, 3, 0],
            forced: false,
            pass_forcing: false,
            direct: false,
            tuning: CompeteTuning::default(),
        }
    }

    /// The design note's numbers (§7.1): T = 17, H = 19, stop -116, act
    /// (3♥) -83, double -483: act.
    #[test]
    fn the_design_example_acts() {
        let s = south_7_1();
        let e = s.eval_strain(7, 4, 2, 2).unwrap();
        assert_eq!((e.inputs.f, e.inputs.g, e.inputs.t), (9, 8, 17));
        assert_eq!(e.inputs.h, 19.0);
        assert!((e.scores.stop + 116.0).abs() < 1.0, "{:?}", e.scores);
        assert!((e.scores.act + 83.0).abs() < 1.0, "{:?}", e.scores);
        assert!(
            (e.scores.double.unwrap() + 483.0).abs() < 1.0,
            "{:?}",
            e.scores
        );
        assert_eq!(e.answer, Answer::Act);
        assert_eq!(e.safe_level, 3);
        // South' (three hearts and a singleton spade): the same total.
        let e = s.eval_strain(7, 3, 1, 2).unwrap();
        assert_eq!(e.inputs.t, 17);
        assert_eq!(e.answer, Answer::Act);
        // Not their suit, and not a strain with no bid left.
        assert!(s.eval_strain(7, 4, 2, 3).is_none());
    }

    fn val(e: &Expr, hcp: i32, len: [i32; 4]) -> i32 {
        match e {
            Expr::Int { value } => *value as i32,
            Expr::Path { path } if path[0].name == "hcp" => hcp,
            Expr::Path { path } => len[SUITS.iter().position(|s| *s == path[0].name).unwrap()],
            other => panic!("{other:?}"),
        }
    }

    fn holds(e: &Expr, hcp: i32, len: [i32; 4]) -> bool {
        match e {
            Expr::And { all } => all.iter().all(|x| holds(x, hcp, len)),
            Expr::Or { any } => any.iter().any(|x| holds(x, hcp, len)),
            Expr::Not { expr } => !holds(expr, hcp, len),
            Expr::Cmp { cmp, lhs, rhs } => {
                let (l, r) = (val(lhs, hcp, len), val(rhs, hcp, len));
                match cmp {
                    CmpOp::Eq => l == r,
                    CmpOp::Ne => l != r,
                    CmpOp::Lt => l < r,
                    CmpOp::Le => l <= r,
                    CmpOp::Gt => l > r,
                    CmpOp::Ge => l >= r,
                }
            }
            Expr::InRange { expr, lo, hi } => {
                let v = val(expr, hcp, len);
                val(lo, hcp, len) <= v && v <= val(hi, hcp, len)
            }
            other => panic!("{other:?}"),
        }
    }

    /// The reading (`condition`) is the evaluation, cell by cell: every
    /// answer, every HCP and every pair of lengths a seat may hold.
    #[test]
    fn the_condition_is_the_evaluation() {
        for imps in [true, false] {
            let mut s = south_7_1();
            s.imps = imps;
            let mut me = SeatKnowledge::default();
            me.hcp = Range::new(0, 20);
            me.len = [Range::new(0, 13); 4];
            me.len[2] = Range::new(0, 7);
            me.len[3] = Range::new(0, 5);
            for answer in [Answer::Act, Answer::Stop, Answer::Double] {
                let c = s.condition(&me, Some(2), answer);
                for hcp in 0..=20 {
                    for lh in 0..=7 {
                        for ls in 0..=5 {
                            let want = s
                                .eval_strain(hcp, lh, ls, 2)
                                .is_some_and(|e| e.answer == answer);
                            let mut len = [0; 4];
                            len[2] = lh;
                            len[3] = ls;
                            assert_eq!(
                                holds(&c, hcp, len),
                                want,
                                "{answer:?} imps={imps} hcp {hcp} H {lh} S {ls}: {c}"
                            );
                        }
                    }
                }
            }
        }
    }

    /// Morphs across the edges: more HCP or more trumps never turn act
    /// into stop; partner's force removes stop.
    #[test]
    fn morphs_cross_the_edges_once() {
        let s = south_7_1();
        let mut crossed = false;
        for lh in 2..=6 {
            let mut was_act = false;
            for hcp in 0..=20 {
                let a = s.eval_strain(hcp, lh, 2, 2).unwrap().answer;
                if was_act {
                    assert_ne!(a, Answer::Stop, "H {lh} hcp {hcp}");
                }
                if a == Answer::Act {
                    crossed |= !was_act && hcp > 0;
                    was_act = true;
                }
            }
        }
        assert!(crossed, "act starts somewhere inside the grid");
        for hcp in 0..=20 {
            let mut was_act = false;
            for lh in 0..=7 {
                let a = s.eval_strain(hcp, lh, 2, 2).unwrap().answer;
                if was_act {
                    assert_ne!(a, Answer::Stop, "hcp {hcp} H {lh}");
                }
                was_act |= a == Answer::Act;
            }
        }
        let mut forced = south_7_1();
        forced.forced = true;
        for hcp in 0..=20 {
            for lh in 0..=7 {
                assert_ne!(
                    forced.eval_strain(hcp, lh, 2, 2).unwrap().answer,
                    Answer::Stop
                );
            }
        }
        // Their contract already doubled: no double.
        let mut doubled = south_7_1();
        doubled.doubled = true;
        let e = doubled.eval_strain(7, 1, 5, 2).unwrap();
        assert_eq!(e.scores.double, None);
        assert_ne!(e.answer, Answer::Double);
    }

    /// A stack in their suit and the balance of power make a double.
    #[test]
    fn a_stack_doubles() {
        let s = south_7_1();
        let e = s.eval_strain(12, 1, 5, 2).unwrap();
        assert_eq!(e.answer, Answer::Double, "{e:?}");
    }

    #[test]
    fn their_bid_over_our_game() {
        use bridge_types::{ScoringMethod, Vulnerability};
        let mut pos = Position::new(Direction::North, Vulnerability::None, ScoringMethod::IMP);
        let bid = |l, s| Call::Bid {
            level: l,
            strain: s,
        };
        pos.calls = vec![
            bid(1, Strain::Spades),
            bid(2, Strain::Hearts),
            bid(4, Strain::Spades),
            bid(5, Strain::Hearts),
        ];
        assert!(over_our_game(&pos, Direction::North));
        pos.calls[2] = bid(3, Strain::Spades);
        assert!(!over_our_game(&pos, Direction::North));
        pos.calls.truncate(3);
        assert!(!over_our_game(&pos, Direction::East));
    }

    #[test]
    fn runs_merge_neighbours() {
        assert_eq!(runs(&[3, 1, 2, 5]), vec![(1, 3), (5, 5)]);
    }
}
