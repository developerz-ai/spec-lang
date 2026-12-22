//! `program::World` (every state), the handlers' interfaces with their
//! pretends, and `program::Machine`: the world and the handlers, written
//! through `rt::Atomic`, which takes both back on a failure.

use crate::decls::{ModuleDecls, Unit, banner};
use crate::emit::{Declared, Fx, Gen, Ret};
use crate::names::{HandlerNames, different, ident, path, string_literal};
use crate::reach::Reach;
use spec_lang_ir::StateId;
use spec_lang_lir::{Body, Extern, Handler, Info, LTy, Param};
use std::fmt::Write;

/// The handlers a program can call, those with operations, and their names.
pub fn handlers<'g>(g: &'g Gen<'_>) -> Vec<(&'g Handler, &'g HandlerNames)> {
    g.lir.handlers.iter().zip(&g.names.handlers).filter(|(h, _)| !h.ops.is_empty()).collect()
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

fn handler_decl(g: &Gen<'_>, h: &Handler, names: &HandlerNames, out: &mut String) {
    let HandlerNames { class, pretend, ops, state, .. } = names;
    let _ = writeln!(
        out,
        "// handler {}.{}: what a rule may ask of the world outside. A library's runtime performs it in an app;",
        h.library, h.name
    );
    let _ = writeln!(
        out,
        "// in tests its pretend does. Until one is installed every operation stops E-UNSUPPORTED.\nclass {class} {{\npublic:\nvirtual ~{class}() = default;"
    );
    let signature = |o: &spec_lang_lir::HandlerOp, name: &str| {
        format!("{} {name}({})", op_result(g, &o.result), declared_params(g, o.params.as_deref().unwrap_or(&[])))
    };
    for (o, name) in h.ops.iter().zip(ops) {
        let _ = writeln!(out, "virtual {};", signature(o, name));
    }
    let _ = writeln!(
        out,
        "// A copy of the handler as it is now: what a refused rule goes back to.\nvirtual std::unique_ptr<{class}> clone() const;\n}};\n"
    );
    let Some(p) = g.lir.pretend_of(h) else { return };
    let _ = writeln!(
        out,
        "// pretend {}: what tests run for `{}`.\nclass {pretend} final : public {class} {{\npublic:",
        p.name, h.name
    );
    for ((o, name), _) in h.ops.iter().zip(ops).zip(&p.arms).filter(|(_, arm)| arm.is_some()) {
        let _ = writeln!(out, "{} override;", signature(o, name));
    }
    let _ = writeln!(out, "std::unique_ptr<{class}> clone() const override;\n\nprivate:");
    for (s, name) in p.state.iter().zip(state) {
        let _ = write!(out, "{} {name}", g.dty(&s.check));
        if let Some(d) = &s.default {
            let mut fx = Fx::new(g, None, d.span);
            let value = fx.expr_typed(d);
            let _ = write!(out, " = {}", fx.resolve(&value));
        }
        out.push_str(";\n");
    }
    out.push_str("};\n\n");
}

