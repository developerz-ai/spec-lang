//! What a task does twice. `@retry` begins again with the first step, so a rule that is a step of it has to give the
//! same the second time, or say with `@idempotent` that it is done once, or the task says with `@assume` why twice is
//! right (card, Rules and effects).

use crate::effects::{Effects, direct};
use spec_lang_diag::{Diag, Edit};
use spec_lang_ir::visit::{walk_expr, walk_stmts_in_expr};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_types::{Type, Typed};
use std::collections::BTreeSet;

/// `E-OPEN` for each step of a task that is tried again and would do something else then; `E-UNSUPPORTED` for a task
/// that another one calls and that has a run or tries of its own.
pub(crate) fn check_repeat(p: &Program, typed: &Typed, rules: &[Effects]) -> Vec<Diag> {
    let mut out = Vec::new();
    for (id, task) in (0..).map(RuleId).zip(&p.rules) {
        if task.kind != RuleKind::Task || p.is_core(&task.info) {
            continue;
        }
        let (steps, _) = calls_in(p, task);
        let of_task = |r: &RuleId| p.rule(*r).kind == RuleKind::Task;
        for (r, at) in steps.iter().filter(|(r, _)| of_task(r)) {
            let callee = p.rule(*r);
            if callee.idempotent.is_some() || !callee.retry.is_empty() {
                let what = "a call, from a task, of a task with `@idempotent` or `@retry`: `start` it";
                out.push(Diag::unsupported(*at, what).with_decl(p.qualified(&task.info)));
            }
        }
        if task.retry.iter().any(|r| r.on.is_some()) {
            let fails = failures(p, task);
            let unknown = task.retry.iter().filter_map(|r| r.on.as_ref()).filter(|e| !fails.contains(e.name.as_str()));
            out.extend(unknown.map(|e| never(p, task, e, &fails)));
        }
        out.extend(stopped_without_value(p, typed, id));
        if task.info.assume.is_some() || !task.retry.iter().any(|r| r.tries > 1) {
            continue;
        }
        let (all, starts) = steps_with(p, task);
        let written: BTreeSet<StateId> =
            all.iter().flat_map(|(r, _)| rules[r.index()].writes.iter().copied()).collect();
        let mut asked = BTreeSet::new();
        for (r, at) in all.into_iter().filter(|(r, _)| !of_task(r)) {
            let twice = Twice { p, rules, written: &written };
            if let Some(why) = twice.of(r)
                && asked.insert(r)
            {
                out.push(question(p, task, r, at, &format!("`{}` again, and the second time it {why}", name(p, r))));
            }
        }
        for (r, at) in starts.into_iter().filter(|(r, _)| p.rule(*r).idempotent.is_none()) {
            out.push(question(p, task, r, at, &format!("this start again: one more run of `{}`", name(p, r))));
        }
    }
    out
}

/// Rules and tasks, each with where it is named.
type Named = Vec<(RuleId, Span)>;

/// What the body of `task` calls, and what it starts.
fn calls_in(p: &Program, task: &RuleDecl) -> (Named, Named) {
    let (mut calls, mut starts) = (Vec::new(), Vec::new());
    if let Some(body) = task.body.expr() {
        walk_expr(p, body, &mut |x| match &x.kind {
            ExprKind::Call { callee: Callee::Rule(r), .. } => calls.push((*r, x.span)),
            ExprKind::Start { task, .. } => starts.push((*task, x.span)),
            _ => {}
        });
    }
    (calls, starts)
}

/// [`calls_in`] of `task` and of every task that it calls: the steps of that one are steps of `task`.
fn steps_with(p: &Program, task: &RuleDecl) -> (Named, Named) {
    let (mut calls, mut starts) = calls_in(p, task);
    let (mut seen, mut at) = (BTreeSet::new(), 0);
    while let Some((r, _)) = calls.get(at) {
        let callee = p.rule(*r);
        if callee.kind == RuleKind::Task && seen.insert(*r) {
            let (more, started) = calls_in(p, callee);
            calls.extend(more);
            starts.extend(started);
        }
        at += 1;
    }
    (calls, starts)
}

/// What fails without a `fail` in the text: a read of what is not there, a division, a key, a commit, a time.
const OF_THE_ENGINE: &[&str] = &["Contended", "DivByZero", "KeyReused", "Missing", "Overrun", "Timeout", "Uneven"];

