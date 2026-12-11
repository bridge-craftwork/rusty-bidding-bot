//! Tuning values (rule language 3): Rusty's private constants, kept out of
//! the card vocabulary.
//!
//! A rule set may bring a `tuning/` directory:
//!
//! - `tuning/common.toml` declares every value, with its default (today's
//!   literal), its kind and bounds: one table per section, one key per
//!   line, the name `tuning.<section>.<key>`. A value is a whole number,
//!   true or false, an option of an enum, or a **table keyed by shape**
//!   (`{ "2-2-4-5" = [738, 425, 300], any = [800, 400] }`: a list of whole
//!   numbers per hand shape, spades-hearts-diamonds-clubs, and `any` for
//!   the other shapes), which the engine reads by name, not a rule's
//!   `param` ([`table_rows`]);
//! - `tuning/<profile>.toml` holds a profile's overrides (`[tuning]`), the
//!   card-field values it plays where a card is silent (`[card]`), and
//!   metadata (`[profile]`).
//!
//! A rule reads a value with `param x = tuning.<section>.<key>`, which
//! takes no `default` (the default is in `common.toml`). Tuning keys carry
//! no stability promise: they are not card vocabulary.
//!
//! This module parses and checks; which profile a side plays and how the
//! values resolve is the engine's (`rbb_engine::tuning`).

use std::collections::BTreeMap;
use std::path::Path;

use bridge_card::{Registry, Value};
use serde_json::Value as Json;

use crate::ast::{Context, Module};
use crate::Diagnostic;

/// The directory of a rule set that holds the tuning files.
pub const DIR: &str = "tuning";
/// The file that declares every tuning value.
pub const COMMON: &str = "common.toml";
/// The key of a pack snapshot (`pack.json`) that carries the tuning files.
pub const SNAPSHOT_KEY: &str = "tuning";
/// The prefix a `param` path reads a tuning value by.
pub const PREFIX: &str = "tuning.";
/// The profile name that means "common.toml alone" (`--tuning none`).
pub const NONE: &str = "none";

/// What a tuning value holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Int,
    Bool,
    Enum,
    /// A table keyed by shape: rows of whole numbers ([`TableRow`]).
    Table,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Int => "int",
            Kind::Bool => "bool",
            Kind::Enum => "enum",
            Kind::Table => "table",
        }
    }
}

/// One value declared in `common.toml`.
#[derive(Debug, Clone, PartialEq)]
pub struct Key {
    /// The name without the `tuning.` prefix (`rebids.jump_rebid.suit_points_min`).
    pub name: String,
    pub kind: Kind,
    /// The default (`None` only for a graduated key).
    pub value: Option<Value>,
    pub min: Option<i64>,
    pub max: Option<i64>,
    /// An enum's options.
    pub options: Vec<String>,
    /// Phase A's kind: agreement, judgment or switch.
    pub class: Option<String>,
    pub desc: Option<String>,
    /// The card setting this value became (a tombstone: reading it, or
    /// setting it in a profile or with `--set`, is refused with the hint).
    pub graduated: Option<String>,
}

impl Key {
    /// `value` as this key reads it, from JSON (a profile's `[tuning]`).
    pub fn check_json(&self, value: &Json) -> Result<Value, String> {
        let v = match (self.kind, value) {
            (Kind::Int, Json::Number(n)) => Value::Int(
                n.as_i64()
                    .ok_or_else(|| format!("expected a whole number, got {n}"))?,
            ),
            (Kind::Bool, Json::Bool(b)) => Value::Bool(*b),
            (Kind::Enum, Json::String(s)) => Value::Text(s.clone()),
            (Kind::Table, v @ Json::Object(_)) => table_value(&table_from_json(v)?),
            (k, v) => return Err(format!("expected {}, got {v}", k.as_str())),
        };
        self.check(v)
    }

    /// `text` as this key reads it (`--set tuning.<key>=<text>`).
    pub fn parse_text(&self, text: &str) -> Result<Value, String> {
        let v = match self.kind {
            Kind::Int => Value::Int(
                text.trim()
                    .parse()
                    .map_err(|_| format!("expected a whole number, got {text:?}"))?,
            ),
            Kind::Bool => match text.trim() {
                "true" => Value::Bool(true),
                "false" => Value::Bool(false),
                _ => return Err(format!("expected true or false, got {text:?}")),
            },
            Kind::Enum => Value::Text(text.trim().to_string()),
            // An inline TOML table: `{ any = [800, 400, 300, 200, 100] }`.
            Kind::Table => {
                let doc: Json = toml::from_str(&format!("v = {}", text.trim())).map_err(|_| {
                    format!("expected a table such as {{ any = [800, 400] }}, got {text:?}")
                })?;
                table_value(&table_from_json(&doc["v"])?)
            }
        };
        self.check(v)
    }

