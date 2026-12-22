//! One module's file: its types, claims, constants, fns, rules, tests and laws, each with its origin.

use crate::code::Fx;
use crate::cx::{Cx, Mode, doc};
use crate::names::{bare, ident, is_literal};
use spec_lang_emit::model::shown;
use spec_lang_emit::names::snake;
use spec_lang_ir::{ConstId, FnId, ModuleId, RuleId, TypeId};
use spec_lang_lir::facts::{Callee, Commit};
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::{Body, ClaimId, DTy, Field, Info, LTy, Law, Param, Test, TypeDef, Variant, walk};
use std::collections::BTreeSet;

/// Whether constructing needs a checked constructor: a field with a default or a check that can fail.
pub fn needs_new(cx: &Cx<'_>, fields: &[Field]) -> bool {
    fields.iter().any(|f| f.default.is_some() || !cx.trivial(&f.check))
}

pub fn new_m(cx: &Cx<'_>, fields: &[Field]) -> bool {
    fields.iter().any(|f| cx.dty_m(&f.check) || f.default.as_ref().is_some_and(|d| cx.expr_m(d)))
}

/// The constructor of a variant: `new_circle`.
pub fn ctor_name(variant: &str) -> String {
    format!("new_{}", snake(bare(variant)))
}

/// Why the declaration is there, what it is and where it is written.
fn heading(cx: &Cx<'_>, info: &Info, what: &str) -> String {
    let why = info.why.as_ref().map_or_else(String::new, |w| format!("{w}\n\n"));
    doc(&format!("{why}{what} `{}`, `{}`.", info.qualified, cx.origin(info)))
}

/// Every local name a body may declare or read, as Rust names.
fn locals(params: &[Param], exprs: &[&Expr]) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = params.iter().map(|p| ident(&p.name)).collect();
    for e in exprs {
        walk::exprs(e, &mut |x| match &x.kind {
            ExprKind::Local(n) => {
                out.insert(ident(n));
            }
            ExprKind::Lambda(l) => out.extend(l.params.iter().map(|(n, _)| ident(n))),
            _ => {}
        });
    }
    out
}

fn sig(cx: &Cx<'_>, params: &[Param], module: Option<ModuleId>) -> Vec<String> {
    params
        .iter()
        .map(|p| {
            let t = cx.ty(&p.ty, module);
            if p.default.is_some() {
                format!("{}: Option<{t}>", ident(&p.name))
            } else {
                format!("{}: {t}", ident(&p.name))
            }
        })
        .collect()
}

/// `let n = n.unwrap_or_default();` for a default that is the type's zero, else the default evaluated when absent.
fn default_line(fx: &mut Fx<'_, '_>, n: &str, d: &Expr) -> String {
    let zero = match &d.kind {
        ExprKind::Bool(false) | ExprKind::Int(0) | ExprKind::None => true,
        ExprKind::Text(t) => t.is_empty(),
        ExprKind::List(xs) | ExprKind::SetOf(xs) => xs.is_empty(),
        ExprKind::MapOf(xs) => xs.is_empty(),
        _ => false,
    };
    if zero {
        return format!("let {n} = {n}.unwrap_or_default();");
    }
    let v = fx.value(d);
    format!("let {n} = match {n} {{ Some(v) => v, None => {} }};", v.seal())
}

/// The guard of a function that can reach itself: a recursion without an end stops.
const NESTED: &str = "let _nested = rt::budget::nested()?;";

/// Defaults filled in order (earlier parameters in scope), then every parameter checked.
fn prologue(fx: &mut Fx<'_, '_>, params: &[Param], body: &Body, decl: &str) -> Vec<String> {
    let mut out = Vec::new();
    let written = match body {
        Body::Expr(e) | Body::Machine(e) => walk::locals(e).written,
        Body::Extern(_) | Body::Template => BTreeSet::new(),
    };
    for p in params {
        let n = ident(&p.name);
        if let Some(d) = &p.default {
            out.push(default_line(fx, &n, d));
        }
        if written.contains(&p.name) {
            out.push(format!("let mut {n} = {n};"));
        }
    }
    for p in params {
        if let Some(line) = fx.check(&p.check, &ident(&p.name), &format!("argument `{}` of {decl}", p.name)) {
            out.push(line);
        }
    }
    out
}

