//! `rbb adopt`: the adoption rule (docs/WORKFLOW.md section 5) in one command
//! (docs/ADOPT.md). Word for word:
//!
//! 1. `bid test` passes and the scenario tripwire (`compare --limit 50`) is
//!    clean: no board changed outside the scenarios `--expect` names;
//! 2. on the 100k-deal sets, the acting side's errors gain and both halves
//!    agree (each set, and pooled), by the errors yardstick of
//!    `errors::diff` (the actor's contract errors p-weighted, or its
//!    doubling errors with `--judge doubling`);
//! 3. the BEN check is not worse (`match.py --run NEW --paired OLD`: the
//!    interval's upper bound above zero, the mean not below -0.005).
//!
//! The thresholds and the sets are in a TOML file (`probes/adopt-sets.toml`);
//! no threshold lives here. A refactor (`--refactor`) must come out
//! identical instead. Both scoring targets (`dd`, `expert`) print by
//! default and the VERDICT names the target(s) the change passes.
//!
//! Every heavy job (bid test, compare) runs through `cpu-gate.sh -c 4`;
//! the base runs are cached by rules commit (and binary), so a second
//! variant against the same base only runs the variant.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

use crate::errors::{self, with_pool, Diff, DiffOpts, Judge, Lookup, PModel, RunBoard, Target};

#[derive(Debug, Clone, Deserialize)]
pub struct Rule {
    /// The acting side's gain must exceed this (IMPs).
    #[serde(default)]
    pub gain_min: f64,
    /// Every set with changed boards must pass on its own, not only pooled.
    #[serde(default = "yes")]
    pub each_set: bool,
    /// Boards that may change outside `--expect`.
    #[serde(default)]
    pub tripwire_outside_max: usize,
    /// The BEN paired interval's upper bound must exceed this.
    #[serde(default)]
    pub ben_upper_min: f64,
    /// The BEN paired mean must not be below this.
    #[serde(default = "ben_mean")]
    pub ben_mean_min: f64,
}

fn yes() -> bool {
    true
}
fn ben_mean() -> f64 {
    -0.005
}

#[derive(Debug, Clone, Deserialize)]
pub struct Tripwire {
    pub pbs: String,
    #[serde(default = "fifty")]
    pub limit: usize,
}
fn fifty() -> usize {
    50
}

#[derive(Debug, Clone, Deserialize)]
pub struct SetSpec {
    pub name: String,
    pub pbs: String,
    pub scenario: String,
    #[serde(default)]
    pub ns_set: Vec<String>,
    #[serde(default)]
    pub ew_set: Vec<String>,
    /// A set of the first stage: with the tripwire it screens a change before
    /// the other sets, BEN and bid test run (skipped by `--full`).
    #[serde(default)]
    pub screen: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub rule: Rule,
    pub tripwire: Tripwire,
    #[serde(rename = "set")]
    pub sets: Vec<SetSpec>,
}

#[derive(Debug, Clone)]
pub struct AdoptOpts {
    /// A checkout of the rules (the pack): `--rules`.
    pub rules: PathBuf,
    pub base: String,
    /// A git ref of `rules`, or `WORKTREE` for the files as they are.
    pub variant: String,
    pub config: PathBuf,
    /// Sets to run (empty: all of the config's).
    pub sets: Vec<String>,
    pub p_model: String,
    pub judge: Judge,
    /// `dd`, `expert` or `both`.
    pub target: String,
    pub lookup: PathBuf,
    pub model_file: Option<PathBuf>,
    pub expect: Vec<String>,
    /// (new run dir, old run dir) of `match.py`.
    pub ben: Option<(PathBuf, PathBuf)>,
    pub refactor: bool,
    /// Skip the screen: run every step at once.
    pub full: bool,
    /// Adopt over a failing mechanical verdict, on this reason (Rick's call):
    /// the VERDICT line says OVERRIDDEN and the reason goes in the JSON and
    /// the results record.
    pub override_reason: Option<String>,
    /// Write a results record (probes/results/NAME.toml); with an override the
    /// default name is adopt-<variant>-over-<base>.
    pub record: Option<String>,
    pub skip_bid_test: bool,
    pub json: Option<PathBuf>,
    /// The main checkout (cwd of the jobs, home of `.rbb-cache`).
    pub root: PathBuf,
    pub worktrees: PathBuf,
    pub cache: PathBuf,
    pub workdir: PathBuf,
    pub gate: Option<PathBuf>,
    pub cpus: usize,
    pub match_py: PathBuf,
}

fn expand(s: &str, o: &AdoptOpts) -> PathBuf {
    PathBuf::from(
        s.replace("{root}", &o.root.to_string_lossy())
            .replace("{worktrees}", &o.worktrees.to_string_lossy()),
    )
}

