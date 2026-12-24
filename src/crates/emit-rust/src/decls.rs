//! One module's file: its types, claims, constants, fns, rules, tests and laws, each with its origin.

use crate::code::{As, Fx, of_word, word};
use crate::cx::{Cx, Mode, doc};
use crate::kernel::Caller;
use crate::names::{self, bare, ident, is_literal, member, of_core};
use spec_lang_emit::model::shown;
use spec_lang_emit::names::snake;
use spec_lang_ir::{ConstId, FnId, ModuleId, RuleId, RuleKind, TypeId};
use spec_lang_lir::facts::{Callee, Commit};
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::{
    Body, ClaimId, Contract, DTy, Field, Guard, Info, LTy, Law, Lir, Param, Rule, Test, TypeDef, Variant, walk,
};
use std::collections::{BTreeMap, BTreeSet};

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
    if crate::kernel::is_made(&cx.lir.modules[info.module.index()]) {
        return doc(&format!("{what} `{}`, made for what waits, falls due or is under way.", info.qualified));
    }
    let why = info.why.as_ref().map_or_else(String::new, |w| format!("{w}\n\n"));
    doc(&format!("{why}{what} `{}`, `{}`.", info.qualified, cx.origin(info)))
}

/// Every local name a body may declare or read, as Rust names.
pub fn locals(params: &[Param], exprs: &[&Expr]) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = names::params(params).into_iter().collect();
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

fn sig(cx: &Cx<'_>, params: &[Param], lent: &[bool], module: Option<ModuleId>) -> Vec<String> {
    let one = |(i, (p, name)): (usize, (&Param, String))| {
        let t = match (p.default.is_some(), lent.get(i)) {
            (true, _) => format!("Option<{}>", cx.ty(&p.ty, module)),
            (_, Some(true)) => cx.lent_ty(&p.ty, module),
            _ => cx.ty(&p.ty, module),
        };
        format!("{name}: {t}")
    };
    params.iter().zip(names::params(params)).enumerate().map(one).collect()
}

/// The parameters that are lent, for the printer of the body.
fn lent_names(params: &[Param], lent: &[bool]) -> BTreeMap<String, As> {
    let named = names::params(params).into_iter().zip(params).zip(lent);
    named.filter(|(_, lent)| **lent).map(|((name, p), _)| (name, As::of(&p.ty))).collect()
}

/// `let n = n.unwrap_or_default();` for a default that is the type's zero, else the default evaluated when absent.
fn default_line(fx: &mut Fx<'_, '_>, n: &str, d: &Expr) -> String {
    let zero = match &d.kind {
        ExprKind::Bool(false) | ExprKind::None => true,
        // What a name stands around is not said by a default.
        ExprKind::Int(0) => d.ty == LTy::Int,
        ExprKind::Text(t) => t.is_empty() && d.ty == LTy::Text,
        ExprKind::List(xs) | ExprKind::SetOf(xs) => xs.is_empty(),
        ExprKind::MapOf(xs) => xs.is_empty(),
        _ => false,
    };
    if zero {
        return format!("let {n} = {n}.unwrap_or_default();");
    }
    let v = fx.value(d);
    format!("let {n} = {};", crate::logic::or(n, &v.seal()).text)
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
    let names = names::params(params);
    for (p, n) in params.iter().zip(&names) {
        if let Some(d) = &p.default {
            out.push(default_line(fx, n, d));
        }
        if written.contains(&p.name) {
            out.push(format!("let mut {n} = {n};"));
        }
    }
    // Whoever calls has made sure of a trusted one.
    for (p, n) in params.iter().zip(&names).filter(|(p, _)| !p.trusted) {
        if let Some(line) = fx.check(&p.check, n, &format!("argument `{}` of {decl}", p.name)) {
            out.push(line);
        }
    }
    out
}

/// What the result of a declaration has to be.
#[derive(Clone, Copy)]
struct Gives<'d> {
    ty: &'d LTy,
    check: Option<&'d DTy>,
    post: &'d [Contract],
}

