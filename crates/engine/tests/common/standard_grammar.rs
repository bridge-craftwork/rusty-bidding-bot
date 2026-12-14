//! A small reader of the robot explanation standard's line (Thorvald
//! Aagaard's draft, sections 4.1, 4.4, 4.5 and 4.7), for tests: it accepts
//! what the draft's grammar accepts and says where a line does not fit.
//!
//! ```text
//! line   := ranges [ " :: " text ]
//! ranges := item ( "," item )* [ "." ]
//! item   := term ( " OR " term )*
//! term   := [ "NOT " ] ( token | flag | "(" item ( "," item )* ")" )
//! token  := key "=" value
//! value  := [ "(" n ")" ] range [ "(" n ")" ]
//! range  := n "-" m | n "+" | n
//! ```
//!
//! Included with `#[path]` by the tests that read lines.
#![allow(dead_code)]

/// A line, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    /// The top-level `key=value` tokens, in order.
    pub tokens: Vec<(String, String)>,
    /// The top-level flags, in order.
    pub flags: Vec<String>,
    /// The readable text; `None` when the line has no ` :: `.
    pub text: Option<String>,
}

impl Parsed {
    pub fn token(&self, key: &str) -> Option<&str> {
        self.tokens
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// The six keys every line carries, in the order we write them.
pub const REQUIRED: [&str; 6] = ["S", "H", "D", "C", "HCP", "Total"];

pub fn parse(line: &str) -> Result<Parsed, String> {
    if line.contains('\n') || line.contains('\r') {
        return Err("a line break".into());
    }
    let (ranges, text) = match line.split_once(" :: ") {
        Some((r, t)) => (r, Some(t.to_string())),
        None => (line, None),
    };
    if let Some(t) = &text {
        if t.contains(" :: ") {
            return Err(format!("the text contains \" :: \": {t:?}"));
        }
    }
    let ranges = ranges.strip_suffix('.').unwrap_or(ranges);
    let mut p = P {
        s: ranges.as_bytes(),
        i: 0,
    };
    let mut tokens = Vec::new();
    let mut flags = Vec::new();
    loop {
        match p.item(0)? {
            Item::Token(k, v) => tokens.push((k, v)),
            Item::Flag(f) => flags.push(f),
            Item::Complex => {}
        }
        if p.eat(",") {
            continue;
        }
        break;
    }
    if p.i != p.s.len() {
        return Err(format!("unread input at {}: {:?}", p.i, &ranges[p.i..]));
    }
    Ok(Parsed {
        tokens,
        flags,
        text,
    })
}

#[derive(Debug)]
enum Item {
    Token(String, String),
    Flag(String),
    /// An `OR`, `NOT` or bracketed item.
    Complex,
}

struct P<'a> {
    s: &'a [u8],
    i: usize,
}

impl P<'_> {
    fn rest(&self) -> &str {
        std::str::from_utf8(&self.s[self.i..]).unwrap()
    }

    fn eat(&mut self, t: &str) -> bool {
        if self.rest().starts_with(t) {
            self.i += t.len();
            true
        } else {
            false
        }
    }

    /// item := term ( " OR " term )*
    fn item(&mut self, depth: usize) -> Result<Item, String> {
        let first = self.term(depth)?;
        let mut complex = false;
        while self.eat(" OR ") {
            self.term(depth)?;
            complex = true;
        }
        Ok(if complex { Item::Complex } else { first })
    }

    /// term := [ "NOT " ] ( token | flag | "(" item ( "," item )* ")" )
    fn term(&mut self, depth: usize) -> Result<Item, String> {
        let not = self.eat("NOT ");
        let item = if self.rest().starts_with("(R)") {
            // A flag, not a group: checked before a group is read.
            self.i += 3;
            Item::Flag("(R)".into())
        } else if self.eat("(") {
            self.item(depth + 1)?;
            while self.eat(",") {
                self.item(depth + 1)?;
            }
            if !self.eat(")") {
                return Err(format!("missing ) at {}", self.i));
            }
            Item::Complex
        } else {
            self.atom()?
        };
        Ok(if not { Item::Complex } else { item })
    }

