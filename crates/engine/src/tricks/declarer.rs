//! The plan layer proper (docs/TRICK-COUNTER.md 2.2 and 12): declarer's tricks on one layout
//! counted the way a declarer plans the play. Replaces the stage-1 placeholder
//! ([`super::BaselinePlan`], kept for comparison).
//!
//! **In a suit contract** the count is a loser count from a *master* hand, the hand whose
//! trumps draw the defenders' (declarer normally; dummy on a dummy reversal):
//!
//! - every card of the master hand is a winner or a loser. A loser in a side suit is a
//!   round the defence wins while the master hand still follows (layer A, the suit played
//!   alone, counted over the master's rounds: the honours opposite are seen, so KQ opposite
//!   Ax is no loser and a king opposite a singleton is one);
//! - losers go away by **ruffs** in the other hand (rounds after it is void, as many as its
//!   trumps allow, less the trumps the defence leads to stop them and those an over-ruff
//!   would beat) and by **discards** on the other hand's winners in rounds after the master
//!   hand is void (its long suit, established by force or by ruffing in the master hand,
//!   reached with its entries);
//! - **timing**: the defence leads first and cashes its quick tricks (top cards in rounds
//!   where both declarer's hands still follow) before any loser can be thrown; each time it
//!   gets in before declarer's ruffs are done it leads a trump;
//! - trump losers are counted the same way, with the other hand's ruffing trumps removed,
//!   and a defender left with more trumps than declarer's side can play ruffs a winner.
//!
//! The plan is the best count over the master hand (declarer, or dummy: the reversal) and
//! the number of ruffs, against the defence's worst opening (cash and lead a trump, or
//! attack one suit). Squeezes, endplays and trump coups are not counted (Rick 2026-12-16).
//!
//! **In notrump**: a race between the tricks declarer takes without losing the lead, the
//! tricks he establishes by losing it, and the tricks the defence cashes when it gets in.
//!
//! The counts are double dummy on the layout (the suit solver's `capped` and `run`
//! variants). In sd mode the per-suit totals come from the PIMC declarer and the choices
//! the plan makes (master hand, number of ruffs, the lead) are taken from the hands alone,
//! not from the layout.

use super::plan::{Parts, Plan, PlanCx, PlanDeal, PlanOut, NOTRUMP};
use super::suit::{Hands, Solver, D, E, M, W};
use super::Mode;

/// Switches for the parts of the plan (ablation; all on by default).
#[derive(Clone, Copy, Debug)]
pub struct Knobs {
    pub reversal: bool,
    pub trump_leads: bool,
    pub overruff: bool,
    pub quick: bool,
    pub attack: bool,
    pub def_ruff: bool,
    pub entries: bool,
    pub ours_lead: bool,
    /// A dummy reversal only when dummy's trumps are as long as the defenders' longest.
    pub rev_strict: bool,
    /// Notrump: our suits share 13 rounds (cards) between them.
    pub rounds: bool,
    /// A discard takes the master hand's last card of a suit, so it saves a loser only where
    /// that round is one (`Removal`); off, every discard saves one.
    pub by_round: bool,
    /// A defender whose only trump left is a winner cannot stop discards before he ruffs in
    /// with it: they come first.
    pub late_trump: bool,
    /// East's quick tricks count only when the defence can put him in.
    pub west_leads: bool,
    /// The defence cashes a later winner only once our stoppers in the suit are gone.
    pub stoppers: bool,
    /// West may lead a singleton and ruff when his partner is in.
    pub singleton: bool,
    /// A long side suit in the other hand is set up by ruffs in the master hand.
    pub ruff_out: bool,
    /// The defence's winners in rounds the master hand cannot follow (it is void or short in a
    /// suit the other hand holds) take the master's losers as discards, and the rest are
    /// ruffed with the master's trumps, which then no longer draw the defence's.
    pub forced: bool,
    /// The lead the defence wins when a round is lost for a slow ruff counts as one of its leads.
    pub slow_leads: bool,
    /// The other hand's long suit is cashed for discards only with an entry to it.
    pub discard_entries: bool,
    /// A ruff the over-ruffer could beat is made with a trump above his top (taken out of the
    /// trump suit's winners), not with the lowest.
    pub ruff_card: bool,
}

impl Default for Knobs {
    fn default() -> Self {
        Knobs {
            reversal: true,
            trump_leads: true,
            overruff: true,
            quick: true,
            attack: true,
            def_ruff: true,
            entries: true,
            ours_lead: true,
            rev_strict: false,
            rounds: true,
            by_round: true,
            late_trump: true,
            west_leads: true,
            stoppers: true,
            singleton: true,
            ruff_out: true,
            forced: true,
            slow_leads: true,
            discard_entries: true,
            ruff_card: true,
        }
    }
}

#[derive(Default)]
pub struct DeclarerPlan {
    pub knobs: Knobs,
}

impl DeclarerPlan {
    /// `declarer`, or `declarer-no<part>[-no<part>...]` to switch parts off.
    pub fn named(name: &str) -> Option<DeclarerPlan> {
        let mut it = name.split('-');
        if it.next()? != "declarer" {
            return None;
        }
        let mut k = Knobs::default();
        for p in it {
            match p {
                "norev" => k.reversal = false,
                "rev" => k.reversal = true,
                "revstrict" => {
                    k.reversal = true;
                    k.rev_strict = true
                }
                "notl" => k.trump_leads = false,
                "noor" => k.overruff = false,
                "noquick" => k.quick = false,
                "noattack" => k.attack = false,
                "nodefruff" => k.def_ruff = false,
                "noentries" => k.entries = false,
                "noourlead" => k.ours_lead = false,
                "norounds" => k.rounds = false,
                "nobyround" => k.by_round = false,
                "nolate" => k.late_trump = false,
                "nowest" => k.west_leads = false,
                "nostop" => k.stoppers = false,
                "nosingle" => k.singleton = false,
                "noout" => k.ruff_out = false,
                "noforced" => k.forced = false,
                "noslowleads" => k.slow_leads = false,
                "nodiscent" => k.discard_entries = false,
                "noruffcard" => k.ruff_card = false,
                _ => return None,
            }
        }
        Some(DeclarerPlan { knobs: k })
    }
}

/// The deal's suits as solver positions and lengths.
struct View<'a> {
    deal: &'a PlanDeal,
    suit: [Hands; 4],
    len: [[i32; 4]; 4],
    /// Suit counts with our side leading every round (`Solver::capped_ours_lead`).
    ours_lead: bool,
}