impl Gives<'_> {
    /// `value`, then what is asked of it under the name `result`; `None` when nothing is.
    fn held(self, fx: &mut Fx<'_, '_>, info: &Info, value: &str) -> Option<Vec<String>> {
        let mut asked: Vec<String> = Vec::new();
        asked.extend(self.check.and_then(|d| fx.check(d, "result", &format!("the result of {}", info.qualified))));
        asked.extend(fx.post(info, self.post));
        if asked.is_empty() {
            return None;
        }
        let is_named = *self.ty != LTy::Unit || asked.iter().any(|line| crate::code::uses(line, "result"));
        let (value, end) = match is_named {
            true => (format!("let result: {} = {value};", fx.ty(self.ty)), "Ok(result)"),
            false => (format!("{value};"), "Ok(())"),
        };
        Some([value].into_iter().chain(asked).chain([end.to_string()]).collect())
    }
}

/// The body, then what is asked of the result.
fn body(fx: &mut Fx<'_, '_>, info: &Info, params: &[Param], body: &Body, gives: Gives<'_>) -> Vec<String> {
    let e = match body {
        Body::Extern(x) => {
            let sep = if x.library.is_empty() { "" } else { "#" };
            let written = format!("foreign {} \"{}{sep}{}\"", x.lang, x.library, x.symbol);
            if fx.cx.mode != Mode::App {
                return vec![format!("Err(rt::foreign({:?}, {written:?}))", info.qualified)];
            }
            let given = crate::app::extern_call(fx, x, gives.ty, &names::params(params));
            let held = gives.held(fx, info, &format!("{}?", given.value));
            return [given.call].into_iter().chain(held.unwrap_or_else(|| vec![given.value])).collect();
        }
        // The `fn`s of a generic declaration are its instances.
        Body::Template => return Vec::new(),
        Body::Expr(e) | Body::Machine(e) => e,
    };
    let is_asked = gives.check.is_some_and(|d| !fx.cx.trivial(d)) || !gives.post.is_empty();
    // One that never gives anything is never asked about it.
    if !is_asked || e.ty == LTy::Never {
        return value_lines(fx, e, gives.ty);
    }
    let v = match &e.kind {
        ExprKind::Block(b) => fx.block_value(b),
        _ => fx.value(e),
    };
    match gives.held(fx, info, &v.text) {
        Some(lines) => v.pre.into_iter().chain(lines).collect(),
        None => value_lines(fx, e, gives.ty),
    }
}

/// What a function has that gives the value of `e`, a `result`.
pub fn value_lines(fx: &mut Fx<'_, '_>, e: &Expr, result: &LTy) -> Vec<String> {
    if let ExprKind::Block(b) = &e.kind {
        return fx.fn_body(b, result);
    }
    let v = fx.value(e);
    v.pre.into_iter().chain([crate::code::given(&v.text, &e.ty)]).collect()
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
        // A view has the values of another type, whose declaration is theirs.
        let is_elsewhere = decl.builtin || decl.view_of.is_some() || of_core(decl).is_some();
        if is_elsewhere || decl.info.module != module || decl.is_generic() {
            continue;
        }
        let id = TypeId(i as u32);
        // Nobody shows what waits.
        let shows = !crate::kernel::is_made(&lir.modules[module.index()]);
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
            TypeDef::Record { fields } => record(cx, module, id, fields, shows),
            TypeDef::Sum { variants } => sum(cx, module, id, variants, shows),
        };
        out.push(cx.marked("type", &decl.info, &items.join("\n\n")));
    }
    out
}

/// A field as it is declared, without `pub`: its name and type, behind a pointer where the type holds itself.
fn field_decl(cx: &Cx<'_>, module: ModuleId, id: TypeId, tag: Option<u32>, index: usize, f: &Field) -> String {
    let t = cx.ty(&f.ty, Some(module));
    let t = match tag {
        _ if cx.is_boxed(id, tag, index as u32) => format!("Box<{t}>"),
        None if cx.is_word(id, index as u32) => "i64".into(),
        _ => t,
    };
    format!("{}: {t},", ident(&f.name))
}