    /// A value of the right kind, checked against the bounds and options.
    pub fn check(&self, v: Value) -> Result<Value, String> {
        if let Some(g) = &self.graduated {
            return Err(format!("now the card setting `{g}`"));
        }
        match &v {
            Value::Int(n) => {
                if self.kind != Kind::Int {
                    return Err(format!("expected {}, got {n}", self.kind.as_str()));
                }
                if self.min.is_some_and(|m| *n < m) || self.max.is_some_and(|m| *n > m) {
                    return Err(format!(
                        "{n} is outside {}..{}",
                        self.min.map_or(String::new(), |m| m.to_string()),
                        self.max.map_or(String::new(), |m| m.to_string())
                    ));
                }
            }
            Value::Bool(b) if self.kind != Kind::Bool => {
                return Err(format!("expected {}, got {b}", self.kind.as_str()))
            }
            Value::Text(s) => {
                if self.kind != Kind::Enum {
                    return Err(format!("expected {}, got {s:?}", self.kind.as_str()));
                }
                if !self.options.iter().any(|o| o == s) {
                    return Err(format!(
                        "{s:?} is not an option ({})",
                        self.options.join(", ")
                    ));
                }
            }
            Value::Ints(l) => {
                if self.kind != Kind::Table {
                    return Err("a list is not a tuning value".into());
                }
                table_rows(l).ok_or("not a table keyed by shape")?;
            }
            Value::Bool(_) => {}
        }
        Ok(v)
    }
}

/// One profile: `tuning/<name>.toml`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Profile {
    pub name: String,
    /// Where it was read from (for diagnostics).
    pub file: String,
    /// `[profile] description`.
    pub description: Option<String>,
    /// `[tuning]`: overrides by key name (no `tuning.` prefix).
    pub tuning: BTreeMap<String, Value>,
    /// `[card]`: card-field values (canonical paths) this profile plays
    /// where a card leaves the field unset.
    pub card: BTreeMap<String, Value>,
}

/// A rule set's tuning files, parsed and checked. Empty for a rule set that
/// brings none: then no rule may read `tuning.*`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TuningSet {
    /// Every declared key, by name (no `tuning.` prefix).
    pub keys: BTreeMap<String, Key>,
    /// The profiles, by name.
    pub profiles: BTreeMap<String, Profile>,
    /// The rule set has a `common.toml` (or the snapshot a `tuning` key).
    pub present: bool,
}

/// A file's text: `(name for diagnostics, TOML text)`.
pub type Source<'a> = (&'a str, &'a str);

