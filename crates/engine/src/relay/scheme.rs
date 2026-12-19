//! A relay answer scheme: the teller's answer function as data.
//!
//! A pack ships it as `conventions/**/<name>.scheme.toml` (rule language
//! 11, docs/CONTRACT.md "Relay answers"); the engine reads it into a
//! [`Scheme`], and the generic walker (`walk.rs`) answers from it. Nothing
//! in the engine names a convention: the convention a scheme belongs to,
//! its stage words and its group kinds are all the file's.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, OnceLock, RwLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::list::AnswerList;
use crate::honours::card_bit;
use crate::knowledge::Range;

/// The ranks a scheme names, in card-bit order.
const RANKS: [&str; 4] = ["A", "K", "Q", "J"];

fn rank_index(s: &str) -> Result<usize, String> {
    RANKS
        .iter()
        .position(|r| *r == s)
        .ok_or_else(|| format!("`{s}` is not a rank (A, K, Q or J)"))
}

// ---------------------------------------------------------------------
// The file, as written (schema 1).

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Doc {
    schema: u32,
    convention: String,
    cap: String,
    count: CountDoc,
    scan: ScanDoc,
    #[serde(rename = "group")]
    groups: Vec<GroupDoc>,
    flow: FlowDoc,
    #[serde(rename = "stage")]
    stages: Vec<StageDoc>,
    #[serde(default)]
    stepover: StepoverDoc,
    #[serde(default)]
    variants: BTreeMap<String, VariantDoc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CountDoc {
    weight: BTreeMap<String, i32>,
    #[serde(default)]
    not_in_singleton: Vec<String>,
    lump: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ScanDoc {
    order: ScanOrder,
    long_min: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ScanOrder {
    LengthThenRank,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SuitsDoc {
    Long,
    Singletons,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum LeaveOut {
    #[default]
    None,
    Last,
    FirstShortest,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum TallyDoc {
    #[default]
    None,
    Count,
    CountUnlessAll,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum TestDoc {
    Has(String),
    OneOf(Vec<String>),
    Any(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct GroupDoc {
    kind: String,
    suits: SuitsDoc,
    #[serde(default)]
    leave_out: LeaveOut,
    #[serde(default)]
    one_item: bool,
    test: TestDoc,
    #[serde(default)]
    tally: TallyDoc,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    when_tallied: Option<String>,
    #[serde(default)]
    own_ask: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FlowDoc {
    count: String,
    walk: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum AnswerDoc {
    Count,
    Walk,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum EnterIf {
    #[default]
    Always,
    CountOpenWithinLump,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum FirstStep {
    #[default]
    None,
    LumpTop,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageDoc {
    word: String,
    on: String,
    answer: AnswerDoc,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    floor_from: Option<i32>,
    #[serde(default)]
    enter_if: EnterIf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    start: Option<String>,
    #[serde(default)]
    first_step: FirstStep,
    #[serde(default = "yes")]
    zero_like_one: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StepoverDoc {
    #[serde(default)]
    calls: Vec<String>,
    #[serde(default)]
    long_games: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct VariantDoc {
    field: String,
    a: Value,
    b: Value,
}

// ---------------------------------------------------------------------
// The scheme, compiled.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Suits {
    Long,
    Singletons,
}

#[derive(Debug, Clone, PartialEq)]
enum Test {
    Has(usize),
    OneOf(Vec<usize>),
    Any(usize),
}

#[derive(Debug, Clone, PartialEq)]
struct Group {
    kind: String,
    suits: Suits,
    leave_out: LeaveOut,
    one_item: bool,
    test: Test,
    tally: TallyDoc,
    when_tallied: Option<usize>,
    own_ask: bool,
}

/// What a stage answers: the control count, or a walk through the items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Count,
    Walk,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct StageDef {
    pub(super) word: String,
    pub(super) on: String,
    pub(super) answer: Answer,
    pub(super) floor_from: i32,
    pub(super) enter_if: EnterIf,
    pub(super) start: Option<usize>,
    pub(super) first_step: FirstStep,
    pub(super) zero_like_one: bool,
}

/// An item of the walk: a group, and the suits it covers (a bit a suit,
/// C = bit 0 .. S = bit 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    pub group: u8,
    pub suits: u8,
}

/// A relay answer scheme.
#[derive(Debug, Clone)]
pub struct Scheme {
    doc: Doc,
    pub convention: String,
    cap_index: i32,
    weight: [i32; 4],
    not_in_single: [bool; 4],
    lump: i32,
    long_min: u8,
    groups: Vec<Group>,
    stages: Vec<StageDef>,
    count_stage: usize,
    flow_count: String,
    flow_walk: String,
    step_calls: Vec<(u8, u8)>,
    long_games: bool,
}

impl PartialEq for Scheme {
    fn eq(&self, o: &Scheme) -> bool {
        self.doc == o.doc
    }
}

fn ident(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// A bid as the scheme writes it (`7C`, `3N`): its number, level-major C D
/// H S N from 0 (1C = 0, 7C = 30), with the level and strain rank.
fn bid_of(s: &str) -> Result<(u8, u8), String> {
    let b = s.as_bytes();
    let (Some(&l), Some(&r), 2) = (b.first(), b.get(1), b.len()) else {
        return Err(format!("`{s}` is not a bid (like 7C or 3N)"));
    };
    let level = (l as char).to_digit(10).filter(|n| (1..=7).contains(n));
    let rank = "CDHSN".find(r as char);
    match (level, rank) {
        (Some(l), Some(r)) => Ok((l as u8, r as u8)),
        _ => Err(format!("`{s}` is not a bid (like 7C or 3N)")),
    }
}

impl Scheme {
    /// Read a scheme from the text of its TOML file. `file` is for the
    /// messages.
    pub fn from_toml(text: &str, file: &str) -> Result<Scheme, String> {
        let v: Value = toml::from_str(text).map_err(|e| format!("{file}: {e}"))?;
        Scheme::from_json(v, file)
    }

    /// Read a scheme from its JSON form (the pack snapshot's).
    pub fn from_json(v: Value, file: &str) -> Result<Scheme, String> {
        let doc: Doc = serde_json::from_value(v).map_err(|e| format!("{file}: {e}"))?;
        Scheme::build(doc).map_err(|e| format!("{file}: {e}"))
    }

    fn build(doc: Doc) -> Result<Scheme, String> {
        if doc.schema != 1 {
            return Err(format!("schema {} is not read (schema 1)", doc.schema));
        }
        if doc.convention.trim().is_empty() {
            return Err("`convention` is empty".into());
        }
        let cap = bid_of(&doc.cap).map_err(|e| format!("cap: {e}"))?;
        let cap_index = (cap.0 as i32 - 1) * 5 + cap.1 as i32;
        let mut weight = [0; 4];
        for (r, w) in &doc.count.weight {
            weight[rank_index(r).map_err(|e| format!("count.weight: {e}"))?] = *w;
        }
        let mut not_in_single = [false; 4];
        for r in &doc.count.not_in_singleton {
            not_in_single[rank_index(r).map_err(|e| format!("count.not_in_singleton: {e}"))?] =
                true;
        }
        if doc.count.lump < 0 {
            return Err("count.lump is negative".into());
        }
        if doc.scan.long_min < 1 {
            return Err("scan.long_min must be 1 or more".into());
        }
        if doc.groups.is_empty() {
            return Err("no [[group]]".into());
        }
        let kinds: Vec<&str> = doc.groups.iter().map(|g| g.kind.as_str()).collect();
        let mut seen = HashSet::new();
        for k in &kinds {
            if !ident(k) {
                return Err(format!("group kind `{k}` is not [a-z0-9_]+"));
            }
            if !seen.insert(*k) {
                return Err(format!("group kind `{k}` twice"));
            }
        }
        let kind_ix = |k: &str, what: &str| {
            kinds
                .iter()
                .position(|x| *x == k)
                .ok_or_else(|| format!("{what}: no group of kind `{k}`"))
        };
        let mut groups = Vec::new();
        for g in &doc.groups {
            let single_suit = g.suits == SuitsDoc::Long || !g.one_item;
            let test = match &g.test {
                TestDoc::Has(r) => Test::Has(rank_index(r)?),
                TestDoc::OneOf(rs) => {
                    if rs.len() < 2 {
                        return Err(format!("group `{}`: one_of needs 2 or more ranks", g.kind));
                    }
                    let v = rs
                        .iter()
                        .map(|r| rank_index(r))
                        .collect::<Result<Vec<_>, _>>()?;
                    if v.iter().collect::<HashSet<_>>().len() != v.len() {
                        return Err(format!("group `{}`: one_of repeats a rank", g.kind));
                    }
                    Test::OneOf(v)
                }
                TestDoc::Any(r) => Test::Any(rank_index(r)?),
            };
            if matches!(test, Test::Has(_) | Test::OneOf(_)) && !single_suit {
                return Err(format!(
                    "group `{}`: has and one_of need an item of one suit",
                    g.kind
                ));
            }
            if g.tally != TallyDoc::None && !matches!(test, Test::Has(_) | Test::OneOf(_)) {
                return Err(format!("group `{}`: tally needs has or one_of", g.kind));
            }
            if g.leave_out != LeaveOut::None && g.suits != SuitsDoc::Long {
                return Err(format!("group `{}`: leave_out is for long suits", g.kind));
            }
            if g.one_item && g.suits != SuitsDoc::Singletons {
                return Err(format!("group `{}`: one_item is for singletons", g.kind));
            }
            groups.push(Group {
                kind: g.kind.clone(),
                suits: match g.suits {
                    SuitsDoc::Long => Suits::Long,
                    SuitsDoc::Singletons => Suits::Singletons,
                },
                leave_out: g.leave_out,
                one_item: g.one_item,
                test,
                tally: g.tally,
                when_tallied: match &g.when_tallied {
                    Some(k) => Some(kind_ix(k, "when_tallied")?),
                    None => None,
                },
                own_ask: g.own_ask,
            });
        }
        if doc.stages.is_empty() {
            return Err("no [[stage]]".into());
        }
        let mut words = HashSet::new();
        let mut stages = Vec::new();
        let mut count_stage = None;
        for s in &doc.stages {
            if !ident(&s.word) {
                return Err(format!("stage word `{}` is not [a-z0-9_]+", s.word));
            }
            if !words.insert(s.word.as_str()) {
                return Err(format!("stage word `{}` twice", s.word));
            }
            let answer = match s.answer {
                AnswerDoc::Count => Answer::Count,
                AnswerDoc::Walk => Answer::Walk,
            };
            if answer == Answer::Count {
                if count_stage.replace(stages.len()).is_some() {
                    return Err("more than one count stage".into());
                }
                if s.on != doc.flow.count {
                    return Err(format!(
                        "count stage `{}` is on `{}`, not flow.count `{}`",
                        s.word, s.on, doc.flow.count
                    ));
                }
                if s.floor_from.is_none() {
                    return Err(format!("count stage `{}` needs floor_from", s.word));
                }
            } else {
                if s.floor_from.is_some() {
                    return Err(format!(
                        "stage `{}`: floor_from is for the count stage",
                        s.word
                    ));
                }
                if s.enter_if != EnterIf::Always && s.on != doc.flow.walk {
                    return Err(format!(
                        "stage `{}`: enter_if is for stages on flow.walk `{}`",
                        s.word, doc.flow.walk
                    ));
                }
            }
            stages.push(StageDef {
                word: s.word.clone(),
                on: s.on.clone(),
                answer,
                floor_from: s.floor_from.unwrap_or(0),
                enter_if: s.enter_if,
                start: match &s.start {
                    Some(k) => Some(kind_ix(k, "start")?),
                    None => None,
                },
                first_step: s.first_step,
                zero_like_one: s.zero_like_one,
            });
        }
        let Some(count_stage) = count_stage else {
            return Err("no count stage (`answer = \"count\"`)".into());
        };
        if !stages
            .iter()
            .any(|s| s.answer == Answer::Walk && s.on == doc.flow.walk)
        {
            return Err(format!("no walk stage on flow.walk `{}`", doc.flow.walk));
        }
        let step_calls = doc
            .stepover
            .calls
            .iter()
            .map(|c| bid_of(c).map_err(|e| format!("stepover.calls: {e}")))
            .collect::<Result<Vec<_>, _>>()?;
        // The variants name fields that exist and take their values.
        for (label, v) in &doc.variants {
            for pick in [&v.a, &v.b] {
                let mut raw = serde_json::to_value(&doc).map_err(|e| e.to_string())?;
                set_path(&mut raw, &v.field, pick.clone())
                    .map_err(|e| format!("variants.{label}: {e}"))?;
                let d: Doc = serde_json::from_value(raw)
                    .map_err(|e| format!("variants.{label}: {}: {e}", v.field))?;
                // Compile it too, so a value that breaks the scheme is refused.
                if d != doc {
                    let mut plain = d;
                    plain.variants.clear();
                    Scheme::build(plain).map_err(|e| format!("variants.{label}: {e}"))?;
                }
            }
        }
        Ok(Scheme {
            convention: doc.convention.clone(),
            cap_index,
            weight,
            not_in_single,
            lump: doc.count.lump,
            long_min: doc.scan.long_min,
            groups,
            stages,
            count_stage,
            flow_count: doc.flow.count.clone(),
            flow_walk: doc.flow.walk.clone(),
            step_calls,
            long_games: doc.stepover.long_games,
            doc,
        })
    }

    /// The scheme with the given variants chosen: `(label, "a" | "b")`. A
    /// label the scheme does not name, or a value other than `a` or `b`,
    /// is ignored. Without a choice a variant keeps the file's own
    /// (adopted) value.
    pub fn with_variants(&self, picks: &[(&str, &str)]) -> Scheme {
        let mut raw = serde_json::to_value(&self.doc).expect("a scheme serializes");
        let mut any = false;
        for (label, ab) in picks {
            let Some(v) = self.doc.variants.get(*label) else {
                continue;
            };
            let value = match *ab {
                "a" => v.a.clone(),
                "b" => v.b.clone(),
                _ => continue,
            };
            if set_path(&mut raw, &v.field, value).is_ok() {
                any = true;
            }
        }
        if !any {
            return self.clone();
        }
        let doc: Doc = serde_json::from_value(raw).expect("variants were checked on load");
        Scheme::build(doc).expect("variants were checked on load")
    }

    // -- the vocabulary the walker and the engine read ------------------

    /// The number of the last bid answers reach (`7C` is 30).
    pub fn cap_index(&self) -> i32 {
        self.cap_index
    }

    /// The steps from a call up to the cap: the answers are the bids above
    /// it. Bids are numbered level-major, C D H S N from 0 (1C).
    pub fn cap_after(&self, level: u8, strain_rank: u8) -> u8 {
        let at = (level as i32 - 1) * 5 + strain_rank as i32;
        (self.cap_index - at).clamp(1, 255) as u8
    }

    pub fn stage_count(&self) -> usize {
        self.stages.len()
    }

    pub fn stage_word(&self, stage: u8) -> &str {
        &self.stages[stage as usize].word
    }

    pub fn stage_by_word(&self, w: &str) -> Option<u8> {
        self.stages
            .iter()
            .position(|s| s.word == w)
            .map(|i| i as u8)
    }

    /// What stage `stage` answers.
    pub fn answer_of(&self, stage: u8) -> Answer {
        self.stages[stage as usize].answer
    }

    /// The `sets relay=` words this scheme reads.
    pub fn words(&self) -> Vec<&str> {
        let mut w: Vec<&str> = vec![&self.flow_count, &self.flow_walk];
        w.extend(self.stages.iter().map(|s| s.on.as_str()));
        w.sort();
        w.dedup();
        w
    }

    /// The count a hand holds: the sum of the weights of its cards, a rank
    /// in `not_in_singleton` weighing nothing in a suit of `single` (a bit
    /// a suit).
    pub fn count(&self, h: u16, single: u8) -> i32 {
        let mut n = 0;
        for s in 0..4 {
            for r in 0..4 {
                if h & card_bit(s, r) != 0 && !(self.not_in_single[r] && single >> s & 1 != 0) {
                    n += self.weight[r];
                }
            }
        }
        n
    }

    pub fn lump(&self) -> i32 {
        self.lump
    }

    /// The suits sorted by shown length, longest first, the higher suit
    /// first among equals.
    fn scan_order(len: &[u8; 4]) -> Vec<usize> {
        let mut s: Vec<usize> = (0..4).collect();
        s.sort_by(|&a, &b| len[b].cmp(&len[a]).then(b.cmp(&a)));
        s
    }

    /// The suits with exactly one card, a bit each.
    pub fn singles_of(len: &[u8; 4]) -> u8 {
        (0..4).fold(0, |m, s| if len[s] == 1 { m | 1 << s } else { m })
    }

    /// The ordered items of the walk for a pattern.
    pub fn items(&self, len: &[u8; 4]) -> Vec<Item> {
        let long: Vec<usize> = Scheme::scan_order(len)
            .into_iter()
            .filter(|&s| len[s] >= self.long_min)
            .collect();
        let single = Scheme::singles_of(len);
        let mut out = Vec::new();
        for (gi, g) in self.groups.iter().enumerate() {
            let group = gi as u8;
            match g.suits {
                Suits::Long => {
                    let omit = if long.is_empty() {
                        None
                    } else {
                        match g.leave_out {
                            LeaveOut::None => None,
                            LeaveOut::Last => Some(long.len() - 1),
                            LeaveOut::FirstShortest => {
                                let min = long.iter().map(|&s| len[s]).min().unwrap();
                                long.iter().position(|&s| len[s] == min)
                            }
                        }
                    };
                    for (i, &s) in long.iter().enumerate() {
                        if Some(i) != omit {
                            out.push(Item {
                                group,
                                suits: 1 << s,
                            });
                        }
                    }
                }
                Suits::Singletons => {
                    if g.one_item {
                        if single != 0 {
                            out.push(Item {
                                group,
                                suits: single,
                            });
                        }
                    } else {
                        for s in (0..4).rev().filter(|&s| single >> s & 1 != 0) {
                            out.push(Item {
                                group,
                                suits: 1 << s,
                            });
                        }
                    }
                }
            }
        }
        out
    }

    /// Is the item's yes true of the holding?
    pub(super) fn test(&self, h: u16, it: Item) -> bool {
        let g = &self.groups[it.group as usize];
        let suit = it.suits.trailing_zeros() as usize;
        match &g.test {
            Test::Has(r) => h & card_bit(suit, *r) != 0,
            Test::OneOf(rs) => rs.iter().filter(|&&r| h & card_bit(suit, r) != 0).count() == 1,
            Test::Any(r) => (0..4).any(|s| it.suits >> s & 1 != 0 && h & card_bit(s, *r) != 0),
        }
    }

    /// What visiting the item adds to the tally.
    pub(super) fn tally(&self, h: u16, it: Item) -> i32 {
        let g = &self.groups[it.group as usize];
        if g.tally == TallyDoc::None {
            return 0;
        }
        let suit = it.suits.trailing_zeros() as usize;
        let ranks: Vec<usize> = match &g.test {
            Test::Has(r) => vec![*r],
            Test::OneOf(rs) => rs.clone(),
            Test::Any(_) => return 0,
        };
        let held: Vec<usize> = ranks
            .iter()
            .copied()
            .filter(|&r| h & card_bit(suit, r) != 0)
            .collect();
        if g.tally == TallyDoc::CountUnlessAll && held.len() == ranks.len() {
            return 0;
        }
        held.iter().map(|&r| self.weight[r]).sum()
    }

    pub(super) fn when_tallied(&self, group: u8) -> Option<usize> {
        self.groups[group as usize].when_tallied
    }

    pub(super) fn own_ask(&self, group: u8) -> bool {
        self.groups[group as usize].own_ask
    }

    pub(super) fn stage_def(&self, stage: u8) -> &StageDef {
        &self.stages[stage as usize]
    }

    /// The position of the first item of a group's kind in `items`, or the
    /// end.
    pub(super) fn first_of(items: &[Item], group: usize) -> usize {
        items
            .iter()
            .position(|i| i.group as usize == group)
            .unwrap_or(items.len())
    }

    /// Is the bid at `level` in strain rank `rank` (C D H S N = 0..4) a
    /// call the asker's relay steps over, because it places the contract:
    /// one of the scheme's named calls, or (with `long_games`) game and
    /// above in a suit the teller has shown six or more of? `long` is
    /// [`long6_of`](super::long6_of) the teller.
    pub fn steps_over(&self, level: u8, rank: u8, long: &[bool; 4]) -> bool {
        self.step_calls.contains(&(level, rank))
            || (self.long_games && super::long6_game(level, rank, long))
    }

    /// Does the scheme step over game in a suit shown six or more of?
    pub fn steps_over_long(&self) -> bool {
        self.long_games
    }

    /// The stage a `sets relay=<word>` call enters, as
    /// `(stage, floor, asks)`: the control ask starts a count from `floor`
    /// (the teller's shown count when it is at least the stage's
    /// `floor_from`), the walk's ask goes on from a live walk stage of the
    /// same asker (`prev`: its stage and asks so far) or enters the first
    /// stage whose `enter_if` holds over `shown`. `None` when no stage is
    /// on the word.
    pub fn enter(&self, word: &str, prev: Option<(u8, u8)>, shown: Range) -> Option<(u8, u8, u8)> {
        if word == self.flow_count {
            let st = &self.stages[self.count_stage];
            let floor = if shown.lo >= st.floor_from {
                shown.lo as u8
            } else {
                0
            };
            return Some((self.count_stage as u8, floor, 0));
        }
        if word == self.flow_walk {
            if let Some((stage, asks)) = prev {
                return Some((stage, 0, asks.saturating_add(1)));
            }
            return self.select_walk(shown).map(|s| (s, 0, 1));
        }
        self.stages
            .iter()
            .position(|s| s.on == word)
            .map(|i| (i as u8, 0, 1))
    }

    /// The first stage on `flow.walk`, in file order, whose entry holds
    /// over the count `shown`.
    fn select_walk(&self, shown: Range) -> Option<u8> {
        self.stages
            .iter()
            .position(|s| {
                s.on == self.flow_walk
                    && s.answer == Answer::Walk
                    && match s.enter_if {
                        EnterIf::Always => true,
                        EnterIf::CountOpenWithinLump => {
                            shown.hi <= self.lump && shown.lo != shown.hi
                        }
                    }
            })
            .map(|i| i as u8)
    }

    /// The question a seat is asked next, as `(stage, arg)`: with a live
    /// walk (`live`: its stage and asks so far) the next ask of that
    /// walk; else, when the seat's count is settled (`shown`: exact, or
    /// within the lump), the walk's first; else the count, from its floor.
    pub fn next_ask(&self, live: Option<(u8, u8)>, shown: Option<Range>) -> (u8, u8) {
        let counted_floor = shown.map(|r| {
            let counted = r.lo == r.hi || r.hi <= self.lump;
            let floor = if r.lo >= self.stages[self.count_stage].floor_from {
                r.lo as u8
            } else {
                0
            };
            (counted, floor, r)
        });
        match counted_floor {
            Some((true, _, r)) => match live {
                Some((stage, asks)) => (stage, asks.saturating_add(1)),
                None => (self.select_walk(r).unwrap_or(self.count_stage as u8), 1),
            },
            Some((false, floor, _)) => (self.count_stage as u8, floor),
            None => (self.count_stage as u8, 0),
        }
    }

    /// Is `stage` the count stage?
    pub fn is_count(&self, stage: u8) -> bool {
        stage as usize == self.count_stage
    }

    /// The walk stage `stage` as a live walk (not the count).
    pub fn is_walk(&self, stage: u8) -> bool {
        !self.is_count(stage)
    }

    pub fn flow_count(&self) -> &str {
        &self.flow_count
    }

    pub fn flow_walk(&self) -> &str {
        &self.flow_walk
    }
}

/// Set the field `path` of the scheme document to `value`: `count.<key>`,
/// `group.<kind>.<key>` or `stage.<word>.<key>`.
fn set_path(doc: &mut Value, path: &str, value: Value) -> Result<(), String> {
    let parts: Vec<&str> = path.split('.').collect();
    let obj = |v: &mut Value, key: &str, val: Value| match v.as_object_mut() {
        Some(o) => {
            o.insert(key.to_string(), val);
            Ok(())
        }
        None => Err(format!("`{path}` is not a field")),
    };
    match parts.as_slice() {
        ["count", key] => obj(&mut doc["count"], key, value),
        ["group", kind, key] => {
            let item = doc["group"]
                .as_array_mut()
                .and_then(|a| a.iter_mut().find(|g| g["kind"] == *kind))
                .ok_or_else(|| format!("`{path}`: no group `{kind}`"))?;
            obj(item, key, value)
        }
        ["stage", word, key] => {
            let item = doc["stage"]
                .as_array_mut()
                .and_then(|a| a.iter_mut().find(|g| g["word"] == *word))
                .ok_or_else(|| format!("`{path}`: no stage `{word}`"))?;
            obj(item, key, value)
        }
        _ => Err(format!(
            "`{path}` is not count.<key>, group.<kind>.<key> or stage.<word>.<key>"
        )),
    }
}

// ---------------------------------------------------------------------
// The schemes of a rule set, and the process-wide registry.

/// The variants chosen for this process: `RBB_RELAY_VARIANT`
/// (`label=a|b[,label=a|b...]`), read once. The default is the file's own
/// (adopted) reading.
fn env_variants() -> &'static [(String, String)] {
    static V: OnceLock<Vec<(String, String)>> = OnceLock::new();
    V.get_or_init(|| {
        std::env::var("RBB_RELAY_VARIANT")
            .map(|s| {
                s.split(',')
                    .filter_map(|p| {
                        let (l, v) = p.trim().split_once('=')?;
                        Some((l.trim().to_string(), v.trim().to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

fn registry_lock() -> &'static RwLock<Vec<Arc<Scheme>>> {
    static R: OnceLock<RwLock<Vec<Arc<Scheme>>>> = OnceLock::new();
    R.get_or_init(Default::default)
}

/// The process-wide, append-only list of schemes in use.
pub fn registry() -> Vec<Arc<Scheme>> {
    registry_lock().read().expect("relay registry").clone()
}

/// The scheme registered as `id`.
pub fn get(id: u16) -> Option<Arc<Scheme>> {
    registry_lock()
        .read()
        .expect("relay registry")
        .get(id as usize)
        .cloned()
}

/// Register a scheme and return its id: the id of an equal scheme already
/// registered, else a new one.
pub fn register(s: Scheme) -> u16 {
    {
        let r = registry_lock().read().expect("relay registry");
        if let Some(i) = r.iter().position(|x| **x == s) {
            return i as u16;
        }
    }
    let mut r = registry_lock().write().expect("relay registry");
    if let Some(i) = r.iter().position(|x| **x == s) {
        return i as u16;
    }
    r.push(Arc::new(s));
    (r.len() - 1) as u16
}

/// The schemes of a rule set, by convention.
#[derive(Debug, Clone, Default)]
pub struct Schemes {
    by_convention: HashMap<String, u16>,
    /// The answer lists (schema 2) by the word rules name them by: ids of
    /// `list::register`.
    lists: BTreeMap<String, u16>,
}

/// A scheme file of either schema.
enum File {
    Relay(Scheme),
    List(AnswerList),
}

impl File {
    fn from_json(v: Value, file: &str) -> Result<File, String> {
        Ok(if v.get("schema").and_then(Value::as_u64) == Some(2) {
            File::List(AnswerList::from_json(v, file)?)
        } else {
            File::Relay(Scheme::from_json(v, file)?)
        })
    }
}

impl Schemes {
    /// Collect parsed schemes `(file, scheme)`: a convention may have one,
    /// and stage words are unique across all of them. The variants
    /// `RBB_RELAY_VARIANT` chooses are applied, then each is registered.
    pub fn new(parsed: Vec<(String, Scheme)>) -> Result<Schemes, String> {
        let mut by_convention = HashMap::new();
        let mut words: HashMap<String, String> = HashMap::new();
        let mut out = Schemes::default();
        let picks: Vec<(&str, &str)> = env_variants()
            .iter()
            .map(|(l, v)| (l.as_str(), v.as_str()))
            .collect();
        for (file, scheme) in parsed {
            if let Some(prev) = by_convention.insert(scheme.convention.clone(), file.clone()) {
                return Err(format!(
                    "{file}: convention `{}` already has the scheme {prev}",
                    scheme.convention
                ));
            }
            for w in scheme.stages.iter().map(|s| &s.word) {
                if let Some(prev) = words.insert(w.clone(), file.clone()) {
                    return Err(format!("{file}: stage word `{w}` is also {prev}'s"));
                }
            }
            let id = register(scheme.with_variants(&picks));
            out.by_convention.insert(scheme.convention.clone(), id);
        }
        Ok(out)
    }

    /// The schemes of files of either schema.
    fn of_files(files: Vec<(String, File)>) -> Result<Schemes, String> {
        let mut relays = Vec::new();
        let mut lists = Vec::new();
        for (name, f) in files {
            match f {
                File::Relay(s) => relays.push((name, s)),
                File::List(l) => lists.push((name, l)),
            }
        }
        Schemes::new(relays)?.with_lists(lists)
    }

    /// These schemes with answer lists `(file, list)`: one list a word, and no
    /// word that a relay scheme's asks use.
    pub fn with_lists(mut self, lists: Vec<(String, AnswerList)>) -> Result<Schemes, String> {
        let relay_words: HashSet<String> = self
            .ids()
            .filter_map(get)
            .flat_map(|s| s.words().iter().map(|w| w.to_string()).collect::<Vec<_>>())
            .collect();
        for (file, l) in lists {
            let word = l.ask().to_string();
            if relay_words.contains(&word) {
                return Err(format!("{file}: ask `{word}` is a relay scheme's word"));
            }
            if self
                .lists
                .insert(word.clone(), super::list::register(l))
                .is_some()
            {
                return Err(format!("{file}: ask `{word}` has two answer lists"));
            }
        }
        Ok(self)
    }

    /// The answer lists: the word of each and its id.
    pub fn lists(&self) -> impl Iterator<Item = (&str, u16)> + '_ {
        self.lists.iter().map(|(w, id)| (w.as_str(), *id))
    }

    /// The scheme of a convention's modules.
    pub fn for_convention(&self, convention: &str) -> Option<u16> {
        self.by_convention.get(convention).copied()
    }

    pub fn is_empty(&self) -> bool {
        self.by_convention.is_empty() && self.lists.is_empty()
    }

    /// The scheme ids.
    pub fn ids(&self) -> impl Iterator<Item = u16> + '_ {
        self.by_convention.values().copied()
    }

    /// Read every `conventions/**/*.scheme.toml` under `dir`, sorted by
    /// path.
    pub fn load_dir(dir: &std::path::Path) -> Result<Schemes, String> {
        let mut files = Vec::new();
        collect(&dir.join("conventions"), &mut files);
        files.sort();
        let mut parsed = Vec::new();
        for f in files {
            let text = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
            let name = f.display().to_string();
            let v: Value = toml::from_str(&text).map_err(|e| format!("{name}: {e}"))?;
            parsed.push((name.clone(), File::from_json(v, &name)?));
        }
        Schemes::of_files(parsed)
    }

    /// The schemes of a pack snapshot's `relay_schemes` (`{ path: toml as
    /// JSON }`); a snapshot without the key has none.
    pub fn from_snapshot(doc: &Value) -> Result<Schemes, String> {
        let Some(obj) = doc.get("relay_schemes").and_then(|v| v.as_object()) else {
            return Ok(Schemes::default());
        };
        let mut parsed = Vec::new();
        for (name, v) in obj {
            parsed.push((name.clone(), File::from_json(v.clone(), name)?));
        }
        Schemes::of_files(parsed)
    }
}

fn collect(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect(&p, out);
        } else if p
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(".scheme.toml"))
        {
            out.push(p);
        }
    }
}
