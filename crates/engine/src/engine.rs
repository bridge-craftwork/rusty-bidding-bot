//! Replaying an auction (interpretation) and choosing a call (selection).

use std::sync::{Arc, Mutex, OnceLock};

use bidspec::ast::{Alert, CallSpec, Expr, PatternCall, StrainSpec};
use bridge_card::Card;
use bridge_types::{Call, Direction, Hand, ScoringMethod, Vulnerability};
use serde::Serialize;

use crate::eval::{strain_of_suit, suit_of_strain, Bindings, Ctx, PrivateCache, Val};
use crate::facts::{Facts, Valuation};
use crate::knowledge::{Range, SeatKnowledge, ShownKind, ShownSrc, Tri};
use crate::lru::{base_cap, Budget, LruMap};
use crate::macros::Alt;
use crate::position::{side, Ask, Forcing, Position, SideState};
use crate::sample;
use crate::system::{RuleEntry, RuleRef, System};

mod heard;
pub use heard::condition as heard_condition;
mod listing;
use listing::{alts_text, public_failure, tri_word, Rejected};
pub use listing::{CompeteListing, RuleListing, RuleOption, RuleRejection};

/// A candidate: one rule, one concrete call, and the variable bindings that
/// produced it.
#[derive(Debug, Clone)]
struct Cand {
    entry: usize,
    call: Call,
    b: Bindings,
    /// Hand-independent rank: priority, then descriptiveness.
    priority: i64,
    descriptiveness: f64,
}

impl Cand {
    /// Ranks higher than `o` on the hand-independent keys.
    fn outranks(&self, o: &Cand) -> bool {
        (self.priority, self.descriptiveness) > (o.priority, o.descriptiveness)
    }
}

/// One call of an interpreted auction.
#[derive(Debug, Clone, Serialize)]
pub struct Step {
    pub caller: Direction,
    pub call: Call,
    /// The rule that gave the call its meaning, if any.
    pub rule: Option<RuleRef>,
    pub explanation: Option<String>,
    pub alert: Option<Alert>,
    /// The rule marked the call `artificial`: not a place to play.
    pub artificial: bool,
    /// What the caller's hand is known to hold after this call.
    pub knowledge: SeatKnowledge,
    /// What the table is told: the rule's description and what the call
    /// newly showed, suits spelled out (`explain::explanation`): "5+
    /// spades; 10-21 HCP". Empty for a call no rule reads that showed
    /// nothing. Written for the engine's audience (`Engine::with_audience`,
    /// `Audience::Human` unless set); `announcement_for` writes it for
    /// another.
    pub announcement: String,
    /// What the announcement is made from, to write it for any audience.
    /// Serialized as the robot explanation standard's structure
    /// (`explain::Standard`): the line, its keys and flags with what the
    /// call changed, the convention and the text.
    #[serde(rename = "standard", serialize_with = "serialize_standard")]
    pub announced: crate::explain::Announced,
    /// Problems met while interpreting (unknown terms, contradictions).
    pub warnings: Vec<String>,
    /// What the opponents announced for this call and how it was read
    /// (`Engine::interpret_with`); `None` when nothing was heard.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heard: Option<Heard>,
    /// What a pass denied by `we.compete` (docs/phase-b/we-compete.md
    /// §4), where an enforced scope held: absent elsewhere.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compete: Option<String>,
}

fn serialize_standard<S: serde::Serializer>(
    a: &crate::explain::Announced,
    ser: S,
) -> Result<S::Ok, S::Error> {
    a.standard().serialize(ser)
}

/// An opponent's announced meaning of one call, and what the engine made
/// of it (`crate::meanings`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Heard {
    /// The text as announced.
    pub text: String,
    /// The convention name the pack's table matched (`announced-names.toml`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The card changes that name made in their side's card.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sets: Vec<String>,
    /// What the text was read to add to the call's meaning, as conditions
    /// (`hcp=15..17`, `S>=5`): for a call no rule read, all it was read to
    /// show; for one a rule read, the parts that narrowed the rule's
    /// reading (`read`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shows: Vec<String>,
    /// How the text met the rule's reading of the call.
    #[serde(skip_serializing_if = "HeardRead::is_nothing")]
    pub read: HeardRead,
    /// The text marked the call artificial.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub artificial: bool,
    /// The force the text named.
    #[serde(skip_serializing_if = "is_no_force")]
    pub forcing: Forcing,
}

/// How an announced text met the engine's own reading of the call
/// (Rick, 2026-11-20).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HeardRead {
    /// The text says nothing the parser reads (or only a name).
    #[default]
    Nothing,
    /// No rule read the call: what the text says is what it shows.
    Unread,
    /// A rule read the call and the text narrowed it (`shows`).
    Narrowed,
    /// A rule read the call and the text says nothing it does not.
    Agrees,
    /// A rule read the call and the text contradicts it, and what the
    /// caller showed before too: the rule's reading is kept and the text
    /// ignored.
    Contradicts,
    /// A rule read the call but the text describes another agreement (it
    /// contradicts the rule, leaves out the rule's main promise, or
    /// reaches below its floor): the caller shows what it showed before
    /// plus the text, with the text's flags.
    Replaced,
}

impl HeardRead {
    pub fn is_nothing(&self) -> bool {
        *self == HeardRead::Nothing
    }
}

fn is_no_force(f: &Forcing) -> bool {
    *f == Forcing::None
}

#[derive(Debug, Clone, Serialize)]
pub struct Interpretation {
    pub steps: Vec<Step>,
    pub position: Position,
}

/// How one candidate fared when choosing a call.
#[derive(Debug, Clone, Serialize)]
pub struct CandidateTrace {
    pub call: Call,
    pub rule: RuleRef,
    pub explanation: String,
    pub priority: i64,
    /// Share of hands (consistent with what the caller has shown) that this
    /// call would rule out: higher says more.
    pub descriptiveness: f64,
    pub prefer: Option<f64>,
    /// "chosen", "outranked", or why the hand does not qualify.
    pub outcome: String,
}

/// The engine's call at one position, and how every candidate fared.
#[derive(Debug, Clone, Serialize)]
pub struct Choice {
    pub call: Call,
    pub explanation: String,
    pub alert: Option<Alert>,
    pub rule: Option<RuleRef>,
    /// Every candidate considered, best-ranked first.
    pub candidates: Vec<CandidateTrace>,
    pub warnings: Vec<String>,
    /// `we.compete` where a `compete when` scope holds (absent outside).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compete: Option<CompeteTrace>,
    /// How close the contract decision was, where the chosen rule read `we.place` or
    /// `we.worth_ask` (absent otherwise; docs/CONTRACT.md "closeness").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closeness: Option<crate::place::Closeness>,
}

/// `we.compete` at the position of a choice (docs/phase-b/we-compete.md
/// §3.6): the scope that holds, whether the engine acts on it, and the
/// model's answer for the hand.
#[derive(Debug, Clone, Serialize)]
pub struct CompeteTrace {
    /// The scope's name (`compete <name> when ...`), else its module.
    pub scope: String,
    pub source: RuleRef,
    /// The engine acts on the answer here (`enforce`); false: shadow mode.
    pub enforced: bool,
    /// The answer in the strain reported (null where the question does not
    /// arise: their contract is not a suit bid).
    pub eval: Option<crate::compete::StrainEval>,
    /// Where the call made differs from the answer: `act, passed`,
    /// `double, passed`, `stop, bid`, `stop, doubled`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub differs: Option<&'static str>,
    /// What the engine did when no call fitted the answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback: Option<String>,
    /// How the enforced answer changed the choice (a pass lifted, a bid
    /// above the ceiling removed).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effect: Option<CompeteEffect>,
}

/// How an enforced `we.compete` changed a choice.
#[derive(Debug, Clone, Serialize)]
pub struct CompeteEffect {
    pub text: String,
    /// The outcome given the candidates it set aside.
    #[serde(skip)]
    pub reason: String,
    #[serde(skip)]
    pub removed: Vec<usize>,
}

/// Where the call made differs from the answer (`CompeteTrace::differs`).
pub(crate) fn compete_differs(ct: &CompeteTrace, call: &Call) -> Option<&'static str> {
    use crate::compete::Answer;
    match (ct.eval.as_ref()?.answer, call) {
        (Answer::Act, Call::Pass) => Some("act, passed"),
        (Answer::Double, Call::Pass) => Some("double, passed"),
        (Answer::Stop, Call::Bid { .. }) => Some("stop, bid"),
        (Answer::Stop, Call::Double) => Some("stop, doubled"),
        _ => None,
    }
}

/// The engine's call, with everything needed to explain it.
#[derive(Debug, Clone, Serialize)]
pub struct Decision {
    pub call: Call,
    pub explanation: String,
    pub alert: Option<Alert>,
    pub rule: Option<RuleRef>,
    /// Every candidate considered, best-ranked first.
    pub candidates: Vec<CandidateTrace>,
    /// The auction as interpreted up to this call.
    pub auction: Interpretation,
    pub warnings: Vec<String>,
    /// `we.compete` where a scope holds (`Choice::compete`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compete: Option<CompeteTrace>,
    /// As `Choice::closeness`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closeness: Option<crate::place::Closeness>,
}

/// The sample hands consistent with what a seat has shown (indices into
/// `Engine::pool`; the whole pool when none is), and `serial`, a number
/// naming that set: equal sets have equal serials (`Engine::interned`),
/// whatever constraints produced them.
struct Consistent {
    ids: Vec<u32>,
    /// The same set as bits, one per pool hand.
    bits: Vec<u64>,
    serial: usize,
    /// The set's likely ranges by side (`Engine::likely_of`), counted once.
    likely: [OnceLock<Option<crate::knowledge::Likely>>; 2],
}

/// What a consistent set is found from: the seat and the interned
/// constraints it has shown (`Engine::consistent_hands`).
#[derive(Clone, PartialEq, Eq, Hash)]
struct ConsistentKey {
    actor: u8,
    ids: Vec<u32>,
}

/// A condition's verdict on pool hands, worked out lazily: `computed` marks
/// the hands judged so far, `value` those it held for.
struct Verdicts {
    computed: Vec<u64>,
    value: Vec<u64>,
}

impl Verdicts {
    /// What one owns on the heap for a pool of `words` words.
    fn bytes(words: usize) -> usize {
        2 * words * 8 + std::mem::size_of::<Mutex<Verdicts>>() + 16
    }
}

type VerdictMap<K> = Mutex<LruMap<K, Arc<Mutex<Verdicts>>>>;

/// What a candidate list owns on the heap, near enough to budget the cache
/// by (`lru::Budget`): the list, each candidate's bindings (a hash map of
/// names to values) and the warnings.
fn cand_list_bytes(cands: &[Cand], warnings: &[String]) -> usize {
    let slot = std::mem::size_of::<(String, Val)>() + 1;
    cands.len() * std::mem::size_of::<Cand>()
        + cands
            .iter()
            .map(|c| {
                c.b.capacity() * slot
                    + c.b
                        .iter()
                        .map(|(k, v)| {
                            k.capacity()
                                + match v {
                                    Val::Ask(s, l) => s.capacity() + l.capacity(),
                                    _ => 0,
                                }
                        })
                        .sum::<usize>()
            })
            .sum::<usize>()
        + warnings.iter().map(|w| w.capacity() + 24).sum::<usize>()
}

type IndexCache = LruMap<ConsistentKey, Arc<Consistent>>;

/// The candidates at a position, with the warnings met finding them.
type CandEntry = Arc<(Vec<Cand>, Vec<String>)>;

/// The candidate lists kept (about 160 KB each on a mixed corpus), least
/// recently used first out (`LruMap`).
type CandCache = LruMap<String, CandEntry>;

/// What a position is made of: the calls so far and the board's
/// conditions. The candidates at a position depend on nothing else (never
/// on a hand), so they are found once per auction prefix and shared by the
/// boards that reach it: many share the first few calls. (Caching the
/// position after each call as well cost 18 GB over the corpus for a
/// small gain: deeper auctions rarely repeat.)
fn pos_key(pos: &Position) -> String {
    let mut k = format!("{:?} {:?} {:?}", pos.dealer, pos.vul, pos.scoring);
    for c in &pos.calls {
        k.push(' ');
        k.push_str(&c.to_pbn());
    }
    // What an announced meaning added to a call no rule read is part of
    // the position too (`Position::heard`).
    if !pos.heard.is_empty() {
        k.push_str(" | ");
        k.push_str(&pos.heard);
    }
    k
}

/// What the hands consistent with `actor`'s calls are found from: the
/// constraints it has shown (`Engine::consistent_hands`).
fn consistent_key(pos: &Position, actor: Direction) -> ConsistentKey {
    ConsistentKey {
        actor: actor.to_index() as u8,
        ids: pos.knowledge(actor).constraint_ids.clone(),
    }
}

/// TEST ONLY (the oracle study): the slack the oracle reads partner's hand
/// to (`Engine::choose_oracle`), -1 for off. Set once by the CLI's hidden
/// `--oracle` flag, which is the only switch: no environment variable
/// turns it on, and nothing in the engine, the WASM build or the seat
/// service calls `set_oracle`.
static ORACLE_SLACK: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

/// Turn the oracle on (`Some(slack)`, 0 exact) or off. Test tools only.
pub fn set_oracle(slack: Option<i32>) {
    ORACLE_SLACK.store(slack.unwrap_or(-1), std::sync::atomic::Ordering::Relaxed);
}

/// The oracle's slack when a test tool turned it on.
pub fn oracle() -> Option<i32> {
    let v = ORACLE_SLACK.load(std::sync::atomic::Ordering::Relaxed);
    (v >= 0).then_some(v)
}

pub struct Engine {
    /// By side: 0 = North-South, 1 = East-West.
    systems: [Arc<System>; 2],
    /// By side: how each side counts points (its tuning's
    /// `valuation.nt_length_points`, else its card's `general.style`).
    valuation: [Valuation; 2],
    /// By side: the tuning profile it plays and the values it reads.
    tuning: [Arc<crate::tuning::SideTuning>; 2],
    /// By side: the cards the systems were made from, and the rules, for
    /// the variants an announced convention name asks for (`variant`).
    cards: [Card; 2],
    rules: Arc<crate::RuleSet>,
    /// Engines whose cards carry what the opponents announced, by the
    /// changes made (`variant`).
    variants: Mutex<LruMap<String, Arc<Engine>>>,
    pool: Arc<Vec<Facts>>,
    consistent: Mutex<IndexCache>,
    /// Serial numbers of the distinct consistent sets (`Consistent`).
    interned: Mutex<LruMap<Vec<u64>, usize>>,
    /// The next serial number: they only go up, so one given after the
    /// interned sets were trimmed is never one already used in a key.
    next_serial: std::sync::atomic::AtomicUsize,
    /// Residual constraints' verdicts on the pool, by seat and interned
    /// constraint (`consistent_hands`).
    atoms: VerdictMap<(u8, u32)>,
    /// A hand-only `shows`' verdicts on the pool, by side, rule, call and
    /// bindings (`descriptiveness_of`).
    shows_verdicts: VerdictMap<String>,
    descriptiveness: Mutex<LruMap<String, f64>>,
    cands: Mutex<CandCache>,
    /// The bytes the caches above may hold, shared with the variant
    /// engines (`RBB_CACHE_MB`; `lru::Budget`).
    budget: Arc<Budget>,
    /// Who `Step::announcement` is written for.
    audience: crate::explain::Audience,
    /// Whose alerting rules `alert` follows (`alerts.toml`).
    regulator: crate::alerting::Regulator,
    /// Soft stated ranges (`with_soft_meanings`): the HCP / total-point
    /// margin and the suit-length margin an announced range is widened by.
    /// `(0, 0)`, off, by default.
    soft_meanings: (i32, i32),
}

/// `RBB_SOFT_MEANINGS=<hcp>,<len>` (`Engine::with_soft_meanings`): the
/// margins as two integers, e.g. `2,1`; anything else is off.
fn soft_meanings_from_env() -> (i32, i32) {
    std::env::var("RBB_SOFT_MEANINGS")
        .ok()
        .and_then(|v| {
            let (h, l) = v.split_once(',')?;
            Some((h.trim().parse::<i32>().ok()?, l.trim().parse::<i32>().ok()?))
        })
        .map_or((0, 0), |(h, l)| (h.max(0), l.max(0)))
}

impl Step {
    /// What the table is told about this call, written for `audience`
    /// (`announcement` is the engine's audience's).
    pub fn announcement_for(&self, audience: crate::explain::Audience) -> String {
        self.announced.render(audience)
    }
}

impl Engine {
    /// An engine where North-South play `ns` and East-West play `ew` with
    /// `rules` (modules in a stable order, e.g. sorted by file).
    ///
    /// Both cards must be in the rules' vocabulary (loaded with
    /// `rules.vocab`): a card read through another vocabulary could resolve
    /// a field, an alias or a default differently from the one the rules
    /// were checked against, so this panics rather than bid with it.
    ///
    /// Each side plays the tuning profile its card chooses
    /// (`metadata.tuning`, or during the migration `general.style` /
    /// `general.system`); a card naming a profile the rules do not have
    /// panics too: use [`Engine::new_tuned`] for cards from outside.
    pub fn new(ns: &Card, ew: &Card, rules: &crate::RuleSet) -> Engine {
        Engine::new_tuned(ns, ew, rules, &Default::default()).unwrap_or_else(|e| panic!("{e}"))
    }