fn record(cx: &mut Cx<'_>, module: ModuleId, id: TypeId, fields: &[Field], shows: bool) -> Vec<String> {
    let info = &cx.lir.ty(id).info;
    let name = cx.names.ty(id).to_string();
    let decls = fields.iter().enumerate().map(|(i, f)| format!("pub {}", field_decl(cx, module, id, None, i, f)));
    let decls: Vec<String> = decls.collect();
    let shown = |(i, f): (u32, &Field)| {
        let field = format!("self.{}", ident(&f.name));
        format!("({:?}, {}.show())", f.name, if cx.is_word(id, i) { of_word(&field) } else { field })
    };
    let shown: Vec<String> = (0..).zip(fields).map(shown).collect();
    let mut out = vec![format!("{}{VALUE}\npub struct {name} {{ {} }}", heading(cx, info, "Record"), decls.join(" "))];
    if shows {
        out.push(format!(
            "impl Show for {name} {{ fn show(&self) -> String {{ rt::show::record({:?}, &[{}]) }} }}",
            cx.lir.written(info),
            shown.join(", ")
        ));
    }
    if needs_new(cx, fields) {
        let new = constructor(cx, module, id, None, "new", &name, fields);
        out.push(format!("impl {name} {{ {new} }}"));
    }
    out
}

