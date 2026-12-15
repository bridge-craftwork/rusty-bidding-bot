//! The hand index: derived files beside Pavlicek's `rpdd.zrd` and the expert
//! deal store, both under `.rbb-cache/index/` (gitignored), read by
//! `rbb select` (docs/INDEX.md).
//!
//! Deals and double-dummy tables (c) 2007 Richard Pavlicek, rpbridge.net,
//! used with his permission. `rpdd.zrd` itself is never modified; the
//! features file is a sidecar of derived numbers, one record per rpdd index.
//!
//! # Records
//!
//! A `.zrd` record is 23 bytes: 13 of deal (two bits a card, the seat holding
//! it: W N E S = 0 1 2 3; cards SA, SK .. S2, HA .. C2; bit 0 first) and 10
//! of double-dummy table (a nibble a cell; strains NT S H D C, two bytes
//! each; seats W N E S, low nibble first). `bridge_encodings::zrd` is the
//! reference; the tests here check this module's reading against it.
//!
//! # Seats, rotations
//!
//! Seats are indexed N E S W = 0 1 2 3 here (the order of
//! `bridge_types::DECLARERS`). Rotation `r` is the deal with every hand moved
//! `r` seats clockwise: the hand that was North sits East when `r = 1`. The
//! seat that is `s` in the rotated deal held the hand at `(s + 4 - r) % 4`
//! in the original; the double-dummy table moves with it.
//!
//! # Features file (`pavlicek.feat`)
//!
//! 128-byte header (magic `RBBFEAT1`, version, record length 64, count,
//! source length, source fingerprint, a notice), then per rpdd index 64
//! bytes: for rotation 0..3, for seat N E S W (as seated in that rotation),
//! four bytes: `hcp`, shape code (u16 LE: rank of the (S,H,D,C) lengths
//! among the 560 patterns, in lexicographic order), flags (bit 0 balanced
//! 4333/4432/5332, bit 1 semi-balanced 5422/6322, bit 2 a 5+ card major, bit
//! 3 a 4+ card major, bits 4-7 controls, A = 2, K = 1). A separator record
//! has hcp 255 everywhere. `numpy.memmap(..., offset=128)` reads it.
//!
//! # Expert store (`expert.bin`)
//!
//! Built locally from bridge_deals_db, which has no licence: never
//! published, never committed, never in a test. 128-byte header (magic
//! `RBBXDD01`), then one 32-byte record per distinct deal sorted by its
//! 13-byte key: key, 10 bytes of table (zero when no table is known),
//! dealer (0-3 N E S W, 255 unknown), vulnerability (0 none, 1 NS, 2 EW,
//! 3 both, 255 unknown), source bits (1 FullDeals table, 2 deals.csv table,
//! 4 loaded from a `rbb dd` file, 8 in deals.csv, 16 in FullDeals), padding.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use bridge_types::{DdTable, Deal, Direction, Strain, DECLARERS, STRAINS};
use rayon::prelude::*;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub const ZRD_LEN: usize = 23;
pub const KEY_LEN: usize = 13;
pub const HEADER_LEN: usize = 128;
pub const FEAT_MAGIC: &[u8; 8] = b"RBBFEAT1";
pub const XDD_MAGIC: &[u8; 8] = b"RBBXDD01";
pub const FEAT_REC: usize = 64;
pub const XDD_REC: usize = 32;
pub const FEAT_FILE: &str = "pavlicek.feat";
pub const XDD_FILE: &str = "expert.bin";
const VERSION: u32 = 1;

const PAV_NOTICE: &str = "Deals and double-dummy tables (c) 2007 Richard Pavlicek, rpbridge.net, used with his permission. Derived features: rusty-bidding-bot.";
const XDD_NOTICE: &str =
    "Derived from bridge_deals_db (no licence). INTERNAL ONLY: never publish, never commit.";

/// Seat codes in a zrd record (W N E S) to this module's seats (N E S W).
const ZRD_TO_SEAT: [usize; 4] = [3, 0, 1, 2];
/// This module's seats to zrd seat codes.
const SEAT_TO_ZRD: [usize; 4] = [1, 2, 3, 0];

/// Where the index lives: `RBB_INDEX`, else `.rbb-cache/index` of the main
/// checkout (so a worktree reads the same files).
pub fn index_dir() -> PathBuf {
    if let Ok(p) = std::env::var("RBB_INDEX") {
        return PathBuf::from(p);
    }
    if let Ok(out) = std::process::Command::new("git")
        .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .output()
    {
        if out.status.success() {
            let common = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if let Some(main) = common.strip_suffix("/.git") {
                return PathBuf::from(main).join(".rbb-cache/index");
            }
        }
    }
    PathBuf::from(".rbb-cache/index")
}

/// The main checkout's parent, where the sibling repos are.
fn siblings_dir() -> PathBuf {
    let dir = index_dir();
    // <main>/.rbb-cache/index -> <main>/..
    dir.parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from(".."))
}

pub fn default_zrd() -> PathBuf {
    siblings_dir().join("rpdd-library/rpdd.zrd")
}

pub fn default_deals_db() -> PathBuf {
    siblings_dir().join("bridge_deals_db/releases/current")
}

