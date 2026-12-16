//! Layer B: the plan for a strain (docs/TRICK-COUNTER.md 2.2). This file is the **pluggable
//! seam**: the counter hands a [`Plan`] one deal (both N/S hands and one layout of the
//! defenders' cards) and gets back declarer's tricks. [`BaselinePlan`] is the placeholder
//! of stage 1: a deliberately simple count from the suit table, to be replaced by the
//! judgment stage (ruffs, establishment, timing, stoppers, the lead).

use super::deal::Suits;
use super::suit::{Hands, Lead, D, M, W};
use super::{Mode, SuitOracle};

pub const NOTRUMP: usize = 4;

/// One deal for the plan: hands in declarer's frame, `[D, W, M, E]` (declarer, his left-hand
/// opponent, dummy, his right-hand opponent), each per suit (`deal::Suits`).
#[derive(Clone, Debug)]
pub struct PlanDeal {
    pub hands: [Suits; 4],
    /// 0..3 the trump suit (clubs..spades), 4 notrump.
    pub strain: usize,
}

impl PlanDeal {
    /// The defence's quick tricks in suit `s`: the run of top cards it holds (each wins a
    /// trick the moment it gets the lead), no longer than its longest hand.
    pub fn quick(&self, s: usize) -> i32 {
        let theirs = self.hands[W][s] | self.hands[super::suit::E][s];
        let mut n = 0;
        for r in (0..13).rev() {
            if theirs >> r & 1 == 1 {
                n += 1;
            } else if (self.hands[D][s] | self.hands[M][s]) >> r & 1 == 1 {
                break;
            }
        }
        n.min(self.len(W, s).max(self.len(super::suit::E, s)))
    }

    /// The four hands of one suit, `[D, W, M, E]`.
    pub fn suit(&self, s: usize) -> Hands {
        std::array::from_fn(|seat| self.hands[seat][s])
    }
    /// Sure tricks in suit `s`: the run of top cards declarer's side holds, no longer than
    /// its longest hand (cashed without losing the lead).
    pub fn tops(&self, s: usize) -> i32 {
        let ours = self.hands[D][s] | self.hands[M][s];
        let mut n = 0;
        for r in (0..13).rev() {
            if ours >> r & 1 == 1 {
                n += 1;
            } else if (self.hands[W][s] | self.hands[super::suit::E][s]) >> r & 1 == 1 {
                break;
            }
        }
        n.min(self.len(D, s).max(self.len(M, s)))
    }
    pub fn len(&self, seat: usize, s: usize) -> i32 {
        self.hands[seat][s].count_ones() as i32
    }
}

/// What the plan used, for diagnosis (the `parts` of the note): serialised into the
/// benchmark's worst-case list.
#[derive(Clone, Debug, Default)]
pub struct Parts {
    /// Declarer's tricks in each suit played alone with him leading it.
    pub own: [i32; 4],
    /// The defence's tricks in each suit played alone with him leading it.
    pub their: [i32; 4],
    /// The suit the defence led (opening lead) and what that cost against `own`.
    pub lead: Option<usize>,
    pub lead_cost: i32,
    /// Ruffs counted in dummy.
    pub ruffs: i32,
    /// Which count produced the total (see `Formula`).
    pub note: &'static str,
    /// Free text for diagnosis (the declarer plan's components).
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct PlanOut {
    pub tricks: u8,
    pub parts: Parts,
}

/// Everything a plan may ask: the deal, the mode and the suit table.
pub struct PlanCx<'a> {
    pub deal: &'a PlanDeal,
    pub mode: Mode,
    pub oracle: &'a mut SuitOracle,
}

