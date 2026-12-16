//! The trick counter's arms in the slam benchmark (docs/TRICK-COUNTER.md 7.4): `CounterOdds`,
//! the per-layout plan-error arm and the strain-choice arm. Child of `slam_bench`, so it
//! reads the scorer's private helpers.

use std::collections::HashMap;

use rbb_engine::tricks::{
    self,
    deal::suits_of,
    plan::{Formula, Parts},
    BaselinePlan, DeclarerPlan, Mode, Opts, Samples, Src, SuitOracle, Suits,
};

use super::*;

/// What `score --counter ...` asks for.
#[derive(Clone)]
pub struct CounterCfg {
    pub modes: Vec<Mode>,
    pub levels: Vec<Level>,
    pub samples: usize,
    pub seed: u64,
    pub table: bool,
    pub formula: Formula,
    pub per_layout: bool,
    /// The plan layer by name (`make_plan`).
    pub plan: String,
    /// Smallest |plan - truth| kept in the worst list.
    pub worst_min: i32,
    /// Keep every layout in the worst list (`--counter-worst-all`), not two a strain.
    pub worst_all: bool,
    /// Cached E/W layouts per case id, (east, west) (`--counter-layouts`).
    pub layouts: Option<std::sync::Arc<HashMap<String, Vec<(Suits, Suits)>>>>,
}

/// The half of a case for held-out checks: the parity of its deal number (`s1:2175:EW` is
/// odd, 1).
pub fn case_half(id: &str) -> usize {
    id.split(':')
        .nth(1)
        .and_then(|n| n.parse::<u64>().ok())
        .map_or(0, |n| (n % 2) as usize)
}

/// Read `slam-bench deals` output: per case id the layouts as (east, west).
pub fn read_layouts(path: &Path) -> Result<HashMap<String, Vec<(Suits, Suits)>>> {
    let mut out = HashMap::new();
    for v in read_jsonl(path)? {
        let Some(id) = v["id"].as_str() else { continue };
        let mut ls = Vec::new();
        for d in v["deals"].as_array().into_iter().flatten() {
            let Some(text) = d.as_str() else { continue };
            let body = text.split_once(':').map_or(text, |x| x.1);
            let hs: Vec<&str> = body.split_whitespace().collect();
            if hs.len() != 4 {
                return Err(format!("{}: bad deal {text}", path.display()).into());
            }
            // N E S W from North.
            let e = suits_of(&Facts::new(&hand(hs[1])?));
            let w = suits_of(&Facts::new(&hand(hs[3])?));
            ls.push((e, w));
        }
        out.insert(id.to_string(), ls);
    }
    Ok(out)
}

/// The plan layer a name selects. The judgment stage adds its plan here.
pub fn make_plan(cfg: &CounterCfg) -> Box<dyn tricks::Plan> {
    match cfg.plan.as_str() {
        "baseline" => Box::new(BaselinePlan {
            formula: cfg.formula,
        }),
        other => Box::new(DeclarerPlan::named(other).unwrap_or_default()),
    }
}

impl Level {
    pub fn parse(s: &str) -> Option<Level> {
        Level::ALL
            .into_iter()
            .chain([Level::L6])
            .find(|l| l.name() == s)
    }
}

/// Plan error of one strain on the truth's own layouts (arm `T.L6x`).
#[derive(Clone, Default)]
pub struct PlanErr {
    pub n: usize,
    pub exact: usize,
    pub bias: f64,
    pub abs: f64,
    /// Count by plan - truth, -4..=4 clipped.
    pub hist: [u32; 9],
    /// The plan's tricks over the layouts, as a distribution.
    pub dist: [f64; 14],
    /// The worst layouts: (abs error, index, plan, truth, parts).
    pub worst: Vec<(i32, usize, u8, u8, String)>,
}

#[derive(Default)]
pub struct CaseCounter {
    /// (level, mode, me) -> samples. `me` is 0 North, 1 South, 2 for L6 (either).
    pub samples: HashMap<(&'static str, &'static str, u8), Samples>,
    /// Per-strain plan error (dd), when asked.
    pub layout: [Option<PlanErr>; 5],
}

/// The counter as an odds provider. The counts are made up front (`run_case`, in parallel by
/// the caller) and read here by case id, who decides and level.
pub struct CounterOdds {
    pub mode: Mode,
    pub cases: std::sync::Arc<BTreeMap<String, CaseCounter>>,
}

