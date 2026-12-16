//! The grey level on a review: what the review of an auction logs about how
//! much is known, call by call (docs/PRIMITIVES.md 8.1, docs/CONTRACT.md
//! "Grey in the review"). Logging only: no term, no rule and no decision
//! reads it.
//!
//! After each call, for every seat, the whole-hand grey from two views:
//!
//! - **public**: nobody's cards are seen (always);
//! - **seat**: the call's bidder looks at his own hand and the other three
//!   seats (only where his hand is known; his own seat is `None`).
//!
//! The decision greys are the bidder's own (`grey::grey_q` is always from
//! a seat: a decision is mine), asked about his partner's hand, for each
//! decision that *applies* after the call:
//!
//! | name | applies when | strain |
//! |---|---|---|
//! | `game` | no game-level bid has been made yet (nobody's: 3NT, 4M, 5m) | the side's agreed trump, else notrump |
//! | `slam` | nobody has bid above 5, and the side has agreed a trump or a game-level bid has been made | as `game` |
//! | `grand` | the side has agreed a suit and the highest bid is at the 4, 5 or 6 level | that suit |
//! | `stoppers` | the side has agreed no trump, nobody has bid 3NT or more, and some suit the bidder's side has not bid is one he does not stop | the suits his side has not bid |
//!
//! `game` uses the bidder's valuation (`game_points`, `invite_points` for
//! his scoring and vulnerability: the `we.game` cuts), `slam` its slam
//! points. The partner's hand is what the call left known of him
//! (`grey::from_knowledge`).

use std::collections::HashMap;
use std::sync::OnceLock;

use bridge_types::{Call, Hand, ScoringMethod, Strain, Vulnerability};
use serde::Serialize;

use crate::compete::is_game_bid;
use crate::engine::Engine;
use crate::eval::suit_of_strain;
use crate::facts::Facts;
use crate::grey::{self, Baseline, Decision, View};
use crate::knowledge::SeatKnowledge;
use crate::position::side;
use crate::review::ReviewRow;

/// Whole, shape and honours grey, 0..=100.
pub type GreyTriple = [i32; 3];

/// The grey logged after one call.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RowGrey {
    /// Each seat's `[whole, shape, honours]` in the public view, by
    /// `Direction::to_index` (`None`: the knowledge contradicts itself).
    pub public: [Option<GreyTriple>; 4],
    /// The same as the call's bidder sees each seat: `None` for his own
    /// seat and everywhere when his hand is not known.
    pub seat: [Option<GreyTriple>; 4],
    /// The bidder's decision greys (`game`, `slam`, `grand`, `stoppers`)
    /// that apply after the call, each 0..=100. Empty without his hand.
    pub q: std::collections::BTreeMap<String, i32>,
}

fn public_baseline() -> &'static Baseline {
    static B: OnceLock<Baseline> = OnceLock::new();
    B.get_or_init(|| grey::baseline(&View::public()))
}

fn triple(view: &View, base: &Baseline, k: &SeatKnowledge) -> Option<GreyTriple> {
    let hr = grey::from_knowledge(k, view);
    grey::grey(view, base, &hr).map(|g| [g.grey, g.shape, g.honours])
}

/// A result kept while the knowledge it was computed from is unchanged.
type Memo<T> = (SeatKnowledge, T);

