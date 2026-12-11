//! Statistics over compared boards.

use std::collections::{BTreeMap, HashMap};

use bridge_types::{Call, Direction};
use serde::Serialize;

use crate::board::{BoardResult, ProblemKind};
use crate::par::imps;

/// Agreement counts for one side's calls.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Agreement {
    pub agree: usize,
    pub total: usize,
}

impl Agreement {
    pub fn rate(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.agree as f64 / self.total as f64
        }
    }
}

/// On boards where the final contracts differ: who got closer to par.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ParTally {
    pub scored: usize,
    pub ours_closer: usize,
    pub reference_closer: usize,
    pub equal: usize,
    /// Sum over boards of (reference's IMP distance from par) minus (ours).
    /// Positive: our contracts were closer to par.
    pub imps_vs_reference: i64,
    /// Sum over boards of the reference table's errors minus ours
    /// (`par::table_errors`: an overbid taken as doubled, each side charged
    /// with its own errors). Positive: we made fewer. Split into contract
    /// and doubling errors.
    pub errors_vs_reference: i64,
    pub contract_errors_vs_reference: i64,
    pub doubling_errors_vs_reference: i64,
}

/// Boards in one `ParClass` and their errors (IMPs), for one engine.
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct ClassTally {
    pub boards: usize,
    pub imps: i64,
}

/// One engine's penalty doubles over the boards (`parclass::TableClass`).
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct DoubleTally {
    /// Final contracts bid above par that went down.
    pub chances: usize,
    /// Of those, doubled.
    pub taken: usize,
    /// Doubles of contracts that made.
    pub bad: usize,
    /// Tables where a side bid on over a failing overbid instead of doubling.
    pub bailed_out: usize,
}

/// `we.compete` in one scope: positions, answers, where today's call
/// differs from the answer, and what the enforced answer did.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CompeteTally {
    pub positions: usize,
    pub enforced: usize,
    pub answers: BTreeMap<String, usize>,
    pub differs: BTreeMap<String, usize>,
    /// The enforced answer changed the call (a pass lifted, a bid above
    /// the ceiling removed).
    pub changed: usize,
    /// Enforced act or double with no call that admits the hand.
    pub no_call_fits: usize,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Stats {
    pub name: String,
    pub boards: usize,
    /// Replay agreement: North-South calls, East-West calls.
    pub calls: [Agreement; 2],
    pub auctions_match: usize,
    pub contracts_match: usize,
    /// First divergence by call index (0 = the first call).
    pub first_divergence: BTreeMap<usize, usize>,
    pub par: ParTally,
    /// How each table met par, every board with par: [BBA, ours].
    pub par_classes: BTreeMap<crate::parclass::ParClass, [ClassTally; 2]>,
    /// Penalty doubles: [BBA, ours].
    pub doubles: [DoubleTally; 2],
    /// Boards whose reference file carried a double-dummy table.
    pub dd_tables: usize,
    pub runaway: usize,
    /// Replay agreement split by the conditions each call was made under,
    /// to see whether they matter: caller not vulnerable / vulnerable, the
    /// board's scoring, and the reference file's generator.
    pub by_caller_vul: [Agreement; 2],
    pub by_scoring: BTreeMap<String, Agreement>,
    pub by_generator: BTreeMap<String, Agreement>,
    /// Problems in our own auctions, by kind, and boards with any.
    pub problems: BTreeMap<ProblemKind, usize>,
    pub boards_with_problems: usize,
    /// Boards where our engine had no rule somewhere in a live auction.
    pub boards_with_no_rule: usize,
    /// Our own calls read by a higher rule than the one that chose them
    /// (`BoardResult::read_as`).
    pub read_as: usize,
    /// Decisions of our own auctions made after partner had bid, and how
    /// many of them knew partner's HCP floor above 0.
    pub knowledge: crate::board::KnowledgeCount,
    /// `we.compete` at our own decisions, by scope (`BoardResult::compete`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub compete: BTreeMap<String, CompeteTally>,
    /// Boards by the reference's scoring and generator.
    pub boards_by_scoring: BTreeMap<String, usize>,
    pub boards_by_generator: BTreeMap<String, usize>,
}

