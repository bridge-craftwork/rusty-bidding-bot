//! `{known(...)}` in explanation and alert texts (rule language 11) over a
//! relay scheme of the engine's own test fixture: the text says what the
//! call made known, the same to the chooser and to every reader, and a
//! module of a convention with no scheme is refused.

use std::path::Path;

use bidspec::ast::Alert;
use bridge_card::Card;
use bridge_types::{Call, Direction, Hand, ScoringMethod, Vulnerability};
use rbb_engine::relay::{Scheme, Schemes};
use rbb_engine::{Engine, RuleSet};

/// The test scheme, bound to a convention the card vocabulary knows (the
/// module below plays it, on by default).
fn schemes() -> Schemes {
    let text = include_str!("fixtures/relay/walk.scheme.toml")
        .replace("test/relay", "bidding_conventions/stayman");
    let scheme = Scheme::from_toml(&text, "walk.scheme.toml").unwrap();
    Schemes::new(vec![("walk.scheme.toml".into(), scheme)]).unwrap()
}

/// North opens 2D showing 1=4=5=3; South asks for controls with 2H; North
/// answers by steps from 2S, and a denial ask (2NT after 2S) is answered
/// the same way.
const SRC: &str = r#"
module known "known texts"
  convention bidding_conventions/stayman default true

when opening
  2D  "exact shape"  shows S=1,H=4,D=5,C=3

after 2D (P)
  2H  "control ask"  artificial  alert  sets relay=ask_count

after 2D (P) 2H (P) 2S (P)
  2N  "denial ask"  artificial  alert  sets relay=ask_walk

when asked relay, relay.ready, !partner.relay.denial
  step(1)  "KK: {known(relay.controls)} controls"  alert
      shows relay.answer = 1
      artificial
  step(2)  "KK: {known(relay.controls)} controls"  alert
      shows relay.answer = 2
      artificial
  step(3)  "KK: {known(relay.controls)} controls"  alert
      shows relay.answer = 3
      artificial

when asked relay, relay.ready, partner.relay.denial
  step(1)  "denial: {known(honours)}"  alert
      shows relay.answer = 1
      artificial
  step(2)  "denial: {known(honours)}"  alert
      shows relay.answer = 2
      artificial
"#;

fn rules(src: &str, relay: Schemes) -> (RuleSet, Card) {
    let vocab = rbb_engine::rules_vocabulary(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pack/pack.json"),
    )
    .unwrap();
    let modules = vec![bidspec::compile(src, "known.bid", vocab.registry()).unwrap()];
    let card = Card::new(&vocab);
    let rules = RuleSet {
        manifest: None,
        vocab,
        modules,
        announced: Default::default(),
        alerts: Default::default(),
        tuning: Default::default(),
        convention_names: Default::default(),
        relay: std::sync::Arc::new(relay),
        stock_cards: Default::default(),
    };
    (rules, card)
}

fn calls(s: &str) -> Vec<Call> {
    s.split_whitespace()
        .map(|c| Call::from_pbn(c).unwrap())
        .collect()
}

fn alert_text(a: &Option<Alert>) -> Option<String> {
    match a {
        Some(Alert::Alert { text, .. }) => text.clone(),
        Some(Alert::Announce { text }) => Some(text.clone()),
        None => None,
    }
}

/// North's answer to `auction` holding `hand`: the call, the chooser's
/// explanation and alert text, and what a reader makes of the same call.
fn north(hand: &str, auction: &str) -> (String, String, Option<String>, String, Option<String>) {
    let (rules, card) = rules(SRC, schemes());
    let e = Engine::new(&card, &card, &rules);
    let d = e.bid(
        &Hand::from_pbn(hand).unwrap(),
        Direction::North,
        Vulnerability::None,
        ScoringMethod::Matchpoints,
        &calls(auction),
    );
    let mut all = calls(auction);
    all.push(d.call.clone());
    let read = e
        .interpret(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
            &all,
        )
        .steps
        .pop()
        .unwrap();
    (
        d.call.to_pbn(),
        d.explanation,
        alert_text(&d.alert),
        read.explanation.unwrap_or_default(),
        alert_text(&read.alert),
    )
}

