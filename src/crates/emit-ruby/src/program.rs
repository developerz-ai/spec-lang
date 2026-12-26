//! `lib/program.rb`: the program as data a runtime reads. Every state, rule, `fn`, law, handler and app by
//! name, with its parameters' declared types; nothing here is specific to a library.

use crate::code;
use crate::expr::keywords_from;
use crate::file::HEADER;
use crate::gen_::{Fx, Gen, R};
use crate::names;
use crate::schedule;
use spec_lang_emit::model::{Hidden, declared, stored};
use spec_lang_ir::laws::Thing;
use spec_lang_ir::{PretendId, RuleId, StateId};
use spec_lang_lir::manifest::{Named, Note, NoteArg, NoteValue};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::program::{State, StateRole};
use spec_lang_lir::{DTy, Handler, Info, LTy, LabelKind, Lir, Manifest, OpKind, Param, Pretend, set_of};

/// The states by their member of the world, the parameters by their rule and their number.
fn thing(g: &Gen<'_>, t: &Thing) -> String {
    let states: Vec<String> = t.states.iter().map(|s| format!(":{}", g.names.world[s.index()])).collect();
    let param = |(r, i): &(RuleId, usize)| format!("[{}, {i}]", code::string(&g.lir.rule(*r).info.qualified));
    let params: Vec<String> = t.params.iter().map(param).collect();
    format!("Spec::Thing.new([{}], [{}])", states.join(", "), params.join(", "))
}