fn diag(file: &str, message: impl Into<String>) -> Diagnostic {
    Diagnostic {
        file: file.to_string(),
        line: 0,
        col: 0,
        message: message.into(),
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.split('.').all(|seg| {
            !seg.is_empty()
                && seg
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        })
}

/// A profile's name is its file stem: lowercase letters, digits, `_`, `-`.
pub fn valid_profile_name(name: &str) -> bool {
    !name.is_empty()
        && name != "common"
        && name != NONE
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

const KEY_ATTRS: &[&str] = &[
    "value",
    "options",
    "min",
    "max",
    "kind",
    "desc",
    "graduated",
];
const CLASSES: &[&str] = &["agreement", "judgment", "switch"];

/// A table is a key definition when it says `value` or `graduated`, or
/// holds anything but tables; otherwise it groups keys (`a.b.c = {...}`
/// written unquoted is TOML for nested tables).
fn is_definition(t: &serde_json::Map<String, Json>) -> bool {
    t.contains_key("value") || t.contains_key("graduated") || t.values().any(|v| !v.is_object())
}

impl TuningSet {
    /// An empty set (a rule set without `tuning/`).
    pub fn empty() -> TuningSet {
        TuningSet::default()
    }

    /// The key a `param` path reads (`tuning.<name>`), if declared.
    pub fn key(&self, path: &str) -> Option<&Key> {
        self.keys.get(path.strip_prefix(PREFIX).unwrap_or(path))
    }

    /// The profile names, sorted.
    pub fn profile_names(&self) -> Vec<&str> {
        self.profiles.keys().map(String::as_str).collect()
    }

    /// Build from parsed documents: `common.toml` and each profile as JSON
    /// (TOML read into JSON), with the file names for diagnostics.
    /// `registry` is the rule set's card vocabulary (a profile's `[card]`
    /// paths and a graduated key's setting must be its fields).
    pub fn from_documents(
        common: Option<(&str, &Json)>,
        profiles: &[(&str, &str, &Json)],
        registry: &Registry,
    ) -> Result<TuningSet, Vec<Diagnostic>> {
        let mut set = TuningSet {
            present: common.is_some() || !profiles.is_empty(),
            ..Default::default()
        };
        let mut diags = Vec::new();
        if let Some((file, doc)) = common {
            set.read_common(file, doc, registry, &mut diags);
        }
        for (name, file, doc) in profiles {
            if !valid_profile_name(name) {
                diags.push(diag(
                    file,
                    format!("profile name {name:?}: lowercase letters, digits, `_` and `-` (not `common` or `none`)"),
                ));
                continue;
            }
            if let Some(p) = set.read_profile(name, file, doc, registry, &mut diags) {
                set.profiles.insert(name.to_string(), p);
            }
        }
        if diags.is_empty() {
            Ok(set)
        } else {
            Err(diags)
        }
    }

    /// Build from TOML texts: `common.toml` and `(profile name, file
    /// name, text)` for each profile.
    pub fn from_sources(
        common: Option<Source>,
        profiles: &[(&str, &str, &str)],
        registry: &Registry,
    ) -> Result<TuningSet, Vec<Diagnostic>> {
        let mut diags = Vec::new();
        let parse = |file: &str, text: &str, diags: &mut Vec<Diagnostic>| match toml::from_str::<Json>(
            text,
        ) {
            Ok(v) => Some(v),
            Err(e) => {
                diags.push(diag(file, e.to_string().trim_end().to_string()));
                None
            }
        };
        let common = common.and_then(|(f, t)| parse(f, t, &mut diags).map(|d| (f, d)));
        let docs: Vec<(&str, &str, Json)> = profiles
            .iter()
            .filter_map(|(n, f, t)| parse(f, t, &mut diags).map(|d| (*n, *f, d)))
            .collect();
        if !diags.is_empty() {
            return Err(diags);
        }
        let refs: Vec<(&str, &str, &Json)> = docs.iter().map(|(n, f, d)| (*n, *f, d)).collect();
        TuningSet::from_documents(common.as_ref().map(|(f, d)| (*f, d)), &refs, registry)
    }

    /// Build from a snapshot's `tuning` key:
    /// `{"common": {...}, "profiles": {"bba": {"profile": {...}, "tuning": {...}, "card": {...}}}}`.
    pub fn from_snapshot(
        doc: &Json,
        name: &str,
        registry: &Registry,
    ) -> Result<TuningSet, Vec<Diagnostic>> {
        let Some(t) = doc.get(SNAPSHOT_KEY).filter(|v| !v.is_null()) else {
            return Ok(TuningSet::default());
        };
        let file = |part: &str| format!("{name}: tuning/{part}");
        let common_file = file(COMMON);
        let common = t.get("common").filter(|v| !v.is_null());
        let mut profiles = Vec::new();
        if let Some(p) = t.get("profiles") {
            let Some(map) = p.as_object() else {
                return Err(vec![diag(name, "tuning.profiles: expected a table")]);
            };
            for (n, d) in map {
                profiles.push((n.clone(), file(&format!("{n}.toml")), d));
            }
        }
        let refs: Vec<(&str, &str, &Json)> = profiles
            .iter()
            .map(|(n, f, d)| (n.as_str(), f.as_str(), *d))
            .collect();
        let mut set =
            TuningSet::from_documents(common.map(|c| (common_file.as_str(), c)), &refs, registry)?;
        set.present = true;
        Ok(set)
    }

    fn read_common(
        &mut self,
        file: &str,
        doc: &Json,
        registry: &Registry,
        diags: &mut Vec<Diagnostic>,
    ) {
        let Some(top) = doc.as_object() else {
            diags.push(diag(file, "expected tables of keys"));
            return;
        };
        for (section, body) in top {
            if section == "profile" || section == "card" {
                diags.push(diag(
                    file,
                    format!("[{section}] belongs in a profile, not in {COMMON}"),
                ));
                continue;
            }
            let Some(t) = body.as_object() else {
                diags.push(diag(
                    file,
                    format!("`{section}`: expected a section table ([{section}])"),
                ));
                continue;
            };
            self.read_group(file, section, t, registry, diags);
        }
    }

    fn read_group(
        &mut self,
        file: &str,
        prefix: &str,
        table: &serde_json::Map<String, Json>,
        registry: &Registry,
        diags: &mut Vec<Diagnostic>,
    ) {
        for (k, v) in table {
            let name = format!("{prefix}.{k}");
            match v.as_object() {
                Some(t) if is_definition(t) => self.read_key(file, &name, t, registry, diags),
                Some(t) => self.read_group(file, &name, t, registry, diags),
                None => diags.push(diag(
                    file,
                    format!(
                        "tuning.{name}: expected a table such as {{ value = 3, desc = \"...\" }}"
                    ),
                )),
            }
        }
    }

    fn read_key(
        &mut self,
        file: &str,
        name: &str,
        t: &serde_json::Map<String, Json>,
        registry: &Registry,
        diags: &mut Vec<Diagnostic>,
    ) {
        let mut fail = |m: String| diags.push(diag(file, format!("tuning.{name}: {m}")));
        if !valid_name(name) {
            fail("a name is lowercase letters, digits and `_`, in parts separated by `.`".into());
            return;
        }
        if self.keys.contains_key(name) {
            fail("declared twice".into());
            return;
        }
        if let Some(a) = t.keys().find(|a| !KEY_ATTRS.contains(&a.as_str())) {
            fail(format!(
                "unknown attribute `{a}` (attributes: {})",
                KEY_ATTRS.join(", ")
            ));
            return;
        }
        let text = |a: &str| t.get(a).and_then(Json::as_str).map(str::to_string);
        for a in ["kind", "desc", "graduated"] {
            if t.get(a).is_some_and(|v| !v.is_string()) {
                fail(format!("`{a}` is text"));
                return;
            }
        }
        let class = text("kind");
        if let Some(c) = &class {
            if !CLASSES.contains(&c.as_str()) {
                fail(format!("kind {c:?}: one of {}", CLASSES.join(", ")));
                return;
            }
        }
        let int = |a: &str| -> Result<Option<i64>, String> {
            match t.get(a) {
                None => Ok(None),
                Some(v) => v
                    .as_i64()
                    .map(Some)
                    .ok_or_else(|| format!("`{a}` is a whole number")),
            }
        };
        let (min, max) = match (int("min"), int("max")) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(e), _) | (_, Err(e)) => {
                fail(e);
                return;
            }
        };
        let options: Vec<String> = match t.get("options") {
            None => Vec::new(),
            Some(Json::Array(a)) if a.iter().all(Json::is_string) && !a.is_empty() => a
                .iter()
                .map(|o| o.as_str().unwrap_or_default().to_string())
                .collect(),
            Some(_) => {
                fail("`options` is a list of text".into());
                return;
            }
        };
        let graduated = text("graduated");
        if let Some(g) = &graduated {
            if t.contains_key("value") {
                fail("a graduated key has no `value`".into());
                return;
            }
            if registry.get(g).is_none() {
                fail(format!("graduated: no card field {g}"));
                return;
            }
        }
        let (kind, value) = match t.get("value") {
            None if graduated.is_some() => (Kind::Int, None),
            None => {
                fail("no `value` (the default)".into());
                return;
            }
            Some(Json::Bool(b)) => (Kind::Bool, Some(Value::Bool(*b))),
            Some(Json::Number(n)) => match n.as_i64() {
                Some(i) => (Kind::Int, Some(Value::Int(i))),
                None => {
                    fail(format!("value {n}: a whole number"));
                    return;
                }
            },
            Some(Json::String(s)) => (Kind::Enum, Some(Value::Text(s.clone()))),
            Some(v @ Json::Object(_)) => match table_from_json(v) {
                Ok(rows) => (Kind::Table, Some(table_value(&rows))),
                Err(e) => {
                    fail(format!("value: {e}"));
                    return;
                }
            },
            Some(v) => {
                fail(format!(
                    "value {v}: a whole number, true or false, an option, or a table keyed by shape"
                ));
                return;
            }
        };
        if graduated.is_none() {
            if kind == Kind::Enum && options.is_empty() {
                fail("a text value needs `options`".into());
                return;
            }
            if kind != Kind::Enum && !options.is_empty() {
                fail("`options` only for a text value".into());
                return;
            }
            if kind != Kind::Int && (min.is_some() || max.is_some()) {
                fail("`min` and `max` only for a whole number".into());
                return;
            }
            if let (Some(a), Some(b)) = (min, max) {
                if a > b {
                    fail(format!("min {a} is above max {b}"));
                    return;
                }
            }
        }
        let key = Key {
            name: name.to_string(),
            kind,
            value: value.clone(),
            min,
            max,
            options,
            class,
            desc: text("desc"),
            graduated,
        };
        if let Some(v) = value {
            if let Err(e) = key.check(v) {
                fail(format!("value: {e}"));
                return;
            }
        }
        self.keys.insert(name.to_string(), key);
    }

    fn read_profile(
        &self,
        name: &str,
        file: &str,
        doc: &Json,
        registry: &Registry,
        diags: &mut Vec<Diagnostic>,
    ) -> Option<Profile> {
        let before = diags.len();
        let Some(top) = doc.as_object() else {
            diags.push(diag(file, "expected tables [profile], [tuning], [card]"));
            return None;
        };
        let mut p = Profile {
            name: name.to_string(),
            file: file.to_string(),
            ..Default::default()
        };
        for (table, body) in top {
            let Some(t) = body.as_object() else {
                diags.push(diag(file, format!("`{table}`: expected a table")));
                continue;
            };
            match table.as_str() {
                "profile" => match t.get("description") {
                    None => {}
                    Some(Json::String(s)) => p.description = Some(s.clone()),
                    Some(_) => diags.push(diag(file, "[profile] description is text")),
                },
                "tuning" => {
                    let mut flat = Vec::new();
                    // A table value is one leaf, not more keys.
                    let table = |k: &str| self.keys.get(k).is_some_and(|k| k.kind == Kind::Table);
                    flatten_until("", t, &mut flat, &table);
                    for (k, v) in flat {
                        match self.keys.get(&k) {
                            None => {
                                diags.push(diag(file, format!("[tuning] {k}: not in {COMMON}")))
                            }
                            Some(key) => match key.check_json(v) {
                                Ok(v) => {
                                    p.tuning.insert(k, v);
                                }
                                Err(e) => diags.push(diag(file, format!("[tuning] {k}: {e}"))),
                            },
                        }
                    }
                }
                "card" => {
                    let mut flat = Vec::new();
                    flatten("", t, &mut flat);
                    for (path, v) in flat {
                        let Some(field) = registry.get(&path) else {
                            diags.push(diag(file, format!("[card] {path}: no card field")));
                            continue;
                        };
                        let value = match v {
                            Json::Bool(b) => Value::Bool(*b),
                            Json::Number(n) if n.as_i64().is_some() => {
                                Value::Int(n.as_i64().unwrap_or_default())
                            }
                            Json::String(s) => Value::Text(s.clone()),
                            Json::Array(a) if a.iter().all(|x| x.as_i64().is_some()) => {
                                Value::Ints(a.iter().filter_map(Json::as_i64).collect())
                            }
                            other => {
                                diags.push(diag(
                                    file,
                                    format!("[card] {path}: {other} is not a card value"),
                                ));
                                continue;
                            }
                        };
                        match field.normalize(value) {
                            Ok(v) => {
                                p.card.insert(field.path.clone(), v);
                            }
                            Err(e) => diags.push(diag(file, format!("[card] {path}: {e}"))),
                        }
                    }
                }
                other => diags.push(diag(
                    file,
                    format!("unknown table [{other}] (a profile has [profile], [tuning], [card])"),
                )),
            }
        }
        (diags.len() == before).then_some(p)
    }

    /// Advice, not errors (`rbb bid check`): profile values equal to the
    /// common one (dead weight), and declared keys no rule in `modules`
    /// and no name in `engine_names` reads (a name ending in `.` reads
    /// every key under it).
    pub fn warnings(&self, modules: &[Module], engine_names: &[&str]) -> Vec<String> {
        let mut out = Vec::new();
        for p in self.profiles.values() {
            for (k, v) in &p.tuning {
                if self.keys.get(k).and_then(|key| key.value.as_ref()) == Some(v) {
                    out.push(format!("{}: [tuning] {k} equals the common value", p.file));
                }
            }
        }
        let read: std::collections::HashSet<&str> = modules
            .iter()
            .flat_map(|m| m.params.iter())
            .filter_map(|p| p.path.strip_prefix(PREFIX))
            .chain(engine_names.iter().copied())
            .collect();
        for (k, key) in &self.keys {
            let by_engine = engine_names
                .iter()
                .any(|n| n.ends_with('.') && k.starts_with(n));
            if key.graduated.is_none() && !read.contains(k.as_str()) && !by_engine {
                out.push(format!("tuning/{COMMON}: tuning.{k} is read by no rule"));
            }
        }
        out
    }
}

