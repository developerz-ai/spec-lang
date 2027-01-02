//! `program::World` (every state), the handlers' interfaces with their
//! pretends, and `program::Machine`: the world and the handlers, written
//! through `rt::Atomic`, which takes both back on a failure.

use crate::decls::{Params, Unit, banner, includes, origin, params, prologue};
use crate::emit::{Declared, Fx, Gen, Ret, machine_param};
use crate::family::Family;
use crate::names::{HandlerNames, PretendNames, different, ident, string_literal};
use crate::reach::{Reach, asks_when};
use crate::waits::members;
use spec_lang_ir::{HandlerId, StateId};
use spec_lang_lir::program::{HandlerOp, StateRole};
use spec_lang_lir::{Body, Extern, Handler, Info, LTy, Param, Pretend, State};
use std::fmt::Write;

/// The handlers a program can call, those with operations, and their names.
pub fn handlers<'g>(g: &'g Gen<'_>) -> Vec<(HandlerId, &'g Handler, &'g HandlerNames)> {
    let all = g.lir.handlers.iter().zip(&g.names.handlers).enumerate();
    all.filter(|(_, (h, _))| !h.ops.is_empty()).map(|(i, (h, names))| (HandlerId(i as u32), h, names)).collect()
}

/// A parameter list of a declaration without a body.
fn declared_params(g: &Gen<'_>, ps: &[Param]) -> String {
    let names = different(ps.iter().map(|p| p.name.as_str()));
    let one = |(p, name): (&Param, String)| format!("{} {name}", g.param_ty(&p.ty));
    ps.iter().zip(names).map(one).collect::<Vec<_>>().join(", ")
}

fn op_result(g: &Gen<'_>, t: &LTy) -> String {
    if *t == LTy::Unit { "void".into() } else { g.ty(t) }
}

/// The operations of a handler, each with its number and its name.
fn operations<'l>(h: &'l Handler, names: &'l [String]) -> impl Iterator<Item = (u32, &'l HandlerOp, &'l String)> {
    (0..).zip(&h.ops).zip(names).map(|((i, o), name)| (i, o, name))
}

/// An operation as a member function.
fn signature(g: &Gen<'_>, h: HandlerId, (i, o, name): (u32, &HandlerOp, &String)) -> String {
    let lead = g.op_ctx(h, i).then(|| "Machine& ctx".to_string());
    let params = Some(declared_params(g, o.params.as_deref().unwrap_or(&[]))).filter(|p| !p.is_empty());
    let params: Vec<String> = lead.into_iter().chain(params).collect();
    format!("{} {name}({})", op_result(g, &o.result), params.join(", "))
}

fn handler_decl(g: &Gen<'_>, id: HandlerId, h: &Handler, names: &HandlerNames, out: &mut String) {
    let HandlerNames { class, ops, pretends, .. } = names;
    let _ = writeln!(
        out,
        "// handler {}.{}: what a rule may ask of the world outside. A runtime performs it in an app, in tests a\n\
        // pretend does. Until one is installed every operation stops {}.\n\
        class {class} {{\npublic:\nvirtual ~{class}() = default;",
        h.library,
        h.name,
        g.lir.unanswered(id)
    );
    for o in operations(h, ops) {
        let _ = writeln!(out, "virtual {};", signature(g, id, o));
    }
    let _ = writeln!(
        out,
        "// A copy of the handler as it is now: what a refused rule goes back to.\nvirtual std::unique_ptr<{class}> clone() const;\n\
        // Another where a test starts from the end of this one: what it has only written down for the test is as it began.\nvirtual std::unique_ptr<{class}> goes_on() const;\n\
        // Whether the other is the same pretend, was told the same and holds the same.\nvirtual bool same(const {class}& other) const;\n}};\n"
    );
    for (p, names) in g.lir.answers(id).into_iter().zip(pretends) {
        pretend_decl(g, h, p, class, ops, names, out);
    }
}

/// Whether a pretend begins by a constructor: it is told something, or its state has claims to meet.
fn is_told(g: &Gen<'_>, p: &Pretend) -> bool {
    !p.config.is_empty() || p.state.iter().any(|s| g.checks(&s.check))
}

