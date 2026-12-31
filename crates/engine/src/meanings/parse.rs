//! A heuristic reading of an opponent's announced meaning ("5+ spades,
//! 11-21 HCP", "Game-forcing, 22+ HCP or 9+ playing tricks", "transfer to
//! hearts"): what it says about the hand, as conditions in the rule
//! language (`hcp=15..17`, `S>=5`, `balanced`) and two flags, artificial
//! and forcing. It is not a grammar: it picks out the pieces Brill's seat
//! API names as the ones that carry (rusty-seat-service docs/seat-api.txt
//! section 5): suit lengths, HCP ranges, balanced, and the words
//! *artificial*, *forcing*, *game forcing* and *transfer*. What it cannot
//! place it leaves out, so a text it does not understand says nothing.
//! EPBot's explanations (BBA, and BEN, which asks EPBot) write a maximum
//! with a trailing dash, "11- HCP" and "6-!H"; that is read too.
//!
//! Soundness over coverage: a clause that asks ("asks for a 4-card
//! major") says nothing; a choice ("22+ HCP or 9+ playing tricks", "11-13
//! balanced or 10-12 unbalanced", "..., or balanced 11-13") is read as the
//! hull of its alternatives, so only what holds either way; a denial ("no
//! 4-card major", "under three spades") is a maximum; one count of two
//! suits ("five or more hearts and clubs") is each suit's; and a range
//! that is partner's ("opposite the 18-19 2NT rebid", "raise of partner's
//! 5+ hearts") or a suit's points ("10+ pts in !S") is not read as the
//! caller's (gap hunt 2026-12-24).

use super::expr;
use crate::knowledge::Range;
use crate::position::Forcing;
use bridge_types::{Call, Strain};

/// What an announced meaning says. Suits by index C D H S.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parsed {
    pub hcp: Option<Range>,
    /// Total points (`points`): "total points" only; plain "points" are
    /// HCP.
    pub points: Option<Range>,
    pub len: [Option<Range>; 4],
    pub balanced: Option<bool>,
    pub artificial: bool,
    pub forcing: Forcing,
}

const SUIT_LETTERS: [&str; 4] = ["C", "D", "H", "S"];
const MAX_HCP: i32 = 37;

impl Parsed {
    /// Nothing read.
    pub fn is_empty(&self) -> bool {
        *self == Parsed::default()
    }

    /// What the text says about the hand, as rule-language conditions
    /// (`hcp=15..17`, `S>=5`, `C<=1`, `balanced`, `!balanced`).
    pub fn conditions(&self) -> Vec<String> {
        let mut out = Vec::new();
        let range = |name: &str, r: Range, max: i32, out: &mut Vec<String>| {
            if r.lo == r.hi {
                out.push(format!("{name}={}", r.lo));
            } else if r.lo <= 0 && r.hi < max {
                out.push(format!("{name}<={}", r.hi));
            } else if r.hi >= max && r.lo > 0 {
                out.push(format!("{name}>={}", r.lo));
            } else if r.lo > 0 || r.hi < max {
                out.push(format!("{name}={}..{}", r.lo, r.hi));
            }
        };
        if let Some(r) = self.hcp {
            range("hcp", r, MAX_HCP, &mut out);
        }
        if let Some(r) = self.points {
            range("points", r, MAX_HCP + 13, &mut out);
        }
        for s in (0..4).rev() {
            if let Some(r) = self.len[s] {
                range(SUIT_LETTERS[s], r, 13, &mut out);
            }
        }
        match self.balanced {
            Some(true) => out.push("balanced".into()),
            Some(false) => out.push("!balanced".into()),
            None => {}
        }
        out
    }

    /// The ranges widened by `hcp` points (HCP and total points) and `len`
    /// cards each way: a stated range read as soft (`Engine::
    /// with_soft_meanings`). An open end stays open. `(0, 0)` changes
    /// nothing.
    pub fn widened(mut self, (hcp, len): (i32, i32)) -> Parsed {
        let widen = |r: Option<Range>, by: i32, max: i32| {
            r.map(|r| {
                Range::new(
                    if r.lo > 0 { (r.lo - by).max(0) } else { 0 },
                    if r.hi < max {
                        (r.hi + by).min(max)
                    } else {
                        r.hi
                    },
                )
            })
        };
        if hcp > 0 {
            self.hcp = widen(self.hcp, hcp, MAX_HCP);
            self.points = widen(self.points, hcp, MAX_HCP + 13);
        }
        if len > 0 {
            for s in 0..4 {
                self.len[s] = widen(self.len[s], len, 13);
            }
        }
        self
    }

    /// The conditions and flags in one line, for a trace.
    pub fn summary(&self) -> String {
        let mut parts = self.conditions();
        if self.artificial {
            parts.push("artificial".into());
        }
        match self.forcing {
            Forcing::Round => parts.push("forcing".into()),
            Forcing::Game => parts.push("game forcing".into()),
            Forcing::None => {}
        }
        parts.join(", ")
    }

    fn narrow(slot: &mut Option<Range>, r: Range, conflict: &mut bool) {
        let merged = match *slot {
            Some(old) => old.intersect(r),
            None => r,
        };
        if merged.is_empty() {
            *conflict = true;
        } else {
            *slot = Some(merged);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(i32),
    Plus,
    Dash,
    Slash,
    Le,
    Lt,
    Ge,
    Gt,
    Word(String),
}

fn number_word(w: &str) -> Option<i32> {
    Some(match w {
        "two" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        "ten" => 10,
        "eleven" => 11,
        "twelve" => 12,
        "thirteen" => 13,
        "fourteen" => 14,
        "fifteen" => 15,
        "sixteen" => 16,
        "seventeen" => 17,
        "eighteen" => 18,
        "nineteen" => 19,
        "twenty" => 20,
        _ => return None,
    })
}

/// A suit named by a word (`spades`, `spade`, a symbol written out), by
/// index C D H S.
fn suit_word(w: &str) -> Option<usize> {
    Some(match w {
        "clubs" | "club" | "♣" => 0,
        "diamonds" | "diamond" | "♦" => 1,
        "hearts" | "heart" | "♥" => 2,
        "spades" | "spade" | "♠" => 3,
        _ => return None,
    })
}

fn suit_letter(w: &str) -> Option<usize> {
    Some(match w {
        "c" => 0,
        "d" => 1,
        "h" => 2,
        "s" => 3,
        _ => return None,
    })
}

/// Lower case, the symbols and BBO's `!S` markup as suit words, dashes as
/// `-`, then split into clauses.
fn clauses(text: &str) -> Vec<String> {
    let mut s = String::with_capacity(text.len() + 16);
    let mut chars = text.chars().peekable();
    // A suit symbol right after a digit is a bid (`2♠` is 2S); anywhere
    // else (`5+♠`, `5+ ♠`) it is the suit.
    // (`4-5♥` is a length: a range ends there.)
    let suit = |s: &mut String, letter: &str, name: &str| {
        let head = s.trim_end_matches(|c: char| c.is_ascii_digit());
        let bid =
            head.len() < s.len() && s.len() - head.len() == 1 && !head.ends_with(['-', '/', '+']);
        if bid {
            s.push_str(letter);
            s.push(' ');
        } else {
            s.push(' ');
            s.push_str(name);
            s.push(' ');
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '♠' | '♤' => suit(&mut s, "s", "spades"),
            '♥' | '♡' => suit(&mut s, "h", "hearts"),
            '♦' | '♢' => suit(&mut s, "d", "diamonds"),
            '♣' | '♧' => suit(&mut s, "c", "clubs"),
            '!' => match chars.peek().map(|c| c.to_ascii_lowercase()) {
                Some(l @ ('s' | 'h' | 'd' | 'c'))
                    if !chars.clone().nth(1).is_some_and(|n| n.is_alphabetic()) =>
                {
                    chars.next();
                    let (letter, name) = match l {
                        's' => ("s", "spades"),
                        'h' => ("h", "hearts"),
                        'd' => ("d", "diamonds"),
                        _ => ("c", "clubs"),
                    };
                    suit(&mut s, letter, name);
                }
                _ => s.push(' '),
            },
            '–' | '—' | '‒' | '−' => s.push('-'),
            '≥' => s.push_str(" >= "),
            '≤' => s.push_str(" <= "),
            '&' => s.push_str(" and "),
            '’' => s.push('\''),
            c => s.extend(c.to_lowercase()),
        }
    }
    // "singleton or void" is one thing, not a choice.
    let s = s
        .replace("singleton or void", "short")
        .replace("void or singleton", "short")
        .replace("semi-balanced", "semibalanced")
        .replace("semi balanced", "semibalanced")
        .replace("semi-forcing", "semiforcing")
        .replace("non-forcing", "nonforcing")
        .replace("not forcing", "nonforcing")
        .replace("game-forcing", "game forcing")
        .replace("game-force", "game forcing")
        .replace("forcing to game", "game forcing");
    s.split([';', ',', '.', ':', '(', ')', '[', ']', '\n'])
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .map(str::to_string)
        .collect()
}

fn tokens(clause: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let chars: Vec<char> = clause.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            let mut n = 0i32;
            while i < chars.len() && chars[i].is_ascii_digit() {
                n = n
                    .saturating_mul(10)
                    .saturating_add(chars[i] as i32 - '0' as i32);
                i += 1;
            }
            out.push(Tok::Num(n));
            continue;
        }
        if c.is_alphabetic() {
            let mut w = String::new();
            while i < chars.len() && (chars[i].is_alphabetic() || chars[i] == '\'') {
                w.push(chars[i]);
                i += 1;
            }
            match number_word(&w) {
                Some(n) => out.push(Tok::Num(n)),
                None => out.push(Tok::Word(w)),
            }
            continue;
        }
        let next = chars.get(i + 1).copied();
        match (c, next) {
            ('+', _) => out.push(Tok::Plus),
            ('-', _) => out.push(Tok::Dash),
            ('/', _) => out.push(Tok::Slash),
            ('<', Some('=')) => {
                out.push(Tok::Le);
                i += 1;
            }
            ('>', Some('=')) => {
                out.push(Tok::Ge);
                i += 1;
            }
            ('<', _) => out.push(Tok::Lt),
            ('>', _) => out.push(Tok::Gt),
            _ => {}
        }
        i += 1;
    }
    out
}