// ---------------------------------------------------------------- headers

fn fnv(mut h: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// A cheap fingerprint of a big file: its length and its first and last MiB.
fn fingerprint(data: &[u8]) -> u64 {
    let n = data.len();
    let m = 1 << 20;
    let mut h = fnv(0xcbf29ce484222325, &(n as u64).to_le_bytes());
    h = fnv(h, &data[..n.min(m)]);
    h = fnv(h, &data[n.saturating_sub(m)..]);
    h
}

fn make_header(
    magic: &[u8; 8],
    rec_len: u32,
    count: u64,
    src_len: u64,
    fp: u64,
    notice: &str,
) -> [u8; HEADER_LEN] {
    let mut h = [0u8; HEADER_LEN];
    h[0..8].copy_from_slice(magic);
    h[8..12].copy_from_slice(&VERSION.to_le_bytes());
    h[12..16].copy_from_slice(&rec_len.to_le_bytes());
    h[16..24].copy_from_slice(&count.to_le_bytes());
    h[24..32].copy_from_slice(&src_len.to_le_bytes());
    h[32..40].copy_from_slice(&fp.to_le_bytes());
    let n = notice.len().min(HEADER_LEN - 40);
    h[40..40 + n].copy_from_slice(&notice.as_bytes()[..n]);
    h
}

struct Header {
    count: u64,
    src_len: u64,
    fp: u64,
}

fn read_header(data: &[u8], magic: &[u8; 8], rec_len: usize, what: &str) -> Result<Header> {
    if data.len() < HEADER_LEN || &data[0..8] != magic {
        return Err(
            format!("{what}: not an index file of this kind (bad magic); rebuild it").into(),
        );
    }
    let version = u32::from_le_bytes(data[8..12].try_into().unwrap());
    let rl = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
    if version != VERSION || rl != rec_len {
        return Err(format!("{what}: format version {version}, record {rl}; this build reads version {VERSION}, record {rec_len}; rebuild it").into());
    }
    let count = u64::from_le_bytes(data[16..24].try_into().unwrap());
    if data.len() as u64 != HEADER_LEN as u64 + count * rec_len as u64 {
        return Err(format!("{what}: truncated (header says {count} records)").into());
    }
    Ok(Header {
        count,
        src_len: u64::from_le_bytes(data[24..32].try_into().unwrap()),
        fp: u64::from_le_bytes(data[32..40].try_into().unwrap()),
    })
}

// ------------------------------------------------------------- deal bits

/// Four hands as 52-bit masks, seats N E S W; bit `suit * 13 + rank`, suit
/// 0 = spades .. 3 = clubs, rank 0 = ace .. 12 = two.
pub type Masks = [u64; 4];

/// The hands of a zrd record's first 13 bytes, or `None` for a separator.
pub fn masks(rec: &[u8]) -> Option<Masks> {
    let mut m = [0u64; 4];
    for i in 0..52 {
        let code = (rec[i / 4] >> ((i % 4) * 2)) & 3;
        m[ZRD_TO_SEAT[code as usize]] |= 1u64 << i;
    }
    m.iter().all(|x| x.count_ones() == 13).then_some(m)
}

/// Suit lengths S H D C.
pub fn lens(m: u64) -> [u8; 4] {
    let mut l = [0u8; 4];
    for (s, slot) in l.iter_mut().enumerate() {
        *slot = ((m >> (13 * s)) & 0x1fff).count_ones() as u8;
    }
    l
}

pub fn hcp(m: u64) -> u8 {
    let mut h = 0;
    for s in 0..4 {
        let g = ((m >> (13 * s)) & 0x1fff) as u32;
        h += 4 * (g & 1) + 3 * ((g >> 1) & 1) + 2 * ((g >> 2) & 1) + ((g >> 3) & 1);
    }
    h as u8
}

fn controls(m: u64) -> u8 {
    let mut c = 0;
    for s in 0..4 {
        let g = ((m >> (13 * s)) & 0x1fff) as u32;
        c += 2 * (g & 1) + ((g >> 1) & 1);
    }
    c as u8
}

fn shape_table() -> &'static Vec<u16> {
    static T: OnceLock<Vec<u16>> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = vec![u16::MAX; 14 * 14 * 14];
        let mut code = 0u16;
        for s in 0..=13usize {
            for h in 0..=(13 - s) {
                for d in 0..=(13 - s - h) {
                    t[(s * 14 + h) * 14 + d] = code;
                    code += 1;
                }
            }
        }
        debug_assert_eq!(code, 560);
        t
    })
}

pub fn shape_code(l: [u8; 4]) -> u16 {
    shape_table()[(l[0] as usize * 14 + l[1] as usize) * 14 + l[2] as usize]
}

pub const F_BALANCED: u8 = 1;
pub const F_SEMI: u8 = 2;
pub const F_MAJOR5: u8 = 4;
pub const F_MAJOR4: u8 = 8;

