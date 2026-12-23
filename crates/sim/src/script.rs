//! The dealer3 script for one position: our hand predealt, every other seat
//! conditioned on what the auction has shown about it.
//!
//! A port of `probes/tools/sim_script.py`'s conditions (`seat_condition`,
//! `ShownTranslator`, `shape_patterns`, the `condition` part of
//! `build_script`), written to give the same text, so the same seed deals
//! the same hands in both. Each seat gets its HCP and suit-length ranges
//! (always, as a cheap pre-filter), then in `Shown` mode every line of its
//! `shown` list (the `shows` of its calls and `!(...)` for each alternative
//! it passed over) parsed and written as dealer3. A term dealer3 cannot say
//! is relaxed by its polarity (true where it is required, false where it is
//! excluded), so the condition dealt is always implied by the real one and
//! that clause falls back to the ranges.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Position;

/// Seats in index order N, E, S, W (`Direction::to_index`).
pub const SEAT_WORDS: [&str; 4] = ["north", "east", "south", "west"];
/// Our suit order, as a hand is written.
const SUITS: [char; 4] = ['S', 'H', 'D', 'C'];
const BAL_SHAPES: &str = "any 4333 + any 4432 + any 5332";

pub fn suit_word(s: char) -> &'static str {
    match s {
        'S' => "spades",
        'H' => "hearts",
        'D' => "diamonds",
        _ => "clubs",
    }
}

/// What is known about one seat: the ranges and the `shown` lines of the
/// knowledge view (`explain-auction --json`, `rbb_engine::SeatKnowledge`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeatInfo {
    pub hcp: (i32, i32),
    /// Suit lengths, C D H S (the knowledge view's order).
    pub len: [(i32, i32); 4],
    /// `Some(true)` known balanced, `Some(false)` known not, `None` unknown.
    pub balanced: Option<bool>,
    #[serde(default)]
    pub shown: Vec<String>,
    /// Where each line of `shown` came from (the call, and whether it is
    /// what the call shows, denies or a negation of another call), line
    /// for line; empty or short where the knowledge was given as JSON or a
    /// line was added afterwards (`script_for` names those `other`).
    #[serde(skip)]
    pub src: Vec<rbb_engine::ShownSrc>,
}

impl Default for SeatInfo {
    fn default() -> Self {
        SeatInfo {
            hcp: (0, 37),
            len: [(0, 13); 4],
            balanced: None,
            shown: Vec::new(),
            src: Vec::new(),
        }
    }
}

impl From<&rbb_engine::SeatKnowledge> for SeatInfo {
    fn from(k: &rbb_engine::SeatKnowledge) -> Self {
        SeatInfo {
            hcp: (k.hcp.lo, k.hcp.hi),
            len: std::array::from_fn(|i| (k.len[i].lo, k.len[i].hi)),
            balanced: match k.balanced {
                rbb_engine::Tri::True => Some(true),
                rbb_engine::Tri::False => Some(false),
                rbb_engine::Tri::Unknown => None,
            },
            shown: k.shown.clone(),
            src: k.shown_src.clone(),
        }
    }
}

impl SeatInfo {
    /// A seat row as `explain-auction --json` prints it (`hcp: {lo, hi}`,
    /// `len: [{lo, hi}] C D H S`, `balanced: "True"|"False"|"Unknown"`,
    /// `shown`).
    pub fn from_review_json(v: &serde_json::Value) -> Result<SeatInfo, String> {
        let range = |r: &serde_json::Value| -> Result<(i32, i32), String> {
            let lo = r
                .get("lo")
                .and_then(|x| x.as_i64())
                .ok_or("range without lo")?;
            let hi = r
                .get("hi")
                .and_then(|x| x.as_i64())
                .ok_or("range without hi")?;
            Ok((lo as i32, hi as i32))
        };
        let hcp = range(v.get("hcp").ok_or("seat without hcp")?)?;
        let lens = v
            .get("len")
            .and_then(|x| x.as_array())
            .filter(|a| a.len() == 4)
            .ok_or("seat without four suit lengths")?;
        let len = [
            range(&lens[0])?,
            range(&lens[1])?,
            range(&lens[2])?,
            range(&lens[3])?,
        ];
        let balanced = match v.get("balanced").and_then(|x| x.as_str()) {
            Some("True") => Some(true),
            Some("False") => Some(false),
            _ => None,
        };
        let shown = v
            .get("shown")
            .and_then(|x| x.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|s| s.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        Ok(SeatInfo {
            hcp,
            len,
            balanced,
            shown,
            src: Vec::new(),
        })
    }
}

/// How each seat is conditioned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConditionMode {
    /// The ranges and the translated `shown` lines (sim_script's default).
    #[default]
    Shown,
    /// The per-suit and HCP ranges alone.
    Ranges,
}

/// What became of one seat's `shown` lines.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Translation {
    pub clauses: usize,
    pub translated: usize,
    pub partial: usize,
    pub fell_back: usize,
    /// Terms with no dealer3 equivalent, and how often.
    pub terms: BTreeMap<String, usize>,
}

/// A seat's range conditions (sim_script `seat_condition`).
pub fn range_conditions(seat: usize, r: &SeatInfo) -> Vec<String> {
    let w = SEAT_WORDS[seat];
    let mut out = Vec::new();
    let (lo, hi) = r.hcp;
    if lo > 0 {
        out.push(format!("hcp({w}) >= {lo}"));
    }
    if hi < 37 {
        out.push(format!("hcp({w}) <= {hi}"));
    }
    for s in SUITS {
        let (lo, hi) = r.len[len_index(s)];
        if lo > 0 {
            out.push(format!("{}({w}) >= {lo}", suit_word(s)));
        }
        if hi < 13 {
            out.push(format!("{}({w}) <= {hi}", suit_word(s)));
        }
    }
    let bal = format!("shape({w}, {BAL_SHAPES})");
    match r.balanced {
        Some(true) => out.push(bal),
        Some(false) => out.push(format!("not {bal}")),
        None => {}
    }
    out
}

fn len_index(s: char) -> usize {
    match s {
        'C' => 0,
        'D' => 1,
        'H' => 2,
        _ => 3,
    }
}

