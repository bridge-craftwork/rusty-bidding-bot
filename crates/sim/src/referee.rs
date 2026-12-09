//! The referee: what a final contract is worth to us on one sampled deal.
//!
//! At double dummy, or at real play: the DD tricks plus a delta drawn from
//! a table of actual minus DD tricks by level, strain class and DD margin
//! (`probes/declarer-dd/ab_rescore.py`), every candidate at the same
//! quantile, the expectation over the quantiles. Our own failing undoubled
//! contract is p-weighted on each draw, p × doubled + (1 − p) × undoubled,
//! with p at the drawn down count (decision-points design §2.3: spread
//! first, then p). The opponents' contract stands as the auction leaves it
//! (doubling it is a candidate of its own), as in the offline check.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use bridge_types::{Direction, Strain};
use serde::Serialize;

/// Quantiles a cell's distribution is read at (`sac_rescore.py`'s K).
pub const K: usize = 200;
/// A strain cell smaller than this falls back to level and margin alone
/// (`ab_rescore.py --min-cell`).
pub const MIN_CELL: u64 = 200;

const IMP_STEPS: [i32; 24] = [
    20, 50, 90, 130, 170, 220, 270, 320, 370, 430, 500, 600, 750, 900, 1100, 1300, 1500, 1750,
    2000, 2250, 2500, 3000, 3500, 4000,
];

/// IMPs for a score difference (`ddstats.imps`, also for fractions).
pub fn imps(diff: f64) -> i32 {
    let n = IMP_STEPS
        .iter()
        .filter(|&&s| diff.abs() >= s as f64)
        .count() as i32;
    if diff >= 0.0 {
        n
    } else {
        -n
    }
}

pub fn strain_char(s: Strain) -> char {
    match s {
        Strain::Clubs => 'C',
        Strain::Diamonds => 'D',
        Strain::Hearts => 'H',
        Strain::Spades => 'S',
        Strain::NoTrump => 'N',
    }
}

/// Declarer's score (`ddstats.score`). `dbl` 0, 1 or 2.
pub fn score(level: u8, strain: Strain, dbl: u8, tricks: u8, vul: bool) -> i32 {
    let level = level as i32;
    let need = level + 6;
    let tricks = tricks as i32;
    if tricks < need {
        let down = need - tricks;
        if dbl == 0 {
            return -down * if vul { 100 } else { 50 };
        }
        let s = if vul {
            200 + 300 * (down - 1)
        } else {
            100 + 200 * (down - 1).min(2) + 300 * (down - 3).max(0)
        };
        return -s * if dbl == 2 { 2 } else { 1 };
    }
    let per = if matches!(strain, Strain::Clubs | Strain::Diamonds) {
        20
    } else {
        30
    };
    let base = per * level + if strain == Strain::NoTrump { 10 } else { 0 };
    let mult = [1, 2, 4][dbl as usize];
    let trick_pts = base * mult;
    let mut s = trick_pts;
    s += if trick_pts >= 100 {
        if vul {
            500
        } else {
            300
        }
    } else {
        50
    };
    if level == 6 {
        s += if vul { 750 } else { 500 };
    }
    if level == 7 {
        s += if vul { 1500 } else { 1000 };
    }
    s += [0, 50, 100][dbl as usize];
    let over = tricks - need;
    if dbl == 0 {
        s += over * per;
    } else {
        s += over * if vul { 200 } else { 100 } * if dbl == 1 { 1 } else { 2 };
    }
    s
}

/// A final contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Contract {
    pub level: u8,
    #[serde(serialize_with = "ser_strain")]
    pub strain: Strain,
    /// 0 undoubled, 1 doubled, 2 redoubled.
    pub doubled: u8,
    #[serde(serialize_with = "ser_dir")]
    pub declarer: Direction,
}

fn ser_strain<S: serde::Serializer>(s: &Strain, ser: S) -> Result<S::Ok, S::Error> {
    ser.serialize_str(&strain_char(*s).to_string())
}

fn ser_dir<S: serde::Serializer>(d: &Direction, ser: S) -> Result<S::Ok, S::Error> {
    ser.serialize_str(&d.to_char().to_string())
}

impl Contract {
    /// `4S`, `3NTx`, `4Hxx` and the declarer: `4S N`.
    pub fn text(&self) -> String {
        let s = match self.strain {
            Strain::NoTrump => "NT".to_string(),
            s => strain_char(s).to_string(),
        };
        format!(
            "{}{}{} {}",
            self.level,
            s,
            ["", "x", "xx"][self.doubled as usize],
            self.declarer.to_char()
        )
    }
}