/// The names of the failures that `task` may end with: those of all it calls, and more where a call catches one.
fn failures<'p>(p: &'p Program, task: &'p RuleDecl) -> BTreeSet<&'p str> {
    let mut out: BTreeSet<&str> = OF_THE_ENGINE.iter().copied().collect();
    let of_rule = |r: &'p RuleDecl| ([&r.access[..], &r.guards[..]], &r.body);
    let (mut seen, mut todo) = (BTreeSet::new(), vec![of_rule(task)]);
    while let Some((guards, body)) = todo.pop() {
        out.extend(guards.into_iter().flatten().map(|g| g.error.error.name.as_str()));
        let Some(body) = body.expr() else { continue };
        walk_expr(p, body, &mut |x| match &x.kind {
            ExprKind::Fail(f) => drop(out.insert(&f.error.name)),
            ExprKind::Call { callee: Callee::Rule(r), .. } if seen.insert(DeclRef::Rule(*r)) => {
                todo.push(of_rule(p.rule(*r)));
            }
            ExprKind::Call { callee: Callee::Fn(f), .. } if seen.insert(DeclRef::Fn(*f)) => {
                todo.push(([&p.func(*f).access[..], &[]], &p.func(*f).body));
            }
            ExprKind::Call { callee: Callee::Effect(e), .. } | ExprKind::EffectRead(e) => {
                out.extend(p.effect_op(*e).and_then(|op| op.fails.as_deref()));
            }
            _ => {}
        });
    }
    out
}

/// `@within(d, over: stop)` ends a task well, so whoever calls it gets its value: there is none.
fn stopped_without_value(p: &Program, typed: &Typed, task: RuleId) -> Option<Diag> {
    let d = p.rule(task);
    let within = d.budget.within.as_ref().filter(|w| w.over == Over::Stop)?;
    let nothing = match (&d.result, typed.results.get(&DeclRef::Rule(task))) {
        (Some(written), _) => *written == Ty::Unit,
        (None, found) => found.is_none_or(|t| matches!(t, Type::Unit | Type::Never | Type::Error)),
    };
    if nothing {
        return None;
    }
    let what = "a task that `over: stop` ends has no value to give: take `over: refuse`";
    Some(Diag::error("E-NOTE-ARG", within.span, what).with_decl(p.qualified(&d.info)))
}

/// A clause of `@retry` that is for nothing.
fn never(p: &Program, task: &RuleDecl, e: &ErrorRef, fails: &BTreeSet<&str>) -> Diag {
    let what = format!("nothing that `{}` does fails `{}`: it is never tried again for that", task.info.name, e.name);
    let known: Vec<&str> = fails.iter().copied().filter(|f| !OF_THE_ENGINE.contains(f)).collect();
    Diag::error("E-NOTE-ARG", e.span, what)
        .with_decl(p.qualified(&task.info))
        .with_expected(if known.is_empty() { "no `on:`".into() } else { known.join(", ") }, e.name.clone())
}

fn name(p: &Program, r: RuleId) -> &str {
    &p.rule(r).info.name
}

struct Twice<'a> {
    p: &'a Program,
    rules: &'a [Effects],
    /// Every state that a step of the task writes.
    written: &'a BTreeSet<StateId>,
}

