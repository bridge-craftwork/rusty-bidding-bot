//! Test cases written next to the rules they test (`<module>.test`).
//!
//! ```text
//! # Settings apply to the lines below them and can change part way.
//! card    21GF-DEFAULT        # a card name (looked up in the cards
//!                             # directory) or a path to .bbsa / card JSON,
//!                             # then optional changes: path=value ...
//!                             # (tuning=P plays tuning profile P,
//!                             # tuning.<key>=v sets a tuning value)
//! ew-card Standard-Modern-Precision   # optional: East-West play this card,
//!                             # `card` then names North-South's only. A later
//!                             # `card` line sets both sides again.
//! dealer  S
//! vul     None
//! scoring MP
//!
//! # seat hand              | auction           | expect | why
//! N 82.QJ973.K94.J83       | 1NT P             | 2D     | five hearts, weak: transfer
//! S AK5.KJ7.Q942.K83       | 1NT P 2D P        | !P     | the transfer is forcing
//! N 8.KQ9732.K94.Q83       | 1NT P             | 4D/2D  | either route is fine
//! ```
//!
//! The seat must be the one to call after the auction. `expect` is a call,
//! `!call` (anything but), or alternatives separated by `/`.
//!
//! `expect` may end with `~ "TEXT"` (a meaning check): the case then also
//! needs the explanation of the chosen call, as interpreting it at that
//! position gives it (what the table is told, `{known(...)}` filled in),
//! to contain TEXT:
//!
//! ```text
//! S AK5.KJ7.Q942.K83 | 1NT P 2D P | !P ~ "transfer" | the transfer is forcing
//! ```

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use bridge_card::{bbsa, Card};
use bridge_types::{Call, Direction, Hand, ScoringMethod, Vulnerability};
use serde::Serialize;

use crate::stock::StockCard;
use crate::Engine;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum Expect {
    AnyOf(Vec<Call>),
    Not(Call),
}

impl Expect {
    pub fn accepts(&self, call: &Call) -> bool {
        match self {
            Expect::AnyOf(calls) => calls.contains(call),
            Expect::Not(c) => c != call,
        }
    }
}