    /// An engine where North-South play `ns` and East-West `ew`, each side
    /// with its tuning `choices` (explicit profile and values set; by side,
    /// 0 = North-South): an error for a profile the rules do not have or a
    /// value they refuse. Panics as [`Engine::new`] for a card in another
    /// vocabulary.
    pub fn new_tuned(
        ns: &Card,
        ew: &Card,
        rules: &crate::RuleSet,
        choices: &[crate::tuning::TuningChoice; 2],
    ) -> Result<Engine, String> {
        for (side, card) in [("North-South", ns), ("East-West", ew)] {
            assert!(
                *card.vocabulary() == rules.vocab,
                "{side}'s card is in card vocabulary {} but the rules use {}: \
                 load cards with the rule set's vocabulary",
                card.vocabulary().id(),
                rules.vocab.id()
            );
        }
        let modules = &rules.modules;
        let side = |card: &Card, choice, name: &str| {
            crate::tuning::resolve(&rules.tuning, card, choice).map_err(|e| format!("{name}: {e}"))
        };
        let (ns, ns_tuning) = side(ns, &choices[0], "North-South")?;
        let (ew, ew_tuning) = side(ew, &choices[1], "East-West")?;
        let budget = Budget::from_env();
        Ok(Engine {
            systems: [
                Arc::new(System::new_with_relay(
                    &ns,
                    modules,
                    &ns_tuning,
                    &rules.relay,
                )),
                Arc::new(System::new_with_relay(
                    &ew,
                    modules,
                    &ew_tuning,
                    &rules.relay,
                )),
            ],
            valuation: [
                Valuation::for_side(&ns, &ns_tuning),
                Valuation::for_side(&ew, &ew_tuning),
            ],
            tuning: [Arc::new(ns_tuning), Arc::new(ew_tuning)],
            cards: [ns, ew],
            rules: Arc::new(rules.clone()),
            variants: Mutex::new(LruMap::with_cap(crate::lru::VARIANT_LIMIT)),
            pool: Arc::new(sample::pool()),
            consistent: Mutex::new(LruMap::with_budget(base_cap(), &budget)),
            interned: Mutex::new(LruMap::with_budget(base_cap(), &budget)),
            next_serial: Default::default(),
            atoms: Mutex::new(LruMap::with_budget(base_cap(), &budget)),
            shows_verdicts: Mutex::new(LruMap::with_budget(base_cap(), &budget)),
            descriptiveness: Mutex::new(LruMap::with_budget(base_cap() * 4, &budget)),
            cands: Mutex::new(LruMap::with_budget(base_cap(), &budget)),
            budget,
            audience: Default::default(),
            regulator: Default::default(),
            soft_meanings: soft_meanings_from_env(),
        })
    }

    /// The tuning `seat`'s side plays: its profile and every value.
    pub fn tuning(&self, seat: Direction) -> &crate::tuning::SideTuning {
        &self.tuning[side(seat)]
    }

    /// The card `seat`'s side plays (its profile's `[card]` filled in).
    pub fn card(&self, seat: Direction) -> &Card {
        &self.cards[side(seat)]
    }

    /// Alert and announce calls as `regulator` asks (`Regulator::Acbl` by
    /// default): where an entry of the rules' `alerts.toml` is written for
    /// the call, the rule that makes it and the card, its kind for the
    /// regulator; elsewhere the rule's own `alert` / `announce` flag. Only
    /// `alert` changes: what a call means and how it is bid do not.
    pub fn with_regulator(mut self, regulator: crate::alerting::Regulator) -> Engine {
        self.regulator = regulator;
        self.variants.lock().unwrap().clear();
        self
    }

    /// Read the opponents' announced ranges as soft: HCP and total-point
    /// ranges widened by `hcp` points each way and suit lengths by `len`
    /// cards (a stated 11-17 HCP, 2-5 spades read with `(2, 1)` as 9-19,
    /// 1-6). The 2026 Brill Cup scan found 14.6% of stated ranges excluding
    /// the caller's hand, 2.6% after widening by 2 and 1. **Off by default**
    /// (`(0, 0)`); to A/B it, `RBB_SOFT_MEANINGS=2,1` in the environment
    /// of any `rbb` command, or this setter, then compare with and without.
    /// A statement that is hard (an exact NT range) is widened too: it is
    /// meant for the non-NT calls first.
    pub fn with_soft_meanings(mut self, hcp: i32, len: i32) -> Engine {
        self.soft_meanings = (hcp.max(0), len.max(0));
        self.variants.lock().unwrap().clear();
        self
    }

    /// Whose alerting rules the engine follows.
    pub fn regulator(&self) -> crate::alerting::Regulator {
        self.regulator
    }