pub fn strain_key(level: Level, strain: usize) -> &'static str {
    // A static name per (level, strain): "L4/S" etc. Leaked once per pair.
    use std::sync::Mutex;
    static NAMES: Mutex<Vec<((&'static str, usize), &'static str)>> = Mutex::new(Vec::new());
    let mut g = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(x) = g.iter().find(|x| x.0 == (level.name(), strain)) {
        return x.1;
    }
    let s: &'static str =
        Box::leak(format!("{}/{}", level.name(), STRAIN_NAMES[strain]).into_boxed_str());
    g.push(((level.name(), strain), s));
    s
}

impl CounterOdds {
    pub fn samples(&self, id: &str, south: bool, level: Level, strain: usize) -> Option<&Samples> {
        let cc = self.cases.get(id)?;
        if level == Level::L6 {
            cc.samples.get(&(level.name(), self.mode.name(), 2))
        } else {
            cc.samples
                .get(&(strain_key(level, strain), self.mode.name(), u8::from(south)))
        }
    }
}

impl OddsProvider for CounterOdds {
    /// The counter has no level-free answer: `tricks_for`.
    fn tricks(&self, _case: &CaseView, _strain: usize) -> Option<[f64; 14]> {
        None
    }
    fn tricks_for(&self, case: &CaseView, strain: usize, level: Level) -> Option<[f64; 14]> {
        self.samples(case.id, case.south, level, strain)?.dists[strain]
            .as_ref()
            .map(|d| d.p)
    }
}

/// Levels whose partner can be sampled (his lengths exact): the rest play game.
pub fn samplable(level: Level) -> bool {
    matches!(
        level,
        Level::L2 | Level::L3 | Level::L4 | Level::L2R | Level::L4R | Level::L5
    )
}

fn opts(cfg: &CounterCfg, mode: Mode) -> Opts {
    Opts {
        mode,
        samples: cfg.samples,
        seed: cfg.seed,
        use_table: cfg.table,
    }
}

fn parts_text(p: &Parts) -> String {
    format!(
        "own={:?} their={:?} ruffs={} lead={:?} cost={} {} {}",
        p.own, p.their, p.ruffs, p.lead, p.lead_cost, p.note, p.text
    )
}