impl Stats {
    fn add(&mut self, b: &BoardResult) {
        self.boards += 1;
        for p in &b.problems {
            *self.problems.entry(p.kind).or_default() += 1;
        }
        self.boards_with_problems += (!b.problems.is_empty()) as usize;
        self.boards_with_no_rule +=
            b.problems.iter().any(|p| p.kind == ProblemKind::NoRule) as usize;
        self.read_as += b.read_as.len();
        for m in &b.compete {
            let t = self.compete.entry(m.scope.clone()).or_default();
            t.positions += 1;
            t.enforced += m.enforced as usize;
            *t.answers
                .entry(m.answer.clone().unwrap_or_else(|| "none".into()))
                .or_default() += 1;
            if let Some(d) = &m.differs {
                *t.differs.entry(d.clone()).or_default() += 1;
            }
            t.changed += m.effect.is_some() as usize;
            t.no_call_fits += m.fallback.is_some() as usize;
        }
        self.knowledge.after_partner_bid += b.knowledge.after_partner_bid;
        self.knowledge.partner_hcp_floor += b.knowledge.partner_hcp_floor;
        let scoring = scoring_name(b);
        *self.boards_by_scoring.entry(scoring.clone()).or_default() += 1;
        *self
            .boards_by_generator
            .entry(b.generator.clone())
            .or_default() += 1;
        let mut seat = b.dealer;
        for (r, e) in b.reference.iter().zip(&b.replay) {
            let side = matches!(seat, Direction::East | Direction::West) as usize;
            let agree = (r == e) as usize;
            self.calls[side].total += 1;
            self.calls[side].agree += agree;
            let vul = b.vul.is_vulnerable(seat) as usize;
            self.by_caller_vul[vul].total += 1;
            self.by_caller_vul[vul].agree += agree;
            for a in [
                self.by_scoring.entry(scoring.clone()).or_default(),
                self.by_generator.entry(b.generator.clone()).or_default(),
            ] {
                a.total += 1;
                a.agree += agree;
            }
            seat = seat.next();
        }
        match b.first_divergence {
            None => self.auctions_match += 1,
            Some(i) => *self.first_divergence.entry(i).or_default() += 1,
        }
        self.contracts_match += b.contracts_match() as usize;
        self.runaway += b.runaway as usize;
        self.dd_tables += b.dd.is_some() as usize;
        // Par is tallied where the contracts differ: with a table from the
        // file every board has par, and scoring the identical ones would
        // only add ties.
        if let Some(p) = &b.par {
            for (i, (c, e)) in [
                (&p.reference_class, &p.reference_errors),
                (&p.ours_class, &p.ours_errors),
            ]
            .into_iter()
            .enumerate()
            {
                let t = &mut self.par_classes.entry(c.class).or_default()[i];
                t.boards += 1;
                t.imps += e.total() as i64;
                let d = &mut self.doubles[i];
                if let Some(taken) = c.double_chance {
                    d.chances += 1;
                    d.taken += taken as usize;
                }
                d.bad += c.bad_double as usize;
                d.bailed_out += c.bailed_out as usize;
            }
        }
        if let (Some(p), false) = (&b.par, b.contracts_match()) {
            self.par.scored += 1;
            let ours = imps((p.ours_ns - p.par_ns).abs());
            let reference = imps((p.reference_ns - p.par_ns).abs());
            match ours.cmp(&reference) {
                std::cmp::Ordering::Less => self.par.ours_closer += 1,
                std::cmp::Ordering::Greater => self.par.reference_closer += 1,
                std::cmp::Ordering::Equal => self.par.equal += 1,
            }
            self.par.imps_vs_reference += (reference - ours) as i64;
            let (r, o) = (&p.reference_errors, &p.ours_errors);
            self.par.errors_vs_reference += (r.total() - o.total()) as i64;
            self.par.contract_errors_vs_reference +=
                (r.contract_total() - o.contract_total()) as i64;
            self.par.doubling_errors_vs_reference +=
                (r.doubling_total() - o.doubling_total()) as i64;
        }
    }

    pub fn calls_all(&self) -> Agreement {
        Agreement {
            agree: self.calls[0].agree + self.calls[1].agree,
            total: self.calls[0].total + self.calls[1].total,
        }
    }

    pub fn auction_rate(&self) -> f64 {
        ratio(self.auctions_match, self.boards)
    }

    /// Net IMPs against par (ours minus BBA's, boards with differing
    /// contracts) spread over every board of the scenario.
    pub fn par_per_board(&self) -> f64 {
        if self.boards == 0 {
            0.0
        } else {
            self.par.imps_vs_reference as f64 / self.boards as f64
        }
    }

    pub fn contract_rate(&self) -> f64 {
        ratio(self.contracts_match, self.boards)
    }
}

/// "MP", "IMP", ... or "not recorded".
pub fn scoring_name(b: &BoardResult) -> String {
    match b.scoring {
        Some(bridge_types::ScoringMethod::Matchpoints) => "MP".into(),
        Some(bridge_types::ScoringMethod::IMP) => "IMP".into(),
        Some(other) => format!("{other:?}"),
        None => "not recorded (assumed MP)".into(),
    }
}

