//! Brill's predicate-style explanation texts: an expression over the
//! hand, as the part of an announced meaning after a separator (` :: `,
//! ` - `, ` — `), inside `[..]`, or the whole text:
//!
//! ```text
//! Preemptive - twicerebiddable('S') and hcp <= 7
//! 5+ hearts - (shapeopenings and hcp<= 21 and Opening1H) / (lightmajoropening('H'))
//! (HCP >= 7, S >= 3, HCP <= 11) or (HCP >= 7, Stopper in S, HCP <= 10)
//! Nat — 12-17 HCP and 4+ !S and max 3 !C or 6+ !S and 10+ HCP
//! ```
//!
//! The expression is split into `or` / `and` / `,` / `|` / `&` / ` / `
//! structure (`not` and unknown parts included) and every leaf is read
//! for what it certainly says about the hand:
//!
//! - `hcp <= 7`, `HCP >= 12`, `tp >= 5`, `S >= 3`, `hearts > 5`, `H = 4`
//!   (numbers on the right; `<`, `<=`, `>`, `>=`, `=`, `==`);
//! - `twicerebiddable('S')`: six or more spades (Rick, 2026-12-22);
//!   `rebiddable('S')`: five or more (assumed: a quality predicate, so
//!   only the least a suit that can be rebid has);
//! - `balanced`;
//! - any other leaf is read as prose by the heuristic reader (`4+ !S`,
//!   `max 3 !C`, `fewer than 12 HCP`), which reads what it can place.
//!
//! Soundness over coverage. An `and` keeps what each part says and drops
//! the parts it cannot read (a missing conjunct only widens); an `or` is
//! the hull of its alternatives' ranges for a quantity, and a quantity an
//! alternative leaves open is open for the whole `or` (an unknown
//! predicate is an alternative that constrains nothing). `not` reads as
//! nothing. A level mixing `,` with `or` has no certain grouping and
//! reads as nothing. Parts that cannot hold together (an empty
//! intersection) leave that quantity unread, as everywhere in the parser.

use super::parse::parse_prose;
use super::Parsed;
use crate::knowledge::Range;

const MAX_HCP: i32 = 37;

/// A hand description with nothing said.
fn top() -> Parsed {
    Parsed::default()
}

fn ranges_of(p: Parsed) -> Parsed {
    Parsed {
        hcp: p.hcp,
        points: p.points,
        len: p.len,
        balanced: p.balanced,
        artificial: false,
        forcing: crate::position::Forcing::None,
    }
}

fn meet(a: Option<Range>, b: Option<Range>) -> Option<Range> {
    match (a, b) {
        (Some(x), Some(y)) => {
            let m = x.intersect(y);
            // Parts that cannot hold together leave the quantity unread.
            (!m.is_empty()).then_some(m)
        }
        (Some(x), None) | (None, Some(x)) => Some(x),
        (None, None) => None,
    }
}

fn join(a: Option<Range>, b: Option<Range>) -> Option<Range> {
    match (a, b) {
        (Some(x), Some(y)) => Some(Range::new(x.lo.min(y.lo), x.hi.max(y.hi))),
        _ => None,
    }
}

/// Both parts hold. A quantity the two read to disjoint ranges (so cannot
/// both hold) is unread.
pub(super) fn and(a: &Parsed, b: &Parsed) -> Parsed {
    let mut out = top();
    out.hcp = meet(a.hcp, b.hcp);
    out.points = meet(a.points, b.points);
    for s in 0..4 {
        out.len[s] = meet(a.len[s], b.len[s]);
    }
    out.balanced = match (a.balanced, b.balanced) {
        (Some(x), Some(y)) => (x == y).then_some(x),
        (Some(x), None) | (None, Some(x)) => Some(x),
        (None, None) => None,
    };
    out
}