fn glob_match(pat: &str, s: &str) -> bool {
    match pat.split_once('*') {
        None => pat == s,
        Some((a, rest)) => {
            if !s.starts_with(a) {
                return false;
            }
            let s = &s[a.len()..];
            if !rest.contains('*') {
                return s.ends_with(rest);
            }
            (0..=s.len()).any(|i| s.is_char_boundary(i) && glob_match(rest, &s[i..]))
        }
    }
}

fn git_sha(repo: &Path, r: &str) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["rev-parse", "--verify", &format!("{r}^{{commit}}")])
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{}: {r} is not a commit: {}",
            repo.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn exe_fingerprint() -> String {
    let m = std::env::current_exe().and_then(std::fs::metadata);
    match m {
        Ok(m) => {
            let t = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            format!("{:x}{:x}", m.len(), t)
        }
        Err(_) => "x".into(),
    }
}

/// Runs `rbb ARGS` through the cpu gate, in the root.
fn rbb(o: &AdoptOpts, args: &[String], out: Option<&Path>) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut cmd = match &o.gate {
        Some(g) => {
            let mut c = Command::new(g);
            c.arg("-c").arg(o.cpus.to_string()).arg(&exe);
            c
        }
        None => Command::new(&exe),
    };
    cmd.args(args).current_dir(&o.root);
    let r = cmd
        .output()
        .map_err(|e| format!("{}: {e}", exe.display()))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&r.stdout),
        String::from_utf8_lossy(&r.stderr)
    );
    if let Some(p) = out {
        let _ = std::fs::write(p, &text);
    }
    if !r.status.success() && args.first().map(|a| a.as_str()) != Some("bid") {
        return Err(format!(
            "rbb {} failed:\n{}",
            args.join(" "),
            text.lines().rev().take(8).collect::<Vec<_>>().join("\n")
        ));
    }
    Ok(text)
}

fn s(x: impl AsRef<str>) -> String {
    x.as_ref().to_string()
}

