//! `rbb sim --their-explanations calls`: an opponent's text replaces our
//! reading of the call it explains, and only that call; the default
//! (`off`) leaves the sample on our reading.

use std::io::Write;
use std::process::{Command, Stdio};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn sim(mode: &str) -> serde_json::Value {
    // East passes (no text), then doubles with BEN's "3+ spades, 12-16
    // HCP": our reading of the pass caps East at 11, which the text
    // contradicts.
    let line = r#"{"hand":"AQ5.KJ32.Q984.K3","auction":"P 1H P 2H X","dealer":"E","vul":"None","meanings":["","","","","takeout -- 3+!S; 12-16 HCP"],"candidates":["Pass"],"deals":2}"#;
    let mut child = Command::new(env!("CARGO_BIN_EXE_rbb"))
        .args([
            "sim",
            "--batch",
            "-c",
            "cards/bbsa/21GF-GIB.bbsa",
            "--referee",
            "dd",
            "--their-explanations",
            mode,
            // one thread: dealer3's own threads overflow their stacks in
            // a debug build
            "--threads",
            "1",
        ])
        .current_dir(ROOT)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(line.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    serde_json::from_slice(&out.stdout).unwrap()
}

fn east(v: &serde_json::Value) -> Vec<String> {
    v["conditions"][1]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn calls_mode_replaces_the_explained_call_only() {
    let off = sim("off");
    assert!(off["heard"].get("theirs").is_none());
    assert!(east(&off).contains(&"hcp(east) <= 11".to_string()));

    let calls = sim("calls");
    let heard = &calls["heard"];
    assert_eq!(heard["theirs"], serde_json::json!(["E"]));
    let e = east(&calls);
    // The text stands: 12-16 HCP and three spades.
    assert!(e.contains(&"hcp(east) >= 12".to_string()), "{e:?}");
    assert!(e.contains(&"spades(east) >= 3".to_string()), "{e:?}");
    // Our reading of the double (its denials) is gone, and of the pass
    // only what the text leaves standing; what it contradicts is listed.
    assert!(!e.contains(&"hcp(east) <= 11".to_string()), "{e:?}");
    let dropped = heard["dropped"].as_array().unwrap();
    assert!(!dropped.is_empty());
    assert!(dropped
        .iter()
        .all(|d| d.as_str().unwrap().starts_with("0:")));

    // `all` keeps nothing of the pass.
    let all = sim("all");
    assert!(all["heard"].get("dropped").is_none());
    assert_ne!(east(&all), e);
}