pub fn ns(d: Direction) -> bool {
    matches!(d, Direction::North | Direction::South)
}

pub fn vulnerable(vul: bridge_types::Vulnerability, d: Direction) -> bool {
    use bridge_types::Vulnerability as V;
    match vul {
        V::None => false,
        V::Both => true,
        V::NorthSouth => ns(d),
        V::EastWest => !ns(d),
    }
}

// ------------------------------------------------------------------ p

/// The chance the opponents double our failing undoubled contract.
#[derive(Debug, Clone)]
pub enum PModel {
    /// Scored as the auction leaves it.
    None,
    /// The same p everywhere (`sim_script.py --p`).
    Const(f64),
    /// errors_p.py's band table (band × declarer vul × undertricks), the
    /// default profile: what the offline check used.
    Band,
    /// doubling_model.py's fitted logistic model, read from its JSON at run
    /// time (TOOLS 2.2); the profiles averaged (`default` = brill and bba).
    Fitted(std::sync::Arc<FittedModel>),
}

impl PModel {
    pub fn label(&self) -> String {
        match self {
            PModel::None => "none".into(),
            PModel::Const(p) => format!("const:{p}"),
            PModel::Band => "band".into(),
            PModel::Fitted(m) => format!("model:{}", m.profile),
        }
    }

    /// The fitted model needs the deal's par (its `sacrifice` auction type).
    pub fn needs_par(&self) -> bool {
        matches!(self, PModel::Fitted(_))
    }
}

/// errors_p.py's `P`: band → p at 1, 2, 3+ undertricks.
fn band_row(band: &str) -> [f64; 3] {
    match band {
        "part 1-2" => [0.03, 0.06, 0.20],
        "part 3+" => [0.05, 0.12, 0.20],
        "game nv" => [0.10, 0.24, 0.45],
        "game vul" => [0.05, 0.12, 0.25],
        _ => [0.02, 0.07, 0.25], // slam
    }
}

fn band(level: u8, strain: Strain) -> &'static str {
    if level >= 6 {
        return "slam";
    }
    let game = match strain {
        Strain::NoTrump => 3,
        Strain::Hearts | Strain::Spades => 4,
        _ => 5,
    };
    if level >= game {
        "game"
    } else if level <= 2 {
        "part 1-2"
    } else {
        "part 3+"
    }
}

/// errors_p.p_of: the band table's p.
pub fn p_band(level: u8, strain: Strain, tricks: u8, decl_vul: bool) -> f64 {
    let b = band(level, strain);
    let row = if b == "game" {
        band_row(if decl_vul { "game vul" } else { "game nv" })
    } else {
        band_row(b)
    };
    let ut = (level as i32 + 6 - tricks as i32).clamp(1, 3);
    row[(ut - 1) as usize].min(0.95)
}

/// One environment's logistic model from probes/doubling-p-model.json.
#[derive(Debug, Clone)]
struct Logistic {
    names: Vec<String>,
    mu: HashMap<String, f64>,
    sd: HashMap<String, f64>,
    w: Vec<f64>,
}

#[derive(Debug, Clone)]
pub struct FittedModel {
    pub profile: String,
    models: Vec<Logistic>,
    lo: f64,
    hi: f64,
}

