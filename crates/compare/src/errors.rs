//! The errors yardstick of two `rbb compare --json` runs: a port of
//! `probes/tools/errors_diff.py` and the core of `errors_p.py` /
//! `doubling_model.py` (the p-weighted contract errors, Rick 2026-12-05).
//!
//! Each side is charged with its own errors (`par::table_errors`): a
//! contract that goes down undoubled above par is taken as doubled
//! (`PModel::One`) or doubled with the chance `p` from a fitted model
//! (`PModel::Models`, the mean of the BBA and Brill models for `default`) or
//! a constant (`PModel::Const`). The verdict of a change is the actor's:
//! the side that made the first differing call.
//!
//! Scoring target (Rick 2026-12-11): `Target::Dd` scores a contract on its DD
//! tricks; `Target::Expert` replaces them by the expert as-played
//! distribution of the declarer's tricks (DD tricks plus an offset, from
//! (class, strain, doubled, DD margin) cells, `Lookup`), the errors being
//! the expectation over it. The p
//! weighting applies on top of either.
//!
//! The arithmetic is a line-for-line port; parity with the Python tools is
//! recorded in docs/ADOPT.md.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde::Deserialize;

pub const IMP_STEPS: [i32; 24] = [
    20, 50, 90, 130, 170, 220, 270, 320, 370, 430, 500, 600, 750, 900, 1100, 1300, 1500, 1750,
    2000, 2250, 2500, 3000, 3500, 4000,
];

pub fn imp(d: i32) -> i32 {
    let n = IMP_STEPS.iter().filter(|&&v| d.abs() >= v).count() as i32;
    if d >= 0 {
        n
    } else {
        -n
    }
}

// ------------------------------------------------------------ scoring

const STRAINS: &str = "CDHSN";
const SEATS: &str = "NESW";

/// Declarer's score; `dbl` 0, 1 (X), 2 (XX); `vul`: declarer vulnerable.
pub fn contract_score(level: i32, strain: char, dbl: u8, tricks: i32, vul: bool) -> i32 {
    let over = tricks - (level + 6);
    if over < 0 {
        let down = -over;
        if dbl == 0 {
            return -down * if vul { 100 } else { 50 };
        }
        let pen = if vul {
            200 + 300 * (down - 1)
        } else {
            [100, 300, 500][(down.min(3) - 1) as usize] + 300 * (down - 3).max(0)
        };
        return -pen * dbl as i32;
    }
    let per = if strain == 'C' || strain == 'D' {
        20
    } else {
        30
    };
    let mut base = per * level + if strain == 'N' { 10 } else { 0 };
    base *= [1, 2, 4][dbl as usize];
    let mut s = base;
    s += if base >= 100 {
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
    } else if level == 7 {
        s += if vul { 1500 } else { 1000 };
    }
    if dbl > 0 {
        s += 50 * dbl as i32;
        s += over * if vul { 200 } else { 100 } * dbl as i32;
    } else {
        s += over * per;
    }
    s
}

