//! `we.place` and `we.worth_ask(<word>)` from rules (rule language 12): one
//! call is the placement, a reader takes nothing from it, and one answer list
//! serves 4NT, Minorwood and Kickback.

use std::path::Path;

use bridge_card::Card;
use bridge_types::{Call, Direction, Hand, ScoringMethod, Vulnerability};
use rbb_engine::relay::{AnswerList, Scheme, Schemes};
use rbb_engine::tuning::TuningSet;
use rbb_engine::{Engine, RuleSet};

const RKC: &str = r#"
schema = 2
ask = "rkc_1430"
[[answer]]
keycards = [1, 4]
[[answer]]
keycards = [0, 3]
[[answer]]
keycards = [2, 5]
queen = false
[[answer]]
keycards = [2, 5]
queen = true
"#;

fn rules(src: &str, relay: bool) -> (RuleSet, Card) {
    let vocab = rbb_engine::rules_vocabulary(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pack/pack.json"),
    )
    .unwrap();
    let modules = vec![bidspec::compile(src, "place.bid", vocab.registry()).unwrap()];
    let problems = rbb_engine::check_terms(&modules);
    assert!(problems.is_empty(), "{problems:?}");
    let mut schemes = Vec::new();
    if relay {
        let text = include_str!("fixtures/relay/walk.scheme.toml")
            .replace("test/relay", "bidding_conventions/stayman");
        schemes.push((
            "walk.scheme.toml".to_string(),
            Scheme::from_toml(&text, "walk.scheme.toml").unwrap(),
        ));
    }
    let lists = vec![(
        "rkc.scheme.toml".to_string(),
        AnswerList::from_toml(RKC, "rkc.scheme.toml").unwrap(),
    )];
    let schemes = Schemes::new(schemes).unwrap().with_lists(lists).unwrap();
    assert!(rbb_engine::relay::check::check(&modules, &schemes, 12).is_empty());
    let card = Card::new(&vocab);
    let rules = RuleSet {
        manifest: None,
        vocab,
        modules,
        announced: Default::default(),
        alerts: Default::default(),
        tuning: Default::default(),
        convention_names: Default::default(),
        stock_cards: Default::default(),
        relay: std::sync::Arc::new(schemes),
    };
    (rules, card)
}

fn calls(s: &str) -> Vec<Call> {
    s.split_whitespace()
        .map(|c| Call::from_pbn(c).unwrap())
        .collect()
}

fn south(e: &Engine, hand: &str, auction: &str) -> String {
    e.bid(
        &Hand::from_pbn(hand).unwrap(),
        Direction::North,
        Vulnerability::None,
        ScoringMethod::IMP,
        &calls(auction),
    )
    .call
    .to_pbn()
}

/// A module that opens `open` showing `shape`, and one placement rule a contract.
fn placing(open: &str, shape: &str) -> String {
    let mut s = format!(
        "module place \"placing\"\n  convention bidding_conventions/stayman default true\n\n\
         when opening\n  {open}  \"exact shape\"  shows {shape}\n\nafter {open} (P)\n"
    );
    for (i, c) in CONTRACTS.iter().enumerate() {
        // The priority tells the rules apart: any that is true wins over those below.
        s += &format!("  {c}  \"to play\"\n      when we.place({c})\n      priority {i}\n");
    }
    s
}

const CONTRACTS: [&str; 20] = [
    "3N", "4H", "4S", "4N", "5C", "5D", "5H", "5S", "5N", "6C", "6D", "6H", "6S", "6N", "7C", "7D",
    "7H", "7S", "7N", "P",
];

