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
}

impl Default for SeatInfo {
    fn default() -> Self {
        SeatInfo {
            hcp: (0, 37),
            len: [(0, 13); 4],
            balanced: None,
            shown: Vec::new(),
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
        if expr != "1" {
            parts.push(expr.clone());
        }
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

/// The `predeal` and `condition` of a position's script. `conds` per seat
/// N E S W (ours is ignored); `extra` text (fragments) goes first.
pub fn build(
    hand: &bridge_types::Hand,
    seat: usize,
    conds: &[Vec<String>; 4],
    extra: &str,
) -> String {
    let us = SEAT_WORDS[seat];
    let pbn = hand.to_pbn();
    let holdings: Vec<&str> = pbn.split('.').collect();
    let held: Vec<String> = SUITS
        .iter()
        .zip(&holdings)
        .filter(|(_, h)| !h.is_empty())
        .map(|(s, h)| format!("{s}{h}"))
        .collect();
    let mut lines = Vec::new();
    if !extra.trim().is_empty() {
        lines.push(extra.trim_end().to_string());
        lines.push(String::new());
    }
    lines.push(format!("predeal {us} {}", held.join(", ")));
    let mut parts = Vec::new();
    for (s, h) in SUITS.iter().zip(&holdings) {
        // a void: predeal leaves it open, so pin our lengths
        if h.is_empty() {
            parts.push(format!("{}({us}) == 0", suit_word(*s)));
        }
    }
    for (i, c) in conds.iter().enumerate() {
        if i != seat && !c.is_empty() {
            parts.push(format!("({})", c.join(" and ")));
        }
    }
    lines.push(format!(
        "condition {}",
        if parts.is_empty() {
            "1".to_string()
        } else {
            parts.join("\n    and ")
        }
    ));
    lines.join("\n") + "\n"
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
                        "tp" => {
                            let xs = x.chars().next().unwrap();
                            let sh: Vec<String> = SUITS
                                .iter()
                                .filter(|&&s| s != xs)
                                .map(|&s| {
                                    let l = self.len(s);
                                    format!("({l} == 0 ? 5 : ({l} == 1 ? 3 : ({l} == 2 ? 1 : 0)))")
                                })
                                .collect();
                            let sh = sh.join(" + ");
                            let lx = self.len(xs);
                            return Ok(format!("(hcp({w}) + (({sh}) < {lx} ? ({sh}) : {lx}))"));
                        }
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

    #[test]
    fn the_script_predeals_our_hand_and_pins_a_void() {
        let hand = bridge_types::Hand::from_pbn("AKJ32.-.AQ54.K932").unwrap();
        let mut conds: [Vec<String>; 4] = Default::default();
        conds[2] = vec!["hcp(south) >= 6".into()];
        let s = build(&hand, 0, &conds, "");
        assert_eq!(
            s,
            "predeal north SAKJ32, DAQ54, CK932\ncondition hearts(north) == 0\n    and (hcp(south) >= 6)\n"
        );
    }
}
