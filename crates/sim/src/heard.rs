//! The opponents' announced texts: how the engine read each one, and,
//! on request, conditioning a seat on its own side's explanations.
//!
//! The engine (`Engine::review_with`, rbb-engine `engine/heard.rs`) reads
//! a text for a call one of our rules reads in one of four ways: it agrees
//! with our reading, narrows it, replaces it (another agreement: what the
//! seat showed before plus the text), or, when the text cannot stand with
//! what the seat showed before either, is **ignored** and our reading is
//! kept. That last case leaves the seat conditioned on our card's reading
//! of their calls, which their hand need not meet. It is counted here and
//! flagged per call; `TheirExplanations::Ignored` conditions such a seat
//! on its explanations instead (their system is what they hold).
//!
//! `TheirExplanations::Calls` replaces our reading call by call: the
//! seat's constraints are rebuilt from the review's per-call readings
//! (`by_calls`), each call with a text that says something read by its
//! text alone, every other call (an unexplained pass) by ours.

use bridge_types::{Call, Direction};
use rbb_engine::meanings::{self, Parsed};
use rbb_engine::{HeardRead, ReviewRow, SeatKnowledge};
use serde::Serialize;

use crate::script::SeatInfo;

/// How far the simulator widens the HCP and suit-length bounds an
/// opponent's explanation states before dealing (Rick, 2026-12-07): a
/// named profile per opponent (`ben`, `brill`, ...) from a table read at
/// run time (`probes/their-tolerance.json`, docs/SIM.md). Only the
/// conditions that come from an opponent's text are widened; our
/// partnership's readings and our reading of their unexplained calls never.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tolerance {
    pub profile: String,
    /// HCP added below a stated floor and above a stated top.
    pub hcp: i32,
    /// Cards added below and above each stated suit-length bound.
    pub length: i32,
}

impl Tolerance {
    /// The profile `name` from the tolerance table (JSON: `{"profiles":
    /// {"ben": {"hcp": 2, "length": 1}, ...}}`).
    pub fn load(path: &std::path::Path, name: &str) -> Result<Tolerance, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let v: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let profiles = v
            .get("profiles")
            .and_then(|x| x.as_object())
            .ok_or_else(|| format!("{}: no `profiles`", path.display()))?;
        let p = profiles.get(name).ok_or_else(|| {
            let known: Vec<&str> = profiles.keys().map(String::as_str).collect();
            format!(
                "no tolerance profile {name:?} in {} (known: {})",
                path.display(),
                known.join(", ")
            )
        })?;
        let int = |k: &str| -> Result<i32, String> {
            p.get(k)
                .and_then(|x| x.as_i64())
                .filter(|&n| (0..=13).contains(&n))
                .map(|n| n as i32)
                .ok_or_else(|| format!("tolerance profile {name:?}: `{k}`, a whole number 0-13"))
        };
        Ok(Tolerance {
            profile: name.to_string(),
            hcp: int("hcp")?,
            length: int("length")?,
        })
    }

    /// The text's reading with each stated HCP and suit-length bound moved
    /// out by the tolerance (an open end stays open; HCP within 0-37,
    /// lengths within 0-13). Total points, balance and the flags stay.
    pub fn widen(&self, p: &Parsed) -> Parsed {
        let out = |r: rbb_engine::Range, by: i32, max: i32| rbb_engine::Range {
            lo: if r.lo > 0 { (r.lo - by).max(0) } else { r.lo },
            hi: if r.hi < max {
                (r.hi + by).min(max)
            } else {
                r.hi
            },
        };
        let mut w = p.clone();
        w.hcp = p.hcp.map(|r| out(r, self.hcp, 37));
        for s in 0..4 {
            w.len[s] = p.len[s].map(|r| out(r, self.length, 13));
        }
        w
    }
}

/// When a seat is conditioned on its own explanations instead of our
/// reading of its calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TheirExplanations {
    /// Never: the engine's knowledge as it stands (the default).
    #[default]
    Off,
    /// A seat with a text the engine ignored (it contradicts our reading
    /// and what the seat showed before).
    Ignored,
    /// Every opponent with a text that says something: its texts alone.
    All,
    /// Every opponent with a text that says something, call by call: a
    /// call with a text that says something reads as the text, every
    /// other call as our reading of it (`by_calls`).
    Calls,
}

