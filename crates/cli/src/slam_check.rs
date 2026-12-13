//! `rbb slam-check`: the two slam layers (`rbb_engine::slam`) checked on their own, without an
//! auction or a rule (Rick 2026-12-12). One state (`--hand`, `--partner`) prints the chances and
//! `worth`; `--pbn FILE` (deals with their double-dummy tables, e.g. from `rbb select --pbn`)
//! checks Layer 1 against what the deals did (a calibration curve by predicted chance, with
//! even/odd halves) and Layer 2 against always bidding and always stopping, by vulnerability and
//! scoring. Each deal is a state: South's hand, North's hand known to ranges around what he holds.

use std::path::PathBuf;

use bridge_types::{Deal, Direction, Hand};
use clap::Args as ClapArgs;
use rbb_engine::slam::{self, PartnerView};
use rbb_engine::Facts;

#[derive(ClapArgs, Debug)]
pub struct SlamCheckArgs {
    /// My hand, S.H.D.C.
    #[arg(long)]
    hand: Option<String>,
    /// What partner is known to hold: `len=4-5,dp=13-17,tp=14-19` (trump length, declarer points,
    /// support points).
    #[arg(long, default_value = "len=3-5,dp=12-17,tp=12-20")]
    partner: String,
    /// The trump suit (S H D C).
    #[arg(long, default_value = "H")]
    trump: String,
    /// The percent chance partner corrects a wrong stop (`worth`'s c).
    #[arg(long, default_value_t = 0)]
    c: i32,
    /// A PBN with `[OptimumResultTable]`s: calibrate and score over its deals.
    #[arg(long)]
    pbn: Option<PathBuf>,
    /// Trump length band around partner's actual length (calibration).
    #[arg(long, default_value_t = 1)]
    len_band: i32,
    /// Points band around partner's actual declarer/support points (calibration).
    #[arg(long, default_value_t = 2)]
    pts_band: i32,
    /// 6 (small slam over game) or 7 (grand over the small slam), for the scoring test.
    #[arg(long, default_value_t = 6)]
    level: i32,
    /// Known-to-a-band states centred on partner's actual hand (the older test; biased,
    /// because a window centred on one hand is a different population from the window it
    /// states). Default: fixed windows (length pairs 0-1, 2-3, ...; points 0-4, 5-9, ...), every
    /// deal in a window one state.
    #[arg(long)]
    centered: bool,
    /// Only the deals whose trump lengths are equal (4-4, 5-5): the pairs that count both
    /// hands' HCP and one hand's shortness.
    #[arg(long)]
    equal: bool,
    /// At most this many deals.
    #[arg(long)]
    limit: Option<usize>,
    /// An auction (`1D Pass 1H Pass 4H Pass`): partner's view and the knowledge-feature key
    /// (`slam::knowledge_key`) come from what it showed, and the state reads the bid-filtered
    /// row for that key where the pack has one. Partner is `--me`'s partner.
    #[arg(long)]
    auction: Option<String>,
    /// The dealer of `--auction`.
    #[arg(long, default_value = "N")]
    dealer: String,
    /// The seat whose hand is `--hand` (partner's calls give the view).
    #[arg(long, default_value = "S")]
    me: String,
    /// The card both sides play with `--auction`.
    #[arg(long, default_value = "21GF-GIB")]
    card: String,
    /// Card changes, `path=value` (repeatable), as in `compare --set`.
    #[arg(long = "set")]
    card_changes: Vec<String>,
    /// The rules for `--auction` (default: the compiled-in snapshot).
    #[arg(long)]
    rules: Option<PathBuf>,
    /// With `--auction`: one JSON line (key, view, row, the chances with and without it).
    #[arg(long)]
    json: bool,
}