/// One compare job: returns the JSON path (cached when `cache_key` is set
/// and the file is there).
#[allow(clippy::too_many_arguments)]
fn compare_job(
    o: &AdoptOpts,
    pbs: &Path,
    scenario: Option<&str>,
    limit: Option<usize>,
    ns_set: &[String],
    ew_set: &[String],
    rules_at: Option<&str>,
    dest: &Path,
    cached: bool,
) -> Result<PathBuf, String> {
    if cached
        && std::fs::metadata(dest)
            .map(|m| m.len() > 0)
            .unwrap_or(false)
    {
        return Ok(dest.to_path_buf());
    }
    let mut a = vec![s("compare"), s("--pbs"), pbs.to_string_lossy().into_owned()];
    if let Some(sc) = scenario {
        a.push(s(sc));
    }
    if let Some(l) = limit {
        a.push(s("--limit"));
        a.push(l.to_string());
    }
    for x in ns_set {
        a.push(s("--ns-set"));
        a.push(x.clone());
    }
    for x in ew_set {
        a.push(s("--ew-set"));
        a.push(x.clone());
    }
    a.push(s("--rules"));
    a.push(o.rules.to_string_lossy().into_owned());
    if let Some(r) = rules_at {
        a.push(s("--rules-at"));
        a.push(r.to_string());
    }
    a.push(s("--json"));
    let tmp = dest.with_extension("part");
    a.push(tmp.to_string_lossy().into_owned());
    rbb(o, &a, Some(&dest.with_extension("log")))?;
    std::fs::rename(&tmp, dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    Ok(dest.to_path_buf())
}

fn bid_test(o: &AdoptOpts, sha: Option<&str>, tag: &str) -> Result<(usize, usize, usize), String> {
    let dir = match sha {
        Some(sha) => {
            let d = o.workdir.join(format!("pack-{}", &sha[..12]));
            if !d.exists() {
                std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
                let ar = Command::new("git")
                    .arg("-C")
                    .arg(&o.rules)
                    .args(["archive", sha])
                    .output()
                    .map_err(|e| e.to_string())?;
                let mut tar = Command::new("tar")
                    .args(["-x", "-C"])
                    .arg(&d)
                    .stdin(std::process::Stdio::piped())
                    .spawn()
                    .map_err(|e| e.to_string())?;
                use std::io::Write;
                tar.stdin
                    .take()
                    .unwrap()
                    .write_all(&ar.stdout)
                    .map_err(|e| e.to_string())?;
                tar.wait().map_err(|e| e.to_string())?;
            }
            d
        }
        None => o.rules.clone(),
    };
    let text = rbb(
        o,
        &[
            s("bid"),
            s("test"),
            dir.to_string_lossy().into_owned(),
            s("--rules"),
            dir.to_string_lossy().into_owned(),
        ],
        Some(&o.workdir.join(format!("bidtest-{tag}.txt"))),
    )?;
    parse_bid_test(&text).ok_or_else(|| format!("bid test ({tag}): no summary line in its output"))
}

/// `106 files, 4113 cases: 4113 passed, 0 failed` -> (cases, passed, failed).
pub fn parse_bid_test(text: &str) -> Option<(usize, usize, usize)> {
    let line = text.lines().rev().find(|l| l.contains(" cases: "))?;
    let nums: Vec<usize> = line
        .split(|c: char| !c.is_ascii_digit())
        .filter(|x| !x.is_empty())
        .filter_map(|x| x.parse().ok())
        .collect();
    (nums.len() >= 4).then(|| (nums[1], nums[2], nums[3]))
}

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct SetResult {
    pub name: String,
    pub target: String,
    pub boards: usize,
    pub changed: usize,
    /// The judged gain (actor, p-weighted contract errors, or doubling) and its halves.
    pub gain: f64,
    pub halves: [f64; 2],
    /// The p = 1 contract gain, and the doubling errors gain of the actor.
    pub p1: f64,
    pub doubling: f64,
    /// Sum and sum of squares of the per-board gain, for the pooled interval.
    #[serde(skip)]
    pub sq: f64,
}

impl SetResult {
    fn ok(&self, rule: &Rule) -> bool {
        self.changed == 0
            || (self.gain > rule.gain_min && self.halves[0] > 0.0 && self.halves[1] > 0.0)
    }
    fn why(&self, rule: &Rule) -> String {
        if self.gain <= rule.gain_min {
            format!("{} {}: gain {:+.1}", self.name, self.target, self.gain)
        } else {
            format!(
                "{} {}: halves {:+.1} / {:+.1} differ",
                self.name, self.target, self.halves[0], self.halves[1]
            )
        }
    }
}

/// The screen runs unless `--full` or a refactor (a refactor must be
/// identical everywhere, so it runs every step).
pub fn screen_enabled(full: bool, refactor: bool) -> bool {
    !full && !refactor
}

/// The screen: the tripwire is clean and every scoring target the run scores
/// passes every screened set (the pass test of the final verdict:
/// `SetResult::ok`). A change that fails o1 on any target stops here.
pub fn screen_passes(tripwire_ok: bool, targets: &[(&str, bool)]) -> bool {
    tripwire_ok && targets.iter().all(|(_, ok)| *ok)
}

fn set_result(
    name: &str,
    target: &Target,
    base: &[RunBoard],
    var: &[RunBoard],
    pm: &PModel,
    judge: Judge,
) -> SetResult {
    let d: Diff = errors::diff(
        base,
        var,
        &DiffOpts {
            judge,
            pm,
            target,
            pmake: None,
        },
    );
    let vc = Diff::verdict_cell(judge, pm);
    let c = d.cell(vc);
    let sq: f64 = d.changed.iter().map(|x| x.gain * x.gain).sum();
    let p1 = d.cell("contract actor");
    let dbl = d.cell("doubling actor");
    SetResult {
        name: name.into(),
        target: target.name().into(),
        boards: var.len(),
        changed: d.total_n(),
        gain: c[0] + c[1],
        halves: c,
        p1: p1[0] + p1[1],
        doubling: dbl[0] + dbl[1],
        sq,
    }
}

fn changed_boards(base: &[RunBoard], var: &[RunBoard]) -> Vec<String> {
    let b: BTreeMap<(&str, &str), &RunBoard> = base
        .iter()
        .map(|x| ((x.scenario.as_str(), x.board.as_str()), x))
        .collect();
    var.iter()
        .filter(|v| {
            b.get(&(v.scenario.as_str(), v.board.as_str()))
                .is_some_and(|x| {
                    x.ours.iter().map(|c| c.short()).collect::<Vec<_>>()
                        != v.ours.iter().map(|c| c.short()).collect::<Vec<_>>()
                })
        })
        .map(|v| v.scenario.clone())
        .collect()
}

/// The BEN paired check: (mean, upper bound of the 95% interval, boards).
fn ben_check(o: &AdoptOpts, new: &Path, old: &Path) -> Result<(f64, f64, i64), String> {
    let r = Command::new("python3")
        .arg(&o.match_py)
        .arg("--run")
        .arg(new)
        .arg("--paired")
        .arg(old)
        .current_dir(&o.root)
        .output()
        .map_err(|e| format!("match.py: {e}"))?;
    let text = String::from_utf8_lossy(&r.stdout).to_string();
    let at = text.find("\n{").ok_or_else(|| {
        format!(
            "match.py --paired printed no JSON: {}",
            String::from_utf8_lossy(&r.stderr)
                .lines()
                .last()
                .unwrap_or("")
        )
    })?;
    let v: serde_json::Value = serde_json::from_str(&text[at..]).map_err(|e| e.to_string())?;
    let d = &v["diff_imps_a"];
    Ok((
        d["mean"].as_f64().ok_or("no mean")?,
        d["ci95"][1].as_f64().ok_or("no ci95")?,
        d["n"].as_i64().unwrap_or(0),
    ))
}

pub fn run(o: &AdoptOpts) -> Result<String, String> {
    with_pool(|| run_inner(o))
}

fn run_inner(o: &AdoptOpts) -> Result<String, String> {
    let cfg_text =
        std::fs::read_to_string(&o.config).map_err(|e| format!("{}: {e}", o.config.display()))?;
    let cfg: Config =
        toml::from_str(&cfg_text).map_err(|e| format!("{}: {e}", o.config.display()))?;
    let rule = &cfg.rule;
    let sets: Vec<&SetSpec> = cfg
        .sets
        .iter()
        .filter(|x| o.sets.is_empty() || o.sets.contains(&x.name))
        .collect();
    if sets.is_empty() {
        return Err("no sets selected".into());
    }
    std::fs::create_dir_all(&o.cache).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&o.workdir).map_err(|e| e.to_string())?;
    let model_json = match &o.model_file {
        Some(p) => Some(std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?),
        None => None,
    };
    let pm = PModel::parse(&o.p_model, model_json.as_deref())?;
    let targets: Vec<Target> = match o.target.as_str() {
        "dd" => vec![Target::Dd],
        "expert" | "both" => {
            let l = Lookup::load(&o.lookup).map_err(|e| {
                format!("{e} (the expert lookup is internal: .rbb-cache/ppar/offset_dist_dedup.json in the main checkout, or --lookup)")
            })?;
            if o.target == "both" {
                vec![Target::Dd, Target::Expert(l)]
            } else {
                vec![Target::Expert(l)]
            }
        }
        t => return Err(format!("--target {t:?}: dd, expert or both")),
    };
    let base_sha = git_sha(&o.rules, &o.base)?;
    let worktree = o.variant == "WORKTREE";
    let var_sha = if worktree {
        None
    } else {
        Some(git_sha(&o.rules, &o.variant)?)
    };
    let fp = exe_fingerprint();
    let short = |x: &str| x[..12.min(x.len())].to_string();
    let wt_tag = format!("wt{}", std::process::id());
    let mut notes: Vec<String> = Vec::new();

    // --- the jobs, in parallel (the gate arbitrates the cores)
    let tw_pbs = expand(&cfg.tripwire.pbs, o);
    let cache_name =
        |name: &str, sha: &str| o.cache.join(format!("{name}-{}-{fp}.json", short(sha)));
    let var_dest = |name: &str| match &var_sha {
        Some(v) => cache_name(name, v),
        None => o.workdir.join(format!("{name}-{wt_tag}.json")),
    };
    type PathRes = Result<PathBuf, String>;
    struct Phase {
        bt_base: Option<Result<(usize, usize, usize), String>>,
        bt_var: Option<Result<(usize, usize, usize), String>>,
        tw: Option<(PathRes, PathRes)>,
        sets: Vec<(usize, (PathRes, PathRes))>,
    }
    // one phase of jobs, in parallel: the tripwire, the bid tests, and the
    // sets at these indexes
    let phase = |do_tw: bool, do_bt: bool, idx: &[usize]| -> Phase {
        std::thread::scope(|sc| {
            let bt_var = (do_bt && !o.skip_bid_test).then(|| {
                sc.spawn(|| {
                    bid_test(
                        o,
                        var_sha.as_deref(),
                        &format!(
                            "var-{}",
                            var_sha.as_deref().map(short).unwrap_or(wt_tag.clone())
                        ),
                    )
                })
            });
            let bt_base = (do_bt && !o.skip_bid_test && o.refactor).then(|| {
                sc.spawn(|| bid_test(o, Some(&base_sha), &format!("base-{}", short(&base_sha))))
            });
            let tw = do_tw.then(|| {
                let b = sc.spawn(|| {
                    compare_job(
                        o,
                        &tw_pbs,
                        None,
                        Some(cfg.tripwire.limit),
                        &[],
                        &[],
                        Some(&base_sha),
                        &cache_name("c50", &base_sha),
                        true,
                    )
                });
                let v = sc.spawn(|| {
                    compare_job(
                        o,
                        &tw_pbs,
                        None,
                        Some(cfg.tripwire.limit),
                        &[],
                        &[],
                        var_sha.as_deref(),
                        &var_dest("c50"),
                        var_sha.is_some(),
                    )
                });
                (b, v)
            });
            let set_jobs: Vec<_> = idx
                .iter()
                .map(|&i| {
                    let st = sets[i];
                    let pbs = expand(&st.pbs, o);
                    let base_sha = &base_sha;
                    let var_sha = &var_sha;
                    let cache_name = &cache_name;
                    let var_dest = &var_dest;
                    let b = sc.spawn({
                        let pbs = pbs.clone();
                        move || {
                            compare_job(
                                o,
                                &pbs,
                                Some(&st.scenario),
                                None,
                                &st.ns_set,
                                &st.ew_set,
                                Some(base_sha),
                                &cache_name(&st.name, base_sha),
                                true,
                            )
                        }
                    });
                    let v = sc.spawn(move || {
                        compare_job(
                            o,
                            &pbs,
                            Some(&st.scenario),
                            None,
                            &st.ns_set,
                            &st.ew_set,
                            var_sha.as_deref(),
                            &var_dest(&st.name),
                            var_sha.is_some(),
                        )
                    });
                    (i, b, v)
                })
                .collect();
            Phase {
                bt_base: bt_base.map(|h| h.join().unwrap()),
                bt_var: bt_var.map(|h| h.join().unwrap()),
                tw: tw.map(|(b, v)| (b.join().unwrap(), v.join().unwrap())),
                sets: set_jobs
                    .into_iter()
                    .map(|(i, b, v)| (i, (b.join().unwrap(), v.join().unwrap())))
                    .collect(),
            }
        })
    };
    let mut fails: Vec<String> = Vec::new();
    let mut out = String::new();
    out.push_str(&format!(
        "adopt: base {} -> variant {}{}; judge {}, p {}\n",
        short(&base_sha),
        var_sha
            .as_deref()
            .map(short)
            .unwrap_or_else(|| "WORKTREE".into()),
        if o.refactor {
            " (refactor: must be identical)"
        } else {
            ""
        },
        o.judge.name(),
        pm.name()
    ));
    out.push_str(&format!("{:<10} result\n", "step"));

    // stage 1 (the screen, on by default): the tripwire and the sets that
    // say `screen`; the rest only if the change gets through
    let screen_on = screen_enabled(o.full, o.refactor);
    let all_idx: Vec<usize> = (0..sets.len()).collect();
    let screen_idx: Vec<usize> = if screen_on {
        all_idx
            .iter()
            .copied()
            .filter(|&i| sets[i].screen)
            .collect()
    } else {
        all_idx.clone()
    };
    let p1 = phase(true, !screen_on, &screen_idx);
    let (tw_b, tw_v) = p1.tw.unwrap();
    let (tw_b, tw_v) = (tw_b?, tw_v?);
    let (changed_scn, tw_total) = {
        let (b, v) = rayon::join(|| errors::load_run(&tw_b), || errors::load_run(&tw_v));
        let (b, v) = (b?, v?);
        (changed_boards(&b, &v), v.len())
    };
    let outside: Vec<&String> = changed_scn
        .iter()
        .filter(|sc| !o.expect.iter().any(|g| glob_match(g, sc)))
        .collect();
    let tw_ok = if o.refactor {
        changed_scn.is_empty()
    } else {
        outside.len() <= rule.tripwire_outside_max
    };
    let (mut bt_base, mut bt_var) = (p1.bt_base, p1.bt_var);
    let mut set_paths = p1.sets;
    let mut cached: std::collections::HashMap<usize, Vec<SetResult>> = Default::default();
    if screen_on {
        let mut screen_rows: Vec<SetResult> = Vec::new();
        for (i, (b, v)) in &set_paths {
            let (bp, vp) = (b.clone()?, v.clone()?);
            let (base, var) = {
                let (b, v) = rayon::join(|| errors::load_run(&bp), || errors::load_run(&vp));
                (b?, v?)
            };
            let rs: Vec<SetResult> = targets
                .iter()
                .map(|t| set_result(&sets[*i].name, t, &base, &var, &pm, o.judge))
                .collect();
            screen_rows.extend(rs.iter().cloned());
            cached.insert(*i, rs);
        }
        let target_ok = |tn: &str| {
            screen_rows
                .iter()
                .filter(|r| r.target == tn)
                .all(|r| r.ok(rule))
        };
        let passes = screen_passes(
            tw_ok,
            &targets
                .iter()
                .map(|t| (t.name(), target_ok(t.name())))
                .collect::<Vec<_>>(),
        );
        if !passes {
            out.push_str(&format!(
                "{:<10} {} of {} boards changed, {} outside --expect{}\n",
                "screen c50",
                changed_scn.len(),
                tw_total,
                outside.len(),
                if o.expect.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", o.expect.join(","))
                }
            ));
            let mut why: Vec<String> = Vec::new();
            if !tw_ok {
                why.push(format!("tripwire: {} outside --expect", outside.len()));
            }
            for r in &screen_rows {
                out.push_str(&format!(
                    "{:<10} {} {}: changed {}, gain {:+.1} (halves {:+.1} / {:+.1}), p=1 {:+.1}, doubling {:+.1}\n",
                    "screen",
                    r.name,
                    r.target,
                    r.changed,
                    r.gain,
                    r.halves[0],
                    r.halves[1],
                    r.p1,
                    r.doubling
                ));
                if !r.ok(rule) {
                    why.push(r.why(rule));
                }
            }
            let verdict = format!(
                "VERDICT: SCREENED-OUT ({}); the other sets, BEN and bid test did not run (--full runs them)",
                why.join("; ")
            );
            return finish(o, out, &screen_rows, verdict, &base_sha, var_sha.as_deref());
        }
        // through the screen: the rest
        let rest: Vec<usize> = all_idx
            .iter()
            .copied()
            .filter(|i| !screen_idx.contains(i))
            .collect();
        let p2 = phase(false, true, &rest);
        bt_base = p2.bt_base;
        bt_var = p2.bt_var;
        set_paths.extend(p2.sets);
        set_paths.sort_by_key(|(i, _)| *i);
    }

    // --- bid test
    let mut bt_ok = true;
    let mut bt_text = "skipped".to_string();
    if let Some(v) = &bt_var {
        match v {
            Ok((cases, pass, fail)) => {
                bt_text = format!("{pass} pass, {fail} fail ({cases} cases)");
                if *fail > 0 {
                    bt_ok = false;
                    fails.push(format!("bid test: {fail} fail"));
                }
                if let Some(Ok((c0, p0, f0))) = &bt_base {
                    if (c0, p0, f0) != (cases, pass, fail) {
                        bt_ok = false;
                        bt_text.push_str(&format!(
                            "; base {p0} pass, {f0} fail ({c0} cases): differs"
                        ));
                        fails.push("bid test differs from base".into());
                    }
                }
            }
            Err(e) => {
                bt_ok = false;
                bt_text = format!("error: {e}");
                fails.push("bid test did not run".into());
            }
        }
    }
    out.push_str(&format!("{:<10} {bt_text}\n", "bid test"));
    let _ = bt_ok;

    // --- tripwire
    out.push_str(&format!(
        "{:<10} {} of {} boards changed, {} outside --expect{}\n",
        "tripwire",
        changed_scn.len(),
        tw_total,
        outside.len(),
        if o.expect.is_empty() {
            String::new()
        } else {
            format!(" ({})", o.expect.join(","))
        }
    ));
    if !tw_ok {
        let mut by: BTreeMap<&String, usize> = BTreeMap::new();
        for s in if o.refactor {
            changed_scn.iter().collect::<Vec<_>>()
        } else {
            outside.clone()
        } {
            *by.entry(s).or_default() += 1;
        }
        let top: Vec<String> = {
            let mut v: Vec<_> = by.into_iter().collect();
            v.sort_by(|a, b| b.1.cmp(&a.1));
            v.into_iter()
                .take(3)
                .map(|(k, n)| format!("{k} {n}"))
                .collect()
        };
        fails.push(format!(
            "tripwire: {} changed ({})",
            if o.refactor {
                changed_scn.len()
            } else {
                outside.len()
            },
            top.join(", ")
        ));
    }

    // --- the sets
    let mut results: Vec<SetResult> = Vec::new();
    for (i, (b, v)) in set_paths {
        let st = sets[i];
        if let Some(rs) = cached.remove(&i) {
            results.extend(rs);
            continue;
        }
        let (bp, vp) = (b?, v?);
        let (base, var) = {
            let (b, v) = rayon::join(|| errors::load_run(&bp), || errors::load_run(&vp));
            (b?, v?)
        };
        let rs: Vec<SetResult> = targets
            .iter()
            .map(|t| set_result(&st.name, t, &base, &var, &pm, o.judge))
            .collect();
        results.extend(rs);
    }

    if o.refactor {
        let changed: usize =
            results.iter().map(|r| r.changed).sum::<usize>() / targets.len().max(1);
        out.push_str(&format!(
            "{:<10} {} board(s) changed across the sets\n",
            "sets", changed
        ));
        if changed > 0 {
            fails.push(format!("sets: {changed} board(s) changed"));
        }
        let verdict = if fails.is_empty() {
            "VERDICT: IDENTICAL (bid test, tripwire and sets unchanged)".to_string()
        } else {
            format!("VERDICT: DIFFERS ({})", fails.join("; "))
        };
        return finish(o, out, &results, verdict, &base_sha, var_sha.as_deref());
    }

    // --- per target tables and verdicts
    let mut pass_targets: Vec<String> = Vec::new();
    let mut fail_targets: Vec<(String, Vec<String>)> = Vec::new();
    for t in &targets {
        let tn = t.name();
        out.push_str(&format!("\ntarget {tn}\n"));
        out.push_str(&format!(
            "{:<6} {:>8} {:>10} {:>9} {:>9} {:>9} {:>11}\n",
            "set", "changed", "gain", "half A", "half B", "p=1 gain", "doubling"
        ));
        let mut tf: Vec<String> = fails.clone();
        let mut pooled = SetResult {
            name: "pooled".into(),
            target: tn.into(),
            ..Default::default()
        };
        let mut sum_g = 0.0;
        let mut sum_q = 0.0;
        let mut nb = 0usize;
        for r in results.iter().filter(|r| r.target == tn) {
            out.push_str(&format!(
                "{:<6} {:>8} {:>+10.1} {:>+9.1} {:>+9.1} {:>+9.1} {:>+11.1}\n",
                r.name, r.changed, r.gain, r.halves[0], r.halves[1], r.p1, r.doubling
            ));
            pooled.changed += r.changed;
            pooled.gain += r.gain;
            pooled.halves[0] += r.halves[0];
            pooled.halves[1] += r.halves[1];
            pooled.p1 += r.p1;
            pooled.doubling += r.doubling;
            sum_g += r.gain;
            sum_q += r.sq;
            nb += r.boards;
            if rule.each_set && !r.ok(rule) {
                tf.push(r.why(rule));
            }
        }
        let ci = if nb > 1 {
            let m = sum_g / nb as f64;
            let var = (sum_q / nb as f64 - m * m).max(0.0);
            let se = (var / nb as f64).sqrt();
            format!(
                " [{:+.1}, {:+.1}]",
                sum_g - 1.96 * se * nb as f64,
                sum_g + 1.96 * se * nb as f64
            )
        } else {
            String::new()
        };
        out.push_str(&format!(
            "{:<6} {:>8} {:>+10.1} {:>+9.1} {:>+9.1} {:>+9.1} {:>+11.1}{ci}\n",
            "pooled",
            pooled.changed,
            pooled.gain,
            pooled.halves[0],
            pooled.halves[1],
            pooled.p1,
            pooled.doubling
        ));
        if pooled.changed == 0 {
            tf.push("no board changed in any set".into());
        } else if !pooled.ok(rule) {
            tf.push(pooled.why(rule));
        }
        if tf.is_empty() {
            pass_targets.push(tn.to_string());
        } else {
            fail_targets.push((tn.to_string(), tf));
        }
    }

    // --- BEN
    let mut ben_text = "not run".to_string();
    let mut ben_ok: Option<bool> = None;
    if let Some((new, old)) = &o.ben {
        match ben_check(o, new, old) {
            Ok((mean, upper, n)) => {
                let ok = upper > rule.ben_upper_min && mean >= rule.ben_mean_min;
                ben_text = format!("{n} boards, {mean:+.3} IMPs a board, upper {upper:+.3}");
                ben_ok = Some(ok);
                if !ok {
                    notes.push(format!(
                        "BEN: mean {mean:+.3} (floor {:+.3}), upper {upper:+.3} (must exceed {:+.3})",
                        rule.ben_mean_min, rule.ben_upper_min
                    ));
                }
            }
            Err(e) => {
                ben_text = format!("error: {e}");
                ben_ok = Some(false);
                notes.push("BEN check did not run".into());
            }
        }
    }
    out.push_str(&format!("\n{:<10} {ben_text}\n", "BEN"));

    // --- the verdict
    let mut detail: Vec<String> = Vec::new();
    for (t, why) in &fail_targets {
        detail.push(format!("{t}: {}", why.join(", ")));
    }
    detail.extend(notes);
    let verdict = if pass_targets.is_empty() {
        format!("VERDICT: KEEP ({})", detail.join("; "))
    } else {
        let names = pass_targets.join("+");
        let profile = if pass_targets.len() == targets.len() && targets.len() > 1 {
            "common".to_string()
        } else {
            pass_targets[0].clone()
        };
        let extra = if detail.is_empty() {
            String::new()
        } else {
            format!("; not for {}", detail.join("; "))
        };
        match ben_ok {
            Some(true) => format!("VERDICT: ADOPT {names} (profile {profile}; bid test, tripwire, sets, BEN pass{extra})"),
            Some(false) => format!("VERDICT: KEEP ({})", detail.join("; ")),
            None => format!("VERDICT: PENDING-BEN {names} (profile {profile}; all else passes, BEN not run{extra})"),
        }
    };
    finish(o, out, &results, verdict, &base_sha, var_sha.as_deref())
}