/// A seat's condition parts (sim_script `seat_conditions`): the ranges,
/// then in `Shown` mode the translated `shown` lines, with the record of
/// what was translated.
pub fn seat_conditions(
    seat: usize,
    k: &SeatInfo,
    mode: ConditionMode,
) -> (Vec<String>, Option<Translation>) {
    let mut conds = range_conditions(seat, k);
    if mode == ConditionMode::Ranges {
        return (conds, None);
    }
    let (parts, rec) = shown_conditions(seat, &k.shown);
    conds.extend(parts);
    (conds, Some(rec))
}

/// The seat's `shown` lines as dealer3 condition parts (sim_script
/// `seat_shown_condition`).
pub fn shown_conditions(seat: usize, shown: &[String]) -> (Vec<String>, Translation) {
    let (lines, rec) = shown_parts(seat, shown);
    (lines.into_iter().flatten().collect(), rec)
}

/// Each `shown` line as its dealer3 expression (`None` when nothing is
/// left of it) and the record of what was translated.
fn shown_parts(seat: usize, shown: &[String]) -> (Vec<Option<String>>, Translation) {
    let mut tr = Translator::new(seat);
    let mut parts = Vec::new();
    let mut rec = Translation {
        clauses: shown.len(),
        ..Default::default()
    };
    for text in shown {
        let (mut expr, mut missing) = tr.clause(text);
        if expr == "0" {
            // a contradiction would deal nothing: keep the ranges alone
            missing.push("contradiction".to_string());
            expr = "1".to_string();
        }
        parts.push((expr != "1").then(|| expr.clone()));
        if missing.is_empty() {
            rec.translated += 1;
        } else if expr == "1" {
            rec.fell_back += 1;
        } else {
            rec.partial += 1;
        }
        for m in missing {
            *rec.terms.entry(m).or_insert(0) += 1;
        }
    }
    (parts, rec)
}

/// One `shown` line for a seat as dealer3: the expression ("1" when
/// nothing is left) and the terms that fell back.
pub fn translate_clause(seat: usize, text: &str) -> (String, Vec<String>) {
    Translator::new(seat).clause(text)
}

// ------------------------------------------------------- the named script

/// What `script_for` is asked besides the position and the knowledge.
#[derive(Debug, Clone, Default)]
pub struct ScriptOptions {
    pub mode: ConditionMode,
    /// dealer3 text ahead of everything (fragments).
    pub extra: String,
    /// dealer3 conditions ANDed with a seat's knowledge, by seat N E S W.
    pub seat_extra: [Vec<String>; 4],
}

/// The script, and what the sim keeps of how it was made.
#[derive(Debug, Clone)]
pub struct ScriptOut {
    /// The dealer3 script: `predeal`, named definitions per seat, one
    /// `condition`.
    pub text: String,
    /// Each seat's conditions as one flat list (the ranges, the translated
    /// `shown` lines, `seat_extra`), N E S W; ours is empty. The same
    /// conditions as the text names, written out (the result JSON's
    /// `conditions`).
    pub conditions: Vec<Vec<String>>,
    /// What became of each seat's `shown` lines (`None` for ours and in
    /// `Ranges` mode).
    pub translation: Vec<Option<Translation>>,
}

/// The dealer3 script for a position: our hand predealt, every other seat
/// conditioned on what the auction has shown about it (`know`, N E S W,
/// from `knowledge` or `explain-auction`), the pieces named so the script
/// reads as the bidding does:
///
/// ```text
/// # North: call 1: 1D (opening)
/// north_1D_shows = ...
/// north_1D_not_1NT = ...      (what passing over 1NT denied)
/// north_1D = north_1D_shows && north_1D_not_1NT && ...
/// condition north_ranges && north_1D && north_2S && east_... && west_...
/// ```
///
/// Helpers (balanced, length points, shortness and support points with a
/// suit as trump) are defined once a seat. No dealing and no solving: the
/// text alone. `Simulation::new` and `rbb sim --print-script` both come
/// here.
pub fn script_for(pos: &Position, know: &[SeatInfo; 4], opts: &ScriptOptions) -> ScriptOut {
    let seat = pos.seat.to_index();
    let us = SEAT_WORDS[seat];
    let mut conditions: Vec<Vec<String>> = vec![Vec::new(); 4];
    let mut translation: Vec<Option<Translation>> = vec![None; 4];
    let mut lines: Vec<String> = Vec::new();
    if !opts.extra.trim().is_empty() {
        lines.push(opts.extra.trim_end().to_string());
        lines.push(String::new());
    }
    let calls: Vec<String> = pos.calls.iter().map(|c| c.to_string()).collect();
    lines.push(format!(
        "# Dealer {}, auction: {}",
        direction_word(pos.dealer),
        if calls.is_empty() {
            "(no calls)".to_string()
        } else {
            comment_text(&calls.join(" "))
        }
    ));
    let pbn = pos.hand.to_pbn();
    let holdings: Vec<&str> = pbn.split('.').collect();
    let held: Vec<String> = SUITS
        .iter()
        .zip(&holdings)
        .filter(|(_, h)| !h.is_empty())
        .map(|(s, h)| format!("{s}{h}"))
        .collect();
    lines.push(format!("predeal {us} {}", held.join(", ")));
    let mut cond: Vec<String> = Vec::new();
    for (s, h) in SUITS.iter().zip(&holdings) {
        // a void: predeal leaves it open, so pin our lengths
        if h.is_empty() {
            cond.push(format!("{}({us}) == 0", suit_word(*s)));
        }
    }
    for i in 0..4 {
        if i == seat {
            continue;
        }
        let (mut flat, rec) = seat_conditions(i, &know[i], opts.mode);
        flat.extend(opts.seat_extra[i].iter().map(|e| format!("({e})")));
        translation[i] = rec;
        let block = seat_block(pos, i, &know[i], opts);
        if !block.names.is_empty() {
            lines.push(String::new());
            lines.extend(block.lines);
            cond.push(block.names.join(" && "));
        }
        conditions[i] = flat;
    }
    lines.push(String::new());
    lines.push(format!(
        "condition {}",
        if cond.is_empty() {
            "1".to_string()
        } else {
            cond.join("\n    && ")
        }
    ));
    ScriptOut {
        text: lines.join("\n") + "\n",
        conditions,
        translation,
    }
}