/// The body, then the result checked.
fn body(
    fx: &mut Fx<'_, '_>,
    info: &Info,
    params: &[Param],
    body: &Body,
    result: &LTy,
    check: Option<&DTy>,
) -> Vec<String> {
    let mut out = Vec::new();
    let e = match body {
        Body::Extern(x) => {
            let sep = if x.library.is_empty() { "" } else { "#" };
            let written = format!("foreign {} \"{}{sep}{}\"", x.lang, x.library, x.symbol);
            if fx.cx.mode == Mode::App {
                let names: Vec<String> = params.iter().map(|p| ident(&p.name)).collect();
                let given = crate::app::extern_call(fx, x, result, &names);
                out.push(given.call);
                match check.and_then(|d| fx.check(d, "result", &format!("the result of {}", info.qualified))) {
                    Some(held) => out.extend([format!("let result = {}?;", given.value), held, "Ok(result)".into()]),
                    None => out.push(given.value),
                }
            } else {
                out.push(format!("Err(rt::foreign({:?}, {written:?}))", info.qualified));
            }
            return out;
        }
        // The `fn`s of a generic declaration are its instances.
        Body::Template => return out,
        Body::Expr(e) | Body::Machine(e) => e,
    };
    let checked = check.filter(|d| !fx.cx.trivial(d));
    match (checked, &e.kind) {
        (Some(d), _) => {
            let v = match &e.kind {
                ExprKind::Block(b) => fx.block_value(b),
                _ => fx.value(e),
            };
            out.extend(v.pre.iter().cloned());
            out.push(format!("let result: {} = {};", fx.ty(result), v.text));
            if let Some(line) = fx.check(d, "result", &format!("the result of {}", info.qualified)) {
                out.push(line);
            }
            out.push("Ok(result)".into());
        }
        (None, ExprKind::Block(b)) => out.extend(fx.fn_body(b, result)),
        (None, _) => {
            let v = fx.value(e);
            out.extend(v.pre.iter().cloned());
            out.push(crate::code::ok(&v.text));
        }
    }
    out
}

fn fx_for<'c, 'a>(cx: &'c mut Cx<'a>, module: ModuleId, has_m: bool, params: &[Param], exprs: &[&Expr]) -> Fx<'c, 'a> {
    let mut fx = Fx::new(cx, Some(module), has_m);
    fx.locals = locals(params, exprs);
    fx
}

/// What every value of the program can do.
pub const VALUE: &str = "#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]";

fn type_items(cx: &mut Cx<'_>, module: ModuleId) -> Vec<String> {
    let lir = cx.lir;
    let mut out = Vec::new();
    for (i, decl) in lir.types.iter().enumerate() {
        if decl.builtin || decl.info.module != module {
            continue;
        }
        let id = TypeId(i as u32);
        let items = match &decl.def {
            TypeDef::Alias { of } => {
                let checked = doc(&format!("Checked against `{}` wherever a value of it is given.", shown(lir, of)));
                let of = cx.ty(&cx.lty(of), Some(module));
                vec![format!("{}{checked}pub type {} = {of};", heading(cx, &decl.info, "Type"), cx.names.ty(id))]
            }
            TypeDef::Template => Vec::new(),
            TypeDef::RuleSet { rules } => {
                let names: Vec<String> = rules.iter().map(|r| format!("`{}`", lir.rule(*r).info.qualified)).collect();
                vec![format!(
                    "{}/// The calls of {}: a value of it is a `crate::machine::Event` of one of them.\npub type {} = crate::machine::Event;",
                    heading(cx, &decl.info, "Rule set"),
                    names.join(", "),
                    cx.names.ty(id)
                )]
            }
            TypeDef::Record { fields } => record(cx, module, id, fields),
            TypeDef::Sum { variants } => sum(cx, module, id, variants),
        };
        out.push(cx.marked("type", &decl.info, &items.join("\n\n")));
    }
    out
}

/// A field as it is declared, without `pub`: its name and type, behind a pointer where the type holds itself.
fn field_decl(cx: &Cx<'_>, module: ModuleId, id: TypeId, tag: Option<u32>, index: usize, f: &Field) -> String {
    let t = cx.ty(&f.ty, Some(module));
    let t = if cx.is_boxed(id, tag, index as u32) { format!("Box<{t}>") } else { t };
    format!("{}: {t},", ident(&f.name))
}