pub(crate) fn file(g: &Gen<'_>, requires: &[&str]) -> R<String> {
    let lir = g.lir;
    let mut fx = Fx::outside(g);
    let mut entries = Vec::new();
    for (i, s) in lir.states.iter().enumerate() {
        let ty = fx.dty(&s.check)?;
        let init = match (&s.init, Fx::empty_of(&s.ty)) {
            (Some(e), _) => fx.expr(e)?.s,
            (None, Some(empty)) => empty.to_string(),
            (None, None) => {
                return Err(g.unsupported(
                    s.info.span,
                    "a state that is not a collection or an Option, without an initial value",
                ));
            }
        };
        let mut args =
            vec![code::string(&s.info.qualified), format!(":{}", g.names.world[i]), thunk(&ty), thunk(&init)];
        match s.role {
            StateRole::Program => {}
            StateRole::Kernel => {
                let index = lir.kernel.iter().find_map(|k| k.index.as_ref());
                let follows = index.is_some_and(|x| x.states.contains(&StateId(i as u32)));
                args.push(if follows { "hidden: true, follows: true" } else { "hidden: true" }.into());
            }
            StateRole::Device => args.push(format!("device: {}", readable(g, StateId(i as u32), s))),
            StateRole::Ledger(_) => args.push("ledger: true".into()),
        }
        args.extend(labels(&s.info.labels));
        entries.push(code::call("p.state", &args).s);
    }
    for (i, r) in lir.rules.iter().enumerate().filter(|(_, r)| !r.is_generic()) {
        let mut args = callable(&mut fx, &r.info, &r.params)?;
        args.extend(triggers(&r.triggers));
        let result = match declared(&r.result) {
            Some(DTy::Unit) => None,
            Some(d) => Some(fx.dty(&d)?),
            None => fx.shown_as(&r.result),
        };
        args.extend(result.map(|t| format!("result: {}", thunk(&t))));
        args.extend(why(&r.info));
        let writes: Vec<String> =
            g.facts.rules[i].writes.iter().map(|s| lir.state(*s).info.qualified.clone()).collect();
        if !writes.is_empty() {
            args.push(format!("writes: {}", code::words(&writes)));
        }
        // `seats.up`, a part of a use of a kind, or `Board.put`, a member: its dot is none behind a module.
        if lir.written(&r.info).contains('.') {
            args.push(format!("short: {}", code::string(&lir.called(RuleId(i as u32)))));
        }
        args.extend(foreign(&r.body));
        args.extend(r.on_behalf.map(|of| format!("on_behalf: {}", code::string(&lir.rule(of).info.qualified))));
        entries.push(code::call("p.rule", &args).s);
    }
    for f in lir.fns.iter().filter(|f| !f.is_generic()) {
        let mut args = callable(&mut fx, &f.info, &f.params)?;
        if let Some(t) = &f.result_check {
            args.push(format!("result: {}", thunk(&fx.dty(t)?)));
        }
        args.extend(triggers(&f.triggers));
        args.extend(why(&f.info));
        args.extend(foreign(&f.body));
        entries.push(code::call("p.fn", &args).s);
    }
    for l in &lir.laws {
        let params = params(&mut fx, &l.params)?;
        let locals = names::params(&l.params);
        let call = fx.call_named(&l.info, &locals).s;
        let names_of = |ids: &[spec_lang_ir::RuleId]| {
            code::words(&ids.iter().map(|r| lir.rule(*r).info.qualified.clone()).collect::<Vec<_>>())
        };
        let under: Vec<String> = l.starts_under.iter().map(|u| lir.law(*u).info.qualified.clone()).collect();
        let mut args = vec![
            code::string(&l.info.qualified),
            params,
            format!("->({}) {{ {call} }}", locals.join(", ")),
            format!("trace: {}", l.trace.map_or_else(|| "nil".to_string(), |i| i.to_string())),
            format!("traced: {}", names_of(&l.traced)),
            format!("start: {}", names_of(&l.start_rules)),
            format!("whole_decides: {}", l.whole_decides),
            format!("starts_under: {}", code::words(&under)),
            format!("binds_stored: {}", l.binds_stored),
        ];
        args.extend(l.beside.map(|i| format!("beside: {i}")));
        if lir.kernel.is_some() {
            args.push(format!("fires: {}", names_of(&l.fires)));
            args.extend(l.timed.then(|| "timed: true".to_string()));
            args.extend(l.prompt.then(|| "prompt: true".to_string()));
            args.extend(l.crash.then(|| "crash: true".to_string()));
            // Asked only of a world that something may be under way in.
            args.extend((!l.given.is_empty()).then(|| format!("caused: {}", names_of(&l.caused))));
            args.extend((!l.calls_out.is_empty()).then(|| format!("calls_out: {}", names_of(&l.calls_out))));
        }
        let things: Vec<String> = l.things.iter().map(|t| thing(g, t)).collect();
        args.extend((!things.is_empty()).then(|| format!("things: [{}]", things.join(", "))));
        args.extend(l.ahead.then(|| "ahead: true".to_string()));
        args.extend(l.horizon.map(|d| format!("horizon: {}", code::int(d))));
        entries.push(code::call("p.law", &args).s);
    }
    for h in &lir.handlers {
        entries.push(handler(g, h)?);
    }
    for id in (0..lir.pretends.len() as u32).map(PretendId) {
        entries.push(pretend(g, id)?);
    }
    for a in &lir.apps {
        entries.push(app(g, a));
    }
    if let Some(k) = &lir.kernel {
        entries.push(schedule::entry(g, k)?);
    }
    let mut out = format!(
        "{HEADER}\n# Generated by spec-lang build: the program as data. Do not edit: change the spec and build again.\n\nrequire_relative \"spec\"\n"
    );
    for r in requires {
        out.push_str(&format!("require_relative {}\n", code::string(r)));
    }
    if lir.has_labels() {
        out.push_str("\nSpec.hide_values!\n");
    }
    out.push_str("\n# Every state, rule, fn, law, handler and app of the program, by name.\n");
    out.push_str(&format!("PROGRAM = Spec::Program.new do |p|\n{}\nend\n", code::indent_lines(&entries)));
    Ok(out)
}

