//! What the engine knows and why it chose: interpretation, knowledge and
//! candidate traces, with the 21GF-DEFAULT card imported from BBA's .bbsa.
//! Tests that only check the call belong in the `.test` file next to the
//! module (run by tests/cases.rs).

use std::path::Path;
use std::sync::OnceLock;

use bridge_card::bbsa;
use bridge_types::{Call, Direction, Hand, ScoringMethod, Strain, Vulnerability};
use rbb_engine::{Decision, Engine, Range};

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let rules = rbb_engine::load_rules(&root.join("pack/pack.json")).unwrap();
        let text = rules
            .stock_cards
            .get("21GF-DEFAULT")
            .unwrap()
            .bbsa
            .clone()
            .unwrap();
        let (card, _) = bbsa::import(&rules.vocab, &text, None).unwrap();
        Engine::new(&card, &card, &rules)
    })
}

fn calls(s: &str) -> Vec<Call> {
    s.split_whitespace()
        .map(|c| Call::from_pbn(c).unwrap())
        .collect()
}

/// South deals; `auction` is the calls before South's (or North's) turn.
fn bid(hand: &str, auction: &str) -> Decision {
    engine().bid(
        &Hand::from_pbn(hand).unwrap(),
        Direction::South,
        Vulnerability::None,
        ScoringMethod::Matchpoints,
        &calls(auction),
    )
}

fn explain(d: &Decision) -> String {
    let mut s = format!("chose {} ({})\n", d.call, d.explanation);
    for c in &d.candidates {
        s += &format!(
            "  {:5} p{} d{:.3} {}\n",
            c.call.to_string(),
            c.priority,
            c.descriptiveness,
            c.outcome
        );
    }
    for w in &d.warnings {
        s += &format!("  warning: {w}\n");
    }
    s
}

fn assert_call(d: &Decision, expected: &str) {
    assert_eq!(
        d.call,
        Call::from_pbn(expected).unwrap(),
        "\n{}",
        explain(d)
    );
}

#[test]
fn flat_hand_skips_stayman() {
    // 4-3-3-3 with a four-card major and 10 HCP: 3NT, not Stayman
    // (`when !shape 4333`); the trace says why Stayman was passed over.
    let d = bid("KJ82.Q73.K94.J83", "1NT Pass");
    assert_call(&d, "3NT");
    let stayman = d
        .candidates
        .iter()
        .find(|c| c.call == Call::bid(2, Strain::Clubs))
        .unwrap();
    assert!(
        stayman.outcome.starts_with("hand fails `when !shape 4333"),
        "{}",
        stayman.outcome
    );
}

#[test]
fn interpretation_tracks_what_each_call_showed() {
    let i = engine().interpret(
        Direction::South,
        Vulnerability::None,
        ScoringMethod::Matchpoints,
        &calls("1NT Pass 2NT Pass"),
    );
    let south = &i.steps[0].knowledge;
    assert_eq!(south.hcp, Range::new(15, 17));
    // 21GF-DEFAULT allows 5-4-2-2 in 1NT ("1NT opening shape 5422"), so
    // balanced is not certain.
    assert_eq!(south.balanced, rbb_engine::Tri::Unknown);
    // 2NT shows 8-9 total points (a 7-count with a five-card suit
    // qualifies), so HCP are only capped at 9.
    let north = &i.steps[2].knowledge;
    assert_eq!(north.whole_points(0), Range::new(8, 9), "{:#?}", i.steps[2]);
    assert_eq!(north.hcp.hi, 9);
    assert_eq!(i.steps[2].rule.as_ref().unwrap().module, "notrump-base");
}

#[test]
fn negative_inference_from_the_opening_pass() {
    // West passes as dealer... here South deals and passes: denies an opening.
    let i = engine().interpret(
        Direction::South,
        Vulnerability::None,
        ScoringMethod::Matchpoints,
        &calls("Pass"),
    );
    let south = &i.steps[0].knowledge;
    assert!(south.hcp.hi <= 11, "{south:#?}");
}

#[test]
fn jacoby_2nt_shortness_is_never_the_trump_suit() {
    // South opens 1S; North bids Jacoby 2NT. South, 13 HCP with a singleton
    // club, shows the shortness with 3C. `when x is not M` keeps 3S out of
    // the shortness rule (3S is "18+, no shortness").
    let d = bid("AKJ52.K73.Q943.8", "1S Pass 2NT Pass");
    assert_call(&d, "3C");
    let shortness_in_trumps = d
        .candidates
        .iter()
        .any(|c| c.call == Call::bid(3, Strain::Spades) && c.explanation.starts_with("Singleton"));
    assert!(!shortness_in_trumps, "\n{}", explain(&d));
    // Interpretation: 2NT agreed spades and set a game force.
    let state = &d.auction.position.sides[0];
    assert_eq!(state.trump, Some(Strain::Spades));
    assert_eq!(state.forcing, rbb_engine::Forcing::Game);
}

