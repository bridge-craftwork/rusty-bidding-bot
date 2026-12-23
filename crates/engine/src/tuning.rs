//! Which tuning profile a side plays, and the values it reads
//! (docs/CONTRACT.md, "Tuning").
//!
//! The files are parsed and checked by `bidspec::tuning`; a rule set
//! carries them as `RuleSet::tuning`. Per side:
//!
//! - **the profile**, first match wins: an explicit choice (`--tuning P`,
//!   `--set tuning=P`, a `.test` card line's `tuning=P`, WASM's
//!   `cards.tuning`); the card's own `metadata.tuning`; during the
//!   migration, `general.system = brill`, else `general.style = bba | gib |
//!   standard` as the card sets it (a card that leaves the style unset
//!   selects no profile and plays `common.toml`, as it reads no style
//!   branch today), when the rules have a profile of that name; else none (`common.toml` alone);
//! - **a value**: `common.toml`, then the profile's `[tuning]`, then
//!   `--set tuning.<key>=v`;
//! - **a card field**: its default, then the profile's `[card]` (only where
//!   the card leaves the field unset), then the card's own value, then
//!   `--set <path>=v`.

use std::collections::BTreeMap;

use bridge_card::{Card, Value};

pub use bidspec::tuning::{Key, Kind, Profile, TuningSet, NONE, PREFIX};

/// The tuning names the engine reads itself (not through a rule's `param`),
/// without the `tuning.` prefix. Where the rules' `common.toml` does not
/// declare one, the engine's built-in behaviour applies.
pub const ENGINE_TUNING: &[&str] = &[
    NT_LENGTH_POINTS,
    GAME_MP,
    GAME_IMPS_NONVUL,
    GAME_IMPS_VUL,
    INVITE_MP,
    INVITE_IMPS_NONVUL,
    INVITE_IMPS_VUL,
    SLAM_POINTS,
    POWER_MAJORITY,
    HAND_QUALITY_ACE,
    HAND_QUALITY_KING,
    HAND_QUALITY_QUEEN,
    HAND_QUALITY_JACK,
    HAND_QUALITY_TEN,
    HAND_QUALITY_NINE,
    HAND_QUALITY_LENGTH,
    HAND_QUALITY_LENGTH_HONOURS,
    HAND_QUALITY_UNGUARDED,
    GOOD_MP,
    GOOD_IMPS_NONVUL,
    GOOD_IMPS_VUL,
    COMPETE_ENFORCE,
    COMPETE_HCP_PER_TRICK,
    COMPETE_SPREAD,
    COMPETE_MARGIN,
    COMPETE_LEAVE_TO_PARTNER,
    COMPETE_P_PARTSCORE,
    COMPETE_P_HIGH,
    ASK_TOP_SLICES,
    SLAM_ODDS,
    SLAM_WORTH,
    SLAM_MAKE,
    SLAM_MAKE_M2,
    SLAM_MAKE_M1,
    SLAM_MAKE_M0,
    SLAM_MAKE_P1,
    PLACE_TIE,
    PLACE_ASK_MARGIN,
    PLACE_ASK_DEPTH,
    PLACE_ASK_DEPTH_LEVEL,
];

/// `we.compete` (docs/phase-b/we-compete.md; Rick 2026-12-10). `enforce`
/// (a yes/no): the engine acts on the answer in every `compete when` scope;
/// off, shadow mode (reported only). The trick model, version 0: HCP of
/// power a trick, hundredths (300); the spread of the trick split,
/// hundredths of a trick (125); act's margin over stop (0) and, in the
/// direct seat with partner to call, `leave_to_partner` added to it (0);
/// their chance of doubling a failing contract of ours, percent, below the
/// five level (30) and from it (50). Without the keys, those values.
pub const COMPETE_ENFORCE: &str = "compete.enforce";
pub const COMPETE_HCP_PER_TRICK: &str = "compete.hcp_per_trick";
pub const COMPETE_SPREAD: &str = "compete.spread";
pub const COMPETE_MARGIN: &str = "compete.margin";
pub const COMPETE_LEAVE_TO_PARTNER: &str = "compete.leave_to_partner";
pub const COMPETE_P_PARTSCORE: &str = "compete.p_partscore";
pub const COMPETE_P_HIGH: &str = "compete.p_high";

