//! A reference to compiled modules: which conventions exist, when a card
//! switches them on, and what each call means after each auction. One
//! structure (`entries`), two renderings: JSON for a UI (it serializes) and
//! plain text (`text`), so both always say the same thing.

use serde::Serialize;

use crate::ast::{Alert, Context, Expr, Module, Param, PatternCall};

/// A module param's value as an explanation prints it (`param x =
/// tuning.<key>` or `= <card field>`); `None` leaves the `{x}` placeholder.
pub type ParamText<'a> = &'a dyn Fn(&Param) -> Option<String>;

/// One module, flattened for reading.
#[derive(Debug, Clone, Serialize)]
pub struct ModuleRef {
    pub name: String,
    pub title: Option<String>,
    pub file: String,
    /// Card conditions that switch it on, as written (`notrump.stayman.play`,
    /// `notrump.range = 15-17`).
    pub card: Vec<String>,
    pub needs: Vec<String>,
    /// The teaching skills it declares (`skill` lines).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<String>,
    /// Its named conditions, as written: `name(x) = condition`. Rules
    /// anywhere in the rule set may use them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub defines: Vec<String>,
    /// Its `force game` declarations, as written.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub forces: Vec<String>,
    pub rules: Vec<RuleRef>,
}

/// One rule: the auctions it applies after, and what its call means.
#[derive(Debug, Clone, Serialize)]
pub struct RuleRef {
    /// Alternative auctions before the call, each as calls separated by
    /// spaces, the opponents' in parentheses (`1N (P)`). Empty for an
    /// opening-position rule written outside any `after`.
    pub after: Vec<String>,
    /// Conditions from the enclosing contexts' `when`s.
    pub context: Vec<String>,
    /// The call as written (`2C`, `2x`, `jump(x)`).
    pub call: String,
    pub explanation: String,
    /// `alert` or `announce`, with its text if any.
    pub alert: Option<String>,
    pub shows: Option<String>,
    pub when: Option<String>,
    pub artificial: bool,
    pub line: usize,
}