/// The mechanical verdict with an override applied: OVERRIDDEN names the
/// reason and keeps the mechanical result; a passing verdict stays as it is.
pub fn apply_override(reason: Option<&str>, mechanical: &str) -> String {
    let passes =
        mechanical.starts_with("VERDICT: ADOPT") || mechanical.starts_with("VERDICT: IDENTICAL");
    match (reason, passes) {
        (Some(r), false) => format!(
            "VERDICT: OVERRIDDEN ({r}); mechanical: {}",
            mechanical.trim_start_matches("VERDICT: ")
        ),
        (Some(r), true) => format!("{mechanical} [--override not needed: {r}]"),
        (None, _) => mechanical.to_string(),
    }
}

/// The override (if any) applied to the mechanical verdict; then the verdict
/// line, the JSON and the results record.
fn finish(
    o: &AdoptOpts,
    mut out: String,
    results: &[SetResult],
    mechanical: String,
    base_sha: &str,
    var_sha: Option<&str>,
) -> Result<String, String> {
    let verdict = apply_override(o.override_reason.as_deref(), &mechanical);
    out.push_str(&verdict);
    out.push('\n');
    write_json(o, results, &verdict, &mechanical)?;
    let screened = mechanical.starts_with("VERDICT: SCREENED-OUT");
    let name = o.record.clone().or_else(|| {
        (o.override_reason.is_some() || screened).then(|| {
            format!(
                "adopt-{}-over-{}",
                var_sha.map(|v| &v[..12.min(v.len())]).unwrap_or("worktree"),
                &base_sha[..12.min(base_sha.len())]
            )
        })
    });
    if let Some(name) = name {
        let mut a = vec![
            "record".to_string(),
            name,
            "--title".into(),
            format!("rbb adopt {} over {}", o.variant, o.base),
            "--tool".into(),
            "rbb adopt".into(),
            "--command".into(),
            format!(
                "rbb adopt --base {} --variant {} --judge {}",
                o.base,
                o.variant,
                o.judge.name()
            ),
            "--value".into(),
            format!("verdict={verdict}"),
            "--value".into(),
            format!("mechanical={mechanical}"),
            "--value".into(),
            format!("base={base_sha}"),
            "--value".into(),
            format!("variant={}", var_sha.unwrap_or("WORKTREE")),
        ];
        if let Some(r) = &o.override_reason {
            a.push("--value".into());
            a.push(format!("override={r}"));
        }
        for r in results {
            a.push("--value".into());
            a.push(format!(
                "{}_{}_gain={:+.1} (halves {:+.1} / {:+.1}, {} changed)",
                r.name, r.target, r.gain, r.halves[0], r.halves[1], r.changed
            ));
        }
        let rec = Command::new("python3")
            .arg(o.root.join("probes/tools/results.py"))
            .args(&a)
            .current_dir(&o.root)
            .output()
            .map_err(|e| format!("results.py: {e}"))?;
        if !rec.status.success() {
            out.push_str(&format!(
                "(results record not written: {})\n",
                String::from_utf8_lossy(&rec.stderr)
                    .lines()
                    .last()
                    .unwrap_or("")
            ));
        } else {
            out.push_str("results record written\n");
        }
    }
    Ok(out)
}