pub fn flags(l: [u8; 4], ctrl: u8) -> u8 {
    let mut s = l;
    s.sort_unstable_by(|a, b| b.cmp(a));
    let mut f = 0;
    if matches!(s, [4, 3, 3, 3] | [4, 4, 3, 2] | [5, 3, 3, 2]) {
        f |= F_BALANCED;
    }
    if matches!(s, [5, 4, 2, 2] | [6, 3, 2, 2]) {
        f |= F_SEMI;
    }
    if l[0] >= 5 || l[1] >= 5 {
        f |= F_MAJOR5;
    }
    if l[0] >= 4 || l[1] >= 4 {
        f |= F_MAJOR4;
    }
    f | (ctrl << 4)
}

/// The 16 bytes of one rotation of one deal: seat N E S W, four bytes each.
fn rotation_features(m: &Masks, r: usize, out: &mut [u8]) {
    for s in 0..4 {
        let h = m[(s + 4 - r) % 4];
        let l = lens(h);
        let sc = shape_code(l).to_le_bytes();
        out[s * 4] = hcp(h);
        out[s * 4 + 1] = sc[0];
        out[s * 4 + 2] = sc[1];
        out[s * 4 + 3] = flags(l, controls(h));
    }
}

/// Build the features sidecar for `zrd` into `out`. Returns the record count.
pub fn build_features(zrd: &Path, out: &Path) -> Result<u64> {
    let data = fs::read(zrd).map_err(|e| format!("{}: {e}", zrd.display()))?;
    if data.len() % ZRD_LEN != 0 {
        return Err(format!("{}: length is not a multiple of {ZRD_LEN}", zrd.display()).into());
    }
    let count = (data.len() / ZRD_LEN) as u64;
    let mut buf = vec![0u8; HEADER_LEN + count as usize * FEAT_REC];
    buf[..HEADER_LEN].copy_from_slice(&make_header(
        FEAT_MAGIC,
        FEAT_REC as u32,
        count,
        data.len() as u64,
        fingerprint(&data),
        PAV_NOTICE,
    ));
    buf[HEADER_LEN..]
        .par_chunks_mut(FEAT_REC)
        .zip(data.par_chunks(ZRD_LEN))
        .for_each(|(out, rec)| match masks(rec) {
            Some(m) => {
                for r in 0..4 {
                    rotation_features(&m, r, &mut out[r * 16..r * 16 + 16]);
                }
            }
            None => out.fill(255),
        });
    if let Some(dir) = out.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = out.with_extension("tmp");
    fs::write(&tmp, &buf)?;
    fs::rename(&tmp, out)?;
    Ok(count)
}

// ------------------------------------------------------------ DD decoding

/// The table bytes of a record (10 bytes) as `[strain NT S H D C][zrd seat
/// W N E S]`, or `None` when the table is all zero (not solved).
pub fn dd_raw(rec: &[u8]) -> Option<[[u8; 4]; 5]> {
    let t = &rec[KEY_LEN..ZRD_LEN];
    if t.iter().all(|b| *b == 0) {
        return None;
    }
    let mut raw = [[0u8; 4]; 5];
    for (k, row) in raw.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            let b = t[2 * k + j / 2];
            *cell = if j % 2 == 0 { b & 15 } else { b >> 4 };
        }
    }
    Some(raw)
}

fn strain_slot(s: Strain) -> usize {
    match s {
        Strain::NoTrump => 0,
        Strain::Spades => 1,
        Strain::Hearts => 2,
        Strain::Diamonds => 3,
        Strain::Clubs => 4,
    }
}

/// The table of rotation `r` of a record's deal.
pub fn dd_table(raw: &[[u8; 4]; 5], r: usize) -> DdTable {
    DdTable::from_fn(|decl, strain| {
        let seat = (decl.to_index() + 4 - r) % 4;
        raw[strain_slot(strain)][SEAT_TO_ZRD[seat]]
    })
}

/// The table's 10 bytes in zrd packing.
pub fn pack_table(t: &DdTable) -> [u8; 10] {
    let mut out = [0u8; 10];
    for strain in STRAINS {
        let k = strain_slot(strain);
        for seat in 0..4 {
            let v = t.tricks(DECLARERS[ZRD_TO_SEAT[seat]], strain) & 15;
            out[2 * k + seat / 2] |= if seat % 2 == 0 { v } else { v << 4 };
        }
    }
    out
}

/// The key (13 deal bytes) of a deal, via the reference encoder.
pub fn key_of(deal: &Deal) -> Result<[u8; KEY_LEN]> {
    let rec = bridge_encodings::zrd::write_record(deal, None)?;
    Ok(rec[..KEY_LEN].try_into().unwrap())
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

// ------------------------------------------------------------ the sources

/// One deal of a source: its 23 bytes and where it came from.
pub struct Row<'a> {
    /// The index of the deal in its source (rpdd index, or position in the
    /// expert store).
    pub index: u64,
    pub rec: [u8; ZRD_LEN],
    /// Dealer 0-3 N E S W, vulnerability 0-3, when the source knows them.
    pub dealer: Option<u8>,
    pub vul: Option<u8>,
    /// Sixteen feature bytes per rotation, when there is a features file.
    pub features: Option<&'a [u8]>,
}

pub struct Source {
    pub tag: &'static str,
    data: Vec<u8>,
    feats: Option<Vec<u8>>,
    pavlicek: bool,
    stride: u64,
    offset: u64,
    n: u64,
}

