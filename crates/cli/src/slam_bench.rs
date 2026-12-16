//! `rbb slam-bench`: the slam-odds benchmark (docs/slam-bench/SCORER.md, SCHEMA.md; Rick
//! 2026-12-15). The odds functions (`slam::odds` through `slam::odds_from`, and `slam::worth`)
//! are scored on their own, without rules or an auction, against a double-dummy truth.
//!
//! - `cases`: our own deals (dealer3, our seed), the N/S pair of each kept when it makes
//!   eleven or more tricks in some strain on the actual deal and E/W are silent, drawn by bin
//!   to targets from aggregate bin frequencies (a JSON file of counts, read at run time).
//! - `truth`: per case, E/W's 26 cards dealt `n` times under the case's E/W constraint
//!   (silent), each deal solved double dummy (the full table). Resumable and chunked.
//! - `score`: per case, decision maker and strain, each arm's choice from the menu and its
//!   regret against the truth, for IMPs not vulnerable, vulnerable and matchpoints.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use bridge_types::{
    Call, Card as BCard, Deal, Direction, Hand, Rank, ScoringMethod, Strain, Suit, Vulnerability,
    DECLARERS, STRAINS,
};
use clap::{Args as ClapArgs, Subcommand};
use rayon::prelude::*;
use rbb_engine::grey::{self, HandRanges};
use rbb_engine::menu::{self, Scoring};
use rbb_engine::slam::{self, PartnerRanges};
use rbb_engine::tricks;
use rbb_engine::Facts;
use serde_json::{json, Value};

mod counter;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub const SCHEMA_CASE: &str = "slam-bench/case/1";
pub const SCHEMA_TRUTH: &str = "slam-bench/truth/1";
pub const SCORER_VERSION: &str = "slam-bench/scorer/2";

#[derive(Subcommand, Debug)]
pub enum SlamBenchCommand {
    /// Draw the test set from our own deals (dealer3, `--seed`), by bin.
    Cases(CasesArgs),
    /// Deal E/W `--n` times per case and solve every deal (resumable; `--limit` cases a run).
    Truth(TruthArgs),
    /// Score the arms against the truth.
    Score(ScoreArgs),
    /// The accepted E/W reshuffles of cases as deals (no solving), for other entrants.
    Deals(DealsArgs),
    /// Today's odds at the knowledge an auction leaves (another robot's bidding, read by
    /// our engine): external entrant rows for `score --external` (entry b).
    FromAuction(FromAuctionArgs),
}

#[derive(ClapArgs, Debug)]
pub struct FromAuctionArgs {
    /// The run directory (its cases.jsonl gives the hands).
    #[arg(long)]
    dir: PathBuf,
    /// JSONL `{"id", "dealer", "calls": ["Pass", "1H", ...]}`, the calls from the dealer
    /// (cases' own frame: the pair under test is North-South).
    #[arg(long)]
    auctions: PathBuf,
    /// Output JSONL for `score --external`: per case, decision maker and strain, an A0 row
    /// (today's `worth`) and an A1 row (the menu's best), the odds at the knowledge the
    /// whole auction leaves.
    #[arg(long)]
    out: PathBuf,
    /// Per call of every auction: who, what, the rule that read it (none: "no rule").
    #[arg(long)]
    calls_out: Option<PathBuf>,
    /// The card both sides are read with.
    #[arg(long, default_value = "21GF-GIB")]
    card: String,
    /// The arms' suffix: `A0.<arm>`, `A1.<arm>`.
    #[arg(long, default_value = "BENauc")]
    arm: String,
}

#[derive(ClapArgs, Debug)]
pub struct DealsArgs {
    #[arg(long)]
    dir: PathBuf,
    /// Case ids, one a line (default: every case).
    #[arg(long)]
    ids: Option<PathBuf>,
    /// Output JSONL: {"id", "dealer", "deals": ["N:... ... ... ...", ...]}.
    #[arg(long)]
    out: PathBuf,
    #[arg(long, default_value_t = 100)]
    n: usize,
    #[arg(long, default_value_t = 50)]
    max_tries: usize,
    #[arg(long, default_value_t = 0)]
    threads: usize,
}

#[derive(ClapArgs, Debug)]
pub struct CasesArgs {
    /// The bin frequencies: JSON `{"counts": [1080 numbers], "source": ...}` (aggregates).
    #[arg(long)]
    cells: PathBuf,
    /// The run directory: writes cases.jsonl and manifest.json there.
    #[arg(long)]
    dir: PathBuf,
    #[arg(long, default_value_t = 1)]
    seed: u32,
    /// Cases wanted.
    #[arg(long, default_value_t = 20_000)]
    total: usize,
    /// Every populated bin gets at least this many (or all it has).
    #[arg(long, default_value_t = 20)]
    floor: usize,
    /// Stop after this many deals even when some bins are short.
    #[arg(long, default_value_t = 20_000_000)]
    max_deals: usize,
    /// Solves a bin may spend on pairs it does not keep, before it stays short.
    #[arg(long, default_value_t = 1_000)]
    miss_cap: usize,
    /// Stop after this many actual deals solved, even when some bins are short.
    #[arg(long, default_value_t = 600_000)]
    max_solves: usize,
    /// The card E/W bid with when the case's silence is checked.
    #[arg(long, default_value = "21GF-DEFAULT")]
    ew_card: String,
}

#[derive(ClapArgs, Debug)]
pub struct TruthArgs {
    #[arg(long)]
    dir: PathBuf,
    /// Shuffles per case.
    #[arg(long, default_value_t = 100)]
    n: usize,
    /// At most this many new cases this run (a chunk), then stop.
    #[arg(long)]
    limit: Option<usize>,
    /// Shuffles tried per case at most, as a multiple of `n`.
    #[arg(long, default_value_t = 50)]
    max_tries: usize,
    /// Threads (0: RBB_CPUS, else every core).
    #[arg(long, default_value_t = 0)]
    threads: usize,
    /// The double-dummy solver's revision, recorded with every truth line (the build's
    /// bridge-solver: the Cargo.lock pin, or a local checkout's commit).
    #[arg(long, default_value = "unrecorded")]
    solver: String,
}

#[derive(ClapArgs, Debug)]
pub struct ScoreArgs {
    #[arg(long)]
    dir: PathBuf,
    /// Per-decision rows (default DIR/scores.jsonl).
    #[arg(long)]
    out: Option<PathBuf>,
    /// Weight cap for the headline (1/P11 capped).
    #[arg(long, default_value_t = 10.0)]
    cap: f64,
    /// Also the sensitivity analysis (no extra truth): each clue's Shapley value (the drop
    /// in regret, averaged over the orders of the 32 clue subsets), and how today's odds
    /// move when one input moves.
    #[arg(long)]
    sensitivity: bool,
    /// Also the grey level of each decision at every level (docs/PRIMITIVES.md 8.1): per row a
    /// `grey` object, per level the whole-hand grey with its shape and honours parts, the card
    /// count measure, the slam-entry grey and (suit strains) the grand grey. Off by default.
    #[arg(long)]
    grey: bool,
    /// Threads for `--grey` (default RBB_CPUS).
    #[arg(long, default_value_t = 0)]
    threads: usize,
    /// Other entrants' trick distributions, JSONL `{"arm", "id", "strain", "me"?, "dist":
    /// [14 numbers]}` (`me` N or S; without it, both decision makers): each arm is scored by
    /// the menu's best under its distribution.
    #[arg(long)]
    external: Vec<PathBuf>,
    /// A robot's final contracts, JSONL `{"id", "level", "strain", "declarer"}` (level 0:
    /// passed out; N or S, the pair's frame): each case gains the arms `<arm>.P` (the
    /// regret within the primary strain's menu) and `<arm>.X` (against the best contract of
    /// every strain), both on a common reference (the primary strain's game by the fixed
    /// declarer). Prints how often it bids a slam against the truth's best.
    #[arg(long)]
    contracts: Option<PathBuf>,
    #[arg(long, default_value = "BEN.bid")]
    contracts_arm: String,
    /// The trick counter's arms (docs/TRICK-COUNTER.md): `dd`, `sd` or both (`dd,sd`). Each
    /// level in `--counter-levels` gives an arm `T.<level>.<mode>`, the menu's best under the
    /// counter's distribution; at L6 also `T.L6.<mode>.X` and `.P`, the strain choice
    /// (every strain's menu, on the counter's paired layouts) priced as a contract.
    #[arg(long, value_delimiter = ',')]
    counter: Vec<String>,
    /// Layouts per distribution (M).
    #[arg(long, default_value_t = 200)]
    counter_samples: usize,
    /// Levels the counter runs at: L6 (partner's whole hand), or L2, L4, L5 (partner drawn
    /// from the ranges the level leaves, `tricks::deal::sample_partner`).
    #[arg(long, value_delimiter = ',', default_value = "L6")]
    counter_levels: Vec<String>,
    /// Also the plan on the truth's own layouts, one result per layout (arm `T.L6x`, dd): its
    /// error against the double-dummy table of the same layout is pure plan error.
    #[arg(long)]
    counter_per_layout: bool,
    /// How the baseline plan combines the suits: race, quick, sum, complement, min.
    #[arg(long, default_value = "race")]
    counter_formula: String,
    /// Answer double-dummy suit values from the compiled-in suit table (feature `suit-table`).
    #[arg(long)]
    counter_table: bool,
    /// The plan layer (`counter::make_plan`): `baseline`, the stage-1 placeholder.
    #[arg(long, default_value = "baseline")]
    counter_plan: String,
    #[arg(long, default_value_t = 1)]
    counter_seed: u64,
    /// Write the worst plan layouts (`--counter-per-layout`) as JSON lines.
    #[arg(long)]
    counter_worst: Option<PathBuf>,
    /// The truth's accepted E/W layouts, written once by `slam-bench deals` (JSONL `{"id",
    /// "deals": ["N:..."]}`), for `--counter-per-layout`: read instead of dealt again (the
    /// silence check makes regenerating them ~4 s a case). A case missing from the file is
    /// dealt again.
    #[arg(long)]
    counter_layouts: Option<PathBuf>,
    /// The smallest plan error a layout needs to enter `--counter-worst` (two per case and
    /// strain are kept, the largest first).
    #[arg(long, default_value_t = 2)]
    counter_worst_min: i32,
    /// Write every layout to `--counter-worst` (for analysis of the plan error).
    #[arg(long)]
    counter_worst_all: bool,
    /// Only the cases whose id is listed (one a line).
    #[arg(long)]
    ids: Option<PathBuf>,
    /// Only the first N cases (after `--ids`).
    #[arg(long)]
    limit: Option<usize>,
}

pub fn run(cmd: SlamBenchCommand) -> Result<()> {
    match cmd {
        SlamBenchCommand::Cases(a) => cases(a),
        SlamBenchCommand::Truth(a) => truth(a),
        SlamBenchCommand::Score(a) => score(a),
        SlamBenchCommand::Deals(a) => deals(a),
        SlamBenchCommand::FromAuction(a) => from_auction(a),
    }
}

// ---- Cards, hands, features ---------------------------------------------

const SUIT_CHARS: [char; 4] = ['C', 'D', 'H', 'S'];
const STRAIN_NAMES: [&str; 5] = ["C", "D", "H", "S", "NT"];

fn deck() -> Vec<BCard> {
    let mut v = Vec::with_capacity(52);
    for suit in [Suit::Spades, Suit::Hearts, Suit::Diamonds, Suit::Clubs] {
        for r in (2..=14).rev() {
            v.push(BCard {
                suit,
                rank: rank_of(r),
            });
        }
    }
    v
}

fn rank_of(r: u8) -> Rank {
    match r {
        2 => Rank::Two,
        3 => Rank::Three,
        4 => Rank::Four,
        5 => Rank::Five,
        6 => Rank::Six,
        7 => Rank::Seven,
        8 => Rank::Eight,
        9 => Rank::Nine,
        10 => Rank::Ten,
        11 => Rank::Jack,
        12 => Rank::Queen,
        13 => Rank::King,
        _ => Rank::Ace,
    }
}

fn pbn(h: &Hand) -> String {
    h.to_pbn()
}