/// Is `seat` (N/E/S/W) vulnerable under `vul` (None, NS, EW, All/Both)?
pub fn vulnerable(vul: &str, seat: char) -> bool {
    let v = vul.to_uppercase().replace('-', "");
    match v.as_str() {
        "ALL" | "BOTH" | "B" => true,
        "NS" => seat == 'N' || seat == 'S',
        "EW" => seat == 'E' || seat == 'W',
        _ => false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contract {
    pub level: i32,
    /// C D H S or N.
    pub strain: char,
    pub dbl: u8,
    pub decl: char,
}

pub fn ns_score(c: Option<&Contract>, tricks: i32, vul: &str) -> i32 {
    let Some(c) = c else { return 0 };
    let s = contract_score(c.level, c.strain, c.dbl, tricks, vulnerable(vul, c.decl));
    if c.decl == 'N' || c.decl == 'S' {
        s
    } else {
        -s
    }
}

pub fn rank(level: i32, strain: char) -> i32 {
    (level - 1) * 5 + STRAINS.find(strain).unwrap_or(0) as i32 + 1
}

/// `"4SX S"` -> 4S doubled by South; `Pass` and anything else -> None.
pub fn parse_contract(text: &str) -> Option<Contract> {
    let t: Vec<char> = text.trim().chars().collect();
    let level = t.first()?.to_digit(10)?;
    if !(1..=7).contains(&level) {
        return None;
    }
    let mut i = 1;
    let strain = match t.get(i)? {
        'N' => {
            i += 1;
            if t.get(i) == Some(&'T') {
                i += 1;
            }
            'N'
        }
        c @ ('S' | 'H' | 'D' | 'C') => {
            i += 1;
            *c
        }
        _ => return None,
    };
    let mut dbl = 0;
    while t.get(i) == Some(&'X') {
        dbl += 1;
        i += 1;
    }
    if dbl > 2 {
        return None;
    }
    let rest: String = t[i..].iter().collect();
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let d: Vec<char> = rest.trim_start().chars().collect();
    if d.len() != 1 || !SEATS.contains(d[0]) {
        return None;
    }
    Some(Contract {
        level: level as i32,
        strain,
        dbl,
        decl: d[0],
    })
}

/// The rank of the highest par contract `compare` lists in `par_contract`
/// (`NS 3N+2`, `EW 4HX-1; EW 4SX-1`, `E 4D=`).
pub fn par_rank_of(par_contract: Option<&str>) -> i32 {
    let mut top = 0;
    for part in par_contract.unwrap_or("").split(';') {
        let c: Vec<char> = part.trim().chars().collect();
        for i in 0..c.len() {
            let Some(l) = c[i].to_digit(10).filter(|l| (1..=7).contains(l)) else {
                continue;
            };
            let Some(&s) = c.get(i + 1).filter(|s| "NSHDC".contains(**s)) else {
                continue;
            };
            let mut j = i + 2;
            if c.get(j) == Some(&'X') {
                j += 1;
            }
            let ok = match c.get(j) {
                Some('=') => true,
                Some('+') | Some('-') => c.get(j + 1).is_some_and(|d| d.is_ascii_digit()),
                _ => false,
            };
            if ok {
                top = top.max(rank(l as i32, s));
                break;
            }
        }
    }
    top
}

// ------------------------------------------------------------ the run files

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Call {
    Name(String),
    Bid {
        #[serde(rename = "Bid")]
        bid: BidJ,
    },
}

#[derive(Debug, Clone, Deserialize)]
pub struct BidJ {
    pub level: u8,
    pub strain: String,
}

impl Call {
    /// `1NT`, `4S`, `Pass`, `X`, `XX` (errors_p.canon).
    pub fn canon(&self) -> String {
        match self {
            Call::Name(s) => match s.as_str() {
                "Double" => "X".into(),
                "Redouble" => "XX".into(),
                o => o.into(),
            },
            Call::Bid { bid } => {
                let s = match bid.strain.as_str() {
                    "Clubs" => "C",
                    "Diamonds" => "D",
                    "Hearts" => "H",
                    "Spades" => "S",
                    _ => "NT",
                };
                format!("{}{}", bid.level, s)
            }
        }
    }

    /// `1N`, `4S`, `P`, `X`, `XX` (errors_diff.call).
    pub fn short(&self) -> String {
        match self {
            Call::Name(s) => match s.as_str() {
                "Pass" => "P".into(),
                "Double" => "X".into(),
                "Redouble" => "XX".into(),
                o => o.into(),
            },
            Call::Bid { bid } => {
                format!("{}{}", bid.level, bid.strain.chars().next().unwrap_or('?'))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Default)]
pub struct Errs {
    pub contract: [i32; 2],
    pub doubling: [i32; 2],
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Par {
    pub par_ns: Option<i32>,
    pub par_contract: Option<String>,
    pub reference_ns: Option<i32>,
    pub ours_ns: Option<i32>,
    pub reference_errors: Option<Errs>,
    pub ours_errors: Option<Errs>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Dd {
    pub tricks: Vec<Vec<i32>>,
}

fn string_or_number<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(match v {
        serde_json::Value::String(s) => s,
        o => o.to_string(),
    })
}

/// The fields of a `compare --json` board the yardstick reads.
#[derive(Debug, Clone, Deserialize)]
pub struct RunBoard {
    pub scenario: String,
    #[serde(deserialize_with = "string_or_number")]
    pub board: String,
    pub dealer: String,
    pub vul: String,
    #[serde(default)]
    pub scoring: Option<String>,
    pub deal: String,
    #[serde(default)]
    pub reference: Vec<Call>,
    pub ours: Vec<Call>,
    #[serde(default)]
    pub reference_contract: Option<String>,
    #[serde(default)]
    pub our_contract: Option<String>,
    #[serde(default)]
    pub dd: Option<Dd>,
    #[serde(default)]
    pub par: Option<Par>,
}

#[derive(Deserialize)]
struct RunFile {
    boards: Vec<RunBoard>,
}

pub fn load_run(path: &Path) -> Result<Vec<RunBoard>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let f: RunFile = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(f.boards)
}

impl RunBoard {
    pub fn half(&self) -> usize {
        self.board
            .parse::<i64>()
            .map(|b| (b % 2) as usize)
            .unwrap_or(0)
    }
}

// ------------------------------------------------------------ offsets (expert target)

/// bridge-solver's expert as-played distribution of the trick offset
/// (tricks taken minus DD tricks) given (class, strain, doubled, DD margin)
/// (`.rbb-cache/ppar/offset_dist_dedup.json`, internal, deal-weighted,
/// offsets -3..+2 clipped). Scoring by the expectation over it ties DD on
/// IMP partscores where P(make) alone loses (bridge-solver's paired test).
#[derive(Debug, Clone)]
pub struct Lookup {
    cells: HashMap<String, Vec<f64>>,
}

/// The offsets a cell lists, from the lowest.
pub const OFFSETS: [i32; 6] = [-3, -2, -1, 0, 1, 2];

impl Lookup {
    /// From the file's `{"table": {"class|strain|x|margin": {"p_offset": [..6..]}}}`.
    pub fn from_json(text: &str) -> Result<Lookup, String> {
        #[derive(Deserialize)]
        struct Cell {
            p_offset: Vec<f64>,
        }
        #[derive(Deserialize)]
        struct F {
            table: BTreeMap<String, Cell>,
        }
        let f: F = serde_json::from_str(text).map_err(|e| format!("offset lookup: {e}"))?;
        let mut cells = HashMap::new();
        for (k, c) in f.table {
            if c.p_offset.len() != OFFSETS.len() {
                return Err(format!(
                    "offset lookup: {k} has {} offsets, not 6",
                    c.p_offset.len()
                ));
            }
            let t: f64 = c.p_offset.iter().sum();
            if t <= 0.0 {
                continue;
            }
            cells.insert(k, c.p_offset.iter().map(|p| p / t).collect());
        }
        Ok(Lookup { cells })
    }

    pub fn load(path: &Path) -> Result<Lookup, String> {
        let t = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Lookup::from_json(&t)
    }

    fn class(level: i32, strain: char) -> &'static str {
        if level == 7 {
            "grand"
        } else if level == 6 {
            "slam"
        } else if (strain == 'N' && level >= 3)
            || ((strain == 'H' || strain == 'S') && level >= 4)
            || ((strain == 'C' || strain == 'D') && level >= 5)
        {
            "game"
        } else {
            "partscore"
        }
    }

    /// {tricks taken: probability} for a contract whose declarer has `dd`
    /// DD tricks: the cell's offsets around `dd`, tricks clamped to 0..13.
    /// A margin outside -3..+3 or a missing cell is the DD result alone.
    pub fn tricks_dist(&self, level: i32, strain: char, doubled: bool, dd: i32) -> Vec<(i32, f64)> {
        let margin = dd - (level + 6);
        let key = format!(
            "{}|{}|{}|{:+}",
            Lookup::class(level, strain),
            if strain == 'N' { "nt" } else { "suit" },
            if doubled { "x" } else { "-" },
            margin
        );
        let Some(ps) = self.cells.get(&key) else {
            return vec![(dd, 1.0)];
        };
        let mut out: Vec<(i32, f64)> = Vec::new();
        for (o, p) in OFFSETS.iter().zip(ps) {
            let t = (dd + o).clamp(0, 13);
            match out.iter_mut().find(|(x, _)| *x == t) {
                Some(e) => e.1 += p,
                None => out.push((t, *p)),
            }
        }
        out.retain(|(_, p)| *p > 0.0);
        out
    }
}

// ------------------------------------------------------------ the p models

const LO: f64 = 0.01;
const HI: f64 = 0.97;

#[derive(Debug, Clone, Deserialize)]
struct LogitJ {
    names: Vec<String>,
    mu: HashMap<String, f64>,
    sd: HashMap<String, f64>,
    w: Vec<f64>,
}

#[derive(Debug, Clone)]
pub struct Logit(LogitJ);

impl Logit {
    fn predict(&self, f: &HashMap<&'static str, f64>) -> Option<f64> {
        let m = &self.0;
        let mut z = m.w[0];
        for (i, k) in m.names.iter().enumerate() {
            let v = f.get(k.as_str())?;
            z += m.w[i + 1] * (v - m.mu[k]) / m.sd[k];
        }
        let p = 1.0 / (1.0 + (-z.clamp(-30.0, 30.0)).exp());
        Some(p.clamp(LO, HI))
    }
}

/// `probes/doubling-p-model.json`, compiled in; `--model-file` overrides.
pub const MODEL_JSON: &str = include_str!("../../../probes/doubling-p-model.json");

/// How a failing contract above par is charged: `One` takes it as doubled
/// (the verdict before 2026-12-05); `Models` doubles it with the mean of the
/// fitted models' p; `Const` with a fixed p.
#[derive(Debug, Clone)]
pub enum PModel {
    One,
    Const(f64),
    Models(String, Vec<Logit>),
}

impl PModel {
    /// `one`, `default` (brill + bba), a model name of the file, or `p=0.5`.
    pub fn parse(name: &str, model_json: Option<&str>) -> Result<PModel, String> {
        if name == "one" {
            return Ok(PModel::One);
        }
        if let Some(c) = name.strip_prefix("p=") {
            return c
                .parse()
                .map(PModel::Const)
                .map_err(|_| format!("bad constant p {name:?}"));
        }
        #[derive(Deserialize)]
        struct F {
            models: HashMap<String, LogitJ>,
        }
        let f: F = serde_json::from_str(model_json.unwrap_or(MODEL_JSON))
            .map_err(|e| format!("p model file: {e}"))?;
        let names: Vec<&str> = if name == "default" {
            vec!["brill", "bba"]
        } else {
            vec![name]
        };
        let mut ms = Vec::new();
        for n in names {
            let m = f.models.get(n).ok_or_else(|| {
                let mut k: Vec<_> = f.models.keys().cloned().collect();
                k.sort();
                format!("no p model {n:?} (have {})", k.join(", "))
            })?;
            ms.push(Logit(m.clone()));
        }
        Ok(PModel::Models(name.to_string(), ms))
    }

    pub fn name(&self) -> String {
        match self {
            PModel::One => "one".into(),
            PModel::Const(c) => format!("p={c}"),
            PModel::Models(n, _) => n.clone(),
        }
    }
}

fn band(level: i32, strain: char) -> &'static str {
    if level >= 6 {
        return "slam";
    }
    let g = match strain {
        'N' => 3,
        'H' | 'S' => 4,
        _ => 5,
    };
    if level >= g {
        "game"
    } else if level <= 2 {
        "part 1-2"
    } else {
        "part 3+"
    }
}

/// The band table p (errors_p.P): the fallback where the auction is not known.
fn band_p(c: &Contract, tricks: i32, vul: &str) -> f64 {
    let row: [f64; 3] = match (band(c.level, c.strain), vulnerable(vul, c.decl)) {
        ("part 1-2", _) => [0.03, 0.06, 0.20],
        ("part 3+", _) => [0.05, 0.12, 0.20],
        ("game", false) => [0.10, 0.24, 0.45],
        ("game", true) => [0.05, 0.12, 0.25],
        _ => [0.02, 0.07, 0.25],
    };
    let ut = (c.level + 6 - tricks).max(1);
    row[(ut.min(3) - 1) as usize].min(0.95)
}

// ------------------------------------------------------------ the features

fn side(s: char) -> u8 {
    if s == 'N' || s == 'S' {
        0
    } else {
        1
    }
}

fn is_bid(c: &str) -> bool {
    c.chars().next().is_some_and(|x| x.is_ascii_digit())
}

fn strain_of(c: &str) -> char {
    if c.ends_with("NT") {
        'N'
    } else {
        c.chars().nth(1).unwrap_or('?')
    }
}

fn level_of(c: &str) -> i32 {
    c.chars().next().and_then(|x| x.to_digit(10)).unwrap_or(0) as i32
}

fn shown_hcp(call: &str, kind: &str, prev_bid: Option<&str>) -> i32 {
    if call == "X" {
        return if prev_bid.is_some_and(|p| p.ends_with("NT")) {
            15
        } else {
            12
        };
    }
    if call == "XX" {
        return 10;
    }
    if !is_bid(call) {
        return 0;
    }
    let lv = level_of(call);
    let s = strain_of(call);
    if kind == "open" {
        if s == 'N' {
            return match lv {
                1 => 15,
                2 => 20,
                3 => 25,
                _ => 10,
            };
        }
        if lv == 1 {
            return 12;
        }
        if lv == 2 && s == 'C' {
            return 22;
        }
        return 6;
    }
    if kind == "overcall" {
        if s == 'N' && lv == 1 {
            return 15;
        }
        return if lv <= 2 { 8 } else { 6 };
    }
    0
}

/// The four hands "S.H.D.C" by seat N E S W; None unless all four are given
/// in full.
fn deal_hands(deal: &str) -> Option<[String; 4]> {
    let (first, rest) = deal.trim().split_once(':')?;
    let hands: Vec<&str> = rest.split_whitespace().collect();
    if hands.len() != 4 || first.len() != 1 {
        return None;
    }
    let f = SEATS.find(first.to_uppercase().chars().next()?)?;
    for h in &hands {
        if h.split('.').count() != 4
            || h.len() != 16
            || !h
                .chars()
                .all(|c| c == '.' || "AKQJT23456789akqjt".contains(c))
        {
            return None;
        }
    }
    let mut out: [String; 4] = Default::default();
    for (k, h) in hands.iter().enumerate() {
        out[(f + k) % 4] = h.to_uppercase();
    }
    Some(out)
}

fn hcp(h: &str) -> i32 {
    h.chars()
        .map(|c| match c {
            'A' => 4,
            'K' => 3,
            'Q' => 2,
            'J' => 1,
            _ => 0,
        })
        .sum()
}

/// What the defenders could know of a final contract (doubling_model.py
/// `features`): None where the auction cannot be read.
fn features(
    deal: &str,
    dealer: char,
    calls: &[String],
    c: &Contract,
    tricks: i32,
    vul: &str,
    par_ns: i32,
) -> Option<HashMap<&'static str, f64>> {
    let (lv, s, decl) = (c.level, c.strain, c.decl);
    let l = calls.iter().rposition(|c| is_bid(c))?;
    let pre = &calls[..=l];
    let d = side(decl);
    let dealer_i = SEATS.find(dealer)?;
    let seats: Vec<char> = (0..pre.len())
        .map(|i| SEATS.chars().nth((dealer_i + i) % 4).unwrap())
        .collect();
    let defs: Vec<(usize, &String)> = pre
        .iter()
        .enumerate()
        .filter(|(i, c)| side(seats[*i]) != d && *c != "Pass")
        .collect();
    let decs: Vec<(usize, &String)> = pre
        .iter()
        .enumerate()
        .filter(|(i, c)| side(seats[*i]) == d && *c != "Pass")
        .collect();
    let def_bids: Vec<&(usize, &String)> = defs.iter().filter(|(_, c)| is_bid(c)).collect();
    let first_bid = pre.iter().position(|c| is_bid(c));
    let def_opened = first_bid.is_some_and(|i| side(seats[i]) != d);
    let mut shown = 0;
    let mut acted: Vec<char> = Vec::new();
    let mut prev_bid: Option<&str> = None;
    for (i, c) in pre.iter().enumerate() {
        let sd = side(seats[i]);
        if c != "Pass" && sd != d {
            let kind = if is_bid(c) && Some(i) == first_bid {
                "open"
            } else if !acted.contains(&seats[i]) {
                "overcall"
            } else {
                "later"
            };
            shown += shown_hcp(c, kind, prev_bid);
            acted.push(seats[i]);
        } else if c != "Pass" {
            acted.push(seats[i]);
        }
        if is_bid(c) {
            prev_bid = Some(c);
        }
    }
    let shown = shown.min(30);
    let mut pen = false;
    let mut pen1nt = false;
    for (i, c) in pre.iter().enumerate() {
        if side(seats[i]) == d {
            continue;
        }
        let mut j = i as isize - 1;
        while j >= 0 && pre[j as usize] == "Pass" {
            j -= 1;
        }
        if c == "X" && j >= 0 {
            let pj = &pre[j as usize];
            if is_bid(pj) && pj.ends_with("NT") && side(seats[j as usize]) == d {
                pen = true;
                if pj == "1NT" && j as usize + 1 == i && Some(j as usize) == first_bid {
                    pen1nt = true;
                }
            }
        }
        if c == "XX" {
            pen = true;
        }
        if c == "X"
            && i + 2 < pre.len()
            && pre[i + 1] == "Pass"
            && pre[i + 2] == "Pass"
            && side(seats[i + 2]) != d
            && i + 3 <= l
        {
            pen = true;
        }
    }
    let def_x = defs.iter().any(|(_, c)| *c == "X");
    let def_game = def_bids.iter().any(|(_, c)| {
        let b = band(level_of(c), strain_of(c));
        b == "game" || b == "slam"
    });
    let vd = vulnerable(vul, decl);
    let vf = vulnerable(vul, if d == 0 { 'E' } else { 'N' });
    let def_par = if d == 0 { -par_ns } else { par_ns };
    let at = if pen {
        "penalty"
    } else if def_game || def_par >= 300 {
        "sacrifice"
    } else if defs.is_empty() {
        "uncontested"
    } else if def_bids.is_empty() {
        "doubled only"
    } else if l >= 3 && pre[l - 1] == "Pass" && pre[l - 2] == "Pass" && {
        let lb = pre[..l].iter().rposition(|c| is_bid(c))?;
        side(seats[lb]) != d
    } {
        "balancing"
    } else {
        let last_def = defs.iter().map(|(i, _)| *i).max()?;
        let n = decs.len().saturating_sub(1);
        if decs[..n].iter().any(|(i, c)| *i > last_def && is_bid(c)) {
            "pushed"
        } else {
            "competitive"
        }
    };
    let hands = deal_hands(deal)?;
    let di = SEATS.find(decl)?;
    let behind = (di + 1) % 4;
    let front = (di + 3) % 4;
    let tr = |h: &str| -> (i32, i32) {
        if s == 'N' {
            return (0, 0);
        }
        let idx = "SHDC".find(s).unwrap_or(0);
        let x = h.split('.').nth(idx).unwrap_or("");
        (
            x.len() as i32,
            x.chars().filter(|ch| "AKQ".contains(*ch)).count() as i32,
        )
    };
    let (tb, hb) = tr(&hands[behind]);
    let (tf, hf) = tr(&hands[front]);
    let hcpb = hcp(&hands[behind]);
    let hcpf = hcp(&hands[front]);
    let ut = lv + 6 - tricks;
    let bd = band(lv, s);
    let b = |x: bool| if x { 1.0 } else { 0.0 };
    let mut f: HashMap<&'static str, f64> = HashMap::new();
    f.insert("ut", ut.min(4) as f64);
    f.insert("ut1", b(ut == 1));
    f.insert("level", lv as f64);
    f.insert("nt", b(s == 'N'));
    f.insert("game", b(bd == "game" || bd == "slam"));
    f.insert("slam", b(bd == "slam"));
    f.insert("decl_vul", b(vd));
    f.insert("def_vul", b(vf));
    f.insert("def_opened", b(def_opened));
    f.insert("def_x", b(def_x));
    f.insert("def_bids", def_bids.len().min(3) as f64);
    f.insert("def_shown", shown as f64);
    f.insert("t_behind", tb as f64);
    f.insert("h_behind", hb as f64);
    f.insert("t_front", tf as f64);
    f.insert("h_front", hf as f64);
    f.insert("t_max", tb.max(tf) as f64);
    f.insert("hcp_max", hcpb.max(hcpf) as f64);
    f.insert("hcp_behind", hcpb as f64);
    f.insert("at_competitive", b(at == "competitive"));
    f.insert("at_pushed", b(at == "pushed"));
    f.insert("at_balancing", b(at == "balancing"));
    f.insert("at_sacrifice", b(at == "sacrifice"));
    f.insert("at_penalty", b(at == "penalty"));
    f.insert("at_doubled only", b(at == "doubled only"));
    let uts = f["ut"];
    f.insert("ut_x_sac", uts * f["at_sacrifice"]);
    f.insert("ut_x_unc", uts * b(at == "uncontested"));
    f.insert("ut_x_vul", uts * f["decl_vul"]);
    f.insert("sac_x_vul", f["at_sacrifice"] * f["decl_vul"]);
    f.insert("lvl1", b(lv == 1));
    f.insert("pen1nt", b(pen1nt));
    Some(f)
}

// ------------------------------------------------------------ one table's errors

/// What `errors_p.table_of` rebuilds for one table of a board.
#[derive(Debug, Clone)]
pub struct Table {
    pub contract: Option<Contract>,
    /// Declarer's DD tricks (0 for a passed-out board).
    pub tricks: i32,
    pub vul: String,
    pub par_ns: i32,
    pub par_rank: i32,
    deal: String,
    dealer: char,
    calls: Vec<String>,
    /// The auction is known (the p model can read it).
    known: bool,
}

pub fn vul_of(v: &str) -> String {
    match v {
        "NorthSouth" => "NS".into(),
        "EastWest" => "EW".into(),
        "Both" => "All".into(),
        o => o.into(),
    }
}

fn tricks_from_score(c: &Contract, ns: i32, vul: &str) -> Option<i32> {
    (0..14).find(|&t| ns_score(Some(c), t, vul) == ns)
}

/// `ours`: our table or the reference; `y` the other run's same board, for
/// a board without par.
pub fn table_of(x: &RunBoard, ours: bool, y: Option<&RunBoard>) -> Option<Table> {
    let vul = vul_of(&x.vul);
    let ctext = if ours {
        &x.our_contract
    } else {
        &x.reference_contract
    };
    let c = ctext.as_deref().and_then(parse_contract);
    let p = x.par.clone().unwrap_or_default();
    let mut ns = if ours { p.ours_ns } else { p.reference_ns };
    let mut src = p;
    if ns.is_none() {
        if let Some(y) = y {
            if ours && x.our_contract == x.reference_contract {
                src = y.par.clone().unwrap_or_default();
                ns = src.reference_ns;
            }
        }
    }
    let (ns, par_ns) = (ns?, src.par_ns?);
    let par_rank = par_rank_of(src.par_contract.as_deref());
    let dealer = x.dealer.chars().next().unwrap_or('N');
    let calls: Vec<String> = (if ours { &x.ours } else { &x.reference })
        .iter()
        .map(|k| k.canon())
        .collect();
    let Some(c) = c else {
        return Some(Table {
            contract: None,
            tricks: 0,
            vul,
            par_ns,
            par_rank,
            deal: x.deal.clone(),
            dealer,
            calls,
            known: false,
        });
    };
    let t = match &x.dd {
        Some(dd) if dd.tricks.len() == 4 => {
            let di = SEATS.find(c.decl)?;
            let si = STRAINS.find(c.strain)?;
            *dd.tricks[di].get(si)?
        }
        _ => tricks_from_score(&c, ns, &vul)?,
    };
    Some(Table {
        contract: Some(c),
        tricks: t,
        vul,
        par_ns,
        par_rank,
        deal: x.deal.clone(),
        dealer,
        calls,
        known: true,
    })
}

#[derive(Debug, Clone, Copy, Default)]
pub struct E2 {
    pub contract: [f64; 2],
    pub doubling: [f64; 2],
}

fn charge(e: &mut [f64; 2], result: i32, bench: i32, w: f64) {
    e[if result < bench { 0 } else { 1 }] += w * imp((result - bench).abs()) as f64;
}

impl Table {
    fn p_for(&self, tricks: i32, pm: &PModel) -> f64 {
        let c = self.contract.as_ref().unwrap();
        match pm {
            PModel::Const(p) => *p,
            PModel::Models(_, ms) if self.known => {
                if let Some(f) = features(
                    &self.deal,
                    self.dealer,
                    &self.calls,
                    c,
                    tricks,
                    &self.vul,
                    self.par_ns,
                ) {
                    let ps: Option<Vec<f64>> = ms.iter().map(|m| m.predict(&f)).collect();
                    if let Some(ps) = ps {
                        return ps.iter().sum::<f64>() / ps.len() as f64;
                    }
                }
                band_p(c, tricks, &self.vul)
            }
            _ => band_p(c, tricks, &self.vul),
        }
    }

    /// The contract and doubling errors [NS, EW] at `tricks`; `pmode` weights
    /// the doubled assumption by p (errors_p.errors).
    pub fn errors_at(&self, tricks: i32, pmode: bool, pm: &PModel) -> E2 {
        let mut e = E2::default();
        let actual = ns_score(self.contract.as_ref(), tricks, &self.vul);
        let Some(c) = &self.contract else {
            charge(&mut e.contract, actual, self.par_ns, 1.0);
            return e;
        };
        let made = tricks >= c.level + 6;
        let mine = |x: i32| {
            if c.decl == 'N' || c.decl == 'S' {
                x
            } else {
                -x
            }
        };
        let as_ = |d: u8| ns_score(Some(&Contract { dbl: d, ..*c }), tricks, &self.vul);
        let assumed;
        if c.dbl > 0 && made {
            assumed = as_(0);
        } else if c.dbl == 2 && !made {
            assumed = as_(1);
        } else if c.dbl == 0
            && !made
            && (rank(c.level, c.strain) > self.par_rank || mine(actual) > mine(self.par_ns))
        {
            let a = as_(1);
            if pmode {
                let p = self.p_for(tricks, pm);
                charge(&mut e.contract, a, self.par_ns, p);
                charge(&mut e.contract, actual, self.par_ns, 1.0 - p);
                charge(&mut e.doubling, actual, a, 1.0);
                return e;
            }
            assumed = a;
        } else {
            assumed = actual;
        }
        charge(&mut e.contract, assumed, self.par_ns, 1.0);
        charge(&mut e.doubling, actual, assumed, 1.0);
        e
    }

    /// The errors under a scoring target: at the DD tricks, or the
    /// expectation over the lookup's trick distribution.
    pub fn errors(&self, pmode: bool, pm: &PModel, target: &Target) -> E2 {
        match (target, &self.contract) {
            (Target::Expert(l), Some(c)) => {
                let mut tot = E2::default();
                for (t, p) in l.tricks_dist(c.level, c.strain, c.dbl > 0, self.tricks) {
                    let e = self.errors_at(t, pmode, pm);
                    for s in 0..2 {
                        tot.contract[s] += p * e.contract[s];
                        tot.doubling[s] += p * e.doubling[s];
                    }
                }
                tot
            }
            _ => self.errors_at(self.tricks, pmode, pm),
        }
    }
}

/// How a contract is scored: on its DD tricks, or by the expert as-played
/// distribution around them.
#[derive(Debug, Clone)]
pub enum Target {
    Dd,
    Expert(Lookup),
}

impl Target {
    pub fn name(&self) -> &'static str {
        match self {
            Target::Dd => "dd",
            Target::Expert(_) => "expert",
        }
    }
}

