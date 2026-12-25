//! What no check comes near: a run is as green without a check as with a thousand.

use super::no_law::names;
use crate::Loaded;
use spec_lang_diag::{Diag, Severity};
use spec_lang_ir::{DeclRef, Module, Program};
use spec_lang_testing::{Config, Reads, checks};
use spec_lang_types::Checked;
use std::collections::BTreeSet;

const CODE: &str = "W-LINT-NO-CHECK";
/// More modules than so many are counted.
const NAMED: usize = 5;

/// Said of a program without a check, and of those of its modules that no check runs a line of, all in one.
pub(super) fn nothing_asked(loaded: &Loaded<Checked>) -> Option<Diag> {
    let p = &loaded.program.prog;
    if checks(p).is_empty() {
        let said = "0 checks: nothing was asked, for there is no `@cases` row, no test and no law";
        let mut warning = Diag::new(Severity::Warning, CODE, said);
        warning.span = own(p).flat_map(|m| &m.decls).next().map(|d| p.info(*d).name_span);
        return Some(warning.with_note(first_one(p, own(p))));
    }
    let left_out = left_out(loaded);
    let (_, first) = left_out.first()?;
    let named = names(left_out.iter().map(|(m, _)| format!("`{}`", m.name)), NAMED)?;
    let said = format!("no check runs anything of {named}: whatever is wrong there, this stays green");
    let warning = Diag::warning(CODE, p.info(*first).name_span, said);
    Some(warning.with_note(first_one(p, left_out.into_iter().map(|(m, _)| m))))
}

fn own(p: &Program) -> impl Iterator<Item = &Module> {
    p.modules.iter().skip(1).filter(|m| m.library.is_none())
}

/// The modules of which no check runs a `fn` or a rule though one could, each with the first of those.
fn left_out(loaded: &Loaded<Checked>) -> Vec<(&Module, DeclRef)> {
    let p = &loaded.program.prog;
    let reached = |roots: &[DeclRef]| loaded.index().reached(roots).iter().map(|e| e.r).collect::<BTreeSet<_>>();
    // What acts by itself, as a rule that hears an event does, takes part in a check that does not name it.
    let reads = Reads::of(p, &Config::default());
    let roots: BTreeSet<DeclRef> = checks(p).into_iter().flat_map(|c| reads.by(c)).collect();
    let run = reached(&roots.into_iter().collect::<Vec<_>>());
    // What only a backend can run, no check here can.
    let is_foreign = |d: &DeclRef| match d {
        DeclRef::Fn(f) => p.func(*f).body.foreign().is_some(),
        DeclRef::Rule(r) => p.rule(*r).body.foreign().is_some(),
        _ => false,
    };
    let could_run = |d: &DeclRef| is_called(p, *d) && !reached(&[*d]).iter().any(is_foreign);
    let mut found = Vec::new();
    for m in own(p) {
        let code = || m.decls.iter().copied().filter(|d| matches!(d, DeclRef::Fn(_) | DeclRef::Rule(_)));
        if !code().any(|d| run.contains(&d)) {
            found.extend(code().find(could_run).map(|first| (m, first)));
        }
    }
    found
}

/// Whether somebody outside of its module calls this `fn` or rule: a user, another module, a timer. The rest belongs to
/// one of these, or the linter says that nobody uses it.
fn is_called(p: &Program, d: DeclRef) -> bool {
    let triggered = matches!(d, DeclRef::Rule(r) if !p.rule(r).triggers.is_empty());
    (p.info(d).is_pub || triggered) && !p.is_part(d)
}

/// What brings the first check of these modules: laws are offered of what rules write.
fn first_one<'p>(p: &Program, mut modules: impl Iterator<Item = &'p Module>) -> &'static str {
    let has_state = p.own().any(|d| matches!(d, DeclRef::State(_)));
    if has_state && modules.any(|m| m.decls.iter().any(|d| matches!(d, DeclRef::Rule(_)))) {
        "`spec-lang laws` offers the first ones, `spec-lang explain test` shows how to write one"
    } else {
        "`spec-lang explain test` shows how to write the first one"
    }
}
