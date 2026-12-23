//! `machine.rs`: the world (every state), the machine that holds it with the handlers' state, its writes and what
//! undoes them, each handler operation, and what traces are made of (events, replies, draws).

use crate::code::{Code, Fx, declared, params};
use crate::cx::Cx;
use crate::decls::VALUE;
use crate::dty::draw;
use crate::kernel::is_event;
use crate::names::ident;
use crate::undo::{Change, Root, Writes};
use spec_lang_emit::names::{Unique, pascal};
use spec_lang_ir::{HandlerId, RuleId, RuleKind, StateId};
use spec_lang_lir::{LTy, State, StateRole, walk};
use std::collections::BTreeSet;

/// Types `machine.rs` names without a path: a handler's state has another name.
const OWN: &[&str] = &[
    "BTreeMap", "BTreeSet", "Box", "Check", "Draw", "Event", "Failure", "Fun", "Handlers", "Int", "LawDecl", "Machine",
    "Never", "Opt", "Out", "Program", "R", "Range", "Reply", "Seen", "Self", "Show", "Step", "String", "TestDecl",
    "Trace", "Typed", "Undo", "Vec", "World",
];

/// The states of a role, each with its field's name.
fn states<'l>(cx: &Cx<'l>, role: StateRole) -> Vec<(String, &'l State)> {
    let field = |i: usize| cx.names.state(StateId(i as u32)).to_string();
    let all = cx.lir.states.iter().enumerate().filter(|(_, s)| s.role == role);
    all.map(|(i, s)| (field(i), s)).collect()
}

/// The states a program can see.
fn seen<'l>(cx: &Cx<'l>) -> Vec<(String, &'l State)> {
    states(cx, StateRole::Program)
}

/// `match` over a reference to an enum, which may have no variant.
fn matched(on: &str, arms: &[String]) -> String {
    if arms.is_empty() { format!("match *{on} {{}}") } else { format!("match {on} {{ {} }}", arms.join(" ")) }
}

pub fn file(cx: &mut Cx<'_>) -> String {
    let mut out = world(cx);
    let (handlers, inits) = handlers(cx);
    out.extend(handlers);
    // The operations write the handlers' state: they come before what every write needs.
    let mut ops = Vec::new();
    for (hi, h) in cx.lir.handlers.iter().enumerate() {
        for (oi, op) in h.ops.iter().enumerate() {
            ops.push(op_item(cx, hi, oi, &op.name));
        }
    }
    let (undo, methods, put_back) = crate::undo::items(cx);
    let fields: String = more_fields(cx).into_iter().map(|(n, t, _)| format!(" {n}: {t},")).collect();
    out.push(format!(
        "/// One run of the program: the world and the handlers' state, with what an open step puts back.\n\
         #[derive(Clone, Debug)]\npub struct Machine {{ pub world: World, pub handlers: Handlers, log: rt::undo::Log<Undo>,{fields} }}"
    ));
    out.push(undo);
    if !methods.is_empty() {
        out.push(format!("impl Machine {{ {methods} }}"));
    }
    let start = start(cx, &inits);
    let (events, call) = events(cx);
    let draws = draws(cx);
    let digest: Vec<String> =
        seen(cx).iter().map(|(f, s)| format!("rt::digest::value({:?}, &world.{f});", s.info.qualified)).collect();
    let digest = digest.join(" ");
    out.push(format!(
        "impl Program for Machine {{\n\
         type World = World; type Event = Event; type Out = Out; type Typed = Typed; type Undo = Undo;\n\n\
         {start}\n\n\
         fn world(&self) -> &World {{ &self.world }}\n\n\
         fn set_world(&mut self, world: World) {{ self.world = world; }}\n\n\
         fn undo_log(&mut self) -> &mut rt::undo::Log<Undo> {{ &mut self.log }}\n\n\
         fn put_back(&mut self, undo: Undo) -> R<()> {{ {put_back} }}\n\n\
         fn digest_world({}: &World) {{ {digest} }}\n\n\
         fn tests() -> &'static [TestDecl<Machine>] {{ crate::checks::TESTS }}\n\n\
         fn laws() -> &'static [LawDecl<Machine>] {{ crate::checks::LAWS }}\n\n\
         fn checks() -> &'static [Check<Machine>] {{ crate::checks::CHECKS }}\n\n\
         {draws}\n\n{call}\n\n{} }}",
        declared("world", &digest),
        crate::kernel::hooks(cx)
    ));
    out.extend(ops);
    out.extend(events);
    out.join("\n\n")
}