/// `triggers: [p.note("http", "http.get", path: "/orders")]`.
fn triggers(all: &[Note]) -> Option<String> {
    let notes: Vec<String> = all.iter().map(note).collect();
    (!notes.is_empty()).then(|| format!("triggers: {}", code::list("", "[", &notes, "]")))
}

/// `extern: "raylib#DrawCube"` for a foreign body.
fn foreign(body: &spec_lang_lir::Body) -> Option<String> {
    match body {
        spec_lang_lir::Body::Extern(x) if x.library.is_empty() => Some(format!("extern: {}", code::string(&x.symbol))),
        spec_lang_lir::Body::Extern(x) => {
            Some(format!("extern: {}", code::string(&format!("{}#{}", x.library, x.symbol))))
        }
        spec_lang_lir::Body::Expr(_) | spec_lang_lir::Body::Machine(_) | spec_lang_lir::Body::Template => None,
    }
}

fn thunk(body: &str) -> String {
    if body.contains('\n') { format!("lambda do\n{}\nend", code::indent(body)) } else { format!("-> {{ {body} }}") }
}

fn why(info: &Info) -> Option<String> {
    info.why.as_ref().map(|why| format!("why: {}", code::string(why)))
}

/// `[p.param("title", -> { Title }), p.param("tags", -> { ... }, optional: true)]`. A machine with a schedule calls a rule
/// by its name and fills in what is absent, so there the defaults stand here too.
fn params(fx: &mut Fx<'_>, params: &[Param]) -> R<String> {
    let all: Vec<&Param> = params.iter().collect();
    let filled = fx.g.lir.kernel.is_some();
    let described = |i: usize| param(fx, &all, i, filled);
    Ok(code::list("", "[", &(0..all.len()).map(described).collect::<R<Vec<_>>>()?, "]"))
}

fn param(fx: &mut Fx<'_>, params: &[&Param], at: usize, filled: bool) -> R<String> {
    let p = params[at];
    let ty = match &p.check {
        // The machine hands it on: nobody checks or draws it, but a trace shows it.
        DTy::Unchecked(of) => match fx.shown_as(of) {
            Some(t) => format!("Spec::Type.shown_as({t})"),
            None => "Spec::Type::PLAIN".into(),
        },
        check => fx.dty(check)?,
    };
    let mut args = vec![code::string(&p.name), thunk(&ty)];
    if p.default.is_some() {
        args.push("optional: true".into());
        if filled {
            args.extend(schedule::default(fx.g, params, at)?);
        }
    }
    args.extend(labels(&p.labels));
    args.extend(p.owned.map(|ledger| format!("owned: :{}", fx.g.names.world[ledger.index()])));
    Ok(code::call("p.param", &args).s)
}

/// Who may see a parameter or a state, when that is not everybody.
pub(crate) fn labels(on: &[LabelKind]) -> Option<String> {
    let bits = set_of(on).bits();
    (bits != 0).then(|| format!("labels: {bits}"))
}

/// Name, parameters, and a lambda that calls the declaration with every argument in one Array; an argument
/// that is `Spec::ABSENT` takes the declaration's default.
fn callable(fx: &mut Fx<'_>, info: &Info, ps: &[Param]) -> R<Vec<String>> {
    let keywords = keywords_from(ps);
    let positional: Vec<String> = (0..keywords.min(ps.len())).map(|i| format!("a[{i}]")).collect();
    let named: Vec<String> =
        names::params(ps).iter().enumerate().skip(keywords).map(|(i, name)| format!("{name}: a[{i}]")).collect();
    let mut args = positional;
    if !named.is_empty() {
        args.push(format!("**Spec.given({})", named.join(", ")));
    }
    let call = fx.call_named(info, &args).s;
    let a = if ps.is_empty() { "_a" } else { "a" };
    Ok(vec![code::string(&info.qualified), params(fx, ps)?, format!("->({a}) {{ {call} }}")])
}

fn note(n: &Note) -> String {
    let mut args = vec![code::string(&n.library), code::string(&n.name)];
    args.extend(n.args.iter().map(note_arg));
    code::call("p.note", &args).s
}