impl TheirExplanations {
    pub fn parse(s: &str) -> Result<TheirExplanations, String> {
        match s {
            "off" => Ok(TheirExplanations::Off),
            "ignored" => Ok(TheirExplanations::Ignored),
            "all" => Ok(TheirExplanations::All),
            "calls" => Ok(TheirExplanations::Calls),
            _ => Err(format!(
                "their explanations: off, ignored, all or calls, not {s:?}"
            )),
        }
    }
}

/// One announced text of the opponents and how it was read.
#[derive(Debug, Clone, Serialize)]
pub struct HeardCall {
    /// 0-based, from the dealer's first call.
    pub index: usize,
    pub seat: String,
    pub call: String,
    pub text: String,
    /// agrees (says nothing ours does not, and its HCP and lengths are
    /// ours), wider (says nothing ours does not, but its HCP or a length
    /// it names admits hands ours excludes), narrowed, replaced, ignored
    /// (contradicts our reading and what the seat showed before: our
    /// reading kept), unread (no rule read the call: the text is what it
    /// shows), unparsed (the text says nothing the parser reads).
    pub read: &'static str,
    /// What the text says, as conditions.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub says: Vec<String>,
    /// With a tolerance: what the simulator deals for the text, its
    /// bounds widened (`Tolerance::widen`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tolerated: Vec<String>,
    #[serde(skip)]
    parsed: Parsed,
    /// The reading the simulator deals: `parsed`, widened by a tolerance.
    #[serde(skip)]
    dealt: Parsed,
    #[serde(skip)]
    dealt_says: Vec<String>,
}

/// How the engine read the opponents' announced texts at a position.
#[derive(Debug, Clone, Default, Serialize)]
pub struct HeardReport {
    /// Texts the engine ignored: our reading of the call stands against
    /// their explanation.
    pub ignored: usize,
    pub replaced: usize,
    pub narrowed: usize,
    /// Texts that say nothing our reading does not, with the same HCP
    /// and lengths where they name them.
    pub agrees: usize,
    /// Texts that say nothing our reading does not, but whose HCP or a
    /// length they name is wider than ours (a point under our floor: the
    /// engine replaces our reading only from two).
    pub wider: usize,
    pub unread: usize,
    pub unparsed: usize,
    pub calls: Vec<HeardCall>,
    /// Seats conditioned on their own explanations instead of the
    /// engine's knowledge (`TheirExplanations`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub theirs: Vec<String>,
    /// `Calls` only: the clauses left out of a seat's rebuilt reading
    /// because they contradict what it held by then (`index:clause`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dropped: Vec<String>,
    /// The tolerance applied to the texts of the seats in `theirs`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tolerance: Option<Tolerance>,
    #[serde(skip)]
    tol: Option<Tolerance>,
    /// Each seat read call by call with its texts in place of our reading
    /// of those calls (`by_calls`), and the clauses that did not fit.
    #[serde(skip)]
    by_calls: [Option<(SeatInfo, Vec<String>)>; 4],
}

impl HeardCall {
    fn new(
        index: usize,
        seat: String,
        call: String,
        text: String,
        read: &'static str,
        parsed: Parsed,
        tol: Option<&Tolerance>,
    ) -> HeardCall {
        let says = parsed.conditions();
        let dealt = tol.map_or_else(|| parsed.clone(), |t| t.widen(&parsed));
        let dealt_says = dealt.conditions();
        HeardCall {
            index,
            seat,
            call,
            text,
            read,
            tolerated: match tol {
                Some(_) if dealt_says != says => dealt_says.clone(),
                _ => Vec::new(),
            },
            says,
            parsed,
            dealt,
            dealt_says,
        }
    }
}

fn read_name(r: HeardRead) -> &'static str {
    match r {
        HeardRead::Nothing => "unparsed",
        HeardRead::Unread => "unread",
        HeardRead::Narrowed => "narrowed",
        HeardRead::Agrees => "agrees",
        HeardRead::Contradicts => "ignored",
        HeardRead::Replaced => "replaced",
    }
}