impl std::fmt::Display for Expect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Expect::AnyOf(calls) => {
                let v: Vec<String> = calls.iter().map(|c| c.to_pbn()).collect();
                write!(f, "{}", v.join("/"))
            }
            Expect::Not(c) => write!(f, "anything but {}", c.to_pbn()),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Case {
    pub file: String,
    pub line: usize,
    pub card: String,
    /// East-West's card when an `ew-card` line named one (else `card` plays both sides).
    pub ew_card: Option<String>,
    pub dealer: Direction,
    pub vul: Vulnerability,
    pub scoring: ScoringMethod,
    pub seat: Direction,
    pub hand: String,
    pub auction: Vec<Call>,
    pub expect: Expect,
    /// Text the explanation of the chosen call must contain (`~ "TEXT"`).
    pub means: Option<String>,
    pub why: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Outcome {
    pub case: Case,
    pub got: Call,
    pub explanation: String,
    pub passed: bool,
    /// Candidates, one per line, for a failure report.
    pub trace: String,
}

impl Outcome {
    /// One line: `file:line: seat hand | auction | expected X, got Y (meaning)`.
    pub fn summary(&self) -> String {
        let c = &self.case;
        let auction: Vec<String> = c.auction.iter().map(|c| c.to_pbn()).collect();
        format!(
            "{}:{}: {} {} | {} | expected {}, got {} ({})",
            c.file,
            c.line,
            c.seat.to_char(),
            c.hand,
            auction.join(" "),
            c.expect,
            self.got.to_pbn(),
            self.explanation
        )
    }

    /// The summary, the case's `why`, and for a failure the candidates.
    pub fn report(&self) -> String {
        let mut s = self.summary();
        if !self.case.why.is_empty() {
            s += &format!("\n    why: {}", self.case.why);
        }
        if !self.passed {
            s += "\n";
            s += &self.trace;
        }
        s
    }
}

fn parse_calls(s: &str) -> Result<Vec<Call>, String> {
    s.split_whitespace()
        .map(|c| Call::from_pbn(c).ok_or_else(|| format!("bad call {c:?}")))
        .collect()
}

/// The expect column: the calls, then optionally `~ "TEXT"`.
fn parse_expect_means(s: &str) -> Result<(Expect, Option<String>), String> {
    let Some((calls, text)) = s.split_once('~') else {
        return Ok((parse_expect(s)?, None));
    };
    let text = text.trim();
    let quoted = text
        .strip_prefix('"')
        .and_then(|t| t.strip_suffix('"'))
        .ok_or_else(|| format!("after ~ expected a quoted text, found {text:?}"))?;
    Ok((parse_expect(calls)?, Some(quoted.to_string())))
}

fn parse_expect(s: &str) -> Result<Expect, String> {
    let s = s.trim();
    if let Some(rest) = s.strip_prefix('!') {
        return Ok(Expect::Not(
            parse_calls(rest)?
                .into_iter()
                .next()
                .ok_or("expected a call after !")?,
        ));
    }
    let calls = s
        .split('/')
        .map(|c| Call::from_pbn(c.trim()).ok_or_else(|| format!("bad call {c:?}")))
        .collect::<Result<Vec<_>, _>>()?;
    if calls.is_empty() {
        return Err("expected a call".into());
    }
    Ok(Expect::AnyOf(calls))
}

/// Parse a `.test` file.
pub fn parse(text: &str, file: &str) -> Result<Vec<Case>, Vec<String>> {
    let mut cases = Vec::new();
    let mut errors = Vec::new();
    let mut card = "21GF-DEFAULT".to_string();
    let mut ew_card: Option<String> = None;
    let mut dealer = Direction::South;
    let mut vul = Vulnerability::None;
    let mut scoring = ScoringMethod::Matchpoints;
    for (n, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut err = |m: String| errors.push(format!("{file}:{}: {m}", n + 1));
        if !line.contains('|') {
            let (key, value) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            let value = value.trim();
            match key {
                "card" => {
                    card = value.to_string();
                    ew_card = None;
                }
                "ew-card" => ew_card = Some(value.to_string()),
                "dealer" => match value.chars().next().and_then(|c| Direction::from_char(c.to_ascii_uppercase())) {
                    Some(d) => dealer = d,
                    None => err(format!("dealer {value:?}: expected N, E, S or W")),
                },
                "vul" => match Vulnerability::from_pbn(value) {
                    Some(v) => vul = v,
                    None => err(format!("vul {value:?}: expected None, NS, EW or All")),
                },
                "scoring" => match ScoringMethod::from_pbn(value) {
                    Some(s) => scoring = s,
                    None => err(format!("scoring {value:?}: expected MP or IMP")),
                },
                _ => err(format!("expected a setting (card, ew-card, dealer, vul, scoring) or a case `seat hand | auction | expect | why`, found {key:?}")),
            }
            continue;
        }
        let cols: Vec<&str> = line.split('|').map(str::trim).collect();
        if cols.len() < 3 {
            err("a case needs `seat hand | auction | expect` and an optional `| why`".into());
            continue;
        }
        let (seat_hand, auction, expect) = (cols[0], cols[1], cols[2]);
        let why = cols.get(3).copied().unwrap_or("").to_string();
        let Some((seat, hand)) = seat_hand.split_once(char::is_whitespace) else {
            err("expected `seat hand`, e.g. `N 82.QJ973.K94.J83`".into());
            continue;
        };
        let Some(seat) = seat
            .chars()
            .next()
            .and_then(|c| Direction::from_char(c.to_ascii_uppercase()))
        else {
            err(format!("seat {seat:?}: expected N, E, S or W"));
            continue;
        };
        let hand = hand.trim();
        if Hand::from_pbn(hand).is_none_or(|h| h.len() != 13) {
            err(format!("hand {hand:?}: expected 13 cards as S.H.D.C"));
            continue;
        }
        let auction = match parse_calls(auction) {
            Ok(a) => a,
            Err(e) => {
                err(e);
                continue;
            }
        };
        let next = (0..auction.len()).fold(dealer, |d, _| d.next());
        if next != seat {
            err(format!(
                "after this auction with dealer {} it is {}'s turn, not {}'s",
                dealer.to_char(),
                next.to_char(),
                seat.to_char()
            ));
            continue;
        }
        let (expect, means) = match parse_expect_means(expect) {
            Ok(e) => e,
            Err(e) => {
                err(e);
                continue;
            }
        };
        cases.push(Case {
            file: file.to_string(),
            line: n + 1,
            card: card.clone(),
            ew_card: ew_card.clone(),
            dealer,
            vul,
            scoring,
            seat,
            hand: hand.to_string(),
            auction,
            expect,
            means,
            why,
        });
    }
    if errors.is_empty() {
        Ok(cases)
    } else {
        Err(errors)
    }
}

/// Every `.test` file under `dir`, sorted.
pub fn find(dir: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        if dir.is_file() {
            out.push(dir.to_path_buf());
            return;
        }
        if let Ok(entries) = std::fs::read_dir(dir) {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "test") {
                    out.push(p);
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, &mut out);
    out.sort();
    out
}

/// The stock cards a host brings with it, for a name neither the cases'
/// folder, `--cards` nor the rules' own `cards/` has (rbb's built-in copy).
pub type BuiltinCards<'a> = dyn Fn(&str) -> Option<StockCard> + Sync + 'a;

/// Where a `card` line finds its card.
struct CardSources<'a> {
    /// `--cards`: a folder of `.bbsa` cards, with `json/` beside it.
    cards_dir: Option<&'a Path>,
    rules: &'a crate::RuleSet,
    builtin: &'a BuiltinCards<'a>,
}

