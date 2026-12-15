//! `rbb rescore`: pairs of `compare --json` runs (base, variant) rescored
//! under several yardsticks, sliced by opening, vulnerability, side or
//! scoring (docs/ADOPT.md). It replaces the per-question `audit*.py`
//! scripts: each monkey-patched `errors_p` and re-ran `errors_diff.diff`.
//!
//! Yardsticks (`--yardstick a,b,...`):
//! - `p:NAME` the actor's contract errors p-weighted by the model NAME of
//!   `probes/doubling-p-model.json` (`default`, `brill`, `bba`, `natural`,
//!   `expert-imp`, ...) or `p:one` (taken as doubled), `p=0.03` a constant p;
//! - `ddimps` plain double-dummy IMPs to the actor (actual scores);
//! - `par` the change in distance from par;
//! - `pmake` or `pmake:FILE` expected IMPs under the expert trick-offset
//!   distribution (`--lookup`).
//!
//! `--target dd|expert|both` scores the `p:` yardsticks on DD tricks, on the
//! expert as-played distribution (`--lookup`), or on both.

use std::collections::BTreeMap;
use std::path::PathBuf;

use rayon::prelude::*;

use crate::errors::{
    self, with_pool, Changed, Diff, DiffOpts, Judge, Lookup, PModel, RunBoard, Target,
    DEFAULT_LOOKUP,
};

#[derive(Debug, Clone)]
pub struct RescoreOpts {
    /// (base, variant) run files.
    pub pairs: Vec<(PathBuf, PathBuf)>,
    pub yardsticks: Vec<String>,
    /// `key=value`: open=1N (a trailing `*` matches a prefix), vul=nv|vul,
    /// actor=NS|EW, scoring=..., scenario=...
    pub slices: Vec<String>,
    /// Group the rows by these: vul, actor, scoring, open, scenario.
    pub by: Vec<String>,
    /// `dd`, `expert` or `both`.
    pub target: String,
    pub lookup: PathBuf,
    pub model_file: Option<PathBuf>,
    pub judge: Judge,
    pub json: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq)]
enum Yard {
    P(String),
    DdImps,
    Par,
    PMake(Option<PathBuf>),
}

impl Yard {
    fn parse(s: &str) -> Result<Yard, String> {
        Ok(match s {
            "ddimps" => Yard::DdImps,
            "par" => Yard::Par,
            "pmake" => Yard::PMake(None),
            _ => {
                if let Some(f) = s.strip_prefix("pmake:") {
                    Yard::PMake(Some(f.into()))
                } else if let Some(m) = s.strip_prefix("p:") {
                    Yard::P(m.to_string())
                } else if s.starts_with("p=") {
                    Yard::P(s.to_string())
                } else {
                    return Err(format!(
                        "unknown yardstick {s:?} (p:NAME, p=0.5, ddimps, par, pmake[:FILE])"
                    ));
                }
            }
        })
    }

    fn label(&self) -> String {
        match self {
            Yard::P(m) if m.starts_with("p=") => m.clone(),
            Yard::P(m) => format!("p:{m}"),
            Yard::DdImps => "ddimps".into(),
            Yard::Par => "par".into(),
            Yard::PMake(None) => "pmake".into(),
            Yard::PMake(Some(f)) => format!(
                "pmake:{}",
                f.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            ),
        }
    }
}

/// One (target, yardstick) column of the table.
#[derive(Debug, Clone)]
struct Combo {
    /// `dd`, `expert`, or `-` where the target does not apply.
    target: &'static str,
    yard: Yard,
    label: String,
}

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Cell {
    pub n: usize,
    pub sum: f64,
    pub pairs: Vec<f64>,
    pub halves: [f64; 2],
}

fn slice_ok(c: &Changed, slices: &[(String, String)]) -> bool {
    slices.iter().all(|(k, v)| match k.as_str() {
        "open" => match (&c.opening, v.strip_suffix('*')) {
            (Some(o), Some(prefix)) => o.starts_with(prefix),
            (Some(o), None) => o == v,
            (None, _) => v == "none",
        },
        "vul" => (if c.actor_vul { "vul" } else { "nv" }) == v,
        "actor" => (if c.actor == 0 { "NS" } else { "EW" }) == v,
        "scoring" => c.scoring.as_deref() == Some(v.as_str()),
        "scenario" => &c.scenario == v,
        _ => false,
    })
}