/// `t` written out to `(dotted path, leaf)`.
fn flatten<'a>(
    prefix: &str,
    t: &'a serde_json::Map<String, Json>,
    out: &mut Vec<(String, &'a Json)>,
) {
    flatten_until(prefix, t, out, &|_| false);
}

/// [`flatten`], keeping a table whole where `leaf` says its path is one.
fn flatten_until<'a>(
    prefix: &str,
    t: &'a serde_json::Map<String, Json>,
    out: &mut Vec<(String, &'a Json)>,
    leaf: &dyn Fn(&str) -> bool,
) {
    for (k, v) in t {
        let path = if prefix.is_empty() {
            k.clone()
        } else {
            format!("{prefix}.{k}")
        };
        match v.as_object() {
            Some(sub) if !leaf(&path) => flatten_until(&path, sub, out, leaf),
            _ => out.push((path, v)),
        }
    }
}

/// The row key of a table that applies to every shape without a row of its own.
pub const ANY_SHAPE: &str = "any";

/// One row of a table keyed by shape: the shape (spades, hearts,
/// diamonds, clubs), `None` for [`ANY_SHAPE`], and its numbers.
pub type TableRow = (Option<[u8; 4]>, Vec<i64>);

/// `"2-2-4-5"` as lengths (spades, hearts, diamonds, clubs; 13 cards).
pub fn parse_shape(text: &str) -> Option<[u8; 4]> {
    let parts: Vec<u8> = text
        .split('-')
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    let shape: [u8; 4] = parts.try_into().ok()?;
    (shape.iter().map(|&n| n as u32).sum::<u32>() == 13).then_some(shape)
}

