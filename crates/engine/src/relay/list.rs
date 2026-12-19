//! An answer list: the answers to an ask as data (a scheme file of schema 2,
//! rule language 12; docs/CONTRACT.md "Answer lists").
//!
//! The file orders the answers and says what each shows. It names no call:
//! the first answer that fits a hand is its step, and a step is a call only
//! once the ask and the calls it steps over are known ([`call_of_step`]). So
//! one list serves 4NT, Minorwood and Kickback alike.

use std::sync::{Arc, OnceLock, RwLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::honours;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Doc {
    schema: u32,
    ask: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    queen_from_length: Option<u8>,
    #[serde(rename = "answer")]
    answers: Vec<AnswerDoc>,
}

/// What one answer shows; what it does not name it says nothing about.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnswerDoc {
    /// Keycard counts (the aces and the trump king; aces with no trump).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    keycards: Option<Vec<u8>>,
    /// The trump queen, or the length that stands for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    queen: Option<bool>,
    /// Control counts (ace 2, king 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    controls: Option<Vec<u8>>,
}

impl AnswerDoc {
    fn fits(&self, keycards: u8, queen: bool, controls: u8) -> bool {
        self.keycards.as_ref().is_none_or(|k| k.contains(&keycards))
            && self.queen.is_none_or(|q| q == queen)
            && self.controls.as_ref().is_none_or(|c| c.contains(&controls))
    }
}

/// An ordered list of answers.
#[derive(Debug, Clone, PartialEq)]
pub struct AnswerList {
    doc: Doc,
}

impl AnswerList {
    pub fn from_toml(text: &str, file: &str) -> Result<AnswerList, String> {
        let v: Value = toml::from_str(text).map_err(|e| format!("{file}: {e}"))?;
        AnswerList::from_json(v, file)
    }

    pub fn from_json(v: Value, file: &str) -> Result<AnswerList, String> {
        let doc: Doc = serde_json::from_value(v).map_err(|e| format!("{file}: {e}"))?;
        AnswerList::check(&doc).map_err(|e| format!("{file}: {e}"))?;
        Ok(AnswerList { doc })
    }

