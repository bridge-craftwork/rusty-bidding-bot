//! `rbb sim`: simulate a decision (docs/SIM.md). The engine supplies what
//! the auction has shown about every seat; `rbb_sim` deals, solves and
//! scores. JSON out; `--batch` reads positions as JSON lines.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rbb_sim::{
    Candidate, ConditionMode, FittedModel, HeardReport, Options, PModel, Play, Position, SeatInfo,
    TheirExplanations, Tolerance,
};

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
    /// Deals per sampler stream (0: one dealer3 stream).
    pub deal_chunk: usize,
    /// Fall back to the ranges below this many accepted deals (None: the
    /// deals asked for; 0: never).
    pub fallback_below: Option<usize>,
    /// dealer3 text ahead of the condition (`predeal`, fragments).
    pub extra: String,
    /// Extra conditions by seat, `N=hcp(north) >= 12`.
    pub seat_extra: Vec<String>,
    pub their_explanations: String,
    /// The tolerance profile for the opponents' texts (None: off).
    pub their_tolerance: Option<String>,
    /// The tolerance table (default probes/their-tolerance.json).
    pub their_tolerance_file: Option<PathBuf>,
}

/// `--extra`: dealer3 text, or `@FILE` for a file's.
pub fn extra_text(v: Option<&str>) -> Result<String> {
    match v {
        None => Ok(String::new()),
        Some(t) => match t.strip_prefix('@') {
            Some(f) => crate::read(Path::new(f)),
            None => Ok(t.to_string()),
        },
    }
}

fn seat_index(s: &str) -> std::result::Result<usize, String> {
    match s.trim().to_ascii_uppercase().as_str() {
        "N" => Ok(0),
        "E" => Ok(1),
        "S" => Ok(2),
        "W" => Ok(3),
        other => Err(format!("seat must be N, E, S or W, not {other:?}")),
    }
}

/// `SEAT=condition` items, by seat N E S W.
fn seat_extra(items: &[String]) -> std::result::Result<[Vec<String>; 4], String> {
    let mut out: [Vec<String>; 4] = Default::default();
    for it in items {
        let (seat, cond) = it.split_once('=').ok_or_else(|| {
            format!("seat condition {it:?}: SEAT=condition, e.g. W=hcp(west) >= 12")
        })?;
        out[seat_index(seat)?].push(cond.trim().to_string());
    }
    Ok(out)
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

/// The tolerance profile `name` from `--their-tolerance-file`, else
/// probes/their-tolerance.json here or in the main checkout.
fn tolerance(a: &SimArgs, name: Option<&str>) -> std::result::Result<Option<Tolerance>, String> {
    let Some(name) = name.filter(|n| !n.is_empty() && *n != "off") else {
        return Ok(None);
    };
    let path = match &a.their_tolerance_file {
        Some(f) => f.clone(),
        None => find_up("probes/their-tolerance.json")
            .ok_or("no probes/their-tolerance.json here: give --their-tolerance-file")?,
    };
    Tolerance::load(&path, name).map(Some)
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
        extra: a.extra.clone(),
        seat_extra: seat_extra(&a.seat_extra)?,
        deal_chunk: a.deal_chunk,
        fallback_below: a.fallback_below,
    })
}

/// Knowledge given with the position (four seat rows as explain-auction
/// prints them, N E S W), or the engine's; with the engine's reading of
/// the opponents' announced texts when there are any (asked of the engine
/// even when the knowledge is given), and the seats `theirs` picks
/// conditioned on their own explanations.
fn know(
    engine: &rbb_engine::Engine,
    pos: &Position,
    given: Option<&serde_json::Value>,
    meanings: &[String],
    theirs: TheirExplanations,
    tol: Option<&Tolerance>,
) -> std::result::Result<([SeatInfo; 4], Option<HeardReport>), String> {
    let heard_only = |k| {
        let some = meanings.iter().any(|t| !t.trim().is_empty());
        let report = if some {
            rbb_sim::knowledge_heard_with(engine, pos, meanings, tol).1
        } else {
            None
        };
        (k, report)
    };
    let (mut k, mut report) = match given {
        Some(v) => {
            let rows = v
                .as_array()
                .filter(|a| a.len() == 4)
                .ok_or("\"knowledge\": four seat rows, N E S W")?;
            heard_only([
                SeatInfo::from_review_json(&rows[0])?,
                SeatInfo::from_review_json(&rows[1])?,
                SeatInfo::from_review_json(&rows[2])?,
                SeatInfo::from_review_json(&rows[3])?,
            ])
        }
        None => rbb_sim::knowledge_heard_with(engine, pos, meanings, tol),
    };
    if let Some(r) = report.as_mut() {
        rbb_sim::apply_their_explanations(&mut k, r, pos.seat, theirs);
    }
    Ok((k, report))
}