fn shape_key(shape: Option<[u8; 4]>) -> String {
    match shape {
        Some([s, h, d, c]) => format!("{s}-{h}-{d}-{c}"),
        None => ANY_SHAPE.to_string(),
    }
}

/// A table as JSON reads it: `{"2-2-4-5": [738, 425], "any": [800, 400]}`.
fn table_from_json(v: &Json) -> Result<Vec<TableRow>, String> {
    let Some(t) = v.as_object() else {
        return Err(format!("expected a table keyed by shape, got {v}"));
    };
    if t.is_empty() {
        return Err("a table needs at least one row".into());
    }
    t.iter()
        .map(|(k, row)| {
            let shape = if k == ANY_SHAPE {
                None
            } else {
                Some(parse_shape(k).ok_or_else(|| {
                    format!("row {k:?}: a shape such as \"2-2-4-5\" (spades-hearts-diamonds-clubs, 13 cards) or \"{ANY_SHAPE}\"")
                })?)
            };
            let nums = row
                .as_array()
                .filter(|a| !a.is_empty())
                .and_then(|a| a.iter().map(Json::as_i64).collect::<Option<Vec<_>>>())
                .ok_or_else(|| format!("row {k:?}: a list of whole numbers"))?;
            Ok((shape, nums))
        })
        .collect()
}

/// A table's value as a card value holds it: [`Value::Ints`], each row
/// written as its shape code (`-1` for [`ANY_SHAPE`], else the lengths
/// as base-14 digits), its length, then its numbers. [`table_rows`] reads
/// it back.
pub fn table_value(rows: &[TableRow]) -> Value {
    let mut out = Vec::new();
    for (shape, nums) in rows {
        out.push(match shape {
            Some(s) => s.iter().fold(0i64, |a, &n| a * 14 + n as i64),
            None => -1,
        });
        out.push(nums.len() as i64);
        out.extend(nums);
    }
    Value::Ints(out)
}

