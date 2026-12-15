//! `rbb select`: deals of an index that satisfy a dealer3 condition, written
//! out or counted (docs/INDEX.md).
//!
//! Conditions are dealer3's language, parsed and evaluated by its crates, so
//! `hcp(north) >= 15 && shape(north, any 4333 + any 4432 + any 5332)` means
//! here what it means in a script. `tricks()`, `dds()` and `par()` read the
//! stored double-dummy table (rotated with the deal) and never solve; a deal
//! with no stored table is skipped, and counted, when a condition asks for
//! one.
//!
//! The features file serves as a prefilter: top-level `&&` conjuncts of the
//! form `hcp(SEAT) OP N` and `shape(SEAT, any 4333 + any 4432 + any 5332)`
//! are checked on the precomputed bytes before dealer3 sees the deal. The
//! prefilter only discards deals the condition would reject (`--no-prefilter`
//! turns it off; the tests compare the two).
//!
//! Deals and double-dummy tables of the Pavlicek source are (c) 2007 Richard
//! Pavlicek, rpbridge.net, used with his permission.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

use bridge_types::{DdTable, Direction, Vulnerability};
use dealer_core::Position;
use dealer_dds::DealTricks;
use dealer_eval::{eval, EvalContext, VarCache, Variables};
use dealer_parser::{parse_program, Expr, Program, Statement};
use rayon::prelude::*;

use crate::index::{self, Masks, Result, Row, Source};

static NO_VARIABLES: LazyLock<Variables<'static>> = LazyLock::new(Variables::default);

pub struct Args {
    pub from: String,
    pub where_: String,
    pub rotate: bool,
    pub limit: Option<usize>,
    pub count: bool,
    pub rate: Option<String>,
    pub by: Option<String>,
    pub pbn: Option<PathBuf>,
    pub ids: Option<PathBuf>,
    pub json: Option<PathBuf>,
    pub vul: String,
    pub no_prefilter: bool,
    pub source_tag: Option<String>,
}

struct Compiled {
    program: Program,
}

impl Compiled {
    fn parse(text: &str, what: &str) -> Result<Compiled> {
        let program = parse_program(&format!("condition {text}\n")).map_err(|e| {
            format!(
                "{what} {text:?}: {}",
                e.message.lines().last().unwrap_or("")
            )
        })?;
        let ok = program
            .statements
            .iter()
            .any(|s| matches!(s, Statement::Condition(_)));
        if !ok {
            return Err(format!("{what} {text:?} is not an expression").into());
        }
        Ok(Compiled { program })
    }

    fn expr(&self) -> &Expr {
        self.program
            .statements
            .iter()
            .find_map(|s| {
                if let Statement::Condition(e) = s {
                    Some(e)
                } else {
                    None
                }
            })
            .expect("checked at parse")
    }
}

fn wants_dd(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    ["tricks(", "dds(", "par(", "score("]
        .iter()
        .any(|f| t.contains(f))
}

// ------------------------------------------------------------- prefilter

#[derive(Debug, Clone, Copy, PartialEq)]
enum Op {
    Ge,
    Le,
    Gt,
    Lt,
    Eq,
    Ne,
}

#[derive(Debug, Default)]
struct Pre {
    hcp: Vec<(usize, Op, i32)>,
    balanced: Vec<usize>,
}

fn seat_of(name: &str) -> Option<usize> {
    match name {
        "north" => Some(0),
        "east" => Some(1),
        "south" => Some(2),
        "west" => Some(3),
        _ => None,
    }
}

