//! Compare the engine's auctions with a reference corpus (BBA's bidding of
//! the Practice-Bidding-Scenarios deals), board by board: replay agreement,
//! first divergence, final contract, and on differing contracts, which one
//! is closer to double-dummy par.

pub mod adopt;
mod board;
pub mod errors;
pub mod grid;
pub mod par;
pub mod parclass;
pub mod probe;
mod report;
pub mod rescore;
mod scenario;
pub mod simulate;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use bridge_card::{bbsa, Card};
use rayon::prelude::*;
use rbb_engine::Engine;
use serde::Serialize;

pub use board::{
    par_for, BoardResult, KnowledgeCount, ParComparison, Problem, ProblemKind, ReadAs,
};
pub use report::{
    contest, scoring_name, short, summarize, tally, Agreement, AuctionFilter, ClassTally, Contest,
    Divergence, DoubleTally, ParTally, ProblemPoint, ReadAsPoint, Stats, Summary,
};
pub use scenario::{discover, Scenario};

#[derive(Debug, Clone)]
pub struct Options {
    /// A Practice-Bidding-Scenarios checkout.
    pub pbs: PathBuf,
    /// Scenario names; empty for all.
    pub scenarios: Vec<String>,
    /// At most this many boards per scenario.
    pub limit: Option<usize>,
    /// Directory of `.bid` modules.
    pub rules: PathBuf,
    /// Solve double dummy where the final contracts differ.
    pub par: bool,
    /// With `par`, solve every board, not only those whose contracts
    /// differ: every table then carries its errors, which a comparison of
    /// two runs on the same deals needs (`probes/tools/conv_ab.py`).
    pub par_all: bool,
    /// Where solved double-dummy tables are kept.
    pub dd_cache: PathBuf,
    /// Card changes applied to both sides' cards, `path=value`
    /// (e.g. `general.style=bba` for an A/B run against BBA's treatments).
    /// `ns:path=value` or `ew:path=value` changes one side's card only
    /// (a convention self A/B: one pair plays it, the other does not).
    pub card_changes: Vec<String>,
    /// Log the grey level after each of our calls (`BoardResult::grey`).
    /// Off by default: it costs time and adds to every board's JSON.
    pub grey: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub summary: Summary,
    pub boards: Vec<BoardResult>,
}

/// The changes in `changes` that apply to `side` (`"ns"` or `"ew"`): the
/// unprefixed ones and those prefixed `side:`, without the prefix.
pub fn changes_for<'a>(changes: &'a [String], side: &str) -> Vec<&'a str> {
    changes
        .iter()
        .filter_map(|c| match c.split_once(':') {
            Some((s, rest)) if s.eq_ignore_ascii_case("ns") || s.eq_ignore_ascii_case("ew") => {
                s.eq_ignore_ascii_case(side).then_some(rest)
            }
            _ => Some(c.as_str()),
        })
        .collect()
}

/// The card `name` from PBS's `bbsa/` with `changes` made: the tuning
/// ones (`tuning=P`, `tuning.<key>=v`) go to the side's tuning choice.
fn load_card(
    pbs: &std::path::Path,
    vocab: &bridge_card::Vocabulary,
    name: &str,
    changes: &[&str],
) -> Result<(Card, rbb_engine::tuning::TuningChoice), String> {
    let path = pbs.join("bbsa").join(format!("{name}.bbsa"));
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut card = bbsa::import(vocab, &text, Some(name))
        .map(|(c, _)| c)
        .map_err(|e| e.to_string())?;
    let mut choice = rbb_engine::tuning::TuningChoice::default();
    rbb_engine::tuning::apply_changes(&mut card, &mut choice, changes)?;
    Ok((card, choice))
}

/// Compiled rules plus one engine per pair of cards, built on first use.
pub struct Engines {
    pbs: PathBuf,
    changes: Vec<String>,
    rules: rbb_engine::RuleSet,
    cache: Mutex<HashMap<(String, String), Arc<Engine>>>,
}

impl Engines {
    /// The engines `opts` asks for: its rules, its cards, its card changes.
    pub fn for_options(opts: &Options) -> Result<Engines, String> {
        let mut e = Engines::new(&opts.pbs, &opts.rules)?;
        e.changes = opts.card_changes.clone();
        Ok(e)
    }

    /// Compile the rules in `rules`; cards are read from `pbs/bbsa`.
    pub fn new(pbs: &std::path::Path, rules: &std::path::Path) -> Result<Engines, String> {
        let rules = rbb_engine::load_rules(rules).map_err(|d| {
            d.iter()
                .map(|d| d.to_string())
                .collect::<Vec<_>>()
                .join("\n")
        })?;
        Ok(Engines {
            pbs: pbs.to_path_buf(),
            changes: Vec::new(),
            rules,
            cache: Mutex::new(HashMap::new()),
        })
    }

