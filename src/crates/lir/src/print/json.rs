//! The LIR as one JSON document, for tools and printers written outside
//! Rust. Every node is an object with `"node"` naming its kind; every
//! expression has `"ty"`. Keys keep a fixed order, so output is byte-stable.

use crate::manifest::{Manifest, Named, Note, NoteArg, NoteValue};
use crate::node::*;
use crate::program::*;
use crate::ty::{DTy, LTy};
use spec_lang_wire::{Json, Object};

fn arr<T, J: Into<Json>>(xs: &[T], f: impl Fn(&T) -> J) -> Json {
    xs.iter().map(f).collect()
}

fn node(kind: &str) -> Object {
    Object::new().set("node", kind)
}

fn rules(rs: &[spec_lang_ir::RuleId]) -> Json {
    arr(rs, |r| r.0)
}

pub fn lty(t: &LTy) -> Object {
    let k = |n: &str| Object::new().set("ty", n);
    match t {
        LTy::Unit => k("Unit"),
        LTy::Bool => k("Bool"),
        LTy::Int => k("Int"),
        LTy::Text => k("Text"),
        LTy::Named(id) => k("Named").set("type", id.0),
        LTy::Option(x) => k("Option").set("of", lty(x)),
        LTy::List(x) => k("List").set("of", lty(x)),
        LTy::Set(x) => k("Set").set("of", lty(x)),
        LTy::Map(a, b) => k("Map").set("key", lty(a)).set("value", lty(b)),
        LTy::Tuple(ts) => k("Tuple").set("items", arr(ts, lty)),
        LTy::Range => k("Range"),
        LTy::Func(ps, r) => k("Func").set("params", arr(ps, lty)).set("result", lty(r)),
        LTy::Event(rs) => k("Event").set("rules", rules(rs)),
        LTy::Reply(rs) => k("Reply").set("rules", rules(rs)),
        LTy::Failure => k("Failure"),
        LTy::Step(rs) => k("Step").set("rules", rules(rs)),
        LTy::World => k("World"),
        LTy::Trace(rs) => k("Trace").set("rules", rules(rs)),
        LTy::Never => k("Never"),
        LTy::Var(v) => k("Var").set("var", *v),
    }
}

pub fn dty(t: &DTy) -> Object {
    let k = |n: &str| Object::new().set("ty", n);
    match t {
        DTy::Unit => k("Unit"),
        DTy::Bool => k("Bool"),
        DTy::Int => k("Int"),
        DTy::Text => k("Text"),
        DTy::Named(id) => k("Named").set("type", id.0),
        DTy::Option(x) => k("Option").set("of", dty(x)),
        DTy::List(x) => k("List").set("of", dty(x)),
        DTy::Set(x) => k("Set").set("of", dty(x)),
        DTy::Map(a, b) => k("Map").set("key", dty(a)).set("value", dty(b)),
        DTy::Tuple(ts) => k("Tuple").set("items", arr(ts, dty)),
        DTy::Range { lo, hi, inclusive } => k("Range").set("lo", *lo).set("hi", *hi).set("inclusive", *inclusive),
        DTy::Where(b, c) => k("Where").set("base", dty(b)).set("claim", c.0),
        DTy::Trace(rs) => k("Trace").set("rules", rules(rs)),
    }
}

fn opt(x: &Option<Expr>) -> Json {
    x.as_ref().map(expr).into()
}

fn path(p: &[PathStep]) -> Json {
    arr(p, |st| match st {
        PathStep::VariantField { ty, tag, index } => {
            node("variant_field").set("type", ty.0).set("tag", *tag).set("index", *index)
        }
        PathStep::TupleItem(i) => node("tuple_item").set("index", *i),
        PathStep::EventArg { rule, index } => node("event_arg").set("rule", rule.0).set("index", *index),
    })
}

fn pat(p: &Pat) -> Json {
    arr(&p.steps, |st| match st {
        PatStep::Tag { path: p, ty, tag } => node("tag").set("path", path(p)).set("type", ty.0).set("tag", *tag),
        PatStep::Event { path: p, rule } => node("event").set("path", path(p)).set("rule", rule.0),
        PatStep::Equals { path: p, value } => node("equals").set("path", path(p)).set("value", expr(value)),
        PatStep::Never => node("never"),
        PatStep::Bind { name, path: p, ty } => node("bind").set("name", name).set("path", path(p)).set("ty", lty(ty)),
    })
}