/// `slam.odds` (an enum, `table` or `counter`): where Layer 1's chances of twelve and thirteen
/// tricks (`we.slam`, `we.grand`, `we.worth_*`) come from: the table of double-dummy counts, or
/// the trick counter (`tricks::odds`, docs/TRICK-COUNTER.md section 13). Without the key,
/// `table`.
pub const SLAM_ODDS: &str = "slam.odds";

/// `slam.worth` (an enum, `break_even` or `menu`): how Layer 2 (`we.worth_yes / ask / try`)
/// decides: the break-even `p* = L / (L + (1 - c) G)` of the level over the one below
/// (`slam::worth`), or the menu's expected value over the trick distribution
/// (`menu::worth`, docs/TRICK-COUNTER.md section 14). Without the key, `break_even`.
pub const SLAM_WORTH: &str = "slam.worth";

/// `slam.make` (an enum, `dd` or `played`): whether the slam and grand chances Layer 1 forms
/// (`we.slam`, `we.grand`, `we.worth_*`, the ask's expected value) are double-dummy chances
/// (`dd`, today) or chances that the contract makes as played, a double-dummy margin turned
/// into a make rate by `slam.make_rate.*` (`played`; `slam::MakeRates`, docs/TRICK-COUNTER.md
/// section 18). Without the key, `dd`.
pub const SLAM_MAKE: &str = "slam.make";
/// `slam.make_rate.m2`, `.m1`, `.m0`, `.p1` (percent): the chance a slam or grand makes as played
/// when double dummy takes two or more tricks too few (`m2`), one too few (`m1`), exactly enough
/// (`m0`) or one more than enough (`p1`); two or more more always makes. Read only under
/// `slam.make = played`. Without the keys, 5, 21, 84 and 97 (experts).
pub const SLAM_MAKE_M2: &str = "slam.make_rate.m2";
pub const SLAM_MAKE_M1: &str = "slam.make_rate.m1";
pub const SLAM_MAKE_M0: &str = "slam.make_rate.m0";
pub const SLAM_MAKE_P1: &str = "slam.make_rate.p1";

/// `slam.place.tie` and `slam.place.ask_margin` (hundredths of an IMP; docs/PRIMITIVES.md 5.6):
/// the contracts `we.place` counts as equal to the best, and what an ask must gain over the
/// best contract now for `we.worth_ask(<word>)`. Below zero a relay goes on at a small loss.
/// At matchpoints ten IMPs are one board (`place::threshold`): 30 is 0.30 IMP, or 3 boards in
/// a hundred. Without the keys, 30 and 0.
pub const PLACE_TIE: &str = "slam.place.tie";
pub const PLACE_ASK_MARGIN: &str = "slam.place.ask_margin";

/// `slam.place.ask_depth`: how many questions of a relay `we.worth_ask(<word>)` looks ahead, the
/// one it is asked about included. At 1, and without the key, every answer is settled by the
/// best contract after it; above, by the next question where that promises more.
pub const PLACE_ASK_DEPTH: &str = "slam.place.ask_depth";

/// `slam.place.ask_depth_level`: it looks further than one question only when the best contract
/// now is at this level or higher (6: a slam already). At 1, and without the key, always.
pub const PLACE_ASK_DEPTH_LEVEL: &str = "slam.place.ask_depth_level";

/// `reading.ask_top_slices` (an enum, `deny` or `skip`): whether a
/// forcing artificial call with no strength top of its own (NMF, fourth
/// suit forcing, Stayman, a transfer) takes the negative inference of the
/// outranking rules that only cap it, those needing more strength than the
/// call and having no top ("would have bid slam": Gerber, 6NT). Shape and
/// band denials are always taken. Without the key, `deny`: every denial
/// (docs/JUDGMENT-LAYER.md §4, "Asks and top slices").
pub const ASK_TOP_SLICES: &str = "reading.ask_top_slices";