impl Source {
    /// `pavlicek` (all 10,485,760), `pavlicek:1M@3` (every `round(total /
    /// 1M)`th from index 3: 1M is 1,000,000 or 2^20, either gives 10), or
    /// `expert`.
    pub fn open(spec: &str, need_features: bool) -> Result<Source> {
        let dir = index_dir();
        let (kind, view) = spec
            .split_once(':')
            .map_or((spec, None), |(a, b)| (a, Some(b)));
        match kind {
            "pavlicek" => {
                let zrd = default_zrd();
                let data = fs::read(&zrd).map_err(|e| format!("{}: {e}", zrd.display()))?;
                let total = (data.len() / ZRD_LEN) as u64;
                let feats = if need_features {
                    let p = dir.join(FEAT_FILE);
                    match fs::read(&p) {
                        Ok(f) => {
                            let h =
                                read_header(&f, FEAT_MAGIC, FEAT_REC, &p.display().to_string())?;
                            if h.count != total
                                || h.src_len != data.len() as u64
                                || h.fp != fingerprint(&data)
                            {
                                return Err(format!("{}: built from a different rpdd.zrd; rebuild it (rbb index pavlicek)", p.display()).into());
                            }
                            Some(f)
                        }
                        Err(_) => None,
                    }
                } else {
                    None
                };
                let (mut stride, mut offset, mut n) = (1, 0, total);
                if let Some(v) = view {
                    let (c, o) = v.split_once('@').unwrap_or((v, "0"));
                    let count = parse_count(c)?;
                    offset = o.parse().map_err(|_| format!("bad view offset {o:?}"))?;
                    stride = ((total as f64 / count as f64).round() as u64).max(1);
                    n = if offset >= total {
                        0
                    } else {
                        (total - offset).div_ceil(stride)
                    };
                }
                Ok(Source {
                    tag: "rpdd",
                    data,
                    feats,
                    pavlicek: true,
                    stride,
                    offset,
                    n,
                })
            }
            "expert" => {
                let p = dir.join(XDD_FILE);
                let data = fs::read(&p).map_err(|e| {
                    format!("{}: {e} (build it with rbb index expert)", p.display())
                })?;
                let h = read_header(&data, XDD_MAGIC, XDD_REC, &p.display().to_string())?;
                Ok(Source {
                    tag: "bddb",
                    data,
                    feats: None,
                    pavlicek: false,
                    stride: 1,
                    offset: 0,
                    n: h.count,
                })
            }
            _ => Err(format!("unknown source {spec:?}: pavlicek[:N@K] or expert").into()),
        }
    }

    pub fn len(&self) -> u64 {
        self.n
    }

    /// Position in the view of the deal whose index in the source is `i`.
    pub fn position(&self, i: u64) -> u64 {
        if self.pavlicek {
            (i - self.offset) / self.stride
        } else {
            i
        }
    }

    /// The deal whose index in the source is `i` (it must be in the view).
    pub fn by_index(&self, i: u64) -> Row<'_> {
        self.row(self.position(i))
    }

    pub fn has_features(&self) -> bool {
        self.feats.is_some()
    }

    /// The `k`th deal of the view.
    pub fn row(&self, k: u64) -> Row<'_> {
        if self.pavlicek {
            let i = self.offset + k * self.stride;
            let at = i as usize * ZRD_LEN;
            let rec: [u8; ZRD_LEN] = self.data[at..at + ZRD_LEN].try_into().unwrap();
            let features = self.feats.as_ref().map(|f| {
                let a = HEADER_LEN + i as usize * FEAT_REC;
                &f[a..a + FEAT_REC]
            });
            Row {
                index: i,
                rec,
                dealer: None,
                vul: None,
                features,
            }
        } else {
            let at = HEADER_LEN + k as usize * XDD_REC;
            let r = &self.data[at..at + XDD_REC];
            let d = r[23];
            let v = r[24];
            Row {
                index: k,
                rec: r[..ZRD_LEN].try_into().unwrap(),
                dealer: (d < 4).then_some(d),
                vul: (v < 4).then_some(v),
                features: None,
            }
        }
    }
}

fn parse_count(s: &str) -> Result<u64> {
    let s = s.trim();
    let (num, mult) = if let Some(n) = s.strip_suffix(['M', 'm']) {
        (n, 1_000_000.0)
    } else if let Some(n) = s.strip_suffix(['K', 'k']) {
        (n, 1_000.0)
    } else {
        (s, 1.0)
    };
    let v: f64 = num.parse().map_err(|_| format!("bad count {s:?}"))?;
    let c = (v * mult) as u64;
    if c == 0 {
        return Err("a view needs a positive count".into());
    }
    Ok(c)
}

// ----------------------------------------------------------- CSV (minimal)