fn handler_impl(g: &Gen<'_>, h: &Handler, names: &HandlerNames, out: &mut String) {
    let HandlerNames { class, pretend, ops, state, .. } = names;
    for (o, name) in h.ops.iter().zip(ops) {
        let ps = o.params.as_deref().unwrap_or(&[]);
        let unnamed: Vec<String> = ps.iter().map(|p| g.param_ty(&p.ty)).collect();
        let what =
            string_literal(&format!("`{}.{}`: no runtime of library `{}` is installed", h.name, o.name, h.library));
        let _ = writeln!(
            out,
            "{} {class}::{name}({}) {{\nrt::stop(\"E-UNSUPPORTED\", {what});\n}}\n",
            op_result(g, &o.result),
            unnamed.join(", ")
        );
    }
    let _ = writeln!(
        out,
        "std::unique_ptr<{class}> {class}::clone() const {{\nreturn std::make_unique<{class}>(*this);\n}}\n"
    );
    let Some(p) = g.lir.pretend_of(h) else { return };
    for ((o, name), arm) in h.ops.iter().zip(ops).zip(&p.arms) {
        let Some(arm) = arm else { continue };
        let ps = o.params.as_deref().unwrap_or(&[]);
        let mut fx = Fx::new(g, None, arm.body.span);
        // The pretend's state is the object's: an arm reads and changes its members.
        p.state.iter().zip(state).for_each(|(s, member)| fx.bind(&s.name, member));
        let mut params = Vec::new();
        let mut body = String::new();
        for (param, (source, _)) in ps.iter().zip(&arm.params) {
            let Declared { mark, name } = fx.declare(source);
            params.push(format!("{mark}{} {name}", g.param_ty(&param.ty)));
        }
        for (param, (source, _)) in ps.iter().zip(&arm.params) {
            let cpp = fx.local(source);
            if let Some(c) = fx.conform(&param.check, &cpp) {
                let what = string_literal(&format!("argument `{}` of `{}.{}`", param.name, h.name, o.name));
                let _ = writeln!(body, "rt::claim({c}, {what});");
            }
        }
        let ret = if o.result == LTy::Unit { Ret::Void } else { Ret::Value };
        fx.tail(&arm.body, &mut body, ret);
        let head = format!("{} {pretend}::{name}({})", op_result(g, &o.result), params.join(", "));
        let _ = writeln!(out, "{}", fx.resolve(&format!("{head} {{\n{body}}}\n")));
    }
    let _ = writeln!(
        out,
        "std::unique_ptr<{class}> {pretend}::clone() const {{\nreturn std::make_unique<{pretend}>(*this);\n}}\n"
    );
}