/// What `--auction` gives: partner's view as the engine's `slam_odds` builds it (without my
/// hand's cap) and his knowledge-feature key.
fn from_auction(
    a: &SlamCheckArgs,
    auction: &str,
    t: usize,
) -> Result<(PartnerView, String), String> {
    use bridge_types::{Call, ScoringMethod, Vulnerability};
    let e = |x: Box<dyn std::error::Error>| x.to_string();
    let calls = auction
        .split_whitespace()
        .map(|c| Call::from_pbn(c).ok_or_else(|| format!("bad call {c:?}")))
        .collect::<Result<Vec<_>, _>>()?;
    let dealer = Direction::from_char(a.dealer.chars().next().unwrap_or('N').to_ascii_uppercase())
        .ok_or("--dealer N, E, S or W")?;
    let me = Direction::from_char(a.me.chars().next().unwrap_or('S').to_ascii_uppercase())
        .ok_or("--me N, E, S or W")?;
    let dir = a.rules.clone().unwrap_or_else(crate::default_rules);
    let rules = crate::rule_set(&dir, None).map_err(e)?;
    let card = crate::card_or_stock(&rules.vocab, &a.card).map_err(e)?;
    let engine = crate::tuned_engine([card.clone(), card], &a.card_changes, &rules).map_err(e)?;
    let rows = engine.review(
        dealer,
        Vulnerability::None,
        ScoringMethod::IMP,
        &calls,
        &Default::default(),
    );
    let k = rows
        .last()
        .map(|r| r.seats[me.partner().to_index()].clone())
        .ok_or("an empty auction")?;
    let (len, dp, tp, hcp) = (k.len[t], k.dp, k.tp[t], k.hcp);
    let view = PartnerView {
        len: (len.lo, len.hi),
        dp: (dp.lo.max(hcp.lo), dp.hi.min(hcp.hi + 6)),
        tp: (tp.lo.max(hcp.lo), tp.hi.min(hcp.hi + 8)),
        hcp: (hcp.lo, hcp.hi),
    };
    Ok((view, slam::knowledge_key(&k, t)))
}

fn suit_of(s: &str) -> Result<usize, String> {
    match s {
        "C" | "c" => Ok(0),
        "D" | "d" => Ok(1),
        "H" | "h" => Ok(2),
        "S" | "s" => Ok(3),
        _ => Err(format!("--trump {s}: S, H, D or C")),
    }
}

fn range(text: &str) -> Result<(i32, i32), String> {
    let (a, b) = text.split_once('-').unwrap_or((text, text));
    Ok((
        a.parse().map_err(|_| format!("bad range {text}"))?,
        b.parse().map_err(|_| format!("bad range {text}"))?,
    ))
}

fn view_of(text: &str) -> Result<PartnerView, String> {
    let mut v = PartnerView {
        len: (0, 13),
        dp: (0, 40),
        tp: (0, 40),
        hcp: (0, 37),
    };
    for part in text.split(',').filter(|p| !p.is_empty()) {
        let (k, r) = part
            .split_once('=')
            .ok_or_else(|| format!("bad part {part}"))?;
        match k {
            "len" => v.len = range(r)?,
            "dp" => v.dp = range(r)?,
            "tp" => v.tp = range(r)?,
            "hcp" => v.hcp = range(r)?,
            _ => return Err(format!("unknown partner key {k} (len, dp, tp, hcp)")),
        }
    }
    Ok(v)
}

fn pct(x: f64) -> String {
    format!("{:5.1}", 100.0 * x)
}

fn state(mine: &Facts, t: usize, v: &PartnerView, c: i32) {
    let Some(o) = slam::odds(mine, t, v, [1.0, 0.0, 0.0, 0.0]) else {
        println!("no table row (too few deals)");
        return;
    };
    println!(
        "P(11+) {}  P(12+) {}  P(13) {}  ({} deals)",
        pct(o.p11),
        pct(o.p12),
        pct(o.p13),
        o.n
    );
    let top = PartnerView {
        dp: (v.dp.1, v.dp.1),
        tp: (v.tp.1, v.tp.1),
        hcp: (v.hcp.1, v.hcp.1),
        ..*v
    };
    let otop = slam::odds(mine, t, &top, [1.0, 0.0, 0.0, 0.0]);
    for (vul, imps) in [(false, true), (true, true), (false, false)] {
        for level in [6, 7] {
            let st = slam::stakes(level, t < 2, vul, imps);
            let p = if level == 7 { o.p13 } else { o.p12 };
            let ptop = otop.map_or(p, |x| if level == 7 { x.p13 } else { x.p12 });
            let w = slam::worth(
                level,
                st,
                slam::Ctx {
                    minor: t < 2,
                    vul,
                    imps,
                },
                f64::from(c) / 100.0,
                p,
                ptop,
                &o.by_missing,
                false,
            );
            println!(
                "  {}{} {} {:?}   (break-even {:.0}%, G {} L {})",
                level,
                ["C", "D", "H", "S"][t],
                format!(
                    "{} {}",
                    if vul { "vul" } else { "nv " },
                    if imps { "IMPs" } else { "MP  " }
                ),
                w,
                100.0 * slam::p_star(st, f64::from(c) / 100.0),
                st.g,
                st.l
            );
        }
    }
}