/// Calls `f` with the fields of each record of a CSV text (RFC 4180 quoting,
/// quoted newlines allowed).
fn csv_records(data: &[u8], mut f: impl FnMut(&[Vec<u8>])) {
    let mut fields: Vec<Vec<u8>> = vec![Vec::new()];
    let mut quoted = false;
    let mut i = 0;
    let mut used = 1;
    let n = data.len();
    while i < n {
        let c = data[i];
        if quoted {
            if c == b'"' {
                if i + 1 < n && data[i + 1] == b'"' {
                    fields[used - 1].push(b'"');
                    i += 1;
                } else {
                    quoted = false;
                }
            } else {
                fields[used - 1].push(c);
            }
        } else {
            match c {
                b'"' => quoted = true,
                b',' => {
                    if fields.len() == used {
                        fields.push(Vec::new());
                    } else {
                        fields[used].clear();
                    }
                    used += 1;
                }
                b'\r' => {}
                b'\n' => {
                    f(&fields[..used]);
                    fields[0].clear();
                    used = 1;
                }
                _ => fields[used - 1].push(c),
            }
        }
        i += 1;
    }
    if used > 1 || !fields[0].is_empty() {
        f(&fields[..used]);
    }
}

fn col(header: &[Vec<u8>], name: &str) -> Result<usize> {
    header
        .iter()
        .position(|h| h.as_slice() == name.as_bytes())
        .ok_or_else(|| format!("no column {name}").into())
}

// ----------------------------------------------------------- expert store

#[derive(Default, Clone)]
struct Entry {
    table: Option<[u8; 10]>,
    dealer: u8,
    vul: u8,
    src: u8,
}

/// "W:a.b.c.d N.. E.. S.." as a Deal; `10` for `T`, tolerated.
fn parse_hands(s: &str) -> Option<Deal> {
    let s = s.replace("10", "T");
    let d = Deal::from_pbn(s.trim())?;
    d.is_valid().then_some(d)
}

/// `{'W': [12, 8, 12, 12, 11], 'N': [..], ...}` as a table (strains N S H D C).
fn parse_dds(s: &str) -> Option<DdTable> {
    let mut t = DdTable::new();
    let order = [
        Strain::NoTrump,
        Strain::Spades,
        Strain::Hearts,
        Strain::Diamonds,
        Strain::Clubs,
    ];
    for (letter, dir) in [
        ('N', Direction::North),
        ('E', Direction::East),
        ('S', Direction::South),
        ('W', Direction::West),
    ] {
        let at = s.find(&format!("'{letter}': ["))? + 6;
        let end = s[at..].find(']')? + at;
        let vals: Vec<u8> = s[at..end]
            .split(',')
            .filter_map(|v| v.trim().parse().ok())
            .collect();
        if vals.len() != 5 {
            return None;
        }
        for (st, v) in order.iter().zip(vals) {
            t.set(dir, *st, v);
        }
    }
    Some(t)
}

fn dir_code(c: &str) -> u8 {
    match c {
        "N" => 0,
        "E" => 1,
        "S" => 2,
        "W" => 3,
        _ => 255,
    }
}

fn vul_code(c: &str) -> u8 {
    match c {
        "Z" | "None" | "-" => 0,
        "N" | "NS" => 1,
        "E" | "EW" => 2,
        "B" | "All" | "Both" => 3,
        _ => 255,
    }
}

#[derive(Default, Debug)]
pub struct ExpertReport {
    pub deals_rows: u64,
    pub fulldeals_rows: u64,
    pub unparsed: u64,
    pub distinct: u64,
    pub with_table: u64,
    pub from_fulldeals: u64,
    pub from_deals_csv: u64,
    pub bad_table: u64,
    pub table_disagree: u64,
}