    /// How the table is told of `call` after `pos` when the rule `entry`
    /// makes it (or reads it), `rule_alert` being its own flag filled in
    /// and `explanation` its text: the regulator's kind where an
    /// `alerts.toml` entry decides (`AlertTable::decide`), else the flag.
    /// `call_modules` are the modules of every rule that makes the same
    /// call here.
    fn table_alert<'a>(
        &self,
        pos: &Position,
        call: &Call,
        entry: &RuleEntry,
        rule_alert: Option<Alert>,
        explanation: &str,
        call_modules: impl IntoIterator<Item = &'a str> + Clone,
    ) -> (
        Option<Alert>,
        Result<crate::alerting::Decided, crate::alerting::Fallback>,
    ) {
        let decided = self.rules.alerts.decide(
            self.regulator,
            &self.cards[side(pos.next_caller())],
            &pos.calls,
            call,
            &entry.source.module,
            call_modules,
            rule_alert.is_some(),
        );
        let Ok(d) = &decided else {
            return (rule_alert, decided);
        };
        let text = match &rule_alert {
            Some(Alert::Alert { text, .. }) => text.clone(),
            Some(Alert::Announce { text }) => Some(text.clone()),
            None => None,
        };
        use bidspec::alerts::AlertRule;
        let alert = match d.rule {
            AlertRule::None => None,
            AlertRule::Alert | AlertRule::Delayed => Some(Alert::Alert {
                text,
                delayed: d.rule == AlertRule::Delayed,
            }),
            // An announcement says what the call is: the rule's text, or
            // failing one its explanation.
            // An entry that words the announcement (`text`) wins.
            AlertRule::Announce => Some(Alert::Announce {
                text: d
                    .text
                    .clone()
                    .or(text)
                    .unwrap_or_else(|| explanation.to_string()),
            }),
        };
        (alert, decided)
    }

    /// How the table is told of `call` after `pos` under the engine's
    /// regulator, when the rule at `rule` (file and line) makes it: the
    /// alert, and the `alerts.toml` entry that decided it or why the
    /// rule's own flag stands. `None` when no rule there makes the call.
    /// What `rbb bid alerts` reports the engine doing.
    #[allow(clippy::type_complexity)]
    pub fn alert_at(
        &self,
        pos: &Position,
        call: &Call,
        rule: &RuleRef,
    ) -> Option<(
        Option<Alert>,
        Result<crate::alerting::Decided, crate::alerting::Fallback>,
    )> {
        let actor = pos.next_caller();
        let sys = &self.systems[side(actor)];
        let cands = self.cands_at(pos, &pos_key(pos));
        let same: Vec<&Cand> = cands.0.iter().filter(|c| &c.call == call).collect();
        let c = same.iter().find(|c| sys.rules[c.entry].source == *rule)?;
        let entry = &sys.rules[c.entry];
        let ctx = self.ctx(pos, actor, None, entry);
        let explanation = ctx.interpolate(&entry.rule.explanation, &mut c.b.clone());
        let filled = fill_alert(&entry.rule.alert, &ctx, &c.b);
        let modules = same
            .iter()
            .map(|o| sys.rules[o.entry].source.module.as_str());
        let (alert, decided) = self.table_alert(pos, call, entry, filled, &explanation, modules);
        // As the call reads: `{known(...)}` filled.
        let (_, alert) = self.known_as_read(pos, call, String::new(), alert);
        Some((alert, decided))
    }

    /// The explanation and alert of `call` at `pos` where they still carry
    /// a `{known(...)}`: those of the call interpreted at `pos`. Others
    /// are returned as they are.
    fn known_as_read(
        &self,
        pos: &Position,
        call: &Call,
        explanation: String,
        alert: Option<Alert>,
    ) -> (String, Option<Alert>) {
        const OPEN: &str = "{known(";
        let alert_text = |a: &Option<Alert>| match a {
            Some(Alert::Alert { text: Some(t), .. }) | Some(Alert::Announce { text: t }) => {
                Some(t.contains(OPEN))
            }
            _ => None,
        };
        let (e_known, a_known) = (explanation.contains(OPEN), alert_text(&alert) == Some(true));
        if !e_known && !a_known {
            return (explanation, alert);
        }
        let step = self.advance(&mut pos.clone(), call);
        (
            if e_known {
                step.explanation.unwrap_or(explanation)
            } else {
                explanation
            },
            if a_known { step.alert.or(alert) } else { alert },
        )
    }

    /// Fill the `{known(...)}` placeholders of `text`, the explanation or
    /// alert of `caller`'s call made by `entry`'s rule: `known(honours)`
    /// the honour facts the call made known (`explain::honour_facts`),
    /// `known(<term>)` the range of the numeric seat term `partner.<term>`
    /// after the call (`explain::range_text`). `before` is the position
    /// before the call, `after` the caller's knowledge after it; `hand:
    /// None` gives the table's view, no seat's cards removed. A
    /// placeholder that cannot be read stays as written.
    fn fill_known(
        &self,
        text: &str,
        before: &Position,
        caller: Direction,
        entry: &RuleEntry,
        after: &crate::knowledge::SeatKnowledge,
    ) -> String {
        const OPEN: &str = "{known(";
        if !text.contains(OPEN) {
            return text.to_string();
        }
        let mut after_pos: Option<Position> = None;
        let mut out = String::new();
        let mut rest = text;
        while let Some(open) = rest.find(OPEN) {
            out.push_str(&rest[..open]);
            let Some(end) = rest[open..].find(")}") else {
                break;
            };
            let inner = rest[open + OPEN.len()..open + end].trim();
            let shown = if inner == "honours" {
                Some(crate::explain::honour_facts(
                    before.knowledge(caller).hon.as_deref(),
                    after.hon.as_deref(),
                ))
            } else {
                crate::eval::placeholder_expr(&format!("partner.{inner}")).and_then(|e| {
                    let eval = |p: &Position| {
                        let ctx = Ctx {
                            pos: p,
                            actor: caller.partner(),
                            hand: None,
                            params: &self.systems[side(caller)].params[entry.module],
                            valuation: self.valuation[side(caller)],
                            private: None,
                        };
                        match ctx.eval(&e, &mut Bindings::default()) {
                            Ok(Val::Num(r)) => Some(r),
                            _ => None,
                        }
                    };
                    let b = eval(before)?;
                    let ap = after_pos.get_or_insert_with(|| {
                        let mut p = before.clone();
                        p.knowledge[caller.to_index()] = after.clone();
                        p
                    });
                    Some(crate::explain::range_text(b, eval(ap)?))
                })
            };
            out.push_str(&shown.unwrap_or_else(|| rest[open..open + end + 2].to_string()));
            rest = &rest[open + end + 2..];
        }
        out.push_str(rest);
        out
    }

    /// Write `Step::announcement` for `audience` (`Audience::Human` by
    /// default; the seat service's robots read `Audience::Brill`).
    pub fn with_audience(mut self, audience: crate::explain::Audience) -> Engine {
        self.audience = audience;
        self
    }

    /// Who `Step::announcement` is written for.
    pub fn audience(&self) -> crate::explain::Audience {
        self.audience
    }

    /// Count total points differently (weights in quarter points).
    pub fn with_valuation(mut self, valuation: Valuation) -> Engine {
        self.valuation = [valuation; 2];
        self.variants.lock().unwrap().clear();
        self.descriptiveness.lock().unwrap().clear();
        self.consistent.lock().unwrap().clear();
        self.cands.lock().unwrap().clear();
        self
    }

    /// The candidates at `pos`, computed once per position (`pos_key`).
    fn cands_at(&self, pos: &Position, key: &str) -> Arc<(Vec<Cand>, Vec<String>)> {
        if let Some(c) = self.cands.lock().unwrap().get(key) {
            return c;
        }
        let mut warnings = Vec::new();
        let cands = self.candidates(pos, pos.next_caller(), &mut warnings, None);
        let heap = key.len() + cand_list_bytes(&cands, &warnings);
        let c = Arc::new((cands, warnings));
        self.cands
            .lock()
            .unwrap()
            .insert_sized(key.to_string(), c.clone(), heap);
        c
    }

    /// How the candidate-list cache has done: (hits, misses, lists kept).
    pub fn cand_cache_stats(&self) -> (u64, u64, usize) {
        let c = self.cands.lock().unwrap();
        let (hits, misses) = c.stats();
        (hits, misses, c.len())
    }

    /// The bytes the engine's caches (its variants' included) are charged
    /// now, and their budget (`RBB_CACHE_MB`), with each cache's own and
    /// its entries: (name, bytes, entries).
    pub fn cache_memory(&self) -> (usize, usize, Vec<(&'static str, usize, usize)>) {
        fn one<K: std::hash::Hash + Eq, V: Clone>(
            name: &'static str,
            m: &Mutex<LruMap<K, V>>,
        ) -> (&'static str, usize, usize) {
            let m = m.lock().unwrap();
            (name, m.bytes(), m.len())
        }
        let each = vec![
            one("cands", &self.cands),
            one("consistent", &self.consistent),
            one("interned", &self.interned),
            one("atoms", &self.atoms),
            one("shows_verdicts", &self.shows_verdicts),
            one("descriptiveness", &self.descriptiveness),
            one("variants", &self.variants),
        ];
        (self.budget.used(), self.budget.limit(), each)
    }

    pub fn system(&self, seat: Direction) -> &System {
        &self.systems[side(seat)]
    }

    /// How `seat`'s side counts points (its card's `general.style`).
    pub fn valuation(&self, seat: Direction) -> Valuation {
        self.valuation[side(seat)]
    }

    fn ctx<'a>(
        &'a self,
        pos: &'a Position,
        actor: Direction,
        hand: Option<&'a Facts>,
        entry: &RuleEntry,
    ) -> Ctx<'a> {
        Ctx {
            pos,
            actor,
            hand,
            params: &self.systems[side(actor)].params[entry.module],
            valuation: self.valuation[side(actor)],
            private: None,
        }
    }

    /// Every rule of `actor`'s side whose context holds, expanded to legal
    /// calls, ranked best first on the hand-independent keys. With
    /// `rejected`, each rule (or expanded call) that does not get through
    /// is recorded there with the reason (`rbb bid rules --all`); the
    /// candidates are the same either way.
    fn candidates(
        &self,
        pos: &Position,
        actor: Direction,
        warnings: &mut Vec<String>,
        mut rejected: Option<&mut Vec<Rejected>>,
    ) -> Vec<Cand> {
        let sys = &self.systems[side(actor)];
        let auction = pos.auction();
        let mut out = Vec::new();
        for (i, entry) in sys.rules.iter().enumerate() {
            let ctx = self.ctx(pos, actor, None, entry);
            let mut b = Bindings::default();
            if let Some(j) = entry
                .patterns
                .iter()
                .position(|alts| !match_any(alts, &pos.calls, &ctx, &mut b))
            {
                if let Some(r) = rejected.as_deref_mut() {
                    r.push(Rejected {
                        entry: i,
                        call: None,
                        stage: "after",
                        reason: format!(
                            "after {}: no alternative matches",
                            alts_text(&entry.patterns[j])
                        ),
                    });
                }
                continue;
            }
            let mut holds = true;
            for c in &entry.conditions {
                match ctx.cond(c, &mut b) {
                    Ok(Tri::True) => {}
                    Ok(t) => {
                        holds = false;
                        if let Some(r) = rejected.as_deref_mut() {
                            r.push(Rejected {
                                entry: i,
                                call: None,
                                stage: "context-when",
                                reason: format!(
                                    "context `when {c}` is {}: `{}`",
                                    tri_word(t),
                                    first_failing(&ctx, c, &mut b.clone())
                                ),
                            });
                        }
                    }
                    Err(e) => {
                        warnings.push(format!("{}:{}: {e}", entry.source.file, entry.source.line));
                        holds = false;
                        if let Some(r) = rejected.as_deref_mut() {
                            r.push(Rejected {
                                entry: i,
                                call: None,
                                stage: "context-when",
                                reason: format!("context `when {c}`: error: {e}"),
                            });
                        }
                    }
                }
                if !holds {
                    break;
                }
            }
            if !holds {
                continue;
            }
            let expanded = expand(&entry.rule.call, &ctx, b, &auction);
            if expanded.is_empty() {
                if let Some(r) = rejected.as_deref_mut() {
                    r.push(Rejected {
                        entry: i,
                        call: None,
                        stage: "call",
                        reason: format!("call `{}` names no call here", entry.rule.call),
                    });
                }
            }
            for (call, b) in expanded {
                // A `when` whose public parts cannot hold rules the rule out
                // (`x is not M` with x = M; `partner.M>=4` before partner has
                // shown four; `style is bba` under another style), whatever
                // it also says about the caller's hand, which is never judged
                // here: it is not known yet (see `publicly_impossible`).
                let impossible = entry
                    .rule
                    .when
                    .as_ref()
                    .is_some_and(|w| crate::eval::publicly_impossible(&ctx, w, &b));
                if auction.is_legal(&call) && !impossible {
                    out.push(Cand {
                        entry: i,
                        call,
                        b,
                        priority: entry.rule.priority.unwrap_or(0),
                        descriptiveness: 0.0,
                    });
                } else if let Some(r) = rejected.as_deref_mut() {
                    let legal = auction.is_legal(&call);
                    let reason = match &entry.rule.when {
                        Some(w) if legal => format!(
                            "`when {w}`: public part not true: {}",
                            public_failure(&ctx, w, &b).unwrap_or_default()
                        ),
                        _ => format!("{call} is not legal here"),
                    };
                    r.push(Rejected {
                        entry: i,
                        stage: if legal { "when" } else { "legal" },
                        call: Some(call),
                        reason,
                    });
                }
            }
        }
        let shown = consistent_key(pos, actor);
        // Another seat's knowledge capped by the hand's HCP depends only on
        // the position, the seat and the cap, so one cache serves every
        // candidate here.
        let private = PrivateCache::default();
        for c in &mut out {
            c.descriptiveness = self.descriptiveness_of(pos, actor, c, &shown, &private);
        }
        out.sort_by(|a, b| {
            (b.priority, b.descriptiveness)
                .partial_cmp(&(a.priority, a.descriptiveness))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(sys.rules[a.entry].order.cmp(&sys.rules[b.entry].order))
        });
        out
    }

    /// The sample hands consistent with what `actor` has shown (all of
    /// them when none is). `key` is `consistent_key(pos, actor)`.
    fn consistent_hands(
        &self,
        pos: &Position,
        actor: Direction,
        key: &ConsistentKey,
    ) -> Arc<Consistent> {
        if let Some(v) = self.consistent.lock().unwrap().get(key) {
            return v.clone();
        }
        // The ranges the constraints alone give: the cache is keyed by the
        // constraints, so what other seats' lengths add through the deck
        // (`Position::apply_deck_hcp`) must not decide which hands pass.
        let k = &pos.knowledge(actor).from_constraints();
        // Constraints the ranges hold exactly need no second look.
        let residual: Vec<(u32, &Expr)> = k
            .constraints
            .iter()
            .zip(&k.constraint_ids)
            .filter(|(c, _)| !crate::knowledge::held_by_ranges(c))
            .map(|(c, &id)| (id, c))
            .collect();
        let words = self.pool.len().div_ceil(64);
        let v = self.valuation[side(actor)];
        // The hands the ranges let through.
        let mut bits = vec![0u64; words];
        for (i, f) in self.pool.iter().enumerate() {
            let q = [f.points_q(v), f.suit_points_q(v)];
            let dp = f.hcp + f.length_points();
            if !(k.hcp.lo <= f.hcp && f.hcp <= k.hcp.hi)
                || (0..2).any(|i| !(k.pts[i].lo <= q[i] && q[i] <= k.pts[i].hi))
                || (0..4).any(|s| !(k.len[s].lo <= f.len[s] && f.len[s] <= k.len[s].hi))
                || !(k.dp.lo <= dp && dp <= k.dp.hi)
            {
                continue;
            }
            bits[i / 64] |= 1 << (i % 64);
        }
        // Each residual constraint is judged on the hands still in, once
        // per hand for good (`atoms`): the verdict reads the hand alone.
        let params = crate::eval::Params::default();
        for (id, c) in residual {
            if bits.iter().all(|&w| w == 0) {
                break;
            }
            let atom = self.atoms.lock().unwrap().get_or_insert_sized(
                (actor.to_index() as u8, id),
                || {
                    (
                        Arc::new(Mutex::new(Verdicts {
                            computed: vec![0; words],
                            value: vec![0; words],
                        })),
                        Verdicts::bytes(words),
                    )
                },
            );
            let mut a = atom.lock().unwrap();
            for w in 0..words {
                let mut need = bits[w] & !a.computed[w];
                while need != 0 {
                    let bit = need.trailing_zeros() as usize;
                    need &= need - 1;
                    let ctx = Ctx {
                        pos,
                        actor,
                        hand: Some(&self.pool[w * 64 + bit]),
                        params: &params,
                        valuation: v,
                        private: None,
                    };
                    if ctx.cond(c, &mut Bindings::default()) != Ok(Tri::False) {
                        a.value[w] |= 1 << bit;
                    }
                    a.computed[w] |= 1 << bit;
                }
                bits[w] &= a.value[w];
            }
        }
        if bits.iter().all(|&w| w == 0) {
            // None consistent: all of them are.
            bits = vec![0u64; words];
            for i in 0..self.pool.len() {
                bits[i / 64] |= 1 << (i % 64);
            }
        }
        let mut ids = Vec::new();
        for (w, &word) in bits.iter().enumerate() {
            let mut x = word;
            while x != 0 {
                ids.push((w * 64 + x.trailing_zeros() as usize) as u32);
                x &= x - 1;
            }
        }
        let serial = {
            let mut interned = self.interned.lock().unwrap();
            interned.get_or_insert_sized(bits.clone(), || {
                (
                    self.next_serial
                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed),
                    bits.len() * 8,
                )
            })
        };
        let heap = key.ids.capacity() * 4
            + ids.capacity() * 4
            + bits.capacity() * 8
            + std::mem::size_of::<Consistent>();
        let ids = Arc::new(Consistent {
            ids,
            bits,
            serial,
            likely: Default::default(),
        });
        self.consistent
            .lock()
            .unwrap()
            .insert_sized(key.clone(), ids.clone(), heap);
        ids
    }

    /// The likely ranges of `seat` with knowledge `k` (`knowledge::Likely`):
    /// 5% cut from each end of the HCP and points over the sample hands
    /// consistent with its calls. `None` with fewer than 40 hands.
    fn likely_of(&self, pos: &Position, seat: Direction) -> Option<crate::knowledge::Likely> {
        let key = consistent_key(pos, seat);
        let cons = self.consistent_hands(pos, seat, &key);
        if cons.ids.len() < 40 || cons.ids.len() == self.pool.len() {
            return None;
        }
        let v = self.valuation[side(seat)];
        // Counted once per set and side.
        *cons.likely[side(seat)].get_or_init(|| self.likely_over(&cons, v))
    }

    fn likely_over(&self, cons: &Consistent, v: Valuation) -> Option<crate::knowledge::Likely> {
        let ends = |mut xs: Vec<i32>| {
            xs.sort_unstable();
            let n = xs.len();
            let lo = xs[n * 5 / 100];
            let hi = xs[(n * 95).div_ceil(100) - 1];
            crate::knowledge::Range::new(lo, hi)
        };
        let hands = || cons.ids.iter().map(|&i| &self.pool[i as usize]);
        Some(crate::knowledge::Likely {
            hcp: ends(hands().map(|f| f.hcp).collect()),
            pts: [
                ends(hands().map(|f| f.points_q(v).div_euclid(4)).collect()),
                ends(hands().map(|f| f.suit_points_q(v).div_euclid(4)).collect()),
            ],
            losers: ends(hands().map(|f| f.losers()).collect()),
        })
    }

    /// Share of the hands consistent with the actor's earlier calls that the
    /// candidate's `shows` rules out. `shown` is `consistent_key(pos, actor)`;
    /// `private` caches capped knowledge for this position (`Ctx::private`).
    fn descriptiveness_of(
        &self,
        pos: &Position,
        actor: Direction,
        c: &Cand,
        shown: &ConsistentKey,
        private: &PrivateCache,
    ) -> f64 {
        let entry = &self.systems[side(actor)].rules[c.entry];
        let Some(shows) = &entry.rule.shows else {
            return 0.0;
        };
        // The value must be a pure function of the key, or boards bid in
        // parallel share whichever reached it first. It is counted over
        // the hands consistent with what the actor has shown (`shown`).
        // A `shows` that reads only the hand (`hand_only`) depends on
        // nothing else, so it is keyed on that alone, whatever the calls
        // or the board. Any other may read the rest of the position: the
        // calls, and the board's conditions seen from the actor's side,
        // not only where it reads them itself (`vul`, `imps`) but through
        // every earlier call whose meaning did (a pass that denies a weak
        // two only when not vulnerable). The dealer adds nothing: with the
        // side fixed, the calls place every seat relative to the actor.
        //
        // A hand-only value is a function of the consistent set itself, not
        // of the constraints that produced it, so it is keyed on the set's
        // serial: different auctions that leave the same hands share it.
        let params = &self.systems[side(actor)].params[entry.module];
        let mut consistent = None;
        let mut verdicts_key = None;
        let key = if crate::eval::hand_only(shows, &c.b, params) {
            let set = self.consistent_hands(pos, actor, shown);
            let key = format!(
                "{}|{}|{}|{:?}|#{}",
                side(actor),
                c.entry,
                c.call,
                sorted(&c.b),
                set.serial
            );
            consistent = Some(set);
            if !entry.counts_conditions {
                verdicts_key = Some(format!(
                    "{}|{}|{}|{:?}",
                    side(actor),
                    c.entry,
                    c.call,
                    sorted(&c.b)
                ));
            }
            key
        } else {
            let board = (
                pos.is_vulnerable(actor),
                pos.is_vulnerable(actor.next()),
                pos.is_imps(),
            );
            format!(
                "{}|{}|{}|{:?}|{:?}|{board:?}|{}",
                side(actor),
                c.entry,
                c.call,
                sorted(&c.b),
                pos.calls,
                pos.heard
            )
        };
        if let Some(v) = self.descriptiveness.lock().unwrap().get(&key) {
            return v;
        }
        let set = consistent.unwrap_or_else(|| self.consistent_hands(pos, actor, shown));
        let ids = &set.ids;
        if let Some(vk) = verdicts_key {
            // The verdict on a hand reads the hand alone: each hand is
            // judged once per rule and call, whatever sets it falls in.
            let words = self.pool.len().div_ceil(64);
            let atom = self
                .shows_verdicts
                .lock()
                .unwrap()
                .get_or_insert_sized(vk, || {
                    (
                        Arc::new(Mutex::new(Verdicts {
                            computed: vec![0; words],
                            value: vec![0; words],
                        })),
                        Verdicts::bytes(words),
                    )
                });
            let mut a = atom.lock().unwrap();
            let mut b = c.b.clone();
            let mut pass = 0usize;
            for w in 0..words {
                let mut need = set.bits[w] & !a.computed[w];
                while need != 0 {
                    let bit = need.trailing_zeros() as usize;
                    need &= need - 1;
                    let mut ctx = self.ctx(pos, actor, Some(&self.pool[w * 64 + bit]), entry);
                    ctx.private = Some(private);
                    if ctx.cond(shows, &mut b) == Ok(Tri::True) {
                        a.value[w] |= 1 << bit;
                    }
                    if b.len() != c.b.len() {
                        b = c.b.clone();
                    }
                    a.computed[w] |= 1 << bit;
                }
                pass += (a.value[w] & set.bits[w]).count_ones() as usize;
            }
            drop(a);
            let d = 1.0 - pass as f64 / ids.len() as f64;
            let heap = key.capacity();
            self.descriptiveness
                .lock()
                .unwrap()
                .insert_sized(key, d, heap);
            return d;
        }
        // A condition counted in arithmetic (`+ doubler_four(x)`) would be
        // judged again for every hand: what the auction already settles is
        // settled once.
        let folded;
        let shows = if entry.counts_conditions {
            folded = self
                .ctx(pos, actor, None, entry)
                .fold_public(shows, &mut c.b.clone());
            &folded
        } else {
            shows
        };
        let mut pass = 0usize;
        // One copy of the bindings for the whole pool, restored only when
        // an evaluation bound something new (cloning per hand was a sixth
        // of the run).
        let mut b = c.b.clone();
        for &i in ids.iter() {
            let mut ctx = self.ctx(pos, actor, Some(&self.pool[i as usize]), entry);
            ctx.private = Some(private);
            if ctx.cond(shows, &mut b) == Ok(Tri::True) {
                pass += 1;
            }
            if b.len() != c.b.len() {
                b = c.b.clone();
            }
        }
        let d = 1.0 - pass as f64 / ids.len() as f64;
        let heap = key.capacity();
        self.descriptiveness
            .lock()
            .unwrap()
            .insert_sized(key, d, heap);
        d
    }

    /// Partner's ranges for trump `t` as `actor` reads them in `pos` with `hand`: the
    /// input `we.slam`, `we.grand` and `we.worth_*` give `slam::odds_from` (the slam-odds
    /// benchmark's `from-auction`, docs/slam-bench/SCORER.md). `None` for a bad trump.
    pub fn slam_ranges(
        &self,
        pos: &Position,
        actor: Direction,
        hand: &Facts,
        t: usize,
    ) -> Option<crate::slam::PartnerRanges> {
        if t > 3 {
            return None;
        }
        let params = crate::eval::Params::default();
        let ctx = Ctx {
            pos,
            actor,
            hand: Some(hand),
            params: &params,
            valuation: self.valuation[side(actor)],
            private: None,
        };
        ctx.slam_ranges(t).ok().map(|r| r.p)
    }

    /// The side's tier for `hand` at `pos` (docs/RULE-TIERS.md section 3.1):
    /// each tier primitive's answer and the aim they give. Trace only.
    pub fn tier_trace(&self, pos: &Position, hand: &Hand) -> crate::tier::TierTrace {
        use crate::tier::{TierAnswer, TierTrace};
        let actor = pos.next_caller();
        let facts = Facts::new(hand);
        let params = crate::eval::Params::default();
        let valuation = self.valuation[side(actor)];
        let ctx = Ctx {
            pos,
            actor,
            hand: Some(&facts),
            params: &params,
            valuation,
            private: None,
        };
        let holds = |text: &str| {
            bidspec::expr::parse_str(text)
                .ok()
                .and_then(|e| ctx.cond(&e, &mut Bindings::default()).ok())
                == Some(Tri::True)
        };
        // Strains that can still be a fit: notrump, and each suit where my
        // length and the most partner can hold reach eight.
        let pk = pos.knowledge(actor.partner());
        let suits: Vec<(usize, &'static str)> = [(3, "S"), (2, "H"), (1, "D"), (0, "C")]
            .into_iter()
            .filter(|&(s, _)| facts.len[s] + pk.len[s].hi >= 8)
            .collect();
        // The first of `answers` (best first) that holds in some strain.
        let best = |answers: &[(&'static str, &dyn Fn(&str) -> String)],
                    strains: &[&'static str],
                    none: &'static str|
         -> TierAnswer {
            for (name, f) in answers {
                if let Some(x) = strains.iter().find(|x| holds(&f(x))) {
                    return TierAnswer {
                        answer: name,
                        strain: Some(x),
                    };
                }
            }
            TierAnswer {
                answer: none,
                strain: None,
            }
        };
        let mut game_strains: Vec<&'static str> = vec!["N"];
        game_strains.extend(suits.iter().map(|&(_, l)| l));
        let g = |w: &'static str| move |x: &str| format!("we.game({x}) is {w}");
        let (gb, gt) = (g("bid"), g("try"));
        let mut game = best(&[("bid", &gb), ("try", &gt)], &game_strains, "stop");
        if game.answer == "stop" {
            game.strain = None;
        }
        // Slam: asked once a suit, and only where partner has bid and the
        // two hands can hold the points (under 25 HCP is no slam).
        let partner_bid = (0..pos.calls.len())
            .any(|i| pos.caller(i) == actor.partner() && pos.calls[i] != Call::Pass);
        let mut slam = TierAnswer {
            answer: "no",
            strain: None,
        };
        if partner_bid && facts.hcp + pk.hcp.hi >= 25 {
            let mut best_rank = 0;
            for &(s, l) in &suits {
                let rank = match ctx.worth_at(6, s, 0.0) {
                    Ok(Some(crate::slam::Worth::Yes)) => 3,
                    Ok(Some(crate::slam::Worth::Ask)) => 2,
                    Ok(Some(crate::slam::Worth::Try)) => 1,
                    _ => 0,
                };
                if rank > best_rank {
                    best_rank = rank;
                    slam = TierAnswer {
                        answer: ["no", "try", "ask", "yes"][rank],
                        strain: Some(l),
                    };
                }
            }
        }
        let pass_forcing = crate::compete::pass_forcing(pos, actor, valuation.power_majority);
        let compete = crate::compete::Setting::new(pos, actor, valuation.compete, pass_forcing)
            .and_then(|s| {
                s.eval_hand(crate::compete::Hand {
                    hcp: facts.hcp,
                    len: facts.len,
                })
            })
            .map(|e| TierAnswer {
                answer: match e.answer {
                    crate::compete::Answer::Act => "act",
                    crate::compete::Answer::Stop => "stop",
                    crate::compete::Answer::Double => "double",
                    crate::compete::Answer::Defer => "defer",
                },
                strain: Some(e.strain),
            });
        let aim = if partner_bid && slam.answer != "no" {
            "slam"
        } else if partner_bid && game.answer == "bid" {
            "game"
        } else if partner_bid && game.answer == "try" {
            "mid"
        } else if matches!(compete.as_ref().map(|c| c.answer), Some("act" | "double")) {
            "low"
        } else {
            "unknown"
        };
        TierTrace {
            aim,
            compete,
            game,
            slam,
            partner_bid,
            pass_forcing,
        }
    }

    /// An empty auction.
    pub fn start(&self, dealer: Direction, vul: Vulnerability, scoring: ScoringMethod) -> Position {
        let mut pos = Position::new(dealer, vul, scoring);
        // Each seat's points are read the way its own side counts them.
        for d in Direction::ALL {
            pos.knowledge[d.to_index()] = SeatKnowledge::with_valuation(self.valuation[side(d)]);
        }
        pos
    }

    /// Interpret one more call: what it shows, and its effect on the state.
    pub fn advance(&self, pos: &mut Position, call: &Call) -> Step {
        let cands = self.cands_at(pos, &pos_key(pos));
        self.advance_from(pos, call, &cands.0, cands.1.clone())
    }

    /// `advance`, reading the call as natural: the rules that mark it
    /// artificial or alert it are left out (an unannounced runout).
    pub(crate) fn advance_natural(&self, pos: &mut Position, call: &Call) -> Step {
        let cands = self.cands_at(pos, &pos_key(pos));
        let sys = &self.systems[side(pos.next_caller())];
        let kept: Vec<Cand> = cands
            .0
            .iter()
            .filter(|c| {
                let r = &sys.rules[c.entry].rule;
                !r.artificial && r.alert.is_none()
            })
            .cloned()
            .collect();
        self.advance_from(pos, call, &kept, cands.1.clone())
    }

    /// Choose a call for `hand` at the current position.
    pub fn choose(&self, pos: &Position, hand: &Hand) -> Choice {
        let cands = self.cands_at(pos, &pos_key(pos));
        self.choose_from(pos, hand, &cands.0, cands.1.clone())
    }

    /// TEST ONLY (the oracle study; nothing in the engine's own paths or
    /// the WASM and seat APIs reaches it): `choose` with the next caller's
    /// partner read from `partner`'s actual hand, to within `slack` (0:
    /// exactly) in place of what the auction showed. Candidates are not
    /// taken from or put into the engine's cache, which is keyed by the
    /// auction alone.
    pub fn choose_oracle(&self, pos: &Position, hand: &Hand, partner: &Hand, slack: i32) -> Choice {
        let me = pos.next_caller();
        let pi = (me.to_index() + 2) % 4;
        // Only once partner has bid: before that his hand is not a read of
        // his calls (the study counts our calls after a partner bid).
        let partner_bid = pos
            .calls
            .iter()
            .enumerate()
            .any(|(i, c)| pos.caller(i).to_index() == pi && !c.is_pass());
        if !partner_bid {
            return self.choose(pos, hand);
        }
        let mut p = pos.clone();
        p.knowledge[pi] = p.knowledge[pi].oracle_view(&Facts::new(partner), slack);
        let mut warnings = Vec::new();
        let cands = self.candidates(&p, me, &mut warnings, None);
        self.choose_from(&p, hand, &cands, warnings)
    }

    /// Both at once, sharing the candidate list: what would the engine call
    /// with `hand` here, and what does the `actual` call show? This is the
    /// step used to replay a reference auction.
    pub fn step(&self, pos: &mut Position, hand: &Hand, actual: &Call) -> (Choice, Step) {
        let cands = self.cands_at(pos, &pos_key(pos));
        let choice = self.choose_from(pos, hand, &cands.0, cands.1.clone());
        let step = self.advance_from(pos, actual, &cands.0, cands.1.clone());
        (choice, step)
    }

    /// Replay `calls`, working out what each call showed.
    pub fn interpret(
        &self,
        dealer: Direction,
        vul: Vulnerability,
        scoring: ScoringMethod,
        calls: &[Call],
    ) -> Interpretation {
        let mut pos = self.start(dealer, vul, scoring);
        let steps = calls.iter().map(|c| self.advance(&mut pos, c)).collect();
        Interpretation {
            steps,
            position: pos,
        }
    }

    /// Choose a call for `hand` after `calls`.
    pub fn bid(
        &self,
        hand: &Hand,
        dealer: Direction,
        vul: Vulnerability,
        scoring: ScoringMethod,
        calls: &[Call],
    ) -> Decision {
        let auction = self.interpret(dealer, vul, scoring, calls);
        let c = self.choose(&auction.position, hand);
        Decision {
            call: c.call,
            explanation: c.explanation,
            alert: c.alert,
            rule: c.rule,
            candidates: c.candidates,
            auction,
            warnings: c.warnings,
            compete: c.compete,
            closeness: c.closeness,
        }
    }

    /// TEST ONLY (see `choose_oracle`): `bid` with the partner read from
    /// `partner`'s hand.
    #[allow(clippy::too_many_arguments)]
    pub fn bid_oracle(
        &self,
        hand: &Hand,
        partner: &Hand,
        slack: i32,
        dealer: Direction,
        vul: Vulnerability,
        scoring: ScoringMethod,
        calls: &[Call],
    ) -> Decision {
        let auction = self.interpret(dealer, vul, scoring, calls);
        let c = self.choose_oracle(&auction.position, hand, partner, slack);
        Decision {
            call: c.call,
            explanation: c.explanation,
            alert: c.alert,
            rule: c.rule,
            candidates: c.candidates,
            auction,
            warnings: c.warnings,
            compete: c.compete,
            closeness: c.closeness,
        }
    }

    fn advance_from(
        &self,
        pos: &mut Position,
        call: &Call,
        cands: &[Cand],
        mut warnings: Vec<String>,
    ) -> Step {
        let caller = pos.next_caller();
        let sys = &self.systems[side(caller)];
        let before = pos.knowledge(caller).clone();
        let was = pos.side_state(caller).clone();
        // Rules that could have produced this call. A `when` known to be
        // false for this caller rules the rule out.
        let matching: Vec<&Cand> = cands
            .iter()
            .filter(|c| &c.call == call)
            .filter(|c| {
                let e = &sys.rules[c.entry];
                let ctx = self.ctx(pos, caller, None, e);
                // Conditions on the caller's hand stay possible; the public
                // parts must hold (see `publicly_impossible`).
                e.rule
                    .when
                    .as_ref()
                    .is_none_or(|w| !crate::eval::publicly_impossible(&ctx, w, &c.b))
            })
            .collect();
        // Lower-priority rules are fallbacks ("only if nothing better"): they
        // do not widen what the call means to partner.
        let top = matching.iter().map(|c| c.priority).max();
        let matching: Vec<&Cand> = matching
            .into_iter()
            .filter(|c| Some(c.priority) == top)
            .collect();
        // A text with `{known(...)}` says what the call made known: the
        // position before it is kept to compare with (`fill_known`).
        let pos_before = matching
            .iter()
            .any(|c| rule_says_known(&sys.rules[c.entry].rule))
            .then(|| pos.clone());
        let mut k = pos.knowledge(caller).clone();
        let mut step = Step {
            caller,
            call: call.clone(),
            rule: None,
            explanation: None,
            alert: None,
            artificial: false,
            knowledge: k.clone(),
            announcement: String::new(),
            announced: Default::default(),
            warnings: Vec::new(),
            heard: None,
            compete: None,
        };
        let best = matching.first().copied();
        let mut told_text = String::new();
        // What the table is told the call is: every rule that reads it
        // agrees (`common_description`), not the first one's text.
        let mut told = String::new();
        if best.is_some() {
            let texts: Vec<String> = matching
                .iter()
                .map(|c| {
                    let e = &sys.rules[c.entry];
                    self.ctx(pos, caller, None, e)
                        .interpolate(&e.rule.explanation, &mut c.b.clone())
                })
                .collect();
            told = common_description(&texts);
        }
        if let Some(best) = best {
            let entry = &sys.rules[best.entry];
            let ctx = self.ctx(pos, caller, None, entry);
            let mut b = best.b.clone();
            step.rule = Some(entry.source.clone());
            step.explanation = Some(ctx.interpolate(&entry.rule.explanation, &mut b));
            told_text = step.explanation.clone().unwrap_or_default();
            // On a copy of the bindings: filling in the text must not
            // change what the rest of this step resolves. The regulator
            // decides how the table is told (`alerts.toml`).
            let filled = fill_alert(&entry.rule.alert, &ctx, &b);
            let modules = cands
                .iter()
                .filter(|c| &c.call == call)
                .map(|c| sys.rules[c.entry].source.module.as_str());
            let explanation = step.explanation.clone().unwrap_or_default();
            step.alert = self
                .table_alert(pos, call, entry, filled, &explanation, modules)
                .0;
            step.artificial = entry.rule.artificial;
            // What the call shows: the union over every rule that makes it.
            let meanings: Vec<Expr> = matching
                .iter()
                .filter_map(|c| {
                    let e = &sys.rules[c.entry];
                    let ctx = self.ctx(pos, caller, None, e);
                    e.rule
                        .shows
                        .as_ref()
                        .map(|s| ctx.resolve(s, &mut c.b.clone()))
                })
                .collect();
            // `converts X`: the caller's last double is read again without
            // its meaning (a power double after a takeout double); what it
            // denied stays, and this call says what the hand is.
            if let Some(conv) = &entry.rule.converts {
                let now = pos.calls.len();
                let earlier = (1..=now / 4).map(|n| now - 4 * n).find(|&i| {
                    matches!(
                        (conv.as_str(), &pos.calls[i]),
                        ("X", Call::Double) | ("XX", Call::Redouble)
                    )
                });
                if let Some(again) = earlier.and_then(|i| k.without_meaning_of(i)) {
                    k = again;
                }
            }
            // The same meanings with their honour terms kept, for the
            // honour set (`SeatKnowledge::add_honours`), when any names one.
            let honour_meanings: Option<Vec<Expr>> = matching
                .iter()
                .any(|c| {
                    sys.rules[c.entry]
                        .rule
                        .shows
                        .as_ref()
                        .is_some_and(crate::honours::names_honours)
                })
                .then(|| {
                    matching
                        .iter()
                        .filter_map(|c| {
                            let e = &sys.rules[c.entry];
                            let ctx = self.ctx(pos, caller, None, e);
                            e.rule
                                .shows
                                .as_ref()
                                .map(|s| ctx.resolve_honours(s, &mut c.b.clone()))
                        })
                        .collect()
                });
            let own_meaning = if meanings.len() == matching.len() && !meanings.is_empty() {
                Some(if meanings.len() == 1 {
                    meanings[0].clone()
                } else {
                    Expr::Or {
                        any: meanings.clone(),
                    }
                })
            } else {
                None
            };
            if meanings.len() == matching.len() && !meanings.is_empty() {
                let meaning = if meanings.len() == 1 {
                    meanings.into_iter().next().unwrap()
                } else {
                    Expr::Or { any: meanings }
                };
                k.src_next = Some(src(pos, call, &told_text, ShownKind::Shows));
                if !k.add_meaning(meaning, pos.calls.len()) {
                    warnings.push(format!("{call} contradicts what {caller:?} showed before"));
                }
                k.src_next = None;
                if let Some(hm) = honour_meanings.filter(|hm| hm.len() == matching.len()) {
                    k.add_honours(if hm.len() == 1 {
                        hm.into_iter().next().unwrap()
                    } else {
                        Expr::Or { any: hm }
                    });
                }
            }
            if let Some(d) = &entry.rule.denies {
                let denied = ctx.resolve_denied(d, &mut b);
                if crate::honours::names_honours(d) {
                    let dh = ctx.resolve_denied_honours(d, &mut b.clone());
                    if !is_const(&dh) {
                        k.add_honours(Expr::Not { expr: Box::new(dh) });
                    }
                }
                if !is_const(&denied) {
                    k.src_next = Some(src(pos, call, &told_text, ShownKind::Denies));
                    k.add(Expr::Not {
                        expr: Box::new(denied),
                    });
                    k.src_next = None;
                }
            }
            // `reading.ask_top_slices = skip`: an artificial forcing call
            // whose own reading has no strength top does not take the
            // denials that only cap it (`is_top_slice`).
            let ask_own = (entry.rule.artificial
                && sets_round_or_game_force(&entry.rule)
                && crate::tuning::ask_top_slices_skipped(self.tuning[side(caller)].as_ref()))
            .then(|| own_reading(k.valuation, &own_meaning))
            .flatten();
            // Negative inference: the caller would have made any call that
            // outranks this one, had the hand qualified.
            for other in cands.iter().filter(|c| &c.call != call && c.outranks(best)) {
                let e = &sys.rules[other.entry];
                let ctx = self.ctx(pos, caller, None, e);
                let mut ob = other.b.clone();
                let parts: Vec<&Expr> = e.rule.shows.iter().chain(e.rule.when.iter()).collect();
                if parts.is_empty() {
                    continue;
                }
                // Resolved for a denial (`resolve_denied`): a term that
                // cannot be resolved is taken as false, so the denial keeps
                // only what is sound. A `has(A,x)` branch of a disjunction
                // goes and the other branches are still denied; an unknown
                // conjunct denies nothing. Resolved part by part, which is
                // what resolving their conjunction does, without copying
                // the rule's trees first.
                let honours = parts.iter().any(|p| crate::honours::names_honours(p));
                let mut hb = honours.then(|| ob.clone());
                let resolved = crate::eval::simplify(Expr::And {
                    all: parts
                        .iter()
                        .map(|p| ctx.resolve_denied(p, &mut ob))
                        .collect(),
                });
                if !is_const(&resolved)
                    && ask_own
                        .as_ref()
                        .is_some_and(|own| is_top_slice(own, &resolved))
                {
                    continue;
                }
                if let Some(hb) = &mut hb {
                    let rh = crate::eval::simplify(Expr::And {
                        all: parts
                            .iter()
                            .map(|p| ctx.resolve_denied_honours(p, hb))
                            .collect(),
                    });
                    if !is_const(&rh) {
                        k.add_honours(Expr::Not { expr: Box::new(rh) });
                    }
                }
                if !is_const(&resolved) {
                    let meaning = ctx.interpolate(&e.rule.explanation, &mut other.b.clone());
                    k.src_next = Some(src(
                        pos,
                        call,
                        &told_text,
                        ShownKind::Not {
                            call: other.call.to_string(),
                            meaning,
                        },
                    ));
                    k.add(Expr::Not {
                        expr: Box::new(resolved),
                    });
                    k.src_next = None;
                }
            }
        }
        // An unread natural suit bid at the three level or higher shows
        // five or more cards in the suit (Rick 2026-12-10,
        // docs/phase-b/we-compete.md §12 decision 6): a generic reading
        // of the opponents' calls our rules do not know (our own calls
        // are read by the rule that chose them). Not a cue bid of a suit
        // our side has named; preempts and every call a rule reads keep
        // their own reading. The call stays `unread` for the rules.
        if best.is_none() {
            if let Some(e) = unread_natural_five(pos, caller, call, &k) {
                k.src_next = Some(src(pos, call, &told_text, ShownKind::Unread));
                k.add(e);
                k.src_next = None;
            }
        }
        // A pass where an enforced `we.compete` scope holds also denies
        // the hands it would have lifted over the pass (§4): act with a
        // call that admits the hand, double with a double that does.
        if call.is_pass() {
            if let Some(denial) = self.compete_pass_denial(pos, caller, cands) {
                k.src_next = Some(src(pos, call, &told_text, ShownKind::PassDenial));
                k.add(Expr::Not {
                    expr: Box::new(denial.clone()),
                });
                k.src_next = None;
                step.compete = Some(format!("pass denies {denial}"));
            }
        }
        // State: questions answered, forcing satisfied, then this call's effects.
        let answers_partner = pos.sides[side(caller)]
            .ask
            .as_ref()
            .is_some_and(|a| a.by == caller.partner());
        // Captaincy: a pass limits the hand only when partner has not forced it.
        let forced = {
            let st = &pos.sides[side(caller)];
            st.forcing == Forcing::Game
                || (st.forcing == Forcing::Round && st.forcing_by == Some(caller.partner()))
        };
        // The asker's call that does not ask again ends the relay.
        let relay_asker = pos.sides[side(caller)]
            .relay
            .as_ref()
            .is_some_and(|r| r.asker == caller && !r.ended);
        advance_state(&mut pos.sides[side(caller)], caller);
        if !call.is_pass() {
            pos.sides[1 - side(caller)].opponent_acted(caller);
        }
        // An opponent's bid ends our relay (a double changes nothing).
        if matches!(call, Call::Bid { .. }) {
            end_relay(&mut pos.sides[1 - side(caller)]);
        }
        if let Some(best) = best {
            let entry = &sys.rules[best.entry];
            let ctx = self.ctx(pos, caller, None, entry);
            let mut b = best.b.clone();
            let mut st = pos.sides[side(caller)].clone();
            apply_sets(
                &mut st,
                &entry.rule.sets,
                &ctx,
                &mut b,
                caller,
                (pos, call),
                &mut warnings,
            );
            if relay_asker && !entry.rule.sets.iter().any(|a| a.name == "relay") {
                end_relay(&mut st);
            }
            pos.sides[side(caller)] = st;
        } else if relay_asker && !call.is_pass() {
            end_relay(&mut pos.sides[side(caller)]);
        }
        // The auction's own game forces (`force game after ... when ...`),
        // whichever rule made or explains the call.
        if sys.forces.iter().any(|f| {
            let ctx = Ctx {
                pos,
                actor: caller,
                hand: None,
                params: &sys.params[f.module],
                valuation: self.valuation[side(caller)],
                private: None,
            };
            let mut b = Bindings::default();
            if let Some(alts) = &f.after {
                if !match_any(alts, &pos.calls, &ctx, &mut b) {
                    return false;
                }
            }
            b.insert("call".into(), Val::Call(call.clone()));
            f.when
                .as_ref()
                .is_none_or(|w| ctx.cond(w, &mut b) == Ok(Tri::True))
        }) {
            let st = &mut pos.sides[side(caller)];
            if st.forcing != Forcing::Game {
                st.forcing = Forcing::Game;
                st.forcing_by = Some(caller);
            }
        }
        k.settle_honours();
        let counted = k.constraints != before.constraints;
        pos.knowledge[caller.to_index()] = k;
        // The likely ranges, counted again when the call showed something.
        if counted {
            let likely = self.likely_of(pos, caller);
            pos.knowledge[caller.to_index()].likely = likely;
        }
        step.knowledge = pos.knowledge(caller).clone();
        step.warnings = warnings;
        // What the call made known, now that its knowledge is final.
        if let (Some(before), Some(best)) = (&pos_before, best) {
            let entry = &sys.rules[best.entry];
            let fill = |t: &str| self.fill_known(t, before, caller, entry, &step.knowledge);
            step.explanation = step.explanation.as_deref().map(fill);
            told = fill(&told);
            step.alert = step.alert.take().map(|a| match a {
                Alert::Alert { text, delayed } => Alert::Alert {
                    text: text.as_deref().map(fill),
                    delayed,
                },
                Alert::Announce { text } => Alert::Announce { text: fill(&text) },
            });
        }
        pos.apply_deck_hcp();
        // Our notrump system comes on (`systems on when ...`) with a
        // natural notrump (the rule that explains it neither marks it
        // artificial nor alerts it; an announcement is fine),
        // judged with what the call has shown and the auction as it stood
        // before it.
        if matches!(
            call,
            Call::Bid {
                strain: bridge_types::Strain::NoTrump,
                ..
            }
        ) && !step.artificial
            // The rule's own flag, not the regulator's alert: what the
            // call is decides the system, not how a table is told of it.
            && !matches!(
                best.map(|b| &sys.rules[b.entry].rule.alert),
                Some(Some(Alert::Alert { .. }))
            )
            && sys.systems_on.iter().any(|s| {
                let ctx = Ctx {
                    pos,
                    actor: caller,
                    hand: None,
                    params: &sys.params[s.module],
                    valuation: self.valuation[side(caller)],
                    private: None,
                };
                let mut b = Bindings::default();
                b.insert("call".into(), Val::Call(call.clone()));
                ctx.cond(&s.when, &mut b) == Ok(Tri::True)
            })
        {
            pos.sides[side(caller)].systems = Some(pos.calls.len());
        }
        // Not natural by the rule's other marks (`Position::alerted`): its
        // own alert flag (the regulator's alert would make bidding depend
        // on the regulator). A question it asks does not count: a
        // natural sign-off raise sets `ask=signoff`.
        // A side suit under the game in the suit agreed (after this call's
        // `sets`) is a cue bid or a try, whatever the rule says.
        let alerted = best
            .is_some_and(|b| matches!(sys.rules[b.entry].rule.alert, Some(Alert::Alert { .. })))
            || Position::side_suit_under_trump_game(pos.sides[side(caller)].trump, call);
        pos.alerted.resize(pos.calls.len(), false);
        pos.alerted.push(alerted);
        pos.artificial.resize(pos.calls.len(), false);
        pos.artificial.push(step.artificial);
        pos.answers.resize(pos.calls.len(), false);
        pos.answers.push(answers_partner);
        pos.unread.resize(pos.calls.len(), false);
        pos.unread.push(step.rule.is_none());
        // Captaincy: the first of us to limit his hand (`limits_hand`).
        {
            let st = &pos.sides[side(caller)];
            let signoff = st
                .ask
                .as_ref()
                .is_some_and(|a| a.by == caller && a.kind == "signoff");
            if st.limited.is_none()
                && crate::position::limits_hand(
                    pos.knowledge(caller),
                    call,
                    forced,
                    signoff,
                    st.trump,
                )
            {
                pos.sides[side(caller)].limited = Some(caller);
            }
        }
        // The opening: its meaning by the opener's side's system.
        if let Call::Bid { level, strain } = call {
            if pos.opening.is_none() && pos.calls.iter().all(Call::is_pass) {
                let key = (*level, crate::eval::strain_index(*strain));
                let over = sys.opening_overrides.get(&key);
                pos.opening = Some(crate::position::OpeningMeaning {
                    at: pos.calls.len(),
                    name: over.or_else(|| sys.standard_openings.get(&key)).cloned(),
                    overridden: over.is_some(),
                });
            }
        }
        pos.calls.push(call.clone());
        let convention = step
            .rule
            .as_ref()
            .and_then(|r| self.rules.convention_names.get(&r.module))
            .cloned();
        step.announced = announce(pos, caller, &before, &was, &step, &told);
        step.announced.rule_alerted = alerted;
        step.announced.convention = convention;
        step.announcement = step.announced.render(self.audience);
        step
    }

    fn choose_from(
        &self,
        pos: &Position,
        hand: &Hand,
        cands: &[Cand],
        mut warnings: Vec<String>,
    ) -> Choice {
        let actor = pos.next_caller();
        let facts = Facts::new(hand);
        let sys = &self.systems[side(actor)];
        let forced = pos.must_bid(actor);
        // A forcing pass (a pass rule that `sets forcing`) survives a force
        // where my pass is forcing (§5.3).
        let pass_forcing = forced
            && crate::compete::pass_forcing(pos, actor, self.valuation[side(actor)].power_majority);

        struct Eligible {
            idx: usize,
            prefer: f64,
        }
        let mut traces = Vec::new();
        let mut eligible: Vec<Eligible> = Vec::new();
        let mut alerts = Vec::new();
        // What `we.place` / `we.worth_ask` read for each candidate (the decision's closeness).
        let mut seen: Vec<Option<crate::place::Seen>> = Vec::with_capacity(cands.len());
        let private = PrivateCache::default();
        for (idx, c) in cands.iter().enumerate() {
            let entry = &sys.rules[c.entry];
            let mut ctx = self.ctx(pos, actor, Some(&facts), entry);
            ctx.private = Some(&private);
            let mut b = c.b.clone();
            let mut outcome = String::new();
            crate::place::seen_clear();
            for (label, e) in [("shows", &entry.rule.shows), ("when", &entry.rule.when)] {
                let Some(e) = e else { continue };
                match ctx.cond(e, &mut b) {
                    Ok(Tri::True) => {}
                    Ok(_) => {
                        outcome = format!(
                            "hand fails `{label} {}`",
                            first_failing(&ctx, e, &mut b.clone())
                        );
                        break;
                    }
                    Err(err) => {
                        warnings.push(format!(
                            "{}:{}: {err}",
                            entry.source.file, entry.source.line
                        ));
                        outcome = format!("error: {err}");
                        break;
                    }
                }
            }
            // A pass a rule marks `artificial` carries a conventional
            // meaning (DOPI's pass over their bid: "0 or 3 keycards"),
            // so a force does not rule it out.
            if outcome.is_empty()
                && forced
                && c.call == Call::Pass
                && !entry.rule.artificial
                && !(pass_forcing && sets_forcing(&entry.rule))
            {
                outcome = "partner's call is forcing".into();
            }
            let prefer = entry
                .rule
                .prefer
                .as_ref()
                .and_then(|p| ctx.eval(p, &mut b).ok())
                // As in arithmetic: a suit counts its length (`prefer x`
                // picks the longer suit, docs/LANGUAGE.md section 7), a
                // condition 1 or 0.
                .and_then(|v| ctx.num(&v).ok())
                .map(|r| r.lo as f64);
            if outcome.is_empty() {
                eligible.push(Eligible {
                    idx,
                    prefer: prefer.unwrap_or(0.0),
                });
            }
            seen.push(crate::place::seen_take());
            alerts.push(fill_alert(&entry.rule.alert, &ctx, &b));
            traces.push(CandidateTrace {
                call: c.call.clone(),
                rule: entry.source.clone(),
                explanation: ctx.interpolate(&entry.rule.explanation, &mut b),
                priority: c.priority,
                descriptiveness: c.descriptiveness,
                prefer,
                outcome,
            });
        }
        // `cands` is already in priority/descriptiveness/file order; `prefer`
        // only reorders candidates equal on the first two keys.
        eligible.sort_by(|a, b| {
            let (ca, cb) = (&cands[a.idx], &cands[b.idx]);
            (cb.priority, cb.descriptiveness, b.prefer)
                .partial_cmp(&(ca.priority, ca.descriptiveness, a.prefer))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.idx.cmp(&b.idx))
        });
        let mut chosen = eligible.first().map(|e| e.idx);
        // `we.compete` where a scope holds (§3): reported always, acted on
        // where the scope is enforced.
        let mut compete = self.compete_trace(pos, actor, &facts);
        if let Some(ct) = compete.as_mut().filter(|c| c.enforced) {
            let order: Vec<usize> = eligible.iter().map(|e| e.idx).collect();
            chosen = self.compete_choose(pos, actor, &facts, cands, &order, chosen, forced, ct);
            if let Some(why) = &ct.effect {
                for &i in &order {
                    if Some(i) != chosen && why.removed.contains(&i) {
                        traces[i].outcome = why.reason.clone();
                    }
                }
            }
        }
        for (idx, t) in traces.iter_mut().enumerate() {
            if Some(idx) == chosen {
                t.outcome = "chosen".into();
            } else if t.outcome.is_empty() {
                t.outcome = "outranked".into();
            }
        }
        let (call, explanation, alert, rule) = match chosen {
            Some(idx) => {
                let t = &traces[idx];
                // How the table is told: the regulator's (`alerts.toml`).
                let modules = cands
                    .iter()
                    .filter(|c| c.call == t.call)
                    .map(|c| sys.rules[c.entry].source.module.as_str());
                let (alert, _) = self.table_alert(
                    pos,
                    &t.call,
                    &sys.rules[cands[idx].entry],
                    alerts[idx].take(),
                    &t.explanation,
                    modules,
                );
                (
                    t.call.clone(),
                    t.explanation.clone(),
                    alert,
                    Some(t.rule.clone()),
                )
            }
            None => (Call::Pass, "No rule applies".into(), None, None),
        };
        // A text that says what the call makes known reads the same to
        // the chooser as to every reader: the explanation of the call as
        // interpreted at this position.
        let (explanation, alert) = self.known_as_read(pos, &call, explanation, alert);
        let closeness = chosen.and_then(|i| seen[i].as_ref()).map(|s| {
            s.closeness(match &call {
                Call::Bid { level, strain } => Some(crate::place::bid_number(
                    *level,
                    crate::eval::strain_rank(*strain),
                )),
                _ => None,
            })
        });
        if let Some(ct) = compete.as_mut() {
            ct.differs = crate::engine::compete_differs(ct, &call);
        }
        Choice {
            call,
            explanation,
            alert,
            rule,
            candidates: traces,
            warnings,
            compete,
            closeness,
        }
    }

    /// The `compete when` scope of `actor`'s side that holds at `pos`, if
    /// any (the first in file order).
    fn compete_scope(
        &self,
        pos: &Position,
        actor: Direction,
    ) -> Option<&crate::system::CompeteEntry> {
        let sys = &self.systems[side(actor)];
        sys.competes.iter().find(|c| {
            let ctx = Ctx {
                pos,
                actor,
                hand: None,
                params: &sys.params[c.module],
                valuation: self.valuation[side(actor)],
                private: None,
            };
            ctx.cond(&c.when, &mut Bindings::default()) == Ok(Tri::True)
        })
    }

    /// `we.compete` for `facts` at `pos`, where a scope holds.
    fn compete_trace(
        &self,
        pos: &Position,
        actor: Direction,
        facts: &Facts,
    ) -> Option<CompeteTrace> {
        let scope = self.compete_scope(pos, actor)?;
        let tuning = self.valuation[side(actor)].compete;
        let eval = crate::compete::Setting::new(
            pos,
            actor,
            tuning,
            crate::compete::pass_forcing(pos, actor, self.valuation[side(actor)].power_majority),
        )
        .and_then(|s| {
            s.eval_hand(crate::compete::Hand {
                hcp: facts.hcp,
                len: facts.len,
            })
        });
        Some(CompeteTrace {
            scope: scope
                .name
                .clone()
                .unwrap_or_else(|| scope.source.module.clone()),
            source: scope.source.clone(),
            enforced: scope.enforce || tuning.enforce,
            eval,
            differs: None,
            fallback: None,
            effect: None,
        })
    }

    /// What `caller`'s pass at `pos` denies under an enforced `we.compete`
    /// scope (§4.1): `(act and some bid or double admits the hand) or
    /// (double and some double admits it)`, the candidates after the
    /// reader check, each resolved for a denial. `act` is exact; `double`
    /// is its tight bound, so the denial stays sound. `None` outside an
    /// enforced scope, where the question does not arise, or where it
    /// denies nothing.
    fn compete_pass_denial(
        &self,
        pos: &Position,
        caller: Direction,
        cands: &[Cand],
    ) -> Option<Expr> {
        let scope = self.compete_scope(pos, caller)?;
        let tuning = self.valuation[side(caller)].compete;
        if !(scope.enforce || tuning.enforce) {
            return None;
        }
        let setting = crate::compete::Setting::new(
            pos,
            caller,
            tuning,
            crate::compete::pass_forcing(pos, caller, self.valuation[side(caller)].power_majority),
        )?;
        use crate::compete::Answer;
        let me = pos.knowledge(caller);
        let sys = &self.systems[side(caller)];
        let admits = |doubles_only: bool| -> Expr {
            let any: Vec<Expr> = cands
                .iter()
                .filter(|c| c.call != Call::Pass && c.call != Call::Redouble)
                .filter(|c| !doubles_only || c.call == Call::Double)
                .filter(|c| self.reader_priority(pos, caller, cands, &c.call) == Some(c.priority))
                .map(|c| {
                    let e = &sys.rules[c.entry];
                    let ctx = self.ctx(pos, caller, None, e);
                    let mut b = c.b.clone();
                    crate::eval::simplify(Expr::And {
                        all: e
                            .rule
                            .shows
                            .iter()
                            .chain(e.rule.when.iter())
                            .map(|p| ctx.resolve_denied(p, &mut b))
                            .collect(),
                    })
                })
                .collect();
            crate::eval::simplify(Expr::Or { any })
        };
        let act = setting.condition_bounded(me, None, Answer::Act, false);
        let dbl = setting.condition_bounded(me, None, Answer::Double, false);
        let denial = crate::eval::simplify(Expr::Or {
            any: vec![
                Expr::And {
                    all: vec![act, admits(false)],
                },
                Expr::And {
                    all: vec![dbl, admits(true)],
                },
            ],
        });
        (!is_const(&denial)).then_some(denial)
    }

    /// The priority partner reads `call` by at `pos`: the highest of the
    /// rules that make it whose public parts hold (`advance_from`).
    fn reader_priority(
        &self,
        pos: &Position,
        actor: Direction,
        cands: &[Cand],
        call: &Call,
    ) -> Option<i64> {
        let sys = &self.systems[side(actor)];
        cands
            .iter()
            .filter(|c| &c.call == call)
            .filter(|c| {
                let e = &sys.rules[c.entry];
                let ctx = self.ctx(pos, actor, None, e);
                e.rule
                    .when
                    .as_ref()
                    .is_none_or(|w| !crate::eval::publicly_impossible(&ctx, w, &c.b))
            })
            .map(|c| c.priority)
            .max()
    }

    /// The choice under an enforced `we.compete` (§3.2 to §3.4). `order`
    /// is the eligible candidates, best first; `chosen` today's pick.
    /// - act: a pass on top gives way to the best eligible bid or double
    ///   that partner reads by its own rule (the reader check); none, and
    ///   the pass stands with its rule (never misdescribe);
    /// - double: the same, for the best double and any call ranked with
    ///   or above it;
    /// - stop (not forced): natural judgment and keep-alive bids
    ///   (priority -4 and below) above the strain's safe level are removed.
    #[allow(clippy::too_many_arguments)]
    fn compete_choose(
        &self,
        pos: &Position,
        actor: Direction,
        facts: &Facts,
        cands: &[Cand],
        order: &[usize],
        chosen: Option<usize>,
        forced: bool,
        ct: &mut CompeteTrace,
    ) -> Option<usize> {
        use crate::compete::Answer;
        let sys = &self.systems[side(actor)];
        let Some(ev) = ct.eval.clone() else {
            return chosen;
        };
        let is_plain_pass =
            |i: usize| cands[i].call == Call::Pass && !sys.rules[cands[i].entry].rule.artificial;
        let read_ok = |i: usize| {
            self.reader_priority(pos, actor, cands, &cands[i].call) == Some(cands[i].priority)
        };
        let removed: Vec<usize>;
        let pick = match ev.answer {
            Answer::Act | Answer::Double if chosen.is_some_and(is_plain_pass) => {
                let floor = if ev.answer == Answer::Double {
                    let best_double = order
                        .iter()
                        .find(|&&i| cands[i].call == Call::Double && read_ok(i));
                    match best_double {
                        Some(&d) => Some(cands[d].priority),
                        None => {
                            ct.fallback = Some("double; no double admits the hand: pass".into());
                            return chosen;
                        }
                    }
                } else {
                    None
                };
                let p = order.iter().copied().find(|&i| {
                    cands[i].call != Call::Pass
                        && floor
                            .is_none_or(|f| cands[i].call == Call::Double || cands[i].priority >= f)
                        && read_ok(i)
                });
                match p {
                    Some(i) => {
                        removed = order.iter().copied().take_while(|&j| j != i).collect();
                        ct.effect = Some(CompeteEffect {
                            text: format!(
                                "{}: {} over the pass",
                                ev.answer.as_str(),
                                cands[i].call.to_pbn()
                            ),
                            reason: format!("compete: {}", ev.answer.as_str()),
                            removed,
                        });
                        Some(i)
                    }
                    None => {
                        ct.fallback = Some(format!(
                            "{}; no call admits the hand: pass",
                            ev.answer.as_str()
                        ));
                        chosen
                    }
                }
            }
            Answer::Stop if !forced => {
                let setting = crate::compete::Setting::new(
                    pos,
                    actor,
                    self.valuation[side(actor)].compete,
                    crate::compete::pass_forcing(
                        pos,
                        actor,
                        self.valuation[side(actor)].power_majority,
                    ),
                );
                let Some(setting) = setting else {
                    return chosen;
                };
                let y = setting.their_suit;
                let capped = |i: usize| {
                    let c = &cands[i];
                    let Call::Bid { level, strain } = c.call else {
                        return false;
                    };
                    let Some(x) = suit_of_strain(strain) else {
                        return false;
                    };
                    let rule = &sys.rules[c.entry].rule;
                    if c.priority > -4 || rule.artificial || x == y {
                        return false;
                    }
                    let forces_or_asks = rule.sets.iter().any(|a| match a.name.as_str() {
                        "forcing" => true,
                        "ask" => !matches!(&a.value, Expr::Path { path }
                            if path.len() == 1 && path[0].name == "signoff"),
                        _ => false,
                    });
                    if forces_or_asks {
                        return false;
                    }
                    let safe = setting
                        .eval_strain(facts.hcp, facts.len[x], facts.len[y], x)
                        .map_or(0, |e| e.safe_level);
                    level > safe
                };
                let cut: Vec<usize> = order.iter().copied().filter(|&i| capped(i)).collect();
                if cut.is_empty() {
                    return chosen;
                }
                let p = order.iter().copied().find(|i| !cut.contains(i));
                if p != chosen {
                    let first = chosen.map(|i| cands[i].call.to_pbn()).unwrap_or_default();
                    ct.effect = Some(CompeteEffect {
                        text: format!("stop: {first} above the safe level removed"),
                        reason: "compete: stop, above the safe level".into(),
                        removed: cut,
                    });
                }
                p
            }
            _ => chosen,
        };
        pick
    }

    /// Bid a whole deal: `prefix` first (forced calls), then the engine's
    /// call for each seat's hand until the auction ends or reaches
    /// `max_calls`. `hands` is indexed by `Direction::to_index`.
    ///
    /// Each call keeps how it was read (`step`: what it shows, its alert,
    /// the rule that gave it its meaning, as partner and the opponents read
    /// it) and, for the engine's own calls, the choice with the hand.
    /// `Err` names the first prefix call that is not legal.
    pub fn bid_deal(
        &self,
        hands: &[Hand; 4],
        dealer: Direction,
        vul: Vulnerability,
        scoring: ScoringMethod,
        prefix: &[Call],
        max_calls: usize,
    ) -> Result<DealAuction, String> {
        self.bid_deal_with(hands, dealer, vul, scoring, prefix, max_calls, None)
    }

    /// `bid_deal`; with `oracle: Some(slack)` (TEST ONLY, see
    /// `choose_oracle`) every call is chosen with its partner read from
    /// the partner's actual hand.
    #[allow(clippy::too_many_arguments)]
    pub fn bid_deal_with(
        &self,
        hands: &[Hand; 4],
        dealer: Direction,
        vul: Vulnerability,
        scoring: ScoringMethod,
        prefix: &[Call],
        max_calls: usize,
        oracle: Option<i32>,
    ) -> Result<DealAuction, String> {
        let mut pos = self.start(dealer, vul, scoring);
        let mut calls = Vec::new();
        for (i, call) in prefix.iter().enumerate() {
            let auction = pos.auction();
            if auction.is_complete() {
                return Err(format!(
                    "call {} ({call}): the auction is already over",
                    i + 1
                ));
            }
            if !auction.is_legal(call) {
                return Err(format!("call {} ({call}) is not legal here", i + 1));
            }
            let step = self.advance(&mut pos, call);
            calls.push(DealCall { step, choice: None });
        }
        let mut complete = pos.auction().is_complete();
        while !complete && calls.len() < max_calls {
            let seat = pos.next_caller();
            let hand = &hands[seat.to_index()];
            let choice = match oracle {
                None => self.choose(&pos, hand),
                Some(slack) => {
                    self.choose_oracle(&pos, hand, &hands[(seat.to_index() + 2) % 4], slack)
                }
            };
            let step = self.advance(&mut pos, &choice.call);
            calls.push(DealCall {
                step,
                choice: Some(choice),
            });
            complete = pos.auction().is_complete();
        }
        Ok(DealAuction { calls, complete })
    }

    /// Bid the bot seats of a practice table in turn: the `given` calls
    /// first (anyone's: a human's, or a call another bidder made where this
    /// engine had no rule), then the engine's call for each bot seat until
    /// the auction ends, a seat that is not a bot is to call, or, with
    /// `OnNoRule::Stop`, a bot seat reaches a position where no rule
    /// applies. The caller then supplies that call itself (the table's
    /// fallback bidder), appends it to `given` and calls again.
    ///
    /// Every call, given or made, is read the same way (`step`), so the
    /// meanings of a human's call and of a fallback call come out as
    /// `interpret` gives them. `Err` names the first given call that is not
    /// legal, or a bot seat without a hand.
    pub fn auction(
        &self,
        table: &Table,
        given: &[Call],
        on_no_rule: OnNoRule,
    ) -> Result<TableAuction, String> {
        for seat in SEATS {
            if table.bots[seat.to_index()] && table.hands[seat.to_index()].is_none() {
                return Err(format!("{} is a bot seat without a hand", seat.to_char()));
            }
        }
        let mut pos = self.start(table.dealer, table.vul, table.scoring);
        let mut calls = Vec::new();
        for (i, call) in given.iter().enumerate() {
            let auction = pos.auction();
            if auction.is_complete() {
                return Err(format!(
                    "call {} ({call}): the auction is already over",
                    i + 1
                ));
            }
            if !auction.is_legal(call) {
                return Err(format!("call {} ({call}) is not legal here", i + 1));
            }
            let step = self.advance(&mut pos, call);
            calls.push(DealCall { step, choice: None });
        }
        let stop = loop {
            let index = calls.len();
            if pos.auction().is_complete() {
                break TableStop {
                    reason: StopReason::Complete,
                    seat: None,
                    index,
                    choice: None,
                };
            }
            let seat = pos.next_caller();
            let Some(hand) = table.hands[seat.to_index()]
                .as_ref()
                .filter(|_| table.bots[seat.to_index()])
            else {
                break TableStop {
                    reason: StopReason::HumanToCall,
                    seat: Some(seat),
                    index,
                    choice: None,
                };
            };
            let choice = self.choose(&pos, hand);
            if choice.rule.is_none() && on_no_rule == OnNoRule::Stop {
                break TableStop {
                    reason: StopReason::NoRule,
                    seat: Some(seat),
                    index,
                    choice: Some(choice),
                };
            }
            let step = self.advance(&mut pos, &choice.call);
            calls.push(DealCall {
                step,
                choice: Some(choice),
            });
        };
        Ok(TableAuction {
            given: given.len(),
            calls,
            stop,
            position: pos,
        })
    }
}

const SEATS: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];

/// A practice table for `Engine::auction`: the board, and which seats the
/// engine bids for.
#[derive(Debug, Clone)]
pub struct Table {
    pub dealer: Direction,
    pub vul: Vulnerability,
    pub scoring: ScoringMethod,
    /// By `Direction::to_index`. Every bot seat needs its hand; the others
    /// may be left out (they are not looked at).
    pub hands: [Option<Hand>; 4],
    /// By `Direction::to_index`: the seats the engine bids for.
    pub bots: [bool; 4],
}

/// What `Engine::auction` does at a bot seat where no rule applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnNoRule {
    /// Stop there, so the caller can take another bidder's call.
    Stop,
    /// Pass (what `bid` and `bid_deal` do) and go on.
    Pass,
}

