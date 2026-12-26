//! A run that a promise of another declaration stops says nothing of the one it was made for, and a lot of the promise: it is
//! broken. Each is held against the ruling on it. One that is called proven all the same is a defect of this toolchain
//! (`E-PROVE-UNSOUND`), and it is not proven.
//!
//! What stopped a run is known by its place in the text and the error, and one place may stand for several claims: the
//! default of a parameter, worked out for each caller; a lambda that is called twice. So a correct program can come out as a
//! defect, and only who tests the prover asks for this ([`crate::run::Options::stops`]). A write that an `@access` refuses
//! has the place of the write and the error of a key that is not there, and is none: a `fail` that is said is not noted
//! ([`spec_lang_lir::eval::Trail`]).

use crate::audit::Stopped;
use crate::draw::Decl;
use crate::run::{Level, Report, Ruling, Unsound};
use spec_lang_ir::{FnId, RuleId};
use spec_lang_lir::facts::{Callee, Facts};
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::{Lir, walk};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

type Place = (u32, u32, u32);

fn place(at: Span) -> Place {
    (at.file.0, at.lo, at.hi)
}

pub(crate) fn hold(lir: &Lir, facts: &Facts, reports: &mut [Report]) {
    let mut found = Vec::new();
    for (i, r) in reports.iter().enumerate() {
        for s in &r.audit.stopped {
            // What stops a run at the declaration's own claim is weighed where that is ruled on.
            let on = proven(lir, facts, reports, r.decl, s);
            found.extend(on.into_iter().filter(|(j, _)| *j != i).map(|at| (at, r.name.clone(), s.call.clone())));
        }
    }
    for ((j, k), name, call) in found {
        let may_be_the_program = is_handed_on(lir, &reports[j], k);
        let r = &mut reports[j];
        let c = &mut r.claims[k];
        c.level = Level::Unknown { why: format!("a run of `{name}` breaks it: {call}"), counter: None };
        let u = Unsound { claim: c.key.clone(), by: format!("a run of `{name}`, {call},") };
        if !may_be_the_program && !r.unsound.contains(&u) {
            r.unsound.push(u);
        }
    }
}

/// The claims that are called proven, and that a run of `decl` broke: by their keys.
pub(crate) fn broken(lir: &Lir, facts: &Facts, reports: &[Report], decl: Decl, s: &Stopped) -> Vec<String> {
    let on = proven(lir, facts, reports, decl, s).into_iter();
    on.filter(|&(j, k)| !is_handed_on(lir, &reports[j], k)).map(|(j, k)| reports[j].claims[k].key.clone()).collect()
}

/// The rulings on what stopped a run of `decl`, where each of them is that it is proven: one of them is wrong.
fn proven(lir: &Lir, facts: &Facts, reports: &[Report], decl: Decl, s: &Stopped) -> Vec<(usize, usize)> {
    // A claim there that nobody ruled on, for the looks were used up on it, may be what stopped the run.
    if reports.iter().flat_map(|r| &r.not_seen).any(|n| n.span == Some(s.at)) {
        return Vec::new();
    }
    let on = rulings(reports, s);
    let all: Vec<&Ruling> = on.iter().map(|&(j, k)| &reports[j].claims[k]).collect();
    let is_wrong = all.iter().all(|c| matches!(c.level, Level::Proven { .. })) && all_ruled(lir, facts, decl, s, &all);
    if is_wrong { on } else { Vec::new() }
}

/// Whether the claim is one in the text of a lambda, and the declaration has a piece that nobody looked into: there the
/// lambda may have been called again, with what the program gets wrong like anything else.
fn is_handed_on(lir: &Lir, r: &Report, claim: usize) -> bool {
    let at = r.claims[claim].span;
    let mut inside = false;
    let mut look = |e: &Expr| {
        let holds = e.span.file == at.file && e.span.lo <= at.lo && at.hi <= e.span.hi;
        inside |= holds && matches!(e.kind, ExprKind::Lambda(_));
    };
    match r.decl {
        Decl::Fn(f) => walk::fn_exprs(lir.func(f), &mut look),
        Decl::Rule(d) => walk::rule_exprs(lir.rule(d), &mut look),
    }
    r.audit.hides && inside
}