impl FittedModel {
    /// The profile from the model file: `default` is the mean of `brill`
    /// and `bba`; any other name is that environment's model.
    pub fn load(path: &Path, profile: &str) -> Result<FittedModel, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let v: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let ms = v.get("models").ok_or("no `models` in the p-model file")?;
        let names: Vec<&str> = if profile == "default" {
            vec!["brill", "bba"]
        } else {
            vec![profile]
        };
        let mut models = Vec::new();
        for n in names {
            let m = ms
                .get(n)
                .ok_or_else(|| format!("no model {n:?} in {}", path.display()))?;
            let fnames: Vec<String> = m["names"]
                .as_array()
                .ok_or("model without names")?
                .iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect();
            let map = |k: &str| -> HashMap<String, f64> {
                m[k].as_object()
                    .map(|o| {
                        o.iter()
                            .filter_map(|(a, b)| b.as_f64().map(|f| (a.clone(), f)))
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let w: Vec<f64> = m["w"]
                .as_array()
                .ok_or("model without w")?
                .iter()
                .filter_map(|x| x.as_f64())
                .collect();
            if w.len() != fnames.len() + 1 {
                return Err(format!(
                    "model {n:?}: {} weights for {} names",
                    w.len(),
                    fnames.len()
                ));
            }
            models.push(Logistic {
                names: fnames,
                mu: map("mu"),
                sd: map("sd"),
                w,
            });
        }
        let clamp = v.get("clamp").and_then(|c| c.as_array());
        let (lo, hi) = match clamp {
            Some(c) if c.len() == 2 => {
                (c[0].as_f64().unwrap_or(0.01), c[1].as_f64().unwrap_or(0.97))
            }
            _ => (0.01, 0.97),
        };
        Ok(FittedModel {
            profile: profile.to_string(),
            models,
            lo,
            hi,
        })
    }

    /// p for a contract's features (`doubling_model.predict`, the profiles averaged).
    pub fn predict_features(&self, f: &HashMap<&'static str, f64>) -> f64 {
        let mut sum = 0.0;
        for m in &self.models {
            let mut z = m.w[0];
            for (i, k) in m.names.iter().enumerate() {
                let x = f.get(k.as_str()).copied().unwrap_or(0.0);
                let mu = m.mu.get(k).copied().unwrap_or(0.0);
                let sd = m.sd.get(k).copied().unwrap_or(1.0);
                z += m.w[i + 1] * (x - mu) / if sd == 0.0 { 1.0 } else { sd };
            }
            let p = 1.0 / (1.0 + (-z.clamp(-30.0, 30.0)).exp());
            sum += p.clamp(self.lo, self.hi);
        }
        sum / self.models.len() as f64
    }
}

/// What the fitted model reads about the auction and the deal
/// (doubling_model.py `features`).
pub struct PContext<'a> {
    pub deal: &'a bridge_types::Deal,
    pub dealer: Direction,
    /// The whole auction, the final call included (passes after it may follow).
    pub calls: &'a [bridge_types::Call],
    pub vul: bridge_types::Vulnerability,
    /// Par to North-South.
    pub par_ns: i32,
}

fn is_bid(c: &bridge_types::Call) -> bool {
    matches!(c, bridge_types::Call::Bid { .. })
}

fn hcp_of(h: &bridge_types::Hand) -> f64 {
    h.hcp() as f64
}

/// doubling_model.shown_hcp.
fn shown_hcp(call: &bridge_types::Call, first: &str, prev: Option<&bridge_types::Call>) -> i32 {
    use bridge_types::Call;
    let prev_nt = matches!(
        prev,
        Some(Call::Bid {
            strain: Strain::NoTrump,
            ..
        })
    );
    match call {
        Call::Double => {
            if prev_nt {
                15
            } else {
                12
            }
        }
        Call::Redouble => 10,
        Call::Bid { level, strain } => {
            let (lv, s) = (*level, *strain);
            match first {
                "open" => {
                    if s == Strain::NoTrump {
                        return match lv {
                            1 => 15,
                            2 => 20,
                            3 => 25,
                            _ => 10,
                        };
                    }
                    if lv == 1 {
                        12
                    } else if lv == 2 && s == Strain::Clubs {
                        22
                    } else {
                        6
                    }
                }
                "overcall" => {
                    if s == Strain::NoTrump && lv == 1 {
                        15
                    } else if lv <= 2 {
                        8
                    } else {
                        6
                    }
                }
                _ => 0,
            }
        }
        _ => 0,
    }
}

fn side_of(d: Direction) -> usize {
    if ns(d) {
        0
    } else {
        1
    }
}

fn seat_at(dealer: Direction, i: usize) -> Direction {
    (0..i).fold(dealer, |d, _| d.next())
}

/// The fitted model's features of contract `c` going down with `tricks`.
pub fn p_features(c: &Contract, tricks: u8, ctx: &PContext) -> Option<HashMap<&'static str, f64>> {
    use bridge_types::Call;
    let last = ctx.calls.iter().rposition(is_bid)?;
    let pre = &ctx.calls[..=last];
    let dside = side_of(c.declarer);
    let seats: Vec<Direction> = (0..pre.len()).map(|i| seat_at(ctx.dealer, i)).collect();
    let defs: Vec<(usize, &Call)> = pre
        .iter()
        .enumerate()
        .filter(|(i, c)| side_of(seats[*i]) != dside && !c.is_pass())
        .collect();
    let decs: Vec<(usize, &Call)> = pre
        .iter()
        .enumerate()
        .filter(|(i, c)| side_of(seats[*i]) == dside && !c.is_pass())
        .collect();
    let def_bids: Vec<(usize, &Call)> = defs.iter().copied().filter(|(_, c)| is_bid(c)).collect();
    let first_bid = pre.iter().position(is_bid);
    let def_opened = first_bid.is_some_and(|f| side_of(seats[f]) != dside);
    let mut shown = 0;
    let mut acted = [false; 4];
    let mut prev_bid: Option<&Call> = None;
    for (i, call) in pre.iter().enumerate() {
        let sd = side_of(seats[i]);
        if !call.is_pass() && sd != dside {
            let kind = if is_bid(call) && Some(i) == first_bid {
                "open"
            } else if !acted[seats[i].to_index()] {
                "overcall"
            } else {
                "later"
            };
            shown += shown_hcp(call, kind, prev_bid);
            acted[seats[i].to_index()] = true;
        } else if !call.is_pass() {
            acted[seats[i].to_index()] = true;
        }
        if is_bid(call) {
            prev_bid = Some(call);
        }
    }
    let shown = shown.min(30);
    let mut pen = false;
    let mut pen1nt = false;
    for (i, call) in pre.iter().enumerate() {
        if side_of(seats[i]) == dside {
            continue;
        }
        let mut j = i as i64 - 1;
        while j >= 0 && pre[j as usize].is_pass() {
            j -= 1;
        }
        if matches!(call, Call::Double) && j >= 0 {
            let pj = &pre[j as usize];
            if matches!(
                pj,
                Call::Bid {
                    strain: Strain::NoTrump,
                    ..
                }
            ) && side_of(seats[j as usize]) == dside
            {
                pen = true;
                if matches!(
                    pj,
                    Call::Bid {
                        level: 1,
                        strain: Strain::NoTrump
                    }
                ) && j as usize == i - 1
                    && Some(j as usize) == first_bid
                {
                    pen1nt = true;
                }
            }
        }
        if matches!(call, Call::Redouble) {
            pen = true;
        }
        if matches!(call, Call::Double)
            && i + 2 < pre.len()
            && pre[i + 1].is_pass()
            && pre[i + 2].is_pass()
            && side_of(seats[i + 2]) != dside
            && i + 3 <= last
        {
            pen = true;
        }
    }
    let def_x = defs.iter().any(|(_, c)| matches!(c, Call::Double));
    let def_game = def_bids.iter().any(|(_, c)| match c {
        Call::Bid { level, strain } => matches!(band(*level, *strain), "game" | "slam"),
        _ => false,
    });
    let vd = vulnerable(ctx.vul, c.declarer);
    let vf = vulnerable(ctx.vul, c.declarer.next());
    let def_par = if dside == 0 { -ctx.par_ns } else { ctx.par_ns };
    let at = if pen {
        "penalty"
    } else if def_game || def_par >= 300 {
        "sacrifice"
    } else if defs.is_empty() {
        "uncontested"
    } else if def_bids.is_empty() {
        "doubled only"
    } else if last >= 3
        && pre[last - 1].is_pass()
        && pre[last - 2].is_pass()
        && side_of(seats[(0..last).rev().find(|&i| is_bid(&pre[i]))?]) != dside
    {
        "balancing"
    } else {
        let last_def = defs.iter().map(|(i, _)| *i).max().unwrap_or(0);
        let n = decs.len().saturating_sub(1);
        if decs[..n].iter().any(|(i, c)| *i > last_def && is_bid(c)) {
            "pushed"
        } else {
            "competitive"
        }
    };
    let behind = c.declarer.next();
    let front = c.declarer.prev();
    let tr = |d: Direction| -> (f64, f64) {
        if c.strain == Strain::NoTrump {
            return (0.0, 0.0);
        }
        let suit = match c.strain {
            Strain::Clubs => bridge_types::Suit::Clubs,
            Strain::Diamonds => bridge_types::Suit::Diamonds,
            Strain::Hearts => bridge_types::Suit::Hearts,
            _ => bridge_types::Suit::Spades,
        };
        let cards = ctx.deal.hand(d).cards_in_suit(suit);
        let top = cards
            .iter()
            .filter(|x| {
                matches!(
                    x.rank,
                    bridge_types::Rank::Ace | bridge_types::Rank::King | bridge_types::Rank::Queen
                )
            })
            .count();
        (cards.len() as f64, top as f64)
    };
    let (tb, hb) = tr(behind);
    let (tf, hf) = tr(front);
    let hcpb = hcp_of(ctx.deal.hand(behind));
    let hcpf = hcp_of(ctx.deal.hand(front));
    let ut = c.level as i32 + 6 - tricks as i32;
    let bd = band(c.level, c.strain);
    let b = |x: bool| if x { 1.0 } else { 0.0 };
    let mut f: HashMap<&'static str, f64> = HashMap::new();
    f.insert("ut", ut.min(4) as f64);
    f.insert("ut1", b(ut == 1));
    f.insert("level", c.level as f64);
    f.insert("nt", b(c.strain == Strain::NoTrump));
    f.insert("game", b(matches!(bd, "game" | "slam")));
    f.insert("slam", b(bd == "slam"));
    f.insert("decl_vul", b(vd));
    f.insert("def_vul", b(vf));
    f.insert("def_opened", b(def_opened));
    f.insert("def_x", b(def_x));
    f.insert("def_bids", def_bids.len().min(3) as f64);
    f.insert("def_shown", shown as f64);
    f.insert("t_behind", tb);
    f.insert("h_behind", hb);
    f.insert("t_front", tf);
    f.insert("h_front", hf);
    f.insert("t_max", tb.max(tf));
    f.insert("hcp_max", hcpb.max(hcpf));
    f.insert("hcp_behind", hcpb);
    for a in [
        "competitive",
        "pushed",
        "balancing",
        "sacrifice",
        "penalty",
        "doubled only",
    ] {
        let key: &'static str = match a {
            "competitive" => "at_competitive",
            "pushed" => "at_pushed",
            "balancing" => "at_balancing",
            "sacrifice" => "at_sacrifice",
            "penalty" => "at_penalty",
            _ => "at_doubled only",
        };
        f.insert(key, b(at == a));
    }
    let uf = f["ut"];
    f.insert("ut_x_sac", uf * f["at_sacrifice"]);
    f.insert("ut_x_unc", uf * b(at == "uncontested"));
    f.insert("ut_x_vul", uf * f["decl_vul"]);
    f.insert("sac_x_vul", f["at_sacrifice"] * f["decl_vul"]);
    f.insert("lvl1", b(c.level == 1));
    f.insert("pen1nt", b(pen1nt));
    Some(f)
}