fn pretend_decl(
    g: &Gen<'_>,
    h: &Handler,
    p: &Pretend,
    handler: &str,
    ops: &[String],
    names: &PretendNames,
    out: &mut String,
) {
    let class = &names.class;
    let _ = writeln!(
        out,
        "// pretend {}: what tests run for `{}`.\nclass {class} final : public {handler} {{\npublic:",
        p.name, h.name
    );
    if is_told(g, p) {
        let mut fx = Fx::new(g, None, p.span);
        let defaulted = params(g, &mut fx, &p.config, None).defaulted;
        let explicit = if p.config.is_empty() { "" } else { "explicit " };
        let head = fx.resolve(&format!("{explicit}{class}({defaulted});\n"));
        out.push_str(&head.replace("[[maybe_unused]] ", ""));
    }
    for (o, _) in operations(h, ops).zip(&p.arms).filter(|(_, arm)| arm.is_some()) {
        let _ = writeln!(out, "{} override;", signature(g, p.handler, o));
    }
    let _ = writeln!(
        out,
        "std::unique_ptr<{handler}> clone() const override;\n{}bool same(const {handler}& other) const override;\n\nprivate:",
        if names.first.is_empty() {
            String::new()
        } else {
            format!("std::unique_ptr<{handler}> goes_on() const override;\n")
        }
    );
    for (c, name) in p.config.iter().zip(&names.told) {
        let _ = writeln!(out, "{} {name};", g.dty(&c.check));
    }
    for (s, name) in p.state.iter().zip(&names.state) {
        let _ = write!(out, "{} {name}", g.dty(&s.check));
        if let Some(d) = s.default.as_ref().filter(|_| !is_told(g, p)) {
            let mut fx = Fx::new(g, None, d.span);
            let value = fx.expr_typed(d);
            let _ = write!(out, " = {}", fx.resolve(&value));
        }
        out.push_str(";\n");
    }
    for (state, first) in &names.first {
        let begins = if is_told(g, p) { String::new() } else { format!(" = {}", names.state[*state]) };
        let _ = writeln!(out, "{} {first}{begins};", g.dty(&p.state[*state].check));
    }
    out.push_str("};\n\n");
}

/// The constructor of a pretend: its configuration is bound as the arguments of a call are, then each state begins.
fn told(g: &Gen<'_>, p: &Pretend, names: &PretendNames, out: &mut String) {
    let mut fx = Fx::new(g, None, p.span);
    let first = names.first.iter().map(|(_, first)| first);
    names.told.iter().chain(&names.state).chain(first).for_each(|n| fx.reserve(n));
    let Params { plain, names: told, .. } = params(g, &mut fx, &p.config, None);
    let mut body = String::new();
    prologue(&mut fx, &p.config, &told, &mut body);
    for (c, name) in p.config.iter().zip(&names.told) {
        let _ = writeln!(body, "{name} = {};", fx.local(&c.name));
    }
    for (s, name) in p.state.iter().zip(&names.state) {
        fx.bind_member(&s.name, name);
        if let Some(d) = &s.default {
            let _ = writeln!(body, "{name} = {};", fx.expr_typed(d));
        }
        if let Some(c) = fx.conform(&s.check, name) {
            let _ = writeln!(body, "rt::claim({c}, {});", string_literal(&format!("argument `{}`", s.name)));
        }
    }
    for (state, first) in &names.first {
        let _ = writeln!(body, "{first} = {};", names.state[*state]);
    }
    let class = &names.class;
    let _ = writeln!(out, "{}", fx.resolve(&format!("{class}::{class}({plain}) {{\n{body}}}\n")));
}

