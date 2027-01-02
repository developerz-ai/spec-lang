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
            unsaid(p, d, p.door(d)).or_else(orphan).or_else(|| asks_in_a_task(p, r))
        }
        // What an app shows of its own accord, a page, gives what its queries give.
        DeclRef::Fn(f) => unsaid(p, d, p.pulled(d)).or_else(|| nobody(p, d, &p.func(f).access, &p.func(f).params)),
        DeclRef::State(s) => busy_subject(p, fns, p.state(s)).or_else(|| asks_itself(p, s)),
        _ => None,
    };
    let named = |d: DeclRef, found: Diag| {
        if found.decl.is_some() { found } else { found.with_decl(p.qualified(p.info(d))) }
    };
    p.own().filter_map(|d| own(d).map(|found| named(d, found))).collect()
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
        for to in refs_of(p, d)
            .into_iter()
            .filter(|r| r.kind == RefKind::Calls && matches!(r.phase, Phase::Body | Phase::Post))
        {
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

/// A `fn` with an `@access` sees the rows that its caller may read. One that says which rows of `s` those are, and sees
/// only them itself, waits for its own answer; so does one that comes back to `s` over another state. Said once for each
/// round, at the first of its states.
fn asks_itself(p: &Program, s: StateId) -> Option<Diag> {
    let readers = |s: StateId| {
        let reads = p.state(s).access.iter().filter(|g| g.ops.read);
        reads.filter_map(|g| if let Who::Subject(by) = g.who { Some((g, by.f)) } else { None })
    };
    readers(s).find_map(|(clause, first)| {
        let (mut seen, mut todo) = (BTreeSet::new(), vec![first]);
        while let Some(f) = todo.pop() {
            for q in called(p, f).into_iter().filter(|q| !p.func(*q).access.is_empty()) {
                let rows = p.rows_asked(DeclRef::Fn(q));
                if rows.contains(&s) {
                    let (state, subject) = (&p.state(s).info.name, &p.func(q).info.name);
                    let what = format!(
                        "which rows of `{state}` a caller sees is for `{subject}` to say, and it sees no others"
                    );
                    let without = format!("without an `@access` of its own `{subject}` reads every row");
                    return Some(Diag::error("E-DECL-CYCLE", clause.span, what).with_note(without));
                }
                let further = rows.into_iter().filter(|at| *at > s && seen.insert(*at));
                todo.extend(further.flat_map(readers).map(|(_, f)| f));
            }
        }
        None
    })
}

/// `from`, and every `fn` that a call of it comes to.
fn called(p: &Program, from: FnId) -> BTreeSet<FnId> {
    let (mut seen, mut todo) = (BTreeSet::from([from]), vec![from]);
    while let Some(next) = todo.pop() {
        for r in refs_of(p, DeclRef::Fn(next)) {
            let Target::Decl(DeclRef::Fn(to)) = r.to else { continue };
            if r.kind == RefKind::Calls && r.phase != Phase::Cases && seen.insert(to) {
                todo.push(to);
            }
        }
    }
    seen
}

/// What is called from outside, through `door`, and is told by whom says who that may be. It is never open without a
/// word.
fn unsaid(p: &Program, d: DeclRef, door: Option<String>) -> Option<Diag> {
    let (access, params) = match d {
        DeclRef::Rule(r) => (&p.rule(r).access, &p.rule(r).params),
        DeclRef::Fn(f) => (&p.func(f).access, &p.func(f).params),
        _ => return None,
    };
    if !access.is_empty() || !params.iter().any(|x| x.name == CALLER) {
        return None;
    }
    let (door, info) = (door?, p.info(d));
    if p.module(info.module).library.is_some()
        && let Some((app, at)) = offered(p, d)
    {
        let (app, of) = (&app.info, p.qualified(info));
        let what = format!("the app `{}` lets the outside call `{of}`, and no `@access` says who may", app.name);
        let d = Diag::error("E-ACCESS-MISSING", at, what).with_decl(p.qualified(app));
        return Some(
            d.with_note(format!("a library has it: offer a rule of the program that says `@access` and calls `{of}`")),
        );
    }
    let mut subjects = subjects(p, d, params);
    subjects.sort();
    let what = format!("{door} lets the outside call this, and no `@access` says who may");
    let at = Span::new(info.span.file, info.span.lo, info.span.lo);
    let d = Diag::error("E-ACCESS-MISSING", info.name_span, what)
        .with_expected("@access(condition)", "no `@access`")
        .with_note("where someone can call in, a call without `@access` is denied; `@access(true)` lets everybody in");
    Some(subjects.into_iter().fold(d, |d, s| {
        d.with_alternative(format!("only where `{s}`"), vec![Edit { span: at, text: format!("@access({s})\n") }])
    }))
}

/// The app of the program that offers `d`, and where it says so.
fn offered(p: &Program, d: DeclRef) -> Option<(&AppDecl, Span)> {
    let app = p.apps.iter().find(|a| p.module(a.info.module).library.is_none() && a.named().contains(&d))?;
    let says = p.names_in(app.info.span).find(|n| n.to == NameTarget::Decl(d));
    Some((app, says.map_or(app.info.name_span, |n| n.span)))
}

/// Calls of the subjects that `d` may name: a `fn` of its module that is asked about `by`, the rest of what it takes being
/// parameters of `d`. None that asks `d` in its turn: that would never answer.
fn subjects(p: &Program, d: DeclRef, params: &[Param]) -> Vec<String> {
    let mine = |x: &Param| params.iter().any(|y| y.name == x.name && y.ty == x.ty);
    let fits = |f: &FnDecl| {
        let asked = f.params.first().is_some_and(|x| x.name == CALLER) && f.result == Some(Ty::Bool);
        f.info.module == p.info(d).module && asked && f.params.iter().all(mine)
    };
    let comes_back = |f: FnId| called(p, f).into_iter().any(|to| DeclRef::Fn(to) == d);
    let call = |of: DeclRef| {
        let DeclRef::Fn(id) = of else { return None };
        let f = p.func(id);
        let rest = f.params.iter().skip(1).map(|x| format!(", {}: {}", x.name, x.name));
        (fits(f) && !comes_back(id)).then(|| format!("{}({CALLER}{})", f.info.name, rest.collect::<String>()))
    };
    p.own().filter_map(call).collect()
}