fn ratio(a: usize, b: usize) -> f64 {
    if b == 0 {
        0.0
    } else {
        a as f64 / b as f64
    }
}

/// A place where the engine first departs from the reference, with how often.
#[derive(Debug, Clone, Serialize)]
pub struct Divergence {
    /// The calls before the difference, e.g. `1NT P 2C P`.
    pub auction: String,
    pub reference: String,
    pub ours: String,
    pub count: usize,
    /// What the difference is worth: summed over the boards where the two
    /// sides reached different contracts and the deal has a double-dummy
    /// table, our contract's IMP distance from par subtracted from the
    /// reference's. Negative means our call costs.
    pub imps: i64,
    /// Up to five `(board index in Report::boards)`, for the A/B view.
    pub examples: Vec<usize>,
    pub scenarios: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Summary {
    pub total: Stats,
    pub scenarios: Vec<Stats>,
    /// Most frequent first.
    pub divergences: Vec<Divergence>,
    /// Most frequent first.
    pub problems: Vec<ProblemPoint>,
    /// Our calls read by a higher rule than chose them, by (chosen rule,
    /// rule read as, call). Most frequent first.
    pub read_as: Vec<ReadAsPoint>,
}

/// A (chosen rule, rule read as, call) that occurs in our auctions: a call
/// partner reads by a higher rule than the one that chose it.
#[derive(Debug, Clone, Serialize)]
pub struct ReadAsPoint {
    /// `file:line` of the rule that chose the call, and its priority.
    pub chosen: String,
    pub chosen_priority: Option<i64>,
    /// `file:line` of the rule the call was read as (None: none).
    pub read: Option<String>,
    pub read_priority: Option<i64>,
    pub call: String,
    pub count: usize,
    /// Up to five board indices, for the A/B view.
    pub examples: Vec<usize>,
    pub scenarios: Vec<String>,
}

/// A place in our auctions where a problem of one kind occurs.
#[derive(Debug, Clone, Serialize)]
pub struct ProblemPoint {
    pub kind: ProblemKind,
    /// The calls before the one at fault.
    pub auction: String,
    /// The call at fault.
    pub call: String,
    pub count: usize,
    /// Up to five board indices, for the A/B view.
    pub examples: Vec<usize>,
    pub scenarios: Vec<String>,
}

/// Short call text: `P` for pass, `1NT`, `X`.
pub fn short(c: &Call) -> String {
    match c {
        Call::Pass => "P".into(),
        other => other.to_pbn(),
    }
}

/// Who bid in an auction: nobody, one side only, or both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Contest {
    PassedOut,
    /// Only North-South made a call other than pass.
    Ns,
    /// Only East-West did.
    Ew,
    /// Both sides bid, doubled or redoubled.
    Both,
}

/// Who bid in `calls`, dealt by `dealer`.
pub fn contest(dealer: Direction, calls: &[Call]) -> Contest {
    let mut bid = [false; 2];
    let mut seat = dealer;
    for c in calls {
        if *c != Call::Pass {
            bid[matches!(seat, Direction::East | Direction::West) as usize] = true;
        }
        seat = seat.next();
    }
    match bid {
        [false, false] => Contest::PassedOut,
        [true, false] => Contest::Ns,
        [false, true] => Contest::Ew,
        [true, true] => Contest::Both,
    }
}

/// Which boards to count, by who bid in BBA's auction. BBA's auction
/// defines the board, so a board BBA bid uncontested stays uncontested
/// when our engine comes in on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AuctionFilter {
    #[default]
    All,
    UncontestedNs,
    UncontestedEw,
    Competitive,
}

impl AuctionFilter {
    pub const ALL: [AuctionFilter; 4] = [
        AuctionFilter::All,
        AuctionFilter::UncontestedNs,
        AuctionFilter::UncontestedEw,
        AuctionFilter::Competitive,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AuctionFilter::All => "all auctions",
            AuctionFilter::UncontestedNs => "uncontested, NS bid",
            AuctionFilter::UncontestedEw => "uncontested, EW bid",
            AuctionFilter::Competitive => "competitive",
        }
    }

    pub fn keeps(self, b: &BoardResult) -> bool {
        let c = contest(b.dealer, &b.reference);
        match self {
            AuctionFilter::All => true,
            AuctionFilter::UncontestedNs => c == Contest::Ns,
            AuctionFilter::UncontestedEw => c == Contest::Ew,
            AuctionFilter::Competitive => c == Contest::Both,
        }
    }
}

