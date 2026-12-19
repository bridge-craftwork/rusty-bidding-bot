//! Stock cards come from the rules in use first, the built-in copy second:
//! a snapshot's `stock_cards` (the pack's `cards/`), a pack checkout's
//! `cards/` folder, and the fallback for a snapshot that has none.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
/// 16 HCP, balanced: opens 1NT on 15-17, not on 12-14.
const HAND: &str = "AK52.KJ7.Q94.K83";

fn rbb(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_rbb"))
        .args(args)
        .current_dir(ROOT)
        .output()
        .unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("rbb-stock-cards-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The first call `rbb call` makes with `card` under `rules`.
fn first_call(card: &str, rules: &Path) -> String {
    let (ok, out, err) = rbb(&[
        "call",
        HAND,
        "-a",
        "",
        "-d",
        "N",
        "-c",
        card,
        "--rules",
        rules.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    out.split(':').next().unwrap().trim().to_string()
}

fn builtin_pack() -> Value {
    serde_json::from_str(&std::fs::read_to_string(Path::new(ROOT).join("pack/pack.json")).unwrap())
        .unwrap()
}

fn edited(bbsa: &str) -> String {
    bbsa.replace("1NT opening range 15-17 = 1", "1NT opening range 15-17 = 0")
        .replace("1NT opening range 12-14 = 0", "1NT opening range 12-14 = 1")
}

#[test]
fn a_snapshots_stock_card_is_played_ahead_of_the_built_in_one() {
    let dir = temp("snapshot");
    let mut pack = builtin_pack();
    let file = dir.join("pack.json");
    std::fs::write(&file, pack.to_string()).unwrap();
    assert_eq!(first_call("21GF-DEFAULT", &file), "1NT");

    let bbsa = pack["stock_cards"]["21GF-DEFAULT"]["bbsa"]
        .as_str()
        .unwrap();
    let new = edited(bbsa);
    assert_ne!(new, bbsa);
    pack["stock_cards"]["21GF-DEFAULT"]["bbsa"] = json!(new);
    pack["stock_cards"]["Pack-Only"] = json!({"bbsa": new});
    std::fs::write(&file, pack.to_string()).unwrap();
    assert_ne!(first_call("21GF-DEFAULT", &file), "1NT");
    // A card only the pack has, by name.
    assert_ne!(first_call("Pack-Only", &file), "1NT");

    // A snapshot without cards (an older one) falls back on the built-in
    // cards; a name nobody has is an error that lists the stock names.
    pack.as_object_mut().unwrap().remove("stock_cards");
    std::fs::write(&file, pack.to_string()).unwrap();
    assert_eq!(first_call("21GF-DEFAULT", &file), "1NT");
    let (ok, _, err) = rbb(&[
        "call",
        HAND,
        "-c",
        "Pack-Only",
        "--rules",
        file.to_str().unwrap(),
    ]);
    assert!(!ok);
    assert!(err.contains("no stock card of that name"), "{err}");
    assert!(err.contains("21GF-DEFAULT"), "{err}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Against a checkout of the pack (`RBB_PACK_DIR`; skipped without one): the
/// cards come from its `cards/` folder.
#[test]
fn a_pack_checkouts_cards_folder_is_its_stock_cards() {
    let Some(pack) = std::env::var_os("RBB_PACK_DIR").map(PathBuf::from) else {
        return;
    };
    if !pack.join("cards/bbsa").is_dir() {
        return; // a checkout from before the cards moved
    }
    assert_eq!(first_call("21GF-DEFAULT", &pack), "1NT");
    let (ok, out, err) = rbb(&[
        "call",
        HAND,
        "-a",
        "",
        "-c",
        "SAYC",
        "--rules",
        pack.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    assert!(!out.is_empty());
}
