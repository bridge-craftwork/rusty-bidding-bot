//! Generates `$OUT_DIR/assets.rs`: the convention pack's published snapshot
//! (`pack/pack.json`, copied from bridge-common-conventions by
//! `scripts/sync_pack.py`), and the stock cards the snapshot carries
//! (`stock_cards`: each card's `.bbsa` and, where it has one, card JSON),
//! so a binary (the release `rbb`, the WASM build) carries rules and cards to
//! bid with and needs no filesystem or network to load them. A host may
//! still hand the engine a newer snapshot, whose own cards then come first.
//!
//! The cards are read out of the snapshot with the small JSON reader below
//! (this crate has no dependencies), not kept as files of their own.

use std::fmt::Write as _;
use std::path::PathBuf;

/// Just enough JSON to find `stock_cards`: strings and objects are kept,
/// everything else is skipped.
enum Val {
    Str(String),
    Obj(Vec<(String, Val)>),
    Other,
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn ws(&mut self) {
        while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn string(&mut self) -> String {
        assert_eq!(self.b[self.i], b'"');
        self.i += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let c = self.b[self.i];
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(out).expect("pack.json is UTF-8"),
                b'\\' => {
                    let e = self.b[self.i];
                    self.i += 1;
                    match e {
                        b'n' => out.push(b'\n'),
                        b't' => out.push(b'\t'),
                        b'r' => out.push(b'\r'),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'u' => {
                            let mut code = self.hex4();
                            // A surrogate pair is one character.
                            if (0xd800..0xdc00).contains(&code)
                                && self.b[self.i] == b'\\'
                                && self.b[self.i + 1] == b'u'
                            {
                                self.i += 2;
                                let low = self.hex4();
                                code = 0x10000 + ((code - 0xd800) << 10) + (low - 0xdc00);
                            }
                            let ch = char::from_u32(code).expect("a valid character");
                            let mut buf = [0u8; 4];
                            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                        other => out.push(other), // " \\ /
                    }
                }
                _ => out.push(c),
            }
        }
    }

    fn hex4(&mut self) -> u32 {
        let h = std::str::from_utf8(&self.b[self.i..self.i + 4]).unwrap();
        self.i += 4;
        u32::from_str_radix(h, 16).expect("hex digits")
    }

    fn value(&mut self) -> Val {
        self.ws();
        match self.b[self.i] {
            b'"' => Val::Str(self.string()),
            b'{' => {
                self.i += 1;
                let mut members = Vec::new();
                loop {
                    self.ws();
                    match self.b[self.i] {
                        b'}' => {
                            self.i += 1;
                            return Val::Obj(members);
                        }
                        b',' => self.i += 1,
                        _ => {
                            let key = self.string();
                            self.ws();
                            assert_eq!(self.b[self.i], b':');
                            self.i += 1;
                            members.push((key, self.value()));
                        }
                    }
                }
            }
            b'[' => {
                self.i += 1;
                loop {
                    self.ws();
                    match self.b[self.i] {
                        b']' => {
                            self.i += 1;
                            return Val::Other;
                        }
                        b',' => self.i += 1,
                        _ => {
                            self.value();
                        }
                    }
                }
            }
            _ => {
                while !matches!(self.b[self.i], b',' | b'}' | b']') {
                    self.i += 1;
                }
                Val::Other
            }
        }
    }
}

/// The snapshot's stock cards as (name, `.bbsa` text, JSON text).
fn stock_cards(pack_text: &str) -> Vec<(String, Option<String>, Option<String>)> {
    let Val::Obj(doc) = (Reader {
        b: pack_text.as_bytes(),
        i: 0,
    })
    .value() else {
        panic!("pack/pack.json: not an object");
    };
    let Some((_, Val::Obj(cards))) = doc.into_iter().find(|(k, _)| k == "stock_cards") else {
        return Vec::new();
    };
    let mut out: Vec<_> = cards
        .into_iter()
        .map(|(name, v)| {
            let Val::Obj(parts) = v else {
                panic!("pack/pack.json: stock card {name} is not an object")
            };
            let part = |key: &str| {
                parts.iter().find_map(|(k, v)| match (k.as_str(), v) {
                    (k, Val::Str(s)) if k == key => Some(s.clone()),
                    _ => None,
                })
            };
            (name, part("bbsa"), part("json"))
        })
        .collect();
    out.sort();
    out
}

/// FNV-1a over the pack's text: identifies the compiled-in rules.
fn fnv(h: &mut u64, bytes: &[u8]) {
    for b in bytes {
        *h ^= *b as u64;
        *h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = manifest
        .join("../..")
        .canonicalize()
        .expect("workspace root");
    let mut out = String::new();
    // The convention pack's published snapshot (`pack/pack.json`, copied by
    // `scripts/sync_pack.py`): the rules rbb bids with when it is given no
    // others. Its id is the rules number and a hash of the text.
    let pack = root.join("pack/pack.json");
    println!("cargo:rerun-if-changed={}", pack.display());
    let pack_text = std::fs::read_to_string(&pack)
        .unwrap_or_else(|e| panic!("{}: {e} (python3 scripts/sync_pack.py)", pack.display()));
    let mut pack_hash: u64 = 0xcbf2_9ce4_8422_2325;
    fnv(&mut pack_hash, pack_text.as_bytes());
    // `"rules_number": 21,` near the top, written by the sync script.
    let number = pack_text
        .split("\"rules_number\":")
        .nth(1)
        .and_then(|rest| rest.split(',').next())
        .and_then(|n| n.trim().parse::<u64>().ok())
        .unwrap_or_else(|| panic!("{}: no rules_number", pack.display()));
    writeln!(
        out,
        "/// The convention pack's snapshot rbb bids with by default: (name, text).\npub static PACK: (&str, &str) = (\"pack/pack.json\", include_str!({:?}));\n\n/// The pack's rules number.\npub const PACK_RULES_NUMBER: u64 = {number};\n\n/// Identifies the compiled-in pack: its rules number and a hash of its text.\npub const PACK_ID: &str = \"{number}-{pack_hash:016x}\";\n",
        pack.display().to_string()
    )
    .unwrap();
    // The stock cards the snapshot carries (the pack's `cards/`).
    let cards = stock_cards(&pack_text);
    out.push_str("/// The stock cards of the compiled-in pack: (name, .bbsa text).\n");
    out.push_str("pub static CARDS: &[(&str, &str)] = &[\n");
    for (name, bbsa, _) in &cards {
        if let Some(text) = bbsa {
            writeln!(out, "    ({name:?}, {text:?}),").unwrap();
        }
    }
    out.push_str("];\n\n");
    // Card JSON for the stock cards that have one: settings a .bbsa cannot
    // carry (Natural without Jacoby transfers, SAYC's 2S relay).
    out.push_str("/// Stock cards that also come as card JSON: (name, JSON text).\n");
    out.push_str("pub static CARD_JSON: &[(&str, &str)] = &[\n");
    for (name, _, json) in &cards {
        if let Some(text) = json {
            writeln!(out, "    ({name:?}, {text:?}),").unwrap();
        }
    }
    out.push_str("];\n\n");
    let dest = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("assets.rs");
    std::fs::write(dest, out).unwrap();
}