// -------------------------------------------------------------- spread

/// actual − DD tricks in real play, by level, strain class and DD margin:
/// expert_delta.py's JSON (`dist_margin_strain`, `dist_margin`), read at
/// run time from a file. Nothing of it is embedded or committed.
#[derive(Debug)]
pub struct Spread {
    pub path: String,
    by_strain: HashMap<String, Vec<(i32, u64)>>,
    by_margin: HashMap<String, Vec<(i32, u64)>>,
    cache: Mutex<HashMap<(u8, i32, char), Vec<i32>>>,
}

fn sclass(s: Strain) -> char {
    match s {
        Strain::NoTrump => 'N',
        Strain::Spades | Strain::Hearts => 'M',
        _ => 'm',
    }
}

fn sclass_name(c: char) -> &'static str {
    match c {
        'N' => "NT",
        'M' => "major",
        _ => "minor",
    }
}

/// `{delta: count}` → K deltas at the mid-quantiles (`sac_rescore.quantiles`).
pub fn quantiles(dist: &[(i32, u64)]) -> Vec<i32> {
    let mut items = dist.to_vec();
    items.sort();
    let n: u64 = items.iter().map(|x| x.1).sum();
    let mut out = Vec::with_capacity(K);
    let (mut cum, mut i) = (0u64, 0usize);
    for j in 0..K {
        let q = (j as f64 + 0.5) / K as f64 * n as f64;
        while ((cum + items[i].1) as f64) < q {
            cum += items[i].1;
            i += 1;
        }
        out.push(items[i].0);
    }
    out
}