pub fn expr(e: &Expr) -> Object {
    let o = match &e.kind {
        ExprKind::Unit => node("unit"),
        ExprKind::Bool(b) => node("bool").set("value", *b),
        ExprKind::Int(n) => node("int").set("value", *n),
        ExprKind::Text(t) => node("text").set("value", t),
        ExprKind::Interp(parts) => node("interp").set(
            "parts",
            arr(parts, |p| match p {
                Part::Lit(t) => node("lit").set("value", t),
                Part::Show(x) => node("show").set("value", expr(x)),
            }),
        ),
        ExprKind::Local(n) => node("local").set("name", n),
        ExprKind::Const(c) => node("const").set("const", c.0),
        ExprKind::State(st) => node("state").set("state", st.0),
        ExprKind::Variant { ty, tag } => node("variant").set("type", ty.0).set("tag", *tag),
        ExprKind::Some(x) => node("some").set("value", expr(x)),
        ExprKind::None => node("none"),
        ExprKind::Construct { ty, tag, args } => {
            node("construct").set("type", ty.0).set("tag", *tag).set("args", arr(args, opt))
        }
        ExprKind::CallFn { func, args } => node("call_fn").set("fn", func.0).set("args", arr(args, opt)),
        ExprKind::CallRule { rule, args } => node("call_rule").set("rule", rule.0).set("args", arr(args, opt)),
        ExprKind::Effect { handler, op, name, args } => {
            node("effect").set("handler", handler.0).set("op", *op).set("name", name).set("args", arr(args, expr))
        }
        ExprKind::EffectRead { handler, op, name } => {
            node("effect_read").set("handler", handler.0).set("op", *op).set("name", name)
        }
        ExprKind::Prim { op, args } => node("prim").set("op", op.name()).set("args", arr(args, expr)),
        ExprKind::Lambda(l) => node("lambda")
            .set("params", arr(&l.params, |(n, t)| Object::new().set("name", n).set("ty", lty(t))))
            .set("captures", arr(&l.captures, |(n, t)| Object::new().set("name", n).set("ty", lty(t))))
            .set("result", lty(&l.result))
            .set(
                "body",
                match &l.body {
                    LambdaBody::Expr(x) => expr(x),
                    LambdaBody::Block(b) => block(b),
                },
            ),
        ExprKind::CallLambda { callee, args } => {
            node("call_lambda").set("callee", expr(callee)).set("args", arr(args, expr))
        }
        ExprKind::Field { recv, ty, index, name } => {
            node("field").set("recv", expr(recv)).set("type", ty.0).set("index", *index).set("name", name)
        }
        ExprKind::VariantField { recv, ty, name, by_tag } => node("variant_field")
            .set("recv", expr(recv))
            .set("type", ty.0)
            .set("name", name)
            .set("by_tag", arr(by_tag, |i| *i)),
        ExprKind::WorldState { recv, state } => node("world_state").set("recv", expr(recv)).set("state", state.0),
        ExprKind::EventArg { recv, name, by_rule } => node("event_arg")
            .set("recv", expr(recv))
            .set("name", name)
            .set("by_rule", arr(by_rule, |(r, i)| Object::new().set("rule", r.0).set("index", *i))),
        ExprKind::With { recv, ty, changes } => node("with")
            .set("recv", expr(recv))
            .set("type", ty.0)
            .set("changes", arr(changes, |(i, x)| Object::new().set("index", *i).set("value", expr(x)))),
        ExprKind::Is { value, pat: p } => node("is").set("value", expr(value)).set("pattern", pat(p)),
        ExprKind::If { cond, then, els } => {
            node("if").set("cond", expr(cond)).set("then", expr(then)).set("else", expr(els))
        }
        ExprKind::Logic { op, left, right } => {
            node("logic").set("op", op.name()).set("left", expr(left)).set("right", expr(right))
        }
        ExprKind::Compare { first, links } => node("compare")
            .set("first", expr(first))
            .set("links", arr(links, |(op, x)| Object::new().set("op", op.name()).set("right", expr(x)))),
        ExprKind::Else { value, fallback, unwrap } => {
            node("else").set("value", expr(value)).set("fallback", expr(fallback)).set("unwrap", *unwrap)
        }
        ExprKind::Fail { name, args } => node("fail").set("name", name).set("args", arr(args, expr)),
        ExprKind::Match { scrutinee, arms } => node("match")
            .set("scrutinee", expr(scrutinee))
            .set("arms", arr(arms, |a| Object::new().set("pattern", pat(&a.pat)).set("value", expr(&a.value)))),
        ExprKind::Block(b) => node("block").set("block", block(b)),
        ExprKind::Hole(h) => node("hole").set("name", h),
        ExprKind::Tuple(xs) => node("tuple").set("items", arr(xs, expr)),
        ExprKind::List(xs) => node("list").set("items", arr(xs, expr)),
        ExprKind::SetOf(xs) => node("set").set("items", arr(xs, expr)),
        ExprKind::MapOf(ps) => {
            node("map").set("entries", arr(ps, |(k, v)| Object::new().set("key", expr(k)).set("value", expr(v))))
        }
        ExprKind::Range { lo, hi, inclusive } => {
            node("range").set("lo", expr(lo)).set("hi", expr(hi)).set("inclusive", *inclusive)
        }
    };
    o.set("ty", lty(&e.ty))
}

