//! `rbb card check` names the card's conflicts: two conventions played for
//! the same part of a function (`conflict: <function.part>: ...`).

use std::path::PathBuf;
use std::process::Command;

/// A pack checkout that declares `implements` for Mathe and Suction
/// (bottom-review since 24f17fd): `RBB_PACK_DIR`, else the sibling
/// `../bridge-common-conventions`. The compiled-in snapshot predates the
/// declaration, so the test is skipped where no checkout is at hand.
fn pack() -> Option<PathBuf> {
    let dir = std::env::var_os("RBB_PACK_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../bridge-common-conventions")
        });
    dir.join("conventions/competitive_bidding/mathe/convention.toml")
        .exists()
        .then_some(dir)
}

#[test]
fn check_prints_a_card_that_plays_two_defences_to_a_strong_club() {
    let Some(pack) = pack() else {
        eprintln!("skipped: no pack checkout (set RBB_PACK_DIR)");
        return;
    };
    let mathe =
        std::fs::read_to_string(pack.join("conventions/competitive_bidding/mathe/convention.toml"))
            .unwrap();
    if !mathe.contains("defence_to_strong_openings.strong_1c") {
        eprintln!("skipped: this pack does not declare implements for Mathe");
        return;
    }
    let dir = std::env::temp_dir().join(format!("rbb-card-check-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let card = dir.join("both.json");
    std::fs::write(
        &card,
        r#"{"schema_version":"3.0","conventions":{"competitive_bidding/mathe":{"play":true},"competitive_bidding/suction":{"play":true}}}"#,
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_rbb"))
        .args([
            "card",
            "check",
            card.to_str().unwrap(),
            "--rules",
            pack.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    let (stdout, stderr) = (
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    assert!(out.status.success(), "{stdout}{stderr}");
    assert!(
        stderr.contains("conflict: defence_to_strong_openings.strong_1c: the card plays competitive_bidding/mathe and competitive_bidding/suction"),
        "{stderr}"
    );
}