    /// Engines for rules already compiled (`rbb compare --rules-at`), with
    /// `opts`' cards and card changes.
    pub fn with_rules(opts: &Options, rules: rbb_engine::RuleSet) -> Engines {
        Engines {
            pbs: opts.pbs.clone(),
            changes: opts.card_changes.clone(),
            rules,
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// The engine for North-South playing `ns` and East-West `ew`.
    pub fn get(&self, ns: &str, ew: &str) -> Result<Arc<Engine>, String> {
        let key = (ns.to_string(), ew.to_string());
        if let Some(e) = self.cache.lock().unwrap().get(&key) {
            return Ok(e.clone());
        }
        let (ns_card, ns_tuning) = load_card(
            &self.pbs,
            &self.rules.vocab,
            ns,
            &changes_for(&self.changes, "ns"),
        )?;
        let (ew_card, ew_tuning) = load_card(
            &self.pbs,
            &self.rules.vocab,
            ew,
            &changes_for(&self.changes, "ew"),
        )?;
        let engine = Arc::new(Engine::new_tuned(
            &ns_card,
            &ew_card,
            &self.rules,
            &[ns_tuning, ew_tuning],
        )?);
        self.cache.lock().unwrap().insert(key, engine.clone());
        Ok(engine)
    }
}

impl Report {
    /// Keep only the boards `filter` keeps, and summarize those.
    pub fn retain(&mut self, filter: AuctionFilter) {
        self.boards.retain(|b| filter.keeps(b));
        self.summary = summarize(&self.boards);
    }
}

/// Run the comparison. `progress` is called with (boards done, total).
/// Size rayon's global pool to `rbb_engine::cpu_budget` unless
/// `RAYON_NUM_THREADS` says otherwise. Call it first thing in `main`.
pub fn init_threads() {
    if std::env::var_os("RAYON_NUM_THREADS").is_none() {
        let _ = rayon::ThreadPoolBuilder::new()
            .num_threads(rbb_engine::cpu_budget())
            .stack_size(16 << 20) // the engine recurses; Windows threads are small
            .build_global();
    }
}

pub fn run(opts: &Options, progress: &(dyn Fn(usize, usize) + Sync)) -> Result<Report, String> {
    let engines = Engines::for_options(opts)?;
    run_with(opts, &engines, progress)
}

/// `run`, with rules already compiled (so the caller can keep the engines).
pub fn run_with(
    opts: &Options,
    engines: &Engines,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Result<Report, String> {
    let scenarios = discover(&opts.pbs, &opts.scenarios)?;
    let mut jobs = Vec::new();
    for s in &scenarios {
        let engine = engines.get(&s.ns_card, &s.ew_card)?;
        let mut boards = bridge_encodings::pbn::read_pbn_file(&s.pbn)
            .map_err(|e| format!("{}: {e}", s.pbn.display()))?;
        if let Some(n) = opts.limit {
            boards.truncate(n);
        }
        jobs.extend(boards.into_iter().map(|b| (s, engine.clone(), b)));
    }

    let total = jobs.len();
    let done = AtomicUsize::new(0);
    let cache = par::DdCache::open(opts.dd_cache.clone());
    let mut results: Vec<(usize, BoardResult)> = jobs
        .par_iter()
        .enumerate()
        .filter_map(|(i, (scenario, engine, board))| {
            let mut r = board::compare(engine, &scenario.name, board)?;
            r.ns_card = scenario.ns_card.clone();
            r.generator = scenario.generator.clone();
            r.ew_card = scenario.ew_card.clone();
            if opts.grey {
                board::add_grey(&mut r, engine, board);
            }
            // With a table in the file par costs nothing to look up, and
            // every board gets it (how often each side reaches par counts
            // the boards where the contracts match too). Without one it
            // means solving the deal, which is what `--par` asks for, and
            // only where the contracts differ (everywhere with `par_all`).
            if r.dd.is_some() || (opts.par && (opts.par_all || !r.contracts_match())) {
                board::add_par(&mut r, board, &cache);
            }
            let n = done.fetch_add(1, Ordering::Relaxed) + 1;
            if n.is_multiple_of(250) || n == total {
                progress(n, total);
            }
            Some((i, r))
        })
        .collect();
    results.sort_by_key(|(i, _)| *i);
    let boards: Vec<BoardResult> = results.into_iter().map(|(_, r)| r).collect();
    Ok(Report {
        summary: summarize(&boards),
        boards,
    })
}

#[cfg(test)]
mod tests {
    use super::changes_for;

    #[test]
    fn side_prefixed_changes_go_to_one_side() {
        let c: Vec<String> = [
            "general.style=bba",
            "ns:slam.kickback.play=true",
            "EW:x.y=1",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            changes_for(&c, "ns"),
            ["general.style=bba", "slam.kickback.play=true"]
        );
        assert_eq!(changes_for(&c, "ew"), ["general.style=bba", "x.y=1"]);
    }
}