impl PlanCx<'_> {
    /// Declarer's tricks in suit `s` played alone, `lead` on lead first (dd: the double-dummy
    /// value; sd: the PIMC declarer's result on this layout).
    pub fn suit_tricks(&mut self, s: usize, lead: Lead) -> i32 {
        let h = self.deal.suit(s);
        i32::from(self.oracle.tricks(self.mode, h, lead))
    }
    /// The rounds the suit takes alone: the longest hand.
    pub fn rounds(&self, s: usize) -> i32 {
        (0..4).map(|seat| self.deal.len(seat, s)).max().unwrap_or(0)
    }
}

/// A plan: counts declarer's tricks on one layout. Implement this to replace the baseline;
/// the counter, the benchmark and the menu do not change.
pub trait Plan: Sync {
    fn name(&self) -> String;
    fn count(&self, cx: &mut PlanCx<'_>) -> PlanOut;
}

/// How the suit-by-suit counts are combined into a total.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Formula {
    /// The sum of declarer's tricks in the four suits.
    Sum,
    /// Thirteen less the sum of the defence's tricks.
    Complement,
    /// The lesser of the two.
    Min,
    /// A race: the sure tricks (cashed without losing the lead), and the rest only as far as
    /// the defence's immediate tricks leave them when the lead is given up.
    Race,
    /// Like `Race`, but the defence's immediate tricks are only the top cards it holds
    /// (its quick tricks), not every trick it wins in the end.
    Quick,
}

impl Formula {
    pub fn parse(s: &str) -> Option<Formula> {
        match s {
            "sum" => Some(Formula::Sum),
            "complement" => Some(Formula::Complement),
            "min" => Some(Formula::Min),
            "race" => Some(Formula::Race),
            "quick" => Some(Formula::Quick),
            _ => None,
        }
    }
}

/// The stage-1 placeholder: sure tricks and suit-table expectations per suit, trumps drawn,
/// ruffs in dummy counted crudely, the opening lead the only timing it knows. No
/// establishment, entries, stoppers or quick-loser counting. **The judgment stage replaces
/// this**; its score is the floor to beat.
pub struct BaselinePlan {
    pub formula: Formula,
}

impl Default for BaselinePlan {
    fn default() -> Self {
        BaselinePlan {
            formula: Formula::Race,
        }
    }
}

/// The version-1 sd lead (docs/TRICK-COUNTER.md 4.2): the defence leads from its longest side
/// suit (a sequence of honours first), never away from an ace if another suit will do.
pub(crate) fn sd_lead(deal: &PlanDeal) -> Option<usize> {
    let w = &deal.hands[W];
    let mut best: Option<(i32, usize)> = None;
    for s in 0..4 {
        let m = w[s];
        if m == 0 {
            continue;
        }
        let len = m.count_ones() as i32;
        let mut score = 10 * len;
        // Touching honours at the top of the suit (AK, KQ, QJ, JT...) lead well.
        let seq = (7..13)
            .rev()
            .any(|r| m >> r & 1 == 1 && m >> (r - 1) & 1 == 1 && r >= 8);
        if seq {
            score += 25;
        }
        if m >> 12 & 1 == 1 && m >> 11 & 1 == 0 {
            score -= 30; // do not lead away from an unsupported ace
        }
        if s == deal.strain {
            score -= 25; // trump leads are rarer
        }
        if len == 1 {
            score += 5;
        }
        if best.is_none_or(|(b, _)| score > b) {
            best = Some((score, s));
        }
    }
    best.map(|b| b.1)
}

impl Plan for BaselinePlan {
    fn name(&self) -> String {
        format!("baseline/{:?}", self.formula).to_lowercase()
    }

