//! The robot explanation standard over a real run: 500 boards bid by
//! `rbb bid-pbn --audience standard`, every line read with a parser of the
//! draft's grammar (docs/drafts/explanation-standard-plan.md, D13.3), and
//! the PBN notes in the form of Thorvald's example file.

use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;

#[path = "../../engine/tests/common/standard_grammar.rs"]
mod grammar;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rbb-standard-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn rbb(args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_rbb"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "rbb {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// Deals from a dealer script: its PBN `[Deal]` tags.
fn deal(dir: &std::path::Path, name: &str, script: &str, seed: &str) -> Vec<String> {
    let path = dir.join(name);
    std::fs::write(&path, script).unwrap();
    rbb(&["deal", "run", path.to_str().unwrap(), "--seed", seed])
        .lines()
        .filter(|l| l.starts_with("[Deal "))
        .map(str::to_string)
        .collect()
}

/// A PBN file of `deals`, boards numbered from 1, dealers rotating.
fn pbn(deals: &[String]) -> String {
    let vul = ["None", "NS", "EW", "All"];
    let dealer = ["N", "E", "S", "W"];
    let mut out = String::from("% PBN 2.1\n");
    for (i, d) in deals.iter().enumerate() {
        out.push_str(&format!(
            "[Event \"standard\"]\n[Board \"{}\"]\n[Dealer \"{}\"]\n[Vulnerable \"{}\"]\n{d}\n\n",
            i + 1,
            dealer[i % 4],
            vul[(i / 4) % 4],
        ));
    }
    out
}

#[test]
fn every_line_of_a_500_board_run_reads_with_the_drafts_grammar() {
    let dir = scratch("run");
    let mut deals = deal(
        &dir,
        "any.dlr",
        "dealer north\nvulnerable none\nproduce 200\n",
        "11",
    );
    deals.extend(deal(
        &dir,
        "nt.dlr",
        "dealer north\nvulnerable none\n\
         condition hcp(north) >= 15 && hcp(north) <= 17 && shape(north, any 4333 + any 4432 + any 5332)\n\
         produce 150\n",
        "12",
    ));
    deals.extend(deal(
        &dir,
        "strong.dlr",
        "dealer north\nvulnerable none\n\
         condition hcp(north) + hcp(south) >= 24\n\
         produce 150\n",
        "13",
    ));
    assert_eq!(deals.len(), 500);
    let input = dir.join("in.pbn");
    std::fs::write(&input, pbn(&deals)).unwrap();
    let out = rbb(&[
        "bid-pbn",
        "-i",
        input.to_str().unwrap(),
        "-o",
        "-",
        "--ns-card",
        "21GF-DEFAULT",
        "--ew-card",
        "21GF-GIB",
        "--audience",
        "standard",
        "--json",
    ]);
    let mut lines = 0;
    let mut longest: Vec<(usize, String)> = Vec::new();
    for board in out.lines().filter(|l| l.starts_with('{')) {
        let v: Value = serde_json::from_str(board).unwrap();
        for c in v["calls"].as_array().unwrap() {
            let line = c["announcement"].as_str().unwrap();
            grammar::check_ours(line)
                .unwrap_or_else(|e| panic!("board {}: {line:?}: {e}", v["board"]));
            // The structured form says the same.
            assert_eq!(c["standard"]["line"], line);
            lines += 1;
            longest.push((line.len(), line.to_string()));
        }
    }
    assert!(lines > 1500, "only {lines} lines");
    longest.sort_by(|a, b| b.cmp(a));
    longest.dedup();
    eprintln!("{lines} lines; the longest:");
    for (n, l) in longest.iter().take(5) {
        eprintln!("  {n}: {l}");
    }
}

#[test]
fn pbn_notes_are_infos_or_alert_lines_for_every_call() {
    let dir = scratch("notes");
    let deals = deal(
        &dir,
        "nt.dlr",
        "dealer north\nvulnerable none\n\
         condition hcp(north) >= 15 && hcp(north) <= 17 && hcp(south) >= 8 && shape(north, any 4333 + any 4432 + any 5332)\n\
         produce 6\n",
        "5",
    );
    let input = dir.join("in.pbn");
    std::fs::write(&input, pbn(&deals)).unwrap();
    let out = rbb(&[
        "bid-pbn",
        "-i",
        input.to_str().unwrap(),
        "-o",
        "-",
        "--ns-card",
        "21GF-DEFAULT",
        "--audience",
        "standard",
        "--all-meanings",
    ]);
    let notes: Vec<&str> = out.lines().filter(|l| l.starts_with("[Note ")).collect();
    assert!(!notes.is_empty());
    let (mut infos, mut alerts) = (0, 0);
    for n in &notes {
        let body = n
            .trim_start_matches("[Note \"")
            .trim_end_matches("\"]")
            .split_once(':')
            .unwrap()
            .1;
        let line = if let Some(l) = body.strip_prefix("Infos. ") {
            infos += 1;
            l
        } else if let Some(l) = body.strip_prefix("Alert. ") {
            alerts += 1;
            l
        } else {
            panic!("note without Infos. or Alert.: {n}");
        };
        grammar::check_ours(line).unwrap_or_else(|e| panic!("{n}: {e}"));
    }
    assert!(infos > 0 && alerts > 0, "{infos} infos, {alerts} alerts");
}