fn note_arg(a: &NoteArg) -> String {
    format!("{}: {}", a.param, note_value(&a.value))
}

fn note_value(v: &NoteValue) -> String {
    match v {
        NoteValue::Int(n) => n.to_string(),
        NoteValue::Text(t) => code::string(t),
        NoteValue::Quantity { value, unit } => format!("Spec::Quantity.new({value}, {})", code::string(unit)),
        NoteValue::Variant { name, args } => {
            let pairs: Vec<String> =
                args.iter().map(|a| format!("{} => {}", code::string(&a.param), note_value(&a.value))).collect();
            format!("Spec::Choice.new({}, {{ {} }})", code::string(name), pairs.join(", "))
        }
        NoteValue::Bool(_) | NoteValue::Name(_) | NoteValue::List(_) | NoteValue::Expr(_) => UNPRINTED.into(),
    }
}

/// A handler: its operations, and the pretend that answers when a test names none.
fn handler(g: &Gen<'_>, h: &Handler) -> R<String> {
    let mut args = vec![code::string(&key(h))];
    args.extend(h.pretend.map(|own| format!("pretend: {}", code::string(&pretend_name(g.lir, own)))));
    let mut ops = Vec::new();
    for op in &h.ops {
        let kind = match op.kind {
            OpKind::Rule => ":rule",
            OpKind::Fn => ":fn",
            OpKind::Test => ":test",
            OpKind::Task => ":task",
        };
        let mut op_args = vec![kind.to_string()];
        if let Some(ps) = &op.params {
            op_args.push(params(&mut Fx::outside(g), ps)?);
        }
        op_args.extend(op.fails.as_ref().map(|name| format!("fails: {}", code::string(name))));
        ops.push(format!("{}: {}", op.name, code::call("p.operation", &op_args).s));
    }
    if !ops.is_empty() {
        args.push(format!("ops: {}", code::list("", "{", &ops, "}")));
    }
    Ok(code::call("p.handler", &args).s)
}

/// `cli.out`: the library or the module, and the name.
fn key(h: &Handler) -> String {
    format!("{}.{}", h.library, h.name)
}

/// The name by which the runtime knows a pretend: its handler's, then its own. Modules may give two one name.
pub(crate) fn pretend_name(lir: &Lir, id: PretendId) -> String {
    let named = |p: &Pretend| format!("{}/{}", key(lir.handler(p.handler)), p.name);
    let name = named(&lir.pretends[id.index()]);
    let before = lir.pretends[..id.index()].iter().filter(|p| named(p) == name).count();
    if before == 0 { name } else { format!("{name}/{}", before + 1) }
}

/// A pretend: what it is told, its state, and an arm for each operation it answers. An arm takes what the pretend was
/// told, its state, then the operation's arguments, and gives the reply and the state as it ends.
fn pretend(g: &Gen<'_>, id: PretendId) -> R<String> {
    let p = &g.lir.pretends[id.index()];
    let handler = g.lir.handler(p.handler);
    let mut args = vec![code::string(&pretend_name(g.lir, id)), code::string(&key(handler))];
    let all: Vec<&Param> = p.config.iter().chain(&p.state).collect();
    for (name, of) in [("config", 0..p.config.len()), ("state", p.config.len()..all.len())] {
        let described = of.map(|i| param(&mut Fx::outside(g), &all, i, true)).collect::<R<Vec<_>>>()?;
        if !described.is_empty() {
            args.push(format!("{name}: {}", code::list("", "[", &described, "]")));
        }
    }
    let records = (0..).zip(&p.records).filter(|(_, is_record)| **is_record);
    let records: Vec<String> = records.map(|(i, _): (usize, _)| i.to_string()).collect();
    if !records.is_empty() {
        args.push(format!("records: [{}]", records.join(", ")));
    }
    let mut arms = Vec::new();
    for (op, arm) in handler.ops.iter().zip(&p.arms) {
        let Some(arm) = arm else { continue };
        let mut fx = Fx::outside(g);
        let mut locals: Vec<String> = p.config.iter().map(|c| fx.bind_param(&c.name)).collect();
        let state: Vec<String> = p.state.iter().map(|s| fx.bind(&s.name, true, true)).collect();
        locals.extend(state.iter().cloned());
        locals.extend(arm.params.iter().map(|(n, _)| fx.bind_param(n)));
        let reply = fx.fresh("reply");
        let value = fx.expr(&arm.body)?.s;
        let body = [crate::stmt::assign(&reply, &value), format!("[{reply}, [{}]]", state.join(", "))];
        arms.push(format!("{}: {}", op.name, crate::expr::lambda_text(&locals, &body)));
    }
    if !arms.is_empty() {
        args.push(format!("arms: {}", code::list("", "{", &arms, "}")));
    }
    Ok(code::call("p.pretend", &args).s)
}