impl<'a> View<'a> {
    fn new(deal: &'a PlanDeal, ours_lead: bool) -> View<'a> {
        let suit: [Hands; 4] = std::array::from_fn(|s| deal.suit(s));
        let len = std::array::from_fn(|seat| std::array::from_fn(|s| deal.len(seat, s)));
        View {
            deal,
            suit,
            len,
            ours_lead,
        }
    }
    fn l(&self, seat: usize, s: usize) -> i32 {
        self.len[seat][s]
    }
}

/// Our side's tricks in the first `cap` rounds of a suit, our side choosing which hand
/// leads (or `lead` a defender).
fn ours_capped(sv: &mut Solver, v: &View, h: Hands, cap: i32, lead: Option<usize>) -> i32 {
    if cap <= 0 {
        return 0;
    }
    let cap = cap.min(13) as u8;
    let f = |sv: &mut Solver, seat: usize| {
        if v.ours_lead {
            sv.capped_ours_lead(h, seat, cap)
        } else {
            sv.capped(h, seat, cap)
        }
    };
    match lead {
        Some(seat) if h[seat] != 0 => i32::from(f(sv, seat)),
        _ => {
            let a = if h[D] != 0 { f(sv, D) } else { 0 };
            let b = if h[M] != 0 { f(sv, M) } else { 0 };
            i32::from(a.max(b))
        }
    }
}

/// Our side's run (tricks before the defence wins one), our choice of leader.
fn ours_run(sv: &mut Solver, h: Hands, cap: i32) -> i32 {
    if cap <= 0 {
        return 0;
    }
    let cap = cap.min(13) as u8;
    let a = if h[D] != 0 { sv.run(h, D, cap) } else { 0 };
    let b = if h[M] != 0 { sv.run(h, M, cap) } else { 0 };
    i32::from(a.max(b))
}

/// The defence's run in a suit, `leader` (W or E) on lead, at most `cap` rounds.
fn def_run(sv: &mut Solver, h: Hands, leader: usize, cap: i32) -> i32 {
    if cap <= 0 || h[leader] == 0 {
        return 0;
    }
    // Rotate so the defenders sit at seats 0 and 2: [W, M, E, D].
    let rot = [h[W], h[M], h[E], h[D]];
    let seat = if leader == W { 0 } else { 2 };
    i32::from(sv.run(rot, seat, cap.min(13) as u8))
}

/// Remove the `k` lowest cards of `seat` from a suit.
fn drop_low(mut h: Hands, seat: usize, k: i32) -> Hands {
    for _ in 0..k {
        if h[seat] == 0 {
            break;
        }
        h[seat] &= h[seat] - 1;
    }
    h
}

/// Entries to `to` from `from` in suit `s`: `to`'s cards above every defender's card there,
/// as many as `from` has cards to lead to them.
fn entries_in(v: &View, s: usize, to: usize, from: usize) -> i32 {
    let h = v.suit[s];
    let dtop = top(h[W] | h[E]);
    let hi = (0..13).filter(|&r| r > dtop && h[to] >> r & 1 == 1).count() as i32;
    hi.min(v.l(from, s))
}

/// The other seat of the pair.
fn os_of(hs: usize) -> usize {
    2 - hs
}

fn top(m: u16) -> i32 {
    if m == 0 {
        -1
    } else {
        15 - m.leading_zeros() as i32
    }
}

/// One way the defence opens: cash its quick tricks, then lead a trump (`attack` None) or
/// lead suit `attack` (valued with the defence leading it).
#[derive(Clone, Copy, Debug)]
struct Opening {
    attack: Option<usize>,
}

/// One side suit seen from the master hand.
#[derive(Clone, Copy, Default, Debug)]
struct SideSuit {
    /// The master hand's losers (rounds lost while it follows).
    loss: i32,
    /// Of those, cashed by the defence at the opening (its quick tricks).
    fixed: i32,
    /// Cashed by the defence once it is in again (its winners in rounds both declarer's
    /// hands follow), beyond `fixed`.
    second: i32,
    /// Ruffable losers (rounds after the other hand is void), and whether ruffing them
    /// first needs the lead lost in the suit.
    ruffable: i32,
    ruff_slow: bool,
    /// The other hand's winners in rounds after the master is void (discards): cashed
    /// without losing the lead, and after it.
    x_fast: i32,
    x_slow: i32,
    /// The rounds we win before the defence wins one, when it keeps leading the suit.
    stops: i32,
    /// The losers among the master hand's first n rounds, n = 0..=13.
    upto: [i32; 14],
    /// Rounds the other hand still follows and the master cannot, that the defence wins: it
    /// leads the suit and the master must ruff or discard.
    forced: i32,
}

/// The side losers left after `d` discards and `k` ruffs in the other hand, over every way to
/// share the discards among the suits.
///
/// A discard takes the master hand's *last* card of a suit, a ruff one of the rounds after the
/// other hand is void. So a loser in an early round (the ace knocked out to set up a queen, the
/// round that voids the other hand) goes only when every later card of the suit has gone
/// before it: AJ6 opposite Q85, the king wrong, is one loser and takes two discards.
struct Removal {
    /// Without giving up the lead: ruffs only in suits whose early rounds lose nothing more.
    fast: [[i32; 14]; 14],
    /// In all, the suits' slow winners (`SideSuit::x_slow`) counted in: `d` is what comes on
    /// top of them.
    all: [[i32; 14]; 14],
    /// Of those left, the ones the defence cashes as soon as it is in (`SideSuit::second`).
    second: [i32; 14],
}

impl Removal {
    /// `sides`: per side suit its facts, the master's and the other hand's length, and the
    /// most ruffs that are safe there.
    fn new(sides: &[(SideSuit, i32, i32, i32)]) -> Removal {
        const MANY: i32 = 99;
        let mut out = Removal {
            fast: [[MANY; 14]; 14],
            all: [[MANY; 14]; 14],
            second: [MANY; 14],
        };
        // (discards, of them those no suit's own slow winners give, left, late, late without
        // losing the lead, second): every share, a suit at a time.
        let mut ways = vec![(0i32, 0i32, 0i32, 0i32, 0i32, 0i32)];
        for (x, lh, lo, safe) in sides {
            let mut next = Vec::with_capacity(ways.len() * (*lh as usize + 1));
            for j in 0..=(lh - x.fixed).max(0) {
                // Nothing left to save here: more discards are waste.
                if j > 0 && x.upto[(lh - j + 1) as usize] <= x.fixed {
                    break;
                }
                let n = lh - j;
                let left = (x.upto[n as usize] - x.fixed).max(0);
                let early = x.upto[n.min(*lo) as usize];
                let late = (x.upto[n as usize] - early.max(x.fixed)).clamp(0, *safe);
                let quick = if early <= x.fixed { late } else { 0 };
                // What the suit itself gives once its losers are lost, so not to save them.
                let gives = if j == 0 { x.x_slow } else { 0 };
                for w in &ways {
                    next.push((
                        w.0 + j,
                        w.1 + j - gives,
                        w.2 + left,
                        w.3 + late,
                        w.4 + quick,
                        w.5 + x.second.min(left),
                    ));
                }
            }
            ways = next;
        }
        for (d, net, left, late, quick, second) in ways {
            let (d, net) = (d.min(13) as usize, net.clamp(0, 13) as usize);
            for k in 0..14 {
                let (f, a) = (&mut out.fast[d][k], &mut out.all[net][k]);
                *f = (*f).min(left - quick.min(k as i32));
                *a = (*a).min(left - late.min(k as i32));
            }
            out.second[d] = out.second[d].min(second);
        }
        for d in 1..14 {
            for k in 0..14 {
                out.fast[d][k] = out.fast[d][k].min(out.fast[d - 1][k]);
                out.all[d][k] = out.all[d][k].min(out.all[d - 1][k]);
            }
            out.second[d] = out.second[d].min(out.second[d - 1]);
        }
        out
    }
}

/// The count from master hand `hs` for one opening.
fn suit_count(
    sv: &mut Solver,
    v: &View,
    hs: usize,
    op: Opening,
    k: &Knobs,
) -> Option<(i32, Parts)> {
    let t = v.deal.strain;
    let os = 2 - hs;
    let (ht, ot) = (v.l(hs, t), v.l(os, t));
    if ht == 0 {
        return None;
    }
    let (wt, et) = (v.l(W, t), v.l(E, t));
    let def_trumps = wt.max(et);
    let th = v.suit[t];
    // Trump losers with nothing used for ruffs: decides whether discards are safe.
    let tw0 = ours_capped(sv, v, th, ht, None);
    let t_loss0 = ht - tw0;
    // A hand with trumps stops the defence's run in a suit once it is void.
    let eff = |seat: usize, s: usize| {
        if v.l(seat, t) > 0 {
            v.l(seat, s)
        } else {
            13
        }
    };
    // The defenders' trumps after as many rounds as we can draw without losing one: what is
    // left is their winners, or more (then a small one can ruff).
    let trump_run = if t_loss0 > 0 {
        ours_run(sv, th, ht.max(ot))
    } else {
        0
    };
    let kept = |d: usize| (v.l(d, t) - trump_run).max(0);
    let only_winners = k.late_trump && t_loss0 > 0 && kept(W) + kept(E) <= t_loss0;
    // West leads. East's tops count at once when West can put him in: he wins the first
    // round of a suit both our hands follow to.
    let east_in = !k.west_leads
        || (0..4).any(|x| {
            let hx = v.suit[x];
            v.l(W, x) > 0
                && (v.l(D, x) > 0 || v.l(D, t) == 0 || x == t)
                && (v.l(M, x) > 0 || v.l(M, t) == 0 || x == t)
                && top(hx[E]) > top(hx[D] | hx[M])
        });
    let mut parts = Parts::default();
    let mut ss = [SideSuit::default(); 4];
    for s in (0..4).filter(|&s| s != t) {
        let h = v.suit[s];
        let lh = v.l(hs, s);
        let lo = v.l(os, s);
        let lead = if op.attack == Some(s) { Some(W) } else { None };
        let hw = ours_capped(sv, v, h, lh, lead);
        let tot = ours_capped(sv, v, h, 13, lead);
        let loss = lh - hw;
        let cap = eff(hs, s).min(eff(os, s));
        // The defence's quick tricks: its run while both declarer's hands follow.
        let q = if k.quick {
            let east = if east_in { def_run(sv, h, E, cap) } else { 0 };
            def_run(sv, h, W, cap).max(east)
        } else {
            0
        };
        let fixed = q.min(loss);
        // Its winners in those rounds when it is on lead later.
        let sq = if k.quick && cap > 0 {
            let cap = cap.min(13);
            let mut ours = ours_capped(sv, v, h, cap, Some(W));
            if h[E] != 0 {
                ours = ours.min(ours_capped(sv, v, h, cap, Some(E)));
            }
            (cap.min(lh) - ours.min(cap.min(lh))).max(0)
        } else {
            0
        };
        let second = (sq.min(loss) - fixed).max(0);
        let stops = if k.stoppers && second > 0 {
            let beaten = |sv: &mut Solver, n: i32| {
                [W, E]
                    .iter()
                    .any(|&d| h[d] != 0 && ours_capped(sv, v, h, n, Some(d)) < n)
            };
            (1..=cap.min(13)).find(|&n| beaten(sv, n)).unwrap_or(14) - 1
        } else {
            0
        };
        let mut x = SideSuit {
            loss,
            fixed,
            second,
            stops,
            ..SideSuit::default()
        };
        if k.by_round && loss > fixed {
            for n in 1..=lh {
                let won = if n == lh {
                    hw
                } else {
                    ours_capped(sv, v, h, n, lead)
                };
                x.upto[n as usize] = n - won;
            }
        } else {
            x.upto[lh as usize] = loss;
        }
        if lo < lh && ot > 0 {
            let early = lo - ours_capped(sv, v, h, lo, lead);
            x.ruffable = (loss - early).max(0);
            x.ruff_slow = early > fixed;
        }
        if k.forced && lo > lh {
            let upto = ours_capped(sv, v, h, lo, lead);
            x.forced = ((lo - lh) - (upto - hw).max(0)).max(0);
        }
        // The other hand's winners after the master is void can be led only from the other
        // hand: it needs the lead from outside the suit (a card above the defenders' in another
        // suit, trumps included, or a ruff). Without one the suit stops when the master is out.
        let blocked = k.discard_entries
            && lo > lh
            && !has_entry(v, s, os)
            && !(0..4).any(|y| y != t && y != s && v.l(hs, y) > v.l(os, y) && ot > 0);
        let tot = if blocked {
            let b = [D, M]
                .iter()
                .filter(|&&q| h[q] != 0)
                .map(|&q| i32::from(sv.capped_kind(h, q, 13, v.ours_lead, false, true)))
                .max()
                .unwrap_or(0);
            b.min(tot).max(hw)
        } else {
            tot
        };
        let xs = tot - hw;
        if xs > 0 {
            // Discards: the other hand's winners after the master is void. Fast when they
            // come within our run and no defender who keeps a trump trick can ruff them.
            let run = if blocked {
                [D, M]
                    .iter()
                    .filter(|&&q| h[q] != 0)
                    .map(|&q| i32::from(sv.capped_kind(h, q, 13, false, true, true)))
                    .max()
                    .unwrap_or(0)
            } else {
                ours_run(sv, h, 13)
            };
            let fast = (run - lh).clamp(0, xs);
            let ruff_risk = t_loss0 > 0
                && [W, E]
                    .iter()
                    .any(|&d| v.l(d, t) > 0 && v.l(d, s) < lh + xs.max(1));
            if ruff_risk {
                // Trumps drawn down to the defence's winners: we run the suit. A defender who
                // is out of it ruffs with a trick that was his anyway; the discard on that
                // round is made.
                if only_winners {
                    let till = [W, E]
                        .iter()
                        .filter(|&&d| kept(d) > 0)
                        .map(|&d| v.l(d, s) + 1)
                        .min()
                        .unwrap_or(13);
                    x.x_fast = (run.min(till) - lh).clamp(0, xs);
                }
                x.x_slow = xs - x.x_fast;
            } else {
                x.x_fast = fast;
                x.x_slow = xs - fast;
            }
        }
        // The other hand's long suit set up by ruffs in the master hand, so without losing the
        // lead: from the round after the master is void until the longer defender is, every round
        // we would lose is ruffed, and the cards left are winners. It takes trumps beyond those
        // that draw the defence's, and an entry to the long hand outside the suit after each ruff.
        let longest = v.l(W, s).max(v.l(E, s));
        if k.ruff_out && t_loss0 == 0 && loss == 0 && x.x_slow > 0 && longest > lh {
            let ruffs = (longest - lh) - (ours_capped(sv, v, h, longest, lead) - hw);
            let entries: i32 = (0..4)
                .filter(|&x| x != s)
                .map(|x| entries_in(v, x, os, hs))
                .sum();
            if ruffs > 0 && ruffs <= (ht - def_trumps).min(entries) {
                x.x_fast = x.x_fast.max(lo - lh - ruffs);
                x.x_slow = (xs - x.x_fast).max(0);
            }
        }
        ss[s] = x;
        parts.own[s] = tot;
        parts.their[s] = loss;
    }
    if k.stoppers {
        // The leads the defence has had in a suit when it gets in for the last time before we
        // are home: the attack, and one for every earlier trick we had to give up.
        let given: i32 = t_loss0
            + ss.iter()
                .filter(|x| x.x_slow > 0)
                .map(|x| x.loss - x.fixed)
                .sum::<i32>()
            // Ruffs that wait for a round to be lost first hand the defence the lead as well.
            + if k.slow_leads {
                ss.iter()
                    .enumerate()
                    .filter(|&(s, x)| s != t && x.ruff_slow && x.ruffable > 0 && x.x_slow == 0)
                    .map(|(s, x)| {
                        let early = x.upto[v.l(os_of(hs), s).min(v.l(hs, s)).clamp(0, 13) as usize];
                        (early - x.fixed).max(0)
                    })
                    .sum::<i32>()
            } else {
                0
            };
        for (s, x) in ss.iter_mut().enumerate() {
            let leads = i32::from(op.attack == Some(s)) + (given - 1).max(0);
            if x.stops > leads {
                x.second = 0;
            }
        }
    }
    // The defence's trump leads: one after its quick tricks (unless it attacks elsewhere),
    // and one each time it gets in before slow ruffs are taken. A trump lead that gives
    // declarer a trump trick is not made.
    let tl_ok = k.trump_leads
        && wt + et > 0
        && ours_capped(sv, v, th, ht, Some(W)).max(ours_capped(sv, v, th, ht, Some(E))) <= tw0;
    let tl_base = if !tl_ok {
        0
    } else {
        i32::from(op.attack.is_none())
            + ss.iter().filter(|x| x.ruff_slow && x.ruffable > 0).count() as i32
    };
    // The over-ruffer: the defender who plays after the ruffing hand.
    let xr = if os == M { E } else { W };
    let xr_trumps = v.l(xr, t);
    let x_top = top(v.suit[t][xr]);
    let o_top = top(v.suit[t][os]);
    // The defence's ruffs at the opening: West leads a suit East is void in (or holds a
    // singleton under West's winner) and East ruffs a trick declarer would have won, with a
    // trump that is not a trump trick anyway; again as often as West gets back in.
    let mut def_ruffs = 0;
    if k.def_ruff && et > 0 {
        let e_spare = (et - t_loss0).max(0);
        for s in (0..4).filter(|&s| s != t && v.l(W, s) > 0) {
            if op.attack.is_some() && op.attack != Some(s) {
                continue;
            }
            let h = v.suit[s];
            let el = v.l(E, s);
            let w_wins_first = def_run(sv, h, W, 1) == 1;
            let ruff_round = if el == 0 {
                1
            } else if el == 1 && w_wins_first && v.l(W, s) >= 2 {
                2
            } else {
                continue;
            };
            // Declarer's side still follows in that round (else it ruffs first)...
            if v.l(D, s) < ruff_round && v.l(D, t) > 0 || v.l(M, s) < ruff_round && v.l(M, t) > 0 {
                continue;
            }
            // ...and would have won it.
            let ours = ours_capped(sv, v, h, ruff_round, Some(W))
                - ours_capped(sv, v, h, ruff_round - 1, Some(W));
            if ours <= 0 {
                continue;
            }
            let back: i32 = (0..4)
                .filter(|&x| x != t && x != s)
                .map(|x| def_run(sv, v.suit[x], W, 1))
                .sum();
            let n = e_spare.min(1 + back);
            def_ruffs = def_ruffs.max(n);
        }
    }
    // West leads a singleton, both our hands still following on the next round: a ruff when East
    // wins the first round, and later (`later` below) when he gets in.
    let single = (0..4).find(|&s| {
        k.singleton
            && k.def_ruff
            && s != t
            && op.attack == Some(s)
            && v.l(W, s) == 1
            && v.l(E, s) >= 2
            && v.l(D, s) >= 2
            && v.l(M, s) >= 2
            && wt > t_loss0
            && ours_capped(sv, v, v.suit[s], 2, Some(W)) > ours_capped(sv, v, v.suit[s], 1, Some(W))
    });
    let east_wins = single.is_some_and(|s| top(v.suit[s][E]) > top(v.suit[s][D] | v.suit[s][M]));
    if east_wins {
        def_ruffs = def_ruffs.max(1);
    }
    // Transport for ruffs in the other hand: each needs the lead back in the master hand
    // (its side winners the other hand can lead to, its trumps above the defence's when
    // the other hand leads one, or a ruff of the other hand's suit there).
    let returns = if k.entries {
        let side: i32 = (0..4)
            .filter(|&x| x != t)
            .map(|x| entries_in(v, x, hs, os))
            .sum();
        let cross: i32 = (0..4)
            .filter(|&x| x != t && v.l(hs, x) == 0)
            .map(|x| v.l(os, x))
            .sum::<i32>()
            .min((ht - def_trumps - t_loss0).max(0));
        side + cross + 1
    } else {
        13
    };
    let trump_entries = if k.entries {
        entries_in(v, t, hs, os)
    } else {
        0
    };
    let side_loss: i32 = ss.iter().map(|x| x.loss).sum();
    let forced_total: i32 = ss.iter().map(|x| x.forced).sum();
    let fixed: i32 = ss.iter().map(|x| x.fixed).sum();
    let second: i32 = ss.iter().map(|x| x.second).sum();
    let other = side_loss - fixed - second;
    let mut best: Option<(i32, i32, i32, i32)> = None;
    // r: rounds of trumps drawn before ruffing (by declarer or by the defence's leads).
    let r_max = def_trumps;
    // Ruffs the defence can give later, when declarer concedes before its trumps are
    // drawn: a defender void in a side suit (with trumps), partner holding the suit, both
    // declarer's hands following. (defender, its trumps) per such suit.
    let mut later: Vec<(usize, i32)> = Vec::new();
    if k.def_ruff {
        for s in (0..4).filter(|&s| s != t) {
            for (vd, pd) in [(W, E), (E, W)] {
                if v.l(vd, s) == 0
                    && v.l(vd, t) > 0
                    && v.l(pd, s) > 0
                    && v.l(D, s) > 0
                    && v.l(M, s) > 0
                {
                    later.push((vd, v.l(vd, t)));
                }
            }
        }
    }
    let mut removal: [Option<Box<Removal>>; 2] = [None, None];
    if single.is_some() && !east_wins {
        later.push((W, wt));
    }
    for r in 0..=r_max {
        let drawn = r.max(tl_base.min(def_trumps));
        let cap = (ot - drawn).max(0);
        let xr_left = xr_trumps - drawn;
        let danger = k.overruff && xr_left > 0 && x_top > o_top;
        let later_ruff = later.iter().any(|&(_, n)| n > drawn);
        // Safe ruffs, fast and slow.
        let (mut rf, mut rs) = (0, 0);
        for s in (0..4).filter(|&s| s != t) {
            let x = &ss[s];
            if x.ruffable == 0 {
                continue;
            }
            let n = if danger {
                (v.l(xr, s) - v.l(os, s)).clamp(0, x.ruffable)
            } else {
                x.ruffable
            };
            if x.ruff_slow {
                rs += n;
            } else {
                rf += n;
            }
        }
        let xf: i32 = ss.iter().map(|x| x.x_fast).sum();
        let xsl: i32 = ss.iter().map(|x| x.x_slow).sum();
        if k.by_round && removal[usize::from(danger)].is_none() {
            let sides: Vec<_> = (0..4)
                .filter(|&s| s != t)
                .map(|s| {
                    let (lh, lo) = (v.l(hs, s), v.l(os, s));
                    let safe = if danger {
                        (v.l(xr, s) - lo).clamp(0, 13)
                    } else {
                        13
                    };
                    (ss[s], lh, lo, if ot > 0 { safe } else { 0 })
                })
                .collect();
            removal[usize::from(danger)] = Some(Box::new(Removal::new(&sides)));
        }
        // Ruffs in rounds the over-ruffer follows suit in cannot be over-ruffed; the others need a
        // trump above his top.
        let safe_all: i32 = (0..4)
            .filter(|&s| s != t && ss[s].ruffable > 0)
            .map(|s| (v.l(xr, s) - v.l(os, s)).clamp(0, ss[s].ruffable))
            .sum();
        let guard = k.ruff_card && xr_left > 0 && !danger;
        for nk in 0..=cap.min(rf + rs) {
            // Ruffs beyond the side returns use the master's trump entries, each costing a
            // trump of the other hand.
            let need_t = (nk - returns).max(0);
            if need_t > trump_entries || nk + need_t > cap {
                continue;
            }
            // Trumps with the ruffing hand's `nk` lowest gone to ruffs.
            // The rounds the master cannot follow that the defence wins: the master's losers
            // not ruffed in the other hand go on them for nothing; the rest he ruffs, with
            // his lowest trumps.
            let fr = if k.forced {
                (forced_total - (side_loss - nk).max(0)).clamp(0, ht - 1)
            } else {
                0
            };
            let mut tos = th;
            if guard && nk > safe_all {
                // The ruffs beyond the safe ones are made with the lowest trumps above his top.
                let high = nk - safe_all;
                let mut above = th[os] & !(((1u32 << (x_top + 1)) - 1) as u16);
                let mut taken = 0;
                while taken < high && above != 0 {
                    let low = above & above.wrapping_neg();
                    tos[os] &= !low;
                    above &= !low;
                    taken += 1;
                }
                tos = drop_low(tos, os, nk - high);
            } else {
                tos = drop_low(tos, os, nk);
            }
            let th2 = drop_low(tos, hs, fr);
            let ht2 = ht - fr;
            let tw = ours_capped(sv, v, th2, ht2, None);
            let ttot = ours_capped(sv, v, th2, 13, None);
            let t_loss = ht2 - tw;
            // Dummy reversal: the gain is the ruffs in the long-trump hand; its trump
            // length is not a source of discards, and without a ruff it is no reversal.
            let reversal = hs == M;
            if reversal && (nk == 0 || (k.rev_strict && ht < def_trumps)) {
                continue;
            }
            let xt = if reversal { 0 } else { ttot - tw };
            // The defence's trump tricks in rounds after the master is void (a defender
            // with more trumps than the master, or a winner there): each is a loss, on
            // which the master throws one of its losers.
            let t_rounds = ht2.max(ot - nk).max(def_trumps);
            let pen = ((t_rounds - ttot) - t_loss).max(0);
            let lr_if = |concede: bool| i32::from(concede && later_ruff);
            if let Some(m) = &removal[usize::from(danger)] {
                // Fast removals first; when losers are left (or the defence has a trump trick)
                // the lead is lost, the defence cashes, and the slow removals follow.
                let at = |d: i32| d.clamp(0, 13) as usize;
                let fast = xf + if t_loss == 0 { xt } else { 0 };
                let concede = t_loss + pen + m.fast[at(fast)][nk as usize] > 0;
                let left = if concede {
                    let slow = pen + if t_loss > 0 { xt } else { 0 };
                    m.second[at(fast)].max(m.all[at(fast + slow)][nk as usize])
                } else {
                    0
                };
                let tricks = 13 - fixed - t_loss - pen - left - def_ruffs - lr_if(concede);
                if best.is_none_or(|b| tricks > b.0) {
                    best = Some((tricks, nk, (side_loss - fixed - left - nk).max(0), pen));
                }
                continue;
            }
            // Fast removals first: ruffs on the late losers, discards on the losers the
            // defence would cash when it gets in, then on the rest.
            let other = (other - pen).max(0);
            let ruff_f = nk.min(rf).min(other);
            let disc_f = (xf + if t_loss == 0 { xt } else { 0 }).min(second + other - ruff_f);
            let sec1 = second - disc_f.min(second);
            let oth1 = other - ruff_f - (disc_f - disc_f.min(second));
            let concede = t_loss + pen + sec1 + oth1 > 0;
            let lost_sec = if concede { sec1 } else { 0 };
            let ruff_s = (nk - ruff_f).min(rs).max(0);
            let slow = ruff_s + xsl + if t_loss > 0 { xt } else { 0 };
            let rest = (oth1 - slow).max(0);
            let tricks = 13 - fixed - t_loss - pen - lost_sec - rest - def_ruffs - lr_if(concede);
            if best.is_none_or(|b| tricks > b.0) {
                best = Some((tricks, ruff_f + ruff_s.min(oth1), disc_f, pen));
            }
        }
    }
    let (tricks, ruffs, disc, pen) = best?;
    parts.ruffs = ruffs;
    parts.text = format!(
        "H={} L={side_loss} fix={fixed} sec={second} t_loss0={t_loss0} disc={disc} pen={pen} tl={tl_base} dr={def_ruffs} ret={returns}+{trump_entries} att={:?} {:?}",
        if hs == D { "D" } else { "M" },
        op.attack,
        ss
    );
    Some((tricks.clamp(0, 13), parts))
}

impl DeclarerPlan {
    fn suit_plan(&self, cx: &mut PlanCx<'_>) -> PlanOut {
        let deal = cx.deal;
        let v = View::new(deal, self.knobs.ours_lead);
        let sv = cx.oracle.solver();
        let t = deal.strain;
        let mut openings = vec![Opening { attack: None }];
        if cx.mode == Mode::Sd {
            // Single dummy: the defence leads by the lead model, blind.
            openings = match super::plan::sd_lead(deal) {
                Some(s) if s != t => vec![Opening { attack: Some(s) }],
                _ => vec![Opening { attack: None }],
            };
        } else if self.knobs.attack {
            for s in (0..4).filter(|&s| s != t && v.l(W, s) > 0) {
                openings.push(Opening { attack: Some(s) });
            }
        }
        let masters: &[usize] = if self.knobs.reversal && v.l(M, t) > 0 {
            &[D, M]
        } else {
            &[D]
        };
        // The defence picks the opening that leaves declarer fewest; declarer the master.
        let mut worst: Option<(i32, Parts)> = None;
        for op in openings {
            let mut b: Option<(i32, Parts)> = None;
            for &hs in masters {
                if let Some((n, p)) = suit_count(sv, &v, hs, op, &self.knobs) {
                    if b.as_ref().is_none_or(|x| n > x.0) {
                        b = Some((n, p));
                    }
                }
            }
            if let Some((n, p)) = b {
                if worst.as_ref().is_none_or(|x| n < x.0) {
                    worst = Some((n, p));
                }
            }
        }
        let (n, mut parts) = worst.unwrap_or((0, Parts::default()));
        parts.note = "suit";
        PlanOut {
            tricks: n.clamp(0, 13) as u8,
            parts,
        }
    }
}

/// Per-suit facts of a notrump count.
#[derive(Clone, Copy, Default, Debug)]
struct NtSuit {
    /// Our tricks, we lead it (suit played out).
    t: i32,
    /// Our run: tricks before losing the lead.
    r: i32,
    /// Our tricks when the defence leads it (W, or E if W is void).
    td: i32,
    /// The defence's quick tricks (its run, either defender leading).
    q: i32,
    /// The defence's tricks when it leads it and plays it out.
    dt: i32,
    /// Times we lose the lead while developing it.
    conc: i32,
    /// The defence's long hand there has an entry outside the suit (a card above all of
    /// declarer's side's in another suit).
    entry: bool,
    /// Suits (bits) whose concessions the long hand wins.
    wins_conc: u8,
    /// Our tricks in the first n rounds (we lead every round), n = 0..=13.
    f: [i32; 14],
}

/// A hand's sure entries outside suit `s`: suits where it holds a card above both
/// defenders' and partner has a card to lead to it.
fn has_entry(v: &View, s: usize, hand: usize) -> bool {
    (0..4).filter(|&x| x != s).any(|x| {
        let hx = v.suit[x];
        top(hx[hand]) > top(hx[W] | hx[E]) && hx[hand ^ 2] != 0
    })
}

fn nt_suit(sv: &mut Solver, v: &View, s: usize, k: &Knobs) -> NtSuit {
    let h = v.suit[s];
    let rounds = (0..4).map(|p| v.l(p, s)).max().unwrap_or(0);
    let ours = v.l(D, s).max(v.l(M, s));
    // Transport: the long hand needs an outside entry to take over the suit.
    let long_hand = if v.l(D, s) >= v.l(M, s) { D } else { M };
    let blocked = k.entries && !has_entry(v, s, long_hand);
    let mut f = [0i32; 14];
    for n in 1..=rounds.max(1) as u8 {
        let mut best = 0;
        for seat in [D, M] {
            if h[seat] != 0 {
                best = best.max(sv.capped_kind(h, seat, n, v.ours_lead, false, blocked));
            }
        }
        f[n as usize] = i32::from(best);
    }
    for n in (rounds.max(1) as usize + 1)..14 {
        f[n] = f[n - 1];
    }
    let t = f[13];
    let mut r = 0;
    for seat in [D, M] {
        if h[seat] != 0 {
            r = r.max(i32::from(sv.capped_kind(h, seat, 13, false, true, blocked)));
        }
    }
    let dl = if h[W] != 0 { W } else { E };
    let td = if h[dl] != 0 {
        ours_capped(sv, v, h, 13, Some(dl))
    } else {
        t
    };
    let q = def_run(sv, h, W, 13).max(def_run(sv, h, E, 13));
    // The defender with the long cards, and whether he can get in elsewhere.
    let long = if v.l(W, s) >= v.l(E, s) { W } else { E };
    let entry = (0..4).filter(|&x| x != s).any(|x| {
        let hx = v.suit[x];
        top(hx[long]) > top(hx[D] | hx[M])
    });
    // Suits where the long hand holds the defence's best card: a concession there is an
    // entry for it.
    let other = W + E - long;
    let wins_conc: u8 = (0..4)
        .filter(|&x| x != s && top(v.suit[x][long]) > top(v.suit[x][other]))
        .fold(0, |m, x| m | 1 << x);
    NtSuit {
        entry,
        wins_conc,
        f,
        t,
        r,
        td,
        q,
        dt: (rounds - td).max(0),
        conc: if t > r {
            // The fewest rounds that give all `t` tricks, less the tricks: the times the
            // lead is lost on the way.
            let n = (t..=ours.max(t))
                .find(|&n| f[n as usize] >= t)
                .unwrap_or(ours);
            (n - t).max(1)
        } else {
            0
        },
    }
}

impl DeclarerPlan {
    /// Notrump: a race. The defence opens and cashes its quick tricks; declarer develops a
    /// set of suits (each conceding the lead as often as it must); each time the defence
    /// gets in it cashes what it has established. Declarer picks the set, the defence the
    /// suit it attacks first.
    fn nt_plan(&self, cx: &mut PlanCx<'_>) -> PlanOut {
        let deal = cx.deal;
        let v = View::new(deal, self.knobs.ours_lead);
        let sv = cx.oracle.solver();
        let ss: [NtSuit; 4] = std::array::from_fn(|s| nt_suit(sv, &v, s, &self.knobs));
        let mut worst: Option<(i32, String)> = None;
        // The suit the defence attacks (its first lead); None: it only cashes.
        let attacks: Vec<Option<usize>> = if cx.mode == Mode::Sd {
            vec![super::plan::sd_lead(deal)]
        } else {
            std::iter::once(None)
                .chain((0..4).filter(|&s| v.l(W, s) > 0).map(Some))
                .collect()
        };
        for att in attacks {
            let mut best: Option<(i32, String)> = None;
            for set in 0u32..16 {
                if (0..4).any(|s| set >> s & 1 == 1 && ss[s].t <= ss[s].r) {
                    continue;
                }
                let dev = |s: usize| set >> s & 1 == 1;
                let n: i32 = (0..4).filter(|&s| dev(s)).map(|s| ss[s].conc).sum();
                let leads = 1 + n;
                let mut ours = 0;
                let mut theirs = 0;
                for s in 0..4 {
                    let x = &ss[s];
                    let attacked = att == Some(s);
                    // Our tricks in the suit: developed, or cashed; once the defence has
                    // cashed its tops there, what is left of ours stands.
                    let mine = if dev(s) {
                        if attacked {
                            x.td
                        } else {
                            x.t
                        }
                    } else {
                        x.r
                    };
                    // The defence's tricks: its quick ones, our concessions, and its long
                    // cards if it gets in once more after knocking out our stoppers.
                    let need = x.td + if attacked { 0 } else { 1 };
                    let reach = x.entry
                        || !self.knobs.entries
                        || (0..4).any(|y| dev(y) && x.wins_conc >> y & 1 == 1);
                    let long = if x.dt > x.q && leads > need && reach {
                        x.dt
                    } else {
                        0
                    };
                    let conc = if dev(s) { x.conc } else { 0 };
                    let take = x.q.max(conc).max(long);
                    ours += mine;
                    theirs += take;
                }
                // Rounds: our hands have 13 cards each. The rounds left after the
                // defence's tricks outside our concessions are shared among our suits,
                // each taking the rounds that pay best (a developed suit as far as it
                // goes, the others only their run).
                let conc_dev: i32 = (0..4).filter(|&s| dev(s)).map(|s| ss[s].conc).sum();
                let cap = (13 - theirs + conc_dev).clamp(0, 13) as usize;
                let mut dp = vec![0i32; cap + 1];
                for s in 0..4 {
                    let x = &ss[s];
                    let g = |n: usize| {
                        if dev(s) {
                            x.f[n]
                        } else {
                            x.f[n].min(x.r)
                        }
                    };
                    let mut nd = vec![0i32; cap + 1];
                    for c in 0..=cap {
                        let mut b = 0;
                        for n in 0..=c.min(13) {
                            b = b.max(dp[c - n] + g(n));
                        }
                        nd[c] = b;
                    }
                    dp = nd;
                }
                let ours = if self.knobs.rounds {
                    ours.min(dp[cap])
                } else {
                    ours
                };
                let tricks = ours.min(13 - theirs);
                if best.as_ref().is_none_or(|b| tricks > b.0) {
                    best = Some((
                        tricks,
                        format!("set={set:04b} n={n} ours={ours} theirs={theirs}"),
                    ));
                }
            }
            if let Some((t, txt)) = best {
                if worst.as_ref().is_none_or(|w| t < w.0) {
                    worst = Some((t, format!("{txt} att={att:?}")));
                }
            }
        }
        let (n, text) = worst.unwrap_or((0, String::new()));
        let mut parts = Parts::default();
        for s in 0..4 {
            parts.own[s] = ss[s].t;
            parts.their[s] = ss[s].dt;
        }
        parts.note = "nt";
        parts.text = format!("{text} {ss:?}");
        PlanOut {
            tricks: n.clamp(0, 13) as u8,
            parts,
        }
    }
}

impl Plan for DeclarerPlan {
    fn name(&self) -> String {
        "declarer".into()
    }