/// Of every call that places a contract exactly one is true: the same call wins whichever
/// order the rules stand in.
#[test]
fn one_call_is_the_placement() {
    let shape = "S=5,H=3,D=3,C=2,hcp=11..13";
    let forward = placing("2D", shape);
    let mut reversed = forward.clone();
    for i in 0..20 {
        reversed = reversed.replace(&format!("priority {i}\n"), &format!("prio {}\n", 19 - i));
    }
    let reversed = reversed.replace("prio ", "priority ");
    let (a, card) = rules(&forward, false);
    let (b, _) = rules(&reversed, false);
    let (a, b) = (Engine::new(&card, &card, &a), Engine::new(&card, &card, &b));
    let mut seen = std::collections::HashSet::new();
    for hand in [
        "K74.KQ7.AQ52.K83",
        "K4.AQJ6.KQJ4.A82",
        "K742.AK2.AQ52.A3",
        "4.K742.KQ52.QJ73",
        "AK74.AK7.AQ52.K3",
    ] {
        let x = south(&a, hand, "2D P");
        assert_eq!(x, south(&b, hand, "2D P"), "{hand}");
        assert_ne!(x, "Pass", "{hand}");
        seen.insert(x);
    }
    assert!(seen.len() >= 3, "{seen:?}");
}

/// The length is not exact: unknown, so no placement.
#[test]
fn an_open_shape_has_no_placement() {
    let (r, card) = rules(&placing("2D", "S>=5,hcp=11..13"), false);
    let e = Engine::new(&card, &card, &r);
    assert_eq!(south(&e, "K74.KQ7.AQ52.K83", "2D P"), "Pass");
}

/// A judged placement says nothing to a reader: the call is read by its rule, and South's hand
/// is as open as the same call leaves it in a module that judges nothing.
#[test]
fn a_reader_takes_nothing_from_a_placement() {
    let judged = placing("2D", "S=5,H=3,D=3,C=2,hcp=11..13");
    let known = |src: &str| {
        let (r, card) = rules(src, false);
        let steps = Engine::new(&card, &card, &r)
            .interpret(
                Direction::North,
                Vulnerability::None,
                ScoringMethod::IMP,
                &calls("2D P 4S"),
            )
            .steps;
        assert_eq!(steps[2].explanation.as_deref(), Some("to play"));
        let k = &steps[2].knowledge;
        (k.hcp, k.len)
    };
    let plain: String = judged
        .lines()
        .filter(|l| !l.contains("we.place"))
        .map(|l| format!("{l}\n"))
        .collect();
    assert_eq!(known(&judged), known(&plain));
}

/// North opens 3C on six clubs and 12 to 14; South asks for keycards at `ask` when it pays.
fn asking(ask: &str, trump: &str, open: &str, shows: &str) -> Engine {
    let src = format!(
        "module place \"asking\"\n  convention bidding_conventions/stayman default true\n\n\
         when opening\n  {open}  \"strong\"  shows {shows}\n\nafter {open} (P)\n  \
         {ask}  \"asks\"  artificial\n      when we.worth_ask(rkc_1430, {ask}, {trump})\n  \
         P  \"no\"\n"
    );
    let (r, card) = rules(&src, false);
    Engine::new(&card, &card, &r)
}

/// Clubs: the 1430 answers over 4NT pass five clubs unless he has one or four keycards; from
/// 4C they never do. The same list, the same hands, partner's shape left open.
#[test]
fn one_list_serves_every_ask() {
    let shows = "C>=6,S<=3,H<=3,D<=3,hcp=12..14";
    let asks = |ask: &str, trump: &str, hand: &str, open: &str, shows: &str| {
        let e = asking(ask, trump, open, shows);
        south(&e, hand, &format!("{open} P")) != "Pass"
    };
    // Hands of one or two keycards: five clubs is likely, six wants nearly all of his.
    // Some are worth asking with from 4C and not from 4NT, none the other way about.
    let hands = [
        "KQJ4.KQ5.QJ4.K84",
        "KQJ4.KQ5.KJ4.K84",
        "KQJ4.KQJ.QJ4.Q84",
        "KQJ54.KQJ.4.K842",
        "KQ54.AQ5.QJ4.K84",
    ];
    let asked = hands.map(|h| {
        (
            asks("4C", "C", h, "3C", shows),
            asks("4N", "C", h, "3C", shows),
        )
    });
    assert!(asked.contains(&(true, false)), "{asked:?}");
    assert!(!asked.contains(&(false, true)), "{asked:?}");
    // With every other keycard here, no answer takes anything away.
    let strong = "AK4.A52.AKQ4.QJ8";
    assert!(asks("4C", "C", strong, "3C", shows));
    // Hopeless: no ask.
    assert!(!asks("4C", "C", "QJ74.Q52.QJ4.J84", "3C", shows));
    // Kickback, hearts: 4S.
    let hearts = "H>=6,S<=3,D<=3,C<=3,hcp=12..14";
    assert!(asks("4S", "H", "KQ7.KQ4.A52.KQ84", "3H", hearts));
}