/// `hidden: p.hidden({ "bank.open" => %w[who] }, world: true)`, where something has a label.
fn hidden(h: &Hidden) -> Option<String> {
    let calls: Vec<String> =
        h.calls.iter().map(|(rule, of)| format!("{} => {}", code::string(rule), code::words(of))).collect();
    let args = [code::list("", "{", &calls, "}"), format!("world: {}", h.world)];
    (!h.is_empty()).then(|| format!("hidden: {}", code::call("p.hidden", &args).s))
}

/// One app's manifest.
fn app(g: &Gen<'_>, a: &Manifest) -> String {
    let lir = g.lir;
    let decl = |n: &Named| match n {
        Named::Rule(r) => lir.rule(*r).info.qualified.clone(),
        Named::Fn(f) => lir.func(*f).info.qualified.clone(),
        // `lir::manifest_of` makes no other of an app.
        Named::Type(_) | Named::Const(_) | Named::State(_) | Named::Event(_) | Named::Flow(_) => UNPRINTED.into(),
    };
    let params: Vec<String> = a
        .params
        .iter()
        .map(|p| format!("{} => {}", code::string(&p.name), code::words(&p.decls.iter().map(decl).collect::<Vec<_>>())))
        .collect();
    let states: Vec<String> = stored(lir, &g.facts, a)
        .iter()
        .map(|(s, key)| format!("{} => {}", code::string(&lir.state(*s).info.qualified), code::string(key)))
        .collect();
    let opt = |v: &Option<String>| v.as_ref().map_or("nil".to_string(), |s| code::string(s));
    let mut args = vec![
        code::string(&a.name),
        format!("qualified: {}", code::string(&a.qualified)),
        format!("target: {}", opt(&a.target)),
        format!("shape: {}", opt(&a.shape)),
        format!("notes: {}", code::list("", "[", &a.notes.iter().map(note).collect::<Vec<_>>(), "]")),
        format!("params: {}", code::list("", "{", &params, "}")),
        format!(
            "rules: {}",
            code::words(&a.rules.iter().map(|r| lir.rule(*r).info.qualified.clone()).collect::<Vec<_>>())
        ),
        format!("stored: {}", code::list("", "{", &states, "}")),
    ];
    args.extend(hidden(&Hidden::of(lir, &g.facts, a)));
    code::call("p.app", &args).s
}

/// `%i[rbr lsr]`: the members of the registers of a device that can be read.
fn readable(g: &Gen<'_>, id: StateId, s: &State) -> String {
    let registers = g.lir.devices.iter().find(|d| d.registers == id).map_or(&[][..], |d| &d.readable);
    let LTy::Named(ty) = s.ty else { return "[]".into() };
    let members = g.names.members(ty, None);
    let names: Vec<&str> = registers.iter().map(|i| members[*i as usize].as_str()).collect();
    format!("%i[{}]", names.join(" "))
}