fn hand(s: &str) -> Result<Hand> {
    Hand::from_pbn(s).ok_or_else(|| format!("not a hand: {s}").into())
}

/// The bin features of a pair (docs/slam-bench/SCHEMA.md, "Bins"), as the Pavlicek counts
/// were made (`probes/tools/slam_bench_cells.py`).
#[derive(Debug, Clone, Copy)]
pub struct PairFeatures {
    pub hcp: i32,
    /// Role count of the best 8+ fit (0 without one).
    pub role: i32,
    /// The best fit's suit (engine index) and length.
    pub suit: Option<usize>,
    pub fit: i32,
    /// Role count, else combined HCP.
    pub s: i32,
    pub short: usize,
    pub controls: i32,
    pub kcmiss: i32,
    pub cell: usize,
}

fn side_short_pts(f: &Facts, t: usize) -> i32 {
    (0..4)
        .filter(|&s| s != t)
        .map(|s| match f.len[s] {
            0 => 5,
            1 => 3,
            2 => 1,
            _ => 0,
        })
        .sum::<i32>()
        .min(f.len[t])
}

pub fn features(a: &Facts, b: &Facts) -> PairFeatures {
    let hcp = a.hcp + b.hcp;
    let (mut role, mut suit, mut fit) = (0, None::<usize>, 0);
    let mut best_key = -1;
    for t in 0..4 {
        let (la, lb) = (a.len[t], b.len[t]);
        if la + lb < 8 {
            continue;
        }
        let rc = if la > lb {
            a.hcp + a.length_points() + b.hcp + side_short_pts(b, t)
        } else if lb > la {
            b.hcp + b.length_points() + a.hcp + side_short_pts(a, t)
        } else {
            a.hcp + b.hcp + side_short_pts(a, t).max(side_short_pts(b, t))
        };
        // Ties: the longer fit, then the higher suit.
        let key = rc * 100 + (la + lb) * 4 + t as i32;
        if key > best_key {
            best_key = key;
            role = rc;
            suit = Some(t);
            fit = la + lb;
        }
    }
    let s = if suit.is_some() { role } else { hcp };
    let aces = (0..4)
        .map(|x| a.has(x, 14) as i32 + b.has(x, 14) as i32)
        .sum::<i32>();
    let kings = (0..4)
        .map(|x| a.has(x, 13) as i32 + b.has(x, 13) as i32)
        .sum::<i32>();
    let controls = 2 * aces + kings;
    let (short, kcmiss) = match suit {
        Some(t) => {
            let mut sc = 0;
            for f in [a, b] {
                for x in (0..4).filter(|&x| x != t) {
                    match f.len[x] {
                        0 => sc = 2,
                        1 => sc = sc.max(1),
                        _ => {}
                    }
                }
            }
            let kc = aces + a.has(t, 13) as i32 + b.has(t, 13) as i32;
            (sc, 5 - kc)
        }
        None => (0, 4 - aces),
    };
    let sb = [22, 25, 28, 31, 34].iter().filter(|&&e| s >= e).count();
    let fc = if suit.is_none() {
        0
    } else {
        (fit.min(10) - 7) as usize
    };
    let cb = [6, 8, 10, 12].iter().filter(|&&e| controls >= e).count();
    let kb = kcmiss.clamp(0, 2) as usize;
    let cell = (((sb * 4 + fc) * 3 + short) * 5 + cb) * 3 + kb;
    PairFeatures {
        hcp,
        role,
        suit,
        fit,
        s,
        short,
        controls,
        kcmiss,
        cell,
    }
}

pub const CELLS: usize = 6 * 4 * 3 * 5 * 3;

// ---- E/W silence --------------------------------------------------------

static EW_CARD: OnceLock<String> = OnceLock::new();

thread_local! {
    static ENGINE: RefCell<Option<rbb_engine::Engine>> = const { RefCell::new(None) };
}

/// E/W both pass at their first turn, N/S passing in the frame (docs/slam-bench/SCORER.md,
/// "E/W silent"): each had the chance to open and passed.
fn silent(dealer: Direction, east: &Hand, west: &Hand) -> bool {
    ENGINE.with(|cell| {
        let mut slot = cell.borrow_mut();
        let engine = slot.get_or_insert_with(|| {
            // One engine a thread, on the rules built into rbb.
            let r = crate::embedded_rules().expect("the embedded rules compile");
            let name = EW_CARD.get().map(String::as_str).unwrap_or("21GF-DEFAULT");
            let card = crate::card_or_stock(&r.vocab, name).expect("the E/W card loads");
            rbb_engine::Engine::new(&card, &card, &r)
        });
        let mut calls: Vec<Call> = Vec::new();
        let mut seat = dealer;
        let mut asked = 0;
        while asked < 2 {
            let h = match seat {
                Direction::East => Some(east),
                Direction::West => Some(west),
                _ => None,
            };
            if let Some(h) = h {
                let d = engine.bid(h, dealer, Vulnerability::None, ScoringMethod::IMP, &calls);
                if d.call != Call::Pass {
                    return false;
                }
                asked += 1;
            }
            calls.push(Call::Pass);
            seat = seat.next();
        }
        true
    })
}

// ---- Seeded shuffles (portable: SplitMix64 and Fisher-Yates) ---------------

struct SplitMix(u64);

impl SplitMix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in 0..n (n small; the bias of a plain modulus is below 2^-58).
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// The stream of shuffle `k` of case `id`: FNV-1a of the id, then the shuffle number.
fn shuffle_seed(id: &str, seed: u64, k: u64) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in id.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h ^ seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ k.wrapping_mul(0xD1B5_4A32_D192_ED03)
}

/// E/W's cards dealt again: Fisher-Yates over the 26 cards in deck order, East the first 13.
fn reshuffle(cards: &[BCard], s: u64) -> (Hand, Hand) {
    let mut v = cards.to_vec();
    let mut rng = SplitMix(s);
    for i in (1..v.len()).rev() {
        let j = rng.below(i + 1);
        v.swap(i, j);
    }
    let mut e = Hand::from_cards(v[..13].to_vec());
    let mut w = Hand::from_cards(v[13..].to_vec());
    e.sort();
    w.sort();
    (e, w)
}

fn ew_cards(north: &Hand, south: &Hand) -> Vec<BCard> {
    deck()
        .into_iter()
        .filter(|c| !north.has_card(*c) && !south.has_card(*c))
        .collect()
}

/// A table as 20 hex digits: declarers N E S W, strains C D H S NT.
fn table_hex(t: &bridge_types::DdTable) -> String {
    let mut s = String::with_capacity(20);
    for d in DECLARERS {
        for st in STRAINS {
            s.push(std::char::from_digit(u32::from(t.tricks(d, st)), 16).unwrap());
        }
    }
    s
}

fn hex_tricks(s: &str) -> Option<[[u8; 5]; 4]> {
    let b: Vec<u8> = s
        .chars()
        .map(|c| c.to_digit(16).map(|d| d as u8))
        .collect::<Option<_>>()?;
    if b.len() != 20 {
        return None;
    }
    let mut out = [[0u8; 5]; 4];
    for (i, x) in b.into_iter().enumerate() {
        out[i / 5][i % 5] = x;
    }
    Some(out)
}

fn solve(deal: &Deal) -> bridge_types::DdTable {
    rbb_sim::solve::table(deal)
}

fn pool(threads: usize) -> Result<rayon::ThreadPool> {
    let n = if threads == 0 {
        std::env::var("RBB_CPUS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    } else {
        threads
    };
    Ok(rayon::ThreadPoolBuilder::new().num_threads(n).build()?)
}

// ---- cases ------------------------------------------------------------------

fn cases(a: CasesArgs) -> Result<()> {
    let _ = EW_CARD.set(a.ew_card.clone());
    let text = fs::read_to_string(&a.cells)?;
    let cells: Value = serde_json::from_str(&text)?;
    let counts: Vec<f64> = cells["counts"]
        .as_array()
        .ok_or("cells: no counts")?
        .iter()
        .map(|v| v.as_f64().unwrap_or(0.0))
        .collect();
    if counts.len() != CELLS {
        return Err(format!("cells: {} counts, expected {CELLS}", counts.len()).into());
    }
    // Targets: min(N, floor) per populated bin, the rest in proportion to N.
    let total_n: f64 = counts.iter().sum();
    let mut target: Vec<usize> = counts.iter().map(|&n| (n as usize).min(a.floor)).collect();
    let rest = a.total.saturating_sub(target.iter().sum());
    for (t, &n) in target.iter_mut().zip(&counts) {
        *t = (n as usize).min(*t + (rest as f64 * n / total_n).floor() as usize);
    }
    let want: usize = target.iter().sum();
    fs::create_dir_all(&a.dir)?;
    let mut have = vec![0usize; CELLS];
    // Per bin: pairs whose actual deal was solved (11+ or not), 11+, and 11+ with E/W silent.
    let mut solved = vec![0usize; CELLS];
    let mut made = vec![0usize; CELLS];
    let mut quiet = vec![0usize; CELLS];
    let mut out = fs::File::create(a.dir.join("cases.jsonl"))?;
    let mut dealt = 0usize;
    let mut chunk = 0u32;
    let mut n_cases = 0usize;
    let mut dd_solves = 0usize;
    let started = std::time::Instant::now();
    while n_cases < want && dealt < a.max_deals && dd_solves < a.max_solves {
        let open = (0..CELLS).any(|c| have[c] < target[c] && solved[c] - have[c] < a.miss_cap);
        if !open {
            break;
        }
        let batch = 50_000;
        let deals = rbb_sim::deal::one_stream(
            &format!("produce {batch}\n"),
            a.seed.wrapping_mul(100_003).wrapping_add(chunk),
            batch,
            batch,
            1,
        )?
        .deals
        .iter()
        .map(Deal::from)
        .collect::<Vec<Deal>>();
        // Candidates: pairs (N/S, and E/W rotated to N/S) in a bin with room, at most what
        // the bin's acceptance rate says it needs this batch, and within its miss budget.
        let mut allow: Vec<usize> = (0..CELLS)
            .map(|c| {
                let need = target[c].saturating_sub(have[c]);
                let left = a.miss_cap.saturating_sub(solved[c] - have[c]);
                if need == 0 || left == 0 {
                    return 0;
                }
                let rate = (have[c] as f64 + 1.0) / (solved[c] as f64 + 2.0);
                left.min((need as f64 / rate * 1.5).ceil() as usize + 2)
            })
            .collect();
        let mut cand: Vec<(usize, usize, PairFeatures)> = Vec::new();
        for (i, d) in deals.iter().enumerate() {
            let f = [&d.north, &d.east, &d.south, &d.west].map(Facts::new);
            for (side, pf) in [features(&f[0], &f[2]), features(&f[1], &f[3])]
                .into_iter()
                .enumerate()
            {
                if allow[pf.cell] > 0 {
                    allow[pf.cell] -= 1;
                    cand.push((i, side, pf));
                }
            }
        }
        // The pair's best over 5 strains and its two declarers, on the actual deal.
        let best: Vec<u8> = cand
            .par_iter()
            .map(|&(i, side, _)| {
                let (x, y) = if side == 0 {
                    (Direction::North, Direction::South)
                } else {
                    (Direction::East, Direction::West)
                };
                let pairs: Vec<(Direction, Strain)> = [x, y]
                    .iter()
                    .flat_map(|&d| STRAINS.iter().map(move |&st| (d, st)))
                    .collect();
                rbb_sim::solve::tricks(std::slice::from_ref(&deals[i]), &pairs)[0]
                    .iter()
                    .copied()
                    .max()
                    .unwrap_or(0)
            })
            .collect();
        dd_solves += cand.len();
        let mut accepted: Vec<(usize, usize, PairFeatures, Direction)> = Vec::new();
        for (&(i, side, pf), &b) in cand.iter().zip(&best) {
            if have[pf.cell] >= target[pf.cell] {
                continue;
            }
            solved[pf.cell] += 1;
            if b < 11 {
                continue;
            }
            made[pf.cell] += 1;
            let d = &deals[i];
            let (e, w) = if side == 0 {
                (&d.east, &d.west)
            } else {
                (&d.south, &d.north)
            };
            let dealer = DECLARERS[((dealt + i) * 2 + side) % 4];
            if !silent(dealer, e, w) {
                continue;
            }
            quiet[pf.cell] += 1;
            have[pf.cell] += 1;
            n_cases += 1;
            accepted.push((i, side, pf, dealer));
        }
        let tables: Vec<bridge_types::DdTable> = accepted
            .par_iter()
            .map(|&(i, ..)| solve(&deals[i]))
            .collect();
        for (&(i, side, pf, dealer), table) in accepted.iter().zip(&tables) {
            let d = &deals[i];
            let (n, e, s, w, pn, ps) = if side == 0 {
                (
                    &d.north,
                    &d.east,
                    &d.south,
                    &d.west,
                    Direction::North,
                    Direction::South,
                )
            } else {
                // E/W as the pair: rotated so the pair sits N/S.
                (
                    &d.east,
                    &d.south,
                    &d.west,
                    &d.north,
                    Direction::East,
                    Direction::West,
                )
            };
            let idx = dealt + i;
            let id = format!(
                "s{}:{}:{}",
                a.seed,
                idx,
                if side == 0 { "NS" } else { "EW" }
            );
            let actual: Vec<Vec<u8>> = [pn, pn.next(), ps, ps.next()]
                .iter()
                .map(|&dir| STRAINS.iter().map(|&st| table.tricks(dir, st)).collect())
                .collect();
            let rec = json!({
                "schema": SCHEMA_CASE,
                "id": id,
                "source": {"kind": "dealer3", "seed": a.seed, "stream": chunk, "index": i},
                "dealer": dir_name(dealer),
                "north": pbn(n), "east": pbn(e), "south": pbn(s), "west": pbn(w),
                "actual_dd": actual,
                "ew": {"kind": "silent", "card": a.ew_card},
                "features": {"hcp": pf.hcp, "role": pf.role, "S": pf.s, "fit": pf.fit,
                             "suit": pf.suit.map(|t| SUIT_CHARS[t].to_string()),
                             "short": pf.short, "controls": pf.controls, "kcmiss": pf.kcmiss},
                "cell": pf.cell,
            });
            writeln!(out, "{rec}")?;
        }
        dealt += deals.len();
        chunk += 1;
        eprintln!(
            "slam-bench cases: {n_cases}/{want} from {dealt} deals, {dd_solves} solved, {:.0} s",
            started.elapsed().as_secs_f64()
        );
    }
    // Cell weights: the bin's population (aggregates) times its silent share among 11+
    // pairs (ours), over the cases drawn.
    let mut weights = vec![0.0; CELLS];
    for c in 0..CELLS {
        if have[c] > 0 {
            let silent_share = quiet[c] as f64 / made[c].max(1) as f64;
            weights[c] = counts[c] * silent_share / have[c] as f64;
        }
    }
    let manifest = json!({
        "schema": "slam-bench/manifest/1",
        "rbb": env!("CARGO_PKG_VERSION"),
        "git": option_env!("RBB_GIT_SHA").unwrap_or("unknown"),
        "rules": rbb_assets::PACK_ID,
        "seed": a.seed,
        "deals": dealt,
        "dd_solves_actual": dd_solves,
        "cells_source": cells.get("source").cloned().unwrap_or(Value::Null),
        "cells_file": a.cells.display().to_string(),
        "total": a.total, "floor": a.floor, "miss_cap": a.miss_cap, "max_solves": a.max_solves,
        "selection": "best DD of the pair over 5 strains and both declarers >= 11 on the actual deal, and E/W silent (both pass at their first turn, N/S passing)",
        "ew_card": a.ew_card,
        "bins": {"S": [22, 25, 28, 31, 34], "fit": "none 8 9 10+", "short": "none singleton void",
                 "controls": [6, 8, 10, 12], "kcmiss": "0 1 2+"},
        "target": target, "have": have, "solved": solved, "made11": made, "silent": quiet,
        "cell_weight": weights,
        "cases": n_cases,
    });
    fs::write(
        a.dir.join("manifest.json"),
        serde_json::to_string_pretty(&manifest)?,
    )?;
    let short: usize = (0..CELLS).filter(|&c| have[c] < target[c]).count();
    eprintln!("slam-bench cases: {n_cases} cases; {short} bins short of target");
    Ok(())
}

fn dir_name(d: Direction) -> &'static str {
    match d {
        Direction::North => "N",
        Direction::East => "E",
        Direction::South => "S",
        Direction::West => "W",
    }
}

