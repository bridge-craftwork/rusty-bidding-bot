//! Selects the active convention modules from a card and interprets them:
//! chooses a call for a hand, and infers what earlier calls showed.
//!
//! See docs/LANGUAGE.md for the model: calls are interpreted one at a time
//! into knowledge about each hand and state for each side; a call is chosen
//! by ranking the candidate rules (priority, descriptiveness, prefer, file
//! order) among those the hand satisfies.

pub mod alerting;
pub mod cases;
pub mod compete;
mod contract;
pub mod doubling;
mod engine;
mod eval;
pub mod explain;
mod facts;
pub mod grey;
mod honours;
mod joint;
mod keycard_table;
mod keycards;
mod knowledge;
mod lru;
mod macros;
pub mod meanings;
pub mod menu;
pub mod model;
pub mod place;
mod position;
pub mod relay;
mod review;
mod review_grey;
mod sample;
pub mod slam;
mod slam_table;
pub mod stock;
mod system;
pub mod tier;
pub mod tricks;
pub mod tuning;

use std::path::Path;

/// How many threads a parallel job of ours may use: `RBB_CPUS` when set,
/// otherwise every core but two, so the machine stays usable for other
/// work while a comparison or test run is going (Rick, 2026-10-05).
pub fn cpu_budget() -> usize {
    std::env::var("RBB_CPUS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map_or(1, |n| n.get())
                .saturating_sub(2)
        })
        .max(1)
}

pub use alerting::{AlertTable, Regulator};
pub use engine::{
    check_sets, heard_condition, CandidateTrace, Choice, CompeteListing, CompeteTrace, DealAuction,
    DealCall, Decision, Engine, Heard, HeardRead, Interpretation, OnNoRule, RuleListing,
    RuleOption, RuleRejection, Step, StopReason, Table, TableAuction, TableStop, SET_KEYS,
};
pub use engine::{oracle, set_oracle};
pub use explain::Audience;
pub use facts::{Facts, Valuation};
pub use knowledge::{Range, SeatKnowledge, ShownKind, ShownSrc, Tri};
pub use position::{side, Ask, Forcing, Position, SideState};
pub use review::{
    heard_text, is_slam_try, knowledge_full, knowledge_parts, review_text, side_text,
    strain_symbol, FitView, Flags, Narrowed, OwnView, Part, ReviewRow, Role,
};
pub use review_grey::{GreyTriple, RowGrey};
pub use tier::{TierAnswer, TierTrace};

/// The playing suit of a strain (`None` for notrump).
pub fn suit_of(strain: bridge_types::Strain) -> Option<bridge_types::Suit> {
    use bridge_types::{Strain, Suit};
    match strain {
        Strain::Clubs => Some(Suit::Clubs),
        Strain::Diamonds => Some(Suit::Diamonds),
        Strain::Hearts => Some(Suit::Hearts),
        Strain::Spades => Some(Suit::Spades),
        Strain::NoTrump => None,
    }
}
pub use contract::{
    check_manifest, read_manifest, snapshot_manifest, splice_terms, LANGUAGE_VERSION,
    OLDEST_LANGUAGE_VERSION, TERMS_BEGIN, TERMS_END,
};
pub use eval::{check_openings, check_terms, check_terms_for, terms_reference, Term};
pub use system::{check_card_refs, RuleRef, System};

pub use bidspec::manifest::Manifest;
pub use bridge_card::Vocabulary;
pub use meanings::{AnnouncedNames, Meanings};

