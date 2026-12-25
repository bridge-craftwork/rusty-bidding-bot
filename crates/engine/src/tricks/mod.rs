//! The trick counter (docs/TRICK-COUNTER.md): declarer's tricks counted the way a declarer
//! plans the play, as a distribution P(t) per strain.
//!
//! Stage 1 (this module): layer A (`suit`, the single-suit solver, double dummy and the
//! PIMC declarer; `table`, the per-suit table, native only), the opponents' layouts and
//! partner's hand (`deal`), and a [`Plan`] interface with the placeholder [`BaselinePlan`].
//! Nothing reads an auction or a rule. The engine calls it through `odds` only under
//! `tuning.slam.odds = counter` (section 13; off by default).

pub mod deal;
pub mod declarer;
pub mod odds;
pub mod plan;
pub mod suit;
pub mod table;

use std::collections::HashMap;
use std::rc::Rc;

use crate::facts::Facts;
use crate::grey::HandRanges;

pub use deal::Suits;
pub use declarer::DeclarerPlan;
pub use plan::{BaselinePlan, Formula, Parts, Plan, PlanCx, PlanDeal, PlanOut};
pub use suit::{Lead, PimcRow, Solver, D, E, M, W};

/// The two modes of docs/TRICK-COUNTER.md 4.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Declarer guesses right every time and the defence leads best (the benchmark's truth).
    Dd,
    /// One fixed policy for all layouts (the PIMC declarer) and a lead model.
    Sd,
}