fn pattern(calls: &[PatternCall]) -> String {
    calls
        .iter()
        .map(|p| {
            if p.theirs {
                format!("({})", p.call)
            } else {
                p.call.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn alert_text(a: &Alert, fill: &dyn Fn(&str) -> String) -> String {
    match a {
        Alert::Alert { text: Some(t), .. } => format!("alert: {}", fill(t)),
        Alert::Alert { text: None, .. } => "alert".into(),
        Alert::Announce { text } => format!("announce: {}", fill(text)),
    }
}

/// `text` with each `{name}` that names one of `params` replaced by
/// `value` of it, as the engine's explanations print it. Every other
/// `{...}` (pattern variables, strength bands) is left as written: those
/// depend on the auction.
pub fn fill_params(text: &str, params: &[Param], value: ParamText) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('}') else {
            break;
        };
        let name = &rest[open + 1..open + close];
        match params.iter().find(|p| p.name == name).and_then(value) {
            Some(v) => out.push_str(&v),
            None => out.push_str(&rest[open..=open + close]),
        }
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

fn walk(
    c: &Context,
    after: &[String],
    when: &[String],
    fill: &dyn Fn(&str) -> String,
    out: &mut Vec<RuleRef>,
) {
    // A nested `after` continues the enclosing one.
    let after: Vec<String> = match &c.after {
        None => after.to_vec(),
        Some(alts) => {
            let mine: Vec<String> = alts.iter().map(|a| pattern(a)).collect();
            if after.is_empty() {
                mine
            } else {
                after
                    .iter()
                    .flat_map(|a| mine.iter().map(move |m| format!("{a} {m}")))
                    .collect()
            }
        }
    };
    let mut when = when.to_vec();
    if let Some(w) = &c.when {
        when.push(w.to_string());
    }
    for r in &c.rules {
        out.push(RuleRef {
            after: after.clone(),
            context: when.clone(),
            call: r.call.to_string(),
            explanation: fill(&r.explanation),
            alert: r.alert.as_ref().map(|a| alert_text(a, fill)),
            shows: r.shows.as_ref().map(Expr::to_string),
            when: r.when.as_ref().map(Expr::to_string),
            artificial: r.artificial,
            line: r.line,
        });
    }
    for sub in &c.contexts {
        walk(sub, &after, &when, fill, out);
    }
}

/// Every module, flattened: one entry per rule. Explanations as written:
/// a param's value shows as `{param}` (`entries_filled` fills them).
pub fn entries(modules: &[Module]) -> Vec<ModuleRef> {
    entries_filled(modules, None)
}

/// `entries`, with each explanation's and alert's `{param}` placeholders
/// filled by `value` (`fill_params`): a tuning value from a profile, a
/// card field from a card or its default.
pub fn entries_filled(modules: &[Module], value: Option<ParamText>) -> Vec<ModuleRef> {
    modules
        .iter()
        .map(|m| {
            let fill = |t: &str| match value {
                Some(v) if t.contains('{') => fill_params(t, &m.params, v),
                _ => t.to_string(),
            };
            let mut rules = Vec::new();
            for c in &m.contexts {
                walk(c, &[], &[], &fill, &mut rules);
            }
            ModuleRef {
                name: m.name.clone(),
                title: m.title.clone(),
                file: m.file.clone(),
                card: m
                    .card
                    .iter()
                    .map(|c| match &c.value {
                        None => c.path.clone(),
                        Some(v) => format!("{} = {}", c.path, literal(v)),
                    })
                    .collect(),
                needs: m.needs.clone(),
                skills: m.skills.iter().map(|s| s.path.clone()).collect(),
                defines: m
                    .defines
                    .iter()
                    .map(|d| {
                        let params = if d.params.is_empty() {
                            String::new()
                        } else {
                            format!("({})", d.params.join(", "))
                        };
                        format!("{}{params} = {}", d.name, d.body)
                    })
                    .chain(m.auctions.iter().map(|a| {
                        let alts: Vec<String> = a
                            .alts
                            .iter()
                            .map(|alt| match &alt.when {
                                None => pattern(&alt.pattern),
                                Some(w) => format!("[{} when {w}]", pattern(&alt.pattern)),
                            })
                            .collect();
                        format!("auction {} = {}", a.name, alts.join(" | "))
                    }))
                    .collect(),
                forces: m
                    .forces
                    .iter()
                    .map(|f| {
                        let mut t = format!("force {}", f.level);
                        if let Some(alts) = &f.after {
                            let a: Vec<String> = alts.iter().map(|p| pattern(p)).collect();
                            t.push_str(&format!(" after {}", a.join(" | ")));
                        }
                        if let Some(w) = &f.when {
                            t.push_str(&format!(" when {w}"));
                        }
                        t
                    })
                    .chain(
                        m.systems
                            .iter()
                            .map(|s| format!("systems on when {}", s.when)),
                    )
                    .chain(m.competes.iter().map(|c| {
                        let mut t = "compete".to_string();
                        if let Some(n) = &c.name {
                            t.push_str(&format!(" {n}"));
                        }
                        if c.enforce {
                            t.push_str(" enforce");
                        }
                        format!("{t} when {}", c.when)
                    }))
                    .collect(),
                rules,
            }
        })
        .collect()
}

fn literal(l: &crate::ast::Literal) -> String {
    match l {
        crate::ast::Literal::Bool(b) => b.to_string(),
        crate::ast::Literal::Int(i) => i.to_string(),
        crate::ast::Literal::Text(s) => s.clone(),
    }
}

/// The reference as plain text: a header, then per module its card
/// conditions and, grouped by auction, each call and what it means.
/// `active`, when given, marks each module on or off for a card.
pub fn text(modules: &[ModuleRef], header: &str, active: Option<&dyn Fn(&str) -> bool>) -> String {
    let mut out = String::new();
    for line in header.lines() {
        out.push_str("# ");
        out.push_str(line);
        out.push('\n');
    }
    let rules: usize = modules.iter().map(|m| m.rules.len()).sum();
    out.push_str(&format!("# {} modules, {rules} rules\n", modules.len()));
    out.push_str("#\n# Calls: P pass, X double, XX redouble; (..) the opponents' calls.\n");
    out.push_str("# x/y any suit, M a major, m a minor. Text in {..} is filled in when bidding.\n");
    for m in modules {
        out.push('\n');
        out.push_str(&format!(
            "== {}{}",
            m.name,
            m.title
                .as_deref()
                .map(|t| format!(": {t}"))
                .unwrap_or_default()
        ));
        if let Some(on) = active {
            out.push_str(if on(&m.name) { "  [on]" } else { "  [off]" });
        }
        out.push('\n');
        out.push_str(&format!("   file: {}\n", m.file));
        if !m.card.is_empty() {
            out.push_str(&format!("   card: {}\n", m.card.join(", ")));
        }
        if !m.needs.is_empty() {
            out.push_str(&format!("   needs: {}\n", m.needs.join(", ")));
        }
        if !m.skills.is_empty() {
            out.push_str(&format!("   skills: {}\n", m.skills.join(", ")));
        }
        for d in &m.defines {
            out.push_str(&format!("   define {d}\n"));
        }
        for f in &m.forces {
            out.push_str(&format!("   {f}\n"));
        }
        let mut last: Option<(&Vec<String>, &Vec<String>)> = None;
        for r in &m.rules {
            if last != Some((&r.after, &r.context)) {
                let after = if r.after.is_empty() {
                    "(any auction)".to_string()
                } else {
                    r.after.join(" | ")
                };
                out.push_str(&format!("\n   after {after}\n"));
                for w in &r.context {
                    out.push_str(&format!("     when {w}\n"));
                }
                last = Some((&r.after, &r.context));
            }
            let mut line = format!("     {:6} {}", r.call, r.explanation);
            if let Some(a) = &r.alert {
                line.push_str(&format!("  [{a}]"));
            }
            if r.artificial {
                line.push_str("  [artificial]");
            }
            out.push_str(line.trim_end());
            out.push('\n');
            if let Some(s) = &r.shows {
                out.push_str(&format!("            shows {s}\n"));
            }
            if let Some(w) = &r.when {
                out.push_str(&format!("            when  {w}\n"));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_listed_under_their_auction() {
        let src = "module demo \"Demo\"\n  card notrump.stayman.play\n\nafter 1N (P)\n  2C \"Stayman\" alert\n      shows hcp>=8\n";
        let m = crate::parse(src, "demo.bid").unwrap();
        let e = entries(&[m]);
        assert_eq!(e[0].rules[0].after, vec!["1N (P)".to_string()]);
        assert_eq!(e[0].rules[0].alert.as_deref(), Some("alert"));
        let t = text(&e, "test", None);
        assert!(t.contains("after 1N (P)"), "{t}");
        assert!(t.contains("2C     Stayman  [alert]"), "{t}");
        assert!(t.contains("shows hcp>=8"), "{t}");
    }

    #[test]
    fn param_placeholders_are_filled() {
        let src = "module demo \"Demo\"\n  param floor = tuning.demo.floor\n  param top = notrump.range\n\n\
                   after 1N (P)\n  2C \"{floor}+ HCP, {top}, {x}\"\n      shows hcp>=floor\n";
        let m = crate::parse(src, "demo.bid").unwrap();
        let raw = entries(std::slice::from_ref(&m));
        assert_eq!(raw[0].rules[0].explanation, "{floor}+ HCP, {top}, {x}");
        let value = |p: &Param| (p.path == "tuning.demo.floor").then(|| "8".to_string());
        let e = entries_filled(&[m], Some(&value));
        // A pattern variable is left: it depends on the auction. So is a
        // param `value` does not know.
        assert_eq!(e[0].rules[0].explanation, "8+ HCP, {top}, {x}");
    }

    #[test]
    fn definitions_are_listed_with_their_module() {
        let src = "module demo \"Demo\"\n\ndefine held(x) = has(A,x) | x<=0\n\
                   define game = hcp>=13\n  balanced\n";
        let m = crate::parse(src, "demo.bid").unwrap();
        assert_eq!(m.defines.len(), 2);
        assert_eq!(m.defines[0].params, ["x"]);
        let t = text(&entries(&[m]), "test", None);
        assert!(t.contains("define held(x) = has(A,x) | x<=0"), "{t}");
        assert!(t.contains("define game = hcp>=13, balanced"), "{t}");
    }

    #[test]
    fn bad_definitions_are_reported() {
        for (src, msg) in [
            ("define X = hcp>=1", "two characters or more"),
            ("define held(xy) = has(A,xy)", "suit variables"),
            ("define held(x, x) = has(A,x)", "twice"),
            ("define held hcp>=1", "`=`"),
            ("define held =", "needs a condition"),
        ] {
            let full = format!("module demo \"Demo\"\n\n{src}\n");
            let err = crate::parse(&full, "demo.bid").unwrap_err();
            assert!(
                err.iter().any(|d| d.message.contains(msg)),
                "{src}: {err:?}"
            );
        }
    }
}