/// Why `Engine::auction` stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    /// The auction is over.
    Complete,
    /// A seat the engine does not bid for is to call.
    HumanToCall,
    /// A bot seat is to call and no rule applies (with `OnNoRule::Stop`).
    NoRule,
}

/// Where `Engine::auction` stopped.
#[derive(Debug, Clone, Serialize)]
pub struct TableStop {
    pub reason: StopReason,
    /// The seat to call; `None` when the auction is complete.
    pub seat: Option<Direction>,
    /// The index (0-based, from the dealer's first call) of the next call:
    /// the number of calls so far.
    pub index: usize,
    /// At a `NoRule` stop, the engine's choice there: a pass with no rule,
    /// and every candidate with why it failed.
    pub choice: Option<Choice>,
}

/// A practice-table auction bid by `Engine::auction`.
#[derive(Debug, Clone, Serialize)]
pub struct TableAuction {
    /// Every call so far: the given ones first (`choice` is `None`), then
    /// the engine's (`choice` is `Some`).
    pub calls: Vec<DealCall>,
    /// How many of `calls` were given.
    pub given: usize,
    pub stop: TableStop,
    /// The table after the last call.
    pub position: Position,
}

/// One call of an auction bid by `Engine::bid_deal`.
#[derive(Debug, Clone, Serialize)]
pub struct DealCall {
    /// How the call was read (`step.caller`, `step.call`, what it shows).
    pub step: Step,
    /// The engine's choice with the caller's hand; `None` for a call forced
    /// by the prefix.
    pub choice: Option<Choice>,
}

