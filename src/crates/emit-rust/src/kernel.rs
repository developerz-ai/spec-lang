//! `waits.rs`: what the runtime asks of a program in which something waits (`rt::world`, `rt::task`, `rt::choice`). The
//! states, functions and rules are printed as any others, in the module `kernel`; here each is given its part.

use crate::code::{Code, Fx, declared, ok};
use crate::cx::Cx;
use crate::dty::time_passes;
use crate::expr::tuple_text;
use crate::names::{self, ident};
use crate::undo::{Change, Root, Writes};
use spec_lang_ir::{EngineOp, FnId, HandlerId, Over, RuleId, RuleKind};
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::program::{Fall, Kernel, OpKind, StateRole, TaskRuns};
use spec_lang_lir::{Body, GuardKind, LTy, Lir, Module, Param, TypeDef, Variant};
use std::collections::BTreeSet;

/// Who calls a rule: that decides what else a call is (`rt::world`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Caller {
    /// A rule, or a program in which nothing waits: the call is a part of whatever goes on.
    #[default]
    Rule,
    Test,
    Task,
}

/// Whether it is the module of what waits, which the program did not write.
pub fn is_made(m: &Module) -> bool {
    m.id.index() > 0 && m.path.is_empty()
}

/// Whether a call of the rule can be a step of a trace, or of a task: those of the program, a deadline, a crash, and what a
/// task calls for whoever called it.
pub fn is_event(lir: &Lir, r: RuleId) -> bool {
    let deadline = |k: &Kernel| k.falls.contains(&Fall::Deadline(r));
    let rule = lir.rule(r);
    let is_step = rule.on_behalf.is_some() && rule.kind != RuleKind::Task;
    let is_written = !rule.is_generic() && !is_made(&lir.modules[rule.info.module.index()]);
    is_written || is_step || lir.kernel.as_ref().is_some_and(deadline)
}

/// The variants of the sum that `t` names.
fn variants<'l>(lir: &'l Lir, t: &LTy) -> &'l [Variant] {
    match t {
        LTy::Named(id) => match &lir.ty(*id).def {
            TypeDef::Sum { variants } => variants,
            _ => &[],
        },
        _ => &[],
    }
}

/// The type of the field of this name of the record that `t` names.
fn field<'l>(lir: &'l Lir, t: &LTy, name: &str) -> &'l LTy {
    let fields = match t {
        LTy::Named(id) => match &lir.ty(*id).def {
            TypeDef::Record { fields } => fields.as_slice(),
            _ => &[],
        },
        _ => &[],
    };
    fields.iter().find(|f| f.name == name).map_or(&LTy::Unit, |f| &f.ty)
}

fn item_of(t: &LTy) -> &LTy {
    match t {
        LTy::List(x) | LTy::Array(x, _) => x,
        _ => t,
    }
}

/// Names and types that more than one part needs.
struct Roles<'l> {
    lir: &'l Lir,
    k: &'l Kernel,
    turn: &'l LTy,
    queued: &'l LTy,
    item: &'l LTy,
    what: &'l LTy,
}

impl<'l> Roles<'l> {
    fn of(lir: &'l Lir, k: &'l Kernel) -> Self {
        let queued = &lir.rule(k.take).result;
        let what = field(lir, item_of(&lir.func(k.due).result), "what");
        Roles { lir, k, turn: item_of(&lir.func(k.ready).result), queued, item: field(lir, queued, "item"), what }
    }
}

fn rule_path(cx: &Cx<'_>, r: RuleId) -> String {
    cx.names.path(None, cx.lir.rule(r).info.module, cx.names.rule(r))
}

/// `crate::kernel::ready(self)`: `m` is given when the function reads the machine.
/// Whether the rule takes from a queue in which nothing can wait: its item has no value, so no code gives one.
pub fn is_idle(lir: &Lir, r: RuleId) -> bool {
    lir.kernel.as_ref().is_some_and(|k| k.waits.is_empty() && k.take == r)
}

/// The call of a function with these locals.
fn call_fn(cx: &Cx<'_>, f: FnId, m: &str, args: &[&str]) -> String {
    let f_ = cx.lir.func(f);
    let args = passed(cx, &f_.params, &f_.body, args);
    let list: Vec<String> = cx.fn_m(f).then(|| m.to_string()).into_iter().chain(args).collect();
    format!("{}({})", cx.names.path(None, f_.info.module, cx.names.func(f)), list.join(", "))
}

/// The call of a rule with these locals, in what has the machine as `m`.
pub fn call_rule(cx: &Cx<'_>, r: RuleId, args: &[&str]) -> String {
    let rule = cx.lir.rule(r);
    let list: Vec<String> =
        std::iter::once("m".to_string()).chain(passed(cx, &rule.params, &rule.body, args)).collect();
    format!("{}({})", rule_path(cx, r), list.join(", "))
}

/// Locals as a declaration with these parameters takes them: `n`, `&n` where it is lent, `Some(n)` where a default may stand
/// for it.
fn passed(cx: &Cx<'_>, params: &[Param], body: &Body, args: &[&str]) -> Vec<String> {
    let one = |((p, lent), a): ((&Param, bool), &&str)| match (p.default.is_some(), lent) {
        (true, _) => format!("Some({a})"),
        (_, true) => format!("&{a}"),
        _ => (*a).to_string(),
    };
    params.iter().zip(cx.lent_by(params, body)).zip(args).map(one).collect()
}

/// `Turn::Asked { number }`, and `{ .. }` where nothing of it is read.
fn pattern(cx: &Cx<'_>, t: &LTy, tag: usize, reads: &[&str]) -> String {
    let v = &variants(cx.lir, t)[tag];
    let LTy::Named(id) = t else { return UNPRINTED.into() };
    let path = format!("{}::{}", cx.type_path(*id, None), cx.names.variant(*id, u32::try_from(tag).unwrap_or(0)));
    if v.fields.is_empty() {
        return path;
    }
    let mut names: Vec<String> =
        v.fields.iter().map(|f| f.name.as_str()).filter(|n| reads.contains(n)).map(ident).collect();
    if names.len() < v.fields.len() {
        names.push("..".into());
    }
    format!("{path} {{ {} }}", names.join(", "))
}

fn all_fields<'l>(cx: &Cx<'l>, t: &LTy, tag: usize) -> Vec<&'l str> {
    variants(cx.lir, t)[tag].fields.iter().map(|f| f.name.as_str()).collect()
}

/// `match on { .. }`, also where a sum has no variant.
fn matched(on: &str, arms: &[String]) -> String {
    format!("match {on} {{ {} }}", arms.join(" "))
}

/// `Event::Reserve { n, by }`: a call of a rule whose parameters are locals here.
fn event(cx: &Cx<'_>, r: RuleId) -> String {
    let names = names::params(&cx.lir.rule(r).params);
    format!("crate::machine::Event::{} {{ {} }}", cx.names.event(r), names.join(", "))
}

