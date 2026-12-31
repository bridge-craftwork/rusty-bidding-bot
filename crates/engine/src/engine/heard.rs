//! Reading an auction with the opponents' announced meanings
//! (`crate::meanings`): a convention name the pack's table knows switches
//! that field on in their side's card (an engine variant, `variant`), and
//! for a call no rule reads, what the text says becomes what it shows.

use super::*;
use crate::knowledge::Range;
use crate::meanings::{self, Meanings};
use crate::HeardRead;

/// What one call's announcement will do, worked out before the replay.
#[derive(Debug, Clone)]
struct Planned {
    text: String,
    /// An unannounced runout after a doubled 1NT: read as natural (Rick,
    /// 2026-12-14), as a transfer would have been alerted.
    natural: bool,
    /// The name matched and the card changes it makes.
    name: Option<(String, Vec<String>)>,
}

/// The announcements of an auction, call by call, and the card changes
/// they make, by side.
#[derive(Debug, Clone, Default)]
struct Plan {
    calls: Vec<Option<Planned>>,
    changes: [Vec<String>; 2],
}

/// How many variant engines one engine keeps (each is the rule system of
/// a side with the announced convention switched on: tens of MB).
const VARIANT_LIMIT: usize = crate::lru::VARIANT_LIMIT;

/// The share of the cache bound a variant engine's caches get.
fn variant_cap() -> usize {
    (crate::lru::base_cap() / 8).max(256)
}

/// The engine to read with: this one, or a variant with the opponents'
/// announced conventions on their card.
enum Reader<'a> {
    Own(&'a Engine),
    Variant(Arc<Engine>),
}

impl std::ops::Deref for Reader<'_> {
    type Target = Engine;
    fn deref(&self) -> &Engine {
        match self {
            Reader::Own(e) => e,
            Reader::Variant(e) => e,
        }
    }
}

/// What a seat's knowledge bounds, to tell whether a condition narrowed
/// it.
fn bounds(k: &SeatKnowledge) -> impl PartialEq {
    (k.hcp, k.len, k.balanced, k.pts, k.tp, k.dp)
}

/// Record what an announced text added to call `at` (`Position::heard`),
/// so the caches tell the position from one without it.
fn push_heard(pos: &mut Position, at: usize, what: &str) {
    if !pos.heard.is_empty() {
        pos.heard.push(' ');
    }
    pos.heard.push_str(&format!("{at}:{what}"));
}

fn force_rank(f: Forcing) -> u8 {
    match f {
        Forcing::None => 0,
        Forcing::Round => 1,
        Forcing::Game => 2,
    }
}

/// A condition in the rule language (`hcp=15..17`), as an expression: how
/// an announced text's conditions (`meanings::Parsed::conditions`) are
/// read. Public for the simulator, which conditions a seat on them.
pub fn condition(text: &str) -> Option<Expr> {
    let src = format!("module heard \"heard\"\n\nwhen opening\n  P \"x\" shows {text}\n");
    bidspec::parse(&src, "heard")
        .ok()?
        .contexts
        .first()?
        .rules
        .first()?
        .shows
        .clone()
}

/// Whether call `i` is the runout of a doubled 1NT overcall: a suit bid
/// right after the double of its partner's 1NT, which itself answered a
/// bid by the doubling side. Such a bid that nobody announced or alerted
/// is natural (Rick, 2026-12-14): a transfer would have been alerted.
fn is_runout(calls: &[Call], i: usize) -> bool {
    use bridge_types::Strain;
    if i < 2 || !matches!(calls[i], Call::Bid { strain, .. } if strain != Strain::NoTrump) {
        return false;
    }
    if calls[i - 1] != Call::Double
        || !matches!(
            calls[i - 2],
            Call::Bid {
                level: 1,
                strain: Strain::NoTrump
            }
        )
    {
        return false;
    }
    (0..i - 2)
        .filter(|j| (i - 1 - j) % 2 == 0)
        .any(|j| matches!(calls[j], Call::Bid { .. }))
}