/// An auction bid by `Engine::bid_deal`.
#[derive(Debug, Clone, Serialize)]
pub struct DealAuction {
    pub calls: Vec<DealCall>,
    /// False when the auction was stopped at `max_calls`.
    pub complete: bool,
}

/// An alert with `{name}`s in its text filled in, as explanations are
/// (`{nt_min} to {nt_max}` is announced as `15 to 17`). Works on a copy of
/// the bindings, so it cannot change anything else the caller resolves.
/// Does a rule's explanation or alert text carry a `{known(...)}`?
fn rule_says_known(r: &bidspec::ast::Rule) -> bool {
    const OPEN: &str = "{known(";
    r.explanation.contains(OPEN)
        || match &r.alert {
            Some(Alert::Alert { text: Some(t), .. }) | Some(Alert::Announce { text: t }) => {
                t.contains(OPEN)
            }
            _ => false,
        }
}

fn fill_alert(alert: &Option<Alert>, ctx: &Ctx, b: &Bindings) -> Option<Alert> {
    let fill = |t: &str| {
        if t.contains('{') {
            ctx.interpolate(t, &mut b.clone())
        } else {
            t.to_string()
        }
    };
    alert.as_ref().map(|a| match a {
        Alert::Alert { text, delayed } => Alert::Alert {
            text: text.as_deref().map(fill),
            delayed: *delayed,
        },
        Alert::Announce { text } => Alert::Announce { text: fill(text) },
    })
}

