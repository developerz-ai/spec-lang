//! A task that waits for itself: it calls a task that has a run of its own, and that run is its own, or one that comes to
//! wait for it. Only what the text shows for certain is said here. What another key leads to a run finds (`F-BLOCKED`).

use spec_lang_diag::Diag;
use spec_lang_ir::visit::walk_expr;
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

/// Which parameter of the first task each parameter of a called one is for certain.
type Given = Vec<Option<usize>>;

/// How a task is reached: by the call in the body of the first, and the names after it.
type Way = (Span, Vec<RuleId>);

/// `E-DECL-CYCLE` at the call of `task` that leads back to its own run. Of several tasks that wait for each other the
/// first says it: `rings` has those that were said.
pub(crate) fn for_itself(p: &Program, task: RuleId, rings: &mut BTreeSet<BTreeSet<RuleId>>) -> Option<Diag> {
    let first = p.rule(task);
    let key = of_parameters(p, first)?;
    let same: Given = (0..first.params.len()).map(Some).collect();
    let mut todo: Vec<(RuleId, Given, Option<Way>)> = vec![(task, same, None)];
    let mut seen = BTreeSet::new();
    while let Some((r, given, way)) = todo.pop() {
        for (called, args, at) in waited_for(p, r) {
            let is_param = |e: &Expr| match &e.kind {
                ExprKind::Local(name) => p.rule(r).params.iter().position(|x| x.name == *name),
                _ => None,
            };
            let passed: Given = args.iter().map(|a| given[is_param(a.as_ref()?)?]).collect();
            let (at, mut names) = way.clone().unwrap_or((at, Vec::new()));
            if called == task {
                if key.iter().all(|i| passed.get(*i) == Some(&Some(*i))) {
                    let ring = names.iter().copied().chain([task]).collect();
                    return rings.insert(ring).then(|| waits(p, first, at, &names));
                }
                continue;
            }
            if seen.insert((called, passed.clone())) {
                names.push(called);
                todo.push((called, passed, Some((at, names))));
            }
        }
    }
    None
}

fn waits(p: &Program, task: &RuleDecl, at: Span, names: &[RuleId]) -> Diag {
    let name = &task.info.name;
    let way: String = names.iter().map(|r| format!("calls `{}`, which ", p.rule(*r).info.name)).collect();
    let what = format!("`{name}` waits for itself: it {way}calls `{name}` with the same key, and that run is this one");
    Diag::error("E-DECL-CYCLE", at, what)
        .with_decl(p.qualified(&task.info))
        .with_expected("a call with another key, or a `start`, which waits for nothing", format!("a call of `{name}`"))
}

/// The parameters that the key of `task` is made of. `None` without a key, and where it is made of anything that may be
/// another at the next call: a state, the time.
fn of_parameters(p: &Program, task: &RuleDecl) -> Option<BTreeSet<usize>> {
    let (mut of, mut is_fixed) = (BTreeSet::new(), true);
    walk_expr(p, task.idempotent.as_ref()?, &mut |x| match &x.kind {
        ExprKind::Local(name) => of.extend(task.params.iter().position(|x| x.name == *name)),
        ExprKind::State(_) | ExprKind::EffectRead(_) => is_fixed = false,
        ExprKind::Call { callee: Callee::Fn(_) | Callee::Rule(_) | Callee::Effect(_) | Callee::Word(_), .. } => {
            is_fixed = false;
        }
        _ => {}
    });
    is_fixed.then_some(of)
}

/// The tasks that the body of `r` calls and has to wait for, with their arguments. In a `race` another branch may end it.
fn waited_for(p: &Program, r: RuleId) -> Vec<(RuleId, &Args, Span)> {
    let (mut calls, mut races) = (Vec::new(), Vec::new());
    if let Some(body) = p.rule(r).body.expr() {
        walk_expr(p, body, &mut |x| match &x.kind {
            ExprKind::Call { callee: Callee::Rule(r), args, .. } if p.rule(*r).kind == RuleKind::Task => {
                calls.push((*r, args, x.span));
            }
            ExprKind::Race { .. } => races.push(x.span),
            _ => {}
        });
    }
    let is_inside = |at: Span| races.iter().any(|race| race.file == at.file && race.lo <= at.lo && at.hi <= race.hi);
    calls.retain(|(_, _, at)| !is_inside(*at));
    calls
}
