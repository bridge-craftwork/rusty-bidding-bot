//! Load-time checks of a rule set's relay terms against its schemes (rule
//! language 11): a module may use `relay.*` terms and `sets relay=` only
//! where its convention has a relay scheme, and a `sets relay=<word>` must
//! name a word of that scheme.

use bidspec::ast::{Context, Expr, Module};
use bidspec::Diagnostic;

use super::Schemes;

/// Does the condition read a `relay.` term (or `partner.relay.`...)?
fn reads_relay(e: &Expr) -> bool {
    let text = e.to_string();
    text.match_indices("relay.").any(|(i, _)| {
        text[..i]
            .chars()
            .next_back()
            .is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
    })
}

/// The bare word of a `sets relay=<word>` value.
fn word(e: &Expr) -> Option<&str> {
    match e {
        Expr::Path { path } if path.len() == 1 && path[0].args.is_none() => {
            Some(path[0].name.as_str())
        }
        _ => None,
    }
}

/// Problems in the rule set's use of relay terms, for rule language 11 and
/// later; none for an earlier language.
pub fn check(modules: &[Module], relay: &Schemes, language: u32) -> Vec<Diagnostic> {
    if language < 11 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for m in modules {
        let scheme = m
            .convention
            .as_deref()
            .and_then(|c| relay.for_convention(c))
            .and_then(super::get);
        let diag = |line: usize, message: String| Diagnostic {
            file: m.file.clone(),
            line,
            col: 0,
            message,
        };
        let no_scheme = |line: usize, what: &str| {
            diag(
                line,
                format!(
                    "{what} needs a relay scheme: the module's convention{} has none \
                     (a `*.scheme.toml` file, docs/CONTRACT.md \"Relay answers\")",
                    m.convention
                        .as_deref()
                        .map_or(String::new(), |c| format!(" `{c}`"))
                ),
            )
        };
        fn walk(
            c: &Context,
            f: &mut impl FnMut(usize, Option<&Expr>, &[bidspec::ast::Assign], &[&Expr]),
        ) {
            f(c.line, c.when.as_ref(), &[], &[]);
            for r in &c.rules {
                let parts: Vec<&Expr> = [&r.shows, &r.when, &r.denies, &r.prefer]
                    .into_iter()
                    .flatten()
                    .collect();
                f(r.line, None, &r.sets, &parts);
            }
            for inner in &c.contexts {
                walk(inner, f);
            }
        }
        let mut check_at =
            |line: usize, when: Option<&Expr>, sets: &[bidspec::ast::Assign], parts: &[&Expr]| {
                let reads = when.is_some_and(reads_relay) || parts.iter().any(|e| reads_relay(e));
                let asks: Vec<&bidspec::ast::Assign> =
                    sets.iter().filter(|a| a.name == "relay").collect();
                match &scheme {
                    None => {
                        if reads {
                            out.push(no_scheme(line, "a `relay.` term"));
                        }
                        if !asks.is_empty() {
                            out.push(no_scheme(line, "`sets relay=`"));
                        }
                    }
                    Some(s) => {
                        for a in asks {
                            if let Some(w) = word(&a.value) {
                                if !s.words().contains(&w) {
                                    out.push(diag(
                                        line,
                                        format!(
                                            "`sets relay={w}`: `{w}` is no relay word of the \
                                         scheme of `{}` (words: {})",
                                            s.convention,
                                            s.words().join(", ")
                                        ),
                                    ));
                                }
                            }
                        }
                    }
                }
            };
        for d in &m.defines {
            check_at(d.line, None, &[], &[&d.body]);
        }
        for c in &m.contexts {
            walk(c, &mut check_at);
        }
    }
    out
}