/// The relay's own asks through the same term: the word of `sets relay=`, the call the next step.
#[test]
fn a_relay_ask_is_weighed_by_its_scheme() {
    let src = "module place \"relay\"\n  convention bidding_conventions/stayman default true\n\n\
        when opening\n  2S  \"exact\"  shows S=5,H=3,D=3,C=2,hcp=9..20\n\nafter 2S (P)\n  \
        2N  \"asks\"  artificial\n      when we.worth_ask(ask_count)\n  P  \"no\"\n";
    let (r, card) = rules(src, true);
    let e = Engine::new(&card, &card, &r);
    // A slam in the balance: his controls decide. A flat minimum: they cannot.
    assert_eq!(south(&e, "KQ4.AQ7.AQ52.K83", "2S P"), "2NT");
    assert_eq!(south(&e, "K4.J76.KQ52.QJ83", "2S P"), "Pass");
}

#[test]
fn the_terms_are_checked() {
    let vocab = rbb_engine::rules_vocabulary(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pack/pack.json"),
    )
    .unwrap();
    let schemes = Schemes::default()
        .with_lists(vec![("l".into(), AnswerList::from_toml(RKC, "l").unwrap())])
        .unwrap();
    let problems = |when: &str, language: u32| -> Vec<String> {
        let src = format!("module m \"m\"\n\nwhen !they.bid\n  4N  \"x\"\n      when {when}\n");
        let m = vec![bidspec::compile(&src, "m.bid", vocab.registry()).unwrap()];
        rbb_engine::check_terms_for(&m, language)
            .into_iter()
            .chain(rbb_engine::relay::check::check(&m, &schemes, language))
            .map(|d| d.message)
            .collect()
    };
    for good in [
        "we.place(4N)",
        "we.place(P, !4N, !5N)",
        "we.worth_ask(rkc_1430, 4N, S)",
        "we.worth_ask(rkc_1430, 4S, H, 4N, !5N)",
        "we.worth_ask(6, S, 0)",
    ] {
        assert_eq!(problems(good, 12), Vec::<String>::new(), "{good}");
    }
    for (bad, what) in [
        ("we.place(S)", "is not a call"),
        ("we.place(4S, 4H)", "takes one call"),
        ("we.place(4S, !hcp)", "means something else"),
        ("we.worth_ask(rkc_0314, 4N, S)", "no word of"),
        ("we.worth_ask(rkc_1430, S)", "is not a call"),
    ] {
        let p = problems(bad, 12);
        assert!(p.iter().any(|m| m.contains(what)), "{bad}: {p:?}");
    }
    let p = problems("we.place(4N)", 11);
    assert!(
        p.iter().any(|m| m.contains("needs rule language 12")),
        "{p:?}"
    );
    let p = problems("we.worth_ask(6, S, 0)", 11);
    assert!(p.iter().all(|m| !m.contains("we.worth_ask")), "{p:?}");
}