/// One of the two holds: the hull, and only what both say something about.
pub(super) fn or(a: &Parsed, b: &Parsed) -> Parsed {
    let mut out = top();
    out.hcp = join(a.hcp, b.hcp);
    out.points = join(a.points, b.points);
    for s in 0..4 {
        out.len[s] = join(a.len[s], b.len[s]);
    }
    out.balanced = match (a.balanced, b.balanced) {
        (Some(x), Some(y)) if x == y => Some(x),
        _ => None,
    };
    out
}

/// Spellings that mean a range, so the structure split does not cut them:
/// `5 or more` is `5+`, `5 or less` `5-`, `4 or 5` `4-5`.
fn protect(text: &str) -> String {
    let mut s = text
        .to_lowercase()
        .replace(" or more", "+")
        .replace(" or longer", "+")
        .replace(" or better", "+")
        .replace(" or less", "-")
        .replace(" or fewer", "-");
    let mut from = 0;
    while let Some(p) = s[from..].find(" or ") {
        let at = from + p;
        let digit_before = s[..at]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_ascii_digit());
        let digit_after = s[at + 4..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit());
        if digit_before && digit_after {
            s.replace_range(at..at + 4, "-");
            from = at;
        } else {
            from = at + 4;
        }
    }
    s
}

struct P<'a> {
    s: &'a [u8],
    i: usize,
}

impl P<'_> {
    fn rest_starts(&self, pat: &str) -> bool {
        self.s[self.i..].starts_with(pat.as_bytes())
    }

    fn skip_ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i] == b' ' {
            self.i += 1;
        }
    }

    /// An operator at the cursor: `and`, `or` or `,`; consumed.
    fn operator(&mut self) -> Option<char> {
        self.skip_ws();
        for (pat, op) in [
            ("and ", 'a'),
            ("or ", 'o'),
            ("& ", 'a'),
            ("&", 'a'),
            ("| ", 'o'),
            ("|", 'o'),
            ("/ ", 'o'),
            (", ", ','),
            (",", ','),
        ] {
            let word = pat.as_bytes()[0].is_ascii_alphabetic() || pat == "/ ";
            let boundary = self.i == 0 || matches!(self.s[self.i - 1], b' ' | b')');
            if self.rest_starts(pat) && (boundary || !word) {
                self.i += pat.len();
                return Some(op);
            }
        }
        None
    }

    /// Text up to the next operator or closing paren at this level;
    /// parentheses inside it (a call, an annotation) are kept whole.
    fn leaf(&mut self) -> String {
        let start = self.i;
        let mut depth = 0i32;
        while self.i < self.s.len() {
            let c = self.s[self.i];
            match c {
                b'(' => depth += 1,
                b')' => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                }
                _ if depth == 0 => {
                    let at_boundary = self.i == start || self.s[self.i - 1] == b' ';
                    if (at_boundary
                        && (self.rest_starts("and ")
                            || self.rest_starts("or ")
                            || self.rest_starts("/ ")))
                        || c == b','
                        || c == b'|'
                        || c == b'&'
                    {
                        break;
                    }
                }
                _ => {}
            }
            self.i += 1;
        }
        String::from_utf8_lossy(&self.s[start..self.i])
            .trim()
            .to_string()
    }

    fn unary(&mut self) -> Parsed {
        self.skip_ws();
        let negated = self.rest_starts("not ");
        if negated {
            self.i += 4;
            self.skip_ws();
        }
        let r = if self.rest_starts("(") {
            self.i += 1;
            let r = self.level();
            self.skip_ws();
            if self.rest_starts(")") {
                self.i += 1;
            }
            // A group followed by more of the same leaf ("(x) and"): the
            // operators are the caller's.
            r
        } else {
            let leaf = self.leaf();
            read_leaf(&leaf)
        };
        if negated {
            top()
        } else {
            r
        }
    }

    /// `a and b or c, d` ... one level: operands joined by operators.
    fn level(&mut self) -> Parsed {
        let mut operands = vec![self.unary()];
        let mut ops = Vec::new();
        loop {
            self.skip_ws();
            if self.i >= self.s.len() || self.rest_starts(")") {
                break;
            }
            match self.operator() {
                Some(op) => {
                    ops.push(op);
                    operands.push(self.unary());
                }
                // Something that is no operator: step over it so a stray
                // character cannot stall the parse.
                None => self.i += 1,
            }
        }
        let has_or = ops.contains(&'o');
        let has_comma = ops.contains(&',');
        if has_or && has_comma {
            // "A, B or C": no certain grouping.
            return top();
        }
        if has_or {
            // `and` binds tighter than `or`; commas are `and`.
            let mut alts: Vec<Parsed> = Vec::new();
            let mut cur = operands[0].clone();
            for (k, op) in ops.iter().enumerate() {
                if *op == 'o' {
                    alts.push(cur);
                    cur = operands[k + 1].clone();
                } else {
                    cur = and(&cur, &operands[k + 1]);
                }
            }
            alts.push(cur);
            let mut it = alts.into_iter();
            let first = it.next().unwrap_or_else(top);
            it.fold(first, |a, b| or(&a, &b))
        } else {
            operands.iter().fold(top(), |a, b| and(&a, b))
        }
    }
}