/// A rule set: its manifest (`conventions.toml`, when it has one), the card
/// vocabulary its modules were checked against, and the compiled modules.
/// The vocabulary is the standard one (the convention-card repository's
/// `spec/`, pinned by tag in Cargo.toml) unless the rules directory brings
/// its own (`card/fields.toml` and `card/bbsa-map.toml`); cards an engine
/// plays must be read in it (`rules.vocab`).
#[derive(Debug, Clone)]
pub struct RuleSet {
    pub manifest: Option<Manifest>,
    pub vocab: Vocabulary,
    pub modules: Vec<bidspec::Module>,
    /// The pack's announced convention names (`announced-names.toml`;
    /// empty for rules that bring none): what an opponent's announced
    /// name switches on in their card (`Engine::interpret_with`).
    pub announced: AnnouncedNames,
    /// The pack's `alerts.toml` read against these modules: which calls a
    /// regulator alerts or announces (`Engine::with_regulator`). Empty for
    /// rules that bring none: then every call is alerted as its rule's
    /// flag says.
    pub alerts: std::sync::Arc<AlertTable>,
    /// The rule set's tuning files (`tuning/`; rule language 3): the
    /// values its rules read as `param x = tuning.<key>`, and the
    /// profiles a side may play (`tuning::resolve`). Empty for rules that
    /// bring none.
    pub tuning: std::sync::Arc<tuning::TuningSet>,
    /// The name of the convention each `kind convention` or `kind defence`
    /// module implements, by module name: the `name` of the definition its
    /// `convention <id>` line names, else its first `skill` line's
    /// ("Jacoby Transfers"). The robot explanation standard writes it
    /// before the text (`Audience::Standard`). Empty for rules loaded
    /// without the pack's definitions.
    pub convention_names: std::sync::Arc<std::collections::HashMap<String, String>>,
    /// The relay answer schemes the pack ships (`*.scheme.toml`; rule
    /// language 11): one per convention, bound to the convention's
    /// modules by its name. Empty for rules that bring none.
    pub relay: std::sync::Arc<relay::Schemes>,
    /// The pack's stock convention cards (`cards/`, published in the
    /// snapshot as `stock_cards`): what a host plays for a stock card's name
    /// ahead of any copy built into the binary. Empty for rules that bring
    /// none (an older snapshot, a plain rules directory).
    pub stock_cards: std::sync::Arc<stock::StockCards>,
}

/// The convention name of each convention or defence module, from the
/// definitions (`RuleSet::convention_names`).
pub fn convention_names(
    modules: &[bidspec::Module],
    known: &bridge_card::Skills,
) -> std::collections::HashMap<String, String> {
    use bidspec::ast::ModuleKind;
    modules
        .iter()
        .filter(|m| matches!(m.kind, Some(ModuleKind::Convention | ModuleKind::Defence)))
        .filter_map(|m| {
            let id = m
                .convention
                .as_deref()
                .or_else(|| m.skills.first().map(|s| s.path.as_str()))?;
            let skill = known.get(id)?;
            Some((m.name.clone(), skill.name.clone()))
        })
        .collect()
}

impl RuleSet {
    /// This rule set alerting by `alerts` (`alerts.toml`), resolved
    /// against its modules.
    pub fn with_alerts(mut self, alerts: bidspec::alerts::Alerts) -> RuleSet {
        self.alerts = std::sync::Arc::new(AlertTable::new(alerts, &self.modules, &self.vocab));
        self
    }

    /// This rule set reading the opponents' announced names with `names`.
    /// The rule set with relay answer schemes (`Schemes::load_dir`).
    pub fn with_relay(mut self, relay: relay::Schemes) -> RuleSet {
        self.relay = std::sync::Arc::new(relay);
        self
    }

    /// This rule set bringing the stock cards `cards`.
    pub fn with_stock_cards(mut self, cards: stock::StockCards) -> RuleSet {
        self.stock_cards = std::sync::Arc::new(cards);
        self
    }

    pub fn with_announced_names(mut self, names: AnnouncedNames) -> RuleSet {
        self.announced = names;
        self
    }
}