fn sorted(b: &Bindings) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = b
        .iter()
        .map(|(k, v)| (k.clone(), format!("{v:?}")))
        .collect();
    v.sort();
    v
}

fn is_const(e: &Expr) -> bool {
    matches!(e, Expr::And { all } if all.is_empty())
        || matches!(e, Expr::Or { any } if any.is_empty())
}

/// The first conjunct of `e` that is not known true, for explanations.
fn first_failing(ctx: &Ctx, e: &Expr, b: &mut Bindings) -> String {
    if let Expr::And { all } = e {
        for sub in all {
            if ctx.cond(sub, b) != Ok(Tri::True) {
                return sub.to_string();
            }
        }
    }
    e.to_string()
}

/// The relay is over: the asker placed the contract, or they bid.
fn end_relay(st: &mut SideState) {
    if let Some(r) = st.relay.as_mut() {
        if !r.ended {
            r.ended = true;
            if st.ask.as_ref().is_some_and(|a| a.kind == "relay") {
                st.ask = None;
            }
            if st.answered.as_ref().is_some_and(|a| a.kind == "relay") {
                st.answered = None;
            }
        }
    }
}

/// Questions and forcing move on when a player calls.
fn advance_state(st: &mut SideState, caller: Direction) {
    if st.answered.as_ref().is_some_and(|a| a.by == caller) {
        st.answered = None;
    }
    if let Some(ask) = st.ask.take() {
        if ask.by == caller.partner() {
            st.answered = Some(ask);
        } else {
            st.ask = Some(ask);
        }
    }
    if st.forcing == Forcing::Round && st.forcing_by == Some(caller.partner()) {
        st.forcing = Forcing::None;
        st.forcing_by = None;
    }
}

/// The state names `sets` may assign, with the form of their value
/// (`args`), as `rbb bid terms` prints them. `check_sets` accepts exactly
/// these and `apply_sets` applies them; `sets_match_apply_sets` keeps the
/// two in step.
pub const SET_KEYS: &[crate::eval::Term] = &[
    crate::eval::Term {
        name: "forcing",
        args: "=round/game/none",
        meaning: "`round`: partner may not pass if RHO passes; `game`: neither \
                  partner may pass below game (a round force never weakens it); \
                  `none` ends a force",
    },
    crate::eval::Term {
        name: "trump",
        args: "=x",
        meaning: "the agreed strain: a suit, `N`/`NT`, a suit variable or `trump`",
    },
    crate::eval::Term {
        name: "ladder",
        args: "=control/stopper",
        meaning: "a ladder call (control or stopper bids, recorded alike): the \
                  suits it skipped, other than trump, become `denied(x)` for the \
                  caller, the suit it names `cued(x)`",
    },
    crate::eval::Term {
        name: "limit",
        args: "=preempt/splinter",
        meaning: "the call limits its bidder whatever its range (`preempt`: a \
                  weak two, a preempt, a weak jump overcall or shift; \
                  `splinter`: responder's splinter, a limited raise): partner \
                  is the captain (`we.captain`), unless one of us limited earlier",
    },
    crate::eval::Term {
        name: "captain",
        args: "=me",
        meaning: "captaincy by agreement: the caller is the captain (`we.captain`), \
                  as if his partner had limited his hand; sticky like a limit \
                  (the first of us to limit or to say so keeps it). The KK \
                  asker's first relay; it changes who may start a slam move \
                  (what a call may choose), never how any call is read",
    },
    crate::eval::Term {
        name: "relay",
        args: "=<word>",
        meaning: "a relay ask: the word names the stage the ask puts the relay \
                  in, one of the words of the convention's relay scheme (rule \
                  language 11; the control ask, the next denial ask, ...); \
                  also sets the pending ask (kind `relay`). Partner's answer \
                  is `shows relay.answer = n`; the call that follows any other \
                  call of the asker, or an opponent's bid, ends the relay \
                  (docs/CONTRACT.md \"Relay answers\")",
    },
    crate::eval::Term {
        name: "ask",
        args: "=kind(x, ...)",
        meaning: "a question to partner, read by `asked kind(...)` and \
                  `answered kind(...)`; the kind is a free name, the arguments \
                  (optional) each a suit, `N`/`NT`, a suit variable or `trump`",
    },
];

/// The values `sets ladder=` accepts (the engine records them alike).
const LADDER_KINDS: &[&str] = &["control", "stopper"];

/// A bare word (`round`, `control`, `x`), if `e` is one.
fn bare_word(e: &Expr) -> Option<&str> {
    match e {
        Expr::Path { path } if path.len() == 1 && path[0].args.is_none() => {
            Some(path[0].name.as_str())
        }
        _ => None,
    }
}

/// A strain as `sets trump=` and an `ask` argument take it.
fn strain_form(e: &Expr) -> bool {
    bare_word(e).is_some_and(|n| {
        crate::knowledge::suit_index(n).is_some()
            || matches!(n, "N" | "NT" | "trump")
            || crate::eval::is_variable(n)
    })
}

/// What is wrong with one `sets` assignment, if anything.
/// What `sets limit=...` may name: a call that limits its bidder whatever
/// its range. A preempt (a weak two, a weak jump overcall or shift) and
/// responder's splinter (Rick 2026-12-14: a limited raise, so opener is the
/// captain).
const LIMIT_KINDS: &[&str] = &["preempt", "splinter"];