/// What calls `path` with the machine and these arguments: the function itself when there are none.
fn called(path: &str, args: &[String]) -> String {
    if args.is_empty() { path.to_string() } else { format!("|m| {path}(m, {})", args.join(", ")) }
}

/// `|m| { let n = n.clone(); let by = 2; Ok(made) }`: the arguments of a call that gives only some, each a local of its
/// parameter's name. A default is a part of the call's commit, so it is evaluated there, and again when the commit is.
fn with_defaults(cx: &mut Cx<'_>, r: RuleId, given: &[bool], made: &str) -> String {
    let mut lines = Vec::new();
    let params = &cx.lir.rule(r).params;
    for ((p, name), given) in params.iter().zip(names::params(params)).zip(given) {
        match &p.default {
            _ if *given && cx.copy(&p.ty) => {}
            _ if *given => lines.push(format!("let {name} = {name}.clone();")),
            Some(d) => lines.push(format!("let {name} = {};", Fx::new(cx, None, true).value(d).seal())),
            None => lines.push(UNPRINTED.into()),
        }
    }
    lines.push(format!("Ok({made})"));
    let body = lines.join(" ");
    format!("|{}| {{ {body} }}", declared("m", &body))
}

/// The call of rule or task `r` by the queue or by a timer, in a method that has the machine as `m`.
fn come(cx: &mut Cx<'_>, k: &Kernel, r: RuleId, given: &[bool], timer: bool) -> String {
    let event = event(cx, r);
    if !timer && given.iter().all(|given| *given) {
        return format!("m.begin({event})");
    }
    if k.runs.iter().any(|t| t.task == r) {
        let names = names::params(&cx.lir.rule(r).params);
        let args = with_defaults(cx, r, given, &tuple_text(names));
        return format!("rt::task::begin_with::<_, {}>(m, {args})", cx.names.event(r));
    }
    let event = with_defaults(cx, r, given, &event);
    if timer {
        format!("rt::world::fire(m, {event})")
    } else {
        format!("rt::world::called_with(m, {event}).map(|_| ())")
    }
}

/// The hooks of `Program` that a program in which something waits does its own way.
pub fn hooks(cx: &mut Cx<'_>) -> String {
    let lir = cx.lir;
    if lir.states.iter().all(|s| s.role != StateRole::Kernel) {
        return String::new();
    }
    let Some(k) = &lir.kernel else {
        return "fn go_on(&mut self, from: &Machine) { self.world = from.world.clone(); self.kernel = from.kernel.clone(); }"
            .into();
    };
    let since: Vec<String> = k
        .since
        .iter()
        .map(|s| {
            format!("self.{} = {};", cx.state(s.since), stays(cx, s, "self", &format!("self.{}", cx.state(s.state))))
        })
        .collect();
    format!(
        "fn prepare(&mut self, seed: u64, trace: Option<u64>) {{ self.between.base = seed; if let Some(seed) = trace {{ rt::world::trace(self, seed); }} }}\n\n\
         fn go_on(&mut self, from: &Machine) {{ self.world = from.world.clone(); self.kernel = from.kernel.clone(); self.between.goes_on = true; }}\n\n\
         fn stand(&mut self, world: World) -> R<()> {{ self.world = world; {} Ok(()) }}\n\n\
         fn lead(&mut self, rng: &mut rt::rng::Rng, event: Event) -> R<()> {{ rt::choice::lead(self, rng, event) }}\n\n\
         fn start_trace(&mut self, law: usize) -> R<()> {{ rt::choice::start(self, law) }}\n\n\
         fn next(&mut self, rng: &mut rt::rng::Rng, law: usize, close: Option<&mut rt::close::Close<Machine>>, run: &mut rt::law::Executed<Machine>) -> Result<bool, rt::runner::Note> {{ rt::choice::next(self, rng, law, close, run) }}\n\n\
         fn clock(&self) -> Int {{ self.{}.0 }}\n\n{}",
        since.join(" "),
        cx.state(k.now),
        of_laws(lir, k).join("\n\n")
    )
}

/// The hooks that only some laws ask for.
fn of_laws(lir: &Lir, k: &Kernel) -> Vec<&'static str> {
    let mut out = Vec::new();
    if goes_on(lir, k) {
        out.push("fn stray(&self, law: usize) -> Option<&'static str> { rt::choice::stray(self, law) }");
    }
    if lir.laws.iter().any(|l| l.ahead) {
        out.push(
            "fn ahead(&mut self, law: usize, steps: usize) -> R<rt::trace::Tail<World>> { rt::ahead::look(self, law, steps) }",
        );
    }
    out
}

/// Whether the trace of a law may go on with a run that is under way where it starts.
fn goes_on(lir: &Lir, k: &Kernel) -> bool {
    !k.runs.is_empty() && lir.laws.iter().any(|l| !l.given.is_empty())
}

/// What the places in `value`, which was written from outside every rule, are since: now.
pub fn stays(cx: &Cx<'_>, s: &spec_lang_lir::program::Since, m: &str, value: &str) -> String {
    let k = cx.lir.kernel.as_ref().map_or_else(String::new, |k| cx.state(k.now));
    let f = cx.lir.func(s.stays);
    let is_lent = cx.lent_by(&f.params, &f.body).first() == Some(&true);
    let clone = if is_lent || cx.copy(&cx.lir.state(s.state).ty) { "" } else { ".clone()" };
    format!("{}?", call_fn(cx, s.stays, m, &[&format!("{value}{clone}"), &format!("{m}.{k}")]))
}

/// The file; `None` when nothing waits.
pub fn file(cx: &mut Cx<'_>) -> Option<String> {
    let lir = cx.lir;
    let roles = Roles::of(lir, lir.kernel.as_ref()?);
    let mut out = vec![waits(cx, &roles), passes(cx, &roles)];
    if !roles.k.runs.is_empty() {
        out.push(tasks(cx, &roles));
        out.extend(roles.k.runs.iter().map(|t| task(cx, t)));
        out.extend(kept(cx, roles.k));
        if !cx.asks.is_empty() {
            out.push(asks(cx, &roles));
        }
        out.extend(gives(cx));
    }
    Some(out.join("\n\n"))
}

