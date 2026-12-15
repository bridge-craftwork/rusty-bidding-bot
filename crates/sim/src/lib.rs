//! rbb-sim: simulation for close calls (ROADMAP 5.6 Phase B step 3,
//! docs/SIM.md).
//!
//! Given a position (our hand, the auction, dealer, vulnerability, scoring)
//! and candidate final contracts, deal hands consistent with what the
//! auction has shown about the other three seats (a dealer3 script from the
//! engine's knowledge, dealt by dealer3's own engine), solve them double
//! dummy with bridge-solver, and score each candidate with the referee: at
//! DD, or at DD plus the real-play spread, our failing undoubled contracts
//! p-weighted. Returned: per candidate the mean score, the mean IMPs (or
//! matchpoints) against the static choice with its standard error paired
//! over the same deals, and optionally every deal's scores.
//!
//! The engine never depends on this crate; this crate reads the engine's
//! knowledge (`Engine::review_with`) and nothing else of it. There is no
//! decider here: the caller chooses what to do with the scores.

pub mod deal;
mod heard;
pub mod referee;
pub mod script;
pub mod solve;

use std::time::Instant;

use bridge_types::{Call, Deal, Direction, Hand, Strain, Vulnerability};
use serde::Serialize;

pub use heard::{apply_their_explanations, HeardCall, HeardReport, TheirExplanations, Tolerance};
pub use referee::{Contract, FittedModel, PModel, Play, Spread};
pub use script::{ConditionMode, SeatInfo, Translation};

/// The seed's version: bumped when the sampler changes its stream.
pub const SEED_TAG: &str = "rbb-sim/1";

pub const SEATS: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Scoring {
    #[serde(rename = "IMP")]
    Imp,
    #[serde(rename = "MP")]
    Mp,
}

impl Scoring {
    pub fn parse(s: &str) -> Result<Scoring, String> {
        match s.to_ascii_uppercase().as_str() {
            "IMP" | "IMPS" => Ok(Scoring::Imp),
            "MP" | "MATCHPOINTS" => Ok(Scoring::Mp),
            _ => Err(format!("scoring must be IMP or MP, not {s:?}")),
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Scoring::Imp => "IMP",
            Scoring::Mp => "MP",
        }
    }
}

/// One decision: our hand and seat, the calls so far, the table.
#[derive(Debug, Clone)]
pub struct Position {
    pub hand: Hand,
    pub seat: Direction,
    pub calls: Vec<Call>,
    pub dealer: Direction,
    pub vul: Vulnerability,
    pub scoring: Scoring,
}

pub fn vul_text(v: Vulnerability) -> &'static str {
    match v {
        Vulnerability::None => "None",
        Vulnerability::NorthSouth => "NS",
        Vulnerability::EastWest => "EW",
        Vulnerability::Both => "All",
    }
}

pub fn call_text(c: &Call) -> String {
    match c {
        Call::Pass => "P".into(),
        Call::Double => "X".into(),
        Call::Redouble => "XX".into(),
        Call::Bid { level, strain } => format!(
            "{level}{}",
            match strain {
                Strain::NoTrump => "NT".to_string(),
                s => referee::strain_char(*s).to_string(),
            }
        ),
        other => other.to_pbn(),
    }
}

fn parse_dir(s: &str, what: &str) -> Result<Direction, String> {
    s.chars()
        .next()
        .filter(|_| s.len() == 1)
        .and_then(|c| Direction::from_char(c.to_ascii_uppercase()))
        .ok_or_else(|| format!("{what} must be N, E, S or W, not {s:?}"))
}

fn parse_call(c: &str) -> Result<Call, String> {
    Call::from_pbn(c.trim())
        .filter(|c| {
            matches!(
                c,
                Call::Pass | Call::Double | Call::Redouble | Call::Bid { .. }
            )
        })
        .ok_or_else(|| format!("bad call {c:?}"))
}

