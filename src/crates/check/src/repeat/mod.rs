//! What a task does twice. `@retry` begins again with the first step, so a rule that is a step of it has to give the
//! same the second time, or say with `@idempotent` that it is done once, or the task says with `@assume` why twice is
//! right (card, Rules and effects). So has a call of somebody outside: it is asked again, under the same key.
//!
//! | Module | Is |
//! |---|---|
//! | here | the steps that are rules, starts and tasks, each by what it does |
//! | `next` | what a value is in the next try: the same, another one, or nobody knows |
//! | `tries` | one try, read for that |
//! | `keys` | what is said of a call outside that has another key then |
//! | `last` | whether a step is the last one, behind which nothing fails |

mod keys;
mod last;
mod next;
mod tries;

use crate::effects::{Effects, direct};
use crate::fails::Fails;
use keys::Repeated;
use last::Last;
use spec_lang_diag::Diag;
use spec_lang_ir::visit::{walk_expr, walk_stmts_in_expr};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_types::{Type, Typed};
use std::collections::BTreeSet;
use tries::{Again, Causes, Does, Try, Whole};
pub(crate) use tries::{StandsBy, stands_by};

/// `E-OPEN` for each step of a task that is tried again and would do something else then; `E-DECL-CYCLE` for a task that
/// waits for itself.
pub(crate) fn check_repeat(
    p: &Program,
    typed: &Typed,
    (fns, rules): (&[Effects], &[Effects]),
    fails: &Fails<'_>,
) -> Vec<Diag> {
    let whole = whole(p, typed, (fns, rules), fails);
    let (mut out, mut rings) = (Vec::new(), BTreeSet::new());
    // A task that several call is read with each of them, and what is wrong in it is told once.
    let mut said: Vec<Option<Span>> = Vec::new();
    for (id, task) in (0..).map(RuleId).zip(&p.rules) {
        if task.kind != RuleKind::Task || p.is_core(&task.info) {
            continue;
        }
        let of_task = |r: &RuleId| p.rule(*r).kind == RuleKind::Task;
        out.extend(crate::waits::for_itself(p, id, &mut rings));
        if task.retry.iter().any(|r| r.on.is_some()) {
            let fails = failures(p, task);
            let unknown = task.retry.iter().filter_map(|r| r.on.as_ref()).filter(|e| !fails.contains(e.name.as_str()));
            out.extend(unknown.map(|e| never(p, task, e, &fails)));
        }
        out.extend(stopped_without_value(p, typed, id));
        if task.info.assume.is_some() {
            continue;
        }
        let tries = task.retry.iter().map(|r| r.tries).max().filter(|n| *n > 1);
        let once = Try::of(&whole, id);
        let (all, starts) = steps_with(p, task);
        let repeated = Repeated { p, rules, task, tries, steps: &all };
        let too_large = (once.is_out && whole.asking.contains(&id)).then(|| repeated.too_large());
        let can_be_tried_again = tries.is_some() || task.idempotent.is_some();
        let mut found = repeated.in_one_try(&once);
        if can_be_tried_again {
            repeated.in_the_next_try(&once, &mut found);
            found.extend(too_large);
        }
        for d in found {
            if !said.contains(&d.span) {
                said.push(d.span);
                out.push(d);
            }
        }
        if !can_be_tried_again {
            continue;
        }
        // Whoever starts a task again that failed does by hand what `@retry` does by itself: it is asked of what may cost money.
        let is_told = |r: &RuleId| tries.is_some() || whole.asking.contains(r);
        let is_asking = whole.asking.contains(&id);
        // Behind the last step nothing fails, so nobody does it twice.
        let is_booked = |at: Span| is_asking && !Last { p, fails }.is(task, at);
        let written: BTreeSet<StateId> =
            all.iter().flat_map(|(r, _)| rules[r.index()].writes.iter().copied()).collect();
        let mut asked = BTreeSet::new();
        for (r, at) in all.iter().copied().filter(|(r, at)| !of_task(r) && (is_told(r) || is_booked(*at))) {
            let twice = Twice { p, rules, written: &written };
            if let Some(why) = twice.of(r)
                && asked.insert(r)
            {
                let again = format!("`{}` again, and the second time it {why}", name(p, r));
                out.push(question(&repeated, r, at, &again));
            }
        }
        let is_again = |x: &Again| match x.does {
            Does::MovedOn { .. } | Does::Turns { .. } | Does::Undone(..) => tries.is_some() || is_asking,
            _ => is_told(&x.rule),
        };
        for again in once.again.iter().filter(|x| is_again(x) && asked.insert(x.rule)) {
            out.push(repeated.step(again));
        }
        for (r, at) in
            starts.into_iter().filter(|(r, at)| p.rule(*r).idempotent.is_none() && (is_told(r) || is_booked(*at)))
        {
            out.push(question(&repeated, r, at, &format!("this start again: one more run of `{}`", name(p, r))));
        }
    }
    out
}