// ------------------------------------------------------------ expected IMPs (pmake)

/// E[IMP] to the actor of table `a` against `b` (calib.expected_imps): one
/// trick distribution when both are the same strain and declarer, the
/// product of the two otherwise. A table without a contract is passed out.
pub fn expected_imps(l: &Lookup, a: &Table, b: &Table, actor_ns: bool) -> f64 {
    let sg = if actor_ns { 1 } else { -1 };
    let dist = |t: &Table| -> Vec<(i32, f64)> {
        match &t.contract {
            None => vec![(0, 1.0)],
            Some(c) => l.tricks_dist(c.level, c.strain, c.dbl > 0, t.tricks),
        }
    };
    let sc = |t: &Table, k: i32| ns_score(t.contract.as_ref(), k, &t.vul);
    if let (Some(ca), Some(cb)) = (&a.contract, &b.contract) {
        if ca.strain == cb.strain && ca.decl == cb.decl {
            return dist(a)
                .iter()
                .map(|(t, p)| p * imp(sg * (sc(a, *t) - sc(b, *t))) as f64)
                .sum();
        }
    }
    let (da, db) = (dist(a), dist(b));
    let mut tot = 0.0;
    for (ta, pa) in &da {
        for (tb, pb) in &db {
            tot += pa * pb * imp(sg * (sc(a, *ta) - sc(b, *tb))) as f64;
        }
    }
    tot
}