/// The rows of a table value ([`table_value`]); `None` if `ints` is not one.
pub fn table_rows(ints: &[i64]) -> Option<Vec<TableRow>> {
    let mut rows = Vec::new();
    let mut i = 0;
    while i < ints.len() {
        let code = ints[i];
        let n = usize::try_from(*ints.get(i + 1)?).ok()?;
        let nums = ints.get(i + 2..i + 2 + n)?.to_vec();
        let shape = if code == -1 {
            None
        } else {
            let mut s = [0u8; 4];
            let mut c = code;
            for slot in s.iter_mut().rev() {
                *slot = u8::try_from(c.rem_euclid(14)).ok()?;
                c = c.div_euclid(14);
            }
            if c != 0 || s.iter().map(|&n| n as u32).sum::<u32>() != 13 {
                return None;
            }
            Some(s)
        };
        if nums.is_empty() {
            return None;
        }
        rows.push((shape, nums));
        i += 2 + n;
    }
    (!rows.is_empty()).then_some(rows)
}

/// A table value as JSON (`rbb tuning show --json`): `{"2-2-4-5": [...], "any": [...]}`.
pub fn table_json(ints: &[i64]) -> Json {
    Json::Object(
        table_rows(ints)
            .unwrap_or_default()
            .into_iter()
            .map(|(s, nums)| (shape_key(s), Json::from(nums)))
            .collect(),
    )
}

/// The tuning files of the rule set in `dir` (`tuning/common.toml` and
/// `tuning/<profile>.toml`), checked against `registry`. A directory
/// without `tuning/` has an empty set.
pub fn load(dir: &Path, registry: &Registry) -> Result<TuningSet, Vec<Diagnostic>> {
    let tdir = dir.join(DIR);
    if !tdir.is_dir() {
        return Ok(TuningSet::default());
    }
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&tdir)
        .map_err(|e| vec![diag(&tdir.display().to_string(), e.to_string())])?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "toml"))
        .collect();
    files.sort();
    let mut texts = Vec::new();
    for f in &files {
        let name = f.display().to_string();
        let text = std::fs::read_to_string(f).map_err(|e| vec![diag(&name, e.to_string())])?;
        let stem = f
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        texts.push((stem, name, text));
    }
    let common = texts
        .iter()
        .find(|(s, _, _)| format!("{s}.toml") == COMMON)
        .map(|(_, n, t)| (n.as_str(), t.as_str()));
    let profiles: Vec<(&str, &str, &str)> = texts
        .iter()
        .filter(|(s, _, _)| format!("{s}.toml") != COMMON)
        .map(|(s, n, t)| (s.as_str(), n.as_str(), t.as_str()))
        .collect();
    let mut set = TuningSet::from_sources(common, &profiles, registry)?;
    set.present = true;
    Ok(set)
}

/// What a module says about tuning, checked against `tuning`: a
/// `tuning.*` param names a declared key, is not graduated and has no
/// `default`; a `priority <name>` names a param of the module holding a
/// whole number (an int card field or an int tuning value).
pub fn check_module(module: &Module, registry: &Registry, tuning: &TuningSet) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    let mut report = |line: usize, message: String| {
        diags.push(Diagnostic {
            file: module.file.clone(),
            line,
            col: 0,
            message,
        })
    };
    for p in &module.params {
        if !p.path.starts_with(PREFIX) {
            continue;
        }
        if p.default.is_some() {
            report(
                p.line,
                format!(
                    "param {}: a tuning value takes no `default` (its default is in tuning/{COMMON})",
                    p.name
                ),
            );
        }
        match tuning.key(&p.path) {
            None if !tuning.present => report(
                p.line,
                format!(
                    "param {}: unknown tuning value `{}` (these rules have no tuning/{COMMON})",
                    p.name, p.path
                ),
            ),
            None => report(
                p.line,
                format!(
                    "param {}: unknown tuning value `{}` (not in tuning/{COMMON})",
                    p.name, p.path
                ),
            ),
            Some(Key {
                kind: Kind::Table,
                ..
            }) => report(
                p.line,
                format!(
                    "param {}: `{}` is a table, which the engine reads by name (`hand_quality(<name>)`), not a param",
                    p.name, p.path
                ),
            ),
            Some(Key {
                graduated: Some(g), ..
            }) => report(
                p.line,
                format!(
                    "param {}: `{}` is now the card setting `{g}`",
                    p.name, p.path
                ),
            ),
            Some(_) => {}
        }
    }
    let int_param = |name: &str| -> Result<(), String> {
        let p = module
            .params
            .iter()
            .find(|p| p.name == name)
            .ok_or_else(|| format!("`priority {name}`: no param {name} in this module"))?;
        let int = match p.path.strip_prefix(PREFIX) {
            Some(_) => tuning.key(&p.path).is_some_and(|k| k.kind == Kind::Int),
            None => registry
                .get(&p.path)
                .is_some_and(|f| f.kind == bridge_card::FieldKind::Int),
        };
        if int {
            Ok(())
        } else {
            Err(format!(
                "`priority {name}`: param {name} ({}) is not a whole number",
                p.path
            ))
        }
    };
    fn walk(c: &Context, f: &mut dyn FnMut(usize, &str)) {
        for r in &c.rules {
            if let Some(n) = &r.priority_param {
                f(r.line, n);
            }
        }
        for child in &c.contexts {
            walk(child, f);
        }
    }
    let mut found = Vec::new();
    for c in &module.contexts {
        walk(c, &mut |line, n| found.push((line, n.to_string())));
    }
    for (line, n) in found {
        if let Err(e) = int_param(&n) {
            report(line, e);
        }
    }
    diags
}

