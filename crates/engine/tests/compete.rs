//! `we.compete` in the engine (docs/phase-b/we-compete.md): identity
//! without a scope, shadow mode, the enforced answer, the reading of a
//! pass and the forcing pass. The pack's own rules with one module added.

use std::path::Path;

use bridge_card::bbsa;
use bridge_types::{Call, Direction, Hand, ScoringMethod, Vulnerability};
use rbb_engine::{Decision, Engine, RuleSet};

fn rules(extra: Option<&str>) -> RuleSet {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut rules = rbb_engine::load_rules(&root.join("pack/pack.json")).unwrap();
    if let Some(src) = extra {
        let m = bidspec::compile(src, "compete-test.bid", rules.vocab.registry()).unwrap();
        rules.modules.push(m);
    }
    rules
}

fn engine(extra: Option<&str>) -> Engine {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rules = rules(extra);
    let text = std::fs::read_to_string(root.join("cards/bbsa/21GF-DEFAULT.bbsa")).unwrap();
    let (card, _) = bbsa::import(&rules.vocab, &text, None).unwrap();
    Engine::new(&card, &card, &rules)
}

fn calls(s: &str) -> Vec<Call> {
    s.split_whitespace()
        .map(|c| Call::from_pbn(c).unwrap())
        .collect()
}

const SCOPE: &str = "module compete-test \"t\"
  needs base

compete balancing when they.bid, !game_reached, partner.last=P, rho.last=P, !lho.last=P, !asked
";

const ENFORCED: &str = "module compete-test \"t\"
  needs base

compete balancing enforce when they.bid, !game_reached, partner.last=P, rho.last=P, !lho.last=P, !asked
";

/// §7.1: North deals, `1♥ (1♠) 2♥ (2♠) P (P)`, South to call.
const AUCTION: &str = "1H 1S 2H 2S P P";
const SOUTH: &str = "82.K964.Q853.Q42";

fn south(e: &Engine, vul: Vulnerability) -> Decision {
    e.bid(
        &Hand::from_pbn(SOUTH).unwrap(),
        Direction::North,
        vul,
        ScoringMethod::IMP,
        &calls(AUCTION),
    )
}

#[test]
fn no_scope_no_trace_and_shadow_changes_nothing() {
    let plain = engine(None);
    let shadow = engine(Some(SCOPE));
    for vul in [Vulnerability::NorthSouth, Vulnerability::None] {
        let a = south(&plain, vul);
        let b = south(&shadow, vul);
        assert!(a.compete.is_none());
        assert_eq!(a.call, b.call);
        assert_eq!(a.explanation, b.explanation);
        let c = b.compete.expect("the scope holds");
        assert_eq!(c.scope, "balancing");
        assert!(!c.enforced);
        let ev = c.eval.unwrap();
        assert_eq!(ev.answer, rbb_engine::compete::Answer::Act);
        assert_eq!((ev.inputs.f, ev.inputs.t), (9, 17));
    }
    // Vulnerable: today's pass ("No further bid"), and the answer differs.
    let b = south(&shadow, Vulnerability::NorthSouth);
    assert_eq!(b.call, Call::Pass);
    assert_eq!(b.compete.unwrap().differs, Some("act, passed"));
    // The reading of the pass is today's in shadow mode.
    let all = calls(&format!("{AUCTION} P"));
    let ia = plain.interpret(
        Direction::North,
        Vulnerability::None,
        ScoringMethod::IMP,
        &all,
    );
    let ib = shadow.interpret(
        Direction::North,
        Vulnerability::None,
        ScoringMethod::IMP,
        &all,
    );
    let (sa, sb) = (ia.steps.last().unwrap(), ib.steps.last().unwrap());
    assert!(sb.compete.is_none());
    assert_eq!(sa.knowledge.constraints, sb.knowledge.constraints);
}

/// Act with no call that admits the hand: the pass stands with its rule.
#[test]
fn enforced_act_never_misdescribes() {
    let e = engine(Some(ENFORCED));
    let d = south(&e, Vulnerability::NorthSouth);
    assert_eq!(d.call, Call::Pass);
    assert!(d.rule.is_some(), "the pass keeps its rule");
    let c = d.compete.unwrap();
    assert!(c.enforced);
    assert_eq!(
        c.fallback.as_deref(),
        Some("act; no call admits the hand: pass")
    );
    // Not vulnerable the Law's 3♥ admits the hand, as today.
    let d = south(&e, Vulnerability::None);
    assert_eq!(d.call, Call::from_pbn("3H").unwrap());
}