// ------------------------------------------------------------ errors of a board pair

type CompareErrors = (Errs, Option<i32>, Option<i32>);

/// (errors, our NS score, par NS) of board x; BBA's from y where x matched BBA.
fn compare_errors(x: &RunBoard, y: &RunBoard) -> Option<CompareErrors> {
    let p = x.par.clone().unwrap_or_default();
    if let Some(e) = p.ours_errors {
        return Some((e, p.ours_ns, p.par_ns));
    }
    let q = y.par.clone().unwrap_or_default();
    if x.our_contract == x.reference_contract {
        if let Some(e) = q.reference_errors {
            return Some((e, q.reference_ns, q.par_ns));
        }
    }
    None
}

/// Whole-set totals against BBA (contract, doubling): BBA's minus ours.
pub fn whole(boards: &[RunBoard]) -> (i32, i32) {
    let (mut c, mut d) = (0, 0);
    for x in boards {
        let Some(p) = &x.par else { continue };
        let (Some(o), Some(r)) = (p.ours_errors, p.reference_errors) else {
            continue;
        };
        c += r.contract.iter().sum::<i32>() - o.contract.iter().sum::<i32>();
        d += r.doubling.iter().sum::<i32>() - o.doubling.iter().sum::<i32>();
    }
    (c, d)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judge {
    Contract,
    Doubling,
}

impl Judge {
    pub fn name(self) -> &'static str {
        match self {
            Judge::Contract => "contract",
            Judge::Doubling => "doubling",
        }
    }
}

