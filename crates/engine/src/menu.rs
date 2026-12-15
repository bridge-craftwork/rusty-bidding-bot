//! Contracts priced over a distribution of declarer's tricks: the menu, its expected value
//! and the regret of a choice (the slam-odds benchmark, docs/slam-bench/SCORER.md; later
//! `we.game` and `we.sacrifice`). Nothing here reads an auction, a rule or a hand: a strain,
//! a trick distribution (P(t), t = 0..=13) and a scoring.
//!
//! The menu of a strain is its game, the five level, six and seven (Rick 2026-12-15; part
//! scores and doubled contracts come later). Each level is valued against the game in the
//! same strain on the same layout, so the value of a choice needs only the one strain's
//! distribution: IMPs of the score difference, or its sign at matchpoints.

/// Strains as the engine indexes suits (clubs 0, diamonds 1, hearts 2, spades 3), notrump 4.
pub const NOTRUMP: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scoring {
    /// IMPs, not vulnerable.
    ImpNv,
    /// IMPs, vulnerable.
    ImpVul,
    /// Matchpoints (beating the other table: the sign of the difference).
    Mp,
}

impl Scoring {
    pub const ALL: [Scoring; 3] = [Scoring::ImpNv, Scoring::ImpVul, Scoring::Mp];

    pub fn vul(self) -> bool {
        self == Scoring::ImpVul
    }

    pub fn imps(self) -> bool {
        self != Scoring::Mp
    }

    pub fn name(self) -> &'static str {
        match self {
            Scoring::ImpNv => "imp_nv",
            Scoring::ImpVul => "imp_vul",
            Scoring::Mp => "mp",
        }
    }
}

/// Undoubled score for declarer in `level` of `strain` making `tricks`.
pub fn contract_score(level: i32, strain: usize, tricks: i32, vul: bool) -> i32 {
    let need = 6 + level;
    if tricks < need {
        return -(need - tricks) * if vul { 100 } else { 50 };
    }
    let (first, rest) = match strain {
        0 | 1 => (20, 20),
        2 | 3 => (30, 30),
        _ => (40, 30),
    };
    let trick_score = first + rest * (level - 1);
    let game = if trick_score >= 100 {
        if vul {
            500
        } else {
            300
        }
    } else {
        50
    };
    let slam = match (level, vul) {
        (6, false) => 500,
        (6, true) => 750,
        (7, false) => 1000,
        (7, true) => 1500,
        _ => 0,
    };
    trick_score + game + slam + rest * (tricks - need)
}

/// The game level of a strain: 3NT, four of a major, five of a minor.
pub fn game_level(strain: usize) -> i32 {
    match strain {
        0 | 1 => 5,
        2 | 3 => 4,
        _ => 3,
    }
}

/// The menu of a strain, as levels: game, the five level, six, seven (five is the game in a
/// minor).
pub fn menu(strain: usize) -> Vec<i32> {
    let mut m = vec![game_level(strain)];
    for l in 5..=7 {
        if !m.contains(&l) {
            m.push(l);
        }
    }
    m
}

/// The value of a score difference: IMPs, or its sign at matchpoints.
pub fn value(scoring: Scoring, d: i32) -> f64 {
    if scoring.imps() {
        f64::from(crate::slam::imps(d))
    } else {
        f64::from(d.signum())
    }
}

/// The expected value of `level` in `strain` against the game in the same strain, over a
/// distribution of declarer's tricks (`dist[t]` the chance of exactly `t`; it need not sum to
/// one exactly).
pub fn ev(dist: &[f64; 14], strain: usize, level: i32, scoring: Scoring) -> f64 {
    let g = game_level(strain);
    let vul = scoring.vul();
    dist.iter()
        .enumerate()
        .map(|(t, &p)| {
            let t = t as i32;
            p * value(
                scoring,
                contract_score(level, strain, t, vul) - contract_score(g, strain, t, vul),
            )
        })
        .sum()
}

/// The menu's best level for a distribution (the lowest of equal values), and its value.
pub fn best(dist: &[f64; 14], strain: usize, scoring: Scoring) -> (i32, f64) {
    let mut out = (game_level(strain), f64::NEG_INFINITY);
    for l in menu(strain) {
        let v = ev(dist, strain, l, scoring);
        if v > out.1 + 1e-12 {
            out = (l, v);
        }
    }
    out
}

/// What choosing `level` costs against the best of the menu, both valued over the true
/// distribution: 0 is ideal, never negative.
pub fn regret(truth: &[f64; 14], strain: usize, level: i32, scoring: Scoring) -> f64 {
    let (_, b) = best(truth, strain, scoring);
    (b - ev(truth, strain, level, scoring)).max(0.0)
}

/// The distribution today's Layer 1 output stands for (`slam::trick_odds`): thirteen with
/// `p13`, twelve with `p12 - p13`, eleven with `p11 - p12`, and the rest at ten.
pub fn lumped(p11: f64, p12: f64, p13: f64) -> [f64; 14] {
    let mut d = [0.0; 14];
    d[13] = p13;
    d[12] = (p12 - p13).max(0.0);
    d[11] = (p11 - p12).max(0.0);
    d[10] = (1.0 - p11).max(0.0);
    d
}

/// The chance of `tricks` or more.
pub fn at_least(dist: &[f64; 14], tricks: usize) -> f64 {
    dist[tricks.min(13)..].iter().sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_match_the_table() {
        assert_eq!(contract_score(3, NOTRUMP, 9, false), 400);
        assert_eq!(contract_score(3, NOTRUMP, 10, true), 630);
        assert_eq!(contract_score(6, NOTRUMP, 12, false), 990);
        assert_eq!(contract_score(7, NOTRUMP, 13, true), 2220);
        assert_eq!(contract_score(4, 3, 10, false), 420);
        assert_eq!(contract_score(5, 1, 11, true), 600);
        assert_eq!(contract_score(6, 3, 12, true), 1430);
        assert_eq!(contract_score(6, 3, 11, true), -100);
        assert_eq!(contract_score(5, 0, 12, false), 420);
        assert_eq!(menu(3), vec![4, 5, 6, 7]);
        assert_eq!(menu(0), vec![5, 6, 7]);
        assert_eq!(menu(NOTRUMP), vec![3, 5, 6, 7]);
    }

    #[test]
    fn the_best_choice_has_no_regret() {
        // Twelve tricks seven times in ten: six; eleven the rest.
        let mut d = [0.0; 14];
        d[12] = 0.7;
        d[11] = 0.3;
        for s in Scoring::ALL {
            let (l, _) = best(&d, 3, s);
            assert_eq!(l, 6, "{s:?}");
            assert_eq!(regret(&d, 3, 6, s), 0.0);
            assert!(regret(&d, 3, 4, s) > 0.0);
            assert!(regret(&d, 3, 7, s) > 0.0);
        }
        // Five fails whenever six does (Rick's 5D-6D case): six at 45% beats five, where a
        // break-even that takes five as safe (50%) would stop.
        let mut e = [0.0; 14];
        e[12] = 0.45;
        e[10] = 0.55;
        assert_eq!(best(&e, 1, Scoring::ImpNv).0, 6);
        let l = lumped(0.9, 0.6, 0.1);
        assert!((l.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        assert!((at_least(&l, 12) - 0.6).abs() < 1e-12);
    }
}