/// The announced-names table of a pack checkout (`announced-names.toml`),
/// empty when it has none. A file that does not parse is an error; an
/// entry whose context does not parse is left out (`problems`).
pub fn read_announced_names(dir: &Path) -> Result<AnnouncedNames, String> {
    let f = dir.join(meanings::FILE);
    match std::fs::read_to_string(&f) {
        Ok(text) => AnnouncedNames::from_toml(&text).map_err(|e| format!("{}: {e}", f.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(AnnouncedNames::default()),
        Err(e) => Err(format!("{}: {e}", f.display())),
    }
}

/// The announced-names table of a pack snapshot (`pack.json`'s
/// `announced_names`), empty when it has none: older snapshots do not.
pub fn snapshot_announced_names(text: &str) -> Result<AnnouncedNames, String> {
    let doc: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    match doc.get(meanings::SNAPSHOT_KEY) {
        Some(v) if !v.is_null() => AnnouncedNames::from_json(v),
        _ => Ok(AnnouncedNames::default()),
    }
}

/// A vocabulary problem as a rule diagnostic (file and line when known).
fn vocab_diagnostic(e: bridge_card::Error) -> bidspec::Diagnostic {
    bidspec::Diagnostic {
        file: e.file.unwrap_or_default(),
        line: e.line.unwrap_or(0),
        col: 0,
        message: e.message,
    }
}

/// The card vocabulary for the rules in `dir`: the directory's own
/// (`card/fields.toml`, `card/bbsa-map.toml`) when it has one, otherwise
/// the standard vocabulary built into `bridge_card` (convention-card's
/// `spec/`, at the tag Cargo.toml pins).
pub fn rules_vocabulary(dir: &Path) -> Result<Vocabulary, bridge_card::Error> {
    if dir.is_file() {
        // A pack's published snapshot (`pack.json`).
        let name = dir.display().to_string();
        let text = std::fs::read_to_string(dir).map_err(|e| bridge_card::Error {
            message: e.to_string(),
            file: Some(name),
            line: None,
        })?;
        Vocabulary::from_snapshot(&text, bridge_card::standard::BBSA_MAP)
    } else if bridge_card::Pack::is_pack(dir) {
        // A convention pack (bridge-common-conventions): conventions,
        // treatments and settings named by address, with card schema 2's
        // paths as aliases. The `.bbsa` map is still convention-card's.
        Vocabulary::load_pack(dir, bridge_card::standard::BBSA_MAP)
    } else if dir.join(Vocabulary::FIELDS).exists() {
        Vocabulary::load(dir)
    } else {
        bridge_card::standard::vocabulary()
    }
}

/// The definitions a rule module's `skill` lines may name, for the rules in
/// `dir`: a snapshot's own (`pack.json`), a pack checkout's own
/// (`conventions/` and `skills/`), otherwise the ones built into
/// `bridge_card`. As [`rules_vocabulary`] chooses the card vocabulary.
pub fn rules_definitions(dir: &Path) -> Result<bridge_card::Skills, bridge_card::Error> {
    if dir.is_file() {
        let name = dir.display().to_string();
        let text = std::fs::read_to_string(dir).map_err(|e| bridge_card::Error {
            message: e.to_string(),
            file: Some(name),
            line: None,
        })?;
        bridge_card::Skills::from_snapshot(&text)
    } else if bridge_card::Pack::is_pack(dir) {
        bridge_card::Skills::load_pack(dir)
    } else {
        bridge_card::standard::conventions()
    }
}

/// Load the rule set in `dir`: its manifest (a language version this
/// engine does not read refuses the load; a directory without one is read
/// as the current language), its card vocabulary ([`rules_vocabulary`]), then every
/// `.bid` file under it, compiled against that vocabulary and sorted by
/// path (which fixes the file-order tie-breaker).
pub fn load_rules(dir: &Path) -> Result<RuleSet, Vec<bidspec::Diagnostic>> {
    if dir.is_file() {
        let name = dir.display().to_string();
        let text = std::fs::read_to_string(dir).map_err(|e| {
            vec![bidspec::Diagnostic {
                file: name.clone(),
                line: 0,
                col: 0,
                message: e.to_string(),
            }]
        })?;
        return compile_snapshot(&text, &name);
    }
    if !dir.is_dir() {
        // A missing directory would otherwise load as an empty rule set and
        // bid Pass everywhere, as the old in-repo `conventions/` did once
        // the rules moved to the pack.
        return Err(vec![bidspec::Diagnostic {
            file: dir.display().to_string(),
            line: 0,
            col: 0,
            message: "no such rules directory or snapshot file".into(),
        }]);
    }
    let manifest = read_manifest(dir).map_err(|d| vec![d])?;
    let vocab = rules_vocabulary(dir).map_err(|e| vec![vocab_diagnostic(e)])?;
    let announced = read_announced_names(dir).map_err(|message| {
        vec![bidspec::Diagnostic {
            file: dir.join(meanings::FILE).display().to_string(),
            line: 0,
            col: 0,
            message,
        }]
    })?;
    let alerts = bidspec::alerts::load(dir).map_err(|message| {
        vec![bidspec::Diagnostic {
            file: dir.join(bidspec::alerts::FILE).display().to_string(),
            line: 0,
            col: 0,
            message,
        }]
    })?;
    let tuning = load_tuning(dir, &vocab)?;
    let relay = relay::Schemes::load_dir(dir).map_err(|message| {
        vec![bidspec::Diagnostic {
            file: dir.display().to_string(),
            line: 0,
            col: 0,
            message,
        }]
    })?;
    // Optional: a pack checkout's `cards/` folder.
    let stock_cards = stock::StockCards::from_dir(dir).map_err(|message| {
        vec![bidspec::Diagnostic {
            file: dir.join("cards").display().to_string(),
            line: 0,
            col: 0,
            message,
        }]
    })?;
    let language = manifest.as_ref().map_or(LANGUAGE_VERSION, |m| m.language);
    let modules = compile_dir(dir, &vocab, &tuning, language)?;
    let problems = relay::check::check(&modules, &relay, language);
    if !problems.is_empty() {
        return Err(problems);
    }
    Ok(modules).map(|modules| {
        let names = rules_definitions(dir)
            .map(|known| convention_names(&modules, &known))
            .unwrap_or_default();
        let set = RuleSet {
            manifest,
            vocab,
            modules,
            announced,
            alerts: Default::default(),
            tuning: std::sync::Arc::new(tuning),
            convention_names: std::sync::Arc::new(names),
            relay: std::sync::Arc::new(relay),
            stock_cards: std::sync::Arc::new(stock_cards),
        };
        match alerts {
            Some(a) => set.with_alerts(a),
            None => set,
        }
    })
}

/// The rule set given as text, for callers without a filesystem (the WASM
/// build, the rules embedded by `rbb-assets`): what `load_rules` does once
/// it has read the files. Each file is `(name, text)`; the names are used
/// in diagnostics. The rule files are compiled in the order given (which
/// fixes the file-order tie-breaker). With no manifest the rules are read
/// as the current language.
pub fn compile_rules<'a>(
    manifest: Option<(&str, &str)>,
    fields: (&str, &str),
    bbsa_map: (&str, &str),
    sources: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Result<RuleSet, Vec<bidspec::Diagnostic>> {
    compile_rules_tuned(manifest, fields, bbsa_map, &[], sources)
}

/// [`compile_rules`] with tuning files given as text: `(file name, TOML)`,
/// `common.toml` and one `<profile>.toml` per profile (a directory part of
/// the name is ignored; other names than `.toml` are refused).
pub fn compile_rules_tuned<'a>(
    manifest: Option<(&str, &str)>,
    (fields_name, fields): (&str, &str),
    (bbsa_map_name, bbsa_map): (&str, &str),
    tuning_files: &[(&str, &str)],
    sources: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Result<RuleSet, Vec<bidspec::Diagnostic>> {
    let manifest = manifest
        .map(|(name, text)| check_manifest(text, name))
        .transpose()
        .map_err(|d| vec![d])?;
    let vocab = Vocabulary::parse(fields, bbsa_map).map_err(|mut e| {
        e.file = Some(match e.file.as_deref() {
            Some("bbsa-map.toml") => bbsa_map_name.to_string(),
            _ => fields_name.to_string(),
        });
        vec![vocab_diagnostic(e)]
    })?;
    let tuning = tuning_from_texts(tuning_files, &vocab)?;
    let language = manifest.as_ref().map_or(LANGUAGE_VERSION, |m| m.language);
    compile_modules_with(&vocab, &tuning, language, sources).map(|modules| RuleSet {
        manifest,
        vocab,
        modules,
        announced: AnnouncedNames::default(),
        alerts: Default::default(),
        tuning: std::sync::Arc::new(tuning),
        convention_names: Default::default(),
        relay: Default::default(),
        stock_cards: Default::default(),
    })
}

/// Tuning files given as `(file name, TOML text)`: `common.toml` and
/// `<profile>.toml` (the stem names the profile; a directory part is
/// ignored).
pub fn tuning_from_texts(
    files: &[(&str, &str)],
    vocab: &Vocabulary,
) -> Result<tuning::TuningSet, Vec<bidspec::Diagnostic>> {
    if files.is_empty() {
        return Ok(tuning::TuningSet::default());
    }
    let mut common = None;
    let mut profiles = Vec::new();
    let mut diags = Vec::new();
    for (name, text) in files {
        let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
        match base.strip_suffix(".toml") {
            Some(_) if base == bidspec::tuning::COMMON => common = Some((*name, *text)),
            Some(stem) => profiles.push((stem, *name, *text)),
            None => diags.push(bidspec::Diagnostic {
                file: name.to_string(),
                line: 0,
                col: 0,
                message: "a tuning file is common.toml or <profile>.toml".into(),
            }),
        }
    }
    if !diags.is_empty() {
        return Err(diags);
    }
    let mut set = tuning::TuningSet::from_sources(common, &profiles, vocab.registry())?;
    set.present = true;
    check_tuning_set(set, "tuning")
}

/// The engine's own checks of a tuning set (`tuning::check_engine_names`).
fn check_tuning_set(
    set: tuning::TuningSet,
    file: &str,
) -> Result<tuning::TuningSet, Vec<bidspec::Diagnostic>> {
    let errors = tuning::check_engine_names(&set);
    if errors.is_empty() {
        Ok(set)
    } else {
        Err(errors
            .into_iter()
            .map(|message| bidspec::Diagnostic {
                file: file.to_string(),
                line: 0,
                col: 0,
                message,
            })
            .collect())
    }
}

/// The tuning files of the rules in `dir` (`tuning/`), checked against
/// `vocab`; empty when it has none (or `dir` is a snapshot file: see
/// [`compile_snapshot`]).
pub fn load_tuning(
    dir: &Path,
    vocab: &Vocabulary,
) -> Result<tuning::TuningSet, Vec<bidspec::Diagnostic>> {
    if dir.is_file() {
        let name = dir.display().to_string();
        let text = std::fs::read_to_string(dir).map_err(|e| {
            vec![bidspec::Diagnostic {
                file: name.clone(),
                line: 0,
                col: 0,
                message: e.to_string(),
            }]
        })?;
        return snapshot_tuning(&text, &name, vocab);
    }
    let set = bidspec::tuning::load(dir, vocab.registry())?;
    check_tuning_set(set, &dir.join(bidspec::tuning::DIR).display().to_string())
}

/// The tuning files of a pack snapshot (`pack.json`'s `tuning`), empty
/// when it has none: older snapshots do not.
pub fn snapshot_tuning(
    text: &str,
    name: &str,
    vocab: &Vocabulary,
) -> Result<tuning::TuningSet, Vec<bidspec::Diagnostic>> {
    let doc: serde_json::Value = serde_json::from_str(text).map_err(|e| {
        vec![bidspec::Diagnostic {
            file: name.to_string(),
            line: 0,
            col: 0,
            message: e.to_string(),
        }]
    })?;
    let set = tuning::TuningSet::from_snapshot(&doc, name, vocab.registry())?;
    check_tuning_set(set, name)
}

/// The rule files in a pack's published snapshot, `(name, source)` in the
/// order a directory of them is read: by path, component by component.
pub fn snapshot_rule_files(doc: &serde_json::Value) -> Vec<(&str, &str)> {
    let mut files: Vec<(&str, &str)> = doc
        .get("files")
        .and_then(|f| f.as_object())
        .into_iter()
        .flatten()
        .filter(|(name, _)| name.ends_with(".bid"))
        .filter_map(|(name, text)| Some((name.as_str(), text.as_str()?)))
        .collect();
    files.sort_by(|a, b| a.0.split('/').cmp(b.0.split('/')));
    files
}

/// The rule set in a pack's published snapshot (`pack.json`, as
/// bridge-common-conventions' `published` branch carries it): its manifest,
/// its vocabulary and every rule file, as [`load_rules`] gives them for the
/// pack's source tree. `name` is the snapshot's, for diagnostics. Needs no
/// filesystem: what the WASM build and a host that fetched the snapshot use.
pub fn compile_snapshot(text: &str, name: &str) -> Result<RuleSet, Vec<bidspec::Diagnostic>> {
    let manifest = snapshot_manifest(text, name).map_err(|d| vec![d])?;
    let vocab =
        Vocabulary::from_snapshot(text, bridge_card::standard::BBSA_MAP).map_err(|mut e| {
            e.file = Some(name.to_string());
            vec![vocab_diagnostic(e)]
        })?;
    let doc: serde_json::Value = serde_json::from_str(text).map_err(|e| {
        vec![bidspec::Diagnostic {
            file: name.to_string(),
            line: 0,
            col: 0,
            message: e.to_string(),
        }]
    })?;
    // Optional: a snapshot without the table (built before it existed)
    // reads no names, and one whose table does not parse is refused.
    let announced = match doc.get(meanings::SNAPSHOT_KEY) {
        Some(v) if !v.is_null() => AnnouncedNames::from_json(v).map_err(|message| {
            vec![bidspec::Diagnostic {
                file: name.to_string(),
                line: 0,
                col: 0,
                message,
            }]
        })?,
        _ => AnnouncedNames::default(),
    };
    // Optional too: the snapshot's `alerts` (alerts.toml as JSON).
    let alerts = bidspec::alerts::from_snapshot(&doc).map_err(|message| {
        vec![bidspec::Diagnostic {
            file: name.to_string(),
            line: 0,
            col: 0,
            message: format!("alerts: {message}"),
        }]
    })?;
    // Optional too: the snapshot's `tuning` (the tuning/ files as JSON).
    let tuning = tuning::TuningSet::from_snapshot(&doc, name, vocab.registry())
        .and_then(|t| check_tuning_set(t, name))?;
    // Optional too: the snapshot's `relay_schemes` (the *.scheme.toml files as JSON).
    let relay = relay::Schemes::from_snapshot(&doc).map_err(|message| {
        vec![bidspec::Diagnostic {
            file: name.to_string(),
            line: 0,
            col: 0,
            message,
        }]
    })?;
    // Optional too: the snapshot's `stock_cards` (the pack's cards/ folder).
    let stock_cards = stock::StockCards::from_snapshot(&doc).map_err(|message| {
        vec![bidspec::Diagnostic {
            file: name.to_string(),
            line: 0,
            col: 0,
            message,
        }]
    })?;
    let language = manifest.language;
    let modules = compile_modules_with(&vocab, &tuning, language, snapshot_rule_files(&doc))?;
    let problems = relay::check::check(&modules, &relay, language);
    if !problems.is_empty() {
        return Err(problems);
    }
    Ok(modules).map(|modules| {
        let names = bridge_card::Skills::from_snapshot(text)
            .map(|known| convention_names(&modules, &known))
            .unwrap_or_default();
        let set = RuleSet {
            manifest: Some(manifest),
            vocab,
            modules,
            announced,
            alerts: Default::default(),
            tuning: std::sync::Arc::new(tuning),
            convention_names: std::sync::Arc::new(names),
            relay: std::sync::Arc::new(relay),
            stock_cards: std::sync::Arc::new(stock_cards),
        };
        match alerts {
            Some(a) => set.with_alerts(a),
            None => set,
        }
    })
}

/// Compile every `.bid` file under `dir` against `vocab`, sorted by path
/// (which fixes the file-order tie-breaker). A manifest (`conventions.toml`)
/// in `dir` that asks for a rule language this engine does not read
/// refuses the load; a directory without one is read as the current
/// language. `load_rules` does this and loads the vocabulary too.
pub fn load_modules(
    dir: &Path,
    vocab: &Vocabulary,
) -> Result<Vec<bidspec::Module>, Vec<bidspec::Diagnostic>> {
    let manifest = read_manifest(dir).map_err(|d| vec![d])?;
    let language = manifest.as_ref().map_or(LANGUAGE_VERSION, |m| m.language);
    let tuning = load_tuning(dir, vocab)?;
    if dir.is_file() {
        let name = dir.display().to_string();
        let fail = |message: String| {
            vec![bidspec::Diagnostic {
                file: name.clone(),
                line: 0,
                col: 0,
                message,
            }]
        };
        let text = std::fs::read_to_string(dir).map_err(|e| fail(e.to_string()))?;
        let doc: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| fail(e.to_string()))?;
        let language = snapshot_manifest(&text, &name)
            .map(|m| m.language)
            .unwrap_or(language);
        return compile_modules_with(vocab, &tuning, language, snapshot_rule_files(&doc));
    }
    compile_dir(dir, vocab, &tuning, language)
}

fn compile_dir(
    dir: &Path,
    vocab: &Vocabulary,
    tuning: &tuning::TuningSet,
    language: u32,
) -> Result<Vec<bidspec::Module>, Vec<bidspec::Diagnostic>> {
    fn collect(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    collect(&p, out);
                } else if p.extension().is_some_and(|x| x == "bid") {
                    out.push(p);
                }
            }
        }
    }
    let mut files = Vec::new();
    collect(dir, &mut files);
    files.sort();
    let mut sources = Vec::new();
    let mut diags = Vec::new();
    for f in files {
        // Rule files are named with `/` on every platform, so rule
        // references (`conventions/base/rebids.bid:58`), JSON and `--rule`
        // specs read the same on Windows.
        let mut name = f.display().to_string();
        if cfg!(windows) {
            name = name.replace('\\', "/");
        }
        match std::fs::read_to_string(&f) {
            Ok(src) => sources.push((name, src)),
            Err(e) => diags.push(bidspec::Diagnostic {
                file: name,
                line: 0,
                col: 0,
                message: e.to_string(),
            }),
        }
    }
    match compile_modules_with(
        vocab,
        tuning,
        language,
        sources.iter().map(|(n, s)| (n.as_str(), s.as_str())),
    ) {
        Ok(modules) if diags.is_empty() => Ok(modules),
        Ok(_) => Err(diags),
        Err(d) => {
            diags.extend(d);
            Err(diags)
        }
    }
}