/// Split at top-level `&&`; `None` when the text has a top-level `||` or `!`
/// (nothing is then safe to lift).
fn conjuncts(text: &str) -> Option<Vec<String>> {
    let b: Vec<char> = text.chars().collect();
    let (mut depth, mut start) = (0i32, 0usize);
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            '(' => depth += 1,
            ')' => depth -= 1,
            '|' if depth == 0 && b.get(i + 1) == Some(&'|') => return None,
            '!' if depth == 0 && b.get(i + 1) != Some(&'=') => return None,
            '&' if depth == 0 && b.get(i + 1) == Some(&'&') => {
                out.push(b[start..i].iter().collect());
                start = i + 2;
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(b[start..].iter().collect());
    Some(out)
}

fn strip_parens(mut s: &str) -> &str {
    loop {
        let t = s.trim();
        if t.starts_with('(') && t.ends_with(')') {
            let inner = &t[1..t.len() - 1];
            let mut d = 0i32;
            let balanced = inner.chars().all(|c| {
                if c == '(' {
                    d += 1
                } else if c == ')' {
                    d -= 1
                }
                d >= 0
            }) && d == 0;
            if balanced {
                s = inner;
                continue;
            }
        }
        return t;
    }
}

impl Pre {
    fn from_condition(text: &str) -> Pre {
        let mut pre = Pre::default();
        let Some(parts) = conjuncts(text) else {
            return pre;
        };
        for p in parts {
            let c: String = strip_parens(&p)
                .to_ascii_lowercase()
                .split_whitespace()
                .collect();
            if let Some(rest) = c.strip_prefix("hcp(") {
                if let Some((seat, tail)) = rest.split_once(')') {
                    let Some(s) = seat_of(seat) else { continue };
                    let (op, num) = if let Some(n) = tail.strip_prefix(">=") {
                        (Op::Ge, n)
                    } else if let Some(n) = tail.strip_prefix("<=") {
                        (Op::Le, n)
                    } else if let Some(n) = tail.strip_prefix("==") {
                        (Op::Eq, n)
                    } else if let Some(n) = tail.strip_prefix("!=") {
                        (Op::Ne, n)
                    } else if let Some(n) = tail.strip_prefix('>') {
                        (Op::Gt, n)
                    } else if let Some(n) = tail.strip_prefix('<') {
                        (Op::Lt, n)
                    } else {
                        continue;
                    };
                    if let Ok(n) = num.parse::<i32>() {
                        pre.hcp.push((s, op, n));
                    }
                }
            } else if let Some(rest) = c.strip_prefix("shape(") {
                if let Some((seat, pat)) = rest.split_once(',') {
                    let Some(s) = seat_of(seat) else { continue };
                    let pat = pat.strip_suffix(')').unwrap_or(pat);
                    let mut parts: Vec<&str> = pat.split('+').collect();
                    parts.sort_unstable();
                    if parts == ["any4333", "any4432", "any5332"] {
                        pre.balanced.push(s);
                    }
                }
            }
        }
        pre
    }

    fn is_empty(&self) -> bool {
        self.hcp.is_empty() && self.balanced.is_empty()
    }

    /// Whether a deal in rotation `r` (16 feature bytes) can still match.
    fn ok(&self, f: &[u8]) -> bool {
        for &(s, op, n) in &self.hcp {
            let h = f[s * 4] as i32;
            let pass = match op {
                Op::Ge => h >= n,
                Op::Le => h <= n,
                Op::Gt => h > n,
                Op::Lt => h < n,
                Op::Eq => h == n,
                Op::Ne => h != n,
            };
            if !pass {
                return false;
            }
        }
        self.balanced
            .iter()
            .all(|&s| f[s * 4 + 3] & index::F_BALANCED != 0)
    }
}

// ----------------------------------------------------------------- query

const DIRS: [Position; 4] = [
    Position::North,
    Position::East,
    Position::South,
    Position::West,
];
const SUITS: [bridge_types::Suit; 4] = [
    bridge_types::Suit::Spades,
    bridge_types::Suit::Hearts,
    bridge_types::Suit::Diamonds,
    bridge_types::Suit::Clubs,
];
const RANKS: [bridge_types::Rank; 13] = [
    bridge_types::Rank::Ace,
    bridge_types::Rank::King,
    bridge_types::Rank::Queen,
    bridge_types::Rank::Jack,
    bridge_types::Rank::Ten,
    bridge_types::Rank::Nine,
    bridge_types::Rank::Eight,
    bridge_types::Rank::Seven,
    bridge_types::Rank::Six,
    bridge_types::Rank::Five,
    bridge_types::Rank::Four,
    bridge_types::Rank::Three,
    bridge_types::Rank::Two,
];

fn core_deal(m: &Masks, r: usize) -> dealer_core::Deal {
    let mut d = dealer_core::Deal::new();
    for (s, dir) in DIRS.iter().enumerate() {
        let h = m[(s + 4 - r) % 4];
        let hand = d.hand_mut(*dir);
        for i in 0..52 {
            if h >> i & 1 == 1 {
                hand.add_card(bridge_types::Card::new(SUITS[i / 13], RANKS[i % 13]));
            }
        }
    }
    d
}

#[derive(Clone, Copy)]
struct Hit {
    index: u64,
    rot: u8,
    by: i32,
    rate: bool,
}

struct Ctx<'a> {
    where_: &'a Compiled,
    rate: Option<&'a Compiled>,
    by: Option<&'a Compiled>,
    needs_dd: bool,
    vul: dealer_core::Vulnerability,
}