/// Does `tuning` set `reading.ask_top_slices = skip`?
pub fn ask_top_slices_skipped(tuning: &SideTuning) -> bool {
    matches!(tuning.get(ASK_TOP_SLICES), Some(Value::Text(s)) if s == "skip")
}

/// The kind the engine reads an engine tuning name as: a yes/no for
/// `compete.enforce`, `deny` or `skip` for `reading.ask_top_slices`, a
/// whole number for the rest.
pub fn engine_kind(name: &str) -> Kind {
    match name {
        COMPETE_ENFORCE => Kind::Bool,
        ASK_TOP_SLICES | SLAM_ODDS | SLAM_WORTH | SLAM_MAKE => Kind::Enum,
        _ => Kind::Int,
    }
}

/// Total points in notrump count length from this length (0: none).
/// Without the key, the built-in rule: 4, or 0 under `general.style = bba`.
pub const NT_LENGTH_POINTS: &str = "valuation.nt_length_points";

/// The combined total points the strength bands put game at
/// (`strength=game`; slam stays at 33), by scoring and the bidder's
/// vulnerability. Without the keys, 25 for all three.
pub const GAME_MP: &str = "valuation.game_points.mp";
pub const GAME_IMPS_NONVUL: &str = "valuation.game_points.imps_nonvul";
pub const GAME_IMPS_VUL: &str = "valuation.game_points.imps_vul";

/// The combined total points from which a hand invites game rather than
/// signing off (the bottom of `strength=invite`), by scoring and the
/// bidder's vulnerability. Without the keys, 25 for all three: the top
/// of the sign-off band is one below it.
pub const INVITE_MP: &str = "valuation.invite_points.mp";
pub const INVITE_IMPS_NONVUL: &str = "valuation.invite_points.imps_nonvul";
pub const INVITE_IMPS_VUL: &str = "valuation.invite_points.imps_vul";

/// The combined total points the strength bands put a small slam at
/// (`strength=slam`, the top of `slam_invite`): one slam value for the
/// engine and the rules (Rick, 2026-12-09, ruling c). Without the key, 33.
pub const SLAM_POINTS: &str = "valuation.slam_points";

/// The combined strength at which one side owns the hand (`power is
/// ours`; Rick 2026-12-10). Without the key, 21.
pub const POWER_MAJORITY: &str = "valuation.power_majority";
/// Hand quality (`hand_quality`, `good_hand`; `facts::HandQuality`), in
/// hundredths of a point: each honour's deviation from 4-3-2-1, a ten and
/// a nine with an honour or four cards in the suit, a card beyond four,
/// an unguarded honour (Rick 2026-12-10, ruling d). Without the keys, the
/// double-dummy fit: A +8, K -9, Q -7, J +8, ten +37, nine +18, length
/// +25, unguarded -36.
pub const HAND_QUALITY_ACE: &str = "valuation.hand_quality.ace";
pub const HAND_QUALITY_KING: &str = "valuation.hand_quality.king";
pub const HAND_QUALITY_QUEEN: &str = "valuation.hand_quality.queen";
pub const HAND_QUALITY_JACK: &str = "valuation.hand_quality.jack";
pub const HAND_QUALITY_TEN: &str = "valuation.hand_quality.ten";
pub const HAND_QUALITY_NINE: &str = "valuation.hand_quality.nine";
pub const HAND_QUALITY_LENGTH: &str = "valuation.hand_quality.length";
/// Added per card beyond four in a suit with two of A, K, Q (0 by default).
pub const HAND_QUALITY_LENGTH_HONOURS: &str = "valuation.hand_quality.length_honours";
pub const HAND_QUALITY_UNGUARDED: &str = "valuation.hand_quality.unguarded";

