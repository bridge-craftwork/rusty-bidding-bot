//! Reading the opponents' announced meanings (`Engine::interpret_with`,
//! `bid_with`): a known convention name switches their card's field on, a
//! text on a call no rule reads shows what it says, partner's text is
//! never read, and the engine's caches keep the two readings apart. Our
//! own announcements (`Step::announcement`) read back as what they say.

use std::path::Path;
use std::sync::OnceLock;

use bridge_card::Card;
use bridge_types::{Call, Direction, Hand, ScoringMethod, Vulnerability};
use rbb_engine::{meanings, AnnouncedNames, Engine, Forcing, HeardRead, Meanings, RuleSet};

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A few entries in the pack's form (announced-names.toml): the compiled-in
/// snapshot predates the table.
const TABLE: &str = r#"
[[name]]
names = ["Cappelletti", "Hamilton"]
set = ["defence_to_1nt.strong=competitive_bidding/cappelletti", "defence_to_1nt.weak=competitive_bidding/cappelletti"]

[[name]]
names = ["Michaels", "Michaels cue bid"]
call = "2M"
after = "(1M) | (1M) P (P)"
set = ["competitive_bidding/michaels", "competitive_bidding/michaels:over_major"]

[[name]]
names = ["Multi"]
set = ["bidding_conventions/multi_2d", "opening.2d=bidding_conventions/multi_2d"]

[[name]]
names = ["Bogus"]
set = ["no_such/field"]

[[name]]
names = ["Drury", "Reverse Drury"]
set = ["bidding_conventions/drury", "bidding_conventions/drury:reverse"]

[[name]]
names = ["Original Drury", "Standard Drury"]
set = ["bidding_conventions/drury", "bidding_conventions/drury:reverse=false"]
"#;

fn rules() -> &'static RuleSet {
    static RULES: OnceLock<RuleSet> = OnceLock::new();
    RULES.get_or_init(|| {
        rbb_engine::load_rules(&root().join("pack/pack.json"))
            .unwrap()
            .with_announced_names(AnnouncedNames::from_toml(TABLE).unwrap())
    })
}

fn card(name: &str) -> Card {
    let text = rules().stock_cards.get(name).unwrap().json.clone().unwrap();
    Card::from_json(&rules().vocab, &text).unwrap().0
}

/// North-South play the Brill card, East-West Natural (no Cappelletti, no
/// Michaels), as an opponent whose card we do not know is read.
fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| Engine::new(&card("Brill"), &card("Natural"), rules()))
}

fn calls(s: &str) -> Vec<Call> {
    s.split_whitespace()
        .map(|c| Call::from_pbn(c).unwrap())
        .collect()
}

