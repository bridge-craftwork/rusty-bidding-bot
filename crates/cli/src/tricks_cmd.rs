//! `rbb tricks`: the trick counter (docs/TRICK-COUNTER.md): the suit table's generator and
//! check, and the counter on one pair for diagnosis.

use std::path::PathBuf;

use bridge_types::Hand;
use clap::{Args as ClapArgs, Subcommand};
use rayon::prelude::*;
use rbb_engine::tricks::{
    self,
    deal::{suits_of, Rng},
    plan::{Formula, NOTRUMP},
    suit::{Hands, Solver, FULL},
    table::{self, SuitTable, ENTRIES},
    BaselinePlan, Mode, Opts, Src, SuitOracle,
};
use rbb_engine::Facts;
use serde_json::json;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Subcommand, Debug)]
pub enum TricksCommand {
    /// Generate the per-suit table (every layout of a suit with the spots below the ten
    /// merged: 168,960 classes, each four double-dummy trick counts) into a file.
    GenTable(GenArgs),
    /// Compare the table with the exact solver on random layouts of a suit (how often the
    /// merged spot order changes the answer).
    VerifyTable(VerifyArgs),
    /// The counter on one North-South pair: P(t) per strain.
    ///
    /// Example: rbb tricks count AKQ52.KQ5.A83.72 J43.AJ7.KQ54.AK3 --strain S --mode dd
    Count(CountArgs),
    /// A plan on one whole deal, with its parts and the double-dummy truth beside it (the
    /// per-layout diagnosis of docs/TRICK-COUNTER.md 7.1).
    ///
    /// Example: rbb tricks plan "N:AKQ52.KQ5.A83.72 T9.J876.QJ9.QJT8 J43.AJ7.KQ54.AK3 876.T432.T762.9" --strain S
    Plan(PlanArgs),
    /// The plan against double dummy on many whole deals (docs/TRICK-COUNTER.md 16).
    ///
    /// Stdin, a deal a line: `N:north east south west|S,NT` (the strains; North and South
    /// are the pair). Stdout, a line each in the same order: `[[plan, dd], ...]` by strain, the
    /// longer trump hand declaring.
    PlanBatch(PlanBatchArgs),
    /// Partner's hands as the engine's sampler draws them from ranges (docs/PATTERN-KNOWLEDGE.md,
    /// stage 2): a line of JSON a hand, then (to stderr) the pattern tally. For comparing the
    /// sampler with real hands (probes/tools/understanding_check.py), read-only.
    ///
    /// Stdout: `{"hand": "S.H.D.C", "len": [S, H, D, C]}` a hand; the cards are the ones `ME`
    /// does not hold, the ranges `--len` (`S=0-8,H=3-4`; absent suits open) and `--hcp`
    /// (`6-9`), the seed `--seed`; `--odds` draws as `we.slam` and `we.worth_ask` do (rejection from
    /// random hands first, the ranges' sampler after 3,000 misses), not the ranges' sampler alone.
    ///
    /// Example: rbb tricks layouts AKQ52.KQ5.A83.72 --len H=3-4 --hcp 6-9 -n 1000
    Layouts(LayoutsArgs),
}

#[derive(ClapArgs, Debug)]
pub struct LayoutsArgs {
    /// My hand, S.H.D.C.
    me: String,
    /// Partner's length ranges, `S=0-8,H=3-4` (a single number is exact).
    #[arg(long, default_value = "")]
    len: String,
    /// Partner's HCP range, `6-9`.
    #[arg(long)]
    hcp: Option<String>,
    #[arg(short, default_value_t = 1000)]
    n: usize,
    #[arg(long, default_value_t = 1)]
    seed: u64,
    #[arg(long)]
    odds: bool,
}

#[derive(ClapArgs, Debug)]
pub struct PlanBatchArgs {
    #[arg(long, default_value = "declarer")]
    plan: String,
    /// The plan's tricks only (`dd` is null).
    #[arg(long)]
    no_dd: bool,
}

#[derive(ClapArgs, Debug)]
pub struct PlanArgs {
    /// The deal, PBN: "N:north east south west".
    deal: String,
    /// C, D, H, S or NT (default: every suit with an 8-card fit, and NT).
    #[arg(long)]
    strain: Option<String>,
    /// The plan (`declarer`, `baseline`, or `declarer-no...`).
    #[arg(long, default_value = "declarer")]
    plan: String,
    #[arg(long, default_value = "dd")]
    mode: String,
}