/// `good_hand`: hand quality at or above this cut, by scoring and the bidder's
/// vulnerability. Without the keys, 60, 32 and -11 (game break-even for a
/// 16 opposite 8-9 at double dummy).
pub const GOOD_MP: &str = "valuation.good_hand.mp";
pub const GOOD_IMPS_NONVUL: &str = "valuation.good_hand.imps_nonvul";
pub const GOOD_IMPS_VUL: &str = "valuation.good_hand.imps_vul";

/// Fitted counts (`hand_quality(<name>)`; `facts::FittedTable`): every
/// table under this prefix, `tuning.valuation.hand_quality.fitted.<name>`,
/// keyed by shape. A row is the threshold, then weights in hundredths for
/// aces, kings, queens, jacks, tens, a spade and a heart holding of two or
/// fewer cards without the ace or king, the shapes 4-3-3-3, 4-4-3-2,
/// 5-3-3-2 and 5-4-2-2, a five-card or longer minor, each doubleton, each
/// singleton and each void; weights left off are 0. The shape's own row
/// counts, else the `any` row. The engine reads them by name; a rule set
/// that declares none has none.
pub const FITTED_PREFIX: &str = "valuation.hand_quality.fitted.";

/// The most numbers a fitted row holds: the threshold and 15 weights.
pub const FITTED_ROW_MAX: usize = 16;

/// A side's explicit tuning choice: the profile it names, and values set
/// over it (`--set tuning.<key>=v`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct TuningChoice {
    /// `None`: the card chooses (`metadata.tuning`, then the old
    /// selectors). `Some("none")`: `common.toml` alone.
    pub profile: Option<String>,
    /// `(key without the prefix, value as written)`, in order; a later one
    /// wins.
    pub overrides: Vec<(String, String)>,
}

impl TuningChoice {
    /// A choice naming `profile`.
    pub fn profile(profile: impl Into<String>) -> TuningChoice {
        TuningChoice {
            profile: Some(profile.into()),
            overrides: Vec::new(),
        }
    }

    /// Take `change` when it is a tuning change (`tuning=P`,
    /// `tuning.<key>=v`): true when taken, false for a card change.
    pub fn take(&mut self, change: &str) -> bool {
        let Some((path, value)) = change.split_once('=') else {
            return false;
        };
        let path = path.trim();
        if path == "tuning" {
            self.profile = Some(value.trim().to_string());
            true
        } else if let Some(key) = path.strip_prefix(PREFIX) {
            self.overrides
                .push((key.to_string(), value.trim().to_string()));
            true
        } else {
            false
        }
    }

    /// No explicit profile and no values set.
    pub fn is_empty(&self) -> bool {
        self.profile.is_none() && self.overrides.is_empty()
    }
}

/// Split `changes` (`--set` and the like) into the tuning choice they make
/// (`tuning=P`, `tuning.<key>=v`) and the card changes (everything else),
/// in order.
pub fn split_changes<S: AsRef<str>>(changes: &[S]) -> (TuningChoice, Vec<String>) {
    let mut choice = TuningChoice::default();
    let mut card = Vec::new();
    for c in changes {
        let c = c.as_ref();
        if !choice.take(c) {
            card.push(c.to_string());
        }
    }
    (choice, card)
}

/// Make `changes` (`--set` words): the tuning ones to `choice`, the rest to
/// `card` (`Card::apply_change`).
pub fn apply_changes<S: AsRef<str>>(
    card: &mut Card,
    choice: &mut TuningChoice,
    changes: &[S],
) -> Result<(), String> {
    for c in changes {
        let c = c.as_ref();
        if !choice.take(c) {
            card.apply_change(c).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// How a side's profile was chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChosenBy {
    /// `--tuning`, `--set tuning=`, a `.test` word, WASM `cards.tuning`.
    Explicit,
    /// The card's `metadata.tuning`.
    Card,
    /// The old selector: `general.style` or `general.system`.
    Legacy,
    /// Nothing chose one.
    Default,
}

/// Where a value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Common,
    Profile,
    Set,
}

/// What one side plays: the profile, and every value, resolved.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SideTuning {
    /// The profile, `None` for `common.toml` alone.
    pub profile: Option<String>,
    pub chosen_by: Option<ChosenBy>,
    /// Every declared (not graduated) key's value, by name without the
    /// prefix, with where it came from.
    pub values: BTreeMap<String, (Value, Origin)>,
    /// The card fields the profile's `[card]` filled in.
    pub card_filled: Vec<String>,
}