/// How many steps a try of each task takes, by its name; `None` where not every try takes as many. The number of a step is
/// the key of a call outside, so it has to be what the LIR makes of the task.
pub fn steps_of_tasks(p: &Program, typed: &Typed) -> Vec<(String, Option<u32>)> {
    let (fns, rules) = crate::effects::infer(p);
    let fails = Fails::of(p, typed);
    let whole = whole(p, typed, (&fns, &rules), &fails);
    let tasks = (0..).map(RuleId).zip(&p.rules).filter(|(_, r)| r.kind == RuleKind::Task);
    tasks.map(|(id, r)| (p.qualified(&r.info), Try::of(&whole, id).steps())).collect()
}

fn whole<'a, 'p>(
    p: &'p Program,
    typed: &'a Typed,
    (fns, rules): (&'a [Effects], &'a [Effects]),
    fails: &'a Fails<'p>,
) -> Whole<'a, 'p> {
    let mut written = p.moved_by_time();
    written.extend(rules.iter().flat_map(|r| &r.writes));
    Whole { p, typed, fns, fails, written, asking: asking(p), causes: Causes::new(p) }
}

/// The rules and tasks that ask somebody outside for more than an answer, or that cause one to run that does: by a call, a
/// start or an event.
fn asking(p: &Program) -> BTreeSet<RuleId> {
    let mut out = BTreeSet::new();
    loop {
        let before = out.len();
        for (id, r) in (0..).map(RuleId).zip(&p.rules) {
            let Some(body) = r.body.expr().filter(|_| !out.contains(&id)) else { continue };
            let mut asks = false;
            walk_expr(p, body, &mut |x| {
                asks |= match &x.kind {
                    ExprKind::Call { callee: Callee::Rule(r), args, .. } => {
                        out.contains(r) || does_more(&p.rule(*r).params, args)
                    }
                    ExprKind::Call { callee: Callee::Effect(op), args, .. } => {
                        let params = p.effect_op(*op).and_then(|op| op.params.as_deref());
                        params.is_some_and(|params| does_more(params, args))
                    }
                    ExprKind::Start { task, .. } => out.contains(task),
                    ExprKind::Emit { event, .. } => {
                        p.event(*event).listeners.iter().any(|heard| out.contains(&heard.rule))
                    }
                    _ => false,
                }
            });
            if asks {
                out.insert(id);
            }
        }
        if out.len() == before {
            return out;
        }
    }
}

/// Whether a call of `params` says what it is when it is made twice, and not that it only asks.
fn does_more(params: &[Param], args: &Args) -> bool {
    let only_asks = |(i, x): (usize, &Param)| {
        let given = args.get(i).and_then(Option::as_ref).or(x.default.as_ref()).map(|x| &x.kind);
        matches!((&x.twice, given), (Some(spec_lang_ir::Twice::OnlyAsks(asks)), Some(ExprKind::Variant { tag, .. })) if tag == asks)
    };
    params.iter().any(|x| x.twice.is_some()) && !params.iter().enumerate().any(only_asks)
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

/// [`calls_in`] of `task` and of every task that it calls, whose steps come again with the call. Those of one with a key do
/// not: the call joins its run or gets its reply.
fn steps_with(p: &Program, task: &RuleDecl) -> (Named, Named) {
    let (mut calls, mut starts) = calls_in(p, task);
    let (mut seen, mut at) = (BTreeSet::new(), 0);
    while let Some((r, _)) = calls.get(at) {
        let callee = p.rule(*r);
        if callee.kind == RuleKind::Task && callee.idempotent.is_none() && seen.insert(*r) {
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

/// Two behaviours, and only the author knows which one is meant. No edit makes it once: a key that says less than which run
/// this is keeps the first one for ever. Why a step is right each time nobody else can say.
fn question(repeated: &Repeated<'_>, r: RuleId, at: Span, again: &str) -> Diag {
    let (p, task) = (repeated.p, repeated.task);
    let (step, what) = (name(p, r), format!("{} does {again}", repeated.who()));
    let of_key = |key: &Expr| format!("`{}`", p.snippet(key.span));
    let run = task.idempotent.as_ref().map_or("`run.key` of `use jobs;`".into(), of_key);
    Diag::error("E-OPEN", at, what)
        .about("E-OPEN/retry-step")
        .with_decl(p.qualified(&task.info))
        .with_alternative("once for all tries", Vec::new())
        .with_alternative("once for each try", Vec::new())
        .with_note(format!(
            "once: `@idempotent(..)` on `{step}`, with a key that names this run, {run}, and in a loop the item too; \
             each time: `@assume(\"why that is right\")` on `{}`, which every report lists",
            task.info.name
        ))
}