fn waits(cx: &mut Cx<'_>, roles: &Roles<'_>) -> String {
    let Roles { lir, k, .. } = *roles;
    let (counters, now) = (cx.state(k.counters), cx.state(k.now));
    let (write, _) = Writes::method(cx, Root::State(k.counters), Vec::new(), Change::Set);
    let of = ["commits", "starts", "ids", "seed", "words"];
    let copied = |from: &str| of.map(|n| format!("{n}: {from}.{n}")).join(", ");
    let methods = [
        "fn between(&mut self) -> &mut rt::world::Between<Machine> { &mut self.between }".into(),
        format!(
            "fn counters(&self) -> rt::world::Counters {{ let c = &self.{counters}; rt::world::Counters {{ {} }} }}",
            copied("c")
        ),
        format!(
            "fn set_counters(&mut self, c: rt::world::Counters) {{ self.{write}({} {{ {} }}); }}",
            cx.ty(&lir.state(k.counters).ty, None),
            copied("c")
        ),
        format!("fn now(&self) -> Time {{ self.{now} }}"),
        format!("fn set_now(&mut self, now: Time) {{ self.{now} = now; }}"),
        format!("fn set_time(&mut self, to: Time) -> R<()> {{ {}(self, to) }}", rule_path(cx, k.set)),
        format!("fn ready(&mut self) -> R<Vec<Self::Turn>> {{ {} }}", call_fn(cx, k.ready, "self", &[])),
        format!("fn who(&mut self, turn: Self::Turn) -> R<String> {{ {} }}", call_fn(cx, k.who, "self", &["turn"])),
        format!("fn unfinished(&mut self) -> R<Int> {{ {} }}", call_fn(cx, k.unfinished, "self", &[])),
        perform(cx, roles),
        deliver(cx, roles),
        lane(cx, roles),
        format!(
            "fn due(&mut self) -> R<Vec<(Time, Self::Falling)>> {{ Ok({}?.into_iter().map(|d| (d.at, d.what)).collect()) }}",
            call_fn(cx, k.due, "self", &[])
        ),
        falls(cx, roles),
        fall(cx, roles),
        begin(cx, roles),
        stands_for(cx),
    ];
    let types = [("Turn", roles.turn), ("Queued", roles.queued), ("Falling", roles.what)];
    format!(
        "impl rt::world::Waits for Machine {{ {} {} }}",
        types.map(|(n, t)| format!("type {n} = {};", cx.ty(t, None))).join(" "),
        methods.join("\n\n")
    )
}

fn perform(cx: &Cx<'_>, roles: &Roles<'_>) -> String {
    let asked = if roles.k.waits.is_empty() {
        let none = "Err(rt::stop(\"E-RUNTIME\", \"a turn of a queue that nothing waits in\"))";
        format!("{} => {none},", pattern(cx, roles.turn, 0, &[]))
    } else {
        format!(
            "{} => {{ let queued = {}(self, number)?; rt::world::taken(self, &queued); self.deliver(queued) }}",
            pattern(cx, roles.turn, 0, &["number"]),
            rule_path(cx, roles.k.take)
        )
    };
    let runs = roles.k.runs.iter().enumerate().map(|(i, t)| {
        let turn = pattern(cx, roles.turn, i + 1, &["key"]);
        format!("{turn} => rt::task::go_on::<_, {}>(self, key),", cx.names.event(t.task))
    });
    let arms: Vec<String> = std::iter::once(asked).chain(runs).collect();
    format!("fn perform(&mut self, turn: Self::Turn) -> R<()> {{ {} }}", matched("turn", &arms))
}

fn deliver(cx: &mut Cx<'_>, roles: &Roles<'_>) -> String {
    let mut arms = Vec::new();
    for (tag, w) in roles.k.waits.iter().enumerate() {
        let pat = pattern(cx, roles.item, tag, &all_fields(cx, roles.item, tag));
        arms.push(format!("{pat} => {},", come(cx, roles.k, w.rule, &w.given, false)));
    }
    let m = if arms.is_empty() { "" } else { "let m = self; " };
    format!("fn deliver(&mut self, queued: Self::Queued) -> R<()> {{ {m}{} }}", matched("queued.item", &arms))
}

fn lane(cx: &Cx<'_>, roles: &Roles<'_>) -> String {
    let head = "-> Option<(Int, usize)>";
    if roles.k.waits.iter().all(|w| w.event.is_none()) {
        return format!("fn lane(_queued: &Self::Queued) {head} {{ None }}");
    }
    let arm = |(tag, w): (usize, &spec_lang_lir::program::Wait)| {
        let to = if w.event.is_some() { w.rule.index().to_string() } else { "return None".into() };
        format!("{} => {to},", pattern(cx, roles.item, tag, &[]))
    };
    let arms: Vec<String> = roles.k.waits.iter().enumerate().map(arm).collect();
    format!(
        "fn lane(queued: &Self::Queued) {head} {{ let listener = {}; Some((queued.commit, listener)) }}",
        matched("&queued.item", &arms)
    )
}

fn falls(cx: &Cx<'_>, roles: &Roles<'_>) -> String {
    let arm = |(tag, f): (usize, &Fall)| {
        let kind = match f {
            Fall::Timer(i) => {
                let t = &roles.k.timers[*i as usize];
                let (rule, timeless) = (t.rule.index(), t.timeless);
                format!("Timer(rt::world::Timer {{ number: {i}, rule: {rule}, timeless: {timeless} }})")
            }
            Fall::Deadline(_) => "Deadline".into(),
            Fall::Wake(_) => "Wake".into(),
        };
        format!("{} => rt::world::Falls::{kind},", pattern(cx, roles.what, tag, &[]))
    };
    let arms: Vec<String> = roles.k.falls.iter().enumerate().map(arm).collect();
    let on = if arms.is_empty() { "*what" } else { "what" };
    format!("fn falls(what: &Self::Falling) -> rt::world::Falls {{ {} }}", matched(on, &arms))
}

fn fall(cx: &mut Cx<'_>, roles: &Roles<'_>) -> String {
    let mut arms = Vec::new();
    for (tag, f) in roles.k.falls.iter().enumerate() {
        arms.push(match f {
            Fall::Timer(i) => {
                let t = &roles.k.timers[*i as usize];
                let none = vec![false; roles.lir.rule(t.rule).params.len()];
                let (what, fired) = (pattern(cx, roles.what, tag, &[]), rule_path(cx, t.fired));
                format!("{what} => {{ {fired}(m)?; {} }}", come(cx, roles.k, t.rule, &none, true))
            }
            Fall::Deadline(r) => {
                let rule = roles.lir.rule(*r);
                let event = event(cx, *r);
                let copied = |((p, name), lent): ((&Param, String), bool)| {
                    if lent || cx.copy(&p.ty) { name } else { format!("{name}.clone()") }
                };
                let named = rule.params.iter().zip(names::params(&rule.params));
                let copies: Vec<String> = named.zip(cx.lent_by(&rule.params, &rule.body)).map(copied).collect();
                let copies: Vec<&str> = copies.iter().map(String::as_str).collect();
                format!(
                    "{} => {{ {}?; rt::world::passed(m, {event}, crate::machine::Out::{}(())); Ok(()) }}",
                    pattern(cx, roles.what, tag, &all_fields(cx, roles.what, tag)),
                    call_rule(cx, *r, &copies),
                    cx.names.out(&rule.result).unwrap_or("Unit")
                )
            }
            Fall::Wake(i) => {
                let wake = call_rule(cx, roles.k.runs[*i as usize].wake, &["key"]);
                format!("{} => {wake},", pattern(cx, roles.what, tag, &["key"]))
            }
        });
    }
    let m = if arms.is_empty() { "" } else { "let m = self; " };
    format!("fn fall(&mut self, what: Self::Falling) -> R<()> {{ {m}{} }}", matched("what", &arms))
}

