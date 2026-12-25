//! Tests, laws, and the list of checks in the order `spec-lang test` runs them.

use super::atomic::held;
use super::instance::Args;
use super::{Code, Lowerer, R, decls, refuse};
use crate::node::{ExprKind, Place, PlaceRoot};
use crate::program::*;
use crate::ty::LTy;
use spec_lang_diag::Diag;
use spec_lang_ir as ir;
use spec_lang_ir::laws::{Thing, binds_stored, called, narrowing, start_rules, things, whole_decides};
use spec_lang_ir::{DeclRef, LawId, Mentions, TestId, mentions};

pub(super) fn lower_test(low: &mut Lowerer<'_>, id: TestId) -> R<Test> {
    let prog = low.prog;
    let d = prog.test(id);
    refuse::declaration(&d.info)?;
    refuse::params(&d.params)?;
    let info = low.info(&d.info);
    let given = givens(low, &d.given, &info.qualified)?;
    let mut t = Code::new(low, info.qualified.clone());
    let params = decls::params(&mut t, &d.params)?;
    let result = t.low.result(ir::DeclRef::Test(id), d.result.as_ref())?;
    let body = t.value_block(&d.body, result.clone())?;
    let result_check = d.result.as_ref().map(|r| t.low.dty(r));
    let mentions = if params.is_empty() { Mentions::default() } else { mentions(prog, ir::DeclRef::Test(id)) };
    Ok(Test { info, params, result, result_check, given, body, mentions })
}

/// What a test, or the traces of a law, start from.
fn givens<'p>(low: &mut Lowerer<'p>, all: &'p [ir::Given], decl: &str) -> R<Vec<Given>> {
    let prog = low.prog;
    let mut given = Vec::new();
    for g in all {
        given.push(match g {
            ir::Given::Place { place, value, .. } => {
                let state = match &place.root {
                    ir::PlaceRoot::State(state) => Some(state),
                    ir::PlaceRoot::Device(_) => None,
                    ir::PlaceRoot::Local { .. } => {
                        return Err(Diag::unsupported(place.span, "a place that is no state in `@given`"));
                    }
                };
                let whole = state.filter(|_| place.path.is_empty()).map(|state| Place {
                    root: PlaceRoot::State(*state),
                    path: Vec::new(),
                    ty: low.erase(&prog.state(*state).ty),
                    check: Some(low.dty(&prog.state(*state).ty)),
                    trusted: false,
                    key: None,
                    around: Vec::new(),
                });
                let mut code = Code::new(low, decl.to_string());
                let place = whole.map_or_else(|| code.place(place), Ok)?;
                let value = held(&place.ty, code.expr(value)?);
                Given::Place { place, value }
            }
            ir::Given::Test { test, .. } => Given::Test(*test),
            ir::Given::Do { call, span } => {
                let call = Code::new(low, decl.to_string()).expr(call)?;
                let ExprKind::Engine { .. } = call.kind else {
                    return Err(Diag::unsupported(*span, "a call in `@given`"));
                };
                Given::Do(call)
            }
            ir::Given::Install { pretend, args, .. } => {
                let mut told = Vec::new();
                for a in args.iter() {
                    told.push(a.as_ref().map(|a| Code::new(low, decl.to_string()).expr(a)).transpose()?);
                }
                Given::Install { pretend: *pretend, args: told }
            }
        });
    }
    Ok(given)
}

/// Whether the process may stop in a trace of the law.
pub(super) fn traces_crash(prog: &ir::Program, law: &ir::LawDecl) -> bool {
    law.trace().is_some_and(|(_, set)| set.rules.contains(&prog.core.ids.crash))
}

/// Whether a call of `r` leads to a task that waits for a reply from outside.
fn calls_out(prog: &ir::Program, r: ir::RuleId) -> bool {
    let set = ir::TraceSet { rules: vec![r], ..ir::TraceSet::default() };
    prog.caused_by(&set).into_iter().any(|r| prog.rule(r).kind == ir::RuleKind::Task && prog.calls_out(r))
}