fn handler_impl(g: &Gen<'_>, id: HandlerId, h: &Handler, names: &HandlerNames, out: &mut String) {
    let HandlerNames { class, ops, pretends, .. } = names;
    for (i, o, name) in operations(h, ops) {
        let ps = o.params.as_deref().unwrap_or(&[]);
        let lead = g.op_ctx(id, i).then(|| "Machine&".to_string());
        let unnamed: Vec<String> = lead.into_iter().chain(ps.iter().map(|p| g.param_ty(&p.ty))).collect();
        let what = string_literal(&format!("`{}.{}`: nothing answers for `{}`", h.name, o.name, h.library));
        let _ = writeln!(
            out,
            "{} {class}::{name}({}) {{\nrt::stop(\"{}\", {what});\n}}\n",
            op_result(g, &o.result),
            unnamed.join(", "),
            g.lir.unanswered(id)
        );
    }
    let _ = writeln!(
        out,
        "std::unique_ptr<{class}> {class}::clone() const {{\nreturn std::make_unique<{class}>(*this);\n}}\n\n\
        std::unique_ptr<{class}> {class}::goes_on() const {{\nreturn clone();\n}}\n\n\
        bool {class}::same(const {class}& other) const {{\nreturn typeid(*this) == typeid(other);\n}}\n"
    );
    for (p, names) in g.lir.answers(id).into_iter().zip(pretends) {
        pretend_impl(g, h, p, class, ops, names, out);
    }
}

fn pretend_impl(
    g: &Gen<'_>,
    h: &Handler,
    p: &Pretend,
    handler: &str,
    ops: &[String],
    names: &PretendNames,
    out: &mut String,
) {
    let class = &names.class;
    if is_told(g, p) {
        told(g, p, names, out);
    }
    for ((i, o, name), arm) in operations(h, ops).zip(&p.arms) {
        let Some(arm) = arm else { continue };
        let ps = o.params.as_deref().unwrap_or(&[]);
        let has_ctx = g.op_ctx(p.handler, i);
        let mut fx = Fx::new(g, has_ctx.then_some("ctx"), arm.body.span);
        // What the pretend was told and its state are the object's: an arm reads and changes its members.
        let members = p.config.iter().zip(&names.told).chain(p.state.iter().zip(&names.state));
        members.for_each(|(s, member)| fx.bind_member(&s.name, member));
        let mut params: Vec<String> = has_ctx.then(machine_param).into_iter().collect();
        let mut body = String::new();
        let locals: Vec<Declared> = arm.params.iter().map(|(source, _)| fx.declare(source)).collect();
        for (param, Declared { mark, name, .. }) in ps.iter().zip(&locals) {
            params.push(format!("{mark}{} {name}", g.param_ty(&param.ty)));
        }
        // To ask for the name of one without claims would count as a use of it.
        for (param, local) in ps.iter().zip(&locals).filter(|(p, _)| g.checks(&p.check)) {
            let cpp = fx.read(local);
            if let Some(c) = fx.conform(&param.check, &cpp) {
                let what = string_literal(&format!("argument `{}` of `{}.{}`", param.name, h.name, o.name));
                let _ = writeln!(body, "rt::claim({c}, {what});");
            }
        }
        let ret = if o.result == LTy::Unit { Ret::Void } else { Ret::Value };
        fx.tail(&arm.body, &mut body, ret);
        let head = format!("{} {class}::{name}({})", op_result(g, &o.result), params.join(", "));
        let _ = writeln!(out, "{}", fx.resolve(&format!("{head} {{\n{body}}}\n")));
    }
    let _ = writeln!(
        out,
        "std::unique_ptr<{handler}> {class}::clone() const {{\nreturn std::make_unique<{class}>(*this);\n}}\n"
    );
    if !names.first.is_empty() {
        let first: String =
            names.first.iter().map(|(i, first)| format!("next->{} = {first};\n", names.state[*i])).collect();
        let _ = writeln!(
            out,
            "std::unique_ptr<{handler}> {class}::goes_on() const {{\nauto next = std::make_unique<{class}>(*this);\n{first}return next;\n}}\n"
        );
    }
    let held: Vec<String> = names.told.iter().chain(&names.state).map(|n| format!("{n} == that->{n}")).collect();
    let same = if held.is_empty() {
        format!("return dynamic_cast<const {class}*>(&other) != nullptr;")
    } else {
        let that = format!("const auto* that = dynamic_cast<const {class}*>(&other);");
        format!("{that}\nreturn that != nullptr && {};", held.join(" && "))
    };
    let _ = writeln!(out, "bool {class}::same(const {handler}& other) const {{\n{same}\n}}\n");
}