/// Whether a module uses what rule language 3 added: a `tuning.*` param or
/// a `priority <name>` (the line of the first such use).
pub fn language_3_use(module: &Module) -> Option<(usize, String)> {
    if let Some(p) = module.params.iter().find(|p| p.path.starts_with(PREFIX)) {
        return Some((p.line, format!("`param {} = {}`", p.name, p.path)));
    }
    fn walk(c: &Context) -> Option<(usize, String)> {
        for r in &c.rules {
            if let Some(n) = &r.priority_param {
                return Some((r.line, format!("`priority {n}`")));
            }
        }
        c.contexts.iter().find_map(walk)
    }
    module.contexts.iter().find_map(walk)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reg() -> &'static Registry {
        crate::test_vocabulary().registry()
    }

    const COMMON_TOML: &str = r#"
[rebids]
"jump.min" = { value = 19, min = 15, max = 22, kind = "agreement", desc = "jump from" }
"jump.rank" = { value = 0, min = -5, max = 5, kind = "switch" }
[preempts]
weak_two.jack_rule = { value = true, kind = "switch" }
"style" = { value = "plain", options = ["plain", "fancy"] }
"#;

    fn set(profiles: &[(&str, &str, &str)]) -> Result<TuningSet, Vec<Diagnostic>> {
        TuningSet::from_sources(Some(("common.toml", COMMON_TOML)), profiles, reg())
    }

    #[test]
    fn reads_common_and_profiles() {
        let s = set(&[(
            "bba",
            "bba.toml",
            "[profile]\ndescription = \"BBA\"\n[tuning]\n\"rebids.jump.min\" = 18\npreempts.style = \"fancy\"\n",
        )])
        .unwrap();
        assert_eq!(s.keys.len(), 4);
        let k = s.key("tuning.rebids.jump.min").unwrap();
        assert_eq!((k.kind, k.value.clone()), (Kind::Int, Some(Value::Int(19))));
        // An unquoted dotted name is nested tables: flattened to the same key.
        assert_eq!(
            s.key("preempts.weak_two.jack_rule").unwrap().kind,
            Kind::Bool
        );
        let p = &s.profiles["bba"];
        assert_eq!(p.description.as_deref(), Some("BBA"));
        assert_eq!(p.tuning["rebids.jump.min"], Value::Int(18));
        assert_eq!(p.tuning["preempts.style"], Value::Text("fancy".into()));
    }

    #[test]
    fn refuses_bad_files() {
        let bad = |common: &str| {
            TuningSet::from_sources(Some(("common.toml", common)), &[], reg())
                .unwrap_err()
                .iter()
                .map(|d| d.message.clone())
                .collect::<Vec<_>>()
                .join("; ")
        };
        assert!(bad("[a]\nx = { min = 1 }").contains("no `value`"));
        assert!(bad("[a]\nx = { value = 1, colour = 2 }").contains("unknown attribute"));
        assert!(bad("[a]\nx = { value = 9, max = 5 }").contains("outside"));
        assert!(bad("[a]\nx = { value = \"q\", options = [\"a\"] }").contains("not an option"));
        assert!(bad("[a]\nx = { value = \"q\" }").contains("needs `options`"));
        assert!(bad("[profile]\nx = { value = 1 }").contains("belongs in a profile"));
        assert!(bad("[a]\nx = { value = 1, kind = \"vibe\" }").contains("kind"));
        let prof = |text: &str| {
            set(&[("p", "p.toml", text)])
                .unwrap_err()
                .iter()
                .map(|d| d.message.clone())
                .collect::<Vec<_>>()
                .join("; ")
        };
        assert!(prof("[tuning]\n\"rebids.nope\" = 1").contains("not in common.toml"));
        assert!(prof("[tuning]\n\"rebids.jump.min\" = 30").contains("outside"));
        assert!(prof("[tuning]\n\"rebids.jump.min\" = true").contains("expected int"));
        assert!(prof("[extra]\na = 1").contains("unknown table"));
        assert!(prof("[card]\n\"no.such.field\" = true").contains("no card field"));
    }

    #[test]
    fn graduated_keys_are_tombstones() {
        let path = reg().fields()[0].path.clone();
        let common = format!("[a]\nx = {{ graduated = \"{path}\" }}\n");
        let s = TuningSet::from_sources(Some(("common.toml", &common)), &[], reg()).unwrap();
        let k = s.key("tuning.a.x").unwrap();
        assert!(k.parse_text("1").unwrap_err().contains(&path));
        let m = crate::parse("module t \"t\"\n  param x = tuning.a.x\n", "t.bid").unwrap();
        let d = check_module(&m, reg(), &s);
        assert!(d[0].message.contains("now the card setting"), "{d:?}");
    }

    #[test]
    fn checks_params_and_priority() {
        let s = set(&[]).unwrap();
        let src = "module t \"t\"\n  param j = tuning.rebids.jump.min\n  param r = tuning.rebids.jump.rank\n  param b = tuning.preempts.weak_two.jack_rule\n\nafter 1N (P)\n  2C \"x\" shows hcp>=j\n    priority r\n";
        let m = crate::parse(src, "t.bid").unwrap();
        assert_eq!(m.contexts[0].rules[0].priority_param.as_deref(), Some("r"));
        assert!(check_module(&m, reg(), &s).is_empty());
        assert!(language_3_use(&m).is_some());
        let bad = "module t \"t\"\n  param j = tuning.rebids.nope\n  param b = tuning.preempts.weak_two.jack_rule\n  param d = tuning.rebids.jump.min default 3\n\nafter 1N (P)\n  2C \"x\" shows hcp>=0\n    priority b\n  2D \"y\" shows hcp>=0\n    priority zz\n";
        let m = crate::parse(bad, "t.bid").unwrap();
        let d: Vec<String> = check_module(&m, reg(), &s)
            .into_iter()
            .map(|d| d.message)
            .collect();
        assert_eq!(d.len(), 4, "{d:?}");
        assert!(d[0].contains("unknown tuning value"));
        assert!(d[1].contains("no `default`"));
        assert!(d[2].contains("not a whole number"));
        assert!(d[3].contains("no param zz"));
        // Without tuning files, every tuning read is refused.
        let m = crate::parse(src, "t.bid").unwrap();
        let d = check_module(&m, reg(), &TuningSet::empty());
        assert!(d[0].message.contains("no tuning/common.toml"), "{d:?}");
    }

    #[test]
    fn tables_keyed_by_shape() {
        let common = format!(
            "{COMMON_TOML}[valuation]\n\"fit.x\" = {{ value = {{ any = [800, 400, 300] }}, desc = \"a fit\" }}\n"
        );
        let prof =
            "[tuning.\"valuation.fit.x\"]\n\"2-2-4-5\" = [738, 425, -18]\nany = [800, 400]\n";
        let s = TuningSet::from_sources(
            Some(("common.toml", &common)),
            &[("bba", "bba.toml", prof)],
            reg(),
        )
        .unwrap();
        let k = s.key("valuation.fit.x").unwrap();
        assert_eq!(k.kind, Kind::Table);
        let Some(Value::Ints(l)) = &k.value else {
            panic!("{k:?}")
        };
        assert_eq!(table_rows(l), Some(vec![(None, vec![800, 400, 300])]));
        let Value::Ints(l) = &s.profiles["bba"].tuning["valuation.fit.x"] else {
            panic!()
        };
        let rows = table_rows(l).unwrap();
        assert!(rows.contains(&(Some([2, 2, 4, 5]), vec![738, 425, -18])));
        assert!(rows.contains(&(None, vec![800, 400])));
        assert_eq!(
            table_json(l),
            serde_json::json!({"2-2-4-5": [738, 425, -18], "any": [800, 400]})
        );
        // --set reads an inline table.
        assert_eq!(
            k.parse_text("{ \"3-3-3-4\" = [1, 2] }").unwrap(),
            table_value(&[(Some([3, 3, 3, 4]), vec![1, 2])])
        );
        assert!(k.parse_text("[1, 2]").is_err());
        let bad = |row: &str| {
            let c = format!("[a]\nx = {{ value = {{ {row} }} }}\n");
            TuningSet::from_sources(Some(("common.toml", &c)), &[], reg())
                .unwrap_err()
                .iter()
                .map(|d| d.message.clone())
                .collect::<Vec<_>>()
                .join("; ")
        };
        assert!(bad("\"2-2-4-4\" = [1]").contains("13 cards"));
        assert!(bad("any = []").contains("list of whole numbers"));
        assert!(bad("any = [1.5]").contains("list of whole numbers"));
        // A table is the engine's to read, not a param's.
        let m = crate::parse(
            "module t \"t\"\n  param f = tuning.valuation.fit.x\n",
            "t.bid",
        )
        .unwrap();
        let d = check_module(&m, reg(), &s);
        assert!(d[0].message.contains("is a table"), "{d:?}");
    }

    #[test]
    fn snapshot_form_reads_the_same() {
        let toml_set = set(&[("bba", "bba.toml", "[tuning]\n\"rebids.jump.min\" = 18\n")]).unwrap();
        let common: Json = toml::from_str(COMMON_TOML).unwrap();
        let doc = serde_json::json!({
            "tuning": {
                "common": common,
                "profiles": {"bba": {"tuning": {"rebids.jump.min": 18}}}
            }
        });
        let snap = TuningSet::from_snapshot(&doc, "pack.json", reg()).unwrap();
        assert_eq!(snap.keys, toml_set.keys);
        assert_eq!(snap.profiles["bba"].tuning, toml_set.profiles["bba"].tuning);
        assert!(
            !TuningSet::from_snapshot(&serde_json::json!({}), "p", reg())
                .unwrap()
                .present
        );
    }
}