/// One board whose auction changed.
#[derive(Debug, Clone)]
pub struct Changed {
    pub scenario: String,
    pub board: String,
    /// 0 even board, 1 odd.
    pub half: usize,
    pub scoring: Option<String>,
    /// 0 NS, 1 EW: the side that made the first differing call.
    pub actor: usize,
    pub actor_vul: bool,
    /// The first non-pass call of the shared prefix (`1N`), if any.
    pub opening: Option<String>,
    /// `context : base -> variant`.
    pub key: String,
    /// The actor's gain under the judge (contract errors p-weighted by the
    /// model, or the doubling errors at the full gap): positive = fewer errors.
    pub gain: f64,
    /// Plain DD IMPs to the actor, and the change in distance from par.
    pub dd_imps: Option<i32>,
    pub par_gain: Option<i32>,
    /// Expected IMPs to the actor under the offset lookup.
    pub pmake_imps: Option<f64>,
}

#[derive(Debug, Default)]
pub struct Diff {
    /// name -> [even boards, odd boards].
    pub cells: BTreeMap<String, [f64; 2]>,
    pub n: [usize; 2],
    pub skipped: usize,
    pub by: BTreeMap<String, f64>,
    pub cnt: BTreeMap<String, usize>,
    pub byj: BTreeMap<String, f64>,
    pub changed: Vec<Changed>,
    pub p_fallback: usize,
}

