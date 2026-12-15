//! Alerts by regulator (`Engine::with_regulator`, the pack's
//! `alerts.toml`): where an entry is written for the call, its kind for
//! the regulator is what the table is told; elsewhere the rule's flag. The
//! bidding never depends on it.

use std::path::Path;
use std::sync::OnceLock;

use bidspec::ast::Alert;
use bridge_card::Card;
use bridge_types::{Call, Deal, Direction, ScoringMethod, Vulnerability};
use rbb_engine::{Engine, Regulator, RuleSet};

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rules() -> &'static RuleSet {
    static RULES: OnceLock<RuleSet> = OnceLock::new();
    RULES.get_or_init(|| rbb_engine::load_rules(&root().join("pack/pack.json")).unwrap())
}

/// SAYC, with Stayman marked forcing (the pack's Stayman entries named that
/// treatment until bridge-common-conventions#136; now any Stayman).
fn card() -> Card {
    let mut c = plain_card();
    c.apply_change("bidding_conventions/stayman:forcing=true")
        .unwrap();
    c
}

fn plain_card() -> Card {
    sayc_in(rules())
}

/// SAYC in `rules`' vocabulary (a rule set made for a test has its own).
fn sayc_in(rules: &RuleSet) -> Card {
    let text = std::fs::read_to_string(root().join("cards/json/SAYC.json")).unwrap();
    Card::from_json(&rules.vocab, &text).unwrap().0
}

fn calls(s: &str) -> Vec<Call> {
    s.split_whitespace()
        .map(|c| Call::from_pbn(c).unwrap())
        .collect()
}

/// The alert of the last call of `auction`, as `regulator`'s table hears it.
fn alert(regulator: Option<Regulator>, dealer: Direction, auction: &str) -> Option<Alert> {
    let c = card();
    let mut e = Engine::new(&c, &c, rules());
    if let Some(r) = regulator {
        e = e.with_regulator(r);
    }
    let interp = e.interpret(
        dealer,
        Vulnerability::None,
        ScoringMethod::IMP,
        &calls(auction),
    );
    interp.steps.last().unwrap().alert.clone()
}

fn kind(a: &Option<Alert>) -> &'static str {
    match a {
        None => "none",
        Some(Alert::Alert { delayed: true, .. }) => "delayed",
        Some(Alert::Alert { .. }) => "alert",
        Some(Alert::Announce { .. }) => "announce",
    }
}

#[test]
fn the_snapshot_brings_its_alerts() {
    assert!(!rules().alerts.is_empty());
    assert_eq!(
        Engine::new(&card(), &card(), rules()).regulator(),
        Regulator::Acbl
    );
}

#[test]
fn stayman_is_exempt_announced_or_alerted_by_regulator() {
    let n = Direction::North;
    // The ACBL exempts Stayman; the EBU announces it; the WBF alerts it.
    assert_eq!(kind(&alert(None, n, "1NT Pass 2C")), "none");
    assert_eq!(
        kind(&alert(Some(Regulator::Acbl), n, "1NT Pass 2C")),
        "none"
    );
    assert_eq!(
        kind(&alert(Some(Regulator::Ebu), n, "1NT Pass 2C")),
        "announce"
    );
    assert_eq!(
        kind(&alert(Some(Regulator::Wbf), n, "1NT Pass 2C")),
        "alert"
    );
    // Passes before the opening do not matter.
    assert_eq!(
        kind(&alert(Some(Regulator::Wbf), n, "Pass Pass 1NT Pass 2C")),
        "alert"
    );
    assert_eq!(
        kind(&alert(Some(Regulator::Acbl), n, "Pass 1NT Pass 2C")),
        "none"
    );
}

/// The Stayman entries name the convention (bridge-common-conventions#136,
/// Rick 2026-11-20), so they apply to a card that plays Stayman without
/// marking it forcing: exempt at an ACBL table.
#[test]
fn stayman_entries_apply_to_any_stayman() {
    let c = plain_card();
    let e = Engine::new(&c, &c, rules()).with_regulator(Regulator::Acbl);
    let steps = e
        .interpret(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::IMP,
            &calls("1NT Pass 2C"),
        )
        .steps;
    assert_eq!(kind(&steps[2].alert), "none");
}

#[test]
fn transfers_are_announced_with_the_rules_text() {
    let a = alert(Some(Regulator::Acbl), Direction::North, "1NT Pass 2D");
    let Some(Alert::Announce { text }) = &a else {
        panic!("{a:?}")
    };
    assert!(!text.is_empty());
    assert_eq!(
        kind(&alert(
            Some(Regulator::Wbf),
            Direction::North,
            "1NT Pass 2D"
        )),
        "alert"
    );
}

#[test]
fn an_auction_no_entry_names_keeps_the_rules_flag() {
    // After their double no entry is written for 2♣: the rule's flag.
    let c = card();
    let flags = Engine::new(&c, &c, rules());
    let interp = flags.interpret(
        Direction::North,
        Vulnerability::None,
        ScoringMethod::IMP,
        &calls("1NT X 2C"),
    );
    let rule_flag = interp.steps.last().unwrap().alert.clone();
    for r in Regulator::ALL {
        assert_eq!(
            alert(Some(r), Direction::North, "1NT X 2C"),
            rule_flag,
            "{r}"
        );
    }
}

