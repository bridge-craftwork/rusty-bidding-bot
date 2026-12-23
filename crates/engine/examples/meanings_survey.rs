//! Reads announced-meaning texts from stdin (one per line) and prints, per
//! line, `<summary>` of what `meanings::parse` reads (empty when nothing).
//! Used by probes/tools/brill_meanings_survey.py for the read-rate counts.

use std::io::BufRead;

fn main() {
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let p = rbb_engine::meanings::parse(&line, None);
        println!("{}", p.summary());
    }
}