impl Twice<'_> {
    /// Why a second call of `r` with the same arguments is not the first one again. `None`: it is, as far as the text
    /// says it. What writes nothing and causes nothing may be called as often as one likes.
    fn of(&self, r: RuleId) -> Option<String> {
        let eff = &self.rules[r.index()];
        if self.p.rule(r).idempotent.is_some() {
            return None;
        }
        if let Some(e) = eff.emits.first() {
            return Some(format!("emits `{}` again", self.p.event(*e).info.name));
        }
        let mut seen = BTreeSet::new();
        self.body(r, !eff.writes.is_empty(), &mut seen)
    }

    fn body(&self, r: RuleId, writes: bool, seen: &mut BTreeSet<RuleId>) -> Option<String> {
        let d = self.p.rule(r);
        if !seen.insert(r) || d.idempotent.is_some() {
            return None;
        }
        // What `@post` says is no part of what the rule does.
        let checked = d.guards.iter().chain(&d.access).map(|g| &g.cond).chain(d.pre.iter().map(|c| &c.cond));
        let exprs: Vec<&Expr> = checked.chain(d.body.expr()).collect();
        let mut why = None;
        let mut say = |text: String| {
            why.get_or_insert(text);
        };
        for e in &exprs {
            walk_expr(self.p, e, &mut |x| match &x.kind {
                ExprKind::Start { task, .. } if self.p.rule(*task).idempotent.is_none() => {
                    say(format!("starts `{}` again", self.p.rule(*task).info.name));
                }
                // Whoever is lent a place may add to what is there.
                ExprKind::Borrow { mutable: true, place: Place { root: PlaceRoot::State(s), .. } } => {
                    say(format!("lends `{}` again", self.p.state(*s).info.name));
                }
                _ => {}
            });
            walk_stmts_in_expr(self.p, e, &mut |s| {
                if let Some(text) = self.statement(s) {
                    say(text);
                }
            });
        }
        let eff = direct(self.p, &exprs);
        if writes && why.is_none() {
            let of_fns = eff.fns.iter().flat_map(|f| self.reads_of_fn(*f));
            let read = eff.reads.iter().copied().chain(of_fns).find(|s| self.written.contains(s));
            why = read.map(|s| format!("reads `{}`, which the steps have changed", self.p.state(s).info.name));
        }
        if writes && why.is_none() {
            why = self.of_the_moment(&eff);
        }
        why.or_else(|| eff.rules.iter().find_map(|r| self.body(*r, writes, seen)))
    }

    /// A write that adds to what is there.
    fn statement(&self, s: &Stmt) -> Option<String> {
        let state = |place: &Place| match place.root {
            PlaceRoot::State(s) => Some(self.p.state(s).info.name.clone()),
            _ => None,
        };
        match &s.kind {
            StmtKind::Mutate { place, op: MutOp::Push, .. } => Some(format!("adds to `{}` again", state(place)?)),
            // `m.remove(k)`, `set.insert(v)`: once or twice, the same is there. In a list everything moves.
            StmtKind::Mutate { place, .. } if self.may_be_a_list(place) => {
                Some(format!("moves the items of `{}` again", state(place)?))
            }
            StmtKind::MemberCall { place, name, .. } => Some(format!("calls `{name}` on `{}` again", state(place)?)),
            _ => None,
        }
    }

    fn may_be_a_list(&self, place: &Place) -> bool {
        match place.root {
            PlaceRoot::State(s) if place.path.is_empty() => !matches!(self.p.state(s).ty, Ty::Set(..) | Ty::Map(..)),
            PlaceRoot::State(_) => true,
            _ => false,
        }
    }

    /// Whether what it writes may be made of the time or of chance.
    fn of_the_moment(&self, eff: &Effects) -> Option<String> {
        let core = |h: &&Handler| self.p.is_core(&h.info);
        let labels: BTreeSet<&String> = self.p.handlers.iter().filter(core).flat_map(|h| &h.labels).collect();
        eff.world.iter().find(|w| labels.contains(w)).map(|w| match w.as_str() {
            "clock.read" => "reads the clock, which has moved".to_string(),
            _ => "draws again".to_string(),
        })
    }

    fn reads_of_fn(&self, f: FnId) -> BTreeSet<StateId> {
        let (mut out, mut seen, mut todo) = (BTreeSet::new(), BTreeSet::new(), vec![f]);
        while let Some(f) = todo.pop() {
            if seen.insert(f) {
                let eff = crate::effects::of_fn(self.p, self.p.func(f));
                out.extend(eff.reads);
                todo.extend(eff.fns);
            }
        }
        out
    }
}

/// Two behaviours, and only the author knows which one is meant. An `Id` that the step takes says which call it is, so it
/// is offered as the key: two calls with another first argument alike may be two that are both wanted. Why a step is right
/// each time nobody else can say.
fn question(p: &Program, task: &RuleDecl, r: RuleId, at: Span, again: &str) -> Diag {
    let (step, what) = (name(p, r), format!("`@retry` does {again}"));
    let info = &p.rule(r).info;
    let id = p.rule(r).params.iter().find(|x| matches!(x.ty, Ty::Id(_)));
    let key = id.or(p.rule(r).params.first()).map_or("..", |x| x.name.as_str());
    let begins = Span::new(info.span.file, info.span.lo, info.span.lo);
    let keyed = id.filter(|_| p.modules[info.module.index()].library.is_none());
    let keyed = keyed.map(|_| Edit { span: begins, text: format!("@idempotent({key})\n") });
    Diag::error("E-OPEN", at, what)
        .with_decl(p.qualified(&task.info))
        .with_alternative("once for all tries", keyed.into_iter().collect())
        .with_alternative("once for each try", Vec::new())
        .with_note(format!(
            "once: `@idempotent({key})` on `{step}`, with a key that is the same in each try; each time: \
             `@assume(\"why that is right\")` on `{}`, which every report lists",
            task.info.name
        ))
}