#[test]
fn the_bidding_does_not_depend_on_the_regulator() {
    let deals = [
        "N:AK52.KJ7.Q94.K83 QJ3.T98.KJ5.QJ92 T984.AQ52.A62.A4 76.643.T873.T765",
        "N:KQ7.AJ5.KQ84.Q93 J632.K874.95.J52 A984.Q932.AJ7.A4 T5.T6.T632.KT876",
        "N:A2.KQJ84.A93.K82 KJT9.62.QJ85.QT6 Q854.A975.K4.A73 763.T3.T762.J954",
    ];
    let c = card();
    let auctions: Vec<Vec<Vec<String>>> = Regulator::ALL
        .iter()
        .map(|&r| {
            let e = Engine::new(&c, &c, rules()).with_regulator(r);
            deals
                .iter()
                .map(|d| {
                    let deal = Deal::from_pbn(d).unwrap();
                    let hands = Direction::ALL.map(|s| deal.hand(s).clone());
                    e.bid_deal(
                        &hands,
                        Direction::North,
                        Vulnerability::None,
                        ScoringMethod::IMP,
                        &[],
                        40,
                    )
                    .unwrap()
                    .calls
                    .iter()
                    .map(|c| c.step.call.to_pbn())
                    .collect()
                })
                .collect()
        })
        .collect();
    assert_eq!(auctions[0], auctions[1]);
    assert_eq!(auctions[0], auctions[2]);
}

/// A pack whose Jacoby entry words the announcement: `text` aligned with
/// the call's alternatives, `ebu_text` for one regulator only. A pack
/// without `text` (the snapshot above) announces the rule's own text.
#[test]
fn an_entry_can_word_the_announcement_per_call() {
    let text = std::fs::read_to_string(root().join("pack/pack.json")).unwrap();
    let mut doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    let entry = doc["alerts"]["alert"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|e| e["call"] == "2♦/2♥" && e["after"] == "1NT")
        .unwrap();
    entry["acbl_text"] = "Hearts/Spades".into();
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    let file = dir.join("alert-text-pack.json");
    std::fs::write(&file, doc.to_string()).unwrap();
    let rules = rbb_engine::load_rules(&file).unwrap();
    let mut c = sayc_in(&rules);
    c.apply_change("bidding_conventions/stayman:forcing=true")
        .unwrap();
    let say = |r: Regulator, auction: &str| {
        let e = Engine::new(&c, &c, &rules).with_regulator(r);
        let i = e.interpret(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::IMP,
            &calls(auction),
        );
        match i.steps.last().unwrap().alert.clone() {
            Some(Alert::Announce { text }) => text,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(say(Regulator::Acbl, "1NT Pass 2D"), "Hearts");
    assert_eq!(say(Regulator::Acbl, "1NT Pass 2H"), "Spades");
    // Other regulators keep the rule's text.
    let old = alert(Some(Regulator::Ebu), Direction::North, "1NT Pass 2D");
    assert_eq!(
        say(Regulator::Ebu, "1NT Pass 2D"),
        match old {
            Some(Alert::Announce { text }) => text,
            _ => unreachable!(),
        }
    );
}

/// Minor-suit transfers over 1NT: `only` selects an entry by the card's
/// style, so the ACBL announces the four-way and 2♠/3♣ structures ("Clubs",
/// "Diamonds") while the relay style stays the rule's alert; the EBU and
/// WBF keep the rule's alert in every style.
#[test]
fn only_selects_an_entry_by_a_style_value() {
    let text = std::fs::read_to_string(root().join("pack/pack.json")).unwrap();
    let mut doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    let f = "bidding_conventions/minor_suit_transfers";
    let entries = [
        ("2♠/2NT", ["four_way", "four_way_reversed"].as_slice()),
        ("2♠/3♣", ["two_s_three_c"].as_slice()),
        ("2NT/3♣", ["two_nt_three_c"].as_slice()),
    ];
    for (call, styles) in entries {
        doc["alerts"]["alert"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "fields": [format!("{f}:over_1nt")],
                "call": call, "after": "1NT", "by": "responder",
                "rule": "alert", "acbl": "announce", "acbl_text": "Clubs/Diamonds",
                "only": { format!("{f}:style"): styles },
            }));
    }
    let file = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("alert-only-pack.json");
    std::fs::write(&file, doc.to_string()).unwrap();
    let rules = rbb_engine::load_rules(&file).unwrap();
    let say = |style: &str, r: Regulator, auction: &str| {
        let mut c = sayc_in(&rules);
        c.apply_change(&format!("{f}:style={style}")).unwrap();
        let e = Engine::new(&c, &c, &rules).with_regulator(r);
        let i = e.interpret(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::IMP,
            &calls(auction),
        );
        match i.steps.last().unwrap().alert.clone() {
            Some(Alert::Announce { text }) => format!("announce {text}"),
            Some(Alert::Alert { .. }) => "alert".to_string(),
            None => "none".to_string(),
        }
    };
    let acbl = Regulator::Acbl;
    assert_eq!(say("four_way", acbl, "1NT Pass 2S"), "announce Clubs");
    assert_eq!(say("four_way", acbl, "1NT Pass 2NT"), "announce Diamonds");
    assert_eq!(say("two_s_three_c", acbl, "1NT Pass 2S"), "announce Clubs");
    assert_eq!(
        say("two_s_three_c", acbl, "1NT Pass 3C"),
        "announce Diamonds"
    );
    assert_eq!(
        say("two_nt_three_c", acbl, "1NT Pass 2NT"),
        "announce Clubs"
    );
    assert_eq!(
        say("two_nt_three_c", acbl, "1NT Pass 3C"),
        "announce Diamonds"
    );
    // The relay style is not a plain transfer: the rule's alert stands.
    assert_eq!(say("relay", acbl, "1NT Pass 2S"), "alert");
    // Other regulators: the rule's alert in every style.
    for r in [Regulator::Ebu, Regulator::Wbf] {
        assert_eq!(say("four_way", r, "1NT Pass 2S"), "alert");
        assert_eq!(say("two_s_three_c", r, "1NT Pass 3C"), "alert");
    }
}
