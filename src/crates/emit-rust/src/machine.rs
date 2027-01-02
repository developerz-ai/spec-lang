//! `machine.rs`: the world (every state), the machine that holds it with the handlers' state, its writes and what
//! undoes them, each handler operation, and what traces are made of (events, replies, draws).

use crate::code::{Fx, declared, params};
use crate::cx::Cx;
use crate::decls::VALUE;
use crate::dty::draw_for;
use crate::kernel::is_event;
use crate::names;
use spec_lang_ir::{HandlerId, LabelSet, RuleId, RuleKind, StateId};
use spec_lang_lir::{LTy, Law, State, StateRole, TypeDef};
use std::collections::BTreeSet;

/// Types `machine.rs` declares or names without a path, beside Rust's own and those of values: a handler's state has
/// another name.
pub const OWN: &[&str] = &[
    "BTreeMap", "BTreeSet", "Check", "Draw", "Event", "Failure", "Fun", "Handlers", "Int", "Kernel", "LawDecl",
    "Machine", "Moment", "Never", "Opt", "Out", "Program", "R", "Range", "Reply", "Seen", "Self", "Show", "Step",
    "TestDecl", "Thing", "Trace", "Typed", "Undo", "World",
];

/// The states of these roles, each with its field's name.
fn states<'l>(cx: &Cx<'l>, is: impl Fn(StateRole) -> bool) -> Vec<(String, &'l State)> {
    let field = |i: usize| cx.names.state(StateId(i as u32)).to_string();
    let all = cx.lir.states.iter().enumerate().filter(|(_, s)| is(s.role));
    all.map(|(i, s)| (field(i), s)).collect()
}

/// The states a program can see.
pub fn seen<'l>(cx: &Cx<'l>) -> Vec<(String, &'l State)> {
    states(cx, |role| role != StateRole::Kernel)
}

/// Those that it declares: without who owns what.
fn declared_states<'l>(cx: &Cx<'l>) -> Vec<(String, &'l State)> {
    states(cx, |role| role == StateRole::Program)
}

/// `match` over a reference to an enum, which may have no variant.
fn matched(on: &str, arms: &[String]) -> String {
    if arms.is_empty() { format!("match *{on} {{}}") } else { format!("match {on} {{ {} }}", arms.join(" ")) }
}

pub fn file(cx: &mut Cx<'_>) -> String {
    let mut out = world(cx);
    let (handlers, inits) = crate::pretend::handlers(cx);
    out.extend(handlers);
    // The operations write the handlers' state: they come before what every write needs.
    let mut ops = Vec::new();
    for (hi, h) in cx.lir.handlers.iter().enumerate() {
        for (oi, op) in h.ops.iter().enumerate() {
            ops.push(crate::pretend::op_item(cx, HandlerId(hi as u32), oi as u32, op));
        }
    }
    let (undo, methods, put_back) = crate::undo::items(cx);
    let begins = if crate::pretend::writes_down(cx.lir) {
        "/// What they began with, for a run that goes on from this one.\npub begins: Handlers, "
    } else {
        ""
    };
    let fields: String = more_fields(cx).into_iter().map(|(n, t, _)| format!(" {n}: {t},")).collect();
    out.push(format!(
        "/// One run of the program: the world and the handlers' state, with what an open step puts back.\n\
         #[derive(Clone, Debug)]\npub struct Machine {{ pub world: World, pub handlers: Handlers, {begins}log: rt::undo::Log<Undo>,{fields} }}"
    ));
    out.push(undo);
    if !methods.is_empty() {
        out.push(format!("impl Machine {{ {methods} }}"));
    }
    let start = start(cx, &inits);
    let (events, call) = events(cx);
    let draws = draws(cx);
    let digest: Vec<String> = declared_states(cx)
        .iter()
        .map(|(f, s)| format!("rt::digest::value({:?}, &world.{f});", s.info.qualified))
        .collect();
    let digest = digest.join(" ");
    let registers = registers(cx);
    let things = crate::things::all(cx.lir);
    out.extend(crate::things::declared(cx, &things));
    let mut consts = String::new();
    if cx.lir.has_labels() {
        consts.push_str(&format!(" const SETS: usize = {};", LabelSet::ALL.len()));
    }
    if registers.is_some() {
        consts.push_str(" const DEVICES: bool = true;");
    }
    out.push(format!(
        "impl Program for Machine {{\n\
         type World = World; type Event = Event; type Out = Out; type Typed = Typed; type Thing = {}; type Undo = Undo;{consts}\n\n\
         {start}\n\n\
         fn world(&self) -> &World {{ &self.world }}\n\n\
         fn set_world(&mut self, world: World) {{ self.world = world; }}\n\n\
         fn undo_log(&mut self) -> &mut rt::undo::Log<Undo> {{ &mut self.log }}\n\n\
         fn put_back(&mut self, undo: Undo) -> R<()> {{ {put_back} }}\n\n\
         fn digest_world({}: &World) {{ {digest} }}\n\n\
         fn tests() -> &'static [TestDecl<Machine>] {{ crate::checks::TESTS }}\n\n\
         fn laws() -> &'static [LawDecl<Machine>] {{ crate::checks::LAWS }}\n\n\
         fn checks() -> &'static [Check<Machine>] {{ crate::checks::CHECKS }}\n\n\
         {draws}\n\n{call}\n\n{}\n\n{}\n\n{}\n\n{} {} }}",
        if things.is_empty() { "()" } else { "Thing" },
        declared("world", &digest),
        crate::things::keys(cx, &things),
        registers.unwrap_or_default(),
        crate::pretend::take_over(cx),
        crate::drawn::hooks(cx).join("\n\n"),
        crate::kernel::hooks(cx)
    ));
    out.extend(pairs(cx));
    out.extend(ops);
    out.extend(events);
    out.join("\n\n")
}