/// `include/program/machine.hpp` and `src/program/machine.cpp`.
pub fn machine(g: &Gen<'_>) -> Vec<Unit> {
    let lir = g.lir;
    let hs = handlers(g);
    let mut reach = Reach::default();
    let mut src_reach = Reach::default();
    for s in &lir.states {
        reach.dty(lir, &s.check);
        s.init.iter().for_each(|e| src_reach.expr(g, e));
    }
    if let Some(k) = &lir.kernel {
        reach.lty(lir, &LTy::Named(k.entry));
        reach.families.insert(if k.runs.is_empty() { Family::World } else { Family::Task });
    }
    reach.families.extend(asks_when(lir).then_some(Family::Moment));
    for (id, h, _) in &hs {
        for o in &h.ops {
            reach.params(lir, o.params.as_deref().unwrap_or(&[]));
            reach.lty(lir, &o.result);
        }
        for p in lir.answers(*id) {
            reach.params(lir, &p.config);
            reach.params(lir, &p.state);
            p.arms.iter().flatten().for_each(|a| src_reach.expr(g, &a.body));
            p.config.iter().chain(&p.state).filter_map(|s| s.default.as_ref()).for_each(|d| reach.expr(g, d));
        }
    }
    let needs = |r: &Reach, skip: Option<&Reach>| {
        let new = r.modules.iter().filter(|m| skip.is_none_or(|k| !k.modules.contains(m)));
        g.family_includes(r, skip) + &includes(g, new)
    };

    let mut h = String::new();
    let _ = writeln!(h, "#include \"rt/prelude.hpp\"\n{}\nnamespace program {{\n", needs(&reach, None));
    h.push_str("// Every rule's number, as an event of a trace names it.\nnamespace rule {\n");
    for (i, name) in g.names.rule_numbers.iter().enumerate() {
        let _ = writeln!(h, "inline constexpr int {name} = {i};");
    }
    let state = |(id, s): (StateId, &State)| {
        let field = format!("{}{} {};\n", origin(g, "state", &s.info), g.dty(&s.check), g.state_field(id));
        g.marked("state", &s.info, &field)
    };
    h.push_str("}  // namespace rule\n\n// Every state of the program at one moment.\nstruct World {\n");
    h.extend(g.world_states().map(state));
    if asks_when(lir) {
        h.push_str("// When it was in its trace.\nrt::Moment moment = {};\n");
    }
    h.push_str("friend std::strong_ordering operator<=>(const World&, const World&) = default;\nfriend bool operator==(const World&, const World&) = default;\nfriend rt::Text show(const World& value);\n};\n\n");
    let kernel: String = g.states(StateRole::Kernel).map(state).collect();
    if !kernel.is_empty() {
        let _ = writeln!(
            h,
            "// What waits, what falls due and what is under way: a part of each commit that no program sees.\nstruct Kernel {{\n{kernel}}};\n"
        );
    }
    if hs.iter().any(|(id, h, _)| (0..).zip(&h.ops).any(|(i, _)| g.op_ctx(*id, i))) {
        h.push_str("struct Machine;\n\n");
    }
    for (id, hd, names) in &hs {
        handler_decl(g, *id, hd, names, &mut h);
    }
    let base = match &lir.kernel {
        None => "Atomic",
        Some(k) if k.runs.is_empty() => "Waiting",
        Some(_) => "Tasks",
    };
    let _ = writeln!(
        h,
        "// The world and the handlers. A rule writes them through rt::Atomic, which can take its writes back.\nstruct Machine : rt::{base} {{"
    );
    if let Some(k) = lir.kernel.as_ref().filter(|k| !k.runs.is_empty()) {
        let _ = writeln!(h, "// What a journal has of a step.\nusing Entry = {};\n", g.type_name(k.entry));
    }
    h.push_str("// The initial world: every state at its initial value, every handler at its pretend.\nMachine();\n\nWorld world;\n");
    if !kernel.is_empty() {
        h.push_str("Kernel kernel;\n");
    }
    for (_, _, names) in &hs {
        let _ = writeln!(h, "std::unique_ptr<{}> {};", names.class, names.field);
    }
    if !hs.is_empty() {
        h.push_str(
            "\n// The handlers are as they were at the `end` of another run, but for those of the numbers `own`, whose pretends a\n\
            // `@given` names. False where something was told here too and says otherwise. `began`: as every run begins.\n\
            bool take_over(const Machine& end, const Machine& began, const std::vector<int>& own);\n",
        );
    }
    h.extend(lir.kernel.as_ref().map(|k| members(lir, k)));
    h.push_str("};\n\n}  // namespace program\n");

    let mut c = banner("the program's states, rules and handlers");
    let _ =
        writeln!(c, "#include \"program/machine.hpp\"\n\n{}\nnamespace program {{\n", needs(&src_reach, Some(&reach)));
    c.push_str("rt::Text show(const World& value) {\nrt::Text out = \"World(\";\n");
    for (i, (id, s)) in g.states(StateRole::Program).enumerate() {
        let sep = if i == 0 { "" } else { ", " };
        let _ = writeln!(
            c,
            "out += {} + rt::str(value.{});",
            string_literal(&format!("{sep}{}: ", s.info.qualified)),
            g.state_field(id)
        );
    }
    if g.states(StateRole::Program).next().is_none() {
        c.push_str("static_cast<void>(value);\n");
    }
    c.push_str("return out + \")\";\n}\n\n");
    for (id, hd, names) in &hs {
        handler_impl(g, *id, hd, names, &mut c);
    }
    // The initial world: each state's initial value, then each conformed to its declared type.
    let mut init = String::new();
    let mut fx = Fx::new(g, Some("ctx"), crate::emit::no_span());
    for (i, s) in lir.states.iter().enumerate() {
        fx.span = s.info.span;
        match &s.init {
            Some(e) => {
                let _ = writeln!(init, "{} = {};", g.member(StateId(i as u32)), fx.expr_typed(e));
            }
            None if matches!(s.ty, LTy::Map(..) | LTy::Set(_) | LTy::List(_) | LTy::Option(_)) => {}
            None => {
                let _ = writeln!(
                    init,
                    "rt::stop(\"E-TYPE-MISMATCH\", {});",
                    string_literal(&format!(
                        "state {} is not a collection or an Option and has no initial value",
                        s.info.qualified
                    ))
                );
            }
        }
    }
    for (i, s) in lir.states.iter().enumerate() {
        let field = g.member(StateId(i as u32));
        if let Some(cond) = fx.conform(&s.check, &field) {
            let _ = writeln!(
                init,
                "rt::claim({cond}, {});",
                string_literal(&format!("the initial value of {}", s.info.qualified))
            );
        }
    }
    let mut ctor = String::from("Machine::Machine() {\n");
    for (id, hd, names) in &hs {
        // Its own pretend, else the class that answers nothing.
        let own = lir.pretend_of(hd).and_then(|own| lir.answers(*id).iter().position(|p| std::ptr::eq(*p, own)));
        let class = own.map_or(&names.class, |i| &names.pretends[i].class);
        let _ = writeln!(ctor, "{} = std::make_unique<{class}>();", names.field);
    }
    if fx.ctx_used {
        ctor.push_str("Machine& ctx = *this;\n");
    }
    let _ = writeln!(c, "{ctor}{}}}\n", fx.resolve(&init));
    if !hs.is_empty() {
        let one = |(id, _, HandlerNames { field, .. }): &(HandlerId, &Handler, &HandlerNames)| {
            format!("(rt::among(own, {}) || rt::takes({field}, end.{field}, began.{field}))", id.0)
        };
        let all = hs.iter().map(one).collect::<Vec<_>>().join(" && ");
        let _ = writeln!(
            c,
            "bool Machine::take_over(const Machine& end, const Machine& began, const std::vector<int>& own) {{\nreturn {all};\n}}\n"
        );
    }
    c.push_str("}  // namespace program\n");
    vec![
        Unit::header("program/machine.hpp", &banner("the program's states, rules and handlers"), &h),
        Unit { path: "src/program/machine.cpp".into(), text: c },
    ]
}

