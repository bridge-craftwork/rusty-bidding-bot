use super::*;

fn pos(hand: &str, auction: &str, dealer: &str, vul: &str) -> Position {
    Position::parse(hand, auction, dealer, vul, "IMP", None).unwrap()
}

/// 1S P 2S P, we are North with a game try hand; partner a simple raise.
fn game_try() -> (Position, [SeatInfo; 4]) {
    let p = pos("AKJ32.5.AQ4.K932", "1S P 2S P", "N", "None");
    let mut k: [SeatInfo; 4] = Default::default();
    k[2] = SeatInfo {
        hcp: (6, 10),
        len: [(0, 6), (0, 6), (0, 5), (3, 4)],
        balanced: None,
        shown: vec!["hcp=6..10".into(), "S>=3".into()],
        src: vec![],
    };
    (p, k)
}

fn opts(threads: usize, deals: usize) -> Options {
    Options {
        deals,
        threads,
        per_deal: true,
        ..Default::default()
    }
}

#[test]
fn the_seed_is_the_position_not_the_candidates() {
    let (p, _) = game_try();
    let a = p.seed();
    assert_eq!(a, pos("AKJ32.5.AQ4.K932", "1S P 2S P", "N", "None").seed());
    assert_ne!(a, pos("AKJ32.5.AQ4.K932", "1S P 2S P", "N", "NS").seed());
    assert_ne!(a, pos("AKJ32.5.AQ4.K932", "1S P 3S P", "N", "None").seed());
    // FNV-1a is fixed: a known value guards the stream across platforms.
    assert_eq!(fnv1a64(""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a64("a"), 0xaf63_dc4c_8601_ec8c);
}

#[test]
fn candidates_read_as_sim_script_reads_them() {
    let (p, _) = game_try();
    let c = Candidate::contract("4S", &p).unwrap().contract.unwrap();
    assert_eq!(c.text(), "4S N");
    let c = Candidate::contract("3NTx:S", &p).unwrap().contract.unwrap();
    assert_eq!(c.text(), "3NTx S");
    // their contract by a call: our pass leaves 2S by North standing
    let c = Candidate::parse("Pass", &p).unwrap();
    assert_eq!(c.contract.unwrap().text(), "2S N");
    let c = Candidate::parse("call:4S", &p).unwrap();
    assert_eq!(c.contract.unwrap().text(), "4S N");
    assert!(Candidate::parse("1C", &p).is_ok()); // a contract spec, not a call
    assert!(Candidate::parse("call:1C", &p).is_err()); // not legal
    assert!(Candidate::contract("8S", &p).is_err());
}

#[test]
fn final_contract_finds_the_first_namer_and_the_doubles() {
    let calls: Vec<Call> = ["1H", "P", "2H", "X", "P", "P"]
        .iter()
        .map(|c| parse_call(c).unwrap())
        .collect();
    let c = final_contract(&calls, Direction::West).unwrap();
    assert_eq!(c.text(), "2Hx W");
    assert_eq!(final_contract(&[Call::Pass], Direction::North), None);
}

#[test]
fn deals_meet_the_conditions_and_hold_our_hand() {
    let (p, k) = game_try();
    let cands = vec![
        Candidate::parse("Pass", &p).unwrap(),
        Candidate::contract("4S", &p).unwrap(),
    ];
    let r = simulate(p.clone(), &k, cands, opts(2, 8)).unwrap();
    assert_eq!(r.samples.accepted, 8);
    assert!(r.samples.acceptance > 0.0 && r.samples.acceptance <= 1.0);
    for row in r.per_deal.as_ref().unwrap() {
        let d = Deal::from_pbn(&row.deal).unwrap();
        assert_eq!(d.hand(Direction::North).to_pbn(), p.hand.to_pbn());
        let south = d.hand(Direction::South);
        assert!((6..=10).contains(&south.hcp()));
        let spades = south.suit_length(bridge_types::Suit::Spades);
        assert!((3..=4).contains(&spades));
        // the static choice against itself is a push
        assert_eq!(row.imps[0], 0.0);
        assert_eq!(row.mp[0], 0.5);
    }
}

#[test]
fn same_seed_same_answer_at_any_thread_count() {
    let (p, k) = game_try();
    let run = |threads| {
        let cands = vec![
            Candidate::parse("Pass", &p).unwrap(),
            Candidate::contract("4S", &p).unwrap(),
            Candidate::contract("3NT:N", &p).unwrap(),
        ];
        let r = simulate(p.clone(), &k, cands, opts(threads, 10)).unwrap();
        serde_json::to_string(&(
            &r.per_deal,
            r.candidates
                .iter()
                .map(|c| (c.score.mean, c.imps.mean, c.imps.se, c.mp.mean))
                .collect::<Vec<_>>(),
            r.samples.generated,
        ))
        .unwrap()
    };
    let one = run(1);
    assert_eq!(one, run(4));
    assert_eq!(one, run(3));
}

#[test]
fn a_second_batch_adds_new_deals() {
    let (p, k) = game_try();
    let cands = vec![
        Candidate::parse("Pass", &p).unwrap(),
        Candidate::contract("4S", &p).unwrap(),
    ];
    let mut sim = Simulation::new(p, &k, cands, opts(2, 4)).unwrap();
    sim.run_batch(4).unwrap();
    sim.run_batch(4).unwrap();
    let r = sim.result();
    assert_eq!(r.samples.accepted, 8);
    assert_eq!(r.samples.batches, 2);
    assert_ne!(r.samples.dealer_seeds[0], r.samples.dealer_seeds[1]);
    let rows = r.per_deal.unwrap();
    for i in 0..4 {
        assert!(!rows[4..].iter().any(|x| x.deal == rows[i].deal));
    }
}

#[test]
fn doubled_if_down_with_p_one_and_none_with_p_zero() {
    let (p, k) = game_try();
    let cands = || {
        vec![
            Candidate::parse("Pass", &p).unwrap(),
            Candidate::contract("6S", &p).unwrap(),
        ]
    };
    let with = |pm| {
        let o = Options {
            p: pm,
            ..opts(2, 6)
        };
        simulate(p.clone(), &k, cands(), o).unwrap()
    };
    let none = with(PModel::None);
    let all = with(PModel::Const(1.0));
    for (a, b) in none
        .per_deal
        .unwrap()
        .iter()
        .zip(all.per_deal.unwrap().iter())
    {
        let t = a.tricks[1].unwrap();
        if t < 12 {
            assert!(b.score[1] < a.score[1], "doubled costs more when down");
        } else {
            assert_eq!(b.score[1], a.score[1]);
        }
    }
}

fn game_try_cands(p: &Position) -> Vec<Candidate> {
    vec![
        Candidate::parse("Pass", p).unwrap(),
        Candidate::contract("4S", p).unwrap(),
    ]
}

#[test]
fn no_deals_is_empty_with_no_best() {
    let (p, mut k) = game_try();
    k[2].hcp = (30, 37); // partner cannot hold it beside our 17
    let o = Options {
        max_generate: 20_000,
        ..opts(2, 5)
    };
    let r = simulate(p.clone(), &k, game_try_cands(&p), o).unwrap();
    assert_eq!(r.samples.accepted, 0);
    assert!(r.empty && r.samples.thin);
    assert_eq!(r.best, None);
    let v = serde_json::to_value(&r).unwrap();
    assert!(v["best"].is_null());
    assert_eq!(v["empty"], true);
    // a sample with deals says neither
    let r = simulate(p.clone(), &game_try().1, game_try_cands(&p), opts(2, 5)).unwrap();
    let v = serde_json::to_value(&r).unwrap();
    assert!(v.get("empty").is_none() && v.get("fallback").is_none());
    assert!(v["best"].is_u64());
}

#[test]
fn a_thin_shown_sample_falls_back_to_the_ranges() {
    let (p, mut k) = game_try();
    // a shown line no deal meets (partner with all 13 spades), ranges fine
    k[2].shown.push("S>=13".into());
    let o = Options {
        max_generate: 30_000,
        ..opts(2, 6)
    };
    let r = simulate(p.clone(), &k, game_try_cands(&p), o.clone()).unwrap();
    let f = r.fallback.as_ref().expect("fell back");
    assert_eq!(f.accepted, 0);
    assert_eq!(f.below, 6);
    assert_eq!(r.condition_mode, ConditionMode::Ranges);
    assert_eq!(r.samples.accepted, 6);
    assert!(!r.empty && r.best.is_some());
    // switched off: the empty shown sample stands
    let off = Options {
        fallback_below: Some(0),
        ..o
    };
    let r = simulate(p.clone(), &k, game_try_cands(&p), off).unwrap();
    assert!(r.fallback.is_none() && r.empty);
}

fn sample_text(r: &SimResult) -> String {
    serde_json::to_string(&(
        &r.per_deal,
        r.candidates
            .iter()
            .map(|c| (c.score.mean, c.imps.mean, c.imps.se, c.mp.mean))
            .collect::<Vec<_>>(),
        r.samples.generated,
        r.samples.accepted,
    ))
    .unwrap()
}

#[test]
fn chunks_deal_the_one_stream_at_any_thread_count() {
    // Chunks of 8 deals, many to a sample: the same deals, order and count
    // as dealer3's own run of the stream (deal_chunk 0), at any threads.
    let (p, k) = game_try();
    let run = |chunk, threads, n, max_generate| {
        let o = Options {
            deal_chunk: chunk,
            max_generate,
            ..opts(threads, n)
        };
        sample_text(&simulate(p.clone(), &k, game_try_cands(&p), o).unwrap())
    };
    let one = run(0, 1, 12, 1_500_000);
    for (chunk, threads) in [(8, 1), (8, 2), (8, 5), (5, 3), (deal::DEFAULT_CHUNK, 4)] {
        assert_eq!(
            one,
            run(chunk, threads, 12, 1_500_000),
            "chunk {chunk}, {threads} threads"
        );
    }
    // a thin sample: every chunk read, the budget counted
    let thin = run(0, 1, 100, 200);
    let o = Options {
        deal_chunk: 16,
        max_generate: 200,
        ..opts(3, 100)
    };
    let r = simulate(p.clone(), &k, game_try_cands(&p), o).unwrap();
    assert!(r.samples.thin && r.samples.generated == 200 && r.samples.accepted < 100);
    for (chunk, threads) in [(16, 1), (16, 4), (7, 3)] {
        assert_eq!(
            thin,
            run(chunk, threads, 100, 200),
            "chunk {chunk}, {threads} threads"
        );
    }
}

#[test]
fn their_explanations_replace_an_ignored_reading() {
    use crate::heard::HeardReport;
    let p = pos("AKJ32.5.AQ4.K932", "1S 2H", "N", "None");
    let mut k: [SeatInfo; 4] = Default::default();
    k[1] = SeatInfo {
        hcp: (8, 16),
        len: [(0, 13), (0, 13), (5, 13), (0, 13)],
        balanced: None,
        shown: vec!["H>=5".into()],
        src: vec![],
    };
    let mut rep = HeardReport::test_one(
        1,
        'E',
        "2H",
        "Michaels: 5+ spades and a 5+ minor",
        "ignored",
    );
    let mut k2 = k.clone();
    apply_their_explanations(&mut k2, &mut rep, Direction::North, TheirExplanations::Off);
    assert_eq!(k2[1].shown, k[1].shown);
    apply_their_explanations(
        &mut k2,
        &mut rep,
        Direction::North,
        TheirExplanations::Ignored,
    );
    assert_eq!(rep.theirs, vec!["E".to_string()]);
    assert_eq!(k2[1].len[2], (0, 13), "our reading's hearts are gone");
    assert!(k2[1].len[3].0 >= 5, "their spades: {:?}", k2[1]);
    // our side is never touched
    let mut rep = HeardReport::test_one(0, 'N', "1S", "5+ spades", "ignored");
    let mut k3 = k.clone();
    apply_their_explanations(&mut k3, &mut rep, Direction::North, TheirExplanations::All);
    assert!(rep.theirs.is_empty());
    let _ = p;
}

#[test]
fn tolerance_widens_only_their_stated_bounds() {
    use crate::heard::{HeardReport, Tolerance};
    let ben = Tolerance {
        profile: "ben".into(),
        hcp: 2,
        length: 1,
    };
    let text = "Bidable suit -- 4-6!C; 6-!D; 5+!H; 3-!S; 13-17 HCP";
    let fresh = || -> [SeatInfo; 4] { Default::default() };
    // no tolerance: the text's own bounds
    let mut rep = HeardReport::test_one(1, 'E', "2H", text, "replaced");
    let mut k = fresh();
    apply_their_explanations(&mut k, &mut rep, Direction::North, TheirExplanations::All);
    assert_eq!(k[1].hcp, (13, 17));
    assert_eq!(k[1].len, [(4, 6), (0, 6), (5, 13), (0, 3)]);
    assert!(rep.tolerance.is_none() && rep.calls[0].tolerated.is_empty());
    // ben: 2 HCP and a card out on each stated bound; open ends stay open
    let mut rep = HeardReport::test_one_with(1, 'E', "2H", text, "replaced", Some(&ben));
    let mut k = fresh();
    apply_their_explanations(&mut k, &mut rep, Direction::North, TheirExplanations::All);
    assert_eq!(k[1].hcp, (11, 19));
    assert_eq!(k[1].len, [(3, 7), (0, 7), (4, 13), (0, 4)]);
    assert!(
        k[1].shown.contains(&"hcp=11..19".to_string()),
        "{:?}",
        k[1].shown
    );
    assert!(!k[1].shown.contains(&"hcp=13..17".to_string()));
    assert_eq!(rep.tolerance.as_ref(), Some(&ben));
    assert!(!rep.calls[0].tolerated.is_empty());
    assert!(
        rep.calls[0].says.contains(&"hcp=13..17".to_string()),
        "says stays the text's"
    );
    // mode off: nothing changes, nothing recorded
    let mut rep = HeardReport::test_one_with(1, 'E', "2H", text, "replaced", Some(&ben));
    let mut k = fresh();
    apply_their_explanations(&mut k, &mut rep, Direction::North, TheirExplanations::Off);
    assert_eq!(k[1].hcp, (0, 37));
    assert!(rep.tolerance.is_none());
    // our partnership's texts are never read, so never widened
    let mut rep = HeardReport::test_one_with(0, 'S', "1H", text, "replaced", Some(&ben));
    let mut k = fresh();
    apply_their_explanations(&mut k, &mut rep, Direction::North, TheirExplanations::All);
    assert_eq!(k[2].hcp, (0, 37));
    assert!(rep.theirs.is_empty() && rep.tolerance.is_none());
}

#[test]
fn tolerance_table_loads() {
    use crate::heard::Tolerance;
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../probes/their-tolerance.json");
    let ben = Tolerance::load(&path, "ben").unwrap();
    assert_eq!((ben.hcp, ben.length), (2, 1));
    let brill = Tolerance::load(&path, "brill").unwrap();
    assert_eq!((brill.hcp, brill.length), (0, 0));
    assert!(Tolerance::load(&path, "gib").is_err());
}

fn src(
    call: usize,
    call_text: &str,
    meaning: &str,
    kind: rbb_engine::ShownKind,
) -> rbb_engine::ShownSrc {
    rbb_engine::ShownSrc {
        call: Some(call),
        call_text: call_text.into(),
        meaning: meaning.into(),
        kind,
    }
}

#[test]
fn the_script_predeals_our_hand_and_pins_a_void() {
    let p = pos("AKJ32.-.AQ54.K932", "", "N", "None");
    let mut k: [SeatInfo; 4] = Default::default();
    k[2].hcp = (6, 37);
    let out = script::script_for(&p, &k, &script::ScriptOptions::default());
    assert!(
        out.text.contains("predeal north SAKJ32, DAQ54, CK932\n"),
        "{}",
        out.text
    );
    assert!(
        out.text
            .contains("condition hearts(north) == 0\n    && south_ranges\n"),
        "{}",
        out.text
    );
    assert!(
        out.text.contains("south_ranges = hcp(south) >= 6\n"),
        "{}",
        out.text
    );
    assert_eq!(out.conditions[2], vec!["hcp(south) >= 6"]);
}

#[test]
fn the_script_names_each_call_and_the_helpers_once() {
    use rbb_engine::ShownKind as K;
    let p = pos("AQT94.JT5..AK432", "1D P 1S P 2S P", "N", "None");
    let mut k: [SeatInfo; 4] = Default::default();
    k[0] = SeatInfo {
        hcp: (10, 15),
        len: [(0, 4), (3, 7), (0, 4), (4, 5)],
        balanced: None,
        shown: vec![
            "hcp>=10".into(),
            "!(balanced, hcp=15..17)".into(),
            "tp(S)<=15".into(),
            "!(hcp>=16)".into(),
        ],
        src: vec![
            src(0, "1D", "opening", K::Shows),
            src(
                0,
                "1D",
                "opening",
                K::Not {
                    call: "1NT".into(),
                    meaning: "15-17 balanced".into(),
                },
            ),
            src(4, "2S", "minimum raise", K::Shows),
            src(
                0,
                "1D",
                "opening",
                K::Not {
                    call: "2C".into(),
                    meaning: "strong".into(),
                },
            ),
        ],
    };
    let out = script::script_for(&p, &k, &script::ScriptOptions::default());
    let t = &out.text;
    for want in [
        "# North, call 1 (1D): opening",
        "north_1D_shows = (hcp(north) >= 10)",
        "north_1D_not_1NT = !((north_bal && (hcp(north) >= 15 && hcp(north) <= 17)))",
        "north_1D_not_2C = ",
        "north_1D = north_1D_shows\n    && north_1D_not_1NT\n    && north_1D_not_2C",
        "# North, call 5 (2S): minimum raise",
        "north_2S = (north_sup_pts_S <= 15)",
        "north_bal = shape(north, any 4333 + any 4432 + any 5332)",
        "    && north_ranges && north_1D && north_2S",
    ] {
        assert!(t.contains(want), "missing {want:?} in\n{t}");
    }
    // each helper once, and the long text is nowhere else
    assert_eq!(t.matches("north_sup_pts_S = ").count(), 1, "{t}");
    assert_eq!(t.matches("(spades(north) == 0 ? 5").count(), 0, "{t}");
    assert!(t.is_ascii(), "{t}");
}