    fn count(&self, cx: &mut PlanCx<'_>) -> PlanOut {
        let deal = cx.deal;
        let trump = deal.strain;
        // Per suit: declarer's tricks when he leads it, and when West leads it first.
        let mut own_d = [0i32; 4];
        let mut own_w = [0i32; 4];
        let mut rounds = [0i32; 4];
        let tops: [i32; 4] = std::array::from_fn(|s| deal.tops(s));
        for s in 0..4 {
            rounds[s] = cx.rounds(s);
            own_d[s] = cx.suit_tricks(s, Lead::Ours);
            own_w[s] = if deal.hands[W][s] != 0 {
                cx.suit_tricks(s, Lead::Seat(W))
            } else {
                own_d[s]
            };
        }
        let total = |lead: Option<usize>, parts: Option<&mut Parts>| -> i32 {
            let mut own = [0i32; 4];
            let mut their = [0i32; 4];
            for s in 0..4 {
                own[s] = if Some(s) == lead { own_w[s] } else { own_d[s] };
                their[s] = rounds[s] - own[s];
            }
            // Ruffs in dummy: in a side suit where dummy has fewer cards than declarer, the
            // rounds after dummy runs out that the defence wins can be ruffed, as far as
            // dummy has trumps to spare (those that do not already win by themselves).
            let mut ruffs = 0;
            if trump < NOTRUMP {
                let d_trumps = deal.len(D, trump);
                let m_trumps = deal.len(M, trump);
                let m_winners = (own[trump] - d_trumps).max(0);
                let spare = (m_trumps - m_winners).max(0);
                let mut want = 0;
                for s in (0..4).filter(|&s| s != trump) {
                    let short = (deal.len(D, s) - deal.len(M, s)).max(0);
                    want += short.min(their[s]);
                }
                ruffs = want.min(spare);
            }
            let sum: i32 = own.iter().sum::<i32>() + ruffs;
            let comp: i32 = 13 - their.iter().sum::<i32>() + ruffs;
            if let Some(p) = parts {
                p.own = own_d;
                p.their = std::array::from_fn(|s| rounds[s] - own_d[s]);
                p.ruffs = ruffs;
            }
            let t = match self.formula {
                Formula::Sum => sum,
                Formula::Complement => comp,
                Formula::Min => sum.min(comp),
                Formula::Quick => {
                    let sure: i32 = (0..4).map(|s| tops[s]).sum::<i32>().min(13);
                    if sum <= sure {
                        sure
                    } else {
                        let q: i32 = (0..4)
                            .map(|s| {
                                if trump < NOTRUMP {
                                    deal.quick(s).min(deal.len(D, s).max(deal.len(M, s)))
                                } else {
                                    deal.quick(s)
                                }
                            })
                            .sum();
                        sure.max(sum.min(13 - q))
                    }
                }
                Formula::Race => {
                    // Sure tricks, then the rest only as the defence's immediate tricks allow.
                    let sure: i32 = (0..4).map(|s| tops[s]).sum::<i32>().min(13);
                    if sum <= sure {
                        sure
                    } else {
                        // What the defence takes if it gets the lead and runs every suit:
                        // in a suit contract only the rounds where declarer's side still has
                        // a card (he ruffs the rest); in notrump all of them.
                        let q: i32 = (0..4)
                            .map(|s| {
                                let led = if deal.hands[W][s] != 0 {
                                    own_w[s]
                                } else {
                                    own_d[s]
                                };
                                let cap = deal.len(D, s).max(deal.len(M, s));
                                (cap - led.min(cap)).max(0)
                            })
                            .sum();
                        sure.max(sum.min(13 - q + ruffs))
                    }
                }
            };
            t.clamp(0, 13)
        };
        // The opening lead.
        let leads: Vec<usize> = (0..4).filter(|&s| deal.hands[W][s] != 0).collect();
        let lead = match cx.mode {
            Mode::Dd => leads.iter().copied().min_by_key(|&s| total(Some(s), None)),
            Mode::Sd => sd_lead(deal),
        };
        let mut parts = Parts::default();
        let none = total(None, None);
        let t = total(lead, Some(&mut parts));
        parts.lead = lead;
        parts.lead_cost = none - t;
        parts.note = "baseline";
        PlanOut {
            tricks: t as u8,
            parts,
        }
    }
}