fn eval_expr(
    e: &Expr,
    deal: &dealer_core::Deal,
    dd: &DealTricks,
    vul: dealer_core::Vulnerability,
    cache: &mut VarCache<'static>,
) -> std::result::Result<i32, String> {
    let c = cache.start_deal();
    let ctx = EvalContext::for_deal(deal, &NO_VARIABLES, None, vul, dd, c);
    eval(e, &ctx).map_err(|e| format!("{e:?}"))
}

fn dd_for(row: &Row, r: usize) -> Option<DdTable> {
    index::dd_raw(&row.rec).map(|raw| index::dd_table(&raw, r))
}

pub fn run(a: Args) -> Result<()> {
    let where_ = Compiled::parse(&a.where_, "--where")?;
    let rate = a
        .rate
        .as_deref()
        .map(|t| Compiled::parse(t, "--rate"))
        .transpose()?;
    let by =
        a.by.as_deref()
            .map(|t| Compiled::parse(t, "--by"))
            .transpose()?;
    if by.is_some() && rate.is_none() {
        return Err("--by goes with --rate".into());
    }
    let needs_dd = wants_dd(&a.where_)
        || a.rate.as_deref().is_some_and(wants_dd)
        || a.by.as_deref().is_some_and(wants_dd);
    let vul_core = match a.vul.to_ascii_lowercase().as_str() {
        "none" | "-" => dealer_core::Vulnerability::None,
        "ns" => dealer_core::Vulnerability::NorthSouth,
        "ew" => dealer_core::Vulnerability::EastWest,
        "all" | "both" => dealer_core::Vulnerability::Both,
        v => return Err(format!("--vul {v:?}: none, ns, ew or all").into()),
    };
    let src = Source::open(&a.from, !a.no_prefilter)?;
    let pre = if a.no_prefilter || !src.has_features() {
        Pre::default()
    } else {
        Pre::from_condition(&a.where_)
    };
    let ctx = Ctx {
        where_: &where_,
        rate: rate.as_ref(),
        by: by.as_ref(),
        needs_dd,
        vul: vul_core,
    };
    let rots: &[usize] = if a.rotate { &[0, 1, 2, 3] } else { &[0] };
    let total = src.len();
    let started = std::time::Instant::now();

    let error: Mutex<Option<String>> = Mutex::new(None);
    let skipped = std::sync::atomic::AtomicU64::new(0);
    let scanned = std::sync::atomic::AtomicU64::new(0);
    let mut hits: Vec<Hit> = Vec::new();
    const CHUNK: u64 = 1 << 18;
    let mut pos = 0u64;
    let mut reached = 0u64;
    while pos < total {
        let end = (pos + CHUNK).min(total);
        let part: Vec<Hit> = (pos..end)
            .into_par_iter()
            .map_init(
                || VarCache::<'static>::new(),
                |cache, k| {
                    let row = src.row(k);
                    let mut out = Vec::new();
                    let Some(m) = index::masks(&row.rec) else {
                        return out;
                    };
                    let dd_raw = index::dd_raw(&row.rec);
                    for &r in rots {
                        if let Some(f) = row.features {
                            if !pre.ok(&f[r * 16..r * 16 + 16]) {
                                continue;
                            }
                        }
                        scanned.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let deal = core_deal(&m, r);
                        let dd = match (&dd_raw, ctx.needs_dd) {
                            (Some(raw), true) => DealTricks::from_table(&index::dd_table(raw, r)),
                            (None, true) => {
                                skipped.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                continue;
                            }
                            _ => DealTricks::nothing(),
                        };
                        let step = (|| -> std::result::Result<Option<Hit>, String> {
                            if eval_expr(ctx.where_.expr(), &deal, &dd, ctx.vul, cache)? == 0 {
                                return Ok(None);
                            }
                            let rate = match ctx.rate {
                                Some(e) => eval_expr(e.expr(), &deal, &dd, ctx.vul, cache)? != 0,
                                None => false,
                            };
                            let by = match ctx.by {
                                Some(e) => eval_expr(e.expr(), &deal, &dd, ctx.vul, cache)?,
                                None => 0,
                            };
                            Ok(Some(Hit {
                                index: row.index,
                                rot: r as u8,
                                by,
                                rate,
                            }))
                        })();
                        match step {
                            Ok(Some(h)) => out.push(h),
                            Ok(None) => {}
                            Err(e) => {
                                error.lock().unwrap().get_or_insert(e);
                            }
                        }
                    }
                    out
                },
            )
            .flatten_iter()
            .collect();
        hits.extend(part);
        reached = end;
        if let Some(e) = error.lock().unwrap().take() {
            return Err(format!("evaluating the condition: {e}").into());
        }
        if let Some(l) = a.limit {
            if hits.len() >= l {
                hits.truncate(l);
                break;
            }
        }
        pos = end;
    }
    let secs = started.elapsed().as_secs_f64();
    let skipped = skipped.into_inner();
    eprintln!(
        "{} deals x {} rotation{}: {} matched in {secs:.1} s ({} reached dealer3 after the prefilter{}{})",
        reached,
        rots.len(),
        if rots.len() == 1 { "" } else { "s" },
        hits.len(),
        scanned.into_inner(),
        if pre.is_empty() { ", no prefilter" } else { "" },
        if skipped > 0 { format!("; {skipped} skipped, no stored table") } else { String::new() }
    );

    if a.rate.is_some() {
        print_rate(&src, &hits, a.by.is_some());
    }
    if a.count {
        println!("{}", hits.len());
    }
    if let Some(p) = &a.ids {
        write_ids(p, &hits)?;
    }
    if a.pbn.is_some() || a.json.is_some() {
        write_deals(&src, &hits, &a)?;
    }
    if !a.count && a.rate.is_none() && a.ids.is_none() && a.pbn.is_none() && a.json.is_none() {
        println!("{}", hits.len());
    }
    Ok(())
}