pub struct DiffOpts<'a> {
    pub judge: Judge,
    pub pm: &'a PModel,
    pub target: &'a Target,
    /// A P(make) lookup for the `pmake` yardstick (`Changed::pmake_imps`).
    pub pmake: Option<&'a Lookup>,
}

impl Diff {
    pub fn cell(&self, name: &str) -> [f64; 2] {
        self.cells.get(name).copied().unwrap_or([0.0, 0.0])
    }

    /// The cell that holds the verdict for the judge and model.
    pub fn verdict_cell(judge: Judge, pm: &PModel) -> &'static str {
        match (judge, pm) {
            (Judge::Contract, PModel::One) => "contract actor",
            (Judge::Contract, _) => "contract actor p",
            (Judge::Doubling, _) => "doubling actor",
        }
    }

    pub fn total_n(&self) -> usize {
        self.n[0] + self.n[1]
    }
}

pub fn diff(base: &[RunBoard], var: &[RunBoard], o: &DiffOpts) -> Diff {
    let mut d = Diff::default();
    let bmap: HashMap<(&str, &str), &RunBoard> = base
        .iter()
        .map(|x| ((x.scenario.as_str(), x.board.as_str()), x))
        .collect();
    let one = matches!(o.pm, PModel::One);
    let expert = matches!(o.target, Target::Expert(_));
    let pm1 = PModel::One;
    for v in var {
        let Some(b) = bmap.get(&(v.scenario.as_str(), v.board.as_str())).copied() else {
            continue;
        };
        let ov: Vec<String> = v.ours.iter().map(Call::short).collect();
        let ob: Vec<String> = b.ours.iter().map(Call::short).collect();
        if ov == ob {
            continue;
        }
        let (tb, tv) = (table_of(b, true, Some(v)), table_of(v, true, Some(b)));
        let (mut qb, mut qv): (Option<[f64; 2]>, Option<[f64; 2]>) = (None, None);
        let (e1b, e1v): (E2, E2);
        let (mut sb, mut sv, mut par) = (None, None, None);
        if expert {
            // the whole yardstick from the tables, as an expectation over the lookup
            let (Some(tb), Some(tv)) = (&tb, &tv) else {
                d.skipped += 1;
                continue;
            };
            e1b = tb.errors(false, &pm1, o.target);
            e1v = tv.errors(false, &pm1, o.target);
            if !one {
                qb = Some(tb.errors(true, o.pm, o.target).contract);
                qv = Some(tv.errors(true, o.pm, o.target).contract);
            }
        } else {
            let (Some((ebx, sbx, pbx)), Some((evx, svx, pvx))) =
                (compare_errors(b, v), compare_errors(v, b))
            else {
                d.skipped += 1;
                continue;
            };
            let f = |a: [i32; 2]| [a[0] as f64, a[1] as f64];
            e1b = E2 {
                contract: f(ebx.contract),
                doubling: f(ebx.doubling),
            };
            e1v = E2 {
                contract: f(evx.contract),
                doubling: f(evx.doubling),
            };
            if !one {
                match (&tb, &tv) {
                    (Some(tb), Some(tv)) => {
                        qb = Some(tb.errors_at(tb.tricks, true, o.pm).contract);
                        qv = Some(tv.errors_at(tv.tricks, true, o.pm).contract);
                    }
                    _ => d.p_fallback += 1,
                }
            }
            (sb, sv, par) = (sbx, svx, pvx.or(pbx));
        }
        let h = v.half();
        d.n[h] += 1;
        let mut i = 0;
        while i < ov.len().min(ob.len()) && ov[i] == ob[i] {
            i += 1;
        }
        let dealer = v.dealer.chars().next().unwrap_or('N');
        let seat = SEATS
            .chars()
            .nth((SEATS.find(dealer).unwrap_or(0) + i) % 4)
            .unwrap();
        let actor = if seat == 'N' || seat == 'S' { 0 } else { 1 };
        let mut tot = 0.0;
        for (kind, bb, vv) in [
            ("contract", e1b.contract, e1v.contract),
            ("doubling", e1b.doubling, e1v.doubling),
        ] {
            for s in 0..2 {
                let g = bb[s] - vv[s];
                let who = if s == actor { "actor" } else { "other" };
                d.cells.entry(format!("{kind} {who}")).or_default()[h] += g;
                tot += g;
            }
        }
        d.cells.entry("errors".into()).or_default()[h] += tot;
        let (qb, qv) = match (qb, qv) {
            (Some(a), Some(b)) => (a, b),
            _ => (e1b.contract, e1v.contract),
        };
        for s in 0..2 {
            let who = if s == actor { "actor" } else { "other" };
            d.cells.entry(format!("contract {who} p")).or_default()[h] += qb[s] - qv[s];
        }
        let (mut dd_imps, mut par_gain) = (None, None);
        if let (Some(sb), Some(sv), Some(par)) = (sb, sv, par) {
            let pg = imp((sb - par).abs()) - imp((sv - par).abs());
            d.cells.entry("distance from par".into()).or_default()[h] += pg as f64;
            let sg = if actor == 0 { 1 } else { -1 };
            let di = imp(sg * (sv - sb));
            d.cells.entry("side IMPs (actor)".into()).or_default()[h] += di as f64;
            dd_imps = Some(di);
            par_gain = Some(pg);
        }
        let mut pre: Vec<String> = ob[..i].to_vec();
        while pre.first().is_some_and(|c| c == "P") {
            pre.remove(0);
        }
        let tail: Vec<&str> = pre.iter().rev().take(3).rev().map(|s| s.as_str()).collect();
        let k = format!(
            "{} : {} -> {}",
            tail.join(" "),
            ob.get(i).map(|s| s.as_str()).unwrap_or("-"),
            ov.get(i).map(|s| s.as_str()).unwrap_or("-")
        );
        *d.by.entry(k.clone()).or_default() += tot;
        *d.cnt.entry(k.clone()).or_default() += 1;
        let ga = match o.judge {
            Judge::Contract => qb[actor] - qv[actor],
            Judge::Doubling => e1b.doubling[actor] - e1v.doubling[actor],
        };
        *d.byj.entry(k.clone()).or_default() += ga;
        let vulstr = vul_of(&v.vul);
        let actor_vul = vulnerable(&vulstr, if actor == 0 { 'N' } else { 'E' });
        let pmake_imps = match (o.pmake, &tb, &tv) {
            (Some(l), Some(tb), Some(tv)) => Some(expected_imps(l, tv, tb, actor == 0)),
            _ => None,
        };
        d.changed.push(Changed {
            scenario: v.scenario.clone(),
            board: v.board.clone(),
            half: h,
            scoring: v.scoring.clone(),
            actor,
            actor_vul,
            opening: pre.first().cloned(),
            key: k,
            gain: ga,
            dd_imps,
            par_gain,
            pmake_imps,
        });
    }
    d
}