/// An enforced pass denies the act hands a call would have carried
/// (§4.1); the reading stays sound for the hand that passed.
#[test]
fn an_enforced_pass_denies_the_act_hands() {
    let e = engine(Some(ENFORCED));
    let all = calls(&format!("{AUCTION} P"));
    let i = e.interpret(
        Direction::North,
        Vulnerability::None,
        ScoringMethod::IMP,
        &all,
    );
    let step = i.steps.last().unwrap();
    assert!(step.compete.is_some(), "{:?}", step.warnings);
    assert!(step.warnings.is_empty(), "{:?}", step.warnings);
    // South's real hand bids 3♥ here; a hand that passes (a heart fewer,
    // the same strength) is still allowed by the reading.
    let passer = Hand::from_pbn("832.K96.Q853.Q42").unwrap();
    let d = e.bid(
        &passer,
        Direction::North,
        Vulnerability::None,
        ScoringMethod::IMP,
        &calls(AUCTION),
    );
    assert_eq!(d.call, Call::Pass);
    let k = &step.knowledge;
    let f = rbb_engine::Facts::new(&passer);
    assert!(k.hcp.lo <= f.hcp && f.hcp <= k.hcp.hi);
    for s in 0..4 {
        assert!(
            k.len[s].lo <= f.len[s] && f.len[s] <= k.len[s].hi,
            "{s}: {:?}",
            k.len
        );
    }
}

#[test]
fn pass_forcing_is_public() {
    let e = engine(None);
    let at = |auction: &str, vul| {
        let i = e.interpret(Direction::North, vul, ScoringMethod::IMP, &calls(auction));
        let seat = i.position.next_caller();
        rbb_engine::compete::pass_forcing(&i.position, seat, 21)
    };
    // §7.2: their sacrifice over our game.
    assert!(at("1S 2H 3H P 4S 5H", Vulnerability::NorthSouth));
    // Pass-out seat: my pass ends the auction.
    assert!(!at("1S 2H 3H P 4S 5H P P", Vulnerability::NorthSouth));
    // A part-score fight at the two level.
    assert!(!at("1H 1S 2H 2S", Vulnerability::None));
    // A game force they bid over (2/1).
    assert!(at("1S P 2H P 3H 4D", Vulnerability::None));
}

const FORCING_PASS: &str = "module forcing-pass-test \"t\"
  needs base

when pass_forcing
  P  \"Forcing pass: double or bid on\"  priority 50  sets forcing=round
";

/// A forcing pass survives a game force where my pass is forcing; the
/// pass rule that sets no force is still removed.
#[test]
fn a_forcing_pass_survives_a_game_force() {
    let auction = calls("1S P 2H P 3H 4D");
    let hand = Hand::from_pbn("AKJ32.KQ5.4.K832").unwrap();
    let plain = engine(None).bid(
        &hand,
        Direction::North,
        Vulnerability::None,
        ScoringMethod::IMP,
        &auction,
    );
    assert_ne!(plain.call, Call::Pass, "a game force: no pass today");
    let e = engine(Some(FORCING_PASS));
    let d = e.bid(
        &hand,
        Direction::North,
        Vulnerability::None,
        ScoringMethod::IMP,
        &auction,
    );
    assert_eq!(d.call, Call::Pass, "{d:?}");
    assert_eq!(d.explanation, "Forcing pass: double or bid on");
    // Partner must call over it.
    let mut all = auction.clone();
    all.extend(calls("P P"));
    let i = e.interpret(
        Direction::North,
        Vulnerability::None,
        ScoringMethod::IMP,
        &all,
    );
    assert!(i.position.must_bid(i.position.next_caller()));
}

#[test]
fn bid_check_refuses_a_forcing_pass_elsewhere() {
    let r = rules(None);
    let bad = "module fp \"t\"\n  needs base\n\nwhen they.bid\n  P  \"x\"  sets forcing=round\n";
    let m = bidspec::compile(bad, "fp.bid", r.vocab.registry()).unwrap();
    let d = rbb_engine::check_sets(std::slice::from_ref(&m));
    assert!(
        d.iter().any(|d| d.message.contains("pass_forcing")),
        "{d:?}"
    );
    let m = bidspec::compile(FORCING_PASS, "fp.bid", r.vocab.registry()).unwrap();
    assert!(rbb_engine::check_sets(std::slice::from_ref(&m)).is_empty());
}
