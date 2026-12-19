//! `me.named(x)` is public history: a reader of my call can rule out a rule
//! whose `when` it contradicts. Before, every `me.` term counted as a
//! condition on my hand, so the reader kept a rule whose `!me.named(C)` was
//! false and read my second club bid by the first-club rule (the chooser, who
//! evaluates it with the hand, took the right one): `rbb call` and `bid-pbn`
//! then named different rules for the same call.

use std::path::Path;

use bridge_card::Card;
use bridge_types::{Call, Direction, Hand, ScoringMethod, Vulnerability};
use rbb_engine::{Engine, RuleSet};

const RULES: &str = r#"
module reread "Reread"

after 1H (P) 1N (P)
  2C  "Clubs"  shows C>=4

after 1H (P) 1N (P) 2C (P) 2D (P)
  3C  "New clubs"       shows C>=5  when !me.named(C)  priority 1
  3C  "Clubs again"     shows C>=6  when me.named(C)
"#;

fn engine() -> Engine {
    let vocab = rbb_engine::rules_vocabulary(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pack/pack.json"),
    )
    .unwrap();
    let modules = vec![bidspec::compile(RULES, "reread.bid", vocab.registry()).unwrap()];
    let card = Card::new(&vocab);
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
    Engine::new(&card, &card, &rules)
}

fn calls(s: &str) -> Vec<Call> {
    s.split_whitespace()
        .map(|c| Call::from_pbn(c).unwrap())
        .collect()
}

const AUCTION: &str = "1H P 1N P 2C P 2D P";

#[test]
fn the_chooser_takes_the_second_club_rule() {
    let e = engine();
    let d = e.bid(
        &Hand::from_pbn("A2.KQJ32.2.AQJ985").unwrap(),
        Direction::North,
        Vulnerability::None,
        ScoringMethod::Matchpoints,
        &calls(AUCTION),
    );
    assert_eq!(d.call.to_pbn(), "3C");
    assert_eq!(d.explanation, "Clubs again");
}

#[test]
fn the_reader_reads_the_same_rule() {
    let e = engine();
    let mut all = calls(AUCTION);
    all.push(Call::from_pbn("3C").unwrap());
    let i = e.interpret(
        Direction::North,
        Vulnerability::None,
        ScoringMethod::Matchpoints,
        &all,
    );
    let step = i.steps.last().unwrap();
    assert_eq!(step.explanation.as_deref(), Some("Clubs again"));
}