/// Compile rule files given as `(name, source)` against `vocab`, in the
/// order given (which fixes the file-order tie-breaker): what
/// `load_modules` does once it has read the files.
pub fn compile_modules<'a>(
    vocab: &bridge_card::Vocabulary,
    sources: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Result<Vec<bidspec::Module>, Vec<bidspec::Diagnostic>> {
    compile_modules_with(
        vocab,
        &tuning::TuningSet::default(),
        LANGUAGE_VERSION,
        sources,
    )
}

/// [`compile_modules`] with the rule set's tuning files, for rules of
/// rule language `language`: a `tuning.*` param must name one of their
/// keys, and needs language 3 or later, as `priority <name>` does.
pub fn compile_modules_with<'a>(
    vocab: &bridge_card::Vocabulary,
    tuning: &tuning::TuningSet,
    language: u32,
    sources: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Result<Vec<bidspec::Module>, Vec<bidspec::Diagnostic>> {
    let mut modules = Vec::new();
    let mut diags = Vec::new();
    for (name, src) in sources {
        match bidspec::compile_tuned(src, name, vocab.registry(), tuning) {
            Ok(m) => {
                if language < 5 {
                    if let Some((line, what)) = bidspec::language_5_use(&m) {
                        diags.push(bidspec::Diagnostic {
                            file: m.file.clone(),
                            line,
                            col: 0,
                            message: format!(
                                "{what} needs rule language 5; the manifest says {language}"
                            ),
                        });
                    }
                }
                if language < 4 {
                    if let Some((line, what)) = bidspec::language_4_use(&m) {
                        diags.push(bidspec::Diagnostic {
                            file: m.file.clone(),
                            line,
                            col: 0,
                            message: format!(
                                "{what} needs rule language 4; the manifest says {language}"
                            ),
                        });
                    }
                }
                if language < 3 {
                    if let Some((line, what)) = bidspec::tuning::language_3_use(&m) {
                        diags.push(bidspec::Diagnostic {
                            file: m.file.clone(),
                            line,
                            col: 0,
                            message: format!(
                                "{what} needs rule language 3; the manifest says {language}"
                            ),
                        });
                    }
                }
                modules.push(m)
            }
            Err(d) => diags.extend(d),
        }
    }
    // A name the engine does not know would otherwise make its condition
    // false every time it is tried: refuse to load instead.
    if diags.is_empty() {
        diags = check_terms_for(&modules, language);
    }
    if diags.is_empty() {
        Ok(modules)
    } else {
        Err(diags)
    }
}
