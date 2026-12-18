//! Parser for `.bid` rule files, compiling to a JSON IR.
//!
//! ```
//! let src = "module demo \"Demo\"\n\nafter 1N (P)\n  2C \"Stayman\" shows hcp>=8\n";
//! let module = bidspec::parse(src, "demo.bid").unwrap();
//! assert_eq!(module.contexts[0].rules.len(), 1);
//! ```
//!
//! See docs/LANGUAGE.md for the language.

pub mod alerts;
pub mod ast;
mod check;
pub mod coverage;
mod diag;
mod display;
pub mod expr;
mod lexer;
pub mod manifest;
mod parser;
pub mod reference;
pub mod skills;
pub mod tuning;

pub use ast::Module;
pub use check::check;
pub use diag::Diagnostic;

/// Parse one `.bid` file. `file` is used in diagnostics and recorded in the
/// module.
pub fn parse(source: &str, file: &str) -> Result<Module, Vec<Diagnostic>> {
    parser::parse(source, file)
}

/// Parse and check against the card fields in `registry` (the rule set's
/// vocabulary, [`bridge_card::Vocabulary::registry`]).
pub fn compile(
    source: &str,
    file: &str,
    registry: &bridge_card::Registry,
) -> Result<Module, Vec<Diagnostic>> {
    compile_tuned(source, file, registry, &tuning::TuningSet::default())
}

/// [`compile`], with the rule set's tuning files (`tuning/`): a
/// `tuning.*` param must name one of their keys (rule language 3).
pub fn compile_tuned(
    source: &str,
    file: &str,
    registry: &bridge_card::Registry,
    tuning: &tuning::TuningSet,
) -> Result<Module, Vec<Diagnostic>> {
    let module = parse(source, file)?;
    let mut diags = check(&module, registry);
    diags.extend(tuning::check_module(&module, registry, tuning));
    if diags.is_empty() {
        Ok(module)
    } else {
        Err(diags)
    }
}

/// The standard card vocabulary (convention-card's `spec/`), for the unit
/// tests.
#[cfg(test)]
pub(crate) fn test_vocabulary() -> &'static bridge_card::Vocabulary {
    static V: std::sync::OnceLock<bridge_card::Vocabulary> = std::sync::OnceLock::new();
    V.get_or_init(|| bridge_card::standard::vocabulary().expect("the standard vocabulary loads"))
}

/// The module as JSON IR.
pub fn to_json(module: &Module) -> String {
    serde_json::to_string_pretty(module).expect("module serializes")
}

/// Whether a module uses what rule language 4 added: an `opening`
/// declaration or a pattern call that names a meaning (`1C:strong_club`,
/// `any 1x`). The line of the first such use.
pub fn language_4_use(module: &Module) -> Option<(usize, String)> {
    use ast::{Context, PatternCall};
    if let Some(d) = module.openings.first() {
        return Some((d.line, "an `opening` declaration".into()));
    }
    fn meaning(p: &[Vec<PatternCall>]) -> bool {
        p.iter().flatten().any(|c| c.meaning.is_some())
    }
    fn walk(c: &Context) -> Option<(usize, String)> {
        if c.after.as_deref().is_some_and(meaning) {
            return Some((c.line, "a pattern naming an opening's meaning".into()));
        }
        c.contexts.iter().find_map(walk)
    }
    if let Some(f) = module
        .forces
        .iter()
        .find(|f| f.after.as_deref().is_some_and(meaning))
    {
        return Some((f.line, "a pattern naming an opening's meaning".into()));
    }
    if let Some(a) = module
        .auctions
        .iter()
        .flat_map(|a| &a.alts)
        .find(|a| a.pattern.iter().any(|c| c.meaning.is_some()))
    {
        return Some((a.line, "a pattern naming an opening's meaning".into()));
    }
    module.contexts.iter().find_map(walk)
}

/// Whether a module uses what rule language 5 added: a `step(n skip ...)`
/// call. The line of the first rule that does.
pub fn language_5_use(module: &Module) -> Option<(usize, String)> {
    use ast::{CallSpec, Context};
    fn walk(c: &Context) -> Option<(usize, String)> {
        c.rules
            .iter()
            .find(|r| matches!(r.call, CallSpec::Step { .. }))
            .map(|r| (r.line, "a `step(n skip ...)` call".to_string()))
            .or_else(|| c.contexts.iter().find_map(walk))
    }
    module.contexts.iter().find_map(walk)
}
