//! `@access`: which rules must say who may call them (`docs/idea/27-authorization.md`). What a clause may do is with the
//! other questions of a call, in [`crate::effects`].

use spec_lang_diag::{Diag, Edit};
use spec_lang_ir::*;
use spec_lang_syntax::Span;

/// The parameter that is the caller.
pub(crate) const CALLER: &str = "by";

pub(crate) fn check_access(p: &Program) -> Vec<Diag> {
    let own = p.own().filter_map(|d| if let DeclRef::Rule(r) = d { Some(r) } else { None });
    own.filter_map(|r| Some(unsaid(p, r)?.with_decl(p.qualified(&p.rule(r).info)))).collect()
}

/// A rule that is called from outside and is told by whom says who that may be. It is never open without a word.
fn unsaid(p: &Program, r: RuleId) -> Option<Diag> {
    let rule = p.rule(r);
    if !rule.access.is_empty() || !rule.params.iter().any(|x| x.name == CALLER) {
        return None;
    }
    let door = door(p, r)?;
    let what = format!("{door} lets the outside call this, and no `@access` says who may");
    let at = Span::new(rule.info.span.file, rule.info.span.lo, rule.info.span.lo);
    let d = Diag::error("E-ACCESS-MISSING", rule.info.name_span, what)
        .with_expected("@access(condition)", "no `@access`")
        .with_note("where someone can call in, a call without `@access` is denied; `@access(true)` lets everybody in");
    let mut subjects = subjects(p, rule);
    subjects.sort();
    Some(subjects.into_iter().fold(d, |d, s| {
        d.with_alternative(format!("only where `{s}`"), vec![Edit { span: at, text: format!("@access({s})\n") }])
    }))
}

/// What lets the outside call `r`: a trigger that somebody pulls, or an app that offers it. A timer and an event have no
/// caller.
fn door(p: &Program, r: RuleId) -> Option<String> {
    let pulled = p.rule(r).triggers.iter().find_map(|t| match t {
        Trigger::Word { word, timer: None } => Some(format!("`@on({word})`")),
        Trigger::Word { .. } | Trigger::Event { .. } => None,
    });
    let offers = |a: &&AppDecl| a.named().contains(&DeclRef::Rule(r));
    pulled.or_else(|| p.apps.iter().find(offers).map(|a| format!("the app `{}`", a.info.name)))
}

/// Calls of the subjects this module may name: a `fn` that is asked about `by`, the rest of what it takes being
/// parameters of the rule.
fn subjects(p: &Program, rule: &RuleDecl) -> Vec<String> {
    let mine = |x: &Param| rule.params.iter().any(|y| y.name == x.name && y.ty == x.ty);
    let fns = p.own().filter_map(|d| if let DeclRef::Fn(f) = d { Some(p.func(f)) } else { None });
    let fits = |f: &&FnDecl| {
        let asked = f.params.first().is_some_and(|x| x.name == CALLER) && f.result == Some(Ty::Bool);
        f.info.module == rule.info.module && asked && f.params.iter().all(mine)
    };
    let call = |f: &FnDecl| {
        let rest = f.params.iter().skip(1).map(|x| format!(", {}: {}", x.name, x.name));
        format!("{}({CALLER}{})", f.info.name, rest.collect::<String>())
    };
    fns.filter(fits).map(call).collect()
}