fn expected(e: &Expected) -> Object {
    match e {
        Expected::Value(x) => node("value").set("value", expr(x)),
        Expected::Fail { name, args } => node("fail").set("name", name).set("args", arr(args, expr)),
    }
}

fn place(p: &Place) -> Object {
    let root = match &p.root {
        PlaceRoot::State(st) => node("state").set("state", st.0),
        PlaceRoot::Local(n) => node("local").set("name", n),
    };
    Object::new()
        .set("root", root)
        .set(
            "path",
            arr(&p.path, |st| match st {
                PlaceStep::Field { ty, index } => node("field").set("type", ty.0).set("index", *index),
                PlaceStep::MapKey(k) => node("map_key").set("key", expr(k)),
                PlaceStep::ListIndex(k) => node("list_index").set("index", expr(k)),
            }),
        )
        .set("ty", lty(&p.ty))
        .set("check", p.check.as_ref().map(dty))
        .set("key", p.key.as_ref().map(dty))
        .set("around", arr(&p.around, |(depth, claim)| Object::new().set("depth", *depth).set("claim", claim.0)))
}

pub fn block(b: &Block) -> Object {
    Object::new().set("ty", lty(&b.ty)).set("stmts", arr(&b.stmts, stmt))
}

fn stmt(st: &Stmt) -> Object {
    match &st.kind {
        StmtKind::Let { name, mutable, ty, check, value } => node("let")
            .set("name", name)
            .set("mutable", *mutable)
            .set("ty", lty(ty))
            .set("check", check.as_ref().map(dty))
            .set("value", expr(value)),
        StmtKind::Assign { place: p, value } => node("assign").set("place", place(p)).set("value", expr(value)),
        StmtKind::Mutate { place: p, op, args } => {
            node("mutate").set("place", place(p)).set("op", op.name()).set("args", arr(args, expr))
        }
        StmtKind::Expr(e) => node("expr").set("value", expr(e)),
        StmtKind::Return(v) => node("return").set("value", opt(v)),
        StmtKind::Assert(e) => node("assert").set("value", expr(e)),
        StmtKind::For { var, ty, iter, body } => {
            node("for").set("var", var).set("ty", lty(ty)).set("iter", expr(iter)).set("body", block(body))
        }
        StmtKind::While { cond, body } => node("while").set("cond", expr(cond)).set("body", block(body)),
        StmtKind::If { cond, then, els } => {
            node("if").set("cond", expr(cond)).set("then", block(then)).set("else", els.as_ref().map(block))
        }
        StmtKind::Expect { subject, expect } => {
            node("expect").set("subject", expr(subject)).set("expect", expected(expect))
        }
    }
}