/// A `card` line: the card, then `path=value` changes to it; `tuning=P`
/// and `tuning.<key>=v` choose the tuning both sides play.
fn load_card(
    line: &str,
    test_dir: &Path,
    from: &CardSources,
) -> Result<(Card, crate::tuning::TuningChoice), String> {
    let mut words = line.split_whitespace();
    let spec = words.next().ok_or("card: expected a card name or path")?;
    let mut card = load_card_file(spec, test_dir, from)?;
    let mut choice = crate::tuning::TuningChoice::default();
    let words: Vec<&str> = words.collect();
    crate::tuning::apply_changes(&mut card, &mut choice, &words)?;
    Ok((card, choice))
}

fn load_card_file(spec: &str, test_dir: &Path, from: &CardSources) -> Result<Card, String> {
    let vocab = &from.rules.vocab;
    // A file: next to the test, or as the path is written.
    let file = [test_dir.join(spec), PathBuf::from(spec)]
        .into_iter()
        .find(|p| p.is_file());
    // A stock card that also comes as card JSON plays the JSON, as
    // rbb_assets::card_json does. `--cards` first (a folder of cards under
    // test, `json/` beside its `bbsa/`), then the rules' own stock cards
    // (the pack's `cards/`), then the ones built into the binary.
    let from_dir = from.cards_dir.and_then(|cards_dir| {
        let json = cards_dir
            .parent()
            .map(|p| p.join("json").join(format!("{spec}.json")))
            .unwrap_or_default();
        [json, cards_dir.join(format!("{spec}.bbsa"))]
            .into_iter()
            .find(|p| p.is_file())
    });
    if let Some(path) = file.or(from_dir) {
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        return if path.extension().is_some_and(|e| e == "bbsa") {
            bbsa::import(vocab, &text, Some(spec))
                .map(|(c, _)| c)
                .map_err(|e| e.to_string())
        } else {
            Card::from_json(vocab, &text)
                .map(|(c, _)| c)
                .map_err(|e| e.to_string())
        };
    }
    let stock = from
        .rules
        .stock_cards
        .get(spec)
        .cloned()
        .or_else(|| (from.builtin)(spec))
        .ok_or_else(|| {
            format!(
                "card {spec:?} not found (looked next to the test{}, in the rules' stock cards and the built-in ones)",
                from.cards_dir
                    .map(|d| format!(", in {}", d.display()))
                    .unwrap_or_default()
            )
        })?;
    match stock {
        StockCard {
            json: Some(text), ..
        } => Card::from_json(vocab, &text)
            .map(|(c, _)| c)
            .map_err(|e| e.to_string()),
        StockCard {
            bbsa: Some(text), ..
        } => bbsa::import(vocab, &text, Some(spec))
            .map(|(c, _)| c)
            .map_err(|e| e.to_string()),
        _ => Err(format!("stock card {spec:?} has neither .bbsa nor JSON")),
    }
}

