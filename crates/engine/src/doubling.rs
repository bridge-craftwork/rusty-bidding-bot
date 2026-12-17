//! The chance the opponents double a failing contract (docs/TOOLS.md 2.2): the yardstick's
//! fitted logistic models (`probes/doubling-p-model.json`, compiled in), profile `default`, the
//! mean of the BBA and Brill models, clamped as the yardstick clamps it
//! (`rbb_compare::errors`). The menu reads it to score a failing slam doubled with chance p
//! (`tuning.slam.worth = menu`, Rick 2026-12-16).
//!
//! The yardstick reads the whole auction and the deal. At a decision the auction is not over,
//! so the auction features are those of an uncontested slam (the opponents silent; the
//! selections' slam auctions mostly are), and the defenders' holdings come from the layout
//! when the counter dealt one, else they sit at the model's means (their term is zero).

use std::collections::HashMap;
use std::sync::OnceLock;

const MODEL_JSON: &str = include_str!("../../../probes/doubling-p-model.json");

/// The clamp of `rbb_compare::errors` (`LO`, `HI`).
const LO: f64 = 0.01;
const HI: f64 = 0.97;

/// The default profile: the mean of these models.
const DEFAULT: [&str; 2] = ["brill", "bba"];

struct Logit {
    names: Vec<String>,
    mu: HashMap<String, f64>,
    sd: HashMap<String, f64>,
    w: Vec<f64>,
}

fn models() -> &'static Vec<Logit> {
    static M: OnceLock<Vec<Logit>> = OnceLock::new();
    M.get_or_init(|| {
        let v: serde_json::Value = serde_json::from_str(MODEL_JSON).expect("doubling-p-model.json");
        DEFAULT
            .iter()
            .map(|n| {
                let m = &v["models"][n];
                let map = |k: &str| -> HashMap<String, f64> {
                    m[k].as_object()
                        .expect("mu/sd")
                        .iter()
                        .map(|(k, x)| (k.clone(), x.as_f64().unwrap_or(0.0)))
                        .collect()
                };
                Logit {
                    names: m["names"]
                        .as_array()
                        .expect("names")
                        .iter()
                        .map(|x| x.as_str().unwrap_or("").to_string())
                        .collect(),
                    mu: map("mu"),
                    sd: map("sd"),
                    w: m["w"]
                        .as_array()
                        .expect("w")
                        .iter()
                        .map(|x| x.as_f64().unwrap_or(0.0))
                        .collect(),
                }
            })
            .collect()
    })
}

/// The defenders' holdings the model reads, from declarer's seat: trumps and trump honours
/// (A, K, Q) of the hand behind him (his left) and in front (his right), and their HCP.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Defenders {
    pub t_behind: i32,
    pub h_behind: i32,
    pub t_front: i32,
    pub h_front: i32,
    pub hcp_behind: i32,
    pub hcp_front: i32,
}

/// The chance a failing `level` (in notrump when `nt`) going down `ut` is doubled, the
/// auction uncontested, by the default profile. `def`: the defenders' holdings, or `None` for
/// the model's means.
pub fn p(
    level: i32,
    nt: bool,
    ut: i32,
    decl_vul: bool,
    def_vul: bool,
    def: Option<&Defenders>,
) -> f64 {
    let b = |x: bool| if x { 1.0 } else { 0.0 };
    let ut = f64::from(ut.clamp(1, 4));
    let game = if nt { level >= 3 } else { level >= 4 };
    let mut f: HashMap<&str, f64> = HashMap::new();
    f.insert("ut", ut);
    f.insert("ut1", b(ut == 1.0));
    f.insert("level", f64::from(level));
    f.insert("nt", b(nt));
    f.insert("game", b(game || level >= 5));
    f.insert("slam", b(level >= 6));
    f.insert("decl_vul", b(decl_vul));
    f.insert("def_vul", b(def_vul));
    for k in [
        "def_opened",
        "def_x",
        "def_bids",
        "def_shown",
        "at_competitive",
        "at_pushed",
        "at_balancing",
        "at_sacrifice",
        "at_penalty",
        "at_doubled only",
        "ut_x_sac",
        "sac_x_vul",
        "pen1nt",
    ] {
        f.insert(k, 0.0);
    }
    f.insert("ut_x_unc", ut);
    f.insert("ut_x_vul", ut * b(decl_vul));
    f.insert("lvl1", b(level == 1));
    if let Some(d) = def {
        f.insert("t_behind", f64::from(d.t_behind));
        f.insert("h_behind", f64::from(d.h_behind));
        f.insert("t_front", f64::from(d.t_front));
        f.insert("h_front", f64::from(d.h_front));
        f.insert("t_max", f64::from(d.t_behind.max(d.t_front)));
        f.insert("hcp_max", f64::from(d.hcp_behind.max(d.hcp_front)));
        f.insert("hcp_behind", f64::from(d.hcp_behind));
    }
    let ms = models();
    let sum: f64 = ms
        .iter()
        .map(|m| {
            let mut z = m.w[0];
            for (i, k) in m.names.iter().enumerate() {
                let mu = m.mu.get(k).copied().unwrap_or(0.0);
                // A feature not given (the defenders' without a layout) sits at its mean.
                let v = f.get(k.as_str()).copied().unwrap_or(mu);
                let sd = m.sd.get(k).copied().unwrap_or(1.0);
                if sd > 0.0 {
                    z += m.w[i + 1] * (v - mu) / sd;
                }
            }
            (1.0 / (1.0 + (-z.clamp(-30.0, 30.0)).exp())).clamp(LO, HI)
        })
        .sum();
    sum / ms.len() as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slams_are_doubled_more_as_they_go_further_down() {
        let one = p(6, false, 1, false, false, None);
        let three = p(6, false, 3, false, false, None);
        assert!(one > LO && one < HI, "{one}");
        assert!(three > one, "{one} {three}");
        // Trumps behind declarer invite the double.
        let stack = Defenders {
            t_behind: 4,
            h_behind: 2,
            hcp_behind: 12,
            ..Defenders::default()
        };
        let thin = Defenders {
            t_behind: 0,
            hcp_behind: 3,
            ..Defenders::default()
        };
        assert!(
            p(6, false, 1, false, false, Some(&stack)) > p(6, false, 1, false, false, Some(&thin))
        );
    }
}
