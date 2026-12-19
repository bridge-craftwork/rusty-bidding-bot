//! The stock convention cards a rule set brings.
//!
//! The pack (bridge-common-conventions) holds the stock cards in `cards/`
//! (`bbsa/NAME.bbsa`, and `json/NAME.json` where a card has one) and
//! publishes them in its snapshot as `stock_cards`:
//! `{name: {"bbsa": text, "json": text?}}`. A rule set loaded from a
//! snapshot or from a checkout of the pack carries them (`RuleSet::stock_cards`);
//! a host asked for a stock card looks there first and falls back on the
//! cards built into the binary (`rbb_assets`) for a name the pack lacks, or
//! when it has no cards (an older snapshot, a plain rules directory).

use std::collections::BTreeMap;
use std::path::Path;

/// One stock card: its `.bbsa` text, which lists it, and its card JSON,
/// which says more than the `.bbsa` can and is what is played where it exists.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StockCard {
    pub bbsa: Option<String>,
    pub json: Option<String>,
}

/// A rule set's stock cards, by name (sorted).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StockCards(BTreeMap<String, StockCard>);

impl StockCards {
    /// The cards of a pack snapshot's `stock_cards`; none when the key is
    /// absent (an older snapshot). A malformed entry is an error.
    pub fn from_snapshot(doc: &serde_json::Value) -> Result<StockCards, String> {
        let Some(v) = doc.get("stock_cards").filter(|v| !v.is_null()) else {
            return Ok(StockCards::default());
        };
        let obj = v
            .as_object()
            .ok_or("stock_cards: expected an object of cards")?;
        let mut cards = BTreeMap::new();
        for (name, c) in obj {
            let text = |key: &str| match c.get(key) {
                None | Some(serde_json::Value::Null) => Ok(None),
                Some(serde_json::Value::String(s)) => Ok(Some(s.clone())),
                Some(_) => Err(format!("stock_cards.{name}.{key}: expected text")),
            };
            let card = StockCard {
                bbsa: text("bbsa")?,
                json: text("json")?,
            };
            if card.bbsa.is_none() && card.json.is_none() {
                return Err(format!("stock_cards.{name}: neither bbsa nor json"));
            }
            cards.insert(name.clone(), card);
        }
        Ok(StockCards(cards))
    }

    /// The cards in a pack checkout's `cards/` folder (`bbsa/*.bbsa`,
    /// `json/*.json`); none when it has none.
    pub fn from_dir(dir: &Path) -> Result<StockCards, String> {
        let mut cards: BTreeMap<String, StockCard> = BTreeMap::new();
        for (sub, ext) in [("bbsa", "bbsa"), ("json", "json")] {
            let Ok(entries) = std::fs::read_dir(dir.join("cards").join(sub)) else {
                continue;
            };
            for e in entries.flatten() {
                let p = e.path();
                if p.extension().is_none_or(|x| x != ext) {
                    continue;
                }
                let Some(name) = p.file_stem().map(|s| s.to_string_lossy().into_owned()) else {
                    continue;
                };
                let text =
                    std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
                let card = cards.entry(name).or_default();
                if ext == "bbsa" {
                    card.bbsa = Some(text);
                } else {
                    card.json = Some(text);
                }
            }
        }
        Ok(StockCards(cards))
    }

    /// Cards from (name, `.bbsa` or JSON text) pairs, as `from_dir` reads them.
    pub fn from_texts(
        bbsa: impl IntoIterator<Item = (String, String)>,
        json: impl IntoIterator<Item = (String, String)>,
    ) -> StockCards {
        let mut cards: BTreeMap<String, StockCard> = BTreeMap::new();
        for (n, t) in bbsa {
            cards.entry(n).or_default().bbsa = Some(t);
        }
        for (n, t) in json {
            cards.entry(n).or_default().json = Some(t);
        }
        StockCards(cards)
    }

    pub fn get(&self, name: &str) -> Option<&StockCard> {
        self.0.get(name)
    }

    /// The names, sorted.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_a_snapshots_cards_and_none_from_an_older_one() {
        let doc = json!({"stock_cards": {
            "A": {"bbsa": "System type = 1\n"},
            "B": {"bbsa": "x = 1\n", "json": "{}"},
        }});
        let cards = StockCards::from_snapshot(&doc).unwrap();
        assert_eq!(cards.names().collect::<Vec<_>>(), ["A", "B"]);
        assert_eq!(cards.get("B").unwrap().json.as_deref(), Some("{}"));
        assert!(cards.get("A").unwrap().json.is_none());
        assert!(StockCards::from_snapshot(&json!({"pack": {}}))
            .unwrap()
            .is_empty());
    }

    #[test]
    fn reads_a_checkouts_cards_folder() {
        let dir = std::env::temp_dir().join(format!("rbb-stock-dir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("cards/bbsa")).unwrap();
        std::fs::create_dir_all(dir.join("cards/json")).unwrap();
        std::fs::write(dir.join("cards/bbsa/A.bbsa"), "System type = 1\n").unwrap();
        std::fs::write(dir.join("cards/bbsa/B.bbsa"), "x = 1\n").unwrap();
        std::fs::write(dir.join("cards/json/B.json"), "{}").unwrap();
        std::fs::write(dir.join("cards/README.md"), "not a card").unwrap();
        let cards = StockCards::from_dir(&dir).unwrap();
        assert_eq!(cards.names().collect::<Vec<_>>(), ["A", "B"]);
        assert_eq!(cards.get("B").unwrap().json.as_deref(), Some("{}"));
        assert_eq!(
            cards.get("A").unwrap().bbsa.as_deref(),
            Some("System type = 1\n")
        );
        // No cards/ folder: none.
        assert!(StockCards::from_dir(&dir.join("nowhere"))
            .unwrap()
            .is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn refuses_a_malformed_entry() {
        assert!(StockCards::from_snapshot(&json!({"stock_cards": []})).is_err());
        assert!(StockCards::from_snapshot(&json!({"stock_cards": {"A": {}}})).is_err());
        assert!(StockCards::from_snapshot(&json!({"stock_cards": {"A": {"bbsa": 1}}})).is_err());
    }
}