fn group_of(c: &Changed, by: &[String]) -> String {
    if by.is_empty() {
        return "all".into();
    }
    by.iter()
        .map(|d| match d.as_str() {
            "vul" => (if c.actor_vul { "vul" } else { "nv" }).to_string(),
            "actor" => (if c.actor == 0 { "NS" } else { "EW" }).to_string(),
            "scoring" => c.scoring.clone().unwrap_or_else(|| "-".into()),
            "open" => c.opening.clone().unwrap_or_else(|| "none".into()),
            "scenario" => c.scenario.clone(),
            _ => "?".into(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn value(c: &Changed, y: &Yard) -> Option<f64> {
    match y {
        Yard::P(_) => Some(c.gain),
        Yard::DdImps => c.dd_imps.map(|v| v as f64),
        Yard::Par => c.par_gain.map(|v| v as f64),
        Yard::PMake(_) => c.pmake_imps,
    }
}

fn read_opt(path: &Option<PathBuf>) -> Result<Option<String>, String> {
    match path {
        Some(p) => std::fs::read_to_string(p)
            .map(Some)
            .map_err(|e| format!("{}: {e}", p.display())),
        None => Ok(None),
    }
}

pub fn run(o: &RescoreOpts) -> Result<String, String> {
    with_pool(|| run_inner(o))
}

fn run_inner(o: &RescoreOpts) -> Result<String, String> {
    if o.pairs.is_empty() {
        return Err("need BASE VARIANT run files".into());
    }
    let model_json = read_opt(&o.model_file)?;
    let yards: Vec<Yard> = o
        .yardsticks
        .iter()
        .map(|s| Yard::parse(s))
        .collect::<Result<_, _>>()?;
    let slices: Vec<(String, String)> = o
        .slices
        .iter()
        .map(|s| {
            s.split_once('=')
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .ok_or_else(|| format!("slice {s:?} is not key=value"))
        })
        .collect::<Result<_, _>>()?;
    let need_lookup = o.target != "dd" || yards.iter().any(|y| matches!(y, Yard::PMake(_)));
    let expert_lookup = if need_lookup {
        Some(Lookup::load(&o.lookup).map_err(|e| {
            format!("{e} (the expert lookup is internal: {DEFAULT_LOOKUP} in the main checkout, or --lookup)")
        })?)
    } else {
        None
    };
    let targets: Vec<&'static str> = match o.target.as_str() {
        "dd" => vec!["dd"],
        "expert" => vec!["expert"],
        "both" => vec!["dd", "expert"],
        t => return Err(format!("--target {t:?}: dd, expert or both")),
    };
    let mut combos = Vec::new();
    for y in &yards {
        match y {
            Yard::P(_) => {
                for t in &targets {
                    combos.push(Combo {
                        target: t,
                        yard: y.clone(),
                        label: y.label(),
                    });
                }
            }
            _ => combos.push(Combo {
                target: "-",
                yard: y.clone(),
                label: y.label(),
            }),
        }
    }
    // (combo label, target, group) -> cell
    let mut table: BTreeMap<(usize, String), Cell> = BTreeMap::new();
    let np = o.pairs.len();
    for (pi, (bp, vp)) in o.pairs.iter().enumerate() {
        let (base, var): (Vec<RunBoard>, Vec<RunBoard>) = {
            let (a, b) = rayon::join(|| errors::load_run(bp), || errors::load_run(vp));
            (a?, b?)
        };
        let results: Vec<Result<(usize, Vec<Changed>), String>> = combos
            .par_iter()
            .enumerate()
            .map(|(ci, c)| {
                let (pm, target, pmake) = match &c.yard {
                    Yard::P(m) => (
                        PModel::parse(m, model_json.as_deref())?,
                        if c.target == "expert" {
                            Target::Expert(expert_lookup.clone().unwrap())
                        } else {
                            Target::Dd
                        },
                        None,
                    ),
                    Yard::PMake(f) => {
                        let l = match f {
                            Some(f) => Lookup::load(f)?,
                            None => expert_lookup.clone().ok_or("pmake needs the lookup")?,
                        };
                        (PModel::One, Target::Dd, Some(l))
                    }
                    _ => (PModel::One, Target::Dd, None),
                };
                let d: Diff = errors::diff(
                    &base,
                    &var,
                    &DiffOpts {
                        judge: o.judge,
                        pm: &pm,
                        target: &target,
                        pmake: pmake.as_ref(),
                    },
                );
                Ok((ci, d.changed))
            })
            .collect();
        for r in results {
            let (ci, changed) = r?;
            for c in changed {
                if !slice_ok(&c, &slices) {
                    continue;
                }
                let Some(v) = value(&c, &combos[ci].yard) else {
                    continue;
                };
                let cell = table.entry((ci, group_of(&c, &o.by))).or_default();
                if cell.pairs.is_empty() {
                    cell.pairs = vec![0.0; np];
                }
                cell.n += 1;
                cell.sum += v;
                cell.pairs[pi] += v;
                cell.halves[c.half] += v;
            }
        }
    }
    // report
    let mut out = String::new();
    let mut json_rows = Vec::new();
    out.push_str(&format!(
        "rescore: {} pair(s){}{}; judge {}\n",
        np,
        if o.slices.is_empty() {
            String::new()
        } else {
            format!(", slice {}", o.slices.join(" "))
        },
        if o.by.is_empty() {
            String::new()
        } else {
            format!(", by {}", o.by.join(","))
        },
        o.judge.name()
    ));
    out.push_str(&format!(
        "{:<8} {:<14} {:<12} {:>6} {:>9} {:>9} {:>9} {:>9}  pairs\n",
        "target", "yardstick", "group", "n", "per bd", "sum", "even", "odd"
    ));
    let mut by_group: BTreeMap<String, Vec<(String, &'static str, f64)>> = BTreeMap::new();
    for ((ci, g), cell) in &table {
        let c = &combos[*ci];
        let per = if cell.n > 0 {
            cell.sum / cell.n as f64
        } else {
            0.0
        };
        out.push_str(&format!(
            "{:<8} {:<14} {:<12} {:>6} {:>+9.3} {:>+9.1} {:>+9.1} {:>+9.1}  [{}]\n",
            c.target,
            c.label,
            g,
            cell.n,
            per,
            cell.sum,
            cell.halves[0],
            cell.halves[1],
            cell.pairs
                .iter()
                .map(|v| format!("{v:+.1}"))
                .collect::<Vec<_>>()
                .join(" / ")
        ));
        by_group.entry(g.clone()).or_default().push((
            format!("{}/{}", c.target, c.label),
            c.target,
            cell.sum,
        ));
        json_rows.push(serde_json::json!({
            "target": c.target, "yardstick": c.label, "group": g,
            "n": cell.n, "sum": cell.sum, "per_board": per,
            "even": cell.halves[0], "odd": cell.halves[1], "pairs": cell.pairs,
        }));
    }
    // verdict: sign stability across yardsticks, per group
    let mut parts = Vec::new();
    let mut stable = 0;
    for (g, v) in &by_group {
        let pos: Vec<&str> = v
            .iter()
            .filter(|x| x.2 > 0.0)
            .map(|x| x.0.as_str())
            .collect();
        let neg: Vec<&str> = v
            .iter()
            .filter(|x| x.2 < 0.0)
            .map(|x| x.0.as_str())
            .collect();
        if pos.is_empty() || neg.is_empty() {
            stable += 1;
        } else {
            parts.push(format!("{g}: + {} | - {}", pos.join(","), neg.join(",")));
        }
    }
    if parts.is_empty() {
        let sign = by_group.values().flatten().map(|x| x.2).sum::<f64>();
        out.push_str(&format!(
            "VERDICT: sign stable across {} yardstick column(s) in all {} group(s) ({})\n",
            combos.len(),
            by_group.len(),
            if sign > 0.0 {
                "positive"
            } else if sign < 0.0 {
                "negative"
            } else {
                "zero"
            }
        ));
    } else {
        out.push_str(&format!(
            "VERDICT: sign stable in {stable}/{} group(s); split: {}\n",
            by_group.len(),
            parts.join("; ")
        ));
    }
    if let Some(p) = &o.json {
        std::fs::write(p, serde_json::to_string_pretty(&json_rows).unwrap())
            .map_err(|e| format!("{}: {e}", p.display()))?;
    }
    Ok(out)
}