fn word<'a>(t: Option<&'a Tok>) -> Option<&'a str> {
    match t {
        Some(Tok::Word(w)) => Some(w.as_str()),
        _ => None,
    }
}

/// What a quantity is of.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Unit {
    Hcp,
    Points,
    Suit(usize),
    Majors,
    Minors,
    /// Something the text names that we do not read (keycards, tricks,
    /// support points, "a suit").
    Other,
    /// Nothing named: a bare range.
    None,
}

/// A quantity at `toks[i..]`: its range, whether it was written with a
/// `+` or a range (so a suit letter after it is a length, not a bid), and
/// where it ends.
fn quantity(toks: &[Tok], i: usize) -> Option<(Range, bool, usize)> {
    let w = |k: usize| word(toks.get(k));
    let n = |k: usize| match toks.get(k) {
        Some(Tok::Num(v)) => Some(*v),
        _ => None,
    };
    // Prefixed bounds: max 9, at most 9, up to 9, <= 9, less than 10,
    // under 10.
    let prefixed = match (toks.get(i), w(i), w(i + 1)) {
        (Some(Tok::Le), _, _) => Some((1, false, false)),
        (Some(Tok::Lt), _, _) => Some((1, false, true)),
        (Some(Tok::Ge), _, _) => Some((1, true, false)),
        (Some(Tok::Gt), _, _) => Some((1, true, true)),
        (_, Some("max" | "maximum"), _) => Some((1, false, false)),
        (_, Some("min" | "minimum"), _) => Some((1, true, false)),
        (_, Some("at"), Some("most")) => Some((2, false, false)),
        (_, Some("at"), Some("least")) => Some((2, true, false)),
        (_, Some("up"), Some("to")) => Some((2, false, false)),
        (_, Some("less" | "fewer"), Some("than")) => Some((2, false, true)),
        // "under 10 points", "below 12 HCP": a top, not the number.
        (_, Some("under" | "below"), _) => Some((1, false, true)),
        (_, Some("more"), Some("than")) => Some((2, true, true)),
        _ => None,
    };
    if let Some((skip, floor, strict)) = prefixed {
        let v = n(i + skip)?;
        let r = match (floor, strict) {
            (true, false) => Range::new(v, i32::MAX),
            (true, true) => Range::new(v + 1, i32::MAX),
            (false, false) => Range::new(0, v),
            (false, true) => Range::new(0, v - 1),
        };
        return Some((r, true, i + skip + 1));
    }
    let a = n(i)?;
    match (toks.get(i + 1), n(i + 2)) {
        (Some(Tok::Plus), _) => Some((Range::new(a, i32::MAX), true, i + 2)),
        (Some(Tok::Dash | Tok::Slash), Some(b)) if b >= a => Some((Range::new(a, b), true, i + 3)),
        // EPBot's maximum, a trailing dash: "11- HCP", "6-!H" (at most
        // six hearts). Not "4-card", where the dash joins the length to
        // its word.
        (Some(Tok::Dash), None) if !matches!(w(i + 2), Some("card" | "cards")) => {
            Some((Range::new(0, a), true, i + 2))
        }
        (Some(Tok::Word(o)), Some(b)) if (o == "to" || o == "or") && b >= a => {
            Some((Range::new(a, b), true, i + 3))
        }
        (Some(Tok::Word(o)), _) if o == "or" => match (w(i + 2), w(i + 3)) {
            (Some("more" | "longer" | "better"), _) => Some((Range::new(a, i32::MAX), true, i + 3)),
            (Some("less" | "fewer"), _) => Some((Range::new(0, a), true, i + 3)),
            _ => Some((Range::point(a), false, i + 1)),
        },
        _ => Some((Range::point(a), false, i + 1)),
    }
}

/// The unit after a quantity, from `toks[j..]`, and where it ends.
fn unit(toks: &[Tok], mut j: usize, written_as_length: bool) -> (Unit, usize) {
    let w = |k: usize| word(toks.get(k));
    // "4-card", "5 cards", "6+ card suit": the length's own word.
    let mut card = false;
    if toks.get(j) == Some(&Tok::Dash) && matches!(w(j + 1), Some("card" | "cards")) {
        j += 2;
        card = true;
    } else if matches!(w(j), Some("card" | "cards")) {
        j += 1;
        card = true;
    }
    while matches!(w(j), Some("in" | "of" | "the" | "a")) {
        j += 1;
    }
    match w(j) {
        Some("hcp" | "hp" | "hcps") => (Unit::Hcp, j + 1),
        Some("high") if matches!(w(j + 1), Some("card" | "cards")) => (Unit::Hcp, j + 3),
        // "4 total aces, 4 total kings" count cards, not points.
        Some("total")
            if matches!(
                w(j + 1),
                Some(
                    "aces"
                        | "ace"
                        | "kings"
                        | "king"
                        | "queens"
                        | "queen"
                        | "keycards"
                        | "keycard"
                        | "tricks"
                        | "losers"
                        | "controls"
                )
            ) =>
        {
            (Unit::Other, j + 1)
        }
        Some("total" | "tp") => (Unit::Points, j + 1),
        Some("support" | "dummy" | "playing") => (Unit::Other, j + 1),
        // "15-17p": the European shorthand counts high cards.
        Some("p") if !card => (Unit::Hcp, j + 1),
        // Plain "points" are high-card points unless qualified (total,
        // support, dummy, playing; Rick, 2026-11-20): "15-17 points" is
        // the HCP most players mean by it.
        // Brill's "17+ pts in !S": points counted in one suit.
        Some("points" | "pts" | "pt" | "point") if w(j + 1) == Some("in") => (Unit::Other, j + 1),
        Some("points" | "pts" | "pt" | "point") if !card => (Unit::Hcp, j + 1),
        Some("majors" | "major") if w(j) == Some("majors") => (Unit::Majors, j + 1),
        Some("minors") => (Unit::Minors, j + 1),
        Some(x) => {
            if let Some(s) = suit_word(x) {
                return (Unit::Suit(s), j + 1);
            }
            if let Some(s) = suit_letter(x) {
                // "5+S" is a length; "4C" alone is a bid.
                if written_as_length || card {
                    return (Unit::Suit(s), j + 1);
                }
                return (Unit::Other, j + 1);
            }
            if card
                || matches!(
                    x,
                    "keycards"
                        | "keycard"
                        | "aces"
                        | "ace"
                        | "kings"
                        | "tricks"
                        | "playing"
                        | "losers"
                        | "controls"
                        | "suit"
                        | "suits"
                        | "major"
                        | "minor"
                )
            {
                (Unit::Other, j + 1)
            } else {
                (Unit::None, j)
            }
        }
        None => (if card { Unit::Other } else { Unit::None }, j),
    }
}

/// Words in a clause that make it a question, not a description.
fn asks(words: &[&str]) -> bool {
    words.iter().any(|w| {
        matches!(
            *w,
            "ask"
                | "asks"
                | "asking"
                | "inquiry"
                | "enquiry"
                | "inquires"
                | "enquires"
                | "relay"
                | "puppet"
                | "looking"
                | "seeks"
                | "seeking"
        )
    })
}

fn negates(words: &[&str]) -> bool {
    words.iter().any(|w| {
        matches!(
            *w,
            "no" | "not" | "denies" | "deny" | "denying" | "without" | "never" | "lacks"
        )
    })
}

/// The suit after "transfer to" (`hearts`, `2h`, `2♥` written out): by
/// index C D H S.
fn transfer_target(toks: &[Tok]) -> Option<usize> {
    let at = toks.iter().enumerate().position(|(k, t)| {
        matches!(t, Tok::Word(w) if w == "transfer" || w == "transfers")
            && word(toks.get(k + 1)) == Some("to")
    })?;
    let mut j = at + 2;
    while matches!(word(toks.get(j)), Some("the" | "a")) {
        j += 1;
    }
    if let Some(Tok::Num(l)) = toks.get(j) {
        if (1..=7).contains(l) {
            j += 1;
        }
    }
    let w = word(toks.get(j))?;
    suit_word(w).or_else(|| suit_letter(w))
}