fn dir_of(s: &str) -> Direction {
    match s {
        "E" => Direction::East,
        "S" => Direction::South,
        "W" => Direction::West,
        _ => Direction::North,
    }
}

fn read_jsonl(path: &Path) -> Result<Vec<Value>> {
    let f = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut v = Vec::new();
    for line in BufReader::new(f).lines() {
        let line = line?;
        if !line.trim().is_empty() {
            v.push(serde_json::from_str(&line)?);
        }
    }
    Ok(v)
}

/// The accepted reshuffles of a case, in stream order (as `truth` deals them).
fn accepted_deals(c: &Value, n: usize, max_tries: usize) -> Result<(Vec<Deal>, usize)> {
    let id = c["id"].as_str().unwrap_or("");
    let north = hand(c["north"].as_str().unwrap_or(""))?;
    let south = hand(c["south"].as_str().unwrap_or(""))?;
    let dealer = dir_of(c["dealer"].as_str().unwrap_or("N"));
    let seed_id = c["shuffle_id"].as_str().unwrap_or(id);
    let cards = ew_cards(&north, &south);
    let mut out = Vec::with_capacity(n);
    let mut tries = 0usize;
    let mut k = 0u64;
    while out.len() < n && tries < max_tries {
        let (e, w) = reshuffle(&cards, shuffle_seed(seed_id, 1, k));
        k += 1;
        tries += 1;
        if !silent(dealer, &e, &w) {
            continue;
        }
        out.push(Deal {
            north: north.clone(),
            east: e,
            south: south.clone(),
            west: w,
        });
    }
    Ok((out, tries))
}

fn deals(a: DealsArgs) -> Result<()> {
    let cases = read_jsonl(&a.dir.join("cases.jsonl"))?;
    let want: Option<HashSet<String>> = match &a.ids {
        Some(p) => Some(
            fs::read_to_string(p)?
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect(),
        ),
        None => None,
    };
    if let Some(card) = cases.first().and_then(|c| c["ew"]["card"].as_str()) {
        let _ = EW_CARD.set(card.to_string());
    }
    let todo: Vec<&Value> = cases
        .iter()
        .filter(|c| {
            want.as_ref()
                .is_none_or(|w| w.contains(c["id"].as_str().unwrap_or("")))
        })
        .collect();
    let pool = pool(a.threads)?;
    let rows: Vec<Result<String>> = pool.install(|| {
        todo.par_iter()
            .map(|c| {
                let (ds, _) = accepted_deals(c, a.n, a.max_tries * a.n)?;
                let v: Vec<String> = ds.iter().map(|d| d.to_pbn(Direction::North)).collect();
                Ok(json!({"id": c["id"], "dealer": c["dealer"], "deals": v}).to_string())
            })
            .collect()
    });
    let mut out = fs::File::create(&a.out)?;
    for r in rows {
        writeln!(out, "{}", r?)?;
    }
    eprintln!("slam-bench deals: {} cases", todo.len());
    Ok(())
}

// ---- from-auction (entry b) --------------------------------------------------

/// The rows for one case's auction: per decision maker (North, South) and strain decided,
/// today's odds from partner's ranges as our engine reads the whole auction
/// (`Engine::slam_ranges`), as an A0 row (today's `worth`) and an A1 row (the menu's best),
/// and one row per call with the rule that read it. `None` for a strain without an estimate
/// (notrump, a role count below the table) is a row that plays game, as the A arms do.
pub fn auction_rows(
    engine: &rbb_engine::Engine,
    id: &str,
    dealer: Direction,
    north: &Hand,
    south: &Hand,
    calls: &[Call],
    arm: &str,
) -> (Vec<Value>, Vec<Value>) {
    let it = engine.interpret(dealer, Vulnerability::None, ScoringMethod::IMP, calls);
    let (nf, sf) = (Facts::new(north), Facts::new(south));
    let mut seat = dealer;
    let mut call_rows = Vec::new();
    for (i, (c, st)) in calls.iter().zip(&it.steps).enumerate() {
        call_rows.push(json!({
            "id": id, "index": i, "seat": dir_name(seat), "call": c.to_string(),
            "rule": st.rule.as_ref().map(|r| format!("{}:{}", r.file, r.line)),
            "artificial": st.artificial,
            "explanation": st.explanation,
        }));
        seat = seat.next();
    }
    let mut rows = Vec::new();
    for (me_name, me_dir, me, _partner) in [
        ("N", Direction::North, &nf, &sf),
        ("S", Direction::South, &sf, &nf),
    ] {
        for st in strains_of(&nf, &sf) {
            let dist = if st == menu::NOTRUMP {
                None
            } else {
                engine
                    .slam_ranges(&it.position, me_dir, me, st)
                    .and_then(|r| slam::odds_from(me, st, &r))
                    .map(|(o, _)| menu::lumped(o.p11, o.p12, o.p13))
            };
            for (family, decision) in [("A0", "worth"), ("A1", "best")] {
                rows.push(json!({
                    "arm": format!("{family}.{arm}"), "id": id, "strain": STRAIN_NAMES[st],
                    "me": me_name, "decision": decision, "dist": dist,
                }));
            }
        }
    }
    (rows, call_rows)
}

fn from_auction(a: FromAuctionArgs) -> Result<()> {
    let cases = read_jsonl(&a.dir.join("cases.jsonl"))?;
    let by_id: BTreeMap<&str, &Value> = cases
        .iter()
        .filter_map(|c| Some((c["id"].as_str()?, c)))
        .collect();
    let rules = crate::embedded_rules().map_err(|d| format!("the embedded rules: {d:?}"))?;
    let card = crate::card_or_stock(&rules.vocab, &a.card).map_err(|e| e.to_string())?;
    let engine = rbb_engine::Engine::new(&card, &card, &rules);
    let mut out = fs::File::create(&a.out)?;
    let mut calls_out = match &a.calls_out {
        Some(p) => Some(fs::File::create(p)?),
        None => None,
    };
    let (mut cases_n, mut ns_calls, mut ns_passes, mut ns_norule, mut ns_pass_norule) =
        (0usize, 0usize, 0usize, 0usize, 0usize);
    let mut top: BTreeMap<String, usize> = BTreeMap::new();
    for v in read_jsonl(&a.auctions)? {
        let id = v["id"].as_str().unwrap_or("");
        let Some(c) = by_id.get(id) else { continue };
        let dealer = dir_of(v["dealer"].as_str().unwrap_or("N"));
        let calls: Vec<Call> = v["calls"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|x| {
                let t = x.as_str().unwrap_or("");
                Call::from_pbn(t).ok_or_else(|| format!("{id}: bad call {t:?}"))
            })
            .collect::<std::result::Result<_, _>>()?;
        let north = hand(c["north"].as_str().unwrap_or(""))?;
        let south = hand(c["south"].as_str().unwrap_or(""))?;
        let (rows, call_rows) = auction_rows(&engine, id, dealer, &north, &south, &calls, &a.arm);
        for r in rows {
            writeln!(out, "{r}")?;
        }
        for r in call_rows {
            let ns = matches!(r["seat"].as_str(), Some("N" | "S"));
            if ns {
                if r["call"] == "Pass" || r["call"] == "P" {
                    ns_passes += 1;
                    ns_pass_norule += usize::from(r["rule"].is_null());
                } else {
                    ns_calls += 1;
                    if r["rule"].is_null() {
                        ns_norule += 1;
                        *top.entry(r["call"].as_str().unwrap_or("").to_string())
                            .or_default() += 1;
                    }
                }
            }
            if let Some(f) = calls_out.as_mut() {
                writeln!(f, "{r}")?;
            }
        }
        cases_n += 1;
    }
    println!(
        "slam-bench from-auction: {cases_n} auctions on {}; N/S bids {ns_calls}, of them no rule {ns_norule}; N/S passes {ns_passes}, of them no rule {ns_pass_norule}",
        a.card
    );
    let mut t: Vec<_> = top.into_iter().collect();
    t.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
    for (c, n) in t.iter().take(12) {
        println!("  no rule: {c} x{n}");
    }
    Ok(())
}

