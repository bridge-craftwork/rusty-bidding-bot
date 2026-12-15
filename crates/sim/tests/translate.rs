//! The translator against sim_script.py's own output on real `shown`
//! lines (fixtures/shown.json, written by sim_script.py's
//! `ShownTranslator` from the 2026-12-06 offline check's knowledge rows).

#[test]
fn shown_lines_translate_as_sim_script_does() {
    let text = include_str!("fixtures/shown.json");
    let cases: Vec<serde_json::Value> = serde_json::from_str(text).unwrap();
    assert!(cases.len() > 100);
    let mut bad = Vec::new();
    for c in &cases {
        let seat = "NESW".find(c["seat"].as_str().unwrap()).unwrap();
        let (expr, missing) = rbb_sim::script::translate_clause(seat, c["shown"].as_str().unwrap());
        let want_missing = c["missing"].as_array().unwrap().len();
        if expr != c["expr"].as_str().unwrap() || missing.len() != want_missing {
            bad.push(format!(
                "{}\n  want {} ({} fell back)\n  got  {expr} ({missing:?})",
                c["shown"], c["expr"], want_missing
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "{} of {} differ:\n{}",
        bad.len(),
        cases.len(),
        bad.join("\n")
    );
}
