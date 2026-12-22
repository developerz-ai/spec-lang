//! Tests, laws, and the list of checks in the order `spec-lang test` runs them.

use super::{Lowerer, R, Typer, decls, id32, refuse};
use crate::node::{Expected, Place, PlaceRoot};
use crate::program::*;
use crate::ty::LTy;
use spec_lang_diag::Diag;
use spec_lang_ir as ir;
use spec_lang_ir::laws::{binds_stored, narrowing, whole_decides};
use spec_lang_ir::visit::reaches_foreign;
use spec_lang_ir::{LawId, ModuleId, RuleId, TestId};

pub(super) fn lower_test(low: &mut Lowerer<'_>, id: TestId) -> R<Test> {
    let prog = low.prog;
    let d = prog.test(id);
    refuse::declaration(&d.info, &[])?;
    refuse::params(&d.params)?;
    let info = low.info(&d.info);
    let mut given = Vec::new();
    for g in &d.given {
        given.push(match g {
            ir::Given::Place { place, value, .. } => {
                let ir::PlaceRoot::State(state) = &place.root else {
                    return Err(Diag::unsupported(place.span, "a place that is no state in `@given`"));
                };
                if !place.path.is_empty() {
                    return Err(Diag::unsupported(place.span, "a place inside a state in `@given`"));
                }
                let want = low.erase(&prog.state(*state).ty);
                let mut t = Typer::new(low, info.qualified.clone());
                let mut v = t.expr_as(value, &want)?;
                t.finish_expr(&mut v);
                let place = Place {
                    root: PlaceRoot::State(*state),
                    path: Vec::new(),
                    ty: want,
                    check: Some(low.dty(&prog.state(*state).ty)),
                    key: None,
                    around: Vec::new(),
                };
                Given::Place { place, value: v }
            }
            ir::Given::Test { test, .. } => Given::Test(*test),
            ir::Given::Do { span, .. } => return Err(Diag::unsupported(*span, "a call in `@given`")),
            ir::Given::Install { span, .. } => return Err(Diag::unsupported(*span, "a handler in `@given`")),
        });
    }
    let mut t = Typer::new(low, info.qualified.clone());
    let params = decls::params(&mut t, &d.params)?;
    let mut body = t.value_block(&d.body)?;
    let declared = d.result.as_ref().map(|r| (t.low.erase(r), t.low.dty(r)));
    if let Some((want, _)) = &declared {
        t.unify(&body.ty, want, d.body.span)?;
    }
    t.finish_block(&mut body);
    let result = match &body.ty {
        LTy::Never => LTy::Unit,
        ty => ty.clone(),
    };
    Ok(Test { info, params, result, result_check: declared.map(|(_, check)| check), given, body })
}

pub(super) fn lower_law(low: &mut Lowerer<'_>, id: LawId) -> R<Law> {
    let prog = low.prog;
    let d = prog.law(id);
    refuse::declaration(&d.info, &[])?;
    refuse::params(&d.params)?;
    let info = low.info(&d.info);
    let Some((trace, ir::TraceSet { rules: traced, .. })) = d.trace() else {
        return Err(spec_lang_diag::Diag::error("E-TYPE-MISMATCH", d.info.span, "a law needs a Trace parameter")
            .with_decl(info.qualified));
    };
    let mut t = Typer::new(low, info.qualified.clone());
    let params = decls::params(&mut t, &d.params)?;
    let mut body = t.expr_as(&d.body, &LTy::Bool)?;
    t.finish_expr(&mut body);
    Ok(Law {
        info,
        params,
        trace: Some(trace),
        traced: traced.to_vec(),
        start_rules: start_rules(prog, traced),
        whole_decides: whole_decides(prog, id),
        starts_under: narrowing(prog, id),
        binds_stored: binds_stored(prog, id),
        // A rule causes no other: nothing here waits, falls due or can be cut short.
        caused: traced.to_vec(),
        deadlines: Vec::new(),
        crash: false,
        timed: false,
        horizon: None,
        eventually: false,
        body,
    })
}

/// Every rule of the modules that own the traced rules, except one that can
/// reach a foreign body.
fn start_rules(prog: &ir::Program, traced: &[RuleId]) -> Vec<RuleId> {
    let modules: Vec<ModuleId> = traced.iter().map(|r| prog.rule(*r).info.module).collect();
    (0..prog.rules.len())
        .map(|i| RuleId(id32(i)))
        .filter(|r| modules.contains(&prog.rule(*r).info.module) && !reaches_foreign(prog, *r))
        .collect()
}

/// One `@cases` row of a target that gives a `result`.
fn case<'p>(low: &mut Lowerer<'p>, decl: &str, target: CaseTarget, result: &LTy, case: &'p ir::Case) -> R<CheckWhat> {
    let prog = low.prog;
    let ps: &[ir::Param] = match target {
        CaseTarget::Fn(f) => &prog.func(f).params,
        CaseTarget::Test(t) => &prog.test(t).params,
    };
    let mut t = Typer::new(low, decl.to_string());
    let mut args = Vec::new();
    for (a, p) in case.args.iter().zip(ps) {
        args.push(match a {
            Some(x) => {
                let want = t.low.erase(&p.ty);
                let mut v = t.expr_as(x, &want)?;
                t.finish_expr(&mut v);
                Some(v)
            }
            None => None,
        });
    }
    let mut expect = t.expected(&case.expect, result)?;
    match &mut expect {
        Expected::Value(v) => t.finish_expr(v),
        Expected::Fail { args, .. } => args.iter_mut().for_each(|a| t.finish_expr(a)),
    }
    Ok(CheckWhat::Case { target, args, expect })
}

/// Every check: modules by name, declarations in order; a `fn`'s rows, a
/// test's rows or the test itself (a property when it has parameters), a law.
/// `tests` holds every test, lowered.
pub(super) fn checks(low: &mut Lowerer<'_>, tests: &[Test]) -> R<Vec<Check>> {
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
                        let result = low.fn_result(f)?;
                        let what = case(low, &decl, CaseTarget::Fn(f), &result, c)?;
                        push(&mut out, format!("{decl} case[{i}]"), CheckKind::Case, &decl, what);
                    }
                }
                ir::DeclRef::Test(t) => {
                    let test = prog.test(t);
                    let decl = prog.qualified(&test.info);
                    if !test.cases.is_empty() {
                        for (i, c) in test.cases.iter().enumerate() {
                            let what = case(low, &decl, CaseTarget::Test(t), &tests[t.index()].result, c)?;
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
