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

/// One layout of the menu's input: its weight, declarer's tricks in the trump strain and, for a
/// minor (Rick 2026-12-16: 3NT is a minor's reference), in notrump on the same layout, and the
/// defenders' holdings the doubling chance reads (`None`: a lumped trick count from the table).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lay {
    pub w: f64,
    pub t: i32,
    pub nt: Option<i32>,
    pub def: Option<crate::doubling::Defenders>,
}

/// Layouts from a distribution of tricks (the table's lumped p11, p12, p13): no notrump count.
pub fn lays_of(dist: &[f64; 14]) -> Vec<Lay> {
    dist.iter()
        .enumerate()
        .filter(|(_, &w)| w > 0.0)
        .map(|(t, &w)| Lay {
            w,
            t: t as i32,
            nt: None,
            def: None,
        })
        .collect()
}

/// What Layer 2 reads under `tuning.slam.worth = menu` (docs/TRICK-COUNTER.md section 14):
/// the layouts over what partner may hold (`now`), the same split by the keycards an ask would
/// find missing (none, one, two or more: each class's share and layouts, `answers`), and with
/// partner at the top of his ranges (`top`); the declaring side's vulnerability and the
/// defenders' (for the doubling chance and a doubled score). Weights within each list sum to
/// one. From the counter's layouts, or the table's p11, p12 and p13 lumped.
#[derive(Debug, Clone)]
pub struct WorthInput {
    pub now: Vec<Lay>,
    pub answers: [(f64, Vec<Lay>); 3],
    pub top: Vec<Lay>,
    pub vul: bool,
    pub def_vul: bool,
    /// Score a failing slam doubled with the yardstick's chance (always, in the engine; off
    /// in the tests that check the undoubled arithmetic).
    pub doubled: bool,
}

impl WorthInput {
    /// Every layout carries a notrump count (the counter counted 3NT beside a minor).
    fn has_nt(&self) -> bool {
        let all = |l: &[Lay]| !l.is_empty() && l.iter().all(|x| x.nt.is_some());
        all(&self.now)
            && all(&self.top)
            && self
                .answers
                .iter()
                .all(|(_, l)| l.iter().all(|x| x.nt.is_some()))
    }
}

/// A contract on the menu: a level in the trump strain, or in notrump (3NT beside a minor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Con {
    pub level: i32,
    pub nt: bool,
}

impl Con {
    fn trump(level: i32) -> Con {
        Con { level, nt: false }
    }
}

/// Declarer's score in `level` of `strain` on `tricks`, doubled when `dbl`.
pub fn score(level: i32, strain: usize, tricks: i32, vul: bool, dbl: bool) -> i32 {
    let need = 6 + level;
    if !dbl || tricks >= need {
        // Making doubled contracts never enter the menu.
        return contract_score(level, strain, tricks, vul);
    }
    let down = need - tricks;
    let mut pen = 0;
    for k in 1..=down {
        pen += match (vul, k) {
            (false, 1) => 100,
            (false, 2 | 3) => 200,
            (true, 1) => 200,
            _ => 300,
        };
    }
    -pen
}

/// The strain and declarer's tricks of a contract on a layout.
fn on(con: Con, strain: usize, l: &Lay) -> (usize, i32) {
    if con.nt {
        (NOTRUMP, l.nt.unwrap_or(l.t))
    } else {
        (strain, l.t)
    }
}

/// The doubling chance of a contract failing on a layout: a failing slam is doubled with the
/// yardstick's p (Rick 2026-12-16: scored as the yardstick scores it, TOOLS 2.2); below six,
/// undoubled.
fn p_double(con: Con, strain: usize, l: &Lay, input: &WorthInput) -> f64 {
    let (st, t) = on(con, strain, l);
    let ut = 6 + con.level - t;
    if !input.doubled || con.level < 6 || ut <= 0 {
        return 0.0;
    }
    crate::doubling::p(
        con.level,
        st == NOTRUMP,
        ut,
        input.vul,
        input.def_vul,
        l.def.as_ref(),
    )
}

