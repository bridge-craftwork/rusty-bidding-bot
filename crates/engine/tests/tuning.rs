//! Tuning values (rule language 3): loading a plain rules directory's
//! `tuning/`, `param x = tuning.*`, `priority <name>`, profile selection
//! and precedence (docs/CONTRACT.md, "Tuning").

use std::path::{Path, PathBuf};

use bridge_card::{Card, Value};
use bridge_types::{Call, Direction, Hand, ScoringMethod, Vulnerability};
use rbb_engine::tuning::{self, ChosenBy, Origin, TuningChoice};
use rbb_engine::{Engine, RuleSet};

const FIELDS: &str = r#"
[general]
"style" = { kind = "enum", label = "Style", options = ["standard", "bba", "gib"], default = "standard" }
"system" = { kind = "text", label = "System" }
[demo]
"fill" = { kind = "bool", label = "Fill", default = false }
"#;

const COMMON: &str = r#"
[demo]
"jump.min" = { value = 19, min = 15, max = 22, kind = "agreement", desc = "the jump from" }
"jump.rank" = { value = 0, min = -5, max = 5, kind = "switch", desc = "the jump's rank" }
"style" = { value = "plain", options = ["plain", "fancy"], kind = "switch" }
[valuation]
"nt_length_points" = { value = 4, min = 0, max = 5, kind = "judgment" }
"#;

const BBA: &str = r#"
[profile]
description = "BBA as probed"
[tuning]
"demo.jump.min" = 18
"demo.jump.rank" = 1
"valuation.nt_length_points" = 0
"#;

const BRILL: &str = r#"
[tuning]
demo.style = "fancy"
[card]
"demo.fill" = true
"#;

// 2C shows more (11+) than 3C (any hand), so it wins on descriptiveness
// unless the profile ranks 3C first (`priority rank`). 2D is bid only from
// the profile's threshold, and says it.
const RULES: &str = r#"module demo "Demo"
  param  js   = tuning.demo.jump.min
  param  rank = tuning.demo.jump.rank
  param  sty  = tuning.demo.style
  param  fill = demo.fill

after 1N (P)
  3C  "Jump"               shows hcp>=0
      priority rank
  2C  "Eleven up"          shows hcp>=11, hcp<=17
  2D  "From {js}"          shows hcp>=js
  2H  "Fancy"              shows hcp>=0
      when sty is fancy
      priority 5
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

