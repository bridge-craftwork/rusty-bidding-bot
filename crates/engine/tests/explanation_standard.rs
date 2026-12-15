//! The robot explanation standard (`Audience::Standard`) as the engine
//! writes it for real auctions: the draft's own example lines against ours,
//! key by key (docs/drafts/explanation-standard-plan.md, D13), the convention
//! name from the pack's definitions, and the guard that `meanings::parse`
//! does not misread a standard line.

use std::path::Path;
use std::sync::OnceLock;

use bridge_card::Card;
use bridge_types::{Call, Direction, ScoringMethod, Vulnerability};
use rbb_engine::{meanings, Engine, RuleSet};

#[path = "common/standard_grammar.rs"]
mod grammar;

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rules() -> &'static RuleSet {
    static RULES: OnceLock<RuleSet> = OnceLock::new();
    RULES.get_or_init(|| rbb_engine::load_rules(&root().join("pack/pack.json")).unwrap())
}

fn card(name: &str) -> Card {
    let text = std::fs::read_to_string(root().join(format!("cards/json/{name}.json"))).unwrap();
    Card::from_json(&rules().vocab, &text).unwrap().0
}

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| Engine::new(&card("Brill"), &card("Brill"), rules()))
}

/// The line the engine writes for the last call of `auction` (North deals).
fn ours(auction: &str) -> String {
    let calls: Vec<Call> = auction
        .split_whitespace()
        .map(|c| Call::from_pbn(c).unwrap())
        .collect();
    let read = engine().interpret(
        Direction::North,
        Vulnerability::None,
        ScoringMethod::IMP,
        &calls,
    );
    read.steps
        .last()
        .unwrap()
        .announcement_for(rbb_engine::Audience::Standard)
}

/// The draft's example lines (section 4.1 and 4.4) with our line for the
/// same call, and the keys and flags where ours differs, each for a reason
/// the plan gives (D2: a top the deck or the reading's arithmetic implies is
/// not written; D3: Total is the shown points; D5: BAL is exact).
struct Case {
    auction: &'static str,
    draft: &'static str,
    ours: &'static str,
    /// Keys (and `flags`) that differ from the draft's.
    differs: &'static [&'static str],
}

const CASES: [Case; 5] = [
    // 1NT: the draft's has an edge and BAL; we write no edge (14 is not
    // under 5% of the hands that open), no BAL (2-5 everywhere is not
    // 4333/4432/5332) and Total as the points shown.
    Case {
        auction: "1NT",
        draft: "S=2-5,H=2-5,D=2-5,C=2-5,HCP=(14)15-17,Total=15-18,NAT,BAL :: 15-17, balanced",
        ours: "S=2-5,H=2-5,D=2-5,C=2-5,HCP=15-17,Total=15-17,NAT :: 15-17 HCP, balanced",
        differs: &["HCP", "Total", "flags"],
    },
    // The transfer: the draft's 0-4 spades and 0-6 elsewhere are Brill's
    // limits; ours reads the hand as a normal pattern, whose caps (0-7, 0-8)
    // are arithmetic and not written.
    Case {
        auction: "1NT P 2D",
        draft: "S=0-4,H=5+,D=0-6,C=0-6,HCP=0+,Total=0+,ART,TRF,F1 :: Transfer: 5+ !H",
        ours: "S=0+,H=5+,D=0+,C=0+,HCP=0+,Total=1+,ART,TRF,F1 :: Jacoby Transfers: 5+ !H",
        differs: &["S", "D", "C", "Total"],
    },
    // The completion on this card is a super-accept and says so.
    Case {
        auction: "1NT P 2D P 2H",
        draft: "S=2-5,H=2-5,D=2-5,C=2-5,HCP=(14)15-17,Total=15-18,NAT,BAL",
        ours: "S=2-5,H=2-4,D=2-5,C=2-5,HCP=15-17,Total=15-17,NAT :: Jacoby Transfers: completes transfer, 2-3 !H, or a minimum 3=4=3=3, 2-4 !H",
        differs: &["H", "HCP", "Total", "flags"],
    },
    Case {
        auction: "Pass",
        draft: "S=0+,H=0+,D=0+,C=0+,HCP=0-11,Total=0-12 :: No opening bid",
        ours: "S=0+,H=0+,D=0+,C=0+,HCP=0-11,Total=0-16 :: No opening bid, 0-11 HCP",
        differs: &["Total"],
    },
    // Jacoby 2NT then a singleton: the draft's SPL is a Phase 2 flag.
    Case {
        auction: "1S P 2NT P 3C",
        draft: "S=5+,H=0-4,D=0+,C=0-1,HCP=12+,Total=13+,ART,SPL :: Shortness in !C",
        ours: "S=5+,H=2-6,D=0-5,C=0-1,HCP=10-21,Total=10-21,ART :: Jacoby 2NT: Singleton or void in !C, 13+ support points, unbalanced, 0-1 !C",
        differs: &["H", "D", "HCP", "Total", "flags"],
    },
];

