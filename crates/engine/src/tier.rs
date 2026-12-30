//! The side's tier at a position (docs/RULE-TIERS.md section 3.1, phase 0):
//! each tier primitive's answer for the hand, and `aim`, the highest tier
//! whose primitive says yes. Trace only: no rule can read `aim`.

use serde::Serialize;

/// One primitive's answer, with the strain it was given in.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct TierAnswer {
    pub answer: &'static str,
    /// The strain it holds in (best first); absent where the question
    /// does not arise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strain: Option<&'static str>,
}

/// The tiers at one position for one hand (`Engine::tier_trace`).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct TierTrace {
    /// `slam | game | mid | low | unknown`: slam where `we.worth_*` says
    /// yes, ask or try (partner having bid); else game where `we.game is bid`; else mid where
    /// it is `try`; else low where `we.compete` says act or double; else
    /// unknown.
    pub aim: &'static str,
    /// `we.compete`: act / stop / double / defer; absent where it does
    /// not arise (their last bid is not a suit bid of theirs).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compete: Option<TierAnswer>,
    /// `we.game(x) is bid | try | stop`, over notrump and every suit that
    /// can still be a fit.
    pub game: TierAnswer,
    /// `we.worth_yes | worth_ask | worth_try (6, x, 0)`: `yes`, `ask`,
    /// `try` or `no`.
    pub slam: TierAnswer,
    /// Partner has made a call other than pass; without one `aim` ignores
    /// `game` and `slam` (they read his shown strength).
    pub partner_bid: bool,
    /// `pass_forcing`: a pass here is forcing.
    pub pass_forcing: bool,
}

impl TierTrace {
    /// One line for the text trace.
    pub fn text(&self) -> String {
        let a = |t: &TierAnswer| match t.strain {
            Some(s) => format!("{} ({s})", t.answer),
            None => t.answer.to_string(),
        };
        format!(
            "aim {}: compete {}, game {}, slam {}{}",
            self.aim,
            self.compete.as_ref().map_or("n/a".into(), a),
            a(&self.game),
            a(&self.slam),
            if self.pass_forcing {
                ", pass forcing"
            } else {
                ""
            }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_and_json_shape() {
        let t = TierTrace {
            aim: "slam",
            compete: None,
            game: TierAnswer {
                answer: "bid",
                strain: Some("N"),
            },
            slam: TierAnswer {
                answer: "try",
                strain: Some("S"),
            },
            partner_bid: true,
            pass_forcing: false,
        };
        assert_eq!(
            t.text(),
            "aim slam: compete n/a, game bid (N), slam try (S)"
        );
        let v = serde_json::to_value(&t).unwrap();
        assert!(v.get("compete").is_none());
        assert_eq!(v["slam"]["strain"], "S");
    }
}