impl Position {
    /// `seat` defaults to the seat whose turn it is.
    pub fn parse(
        hand: &str,
        auction: &str,
        dealer: &str,
        vul: &str,
        scoring: &str,
        seat: Option<&str>,
    ) -> Result<Position, String> {
        let hand = Hand::from_pbn(hand.trim())
            .filter(|h| h.len() == 13)
            .ok_or("hand must be PBN S.H.D.C with 13 cards, e.g. AK52.KJ7.Q94.K83")?;
        let calls = auction
            .split_whitespace()
            .map(parse_call)
            .collect::<Result<Vec<_>, _>>()?;
        let dealer = parse_dir(dealer, "dealer")?;
        let mut a = bridge_types::Auction::new(dealer);
        for (i, c) in calls.iter().enumerate() {
            if a.is_complete() || !a.is_legal(c) {
                return Err(format!(
                    "call {} ({}) is not legal here",
                    i + 1,
                    call_text(c)
                ));
            }
            a.add_call(c.clone());
        }
        let seat = match seat {
            Some(s) => parse_dir(s, "seat")?,
            None => seat_at(dealer, calls.len()),
        };
        Ok(Position {
            hand,
            seat,
            calls,
            dealer,
            vul: Vulnerability::from_pbn(vul).ok_or("vulnerability must be None, NS, EW or All")?,
            scoring: Scoring::parse(scoring)?,
        })
    }