/// A comparison in the leaf: the left side, the operator and the number on
/// the right (`None` when the right is not a plain number).
fn comparison(leaf: &str) -> Option<(&str, &str, Option<i32>)> {
    for op in ["<=", ">=", "==", "!=", "<", ">", "="] {
        if let Some(k) = leaf.find(op) {
            let (l, r) = (leaf[..k].trim(), leaf[k + op.len()..].trim());
            let n = (!r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()))
                .then(|| r.parse::<i32>().ok())
                .flatten();
            return Some((l, op, n));
        }
    }
    None
}

fn suit_index(w: &str) -> Option<usize> {
    Some(match w {
        "c" | "clubs" => 0,
        "d" | "diamonds" => 1,
        "h" | "hearts" => 2,
        "s" | "spades" => 3,
        _ => return None,
    })
}

fn is_ident(w: &str) -> bool {
    !w.is_empty() && w.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// The range a comparison puts on a count.
fn bound(op: &str, n: i32, max: i32) -> Option<Range> {
    Some(match op {
        "<=" => Range::new(0, n),
        "<" => Range::new(0, n - 1),
        ">=" => Range::new(n, max),
        ">" => Range::new(n + 1, max),
        "=" | "==" => Range::point(n),
        _ => return None,
    })
    .filter(|r| !r.is_empty())
}

/// A call like `twicerebiddable('S')`: its lower-case name and the suit.
fn suit_call(leaf: &str) -> Option<(&str, usize)> {
    let open = leaf.find('(')?;
    let name = leaf[..open].trim();
    let arg = leaf[open + 1..].strip_suffix(')')?;
    let arg = arg.trim().trim_matches(|c| c == '\'' || c == '"').trim();
    Some((name, suit_index(arg)?))
}

fn read_leaf(leaf: &str) -> Parsed {
    let leaf = leaf.trim();
    let mut p = top();
    if leaf.is_empty() {
        return p;
    }
    let compares = comparison(leaf).filter(|(l, _, _)| {
        // "5+!C; 4-!D; 4=!H" is shape, not a comparison.
        !(l.contains([';', '!', '♠', '♥', '♦', '♣'])
            || l.ends_with(|c: char| c.is_ascii_digit() || c == '+' || c == '-'))
    });
    if let Some((l, op, n)) = compares {
        // Anything compared is never fed to the prose reader, which would
        // take `controls >= 5` for words: a quantity we know is read,
        // the rest says nothing.
        if let (true, Some(n)) = (is_ident(l), n) {
            match l {
                "hcp" => p.hcp = bound(op, n, MAX_HCP),
                "tp" | "totalpoints" | "total_points" => p.points = bound(op, n, MAX_HCP + 13),
                _ => {
                    if let Some(s) = suit_index(l) {
                        p.len[s] = bound(op, n, 13);
                    }
                }
            }
        }
        return p;
    }
    if let Some((name, s)) = suit_call(leaf) {
        match name {
            "twicerebiddable" | "twice_rebiddable" => p.len[s] = Some(Range::new(6, 13)),
            "rebiddable" => p.len[s] = Some(Range::new(5, 13)),
            _ => {}
        }
        return p;
    }
    // A bare keyword.
    if leaf == "balanced" {
        p.balanced = Some(true);
        return p;
    }
    // "rebiddable !H", "twice-rebiddable !S" in the prose form.
    let words: Vec<&str> = leaf.split_whitespace().collect();
    if let [kind, suit] = words.as_slice() {
        let suit = suit.trim_start_matches('!');
        if let Some(s) = suit_index(suit) {
            match *kind {
                "rebiddable" => p.len[s] = Some(Range::new(5, 13)),
                "twice-rebiddable" | "twicerebiddable" => p.len[s] = Some(Range::new(6, 13)),
                _ => {}
            }
            if !p.is_empty() {
                return p;
            }
        }
    }
    // A call of an unknown predicate (`Opening1H`, `Takeout(H, -1)`).
    if leaf.contains('(') && leaf.split('(').next().is_some_and(|n| is_ident(n.trim())) {
        return p;
    }
    // A single bare identifier is a predicate name we do not read.
    if is_ident(leaf) && leaf != "balanced" {
        return p;
    }
    ranges_of(parse_prose(leaf, None))
}

/// What an expression says about the hand (ranges and balanced only).
pub(super) fn parse_expression(text: &str) -> Parsed {
    let s = protect(text);
    let mut p = P {
        s: s.as_bytes(),
        i: 0,
    };
    // A top-level level that stops early on a stray `)`: read the rest too.
    let mut out = p.level();
    while p.i < p.s.len() {
        p.i += 1;
        out = and(&out, &p.level());
    }
    out
}

/// The expression parts of a text and the prose left. `[..]` groups that
/// look like expressions, the tail after the first ` :: `, ` - `, ` — `
/// or ` -- ` outside brackets, or the whole text when it is itself an
/// expression (it compares something).
pub(super) fn split(text: &str) -> (String, Vec<String>) {
    let mut exprs = Vec::new();
    let mut prose = String::new();
    // Bracket groups.
    let mut rest = text;
    while let Some(a) = rest.find('[') {
        let Some(b) = rest[a..].find(']') else { break };
        let inner = &rest[a + 1..a + b];
        prose.push_str(&rest[..a]);
        if looks_like_expression(inner) {
            exprs.push(inner.to_string());
        }
        rest = &rest[a + b + 1..];
    }
    prose.push_str(rest);
    // `{Tag}` annotations are names.
    let mut cleaned = String::new();
    let mut skip = 0;
    for c in prose.chars() {
        match c {
            '{' => skip += 1,
            '}' if skip > 0 => skip -= 1,
            _ if skip == 0 => cleaned.push(c),
            _ => {}
        }
    }
    let mut prose = cleaned.trim().to_string();
    // Separators: the first ends the prose, and every later one ends an
    // expression (each piece is a statement about the hand of its own).
    let seps = [" :: ", " — ", " -- ", " - "];
    let mut pieces = Vec::new();
    let mut at = 0;
    let mut cur = prose.as_str();
    while let Some((k, len)) = seps
        .iter()
        .filter_map(|s| cur.find(s).map(|k| (k, s.len())))
        .min_by_key(|(k, _)| *k)
    {
        pieces.push(&cur[..k]);
        cur = &cur[k + len..];
        at += 1;
    }
    if at > 0 {
        pieces.push(cur);
        let mut it = pieces.into_iter();
        let head = it.next().unwrap_or("").trim().to_string();
        exprs.extend(it.map(|p| p.trim().to_string()).filter(|p| !p.is_empty()));
        prose = head;
    } else if looks_like_expression(&prose) {
        exprs.push(std::mem::take(&mut prose));
    }
    (prose, exprs)
}

fn looks_like_expression(t: &str) -> bool {
    t.contains(">=")
        || t.contains("<=")
        || t.contains("==")
        || t.contains(" = ")
        || t.contains(" > ")
        || t.contains(" < ")
        || t.contains(" | ")
        || t.contains("('")
}