/// What the machine has only when the program needs it: a field's name, its type and its first value.
fn more_fields(cx: &Cx<'_>) -> Vec<(&'static str, &'static str, String)> {
    let kernel: Vec<String> = states(cx, |role| role == StateRole::Kernel).into_iter().map(|(f, _)| f).collect();
    let mut out = Vec::new();
    if !kernel.is_empty() {
        out.push(("pub kernel", "Kernel", format!("Kernel {{ {} }}", kernel.join(", "))));
    }
    if cx.lir.kernel.is_some() {
        let default = || "Default::default()".to_string();
        out.push(("pub between", "rt::world::Between<Machine>", default()));
        if cx.lir.rules.iter().any(|r| r.kind == RuleKind::Task) {
            out.push(("pub strand", "Option<rt::task::Strand<Machine>>", "None".into()));
        }
        if !cx.asks.is_empty() {
            out.push(("pub calls", "rt::live::Calls", default()));
        }
    }
    out
}

fn world(cx: &Cx<'_>) -> Vec<String> {
    let fields = |of: Vec<(String, &State)>| -> String {
        of.iter().map(|(f, s)| format!("/// `{}`\npub {f}: {},", s.info.qualified, cx.ty(&s.ty, None))).collect()
    };
    let shown: Vec<String> =
        seen(cx).iter().map(|(f, s)| format!("format!(\"{}: {{}}\", self.{f}.show())", s.info.qualified)).collect();
    let kernel = fields(states(cx, |role| role == StateRole::Kernel));
    let kernel = (!kernel.is_empty()).then(|| {
        let says = "What waits, what falls due and what is under way: a part of each commit that no program sees.";
        format!("/// {says}\n#[derive(Clone, Debug)]\npub struct Kernel {{ {kernel} }}")
    });
    let mut out = vec![
        format!("/// Every state's value at one moment.\n{VALUE}\npub struct World {{ {} }}", fields(seen(cx))),
        format!(
            "impl Show for World {{ fn show(&self) -> String {{ rt::show::seq(\"World(\", [{}].into_iter(), \")\") }} }}",
            shown.join(", ")
        ),
    ];
    out.extend(kernel);
    out
}

/// The machine at the initial world: every state's initial value, then each checked against its type.
fn start(cx: &mut Cx<'_>, handlers: &[String]) -> String {
    let lir = cx.lir;
    let fields: Vec<String> = (0..lir.states.len()).map(|i| cx.names.state(StateId(i as u32)).to_string()).collect();
    let world: Vec<String> = seen(cx).into_iter().map(|(f, _)| f).collect();
    let more: String =
        more_fields(cx).into_iter().map(|(n, _, v)| format!(", {}: {v}", n.trim_start_matches("pub "))).collect();
    let mut fx = Fx::new(cx, None, false);
    let mut lines = Vec::new();
    for (f, s) in fields.iter().zip(&lir.states) {
        let v = match &s.init {
            Some(e) => {
                let c = fx.value(e);
                if c.m {
                    let what = "an initial state value that needs the machine (a rule, a state or an effect)";
                    fx.cx.unsupported(s.info.span, what);
                }
                c.seal()
            }
            None => empty_of(&s.ty).unwrap_or_else(|| {
                let what = "a state that is not a collection or an Option needs an initial value";
                fx.cx.unsupported(s.info.span, what);
                "Default::default()".into()
            }),
        };
        lines.push(format!("let {f} = {v};"));
    }
    for (f, s) in fields.iter().zip(&lir.states) {
        if fx.cx.dty_m(&s.check) {
            fx.cx.unsupported(s.info.span, "a state whose type's claim needs the machine");
        }
        lines.extend(fx.check(&s.check, f, &format!("the initial value of {}", s.info.qualified)));
    }
    let handlers = format!("Handlers {{ {} }}", handlers.join(", "));
    let (held, placed) = if crate::pretend::writes_down(lir) {
        (format!("let begins = {handlers};"), "handlers: begins.clone(), begins".to_string())
    } else {
        (String::new(), format!("handlers: {handlers}"))
    };
    format!(
        "fn start() -> R<Machine> {{ {} {held} Ok(Machine {{ world: World {{ {} }}, {placed}, log: rt::undo::Log::default(){more} }}) }}",
        lines.join(" "),
        world.join(", "),
    )
}