fn begin(cx: &Cx<'_>, roles: &Roles<'_>) -> String {
    if roles.k.runs.is_empty() {
        return String::new();
    }
    let mut arms: Vec<String> = roles
        .k
        .runs
        .iter()
        .map(|t| {
            let names = names::params(&cx.lir.rule(t.task).params);
            let task = cx.names.event(t.task);
            let event = format!("crate::machine::Event::{task} {{ {} }}", names.join(", "));
            format!("{event} => rt::task::begin::<_, {task}>(self, {}),", tuple_text(names))
        })
        .collect();
    let events = (0..cx.lir.rules.len()).filter(|r| is_event(cx.lir, RuleId(*r as u32))).count();
    if events > arms.len() {
        arms.push("event => rt::world::called(self, event).map(|_| ()),".into());
    }
    format!("fn begin(&mut self, event: Self::Event) -> R<()> {{ {} }}", matched("event", &arms))
}

/// The rules that a task calls for whoever called it, each as the rule that it does this for: without its first argument.
fn stands_for(cx: &Cx<'_>) -> String {
    let lir = cx.lir;
    let rules = (0..lir.rules.len()).map(|r| RuleId(r as u32)).filter(|r| lir.rule(*r).kind != RuleKind::Task);
    let arm = |r: RuleId| {
        let of = lir.rule(r).on_behalf?;
        let names = names::params(&lir.rule(r).params);
        let given: Vec<String> = names::params(&lir.rule(of).params);
        let fields = given
            .iter()
            .zip(names.iter().skip(1))
            .map(|(to, from)| if to == from { to.clone() } else { format!("{to}: {from}") });
        let rest = names.iter().skip(1).cloned().chain(["..".to_string()]).collect::<Vec<_>>().join(", ");
        Some(format!(
            "crate::machine::Event::{} {{ {rest} }} => crate::machine::Event::{} {{ {} }},",
            cx.names.event(r),
            cx.names.event(of),
            fields.collect::<Vec<_>>().join(", ")
        ))
    };
    let arms: Vec<String> = rules.filter_map(arm).collect();
    if arms.is_empty() {
        return String::new();
    }
    format!(
        "fn stands_for(event: Self::Event) -> Self::Event {{ match event {{ {} event => event }} }}",
        arms.join(" ")
    )
}

fn passes(cx: &Cx<'_>, roles: &Roles<'_>) -> String {
    let lir = roles.lir;
    let laws: Vec<String> = crate::checks::over_traces(lir)
        .map(|(_, l)| {
            let numbers = |of: &[RuleId]| of.iter().map(|r| r.index().to_string()).collect::<Vec<_>>().join(", ");
            let (timed, prompt, crash) = (l.timed, l.prompt, l.crash);
            let (fires, caused) = (numbers(&l.fires), numbers(&l.caused));
            let horizon = l.horizon.map_or("None".to_string(), |d| format!("Some(Time({d}))"));
            let calls_out = numbers(&crate::faults::first_calls(l));
            format!(
                "rt::choice::Passing {{ timed: {timed}, prompt: {prompt}, crash: {crash}, fires: &[{fires}], caused: &[{caused}], calls_out: &[{calls_out}], horizon: {horizon} }}"
            )
        })
        .collect();
    let lengths: Vec<String> = lir.durations.iter().map(|d| format!("Time({d})")).collect();
    let crash = roles.k.crash.map_or("None".to_string(), |r| {
        let out = cx.names.out(&LTy::Unit).unwrap_or("Unit");
        format!("Some((crate::machine::Event::{} {{}}, crate::machine::Out::{out}(())))", cx.names.event(r))
    });
    format!(
        "impl rt::choice::Passes for Machine {{ \
         fn passing() -> &'static [rt::choice::Passing] {{ &[{}] }}\n\n\
         fn lengths() -> &'static [Time] {{ &[{}] }}\n\n\
         fn forget(&mut self) -> R<()> {{ {}(self) }}\n\n\
         fn crash() -> Option<(Self::Event, Self::Out)> {{ {crash} }}\n\n{} }}",
        laws.join(", "),
        lengths.join(", "),
        rule_path(cx, roles.k.forget),
        more_of_laws(cx, roles.k).join("\n\n")
    )
}

/// What only some laws ask of the tasks.
fn more_of_laws(cx: &Cx<'_>, k: &Kernel) -> Vec<String> {
    let mut out = Vec::new();
    if time_passes(cx) {
        out.push("fn times(seen: &rt::draw::Seen<crate::seen::Typed>) -> &[Int] { &seen.of.times }".to_string());
    }
    if goes_on(cx.lir, k) {
        out.push(under_way(cx, k));
    }
    if cx.lir.laws.iter().any(|l| !l.calls_out.is_empty()) {
        let tasks: Vec<String> = k.runs.iter().map(|t| t.task.index().to_string()).collect();
        out.push(format!("fn tasks() -> &'static [usize] {{ &[{}] }}", tasks.join(", ")));
    }
    out
}

fn under_way(cx: &Cx<'_>, k: &Kernel) -> String {
    let one = |t: &TaskRuns| {
        // A table without keys of the program has no run that has ended.
        let living = cx.state(t.live.unwrap_or(t.runs));
        format!("(!self.{living}.is_empty(), ({}, {:?}))", t.task.index(), cx.lir.rule(t.task).info.qualified)
    };
    let runs: Vec<String> = k.runs.iter().map(one).collect();
    format!(
        "fn under_way(&self) -> Vec<(usize, &'static str)> {{ \
         let runs = [{}]; runs.into_iter().filter_map(|(lives, task)| lives.then_some(task)).collect() }}",
        runs.join(", ")
    )
}

// ---- tasks ----