#[derive(ClapArgs, Debug)]
pub struct GenArgs {
    #[arg(long, default_value = "crates/engine/data/suit_table.bin")]
    out: PathBuf,
    #[arg(long, default_value_t = 0)]
    threads: usize,
}

#[derive(ClapArgs, Debug)]
pub struct VerifyArgs {
    /// The table file (default: the compiled-in one, else crates/engine/data/suit_table.bin).
    #[arg(long)]
    table: Option<PathBuf>,
    #[arg(long, default_value_t = 20000)]
    n: usize,
    #[arg(long, default_value_t = 1)]
    seed: u64,
}

#[derive(ClapArgs, Debug)]
pub struct CountArgs {
    north: String,
    south: String,
    /// C, D, H, S or NT (default: every suit with an 8-card fit, and NT).
    #[arg(long)]
    strain: Option<String>,
    #[arg(long, default_value = "dd")]
    mode: String,
    #[arg(long, default_value_t = 200)]
    samples: usize,
    #[arg(long, default_value = "race")]
    formula: String,
    /// The plan: `declarer` (docs/TRICK-COUNTER.md 12) or `baseline` (with `--formula`).
    #[arg(long, default_value = "declarer")]
    plan: String,
    #[arg(long)]
    json: bool,
}

pub fn run(cmd: TricksCommand) -> Result<()> {
    match cmd {
        TricksCommand::GenTable(a) => gen_table(a),
        TricksCommand::VerifyTable(a) => verify(a),
        TricksCommand::Count(a) => count(a),
        TricksCommand::Plan(a) => plan_one(a),
        TricksCommand::PlanBatch(a) => plan_batch(a),
        TricksCommand::Layouts(a) => layouts(a),
    }
}

fn gen_table(a: GenArgs) -> Result<()> {
    let threads = if a.threads == 0 {
        rbb_engine::cpu_budget()
    } else {
        a.threads
    };
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()?;
    let t0 = std::time::Instant::now();
    let entries: Vec<[u8; 4]> = pool.install(|| {
        (0..ENTRIES)
            .into_par_iter()
            .map_init(Solver::new, |s, i| {
                s.trim(2_000_000);
                table::entry(i, s)
            })
            .collect()
    });
    let t = SuitTable::from_entries(&entries);
    let bytes = t.to_bytes();
    std::fs::write(&a.out, &bytes)?;
    eprintln!(
        "{} entries, {} bytes, {:.1}s on {threads} threads -> {}",
        ENTRIES,
        bytes.len(),
        t0.elapsed().as_secs_f64(),
        a.out.display()
    );
    Ok(())
}

fn verify(a: VerifyArgs) -> Result<()> {
    let path = a
        .table
        .unwrap_or_else(|| PathBuf::from("crates/engine/data/suit_table.bin"));
    let t = SuitTable::from_bytes(&std::fs::read(&path)?).ok_or("not a suit table")?;
    let mut rng = Rng(a.seed);
    let mut s = Solver::new();
    let (mut diff_deals, mut diff_cells, mut cells, mut abs) = (0usize, 0usize, 0usize, 0.0f64);
    let mut by_hist = [0usize; 5];
    for _ in 0..a.n {
        // A random suit deal: each of the 13 cards to a random hand, skewed to declarer's
        // side holding 6 to 10 cards, as a fit's suit does.
        let ours = 6 + rng.below(5);
        let mut cards: Vec<usize> = (0..13).collect();
        for i in (1..13).rev() {
            cards.swap(i, rng.below(i + 1));
        }
        let mut h: Hands = [0; 4];
        for (i, &c) in cards.iter().enumerate() {
            let seat = if i < ours {
                if rng.below(2) == 0 {
                    0
                } else {
                    2
                }
            } else if rng.below(2) == 0 {
                1
            } else {
                3
            };
            h[seat] |= 1 << c;
        }
        debug_assert_eq!(h.iter().fold(0, |a, x| a | x), FULL);
        let exact = s.dd_by_leader(h);
        let tab = t.lookup(&h).ok_or("lookup")?;
        let mut any = false;
        for k in 0..4 {
            cells += 1;
            if exact[k] != tab[k] {
                diff_cells += 1;
                any = true;
                abs += f64::from(exact[k].abs_diff(tab[k]));
                by_hist[(exact[k].abs_diff(tab[k]) as usize).min(4)] += 1;
            }
        }
        if any {
            diff_deals += 1;
        }
        s.trim(2_000_000);
    }
    println!(
        "table vs exact on {} random layouts ({} leader cells): {} layouts differ ({:.2}%), {} cells ({:.2}%), mean abs diff over differing cells {:.2}; by size 1/2/3/4+: {}/{}/{}/{}",
        a.n,
        cells,
        diff_deals,
        100.0 * diff_deals as f64 / a.n as f64,
        diff_cells,
        100.0 * diff_cells as f64 / cells as f64,
        abs / diff_cells.max(1) as f64,
        by_hist[1],
        by_hist[2],
        by_hist[3],
        by_hist[4]
    );
    Ok(())
}