// ---------------------------------------------------------------- output

fn wilson(k: u64, n: u64) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let (k, n) = (k as f64, n as f64);
    let z = 1.96f64;
    let p = k / n;
    let d = 1.0 + z * z / n;
    let c = p + z * z / (2.0 * n);
    let h = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt();
    ((c - h) / d, (c + h) / d)
}

fn print_rate(src: &Source, hits: &[Hit], by: bool) {
    use std::collections::BTreeMap;
    // key -> [n, hits, n_even, hits_even, n_odd, hits_odd]
    let mut rows: BTreeMap<i32, [u64; 6]> = BTreeMap::new();
    for h in hits {
        let e = rows.entry(if by { h.by } else { 0 }).or_default();
        let half = if src.position(h.index) % 2 == 0 { 2 } else { 4 };
        e[0] += 1;
        e[half] += 1;
        if h.rate {
            e[1] += 1;
            e[half + 1] += 1;
        }
    }
    println!(
        "{:>8} {:>9} {:>9}  {:>6}  {:>15}  {:>6} {:>6}",
        if by { "by" } else { "" },
        "n",
        "rate n",
        "rate",
        "95% CI",
        "even",
        "odd"
    );
    let pct = |k: u64, n: u64| {
        if n == 0 {
            f64::NAN
        } else {
            k as f64 / n as f64
        }
    };
    let mut all = [0u64; 6];
    for (k, e) in &rows {
        for i in 0..6 {
            all[i] += e[i];
        }
        let (lo, hi) = wilson(e[1], e[0]);
        println!(
            "{:>8} {:>9} {:>9}  {:>6.3}  {:>7.3}-{:<7.3}  {:>6.3} {:>6.3}",
            if by { k.to_string() } else { "all".into() },
            e[0],
            e[1],
            pct(e[1], e[0]),
            lo,
            hi,
            pct(e[3], e[2]),
            pct(e[5], e[4])
        );
    }
    if by && rows.len() > 1 {
        let (lo, hi) = wilson(all[1], all[0]);
        println!(
            "{:>8} {:>9} {:>9}  {:>6.3}  {:>7.3}-{:<7.3}  {:>6.3} {:>6.3}",
            "pooled",
            all[0],
            all[1],
            pct(all[1], all[0]),
            lo,
            hi,
            pct(all[3], all[2]),
            pct(all[5], all[4])
        );
    }
}