fn info(i: &Info) -> Object {
    Object::new()
        .set("module", i.module.0)
        .set("name", &i.name)
        .set("qualified", &i.qualified)
        .set("pub", i.is_pub)
        .set("why", i.why.as_ref())
}

fn params(ps: &[Param]) -> Json {
    arr(ps, |p| {
        Object::new()
            .set("name", &p.name)
            .set("ty", lty(&p.ty))
            .set("check", dty(&p.check))
            .set("default", opt(&p.default))
    })
}

fn body(b: &Body) -> Object {
    match b {
        Body::Expr(e) => node("expr").set("value", expr(e)),
        Body::Extern(x) => node("extern")
            .set("lang", &x.lang)
            .set("library", &x.library)
            .set("symbol", &x.symbol)
            .set("effects", &x.effects),
    }
}

fn note_value(v: &NoteValue) -> Object {
    match v {
        NoteValue::Int(i) => node("int").set("value", *i),
        NoteValue::Text(t) => node("text").set("value", t),
        NoteValue::Quantity { value, unit } => node("quantity").set("value", *value).set("unit", unit),
        NoteValue::Variant { name, args } => node("variant").set("name", name).set("args", note_args(args)),
    }
}

fn note_args(args: &[NoteArg]) -> Json {
    arr(args, |a| Object::new().set("param", &a.param).set("value", note_value(&a.value)))
}

pub fn note(n: &Note) -> Object {
    Object::new().set("library", &n.library).set("name", &n.name).set("args", note_args(&n.args))
}

fn fields(fs: &[Field]) -> Json {
    arr(fs, |f| {
        Object::new()
            .set("name", &f.name)
            .set("ty", lty(&f.ty))
            .set("check", dty(&f.check))
            .set("default", opt(&f.default))
    })
}

/// One app's manifest, its rules spelled out.
pub fn manifest(lir: &Lir, m: &Manifest) -> Object {
    Object::new()
        .set("name", &m.name)
        .set("qualified", &m.qualified)
        .set("module", &m.module)
        .set("target", m.target.as_ref())
        .set("notes", arr(&m.notes, note))
        .set(
            "params",
            arr(&m.params, |p| {
                Object::new().set("name", &p.name).set(
                    "decls",
                    arr(&p.decls, |d| match d {
                        Named::Rule(r) => node("rule").set("id", r.0).set("qualified", &lir.rule(*r).info.qualified),
                        Named::Fn(f) => node("fn").set("id", f.0).set("qualified", &lir.func(*f).info.qualified),
                    }),
                )
            }),
        )
        .set(
            "rules",
            arr(&m.rules, |r| {
                let rule = lir.rule(*r);
                Object::new()
                    .set("id", r.0)
                    .set("qualified", &rule.info.qualified)
                    .set("pub", rule.info.is_pub)
                    .set("params", params(&rule.params))
                    .set("result", lty(&rule.result))
                    .set("triggers", arr(&rule.triggers, note))
                    .set("why", rule.info.why.as_ref())
                    .set("uses", &rule.uses)
                    .set(
                        "extern",
                        match &rule.body {
                            Body::Extern(_) => Some(body(&rule.body)),
                            Body::Expr(_) => None,
                        },
                    )
            }),
        )
}