/// The suit a transfer bid shows when the text does not say: the next
/// suit up (2♦ for hearts, 2♥ for spades, 2♣ for diamonds). A spade or
/// notrump transfer is a minor transfer, whose target depends on the
/// method.
fn transfer_from_call(call: Option<&Call>) -> Option<usize> {
    match call {
        Some(Call::Bid { strain, .. }) => match strain {
            Strain::Clubs => Some(1),
            Strain::Diamonds => Some(2),
            Strain::Hearts => Some(3),
            _ => None,
        },
        _ => None,
    }
}

/// Read an announced meaning. `call` is the call it explains, when known:
/// it places a transfer whose text does not name the suit.
pub fn parse(text: &str, call: Option<&Call>) -> Parsed {
    // A line of the robot explanation standard (`<ranges> :: <text>`, or the
    // ranges alone) is read key by key, never as free text.
    if let Some(p) = parse_standard(text) {
        return p;
    }
    // "<description> - <standard line>": the standard line after the
    // separator (the BBO alert form of the same robots).
    for sep in [" - ", " — ", " -- "] {
        if let Some((_, tail)) = text.split_once(sep) {
            if let Some(p) = parse_standard(tail) {
                let head = parse_prose(text.split_once(sep).map_or("", |(h, _)| h), call);
                let mut out = expr::and(&head, &p);
                out.artificial = head.artificial || p.artificial;
                out.forcing = if p.forcing != Forcing::None {
                    p.forcing
                } else {
                    head.forcing
                };
                return out;
            }
        }
    }
    // "<one description>. Alternatively, <another>.": the segments are
    // alternatives, read as the hull of what each says. The flags are the
    // whole text's.
    if let Some(segments) = alternatives(text) {
        let mut reads = segments.iter().map(|t| parse_segment(t, call));
        let first = reads.next().unwrap_or_default();
        let mut out = reads.fold(first, |a, b| expr::or(&a, &b));
        let whole = parse_prose(text, call);
        out.artificial = whole.artificial;
        out.forcing = whole.forcing;
        return out;
    }
    parse_segment(text, call)
}

/// The text cut at each "Alternatively" (a word, any case), when it has
/// one with something before and after it.
fn alternatives(text: &str) -> Option<Vec<&str>> {
    let lower = text.to_ascii_lowercase();
    let mut cuts = Vec::new();
    let mut from = 0;
    while let Some(k) = lower[from..].find("alternatively") {
        let at = from + k;
        let before_ok = at == 0 || !lower.as_bytes()[at - 1].is_ascii_alphabetic();
        if before_ok {
            cuts.push(at);
        }
        from = at + "alternatively".len();
    }
    if cuts.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    let mut start = 0;
    for &c in &cuts {
        out.push(&text[start..c]);
        start = c + "alternatively".len();
    }
    out.push(&text[start..]);
    let out: Vec<&str> = out
        .into_iter()
        .map(|t| t.trim_matches(|c: char| c.is_whitespace() || c == ',' || c == '.'))
        .filter(|t| !t.is_empty())
        .collect();
    (out.len() >= 2).then_some(out)
}

/// `parse` for one alternative: the predicate style, else prose.
fn parse_segment(text: &str, call: Option<&Call>) -> Parsed {
    // Brill's predicate style: an expression after a separator, in `[..]`
    // or the whole text (meanings/expr.rs). The ranges are the prose
    // part's with the expression's; the flags are the whole text's, as
    // they were.
    let (prose, exprs) = expr::split(text);
    if exprs.is_empty() {
        return parse_prose(text, call);
    }
    let whole = parse_prose(text, call);
    let mut out = parse_prose(&prose, call);
    for e in &exprs {
        out = expr::and(&out, &expr::parse_expression(e));
    }
    out.artificial = whole.artificial;
    out.forcing = whole.forcing;
    out
}

/// The heuristic reading of free text (`parse` without the standard line
/// and the predicate style).
pub(super) fn parse_prose(text: &str, call: Option<&Call>) -> Parsed {
    let mut p = Parsed::default();
    let mut conflict = [false; 6];
    let mut explicit_len = [false; 4];
    let mut transfer: Option<usize> = None;
    let mut natural = false;
    let clauses = clauses(text);
    // What each clause says about the hand (ranges and shape), read
    // alone; a question reads as nothing.
    let mut reads: Vec<Read> = Vec::with_capacity(clauses.len());
    for clause in &clauses {
        let toks = tokens(clause);
        let words: Vec<&str> = toks
            .iter()
            .filter_map(|t| match t {
                Tok::Word(w) => Some(w.as_str()),
                _ => None,
            })
            .collect();
        let has = |w: &str| words.contains(&w);
        // Completing or accepting a transfer is not one.
        let completes = words.iter().any(|w| {
            matches!(
                *w,
                "completes"
                    | "complete"
                    | "completing"
                    | "completion"
                    | "accepts"
                    | "accept"
                    | "accepting"
                    | "acceptance"
                    | "accepted"
                    | "completed"
            )
        });
        // Flags.
        if !completes
            && words.iter().any(|w| {
                matches!(
                    *w,
                    "artificial"
                        | "conventional"
                        | "transfer"
                        | "transfers"
                        | "relay"
                        | "puppet"
                        | "ask"
                        | "asks"
                        | "asking"
                        | "inquiry"
                        | "enquiry"
                        | "waiting"
                        | "cue"
                        | "cuebid"
                        | "stayman"
                        | "blackwood"
                        | "keycard"
                        | "rkcb"
                        | "gerber"
                )
            })
            && !has("natural")
            && !(has("not") && has("artificial"))
            && !has("nonartificial")
        {
            p.artificial = true;
        }
        if has("natural") {
            natural = true;
        }
        let game = words.windows(2).any(|w| w == ["game", "forcing"]) || has("gf");
        if game {
            p.forcing = Forcing::Game;
        } else if (has("forcing") || has("f1")) && p.forcing == Forcing::None {
            p.forcing = Forcing::Round;
        }
        if (has("transfer") || has("transfers")) && !completes {
            if let Some(t) = transfer_target(&toks) {
                transfer = Some(t);
            } else if transfer.is_none() {
                transfer = transfer_from_call(call);
            }
        }
        if asks(&words) {
            reads.push(Read::default());
            continue;
        }
        // A choice inside the clause ("22+ HCP or 9+ playing tricks",
        // "11-13 balanced or 10-12 unbalanced"): the hull of what its
        // alternatives say, so only what holds either way.
        let mut alts = choices(&toks).into_iter().map(read_stretch);
        let first = alts.next().unwrap_or_default();
        reads.push(alts.fold(first, |a, b| a.or(&b)));
    }
    // "2-3 hearts, or a minimum 3=4=3=3": a clause that starts with `or`
    // is the other half of a choice with the one before it; the choice
    // reads as the hull of its halves.
    let starts_or = |c: &str| c == "or" || c.starts_with("or ");
    let mut k = 0;
    while k < reads.len() {
        let mut r = std::mem::take(&mut reads[k]);
        let mut j = k + 1;
        while j < reads.len() && starts_or(&clauses[j]) {
            r = r.or(&reads[j]);
            j += 1;
        }
        if let Some(h) = r.p.hcp {
            Parsed::narrow(&mut p.hcp, h, &mut conflict[0]);
        }
        if let Some(t) = r.p.points {
            Parsed::narrow(&mut p.points, t, &mut conflict[1]);
        }
        for s in 0..4 {
            if let Some(l) = r.p.len[s] {
                Parsed::narrow(&mut p.len[s], l, &mut conflict[2 + s]);
            }
            explicit_len[s] |= r.explicit_len[s];
        }
        if r.p.balanced.is_some() {
            p.balanced = r.p.balanced;
        }
        k = j;
    }
    if let Some(t) = transfer {
        if !explicit_len[t] && !natural {
            Parsed::narrow(&mut p.len[t], Range::new(5, 13), &mut conflict[2 + t]);
        }
        if !natural {
            p.artificial = true;
        }
    }
    // A part read two ways that cannot both hold is not read at all.
    if conflict[0] {
        p.hcp = None;
    }
    if conflict[1] {
        p.points = None;
    }
    for s in 0..4 {
        if conflict[2 + s] {
            p.len[s] = None;
        }
    }
    p
}

/// What a stretch of a clause says about the hand: ranges and shape, and
/// the suits it names a length of.
#[derive(Debug, Clone, Default)]
struct Read {
    p: Parsed,
    explicit_len: [bool; 4],
}

impl Read {
    /// One of the two holds: the hull of each quantity both read, and a
    /// shape only when both say the same.
    fn or(&self, o: &Read) -> Read {
        let mut explicit_len = self.explicit_len;
        for (e, x) in explicit_len.iter_mut().zip(o.explicit_len) {
            *e |= x;
        }
        Read {
            p: super::expr::or(&self.p, &o.p),
            explicit_len,
        }
    }
}

/// Words after which a clause speaks of partner's hand or of the auction
/// so far, not of the caller's ("game values opposite the 18-19 2NT
/// rebid", "facing partner's 15-17 notrump", "raise of partner's 5+
/// hearts"): the quantity right after one is someone else's and not read.
fn describes_other(w: &str) -> bool {
    matches!(
        w,
        "opposite"
            | "facing"
            | "partner's"
            | "partners"
            | "opener's"
            | "responder's"
            | "overcaller's"
            | "advancer's"
    )
}

