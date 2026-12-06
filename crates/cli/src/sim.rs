//! `rbb sim`: simulate a decision (docs/SIM.md). The engine supplies what
//! the auction has shown about every seat; `rbb_sim` deals, solves and
//! scores. JSON out; `--batch` reads positions as JSON lines.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rbb_sim::{Candidate, ConditionMode, FittedModel, Options, PModel, Play, Position, SeatInfo};

use crate::Result;

/// What every position of a run shares.
pub struct SimArgs {
    pub contracts: Option<String>,
    pub calls: Option<String>,
    pub static_choice: usize,
    pub deals: usize,
    pub generate: usize,
    pub threads: usize,
    pub seed: Option<u64>,
    pub dealer_seed: Option<u32>,
    pub conditions: String,
    pub referee: String,
    pub spread: Option<PathBuf>,
    pub p: String,
    pub p_model_file: Option<PathBuf>,
    pub per_deal: bool,
    pub print_script: bool,
}

/// The first of `rel` found in this directory or an ancestor, or in the
/// main checkout of this git repository (a worktree's `.rbb-cache` is
/// usually empty).
fn find_up(rel: &str) -> Option<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        dirs.extend(cwd.ancestors().map(Path::to_path_buf));
    }
    if let Ok(out) = std::process::Command::new("git")
        .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .output()
    {
        let common = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if let Some(main) = Path::new(&common).parent() {
            dirs.push(main.to_path_buf());
        }
    }
    dirs.into_iter().map(|d| d.join(rel)).find(|p| p.exists())
}

/// The referee's real-play table: `--spread`, `$RBB_SPREAD_TABLE`, or
/// `.rbb-cache/declarer-dd/expert.json` (expert_delta.py's output; never
/// committed: bridge_deals_db has no licence).
fn spread_path(given: Option<&Path>) -> Result<PathBuf> {
    if let Some(p) = given {
        return Ok(p.to_path_buf());
    }
    if let Ok(p) = std::env::var("RBB_SPREAD_TABLE") {
        return Ok(PathBuf::from(p));
    }
    find_up(".rbb-cache/declarer-dd/expert.json").ok_or_else(|| {
        "no real-play spread table: give --spread FILE (expert_delta.py's JSON) or set \
         RBB_SPREAD_TABLE, or score at double dummy with --referee dd"
            .into()
    })
}

pub fn play(a: &SimArgs) -> Result<Play> {
    match a.referee.as_str() {
        "dd" => Ok(Play::Dd),
        "real" => {
            let path = spread_path(a.spread.as_deref())?;
            Ok(Play::Real(Arc::new(rbb_sim::Spread::load(&path)?)))
        }
        other => Err(format!("--referee must be real or dd, not {other:?}").into()),
    }
}

pub fn p_model(a: &SimArgs) -> Result<PModel> {
    let p = a.p.as_str();
    if p == "none" {
        return Ok(PModel::None);
    }
    if p == "band" {
        return Ok(PModel::Band);
    }
    if let Some(v) = p.strip_prefix("const:") {
        let x: f64 = v
            .parse()
            .ok()
            .filter(|x| (0.0..=1.0).contains(x))
            .ok_or("--p const:P takes P from 0 to 1")?;
        return Ok(PModel::Const(x));
    }
    if p == "model" || p.starts_with("model:") {
        let profile = p.strip_prefix("model:").unwrap_or("default");
        let path = match &a.p_model_file {
            Some(f) => f.clone(),
            None => find_up("probes/doubling-p-model.json")
                .ok_or("no probes/doubling-p-model.json here: give --p-model-file")?,
        };
        return Ok(PModel::Fitted(Arc::new(FittedModel::load(&path, profile)?)));
    }
    Err(format!("--p must be none, band, const:P or model[:PROFILE], not {p:?}").into())
}