const RETURNS: &str = "return ";

/// The calls a trace records and what they give; and `Program::call`.
fn events(cx: &Cx<'_>) -> (Vec<String>, String) {
    let lir = cx.lir;
    let (mut variants, mut shows, mut calls, mut rules) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut tasks = 0;
    for (i, r) in lir.rules.iter().enumerate().filter(|(i, _)| is_event(lir, RuleId(*i as u32))) {
        let v = cx.names.event(RuleId(i as u32)).to_string();
        let names = names::params(&r.params);
        let fields: Vec<String> =
            names.iter().zip(&r.params).map(|(n, p)| format!("{n}: {}", cx.ty(&p.ty, None))).collect();
        variants.push(format!("/// `{}`\n{v} {{ {} }},", r.info.qualified, fields.join(", ")));
        rules.push(format!("Event::{v} {{ .. }} => {i},"));
        let shown: Vec<String> = names
            .iter()
            .zip(&r.params)
            .enumerate()
            .map(|(k, (n, p))| match k {
                0 => format!("{n}.show()"),
                _ => format!("format!(\"{}: {{}}\", {n}.show())", p.name),
            })
            .collect();
        let pat = format!("Event::{v} {{ {} }}", names.join(", "));
        shows.push(format!(
            "{pat} => rt::show::seq(\"{}(\", [{}].into_iter(), \")\"),",
            lir.called(RuleId(i as u32)),
            shown.join(", ")
        ));
        let lent = cx.lent_by(&r.params, &r.body);
        let given = names.iter().zip(&r.params).zip(lent).map(|((n, p), lent)| {
            let a = match (lent, cx.copy(&p.ty)) {
                (true, _) => n.clone(),
                (_, true) => format!("*{n}"),
                _ => format!("{n}.clone()"),
            };
            if p.default.is_some() { format!("Some({a})") } else { a }
        });
        let args: Vec<String> = std::iter::once("self".to_string()).chain(given).collect();
        let path = cx.names.path(None, r.info.module, cx.names.rule(RuleId(i as u32)));
        let gives = cx.names.out(&r.result).unwrap_or("Unit");
        if r.kind == RuleKind::Task {
            let why = format!("`{}` is a task: it is started", r.info.qualified);
            calls.push(format!("Event::{v} {{ .. }} => {RETURNS}Err(rt::stop(\"E-RUNTIME\", {why:?})),"));
            tasks += 1;
            continue;
        }
        calls.push(format!("{pat} => rt::settle({path}({}))?.map(Out::{gives}),", args.join(", ")));
    }
    let outs: Vec<(String, String)> = cx.names.outs().map(|(t, n)| (n.clone(), cx.ty(t, None))).collect();
    let gives: Vec<String> = outs.iter().map(|(n, t)| format!("{n}({t}),")).collect();
    let shown: Vec<String> = outs.iter().map(|(n, _)| format!("Out::{n}(v) => v.show(),")).collect();
    let items = vec![
        format!(
            "/// A call of a rule with its arguments, as a trace records it.\n{VALUE}\npub enum Event {{ {} }}",
            variants.join(" ")
        ),
        format!("impl Show for Event {{ fn show(&self) -> String {{ {} }} }}", matched("self", &shows)),
        format!("/// What a rule gives, one variant per result type.\n{VALUE}\npub enum Out {{ {} }}", gives.join(" ")),
        format!("impl Show for Out {{ fn show(&self) -> String {{ {} }} }}", matched("self", &shown)),
        "/// A step's reply: the rule's value or its refusal.\npub type Reply = rt::trace::Reply<Out>;".into(),
        "/// The world at a moment of a trace.\npub type Moment = rt::trace::Moment<World>;".into(),
        "/// One step of a trace: the call, its reply, the world before and after.\npub type Step = rt::trace::Step<Event, Out, World>;".into(),
        "/// What a law reads.\npub type Trace = rt::trace::Trace<Event, Out, World>;".into(),
        "/// The draws of one call, one start world, one run or one set of a law's parameters.\npub type Draw<'a> = rt::draw::Draw<'a, Machine>;".into(),
    ];
    let call = match calls.len() {
        0 => "match *event {}".into(),
        // Each arm is what it returns.
        n if n == tasks => matched("event", &calls).replace(RETURNS, ""),
        _ => format!("Ok({})", matched("event", &calls)),
    };
    let rule = matched("event", &rules);
    let methods = format!(
        "fn rule_of(event: &Event) -> usize {{ {rule} }}\n\n\
         fn call(&mut self, event: &Event) -> R<Result<Out, Failure>> {{ {call} }}"
    );
    (items, methods)
}