fn tasks(cx: &Cx<'_>, roles: &Roles<'_>) -> String {
    let entry = LTy::Named(roles.k.entry);
    let last = variants(roles.lir, &entry).len().saturating_sub(1);
    let never = "rt::Never".to_string();
    let facts = roles.k.runs.iter().find_map(|t| t.facts).map(|f| cx.ty(&cx.lir.func(f).result, None));
    let waits = roles.k.runs.iter().any(|t| t.called.is_some()).then(|| last.saturating_sub(1));
    let on = waits.and_then(|tag| variants(roles.lir, &entry)[tag].fields.iter().find(|f| f.name == "on"));
    let waited = waits.map_or_else(String::new, |tag| {
        format!(
            "fn waited(entry: &Self::Entry) -> Option<Self::Waited> {{ match entry {{ {} => Some(on.clone()), _ => None }} }}",
            pattern(cx, &entry, tag, &["on"])
        )
    });
    let since = pattern(cx, &entry, last, &["at"]);
    let arms = if last == 0 { String::new() } else { "_ => None,".into() };
    format!(
        "impl rt::task::Tasks for Machine {{ type Entry = {}; type Waited = {}; type Facts = {};\n\n\
         fn strand(&mut self) -> &mut Option<rt::task::Strand<Machine>> {{ &mut self.strand }}\n\n\
         fn since(at: Time) -> Self::Entry {{ {since} }}\n\n\
         fn began(entry: &Self::Entry) -> Option<Time> {{ match entry {{ {since} => Some(*at), {arms} }} }}\n\n{waited} }}",
        cx.ty(&entry, None),
        on.map_or_else(|| never.clone(), |f| cx.ty(&f.ty, None)),
        facts.unwrap_or(never)
    )
}

fn task(cx: &mut Cx<'_>, t: &TaskRuns) -> String {
    let lir = cx.lir;
    let rule = lir.rule(t.task);
    let name = cx.names.event(t.task).to_string();
    let LTy::Map(key, _) = &lir.state(t.runs).ty else { return UNPRINTED.into() };
    let runs = cx.state(t.runs);
    let entry = lir.kernel.as_ref().map_or(LTy::Unit, |k| LTy::Named(k.entry));
    let entry = cx.ty(&entry, None);
    let names = names::params(&rule.params);
    let params = tuple_text(names.clone());
    let tys: Vec<LTy> = rule.params.iter().map(|p| p.ty.clone()).collect();
    let given: Vec<&str> = names.iter().map(String::as_str).collect();
    let one = |p: &Param| {
        let copy = if cx.copy(&p.ty) { "" } else { ".clone()" };
        format!("run.args.{}{copy},", ident(&p.name))
    };
    let args = match rule.params.iter().map(one).collect::<String>() {
        none if none.is_empty() => "|_| ()".to_string(),
        all => format!("|run| ({})", all.trim_end_matches(if rule.params.len() == 1 { "" } else { "," })),
    };
    let within = rule.budget.within.as_ref().map_or("None".to_string(), |w| {
        let over = match w.over {
            Over::Stop => "Stop(())",
            Over::Refuse => "Refuse",
            Over::Report => "Report",
        };
        format!("Some(rt::task::Within {{ limit: Time({}), over: rt::task::Over::{over} }})", w.limit)
    });
    let LTy::Named(started) = &lir.rule(t.start).result else { return UNPRINTED.into() };
    let did = |tag: u32| format!("{}::{}", cx.type_path(*started, None), cx.names.variant(*started, tag));
    let start = format!(
        "Ok(match {}? {{ {} {{ key }} => rt::task::Started::Began(key), {} {{ key }} => rt::task::Started::Joined(key), {} {{ reply }} => rt::task::Started::Known(reply), }})",
        call_rule(cx, t.start, &given),
        did(0),
        did(1),
        did(2)
    );
    let mut methods = vec![
        format!("const NAME: &'static str = {:?};", rule.info.name),
        format!("const WITHIN: Option<rt::task::Within<Self::Reply>> = {within};"),
        format!(
            "fn event({params}: Self::Args) -> crate::machine::Event {{ crate::machine::Event::{name} {{ {} }} }}",
            names.join(", ")
        ),
        format!(
            "fn out(reply: Self::Reply) -> crate::machine::Out {{ crate::machine::Out::{}(reply) }}",
            cx.names.out(&rule.result).unwrap_or("Unit")
        ),
        format!(
            "fn body(m: &mut Machine, {params}: Self::Args) -> R<Self::Reply> {{ {} }}",
            call_rule(cx, t.task, &given)
        ),
        format!(
            "fn start(m: &mut Machine, {params}: Self::Args) -> R<rt::task::Started<Self::Key, Self::Reply>> {{ {start} }}"
        ),
        format!("fn args(m: &Machine, key: &Self::Key) -> Option<Self::Args> {{ m.{runs}.get(key).map({args}) }}"),
        format!("fn since(m: &Machine, key: &Self::Key) -> Option<Time> {{ m.{runs}.get(key)?.began.clone().into() }}"),
        format!("fn begin(m: &mut Machine, key: Self::Key) -> R<()> {{ {} }}", call_rule(cx, t.began, &["key"])),
        format!(
            "fn noted(m: &mut Machine, key: Self::Key, path: Vec<Int>) -> R<Opt<{entry}>> {{ {} }}",
            call_fn(cx, t.noted, "m", &["key", "path"])
        ),
        format!(
            "fn note(m: &mut Machine, key: Self::Key, path: Vec<Int>, entry: {entry}) -> R<()> {{ {} }}",
            call_rule(cx, t.note, &["key", "path", "entry"])
        ),
        format!(
            "fn well(m: &mut Machine, key: Self::Key, reply: Self::Reply) -> R<()> {{ {} }}",
            call_rule(cx, t.well, &["key", "reply"])
        ),
        format!(
            "fn failed(m: &mut Machine, key: Self::Key, error: String, shown: String, direct: bool) -> R<bool> {{ {} }}",
            call_rule(cx, t.failed, &["key", "error", "shown", "direct"])
        ),
    ];
    methods.extend(t.facts.map(|f| {
        let facts = cx.ty(&lir.func(f).result, None);
        let call = call_fn(cx, f, "m", &["key"]);
        format!("fn facts({}: &mut Machine, key: Self::Key) -> R<{facts}> {{ {call} }}", declared("m", &call))
    }));
    methods.extend(t.hold.map(|hold| {
        let LTy::List(waited) = &lir.rule(hold).params[1].ty else { return UNPRINTED.into() };
        format!(
            "fn hold(m: &mut Machine, key: Self::Key, on: Vec<{}>, until: Opt<Time>) -> R<bool> {{ {} }}",
            cx.ty(waited, None),
            call_rule(cx, hold, &["key", "on", "until"])
        )
    }));
    methods.extend(t.called.map(|called| {
        format!(
            "fn ended(m: &mut Machine, key: Self::Key, reply: rt::trace::Reply<Self::Reply>) -> R<()> {{ {} }}",
            call_rule(cx, called.ended, &["key", "reply"])
        )
    }));
    let called = t.called.map_or_else(String::new, |called| {
        let waits = call_fn(cx, called.waits, "m", &["Int::from(site)", "key"]);
        format!(
            "\n\nimpl rt::task::Called<Machine> for {name} {{ \
             fn waits({}: &mut Machine, site: u32, key: Self::Key) -> R<{entry}> {{ {waits} }} }}",
            declared("m", &waits)
        )
    });
    let (key, args, reply) = (cx.ty(key, None), cx.tuple_ty(&tys, None), cx.ty(&rule.result, None));
    let mut fx = Fx::new(cx, None, true);
    fx.caller = Caller::Task;
    let access: Vec<String> =
        rule.guards.iter().filter(|g| g.kind == GuardKind::Access).map(|g| crate::decls::guard(&mut fx, g)).collect();
    let access = format!("{} Ok(())", access.join(" "));
    let asked: Vec<String> = names.iter().map(|n| declared(n, &access)).collect();
    methods.push(format!(
        "fn access({}: &mut Machine, {}: Self::Args) -> R<()> {{ {access} }}",
        declared("m", &access),
        tuple_text(asked)
    ));
    format!(
        "/// The runs of `{}`.\n#[derive(Debug)]\npub struct {name};\n\n\
         impl rt::task::Task<Machine> for {name} {{ type Key = {key}; type Args = {args}; type Reply = {reply}; {} }}{called}",
        rule.info.qualified,
        methods.join("\n\n")
    )
}

