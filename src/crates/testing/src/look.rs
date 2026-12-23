//! A test run by somebody who looks: one statement after another, what each answered and what it changed. A rule that
//! refuses has changed nothing, so such a run goes on where a check would end.

use crate::law::render::{changed, changes};
use crate::runner::Runner;
use crate::scenario::halt_diag;
use spec_lang_diag::Diag;
use spec_lang_engine::display::{show, show_as};
use spec_lang_engine::{Env, Flow, Halt, Interp, Value};
use spec_lang_ir::{DeclRef, Stmt, StmtKind, TestId};
use spec_lang_types::Checked;
use spec_lang_world::Config;

/// One statement that ran.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Looked {
    /// What it gave, `fail Full` for a refusal; `None` for a statement that gives nothing.
    pub answer: Option<String>,
    /// The state entries that are different now, `cards[Ana]: absent -> 1`, and what the outside world was told.
    pub changed: Vec<String>,
}

/// Run a test without parameters, and give what its statements did up to one that stops it, and why that one does.
pub fn look(program: &Checked, config: Config, test: TestId) -> (Vec<Looked>, Option<Diag>) {
    let p = &program.prog;
    let decl = p.test(test);
    let started = Runner::new(program, config).given(test);
    let Some(mut it) = started else {
        let why = "the world the test begins in cannot be made";
        return (Vec::new(), Some(Diag::error("E-RUNTIME", decl.info.name_span, why)));
    };
    let mut env = match it.bind(&decl.info, &[], Vec::new()) {
        Ok(env) => env,
        Err(h) => return (Vec::new(), Some(halt_diag(p, h, Some(decl.info.name_span)))),
    };
    let mut seen = Vec::new();
    for s in &decl.body.stmts {
        let (before, handlers) = (it.world.clone(), it.handlers.clone());
        let answer = match step(&mut it, &mut env, s) {
            Ok((answer, goes_on)) => {
                let mut changed = changes(&before, &it.world, p, |s| match s.info.module == decl.info.module {
                    true => s.info.name.clone(),
                    false => p.qualified(&s.info),
                });
                changed.extend(told(&it, &handlers));
                seen.push(Looked { answer, changed });
                goes_on
            }
            Err(h) => return (seen, Some(halt_diag(p, h, Some(s.span)))),
        };
        if !answer {
            break;
        }
    }
    (seen, None)
}

/// What the pretends of handlers keep that they did not before: `out.sent: "Ana has 1"` is a line more of a list.
fn told(it: &Interp<'_>, before: &[Vec<Value>]) -> Vec<String> {
    let mut out = Vec::new();
    for (handler, installed) in &it.machine.installed {
        let name = &it.prog.info(DeclRef::Handler(*handler)).name;
        let (Some(b), Some(a)) = (before.get(handler.index()), it.handlers.get(handler.index())) else { continue };
        for (param, (b, a)) in it.prog.pretend(installed.pretend).state.iter().zip(b.iter().zip(a)) {
            let labels = it.prog.labels_of(&param.labels, &param.ty);
            match (b, a) {
                _ if b == a => {}
                (Value::List(b), Value::List(a)) if a.starts_with(b) => {
                    let told = |v| format!("{name}.{}: {}", param.name, show_as(it.prog, labels, v));
                    out.extend(a.iter().skip(b.len()).map(told));
                }
                _ => out.extend(changed(it.prog, &format!("{name}.{}", param.name), labels, b, a)),
            }
        }
    }
    out
}

/// What a statement gives, and whether the next one runs.
fn step(it: &mut Interp<'_>, env: &mut Env, s: &Stmt) -> Result<(Option<String>, bool), Halt> {
    let shown = |it: &Interp<'_>, at, v: &Value| (*v != Value::Unit).then(|| it.told(at, v));
    if let StmtKind::Expr(e) = &s.kind {
        // Beside the run: as a statement it says nothing of what it gives.
        let gives = it.fork().eval_in(&mut env.clone(), e);
        match gives {
            Err(Halt::Fail(f)) => return Ok((Some(show(it.prog, &Value::Failure(f))), true)),
            Err(h) => return Err(h),
            Ok(v) => {
                let flow = it.exec(env, s)?;
                return Ok((shown(it, e.span, &v), matches!(flow, Flow::Normal)));
            }
        }
    }
    let flow = it.exec(env, s)?;
    let bound = match &s.kind {
        StmtKind::Let { name, .. } => env.get(*name).and_then(|v| shown(it, s.span, v)),
        _ => None,
    };
    Ok((bound, matches!(flow, Flow::Normal)))
}
