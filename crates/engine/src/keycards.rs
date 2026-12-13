//! The odds between the keycard counts an answer leaves, from a table of
//! counts (`keycard_table.rs`, embedded from the pack's dealer3 output, see
//! `scripts/keycard_table_from_pack.py`): of the deals with this combined
//! HCP and the asker holding `m` keycards, how many have partner holding
//! each count. A lookup and a sum, no sampling.

use crate::keycard_table::{KEYCARD_COUNTS, KEYCARD_FIT_COUNTS};

/// The share, in percent, of the deals with `lo..=hi` combined HCP (both
/// hands), the asker holding `m` keycards and partner a count in `among`
/// (the counts the answer and the deck leave), in which partner holds a
/// count in `want`. `None` when the table has no deal for it (the asker
/// holds more than two keycards, or the HCP is out of reach).
pub fn share(m: usize, lo: i32, hi: i32, want: &[usize], among: &[usize]) -> Option<i32> {
    share_in(&KEYCARD_COUNTS, m, lo, hi, want, among)
}

/// `share` over the deals where the pair holds an eight-card trump fit, which is where a
/// keycard ask is made (the pack's `keycards-fit.txt`, aggregates of the random solved
/// deals). The trump king and the length go together, so the higher count is likelier than in
/// the unconditional table: at 27 combined HCP "1 or 4" is four 52% there and 75% here.
pub fn share_fit(m: usize, lo: i32, hi: i32, want: &[usize], among: &[usize]) -> Option<i32> {
    share_in(&KEYCARD_FIT_COUNTS, m, lo, hi, want, among)
}

fn share_in(
    table: &[[[u32; 6]; 41]; 3],
    m: usize,
    lo: i32,
    hi: i32,
    want: &[usize],
    among: &[usize],
) -> Option<i32> {
    let rows = table.get(m)?;
    let (lo, hi) = (lo.clamp(0, 40) as usize, hi.clamp(0, 40) as usize);
    let (mut yes, mut all) = (0u64, 0u64);
    for row in rows.iter().take(hi + 1).skip(lo) {
        for &k in among {
            all += row[k] as u64;
        }
        for &k in want {
            yes += row[k] as u64;
        }
    }
    (all > 0).then(|| ((yes * 100 + all / 2) / all) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_keycards_need_strength() {
        // South holds one: partner's "1 or 4" is four rarely at 22 combined
        // and nearly always from 29 (Rick's table, 2026-12-12).
        assert!(share(1, 22, 22, &[4], &[1, 4]).unwrap() <= 1);
        let at27 = share(1, 27, 27, &[4], &[1, 4]).unwrap();
        assert!((48..=56).contains(&at27), "{at27}");
        assert!(share(1, 29, 29, &[4], &[1, 4]).unwrap() >= 95);
        assert_eq!(share(1, 30, 40, &[4], &[1, 4]), Some(100));
        // "0 or 3": three at 21 combined is 58%, at 25 99%.
        let at21 = share(1, 21, 21, &[3], &[0, 3]).unwrap();
        assert!((54..=62).contains(&at21), "{at21}");
        assert!(share(1, 25, 25, &[3], &[0, 3]).unwrap() >= 99);
        // The asker holds three: not tabulated.
        assert_eq!(share(3, 20, 30, &[1], &[1]), None);
    }

    /// With an eight-card fit the higher count is likelier at the same strength (aggregates of
    /// the 10M random solved deals): "1 or 4" is four 52% at 27 combined HCP without one, 75%
    /// with it.
    #[test]
    fn a_fit_raises_the_higher_count() {
        let at27 = share_fit(1, 27, 27, &[4], &[1, 4]).unwrap();
        assert!((72..=78).contains(&at27), "{at27}");
        assert!(share_fit(1, 22, 22, &[4], &[1, 4]).unwrap() <= 2);
        assert!(share_fit(1, 29, 29, &[4], &[1, 4]).unwrap() >= 98);
        assert!(
            share_fit(1, 25, 25, &[4], &[1, 4]).unwrap() > share(1, 25, 25, &[4], &[1, 4]).unwrap()
        );
    }

    /// The embedded table is the pack's output: when a pack checkout is at
    /// $RBB_PACK_DIR or ../bridge-common-conventions, every count matches.
    #[test]
    fn table_matches_the_pack() {
        let dir = std::env::var("RBB_PACK_DIR")
            .unwrap_or_else(|_| "../../../bridge-common-conventions".into());
        let base = std::path::Path::new(&dir).join("rules/slam/keycard-odds");
        if !base.exists() {
            eprintln!("no pack at {dir}: not checked");
            return;
        }
        for (m, table) in KEYCARD_COUNTS.iter().enumerate() {
            let text = std::fs::read_to_string(base.join(format!("keycards-{m}.txt"))).unwrap();
            for line in text.lines() {
                let p: Vec<&str> = line.split_whitespace().collect();
                if p.len() == 10 && p[0].chars().all(|c| c.is_ascii_digit()) {
                    let h: usize = p[0].parse().unwrap();
                    let row: Vec<u32> = p[2..8].iter().map(|x| x.parse().unwrap()).collect();
                    assert_eq!(table[h].to_vec(), row, "m={m} hcp={h}");
                }
            }
        }
    }

    /// The fit table equals the pack's `keycards-fit.txt` (m, hcp, k, deals).
    #[test]
    fn fit_table_matches_the_pack() {
        let dir = std::env::var("RBB_PACK_DIR")
            .unwrap_or_else(|_| "../../../bridge-common-conventions".into());
        let path = std::path::Path::new(&dir).join("rules/slam/keycard-odds/keycards-fit.txt");
        let Ok(text) = std::fs::read_to_string(&path) else {
            eprintln!("no {path:?}: not checked");
            return;
        };
        let mut seen = 0;
        for line in text
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        {
            let v: Vec<u32> = line
                .split_whitespace()
                .map(|x| x.parse().unwrap())
                .collect();
            assert_eq!(
                KEYCARD_FIT_COUNTS[v[0] as usize][v[1] as usize][v[2] as usize], v[3],
                "{line}"
            );
            seen += 1;
        }
        assert!(seen > 100, "{seen} cells");
    }
}
