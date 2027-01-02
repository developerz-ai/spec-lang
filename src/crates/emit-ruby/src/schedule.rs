//! What waits and falls due, for the runtime: which of the program's states, rules and `fn`s are its clock, its queue and
//! its runs (`Lir.kernel`), and the nodes of a body that ask the machine for something.

use crate::code;
use crate::decls;
use crate::gen_::{Fx, Gen, R};
use crate::names;
use spec_lang_emit::Text;
use spec_lang_ir::{EngineOp, FnId, Over, RuleId, RuleKind, StateId};
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::program::{Fall, Kernel, OpKind, TaskRuns};
use spec_lang_lir::{GuardKind, Param};
use spec_lang_syntax::Span;

/// `p.schedule = Spec::Schedule.new(..)`.
pub(crate) fn entry(g: &Gen<'_>, k: &Kernel) -> R<String> {
    let lir = g.lir;
    let state = |s: StateId| format!(":{}", g.names.world[s.index()]);
    let rule = |r: RuleId| code::string(&lir.rule(r).info.qualified);
    let func = |f: FnId| code::string(&lir.func(f).info.qualified);
    let list = |items: Vec<String>| code::list("", "[", &items, "]");
    let waits = k.waits.iter().map(|w| {
        let given: Vec<String> = w.given.iter().map(bool::to_string).collect();
        code::call("Spec::Schedule::Wait.new", &[rule(w.rule), list(given), w.event.is_some().to_string()]).s
    });
    let falls = k.falls.iter().map(|f| {
        let (kind, of) = match f {
            Fall::Timer(i) => (":timer", i.to_string()),
            Fall::Deadline(r) => (":deadline", rule(*r)),
            Fall::Wake(i) => (":wake", i.to_string()),
        };
        format!("Spec::Schedule::Fall.new({kind}, {of})")
    });
    let timers = k
        .timers
        .iter()
        .map(|t| format!("Spec::Schedule::Timer.new({}, {}, {})", rule(t.rule), rule(t.fired), t.timeless));
    let since = k
        .since
        .iter()
        .map(|s| format!("Spec::Schedule::Since.new({}, {}, {})", state(s.state), state(s.since), func(s.stays)));
    let runs = k.runs.iter().map(|t| runs(g, t)).collect::<R<Vec<_>>>()?;
    let args = [
        ("now", state(k.now)),
        ("counters", state(k.counters)),
        ("ready", func(k.ready)),
        ("who", func(k.who)),
        ("unfinished", func(k.unfinished)),
        ("take", rule(k.take)),
        ("due", func(k.due)),
        ("set", rule(k.set)),
        ("forget", rule(k.forget)),
        ("index", k.index.as_ref().map_or("nil".into(), |i| rule(i.again))),
        ("crash", k.crash.map_or("nil".into(), rule)),
        ("waits", list(waits.collect())),
        ("falls", list(falls.collect())),
        ("timers", list(timers.collect())),
        ("runs", list(runs)),
        ("since", list(since.collect())),
        ("entry", format!("-> {{ {} }}", Fx::outside(g).type_ref(k.entry))),
        ("durations", list(lir.durations.iter().map(i128::to_string).collect())),
    ];
    let args = args.map(|(name, value)| format!("{name}: {value}"));
    Ok(format!("p.schedule = {}", code::call("Spec::Schedule.new", &args).s))
}

fn runs(g: &Gen<'_>, t: &TaskRuns) -> R<String> {
    let task = g.lir.rule(t.task);
    let rule = |r: RuleId| code::string(&g.lir.rule(r).info.qualified);
    let within = task.budget.within.map_or("nil".to_string(), |w| {
        let past = match w.over {
            Over::Report => ":report",
            Over::Stop => ":stop",
            Over::Refuse => ":refuse",
        };
        format!("[{}, {past}]", w.limit)
    });
    let access = if task.guards.iter().any(|g| g.kind == GuardKind::Access) {
        let mut fx = Fx::outside(g);
        let params = names::params(&task.params);
        task.params.iter().zip(&params).for_each(|(p, ruby)| fx.bind_named(&p.name, ruby));
        let mut lines = decls::argument_checks(&mut fx, &task.params)?;
        lines.extend(decls::guards(&mut fx, task.guards.iter().filter(|g| g.kind == GuardKind::Access))?);
        crate::expr::lambda_text(&params, &lines)
    } else {
        "nil".into()
    };
    let func = |f: FnId| code::string(&g.lir.func(f).info.qualified);
    let args = [
        ("task", rule(t.task)),
        ("runs", format!(":{}", g.names.world[t.runs.index()])),
        ("start", rule(t.start)),
        ("began", rule(t.began)),
        ("noted", func(t.noted)),
        ("note", rule(t.note)),
        ("wake", rule(t.wake)),
        ("well", rule(t.well)),
        ("failed", rule(t.failed)),
        ("within", within),
        ("access", access),
    ];
    let some = [
        ("facts", t.facts.map(func)),
        ("waits", t.called.map(|c| func(c.waits))),
        ("ended", t.called.map(|c| rule(c.ended))),
        ("hold", t.hold.map(rule)),
        ("said", t.asks.map(|a| func(a.said))),
        ("sleep", t.asks.and_then(|a| a.sleep).map(rule)),
    ];
    let args = args.into_iter().chain(some.into_iter().filter_map(|(name, value)| Some((name, value?))));
    let args: Vec<String> = args.map(|(name, value)| format!("{name}: {value}")).collect();
    Ok(code::call("Spec::Schedule::Runs.new", &args).s)
}

