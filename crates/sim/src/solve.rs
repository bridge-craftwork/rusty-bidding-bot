//! Double-dummy tricks for many deals on a fixed number of threads, with
//! bridge-solver. Results come back in deal order whatever the thread
//! count, so the answer never depends on it.

use std::cell::RefCell;

use bridge_solver::{direction_to_seat, CutoffCache, Hands, PatternCache, Solver};
use bridge_solver::{CLUB, DIAMOND, HEART, NOTRUMP, SPADE};
use bridge_types::{Deal, Direction, Strain};
use rayon::prelude::*;

/// The size both caches start at, in bits (bridge-solver's own).
const CACHE_BITS: usize = 16;

thread_local! {
    /// One pair of caches per thread, reset before every strain, as
    /// bridge-solver's `TableSolver` does.
    static CACHES: RefCell<Option<(CutoffCache, PatternCache)>> = const { RefCell::new(None) };
}

fn trump(s: Strain) -> usize {
    match s {
        Strain::Clubs => CLUB,
        Strain::Diamonds => DIAMOND,
        Strain::Hearts => HEART,
        Strain::Spades => SPADE,
        Strain::NoTrump => NOTRUMP,
    }
}

/// Declarer's DD tricks in one strain for each of `declarers`, solved one
/// after another on this thread's caches (each seeds the next, as
/// bridge-solver's table solve does).
fn solve_strain(deal: &Deal, strain: Strain, declarers: &[Direction]) -> Vec<u8> {
    CACHES.with(|cell| {
        let mut slot = cell.borrow_mut();
        let (cutoff, pattern) = slot
            .get_or_insert_with(|| (CutoffCache::new(CACHE_BITS), PatternCache::new(CACHE_BITS)));
        cutoff.reset();
        pattern.reset();
        let hands = Hands::from_deal(deal);
        let total = hands.num_tricks() as u8;
        let mut seed: Option<usize> = None;
        declarers
            .iter()
            .map(|&d| {
                let leader = (direction_to_seat(d) + 1) % 4;
                let solver = Solver::new(hands, trump(strain), leader);
                let ns = match seed {
                    Some(g) => solver.solve_with_caches_seeded(cutoff, pattern, g),
                    None => solver.solve_with_caches(cutoff, pattern),
                };
                seed = Some(Solver::seed_from(ns));
                if matches!(d, Direction::North | Direction::South) {
                    ns
                } else {
                    total - ns
                }
            })
            .collect()
    })
}

/// For every deal, declarer's tricks for each `(declarer, strain)` pair,
/// in the pairs' order. Work is split by (deal, strain) over the current
/// rayon pool.
pub fn tricks(deals: &[Deal], pairs: &[(Direction, Strain)]) -> Vec<Vec<u8>> {
    // Group the pairs by strain, keeping where each answer goes.
    let mut strains: Vec<(Strain, Vec<(usize, Direction)>)> = Vec::new();
    for (i, &(d, s)) in pairs.iter().enumerate() {
        match strains.iter_mut().find(|(x, _)| *x == s) {
            Some((_, v)) => v.push((i, d)),
            None => strains.push((s, vec![(i, d)])),
        }
    }
    let items: Vec<(usize, usize)> = (0..deals.len())
        .flat_map(|di| (0..strains.len()).map(move |si| (di, si)))
        .collect();
    let solved: Vec<Vec<u8>> = items
        .par_iter()
        .map(|&(di, si)| {
            let (s, ref who) = strains[si];
            let decls: Vec<Direction> = who.iter().map(|&(_, d)| d).collect();
            solve_strain(&deals[di], s, &decls)
        })
        .collect();
    let mut out = vec![vec![0u8; pairs.len()]; deals.len()];
    for ((di, si), col) in items.iter().zip(solved) {
        for ((slot, _), t) in strains[*si].1.iter().zip(col) {
            out[*di][*slot] = t;
        }
    }
    out
}

/// The whole DD table of one deal (every declarer, every strain), on this thread.
pub fn table(deal: &Deal) -> bridge_types::DdTable {
    bridge_solver::par::solve_dd_table(deal)
}

/// The whole DD table and par to North-South, for every deal.
pub fn tables(
    deals: &[Deal],
    vul: bridge_types::Vulnerability,
) -> Vec<(bridge_types::DdTable, i32)> {
    use bridge_types::Vulnerability as V;
    let (vns, vew) = match vul {
        V::None => (false, false),
        V::NorthSouth => (true, false),
        V::EastWest => (false, true),
        V::Both => (true, true),
    };
    deals
        .par_iter()
        .map(|d| {
            let t = bridge_solver::par::solve_dd_table(d);
            let p = bridge_solver::par::par(&t, vns, vew);
            (t, p.score_ns)
        })
        .collect()
}