pub(super) fn lower_law(low: &mut Lowerer<'_>, id: LawId) -> R<Law> {
    let prog = low.prog;
    let d = prog.law(id);
    refuse::declaration(&d.info)?;
    refuse::params(&d.params)?;
    let info = low.info(&d.info);
    let given = givens(low, &d.given, &info.qualified)?;
    let traced = d.trace();
    let mut called = traced.map(|(_, set)| set.rules.clone()).unwrap_or_default();
    called.retain(|r| *r != prog.core.ids.crash);
    let mut t = Code::new(low, info.qualified.clone());
    let params = decls::params(&mut t, &d.params)?;
    let steps = traced.and_then(|(i, _)| params.get(i)).map(|p| &p.ty);
    let caused = if let Some(LTy::Trace(rules)) = steps { rules.clone() } else { Vec::new() };
    let body = t.expr(&d.body)?;
    let timed = traced.is_some_and(|(_, set)| prog.is_timed(set));
    Ok(Law {
        info,
        params,
        trace: traced.map(|(i, _)| i),
        beside: d.traces().nth(1).map(|(i, _)| i),
        given,
        traced: called.clone(),
        fires: Vec::new(),
        start_rules: traced.filter(|_| d.given.is_empty()).map(|(_, set)| start_rules(prog, set)).unwrap_or_default(),
        whole_decides: whole_decides(prog, id),
        starts_under: narrowing(prog, id),
        binds_stored: binds_stored(prog, id),
        caused,
        deadlines: if timed { deadlines(prog) } else { Vec::new() },
        crash: traces_crash(prog, d),
        // Two runs are compared as they are drawn, and no fault is planned in either.
        calls_out: called.iter().copied().filter(|r| !d.is_of_pairs() && calls_out(prog, *r)).collect(),
        timed,
        things: traced.map(|(_, set)| things_of(low, set)).unwrap_or_default(),
        // [`super::horizons`] says how far.
        ahead: false,
        horizon: None,
        body,
        mentions: mentions(prog, DeclRef::Law(id)),
    })
}

fn things_of(low: &Lowerer<'_>, set: &ir::TraceSet) -> Vec<Thing> {
    let prog = low.prog;
    let param = |x: &ir::Param| prog.labels_of(&x.labels, &x.ty).join(low.labels.at(x.span));
    let state = |s: &ir::StateDecl| prog.labels_of(&s.info.labels, &s.ty).join(low.labels.at(s.info.name_span));
    things(prog, &called(prog, set), param, state)
}

/// Every edge that a record takes by itself: where time passes, each may fall due.
fn deadlines(prog: &ir::Program) -> Vec<(ir::FlowId, u32)> {
    let flows = (0..).map(ir::FlowId).zip(&prog.flows);
    flows.flat_map(|(f, d)| (0..).zip(&d.edges).filter(|(_, e)| e.after.is_some()).map(move |(i, _)| (f, i))).collect()
}

/// One `@cases` row.
fn case<'p>(low: &mut Lowerer<'p>, decl: &str, target: CaseTarget, case: &'p ir::Case) -> R<CheckWhat> {
    let mut t = Code::new(low, decl.to_string());
    let args = case.args.iter().map(|a| a.as_ref().map(|x| t.expr(x)).transpose()).collect::<R<_>>()?;
    let expect = t.expected(&case.expect)?;
    Ok(CheckWhat::Case { target, args, expect })
}

/// Every check: modules by name, declarations in order; a `fn`'s rows, a
/// test's rows or the test itself (a property when it has parameters), a law.
pub(super) fn checks(low: &mut Lowerer<'_>) -> R<Vec<Check>> {
    let prog = low.prog;
    let mut modules: Vec<&ir::Module> = prog.modules.iter().skip(1).collect();
    modules.sort_by(|a, b| a.name.cmp(&b.name));
    let mut out = Vec::new();
    for m in modules {
        for d in &m.decls {
            let push = |out: &mut Vec<Check>, name: String, kind, decl: &str, what| {
                out.push(Check { name, module: m.name.clone(), kind, decl: decl.to_string(), what })
            };
            match *d {
                ir::DeclRef::Fn(f) => {
                    let decl = prog.qualified(&prog.func(f).info);
                    for (i, c) in prog.func(f).cases.iter().enumerate() {
                        let called = low.fn_instance(f, Args::plain(low.typed.row(f, i).to_vec()));
                        let what = case(low, &decl, CaseTarget::Fn(called), c)?;
                        push(&mut out, format!("{decl} case[{i}]"), CheckKind::Case, &decl, what);
                    }
                }
                ir::DeclRef::Test(t) => {
                    let test = prog.test(t);
                    let decl = prog.qualified(&test.info);
                    if !test.cases.is_empty() {
                        for (i, c) in test.cases.iter().enumerate() {
                            let what = case(low, &decl, CaseTarget::Test(t), c)?;
                            push(&mut out, format!("{decl} case[{i}]"), CheckKind::Case, &decl, what);
                        }
                    } else if !test.params.is_empty() {
                        push(&mut out, decl.clone(), CheckKind::Property, &decl, CheckWhat::Property(t));
                    } else {
                        push(&mut out, decl.clone(), CheckKind::Test, &decl, CheckWhat::Test(t));
                    }
                }
                ir::DeclRef::Law(l) => {
                    let decl = prog.qualified(&prog.law(l).info);
                    push(&mut out, decl.clone(), CheckKind::Law, &decl, CheckWhat::Law(l));
                }
                _ => {}
            }
        }
    }
    Ok(out)
}