/// What the machine has only when the program needs it: a field's name, its type and its first value.
fn more_fields(cx: &Cx<'_>) -> Vec<(&'static str, &'static str, String)> {
    let kernel: Vec<String> = states(cx, StateRole::Kernel).into_iter().map(|(f, _)| f).collect();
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
    }
    out
}

fn world(cx: &Cx<'_>) -> Vec<String> {
    let fields = |of: Vec<(String, &State)>| -> String {
        of.iter().map(|(f, s)| format!("/// `{}`\npub {f}: {},", s.info.qualified, cx.ty(&s.ty, None))).collect()
    };
    let shown: Vec<String> =
        seen(cx).iter().map(|(f, s)| format!("format!(\"{}: {{}}\", self.{f}.show())", s.info.qualified)).collect();
    let kernel = fields(states(cx, StateRole::Kernel));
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

/// The handlers' pretend state, and each field's initial value.
fn handlers(cx: &mut Cx<'_>) -> (Vec<String>, Vec<String>) {
    let lir = cx.lir;
    let (mut out, mut fields, mut inits) = (Vec::new(), Vec::new(), Vec::new());
    let mut types = Unique::new("");
    OWN.iter().for_each(|n| types.reserve(*n));
    for (i, h) in (0..).zip(&lir.handlers) {
        let Some(p) = lir.pretend_of(h) else { continue };
        let name = types.take(&pascal(&p.name));
        let field = cx.names.handler(HandlerId(i)).to_string();
        let own: Vec<String> =
            p.state.iter().map(|s| format!("pub {}: {},", ident(&s.name), cx.ty(&s.ty, None))).collect();
        out.push(format!(
            "/// The state of `{}`, what tests run for `{}`.\n#[derive(Clone, Debug)]\npub struct {name} {{ {} }}",
            p.name,
            h.name,
            own.join(" ")
        ));
        let mut fx = Fx::new(cx, None, false);
        let mut values = Vec::new();
        for s in &p.state {
            let v = match &s.default {
                Some(e) => fx.value(e).seal(),
                None => empty_of(&s.ty).unwrap_or_else(|| "Default::default()".into()),
            };
            values.push(format!("{}: {v}", ident(&s.name)));
        }
        fields.push(format!("pub {}: {name},", field));
        inits.push(format!("{}: {name} {{ {} }}", field, values.join(", ")));
    }
    out.push(format!(
        "/// Every handler's pretend state.\n#[derive(Clone, Debug)]\npub struct Handlers {{ {} }}",
        fields.join(" ")
    ));
    (out, inits)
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
    format!(
        "fn start() -> R<Machine> {{ {} Ok(Machine {{ world: World {{ {} }}, handlers: Handlers {{ {} }}, log: rt::undo::Log::default(){more} }}) }}",
        lines.join(" "),
        world.join(", "),
        handlers.join(", ")
    )
}

/// The calls a trace records and what they give; and `Program::call`.
fn events(cx: &Cx<'_>) -> (Vec<String>, String) {
    let lir = cx.lir;
    let (mut variants, mut shows, mut calls) = (Vec::new(), Vec::new(), Vec::new());
    for (i, r) in lir.rules.iter().enumerate().filter(|(i, _)| is_event(lir, RuleId(*i as u32))) {
        let v = cx.names.event(RuleId(i as u32)).to_string();
        let names: Vec<String> = r.params.iter().map(|p| ident(&p.name)).collect();
        let fields: Vec<String> =
            names.iter().zip(&r.params).map(|(n, p)| format!("{n}: {}", cx.ty(&p.ty, None))).collect();
        variants.push(format!("/// `{}`\n{v} {{ {} }},", r.info.qualified, fields.join(", ")));
        let module = lir.modules[r.info.module.index()].name.rsplit('.').next().unwrap_or("").to_string();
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
            "{pat} => rt::show::seq(\"{module}.{}(\", [{}].into_iter(), \")\"),",
            lir.written(&r.info),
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
            calls.push(format!("Event::{v} {{ .. }} => return Err(rt::stop(\"E-RUNTIME\", {why:?})),"));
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
        "/// One step of a trace: the call, its reply, the world before and after.\npub type Step = rt::trace::Step<Event, Out, World>;".into(),
        "/// What a law reads.\npub type Trace = rt::trace::Trace<Event, Out, World>;".into(),
        "/// The draws of one call, one start world, one run or one set of a law's parameters.\npub type Draw<'a> = rt::draw::Draw<'a, Machine>;".into(),
    ];
    let call = if calls.is_empty() { "match *event {}".into() } else { format!("Ok({})", matched("event", &calls)) };
    (items, format!("fn call(&mut self, event: &Event) -> R<Result<Out, Failure>> {{ {call} }}"))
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
            fields.push(format!("{f}: if !whole && draw.keeps() {{ {at_first} }} else {{ {} }}", draw(cx, &s.check)));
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
    for id in traced {
        let params = &lir.rule(id).params;
        let fields: Vec<String> =
            params.iter().map(|p| format!("{}: {}", ident(&p.name), draw(cx, &p.check))).collect();
        arms.push(format!("{} => Ok(Event::{} {{ {} }}),", id.index(), cx.names.event(id), fields.join(", ")));
    }
    let event = if arms.is_empty() {
        "Err(rt::stop(\"E-GEN\", \"no law draws a call\"))".to_string()
    } else {
        let m = if arms.iter().any(|a| a.contains("(m, draw)")) { "let m = self; " } else { "" };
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

/// The value a state or handler state starts with when none is written.
fn empty_of(t: &LTy) -> Option<String> {
    match t {
        LTy::Map(..) => Some("BTreeMap::new()".into()),
        LTy::Set(_) => Some("BTreeSet::new()".into()),
        LTy::List(_) => Some("Vec::new()".into()),
        LTy::Option(_) => Some("Opt::None".into()),
        _ => None,
    }
}

fn op_item(cx: &mut Cx<'_>, hi: usize, oi: usize, name: &str) -> String {
    let lir = cx.lir;
    let h = &lir.handlers[hi];
    let op = &h.ops[oi];
    let f = cx.names.op(HandlerId(hi as u32), oi as u32).to_string();
    let ret = cx.ty(&op.result, None);
    let arm = lir.pretend_of(h).and_then(|p| p.arms.get(oi).and_then(Option::as_ref).map(|a| (p, a)));
    let doc = format!("/// `{}.{name}` of library `{}`: in checks, its pretend runs.", h.name, h.library);
    let Some((pretend, arm)) = arm else {
        let list: Vec<String> =
            op.params.iter().flatten().map(|p| format!("_{}: {}", ident(&p.name), cx.ty(&p.ty, None))).collect();
        return format!(
            "{doc}\npub fn {f}(_m: &mut Machine, {}) -> R<{ret}> {{ Err(rt::stop(\"E-UNSUPPORTED\", \"`{}.{name}`: library `{}` has no pretend for it\")) }}",
            list.join(", "),
            h.name,
            h.library
        );
    };
    let mut list = vec!["m: &mut Machine".to_string()];
    list.extend(arm.params.iter().map(|(n, t)| format!("{}: {}", ident(n), cx.ty(t, None))));
    let field = cx.names.handler(HandlerId(hi as u32)).to_string();
    let own = walk::locals(&arm.body);
    let mut fx = Fx::new(cx, None, true);
    let mut lines = Vec::new();
    for ((n, _), p) in arm.params.iter().zip(op.params.iter().flatten()) {
        lines.extend(fx.check(&p.check, &ident(n), &format!("argument `{}` of `{}.{name}`", p.name, h.name)));
    }
    for s in pretend.state.iter().filter(|s| own.read.contains(&s.name) || own.written.contains(&s.name)) {
        let mt = if own.written.contains(&s.name) { "mut " } else { "" };
        let clone = if fx.cx.copy(&s.ty) { "" } else { ".clone()" };
        lines.push(format!("let {mt}{} = m.handlers.{field}.{}{clone};", ident(&s.name), ident(&s.name)));
    }
    let v: Code = fx.value(&arm.body);
    lines.extend(v.pre.iter().cloned());
    if arm.body.ty == op.result {
        lines.push(format!("let reply: {ret} = {};", v.text));
    } else {
        // A rule operation's body runs for its effect on the state; its reply is `()`.
        lines.push(format!("let _ = {};", v.text));
        lines.push(format!("let reply: {ret} = Default::default();"));
    }
    for s in pretend.state.iter().filter(|s| own.written.contains(&s.name)) {
        let root = Root::Handler { handler: field.clone(), field: ident(&s.name), ty: s.ty.clone() };
        let (method, _) = Writes::method(cx, root, Vec::new(), Change::Set);
        lines.push(format!("m.{method}({});", ident(&s.name)));
    }
    lines.push("Ok(reply)".into());
    let text = lines.join(" ");
    format!("{doc}\npub fn {f}({}) -> R<{ret}> {{ {text} }}", params(&list, &text))
}