fn count(a: CountArgs) -> Result<()> {
    let n = Hand::from_pbn(&a.north).ok_or("north is not a hand")?;
    let s = Hand::from_pbn(&a.south).ok_or("south is not a hand")?;
    let (nf, sf) = (Facts::new(&n), Facts::new(&s));
    let (ns, ss) = (suits_of(&nf), suits_of(&sf));
    let mode = Mode::parse(&a.mode).ok_or("mode: dd or sd")?;
    let formula =
        Formula::parse(&a.formula).ok_or("formula: race, quick, sum, complement or min")?;
    let names = ["C", "D", "H", "S", "NT"];
    let strains: Vec<usize> = match &a.strain {
        Some(x) => vec![names
            .iter()
            .position(|n| n.eq_ignore_ascii_case(x))
            .ok_or("strain: C D H S NT")?],
        None => (0..4)
            .filter(|&t| nf.len[t] + sf.len[t] >= 8)
            .chain([NOTRUMP])
            .collect(),
    };
    let north_declares: [bool; 5] = std::array::from_fn(|st| tricks::a_declares(&nf, &sf, st));
    let opts = Opts {
        mode,
        samples: a.samples,
        seed: 1,
        use_table: false,
    };
    let plan: Box<dyn tricks::Plan> = if a.plan == "baseline" {
        Box::new(BaselinePlan { formula })
    } else {
        Box::new(tricks::DeclarerPlan::named(&a.plan).ok_or("unknown plan")?)
    };
    let mut oracle = SuitOracle::default();
    let t0 = std::time::Instant::now();
    let out = tricks::count_pair(
        &*plan,
        &mut oracle,
        &Src::Hand(&ns),
        &Src::Hand(&ss),
        north_declares,
        &strains,
        &opts,
        &format!("{}|{}", a.north, a.south),
    );
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    if a.json {
        let rows: Vec<_> = strains
            .iter()
            .map(|&st| {
                let d = out.dists[st].as_ref().unwrap();
                json!({"strain": names[st], "declarer": if north_declares[st] {"N"} else {"S"},
                       "p": d.p, "mean": d.mean(), "p12": d.at_least(12), "p13": d.at_least(13)})
            })
            .collect();
        println!(
            "{}",
            json!({"mode": a.mode, "ms": ms, "strains": rows,
                              "mean_ruffs": out.mean_ruffs, "mean_lead_cost": out.mean_lead_cost})
        );
    } else {
        println!("{} ({:.0} ms, {} layouts)", plan.name(), ms, a.samples);
        for &st in &strains {
            let d = out.dists[st].as_ref().unwrap();
            println!(
                "{:>2} by {}: mean {:.2}  P(10+) {:.2} P(11+) {:.2} P(12+) {:.2} P(13) {:.2}",
                names[st],
                if north_declares[st] { "N" } else { "S" },
                d.mean(),
                d.at_least(10),
                d.at_least(11),
                d.at_least(12),
                d.at_least(13)
            );
        }
        println!(
            "mean ruffs counted {:.2}, mean lead cost {:.2}",
            out.mean_ruffs, out.mean_lead_cost
        );
    }
    Ok(())
}

