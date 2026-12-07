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

use bridge_types::{Call, Direction};
use rbb_engine::meanings::{self, Parsed};
use rbb_engine::{HeardRead, ReviewRow};
use serde::Serialize;

use crate::script::SeatInfo;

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
    /// Every opponent with a text that says something.
    All,
}

impl TheirExplanations {
    pub fn parse(s: &str) -> Result<TheirExplanations, String> {
        match s {
            "off" => Ok(TheirExplanations::Off),
            "ignored" => Ok(TheirExplanations::Ignored),
            "all" => Ok(TheirExplanations::All),
            _ => Err(format!(
                "their explanations: off, ignored or all, not {s:?}"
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
    /// agrees, narrowed, replaced, ignored (contradicts our reading and
    /// what the seat showed before: our reading kept), unread (no rule
    /// read the call: the text is what it shows), unparsed (the text says
    /// nothing the parser reads).
    pub read: &'static str,
    /// What the text says, as conditions.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub says: Vec<String>,
    #[serde(skip)]
    parsed: Parsed,
}

/// How the engine read the opponents' announced texts at a position.
#[derive(Debug, Clone, Default, Serialize)]
pub struct HeardReport {
    /// Texts the engine ignored: our reading of the call stands against
    /// their explanation.
    pub ignored: usize,
    pub replaced: usize,
    pub narrowed: usize,
    pub agrees: usize,
    pub unread: usize,
    pub unparsed: usize,
    pub calls: Vec<HeardCall>,
    /// Seats conditioned on their own explanations instead of the
    /// engine's knowledge (`TheirExplanations`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub theirs: Vec<String>,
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

impl HeardReport {
    pub fn from_rows(rows: &[ReviewRow]) -> HeardReport {
        let mut r = HeardReport::default();
        for row in rows {
            let Some(h) = &row.step.heard else { continue };
            let call: &Call = &row.step.call;
            let parsed = meanings::parse(&h.text, Some(call));
            match h.read {
                HeardRead::Nothing => r.unparsed += 1,
                HeardRead::Unread => r.unread += 1,
                HeardRead::Narrowed => r.narrowed += 1,
                HeardRead::Agrees => r.agrees += 1,
                HeardRead::Contradicts => r.ignored += 1,
                HeardRead::Replaced => r.replaced += 1,
            }
            r.calls.push(HeardCall {
                index: row.index,
                seat: row.step.caller.to_char().to_string(),
                call: crate::call_text(call),
                text: h.text.clone(),
                read: read_name(h.read),
                says: parsed.conditions(),
                parsed,
            });
        }
        r
    }
}

/// What a seat's explanations say together: the ranges they give
/// (intersected) and each of their conditions as a `shown` line.
fn from_texts(calls: &[&HeardCall]) -> SeatInfo {
    let mut k = SeatInfo {
        hcp: (0, 37),
        len: [(0, 13); 4],
        balanced: None,
        shown: Vec::new(),
    };
    let meet = |a: (i32, i32), lo: i32, hi: i32| (a.0.max(lo), a.1.min(hi));
    for c in calls {
        let p = &c.parsed;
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
        for line in &c.says {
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
            TheirExplanations::All => calls.iter().any(|c| !c.says.is_empty()),
        };
        if pick {
            know[seat.to_index()] = from_texts(&calls);
            report.theirs.push(tag);
        }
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
        let c = Call::from_pbn(call).unwrap();
        let parsed = meanings::parse(text, Some(&c));
        HeardReport {
            ignored: (read == "ignored") as usize,
            calls: vec![HeardCall {
                index,
                seat: seat.to_string(),
                call: call.to_string(),
                text: text.to_string(),
                read,
                says: parsed.conditions(),
                parsed,
            }],
            ..Default::default()
        }
    }
}