fn direction_word(d: bridge_types::Direction) -> &'static str {
    ["North", "East", "South", "West"][d.to_index()]
}

/// A comment's text on one line, ASCII only (the browser's dealer3 reads
/// a script as typed): suit symbols as letters.
fn comment_text(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '\u{2660}' => out.push('S'),
            '\u{2665}' => out.push('H'),
            '\u{2666}' => out.push('D'),
            '\u{2663}' => out.push('C'),
            '\u{2265}' => out.push_str(">="),
            '\u{2264}' => out.push_str("<="),
            '\u{2013}' | '\u{2014}' => out.push('-'),
            '\n' | '\r' | '\t' => out.push(' '),
            c if c.is_ascii() => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A call as a name: `1D`, `pass`, `dbl`, `redbl`.
fn call_name(call: &str) -> String {
    match call {
        "Pass" => "pass".into(),
        "X" => "dbl".into(),
        "XX" => "redbl".into(),
        c => comment_text(c)
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect(),
    }
}

/// One seat's helper definitions: a name, its dealer3 text, a comment.
struct Helper {
    name: String,
    text: String,
    def: String,
    comment: &'static str,
}

fn helpers(seat: usize) -> Vec<Helper> {
    let t = Translator::new(seat);
    let w = SEAT_WORDS[seat];
    let mut out = vec![
        Helper {
            name: format!("{w}_bal"),
            text: format!("shape({w}, {BAL_SHAPES})"),
            def: format!("shape({w}, {BAL_SHAPES})"),
            comment: "balanced: 4333, 4432 or 5332",
        },
        Helper {
            name: format!("{w}_len_pts"),
            text: t.lp(),
            def: t.lp(),
            comment: "length points: a point for each card beyond four in a suit",
        },
    ];
    for s in SUITS {
        let short = t.shortness(s);
        let name = format!("{w}_short_pts_{s}");
        out.push(Helper {
            name: name.clone(),
            text: short.clone(),
            def: short.clone(),
            comment: "",
        });
        let tp = t.tp(s);
        out.push(Helper {
            name: format!("{w}_sup_pts_{s}"),
            def: tp.replace(&short, &name),
            text: tp,
            comment: "",
        });
    }
    out
}

fn helper_comment(h: &Helper) -> String {
    if !h.comment.is_empty() {
        return h.comment.to_string();
    }
    let suit = h.name.rsplit('_').next().unwrap_or("");
    let sw = SUITS
        .iter()
        .find(|s| s.to_string() == suit)
        .map(|s| suit_word(*s))
        .unwrap_or("?");
    if h.name.contains("_short_pts_") {
        format!("shortness points outside {sw}: void 5, singleton 3, doubleton 1")
    } else {
        format!("support points with {sw} as trump: HCP + shortness, at most the {sw} held")
    }
}

/// How a group of one call's definitions is told apart.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Role {
    Shows,
    Denies,
    Not(String),
    PassDenial,
    Unread,
    Other,
}

struct Group {
    role: Role,
    /// For a `Not`: the meaning of the call not made.
    meaning: String,
    parts: Vec<String>,
    name: String,
}

struct CallBlock {
    call: Option<usize>,
    call_text: String,
    meaning: String,
    groups: Vec<Group>,
    name: String,
}

struct SeatBlock {
    lines: Vec<String>,
    /// What the `condition` ANDs for this seat.
    names: Vec<String>,
}

/// A definition, its parts on lines of their own, a long part broken at
/// its own `||`, `&&` or `+` (`wrap`).
fn define(name: &str, parts: &[String]) -> String {
    let parts: Vec<String> = parts.iter().map(|p| wrap(p, 4)).collect();
    format!("{name} = {}", parts.join("\n    && "))
}

/// Lines are kept under this where an operator allows a break.
const WIDTH: usize = 100;

/// `expr` laid out over lines (dealer3 reads a newline as a space): a
/// parenthesized group too long for a line is broken at its top-level `||`,
/// else `&&`, else `+`, each piece a line `indent + 4` in with the
/// operator leading it, and each piece too long laid out the same. Only
/// whitespace changes.
fn wrap(expr: &str, indent: usize) -> String {
    if indent + expr.len() <= WIDTH {
        return expr.to_string();
    }
    let (neg, rest) = match expr.strip_prefix('!') {
        Some(r) => ("!", r),
        None => ("", expr),
    };
    let (open, inner, close) = match rest.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
        Some(i) if balanced_inside(i) => ("(", i, ")"),
        _ => ("", rest, ""),
    };
    for op in ["||", "&&", " + "] {
        let parts = split_top(inner, op);
        if parts.len() < 2 {
            continue;
        }
        let pad = " ".repeat(indent + 4);
        let lead = op.trim();
        let mut out = format!("{neg}{open}\n");
        for (i, p) in parts.iter().enumerate() {
            let text = wrap(p.trim(), indent + 4 + lead.len() + 1);
            if i == 0 {
                out += &format!("{pad}{text}");
            } else {
                out += &format!("\n{pad}{lead} {text}");
            }
        }
        return out + close;
    }
    if !open.is_empty() {
        // a group wrapped in a group: look inside
        return format!("{neg}{open}{}{close}", wrap(inner, indent));
    }
    expr.to_string()
}