/// What a law over two traces asks of a call; `None` where there is no such law. What falls due by itself is no call.
fn pairs(cx: &Cx<'_>) -> Option<String> {
    let lir = cx.lir;
    let over_two: Vec<&Law> = lir.laws.iter().filter(|l| l.beside.is_some()).collect();
    if over_two.is_empty() {
        return None;
    }
    let traced: BTreeSet<RuleId> = over_two.iter().flat_map(|l| &l.traced).copied().collect();
    let (mut rules, mut takes) = (Vec::new(), Vec::new());
    for id in &traced {
        let (name, params) = (cx.names.event(*id), &lir.rule(*id).params);
        rules.push(format!("Event::{name} {{ .. }} => ({}, {}),", id.index(), params.len()));
        takes.extend(params.iter().map(|p| names::ident(&p.name)).enumerate().map(|(i, p)| {
            let new = if p == "other" { "another" } else { "other" };
            format!("(Event::{name} {{ {p}, .. }}, Event::{name} {{ {p}: {new}, .. }}, {i}) => *{p} = {new},")
        }));
    }
    if (0..lir.rules.len()).filter(|r| is_event(lir, RuleId(*r as u32))).count() > traced.len() {
        rules.push("_ => (0, 0),".into());
    }
    let takes = match takes.is_empty() {
        true => String::new(),
        false => format!("match (&mut event, other, at) {{ {} _ => {{}} }}", takes.join(" ")),
    };
    let taken = params(&["other: Event".into(), "at: usize".into()], &takes);
    let changes = if takes.is_empty() { "" } else { "mut " };
    let chance = if lir.kernel.is_some() {
        "fn chance_from(&mut self, seed: u64, ids: u64) { rt::world::chance_from(self, seed, ids); }

\
         fn ids(&self) -> u64 { u64::try_from(rt::world::Waits::counters(self).ids).unwrap_or(0) }

\
         fn chosen(&mut self, rng: &mut rt::rng::Rng, law: usize, close: Option<&mut rt::close::Close<Machine>>) -> Result<Option<rt::law::Next<Event>>, rt::runner::Note> { rt::choice::chosen(self, rng, law, close) }\n\n\
         fn happens(&mut self, rng: &mut rt::rng::Rng, next: &rt::law::Next<Event>, run: &mut rt::law::Executed<Machine>) -> Result<bool, rt::runner::Note> { rt::choice::happens(self, rng, next, run) }"
    } else {
        ""
    };
    Some(format!(
        "impl rt::pair::Pairs for Machine {{ fn called(event: &Event) -> (usize, usize) {{ {} }}

\
         fn with_argument({changes}event: Event, {taken}) -> Event {{ {takes} event }}

{chance} }}",
        matched("event", &rules)
    ))
}