#[test]
fn strength_bands_follow_what_partner_showed() {
    // What an invitational 2NT shows, as partner sees it: 8-9 HCP, 5 hearts.
    let i = engine().interpret(
        Direction::South,
        Vulnerability::None,
        ScoringMethod::Matchpoints,
        &calls("1NT Pass 2D Pass 2H Pass 2NT"),
    );
    let north = &i.steps[6].knowledge;
    assert_eq!(north.whole_points(0), Range::new(8, 9));
    assert_eq!(north.len[2], Range::new(5, 5));
}

#[test]
fn keycard_answer_does_not_contradict_what_opener_showed() {
    // "No queen" cannot be checked for another player; dropping it inside a
    // negation used to make opener's knowledge contradictory.
    let i = engine().interpret(
        Direction::South,
        Vulnerability::None,
        ScoringMethod::Matchpoints,
        &calls("1NT Pass 4D Pass 4H Pass 4NT Pass 5H"),
    );
    let answer = &i.steps[8];
    assert!(answer.warnings.is_empty(), "{:?}", answer.warnings);
    assert_eq!(answer.knowledge.hcp, Range::new(15, 17));
}

/// A `when` mixing a style check with a condition on the caller's hand is
/// ruled out by its public part: under the default style, a `bba` rule
/// must not widen what the call shows.
#[test]
fn a_style_check_rules_out_a_mixed_when() {
    let source = r#"
module mixed "Mixed when"
  param  style = general.style
when opening
  1C  "Default: 12+"   shows hcp>=12
      when  style is not bba
  1C  "BBA: 8+"        shows hcp>=8
      when  style is bba, C>=4
"#;
    let vocab = rbb_engine::rules_vocabulary(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pack/pack.json"),
    )
    .unwrap();
    let module = bidspec::compile(source, "mixed.bid", vocab.registry()).unwrap();
    let card = bridge_card::Card::new(&vocab);
    let rules = rbb_engine::RuleSet {
        manifest: None,
        vocab,
        modules: vec![module],
        announced: Default::default(),
        alerts: Default::default(),
        tuning: Default::default(),
        convention_names: Default::default(),
        relay: Default::default(),
        stock_cards: Default::default(),
    };
    let engine = Engine::new(&card, &card, &rules);
    let i = engine.interpret(
        Direction::South,
        Vulnerability::None,
        ScoringMethod::Matchpoints,
        &calls("1C"),
    );
    assert_eq!(i.steps[0].knowledge.hcp.lo, 12, "{:#?}", i.steps[0]);
}

/// Replay `auction` (South deals): may the next caller not pass?
fn must_bid_after(auction: &str) -> bool {
    let e = engine();
    let mut pos = e.start(
        Direction::South,
        Vulnerability::None,
        ScoringMethod::Matchpoints,
    );
    for c in calls(auction) {
        e.advance(&mut pos, &c);
    }
    pos.must_bid(pos.next_caller())
}

#[test]
fn a_round_force_ends_when_the_opponents_act() {
    // Responder's one-level suit is forcing for a round when RHO passes.
    assert!(must_bid_after("1C Pass 1H Pass"));
    // RHO bids, doubles or redoubles: opener may pass.
    assert!(!must_bid_after("1C Pass 1H 1S"));
    assert!(!must_bid_after("1C Pass 1H X"));
    // The cue-bid raise over their overcall is forcing; they raise and
    // opener is free.
    assert!(must_bid_after("1D 1H 2H Pass"));
    assert!(!must_bid_after("1D 1H 2H 3H"));
    assert!(!must_bid_after("1D 1H 2H X"));
}

#[test]
fn an_artificial_pass_is_allowed_in_a_force() {
    // Jacoby 2NT forces to game, and they bid over our 4NT: a plain pass
    // is ruled out, but DOPI's pass ("0 or 3 keycards", a rule marked
    // `artificial`) is an answer, not a pass, and stands.
    let auction = "1H Pass 2NT Pass 4H Pass 4NT 5C";
    assert!(must_bid_after(auction));
    let d = bid("QJ8.QJ953.KQ2.KJ", auction);
    assert_call(&d, "Pass");
    assert!(d.explanation.contains("DOPI"), "\n{}", explain(&d));
}