fn write_ids(path: &PathBuf, hits: &[Hit]) -> Result<()> {
    if path.extension().is_some_and(|e| e == "bin") {
        // u32 LE: index << 2 | rotation
        let mut b = Vec::with_capacity(hits.len() * 4);
        for h in hits {
            b.extend_from_slice(&(((h.index as u32) << 2) | h.rot as u32).to_le_bytes());
        }
        fs::write(path, b)?;
    } else {
        let mut s = String::new();
        for h in hits {
            s += &format!("{} {}\n", h.index, h.rot);
        }
        fs::write(path, s)?;
    }
    Ok(())
}

fn vul_name(v: u8) -> &'static str {
    ["None", "NS", "EW", "All"][v as usize & 3]
}

/// Vulnerability code 0-3 as `bridge_types`.
fn vul_of(v: u8) -> Vulnerability {
    [
        Vulnerability::None,
        Vulnerability::NorthSouth,
        Vulnerability::EastWest,
        Vulnerability::Both,
    ][v as usize & 3]
}

fn write_deals(src: &Source, hits: &[Hit], a: &Args) -> Result<()> {
    let tag = a.source_tag.clone().unwrap_or_else(|| src.tag.to_string());
    let mut pbn = a.pbn.as_ref().map(|_| String::new());
    let mut json: Option<Box<dyn Write>> = match &a.json {
        Some(p) if p.as_os_str() == "-" => Some(Box::new(std::io::stdout())),
        Some(p) => Some(Box::new(std::io::BufWriter::new(fs::File::create(p)?))),
        None => None,
    };
    for (n, h) in hits.iter().enumerate() {
        let board = n as u32 + 1;
        let row = src.by_index(h.index);
        let r = h.rot as usize;
        let m = index::masks(&row.rec).ok_or("separator record")?;
        let deal = bridge_types::Deal::from(&core_deal(&m, r));
        let table = dd_for(&row, r);
        let (dealer, vul) = match (row.dealer, row.vul) {
            (Some(d), Some(v)) => {
                // Rotation moves the dealer with the hands; the vulnerability
                // swaps sides on an odd rotation.
                let v = if r % 2 == 1 && (v == 1 || v == 2) {
                    3 - v
                } else {
                    v
                };
                (
                    Direction::from_index((d as usize + r) % 4).unwrap(),
                    vul_of(v),
                )
            }
            _ => (
                bridge_types::dealer_from_board_number(board),
                Vulnerability::from_board_number(board),
            ),
        };
        let key = index::hex(&row.rec[..index::KEY_LEN]);
        let dealt = deal.to_pbn(Direction::North);
        if let Some(out) = pbn.as_mut() {
            out.push_str(&format!(
                "[Event \"rbb select {}\"]\n[Board \"{board}\"]\n[Dealer \"{}\"]\n[Vulnerable \"{}\"]\n[Deal \"{dealt}\"]\n[Source \"{tag}\"]\n[DealKey \"{key}\"]\n[RecordIndex \"{}\"]\n[Rotation \"{r}\"]\n",
                a.from,
                dealer.to_char(),
                vul.to_pbn(),
                h.index
            ));
            if let Some(t) = &table {
                out.push_str(&format!(
                    "[OptimumResultTable \"{}\"]\n",
                    bridge_encodings::pbn::optimum_result_table_header(t)
                ));
                for line in bridge_encodings::pbn::optimum_result_table_rows(t) {
                    out.push_str(&line);
                    out.push('\n');
                }
            }
            out.push('\n');
        }
        if let Some(w) = json.as_mut() {
            let mut o = serde_json::json!({
                "board": board,
                "dealer": dealer.to_char().to_string(),
                "vul": vul.to_pbn(),
                "deal": dealt,
                "source": tag,
                "record": h.index,
                "rotation": r,
                "key": key,
            });
            if let Some(t) = &table {
                let mut tricks = serde_json::Map::new();
                for d in bridge_types::DECLARERS {
                    let row: Vec<u8> = bridge_types::STRAINS
                        .iter()
                        .map(|s| t.tricks(d, *s))
                        .collect();
                    tricks.insert(d.to_char().to_string(), row.into());
                }
                o["tricks"] = tricks.into();
                let (par_ns, par) = rbb_compare::par::par_ns(t, vul);
                o["par_ns"] = par_ns.into();
                o["par"] = par.into();
            }
            if a.rate.is_some() {
                o["rate"] = h.rate.into();
            }
            if a.by.is_some() {
                o["by"] = h.by.into();
            }
            writeln!(w, "{o}")?;
        }
    }
    if let (Some(p), Some(s)) = (&a.pbn, pbn) {
        fs::write(p, s)?;
    }
    if let Some(mut w) = json {
        w.flush()?;
    }
    let _ = vul_name;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conjuncts_lift_only_what_is_safe() {
        let p = Pre::from_condition("hcp(north)>=15 && hcp(north) <= 17 && shape(north, any 4333+any 4432+any 5332) && hearts(south)<4");
        assert_eq!(p.hcp.len(), 2);
        assert_eq!(p.balanced, vec![0]);
        assert!(Pre::from_condition("hcp(north)>=15 || hcp(south)>=15").is_empty());
        assert!(Pre::from_condition("!(hcp(north)>=15)").is_empty());
        assert_eq!(
            Pre::from_condition("(hcp(east) > 9)").hcp,
            vec![(1, Op::Gt, 9)]
        );
    }

    #[test]
    fn prefilter_reads_feature_bytes() {
        let p =
            Pre::from_condition("hcp(south) >= 12 && shape(south, any 4333 + any 4432 + any 5332)");
        let mut f = [0u8; 16];
        f[2 * 4] = 12;
        f[2 * 4 + 3] = index::F_BALANCED;
        assert!(p.ok(&f));
        f[2 * 4] = 11;
        assert!(!p.ok(&f));
    }

    #[test]
    fn a_condition_evaluates_on_a_supplied_deal() {
        // The condition language runs against a deal we hand it, with a table we hand it.
        let deal = bridge_types::Deal::from_pbn(
            "N:AKJ642.742.Q5.J7 T.A953.T942.K953 98.KJ6.AK87.AQ62 Q753.QT8.J63.T84",
        )
        .unwrap();
        let core = dealer_core::Deal::try_from(&deal).unwrap();
        let mut t = DdTable::new();
        for d in bridge_types::DECLARERS {
            for s in bridge_types::STRAINS {
                t.set(d, s, 9);
            }
        }
        t.set(Direction::North, bridge_types::Strain::NoTrump, 11);
        let dd = DealTricks::from_table(&t);
        let mut cache = VarCache::new();
        let c = Compiled::parse("hcp(north) == 11 && tricks(north, notrumps) >= 11", "t").unwrap();
        assert_eq!(
            eval_expr(
                c.expr(),
                &core,
                &dd,
                dealer_core::Vulnerability::None,
                &mut cache
            ),
            Ok(1)
        );
        let c = Compiled::parse("tricks(south, notrumps) >= 11", "t").unwrap();
        assert_eq!(
            eval_expr(
                c.expr(),
                &core,
                &dd,
                dealer_core::Vulnerability::None,
                &mut cache
            ),
            Ok(0)
        );
    }

    #[test]
    fn wilson_brackets_the_rate() {
        let (lo, hi) = wilson(363, 1000);
        assert!(lo < 0.363 && 0.363 < hi && hi - lo < 0.07);
    }
}