fn sum(cx: &mut Cx<'_>, module: ModuleId, id: TypeId, variants: &[Variant], shows: bool) -> Vec<String> {
    let info = &cx.lir.ty(id).info;
    let name = cx.names.ty(id).to_string();
    let (mut decls, mut arms, mut news) = (Vec::new(), Vec::new(), Vec::new());
    for (tag, v) in (0..).zip(variants) {
        let vn = cx.names.variant(id, tag).to_string();
        if v.fields.is_empty() {
            decls.push(format!("{vn},"));
            arms.push(format!("{name}::{vn} => {:?}.to_string(),", v.name));
            continue;
        }
        let fields = v.fields.iter().enumerate().map(|(i, f)| field_decl(cx, module, id, Some(tag), i, f));
        decls.push(format!("{vn} {{ {} }},", fields.collect::<Vec<_>>().join(" ")));
        let names: Vec<String> = v.fields.iter().map(|f| ident(&f.name)).collect();
        let shown: Vec<String> =
            v.fields.iter().zip(&names).map(|(f, n)| format!("({:?}, {n}.show())", f.name)).collect();
        arms.push(format!(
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
    let mut out = vec![format!("{}{VALUE}\npub enum {name} {{ {} }}", heading(cx, info, "Sum"), decls.join(" "))];
    if shows {
        out.push(format!(
            "impl Show for {name} {{ fn show(&self) -> String {{ match self {{ {} }} }} }}",
            arms.join(" ")
        ));
    }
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
            match variant {
                _ if fx.cx.is_boxed(id, variant, fi as u32) => format!("{n}: Box::new({n})"),
                None if fx.cx.is_word(id, fi as u32) => format!("{n}: {}", word(&n)),
                _ => n,
            }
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
    let lent = cx.is_claim_lent(id);
    let ty = if lent { cx.lent_ty(&c.self_ty, Some(module)) } else { cx.ty(&c.self_ty, Some(module)) };
    let params = with_machine(m, vec![format!("self_: {ty}")]);
    let mut fx = fx_for(cx, module, m, &[], &[&c.body]);
    fx.lent.extend(lent.then(|| ("self_".to_string(), As::of(&c.self_ty))));
    let v = fx.value(&c.body);
    let body = format!("{} {}", v.pre.join(" "), crate::code::ok(&v.text));
    function(&doc(&format!("The claim `{}`.", c.text)), cx.names.claim(id), &params, "bool", &body)
}

fn const_item(cx: &mut Cx<'_>, module: ModuleId, id: ConstId) -> String {
    let c = cx.lir.constant(id);
    let (head, name) = (heading(cx, &c.info, "Constant"), cx.names.constant(id).to_string());
    if is_literal(cx.lir, id) {
        let (t, v) = match &c.value.kind {
            ExprKind::Text(s) => ("&str".to_string(), format!("{s:?}")),
            _ => (cx.ty(&c.ty, Some(module)), Fx::new(cx, Some(module), false).expr(&c.value).text),
        };
        return format!("{head}pub const {name}: {t} = {v};");
    }
    let m = cx.const_m(id);
    let ret = cx.ty(&c.ty, Some(module));
    let v = fx_for(cx, module, m, &[], &[&c.value]).value(&c.value);
    let body = format!("{} {}", v.pre.join(" "), crate::code::ok(&v.text));
    if is_kept(cx, id) {
        let cell = format!("static KEPT: std::sync::OnceLock<{ret}> = std::sync::OnceLock::new();");
        let once = format!("{cell} rt::memo::once(&KEPT, || {{ {body} }})");
        return function(&head, &name, &[], &format!("&'static {ret}"), &once);
    }
    function(&head, &name, &with_machine(m, Vec::new()), &ret, &body)
}

/// Whether a constant's value is kept once it is worked out: one that is copied for a use, or that calls anything. A
/// function value belongs to one thread.
pub fn is_kept(cx: &Cx<'_>, id: ConstId) -> bool {
    let c = cx.lir.constant(id);
    let calls = cx.facts.consts[id.index()].calls.iter().any(|c| !matches!(c, Callee::Const(_)));
    let has_code = holds_code(cx.lir, &c.ty, &mut BTreeSet::new());
    !is_literal(cx.lir, id) && !cx.const_m(id) && !has_code && (calls || !cx.copy(&c.ty))
}

/// Whether a value of the type may hold a function value.
fn holds_code(lir: &Lir, t: &LTy, seen: &mut BTreeSet<TypeId>) -> bool {
    let of_fields = |fields: &[Field], seen: &mut BTreeSet<TypeId>| fields.iter().any(|f| holds_code(lir, &f.ty, seen));
    match t {
        LTy::Func(..) => true,
        LTy::Named(id) if seen.insert(*id) => match &lir.ty(*id).def {
            TypeDef::Record { fields } => of_fields(fields, seen),
            TypeDef::Sum { variants } => variants.iter().any(|v| of_fields(&v.fields, seen)),
            TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => false,
        },
        _ => t.inside().into_iter().any(|x| holds_code(lir, x, seen)),
    }
}

/// The expressions of a declaration: its parameters' defaults, `more`, its body.
fn expressions<'e>(params: &'e [Param], more: impl Iterator<Item = &'e Expr>, body: &'e Body) -> Vec<&'e Expr> {
    params.iter().filter_map(|p| p.default.as_ref()).chain(more).chain(body.expr()).collect()
}

/// The expressions of the guards.
fn asked(guards: &[Guard]) -> impl Iterator<Item = &Expr> {
    guards.iter().flat_map(|g| std::iter::once(&g.cond).chain(&g.error.args))
}

/// The expressions of the contracts.
fn promised<'e>(
    pre: &'e [Contract],
    olds: &'e [(String, Expr)],
    post: &'e [Contract],
) -> impl Iterator<Item = &'e Expr> {
    pre.iter().chain(post).map(|c| &c.cond).chain(olds.iter().map(|(_, e)| e))
}

/// A guard: false, or a failure while it is asked, refuses with its error, whose data is computed only then.
pub fn guard(fx: &mut Fx<'_, '_>, g: &Guard) -> String {
    let c = fx.value(&g.cond);
    let plain = !c.fail && c.pre.is_empty();
    let name = &g.error.name;
    if g.error.args.is_empty() && !plain {
        return format!("rt::guard({}, {name:?})?;", crate::code::caught(&c));
    }
    let refused = if plain { crate::prim::not(&c).text } else { format!("!rt::holds({})?", crate::code::caught(&c)) };
    let refusal = fx.refusal(name, &g.error.args);
    format!("if {refused} {{ {} return Err({}); }}", refusal.pre.join(" "), refusal.text)
}