/// A contract as the benchmark prices it: level, strain (C D H S NT = 0..4), declarer seat
/// (0 North, 2 South) in the pair's frame.
pub type Contract = (i32, usize, usize);

/// A contract's value against the reference on the same layouts, averaged over the truth's
/// tables: IMPs of the score difference (MP: its sign). `None` is a pass-out (score 0).
pub fn contract_ev(
    tables: &[[[u8; 5]; 4]],
    c: Option<Contract>,
    reference: Contract,
    sc: Scoring,
) -> f64 {
    let vul = sc.vul();
    let score = |c: Option<Contract>, t: &[[u8; 5]; 4]| {
        c.map_or(0, |(l, st, d)| {
            menu::contract_score(l, st, i32::from(t[d][st]), vul)
        })
    };
    tables
        .iter()
        .map(|t| menu::value(sc, score(c, t) - score(Some(reference), t)))
        .sum::<f64>()
        / tables.len().max(1) as f64
}

/// What a robot's final contract costs against the truth, per scoring (the arms
/// `<arm>.P` and `<arm>.X`): `p` against the best of the primary strain's menu, `x` against
/// the best of every strain's menu and the contract itself; both on the reference of the
/// primary strain's game by the fixed declarer, never negative. `best_p` is the primary
/// menu's best level and `best_x` the best contract overall (level, strain), per scoring.
pub struct BidScore {
    pub p: [f64; 3],
    pub x: [f64; 3],
    pub best_p: [i32; 3],
    pub best_x: [(i32, usize); 3],
}

pub fn bid_score(
    tables: &[[[u8; 5]; 4]],
    north: &Facts,
    south: &Facts,
    primary: usize,
    c: Option<Contract>,
) -> BidScore {
    let reference = (
        menu::game_level(primary),
        primary,
        declarer(north, south, primary),
    );
    let mut out = BidScore {
        p: [0.0; 3],
        x: [0.0; 3],
        best_p: [0; 3],
        best_x: [(0, 0); 3],
    };
    for (i, sc) in Scoring::ALL.into_iter().enumerate() {
        let mine = contract_ev(tables, c, reference, sc);
        let mut bp = (f64::NEG_INFINITY, menu::game_level(primary));
        for l in menu::menu(primary) {
            let v = contract_ev(tables, Some((l, primary, reference.2)), reference, sc);
            if v > bp.0 + 1e-12 {
                bp = (v, l);
            }
        }
        let mut bx = (bp.0, (bp.1, primary));
        for st in strains_of(north, south) {
            let d = declarer(north, south, st);
            for l in menu::menu(st) {
                let v = contract_ev(tables, Some((l, st, d)), reference, sc);
                if v > bx.0 + 1e-12 {
                    bx = (v, (l, st));
                }
            }
        }
        out.p[i] = (bp.0 - mine).max(0.0);
        out.x[i] = (bx.0 - mine).max(0.0);
        out.best_p[i] = bp.1;
        out.best_x[i] = bx.1;
    }
    out
}

// ---- truth ------------------------------------------------------------------

fn truth(a: TruthArgs) -> Result<()> {
    let cases = read_jsonl(&a.dir.join("cases.jsonl"))?;
    let path = a.dir.join("truth.jsonl");
    let done: HashSet<String> = if path.exists() {
        read_jsonl(&path)?
            .iter()
            .filter_map(|v| v["id"].as_str().map(String::from))
            .collect()
    } else {
        HashSet::new()
    };
    let todo: Vec<&Value> = cases
        .iter()
        .filter(|c| !done.contains(c["id"].as_str().unwrap_or("")))
        .take(a.limit.unwrap_or(usize::MAX))
        .collect();
    if let Some(card) = cases.first().and_then(|c| c["ew"]["card"].as_str()) {
        let _ = EW_CARD.set(card.to_string());
    }
    eprintln!(
        "slam-bench truth: {} done, {} to do this run",
        done.len(),
        todo.len()
    );
    let pool = pool(a.threads)?;
    let started = std::time::Instant::now();
    let out = std::sync::Mutex::new(
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?,
    );
    let count = std::sync::atomic::AtomicUsize::new(0);
    let n = a.n;
    let max_tries = a.max_tries * n;
    let solver = a.solver.clone();
    pool.install(|| {
        todo.par_iter().try_for_each(|c| -> Result<()> {
            let id = c["id"].as_str().unwrap_or("");
            let (ds, tries) = accepted_deals(c, n, max_tries)?;
            let tables: Vec<String> = ds.iter().map(|d| table_hex(&solve(d))).collect();
            let k11 = tables
                .iter()
                .filter(|t| {
                    hex_tricks(t).is_some_and(|x| (0..5).any(|s| x[0][s].max(x[2][s]) >= 11))
                })
                .count();
            let rec = json!({
                "schema": SCHEMA_TRUTH,
                "id": id,
                "n": tables.len(),
                "tries": tries,
                "accept": tables.len() as f64 / tries.max(1) as f64,
                "shuffle": "splitmix64(fnv1a(id) ^ seed*0x9E3779B97F4A7C15 ^ k*0xD1B54A32D192ED03), fisher-yates over E/W cards in deck order, east first 13; seed 1",
                "solver": format!("bridge-solver {} par::solve_dd_table", solver),
                "k11": k11,
                "tables": tables,
            });
            writeln!(out.lock().unwrap(), "{rec}")?;
            let d = count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            if d % 50 == 0 {
                eprintln!(
                    "slam-bench truth: {d}/{} in {:.0} s",
                    todo.len(),
                    started.elapsed().as_secs_f64()
                );
            }
            Ok(())
        })
    })?;
    eprintln!(
        "slam-bench truth: {} cases in {:.1} s",
        todo.len(),
        started.elapsed().as_secs_f64()
    );
    Ok(())
}

// ---- score ------------------------------------------------------------------

/// What the provider sees of the case: my hand, partner's real hand (to grade), the level.
pub struct CaseView<'a> {
    /// The case id and whether South decides (for providers that count by case).
    pub id: &'a str,
    pub south: bool,
    pub me: &'a Facts,
    pub partner: &'a Facts,
    /// The clues about partner the provider may use (`CLUE_*` bits; `Level::clues`).
    pub clues: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    L0,
    L1,
    L2,
    L3,
    L4,
    /// L2 with the lengths read fully (`PartnerView::read_lengths`).
    L2R,
    /// L2 with his lengths known only to one either way (a grey shape), class reading.
    L2W,
    /// L2W read fully.
    L2WR,
    /// L4 read fully.
    L4R,
    /// L4 plus every A, K, Q and J placed (the relay level: grey about 0). Its odds are L4's.
    L5,
    /// Partner's whole hand known (docs/TRICK-COUNTER.md 7.1). Today's odds read it as L5
    /// (`clues` is L5's: no clue bit is left); only the trick counter reads the hand itself.
    /// Not in `Level::ALL`, so today's arms and the grey are unchanged.
    L6,
}

impl Level {
    pub const ALL: [Level; 10] = [
        Level::L0,
        Level::L1,
        Level::L2,
        Level::L3,
        Level::L4,
        Level::L2R,
        Level::L2W,
        Level::L2WR,
        Level::L4R,
        Level::L5,
    ];
    /// L1 the band; L2 + shape; L3 + controls (no input today); L4 + keycards and queen.
    pub fn clues(self) -> u8 {
        match self {
            Level::L0 => 0,
            Level::L1 => CLUE_BAND,
            Level::L2 => CLUE_BAND | CLUE_SHAPE,
            Level::L3 => CLUE_BAND | CLUE_SHAPE | CLUE_CONTROLS,
            Level::L4 => 31,
            Level::L2R => CLUE_BAND | CLUE_SHAPE | READ_LENGTHS,
            Level::L2W => CLUE_BAND | CLUE_SHAPE | WIDE_SHAPE,
            Level::L2WR => CLUE_BAND | CLUE_SHAPE | WIDE_SHAPE | READ_LENGTHS,
            Level::L4R => 31 | READ_LENGTHS,
            Level::L5 | Level::L6 => 31 | CLUE_RELAY,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Level::L0 => "L0",
            Level::L1 => "L1",
            Level::L2 => "L2",
            Level::L3 => "L3",
            Level::L4 => "L4",
            Level::L2R => "L2R",
            Level::L2W => "L2W",
            Level::L2WR => "L2WR",
            Level::L4R => "L4R",
            Level::L5 => "L5",
            Level::L6 => "L6",
        }
    }
}

/// An odds provider: per strain (C D H S NT), the distribution of declarer's tricks 0..=13,
/// or `None` where it has no estimate (docs/slam-bench/SCORER.md).
pub trait OddsProvider {
    fn tricks(&self, case: &CaseView, strain: usize) -> Option<[f64; 14]>;
    /// The distribution at a named level, for providers that read more than `case.clues`
    /// (the trick counter at L6). The default is `tricks`, so today's providers are untouched.
    fn tricks_for(&self, case: &CaseView, strain: usize, _level: Level) -> Option<[f64; 14]> {
        self.tricks(case, strain)
    }
}

/// Partner's ranges at a grey level (generic: L1 a 3-point HCP band; Rick 2026-12-15).
/// The clues about partner, as bits (Rick 2026-12-15): his 3-point HCP band, his exact
/// shape, his controls by suit (no input today), his keycards, the trump queen.
pub const CLUE_BAND: u8 = 1;
pub const CLUE_SHAPE: u8 = 2;
pub const CLUE_CONTROLS: u8 = 4;
pub const CLUE_KEYCARDS: u8 = 8;
pub const CLUE_QUEEN: u8 = 16;
/// Not clues but how the shape clue is given: his lengths one either way (a grey shape),
/// and read fully (`PartnerView::read_lengths`, Rick 2026-12-15).
pub const WIDE_SHAPE: u8 = 32;
pub const READ_LENGTHS: u8 = 64;
/// Every A, K, Q and J placed (the relay): a level of its own (`Level::L5`), not a Shapley
/// clue, and no odds input (`ranges_with` ignores it).
pub const CLUE_RELAY: u8 = 128;
pub const CLUES: [(&str, u8); 5] = [
    ("band", CLUE_BAND),
    ("shape", CLUE_SHAPE),
    ("controls", CLUE_CONTROLS),
    ("keycards", CLUE_KEYCARDS),
    ("queen", CLUE_QUEEN),
];

/// Partner's ranges given exactly the clues in `clues`, suit-indexed (`grey::HandRanges`):
/// the one source of the odds' input (`ranges_with`) and of the grey. His lengths are `len`
/// (his own, or perturbed ones); `hand`, his real hand, gives the controls and the relay's
/// placement of the honours (without it those clues add nothing). `trump` may be 4 (notrump):
/// then the keycard and queen clues add nothing.
pub fn hand_ranges_parts(
    clues: u8,
    hcp: i32,
    len: [i32; 4],
    keycards: i32,
    queen: bool,
    trump: usize,
    hand: Option<&Facts>,
) -> HandRanges {
    let mut r = HandRanges::open();
    r.dp = (0, 40);
    r.tp = [(0, 40); 4];
    let band = if clues & CLUE_BAND != 0 {
        let lo = hcp.clamp(0, 37) / 3 * 3;
        (lo, lo + 2)
    } else {
        (0, 37)
    };
    r.hcp = band;
    if clues & CLUE_SHAPE != 0 {
        let w = i32::from(clues & WIDE_SHAPE != 0);
        let lr = |l: i32| ((l - w).max(0), (l + w).min(13));
        for s in 0..4 {
            r.len[s] = lr(len[s]);
        }
        // His length points and shortness points as the ranges allow them.
        let lp = |l: i32| (l - 4).max(0);
        let lp_lo: i32 = r.len.iter().map(|x| lp(x.0)).sum();
        let lp_hi: i32 = r.len.iter().map(|x| lp(x.1)).sum();
        r.dp = (band.0 + lp_lo, band.1 + lp_hi);
        for t in 0..4 {
            let mut side = [(0, 0); 3];
            for (slot, s) in side.iter_mut().zip((0..4).filter(|&s| s != t)) {
                *slot = r.len[s];
            }
            let sp = slam::shortness_points_range(&side, r.len[t]);
            r.tp[t] = (band.0 + sp.0, band.1 + sp.1);
        }
    }
    if trump < 4 && clues & CLUE_KEYCARDS != 0 {
        r.honours.keycards = Some((trump, 1 << keycards.clamp(0, 5)));
    }
    if trump < 4 && clues & CLUE_QUEEN != 0 {
        let bit = 1u16 << (4 * trump + 2);
        if queen {
            r.honours.held |= bit;
        } else {
            r.honours.denied |= bit;
        }
    }
    if let Some(p) = hand {
        // Placement: bit 4 * suit + rank (A K Q J), held or denied by his real hand.
        let place = |r: &mut HandRanges, s: usize, rank: usize, value: u8| {
            let bit = 1u16 << (4 * s + rank);
            if p.has(s, value) {
                r.honours.held |= bit;
            } else {
                r.honours.denied |= bit;
            }
        };
        for s in 0..4 {
            if clues & CLUE_CONTROLS != 0 {
                place(&mut r, s, 0, 14);
                place(&mut r, s, 1, 13);
            }
            if clues & CLUE_RELAY != 0 {
                for (rank, value) in [(0, 14), (1, 13), (2, 12), (3, 11)] {
                    place(&mut r, s, rank, value);
                }
            }
        }
    }
    r
}