fn split(list: &Option<String>) -> Vec<String> {
    list.as_deref()
        .map(|s| {
            s.split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

/// Candidates from `--contracts` (sim_script's specs) then `--calls`.
fn candidates(a: &SimArgs, pos: &Position) -> Result<Vec<Candidate>> {
    let mut out = Vec::new();
    for c in split(&a.contracts) {
        out.push(Candidate::contract(&c, pos)?);
    }
    for c in split(&a.calls) {
        out.push(Candidate::call(&c, pos)?);
    }
    if out.is_empty() {
        return Err("give candidates: --contracts 4S,3S and/or --calls Pass,X".into());
    }
    Ok(out)
}

/// Candidates from a batch line: strings (`4S`, `4H:E`, `Pass`, `X`,
/// `call:4S`) or objects `{"call": "4S"}` / `{"contract": "4S:N"}`.
fn json_candidates(
    v: &serde_json::Value,
    pos: &Position,
) -> std::result::Result<Vec<Candidate>, String> {
    let list = v.as_array().ok_or("\"candidates\": an array")?;
    list.iter()
        .map(|c| {
            if let Some(s) = c.as_str() {
                return Candidate::parse(s, pos);
            }
            if let Some(s) = c.get("call").and_then(|x| x.as_str()) {
                return Candidate::call(s, pos);
            }
            if let Some(s) = c.get("contract").and_then(|x| x.as_str()) {
                return Candidate::contract(s, pos);
            }
            Err(format!(
                "candidate {c}: a string, {{\"call\"}} or {{\"contract\"}}"
            ))
        })
        .collect()
}

fn options(a: &SimArgs, play: &Play, p: &PModel) -> Result<Options> {
    Ok(Options {
        deals: a.deals,
        max_generate: a.generate,
        threads: a.threads,
        mode: match a.conditions.as_str() {
            "shown" => ConditionMode::Shown,
            "ranges" => ConditionMode::Ranges,
            other => {
                return Err(format!("--conditions must be shown or ranges, not {other:?}").into())
            }
        },
        seed: a.seed,
        dealer_seed: a.dealer_seed,
        play: play.clone(),
        p: p.clone(),
        static_choice: a.static_choice,
        per_deal: a.per_deal,
        ..Default::default()
    })
}

/// Knowledge given with the position (four seat rows as explain-auction
/// prints them, N E S W), or the engine's.
fn know(
    engine: &rbb_engine::Engine,
    pos: &Position,
    given: Option<&serde_json::Value>,
    meanings: &[String],
) -> std::result::Result<[SeatInfo; 4], String> {
    match given {
        Some(v) => {
            let rows = v
                .as_array()
                .filter(|a| a.len() == 4)
                .ok_or("\"knowledge\": four seat rows, N E S W")?;
            Ok([
                SeatInfo::from_review_json(&rows[0])?,
                SeatInfo::from_review_json(&rows[1])?,
                SeatInfo::from_review_json(&rows[2])?,
                SeatInfo::from_review_json(&rows[3])?,
            ])
        }
        None => Ok(rbb_sim::knowledge(engine, pos, meanings)),
    }
}

fn run_one(
    pos: Position,
    k: [SeatInfo; 4],
    cands: Vec<Candidate>,
    opts: Options,
    print_script: bool,
) -> std::result::Result<serde_json::Value, String> {
    let t = std::time::Instant::now();
    let n = opts.deals;
    let mut sim = rbb_sim::Simulation::new(pos, &k, cands, opts)?;
    if print_script {
        return Ok(serde_json::Value::String(sim.script.clone()));
    }
    sim.run_batch(n)?;
    let mut r = sim.result();
    r.script = Some(sim.script.clone());
    let mut v = serde_json::to_value(&r).map_err(|e| e.to_string())?;
    v["ms"]["wall"] = (t.elapsed().as_secs_f64() * 1000.0).into();
    Ok(v)
}

/// `rbb sim` for one position.
pub fn one(
    engine: &rbb_engine::Engine,
    pos: Position,
    a: &SimArgs,
    meanings: &[String],
    knowledge_file: Option<&Path>,
) -> Result<()> {
    let play = play(a)?;
    let p = p_model(a)?;
    let t = std::time::Instant::now();
    let given = match knowledge_file {
        Some(f) => Some(serde_json::from_str::<serde_json::Value>(&crate::read(f)?)?),
        None => None,
    };
    let k = know(engine, &pos, given.as_ref(), meanings)?;
    let know_ms = t.elapsed().as_secs_f64() * 1000.0;
    let cands = candidates(a, &pos)?;
    let opts = options(a, &play, &p)?;
    let mut v = run_one(pos, k, cands, opts, a.print_script)?;
    if let serde_json::Value::String(s) = &v {
        print!("{s}");
        return Ok(());
    }
    v["ms"]["knowledge"] = know_ms.into();
    println!("{}", serde_json::to_string_pretty(&v)?);
    Ok(())
}

/// `rbb sim --batch`: one JSON line in, one out, in order. Missing fields
/// take the command line's values; the engine, the spread table and the p
/// model load once.
pub fn batch(engine: &rbb_engine::Engine, defaults: [&str; 4], a: &SimArgs) -> Result<()> {
    use std::io::{BufRead, Write};
    let [dealer, vul, scoring, auction] = defaults;
    let play = play(a)?;
    let p = p_model(a)?;
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let parsed: std::result::Result<serde_json::Value, String> =
            serde_json::from_str(&line).map_err(|e| format!("not JSON: {e}"));
        let id = parsed
            .as_ref()
            .ok()
            .and_then(|v| v.get("id").cloned())
            .unwrap_or(serde_json::Value::Null);
        let result = parsed.and_then(|v| {
            let s = |k: &str, d: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or(d).to_string();
            let hand = v
                .get("hand")
                .and_then(|x| x.as_str())
                .ok_or("no \"hand\"")?;
            let pos = Position::parse(
                hand,
                &s("auction", auction),
                &s("dealer", dealer),
                &s("vul", vul),
                &s("scoring", scoring),
                v.get("seat").and_then(|x| x.as_str()),
            )?;
            let meanings: Vec<String> = match v.get("meanings") {
                None | Some(serde_json::Value::Null) => Vec::new(),
                Some(m) => serde_json::from_value(m.clone())
                    .map_err(|e| format!("\"meanings\": an array of strings: {e}"))?,
            };
            let k = know(engine, &pos, v.get("knowledge"), &meanings)?;
            let cands = match v.get("candidates") {
                Some(c) => json_candidates(c, &pos)?,
                None => candidates(a, &pos).map_err(|e| e.to_string())?,
            };
            let mut o = options(a, &play, &p).map_err(|e| e.to_string())?;
            let u = |k: &str| v.get(k).and_then(|x| x.as_u64());
            if let Some(n) = u("deals") {
                o.deals = n as usize;
            }
            if let Some(n) = u("static") {
                o.static_choice = n as usize;
            }
            if let Some(n) = u("seed") {
                o.seed = Some(n);
            }
            if let Some(n) = u("dealer_seed") {
                o.dealer_seed = Some(n as u32);
            }
            if let Some(b) = v.get("per_deal").and_then(|x| x.as_bool()) {
                o.per_deal = b;
            }
            run_one(pos, k, cands, o, false)
        });
        let mut row = match result {
            Ok(v) => v,
            Err(e) => serde_json::json!({ "error": e }),
        };
        if !id.is_null() {
            row["id"] = id;
        }
        writeln!(out, "{}", serde_json::to_string(&row)?)?;
        out.flush()?;
    }
    Ok(())
}