/// The alternatives of a clause: split at each `or` between two quantities
/// ("22+ HCP or 9+ playing tricks"). "4 or 5 hearts" is a range, so an
/// `or` right after a number does not split.
fn choices(toks: &[Tok]) -> Vec<&[Tok]> {
    let mut out = Vec::new();
    let mut from = 0;
    for (k, t) in toks.iter().enumerate() {
        if *t == Tok::Word("or".into())
            && k > from
            && !matches!(toks[k - 1], Tok::Num(_))
            && toks[from..k].iter().any(|t| matches!(t, Tok::Num(_)))
            && toks[k + 1..].iter().any(|t| matches!(t, Tok::Num(_)))
        {
            out.push(&toks[from..k]);
            from = k + 1;
        }
    }
    out.push(&toks[from..]);
    out
}

/// The `X of Y` of a shape word given as a statistic: "balanced on 242 of
/// 496 hands", "unbalanced in 12 of 40 hands". `None` when the shape is
/// stated plainly.
fn shape_statistic(toks: &[Tok]) -> Option<(i32, i32)> {
    let k = toks.iter().position(
        |t| matches!(t, Tok::Word(w) if matches!(w.as_str(), "balanced" | "unbalanced")),
    )?;
    let mut j = k + 1;
    if matches!(word(toks.get(j)), Some("on" | "in" | "for" | "with")) {
        j += 1;
    }
    match (toks.get(j), word(toks.get(j + 1)), toks.get(j + 2)) {
        (Some(Tok::Num(x)), Some("of"), Some(Tok::Num(y))) => Some((*x, *y)),
        _ => None,
    }
}

/// Read one alternative of a clause (the whole clause when it offers no
/// choice).
fn read_stretch(toks: &[Tok]) -> Read {
    // Where a quantity that is someone else's starts: right after
    // `opposite`, `partner's` (and the like), past articles and
    // possessives.
    let others: Vec<usize> = toks
        .iter()
        .enumerate()
        .filter(|(_, t)| matches!(t, Tok::Word(w) if describes_other(w)))
        .map(|(k, _)| {
            let mut j = k + 1;
            while matches!(
                word(toks.get(j)),
                Some("the" | "a" | "an" | "his" | "her" | "their") | Some("partner's" | "partners")
            ) {
                j += 1;
            }
            j
        })
        .collect();
    let words: Vec<&str> = toks
        .iter()
        .filter_map(|t| match t {
            Tok::Word(w) => Some(w.as_str()),
            _ => None,
        })
        .collect();
    let has = |w: &str| words.contains(&w);
    let mut p = Parsed::default();
    let mut conflict = [false; 6];
    let mut explicit_len = [false; 4];
    let negated = negates(&words);
    // Shape words. A shape word that is a statistic ("balanced on 242 of
    // 496 hands") is a rate, not a promise: it is read only when the rate
    // is 90% or more, else the shape claim is dropped and the rest of the
    // text stands (Lundi's learned tendencies ran 41-49%; 2026 Brill Cup
    // scan, 102 calls, 29 of the hands had a singleton or void).
    let statistic = shape_statistic(toks);
    let promised = statistic.is_none_or(|(x, y)| y > 0 && x * 10 >= y * 9);
    if promised {
        if has("balanced") && !negated {
            p.balanced = Some(true);
        }
        if has("unbalanced")
            || (has("balanced") && negated)
            || words.iter().any(|w| {
                matches!(
                    *w,
                    "suited" | "suiter" | "onesuited" | "twosuited" | "threesuited"
                )
            })
        {
            p.balanced = Some(false);
        }
    }
    // Shortness: "short in spades", "singleton heart", "void in clubs".
    for (k, t) in toks.iter().enumerate() {
        if let Tok::Word(w) = t {
            let short = matches!(
                w.as_str(),
                "short" | "shortness" | "singleton" | "splinter" | "void"
            );
            if !short || negated {
                continue;
            }
            let mut j = k + 1;
            while matches!(word(toks.get(j)), Some("in" | "a" | "the")) {
                j += 1;
            }
            if let Some(s) = word(toks.get(j)).and_then(suit_word) {
                let r = if w == "void" {
                    Range::point(0)
                } else {
                    Range::new(0, 1)
                };
                Parsed::narrow(&mut p.len[s], r, &mut conflict[2 + s]);
                explicit_len[s] = true;
            }
        }
    }
    // "both majors", "the minors" with no number: four or more in each.
    let pair_unnumbered =
        |name: &str| words.contains(&name) && !toks.iter().any(|t| matches!(t, Tok::Num(_)));
    if !negated {
        for (name, suits) in [("majors", [2, 3]), ("minors", [0, 1])] {
            if pair_unnumbered(name) {
                for s in suits {
                    Parsed::narrow(&mut p.len[s], Range::new(4, 13), &mut conflict[2 + s]);
                    explicit_len[s] = true;
                }
            }
        }
    }
    // Quantities.
    let mut i = 0;
    while i < toks.len() {
        let Some((r, as_length, end)) = quantity(toks, i) else {
            i += 1;
            continue;
        };
        if others.contains(&i) {
            // Partner's range, or the auction's: not the caller's.
            let (_, after) = unit(toks, end, as_length);
            i = after.max(end).max(i + 1);
            continue;
        }
        // "5-5 majors", "5-4 in the minors": the shorter of the two
        // in each.
        let shape = match (toks.get(i + 1), toks.get(i + 2)) {
            (Some(Tok::Dash), Some(Tok::Num(b))) => Some(r.lo.min(*b).max(0)),
            _ => None,
        };
        let (u, mut after) = unit(toks, end, as_length);
        match u {
            Unit::Hcp if !negated => {
                let r = Range::new(r.lo.max(0), r.hi.min(MAX_HCP));
                Parsed::narrow(&mut p.hcp, r, &mut conflict[0]);
            }
            Unit::Points if !negated => {
                let r = Range::new(r.lo.max(0), r.hi.min(MAX_HCP + 13));
                Parsed::narrow(&mut p.points, r, &mut conflict[1]);
            }
            Unit::Suit(s) => {
                // "five or more hearts and clubs": the count is each
                // suit's; "5+ hearts or spades" is a choice, read as
                // neither.
                let second = match (word(toks.get(after)), word(toks.get(after + 1))) {
                    (Some(link @ ("and" | "or")), Some(w)) => suit_word(w)
                        .filter(|&s2| s2 != s)
                        .map(|s2| (s2, link == "or")),
                    _ => None,
                };
                if second.is_some() {
                    after += 2;
                }
                // A plain count ("five spades", "a 5-card suit") is a
                // floor, as bridge prose means it, unless "exactly".
                let exactly = i > 0 && word(toks.get(i - 1)) == Some("exactly");
                let r = if !as_length && r.lo == r.hi && !exactly && !negated {
                    Range::new(r.lo, 13)
                } else {
                    r
                };
                let r = if negated {
                    // "no 4-card spade suit", "denies 4 hearts".
                    (r.lo >= 1).then(|| Range::new(0, r.lo - 1))
                } else {
                    Some(Range::new(r.lo.max(0), r.hi.min(13)))
                };
                let suits = match second {
                    None => vec![s],
                    // A choice, or a denial of two suits (neither, or
                    // not both?): nothing certain.
                    Some((_, true)) => vec![],
                    Some(_) if negated => vec![],
                    Some((s2, false)) => vec![s, s2],
                };
                // "5-5 in hearts and clubs": five or more in each.
                let r = match (second, shape, r) {
                    (Some(_), Some(lo), Some(_)) => Some(Range::new(lo, 13)),
                    _ => r,
                };
                if let Some(r) = r {
                    for s in suits {
                        Parsed::narrow(&mut p.len[s], r, &mut conflict[2 + s]);
                        explicit_len[s] = true;
                    }
                }
            }
            Unit::Majors | Unit::Minors => {
                let suits = if u == Unit::Majors { [2, 3] } else { [0, 1] };
                let r = if negated {
                    (r.lo >= 1).then(|| Range::new(0, r.lo - 1))
                } else {
                    let lo = shape.unwrap_or(r.lo).max(0);
                    Some(Range::new(lo, 13))
                };
                if let Some(r) = r {
                    for s in suits {
                        Parsed::narrow(&mut p.len[s], r, &mut conflict[2 + s]);
                        explicit_len[s] = true;
                    }
                }
            }
            Unit::None if !negated => {
                // A bare range: HCP if it reads as one ("15-17"), the
                // clause names no other unit, and no length follows.
                let bare = toks.get(i + 1) == Some(&Tok::Dash)
                    && r.lo >= 6
                    && r.hi <= MAX_HCP
                    && r.hi > r.lo
                    && r.hi - r.lo <= 12
                    && !words.iter().any(|w| {
                        suit_word(w).is_some()
                            || matches!(
                                *w,
                                "hcp" | "points" | "pts" | "card" | "cards" | "majors" | "minors"
                            )
                    });
                if bare {
                    Parsed::narrow(&mut p.hcp, r, &mut conflict[0]);
                }
            }
            _ => {}
        }
        i = after.max(end).max(i + 1);
    }
    if conflict[0] {
        p.hcp = None;
    }
    if conflict[1] {
        p.points = None;
    }
    for s in 0..4 {
        if conflict[2 + s] {
            p.len[s] = None;
            explicit_len[s] = true;
        }
    }
    Read { p, explicit_len }
}