    pub fn auction_text(&self) -> String {
        self.calls
            .iter()
            .map(call_text)
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The position's seed (decision-points design §2.4): a fixed hash of
    /// the canonical text of the seat, hand, dealer, vulnerability, scoring
    /// and auction. The rules and the cards are left out on purpose, so
    /// variants reaching the same position see the same deals.
    pub fn seed(&self) -> u64 {
        fnv1a64(&format!(
            "{SEED_TAG}|{}|{}|{}|{}|{}|{}",
            self.seat.to_char(),
            self.hand.to_pbn(),
            self.dealer.to_char(),
            vul_text(self.vul),
            self.scoring.text(),
            self.auction_text()
        ))
    }
}

/// FNV-1a, 64 bits: platform-independent, unlike `std::hash`.
pub fn fnv1a64(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// dealer3 takes a 32-bit seed.
fn fold(x: u64) -> u32 {
    (x ^ (x >> 32)) as u32
}

fn seat_at(dealer: Direction, i: usize) -> Direction {
    (0..i).fold(dealer, |d, _| d.next())
}

fn same_side(a: Direction, b: Direction) -> bool {
    referee::ns(a) == referee::ns(b)
}

/// What is known about every seat after the auction, by the engine (as
/// `explain-auction --json` prints it), with the opponents' announced
/// meanings heard by our seat. Nothing known before the first call.
pub fn knowledge(
    engine: &rbb_engine::Engine,
    pos: &Position,
    meanings: &[String],
) -> [SeatInfo; 4] {
    knowledge_heard(engine, pos, meanings).0
}

/// `knowledge`, and how the engine read each of the opponents' announced
/// texts (`None` when nothing was announced).
pub fn knowledge_heard(
    engine: &rbb_engine::Engine,
    pos: &Position,
    meanings: &[String],
) -> ([SeatInfo; 4], Option<HeardReport>) {
    knowledge_heard_with(engine, pos, meanings, None)
}

/// `knowledge_heard`, the opponents' texts dealt widened by `tol` when a
/// seat is conditioned on them (`apply_their_explanations`).
pub fn knowledge_heard_with(
    engine: &rbb_engine::Engine,
    pos: &Position,
    meanings: &[String],
    tol: Option<&Tolerance>,
) -> ([SeatInfo; 4], Option<HeardReport>) {
    let rbb_scoring = match pos.scoring {
        Scoring::Imp => bridge_types::ScoringMethod::IMP,
        Scoring::Mp => bridge_types::ScoringMethod::Matchpoints,
    };
    let hands: [Option<Hand>; 4] = Default::default();
    let heard = rbb_engine::Meanings::heard_by(pos.seat, meanings.to_vec());
    let rows = engine.review_with(pos.dealer, pos.vul, rbb_scoring, &pos.calls, &hands, &heard);
    let know = match rows.last() {
        Some(r) => std::array::from_fn(|i| SeatInfo::from(&r.seats[i])),
        None => Default::default(),
    };
    let report = (!heard.is_empty()).then(|| HeardReport::from_rows_with(&rows, tol));
    (know, report)
}

// ------------------------------------------------------------ candidates

/// A candidate: a final contract (`None`: passed out), with the call that
/// reaches it when given that way.
#[derive(Debug, Clone, Serialize)]
pub struct Candidate {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub call: Option<String>,
    #[serde(serialize_with = "ser_contract")]
    pub contract: Option<Contract>,
}

fn ser_contract<S: serde::Serializer>(c: &Option<Contract>, ser: S) -> Result<S::Ok, S::Error> {
    match c {
        Some(c) => ser.serialize_str(&c.text()),
        None => ser.serialize_none(),
    }
}

fn strain_of(s: &str) -> Option<Strain> {
    match s.to_ascii_uppercase().as_str() {
        "N" | "NT" => Some(Strain::NoTrump),
        "S" => Some(Strain::Spades),
        "H" => Some(Strain::Hearts),
        "D" => Some(Strain::Diamonds),
        "C" => Some(Strain::Clubs),
        _ => None,
    }
}

impl Candidate {
    /// sim_script.py's contract spec: `4S`, `4Sx`, `3NTxx`, `4H:E`. Without
    /// a declarer, the first seat of our side that named the strain in the
    /// auction, else our seat (name the declarer of an opponents' contract).
    pub fn contract(spec: &str, pos: &Position) -> Result<Candidate, String> {
        let s = spec.trim();
        let (body, decl) = match s.split_once(':') {
            Some((b, d)) => (b, Some(parse_dir(d.trim(), "declarer")?)),
            None => (s, None),
        };
        let bad = || format!("contract {spec:?} is not like 4S, 3NTx or 4H:E");
        let level: u8 = body
            .get(..1)
            .and_then(|l| l.parse().ok())
            .filter(|l| (1..=7).contains(l))
            .ok_or_else(bad)?;
        let rest = &body[1..];
        let x = rest
            .chars()
            .rev()
            .take_while(|c| *c == 'x' || *c == 'X')
            .count();
        let (st, dbl) = rest.split_at(rest.len() - x);
        let strain = strain_of(st).ok_or_else(bad)?;
        if x > 2 {
            return Err(bad());
        }
        let declarer = decl.unwrap_or_else(|| {
            pos.calls
                .iter()
                .enumerate()
                .find(|(i, c)| {
                    let who = seat_at(pos.dealer, *i);
                    same_side(who, pos.seat)
                        && matches!(c, Call::Bid { strain: s2, .. } if *s2 == strain)
                })
                .map(|(i, _)| seat_at(pos.dealer, i))
                .unwrap_or(pos.seat)
        });
        Ok(Candidate {
            name: s.to_string(),
            call: None,
            contract: Some(Contract {
                level,
                strain,
                doubled: dbl.len() as u8,
                declarer,
            }),
        })
    }

    /// Our call, with the auction taken to end after it (the opponents
    /// and partner pass): the final contract it leaves.
    pub fn call(text: &str, pos: &Position) -> Result<Candidate, String> {
        let call = parse_call(text)?;
        let mut a = bridge_types::Auction::new(pos.dealer);
        for c in &pos.calls {
            a.add_call(c.clone());
        }
        if a.is_complete() || !a.is_legal(&call) {
            return Err(format!("{text} is not legal here"));
        }
        let mut calls = pos.calls.clone();
        calls.push(call.clone());
        Ok(Candidate {
            name: call_text(&call),
            call: Some(call_text(&call)),
            contract: final_contract(&calls, pos.dealer),
        })
    }

    /// A string candidate: a call (`Pass`, `X`, `XX`, or `call:4S` for a
    /// bid) or a contract spec.
    pub fn parse(spec: &str, pos: &Position) -> Result<Candidate, String> {
        let s = spec.trim();
        if let Some(c) = s.strip_prefix("call:") {
            return Candidate::call(c, pos);
        }
        match s.to_ascii_uppercase().as_str() {
            "P" | "PASS" | "X" | "DBL" | "XX" | "RDBL" => Candidate::call(s, pos),
            _ => Candidate::contract(s, pos),
        }
    }
}

/// The contract an auction ends in when everyone passes after `calls`.
pub fn final_contract(calls: &[Call], dealer: Direction) -> Option<Contract> {
    let (li, level, strain) = calls.iter().enumerate().rev().find_map(|(i, c)| match c {
        Call::Bid { level, strain } => Some((i, *level, *strain)),
        _ => None,
    })?;
    let bidder = seat_at(dealer, li);
    let doubled = calls[li + 1..].iter().fold(0u8, |d, c| match c {
        Call::Double => 1,
        Call::Redouble => 2,
        _ => d,
    });
    let declarer = calls
        .iter()
        .enumerate()
        .find(|(i, c)| {
            same_side(seat_at(dealer, *i), bidder)
                && matches!(c, Call::Bid { strain: s, .. } if *s == strain)
        })
        .map(|(i, _)| seat_at(dealer, i))
        .unwrap_or(bidder);
    Some(Contract {
        level,
        strain,
        doubled,
        declarer,
    })
}

// --------------------------------------------------------------- options

#[derive(Clone)]
pub struct Options {
    /// Deals in the first batch.
    pub deals: usize,
    /// Deals the sampler may look at for one batch (dealer3's `-g`).
    pub max_generate: usize,
    /// Threads to deal and solve on; 0: `RBB_CPUS`, else the machine.
    pub threads: usize,
    pub mode: ConditionMode,
    /// Replaces the position's seed.
    pub seed: Option<u64>,
    /// dealer3's seed for the first batch, exactly (for parity with
    /// `sim_script.py --seed`); otherwise folded from the seed.
    pub dealer_seed: Option<u32>,
    pub play: Play,
    pub p: PModel,
    /// The candidate the others are measured against.
    pub static_choice: usize,
    /// Keep every deal's scores in the result.
    pub per_deal: bool,
    /// dealer3 text ahead of the condition (fragments), and conditions
    /// ANDed with a seat's knowledge, by seat N E S W.
    pub extra: String,
    pub seat_extra: [Vec<String>; 4],
    /// Deals in a chunk of the stream, the unit the threads deal (`deal`);
    /// 0: dealer3's own threads. The deals are the same either way.
    pub deal_chunk: usize,
    /// In `shown` mode, with fewer accepted deals than this, deal again on
    /// the ranges alone (`fallback` in the result). `None`: the deals
    /// asked for (only a thin sample falls back); `Some(0)`: never.
    pub fallback_below: Option<usize>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            deals: 20,
            max_generate: 1_500_000,
            threads: 0,
            mode: ConditionMode::Shown,
            seed: None,
            dealer_seed: None,
            play: Play::Dd,
            p: PModel::Band,
            static_choice: 0,
            per_deal: false,
            extra: String::new(),
            seat_extra: Default::default(),
            deal_chunk: deal::DEFAULT_CHUNK,
            fallback_below: None,
        }
    }
}