/// Run the cases in `files` against the rules in `rules`. Both sides play
/// each case's card.
pub fn run(
    files: &[PathBuf],
    rules: &Path,
    cards_dir: Option<&Path>,
    builtin: &BuiltinCards<'_>,
) -> Result<Vec<Outcome>, Vec<String>> {
    let rules = crate::load_rules(rules)
        .map_err(|d| d.iter().map(|d| d.to_string()).collect::<Vec<_>>())?;
    let sources = CardSources {
        cards_dir,
        rules: &rules,
        builtin,
    };
    // The files are independent: run them on the cores we may use
    // (`cpu_budget`), each thread with its own engines, and put the
    // results back in file order.
    let threads = crate::cpu_budget().clamp(1, files.len().max(1));
    let mut per_file: Vec<(Vec<Outcome>, Vec<String>)> = Vec::new();
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                let rules = &rules;
                let sources = &sources;
                scope.spawn(move || {
                    files
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| i % threads == t)
                        .map(|(i, f)| (i, run_file(f, rules, sources)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        let mut all: Vec<(usize, (Vec<Outcome>, Vec<String>))> = handles
            .into_iter()
            .flat_map(|h| h.join().expect("a .test thread panicked"))
            .collect();
        all.sort_by_key(|(i, _)| *i);
        per_file = all.into_iter().map(|(_, r)| r).collect();
    });
    let mut outcomes = Vec::new();
    let mut errors = Vec::new();
    for (o, e) in per_file {
        outcomes.extend(o);
        errors.extend(e);
    }
    if errors.is_empty() {
        Ok(outcomes)
    } else {
        Err(errors)
    }
}

/// One `.test` file's cases, with an engine per card line the file uses.
///
/// The engines live for the file only. An engine keeps what it worked out
/// (the sample hands consistent with each seat's calls, the candidates at
/// each position, its rule set) for as long as it lives, and nearly every
/// file plays a card line of its own: kept for the whole run, one per
/// card line and directory, they held over 14 GB on the pack's 106 files.
/// The caches never change a call, only how soon it is found.
fn run_file(
    file: &Path,
    rules: &crate::RuleSet,
    from: &CardSources,
) -> (Vec<Outcome>, Vec<String>) {
    let mut engines: HashMap<String, Engine> = HashMap::new();
    let mut outcomes = Vec::new();
    let mut errors = Vec::new();
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) => {
            errors.push(format!("{}: {e}", file.display()));
            return (outcomes, errors);
        }
    };
    let cases = match parse(&text, &file.display().to_string()) {
        Ok(c) => c,
        Err(e) => {
            errors.extend(e);
            return (outcomes, errors);
        }
    };
    let dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
    for case in cases {
        let key = match &case.ew_card {
            Some(ew) => format!("{} / {ew}", case.card),
            None => case.card.clone(),
        };
        if !engines.contains_key(&key) {
            let ew_spec = case.ew_card.as_deref().unwrap_or(&case.card);
            match load_card(&case.card, &dir, from)
                .and_then(|ns| load_card(ew_spec, &dir, from).map(|ew| (ns, ew)))
                .and_then(|((ns, tn), (ew, te))| Engine::new_tuned(&ns, &ew, rules, &[tn, te]))
            {
                Ok(engine) => {
                    engines.insert(key.clone(), engine);
                }
                Err(e) => {
                    errors.push(format!("{}:{}: {e}", case.file, case.line));
                    continue;
                }
            }
        }
        let engine = &engines[&key];
        let hand = Hand::from_pbn(&case.hand).expect("checked when parsed");
        let d = engine.bid(&hand, case.dealer, case.vul, case.scoring, &case.auction);
        let trace = d
            .candidates
            .iter()
            .map(|c| {
                format!(
                    "    {:5} {:5.3} {}",
                    c.call.to_pbn(),
                    c.descriptiveness,
                    c.outcome
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        let mut passed = case.expect.accepts(&d.call);
        let mut explanation = d.explanation;
        let mut trace = trace;
        if let (Some(want), true) = (&case.means, passed) {
            // What the table is told of the call: the explanation of the
            // call as interpreted at this position.
            let mut calls = case.auction.clone();
            calls.push(d.call.clone());
            let told = engine
                .interpret(case.dealer, case.vul, case.scoring, &calls)
                .steps
                .last()
                .and_then(|s| s.explanation.clone())
                .unwrap_or_else(|| explanation.clone());
            if !told.contains(want.as_str()) {
                passed = false;
                trace = format!(
                    "    expected the explanation to contain {want:?}, got {told:?}\n{trace}"
                );
            }
            explanation = told;
        }
        outcomes.push(Outcome {
            passed,
            got: d.call,
            explanation,
            trace,
            case,
        });
    }
    (outcomes, errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_settings_and_cases() {
        let text = "card X\ndealer S\n# c\nN 82.QJ973.K94.J83 | 1NT P | 2D | weak transfer\nS AK5.KJ7.Q942.K83 | 1NT P 2D P | !P\n";
        let cases = parse(text, "t.test").unwrap();
        assert_eq!(cases.len(), 2);
        assert_eq!(cases[0].seat, Direction::North);
        assert!(cases[1]
            .expect
            .accepts(&Call::bid(2, bridge_types::Strain::Hearts)));
        assert!(!cases[1].expect.accepts(&Call::Pass));
    }

    #[test]
    fn ew_card_sets_the_other_side_and_card_resets_it() {
        let text = "card X\nN 82.QJ973.K94.J83 | 1NT P | 2D\new-card Y\nN 82.QJ973.K94.J83 | 1NT P | 2D\ncard Z\nN 82.QJ973.K94.J83 | 1NT P | 2D\n";
        let cases = parse(text, "t.test").unwrap();
        assert_eq!(cases[0].ew_card, None);
        assert_eq!(
            (cases[1].card.as_str(), cases[1].ew_card.as_deref()),
            ("X", Some("Y"))
        );
        assert_eq!(
            (cases[2].card.as_str(), cases[2].ew_card.as_deref()),
            ("Z", None)
        );
    }

    #[test]
    fn a_meaning_check_follows_the_call() {
        let text = "N 82.QJ973.K94.J83 | 1NT P | 2D ~ \"weak transfer\" | t\nS AK5.KJ7.Q942.K83 | 1NT P 2D P | !P\n";
        let cases = parse(text, "t.test").unwrap();
        assert_eq!(cases[0].means.as_deref(), Some("weak transfer"));
        assert_eq!(cases[1].means, None);
        assert!(cases[0]
            .expect
            .accepts(&Call::bid(2, bridge_types::Strain::Diamonds)));
        let e = parse("N 82.QJ973.K94.J83 | 1NT P | 2D ~ x\n", "t.test").unwrap_err();
        assert!(e[0].contains("quoted text"), "{e:?}");
    }

    #[test]
    fn wrong_seat_is_an_error() {
        let e = parse("dealer S\nS 82.QJ973.K94.J83 | 1NT P | 2D\n", "t.test").unwrap_err();
        assert!(e[0].contains("it is N's turn"), "{e:?}");
    }
}