/// A hand as S.H.D.C text.
fn suits_text(h: &Suits) -> String {
    const R: &[u8; 13] = b"23456789TJQKA";
    (0..4)
        .rev()
        .map(|s| {
            (0..13)
                .rev()
                .filter(|&b| h[s] >> b & 1 == 1)
                .map(|b| R[b] as char)
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join(".")
}

/// All the counter's work for one case.
pub fn run_case(
    cfg: &CounterCfg,
    oracle: &mut SuitOracle,
    case: &Value,
    north: &Facts,
    south: &Facts,
    tables: &[[[u8; 5]; 4]],
) -> CaseCounter {
    let id = case["id"].as_str().unwrap_or("");
    let (ns, ss) = (suits_of(north), suits_of(south));
    let strains = strains_of(north, south);
    let north_declares: [bool; 5] = std::array::from_fn(|st| declarer(north, south, st) == 0);
    let plan = make_plan(cfg);
    let plan = &*plan;
    let mut out = CaseCounter::default();
    for &mode in &cfg.modes {
        let o = opts(cfg, mode);
        for &level in &cfg.levels {
            if level == Level::L6 {
                // Both hands known: counted once, for either decision maker.
                let s = tricks::count_pair(
                    plan,
                    oracle,
                    &Src::Hand(&ns),
                    &Src::Hand(&ss),
                    north_declares,
                    &strains,
                    &o,
                    &format!("{id}|L6"),
                );
                out.samples.insert((level.name(), mode.name(), 2), s);
            } else if samplable(level) {
                for me in [0u8, 1] {
                    for &st in &strains {
                        let (mef, partner, me_suits) = if me == 0 {
                            (north, south, &ns)
                        } else {
                            (south, north, &ss)
                        };
                        let _ = mef;
                        let r = hand_ranges_with(level.clues(), partner, st);
                        let (n_src, s_src) = if me == 0 {
                            (Src::Hand(me_suits), Src::Ranges(&r))
                        } else {
                            (Src::Ranges(&r), Src::Hand(me_suits))
                        };
                        let s = tricks::count_pair(
                            plan,
                            oracle,
                            &n_src,
                            &s_src,
                            north_declares,
                            &[st],
                            &o,
                            &format!("{id}|{}|{me}|{st}", level.name()),
                        );
                        out.samples
                            .insert((strain_key(level, st), mode.name(), me), s);
                    }
                }
            }
        }
    }
    if cfg.per_layout && !tables.is_empty() {
        let cached = cfg.layouts.as_ref().and_then(|m| m.get(id)).cloned();
        let ew: Option<Vec<(Suits, Suits)>> = match cached {
            Some(v) => Some(v),
            None => accepted_deals(case, tables.len(), 50 * tables.len())
                .ok()
                .map(|(deals, _)| {
                    deals
                        .iter()
                        .map(|d| {
                            (
                                suits_of(&Facts::new(&d.east)),
                                suits_of(&Facts::new(&d.west)),
                            )
                        })
                        .collect()
                }),
        };
        if let Some(deals) = ew {
            for &st in &strains {
                let d = declarer(north, south, st);
                let mut pe = PlanErr::default();
                for (i, &(e, w)) in deals.iter().enumerate().take(tables.len()) {
                    let pd = if d == 0 {
                        tricks::frame(st, &ns, &ss, &e, &w)
                    } else {
                        tricks::frame(st, &ss, &ns, &w, &e)
                    };
                    let r = tricks::plan_on(plan, oracle, &pd, Mode::Dd);
                    let truth = tables[i][d][st];
                    let diff = i32::from(r.tricks) - i32::from(truth);
                    pe.n += 1;
                    pe.exact += usize::from(diff == 0);
                    pe.bias += f64::from(diff);
                    pe.abs += f64::from(diff.abs());
                    pe.hist[(diff.clamp(-4, 4) + 4) as usize] += 1;
                    pe.dist[r.tricks as usize] += 1.0;
                    if cfg.worst_all || diff.abs() >= cfg.worst_min.max(1) {
                        let text = format!(
                            "{} | E {} W {}",
                            parts_text(&r.parts),
                            suits_text(&e),
                            suits_text(&w)
                        );
                        pe.worst.push((diff.abs(), i, r.tricks, truth, text));
                    }
                }
                if !cfg.worst_all {
                    pe.worst.sort_by(|a, b| b.0.cmp(&a.0));
                    pe.worst.truncate(2);
                }
                for x in pe.dist.iter_mut() {
                    *x /= pe.n.max(1) as f64;
                }
                out.layout[st] = Some(pe);
            }
        }
    }
    out
}

/// The strain-choice arm (docs/TRICK-COUNTER.md 3, Rick 2026-12-16): over the counter's
/// paired layouts, the best (level, strain) of every strain's menu against the primary
/// strain's game by the fixed declarer, per scoring; then priced on the truth
/// (`bid_score`). Returns the arms' regrets and the chosen contract per scoring.
pub struct Choice {
    pub p: [f64; 3],
    pub x: [f64; 3],
    pub chosen: [(i32, usize); 3],
}

pub fn strain_choice(
    s: &Samples,
    tables: &[[[u8; 5]; 4]],
    north: &Facts,
    south: &Facts,
    primary: usize,
) -> Option<Choice> {
    let col = |st: usize| s.strains.iter().position(|&x| x == st);
    let pc = col(primary)?;
    if s.tricks.is_empty() {
        return None;
    }
    let mut chosen = [(0i32, 0usize); 3];
    let mut p = [0.0; 3];
    let mut x = [0.0; 3];
    for (i, sc) in Scoring::ALL.into_iter().enumerate() {
        let vul = sc.vul();
        let refl = menu::game_level(primary);
        let mut best = (f64::NEG_INFINITY, (menu::game_level(primary), primary));
        for &st in &s.strains {
            let c = col(st)?;
            for l in menu::menu(st) {
                let ev: f64 = s
                    .tricks
                    .chunks(s.stride)
                    .map(|row| {
                        menu::value(
                            sc,
                            menu::contract_score(l, st, i32::from(row[c]), vul)
                                - menu::contract_score(refl, primary, i32::from(row[pc]), vul),
                        )
                    })
                    .sum::<f64>()
                    / (s.tricks.len() / s.stride) as f64;
                if ev > best.0 + 1e-12 {
                    best = (ev, (l, st));
                }
            }
        }
        chosen[i] = best.1;
        let d = declarer(north, south, best.1 .1);
        let b = bid_score(
            tables,
            north,
            south,
            primary,
            Some((best.1 .0, best.1 .1, d)),
        );
        p[i] = b.p[i];
        x[i] = b.x[i];
    }
    Some(Choice { p, x, chosen })
}
