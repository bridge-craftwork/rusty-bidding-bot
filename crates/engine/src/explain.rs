//! What the table is told about a call (`Step::announcement`): the rule's
//! description, then what the call showed that the description does not
//! already say. People read it in a tooltip; robots read it too: Brill
//! (rusty-seat-service, docs/seat-api.txt §5) takes suit lengths, HCP
//! ranges and the words *artificial*, *forcing*, *game forcing* and
//! *transfer* out of this text, so those are what it adds, with suits
//! spelled out: "5+ spades; 10-21 HCP", "Stayman: asks for a 4-card major;
//! artificial, forcing one round".
//!
//! A bound is stated only when this call narrowed it, it is not implied by
//! something else, and it is worth reading: a heart maximum of 8 after five
//! spades is the hand's arithmetic, an HCP maximum of 25 after partner's 15-17
//! notrump is the deck's, and "1+ clubs" or "0-9 spades" says nothing a reader
//! would act on. A low HCP floor is worse than nothing, since a reader takes
//! "5+ HCP" for the strength shown; a raise that shows 13+ support points
//! says that instead.
//!
//! People and robots want different texts (issue #98), so the text is
//! written for an `Audience`: the step keeps what the call showed
//! (`Announced`) and renders it for whoever asks (`Step::announcement_for`).

use serde::Serialize;

use crate::{Forcing, Range, SeatKnowledge, Tri};

/// Who reads the text. `Human` is the classroom, the auction explorer, the
/// CLI and the WASM default; `Brill` is the seat service, whose opponents
/// are robots that pull lengths, HCP ranges and a few keywords out of free
/// text (rusty-seat-service docs/seat-api.txt §5: length, point range and
/// the words *artificial*, *forcing*, *game forcing* and *transfer*).
///
/// `Brill` words the text the way a heuristic parser reads it:
/// - lengths in digits: "five or more hearts" is "5+ hearts", "at most
///   one diamond" is "0-1 diamonds", "six hearts" is "6 hearts";
/// - a transfer names its target ("transfer to spades" after Texas);
/// - no negated "forcing" for a substring match to misread: "not forcing"
///   and "non-forcing" are "passable", "forcing to game" is "game forcing".
///
/// The thresholds are the same for both (the `Policy` keeps them apart for
/// when they are not). Lower floors were tried on Stayman, Jacoby
/// transfer, Splinters and Jacoby 2NT deals and only misled: "5+ HCP"
/// beside "13+ support points" (Jacoby 2NT) reads as the strength shown,
/// and a 2-card floor puts "2+ diamonds" on keycard asks and signoffs,
/// which a parser can take for the suit the call shows.
///
/// `Standard` is the robot explanation standard (Thorvald Aagaard's draft,
/// docs/drafts/explanation-standard-plan.md): one line,
/// `<ranges> :: <text>`, the ranges the whole hand shown so far and the
/// text only what this call adds ([`Standard`]).
///
/// `Human` is the text as it always was.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Audience {
    #[default]
    Human,
    Brill,
    Standard,
}

impl Audience {
    pub const ALL: [Audience; 3] = [Audience::Human, Audience::Brill, Audience::Standard];

    pub fn as_str(self) -> &'static str {
        match self {
            Audience::Human => "human",
            Audience::Brill => "brill",
            Audience::Standard => "standard",
        }
    }

    fn policy(self) -> Policy {
        match self {
            Audience::Human => Policy {
                hcp_floor: HCP_FLOOR,
                length_floor: LENGTH_FLOOR,
                length_ceiling: LENGTH_CEILING,
                robot: false,
            },
            // The standard's text takes the same thresholds and robot
            // wording; `Announced::standard` writes it.
            Audience::Brill | Audience::Standard => Policy {
                hcp_floor: HCP_FLOOR,
                length_floor: LENGTH_FLOOR,
                length_ceiling: LENGTH_CEILING,
                robot: true,
            },
        }
    }
}

impl std::fmt::Display for Audience {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for Audience {
    type Err = String;
    fn from_str(s: &str) -> Result<Audience, String> {
        match s.to_ascii_lowercase().as_str() {
            "human" => Ok(Audience::Human),
            "brill" => Ok(Audience::Brill),
            "standard" => Ok(Audience::Standard),
            _ => Err(format!(
                "audience must be human, brill or standard, not {s:?}"
            )),
        }
    }
}

/// What an audience is told, as numbers and switches.
struct Policy {
    hcp_floor: i32,
    length_floor: i32,
    length_ceiling: i32,
    /// Lengths in digits, the transfer's target, no negated "forcing".
    robot: bool,
}

/// What one call showed, as the engine read it.
pub struct Shown<'a> {
    /// The rule's description of the call (may be empty).
    pub description: &'a str,
    /// The caller, before and after the call.
    pub before: &'a SeatKnowledge,
    pub after: &'a SeatKnowledge,
    /// The other three seats after the call, for what the deck implies.
    pub others: [&'a SeatKnowledge; 3],
    /// The rule marked the call artificial.
    pub artificial: bool,
    /// The force this call set (`None` when it set none).
    pub forcing: Forcing,
    /// The caller's side's agreed suit, by index into
    /// `SeatKnowledge::len` (C D H S): support points are stated in it only.
    pub trump: Option<usize>,
}

/// Suits as a hand is written, by index into `SeatKnowledge::len` (C D H S).
const SUITS: [(usize, &str); 4] = [(3, "spades"), (2, "hearts"), (1, "diamonds"), (0, "clubs")];

/// The least HCP floor worth stating.
const HCP_FLOOR: i32 = 6;
/// The least suit-length floor, and the greatest suit-length ceiling, worth
/// stating.
const LENGTH_FLOOR: i32 = 3;
const LENGTH_CEILING: i32 = 6;

/// The part of a seat's knowledge an explanation reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sketch {
    pub hcp: Range,
    /// C D H S.
    pub len: [Range; 4],
    pub balanced: Tri,
    /// Support points, C D H S.
    pub tp: [Range; 4],
    /// Total points in whole points, [notrump, suit] (`whole_points`).
    pub total: [Range; 2],
    /// The HCP range at its likely ends, within `hcp` (`likely_hcp`).
    pub likely_hcp: Range,
}

impl From<&SeatKnowledge> for Sketch {
    fn from(k: &SeatKnowledge) -> Sketch {
        Sketch {
            hcp: k.hcp,
            len: k.len,
            balanced: k.balanced,
            tp: k.tp,
            total: [k.whole_points(0), k.whole_points(1)],
            likely_hcp: k.likely_hcp(),
        }
    }
}

/// What kind of call this is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CallKind {
    #[default]
    Bid,
    Pass,
    Double,
    Redouble,
}

/// What one call showed, kept with its step (`Step::announced`), so the
/// knowledge is worked out once and the text rendered for any audience.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Announced {
    /// The rule's description of the call (may be empty).
    pub description: String,
    pub before: Sketch,
    pub after: Sketch,
    pub others: [Sketch; 3],
    pub artificial: bool,
    pub forcing: Forcing,
    /// The agreed suit, C D H S index: support points are stated in it.
    pub trump: Option<usize>,
    /// The suit the call asks partner to bid when it is a transfer (C D H
    /// S index); only `Audience::Brill` states it.
    pub transfer: Option<usize>,
    /// Bid, pass, double or redouble (`Audience::Standard`'s NAT flag).
    pub call_kind: CallKind,
    /// A rule read the call (`Step::rule`).
    pub has_rule: bool,
    /// The call is not natural by the rule's own marks: its `alert` flag
    /// (not the regulator's), or a side suit under the game in the agreed
    /// suit (`Position::alerted`).
    pub rule_alerted: bool,
    /// The kind of question this call set (`SideState::ask`), if any.
    pub ask: Option<String>,
    /// The kind of partner's question this call answers, if any.
    pub answers: Option<String>,
    /// The name of the convention the rule's module belongs to (the
    /// definition's name), when it is a convention or a defence.
    pub convention: Option<String>,
}

impl Default for Announced {
    fn default() -> Announced {
        let k = Sketch::from(&SeatKnowledge::default());
        Announced {
            description: String::new(),
            before: k,
            after: k,
            others: [k; 3],
            artificial: false,
            forcing: Forcing::None,
            trump: None,
            transfer: None,
            call_kind: CallKind::Bid,
            has_rule: false,
            rule_alerted: false,
            ask: None,
            answers: None,
            convention: None,
        }
    }
}

impl Announced {
    pub fn new(s: &Shown) -> Announced {
        Announced {
            description: s.description.to_string(),
            before: s.before.into(),
            after: s.after.into(),
            others: s.others.map(Sketch::from),
            artificial: s.artificial,
            forcing: s.forcing,
            trump: s.trump,
            transfer: None,
            call_kind: CallKind::Bid,
            has_rule: false,
            rule_alerted: false,
            ask: None,
            answers: None,
            convention: None,
        }
    }

    /// The text for `audience`.
    pub fn render(&self, audience: Audience) -> String {
        match audience {
            Audience::Standard => self.standard().line(),
            _ => render(self, &audience.policy()),
        }
    }
}

/// The explanation for one call, for people (`Audience::Human`).
pub fn explanation(s: &Shown) -> String {
    explanation_for(s, Audience::Human)
}