#[test]
fn a_control_answer_says_the_controls_it_made_known() {
    // Ace and two kings (the king of clubs counts, three clubs): 4 controls, step 3.
    let (call, said, alert, read, read_alert) = north("A.KQ32.J5432.K42", "2D P 2H P");
    assert_eq!(call, "3C");
    assert_eq!(said, "KK: 4 controls");
    // The rule's `alert` flag carries no text of its own; the explanation is the words.
    assert_eq!(alert, None);
    // The reader's words are the chooser's.
    assert_eq!(read, said);
    assert_eq!(read_alert, alert);
    // No control: the lump of 0-2.
    let (call, said, ..) = north("T9.QJ32.J5432.982", "2D P 2H P");
    assert_eq!(call, "2S");
    assert_eq!(said, "KK: 0-2 controls");
}

#[test]
fn a_denial_answer_says_the_honours_it_made_known() {
    // 4 controls shown, then the first denial ask (2NT after 2S is not the
    // path here: ask after the 3C answer instead, the walk stage).
    let src = SRC.replace(
        "after 2D (P) 2H (P) 2S (P)\n  2N",
        "after 2D (P) 2H (P) 3C (P)\n  3D",
    );
    let (rules, card) = rules(&src, schemes());
    let e = Engine::new(&card, &card, &rules);
    let d = e.bid(
        &Hand::from_pbn("A.KQ32.J5432.K42").unwrap(),
        Direction::North,
        Vulnerability::None,
        ScoringMethod::Matchpoints,
        &calls("2D P 2H P 3C P 3D P"),
    );
    // Neither the ace nor the king of diamonds, with four controls placed
    // elsewhere: the first item (one of the two diamond honours) fails, so
    // the diamond ace and king are both held or both out.
    assert_eq!(d.call.to_pbn(), "3H");
    assert_eq!(d.explanation, "denial: ♦AK or none");
    // A listing, which has no call, keeps the placeholder.
    assert!(d
        .candidates
        .iter()
        .any(|c| c.explanation.contains("{known(honours)}")));
}

#[test]
fn a_module_of_a_convention_with_no_scheme_is_refused() {
    // From language 11, `relay.` terms and `sets relay=` need the module's
    // convention to have a scheme.
    let (rules, _) = rules(SRC, Schemes::default());
    let diags = rbb_engine::relay::check::check(&rules.modules, &rules.relay, 11);
    assert!(
        diags
            .iter()
            .any(|d| d.message.contains("needs a relay scheme")),
        "{diags:?}"
    );
    // A language-10 pack is not asked.
    assert!(rbb_engine::relay::check::check(&rules.modules, &rules.relay, 10).is_empty());
    // And a word the scheme does not have is refused.
    let (rules, _) = rules_with_word("ask_nothing");
    let diags = rbb_engine::relay::check::check(&rules.modules, &rules.relay, 11);
    assert!(
        diags.iter().any(|d| d.message.contains("no relay word")),
        "{diags:?}"
    );
}

fn rules_with_word(word: &str) -> (RuleSet, Card) {
    rules(
        &SRC.replace("sets relay=ask_count", &format!("sets relay={word}")),
        schemes(),
    )
}

#[test]
fn an_expression_placeholder_needs_language_11() {
    let (rs, _) = rules(SRC, schemes());
    assert!(rbb_engine::check_terms_for(&rs.modules, 11).is_empty());
    let old = rbb_engine::check_terms_for(&rs.modules, 10);
    assert!(
        old.iter()
            .any(|d| d.message.contains("needs rule language 11")),
        "{old:?}"
    );
    // A name known() cannot read as a number is refused.
    let (bad, _) = rules(
        &SRC.replace("{known(relay.controls)}", "{known(balanced)}"),
        schemes(),
    );
    let diags = rbb_engine::check_terms_for(&bad.modules, 11);
    assert!(
        diags.iter().any(|d| d.message.contains("number")),
        "{diags:?}"
    );
    let (bad, _) = rules(
        &SRC.replace("{known(relay.controls)}", "{known(nonesuch)}"),
        schemes(),
    );
    assert!(!rbb_engine::check_terms_for(&bad.modules, 11).is_empty());
}