/// Partner's real hand at a level, suit-indexed (the grey's input).
pub fn hand_ranges_with(clues: u8, partner: &Facts, trump: usize) -> HandRanges {
    hand_ranges_parts(
        clues,
        partner.hcp,
        partner.len,
        if trump < 4 {
            partner.keycards(Some(trump))
        } else {
            0
        },
        trump < 4 && partner.has(trump, 12),
        trump,
        Some(partner),
    )
}

/// Partner's ranges given exactly the clues in `clues` (the odds' input), from the same
/// suit-indexed ranges as the grey.
pub fn ranges_with(
    clues: u8,
    hcp: i32,
    len: [i32; 4],
    keycards: i32,
    queen: bool,
    trump: usize,
) -> PartnerRanges {
    let h = hand_ranges_parts(clues, hcp, len, keycards, queen, trump, None);
    PartnerRanges::from_hand(&h, trump, clues & READ_LENGTHS != 0)
}

pub fn ranges_for(clues: u8, partner: &Facts, trump: usize) -> PartnerRanges {
    ranges_with(
        clues,
        partner.hcp,
        partner.len,
        partner.keycards(Some(trump)),
        partner.has(trump, 12),
        trump,
    )
}

/// Today's Layer 1 (`slam::odds_from`) read as a distribution (`menu::lumped`).
pub struct TodayOdds;

impl OddsProvider for TodayOdds {
    fn tricks(&self, case: &CaseView, strain: usize) -> Option<[f64; 14]> {
        if strain == menu::NOTRUMP {
            return None;
        }
        let r = ranges_for(case.clues, case.partner, strain);
        let (o, _) = slam::odds_from(case.me, strain, &r)?;
        Some(menu::lumped(o.p11, o.p12, o.p13))
    }
}

/// The truth itself, through the provider interface (a self-check: regret 0).
pub struct TruthOdds<'a>(pub &'a [[f64; 14]; 5]);

impl OddsProvider for TruthOdds<'_> {
    fn tricks(&self, _case: &CaseView, strain: usize) -> Option<[f64; 14]> {
        Some(self.0[strain])
    }
}

/// Today's Layer 2 (`slam::worth`, keycards taken as known, c = 0): six when the chance of
/// twelve reaches the break-even, seven when thirteen does too; else game.
fn today_worth(dist: &[f64; 14], strain: usize, sc: Scoring) -> i32 {
    if strain == menu::NOTRUMP {
        return menu::game_level(strain);
    }
    let minor = strain < 2;
    let ctx = slam::Ctx {
        minor,
        vul: sc.vul(),
        imps: sc.imps(),
    };
    let none = [slam::Missing::default(); 3];
    let yes = |level: i32, p: f64| {
        let st = slam::stakes(level, minor, sc.vul(), sc.imps());
        slam::worth(level, st, ctx, 0.0, p, p, &none, true) == slam::Worth::Yes
    };
    let (p12, p13) = (menu::at_least(dist, 12), menu::at_least(dist, 13));
    if yes(6, p12) {
        if yes(7, p13) {
            7
        } else {
            6
        }
    } else {
        menu::game_level(strain)
    }
}

/// The fixed declarer of a strain (Rick 2026-12-15): the longer trump hand (ties: more HCP,
/// then North); in notrump the stronger hand (ties: North). 0 North, 2 South.
fn declarer(n: &Facts, s: &Facts, strain: usize) -> usize {
    let key = |f: &Facts| {
        if strain == menu::NOTRUMP {
            (f.hcp, 0)
        } else {
            (f.len[strain], f.hcp)
        }
    };
    if key(s) > key(n) {
        2
    } else {
        0
    }
}

/// The regret of an arm's choice from today's odds, given exactly `clues`.
fn regret_with(
    me: &Facts,
    partner: &Facts,
    clues: u8,
    st: usize,
    truth: &[f64; 14],
) -> [[f64; 3]; 2] {
    let view = CaseView {
        id: "",
        south: false,
        me,
        partner,
        clues,
    };
    match TodayOdds.tricks(&view, st) {
        Some(d) => [
            Scoring::ALL.map(|s| menu::regret(truth, st, today_worth(&d, st, s), s)),
            Scoring::ALL.map(|s| menu::regret(truth, st, menu::best(&d, st, s).0, s)),
        ],
        None => {
            let r = Scoring::ALL.map(|s| menu::regret(truth, st, menu::game_level(st), s));
            [r, r]
        }
    }
}

/// Shapley values of the five clues: per arm (A0, A1), per scoring, per clue, the average
/// over the orders in which clues arrive of the drop in regret it brings.
fn shapley(me: &Facts, partner: &Facts, st: usize, truth: &[f64; 14]) -> Value {
    let r: Vec<[[f64; 3]; 2]> = (0u8..32)
        .map(|m| regret_with(me, partner, m, st, truth))
        .collect();
    let fact = [1.0, 1.0, 2.0, 6.0, 24.0, 120.0];
    let mut phi = [[[0.0; 5]; 3]; 2];
    for (ci, &(_, bit)) in CLUES.iter().enumerate() {
        for m in 0u8..32 {
            if m & bit != 0 {
                continue;
            }
            let k = m.count_ones() as usize;
            let w = fact[k] * fact[5 - k - 1] / fact[5];
            for arm in 0..2 {
                for sc in 0..3 {
                    phi[arm][sc][ci] +=
                        w * (r[m as usize][arm][sc] - r[(m | bit) as usize][arm][sc]);
                }
            }
        }
    }
    json!({"A0": phi[0], "A1": phi[1], "empty": [r[0][0], r[0][1]], "full": [r[31][0], r[31][1]],
           "clues": CLUES.iter().map(|c| c.0).collect::<Vec<_>>()})
}

/// How today's P(12) and P(13) move when one input about partner moves, at L4 (no truth).
fn function_sensitivity(me: &Facts, partner: &Facts, st: usize) -> Value {
    let base_len = partner.len;
    let kc = partner.keycards(Some(st));
    let q = partner.has(st, 12);
    let at = |hcp: i32, len: [i32; 4], q: bool| {
        slam::odds_from(me, st, &ranges_with(31, hcp, len, kc, q, st)).map(|(o, _)| (o.p12, o.p13))
    };
    let Some(base) = at(partner.hcp, base_len, q) else {
        return Value::Null;
    };
    let side: Vec<usize> = (0..4).filter(|&s| s != st).collect();
    let longest = *side.iter().max_by_key(|&&s| base_len[s]).unwrap();
    let shortest = *side.iter().min_by_key(|&&s| base_len[s]).unwrap();
    let mut out = serde_json::Map::new();
    let mut put = |name: &str, v: Option<(f64, f64)>| {
        if let Some((a, b)) = v {
            out.insert(name.into(), json!([a - base.0, b - base.1]));
        }
    };
    // His HCP band one point up or down (with his points).
    let shifted = |d: i32| {
        let mut r = ranges_with(31, partner.hcp, base_len, kc, q, st);
        for x in [&mut r.hcp, &mut r.dp, &mut r.tp] {
            *x = ((x.0 + d).max(0), (x.1 + d).max(0));
        }
        slam::odds_from(me, st, &r).map(|(o, _)| (o.p12, o.p13))
    };
    put("hcp+1", shifted(1));
    put("hcp-1", shifted(-1));
    put("queen", at(partner.hcp, base_len, !q));
    // A card moved between his longest and shortest side suits: shortness one step.
    if base_len[longest] > base_len[shortest] + 1 {
        let mut l = base_len;
        l[longest] -= 1;
        l[shortest] += 1;
        put("short-", at(partner.hcp, l, q));
    }
    if base_len[shortest] > 0 {
        let mut l = base_len;
        l[longest] += 1;
        l[shortest] -= 1;
        put("short+", at(partner.hcp, l, q));
    }
    for (name, d) in [("trump+1", 1), ("trump-1", -1)] {
        let mut l = base_len;
        l[st] += d;
        l[if d > 0 { longest } else { shortest }] -= d;
        if l.iter().all(|&x| (0..=13).contains(&x)) {
            put(name, at(partner.hcp, l, q));
        }
    }
    json!({"base": [base.0, base.1], "delta": out})
}

/// The strains scored for a pair: every suit with an 8+ fit, and notrump.
fn strains_of(north: &Facts, south: &Facts) -> Vec<usize> {
    (0..4)
        .filter(|&s| north.len[s] + south.len[s] >= 8)
        .chain([menu::NOTRUMP])
        .collect()
}

/// The slam threshold the grey's slam-entry decision uses (the benchmark's role-count 33).
const GREY_SLAM_THRESHOLD: i32 = 33;

/// The grey of one pair at every level, per (me, strain): `{"L0": {"whole", "shape",
/// "honours", "cards", "slam", "grand"}, ...}`. The baseline is computed once per hand seen.
fn grey_of_case(north: &Facts, south: &Facts) -> BTreeMap<(&'static str, usize), Value> {
    let mut out = BTreeMap::new();
    for (me_name, me, partner) in [("N", north, south), ("S", south, north)] {
        let view = grey::View::seat(me);
        let base = grey::baseline(&view);
        // The whole-hand grey does not depend on the strain unless a clue names the trump.
        let mut cache: BTreeMap<u8, Option<grey::Grey>> = BTreeMap::new();
        for st in strains_of(north, south) {
            let mut levels = serde_json::Map::new();
            for lv in Level::ALL {
                let clues = lv.clues();
                let hr = hand_ranges_with(clues, partner, st);
                let whole = if clues & (CLUE_KEYCARDS | CLUE_QUEEN) == 0 {
                    cache
                        .entry(clues)
                        .or_insert_with(|| grey::grey(&view, &base, &hr))
                        .clone()
                } else {
                    grey::grey(&view, &base, &hr)
                };
                let slam_g = grey::grey_q(
                    me,
                    &hr,
                    grey::Decision::SlamEntry {
                        strain: st,
                        threshold: GREY_SLAM_THRESHOLD,
                    },
                );
                let grand = if st < 4 {
                    grey::grey_q(me, &hr, grey::Decision::Grand { trump: st })
                } else {
                    None
                };
                levels.insert(
                    lv.name().to_string(),
                    json!({
                        "whole": whole.as_ref().map(|g| g.grey),
                        "shape": whole.as_ref().map(|g| g.shape),
                        "honours": whole.as_ref().map(|g| g.honours),
                        "cards": whole.as_ref().map(|g| g.cards),
                        "slam": slam_g.map(|d| d.grey),
                        "grand": grand.map(|d| d.grey),
                    }),
                );
            }
            out.insert((me_name, st), Value::Object(levels));
        }
    }
    out
}

