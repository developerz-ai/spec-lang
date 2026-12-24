//! `@access`: what must say who may call it, and whose rows are asked about (`docs/idea/27-authorization.md`). What a
//! clause may do is with the other questions of a call, in [`crate::effects`].

use crate::effects::{Effects, may_tell_who};
use spec_lang_diag::{Diag, Edit};
use spec_lang_ir::refs::{Phase, RefKind, Target, refs_of};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

/// The parameter that is the caller.
pub(crate) const CALLER: &str = "by";

pub(crate) fn check_access(p: &Program, fns: &[Effects]) -> Vec<Diag> {
    let own = |d| match d {
        DeclRef::Rule(r) => {
            let orphan = || nobody(p, d, &p.rule(r).access, &p.rule(r).params);
            unsaid(p, r).or_else(orphan).or_else(|| asks_in_a_task(p, r))
        }
        DeclRef::Fn(f) => nobody(p, d, &p.func(f).access, &p.func(f).params),
        DeclRef::State(s) => busy_subject(p, fns, p.state(s)),
        _ => None,
    };
    p.own().filter_map(|d| Some(own(d)?.with_decl(p.qualified(p.info(d))))).collect()
}

/// Somebody may call `d`, which does not say who, and rows that it reaches are not for everybody.
fn nobody(p: &Program, d: DeclRef, access: &[Guard], params: &[Param]) -> Option<Diag> {
    let clause = access.first()?;
    if params.iter().any(|x| x.name == CALLER) {
        return None;
    }
    let state = &p.state(p.rows_asked(d).pop_first()?).info.name;
    let what = format!("the `@access` of `{state}` asks who calls, and nothing here says it");
    let d = Diag::error("E-ACCESS-ORPHAN", clause.span, what);
    Some(d.with_note("whoever may call in is the first parameter, `by`; a rule that nobody calls has no `@access`"))
}

/// A body of a task runs again from its journal, which does not hold what a `fn` answers one caller.
fn asks_in_a_task(p: &Program, r: RuleId) -> Option<Diag> {
    let (mut seen, mut todo) = (BTreeSet::new(), vec![DeclRef::Rule(r)]);
    if p.rule(r).kind != RuleKind::Task {
        return None;
    }
    while let Some(d) = todo.pop() {
        for to in refs_of(p, d).into_iter().filter(|r| r.kind == RefKind::Calls && r.phase == Phase::Body) {
            let Target::Decl(to @ DeclRef::Fn(f)) = to.to else { continue };
            if !p.func(f).access.is_empty() {
                let what = format!(
                    "`{}` answers whoever calls, and a task goes on by itself: nobody calls it",
                    p.func(f).info.name
                );
                return Some(
                    Diag::error("E-ACCESS-ORPHAN", p.rule(r).info.name_span, what)
                        .with_note("let a rule ask, before it starts the task or as a step of it"),
                );
            }
            if seen.insert(to) {
                todo.push(to);
            }
        }
    }
    None
}

/// A subject of the rows of `s` that does more than read: asking has changed nothing.
fn busy_subject(p: &Program, fns: &[Effects], s: &StateDecl) -> Option<Diag> {
    s.access.iter().enumerate().find_map(|(i, g)| {
        let Who::Subject(by) = g.who else { return None };
        let info = &p.func(by.f).info;
        let found = fns.get(by.f.index())?.labels(p, info.module).into_iter().find(|l| !may_tell_who(p, l))?;
        let what = format!("`{}` only says who, so it cannot have the effect `{found}`", info.name);
        Some(Diag::error("E-EFFECT-KIND", g.span, what).with_at(format!("access[{i}]")))
    })
}

/// A rule that is called from outside and is told by whom says who that may be. It is never open without a word.
fn unsaid(p: &Program, r: RuleId) -> Option<Diag> {
    let rule = p.rule(r);
    if !rule.access.is_empty() || !rule.params.iter().any(|x| x.name == CALLER) {
        return None;
    }
    let door = p.door(DeclRef::Rule(r))?;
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
