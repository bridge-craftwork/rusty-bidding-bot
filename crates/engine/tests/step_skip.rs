//! `step(n skip ...)` (rule language 5): the n-th cheapest legal bid, not
//! counting the reserved calls and strains. A plain `step(n)` counts them
//! all.

use std::path::Path;

use bridge_card::Card;
use bridge_types::{Call, Direction, Hand, ScoringMethod, Vulnerability};
use rbb_engine::{Engine, RuleSet};

// After 1N (P) 4C (P) the legal bids run 4D 4H 4S 4N 5C 5D 5H 5S 5N 6C ...
const ANSWERS: &str = r#"
module answers "Step answers"

after 1N (P) 4C (P)
  step(1)  "first step"  artificial  shows hcp = 15
  step(1 skip 4D)  "first step, 4D reserved"  artificial  shows hcp = 16
  step(3 skip N 4S)  "third step, no notrump, no 4S"  artificial  shows hcp = 17
  step(2 skip 4H 4S 5C)  "second step past three reserved bids"  artificial  shows hcp = 18
"#;

fn rules() -> (RuleSet, Card) {
    let vocab = rbb_engine::rules_vocabulary(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pack/pack.json"),
    )
    .unwrap();
    let modules = vec![bidspec::compile(ANSWERS, "answers.bid", vocab.registry()).unwrap()];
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
    (rules, card)
}

fn calls(s: &str) -> Vec<Call> {
    s.split_whitespace()
        .map(|c| Call::from_pbn(c).unwrap())
        .collect()
}

/// North's answer: North dealt and opened 1N, South asked with 4C.
fn answer(hand: &str) -> String {
    let (rules, card) = rules();
    let e = Engine::new(&card, &card, &rules);
    let d = e.bid(
        &Hand::from_pbn(hand).unwrap(),
        Direction::North,
        Vulnerability::None,
        ScoringMethod::Matchpoints,
        &calls("1N P 4C P"),
    );
    d.call.to_pbn()
}

#[test]
fn a_plain_step_counts_every_bid() {
    // 15 HCP: the cheapest bid after 4C.
    assert_eq!(answer("AKQ2.KQ3.J32.432"), "4D");
}

#[test]
fn a_reserved_call_is_not_counted() {
    // 16 HCP: step(1 skip 4D) is the next one.
    assert_eq!(answer("AKQ2.KQ3.Q32.432"), "4H");
}

#[test]
fn a_reserved_strain_and_call_are_not_counted() {
    // 17 HCP: 4D 4H (4S and every notrump skipped) 5C is the third.
    assert_eq!(answer("AKQ2.KQ3.QJ2.432"), "5C");
}

#[test]
fn several_reserved_calls() {
    // 18 HCP: 4D, (4H), (4S), 4N, (5C), 5D: the first two bids not
    // reserved are 4D and 4N.
    assert_eq!(answer("AKQ2.KQ3.KJ2.432"), "4NT");
}

#[test]
fn the_rules_are_read_back() {
    let (rules, card) = rules();
    let e = Engine::new(&card, &card, &rules);
    let read = |a: &str| {
        e.interpret(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
            &calls(a),
        )
        .steps
        .last()
        .and_then(|s| s.explanation.clone())
    };
    assert_eq!(read("1N P 4C P 4D").as_deref(), Some("first step"));
    assert_eq!(
        read("1N P 4C P 4H").as_deref(),
        Some("first step, 4D reserved")
    );
    assert_eq!(
        read("1N P 4C P 5C").as_deref(),
        Some("third step, no notrump, no 4S")
    );
}

#[test]
fn language_5_is_needed() {
    let vocab = rbb_engine::rules_vocabulary(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pack/pack.json"),
    )
    .unwrap();
    let src = [("answers.bid", ANSWERS)];
    let sources = || src.iter().map(|(a, b)| (*a, *b));
    let err = rbb_engine::compile_modules_with(&vocab, &Default::default(), 4, sources())
        .expect_err("language 4 does not read `skip`");
    assert!(err[0].message.contains("rule language 5"), "{err:?}");
    assert!(rbb_engine::compile_modules_with(&vocab, &Default::default(), 5, sources()).is_ok());
}

/// The same answers as a pack's `.test` file, run the way `rbb bid test`
/// runs them (tests/fixtures/step).
#[test]
fn the_fixture_cases_pass() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join("tests/fixtures/step");
    // The fixture's rules bring no stock cards: the pack's are the built-in ones.
    let pack = rbb_engine::load_rules(&root.join("../../pack/pack.json")).unwrap();
    let outcomes = rbb_engine::cases::run(&[dir.join("answers.test")], &dir, None, &|name| {
        pack.stock_cards.get(name).cloned()
    })
    .unwrap();
    assert_eq!(outcomes.len(), 4);
    for o in &outcomes {
        assert!(o.passed, "{}", o.report());
    }
}

// `long6` (rule language 10): the bids at game and above in every suit
// partner has shown six or more of. The openers here only give North a long
// suit; South's relay steps over a game bid in it (KK Relay, Ch. 14,
// pp. 225-229).
const LONG6: &str = r#"
module long6 "long6 skip"

when opening
  4D  "hearts"  shows H>=6
  4C  "spades"  shows S>=6
  5C  "diamonds"  shows D>=6
  4N  "no long suit"  shows hcp >= 0

after 4D (P)
  step(1 skip long6)  "relay"  artificial
after 4C (P)
  step(1 skip long6)  "relay"  artificial
after 5C (P)
  step(1 skip long6)  "relay"  artificial
after 4N (P)
  step(1 skip long6)  "relay"  artificial
"#;

fn long6_relay(auction: &str) -> String {
    let vocab = rbb_engine::rules_vocabulary(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pack/pack.json"),
    )
    .unwrap();
    let modules = vec![bidspec::compile(LONG6, "long6.bid", vocab.registry()).unwrap()];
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
    let e = Engine::new(&card, &card, &rules);
    e.bid(
        &Hand::from_pbn("AKQ2.KQ3.J32.432").unwrap(),
        Direction::North,
        Vulnerability::None,
        ScoringMethod::Matchpoints,
        &calls(auction),
    )
    .call
    .to_pbn()
}

#[test]
fn long6_steps_over_game_in_the_partners_long_suit() {
    // 4D shows hearts 6+: 4H is to play, so the relay is 4S.
    assert_eq!(long6_relay("4D P"), "4S");
    // 4C shows spades 6+: the next step 4D is not a game bid, nothing is skipped.
    assert_eq!(long6_relay("4C P"), "4D");
    // 5C shows diamonds 6+: 5D is game in a minor, so the relay is 5H.
    assert_eq!(long6_relay("5C P"), "5H");
    // No suit shown: nothing is skipped.
    assert_eq!(long6_relay("4N P"), "5C");
}