fn plan_one(a: PlanArgs) -> Result<()> {
    use bridge_types::{Deal, Direction, Strain};
    let hs = hands_of(&a.deal)?;
    let f: Vec<Facts> = hs.iter().map(Facts::new).collect();
    let su: Vec<tricks::Suits> = f.iter().map(suits_of).collect();
    let deal = Deal {
        north: hs[0].clone(),
        east: hs[1].clone(),
        south: hs[2].clone(),
        west: hs[3].clone(),
    };
    let dd = rbb_sim::solve::table(&deal);
    let mode = Mode::parse(&a.mode).ok_or("mode: dd or sd")?;
    let plan: Box<dyn tricks::Plan> = if a.plan == "baseline" {
        Box::new(BaselinePlan::default())
    } else {
        Box::new(tricks::DeclarerPlan::named(&a.plan).ok_or("unknown plan")?)
    };
    let names = ["C", "D", "H", "S", "NT"];
    let strains: Vec<usize> = match &a.strain {
        Some(x) => vec![names
            .iter()
            .position(|n| n.eq_ignore_ascii_case(x))
            .ok_or("strain: C D H S NT")?],
        None => (0..4)
            .filter(|&t| f[0].len[t] + f[2].len[t] >= 8)
            .chain([NOTRUMP])
            .collect(),
    };
    let bs = [
        Strain::Clubs,
        Strain::Diamonds,
        Strain::Hearts,
        Strain::Spades,
        Strain::NoTrump,
    ];
    let mut oracle = SuitOracle::default();
    for st in strains {
        let north = tricks::a_declares(&f[0], &f[2], st);
        let d = if north {
            tricks::frame(st, &su[0], &su[2], &su[1], &su[3])
        } else {
            tricks::frame(st, &su[2], &su[0], &su[3], &su[1])
        };
        let out = tricks::plan_on(&*plan, &mut oracle, &d, mode);
        let decl = if north {
            Direction::North
        } else {
            Direction::South
        };
        println!(
            "{} by {}: plan {} dd {}\n  {} {}\n  own={:?} their={:?} ruffs={} lead={:?}",
            names[st],
            if north { "N" } else { "S" },
            out.tricks,
            dd.tricks(decl, bs[st]),
            out.parts.note,
            out.parts.text,
            out.parts.own,
            out.parts.their,
            out.parts.ruffs,
            out.parts.lead
        );
    }
    Ok(())
}

/// The four hands of `N:north east south west`.
fn hands_of(deal: &str) -> Result<Vec<Hand>> {
    let body = deal.split_once(':').map_or(deal, |x| x.1);
    let hs: Vec<Hand> = body
        .split_whitespace()
        .map(|h| Hand::from_pbn(h).ok_or("a hand does not parse"))
        .collect::<std::result::Result<_, _>>()?;
    if hs.len() != 4 {
        return Err("deal: N:north east south west".into());
    }
    Ok(hs)
}