    fn check(doc: &Doc) -> Result<(), String> {
        if doc.schema != 2 {
            return Err(format!("schema {} is not an answer list (2)", doc.schema));
        }
        let word = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
        if !doc.ask.starts_with(|c: char| c.is_ascii_lowercase()) || !doc.ask.chars().all(word) {
            return Err(format!("ask `{}` is not [a-z][a-z0-9_]*", doc.ask));
        }
        // Every hand has an answer. The controls that go with a keycard count are
        // not worked out, so every pair is tried: a list in controls alone is
        // complete over 0 to 12, one that mixes the two needs a last answer that
        // takes what is left.
        for kc in 0..=5u8 {
            for queen in [false, true] {
                for controls in 0..=12u8 {
                    if !doc.answers.iter().any(|a| a.fits(kc, queen, controls)) {
                        return Err(format!(
                            "no answer for {kc} keycards {} the queen and {controls} controls",
                            if queen { "with" } else { "without" }
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    /// The word rules name the ask by.
    pub fn ask(&self) -> &str {
        &self.doc.ask
    }

    /// The step (from 1) of a hand with the honours `h` (`honours::card_bit`)
    /// when the pair holds `trumps` cards in `trump`; `trump` `None` counts aces.
    pub fn step(&self, h: u16, trump: Option<usize>, trumps: u8) -> u8 {
        let kc = honours::keycards(h, trump) as u8;
        let queen = trump.is_some_and(|t| {
            h & honours::card_bit(t, 2) != 0
                || self.doc.queen_from_length.is_some_and(|n| trumps >= n)
        });
        let controls = honours::controls(h) as u8;
        let i = self
            .doc
            .answers
            .iter()
            .position(|a| a.fits(kc, queen, controls))
            .expect("a checked list answers every hand");
        i as u8 + 1
    }
}

/// The bid (numbered level-major C D H S N from 0, 1C) that is step `step`
/// above the ask, the bids of `over` not counted; `None` past 7NT.
pub fn call_of_step(ask: i32, step: u8, over: &[i32]) -> Option<i32> {
    (ask + 1..35)
        .filter(|b| !over.contains(b))
        .nth(usize::from(step).checked_sub(1)?)
}

fn registry() -> &'static RwLock<Vec<Arc<AnswerList>>> {
    static R: OnceLock<RwLock<Vec<Arc<AnswerList>>>> = OnceLock::new();
    R.get_or_init(Default::default)
}

/// The list registered as `id`.
pub fn get(id: u16) -> Option<Arc<AnswerList>> {
    registry()
        .read()
        .expect("answer lists")
        .get(id as usize)
        .cloned()
}

/// Register a list for the process and return its id: that of an equal one
/// already registered, else a new one.
pub fn register(l: AnswerList) -> u16 {
    let mut r = registry().write().expect("answer lists");
    if let Some(i) = r.iter().position(|x| **x == l) {
        return i as u16;
    }
    r.push(Arc::new(l));
    (r.len() - 1) as u16
}

#[cfg(test)]
pub(crate) mod testing {
    /// 1430 keycard answers: 1 or 4, 0 or 3, 2 without the queen, 2 with it.
    pub const RKC_1430: &str = r#"
schema = 2
ask = "rkc_1430"
queen_from_length = 10
[[answer]]
keycards = [1, 4]
[[answer]]
keycards = [0, 3]
[[answer]]
keycards = [2, 5]
queen = false
[[answer]]
keycards = [2, 5]
queen = true
"#;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::honours::card_bit;

    /// Bids as the module numbers them: `4N` is 19.
    fn bid(s: &str) -> i32 {
        let b = s.as_bytes();
        i32::from(b[0] - b'1') * 5 + "CDHSN".find(b[1] as char).unwrap() as i32
    }

    #[test]
    fn steps_are_the_lists_order_and_calls_the_asks() {
        let l = AnswerList::from_toml(testing::RKC_1430, "t").unwrap();
        let ace = |s| card_bit(s, 0);
        let (one, none) = (ace(0), 0);
        let two = ace(0) | card_bit(3, 1);
        let two_q = two | card_bit(3, 2);
        let s = |h, n| l.step(h, Some(3), n);
        assert_eq!(
            (s(one, 8), s(none, 8), s(two, 8), s(two_q, 8)),
            (1, 2, 3, 4)
        );
        // Ten trumps between us stand for the queen.
        assert_eq!(s(two, 10), 4);
        // With no trump the king of spades is no keycard.
        assert_eq!(l.step(two, None, 0), 1);

        // The same steps from three asks.
        let calls = |ask: &str, over: &[i32]| -> Vec<i32> {
            (1..=4)
                .map(|n| call_of_step(bid(ask), n, over).unwrap())
                .collect()
        };
        let bids = |v: [&str; 4]| v.map(bid).to_vec();
        assert_eq!(calls("4N", &[]), bids(["5C", "5D", "5H", "5S"]));
        assert_eq!(calls("4C", &[]), bids(["4D", "4H", "4S", "4N"]));
        assert_eq!(calls("4D", &[]), bids(["4H", "4S", "4N", "5C"]));
        assert_eq!(calls("4S", &[]), bids(["4N", "5C", "5D", "5H"]));
        // Stepped over: 4H and 4NT keep another meaning.
        assert_eq!(
            calls("4C", &[bid("4H"), bid("4N")]),
            bids(["4D", "4S", "5C", "5D"])
        );
        assert_eq!(call_of_step(bid("7S"), 2, &[]), None);
    }

    #[test]
    fn a_list_is_checked() {
        let bad = |from: &str, to: &str| {
            let t = testing::RKC_1430.replace(from, to);
            assert_ne!(t, testing::RKC_1430);
            AnswerList::from_toml(&t, "t").unwrap_err()
        };
        assert!(bad("[0, 3]", "[3]").contains("no answer for 0 keycards"));
        assert!(bad("queen = true", "queen = false").contains("with the queen"));
        assert!(bad("rkc_1430", "RKC").contains("ask `RKC`"));
        assert!(bad("queen = true", "quean = true").contains("unknown field"));
        assert!(bad("schema = 2", "schema = 3").contains("schema 3"));
    }
}