fn record(cx: &mut Cx<'_>, module: ModuleId, id: TypeId, fields: &[Field]) -> Vec<String> {
    let info = &cx.lir.ty(id).info;
    let name = cx.names.ty(id).to_string();
    let decls = fields.iter().enumerate().map(|(i, f)| format!("pub {}", field_decl(cx, module, id, None, i, f)));
    let decls: Vec<String> = decls.collect();
    let shows: Vec<String> = fields.iter().map(|f| format!("({:?}, self.{}.show())", f.name, ident(&f.name))).collect();
    let mut out = vec![
        format!("{}{VALUE}\npub struct {name} {{ {} }}", heading(cx, info, "Record"), decls.join(" ")),
        format!(
            "impl Show for {name} {{ fn show(&self) -> String {{ rt::show::record({:?}, &[{}]) }} }}",
            info.name,
            shows.join(", ")
        ),
    ];
    if needs_new(cx, fields) {
        let new = constructor(cx, module, id, None, "new", &name, fields);
        out.push(format!("impl {name} {{ {new} }}"));
    }
    out
}

fn sum(cx: &mut Cx<'_>, module: ModuleId, id: TypeId, variants: &[Variant]) -> Vec<String> {
    let info = &cx.lir.ty(id).info;
    let name = cx.names.ty(id).to_string();
    let (mut decls, mut shows, mut news) = (Vec::new(), Vec::new(), Vec::new());
    for (tag, v) in (0..).zip(variants) {
        let vn = cx.names.variant(id, tag).to_string();
        if v.fields.is_empty() {
            decls.push(format!("{vn},"));
            shows.push(format!("{name}::{vn} => {:?}.to_string(),", v.name));
            continue;
        }
        let fields = v.fields.iter().enumerate().map(|(i, f)| field_decl(cx, module, id, Some(tag), i, f));
        decls.push(format!("{vn} {{ {} }},", fields.collect::<Vec<_>>().join(" ")));
        let names: Vec<String> = v.fields.iter().map(|f| ident(&f.name)).collect();
        let shown: Vec<String> =
            v.fields.iter().zip(&names).map(|(f, n)| format!("({:?}, {n}.show())", f.name)).collect();
        shows.push(format!(
            "{name}::{vn} {{ {} }} => rt::show::record({:?}, &[{}]),",
            names.join(", "),
            v.name,
            shown.join(", ")
        ));
        if needs_new(cx, &v.fields) {
            let path = format!("{name}::{vn}");
            news.push(constructor(cx, module, id, Some(tag), &ctor_name(&vn), &path, &v.fields));
        }
    }
    let mut out = vec![
        format!("{}{VALUE}\npub enum {name} {{ {} }}", heading(cx, info, "Sum"), decls.join(" ")),
        format!("impl Show for {name} {{ fn show(&self) -> String {{ match self {{ {} }} }} }}", shows.join(" ")),
    ];
    if !news.is_empty() {
        out.push(format!("impl {name} {{ {} }}", news.join("\n\n")));
    }
    out
}

/// A checked constructor: given fields in order, a left-out one (`None`) takes its default; each checked.
fn constructor(
    cx: &mut Cx<'_>,
    module: ModuleId,
    id: TypeId,
    variant: Option<u32>,
    fname: &str,
    path: &str,
    fields: &[Field],
) -> String {
    let m = new_m(cx, fields);
    let mut params: Vec<String> = fields
        .iter()
        .map(|f| {
            let t = cx.ty(&f.ty, Some(module));
            if f.default.is_some() {
                format!("{}: Option<{t}>", ident(&f.name))
            } else {
                format!("{}: {t}", ident(&f.name))
            }
        })
        .collect();
    if m {
        params.insert(0, "m: &mut Machine".into());
    }
    let mut fx = Fx::new(cx, Some(module), m);
    let mut lines = Vec::new();
    for f in fields {
        let n = ident(&f.name);
        if let Some(d) = &f.default {
            lines.push(default_line(&mut fx, &n, d));
        }
        if let Some(line) = fx.check(&f.check, &n, &format!("field `{}`", f.name)) {
            lines.push(line);
        }
    }
    let inits: Vec<String> = fields
        .iter()
        .enumerate()
        .map(|(fi, f)| {
            let n = ident(&f.name);
            if fx.cx.is_boxed(id, variant, fi as u32) { format!("{n}: Box::new({n})") } else { n }
        })
        .collect();
    format!(
        "/// Builds one, checking every field in order; a field left out (`None`) takes its default.\npub fn {fname}({}) -> R<Self> {{ {} Ok({path} {{ {} }}) }}",
        params.join(", "),
        lines.join(" "),
        inits.join(", ")
    )
}