fn score(a: ScoreArgs) -> Result<()> {
    let mut cases = read_jsonl(&a.dir.join("cases.jsonl"))?;
    if let Some(p) = &a.ids {
        let keep: HashSet<String> = fs::read_to_string(p)?
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        cases.retain(|c| c["id"].as_str().is_some_and(|i| keep.contains(i)));
    }
    if let Some(n) = a.limit {
        cases.truncate(n);
    }
    let truths = read_jsonl(&a.dir.join("truth.jsonl"))?;
    let manifest: Value = serde_json::from_str(&fs::read_to_string(a.dir.join("manifest.json"))?)?;
    let cw: Vec<f64> = manifest["cell_weight"]
        .as_array()
        .map(|v| v.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect())
        .unwrap_or_default();
    // External entrants: (id, strain, me) -> [(arm, dist, worth)]. A row without a `dist`
    // has no estimate (plays game); `"decision": "worth"` plays today's `worth` on it.
    type Ext = (String, Option<[f64; 14]>, bool);
    let mut ext: BTreeMap<(String, String, String), Vec<Ext>> = BTreeMap::new();
    for path in &a.external {
        for v in read_jsonl(path)? {
            let dist = v["dist"].as_array().map(|arr| {
                let mut d = [0.0; 14];
                for (i, x) in arr.iter().enumerate().take(14) {
                    d[i] = x.as_f64().unwrap_or(0.0);
                }
                let total: f64 = d.iter().sum();
                if total > 0.0 {
                    d.iter_mut().for_each(|x| *x /= total);
                }
                d
            });
            let worth = v["decision"].as_str() == Some("worth");
            let key = |me: &str| {
                (
                    v["id"].as_str().unwrap_or("").to_string(),
                    v["strain"].as_str().unwrap_or("").to_string(),
                    me.to_string(),
                )
            };
            let arm = v["arm"].as_str().unwrap_or("external").to_string();
            let mes: Vec<&str> = match v["me"].as_str() {
                Some(m) => vec![m],
                None => vec!["N", "S"],
            };
            for m in mes {
                ext.entry(key(m))
                    .or_default()
                    .push((arm.clone(), dist, worth));
            }
        }
    }
    // A robot's final contracts by case.
    let mut bids: BTreeMap<String, Option<Contract>> = BTreeMap::new();
    if let Some(path) = &a.contracts {
        for v in read_jsonl(path)? {
            let level = v["level"].as_i64().unwrap_or(0) as i32;
            let st = STRAIN_NAMES
                .iter()
                .position(|n| Some(*n) == v["strain"].as_str());
            let d = match v["declarer"].as_str() {
                Some("S") => 2,
                _ => 0,
            };
            bids.insert(
                v["id"].as_str().unwrap_or("").to_string(),
                match (level, st) {
                    (1..=7, Some(st)) => Some((level, st, d)),
                    _ => None,
                },
            );
        }
    }
    // The bid summary: per scoring, weight of cases where it bids a slam and where the
    // truth's best (primary strain's menu) is one, and both.
    let mut bidstat = [[0.0f64; 4]; 3]; // [scoring][both, bid only, truth only, neither]
    let mut bid_grand = [[0.0f64; 2]; 3]; // [scoring][bids 7, truth best 7]
    let mut bid_primary = (0.0f64, 0.0f64); // weight bidding in the primary strain, total
    let mut bid_cases = 0usize;
    let by_id: BTreeMap<&str, &Value> = truths
        .iter()
        .filter_map(|t| Some((t["id"].as_str()?, t)))
        .collect();
    // The grey of every decision (rayon over cases), when asked.
    let mut greys: BTreeMap<String, BTreeMap<(&'static str, usize), Value>> = BTreeMap::new();
    if a.grey {
        let pool = pool(a.threads)?;
        let list: Vec<(String, Facts, Facts)> = cases
            .iter()
            .filter_map(|c| {
                let id = c["id"].as_str()?;
                by_id.get(id)?;
                let n = hand(c["north"].as_str()?).ok()?;
                let s = hand(c["south"].as_str()?).ok()?;
                Some((id.to_string(), Facts::new(&n), Facts::new(&s)))
            })
            .collect();
        let done: Vec<(String, BTreeMap<(&'static str, usize), Value>)> = pool.install(|| {
            list.par_iter()
                .map(|(id, n, s)| (id.clone(), grey_of_case(n, s)))
                .collect()
        });
        greys.extend(done);
    }
    // The trick counter's counts for every case, made up front in parallel.
    let counter_modes: Vec<tricks::Mode> = a
        .counter
        .iter()
        .filter_map(|m| tricks::Mode::parse(m))
        .collect();
    let counter_levels: Vec<Level> = a
        .counter_levels
        .iter()
        .filter_map(|l| Level::parse(l))
        .collect();
    let mut counter_odds: Vec<counter::CounterOdds> = Vec::new();
    let mut counter_cases: std::sync::Arc<BTreeMap<String, counter::CaseCounter>> =
        std::sync::Arc::new(BTreeMap::new());
    if !counter_modes.is_empty() || a.counter_per_layout {
        let cfg = counter::CounterCfg {
            modes: counter_modes.clone(),
            levels: if counter_modes.is_empty() {
                vec![]
            } else {
                counter_levels.clone()
            },
            samples: a.counter_samples,
            seed: a.counter_seed,
            table: a.counter_table,
            formula: tricks::Formula::parse(&a.counter_formula)
                .ok_or("--counter-formula: race, quick, sum, complement or min")?,
            per_layout: a.counter_per_layout,
            plan: a.counter_plan.clone(),
            worst_min: a.counter_worst_min,
            worst_all: a.counter_worst_all,
            layouts: match &a.counter_layouts {
                Some(p) => Some(std::sync::Arc::new(counter::read_layouts(p)?)),
                None => None,
            },
        };
        let pl = pool(a.threads)?;
        let started = std::time::Instant::now();
        let ndone = std::sync::atomic::AtomicUsize::new(0);
        let total = cases.len();
        let done: Vec<(String, counter::CaseCounter)> = pl.install(|| {
            cases
                .par_iter()
                .filter_map(|c| {
                    let id = c["id"].as_str()?;
                    let t = by_id.get(id)?;
                    let tables: Vec<[[u8; 5]; 4]> = t["tables"]
                        .as_array()?
                        .iter()
                        .filter_map(|x| x.as_str().and_then(hex_tricks))
                        .collect();
                    if tables.is_empty() {
                        return None;
                    }
                    let n = Facts::new(&hand(c["north"].as_str()?).ok()?);
                    let s = Facts::new(&hand(c["south"].as_str()?).ok()?);
                    Some((c, tables, n, s))
                })
                .map_init(
                    || tricks::SuitOracle::new(cfg.table),
                    |o, (c, tables, n, s)| {
                        let r = counter::run_case(&cfg, o, c, &n, &s, &tables);
                        let d = ndone.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                        if d % 500 == 0 {
                            eprintln!(
                                "slam-bench counter: {d}/{total} in {:.0} s",
                                started.elapsed().as_secs_f64()
                            );
                        }
                        (c["id"].as_str().unwrap_or("").to_string(), r)
                    },
                )
                .collect()
        });
        eprintln!(
            "slam-bench counter: {} cases in {:.1} s",
            done.len(),
            started.elapsed().as_secs_f64()
        );
        counter_cases = std::sync::Arc::new(done.into_iter().collect());
        for &mode in &counter_modes {
            counter_odds.push(counter::CounterOdds {
                mode,
                cases: counter_cases.clone(),
            });
        }
    }
    let mut plan_acc: BTreeMap<(usize, usize), [f64; 13]> = BTreeMap::new();
    let mut worst_out = match &a.counter_worst {
        Some(p) => Some(fs::File::create(p)?),
        None => None,
    };
    let out_path = a.out.unwrap_or_else(|| a.dir.join("scores.jsonl"));
    let mut out = fs::File::create(&out_path)?;
    // Summary: weighted regret by arm and scoring, primary strain, capped weights.
    let mut sum: BTreeMap<String, [f64; 3]> = BTreeMap::new();
    let mut wsum = 0.0;
    let mut rows = 0usize;
    for c in &cases {
        let id = c["id"].as_str().unwrap_or("");
        let Some(t) = by_id.get(id) else { continue };
        let tables: Vec<[[u8; 5]; 4]> = t["tables"]
            .as_array()
            .map(|v| {
                v.iter()
                    .filter_map(|x| x.as_str().and_then(hex_tricks))
                    .collect()
            })
            .unwrap_or_default();
        let n = tables.len();
        if n == 0 {
            continue;
        }
        let north = Facts::new(&hand(c["north"].as_str().unwrap_or(""))?);
        let south = Facts::new(&hand(c["south"].as_str().unwrap_or(""))?);
        let k11 = t["k11"].as_u64().unwrap_or(0) as f64;
        let p11 = (k11 + 1.0) / (n as f64 + 2.0);
        let cell = c["cell"].as_u64().unwrap_or(0) as usize;
        let w_cell = cw.get(cell).copied().unwrap_or(1.0);
        let w_sel = 1.0 / p11;
        let w_cap = w_sel.min(a.cap);
        // Truth per strain: the fixed declarer's distribution, and the better declarer's.
        let mut fixed = [[0.0; 14]; 5];
        let mut better = [[0.0; 14]; 5];
        for (si, row) in fixed.iter_mut().enumerate() {
            let d = declarer(&north, &south, si);
            for tb in &tables {
                row[tb[d][si] as usize] += 1.0 / n as f64;
                let b = tb[0][si].max(tb[2][si]);
                better[si][b as usize] += 1.0 / n as f64;
            }
        }
        let pf = features(&north, &south);
        let primary = pf.suit.unwrap_or(menu::NOTRUMP);
        // Strains decided: every suit with an 8+ fit, and notrump.
        let strains = strains_of(&north, &south);
        for (me_name, me, partner) in [("N", &north, &south), ("S", &south, &north)] {
            for &st in &strains {
                let truth = &fixed[st];
                let mut arms = serde_json::Map::new();
                let mut add = |name: String, regs: [f64; 3], extra: Value| {
                    arms.insert(name, json!({"regret": regs, "info": extra}));
                };
                let sc = Scoring::ALL;
                // Self-check 1: the best of the menu under the truth.
                let r_best = sc.map(|s| menu::regret(truth, st, menu::best(truth, st, s).0, s));
                add("check_best".into(), r_best, Value::Null);
                // W: today's worth fed the true chances.
                let r_w = sc.map(|s| menu::regret(truth, st, today_worth(truth, st, s), s));
                add("W".into(), r_w, Value::Null);
                // Better declarer, for the side figure: regret of the fixed-declarer best.
                let r_bd = sc.map(|s| menu::regret(&better[st], st, menu::best(truth, st, s).0, s));
                add("fixed_vs_better".into(), r_bd, Value::Null);
                if let Some(list) = ext.get(&(
                    id.to_string(),
                    STRAIN_NAMES[st].to_string(),
                    me_name.to_string(),
                )) {
                    for (arm, d, worth) in list {
                        let (r, info) = match d {
                            Some(d) => (
                                sc.map(|s| {
                                    let l = if *worth {
                                        today_worth(d, st, s)
                                    } else {
                                        menu::best(d, st, s).0
                                    };
                                    menu::regret(truth, st, l, s)
                                }),
                                json!({"p11": menu::at_least(d, 11), "p12": menu::at_least(d, 12),
                                       "p13": menu::at_least(d, 13)}),
                            ),
                            None => (
                                sc.map(|s| menu::regret(truth, st, menu::game_level(st), s)),
                                Value::Null,
                            ),
                        };
                        add(arm.clone(), r, info);
                    }
                }
                for lv in Level::ALL {
                    let view = CaseView {
                        id,
                        south: me_name == "S",
                        me,
                        partner,
                        clues: lv.clues(),
                    };
                    // Self-check 2: the truth through the provider interface and the menu.
                    if lv == Level::L0 {
                        let tp = TruthOdds(&fixed);
                        let d = tp.tricks(&view, st).unwrap();
                        let r = sc.map(|s| menu::regret(truth, st, menu::best(&d, st, s).0, s));
                        add("check_provider".into(), r, Value::Null);
                    }
                    let est = TodayOdds.tricks(&view, st);
                    let (r0, r1, info) = match est {
                        Some(d) => (
                            sc.map(|s| menu::regret(truth, st, today_worth(&d, st, s), s)),
                            sc.map(|s| menu::regret(truth, st, menu::best(&d, st, s).0, s)),
                            json!({"p11": menu::at_least(&d, 11), "p12": menu::at_least(&d, 12),
                                   "p13": menu::at_least(&d, 13)}),
                        ),
                        None => {
                            let g = menu::game_level(st);
                            let r = sc.map(|s| menu::regret(truth, st, g, s));
                            (r, r, Value::Null)
                        }
                    };
                    add(format!("A0.{}", lv.name()), r0, info.clone());
                    add(format!("A1.{}", lv.name()), r1, Value::Null);
                }
                let is_primary = st == primary;
                // The trick counter's arms: the menu's best under its distribution.
                for odds in &counter_odds {
                    for &level in &counter_levels {
                        let view = CaseView {
                            id,
                            south: me_name == "S",
                            me,
                            partner,
                            clues: level.clues(),
                        };
                        let name = format!("T.{}.{}", level.name(), odds.mode.name());
                        match odds.tricks_for(&view, st, level) {
                            Some(d) => add(
                                name.clone(),
                                sc.map(|s| menu::regret(truth, st, menu::best(&d, st, s).0, s)),
                                json!({"p11": menu::at_least(&d, 11), "p12": menu::at_least(&d, 12),
                                       "p13": menu::at_least(&d, 13)}),
                            ),
                            None => add(
                                name.clone(),
                                sc.map(|s| menu::regret(truth, st, menu::game_level(st), s)),
                                Value::Null,
                            ),
                        }
                        // The strain choice (a separate arm, Rick 2026-12-16): at L6 the
                        // counter's layouts are paired across strains.
                        if is_primary && level == Level::L6 {
                            if let Some(smp) = odds.samples(id, false, level, st) {
                                if let Some(ch) =
                                    counter::strain_choice(smp, &tables, &north, &south, primary)
                                {
                                    let info = json!({"chosen": ch.chosen.map(|(l, s2)| format!("{l}{}", STRAIN_NAMES[s2]))});
                                    add(format!("{name}.X"), ch.x, info.clone());
                                    add(format!("{name}.P"), ch.p, info);
                                }
                            }
                        }
                    }
                }
                // The plan on the truth's own layouts (T.L6x): the plan's distribution, and
                // its error against the same layouts' tables.
                let mut plan_error = Value::Null;
                if let Some(pe) = counter_cases.get(id).and_then(|c| c.layout[st].as_ref()) {
                    add(
                        "T.L6x".into(),
                        sc.map(|s| menu::regret(truth, st, menu::best(&pe.dist, st, s).0, s)),
                        json!({"p12": menu::at_least(&pe.dist, 12), "p13": menu::at_least(&pe.dist, 13)}),
                    );
                    let nn = pe.n.max(1) as f64;
                    plan_error = json!({"n": pe.n, "exact": pe.exact as f64 / nn,
                        "bias": pe.bias / nn, "abs": pe.abs / nn, "hist": pe.hist});
                    if me_name == "N" {
                        let w = w_cell * w_cap;
                        for half in [0, 1 + counter::case_half(id)] {
                            let e = plan_acc.entry((st, half)).or_insert([0.0; 13]);
                            e[0] += w;
                            e[1] += w * pe.exact as f64 / nn;
                            e[2] += w * pe.bias / nn;
                            e[3] += w * pe.abs / nn;
                            for (k, h) in pe.hist.iter().enumerate() {
                                e[4 + k] += w * f64::from(*h) / nn;
                            }
                        }
                        if let Some(f) = worst_out.as_mut() {
                            for (ab, i, plan, tr, parts) in &pe.worst {
                                writeln!(
                                    f,
                                    "{}",
                                    json!({"id": id, "strain": STRAIN_NAMES[st], "layout": i,
                                           "abs": ab, "plan": plan, "truth": tr, "parts": parts,
                                           "w": w})
                                )?;
                            }
                        }
                    }
                }
                if is_primary {
                    if let Some(c) = bids.get(id) {
                        let b = bid_score(&tables, &north, &south, primary, *c);
                        let info = json!({
                            "contract": c.map(|(l, s2, d)| format!("{l}{}{}", STRAIN_NAMES[s2], ["N", "", "S"][d])),
                            "best_p": b.best_p,
                            "best_x": b.best_x.map(|(l, s2)| format!("{l}{}", STRAIN_NAMES[s2])),
                        });
                        add(format!("{}.P", a.contracts_arm), b.p, info.clone());
                        add(format!("{}.X", a.contracts_arm), b.x, info);
                        // The summary counts a case once (the two decision makers share it).
                        if me_name == "N" {
                            let w = w_cell * w_cap;
                            let slam = c.is_some_and(|c| c.0 >= 6);
                            let grand = c.is_some_and(|c| c.0 == 7);
                            for i in 0..3 {
                                let ts = b.best_p[i] >= 6;
                                bidstat[i][match (slam, ts) {
                                    (true, true) => 0,
                                    (true, false) => 1,
                                    (false, true) => 2,
                                    _ => 3,
                                }] += w;
                                bid_grand[i][0] += w * f64::from(u8::from(grand));
                                bid_grand[i][1] += w * f64::from(u8::from(b.best_p[i] == 7));
                            }
                            bid_primary.0 +=
                                w * f64::from(u8::from(c.is_some_and(|c| c.1 == primary)));
                            bid_primary.1 += w;
                            bid_cases += 1;
                        }
                    }
                }
                if is_primary {
                    let w = 0.5 * w_cell * w_cap;
                    wsum += w;
                    for (name, v) in &arms {
                        let r = &v["regret"];
                        let e = sum.entry(name.clone()).or_insert([0.0; 3]);
                        for i in 0..3 {
                            e[i] += w * r[i].as_f64().unwrap_or(0.0);
                        }
                    }
                }
                let sens = if a.sensitivity && st < 4 {
                    json!({"shapley": shapley(me, partner, st, truth),
                           "function": function_sensitivity(me, partner, st)})
                } else {
                    Value::Null
                };
                let row = json!({
                    "sensitivity": sens,
                    "grey": greys.get(id).and_then(|m| m.get(&(me_name, st))).cloned()
                        .unwrap_or(Value::Null),
                    "plan_error": plan_error,
                    "id": id, "me": me_name, "strain": STRAIN_NAMES[st], "primary": is_primary,
                    "cell": cell, "w_cell": w_cell, "w_sel": w_sel, "n": n,
                    "truth": {"p11": menu::at_least(truth, 11), "p12": menu::at_least(truth, 12),
                              "p13": menu::at_least(truth, 13),
                              "best": sc.map(|s| menu::best(truth, st, s).0)},
                    "arms": arms,
                });
                writeln!(out, "{row}")?;
                rows += 1;
            }
        }
    }
    println!(
        "slam-bench score ({SCORER_VERSION}): {rows} decisions; primary strain, weights cell x min(1/P11, {}), IMPs a board (MP: fraction)",
        a.cap
    );
    println!("{:<18} {:>8} {:>8} {:>8}", "arm", "imp_nv", "imp_vul", "mp");
    for (name, v) in &sum {
        println!(
            "{:<18} {:>8.3} {:>8.3} {:>8.4}",
            name,
            v[0] / wsum.max(1e-12),
            v[1] / wsum.max(1e-12),
            v[2] / wsum.max(1e-12)
        );
    }
    if !plan_acc.is_empty() {
        println!("\nplan error on the truth's own layouts (T.L6x, dd; weights cell x min(1/P11, {}); plan minus truth tricks)", a.cap);
        println!(
            "{:<8} {:>8} {:>8} {:>8}   share at -4 -3 -2 -1 0 +1 +2 +3 +4 (percent); halves by the case number's parity",
            "st", "exact", "bias", "abs"
        );
        for ((st, half), e) in &plan_acc {
            let w = e[0].max(1e-12);
            let h: Vec<String> = (0..9)
                .map(|k| format!("{:.0}", 100.0 * e[4 + k] / w))
                .collect();
            let name = format!("{}{}", STRAIN_NAMES[*st], ["", "/even", "/odd"][*half]);
            println!(
                "{:<8} {:>7.1}% {:>8.2} {:>8.2}   {}",
                name,
                100.0 * e[1] / w,
                e[2] / w,
                e[3] / w,
                h.join(" ")
            );
        }
    }
    if bid_cases > 0 {
        let tot = bid_primary.1.max(1e-12);
        println!(
            "\n{} slams, {bid_cases} cases (weights cell x min(1/P11, {}); the truth's best is the primary strain's menu best); bids in the primary strain {:.1}%",
            a.contracts_arm,
            a.cap,
            100.0 * bid_primary.0 / tot
        );
        println!(
            "{:<8} {:>8} {:>10} {:>10} {:>8} {:>10} {:>10} {:>10}",
            "scoring", "bid 6+", "truth 6+", "both", "false", "missed", "bid 7", "truth 7"
        );
        for (i, sc) in Scoring::ALL.into_iter().enumerate() {
            let b = bidstat[i];
            println!(
                "{:<8} {:>7.1}% {:>9.1}% {:>9.1}% {:>7.1}% {:>9.1}% {:>9.1}% {:>9.1}%",
                sc.name(),
                100.0 * (b[0] + b[1]) / tot,
                100.0 * (b[0] + b[2]) / tot,
                100.0 * b[0] / tot,
                100.0 * b[1] / tot,
                100.0 * b[2] / tot,
                100.0 * bid_grand[i][0] / tot,
                100.0 * bid_grand[i][1] / tot
            );
        }
    }
    eprintln!("rows in {}", out_path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shuffles_are_reproducible_and_keep_the_cards() {
        let n = Hand::from_pbn("AKQ52.KQ5.A83.72").unwrap();
        let s = Hand::from_pbn("J43.AJ7.KQ54.AK3").unwrap();
        let cards = ew_cards(&n, &s);
        assert_eq!(cards.len(), 26);
        let (e1, w1) = reshuffle(&cards, shuffle_seed("x", 1, 0));
        let (e2, w2) = reshuffle(&cards, shuffle_seed("x", 1, 0));
        assert_eq!(e1.to_pbn(), e2.to_pbn());
        assert_eq!(w1.to_pbn(), w2.to_pbn());
        assert_eq!(e1.len() + w1.len(), 26);
        let (e3, _) = reshuffle(&cards, shuffle_seed("x", 1, 1));
        assert_ne!(e1.to_pbn(), e3.to_pbn());
    }

    #[test]
    fn features_match_the_count() {
        // N AKT6543.A7.6.KQ5, S Q98.K93.KQT94.94: spades 10-card fit, N long.
        let n = Facts::new(&Hand::from_pbn("AKT6543.A7.6.KQ5").unwrap());
        let s = Facts::new(&Hand::from_pbn("Q98.K93.KQT94.94").unwrap());
        let f = features(&n, &s);
        assert_eq!(f.hcp, 26);
        assert_eq!(f.suit, Some(3));
        assert_eq!(f.fit, 10);
        // N declares: 16 HCP + 3 length; S supports: 10 HCP + 1 (doubleton club).
        assert_eq!(f.role, 16 + 3 + 10 + 1);
        assert_eq!(f.controls, 2 * 2 + 4);
        assert_eq!(f.kcmiss, 5 - (2 + 1));
        assert!(f.cell < CELLS);
    }

    #[test]
    fn hex_tables_round_trip() {
        let t = bridge_types::DdTable::from_fn(|d, s| {
            (DECLARERS.iter().position(|&x| x == d).unwrap() * 3
                + STRAINS.iter().position(|&x| x == s).unwrap()) as u8
        });
        let h = table_hex(&t);
        let back = hex_tricks(&h).unwrap();
        assert_eq!(back[2][4], 2 * 3 + 4);
    }

    /// The odds' ranges as they were before the grey (`HandRanges` did not exist): the oracle.
    fn old_ranges_with(
        clues: u8,
        hcp: i32,
        len: [i32; 4],
        keycards: i32,
        queen: bool,
        trump: usize,
    ) -> PartnerRanges {
        let mut r = PartnerRanges {
            len: (0, 13),
            side: [(0, 13); 3],
            hcp: (0, 37),
            dp: (0, 40),
            tp: (0, 40),
            q: None,
            keycards: 0b11_1111,
            read_lengths: clues & READ_LENGTHS != 0,
        };
        let band = if clues & CLUE_BAND != 0 {
            let lo = hcp.clamp(0, 37) / 3 * 3;
            (lo, lo + 2)
        } else {
            (0, 37)
        };
        r.hcp = band;
        if clues & CLUE_SHAPE != 0 {
            let w = i32::from(clues & WIDE_SHAPE != 0);
            let lr = |l: i32| ((l - w).max(0), (l + w).min(13));
            r.len = lr(len[trump]);
            let mut side = [(0, 0); 3];
            for (slot, s) in side.iter_mut().zip((0..4).filter(|&s| s != trump)) {
                *slot = lr(len[s]);
            }
            r.side = side;
            let lp = |l: i32| (l - 4).max(0);
            let lp_lo: i32 = (0..4).map(|s| lp(lr(len[s]).0)).sum();
            let lp_hi: i32 = (0..4).map(|s| lp(lr(len[s]).1)).sum();
            let sp = slam::shortness_points_range(&side, r.len);
            r.dp = (band.0 + lp_lo, band.1 + lp_hi);
            r.tp = (band.0 + sp.0, band.1 + sp.1);
        }
        if clues & CLUE_KEYCARDS != 0 {
            r.keycards = 1 << keycards.clamp(0, 5);
        }
        if clues & CLUE_QUEEN != 0 {
            r.q = Some(queen);
        }
        r
    }

    /// Seeded N/S pairs from a shuffled deck.
    fn pairs(n: usize) -> Vec<(Facts, Facts)> {
        let mut rng = SplitMix(0x5EED);
        (0..n)
            .map(|_| {
                let mut v = deck();
                for i in (1..v.len()).rev() {
                    let j = rng.below(i + 1);
                    v.swap(i, j);
                }
                (
                    Facts::new(&Hand::from_cards(v[..13].to_vec())),
                    Facts::new(&Hand::from_cards(v[13..26].to_vec())),
                )
            })
            .collect()
    }

    #[test]
    fn ranges_with_through_hand_ranges_is_identity() {
        for (n, s) in pairs(200) {
            for p in [&n, &s] {
                for clues in 0u8..128 {
                    for trump in 0..4 {
                        let kc = p.keycards(Some(trump));
                        let q = p.has(trump, 12);
                        let new = ranges_with(clues, p.hcp, p.len, kc, q, trump);
                        let old = old_ranges_with(clues, p.hcp, p.len, kc, q, trump);
                        assert_eq!(format!("{new:?}"), format!("{old:?}"), "clues {clues}");
                    }
                }
            }
        }
    }

    #[test]
    fn grey_ladder_falls() {
        // The whole grey never rises along L0 >= L1 >= L2 >= L3 >= L4 >= L5 (the total can
        // wobble by a fraction of a point, see grey.rs), and L5 is near 0.
        for (n, s) in pairs(20) {
            let g = grey_of_case(&n, &s);
            for ((me, st), levels) in &g {
                let w = |l: &str| levels[l]["whole"].as_i64().unwrap();
                let ladder = ["L0", "L1", "L2", "L3", "L4", "L5"].map(w);
                for pair in ladder.windows(2) {
                    assert!(pair[1] <= pair[0] + 1, "{me}{st}: {ladder:?}");
                }
                assert!(ladder[0] >= 99, "{ladder:?}");
                assert!(ladder[5] <= 5, "{me}{st}: {ladder:?}");
            }
        }
    }

    /// Twelve tricks to North or South in spades on every layout (N long in spades).
    fn spade_tables(n: usize) -> Vec<[[u8; 5]; 4]> {
        vec![[[6, 6, 8, 12, 9], [0; 5], [6, 6, 8, 12, 9], [0; 5]]; n]
    }

    #[test]
    fn bid_score_prices_a_contract_against_the_menu() {
        let n = Facts::new(&Hand::from_pbn("AKT6543.A7.6.KQ5").unwrap());
        let s = Facts::new(&Hand::from_pbn("Q98.K93.KQT94.94").unwrap());
        let t = spade_tables(20);
        // The pair makes twelve in spades every time: six spades is the best of every menu.
        let six = bid_score(&t, &n, &s, 3, Some((6, 3, 0)));
        assert_eq!(six.p, [0.0; 3]);
        assert_eq!(six.x, [0.0; 3]);
        assert_eq!(six.best_p, [6; 3]);
        assert_eq!(six.best_x, [(6, 3); 3]);
        // Game costs the slam bonus: 4S+2 = 480 against 6S = 980 nv (+10 IMPs).
        let game = bid_score(&t, &n, &s, 3, Some((4, 3, 0)));
        assert_eq!(game.p[0], f64::from(slam::imps(980 - 480)));
        assert_eq!(game.x, game.p);
        // MP: the sign of the difference.
        assert_eq!(game.p[2], 1.0);
        // Bidding the wrong strain, or passing out, costs at least that much.
        let nt = bid_score(&t, &n, &s, 3, Some((3, 4, 0)));
        assert!(nt.p[0] > game.p[0]);
        let out = bid_score(&t, &n, &s, 3, None);
        assert!(out.p[0] > nt.p[0]);
        // In the primary strain, the figure is the scorer's own regret.
        let mut truth = [0.0; 14];
        truth[12] = 1.0;
        assert_eq!(game.p[0], menu::regret(&truth, 3, 4, Scoring::ImpNv));
        assert_eq!(game.p[1], menu::regret(&truth, 3, 4, Scoring::ImpVul));
    }

    #[test]
    fn from_auction_rows_follow_the_knowledge() {
        let rules = crate::embedded_rules().expect("rules");
        let card = crate::card_or_stock(&rules.vocab, "21GF-GIB").expect("card");
        let engine = rbb_engine::Engine::new(&card, &card, &rules);
        let n = Hand::from_pbn("AKT6543.A7.6.KQ5").unwrap();
        let s = Hand::from_pbn("Q98.K93.KQT94.94").unwrap();
        let call = |t: &str| Call::from_pbn(t).unwrap();
        let calls: Vec<Call> = ["1S", "Pass", "4S", "Pass", "Pass", "Pass"]
            .map(call)
            .into();
        let (rows, call_rows) = auction_rows(
            &engine,
            "t:1:NS",
            Direction::North,
            &n,
            &s,
            &calls,
            "BENauc",
        );
        assert_eq!(call_rows.len(), 6);
        assert_eq!(call_rows[0]["seat"], "N");
        assert!(!call_rows[0]["rule"].is_null(), "1S has a rule");
        // Decision makers N and S; strains: spades (10-card fit), diamonds? (1+5), NT.
        let strains = strains_of(&Facts::new(&n), &Facts::new(&s));
        assert_eq!(rows.len(), 2 * 2 * strains.len());
        let get = |arm: &str, me: &str, st: &str| {
            rows.iter()
                .find(|r| r["arm"] == arm && r["me"] == me && r["strain"] == st)
                .unwrap_or_else(|| panic!("{arm} {me} {st}"))
        };
        for me in ["N", "S"] {
            assert!(get("A0.BENauc", me, "NT")["dist"].is_null());
            let d = get("A1.BENauc", me, "S");
            assert_eq!(d["decision"], "best");
            assert_eq!(get("A0.BENauc", me, "S")["decision"], "worth");
            let dist: Vec<f64> = d["dist"]
                .as_array()
                .expect("spades have an estimate")
                .iter()
                .map(|x| x.as_f64().unwrap())
                .collect();
            assert_eq!(dist.len(), 14);
            assert!((dist.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        }
        // A pass-out says nothing about partner: the odds are computed from open ranges
        // (never panics) and the same for both seats' views of an unbid auction.
        let (rows, _) = auction_rows(
            &engine,
            "t:2:NS",
            Direction::North,
            &n,
            &s,
            &vec![Call::Pass; 4],
            "BENauc",
        );
        assert_eq!(rows.len(), 2 * 2 * strains.len());
    }

    #[test]
    fn score_reads_external_worth_rows_and_contracts() {
        let dir = std::env::temp_dir().join(format!("slam-bench-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let hex: String = "668c9".to_string() + "00000" + "668c9" + "00000";
        let id = "s1:1:NS";
        let case = json!({"id": id, "dealer": "N", "north": "AKT6543.A7.6.KQ5",
                          "south": "Q98.K93.KQT94.94", "cell": 0});
        fs::write(dir.join("cases.jsonl"), format!("{case}\n")).unwrap();
        let truth = json!({"id": id, "k11": 20, "tables": vec![hex; 20]});
        fs::write(dir.join("truth.jsonl"), format!("{truth}\n")).unwrap();
        fs::write(dir.join("manifest.json"), "{}").unwrap();
        let mut d = [0.0; 14];
        d[12] = 1.0;
        let ext = |arm: &str, decision: &str, dist: Value| {
            json!({"arm": arm, "id": id, "strain": "S", "me": "N", "decision": decision,
                   "dist": dist})
        };
        let rows = [
            ext("X.best", "best", json!(d)),
            ext("X.worth", "worth", json!(d)),
            ext("X.none", "best", Value::Null),
        ];
        let text: Vec<String> = rows.iter().map(|r| r.to_string()).collect();
        fs::write(dir.join("ext.jsonl"), text.join("\n")).unwrap();
        let bids = json!({"id": id, "level": 4, "strain": "S", "declarer": "N"});
        fs::write(dir.join("bids.jsonl"), format!("{bids}\n")).unwrap();
        let out = dir.join("scores.jsonl");
        score(ScoreArgs {
            dir: dir.clone(),
            out: Some(out.clone()),
            cap: 10.0,
            sensitivity: false,
            grey: false,
            threads: 1,
            external: vec![dir.join("ext.jsonl")],
            contracts: Some(dir.join("bids.jsonl")),
            contracts_arm: "T.bid".into(),
            counter: vec!["dd".into(), "sd".into()],
            counter_samples: 20,
            counter_levels: vec!["L6".into(), "L4".into()],
            counter_per_layout: false,
            counter_formula: "race".into(),
            counter_plan: "baseline".into(),
            counter_table: false,
            counter_seed: 1,
            counter_worst: None,
            counter_layouts: None,
            counter_worst_min: 2,
            counter_worst_all: false,
            ids: None,
            limit: None,
        })
        .unwrap();
        let rows = read_jsonl(&out).unwrap();
        let north = rows
            .iter()
            .find(|r| r["me"] == "N" && r["strain"] == "S")
            .unwrap();
        let reg = |arm: &str, i: usize| north["arms"][arm]["regret"][i].as_f64().unwrap();
        // The counter's arms exist and are priced (regret never negative), at L6 with the
        // strain choice and at L4 with a sampled partner.
        for arm in ["T.L6.dd", "T.L6.sd", "T.L4.dd", "T.L6.dd.X", "T.L6.dd.P"] {
            assert!(
                north["arms"][arm]["regret"][0].as_f64().unwrap() >= 0.0,
                "{arm}"
            );
        }
        // Certain twelve: the menu's best is six; today's worth also says six.
        assert_eq!(reg("X.best", 0), 0.0);
        assert_eq!(reg("X.worth", 0), 0.0);
        // No estimate: plays game, and pays for the missed slam; the bid arms too.
        assert!(reg("X.none", 0) > 0.0);
        assert!((reg("X.none", 0) - reg("T.bid.P", 0)).abs() < 1e-9);
        assert!((reg("T.bid.P", 0) - reg("T.bid.X", 0)).abs() < 1e-9);
        // Both decision makers carry the bid (it is the pair's contract).
        let south = rows
            .iter()
            .find(|r| r["me"] == "S" && r["strain"] == "S")
            .unwrap();
        assert_eq!(
            south["arms"]["T.bid.P"]["regret"],
            north["arms"]["T.bid.P"]["regret"]
        );
        assert_eq!(north["arms"]["T.bid.P"]["info"]["contract"], "4SN");
        fs::remove_dir_all(&dir).ok();
    }
}