/// Where the internal expert lookup is read from, in the main checkout.
pub const DEFAULT_LOOKUP: &str = ".rbb-cache/ppar/offset_dist_dedup.json";

/// Run `f` with the rayon pool sized from `RBB_CPUS` (the cpu-gate grant).
pub fn with_pool<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    match std::env::var("RBB_CPUS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
    {
        Some(n) if n > 0 => match rayon::ThreadPoolBuilder::new().num_threads(n).build() {
            Ok(p) => p.install(f),
            Err(_) => f(),
        },
        _ => f(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores() {
        assert_eq!(contract_score(3, 'N', 0, 9, false), 400);
        assert_eq!(contract_score(3, 'N', 0, 9, true), 600);
        assert_eq!(contract_score(4, 'S', 1, 9, false), -100);
        assert_eq!(contract_score(4, 'S', 1, 9, true), -200);
        assert_eq!(contract_score(6, 'H', 0, 12, true), 1430);
        assert_eq!(imp(-100), -3);
        assert_eq!(imp(5000), 24);
    }

    #[test]
    fn contracts_and_par() {
        let c = parse_contract("4SX S").unwrap();
        assert_eq!((c.level, c.strain, c.dbl, c.decl), (4, 'S', 1, 'S'));
        assert!(parse_contract("Pass").is_none());
        assert_eq!(parse_contract("3N N").unwrap().strain, 'N');
        assert_eq!(par_rank_of(Some("NS 3N+2")), rank(3, 'N'));
        assert_eq!(par_rank_of(Some("EW 4HX-1; EW 4SX-1")), rank(4, 'S'));
        assert_eq!(par_rank_of(Some("N 6D=")), rank(6, 'D'));
        assert_eq!(par_rank_of(None), 0);
    }

    fn lookup() -> Lookup {
        // a synthetic offset file: 3NT at margin -1 and 0
        Lookup::from_json(
            r#"{"table": {
                "game|nt|-|-1": {"p_offset": [0.0, 0.1, 0.5, 0.3, 0.1, 0.0]},
                "game|nt|-|+0": {"p_offset": [0.0, 0.0, 0.2, 0.6, 0.2, 0.0]}}}"#,
        )
        .unwrap()
    }

    #[test]
    fn offsets_become_a_trick_distribution() {
        let l = lookup();
        // 3NT with 8 DD tricks (margin -1)
        let d = l.tricks_dist(3, 'N', false, 8);
        let s: f64 = d.iter().map(|(_, p)| p).sum();
        assert!((s - 1.0).abs() < 1e-9, "{d:?}");
        let at = |t: i32| d.iter().find(|(x, _)| *x == t).map(|x| x.1).unwrap_or(0.0);
        assert!((at(7) - 0.5).abs() < 1e-9);
        assert!((at(8) - 0.3).abs() < 1e-9);
        assert!((at(9) - 0.1).abs() < 1e-9);
        // a missing cell is the DD result alone; tricks clamp to 0..13
        assert_eq!(l.tricks_dist(3, 'N', false, 12), vec![(12, 1.0)]);
        let c = Lookup::from_json(
            r#"{"table": {"partscore|suit|-|+0": {"p_offset": [0.5, 0.0, 0.0, 0.0, 0.0, 0.5]}}}"#,
        )
        .unwrap();
        assert_eq!(c.tricks_dist(1, 'S', false, 7), vec![(4, 0.5), (9, 0.5)]);
        assert_eq!(c.tricks_dist(1, 'S', false, 1), vec![(1, 1.0)]);
    }

    #[test]
    fn p_models_parse() {
        assert!(matches!(PModel::parse("one", None).unwrap(), PModel::One));
        assert!(matches!(
            PModel::parse("p=0.5", None).unwrap(),
            PModel::Const(_)
        ));
        assert!(PModel::parse("default", None).is_ok());
        assert!(PModel::parse("expert-imp", None).is_ok());
        assert!(PModel::parse("nope", None).is_err());
    }

    fn overbid() -> Table {
        // 4S by N undoubled, nobody vulnerable, one down at DD (9 tricks),
        // par: 3S making
        Table {
            contract: parse_contract("4S N"),
            tricks: 9,
            vul: "None".into(),
            par_ns: 140,
            par_rank: rank(3, 'S'),
            deal: String::new(),
            dealer: 'N',
            calls: vec![],
            known: false,
        }
    }

    #[test]
    fn constant_p_weights_between_the_extremes() {
        let t = overbid();
        let e1 = t.errors(true, &PModel::Const(1.0), &Target::Dd).contract[0];
        let e0 = t.errors(true, &PModel::Const(0.0), &Target::Dd).contract[0];
        let eh = t.errors(true, &PModel::Const(0.5), &Target::Dd).contract[0];
        assert!(e1 >= e0);
        assert!((eh - (e1 + e0) / 2.0).abs() < 1e-9);
        let one = t.errors(false, &PModel::One, &Target::Dd).contract[0];
        assert!((e1 - one).abs() < 1e-9);
    }

    #[test]
    fn expert_target_is_an_expectation() {
        let l = lookup();
        let mut t = overbid();
        t.contract = parse_contract("3N N");
        t.tricks = 8;
        let dd = t.errors(false, &PModel::One, &Target::Dd).contract[0];
        let ex = t.errors(false, &PModel::One, &Target::Expert(l)).contract[0];
        assert!(dd.is_finite() && ex.is_finite());
        assert_ne!(dd, ex);
    }
}