/// What a reader of the JSON may miss, said on stderr.
fn notes(v: &serde_json::Value, id: &serde_json::Value) {
    let who = if id.is_null() {
        String::new()
    } else {
        format!(" {id}")
    };
    let s = &v["samples"];
    if let Some(f) = v.get("fallback") {
        eprintln!(
            "rbb sim{who}: {} deals met the shown conditions (fewer than {}): dealt again on the ranges alone",
            f["accepted"], f["below"]
        );
    }
    if v.get("empty").and_then(|x| x.as_bool()) == Some(true) {
        eprintln!(
            "rbb sim{who}: no deal met the conditions in {} looked at: no answer (best is null, the means are not scores)",
            s["generated"]
        );
    }
    if let Some(n) = v["heard"]["ignored"].as_u64().filter(|&n| n > 0) {
        eprintln!(
            "rbb sim{who}: {n} of the opponents' explanations contradict our reading of their calls and were ignored (heard.calls)"
        );
    }
}

fn run_one(
    pos: Position,
    (k, heard): ([SeatInfo; 4], Option<HeardReport>),
    cands: Vec<Candidate>,
    opts: Options,
    print_script: bool,
) -> std::result::Result<serde_json::Value, String> {
    let t = std::time::Instant::now();
    if print_script {
        let sim = rbb_sim::Simulation::new(pos, &k, cands, opts)?;
        return Ok(serde_json::Value::String(sim.script.clone()));
    }
    let mut r = rbb_sim::simulate(pos, &k, cands, opts)?;
    r.heard = heard;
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
    let theirs = TheirExplanations::parse(&a.their_explanations)?;
    let tol = tolerance(a, a.their_tolerance.as_deref())?;
    let k = know(engine, &pos, given.as_ref(), meanings, theirs, tol.as_ref())?;
    let know_ms = t.elapsed().as_secs_f64() * 1000.0;
    let cands = candidates(a, &pos)?;
    let opts = options(a, &play, &p)?;
    let mut v = run_one(pos, k, cands, opts, a.print_script)?;
    if let serde_json::Value::String(s) = &v {
        print!("{s}");
        return Ok(());
    }
    v["ms"]["knowledge"] = know_ms.into();
    notes(&v, &serde_json::Value::Null);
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
    let theirs0 = TheirExplanations::parse(&a.their_explanations)?;
    let tol0 = tolerance(a, a.their_tolerance.as_deref())?;
    let mut tols: std::collections::HashMap<String, Option<Tolerance>> = Default::default();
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
            let theirs = match v.get("their_explanations").and_then(|x| x.as_str()) {
                Some(t) => TheirExplanations::parse(t)?,
                None => theirs0,
            };
            let tol = match v.get("their_tolerance") {
                None | Some(serde_json::Value::Null) => tol0.clone(),
                Some(t) => {
                    let name = t.as_str().ok_or("\"their_tolerance\": a profile name")?;
                    match tols.get(name) {
                        Some(x) => x.clone(),
                        None => {
                            let x = tolerance(a, Some(name))?;
                            tols.insert(name.to_string(), x.clone());
                            x
                        }
                    }
                }
            };
            let k = know(
                engine,
                &pos,
                v.get("knowledge"),
                &meanings,
                theirs,
                tol.as_ref(),
            )?;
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
            if let Some(n) = u("fallback_below") {
                o.fallback_below = Some(n as usize);
            }
            if let Some(n) = u("deal_chunk") {
                o.deal_chunk = n as usize;
            }
            if let Some(t) = v.get("extra").and_then(|x| x.as_str()) {
                o.extra = t.to_string();
            }
            match v.get("seat_extra") {
                None | Some(serde_json::Value::Null) => {}
                Some(m) => {
                    let items: Vec<String> = serde_json::from_value(m.clone()).map_err(|e| {
                        format!("\"seat_extra\": an array of \"SEAT=condition\" strings: {e}")
                    })?;
                    o.seat_extra = seat_extra(&items)?;
                }
            }
            run_one(pos, k, cands, o, false)
        });
        let mut row = match result {
            Ok(v) => {
                notes(&v, &id);
                v
            }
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