/// The value of `con` against `reference` on one layout, each side's failing slam doubled with
/// its chance p.
fn value_on(
    con: Con,
    reference: Con,
    strain: usize,
    l: &Lay,
    input: &WorthInput,
    scoring: Scoring,
) -> f64 {
    let (p, q) = (
        p_double(con, strain, l, input),
        p_double(reference, strain, l, input),
    );
    let (s1, t1) = on(con, strain, l);
    let (s2, t2) = on(reference, strain, l);
    let mut v = 0.0;
    for (ours, wo) in [(false, 1.0 - p), (true, p)] {
        if wo == 0.0 {
            continue;
        }
        for (theirs, wt) in [(false, 1.0 - q), (true, q)] {
            if wt == 0.0 {
                continue;
            }
            let d = score(con.level, s1, t1, input.vul, ours)
                - score(reference.level, s2, t2, input.vul, theirs);
            v += wo * wt * value(scoring, d);
        }
    }
    v
}

/// The expected value of `con` against the `reference` contract (the other table's), when
/// partner corrects a stop below `target` to `target` in the trump strain with chance `c` on
/// the layouts where `target` makes (the break-even's `c`: he corrects a wrong stop, never a
/// right one).
#[allow(clippy::too_many_arguments)]
pub fn ev_corrected(
    lays: &[Lay],
    strain: usize,
    con: Con,
    reference: Con,
    target: i32,
    c: f64,
    input: &WorthInput,
    scoring: Scoring,
) -> f64 {
    lays.iter()
        .map(|l| {
            let v = value_on(con, reference, strain, l, input, scoring);
            if con.level < target && c > 0.0 && l.t >= 6 + target {
                let up = value_on(Con::trump(target), reference, strain, l, input, scoring);
                l.w * ((1.0 - c) * v + c * up)
            } else {
                l.w * v
            }
        })
        .sum()
}

/// The best of `menu` (the first of equal values) with partner's correction, and its value,
/// against the first of them.
fn choose(
    lays: &[Lay],
    strain: usize,
    menu: &[Con],
    target: i32,
    c: f64,
    input: &WorthInput,
    scoring: Scoring,
) -> (Con, f64) {
    let reference = menu[0];
    let mut out = (menu[0], f64::NEG_INFINITY);
    for &con in menu {
        let v = ev_corrected(lays, strain, con, reference, target, c, input, scoring);
        if v > out.1 + 1e-12 {
            out = (con, v);
        }
    }
    out
}