/// The least length a rule's promise counts as its main one: a text
/// that names lengths but leaves out a suit the call promised four or more
/// cards in describes another agreement.
const MAIN_LENGTH: i32 = 4;

/// How far an announced HCP floor or top must reach past the rule's to
/// count as another agreement: a point either way is the same agreement
/// counted differently (Rick, 2026-11-28: one-point differences wait for
/// double dummy), and narrowing reads it.
const HCP_MARGIN: i32 = 2;

/// Whether a text that stands with the rule's reading still describes
/// another agreement, and why: it names lengths but leaves out a suit the
/// call promised at least `MAIN_LENGTH` cards in (the fit-showing jump's
/// four clubs under Brill's "weak, 6+ hearts"), or it states a floor below
/// the one the call set, or a closed range whose top is above the call's,
/// by two HCP or more, or a card in a suit (their 2NT is weaker than ours). Only what the call
/// itself set counts (`ruled` beyond `before`): earlier calls' limits stay
/// in either reading.
#[allow(clippy::needless_range_loop)]
fn replaces(
    parsed: &meanings::Parsed,
    before: &SeatKnowledge,
    ruled: &SeatKnowledge,
) -> Option<String> {
    const SUIT: [&str; 4] = ["clubs", "diamonds", "hearts", "spades"];
    let names_lengths = parsed.len.iter().any(|r| r.is_some_and(|r| r.lo > 0));
    if names_lengths {
        for s in 0..4 {
            if parsed.len[s].is_none()
                && ruled.len[s].lo >= MAIN_LENGTH
                && ruled.len[s].lo > before.len[s].lo
            {
                return Some(format!(
                    "leaves out the {}+ {} it promised",
                    ruled.len[s].lo, SUIT[s]
                ));
            }
        }
    }
    let wider = |name: &str, said: Range, ours: Range, was: Range, max: i32, margin: i32| {
        if said.lo > 0 && said.lo + margin <= ours.lo && ours.lo > was.lo {
            return Some(format!("{name} from {}, ours from {}", said.lo, ours.lo));
        }
        if said.hi < max && said.hi >= ours.hi + margin && ours.hi < was.hi {
            return Some(format!("{name} to {}, ours to {}", said.hi, ours.hi));
        }
        None
    };
    if let Some(r) = parsed.hcp {
        if let Some(w) = wider("HCP", r, ruled.hcp, before.hcp, 37, HCP_MARGIN) {
            return Some(w);
        }
    }
    for s in 0..4 {
        if let Some(r) = parsed.len[s] {
            if let Some(w) = wider(SUIT[s], r, ruled.len[s], before.len[s], 13, 1) {
                return Some(w);
            }
        }
    }
    None
}

/// What `latest_wins` made of a text's conditions.
struct Merged {
    /// The caller's knowledge with the conditions that could be read.
    knowledge: SeatKnowledge,
    /// The conditions read, as written.
    shows: Vec<String>,
    /// What the caller had shown that a condition overrode.
    overridden: Vec<String>,
    /// The conditions that could not be read at all.
    ignored: Vec<String>,
}