impl Engine {
    /// Fill `grey` on every row of a review of `calls` (`rows` is
    /// `review`'s result for them). `hands` are the known hands by
    /// `Direction::to_index`; with none, only the public view is logged.
    pub fn add_grey(
        &self,
        rows: &mut [ReviewRow],
        vul: Vulnerability,
        scoring: ScoringMethod,
        hands: &[Option<Hand>; 4],
    ) {
        let facts: Vec<Option<Facts>> = hands.iter().map(|h| h.as_ref().map(Facts::new)).collect();
        let views: Vec<Option<View>> = facts.iter().map(|f| f.as_ref().map(View::seat)).collect();
        let mut bases: [Option<Baseline>; 4] = [None; 4];
        // Results kept per (viewer, seat) while the seat's knowledge stays.
        let mut memo: HashMap<(usize, usize), Memo<Option<GreyTriple>>> = HashMap::new();
        let mut qmemo: HashMap<(usize, &'static str, i32, i32, i32), Memo<Option<i32>>> =
            HashMap::new();
        let mut highest: Option<(u8, Strain)> = None;
        let mut bid_suits = [[false; 4]; 2];
        let imps = !matches!(scoring, ScoringMethod::Matchpoints | ScoringMethod::BAM);
        for r in rows.iter_mut() {
            let bidder = r.step.caller;
            let b = bidder.to_index();
            if let Call::Bid { level, strain } = r.step.call {
                if highest.is_none_or(|h| (level, strain_rank(strain)) > (h.0, strain_rank(h.1))) {
                    highest = Some((level, strain));
                }
                if let Some(s) = suit_of_strain(strain) {
                    bid_suits[side(bidder)][s] = true;
                }
            }
            let mut g = RowGrey::default();
            // The public view, and the bidder's.
            for (i, k) in r.seats.iter().enumerate() {
                let hit = memo.get(&(4, i)).filter(|m| &m.0 == k);
                g.public[i] = match hit {
                    Some(m) => m.1,
                    None => {
                        let t = triple(&View::public(), public_baseline(), k);
                        memo.insert((4, i), (k.clone(), t));
                        t
                    }
                };
                if i == b {
                    continue;
                }
                let Some(view) = &views[b] else { continue };
                g.seat[i] = match memo.get(&(b, i)).filter(|m| &m.0 == k) {
                    Some(m) => m.1,
                    None => {
                        let base = *bases[b].get_or_insert_with(|| grey::baseline(view));
                        let t = triple(view, &base, k);
                        memo.insert((b, i), (k.clone(), t));
                        t
                    }
                };
            }
            // The bidder's decisions, about his partner.
            if let (Some(me), Some(view)) = (&facts[b], &views[b]) {
                let p = bidder.partner().to_index();
                let pk = &r.seats[p];
                let trump = r.sides[side(bidder)].trump;
                let val = self.valuation(bidder);
                let game = val.game_points(imps, vul.is_vulnerable(bidder));
                let invite = val.invite_points(imps, vul.is_vulnerable(bidder));
                let strain = trump.and_then(suit_of_strain).unwrap_or(4);
                let top = highest;
                let game_made = top.is_some_and(|(l, s)| is_game_bid(l, s));
                let level = top.map_or(0, |t| t.0);
                let suit_trump = trump.and_then(suit_of_strain);
                let mut ask = |name: &'static str, d: Decision, key: (i32, i32, i32)| {
                    let hit = qmemo
                        .get(&(b, name, key.0, key.1, key.2))
                        .filter(|m| &m.0 == pk);
                    let v = match hit {
                        Some(m) => m.1,
                        None => {
                            let hr = grey::from_knowledge(pk, view);
                            let v = grey::grey_q(me, &hr, d).map(|x| x.grey);
                            qmemo.insert((b, name, key.0, key.1, key.2), (pk.clone(), v));
                            v
                        }
                    };
                    if let Some(v) = v {
                        g.q.insert(name.to_string(), v);
                    }
                };
                if !game_made {
                    ask(
                        "game",
                        Decision::Game {
                            strain,
                            threshold: game,
                            invite,
                        },
                        (strain as i32, game, invite),
                    );
                }
                if level <= 5 && (trump.is_some() || game_made) {
                    ask(
                        "slam",
                        Decision::SlamEntry {
                            strain,
                            threshold: val.slam,
                        },
                        (strain as i32, val.slam, 0),
                    );
                }
                if let Some(t) = suit_trump {
                    if (4..=6).contains(&level) {
                        ask("grand", Decision::Grand { trump: t }, (t as i32, 0, 0));
                    }
                }
                let nt3 = top
                    .is_some_and(|(l, s)| (l, strain_rank(s)) >= (3, strain_rank(Strain::NoTrump)));
                if trump.is_none() && !nt3 {
                    let mask = (0..4)
                        .filter(|&s| !bid_suits[side(bidder)][s])
                        .fold(0u8, |m, s| m | 1 << s);
                    let open = (0..4).any(|s| mask >> s & 1 != 0 && !me.stop(s));
                    if open {
                        ask(
                            "stoppers",
                            Decision::Stoppers { suits: mask },
                            (mask as i32, 0, 0),
                        );
                    }
                }
            }
            r.grey = Some(g);
        }
    }
}

/// A strain's place in the bidding order.
fn strain_rank(s: Strain) -> u8 {
    match s {
        Strain::Clubs => 0,
        Strain::Diamonds => 1,
        Strain::Hearts => 2,
        Strain::Spades => 3,
        Strain::NoTrump => 4,
    }
}

/// The grey of a review as text, one line a call.
pub(crate) fn grey_line(g: &RowGrey) -> String {
    let t = |a: &Option<GreyTriple>| match a {
        Some([w, s, h]) => format!("{w}/{s}/{h}"),
        None => "-".to_string(),
    };
    let seats = ['N', 'E', 'S', 'W'];
    let view = |v: &[Option<GreyTriple>; 4]| {
        seats
            .iter()
            .zip(v)
            .map(|(c, x)| format!("{c} {}", t(x)))
            .collect::<Vec<_>>()
            .join("  ")
    };
    let mut out = format!("grey (whole/shape/honours): public {}", view(&g.public));
    if g.seat.iter().any(|x| x.is_some()) {
        out.push_str(&format!(" | bidder {}", view(&g.seat)));
    }
    if !g.q.is_empty() {
        let q: Vec<String> = g.q.iter().map(|(k, v)| format!("{k} {v}")).collect();
        out.push_str(&format!(" | q: {}", q.join(", ")));
    }
    out
}