fn write_json(
    o: &AdoptOpts,
    results: &[SetResult],
    verdict: &str,
    mechanical: &str,
) -> Result<(), String> {
    if let Some(p) = &o.json {
        let v = serde_json::json!({
            "base": o.base, "variant": o.variant, "judge": o.judge.name(),
            "p_model": o.p_model, "sets": results, "verdict": verdict,
            "mechanical_verdict": mechanical, "override": o.override_reason,
        });
        std::fs::write(p, serde_json::to_string_pretty(&v).unwrap())
            .map_err(|e| format!("{}: {e}", p.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs() {
        assert!(glob_match("Weak_*", "Weak_Two_Bids"));
        assert!(glob_match("*Two*", "Weak_Two_Bids"));
        assert!(!glob_match("Weak_*", "Strong_Two"));
        assert!(glob_match("Exact", "Exact"));
    }

    #[test]
    fn bid_test_summary() {
        let t = "noise\n106 files, 4113 cases: 4113 passed, 0 failed\n";
        assert_eq!(parse_bid_test(t), Some((4113, 4113, 0)));
        assert_eq!(parse_bid_test("nothing"), None);
    }

    #[test]
    fn override_line() {
        let keep = "VERDICT: KEEP (dd: o2 halves differ)";
        assert_eq!(
            apply_override(Some("Rick: style"), keep),
            "VERDICT: OVERRIDDEN (Rick: style); mechanical: KEEP (dd: o2 halves differ)"
        );
        assert_eq!(apply_override(None, keep), keep);
        assert!(apply_override(Some("x"), "VERDICT: ADOPT dd (profile dd)").contains("not needed"));
    }

    #[test]
    fn full_skips_the_screen() {
        assert!(screen_enabled(false, false));
        assert!(!screen_enabled(true, false));
        assert!(!screen_enabled(false, true));
    }

    #[test]
    fn screen_pass_and_fail() {
        // clean tripwire, o1 passes on every target: through
        assert!(screen_passes(true, &[("dd", true), ("expert", true)]));
        assert!(screen_passes(true, &[("dd", true)]));
        // passes on dd, fails on expert (--target both): out
        assert!(!screen_passes(true, &[("dd", true), ("expert", false)]));
        // o1 fails every target: out
        assert!(!screen_passes(true, &[("dd", false), ("expert", false)]));
        // a dirty tripwire stops it whatever o1 says
        assert!(!screen_passes(false, &[("dd", true)]));
    }

    #[test]
    fn set_rule() {
        let rule = Rule {
            gain_min: 0.0,
            each_set: true,
            tripwire_outside_max: 0,
            ben_upper_min: 0.0,
            ben_mean_min: -0.005,
        };
        let mut r = SetResult {
            changed: 10,
            gain: 5.0,
            halves: [3.0, 2.0],
            ..Default::default()
        };
        assert!(r.ok(&rule));
        r.halves = [6.0, -1.0];
        assert!(!r.ok(&rule));
        r.changed = 0;
        assert!(r.ok(&rule));
    }
}
