//! `reading.ask_top_slices` (rule language 6; docs/JUDGMENT-LAYER.md §4,
//! "Asks and top slices"): an artificial forcing call with no strength top
//! of its own does not take the denials that only cap it.

use std::path::{Path, PathBuf};

use bridge_card::Card;
use bridge_types::{Call, Direction, Hand, ScoringMethod, Vulnerability};
use rbb_engine::tuning::TuningChoice;
use rbb_engine::{Engine, RuleSet, SeatKnowledge};

const FIELDS: &str = r#"
[general]
"style" = { kind = "enum", label = "Style", options = ["standard", "bba", "gib"], default = "standard" }
"#;

const COMMON: &str = r#"
[reading]
"ask_top_slices" = { value = "deny", options = ["deny", "skip"], kind = "switch", desc = "forcing asks and top slices" }
"#;

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write(dir: &Path, rel: &str, text: &str) {
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn load(tag: &str, rules: &str) -> (Dir, RuleSet) {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("rbb-ask-{tag}-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    write(
        &dir,
        "conventions.toml",
        &format!(
            "name = \"demo\"\nlanguage = {}\n",
            rbb_engine::LANGUAGE_VERSION
        ),
    );
    write(&dir, "card/fields.toml", FIELDS);
    write(&dir, "card/bbsa-map.toml", "");
    write(&dir, "tuning/common.toml", COMMON);
    write(&dir, "demo.bid", rules);
    let rules = rbb_engine::load_rules(&dir).unwrap_or_else(|e| panic!("{e:?}"));
    (Dir(dir), rules)
}

fn engine(rules: &RuleSet, key: Option<&str>) -> Engine {
    let card = Card::new(&rules.vocab);
    let choice = |_: usize| {
        let mut c = TuningChoice::default();
        if let Some(v) = key {
            assert!(c.take(&format!("tuning.reading.ask_top_slices={v}")));
        }
        c
    };
    Engine::new_tuned(&card, &card, rules, &[choice(0), choice(1)]).unwrap()
}

fn calls(s: &str) -> Vec<Call> {
    s.split_whitespace()
        .map(|c| Call::from_pbn(c).unwrap())
        .collect()
}

/// What South is known to hold after `1N P 2C`.
fn south(e: &Engine) -> SeatKnowledge {
    let i = e.interpret(
        Direction::North,
        Vulnerability::None,
        ScoringMethod::IMP,
        &calls("1N P 2C"),
    );
    i.steps[2].knowledge.clone()
}

/// Does South's reading hold a denial (a `!(` entry in what it showed)?
fn denials(k: &SeatKnowledge) -> usize {
    k.shown.iter().filter(|s| s.starts_with("!(")).count()
}

fn ask(extra: &str, ask_shows: &str, rule: &str) -> String {
    format!(
        "module ask \"Ask\"\n\nafter 1N (P)\n  2C  \"Ask\"  shows {ask_shows}\n{extra}\n  {rule}\n"
    )
}

const ARTIFICIAL_F1: &str = "      artificial\n      sets forcing=round";

fn arms(rules: &str) -> (SeatKnowledge, SeatKnowledge, SeatKnowledge) {
    let (_d, r) = load("arms", rules);
    (
        south(&engine(&r, None)),
        south(&engine(&r, Some("deny"))),
        south(&engine(&r, Some("skip"))),
    )
}

#[test]
fn a_top_slice_under_an_artificial_forcing_ask_is_skipped() {
    let rules = ask(
        ARTIFICIAL_F1,
        "H>=5, points>=8",
        "3C  \"Strong\"  shows H>=5, hcp>=15",
    );
    let (none, deny, skip) = arms(&rules);
    assert_eq!(deny.hcp.hi, 14, "denied: would have bid 3C with 15+");
    assert_eq!(none.hcp.hi, 14);
    assert!(skip.hcp.hi >= 37, "skipped: no top, {}", skip.hcp);
    assert_eq!(denials(&skip), 0);
    assert_eq!(denials(&deny), 1);
}

#[test]
fn a_band_is_still_denied() {
    let rules = ask(
        ARTIFICIAL_F1,
        "H>=5, points>=8",
        "3C  \"Invite\"  shows H>=5, hcp=15..17",
    );
    let (_, deny, skip) = arms(&rules);
    assert_eq!(denials(&deny), 1);
    assert_eq!(denials(&skip), 1, "a rule with a top of its own is a band");
}

#[test]
fn a_shape_rule_with_the_same_floor_is_still_denied() {
    let rules = ask(
        ARTIFICIAL_F1,
        "points>=13",
        "3D  \"Diamond game\"  shows D>=4, points>=13",
    );
    let (_, deny, skip) = arms(&rules);
    assert_eq!(denials(&deny), 1);
    assert_eq!(denials(&skip), 1, "the denied rule needs no more strength");
}

#[test]
fn an_artificial_call_that_forces_nothing_keeps_every_denial() {
    let rules = ask(
        "      artificial",
        "H>=5, points>=8",
        "3C  \"Strong\"  shows H>=5, hcp>=15",
    );
    let (_, deny, skip) = arms(&rules);
    assert_eq!(skip.hcp.hi, 14);
    assert_eq!(skip.shown, deny.shown);
}

#[test]
fn a_natural_forcing_call_keeps_every_denial() {
    let rules = ask(
        "      sets forcing=round",
        "H>=5, points>=8",
        "3C  \"Strong\"  shows H>=5, hcp>=15",
    );
    let (_, deny, skip) = arms(&rules);
    assert_eq!(skip.hcp.hi, 14);
    assert_eq!(skip.shown, deny.shown);
}

#[test]
fn an_ask_with_a_top_of_its_own_keeps_every_denial() {
    let rules = ask(
        ARTIFICIAL_F1,
        "H>=5, hcp=8..12",
        "3C  \"Strong\"  shows H>=5, hcp>=15",
    );
    let (_, deny, skip) = arms(&rules);
    assert_eq!(skip.shown, deny.shown);
}

#[test]
fn the_default_and_deny_read_alike() {
    for rules in [
        ask(
            ARTIFICIAL_F1,
            "H>=5, points>=8",
            "3C  \"Strong\"  shows H>=5, hcp>=15",
        ),
        ask(
            ARTIFICIAL_F1,
            "points>=13",
            "3D  \"Diamond game\"  shows D>=4, points>=13",
        ),
    ] {
        let (none, deny, _) = arms(&rules);
        assert_eq!(none.shown, deny.shown);
        assert_eq!(
            serde_json::to_string(&none).unwrap(),
            serde_json::to_string(&deny).unwrap()
        );
    }
}

/// Soundness: skipping only removes constraints. On random hands, the
/// skip arm's reading holds whatever the deny arm's does, and every hand
/// that bids the ask is inside the skip arm's reading.
#[test]
fn skipping_never_excludes_a_hand_that_bids_the_ask() {
    let rules = ask(
        ARTIFICIAL_F1,
        "H>=5, points>=8",
        "3C  \"Strong\"  shows H>=5, hcp>=15\n  3D  \"Band\"  shows H>=5, hcp=12..14\n  4NT  \"Quant\"  shows balanced, hcp>=17",
    );
    let (_d, r) = load("prop", &rules);
    let (deny, skip) = (engine(&r, Some("deny")), engine(&r, Some("skip")));
    let (kd, ks) = (south(&deny), south(&skip));
    assert!(ks.hcp.lo <= kd.hcp.lo && ks.hcp.hi >= kd.hcp.hi);
    for i in 0..4 {
        assert!(ks.len[i].lo <= kd.len[i].lo && ks.len[i].hi >= kd.len[i].hi);
    }
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut bid_ask = 0;
    for _ in 0..4000 {
        let hand = random_hand(&mut seed);
        let h = Hand::from_pbn(&hand).unwrap();
        let d = skip.bid(
            &h,
            Direction::North,
            Vulnerability::None,
            ScoringMethod::IMP,
            &calls("1N P"),
        );
        if d.call.to_pbn() != "2C" {
            continue;
        }
        bid_ask += 1;
        let hcp: i32 = hand
            .chars()
            .map(|c| match c {
                'A' => 4,
                'K' => 3,
                'Q' => 2,
                'J' => 1,
                _ => 0,
            })
            .sum();
        let hearts = hand.split('.').nth(1).unwrap().len() as i32;
        assert!((ks.hcp.lo..=ks.hcp.hi).contains(&hcp), "{hand}");
        assert!((ks.len[2].lo..=ks.len[2].hi).contains(&hearts), "{hand}");
    }
    assert!(bid_ask > 50, "only {bid_ask} hands bid the ask");
}

fn random_hand(seed: &mut u64) -> String {
    let mut deck: Vec<usize> = (0..52).collect();
    for i in (1..52).rev() {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        deck.swap(i, (*seed % (i as u64 + 1)) as usize);
    }
    let mut suits = [String::new(), String::new(), String::new(), String::new()];
    let mut cards: Vec<usize> = deck[..13].to_vec();
    cards.sort();
    for c in cards.into_iter().rev() {
        let (suit, rank) = (c / 13, c % 13);
        suits[suit].push("23456789TJQKA".chars().nth(rank).unwrap());
    }
    // Suits are indexed C D H S above; PBN is S.H.D.C.
    format!("{}.{}.{}.{}", suits[3], suits[2], suits[1], suits[0])
}