/// The explanation for one call, for `audience`.
pub fn explanation_for(s: &Shown, audience: Audience) -> String {
    Announced::new(s).render(audience)
}

fn render(s: &Announced, p: &Policy) -> String {
    let (description, extras) = parts(s, p, false);
    match (description.is_empty(), extras.is_empty()) {
        (_, true) => description,
        (true, false) => extras.join(", "),
        (false, false) => format!("{description}; {}", extras.join(", ")),
    }
}

/// The suits as the standard writes them (`!S`), by index C D H S.
const MARKS: [&str; 4] = ["!C", "!D", "!H", "!S"];

/// The description and what the call added, as separate pieces: with
/// `standard`, suits as `!S` and nothing the flags say (artificial,
/// forcing, transfer).
fn parts(s: &Announced, p: &Policy, standard: bool) -> (String, Vec<String>) {
    let mut description = if standard {
        marks(s.description.trim())
    } else {
        words(s.description.trim())
    };
    if p.robot {
        description = robot_words(&description);
    }
    let said = plain(&description);
    let suit_name = |i: usize, name: &str| {
        if standard {
            MARKS[i].to_string()
        } else {
            name.to_string()
        }
    };

    let mut extras = Vec::new();
    let hcp_cap = (40 - s.others.iter().map(|k| k.hcp.lo).sum::<i32>()).min(37);
    if let Some(r) = narrowed(s.after.hcp, s.before.hcp, hcp_cap, p.hcp_floor, hcp_cap) {
        extras.push(format!("{r} HCP"));
    }
    // Support points in the agreed suit, where they show more than the HCP
    // do (the other suits' are the same count again).
    if let Some(i) = s.trump {
        let tp = s.after.tp[i];
        if tp.lo > s.after.hcp.lo {
            if let Some(r) = narrowed(tp, s.before.tp[i], i32::MAX, p.hcp_floor, i32::MAX) {
                extras.push(format!("{r} support points"));
            }
        }
    }
    let balanced = match (s.before.balanced, s.after.balanced) {
        (b, a) if a != b && a == Tri::True => Some("balanced"),
        // Two or more in every suit is not "unbalanced" to a reader, though
        // it is outside the strict 4-3-3-3 / 4-4-3-2 / 5-3-3-2: a 5-4-2-2
        // says no shape word at all, as a 4-5-2-2 says "balanced" below.
        (b, a) if a != b && a == Tri::False && s.after.len.iter().any(|r| r.lo < 2) => {
            Some("unbalanced")
        }
        // A notrump range shows no shape flag, but 2-5 in every suit is
        // balanced as far as anyone reading the text is concerned.
        (_, Tri::Unknown) if flat(&s.after) && !flat(&s.before) => Some("balanced"),
        _ => None,
    };
    match balanced {
        Some("balanced") => extras.push("balanced".into()),
        other => {
            if let Some(word) = other {
                extras.push(word.into());
            }
            // The longest suit shown: a maximum elsewhere that does not go
            // below it only says that suit is the longest ("0-6 hearts"
            // beside "5+ spades").
            let longest = s.after.len.iter().map(|r| r.lo).max().unwrap_or(0);
            for (i, name) in SUITS {
                let in_hand: i32 = (0..4).filter(|&j| j != i).map(|j| s.after.len[j].lo).sum();
                let in_deck: i32 = s.others.iter().map(|k| k.len[i].lo).sum();
                let mut cap = (13 - in_hand).min(13 - in_deck);
                if s.after.len[i].lo < longest {
                    cap = cap.min(longest);
                }
                let r = narrowed(
                    s.after.len[i],
                    s.before.len[i],
                    cap,
                    p.length_floor,
                    p.length_ceiling,
                );
                if let Some(r) = r {
                    extras.push(format!("{r} {}", suit_name(i, name)));
                }
            }
        }
    }
    if p.robot && !standard {
        if let Some((_, name)) = s.transfer.and_then(|t| SUITS.iter().find(|(i, _)| *i == t)) {
            extras.push(format!("transfer to {name}"));
        }
    }
    if !standard {
        if s.artificial {
            extras.push("artificial".into());
        }
        match s.forcing {
            Forcing::Round => extras.push("forcing one round".into()),
            Forcing::Game => extras.push("game forcing".into()),
            Forcing::None => {}
        }
    }
    extras.retain(|e| !said.contains(&plain(e)));
    (description, extras)
}

/// Lower case, with the standard's suit marks as words, to tell whether a
/// description already says what an extra would.
fn plain(text: &str) -> String {
    let mut t = text.to_lowercase();
    for (m, w) in [
        ("!s", "spades"),
        ("!h", "hearts"),
        ("!d", "diamonds"),
        ("!c", "clubs"),
    ] {
        t = t.replace(m, w);
    }
    t
}

/// Suit symbols as the standard's marks: `4♣` is `4!C`, `♥` is `!H`.
fn marks(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '♠' => "!S".to_string(),
            '♥' => "!H".to_string(),
            '♦' => "!D".to_string(),
            '♣' => "!C".to_string(),
            c => c.to_string(),
        })
        .collect()
}

/// A description as a robot's parser reads it (`Audience::Brill`): lengths
/// in digits ("five or more hearts" is "5+ hearts", "at most one diamonds"
/// is "0-1 diamonds", "Six hearts" is "6 hearts", "three or more" is
/// "3+"), and no negated "forcing" for a substring match to misread ("not
/// forcing" and "non-forcing" are "passable", "forcing to game" is "game
/// forcing").
fn robot_words(text: &str) -> String {
    const NUMBERS: [&str; 13] = [
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
        "twelve", "thirteen",
    ];
    const SUIT_WORDS: [(&str, &str); 12] = [
        ("!S", "!S"),
        ("!H", "!H"),
        ("!D", "!D"),
        ("!C", "!C"),
        ("spades", "spades"),
        ("spade", "spades"),
        ("hearts", "hearts"),
        ("heart", "hearts"),
        ("diamonds", "diamonds"),
        ("diamond", "diamonds"),
        ("clubs", "clubs"),
        ("club", "clubs"),
    ];
    // A token is a word and the punctuation after it ("hearts," "18:").
    fn bare(t: &str) -> &str {
        t.trim_end_matches([',', ';', ':', '.', ')'])
    }
    fn tail(t: &str) -> &str {
        &t[bare(t).len()..]
    }
    let number = |t: &str| {
        (bare(t) == t)
            .then(|| NUMBERS.iter().position(|n| n.eq_ignore_ascii_case(t)))
            .flatten()
            .map(|i| i + 1)
    };
    let suit = |t: &str| {
        SUIT_WORDS
            .iter()
            .find(|(w, _)| w.eq_ignore_ascii_case(bare(t)))
            .map(|(_, s)| *s)
    };
    let tokens: Vec<&str> = text.split(' ').collect();
    let mut out: Vec<String> = Vec::new();
    let mut k = 0;
    while k < tokens.len() {
        let at = |j: usize| tokens.get(k + j).copied().unwrap_or("");
        // "at most N <suit>"
        if at(0).eq_ignore_ascii_case("at") && at(1) == "most" {
            if let (Some(n), Some(s)) = (number(at(2)), suit(at(3))) {
                out.push(format!("0-{n} {s}{}", tail(at(3))));
                k += 4;
                continue;
            }
        }
        if let Some(n) = number(at(0)) {
            // "N or more <suit>", "N or more"
            if at(1) == "or" && bare(at(2)) == "more" {
                match suit(at(3)).filter(|_| tail(at(2)).is_empty()) {
                    Some(s) => {
                        out.push(format!("{n}+ {s}{}", tail(at(3))));
                        k += 4;
                    }
                    None => {
                        out.push(format!("{n}+{}", tail(at(2))));
                        k += 3;
                    }
                }
                continue;
            }
            // "N <suit>"
            if let Some(s) = suit(at(1)) {
                out.push(format!("{n} {s}{}", tail(at(1))));
                k += 2;
                continue;
            }
        }
        out.push(at(0).to_string());
        k += 1;
    }
    let mut text = out.join(" ");
    for (from, to) in [
        ("non-forcing", "passable"),
        ("Non-forcing", "Passable"),
        ("not forcing", "passable"),
        ("Not forcing", "Passable"),
        ("forcing to game", "game forcing"),
        ("Forcing to game", "Game forcing"),
    ] {
        text = text.replace(from, to);
    }
    text
}

/// At most 5 and at least 2 in every suit.
fn flat(k: &Sketch) -> bool {
    k.len.iter().all(|r| r.lo >= 2 && r.hi <= 5)
}

/// A range as text when the call narrowed it to something worth stating:
/// `lo-hi` when the maximum is news, `lo+` when only the minimum is. A
/// maximum is news below `cap` (what is implied anyway) and up to `ceiling`;
/// a minimum from `floor`.
fn narrowed(after: Range, before: Range, cap: i32, floor: i32, ceiling: i32) -> Option<String> {
    let hi_new = after.hi < before.hi && after.hi < cap && after.hi <= ceiling;
    let lo_new = after.lo > before.lo && after.lo >= floor;
    if hi_new {
        Some(if after.lo == after.hi {
            after.lo.to_string()
        } else {
            format!("{}-{}", after.lo, after.hi)
        })
    } else if lo_new {
        Some(format!("{}+", after.lo))
    } else {
        None
    }
}