/// A key's value as a hard range: `(14)15-17` is 14-17, `15-17(18)` is
/// 15-18, `n+` runs to `max`, `n` is exact. `None` when it is not a value.
fn standard_value(v: &str, max: i32) -> Option<Range> {
    let num = |t: &str| {
        (!t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()))
            .then(|| t.parse::<i32>().ok())
            .flatten()
    };
    let (edge_lo, v) = match v.strip_prefix('(') {
        Some(r) => {
            let (n, rest) = r.split_once(')')?;
            (Some(num(n)?), rest)
        }
        None => (None, v),
    };
    let (core, edge_hi) = match v.find('(') {
        Some(k) => {
            let e = v[k..].strip_prefix('(')?.strip_suffix(')')?;
            (&v[..k], Some(num(e)?))
        }
        None => (v, None),
    };
    let (lo, hi) = if let Some(n) = core.strip_suffix('+') {
        (num(n)?, max)
    } else if let Some((a, b)) = core.split_once('-') {
        (num(a)?, num(b)?)
    } else {
        let n = num(core)?;
        (n, n)
    };
    let r = Range::new(edge_lo.unwrap_or(lo).max(0), edge_hi.unwrap_or(hi).min(max));
    (!r.is_empty()).then_some(r)
}

/// Read a line of the robot explanation standard (Thorvald Aagaard's draft;
/// docs/drafts/explanation-standard-plan.md): the keys S H D C HCP Total and
/// the flags straight from the ranges, and the readable text not at all.
/// `None` when the text is not such a line (fewer than three of the six
/// keys with values), so free text keeps its heuristic reading. An unknown
/// key or flag is ignored; a `NOT` or bracketed item is not certain and is
/// skipped; a key with a value that is no range is skipped.
///
/// A leading `*` (the alert marker, `* S=2-5,...`) is not part of the
/// line: it is stripped, with or without a space after it. Left in, it
/// turned the first key into `* S` and the S range was lost with no
/// warning (2026 Brill Cup scan: 1,338 calls, every robot on the
/// standard).
///
/// An item with `OR` (`H=4+ OR D=4+`, `HCP=11-14 OR HCP=18+`) offers
/// alternatives. Knowledge holds one range a key, so it is read as the
/// hull of its alternatives key by key: a key every alternative names
/// gets the hull of their ranges (and meets the key's plain range); a key
/// some alternative leaves out, or an alternative that is not a known key
/// (`KC=1`), is open, so the item then says nothing about it. That is
/// sound but loses the correlation ("3-4 spades, or 18+ HCP" is not
/// "3-4 spades").
fn parse_standard(text: &str) -> Option<Parsed> {
    let line = text.trim();
    let line = line.strip_prefix('*').map(str::trim_start).unwrap_or(line);
    let line = ["Infos.", "Alert."]
        .iter()
        .find_map(|m| line.strip_prefix(m))
        .unwrap_or(line)
        .trim_start();
    let line = line.strip_prefix('*').map(str::trim_start).unwrap_or(line);
    let ranges = line.split_once(" :: ").map_or(line, |(r, _)| r);
    let ranges = ranges.trim_end_matches('.');
    // Items at the top level, split on commas outside brackets.
    let mut items = Vec::new();
    let (mut depth, mut start) = (0i32, 0);
    for (k, c) in ranges.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                items.push(&ranges[start..k]);
                start = k + 1;
            }
            _ => {}
        }
    }
    items.push(&ranges[start..]);
    let mut p = Parsed::default();
    // The keys named with a value (a plain item, or an alternative of
    // one), each once.
    let mut named = [false; 6];
    fn slot_of(key: &str) -> Option<(usize, i32)> {
        Some(match key {
            "S" => (3, 13),
            "H" => (2, 13),
            "D" => (1, 13),
            "C" => (0, 13),
            "HCP" => (4, MAX_HCP),
            "Total" => (5, MAX_HCP + 13),
            _ => return None,
        })
    }
    fn at(p: &mut Parsed, i: usize) -> &mut Option<Range> {
        match i {
            0..=3 => &mut p.len[i],
            4 => &mut p.hcp,
            _ => &mut p.points,
        }
    }
    for item in items {
        let item = item.trim();
        if item.starts_with("NOT ") {
            continue;
        }
        if item.contains(" OR ") {
            // The hull of the alternatives, by key.
            let mut hull: Option<(usize, Range)> = None;
            let mut uniform = true;
            for alt in item.split(" OR ") {
                let read = alt.trim().split_once('=').and_then(|(key, value)| {
                    let (i, max) = slot_of(key.trim())?;
                    Some((i, standard_value(value.trim(), max)?))
                });
                match (read, hull) {
                    (Some((i, r)), None) => {
                        named[i] = true;
                        hull = Some((i, r));
                    }
                    (Some((i, r)), Some((j, h))) if i == j => {
                        hull = Some((i, Range::new(h.lo.min(r.lo), h.hi.max(r.hi))));
                    }
                    (Some((i, _)), Some(_)) => {
                        named[i] = true;
                        uniform = false;
                    }
                    _ => uniform = false,
                }
            }
            if let (true, Some((i, r))) = (uniform, hull) {
                let slot = at(&mut p, i);
                *slot = match *slot {
                    Some(old) if !old.intersect(r).is_empty() => Some(old.intersect(r)),
                    Some(old) => Some(old),
                    None => Some(r),
                };
            }
            continue;
        }
        if let Some((key, value)) = item.split_once('=') {
            let Some((i, max)) = slot_of(key) else {
                continue;
            };
            if let Some(r) = standard_value(value, max) {
                let slot = at(&mut p, i);
                if slot.is_none() {
                    *slot = Some(r);
                    named[i] = true;
                }
            }
            continue;
        }
        match item {
            "ART" | "TRF" | "(R)" | "ASK" | "CUE" => p.artificial = true,
            "F1" | "F" => p.forcing = Forcing::Round,
            "FG" | "GF" => p.forcing = Forcing::Game,
            "BAL" => p.balanced = Some(true),
            _ => {}
        }
    }
    (named.iter().filter(|n| **n).count() >= 3).then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conds(text: &str) -> Vec<String> {
        parse(text, None).conditions()
    }

    fn c(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn brill_examples() {
        // seat-api.txt section 3 and 5.
        assert_eq!(conds("5+ spades, 12-21 HCP"), c(&["hcp=12..21", "S>=5"]));
        let p = parse("Game-forcing, 22+ HCP or 9+ playing tricks", None);
        assert_eq!(p.forcing, Forcing::Game);
        assert!(p.hcp.is_none(), "a choice is not certain: {p:?}");
        // Support with no suit named says nothing we can place.
        assert_eq!(conds("3-card support, 6-9 HCP"), c(&["hcp=6..9"]));
    }

    #[test]
    fn epbot_maximum() {
        // EPBot (BBA) writes a maximum as a trailing dash: BEN's
        // explanations (probes/tools/match.py, 2026-11-28).
        assert_eq!(conds("11- HCP"), c(&["hcp<=11"]));
        assert_eq!(conds(" -- ; 11- HCP"), c(&["hcp<=11"]));
        assert_eq!(conds("6-!H"), c(&["H<=6"]));
        assert_eq!(conds("6-♠"), c(&["S<=6"]));
        assert_eq!(
            conds("3+ !D -- 3+!D; 6-!H; 6-!S; 11-21 HCP"),
            c(&["hcp=11..21", "S<=6", "H<=6", "D>=3"])
        );
        assert_eq!(
            conds("Bidable suit -- 6-!H; 4+!S; 6-29 HCP; Forcing"),
            c(&["hcp=6..29", "S>=4", "H<=6"])
        );
        assert_eq!(
            conds("Waiting -- ; 11- HCP; Artificial; Forcing"),
            c(&["hcp<=11"])
        );
        // The dash of a length's own word is not a maximum.
        assert_eq!(conds("4-card spade suit"), c(&["S>=4"]));
        assert_eq!(conds("a 5-card suit"), c(&[]));
        // A bare maximum names nothing: not read as strength.
        assert!(conds("11-").is_empty());
    }

    #[test]
    fn hcp_forms() {
        assert_eq!(conds("15-17 HCP"), c(&["hcp=15..17"]));
        assert_eq!(conds("15-17p"), c(&["hcp=15..17"]));
        assert_eq!(conds("15–17 hcp"), c(&["hcp=15..17"]));
        assert_eq!(conds("15 to 17 HCP"), c(&["hcp=15..17"]));
        assert_eq!(conds("11+ HCP"), c(&["hcp>=11"]));
        assert_eq!(conds("11+hcp"), c(&["hcp>=11"]));
        assert_eq!(conds("max 9 HCP"), c(&["hcp<=9"]));
        assert_eq!(conds("at most 9 HCP"), c(&["hcp<=9"]));
        assert_eq!(conds("less than 10 HCP"), c(&["hcp<=9"]));
        assert_eq!(conds("at least 16 high card points"), c(&["hcp>=16"]));
        assert_eq!(conds("≥16 HCP"), c(&["hcp>=16"]));
        assert_eq!(conds("0-14 HCP"), c(&["hcp<=14"]));
        assert_eq!(conds("12-22 total points"), c(&["points=12..22"]));
        // Plain points are HCP; qualified ones are total points, or
        // (support, dummy, playing) something not read (Rick, 2026-11-20).
        assert_eq!(conds("6-9 points"), c(&["hcp=6..9"]));
        assert_eq!(conds("15-17 points"), c(&["hcp=15..17"]));
        assert_eq!(conds("12+ pts"), c(&["hcp>=12"]));
        assert_eq!(conds("12+ total points"), c(&["points>=12"]));
        assert_eq!(conds("12+ TP"), c(&["points>=12"]));
        assert!(conds("10-12 support points").is_empty());
        assert!(conds("6-9 dummy points").is_empty());
        assert!(conds("8+ playing points").is_empty());
        // A bare range is the strength when nothing else is named.
        assert_eq!(conds("15-17"), c(&["hcp=15..17"]));
        assert_eq!(conds("Weak: 10-12"), c(&["hcp=10..12"]));
    }

    #[test]
    fn lengths() {
        assert_eq!(conds("5+ spades"), c(&["S>=5"]));
        assert_eq!(conds("5+♠"), c(&["S>=5"]));
        assert_eq!(conds("5+ ♥"), c(&["H>=5"]));
        assert_eq!(conds("5+!S"), c(&["S>=5"]));
        assert_eq!(conds("5+S"), c(&["S>=5"]));
        assert_eq!(conds("4 hearts"), c(&["H>=4"]));
        assert_eq!(conds("4+ hearts"), c(&["H>=4"]));
        assert_eq!(conds("4-5 hearts"), c(&["H=4..5"]));
        assert_eq!(conds("4 or 5 hearts"), c(&["H=4..5"]));
        assert_eq!(conds("5-card spade suit"), c(&["S>=5"]));
        assert_eq!(conds("6+ card club suit"), c(&["C>=6"]));
        assert_eq!(conds("at least 4 diamonds"), c(&["D>=4"]));
        assert_eq!(conds("five spades"), c(&["S>=5"]));
        // A plain count is a floor (Rick, 2026-11-20).
        assert_eq!(conds("four hearts"), c(&["H>=4"]));
        assert_eq!(conds("Four hearts, 6-9 HCP"), c(&["hcp=6..9", "H>=4"]));
        assert_eq!(conds("exactly 4 hearts"), c(&["H=4"]));
        assert_eq!(conds("0-1 clubs"), c(&["C<=1"]));
        assert_eq!(conds("5+ in hearts"), c(&["H>=5"]));
        // A bid is not a length.
        assert_eq!(conds("Cue bid 4C shows club control"), Vec::<String>::new());
        assert!(conds("6+ card suit").is_empty());
    }

    #[test]
    fn two_suiters() {
        assert_eq!(conds("both majors"), c(&["S>=4", "H>=4"]));
        assert_eq!(conds("4-5♥"), c(&["H=4..5"]));
        assert_eq!(conds("5-5 in the majors"), c(&["S>=5", "H>=5"]));
        assert_eq!(conds("5-4 majors"), c(&["S>=4", "H>=4"]));
        assert_eq!(conds("both minors, 5-5 or longer"), c(&["D>=4", "C>=4"]));
        assert_eq!(conds("5+ hearts and 4+ clubs"), c(&["H>=5", "C>=4"]));
    }

    #[test]
    fn denials() {
        assert_eq!(conds("no 4-card major"), Vec::<String>::new());
        assert_eq!(conds("denies 4 spades"), c(&["S<=3"]));
        assert_eq!(conds("no 5-card major"), Vec::<String>::new());
        assert_eq!(conds("no 4-card majors"), c(&["S<=3", "H<=3"]));
        assert_eq!(conds("not balanced"), c(&["!balanced"]));
    }

    #[test]
    fn shortness() {
        assert_eq!(conds("singleton or void in spades"), c(&["S<=1"]));
        assert_eq!(conds("short in hearts"), c(&["H<=1"]));
        assert_eq!(conds("Splinter: shortness in ♦"), c(&["D<=1"]));
        assert_eq!(conds("void in clubs"), c(&["C=0"]));
    }

    #[test]
    fn shape_words() {
        assert_eq!(conds("balanced"), c(&["balanced"]));
        assert_eq!(conds("semi-balanced"), Vec::<String>::new());
        assert_eq!(conds("unbalanced"), c(&["!balanced"]));
        assert_eq!(conds("one-suited"), c(&["!balanced"]));
        assert_eq!(conds("two suited, 5-5"), c(&["!balanced"]));
    }

    #[test]
    fn flags() {
        let p = parse(
            "Stayman: asks for a 4-card major; artificial, forcing",
            None,
        );
        assert!(p.artificial);
        assert_eq!(p.forcing, Forcing::Round);
        assert!(p.conditions().is_empty(), "the ask shows nothing: {p:?}");
        assert_eq!(parse("Game forcing", None).forcing, Forcing::Game);
        assert_eq!(parse("GF", None).forcing, Forcing::Game);
        assert_eq!(parse("forcing to game", None).forcing, Forcing::Game);
        assert_eq!(parse("non-forcing", None).forcing, Forcing::None);
        assert_eq!(parse("not forcing", None).forcing, Forcing::None);
        assert_eq!(parse("semi-forcing", None).forcing, Forcing::None);
        assert!(!parse("natural, to play", None).artificial);
        assert!(parse("Relay", None).artificial);
        assert!(parse("cue bid, limit raise or better", None).artificial);
    }

    #[test]
    fn choices_between_clauses() {
        // Our 1NT-2D-2H: "2-3 hearts, or a minimum 3=4=3=3".
        let p = parse(
            "Completes transfer: 2-3 hearts, or a minimum 3=4=3=3; 2-4 hearts",
            Some(&Call::Bid {
                level: 2,
                strain: Strain::Hearts,
            }),
        );
        assert_eq!(p.conditions(), c(&["H=2..4"]));
        assert!(!p.artificial, "completing a transfer is not one");
    }

    #[test]
    fn transfers() {
        let p = parse("Transfer to hearts", None);
        assert!(p.artificial);
        assert_eq!(p.conditions(), c(&["H>=5"]));
        assert_eq!(parse("transfer to 2♠", None).conditions(), c(&["S>=5"]));
        assert_eq!(
            parse("Jacoby transfer to 2H", None).conditions(),
            c(&["H>=5"])
        );
        assert_eq!(
            parse("transfer to spades, 6+ spades", None).conditions(),
            c(&["S>=6"])
        );
        // The call places a transfer the text does not.
        let two_d = Call::Bid {
            level: 2,
            strain: Strain::Diamonds,
        };
        assert_eq!(parse("Transfer", Some(&two_d)).conditions(), c(&["H>=5"]));
        let two_s = Call::Bid {
            level: 2,
            strain: Strain::Spades,
        };
        assert!(parse("Transfer", Some(&two_s)).conditions().is_empty());
    }

    #[test]
    fn convention_headlines_say_nothing_alone() {
        // Brill's `means` is often only the name: that is the name table's
        // job (meanings::AnnouncedNames), not the parser's.
        assert!(parse("Cappelletti", None).is_empty());
        assert!(parse("Splinter", None).conditions().is_empty());
        assert!(parse("", None).is_empty());
        assert!(parse("Natural", None).is_empty());
    }

    #[test]
    fn ben_and_gib_styles() {
        // GIB on BBO: semicolons, symbols, a total-points line.
        assert_eq!(
            conds("5+ ♠; 11-21 HCP; 12-22 total points"),
            c(&["hcp=11..21", "points=12..22", "S>=5"])
        );
        // BBO markup and the long range form.
        assert_eq!(conds("6+!H 5 to 10 HCP"), c(&["hcp=5..10", "H>=6"]));
        // Cappelletti 2C as other robots write it.
        let p = parse("Cappelletti: one long suit, 6+ cards", None);
        assert!(p.conditions().is_empty(), "{p:?}");
        let p = parse("Michaels: 5+ hearts and 5+ spades", None);
        assert_eq!(p.conditions(), c(&["S>=5", "H>=5"]));
    }

    #[test]
    fn a_contradiction_drops_the_part() {
        assert_eq!(conds("15-17 HCP; 20+ HCP"), Vec::<String>::new());
    }

    // ── The robot explanation standard ───────────────────────────────

    fn std(text: &str) -> Parsed {
        parse_standard(text).unwrap_or_else(|| panic!("{text:?} is not read as a standard line"))
    }

    #[test]
    fn standard_keys_are_read_one_by_one() {
        let p = std(
            "S=5+,H=0-6,D=0-6,C=2,HCP=10-21,Total=12-24,NAT :: Major opening: 5+ spades, 10-21 HCP",
        );
        assert_eq!(p.len[3], Some(Range::new(5, 13)));
        assert_eq!(p.len[2], Some(Range::new(0, 6)));
        assert_eq!(p.len[1], Some(Range::new(0, 6)));
        assert_eq!(p.len[0], Some(Range::point(2)));
        assert_eq!(p.hcp, Some(Range::new(10, 21)));
        // Total is points, never HCP.
        assert_eq!(p.points, Some(Range::new(12, 24)));
        // Reached through `parse`, not the heuristic.
        assert_eq!(
            parse("S=5+,H=0-6,D=0-6,C=2,HCP=10-21,Total=12-24,NAT :: x", None),
            p
        );
    }

    #[test]
    fn standard_open_and_exact_values() {
        let p = std("S=0+,H=5+,D=4,C=0+,HCP=0+,Total=0+");
        assert_eq!(p.len[3], Some(Range::new(0, 13)));
        assert_eq!(p.len[2], Some(Range::new(5, 13)));
        assert_eq!(p.len[1], Some(Range::point(4)));
        assert_eq!(p.hcp, Some(Range::new(0, MAX_HCP)));
        assert!(
            p.conditions().iter().all(|c| !c.starts_with("hcp")),
            "{:?}",
            p.conditions()
        );
        assert_eq!(
            std("S=2,H=2,D=2,C=2,HCP=15+,Total=8+").hcp,
            Some(Range::new(15, MAX_HCP))
        );
    }

    #[test]
    fn standard_edges_are_the_hard_range() {
        let p = std("S=2-5,H=2-5,D=2-5,C=2-5,HCP=(14)15-17,Total=15-18,NAT,BAL :: 15-17, balanced");
        assert_eq!(p.hcp, Some(Range::new(14, 17)));
        assert_eq!(
            std("S=0+,H=0+,D=0+,C=0+,HCP=15-17(18)").hcp,
            Some(Range::new(15, 18))
        );
        assert_eq!(
            std("S=(4)5+,H=0+,D=0+,C=0+,HCP=(10)11+").len[3],
            Some(Range::new(4, 13))
        );
        assert_eq!(
            std("S=0+,H=0+,D=0+,C=0+,HCP=(10)11+").hcp,
            Some(Range::new(10, MAX_HCP))
        );
    }

    #[test]
    fn standard_flags_where_there_is_a_slot() {
        let p = std("S=0+,H=5+,D=0+,C=0+,HCP=0+,Total=0+,ART,TRF,F1 :: Transfer: 5+ !H");
        assert!(p.artificial);
        assert_eq!(p.forcing, Forcing::Round);
        assert_eq!(
            std("S=0+,H=0+,D=0+,C=0+,HCP=0+,Total=0+,ART,FG").forcing,
            Forcing::Game
        );
        assert_eq!(
            std("S=0+,H=0+,D=0+,C=0+,HCP=0+,Total=0+,GF").forcing,
            Forcing::Game
        );
        assert_eq!(
            std("S=0+,H=0+,D=0+,C=0+,HCP=0+,Total=0+,NAT,BAL").balanced,
            Some(true)
        );
        assert!(std("S=0+,H=0+,D=0+,C=0+,HCP=0+,Total=0+,(R)").artificial);
        let nat = std("S=0+,H=0+,D=0+,C=0+,HCP=0+,Total=0+,NAT,INV,S/O");
        assert!(!nat.artificial);
        assert_eq!(nat.forcing, Forcing::None);
        assert_eq!(nat.balanced, None);
    }

    #[test]
    fn standard_unknown_and_uncertain_items_are_ignored() {
        let p = std("S=0+,H=0+,D=0+,C=0+,HCP=8-16,Total=9-18,ART,CUE,KC=2,Ctrl_H=1,SPL,C=5+ OR D=5+,NOT BAL,(S=6,H=0-3) OR (H=6,S=0-3) :: Michaels");
        assert_eq!(p.hcp, Some(Range::new(8, 16)));
        // The OR'd clubs are not a certain length.
        assert_eq!(p.len[0], Some(Range::new(0, 13)));
        assert_eq!(p.balanced, None);
        // A key with no value, or a value that is no range, is skipped; so
        // a line with too few valid keys is not a standard line at all.
        assert!(parse_standard("S=x,H=,D=0+,C=0+").is_none());
        assert_eq!(std("S=x,H=0+,D=0+,C=0+,HCP=3+").len[3], None);
    }

    #[test]
    fn standard_markers_and_olympus_lines() {
        let p = std("Infos. S=5+,H=0+,D=0+,C=0+,HCP=11+,Total=12+ :: 5+ !S");
        assert_eq!(p.len[3], Some(Range::new(5, 13)));
        // WBridge5's Olympus form: no HCP, a dot at the end.
        let w = std("C=0-8,D=0-8,H=0-7,S=5-8,Total=2-25.");
        assert_eq!(w.len[3], Some(Range::new(5, 8)));
        assert_eq!(w.points, Some(Range::new(2, 25)));
    }

    #[test]
    fn free_text_keeps_the_heuristic_reading() {
        assert!(parse_standard("15-17 HCP, balanced").is_none());
        assert!(parse_standard("Stayman: asks for a 4-card major; artificial, forcing").is_none());
        assert_eq!(conds("5+ ♠; 11-21 HCP"), c(&["hcp=11..21", "S>=5"]));
        // Two or fewer keys in free text is not a line.
        assert!(parse_standard("HCP=15-17, Total=12+").is_none());
    }

    // Brill's predicate style (2026-12-22 daily): excerpts of the texts.
    #[test]
    fn predicate_conjunction() {
        // The weak jump shift 2S over 1H X.
        assert_eq!(
            conds("Preemptive - twicerebiddable('S') and hcp <= 7"),
            c(&["hcp<=7", "S>=6"])
        );
        assert_eq!(conds("C >= 5, HCP >= 4"), c(&["hcp>=4", "C>=5"]));
        assert_eq!(
            conds("[H_Points >= 6 and H >= 4 and hcp >= 4]"),
            c(&["hcp>=4", "H>=4"])
        );
    }

    #[test]
    fn predicate_disjunction_is_the_hull() {
        let t = "(HCP >= 7, S >= 3, HCP <= 11) or (HCP >= 7, Stopper in S, HCP <= 10)";
        // S is open in the second alternative.
        assert_eq!(conds(t), c(&["hcp=7..11"]));
        assert_eq!(
            conds("(C >= 5, HCP <= 16) or (C >= 6, HCP <= 15)"),
            c(&["hcp<=16", "C>=5"])
        );
        // An unknown predicate alternative opens the whole or.
        let t = "5+ hearts - (shapeopenings and hcp<= 21 and Opening1H) / ((HCP >= 12 and hcp<= 21) and Opening1H) / (lightmajoropening('H'))";
        assert_eq!(conds(t), c(&["H>=5"]));
        let t = "5+ hearts - (shapeopenings and hcp<= 21 and Opening1H) / ((HCP >= 12 and hcp<= 21) and Opening1H)";
        assert_eq!(conds(t), c(&["hcp<=21", "H>=5"]));
    }

    #[test]
    fn predicate_unknown_and_not_say_nothing() {
        assert!(conds("(Losers <= 6, controls >= 5) or (NOT Rebiddable(S), H >= S)").is_empty());
        assert!(conds("A, B or C").is_empty());
        // `not` is never read as its operand.
        assert_eq!(conds("hcp >= 10 and not hcp >= 15"), c(&["hcp>=10"]));
        assert_eq!(
            conds("[(rebiddable('S') and not game) | (spades > 5 and hcp<= 15)]"),
            c(&["S>=5"])
        );
    }

    #[test]
    fn natural_and_or_text() {
        assert_eq!(
            conds("No opening bid — fewer than 12 HCP and not shapeopenings"),
            c(&["hcp<=11"])
        );
        assert_eq!(
            conds("Nat — 12-17 HCP and 3+ !S and max 3 !C or 12-17 HCP and 4+ !S"),
            c(&["hcp=12..17", "S>=3"])
        );
        // A range is not an or.
        assert_eq!(
            conds("Nat — 4 or 5 hearts and 12-14 HCP"),
            c(&["hcp=12..14", "H=4..5"])
        );
    }

    #[test]
    fn description_then_standard_line() {
        let p = parse(
            "4+ !D, 4+ !C, 8-11 HCP [responsivedouble] - S=0+,H=0+,D=4+,C=4+,HCP=8-11,Total=8+",
            None,
        );
        assert_eq!(p.hcp, Some(Range::new(8, 11)));
        assert_eq!(p.len[1], Some(Range::new(4, 13)));
    }

    // Misreads found by the gap hunt of 2026-12-24 (dailies report).

    #[test]
    fn a_count_of_two_suits_is_each_suits() {
        assert_eq!(
            conds("Unusual 2NT: five or more hearts and clubs"),
            c(&["H>=5", "C>=5"])
        );
        assert_eq!(conds("5+ spades and hearts"), c(&["S>=5", "H>=5"]));
        assert_eq!(conds("5-5 in hearts and clubs"), c(&["H>=5", "C>=5"]));
        assert_eq!(conds("5-4 in spades & diamonds"), c(&["S>=4", "D>=4"]));
        // Still each its own count when both are written.
        assert_eq!(conds("5+ hearts and 4+ clubs"), c(&["H>=5", "C>=4"]));
        // A choice of suits is neither.
        assert!(conds("5+ hearts or spades").is_empty());
        // A denial of two suits is not read.
        assert!(conds("denies 4 hearts and spades").is_empty());
    }

    #[test]
    fn points_in_a_suit_are_not_hcp() {
        assert!(conds("17+ pts in !S").is_empty());
        assert!(conds("max 16 HCP or max 16 pts in !S").is_empty());
    }

    #[test]
    fn under_and_fewer_than_are_tops() {
        assert_eq!(conds("preemptive raise, under 10 points"), c(&["hcp<=9"]));
        assert_eq!(conds("below 12 HCP"), c(&["hcp<=11"]));
        assert_eq!(conds("fewer than 10 total points"), c(&["points<=9"]));
        assert_eq!(conds("fewer than twelve HCP"), c(&["hcp<=11"]));
        assert_eq!(conds("less than 6 points"), c(&["hcp<=5"]));
        // Brill's "under three spades": fewer than three.
        assert_eq!(
            conds("6-7 HCP, no fit, under three spades, under five hearts"),
            c(&["hcp=6..7", "S<=2", "H<=4"])
        );
    }

    #[test]
    fn a_choice_is_the_hull_never_one_half() {
        // Inside a clause.
        assert_eq!(
            conds("11-13 balanced or 10-12 unbalanced"),
            c(&["hcp=10..13"])
        );
        // Across clauses: the clause that starts with `or` and the one
        // before it.
        assert_eq!(
            conds("4+ diamonds, unbalanced, or balanced 11-13"),
            c(&["D>=4"])
        );
        assert_eq!(conds("5+ hearts, or 4 hearts and 4+ clubs"), c(&["H>=4"]));
        // A half that says nothing about a quantity leaves it open.
        let p = parse("Game-forcing, 22+ HCP or 9+ playing tricks", None);
        assert!(p.hcp.is_none(), "{p:?}");
        // The same text in either order reads the same.
        assert_eq!(
            conds("10-12 unbalanced or 11-13 balanced"),
            conds("11-13 balanced or 10-12 unbalanced")
        );
    }

    #[test]
    fn partners_range_is_not_the_callers() {
        assert_eq!(
            conds("Balanced game values opposite the 18-19 2N rebid"),
            c(&["balanced"])
        );
        assert_eq!(
            conds("invitational, facing partner's 15-17 notrump"),
            Vec::<String>::new()
        );
        assert_eq!(conds("8-9 HCP opposite a 15-17 1NT"), c(&["hcp=8..9"]));
        assert!(conds("raise of partner’s 5+ hearts").is_empty());
        // Only the quantity after it: the rest of the clause is the caller's.
        assert_eq!(
            conds("preference to partner's suit with 11-12"),
            c(&["hcp=11..12"])
        );
        assert_eq!(
            conds("game opposite a 15-17 notrump with two or more hearts"),
            c(&["H>=2"])
        );
    }

    /// An `or` is never narrower than any alternative read alone.
    #[test]
    fn or_never_narrower_than_an_alternative() {
        let alts = [
            "hcp >= 12 and hcp <= 14",
            "hcp >= 15, S >= 5",
            "H >= 4 and hcp <= 9",
            "S >= 6",
            "foo(1)",
        ];
        for a in alts {
            for b in alts {
                let alone = parse(a, None);
                let both = parse(&format!("({a}) or ({b})"), None);
                let wider = |x: Option<Range>, y: Option<Range>| match (x, y) {
                    (_, None) => true,
                    (Some(x), Some(y)) => y.lo <= x.lo && y.hi >= x.hi,
                    (None, Some(_)) => false,
                };
                assert!(wider(alone.hcp, both.hcp), "{a} or {b}");
                for s in 0..4 {
                    assert!(wider(alone.len[s], both.len[s]), "{a} or {b}");
                }
            }
        }
    }

    // ── Brill Cup 2026 fixes ─────────────────────────────────────────

    #[test]
    fn the_alert_marker_is_not_part_of_the_line() {
        let line = "S=2-5,H=1-3,D=1-5,C=1-5,HCP=11-17,Total=0+,ART :: 11-17 HCP";
        let plain = std(line);
        assert_eq!(plain.len[3], Some(Range::new(2, 5)));
        for marked in [
            format!("* {line}"),
            format!("*{line}"),
            format!("*  {line}"),
        ] {
            let p = std(&marked);
            assert_eq!(p, plain, "{marked}");
        }
        assert_eq!(parse(&format!("* {line}"), None), parse(line, None));
        // After `Infos.`.
        assert_eq!(std(&format!("Infos. * {line}")), plain);
    }

    #[test]
    fn a_statistic_is_not_a_shape_promise() {
        // Learned tendencies: balanced on 49% of the hands.
        assert_eq!(
            conds("Typical 11-19 HCP, balanced on 242 of 496 hands. Learned tendencies only."),
            c(&["hcp=11..19"])
        );
        assert_eq!(
            conds("Typical 12-14 HCP, balanced on 95 of 100 hands"),
            c(&["hcp=12..14", "balanced"])
        );
        assert_eq!(
            conds("balanced on 9 of 10 hands"),
            c(&["balanced"]),
            "90% is a promise"
        );
        assert_eq!(conds("balanced on 8 of 10 hands"), Vec::<String>::new());
        assert_eq!(conds("unbalanced in 3 of 10 hands"), Vec::<String>::new());
        // The rest of the clause list still reads.
        assert_eq!(
            conds("Typical 13-19 HCP, balanced on 64 of 107 hands, 4-6 diamonds"),
            c(&["hcp=13..19", "D=4..6"])
        );
        // Plain statements are untouched.
        assert_eq!(conds("15-17 HCP, balanced"), c(&["hcp=15..17", "balanced"]));
    }

    #[test]
    fn or_items_are_the_hull_of_their_alternatives() {
        // Different keys: each key some alternative leaves open stays open.
        let p = std("S=3-4 OR HCP=18+,H=0-2,D=3-5,C=3-5,HCP=(10)11+,Total=12+");
        assert_eq!(p.len[3], None, "an OR across keys narrows nothing");
        assert_eq!(p.len[2], Some(Range::new(0, 2)));
        assert_eq!(p.hcp, Some(Range::new(10, MAX_HCP)));
        // The same key: the hull, meeting the plain range.
        let p = std("S=0-13,H=0-13,D=0-13,C=0-13,HCP=11-14 OR HCP=18+,Total=0+");
        assert_eq!(p.hcp, Some(Range::new(11, MAX_HCP)));
        let p = std("S=2-5,H=2-5,D=2-5,C=2-5,HCP=0-40,HCP=11-14 OR HCP=16-17");
        assert_eq!(p.hcp, Some(Range::new(11, 17)), "met with the plain range");
        let p = std("HCP=0-40 OR HCP=3,S=2-6,H=2-6,D=0+,C=0+");
        assert_eq!(p.hcp, Some(Range::new(0, 37)));
        let p = std("S=4+ OR S=6+,H=0+,D=0+,C=0+,HCP=0+,Total=0+");
        assert_eq!(p.len[3], Some(Range::new(4, 13)));
        // An alternative that is no known key is open: nothing is read.
        let p = std("S=0+,H=0+,D=0+,C=0+,HCP=15-17,Total=0+,H=5+ OR KC=1");
        assert_eq!(p.len[2], Some(Range::new(0, 13)));
        // The keys of an OR item count toward being a standard line.
        assert!(parse_standard("S=3-4 OR HCP=18+,H=0-2 OR HCP=18+,D=3-5 OR HCP=18+").is_some());
        // `NOT` stays skipped.
        let p = std("S=0+,H=0+,D=0+,C=0+,HCP=15-17,NOT BAL");
        assert_eq!(p.balanced, None);
    }

    #[test]
    fn soft_ranges_widen_only_when_asked() {
        let p = parse("11-17 HCP, 2-5 spades, 6+ hearts", None);
        assert_eq!(p.clone().widened((0, 0)), p);
        let w = p.widened((2, 1));
        assert_eq!(w.hcp, Some(Range::new(9, 19)));
        assert_eq!(w.len[3], Some(Range::new(1, 6)));
        assert_eq!(w.len[2], Some(Range::new(5, 13)), "an open top stays open");
    }

    #[test]
    fn alternatively_is_an_or() {
        assert_eq!(
            conds("11-13 HCP, 4+ hearts. Alternatively, 15-17 HCP, 5+ hearts"),
            c(&["hcp=11..17", "H>=4"])
        );
        // An alternative that leaves a quantity open opens it.
        assert_eq!(
            conds("10 to 25 total points, 4 total aces. Alternatively, 4 total aces"),
            Vec::<String>::new()
        );
        // Counts of aces and kings are not points.
        assert_eq!(
            conds("4 total aces, 4 total kings. Alternatively, 3 total aces, 5 total kings"),
            Vec::<String>::new()
        );
        assert_eq!(
            conds("10 to 25 total points, 4 total aces, 4 total kings"),
            c(&["points=10..25"])
        );
        assert_eq!(
            conds("12-14 HCP. Alternatively, 18+ HCP, balanced"),
            c(&["hcp>=12"])
        );
    }
}