/// What makes a rule's body one atomic step, in words and in Rust.
fn step(commit: Commit, body: &str) -> (&'static str, String) {
    match commit {
        Commit::ReadOnly => ("It writes nothing.", body.to_string()),
        Commit::NoUndo => ("One atomic step: nothing can end it after its first write.", body.to_string()),
        Commit::Undo => (
            "One atomic step: on a refusal or any halt the world goes back to what it was before the call.",
            format!("rt::undo::atomic(m, |{}| {{ {body} }})", crate::code::declared("m", body)),
        ),
    }
}

/// What a claim, a constant or a function is given before its own parameters.
fn with_machine(needs: bool, mut params: Vec<String>) -> Vec<String> {
    if needs {
        params.insert(0, "m: &mut Machine".into());
    }
    params
}

fn function(head: &str, name: &str, params: &[String], ret: &str, body: &str) -> String {
    format!("{head}pub fn {name}({}) -> R<{ret}> {{ {body} }}", crate::code::params(params, body))
}

fn claim_item(cx: &mut Cx<'_>, module: ModuleId, id: ClaimId) -> String {
    let c = cx.lir.claim(id);
    let m = cx.claim_m(id);
    let params = with_machine(m, vec![format!("self_: {}", cx.ty(&c.self_ty, Some(module)))]);
    let v = fx_for(cx, module, m, &[], &[&c.body]).value(&c.body);
    let body = format!("{} {}", v.pre.join(" "), crate::code::ok(&v.text));
    function(&doc(&format!("The claim `{}`.", c.text)), cx.names.claim(id), &params, "bool", &body)
}

fn const_item(cx: &mut Cx<'_>, module: ModuleId, id: ConstId) -> String {
    let c = cx.lir.constant(id);
    let (head, name) = (heading(cx, &c.info, "Constant"), cx.names.constant(id).to_string());
    if is_literal(cx.lir, id) {
        let (t, v) = match &c.value.kind {
            ExprKind::Text(s) => ("&str", format!("{s:?}")),
            ExprKind::Int(n) => ("Int", crate::expr::int_lit(*n).text),
            ExprKind::Bool(b) => ("bool", b.to_string()),
            _ => ("bool", "false".into()),
        };
        return format!("{head}pub const {name}: {t} = {v};");
    }
    let m = cx.const_m(id);
    let ret = cx.ty(&c.ty, Some(module));
    let v = fx_for(cx, module, m, &[], &[&c.value]).value(&c.value);
    let body = format!("{} {}", v.pre.join(" "), crate::code::ok(&v.text));
    function(&head, &name, &with_machine(m, Vec::new()), &ret, &body)
}

/// The expressions of a declaration: its parameters' defaults, `more`, its body.
fn expressions<'e>(params: &'e [Param], more: impl Iterator<Item = &'e Expr>, body: &'e Body) -> Vec<&'e Expr> {
    params.iter().filter_map(|p| p.default.as_ref()).chain(more).chain(body.expr()).collect()
}

fn fn_item(cx: &mut Cx<'_>, module: ModuleId, id: FnId) -> String {
    let f = cx.lir.func(id);
    let m = cx.fn_m(id);
    let exprs = expressions(&f.params, std::iter::empty(), &f.body);
    let head = heading(cx, &f.info, "Fn");
    let params = with_machine(m, sig(cx, &f.params, Some(module)));
    let ret = cx.ty(&f.result, Some(module));
    let nested = cx.facts.is_recursive(Callee::Fn(id)).then(|| NESTED.to_string());
    let mut fx = fx_for(cx, module, m, &f.params, &exprs);
    let mut lines = Vec::from_iter(nested);
    lines.extend(prologue(&mut fx, &f.params, &f.body, &f.info.qualified));
    lines.extend(body(&mut fx, &f.info, &f.params, &f.body, &f.result, f.result_check.as_ref()));
    function(&head, &ident(&f.info.name), &params, &ret, &lines.join(" "))
}

