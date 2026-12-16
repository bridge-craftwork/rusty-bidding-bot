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
            def_run(sv, h, W, cap).max(def_run(sv, h, E, cap))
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
        let mut x = SideSuit {
            loss,
            fixed,
            second,
            ..SideSuit::default()
        };
        if lo < lh && ot > 0 {
            let early = lo - ours_capped(sv, v, h, lo, lead);
            x.ruffable = (loss - early).max(0);
            x.ruff_slow = early > fixed;
        }
        let xs = tot - hw;
        if xs > 0 {
            // Discards: the other hand's winners after the master is void. Fast when they
            // come within our run and no defender who keeps a trump trick can ruff them.
            let run = ours_run(sv, h, 13);
            let fast = (run - lh).clamp(0, xs);
            let ruff_risk = t_loss0 > 0
                && [W, E]
                    .iter()
                    .any(|&d| v.l(d, t) > 0 && v.l(d, s) < lh + xs.max(1));
            if ruff_risk {
                x.x_slow = xs;
            } else {
                x.x_fast = fast;
                x.x_slow = xs - fast;
            }
        }
        ss[s] = x;
        parts.own[s] = tot;
        parts.their[s] = loss;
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
        for nk in 0..=cap.min(rf + rs) {
            // Ruffs beyond the side returns use the master's trump entries, each costing a
            // trump of the other hand.
            let need_t = (nk - returns).max(0);
            if need_t > trump_entries || nk + need_t > cap {
                continue;
            }
            // Trumps with the ruffing hand's `nk` lowest gone to ruffs.
            let th2 = drop_low(th, os, nk);
            let tw = ours_capped(sv, v, th2, ht, None);
            let ttot = ours_capped(sv, v, th2, 13, None);
            let t_loss = ht - tw;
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
            let t_rounds = ht.max(ot - nk).max(def_trumps);
            let pen = ((t_rounds - ttot) - t_loss).max(0);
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
            let lr = i32::from(concede && later_ruff);
            let tricks = 13 - fixed - t_loss - pen - lost_sec - rest - def_ruffs - lr;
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
}