/// Add a text's conditions to what the caller had shown. A condition that
/// stands with it is added. One that contradicts it **wins**: the earlier
/// constraints it contradicts (alone, each against the condition) are
/// dropped and the condition is added; every other earlier constraint
/// stays, and so does every other condition of the text.
///
/// Why the newer text: it is the opponents' own words about this very
/// call, while the earlier reading is either our rule's guess at an
/// earlier call or an earlier text. In the 2026 Brill Cup scan the new
/// text was consistent with the caller's hand on 156 of 256 rejected
/// texts (61%), the earlier reading it lost to on 62 of 259 (24%). The
/// old rule threw the whole text away on the first conflict.
/// A condition whose conflict no single earlier constraint explains
/// (several together) is ignored, as it was.
fn latest_wins(base: &SeatKnowledge, exprs: &[(String, Expr)]) -> Merged {
    let mut m = Merged {
        knowledge: base.clone(),
        shows: Vec::new(),
        overridden: Vec::new(),
        ignored: Vec::new(),
    };
    for (c, e) in exprs {
        if m.knowledge.add(e.clone()) {
            m.shows.push(c.clone());
            continue;
        }
        let valuation = m.knowledge.valuation;
        let clash: Vec<usize> = m
            .knowledge
            .constraints
            .iter()
            .enumerate()
            .filter(|(_, x)| {
                let mut t = SeatKnowledge::with_valuation(valuation);
                t.add((*x).clone()) && !t.add(e.clone())
            })
            .map(|(i, _)| i)
            .collect();
        let mut n = SeatKnowledge::with_valuation(valuation);
        for (i, x) in m.knowledge.constraints.iter().enumerate() {
            if !clash.contains(&i) {
                n.add(x.clone());
            }
        }
        for h in &m.knowledge.honour_constraints {
            n.add_honours(h.clone());
        }
        if !clash.is_empty() && n.add(e.clone()) {
            m.overridden.extend(
                clash
                    .iter()
                    .map(|&i| m.knowledge.constraints[i].to_string()),
            );
            m.knowledge = n;
            m.shows.push(c.clone());
        } else {
            m.ignored.push(c.clone());
        }
    }
    m
}

impl Engine {
    /// The table of announced names this engine reads with (the rule
    /// set's: `announced-names.toml`).
    pub fn announced_names(&self) -> &meanings::AnnouncedNames {
        &self.rules.announced
    }

    /// Does `entry`'s context hold for `call` by `caller` at `pos`?
    fn name_applies(
        &self,
        entry: &meanings::NameEntry,
        pos: &Position,
        caller: Direction,
        call: &Call,
    ) -> bool {
        let params = crate::eval::Params::default();
        let ctx = Ctx {
            pos,
            actor: caller,
            hand: None,
            params: &params,
            valuation: self.valuation[side(caller)],
            private: None,
        };
        let mut b = Bindings::default();
        if let Some(alts) = &entry.after {
            if !match_any(alts, &pos.calls, &ctx, &mut b) {
                return false;
            }
        }
        entry.calls.is_empty()
            || entry
                .calls
                .iter()
                .any(|spec| match_call(spec, call, &ctx, &mut b.clone()))
    }

    fn plan(&self, dealer: Direction, calls: &[Call], heard: &Meanings) -> Plan {
        let mut plan = Plan {
            calls: vec![None; calls.len()],
            ..Plan::default()
        };
        let names = &self.rules.announced;
        let mut pos = Position::new(dealer, Vulnerability::None, ScoringMethod::IMP);
        for (i, call) in calls.iter().enumerate() {
            let caller = pos.next_caller();
            if let Some(text) = heard.for_call(i, caller) {
                let name = names
                    .candidates(text)
                    .into_iter()
                    .find(|(e, _)| self.name_applies(e, &pos, caller, call))
                    .map(|(e, n)| (n.to_string(), e.set.clone()));
                if let Some((_, sets)) = &name {
                    let changes = &mut plan.changes[side(caller)];
                    for s in sets {
                        if !changes.contains(s) {
                            changes.push(s.clone());
                        }
                    }
                }
                plan.calls[i] = Some(Planned {
                    text: text.to_string(),
                    natural: false,
                    name,
                });
            } else if heard.supplied() && heard.hears(caller) && is_runout(calls, i) {
                plan.calls[i] = Some(Planned {
                    text: String::new(),
                    natural: true,
                    name: None,
                });
            }
            pos.calls.push(call.clone());
        }
        plan
    }