/// What the runs of an app that asks the outside are known by: the place of their task, and their number.
fn asks(cx: &Cx<'_>, roles: &Roles<'_>) -> String {
    let (mut run_of, mut key, mut sleep) = (Vec::new(), Vec::new(), Vec::new());
    for (i, t) in roles.k.runs.iter().enumerate() {
        let Some(asks) = t.asks else { continue };
        let turn = pattern(cx, roles.turn, i + 1, &["number"]);
        run_of.push(format!("{turn} => Some(rt::live::Run {{ task: {i}, number: *number }}),"));
        let LTy::Map(ty, _) = &cx.lir.state(t.runs).ty else { return UNPRINTED.into() };
        let own = if cx.copy(ty) { "r.key" } else { "r.key.clone()" };
        let of = format!("m.{}.values().find(|r| r.number == run.number).map(|r| {own})", cx.state(t.runs));
        let said = call_fn(cx, asks.said, "m", &["key"]);
        let said = said.strip_suffix("(key)").map_or_else(|| format!("|key| {said}"), str::to_string);
        key.push(format!("{i} => {of}.map({said}).transpose(),"));
        if let Some(rule) = asks.sleep {
            let call = call_rule(cx, rule, &["key", "until.into()"]);
            sleep.push(format!("{i} => {{ let key = {of}; key.map_or(Ok(()), |key| {call}) }}"));
        }
    }
    format!(
        "impl rt::asks::Asks for Machine {{ fn calls(&self) -> &rt::live::Calls {{ &self.calls }}\n\n\
         fn calls_mut(&mut self) -> &mut rt::live::Calls {{ &mut self.calls }}\n\n\
         fn run_of(turn: &Self::Turn) -> Option<rt::live::Run> {{ match turn {{ {} _ => None, }} }}\n\n\
         fn key(&mut self, run: rt::live::Run) -> R<Option<String>> {{ let m = self; match run.task {{ {} _ => Ok(None), }} }}\n\n\
         fn sleep(&mut self, run: rt::live::Run, until: Option<Time>) -> R<()> {{ {} }} }}",
        run_of.join(" "),
        key.join(" "),
        if sleep.is_empty() {
            "let _ = (run, until); Ok(())".to_string()
        } else {
            format!("let m = self; match run.task {{ {} _ => Ok(()), }}", sleep.join(" "))
        }
    )
}

/// The types that are one in Rust, each with what it is called there: an `Id[Order]` and an `Id[User]` are an `Id`.
fn one_in_rust(cx: &Cx<'_>, types: BTreeSet<LTy>) -> Vec<(String, Vec<LTy>)> {
    let mut out: Vec<(String, Vec<LTy>)> = Vec::new();
    for t in types {
        let name = cx.ty(&t, None);
        match out.iter_mut().find(|(known, _)| *known == name) {
            Some((_, same)) => same.push(t),
            None => out.push((name, vec![t])),
        }
    }
    out
}

/// `Kept<T>` of the journal's entry, for each type that some site gives.
fn kept(cx: &Cx<'_>, k: &Kernel) -> Vec<String> {
    let entry = LTy::Named(k.entry);
    let all = variants(cx.lir, &entry);
    let gave = |v: &Variant| match v.fields.first().map(|f| &f.ty) {
        Some(LTy::Outcome(t)) => Some((**t).clone()),
        _ => None,
    };
    let types: BTreeSet<LTy> = all.iter().filter_map(gave).collect();
    let one = |(ty, same): (String, Vec<LTy>)| {
        let sites: Vec<usize> = (0..all.len()).filter(|i| gave(&all[*i]).is_some_and(|t| same.contains(&t))).collect();
        let pats: Vec<String> = sites.iter().map(|i| pattern(cx, &entry, *i, &["gave"])).collect();
        let arms: Vec<String> = sites.iter().zip(&pats).map(|(i, p)| format!("{i} => {p},")).collect();
        let reply = format!("rt::trace::Reply<{ty}>");
        format!(
            "impl rt::task::Kept<{ty}> for {} {{ \
             fn keep(site: u32, gave: {reply}) -> Option<Self> {{ Some(match site {{ {} _ => return None, }}) }}\n\n\
             fn kept(self) -> Option<{reply}> {{ match self {{ {} => Some(gave), _ => None, }} }} }}",
            cx.ty(&entry, None),
            arms.join(" "),
            pats.join(" | ")
        )
    };
    one_in_rust(cx, types).into_iter().map(one).collect()
}

/// `Gives<T>` of what a rule gives, for each type that a step of a task asks for.
fn gives(cx: &Cx<'_>) -> Vec<String> {
    let mut asked = BTreeSet::new();
    let mut body = |e: &Expr| {
        spec_lang_lir::walk::exprs(e, &mut |x| {
            if let ExprKind::Step { call, .. } = &x.kind
                && let ExprKind::CallRule { rule, .. } = &call.kind
            {
                asked.insert(cx.lir.rule(*rule).result.clone());
            }
        });
    };
    let tasks = cx.lir.rules.iter().filter(|r| r.kind == RuleKind::Task);
    tasks.filter_map(|r| r.body.expr()).for_each(&mut body);
    let only = cx.names.outs().count() == 1;
    let one = |(ty, same): (String, Vec<LTy>)| {
        let outs: Vec<String> =
            same.iter().map(|t| format!("crate::machine::Out::{}(v)", cx.names.out(t).unwrap_or("Unit"))).collect();
        let given = if only {
            format!("let {} = self; Some(v)", outs.join(" | "))
        } else {
            format!("match self {{ {} => Some(v), _ => None }}", outs.join(" | "))
        };
        format!("impl rt::task::Gives<{ty}> for crate::machine::Out {{ fn given(self) -> Option<{ty}> {{ {given} }} }}")
    };
    one_in_rust(cx, asked).into_iter().map(one).collect()
}

// ---- nodes ----