impl SideTuning {
    /// The value of `name` (with or without the `tuning.` prefix).
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.values
            .get(name.strip_prefix(PREFIX).unwrap_or(name))
            .map(|(v, _)| v)
    }

    /// The profile's name, `none` for none.
    pub fn profile_name(&self) -> &str {
        self.profile.as_deref().unwrap_or(NONE)
    }
}

fn unknown_profile(set: &TuningSet, name: &str, by: &str) -> String {
    let names = set.profile_names();
    format!(
        "tuning: no profile {name:?} ({by}; {})",
        if names.is_empty() {
            "these rules have none".to_string()
        } else {
            format!("profiles: {}", names.join(", "))
        }
    )
}

/// The profile `card` and `choice` select in `set`, and how.
pub fn select_profile(
    set: &TuningSet,
    card: &Card,
    choice: &TuningChoice,
) -> Result<(Option<String>, ChosenBy), String> {
    let named = |name: &str, by: &str, how: ChosenBy| {
        if name == NONE {
            Ok((None, how))
        } else if set.profiles.contains_key(name) {
            Ok((Some(name.to_string()), how))
        } else {
            Err(unknown_profile(set, name, by))
        }
    };
    if let Some(p) = &choice.profile {
        return named(p, "chosen", ChosenBy::Explicit);
    }
    match card.metadata.other.get("tuning") {
        Some(serde_json::Value::String(p)) => {
            return named(p, "the card's metadata.tuning", ChosenBy::Card)
        }
        Some(v) => {
            return Err(format!(
                "tuning: the card's metadata.tuning is {v}, expected a profile name"
            ))
        }
        None => {}
    }
    // The old selectors, while the rules still read them (migration): a
    // profile of that name when the rules have one.
    let text = |path: &str| match card.effective(path) {
        Some(Value::Text(s)) => Some(s.as_str()),
        _ => None,
    };
    // `general.system = brill` first: the Brill card leaves `general.style`
    // at its default, `standard`, which every card reads as today.
    let legacy = match (text("general.system"), text("general.style")) {
        (Some("brill"), _) => Some("brill"),
        (_, Some(s @ ("bba" | "gib" | "standard"))) => Some(s),
        _ => None,
    };
    if let Some(p) = legacy.filter(|p| set.profiles.contains_key(*p)) {
        return Ok((Some(p.to_string()), ChosenBy::Legacy));
    }
    Ok((None, ChosenBy::Default))
}

/// Resolve one side: its profile, its values (common < profile < set), and
/// its card with the profile's `[card]` filled in where the card is silent.
pub fn resolve(
    set: &TuningSet,
    card: &Card,
    choice: &TuningChoice,
) -> Result<(Card, SideTuning), String> {
    let (profile, chosen_by) = select_profile(set, card, choice)?;
    let mut values = BTreeMap::new();
    for (name, key) in &set.keys {
        if let Some(v) = &key.value {
            values.insert(name.clone(), (v.clone(), Origin::Common));
        }
    }
    let prof = profile.as_ref().and_then(|p| set.profiles.get(p));
    if let Some(p) = prof {
        for (k, v) in &p.tuning {
            values.insert(k.clone(), (v.clone(), Origin::Profile));
        }
    }
    for (k, text) in &choice.overrides {
        let key = set.keys.get(k).ok_or_else(|| {
            format!(
                "tuning.{k}: no such tuning value{}",
                if set.present {
                    ""
                } else {
                    " (these rules have no tuning/common.toml)"
                }
            )
        })?;
        let v = key
            .parse_text(text)
            .map_err(|e| format!("tuning.{k}: {e}"))?;
        values.insert(k.clone(), (v, Origin::Set));
    }
    let mut card = card.clone();
    let mut card_filled = Vec::new();
    if let Some(p) = prof {
        for (path, v) in &p.card {
            if card.get(path).is_none() {
                card.set(path, v.clone())
                    .map_err(|e| format!("tuning profile {}: [card] {path}: {e}", p.name))?;
                card_filled.push(path.clone());
            }
        }
    }
    Ok((
        card,
        SideTuning {
            profile,
            chosen_by: Some(chosen_by),
            values,
            card_filled,
        },
    ))
}