fn plan_batch(a: PlanBatchArgs) -> Result<()> {
    use bridge_types::{Deal, Direction, Strain};
    use std::io::{BufRead, Write};
    const STRAINS: [(&str, Strain); 5] = [
        ("C", Strain::Clubs),
        ("D", Strain::Diamonds),
        ("H", Strain::Hearts),
        ("S", Strain::Spades),
        ("NT", Strain::NoTrump),
    ];
    let plan = tricks::DeclarerPlan::named(&a.plan).ok_or("unknown plan")?;
    let mut items: Vec<(Vec<Hand>, Vec<usize>)> = Vec::new();
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let (deal, st) = line.split_once('|').ok_or("a line: deal|strains")?;
        let st = st
            .split(',')
            .map(|x| STRAINS.iter().position(|s| s.0 == x.trim()))
            .collect::<Option<Vec<_>>>()
            .ok_or("strain: C D H S NT")?;
        items.push((hands_of(deal)?, st));
    }
    let knobs = plan.knobs;
    let out: Vec<Vec<String>> = items
        .par_chunks(64)
        .map(|chunk| {
            let plan = tricks::DeclarerPlan { knobs };
            let mut oracle = SuitOracle::default();
            chunk
                .iter()
                .map(|(hs, st)| {
                    let f: Vec<Facts> = hs.iter().map(Facts::new).collect();
                    let su: Vec<tricks::Suits> = f.iter().map(suits_of).collect();
                    let north = |t| tricks::a_declares(&f[0], &f[2], t);
                    let dd = if a.no_dd {
                        vec![]
                    } else {
                        let deal = Deal {
                            north: hs[0].clone(),
                            east: hs[1].clone(),
                            south: hs[2].clone(),
                            west: hs[3].clone(),
                        };
                        let pairs: Vec<_> = st
                            .iter()
                            .map(|&t| {
                                let d = if north(t) {
                                    Direction::North
                                } else {
                                    Direction::South
                                };
                                (d, STRAINS[t].1)
                            })
                            .collect();
                        rbb_sim::solve::tricks(&[deal], &pairs).remove(0)
                    };
                    let row: Vec<_> = st
                        .iter()
                        .enumerate()
                        .map(|(i, &t)| {
                            let d = if north(t) {
                                tricks::frame(t, &su[0], &su[2], &su[1], &su[3])
                            } else {
                                tricks::frame(t, &su[2], &su[0], &su[3], &su[1])
                            };
                            let n = tricks::plan_on(&plan, &mut oracle, &d, Mode::Dd).tricks;
                            json!([n, dd.get(i)])
                        })
                        .collect();
                    json!(row).to_string()
                })
                .collect()
        })
        .collect();
    let mut w = std::io::BufWriter::new(std::io::stdout().lock());
    for l in out.iter().flatten() {
        writeln!(w, "{l}")?;
    }
    Ok(())
}

/// `lo-hi` or `n`.
fn parse_range(t: &str) -> Result<(i32, i32)> {
    let (lo, hi) = t.split_once('-').unwrap_or((t, t));
    Ok((lo.trim().parse()?, hi.trim().parse()?))
}

fn layouts(a: LayoutsArgs) -> Result<()> {
    use rbb_engine::grey::HandRanges;
    use std::collections::BTreeMap;
    use std::io::Write;
    let me = suits_of(&Facts::new(
        &Hand::from_pbn(&a.me).ok_or("me is not a hand")?,
    ));
    let mut r = HandRanges::open();
    // Suits in the sampler's order: clubs 0 .. spades 3.
    for part in a.len.split(',').filter(|p| !p.trim().is_empty()) {
        let (k, v) = part.split_once('=').ok_or("--len: S=0-8,H=3-4")?;
        let s = match k.trim().to_ascii_uppercase().as_str() {
            "C" => 0,
            "D" => 1,
            "H" => 2,
            "S" => 3,
            _ => return Err("--len: suits S H D C".into()),
        };
        r.len[s] = parse_range(v)?;
    }
    if let Some(h) = &a.hcp {
        r.hcp = parse_range(h)?;
    }
    let mut rng = Rng(a.seed);
    let (mut tally, mut failed) = (BTreeMap::<[i32; 4], usize>::new(), 0usize);
    let mut out = std::io::stdout().lock();
    for _ in 0..a.n {
        let h = if a.odds {
            tricks::odds::draw_partner(&me, &r, &mut rng)
        } else {
            tricks::deal::sample_partner(&me, &r, &mut rng)
        };
        let Some(h) = h else {
            failed += 1;
            continue;
        };
        let text: Vec<String> = [3, 2, 1, 0]
            .iter()
            .map(|&s| {
                (0..13)
                    .rev()
                    .filter(|&b| h[s] >> b & 1 == 1)
                    .map(|b| b"23456789TJQKA"[b] as char)
                    .collect::<String>()
            })
            .collect();
        let l = tricks::deal::len_of(&h);
        let len = [l[3], l[2], l[1], l[0]];
        writeln!(out, "{}", json!({"hand": text.join("."), "len": len}))?;
        let mut sorted = len;
        sorted.sort_by(|x, y| y.cmp(x));
        *tally.entry(sorted).or_default() += 1;
    }
    let mut rows: Vec<_> = tally.into_iter().collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.1));
    eprintln!(
        "pattern tally of {} hands ({} failed):",
        a.n - failed,
        failed
    );
    for (p, k) in rows {
        eprintln!(
            "  {}{}{}{}  {:6.2}%",
            p[0],
            p[1],
            p[2],
            p[3],
            100.0 * k as f64 / (a.n - failed).max(1) as f64
        );
    }
    Ok(())
}