impl Fx<'_, '_> {
    /// `|m| body`, whose `return` leaves it.
    fn branch(&mut self, e: &Expr) -> String {
        let targets = std::mem::replace(&mut self.targets, vec![crate::code::Target::Fn]);
        let c = self.value(e);
        self.targets = targets;
        let body = format!("{} {}", c.pre.join(" "), ok(&c.text));
        let braced = if c.pre.is_empty() { body.trim().to_string() } else { format!("{{ {body} }}") };
        format!("|{}| {braced}", declared("m", &body))
    }

    fn performed(text: String) -> Code {
        Code { text, atomic: true, m: true, fail: true, ..Code::default() }
    }

    /// Arguments that a call from outside may have to give again, for it may run again: each a literal, or a local that
    /// is copied each time.
    fn again(&mut self, items: Vec<Code>, tys: &[LTy]) -> (Vec<String>, Vec<String>) {
        let (mut pre, mut out) = (Vec::new(), Vec::new());
        for (mut c, t) in items.into_iter().zip(tys) {
            pre.append(&mut c.pre);
            if c.simple && !c.m {
                out.push(c.text);
                continue;
            }
            // `n.clone()` of a local.
            let local = c.text.strip_suffix(".clone()").is_some_and(|n| syn::parse_str::<syn::Ident>(n).is_ok());
            if local {
                out.push(c.text);
                continue;
            }
            let name = self.tmp();
            pre.push(format!("let {name} = {};", c.text));
            out.push(if self.cx.copy(t) { name } else { format!("{name}.clone()") });
        }
        (pre, out)
    }

    /// An owned value for one who only looks at it: the place itself when it is a copy of one.
    fn lend_copy(&self, v: &str) -> String {
        match (v.strip_suffix(".clone()"), v.strip_suffix(".to_owned()")) {
            (Some(place), _) => format!("&{place}"),
            (_, Some(lent)) => lent.to_string(),
            _ => self.lend(&Code::val(v)),
        }
    }

    /// A call of a rule from outside every rule: by a test, or by a task.
    pub fn call_outside(&mut self, r: RuleId, args: &[Option<Expr>]) -> Code {
        let lir = self.cx.lir;
        let rule = lir.rule(r);
        let is_start = lir.kernel.iter().flat_map(|k| &k.runs).any(|t| t.start == r);
        let task = rule.kind == RuleKind::Task;
        let path = self.item(rule.info.module, self.cx.names.rule(r));
        if self.caller == Caller::Task && !task && !is_start {
            return self.call_by_task(r, args);
        }
        if self.caller != Caller::Task && task {
            let of = format!("<_, crate::waits::{}>", self.cx.names.event(r));
            return self.call_with_run(
                r,
                args,
                |all| format!("rt::task::direct::{of}(m, {all})?"),
                |all| format!("rt::task::direct_with::{of}(m, {all})?"),
            );
        }
        let tys: Vec<LTy> = rule.params.iter().map(|p| p.ty.clone()).collect();
        let values = rule.params.iter().zip(args).map(|(p, a)| match (a, &p.default) {
            (Some(e), None) => self.value(e),
            (Some(e), Some(_)) => {
                let c = self.value(e);
                Code { text: c.text.clone(), ..c }
            }
            _ => Code::lit("None"),
        });
        let values: Vec<Code> = values.collect();
        let (pre, values) = self.again(values, &tys);
        let some = |((p, a), v): ((&Param, &Option<Expr>), String)| match (a, &p.default) {
            (Some(_), Some(_)) => format!("Some({v})"),
            _ => v,
        };
        let list: Vec<String> = rule.params.iter().zip(args).zip(values).map(some).collect();
        let lent = self.cx.lent_by(&rule.params, &rule.body);
        let given = list.iter().zip(lent).map(|(v, lent)| if lent { self.lend_copy(v) } else { v.clone() });
        let call = called(&path, &given.collect::<Vec<_>>());
        let text = match self.caller {
            Caller::Task if is_start => format!("rt::world::commit(m, {call})?"),
            Caller::Task => format!("rt::task::inline(m, {call})?"),
            _ => format!("rt::world::call(m, {call})?"),
        };
        Code { pre, ..Self::performed(text) }
    }

    /// `{ let n = 1; call(m, |m| { let by = n + 1; Ok(made) }) }`: a call of `r` that leaves some arguments to their
    /// defaults, and `values` are the others. A default is worked out where each of these has the name of its parameter:
    /// in the caller that name may be of something else.
    fn by_name(
        &mut self,
        r: RuleId,
        args: &[Option<Expr>],
        values: Vec<String>,
        made: &str,
        call: impl FnOnce(String) -> String,
    ) -> String {
        let given: Vec<bool> = args.iter().map(Option::is_some).collect();
        let names = names::params(&self.cx.lir.rule(r).params).into_iter().zip(&given).filter(|(_, given)| **given);
        // What has its name already needs no other.
        let (names, values): (Vec<String>, Vec<String>) =
            names.map(|(name, _)| name).zip(values).filter(|(name, value)| name != value).unzip();
        let call = call(with_defaults(self.cx, r, &given, made));
        match &names[..] {
            [] => call,
            [name] => format!("{{ let {name} = {}; {call} }}", values.concat()),
            _ => format!("{{ let {} = {}; {call} }}", tuple_text(names), tuple_text(values)),
        }
    }

    /// A step: the call is one of a trace, which keeps the event.
    fn call_by_task(&mut self, r: RuleId, args: &[Option<Expr>]) -> Code {
        let rule = self.cx.lir.rule(r);
        let ty = self.ty(&rule.result);
        let (mut pre, mut names, mut values) = (Vec::new(), Vec::new(), Vec::new());
        for (name, e) in names::params(&rule.params).into_iter().zip(args).filter_map(|(n, a)| Some((n, a.as_ref()?))) {
            let v = self.value(e);
            pre.extend(v.pre);
            names.push(name);
            values.push(v.text);
        }
        let text = if values.len() == rule.params.len() {
            let fields: Vec<String> =
                names.iter().zip(values).map(|(n, v)| if *n == v { v } else { format!("{n}: {v}") }).collect();
            let event = format!("crate::machine::Event::{} {{ {} }}", self.cx.names.event(r), fields.join(", "));
            format!("rt::task::call::<_, {ty}>(m, {event})?")
        } else {
            let event = event(self.cx, r);
            self.by_name(r, args, values, &event, |event| format!("rt::task::call_with::<_, {ty}>(m, {event})?"))
        };
        Code { pre, ..Self::performed(text) }
    }