/// Layer 2 from the menu (`tuning.slam.worth = menu`): is `target` (6, a small slam; 7, a grand)
/// in `strain` worth bidding now, worth asking for, worth it only at partner's top, or not.
///
/// - The choice now is among the menu's contracts: game, five, six and seven for a small slam in
///   a major; 3NT, five, six and seven in a minor when the layouts count notrump (Rick
///   2026-12-16: the minor ask is weighed against the 3NT on offer; the table has no notrump
///   count, so its minor menu starts at five); six and seven for a grand (decided over the
///   small slam, as the break-even of seven over six is). Each is valued against the first of
///   them, the other table's contract (at IMPs the reference matters, the scale is not
///   linear). A failing slam, ours or the other table's, is doubled with the yardstick's
///   chance p. *Yes* when the best is `target` or higher in the trump strain.
/// - *Ask* (before partner has answered): each class of keycards missing plays the contract the
///   rules bid after the answer (`slam::ask_contract`: six with at most one missing, else five;
///   for a grand seven with none, else six; Rick 2026-12-16), and the mean over the classes
///   beats the best now.
/// - *Try*: the best contract at partner's top is `target` or higher.
///
/// `c` is the chance partner corrects a wrong stop (`ev_corrected`).
pub fn worth(
    target: i32,
    strain: usize,
    scoring: Scoring,
    c: f64,
    input: &WorthInput,
    asked: bool,
) -> crate::slam::Worth {
    use crate::slam::Worth;
    let minor = strain < 2;
    let now: Vec<Con> = if target >= 7 {
        vec![Con::trump(6), Con::trump(7)]
    } else if minor && input.has_nt() {
        std::iter::once(Con { level: 3, nt: true })
            .chain(menu(strain).into_iter().map(Con::trump))
            .collect()
    } else {
        menu(strain).into_iter().map(Con::trump).collect()
    };
    let reference = now[0];
    let is_slam = |con: Con| !con.nt && con.level >= target;
    let (best, best_v) = choose(&input.now, strain, &now, target, c, input, scoring);
    if is_slam(best) {
        return Worth::Yes;
    }
    if !asked {
        let wsum: f64 = input.answers.iter().map(|a| a.0).sum();
        if wsum > 0.0 {
            let asked_v: f64 = input
                .answers
                .iter()
                .enumerate()
                .map(|(k, (w, lays))| {
                    let (fin, _) = crate::slam::ask_contract(target, minor, k);
                    w * ev_corrected(
                        lays,
                        strain,
                        Con::trump(fin),
                        reference,
                        target,
                        c,
                        input,
                        scoring,
                    )
                })
                .sum::<f64>()
                / wsum;
            if asked_v > best_v + 1e-9 {
                return Worth::Ask;
            }
        }
    }
    if is_slam(choose(&input.top, strain, &now, target, c, input, scoring).0) {
        Worth::Try
    } else {
        Worth::No
    }
}

