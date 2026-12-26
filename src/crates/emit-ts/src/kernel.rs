//! `kernel` in `src/program.ts`: which state, function and rule of the module `kernel` is what, for the runtime's engine
//! (`crates/lir/README.md`, In the LIR).

use crate::code::Code;
use crate::decl::taking;
use crate::names::{int_literal, string_literal};
use crate::out::Out;
use crate::plan::Plan;
use spec_lang_ir::{FnId, Over, RuleId, StateId, TypeId};
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::program::{Fall, GuardKind, Kernel, Param, Rule, TaskRuns, TypeDef, Variant};
use spec_lang_lir::{LTy, Lir};
use std::collections::BTreeSet;

impl Plan<'_> {
    /// The kind of a turn that a run of this task takes: `RunShip`.
    pub fn turn(&self, task: RuleId) -> String {
        let runs = self.lir.kernel.iter().flat_map(|k| &k.runs);
        let at = runs.into_iter().position(|r| r.task == task);
        let turns = self.lir.kernel.as_ref().map_or(&[][..], |k| variants(self.lir, item_type(self.lir, k.ready)).1);
        // The first is an item of the queue.
        at.and_then(|i| turns.get(i + 1)).map_or_else(String::new, |v| v.name.clone())
    }

    /// Whether the rule starts a task, for `t.start(..)`.
    pub fn starts(&self, rule: RuleId) -> bool {
        self.lir.kernel.iter().flat_map(|k| &k.runs).any(|r| r.start == rule)
    }
}

/// The type of an item of the list that a function without parameters gives.
fn item_type(lir: &Lir, f: FnId) -> &LTy {
    match &lir.func(f).result {
        LTy::List(item) | LTy::Array(item, _) => item,
        other => other,
    }
}

/// The variants of a sum.
fn variants<'l>(lir: &'l Lir, ty: &LTy) -> (TypeId, &'l [Variant]) {
    let LTy::Named(id) = ty else { return (lir.option_type, &[]) };
    match &lir.ty(*id).def {
        TypeDef::Sum { variants } => (*id, variants),
        _ => (*id, &[]),
    }
}

/// The type of field `name` of a record.
fn field_type<'l>(lir: &'l Lir, ty: &LTy, name: &str) -> &'l LTy {
    let LTy::Named(id) = ty else { return &LTy::Unit };
    match &lir.ty(*id).def {
        TypeDef::Record { fields } => fields.iter().find(|f| f.name == name).map_or(&LTy::Unit, |f| &f.ty),
        _ => &LTy::Unit,
    }
}

impl Out<'_, '_> {
    /// `const shipRuns: rt.TaskRuns<World> = { ... };` for each task, then the table itself.
    pub fn kernel(&mut self, k: &Kernel) {
        let (class, world) = (self.rt_type("Kernel"), self.machine_type("World"));
        let runs: Vec<String> = k.runs.iter().map(|r| self.task_runs(r)).collect();
        let table = self.kernel_table(k, &runs);
        self.file.blank();
        self.file.line(
            "/** What waits and what falls due: which state, function and rule of the module `kernel` is what. */",
        );
        self.file.line(format!("export const kernelTable: {class}<{world}> = {{ {} }};", table.join(", ")));
    }