/// Whether a text that agrees with our reading of a call is wider than
/// it: for the HCP and each suit length the text names, the text's range
/// (within what the seat showed before the call) reaches past ours after
/// it. Total points are not compared (ours are in quarters, by kind).
fn wider(p: &Parsed, before: &SeatKnowledge, ours: &SeatKnowledge) -> bool {
    let past = |said: rbb_engine::Range, was: rbb_engine::Range, now: rbb_engine::Range| {
        let t = said.intersect(was);
        t.lo < now.lo || t.hi > now.hi
    };
    p.hcp.is_some_and(|r| past(r, before.hcp, ours.hcp))
        || (0..4).any(|s| p.len[s].is_some_and(|r| past(r, before.len[s], ours.len[s])))
}

impl HeardReport {
    pub fn from_rows(rows: &[ReviewRow]) -> HeardReport {
        HeardReport::from_rows_with(rows, None)
    }

    /// `from_rows`, the texts dealt widened by `tol` when a seat is
    /// conditioned on them (`apply_their_explanations`).
    pub fn from_rows_with(rows: &[ReviewRow], tol: Option<&Tolerance>) -> HeardReport {
        let mut r = HeardReport {
            tol: tol.cloned(),
            ..Default::default()
        };
        for (i, row) in rows.iter().enumerate() {
            let Some(h) = &row.step.heard else { continue };
            let call: &Call = &row.step.call;
            let parsed = meanings::parse(&h.text, Some(call));
            let mut read = read_name(h.read);
            match h.read {
                HeardRead::Nothing => r.unparsed += 1,
                HeardRead::Unread => r.unread += 1,
                HeardRead::Narrowed => r.narrowed += 1,
                HeardRead::Agrees => {
                    let x = row.step.caller.to_index();
                    let ours = &row.seats[x];
                    let before = match i {
                        0 => SeatKnowledge::with_valuation(ours.valuation),
                        _ => rows[i - 1].seats[x].clone(),
                    };
                    if wider(&parsed, &before, ours) {
                        r.wider += 1;
                        read = "wider";
                    } else {
                        r.agrees += 1;
                    }
                }
                HeardRead::Contradicts => r.ignored += 1,
                HeardRead::Replaced => r.replaced += 1,
            }
            r.calls.push(HeardCall::new(
                row.index,
                row.step.caller.to_char().to_string(),
                crate::call_text(call),
                h.text.clone(),
                read,
                parsed,
                tol,
            ));
        }
        for seat in crate::SEATS {
            let x = seat.to_index();
            let tag = seat.to_char().to_string();
            if r.calls.iter().any(|c| c.seat == tag && !c.says.is_empty()) {
                r.by_calls[x] = Some(by_calls(rows, &r.calls, seat));
            }
        }
        r
    }
}

/// A seat read call by call, with its explanations in place of our
/// reading of the calls they explain: the review's knowledge is
/// cumulative, so each row's new constraints for the seat are put down to
/// that row's call (a later call that converts an earlier one rebuilds the
/// list: a constraint kept keeps its call), then the seat is read again
/// from nothing, each of its calls with a text that says something by the
/// text's conditions, every other call by the constraints put down to it.
/// The texts go first, so where a text contradicts our reading of another
/// of the seat's calls, the text stands; a clause that contradicts what the
/// seat holds by then is left out and returned. The deck's caps from the other seats are not applied (the
/// ranges are a pre-filter; the real hand always meets them).
fn by_calls(rows: &[ReviewRow], texts: &[HeardCall], seat: Direction) -> (SeatInfo, Vec<String>) {
    let x = seat.to_index();
    let tag = seat.to_char().to_string();
    let mut attr = Vec::new();
    let mut prev: &[_] = &[];
    for row in rows {
        let cur = &row.seats[x].constraints[..];
        if cur.len() >= prev.len() && cur[..prev.len()] == *prev {
            attr.extend(cur[prev.len()..].iter().map(|e| (row.index, e.clone())));
        } else {
            attr = cur
                .iter()
                .map(|e| {
                    let at = attr
                        .iter()
                        .find(|(_, a)| a == e)
                        .map_or(row.index, |(i, _)| *i);
                    (at, e.clone())
                })
                .collect();
        }
        prev = cur;
    }
    let valuation = rows
        .last()
        .map(|r| r.seats[x].valuation)
        .unwrap_or_default();
    let mut k = SeatKnowledge::with_valuation(valuation);
    let mut dropped = Vec::new();
    let text_of = |i: usize| {
        texts
            .iter()
            .find(|c| c.index == i && c.seat == tag && !c.says.is_empty())
    };
    // Their texts first: where one contradicts our reading of another of
    // their calls (a passed hand's 12-16 HCP double), their word stands.
    for row in rows {
        for line in text_of(row.index).map_or(&[][..], |c| &c.dealt_says[..]) {
            if !rbb_engine::heard_condition(line).is_some_and(|e| k.add(e)) {
                dropped.push(format!("{}:{line}", row.index));
            }
        }
    }
    for row in rows.iter().filter(|r| text_of(r.index).is_none()) {
        for (_, e) in attr.iter().filter(|(i, _)| *i == row.index) {
            if !k.add(e.clone()) {
                dropped.push(format!("{}:{e}", row.index));
            }
        }
    }
    (SeatInfo::from(&k), dropped)
}