/// Does `s` (the inside of a pair of parentheses) never close below zero?
fn balanced_inside(s: &str) -> bool {
    let mut d = 0i32;
    for c in s.chars() {
        match c {
            '(' => d += 1,
            ')' => {
                d -= 1;
                if d < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    d == 0
}

/// `s` split at `op` where parenthesis depth is zero.
fn split_top(s: &str, op: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0i32, 0usize);
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'(' => depth += 1,
            b')' => depth -= 1,
            _ if depth == 0 && s[i..].starts_with(op) => {
                out.push(s[start..i].to_string());
                i += op.len();
                start = i;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(s[start..].to_string());
    out
}

fn seat_block(pos: &Position, seat: usize, k: &SeatInfo, opts: &ScriptOptions) -> SeatBlock {
    let w = SEAT_WORDS[seat];
    let who = ["North", "East", "South", "West"][seat];
    let shown_mode = opts.mode == ConditionMode::Shown;
    // The ranges, then each `shown` line in its call's group.
    let ranges: Vec<String> = range_conditions(seat, k)
        .into_iter()
        .map(|c| match c.strip_prefix("not ") {
            Some(rest) => format!("!{rest}"),
            None => c,
        })
        .collect();
    let mut blocks: Vec<CallBlock> = Vec::new();
    if shown_mode {
        let (exprs, _) = shown_parts(seat, &k.shown);
        for (i, expr) in exprs.into_iter().enumerate() {
            let Some(expr) = expr else { continue };
            let src = k.src.get(i).cloned().unwrap_or_default();
            let (call, role, meaning, call_text, call_meaning) = match &src.kind {
                rbb_engine::ShownKind::Shows => (
                    src.call,
                    Role::Shows,
                    String::new(),
                    src.call_text.clone(),
                    src.meaning.clone(),
                ),
                rbb_engine::ShownKind::Denies => (
                    src.call,
                    Role::Denies,
                    String::new(),
                    src.call_text.clone(),
                    src.meaning.clone(),
                ),
                rbb_engine::ShownKind::Not { call: c, meaning } => (
                    src.call,
                    Role::Not(c.clone()),
                    meaning.clone(),
                    src.call_text.clone(),
                    src.meaning.clone(),
                ),
                rbb_engine::ShownKind::PassDenial => (
                    src.call,
                    Role::PassDenial,
                    String::new(),
                    src.call_text.clone(),
                    src.meaning.clone(),
                ),
                rbb_engine::ShownKind::Unread => (
                    src.call,
                    Role::Unread,
                    String::new(),
                    src.call_text.clone(),
                    src.meaning.clone(),
                ),
                rbb_engine::ShownKind::Other => (
                    None,
                    Role::Other,
                    String::new(),
                    String::new(),
                    String::new(),
                ),
            };
            let at = match blocks
                .iter()
                .position(|b| b.call == call && (call.is_some() || b.call_text.is_empty()))
            {
                Some(at) => at,
                None => {
                    blocks.push(CallBlock {
                        call,
                        call_text,
                        meaning: call_meaning,
                        groups: Vec::new(),
                        name: String::new(),
                    });
                    blocks.len() - 1
                }
            };
            let b = &mut blocks[at];
            let g = match b.groups.iter().position(|g| g.role == role) {
                Some(g) => g,
                None => {
                    b.groups.push(Group {
                        role,
                        meaning,
                        parts: Vec::new(),
                        name: String::new(),
                    });
                    b.groups.len() - 1
                }
            };
            b.groups[g].parts.push(expr);
        }
    }
    let extra: Vec<String> = opts.seat_extra[seat]
        .iter()
        .map(|e| format!("({e})"))
        .collect();

    // Helpers: every text a definition would repeat becomes a name.
    let table = helpers(seat);
    let mut order: Vec<usize> = (0..table.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(table[i].text.len()));
    let mut used = vec![false; table.len()];
    let mut apply = |part: &mut String| {
        for &i in &order {
            if part.contains(&table[i].text) {
                used[i] = true;
                *part = part.replace(&table[i].text, &table[i].name);
            }
        }
    };
    let mut ranges = ranges;
    ranges.iter_mut().for_each(&mut apply);
    for b in &mut blocks {
        for g in &mut b.groups {
            g.parts.iter_mut().for_each(&mut apply);
        }
    }
    // A support-points helper is defined from the shortness one.
    for i in 0..table.len() {
        if used[i] && table[i].def.contains("_short_pts_") {
            if let Some(j) = table
                .iter()
                .position(|h| table[i].def.contains(&h.name) && h.name != table[i].name)
            {
                used[j] = true;
            }
        }
    }
    // Names. A call's name repeats (two passes): a number tells them apart.
    let mut taken: BTreeMap<String, usize> = BTreeMap::new();
    let mut unique = |base: String| -> String {
        let n = taken.entry(base.clone()).or_insert(0);
        *n += 1;
        if *n == 1 {
            base
        } else {
            format!("{base}_{n}")
        }
    };
    for b in &mut blocks {
        b.groups.iter_mut().for_each(|g| {
            let mut seen = Vec::new();
            g.parts.retain(|p| {
                let new = !seen.contains(p);
                seen.push(p.clone());
                new
            });
        });
        b.groups.retain(|g| !g.parts.is_empty());
        if b.call.is_none() {
            b.name = unique(format!("{w}_other"));
        } else {
            b.name = unique(format!("{w}_{}", call_name(&b.call_text)));
        }
        let single = b.groups.len() == 1;
        let base = b.name.clone();
        for g in &mut b.groups {
            g.name = if single {
                base.clone()
            } else {
                match &g.role {
                    Role::Shows => unique(format!("{base}_shows")),
                    Role::Denies => unique(format!("{base}_denies")),
                    Role::Not(c) => unique(format!("{base}_not_{}", call_name(c))),
                    Role::PassDenial => unique(format!("{base}_pass_denial")),
                    Role::Unread => unique(format!("{base}_unread")),
                    Role::Other => unique(format!("{base}_other")),
                }
            };
        }
    }
    blocks.retain(|b| !b.groups.is_empty());

    // Clauses that two groups both carry are defined once.
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    {
        let mut tally = |parts: &[String]| {
            let mut seen: Vec<&String> = Vec::new();
            for p in parts {
                if !seen.contains(&p) {
                    seen.push(p);
                    *count.entry(p.clone()).or_insert(0) += 1;
                }
            }
        };
        tally(&ranges);
        for b in &blocks {
            for g in &b.groups {
                tally(&g.parts);
            }
        }
    }
    let mut shared: Vec<(String, String)> = Vec::new();
    let mut share = |part: &mut String, shared: &mut Vec<(String, String)>| {
        if count.get(part.as_str()).copied().unwrap_or(0) < 2 {
            return;
        }
        let name = match shared.iter().find(|(_, t)| t == part) {
            Some((n, _)) => n.clone(),
            None => {
                let n = format!("{w}_shared{}", shared.len() + 1);
                shared.push((n.clone(), part.clone()));
                n
            }
        };
        *part = name;
    };
    ranges.iter_mut().for_each(|p| share(p, &mut shared));
    for b in &mut blocks {
        for g in &mut b.groups {
            g.parts.iter_mut().for_each(|p| share(p, &mut shared));
        }
    }

    // Written out.
    let mut lines = vec![format!("# ==== {who} ====")];
    let mut names: Vec<String> = Vec::new();
    let helper_idx: Vec<usize> = (0..table.len()).filter(|&i| used[i]).collect();
    if !helper_idx.is_empty() {
        lines.push(format!("# {who}: helpers"));
        for i in helper_idx {
            lines.push(format!("# {}", helper_comment(&table[i])));
            lines.push(define(&table[i].name, &[table[i].def.clone()]));
        }
    }
    if !shared.is_empty() {
        lines.push(format!("# {who}: clauses several calls carry"));
        for (n, t) in &shared {
            lines.push(define(n, std::slice::from_ref(t)));
        }
    }
    if !ranges.is_empty() {
        let ranges_name = format!("{w}_ranges");
        lines.push(format!("# {who}: HCP and suit lengths known so far"));
        lines.push(define(&ranges_name, &ranges));
        names.push(ranges_name.clone());
    }
    for b in &blocks {
        let head = match b.call {
            Some(c) => {
                let caller = direction_word(crate::seat_at(pos.dealer, c));
                format!(
                    "# {caller}, call {} ({}): {}",
                    c + 1,
                    comment_text(&b.call_text),
                    comment_text(&b.meaning)
                )
            }
            None => format!(
                "# {who}: lines with no call recorded (given knowledge or announced explanations)"
            ),
        };
        lines.push(head.trim_end().trim_end_matches(':').to_string());
        for g in &b.groups {
            let what = match &g.role {
                Role::Shows => "what the call shows".to_string(),
                Role::Denies => "what the call denies".to_string(),
                Role::Not(c) => format!(
                    "not {}: the hand did not qualify for it ({})",
                    comment_text(c),
                    comment_text(&g.meaning)
                ),
                Role::PassDenial => "what the pass denies".to_string(),
                Role::Unread => "five or more in an unread suit bid".to_string(),
                Role::Other => "other".to_string(),
            };
            if b.groups.len() > 1 {
                lines.push(format!("#   {what}"));
            }
            lines.push(define(&g.name, &g.parts));
        }
        if b.groups.len() > 1 {
            let all: Vec<String> = b.groups.iter().map(|g| g.name.clone()).collect();
            lines.push(define(&b.name, &all));
        }
        names.push(b.name.clone());
    }
    if !extra.is_empty() {
        lines.push(format!("# {who}: --seat-extra"));
        lines.push(define(&format!("{w}_extra"), &extra));
        names.push(format!("{w}_extra"));
    }
    SeatBlock { lines, names }
}

// ---------------------------------------------------------------- parsing

#[derive(Debug, Clone, PartialEq)]
enum Expr {
    And(Vec<Expr>),
    Or(Vec<Expr>),
    Not(Box<Expr>),
    Maybe(Box<Expr>),
    Shape(String),
    Cmp(String, Val, Val),
    Range(Val, Val, Val),
    In(Val, Vec<i64>),
    Opaque(String),
    Bool(Val),
}

#[derive(Debug, Clone, PartialEq)]
enum Val {
    Int(i64),
    Neg(Box<Val>),
    Add(Box<Val>, Box<Val>),
    Sub(Box<Val>, Box<Val>),
    Term(String, Option<Vec<String>>),
}

const CMP: [&str; 6] = ["=", "!=", "<", "<=", ">", ">="];

fn cmp_op(op: &str) -> &'static str {
    match op {
        "=" => "==",
        "!=" => "!=",
        "<" => "<",
        "<=" => "<=",
        ">" => ">",
        _ => ">=",
    }
}

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

/// sim_script's `_TOK`: `shape 5-5-x-x`, `..`, two-character operators,
/// single characters, digits, dotted identifiers.
fn tokens(s: &str) -> Result<Vec<String>, String> {
    let b: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    let ident_start = |c: char| c.is_ascii_alphabetic() || c == '_';
    let ident_char = |c: char| c.is_ascii_alphanumeric() || c == '_';
    loop {
        while i < b.len() && b[i].is_whitespace() {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        let rest: String = b[i..].iter().collect();
        // `shape` followed by space and a pattern
        if rest.starts_with("shape") {
            let mut j = i + 5;
            let ws = j;
            while j < b.len() && b[j].is_whitespace() {
                j += 1;
            }
            let pat = j;
            while j < b.len() && (b[j].is_ascii_digit() || b[j] == 'x' || b[j] == '-') {
                j += 1;
            }
            if j > ws && pat > ws && j > pat {
                out.push(b[i..j].iter().collect());
                i = j;
                continue;
            }
        }
        if let Some(two) = ["..", "<=", ">=", "!="]
            .iter()
            .find(|t| rest.starts_with(**t))
        {
            out.push(two.to_string());
            i += 2;
            continue;
        }
        let c = b[i];
        if "(),|!<>=+-".contains(c) {
            out.push(c.to_string());
            i += 1;
        } else if c.is_ascii_digit() {
            let j0 = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            out.push(b[j0..i].iter().collect());
        } else if ident_start(c) {
            let j0 = i;
            while i < b.len() && ident_char(b[i]) {
                i += 1;
            }
            while i + 1 < b.len() && b[i] == '.' && ident_start(b[i + 1]) {
                i += 1;
                while i < b.len() && ident_char(b[i]) {
                    i += 1;
                }
            }
            out.push(b[j0..i].iter().collect());
        } else {
            return Err(format!("cannot read {rest:?}"));
        }
    }
    Ok(out)
}

struct Parser {
    t: Vec<String>,
    i: usize,
}

impl Parser {
    fn new(s: &str) -> Result<Parser, String> {
        Ok(Parser {
            t: tokens(s)?,
            i: 0,
        })
    }

    fn peek(&self, k: usize) -> Option<&str> {
        self.t.get(self.i + k).map(String::as_str)
    }

    fn take(&mut self, want: Option<&str>) -> Result<String, String> {
        match self.peek(0) {
            Some(tok) if want.is_none_or(|w| w == tok) => {
                let tok = tok.to_string();
                self.i += 1;
                Ok(tok)
            }
            other => Err(format!("expected {want:?}, found {other:?}")),
        }
    }

    fn parse(&mut self) -> Result<Expr, String> {
        let e = self.conj()?;
        if self.peek(0).is_some() {
            return Err(format!("trailing {:?}", &self.t[self.i..]));
        }
        Ok(e)
    }

    fn conj(&mut self) -> Result<Expr, String> {
        let mut items = vec![self.disj()?];
        while self.peek(0) == Some(",") {
            self.take(None)?;
            items.push(self.disj()?);
        }
        Ok(if items.len() == 1 {
            items.pop().unwrap()
        } else {
            Expr::And(items)
        })
    }

    fn disj(&mut self) -> Result<Expr, String> {
        let mut items = vec![self.unary()?];
        while self.peek(0) == Some("|") {
            self.take(None)?;
            items.push(self.unary()?);
        }
        Ok(if items.len() == 1 {
            items.pop().unwrap()
        } else {
            Expr::Or(items)
        })
    }

    fn unary(&mut self) -> Result<Expr, String> {
        match self.peek(0) {
            Some("!") => {
                self.take(None)?;
                Ok(Expr::Not(Box::new(self.unary()?)))
            }
            Some("maybe") => {
                self.take(None)?;
                Ok(Expr::Maybe(Box::new(self.unary()?)))
            }
            Some("(") => {
                self.take(None)?;
                let e = self.conj()?;
                self.take(Some(")"))?;
                Ok(e)
            }
            Some(tok) if tok.starts_with("shape") => {
                let tok = self.take(None)?;
                let pat = tok
                    .split_whitespace()
                    .nth(1)
                    .ok_or_else(|| format!("{tok:?} has no pattern"))?;
                Ok(Expr::Shape(pat.to_string()))
            }
            _ => self.comparison(),
        }
    }

    fn comparison(&mut self) -> Result<Expr, String> {
        let lhs = self.arith()?;
        let tok = self.peek(0).map(str::to_string);
        match tok.as_deref() {
            Some(op) if CMP.contains(&op) => {
                self.take(None)?;
                let rhs = self.arith()?;
                if op == "=" && self.peek(0) == Some("..") {
                    self.take(None)?;
                    let hi = self.arith()?;
                    return Ok(Expr::Range(lhs, rhs, hi));
                }
                Ok(Expr::Cmp(op.to_string(), lhs, rhs))
            }
            Some("in") => {
                self.take(None)?;
                let first = self.take(None)?;
                let mut vals = vec![first
                    .parse::<i64>()
                    .map_err(|_| format!("invalid literal {first:?}"))?];
                while self.peek(0) == Some("|") && self.peek(1).is_some_and(is_digits) {
                    self.take(None)?;
                    vals.push(self.take(None)?.parse().unwrap());
                }
                Ok(Expr::In(lhs, vals))
            }
            Some("is") => {
                self.take(None)?;
                let neg = if self.peek(0) == Some("not") {
                    self.take(None)?;
                    "not "
                } else {
                    ""
                };
                let what = self.take(None)?;
                Ok(Expr::Opaque(format!("is {neg}{what}")))
            }
            _ => Ok(Expr::Bool(lhs)),
        }
    }

    fn arith(&mut self) -> Result<Val, String> {
        let mut e = self.atom()?;
        while matches!(self.peek(0), Some("+") | Some("-")) {
            let op = self.take(None)?;
            let rhs = self.atom()?;
            e = if op == "+" {
                Val::Add(Box::new(e), Box::new(rhs))
            } else {
                Val::Sub(Box::new(e), Box::new(rhs))
            };
        }
        Ok(e)
    }

    fn atom(&mut self) -> Result<Val, String> {
        let tok = self.take(None)?;
        if tok == "-" {
            return Ok(Val::Neg(Box::new(self.atom()?)));
        }
        if is_digits(&tok) {
            return Ok(Val::Int(tok.parse().map_err(|_| format!("{tok:?}"))?));
        }
        let mut args = None;
        if self.peek(0) == Some("(") {
            self.take(None)?;
            let mut a = Vec::new();
            while self.peek(0) != Some(")") {
                a.push(self.take(None)?);
                if self.peek(0) == Some(",") {
                    self.take(None)?;
                }
            }
            self.take(Some(")"))?;
            args = Some(a);
        }
        Ok(Val::Term(tok, args))
    }
}

// ------------------------------------------------------------ translation

/// A term dealer3 cannot say.
struct Fallback(String);

struct Translator {
    w: &'static str,
    missing: Vec<String>,
}

fn is_suit(x: &str) -> bool {
    matches!(x, "S" | "H" | "D" | "C")
}

impl Translator {
    fn new(seat: usize) -> Translator {
        Translator {
            w: SEAT_WORDS[seat],
            missing: Vec::new(),
        }
    }

    fn len(&self, s: char) -> String {
        format!("{}({})", suit_word(s), self.w)
    }

    fn lp(&self) -> String {
        let parts: Vec<String> = SUITS
            .iter()
            .map(|&s| {
                let l = self.len(s);
                format!("({l} > 4 ? {l} - 4 : 0)")
            })
            .collect();
        format!("({})", parts.join(" + "))
    }

    /// Shortness points (5/3/1 for a void/singleton/doubleton) in the
    /// suits other than `trump`, as one parenthesized sum.
    fn shortness(&self, trump: char) -> String {
        let sh: Vec<String> = SUITS
            .iter()
            .filter(|&&s| s != trump)
            .map(|&s| {
                let l = self.len(s);
                format!("({l} == 0 ? 5 : ({l} == 1 ? 3 : ({l} == 2 ? 1 : 0)))")
            })
            .collect();
        format!("({})", sh.join(" + "))
    }

    /// HCP + shortness capped by the trumps held, `trump` the suit.
    fn tp(&self, trump: char) -> String {
        let (w, sh, lx) = (self.w, self.shortness(trump), self.len(trump));
        format!("(hcp({w}) + ({sh} < {lx} ? {sh} : {lx}))")
    }

    fn count_ge(&self, k: i64) -> String {
        let parts: Vec<String> = SUITS
            .iter()
            .map(|&s| format!("({} >= {k})", self.len(s)))
            .collect();
        format!("({})", parts.join(" + "))
    }

    fn value(&self, e: &Val) -> Result<String, Fallback> {
        let w = self.w;
        let (name, args) = match e {
            Val::Int(i) => return Ok(i.to_string()),
            Val::Neg(x) => return Ok(format!("(0 - {})", self.value(x)?)),
            Val::Add(a, b) => return Ok(format!("({} + {})", self.value(a)?, self.value(b)?)),
            Val::Sub(a, b) => return Ok(format!("({} - {})", self.value(a)?, self.value(b)?)),
            Val::Term(n, a) => (n.strip_prefix("me.").unwrap_or(n), a),
        };
        match args {
            None => {
                if is_suit(name) {
                    return Ok(self.len(name.chars().next().unwrap()));
                }
                match name {
                    "hcp" | "controls" | "losers" | "tens" => return Ok(format!("{name}({w})")),
                    "length_points" => return Ok(self.lp()),
                    // HCP + 1/2 a ten + a card beyond four, whole part
                    "points" => return Ok(format!("(hcp({w}) + {} + tens({w}) / 2)", self.lp())),
                    // HCP + 1/2 a card beyond four, whole part
                    "suit_points" => return Ok(format!("(hcp({w}) + {} / 2)", self.lp())),
                    _ => {}
                }
            }
            Some(a) if a.len() == 1 => {
                let x = a[0].as_str();
                if name == "keycards" && x == "N" {
                    return Ok(format!("aces({w})"));
                }
                if is_suit(x) {
                    let sw = suit_word(x.chars().next().unwrap());
                    match name {
                        "keycards" => return Ok(format!("(aces({w}) + kings({w}, {sw}))")),
                        "top5" => return Ok(format!("top5({w}, {sw})")),
                        // A, K, Q held
                        "quality" => return Ok(format!("top3({w}, {sw})")),
                        // HCP + shortness (5/3/1) capped by the trumps held
                        "tp" => return Ok(self.tp(x.chars().next().unwrap())),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        Err(Fallback(match args {
            Some(a) => format!("{name}({})", a.join(",")),
            None => name.to_string(),
        }))
    }

    /// The rank-th longest suit (1 longest, 2 second, 4 shortest) against k.
    fn rank_cmp(&self, rank: i64, op: &str, k: i64) -> String {
        let ge = |n: i64| format!("({} >= {rank})", self.count_ge(n));
        match op {
            ">=" => ge(k),
            ">" => ge(k + 1),
            "<=" => format!("!{}", ge(k + 1)),
            "<" => format!("!{}", ge(k)),
            "=" => format!("({} && !{})", ge(k), ge(k + 1)),
            _ => format!("!({} && !{})", ge(k), ge(k + 1)),
        }
    }

    fn boolean(&self, e: &Expr) -> Result<String, Fallback> {
        let w = self.w;
        match e {
            Expr::Cmp(_, lhs, _) | Expr::Range(lhs, _, _) => {
                if let Val::Term(name, None) = lhs {
                    let rank = match name.as_str() {
                        "longest" => Some(1),
                        "second_longest" => Some(2),
                        "shortest" => Some(4),
                        _ => None,
                    };
                    if let Some(r) = rank {
                        return match e {
                            Expr::Range(_, Val::Int(lo), Val::Int(hi)) => Ok(format!(
                                "({} && {})",
                                self.rank_cmp(r, ">=", *lo),
                                self.rank_cmp(r, "<=", *hi)
                            )),
                            Expr::Cmp(op, _, Val::Int(k)) => Ok(self.rank_cmp(r, op, *k)),
                            _ => Err(Fallback(name.clone())),
                        };
                    }
                }
                match e {
                    Expr::Range(v, lo, hi) => {
                        let v = self.value(v)?;
                        Ok(format!(
                            "({v} >= {} && {v} <= {})",
                            self.value(lo)?,
                            self.value(hi)?
                        ))
                    }
                    Expr::Cmp(op, a, b) => Ok(format!(
                        "({} {} {})",
                        self.value(a)?,
                        cmp_op(op),
                        self.value(b)?
                    )),
                    _ => unreachable!(),
                }
            }
            Expr::In(v, xs) => {
                let v = self.value(v)?;
                let parts: Vec<String> = xs.iter().map(|x| format!("{v} == {x}")).collect();
                Ok(format!("({})", parts.join(" || ")))
            }
            Expr::Shape(p) => match shape_patterns(p) {
                None => Err(Fallback(format!("shape {p}"))),
                Some(pats) if pats.is_empty() => Ok("0".to_string()),
                Some(pats) => {
                    let any: Vec<String> = pats.iter().map(|p| format!("any {p}")).collect();
                    Ok(format!("shape({w}, {})", any.join(" + ")))
                }
            },
            Expr::Bool(Val::Term(name, args)) => {
                let name = name.strip_prefix("me.").unwrap_or(name);
                match (name, args) {
                    ("balanced", None) => return Ok(format!("shape({w}, {BAL_SHAPES})")),
                    ("semibalanced", None) => {
                        let parts: Vec<String> = SUITS
                            .iter()
                            .map(|&s| {
                                let l = self.len(s);
                                format!("{l} >= 2 && {l} <= 6")
                            })
                            .collect();
                        return Ok(format!("({})", parts.join(" && ")));
                    }
                    // sim_script tests `args[0] in "AKQJT"`, a substring test
                    ("has", Some(a))
                        if a.len() == 2 && is_suit(&a[1]) && "AKQJT".contains(a[0].as_str()) =>
                    {
                        return Ok(format!("hascard({w}, {}{})", a[0], a[1]));
                    }
                    ("stop", Some(a)) if a.len() == 1 && is_suit(&a[0]) => {
                        let s = a[0].chars().next().unwrap();
                        let (sw, n) = (suit_word(s), self.len(s));
                        return Ok(format!(
                            "(aces({w}, {sw}) >= 1 || (kings({w}, {sw}) >= 1 && {n} >= 2) || \
                             (queens({w}, {sw}) >= 1 && {n} >= 3) || (jacks({w}, {sw}) >= 1 && {n} >= 4))"
                        ));
                    }
                    _ => {}
                }
                Err(Fallback(match args {
                    Some(a) => format!("{name}({})", a.join(",")),
                    None => name.to_string(),
                }))
            }
            Expr::Opaque(t) => Err(Fallback(t.clone())),
            Expr::Bool(_) => Err(Fallback("bool".into())),
            _ => Err(Fallback("expr".into())),
        }
    }

    /// `e` in dealer3, an untranslatable atom relaxed by its polarity ("1"
    /// where required, "0" where excluded): implied by the real one.
    fn expr(&mut self, e: &Expr, positive: bool) -> String {
        match e {
            Expr::Not(x) => {
                let inner = self.expr(x, !positive);
                match inner.as_str() {
                    "1" => "0".into(),
                    "0" => "1".into(),
                    _ => format!("!({inner})"),
                }
            }
            Expr::Maybe(_) => {
                self.missing.push("maybe".into());
                if positive { "1" } else { "0" }.into()
            }
            Expr::And(xs) | Expr::Or(xs) => {
                let and = matches!(e, Expr::And(_));
                let parts: Vec<String> = xs.iter().map(|x| self.expr(x, positive)).collect();
                let (absorb, unit) = if and { ("0", "1") } else { ("1", "0") };
                if parts.iter().any(|p| p == absorb) {
                    return absorb.into();
                }
                let parts: Vec<String> = parts.into_iter().filter(|p| p != unit).collect();
                match parts.len() {
                    0 => unit.into(),
                    1 => parts.into_iter().next().unwrap(),
                    _ => format!("({})", parts.join(if and { " && " } else { " || " })),
                }
            }
            _ => match self.boolean(e) {
                Ok(s) => s,
                Err(Fallback(f)) => {
                    self.missing.push(f);
                    if positive { "1" } else { "0" }.into()
                }
            },
        }
    }

    /// One `shown` line: its dealer3 expression ("1" when nothing is left)
    /// and the terms that fell back.
    fn clause(&mut self, text: &str) -> (String, Vec<String>) {
        self.missing.clear();
        let tree = match Parser::new(text).and_then(|mut p| p.parse()) {
            Ok(t) => t,
            Err(err) => return ("1".into(), vec![format!("unparsed: {err}")]),
        };
        let e = self.expr(&tree, true);
        (e, std::mem::take(&mut self.missing))
    }
}

/// bidspec's `shape 5-5-x-x` / `shape 4333` (the distribution sorted
/// longest first) as the dealer3 `any` patterns it admits; `None` when a
/// pattern would need a suit of ten or more (dealer3 patterns are one digit
/// a suit) or the pattern does not read.
pub fn shape_patterns(pattern: &str) -> Option<Vec<String>> {
    let parts: Vec<String> = if pattern.contains('-') {
        pattern.split('-').map(str::to_string).collect()
    } else {
        pattern.chars().map(|c| c.to_string()).collect()
    };
    if parts.len() != 4 || parts.iter().any(|p| p != "x" && !is_digits(p)) {
        return None;
    }
    let mut out = Vec::new();
    for a in (0..=13i32).rev() {
        for b in (0..=a.min(13 - a)).rev() {
            for c in (0..=b.min(13 - a - b)).rev() {
                let d = 13 - a - b - c;
                if d > c || d < 0 {
                    continue;
                }
                let dist = [a, b, c, d];
                if parts
                    .iter()
                    .zip(dist)
                    .all(|(p, v)| p == "x" || p.parse::<i32>().ok() == Some(v))
                {
                    if dist.iter().any(|&x| x > 9) {
                        return None;
                    }
                    out.push(dist.iter().map(|x| x.to_string()).collect());
                }
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(seat: usize, text: &str) -> (String, Vec<String>) {
        Translator::new(seat).clause(text)
    }

    #[test]
    fn tokens_read_shapes_ranges_and_dotted_names() {
        assert_eq!(
            tokens("shape 5-5-x-x, hcp=10..12, me.hcp>=3").unwrap(),
            vec![
                "shape 5-5-x-x",
                ",",
                "hcp",
                "=",
                "10",
                "..",
                "12",
                ",",
                "me.hcp",
                ">=",
                "3"
            ]
        );
        assert!(tokens("hcp >= 3 ;").is_err());
    }

    #[test]
    fn lengths_and_hcp_translate() {
        assert_eq!(one(0, "S>=5").0, "(spades(north) >= 5)");
        assert_eq!(
            one(1, "hcp=10..12").0,
            "(hcp(east) >= 10 && hcp(east) <= 12)"
        );
        assert_eq!(one(2, "D>C").0, "(diamonds(south) > clubs(south))");
        assert_eq!(
            one(3, "H in 2|5").0,
            "(hearts(west) == 2 || hearts(west) == 5)"
        );
    }

    #[test]
    fn an_untranslatable_term_relaxes_by_polarity() {
        // required: true, so the clause drops out
        let (e, missing) = one(0, "wasted_hcp>=3");
        assert_eq!(e, "1");
        assert_eq!(missing, vec!["wasted_hcp"]);
        // excluded: false under the not, so the whole negation is true
        let (e, _) = one(0, "!(quick_tricks>=2 | S>=5)");
        assert_eq!(e, "!((spades(north) >= 5))");
        assert_eq!(one(0, "!(quick_tricks>=2, S>=5)").0, "1");
        // in a disjunction a required unknown makes the whole thing true
        assert_eq!(one(0, "S>=5 | quick_tricks>=2").0, "1");
    }

    #[test]
    fn shapes_expand_to_any_patterns() {
        assert_eq!(shape_patterns("5-5-x-x").unwrap(), vec!["5530", "5521"]);
        assert_eq!(shape_patterns("4333").unwrap(), vec!["4333"]);
        assert_eq!(shape_patterns("x-x-x-x"), None);
    }

    #[test]
    fn ranges_condition_a_seat() {
        let k = SeatInfo {
            hcp: (15, 17),
            len: [(2, 5), (2, 5), (2, 4), (2, 4)],
            balanced: Some(true),
            shown: vec![],
            src: vec![],
        };
        assert_eq!(
            range_conditions(0, &k),
            vec![
                "hcp(north) >= 15",
                "hcp(north) <= 17",
                "spades(north) >= 2",
                "spades(north) <= 4",
                "hearts(north) >= 2",
                "hearts(north) <= 4",
                "diamonds(north) >= 2",
                "diamonds(north) <= 5",
                "clubs(north) >= 2",
                "clubs(north) <= 5",
                "shape(north, any 4333 + any 4432 + any 5332)",
            ]
        );
    }
}