/// The whole program.
pub fn program(lir: &Lir) -> Object {
    Object::new()
        .set("option_type", lir.option_type.0)
        .set("result_type", lir.result_type.0)
        .set(
            "modules",
            arr(&lir.modules, |m| {
                Object::new()
                    .set("id", m.id.0)
                    .set("name", &m.name)
                    .set("path", &m.path)
                    .set("vocabularies", &m.vocabularies)
            }),
        )
        .set(
            "types",
            arr(&lir.types, |t| {
                let def = match &t.def {
                    TypeDef::Alias { of } => node("alias").set("of", dty(of)),
                    TypeDef::Record { fields: fs } => node("record").set("fields", fields(fs)),
                    TypeDef::Sum { variants } => node("sum").set(
                        "variants",
                        arr(variants, |v| {
                            Object::new().set("name", &v.name).set("fields", fields(&v.fields)).set("height", v.height)
                        }),
                    ),
                    TypeDef::RuleSet { rules: rs } => node("rule_set").set("rules", rules(rs)),
                };
                Object::new()
                    .set("info", info(&t.info))
                    .set("builtin", t.builtin)
                    .set("recursive", t.recursive)
                    .set("def", def)
            }),
        )
        .set(
            "claims",
            arr(&lir.claims, |c| {
                Object::new()
                    .set("module", c.module.0)
                    .set("self", lty(&c.self_ty))
                    .set("body", expr(&c.body))
                    .set("text", &c.text)
            }),
        )
        .set(
            "consts",
            arr(&lir.consts, |c| {
                Object::new()
                    .set("info", info(&c.info))
                    .set("ty", lty(&c.ty))
                    .set("declared", c.declared.as_ref().map(dty))
                    .set("value", expr(&c.value))
            }),
        )
        .set(
            "states",
            arr(&lir.states, |st| {
                Object::new()
                    .set("info", info(&st.info))
                    .set("ty", lty(&st.ty))
                    .set("check", dty(&st.check))
                    .set("init", opt(&st.init))
            }),
        )
        .set(
            "fns",
            arr(&lir.fns, |f| {
                Object::new()
                    .set("info", info(&f.info))
                    .set("params", params(&f.params))
                    .set("result", lty(&f.result))
                    .set("result_check", f.result_check.as_ref().map(dty))
                    .set("uses", &f.uses)
                    .set("body", body(&f.body))
            }),
        )
        .set(
            "rules",
            arr(&lir.rules, |r| {
                Object::new()
                    .set("info", info(&r.info))
                    .set("params", params(&r.params))
                    .set("result", lty(&r.result))
                    .set("result_check", r.result_check.as_ref().map(dty))
                    .set("guards", arr(&r.guards, |g| Object::new().set("cond", expr(&g.cond)).set("error", &g.error)))
                    .set("uses", &r.uses)
                    .set("triggers", arr(&r.triggers, note))
                    .set("body", body(&r.body))
            }),
        )
        .set(
            "tests",
            arr(&lir.tests, |t| {
                Object::new()
                    .set("info", info(&t.info))
                    .set("params", params(&t.params))
                    .set("result", lty(&t.result))
                    .set("result_check", t.result_check.as_ref().map(dty))
                    .set(
                        "given",
                        arr(&t.given, |g| match g {
                            Given::State { state, value } => {
                                node("state").set("state", state.0).set("value", expr(value))
                            }
                            Given::Test(id) => node("test").set("test", id.0),
                        }),
                    )
                    .set("body", block(&t.body))
            }),
        )
        .set(
            "laws",
            arr(&lir.laws, |l| {
                Object::new()
                    .set("info", info(&l.info))
                    .set("params", params(&l.params))
                    .set("trace", i128::try_from(l.trace).unwrap_or(0))
                    .set("traced", rules(&l.traced))
                    .set("start_rules", rules(&l.start_rules))
                    .set("whole_decides", l.whole_decides)
                    .set("starts_under", arr(&l.starts_under, |l| l.0))
                    .set("binds_stored", l.binds_stored)
                    .set("body", expr(&l.body))
            }),
        )
        .set(
            "checks",
            arr(&lir.checks, |c| {
                let what = match &c.what {
                    CheckWhat::Case { target, args, expect } => node("case")
                        .set(
                            "target",
                            match target {
                                CaseTarget::Fn(f) => node("fn").set("id", f.0),
                                CaseTarget::Test(t) => node("test").set("id", t.0),
                            },
                        )
                        .set("args", arr(args, opt))
                        .set("expect", expected(expect)),
                    CheckWhat::Test(t) => node("test").set("test", t.0),
                    CheckWhat::Property(t) => node("property").set("test", t.0),
                    CheckWhat::Law(l) => node("law").set("law", l.0),
                };
                Object::new()
                    .set("check", &c.name)
                    .set("module", &c.module)
                    .set("kind", c.kind.as_str())
                    .set("decl", &c.decl)
                    .set("what", what)
            }),
        )
        .set("apps", arr(&lir.apps, |m| manifest(lir, m)))
}
