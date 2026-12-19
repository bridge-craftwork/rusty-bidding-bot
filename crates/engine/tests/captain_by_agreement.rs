//! `sets captain=me` (rule language 10, KK relay E4): the asker's relay
//! makes him the captain, so the teller, who limited nothing, sees
//! `we.captain is partner` and the asker `we.captain is me`; and the key
//! moves nothing in how a call is read.

use std::path::Path;

use bridge_card::Card;
use bridge_types::{Call, Direction, Hand, ScoringMethod, Vulnerability};
use rbb_engine::{Engine, RuleSet};

// North opens 1C (no range, so nothing limits him); South answers 1D and
// North asks with 2D. The asker says `captain=me` in the first module and
// not in the second.
fn module(says: bool) -> String {
    let sets = if says { "sets captain=me" } else { "" };
    format!(
        r#"
module cap "captain by agreement"

when opening
  1C  "strong club"  shows hcp >= 16

after 1C (P)
  1D  "negative"  shows hcp <= 8

after 1C (P) 1D (P)
  2D  "ask"  artificial  {sets}

after 1C (P) 1D (P) 2D (P)
  2H  "teller, the asker is the captain"
      when we.captain is partner
  2S  "teller, I am the captain"
      when we.captain is me
  P   "uncertain"

after 1C (P) 1D (P) 2D (P) 2H (P)
  P   "asker, the captain is me"
      when we.captain is me
  3C  "asker, not the captain"
"#
    )
}

fn call(s: &str) -> Vec<Call> {
    s.split_whitespace()
        .map(|c| Call::from_pbn(c).unwrap())
        .collect()
}

fn engine_for(src: &str) -> (RuleSet, Card) {
    let vocab = rbb_engine::rules_vocabulary(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pack/pack.json"),
    )
    .unwrap();
    let modules = vec![bidspec::compile(src, "cap.bid", vocab.registry()).unwrap()];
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

fn bid(src: &str, hand: &str, auction: &str) -> String {
    let (rules, card) = engine_for(src);
    let e = Engine::new(&card, &card, &rules);
    e.bid(
        &Hand::from_pbn(hand).unwrap(),
        Direction::North,
        Vulnerability::None,
        ScoringMethod::Matchpoints,
        &call(auction),
    )
    .call
    .to_pbn()
}

#[test]
fn the_asker_is_the_captain_and_the_teller_sees_it() {
    // The teller (South) after 1C P 1D P 2D P... South acts after 2D P? The
    // auction is North 1C, East P, South 1D, West P, North 2D, East P.
    let t = "T9.T9.T9876.Q987";
    assert_eq!(bid(&module(true), t, "1C P 1D P 2D P"), "2H");
    // Without the key neither has limited: the teller's rules see
    // uncertain, and his "uncertain" rule passes.
    assert_eq!(bid(&module(false), t, "1C P 1D P 2D P"), "Pass");
}

#[test]
fn the_asker_sees_himself_as_the_captain() {
    // North, the asker, after the teller's 2H.
    let a = "AKQJ.AK4.KQ2.A72";
    assert_eq!(bid(&module(true), a, "1C P 1D P 2D P 2H P"), "Pass");
    assert_eq!(bid(&module(false), a, "1C P 1D P 2D P 2H P"), "3C");
}