/// Build `expert.bin` from `db` (a bridge_deals_db release folder).
pub fn build_expert(db: &Path, out: &Path) -> Result<ExpertReport> {
    let mut rep = ExpertReport::default();
    let mut map: HashMap<[u8; KEY_LEN], Entry> = HashMap::new();
    let mut put = |rep: &mut ExpertReport,
                   hands: &str,
                   dealer: &str,
                   vul: &str,
                   table: Option<DdTable>,
                   src: u8,
                   table_bit: u8| {
        let Some(deal) = parse_hands(hands) else {
            rep.unparsed += 1;
            return;
        };
        let Ok(key) = key_of(&deal) else {
            rep.unparsed += 1;
            return;
        };
        let e = map.entry(key).or_insert_with(|| Entry {
            dealer: dir_code(dealer),
            vul: vul_code(vul),
            ..Default::default()
        });
        e.src |= src;
        if let Some(t) = table {
            if bridge_types::is_solved(&deal, &t) == Some(false) {
                rep.bad_table += 1;
                return;
            }
            let packed = pack_table(&t);
            match e.table {
                None => {
                    e.table = Some(packed);
                    e.src |= table_bit;
                }
                Some(old) if old != packed => rep.table_disagree += 1,
                _ => e.src |= table_bit,
            }
        }
    };

    let deals = fs::read(db.join("deals.csv"))
        .map_err(|e| format!("{}: {e}", db.join("deals.csv").display()))?;
    let mut cols: Option<(usize, usize, usize, usize)> = None;
    let mut err = None;
    csv_records(&deals, |f| match cols {
        None => match (
            col(f, "Hands"),
            col(f, "Dealer"),
            col(f, "Vulnerability"),
            col(f, "DDS"),
        ) {
            (Ok(a), Ok(b), Ok(c), Ok(d)) => cols = Some((a, b, c, d)),
            _ => err = Some("deals.csv: missing a column"),
        },
        Some((h, d, v, s)) => {
            rep.deals_rows += 1;
            let hands = String::from_utf8_lossy(&f[h]).to_string();
            let dds = String::from_utf8_lossy(&f[s]).to_string();
            let t = if dds.trim().is_empty() {
                None
            } else {
                parse_dds(&dds)
            };
            put(
                &mut rep,
                &hands,
                &String::from_utf8_lossy(&f[d]),
                &String::from_utf8_lossy(&f[v]),
                t,
                8,
                2,
            );
        }
    });
    drop(deals);
    if let Some(e) = err {
        return Err(e.into());
    }

    let full = fs::read(db.join("FullDeals.csv"))
        .map_err(|e| format!("{}: {e}", db.join("FullDeals.csv").display()))?;
    let mut cols: Option<(usize, usize, usize, usize, [usize; 20])> = None;
    csv_records(&full, |f| match cols {
        None => {
            let mut dd = [0usize; 20];
            let mut ok = true;
            let mut i = 0;
            for d in ["N", "E", "S", "W"] {
                for s in ["N", "S", "H", "D", "C"] {
                    match col(f, &format!("DD_{d}_{s}")) {
                        Ok(c) => dd[i] = c,
                        Err(_) => ok = false,
                    }
                    i += 1;
                }
            }
            match (
                col(f, "Hands"),
                col(f, "Dealer"),
                col(f, "Vulnerability"),
                col(f, "DDS"),
            ) {
                (Ok(a), Ok(b), Ok(c), Ok(d)) if ok => cols = Some((a, b, c, d, dd)),
                _ => err = Some("FullDeals.csv: missing a column"),
            }
        }
        Some((h, d, v, s, dd)) => {
            rep.fulldeals_rows += 1;
            let hands = String::from_utf8_lossy(&f[h]).to_string();
            let mut t = DdTable::new();
            let mut full_ok = true;
            let mut i = 0;
            for dir in DECLARERS {
                for st in [
                    Strain::NoTrump,
                    Strain::Spades,
                    Strain::Hearts,
                    Strain::Diamonds,
                    Strain::Clubs,
                ] {
                    match String::from_utf8_lossy(&f[dd[i]]).trim().parse::<u8>() {
                        Ok(x) if x <= 13 => t.set(dir, st, x),
                        _ => full_ok = false,
                    }
                    i += 1;
                }
            }
            let table = if full_ok {
                Some(t)
            } else {
                let dds = String::from_utf8_lossy(&f[s]).to_string();
                if dds.trim().is_empty() {
                    None
                } else {
                    parse_dds(&dds)
                }
            };
            put(
                &mut rep,
                &hands,
                &String::from_utf8_lossy(&f[d]),
                &String::from_utf8_lossy(&f[v]),
                table,
                16,
                if full_ok { 1 } else { 2 },
            );
        }
    });
    drop(full);
    if let Some(e) = err {
        return Err(e.into());
    }

    let mut keys: Vec<[u8; KEY_LEN]> = map.keys().copied().collect();
    keys.sort_unstable();
    rep.distinct = keys.len() as u64;
    let mut buf = Vec::with_capacity(HEADER_LEN + keys.len() * XDD_REC);
    buf.extend_from_slice(&make_header(
        XDD_MAGIC,
        XDD_REC as u32,
        keys.len() as u64,
        0,
        0,
        XDD_NOTICE,
    ));
    for k in &keys {
        let e = &map[k];
        let mut r = [0u8; XDD_REC];
        r[..KEY_LEN].copy_from_slice(k);
        if let Some(t) = e.table {
            r[KEY_LEN..ZRD_LEN].copy_from_slice(&t);
            rep.with_table += 1;
            if e.src & 1 != 0 {
                rep.from_fulldeals += 1;
            } else {
                rep.from_deals_csv += 1;
            }
        }
        r[23] = e.dealer;
        r[24] = e.vul;
        r[25] = e.src;
        buf.extend_from_slice(&r);
    }
    if let Some(dir) = out.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = out.with_extension("tmp");
    fs::write(&tmp, &buf)?;
    fs::rename(&tmp, out)?;
    Ok(rep)
}