    /// token | flag: up to the next `,`, `)` or ` OR `.
    fn atom(&mut self) -> Result<Item, String> {
        let start = self.i;
        // Brackets inside a value are edges, not groups.
        let mut edge = 0;
        let mut after_eq = false;
        while self.i < self.s.len() {
            let r = self.rest();
            let c = self.s[self.i];
            if edge == 0 && (r.starts_with(',') || r.starts_with(')') || r.starts_with(" OR ")) {
                break;
            }
            match c {
                b'=' => after_eq = true,
                b'(' if after_eq => edge += 1,
                b')' if edge > 0 => edge -= 1,
                _ => {}
            }
            self.i += 1;
        }
        let atom = std::str::from_utf8(&self.s[start..self.i]).unwrap();
        if atom.is_empty() {
            return Err(format!("empty item at {start}"));
        }
        match atom.split_once('=') {
            Some((k, v)) => {
                let key_ok = k.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                    && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
                if !key_ok {
                    return Err(format!("bad key {k:?}"));
                }
                value(v).map_err(|e| format!("{k}={v}: {e}"))?;
                Ok(Item::Token(k.to_string(), v.to_string()))
            }
            None => {
                let flag_ok = atom
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || "/_-".contains(c));
                if flag_ok {
                    Ok(Item::Flag(atom.to_string()))
                } else {
                    Err(format!("bad flag {atom:?}"))
                }
            }
        }
    }
}

/// value := [ "(" n ")" ] range [ "(" n ")" ]
fn value(v: &str) -> Result<(), String> {
    let mut v = v;
    if let Some(r) = v.strip_prefix('(') {
        let (n, rest) = r.split_once(')').ok_or("unclosed (")?;
        number(n)?;
        v = rest;
    }
    // The range runs up to a trailing "(n)".
    let (range, edge) = match v.find('(') {
        Some(k) => (&v[..k], Some(&v[k..])),
        None => (v, None),
    };
    if let Some(e) = edge {
        let n = e.strip_prefix('(').and_then(|e| e.strip_suffix(')'));
        number(n.ok_or("bad trailing edge")?)?;
    }
    if let Some(n) = range.strip_suffix('+') {
        number(n)
    } else if let Some((a, b)) = range.split_once('-') {
        number(a)?;
        number(b)?;
        if a.parse::<i32>().unwrap() > b.parse::<i32>().unwrap() {
            return Err("range runs backwards".into());
        }
        Ok(())
    } else {
        number(range)
    }
}

fn number(n: &str) -> Result<(), String> {
    if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) {
        Ok(())
    } else {
        Err(format!("{n:?} is not a number"))
    }
}

/// What a line of ours must satisfy beyond the grammar: the six keys in
/// order, a text only when it says something, a convention name only before
/// the first `": "`, and nothing beyond.
pub fn check_ours(line: &str) -> Result<Parsed, String> {
    let p = parse(line)?;
    let keys: Vec<&str> = p.tokens.iter().take(6).map(|(k, _)| k.as_str()).collect();
    if keys != REQUIRED {
        return Err(format!("keys are {keys:?}"));
    }
    if p.tokens.len() != 6 {
        return Err("more than the six keys".into());
    }
    if let Some(t) = &p.text {
        if t.trim().is_empty() || line.ends_with(" ::") || line.ends_with(" :: ") {
            return Err("an empty text after \" :: \"".into());
        }
        if t.matches(": ").count() > 1 {
            return Err(format!("a second \": \" in the text {t:?}"));
        }
        if t.ends_with(':') {
            return Err("the text ends with a colon".into());
        }
    }
    Ok(p)
}