/// The scoring the menu values a decision by: IMPs at the bidder's vulnerability, or
/// matchpoints (the sign of a difference between two levels on the same layout does not
/// depend on vulnerability).
pub fn scoring_of(imps: bool, vul: bool) -> Scoring {
    match (imps, vul) {
        (false, _) => Scoring::Mp,
        (true, false) => Scoring::ImpNv,
        (true, true) => Scoring::ImpVul,
    }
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
    /// The answers as (share, distribution) by keycards missing: none, one, two or more.
    /// Nobody vulnerable, nothing doubled (the tests that need either set it).
    fn input(now: [f64; 14], answers: &[(f64, [f64; 14])], top: [f64; 14]) -> WorthInput {
        let mut a: [(f64, Vec<Lay>); 3] = Default::default();
        for (k, (w, d)) in answers.iter().enumerate() {
            a[k] = (*w, lays_of(d));
        }
        WorthInput {
            now: lays_of(&now),
            answers: a,
            top: lays_of(&top),
            vul: false,
            def_vul: false,
            doubled: false,
        }
    }

    #[test]
    fn worth_from_the_menu() {
        use crate::slam::Worth;
        // Twelve tricks seven times in ten: six now.
        let mut d = [0.0; 14];
        d[12] = 0.7;
        d[10] = 0.3;
        let i = input(d, &[(1.0, d)], d);
        for s in Scoring::ALL {
            assert_eq!(worth(6, 3, s, 0.0, &i, false), Worth::Yes, "{s:?}");
        }
        // Twelve 45 times in a hundred, eleven the rest: not now. An ask that sorts the
        // layouts (twelve always with none missing, eleven with two missing, where the rules
        // stop in five) pays; one that tells nothing does not.
        let (mut make, mut fail) = ([0.0; 14], [0.0; 14]);
        make[12] = 1.0;
        fail[11] = 1.0;
        let mut mix = [0.0; 14];
        mix[12] = 0.45;
        mix[11] = 0.55;
        let sorts = input(mix, &[(0.45, make), (0.0, mix), (0.55, fail)], mix);
        // When the second class makes only ten, five goes down there and the ask loses.
        let mut ten = [0.0; 14];
        ten[10] = 1.0;
        let mut mix10 = [0.0; 14];
        mix10[12] = 0.45;
        mix10[10] = 0.55;
        let costly = input(mix10, &[(0.45, make), (0.0, mix10), (0.55, ten)], mix10);
        assert_eq!(worth(6, 3, Scoring::ImpNv, 0.0, &costly, false), Worth::No);
        // The rules bid six with one keycard missing (Rick 2026-12-16: the continuation is
        // what the rules bid), so an ask whose eleven-trick layouts fall in that class loses
        // where its best level per class (five) would have won.
        let one_missing = input(mix, &[(0.45, make), (0.55, fail)], mix);
        assert_eq!(
            worth(6, 3, Scoring::ImpNv, 0.0, &one_missing, false),
            Worth::No
        );
        assert_eq!(worth(6, 3, Scoring::ImpNv, 0.0, &sorts, false), Worth::Ask);
        // Once asked, no second ask: at his top it is the same, so no.
        assert_eq!(worth(6, 3, Scoring::ImpNv, 0.0, &sorts, true), Worth::No);
        let blind = input(mix, &[(0.0, mix), (0.0, mix), (1.0, mix)], mix);
        assert_eq!(worth(6, 3, Scoring::ImpNv, 0.0, &blind, false), Worth::No);
        // At his top twelve always: try.
        let top = input(mix, &[(0.0, mix), (0.0, mix), (1.0, mix)], make);
        assert_eq!(worth(6, 3, Scoring::ImpNv, 0.0, &top, false), Worth::Try);
        // The grand is decided over six: thirteen three times in four (p* of seven over six is
        // 17 / 30 vulnerable). Against game it would not be: 2210 - 710 is 17 IMPs, 1460 - 710
        // is 13, and down one costs 26 from six's 13.
        let mut g = [0.0; 14];
        g[13] = 0.75;
        g[12] = 0.25;
        let mut gi = input(g, &[(1.0, g)], g);
        gi.vul = true;
        assert_eq!(worth(7, 3, Scoring::ImpVul, 0.0, &gi, false), Worth::Yes);
        assert_eq!(worth(6, 3, Scoring::ImpVul, 0.0, &gi, false), Worth::Yes);
    }

    /// With the table's lumped distribution and two levels to choose from, the menu's "yes"
    /// is the break-even's: six over game in a major at c = 0 is the same comparison as six
    /// over five (game and five both score the eleventh trick the same).
    #[test]
    fn the_menu_agrees_with_the_break_even_on_a_lumped_major() {
        use crate::slam::{p_star, stakes, Worth};
        for vul in [false, true] {
            let st = stakes(6, false, vul, true);
            let ps = p_star(st, 0.0);
            for p12 in [ps - 0.02, ps + 0.02] {
                let d = lumped(1.0, p12, 0.0);
                let mut i = input(d, &[], d);
                i.vul = vul;
                let w = worth(6, 3, scoring_of(true, vul), 0.0, &i, true);
                assert_eq!(w == Worth::Yes, p12 >= ps, "vul {vul} p12 {p12} p* {ps}");
            }
        }
    }

    /// A partner who corrects a wrong stop makes stopping cheaper, as `c` does in p*.
    #[test]
    fn correction_favours_the_stop() {
        use crate::slam::Worth;
        let mut d = [0.0; 14];
        d[12] = 0.6;
        d[11] = 0.4;
        let i = input(d, &[], d);
        assert_eq!(worth(6, 3, Scoring::ImpNv, 0.0, &i, true), Worth::Yes);
        assert_eq!(worth(6, 3, Scoring::ImpNv, 0.9, &i, true), Worth::No);
        // Always corrected, the stop is worth six's making layouts without its failing ones.
        let e = ev_corrected(
            &i.now,
            3,
            Con::trump(4),
            Con::trump(4),
            6,
            1.0,
            &i,
            Scoring::ImpNv,
        );
        assert!((e - 0.6 * 11.0).abs() < 1e-12, "{e}");
    }

    /// A failing slam doubled with the yardstick's p (Rick 2026-12-16) costs more than
    /// undoubled, and the doubled score is the table's.
    #[test]
    fn a_failing_slam_is_doubled_with_p() {
        assert_eq!(score(6, 3, 11, false, true), -100);
        assert_eq!(score(6, 3, 9, false, true), -500);
        assert_eq!(score(6, 3, 10, true, true), -500);
        assert_eq!(score(6, 3, 8, true, true), -1100);
        assert_eq!(score(6, 3, 12, true, true), 1430);
        // Twelve tricks 55 times in a hundred, ten the rest. Six down two against 4S making:
        // -100 - 420 is 11 IMPs, doubled -300 - 420 is 12; so doubling with p costs 0.45 p.
        let mut d = [0.0; 14];
        d[12] = 0.55;
        d[10] = 0.45;
        let plain = input(d, &[], d);
        let mut i = plain.clone();
        i.doubled = true;
        let undoubled = ev_corrected(
            &plain.now,
            3,
            Con::trump(6),
            Con::trump(4),
            6,
            0.0,
            &plain,
            Scoring::ImpNv,
        );
        let doubled = ev_corrected(
            &i.now,
            3,
            Con::trump(6),
            Con::trump(4),
            6,
            0.0,
            &i,
            Scoring::ImpNv,
        );
        let p = crate::doubling::p(6, false, 2, false, false, None);
        assert!(p > 0.0 && p < 1.0);
        assert!(
            (undoubled - doubled - 0.45 * p).abs() < 1e-9,
            "{undoubled} {doubled} {p}"
        );
        // Game does not fail here and is never doubled: its value is the same either way.
        let g0 = ev_corrected(
            &plain.now,
            3,
            Con::trump(4),
            Con::trump(4),
            6,
            0.0,
            &plain,
            Scoring::ImpNv,
        );
        let g1 = ev_corrected(
            &i.now,
            3,
            Con::trump(4),
            Con::trump(4),
            6,
            0.0,
            &i,
            Scoring::ImpNv,
        );
        assert_eq!(g0, g1);
    }

    /// A minor's menu with notrump counted starts at 3NT (Rick 2026-12-16): an ask that the
    /// diamond menu alone would take loses when 3NT makes where five diamonds is the floor.
    #[test]
    fn a_minor_weighs_the_ask_against_three_notrump() {
        use crate::slam::Worth;
        // Diamonds: twelve tricks with none missing (10%), ten with two missing (90%), where
        // the ask stops in five.
        let mk = |t: i32, nt: Option<i32>, w: f64| Lay {
            w,
            t,
            nt,
            def: None,
        };
        let with = |nt: Option<i32>| {
            let now = vec![mk(12, nt, 0.1), mk(10, nt, 0.9)];
            WorthInput {
                answers: [
                    (0.1, vec![mk(12, nt, 1.0)]),
                    (0.0, Vec::new()),
                    (0.9, vec![mk(10, nt, 1.0)]),
                ],
                top: now.clone(),
                now,
                vul: false,
                def_vul: false,
                doubled: false,
            }
        };
        // Against five diamonds (no notrump count) the ask gains: six where it makes, five
        // down one where the other table is down one too.
        assert_eq!(
            worth(6, 1, Scoring::ImpNv, 0.0, &with(None), false),
            Worth::Ask
        );
        // 3NT making everywhere: the ask's five diamonds down one costs 10 IMPs nine times in
        // ten against it.
        assert_eq!(
            worth(6, 1, Scoring::ImpNv, 0.0, &with(Some(9)), false),
            Worth::No
        );
        // 3NT failing (eight tricks): five diamonds is no worse, the ask pays again.
        assert_eq!(
            worth(6, 1, Scoring::ImpNv, 0.0, &with(Some(8)), false),
            Worth::Ask
        );
    }
}