/// What a seat's explanations say together: the ranges they give
/// (intersected) and each of their conditions as a `shown` line (as
/// dealt: widened by the report's tolerance, if any).
fn from_texts(calls: &[&HeardCall]) -> SeatInfo {
    let mut k = SeatInfo {
        hcp: (0, 37),
        len: [(0, 13); 4],
        balanced: None,
        shown: Vec::new(),
        src: Vec::new(),
    };
    let meet = |a: (i32, i32), lo: i32, hi: i32| (a.0.max(lo), a.1.min(hi));
    for c in calls {
        let p = &c.dealt;
        if let Some(r) = p.hcp {
            k.hcp = meet(k.hcp, r.lo, r.hi);
        }
        for s in 0..4 {
            if let Some(r) = p.len[s] {
                k.len[s] = meet(k.len[s], r.lo, r.hi);
            }
        }
        if p.balanced.is_some() {
            k.balanced = p.balanced;
        }
        for line in &c.dealt_says {
            if !k.shown.contains(line) {
                k.shown.push(line.clone());
            }
        }
    }
    k
}

/// Condition each opponent `mode` picks on its own explanations, in place
/// of `know`'s reading of its calls; the seats changed are recorded in
/// `report.theirs`. Our side is never touched (partner's announcements
/// are not ours to hear).
pub fn apply_their_explanations(
    know: &mut [SeatInfo; 4],
    report: &mut HeardReport,
    our_seat: Direction,
    mode: TheirExplanations,
) {
    if mode == TheirExplanations::Off {
        return;
    }
    for seat in crate::SEATS {
        if seat == our_seat || seat == our_seat.partner() {
            continue;
        }
        let tag = seat.to_char().to_string();
        let calls: Vec<&HeardCall> = report.calls.iter().filter(|c| c.seat == tag).collect();
        let pick = match mode {
            TheirExplanations::Off => false,
            TheirExplanations::Ignored => calls.iter().any(|c| c.read == "ignored"),
            TheirExplanations::All | TheirExplanations::Calls => {
                calls.iter().any(|c| !c.says.is_empty())
            }
        };
        if !pick {
            continue;
        }
        if mode == TheirExplanations::Calls {
            let Some((k, dropped)) = report.by_calls[seat.to_index()].clone() else {
                continue;
            };
            know[seat.to_index()] = k;
            report.dropped.extend(dropped);
        } else {
            know[seat.to_index()] = from_texts(&calls);
        }
        report.theirs.push(tag);
    }
    if !report.theirs.is_empty() {
        report.tolerance = report.tol.clone();
    }
}

#[cfg(test)]
impl HeardReport {
    /// One call's report, for tests.
    pub(crate) fn test_one(
        index: usize,
        seat: char,
        call: &str,
        text: &str,
        read: &'static str,
    ) -> HeardReport {
        HeardReport::test_one_with(index, seat, call, text, read, None)
    }

    pub(crate) fn test_one_with(
        index: usize,
        seat: char,
        call: &str,
        text: &str,
        read: &'static str,
        tol: Option<&Tolerance>,
    ) -> HeardReport {
        let c = Call::from_pbn(call).unwrap();
        let parsed = meanings::parse(text, Some(&c));
        HeardReport {
            ignored: (read == "ignored") as usize,
            calls: vec![HeardCall::new(
                index,
                seat.to_string(),
                call.to_string(),
                text.to_string(),
                read,
                parsed,
                tol,
            )],
            tol: tol.cloned(),
            ..Default::default()
        }
    }
}