impl Mode {
    pub fn parse(s: &str) -> Option<Mode> {
        match s {
            "dd" => Some(Mode::Dd),
            "sd" => Some(Mode::Sd),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Mode::Dd => "dd",
            Mode::Sd => "sd",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Opts {
    pub mode: Mode,
    /// Layouts per distribution (M = 200 to 500 in the note).
    pub samples: usize,
    pub seed: u64,
    /// Answer double-dummy suit values from the compiled-in table (needs the `suit-table`
    /// feature) instead of the exact solver.
    pub use_table: bool,
}

impl Default for Opts {
    fn default() -> Self {
        Opts {
            mode: Mode::Dd,
            samples: 200,
            seed: 1,
            use_table: false,
        }
    }
}

/// P(t), t = 0..=13, declarer's tricks, over `n` layouts.
#[derive(Clone, Debug)]
pub struct TrickDist {
    pub p: [f64; 14],
    pub n: usize,
}

impl TrickDist {
    pub fn from_counts(counts: &[u32; 14], n: usize) -> TrickDist {
        let mut p = [0.0; 14];
        for t in 0..14 {
            p[t] = f64::from(counts[t]) / n.max(1) as f64;
        }
        TrickDist { p, n }
    }
    pub fn at_least(&self, t: usize) -> f64 {
        self.p[t.min(13)..].iter().sum()
    }
    pub fn mean(&self) -> f64 {
        self.p.iter().enumerate().map(|(t, p)| t as f64 * p).sum()
    }
}

/// The suit-level answers a plan asks for, with the caches that make them cheap. One per
/// thread: the memo is not shared.
pub struct SuitOracle {
    solver: Solver,
    rows: HashMap<(u16, u16, u8), Rc<PimcRow>>,
    table: Option<&'static table::SuitTable>,
    /// Memo size at which the caches are dropped.
    pub memo_cap: usize,
}

impl Default for SuitOracle {
    fn default() -> Self {
        SuitOracle {
            solver: Solver::new(),
            rows: HashMap::new(),
            table: None,
            memo_cap: 3_000_000,
        }
    }
}

fn lead_code(l: Lead) -> u8 {
    match l {
        Lead::Ours => 4,
        Lead::Seat(s) => s as u8,
    }
}

impl SuitOracle {
    pub fn new(use_table: bool) -> SuitOracle {
        SuitOracle {
            table: if use_table { table::compiled() } else { None },
            ..SuitOracle::default()
        }
    }

    /// The suit solver, its memo dropped first when it has grown past
    /// `memo_cap` (as `tricks` does): the plans use it directly, and a
    /// memo nothing trimmed grew without bound (2026-12-25: a 557 MB table
    /// after 500 match positions, in one `call --batch` engine).
    pub fn solver(&mut self) -> &mut Solver {
        if self.solver.memo_len() > self.memo_cap {
            self.solver.trim(0);
        }
        &mut self.solver
    }

    /// Declarer's tricks in one suit played alone, the first trick led as `lead` says.
    pub fn tricks(&mut self, mode: Mode, h: suit::Hands, lead: Lead) -> u8 {
        if self.solver.memo_len() > self.memo_cap {
            self.solver.trim(0);
        }
        if self.rows.len() > 30_000 {
            self.rows.clear();
        }
        match mode {
            Mode::Dd => {
                let by = match self.table.and_then(|t| t.lookup(&h)) {
                    Some(v) => v,
                    None => {
                        return match lead {
                            Lead::Ours => self.solver.dd_ours(h),
                            Lead::Seat(s) => self.solver.dd(h, s),
                        }
                    }
                };
                match lead {
                    Lead::Ours => by[D].max(by[M]),
                    Lead::Seat(s) => by[s],
                }
            }
            Mode::Sd => {
                let key = (h[D], h[M], lead_code(lead));
                let row = match self.rows.get(&key) {
                    Some(r) => r.clone(),
                    None => {
                        let r = Rc::new(self.solver.pimc_row(h[D], h[M], lead));
                        self.rows.insert(key, r.clone());
                        r
                    }
                };
                row.at(h[W]).unwrap_or(0)
            }
        }
    }
}

/// The fixed declarer of a strain (Rick 2026-12-15; docs/slam-bench/SCORER.md): in a suit the
/// hand with more trumps (ties: more HCP, then `a`); in notrump the stronger hand (ties:
/// `a`). True when `a` declares.
pub fn a_declares(a: &Facts, b: &Facts, strain: usize) -> bool {
    let key = |f: &Facts| {
        if strain == plan::NOTRUMP {
            (f.hcp, 0)
        } else {
            (f.len[strain], f.hcp)
        }
    };
    key(b) <= key(a)
}

/// What the counter knows of one of the pair's hands.
pub enum Src<'a> {
    Hand(&'a Suits),
    /// A hand known only by ranges (sampled for each layout), with the declarer-independent
    /// fallback when no hand fits: the sample is skipped.
    Ranges(&'a HandRanges),
}

/// The samples of one decision: the tricks of every strain asked, per layout (so the
/// strains are compared on the same layouts), and the distributions.
#[derive(Clone, Debug)]
pub struct Samples {
    /// Strains evaluated, in the order of `tricks` columns.
    pub strains: Vec<usize>,
    /// `stride` (= strains.len()) tricks per sample, flat: sample i, strain column c at
    /// `tricks[i * stride + c]`.
    pub tricks: Vec<u8>,
    pub stride: usize,
    pub dists: [Option<TrickDist>; 5],
    /// Mean of the plan's own parts over the samples: ruffs counted, lead cost.
    pub mean_ruffs: f64,
    pub mean_lead_cost: f64,
    /// Samples that found no partner hand (ranges only).
    pub failed: usize,
}

/// The plan's tricks for a given deal.
pub fn plan_on(plan: &dyn Plan, oracle: &mut SuitOracle, deal: &PlanDeal, mode: Mode) -> PlanOut {
    let mut cx = PlanCx { deal, mode, oracle };
    plan.count(&mut cx)
}

/// The deal of one strain in declarer's frame: `decl` and `dummy` (their own suits), and the
/// two defenders as `(lho, rho)`.
pub fn frame(strain: usize, decl: &Suits, dummy: &Suits, lho: &Suits, rho: &Suits) -> PlanDeal {
    PlanDeal {
        hands: [*decl, *lho, *dummy, *rho],
        strain,
    }
}

/// The counter on a North-South pair against dealt defenders. `north` and `south` are hands
/// or ranges (at most one a `Ranges`); `a_decl[strain]` says North declares each strain;
/// `key` seeds the dealing (the position's text). Layouts are dealt once and every strain
/// asked is counted on each, so the strains are paired.
#[allow(clippy::too_many_arguments)]
pub fn count_pair(
    plan: &dyn Plan,
    oracle: &mut SuitOracle,
    north: &Src,
    south: &Src,
    north_declares: [bool; 5],
    strains: &[usize],
    opts: &Opts,
    key: &str,
) -> Samples {
    let mut rng = deal::Rng(deal::fnv(key) ^ opts.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let mut cols: Vec<u8> = Vec::with_capacity(opts.samples * strains.len());
    let mut counts = [[0u32; 14]; 5];
    let (mut ruffs, mut lead_cost) = (0.0, 0.0);
    let mut failed = 0;
    let mut done = 0usize;
    for _ in 0..opts.samples {
        let (n, s) = match (north, south) {
            (Src::Hand(n), Src::Hand(s)) => (**n, **s),
            (Src::Hand(n), Src::Ranges(r)) => match deal::sample_partner(n, r, &mut rng) {
                Some(s) => (**n, s),
                None => {
                    failed += 1;
                    continue;
                }
            },
            (Src::Ranges(r), Src::Hand(s)) => match deal::sample_partner(s, r, &mut rng) {
                Some(n) => (n, **s),
                None => {
                    failed += 1;
                    continue;
                }
            },
            (Src::Ranges(_), Src::Ranges(_)) => {
                failed += 1;
                continue;
            }
        };
        let pool: Suits = std::array::from_fn(|i| !(n[i] | s[i]) & deal::FULL);
        let (east, west) = deal::deal_two(&pool, &mut rng);
        for &st in strains {
            // Declarer North: his left is East. Declarer South: his left is West.
            let d = if north_declares[st] {
                frame(st, &n, &s, &east, &west)
            } else {
                frame(st, &s, &n, &west, &east)
            };
            let out = plan_on(plan, oracle, &d, opts.mode);
            counts[st][out.tricks as usize] += 1;
            ruffs += f64::from(out.parts.ruffs);
            lead_cost += f64::from(out.parts.lead_cost);
            cols.push(out.tricks);
        }
        done += 1;
    }
    let mut dists: [Option<TrickDist>; 5] = [None, None, None, None, None];
    for &st in strains {
        dists[st] = Some(TrickDist::from_counts(&counts[st], done));
    }
    let denom = (done * strains.len()).max(1) as f64;
    Samples {
        strains: strains.to_vec(),
        tricks: cols,
        stride: strains.len(),
        dists,
        mean_ruffs: ruffs / denom,
        mean_lead_cost: lead_cost / denom,
        failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bridge_types::Hand;

    fn f(s: &str) -> Facts {
        Facts::new(&Hand::from_pbn(s).unwrap())
    }

    fn pair() -> (Suits, Suits, Facts, Facts) {
        let n = f("AKQ52.KQ5.A83.72");
        let s = f("J43.AJ7.KQ54.AK3");
        (deal::suits_of(&n), deal::suits_of(&s), n, s)
    }

    #[test]
    fn the_solver_memo_is_trimmed_when_handed_out() {
        // The plans take the solver itself (`solver()`), not `tricks`:
        // its memo must stay near the cap that way too.
        let cap = 30;
        let mut o = SuitOracle {
            memo_cap: cap,
            ..SuitOracle::default()
        };
        let mut grown = 0;
        let mut most = 0;
        // Every way to split nine cards of a suit 4-3-2 among three hands,
        // the fourth hand void: many distinct states.
        for m in 0u16..(1 << 9) {
            if m.count_ones() != 4 {
                continue;
            }
            let rest: Vec<u16> = (0..9).map(|b| 1 << b).filter(|b| m & b == 0).collect();
            let h: suit::Hands = [m, rest[0] | rest[1] | rest[2], rest[3] | rest[4], 0];
            let before = o.solver().memo_len();
            o.solver().dd(h, 0);
            let after = o.solver.memo_len();
            grown += after - before;
            most = most.max(after);
        }
        assert!(
            grown > 4 * cap,
            "the test should overflow the memo: {grown}"
        );
        assert!(most <= 2 * cap, "{most}");
    }

    #[test]
    fn distribution_sums_to_one_and_is_seeded() {
        let (n, s, ..) = pair();
        let plan = BaselinePlan::default();
        let opts = Opts {
            samples: 40,
            ..Opts::default()
        };
        let mut o = SuitOracle::default();
        let run = |o: &mut SuitOracle, key: &str| {
            count_pair(
                &plan,
                o,
                &Src::Hand(&n),
                &Src::Hand(&s),
                [true; 5],
                &[3, 4],
                &opts,
                key,
            )
        };
        let a = run(&mut o, "x");
        let b = run(&mut SuitOracle::default(), "x");
        for st in [3, 4] {
            let d = a.dists[st].as_ref().unwrap();
            assert!((d.p.iter().sum::<f64>() - 1.0).abs() < 1e-9);
            assert_eq!(a.tricks.len(), 80);
            assert_eq!(
                d.p,
                b.dists[st].as_ref().unwrap().p,
                "same key, same layouts"
            );
        }
    }

    #[test]
    fn sure_tricks_are_found() {
        // Both hands' top tricks: AKQ opposite AKQJ... a 6NT-sized hand must reach 12.
        let n = f("AKQJ.AKQ.AKQ.AKQ");
        let s = f("T98.JT9.JT9.JT98");
        let (nn, ss) = (deal::suits_of(&n), deal::suits_of(&s));
        let plan = BaselinePlan::default();
        let opts = Opts {
            samples: 20,
            ..Opts::default()
        };
        let r = count_pair(
            &plan,
            &mut SuitOracle::default(),
            &Src::Hand(&nn),
            &Src::Hand(&ss),
            [true; 5],
            &[4],
            &opts,
            "k",
        );
        let d = r.dists[4].as_ref().unwrap();
        assert!(d.at_least(12) > 0.99, "{:?}", d.p);
    }

    #[test]
    fn partner_ranges_give_a_distribution_too() {
        let (n, _, _, s) = pair();
        let r = crate::grey::HandRanges {
            hcp: (12, 14),
            len: [(3, 3), (3, 3), (4, 4), (3, 3)],
            ..crate::grey::HandRanges::open()
        };
        let _ = s;
        let opts = Opts {
            samples: 30,
            ..Opts::default()
        };
        let out = count_pair(
            &BaselinePlan::default(),
            &mut SuitOracle::default(),
            &Src::Hand(&n),
            &Src::Ranges(&r),
            [true; 5],
            &[3],
            &opts,
            "r",
        );
        let d = out.dists[3].as_ref().unwrap();
        assert!((d.p.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        assert_eq!(out.failed, 0);
    }
}