/// Suit symbols as text: a letter after a level (`4♠` is `4S`), the
/// suit's name before a word it describes (`♠ queen` is `spade queen`),
/// else the suit's plural (`3+ ♠` is `3+ spades`).
pub fn words(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (k, &c) in chars.iter().enumerate() {
        let suit = match c {
            '♠' => Some(("S", "spade")),
            '♥' => Some(("H", "heart")),
            '♦' => Some(("D", "diamond")),
            '♣' => Some(("C", "club")),
            _ => None,
        };
        let Some((letter, name)) = suit else {
            out.push(c);
            continue;
        };
        let after_level = k > 0 && chars[k - 1].is_ascii_digit();
        let before_word = chars.get(k + 1) == Some(&' ')
            && chars.get(k + 2).is_some_and(|n| n.is_ascii_lowercase());
        if after_level {
            out.push_str(letter);
        } else {
            out.push_str(name);
            if !before_word {
                out.push('s');
            }
        }
    }
    out
}

// ---------------------------------------------------------------------
// The robot explanation standard (`Audience::Standard`)
// ---------------------------------------------------------------------

/// The keys of a line, in the order they are written, with the suit's
/// index into `SeatKnowledge::len` (C D H S) where the key is a suit.
const KEYS: [(&str, Option<usize>); 6] = [
    ("S", Some(3)),
    ("H", Some(2)),
    ("D", Some(1)),
    ("C", Some(0)),
    ("HCP", None),
    ("Total", None),
];

/// One key of a line: the whole hand's range for it after the call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    pub key: &'static str,
    /// The written range (`lo-hi`, `n` when equal, `lo+` when `open`).
    /// With an edge, the range inside the brackets.
    pub lo: i32,
    /// The top written; when `open`, the engine's own top, not written.
    pub hi: i32,
    /// Written `n+`: no top.
    pub open: bool,
    /// `(n)` before the range: also made on this (the likely range).
    pub edge_lo: Option<i32>,
    /// `(n)` after the range.
    pub edge_hi: Option<i32>,
    /// The key as written after `=`: `(14)15-17`, `5+`, `0-6`.
    pub value: String,
    /// The call changed what the line writes for this key.
    pub changed: bool,
    /// The key's range as an `OR` item (`S=3-4 OR Total=18+`): the range
    /// holds unless the alternative does (a takeout double's shape, "or
    /// any 18+"). The line then writes the key plain and open (`S=0+`, the
    /// hull) among the six, and this item after the flags (the draft's 4.5:
    /// items after the plain tokens), so a reader of plain tokens only
    /// still gets a true line. `value` is the plain one.
    pub alt: Option<String>,
}

/// One flag of a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flag {
    pub flag: &'static str,
    /// The call set it (every call flag), or the hand became it (`BAL`).
    pub changed: bool,
}

/// A call as the robot explanation standard says it:
/// `S=0-4,H=5+,D=0-6,C=0-6,HCP=0+,Total=0+,ART,TRF,F1 :: Jacoby Transfers:
/// Transfer to !H, 5+ !H` (docs/drafts/explanation-standard-plan.md, D1-D11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standard {
    /// S, H, D, C, HCP, Total.
    pub keys: [Key; 6],
    pub flags: Vec<Flag>,
    /// The convention's name: the text's first words, before `": "`.
    pub convention: Option<String>,
    /// What this call adds, for viewers (empty: no ` :: `).
    pub text: String,
}

impl Standard {
    /// The ranges: the six keys, then the flags, with no spaces.
    pub fn ranges(&self) -> String {
        let mut parts: Vec<String> = self
            .keys
            .iter()
            .map(|k| format!("{}={}", k.key, k.value))
            .collect();
        parts.extend(self.flags.iter().map(|f| f.flag.to_string()));
        parts.extend(self.keys.iter().filter_map(|k| k.alt.clone()));
        parts.join(",")
    }

    /// The line: `<ranges> :: <text>`, or the ranges alone when the call
    /// adds nothing.
    pub fn line(&self) -> String {
        if self.text.is_empty() {
            self.ranges()
        } else {
            format!("{} :: {}", self.ranges(), self.text)
        }
    }
}

impl Serialize for Standard {
    fn serialize<S: serde::Serializer>(&self, ser: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        #[derive(Serialize)]
        struct K<'a> {
            key: &'a str,
            value: &'a str,
            min: i32,
            max: i32,
            open: bool,
            edge_min: Option<i32>,
            edge_max: Option<i32>,
            changed: bool,
            #[serde(skip_serializing_if = "Option::is_none")]
            alt: Option<&'a str>,
        }
        #[derive(Serialize)]
        struct F<'a> {
            flag: &'a str,
            changed: bool,
        }
        let keys: Vec<K> = self
            .keys
            .iter()
            .map(|k| K {
                key: k.key,
                value: &k.value,
                min: k.lo,
                max: k.hi,
                open: k.open,
                edge_min: k.edge_lo,
                edge_max: k.edge_hi,
                changed: k.changed,
                alt: k.alt.as_deref(),
            })
            .collect();
        let flags: Vec<F> = self
            .flags
            .iter()
            .map(|f| F {
                flag: f.flag,
                changed: f.changed,
            })
            .collect();
        let mut st = ser.serialize_struct("Standard", 6)?;
        st.serialize_field("line", &self.line())?;
        st.serialize_field("ranges", &self.ranges())?;
        st.serialize_field("text", &self.text)?;
        st.serialize_field("convention", &self.convention)?;
        st.serialize_field("keys", &keys)?;
        st.serialize_field("flags", &flags)?;
        st.end()
    }
}