fn texts(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn heard_by_south(v: &[&str]) -> Meanings {
    Meanings::heard_by(Direction::South, texts(v))
}

const NV: Vulnerability = Vulnerability::None;
const IMP: ScoringMethod = ScoringMethod::IMP;

#[test]
fn a_known_name_switches_their_card() {
    let a = calls("1NT 2D");
    let plain = engine().interpret(Direction::North, NV, IMP, &a);
    let m = heard_by_south(&["", "Cappelletti: both majors"]);
    let read = engine().interpret_with(Direction::North, NV, IMP, &a, &m);
    let (p, r) = (&plain.steps[1], &read.steps[1]);
    assert_ne!(
        p.rule.as_ref().map(|r| r.module.as_str()),
        Some("cappelletti")
    );
    assert_eq!(
        r.rule.as_ref().map(|r| r.module.as_str()),
        Some("cappelletti")
    );
    let h = r.heard.as_ref().unwrap();
    assert_eq!(h.name.as_deref(), Some("Cappelletti"));
    assert!(h.sets[0].starts_with("defence_to_1nt.strong="));
    // Both majors: four or more in each.
    assert!(
        r.knowledge.len[2].lo >= 4 && r.knowledge.len[3].lo >= 4,
        "{:?}",
        r.knowledge
    );
    // And South answers it as Cappelletti: no natural 2H over it.
    let hand = Hand::from_pbn("KJT98.82.Q65.T98").unwrap();
    let d0 = engine().bid(&hand, Direction::North, NV, IMP, &a);
    let d1 = engine().bid_with(&hand, Direction::North, NV, IMP, &a, &m.texts);
    assert_eq!(d0.call, Call::from_pbn("2S").unwrap());
    assert_ne!(d1.call, d0.call);
}

#[test]
fn a_context_picks_the_meaning() {
    // "Michaels" applies to 2M over 1M only.
    let a = calls("1H 2H");
    let m = heard_by_south(&["", "Michaels: spades and a minor"]);
    let r = engine().interpret_with(Direction::North, NV, IMP, &a, &m);
    let h = r.steps[1].heard.as_ref().unwrap();
    assert_eq!(h.name.as_deref(), Some("Michaels"));
    assert_eq!(
        r.steps[1].rule.as_ref().map(|r| r.module.as_str()),
        Some("two-suited-overcalls")
    );
    let a = calls("1C 2C");
    let r = engine().interpret_with(Direction::North, NV, IMP, &a, &m);
    assert_eq!(r.steps[1].heard.as_ref().unwrap().name, None);
}

#[test]
fn an_unread_call_shows_what_its_text_says() {
    let a = calls("1H 2H");
    let plain = engine().interpret(Direction::North, NV, IMP, &a);
    assert!(
        plain.steps[1].rule.is_none(),
        "2H is unread on the Natural card"
    );
    let m = heard_by_south(&["", "5+ spades and a 5+ minor, 8-15 HCP, artificial"]);
    let r = engine().interpret_with(Direction::North, NV, IMP, &a, &m);
    let s = &r.steps[1];
    assert!(s.rule.is_none());
    assert_eq!(s.knowledge.len[3].lo, 5);
    assert_eq!((s.knowledge.hcp.lo, s.knowledge.hcp.hi), (8, 15));
    assert!(s.artificial && r.position.artificial[1]);
    let h = s.heard.as_ref().unwrap();
    assert_eq!(h.shows, texts(&["hcp=8..15", "S>=5"]));
    assert_eq!(
        s.announcement,
        "5+ spades and a 5+ minor, 8-15 HCP, artificial"
    );
    // South's rules see it: a limit raise or better is a cue bid now.
    let hand = Hand::from_pbn("A5.K82.Q6532.T98").unwrap();
    let d0 = engine().bid(&hand, Direction::North, NV, IMP, &a);
    let d1 = engine().bid_with(&hand, Direction::North, NV, IMP, &a, &m.texts);
    assert_ne!(d0.call, d1.call, "{} / {}", d0.explanation, d1.explanation);
}

#[test]
fn a_text_that_says_nothing_changes_nothing() {
    let a = calls("1H 2H");
    let plain = engine().interpret(Direction::North, NV, IMP, &a);
    let m = heard_by_south(&["", "see our card"]);
    let r = engine().interpret_with(Direction::North, NV, IMP, &a, &m);
    assert_eq!(r.position.knowledge, plain.position.knowledge);
    assert_eq!(r.position.heard, "");
    assert!(r.steps[1].heard.as_ref().unwrap().shows.is_empty());
}

#[test]
fn partner_is_never_heard() {
    // North's own announcement reaches South only as partner's: ignored.
    let a = calls("1H 2H");
    let hand = Hand::from_pbn("A5.K82.Q6532.T98").unwrap();
    let d = engine().bid_with(
        &hand,
        Direction::East,
        NV,
        IMP,
        &calls("P 1H 2H"),
        &texts(&["", "Michaels: spades and a minor", ""]),
    );
    // Dealer East: E P, S 1H, W 2H; North to call, West is an opponent.
    assert!(d.auction.steps[2].heard.is_none());
    assert!(
        d.auction.steps[1].heard.is_none(),
        "South is North's partner"
    );
    let _ = a;
}

#[test]
fn caches_keep_the_readings_apart() {
    // The same calls read with and without a text: each answer is what a
    // fresh engine gives, whichever came first.
    let a = calls("1H 2H");
    let hand = Hand::from_pbn("J4.A97.KQ8.QJ862").unwrap();
    let m = texts(&["", "5+ spades and a 5+ minor, artificial"]);
    let fresh = || Engine::new(&card("Brill"), &card("Natural"), rules());
    let e = fresh();
    let with_first = e.bid_with(&hand, Direction::North, NV, IMP, &a, &m);
    let without_after = e.bid(&hand, Direction::North, NV, IMP, &a);
    let e = fresh();
    let without_first = e.bid(&hand, Direction::North, NV, IMP, &a);
    let with_after = e.bid_with(&hand, Direction::North, NV, IMP, &a, &m);
    assert_eq!(with_first.call, with_after.call);
    assert_eq!(without_first.call, without_after.call);
    let descr = |d: &rbb_engine::Decision| {
        d.candidates
            .iter()
            .map(|c| (c.call.to_string(), (c.descriptiveness * 1e6) as i64))
            .collect::<Vec<_>>()
    };
    assert_eq!(descr(&with_first), descr(&with_after));
    assert_eq!(descr(&without_first), descr(&without_after));
}

#[test]
fn a_field_the_card_lacks_is_a_warning() {
    let a = calls("2D");
    let m = Meanings::heard_by(Direction::South, texts(&["Bogus 2D"]));
    let r = engine().interpret_with(Direction::East, NV, IMP, &a, &m);
    assert!(
        r.steps[0]
            .warnings
            .iter()
            .any(|w| w.contains("no_such/field")),
        "{:?}",
        r.steps[0].warnings
    );
    assert!(!rules().announced.check(&rules().vocab).is_empty());
}

#[test]
fn a_snapshot_without_the_table_reads_no_names() {
    let text = std::fs::read_to_string(root().join("pack/pack.json")).unwrap();
    let names = rbb_engine::snapshot_announced_names(&text).unwrap();
    // The compiled-in snapshot may or may not carry it yet; either loads.
    let _ = names.len();
    let mut doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    doc.as_object_mut().unwrap().remove(meanings::SNAPSHOT_KEY);
    let rules = rbb_engine::compile_snapshot(&doc.to_string(), "pack.json").unwrap();
    assert!(rules.announced.is_empty());
    // And one that has it loads it.
    let table: toml::Value = toml::from_str(TABLE).unwrap();
    doc[meanings::SNAPSHOT_KEY] = serde_json::to_value(table).unwrap();
    let rules = rbb_engine::compile_snapshot(&doc.to_string(), "pack.json").unwrap();
    assert_eq!(rules.announced.len(), 6);
}

/// Our own announcements, for people and for Brill (`Audience`), read
/// back by the parser, recover what they state: every HCP range and suit length read holds the caller's known
/// range (the text states only bounds the call narrowed).
#[test]
fn our_announcements_read_back() {
    let e = Engine::new(&card("Brill"), &card("Brill"), rules());
    let auctions = [
        "1S",
        "1H",
        "1C",
        "1D",
        "1NT",
        "2NT",
        "2C",
        "2D",
        "2H",
        "3S",
        "1S P 2S",
        "1S P 3S",
        "1S P 2NT",
        "1S P 4D",
        "1H P 1S",
        "1H P 1NT",
        "1C P 1H P 1S",
        "1C P 1H P 1NT",
        "1C P 1D P 1H P 2D",
        "1D P 1S P 2S",
        "1NT P 2C",
        "1NT P 2C P 2H",
        "1NT P 2C P 2D",
        "1NT P 2D",
        "1NT P 2D P 2H",
        "1NT P 2H",
        "1NT P 3NT",
        "2C P 2D P 2H",
        "1H 1S",
        "1H 2C",
        "1H X",
        "1H 1S 2H",
        "1H 1S X",
        "1D 1H 1S",
        "1C 1NT",
        "1NT 2D",
        "1NT 2C",
        "1NT X",
        "1H 2H",
        "1S 2NT",
        "2S X",
        "1S P 2C P 2D",
        "1H P 2H P 3H",
    ];
    let mut read = 0;
    for a in auctions {
        let calls = calls(a);
        let i = e.interpret(Direction::North, NV, IMP, &calls);
        for (s, audience) in i
            .steps
            .iter()
            .flat_map(|s| rbb_engine::explain::Audience::ALL.map(|a| (s, a)))
        {
            let text = s.announcement_for(audience);
            if text.is_empty() {
                continue;
            }
            let p = meanings::parse(&text, Some(&s.call));
            let k = &s.knowledge;
            let ctx = format!(
                "{a} ({audience:?}): {} {text:?} -> {p:?}; known {k:?}",
                s.call
            );
            if let Some(r) = p.hcp {
                assert!(r.lo <= k.hcp.lo && k.hcp.hi <= r.hi, "HCP: {ctx}");
                read += 1;
            } else if text.contains(" HCP") {
                panic!("HCP stated but not read: {ctx}");
            }
            for suit in 0..4 {
                if let Some(r) = p.len[suit] {
                    let l = k.len[suit];
                    assert!(r.lo <= l.lo && l.hi <= r.hi, "suit {suit}: {ctx}");
                    read += 1;
                }
            }
            if p.balanced == Some(true) {
                assert_ne!(k.balanced, rbb_engine::Tri::False, "balanced: {ctx}");
            }
            if s.artificial {
                assert!(p.artificial || !text.contains("artificial"), "{ctx}");
            }
        }
    }
    assert!(read > 30, "only {read} bounds read back");
}

// Rick's rulings of 2026-11-20 on reading their texts.

#[test]
fn a_name_reads_their_earlier_calls_too() {
    // Cappelletti named on advancer's 2D only: overcaller's 2C before it
    // is read by our Cappelletti module as well.
    let a = calls("1NT 2C P 2D");
    let plain = engine().interpret(Direction::North, NV, IMP, &a);
    let m = heard_by_south(&["", "", "", "Cappelletti: relay"]);
    let read = engine().interpret_with(Direction::North, NV, IMP, &a, &m);
    let module = |s: &rbb_engine::Step| s.rule.as_ref().map(|r| r.module.clone());
    assert_ne!(module(&plain.steps[1]).as_deref(), Some("cappelletti"));
    assert_eq!(module(&read.steps[1]).as_deref(), Some("cappelletti"));
    assert!(read.steps[1].heard.is_none(), "nothing was said on 2C");
}

#[test]
fn a_text_narrows_the_rules_reading() {
    // East opens 1H on the Natural card: a rule reads it. "11-15 points"
    // (plain points are HCP) narrows its range.
    let a = calls("1H");
    let plain = engine().interpret(Direction::East, NV, IMP, &a);
    let k0 = &plain.steps[0].knowledge;
    assert!(plain.steps[0].rule.is_some());
    assert!(k0.hcp.hi > 15, "{k0:?}");
    let m = heard_by_south(&["5+ hearts, 11-15 points"]);
    let read = engine().interpret_with(Direction::East, NV, IMP, &a, &m);
    let s = &read.steps[0];
    assert_eq!(s.rule, plain.steps[0].rule, "the rule still reads it");
    let h = s.heard.as_ref().unwrap();
    assert_eq!(h.read, HeardRead::Narrowed);
    assert_eq!(h.shows, texts(&["hcp=11..15"]), "5+ hearts adds nothing");
    assert_eq!(
        (s.knowledge.hcp.lo, s.knowledge.hcp.hi),
        (k0.hcp.lo.max(11), 15)
    );
    assert_eq!(s.knowledge.len, k0.len);
    assert_ne!(read.position.heard, "", "the caches tell it apart");
}

#[test]
fn a_text_that_agrees_changes_nothing() {
    let a = calls("1H");
    let plain = engine().interpret(Direction::East, NV, IMP, &a);
    let m = heard_by_south(&["5+ hearts"]);
    let read = engine().interpret_with(Direction::East, NV, IMP, &a, &m);
    assert_eq!(
        read.steps[0].heard.as_ref().unwrap().read,
        HeardRead::Agrees
    );
    assert_eq!(read.position.knowledge, plain.position.knowledge);
    assert_eq!(read.position.heard, "");
}

#[test]
fn a_text_that_contradicts_the_rule_replaces_it() {
    // 1H is five or more hearts by our rule; a text of two to three hearts
    // and 12-14 HCP describes another agreement (item 13): East shows what
    // the text says, as if no rule had read the call.
    let a = calls("1H");
    let plain = engine().interpret(Direction::East, NV, IMP, &a);
    let m = heard_by_south(&["2-3 hearts, 12-14 HCP"]);
    let read = engine().interpret_with(Direction::East, NV, IMP, &a, &m);
    let s = &read.steps[0];
    assert_eq!(s.rule, plain.steps[0].rule, "the rule is still named");
    let h = s.heard.as_ref().unwrap();
    assert_eq!(h.read, HeardRead::Replaced);
    assert_eq!(h.shows, texts(&["hcp=12..14", "H=2..3"]));
    let k = &s.knowledge;
    assert_eq!((k.hcp.lo, k.hcp.hi), (12, 14));
    assert_eq!((k.len[2].lo, k.len[2].hi), (2, 3));
    assert_ne!(read.position.heard, "", "the caches tell it apart");
    assert!(
        s.warnings
            .iter()
            .any(|w| w.contains("replaces our reading")),
        "{:?}",
        s.warnings
    );
}

#[test]
fn a_text_that_contradicts_what_was_shown_before_wins_that_part() {
    // East's 2H rebid after 1H: a text of two to three hearts contradicts
    // the rule and East's own opening (five or more hearts). The newer
    // text wins that part (the opponents' own words about this call, and
    // right for the hand on most such calls in the 2026 Brill Cup); what
    // the text says of other things, and what East showed of them, both
    // stand.
    let a = calls("1H Pass 1S Pass 2H");
    let plain = engine().interpret(Direction::East, NV, IMP, &a);
    let m = heard_by_south(&["", "", "", "", "2-3 hearts, 12-14 HCP"]);
    let read = engine().interpret_with(Direction::East, NV, IMP, &a, &m);
    let s = &read.steps[4];
    let h = s.heard.as_ref().unwrap();
    assert_eq!(h.read, HeardRead::Replaced);
    assert_eq!(h.shows, texts(&["hcp=12..14", "H=2..3"]));
    let k = &s.knowledge;
    assert_eq!((k.hcp.lo, k.hcp.hi), (12, 14));
    assert_eq!((k.len[2].lo, k.len[2].hi), (2, 3));
    // The opening's other shows are kept: its HCP floor stands inside the
    // text's range, and the spade count is only as wide as the deck allows
    // once the five-heart floor is gone (derived, so not equal to before).
    assert!(k.len[3].hi <= 13);
    assert!(read.steps[0].knowledge.hcp.lo >= 10);
    assert_ne!(read.position.knowledge, plain.position.knowledge);
    assert!(
        s.warnings.iter().any(|w| w.contains("overrides")),
        "{:?}",
        s.warnings
    );
}

#[test]
fn a_text_none_of_whose_parts_can_be_read_is_ignored() {
    // A text that says nothing readable leaves the rule's reading.
    let a = calls("1H Pass 1S Pass 2H");
    let plain = engine().interpret(Direction::East, NV, IMP, &a);
    let m = heard_by_south(&["", "", "", "", "see our card"]);
    let read = engine().interpret_with(Direction::East, NV, IMP, &a, &m);
    assert_eq!(read.position.knowledge, plain.position.knowledge);
}

#[test]
fn a_text_that_leaves_out_the_main_promise_replaces_it() {
    // North opens 1C (the Brill card), East doubles, South jumps to 2H,
    // heard by West. Our rule reads the jump as a weak jump shift in
    // hearts; the text describes a club raise that never names hearts:
    // their agreement is another one, so the hearts go (item 13).
    let a = calls("1C X 2H");
    let plain = engine().interpret(Direction::North, NV, IMP, &a);
    let k0 = &plain.steps[2].knowledge;
    assert!(plain.steps[2].rule.is_some());
    assert!(
        k0.len[2].lo >= 6,
        "the weak jump shift promises hearts: {k0:?}"
    );
    let m = Meanings::heard_by(
        Direction::West,
        texts(&["", "", "Raise: 4+ clubs, 5-10 HCP"]),
    );
    let read = engine().interpret_with(Direction::North, NV, IMP, &a, &m);
    let s = &read.steps[2];
    let h = s.heard.as_ref().unwrap();
    assert_eq!(h.read, HeardRead::Replaced, "{:?}", s.warnings);
    assert_eq!(s.knowledge.len[2].lo, 0, "no hearts promised");
    assert_eq!(s.knowledge.len[0].lo, 4);
    assert_eq!((s.knowledge.hcp.lo, s.knowledge.hcp.hi), (5, 10));
    assert!(!s.artificial);
}

#[test]
fn a_point_past_the_rules_range_narrows_it() {
    // A top one HCP above ours is the same agreement counted differently
    // (one-point differences wait for double dummy): it does not replace.
    let a = calls("1H");
    let plain = engine().interpret(Direction::East, NV, IMP, &a);
    let k0 = &plain.steps[0].knowledge;
    let text = format!("5+ hearts, {}-{} HCP", k0.hcp.lo, k0.hcp.hi + 1);
    let m = heard_by_south(&[text.as_str()]);
    let read = engine().interpret_with(Direction::East, NV, IMP, &a, &m);
    let h = read.steps[0].heard.as_ref().unwrap();
    assert_ne!(h.read, HeardRead::Replaced, "{:?}", read.steps[0].warnings);
    assert_eq!(read.position.knowledge, plain.position.knowledge);
}

#[test]
fn a_text_below_the_rules_floor_replaces_it() {
    // 1H shows five hearts by our rule; "4+ hearts" is a lower floor:
    // they open four-card majors, and their range stands.
    let a = calls("1H");
    let m = heard_by_south(&["4+ hearts, 11-21 HCP"]);
    let read = engine().interpret_with(Direction::East, NV, IMP, &a, &m);
    let s = &read.steps[0];
    assert_eq!(s.heard.as_ref().unwrap().read, HeardRead::Replaced);
    assert_eq!(s.knowledge.len[2].lo, 4);
}

#[test]
fn an_unread_call_with_a_text_counts_as_read() {
    // 1H 2H is unread on the Natural card; a text that says what it shows
    // makes it read (`unread` false), one that says nothing does not.
    let a = calls("1H 2H");
    let plain = engine().interpret(Direction::North, NV, IMP, &a);
    assert!(plain.position.unread(Direction::East));
    let m = heard_by_south(&["", "5+ spades and a 5+ minor, 8-15 HCP"]);
    let read = engine().interpret_with(Direction::North, NV, IMP, &a, &m);
    assert!(!read.position.unread(Direction::East));
    assert_eq!(
        read.steps[1].heard.as_ref().unwrap().read,
        HeardRead::Unread
    );
    let m = heard_by_south(&["", "artificial"]);
    let read = engine().interpret_with(Direction::North, NV, IMP, &a, &m);
    assert!(
        read.position.unread(Direction::East),
        "a flag shows nothing"
    );
    let m = heard_by_south(&["", "see our card"]);
    let read = engine().interpret_with(Direction::North, NV, IMP, &a, &m);
    assert!(read.position.unread(Direction::East));
}

#[test]
fn last_artificial_follows_our_reading() {
    // The Brill card (North-South) reads its own calls. Stayman and the
    // transfer are artificial, the answer and the completion natural, a
    // keycard answer artificial.
    let e = engine();
    let at = |a: &str, d: Direction| {
        e.interpret(Direction::North, NV, IMP, &calls(a))
            .position
            .last_artificial(d)
    };
    assert!(at("1NT Pass 2C", Direction::South), "Stayman");
    assert!(!at("1NT Pass 2C Pass 2H", Direction::North), "its answer");
    assert!(at("1NT Pass 2D", Direction::South), "a transfer");
    assert!(
        !at("1NT Pass 2D Pass 2H", Direction::North),
        "its completion"
    );
    assert!(!at("1NT Pass 2D Pass 2H Pass", Direction::East), "a pass");
    assert!(!at("1S Pass 4S", Direction::South), "a natural game");
    assert!(at("1S Pass 3S Pass 4NT", Direction::North), "a keycard ask");
    assert!(
        at("1S Pass 3S Pass 4NT Pass 5D", Direction::South),
        "a keycard answer"
    );
}

#[test]
fn an_artificial_text_marks_a_natural_reading() {
    // East's 1H, a rule reads it as natural; "5+ hearts" agrees and
    // leaves it natural, "5+ hearts, artificial" keeps the reading but
    // marks the call artificial (BEN's "Cue bid ...; Artificial" over a
    // call our rule reads as natural), and the caches tell it apart.
    let a = calls("1H");
    let plain = engine().interpret_with(
        Direction::East,
        NV,
        IMP,
        &a,
        &heard_by_south(&["5+ hearts"]),
    );
    assert!(!plain.position.last_artificial(Direction::East));
    let read = engine().interpret_with(
        Direction::East,
        NV,
        IMP,
        &a,
        &heard_by_south(&["5+ hearts, artificial"]),
    );
    let s = &read.steps[0];
    assert_eq!(s.rule, plain.steps[0].rule, "the rule still reads it");
    assert_eq!(read.position.knowledge, plain.position.knowledge);
    assert!(read.position.last_artificial(Direction::East));
    assert!(!read
        .position
        .named(Direction::East, bridge_types::Strain::NoTrump));
    assert!(
        read.position
            .named(Direction::East, bridge_types::Strain::Hearts),
        "`named` keeps the rule's reading"
    );
    assert!(s.heard.as_ref().unwrap().artificial);
    assert_ne!(read.position.heard, plain.position.heard);
}

#[test]
fn drury_is_reverse_unless_original() {
    // Dealer East: E P, S P, W 1H, N P, E 2C (Drury); North and South hear.
    let a = calls("P P 1H P 2C P 2D");
    let with = |t: &str| {
        let m = heard_by_south(&["", "", "", "", t, "", ""]);
        engine().interpret_with(Direction::East, NV, IMP, &a, &m)
    };
    let plain = with("Drury");
    let h = plain.steps[4].heard.as_ref().unwrap();
    assert_eq!(h.name.as_deref(), Some("Drury"));
    assert!(
        h.sets
            .iter()
            .any(|s| s == "bidding_conventions/drury:reverse=true"),
        "{h:?}"
    );
    let original = with("Original Drury");
    let h = original.steps[4].heard.as_ref().unwrap();
    assert!(
        h.sets
            .iter()
            .any(|s| s == "bidding_conventions/drury:reverse=false"),
        "{h:?}"
    );
    let module = |s: &rbb_engine::Step| s.rule.as_ref().map(|r| r.module.clone());
    assert_eq!(module(&plain.steps[4]).as_deref(), Some("drury"));
    assert_eq!(module(&original.steps[4]).as_deref(), Some("drury"));
    // Opener's 2D: a full opening in Reverse Drury, a light one in the
    // original.
    let (r, o) = (
        &plain.steps[6].knowledge.hcp,
        &original.steps[6].knowledge.hcp,
    );
    assert!(r.lo > o.lo || r.hi > o.hi, "reverse {r:?} original {o:?}");
}

/// East-West play the Brill card, whose runner transfers over a doubled
/// 1NT overcall: how a runout is read depends on what was announced.
#[test]
fn an_unannounced_runout_is_natural() {
    let e = Engine::new(&card("Natural"), &card("Brill"), rules());
    let a = calls("1C 1NT X 2H");
    let plain = e.interpret(Direction::North, NV, IMP, &a);
    assert!(plain.steps[3].artificial, "{:?}", plain.steps[3]);
    // Texts given, nothing said for the runout: it was not alerted.
    let none = heard_by_south(&["", "", "", ""]);
    let read = e.interpret_with(Direction::North, NV, IMP, &a, &none);
    assert!(!read.steps[3].artificial, "{:?}", read.steps[3]);
    assert!(read.steps[3].alert.is_none());
    // Announced as a transfer: read as our rules read it.
    let said = heard_by_south(&["", "", "", "Transfer to spades"]);
    let read = e.interpret_with(Direction::North, NV, IMP, &a, &said);
    assert!(read.steps[3].artificial, "{:?}", read.steps[3]);
    // No texts at all (nothing was supplied): unchanged.
    let nothing = e.interpret_with(
        Direction::North,
        NV,
        IMP,
        &a,
        &Meanings::heard_by(Direction::South, vec![]),
    );
    assert!(nothing.steps[3].artificial);
    // Another suit bid is not a runout: read as before.
    let b = calls("1C 2D");
    let r = e.interpret_with(Direction::North, NV, IMP, &b, &heard_by_south(&["", ""]));
    let p = e.interpret(Direction::North, NV, IMP, &b);
    assert_eq!(r.steps[1].artificial, p.steps[1].artificial);
}

#[test]
fn a_text_silent_on_flags_replaces_only_the_ranges() {
    // Brill daily 2026-12-18, board 7: East's strong 2C, announced with an
    // expression whose hull is 16+ HCP (our rule: 19+). The text replaces
    // the range, but it says nothing about natural, artificial or forcing,
    // so 2C stays artificial and forcing (Rick, 2026-12-23).
    let a = calls("P P P 2C");
    let plain = engine().interpret(Direction::South, NV, IMP, &a);
    let m = heard_by_south(&[
        "",
        "",
        "",
        "Strong - 18+ HCP and 6+ !C and aces >= 2 or losers <= 1 and 16+ HCP or 22+ HCP and losers <= 5",
    ]);
    let read = engine().interpret_with(Direction::South, NV, IMP, &a, &m);
    let s = &read.steps[3];
    let h = s.heard.as_ref().unwrap();
    assert_eq!(h.read, HeardRead::Replaced, "{:?}", s.warnings);
    assert_eq!(s.knowledge.hcp.lo, 16, "the text's floor");
    assert!(plain.steps[3].artificial);
    assert!(s.artificial, "our rule's flag stays");
    let ew = |r: &rbb_engine::Interpretation| {
        r.position.sides[rbb_engine::side(Direction::East)].forcing
    };
    assert_eq!(ew(&read), ew(&plain), "forcing stays");
    assert_ne!(ew(&read), Forcing::None);
}

#[test]
fn a_text_that_says_natural_still_wins_the_flags() {
    let a = calls("P P P 2C");
    let m = heard_by_south(&["", "", "", "Natural, 6+ clubs, 5-9 HCP"]);
    let read = engine().interpret_with(Direction::South, NV, IMP, &a, &m);
    assert!(!read.steps[3].artificial);
}