    /// This engine with `changes` made to each side's card, made once and
    /// kept. A change the card refuses (a field this vocabulary lacks) is
    /// left out, with a warning.
    fn variant(&self, changes: &[Vec<String>; 2]) -> (Arc<Engine>, Vec<String>) {
        let key = format!("{changes:?}");
        let mut warnings = Vec::new();
        let mut cards = self.cards.clone();
        for (s, list) in changes.iter().enumerate() {
            for change in list {
                if let Err(e) = cards[s].apply_change(change) {
                    warnings.push(format!("announced name: {e}"));
                }
            }
        }
        if let Some(v) = self.variants.lock().unwrap().get(&key) {
            return (v.clone(), warnings);
        }
        let modules = &self.rules.modules;
        let system = |s: usize| {
            if changes[s].is_empty() {
                self.systems[s].clone()
            } else {
                Arc::new(System::new_with_relay(
                    &cards[s],
                    modules,
                    &self.tuning[s],
                    &self.rules.relay,
                ))
            }
        };
        let v = Arc::new(Engine {
            systems: [system(0), system(1)],
            valuation: self.valuation,
            tuning: self.tuning.clone(),
            audience: self.audience,
            regulator: self.regulator,
            soft_meanings: self.soft_meanings,
            cards,
            rules: self.rules.clone(),
            variants: Mutex::new(crate::lru::LruMap::with_cap(VARIANT_LIMIT)),
            pool: self.pool.clone(),
            consistent: Mutex::new(LruMap::with_budget(variant_cap(), &self.budget)),
            interned: Mutex::new(LruMap::with_budget(variant_cap(), &self.budget)),
            next_serial: Default::default(),
            atoms: Mutex::new(LruMap::with_budget(variant_cap(), &self.budget)),
            shows_verdicts: Mutex::new(LruMap::with_budget(variant_cap(), &self.budget)),
            descriptiveness: Mutex::new(LruMap::with_budget(variant_cap() * 4, &self.budget)),
            cands: Mutex::new(LruMap::with_budget(variant_cap(), &self.budget)),
            // One budget for an engine and its variants.
            budget: self.budget.clone(),
        });
        self.variants.lock().unwrap().insert(key, v.clone());
        (v, warnings)
    }

    fn reader(
        &self,
        dealer: Direction,
        calls: &[Call],
        heard: &Meanings,
    ) -> (Reader<'_>, Plan, Vec<String>) {
        let plan = self.plan(dealer, calls, heard);
        if plan.changes.iter().all(Vec::is_empty) {
            return (Reader::Own(self), plan, Vec::new());
        }
        let (v, warnings) = self.variant(&plan.changes);
        (Reader::Variant(v), plan, warnings)
    }