#[test]
fn a_game_force_survives_their_bid() {
    // Advancer's cue bid of their suit forces to game: the doubler may
    // not pass when opener bids over it.
    assert!(must_bid_after("1D X Pass 2D 3D"));
}

/// `Engine::review` reads the calls as `interpret` does, snapshots every
/// seat and both sides after each call, and flags forcing calls and asks.
#[test]
fn review_snapshots_every_seat_and_flags_the_calls() {
    let e = engine();
    let auction = calls("1NT Pass 2C Pass 2H Pass 4H Pass Pass Pass");
    let deal = bridge_types::Deal::from_pbn(
        "N:J6.85.J9864.K872 AK73.AKJ9.52.Q93 QT952.764.AQT7.4 84.QT32.K3.AJT65",
    )
    .unwrap();
    let hands = [
        Direction::North,
        Direction::East,
        Direction::South,
        Direction::West,
    ]
    .map(|d| Some(deal.hand(d).clone()));
    let (dealer, vul, scoring) = (
        Direction::East,
        Vulnerability::None,
        ScoringMethod::Matchpoints,
    );
    let rows = e.review(dealer, vul, scoring, &auction, &hands);
    let read = e.interpret(dealer, vul, scoring, &auction);
    assert_eq!(rows.len(), auction.len());
    for (r, s) in rows.iter().zip(&read.steps) {
        assert_eq!(r.step.call, s.call);
        assert_eq!(r.step.rule, s.rule);
        assert_eq!(r.seats[s.caller.to_index()], s.knowledge);
    }
    let last = rows.last().unwrap();
    assert_eq!(last.seats, read.position.knowledge);
    assert_eq!(last.sides, read.position.sides);
    // East's 1NT narrows East; Stayman is forcing and asks.
    let east = Direction::East.to_index();
    assert!(rows[0].narrowed[east].hcp);
    assert_eq!(rows[0].seats[east].hcp, Range::new(15, 17));
    assert!(rows[2].flags.forcing, "{:?}", rows[2].flags);
    assert!(rows[2].flags.ask.is_some());
    // After 2H West sees the heart fit: four each, support points for both.
    let own = rows[6].own[Direction::West.to_index()].as_ref().unwrap();
    let fit = own.fit.as_ref().unwrap();
    assert_eq!(fit.trump, Strain::Hearts);
    assert_eq!(fit.role, rbb_engine::Role::Equal);
    assert!(!rbb_engine::review_text(&rows).is_empty());
}

/// The grey level on a review (`Engine::add_grey`): logged only when asked,
/// the public view always, the bidder's view and decisions with his hand.
#[test]
fn review_grey_is_logged_only_when_added() {
    let e = engine();
    let auction = calls("1NT Pass 2C Pass 2H Pass 4H Pass Pass Pass");
    let deal = bridge_types::Deal::from_pbn(
        "N:J6.85.J9864.K872 AK73.AKJ9.52.Q93 QT952.764.AQT7.4 84.QT32.K3.AJT65",
    )
    .unwrap();
    let all = Direction::ALL.map(|d| Some(deal.hand(d).clone()));
    let (dealer, vul, scoring) = (
        Direction::East,
        Vulnerability::None,
        ScoringMethod::Matchpoints,
    );
    let mut rows = e.review(dealer, vul, scoring, &auction, &all);
    // Not added: absent from the JSON and from the text.
    assert!(rows.iter().all(|r| r.grey.is_none()));
    assert!(serde_json::to_value(&rows[0])
        .unwrap()
        .get("grey")
        .is_none());
    assert!(!rbb_engine::review_text(&rows).contains("grey"));
    e.add_grey(&mut rows, vul, scoring, &all);
    let v = serde_json::to_value(&rows[0]).unwrap();
    assert!(v["grey"]["public"].is_array() && v["grey"]["q"].is_object());
    assert!(rbb_engine::review_text(&rows).contains("grey (whole/shape/honours)"));
    for r in &rows {
        let g = r.grey.as_ref().unwrap();
        let b = r.step.caller.to_index();
        for i in 0..4 {
            let p = g.public[i].unwrap();
            assert!(p.iter().all(|v| (0..=100).contains(v)));
            assert_eq!(g.seat[i].is_some(), i != b);
        }
        assert!(g.q.values().all(|v| (0..=100).contains(v)));
    }
    // East's 1NT: game applies; after 4H a game bid has been made, so it
    // does not, and slam entry does.
    let g0 = rows[0].grey.as_ref().unwrap();
    assert!(g0.q.contains_key("game") && !g0.q.contains_key("slam"));
    let g6 = rows[6].grey.as_ref().unwrap();
    assert!(!g6.q.contains_key("game") && g6.q.contains_key("slam"));
    // The decision he faced before his call: partner known as before it.
    // East's opening says nothing of West: before and after agree.
    assert_eq!(g0.q_pre, g0.q);
    // Before West's 4H, a trump is agreed and no game bid has been made:
    // game and slam both applied; after it, game no longer does.
    assert!(g6.q_pre.contains_key("game") && !g6.q.contains_key("game"));
    // 15-17 HCP is something known of East, and nothing of the others.
    assert!(g0.public[Direction::East.to_index()].unwrap()[0] < 100);
    assert_eq!(g0.public[Direction::West.to_index()].unwrap()[0], 100);
    // No hands: the public view only.
    let none: [Option<Hand>; 4] = Default::default();
    let mut rows = e.review(dealer, vul, scoring, &auction, &none);
    e.add_grey(&mut rows, vul, scoring, &none);
    for r in &rows {
        let g = r.grey.as_ref().unwrap();
        assert!(g.seat.iter().all(|t| t.is_none()) && g.q.is_empty() && g.q_pre.is_empty());
        assert!(g.public.iter().all(|t| t.is_some()));
    }
}