/// A module param's value as an explanation prints it (`Eval::interpolate`
/// prints numbers only): a tuning value from `tuning`, a card field from
/// `card`, else the param's `default`. For texts read without an auction,
/// such as the conventions reference (`bidspec::reference::entries_filled`).
pub fn param_text(p: &bidspec::ast::Param, card: &Card, tuning: &SideTuning) -> Option<String> {
    let v = if p.path.starts_with(PREFIX) {
        tuning.get(&p.path).cloned()
    } else {
        card.effective(&p.path)
            .cloned()
            .or_else(|| match &p.default {
                Some(bidspec::ast::Literal::Int(n)) => Some(Value::Int(*n)),
                _ => None,
            })
    };
    match v {
        Some(Value::Int(n)) => Some(n.to_string()),
        _ => None,
    }
}

/// Check the engine's own tuning names in `set`: each one declared must be
/// of the kind the engine reads. (A missing one is not an error: the
/// built-in behaviour applies.)
pub fn check_engine_names(set: &TuningSet) -> Vec<String> {
    let mut out = Vec::new();
    for (name, k) in set.keys.range(FITTED_PREFIX.to_string()..) {
        if !name.starts_with(FITTED_PREFIX) {
            break;
        }
        let rows = match (&k.kind, &k.value) {
            (Kind::Table, Some(Value::Ints(l))) => bidspec::tuning::table_rows(l),
            _ => None,
        };
        match rows {
            None if k.graduated.is_none() => out.push(format!(
                "tuning/common.toml: tuning.{name} is read by the engine as a fitted table keyed by shape, not {}",
                k.kind.as_str()
            )),
            Some(rows) if rows.iter().any(|(_, r)| r.len() > FITTED_ROW_MAX) => out.push(format!(
                "tuning/common.toml: tuning.{name}: a fitted row holds at most {FITTED_ROW_MAX} numbers (the threshold and 15 weights)"
            )),
            _ => {}
        }
    }
    for p in set.profiles.values() {
        for (name, v) in p.tuning.range(FITTED_PREFIX.to_string()..) {
            if !name.starts_with(FITTED_PREFIX) {
                break;
            }
            if let Value::Ints(l) = v {
                if bidspec::tuning::table_rows(l)
                    .is_some_and(|rows| rows.iter().any(|(_, r)| r.len() > FITTED_ROW_MAX))
                {
                    out.push(format!(
                        "{}: tuning.{name}: a fitted row holds at most {FITTED_ROW_MAX} numbers (the threshold and 15 weights)",
                        p.file
                    ));
                }
            }
        }
    }
    for name in ENGINE_TUNING {
        if let Some(k) = set.keys.get(*name) {
            let want = engine_kind(name);
            if k.graduated.is_none() && k.kind != want {
                out.push(format!(
                    "tuning/common.toml: tuning.{name} is read by the engine as {}, not {}",
                    if want == Kind::Bool {
                        "a yes/no"
                    } else {
                        "a whole number"
                    },
                    k.kind.as_str()
                ));
            }
        }
    }
    out
}

/// The engine names `set` does not declare (`rbb bid check` warns).
pub fn missing_engine_names(set: &TuningSet) -> Vec<&'static str> {
    ENGINE_TUNING
        .iter()
        .copied()
        .filter(|n| !set.keys.contains_key(*n))
        .collect()
}