    /// A call to the outside, which may be lost or come twice; `None` when the operation is no such call.
    pub fn send(&mut self, handler: HandlerId, op: u32, args: &[Expr]) -> Option<Code> {
        let lir = self.cx.lir;
        let o = lir.handler(handler).ops.get(op as usize).filter(|o| o.kind == OpKind::Task)?;
        let items = args.iter().map(|a| self.value(a)).collect();
        let tys: Vec<LTy> = args.iter().map(|a| a.ty.clone()).collect();
        let (pre, args) = self.again(items, &tys);
        let fails = o.fails.as_ref().map_or("None".to_string(), |f| format!("Some({f:?})"));
        let path = format!("crate::machine::{}", self.cx.names.op(handler, op));
        let text = format!("rt::task::send(m, {fails}, {})?", called(&path, &args));
        Some(Code { pre, ..Self::performed(text) })
    }

    /// A step that a library makes in this app: what it is asked as data, and how a check makes it.
    fn asked(&mut self, site: u32, call: &Expr) -> Option<String> {
        let ExprKind::Effect { handler, op, args, .. } = &call.kind else { return None };
        let at = self.cx.asks.iter().position(|a| (a.handler, a.op) == (*handler, *op))?;
        let fails = self.cx.asks[at].fails.as_ref().map_or("None".to_string(), |f| format!("Some({f:?})"));
        // `expand` leaves nothing in them but locals and literals.
        let data: Vec<String> = args
            .iter()
            .map(|a| format!("<{} as rt::data::AsData>::to_data({})", self.ty(&a.ty), self.expr(a).reference()))
            .collect();
        let make = self.branch(call);
        Some(format!("rt::asks::ask(m, {site}, ({at}, {fails}), vec![{}], {make})?", data.join(", ")))
    }

    /// A call of a task that gets a run, by a test or by a task: `whole` has all arguments, `open` what makes them of those
    /// that are given.
    fn call_with_run(
        &mut self,
        task: RuleId,
        args: &[Option<Expr>],
        whole: impl FnOnce(String) -> String,
        open: impl FnOnce(String) -> String,
    ) -> Code {
        let lir = self.cx.lir;
        let params = &lir.rule(task).params;
        let tys: Vec<LTy> = params.iter().zip(args).filter(|(_, a)| a.is_some()).map(|(p, _)| p.ty.clone()).collect();
        let values = args.iter().flatten().map(|e| self.value(e)).collect();
        let (pre, values) = self.again(values, &tys);
        let text = if values.len() == params.len() {
            whole(tuple_text(values))
        } else {
            self.by_name(task, args, values, &tuple_text(names::params(params)), open)
        };
        Code { pre, ..Self::performed(text) }
    }

    /// A call of a task that has a run of its own, by a task. The commit that starts it may run again, and its arguments
    /// are given again there.
    fn call_run(&mut self, site: u32, task: RuleId, start: &Expr) -> Code {
        let ExprKind::CallRule { args, .. } = &start.kind else { return Code::lit(UNPRINTED) };
        let run = format!("rt::task::call_run::<_, crate::waits::{}>(m, {site}, ", self.cx.names.event(task));
        self.call_with_run(
            task,
            args,
            |all| {
                let all = ok(&all);
                format!("{run}|{}| {all})?", declared("m", &all))
            },
            |all| format!("{run}{all})?"),
        )
    }

    /// `Step`, `Await`, `Look`, `All`, `Race`.
    pub fn of_task(&mut self, e: &Expr) -> Code {
        Self::performed(match &e.kind {
            ExprKind::Step { site, call } => match self.asked(*site, call) {
                Some(text) => text,
                None => format!("rt::task::step(m, {site}, {})?", self.branch(call)),
            },
            ExprKind::Await { site, task, start } => return self.call_run(*site, *task, start),
            ExprKind::Look { site, value } => format!("rt::task::look(m, {site}, {})?", self.branch(value)),
            ExprKind::All { site, branches } => {
                let round = self.tmp();
                let names: Vec<String> = branches.iter().map(|_| self.tmp()).collect();
                let looks = branches.iter().zip(&names);
                let looks: Vec<String> =
                    looks.map(|(b, n)| format!("let {n} = {round}.branch(m, {})?;", self.branch(b))).collect();
                let all = match names.as_slice() {
                    [] => "Some(())".into(),
                    [one] => format!("{one}.map(|x| (x,))"),
                    [a, b] => format!("{a}.zip({b})"),
                    many => {
                        let some: Vec<String> = many.iter().map(|n| format!("Some({n})")).collect();
                        let names = many.join(", ");
                        format!("match ({names}) {{ ({}) => Some(({names})), _ => None }}", some.join(", "))
                    }
                };
                format!("rt::task::all(m, {site}, |m, {round}| {{ {} Ok({all}) }})?", looks.join(" "))
            }
            ExprKind::Race { site, branches, timeout } => {
                let timeout = timeout.as_ref().map(|t| self.value(t));
                let pre = timeout.as_ref().map_or_else(String::new, |t| t.pre.join(" "));
                let timeout = timeout.map_or("None".to_string(), |t| format!("Some({})", t.text));
                let branches: Vec<String> = branches.iter().map(|b| format!("&{}", self.branch(b))).collect();
                let bind = self.tmp();
                return Code {
                    pre: vec![pre, format!("let {bind} = {timeout};")],
                    ..Self::performed(format!("rt::task::race(m, {site}, {bind}, &[{}])?", branches.join(", ")))
                };
            }
            _ => return Code::lit(UNPRINTED),
        })
    }

    /// `run.attempt`, `Id.fresh()`, `random.*`, and what only a test says of its world.
    pub fn engine(&mut self, op: EngineOp, args: &[Expr], e: &Expr) -> Code {
        let fact = match op {
            EngineOp::RunAttempt => Some("attempt"),
            EngineOp::RunDue => Some("due"),
            EngineOp::RunKey => Some("key"),
            _ => None,
        };
        if let Some(fact) = fact {
            return Self::performed(format!("rt::task::facts(m)?.{fact}"));
        }
        let (path, fails) = match op {
            EngineOp::IdFresh => ("chance::id", true),
            EngineOp::RandomInt => ("chance::int", true),
            EngineOp::RandomToken => ("chance::token", true),
            EngineOp::RandomSeed => ("world::seed", false),
            EngineOp::ClockAt => ("world::at", true),
            EngineOp::ClockAdvance => ("world::advance", true),
            EngineOp::TasksDrain => ("world::drain", true),
            EngineOp::StoreConflict => ("world::conflict", true),
            EngineOp::NetDuplicate => ("world::duplicate", true),
            EngineOp::NetDrop => ("world::lose", true),
            // Nothing is under way between two steps of a test but runs that sleep, and those lose nothing.
            EngineOp::Crash => return Code::lit("()"),
            _ => {
                self.cx.unsupported(e.span, spec_lang_lir::pending::name(&e.kind));
                return Code::lit(UNPRINTED);
            }
        };
        let args = args.iter().map(|a| self.value(a)).collect();
        let c = self.call(format!("rt::{path}"), true, args);
        if fails { c } else { Code { text: c.text.trim_end_matches('?').into(), fail: false, ..c } }
    }
}