impl Spread {
    pub fn load(path: &Path) -> Result<Spread, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let v: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let read = |k: &str| -> Result<HashMap<String, Vec<(i32, u64)>>, String> {
            let o = v
                .get(k)
                .and_then(|x| x.as_object())
                .ok_or_else(|| format!("{}: no `{k}` (expert_delta.py's JSON?)", path.display()))?;
            Ok(o.iter()
                .map(|(key, d)| {
                    let cells = d
                        .as_object()
                        .map(|m| {
                            m.iter()
                                .filter_map(|(a, n)| Some((a.parse().ok()?, n.as_u64()?)))
                                .collect()
                        })
                        .unwrap_or_default();
                    (key.clone(), cells)
                })
                .collect())
        };
        Ok(Spread {
            path: path.display().to_string(),
            by_strain: read("dist_margin_strain")?,
            by_margin: read("dist_margin")?,
            cache: Mutex::new(HashMap::new()),
        })
    }

    /// The K deltas for a contract at this level and strain with `dd` tricks
    /// (`ab_rescore.py`'s `q`).
    pub fn deltas(&self, level: u8, strain: Strain, dd: u8) -> Vec<i32> {
        let m = (dd as i32 - level as i32 - 6).clamp(-4, 3);
        let lv = level.min(7);
        let sc = sclass(strain);
        let key = (lv, m, sc);
        if let Some(q) = self.cache.lock().unwrap().get(&key) {
            return q.clone();
        }
        let mut cells: HashMap<i32, u64> = HashMap::new();
        if let Some(d) = self.by_strain.get(&format!("{lv}|{}|{m}", sclass_name(sc))) {
            for &(k, n) in d {
                *cells.entry(k).or_default() += n;
            }
        }
        if cells.values().sum::<u64>() < MIN_CELL {
            cells.clear();
        }
        if cells.is_empty() {
            for x in 0..2 {
                if let Some(d) = self.by_margin.get(&format!("{lv}|{x}|{m}")) {
                    for &(k, n) in d {
                        *cells.entry(k).or_default() += n;
                    }
                }
            }
        }
        let q = if cells.is_empty() {
            vec![0; K]
        } else {
            quantiles(&cells.into_iter().collect::<Vec<_>>())
        };
        self.cache.lock().unwrap().insert(key, q.clone());
        q
    }
}