pub fn threads_from_env() -> usize {
    std::env::var("RBB_CPUS")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|&n: &usize| n > 0)
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1)
        })
}

// ---------------------------------------------------------------- result

#[derive(Debug, Clone, Serialize)]
pub struct Stat {
    pub mean: f64,
    /// Standard error of the mean, paired over the same deals.
    pub se: f64,
}

fn stat(xs: &[f64]) -> Stat {
    let n = xs.len() as f64;
    if xs.is_empty() {
        return Stat { mean: 0.0, se: 0.0 };
    }
    let m = xs.iter().sum::<f64>() / n;
    let se = if xs.len() > 1 {
        let var = xs.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / (n - 1.0);
        (var / n).sqrt()
    } else {
        0.0
    };
    Stat { mean: m, se }
}

#[derive(Debug, Clone, Serialize)]
pub struct CandidateResult {
    #[serde(flatten)]
    pub candidate: Candidate,
    /// Our mean score in points, by the referee.
    pub score: Stat,
    /// IMPs against the static choice, deal by deal.
    pub imps: Stat,
    /// Matchpoints against the static choice (1 better, 0.5 equal, 0 worse).
    pub mp: Stat,
}

#[derive(Debug, Clone, Serialize)]
pub struct Samples {
    pub requested: usize,
    pub accepted: usize,
    pub generated: usize,
    pub acceptance: f64,
    /// The sampler ran out of its budget before the deals asked for.
    pub thin: bool,
    pub batches: usize,
    pub dealer_seeds: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Timing {
    pub script: f64,
    pub deal: f64,
    pub solve: f64,
    pub score: f64,
    pub total: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DealRow {
    /// N:... as PBN.
    pub deal: String,
    /// Declarer's DD tricks per candidate (null: passed out).
    pub tricks: Vec<Option<u8>>,
    /// Par to North-South, when the p model needed it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub par_ns: Option<i32>,
    /// Our expected score per candidate.
    pub score: Vec<f64>,
    pub imps: Vec<f64>,
    pub mp: Vec<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PositionOut {
    pub hand: String,
    pub seat: String,
    pub auction: String,
    pub dealer: String,
    pub vul: String,
    pub scoring: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SimResult {
    pub position: PositionOut,
    pub seed: u64,
    pub referee: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spread_table: Option<String>,
    pub p: String,
    pub condition_mode: ConditionMode,
    pub static_choice: usize,
    /// The best candidate by the position's scoring (ties to the static
    /// choice, then the first). Information, not a decision. `null` when
    /// no deal was accepted (`empty`).
    pub best: Option<usize>,
    /// No deal met the conditions within the budget: the means are not
    /// an answer.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub empty: bool,
    /// The `shown` sample was too small and the result is the ranges'.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback: Option<Fallback>,
    pub candidates: Vec<CandidateResult>,
    pub samples: Samples,
    pub threads: usize,
    pub ms: Timing,
    /// Each seat's condition, N E S W (ours empty).
    pub conditions: Vec<Vec<String>>,
    pub translation: Vec<Option<Translation>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub per_deal: Option<Vec<DealRow>>,
    /// How the engine read the opponents' announced texts, when there
    /// were any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heard: Option<HeardReport>,
}

/// The first sample, on the `shown` conditions, that fell short.
#[derive(Debug, Clone, Serialize)]
pub struct Fallback {
    pub from: ConditionMode,
    /// The fewest accepted deals that would have stood.
    pub below: usize,
    pub accepted: usize,
    pub generated: usize,
    pub dealer_seeds: Vec<u32>,
}

// ------------------------------------------------------------ simulation

/// One position under simulation: batches of deals added on demand.
pub struct Simulation {
    pub pos: Position,
    pub cands: Vec<Candidate>,
    pub opts: Options,
    pub script: String,
    conditions: Vec<Vec<String>>,
    translation: Vec<Option<Translation>>,
    seed: u64,
    pool: rayon::ThreadPool,
    threads: usize,
    rows: Vec<DealRow>,
    generated: usize,
    requested: usize,
    thin: bool,
    dealer_seeds: Vec<u32>,
    ms: Timing,
}

impl Simulation {
    pub fn new(
        pos: Position,
        know: &[SeatInfo; 4],
        cands: Vec<Candidate>,
        opts: Options,
    ) -> Result<Simulation, String> {
        let t0 = Instant::now();
        if cands.is_empty() {
            return Err("no candidates".into());
        }
        if opts.static_choice >= cands.len() {
            return Err(format!(
                "static choice {} is not one of the {} candidates",
                opts.static_choice,
                cands.len()
            ));
        }
        let mut conds: [Vec<String>; 4] = Default::default();
        let mut translation = vec![None; 4];
        for i in 0..4 {
            if i == pos.seat.to_index() {
                continue;
            }
            let (c, t) = script::seat_conditions(i, &know[i], opts.mode);
            conds[i] = c;
            conds[i].extend(opts.seat_extra[i].iter().map(|e| format!("({e})")));
            translation[i] = t;
        }
        let text = script::build(&pos.hand, pos.seat.to_index(), &conds, &opts.extra);
        let threads = if opts.threads == 0 {
            threads_from_env()
        } else {
            opts.threads
        };
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .map_err(|e| e.to_string())?;
        let seed = opts.seed.unwrap_or_else(|| pos.seed());
        let ms = Timing {
            script: ms_since(t0),
            ..Default::default()
        };
        Ok(Simulation {
            pos,
            cands,
            opts,
            script: text,
            conditions: conds.to_vec(),
            translation,
            seed,
            pool,
            threads,
            rows: Vec::new(),
            generated: 0,
            requested: 0,
            thin: false,
            dealer_seeds: Vec::new(),
            ms,
        })
    }

    /// dealer3's seed for batch `b`: the first exactly as asked, the later
    /// ones derived from the position's seed, so each batch is new deals.
    fn dealer_seed(&self, b: usize) -> u32 {
        match (b, self.opts.dealer_seed) {
            (0, Some(s)) => s,
            (0, None) => fold(self.seed),
            _ => fold(fnv1a64(&format!("{}|batch {b}", self.seed))),
        }
    }

    pub fn deals(&self) -> usize {
        self.rows.len()
    }

    /// Deal, solve and score one more batch of `n` deals.
    pub fn run_batch(&mut self, n: usize) -> Result<(), String> {
        let deals = self.deal_batch(n)?;
        self.score_batch(&deals);
        Ok(())
    }

    /// Deal one more batch of `n` deals (counted in the samples), not yet
    /// solved or scored.
    pub fn deal_batch(&mut self, n: usize) -> Result<Vec<Deal>, String> {
        let b = self.dealer_seeds.len();
        let dseed = self.dealer_seed(b);
        self.dealer_seeds.push(dseed);
        self.requested += n;
        let t = Instant::now();
        let (max_generate, threads) = (self.opts.max_generate, self.threads);
        let dealt = if self.opts.deal_chunk == 0 {
            let script = &self.script;
            self.pool
                .install(|| deal::one_stream(script, dseed, n, max_generate, threads))?
        } else {
            deal::chunked(
                &self.script,
                dseed,
                n,
                max_generate,
                self.opts.deal_chunk,
                &self.pool,
                threads,
            )?
        };
        self.ms.deal += ms_since(t);
        self.generated += dealt.generated;
        if dealt.deals.len() < n {
            self.thin = true;
        }
        Ok(dealt.deals.iter().map(Deal::from).collect())
    }

    /// Solve and score deals from `deal_batch`.
    pub fn score_batch(&mut self, deals: &[Deal]) {
        let t = Instant::now();
        let mut pairs: Vec<(Direction, Strain)> = Vec::new();
        for c in self.cands.iter().filter_map(|c| c.contract) {
            if !pairs.contains(&(c.declarer, c.strain)) {
                pairs.push((c.declarer, c.strain));
            }
        }
        let (tricks, pars): (Vec<Vec<u8>>, Vec<Option<i32>>) = if self.opts.p.needs_par() {
            let vul = self.pos.vul;
            let tables = self.pool.install(|| solve::tables(deals, vul));
            tables
                .into_iter()
                .map(|(t, par)| {
                    (
                        pairs.iter().map(|&(d, s)| t.tricks(d, s)).collect(),
                        Some(par),
                    )
                })
                .unzip()
        } else {
            let t = self.pool.install(|| solve::tricks(deals, &pairs));
            let n = t.len();
            (t, vec![None; n])
        };
        self.ms.solve += ms_since(t);

        let t = Instant::now();
        for ((deal, tr), par) in deals.iter().zip(&tricks).zip(pars) {
            let dd: Vec<Option<u8>> = self
                .cands
                .iter()
                .map(|c| {
                    c.contract.map(|k| {
                        let i = pairs
                            .iter()
                            .position(|&p| p == (k.declarer, k.strain))
                            .unwrap();
                        tr[i]
                    })
                })
                .collect();
            let row = self.score_deal(deal, &dd, par);
            self.rows.push(row);
        }
        self.ms.score += ms_since(t);
    }

    /// Our value of every candidate on one deal, at every quantile.
    fn values(&self, deal: &Deal, dd: &[Option<u8>], par: Option<i32>) -> Vec<Vec<f64>> {
        let quantiles = match &self.opts.play {
            Play::Dd => 1,
            Play::Real(_) => referee::K,
        };
        self.cands
            .iter()
            .zip(dd)
            .map(|(cand, t)| {
                let (Some(c), Some(t)) = (cand.contract, *t) else {
                    return vec![0.0; quantiles];
                };
                let deltas: Vec<i32> = match &self.opts.play {
                    Play::Dd => vec![0],
                    Play::Real(s) => s.deltas(c.level, c.strain, t),
                };
                let ours = same_side(c.declarer, self.pos.seat);
                let vul = referee::vulnerable(self.pos.vul, c.declarer);
                let sign = if ours { 1.0 } else { -1.0 };
                deltas
                    .iter()
                    .map(|d| {
                        let tricks = (t as i32 + d).clamp(0, 13) as u8;
                        let raw = referee::score(c.level, c.strain, c.doubled, tricks, vul) as f64;
                        let fails = (tricks as i32) < c.level as i32 + 6;
                        let v = if ours && c.doubled == 0 && fails {
                            let p = self.p_of(&c, cand, tricks, vul, deal, par);
                            let dbl = referee::score(c.level, c.strain, 1, tricks, vul) as f64;
                            (1.0 - p) * raw + p * dbl
                        } else {
                            raw
                        };
                        sign * v
                    })
                    .collect()
            })
            .collect()
    }

    fn p_of(
        &self,
        c: &Contract,
        cand: &Candidate,
        tricks: u8,
        vul: bool,
        deal: &Deal,
        par: Option<i32>,
    ) -> f64 {
        match &self.opts.p {
            PModel::None => 0.0,
            PModel::Const(p) => *p,
            PModel::Band => referee::p_band(c.level, c.strain, tricks, vul),
            PModel::Fitted(m) => {
                let mut calls = self.pos.calls.clone();
                match &cand.call {
                    Some(t) => calls.push(parse_call(t).unwrap_or(Call::Pass)),
                    None => calls.push(call_for(c, &self.pos.calls, self.pos.dealer)),
                }
                let ctx = referee::PContext {
                    deal,
                    dealer: self.pos.dealer,
                    calls: &calls,
                    vul: self.pos.vul,
                    par_ns: par.unwrap_or(0),
                };
                match referee::p_features(c, tricks, &ctx) {
                    Some(f) => m.predict_features(&f),
                    None => referee::p_band(c.level, c.strain, tricks, vul),
                }
            }
        }
    }

    fn score_deal(&self, deal: &Deal, dd: &[Option<u8>], par: Option<i32>) -> DealRow {
        let v = self.values(deal, dd, par);
        let s = self.opts.static_choice;
        let k = v[0].len() as f64;
        let score = v.iter().map(|q| q.iter().sum::<f64>() / k).collect();
        let imps = v
            .iter()
            .map(|q| {
                q.iter()
                    .zip(&v[s])
                    .map(|(a, b)| referee::imps(a - b) as f64)
                    .sum::<f64>()
                    / k
            })
            .collect();
        let mp = v
            .iter()
            .map(|q| {
                q.iter()
                    .zip(&v[s])
                    .map(|(a, b)| {
                        if a > b {
                            1.0
                        } else if a == b {
                            0.5
                        } else {
                            0.0
                        }
                    })
                    .sum::<f64>()
                    / k
            })
            .collect();
        DealRow {
            deal: deal.to_pbn(Direction::North),
            tricks: dd.to_vec(),
            par_ns: par,
            score,
            imps,
            mp,
        }
    }

    pub fn result(&self) -> SimResult {
        let n = self.cands.len();
        let col = |f: &dyn Fn(&DealRow) -> &Vec<f64>, j: usize| -> Vec<f64> {
            self.rows.iter().map(|r| f(r)[j]).collect()
        };
        let candidates: Vec<CandidateResult> = (0..n)
            .map(|j| CandidateResult {
                candidate: self.cands[j].clone(),
                score: stat(&col(&|r| &r.score, j)),
                imps: stat(&col(&|r| &r.imps, j)),
                mp: stat(&col(&|r| &r.mp, j)),
            })
            .collect();
        let metric = |c: &CandidateResult| match self.pos.scoring {
            Scoring::Imp => c.imps.mean,
            Scoring::Mp => c.mp.mean,
        };
        let s = self.opts.static_choice;
        let mut best = s;
        for (j, c) in candidates.iter().enumerate() {
            if metric(c) > metric(&candidates[best]) + 1e-12 {
                best = j;
            }
        }
        let accepted = self.rows.len();
        let empty = accepted == 0;
        let mut ms = self.ms.clone();
        ms.total = ms.script + ms.deal + ms.solve + ms.score;
        SimResult {
            position: PositionOut {
                hand: self.pos.hand.to_pbn(),
                seat: self.pos.seat.to_char().to_string(),
                auction: self.pos.auction_text(),
                dealer: self.pos.dealer.to_char().to_string(),
                vul: vul_text(self.pos.vul).into(),
                scoring: self.pos.scoring.text().into(),
            },
            seed: self.seed,
            referee: self.opts.play.label().into(),
            spread_table: match &self.opts.play {
                Play::Real(s) => Some(s.path.clone()),
                Play::Dd => None,
            },
            p: self.opts.p.label(),
            condition_mode: self.opts.mode,
            static_choice: s,
            best: (!empty).then_some(best),
            empty,
            fallback: None,
            candidates,
            samples: Samples {
                requested: self.requested,
                accepted,
                generated: self.generated,
                acceptance: if self.generated > 0 {
                    accepted as f64 / self.generated as f64
                } else {
                    0.0
                },
                thin: self.thin,
                batches: self.dealer_seeds.len(),
                dealer_seeds: self.dealer_seeds.clone(),
            },
            threads: self.threads,
            ms,
            conditions: self.conditions.clone(),
            translation: self.translation.clone(),
            script: None,
            per_deal: self.opts.per_deal.then(|| self.rows.clone()),
            heard: None,
        }
    }
}

/// The call that leaves contract `c` standing after `calls` (the offline
/// check's `call_for`): pass when it already stands, a double of the
/// standing contract, else the bid.
fn call_for(c: &Contract, calls: &[Call], dealer: Direction) -> Call {
    if let Some(prev) = final_contract(calls, dealer) {
        if prev.level == c.level && prev.strain == c.strain {
            if c.doubled > prev.doubled {
                return if c.doubled == 2 {
                    Call::Redouble
                } else {
                    Call::Double
                };
            }
            return Call::Pass;
        }
    }
    Call::Bid {
        level: c.level,
        strain: c.strain,
    }
}

fn ms_since(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

/// Simulate one batch of `opts.deals` deals and score the candidates; in
/// `shown` mode, when fewer than `opts.fallback_below` deals are accepted,
/// deal again on the ranges alone (same seed) and report that
/// (`fallback`). The result carries the script dealt.
pub fn simulate(
    pos: Position,
    know: &[SeatInfo; 4],
    cands: Vec<Candidate>,
    opts: Options,
) -> Result<SimResult, String> {
    let n = opts.deals;
    let below = opts.fallback_below.unwrap_or(n);
    let mut sim = Simulation::new(pos.clone(), know, cands.clone(), opts.clone())?;
    let deals = sim.deal_batch(n)?;
    if opts.mode == ConditionMode::Shown && deals.len() < below {
        let first = sim.result();
        let mut ranges = Simulation::new(
            pos,
            know,
            cands,
            Options {
                mode: ConditionMode::Ranges,
                ..opts
            },
        )?;
        ranges.run_batch(n)?;
        // The time of both.
        ranges.ms.script += first.ms.script;
        ranges.ms.deal += first.ms.deal;
        let mut r = ranges.result();
        r.fallback = Some(Fallback {
            from: ConditionMode::Shown,
            below,
            accepted: deals.len(),
            generated: first.samples.generated,
            dealer_seeds: first.samples.dealer_seeds,
        });
        r.script = Some(ranges.script.clone());
        return Ok(r);
    }
    sim.score_batch(&deals);
    let mut r = sim.result();
    r.script = Some(sim.script.clone());
    Ok(r)
}

#[cfg(test)]
mod tests;