    /// `advance`, then what the call's announcement adds: for a call no
    /// rule read, what the text says it shows; for one a rule read, the
    /// text narrows that reading, or replaces it when it describes another
    /// agreement (`replaces`).
    fn advance_heard(&self, pos: &mut Position, call: &Call, planned: Option<&Planned>) -> Step {
        // What the reading may need to go back to: every seat's knowledge
        // and the caller's side state before the call.
        let before = planned.map(|_| (pos.knowledge.clone(), pos.sides.clone()));
        if planned.is_some_and(|p| p.natural) {
            let step = self.advance_natural(pos, call);
            let at = pos.calls.len() - 1;
            push_heard(pos, at, "natural");
            return step;
        }
        let mut step = self.advance(pos, call);
        let Some(planned) = planned else {
            return step;
        };
        let mut heard = Heard {
            text: planned.text.clone(),
            ..Heard::default()
        };
        if let Some((name, sets)) = &planned.name {
            heard.name = Some(name.clone());
            heard.sets = sets.clone();
        }
        let parsed = meanings::parse(&planned.text, Some(call)).widened(self.soft_meanings);
        let caller = step.caller;
        let at = pos.calls.len() - 1;
        if step.rule.is_none() {
            // No rule read the call: what the text says is what it shows.
            let mut exprs = Vec::new();
            for c in parsed.conditions() {
                match condition(&c) {
                    Some(e) => exprs.push((c, e)),
                    None => step
                        .warnings
                        .push(format!("announced `{c}`: not a condition")),
                }
            }
            let merged = latest_wins(pos.knowledge(caller), &exprs);
            for c in &merged.ignored {
                step.warnings.push(format!(
                    "announced `{c}` contradicts what {caller:?} showed before"
                ));
            }
            if !merged.overridden.is_empty() {
                step.warnings.push(format!(
                    "announced {:?} overrides what {caller:?} showed before: {}",
                    planned.text,
                    merged.overridden.join(", ")
                ));
            }
            let k = merged.knowledge;
            heard.shows = merged.shows;
            if !heard.shows.is_empty() {
                pos.knowledge[caller.to_index()] = k.clone();
                step.knowledge = k;
                pos.apply_deck_hcp();
                // Read now: terms and fallbacks for a call no rule read
                // (`unread`) leave it alone (Rick, 2026-11-20).
                if let Some(u) = pos.unread.get_mut(at) {
                    *u = false;
                }
            }
            if parsed.artificial {
                heard.artificial = true;
                step.artificial = true;
                if let Some(a) = pos.artificial.get_mut(at) {
                    *a = true;
                }
            }
            if parsed.forcing != Forcing::None {
                heard.forcing = parsed.forcing;
                let st = &mut pos.sides[side(caller)];
                if force_rank(parsed.forcing) > force_rank(st.forcing) {
                    st.forcing = parsed.forcing;
                    st.forcing_by = Some(caller);
                }
            }
            if !parsed.is_empty() {
                heard.read = HeardRead::Unread;
                push_heard(pos, at, &parsed.summary());
                if step.announcement.is_empty() {
                    step.announcement = planned.text.clone();
                }
            }
        } else {
            let (knowledge0, sides0) = before.expect("kept when a text was planned");
            self.read_ruled(
                pos,
                &mut step,
                &mut heard,
                &parsed,
                &knowledge0[caller.to_index()],
                &knowledge0,
                &sides0,
                call,
                &planned.text,
                at,
            );
        }
        step.heard = Some(heard);
        step
    }