struct Board {
    deal: Deal,
    tricks: [[i32; 5]; 4], // declarer N E S W by strain C D H S NT
    index: usize,
}

fn parse(path: &PathBuf, limit: Option<usize>) -> Result<Vec<Board>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path:?}: {e}"))?;
    let mut out = Vec::new();
    let mut deal: Option<Deal> = None;
    let mut tricks = [[-1i32; 5]; 4];
    let mut in_table = false;
    let flush = |deal: &mut Option<Deal>, tricks: &mut [[i32; 5]; 4], out: &mut Vec<Board>| {
        if let Some(d) = deal.take() {
            if tricks.iter().all(|r| r.iter().all(|&t| t >= 0)) {
                let index = out.len();
                out.push(Board {
                    deal: d,
                    tricks: *tricks,
                    index,
                });
            }
        }
        *tricks = [[-1; 5]; 4];
    };
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with("[Deal ") {
            flush(&mut deal, &mut tricks, &mut out);
            if limit.is_some_and(|l| out.len() >= l) {
                break;
            }
            let v = line.trim_start_matches("[Deal \"").trim_end_matches("\"]");
            deal = Deal::from_pbn(v);
            in_table = false;
        } else if line.starts_with("[OptimumResultTable") {
            in_table = true;
        } else if line.starts_with('[') || line.is_empty() {
            in_table = false;
        } else if in_table {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() == 3 {
                let d = match p[0] {
                    "N" => 0,
                    "E" => 1,
                    "S" => 2,
                    "W" => 3,
                    _ => continue,
                };
                let s = match p[1] {
                    "C" => 0,
                    "D" => 1,
                    "H" => 2,
                    "S" => 3,
                    "NT" => 4,
                    _ => continue,
                };
                tricks[d][s] = p[2].parse().unwrap_or(-1);
            }
        }
    }
    flush(&mut deal, &mut tricks, &mut out);
    Ok(out)
}

/// The NS trump suit: the longest combined fit of eight or more, a major in a tie.
fn trump_of(n: &Facts, s: &Facts) -> Option<usize> {
    let mut best: Option<(i32, usize)> = None;
    for t in [0usize, 1, 2, 3] {
        let l = n.len[t] + s.len[t];
        if l >= 8 && best.is_none_or(|(bl, bt)| l > bl || (l == bl && t > bt)) {
            best = Some((l, t));
        }
    }
    best.map(|(_, t)| t)
}