/// A foreign declaration of the program.
struct Foreign<'a> {
    body: &'a Extern,
    params: &'a [Param],
    result: &'a LTy,
    info: &'a Info,
}

/// Every foreign declaration, once per symbol and parameters.
fn externs<'a>(g: &Gen<'a>) -> Vec<Foreign<'a>> {
    let fns = g.lir.fns.iter().map(|d| (&d.body, d.params.as_slice(), &d.result, &d.info));
    let rules = g.lir.rules.iter().map(|d| (&d.body, d.params.as_slice(), &d.result, &d.info));
    let mut out: Vec<Foreign<'a>> = Vec::new();
    for (body, params, result, info) in fns.chain(rules) {
        let Body::Extern(body) = body else { continue };
        let same = |o: &Foreign<'_>| {
            g.foreign_name(o.body) == g.foreign_name(body)
                && o.params.iter().map(|p| &p.ty).eq(params.iter().map(|p| &p.ty))
        };
        match out.iter().find(|o| same(o)) {
            Some(o) if o.result != result => {
                let what = format!("`{}` declared a second time with another result", body.symbol);
                g.unsupported(info.span, what);
            }
            Some(_) => {}
            None => out.push(Foreign { body, params, result, info }),
        }
    }
    out
}

/// Whether the program declares a foreign symbol.
pub fn has_foreign(g: &Gen<'_>) -> bool {
    !g.names.foreign.symbols.is_empty()
}

