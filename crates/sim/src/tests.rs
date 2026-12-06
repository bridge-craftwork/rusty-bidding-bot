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