/// How a contract is scored.
#[derive(Clone)]
pub enum Play {
    /// At double dummy.
    Dd,
    /// DD plus the real-play spread.
    Real(std::sync::Arc<Spread>),
}

impl Play {
    pub fn label(&self) -> &'static str {
        match self {
            Play::Dd => "dd",
            Play::Real(_) => "real",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_match_the_table() {
        assert_eq!(score(4, Strain::Spades, 0, 10, false), 420);
        assert_eq!(score(4, Strain::Spades, 0, 10, true), 620);
        assert_eq!(score(3, Strain::NoTrump, 0, 10, false), 430);
        assert_eq!(score(4, Strain::Hearts, 1, 8, false), -300);
        assert_eq!(score(4, Strain::Hearts, 1, 6, false), -800);
        assert_eq!(score(4, Strain::Hearts, 1, 8, true), -500);
        assert_eq!(score(2, Strain::Diamonds, 1, 8, false), 180);
        assert_eq!(score(6, Strain::Clubs, 0, 12, true), 1370);
        assert_eq!(score(1, Strain::NoTrump, 2, 7, false), 560);
        assert_eq!(score(3, Strain::Spades, 0, 8, true), -100);
    }

    #[test]
    fn imps_by_the_scale() {
        assert_eq!(imps(0.0), 0);
        assert_eq!(imps(20.0), 1);
        assert_eq!(imps(-420.0), -9);
        assert_eq!(imps(4000.0), 24);
        assert_eq!(imps(19.9), 0);
    }

    #[test]
    fn band_p_by_undertricks() {
        assert_eq!(p_band(4, Strain::Spades, 9, false), 0.10);
        assert_eq!(p_band(4, Strain::Spades, 7, true), 0.25);
        assert_eq!(p_band(2, Strain::Hearts, 7, false), 0.03);
        assert_eq!(p_band(3, Strain::Clubs, 6, false), 0.20);
    }

    #[test]
    fn quantiles_at_the_mid_points() {
        let q = quantiles(&[(-1, 25), (0, 50), (1, 25)]);
        assert_eq!(q.len(), K);
        assert_eq!(q.iter().filter(|&&x| x == -1).count(), 50);
        assert_eq!(q.iter().filter(|&&x| x == 0).count(), 100);
        assert_eq!(q[0], -1);
        assert_eq!(q[K - 1], 1);
    }
}