fn check_assign(a: &bidspec::ast::Assign) -> Option<String> {
    let v = &a.value;
    match a.name.as_str() {
        "forcing" => match bare_word(v) {
            Some("round" | "game" | "none") => None,
            _ => Some(format!("sets forcing: `{v}` is not round, game or none")),
        },
        "trump" if strain_form(v) => None,
        "trump" => Some(format!(
            "sets trump: `{v}` is not a strain (a suit, N, a suit variable or trump)"
        )),
        "ladder" => match bare_word(v) {
            Some(w) if LADDER_KINDS.contains(&w) => None,
            _ => Some(format!(
                "sets ladder: `{v}` is not {}",
                LADDER_KINDS.join(" or ")
            )),
        },
        "limit" => match bare_word(v) {
            Some(w) if LIMIT_KINDS.contains(&w) => None,
            _ => Some(format!(
                "sets limit: `{v}` is not {}",
                LIMIT_KINDS.join(" or ")
            )),
        },
        "captain" => match bare_word(v) {
            Some("me") => None,
            _ => Some(format!("sets captain: `{v}` is not me")),
        },
        // The words are the convention's relay scheme's (`check_terms`).
        "relay" => match bare_word(v) {
            Some(_) => None,
            _ => Some(format!("sets relay: `{v}` is not a relay word")),
        },
        "ask" => match v {
            Expr::Path { path } if path.len() == 1 => {
                let bad: Vec<String> = path[0]
                    .args
                    .iter()
                    .flatten()
                    .filter(|x| !strain_form(x))
                    .map(|x| format!("`{x}`"))
                    .collect();
                (!bad.is_empty()).then(|| {
                    format!(
                        "sets ask: {} is not a strain (a suit, N, a suit variable or trump)",
                        bad.join(", ")
                    )
                })
            }
            _ => Some(format!(
                "sets ask: `{v}` is not a question (`kind` or `kind(x)`)"
            )),
        },
        n => Some(format!(
            "sets: unknown state `{n}` (known: {})",
            SET_KEYS
                .iter()
                .map(|k| k.name)
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// Every `sets` in every rule names a state `apply_sets` knows, with a
/// value of the right form. Errors name the file and the rule's line:
/// otherwise a misspelt state is only a warning in the trace when the
/// rule is used, and the state is silently not set.
/// The rule sets a round or game force (`sets forcing=round|game`).
fn sets_round_or_game_force(rule: &bidspec::ast::Rule) -> bool {
    rule.sets
        .iter()
        .any(|a| a.name == "forcing" && matches!(bare_word(&a.value), Some("round" | "game")))
}

/// The ranges a call's own `shows` leave on a hand that is otherwise
/// unknown, when they leave no strength top (HCP, either total, declarer
/// points): the reading of a forcing ask that caps nobody. `None` when the
/// call has a top of its own or shows nothing to compare.
fn own_reading(v: Valuation, meaning: &Option<Expr>) -> Option<SeatKnowledge> {
    let base = SeatKnowledge::with_valuation(v);
    let own = base.narrowed_view(meaning.as_ref()?);
    (strength_tops(&own) == strength_tops(&base)).then_some(own)
}

/// The tops of the strength ranges: HCP, notrump and suit total points,
/// declarer points.
fn strength_tops(k: &SeatKnowledge) -> [i32; 4] {
    [k.hcp.hi, k.pts[0].hi, k.pts[1].hi, k.dp.hi]
}

/// The floors of the same ranges.
fn strength_floors(k: &SeatKnowledge) -> [i32; 4] {
    [k.hcp.lo, k.pts[0].lo, k.pts[1].lo, k.dp.lo]
}

/// Is the denial of `resolved` a top slice of an ask whose own reading is
/// `own`? Adding the denied rule's conditions to the ask's reading raises
/// a strength floor and lowers no top: the rule needs more strength than
/// the ask and has nothing above it, so its negation could only cap the
/// ask (docs/JUDGMENT-LAYER.md §4, "Asks and top slices").
fn is_top_slice(own: &SeatKnowledge, resolved: &Expr) -> bool {
    let both = own.narrowed_view(resolved);
    let (lo0, lo1) = (strength_floors(own), strength_floors(&both));
    let (hi0, hi1) = (strength_tops(own), strength_tops(&both));
    (0..4).any(|i| lo1[i] > lo0[i]) && (0..4).all(|i| hi1[i] >= hi0[i])
}

/// The rule sets a force (`sets forcing=...`).
fn sets_forcing(rule: &bidspec::ast::Rule) -> bool {
    rule.sets.iter().any(|a| a.name == "forcing")
}

/// Does `e` name `pass_forcing`?
fn names_pass_forcing(e: &Expr) -> bool {
    match e {
        Expr::And { all } => all.iter().any(names_pass_forcing),
        Expr::Or { any } => any.iter().any(names_pass_forcing),
        Expr::Not { expr } | Expr::Maybe { expr } => names_pass_forcing(expr),
        Expr::Path { path } => path.len() == 1 && path[0].name == "pass_forcing",
        _ => false,
    }
}

pub fn check_sets(modules: &[bidspec::Module]) -> Vec<bidspec::Diagnostic> {
    fn walk(
        m: &bidspec::Module,
        c: &bidspec::ast::Context,
        under: bool,
        out: &mut Vec<bidspec::Diagnostic>,
    ) {
        let under = under || c.when.as_ref().is_some_and(names_pass_forcing);
        for r in &c.rules {
            // A forcing pass belongs where a pass is forcing (§5.3).
            if matches!(r.call, CallSpec::Pass)
                && sets_forcing(r)
                && !under
                && !r.when.as_ref().is_some_and(names_pass_forcing)
            {
                out.push(bidspec::Diagnostic {
                    file: m.file.clone(),
                    line: r.line,
                    col: 0,
                    message: "a pass that `sets forcing` (a forcing pass) needs a context or `when` with `pass_forcing`".into(),
                });
            }
            for a in &r.sets {
                if let Some(message) = check_assign(a) {
                    out.push(bidspec::Diagnostic {
                        file: m.file.clone(),
                        line: r.line,
                        col: 0,
                        message,
                    });
                }
            }
        }
        for inner in &c.contexts {
            walk(m, inner, under, out);
        }
    }
    let mut out = Vec::new();
    for m in modules {
        for c in &m.contexts {
            walk(m, c, false, &mut out);
        }
    }
    out
}

/// The description of a call several rules read: their text when they
/// agree, else the name they share before a colon ("Splinter: ..."), else
/// nothing (the announcement then states only what the call showed).
fn common_description(texts: &[String]) -> String {
    let Some(first) = texts.first() else {
        return String::new();
    };
    if texts.iter().all(|t| t == first) {
        return first.clone();
    }
    let name = |t: &str| t.split_once(':').map(|(n, _)| n.trim().to_string());
    match name(first) {
        Some(n) if texts.iter().all(|t| name(t).as_deref() == Some(n.as_str())) => n,
        _ => String::new(),
    }
}

/// What the table is told about `step`, just applied to `pos`
/// (`Step::announced`). A force counts when this call set it, not when it
/// only kept partner's. A pass no rule reads is announced as "Pass" and what
/// it shows. A transfer is a question this call asked (`transfer`, `texas`,
/// `texas2`) naming one suit.
fn announce(
    pos: &Position,
    caller: Direction,
    before: &SeatKnowledge,
    was: &crate::SideState,
    step: &Step,
    told: &str,
) -> crate::explain::Announced {
    let now = pos.side_state(caller);
    let forcing = if now.forcing_by == Some(caller)
        && (was.forcing_by != Some(caller) || was.forcing != now.forcing)
    {
        now.forcing
    } else {
        Forcing::None
    };
    let description = match &step.explanation {
        Some(_) => told,
        None if step.call.is_pass() => "Pass",
        None => "",
    };
    let transfer = now
        .ask
        .as_ref()
        .filter(|a| a.by == caller && was.ask.as_ref() != Some(*a))
        .filter(|a| matches!(a.kind.as_str(), "transfer" | "texas" | "texas2"))
        .and_then(|a| match a.args.as_slice() {
            [s] => crate::eval::suit_of_strain(*s),
            _ => None,
        });
    let seat = caller.to_index();
    let mut announced = crate::explain::Announced::new(&crate::explain::Shown {
        description,
        before,
        after: &pos.knowledge[seat],
        others: [1, 2, 3].map(|k| &pos.knowledge[(seat + k) % 4]),
        artificial: step.artificial,
        forcing,
        trump: now.trump.and_then(crate::eval::suit_of_strain),
    });
    announced.transfer = transfer;
    announced.call_kind = match step.call {
        Call::Pass => crate::explain::CallKind::Pass,
        Call::Double => crate::explain::CallKind::Double,
        Call::Redouble => crate::explain::CallKind::Redouble,
        _ => crate::explain::CallKind::Bid,
    };
    announced.has_rule = step.rule.is_some();
    announced.ask = now
        .ask
        .as_ref()
        .filter(|a| a.by == caller && was.ask.as_ref() != Some(*a))
        .map(|a| a.kind.clone());
    announced.answers = was
        .ask
        .as_ref()
        .filter(|a| a.by == caller.partner())
        .map(|a| a.kind.clone());
    announced
}

fn apply_sets(
    st: &mut SideState,
    sets: &[bidspec::ast::Assign],
    ctx: &Ctx,
    b: &mut Bindings,
    caller: Direction,
    (pos, call): (&Position, &Call),
    warnings: &mut Vec<String>,
) {
    for a in sets {
        match a.name.as_str() {
            "trump" => {
                let t = match ctx.eval(&a.value, b) {
                    Ok(Val::Suit(s)) => Some(strain_of_suit(s)),
                    Ok(Val::Strain(s)) => Some(s),
                    other => {
                        warnings.push(format!("sets trump: {other:?} is not a strain"));
                        None
                    }
                };
                if let Some(t) = t {
                    st.trump = Some(t);
                }
            }
            // `sets ladder=control`: a control-bid ladder call. Record the
            // suits it skipped (not the trump suit) as denied by the caller,
            // and the suit it names as cued.
            "ladder" => {
                let trump = st.trump.and_then(suit_of_strain);
                let who = caller.to_index();
                for s in 0..4 {
                    if Some(s) != trump && pos.would_skip(call, s) {
                        st.denied[who] |= 1 << s;
                    }
                }
                if let Call::Bid { strain, .. } = call {
                    if let Some(s) = suit_of_strain(*strain) {
                        if Some(s) != trump {
                            st.cued[who] |= 1 << s;
                        }
                    }
                }
            }
            // `sets limit=preempt`: a preempt limits its bidder whatever its
            // range (Rick 2026-12-14): partner is the captain.
            "limit" => {
                if st.limited.is_none() {
                    st.limited = Some(caller);
                }
            }
            // `sets captain=me`: the caller is the captain by agreement (the
            // KK asker's first relay). The side's `limited` hand is his
            // partner, as a limit would set it: first to say so keeps it.
            "captain" => {
                if bare_word(&a.value) != Some("me") {
                    warnings.push(format!("sets captain: `{}` is not me", a.value));
                } else if st.limited.is_none() {
                    st.limited = Some(caller.partner());
                }
            }
            "forcing" => {
                let f = match &a.value {
                    Expr::Path { path } => match path[0].name.as_str() {
                        "round" => Some(Forcing::Round),
                        "game" => Some(Forcing::Game),
                        "none" => Some(Forcing::None),
                        _ => None,
                    },
                    _ => None,
                };
                match f {
                    Some(f) => {
                        // A round force never weakens a game force.
                        if !(f == Forcing::Round && st.forcing == Forcing::Game) {
                            st.forcing = f;
                            st.forcing_by = Some(caller);
                        }
                    }
                    None => warnings.push(format!(
                        "sets forcing: `{}` is not round, game or none",
                        a.value
                    )),
                }
            }
            "ask" => match &a.value {
                Expr::Path { path } if path.len() == 1 => {
                    let seg = &path[0];
                    let mut args = Vec::new();
                    for arg in seg.args.iter().flatten() {
                        match ctx.eval(arg, b) {
                            Ok(Val::Suit(s)) => args.push(strain_of_suit(s)),
                            Ok(Val::Strain(s)) => args.push(s),
                            other => {
                                warnings.push(format!("sets ask: argument `{arg}` is {other:?}"))
                            }
                        }
                    }
                    st.ask = Some(Ask {
                        kind: seg.name.clone(),
                        args,
                        by: caller,
                    });
                }
                other => warnings.push(format!("sets ask: `{other}` is not a question")),
            },
            "relay" => {
                let word = bare_word(&a.value).unwrap_or("");
                relay_ask(st, word, caller, ctx, (pos, call), warnings);
            }
            n => warnings.push(format!("sets: unknown state `{n}`")),
        }
    }
}

/// `sets relay=<word>`: the asker's call puts the relay in its next stage,
/// as the convention's relay scheme says (`relay::Scheme::enter`;
/// docs/CONTRACT.md "Relay answers").
fn relay_ask(
    st: &mut SideState,
    word: &str,
    caller: Direction,
    ctx: &Ctx,
    (pos, call): (&Position, &Call),
    warnings: &mut Vec<String>,
) {
    let Call::Bid { level, strain } = call else {
        warnings.push("sets relay: the call is not a bid".into());
        return;
    };
    let Some((id, sch)) = ctx_relay_scheme(ctx) else {
        warnings.push(format!(
            "sets relay: the convention has no relay scheme, `{word}` is not read"
        ));
        return;
    };
    // What the teller's calls have shown of his count, not tied to HCP.
    let tk = pos.knowledge(caller.partner());
    let (sure, _) = crate::honours::singles(&tk.len);
    let range = match &tk.hon {
        Some(h) => h.range_of(|h| sch.count(h, sure)),
        None => None,
    }
    .unwrap_or(Range::new(0, 11));
    let prev = st
        .relay
        .clone()
        .filter(|r| r.asker == caller && !r.ended && r.scheme == id && sch.is_walk(r.stage))
        .map(|r| (r.stage, r.asks));
    let Some((stage, floor, asks)) = sch.enter(word, prev, range) else {
        warnings.push(format!(
            "sets relay: `{word}` is no relay word of this convention"
        ));
        return;
    };
    st.relay = Some(crate::position::RelayState {
        asker: caller,
        scheme: id,
        stage,
        floor,
        asks,
        at: (*level, crate::eval::strain_rank(*strain)),
        ended: false,
    });
    st.ask = Some(Ask {
        kind: "relay".into(),
        args: Vec::new(),
        by: caller,
    });
}

/// The relay scheme of the module of the rule whose `sets` are applied.
fn ctx_relay_scheme(ctx: &Ctx) -> Option<(u16, Arc<crate::relay::Scheme>)> {
    match ctx.params.get(crate::eval::RELAY_PARAM) {
        Some(Val::Num(r)) => crate::relay::get(r.lo as u16).map(|s| (r.lo as u16, s)),
        _ => None,
    }
}

/// The generic reading of an unread natural suit bid at the three level
/// or higher (`advance_from`): five or more cards, unless the caller's
/// opponents have named the suit (a cue bid) or the caller cannot hold
/// five.
/// The source a line added while reading the next call of `pos` records.
fn src(pos: &Position, call: &Call, meaning: &str, kind: ShownKind) -> ShownSrc {
    ShownSrc {
        call: Some(pos.calls.len()),
        call_text: call.to_string(),
        meaning: meaning.to_string(),
        kind,
    }
}

fn unread_natural_five(
    pos: &Position,
    caller: Direction,
    call: &Call,
    k: &SeatKnowledge,
) -> Option<Expr> {
    let Call::Bid { level, strain } = call else {
        return None;
    };
    let s = suit_of_strain(*strain)?;
    if *level < 3 || k.len[s].hi < 5 || k.len[s].lo >= 5 {
        return None;
    }
    if pos.named(caller.next(), *strain) || pos.named(caller.prev(), *strain) {
        return None;
    }
    Some(Expr::Cmp {
        cmp: bidspec::ast::CmpOp::Ge,
        lhs: Box::new(crate::eval::path_expr(crate::knowledge::SUITS[s])),
        rhs: Box::new(Expr::Int { value: 5 }),
    })
}

/// Does the auction end with any of one `after` line's alternatives?
/// The first that matches keeps its bindings; the others leave none. An
/// alternative from a named pattern matches only where its definition's
/// condition holds too (`when kokish`).
fn match_any(alts: &[Alt], calls: &[Call], ctx: &Ctx, b: &mut Bindings) -> bool {
    for p in alts {
        let mut trial = b.clone();
        if match_pattern(&p.calls, calls, ctx, &mut trial)
            && p.when
                .as_ref()
                .is_none_or(|w| ctx.cond(w, &mut trial) == Ok(Tri::True))
        {
            *b = trial;
            return true;
        }
    }
    false
}

/// Does the auction so far end with this pattern (after leading passes)?
fn match_pattern(p: &[PatternCall], calls: &[Call], ctx: &Ctx, b: &mut Bindings) -> bool {
    let (k, n) = (p.len(), calls.len());
    // `systems 2N ...`: the auction may hold anything before our notrump,
    // which must be where our side's system came on.
    if let Some(PatternCall {
        call: CallSpec::Systems { level },
        ..
    }) = p.first()
    {
        if k > n {
            return false;
        }
        let at = n - k;
        let ours = ctx.pos.sides[crate::position::side(ctx.actor)].systems == Some(at);
        let nt = matches!(&calls[at], Call::Bid { level: l, strain: bridge_types::Strain::NoTrump } if l == level);
        return ours
            && nt
            && p[1..]
                .iter()
                .zip(&calls[at + 1..])
                .all(|(pc, call)| match_call(&pc.call, call, ctx, b));
    }
    if k > n || !calls[..n - k].iter().all(Call::is_pass) {
        return false;
    }
    p.iter()
        .zip(&calls[n - k..])
        .enumerate()
        .all(|(i, (pc, call))| {
            opening_fits(pc, n - k + i, ctx.pos) && match_call(&pc.call, call, ctx, b)
        })
}

/// Does the pattern call bind the opening in the meaning it has
/// (docs/BIDDING-MODEL.md 3.19)? A call written plainly binds an opening
/// only in its standard meaning, `1C:strong_club` only in that meaning,
/// `any 1x` in any. Calls that are not the opening always fit.
fn opening_fits(pc: &PatternCall, at: usize, pos: &Position) -> bool {
    use bidspec::ast::CallMeaning;
    let Some(o) = pos.opening.as_ref().filter(|o| o.at == at) else {
        // Not the opening: no meaning to name (`any` still binds it).
        return !matches!(pc.meaning, Some(CallMeaning::Named { .. }));
    };
    match &pc.meaning {
        None => !o.overridden,
        Some(CallMeaning::Any) => true,
        Some(CallMeaning::Named { name }) => o.name.as_deref() == Some(name.as_str()),
    }
}

/// Suit variable classes: `M` is a major, `m` a minor, others any suit.
pub(crate) fn var_allows(var: &str, suit: usize) -> bool {
    match var {
        "M" => suit >= 2,
        "m" => suit < 2,
        _ => true,
    }
}

fn match_call(spec: &CallSpec, call: &Call, ctx: &Ctx, b: &mut Bindings) -> bool {
    match (spec, call) {
        (CallSpec::Any, _) => true,
        (CallSpec::Pass, Call::Pass)
        | (CallSpec::Double, Call::Double)
        | (CallSpec::Redouble, Call::Redouble) => true,
        (
            CallSpec::Bid { level, strain },
            Call::Bid {
                level: l,
                strain: s,
            },
        ) if level == l => match strain {
            StrainSpec::Lit(x) => crate::eval::strain_from_spec(*x) == *s,
            StrainSpec::Var(v) => match (b.get(v), suit_of_strain(*s)) {
                (Some(Val::Suit(bound)), Some(actual)) => *bound == actual,
                (None, Some(actual)) if var_allows(v, actual) => {
                    b.insert(v.clone(), Val::Suit(actual));
                    true
                }
                _ => false,
            },
            StrainSpec::Interp(n) => match ctx.eval(&crate::eval::path_expr(n), b) {
                Ok(Val::Strain(x)) => x == *s,
                Ok(Val::Suit(x)) => Some(x) == suit_of_strain(*s),
                _ => false,
            },
        },
        _ => false,
    }
}

/// The concrete calls a rule's call stands for.
fn expand(
    spec: &CallSpec,
    ctx: &Ctx,
    b: Bindings,
    auction: &bridge_types::Auction,
) -> Vec<(Call, Bindings)> {
    match spec {
        CallSpec::Bid {
            level,
            strain: StrainSpec::Var(v),
        } if !b.contains_key(v) => (0..4)
            .filter(|&s| var_allows(v, s))
            .map(|s| {
                let mut nb = b.clone();
                nb.insert(v.clone(), Val::Suit(s));
                (
                    Call::Bid {
                        level: *level,
                        strain: strain_of_suit(s),
                    },
                    nb,
                )
            })
            .collect(),
        // `step(n)`: the n-th cheapest legal bid, clubs to notrump at each level.
        CallSpec::Relative {
            func,
            arg: Some(arg),
        } if func == "step" => {
            use bridge_types::Strain;
            let Ok(n) = arg.parse::<usize>() else {
                return vec![];
            };
            (1..=7u8)
                .flat_map(|level| {
                    [
                        Strain::Clubs,
                        Strain::Diamonds,
                        Strain::Hearts,
                        Strain::Spades,
                        Strain::NoTrump,
                    ]
                    .map(|strain| Call::Bid { level, strain })
                })
                .filter(|c| auction.is_legal(c))
                .nth(n.saturating_sub(1))
                .map(|c| vec![(c, b)])
                .unwrap_or_default()
        }
        // `step(n skip ...)`: the n-th cheapest legal bid that is not one of
        // the reserved calls or in a reserved strain.
        CallSpec::Step { n, skip } => {
            use bridge_types::Strain;
            let mut b = b;
            let mut calls: Vec<Call> = Vec::new();
            let mut strains: Vec<Strain> = Vec::new();
            for s in skip {
                match s {
                    bidspec::ast::StepSkip::Call { call } => {
                        calls.extend(
                            expand(call, ctx, b.clone(), auction)
                                .into_iter()
                                .map(|(c, _)| c),
                        );
                    }
                    // `long6` (language 10): game and above in every suit the
                    // seat's partner has shown six or more of.
                    bidspec::ast::StepSkip::Strain {
                        strain: StrainSpec::Interp(name),
                    } if name == "long6" => {
                        let k = ctx.pos.knowledge(ctx.actor.partner());
                        let long = crate::relay::long6_of(&k.len);
                        for level in 1..=7u8 {
                            for (rank, strain) in [
                                Strain::Clubs,
                                Strain::Diamonds,
                                Strain::Hearts,
                                Strain::Spades,
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                if crate::relay::long6_game(level, rank as u8, &long) {
                                    calls.push(Call::Bid { level, strain });
                                }
                            }
                        }
                    }
                    bidspec::ast::StepSkip::Strain { strain } => {
                        let st = match strain {
                            StrainSpec::Lit(x) => Some(crate::eval::strain_from_spec(*x)),
                            StrainSpec::Var(v) => match b.get(v) {
                                Some(Val::Suit(s)) => Some(strain_of_suit(*s)),
                                _ => None,
                            },
                            StrainSpec::Interp(name) => {
                                match ctx.eval(&crate::eval::path_expr(name), &mut b) {
                                    Ok(Val::Strain(x)) => Some(x),
                                    Ok(Val::Suit(x)) => Some(strain_of_suit(x)),
                                    _ => None,
                                }
                            }
                        };
                        strains.extend(st);
                    }
                }
            }
            (1..=7u8)
                .flat_map(|level| {
                    [
                        Strain::Clubs,
                        Strain::Diamonds,
                        Strain::Hearts,
                        Strain::Spades,
                        Strain::NoTrump,
                    ]
                    .map(|strain| Call::Bid { level, strain })
                })
                .filter(|c| auction.is_legal(c))
                .filter(|c| match c {
                    Call::Bid { strain, .. } => !strains.contains(strain),
                    _ => true,
                })
                .filter(|c| !calls.contains(c))
                .nth((*n as usize).saturating_sub(1))
                .map(|c| vec![(c, b)])
                .unwrap_or_default()
        }
        // `cheapest(w)` with `w` not yet bound: one candidate per suit, as
        // `2x` expands (before, no call at all, so the rule never applied).
        CallSpec::Relative {
            func,
            arg: Some(arg),
        } if (func == "cheapest" || func == "jump")
            && crate::eval::is_variable(arg)
            && !b.contains_key(arg)
            && !ctx.params.contains_key(arg) =>
        {
            (0..4)
                .filter(|&s| var_allows(arg, s))
                .flat_map(|s| {
                    let mut nb = b.clone();
                    nb.insert(arg.clone(), Val::Suit(s));
                    expand(spec, ctx, nb, auction)
                })
                .collect()
        }
        CallSpec::Relative {
            func,
            arg: Some(arg),
        } if func == "cheapest" || func == "jump" => {
            let mut b = b;
            let strain = match ctx.eval(&crate::eval::path_expr(arg), &mut b) {
                Ok(Val::Suit(s)) => strain_of_suit(s),
                Ok(Val::Strain(s)) => s,
                _ => return vec![],
            };
            let cheapest = (1..=7).find(|&l| auction.is_legal(&Call::Bid { level: l, strain }));
            let level = match (cheapest, func.as_str()) {
                (Some(l), "cheapest") => l,
                (Some(l), _) if l < 7 => l + 1,
                _ => return vec![],
            };
            vec![(Call::Bid { level, strain }, b)]
        }
        _ => {
            let mut b = b;
            match ctx.concrete_call(spec, &mut b) {
                Ok(Some(c)) => vec![(c, b)],
                _ => vec![],
            }
        }
    }
}

#[cfg(test)]
mod sets_tests {
    use super::*;
    use bridge_types::Strain;

    fn compile(src: &str) -> bidspec::Module {
        bidspec::compile(src, "t.bid", &bridge_card::Registry::parse("").unwrap()).unwrap()
    }

    fn rule_sets(sets: &str) -> Vec<bidspec::ast::Assign> {
        let m = compile(&format!(
            "module t \"t\"\nafter 1S (P)\n  2S  \"x\"  sets {sets}\n"
        ));
        m.contexts[0].rules[0].sets.clone()
    }

    /// `apply_sets` on one assignment, spades agreed and `x` and `M`
    /// bound: its warnings.
    fn apply(a: &bidspec::ast::Assign) -> Vec<String> {
        let mut pos = Position::new(
            Direction::South,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
        );
        for s in &mut pos.sides {
            s.trump = Some(Strain::Spades);
        }
        let params = crate::relay::testing::params();
        let ctx = Ctx {
            pos: &pos,
            actor: Direction::South,
            hand: None,
            params: &params,
            valuation: Valuation::default(),
            private: None,
        };
        let mut st = SideState {
            trump: Some(Strain::Spades),
            ..Default::default()
        };
        let mut b = Bindings::default();
        b.insert("x".into(), Val::Suit(2));
        b.insert("M".into(), Val::Suit(3));
        let call = Call::Bid {
            level: 2,
            strain: Strain::Spades,
        };
        let mut warnings = Vec::new();
        apply_sets(
            &mut st,
            std::slice::from_ref(a),
            &ctx,
            &mut b,
            Direction::South,
            (&pos, &call),
            &mut warnings,
        );
        warnings
    }

    /// Every value the check accepts, `apply_sets` applies without a
    /// warning, and the keys are those of `SET_KEYS`; every value it
    /// refuses, `apply_sets` warns about (`ladder` ignores its value).
    /// `sets limit=preempt` limits its bidder (captaincy): partner is the
    /// captain, unless one of us limited earlier (Rick 2026-12-14).
    #[test]
    fn a_preempt_limits_its_bidder() {
        let pos = Position::new(
            Direction::South,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
        );
        let params = crate::eval::Params::default();
        let ctx = Ctx {
            pos: &pos,
            actor: Direction::South,
            hand: None,
            params: &params,
            valuation: Valuation::default(),
            private: None,
        };
        let call = Call::Bid {
            level: 2,
            strain: Strain::Spades,
        };
        let a = rule_sets("limit=preempt");
        let mut st = SideState::default();
        let mut w = Vec::new();
        apply_sets(
            &mut st,
            &a,
            &ctx,
            &mut Bindings::default(),
            Direction::South,
            (&pos, &call),
            &mut w,
        );
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(st.limited, Some(Direction::South));
        // The first to limit keeps it.
        apply_sets(
            &mut st,
            &a,
            &ctx,
            &mut Bindings::default(),
            Direction::North,
            (&pos, &call),
            &mut w,
        );
        assert_eq!(st.limited, Some(Direction::South));
    }

    /// `sets captain=me` makes the caller the captain by agreement (the KK
    /// asker's first relay): his partner is the side's limited hand, as a
    /// limit would set it, and the first to limit or to say so keeps it.
    #[test]
    fn captain_me_hands_the_captaincy_to_the_caller() {
        let pos = Position::new(
            Direction::South,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
        );
        let params = crate::eval::Params::default();
        let ctx = Ctx {
            pos: &pos,
            actor: Direction::North,
            hand: None,
            params: &params,
            valuation: Valuation::default(),
            private: None,
        };
        let call = Call::Bid {
            level: 3,
            strain: Strain::Hearts,
        };
        let a = rule_sets("captain=me");
        let mut st = SideState::default();
        let mut w = Vec::new();
        let mut put = |st: &mut SideState, who: Direction| {
            apply_sets(
                st,
                &a,
                &ctx,
                &mut Bindings::default(),
                who,
                (&pos, &call),
                &mut w,
            )
        };
        put(&mut st, Direction::North);
        // North is the captain: the limited hand is South.
        assert_eq!(st.limited, Some(Direction::South));
        // Sticky: the other hand saying so later changes nothing.
        put(&mut st, Direction::South);
        assert_eq!(st.limited, Some(Direction::South));
        // An earlier limit stands.
        let mut st = SideState {
            limited: Some(Direction::North),
            ..Default::default()
        };
        put(&mut st, Direction::North);
        assert_eq!(st.limited, Some(Direction::North));
        assert!(w.is_empty(), "{w:?}");
    }

    /// The relay's public state (docs/kk-relay-design.md 10.3): the asks,
    /// the bucket after a 0-2 answer, the end on another call or a bid.
    #[test]
    fn relay_state_transitions() {
        let sch = crate::relay::testing::scheme();
        let word = |w: &str| sch.stage_by_word(w).unwrap();
        let mut pos = Position::new(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
        );
        let params = crate::relay::testing::params();
        let ask = Call::Bid {
            level: 4,
            strain: Strain::Clubs,
        };
        let sets = |s: &str, pos: &Position, st: &mut SideState, call: &Call| {
            let ctx = Ctx {
                pos,
                actor: Direction::North,
                hand: None,
                params: &params,
                valuation: Valuation::default(),
                private: None,
            };
            let mut w = Vec::new();
            apply_sets(
                st,
                &rule_sets(s),
                &ctx,
                &mut Bindings::default(),
                Direction::North,
                (pos, call),
                &mut w,
            );
            assert!(w.is_empty(), "{w:?}");
        };
        let mut st = SideState::default();
        sets("relay=ask_count", &pos, &mut st, &ask);
        let r = st.relay.clone().unwrap();
        assert_eq!(
            (r.stage, r.floor, r.asks, r.at),
            (word("count0"), 0, 0, (4, 0))
        );
        assert_eq!(st.ask.as_ref().map(|a| a.kind.as_str()), Some("relay"));
        // A teller known to hold 0-2 controls: the denial walk is the bucket.
        let shows = |s: &str| {
            bidspec::parse(
                &format!("module t \"t\"\n\nwhen opening\n  P \"x\" shows {s}\n"),
                "t",
            )
            .unwrap()
            .contexts[0]
                .rules[0]
                .shows
                .clone()
                .unwrap()
        };
        let k = &mut pos.knowledge[Direction::South.to_index()];
        assert!(k.add(shows("S=4,H=4,D=4,C=1")));
        k.add_honours(shows(&format!(
            "relay_count({}) <= 2",
            crate::relay::testing::id()
        )));
        sets("relay=ask_walk", &pos, &mut st, &ask);
        let r = st.relay.clone().unwrap();
        assert_eq!((r.stage, r.asks), (word("walk02"), 1));
        sets("relay=ask_walk", &pos, &mut st, &ask);
        let r = st.relay.clone().unwrap();
        assert_eq!((r.stage, r.asks), (word("walk02"), 2));
        sets("relay=ask_q", &pos, &mut st, &ask);
        let r = st.relay.clone().unwrap();
        assert_eq!((r.stage, r.asks), (word("walk_q"), 1));
        end_relay(&mut st);
        assert!(st.relay.as_ref().unwrap().ended && st.ask.is_none());
    }

    #[test]
    fn sets_match_apply_sets() {
        let good = [
            "forcing=round",
            "forcing=game",
            "forcing=none",
            "trump=H",
            "trump=N",
            "trump=NT",
            "trump=x",
            "trump=M",
            "trump=trump",
            "ladder=control",
            "ladder=stopper",
            "ask=signoff",
            "limit=preempt",
            "limit=splinter",
            "ask=invite(x)",
            "ask=keycards(trump)",
            "ask=control(S), forcing=game",
            "relay=ask_count",
            "relay=ask_walk",
            "relay=ask_q",
            "captain=me",
        ];
        let mut keys = std::collections::BTreeSet::new();
        for s in good {
            for a in rule_sets(s) {
                assert_eq!(check_assign(&a), None, "{s}");
                assert!(apply(&a).is_empty(), "{s}: {:?}", apply(&a));
                keys.insert(a.name.clone());
            }
        }
        let known: std::collections::BTreeSet<String> =
            SET_KEYS.iter().map(|k| k.name.to_string()).collect();
        assert_eq!(keys, known);
        for s in [
            "forcing=gam",
            "trump=Q",
            "trump=hcp",
            "trump=partner.S",
            "ask=invite(Q)",
            "ask=keycards(hcp)",
            "ask=partner.invite",
            "force=game",
            "captain=partner",
            "captain=x",
        ] {
            let a = &rule_sets(s)[0];
            assert!(check_assign(a).is_some(), "{s} passed the check");
            assert!(!apply(a).is_empty(), "{s}: apply_sets did not warn");
        }
        // Refused although `apply_sets` would read them.
        for s in ["ladder=cue", "forcing=round(S)"] {
            assert!(check_assign(&rule_sets(s)[0]).is_some(), "{s}");
        }
    }

    #[test]
    fn check_sets_names_file_and_line() {
        let m = compile(
            "module t \"t\"\nafter 1S (P)\n  2S  \"x\"  sets forcing=round\n  \
             3S  \"y\"  sets trump=Q\n",
        );
        let d = check_sets(&[m]);
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!((d[0].file.as_str(), d[0].line), ("t.bid", 4));
    }
}