#[test]
fn announcements_by_audience() {
    use rbb_engine::Audience;
    // (auction, dealer North; the announcement of its last call for people,
    // then for Brill's robots).
    let cases = [
        (
            "1NT Pass 2C",
            "Stayman: asks for a 4-card major; artificial, forcing one round",
            "Stayman: asks for a 4-card major; artificial, forcing one round",
        ),
        (
            "1NT Pass 2D",
            "Transfer to hearts; 5+ hearts, artificial, forcing one round",
            "Transfer to hearts; 5+ hearts, artificial, forcing one round",
        ),
        (
            "1NT Pass 4H",
            "Texas: 6+ spades, game only or slam values; unbalanced, artificial",
            "Texas: 6+ spades, game only or slam values; unbalanced, transfer to spades, \
             artificial",
        ),
        (
            "1H 2D",
            "overcall, five diamonds, 12-17 total points; 11-16 HCP, 0-4 spades, 5+ diamonds, \
             0-4 clubs",
            "overcall, 5 diamonds, 12-17 total points; 11-16 HCP, 0-4 spades, 5+ diamonds, \
             0-4 clubs",
        ),
        (
            "2C",
            "Strong 2C; 19+ HCP, artificial, forcing one round",
            "Strong 2C; 19+ HCP, artificial, forcing one round",
        ),
        (
            "1S Pass 4D",
            "Splinter: 4+ spades, game values, at most one diamonds; 10+ HCP, 13+ support \
             points, unbalanced, 0-1 diamonds, artificial, game forcing",
            "Splinter: 4+ spades, game values, 0-1 diamonds; 10+ HCP, 13+ support points, \
             unbalanced, artificial, game forcing",
        ),
        (
            "2H",
            "Weak two: 6+ hearts; 4-10 HCP, unbalanced, 1-4 spades, 6 hearts, 1-4 diamonds, \
             1-4 clubs",
            "Weak two: 6+ hearts; 4-10 HCP, unbalanced, 1-4 spades, 6 hearts, 1-4 diamonds, \
             1-4 clubs",
        ),
    ];
    let read = |e: &Engine, a: &str| {
        e.interpret(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
            &calls(a),
        )
        .steps
        .pop()
        .unwrap()
    };
    for (auction, human, brill) in cases {
        let s = read(engine(), auction);
        assert_eq!(s.announcement, human, "{auction}");
        assert_eq!(s.announcement_for(Audience::Human), human, "{auction}");
        assert_eq!(s.announcement_for(Audience::Brill), brill, "{auction}");
    }
    // An engine for Brill writes `announcement` for it.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rules = rbb_engine::load_rules(&root.join("pack/pack.json")).unwrap();
    let text = rules
        .stock_cards
        .get("21GF-DEFAULT")
        .unwrap()
        .bbsa
        .clone()
        .unwrap();
    let (card, _) = bbsa::import(&rules.vocab, &text, None).unwrap();
    let robots = Engine::new(&card, &card, &rules).with_audience(Audience::Brill);
    assert_eq!(robots.audience(), Audience::Brill);
    for (auction, human, brill) in cases {
        let s = read(&robots, auction);
        assert_eq!(s.announcement, brill, "{auction}");
        assert_eq!(s.announcement_for(Audience::Human), human, "{auction}");
    }
}