/// A call chosen through `we.place` carries how close the decision was, read from the layouts the
/// term counted; an ask carries what asking was worth; a call that read neither carries nothing.
#[test]
fn the_decision_records_how_close_it_was() {
    let (r, card) = rules(&placing("2D", "S=5,H=3,D=3,C=2,hcp=11..13"), false);
    let e = Engine::new(&card, &card, &r);
    let bid = |e: &Engine, hand: &str, auction: &str| {
        e.bid(
            &Hand::from_pbn(hand).unwrap(),
            Direction::North,
            Vulnerability::None,
            ScoringMethod::IMP,
            &calls(auction),
        )
    };
    let d = bid(&e, "K74.KQ7.AQ52.K83", "2D P");
    let k = d.closeness.as_ref().expect("a placement records closeness");
    assert_eq!(k.unit, "IMP");
    assert_eq!(k.best, d.call.to_pbn());
    assert!((0.0..=1.0).contains(&k.p_right) && k.grey <= 100 && k.margin >= 0.0);
    assert!(k.ask_worth.is_none() && k.layouts >= 10);
    let j = serde_json::to_value(&d).unwrap();
    assert_eq!(j["closeness"]["best"], k.best.as_str());
    // The opening read no term: nothing recorded, and no key.
    let o = bid(&e, "K74.KQ7.AQ52.K83", "");
    assert!(o.closeness.is_none());
    assert!(serde_json::to_value(&o).unwrap().get("closeness").is_none());
    // An ask records its worth beside the placement now.
    let e = asking("4C", "C", "3C", "C>=6,S<=3,H<=3,D<=3,hcp=12..14");
    let d = bid(&e, "AK4.A52.AKQ4.QJ8", "3C P");
    assert_eq!(d.call.to_pbn(), "4C");
    let w = d.closeness.expect("an ask records closeness").ask_worth;
    assert!(w.is_some_and(|w| w > 0.0), "{w:?}");
}

/// `tuning.slam.place.ask_depth`: the question after the answer is found from the scheme and
/// counts for the ask. At 1, and without the key, it does not.
#[test]
fn a_relay_ask_counts_the_next_question_when_told_to() {
    let src = "module place \"relay\"\n  convention bidding_conventions/stayman default true\n\n\
        when opening\n  2S  \"exact\"  shows S=5,H=3,D=3,C=2,hcp=9..20\n\nafter 2S (P)\n  \
        2N  \"asks\"  artificial\n      when we.worth_ask(ask_count)\n  P  \"no\"\n";
    let from = |hand: &str, depth: Option<i32>, level: i32| {
        let (mut r, card) = rules(src, true);
        if let Some(d) = depth {
            let text = format!(
                "[slam]\n\"place.ask_depth\" = {{ value = {d}, min = 1, max = 4, desc = \"d\" }}\n\
                 \"place.ask_depth_level\" = {{ value = {level}, min = 1, max = 7, desc = \"d\" }}\n"
            );
            r.tuning = std::sync::Arc::new(
                TuningSet::from_sources(Some(("common.toml", &text)), &[], r.vocab.registry())
                    .unwrap(),
            );
        }
        let d = Engine::new(&card, &card, &r).bid(
            &Hand::from_pbn(hand).unwrap(),
            Direction::North,
            Vulnerability::None,
            ScoringMethod::IMP,
            &calls("2S P"),
        );
        (d.call.to_pbn(), d.closeness.and_then(|c| c.ask_worth))
    };
    let worth = |hand: &str, depth: Option<i32>| from(hand, depth, 1);
    let ask = |hand, depth| {
        let (call, worth) = worth(hand, depth);
        assert_eq!(call, "2NT", "{hand} {depth:?}");
        worth.unwrap()
    };
    // His controls alone say little; where they lie settles a grand.
    let h = "Q942.AK7.AKJ52.A";
    let one = ask(h, None);
    assert_eq!(one, ask(h, Some(1)));
    assert!(ask(h, Some(2)) > one + 1.0);
    // Worth asking only for the sake of the next question.
    let h = "AQ654.AT3.K83.K6";
    assert_eq!(worth(h, Some(1)).0, "Pass");
    ask(h, Some(2));
    // `slam.place.ask_depth_level`: only when the best contract now is at that level or higher.
    for h in ["Q942.AK7.AKJ52.A", "KJ74.A2.AK852.A8"] {
        assert_eq!(from(h, Some(2), 7), worth(h, Some(1)));
        assert_eq!(from(h, Some(2), 3), worth(h, Some(2)));
    }
}