    fn kernel_table(&mut self, k: &Kernel, runs: &[String]) -> Vec<String> {
        let plan = self.plan;
        let lir = plan.lir;
        let (item, items) = variants(lir, field_type(lir, &lir.rule(k.take).result, "item"));
        let props = |ty: TypeId, tag: usize| plan.fields(ty, tag).iter().map(|p| string_literal(p)).collect::<Vec<_>>();
        let waits = k.waits.iter().zip(items).enumerate().map(|(tag, (w, v))| {
            let mut fields = props(item, tag).into_iter();
            let args = w.given.iter().map(|given| given.then(|| fields.next()).flatten());
            let args: Vec<String> = args.map(|a| a.unwrap_or_else(|| "undefined".into())).collect();
            let (rule, args) = (plan.rule_info(w.rule), args.join(", "));
            format!("{}: {{ rule: {rule}, event: {}, args: [{args}] }}", v.name, w.event.is_some())
        });
        let waits: Vec<String> = waits.collect();

        let (what, kinds) = variants(lir, field_type(lir, item_type(lir, k.due), "what"));
        let mut falls = Vec::new();
        for (tag, (fall, v)) in k.falls.iter().zip(kinds).enumerate() {
            let fall = match fall {
                Fall::Timer(i) => {
                    let timer = &k.timers[*i as usize];
                    let fired = self.decl(&lir.rule(timer.fired).info);
                    let (rule, timeless) = (plan.rule_info(timer.rule), timer.timeless);
                    format!("{{ kind: \"timer\", rule: {rule}, fired: {fired}, timeless: {timeless} }}")
                }
                Fall::Deadline(rule) => {
                    let args = props(what, tag).join(", ");
                    format!("{{ kind: \"deadline\", rule: {}, args: [{args}] }}", plan.rule_info(*rule))
                }
                Fall::Wake(i) => format!("{{ kind: \"wake\", runs: {} }}", runs[*i as usize]),
            };
            falls.push(format!("{}: {fall}", v.name));
        }
        let turns = variants(lir, item_type(lir, k.ready)).1.iter().skip(1);
        let tasks: Vec<String> = turns.zip(runs).map(|(turn, runs)| format!("{}: {runs}", turn.name)).collect();
        let placed: Vec<String> = k
            .since
            .iter()
            .map(|s| {
                let (state, since) = (plan.state(s.state), plan.state(s.since));
                let stays = self.decl(&lir.func(s.stays).info);
                let world = if plan.worlds.is_given_to(s.stays) { "w, " } else { "" };
                let name = string_literal(&lir.state(s.state).info.qualified);
                format!("{{ state: {name}, settle: (w, now) => {{ w.{since} = {stays}({world}w.{state}, now); }} }}")
            })
            .collect();
        let durations: Vec<String> = lir.durations.iter().map(|d| int_literal(*d, &LTy::Time)).collect();
        vec![
            format!("now: {}", self.cell(k.now)),
            format!("counters: {}", self.cell(k.counters)),
            format!("ready: {}", self.asked(k.ready)),
            format!("who: {}", self.who(k)),
            format!("unfinished: {}", self.asked(k.unfinished)),
            format!("take: {}", self.decl(&lir.rule(k.take).info)),
            format!("waits: {{ {} }}", waits.join(", ")),
            format!("due: {}", self.asked(k.due)),
            format!("falls: {{ {} }}", falls.join(", ")),
            format!("set: {}", self.decl(&lir.rule(k.set).info)),
            format!("forget: {}", self.decl(&lir.rule(k.forget).info)),
            format!("index: {}", k.index.as_ref().map_or("undefined".into(), |i| self.decl(&lir.rule(i.again).info))),
            format!("crash: {}", k.crash.map_or("undefined", |r| plan.rule_info(r))),
            format!("tasks: {{ {} }}", tasks.join(", ")),
            format!("called: {}", self.called()),
            format!("placed: [{}]", placed.join(", ")),
            format!("durations: [{}]", durations.join(", ")),
        ]
    }

    /// `new Map([[orders.mark, ordersMarkRule]])`: a trace records what a task calls.
    fn called(&mut self) -> String {
        let plan = self.plan;
        let mut rules = BTreeSet::new();
        spec_lang_lir::walk::program_exprs(plan.lir, &mut |e| {
            if let ExprKind::Step { call, .. } = &e.kind
                && let ExprKind::CallRule { rule, .. } = &call.kind
                && !plan.starts(*rule)
            {
                rules.insert(*rule);
            }
        });
        let pair = |r: RuleId| format!("[{}, {}]", self.decl(&plan.lir.rule(r).info), plan.rule_info(r));
        let pairs: Vec<String> = rules.into_iter().map(pair).collect();
        let (class, world) = (self.rt_type("RuleInfo"), self.machine_type("World"));
        format!("new Map<unknown, {class}<{world}>>([{}])", pairs.join(", "))
    }

    fn cell(&mut self, s: StateId) -> String {
        let state = self.plan.state(s);
        format!("{{ get: (w) => w.{state}, set: (w, v) => {{ w.{state} = v; }} }}")
    }

    /// A function of the world alone, whether or not it needs one.
    fn asked(&mut self, f: FnId) -> String {
        let name = self.decl(&self.plan.lir.func(f).info);
        if self.plan.worlds.is_given_to(f) { name } else { format!("() => {name}()") }
    }

    /// Whose turn one of what is ready is: a function of the world and the turn, whether or not it needs the world.
    fn who(&mut self, k: &Kernel) -> String {
        let lir = self.plan.lir;
        let name = self.decl(&lir.func(k.who).info);
        if self.plan.worlds.is_given_to(k.who) {
            return name;
        }
        let turn = self.decl_type(&lir.ty(variants(lir, item_type(lir, k.ready)).0).info);
        format!("(_, turn) => {name}(turn as {turn})")
    }