/// `include/program/foreign.hpp`, and its two bodies: blocked for tests, and bound to the libraries'
/// runtimes for an app (`real`).
pub fn foreign(g: &Gen<'_>, real: bool) -> Vec<Unit> {
    let lir = g.lir;
    let all = externs(g);
    if all.is_empty() {
        return Vec::new();
    }
    let mut libraries: Vec<&str> = Vec::new();
    let mut reach = Reach::default();
    for f in &all {
        reach.params(lir, f.params);
        reach.lty(lir, f.result);
        if !libraries.contains(&f.body.library.as_str()) {
            libraries.push(&f.body.library);
        }
    }
    let mut h = String::from("#include \"rt/prelude.hpp\"\n");
    h.push_str(&g.family_includes(&reach, None));
    h.push_str(&includes(g, &reach.modules));
    h.push_str("\n// What `foreign <lang> \"<library>#<symbol>\"` calls. The test build links bodies that block the check;\n// an app links the libraries' runtimes.\n");
    let mut blocked = banner("the program's foreign declarations");
    blocked.push_str("// No library is linked here: a check that reaches a foreign body is blocked.\n#include \"program/foreign.hpp\"\n\n");
    let mut bound = banner("the program's foreign declarations");
    bound.push_str("// Each foreign declaration, bound to its library's runtime.\n#include \"program/foreign.hpp\"\n\n#include \"program/data.hpp\"\n");
    for library in &libraries {
        let _ = writeln!(bound, "#include \"lib/{library}/foreign.hpp\"");
    }
    bound.push('\n');
    for library in libraries {
        let ns = g.foreign_ns(library);
        for text in [&mut h, &mut blocked, &mut bound] {
            let _ = writeln!(text, "namespace {ns} {{");
        }
        for f in all.iter().filter(|f| f.body.library == library) {
            let x = f.body;
            let hash = if x.library.is_empty() { "" } else { "#" };
            let written = format!("foreign {} \"{}{hash}{}\"", x.lang, x.library, x.symbol);
            let head = format!("{} {}", op_result(g, f.result), g.foreign_symbol(x));
            let named = format!("{head}({})", declared_params(g, f.params));
            let types: Vec<String> = f.params.iter().map(|p| g.param_ty(&p.ty)).collect();
            let from = format!("// {} ({}) = {written}", f.info.qualified, g.location(f.info));
            let _ = writeln!(h, "{from}\n{named};");
            let _ = writeln!(
                blocked,
                "{head}({}) {{\nrt::foreign({}, {});\n}}",
                types.join(", "),
                string_literal(&f.info.qualified),
                string_literal(&written)
            );
            let args = different(f.params.iter().map(|p| p.name.as_str())).join(", ");
            let give = if *f.result == LTy::Unit { "" } else { "return " };
            let call = format!("lib::{}::{}({args})", ident(library), g.foreign_symbol(x));
            let _ = writeln!(bound, "{named} {{\n{give}{call};\n}}");
        }
        for text in [&mut h, &mut blocked, &mut bound] {
            let _ = writeln!(text, "}}  // namespace {ns}\n");
        }
    }
    let mut out = vec![
        Unit::header("program/foreign.hpp", &banner("the program's foreign declarations"), &h),
        Unit { path: "src/program/foreign_blocked.cpp".into(), text: blocked },
    ];
    if real {
        out.push(Unit { path: "src/program/foreign_real.cpp".into(), text: bound });
    }
    out
}