    fn count(&self, cx: &mut PlanCx<'_>) -> PlanOut {
        let mut out = if cx.deal.strain == NOTRUMP {
            self.nt_plan(cx)
        } else {
            self.suit_plan(cx)
        };
        if cx.mode == Mode::Sd {
            // Single dummy: declarer plays each suit by the PIMC line, blind to the
            // layout; what it loses against double dummy in each suit is lost here.
            let mut guess = 0;
            for s in 0..4 {
                let h = cx.deal.suit(s);
                let dd = i32::from(cx.oracle.tricks(Mode::Dd, h, super::Lead::Ours));
                let sd = i32::from(cx.oracle.tricks(Mode::Sd, h, super::Lead::Ours));
                guess += (dd - sd).max(0);
            }
            out.tricks = (i32::from(out.tricks) - guess).clamp(0, 13) as u8;
            out.parts.lead_cost = guess;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tricks::{plan_on, SuitOracle};

    /// S.H.D.C text to suits (clubs 0 .. spades 3).
    fn su(s: &str) -> [u16; 4] {
        let parts: Vec<&str> = s.split('.').collect();
        let mut out = [0u16; 4];
        for (i, p) in parts.iter().enumerate() {
            let suit = 3 - i;
            for ch in p.chars() {
                let r = "23456789TJQKA".find(ch).unwrap();
                out[suit] |= 1 << r;
            }
        }
        out
    }

    fn count(d: &str, w: &str, m: &str, e: &str, strain: usize) -> u8 {
        let deal = PlanDeal {
            hands: [su(d), su(w), su(m), su(e)],
            strain,
        };
        plan_on(
            &DeclarerPlan::default(),
            &mut SuitOracle::default(),
            &deal,
            Mode::Dd,
        )
        .tricks
    }

    #[test]
    fn ruffs_and_discards_count() {
        // Spades: AKQJT98 opposite 765, three small hearts opposite a void, dummy's
        // diamonds run after the AK: thirteen even after a trump lead (two ruffs, a discard).
        let n = count(
            "AKQJT98.432.AK.A",
            "43.AKQJT.765.T76",
            "765..QJT98.KQJ98",
            "2.98765.432.5432",
            3,
        );
        assert_eq!(n, 13);
    }

    #[test]
    fn quick_losers_beat_discards() {
        // Hearts xx opposite xx against AK: two quick losers although dummy's diamonds
        // would give discards later.
        let n = count(
            "AKQJT98.32.AK.AK",
            "4.AKQJT.765.9876",
            "765.54.QJT98.QJT",
            "32.9876.432.5432",
            3,
        );
        assert_eq!(n, 11);
    }

    /// N E S W as `rbb tricks plan-batch` takes them, declarer (N 0, S 2), the strain, the plan.
    fn named(deal: &str, d: usize, strain: usize, plan: &str) -> u8 {
        let h: Vec<[u16; 4]> = deal.split(' ').map(su).collect();
        let deal = PlanDeal {
            hands: [h[d], h[(d + 1) % 4], h[(d + 2) % 4], h[(d + 3) % 4]],
            strain,
        };
        let plan = DeclarerPlan::named(plan).unwrap();
        plan_on(&plan, &mut SuitOracle::default(), &deal, Mode::Dd).tricks
    }

    /// Randomly dealt hands on which one rule decides: the count with it (which is the double
    /// dummy result) and without it.
    #[test]
    fn each_rule_of_the_suit_count_decides_a_deal() {
        let cases = [
            // A discard takes the last card of a suit, so a loser in an early round stays.
            (
                "nobyround",
                "KJ7.A97.AK6543.2 T.KT8632.9.T9543 AQ983.QJ5.8.AKJ6 6542.4.QJT72.Q87",
                2,
                3,
                12,
                13,
            ),
            // The long suit runs before the trump winner is conceded.
            (
                "nolate",
                "A76.K8.KQT7.AQ63 984.Q42.9862.K82 K3.AT9753.AJ5.75 QJT52.J6.43.JT94",
                2,
                2,
                12,
                11,
            ),
            // The hand not on lead holds the tops and cannot be put in to cash them.
            (
                "nowest",
                "AJ3.Q943.AQJ4.JT Q942.T62.96.5432 KT76.AK75.K82.K9 85.J8.T753.AQ876",
                2,
                2,
                12,
                11,
            ),
            // A stopper is still there when the defence gets in.
            (
                "nostop",
                "K6.KJ53.Q963.865 T843.T76.KJ.J943 AQ.A84.AT872.AK7 J9752.Q92.54.QT2",
                2,
                1,
                12,
                11,
            ),
            // A singleton led, and a ruff.
            (
                "nosingle",
                "A62.982.KQ987.A2 J943.T4.AT63.J54 K7.AKQJ5.J54.K97 QT85.763.2.QT863",
                2,
                2,
                11,
                12,
            ),
            // The master is void in the suit the defence leads and dummy follows: it ruffs, and
            // its trumps no longer draw the defence's.
            (
                "noforced",
                "J7.9874.J7532.64 K65.Q3.KQT64.753 AQ983.AKJ5..AQJ9 T42.T62.A98.KT82",
                2,
                2,
                11,
                12,
            ),
            // A ruff the over-ruffer could beat is made with a trump above his, which is then
            // no longer a trump winner.
            (
                "noruffcard",
                ".K6543.KT83.QJ42 Q95.97.QJ965.KT5 A8432.A82.A2.A87 KJT76.QJT.74.963",
                0,
                2,
                11,
                12,
            ),
            // Dummy's long suit ruffed good.
            (
                "noout",
                "AT73.962.QT74.KQ QJ2.J7.J52.T9876 K4.A85.AK9863.AJ 9865.KQT43..5432",
                2,
                1,
                12,
                11,
            ),
        ];
        for (rule, deal, d, strain, with, without) in cases {
            assert_eq!(named(deal, d, strain, "declarer"), with, "{rule}");
            let off = format!("declarer-{rule}");
            assert_eq!(named(deal, d, strain, &off), without, "{rule} off");
        }
    }
}
