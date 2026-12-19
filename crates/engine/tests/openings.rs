//! Openings have a standard meaning; a system overrides it
//! (docs/BIDDING-MODEL.md 3.19): an `after` pattern binds an opening only
//! in its standard meaning unless it names one (`1C:strong_club`) or takes
//! any (`any 1x`), on either side of the table.

use std::path::Path;

use bridge_card::{Card, Value};
use bridge_types::{Call, Direction, ScoringMethod, Vulnerability};
use rbb_engine::{Engine, RuleSet};

const BASE: &str = r#"
module base "Natural"

standard opening 1C = natural

when opening
  1C  "Clubs"  shows C>=3
after 1C (P)
  1H  "Hearts, natural"  shows H>=4
after any 1C (X)
  XX  "Redouble over any 1♣"
after 1C (P) 1H (P)
  1S  "Spades, natural"  shows S>=4
"#;

const STRONG: &str = r#"
module strong "Strong club"
  convention bidding_conventions/precision_2d

opening 1C = strong_club

after 1C:strong_club (P)
  1D  "Negative"  artificial
after 1C:natural (P)
  1S  "Never: 1C here is strong"
"#;

const DEFENCE: &str = r#"
module defence "Over their strong club"
after (1C:strong_club)
  X   "Majors over their strong club"  artificial
after (1C)
  1H  "Natural overcall"  shows H>=5
"#;

fn rules() -> (RuleSet, Card, Card) {
    let vocab = rbb_engine::rules_vocabulary(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pack/pack.json"),
    )
    .unwrap();
    let modules = [
        ("base.bid", BASE),
        ("strong.bid", STRONG),
        ("defence.bid", DEFENCE),
    ]
    .iter()
    .map(|(f, s)| bidspec::compile(s, f, vocab.registry()).unwrap())
    .collect::<Vec<_>>();
    assert!(rbb_engine::check_openings(&modules).is_empty());
    let natural = Card::new(&vocab);
    let mut strong = Card::new(&vocab);
    strong
        .set("bidding_conventions/precision_2d", Value::Bool(true))
        .unwrap();
    let rules = RuleSet {
        manifest: None,
        vocab,
        modules,
        announced: Default::default(),
        alerts: Default::default(),
        tuning: Default::default(),
        convention_names: Default::default(),
        relay: Default::default(),
        stock_cards: Default::default(),
    };
    (rules, natural, strong)
}

fn calls(s: &str) -> Vec<Call> {
    s.split_whitespace()
        .map(|c| Call::from_pbn(c).unwrap())
        .collect()
}

/// The rule each call of `auction` (South deals) was read by.
fn read(engine: &Engine, auction: &str) -> Vec<Option<String>> {
    engine
        .interpret(
            Direction::South,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
            &calls(auction),
        )
        .steps
        .iter()
        .map(|s| s.explanation.clone())
        .collect()
}

#[test]
fn natural_patterns_bind_only_the_standard_meaning() {
    let (rules, natural, strong) = rules();
    // North-South play the strong club, East-West natural.
    let e = Engine::new(&strong, &natural, &rules);
    let r = read(&e, "1C P 1D");
    assert_eq!(r[2].as_deref(), Some("Negative"));
    // The natural response does not read their strong 1♣.
    let r = read(&e, "1C P 1H");
    assert_eq!(r[2], None, "{r:?}");
    // `any` binds it whatever it means.
    let r = read(&e, "1C X XX");
    assert_eq!(r[2].as_deref(), Some("Redouble over any 1♣"));
    // East's defence reads North-South's strong club.
    let r = read(&e, "1C X");
    assert_eq!(r[1].as_deref(), Some("Majors over their strong club"));
    let r = read(&e, "1C 1H");
    assert_eq!(r[1], None, "{r:?}");
}

#[test]
fn a_natural_card_reads_as_before() {
    let (rules, natural, _) = rules();
    let e = Engine::new(&natural, &natural, &rules);
    assert_eq!(read(&e, "1C P 1H")[2].as_deref(), Some("Hearts, natural"));
    assert_eq!(
        read(&e, "1C P 1H P 1S")[4].as_deref(),
        Some("Spades, natural")
    );
    assert_eq!(read(&e, "1C P 1D")[2], None);
    // `1C:natural` names the standard meaning: it binds here.
    assert_eq!(
        read(&e, "1C P 1S")[2].as_deref(),
        None,
        "the strong module is off on a natural card"
    );
    assert_eq!(read(&e, "1C 1H")[1].as_deref(), Some("Natural overcall"));
    assert_eq!(
        read(&e, "1C X XX")[2].as_deref(),
        Some("Redouble over any 1♣")
    );
}

#[test]
fn an_undeclared_meaning_refuses_the_load() {
    let vocab = rbb_engine::rules_vocabulary(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pack/pack.json"),
    )
    .unwrap();
    let m = bidspec::compile(
        "module m \"m\"\nafter 1C:polish (P)\n  1D \"x\"\n",
        "m.bid",
        vocab.registry(),
    )
    .unwrap();
    let d = rbb_engine::check_openings(&[m]);
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(d[0].message.contains("polish"));
}