pub fn run(a: SlamCheckArgs) -> Result<(), String> {
    let t = suit_of(&a.trump)?;
    if let Some(auction) = &a.auction {
        let (view, key) = from_auction(&a, auction, t)?;
        let row = slam::bid_row(&key);
        let kcw = [1.0, 0.0, 0.0, 0.0];
        let mine = match &a.hand {
            Some(h) => Some(Facts::new(
                &Hand::from_pbn(h).ok_or_else(|| format!("bad hand {h:?}"))?,
            )),
            None => None,
        };
        let avg = mine.as_ref().and_then(|m| slam::odds(m, t, &view, kcw));
        let bid = mine
            .as_ref()
            .and_then(|m| row.and_then(|r| slam::odds_with(m, t, &view, kcw, Some(r))));
        let f = |o: Option<slam::Odds>| {
            o.map_or(
                serde_json::Value::Null,
                |o| serde_json::json!({"p11": o.p11, "p12": o.p12, "p13": o.p13, "n": o.n}),
            )
        };
        if a.json {
            println!(
                "{}",
                serde_json::json!({
                    "key": key,
                    "view": {"len": [view.len.0, view.len.1], "dp": [view.dp.0, view.dp.1],
                             "tp": [view.tp.0, view.tp.1], "hcp": [view.hcp.0, view.hcp.1]},
                    "row": row.map(|r| r.deals),
                    "avg": f(avg),
                    "bid": f(bid),
                })
            );
        } else {
            println!("key: {key}");
            println!(
                "view: len={}-{},dp={}-{},tp={}-{},hcp={}-{}",
                view.len.0,
                view.len.1,
                view.dp.0,
                view.dp.1,
                view.tp.0,
                view.tp.1,
                view.hcp.0,
                view.hcp.1
            );
            println!(
                "bid-filtered row: {}",
                row.map_or("none".to_string(), |r| format!("{} deals", r.deals))
            );
            if let Some(m) = &mine {
                println!("average over the range:");
                state(m, t, &view, a.c);
                if let Some(r) = row {
                    if let Some(o) = slam::odds_with(m, t, &view, kcw, Some(r)) {
                        println!(
                            "bid-filtered: P(11+) {}  P(12+) {}  P(13) {}",
                            pct(o.p11),
                            pct(o.p12),
                            pct(o.p13)
                        );
                    }
                }
            }
        }
        return Ok(());
    }
    if let Some(h) = &a.hand {
        let hand = Hand::from_pbn(h).ok_or_else(|| format!("bad hand {h:?}"))?;
        let mine = Facts::new(&hand);
        state(&mine, t, &view_of(&a.partner)?, a.c);
        return Ok(());
    }
    let Some(path) = &a.pbn else {
        return Err("give --hand and --partner, or --pbn FILE".into());
    };
    let boards = parse(path, a.limit)?;
    // Layer 1: predicted against observed.
    let mut bins = vec![[[0u64; 4]; 2]; 20]; // [bin][half] n, makes12, makes13, sum predicted12 (x1000)
    let mut bins13 = vec![[[0u64; 4]; 2]; 20];
    let mut n_states = 0usize;
    // Layer 2: gains over always stopping (one level down), per (vul, imps).
    let mut gains = [[0f64; 3]; 4]; // [vul*2+imps][worth, always-bid, bid-rate*n]
    let mut counts = [0u64; 4];
    let mut thin = 0usize;
    for b in &boards {
        let south = Facts::new(b.deal.hand(Direction::South));
        let north = Facts::new(b.deal.hand(Direction::North));
        let Some(tr) = trump_of(&north, &south) else {
            continue;
        };
        if a.equal && north.len[tr] != south.len[tr] {
            continue;
        }
        let (lp, pp) = (a.len_band, a.pts_band);
        let nl = north.len[tr];
        let (dpc, tpc) = (
            north.hcp + north.length_points(),
            north.total_points(Some(tr)),
        );
        let view = if a.centered {
            PartnerView {
                len: ((nl - lp).max(0), nl + lp),
                dp: (dpc - pp, dpc + pp),
                tp: (tpc - pp, tpc + pp),
                hcp: (north.hcp - pp, north.hcp + pp),
            }
        } else {
            PartnerView {
                len: (nl - nl % 2, nl - nl % 2 + 1),
                dp: (dpc - dpc % 5, dpc - dpc % 5 + 4),
                tp: (tpc - tpc % 5, tpc - tpc % 5 + 4),
                hcp: (north.hcp - north.hcp % 5, north.hcp - north.hcp % 5 + 4),
            }
        };
        let Some(o) = slam::odds(&south, tr, &view, [1.0, 0.0, 0.0, 0.0]) else {
            thin += 1;
            continue;
        };
        let t_n = b.tricks[0][tr]; // north declares
        let half = b.index % 2;
        n_states += 1;
        for (p, makes, store) in [
            (o.p12, t_n >= 12, &mut bins),
            (o.p13, t_n >= 13, &mut bins13),
        ] {
            let bin = ((p * 20.0) as usize).min(19);
            store[bin][half][0] += 1;
            store[bin][half][1] += u64::from(makes);
            store[bin][half][3] += (p * 1000.0) as u64;
        }
        // Layer 2 at the stated level over one lower.
        let level = a.level;
        let p = if level == 7 { o.p13 } else { o.p12 };
        let top = PartnerView {
            dp: (view.dp.1, view.dp.1),
            tp: (view.tp.1, view.tp.1),
            hcp: (view.hcp.1, view.hcp.1),
            ..view
        };
        let ptop = slam::odds(&south, tr, &top, [1.0, 0.0, 0.0, 0.0]).map_or(p, |x| {
            if level == 7 {
                x.p13
            } else {
                x.p12
            }
        });
        let missing = {
            let pair = south.keycards(Some(tr)) + north.keycards(Some(tr));
            (5 - pair).clamp(0, 2) as usize
        };
        for vi in 0..4 {
            let (vul, imps) = (vi / 2 == 1, vi % 2 == 0);
            let st = slam::stakes(level, tr < 2, vul, imps);
            let w = slam::worth(
                level,
                st,
                slam::Ctx {
                    minor: tr < 2,
                    vul,
                    imps,
                },
                f64::from(a.c) / 100.0,
                p,
                ptop,
                &o.by_missing,
                false,
            );
            // The contract each choice ends in, and what it is measured against: bidding the
            // slam over one level less, or an ask: six (five) by the keycards missing, over game.
            let (fin, base) = match w {
                slam::Worth::Yes => (level, level - 1),
                slam::Worth::Ask => slam::ask_contract(level, tr < 2, missing),
                _ => (level - 1, level - 1),
            };
            let bid = fin != base;
            let chosen = if bid {
                let d = slam::score(fin, t_n, vul, tr < 2) - slam::score(base, t_n, vul, tr < 2);
                if imps {
                    f64::from(slam::imps(d))
                } else {
                    f64::from(d.signum())
                }
            } else {
                0.0
            };
            gains[vi][0] += chosen;
            gains[vi][1] += slam_gain(level, t_n, vul, tr < 2, imps);
            gains[vi][2] += f64::from(u8::from(bid));
            counts[vi] += 1;
        }
    }
    println!(
        "{} deals read, {} states ({} with too few table deals), trump = the NS fit, North's hand known to {}",
        boards.len(),
        n_states,
        thin,
        if a.centered {
            format!("+-{} cards and +-{} points", a.len_band, a.pts_band)
        } else {
            "a window: trump length in a pair (0-1, 2-3, ..), points in fives".to_string()
        }
    );
    for (title, store) in [("12+ tricks", &bins), ("13 tricks", &bins13)] {
        println!("\nLayer 1 calibration, {title}: predicted band, states, mean predicted, observed (even / odd halves)");
        for (i, bin) in store.iter().enumerate() {
            let n = bin[0][0] + bin[1][0];
            if n == 0 {
                continue;
            }
            let k = bin[0][1] + bin[1][1];
            let pred = (bin[0][3] + bin[1][3]) as f64 / 1000.0 / n as f64;
            let half = |h: usize| {
                if bin[h][0] == 0 {
                    "  -  ".to_string()
                } else {
                    pct(bin[h][1] as f64 / bin[h][0] as f64)
                }
            };
            println!(
                "  {:3}-{:3}%  {:7}  {}  {}   ({} / {})",
                i * 5,
                i * 5 + 5,
                n,
                pct(pred),
                pct(k as f64 / n as f64),
                half(0),
                half(1)
            );
        }
    }
    println!(
        "\nLayer 2, level {} over {}: gain per deal against always stopping at {} (c = {}%)",
        a.level,
        a.level - 1,
        a.level - 1,
        a.c
    );
    println!("  vul    scoring   worth's choice   always bid   bid rate");
    for vi in 0..4 {
        let n = counts[vi].max(1) as f64;
        println!(
            "  {:5}  {:6}   {:14.3}   {:10.3}   {:6.1}%",
            if vi / 2 == 1 { "vul" } else { "nv" },
            if vi % 2 == 0 { "IMPs" } else { "MP" },
            gains[vi][0] / n,
            gains[vi][1] / n,
            100.0 * gains[vi][2] / n
        );
    }
    Ok(())
}

/// Bidding `level` over one lower, at `tricks`, in IMPs or (matchpoints) the sign.
fn slam_gain(level: i32, tricks: i32, vul: bool, minor: bool, imps: bool) -> f64 {
    let d = slam::score(level, tricks, vul, minor) - slam::score(level - 1, tricks, vul, minor);
    if imps {
        f64::from(slam::imps(d))
    } else {
        f64::from(d.signum())
    }
}
