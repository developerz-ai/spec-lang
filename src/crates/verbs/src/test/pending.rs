//! `E-PENDING`: a test that ended before what it started, and did not ask about it.

use crate::Loaded;
use spec_lang_cache::Tested;
use spec_lang_diag::Diag;
use spec_lang_ir::{Program, StmtKind, TestDecl};
use spec_lang_syntax::Span;
use spec_lang_testing::{Check, CheckResult, Table, checks};
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object};
use std::collections::BTreeMap;

/// The started tasks that still waited when a test of `tested` ended. A test may end so, but nothing in it says what
/// becomes of them.
pub(super) fn pending(loaded: &Loaded<Checked>, tested: &Tested) -> Vec<Diag> {
    let p = &loaded.program.prog;
    let left: Vec<&CheckResult> = tested.report.checks.iter().filter(|c| !c.pending.is_empty()).collect();
    if left.is_empty() {
        return Vec::new();
    }
    let all: BTreeMap<String, Check> = checks(p).into_iter().map(|c| (c.name(p), c)).collect();
    let mut found: Vec<Diag> = Vec::new();
    for result in left {
        let Some(Check::Test(t) | Check::Property(t) | Check::Row(Table::Test(t), _)) = all.get(&result.name) else {
            continue;
        };
        let test = p.test(*t);
        for one in &result.pending {
            let at = test.body.stmts.get(one.step as usize).map_or(test.info.name_span, |s| s.span);
            let [due, end] = one.times(p);
            let message =
                format!("`{}` still waits when the test ends, at {end}: try {} comes at {due}", one.task, one.tries);
            let mut d = Diag::warning("E-PENDING", at, message)
                .with_decl(&result.decl)
                .with_note("the test does not ask what becomes of it, so it passes whatever that is")
                .with_note("`tasks.drain()` lets it go on to its end; `tasks.dead` lists what gave up");
            if let Some((at, text)) = drained(p, test) {
                d = d.with_edit(at, text);
            }
            // Rows of one test leave the same behind.
            if !found.contains(&d) {
                found.push(d);
            }
        }
    }
    found
}

/// The same as data: for a tool that reads the result and not the text.
pub(super) fn pending_json(p: &Program, result: &CheckResult) -> Option<Json> {
    let one = |x: &spec_lang_testing::Pending| {
        let [due, end] = x.times(p);
        Object::new().set("task", &x.task).set("step", x.step).set("try", x.tries).set("due", due).set("end", end)
    };
    (!result.pending.is_empty()).then(|| result.pending.iter().map(one).collect())
}

/// Where `tasks.drain();` goes: behind the last step, or before the `return` that is it.
fn drained(p: &Program, test: &TestDecl) -> Option<(Span, String)> {
    let last = test.body.stmts.last()?;
    let text = &p.sources.get(last.span.file)?.text;
    let line = text.get(..last.span.lo as usize)?.rsplit('\n').next()?;
    let between = if line.trim().is_empty() { format!("\n{line}") } else { " ".to_string() };
    Some(if matches!(last.kind, StmtKind::Return(_)) {
        (Span { hi: last.span.lo, ..last.span }, format!("tasks.drain();{between}"))
    } else {
        (Span { lo: last.span.hi, ..last.span }, format!("{between}tasks.drain();"))
    })
}