/// Fill the expert store's missing tables from `rbb dd` output (or the
/// `compare` cache `.rbb-cache/dd.jsonl`): lines of `{"deal": "N:...",
/// "tricks": [20 numbers by declarer N E S W, strain C D H S NT]}` or
/// `"tricks": {"N": [5], ...}`. Returns (filled, already had one, not in the
/// store).
pub fn load_dd(store: &Path, files: &[PathBuf]) -> Result<(u64, u64, u64)> {
    let mut data = fs::read(store).map_err(|e| format!("{}: {e}", store.display()))?;
    let h = read_header(&data, XDD_MAGIC, XDD_REC, &store.display().to_string())?;
    let n = h.count as usize;
    let (mut filled, mut had, mut absent) = (0, 0, 0);
    for file in files {
        let text = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let v: serde_json::Value =
                serde_json::from_str(line).map_err(|e| format!("{}: {e}", file.display()))?;
            let Some(deal) = v["deal"].as_str().and_then(Deal::from_pbn) else {
                continue;
            };
            let Some(table) = table_from_json(&v["tricks"]) else {
                continue;
            };
            let key = key_of(&deal)?;
            // binary search over the sorted records
            let (mut lo, mut hi) = (0usize, n);
            while lo < hi {
                let mid = (lo + hi) / 2;
                let at = HEADER_LEN + mid * XDD_REC;
                if data[at..at + KEY_LEN] < key[..] {
                    lo = mid + 1;
                } else {
                    hi = mid;
                }
            }
            let at = HEADER_LEN + lo * XDD_REC;
            if lo >= n || data[at..at + KEY_LEN] != key[..] {
                absent += 1;
                continue;
            }
            if data[at + KEY_LEN..at + ZRD_LEN].iter().any(|b| *b != 0) {
                had += 1;
                continue;
            }
            data[at + KEY_LEN..at + ZRD_LEN].copy_from_slice(&pack_table(&table));
            data[at + 25] |= 4;
            filled += 1;
        }
    }
    let tmp = store.with_extension("tmp");
    fs::write(&tmp, &data)?;
    fs::rename(&tmp, store)?;
    Ok((filled, had, absent))
}

fn table_from_json(v: &serde_json::Value) -> Option<DdTable> {
    let mut t = DdTable::new();
    if let Some(a) = v.as_array() {
        if a.len() != 20 {
            return None;
        }
        for (i, x) in a.iter().enumerate() {
            t.set(DECLARERS[i / 5], STRAINS[i % 5], x.as_u64()? as u8);
        }
    } else if let Some(o) = v.as_object() {
        for d in DECLARERS {
            let row = o.get(&d.to_char().to_string())?.as_array()?;
            if row.len() != 5 {
                return None;
            }
            for (j, x) in row.iter().enumerate() {
                t.set(d, STRAINS[j], x.as_u64()? as u8);
            }
        }
    } else {
        return None;
    }
    (!t.is_null()).then_some(t)
}