impl Fx<'_> {
    /// A call of a rule from outside every rule, by its name: `Spec.call("shop.pay", 1)`.
    pub(crate) fn call_outside(&mut self, r: RuleId, args: &[Option<Expr>]) -> R<Text> {
        let d = self.g.lir.rule(r);
        // A task that a task calls is a part of the same run.
        let how = if self.in_task && d.kind == RuleKind::Task { "Spec.inline" } else { "Spec.call" };
        let mut all = vec![code::string(&d.info.qualified)];
        for a in args {
            all.push(match a {
                Some(a) => self.expr(a)?.s,
                None => "Spec::ABSENT".into(),
            });
        }
        Ok(code::call(how, &all))
    }

    /// `Step`, `Await`, `Look`, `All` and `Race`.
    pub(crate) fn task_node(&mut self, e: &Expr) -> R<Text> {
        let (head, site, branches, timeout) = match &e.kind {
            ExprKind::Step { site, call } => {
                let is_asked = matches!(&call.kind, ExprKind::Effect { handler, op, .. }
                    if self.g.lir.handler(*handler).ops.get(*op as usize).is_some_and(|o| o.kind == OpKind::Task));
                let head = if is_asked { "ask" } else { "step" };
                return self.noted(&format!("Spec.{head}({site})"), call);
            }
            ExprKind::Await { site, task, start } => {
                let task = code::string(&self.g.lir.rule(*task).info.qualified);
                return self.noted(&format!("Spec.await({site}, {task})"), start);
            }
            ExprKind::Look { site, value } => return self.noted(&format!("Spec.look({site})"), value),
            ExprKind::All { site, branches } => ("Spec.all", site, branches, None),
            ExprKind::Race { site, branches, timeout } => ("Spec.race", site, branches, timeout.as_deref()),
            _ => return Err(self.g.unsupported(e.span, spec_lang_lir::pending::name(&e.kind))),
        };
        // The length of a timeout is known before any branch begins; nothing else reads what a branch writes.
        let timeout = timeout.map(|d| self.expr(d)).transpose()?;
        let mut args = vec![site.to_string()];
        for b in branches {
            let lines = self.in_block(|fx| fx.value_lines(b))?;
            args.push(crate::expr::lambda_text(&[], &lines));
        }
        args.extend(timeout.map(|d| format!("timeout: {}", d.s)));
        Ok(code::call(head, &args))
    }

    fn noted(&mut self, head: &str, of: &Expr) -> R<Text> {
        let lines = self.in_block(|fx| fx.value_lines(of))?;
        Ok(code::block(head, &[], &lines))
    }

    /// An operation of core.
    pub(crate) fn engine(&mut self, at: Span, op: EngineOp, args: &[Expr]) -> R<Text> {
        let name = match op {
            EngineOp::IdFresh => "Spec.fresh_id",
            EngineOp::RandomInt => "Spec.random_int",
            EngineOp::RandomToken => "Spec.random_token",
            EngineOp::RandomSeed => "Spec.machine.seed_words",
            EngineOp::ClockAt => "Spec.machine.clock_at",
            EngineOp::ClockAdvance => "Spec.machine.advance",
            EngineOp::TasksDrain => "Spec.machine.drain",
            EngineOp::StoreConflict => "Spec.machine.conflict",
            EngineOp::NetDuplicate => "Spec.machine.duplicate",
            EngineOp::NetDrop => "Spec.machine.drop",
            EngineOp::Crash => "Spec.machine.crash",
            EngineOp::RunAttempt => "Spec.run.attempt",
            EngineOp::RunDue => "Spec.run.due",
            EngineOp::RunKey => "Spec.run.key",
            // `expand` makes ordinary code of the first two; the others tell a test what the kernel did.
            EngineOp::ClockNow
            | EngineOp::TasksDead
            | EngineOp::RunConcurrency
            | EngineOp::RunRate
            | EngineOp::HandlerCalls
            | EngineOp::RowsIdentity
            | EngineOp::RowsRemoved => {
                return Err(self.g.unsupported(at, format!("`{}`", op.symbol())));
            }
        };
        if args.is_empty() {
            return Ok(Text::atom(name));
        }
        Ok(code::call(name, &self.exprs(args)?))
    }
}

/// `default: ->(text) { text.size }`: takes the arguments before it.
pub(crate) fn default(g: &Gen<'_>, params: &[&Param], at: usize) -> R<Option<String>> {
    let Some(d) = params.get(at).and_then(|p| p.default.as_ref()) else { return Ok(None) };
    let mut fx = Fx::outside(g);
    let names = names::params(params.iter().copied());
    params.iter().zip(&names).take(at).for_each(|(p, ruby)| fx.bind_named(&p.name, ruby));
    let value = fx.value_lines(d)?;
    Ok(Some(format!("default: {}", crate::expr::lambda_text(&names[..at], &value))))
}