/// The rulings on what stopped a run: by the place it names, and of several there by its words where they tell.
fn rulings(reports: &[Report], s: &Stopped) -> Vec<(usize, usize)> {
    let all = reports.iter().enumerate().flat_map(|(j, r)| (0..).zip(&r.claims).map(move |(k, c)| ((j, k), c)));
    let is_on = |c: &Ruling| c.end.is_at(&s.code, s.at) || c.end.is_failure(&s.code) && c.span == s.at;
    let here: Vec<_> = all.filter(|(_, c)| is_on(c)).collect();
    let told: Vec<_> = here.iter().filter(|(_, c)| c.end.says(&s.says)).map(|(at, _)| *at).collect();
    if told.is_empty() { here.into_iter().map(|(at, _)| at).collect() } else { told }
}

/// Whether nobody else can have broken the promise. One that is kept by who gives a value has one place. One that callers
/// owe has as many as there are calls: each that a run of `decl` can come to has to be among those ruled on.
fn all_ruled(lir: &Lir, facts: &Facts, decl: Decl, s: &Stopped, on: &[&Ruling]) -> bool {
    if on.iter().all(|c| place(c.span) == place(s.at)) {
        return true;
    }
    let owner =
        |d: Decl| place(d.info(lir).span) == place(s.at) || d.pre(lir).iter().any(|c| place(c.span) == place(s.at));
    let fns = (0..).map(FnId).take(lir.fns.len()).map(Decl::Fn);
    let rules = (0..).map(RuleId).take(lir.rules.len()).map(Decl::Rule);
    let called: BTreeSet<Decl> = fns.chain(rules).filter(|d| owner(*d)).collect();
    // Whoever is woken by an event or a timer is called by nobody in the text.
    if called.iter().any(|d| matches!(d, Decl::Rule(r) if !lir.rule(*r).triggers.is_empty())) {
        return false;
    }
    let calls = |e: &Expr| match &e.kind {
        ExprKind::CallFn { func, .. } => called.contains(&Decl::Fn(*func)),
        ExprKind::CallRule { rule, .. } => called.contains(&Decl::Rule(*rule)),
        _ => false,
    };
    let callee = match decl {
        Decl::Fn(f) => Callee::Fn(f),
        Decl::Rule(r) => Callee::Rule(r),
    };
    let does = facts.callee(callee);
    let (mut there, mut elsewhere) = (BTreeSet::new(), false);
    let mut in_text = |e: &Expr| _ = calls(e).then(|| there.insert(place(e.span)));
    let mut not_ruled = |e: &Expr| elsewhere |= calls(e);
    for c in does.calls.iter().copied().chain([callee]) {
        match c {
            Callee::Fn(f) => walk::fn_exprs(lir.func(f), &mut in_text),
            Callee::Rule(r) => walk::rule_exprs(lir.rule(r), &mut in_text),
            Callee::Const(k) => walk::exprs(&lir.consts[k.index()].value, &mut not_ruled),
            Callee::Claim(k) => walk::exprs(&lir.claims[k.index()].body, &mut not_ruled),
        }
    }
    lir.types.iter().for_each(|t| walk::type_exprs(t, &mut not_ruled));
    if !does.ops.is_empty() {
        lir.pretends.iter().flat_map(|p| p.arms.iter().flatten()).for_each(|a| walk::exprs(&a.body, &mut not_ruled));
    }
    let ruled: BTreeSet<Place> = on.iter().map(|c| place(c.span)).collect();
    // With no call there, whoever made the run broke it.
    !elsewhere && !there.is_empty() && there.is_subset(&ruled)
}