fn differing(draft: &grammar::Parsed, ours: &grammar::Parsed) -> Vec<String> {
    let mut out: Vec<String> = grammar::REQUIRED
        .iter()
        .filter(|k| draft.token(k) != ours.token(k))
        .map(|k| k.to_string())
        .collect();
    if draft.flags != ours.flags {
        out.push("flags".into());
    }
    out
}

#[test]
fn the_drafts_example_lines_against_ours() {
    for c in &CASES {
        let line = ours(c.auction);
        assert_eq!(line, c.ours, "{}", c.auction);
        let d = grammar::parse(c.draft).unwrap_or_else(|e| panic!("draft {:?}: {e}", c.draft));
        let o = grammar::check_ours(&line).unwrap_or_else(|e| panic!("{line:?}: {e}"));
        assert_eq!(differing(&d, &o), c.differs, "{}: {line}", c.auction);
        // Where the draft has no text, so do we, or the text says what we
        // added; where it has one, so do we.
        if d.text.is_some() {
            assert!(o.text.is_some(), "{}", c.auction);
        }
    }
}

#[test]
fn the_convention_name_comes_from_the_packs_definitions() {
    // A rule with no name of its own takes its module's: "Jacoby
    // Transfers" is the definition's name, not the module's title.
    let line = ours("1NT P 2D");
    assert!(line.contains(" :: Jacoby Transfers: "), "{line}");
    // The name comes first and the words that repeat it are dropped.
    for (auction, text) in [
        ("1NT P 2D", "Jacoby Transfers: 5+ !H"),
        ("1NT P 2H", "Jacoby Transfers: 5+ !S, 0-4 !H"),
        ("1NT P 2C", "Stayman: asks for a 4-card major"),
    ] {
        let line = ours(auction);
        assert_eq!(
            line.split_once(" :: ").map(|(_, t)| t),
            Some(text),
            "{line}"
        );
    }
    // A system module has none: natural bidding is the card's.
    let open = ours("1S");
    let text = open.split_once(" :: ").map(|(_, t)| t).unwrap_or("");
    assert!(
        !text.contains(": ") || text.starts_with("Major opening"),
        "{open}"
    );
    assert!(rules().convention_names.values().any(|n| n == "Stayman"));
}

#[test]
fn meanings_parse_does_not_misread_a_standard_line() {
    // The seat service's opponents read our text with `meanings::parse`
    // (Phase 1b would read the format). Until then it must not misread a
    // line: every length and HCP it reads is no tighter than the line's.
    let line = "S=0-4,H=5+,D=0-6,C=0-6,HCP=0+,Total=0+,ART,TRF,F1 :: Transfer: 5+ !H";
    let p = meanings::parse(line, Some(&Call::from_pbn("2D").unwrap()));
    // C D H S.
    let allowed = [(0, 6), (0, 6), (5, 13), (0, 4)];
    for (i, r) in p.len.iter().enumerate() {
        if let Some(r) = r {
            let (lo, hi) = allowed[i];
            assert!(
                r.lo <= lo && r.hi >= hi,
                "suit {i} read as {r:?} from {line:?} ({p:?})"
            );
        }
    }
    if let Some(h) = p.hcp {
        assert!(h.lo == 0 && h.hi >= 37, "HCP read as {h:?} ({p:?})");
    }
    if let Some(t) = p.points {
        assert!(t.lo == 0, "Total read as {t:?} ({p:?})");
    }
}

/// The acceptance test for Phase 1b (reading the standard in `meanings`):
/// every HCP range `meanings::parse` reads from one of our own lines holds
/// the caller's known range, as `tests/meanings.rs` asks of the other
/// audiences. (Before Phase 1b, `HCP=10-21,Total=12-24` read as 12-21 HCP.)
#[test]
fn meanings_parse_reads_every_standard_line_without_tightening() {
    for auction in ["1S", "1NT", "1NT P 2D", "1H 1S", "1C", "2H", "1NT P 2C"] {
        let calls: Vec<Call> = auction
            .split_whitespace()
            .map(|c| Call::from_pbn(c).unwrap())
            .collect();
        let read = engine().interpret(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::IMP,
            &calls,
        );
        for s in &read.steps {
            let text = s.announcement_for(rbb_engine::Audience::Standard);
            let p = meanings::parse(&text, Some(&s.call));
            if let Some(h) = p.hcp {
                let k = s.knowledge.hcp;
                assert!(
                    h.lo <= k.lo && k.hi <= h.hi,
                    "{auction}: {text:?} read as {h:?}, known {k:?}"
                );
            }
        }
    }
}