/// `include/program/machine.hpp` and `src/program/machine.cpp`.
pub fn machine(g: &Gen<'_>) -> Vec<Unit> {
    let lir = g.lir;
    let hs = handlers(g);
    let mut reach = Reach::default();
    let mut src_reach = Reach::default();
    for s in &lir.states {
        reach.dty(lir, &s.check);
        s.init.iter().for_each(|e| src_reach.expr(lir, e));
    }
    for (h, _) in &hs {
        for o in &h.ops {
            reach.params(lir, o.params.as_deref().unwrap_or(&[]));
            reach.lty(lir, &o.result);
        }
        if let Some(p) = lir.pretend_of(h) {
            reach.params(lir, &p.state);
            p.arms.iter().flatten().for_each(|a| src_reach.expr(lir, &a.body));
            p.state.iter().filter_map(|s| s.default.as_ref()).for_each(|d| reach.expr(lir, d));
        }
    }
    let includes = |r: &Reach, skip: Option<&Reach>| {
        let mut s = g.family_includes(r, skip);
        for m in &r.modules {
            if !ModuleDecls::of(g, *m).is_empty() && skip.is_none_or(|k| !k.modules.contains(m)) {
                let _ = writeln!(s, "#include \"{}.hpp\"", path(&lir.modules[m.index()].name));
            }
        }
        s
    };

    let mut h = banner("the program's states, rules and handlers");
    let _ =
        writeln!(h, "#pragma once\n\n#include \"rt/prelude.hpp\"\n{}\nnamespace program {{\n", includes(&reach, None));
    h.push_str("// Every rule's number, as an event of a trace names it.\nnamespace rule {\n");
    for (i, name) in g.names.rule_numbers.iter().enumerate() {
        let _ = writeln!(h, "inline constexpr int {name} = {i};");
    }
    h.push_str("}  // namespace rule\n\n// Every state of the program at one moment.\nstruct World {\n");
    for (i, s) in lir.states.iter().enumerate() {
        let from = format!("// state {} ({})", s.info.qualified, g.location(&s.info));
        let field = format!("{from}\n{} {};\n", g.dty(&s.check), g.state_field(StateId(i as u32)));
        h.push_str(&g.marked("state", &s.info, &field));
    }
    h.push_str("friend std::strong_ordering operator<=>(const World&, const World&) = default;\nfriend bool operator==(const World&, const World&) = default;\nfriend rt::Text show(const World& value);\n};\n\n");
    for (hd, names) in &hs {
        handler_decl(g, hd, names, &mut h);
    }
    h.push_str("// The world and the handlers. A rule writes them through rt::Atomic, which can take its writes back.\nstruct Machine : rt::Atomic {\n// The initial world: every state at its initial value, every handler at its pretend.\nMachine();\n\nWorld world;\n");
    for (_, names) in &hs {
        let _ = writeln!(h, "std::unique_ptr<{}> {};", names.class, names.field);
    }
    h.push_str("};\n\n}  // namespace program\n");

    let mut c = banner("the program's states, rules and handlers");
    let _ = writeln!(
        c,
        "#include \"program/machine.hpp\"\n\n{}\nnamespace program {{\n",
        includes(&src_reach, Some(&reach))
    );
    c.push_str("rt::Text show(const World& value) {\nrt::Text out = \"World(\";\n");
    for (i, s) in lir.states.iter().enumerate() {
        let sep = if i == 0 { "" } else { ", " };
        let _ = writeln!(
            c,
            "out += {} + rt::str(value.{});",
            string_literal(&format!("{sep}{}: ", s.info.qualified)),
            g.state_field(StateId(i as u32))
        );
    }
    if lir.states.is_empty() {
        c.push_str("static_cast<void>(value);\n");
    }
    c.push_str("return out + \")\";\n}\n\n");
    for (hd, names) in &hs {
        handler_impl(g, hd, names, &mut c);
    }
    // The initial world: each state's initial value, then each conformed to its declared type.
    let mut init = String::new();
    let mut fx = Fx::new(g, Some("ctx"), crate::emit::no_span());
    for (i, s) in lir.states.iter().enumerate() {
        fx.span = s.info.span;
        let field = g.state_field(StateId(i as u32));
        match &s.init {
            Some(e) => {
                let _ = writeln!(init, "world.{field} = {};", fx.expr_typed(e));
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
        let field = format!("world.{}", g.state_field(StateId(i as u32)));
        if let Some(cond) = fx.conform(&s.check, &field) {
            let _ = writeln!(
                init,
                "rt::claim({cond}, {});",
                string_literal(&format!("the initial value of {}", s.info.qualified))
            );
        }
    }
    let mut ctor = String::from("Machine::Machine() {\n");
    for (hd, names) in &hs {
        let class = if hd.pretend.is_some() { &names.pretend } else { &names.class };
        let _ = writeln!(ctor, "{} = std::make_unique<{class}>();", names.field);
    }
    if fx.ctx_used {
        ctor.push_str("Machine& ctx = *this;\n");
    }
    let _ = writeln!(c, "{ctor}{}}}\n\n}}  // namespace program", fx.resolve(&init));
    vec![
        Unit { path: "include/program/machine.hpp".into(), text: h },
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
    !g.names.foreign.is_empty()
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
    let mut h = banner("the program's foreign declarations");
    h.push_str("#pragma once\n\n#include \"rt/prelude.hpp\"\n");
    h.push_str(&g.family_includes(&reach, None));
    for m in &reach.modules {
        if !ModuleDecls::of(g, *m).is_empty() {
            let _ = writeln!(h, "#include \"{}.hpp\"", path(&lir.modules[m.index()].name));
        }
    }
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
        let ns = Gen::foreign_ns(library);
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
        Unit { path: "include/program/foreign.hpp".into(), text: h },
        Unit { path: "src/program/foreign_blocked.cpp".into(), text: blocked },
    ];
    if real {
        out.push(Unit { path: "src/program/foreign_real.cpp".into(), text: bound });
    }
    out
}
