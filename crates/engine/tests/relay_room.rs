//! `relay.room(<call>)` (rule language 10, KK relay E5): after the worst
//! answer partner can give to the next relay, is the call still one the asker
//! can make that is not itself the relay? And that it never changes how a
//! call is read: a reader, who does not see the hand, finds the term unknown.

use std::path::Path;

use bridge_card::Card;
use bridge_types::{Call, Direction, Hand, ScoringMethod, Vulnerability};
use rbb_engine::{Engine, RuleSet};

/// The engine's test scheme, bound to a convention the card vocabulary
/// knows (the module below plays it, on by default).
fn schemes() -> rbb_engine::relay::Schemes {
    let text = include_str!("fixtures/relay/walk.scheme.toml")
        .replace("test/relay", "bidding_conventions/stayman");
    let scheme = rbb_engine::relay::Scheme::from_toml(&text, "walk.scheme.toml").unwrap();
    rbb_engine::relay::Schemes::new(vec![("walk.scheme.toml".into(), scheme)]).unwrap()
}

/// North opens 2D showing exactly 1=4=5=3. South, who holds no honour,
/// would relay with the cheapest call above it (2H) if `relay.room(CALL)`.
fn rules(src: &str) -> (RuleSet, Card) {
    let vocab = rbb_engine::rules_vocabulary(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pack/pack.json"),
    )
    .unwrap();
    let modules = vec![bidspec::compile(src, "room.bid", vocab.registry()).unwrap()];
    let card = Card::new(&vocab);
    let rules = RuleSet {
        manifest: None,
        vocab,
        modules,
        announced: Default::default(),
        alerts: Default::default(),
        tuning: Default::default(),
        convention_names: Default::default(),
        relay: std::sync::Arc::new(schemes()),
        stock_cards: Default::default(),
    };
    (rules, card)
}

fn module(call: &str) -> String {
    module_shaped(call, "S=1,H=4,D=5,C=3")
}

fn module_shaped(call: &str, shape: &str) -> String {
    format!(
        r#"
module room "relay room"
  convention bidding_conventions/stayman default true

when opening
  2D  "exact shape"  shows {shape}

after 2D (P)
  2H  "room"  artificial
      when relay.room({call})
  P   "no room"
"#
    )
}

fn call(s: &str) -> Vec<Call> {
    s.split_whitespace()
        .map(|c| Call::from_pbn(c).unwrap())
        .collect()
}

/// South's call after 2D P, holding no honour.
fn south_with(call_text: &str) -> String {
    south_after(&module(call_text))
}

fn south_after(src: &str) -> String {
    let (rules, card) = rules(src);
    let e = Engine::new(&card, &card, &rules);
    e.bid(
        &Hand::from_pbn("T985.T98.T98.T98").unwrap(),
        Direction::North,
        Vulnerability::None,
        ScoringMethod::Matchpoints,
        &call("2D P"),
    )
    .call
    .to_pbn()
}

#[test]
fn room_is_what_the_worst_answer_leaves() {
    // The control ask would be 2H and the answers the steps above it: 2S is
    // 0-2 controls, and with every honour out he may answer up to 4H. 6S
    // lies above every answer, and no answer is one step under it.
    assert_eq!(south_with("6S"), "2H");
    // 5H lies above 4H too, and the relay after 4H is 4S, not 5H.
    assert_eq!(south_with("5H"), "2H");
    // 4S: the answer 4H makes 4S the relay (the Death Response).
    assert_eq!(south_with("4S"), "Pass");
    // 4H: the answer 4D makes 4H the relay (the Death Response), though
    // the answer 4H itself would be passed.
    assert_eq!(south_with("4H"), "Pass");
    // 3NT: some answers (3S upward) are above it.
    assert_eq!(south_with("3N"), "Pass");
}

/// North opens 3S showing the shape; South holds eleven of the twelve
/// controls, so North's only answer is the first step, 4D after the ask 4C
/// (3NT is skipped).
fn after_3s(shape: &str, call_text: &str) -> String {
    let src = format!(
        r#"
module room "relay room"
  convention bidding_conventions/stayman default true

when opening
  3S  "exact shape"  shows {shape}

after 3S (P)
  4C  "room"  artificial
      when relay.room({call_text})
  P   "no room"
"#
    );
    let (rules, card) = rules(&src);
    let e = Engine::new(&card, &card, &rules);
    e.bid(
        &Hand::from_pbn("AK2.AK32.AK2.A32").unwrap(),
        Direction::North,
        Vulnerability::None,
        ScoringMethod::Matchpoints,
        &call("3S P"),
    )
    .call
    .to_pbn()
}

#[test]
fn the_asker_relay_steps_over_the_tellers_long_suit() {
    // Six hearts shown: 4H is to play for the asker, never the relay, so
    // after the answer 4D the relay is 4S and 4H still stands.
    assert_eq!(after_3s("S=3,H=6,D=2,C=2", "4H"), "4C");
    // With four hearts, the same answer 4D makes 4H the relay.
    assert_eq!(after_3s("S=3,H=4,D=4,C=2", "4H"), "Pass");
}

#[test]
fn a_reader_never_finds_the_rule_impossible() {
    // The asker's own call is read without his hand: the term is unknown,
    // so the rule that made it stays possible whatever the room.
    let (rules, card) = rules(&module("4H"));
    let e = Engine::new(&card, &card, &rules);
    let step = e
        .interpret(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
            &call("2D P 2H"),
        )
        .steps
        .last()
        .and_then(|s| s.explanation.clone());
    assert_eq!(step.as_deref(), Some("room"));
}