/// What `rbb index info` prints.
pub fn info() -> Result<String> {
    let dir = index_dir();
    let mut s = format!("index dir: {}\n", dir.display());
    let zrd = default_zrd();
    s += &format!(
        "rpdd.zrd: {} ({})\n",
        zrd.display(),
        if zrd.exists() { "present" } else { "MISSING" }
    );
    let f = dir.join(FEAT_FILE);
    match fs::read(&f) {
        Ok(d) => match read_header(&d, FEAT_MAGIC, FEAT_REC, FEAT_FILE) {
            Ok(h) => s += &format!("{FEAT_FILE}: {} records, {} MB\n", h.count, d.len() >> 20),
            Err(e) => s += &format!("{FEAT_FILE}: {e}\n"),
        },
        Err(_) => s += &format!("{FEAT_FILE}: not built (rbb index pavlicek)\n"),
    }
    let x = dir.join(XDD_FILE);
    match fs::read(&x) {
        Ok(d) => match read_header(&d, XDD_MAGIC, XDD_REC, XDD_FILE) {
            Ok(h) => {
                let with = d[HEADER_LEN..]
                    .chunks(XDD_REC)
                    .filter(|r| r[KEY_LEN..ZRD_LEN].iter().any(|b| *b != 0))
                    .count();
                s += &format!(
                    "{XDD_FILE}: {} deals, {with} with a table, {} without\n",
                    h.count,
                    h.count as usize - with
                );
            }
            Err(e) => s += &format!("{XDD_FILE}: {e}\n"),
        },
        Err(_) => s += &format!("{XDD_FILE}: not built (rbb index expert)\n"),
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bridge_types::Direction;

    // A synthetic deal (not from any corpus).
    const DEAL: &str = "N:AKJ642.742.Q5.J7 T.A953.T942.K953 98.KJ6.AK87.AQ62 Q753.QT8.J63.T84";

    fn record() -> [u8; ZRD_LEN] {
        let deal = Deal::from_pbn(DEAL).unwrap();
        let mut t = DdTable::new();
        for (i, d) in DECLARERS.iter().enumerate() {
            for (j, s) in STRAINS.iter().enumerate() {
                t.set(*d, *s, ((i * 5 + j) % 13) as u8 + 1);
            }
        }
        bridge_encodings::zrd::write_record(&deal, Some(&t)).unwrap()
    }

    #[test]
    fn hands_and_features_agree_with_the_reference_reader() {
        let rec = record();
        let m = masks(&rec).unwrap();
        let deal = Deal::from_pbn(DEAL).unwrap();
        for (s, d) in DECLARERS.iter().enumerate() {
            assert_eq!(hcp(m[s]), deal.hand(*d).hcp(), "hcp seat {s}");
        }
        assert_eq!(lens(m[0]), [6, 3, 2, 2]);
        let f = flags(lens(m[0]), controls(m[0]));
        assert_eq!(f & 15, F_SEMI | F_MAJOR5 | F_MAJOR4);
        assert_eq!(f >> 4, 3); // AK of spades
        assert_eq!(
            shape_table().iter().filter(|c| **c != u16::MAX).count(),
            560
        );
    }

    #[test]
    fn dd_decoding_and_packing_round_trip() {
        let rec = record();
        let Some(bridge_encodings::zrd::Record::Deal {
            table: Some(want), ..
        }) = Some(bridge_encodings::zrd::read_record(&rec).unwrap())
        else {
            panic!()
        };
        let raw = dd_raw(&rec).unwrap();
        assert_eq!(dd_table(&raw, 0), want);
        assert_eq!(pack_table(&want), rec[KEY_LEN..]);
        // Rotating by one seat: East now holds what North held.
        let r1 = dd_table(&raw, 1);
        for s in STRAINS {
            assert_eq!(
                r1.tricks(Direction::East, s),
                want.tricks(Direction::North, s)
            );
            assert_eq!(
                r1.tricks(Direction::North, s),
                want.tricks(Direction::West, s)
            );
        }
    }

    #[test]
    fn rotation_features_follow_the_hands() {
        let rec = record();
        let m = masks(&rec).unwrap();
        let mut f = [0u8; 64];
        for r in 0..4 {
            rotation_features(&m, r, &mut f[r * 16..r * 16 + 16]);
        }
        // Rotation 1: East's hcp is the original North's.
        assert_eq!(f[16 + 4], hcp(m[0]));
        assert_eq!(f[16], hcp(m[3]));
    }

    #[test]
    fn csv_reads_quotes_and_newlines() {
        let mut got = Vec::new();
        csv_records(b"a,b\n1,\"x,\"\"y\"\"\nz\"\n3,\n", |f| {
            got.push(
                f.iter()
                    .map(|x| String::from_utf8_lossy(x).to_string())
                    .collect::<Vec<_>>(),
            )
        });
        assert_eq!(got[1], vec!["1", "x,\"y\"\nz"]);
        assert_eq!(got[2], vec!["3", ""]);
    }

    #[test]
    fn dds_dictionary_parses() {
        let t = parse_dds("{'W': [12, 8, 12, 12, 11], 'N': [1, 5, 1, 1, 2], 'E': [12, 8, 12, 12, 11], 'S': [1, 5, 1, 1, 2]}").unwrap();
        assert_eq!(t.tricks(Direction::West, Strain::NoTrump), 12);
        assert_eq!(t.tricks(Direction::North, Strain::Spades), 5);
        assert_eq!(t.tricks(Direction::South, Strain::Clubs), 2);
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rbb-index-test-{}-{name}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn features_file_builds_and_is_checked() {
        let dir = temp("feat");
        let zrd = dir.join("synthetic.zrd");
        let mut data = record().to_vec();
        data.extend_from_slice(&[0u8; ZRD_LEN]); // a separator
        fs::write(&zrd, &data).unwrap();
        let out = dir.join("f.feat");
        assert_eq!(build_features(&zrd, &out).unwrap(), 2);
        let f = fs::read(&out).unwrap();
        let h = read_header(&f, FEAT_MAGIC, FEAT_REC, "t").unwrap();
        assert_eq!(
            (h.count, h.src_len, h.fp),
            (2, data.len() as u64, fingerprint(&data))
        );
        assert!(String::from_utf8_lossy(&f[40..128]).contains("Richard Pavlicek"));
        let m = masks(&data).unwrap();
        assert_eq!(f[HEADER_LEN], hcp(m[0]));
        assert!(f[HEADER_LEN + FEAT_REC..].iter().all(|b| *b == 255));
        assert!(read_header(&f[..f.len() - 1], FEAT_MAGIC, FEAT_REC, "t").is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn load_dd_fills_only_missing_tables() {
        let dir = temp("xdd");
        let deal = Deal::from_pbn(DEAL).unwrap();
        let key = key_of(&deal).unwrap();
        let mut rec = [0u8; XDD_REC];
        rec[..KEY_LEN].copy_from_slice(&key);
        rec[23] = 255;
        rec[24] = 255;
        let mut buf = make_header(XDD_MAGIC, XDD_REC as u32, 1, 0, 0, XDD_NOTICE).to_vec();
        buf.extend_from_slice(&rec);
        let store = dir.join("x.bin");
        fs::write(&store, &buf).unwrap();
        let line = format!("{{\"deal\":\"{DEAL}\",\"tricks\":{{\"N\":[1,2,3,4,5],\"E\":[6,7,8,9,10],\"S\":[1,2,3,4,5],\"W\":[6,7,8,9,10]}}}}\n");
        let file = dir.join("dd.jsonl");
        fs::write(&file, &line).unwrap();
        assert_eq!(load_dd(&store, &[file.clone()]).unwrap(), (1, 0, 0));
        assert_eq!(load_dd(&store, &[file]).unwrap(), (0, 1, 0));
        let d = fs::read(&store).unwrap();
        let raw = dd_raw(&d[HEADER_LEN..]).unwrap();
        let t = dd_table(&raw, 0);
        assert_eq!(t.tricks(Direction::East, STRAINS[4]), 10);
        assert_eq!(t.tricks(Direction::North, STRAINS[0]), 1);
        assert_eq!(d[HEADER_LEN + 25] & 4, 4);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn view_spec_counts() {
        assert_eq!(parse_count("1M").unwrap(), 1_000_000);
        assert_eq!(parse_count("500k").unwrap(), 500_000);
    }
}