/// Their natural suit bid at the three level or higher that no rule reads
/// shows five or more cards (Rick 2026-12-10, docs/phase-b/we-compete.md
/// §12 decision 6); a cue of our suit and a call a rule reads do not.
#[test]
fn an_unread_natural_three_level_bid_shows_five() {
    let read = |auction: &str| {
        engine().interpret(
            Direction::North,
            Vulnerability::None,
            ScoringMethod::Matchpoints,
            &calls(auction),
        )
    };
    // (1NT P 2C 3D is now a preempt read by vs-1nt.)
    let i = read("1S P 2C 3D");
    let s = i.steps.last().unwrap();
    assert!(s.rule.is_none(), "3D over 1S P 2C is read by no rule");
    assert_eq!(s.knowledge.len[1].lo, 5, "{:?}", s.knowledge.len);
    // Below the three level, nothing is read.
    let i = read("1NT P 2C 2D");
    let s = i.steps.last().unwrap();
    if s.rule.is_none() {
        assert!(s.knowledge.len[1].lo < 5);
    }
    // A cue of a suit we named: not natural.
    let i = read("1C P 1H 3C");
    let s = i.steps.last().unwrap();
    if s.rule.is_none() {
        assert!(s.knowledge.len[0].lo < 5, "{:?}", s.knowledge.len);
    }
}

/// Captaincy (Rick 2026-12-14): the partner of the first hand to limit
/// itself places the contract; while neither has, it is uncertain.
#[test]
fn captaincy_is_the_partner_of_the_first_hand_to_limit_itself() {
    let limited = |auction: &str, dealer: Direction| {
        engine()
            .interpret(
                dealer,
                Vulnerability::None,
                ScoringMethod::Matchpoints,
                &calls(auction),
            )
            .position
            .side_state(dealer)
            .limited
    };
    let n = Direction::North;
    // A limit raise limits responder: opener is the captain.
    assert_eq!(limited("1S Pass 3S Pass", n), Some(Direction::South));
    // A single raise limits responder too.
    assert_eq!(limited("1H Pass 2H Pass", n), Some(Direction::South));
    // A 1NT opening limits the opener.
    assert_eq!(limited("1NT Pass", n), Some(n));
    // A 2/1 game force: both hands still open.
    assert_eq!(limited("1S Pass 2C Pass", n), None);
    assert_eq!(limited("1S Pass", n), None);
    // A forcing 1NT response (6-12) does not limit; responder's next call
    // does (Rick 2026-12-14): preference, 2NT, the jump preference.
    assert_eq!(limited("1S Pass 1NT Pass", n), None);
    assert_eq!(
        limited("1S Pass 1NT Pass 2C Pass 2S Pass", n),
        Some(Direction::South)
    );
    assert_eq!(
        limited("1S Pass 1NT Pass 2C Pass 2NT Pass", n),
        Some(Direction::South)
    );
    assert_eq!(
        limited("1S Pass 1NT Pass 2C Pass 3S Pass", n),
        Some(Direction::South)
    );
    // Opener's minimum rebid limits him.
    assert_eq!(limited("1D Pass 1S Pass 2D Pass", n), Some(n));
    // The notrump ladder.
    assert_eq!(limited("2NT Pass", n), Some(n));
    // A preempt limits the preemptor, so partner is captain: a weak two,
    // a three-level preempt, a weak jump overcall.
    assert_eq!(limited("2S Pass", n), Some(n));
    assert_eq!(limited("3H Pass", n), Some(n));
    let wjo = engine().interpret(
        n,
        Vulnerability::None,
        ScoringMethod::Matchpoints,
        &calls("1C 2H"),
    );
    assert_eq!(
        wjo.position.side_state(Direction::East).limited,
        Some(Direction::East)
    );
    assert_eq!(wjo.position.side_state(n).limited, None);
    // A strong 2C has no top: it does not limit.
    assert_eq!(limited("2C Pass", n), None);
    // A passed hand is limited, and it stays the limited hand.
    assert_eq!(limited("Pass Pass 1S Pass 2C Pass", n), Some(n));
    // Responder's one-level response leaves him open; opener's single
    // raise limits opener (1x-1M-2M).
    assert_eq!(limited("1C Pass 1S Pass 2S Pass", n), Some(n));
    // The term, from each seat's view.
    let i = engine().interpret(
        n,
        Vulnerability::None,
        ScoringMethod::Matchpoints,
        &calls("1S Pass 3S Pass"),
    );
    let st = i.position.side_state(n);
    assert_eq!(st.limited, Some(Direction::South));
}