/// `@memo(size: n)`: the body runs for arguments whose result is not kept.
fn memo(fx: &mut Fx<'_, '_>, info: &Info, params: &[Param], result: &LTy, size: u64, body: &str) -> Vec<String> {
    let by_value = |p: &Param| !matches!(p.check, DTy::Func(..));
    if fx.has_m || !params.iter().all(by_value) {
        fx.cx.unsupported(info.span, "`@memo` on a function that reads the world or takes a function");
    }
    let tys: Vec<LTy> = params.iter().map(|p| p.ty.clone()).collect();
    let args =
        params.iter().zip(names::params(params)).map(|(p, n)| match (fx.cx.copy(&p.ty), fx.lent.contains_key(&n)) {
            (true, _) => n,
            (_, true) => format!("{n}.to_owned()"),
            _ => format!("{n}.clone()"),
        });
    let args = crate::expr::tuple_text(args.collect());
    let kept = format!("std::cell::RefCell<rt::memo::Memo<{}, {}>>", fx.cx.tuple_ty(&tys, fx.module), fx.ty(result));
    let new = format!("const {{ std::cell::RefCell::new(rt::memo::Memo::new({size})) }}");
    vec![
        format!("thread_local! {{ static KEPT: {kept} = {new}; }}"),
        format!("rt::memo::kept(&KEPT, {args}, || {{ {body} }})"),
    ]
}

fn fn_item(cx: &mut Cx<'_>, module: ModuleId, id: FnId) -> String {
    let f = cx.lir.func(id);
    let m = cx.fn_m(id);
    let exprs = expressions(&f.params, asked(&f.guards).chain(promised(&f.pre, &f.olds, &f.post)), &f.body);
    let head = heading(cx, &f.info, "Fn");
    let lent = cx.lent_by(&f.params, &f.body);
    let params = with_machine(m, sig(cx, &f.params, &lent, Some(module)));
    let ret = cx.ty(&f.result, Some(module));
    let nested = cx.facts.is_recursive(Callee::Fn(id)).then(|| NESTED.to_string());
    let mut fx = fx_for(cx, module, m, &f.params, &exprs);
    fx.lent = lent_names(&f.params, &lent);
    let mut lines = Vec::from_iter(nested);
    lines.extend(prologue(&mut fx, &f.params, &f.body, &f.info.qualified));
    lines.extend(f.guards.iter().map(|g| guard(&mut fx, g)));
    lines.extend(fx.pre(&f.info, &f.pre, None));
    let gives = Gives { ty: &f.result, check: f.asks(), post: &f.post };
    let body = body(&mut fx, &f.info, &f.params, &f.body, gives);
    let mut steps = fx.olds(&f.info, &f.olds, &body);
    steps.extend(body);
    lines.extend(match f.memo {
        Some(size) => memo(&mut fx, &f.info, &f.params, &f.result, size, &steps.join(" ")),
        None => steps,
    });
    function(&head, cx.names.func(id), &params, &ret, &lines.join(" "))
}