    /// The runs of one task as data; gives the name.
    fn task_runs(&mut self, r: &TaskRuns) -> String {
        let plan = self.plan;
        let lir = plan.lir;
        let task = lir.rule(r.task);
        let start = self.decl(&lir.rule(r.start).info);
        let start = self.applied(&start, true, &task.params, true);
        let mut fields = vec![
            format!("task: {}", plan.rule_info(r.task)),
            format!("access: {}", self.access(task)),
            format!("runs: (w) => w.{}", plan.state(r.runs)),
            format!("start: {start}"),
        ];
        let rules = [("began", r.began), ("note", r.note), ("wake", r.wake), ("well", r.well), ("failed", r.failed)];
        for (name, rule) in rules {
            fields.push(format!("{name}: {}", self.decl(&lir.rule(rule).info)));
        }
        let more = [("ended", r.called.map(|c| c.ended)), ("hold", r.hold)];
        for (name, rule) in more.into_iter().filter_map(|(name, rule)| Some((name, rule?))) {
            fields.push(format!("{name}: {}", self.decl(&lir.rule(rule).info)));
        }
        for (name, f) in [("noted", Some(r.noted)), ("facts", r.facts)] {
            fields.extend(f.map(|f| format!("{name}: {}", self.decl(&lir.func(f).info))));
        }
        fields.push(format!("within: {}", within(task)));
        if let Some(asks) = r.asks {
            let said = lir.func(asks.said);
            let key = said.params.first().map_or(LTy::Unit, |p| p.ty.clone());
            let (ty, name) = (self.type_text(&key), self.decl(&said.info));
            let world = if plan.facts.fns[asks.said.index()].needs_machine() { "w, " } else { "" };
            let mut of =
                vec![format!("said: ({}, key: {ty}) => {name}({world}key)", if world.is_empty() { "_" } else { "w" })];
            of.extend(asks.sleep.map(|sleep| format!("sleep: {}", self.decl(&lir.rule(sleep).info))));
            fields.push(format!("asks: {{ {} }}", of.join(", ")));
        }
        let (class, world) = (self.rt_type("TaskRuns"), self.machine_type("World"));
        let name = plan.runs(r.task).to_string();
        self.file.blank();
        self.file.line(format!("const {name}: {class}<{world}> = {{ {} }};", fields.join(", ")));
        name
    }

    /// Who may start the task, as a function of the world and the arguments; `undefined` where anybody may.
    fn access(&mut self, task: &Rule) -> String {
        let guards: Vec<_> = task.guards.iter().filter(|g| g.kind == GuardKind::Access).collect();
        if guards.is_empty() {
            return "undefined".into();
        }
        let mut code = Code::new(self, true);
        code.reserve("a");
        let before = code.position();
        for (i, p) in task.params.iter().enumerate() {
            let read = |e: &Expr| spec_lang_lir::walk::mentions(e, &p.name);
            let later = task.params[i + 1..].iter().filter_map(|p| p.default.as_ref());
            if guards.iter().any(|g| read(&g.cond) || g.error.args.iter().any(read)) || later.into_iter().any(read) {
                code.taken(i, p);
            }
        }
        let reads = code.position() > before;
        guards.into_iter().for_each(|g| code.guard(g));
        let head = taking(code.world_used, reads);
        format!("{head} => {{\n{}\n}}", code.finish().0.join("\n"))
    }
}

/// `@within(5s, over: stop)`.
fn within(task: &Rule) -> String {
    task.budget.within.as_ref().map_or_else(
        || "undefined".into(),
        |w| {
            let over = match w.over {
                Over::Stop => "stop",
                Over::Refuse => "refuse",
                Over::Report => "report",
            };
            let limit = int_literal(w.limit, &LTy::Time);
            format!("{{ limit: {limit}, over: {} }}", string_literal(over))
        },
    )
}

impl Code<'_, '_, '_> {
    /// `const n = a[1] === undefined ? 5n : (a[1] as bigint);`.
    fn taken(&mut self, i: usize, p: &Param) {
        let ty = self.out.type_text(&p.ty);
        let value = match &p.default {
            Some(d) => format!("a[{i}] === undefined ? {} : (a[{i}] as {ty})", self.default(d)),
            None => format!("a[{i}] as {ty}"),
        };
        let name = self.bind(&p.name);
        self.line(format!("const {name}: {ty} = {value};"));
    }
}
