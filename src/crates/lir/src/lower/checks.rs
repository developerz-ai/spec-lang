//! Tests, laws, and the list of checks in the order `spec-lang test` runs them.

use super::{Code, Lowerer, R, decls, refuse};
use crate::node::{ExprKind, Place, PlaceRoot};
use crate::program::*;
use crate::ty::LTy;
use spec_lang_diag::Diag;
use spec_lang_ir as ir;
use spec_lang_ir::laws::{binds_stored, narrowing, start_rules, whole_decides};
use spec_lang_ir::{DeclRef, EngineOp, LawId, Mentions, TestId, mentions};

pub(super) fn lower_test(low: &mut Lowerer<'_>, id: TestId) -> R<Test> {
    let prog = low.prog;
    let d = prog.test(id);
    refuse::declaration(&d.info)?;
    refuse::params(&d.params)?;
    let info = low.info(&d.info);
    let mut given = Vec::new();
    // The engine puts such worlds together; no backend does. A pretend is installed before all of them, wherever it is.
    let mut worlds = d.given.iter().filter(|g| !matches!(g, ir::Given::Install { .. })).skip(1);
    let after = worlds.find_map(|g| if let ir::Given::Test { span, .. } = g { Some(*span) } else { None });
    if let Some(span) = after {
        return Err(Diag::unsupported(span, "a test after another item of a `@given`"));
    }
    for g in &d.given {
        given.push(match g {
            ir::Given::Place { place, value, .. } => {
                let ir::PlaceRoot::State(state) = &place.root else {
                    return Err(Diag::unsupported(place.span, "a place that is no state in `@given`"));
                };
                if !place.path.is_empty() {
                    return Err(Diag::unsupported(place.span, "a place inside a state in `@given`"));
                }
                let place = Place {
                    root: PlaceRoot::State(*state),
                    path: Vec::new(),
                    ty: low.erase(&prog.state(*state).ty),
                    check: Some(low.dty(&prog.state(*state).ty)),
                    trusted: false,
                    key: None,
                    around: Vec::new(),
                };
                Given::Place { place, value: Code::new(low, info.qualified.clone()).expr(value)? }
            }
            ir::Given::Test { test, .. } => Given::Test(*test),
            ir::Given::Do { call, span } => {
                let call = Code::new(low, info.qualified.clone()).expr(call)?;
                let ExprKind::Engine { op: EngineOp::ClockAt | EngineOp::RandomSeed, .. } = call.kind else {
                    return Err(Diag::unsupported(*span, "a call in `@given`"));
                };
                Given::Do(call)
            }
            ir::Given::Install { pretend, args, .. } => {
                let mut told = Vec::new();
                for a in args.iter() {
                    told.push(a.as_ref().map(|a| Code::new(low, info.qualified.clone()).expr(a)).transpose()?);
                }
                Given::Install { pretend: *pretend, args: told }
            }
        });
    }
    let mut t = Code::new(low, info.qualified.clone());
    let params = decls::params(&mut t, &d.params)?;
    let result = t.low.result(ir::DeclRef::Test(id), d.result.as_ref())?;
    let body = t.value_block(&d.body, result.clone())?;
    let result_check = d.result.as_ref().map(|r| t.low.dty(r));
    let mentions = if params.is_empty() { Mentions::default() } else { mentions(prog, ir::DeclRef::Test(id)) };
    Ok(Test { info, params, result, result_check, given, body, mentions })
}

pub(super) fn lower_law(low: &mut Lowerer<'_>, id: LawId) -> R<Law> {
    let prog = low.prog;
    let d = prog.law(id);
    refuse::declaration(&d.info)?;
    if let Some(g) = d.given.first() {
        return Err(Diag::unsupported(g.span(), "a `@given` on a law"));
    }
    refuse::params(&d.params)?;
    let info = low.info(&d.info);
    let traced = d.trace();
    let rules = || traced.map(|(_, set)| set.rules.clone()).unwrap_or_default();
    let mut t = Code::new(low, info.qualified.clone());
    let params = decls::params(&mut t, &d.params)?;
    let steps = traced.and_then(|(i, _)| params.get(i)).map(|p| &p.ty);
    let caused = if let Some(LTy::Trace(rules)) = steps { rules.clone() } else { Vec::new() };
    let body = t.expr(&d.body)?;
    Ok(Law {
        info,
        params,
        trace: traced.map(|(i, _)| i),
        traced: rules(),
        fires: Vec::new(),
        start_rules: traced.map(|(_, set)| start_rules(prog, set)).unwrap_or_default(),
        whole_decides: whole_decides(prog, id),
        starts_under: narrowing(prog, id),
        binds_stored: binds_stored(prog, id),
        caused,
        // Nothing here falls due or can be cut short.
        deadlines: Vec::new(),
        crash: false,
        timed: traced.is_some_and(|(_, set)| prog.is_timed(set)),
        horizon: None,
        eventually: false,
        body,
        mentions: mentions(prog, DeclRef::Law(id)),
    })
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
                        let what = case(low, &decl, CaseTarget::Fn(f), c)?;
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