fn rule_item(cx: &mut Cx<'_>, module: ModuleId, id: RuleId) -> String {
    let r = cx.lir.rule(id);
    let exprs = expressions(&r.params, asked(&r.guards).chain(promised(&r.pre, &r.olds, &r.post)), &r.body);
    let head = heading(cx, &r.info, "Rule");
    let commit = cx.facts.commit(id);
    let lent = cx.lent_by(&r.params, &r.body);
    let params = with_machine(true, sig(cx, &r.params, &lent, Some(module)));
    let ret = cx.ty(&r.result, Some(module));
    let nested = cx.facts.is_recursive(Callee::Rule(id)).then(|| NESTED.to_string());
    let mut fx = fx_for(cx, module, true, &r.params, &exprs);
    fx.lent = lent_names(&r.params, &lent);
    let is_task = r.kind == RuleKind::Task;
    if is_task {
        fx.caller = Caller::Task;
    }
    let mut lines = Vec::from_iter(nested);
    lines.extend(prologue(&mut fx, &r.params, &r.body, &r.info.qualified));
    let (first, then) = r.around_pre();
    lines.extend(first.iter().map(|g| guard(&mut fx, g)));
    lines.extend(fx.pre(&r.info, &r.pre, crate::drawn::drawn_as(fx.cx.lir, id)));
    lines.extend(then.iter().map(|g| guard(&mut fx, g)));
    let gives = Gives { ty: &r.result, check: r.asks(), post: &r.post };
    let body = body(&mut fx, &r.info, &r.params, &r.body, gives);
    lines.extend(fx.olds(&r.info, &r.olds, &body));
    lines.extend(body);
    let (says, text) = match is_task {
        true => ("A pass over a run of it: each step it makes is one atomic step (`rt::task`).", lines.join(" ")),
        false => step(commit, &lines.join(" ")),
    };
    function(&format!("{head}///\n/// {says}\n"), cx.names.rule(id), &params, &ret, &text)
}

/// A run of the test begins, whose name says its arguments as they are given.
fn begins(t: &Test) -> String {
    let one = |(p, name): (&Param, String)| match p.default {
        Some(_) => format!("{name}.as_ref().map_or_else(|| \"_\".to_string(), Show::show)"),
        None => format!("{name}.show()"),
    };
    if t.params.is_empty() {
        return format!("rt::world::test(m, \"{}()\");", t.info.qualified);
    }
    let args: Vec<String> = t.params.iter().zip(names::params(&t.params)).map(one).collect();
    let holes = vec!["{}"; args.len()].join(", ");
    format!("rt::world::test(m, &format!(\"{}({holes})\", {}));", t.info.qualified, args.join(", "))
}

fn test_item(cx: &mut Cx<'_>, module: ModuleId, t: &Test) -> String {
    let steps = Body::Expr(Expr::new(ExprKind::Block(t.body.clone()), t.result.clone(), t.body.span));
    let exprs = expressions(&t.params, std::iter::empty(), &steps);
    let head = heading(cx, &t.info, "Test");
    let params = with_machine(true, sig(cx, &t.params, &[], Some(module)));
    let ret = cx.ty(&t.result, Some(module));
    let begins = cx.lir.kernel.is_some().then(|| begins(t));
    let mut fx = fx_for(cx, module, true, &t.params, &exprs);
    if begins.is_some() {
        fx.caller = Caller::Test;
    }
    let mut lines = Vec::from_iter(begins);
    lines.extend(prologue(&mut fx, &t.params, &steps, &t.info.qualified));
    let named = t.params.iter().zip(names::params(&t.params));
    lines.extend(named.map(|(p, name)| format!("rt::digest::value({:?}, &{name});", p.name)));
    let gives = Gives { ty: &t.result, check: t.result_check.as_ref(), post: &[] };
    lines.extend(body(&mut fx, &t.info, &t.params, &steps, gives));
    function(&head, &member(&t.info.name), &params, &ret, &lines.join(" "))
}

fn law_item(cx: &mut Cx<'_>, module: ModuleId, l: &Law) -> String {
    let head = heading(cx, &l.info, "Law");
    let params = with_machine(true, sig(cx, &l.params, &[], Some(module)));
    let v = fx_for(cx, module, true, &l.params, &[&l.body]).value(&l.body);
    let body = format!("{} {}", v.pre.join(" "), crate::code::ok(&v.text));
    function(&head, &member(&l.info.name), &params, "bool", &body)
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
    for (i, f) in (0..).zip(&lir.fns).filter(|(_, f)| here(&f.info) && !f.is_generic()) {
        let item = fn_item(cx, module, FnId(i));
        out.push(cx.marked("fn", &f.info, &item));
    }
    let printed = |i: u32, r: &Rule| here(&r.info) && !r.is_generic() && !crate::kernel::is_idle(lir, RuleId(i));
    for (i, r) in (0..).zip(&lir.rules).filter(|(i, r)| printed(*i, r)) {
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
