//! The oracle study's switch (`Engine::bid_deal_with`, `choose_oracle`) is
//! test-only: off, the auction is the one `bid_deal` bids.

use std::path::Path;

use bridge_card::bbsa;
use bridge_types::{Card, Direction, Hand, ScoringMethod, Vulnerability};
use rbb_engine::Engine;

fn engine() -> Engine {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let card =
        |name: &str| std::fs::read_to_string(root.join(format!("cards/bbsa/{name}.bbsa"))).unwrap();
    let rules = rbb_engine::load_rules(&root.join("pack/pack.json")).unwrap();
    let (ns, _) = bbsa::import(&rules.vocab, &card("21GF-DEFAULT"), None).unwrap();
    let (ew, _) = bbsa::import(&rules.vocab, &card("21GF-GIB"), None).unwrap();
    Engine::new(&ns, &ew, &rules)
}

fn deal(n: u64) -> [Hand; 4] {
    let mut s = 0x2545_F491_4F6C_DD1Du64 ^ (n + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut next = || {
        s ^= s >> 12;
        s ^= s << 25;
        s ^= s >> 27;
        s.wrapping_mul(0x2545_F491_4F6C_DD1D)
    };
    let mut deck: Vec<Card> = (0..52).filter_map(Card::from_index).collect();
    for i in (1..52).rev() {
        deck.swap(i, (next() % (i as u64 + 1)) as usize);
    }
    std::array::from_fn(|h| Hand::from_cards(deck[h * 13..h * 13 + 13].to_vec()))
}

fn calls(a: &rbb_engine::DealAuction) -> Vec<String> {
    a.calls.iter().map(|c| c.step.call.to_pbn()).collect()
}

#[test]
fn oracle_is_off_by_default_and_changes_only_when_asked() {
    assert_eq!(rbb_engine::oracle(), None, "off until a test tool sets it");
    let e = engine();
    let mut differs = 0;
    for n in 0..16 {
        let hands = deal(n);
        let args = (
            Direction::ALL[(n % 4) as usize],
            Vulnerability::None,
            ScoringMethod::IMP,
        );
        let plain = e.bid_deal(&hands, args.0, args.1, args.2, &[], 60).unwrap();
        let off = e
            .bid_deal_with(&hands, args.0, args.1, args.2, &[], 60, None)
            .unwrap();
        assert_eq!(
            calls(&plain),
            calls(&off),
            "board {n}: off is the normal auction"
        );
        let on = e
            .bid_deal_with(&hands, args.0, args.1, args.2, &[], 60, Some(0))
            .unwrap();
        assert!(on.complete, "board {n}: an oracle auction ends");
        differs += (calls(&plain) != calls(&on)) as usize;
    }
    // The switch does something (and only when asked).
    assert!(
        differs > 0,
        "the exact oracle changed no auction in 16 deals"
    );
}