/// One key written from a hand's knowledge (D2): the other three seats and
/// the kind of Total (0 notrump, 1 suit) are the caller's.
fn write_key(
    (key, suit): (&'static str, Option<usize>),
    own: &Sketch,
    others: &[Sketch; 3],
    kind: usize,
) -> Key {
    // The range, whether its top is a real limit, and the likely range
    // for edges (HCP only).
    let hcp_top = {
        let cap = (40 - others.iter().map(|k| k.hcp.lo).sum::<i32>()).min(37);
        own.hcp.hi < cap
    };
    let (r, top, likely) = match (key, suit) {
        (_, Some(i)) => {
            let in_hand: i32 = (0..4).filter(|&j| j != i).map(|j| own.len[j].lo).sum();
            let in_deck: i32 = others.iter().map(|k| k.len[i].lo).sum();
            let cap = (13 - in_hand).min(13 - in_deck);
            let r = own.len[i];
            (r, r.hi < cap && r.hi <= LENGTH_CEILING, None)
        }
        ("HCP", _) => (own.hcp, hcp_top, Some(own.likely_hcp)),
        _ => (own.total[kind], hcp_top, None),
    };
    let hard_hi = r.hi.max(r.lo);
    let (mut lo, mut hi) = (r.lo, hard_hi);
    let (mut edge_lo, mut edge_hi) = (None, None);
    if let Some(l) = likely.filter(|l| !l.is_empty()) {
        if l.lo == r.lo + 1 && l.lo <= hard_hi {
            edge_lo = Some(r.lo);
            lo = l.lo;
        }
        if top && l.hi == hard_hi - 1 && l.hi >= lo {
            edge_hi = Some(hard_hi);
            hi = l.hi;
        }
    }
    let range = if !top {
        format!("{lo}+")
    } else if lo == hi {
        lo.to_string()
    } else {
        format!("{lo}-{hi}")
    };
    let value = format!(
        "{}{range}{}",
        edge_lo.map_or(String::new(), |e| format!("({e})")),
        edge_hi.map_or(String::new(), |e| format!("({e})")),
    );
    Key {
        key,
        lo,
        hi,
        open: !top,
        edge_lo,
        edge_hi,
        value,
        changed: false,
        alt: None,
    }
}

/// The floor of an "or any N+" alternative in a rule's own words ("Takeout:
/// the unbid suits and 12+, or any 18+"): a hand outside the stated shape
/// that is strong enough. The rules say it in the text only (the
/// engine's knowledge holds the hull of the shape alone, so the ranges
/// lied for the strong hand: 7 of Rusty's 16 wrong stated ranges in the
/// 2026 Brill Cup). Until a rule can mark an alternative itself (a pack
/// change; PR notes), the text is the source.
fn or_any_floor(description: &str) -> Option<i32> {
    let at = description.find("or any ")? + "or any ".len();
    let digits: String = description[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let n: i32 = digits.parse().ok()?;
    description[at + digits.len()..]
        .starts_with('+')
        .then_some(n)
}

/// The text after a convention name without the leading words that repeat
/// the name or its key noun, and the connector left behind: "Transfer to
/// !H" after "Jacoby Transfers" is "!H". A text that is only such words
/// is kept as it is.
fn drop_repeats(name: &str, text: &str) -> String {
    let stem = |w: &str| {
        let w = w
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase();
        w.strip_suffix('s').map(str::to_string).unwrap_or(w)
    };
    let name_words: Vec<String> = name.split_whitespace().map(stem).collect();
    let words: Vec<&str> = text.split(' ').collect();
    let mut k = 0;
    while k < words.len() && {
        let w = stem(words[k]);
        !w.is_empty() && name_words.contains(&w)
    } {
        k += 1;
    }
    if k > 0 && k < words.len() && matches!(words[k], "to" | "in" | "for" | "of" | "with" | "by") {
        k += 1;
    }
    if k == 0 || k >= words.len() {
        return text.to_string();
    }
    words[k..].join(" ")
}

/// The text without a leading suit word the range after it repeats:
/// "hearts, 5+ !H" is "5+ !H". Only a suit word followed by a connector
/// and a key that writes the same suit (`!H`) is dropped.
fn drop_suit_echo(text: &str) -> String {
    for (word, sym) in [
        ("spades", "!S"),
        ("hearts", "!H"),
        ("diamonds", "!D"),
        ("clubs", "!C"),
    ] {
        if let Some(rest) = text.strip_prefix(word) {
            let rest = rest.trim_start_matches([',', ' ']);
            if !rest.is_empty() && rest.contains(sym) {
                return rest.to_string();
            }
        }
    }
    text.to_string()
}

/// Kinds of question a transfer sets.
fn is_transfer_kind(kind: &str) -> bool {
    matches!(kind, "transfer" | "texas" | "texas2")
}

fn is_relay_kind(kind: &str) -> bool {
    kind.contains("relay")
}

impl Announced {
    /// The line this call is explained by (D1-D10): the whole hand's
    /// ranges after it, flags for what it does, and the text for what it
    /// adds.
    pub fn standard(&self) -> Standard {
        // Suit points once the side has agreed a suit, else total points.
        let kind = usize::from(self.trump.is_some());
        let mut keys = KEYS.map(|k| write_key(k, &self.after, &self.others, kind));
        for (k, spec) in keys.iter_mut().zip(KEYS) {
            let was = write_key(spec, &self.before, &self.others, kind);
            k.changed = was.value != k.value;
        }
        // "..., or any 18+": the suit ranges hold unless the hand is that
        // strong (D4: an `OR` item). A suit with no range written has
        // nothing to qualify.
        if let Some(n) = or_any_floor(&self.description) {
            for k in keys.iter_mut().take(4) {
                if !(k.lo == 0 && k.open) {
                    k.alt = Some(format!("{}={} OR Total={n}+", k.key, k.value));
                    k.value = "0+".to_string();
                }
            }
        }

        // Flags (D5), in the fixed order.
        let ask = self.ask.as_deref();
        let trf = ask.is_some_and(is_transfer_kind);
        let relay = ask.is_some_and(is_relay_kind);
        let cue = ask == Some("control");
        let inv = ask.is_some_and(crate::review::is_invitation);
        let signoff = ask == Some("signoff");
        let question = ask.is_some_and(|k| {
            !is_transfer_kind(k)
                && !is_relay_kind(k)
                && k != "control"
                && k != "signoff"
                && k != "penalty"
                && !crate::review::is_invitation(k)
                && !crate::review::is_slam_try(k)
        });
        let asking = self.artificial && question;
        let nat = self.call_kind == CallKind::Bid
            && self.has_rule
            && !self.artificial
            && !self.rule_alerted
            && !(trf || relay || cue || question);
        let call_flags: Vec<&'static str> = [
            (nat, "NAT"),
            (self.artificial, "ART"),
            (trf, "TRF"),
            (relay, "(R)"),
            (asking, "ASK"),
            (cue, "CUE"),
            (self.forcing == Forcing::Round, "F1"),
            (self.forcing == Forcing::Game, "FG"),
            (inv, "INV"),
            (signoff, "S/O"),
        ]
        .into_iter()
        .filter(|(on, _)| *on)
        .map(|(_, f)| f)
        .collect();
        let mut flags: Vec<Flag> = call_flags
            .iter()
            .map(|&flag| Flag {
                flag,
                changed: true,
            })
            .collect();
        if self.after.balanced == Tri::True {
            flags.push(Flag {
                flag: "BAL",
                changed: self.before.balanced != Tri::True,
            });
        }

        // The text (D6-D8).
        let policy = Audience::Standard.policy();
        let mut shown = self.clone();
        if !self.has_rule {
            // No rule read the call: only what it narrowed, never the
            // "Pass" a human interface says.
            shown.description.clear();
        }
        let (description, extras) = parts(&shown, &policy, true);
        let answers_forced = self
            .answers
            .as_deref()
            .is_some_and(|k| is_transfer_kind(k) || is_relay_kind(k));
        let only_nat = call_flags.iter().all(|f| *f == "NAT");
        if extras.is_empty()
            && (description.is_empty() || self.call_kind == CallKind::Pass || answers_forced)
            && only_nat
        {
            return Standard {
                keys,
                flags,
                convention: None,
                text: String::new(),
            };
        }
        let rest = match (description.is_empty(), extras.is_empty()) {
            (_, true) => description.clone(),
            (true, false) => extras.join(", "),
            (false, false) => format!("{description}, {}", extras.join(", ")),
        };
        let after_name = |t: &str| t.replace(": ", ", ");
        let (convention, text) = match description.split_once(": ") {
            // The rule's own words name the convention (D6, rule 1).
            Some((name, _)) if !name.is_empty() => {
                let tail = rest.split_once(": ").map_or("", |(_, t)| t);
                (
                    Some(name.to_string()),
                    format!(
                        "{name}: {}",
                        drop_suit_echo(&drop_repeats(name, &after_name(tail)))
                    ),
                )
            }
            _ => match &self.convention {
                // Else the module's definition (rule 2).
                Some(name) if rest.is_empty() => (Some(name.clone()), name.clone()),
                Some(name) => (
                    Some(name.clone()),
                    format!(
                        "{name}: {}",
                        drop_suit_echo(&drop_repeats(name, &after_name(&rest)))
                    ),
                ),
                None => (None, after_name(&rest)),
            },
        };
        Standard {
            keys,
            flags,
            convention,
            text,
        }
    }
}

// ---------------------------------------------------------------------
// `{known(...)}`: what a call made known, for explanation texts (rule
// language 11; docs/LANGUAGE.md "known()").

/// A range of a number as a call made it known: `N` when one value,
/// `lo+` when only the floor rose, else `lo-hi`. `before` is the range
/// before the call.
pub fn range_text(before: Range, after: Range) -> String {
    if after.lo == after.hi {
        after.lo.to_string()
    } else if after.hi == before.hi && after.lo > before.lo {
        format!("{}+", after.lo)
    } else {
        format!("{}-{}", after.lo, after.hi)
    }
}

/// What the holdings of the sixteen honours say, per card and per pair of
/// cards: in how many holdings a card is held, and in how many two cards
/// agree.
struct HonStats {
    n: u32,
    held: [u32; 16],
    agree: [[u32; 16]; 16],
}

impl HonStats {
    fn of(set: &crate::honours::HonSet) -> HonStats {
        let mut st = HonStats {
            n: 0,
            held: [0; 16],
            agree: [[0; 16]; 16],
        };
        for h in set.iter() {
            st.n += 1;
            for c in 0..16 {
                let a = h >> c & 1;
                st.held[c] += a as u32;
                for d in c + 1..16 {
                    st.agree[c][d] += (a == h >> d & 1) as u32;
                }
            }
        }
        st
    }
    fn always(&self, c: usize) -> bool {
        self.held[c] == self.n
    }
    fn never(&self, c: usize) -> bool {
        self.held[c] == 0
    }
    fn equal(&self, c: usize, d: usize) -> bool {
        self.agree[c.min(d)][c.max(d)] == self.n
    }
    fn differ(&self, c: usize, d: usize) -> bool {
        self.agree[c.min(d)][c.max(d)] == 0
    }
}

/// The honour facts a call made known, in card notation (`♠Q`, `no ♥K`,
/// `♠A/K` for exactly one of two cards, `♦K♣K or none` for both or
/// neither), joined by ", "; `–` when it made none. `before` and `after`
/// are the seat's holdings before and after the call (`None`: any). Only
/// facts that hold for every holding of `after` are printed, and only
/// facts that did not already hold for every holding of `before`;
/// relations over three or more cards are never printed.
pub fn honour_facts(
    before: Option<&crate::honours::HonSet>,
    after: Option<&crate::honours::HonSet>,
) -> String {
    let Some(after) = after else {
        return "–".into();
    };
    let a = HonStats::of(after);
    if a.n == 0 {
        return "–".into();
    }
    let b = before.map(HonStats::of);
    let held_before = |c: usize| b.as_ref().is_some_and(|b| b.always(c));
    let maybe_before = |c: usize| b.as_ref().is_none_or(|b| !b.never(c));
    let equal_before = |c: usize, d: usize| b.as_ref().is_some_and(|b| b.equal(c, d));
    let differ_before = |c: usize, d: usize| b.as_ref().is_some_and(|b| b.differ(c, d));
    // Cards in the order they are written: spades down to clubs, then
    // ace down to jack. Card `4 * suit + rank`, as `card_bit`.
    let order: Vec<usize> = [3usize, 2, 1, 0]
        .iter()
        .flat_map(|&s| (0..4).map(move |r| 4 * s + r))
        .collect();
    let name = |c: usize| {
        let suit = ["♣", "♦", "♥", "♠"][c / 4];
        let rank = crate::honours::RANKS[c % 4];
        (suit, rank)
    };
    // Which relations are already implied by those written (a parity
    // union-find over the cards).
    let mut parent: Vec<usize> = (0..16).collect();
    fn find(parent: &mut [usize], x: usize) -> usize {
        let mut r = x;
        while parent[r] != r {
            r = parent[r];
        }
        let mut y = x;
        while parent[y] != r {
            let next = parent[y];
            parent[y] = r;
            y = next;
        }
        r
    }
    let mut facts: Vec<String> = Vec::new();
    for (i, &c) in order.iter().enumerate() {
        let (sc, rc) = name(c);
        if a.always(c) {
            if !held_before(c) {
                facts.push(format!("{sc}{rc}"));
            }
            continue;
        }
        if a.never(c) {
            if maybe_before(c) {
                facts.push(format!("no {sc}{rc}"));
            }
            continue;
        }
        for &d in &order[i + 1..] {
            if a.always(d) || a.never(d) {
                continue;
            }
            let (sd, rd) = name(d);
            let (differ, equal) = (a.differ(c, d), a.equal(c, d));
            if !(differ && !differ_before(c, d) || equal && !equal_before(c, d)) {
                continue;
            }
            let (rc_root, rd_root) = (find(&mut parent, c), find(&mut parent, d));
            if rc_root == rd_root {
                continue;
            }
            parent[rc_root] = rd_root;
            facts.push(match (differ, sc == sd) {
                (true, true) => format!("{sc}{rc}/{rd}"),
                (true, false) => format!("{sc}{rc}/{sd}{rd}"),
                (false, true) => format!("{sc}{rc}{rd} or none"),
                (false, false) => format!("{sc}{rc}{sd}{rd} or none"),
            });
        }
    }
    if facts.is_empty() {
        "–".into()
    } else {
        facts.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn know(hcp: (i32, i32), len: [(i32, i32); 4]) -> SeatKnowledge {
        SeatKnowledge {
            hcp: Range::new(hcp.0, hcp.1),
            len: len.map(|(lo, hi)| Range::new(lo, hi)),
            ..Default::default()
        }
    }

    const ANY: [(i32, i32); 4] = [(0, 13); 4];

    fn shown<'a>(
        description: &'a str,
        before: &'a SeatKnowledge,
        after: &'a SeatKnowledge,
        others: [&'a SeatKnowledge; 3],
    ) -> Shown<'a> {
        Shown {
            description,
            before,
            after,
            others,
            artificial: false,
            forcing: Forcing::None,
            trump: None,
        }
    }

    #[test]
    fn opening_one_spade() {
        let fresh = SeatKnowledge::default();
        // C D H S: five-plus spades leaves at most 8 elsewhere.
        let after = know((10, 21), [(0, 8), (0, 8), (0, 8), (5, 13)]);
        let other = know((0, 30), [(0, 13), (0, 13), (0, 13), (0, 8)]);
        let s = shown("5+ spades", &fresh, &after, [&other, &other, &other]);
        assert_eq!(explanation(&s), "5+ spades; 10-21 HCP");
    }

    #[test]
    fn longest_suit_is_not_news_elsewhere() {
        // The engine's 1♠: spades the longest suit, so 0-6 in the others.
        let fresh = SeatKnowledge::default();
        let after = know((10, 21), [(0, 6), (0, 6), (0, 6), (5, 13)]);
        let s = shown("5+ spades", &fresh, &after, [&fresh, &fresh, &fresh]);
        assert_eq!(explanation(&s), "5+ spades; 10-21 HCP");
    }

    #[test]
    fn support_points_in_the_agreed_suit_only() {
        let fresh = SeatKnowledge::default();
        let mut after = know((12, 21), [(0, 1), (0, 8), (0, 8), (5, 13)]);
        after.tp = [
            Range::new(12, 60),
            Range::new(12, 60),
            Range::new(12, 60),
            Range::new(13, 60),
        ];
        let mut s = shown("Shortness", &fresh, &after, [&fresh, &fresh, &fresh]);
        s.trump = Some(3);
        assert_eq!(
            explanation(&s),
            "Shortness; 12-21 HCP, 13+ support points, 5+ spades, 0-1 clubs"
        );
    }

    #[test]
    fn two_in_every_suit_is_not_unbalanced() {
        // 1♥ P 2NT P 3NT on a card that opens 5-3-3-2 1NT: 5-4-2-2 or 6-3-2-2.
        let before = know((10, 21), [(0, 8), (0, 8), (5, 13), (0, 8)]);
        let mut after = know((15, 17), [(2, 4), (2, 4), (5, 6), (2, 4)]);
        after.balanced = Tri::False;
        let fresh = SeatKnowledge::default();
        let s = shown(
            "15-17, no shortness",
            &before,
            &after,
            [&fresh, &fresh, &fresh],
        );
        assert_eq!(
            explanation(&s),
            "15-17, no shortness; 15-17 HCP, 5-6 hearts"
        );
    }

    #[test]
    fn stayman_flags() {
        let fresh = SeatKnowledge::default();
        let mut s = shown(
            "Stayman: asks for a 4-card major",
            &fresh,
            &fresh,
            [&fresh, &fresh, &fresh],
        );
        s.artificial = true;
        s.forcing = Forcing::Round;
        assert_eq!(
            explanation(&s),
            "Stayman: asks for a 4-card major; artificial, forcing one round"
        );
    }

    #[test]
    fn already_said_is_not_repeated() {
        let fresh = SeatKnowledge::default();
        let mut after = know((5, 37), [(0, 9), (0, 9), (0, 9), (4, 13)]);
        after.tp[3] = Range::new(13, 60);
        let mut s = shown(
            "Jacoby 2NT: 4+ ♠, game forcing",
            &fresh,
            &after,
            [&fresh, &fresh, &fresh],
        );
        s.artificial = true;
        s.forcing = Forcing::Game;
        s.trump = Some(3);
        assert_eq!(
            explanation(&s),
            "Jacoby 2NT: 4+ spades, game forcing; 13+ support points, artificial"
        );
    }

    #[test]
    fn robot_wording() {
        assert_eq!(
            robot_words("8+ total points, five or more hearts"),
            "8+ total points, 5+ hearts"
        );
        assert_eq!(
            robot_words("Splinter: 4+ spades, game values, at most one diamonds"),
            "Splinter: 4+ spades, game values, 0-1 diamonds"
        );
        assert_eq!(
            robot_words("Four hearts, five spades, game forcing"),
            "4 hearts, 5 spades, game forcing"
        );
        assert_eq!(
            robot_words("Forcing 1NT: three or more, up to 18"),
            "Forcing 1NT: 3+, up to 18"
        );
        assert_eq!(
            robot_words("4+ clubs, 5+ hearts, not forcing"),
            "4+ clubs, 5+ hearts, passable"
        );
        assert_eq!(
            robot_words("Cue bid: 13+, no stopper, forcing to game"),
            "Cue bid: 13+, no stopper, game forcing"
        );
        // Numbers that are not lengths stay words.
        assert_eq!(
            robot_words("5+ spades: forcing one round"),
            "5+ spades: forcing one round"
        );
    }

    #[test]
    fn audiences_differ_only_where_brill_needs_it() {
        // A two-card floor is left out for both: beside a keycard ask it
        // would read as the suit shown.
        let fresh = SeatKnowledge::default();
        let after = know((10, 21), [(0, 8), (2, 8), (0, 8), (0, 8)]);
        let s = shown("Six or more ♥", &fresh, &after, [&fresh, &fresh, &fresh]);
        assert_eq!(explanation(&s), "Six or more hearts; 10-21 HCP");
        assert_eq!(explanation_for(&s, Audience::Brill), "6+ hearts; 10-21 HCP");
        // A transfer names its suit for Brill only.
        let mut a = Announced::new(&s);
        a.transfer = Some(3);
        assert_eq!(a.render(Audience::Human), "Six or more hearts; 10-21 HCP");
        assert_eq!(
            a.render(Audience::Brill),
            "6+ hearts; 10-21 HCP, transfer to spades"
        );
        assert_eq!("brill".parse::<Audience>(), Ok(Audience::Brill));
        assert_eq!("Human".parse::<Audience>(), Ok(Audience::Human));
        assert!("robot".parse::<Audience>().is_err());
    }

    #[test]
    fn notrump_range_is_balanced() {
        let fresh = SeatKnowledge::default();
        let after = know((15, 17), [(2, 5); 4]);
        let s = shown("15-17 HCP", &fresh, &after, [&fresh, &fresh, &fresh]);
        assert_eq!(explanation(&s), "15-17 HCP; balanced");
    }

    #[test]
    fn balanced_is_said_once() {
        // 1NT 2C 2H: the 1NT opener's hearts narrow, still 2-5 everywhere.
        let before = know((15, 17), [(2, 5); 4]);
        let after = know((15, 17), [(2, 5), (2, 5), (4, 5), (2, 5)]);
        let fresh = SeatKnowledge::default();
        let s = shown("4+ hearts", &before, &after, [&fresh, &fresh, &fresh]);
        assert_eq!(explanation(&s), "4+ hearts");
    }

    #[test]
    fn deck_caps_are_not_news() {
        // Responder to partner's 15-17: 25 HCP at most is the deck talking.
        let fresh = SeatKnowledge::default();
        let partner = know((15, 17), [(2, 5); 4]);
        let after = know((0, 25), [(0, 11); 4]);
        let s = shown("", &fresh, &after, [&partner, &fresh, &fresh]);
        assert_eq!(explanation(&s), "");
        // A pass that denies an overcall does say something.
        let after = know((0, 14), ANY);
        let s = shown("No overcall", &fresh, &after, [&partner, &fresh, &fresh]);
        assert_eq!(explanation(&s), "No overcall; 0-14 HCP");
    }

    #[test]
    fn rebid_shortness() {
        // 1H 1S 1NT: at most three spades is news, hearts 5-10 is not.
        let before = know((10, 21), [(0, 8), (0, 8), (5, 13), (0, 8)]);
        let after = know((12, 14), [(0, 8), (0, 8), (5, 10), (0, 3)]);
        let fresh = SeatKnowledge::default();
        let s = shown(
            "12-14 HCP, balanced",
            &before,
            &after,
            [&fresh, &fresh, &fresh],
        );
        assert_eq!(explanation(&s), "12-14 HCP, balanced; 0-3 spades");
    }

    #[test]
    fn weak_bounds_are_not_stated() {
        // Stayman: 1+ HCP and 0-9 in each suit are true and useless.
        let fresh = SeatKnowledge::default();
        let partner = know((15, 17), [(2, 5); 4]);
        let after = know((1, 25), [(0, 9); 4]);
        let s = shown("Stayman", &fresh, &after, [&fresh, &partner, &fresh]);
        assert_eq!(explanation(&s), "Stayman");
        // 1+ in a minor beside a game try.
        let before = know((10, 21), [(0, 8), (0, 8), (0, 8), (5, 13)]);
        let after = know((14, 18), [(1, 8), (1, 8), (3, 8), (5, 13)]);
        let s = shown("Game try", &before, &after, [&fresh, &fresh, &fresh]);
        assert_eq!(explanation(&s), "Game try; 14-18 HCP, 3+ hearts");
    }

    #[test]
    fn suit_symbols() {
        assert_eq!(
            words("3+ ♠, splinter in ♦"),
            "3+ spades, splinter in diamonds"
        );
        assert_eq!(
            words("Cue bid 4♣ shows ♣ control"),
            "Cue bid 4C shows club control"
        );
        assert_eq!(
            words("2 or 5 keycards, no ♠ queen"),
            "2 or 5 keycards, no spade queen"
        );
        assert_eq!(words("Keycard ask in ♥"), "Keycard ask in hearts");
    }

    // ── Audience::Standard ───────────────────────────────────────────

    /// An `Announced` for `before` and `after`, the others unknown.
    fn announced(desc: &str, before: &SeatKnowledge, after: &SeatKnowledge) -> Announced {
        let fresh = SeatKnowledge::default();
        let mut a = Announced::new(&shown(desc, before, after, [&fresh, &fresh, &fresh]));
        a.has_rule = true;
        a
    }

    fn line(a: &Announced) -> String {
        a.render(Audience::Standard)
    }

    fn ranges(a: &Announced) -> String {
        a.standard().ranges()
    }

    fn flags(a: &Announced) -> Vec<&'static str> {
        a.standard().flags.iter().map(|f| f.flag).collect()
    }

    #[test]
    fn standard_audience_parses() {
        assert_eq!("standard".parse::<Audience>(), Ok(Audience::Standard));
        assert_eq!("Standard".parse::<Audience>(), Ok(Audience::Standard));
        assert_eq!(Audience::Standard.as_str(), "standard");
        assert_eq!(Audience::ALL.len(), 3);
        let e = "robot".parse::<Audience>().unwrap_err();
        assert!(e.contains("standard"), "{e}");
    }

    #[test]
    fn an_or_any_alternative_is_an_or_item() {
        let before = know((10, 21), ANY);
        let after = know((10, 37), [(3, 5), (3, 5), (0, 2), (3, 4)]);
        let a = announced(
            "Takeout: the unbid suits and 12+, or any 18+",
            &before,
            &after,
        );
        // The six keys plain (the shape open: the hull), the OR items
        // after the flags.
        assert_eq!(
            ranges(&a),
            "S=0+,H=0+,D=0+,C=0+,HCP=10+,Total=10+,NAT,\
             S=3-4 OR Total=18+,H=0-2 OR Total=18+,D=3-5 OR Total=18+,C=3-5 OR Total=18+"
        );
        // Our own parser reads it back as a standard line, the shape
        // open for the hull.
        let p = crate::meanings::parse(&line(&a), None);
        assert_eq!(p.len[3], Some(Range::new(0, 13)));
        assert!(p.hcp.is_some());
        // A suit with no range written has no alternative.
        let after = know((10, 37), [(0, 13), (0, 13), (0, 2), (3, 4)]);
        let a = announced("Takeout: 12+, or any 18+", &before, &after);
        let r = ranges(&a);
        assert_eq!(
            r,
            "S=0+,H=0+,D=0+,C=0+,HCP=10+,Total=10+,NAT,S=3-4 OR Total=18+,H=0-2 OR Total=18+"
        );
        // No alternative in the words, none in the line.
        let a = announced("Takeout: the unbid suits and 12+", &before, &after);
        assert!(!ranges(&a).contains(" OR "));
    }

    #[test]
    fn value_writer_forms() {
        let fresh = SeatKnowledge::default();
        // Nothing limited: `0+` everywhere.
        let a = announced("", &fresh, &fresh);
        assert_eq!(ranges(&a), "S=0+,H=0+,D=0+,C=0+,HCP=0+,Total=0+,NAT");
        // 5+ spades: the tops of 8 are the arithmetic's, not written; a
        // real top of 6 is.
        let after = know((10, 21), [(0, 8), (0, 8), (0, 8), (5, 13)]);
        let a = announced("5+ spades", &fresh, &after);
        assert_eq!(ranges(&a), "S=5+,H=0+,D=0+,C=0+,HCP=10-21,Total=10-21,NAT");
        let after = know((10, 21), [(0, 6), (0, 6), (0, 6), (5, 13)]);
        let a = announced("5+ spades", &fresh, &after);
        assert_eq!(
            ranges(&a),
            "S=5+,H=0-6,D=0-6,C=0-6,HCP=10-21,Total=10-21,NAT"
        );
        // An exact length is `n`, a top of 7 is not written.
        let after = know((10, 21), [(4, 4), (0, 7), (2, 5), (0, 13)]);
        let a = announced("", &fresh, &after);
        assert_eq!(ranges(&a), "S=0+,H=2-5,D=0+,C=4,HCP=10-21,Total=10-21,NAT");
    }

    #[test]
    fn deck_caps_and_open_totals() {
        let fresh = SeatKnowledge::default();
        // Responder to a 15-17 notrump: 25 is the deck's cap, so open.
        let partner = know((15, 17), [(2, 5); 4]);
        let after = know((0, 25), [(0, 11); 4]);
        let mut a = announced("", &fresh, &after);
        a.others = [
            Sketch::from(&partner),
            Sketch::from(&fresh),
            Sketch::from(&fresh),
        ];
        assert_eq!(ranges(&a), "S=0+,H=0+,D=0+,C=0+,HCP=0+,Total=0+,NAT");
        // A top that is a limit is written on Total too.
        let after = know((0, 14), ANY);
        let mut a = announced("", &fresh, &after);
        a.others = [
            Sketch::from(&partner),
            Sketch::from(&fresh),
            Sketch::from(&fresh),
        ];
        assert_eq!(ranges(&a), "S=0+,H=0+,D=0+,C=0+,HCP=0-14,Total=0-14,NAT");
        // Total's top only when HCP's is written.
        let mut a = announced("", &fresh, &after);
        a.after.hcp = Range::new(10, 37);
        a.after.total = [Range::new(10, 20); 2];
        let s = a.standard();
        assert_eq!(s.keys[4].value, "10+");
        assert_eq!(s.keys[5].value, "10+");
        assert!(s.keys[5].open);
    }

    #[test]
    fn edges_come_from_the_likely_range_one_point_only() {
        let fresh = SeatKnowledge::default();
        let after = know((14, 17), [(2, 5); 4]);
        let mut a = announced("", &fresh, &after);
        // Likely 15-17 inside 14-17: the 14 is an edge.
        a.after.likely_hcp = Range::new(15, 17);
        let k = a.standard().keys[4].clone();
        assert_eq!(k.value, "(14)15-17");
        assert_eq!((k.lo, k.hi, k.edge_lo, k.edge_hi), (15, 17, Some(14), None));
        // A gap of two is not an edge.
        a.after.likely_hcp = Range::new(16, 17);
        assert_eq!(a.standard().keys[4].value, "14-17");
        // No likely range: none.
        a.after.likely_hcp = a.after.hcp;
        assert_eq!(a.standard().keys[4].value, "14-17");
        // A high edge.
        a.after.likely_hcp = Range::new(14, 16);
        let k = a.standard().keys[4].clone();
        assert_eq!(k.value, "14-16(17)");
        assert_eq!((k.lo, k.hi, k.edge_hi), (14, 16, Some(17)));
        // Both ends.
        a.after.likely_hcp = Range::new(15, 16);
        assert_eq!(a.standard().keys[4].value, "(14)15-16(17)");
        // A high edge only when the top is written.
        let mut b = announced("", &fresh, &know((10, 37), ANY));
        b.after.likely_hcp = Range::new(11, 36);
        assert_eq!(b.standard().keys[4].value, "(10)11+");
        // Lengths and Total get no edges.
        let mut c = announced("", &fresh, &after);
        c.after.total = [Range::new(14, 17); 2];
        c.after.likely_hcp = Range::new(15, 17);
        assert_eq!(c.standard().keys[5].value, "14-17");
    }

    #[test]
    fn total_counts_suit_points_once_a_suit_is_agreed() {
        let fresh = SeatKnowledge::default();
        let after = know((12, 14), ANY);
        let mut a = announced("", &fresh, &after);
        a.after.total = [Range::new(12, 14), Range::new(14, 16)];
        assert_eq!(a.standard().keys[5].value, "12-14");
        a.trump = Some(2);
        assert_eq!(a.standard().keys[5].value, "14-16");
    }

    #[test]
    fn flags_come_from_their_sources_in_the_fixed_order() {
        let fresh = SeatKnowledge::default();
        let after = know((10, 21), ANY);
        let mut a = announced("", &fresh, &after);
        assert_eq!(flags(&a), ["NAT"]);
        // ART is the rule's, and a natural call is not ART.
        a.artificial = true;
        assert_eq!(flags(&a), ["ART"]);
        // A transfer, forcing one round.
        a.ask = Some("transfer".into());
        a.forcing = Forcing::Round;
        assert_eq!(flags(&a), ["ART", "TRF", "F1"]);
        // FG, never GF.
        a.forcing = Forcing::Game;
        a.ask = Some("majors".into());
        assert_eq!(flags(&a), ["ART", "ASK", "FG"]);
        // A relay, a cue bid.
        a.ask = Some("mj_relay".into());
        a.forcing = Forcing::None;
        assert_eq!(flags(&a), ["ART", "(R)"]);
        a.ask = Some("control".into());
        assert_eq!(flags(&a), ["ART", "CUE"]);
        // Signoff and an invitation are not questions.
        a.ask = Some("signoff".into());
        assert_eq!(flags(&a), ["ART", "S/O"]);
        a.ask = Some("raise_invite".into());
        assert_eq!(flags(&a), ["ART", "INV"]);
        a.ask = Some("penalty".into());
        assert_eq!(flags(&a), ["ART"]);
        // A slam try invites slam, not game: no INV, and not a question (ASK).
        a.ask = Some("slam_try(H)".into());
        assert_eq!(flags(&a), ["ART"]);
        a.ask = Some("major_slam_invite(H)".into());
        assert_eq!(flags(&a), ["ART"]);
        // A natural invitation.
        a.artificial = false;
        a.ask = Some("limit_raise".into());
        assert_eq!(flags(&a), ["NAT", "INV"]);
        // A natural bid that asks (not NAT), an alerted one, one no rule
        // reads, a pass, a double.
        a.ask = Some("checkback".into());
        assert_eq!(flags(&a), Vec::<&str>::new());
        a.ask = None;
        a.rule_alerted = true;
        assert_eq!(flags(&a), Vec::<&str>::new());
        a.rule_alerted = false;
        a.has_rule = false;
        assert_eq!(flags(&a), Vec::<&str>::new());
        a.has_rule = true;
        for kind in [CallKind::Pass, CallKind::Double, CallKind::Redouble] {
            a.call_kind = kind;
            assert_eq!(flags(&a), Vec::<&str>::new(), "{kind:?}");
        }
        a.call_kind = CallKind::Double;
        a.artificial = true;
        a.forcing = Forcing::Round;
        assert_eq!(flags(&a), ["ART", "F1"]);
    }

    #[test]
    fn bal_is_exact_and_marks_the_change() {
        let fresh = SeatKnowledge::default();
        let mut after = know((15, 17), [(2, 5); 4]);
        // 2-5 in every suit includes 5-4-2-2: no BAL from lengths alone.
        let a = announced("", &fresh, &after);
        assert_eq!(flags(&a), ["NAT"]);
        after.balanced = Tri::True;
        let a = announced("", &fresh, &after);
        assert_eq!(flags(&a), ["NAT", "BAL"]);
        let s = a.standard();
        assert!(s.flags[1].changed);
        // Still balanced on the next call: BAL again, not changed; the
        // call flags are never repeated.
        let b = announced("", &after, &after);
        let s = b.standard();
        assert_eq!(
            s.flags
                .iter()
                .map(|f| (f.flag, f.changed))
                .collect::<Vec<_>>(),
            [("NAT", true), ("BAL", false)]
        );
    }

    #[test]
    fn changed_is_what_the_line_writes() {
        let fresh = SeatKnowledge::default();
        // 0-13 to 0-8 spades after five hearts is arithmetic: both `0+`.
        let after = know((10, 21), [(0, 8), (0, 8), (5, 13), (0, 8)]);
        let a = announced("5+ hearts", &fresh, &after);
        let s = a.standard();
        let changed: Vec<_> = s.keys.iter().filter(|k| k.changed).map(|k| k.key).collect();
        assert_eq!(changed, ["H", "HCP", "Total"]);
        // A call that narrows nothing the line writes changes no key.
        let b = announced("", &after, &after);
        assert!(b.standard().keys.iter().all(|k| !k.changed));
    }

    #[test]
    fn convention_name_from_the_description_or_the_module() {
        let fresh = SeatKnowledge::default();
        let after = know((0, 37), [(0, 8), (0, 8), (5, 13), (0, 8)]);
        // From the description, kept as written.
        let a = announced("Stayman: asks for a 4-card major", &fresh, &fresh);
        let s = a.standard();
        assert_eq!(s.convention.as_deref(), Some("Stayman"));
        assert_eq!(s.text, "Stayman: asks for a 4-card major");
        // From the module, before a description that has none.
        let mut a = announced("Transfer to hearts", &fresh, &after);
        a.convention = Some("Jacoby Transfers".into());
        let s = a.standard();
        assert_eq!(s.convention.as_deref(), Some("Jacoby Transfers"));
        assert_eq!(s.text, "Jacoby Transfers: 5+ !H");
        // The retransfer after a super-accept: named, never lower case.
        let mut a = announced(
            "retransfer to hearts, after the super-accept, to play or game",
            &fresh,
            &fresh,
        );
        a.convention = Some("Jacoby Transfers".into());
        assert_eq!(
            a.standard().text,
            "Jacoby Transfers: retransfer to hearts, after the super-accept, to play or game"
        );
        // A system rule has no name, and no colon in its text.
        let a = announced("Major opening, 5+ hearts", &fresh, &after);
        let s = a.standard();
        assert_eq!(s.convention, None);
        assert!(!s.text.contains(": "), "{}", s.text);
        // A second colon after the name is a comma.
        let a = announced("Lebensohl: 2NT: relay to 3C", &fresh, &fresh);
        assert_eq!(a.standard().text, "Lebensohl: 2NT, relay to 3C");
        let mut a = announced("Relay: to 3C", &fresh, &fresh);
        a.convention = Some("Lebensohl".into());
        a.description = "Transfer: yes: no".into();
        assert_eq!(a.standard().text, "Transfer: yes, no");
        // Whatever precedes the first colon is the name, so a text with no
        // name has no colon.
        let a = announced("Shows 5+ hearts", &fresh, &fresh);
        assert!(!a.standard().text.contains(": "));
    }

    #[test]
    fn a_suit_word_the_range_repeats_is_dropped() {
        assert_eq!(drop_suit_echo("hearts, 5+ !H"), "5+ !H");
        assert_eq!(drop_suit_echo("spades, 5+ !S, 0-4 !H"), "5+ !S, 0-4 !H");
        // The suit is news where no range writes it.
        assert_eq!(
            drop_suit_echo("hearts, after the super-accept"),
            "hearts, after the super-accept"
        );
        assert_eq!(drop_suit_echo("hearts, 5+ !S"), "hearts, 5+ !S");
    }

    #[test]
    fn words_repeating_the_name_are_dropped() {
        assert_eq!(drop_repeats("Jacoby Transfers", "Transfer to !H"), "!H");
        assert_eq!(
            drop_repeats("Jacoby Transfers", "Transfer to !H, 5+ !H"),
            "!H, 5+ !H"
        );
        assert_eq!(
            drop_repeats("Stayman", "Stayman asks for a major"),
            "asks for a major"
        );
        assert_eq!(
            drop_repeats("Roman Keycard Blackwood", "Keycard ask, 5+ !S"),
            "ask, 5+ !S"
        );
        // Nothing repeated: unchanged. Only repeats: kept.
        assert_eq!(
            drop_repeats("Stayman", "asks for a major"),
            "asks for a major"
        );
        assert_eq!(drop_repeats("Stayman", "Stayman"), "Stayman");
        // A connector is only dropped after a repeat.
        assert_eq!(drop_repeats("Splinter", "to !H"), "to !H");
        // Through the line, from a module name and from a description prefix.
        let fresh = SeatKnowledge::default();
        let mut a = announced("Transfer to !H", &fresh, &fresh);
        a.convention = Some("Jacoby Transfers".into());
        assert_eq!(a.standard().text, "Jacoby Transfers: !H");
        let a = announced("Stayman: Stayman asks", &fresh, &fresh);
        assert_eq!(a.standard().text, "Stayman: asks");
    }

    #[test]
    fn suits_are_marked_in_the_text() {
        let fresh = SeatKnowledge::default();
        let after = know((10, 21), [(0, 8), (0, 8), (0, 8), (5, 13)]);
        // A symbol after a level, and on its own, in a description; an
        // extra the same way.
        let a = announced("Cue bid 4♣ shows ♠ control", &fresh, &after);
        assert_eq!(
            a.standard().text,
            "Cue bid 4!C shows !S control, 10-21 HCP, 5+ !S"
        );
        // Words already in a description stay.
        let a = announced("Shows five or more hearts", &fresh, &fresh);
        assert_eq!(a.standard().text, "Shows 5+ hearts");
        // A mark counts as said: "5+ !S" is not stated twice.
        let a = announced("Opening: 5+ ♠", &fresh, &after);
        assert_eq!(a.standard().text, "Opening: 5+ !S, 10-21 HCP");
        // The mark reads as a suit in "at most one".
        let a = announced("At most one ♦", &fresh, &fresh);
        assert_eq!(a.standard().text, "0-1 !D");
    }

    #[test]
    fn the_text_leaves_out_what_the_flags_say() {
        let fresh = SeatKnowledge::default();
        let mut a = announced("Stayman: asks for a 4-card major", &fresh, &fresh);
        a.artificial = true;
        a.forcing = Forcing::Round;
        a.ask = Some("majors".into());
        a.transfer = Some(3);
        let s = a.standard();
        assert_eq!(s.text, "Stayman: asks for a 4-card major");
        assert_eq!(
            s.line(),
            "S=0+,H=0+,D=0+,C=0+,HCP=0+,Total=0+,ART,ASK,F1 :: Stayman: asks for a 4-card major"
        );
    }

    #[test]
    fn an_empty_text_leaves_out_the_separator() {
        let fresh = SeatKnowledge::default();
        // Completing a transfer: partner's TRF answered, nothing narrowed.
        let mut a = announced("Completes the transfer", &fresh, &fresh);
        a.answers = Some("transfer".into());
        assert_eq!(line(&a), "S=0+,H=0+,D=0+,C=0+,HCP=0+,Total=0+,NAT");
        // A forced relay answer.
        let mut a = announced("Relay answer", &fresh, &fresh);
        a.answers = Some("mj_relay".into());
        assert!(!line(&a).contains("::"));
        // A call no rule explains, with nothing to say.
        let mut a = announced("", &fresh, &fresh);
        a.has_rule = false;
        a.call_kind = CallKind::Pass;
        assert_eq!(line(&a), "S=0+,H=0+,D=0+,C=0+,HCP=0+,Total=0+");
        // The filler "Pass" of a call no rule reads is never the text.
        let mut a = announced("Pass", &fresh, &fresh);
        a.has_rule = false;
        a.call_kind = CallKind::Pass;
        assert!(!line(&a).contains("::"), "{}", line(&a));
        // A pass with a rule's words and nothing narrowed.
        let mut a = announced("No further bid", &fresh, &fresh);
        a.call_kind = CallKind::Pass;
        assert!(!line(&a).contains("::"));
        // But "No overcall, 0-14 HCP" narrows, and a forcing pass is kept.
        let after = know((0, 14), ANY);
        let mut a = announced("No overcall", &fresh, &after);
        a.call_kind = CallKind::Pass;
        assert!(
            line(&a).ends_with(" :: No overcall, 0-14 HCP"),
            "{}",
            line(&a)
        );
        let mut a = announced("Forced pass", &fresh, &fresh);
        a.call_kind = CallKind::Pass;
        a.forcing = Forcing::Round;
        assert!(line(&a).ends_with(",F1 :: Forced pass"), "{}", line(&a));
        // A description keeps its text on an ordinary call.
        let a = announced("Notrump opening", &fresh, &fresh);
        assert!(line(&a).ends_with(" :: Notrump opening"), "{}", line(&a));
        // A call with no rule but an extra says only the extra.
        let after = know((10, 21), [(0, 8), (0, 8), (0, 8), (5, 13)]);
        let mut a = announced("", &fresh, &after);
        a.has_rule = false;
        assert!(line(&a).ends_with(" :: 10-21 HCP, 5+ !S"), "{}", line(&a));
    }

    #[test]
    fn standard_renders_through_the_audience() {
        let fresh = SeatKnowledge::default();
        let a = announced("Stayman: asks", &fresh, &fresh);
        assert_eq!(a.render(Audience::Standard), a.standard().line());
        // The other audiences do not change.
        assert_eq!(a.render(Audience::Human), "Stayman: asks");
    }

    #[test]
    fn standard_serializes_the_structure() {
        let fresh = SeatKnowledge::default();
        let mut a = announced(
            "Transfer to hearts",
            &fresh,
            &know((0, 37), [(0, 6), (0, 6), (5, 13), (0, 4)]),
        );
        a.artificial = true;
        a.ask = Some("transfer".into());
        a.forcing = Forcing::Round;
        a.convention = Some("Jacoby Transfers".into());
        let j = serde_json::to_value(a.standard()).unwrap();
        assert_eq!(
            j["ranges"],
            "S=0-4,H=5+,D=0-6,C=0-6,HCP=0+,Total=0+,ART,TRF,F1"
        );
        assert_eq!(j["convention"], "Jacoby Transfers");
        assert_eq!(j["keys"][0]["key"], "S");
        assert_eq!(j["keys"][0]["max"], 4);
        assert_eq!(j["keys"][1]["open"], true);
        assert_eq!(j["keys"][1]["changed"], true);
        assert_eq!(j["keys"][4]["changed"], false);
        assert_eq!(j["flags"][1]["flag"], "TRF");
        assert_eq!(
            j["line"],
            "S=0-4,H=5+,D=0-6,C=0-6,HCP=0+,Total=0+,ART,TRF,F1 :: Jacoby Transfers: 0-4 !S, 5+ !H"
        );
    }

    // `known()`: honour facts and ranges.

    use crate::honours::{card_bit, HonSet};

    /// The set of holdings where `f` holds.
    fn set(f: impl Fn(u16) -> bool) -> HonSet {
        HonSet::from_fn(f)
    }
    const SA: u16 = 1 << 12; // spade ace
    const SK: u16 = 1 << 13;
    const HQ: u16 = 1 << 10;
    const DK: u16 = 1 << 5;
    const CK: u16 = 1 << 1;

    #[test]
    fn card_bits_are_as_the_walk_reads_them() {
        assert_eq!(card_bit(3, 0), SA);
        assert_eq!(card_bit(3, 1), SK);
        assert_eq!(card_bit(2, 2), HQ);
        assert_eq!(card_bit(1, 1), DK);
        assert_eq!(card_bit(0, 1), CK);
    }

    #[test]
    fn single_facts() {
        // The heart queen held, the spade ace not: both from "any".
        let after = set(|h| h & HQ != 0 && h & SA == 0);
        assert_eq!(honour_facts(None, Some(&after)), "no ♠A, ♥Q");
        // Not repeated when the call before had made them known.
        let before = set(|h| h & HQ != 0);
        assert_eq!(honour_facts(Some(&before), Some(&after)), "no ♠A");
        // A card that was already out is not news.
        let before = set(|h| h & SA == 0);
        assert_eq!(honour_facts(Some(&before), Some(&after)), "♥Q");
    }

    #[test]
    fn exactly_one_of_two_cards() {
        // Same suit: ace or king, not both.
        let after = set(|h| (h & SA != 0) != (h & SK != 0));
        assert_eq!(honour_facts(None, Some(&after)), "♠A/K");
        // Different suits.
        let after = set(|h| (h & DK != 0) != (h & CK != 0));
        assert_eq!(honour_facts(None, Some(&after)), "♦K/♣K");
    }

    #[test]
    fn both_or_neither() {
        let after = set(|h| (h & SA != 0) == (h & SK != 0));
        assert_eq!(honour_facts(None, Some(&after)), "♠AK or none");
        let after = set(|h| (h & DK != 0) == (h & CK != 0));
        assert_eq!(honour_facts(None, Some(&after)), "♦K♣K or none");
    }

    #[test]
    fn a_relation_the_printed_ones_imply_is_left_out() {
        // Exactly one of the spade ace and king, and one of the spade king
        // and the diamond king: so the spade ace and the diamond king are
        // both or neither, and the third pair (the spade king with the
        // diamond king) follows from the two printed.
        let after = set(|h| (h & SA != 0) != (h & SK != 0) && (h & SK != 0) != (h & DK != 0));
        assert_eq!(honour_facts(None, Some(&after)), "♠A/K, ♠A♦K or none");
    }

    #[test]
    fn nothing_made_known_prints_a_dash() {
        assert_eq!(honour_facts(None, Some(&HonSet::full())), "–");
        assert_eq!(honour_facts(None, None), "–");
        // The same set before and after: nothing new.
        let s = set(|h| h & HQ != 0);
        assert_eq!(honour_facts(Some(&s), Some(&s)), "–");
    }

    #[test]
    fn only_facts_true_of_every_holding_are_printed() {
        // Either the ace or the king of spades (or both), nothing else
        // fixed: a three-card relation is not printed, nor an "or".
        let after = set(|h| h & (SA | SK | HQ) != 0);
        assert_eq!(honour_facts(None, Some(&after)), "–");
    }

    #[test]
    fn ranges_as_a_call_made_them_known() {
        let r = Range::new;
        assert_eq!(range_text(r(0, 11), r(4, 4)), "4");
        assert_eq!(range_text(r(0, 11), r(0, 2)), "0-2");
        assert_eq!(range_text(r(0, 11), r(9, 11)), "9+");
        assert_eq!(range_text(r(3, 11), r(5, 9)), "5-9");
    }
}