    /// A rule read the call and the opponents announced a text for it.
    /// The text narrows the rule's reading where it describes the same
    /// agreement; where it describes another (`replaces`), the caller's
    /// reading is what it showed before the call plus what the text says,
    /// with the text's flags; where the text contradicts something the
    /// caller showed before, the text wins that part (`latest_wins`) and
    /// the rest of both stands. Only a text none of whose conditions can
    /// be read leaves the rule's reading as it was.
    #[allow(clippy::too_many_arguments)]
    fn read_ruled(
        &self,
        pos: &mut Position,
        step: &mut Step,
        heard: &mut Heard,
        parsed: &meanings::Parsed,
        k_before: &SeatKnowledge,
        knowledge0: &[SeatKnowledge; 4],
        sides0: &[SideState; 2],
        call: &Call,
        text: &str,
        at: usize,
    ) {
        let caller = step.caller;
        let conds = parsed.conditions();
        let exprs: Vec<(String, Expr)> = conds
            .iter()
            .filter_map(|c| match condition(c) {
                Some(e) => Some((c.clone(), e)),
                None => {
                    step.warnings
                        .push(format!("announced `{c}`: not a condition"));
                    None
                }
            })
            .collect();
        let ruled = pos.knowledge(caller).clone();
        // Narrowing first: every part must stand with the rule's reading.
        let mut k = ruled.clone();
        let mut narrowed = Vec::new();
        let mut contradicts = false;
        for (c, e) in &exprs {
            let mut t = k.clone();
            if !t.add(e.clone()) {
                contradicts = true;
                break;
            }
            if bounds(&t) != bounds(&k) {
                k = t;
                narrowed.push(c.clone());
            }
        }
        let why = if contradicts {
            Some("contradicts".to_string())
        } else {
            replaces(parsed, k_before, &ruled)
        };
        if let Some(why) = why {
            // Their agreement, not ours: what the caller showed before the
            // call, plus the text.
            let merged = latest_wins(k_before, &exprs);
            let (r, shows) = (merged.knowledge.clone(), merged.shows.clone());
            let stands = exprs.is_empty() || !shows.is_empty();
            for c in &merged.ignored {
                step.warnings.push(format!(
                    "announced `{c}` contradicts what {caller:?} showed before: ignored"
                ));
            }
            if !merged.overridden.is_empty() {
                step.warnings.push(format!(
                    "announced {text:?} overrides what {caller:?} showed before: {}",
                    merged.overridden.join(", ")
                ));
            }
            if stands {
                heard.read = HeardRead::Replaced;
                step.warnings.push(format!(
                    "announced {text:?} replaces our reading of {call} ({why})"
                ));
                let s = side(caller);
                // A text that says nothing about natural, artificial or
                // forcing leaves our rule's flags and side state as they
                // were; only the ranges are replaced (Rick, 2026-12-23).
                let silent = !parsed.artificial
                    && parsed.forcing == Forcing::None
                    && !text
                        .to_lowercase()
                        .split(|c: char| !c.is_alphabetic())
                        .any(|w| matches!(w, "natural" | "nat"));
                pos.knowledge = knowledge0.clone();
                pos.knowledge[caller.to_index()] = r.clone();
                pos.apply_deck_hcp();
                step.knowledge = pos.knowledge(caller).clone();
                if !silent {
                    pos.sides[s] = sides0[s].clone();
                }
                // The other side's state keeps what the call did to it
                // (an opponent acted).
                if !silent {
                    step.artificial = parsed.artificial;
                    if let Some(a) = pos.artificial.get_mut(at) {
                        *a = parsed.artificial;
                    }
                    // Our rule's alert and ask went with its reading.
                    if let Some(a) = pos.alerted.get_mut(at) {
                        *a = parsed.artificial;
                    }
                    heard.artificial = parsed.artificial;
                }
                if parsed.forcing != Forcing::None {
                    heard.forcing = parsed.forcing;
                    let st = &mut pos.sides[s];
                    if force_rank(parsed.forcing) > force_rank(st.forcing) {
                        st.forcing = parsed.forcing;
                        st.forcing_by = Some(caller);
                    }
                }
                push_heard(pos, at, &format!("replaced: {}", parsed.summary()));
                heard.shows = shows;
                return;
            }
            heard.read = HeardRead::Contradicts;
            step.warnings.push(format!(
                "announced {text:?} contradicts our reading of {call} and what {caller:?} showed before: text ignored"
            ));
            return;
        }
        // The text stands with our reading but calls the call artificial
        // where our rule reads it as natural (BEN's "Cue bid ...;
        // Artificial" over our "game in the heart fit"): the reading
        // stays, and the call is marked not natural
        // (`Position::last_artificial`).
        if parsed.artificial && !pos.artificial.get(at).copied().unwrap_or(false) {
            heard.artificial = true;
            pos.alerted.resize(at + 1, false);
            pos.alerted[at] = true;
            push_heard(pos, at, "artificial");
        }
        if !narrowed.is_empty() {
            heard.read = HeardRead::Narrowed;
            push_heard(pos, at, &narrowed.join(", "));
            pos.knowledge[caller.to_index()] = k.clone();
            step.knowledge = k;
            pos.apply_deck_hcp();
            heard.shows = narrowed;
        } else if !conds.is_empty() {
            heard.read = HeardRead::Agrees;
        }
    }