fn rule_item(cx: &mut Cx<'_>, module: ModuleId, id: RuleId) -> String {
    let r = cx.lir.rule(id);
    let exprs = expressions(&r.params, r.guards.iter().map(|g| &g.cond), &r.body);
    let head = heading(cx, &r.info, "Rule");
    let commit = cx.facts.commit(id);
    let params = with_machine(true, sig(cx, &r.params, Some(module)));
    let ret = cx.ty(&r.result, Some(module));
    let nested = cx.facts.is_recursive(Callee::Rule(id)).then(|| NESTED.to_string());
    let mut fx = fx_for(cx, module, true, &r.params, &exprs);
    let mut lines = Vec::from_iter(nested);
    lines.extend(prologue(&mut fx, &r.params, &r.body, &r.info.qualified));
    for g in &r.guards {
        let c = fx.value(&g.cond);
        if !c.fail && c.pre.is_empty() {
            lines.push(format!("if !{} {{ return Err(rt::fail({:?}, Vec::new())); }}", c.operand(), g.error.name));
        } else {
            lines.push(format!("rt::guard({}, {:?})?;", crate::code::caught(&c), g.error.name));
        }
    }
    lines.extend(body(&mut fx, &r.info, &r.params, &r.body, &r.result, r.result_check.as_ref()));
    let (says, text) = step(commit, &lines.join(" "));
    function(&format!("{head}///\n/// {says}\n"), &ident(&r.info.name), &params, &ret, &text)
}

fn test_item(cx: &mut Cx<'_>, module: ModuleId, t: &Test) -> String {
    let steps = Body::Expr(Expr::new(ExprKind::Block(t.body.clone()), t.result.clone(), t.body.span));
    let exprs = expressions(&t.params, std::iter::empty(), &steps);
    let head = heading(cx, &t.info, "Test");
    let params = with_machine(true, sig(cx, &t.params, Some(module)));
    let ret = cx.ty(&t.result, Some(module));
    let mut fx = fx_for(cx, module, true, &t.params, &exprs);
    let mut lines = prologue(&mut fx, &t.params, &steps, &t.info.qualified);
    lines.extend(t.params.iter().map(|p| format!("rt::digest::value({:?}, &{});", p.name, ident(&p.name))));
    lines.extend(body(&mut fx, &t.info, &t.params, &steps, &t.result, t.result_check.as_ref()));
    function(&head, &ident(&t.info.name), &params, &ret, &lines.join(" "))
}

fn law_item(cx: &mut Cx<'_>, module: ModuleId, l: &Law) -> String {
    let head = heading(cx, &l.info, "Law");
    let params = with_machine(true, sig(cx, &l.params, Some(module)));
    let v = fx_for(cx, module, true, &l.params, &[&l.body]).value(&l.body);
    let body = format!("{} {}", v.pre.join(" "), crate::code::ok(&v.text));
    function(&head, &ident(&l.info.name), &params, "bool", &body)
}

/// Every declaration of a module, in the LIR's order, each marked as the lines printed for it.
pub fn module_file(cx: &mut Cx<'_>, module: ModuleId) -> String {
    let lir = cx.lir;
    let here = |info: &Info| info.module == module;
    let mut out = type_items(cx, module);
    for i in (0..lir.claims.len()).filter(|i| lir.claims[*i].module == module) {
        out.push(claim_item(cx, module, ClaimId(i as u32)));
    }
    for (i, c) in (0..).zip(&lir.consts).filter(|(_, c)| here(&c.info)) {
        let item = const_item(cx, module, ConstId(i));
        out.push(cx.marked("const", &c.info, &item));
    }
    for (i, f) in (0..).zip(&lir.fns).filter(|(_, f)| here(&f.info)) {
        let item = fn_item(cx, module, FnId(i));
        out.push(cx.marked("fn", &f.info, &item));
    }
    for (i, r) in (0..).zip(&lir.rules).filter(|(_, r)| here(&r.info)) {
        let item = rule_item(cx, module, RuleId(i));
        out.push(cx.marked("rule", &r.info, &item));
    }
    for t in lir.tests.iter().filter(|t| here(&t.info)) {
        let item = test_item(cx, module, t);
        out.push(cx.marked("test", &t.info, &item));
    }
    for l in lir.laws.iter().filter(|l| here(&l.info)) {
        let item = law_item(cx, module, l);
        out.push(cx.marked("law", &l.info, &item));
    }
    out.join("\n\n")
}