/// Statistics over `boards`: the total, and one per scenario by name.
pub fn tally<'a>(boards: impl IntoIterator<Item = &'a BoardResult>) -> (Stats, Vec<Stats>) {
    let mut total = Stats {
        name: "ALL".into(),
        ..Stats::default()
    };
    let mut by_scenario: BTreeMap<&str, Stats> = BTreeMap::new();
    for b in boards {
        total.add(b);
        by_scenario
            .entry(&b.scenario)
            .or_insert_with(|| Stats {
                name: b.scenario.clone(),
                ..Stats::default()
            })
            .add(b);
    }
    (total, by_scenario.into_values().collect())
}

pub fn summarize(boards: &[BoardResult]) -> Summary {
    let (total, scenarios) = tally(boards);
    let mut points: HashMap<(String, String, String), Divergence> = HashMap::new();
    for (i, b) in boards.iter().enumerate() {
        if let Some(d) = b.first_divergence {
            let auction = b.reference[..d]
                .iter()
                .map(short)
                .collect::<Vec<_>>()
                .join(" ");
            let key = (auction.clone(), short(&b.reference[d]), short(&b.replay[d]));
            let e = points.entry(key.clone()).or_insert_with(|| Divergence {
                auction,
                reference: key.1.clone(),
                ours: key.2.clone(),
                count: 0,
                imps: 0,
                examples: Vec::new(),
                scenarios: Vec::new(),
            });
            e.count += 1;
            if let Some(p) = &b.par {
                let ours = imps((p.ours_ns - p.par_ns).abs());
                let reference = imps((p.reference_ns - p.par_ns).abs());
                e.imps += (reference - ours) as i64;
            }
            if e.examples.len() < 5 {
                e.examples.push(i);
            }
            if !e.scenarios.contains(&b.scenario) {
                e.scenarios.push(b.scenario.clone());
            }
        }
    }
    let mut probs: HashMap<(ProblemKind, String, String), ProblemPoint> = HashMap::new();
    for (i, b) in boards.iter().enumerate() {
        for p in &b.problems {
            let auction = b.ours[..p.index.min(b.ours.len())]
                .iter()
                .map(short)
                .collect::<Vec<_>>()
                .join(" ");
            let call = b.ours.get(p.index).map(short).unwrap_or_default();
            let e = probs
                .entry((p.kind, auction.clone(), call.clone()))
                .or_insert_with(|| ProblemPoint {
                    kind: p.kind,
                    auction,
                    call,
                    count: 0,
                    examples: Vec::new(),
                    scenarios: Vec::new(),
                });
            e.count += 1;
            if e.examples.len() < 5 && !e.examples.contains(&i) {
                e.examples.push(i);
            }
            if !e.scenarios.contains(&b.scenario) {
                e.scenarios.push(b.scenario.clone());
            }
        }
    }
    let mut problems: Vec<ProblemPoint> = probs.into_values().collect();
    // Ties are broken on the whole key, so the order never depends on the
    // hash map's.
    problems.sort_by(|a, b| {
        (b.count, &a.auction, &a.call, a.kind).cmp(&(a.count, &b.auction, &b.call, b.kind))
    });
    let mut reads: HashMap<(String, Option<String>, String), ReadAsPoint> = HashMap::new();
    for (i, b) in boards.iter().enumerate() {
        for r in &b.read_as {
            let e = reads
                .entry((r.chosen.clone(), r.read.clone(), r.call.clone()))
                .or_insert_with(|| ReadAsPoint {
                    chosen: r.chosen.clone(),
                    chosen_priority: r.chosen_priority,
                    read: r.read.clone(),
                    read_priority: r.read_priority,
                    call: r.call.clone(),
                    count: 0,
                    examples: Vec::new(),
                    scenarios: Vec::new(),
                });
            e.count += 1;
            if e.examples.len() < 5 && !e.examples.contains(&i) {
                e.examples.push(i);
            }
            if !e.scenarios.contains(&b.scenario) {
                e.scenarios.push(b.scenario.clone());
            }
        }
    }
    let mut read_as: Vec<ReadAsPoint> = reads.into_values().collect();
    read_as.sort_by(|a, b| {
        (b.count, &a.chosen, &a.read, &a.call).cmp(&(a.count, &b.chosen, &b.read, &b.call))
    });
    let mut divergences: Vec<Divergence> = points.into_values().collect();
    divergences.sort_by(|a, b| {
        (b.count, &a.auction, &a.reference, &a.ours).cmp(&(
            a.count,
            &b.auction,
            &b.reference,
            &b.ours,
        ))
    });
    Summary {
        total,
        scenarios,
        divergences,
        problems,
        read_as,
    }
}