    fn interpret_planned(
        &self,
        dealer: Direction,
        vul: Vulnerability,
        scoring: ScoringMethod,
        calls: &[Call],
        plan: &Plan,
    ) -> Interpretation {
        let mut pos = self.start(dealer, vul, scoring);
        let steps = calls
            .iter()
            .enumerate()
            .map(|(i, c)| {
                self.advance_heard(&mut pos, c, plan.calls.get(i).and_then(Option::as_ref))
            })
            .collect();
        Interpretation {
            steps,
            position: pos,
        }
    }

    /// `interpret`, with the opponents' announced meanings: a convention
    /// name the pack's table knows switches that field on in their card
    /// (their calls, all of them, are then read by our module for it),
    /// and a call no rule reads shows what its text says (lengths, HCP,
    /// balanced; artificial and forcing). Entries `heard` may not read
    /// (the listener's own and partner's) are ignored. A card change the
    /// card refuses is reported in the first step's warnings.
    pub fn interpret_with(
        &self,
        dealer: Direction,
        vul: Vulnerability,
        scoring: ScoringMethod,
        calls: &[Call],
        heard: &Meanings,
    ) -> Interpretation {
        if !heard.supplied() {
            return self.interpret(dealer, vul, scoring, calls);
        }
        let (reader, plan, warnings) = self.reader(dealer, calls, heard);
        let mut i = reader.interpret_planned(dealer, vul, scoring, calls, &plan);
        if let Some(first) = i.steps.first_mut() {
            first.warnings.extend(warnings);
        }
        i
    }

    /// `bid`, having heard the opponents' announced meanings (`texts`,
    /// aligned with `calls`; `""` where nothing was said): read as
    /// `interpret_with` reads them for the seat to call. Partner's entries
    /// are never read, whatever they hold.
    pub fn bid_with(
        &self,
        hand: &Hand,
        dealer: Direction,
        vul: Vulnerability,
        scoring: ScoringMethod,
        calls: &[Call],
        texts: &[String],
    ) -> Decision {
        let seat = Position::new(dealer, vul, scoring).caller(calls.len());
        let heard = Meanings::heard_by(seat, texts.to_vec());
        if !heard.supplied() {
            return self.bid(hand, dealer, vul, scoring, calls);
        }
        let (reader, plan, mut warnings) = self.reader(dealer, calls, &heard);
        let auction = reader.interpret_planned(dealer, vul, scoring, calls, &plan);
        let c = reader.choose(&auction.position, hand);
        warnings.extend(c.warnings);
        Decision {
            call: c.call,
            explanation: c.explanation,
            alert: c.alert,
            rule: c.rule,
            candidates: c.candidates,
            auction,
            warnings,
            compete: c.compete,
            closeness: c.closeness,
        }
    }

    /// `review` with the opponents' announced meanings, read as
    /// `interpret_with` reads them.
    pub fn review_with(
        &self,
        dealer: Direction,
        vul: Vulnerability,
        scoring: ScoringMethod,
        calls: &[Call],
        hands: &[Option<Hand>; 4],
        heard: &Meanings,
    ) -> Vec<crate::ReviewRow> {
        let (reader, plan, _) = self.reader(dealer, calls, heard);
        reader.review_by(
            dealer,
            vul,
            scoring,
            calls,
            hands,
            &mut |e, pos, i, call| {
                e.advance_heard(pos, call, plan.calls.get(i).and_then(Option::as_ref))
            },
        )
    }

    /// The rules that can make the next call after `calls` (`rules_at`),
    /// with the opponents' announced meanings read as `interpret_with`
    /// reads them.
    pub fn rules_at_with(
        &self,
        dealer: Direction,
        vul: Vulnerability,
        scoring: ScoringMethod,
        calls: &[Call],
        heard: &Meanings,
        all: bool,
    ) -> RuleListing {
        let (reader, plan, _) = self.reader(dealer, calls, heard);
        let i = reader.interpret_planned(dealer, vul, scoring, calls, &plan);
        reader.rules_at(&i.position, all)
    }
}