/// A plain rules directory with its own vocabulary and tuning files.
fn rules_dir(tag: &str, language: u32, rules: &str) -> Dir {
    let dir = std::env::temp_dir().join(format!("rbb-tuning-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    write(
        &dir,
        "conventions.toml",
        &format!("name = \"demo\"\nlanguage = {language}\n"),
    );
    write(&dir, "card/fields.toml", FIELDS);
    write(&dir, "card/bbsa-map.toml", "");
    write(&dir, "tuning/common.toml", COMMON);
    write(&dir, "tuning/bba.toml", BBA);
    write(&dir, "tuning/brill.toml", BRILL);
    write(&dir, "tuning/README.md", "not a profile");
    write(&dir, "demo.bid", rules);
    Dir(dir)
}

fn load() -> (Dir, RuleSet) {
    // A directory of its own per call: the tests run at once.
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = rules_dir(&format!("load{n}"), 3, RULES);
    let rules = rbb_engine::load_rules(&d.0).unwrap_or_else(|e| panic!("{e:?}"));
    (d, rules)
}

fn bid(engine: &Engine, hand: &str) -> (String, String) {
    let calls: Vec<Call> = ["1NT", "Pass"]
        .iter()
        .map(|c| Call::from_pbn(c).unwrap())
        .collect();
    let d = engine.bid(
        &Hand::from_pbn(hand).unwrap(),
        Direction::South,
        Vulnerability::None,
        ScoringMethod::IMP,
        &calls,
    );
    (d.call.to_pbn(), d.explanation.clone())
}

// 13 HCP and 18 HCP, no five-card suit.
const TWELVE: &str = "AK32.KQ2.J32.432";
const EIGHTEEN: &str = "AK32.KQ3.KJ3.Q32";

#[test]
fn loads_tuning_and_profiles() {
    let (_d, rules) = load();
    let t = &rules.tuning;
    assert!(t.present);
    assert_eq!(t.profile_names(), ["bba", "brill"]);
    assert_eq!(
        t.key("tuning.demo.jump.min").unwrap().value,
        Some(Value::Int(19))
    );
    assert_eq!(
        t.profiles["bba"].description.as_deref(),
        Some("BBA as probed")
    );
    assert_eq!(t.profiles["brill"].card["demo.fill"], Value::Bool(true));
}

#[test]
fn param_and_priority_follow_the_profile() {
    let (_d, rules) = load();
    let card = Card::new(&rules.vocab);
    let common = Engine::new(&card, &card, &rules);
    // Common: 3C at priority 0 loses to the more descriptive 2C; 2D needs 19.
    assert_eq!(bid(&common, TWELVE).0, "2C");
    assert_eq!(common.tuning(Direction::South).profile, None);
    assert_eq!(
        common.tuning(Direction::South).chosen_by,
        Some(ChosenBy::Default)
    );
    let bba = Engine::new_tuned(
        &card,
        &card,
        &rules,
        &[TuningChoice::profile("bba"), TuningChoice::profile("bba")],
    )
    .unwrap();
    // bba ranks 3C at 1: ahead of 2C and 2D.
    assert_eq!(bid(&bba, TWELVE).0, "3C");
    // 2D's threshold and its explanation read the profile's value.
    let mut no_jump = TuningChoice::profile("bba");
    no_jump.take("tuning.demo.jump.rank=0");
    let bba0 = Engine::new_tuned(&card, &card, &rules, &[no_jump.clone(), no_jump]).unwrap();
    assert_eq!(bid(&bba0, EIGHTEEN), ("2D".into(), "From 18".into()));
    assert_eq!(
        bid(&common, EIGHTEEN).0,
        "3C",
        "17 is 2C's top, 19 2D's floor"
    );
    // An enum switch: brill's `fancy` turns 2H on.
    let brill = Engine::new_tuned(
        &card,
        &card,
        &rules,
        &[
            TuningChoice::profile("brill"),
            TuningChoice::profile("brill"),
        ],
    )
    .unwrap();
    assert_eq!(bid(&brill, TWELVE).0, "2H");
}

#[test]
fn engine_values_follow_the_profile() {
    let (_d, rules) = load();
    let card = Card::new(&rules.vocab);
    let common = Engine::new(&card, &card, &rules);
    assert_eq!(common.valuation(Direction::North).nt_length, 4);
    let bba = Engine::new_tuned(
        &card,
        &card,
        &rules,
        &[TuningChoice::profile("bba"), Default::default()],
    )
    .unwrap();
    assert_eq!(bba.valuation(Direction::North).nt_length, 0);
    assert_eq!(bba.valuation(Direction::East).nt_length, 4, "per side");
}

#[test]
fn selection_and_precedence() {
    let (_d, rules) = load();
    let t = &rules.tuning;
    let plain = Card::new(&rules.vocab);
    // The legacy selector picks a profile the rules have.
    let mut styled = plain.clone();
    styled.apply_change("general.style=bba").unwrap();
    let (_, s) = tuning::resolve(t, &styled, &Default::default()).unwrap();
    assert_eq!(
        (s.profile.as_deref(), s.chosen_by),
        (Some("bba"), Some(ChosenBy::Legacy))
    );
    // ... and none it does not (gib): common alone, no error.
    let mut gib = plain.clone();
    gib.apply_change("general.style=gib").unwrap();
    assert_eq!(
        tuning::resolve(t, &gib, &Default::default())
            .unwrap()
            .1
            .profile,
        None
    );
    let mut system = plain.clone();
    system.apply_change("general.system=brill").unwrap();
    assert_eq!(
        tuning::resolve(t, &system, &Default::default())
            .unwrap()
            .1
            .profile
            .as_deref(),
        Some("brill")
    );
    // The card's metadata.tuning beats the legacy selector.
    let mut named = styled.clone();
    named
        .metadata
        .other
        .insert("tuning".into(), serde_json::json!("brill"));
    let (_, s) = tuning::resolve(t, &named, &Default::default()).unwrap();
    assert_eq!(
        (s.profile.as_deref(), s.chosen_by),
        (Some("brill"), Some(ChosenBy::Card))
    );
    // An explicit choice beats the card; `none` is common alone.
    let (_, s) = tuning::resolve(t, &named, &TuningChoice::profile("none")).unwrap();
    assert_eq!((s.profile, s.chosen_by), (None, Some(ChosenBy::Explicit)));
    // A profile the rules lack is an error, explicit or on the card.
    let e = tuning::resolve(t, &plain, &TuningChoice::profile("brl")).unwrap_err();
    assert!(
        e.contains("no profile \"brl\"") && e.contains("bba, brill"),
        "{e}"
    );
    let mut bad = plain.clone();
    bad.metadata
        .other
        .insert("tuning".into(), serde_json::json!("brl"));
    assert!(tuning::resolve(t, &bad, &Default::default()).is_err());
    let e = Engine::new_tuned(&bad, &plain, &rules, &Default::default())
        .err()
        .unwrap();
    assert!(e.starts_with("North-South: tuning: no profile"), "{e}");
    // Values: common < profile < set.
    let mut choice = TuningChoice::profile("bba");
    assert!(choice.take("tuning.demo.style=fancy"));
    let (_, s) = tuning::resolve(t, &plain, &choice).unwrap();
    assert_eq!(s.values["demo.jump.min"], (Value::Int(18), Origin::Profile));
    assert_eq!(
        s.values["demo.style"],
        (Value::Text("fancy".into()), Origin::Set)
    );
    assert_eq!(s.values["demo.jump.rank"].0, Value::Int(1));
    let (_, s) = tuning::resolve(t, &plain, &Default::default()).unwrap();
    assert_eq!(s.values["demo.jump.min"], (Value::Int(19), Origin::Common));
    // `--set` values are checked: unknown keys, bounds, options.
    for bad in [
        "tuning.demo.nope=1",
        "tuning.demo.jump.min=30",
        "tuning.demo.style=odd",
    ] {
        let mut c = TuningChoice::default();
        c.take(bad);
        assert!(tuning::resolve(t, &plain, &c).is_err(), "{bad}");
    }
    // A profile's [card] fills only what the card leaves unset.
    let brill = TuningChoice::profile("brill");
    let (filled, s) = tuning::resolve(t, &plain, &brill).unwrap();
    assert_eq!(filled.effective("demo.fill"), Some(&Value::Bool(true)));
    assert_eq!(s.card_filled, ["demo.fill"]);
    let mut own = plain.clone();
    own.apply_change("demo.fill=false").unwrap();
    let (kept, s) = tuning::resolve(t, &own, &brill).unwrap();
    assert_eq!(kept.effective("demo.fill"), Some(&Value::Bool(false)));
    assert!(s.card_filled.is_empty());
}

#[test]
fn set_words_are_split() {
    let (choice, card) = tuning::split_changes(&[
        "general.style=bba",
        "tuning=gib",
        "tuning.demo.jump.min=17",
        "demo.fill=true",
    ]);
    assert_eq!(choice.profile.as_deref(), Some("gib"));
    assert_eq!(
        choice.overrides,
        [("demo.jump.min".to_string(), "17".to_string())]
    );
    assert_eq!(card, ["general.style=bba", "demo.fill=true"]);
}

#[test]
fn refuses_unknown_names_and_old_languages() {
    // A name common.toml does not declare.
    let d = rules_dir(
        "unknown",
        3,
        "module demo \"Demo\"\n  param x = tuning.demo.nope\n\nafter 1N (P)\n  2C \"x\" shows hcp>=0\n",
    );
    let e = rbb_engine::load_rules(&d.0).unwrap_err();
    assert!(
        e[0].message
            .contains("unknown tuning value `tuning.demo.nope`"),
        "{e:?}"
    );
    // Language 2 may not read tuning.
    let d = rules_dir("lang2", 2, RULES);
    let e = rbb_engine::load_rules(&d.0).unwrap_err();
    assert!(e[0].message.contains("needs rule language 3"), "{e:?}");
    // A bad profile refuses the whole rule set.
    let d = rules_dir("badprofile", 3, RULES);
    write(
        &d.0,
        "tuning/gib.toml",
        "[tuning]\n\"demo.jump.min\" = 40\n",
    );
    let e = rbb_engine::load_rules(&d.0).unwrap_err();
    assert!(e[0].message.contains("outside"), "{e:?}");
    // An engine name of the wrong kind.
    let d = rules_dir("engname", 3, RULES);
    write(
        &d.0,
        "tuning/common.toml",
        &COMMON.replace(
            "\"nt_length_points\" = { value = 4, min = 0, max = 5,",
            "\"nt_length_points\" = { value = true,",
        ),
    );
    write(&d.0, "tuning/bba.toml", "");
    let e = rbb_engine::load_rules(&d.0).unwrap_err();
    assert!(e[0].message.contains("whole number"), "{e:?}");
}

#[test]
fn rules_without_tuning_load_as_before() {
    let d = rules_dir(
        "none",
        2,
        "module demo \"Demo\"\n\nafter 1N (P)\n  2C \"x\" shows hcp>=0\n",
    );
    std::fs::remove_dir_all(d.0.join("tuning")).unwrap();
    let rules = rbb_engine::load_rules(&d.0).unwrap();
    assert!(!rules.tuning.present);
    let mut card = Card::new(&rules.vocab);
    card.apply_change("general.style=bba").unwrap();
    let e = Engine::new(&card, &card, &rules);
    // No profile to pick; the built-in valuation reads general.style.
    assert_eq!(e.tuning(Direction::North).profile, None);
    assert_eq!(e.valuation(Direction::North).nt_length, 0);
    // An explicit profile is an error.
    assert!(Engine::new_tuned(
        &card,
        &card,
        &rules,
        &[TuningChoice::profile("bba"), Default::default()]
    )
    .is_err());
}

#[test]
fn text_rule_sets_take_tuning_files() {
    let set = rbb_engine::compile_rules_tuned(
        Some(("conventions.toml", "name = \"demo\"\nlanguage = 3\n")),
        ("fields.toml", FIELDS),
        ("bbsa-map.toml", ""),
        &[
            ("tuning/common.toml", COMMON),
            ("bba.toml", BBA),
            ("brill.toml", BRILL),
        ],
        [("demo.bid", RULES)],
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(set.tuning.profile_names(), ["bba", "brill"]);
    let card = Card::new(&set.vocab);
    let bba = Engine::new_tuned(
        &card,
        &card,
        &set,
        &[TuningChoice::profile("bba"), TuningChoice::profile("bba")],
    )
    .unwrap();
    assert_eq!(bid(&bba, TWELVE).0, "3C");
    // Without the tuning files the same rules are refused.
    let e = rbb_engine::compile_rules(
        None,
        ("fields.toml", FIELDS),
        ("bbsa-map.toml", ""),
        [("demo.bid", RULES)],
    )
    .unwrap_err();
    assert!(e[0].message.contains("no tuning/common.toml"), "{e:?}");
}

#[test]
fn snapshot_tuning_key_loads() {
    // The snapshot form of the same files, read by `TuningSet::from_snapshot`.
    let vocab = rbb_engine::Vocabulary::parse(FIELDS, "").unwrap();
    let common: serde_json::Value = toml::from_str(COMMON).unwrap();
    let bba: serde_json::Value = toml::from_str(BBA).unwrap();
    let doc = serde_json::json!({"tuning": {"common": common, "profiles": {"bba": bba}}});
    let t = rbb_engine::snapshot_tuning(&doc.to_string(), "pack.json", &vocab).unwrap();
    assert!(t.present);
    assert_eq!(t.profiles["bba"].tuning["demo.jump.min"], Value::Int(18));
    // An older snapshot has none.
    let t = rbb_engine::snapshot_tuning("{}", "pack.json", &vocab).unwrap();
    assert!(!t.present);
}