/// The methods that see a world and an event, and those that draw one.
fn draws(cx: &mut Cx<'_>) -> String {
    let lir = cx.lir;
    let world: Vec<String> = if !lir.has_traces() {
        Vec::new()
    } else {
        let mut fields = Vec::new();
        for (f, s) in seen(cx) {
            let at_first =
                if cx.copy(&cx.lty(&s.check)) { format!("m.world.{f}") } else { format!("m.world.{f}.clone()") };
            // Nobody owns anything in a world that no call has led to, and no device has done anything.
            fields.push(match s.role {
                StateRole::Ledger(_) | StateRole::Device => format!("{f}: {at_first}"),
                StateRole::Program | StateRole::Kernel => {
                    let drawn = draw_for(cx, &s.info.labels, &s.check);
                    format!("{f}: if !whole && draw.keeps() {{ {at_first} }} else {{ {drawn} }}")
                }
            });
        }
        fields
    };
    let world = if !lir.has_traces() {
        "Err(rt::stop(\"E-GEN\", \"no law draws a world\"))".to_string()
    } else {
        format!("{}Ok(World {{ {} }})", if world.is_empty() { "" } else { "let m = self; " }, world.join(", "))
    };
    let traced: BTreeSet<RuleId> =
        lir.laws.iter().flat_map(|l| l.traced.iter().chain(&l.start_rules)).copied().collect();
    let mut arms = Vec::new();
    let things = crate::things::all(lir);
    for id in traced {
        let params = &lir.rule(id).params;
        let (mut before, owned) = crate::drawn::owned(cx, params);
        before.extend((!things.is_empty()).then(|| "draw.looks(&m.world);".to_string()));
        let fields: Vec<String> = params
            .iter()
            .zip(names::params(params))
            .zip(owned)
            .enumerate()
            .map(|(i, ((p, n), owned))| {
                let drawn = |cx: &mut Cx<'_>| draw_for(cx, &p.labels, &p.check);
                let value = owned.unwrap_or_else(|| match crate::things::kind(&things, id, i) {
                    None => drawn(cx),
                    Some(kind) => {
                        format!("match draw.about({kind}) {{ Some(Thing::Of{kind}(v)) => v, _ => {} }}", drawn(cx))
                    }
                });
                format!("{n}: {value}")
            })
            .collect();
        let event = format!("Ok(Event::{} {{ {} }})", cx.names.event(id), fields.join(", "));
        arms.push(match before.is_empty() {
            true => format!("{} => {event},", id.index()),
            false => format!("{} => {{ {} {event} }}", id.index(), before.join(" ")),
        });
    }
    let event = if arms.is_empty() {
        "Err(rt::stop(\"E-GEN\", \"no law draws a call\"))".to_string()
    } else {
        let m =
            if arms.iter().any(|a| a.contains("(m, draw)") || a.contains("m.world")) { "let m = self; " } else { "" };
        format!(
            "{m}match rule {{ {} _ => Err(rt::stop(\"E-GEN\", \"no law draws a call of this rule\")), }}",
            arms.join(" ")
        )
    };
    let own = |list: &[&str], body: &str| {
        let list: Vec<String> = list.iter().map(|s| (*s).to_string()).collect();
        params(&list, body)
    };
    format!(
        "fn see_world(world: &World, seen: &mut Seen<Typed>) {{ crate::seen::world(world, seen); }}\n\n\
         fn see_event(event: &Event, seen: &mut Seen<Typed>) {{ crate::seen::event(event, seen); }}\n\n\
         fn random_world(&mut self, {}) -> R<World> {{ {world} }}\n\n\
         fn random_event(&mut self, {}) -> R<Event> {{ {event} }}",
        own(&["draw: &mut Draw<'_>", "whole: bool"], &world),
        own(&["draw: &mut Draw<'_>", "rule: usize"], &event)
    )
}

/// The hook that draws what the devices change before a call.
fn registers(cx: &mut Cx<'_>) -> Option<String> {
    let lir = cx.lir;
    if lir.devices.is_empty() || !lir.has_traces() {
        return None;
    }
    let mut lines = Vec::new();
    for d in &lir.devices {
        let state = lir.state(d.registers);
        let LTy::Named(ty) = state.ty else { continue };
        let TypeDef::Record { fields } = &lir.ty(ty).def else { continue };
        for i in &d.readable {
            let f = &fields[*i as usize];
            let register = format!("m.world.{}.{}", cx.names.state(d.registers), names::ident(&f.name));
            lines.push(format!("if draw.keeps() {{ {register} = {}; }}", draw_for(cx, &f.labels, &f.check)));
        }
    }
    Some(format!(
        "fn registers(&mut self, draw: &mut Draw<'_>) -> R<()> {{ let m = self; {} Ok(()) }}",
        lines.join(" ")
    ))
}

/// The value a state or handler state starts with when none is written.
pub fn empty_of(t: &LTy) -> Option<String> {
    match t {
        LTy::Map(..) => Some("BTreeMap::new()".into()),
        LTy::Set(_) => Some("BTreeSet::new()".into()),
        LTy::List(_) => Some("Vec::new()".into()),
        LTy::Option(_) => Some("Opt::None".into()),
        _ => None,
    }
}
